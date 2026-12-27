[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Project-Environment.ps1')
$projectRoot = Get-ProjectRoot
$versions = Get-Content -LiteralPath (Join-Path $projectRoot 'toolchain/versions.json') -Raw | ConvertFrom-Json
$toolingRoot = Join-Path $projectRoot 'build/toolchain'
$downloadsRoot = Join-Path $projectRoot 'build/downloads/gradle'
$installRoot = Join-Path $toolingRoot 'gradle'
$preferredVersion = $versions.gradle.preferredVersion
$preferredHome = Join-Path $installRoot "gradle-$preferredVersion"
$partialZip = Join-Path $downloadsRoot "gradle-$preferredVersion-bin.zip.part"
$completeZip = Join-Path $downloadsRoot "gradle-$preferredVersion-bin.zip"
$stagingRoot = Join-Path $projectRoot "build/staging/gradle/gradle-$preferredVersion"
$downloadErrorLog = Join-Path $downloadsRoot "gradle-$preferredVersion-download.log"
$selectionPath = Join-Path $toolingRoot 'gradle-selection.json'

function Remove-OwnedPath([string] $LiteralPath) {
    Remove-ProjectBuildPath $LiteralPath
}

New-Item -ItemType Directory -Force -Path $downloadsRoot, $installRoot | Out-Null
$fallbackUsed = $false
$failureReason = $null

if (-not (Test-Path -LiteralPath (Join-Path $preferredHome 'bin/gradle.bat'))) {
    Remove-OwnedPath $partialZip
    Remove-OwnedPath $stagingRoot
    if (-not (Test-Path -LiteralPath $completeZip)) {
        Write-Host "Downloading Gradle $preferredVersion from the official distribution service..."
        $httpCode = & curl.exe --fail --location --silent --show-error --connect-timeout 15 --max-time 180 --output $partialZip --stderr $downloadErrorLog --write-out '%{http_code}' $versions.gradle.distributionUrl
        $downloadExitCode = $LASTEXITCODE
        if ($downloadExitCode -ne 0) {
            Remove-OwnedPath $partialZip
            Remove-OwnedPath $stagingRoot
            $downloadMessage = if (Test-Path -LiteralPath $downloadErrorLog) { (Get-Content -LiteralPath $downloadErrorLog -Raw).Trim() } else { 'No diagnostic output' }
            $networkCodes = @(5, 6, 7, 18, 28, 35, 52, 55, 56, 60, 92)
            $httpAccessFailure = $downloadExitCode -eq 22 -and ([int]$httpCode -in @(403, 408, 429) -or [int]$httpCode -ge 500)
            if ($downloadExitCode -notin $networkCodes -and -not $httpAccessFailure) {
                throw "Gradle download failed without a recognized network cause (curl=$downloadExitCode, HTTP=$httpCode): $downloadMessage"
            }
            $failureReason = "curl=$downloadExitCode; HTTP=$httpCode; $downloadMessage"
            $fallbackUsed = $true
            Write-Warning "Gradle download failed due to network access. Partial files removed. Using the configured local fallback. $failureReason"
        } else {
            $actualHash = (Get-FileHash -LiteralPath $partialZip -Algorithm SHA256).Hash.ToLowerInvariant()
            if ($actualHash -ne $versions.gradle.distributionSha256) {
                Remove-OwnedPath $partialZip
                throw 'Gradle checksum mismatch. The untrusted download was removed; fallback is reserved for network failures.'
            }
            Move-Item -LiteralPath $partialZip -Destination $completeZip
        }
    }

    if (-not $fallbackUsed) {
        if ((Get-FileHash -LiteralPath $completeZip -Algorithm SHA256).Hash.ToLowerInvariant() -ne $versions.gradle.distributionSha256) {
            Remove-OwnedPath $completeZip
            throw 'Cached Gradle ZIP failed checksum verification and was removed.'
        }
        try {
            New-Item -ItemType Directory -Force -Path $stagingRoot | Out-Null
            Expand-Archive -LiteralPath $completeZip -DestinationPath $stagingRoot
            $stagedHome = Join-Path $stagingRoot "gradle-$preferredVersion"
            if (-not (Test-Path -LiteralPath (Join-Path $stagedHome 'bin/gradle.bat'))) {
                throw 'The Gradle distribution does not contain the expected executable.'
            }
            if (Test-Path -LiteralPath $preferredHome) { Remove-OwnedPath $preferredHome }
            Move-Item -LiteralPath $stagedHome -Destination $preferredHome
        } finally {
            Remove-OwnedPath $stagingRoot
        }
    }
}

$selectedHome = if ($fallbackUsed) { $versions.gradle.fallbackHome } else { $preferredHome }
$selectedVersion = if ($fallbackUsed) { $versions.gradle.fallbackVersion } else { $preferredVersion }
if (-not (Test-Path -LiteralPath (Join-Path $selectedHome 'bin/gradle.bat'))) {
    throw "Selected Gradle executable is missing: $selectedHome"
}
[ordered]@{
    preferredVersion = $preferredVersion
    selectedVersion = $selectedVersion
    selectedHome = $selectedHome
    fallbackUsed = $fallbackUsed
    failureReason = $failureReason
    partialDownloadRemoved = -not (Test-Path -LiteralPath $partialZip)
} | ConvertTo-Json | Set-Content -LiteralPath $selectionPath -Encoding utf8
Get-Content -LiteralPath $selectionPath
