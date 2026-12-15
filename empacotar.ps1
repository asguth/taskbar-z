# Gera dist\TaskbarZ-Setup-<versao>.exe (instalador com o TaskbarZ.exe embutido).
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo build --release -p taskbar-z
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo build --release -p instalador
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$versao = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\release\TaskbarZ-Setup.exe "dist\TaskbarZ-Setup-$versao.exe" -Force
Write-Host "dist\TaskbarZ-Setup-$versao.exe"
