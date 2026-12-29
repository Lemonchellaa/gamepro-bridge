# Клавиши в окно Stickmorph, не мешая тому, кто за компьютером: keys.ps1 -Keys Tab,Tab,Enter
param([string[]]$Keys)
. "$PSScriptRoot\shot.ps1" -Out "$env:TEMP\stickmorph-keys.png" | Out-Null
$codes = @{ Tab = 0x09, 0x0F; Enter = 0x0D, 0x1C; Escape = 0x1B, 0x01; Space = 0x20, 0x39 }
function Send($m, $w, $l = 0) { [void][W]::PostMessageW($h, $m, [IntPtr]$w, [IntPtr]$l) }
# Без фокуса окно клавиши не принимает, поэтому сообщаем о нём только этому окну.
Send 0x86 1; Send 0x07 0; Start-Sleep -Milliseconds 200
foreach ($k in $Keys) {
  $vk, $scan = $codes[$k]
  Send 0x100 $vk (1 -bor ($scan -shl 16)); Start-Sleep -Milliseconds 60
  Send 0x101 $vk (0xC0000001L -bor ($scan -shl 16)); Start-Sleep -Milliseconds 80
}
. "$PSScriptRoot\shot.ps1" -Out "$env:TEMP\stickmorph-keys.png"
Send 0x08 0; Send 0x86 0
