# Starts PlayPause Key if needed and measures 20 idle seconds of the part that stays running.
$exe = Join-Path $PSScriptRoot '..\PlayPauseKey.exe'
if (!(Get-Process PlayPauseKey -EA SilentlyContinue)) { Start-Process $exe '--background'; Start-Sleep 4 }
Add-Type -Namespace N -Name C -MemberDefinition @'
[DllImport("kernel32")] public static extern bool QueryProcessCycleTime(IntPtr h, out ulong c);
[DllImport("kernel32")] public static extern IntPtr OpenProcess(uint access, bool inherit, uint id);
[DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, IntPtr t);
[DllImport("user32")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint id);
'@
function Row($p) {
  $w = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($p.Id)"
  '{0} (pid {1}): private working set {2:N2} MB (Task Manager "Memory"), total working set {3:N2} MB, private commit {4:N2} MB, {5} threads, {6} handles' -f $p.Name, $p.Id, ($w.WorkingSetPrivate/1MB), ($p.WorkingSet64/1MB), ($p.PrivateMemorySize64/1MB), $p.Threads.Count, $p.HandleCount
}
# The background part, not the settings window.
[uint32]$id = 0; [void][N.C]::GetWindowThreadProcessId([N.C]::FindWindow("PlayPauseKey.Background", 0), [ref]$id)
$p = Get-Process -Id $id
$h = [N.C]::OpenProcess(0x1000, $false, $id)  # limited access, so it also works on an elevated copy
[uint64]$a = 0; [uint64]$b = 0
if (![N.C]::QueryProcessCycleTime($h, [ref]$a)) { throw "Could not read the CPU counter" }
Start-Sleep 20
$p.Refresh(); [void][N.C]::QueryProcessCycleTime($h, [ref]$b)
Row $p
$hz = (Get-CimInstance Win32_Processor).MaxClockSpeed * 1e6
'CPU over 20 s: {0:N0} cycles = {1:N6}% of one core (lifetime {2:N0})' -f ($b - $a), (100 * ($b - $a) / $hz / 20), $b
$pt = Get-Process PowerToys* -EA SilentlyContinue
if ($pt) { $pt | ForEach-Object { Row $_ } } else { 'PowerToys is not running, so there is nothing to compare.' }
