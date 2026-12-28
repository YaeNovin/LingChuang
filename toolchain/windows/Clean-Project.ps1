# SPDX-License-Identifier: AGPL-3.0-only
[CmdletBinding()]
param([switch] $Apply)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Project-Environment.ps1')
$projectRoot = [IO.Path]::GetFullPath((Get-ProjectRoot))
$buildRoot = Join-Path $projectRoot 'build'
$candidates = [Collections.Generic.List[string]]::new()
foreach ($relative in @(
    'build/environment-check','build/git-sha1-bootstrap','build/dependencies',
    'build/tests','build/staging','build/github-source-publish','build/security-ci-publish',
    'build/rust/debug/incremental','build/rust/release/incremental','scripts'
)) { $candidates.Add((Join-Path $projectRoot $relative)) }
foreach ($entry in @(Get-ChildItem -LiteralPath $buildRoot -File -ErrorAction SilentlyContinue)) {
    if ($entry.Extension -in @('.py','.ps1','.cjs','.md')) { $candidates.Add($entry.FullName) }
}
$checks = Join-Path $buildRoot 'checks'
foreach ($entry in @(Get-ChildItem -LiteralPath $checks -Directory -ErrorAction SilentlyContinue)) {
    if ($entry.Name -match '^(native($|-)|final-native-|signing-acl-probe|sdk-installer-contract)' -or
        ($entry.Name -like 'source-checkout-*' -and (Test-Path -LiteralPath (Join-Path $entry.FullName '.lingchuang-checkout-probe')))) {
        $candidates.Add($entry.FullName)
    }
}
foreach ($entry in @(Get-ChildItem -LiteralPath (Join-Path $buildRoot 'rust/aarch64-linux-android') -Directory -ErrorAction SilentlyContinue)) {
    $candidates.Add((Join-Path $entry.FullName 'incremental'))
}
# Archives duplicate already installed, pinned tools. Do not remove tools or
# the Maven/Cargo dependency caches needed for ordinary offline rebuilds.
$jdk = Get-ProjectJdkHome
$selectionPath = Join-Path $buildRoot 'toolchain/gradle-selection.json'
if (Test-Path -LiteralPath $selectionPath) {
    $selection = Get-Content $selectionPath -Raw | ConvertFrom-Json
    if ((Test-Path -LiteralPath (Join-Path $jdk 'bin/java.exe')) -and
        (Test-Path -LiteralPath (Join-Path $selection.selectedHome 'bin/gradle.bat'))) {
        $candidates.Add((Join-Path $buildRoot 'downloads'))
    }
}
$candidates.Add((Join-Path $buildRoot 'modules/app/outputs/apk/release/app-release-unsigned.apk'))
$report = @()
foreach ($candidate in @($candidates | Sort-Object -Unique)) {
    $absolute = [IO.Path]::GetFullPath($candidate)
    $allowedBuild = $buildRoot.TrimEnd('\','/') + [IO.Path]::DirectorySeparatorChar
    $allowedScripts = Join-Path $projectRoot 'scripts'
    if (-not ($absolute.StartsWith($allowedBuild,[StringComparison]::OrdinalIgnoreCase) -or $absolute -eq $allowedScripts)) { throw "Cleanup target outside allowed roots: $absolute" }
    if (-not (Test-Path -LiteralPath $absolute)) { continue }
    $item = Get-Item -LiteralPath $absolute -Force
    $items = if ($item.PSIsContainer) { @(Get-ChildItem -LiteralPath $absolute -Recurse -Force) } else { @($item) }
    if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or ($items | Where-Object { $_.Attributes -band [IO.FileAttributes]::ReparsePoint })) { throw "Refusing to recurse through a filesystem link: $absolute" }
    [long]$bytes = 0
    foreach ($file in $items) { if (-not $file.PSIsContainer) { $bytes += $file.Length } }
    if ($Apply) { Remove-Item -LiteralPath $absolute -Recurse -Force }
    $report += [ordered]@{ path = [IO.Path]::GetRelativePath($projectRoot,$absolute); bytes = [long]$bytes; removed = [bool]$Apply }
}
$reportPath = Join-Path $buildRoot 'reports/cleanup.json'
New-Item -ItemType Directory -Force -Path (Split-Path $reportPath -Parent) | Out-Null
ConvertTo-Json -InputObject @($report) -Depth 4 | Set-Content $reportPath
[long]$sum = 0
foreach ($target in $report) { $sum += $target.bytes }
Write-Host ("{0} cleanup targets; {1:N2} GiB; applied={2}" -f $report.Count, ($sum / 1GB), [bool]$Apply)
Write-Host "Report: $reportPath"
