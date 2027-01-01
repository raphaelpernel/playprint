// What the validations ask of Windows, without a click nor a key. Written for the C# 5 compiler of Windows PowerShell.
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
  [StructLayout(LayoutKind.Sequential)] struct Monitor { public int Size; public Rect All, Work; public uint Flags; }
  struct Spot { public int X, Y; }
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr w, ref Spot corner);
  delegate bool Each(IntPtr window, IntPtr state);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr state);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr w, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
  [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr w);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "SendMessageW")] public static extern IntPtr SetText(IntPtr w, uint m, IntPtr a, string text);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr w, out Rect r);
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr w, out Rect r);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr w, IntPtr after, int x, int y, int cx, int cy, uint flags);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr w, IntPtr dc, uint flags);
  [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr w, int index);
  [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr w, uint kind);
  [DllImport("user32.dll")] static extern bool GetMonitorInfo(IntPtr monitor, ref Monitor info);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr w, int kind, out int value, int size);
  [DllImport("shell32.dll")] static extern int SHQueryUserNotificationState(out int state);

  // One part of a window of ours: a button, a field, a sentence.
  public sealed class Control {
    public IntPtr Window; public int Id; public string Class, Text, Kind; public bool Shown, Checked; public Rect Place;
  }
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr w, Each each, IntPtr state);
  [DllImport("user32.dll")] static extern int GetDlgCtrlID(IntPtr w);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr w, uint m, IntPtr a, StringBuilder text, uint how, uint ms, out IntPtr answer);
  // It only reads. A window that is busy or gone gives empty answers.
  static int Ask(IntPtr w, uint message, int size, StringBuilder text) {
    IntPtr answer;
    return SendMessageTimeout(w, message, (IntPtr)size, text, 2, 300, out answer) == IntPtr.Zero ? 0 : (int)answer;
  }
  public static Control[] Controls(IntPtr window) {
    var found = new List<Control>();
    if (!Own.Holds(window)) return found.ToArray();
    EnumChildWindows(window, (w, _) => {
      var one = new Control { Window = w, Id = GetDlgCtrlID(w), Class = ClassOf(w), Kind = "", Shown = IsWindowVisible(w) };
      var text = new StringBuilder(2048); Ask(w, 0x000D, text.Capacity, text); one.Text = text.ToString();
      if (one.Class == "Button") {
        int kind = GetWindowLong(w, -16) & 15;
        one.Kind = kind == 2 || kind == 3 ? "box" : kind == 4 || kind == 9 ? "choice" : kind == 7 ? "frame" : "button";
        one.Checked = (one.Kind == "box" || one.Kind == "choice") && Ask(w, 0x00F0, 0, null) == 1;
      }
      GetWindowRect(w, out one.Place);
      found.Add(one); return true;
    }, IntPtr.Zero);
    return found.ToArray();
  }
  // Takes the tick of a box away, without a click: only on a window of ours.
  public static void Untick(IntPtr window, IntPtr box) {
    if (Own.Holds(window)) { IntPtr answer; SendMessageTimeout(box, 0x00F1, IntPtr.Zero, null, 2, 300, out answer); }
  }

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
    if (!Own.Bring(w)) return false;
    Guard.Rest(150);
    return GetForegroundWindow() == w;
  }

  // Its page takes exactly this size. Neither focus nor order change.
  public static void Resize(IntPtr w, int width, int height) {
    Rect r, c; GetWindowRect(w, out r); GetClientRect(w, out c);
    SetWindowPos(w, IntPtr.Zero, 0, 0, r.R - r.L - c.R + width, r.B - r.T - c.B + height, 0x16);
  }
  static Monitor Screen(IntPtr w) {
    var info = new Monitor(); info.Size = Marshal.SizeOf(info);
    GetMonitorInfo(MonitorFromWindow(w, 2), ref info); return info;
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
  // Its title and its page. The edge on the three other sides is never painted by the
  // window itself: it would be black in a picture.
  static Rectangle Seen(IntPtr w, Rect all) {
    var whole = new Rectangle(0, 0, all.R - all.L, all.B - all.T);
    Rect page; var corner = new Spot();
    if (!GetClientRect(w, out page) || !ClientToScreen(w, ref corner)) return whole;
    var seen = Rectangle.Intersect(whole, new Rectangle(corner.X - all.L, 0, page.R, corner.Y - all.T + page.B));
    return seen.Width < 2 || seen.Height < 2 ? whole : seen;
  }
  // The same, when a window may go at any moment: false, and no file, without a picture.
  public static bool TryShot(IntPtr w, string file) {
    if (!Own.Holds(w)) return false;
    Rect r;
    if (!GetWindowRect(w, out r) || r.R - r.L < 2 || r.B - r.T < 2) return false;
    using (var image = new Bitmap(r.R - r.L, r.B - r.T)) {
      bool drawn;
      using (var g = Graphics.FromImage(image)) {
        IntPtr dc = g.GetHdc(); drawn = PrintWindow(w, dc, 2); g.ReleaseHdc(dc);
      }
      // Gone while it was drawn: what is there may be half of it.
      Rect after;
      if (!drawn || !GetWindowRect(w, out after)) return false;
      using (var part = image.Clone(Seen(w, r), image.PixelFormat)) part.Save(file, ImageFormat.Png);
    }
    return true;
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
