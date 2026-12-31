// An invented PC for the tests of the guard: nothing here reads or sends a real
// input.
using System;
using System.Diagnostics;
using System.Threading;

public sealed class FakeDesk : IDesk {
  readonly Stopwatch since = new Stopwatch();
  long last;
  int left;
  public int Sent;
  // How long Windows takes to date an input.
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
    int delay = DelayMs;
    new Thread(() => { Thread.Sleep(delay); Interlocked.Exchange(ref last, Now()); }).Start();
  }
  // Someone else's: a date nobody announced.
  public void Person() { Interlocked.Exchange(ref last, Now() + 1); since.Restart(); }
  public void PersonIn(int ms) { new Thread(() => { Thread.Sleep(ms); Person(); }).Start(); }
}
