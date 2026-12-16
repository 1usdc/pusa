param(
    [string]$WebPort = '8081',
    [int]$ApiPort = 8500,
    [switch]$NoServer
)

# 本地 Web 开发（Windows，无需 Docker / nginx）。
#
# 与 unix 的 scripts/web.sh 差异：
#   - unix：nginx 把 /v1 反代到 server，浏览器只访问 8080（同源，无跨域）。
#   - windows：没有反代，dx serve 在 :8081，前端直连 API :8500；
#     跨域由 server 的 PUSA_DEV_CORS_ANY=1 放行（仅本机开发，默认关闭）。
#
# 用法：
#   just web                # 复用已就绪的 server，或自动起一个带开发跨域的 server
#   just web -NoServer      # 只起 dx serve（自己保证 server 已在跑）
$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not (Get-Command dx -ErrorAction SilentlyContinue)) {
    Write-Error "未找到 dx（Dioxus CLI）。安装：irm https://dioxus.dev/install.ps1 | iex"
    exit 1
}

Write-Host "== Tailwind =="
$tailwind = Join-Path $root 'node_modules\.bin\tailwindcss.cmd'
if (Test-Path $tailwind) {
    # 直接调本地 shim，不依赖 npx（部分机器 Node 不在 PATH 里）。
    try {
        & $tailwind -i ui/assets/css/app.css -o ui/assets/css/styles.css --minify
        if ($LASTEXITCODE -ne 0) {
            Write-Warning "Tailwind 生成失败（exit $LASTEXITCODE），继续使用已提交的 ui/assets/css/styles.css"
        }
    }
    catch {
        Write-Warning "Tailwind 无法执行（$($_.Exception.Message)），继续使用已提交的 ui/assets/css/styles.css"
    }
}
else {
    Write-Warning "缺少 node_modules，跳过 Tailwind（使用已提交的 ui/assets/css/styles.css）"
}

function Test-Api([int]$port) {
    try {
        $resp = Invoke-WebRequest -UseBasicParsing -TimeoutSec 2 "http://127.0.0.1:$port/health"
        return $resp.StatusCode -eq 200
    }
    catch {
        return $false
    }
}

# 预检请求能拿到 Access-Control-Allow-Origin 才算「允许开发跨域」。
function Test-ApiCors([int]$port) {
    try {
        $resp = Invoke-WebRequest -UseBasicParsing -Method Options -TimeoutSec 3 `
            -Uri "http://127.0.0.1:$port/v1/me" `
            -Headers @{
                Origin                        = "http://127.0.0.1:$WebPort"
                'Access-Control-Request-Method' = 'GET'
            }
        return [bool]$resp.Headers['Access-Control-Allow-Origin']
    }
    catch {
        return $false
    }
}

function Test-PortInUse([int]$port) {
    $client = New-Object System.Net.Sockets.TcpClient
    try {
        $iar = $client.BeginConnect('127.0.0.1', $port, $null, $null)
        if (-not $iar.AsyncWaitHandle.WaitOne(300)) { return $false }
        $client.EndConnect($iar)
        return $true
    }
    catch {
        return $false
    }
    finally {
        $client.Close()
    }
}

$apiReady = Test-Api $ApiPort
$corsReady = $apiReady -and (Test-ApiCors $ApiPort)

# 已在跑的 server 没开开发跨域：不能复用，也不该偷偷再起一个（会争抢同一个 sqlite）。
if ($apiReady -and -not $corsReady -and -not $NoServer) {
    Write-Host ""
    Write-Host ":: :$ApiPort 上的 server 未开启开发跨域（PUSA_DEV_CORS_ANY=1）。" -ForegroundColor Yellow
    Write-Host ":: 请先停掉它（Ctrl+C），再运行 just web —— 会自动起一个带开发跨域的 server。" -ForegroundColor Yellow
    Write-Host ""
    exit 1
}
if (-not $apiReady -and -not $NoServer -and (Test-PortInUse $ApiPort)) {
    Write-Host ":: 端口 $ApiPort 已被其它进程占用（不是可用的 pusa server）。" -ForegroundColor Yellow
    Write-Host ":: 先释放该端口，或改用 -ApiPort 指定别的端口。" -ForegroundColor Yellow
    exit 1
}

$serverProc = $null
$startedServer = $false

try {
    if (-not $apiReady -and -not $NoServer) {
        Write-Host "== 构建 server =="
        cargo build -p server
        if ($LASTEXITCODE -ne 0) { throw "cargo build -p server 失败" }

        $log = Join-Path $env:TEMP "pusa-server-dev-$ApiPort.log"
        $env:PUSA_DEV_CORS_ANY = '1'
        if (-not $env:RUST_LOG) { $env:RUST_LOG = 'info' }

        Write-Host "== 启动 server: http://127.0.0.1:$ApiPort（开发跨域已开启，日志 $log）=="
        $serverProc = Start-Process -FilePath (Join-Path $root 'target\debug\server.exe') `
            -WorkingDirectory $root -PassThru -WindowStyle Hidden `
            -RedirectStandardOutput $log -RedirectStandardError "$log.err"
        $startedServer = $true

        $ready = $false
        for ($i = 0; $i -lt 60; $i++) {
            Start-Sleep -Milliseconds 500
            if (Test-Api $ApiPort) { $ready = $true; break }
            if ($serverProc.HasExited) { break }
        }
        if (-not $ready) {
            $tail = if (Test-Path $log) { Get-Content $log -Tail 30 | Out-String } else { '' }
            throw "server 未在 30s 内就绪。日志：`n$tail"
        }
    }
    elseif (-not $apiReady -and $NoServer) {
        Write-Warning "-NoServer：API :$ApiPort 未运行，页面能打开但接口会失败"
    }

    Write-Host ""
    Write-Host "== Web: http://127.0.0.1:$WebPort =="
    Write-Host "== API: http://127.0.0.1:$ApiPort（Ctrl+C 退出，随后自动清理本次启动的 server）=="
    Write-Host ""

    Push-Location (Join-Path $root 'web')
    try {
        dx serve --platform web --port $WebPort --addr 127.0.0.1
    }
    finally {
        Pop-Location
    }
}
finally {
    if ($startedServer -and $serverProc -and -not $serverProc.HasExited) {
        Stop-Process -Id $serverProc.Id -Force -ErrorAction SilentlyContinue
        Write-Host "== 已停止本次启动的 server =="
    }
}
