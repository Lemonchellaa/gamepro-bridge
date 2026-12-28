# Нажатие в окне GamePro Bridge по координатам снимка shot.ps1: click.ps1 -X 565 -Y 570
param([int]$X, [int]$Y)
$tools = $PSScriptRoot
. "$tools\shot.ps1" -Out "$env:TEMP\gpb-click.png" | Out-Null
$l = [IntPtr]((($Y - 31) -shl 16) -bor ($X - 8))
# Без пауз: настоящий курсор не над окном, и Windows сразу присылает «мышь ушла».
# Нажатие всё равно иногда теряется между «нажал» и «отпустил», тогда скрипт нужно повторить.
foreach ($m in 0x200, 0x201, 0x200, 0x201, 0x202) { [void][W]::PostMessageW($h, $m, [IntPtr][int]($m -eq 0x201), $l) }
