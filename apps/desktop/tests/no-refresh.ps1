# Fails when the floating sidebar changes the free space of the screen even once: that is what makes
# Windows resize and redraw every maximized app. It uses its own empty data folder.
#   powershell -ExecutionPolicy Bypass -File tests/no-refresh.ps1 -Exe "C:\path\to\team-day.exe"
# With "-Pin space" the sidebar keeps its own space, and this check must fail: that shows it can.
param([Parameter(Mandatory)][string]$Exe, [int]$Port = 9334, [ValidateSet("float", "space")][string]$Pin = "float")
$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies System.Windows.Forms @"
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Windows.Forms;
public class Ear : NativeWindow {
  public static List<string> Heard = new List<string>();
  public struct R { public int L, T, Ri, B; }
  [DllImport("user32.dll")] public static extern bool SystemParametersInfoW(uint a, uint b, out R r, uint c);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  public Ear() { var c = new CreateParams(); c.Caption = "no-refresh"; c.Style = unchecked((int)0x80000000); c.X = -3000; c.Width = 1; c.Height = 1; CreateHandle(c); }
  public static string Area() { R r; SystemParametersInfoW(0x30, 0, out r, 0); return r.L + "," + r.T + "," + r.Ri + "," + r.B; }
  protected override void WndProc(ref Message m) {
    // SPI_SETWORKAREA, a screen change, or a new taskbar.
    if (m.Msg == 0x1A && m.WParam.ToInt64() == 47) Heard.Add("work area " + Area());
    if (m.Msg == 0x7E) Heard.Add("screen changed");
    base.WndProc(ref m);
  }
}
"@
[void][Ear]::SetProcessDpiAwarenessContext([IntPtr](-4))
$ear = New-Object Ear
$last = [Ear]::Area()
$explorer = Get-Process explorer | Sort-Object WorkingSet64 -Descending | Select-Object -First 1
$memory = $explorer.PrivateMemorySize64
$data = Join-Path $env:TEMP ("team-day-check-" + [guid]::NewGuid())
[void](New-Item -ItemType Directory $data)
$env:TEAM_DAY_DATA = $data
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$Port"

function Listen([double]$seconds) {
  $end = [DateTime]::Now.AddSeconds($seconds)
  while ([DateTime]::Now -lt $end) {
    [Windows.Forms.Application]::DoEvents()
    $area = [Ear]::Area()
    if ($area -ne $script:last) { $script:last = $area; [Ear]::Heard.Add("free space is now $area") }
    $explorer.Refresh()
    if ($explorer.PrivateMemorySize64 - $memory -gt 400MB) { $app.Kill(); throw 'Explorer needs far more memory: the app was stopped.' }
    Start-Sleep -Milliseconds 20
  }
}
function Launch([string]$file, [string]$arguments) {
  $info = New-Object Diagnostics.ProcessStartInfo $file, $arguments
  $info.UseShellExecute = $false
  [Diagnostics.Process]::Start($info)
}

$app = Launch $Exe ''
try {
  Listen 4
  $steps = Launch 'node' "`"$PSScriptRoot\no-refresh.mjs`" $Port $Pin"
  while (-not $steps.HasExited) { Listen 0.1 }
  $steps.WaitForExit()
  if ($steps.ExitCode -ne 0) { throw 'The steps did not run to the end.' }
  Listen 3
} finally {
  if (-not $app.HasExited) { $app.Kill(); $app.WaitForExit() }
  Start-Sleep 1
  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
}
if ([Ear]::Heard.Count) { [Ear]::Heard | Select-Object -First 20; Write-Host "FAILED: $([Ear]::Heard.Count) changes"; exit 1 }
Write-Host 'passed: 0 changes of the screen space'
