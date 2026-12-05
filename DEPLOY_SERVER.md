# 服务器版部署（内部小团队）

两种形态，按需选：

- **A. Docker Hub 镜像 + 安装脚本**（推荐）：本机构建镜像推送仓库，服务器一条命令拉取启动。日常升级只换 tag。
- **B. 单进程裸跑**：把 `dist/server/` 丢到服务器直接 `./server`，自己起前端。适合临时环境或没有 Docker 的机器。

两种形态的**数据模型一致**：每个员工一个独立 sqlite（`data/<user>/pusa.db`），互不可见。

## 1. 构建

```bash
# 只打闭源核心（Linux .so）。macOS 上会自动用 Docker 编译。
just pusa-core-linux                    # 默认 x86_64
just pusa-core-linux aarch64-unknown-linux-gnu   # ARM 服务器

# 全量产物：web(wasm) + server + .so → dist/server/{web/,amd64/,arm64/}
just build-server                        # linux/amd64 → dist/server/amd64/
PLATFORM=linux/arm64 just build-server   # linux/arm64 → dist/server/arm64/
```

`just build-server` 的分工：web 在宿主机用 `dx` 打（wasm 与架构无关），
server 与 `.so` 在 Linux 容器里编（从 macOS 交叉链接到 linux 很容易踩 linker 坑）。
多架构镜像需要各跑一次；平铺的 `dist/server/server` 等文件保留给裸跑和旧脚本。

## 2. 环境变量

| 变量 | 必填 | 说明 |
|---|---|---|
| `PUSA_USERS` | 生产必填 | `alice:tokenA,bob:tokenB`，令牌 → 租户。留空=不鉴权 |
| `PUSA_DATA_DIR` | 否 | 数据根目录（默认 `./data`）；每用户一个子目录 |
| `PUSA_WEB_DIR` | 否 | 前端目录（默认 `./web`）；不存在则只提供 API |
| `OPENAI_API_KEY` | 否 | 服务端统一持有，前端不再传 key |
| `PUSA_DISABLED_TOOLS` | 否 | **默认 `exec_bash`**。schema 不下发 + 分派处硬拦，客户端无法解禁 |
| `BIND_ADDR` | 否 | 默认 `127.0.0.1:8787`；容器内用 `0.0.0.0:8787` |
| `DATABASE_PATH` | **不要设** | 单库兼容开关；一旦设置会退回所有人共用一个库，租户隔离失效 |

生成令牌：

```bash
python3 -c '
import secrets
for u in ["alice","bob","carol"]:
    print(f"{u}:{secrets.token_urlsafe(24)}")'
```

## 3. 路线 A：镜像化（推荐）

### 3.1 构建并推送镜像

```bash
docker login                                    # 一次即可
just build-server                               # 先产出 amd64 产物
PLATFORM=linux/arm64 just build-server          # 再产出 arm64 产物
just docker-publish                             # 默认构建 + 推送 amd64+arm64 多架构单镜像
```

`just docker-publish` 做的事：

- 校验 `dist/server/web/index.html` 与 `dist/server/{amd64,arm64}/{server,libpusa_core.so}` 齐全
- 用 `buildx` 一次构建多架构 manifest（`linux/amd64` + `linux/arm64`），
  打 `<版本>-<git sha>` 与 `latest` 两个 tag
- 推到 `${DOCKERHUB_NAMESPACE:-uba9}/pusa-server`，**不再需要 `pusa-web` 镜像**

可覆盖的参数：`PLATFORMS=`（默认 `linux/amd64,linux/arm64`，可只填一个）、
`TAG=`（自定义 tag）、`DOCKERHUB_NAMESPACE=`（改成私有 registry 前缀）、
`PUSH=0 PLATFORM=linux/amd64`（本地单架构构建验证，等于 `just docker-build`）。

多架构 manifest 会让 Docker 自动按服务器架构拉取对应镜像；如果只推了单架构，
服务器架构不匹配时仍会报 `exec format error`，此时用 `PLATFORMS` 只推该架构即可。
在非 Docker Desktop 的 Linux 宿主机上跨架构构建，先确保 buildx 已安装 QEMU：
`docker run --privileged --rm tonistiigi/binfmt --install all`。

### 3.2 服务器安装 / 升级

一条命令即可，不需要 `--install-docker` 或 `--upgrade`：

```bash
curl -fsSL https://raw.githubusercontent.com/1usdc/pusa/main/scripts/server-install.sh -o pusa-install.sh
sudo bash pusa-install.sh                          # 自动判断：首次安装或升级
sudo bash pusa-install.sh --users alice,bob,carol  # 首次安装时指定账号
sudo bash pusa-install.sh --tag 1.1.13-11abaf1     # 指定版本（可回滚）
```

脚本会：探测架构 → Docker 缺失时自动安装（含国内源回退）→ 按 `/opt/pusa/.env` 是否存在
决定首次安装/升级 → 校验 compose → 生成 `docker-compose.yml`（内嵌，服务器不需要 clone 仓库）
→ `compose pull && up -d` → 等 `pusa-server` healthy → 从容器内部打 `/health` → 打印每人带令牌的地址。

### 3.3 升级说明

已有 `/opt/pusa/.env` 即视为升级：**保留令牌与端口**，只按参数更新并重启；不传 `--tag` 时沿用现有 tag。
想全自动跟新：`--with-watchtower`（watchtower 每 5 分钟检查一次，单容器滚动替换）。

### 3.4 手动 compose（不用安装脚本时）

```bash
cd docker
cp .env.example .env        # 填 PUSA_USERS / OPENAI_API_KEY / PUSA_PLATFORM
docker compose up -d
```

## 3B. 路线 B：单进程裸跑

```bash
cd dist/server
PUSA_USERS='alice:xxx,bob:yyy' \
PUSA_DATA_DIR=./data PUSA_WEB_DIR=./web \
OPENAI_API_KEY=sk-... BIND_ADDR=0.0.0.0:8787 \
./server
```

`libpusa_core.so` 必须与 `server` 同目录（shared 运行期用 `libloading` 按 exe 目录查找）。

员工首次访问带令牌：`https://host/?token=xxx`。前端把令牌存进
`localStorage.pusa_auth_token` 并从地址栏抹掉，之后所有请求自动带 `Authorization: Bearer`。

## 4. 反代（SSE 必配）

镜像内的 `docker/Caddyfile` 已对 `/v1/*` 关闭缓冲；若外层再加自建反代，请照抄以下配置：

```nginx
location /v1/ {
    proxy_pass http://127.0.0.1:8787;
    proxy_http_version 1.1;
    proxy_set_header Host $host;

    # 不关 buffering，token 会攒成一批才吐；默认 60s 超时会切断长任务。
    proxy_buffering off;
    proxy_cache off;
    proxy_read_timeout 3600s;
    proxy_send_timeout 3600s;
}
```

反代断开后，前端会带 `Last-Event-ID` 重连
`/v1/chat/conversations/:id/events?after_seq=` 补齐断掉的事件段。

## 5. 隔离与安全边界

- **数据**：中间件按令牌解析用户 → `data/<user>/pusa.db`。用户名只允许 `[a-z0-9_-]`，
  防止 `../` 跳出数据根目录。
- **工具**：默认禁 `exec_bash`。注意 `Read/Write/Edit` 仍作用于**容器内工作目录**，
  要彻底隔离请追加：`PUSA_DISABLED_TOOLS=exec_bash,Write,Edit`。
- **认证**：令牌明文比较（内网小团队够用）；公网务必加 TLS，且令牌不要写进 URL 长期留存
  （前端已自动从地址栏清除）。
- **备份**：`cp data/<user>/pusa.db` 即完整备份（整个 `data/` 目录一起备更省事）。
- **技能**：已烤进镜像。安装脚本**不挂** `./skills`——挂一个空目录会把镜像里的技能全遮住；
  要改技能就重打镜像。

## 6. 验证

```bash
curl -s localhost:8080/health                              # ok（走 Caddy，不鉴权）
curl -s localhost:8080/v1/me -H 'Authorization: Bearer xxx' # {"user":"alice"}
curl -s -o /dev/null -w '%{http_code}\n' localhost:8080/v1/me  # 401
```

上线前建议先 `PUSA_PREOPEN_USER=alice` 跑一次：它在启动时（主线程）打开一次核心库，
把「dylib 加载失败 / 迁移失败」这类问题暴露在启动阶段，而不是等第一个用户请求才炸。