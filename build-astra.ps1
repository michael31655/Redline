# Isolated Astra builds. Never publish to the normal target\release folder.
# Publish to the beta area by default. Promotion needs the owner's approval.
param([switch]$PublishDaily)
$ErrorActionPreference = 'Stop'
$target = Join-Path $PSScriptRoot 'target'
$astra = Join-Path $target 'astra'
$release = Join-Path $astra $(if ($PublishDaily) { 'release' } else { 'beta' })
$cache = Join-Path $astra 'build-cache'
$beta = Join-Path $astra 'beta'
foreach ($dir in $target, $astra, $release, $cache, $beta) {
    if ((Test-Path -LiteralPath $dir) -and
        ((Get-Item -LiteralPath $dir -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Refusing to publish through a linked folder: $dir"
    }
}
if ((Test-Path -LiteralPath $release) -and
    !(Test-Path -LiteralPath "$release\.no-startup-sync" -PathType Leaf)) {
    throw 'Astra release folder already exists without the test-build marker.'
}

if ($PublishDaily) {
    if (Get-Process -Name Redline -ErrorAction SilentlyContinue) {
        throw 'Close Redline before promoting an approved beta.'
    }
    if (!(Test-Path -LiteralPath "$beta\.no-startup-sync" -PathType Leaf)) {
        throw 'No staged Astra beta found.'
    }
} else {
    $gnu = Join-Path $env:USERPROFILE '.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained'
    $gcc = Join-Path $gnu 'x86_64-w64-mingw32-gcc.exe'
    if (!(Test-Path -LiteralPath $gcc -PathType Leaf)) { throw 'Install the stable Windows GNU Rust toolchain first.' }
    $oldPath = $env:PATH
    $oldLinker = $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER
    try {
        $env:PATH = "C:\msys64\mingw64\bin;$gnu;$oldPath"
        $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = $gcc
        & cargo +stable-x86_64-pc-windows-gnu build --workspace --locked --offline --release --manifest-path "$PSScriptRoot\Cargo.toml" --target-dir $cache
        if ($LASTEXITCODE) { throw 'Astra build failed. Previous release left intact.' }
    } finally {
        $env:PATH = $oldPath
        $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = $oldLinker
    }
}

# Stage a complete set before switching directories. Keep any previous
# candidate outside the launch folder so a failed copy cannot mix versions.
$id = [guid]::NewGuid().ToString()
$stage = Join-Path $astra "stage-$id"
$previous = Join-Path $cache "prior-$id"
[void](New-Item -ItemType Directory -Path "$stage\Hardware")
[void](New-Item -ItemType File -Path "$stage\.no-startup-sync")
function Copy-VerifiedAstraBinary($Name, $Destination) {
    # Promote the exact reviewed files, even if the source tree changed.
    $source = if ($PublishDaily) { Join-Path $beta $Destination } else { Join-Path $cache "release\$Name" }
    $dest = Join-Path $stage $Destination
    Copy-Item -LiteralPath $source -Destination $dest
    if ((Get-FileHash -LiteralPath $source).Hash -ne (Get-FileHash -LiteralPath $dest).Hash) {
        throw "Astra staging failed for $Name"
    }
}
Copy-VerifiedAstraBinary 'redline.exe' 'Redline.exe'
foreach ($module in 'Aio', 'Aura', 'Commander', 'Firefly', 'Keyboard', 'Headset', 'Naga') {
    Copy-VerifiedAstraBinary "redline_$module.dll" "Hardware\Redline$module.dll"
}
if (Test-Path -LiteralPath $release) {
    [IO.Directory]::Move($release, $previous)
}
try {
    [IO.Directory]::Move($stage, $release)
} catch {
    if (Test-Path -LiteralPath $previous) {
        [IO.Directory]::Move($previous, $release)
    }
    throw
}
Get-Item -LiteralPath "$release\Redline.exe"
