# SPDX-License-Identifier: AGPL-3.0-only
[CmdletBinding()]
param(
    [string] $AndroidSdk = $env:ANDROID_HOME,
    [ValidatePattern('^[a-z0-9-]+$')][string] $ReportPrefix = 'android'
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Project-Environment.ps1')
if (-not $AndroidSdk) { $AndroidSdk = $env:ANDROID_SDK_ROOT }
if (-not $AndroidSdk) { throw 'Set ANDROID_HOME or pass -AndroidSdk.' }
$projectRoot = Get-ProjectRoot
$versions = Get-ProjectVersions
$buildTools = Join-Path $AndroidSdk "build-tools/$($versions.androidSdk.buildTools)"
$readelf = Join-Path $AndroidSdk "ndk/$($versions.androidNdk)/toolchains/llvm/prebuilt/windows-x86_64/bin/llvm-readelf.exe"
$reports = Join-Path $projectRoot 'build/reports'
New-Item -ItemType Directory -Force -Path $reports | Out-Null
Add-Type -AssemblyName System.IO.Compression.FileSystem
$previousJava = $env:JAVA_HOME
try {
    $env:JAVA_HOME = Get-ProjectJdkHome
    $artifacts = @()
    foreach ($variant in @('debug','release')) {
        $apk = (Resolve-Path (Join-Path $projectRoot "build/modules/app/outputs/apk/$variant/app-$variant.apk")).Path
        # Release explicitly checks all three schemes. Debug retains its original
        # configuration and is checked at the actual application minSdk (26).
        $verifyApi = if ($variant -eq 'release') { 21 } else { 26 }
        $signing = @(& (Join-Path $buildTools 'apksigner.bat') verify --min-sdk-version $verifyApi --verbose --print-certs $apk)
        if ($LASTEXITCODE -ne 0) { throw "APK signing failed: $variant" }
        $signing | Set-Content (Join-Path $reports "$ReportPrefix-signing-$variant.txt")
        if ($variant -eq 'release') {
            foreach ($scheme in 1..3) {
                if (-not ($signing -match "Verified using v$scheme scheme.*true")) { throw "Missing release v$scheme signature" }
            }
        }
        & (Join-Path $buildTools 'zipalign.exe') -c -P 16 4 $apk
        if ($LASTEXITCODE -ne 0) { throw "ZIP alignment failed: $variant" }
        $nativeDirectory = Join-Path $projectRoot ("build/checks/final-native-$variant-" + [Guid]::NewGuid().ToString('N'))
        New-Item -ItemType Directory -Force -Path $nativeDirectory | Out-Null
        $archive = [IO.Compression.ZipFile]::OpenRead($apk)
        $native = @()
        try {
            foreach ($entry in $archive.Entries) {
                if ($entry.FullName -notmatch '^lib/arm64-v8a/[^/]+\.so$') { continue }
                $library = Join-Path $nativeDirectory $entry.Name
                # Copy bytes only: Unix ZIP mode bits must not become Windows
                # EFS attributes when materializing Android libraries.
                $inputStream = $entry.Open()
                try {
                    $outputStream = [IO.File]::Create($library)
                    try { $inputStream.CopyTo($outputStream) } finally { $outputStream.Dispose() }
                } finally { $inputStream.Dispose() }
                $headers = @(& $readelf -lW $library)
                if ($LASTEXITCODE -ne 0) { throw 'ELF inspection failed.' }
                $loads = @($headers | Where-Object { $_ -match '^\s*LOAD\s' })
                if ($loads.Count -eq 0 -or @($loads | Where-Object { $_ -notmatch '\s0x4000\s*$' }).Count -gt 0) { throw "ELF alignment failed: $library" }
                $native += [ordered]@{ name = $entry.Name; loadSegments = $loads.Count; alignment = '0x4000' }
            }
        } finally { $archive.Dispose() }
        if ($native.Count -ne 3) { throw "Unexpected ARM64 library count: $variant" }
        $badging = @(& (Join-Path $buildTools 'aapt2.exe') dump badging $apk)
        if ($LASTEXITCODE -ne 0) { throw 'Manifest inspection failed.' }
        $artifacts += [ordered]@{
            variant = $variant; path = [IO.Path]::GetRelativePath($projectRoot, $apk)
            sha256 = (Get-FileHash -LiteralPath $apk -Algorithm SHA256).Hash
            bytes = (Get-Item -LiteralPath $apk).Length; manifest = $badging[0]
            zip16KiBAligned = $true; native = $native
            signing = @($signing | Where-Object { $_ -match 'Verified using|certificate SHA-256' })
        }
    }
    ConvertTo-Json -InputObject @($artifacts) -Depth 6 | Set-Content (Join-Path $reports "$ReportPrefix-artifacts.json")
    Write-Host "Signed debug/release APKs and ARM64 16 KiB static alignment passed. Reports: $reports"
} finally { $env:JAVA_HOME = $previousJava }
