[CmdletBinding(DefaultParameterSetName = 'Module')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Module', Position = 0)]
    [ValidatePattern('^[a-z]+$')] [string] $Module,
    [Parameter(ParameterSetName = 'Module')]
    [ValidateSet('Handoff','Map','Tests')] [string] $View = 'Handoff',
    [Parameter(Mandatory, ParameterSetName = 'Decision')] [ValidateRange(1,99999)] [int] $Decision,
    [Parameter(Mandatory, ParameterSetName = 'Document')] [string] $File,
    [Parameter(ParameterSetName = 'Document')] [string] $Section,
    [Parameter(ParameterSetName = 'Document')] [ValidateRange(0,100000)] [int] $Skip = 0,
    [Parameter(ParameterSetName = 'Document')] [ValidateRange(1,120)] [int] $Limit = 45
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if ($Decision) { $File = 'docs/handoffs/06_DECISIONS_AND_CHANGELOG.md' }
if ($Module) {
    $keys = Get-Content -LiteralPath "$root/hardware/catalog.txt" -Encoding UTF8 | ForEach-Object { $_.Split('|')[0] }
    if ($keys -cnotcontains $Module) { throw "Use one catalog key from $($keys -join ', ')" }
    $File = "docs/modules/$Module/$($View.ToUpperInvariant()).md"
}
$files = @(git -C $root ls-files --cached --others --exclude-standard -- '*.md')
if ($LASTEXITCODE -or $files -cnotcontains $File) { throw 'Expected a repo-relative Markdown path with forward slashes.' }
$lines = @(Get-Content -LiteralPath (Join-Path $root $File) -Encoding UTF8)
if ($Module) { $lines; return }
if ($Decision) {
    $start = "^\*\*$Decision\."
    if (@($lines -match $start).Count -ne 1) { throw 'Expected one numbered decision. Use the changelog for older records.' }
    $found = $false
    foreach ($line in $lines) {
        if ($found -and $line -match '^(\*\*\d+\.|#|\*\*[A-Z])') { break }
        if ($line -match $start) { $found = $true }
        if ($found) { $line }
    }
    return
}
$headings = @()
$fence = $false
for ($i = 0; $i -lt $lines.Count; $i++) {
    if ($lines[$i] -match '^\s*(~~~|```)') { $fence = !$fence; continue }
    if (!$fence -and $lines[$i] -match '^(#{1,6})\s+(.+)$') {
        $headings += [pscustomobject]@{Title=$Matches[2].Trim(); Depth=$Matches[1].Length; Start=$i}
    }
}
if (!$Section) { $headings.Title; return }
$chosen = @($headings | Where-Object { $_.Title -eq $Section })
if (!$chosen.Count) { $chosen = @($headings | Where-Object { $_.Title.StartsWith($Section, [StringComparison]::OrdinalIgnoreCase) }) }
if ($chosen.Count -ne 1) { throw 'Missing or ambiguous heading. Omit -Section to see the titles.' }
$entry = $chosen[0]
$end = $lines.Count
foreach ($h in $headings) {
    if ($h.Start -gt $entry.Start -and $h.Depth -le $entry.Depth) { $end = $h.Start; break }
}
$from = $entry.Start + $Skip
if ($from -ge $end) { throw 'Offset past end of section.' }
$until = [Math]::Min($end, $from + $Limit)
$lines[$from..($until - 1)]
if ($until -lt $end) { "[More in this section. Continue with -Skip $($until - $entry.Start)]" }
