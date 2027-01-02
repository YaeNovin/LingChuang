# SPDX-License-Identifier: AGPL-3.0-only
[CmdletBinding()]
param([string] $RepositoryRoot = (Split-Path (Split-Path $PSScriptRoot -Parent) -Parent))

$ErrorActionPreference = 'Stop'
$repository = (Resolve-Path -LiteralPath $RepositoryRoot).Path
# NUL-separated paths preserve spaces, Unicode names and Git's deleted-file entries.
$inventory = (& git -C $repository ls-files --eol -z) -join "`n"
if ($LASTEXITCODE -ne 0) { throw '无法读取 Git 换行清单。' }
$violations = [Collections.Generic.List[string]]::new()
$checked = 0
foreach ($entry in $inventory.Split([char]0, [StringSplitOptions]::RemoveEmptyEntries)) {
    if ($entry -notmatch '^i/(?<Index>\S*)\s+w/(?<Worktree>\S*)\s+attr/(?<Attributes>[^\t]*)\t(?<Path>.+)$') {
        throw "无法解析 Git 换行记录：$entry"
    }
    $indexEnding = $Matches.Index
    $worktreeEnding = $Matches.Worktree
    $attributes = $Matches.Attributes
    $relativePath = $Matches.Path
    # Binary files and byte-preserved artwork must never be normalized as text.
    if ($attributes -match '(^|\s)-text(\s|$)' -or $attributes -notmatch '(^|\s)eol=lf(\s|$)') { continue }
    $checked++
    if ($indexEnding -in @('crlf', 'mixed') -or $worktreeEnding -in @('crlf', 'mixed')) {
        $violations.Add("${relativePath}：索引=$indexEnding，工作区=$worktreeEnding，预期 LF")
    }
}
if ($violations.Count -gt 0) {
    throw ("发现 {0} 个换行不一致的文件：`n{1}`n仅将这些文件的 CRLF 转为 LF，保留原文、二进制及 -text 例外。" -f $violations.Count, ($violations -join "`n"))
}
Write-Host "换行检查通过：$checked 个受 LF 规则约束的已跟踪文件。"
