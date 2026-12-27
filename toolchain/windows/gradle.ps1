# Use the selected project Gradle without changing the user's global environment.
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Project-Environment.ps1')
$projectRoot = Get-ProjectRoot
$jdkHome = Get-ProjectJdkHome
$selectionPath = Join-Path $projectRoot 'build/toolchain/gradle-selection.json'
if (-not (Test-Path -LiteralPath $selectionPath)) {
    throw 'Run toolchain/windows/Initialize-Gradle.ps1 or build.ps1 first.'
}
$selection = Get-Content -LiteralPath $selectionPath -Raw | ConvertFrom-Json
$previousGradleHome = $env:GRADLE_USER_HOME
$previousJavaHome = $env:JAVA_HOME
$previousPath = $env:PATH
$releaseVariables = @('LINGCHUANG_RELEASE_STORE_FILE', 'LINGCHUANG_RELEASE_STORE_PASSWORD', 'LINGCHUANG_RELEASE_KEY_PASSWORD', 'LINGCHUANG_RELEASE_KEY_ALIAS')
$previousReleaseEnvironment = @{}
$password = $null
foreach ($name in $releaseVariables) { $previousReleaseEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
try {
    $privateRoot = Join-Path $projectRoot '.secrets/android-release'
    $passwordPath = Join-Path $privateRoot 'password.dpapi.clixml'
    $storePath = Join-Path $privateRoot 'LingChuang-release.p12'
    if (-not $env:LINGCHUANG_RELEASE_STORE_FILE -and (Test-Path -LiteralPath $passwordPath)) {
        if (-not (Test-Path -LiteralPath $storePath)) { throw 'The release keystore is missing; restore it from your private backup.' }
        $password = Import-Clixml -LiteralPath $passwordPath
        if ($password -isnot [Security.SecureString]) { throw 'Invalid encrypted signing password.' }
        $plainPassword = [Net.NetworkCredential]::new('', $password).Password
        $env:LINGCHUANG_RELEASE_STORE_FILE = $storePath
        $env:LINGCHUANG_RELEASE_STORE_PASSWORD = $plainPassword
        $env:LINGCHUANG_RELEASE_KEY_PASSWORD = $plainPassword
        $env:LINGCHUANG_RELEASE_KEY_ALIAS = 'Linghe'
    }
    $env:JAVA_HOME = $jdkHome
    $env:PATH = (Join-Path $jdkHome 'bin') + [IO.Path]::PathSeparator + $previousPath
    $env:GRADLE_USER_HOME = Join-Path $projectRoot 'build/cache/gradle-user-home'
    & (Join-Path $selection.selectedHome 'bin/gradle.bat') --project-dir $projectRoot --project-cache-dir (Join-Path $projectRoot 'build/cache/gradle-project') "-Dorg.gradle.java.home=$jdkHome" "-Porg.gradle.java.installations.paths=$jdkHome" "-Pkotlin.project.persistent.dir=$(Join-Path $projectRoot 'build/cache/kotlin')" @args
    exit $LASTEXITCODE
} finally {
    foreach ($name in $releaseVariables) { [Environment]::SetEnvironmentVariable($name, $previousReleaseEnvironment[$name], 'Process') }
    $plainPassword = $null
    if ($password -is [Security.SecureString]) { $password.Dispose() }
    $env:GRADLE_USER_HOME = $previousGradleHome
    $env:JAVA_HOME = $previousJavaHome
    $env:PATH = $previousPath
}
