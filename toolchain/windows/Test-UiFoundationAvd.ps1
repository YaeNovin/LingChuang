# SPDX-License-Identifier: AGPL-3.0-only
[CmdletBinding()]
param([string]$Serial = 'emulator-5580')

$ErrorActionPreference = 'Stop'
if ($Serial -notmatch '^emulator-[0-9]+$') { throw 'This design validation entry accepts emulator serials only.' }
. (Join-Path $PSScriptRoot 'Project-Environment.ps1')
$projectPath = Get-ProjectRoot
$reportPath = Join-Path $projectPath 'build/reports/ui-foundation'
$packageName = 'io.github.yeanovin.lingchuang.prototype'
$testClass = "$packageName.UiFoundationAvdTest"
$runner = "$packageName.test/androidx.test.runner.AndroidJUnitRunner"
$apkPath = Join-Path $projectPath 'build/modules/ui-prototype/outputs/apk/debug/ui-prototype-debug.apk'
$testApkPath = Join-Path $projectPath 'build/modules/ui-prototype/outputs/apk/androidTest/debug/ui-prototype-debug-androidTest.apk'
foreach ($artifact in @($apkPath, $testApkPath)) { if (-not (Test-Path -LiteralPath $artifact)) { throw "Build the prototype first: $artifact" } }
New-Item -ItemType Directory -Force -Path $reportPath | Out-Null
function Invoke-Avd {
    & adb -s $Serial @args
    if ($LASTEXITCODE -ne 0) { throw "ADB command failed for $Serial" }
}
if ((Invoke-Avd shell getprop sys.boot_completed).Trim() -ne '1') { throw 'AVD has not completed boot.' }
$originalFont = (Invoke-Avd shell settings get system font_scale).Trim()
$originalDensity = Invoke-Avd shell wm density
$densityOverride = [regex]::Match(($originalDensity -join "`n"), 'Override density: ([0-9]+)')
$measurements = [ordered]@{
    timestamp = (Get-Date -Format o)
    serial = $Serial
    size = ((Invoke-Avd shell wm size) -join "`n")
    initialDensity = ($originalDensity -join "`n")
    api = (Invoke-Avd shell getprop ro.build.version.sdk).Trim()
    abi = (Invoke-Avd shell getprop ro.product.cpu.abi).Trim()
    suites = @()
}
try {
    Invoke-Avd install -r $apkPath
    Invoke-Avd install -r $testApkPath
    foreach ($configuration in @(
        @{ Name = 'reference-100'; Density = 560; Font = '1.0' },
        @{ Name = 'reference-200'; Density = 560; Font = '2.0' },
        @{ Name = 'narrow-320-200'; Density = 630; Font = '2.0' }
    )) {
        Write-Host "Checking $($configuration.Name)..."
        Invoke-Avd shell wm density $configuration.Density
        Invoke-Avd shell settings put system font_scale $configuration.Font
        Invoke-Avd shell am force-stop $packageName
        $logPath = Join-Path $reportPath "$($configuration.Name).txt"
        Invoke-Avd shell am instrument -w -r -e class $testClass $runner | Tee-Object -FilePath $logPath
        $result = [IO.File]::ReadAllText($logPath)
        if ($result -notmatch 'OK \(7 tests\)' -or $result -match 'FAILURES!!!|INSTRUMENTATION_FAILED|Process crashed') { throw "Prototype validation failed: $logPath" }
        $screenshots = Join-Path $reportPath $configuration.Name
        New-Item -ItemType Directory -Force -Path $screenshots | Out-Null
        Invoke-Avd pull "/sdcard/Android/data/$packageName/files/." $screenshots
        $measurements.suites += [ordered]@{ name = $configuration.Name; density = $configuration.Density; fontScale = $configuration.Font; tests = 7; result = 'passed' }
    }
} finally {
    if ($originalFont -eq 'null') { Invoke-Avd shell settings delete system font_scale }
    else { Invoke-Avd shell settings put system font_scale $originalFont }
    if ($densityOverride.Success) { Invoke-Avd shell wm density $densityOverride.Groups[1].Value }
    else { Invoke-Avd shell wm density reset }
    $measurements | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $reportPath 'avd-environment.json') -Encoding utf8
}
Invoke-Avd shell am start -W -n "$packageName/.PrototypeActivity"
Write-Host "Prototype verification complete: $reportPath"
