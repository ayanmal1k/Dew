# The Dew in tests listens to Ctrl+Alt+Shift+F9, so that one in real use can stay on.
# free: is that free for other programs right now?
# anything else is a list of steps for the file window of these processes. Keys go out only while it is in front.
#   look, open and again (the shortcut), left, right, enter, esc, click2 (the second file), hover2 (tell the panel that the mouse is over it), move (the window),
#   offer (wait until the panel opens by itself), nothing (wait to see that it does not), type (a letter), tab
param([string]$what, [string]$pids = '')
Add-Type @'
using System;using System.Text;using System.Threading;using System.Collections.Generic;using System.Runtime.InteropServices;
public static class K {
 delegate bool P(IntPtr h, IntPtr l);
 [DllImport("user32")] static extern bool EnumWindows(P p, IntPtr l);
 [DllImport("user32")] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
 [DllImport("user32")] static extern IntPtr GetForegroundWindow();
 [DllImport("user32")] static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32")] static extern bool RegisterHotKey(IntPtr h, int id, uint m, uint k);
 [DllImport("user32")] static extern bool UnregisterHotKey(IntPtr h, int id);
 [DllImport("user32")] static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
 [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, string n);
 [DllImport("user32")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
 [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
 [StructLayout(LayoutKind.Sequential)] struct R { public int l, t, r, b; }
 [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out R r);
 [StructLayout(LayoutKind.Sequential)] struct I { public uint size, time; }
 [DllImport("user32")] static extern bool GetLastInputInfo(ref I i);
 // when the last key press, click or mouse movement was
 static uint Input() { I i = new I(); i.size = 8; GetLastInputInfo(ref i); return i.time; }
 static bool Panel() { IntPtr p = FindWindow("DewPanelTest", null); return p != IntPtr.Zero && IsWindowVisible(p); }
 static string Say() { return (Panel() ? "panel" : "no panel") + (Free(0, 0x25) && Free(0, 0x0D) && Free(0, 0x1B) ? "" : " with keys"); }
 static void Tap(params byte[] ks) { uint x = ks[0] == 0x25 || ks[0] == 0x27 ? 1u : 0; foreach (byte k in ks) keybd_event(k, 0, x, UIntPtr.Zero); Array.Reverse(ks); foreach (byte k in ks) keybd_event(k, 0, x | 2, UIntPtr.Zero); }
 public static bool Free(uint m, uint k) { bool ok = RegisterHotKey(IntPtr.Zero, 9, m, k); if (ok) UnregisterHotKey(IntPtr.Zero, 9); return ok; }
 public static int Late;
 public static string Go(string list, string steps) {
  var pids = new HashSet<string>(list.Split(',')); IntPtr found = IntPtr.Zero;
  for (int i = 0; i < 40 && found == IntPtr.Zero; i++) { Thread.Sleep(150);
   EnumWindows((h, l) => { var c = new StringBuilder(20); GetClassName(h, c, 20); uint p; GetWindowThreadProcessId(h, out p); if (IsWindowVisible(h) && c.ToString() == "#32770" && pids.Contains(p.ToString())) found = h; return true; }, IntPtr.Zero); }
  if (found == IntPtr.Zero) return "no file window";
  for (int i = 0; i < 10 && GetForegroundWindow() != found; i++) { SetForegroundWindow(found); Thread.Sleep(150); }
  if (!steps.StartsWith("type") && !steps.StartsWith("offer")) Thread.Sleep(700);
  if (GetForegroundWindow() != found) return "not in front, so no keys were sent";
  string said = ""; uint mine = Input();
  foreach (string step in steps.Split(' ')) {
   if (GetForegroundWindow() != found) { var c = new StringBuilder(60); GetClassName(GetForegroundWindow(), c, 60); return said + "not in front, so no more keys were sent (" + c + " is)"; }
   IntPtr p = FindWindow("DewPanelTest", null); R r;
   if (Input() != mine) { said += "(someone used the computer) "; mine = Input(); }
   switch (step) {
    case "look": said += Free(7, 0x78) ? "shortcut free; " : "shortcut taken; "; continue;
    case "again": Tap(0x11, 0x12, 0x10, 0x78); break;
    case "open": Tap(0x11, 0x12, 0x10, 0x78); Thread.Sleep(30); mine = Input(); for (int i = 0; i < 100 && !Panel(); i++) Thread.Sleep(20); break;
    case "offer": var w = System.Diagnostics.Stopwatch.StartNew(); while (w.ElapsedMilliseconds < 5000 && !Panel()) Thread.Sleep(20); Late = (int)w.ElapsedMilliseconds; break;
    case "nothing": Thread.Sleep(1500); break;
    case "type": Tap(0x58); break;
    case "tab": Tap(0x09); break;
    case "left": Tap(0x25); break;
    case "right": Tap(0x27); break;
    case "enter": Tap(0x0D); break;
    case "esc": Tap(0x1B); break;
    case "click2": GetWindowRect(p, out r); int at = ((r.r - r.l) / 2) | (((r.b - r.t) / 2) << 16); PostMessage(p, 0x202, IntPtr.Zero, (IntPtr)at); break;
    case "hover2": GetWindowRect(p, out r); PostMessage(p, 0x200, IntPtr.Zero, (IntPtr)(((r.r - r.l) / 2) | (((r.b - r.t) / 2) << 16))); break;
    case "move": GetWindowRect(found, out r); SetWindowPos(found, IntPtr.Zero, r.l + 30, r.t + 10, 0, 0, 0x15); break;
   }
   if ("again left right enter esc type tab".Contains(step)) { Thread.Sleep(30); mine = Input(); }
   Thread.Sleep(350);
   said += step + ": " + (step == "enter" || step == "click2" ? "sent" : Say()) + "; "; }
  if (Input() != mine) said += "(someone used the computer) ";
  return said; } }
'@
if ($what -eq 'free') { if ([K]::Free(7, 0x78)) { 'shortcut free' } else { 'shortcut taken' } } else { [K]::Go($pids, $what) }
