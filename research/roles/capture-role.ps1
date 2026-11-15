# One call per role: waits for the game to redraw, saves the game monitor as <Desktop>\FM Companion\OOP\<Name> - OOP.png
# (full 2560x1392) and prints which attributes are highlighted. Usage:
#   .\research\roles\capture-role.ps1 "Pressing Full-Back" [-Gk] [-Dir <folder>] [-Phase OOP]
param([Parameter(Mandatory = $true)][string]$Name, [switch]$Gk, [string]$Phase = 'OOP', [string]$Dir = (Join-Path ([Environment]::GetFolderPath('Desktop')) 'FM Companion\OOP'))
Start-Sleep -Milliseconds 700
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$png = Join-Path $Dir "$Name - $Phase.png"
& powershell -NoProfile -File (Join-Path $here 'capture-screen.ps1') $png | Out-Null
if ($Gk) { & powershell -NoProfile -File (Join-Path $here 'read-highlights.ps1') -Gk $png }
else { & powershell -NoProfile -File (Join-Path $here 'read-highlights.ps1') $png }
