# Draws the NSIS installer's header (150x57) and sidebar (164x314) images from the small app icon
# (the FMC mark without the "FM COMPANION" subtitle, which the images print beside or under it).
# Run from anywhere: powershell -NoProfile -File app/src-tauri/installer/make-images.ps1
# Redraw after changing app/src/assets/fmc-icon.png. Colours follow the app's window
# background (#0a0f0c) and the pitch (--grass-base #1d5a2e, --shirt-stroke #7fc48f).

Add-Type -AssemblyName System.Drawing
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$icon = [System.Drawing.Image]::FromFile((Join-Path $here "..\..\src\assets\fmc-icon.png"))

function New-Canvas([int]$w, [int]$h) {
    $bmp = New-Object System.Drawing.Bitmap $w, $h, ([System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.PixelOffsetMode = 'HighQuality'
    $g.TextRenderingHint = 'AntiAliasGridFit'
    # dark green-black at the top, deep grass at the bottom
    $rect = New-Object System.Drawing.Rectangle 0, 0, $w, $h
    $grad = New-Object System.Drawing.Drawing2D.LinearGradientBrush $rect, ([System.Drawing.Color]::FromArgb(10, 15, 12)), ([System.Drawing.Color]::FromArgb(15, 44, 24)), 90
    $g.FillRectangle($grad, $rect)
    return @($bmp, $g)
}

function Draw-Centered($g, [string]$text, $font, $brush, [int]$w, [float]$y) {
    $size = $g.MeasureString($text, $font)
    $g.DrawString($text, $font, $brush, [float](($w - $size.Width) / 2), $y)
}

$chalk = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(38, 255, 255, 255)), 1.5
$white = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(236, 240, 239))
$green = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(127, 196, 143))
$stripe = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(14, 255, 255, 255))

# Sidebar: 164x314, shown beside the welcome and finish pages.
$w = 164; $h = 314
$bmp, $g = New-Canvas $w $h
for ($y = 160; $y -lt $h; $y += 38) { $g.FillRectangle($stripe, 0, $y, $w, 19) }   # mowing stripes
$g.DrawLine($chalk, 0, 236, $w, 236)                                              # halfway line
$g.DrawEllipse($chalk, ($w / 2) - 44, 236 - 44, 88, 88)                           # centre circle
$g.FillEllipse((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(80, 255, 255, 255))), ($w / 2) - 2.5, 233.5, 5, 5)
$g.DrawImage($icon, [int](($w - 72) / 2), 34, 72, 72)
$title = New-Object System.Drawing.Font "Segoe UI Semibold", 13
$sub = New-Object System.Drawing.Font "Segoe UI", 8
Draw-Centered $g "FM Companion" $title $white $w 116
Draw-Centered $g "for Football Manager" $sub $green $w 141
$bmp.Save((Join-Path $here "sidebar.bmp"), [System.Drawing.Imaging.ImageFormat]::Bmp)
$g.Dispose(); $bmp.Dispose()

# Header: 150x57, top left of every inner page.
$w = 150; $h = 57
$bmp, $g = New-Canvas $w $h
$g.DrawLine($chalk, 0, $h - 1, $w, $h - 1)
$g.DrawImage($icon, 10, 10, 37, 37)
$name = New-Object System.Drawing.Font "Segoe UI Semibold", 10
$tag = New-Object System.Drawing.Font "Segoe UI", 7
$g.DrawString("FM Companion", $name, $white, 52, 13)
$g.DrawString("for Football Manager", $tag, $green, 54, 31)
$bmp.Save((Join-Path $here "header.bmp"), [System.Drawing.Imaging.ImageFormat]::Bmp)
$g.Dispose(); $bmp.Dispose()

$icon.Dispose()
"wrote sidebar.bmp and header.bmp in $here"
