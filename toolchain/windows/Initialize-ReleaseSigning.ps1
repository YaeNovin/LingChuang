# SPDX-License-Identifier: AGPL-3.0-only
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Project-Environment.ps1')
$projectRoot = Get-ProjectRoot
$jdkHome = Get-ProjectJdkHome
$privateRoot = Join-Path $projectRoot '.secrets/android-release'
$storePath = Join-Path $privateRoot 'LingChuang-release.p12'
$passwordPath = Join-Path $privateRoot 'password.dpapi.clixml'
New-Item -ItemType Directory -Force -Path $privateRoot | Out-Null
# Disable inheritance before writing any secret. DPAPI also binds the password
# to this Windows user; neither password nor private key is written to Git.
$ownerSid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
# Persist only the DACL. The Set-Acl provider can request SeSecurityPrivilege
# for unrelated security sections even when permissions are already correct.
$acl = [Security.AccessControl.DirectorySecurity]::new()
$acl.SetSecurityDescriptorSddlForm("D:P(A;OICI;FA;;;$ownerSid)(A;OICI;FA;;;SY)", [Security.AccessControl.AccessControlSections]::Access)
[IO.FileSystemAclExtensions]::SetAccessControl([IO.DirectoryInfo]::new($privateRoot), $acl)
$previousPassword = $env:LINGCHUANG_KEYTOOL_PASSWORD
$securePassword = $null
try {
    if ((Test-Path -LiteralPath $storePath) -ne (Test-Path -LiteralPath $passwordPath)) {
        throw 'Only one signing file exists. Restore the matching pair; existing signing material will not be replaced.'
    }
    if (-not (Test-Path -LiteralPath $storePath)) {
        $random = [Security.Cryptography.RandomNumberGenerator]::GetBytes(48)
        $plainPassword = [Convert]::ToBase64String($random)
        $securePassword = ConvertTo-SecureString -String $plainPassword -AsPlainText -Force
        $securePassword | Export-Clixml -LiteralPath $passwordPath
        $env:LINGCHUANG_KEYTOOL_PASSWORD = $plainPassword
        & (Join-Path $jdkHome 'bin/keytool.exe') '-J-Duser.language=en' '-J-Duser.country=US' -genkeypair -noprompt -storetype PKCS12 -keystore $storePath -alias Linghe -keyalg RSA -keysize 4096 -sigalg SHA256withRSA -validity 36500 -dname 'CN=LingChuang,O=YeaNovin,OU=Open Source' -storepass:env LINGCHUANG_KEYTOOL_PASSWORD -keypass:env LINGCHUANG_KEYTOOL_PASSWORD
        if ($LASTEXITCODE -ne 0) { throw 'keytool failed; retain local files for diagnosis instead of replacing a possible signing key.' }
    } else {
        $securePassword = Import-Clixml -LiteralPath $passwordPath
        $env:LINGCHUANG_KEYTOOL_PASSWORD = [Net.NetworkCredential]::new('', $securePassword).Password
    }
    & (Join-Path $jdkHome 'bin/keytool.exe') '-J-Duser.language=en' '-J-Duser.country=US' -list -v -keystore $storePath -storetype PKCS12 -alias Linghe -storepass:env LINGCHUANG_KEYTOOL_PASSWORD
    if ($LASTEXITCODE -ne 0) { throw 'Release keystore validation failed.' }
    Write-Host 'Release signing is ready. Securely back up .secrets/android-release and export the password privately for recovery on another Windows account.'
} finally {
    $env:LINGCHUANG_KEYTOOL_PASSWORD = $previousPassword
    $plainPassword = $null
    if ($securePassword -is [Security.SecureString]) { $securePassword.Dispose() }
}
