# Compile the app and stage the standalone Windows build.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Set-Location -LiteralPath $root

npx tauri build --no-bundle
if ($LASTEXITCODE -ne 0) { throw 'tauri build failed' }

$out = Join-Path $root 'dist\release\Sleekmeeter'
New-Item -ItemType Directory -Path $out -Force | Out-Null
Copy-Item -LiteralPath 'src-tauri\target\release\sleekmeeter.exe' -Destination (Join-Path $out 'Sleekmeeter.exe') -Force
Copy-Item -LiteralPath README.md -Destination $out -Force
Write-Host "Standalone build: $out"
