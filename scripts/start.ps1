param([switch]$Simulate)
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
if (!(Test-Path target/release/nemofm.exe) -or !(Test-Path web/dist/index.html)) { & "$PSScriptRoot/build.ps1" }
if ($Simulate) { & .\target\release\nemofm.exe --simulate } else { & .\target\release\nemofm.exe }
exit $LASTEXITCODE
