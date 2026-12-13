Add-Type -AssemblyName System.IO.Compression.FileSystem

function Assert-PawnIoHash($File, $Expected) {
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $File).Hash -ne $Expected) {
        throw "SHA-256 verification failed for $File"
    }
}

function Get-PawnIoAsset($Cache, $Url, $Name, $Expected) {
    $path = Join-Path $Cache $Name
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        $download = Join-Path $Cache ([guid]::NewGuid().ToString() + '.partial')
        try {
            Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $download
            Assert-PawnIoHash $download $Expected
            Move-Item -LiteralPath $download -Destination $path -Force
        } finally {
            if (Test-Path -LiteralPath $download -PathType Leaf) {
                Remove-Item -LiteralPath $download
            }
        }
    }
    Assert-PawnIoHash $path $Expected
    return $path
}

function Get-PawnIoAssets {
    $cache = Join-Path $PSScriptRoot 'target/portable-driver-cache'
    New-Item -ItemType Directory -Path $cache -Force | Out-Null
    $installer = Get-PawnIoAsset $cache `
        'https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe' `
        'PawnIO_setup.exe' '1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032'
    $signature = Get-AuthenticodeSignature -LiteralPath $installer
    if ($signature.Status -ne 'Valid' -or
        $signature.SignerCertificate.GetNameInfo('SimpleName', $false) -ne 'namazso.eu') {
        throw 'Windows could not verify the official PawnIO installer signature.'
    }
    $modules = Get-PawnIoAsset $cache `
        'https://github.com/namazso/PawnIO.Modules/releases/download/0.2.12/release_0_2_12.zip' `
        'release_0_2_12.zip' '09698897ce19b92f1043a2e322cfcf0b1fe823e0b576971b178a65244fb0af9d'
    $source = Get-PawnIoAsset $cache `
        'https://codeload.github.com/namazso/PawnIO.Modules/zip/refs/tags/0.2.12' `
        'PawnIO.Modules-0.2.12-source.zip' '7ef5858098c1ff117319037401662182c3cc16d17cac900ede5370ed62fb64c6'

    $module = Join-Path $cache 'SmbusPIIX4.bin'
    $moduleHash = '91f9b4b1c39e3d399ce48477a89d8f6bd3e58a2241064a4daec3a1513dff56e5'
    if (-not (Test-Path -LiteralPath $module -PathType Leaf)) {
        $staged = Join-Path $cache ([guid]::NewGuid().ToString() + '.partial')
        try {
            $archive = [System.IO.Compression.ZipFile]::OpenRead($modules)
            try {
                $entries = @($archive.Entries | Where-Object Name -CEQ 'SmbusPIIX4.bin')
                if ($entries.Count -ne 1) {
                    throw 'The official module archive must have one SmbusPIIX4.bin entry.'
                }
                [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entries[0], $staged)
            } finally {
                $archive.Dispose()
            }
            Assert-PawnIoHash $staged $moduleHash
            Move-Item -LiteralPath $staged -Destination $module -Force
        } finally {
            if (Test-Path -LiteralPath $staged -PathType Leaf) {
                Remove-Item -LiteralPath $staged
            }
        }
    }
    Assert-PawnIoHash $module $moduleHash
    return @{ Installer = $installer; Module = $module; Source = $source }
}
