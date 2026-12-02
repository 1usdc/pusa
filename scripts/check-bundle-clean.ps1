# 发版产物体检：`extensions/` 与 `skills/` 是开发期专用目录，只活在源码树里，绝不能进安装包。
# 用法： powershell -File scripts/check-bundle-clean.ps1 -Target <bundle/staging 路径>
param(
    [Parameter(Mandatory = $true)][string]$Target
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path $Target)) {
    Write-Host "❌ 体检目标不存在：$Target"
    exit 1
}

$hits = @(Get-ChildItem -Path $Target -Recurse -Directory -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -eq 'extensions' -or $_.Name -eq 'skills' })

if ($hits.Count -gt 0) {
    Write-Host '❌ 发版产物里出现了开发期目录（extensions / skills 不应打包）：'
    $hits | ForEach-Object { Write-Host "   $($_.FullName)" }
    Write-Host '   检查 Dioxus.toml [bundle].resources、scripts/ 里是否有把源码目录拷进 bundle 的步骤。'
    exit 1
}

Write-Host "✓ 产物干净（无 extensions / skills）：$Target"
