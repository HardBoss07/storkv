# Install the StorKV binaries from a GitHub release.
$ErrorActionPreference = 'Stop'

$Repo = 'HardBoss07/storkv'
$Binaries = @('storkvd.exe', 'storkvctl.exe', 'storkv-top.exe')
$InstallDir = if ($env:STORKV_INSTALL_DIR) {
    $env:STORKV_INSTALL_DIR
} else {
    Join-Path $env:LOCALAPPDATA 'StorKV\bin'
}

function Resolve-StorkvVersion {
    if ($env:STORKV_VERSION) {
        return $env:STORKV_VERSION.TrimStart('v')
    }
    $api = "https://api.github.com/repos/$Repo/releases/latest"
    try {
        $release = Invoke-RestMethod -Uri $api -UseBasicParsing
    } catch {
        throw 'No published release found. Set STORKV_VERSION to install a specific version.'
    }
    if (-not $release.tag_name) {
        throw 'No published release found. Set STORKV_VERSION to install a specific version.'
    }
    return $release.tag_name.TrimStart('v')
}

function Resolve-StorkvTarget {
    $arch = $env:PROCESSOR_ARCHITECTURE
    if ($env:PROCESSOR_ARCHITEW6432) {
        $arch = $env:PROCESSOR_ARCHITEW6432
    }
    switch ($arch.ToUpperInvariant()) {
        'AMD64' { return 'x86_64-pc-windows-msvc' }
        'X64' { return 'x86_64-pc-windows-msvc' }
        'ARM64' { return 'aarch64-pc-windows-msvc' }
        default { throw "Unsupported Windows architecture: $arch" }
    }
}

$Version = Resolve-StorkvVersion
$Target = Resolve-StorkvTarget
$Archive = "storkv-$Version-$Target.zip"
$BaseUrl = "https://github.com/$Repo/releases/download/v$Version"
$TempDir = Join-Path ([System.IO.Path]::GetTempPath()) ("storkv-" + [guid]::NewGuid())

try {
    New-Item -ItemType Directory -Force -Path $TempDir | Out-Null
    $ArchivePath = Join-Path $TempDir $Archive
    $SumsPath = Join-Path $TempDir 'SHA256SUMS.txt'

    Write-Host "Downloading StorKV $Version for $Target"
    Invoke-WebRequest -Uri "$BaseUrl/$Archive" -OutFile $ArchivePath -UseBasicParsing
    Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS.txt" -OutFile $SumsPath -UseBasicParsing

    $line = Get-Content $SumsPath | Where-Object { $_ -match [regex]::Escape($Archive) } | Select-Object -First 1
    if (-not $line) {
        throw "Checksum for $Archive is missing."
    }
    $expected = ($line -split '\s+')[0]
    $actual = (Get-FileHash -Algorithm SHA256 -Path $ArchivePath).Hash
    if (-not [string]::Equals($expected, $actual, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "Checksum verification failed for $Archive."
    }

    Expand-Archive -Path $ArchivePath -DestinationPath $TempDir -Force
    $Stage = Join-Path $TempDir "storkv-$Version-$Target"
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    foreach ($binary in $Binaries) {
        Copy-Item -Path (Join-Path $Stage $binary) -Destination (Join-Path $InstallDir $binary) -Force
    }

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $entries = @($userPath -split ';' | Where-Object { $_ })
    if (-not ($entries -contains $InstallDir)) {
        $updated = (@($entries) + $InstallDir) -join ';'
        [Environment]::SetEnvironmentVariable('Path', $updated, 'User')
    }

    Write-Host "Installed StorKV $Version into $InstallDir"
    Write-Host 'Open a new terminal so that the updated PATH takes effect.'
} finally {
    Remove-Item -Recurse -Force -Path $TempDir -ErrorAction SilentlyContinue
}
