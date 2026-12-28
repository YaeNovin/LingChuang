# SPDX-License-Identifier: AGPL-3.0-only
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Project-Environment.ps1')
$projectRoot = Get-ProjectRoot
$jdk = Get-ProjectJdkHome
$selection = Get-Content (Join-Path $projectRoot 'build/toolchain/gradle-selection.json') -Raw | ConvertFrom-Json
$probe = Join-Path $projectRoot ('build/checks/source-checkout-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $probe | Out-Null
Set-Content (Join-Path $probe '.lingchuang-checkout-probe') -Value $projectRoot
# Source-only copy: no .git, scripts, build outputs, local properties or secrets.
$files = & git -C $projectRoot ls-files --cached --others --exclude-standard
if ($LASTEXITCODE -ne 0) { throw 'Source inventory failed.' }
$count = 0
foreach ($relative in @($files | Sort-Object -Unique)) {
    if ($relative -match '^(build|scripts|\.git|\.secrets)/' -or $relative -match '\.(apk|aab|p12|jks|keystore|clixml|so|dll|db)$') { continue }
    $source = Join-Path $projectRoot $relative
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) { continue }
    $destination = Join-Path $probe $relative
    New-Item -ItemType Directory -Force -Path (Split-Path $destination -Parent) | Out-Null
    Copy-Item -LiteralPath $source -Destination $destination
    $count++
}
$previousJava = $env:JAVA_HOME
$previousGradle = $env:GRADLE_USER_HOME
$previousPath = $env:PATH
try {
    $env:JAVA_HOME = $jdk
    $env:PATH = (Join-Path $jdk 'bin') + [IO.Path]::PathSeparator + $previousPath
    # Sharing downloaded dependency artifacts is allowed; all native/module/
    # generated outputs in the source checkout start empty and are built afresh.
    $env:GRADLE_USER_HOME = Join-Path $projectRoot 'build/cache/gradle-user-home'
    $log = Join-Path $projectRoot 'build/reports/source-checkout-build.log'
    & (Join-Path $selection.selectedHome 'bin/gradle.bat') --project-dir $probe --project-cache-dir (Join-Path $probe 'build/cache/gradle-project') "-Dorg.gradle.java.home=$jdk" "-Porg.gradle.java.installations.paths=$jdk" "-Pkotlin.project.persistent.dir=$(Join-Path $probe 'build/cache/kotlin')" :app:assembleDebug :app:assembleRelease :app:testDebugUnitTest :app:assembleDebugAndroidTest :app-toolchain:run --offline --no-daemon --max-workers 2 --console plain 2>&1 | Tee-Object -FilePath $log
    if ($LASTEXITCODE -ne 0) { throw "Source-only checkout build failed (exit $LASTEXITCODE). See $log" }
    [ordered]@{ sourceFiles = $count; checkout = $probe; generatedOutputsInitiallyAbsent = $true; localScriptsCopied = $false; offline = $true; debug = $true; release = $true; hostFfiAcceptance = $true } | ConvertTo-Json | Set-Content (Join-Path $projectRoot 'build/reports/source-checkout-validation.json')
} finally { $env:JAVA_HOME = $previousJava; $env:GRADLE_USER_HOME = $previousGradle; $env:PATH = $previousPath }
