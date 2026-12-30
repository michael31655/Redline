param([switch] $Astra)
$ErrorActionPreference = 'Stop'
$hardwareList = @(& (Join-Path $PSScriptRoot 'hardware/read-catalog.ps1'))
Add-Type -AssemblyName System.IO.Compression.FileSystem

$target = Join-Path $PSScriptRoot $(if ($Astra) { 'target/astra' } else { 'target' })
$markerFile = Join-Path $target 'release/.no-startup-sync'
if ($Astra -and !(Test-Path -LiteralPath $markerFile -PathType Leaf)) {
    throw 'Build the isolated Astra release with build-astra.ps1 first.'
}
$release = Join-Path $target 'release/Redline.exe'
if (-not (Test-Path -LiteralPath $release -PathType Leaf)) {
    throw 'Build Redline with build.cmd before packaging.'
}
$backends = foreach ($backend in $hardwareList.Backend) {
    $library = Join-Path $target "release/Hardware/Redline$backend.dll"
    if (-not (Test-Path -LiteralPath $library -PathType Leaf)) {
        throw "Build the $backend module with build.cmd before packaging."
    }
    Get-Item -LiteralPath $library
}
$output = Join-Path $target 'portable-test'
New-Item -ItemType Directory -Path $output -Force | Out-Null

$zip = Join-Path $output 'Redline-portable-test.zip'
$temporaryZip = Join-Path $output ('Redline-' + [guid]::NewGuid() + '.zip')
try {
    $package = [System.IO.Compression.ZipFile]::Open($temporaryZip, 'Create')
    try {
        function Add-BundleFile($File, $Entry) {
            [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($package, $File, $Entry) | Out-Null
        }
        Add-BundleFile $release 'Redline.exe'
        if ($Astra) { Add-BundleFile $markerFile '.no-startup-sync' }
        foreach ($backend in $backends) {
            Add-BundleFile $backend.FullName "Hardware/$($backend.Name)"
        }
        Add-BundleFile (Join-Path $PSScriptRoot 'PORTABLE-TEST.md') 'Read Me.md'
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
