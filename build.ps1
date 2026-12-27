# SPDX-License-Identifier: AGPL-3.0-only
# Tracked entry point; local scripts/ is deliberately ignored.
$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'toolchain/windows/Initialize-Jdk.ps1')
& (Join-Path $PSScriptRoot 'toolchain/windows/Initialize-Gradle.ps1')
if (-not $env:ANDROID_HOME -and $env:ANDROID_SDK_ROOT) { $env:ANDROID_HOME = $env:ANDROID_SDK_ROOT }
& (Join-Path $PSScriptRoot 'toolchain/windows/gradle.ps1') @args
exit $LASTEXITCODE
