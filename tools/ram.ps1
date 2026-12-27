# Память и процессор программ за 8 секунд (сумма по процессам).
param([string]$Label, [string[]]$Names)
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$Names = $Names -split ','
function Cpu { (Get-Process $Names -ErrorAction SilentlyContinue | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum }
$c = Cpu; Start-Sleep 8; $cpu = ((Cpu) - $c) / 80
"== $Label, процессор $([math]::Round($cpu, 1))% одного ядра"
foreach ($p in Get-Process $Names -ErrorAction SilentlyContinue) {
  $w = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($p.Id)"
  "{0,-14} диспетчер задач {1,6:n1} МБ | рабочий набор {2,6:n1} | выделено {3,6:n1} | потоков {4}" -f $p.Name, ($w.WorkingSetPrivate / 1MB), ($p.WorkingSet64 / 1MB), ($p.PrivateMemorySize64 / 1MB), $p.Threads.Count
}
