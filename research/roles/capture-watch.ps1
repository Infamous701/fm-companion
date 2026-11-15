# Watches the game monitor and saves a full-size frame each time the role list area changes and then holds still,
# so a batch of role clicks yields one numbered PNG per click (001.png, 002.png, ...). Rename them afterwards.
# Usage: powershell -File capture-watch.ps1 <out dir> [-Seconds 120] [-Monitor <n>]
# A frame is saved when the selected role row changes (and once at the start); rows are read in the 2560x1392 frame.
param([Parameter(Mandatory = $true)][string]$OutDir, [int]$Seconds = 120, [int]$Monitor = -1)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System.Runtime.InteropServices;
public class Dpi { [DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); }
'@
[void][Dpi]::SetProcessDPIAware()
$screens = [System.Windows.Forms.Screen]::AllScreens
if ($Monitor -ge 0) { $s = $screens[$Monitor] } else { $s = $screens | Where-Object { -not $_.Primary } | Select-Object -First 1 }
$r = $s.WorkingArea
New-Item -ItemType Directory -Force $OutDir | Out-Null
$region = New-Object System.Drawing.Rectangle 30, 740, 480, 260   # role list, full-size pixels
function Grab {
  $bmp = New-Object System.Drawing.Bitmap $r.Width, $r.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($r.Location, [System.Drawing.Point]::Empty, $r.Size)
  $g.Dispose()
  return $bmp
}
function Sig($bmp) {
  # Which of the six role rows carries the purple selection highlight (the most blue-over-green row).
  $best = -1; $bestScore = -1000
  for ($i = 0; $i -lt 6; $i++) {
    $y0 = [int](768 + 36.9 * $i); $sum = 0; $cnt = 0
    for ($y = $y0 - 6; $y -le $y0 + 6; $y += 3) { for ($x = 80; $x -lt 480; $x += 20) { $c = $bmp.GetPixel($x, $y); $sum += ($c.B - $c.G); $cnt++ } }
    $score = $sum / $cnt
    if ($score -gt $bestScore) { $bestScore = $score; $best = $i }
  }
  return $best
}
$n = 0; $saved = $null; $prev = $null
$end = (Get-Date).AddSeconds($Seconds)
while ((Get-Date) -lt $end) {
  $b = Grab; $sig = Sig $b
  if ($sig -eq $prev -and $sig -ne $saved) {
    $n++; $b.Save((Join-Path $OutDir ('{0:d3}.png' -f $n)), [System.Drawing.Imaging.ImageFormat]::Png); $saved = $sig
    "saved {0:d3}" -f $n
  }
  $prev = $sig; $b.Dispose()
  Start-Sleep -Milliseconds 250
}
"done, $n frames"

