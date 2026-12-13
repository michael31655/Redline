$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'pawnio-assets.ps1')

$release = Join-Path $PSScriptRoot 'target/release/Redline.exe'
$firefly = Join-Path $PSScriptRoot 'target/release/Hardware/RedlineFirefly.dll'
$keyboard = Join-Path $PSScriptRoot 'target/release/Hardware/RedlineKeyboard.dll'
if (-not (Test-Path -LiteralPath $release -PathType Leaf) -or
    -not (Test-Path -LiteralPath $firefly -PathType Leaf) -or
    -not (Test-Path -LiteralPath $keyboard -PathType Leaf)) {
    throw 'Build Redline with build.cmd before packaging.'
}
$output = Join-Path $PSScriptRoot 'target/portable-test'
New-Item -ItemType Directory -Path $output -Force | Out-Null
$pawnIo = Get-PawnIoAssets

$zip = Join-Path $output 'Redline-portable-test.zip'
$temporaryZip = Join-Path $output ('Redline-' + [guid]::NewGuid() + '.zip')
try {
    $package = [System.IO.Compression.ZipFile]::Open($temporaryZip, 'Create')
    try {
        function Add-BundleFile($File, $Entry) {
            [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($package, $File, $Entry) | Out-Null
        }
        Add-BundleFile $release 'Redline.exe'
        Add-BundleFile $firefly 'Hardware/RedlineFirefly.dll'
        Add-BundleFile $keyboard 'Hardware/RedlineKeyboard.dll'
        Add-BundleFile (Join-Path $PSScriptRoot 'PORTABLE-TEST.md') 'Read Me.md'
        Add-BundleFile $pawnIo.Installer 'Ram Driver/PawnIO_setup.exe'
        Add-BundleFile $pawnIo.Module 'Ram Driver/SmbusPIIX4.bin'
        Add-BundleFile $pawnIo.Source 'Ram Driver/PawnIO.Modules-0.2.12-source.zip'
        Add-BundleFile (Join-Path $PSScriptRoot 'PAWNIO-NOTICE.md') 'Ram Driver/PawnIO Notice.md'
    } finally {
        $package.Dispose()
    }
    Move-Item -LiteralPath $temporaryZip -Destination $zip -Force
    Get-Item -LiteralPath $zip
} finally {
    if (Test-Path -LiteralPath $temporaryZip -PathType Leaf) {
        Remove-Item -LiteralPath $temporaryZip
    }
}
