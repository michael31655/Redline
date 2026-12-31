$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$files = @(git -C $root ls-files --cached --others --exclude-standard)
if ($LASTEXITCODE) { throw 'Cannot read the repository index.' }
$index = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
foreach ($file in $files) {
    [void]$index.Add($file)
    $part = $file
    while ($part.Contains('/')) {
        $part = $part.Substring(0,$part.LastIndexOf('/'))
        [void]$index.Add($part)
    }
}
function Read-RepoFile([string]$Path) {
    if (!$index.Contains($Path)) { throw "Missing repository file $Path" }
    [IO.File]::ReadAllText((Join-Path $root $Path))
}
function Get-DocAnchor([string]$Title) {
    ($Title.Trim().ToLowerInvariant() -replace '[^\p{L}\p{N} _-]', '') -replace ' ', '-'
}
$issues = [Collections.Generic.List[string]]::new()
$docs = @{}
$anchors = @{}
foreach ($file in $files) {
    if (!$file.EndsWith('.md')) { continue }
    $body = Read-RepoFile $file
    $docs[$file] = $body
    $body = $body -replace '(?ms)^(```|~~~).*?^\1\s*$', ''
    $anchors[$file] = @{}
    foreach ($h in [regex]::Matches($body,'(?m)^#{1,6} +(.+)$')) {
        $slug = Get-DocAnchor $h.Groups[1].Value
        $key = $slug
        $i = 0
        while ($anchors[$file].ContainsKey($key)) { $i++; $key = "$slug-$i" }
        $anchors[$file][$key] = $true
    }
}
$links = 0
foreach ($file in $docs.Keys) {
    foreach ($link in [regex]::Matches($docs[$file],'\]\(([^()\r\n]+)\)')) {
        $href = $link.Groups[1].Value
        if ($href -match '^(https?://|mailto:)') { continue }
        $path, $fragment = $href -split '#', 2
        $target = $file
        if ($path) {
            $dir = Split-Path -Parent (Join-Path $root $file)
            $full = [IO.Path]::GetFullPath((Join-Path $dir $path))
            if (!$full.StartsWith($root+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)) {
                $issues.Add("$file points outside repository"); continue
            }
            $target = $full.Substring($root.Length+1).Replace('\','/')
        }
        $links++
        if (!$index.Contains($target)) { $issues.Add("$file missing $href"); continue }
        if ($fragment -and $target.EndsWith('.md') -and !$anchors[$target].ContainsKey($fragment)) {
            $issues.Add("$file missing section $href")
        }
    }
}
$catalog = @((Read-RepoFile 'hardware/catalog.txt') -split '\r?\n' | Where-Object { $_ })
$loader = Read-RepoFile 'src/hardware.rs'
$tests = 0
$keys = @()
foreach ($row in $catalog) {
    $key, $label, $dll = $row.Split('|')
    if (!$label -or $key -cnotmatch '^[a-z]+$' -or $dll -cnotmatch '^[A-Z][A-Za-z0-9]+$' -or $key -in $keys) { throw "Invalid catalog entry $row" }
    $keys += $key
    $crate = $dll.ToLowerInvariant()
    $prefix = "docs/modules/$key"
    $intro = Read-RepoFile "$prefix/HANDOFF.md"
    $role = [regex]::Match((Read-RepoFile "hardware/$crate/src/lib.rs"),'export_role!\(b"([^"]{8})"\)').Groups[1].Value
    $package = [regex]::Match((Read-RepoFile "hardware/$crate/Cargo.toml"),'(?m)^name = "([^"]+)"').Groups[1].Value
    if (!$role -or !$package -or !$loader.Contains(('("Redline{0}.dll", b"{1}")' -f $dll,$role))) {
        $issues.Add("$key module role, package or loader mismatch")
    }
    foreach ($word in $label, $package, $role, "Redline$dll.dll", 'MAP.md', 'TESTS.md', '## Next verification') {
        if (!$intro.Contains($word)) { $issues.Add("$key handoff missing $word") }
    }
    if ([Text.Encoding]::UTF8.GetByteCount($intro) -gt 2048) { $issues.Add("$key exceeds 2 KiB handoff target") }
    if (!(Read-RepoFile "hardware/$crate/AGENTS.md").Contains("$prefix/HANDOFF.md") -or
        !$docs['docs/modules/README.md'].Contains("($key/HANDOFF.md)") -or
        !$docs['AGENTS.md'].Contains(([char]96 + $key + [char]96)) -or
        !(Read-RepoFile "$prefix/MAP.md").Contains('## Example agent task')) { $issues.Add("$key routing incomplete") }
    $suite = Read-RepoFile "$prefix/TESTS.md"
    $cases = [regex]::Matches($suite,'(?m)^- \[`(\w+)`\]\(\.\./\.\./\.\./([a-z0-9_/]+\.rs)\)')
    if (!$cases.Count -or !$suite.Contains('## Live only after owner approval')) { $issues.Add("$key missing test boundaries") }
    foreach ($case in $cases) {
        $name = $case.Groups[1].Value
        $source = Read-RepoFile $case.Groups[2].Value
        if ($source -notmatch ("#\[test\]\s*fn " + $name + "\(")) { $issues.Add("$key stale or nonstandard test $name") }
        $tests++
    }
}
foreach ($key in $docs.Keys) {
    if ($key -match '^docs/modules/([^/]+)/' -and $Matches[1] -cnotin $keys) { $issues.Add("Uncatalogued module $key") }
}
if ($issues.Count) { $issues | Sort-Object -Unique; throw "$($issues.Count) documentation checks failed" }
"Verified $($docs.Count) Markdown files, $links local references, $($keys.Count) module routes and $tests named tests. Documentation only."
