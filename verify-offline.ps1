$ErrorActionPreference = 'Stop'
$gnu = Join-Path $env:USERPROFILE '.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained'
$gcc = Join-Path $gnu 'x86_64-w64-mingw32-gcc.exe'
if (!(Test-Path -LiteralPath $gcc -PathType Leaf)) { throw 'Missing the stable GNU linker.' }
if ($env:REDLINE_TEST_MODULE_FIXTURE) { throw 'Nested module fixture cannot validate a release.' }
$catalog = @(& (Join-Path $PSScriptRoot 'hardware/read-catalog.ps1'))
function Get-ValidationDirectory($Parent, $Name) {
    $path = Join-Path $Parent $Name
    if (!(Test-Path -LiteralPath $path)) { [void](New-Item -ItemType Directory -Path $path) }
    $item = Get-Item -LiteralPath $path -Force
    if (!$item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Invalid validation directory $path"
    }
    $path
}
function Invoke-ValidationCargo {
    & cargo +stable-x86_64-pc-windows-gnu @args
    if ($LASTEXITCODE) { throw "Offline validation failed: $args" }
}
$root = $PSScriptRoot
foreach ($part in 'target','validation','astra','split') { $root = Get-ValidationDirectory $root $part }
$modules = Get-ValidationDirectory $root 'modules'
$fixtures = Get-ValidationDirectory $root 'fixtures'
$local = Get-ValidationDirectory $fixtures 'Redline'
$marker = Join-Path $local '.local-storage'
if (!(Test-Path -LiteralPath $marker)) { [void](New-Item -ItemType File -Path $marker) }
if (!(Test-Path -LiteralPath $marker -PathType Leaf)) { throw 'Missing test profile isolation marker.' }
$vars = @{
    PATH = "C:\msys64\mingw64\bin;$gnu;$env:PATH"
    CARGO_TARGET_DIR = $root
    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = $gcc
    CARGO_BUILD_JOBS = '2'
    LOCALAPPDATA = $fixtures
    REDLINE_TEST_SPLIT = '1'
    REDLINE_TEST_MODULE_ROOT = $modules
}
$prior = @{}
Push-Location $PSScriptRoot
try {
    foreach ($key in $vars.Keys) {
        $prior[$key] = [Environment]::GetEnvironmentVariable($key)
        [Environment]::SetEnvironmentVariable($key, $vars[$key])
    }
    Invoke-ValidationCargo build --offline --locked --workspace --release
    foreach ($module in $catalog.Backend) {
        $file = Join-Path $root "release\redline_$module.dll"
        $dest = Join-Path $modules "Redline$module.dll"
        if ((Test-Path -LiteralPath $dest) -and ((Get-Item -LiteralPath $dest -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "Refusing redirected module $dest"
        }
        Copy-Item -LiteralPath $file -Destination $dest
        if ((Get-FileHash -LiteralPath $file).Hash -ne (Get-FileHash -LiteralPath $dest).Hash) { throw "Module mismatch: $module" }
    }
    Invoke-ValidationCargo test --offline --locked --workspace '--' --test-threads=1
    foreach ($test in 'hardware::isolation::astra_selection','window::editor_resource_plateau') {
        $output = @(Invoke-ValidationCargo test --offline --locked -p redline --bin redline '--' --ignored --exact $test --test-threads=1)
        $output
        if ($output -cnotcontains "test $test ... ok") { throw "Required isolated test did not pass: $test" }
    }
    Write-Output 'Offline source gate passed. No publication or installation performed.'
} finally {
    foreach ($key in $prior.Keys) { [Environment]::SetEnvironmentVariable($key, $prior[$key]) }
    Pop-Location
}
