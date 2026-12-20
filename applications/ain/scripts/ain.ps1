param(
    [string]$Platform = 'android'
)

# 移动端打包（Windows 只能打 Android；iOS 需要 macOS + Xcode）。
#
# 用法：
#   just ain android                      # 打包 Android APK
#   just ain ios                          # 会提示必须 macOS
#   just ain                              # 本机 WebView 预览（默认）
#
# 服务器地址在 App 登录页填写，不再需要打包时注入。
#
# 前置：Dioxus CLI（dx）、JDK 17+、Android SDK（ANDROID_HOME / ANDROID_SDK_ROOT）、NDK。
$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not (Get-Command dx -ErrorAction SilentlyContinue)) {
    Write-Error "未找到 dx（Dioxus CLI）。安装：irm https://dioxus.dev/install.ps1 | iex"
    exit 1
}

if ($Platform -eq 'ios') {
    Write-Error "iOS 打包只能在 macOS 上执行（需要 Xcode）。Windows 请用：just ain android"
    exit 1
}
if ($Platform -ne 'android') {
    Write-Error "未知平台 '$Platform'（可选：android）"
    exit 1
}

if (-not $env:ANDROID_HOME -and -not $env:ANDROID_SDK_ROOT) {
    Write-Warning "未检测到 ANDROID_HOME / ANDROID_SDK_ROOT，dx 可能找不到 Android SDK"
}
if (-not $env:ANDROID_NDK_HOME) {
    Write-Warning "未检测到 ANDROID_NDK_HOME，dx 需要 NDK 根目录（如 %LOCALAPPDATA%\Android\Sdk\ndk\27.0.12077973）"
}
if (-not (Get-Command java -ErrorAction SilentlyContinue)) {
    Write-Warning "未检测到 java，Android 打包需要 JDK 17+"
}

Write-Host "==> 打包 android"
Push-Location (Join-Path $root 'ain-app')
try {
    dx bundle --platform android --release
    if ($LASTEXITCODE -ne 0) { throw "dx bundle 失败（exit $LASTEXITCODE）" }
}
finally {
    Pop-Location
}

Write-Host ""
Write-Host "==> 产物："
$found = @()
foreach ($base in @((Join-Path $root 'target\dx'), (Join-Path $root 'ain-app\target\dx'))) {
    if (Test-Path $base) {
        $found += Get-ChildItem -Recurse -File $base -Include *.apk, *.aab -ErrorAction SilentlyContinue
    }
}
if ($found.Count -eq 0) {
    Write-Host "（未在 target\dx 下找到 apk/aab；dx 若已成功，请查看上面日志里的 bundle 路径）"
}
else {
    $found | Sort-Object FullName | ForEach-Object {
        "{0}  {1:N1} MB" -f $_.FullName, ($_.Length / 1MB)
    }
}
