[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Project-Environment.ps1')
$projectRoot = Get-ProjectRoot
$versions = Get-ProjectVersions
$downloadRoot = Join-Path $projectRoot 'build/downloads/jdk'
$installRoot = Join-Path $projectRoot 'build/toolchain/jdk'
$jdkHome = Join-Path $installRoot $versions.jdk.directoryName
$archivePath = Join-Path $downloadRoot $versions.jdk.archiveName
$partialPath = "$archivePath.part"
$stagingPath = Join-Path $projectRoot 'build/staging/jdk'
New-Item -ItemType Directory -Force -Path $downloadRoot, $installRoot | Out-Null

if (-not (Test-Path -LiteralPath (Join-Path $jdkHome 'release'))) {
    Remove-ProjectBuildPath $partialPath
    Remove-ProjectBuildPath $stagingPath
    if (-not (Test-Path -LiteralPath $archivePath)) {
        Write-Host "Downloading pinned $($versions.jdk.distribution) $($versions.jdk.runtimeVersion)..."
        try {
            & curl.exe --fail --location --silent --show-error --connect-timeout 15 --max-time 300 --output $partialPath $versions.jdk.distributionUrl
            if ($LASTEXITCODE -ne 0) { throw "OpenJDK download failed with curl exit code $LASTEXITCODE. No Oracle fallback is configured." }
            if ((Get-FileHash -LiteralPath $partialPath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $versions.jdk.distributionSha256) {
                throw 'OpenJDK archive checksum mismatch.'
            }
            Move-Item -LiteralPath $partialPath -Destination $archivePath
        } finally {
            Remove-ProjectBuildPath $partialPath
        }
    }
    if ((Get-FileHash -LiteralPath $archivePath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $versions.jdk.distributionSha256) {
        Remove-ProjectBuildPath $archivePath
        throw 'Cached OpenJDK archive failed checksum validation and was removed.'
    }
    try {
        New-Item -ItemType Directory -Force -Path $stagingPath | Out-Null
        Expand-Archive -LiteralPath $archivePath -DestinationPath $stagingPath
        $stagedHome = Join-Path $stagingPath $versions.jdk.directoryName
        if (-not (Test-Path -LiteralPath (Join-Path $stagedHome 'bin/javac.exe'))) {
            throw 'Downloaded archive does not contain the pinned JDK directory.'
        }
        if (Test-Path -LiteralPath $jdkHome) { Remove-ProjectBuildPath $jdkHome }
        Move-Item -LiteralPath $stagedHome -Destination $jdkHome
    } finally {
        Remove-ProjectBuildPath $stagingPath
    }
}

$verifiedHome = Get-ProjectJdkHome
& (Join-Path $verifiedHome 'bin/java.exe') -version
if ($LASTEXITCODE -ne 0) { throw 'Pinned OpenJDK could not start.' }
& (Join-Path $verifiedHome 'bin/javac.exe') -version
if ($LASTEXITCODE -ne 0) { throw 'Pinned OpenJDK javac could not start.' }
Write-Host "Pinned OpenJDK is ready: $verifiedHome"
