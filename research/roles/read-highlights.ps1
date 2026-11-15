# Reads FM27 profile role highlights from 2560x1392 screenshots by sampling each attribute row's
# left-edge bar colour. Usage: powershell -File read-highlights.ps1 <png> [<png> ...]
#        -Gk switches to the goalkeeper profile's grid (Goalkeeping column first; Technical under Physical).
param([switch]$Gk, [Parameter(ValueFromRemainingArguments = $true)][string[]]$Paths)
Add-Type -AssemblyName System.Drawing
$mental = @{ x=891;  names=@('aggression','anticipation','bravery','composure','concentration','decisions','determination','flair','leadership','off_the_ball','positioning','teamwork','vision','work_rate') }
$physical = @{ x=1246; names=@('acceleration','agility','balance','jumping_reach','natural_fitness','pace','stamina','strength') }
if ($Gk) {
  $cols = @(
    @{ x=536; names=@('aerial_reach','command_of_area','communication','eccentricity','first_touch','handling','kicking','one_on_ones','passing','punching','reflexes','rushing_out','throwing') },
    $mental, $physical,
    @{ x=1246; y0=737; names=@('free_kicks','penalty_taking','technique') })
} else {
  $cols = @(
    @{ x=536;  names=@('crossing','dribbling','finishing','first_touch','heading','long_shots','marking','passing','tackling','technique') },
    $mental, $physical)
}
# Bar colours (sampled): ip key green 37,227,129; ip preferable blue 24,116,236; oop key pink 232,88,182;
# oop preferable violet 134,0,197. Matched by hue, not exact RGB, since row hover and scaling shift them a little.
# The oop rules were checked on 39 Out of Possession screenshots (2026-11-14).
function Get-Kind($c) {
  if ($c.G -gt $c.R + 60 -and $c.G -gt $c.B + 20) { return 'ip key' }
  if ($c.B -gt $c.R + 80 -and $c.B -gt $c.G + 40) { return 'ip preferable' }
  if ($c.R -gt $c.G + 100 -and $c.B -gt $c.G + 50 -and $c.R -gt $c.B + 20) { return 'oop key' }
  if ($c.B -gt $c.R + 30 -and $c.R -gt $c.G + 60) { return 'oop preferable' }
  return $null
}
foreach ($p in $Paths) {
  $bmp = New-Object System.Drawing.Bitmap $p
  if ($bmp.Width -ne 2560 -or $bmp.Height -lt 1392) { "$p : expected 2560x1392, got $($bmp.Width)x$($bmp.Height)"; $bmp.Dispose(); continue }
  $out = [ordered]@{}
  foreach ($col in $cols) {
    for ($i = 0; $i -lt $col.names.Count; $i++) {
      $y0 = if ($col.y0) { $col.y0 } else { 436 }
      $y = $y0 + [int][math]::Round($i * 34.6)
      # The goalkeeper profile's columns sit up to 13 px left of where the earlier shots had them, so look wider there.
      $w = if ($Gk) { 18 } else { 8 }
      foreach ($x in ($col.x - $w)..($col.x + $w)) {
        $c = $bmp.GetPixel($x, $y)
        $k = Get-Kind $c
        if ($k) {
          if (-not $out.Contains($k)) { $out[$k] = @() }
          $out[$k] += $col.names[$i]
          break
        }
      }
    }
  }
  "== $p"
  foreach ($k in $out.Keys) { "  ${k}: " + ($out[$k] -join ', ') }
  $bmp.Dispose()
}


