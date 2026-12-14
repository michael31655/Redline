Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Collections.Generic;
public class TD {
  public static List<IntPtr> Hs = new List<IntPtr>();
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr h, EnumProc p, IntPtr l);
  [DllImport("user32.dll")] public static extern int GetDlgCtrlID(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetParent(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder t, int n);
  [DllImport("user32.dll")] public static extern int GetWindowTextLength(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  public static bool CB(IntPtr h, IntPtr l) { Hs.Add(h); return true; }
  public static string Text(IntPtr h) { int n = GetWindowTextLength(h) + 1; var sb = new System.Text.StringBuilder(n); GetWindowText(h, sb, n); return sb.ToString(); }
}
"@
$proc = Get-Process redline -ErrorAction Stop
$h = $proc.MainWindowHandle
[TD]::Hs.Clear()
[TD]::EnumChildWindows($h, [TD+EnumProc]::CreateDelegate([TD+EnumProc], [TD], 'CB'), [IntPtr]::Zero) | Out-Null
foreach ($c in [TD]::Hs) {
  $id = [TD]::GetDlgCtrlID($c)
  if ($id -eq 420 -or $id -eq 421) {
    "id=$id text='$([TD]::Text($c))' parent=$([TD]::GetParent($c)) visible=$([TD]::IsWindowVisible($c))"
  }
}
function Shot($out) {
  Start-Sleep -Milliseconds 600
  $r = New-Object TD+RECT
  [TD]::GetWindowRect($h, [ref]$r) | Out-Null
  $bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $hdc = $g.GetHdc()
  $ok = [TD]::PrintWindow($h, $hdc, 2)
  $g.ReleaseHdc($hdc)
  $bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose()
  "printwin=$ok saved=$out"
}
$tab420 = [IntPtr]::Zero
foreach ($c in [TD]::Hs) { if ([TD]::GetDlgCtrlID($c) -eq 420) { $tab420 = $c } }
[TD]::SendMessage($tab420, 0x00F5, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
Shot (Join-Path $env:TEMP 'diag_bmclick.png')
$parent = [TD]::GetParent($tab420)
[TD]::SendMessage($parent, 0x0111, [IntPtr]420, $tab420) | Out-Null
Shot (Join-Path $env:TEMP 'diag_wmcommand.png')