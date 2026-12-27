# Нагрузка: окно открыто, в трее, снова открыто дважды.
param([string]$Shot = "$env:TEMP\gpb.png")
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$exe = "$PSScriptRoot\..\dist\GameProBridge.exe"
$p = Start-Process $exe -PassThru
Start-Sleep 5
. "$PSScriptRoot\shot.ps1" -Out $Shot
function Measure-App($label) {
  $p.Refresh(); $c = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 4; $p.Refresh()
  "{0}: {1:n1}% одного ядра, {2:n0} МБ, окно={3}" -f $label, (($p.TotalProcessorTime.TotalMilliseconds - $c) / 40), ($p.PrivateMemorySize64 / 1MB), ([W]::FindWindowW("Window Class", "GamePro Bridge") -ne [IntPtr]::Zero)
}
Measure-App 'открыто'
foreach ($i in 1, 2) {
  $h = [W]::FindWindowW("Window Class", "GamePro Bridge")
  [void][W]::PostMessageW($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 1
  Measure-App "в трее $i"
  Start-Process $exe -Wait; Start-Sleep 2
  Measure-App "снова открыто $i"
}
"процессов: $(@(Get-Process GameProBridge).Count)"
