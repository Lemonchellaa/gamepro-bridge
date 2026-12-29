# Снимки окна в разных состояниях без геймпада: looks.ps1 -Dir папка -Set 'a:battery=20 dark=0','b:link=none'
param([Parameter(Mandatory)][string]$Dir, [Parameter(Mandatory)][string[]]$Set)
Add-Type -AssemblyName System.Drawing
$exe = "$PSScriptRoot\..\target\debug\Stickmorph.exe"   # cargo build --features demo
$Dir = (New-Item -ItemType Directory -Force $Dir).FullName
$runs = foreach ($s in $Set) {
  $name, $state = $s -split ':', 2
  $env:STICKMORPH_DEMO = "$state out=$Dir\$name.bmp"
  @{ Name = $name; Frames = [regex]::Match($state, 'frames=(\d+)').Groups[1].Value; Process = Start-Process $exe -PassThru }
}
Remove-Item Env:STICKMORPH_DEMO
foreach ($r in $runs) {
  if (-not $r.Process.WaitForExit(30000)) { $r.Process.Kill(); "$($r.Name): не дождался снимка"; continue }
  if ($s = $r.Frames) { "$($r.Name): $s кадров"; continue }
  $b = [Drawing.Image]::FromFile("$Dir\$($r.Name).bmp"); $b.Save("$Dir\$($r.Name).png"); "$($r.Name): $($b.Width)x$($b.Height)"; $b.Dispose()
}
