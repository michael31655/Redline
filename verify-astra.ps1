# Read-only acceptance checks for the regular Astra installer and portable ZIP.
# No app launch, MSI execution, hardware calls or profile access.
param(
    [string] $PackageRoot = (Join-Path $PSScriptRoot 'target/astra'),
    [ValidatePattern('^[0-9a-fA-F]{64}$')] [string] $ExpectedSetupHash
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$base = (Resolve-Path -LiteralPath $PackageRoot).ProviderPath
$setupPath = Join-Path $base 'setup/Redline-Setup.exe'
if ($ExpectedSetupHash -and (Get-FileHash -LiteralPath $setupPath).Hash -ne $ExpectedSetupHash) {
    throw 'Setup differs from the approved candidate.'
}
$build = Join-Path $base 'setup/build'
$msi = Join-Path $build 'Redline.msi'
$installer = New-Object -ComObject WindowsInstaller.Installer
$database = $installer.OpenDatabase($msi, 0)
function Read-InstallerPairs($Query) {
    $view = $database.OpenView($Query)
    try {
        [void]$view.Execute()
        while ($row = $view.Fetch()) {
            $row.StringData(1) + '=' + $row.StringData(2)
        }
    } finally { [void]$view.Close() }
}
function Assert-Contents($Label, $Expected, $Found) {
    $difference = Compare-Object -CaseSensitive -ReferenceObject @($Expected) -DifferenceObject @($Found)
    if ($difference) { throw "$Label mismatch: $($difference | Out-String)" }
}
$modules = 'Aio','Aura','Commander','Firefly','Keyboard','Headset','Naga'
$devices = Get-Content -Encoding UTF8 -LiteralPath (Join-Path $PSScriptRoot 'hardware/catalog.txt') |
    ForEach-Object { $_.Split('|')[0] }
$payload = @('RedlineApp=Redline.exe', 'AudioLibraryComponent=RedlineAudio.dll', 'DeviceCatalog=catalog-v1') +
    @($modules | ForEach-Object { "${_}Backend=Redline$_.dll" }) +
    @($devices | ForEach-Object { "Marker_$_=$_.module" })
$files = Read-InstallerPairs 'SELECT Component_,FileName FROM File'
Assert-Contents 'MSI files' $payload ($files | ForEach-Object { $_ -replace '=[^|]*[|]','=' })
$features = @(
    'Redline=DeviceCatalog','Redline=RedlineApp','Device_aura=AuraBackend',
    'Device_pump=AioBackend','Device_pump=CommanderBackend','Device_cooling=CommanderBackend',
    'Device_mouse=NagaBackend',
    'Device_headset=HeadsetBackend',
    'Device_firefly=FireflyBackend','Device_keyboard=KeyboardBackend',
    'Device_headset=AudioLibraryComponent','Device_headset=AudioRegistrationCapture',
    'Device_headset=AudioRegistrationPlayback'
) + @($devices | ForEach-Object { "Device_$_=Marker_$_" })
Assert-Contents 'Feature mapping' $features (Read-InstallerPairs 'SELECT Feature_,Component_ FROM FeatureComponents')
$properties = Read-InstallerPairs 'SELECT Property,Value FROM Property'
if ($properties -cnotcontains 'ARPPRODUCTICON=Redline.ico') { throw 'Missing Installed Apps icon' }
Assert-Contents 'Start menu icon' @('StartMenuShortcut=Redline.ico') (Read-InstallerPairs 'SELECT Shortcut,Icon_ FROM Shortcut')
$secure = ($properties -clike 'SecureCustomProperties=*') -split '[=;]'
$conditions = Read-InstallerPairs 'SELECT Feature_,Condition FROM Condition'
Assert-Contents 'Omit levels' ($devices | ForEach-Object { "Device_$_=0" }) (Read-InstallerPairs 'SELECT Feature_,Level FROM Condition')
Assert-Contents 'Audio helper modes' @('PrepareAudio=3090','AttachAudio=3666','DetachAudio=3090') (Read-InstallerPairs 'SELECT Action,Type FROM CustomAction')
Assert-Contents 'Audio helper executable' @('PrepareAudio=RedlineExe','AttachAudio=RedlineExe','DetachAudio=RedlineExe') (Read-InstallerPairs 'SELECT Action,Source FROM CustomAction')
$commands = Read-InstallerPairs 'SELECT Action,Target FROM CustomAction'
Assert-Contents 'Installer helpers' @('PrepareAudio=--prepare-installed-audio','AttachAudio=--attach-installed-audio','DetachAudio=--detach-installed-audio') $commands
$actions = Read-InstallerPairs 'SELECT Action,Condition FROM InstallExecuteSequence'
if ($actions -cnotcontains 'PrepareAudio=&Device_headset = 3' -or
    $actions -cnotcontains 'AttachAudio=&Device_headset = 3' -or
    $actions -cnotcontains 'DetachAudio=(!Device_headset = 3) AND (&Device_headset = 2)') {
    throw 'Audio actions must follow the selected headset feature.'
}
$order = @{}
Read-InstallerPairs 'SELECT Action,Sequence FROM InstallExecuteSequence' | ForEach-Object {
    $name, $position = $_ -split '=',2
    $order[$name] = [int]$position
}
$last = 0
foreach ($step in 'InstallInitialize','RemoveExistingProducts','DetachAudio','RemoveRegistryValues','InstallFiles','WriteRegistryValues','PrepareAudio','AttachAudio','InstallFinalize') {
    if ($order[$step] -le $last) { throw "Missing or out-of-order installer step: $step" }
    $last = $order[$step]
}
if ($order.MigrateFeatureStates) { throw 'An upgrade could override the selected features.' }
# Inspect MSI rows, never the live registry. The regular package must not
# add startup entries, change protected audio policy or register private EQ.
$exe = (Get-FileHash -LiteralPath "$base/release/Redline.exe").Hash
$audioKey = 'SOFTWARE\Redline\Audio'
$expectedRegistry = @(
    "AudioLibraryComponent|2|$audioKey|HelperHash|$exe",
    "AudioLibraryComponent|2|$audioKey|WriterSid|[UserSID]"
)
$effects = @{
    Playback = @('{D4C85F81-DA92-4E13-93AD-3C06F86A91B5}', 'Redline Headset EQ')
    Capture = @('{E4A6C11D-B153-4768-B76C-103661643FC5}', 'Redline Mic Boost')
}
foreach ($effect in $effects.Keys) {
    $class, $title = $effects[$effect]
    $prefix = "AudioRegistration$effect|2|SOFTWARE\Classes"
    $server = "$prefix\CLSID\$class\InprocServer32"
    $engine = "$prefix\AudioEngine\AudioProcessingObjects\$class"
    $expectedRegistry += "$server||[#AudioLibrary]", "$server|ThreadingModel|Both"
    $expectedRegistry += @(
        "FriendlyName|$title", 'Copyright|Redline',
        'APOInterface0|{FD7F2B29-24D0-4B5C-B177-592C39F9CA10}',
        'MajorVersion|#1', 'MinorVersion|#0', 'Flags|#15',
        'MinInputConnections|#1', 'MaxInputConnections|#1',
        'MinOutputConnections|#1', 'MaxOutputConnections|#1',
        'MaxInstances|#-1', 'NumAPOInterfaces|#1'
    ) | ForEach-Object { "$engine|$_" }
}
$view = $database.OpenView('SELECT Component_,Root,`Key`,Name,Value FROM Registry')
$registry = try {
    [void]$view.Execute()
    while ($row = $view.Fetch()) {
        ($row.StringData(1), $row.StringData(2), $row.StringData(3), $row.StringData(4), $row.StringData(5)) -join '|'
    }
} finally { [void]$view.Close() }
Assert-Contents 'Regular audio registration' $expectedRegistry $registry
$cleanup = Read-InstallerPairs 'SELECT FileName,InstallMode FROM RemoveFile'
Assert-Contents 'Uninstall-only cleanup' @(
    'playback-eq.bin=2','playback-parametric-v1.bin=2','capture-boost.bin=2'
) ($cleanup | ForEach-Object { $_ -replace '^[^|]*[|]','' })

$pdb = [IO.Compression.ZipFile]::OpenRead("$build/Redline-Setup.wixpdb")
try {
    $reader = [IO.StreamReader]::new($pdb.GetEntry('wix-burndata.xml').Open())
    try { [xml]$manifest = $reader.ReadToEnd() } finally { $reader.Dispose() }
    $reader = [IO.StreamReader]::new($pdb.GetEntry('wix-badata.xml').Open())
    try { [xml]$bootstrapper = $reader.ReadToEnd() } finally { $reader.Dispose() }
} finally { $pdb.Dispose() }
$packages = $manifest.SelectNodes("//*[local-name()='Chain']/*[substring(local-name(),string-length(local-name())-6)='Package']")
$embedded = $manifest.SelectSingleNode("//*[local-name()='Payload' and @FilePath='Redline.msi']")
if ($packages.Count -ne 1 -or $packages[0].LocalName -ne 'MsiPackage' -or
    $packages[0].Id -ne 'RedlineApp' -or $embedded.Packaging -ne 'embedded' -or
    $embedded.Hash -ne (Get-FileHash -LiteralPath $msi -Algorithm SHA512).Hash) {
    throw 'The WiX bundle manifest must contain only the matching Redline MSI.'
}
$refs = $packages[0].SelectNodes("*[local-name()='PayloadRef']")
if ($refs.Count -ne 1 -or $refs[0].Id -ne $embedded.Id -or
    $properties -notcontains ("ProductCode=" + $packages[0].ProductCode)) {
    throw 'The MSI package identity or payload reference does not match.'
}
# Current, unsigned WiX output ends with the attached container. A signed
# release must account for its certificate table and verify the signature.
$container = $manifest.SelectSingleNode("//*[local-name()='Container' and @Id='WixAttachedContainer']")
$size = [int]$container.FileSize
$setup = [IO.File]::ReadAllBytes("$base/setup/Redline-Setup.exe")
if ($size -le 0 -or $size -ge $setup.Length -or $embedded.Container -ne $container.Id) {
    throw 'Invalid attached installer container.'
}
$sha = [Security.Cryptography.SHA512]::Create()
try {
    $actual = [BitConverter]::ToString($sha.ComputeHash($setup, $setup.Length - $size, $size)).Replace('-', '')
} finally { $sha.Dispose() }
if ($actual -ne $container.Hash) { throw 'Published Setup payload differs from the WiX build manifest.' }
# Verify the whole path from command-line opt-out to the MSI feature.
$overrides = $bootstrapper.SelectNodes("//*[local-name()='WixStdbaOverridableVariable']")
Assert-Contents 'Hardware overrides' ($devices | ForEach-Object { "Module_$_" }) ($overrides | ForEach-Object { $_.GetAttribute('Name') })
Assert-Contents 'Default feature levels' (@('Redline=1') + @($devices | ForEach-Object { "Device_$_=1" })) (Read-InstallerPairs 'SELECT Feature,Level FROM Feature')
foreach ($device in $devices) {
    $variable = $manifest.SelectSingleNode("//*[local-name()='Variable' and @Id='Module_$device']")
    if ($variable.Type -cne 'numeric' -or $variable.Value -cne '1') {
        throw "Unexpected Setup selection default for $device"
    }
    $key = 'MODULE_' + $device.ToUpperInvariant()
    $entry = $packages[0].SelectSingleNode("*[local-name()='MsiProperty' and @Id='$key']")
    $condition = "Device_$device=" + $key + ' = "0"'
    if ($entry.Value -cne "[Module_$device]" -or $secure -cnotcontains $key -or $conditions -cnotcontains $condition) {
        throw "Broken module choice: $device"
    }
}
$paths = @('Redline.exe','.no-startup-sync','Read Me.md') +
    @($modules | ForEach-Object { "Hardware/Redline$_.dll" })
$archive = [IO.Compression.ZipFile]::OpenRead("$base/portable-test/Redline-portable-test.zip")
try {
    Assert-Contents 'Portable files' $paths $archive.Entries.FullName
    foreach ($path in $paths) {
        $source = if ($path -eq 'Read Me.md') { "$PSScriptRoot/PORTABLE-TEST.md" } else { "$base/release/$path" }
        $stream = $archive.GetEntry($path).Open()
        try { $hash = (Get-FileHash -InputStream $stream).Hash } finally { $stream.Dispose() }
        if ($hash -ne (Get-FileHash -LiteralPath $source).Hash) { throw "Stale ZIP entry: $path" }
    }
} finally { $archive.Dispose() }
"Passed: $($devices.Count) overridable choices, $($files.Count) MSI files, $($registry.Count) registry rows, uninstall cleanup, audio actions, upgrade ordering, WiX manifest, published Setup payload and $($paths.Count) ZIP entries."
Get-FileHash -LiteralPath "$base/release/Redline.exe","$base/portable-test/Redline-portable-test.zip","$base/setup/Redline-Setup.exe"
