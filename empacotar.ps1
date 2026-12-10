# Gera dist\TaskbarZ-Setup-<versao>.exe: compila o exe e a DLL do Explorer e monta o instalador
# com o Inno Setup 6 (instalador\TaskbarZ.iss). Usado localmente e pelo GitHub Actions.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo build --release -p taskbar-z -p taskbarz-explorer
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$versao = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
# VersionInfo do Windows so aceita numeros: 0.3.0-beta -> 0.3.0.0
$num = ($versao -split '-')[0]
$num = (($num -split '\.') + @('0', '0', '0', '0'))[0..3] -join '.'
$iscc = @(
    (Get-Command iscc.exe -ErrorAction SilentlyContinue).Source,
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) { throw "Inno Setup 6 nao encontrado. Instale com: winget install JRSoftware.InnoSetup" }
New-Item -ItemType Directory -Force dist | Out-Null
& $iscc /Q "/DVersao=$versao" "/DVersaoNum=$num" instalador\TaskbarZ.iss
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Write-Host "dist\TaskbarZ-Setup-$versao.exe"
