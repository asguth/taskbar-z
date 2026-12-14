# Gera dist\TaskbarZ-Setup-<versao>.exe: compila o TaskbarZ.exe e monta o instalador com o Inno
# Setup 6.7.4+ (installer\taskbarz.iss). O ISCC vem da variavel ISCC (o GitHub Actions define) ou
# das pastas padrao do Inno Setup. Para instalar: winget install JRSoftware.InnoSetup
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo build --release -p taskbar-z
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$versao = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value

$iscc = $env:ISCC
if (-not $iscc) {
    $iscc = @(
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
        "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    ) | Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $iscc) { throw "ISCC.exe (Inno Setup 6.7.4+) nao encontrado. Instale com: winget install JRSoftware.InnoSetup" }

New-Item -ItemType Directory -Force dist | Out-Null
& $iscc /Q "/DAppVersion=$versao" "/DSourceExe=$PSScriptRoot\target\release\TaskbarZ.exe" "/O$PSScriptRoot\dist" installer\taskbarz.iss
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Write-Host "dist\TaskbarZ-Setup-$versao.exe"
