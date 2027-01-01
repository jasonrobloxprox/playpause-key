# Sends real key events to a focused test window and checks what gets through.
# Play/Pause presses are counted and then blocked, so your music isn't touched.
# Run:  powershell -ExecutionPolicy Bypass -File tests\remap.ps1
param([switch]$FocusOnly)  # just the checks that need the test window focused, about 4 seconds
$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot '..\PlayPauseKey.exe' | Resolve-Path | ForEach-Object Path
$ini = Join-Path (Split-Path $exe) 'settings.ini'
if (Get-Process PlayPauseKey -EA SilentlyContinue) { throw 'Quit PlayPause Key first.' }
Add-Type -ReferencedAssemblies System.Windows.Forms,System.Drawing -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Windows.Forms;
public class Probe : Form, IMessageFilter {
  [StructLayout(LayoutKind.Sequential)] struct KB { public uint vk, scan, flags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Explicit, Size=40)] struct INPUT { [FieldOffset(0)] public uint type; [FieldOffset(8)] public ushort vk; [FieldOffset(10)] public ushort scan; [FieldOffset(12)] public uint flags; }
  delegate IntPtr Proc(int c, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern IntPtr SetWindowsHookEx(int id, Proc p, IntPtr m, uint t);
  [DllImport("user32")] static extern IntPtr CallNextHookEx(IntPtr h, int c, IntPtr w, IntPtr l);
  [DllImport("kernel32", CharSet=CharSet.Unicode)] static extern IntPtr GetModuleHandle(string n);
  [DllImport("user32")] static extern uint SendInput(uint n, INPUT[] i, int s);
  [DllImport("user32")] static extern short GetAsyncKeyState(int k);
  [DllImport("user32", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] public static extern bool RegisterHotKey(IntPtr h, int id, uint mod, uint vk);
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  public int Media; public List<string> Seen = new List<string>(), Passed = new List<string>(); Proc keep;
  public Probe() {
    Text = "PlayPause Key test"; TopMost = true; StartPosition = FormStartPosition.CenterScreen; Width = 420; Height = 120;
    keep = (c, w, l) => {
      if (c == 0) { var k = (KB)Marshal.PtrToStructure(l, typeof(KB));
        if (k.vk == 0xB3) { if ((k.flags & 0x80) == 0) Media++; return (IntPtr)1; }
        Passed.Add(k.vk.ToString("X2") + ((k.flags & 0x80) == 0 ? "+" : "-")); }
      return CallNextHookEx(IntPtr.Zero, c, w, l); };
    Application.AddMessageFilter(this); Controls.Add(new TextBox { Dock = DockStyle.Fill });
    SetWindowsHookEx(13, keep, GetModuleHandle(null), 0);
  }
  // Every message queued for this thread, before any control handles it.
  public bool PreFilterMessage(ref Message m) { if (m.Msg == 0x100 || m.Msg == 0x104) Seen.Add(((int)m.WParam).ToString("X2")); return false; }
  [DllImport("user32")] static extern IntPtr GetFocus();
  public string Focus2 { get { return "foreground=" + GetForegroundWindow() + " focus=" + GetFocus() + " me=" + Handle; } }
  public void Wait(int ms) { var e = Environment.TickCount + ms; while (Environment.TickCount < e) { Application.DoEvents(); System.Threading.Thread.Sleep(2); } }
  [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32")] static extern bool GetLastInputInfo(uint[] i);
  public void WaitForQuiet() { var i = new uint[] { 8, 0 }; for (int n = 0; n < 200; n++) { GetLastInputInfo(i); if ((uint)Environment.TickCount - i[1] > 1000) return; Wait(100); } throw new Exception("You are using the PC: try again in a moment"); }
  // Never type into someone else's window.
  public void TakeFocus() { for (int n = 0; n < 5 && !Focused2; n++) { ShowWindow(Handle, 6); Wait(150); ShowWindow(Handle, 9); Activate(); Wait(250); } if (!Focused2) throw new Exception("Test window lost focus, so no more keys were sent"); }
  public void Key(ushort scan, bool ext, bool up) { if (!Focused2) throw new Exception("Test window lost focus, so no more keys were sent"); var i = new INPUT[1]; i[0].type = 1; i[0].scan = scan; i[0].flags = 8u | (ext ? 1u : 0) | (up ? 2u : 0); SendInput(1, i, 40); Wait(25); }
  public void Tap(ushort scan, bool ext) { Key(scan, ext, false); Key(scan, ext, true); }
  public void Clear() { Wait(60); Media = 0; Seen.Clear(); Passed.Clear(); }
  public bool Down(int k) { return GetAsyncKeyState(k) < 0; }
  public bool Focused2 { get { return GetForegroundWindow() == Handle; } }
}
'@
$script:bad = 0
function Check($what, $ok, $info) { if (!$ok) { $script:bad++ }; '{0}  {1}   [{2}]' -f $(if ($ok) {'PASS'} else {'FAIL'}), $what, $info }
function Info { "play/pause=$($p.Media) window saw=$($p.Seen -join ',') past the app=$($p.Passed -join ',')" }
function Use($text) { Set-Content $ini $text; $script:status = [int][Probe]::SendMessage([Probe]::FindWindow('PlayPauseKey.Background', $null), 0x8001, 0, 0); $p.Clear() }
$saved = if (Test-Path $ini) { Get-Content $ini -Raw }
$p = New-Object Probe; $p.WaitForQuiet(); $p.Show(); $p.TakeFocus()
try {
  # Baseline: proves the probe can see Right Alt when nothing blocks it.
  $p.Clear(); $p.Tap(0x38, $true); $p.Wait(80)
  Check 'Baseline: without the app, Right Alt reaches the window' ($p.Seen.Count -gt 0 -and $p.Media -eq 0) (Info)
  $p.Tap(0x01, $false)
  Set-Content $ini "key=0xA5`r`nname=Right Alt`r`non=1"
  Start-Process $exe '--background'; $p.Wait(800); $p.TakeFocus(); $p.Clear()
  Check 'Test window has focus' $p.Focused2 $p.Focus2
  $p.Tap(0x38, $true); $p.Wait(80)
  Check 'Right Alt: one play/pause, nothing leaks (no Alt, no fake Ctrl)' ($p.Media -eq 1 -and !$p.Seen.Count -and !$p.Passed.Count) (Info)
  Check 'No modifier left stuck down' (!$p.Down(0xA5) -and !$p.Down(0xA2)) ''
  if (!$FocusOnly) {
  $p.Clear(); 1..40 | % { $p.Key(0x38, $true, $false) }; $p.Key(0x38, $true, $true); $p.Wait(80)
  Check 'Held for 40 repeats: one play/pause' ($p.Media -eq 1 -and !$p.Seen.Count) (Info)
  $p.Clear(); 1..10 | % { $p.Tap(0x38, $true) }; $p.Wait(80)
  Check '10 quick presses: 10' ($p.Media -eq 10) (Info)
  $p.Clear(); $p.Key(0x38, $true, $false); $p.Wait(1700); $p.Tap(0x38, $true); $p.Wait(80)
  Check 'Release missed (as when locking): next press still works' ($p.Media -eq 2) (Info)
  }
  $p.Clear(); $p.Tap(0x1E, $false); $p.Tap(0x1D, $false); $p.Wait(80)
  Check 'Other keys (A, Left Ctrl) are untouched' ($p.Media -eq 0 -and ($p.Seen -join ',') -eq '41,11') (Info)
  if (!$FocusOnly) {
  Start-Process $exe '--background'; $p.Wait(600)
  Check 'Second copy exits' (@(Get-Process PlayPauseKey).Count -eq 1) ''
  $h = [Probe]::FindWindow('PlayPauseKey.Background', $null)
  [void][Probe]::SendMessage($h, 0x2B1, 8, 0); [void][Probe]::SendMessage($h, 0x218, 0x12, 0); $p.Clear(); $p.Tap(0x38, $true); $p.Wait(80)
  Check 'After simulated unlock and wake messages: still one' ($p.Media -eq 1 -and !$p.Seen.Count) (Info)
  }
  Use "key=0xA5`r`nname=Right Alt`r`non=0"; $p.Tap(0x38, $true); $p.Wait(80)
  Check 'Turned off: Right Alt is normal again' ($status -eq 1 -and $p.Media -eq 0 -and $p.Seen.Count -gt 0) (Info)
  $p.Tap(0x01, $false)
  Use "key=0x78`r`nname=F9`r`non=1"; 1..20 | % { $p.Key(0x43, $false, $false) }; $p.Key(0x43, $false, $true); $p.Wait(80)
  Check 'F9 (RegisterHotKey), held: one play/pause, window sees nothing' ($status -eq 2 -and $p.Media -eq 1 -and !$p.Seen.Count) (Info)
  [void][Probe]::RegisterHotKey($p.Handle, 5, 0, 0x77); Use "key=0x77`r`nname=F8`r`non=1"
  Check 'Key owned by another app is reported' ($status -eq 3) "status=$status"
  [void][Probe]::SendMessage([Probe]::FindWindow('PlayPauseKey.Background', $null), 0x10, 0, 0); $p.Wait(500)
  Check 'Quit ends the process' (!(Get-Process PlayPauseKey -EA SilentlyContinue)) ''
} finally {
  [void][Probe]::SendMessage([Probe]::FindWindow('PlayPauseKey.Background', $null), 0x10, 0, 0); Start-Sleep -Milliseconds 300
  $p.Close()
  if ($saved) { Set-Content $ini $saved -NoNewline } else { Remove-Item $ini -EA SilentlyContinue }
}
"$script:bad failed"
exit $script:bad
