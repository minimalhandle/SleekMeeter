$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
. (Join-Path (Split-Path $PSScriptRoot -Parent) 'scripts\file-hash.ps1')

# Zip entries use forward slashes and keep the source folder as the top level.
# The package is reproducible: entries in a fixed (ordinal) order, each with the same fixed
# date, so the same files always make the same bytes. If nothing changed, the existing package
# is left alone, so building a release doesn't leave it showing as changed in git.
function New-Package($source, $destination) {
    # Use a unique intermediate filename so a failed build keeps the previous installer.
    $temporary = Join-Path $PSScriptRoot ('package-' + [guid]::NewGuid().ToString('N') + '.zip')
    $parent = Split-Path -Parent $source
    $stamp = [DateTimeOffset]::new(2026, 1, 1, 0, 0, 0, [TimeSpan]::Zero)
    $sorted = [Collections.Generic.List[object]]::new()
    foreach ($file in Get-ChildItem -LiteralPath $source -Recurse -File) {
        $sorted.Add([pscustomobject]@{ Path = $file.FullName; Entry = $file.FullName.Substring($parent.Length + 1).Replace('\', '/') })
    }
    $sorted.Sort([Comparison[object]] { param($a, $b) [string]::CompareOrdinal($a.Entry, $b.Entry) })
    $zip = [IO.Compression.ZipFile]::Open($temporary, 'Create')
    try {
        foreach ($file in $sorted) {
            $entry = $zip.CreateEntry($file.Entry, [IO.Compression.CompressionLevel]::Optimal)
            $entry.LastWriteTime = $stamp
            $out = $entry.Open()
            $in = [IO.File]::OpenRead($file.Path)
            try { $in.CopyTo($out) } finally { $in.Dispose(); $out.Dispose() }
        }
    } finally {
        $zip.Dispose()
    }
    if ((Test-Path -LiteralPath $destination) -and
        (Get-SleekmeeterSha256 $temporary) -eq (Get-SleekmeeterSha256 $destination)) {
        Remove-Item -LiteralPath $temporary -Force
        return
    }
    Move-Item -LiteralPath $temporary -Destination $destination -Force
}

$pluginDirectory = Join-Path $PSScriptRoot 'com.minimalhandle.sleekmeeter.sdPlugin'
$manifest = Get-Content -Raw -LiteralPath (Join-Path $pluginDirectory 'manifest.json') | ConvertFrom-Json
if ($manifest.UUID -ne 'com.minimalhandle.sleekmeeter' -or $manifest.Actions.Count -ne 32) {
    throw 'Unexpected plugin identity or action count; refusing to package.'
}
foreach ($requiredFile in @('bin\plugin.js', 'bin\ws.js', 'bin\studio.js', 'bin\media-session.js', 'bin\media-session.ps1', 'bin\symbols.json', 'ui\pi.html', 'layouts\channel.json')) {
    if (-not (Test-Path -LiteralPath (Join-Path $pluginDirectory $requiredFile))) { throw "Missing $requiredFile" }
}
& (Join-Path $PSScriptRoot 'profile.ps1')
New-Package $pluginDirectory (Join-Path $PSScriptRoot 'Sleekmeeter-Studio.streamDeckPlugin')
Write-Output "Packaged Sleekmeeter-Studio.streamDeckPlugin (version $($manifest.Version))"

$iconDirectory = Join-Path $PSScriptRoot 'icons\com.minimalhandle.studio.apps.sdIconPack'
$iconManifest = Get-Content -Raw -LiteralPath (Join-Path $iconDirectory 'manifest.json') | ConvertFrom-Json
$iconCount = (Get-ChildItem -LiteralPath (Join-Path $iconDirectory 'icons') -File).Count
if ($iconCount -ne 425) { throw "Expected 425 icons, found $iconCount; refusing to package." }
New-Package $iconDirectory (Join-Path $PSScriptRoot 'Sleekmeeter-Studio-Icons.streamDeckIconPack')
Write-Output "Packaged Sleekmeeter-Studio-Icons.streamDeckIconPack (version $($iconManifest.Version), $iconCount icons)"
