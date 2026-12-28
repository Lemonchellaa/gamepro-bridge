# Ставит свежую сборку вместо работающей: restart.ps1 [-Tray]. Запускать из обычного терминала.
param([switch]$Tray)
$dist = "$PSScriptRoot\..\dist"
$old = Get-Process GameProBridge -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq (Resolve-Path "$dist\GameProBridge.exe").Path }
if ($old) { $old | Stop-Process; $old | Wait-Process -Timeout 10 }
# Windows отпускает файл не сразу после закрытия программы.
foreach ($i in 1..20) {
  try { Copy-Item "$PSScriptRoot\..\target\release\GameProBridge.exe" "$dist\GameProBridge.exe" -Force -ErrorAction Stop; $done = $true; break } catch { Start-Sleep -Milliseconds 300 }
}
if (-not $done) { "файл занят, запускаю прежнюю сборку" }
if ($Tray) { Start-Process "$dist\GameProBridge.exe" -ArgumentList --tray } else { Start-Process "$dist\GameProBridge.exe" }
