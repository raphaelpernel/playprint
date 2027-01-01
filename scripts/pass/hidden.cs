// A Windows desktop that nobody sees, for the real pages of the installer: see
// test-real.ps1. It is never switched to. What starts there has its windows there, and
// they get neither the foreground, the mouse nor the keyboard of the player.
//
// Written for the C# 5 compiler of Windows PowerShell.
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class Hidden {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Startup {
    public int Size; public string A, Desktop, Title; public int X, Y, W, H, CharsX, CharsY, Fill, Flags; public short Show, More; public IntPtr B, In, Out, Error;
  }
  [StructLayout(LayoutKind.Sequential)] struct Made { public IntPtr Process, Thread; public int Pid, Tid; }
  delegate bool Each(IntPtr window, IntPtr state);
  [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateDesktop(string name, IntPtr device, IntPtr mode, int flags, uint access, IntPtr security);
  [DllImport("user32.dll", SetLastError = true)] static extern bool SetThreadDesktop(IntPtr desktop);
  [DllImport("user32.dll")] static extern IntPtr GetThreadDesktop(uint thread);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool GetUserObjectInformation(IntPtr one, int kind, StringBuilder text, int size, out int needed);
  [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcess(string file, StringBuilder line, IntPtr a, IntPtr b, bool inherit, uint flags, IntPtr environment, string folder, ref Startup how, out Made made);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
  [DllImport("user32.dll")] static extern bool EnumDesktopWindows(IntPtr desktop, Each each, IntPtr state);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr w);
  [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr w);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr w);
  [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr w, int id);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);

  static IntPtr desktop, his;
  static string name;
  static Thread watch;
  static volatile bool over;
  // How many times a window of ours was on his desktop, or in front there; and looks.
  public static volatile int Seen, Looks;
  // The scale of the last window that was pressed: 96 is 100 %.
  public static uint Dpi;

  static string NameOf(IntPtr one) { var s = new StringBuilder(256); int n; GetUserObjectInformation(one, 2, s, 512, out n); return s.ToString(); }

  // This thread works there from now on. It must not have had a window before.
  public static void Enter() {
    his = GetThreadDesktop(GetCurrentThreadId());
    name = "playprint-pages-" + Process.GetCurrentProcess().Id;
    desktop = CreateDesktop(name, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
    if (desktop == IntPtr.Zero) throw new Win32Exception();
    if (!SetThreadDesktop(desktop)) throw new Win32Exception();
    Check();
    // Another thread stays on his desktop, and only looks.
    watch = new Thread(() => {
      while (!over) {
        var ours = new HashSet<int>(Own.Pids());
        uint pid; GetWindowThreadProcessId(GetForegroundWindow(), out pid);
        bool bad = ours.Contains((int)pid);
        EnumDesktopWindows(his, (w, _) => { uint one; GetWindowThreadProcessId(w, out one); if (ours.Contains((int)one) && IsWindowVisible(w)) bad = true; return true; }, IntPtr.Zero);
        if (bad) { Seen++; Own.Close(); }
        Looks++;
        Thread.Sleep(10);
      }
    });
    watch.IsBackground = true; watch.Start();
  }
  public static void Leave() { over = true; if (watch != null) watch.Join(2000); }
  static void Check() {
    if (NameOf(GetThreadDesktop(GetCurrentThreadId())) != name) throw new InvalidOperationException("Not on the hidden desktop.");
  }

  // With its windows there, and those of all that it starts.
  public static Process Start(string file, string options) {
    Check();
    var how = new Startup(); how.Size = Marshal.SizeOf(how); how.Desktop = "WinSta0\\" + name;
    Made made;
    if (!CreateProcess(file, new StringBuilder("\"" + file + "\" " + options), IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref how, out made)) throw new Win32Exception();
    var one = Process.GetProcessById(made.Pid);
    var keep = one.Handle;
    CloseHandle(made.Thread); CloseHandle(made.Process);
    return one;
  }
  // The main button of a page, or "Annuler": what a click sends, and nothing else.
  public static bool Press(IntPtr window, int button) {
    Check();
    if (!Own.Holds(window)) return false;
    Dpi = GetDpiForWindow(window);
    IntPtr one = GetDlgItem(window, button);
    return one != IntPtr.Zero && IsWindowVisible(one) && IsWindowEnabled(one) && PostMessage(window, 0x111, (IntPtr)button, one);
  }
}
