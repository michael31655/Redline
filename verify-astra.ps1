param(
    [string] $PackageRoot = (Join-Path $PSScriptRoot 'target/astra'),
    [ValidatePattern('^[0-9a-fA-F]{64}$')] [string] $ExpectedSetupHash,
    [switch] $RequireRamStartup,
    [string] $AudioComponent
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
function Assert-EmbeddedAudio([string]$HostPath, [int]$Length, [string]$MsiHash) {
    $image = [IO.File]::ReadAllBytes($HostPath)
    if ($Length -lt 88 -or $Length -gt $image.Length -or !$MsiHash) {
        throw 'Missing or invalid MSI audio metadata.'
    }
    $bytes = [Text.Encoding]::GetEncoding(28591).GetString($image)
    $offset = 0
    $digest = [Security.Cryptography.MD5]::Create()
    try {
        while ($offset -lt $image.Length) {
            $offset = $bytes.IndexOf('MZ', $offset + 1, [StringComparison]::Ordinal)
            if ($offset -lt 0 -or $offset -gt $image.Length - $Length) { break }
            $pe = [BitConverter]::ToInt32($image, $offset + 60)
            if ($pe -lt 64 -or $pe -gt $Length - 24) { continue }
            if ([BitConverter]::ToUInt32($image, $offset + $pe) -ne 0x4550 -or
                !([BitConverter]::ToUInt16($image, $offset + $pe + 22) -band 0x2000)) { continue }
            $hash = $digest.ComputeHash($image, $offset, $Length)
            $parts = foreach ($i in 0,4,8,12) { [BitConverter]::ToInt32($hash, $i) }
            if (($parts -join ',') -ceq $MsiHash) { return }
        }
    } finally { $digest.Dispose() }
    throw 'The MSI audio metadata does not match the DLL embedded in Redline.exe.'
}

function Assert-ModuleMarker($Path, $Expected) {
    $file = Get-Item -LiteralPath $Path
    if ($file.PSIsContainer -or $file.Length -gt 64 -or
        ($file.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        [Text.Encoding]::UTF8.GetString([IO.File]::ReadAllBytes($file.FullName)).Trim() -cne $Expected) {
        throw "Incorrect module marker for $Expected."
    }
}

function Assert-RamStartupCases($Checkbox, $Driver, $Startup, $Theme) {
    $eligibility = $Checkbox.EnableCondition
    $success = $Theme.SelectNodes("//*[local-name()='Page' and @Name='Success']/*[local-name()='Label' and @VisibleCondition]")
    $failure = $Theme.SelectNodes("//*[local-name()='Page' and @Name='Failure']/*[local-name()='Label' and @VisibleCondition]")
    $launch = $Theme.SelectNodes("//*[local-name()='Button' and @Name='LaunchButton']")
    if ($success.Count -ne 1 -or $failure.Count -ne 1 -or $launch.Count -ne 1 -or
        $success[0].VisibleCondition -cne $Startup.InstallCondition -or
        $failure[0].VisibleCondition -cne $Startup.InstallCondition -or
        $launch[0].VisibleCondition -cne "NOT ($($Startup.InstallCondition))") {
        throw 'RAM startup messages and normal launch must match enrollment.'
    }
    $cases = [System.Data.DataTable]::new()
    try {
        $cases.CaseSensitive = $true
        $null = $cases.Columns.Add('Module_ram', [int])
        $null = $cases.Columns.Add('EnableRamStartup', [int])
        $null = $cases.Columns.Add('ProcessorVendor', [string])
        foreach ($key in 'PawnIoService','PawnIoRegistered64','PawnIoRegistered32') {
            $null = $cases.Columns.Add($key, [bool])
        }
        $rules = [ordered]@{
            Offered = $eligibility
            Present = $Driver.DetectCondition
            InstallDriver = $Driver.InstallCondition
            Enroll = $Startup.InstallCondition
        }
        foreach ($key in $rules.Keys) {
            $null = $cases.Columns.Add($key, [bool], $rules[$key].Replace('"',"'"))
        }
        foreach ($cpu in 'AuthenticAMD','GenuineIntel','') {
            foreach ($bits in 0..31) {
                $ram = $bits -band 1
                $consent = ($bits -shr 1) -band 1
                $service = [bool]($bits -band 4)
                $uninstall64 = [bool]($bits -band 8)
                $uninstall32 = [bool]($bits -band 16)
                $row = $cases.Rows.Add($ram, $consent, $cpu, $service, $uninstall64, $uninstall32)
                $clean = ($bits -band 28) -eq 0
                $offered = $ram -eq 1 -and $cpu -ceq 'AuthenticAMD' -and ($clean -or $service)
                $enroll = $offered -and $consent -eq 1
                if ($row.Offered -ne $offered -or $row.Present -ne (!$clean) -or
                    $row.InstallDriver -ne ($enroll -and $clean) -or $row.Enroll -ne $enroll) {
                    throw "Unexpected setup behavior for CPU '$cpu', RAM $ram, consent $consent, service $service, 64-bit record $uninstall64, 32-bit record $uninstall32."
                }
            }
        }
        if ($cases.Rows.Count -ne 96) { throw 'RAM setup coverage is incomplete.' }
        'Passed 96 simulated RAM startup and shared-driver scenarios.'
    } finally {
        $cases.Dispose()
    }
}

$pinnedEq = $ExpectedSetupHash -eq '5331C2FE35943C1EDEE9AFC4928C2D18D860FAB338A767DAE1A745A49D92BDD8'
$modules = 'Aio','Aura','Commander','Firefly','Keyboard','Headset','Naga'
if ($pinnedEq) {
    if ((Get-FileHash -LiteralPath "$base/release/Redline.exe").Hash -ne '3E89797A4CD102761C9A630800D1E731A4C30840755B0355AC38626C68AE883F') {
        throw 'Expected the matching seven-module wireless EQ build.'
    }
} else {
    $modules += 'Ram'
}
$devices = Get-Content -Encoding UTF8 -LiteralPath (Join-Path $PSScriptRoot 'hardware/catalog.txt') |
    ForEach-Object { $_.Split('|')[0] }
$payload = @('RedlineApp=Redline.exe', 'AudioLibraryComponent=RedlineAudio.dll', 'DeviceCatalog=catalog-v1') +
    @($modules | ForEach-Object { "${_}Backend=Redline$_.dll" }) +
    @($devices | ForEach-Object { "Marker_$_=$_.module" })
$files = Read-InstallerPairs 'SELECT Component_,FileName FROM File'
$ramStartup = !$pinnedEq -and ($files -cmatch '^RamStartup=').Count -gt 0
if ($RequireRamStartup -and !$ramStartup) { throw 'Expected the administrator RAM startup component.' }
if ($ramStartup) {
    $payload += 'RamStartup=admin-startup.ps1','RamImage=SmbusPIIX4.bin','RamSource=PawnIO.Modules-0.2.12-source.zip','RamNotice=PAWNIO-NOTICE.md'
}
Assert-Contents 'MSI files' $payload ($files | ForEach-Object { $_ -replace '=[^|]*[|]','=' })
$locations = @(
    'RedlineApp=RedlineFolder','AudioLibraryComponent=ComponentsFolder',
    'AudioRegistrationPlayback=ComponentsFolder','AudioRegistrationCapture=ComponentsFolder',
    'DeviceCatalog=HardwareFolder'
) + @($modules | ForEach-Object { "${_}Backend=HardwareFolder" }) +
    @($devices | ForEach-Object { "Marker_$_=HardwareFolder" })
if ($ramStartup) {
    $locations += 'RamStartup=RedlineFolder','RamImage=HardwareFolder','RamSource=HardwareFolder','RamNotice=HardwareFolder'
}
Assert-Contents 'Component destinations' $locations (Read-InstallerPairs 'SELECT Component,Directory_ FROM Component')
Assert-Contents 'Directory parents' @(
    'RedlineFolder=ProgramFiles64Folder','HardwareFolder=RedlineFolder','ComponentsFolder=RedlineFolder',
    'ProgramFiles64Folder=TARGETDIR','ProgramMenuFolder=TARGETDIR','TARGETDIR='
) (Read-InstallerPairs 'SELECT Directory,Directory_Parent FROM Directory')
$names = Read-InstallerPairs 'SELECT Directory,DefaultDir FROM Directory'
Assert-Contents 'Application directories' @('RedlineFolder=Redline','HardwareFolder=Hardware','ComponentsFolder=Components') (
    $names | Where-Object { $_ -cmatch '^(Redline|Hardware|Components)Folder=' } |
    ForEach-Object { $_ -replace '=[^|]*[|]','=' }
)
$expectedSources = @{ RedlineApp = "$base/release/Redline.exe"; DeviceCatalog = "$build/hardware/catalog-v1" }
if ($ramStartup) {
    $expectedSources.RamStartup = "$PSScriptRoot/admin-startup.ps1"
    $expectedSources.RamImage = "$PSScriptRoot/target/portable-driver-cache/SmbusPIIX4.bin"
    $expectedSources.RamSource = "$PSScriptRoot/target/portable-driver-cache/PawnIO.Modules-0.2.12-source.zip"
    $expectedSources.RamNotice = "$PSScriptRoot/PAWNIO-NOTICE.md"
    if ((Get-FileHash -LiteralPath $expectedSources.RamImage).Hash -ne '91F9B4B1C39E3D399CE48477A89D8F6BD3E58A2241064A4DAEC3A1513DFF56E5' -or
        (Get-FileHash -LiteralPath $expectedSources.RamSource).Hash -ne '7EF5858098C1FF117319037401662182C3CC16D17CAC900EDE5370ED62FB64C6') {
        throw 'Unexpected RAM module or matching source.'
    }
}
if ($AudioComponent) {
    $expectedSources.AudioLibraryComponent = (Resolve-Path -LiteralPath $AudioComponent).ProviderPath
}
foreach ($module in $modules) { $expectedSources["${module}Backend"] = "$base/release/Hardware/Redline$module.dll" }
Assert-ModuleMarker $expectedSources.DeviceCatalog '1'
foreach ($device in $devices) {
    $expectedSources["Marker_$device"] = "$build/hardware/$device.module"
    Assert-ModuleMarker $expectedSources["Marker_$device"] $device
}
$keys = @{}
Read-InstallerPairs 'SELECT Component_,File FROM File' | ForEach-Object {
    $component, $key = $_ -split '=',2
    $keys[$component] = $key
}
$fileHashes = @{}
$view = $database.OpenView('SELECT File_,HashPart1,HashPart2,HashPart3,HashPart4 FROM MsiFileHash')
try {
    [void]$view.Execute()
    while ($row = $view.Fetch()) {
        $fileHashes[$row.StringData(1)] = ($row.IntegerData(2),$row.IntegerData(3),$row.IntegerData(4),$row.IntegerData(5)) -join ','
    }
} finally { [void]$view.Close() }
$audioSizes = @(Read-InstallerPairs 'SELECT Component_,FileSize FROM File' | Where-Object { $_ -cmatch '^AudioLibraryComponent=' })
if ($audioSizes.Count -ne 1) { throw 'Expected exactly one audio component.' }
$audioLength = [int]($audioSizes[0] -split '=',2)[1]
Assert-EmbeddedAudio $expectedSources.RedlineApp $audioLength $fileHashes[$keys.AudioLibraryComponent]
$checkedSources = $expectedSources.Count + [int](!$AudioComponent)
if ($checkedSources -ne $files.Count) { throw 'Incomplete MSI source comparisons.' }
foreach ($component in $expectedSources.Keys) {
    $source = $expectedSources[$component]
    if ((Get-Item -LiteralPath $source).Length -eq 0) { throw "Empty package input: $component" }
    $record = $installer.FileHash($source, 0)
    $expected = ($record.IntegerData(1),$record.IntegerData(2),$record.IntegerData(3),$record.IntegerData(4)) -join ','
    if ($fileHashes[$keys[$component]] -cne $expected) { throw "Stale MSI entry: $component" }
}
$features = @(
    'Redline=DeviceCatalog','Redline=RedlineApp','Device_aura=AuraBackend',
    'Device_pump=AioBackend','Device_pump=CommanderBackend','Device_cooling=CommanderBackend',
    'Device_mouse=NagaBackend',
    'Device_headset=HeadsetBackend',
    'Device_firefly=FireflyBackend','Device_keyboard=KeyboardBackend',
    'Device_headset=AudioLibraryComponent','Device_headset=AudioRegistrationCapture',
    'Device_headset=AudioRegistrationPlayback'
) + @($devices | ForEach-Object { "Device_$_=Marker_$_" })
if (!$pinnedEq) { $features += 'Device_ram=RamBackend' }
if ($ramStartup) {
    $features += 'Device_ram=RamStartup','Device_ram=RamImage','Device_ram=RamSource','Device_ram=RamNotice'
}
Assert-Contents 'Feature mapping' $features (Read-InstallerPairs 'SELECT Feature_,Component_ FROM FeatureComponents')
$properties = Read-InstallerPairs 'SELECT Property,Value FROM Property'
if ($properties -cnotcontains 'ALLUSERS=1') { throw 'Expected a per-machine installation.' }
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
$upgradeCode = '{B871C0A5-F1D8-4B2F-AC5B-B68B39BFF46F}'
$version = ($properties -cmatch '^ProductVersion=') -creplace '^ProductVersion=', ''
if (@($version).Count -ne 1 -or $version -notmatch '^\d+\.\d+\.\d+$' -or
    $properties -cnotcontains "UpgradeCode=$upgradeCode" -or
    $properties -cmatch '^DISABLEROLLBACK=' -or $order.DisableRollback) {
    throw 'Unsafe upgrade identity, version or rollback policy.'
}
$version = [version](@($version)[0])
$view = $database.OpenView('SELECT UpgradeCode, VersionMin, VersionMax, Language, Attributes, Remove, ActionProperty FROM Upgrade')
try {
    [void]$view.Execute()
    $ranges = @(while ($r = $view.Fetch()) {
        ($r.StringData(1),$r.StringData(2),$r.StringData(3),$r.StringData(4),$r.StringData(5),$r.StringData(6),$r.StringData(7)) -join '|'
    })
} finally { [void]$view.Close() }
Assert-Contents 'Upgrade and detect-only ranges' @(
    "$upgradeCode||$version||512||WIX_UPGRADE_DETECTED",
    "$upgradeCode|$version|||2||WIX_DOWNGRADE_DETECTED"
) $ranges
if (!(Read-InstallerPairs 'SELECT Condition,Description FROM LaunchCondition' | Where-Object { $_ -cmatch '^NOT WIX_DOWNGRADE_DETECTED=.+' }) -or
    !$order.FindRelatedProducts -or $order.FindRelatedProducts -ge $order.LaunchConditions -or
    $order.LaunchConditions -ge $order.InstallInitialize -or $secure -cnotcontains 'WIX_DOWNGRADE_DETECTED' -or
    $secure -cnotcontains 'WIX_UPGRADE_DETECTED') {
    throw 'Must reject downgrades before opening the MSI transaction.'
}
$matrix = @(
    @('older',[version]'0.0.0','WIX_UPGRADE_DETECTED'),
    @('same',$version,'WIX_UPGRADE_DETECTED'),
    @('newer',[version]'255.255.65535','WIX_DOWNGRADE_DETECTED')
)
foreach ($case in $matrix) {
    $matchesFound = @(foreach ($range in $ranges) {
        $data = $range.Split('|')
        if ((!$data[1] -or $case[1] -gt [version]$data[1]) -and (!$data[2] -or $case[1] -le [version]$data[2])) { $data[6] }
    })
    if ($matchesFound.Count -ne 1 -or $matchesFound[0] -cne $case[2]) { throw "Unexpected upgrade path for $($case[0])" }
}
foreach ($case in @(@('install',2,3,'PrepareAudio,AttachAudio'), @('repair',3,3,'PrepareAudio,AttachAudio'),
                    @('remove',3,2,'DetachAudio'), @('unchanged',3,-1,''), @('omitted',2,2,''))) {
    $selected = @(foreach ($helper in 'DetachAudio','PrepareAudio','AttachAudio') {
        $rule = ($actions -clike "$helper=*") -split '=',2
        if (($rule[1] -ceq '&Device_headset = 3' -and $case[2] -eq 3) -or
            ($rule[1] -ceq '(!Device_headset = 3) AND (&Device_headset = 2)' -and $case[1] -eq 3 -and $case[2] -eq 2)) { $helper }
    })
    if (($selected -join ',') -cne $case[3]) { throw "Wrong audio actions for $($case[0])" }
}
foreach ($failure in 'RemoveExistingProducts','DetachAudio','InstallFiles','PrepareAudio') {
    if ($order[$failure] -le $order.InstallInitialize -or $order[$failure] -ge $order.InstallFinalize -or
        $order[$failure] -ge $order.AttachAudio) { throw "Failure outside rollback window: $failure" }
}
Write-Output 'MSI policy passed for 3 related versions, 5 feature states and 4 transaction failure points.'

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
Assert-Contents 'Cleanup scope' @(
    'AudioLibraryComponent=ComponentsFolder','AudioLibraryComponent=ComponentsFolder','AudioLibraryComponent=ComponentsFolder'
) (Read-InstallerPairs 'SELECT Component_,DirProperty FROM RemoveFile')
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
$ramOptIn = $manifest.SelectSingleNode("//*[local-name()='Variable' and @Id='EnableRamStartup']")
$expectedPackages = if ($ramStartup) { 3 } else { 1 }
if ($packages.Count -ne $expectedPackages -or $packages[0].LocalName -ne 'MsiPackage' -or
    $packages[0].Id -ne 'RedlineApp' -or $embedded.Packaging -ne 'embedded' -or
    $embedded.Hash -ne (Get-FileHash -LiteralPath $msi -Algorithm SHA512).Hash) {
    throw 'Expected the matching MSI first and only the selected package components.'
}
if (!$pinnedEq) {
    [xml]$theme = Get-Content -Raw -LiteralPath "$build/hardware/theme.xml"
    $check = $theme.SelectNodes("//*[local-name()='Page' and @Name='Install']/*[local-name()='Checkbox' and @Name='EnableRamStartup']")
    $searches = $manifest.SelectNodes("//*[local-name()='RegistrySearch']")
    $driverPayload = $manifest.SelectNodes("//*[local-name()='Payload' and @Id='PawnIO']")
    if ($ramStartup) {
        $vendor = 'ProcessorVendor = "AuthenticAMD"'
        $available = "$vendor AND (PawnIoService OR NOT (PawnIoRegistered64 OR PawnIoRegistered32))"
        $selected = 'Module_ram = 1 AND EnableRamStartup = 1'
        $present = 'PawnIoService OR PawnIoRegistered64 OR PawnIoRegistered32'
        $uninstallKey = 'SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO'
        Assert-Contents 'RAM prerequisite detection' @(
            'ProcessorVendor|HKLM|HARDWARE\DESCRIPTION\System\CentralProcessor\0|VendorIdentifier|yes|value',
            'PawnIoService|HKLM|SYSTEM\CurrentControlSet\Services\PawnIO||yes|exists',
            "PawnIoRegistered64|HKLM|$uninstallKey||yes|exists",
            "PawnIoRegistered32|HKLM|$uninstallKey|||exists"
        ) ($searches | ForEach-Object {
            ($_.Variable,$_.Root,$_.Key,$_.Value,$_.Win64,$_.Type) -join '|'
        })
        $driver = $packages[1]
        $driverRefs = $driver.SelectNodes("*[local-name()='PayloadRef']")
        $reboot = $driver.SelectNodes("*[local-name()='ExitCode']")
        $pinnedDriver = '9415A97341DFC69D34C4F7F5081E70782BA712D8EA7D0C2EA2B44A0E90B1567CD53E400B3D29562B723D3763E0FF00116E97E2072D3FEFC3A1821413AA937AFD'
        if ($driver.LocalName -cne 'ExePackage' -or $driver.Id -cne 'PawnIO' -or
            $driver.PerMachine -cne 'yes' -or $driver.Vital -cne 'yes' -or $driver.Permanent -cne 'yes' -or
            $driver.InstallArguments -cne '-install -silent' -or $driver.DetectCondition -cne $present -or
            $driver.InstallCondition -cne "$selected AND $vendor AND NOT ($present)" -or
            $driver.Repairable -cne 'no' -or $driverRefs.Count -ne 1 -or $driverRefs[0].Id -cne 'PawnIO' -or
            $driverPayload.Count -ne 1 -or $driverPayload[0].FilePath -cne 'PawnIO_setup.exe' -or
            $driverPayload[0].Packaging -cne 'embedded' -or $driverPayload[0].Container -cne 'WixAttachedContainer' -or
            $driverPayload[0].Hash -cne $pinnedDriver -or $reboot.Count -ne 1 -or
            $reboot[0].Code -cne '3010' -or $reboot[0].Type -cne '3') {
            throw 'Unexpected PawnIO setup payload, install policy or restart handling.'
        }
        if ($check.Count -ne 1 -or $check[0].EnableCondition -cne "Module_ram = 1 AND $available" -or
            $ramOptIn.Type -cne 'numeric' -or $ramOptIn.Value -cne '0' -or $ramOptIn.Persisted -cne 'no') {
            throw 'RAM startup must be an explicit, fresh choice requiring the RAM module.'
        }
        $ramStep = $packages[2]
        $ramRefs = $ramStep.SelectNodes("*[local-name()='PayloadRef']")
        $ramPayload = $manifest.SelectSingleNode("//*[local-name()='Payload' and @Id='RedlineRamStartup']")
        if ($ramStep.LocalName -cne 'ExePackage' -or $ramStep.Id -cne 'RedlineRamStartup' -or
            $ramStep.PerMachine -cne 'yes' -or $ramStep.Vital -cne 'yes' -or $ramStep.Permanent -cne 'yes' -or
            $ramStep.InstallArguments -cne '--installer-ram-startup' -or $ramStep.DetectCondition -cne '0' -or
            $ramStep.InstallCondition -cne "$selected AND $available" -or
            $ramStep.Repairable -cne 'no' -or $ramRefs.Count -ne 1 -or $ramRefs[0].Id -cne $ramPayload.Id -or
            $ramPayload.FilePath -cne 'RedlineRamSetup.exe' -or $ramPayload.Packaging -cne 'embedded' -or
            $ramPayload.Container -cne 'WixAttachedContainer' -or
            $ramPayload.Hash -ne (Get-FileHash -LiteralPath "$base/release/Redline.exe" -Algorithm SHA512).Hash) {
            throw 'Unexpected administrator startup package, selection gate or executable.'
        }
        Assert-RamStartupCases $check[0] $driver $ramStep $theme
    } elseif ($ramOptIn -or $check.Count -or $driverPayload.Count -or $searches.Count) {
        throw 'The preset-only installer must not offer RAM startup.'
    }
}
$refs = $packages[0].SelectNodes("*[local-name()='PayloadRef']")
if ($refs.Count -ne 1 -or $refs[0].Id -ne $embedded.Id -or
    $properties -notcontains ("ProductCode=" + $packages[0].ProductCode)) {
    throw 'The MSI package identity or payload reference does not match.'
}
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
        $sourceHash = if ($pinnedEq -and $path -eq 'Read Me.md') {
            'A30231D297304F6E025FDB0F9804E02B19BC00F52E180618CECD5DE503CD4228'
        } else {
            (Get-FileHash -LiteralPath $source).Hash
        }
        if ($hash -ne $sourceHash) { throw "Stale ZIP entry: $path" }
    }
} finally { $archive.Dispose() }
"Passed: $($devices.Count) overridable choices, $($files.Count) MSI files, $checkedSources source matches (including embedded audio), install paths, $($registry.Count) registry rows, uninstall cleanup, audio actions, upgrade ordering, WiX manifest, published Setup payload and $($paths.Count) ZIP entries."
Get-FileHash -LiteralPath "$base/release/Redline.exe","$base/portable-test/Redline-portable-test.zip","$base/setup/Redline-Setup.exe"
