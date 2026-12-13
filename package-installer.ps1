param(
    [string] $WixPath = 'wix',
    [string] $BootstrapperExtension = 'WixToolset.Bal.wixext',
    [string] $UtilExtension = 'WixToolset.Util.wixext'
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'pawnio-assets.ps1')

$release = Join-Path $PSScriptRoot 'target/release/Redline.exe'
if (-not (Test-Path -LiteralPath $release -PathType Leaf)) {
    throw 'Build Redline with build.cmd before packaging.'
}

$manifest = Join-Path $PSScriptRoot 'Cargo.toml'
$version = Select-String -LiteralPath $manifest -Pattern '^version = "(\d+\.\d+\.\d+)"$'
if ($version.Matches.Count -ne 1) {
    throw 'Cargo.toml must contain a three-part Redline release version.'
}
$version = $version.Matches[0].Groups[1].Value
$output = Join-Path $PSScriptRoot 'target/setup'
$build = Join-Path $output 'build'
New-Item -ItemType Directory -Path $build -Force | Out-Null
$pawnIo = Get-PawnIoAssets

function Invoke-Wix {
    if ([System.IO.Path]::GetExtension($WixPath) -eq '.dll') {
        & dotnet $WixPath @args
    } else {
        & $WixPath @args
    }
    if ($LASTEXITCODE -ne 0) {
        throw "WiX failed with exit code $LASTEXITCODE."
    }
}

$msi = Join-Path $build 'Redline.msi'
$setup = Join-Path $output 'Redline-Setup.exe'
$stagedSetup = Join-Path $build 'Redline-Setup.exe'
$audio = Join-Path $build ('RedlineAudio-' + [guid]::NewGuid() + '.dll')
try {
    & $release --export-audio-component $audio
    if ($LASTEXITCODE -ne 0) {
        throw "Redline could not export its audio component (exit code $LASTEXITCODE)."
    }
    Invoke-Wix build -arch x64 -intermediatefolder (Join-Path $build 'msi') `
        -d "RedlineVersion=$version" -d "RedlineExe=$release" -d "RedlineAudio=$audio" `
        -d "SmbusModule=$($pawnIo.Module)" -d "SmbusSource=$($pawnIo.Source)" `
        -d ("PawnIoNotice=" + (Join-Path $PSScriptRoot 'PAWNIO-NOTICE.md')) `
        -out $msi (Join-Path $PSScriptRoot 'installer/redline.wxs')
} finally {
    if (Test-Path -LiteralPath $audio -PathType Leaf) {
        Remove-Item -LiteralPath $audio
    }
}
Invoke-Wix build -arch x64 -intermediatefolder (Join-Path $build 'bundle') `
    -ext $BootstrapperExtension -ext $UtilExtension `
    -d "RedlineVersion=$version" -d "PawnIoSetup=$($pawnIo.Installer)" `
    -d "RedlineMsi=$msi" -d ("RedlineIcon=" + (Join-Path $PSScriptRoot 'assets/app.ico')) `
    -out $stagedSetup (Join-Path $PSScriptRoot 'installer/bundle.wxs')
Move-Item -LiteralPath $stagedSetup -Destination $setup -Force
Get-Item -LiteralPath $setup
