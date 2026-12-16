# 重点流程
# just pusa-core        # 打包闭源内核（需要私有 pusa-core/ 目录）
# just desktop          # 本机桌面热重载（dx serve）
# just desktop-mac      # 打包 macOS 桌面应用（BUILD=1 重编，BUMP=0 不改版号，NOTARIZE=0 跳过公证）
# just desktop-windows  # 打包 Windows 桌面应用（SIGN=1 Azure 签名，VELOPACK=0 回退 NSIS）
# just release-mac      # 发 macOS 桌面应用（BUMP=0 不改版号）
# just release-windows-merge  # 合并发布 Windows 桌面应用资产
# just server           # 本地跑服务端 + Caddy（API http://127.0.0.1:8500）
# just web              # 本地跑 WASM 前端（dx serve），默认连 server
# just ain           # 本机 WebView 预览（自动启 server + 手机尺寸窗口）
# just ain android   # 打包 Android APK；just ain ios 仅 macOS + Xcode；auto=macOS 双打
# just build-server     # 构建服务端产物（默认强制重编译；NO_FORCE=1 可复用 Cargo 缓存）
# just docker-publish   # 一键构建 + 推送镜像到 Docker Hub（amd64+arm64 多架构）
# just deploy-ssh       # 一键部署到服务器（本地构建 → 传镜像 tar → ssh 起容器；零基础也能跑）
# just pull             # 同时拉 pusa + pusa-core/ 私有仓
# just push             # 同时推 pusa + pusa-core/（有改动先 commit；COMMIT_MSG 覆盖说明）
# just version          # 查看当前版本号

# 服务器一键安装（首次部署：curl 管道脚本，无需 clone 仓库）
# curl -fsSL https://raw.githubusercontent.com/1usdc/pusa/main/scripts/server-install.sh | sudo bash -s

# 从 docker/.env 注入环境
set dotenv-path := "docker/.env"
set shell := ["bash", "-euo", "pipefail", "-c"]
# Windows：避免 shebang 配方依赖 cygpath；Bypass 绕过本机 ExecutionPolicy
set windows-shell := ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command"]

default:
    @just --list

# —— 样式（Tailwind v4）——
# 唯一手写入口 ui/assets/css/app.css → 生成 ui/assets/css/styles.css（Rust 侧只挂这个产物）。
# 改了 rsx 类名 / css 后必须重新生成并提交产物。
tailwind:
    npm install --no-audit --no-fund --silent
    npx tailwindcss -i ui/assets/css/app.css -o ui/assets/css/styles.css --minify

# 开发时并行监听：一个终端 just tailwind-watch，另一个 just desktop / just web
tailwind-watch:
    npm install --no-audit --no-fund --silent
    npx tailwindcss -i ui/assets/css/app.css -o ui/assets/css/styles.css --watch

# LAN=1 just web 局域网访问（unix 走 nginx 同源反代；Windows 走 dx serve + 开发跨域）
[unix]
web:
    bash scripts/web.sh

# Windows：无需 Docker/nginx；dx serve :8081，前端直连 API :8500（PUSA_DEV_CORS_ANY=1）
[windows]
web:
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\web.ps1

# 移动端：原生 Dioxus 界面（登录 + 会话 + 聊天），服务器地址在 App 内填写
#   preview —— 本机预览：自动启 server（带跨域）+ 手机尺寸窗口（390×844）
#   android —— 打包 APK（本机 Android SDK + NDK）
#   ios     —— 打包 IPA（仅 macOS + Xcode）
#   auto    —— macOS 双打，其它只打 Android
[unix]
ain platform="preview":
    @if [ "{{platform}}" = "preview" ]; then \
        PUSA_DEV_CORS_ANY=1 bash -c 'curl -sf http://127.0.0.1:8500/health >/dev/null 2>&1 || { echo "启 server…"; cargo run -p server & }; for i in $(seq 1 30); do curl -sf http://127.0.0.1:8500/health >/dev/null 2>&1 && break; sleep 0.5; done'; \
        cargo run -p ain --features preview-desktop; \
    else \
        bash scripts/ain.sh "{{platform}}"; \
    fi

[windows]
ain platform="preview":
    @if ("{{platform}}" -eq "preview") { \
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\ain-preview.ps1 \
    } else { \
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\ain.ps1 "{{platform}}" \
    }

# RUST_LOG=debug just server 可调日志级别（缺省 info，由 server 内部兜底）
# Agent API（SQLite + SSE）；Web 默认连 http://127.0.0.1:8500
server:
    cargo run -p server

# 清空 data/（请先停服务；Windows 经 bash/WSL 执行同一脚本）
db-clear:
    bash scripts/db-clear.sh

# 打包闭源核心 → vendor/pusa-core/<host-triple>/libpusa_core.*
[unix]
pusa-core:
    @if [[ ! -d pusa-core ]]; then echo "error: 缺少 pusa-core/ 源码目录，无法打包" >&2; exit 1; fi
    @just --justfile pusa-core/justfile --working-directory pusa-core pack

[windows]
pusa-core:
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\pusa-core-pack.ps1

# 打包 Linux 产物（本机 Linux 直编；macOS 自动走 Docker）→ vendor/pusa-core/<triple>/libpusa_core.so
# Windows 经 bash/WSL 执行
pusa-core-linux target="x86_64-unknown-linux-gnu":
    bash scripts/pusa-core-pack-linux.sh {{target}}

# 服务器发版：先打 Linux 核心，再构建 web 前端 + server，产物在 dist/server/
# just build-server        默认 full：清缓存全量重编
# just build-server fast   保留 Cargo 缓存 + sccache + [profile.release-fast]
# Windows 经 bash/WSL 执行（需 Docker Desktop）
build-server mode="full":
    bash scripts/build-server.sh {{mode}}

# 本地构建服务器镜像（不推送，用于验证 Dockerfile）
[unix]
docker-build:
    PUSH=0 bash scripts/docker-publish.sh

# Windows：PowerShell 不支持 `PUSH=0 cmd` 前缀，改成先设环境变量
[windows]
docker-build:
    $env:PUSH = '0'; bash scripts/docker-publish.sh

# 构建并推送镜像到 Docker Hub：TAG= / PLATFORM= / DOCKERHUB_NAMESPACE= 可覆盖
# 先 docker login，再 just docker-publish；Windows 经 bash/WSL 执行
docker-publish:
    bash scripts/docker-publish.sh

# 本地构建 → 直接把镜像 tar 传到服务器 → ssh 控制启动（完全不经过 Docker Hub）
# 服务器零基础也行：没有 .env 时自动离线初始化（建目录 / 缺 Docker 就地装 / 生成配置 / 起服务）
# 服务器地址写在 docker/.env 的 HOST=（root@ip 或 user@ip），之后直接 just deploy-ssh
# 产物比源码新时自动跳过构建；要强制重编用 REBUILD=1，内存紧张加 CARGO_BUILD_JOBS=2
# HOST=root@1.2.3.4 just deploy-ssh            # 也可临时用环境变量覆盖
# HOST=root@1.2.3.4 just deploy-ssh status     # status / logs / up
# just deploy-ssh fast                        # deploy + fast 构建（保留缓存 + sccache）
# SKIP_BUILD=1 just deploy-ssh                 # 强制复用 dist/server，只重打镜像传过去
# 本地构建 → 传镜像 tar → ssh 控制启动（不经过 Docker Hub）
# Windows 经 bash/WSL 执行（WSL 里需可用的 ssh/scp；Docker 走 Docker Desktop 集成）
deploy-ssh action="deploy" mode="full":
    bash scripts/deploy-ssh.sh {{ if action == "fast" { "deploy" } else { action } }} {{ if action == "fast" { "fast" } else { mode } }}

# 预构建 Rust 构建镜像（带 pkg-config/libssl-dev），避免每次 build-server 都 apt-get
# 之后：PUSA_BUILD_IMAGE=pusa-rust-builder:1.96 just build-server
# Windows 经 bash/WSL 执行
builder-image:
    bash scripts/builder-image.sh

# 无 vendor 产物，或源码比产物新 → 自动 just pusa-core
[unix]
ensure-pusa-core:
    bash scripts/ensure-pusa-core.sh

[windows]
ensure-pusa-core:
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\ensure-pusa-core.ps1

# 本机桌面（dx serve 热重载）
# Windows 不能直接跑 bash 脚本：用 [unix]/[windows] 分支。
[unix]
desktop: ensure-pusa-core
    bash scripts/desktop.sh

[windows]
desktop: ensure-pusa-core
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\desktop.ps1

# 本机 macOS 打包（patch 版号 +1 后 dx bundle → vpk 签名+公证+增量包 → desktop/dist/velopack/）
# BUMP=0 不改版号；NOTARIZE=0 跳过公证
[unix]
desktop-mac: ensure-pusa-core
    bash scripts/desktop-mac.sh

# 本机 Windows 打包（dx bundle → vpk pack → desktop/dist/velopack/，默认不签名）
# SIGN=1 由 vpk 走 Azure Trusted Signing；VELOPACK=0 回退旧 NSIS *-setup.exe 流程（无应用内更新）
[windows]
desktop-windows: ensure-pusa-core
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\desktop-windows.ps1

# macOS 发版（tag 默认 desktop-v + desktop/Cargo.toml version）；BUILD=1 先打包
# 有 desktop/dist/velopack/ 产物时 vpk upload github（含 releases.<channel>.json），否则上传旧 *.dmg
[unix]
release-mac:
    bash scripts/release-mac.sh

# Windows 发版；BUILD=1 先打包；有 Velopack 产物时 vpk upload github，否则上传旧 *-setup.exe
[windows]
release-windows:
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\release-windows.ps1

# 合并上传 Windows 到已有 Release（不 push/不打 tag；BUILD=1 先打包；TAG=desktop-v1.1.2 可覆盖）
[windows]
release-windows-merge:
    $env:MERGE = '1'; powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\release-windows.ps1

# 按当前 Release 资产重写说明（双平台一键下载按钮）；TAG= 可覆盖
[windows]
release-notes:
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\update-desktop-release-notes.ps1

[unix]
release-notes:
    bash scripts/update-desktop-release-notes.sh

# 同时拉取 pusa + pusa-core/（私有仓固定在仓库根下），不打 tag / 不发版
[unix]
pull:
    bash scripts/pull.sh

[windows]
pull:
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\pull.ps1

# 同时推送 pusa + pusa-core/：有未提交改动则先 add+commit，再 push；不打 tag / 不发版
# COMMIT_MSG="feat: ..." just push   # 可选，覆盖默认提交说明
[unix]
push:
    bash scripts/push.sh

[windows]
push:
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\push.ps1

# 查看当前版本号和仓库打包版本号
[unix]
version:
    @bash scripts/version.sh

[windows]
version:
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\version.ps1
