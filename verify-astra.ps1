# Read-only acceptance checks for the regular Astra installer and portable ZIP.
# No app launch, MSI execution, hardware calls or profile access.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$base = Join-Path $PSScriptRoot 'target/astra'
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
$registry = Read-InstallerPairs 'SELECT Name,Value FROM Registry'
$exe = (Get-FileHash -LiteralPath "$base/release/Redline.exe").Hash
if ($registry -cnotcontains "HelperHash=$exe") { throw 'MSI identifies a different executable.' }

$pdb = [IO.Compression.ZipFile]::OpenRead("$build/Redline-Setup.wixpdb")
try {
    $reader = [IO.StreamReader]::new($pdb.GetEntry('wix-burndata.xml').Open())
    try { [xml]$manifest = $reader.ReadToEnd() } finally { $reader.Dispose() }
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
foreach ($device in $devices) {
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
"Passed: $($devices.Count) choices, $($files.Count) MSI files, audio actions, upgrade ordering, WiX manifest, published Setup payload and $($paths.Count) ZIP entries."
Get-FileHash -LiteralPath "$base/release/Redline.exe","$base/portable-test/Redline-portable-test.zip","$base/setup/Redline-Setup.exe"
