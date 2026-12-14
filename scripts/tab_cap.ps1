Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Collections.Generic;
public class TC {
  public static List<IntPtr> Hs = new List<IntPtr>();
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr h, EnumProc p, IntPtr l);
  [DllImport("user32.dll")] public static extern int GetDlgCtrlID(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  public static bool CB(IntPtr h, IntPtr l) { Hs.Add(h); return true; }
}
"@
$proc = Get-Process redline -ErrorAction Stop
$h = $proc.MainWindowHandle
[TC]::Hs.Clear()
[TC]::EnumChildWindows($h, [TC+EnumProc]::CreateDelegate([TC+EnumProc], [TC], 'CB'), [IntPtr]::Zero) | Out-Null
function Click-Tab($id) {
  foreach ($c in [TC]::Hs) { if ([TC]::GetDlgCtrlID($c) -eq $id -and [TC]::IsWindowVisible($c)) { [TC]::SendMessage($c, 0x00F5, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; return $true } }
  return $false
}
function Shot($out) {
  Start-Sleep -Milliseconds 800
  $r = New-Object TC+RECT
  [TC]::GetWindowRect($h, [ref]$r) | Out-Null
  $bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $hdc = $g.GetHdc()
  $ok = [TC]::PrintWindow($h, $hdc, 2)
  $g.ReleaseHdc($hdc)
  $bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose()
  "printwin=$ok saved=$out"
}
"dpi=" + (Click-Tab 420); Shot (Join-Path $env:TEMP 'dpi_fix.png')
"hk=" + (Click-Tab 421); Shot (Join-Path $env:TEMP 'hk_fix.png')