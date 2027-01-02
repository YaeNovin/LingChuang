# SPDX-License-Identifier: AGPL-3.0-only
[CmdletBinding()]
param([Parameter(Mandatory)][string]$AvdRoot, [switch]$Apply)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Project-Environment.ps1')
$projectPath = [IO.Path]::GetFullPath((Get-ProjectRoot))
$buildPath = Join-Path $projectPath 'build'
$avdPath = [IO.Path]::GetFullPath($AvdRoot)
$downloadPath = Join-Path $avdPath 'downloads'
$candidates = [Collections.Generic.List[object]]::new()
foreach ($relative in @(
    'avd-repository.xml', 'reports/ui-foundation/initial.png', 'reports/ui-foundation/initial-ui.xml',
    'modules/ui-prototype/tmp', 'modules/ui-prototype/intermediates',
    'rust/debug/incremental', 'rust/release/incremental', 'rust/aarch64-linux-android/release/incremental'
)) { $candidates.Add(@{ Path = (Join-Path $buildPath $relative); Root = $buildPath }) }
$imagePath = Join-Path $avdPath 'sdk/system-images/android-36/google_apis/x86_64'
$imageVersion = (Get-ProjectVersions).androidAvd
$imageComplete = $true
foreach ($required in @('system.img','vendor.img','ramdisk.img','kernel-ranchu','source.properties')) {
    if (-not (Test-Path -LiteralPath (Join-Path $imagePath $required))) { $imageComplete = $false }
}
if ($imageComplete) {
    $properties = [IO.File]::ReadAllText((Join-Path $imagePath 'source.properties'))
    $imageComplete = $properties -match '(?m)^Pkg.Revision=7\s*$' -and $properties -match '(?m)^AndroidVersion.ApiLevel=36\s*$'
}
if ($imageComplete) {
    foreach ($relative in @($imageVersion.archiveName, "$($imageVersion.archiveName).part", 'google-apis-repository.xml')) {
        $candidates.Add(@{ Path = (Join-Path $downloadPath $relative); Root = $downloadPath })
    }
    $stagingPath = Join-Path $downloadPath 'image-staging'
    if ((Test-Path -LiteralPath $stagingPath) -and -not (Get-ChildItem -LiteralPath $stagingPath -Force | Select-Object -First 1)) {
        $candidates.Add(@{ Path = $stagingPath; Root = $downloadPath })
    }
    foreach ($temporary in @(Get-ChildItem -LiteralPath $downloadPath -Directory -Filter 'jna-*' -ErrorAction SilentlyContinue)) {
        $candidates.Add(@{ Path = $temporary.FullName; Root = $downloadPath })
    }
}
$report = @()
foreach ($candidate in $candidates) {
    $absolute = [IO.Path]::GetFullPath($candidate.Path)
    $root = [IO.Path]::GetFullPath($candidate.Root).TrimEnd('\','/') + [IO.Path]::DirectorySeparatorChar
    if (-not $absolute.StartsWith($root, [StringComparison]::OrdinalIgnoreCase)) { throw "Cleanup target escaped its root: $absolute" }
    if (-not (Test-Path -LiteralPath $absolute)) { continue }
    $item = Get-Item -LiteralPath $absolute -Force
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Filesystem link is not a cleanup target: $absolute" }
    [long]$bytes = 0
    if ($item.PSIsContainer) {
        Get-ChildItem -LiteralPath $absolute -Recurse -Force | ForEach-Object {
            if ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Refusing to recurse through a filesystem link: $absolute" }
            if (-not $_.PSIsContainer) { $bytes += $_.Length }
        }
    } else { $bytes = $item.Length }
    if ($Apply) { Remove-Item -LiteralPath $absolute -Recurse -Force }
    $report += [pscustomobject][ordered]@{ path = $absolute; bytes = $bytes; removed = [bool]$Apply }
}
$reportDirectory = Join-Path $buildPath 'reports'
New-Item -ItemType Directory -Force -Path $reportDirectory | Out-Null
$reportFile = Join-Path $reportDirectory $(if ($Apply) { 'ui-cleanup-applied.json' } else { 'ui-cleanup-plan.json' })
ConvertTo-Json -InputObject @($report) -Depth 4 | Set-Content -LiteralPath $reportFile -Encoding utf8
$report | Format-Table path,bytes,removed -AutoSize
[long]$total = 0
foreach ($item in $report) { $total += $item.bytes }
Write-Host ("{0} targets; {1:N2} GiB; applied={2}" -f $report.Count, ($total / 1GB), [bool]$Apply)
