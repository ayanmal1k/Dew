# Opens one kind of Windows file window and prints what it was given.
param([string]$kind)
Add-Type -AssemblyName System.Windows.Forms
$d = switch ($kind) {
  'folder' { New-Object Windows.Forms.FolderBrowserDialog }
  'save'   { New-Object Windows.Forms.SaveFileDialog -Property @{ OverwritePrompt = $false } }
  default  { New-Object Windows.Forms.OpenFileDialog -Property @{ AutoUpgradeEnabled = ($kind -ne 'old') } }
}
$r = $d.ShowDialog()
[Console]::OutputEncoding = [Text.Encoding]::UTF8
"$r|$($d.FileName)"
