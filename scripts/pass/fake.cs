// An invented PC for the tests of the guard: nothing here reads or sends a real
// input.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Threading;

public sealed class FakeDesk : IDesk {
  readonly Stopwatch since = new Stopwatch();
  long last;
  int left;
  public int Sent;
  // How long Windows takes to note an input, dated when it was sent.
  public int DelayMs;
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

  // The validation's own.
  public void Input() {
    Sent++;
    if (DelayMs == 0) { Interlocked.Exchange(ref last, Now()); return; }
    int delay = DelayMs; uint at = Now();
    new Thread(() => { Thread.Sleep(delay); Interlocked.Exchange(ref last, at); }).Start();
  }
  // Someone else's: a date nobody announced.
  public void Person() { Interlocked.Exchange(ref last, Now() + 1); since.Restart(); }
  public void PersonIn(int ms) { new Thread(() => { Thread.Sleep(ms); Person(); }).Start(); }
}

// Notes what would be pressed. Someone comes `After` ms after press number `At`.
public sealed class FakeHand : IHand {
  readonly FakeDesk desk;
  readonly HashSet<int> down = new HashSet<int>();
  public int At, After, Presses, Taps, Moves;
  public FakeHand(FakeDesk one) { desk = one; }
  public int Held { get { lock (down) return down.Count; } }
  public void Move(int x, int y) { Moves++; desk.Input(); }
  public void Tap(int what) { Taps++; desk.Input(); }
  public void Press(int what, bool press) {
    lock (down) { if (press) down.Add(what); else down.Remove(what); }
    desk.Input();
    // A hand moves more than once: a single input may fall on one of ours.
    if (press && ++Presses == At) { desk.PersonIn(After); desk.PersonIn(After + 40); }
  }
}
