$ErrorActionPreference = 'Stop'
$keys = @{}
$modules = @{}
$catalog = foreach ($line in Get-Content -LiteralPath (Join-Path $PSScriptRoot 'catalog.txt') -Encoding UTF8) {
    if ($line -cnotmatch '^([a-z]+)\|([^|]+)\|([A-Z][a-zA-Z0-9]*)$') {
        throw "Invalid device key, name or library in hardware/catalog.txt."
    }
    $key, $label, $module = $Matches[1], $Matches[2].Trim(), $Matches[3]
    if (!$label -or $keys.ContainsKey($key) -or $modules.ContainsKey($module)) {
        throw "Empty name or duplicate device in hardware/catalog.txt."
    }
    $keys[$key] = $true
    $modules[$module] = $true
    [pscustomobject]@{ Id = $key; Label = $label; Backend = $module }
}
if (!$catalog) { throw 'Empty hardware catalog.' }
$catalog
