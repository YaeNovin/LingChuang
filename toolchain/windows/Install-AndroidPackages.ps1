# SPDX-License-Identifier: AGPL-3.0-only
[CmdletBinding()]
param([string] $SdkRoot)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Project-Environment.ps1')
$versions = Get-ProjectVersions
if (-not $SdkRoot) { $SdkRoot = $env:ANDROID_HOME }
if (-not $SdkRoot) { $SdkRoot = $env:ANDROID_SDK_ROOT }
if (-not $SdkRoot -or -not (Test-Path -LiteralPath $SdkRoot)) {
    throw 'Android SDK is missing. Initialize command-line tools first (CI uses android-actions/setup-android).'
}
$SdkRoot = [IO.Path]::GetFullPath($SdkRoot)
$packages = @(
    @{ Path = "platforms/android-$($versions.androidSdk.compileSdk)/android.jar"; Cli = "platforms/android-$($versions.androidSdk.compileSdk)" },
    @{ Path = "ndk/$($versions.androidNdk)/source.properties"; Cli = "ndk/$($versions.androidNdk)" },
    @{ Path = "build-tools/$($versions.androidSdk.buildTools)/aapt2.exe"; Cli = "build-tools/$($versions.androidSdk.buildTools)" },
    @{ Path = 'platform-tools/adb.exe'; Cli = 'platform-tools' }
)
$modernCli = Join-Path $SdkRoot 'cmdline-tools/latest/bin/android.exe'
$sdkmanager = $null
if (-not (Test-Path -LiteralPath $modernCli)) {
    $command = Get-Command sdkmanager.bat, sdkmanager -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($command) { $sdkmanager = $command.Source }
    if (-not $sdkmanager) {
        $toolsDirectory = Join-Path $SdkRoot 'cmdline-tools'
        if (Test-Path -LiteralPath $toolsDirectory) {
            $sdkmanager = Get-ChildItem -LiteralPath $toolsDirectory -Directory | Sort-Object Name -Descending |
                ForEach-Object { Join-Path $_.FullName 'bin/sdkmanager.bat' } |
                Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
        }
    }
}
$previousJavaHome = $env:JAVA_HOME
$previousPath = $env:PATH
try {
    $env:JAVA_HOME = Get-ProjectJdkHome
    $env:PATH = (Join-Path $env:JAVA_HOME 'bin') + [IO.Path]::PathSeparator + $previousPath
foreach ($package in $packages) {
    if (Test-Path -LiteralPath (Join-Path $SdkRoot $package.Path)) { continue }
    if (Test-Path -LiteralPath $modernCli) {
        & $modernCli "--sdk=$SdkRoot" sdk install $package.Cli
    } elseif ($sdkmanager) {
        & $sdkmanager "--sdk_root=$SdkRoot" ($package.Cli.Replace('/', ';'))
    } else {
        throw 'Neither android.exe nor sdkmanager.bat is available. Install Android command-line tools before build packages.'
    }
    if ($LASTEXITCODE -ne 0) { throw "Android package installation failed: $($package.Cli) (exit $LASTEXITCODE)" }
    if (-not (Test-Path -LiteralPath (Join-Path $SdkRoot $package.Path))) {
        throw "Installer did not produce the required file: $($package.Path)"
    }
}
Write-Host "Android SDK packages verified in $SdkRoot"
} finally {
    $env:JAVA_HOME = $previousJavaHome
    $env:PATH = $previousPath
}
exit 0
