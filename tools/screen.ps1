# Снимок окна вместе с тем, что просвечивает сквозь него: screen.ps1 -Out a.png
param([string]$Out = "screen.png")
. "$PSScriptRoot\shot.ps1" -Out $Out | Out-Null
# Поверх остальных окон, чтобы в снимок не попало чужое; активным, иначе Windows убирает размытие.
Add-Type -Namespace X -Name P -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);'
[void][X.P]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 3)
[void](New-Object -ComObject WScript.Shell).AppActivate("GamePro Bridge")
Start-Sleep -Milliseconds 900
$i = New-Object Drawing.Bitmap $b.Width, $b.Height
$g = [Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($r.L, $r.T, 0, 0, $i.Size); $i.Save($Out)
[void][X.P]::SetWindowPos($h, [IntPtr](-2), 0, 0, 0, 0, 3)
"$($i.Width)x$($i.Height)"
