# SPDX-License-Identifier: AGPL-3.0-only
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Project-Environment.ps1')
$projectRoot = Get-ProjectRoot
$toolsRoot = Join-Path $projectRoot 'build/icon-tools'
New-Item -ItemType Directory -Force -Path $toolsRoot | Out-Null
Copy-Item -LiteralPath (Join-Path $projectRoot 'toolchain/icons/package.json'), (Join-Path $projectRoot 'toolchain/icons/package-lock.json') -Destination $toolsRoot
& npm.cmd ci --prefix $toolsRoot --no-audit --no-fund --ignore-scripts
if ($LASTEXITCODE -ne 0) { throw 'Icon tool installation failed.' }
& node (Join-Path $projectRoot 'toolchain/icons/generate-icons.mjs')
if ($LASTEXITCODE -ne 0) { throw 'Icon generation failed.' }

& node (Join-Path $projectRoot "toolchain/icons/generate-feature-icons.mjs")
if ($LASTEXITCODE -ne 0) { throw "Feature icon generation failed." }
