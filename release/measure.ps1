# Measures for words.test.mjs, without any window: the boxes of NSIS's dialogs, in
# their own units, and what Windows needs to write a text in one of its fonts.
#
#   measure.ps1 <a file of JSON>   { dialogs: [[file, number]], texts: [{ text, font,
#                                  points, bold, dpi, width }] }, where `width` is in
#                                  units, 0 for one line. Answers in JSON, in pixels.
param([Parameter(Mandatory)][string]$Asked)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Measure {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Metrics { public int Height, Ascent, Descent, Inside, Outside, Average, Widest, Weight, Over, X, Y; public char First, Last, Default, Break; public byte Italic, Under, Struck, Pitch, Set; }
  struct Box { public int L, T, R, B; }
  [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
  [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr dc);
  [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr one);
  [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc, IntPtr one);
  [DllImport("gdi32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateFont(int h, int w, int e, int o, int weight, uint i, uint u, uint s, uint set, uint op, uint cp, uint q, uint p, string face);
  [DllImport("gdi32.dll", CharSet = CharSet.Unicode)] static extern bool GetTextMetrics(IntPtr dc, out Metrics m);
  [DllImport("gdi32.dll", CharSet = CharSet.Unicode)] static extern bool GetTextExtentPoint32(IntPtr dc, string s, int n, out long size);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int DrawText(IntPtr dc, string s, int n, ref Box box, uint how);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern IntPtr LoadLibraryEx(string file, IntPtr none, uint how);
  [DllImport("kernel32.dll")] static extern IntPtr FindResource(IntPtr file, IntPtr name, IntPtr kind);
  [DllImport("kernel32.dll")] static extern IntPtr LoadResource(IntPtr file, IntPtr one);
  [DllImport("kernel32.dll")] static extern uint SizeofResource(IntPtr file, IntPtr one);

  // The units of a dialog, as Windows works them out, then the size of the text.
  public static int[] Text(string text, string font, int points, bool bold, int dpi, int width) {
    IntPtr dc = CreateCompatibleDC(IntPtr.Zero);
    Func<int, IntPtr> make = weight => CreateFont(-((points * dpi + 36) / 72), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 0, 0, font);
    IntPtr plain = make(400), heavy = make(700), old = SelectObject(dc, plain);
    Metrics m; long size; GetTextMetrics(dc, out m);
    GetTextExtentPoint32(dc, "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz", 52, out size);
    int x = ((int)(size & 0xffffffff) / 26 + 1) / 2;
    if (bold) SelectObject(dc, heavy);
    Box box = new Box(); box.R = width * x / 4;
    DrawText(dc, text, -1, ref box, width == 0 ? 0x420u : 0x410u);
    SelectObject(dc, old); DeleteObject(plain); DeleteObject(heavy); DeleteDC(dc);
    return new int[] { x, m.Height, box.R, box.B };
  }
  // Read as data: nothing of the file runs.
  public static byte[] Dialog(string file, int number) {
    IntPtr module = LoadLibraryEx(file, IntPtr.Zero, 0x22), found = FindResource(module, (IntPtr)number, (IntPtr)5);
    if (found == IntPtr.Zero) throw new InvalidOperationException("No dialog " + number + " in " + file);
    byte[] bytes = new byte[SizeofResource(module, found)];
    Marshal.Copy(LoadResource(module, found), bytes, 0, bytes.Length);
    return bytes;
  }
}
'@
$all = [IO.File]::ReadAllText($Asked) | ConvertFrom-Json
ConvertTo-Json -Compress -Depth 4 @{
  dialogs = @($all.dialogs | ForEach-Object { [Convert]::ToBase64String([Measure]::Dialog($_[0], $_[1])) })
  texts = @($all.texts | ForEach-Object { , [Measure]::Text($_.text, $_.font, $_.points, $_.bold, $_.dpi, $_.width) })
}
