Add-Type -AssemblyName System.IO.Compression.FileSystem

function Assert-AudioAssetHash($File, $Expected) {
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $File).Hash -ne $Expected) {
        throw "SHA-256 verification failed for $File"
    }
}

function Get-VerifiedAudioAsset($Cache, $Url, $Name, $Expected) {
    $path = Join-Path $Cache $Name
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        $download = Join-Path $Cache ([guid]::NewGuid().ToString() + '.partial')
        try {
            Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $download
            Assert-AudioAssetHash $download $Expected
            Move-Item -LiteralPath $download -Destination $path -Force
        } finally {
            if (Test-Path -LiteralPath $download -PathType Leaf) {
                Remove-Item -LiteralPath $download
            }
        }
    }
    Assert-AudioAssetHash $path $Expected
    return $path
}

function Get-PrivateAudioAssets {
    $cache = Join-Path $PSScriptRoot 'target/private-audio/dependencies'
    New-Item -ItemType Directory -Path $cache -Force | Out-Null
    $package = Get-VerifiedAudioAsset $cache `
        'https://downloads.sourceforge.net/project/equalizerapo/1.4.2/EqualizerAPO-x64-1.4.2.exe' `
        'EqualizerAPO-x64-1.4.2.exe' '7403be7427bbe1936a40dded082829b6e217fc4f5990fee5cba501f0ae055afa'
    $unpacker = Get-VerifiedAudioAsset $cache `
        'https://github.com/ip7z/7zip/releases/download/25.01/7z2501-x64.msi' `
        '7z2501-x64.msi' 'e7eb0b7ed5efa4e087b7b17f191797f7af5b7f442d1290c66f3a21777005ef57'
    $staging = Join-Path $cache ([guid]::NewGuid().ToString())
    New-Item -ItemType Directory -Path $staging | Out-Null
    $extract = Join-Path $staging 'extract'
    Invoke-Wix msi decompile -x $extract -o (Join-Path $staging 'unpacker.wxs') $unpacker
    $files = Join-Path $extract 'File'
    $exe = Join-Path $files '7z.exe'
    Copy-Item -LiteralPath (Join-Path $files '_7z.exe') -Destination $exe
    Copy-Item -LiteralPath (Join-Path $files '_7z.dll') -Destination (Join-Path $files '7z.dll')
    $runtime = Join-Path $staging 'engine'
    $libraries = @('EqualizerAPO.dll', 'fftw3f.dll', 'sndfile.dll', 'msvcp140.dll',
        'vcruntime140.dll', 'vcruntime140_1.dll')
    & $exe e -y "-o$runtime" $package @libraries | Out-Null
    if ($LASTEXITCODE -ne 0) {
        throw "Equalizer APO runtime extraction failed (exit code $LASTEXITCODE)."
    }
    foreach ($library in $libraries) {
        if (-not (Test-Path -LiteralPath (Join-Path $runtime $library) -PathType Leaf)) {
            throw "The official Equalizer APO package does not contain $library."
        }
    }
    Set-Content -LiteralPath (Join-Path $runtime 'config.txt') -Value '# Managed by Redline. Playback EQ starts bypassed.' -Encoding ascii
    return $runtime
}
