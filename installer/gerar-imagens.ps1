# Gera as imagens do assistente (installer\wizard-*.bmp) a partir de assets\TaskbarZ.png:
# BMP de 32 bits com transparencia, nos tamanhos do Inno Setup para 100% a 200% de escala.
#   powershell -ExecutionPolicy Bypass -File installer\gerar-imagens.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$raiz = Split-Path $PSScriptRoot
$logo = [System.Drawing.Image]::FromFile((Join-Path $raiz 'assets\TaskbarZ.png'))

function Salvar-Bmp($nome, $largura, $altura, $lado) {
    $bmp = New-Object System.Drawing.Bitmap $largura, $altura, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.Clear([System.Drawing.Color]::Transparent)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.DrawImage($logo, [int](($largura - $lado) / 2), [int](($altura - $lado) / 2), $lado, $lado)
    $g.Dispose()
    $bmp.Save((Join-Path $PSScriptRoot $nome), [System.Drawing.Imaging.ImageFormat]::Bmp)
    $bmp.Dispose()
}

foreach ($escala in 100, 125, 150, 175, 200) {
    $f = $escala / 100
    $l = [int][math]::Round(164 * $f); $a = [int][math]::Round(314 * $f)
    Salvar-Bmp "wizard-$escala.bmp" $l $a ([int]($l * 0.62))
    $p = [int][math]::Round(55 * $f)
    Salvar-Bmp "wizard-small-$escala.bmp" $p $p ([int]($p * 0.86))
}
$logo.Dispose()
Get-ChildItem $PSScriptRoot -Filter 'wizard-*.bmp' | ForEach-Object { $_.Name }
