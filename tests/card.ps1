# Uses the settings card and the menu of a test Dew that is already running. Every line says ok or no.
param([string]$dew, [string]$settings, [string]$pictures = '')
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System;using System.Runtime.InteropServices;
public static class C {
 [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string n);
 [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
 [DllImport("user32")] public static extern bool SetProcessDPIAware();
 [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
 [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h, out R r); }
'@
[void][C]::SetProcessDPIAware()
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
function Say($good, $what) { "$(if ($good) { 'ok' } else { 'no' }) $what" }
function Card { $h = [C]::FindWindow('DewCardTest', [NullString]::Value); if ($h -ne [IntPtr]::Zero -and [C]::IsWindowVisible($h)) { $h } }
function Key($k) { [void][C]::PostMessage((Card), 0x100, [IntPtr]$k, [IntPtr]1); Start-Sleep -Milliseconds 200 }
function Picture($name) {
  if (!$pictures) { return }
  $r = New-Object C+R; [void][C]::GetWindowRect((Card), [ref]$r)
  $h = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Bottom - $r.t
  $b = New-Object Drawing.Bitmap ($r.r - $r.l), $h
  [Drawing.Graphics]::FromImage($b).CopyFromScreen($r.l, $r.t, 0, 0, $b.Size); $b.Save("$pictures\$name.png")
}
Start-Process $dew; Start-Sleep -Milliseconds 900
Say (Card) 'starting it again shows the settings'
Picture 'card1'
Key 0x28; Key 0x20
Say ((Get-Content $settings) -contains 'open_by_itself=no') 'opening by itself can be switched off'
Key 0x28; Key 0x20
Say ((Get-ItemProperty $run).DewTest -eq "`"$dew`" --quiet") 'starting with Windows is written down'
Key 0x20
Say (!(Get-ItemProperty $run).DewTest) 'and taken away again'
Key 0x28; Key 0x28; Key 0x20
Say ((Get-Content $settings) -contains 'screenshots=no' -and (Get-Content $settings) -contains 'downloads=yes') 'one folder can be switched off'
Picture 'card2'
Key 0x1B
Say (!(Card)) 'Esc closes it'
$dews = [C]::FindWindow('DewWaitingTest', [NullString]::Value); $at = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
[void][C]::PostMessage($dews, 0x8003, [IntPtr]((($at.Bottom - 40) -shl 16) -bor ($at.Right - 300)), [IntPtr]0x1007B)
Start-Sleep -Milliseconds 500
$menu = [C]::FindWindow('#32768', [NullString]::Value)
Say ($menu -ne [IntPtr]::Zero) 'right click shows the menu'
[void][C]::PostMessage($dews, 0x1F, [IntPtr]0, [IntPtr]0); Start-Sleep -Milliseconds 400
Say ([C]::FindWindow('#32768', [NullString]::Value) -eq [IntPtr]::Zero) 'and it goes away'
Start-Process $dew; Start-Sleep -Milliseconds 900
Key 0x26; Key 0x20; Start-Sleep -Milliseconds 800
Say ([C]::FindWindow('DewWaitingTest', [NullString]::Value) -eq [IntPtr]::Zero) 'the card can quit Dew'
