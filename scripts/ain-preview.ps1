# ain-preview.ps1 —— 一键预览移动端：自动启 server（带跨域）+ 手机尺寸窗口
# 用法：.\scripts\ain-preview.ps1
#   如果 8500 端口已有 server 在跑（/health 通），直接复用，不会冲突。
#   如果没有，后台起一个（PUSA_DEV_CORS_ANY=1），预览结束后自动停。

$ErrorActionPreference = "Stop"

$SERVER_PORT = 8500
$SERVER_URL  = "http://127.0.0.1:$SERVER_PORT/health"
$PROJECT_ROOT = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $PROJECT_ROOT

# —— 1. 检查 server 是否已在跑 ——
Write-Host "=== Pusa Mobile Preview ===" -ForegroundColor Cyan

$server_already_running = $false
try {
    $resp = Invoke-WebRequest -Uri $SERVER_URL -TimeoutSec 2 -UseBasicParsing
    if ($resp.StatusCode -eq 200) {
        $server_already_running = $true
        Write-Host "✓ Server 已在跑（$SERVER_URL），直接复用" -ForegroundColor Green
    }
} catch {
    Write-Host "… Server 未就绪，启动新的（带跨域）" -ForegroundColor Yellow
}

$server_pid = $null

if (-not $server_already_running) {
    # —— 2. 后台启动 server ——
    $env:PUSA_DEV_CORS_ANY = "1"
    # Start-Process 新进程，不阻塞当前终端；-PassThru 拿对象以便后续停
    $proc = Start-Process -FilePath "cargo" -ArgumentList @("run", "-p", "server") `
        -WorkingDirectory $PROJECT_ROOT -PassThru -WindowStyle Hidden
    $server_pid = $proc.Id
    Write-Host "  server PID=$server_pid，等待就绪…" -ForegroundColor Gray

    # —— 3. 轮询 /health，最多 15s ——
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        Start-Sleep -Milliseconds 500
        try {
            $resp = Invoke-WebRequest -Uri $SERVER_URL -TimeoutSec 2 -UseBasicParsing
            if ($resp.StatusCode -eq 200) {
                $ready = $true
                break
            }
        } catch { }
        # 如果 server 进程已经挂了，也别等了
        if ($server_pid -and $proc.HasExited) {
            Write-Host "  ✗ server 启动后立即退出（exit code $($proc.ExitCode)）" -ForegroundColor Red
            Write-Host "  请手动启动：`$env:PUSA_DEV_CORS_ANY = '1'; cargo run -p server" -ForegroundColor Yellow
            exit 1
        }
    }
    if (-not $ready) {
        Write-Host "  ✗ server 15s 内没 ready，放弃" -ForegroundColor Red
        if ($server_pid) { Stop-Process -Id $server_pid -Force -ErrorAction SilentlyContinue }
        exit 1
    }
    Write-Host "✓ Server ready: $SERVER_URL" -ForegroundColor Green
}

# —— 4. 检查是否已有 mobile 预览实例在跑（单实例热启动）——
$MOBILE_PORT = 8599
$mobile_already_running = $false
try {
    $client = New-Object System.Net.Sockets.TcpClient
    $client.Connect("127.0.0.1", $MOBILE_PORT)
    if ($client.Connected) {
        $mobile_already_running = $true
        # 发 "show" 唤起已有实例的窗口
        $stream = $client.GetStream()
        $bytes = [System.Text.Encoding]::ASCII.GetBytes("show")
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush()
        Write-Host "✓ 已有移动端预览在跑，已唤起窗口（热启动）" -ForegroundColor Green
    }
    $client.Close()
} catch {
    # 连不上说明没有实例在跑，正常冷启动
}

if ($mobile_already_running) {
    # 热启动：直接退出，清理我们起的 server（如果有）
    if ($server_pid) {
        Write-Host "停止后台 server（PID=$server_pid）…" -ForegroundColor Yellow
        Stop-Process -Id $server_pid -Force -ErrorAction SilentlyContinue
    }
    Write-Host "完毕。" -ForegroundColor Cyan
    exit 0
}

# —— 5. 启动 mobile 预览（390×844 手机尺寸窗口）——
Write-Host ""
Write-Host "启动移动端预览（手机尺寸 390×844）…" -ForegroundColor Cyan
Write-Host "  预览窗口关闭后自动退出" -ForegroundColor Gray

try {
    cargo run -p ain --features preview-desktop
} finally {
    # —— 6. 清理：如果是我们起的 server，关掉 ——
    if ($server_pid) {
        Write-Host ""
        Write-Host "停止后台 server（PID=$server_pid）…" -ForegroundColor Yellow
        Stop-Process -Id $server_pid -Force -ErrorAction SilentlyContinue
    }
    Write-Host "完毕。" -ForegroundColor Cyan
}
