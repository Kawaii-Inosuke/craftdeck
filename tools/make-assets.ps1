# Makes the PNG and ICO files in assets\ from the CraftDeck logo artwork.
# Run once by hand when the artwork changes: powershell -File tools\make-assets.ps1
Add-Type -AssemblyName System.Drawing
$src = 'D:\91Ninjas work projects\CraftDeck logo\final'
$out = Join-Path $PSScriptRoot '..\assets'

function Save-Square($img, [int]$x, [int]$y, [int]$size, [int]$to, [string]$path, [double]$radius = 0.215) {
    $bmp = New-Object System.Drawing.Bitmap $to, $to, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    # Clip to the artwork's rounded square, so the corners are see-through on any background.
    $d = $to * $radius * 2; $path2 = New-Object System.Drawing.Drawing2D.GraphicsPath
    $path2.AddArc(0, 0, $d, $d, 180, 90); $path2.AddArc($to - $d, 0, $d, $d, 270, 90)
    $path2.AddArc($to - $d, $to - $d, $d, $d, 0, 90); $path2.AddArc(0, $to - $d, $d, $d, 90, 90); $path2.CloseFigure()
    $tmp = New-Object System.Drawing.Bitmap $to, $to, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $tg = [System.Drawing.Graphics]::FromImage($tmp)
    $tg.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $tg.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $tg.DrawImage($img, (New-Object System.Drawing.Rectangle 0, 0, $to, $to), $x, $y, $size, $size, [System.Drawing.GraphicsUnit]::Pixel)
    $tg.Dispose()
    $brush = New-Object System.Drawing.TextureBrush $tmp
    $g.FillPath($brush, $path2)
    $brush.Dispose(); $tmp.Dispose(); $path2.Dispose()
    $g.Dispose()
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

$logo = [System.Drawing.Image]::FromFile("$src\craftdeck.png")
Save-Square $logo 59 59 1136 256 "$out\craftdeck.png" 0.224
$icoSizes = 16, 24, 32, 48, 64, 128, 256
$pngs = @()
foreach ($s in $icoSizes) {
    $p = "$out\ico-$s.png"
    Save-Square $logo 59 59 1136 $s $p 0.224
    $pngs += , [System.IO.File]::ReadAllBytes($p)
    Remove-Item $p
}
$logo.Dispose()

# A multi-size .ico whose entries are PNGs (Windows Vista and later read these).
$ms = New-Object System.IO.MemoryStream
$w = New-Object System.IO.BinaryWriter $ms
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$icoSizes.Count)
$offset = 6 + 16 * $icoSizes.Count
for ($i = 0; $i -lt $icoSizes.Count; $i++) {
    $s = $icoSizes[$i]; $b = if ($s -ge 256) { 0 } else { $s }
    $w.Write([byte]$b); $w.Write([byte]$b); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([uint16]1); $w.Write([uint16]32)
    $w.Write([uint32]$pngs[$i].Length); $w.Write([uint32]$offset)
    $offset += $pngs[$i].Length
}
foreach ($p in $pngs) { $w.Write($p) }
$w.Flush()
[System.IO.File]::WriteAllBytes("$out\craftdeck.ico", $ms.ToArray())

$apps = [System.Drawing.Image]::FromFile("$src\apps-sketch-frame-motion.png")
Save-Square $apps 45 437 353 192 "$out\sketchdeck.png"
Save-Square $apps 453 437 353 192 "$out\framedeck.png"
Save-Square $apps 860 437 353 192 "$out\motiondeck.png"
$apps.Dispose()

