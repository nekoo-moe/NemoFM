$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
npm.cmd ci --prefix web --no-audit
if ($LASTEXITCODE) { throw 'Dependency installation failed' }
npm.cmd run build --prefix web
if ($LASTEXITCODE) { throw 'Studio build failed' }
& "$PSScriptRoot/build-nemo.ps1"
cargo build --release --locked
if ($LASTEXITCODE) { throw 'Native build failed' }
