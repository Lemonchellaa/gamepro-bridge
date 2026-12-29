# Память и процессор программ за 8 секунд (сумма по процессам): ram.ps1 'в трее' Stickmorph
# Процессор считается по тактам: обычный счётчик времени идёт шагами по 15 мс и малую нагрузку пропускает.
param([string]$Label, [string[]]$Names)
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type 'using System; using System.Runtime.InteropServices; public class Cycles { [DllImport("kernel32.dll")] public static extern bool QueryProcessCycleTime(IntPtr h, out ulong c); }'
$all = @(Get-Process ($Names -split ',') -ErrorAction SilentlyContinue)
function Get-Cycle { $s = 0.0; foreach ($p in $all) { [uint64]$c = 0; [void][Cycles]::QueryProcessCycleTime($p.Handle, [ref]$c); $s += $c }; $s }
function Get-Time { $s = 0.0; foreach ($p in $all) { $p.Refresh(); $s += $p.TotalProcessorTime.TotalMilliseconds }; $s }
$hz = (Get-CimInstance Win32_Processor | Select-Object -First 1).MaxClockSpeed * 1e6
$c = Get-Cycle; $t = Get-Time; $w = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep 8
$cpu = ((Get-Cycle) - $c) / ($w.Elapsed.TotalSeconds * $hz) * 100
$old = ((Get-Time) - $t) / $w.Elapsed.TotalMilliseconds * 100
"== {0}, процессор {1:n2}% одного ядра (по счётчику времени {2:n1}%)" -f $Label, $cpu, $old
foreach ($p in $all) {
  $m = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($p.Id)"
  "{0,-14} диспетчер задач {1,6:n1} МБ | рабочий набор {2,6:n1} | выделено {3,6:n1} | потоков {4}" -f $p.Name, ($m.WorkingSetPrivate / 1MB), ($p.WorkingSet64 / 1MB), ($p.PrivateMemorySize64 / 1MB), $p.Threads.Count
}
