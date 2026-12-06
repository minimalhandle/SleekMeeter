# Build and package a portable local test build into dist\release. This script has no publishing step.
# Run from the repo root:  npm run package:dev
# The build is stamped <version>-dev (for example 0.22.0-beta.1-dev) so it can't be mistaken
# for an official release, and so the in-app updater sees the published version as newer and
# moves it on once that's out. The version files are put back afterwards.
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'file-hash.ps1')
$root = Split-Path $PSScriptRoot -Parent
Set-Location -LiteralPath $root
$base = (Get-Content -LiteralPath (Join-Path $root 'package.json') | ConvertFrom-Json).version
if ($base -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$') { throw "package.json has an unexpected version: $base" }
$ver = if ($base.EndsWith('-dev')) { $base } else { "$base-dev" }

# Stamp the -dev version into every place the build reads it from, then restore them.
$stamped = [ordered]@{
    'package.json'              = '("version":\s*")[^"]+(")'
    'src-tauri\tauri.conf.json' = '("version":\s*")[^"]+(")'
    'src-tauri\Cargo.toml'      = '(?m)(^version\s*=\s*")[^"]+(")'
    'src-tauri\Cargo.lock'      = '(name = "sleekmeeter"\r?\nversion = ")[^"]+(")'
}
$saved = @{}
$previousBuildId = $env:SLEEKMEETER_BUILD_ID
$buildId = [guid]::NewGuid().ToString('N').Substring(0, 12)
try {
    foreach ($f in $stamped.Keys) {
        $path = Join-Path $root $f
        $original = [IO.File]::ReadAllBytes($path)
        $text = [IO.File]::ReadAllText($path)
        $pattern = [regex]::new($stamped[$f])
        if (-not $pattern.IsMatch($text)) { throw "Couldn't stamp the version in $f" }
        $new = $pattern.Replace($text, "`${1}$ver`${2}", 1)
        $saved[$path] = $original
        [IO.File]::WriteAllText($path, $new, [Text.UTF8Encoding]::new($false))
    }
    # Only the per-user installer: the MSI format can't carry a version like 0.22.0-beta.1-dev.
    Remove-Item (Join-Path $root 'src-tauri\target\release\bundle\nsis\*.exe') -Force -ErrorAction SilentlyContinue
    $env:SLEEKMEETER_BUILD_ID = $buildId
    & (Join-Path $root 'node_modules\.bin\tauri.cmd') build --bundles nsis
    if ($LASTEXITCODE -ne 0) { throw 'The local build failed.' }
} finally {
    $env:SLEEKMEETER_BUILD_ID = $previousBuildId
    foreach ($path in $saved.Keys) { [IO.File]::WriteAllBytes($path, $saved[$path]) }
}

$out = Join-Path $root 'dist\release'
New-Item -ItemType Directory -Path $out -Force | Out-Null

# The installer: per-user, no administrator rights, and the in-app updater can move it on.
$nsis = Get-ChildItem (Join-Path $root 'src-tauri\target\release\bundle\nsis') -Filter "*_$($ver)_*-setup.exe" | Select-Object -First 1
if (-not $nsis) { throw "No setup for version $ver was produced" }
$setup = Join-Path $out "Sleekmeeter-$ver-setup.exe"
$portable = Join-Path $out ('.portable-' + [guid]::NewGuid())
New-Item -ItemType Directory -Path $portable | Out-Null
$files = @('Sleekmeeter.exe', 'README.md', 'THIRD-PARTY-NOTICES.txt', 'LICENSE.txt') | ForEach-Object { Join-Path $portable $_ }
$zip = Join-Path $out "Sleekmeeter-$ver-portable.zip"
try {
    Copy-Item -LiteralPath 'src-tauri\target\release\sleekmeeter.exe' -Destination $files[0]
    Copy-Item -LiteralPath 'docs\dev-build-readme.md' -Destination $files[1]
    # One notices file: nnnoiseless (CPU noise removal), then sonora (CPU echo removal).
    $notices = (Get-Content -Raw -LiteralPath 'docs\third-party\nnnoiseless.txt') + "`r`n`r`n----------------------------------------`r`n`r`n" + (Get-Content -Raw -LiteralPath 'docs\third-party\sonora.txt')
    [IO.File]::WriteAllText($files[2], $notices)
    Copy-Item -LiteralPath LICENSE -Destination $files[3]
    Compress-Archive -LiteralPath $files -DestinationPath $zip -Force
} finally {
    Remove-Item -LiteralPath $files -Force -ErrorAction SilentlyContinue
    [IO.Directory]::Delete($portable)
}
Copy-Item -LiteralPath $nsis.FullName -Destination $setup -Force
$hash = Get-SleekmeeterSha256 $zip
Set-Content -LiteralPath "$zip.sha256" -Value "$hash  $(Split-Path $zip -Leaf)" -Encoding ascii
Write-Host "Local test build ($ver)"
Write-Host "Build ID: $buildId"
Write-Host "Setup: $setup"
Write-Host "Portable zip: $zip"
Write-Host "SHA256 (zip): $hash"
