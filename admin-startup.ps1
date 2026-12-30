[CmdletBinding(SupportsShouldProcess)]
param(
    [Parameter(Mandatory)][ValidateSet('Enable','Disable','VerifyOffline')][string]$Action,
    [ValidatePattern('^[0-9]+-[0-9]+-[a-f0-9]{64}$')][string]$Transfer
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Assert-RedlineAccess([string]$Path, [bool]$Folder) {
    $item = Get-Item -Force -LiteralPath $Path
    if ($item.PSIsContainer -ne $Folder -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Unexpected or redirected item at $Path"
    }
    $acl = Get-Acl -LiteralPath $Path
    $sidType = [Security.Principal.SecurityIdentifier]
    $trusted = @('S-1-5-18','S-1-5-32-544','S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464')
    if ($acl.GetOwner($sidType).Value -notin $trusted -or $acl.Sddl -notmatch 'D:' -or $acl.Sddl -match 'NO_ACCESS_CONTROL') {
        throw "Unexpected owner or missing protection at $Path"
    }
    foreach ($rule in $acl.GetAccessRules($true,$true,$sidType)) {
        if ($rule.AccessControlType -ne 'Allow' -or ($rule.PropagationFlags -band [Security.AccessControl.PropagationFlags]::InheritOnly)) { continue }
        if ($rule.IdentityReference.Value -notin $trusted -and ([long]$rule.FileSystemRights -band 0x500D0156)) {
            throw "An unprivileged account can modify $Path"
        }
    }
}

function Assert-RedlineTree([string]$Root) {
    Assert-RedlineAccess $Root $true
    foreach ($child in Get-ChildItem -LiteralPath $Root -Force) {
        if ($child.PSIsContainer) { Assert-RedlineTree $child.FullName }
        else { Assert-RedlineAccess $child.FullName $false }
    }
}

function Read-RedlineModule([string]$Path) {
    $stream = [IO.File]::OpenRead($Path)
    try {
        if ($stream.Length -ne 42404) { throw 'Unexpected SMBus module length.' }
        $image = [byte[]]::new(42404)
        $offset = 0
        while ($offset -lt $image.Length) {
            $count = $stream.Read($image,$offset,$image.Length-$offset)
            if ($count -eq 0) { throw 'Incomplete SMBus module.' }
            $offset += $count
        }
    } finally { $stream.Dispose() }
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $hash = [BitConverter]::ToString($sha.ComputeHash($image)).Replace('-','') }
    finally { $sha.Dispose() }
    if ($hash -cne '91F9B4B1C39E3D399CE48477A89D8F6BD3E58A2241064A4DAEC3A1513DFF56E5') {
        throw 'Unrecognized SMBus module.'
    }
    return ,$image
}

function New-RedlineTaskDefinition($Service, [string]$Sid, [string]$Folder) {
    if ($Sid -notmatch '^S-1-(5-21|12-1)(-[0-9]+){4}$') { throw 'Expected a user account.' }
    $definition = $Service.NewTask(0)
    $definition.RegistrationInfo.Description = 'Redline administrator sign-in for RAM lighting'
    $definition.Principal.UserId = $Sid
    $definition.Principal.LogonType = 3
    $definition.Principal.RunLevel = 1
    $definition.Settings.MultipleInstances = 2
    $definition.Settings.ExecutionTimeLimit = 'PT0S'
    $definition.Settings.DisallowStartIfOnBatteries = $false
    $definition.Settings.StopIfGoingOnBatteries = $false
    $trigger = $definition.Triggers.Create(9)
    $trigger.UserId = $Sid
    $exec = $definition.Actions.Create(0)
    $exec.Path = [IO.Path]::Combine($Folder,'Redline.exe')
    $exec.Arguments = '--admin-startup'
    $exec.WorkingDirectory = $Folder
    return $definition
}

function Test-RedlinePrincipal([string]$UserId, [string]$Sid) {
    if ($UserId -eq $Sid) { return $true }
    if (!$UserId -or $UserId.StartsWith('S-')) { return $false }
    try { return [Security.Principal.NTAccount]::new($UserId).Translate([Security.Principal.SecurityIdentifier]).Value -eq $Sid }
    catch { return $false }
}

function Test-RedlineTask($Definition, [string]$Sid, [string]$Folder) {
    return ($Definition.Actions.Count -eq 1 -and $Definition.Triggers.Count -eq 1 -and
        (Test-RedlinePrincipal $Definition.Principal.UserId $Sid) -and $Definition.Principal.LogonType -eq 3 -and
        $Definition.Principal.RunLevel -eq 1 -and $Definition.Triggers.Item(1).Type -eq 9 -and
        (Test-RedlinePrincipal $Definition.Triggers.Item(1).UserId $Sid) -and $Definition.Actions.Item(1).Type -eq 0 -and
        $Definition.Actions.Item(1).Path -eq [IO.Path]::Combine($Folder,'Redline.exe') -and
        $Definition.Actions.Item(1).WorkingDirectory -eq $Folder -and
        $Definition.Actions.Item(1).Arguments -ceq '--admin-startup')
}

function Test-RedlineReusableTask($Task, [string]$Sid, [string]$Folder) {
    $definition = $Task.Definition
    return ($Task.Enabled -and (Test-RedlineTask $definition $Sid $Folder) -and
        $definition.Triggers.Item(1).Enabled -and $definition.Settings.MultipleInstances -eq 2 -and
        $definition.Settings.ExecutionTimeLimit -eq 'PT0S' -and !$definition.Settings.DisallowStartIfOnBatteries -and
        !$definition.Settings.StopIfGoingOnBatteries)
}

function Get-RedlineStartupEntry($Run, [string]$Folder) {
    $names = $Run.GetValueNames()
    if ('RgbTool' -in $names) { throw 'A legacy startup entry exists. No changes made.' }
    if ('Redline' -notin $names) { return }
    $expected = '"' + [IO.Path]::Combine($Folder,'Redline.exe') + '" --startup'
    if ($Run.GetValueKind('Redline') -ne [Microsoft.Win32.RegistryValueKind]::String -or
        ![string]::Equals($Run.GetValue('Redline'),$expected,[StringComparison]::OrdinalIgnoreCase)) {
        throw 'A different startup entry exists. No changes made.'
    }
    return $expected
}

function Complete-RedlineStartup($Run, [string]$Folder) {
    if ($null -ne $Run -and $null -ne (Get-RedlineStartupEntry $Run $Folder)) {
        $Run.DeleteValue('Redline')
    }
}

function Remove-RedlineDuplicateStartup([string]$Folder) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Software\Microsoft\Windows\CurrentVersion\Run',$true)
    try { Complete-RedlineStartup $key $Folder }
    finally { if ($key) { $key.Dispose() } }
}

function Test-RedlineOffline {
    function New-RedlineCollection {
        $collection = [pscustomobject]@{ Count = 0; Entry = $null }
        $collection | Add-Member ScriptMethod Create {
            param($Kind)
            $this.Count++
            $this.Entry = [pscustomobject]@{ Type=$Kind; Enabled=$true; UserId=''; Path=''; Arguments=''; WorkingDirectory='' }
            return $this.Entry
        }
        $collection | Add-Member ScriptMethod Item {
            param($Index)
            if ($Index -ne 1) { throw 'Invalid collection index.' }
            return $this.Entry
        }
        return $collection
    }
    $mock = [pscustomobject]@{}
    $mock | Add-Member ScriptMethod NewTask {
        param($Flags)
        if ($Flags -ne 0) { throw 'Unexpected flags.' }
        return [pscustomobject]@{
            Principal = [pscustomobject]@{ UserId=''; LogonType=0; RunLevel=0 }
            RegistrationInfo = [pscustomobject]@{ Description='' }
            Settings = [pscustomobject]@{ MultipleInstances=0; ExecutionTimeLimit=''; DisallowStartIfOnBatteries=$true; StopIfGoingOnBatteries=$true }
            Triggers = New-RedlineCollection
            Actions = New-RedlineCollection
        }
    }
    $folder = 'C:\Program Files\Redline'
    $sid = 'S-1-5-21-1-2-3-1001'
    $task = New-RedlineTaskDefinition $mock $sid $folder
    if (!(Test-RedlineTask $task $sid $folder) -or $task.Settings.MultipleInstances -ne 2 -or
        $task.Settings.ExecutionTimeLimit -ne 'PT0S') { throw 'Unexpected task policy.' }
    foreach ($test in @(
        { $task.Principal.UserId = 'S-1-5-18' },
        { $task.Principal.LogonType = 1 },
        { $task.Principal.RunLevel = 0 },
        { $task.Triggers.Entry.UserId = '' },
        { $task.Triggers.Entry.Type = 8 },
        { $task.Actions.Entry.Arguments = '--admin-startup apply' },
        { $task.Actions.Entry.Path = 'C:\Temp\Redline.exe' },
        { $task.Actions.Entry.WorkingDirectory = 'C:\Temp' },
        { $task.Actions.Count = 2 }
    )) {
        $task = New-RedlineTaskDefinition $mock $sid $folder
        & $test
        if (Test-RedlineTask $task $sid $folder) { throw 'Unsafe task accepted.' }
    }
    $prior = [pscustomobject]@{ Enabled=$true; Definition=(New-RedlineTaskDefinition $mock $sid $folder) }
    if (!(Test-RedlineReusableTask $prior $sid $folder)) { throw 'Matching task rejected.' }
    $prior.Enabled = $false
    if (Test-RedlineReusableTask $prior $sid $folder) { throw 'Disabled task accepted.' }
    $prior.Enabled = $true
    $prior.Definition.Triggers.Entry.Enabled = $false
    if (Test-RedlineReusableTask $prior $sid $folder) { throw 'Disabled trigger accepted.' }
    $prior.Definition.Triggers.Entry.Enabled = $true
    $prior.Definition.Settings.MultipleInstances = 0
    if (Test-RedlineReusableTask $prior $sid $folder) { throw 'Duplicate launches accepted.' }
    $refused = $false
    try { $null = New-RedlineTaskDefinition $mock 'S-1-5-18' $folder } catch { $refused = $true }
    if (!$refused) { throw 'System task accepted.' }
    $run = [pscustomobject]@{
        Values = @{ OtherApp='unchanged'; Redline='"C:\Program Files\Redline\Redline.exe" --startup' }
        Kind = [Microsoft.Win32.RegistryValueKind]::String
    }
    $run | Add-Member ScriptMethod GetValueNames { return @($this.Values.Keys) }
    $run | Add-Member ScriptMethod GetValueKind { param($Key) return $this.Kind }
    $run | Add-Member ScriptMethod GetValue { param($Key) return $this.Values[$Key] }
    $run | Add-Member ScriptMethod DeleteValue { param($Key) $this.Values.Remove($Key) }
    $matching = Get-RedlineStartupEntry $run $folder
    if (!$matching) { throw 'Missing expected ordinary entry.' }
    Complete-RedlineStartup $run $folder
    Complete-RedlineStartup $run $folder
    Complete-RedlineStartup $null $folder
    if ($run.Values.Count -ne 1 -or $run.Values.OtherApp -cne 'unchanged') { throw 'Startup cleanup failed.' }
    foreach ($conflict in 'location','arguments','legacy','kind') {
        $run.Values.Redline = $matching
        $run.Values.Remove('RgbTool')
        switch ($conflict) {
            location { $run.Values.Redline = '"C:\Temp\Redline.exe" --startup' }
            arguments { $run.Values.Redline += ' extra' }
            legacy { $run.Values.RgbTool = 'legacy' }
            kind { $run.Kind = [Microsoft.Win32.RegistryValueKind]::ExpandString }
        }
        $before = $run.Values.Redline
        $refused = $false
        try { Complete-RedlineStartup $run $folder } catch { $refused = $true }
        if (!$refused -or $run.Values.Redline -cne $before -or $run.Values.OtherApp -cne 'unchanged') {
            throw "Changed a conflicting startup entry ($conflict)."
        }
    }
    $cache = Join-Path $PSScriptRoot 'target\portable-driver-cache\SmbusPIIX4.bin'
    if (Test-Path -LiteralPath $cache) {
        $bytes = Read-RedlineModule $cache
        if ($bytes.Length -ne 42404) { throw 'Unexpected module size.' }
        Write-Output 'Verified cached module hash without loading it.'
    }
    Write-Output 'Passed simulated scheduled startup, interrupted handoff, duplicate cleanup and rejection checks.'
}

if ($Action -eq 'VerifyOffline') {
    Test-RedlineOffline
    return
}

$account = [Security.Principal.WindowsIdentity]::GetCurrent()
if (![Environment]::Is64BitProcess -or ![Security.Principal.WindowsPrincipal]::new($account).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Run once in an approved 64-bit administrator PowerShell session as your own account.'
}
$sid = $account.User.Value
$name = "Redline - RAM lighting - $sid"
$programs = [Environment]::GetFolderPath([Environment+SpecialFolder]::ProgramFiles)
$root = Join-Path $programs 'Redline'
$hardware = Join-Path $root 'Hardware'
$profiles = Join-Path $root 'AdminProfiles'
$user = Join-Path $profiles $sid
$marker = Join-Path $user 'enabled-v1'
$target = Join-Path $hardware 'SmbusPIIX4.bin'
$service = New-Object -ComObject 'Schedule.Service'
$service.Connect()
$tasks = $service.GetFolder('\')
$existing = @($tasks.GetTasks(1) | Where-Object { $_.Name -eq $name })
if ($Action -eq 'Disable') {
    if ($existing.Count -ne 1 -or !(Test-RedlineTask $existing[0].Definition $sid $root)) {
        throw 'No matching Redline task. No changes made.'
    }
    $hasMarker = Test-Path -LiteralPath $marker
    if ($hasMarker) {
        foreach ($dir in $programs,$root,$profiles,$user) { Assert-RedlineAccess $dir $true }
        Assert-RedlineAccess $marker $false
    }
    if (!$PSCmdlet.ShouldProcess($name,'Remove Redline administrator startup')) { return }
    $tasks.DeleteTask($name,0)
    if ($hasMarker) { Remove-Item -LiteralPath $marker }
    return
}
if ($existing.Count -and ($existing.Count -ne 1 -or !(Test-RedlineTask $existing[0].Definition $sid $root))) {
    throw 'This task name is already in use. No changes made.'
}
$previous = $null
$run = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Software\Microsoft\Windows\CurrentVersion\Run')
if ($run) {
    try {
        $previous = Get-RedlineStartupEntry $run $root
    } finally { $run.Dispose() }
}
Assert-RedlineAccess $programs $true
Assert-RedlineAccess $root $true
Assert-RedlineAccess (Join-Path $root 'Redline.exe') $false
foreach ($file in Get-ChildItem -LiteralPath $root -File -Force) {
    Assert-RedlineAccess $file.FullName $false
}
Assert-RedlineTree $hardware
foreach ($file in 'catalog-v1','ram.module','RedlineRam.dll') {
    Assert-RedlineAccess (Join-Path $hardware $file) $false
}
if ((Get-Content -Raw -LiteralPath (Join-Path $hardware 'ram.module')).Trim() -cne 'ram' -or
    (Get-Content -Raw -LiteralPath (Join-Path $hardware 'catalog-v1')).Trim() -cne '1') {
    throw 'Install the matching RAM feature first.'
}
if (Test-Path -LiteralPath $profiles) { Assert-RedlineTree $profiles }
if (!(Test-Path -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Services\PawnIO')) {
    throw 'Install a trusted signed PawnIO driver separately first. This script never installs drivers.'
}
$image = if (Test-Path -LiteralPath $target) { Read-RedlineModule $target }
else { Read-RedlineModule (Join-Path $PSScriptRoot 'target\portable-driver-cache\SmbusPIIX4.bin') }
if ($existing.Count) {
    if (!(Test-RedlineReusableTask $existing[0] $sid $root)) { throw 'Conflicting Redline startup configuration.' }
    Assert-RedlineAccess $marker $false
    Assert-RedlineTree (Join-Path $user 'Redline')
    if ($null -ne $previous -and $PSCmdlet.ShouldProcess($name,'Finish interrupted switch to administrator startup')) {
        Remove-RedlineDuplicateStartup $root
    }
    return
}
$definition = New-RedlineTaskDefinition $service $sid $root
if (!(Test-RedlineTask $definition $sid $root)) { throw 'Invalid task definition.' }
if (!$PSCmdlet.ShouldProcess($name,'Enable elevated Redline at sign-in and stage the verified RAM component')) { return }
if (!(Test-Path -LiteralPath $target)) {
    $file = [IO.File]::Open($target,'CreateNew','Write','None')
    try { $file.Write($image,0,$image.Length) } finally { $file.Dispose() }
}
foreach ($dir in $profiles,$user) {
    if (!(Test-Path -LiteralPath $dir)) {
        $null = [IO.Directory]::CreateDirectory($dir)
        $acl = Get-Acl -LiteralPath $dir
        $acl.SetSecurityDescriptorSddlForm('O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)')
        Set-Acl -LiteralPath $dir -AclObject $acl
    }
    Assert-RedlineAccess $dir $true
}
$destination = Join-Path $user 'Redline'
if (!(Test-Path -LiteralPath $destination)) {
    if (!$Transfer) { throw 'Use Enable RAM startup in the installed Redline Settings page.' }
    $seed = Start-Process -FilePath (Join-Path $root 'Redline.exe') -ArgumentList @('--seed-admin-profile',$sid,$Transfer) -WorkingDirectory $root -WindowStyle Hidden -Wait -PassThru
    if ($seed.ExitCode -ne 0) { throw 'Settings transfer failed.' }
}
Assert-RedlineTree $destination
if (!(Test-Path -LiteralPath $marker)) { [IO.File]::Open($marker,'CreateNew','Write','None').Dispose() }
try {
    $null = $tasks.RegisterTaskDefinition($name,$definition,0x12,$sid,$null,3,'O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)')
} catch {
    Remove-Item -LiteralPath $marker
    throw
}
if ($null -ne $previous) {
    try {
        Remove-RedlineDuplicateStartup $root
    } catch {
        $tasks.DeleteTask($name,0)
        Remove-Item -LiteralPath $marker
        throw
    }
}
Write-Output "Registered for your next sign-in. Protected settings are in $user\Redline."
