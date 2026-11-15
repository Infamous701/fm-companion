# Saves the working area (screen minus taskbar) of one monitor as a PNG at full pixel size, so
# read-highlights.ps1 sees the 2560x1392 frame it expects. Usage:
#   powershell -File capture-screen.ps1 <out.png> [-Monitor <n>]
# -Monitor is the index in [System.Windows.Forms.Screen]::AllScreens; default is the first non-primary monitor
# (the game runs on the second monitor here).
param([Parameter(Mandatory = $true)][string]$Out, [int]$Monitor = -1)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System.Runtime.InteropServices;
public class Dpi { [DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); }
'@
[void][Dpi]::SetProcessDPIAware()
$screens = [System.Windows.Forms.Screen]::AllScreens
if ($Monitor -ge 0) { $s = $screens[$Monitor] } else { $s = $screens | Where-Object { -not $_.Primary } | Select-Object -First 1 }
if (-not $s) { $s = $screens[0] }
$r = $s.WorkingArea
$bmp = New-Object System.Drawing.Bitmap $r.Width, $r.Height
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($r.Location, [System.Drawing.Point]::Empty, $r.Size)
$g.Dispose()
$dir = Split-Path -Parent $Out
if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Force $dir | Out-Null }
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
"$($s.DeviceName) $($r.Width)x$($r.Height) -> $Out"
