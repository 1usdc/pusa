# 本机预览：启动或唤起手机尺寸窗口。
$ErrorActionPreference = "Stop"
$PROJECT_ROOT = Split-Path -Parent $PSScriptRoot
Set-Location $PROJECT_ROOT

$MOBILE_PORT = 8599
$mobile_already_running = $false
try {
    $client = New-Object System.Net.Sockets.TcpClient
    $client.Connect("127.0.0.1", $MOBILE_PORT)
    if ($client.Connected) {
        $mobile_already_running = $true
        $stream = $client.GetStream()
        $bytes = [System.Text.Encoding]::ASCII.GetBytes("show")
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush()
        Write-Host "已唤起移动端预览窗口" -ForegroundColor Green
    }
    $client.Close()
} catch {
}

if ($mobile_already_running) { exit 0 }

Write-Host "启动移动端预览（手机尺寸 390×844）…" -ForegroundColor Cyan
cargo run -p ain --features preview-desktop
exit $LASTEXITCODE
