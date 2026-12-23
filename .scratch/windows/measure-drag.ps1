# Drags windows by the title bar on Windows, and measures how far they fall behind
# the pointer. Also measures how long the app takes to start.
#
#   pwsh measure-drag.ps1 old=path\old.exe new=path\new.exe
#
# Don't touch the mouse meanwhile.
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;
public static class Drag {
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] struct MOUSE { public int dx, dy; public uint data, flags, time; public IntPtr extra; }
    [StructLayout(LayoutKind.Sequential)] struct INPUT { public uint type; public MOUSE mouse; }
    [DllImport("user32.dll")] static extern uint SendInput(uint n, INPUT[] inputs, int size);
    [DllImport("user32.dll")] static extern bool GetCursorPos(out POINT p);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr w, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr w);
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr w, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr w);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr w, IntPtr dc);
    [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc, int x, int y);
    [DllImport("winmm.dll")] static extern uint timeBeginPeriod(uint ms);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT p);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr w, uint kind);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr w, System.Text.StringBuilder s, int n);
    [DllImport("user32.dll")] static extern bool SystemParametersInfo(uint what, uint a, ref int b, uint save);
    [DllImport("user32.dll", EntryPoint = "SystemParametersInfo")] static extern bool SetParameter(uint what, uint a, IntPtr b, uint save);
    // Whether windows move while they are dragged, and not only once they are let go.
    public static bool ShowsContents() { int on = 0; SystemParametersInfo(0x26, 0, ref on, 0); return on != 0; }
    // Until the user signs out.
    public static void ShowContents(bool on) { SetParameter(0x25, on ? 1u : 0u, IntPtr.Zero, 0); }
    static void Mouse(int dx, int dy, uint flags) {
        var i = new INPUT[1]; i[0].mouse.dx = dx; i[0].mouse.dy = dy; i[0].mouse.flags = flags;
        SendInput(1, i, Marshal.SizeOf(typeof(INPUT)));
    }
    static uint Pixel(int x, int y) { var dc = GetDC(IntPtr.Zero); var c = GetPixel(dc, x, y); ReleaseDC(IntPtr.Zero, dc); return c; }
    delegate bool Each(IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr l);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr w);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint pid);
    // The app's window. It has hidden ones too, which .NET may take for it.
    public static IntPtr Window(Process p) {
        var found = IntPtr.Zero;
        EnumWindows((w, l) => {
            uint pid; GetWindowThreadProcessId(w, out pid);
            var title = new System.Text.StringBuilder(200); GetWindowText(w, title, 200);
            if (pid == p.Id && IsWindowVisible(w) && title.ToString().Contains("Runpukone")) found = w;
            return found == IntPtr.Zero;
        }, IntPtr.Zero);
        return found;
    }
    // Milliseconds until the window is there, and until the app has drawn its background.
    public static string Start(Process p, Stopwatch watch) {
        IntPtr w;
        while ((w = Window(p)) == IntPtr.Zero && watch.ElapsedMilliseconds < 60000) Thread.Sleep(5);
        long shown = watch.ElapsedMilliseconds; RECT r;
        while (watch.ElapsedMilliseconds < 60000) {
            GetWindowRect(w, out r);
            uint c = Pixel(r.L + 14, r.T + 60);
            if ((c & 255) < 40 && c != 0) break;
            Thread.Sleep(5);
        }
        return shown + " ms, drawn after " + watch.ElapsedMilliseconds + " ms";
    }
    public static string Run(IntPtr w, double seconds) {
        timeBeginPeriod(1);
        SetWindowPos(w, new IntPtr(-1), 20, 20, 0, 0, 1); // on top of all
        SetForegroundWindow(w); Thread.Sleep(500);
        RECT r0, r; POINT c0, c;
        GetWindowRect(w, out r0);
        SetCursorPos(r0.L + 300, r0.T + 15); Thread.Sleep(300);
        GetCursorPos(out c0);
        var under = GetAncestor(WindowFromPoint(c0), 2);
        if (under != w) {
            var title = new System.Text.StringBuilder(200); GetWindowText(under, title, 200);
            throw new Exception("another window is in the way: " + title);
        }
        Mouse(0, 0, 2); Thread.Sleep(50);
        var behind = new List<double>(); var places = 0; int lastX = r0.L, lastY = r0.T; int far = 0;
        var watch = Stopwatch.StartNew(); double next = 0; int i = 0;
        while (watch.Elapsed.TotalSeconds < seconds) {
            Mouse((i / 25) % 2 == 0 ? 4 : -4, (i / 25) % 2 == 0 ? 2 : -2, 1); i++;
            next += 8;
            while (watch.Elapsed.TotalMilliseconds < next) {
                Thread.Sleep(1); GetWindowRect(w, out r);
                if (r.L != lastX || r.T != lastY) { places++; lastX = r.L; lastY = r.T; }
            }
            GetCursorPos(out c); GetWindowRect(w, out r);
            double x = (c.X - c0.X) - (r.L - r0.L), y = (c.Y - c0.Y) - (r.T - r0.T);
            behind.Add(Math.Sqrt(x * x + y * y)); far = Math.Max(far, r.L - r0.L);
        }
        Mouse(0, 0, 4); Thread.Sleep(300);
        if (far < 20) {
            GetWindowRect(w, out r);
            throw new Exception("the window didn't follow, and ended " + (r.L - r0.L) + " px away");
        }
        behind.Sort();
        return string.Format("behind: median {0:0.0} px, 95% {1:0.0} px, most {2:0.0} px; {3:0} moves a second; went {4} px",
            behind[behind.Count / 2], behind[behind.Count * 95 / 100], behind.Last(), places / seconds, far);
    }
}
'@
[void][Drag]::SetProcessDpiAwarenessContext([IntPtr](-4))
$contents = [Drag]::ShowsContents()
"Windows showed the contents of a dragged window: $contents"
[Drag]::ShowContents($true)
Add-Type -AssemblyName System.Windows.Forms
$env:RUNPUKONE_RECOVERY_FOLDER = Join-Path ([IO.Path]::GetTempPath()) "drag-$PID"

# A window that draws nothing, to compare with.
$plain = Start-Process pwsh -PassThru -ArgumentList '-NoProfile', '-Command', '"Add-Type -A System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.Text = ''Plain window''; $f.Width = 960; $f.Height = 700; [void]$f.ShowDialog()"'
Start-Sleep 6
Add-Type 'using System; using System.Runtime.InteropServices; public static class Find { [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t); }'
$window = [Find]::FindWindow([NullString]::Value, 'Plain window')
foreach ($i in 1..2) { "plain window          $([Drag]::Run($window, 3))" }
Stop-Process $plain

foreach ($arg in $args) {
    $name, $exe = $arg -split '=', 2
    foreach ($i in 1..2) {
        $watch = [Diagnostics.Stopwatch]::StartNew()
        $app = Start-Process $exe -PassThru
        "$name start $i           window after $([Drag]::Start($app, $watch))"
        Start-Sleep 2
        "$name, stopped           $([Drag]::Run([Drag]::Window($app), 3))"
        [Windows.Forms.SendKeys]::SendWait(' ')
        Start-Sleep 1
        "$name, playing           $([Drag]::Run([Drag]::Window($app), 3))"
        Stop-Process $app
        Start-Sleep 1
    }
}
[Drag]::ShowContents($contents)
