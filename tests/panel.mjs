// Uses the panel in real upload windows. Usage: node panel.mjs <dew.exe> shortcut|itself|card
// Has its own files, windows, settings and shortcut, so a Dew in real use can stay on.
import { spawn, execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs"; import os from "node:os"; import path from "node:path";
const dew = path.resolve(process.argv[2]), here = import.meta.dirname;
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "dew-")), files = path.join(tmp, "files");
fs.mkdirSync(files);
const second = path.join(files, "second.txt"), third = path.join(files, "third.txt");
fs.writeFileSync(third, "the third");
const wait = ms => new Promise(r => setTimeout(r, ms));
await wait(50);
fs.writeFileSync(second, "the second");
await wait(50);
const newest = path.join(files, "newest é (2).txt");
fs.writeFileSync(newest, "the newest");
fs.writeFileSync(path.join(files, "unfinished.zip.crdownload"), "half");
const ps = (...a) => execFileSync("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", path.join(here, "keys.ps1"), ...a], { encoding: "utf8" }).trim();
const kill = pid => spawnSync("taskkill", ["/PID", String(pid), "/T", "/F"]);
const results = [];
const check = (name, ok, ...say) => { results.push(ok); console.log(ok ? "PASS" : "FAIL", name, "~", say.join(" ~ ")); };

const DISTURBED = /someone used|not in front|no file window/;
async function native(name, kind, steps, file, expect, tries = 5) {
  const p = spawn("powershell", ["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", path.join(here, "host.ps1"), kind]);
  let out = ""; p.stdout.on("data", d => out += d.toString("utf8"));
  try {
    const said = ps(steps, String(p.pid));
    await wait(1200);
    const ok = out.trim() === (file ? `OK|${file}` : "") && (!expect || said === expect.trim());
    // Someone is using the computer, or Windows did not let the new window come to the front. Then it was no test.
    if (!ok && DISTURBED.test(said) && tries > 1) {
      console.log("  again:", name, "~", said); kill(p.pid);
      return await native(name, kind, steps, file, expect, tries - 1);
    }
    check(name, ok, said, file ? path.basename(out.trim()) : "window left alone");
  } finally { kill(p.pid); }
}

let profiles = 0;
async function browser(name, exe, steps, file, tries = 4) {
  const profile = path.join(tmp, name + ++profiles), page = path.join(tmp, name + ".html");
  fs.writeFileSync(page, `<title>Dew test</title><input type=file id=f style="position:fixed;inset:0;width:100%;height:100%"><script>cancelled=0;f.addEventListener('cancel',()=>cancelled++)</script>`);
  const p = spawn(exe, [`--user-data-dir=${profile}`, "--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check", "--window-size=900,650", "file:///" + page.replaceAll("\\", "/")]);
  try {
    let port, tab;
    for (let i = 0; i < 60 && !port; i++) { await wait(300); try { port = fs.readFileSync(path.join(profile, "DevToolsActivePort"), "utf8").split("\n")[0]; } catch {} }
    for (let i = 0; i < 30 && !tab; i++) { await wait(300); try { tab = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find(t => t.type === "page" && t.url.includes(name + ".html")); } catch {} }
    const ws = new WebSocket(tab.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r);
    let id = 0; const open = {}; ws.onmessage = m => { const j = JSON.parse(m.data); open[j.id]?.(j.result); };
    const cdp = (method, params = {}) => Promise.race([new Promise(r => { open[++id] = r; ws.send(JSON.stringify({ id, method, params })); }), wait(4000)]);
    const js = async e => (await cdp("Runtime.evaluate", { expression: e, awaitPromise: true, returnByValue: true }))?.result?.value;
    await wait(2500);
    const y = await js("innerHeight/2");
    // a brand-new browser can cancel upload clicks by itself while it is still starting
    for (let n = 0; n < 6; n++) {
      for (const type of ["mousePressed", "mouseReleased"]) cdp("Input.dispatchMouseEvent", { type, x: 40, y, button: "left", clickCount: 1 });
      await wait(1500);
      if (await js("cancelled") <= n) break;
    }
    const kids = execFileSync("powershell", ["-NoProfile", "-Command", `(Get-CimInstance Win32_Process -Filter "ParentProcessId=${p.pid}").ProcessId`], { encoding: "utf8" }).split(/\s+/).filter(Boolean);
    const said = ps(steps, [p.pid, ...kids].join(","));
    await wait(1500);
    const got = await js("(async()=>{const x=f.files[0];return x?x.name+'|'+await x.text():''})()");
    const ok = got === `${path.basename(file)}|${fs.readFileSync(file, "utf8")}`;
    if (!ok && DISTURBED.test(said) && tries > 1) {
      console.log("  again:", name, "~", said); kill(p.pid);
      return await browser(name, exe, steps, file, tries - 1);
    }
    check(name, ok, said, got);
  } catch (e) { check(name, false, String(e)); } finally { kill(p.pid); }
}

const part = process.argv[3], home = path.join(tmp, "settings"), settings = path.join(home, "settings.txt");
fs.mkdirSync(home);
fs.writeFileSync(settings, `open_by_itself=${part === "shortcut" ? "no" : "yes"}\n`);
const env = { ...process.env, DEW_FOLDERS: files, DEW_TEST: home };
const EDGE = "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", CHROME = "C:/Program Files/Google/Chrome/Application/chrome.exe";
const before = ps("free");
const d = spawn(dew, ["--quiet"], { env });
let ended = false; d.on("exit", () => ended = true);
await wait(600);
try {
  if (part === "shortcut") {
    const during = ps("free");
    check("other programs keep the shortcut", !ended && before === "shortcut free" && during === "shortcut free", before, during, ended ? "Dew ended early" : "Dew is waiting");
    await native("newest file", "new", "look open enter", newest);
    await native("second file, old window", "old", "open right enter", second);
    await native("too far right and back", "new", "open right right right right left enter", second);
    await native("mouse click", "new", "open click2", second);
    await native("the mouse does not change the choice", "new", "open hover2 enter", newest);
    await native("Esc gives the keys back", "new", "open esc", "", "open: panel with keys; esc: no panel; ");
    await native("shortcut again closes it", "new", "open again", "", "open: panel with keys; again: no panel; ");
    await native("moving the window closes it", "new", "open move", "", "open: panel with keys; move: no panel; ");
    await native("save window", "save", "look", "", "shortcut free; ");
    await browser("edge", EDGE, "open enter", newest);
    await browser("chrome", CHROME, "open right enter", second);
  } else if (part === "itself") {
    await native("opens by itself", "new", "offer enter", newest);
    await native("old window", "old", "offer right enter", second);
    await native("typing a name closes it", "new", "offer type nothing", "", "offer: panel with keys; type: no panel; nothing: no panel; ");
    await native("Tab closes it", "new", "offer tab nothing", "", "offer: panel with keys; tab: no panel; nothing: no panel; ");
    await native("typing before it opens", "new", "type nothing", "", "type: no panel; nothing: no panel; ");
    await native("Esc, and it stays away", "new", "offer esc nothing", "", "offer: panel with keys; esc: no panel; nothing: no panel; ");
    await native("comes back when the window has moved", "new", "offer move offer enter", newest);
    await native("save window", "save", "nothing", "", "nothing: no panel; ");
    await browser("edge", EDGE, "offer right enter", second);
    await browser("chrome", CHROME, "offer enter", newest);
  } else {
    for (const line of execFileSync("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", path.join(here, "card.ps1"), dew, settings], { encoding: "utf8", env }).trim().split(/\r?\n/)) check(line.replace(/^(ok|no) /, ""), line.startsWith("ok "));
  }
  spawnSync(dew, ["--quit"], { env }); await wait(500);
  check("--quit", ended, ended ? "stopped" : "still running");
} finally { if (!ended) kill(d.pid); }
await wait(800);
try { fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 }); } catch { console.log("left behind:", tmp); }
process.exit(results.every(Boolean) ? 0 : 1);
