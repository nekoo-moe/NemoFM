$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
cargo build --manifest-path nemo-bridge/Cargo.toml --locked
if ($LASTEXITCODE) { throw 'NemoMusic account bridge build failed' }
