# Measures how long the app takes to show its window on Windows, in turns:
#
#   pwsh measure-start.ps1 old=path\old.exe new=path\new.exe
#
# The first start of each is told apart, as Windows has to read it from the disk.
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
public static class Starts {
    delegate bool Each(IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr l);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr w);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr w, StringBuilder s, int n);
    // Milliseconds until the window is shown, which is after its first frame.
    public static long Time(string exe) {
        var watch = Stopwatch.StartNew();
        var app = Process.Start(new ProcessStartInfo(exe) { UseShellExecute = false });
        try {
            while (watch.ElapsedMilliseconds < 30000) {
                bool shown = false;
                EnumWindows((w, l) => {
                    uint pid; GetWindowThreadProcessId(w, out pid);
                    if (pid != app.Id || !IsWindowVisible(w)) return true;
                    var title = new StringBuilder(200); GetWindowText(w, title, 200);
                    shown = title.ToString().Contains("Runpukone");
                    return !shown;
                }, IntPtr.Zero);
                if (shown) return watch.ElapsedMilliseconds;
                if (app.HasExited) throw new Exception("it ended with code " + app.ExitCode);
                Thread.Sleep(2);
            }
            throw new Exception("no window");
        } finally { if (!app.HasExited) { app.Kill(); app.WaitForExit(); } }
    }
}
'@
$env:RUNPUKONE_RECOVERY_FOLDER = Join-Path ([IO.Path]::GetTempPath()) "start-$PID"
$apps = $args | ForEach-Object { $name, $exe = $_ -split '=', 2; [pscustomobject]@{ Name = $name; Exe = $exe; Times = @() } }
foreach ($i in 0..10) {
    foreach ($app in $apps) { $app.Times += [Starts]::Time($app.Exe); Start-Sleep -Milliseconds 500 }
}
foreach ($app in $apps) {
    $later = $app.Times[1..10] | Sort-Object
    $size = (Get-Item $app.Exe).Length / 1MB
    '{0,-8} {1:0.0} MB: first {2} ms, then median {3} ms (from {4} to {5})' -f $app.Name, $size, $app.Times[0], (($later[4] + $later[5]) / 2), $later[0], $later[9]
}
