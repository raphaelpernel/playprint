// Stops a validation as soon as someone uses the mouse or the keyboard.
//
// Windows tells when the last input was, never which one. The validation's own
// clicks change that time too: they all go through Guard.Do, which notes it.
// Any other change is a person. An input is dated while it is sent: a later date,
// even during a gesture of ours, is somebody's. Two in the same tick of Windows'
// clock (16 ms) are one to it: whoever is there is then seen at their next move.
// The watch runs on a thread of its own, so a
// script that waits for something never delays it.
//
// Written for the C# 5 compiler of Windows PowerShell.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;

// What the guard needs to know about the PC, replaced by an invented one in
// the tests.
public interface IDesk {
  uint Now();
  uint LastInput();
  // Called once, on whichever thread sees the person first.
  void Leave();
}

public sealed class StoppedException : Exception {
  public StoppedException(string reason) : base("STOPPED: " + reason) { }
}

public static class Guard {
  const string Someone = "someone uses the mouse or the keyboard.";
  const int EveryMs = 50;
  static readonly object gate = new object();
  static IDesk desk;
  static uint ours;
  static uint limit;
  static string reason;
  static int left;
  static Thread watch;

  public static string Reason { get { return reason; } }

  // The last input when the watch began: how long the PC had been left alone.
  public static uint Since { get; private set; }

  // Before the first look at the PC.
  public static void Start(IDesk one, int seconds) {
    lock (gate) {
      desk = one; reason = null; left = 0;
      ours = Since = one.LastInput();
      limit = one.Now() + (uint)seconds * 1000;
    }
    watch = new Thread(Watch);
    watch.IsBackground = true;
    watch.Priority = ThreadPriority.AboveNormal;
    watch.Start();
  }

  public static void Stop() {
    lock (gate) { desk = null; }
    if (watch != null) watch.Join(2000);
  }

  static void Watch() {
    while (true) {
      IDesk one;
      lock (gate) {
        one = desk;
        if (one == null) return;
        Look();
      }
      if (reason != null) { Leave(one); return; }
      Thread.Sleep(EveryMs);
    }
  }

  // Holding the gate.
  static void Look() {
    if (reason != null || desk == null) return;
    try {
      if (desk.LastInput() != ours) reason = Someone;
      else if ((int)(desk.Now() - limit) > 0) reason = "it takes longer than allowed.";
    } catch (InvalidOperationException error) { reason = error.Message; }
  }

  // The same stop, asked by the pass itself: it met something that is not its own.
  public static void Halt(string why) {
    IDesk one;
    lock (gate) { one = desk; if (reason == null) reason = why; }
    if (one != null) Leave(one);
    Check();
  }

  static void Leave(IDesk one) {
    if (Interlocked.Exchange(ref left, 1) == 0) one.Leave();
  }

  // One input of the validation. Refused if someone else was there first.
  public static void Do(Action input) {
    IDesk one;
    lock (gate) {
      one = desk;
      if (one == null) { if (reason == null) input(); }
      else {
        Look();
        if (reason == null) {
          uint start = one.Now();
          input();
          uint end = one.Now();
          // Until Windows has noted it, so that it is not taken for a person.
          for (int i = 0; i < 60 && (int)(one.LastInput() - start) < 0; i++) Thread.Sleep(5);
          uint seen = one.LastInput();
          if ((int)(seen - end) > 0) reason = Someone; else ours = seen;
        }
      }
    }
    if (reason != null && one != null) Leave(one);
    Check();
  }

  // Starts a program, unless someone is there. The gate is held meanwhile: what
  // starts just before a stop is known when the stop closes everything.
  public static object Run(Func<object> start) {
    lock (gate) {
      Look();
      if (reason == null) return start();
    }
    IDesk one = desk;
    if (one != null) Leave(one);
    Check();
    return null;
  }

  // Every step and every wait of a script asks this. Without a watch, never stops.
  public static void Check() {
    string why = reason;
    if (why != null) throw new StoppedException(why);
  }

  public static void Rest(int ms) {
    Stopwatch clock = Stopwatch.StartNew();
    while (true) {
      Check();
      long still = ms - clock.ElapsedMilliseconds;
      if (still <= 0) return;
      Thread.Sleep((int)Math.Min(still, EveryMs));
    }
  }
}

// What moves the mouse and presses, replaced by an invented one in the tests.
public interface IHand {
  void Move(int x, int y);
  // 1 and 2 are the left and right buttons. A tap is down and up in one call.
  void Tap(int what);
  void Press(int what, bool down);
}

public sealed class RealHand : IHand {
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern int GetSystemMetrics(int index);
  [DllImport("user32.dll")] static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
  public void Move(int x, int y) {
    SetCursorPos(x, y);
    // A real move as well: windows follow it, and Windows dates it.
    int l = GetSystemMetrics(76), t = GetSystemMetrics(77), w = GetSystemMetrics(78), h = GetSystemMetrics(79);
    mouse_event(0xC001, (int)(((x - l) * 65536L + 32768) / w), (int)(((y - t) * 65536L + 32768) / h), 0, UIntPtr.Zero);
  }
  public void Tap(int what) { mouse_event(what == 1 ? 6u : 24u, 0, 0, 0, UIntPtr.Zero); }
  public void Press(int what, bool down) {
    mouse_event(what == 1 ? (down ? 2u : 4u) : (down ? 8u : 16u), 0, 0, 0, UIntPtr.Zero);
  }
}

// What a drag holds down, and nothing else does. A stop releases it, on whichever
// thread. A script that is killed meanwhile cannot: the button then stays down for
// Windows until the next real click.
public static class Hand {
  public static IHand One = new RealHand();
  static readonly List<int> held = new List<int>();

  public static void Down(int what) {
    // Noted first: released even if the press only half succeeds.
    lock (held) { held.Add(what); One.Press(what, true); }
  }
  public static void Up(int what) {
    // Already released by a stop: not a second time.
    lock (held) { if (held.Remove(what)) One.Press(what, false); }
  }
  public static void Release() {
    lock (held) {
      for (int i = held.Count - 1; i >= 0; i--) { int what = held[i]; held.RemoveAt(i); One.Press(what, false); }
    }
  }
}

// The processes a validation started, and the window that was in front before.
// They belong to a Windows job: Windows closes them all if this script dies.
public static class Own {
  [StructLayout(LayoutKind.Sequential)] struct Basic {
    public long PerProcess, PerJob; public uint Flags; public UIntPtr Min, Max; public uint Active;
    public UIntPtr Affinity; public uint Priority, Scheduling;
  }
  [StructLayout(LayoutKind.Sequential)] struct Extended {
    public Basic Limits; public ulong A, B, C, D, E, F; public UIntPtr G, H, I, J;
  }
  delegate bool Each(IntPtr window, IntPtr state);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateJobObject(IntPtr security, string name);
  [DllImport("kernel32.dll", SetLastError = true)] static extern bool SetInformationJobObject(IntPtr job, int kind, ref Extended value, int size);
  [DllImport("kernel32.dll", SetLastError = true)] static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);
  [DllImport("kernel32.dll", SetLastError = true)] static extern bool QueryInformationJobObject(IntPtr job, int kind, IntPtr value, int size, IntPtr used);
  [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
  [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenProcess(uint access, bool inherit, int pid);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
  [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr process, out uint code);
  [DllImport("kernel32.dll")] static extern bool IsProcessInJob(IntPtr process, IntPtr job, out bool inside);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool QueryFullProcessImageName(IntPtr process, uint flags, System.Text.StringBuilder path, ref uint size);
  [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr state);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindow(IntPtr w);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr w);
  [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr w, int how);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr w);
  [DllImport("user32.dll")] static extern bool AttachThreadInput(uint from, uint to, bool attach);

  static IntPtr job;
  static IntPtr front;
  // A setup without a window is left to finish: cut in the middle, it would
  // leave more behind than what it installs.
  public static volatile bool Installing;

  public static void Begin() {
    front = GetForegroundWindow();
    if (job != IntPtr.Zero) return;
    job = CreateJobObject(IntPtr.Zero, null);
    Extended limits = new Extended();
    limits.Limits.Flags = 0x2000; // Close the processes with the job.
    if (!SetInformationJobObject(job, 9, ref limits, Marshal.SizeOf(limits)) || !AssignProcessToJobObject(job, GetCurrentProcess()))
      throw new InvalidOperationException("Windows refused the job: " + Marshal.GetLastWin32Error());
  }

  public static int[] Pids() {
    List<int> found = new List<int>();
    if (job == IntPtr.Zero) return found.ToArray();
    int size = 8 + 1024 * IntPtr.Size;
    IntPtr list = Marshal.AllocHGlobal(size);
    try {
      if (!QueryInformationJobObject(job, 3, list, size, IntPtr.Zero)) return found.ToArray();
      int count = Marshal.ReadInt32(list, 4), self = Process.GetCurrentProcess().Id;
      for (int i = 0; i < count; i++) {
        int pid = (int)Marshal.ReadIntPtr(list, 8 + i * IntPtr.Size);
        if (pid != self) found.Add(pid);
      }
    } finally { Marshal.FreeHGlobal(list); }
    return found.ToArray();
  }

  public static bool Active { get { return job != IntPtr.Zero; } }

  enum Whose { Nobody, Ours, Other }
  // Asked of the process itself and not of its number alone, which Windows gives
  // again to another one. What it refuses to say belongs to somebody else.
  static Whose Is(int pid, out string path) {
    path = null;
    IntPtr one = OpenProcess(0x1000, false, pid); // Its name and state, nothing more.
    if (one == IntPtr.Zero) return Marshal.GetLastWin32Error() == 87 ? Whose.Nobody : Whose.Other;
    try {
      uint code; bool inside;
      if (GetExitCodeProcess(one, out code) && code != 259) return Whose.Nobody;
      var name = new System.Text.StringBuilder(32768); uint size = 32768;
      if (QueryFullProcessImageName(one, 0, name, ref size)) path = name.ToString();
      return job != IntPtr.Zero && IsProcessInJob(one, job, out inside) && inside ? Whose.Ours : Whose.Other;
    } finally { CloseHandle(one); }
  }

  // Where the programs of this pass are. One that ends with a separator is a folder.
  public static string[] Places = new string[0];
  static bool IsPlaced(string path) {
    foreach (string place in Places)
      if (path != null && (place.EndsWith("\\") ? path.StartsWith(place, StringComparison.OrdinalIgnoreCase) : path.Equals(place, StringComparison.OrdinalIgnoreCase))) return true;
    return false;
  }
  // The programs of this name, which must all be of this pass. Anything else stops
  // it, and is left alone.
  public static int[] Named(string name) {
    List<int> found = new List<int>();
    foreach (Process one in Process.GetProcessesByName(name)) {
      using (one) {
        string path;
        Whose whose = Is(one.Id, out path);
        if (whose == Whose.Nobody) continue;
        if (whose != Whose.Ours || !IsPlaced(path))
          Guard.Halt("a program named " + name + " was not started by this pass, or not from its place. It was left alone.");
        found.Add(one.Id);
      }
    }
    return found.ToArray();
  }

  // Before a window is brought to the front, captured or pressed. False when it is
  // gone. Without a pass, the older validations are not concerned.
  public static bool Holds(IntPtr window) {
    if (job == IntPtr.Zero) return true;
    uint pid; string path;
    if (GetWindowThreadProcessId(window, out pid) == 0) return false;
    Whose whose = Is((int)pid, out path);
    if (whose == Whose.Nobody) return false;
    if (whose == Whose.Other || !IsPlaced(path)) Guard.Halt("a window does not belong to a program of this pass. It was left alone.");
    return true;
  }

  public static bool IsSetup(string name) {
    name = name.ToLowerInvariant();
    return name.EndsWith("-setup") || name == "uninstall" || name.StartsWith("un_") || name.StartsWith("au_");
  }

  // Returns how many processes are left to finish.
  public static int Close() {
    Hand.Release();
    int spared = 0;
    // Twice: a process may have started another one meanwhile.
    for (int turn = 0; turn < 2; turn++) {
      spared = 0;
      HashSet<int> close = new HashSet<int>();
      foreach (int pid in Pids()) {
        try {
          using (Process one = Process.GetProcessById(pid)) {
            if (Installing && IsSetup(one.ProcessName)) { spared++; continue; }
          }
          close.Add(pid);
        } catch (ArgumentException) { } catch (InvalidOperationException) { }
      }
      // Out of sight first, all at once.
      EnumWindows((w, _) => {
        uint pid; GetWindowThreadProcessId(w, out pid);
        if (close.Contains((int)pid) && IsWindowVisible(w)) ShowWindowAsync(w, 0);
        return true;
      }, IntPtr.Zero);
      foreach (int pid in close) {
        try { using (Process one = Process.GetProcessById(pid)) one.Kill(); }
        catch (ArgumentException) { } catch (InvalidOperationException) { } catch (System.ComponentModel.Win32Exception) { }
      }
    }
    return spared;
  }

  // Windows usually gives it back by itself once our windows are gone.
  public static bool GiveBack() { return !IsWindow(front) || Bring(front); }
  // Without a key press, which would go to whatever is in front.
  public static bool Bring(IntPtr window) {
    for (int i = 0; i < 10; i++) {
      IntPtr now = GetForegroundWindow();
      if (now == window) return true;
      uint pid, thread = GetWindowThreadProcessId(now, out pid), self = GetCurrentThreadId();
      bool joined = thread != 0 && thread != self && AttachThreadInput(self, thread, true);
      SetForegroundWindow(window);
      if (joined) AttachThreadInput(self, thread, false);
      Thread.Sleep(30);
    }
    return GetForegroundWindow() == window;
  }
}

public sealed class RealDesk : IDesk {
  struct Info { public uint Size, Time; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref Info info);
  [DllImport("kernel32.dll")] static extern uint GetTickCount();
  public uint Now() { return GetTickCount(); }
  public uint LastInput() {
    Info info = new Info(); info.Size = 8;
    // Without an answer, nobody could be seen coming: that is a stop too.
    if (!GetLastInputInfo(ref info)) throw new InvalidOperationException("Windows does not say when the last input was.");
    return info.Time;
  }
  public void Leave() {
    Own.Close(); Own.GiveBack();
    // What the script was just starting.
    Thread.Sleep(300); Own.Close();
  }
}
