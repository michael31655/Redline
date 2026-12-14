# Hands-free UI capture for agent review (no user screenshots needed).
# Usage:  powershell -NoProfile -ExecutionPolicy Bypass -File scripts\capture_window.ps1 -NavId 103 -Out $env:TEMP\cap.png
# Clicks the nav button with the given command id (BM_CLICK via GetDlgItem), waits, then
# PrintWindow(hwnd, hdc, PW_RENDERFULLCONTENT) captures the whole window to PNG.
# Nav ids (src/window.rs): KEYBOARD=103, LIGHTING=106; -NavId 0 captures the current page.
param([int]$NavId = 103, [string]$Out = (Join-Path $env:TEMP 'redline_cap.png'))
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public class Cap {
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
  [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr hParent, int id);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
}
"@
$proc = Get-Process redline -ErrorAction Stop
$h = $proc.MainWindowHandle
$clicked = $false
if ($NavId -gt 0) {
  $btn = [Cap]::GetDlgItem($h, $NavId)
  if ($btn -ne [IntPtr]::Zero) {
    [Cap]::SendMessage($btn, 0x00F5, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
    $clicked = $true
  }
}
Start-Sleep -Milliseconds 700
$r = New-Object Cap+RECT
[Cap]::GetWindowRect($h, [ref]$r) | Out-Null
$w = $r.R - $r.L; $ht = $r.B - $r.T
$bmp = New-Object System.Drawing.Bitmap $w, $ht
$g = [System.Drawing.Graphics]::FromImage($bmp)
$hdc = $g.GetHdc()
$ok = [Cap]::PrintWindow($h, $hdc, 2)
$g.ReleaseHdc($hdc)
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()
"clicked=$clicked printwin=$ok size=${w}x${ht} saved=$Out"