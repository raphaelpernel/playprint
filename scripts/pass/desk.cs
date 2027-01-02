// The watch of `npm run update:try`. The player is there and uses the mouse: what
// stops the try is Ctrl+C in its terminal, a game, a full screen, or their own
// Playprint. The guard asks this desk every 50 ms and before each start.
//
// Written for the C# 5 compiler of Windows PowerShell.
using System;
using System.Collections.Concurrent;
using System.Diagnostics;
using System.Threading;

public class TryDesk : IDesk {
  // The PC is looked at again this soon after an answer. Without one for too long,
  // nobody knows whether someone plays.
  protected int AgainMs = 300, SilentMs = 4000;
  readonly string playing;
  readonly ConcurrentQueue<ConsoleKeyInfo> keys = new ConcurrentQueue<ConsoleKeyInfo>();
  readonly Stopwatch since = Stopwatch.StartNew();
  long answered;
  volatile string found;
  volatile bool over;
  Thread looks;

  // `examples/playing.exe`: one word, no name.
  public TryDesk(string playing) { this.playing = playing; }

  // Looked at once before this returns.
  public void Open() {
    LookAtPc();
    looks = new Thread(() => { while (!over && found == null) { Thread.Sleep(AgainMs); if (!over) LookAtPc(); } });
    looks.IsBackground = true;
    looks.Start();
  }
  public void Close() { over = true; if (looks != null) looks.Join(5000); }

  void LookAtPc() {
    try {
      if (Installed()) { found = "ton Playprint s'est ouvert."; return; }
      if (Full()) { found = "un programme est en plein \u00e9cran."; return; }
      string word = Word();
      // Ended in the middle: no answer, and it is asked again.
      if (word == null) return;
      if (word == "game") found = "un jeu est ouvert.";
      // A launcher alone is not a game.
      else if (word != "nobody" && word != "launcher") found = "Windows ne dit pas si un jeu est ouvert.";
      Interlocked.Exchange(ref answered, since.ElapsedMilliseconds);
    } catch (StoppedException) { over = true; }
    catch (Exception) { }
  }

  // What the PC and the terminal say, replaced by invented ones in the tests.
  protected virtual bool Installed() {
    Process[] all = Process.GetProcessesByName("playprint");
    foreach (Process one in all) one.Dispose();
    return all.Length > 0;
  }
  protected virtual bool Full() { return Win.FullScreen(); }
  protected virtual string Word() {
    ProcessStartInfo how = new ProcessStartInfo(playing);
    how.UseShellExecute = false; how.CreateNoWindow = true; how.RedirectStandardOutput = true;
    using (Process one = (Process)Guard.Run(() => Process.Start(how))) {
      string word = one.StandardOutput.ReadToEnd().Trim();
      one.WaitForExit();
      return one.ExitCode == 0 ? word : null;
    }
  }
  // Only once the terminal gives Ctrl+C as a key: before, it ends the script. A
  // program of the try may have put the terminal back as it was.
  protected virtual ConsoleKeyInfo? Key() {
    if (!Console.TreatControlCAsInput) Console.TreatControlCAsInput = true;
    return Console.KeyAvailable ? Console.ReadKey(true) : (ConsoleKeyInfo?)null;
  }

  // The next key for the script, or nothing.
  public ConsoleKeyInfo? Take() {
    ConsoleKeyInfo key;
    return keys.TryDequeue(out key) ? key : (ConsoleKeyInfo?)null;
  }

  public uint Now() { return (uint)Environment.TickCount; }
  // Always the same moment, or the reason to stop, which the guard keeps.
  public uint LastInput() {
    try {
      for (ConsoleKeyInfo? key = Key(); key != null; key = Key()) {
        if (key.Value.Key == ConsoleKey.C && key.Value.Modifiers == ConsoleModifiers.Control) throw new InvalidOperationException("tu as demand\u00e9 l'arr\u00eat.");
        keys.Enqueue(key.Value);
      }
    } catch (System.IO.IOException) { throw new InvalidOperationException("ce terminal ne r\u00e9pond plus."); }
    string why = found;
    if (why == null && since.ElapsedMilliseconds - Interlocked.Read(ref answered) > SilentMs) why = "impossible de savoir si un jeu est ouvert.";
    if (why != null) throw new InvalidOperationException(why);
    return 0;
  }
  public virtual void Leave() { over = true; Own.Leave(); }
}
