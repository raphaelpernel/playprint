// What the validations ask of Windows. Every click and key goes through
// Guard.Do, see guard.cs. Written for the C# 5 compiler of Windows PowerShell.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text;

public static class Win {
  public struct Rect { public int L, T, R, B; }
  struct Pt { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] struct Monitor { public int Size; public Rect All, Work; public uint Flags; }
  delegate bool Each(IntPtr window, IntPtr state);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr state);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr w, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
  [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr w);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr w);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern uint GetDoubleClickTime();
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "SendMessageW")] public static extern IntPtr SetText(IntPtr w, uint m, IntPtr a, string text);
  [DllImport("user32.dll")] static extern IntPtr SendMessageTimeout(IntPtr w, uint m, IntPtr a, IntPtr b, uint flags, uint ms, out IntPtr answer);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32.dll")] public static extern int GetMenuItemCount(IntPtr menu);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetMenuString(IntPtr menu, uint i, StringBuilder s, int n, uint f);
  [DllImport("user32.dll")] public static extern bool GetMenuItemRect(IntPtr w, IntPtr menu, uint i, out Rect r);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr w, out Rect r);
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr w, out Rect r);
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr w, ref Pt p);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr w, IntPtr after, int x, int y, int cx, int cy, uint flags);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr w, IntPtr dc, uint flags);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Pt p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr w, uint kind);
  [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr w, int index);
  [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr w, uint kind);
  [DllImport("user32.dll")] static extern bool GetMonitorInfo(IntPtr monitor, ref Monitor info);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr w, int kind, out int value, int size);
  [DllImport("dwmapi.dll", EntryPoint = "DwmGetWindowAttribute")] static extern int DwmFrame(IntPtr w, int kind, out Rect value, int size);
  [DllImport("shell32.dll")] static extern int SHQueryUserNotificationState(out int state);

  static string ClassOf(IntPtr w) {
    var s = new StringBuilder(128); GetClassName(w, s, 128); return s.ToString();
  }
  public static IntPtr Find(int pid, string name, bool visible) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((w, _) => {
      if (Owner(w) != pid || ClassOf(w) != name || (visible && !IsWindowVisible(w))) return true;
      found = w; return false;
    }, IntPtr.Zero);
    return found;
  }
  public static uint Owner(IntPtr w) { uint pid; GetWindowThreadProcessId(w, out pid); return pid; }

  // The one behind the icons, for the tests: a window that is never ours.
  [DllImport("user32.dll", EntryPoint = "GetShellWindow")] public static extern IntPtr Desktop();

  public static bool Focus(IntPtr w) {
    Guard.Check();
    if (!Own.Holds(w)) return false;
    Own.Bring(w); Guard.Rest(150);
    return GetForegroundWindow() == w;
  }

  static void MoveTo(int x, int y) {
    Guard.Do(() => Hand.One.Move(x, y));
  }
  // Right before a button is pressed: what is under the hand must be ours.
  static void Need(int x, int y) {
    var p = new Pt(); p.X = x; p.Y = y;
    if (!Own.Holds(GetAncestor(WindowFromPoint(p), 2))) Guard.Halt("nothing of this pass is under the mouse. Nothing was pressed.");
  }
  static void Tap(int x, int y, int which) {
    Guard.Do(() => { Need(x, y); Hand.One.Tap(which); });
  }
  public static void Click(int x, int y, bool right) {
    MoveTo(x, y); Guard.Rest(250);
    Tap(x, y, right ? 2 : 1);
  }
  public static void DoubleClick(int x, int y) {
    // Not taken with the click before.
    MoveTo(x, y); Guard.Rest((int)GetDoubleClickTime() + 100);
    Tap(x, y, 1); Guard.Rest(60); Tap(x, y, 1);
  }
  public static void PutCursor(int x, int y) { MoveTo(x, y); }
  public static void Drag(int x, int y, int dx, int dy) {
    MoveTo(x, y); Guard.Rest(250);
    Guard.Do(() => { Need(x, y); Hand.Down(1); }); Guard.Rest(150);
    for (int i = 1; i <= 12; i++) { MoveTo(x + dx * i / 12, y + dy * i / 12); Guard.Rest(25); }
    Guard.Rest(150);
    Guard.Do(() => Hand.Up(1)); Guard.Rest(300);
  }

  // What is seen of the window, without its invisible borders.
  public static Rect Frame(IntPtr w) {
    Rect r; if (DwmFrame(w, 9, out r, 16) != 0) GetWindowRect(w, out r); return r;
  }
  public static Rect Client(IntPtr w) {
    Rect r; GetClientRect(w, out r); var p = new Pt(); ClientToScreen(w, ref p);
    r.L += p.X; r.R += p.X; r.T += p.Y; r.B += p.Y; return r;
  }
  // Its page takes exactly this size. Neither focus nor order change.
  public static void Resize(IntPtr w, int width, int height) {
    Rect r, c; GetWindowRect(w, out r); GetClientRect(w, out c);
    SetWindowPos(w, IntPtr.Zero, 0, 0, r.R - r.L - c.R + width, r.B - r.T - c.B + height, 0x16);
  }
  public static Rect FreeArea(IntPtr w) { return Screen(w).Work; }
  static Monitor Screen(IntPtr w) {
    var info = new Monitor(); info.Size = Marshal.SizeOf(info);
    GetMonitorInfo(MonitorFromWindow(w, 2), ref info); return info;
  }

  // What Windows would do at this point of the window: 9 maximise, 10 left,
  // 11 right, 12 top, 15 bottom, 17 bottom right corner. 0 for another window.
  public static int Hit(IntPtr window, int x, int y) {
    var p = new Pt(); p.X = x; p.Y = y;
    IntPtr at = WindowFromPoint(p), answer;
    if (at == IntPtr.Zero || GetAncestor(at, 2) != window) return 0;
    var place = new IntPtr((y << 16) | (x & 0xFFFF));
    return SendMessageTimeout(at, 0x84, IntPtr.Zero, place, 2, 500, out answer) == IntPtr.Zero ? 0 : (int)answer.ToInt64();
  }
  // Where this edge can be grabbed, or null.
  public static int[] Edge(IntPtr window, int code) {
    Rect f = Frame(window); int mx = (f.L + f.R) / 2, my = (f.T + f.B) / 2;
    for (int d = -10; d <= 12; d++) {
      int x = mx, y = my;
      if (code == 10) x = f.L + d; else if (code == 11) x = f.R - d;
      else if (code == 12) y = f.T + d; else if (code == 15) y = f.B - d;
      else { x = f.R - d; y = f.B - d; }
      if (Hit(window, x, y) == code) return new[] { x, y };
    }
    return null;
  }

  // Only this window's own pixels, never the rest of the screen.
  static Bitmap Picture(IntPtr w) {
    // Gone meanwhile: an empty picture.
    if (!Own.Holds(w)) return new Bitmap(1, 1);
    Rect r; GetWindowRect(w, out r);
    var image = new Bitmap(Math.Max(1, r.R - r.L), Math.Max(1, r.B - r.T));
    using (var g = Graphics.FromImage(image)) {
      IntPtr dc = g.GetHdc(); PrintWindow(w, dc, 2); g.ReleaseHdc(dc);
    }
    return image;
  }
  public static void Shot(IntPtr w, string file) {
    using (var image = Picture(w)) image.Save(file, ImageFormat.Png);
  }
  // From 0, black, to 1, white: the middle of the picture, without its borders.
  public static double Brightness(Bitmap image) {
    double sum = 0; int count = 0;
    var area = new Rectangle(0, 0, image.Width, image.Height);
    var data = image.LockBits(area, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
    try {
      for (int y = image.Height / 10; y < image.Height * 9 / 10; y += 16)
        for (int x = image.Width / 10; x < image.Width * 9 / 10; x += 16) {
          int c = Marshal.ReadInt32(data.Scan0, y * data.Stride + x * 4);
          sum += (0.2126 * ((c >> 16) & 255) + 0.7152 * ((c >> 8) & 255) + 0.0722 * (c & 255)) / 255; count++;
        }
    } finally { image.UnlockBits(data); }
    return count == 0 ? 0 : sum / count;
  }
  // Every picture of the window from the moment it is seen. Returns those that
  // are on the wrong side of the theme, as "ms brightness", after a first line
  // with how many were looked at.
  public static string[] FirstPaint(int pid, string name, bool dark, int ms, string file) {
    var wrong = new List<string>();
    var clock = Stopwatch.StartNew();
    IntPtr w;
    while ((w = Find(pid, name, true)) == IntPtr.Zero) {
      if (clock.ElapsedMilliseconds > 15000) throw new InvalidOperationException("No window.");
      Guard.Rest(5);
    }
    clock.Restart();
    int count = 0;
    while (clock.ElapsedMilliseconds < ms) {
      Guard.Check();
      long at = clock.ElapsedMilliseconds;
      using (var image = Picture(w)) {
        double light = Brightness(image);
        bool bad = dark ? light > 0.5 : light < 0.5;
        if (count == 0) image.Save(file + ".png", ImageFormat.Png);
        if (bad && wrong.Count < 3) image.Save(file + "-" + at + "ms.png", ImageFormat.Png);
        if (bad) wrong.Add(at + " ms " + light.ToString("0.00", CultureInfo.InvariantCulture));
      }
      count++;
    }
    wrong.Insert(0, count.ToString());
    return wrong.ToArray();
  }

  // A game or a film, on any screen, in front or not.
  public static bool FullScreen() {
    int state;
    if (SHQueryUserNotificationState(out state) == 0 && state >= 2 && state <= 4) return true;
    bool found = false;
    EnumWindows((w, _) => {
      int cloaked;
      if (!IsWindowVisible(w) || (DwmGetWindowAttribute(w, 14, out cloaked, 4) == 0 && cloaked != 0)) return true;
      // Overlays that let the mouse through, tool windows, those never in front.
      if ((GetWindowLong(w, -20) & 0x080000A0) != 0) return true;
      // A maximised ordinary window also covers a screen without a taskbar.
      if (IsZoomed(w) && (GetWindowLong(w, -16) & 0x00040000) != 0) return true;
      string name = ClassOf(w);
      if (name == "Progman" || name == "WorkerW") return true;
      Rect r; GetWindowRect(w, out r); Rect all = Screen(w).All;
      found = r.L <= all.L && r.T <= all.T && r.R >= all.R && r.B >= all.B;
      return !found;
    }, IntPtr.Zero);
    return found;
  }
}
