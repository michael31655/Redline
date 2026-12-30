param(
    [string] $WixPath = 'wix',
    [string] $BootstrapperExtension = 'WixToolset.Bal.wixext',
    [switch] $Astra,
    [switch] $PrivateAudio,
    [string] $UtilExtension = 'WixToolset.Util.wixext'
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'private-audio-assets.ps1')

$target = Join-Path $PSScriptRoot $(if ($Astra) { 'target/astra' } else { 'target' })
$markerFile = Join-Path $target 'release/.no-startup-sync'
if ($Astra -and !(Test-Path -LiteralPath $markerFile -PathType Leaf)) {
    throw 'Build the isolated Astra release with build-astra.ps1 first.'
}
$release = Join-Path $target 'release/Redline.exe'
if (-not (Test-Path -LiteralPath $release -PathType Leaf)) {
    throw 'Build Redline with build.cmd before packaging.'
}

$manifest = Join-Path $PSScriptRoot 'Cargo.toml'
$version = Select-String -LiteralPath $manifest -Pattern '^version = "(\d+\.\d+\.\d+)"$'
if ($version.Matches.Count -ne 1) {
    throw 'Cargo.toml must contain a three-part Redline release version.'
}
$version = $version.Matches[0].Groups[1].Value
$output = Join-Path $target $(if ($PrivateAudio) { 'private-audio/setup' } else { 'setup' })
$build = Join-Path $output 'build'
New-Item -ItemType Directory -Path $build -Force | Out-Null

$moduleFolder = Join-Path $build 'hardware'
New-Item -ItemType Directory -Path $moduleFolder -Force | Out-Null
$catalog = Join-Path $moduleFolder 'catalog-v1'
Set-Content -LiteralPath $catalog -Value '1' -Encoding ascii
$features = @()
$secureProperties = @()
$variables = @()
$properties = @()
$checkboxes = @()
$row = 0
$ramAssets = @()
$cache = Join-Path $PSScriptRoot 'target/portable-driver-cache'
$image = Join-Path $cache 'SmbusPIIX4.bin'
$source = Join-Path $cache 'PawnIO.Modules-0.2.12-source.zip'
$driverSetup = Join-Path $cache 'PawnIO_setup.exe'
if ((Test-Path -LiteralPath $image -PathType Leaf) -and (Test-Path -LiteralPath $source -PathType Leaf) -and
    (Test-Path -LiteralPath $driverSetup -PathType Leaf)) {
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $driverSetup).Hash -ne '1F519A22E47187F70A1379A48CA604981C4FCF694F4E65B734AAA74A9FBA3032') {
        throw 'Unexpected PawnIO installer. Packaging stopped.'
    }
    $signature = Get-AuthenticodeSignature -LiteralPath $driverSetup
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.GetNameInfo('SimpleName', $false) -cne 'namazso.eu') {
        throw 'Windows could not verify the official PawnIO installer signature.'
    }
    if ((Get-FileHash -LiteralPath $image).Hash -ne '91F9B4B1C39E3D399CE48477A89D8F6BD3E58A2241064A4DAEC3A1513DFF56E5' -or
        (Get-FileHash -LiteralPath $source).Hash -ne '7EF5858098C1FF117319037401662182C3CC16D17CAC900EDE5370ED62FB64C6') {
        throw 'Unexpected RAM module or source archive. Packaging stopped.'
    }
    $ramAssets = @('-d', "RamSetupScript=$PSScriptRoot/admin-startup.ps1", '-d', "RamImage=$image",
        '-d', "RamSource=$source", '-d', "RamNotice=$PSScriptRoot/PAWNIO-NOTICE.md")
} else {
    Write-Warning 'Missing RAM module, matching source or PawnIO setup. Building with local RAM presets only.'
}
$seenDevices = @{}
foreach ($entry in (Get-Content -Encoding UTF8 -LiteralPath (Join-Path $PSScriptRoot 'hardware/catalog.txt'))) {
    if ($entry -notmatch '^([a-z]+)\|([^|]+)$') { throw "Invalid hardware catalog entry $entry" }
    $id = $Matches[1]
    $name = [Security.SecurityElement]::Escape($Matches[2])
    $property = 'MODULE_' + $id.ToUpperInvariant()
    $marker = Join-Path $moduleFolder "$id.module"
    Set-Content -LiteralPath $marker -Value $id -Encoding ascii
    $file = [Security.SecurityElement]::Escape($marker)
    $extra = switch ($id) {
        'aura' { '<ComponentRef Id="AuraBackend" />' }
        'headset' {
            '<?include audio-registration.wxi ?><ComponentRef Id="HeadsetBackend" /><ComponentRef Id="AudioLibraryComponent" />'
            if ($PrivateAudio) { '<ComponentGroupRef Id="PrivatePlayback" />' }
        }
        'ram' {
            '<ComponentRef Id="RamBackend" />'
            if ($ramAssets.Count) {
                '<ComponentRef Id="RamStartup" /><ComponentRef Id="RamImage" /><ComponentRef Id="RamSource" /><ComponentRef Id="RamNotice" />'
            }
        }
        'mouse' { '<ComponentRef Id="NagaBackend" />' }
        'firefly' { '<ComponentRef Id="FireflyBackend" />' }
        'pump' { '<ComponentRef Id="AioBackend" /><ComponentRef Id="CommanderBackend" />' }
        'cooling' { '<ComponentRef Id="CommanderBackend" />' }
        'keyboard' { '<ComponentRef Id="KeyboardBackend" />' }
        default { throw "Missing installer mapping for device $id" }
    }
    if ($seenDevices.ContainsKey($id)) { throw "Duplicate hardware catalog entry: $id" }
    $seenDevices[$id] = $true
    $secureProperties += '<Property Id="' + $property + '" Secure="yes" />'
    $features += @"
<Feature Id="Device_$id" Title="$name">
  <Level Value="0" Condition='$property = "0"' />
  <Component Id="Marker_$id" Directory="HardwareFolder"><File Source="$file" /></Component>
  $extra
</Feature>
"@
    $variables += "<Variable Name=`"Module_$id`" Type=`"numeric`" Value=`"1`" Persisted=`"yes`" bal:Overridable=`"yes`" />"
    $properties += "<MsiProperty Name=`"$property`" Value=`"[Module_$id]`" />"
    $y = 105 + 23 * $row
    $checkboxes += "<Checkbox Name=`"Module_$id`" X=`"18`" Y=`"$y`" Width=`"447`" Height=`"21`" TabStop=`"yes`" FontId=`"0`">$name</Checkbox>"
    $row++
}
if ($row -ne 8) { throw 'Update the installer layout and feature mapping for the changed device count.' }
if ($PrivateAudio) {
    $variables += '<Variable Name="AllowUnsignedAudio" Type="numeric" Value="0" bal:Overridable="yes" />'
    $properties += '<MsiProperty Name="PRIVATE_AUDIO_CONSENT" Value="[AllowUnsignedAudio]" />'
    $checkboxes += '<Checkbox Name="AllowUnsignedAudio" X="18" Y="298" Width="447" Height="24" TabStop="yes" FontId="0">Allow unsigned Windows audio effects for private headset EQ</Checkbox>'
    $checkboxes += '<Label X="18" Y="326" Width="447" Height="36" FontId="0">Required for this playback engine. It may affect protected audio.</Label>'
}
$ramBundle = @()
if ($ramAssets.Count) {
    $ramAvailable = 'ProcessorVendor = "AuthenticAMD" AND (PawnIoService OR NOT (PawnIoRegistered64 OR PawnIoRegistered32))'
    $ramCondition = "Module_ram = 1 AND EnableRamStartup = 1 AND $ramAvailable"
    $ramBundle = @('-ext', $UtilExtension, '-d', "RamStartupExe=$release", '-d', "PawnIoSetup=$driverSetup")
    $ramUi = [Security.SecurityElement]::Escape($ramAvailable)
    $variables += '<Variable Name="EnableRamStartup" Type="numeric" Value="0" />'
    $ramY = if ($PrivateAudio) { 369 } else { 298 }
    $checkboxes += '<Checkbox Name="EnableRamStartup" EnableCondition="Module_ram = 1 AND ' + $ramUi + '" X="18" Y="' + $ramY + '" Width="447" Height="24" TabStop="yes" FontId="0">Enable RAM startup (run Redline as administrator at sign-in)</Checkbox>'
    $note = 'Installs the signed PawnIO driver if missing. Copies trusted settings once, including macros and mic control.'
    $labels = '<Label X="18" Y="' + ($ramY + 26) + '" Width="447" Height="48" FontId="0" VisibleCondition="'
    $checkboxes += $labels + $ramUi + '">' + $note + '</Label>'
    $checkboxes += $labels + 'NOT (' + $ramUi + ')">RAM startup requires a supported AMD system. If PawnIO is partially installed, repair it first.</Label>'
}
$includeNamespace = 'http://wixtoolset.org/schemas/v4/wxs'
$securePath = Join-Path $moduleFolder 'secure.wxi'
Set-Content -LiteralPath $securePath -Value "<Include xmlns=`"$includeNamespace`">$secureProperties</Include>" -Encoding UTF8
$featurePath = Join-Path $moduleFolder 'features.wxi'
$variablePath = Join-Path $moduleFolder 'variables.wxi'
$propertiesPath = Join-Path $moduleFolder 'properties.wxi'
Set-Content -LiteralPath $featurePath -Value "<Include xmlns=`"$includeNamespace`">$features</Include>" -Encoding UTF8
Set-Content -LiteralPath $variablePath -Value "<Include xmlns=`"$includeNamespace`" xmlns:bal=`"$includeNamespace/bal`">$variables</Include>" -Encoding UTF8
Set-Content -LiteralPath $propertiesPath -Value "<Include xmlns=`"$includeNamespace`">$properties</Include>" -Encoding UTF8
$themePath = Join-Path $moduleFolder 'theme.xml'
$theme = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $PSScriptRoot 'installer/device-theme.xml')
if ($PrivateAudio) {
    $theme = $theme.Replace('Height="375"', 'Height="425"').Replace('Caption="Redline Setup"', 'Caption="Redline Private Audio Setup"')
}
$deviceMarker = '<?RedlineDevices?>'
if ($ramAssets.Count) {
    $height = $ramY + 146
    $theme = $theme -replace 'Height="(?:375|425)"', "Height=`"$height`""
    $theme = $theme.Replace('<Button Name="LaunchButton"', '<Label X="18" Y="111" Width="447" Height="48" FontId="0" VisibleCondition="Module_ram = 1 AND EnableRamStartup = 1">RAM startup enabled. Sign out and back in to use Redline with your protected settings.</Label><Button Name="LaunchButton" VisibleCondition="NOT (Module_ram = 1 AND EnableRamStartup = 1)"')
    $theme = $theme.Replace('<Hypertext Name="FailureLogFileLink"', '<Label X="18" Y="256" Width="447" Height="70" FontId="0" VisibleCondition="Module_ram = 1 AND EnableRamStartup = 1">Check PawnIO, your administrator account and any existing Redline startup entry. You can also install without RAM startup and enable it later in Settings.</Label><Hypertext Name="FailureLogFileLink"')
    $theme = $theme.Replace('Module_ram = 1 AND EnableRamStartup = 1', [Security.SecurityElement]::Escape($ramCondition))
}
if ([regex]::Matches($theme, [regex]::Escape($deviceMarker)).Count -ne 1) {
    throw 'Setup theme requires exactly one device list marker.'
}
Set-Content -LiteralPath $themePath -Value $theme.Replace($deviceMarker, ($checkboxes -join "`r`n")) -Encoding UTF8
$backendArgs = @()
foreach ($backend in @('Aio', 'Aura', 'Commander', 'Firefly', 'Keyboard', 'Headset', 'Naga', 'Ram')) {
    $library = Join-Path $target "release/Hardware/Redline$backend.dll"
    if (-not (Test-Path -LiteralPath $library -PathType Leaf)) {
        throw "Build the $backend module with build.cmd before packaging."
    }
    $backendArgs += @('-d', "${backend}Backend=$library")
}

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
$setupName = if ($PrivateAudio) { 'Redline-Private-Audio-Setup.exe' } else { 'Redline-Setup.exe' }
$setup = Join-Path $output $setupName
$stagedSetup = Join-Path $build $setupName
$privateArgs = @()
if ($PrivateAudio) {
    $runtime = Get-PrivateAudioAssets
    $privateArgs = @('-d', "PrivateAudioRuntime=$runtime")
}
$audio = Join-Path $build ('RedlineAudio-' + [guid]::NewGuid() + '.dll')
try {
    $export = Start-Process -FilePath $release -ArgumentList @('--export-audio-component', ('"{0}"' -f $audio)) -PassThru -Wait -WindowStyle Hidden
    if ($export.ExitCode -ne 0) {
        throw "Redline could not export its audio component (exit code $($export.ExitCode))."
    }
    if (-not (Test-Path -LiteralPath $audio -PathType Leaf) -or (Get-Item -LiteralPath $audio).Length -eq 0) {
        throw 'Redline did not produce an audio component.'
    }
    $helperHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $release).Hash
    Invoke-Wix build -arch x64 -intermediatefolder (Join-Path $build 'msi') `
        @privateArgs `
        @ramAssets @backendArgs `
        -i (Join-Path $PSScriptRoot 'installer') `
        -d "DeviceSecureProperties=$securePath" -d "DeviceFeatures=$featurePath" -d "DeviceCatalog=$catalog" `
        -d ("RedlineIcon=" + (Join-Path $PSScriptRoot 'assets/app.ico')) `
        -d "RedlineVersion=$version" -d "RedlineExe=$release" -d "HelperHash=$helperHash" -d "RedlineAudio=$audio" `
        -out $msi (Join-Path $PSScriptRoot 'installer/redline.wxs')
} finally {
    if (Test-Path -LiteralPath $audio -PathType Leaf) {
        Remove-Item -LiteralPath $audio
    }
}
Invoke-Wix build -arch x64 -intermediatefolder (Join-Path $build 'bundle') `
    -ext $BootstrapperExtension @ramBundle `
    -d "DeviceTheme=$themePath" -d "DeviceVariables=$variablePath" -d "DeviceProperties=$propertiesPath" `
    -d "RedlineVersion=$version" `
    -d "RedlineMsi=$msi" -d ("RedlineIcon=" + (Join-Path $PSScriptRoot 'assets/app.ico')) `
    -out $stagedSetup (Join-Path $PSScriptRoot 'installer/bundle.wxs')
Move-Item -LiteralPath $stagedSetup -Destination $setup -Force
Get-Item -LiteralPath $setup
