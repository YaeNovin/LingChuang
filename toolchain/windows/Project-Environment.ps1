Set-StrictMode -Version Latest

function Get-ProjectRoot {
    Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
}

function Get-ProjectVersions {
    Get-Content -LiteralPath (Join-Path (Get-ProjectRoot) 'toolchain/versions.json') -Raw | ConvertFrom-Json
}

function Get-ProjectJdkHome {
    $versions = Get-ProjectVersions
    $jdkHome = Join-Path (Get-ProjectRoot) "build/toolchain/jdk/$($versions.jdk.directoryName)"
    $releasePath = Join-Path $jdkHome 'release'
    if (-not (Test-Path -LiteralPath $releasePath)) {
        throw 'Pinned OpenJDK is missing. Run toolchain/windows/Initialize-Jdk.ps1 or build.ps1.'
    }
    $release = Get-Content -LiteralPath $releasePath -Raw
    foreach ($expected in @{
        JAVA_VERSION = $versions.jdk.javaVersion
        JAVA_RUNTIME_VERSION = $versions.jdk.runtimeVersion
        IMPLEMENTOR = $versions.jdk.vendor
    }.GetEnumerator()) {
        if ($release -notmatch ('(?m)^' + [regex]::Escape($expected.Key) + '="' + [regex]::Escape($expected.Value) + '"\r?$')) {
            throw "Pinned OpenJDK release metadata mismatch: $($expected.Key)"
        }
    }
    if (-not (Test-Path -LiteralPath (Join-Path $jdkHome 'bin/java.exe'))) {
        throw 'Pinned OpenJDK java.exe is missing.'
    }
    $jdkHome
}

function Remove-ProjectBuildPath([string] $LiteralPath) {
    $fullPath = [IO.Path]::GetFullPath($LiteralPath)
    $allowedRoot = [IO.Path]::GetFullPath((Join-Path (Get-ProjectRoot) 'build')).TrimEnd('\', '/') + [IO.Path]::DirectorySeparatorChar
    if (-not $fullPath.StartsWith($allowedRoot, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Refusing cleanup outside this project's build directory: $fullPath"
    }
    if (Test-Path -LiteralPath $fullPath) {
        Remove-Item -LiteralPath $fullPath -Recurse -Force
    }
}
