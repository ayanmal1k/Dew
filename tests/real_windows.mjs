// Hands a file to real upload windows. Usage: node real_windows.mjs <hand.exe>
// Only touches programs it started itself.
import { spawn, execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs"; import os from "node:os"; import path from "node:path";
const dew = path.resolve(process.argv[2]);
const here = import.meta.dirname;
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "dew-"));
const file = path.join(tmp, "My CV – é 漢字 (1).txt");
fs.writeFileSync(file, "hello from dew");
const wait = ms => new Promise(r => setTimeout(r, ms));
const kill = pid => spawnSync("taskkill", ["/PID", String(pid), "/T", "/F"]);
const hand = pid => { const r = spawnSync(dew, [String(pid), file], { encoding: "utf8" }); return r.stdout.trim(); };

async function native(kind, accepts) {
  const p = spawn("powershell", ["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", path.join(here, "host.ps1"), kind]);
  let out = ""; p.stdout.on("data", d => out += d.toString("utf8"));
  let said = "";
  try {
    for (let i = 0; i < 60; i++) { await wait(300); said = hand(p.pid); if (!said.startsWith("dialogs=0")) { if (accepts ? said.includes("Ok") : true) break; } }
    await wait(1200);
    const got = out.trim();
    const ok = accepts ? got === `OK|${file}` : got === "" && said.includes("NotAnUploadWindow");
    return [ok, kind, said, got];
  } finally { kill(p.pid); }
}

async function browser(name, exe) {
  const profile = path.join(tmp, name), page = path.join(tmp, name + ".html");
  fs.writeFileSync(page, `<title>Dew test</title><input type=file id=f style="position:fixed;inset:0;width:100%;height:100%">`);
  const p = spawn(exe, [`--user-data-dir=${profile}`, "--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check", "--window-size=900,650", "file:///" + page.replaceAll("\\", "/")]);
  try {
    let port; for (let i = 0; i < 60 && !port; i++) { await wait(300); try { port = fs.readFileSync(path.join(profile, "DevToolsActivePort"), "utf8").split("\n")[0]; } catch {} }
    let tab; for (let i = 0; i < 30 && !tab; i++) { await wait(300); try { tab = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find(t => t.type === "page" && t.url.includes(name + ".html")); } catch {} }
    const ws = new WebSocket(tab.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r);
    let id = 0; const open = {}; ws.onmessage = m => { const j = JSON.parse(m.data); open[j.id]?.(j.result); };
    const cdp = (method, params = {}) => new Promise(r => { open[++id] = r; ws.send(JSON.stringify({ id, method, params })); });
    await wait(2500);
    const at = await cdp("Runtime.evaluate", { expression: "innerHeight/2", returnByValue: true });
    // a brand-new browser can cancel upload clicks by itself while it is still starting, so click again then
    await cdp("Runtime.evaluate", { expression: "window.cancelled=0;f.addEventListener('cancel',()=>cancelled++)" });
    let clicks = 0;
    const click = () => { clicks++; for (const type of ["mousePressed", "mouseReleased"]) cdp("Input.dispatchMouseEvent", { type, x: 40, y: at.result.value, button: "left", clickCount: 1 }); };
    click();
    let said = "no window seen";
    let cancelled = 0;
    for (let i = 0; i < 14 && !said.includes("Ok"); i++) {
      await wait(500);
      const c = await Promise.race([cdp("Runtime.evaluate", { expression: "cancelled", returnByValue: true }), wait(300)]);
      cancelled = c?.result?.value ?? cancelled;
      if (cancelled >= clicks && clicks < 6) { await wait(1000); click(); continue; }
      const kids = execFileSync("powershell", ["-NoProfile", "-Command", `(Get-CimInstance Win32_Process -Filter "ParentProcessId=${p.pid}").ProcessId`], { encoding: "utf8" }).split(/\s+/).filter(Boolean);
      for (const pid of [p.pid, ...kids]) { const s = hand(pid); if (!s.startsWith("dialogs=0")) { said = s; if (s.includes("Ok")) break; } }
    }
    await wait(1200);
    const got = await Promise.race([cdp("Runtime.evaluate", { expression: "(async()=>{const x=f.files[0];return x?x.name+'|'+await x.text():''})()", awaitPromise: true, returnByValue: true }), wait(4000)]);
    const value = got?.result?.value ?? "no answer";
    return [value === `${path.basename(file)}|hello from dew`, `${name} (clicks: ${clicks}, cancelled by the browser: ${cancelled})`, said, value];
  } catch (e) { return [false, name, "test broke", String(e)]; } finally { kill(p.pid); }
}

// browsers go last and one by one: another window coming to the front makes them cancel the upload
const all = await Promise.all([native("new", true), native("old", true), native("save", false), native("folder", false)]);
all.push(await browser("edge", "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"));
all.push(await browser("chrome", "C:/Program Files/Google/Chrome/Application/chrome.exe"));
for (const [ok, ...rest] of all) console.log(ok ? "PASS" : "FAIL", rest.join("  ~  "));
await wait(800);
try { fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 }); } catch { console.log("left behind:", tmp); }
process.exit(all.every(r => r[0]) ? 0 : 1);
