# Makes every logo and app icon file from the CraftDeck logo artwork:
#   - CraftDeck (the launcher): assets\craftdeck.png/.ico/.icns and the three app tiles it shows.
#   - SketchDeck, FrameDeck, MotionDeck: every icon file each app uses (PNG sizes, Windows .ico,
#     Mac .icns and padded Mac PNGs, Linux hicolor PNGs, SVGs that hold the PNG, web favicons).
# Run it again whenever the artwork changes (safe to re-run; it overwrites the same files):
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\make-assets.ps1
#
# Sources, for each of the four (craftdeck, sketchdeck, framedeck, motiondeck):
#   1. The HD logos in final\hd\, when they exist:
#        <name>-2048.png      square, see-through rounded corners: every Windows/Linux/web/in-app
#                             PNG is a downscale of it (high-quality bicubic, done here)
#        <name>-mac-1024.png  the Mac icon on Apple's grid (margin and shadow): the Mac PNGs
#        windows\<name>.ico   copied as the Windows icon (16-256 px)
#        mac\<name>.icns      copied as the Mac bundle icon
#      A missing .ico / .icns is made here from the PNGs.
#   2. otherwise the old artwork: final\craftdeck.png (1254 px) or one 353 px tile of
#      final\apps-sketch-frame-motion.png, cut out with rounded corners. Its 512 and 1024 px files
#      are upscales and a bit soft.
Add-Type -AssemblyName System.Drawing
$src = 'D:\91Ninjas work projects\CraftDeck logo\final'
$hd = Join-Path $src 'hd'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$out = Join-Path $repo 'assets'

# The artwork's tile, `size` px at (x, y), drawn `to` px wide with see-through rounded corners.
# `pad` leaves a see-through margin around it (Apple's grid: the tile is 824 of 1024 px).
function New-Tile($img, [int]$x, [int]$y, [int]$size, [int]$to, [double]$radius = 0.215, [int]$pad = 0) {
    $inner = $to - 2 * $pad
    $tmp = New-Object System.Drawing.Bitmap $inner, $inner, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $tg = [System.Drawing.Graphics]::FromImage($tmp)
    $tg.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $tg.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $attr = New-Object System.Drawing.Imaging.ImageAttributes
    $attr.SetWrapMode([System.Drawing.Drawing2D.WrapMode]::TileFlipXY)
    $tg.DrawImage($img, (New-Object System.Drawing.Rectangle 0, 0, $inner, $inner), $x, $y, $size, $size, [System.Drawing.GraphicsUnit]::Pixel, $attr)
    $tg.Dispose(); $attr.Dispose()

    $bmp = New-Object System.Drawing.Bitmap $to, $to, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    if ($radius -le 0) {
        # An HD source already has its own see-through corners: use it as it is.
        $g.DrawImageUnscaled($tmp, $pad, $pad)
        $tmp.Dispose(); $g.Dispose()
        return $bmp
    }
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    # Clip to the artwork's rounded square, so the corners are see-through on any background.
    $d = $inner * $radius * 2; $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $p.AddArc($pad, $pad, $d, $d, 180, 90); $p.AddArc($pad + $inner - $d, $pad, $d, $d, 270, 90)
    $p.AddArc($pad + $inner - $d, $pad + $inner - $d, $d, $d, 0, 90); $p.AddArc($pad, $pad + $inner - $d, $d, $d, 90, 90); $p.CloseFigure()
    $brush = New-Object System.Drawing.TextureBrush $tmp
    $brush.TranslateTransform($pad, $pad)
    $g.FillPath($brush, $p)
    $brush.Dispose(); $tmp.Dispose(); $p.Dispose(); $g.Dispose()
    return $bmp
}

function Get-TilePng($img, [int[]]$tile, [int]$to, [double]$radius = 0.215, [int]$pad = 0) {
    $bmp = New-Tile $img $tile[0] $tile[1] $tile[2] $to $radius $pad
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    return , $ms.ToArray()
}

function Save-Bytes([string]$path, [byte[]]$bytes) {
    $dir = Split-Path $path
    if (-not (Test-Path $dir)) { New-Item -ItemType Directory -Force $dir | Out-Null }
    [System.IO.File]::WriteAllBytes($path, $bytes)
}

# A multi-size .ico whose entries are PNGs (Windows Vista and later read these).
function Get-Ico([int[]]$sizes, $pngs) {
    $ms = New-Object System.IO.MemoryStream
    $w = New-Object System.IO.BinaryWriter $ms
    $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
    $offset = 6 + 16 * $sizes.Count
    for ($i = 0; $i -lt $sizes.Count; $i++) {
        $s = $sizes[$i]; $b = if ($s -ge 256) { 0 } else { $s }
        $w.Write([byte]$b); $w.Write([byte]$b); $w.Write([byte]0); $w.Write([byte]0)
        $w.Write([uint16]1); $w.Write([uint16]32)
        $w.Write([uint32]$pngs[$i].Length); $w.Write([uint32]$offset)
        $offset += $pngs[$i].Length
    }
    foreach ($p in $pngs) { $w.Write([byte[]]$p) }
    $w.Flush()
    return , $ms.ToArray()
}

# A Mac .icns: the 'icns' header and one PNG chunk per slot (big-endian lengths).
function Get-Icns($chunks) {
    $ms = New-Object System.IO.MemoryStream
    $be = { param([uint32]$v) $b = [BitConverter]::GetBytes($v); [Array]::Reverse($b); , $b }
    $total = 8
    foreach ($c in $chunks) { $total += 8 + $c[1].Length }
    $ms.Write([Text.Encoding]::ASCII.GetBytes('icns'), 0, 4)
    $t = & $be $total; $ms.Write($t, 0, 4)
    foreach ($c in $chunks) {
        $ms.Write([Text.Encoding]::ASCII.GetBytes($c[0]), 0, 4)
        $l = & $be (8 + $c[1].Length); $ms.Write($l, 0, 4)
        $ms.Write($c[1], 0, $c[1].Length)
    }
    return , $ms.ToArray()
}

# An SVG holding the PNG (a 512-unit square), for whatever wants the icon as an SVG.
function Save-SvgPng([string]$path, [byte[]]$png) {
    $b64 = [Convert]::ToBase64String($png)
    $svg = "<svg xmlns=`"http://www.w3.org/2000/svg`" xmlns:xlink=`"http://www.w3.org/1999/xlink`" width=`"512`" height=`"512`" viewBox=`"0 0 512 512`">`n" +
        "<image width=`"512`" height=`"512`" xlink:href=`"data:image/png;base64,$b64`" href=`"data:image/png;base64,$b64`"/>`n</svg>`n"
    Save-Bytes $path ([Text.Encoding]::ASCII.GetBytes($svg))
}

# Each of the four: its source picture and the square in it (x, y, size, corner radius; radius 0 =
# use as it is). An HD file wins; otherwise the old artwork.
$sheet = $null
function Get-Source([string]$name, [string]$file) {
    if (Test-Path $file) {
        $img = [System.Drawing.Image]::FromFile($file)
        if ($img.Width -ne $img.Height) { throw "$file must be square (it is $($img.Width)x$($img.Height))" }
        Write-Host "$name : $file ($($img.Width) px)"
        return @{ img = $img; tile = @(0, 0, $img.Width); radius = 0.0; hd = $true }
    }
    if ($name -eq 'craftdeck') {
        Write-Host "$name : old artwork craftdeck.png"
        return @{ img = [System.Drawing.Image]::FromFile("$src\craftdeck.png"); tile = @(59, 59, 1136); radius = 0.224; hd = $false }
    }
    if (-not $script:sheet) { $script:sheet = [System.Drawing.Image]::FromFile("$src\apps-sketch-frame-motion.png") }
    $x = @{ sketchdeck = 45; framedeck = 453; motiondeck = 860 }[$name]
    Write-Host "$name : old artwork apps-sketch-frame-motion.png (353 px tile, upscaled for 512/1024)"
    return @{ img = $script:sheet; tile = @($x, 437, 353); radius = 0.215; hd = $false }
}

$icoSizes = 16, 24, 32, 48, 64, 128, 256
$macPad = { param($s) [int][Math]::Round($s * 100 / 1024) }

foreach ($a in 'craftdeck', 'sketchdeck', 'framedeck', 'motiondeck') {
    # Windows, Linux, the web and the apps' own windows: the edge-to-edge icon.
    $s0 = Get-Source $a (Join-Path $hd "$a-2048.png")
    $png = @{}
    foreach ($s in 16, 24, 32, 48, 64, 128, 192, 256, 512, 1024) { $png[$s] = Get-TilePng $s0.img $s0.tile $s $s0.radius }
    # Mac: the icon on Apple's grid (824 of 1024 px, see-through margin): hd\<app>-mac-1024.png as
    # drawn (margin and shadow included), else the same icon with a margin added here.
    $m0 = Get-Source $a (Join-Path $hd "$a-mac-1024.png")
    $mac = @{}
    foreach ($s in 16, 32, 64, 128, 256, 512, 1024) {
        $mac[$s] = if ($m0.hd) { Get-TilePng $m0.img $m0.tile $s 0 } else { Get-TilePng $m0.img $m0.tile $s $m0.radius (& $macPad $s) }
    }
    foreach ($x in $s0, $m0) { if ($x.img -ne $sheet) { $x.img.Dispose() } }
    # Windows .ico (16-256 px): hd\windows\<app>.ico when there is one, else made here.
    $icoFile = Join-Path $hd "windows\$a.ico"
    $ico = if (Test-Path $icoFile) { , [System.IO.File]::ReadAllBytes($icoFile) } else { Get-Ico $icoSizes ($icoSizes | ForEach-Object { , $png[$_] }) }
    # Mac .icns: hd\mac\<app>.icns when there is one, else made here from the Mac PNGs.
    $icnsFile = Join-Path $hd "mac\$a.icns"
    $icns = if (Test-Path $icnsFile) { , [System.IO.File]::ReadAllBytes($icnsFile) } else {
        Get-Icns @(
            , @('icp4', $mac[16]); , @('icp5', $mac[32]); , @('ic07', $mac[128]); , @('ic08', $mac[256]); , @('ic09', $mac[512]); , @('ic10', $mac[1024]);
            , @('ic11', $mac[32]); , @('ic12', $mac[64]); , @('ic13', $mac[256]); , @('ic14', $mac[512]))
    }

    if ($a -eq 'craftdeck') {
        # CraftDeck's window and exe icon, and its Mac bundle icon (packaging/mac/make-app.sh).
        Save-Bytes "$out\craftdeck.png" $png[256]
        Save-Bytes "$out\craftdeck.ico" $ico
        Save-Bytes "$out\craftdeck.icns" $icns
        continue
    }
    # CraftDeck's own window shows each app's tile.
    Save-Bytes "$out\$a.png" $png[192]
    switch ($a) {
        'sketchdeck' {
            $dir = "$repo\sketchdeck\assets\app-icon"; $code = 'lumen'; $id = 'local.lumen'; $hicolor = 16, 32, 48, 64, 128, 256, 512
            foreach ($s in 16, 32, 48, 64, 128, 256, 512, 1024) { Save-Bytes "$dir\lumen-$s.png" $png[$s] }
        }
        'framedeck' {
            $dir = "$repo\framedeck\assets\app-icon"; $code = 'videokit'; $id = 'com.ninetyoneninjas.framedeck'; $hicolor = 16, 24, 32, 48, 64, 128, 256, 512
            Save-Bytes "$repo\framedeck\apps\videokit-web\web\favicon.png" $png[128]
        }
        'motiondeck' {
            $dir = "$repo\motiondeck\assets\app-icon"; $code = 'motionkit'; $id = 'com.ninetyoneninjas.motiondeck'; $hicolor = 16, 24, 32, 48, 64, 128, 256, 512
            Save-SvgPng "$repo\motiondeck\apps\motionkit-web\web\favicon.svg" $png[256]
        }
    }
    foreach ($s in $hicolor) { Save-Bytes "$dir\hicolor\${s}x${s}\apps\$id.png" $png[$s] }
    Save-SvgPng "$dir\hicolor\scalable\apps\$id.svg" $png[256]
    Save-SvgPng "$dir\$code.svg" $png[512]
    Save-SvgPng "$dir\$code-small.svg" $png[256]
    Save-Bytes "$dir\$code.ico" $ico
    # The Mac app bundle's icon (packaging/mac/make-app.sh copies it into <App>.app).
    Save-Bytes "$dir\$code.icns" $icns
    # The Dock icon while the app runs on a Mac.
    Save-Bytes "$dir\$code-macos-512.png" $mac[512]
    # The Nightly channel (not built for CraftDeck) uses the same icon.
    Save-Bytes "$dir\$code-nightly.ico" $ico
    if ($a -ne 'sketchdeck') {
        Save-Bytes "$dir\$code-1024.png" $png[1024]
        Save-Bytes "$dir\$code-nightly.icns" $icns
        Save-Bytes "$dir\$code-nightly.png" $png[256]
        Save-Bytes "$dir\$code-nightly-1024.png" $mac[1024]
        Save-Bytes "$dir\$code-nightly-macos-512.png" $mac[512]
    }
}
if ($sheet) { $sheet.Dispose() }
Write-Host 'done'
