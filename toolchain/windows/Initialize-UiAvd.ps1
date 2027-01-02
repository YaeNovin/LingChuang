# SPDX-License-Identifier: AGPL-3.0-only
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$AvdRoot,
    [string]$SdkRoot = $env:ANDROID_HOME,
    [string]$AvdName = 'LingChuang_UI_API36',
    [int]$Width = 1260,
    [int]$Height = 2800,
    [int]$Density = 560,
    [switch]$Start,
    [switch]$DirectDownload
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Project-Environment.ps1')
$jdkPath = Get-ProjectJdkHome
$imageVersion = (Get-ProjectVersions).androidAvd
if ($AvdName -notmatch '^[A-Za-z0-9_-]+$') { throw 'AVD name must contain only letters, numbers, underscores and hyphens.' }
if ($Width -lt 320 -or $Height -lt 480 -or $Density -lt 120) { throw 'Invalid reference display configuration.' }
$avdBase = [IO.Path]::GetFullPath($AvdRoot)
$toolsSdk = [IO.Path]::GetFullPath($SdkRoot)
$imageSdk = Join-Path $avdBase 'sdk'
$devicesPath = Join-Path $avdBase 'devices'
$userPath = Join-Path $avdBase 'user'
$logsPath = Join-Path $avdBase 'logs'
$tempPath = Join-Path $avdBase 'downloads'
$devicePath = Join-Path $devicesPath "$AvdName.avd"
$imagePath = Join-Path $imageSdk 'system-images/android-36/google_apis/x86_64'
function Assert-AvdDescendant([string]$Candidate) {
    $resolvedCandidate = [IO.Path]::GetFullPath($Candidate)
    $prefix = $avdBase.TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    if (-not $resolvedCandidate.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) { throw "AVD operation escaped its selected root: $resolvedCandidate" }
}
$sdkManager = Join-Path $toolsSdk 'cmdline-tools/latest/bin/sdkmanager.bat'
$emulatorPath = Join-Path $toolsSdk 'emulator/emulator.exe'
foreach ($binary in @($sdkManager, $emulatorPath)) { if (-not (Test-Path -LiteralPath $binary)) { throw "Missing tool: $binary" } }
New-Item -ItemType Directory -Force -Path $imageSdk, $devicesPath, $userPath, $logsPath, $tempPath | Out-Null
$existingLicenses = Join-Path $toolsSdk 'licenses'
if (Test-Path -LiteralPath $existingLicenses) {
    Copy-Item -LiteralPath $existingLicenses -Destination $imageSdk -Recurse -Force
}
$savedEnvironment = @{}
foreach ($name in @('JAVA_HOME', 'JAVA_TOOL_OPTIONS', 'ANDROID_USER_HOME', 'ANDROID_AVD_HOME', 'ANDROID_EMULATOR_HOME')) {
    $savedEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
}
try {
    $env:JAVA_HOME = $jdkPath
    $env:JAVA_TOOL_OPTIONS = '-Djava.io.tmpdir="' + $tempPath + '"'
    $env:ANDROID_USER_HOME = $userPath
    $env:ANDROID_AVD_HOME = $devicesPath
    $env:ANDROID_EMULATOR_HOME = $userPath
    if (-not (Test-Path -LiteralPath (Join-Path $imagePath 'source.properties'))) {
        if (-not $DirectDownload) {
            & $sdkManager "--sdk_root=$imageSdk" '--channel=0' '--install' 'system-images;android-36;google_apis;x86_64'
            if ($LASTEXITCODE -ne 0) { Write-Warning 'SDK manager download failed; retrying the official archive with metadata verification.' }
        }
        if (-not (Test-Path -LiteralPath (Join-Path $imagePath 'source.properties'))) {
            $metadataPath = Join-Path $tempPath 'google-apis-repository.xml'
            $repositoryUrl = 'https://dl.google.com/android/repository/sys-img/google_apis/'
            & curl.exe --fail --location --silent --show-error --connect-timeout 15 --max-time 60 --output $metadataPath ($repositoryUrl + 'sys-img2-3.xml')
            if ($LASTEXITCODE -ne 0) { throw 'Official system image metadata download failed.' }
            [xml]$repository = [IO.File]::ReadAllText($metadataPath)
            $package = $repository.SelectSingleNode('//*[local-name()="remotePackage" and @path="system-images;android-36;google_apis;x86_64"]')
            if ($null -eq $package -or $package.channelRef.ref -ne 'channel-0') { throw 'Stable API 36 system image metadata not found.' }
            $archive = $package.archives.archive.complete
            $archiveName = [string]$archive.url
            if ($archiveName -notmatch '^[A-Za-z0-9_.-]+[.]zip$' -or $archive.checksum.type -ne 'sha1') { throw 'Unexpected image archive metadata.' }
            if ($archiveName -ne $imageVersion.archiveName -or [long]$archive.size -ne [long]$imageVersion.archiveSize -or [string]$archive.checksum.'#text' -ne $imageVersion.archiveSha1) { throw 'Repository image differs from the pinned AVD artifact; review toolchain/versions.json before upgrading.' }
            $partialArchive = Join-Path $tempPath "$archiveName.part"
            & curl.exe --fail --location --silent --show-error --retry 2 --connect-timeout 15 --max-time 1800 --continue-at - --output $partialArchive $imageVersion.archiveUrl
            if ($LASTEXITCODE -ne 0) { throw 'Official image archive download failed; the resumable partial archive remains inside the selected AVD root.' }
            if ((Get-Item -LiteralPath $partialArchive).Length -ne [long]$archive.size -or (Get-FileHash -LiteralPath $partialArchive -Algorithm SHA1).Hash.ToLowerInvariant() -ne [string]$archive.checksum.'#text') { throw 'Official image archive size or checksum mismatch.' }
            $verifiedArchive = Join-Path $tempPath $archiveName
            Move-Item -LiteralPath $partialArchive -Destination $verifiedArchive
            $stagingPath = Join-Path $tempPath 'image-staging'
            if (Test-Path -LiteralPath $stagingPath) { throw 'Image staging directory already exists; inspect it before retrying extraction.' }
            Expand-Archive -LiteralPath $verifiedArchive -DestinationPath $stagingPath
            $stagedImage = Join-Path $stagingPath 'x86_64'
            if (-not (Test-Path -LiteralPath (Join-Path $stagedImage 'source.properties'))) { throw 'Unexpected official image archive layout.' }
            Assert-AvdDescendant $stagedImage
            Assert-AvdDescendant $imagePath
            New-Item -ItemType Directory -Force -Path (Split-Path -Parent $imagePath) | Out-Null
            Move-Item -LiteralPath $stagedImage -Destination $imagePath
        }
    }
    foreach ($requiredImageFile in @('source.properties', 'system.img', 'vendor.img', 'ramdisk.img', 'kernel-ranchu')) {
        if (-not (Test-Path -LiteralPath (Join-Path $imagePath $requiredImageFile))) { throw "Incomplete AVD system image: $requiredImageFile" }
    }
    $properties = [IO.File]::ReadAllText((Join-Path $imagePath 'source.properties'))
    if ($properties -notmatch '(?m)^Pkg.Revision=7\s*$' -or $properties -notmatch '(?m)^AndroidVersion.ApiLevel=36\s*$' -or $properties -notmatch '(?m)^SystemImage.Abi=x86_64\s*$') { throw 'Installed image differs from the pinned API 36 x86_64 revision 7 image.' }
    if (-not (Test-Path -LiteralPath (Join-Path $devicePath 'config.ini'))) {
        New-Item -ItemType Directory -Force -Path $devicePath | Out-Null
        $configuration = @(
            "AvdId=$AvdName", 'avd.ini.encoding=UTF-8', "avd.ini.displayname=$AvdName",
            'abi.type=x86_64', 'hw.cpu.arch=x86_64', 'hw.cpu.ncore=4', 'hw.ramSize=4096',
            "hw.lcd.width=$Width", "hw.lcd.height=$Height", "hw.lcd.density=$Density",
            'hw.gpu.enabled=yes', 'hw.gpu.mode=auto', 'hw.keyboard=yes', 'hw.mainKeys=no',
            'hw.battery=yes', 'hw.dPad=no', 'hw.sdCard=no', 'hw.camera.back=none', 'hw.camera.front=none',
            'hw.sensors.orientation=yes', 'hw.sensors.proximity=yes', 'hw.initialOrientation=Portrait',
            "image.sysdir.1=$imagePath", 'tag.id=google_apis', 'tag.display=Google APIs', 'target=android-36',
            'PlayStore.enabled=false', 'disk.dataPartition.size=4G', 'vm.heapSize=256',
            'showDeviceFrame=no', "skin.name=${Width}x${Height}", 'skin.path=_no_skin',
            'fastboot.forceColdBoot=yes', 'runtime.network.latency=none', 'runtime.network.speed=full'
        )
        [IO.File]::WriteAllLines((Join-Path $devicePath 'config.ini'), $configuration, [Text.UTF8Encoding]::new($false))
        [IO.File]::WriteAllLines((Join-Path $devicesPath "$AvdName.ini"), @('avd.ini.encoding=UTF-8', "path=$devicePath", 'target=android-36'), [Text.UTF8Encoding]::new($false))
    }
    & $emulatorPath '-accel-check'
    if ($LASTEXITCODE -ne 0) { throw 'Android emulator hardware acceleration is unavailable.' }
    if ($Start) {
        Start-Process -FilePath $emulatorPath -ArgumentList @('-avd', $AvdName, '-no-window', '-no-audio', '-no-boot-anim', '-no-snapshot', '-gpu', 'swiftshader', '-port', '5580') -WindowStyle Hidden -RedirectStandardOutput (Join-Path $logsPath 'emulator.stdout.log') -RedirectStandardError (Join-Path $logsPath 'emulator.stderr.log') | Out-Null
    }
    Write-Host "AVD ready: $devicePath"
    Write-Host "Display: ${Width}x${Height}, $Density dpi; expected serial: emulator-5580"
} finally {
    foreach ($name in $savedEnvironment.Keys) { [Environment]::SetEnvironmentVariable($name, $savedEnvironment[$name], 'Process') }
}
