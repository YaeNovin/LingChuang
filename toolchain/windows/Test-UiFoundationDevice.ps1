# SPDX-License-Identifier: AGPL-3.0-only
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Serial)

$ErrorActionPreference = 'Stop'
if ($Serial -match '^emulator-' -or $Serial -notmatch '^[A-Za-z0-9_.:-]+$') { throw 'Select an explicit physical device serial.' }
. (Join-Path $PSScriptRoot 'Project-Environment.ps1')
$projectPath = Get-ProjectRoot
$reportPath = Join-Path $projectPath 'build/reports/ui-foundation-device'
$packageName = 'io.github.yeanovin.lingchuang.prototype'
$runner = "$packageName.test/androidx.test.runner.AndroidJUnitRunner"
$testClasses = "$packageName.UiFoundationAvdTest,$packageName.UiFoundationLayoutDeviceTest"
function Invoke-Device {
    & adb -s $Serial @args
    if ($LASTEXITCODE -ne 0) { throw "ADB command failed for the selected device: $Serial" }
}
New-Item -ItemType Directory -Force -Path $reportPath | Out-Null
if ((Invoke-Device get-state).Trim() -ne 'device') { throw 'Device is not connected and authorized.' }
$originalFont = (Invoke-Device shell settings get system font_scale).Trim()
$originalDensity = (Invoke-Device shell wm density) -join "`n"
$environment = [ordered]@{
    timestamp = (Get-Date -Format o)
    model = (Invoke-Device shell getprop ro.product.model).Trim()
    api = (Invoke-Device shell getprop ro.build.version.sdk).Trim()
    size = ((Invoke-Device shell wm size) -join "`n")
    density = $originalDensity
    systemFontScale = $originalFont
}
foreach ($artifact in @('debug/ui-prototype-debug.apk','androidTest/debug/ui-prototype-debug-androidTest.apk')) {
    $path = Join-Path $projectPath "build/modules/ui-prototype/outputs/apk/$artifact"
    if (-not (Test-Path -LiteralPath $path)) { throw 'Build the UI prototype and its test APK first.' }
    Invoke-Device install -r $path
}
Invoke-Device shell am force-stop $packageName
$logPath = Join-Path $reportPath 'instrumentation.txt'
Invoke-Device shell am instrument -w -r -e class $testClasses $runner | Tee-Object -FilePath $logPath
$testOutput = [IO.File]::ReadAllText($logPath)
$passed = $testOutput -match 'OK \(10 tests\)' -and $testOutput -notmatch 'FAILURES!!!|INSTRUMENTATION_FAILED|Process crashed'
$environment.result = if ($passed) { 'passed' } else { 'failed' }
$environment | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $reportPath 'environment.json') -Encoding utf8
& adb -s $Serial pull "/sdcard/Android/data/$packageName/files/." $reportPath
if ($LASTEXITCODE -ne 0) { Write-Warning 'No prototype screenshots were available; inspect the saved instrumentation log.' }
if ((Invoke-Device shell settings get system font_scale).Trim() -ne $originalFont -or ((Invoke-Device shell wm density) -join "`n") -ne $originalDensity) { throw 'Device display settings changed unexpectedly.' }
Invoke-Device shell am start -W -n "$packageName/.PrototypeActivity"
if (-not $passed) { throw "Device prototype validation failed: $logPath" }
Write-Host "Physical device UI verification complete: $reportPath"
