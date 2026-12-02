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
}
$out = Join-Path $root 'dist\release'
New-Item -ItemType Directory $out -Force | Out-Null
Get-ChildItem $out -Force | ForEach-Object {
    try { Remove-Item $_.FullName -Recurse -Force -ErrorAction Stop }
    catch { throw "Couldn't clear $($_.FullName). Close anything using it (a running Setup.exe, Explorer preview, antivirus scan) and run again." }
}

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

Copy-Item $msi.FullName (Join-Path $out "Sleekmeeter-$ver.msi")
}

$nsis = Get-ChildItem 'src-tauri\target\release\bundle\nsis' -Filter "*_$($ver)_*-setup.exe" | Select-Object -First 1
if (-not $nsis) { throw "No per-user setup for version $ver was produced" }
Copy-Item $nsis.FullName (Join-Path $out "Sleekmeeter-$ver-setup.exe")

Write-Host 'Making the portable zip...'
$tmp = Join-Path $out 'portable'
New-Item -ItemType Directory $tmp | Out-Null
Copy-Item $exe (Join-Path $tmp 'Sleekmeeter.exe')
Copy-Item README.md $tmp
Compress-Archive "$tmp\*" (Join-Path $out "Sleekmeeter-$ver-portable.zip")
Remove-Item $tmp -Recurse -Force

Write-Host "`nDone. Files in $out :"
Get-ChildItem $out | ForEach-Object { '  ' + $_.Name }
