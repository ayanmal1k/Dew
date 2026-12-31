# Installs, updates and removes a test Dew in a folder of its own. Every line says ok or no.
param([string]$dew)
$tmp = Join-Path $env:TEMP "dew-setup-$PID"; New-Item -ItemType Directory $tmp | Out-Null
$env:DEW_TEST = $tmp; $env:DEW_FOLDERS = $tmp
$list = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\DewTest'; $program = "$tmp\programs\Dew\Dew.exe"
$script:bad = 0
function Say($good, $what) { if (!$good) { $script:bad++ }; "$(if ($good) { 'ok' } else { 'no' }) $what" }
# -Wait would also wait for the Dew that setup starts
function Run($what, $with = '') { $p = if ($with) { Start-Process $what $with -PassThru } else { Start-Process $what -PassThru }; if (!$p.WaitForExit(15000)) { "no $what did not finish"; $script:bad++ } }
function Running { @(Get-Process Dew -ErrorAction SilentlyContinue | Where-Object Path -eq $program) }
Copy-Item $dew "$tmp\Dew-Setup (1).exe"; Set-Content "$tmp\Dew-Setup (1).exe" -Stream Zone.Identifier "[ZoneTransfer]`r`nZoneId=3"
$t = Get-Date; Run "$tmp\Dew-Setup (1).exe"; $ms = [int]((Get-Date) - $t).TotalMilliseconds
Start-Sleep 1
Say ((Get-FileHash $program).Hash -eq (Get-FileHash $dew).Hash) "installed in $ms ms"
Say ((Running).Count -eq 1) 'and started'
Say (!(Get-Item $program -Stream Zone.Identifier -ErrorAction SilentlyContinue)) 'Windows does not ask again at every start'
$link = (New-Object -ComObject WScript.Shell).CreateShortcut("$tmp\start menu\Dew.lnk")
Say ($link.TargetPath -eq $program) 'in the Start menu'
$entry = Get-ItemProperty $list -ErrorAction SilentlyContinue
Say ($entry.DisplayName -eq 'Dew' -and $entry.UninstallString -eq "`"$program`" --uninstall") 'in the list of installed apps'
$first = (Running).Id; Set-Content "$tmp\settings.txt" 'desktop=no'
Run "$tmp\Dew-Setup (1).exe"; Start-Sleep 1
Say ((Running).Count -eq 1 -and (Running).Id -ne $first) 'installing again replaces the running one'
Say ((Get-Content "$tmp\settings.txt") -contains 'desktop=no') 'and keeps the settings'
Run $program '--uninstall --quiet'; Start-Sleep 1
Say ((Running).Count -eq 0) 'removing stops it'
Say (!(Test-Path "$tmp\programs\Dew") -and !(Test-Path "$tmp\start menu\Dew.lnk") -and !(Test-Path $list) -and !(Test-Path "$tmp\settings.txt")) 'and leaves nothing behind'
Running | Stop-Process
Remove-Item $tmp, "$env:TEMP\dew-removed-*.exe" -Recurse -Force -ErrorAction SilentlyContinue
exit $script:bad
