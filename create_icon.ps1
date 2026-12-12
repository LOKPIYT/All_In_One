# Simple script to create icon - run manually
Add-Type -AssemblyName System.Drawing

$size = 256
$bmp = New-Object System.Drawing.Bitmap($size, $size)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode = 'AntiAlias'

# Blue background
$g.Clear([System.Drawing.Color]::FromArgb(98, 128, 255))

# White squares
$white = [System.Drawing.Brushes]::White
$g.FillRectangle($white, 50, 50, 70, 70)
$g.FillRectangle($white, 140, 50, 50, 50)
$g.FillRectangle($white, 50, 140, 50, 50)
$g.FillRectangle($white, 140, 140, 50, 50)

$bmp.Save("$PSScriptRoot\icon.png")
Write-Host "Icon saved to icon.png"
