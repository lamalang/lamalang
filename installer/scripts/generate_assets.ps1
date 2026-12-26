<#
.SYNOPSIS
Generate the branded Windows installer assets from the approved project artwork.

.DESCRIPTION
Reads docs/public/assets/navbar-logo.png (read-only) and writes:
  installer/windows/assets/lama.ico             (16, 32, 48, 256 px, PNG-compressed entries)
  installer/windows/assets/wizard-sidebar.bmp   (164x314, slate #161B22 background)
  installer/windows/assets/wizard-sidebar@2x.bmp (328x628)
  installer/windows/assets/wizard-header.bmp    (55x58)
  installer/windows/assets/wizard-header@2x.bmp (110x116)
  installer/windows/assets/lama.png             (256x256)

Uses System.Drawing from Windows PowerShell, so no Python/Pillow is needed.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Drawing

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$source = Join-Path $repoRoot 'docs\public\assets\navbar-logo.png'
$outDir = Join-Path $repoRoot 'installer\windows\assets'

if (-not (Test-Path -LiteralPath $source)) {
    throw "Source artwork not found: $source"
}
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

$slate = [System.Drawing.Color]::FromArgb(0x16, 0x1B, 0x22)

function New-ResizedBitmap {
    param([System.Drawing.Image]$Image, [int]$Width, [int]$Height)
    $bitmap = New-Object System.Drawing.Bitmap($Width, $Height)
    $bitmap.SetResolution(96, 96)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.Clear($slate)
    $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $graphics.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
    $scale = [Math]::Min($Width / $Image.Width, $Height / $Image.Height)
    $drawWidth = [int][Math]::Round($Image.Width * $scale)
    $drawHeight = [int][Math]::Round($Image.Height * $scale)
    $x = [int][Math]::Floor(($Width - $drawWidth) / 2)
    $y = [int][Math]::Floor(($Height - $drawHeight) / 2)
    $graphics.DrawImage($Image, $x, $y, $drawWidth, $drawHeight)
    $graphics.Dispose()
    return $bitmap
}

function New-RgbBitmap {
    param([System.Drawing.Image]$Image, [int]$Width, [int]$Height, [string]$Path)
    $composed = New-ResizedBitmap -Image $Image -Width $Width -Height $Height
    $rgb = New-Object System.Drawing.Bitmap($Width, $Height, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $rgb.SetResolution(96, 96)
    $graphics = [System.Drawing.Graphics]::FromImage($rgb)
    $graphics.DrawImageUnscaled($composed, 0, 0)
    $graphics.Dispose()
    $composed.Dispose()
    $rgb.Save($Path, [System.Drawing.Imaging.ImageFormat]::Bmp)
    $rgb.Dispose()
}

function ConvertTo-PngBytes {
    param([System.Drawing.Image]$Image, [int]$Width, [int]$Height)
    $composed = New-ResizedBitmap -Image $Image -Width $Width -Height $Height
    $stream = New-Object System.IO.MemoryStream
    $composed.Save($stream, [System.Drawing.Imaging.ImageFormat]::Png)
    $composed.Dispose()
    return $stream.ToArray()
}

$logo = [System.Drawing.Image]::FromFile($source)
try {
    # 256x256 PNG for UI/reference use.
    $png = New-ResizedBitmap -Image $logo -Width 256 -Height 256
    $png.Save((Join-Path $outDir 'lama.png'), [System.Drawing.Imaging.ImageFormat]::Png)
    $png.Dispose()

    # Multi-size ICO with PNG-compressed entries (supported by Windows Vista+).
    $sizes = @(16, 32, 48, 256)
    $images = @()
    foreach ($size in $sizes) {
        $images += ,@($size, (ConvertTo-PngBytes -Image $logo -Width $size -Height $size))
    }
    $icoPath = Join-Path $outDir 'lama.ico'
    $fileStream = [System.IO.File]::Create($icoPath)
    $writer = New-Object System.IO.BinaryWriter($fileStream)
    try {
        $writer.Write([UInt16]0)                 # reserved
        $writer.Write([UInt16]1)                 # type 1 = icon
        $writer.Write([UInt16]$images.Count)     # image count
        $offset = 6 + (16 * $images.Count)
        foreach ($entry in $images) {
            $size = [int]$entry[0]
            $bytes = [byte[]]$entry[1]
            $dim = if ($size -ge 256) { [byte]0 } else { [byte]$size }
            $writer.Write($dim)                  # width
            $writer.Write($dim)                  # height
            $writer.Write([byte]0)               # palette colors
            $writer.Write([byte]0)               # reserved
            $writer.Write([UInt16]1)             # color planes
            $writer.Write([UInt16]32)            # bits per pixel
            $writer.Write([UInt32]$bytes.Length) # data size
            $writer.Write([UInt32]$offset)       # data offset
            $offset += $bytes.Length
        }
        foreach ($entry in $images) {
            $writer.Write([byte[]]$entry[1])
        }
    }
    finally {
        $writer.Dispose()
        $fileStream.Dispose()
    }

    # Wizard sidebar (164x314) with @2x variant (328x628).
    New-RgbBitmap -Image $logo -Width 164 -Height 314 -Path (Join-Path $outDir 'wizard-sidebar.bmp')
    New-RgbBitmap -Image $logo -Width 328 -Height 628 -Path (Join-Path $outDir 'wizard-sidebar@2x.bmp')

    # Wizard header (55x58) with @2x variant (110x116).
    New-RgbBitmap -Image $logo -Width 55 -Height 58 -Path (Join-Path $outDir 'wizard-header.bmp')
    New-RgbBitmap -Image $logo -Width 110 -Height 116 -Path (Join-Path $outDir 'wizard-header@2x.bmp')
}
finally {
    $logo.Dispose()
}

Get-ChildItem -LiteralPath $outDir | Sort-Object Name | ForEach-Object {
    '{0,-28} {1,8} bytes' -f $_.Name, $_.Length
}
