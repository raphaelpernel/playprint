// An invented PC for the tests of the guard: nothing here reads or sends a real
// input.
using System;
using System.Diagnostics;
using System.Threading;

public sealed class FakeDesk : IDesk {
  readonly Stopwatch since = new Stopwatch();
  long last;
  int left;
  public bool Silent, Closes;
  public long LeftAfter;

  public FakeDesk() { last = Now(); }
  public int Left { get { return Thread.VolatileRead(ref left); } }
  public uint Now() { return (uint)Environment.TickCount; }
  public uint LastInput() {
    if (Silent) throw new InvalidOperationException("no answer.");
    return (uint)Interlocked.Read(ref last);
  }
  public void Leave() {
    if (Closes) Own.Close();
    LeftAfter = since.ElapsedMilliseconds;
    Interlocked.Increment(ref left);
  }

  public void Person() { Interlocked.Exchange(ref last, Now() + 1); since.Restart(); }
  public void PersonIn(int ms) { new Thread(() => { Thread.Sleep(ms); Person(); }).Start(); }
}

// The player of the try, and their PC: a click is a key that the test presses.
public sealed class FakeTry : TryDesk {
  readonly System.Collections.Concurrent.ConcurrentQueue<ConsoleKeyInfo> pressed = new System.Collections.Concurrent.ConcurrentQueue<ConsoleKeyInfo>();
  int left;
  public volatile string Said = "nobody";
  public volatile bool Own, Wide, Silent;
  readonly string playing;
  public FakeTry() : this(null) { }
  // A program that is really asked.
  public FakeTry(string playing) : base(playing) { this.playing = playing; AgainMs = 5; SilentMs = 1500; }
  public int Left { get { return Thread.VolatileRead(ref left); } }
  public void Press(char character, ConsoleKey key, bool control) { pressed.Enqueue(new ConsoleKeyInfo(character, key, false, false, control)); }
  protected override bool Installed() { return Own; }
  protected override bool Full() { return Wide; }
  protected override string Word() { return playing != null ? base.Word() : Silent ? null : Said; }
  protected override ConsoleKeyInfo? Key() { ConsoleKeyInfo one; return pressed.TryDequeue(out one) ? one : (ConsoleKeyInfo?)null; }
  public override void Leave() { Interlocked.Increment(ref left); }
}
