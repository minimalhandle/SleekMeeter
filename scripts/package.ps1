# Builds everything you'd put on a GitHub release, into dist\release:
#   Sleekmeeter-<ver>-setup.exe  the installer: per-user, no administrator rights; points you to Voicemeeter if it's missing
#   Sleekmeeter-<ver>.msi        the all-users MSI (needs administrator rights)
#   Sleekmeeter-<ver>-portable.zip   Sleekmeeter.exe + README, no install
# Run from the repo root:  npm run package
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$ver = (Get-Content package.json | ConvertFrom-Json).version
# A full release must not leave the README calling a released version a beta.
if ($ver -notmatch '-') {
    $stale = Select-String -Path README.md -Pattern '^#+ .*\(beta\)' | ForEach-Object { "  line $($_.LineNumber): $($_.Line)" }
    if ($stale) { throw "README.md still marks a heading as beta for full release ${ver}:`n$($stale -join "`n")" }
    # The website's feature catalog labels are typed by hand, so they don't follow the version either.
    # Only this release's labels count: a 0.23.1 fix can ship while 0.24 features are still a test version.
    $minor = [regex]::Escape(($ver -split '\.')[0..1] -join '.')
    $stale = Select-String -Path site\content.js -Pattern "New in $minor \u00B7 test version" | ForEach-Object { "  line $($_.LineNumber): $($_.Line.Trim())" }
    if ($stale) { throw "site\content.js still calls $(($ver -split '\.')[0..1] -join '.') features a test version for full release ${ver}:`n$($stale -join "`n")" }
}
$out = Join-Path $root 'dist\release'
New-Item -ItemType Directory $out -Force | Out-Null

# Old MSIs from earlier versions pile up in the bundle folder; clear them so only this
# build's MSI can be picked up.
Remove-Item 'src-tauri\target\release\bundle\msi\*.msi' -Force -ErrorAction SilentlyContinue
Remove-Item 'src-tauri\target\release\bundle\nsis\*.exe' -Force -ErrorAction SilentlyContinue

# Sleekmeeter carries the plugin installer inside the exe, so make it from the current plugin first.
powershell -NoProfile -ExecutionPolicy Bypass -File streamdeck\package.ps1
if ($LASTEXITCODE -ne 0) { throw 'Packaging the Stream Deck plugin failed' }

# The MSI format only takes numbers after the dash, so a test version like 0.22.0-beta.1 ships
# without one (the installer and portable zip cover it).
$withMsi = $ver -notmatch '-' -or $ver -match '^\d+\.\d+\.\d+-\d+$'
if ($withMsi) {
    Write-Host "Building Sleekmeeter $ver (exe, installer and MSI)..."
    npx tauri build
} else {
    Write-Host "Building Sleekmeeter $ver (exe and installer; no MSI for this version)..."
    npx tauri build --bundles nsis
}
if ($LASTEXITCODE -ne 0) { throw 'tauri build failed' }

$exe = 'src-tauri\target\release\sleekmeeter.exe'
if ($withMsi) {
$msi = Get-ChildItem 'src-tauri\target\release\bundle\msi' -Filter "*_$($ver)_*.msi" | Select-Object -First 1
if (-not $msi) { throw "No MSI for version $ver was produced" }

# Double-check the MSI really is this version before it goes into the installer.
$wi = New-Object -ComObject WindowsInstaller.Installer
$db = $wi.GetType().InvokeMember('OpenDatabase', 'InvokeMethod', $null, $wi, @($msi.FullName, 0))
$view = $db.GetType().InvokeMember('OpenView', 'InvokeMethod', $null, $db, @("SELECT Value FROM Property WHERE Property='ProductVersion'"))
$view.GetType().InvokeMember('Execute', 'InvokeMethod', $null, $view, $null) | Out-Null
$rec = $view.GetType().InvokeMember('Fetch', 'InvokeMethod', $null, $view, $null)
$msiVer = $rec.GetType().InvokeMember('StringData', 'GetProperty', $null, $rec, 1)
$view.GetType().InvokeMember('Close', 'InvokeMethod', $null, $view, $null) | Out-Null
[System.Runtime.InteropServices.Marshal]::ReleaseComObject($db) | Out-Null
if ($msiVer -ne $ver) { throw "The MSI says version $msiVer but package.json says $ver" }
Write-Host "MSI: $($msi.Name) (version $msiVer)"

}

$nsis = Get-ChildItem 'src-tauri\target\release\bundle\nsis' -Filter "*_$($ver)_*-setup.exe" | Select-Object -First 1
if (-not $nsis) { throw "No per-user setup for version $ver was produced" }
Write-Host 'Making the portable zip...'
$tmp = Join-Path $out ('.portable-' + [guid]::NewGuid())
New-Item -ItemType Directory -Path $tmp | Out-Null
$files = 'Sleekmeeter.exe', 'README.md' | ForEach-Object { Join-Path $tmp $_ }
try {
    Copy-Item -LiteralPath $exe -Destination $files[0]
    Copy-Item -LiteralPath README.md -Destination $files[1]
    Compress-Archive -LiteralPath $files -DestinationPath (Join-Path $out "Sleekmeeter-$ver-portable.zip") -Force
} finally {
    Remove-Item -LiteralPath $files -Force -ErrorAction SilentlyContinue
    [IO.Directory]::Delete($tmp)
}

Copy-Item -LiteralPath $nsis.FullName -Destination (Join-Path $out "Sleekmeeter-$ver-setup.exe") -Force
if ($withMsi) {
    Copy-Item -LiteralPath $msi.FullName -Destination (Join-Path $out "Sleekmeeter-$ver.msi") -Force
}

Write-Host "`nDone. Files in $out :"
Get-ChildItem -LiteralPath $out -File | Where-Object Name -in @(
    "Sleekmeeter-$ver-setup.exe", "Sleekmeeter-$ver-portable.zip", "Sleekmeeter-$ver.msi"
) | ForEach-Object { '  ' + $_.Name }
