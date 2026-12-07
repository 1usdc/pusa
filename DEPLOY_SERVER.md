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
just build-server                        # 默认一次构建 amd64 + arm64，web 只打一次
PLATFORMS=linux/amd64 just build-server  # 只构建指定架构（很少需要）
```

`just build-server` 默认同时产出两种架构：web 在宿主机用 `dx` 打一次（wasm 与架构无关，
可用 `SKIP_WEB=1` 复用），server 与 `.so` 在匹配架构的 Linux 里编，非本机架构自动走 Docker。
平铺的 `dist/server/server` 等文件取第一个架构，保留给裸跑和旧脚本。

## 2. 环境变量

| 变量 | 必填 | 说明 |
|---|---|---|
| `PUSA_DATA_DIR` | 否 | 数据根目录（默认 `./data`）；每用户一个子目录，账号库是 `users.json` |
| `PUSA_USERS_FILE` | 否 | 账号配置路径（默认 `${PUSA_DATA_DIR}/users.json`，权限 600） |
| `PUSA_ADMIN_PASSWORD` | 否 | 首次启动时 admin 的初始密码；不设则随机生成并写入 `users.json` |
| `PUSA_SESSION_TTL_SECS` | 否 | 会话有效期秒数（默认 86400 = 24 小时） |
| `PUSA_USERS` | 否 | **仅兼容旧版**静态令牌 `alice:tokenA,...`；新部署留空 |
| `PUSA_AUTH_DISABLED` | **不要设** | `1` 时关闭全部认证，仅限本机开发 |
| `PUSA_WEB_DIR` | 否 | 前端目录（默认 `./web`）；不存在则只提供 API |
| `OPENAI_API_KEY` | 否 | 服务端统一持有，前端不再传 key |
| `PUSA_DISABLED_TOOLS` | 否 | 兼容旧的部署级禁用（逗号分隔）；默认留空，工具权限改由管理员后台按用户配置 |
| `BIND_ADDR` | 否 | 默认 `127.0.0.1:8500`；容器内用 `0.0.0.0:8500` |
| `DATABASE_PATH` | **不要设** | 单库兼容开关；一旦设置会退回所有人共用一个库，租户隔离失效 |

首次启动自动生成管理员 `admin` 与 20 位随机密码，写入 `${PUSA_DATA_DIR}/users.json`（权限
600）。**忘记密码直接在服务器查看该文件**，或在管理员页面重置。明文密码只存在于这个 0600
文件里，内存与所有 API 响应中只有 Argon2 哈希/随机会话令牌。

## 3. 路线 A：镜像化（推荐）

### 3.1 构建并推送镜像

```bash
docker login                                    # 一次即可
just docker-publish                             # 自动构建缺失产物 + 推送 amd64+arm64 多架构单镜像
```

`just docker-publish` 做的事：

- 检查 `dist/server/web/index.html` 与 `dist/server/{amd64,arm64}/{server,libpusa_core.so}`，
  缺哪个就自动调用 `build-server` 构建哪个（web 只构建一次）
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

### 3.3b 离线部署：本地传镜像包（网络慢 / 不想走 Docker Hub）

`just build-server` + `just docker-publish` 的耗时大头是网络：容器里 `apt-get`、`buildx`
拉基础镜像、push 到仓库、服务器再 pull。如果网络不行，可以用 ssh 直传代替 registry：

```bash
HOST=root@1.2.3.4 just deploy-ssh            # 构建 → docker save → rsync 传包 → 远程 docker load + up -d
HOST=root@1.2.3.4 just deploy-ssh status     # 看容器状态和 health
HOST=root@1.2.3.4 just deploy-ssh logs       # 跟日志
HOST=root@1.2.3.4 just deploy-ssh up         # 用服务器上已有镜像重新拉起
SKIP_BUILD=1 HOST=root@1.2.3.4 just deploy-ssh   # 复用 dist/server，只重打镜像传过去
```

它做的事：

- 自动探测服务器架构（`uname -m`），只构建、只打**单架构**镜像（`PUSH=0`，`--load` 到本机）
- `docker save | gzip` 成 `dist/pusa-server-<tag>.tar.gz`，用 `rsync -P` 传（断了重跑同一条命令即可续传，没装 rsync 则退回 scp）
- 服务器上 `docker load`，把 `.env` 的 `IMAGE_TAG` / `PUSA_PLATFORM` / `PUSA_IMAGE_SERVER`
  同步成新值，再 `docker compose up -d --force-recreate`，等 healthy 并从容器内校验 `/health`
- 旧 tag 镜像留在服务器上，回滚只需把 `.env` 的 `IMAGE_TAG` 改回旧值再 `just deploy-ssh up`

前提：本机能 ssh 免密登录服务器。装过的机器直接升级；干净机器会自动做离线初始化（见下）。
默认 22 端口；非默认端口才需要 `SSH_OPTS="-p 2222"`。不想每次敲 `HOST=`，就写进
`docker/.env`（just / compose 共用的 dotenv，已被 `.gitignore` 忽略）：

```sh
HOST=root@1.2.3.4      # 普通用户写 ubuntu@1.2.3.4，需免密 sudo
# DIR=/opt/pusa        # 可选，服务器安装目录
# SSH_OPTS="-p 2222"   # 可选，只有非 22 端口时才需要
```

之后直接 `just deploy-ssh` 即可。优先级：命令行环境变量 > `docker/.env` > 内置默认值
（旧的仓库根 `.env.deploy` 仍可作为兜底）。

**不会每次都重新构建**：`deploy-ssh` 会比较 `dist/server/<arch>/server` 与 `dist/server/web/index.html`
的时间戳和源码（各 crate 的 `src`、`Cargo.toml`、`Cargo.lock`、`vendor/pusa-core`）。源码没有更新
就跳过编译和镜像构建，直接传包里已有的镜像；改了代码自动重建。强制重建用 `REBUILD=1`，
强制作复用现有产物用 `SKIP_BUILD=1`。16 GB 内存机器编译 wasm 容易 OOM（build script 被 SIGKILL），
必要时 `CARGO_BUILD_JOBS=2 just deploy-ssh`。

**零基础机器也能一次初始化**：服务器上除了 ssh 什么都没有时，`deploy-ssh` 检测不到
`${DIR}/.env` 就自动走离线初始化——建目录、Docker 缺失就地安装（官方源 → GitHub → Gitee
三级回退）、生成 `.env` 与 compose、`docker load` 本地包、启动并等 healthy。全程不碰 registry，
服务器只在下 Docker 时才需要用网。

它背后调用的是 `server-install.sh --local-image <tar>`（新增参数）：

```bash
# 服务器上直接跑也行（tar 是 docker save 出来的 .tar/.tar.gz）
sudo bash pusa-install.sh --local-image ~/pusa-image.tar.gz --tag 1.1.8-abc123 --prefix uba9
```

**root 和普通用户都支持**：脚本先 `id -u` 判断远端身份，root 直接跑；普通用户（如 `ubuntu`）
自动用 `sudo -n`（需要 NOPASSWD sudo，云主机默认就是），镜像包传到远端 `$HOME` 再
`docker load`，所以不依赖普通用户对 `/opt/pusa` 的写权限。若该用户已在 `docker` 组、
安装目录也可写，可用 `NO_SUDO=1` 完全不用 sudo。

顺带提速构建本身：`bash scripts/builder-image.sh` 会预构建一个带 `pkg-config`/`libssl-dev`
的 `pusa-rust-builder:1.96`，之后 `PUSA_BUILD_IMAGE=pusa-rust-builder:1.96 just build-server`
就不用每次在容器里 `apt-get` 了。

### 3.4 手动 compose（不用安装脚本时）

```bash
cd docker
cp .env.example .env        # 填 OPENAI_API_KEY / PUSA_PLATFORM；账号密码自动生成
docker compose up -d
```

## 3B. 路线 B：单进程裸跑

```bash
cd dist/server
PUSA_DATA_DIR=./data PUSA_WEB_DIR=./web \
OPENAI_API_KEY=sk-... BIND_ADDR=0.0.0.0:8500 \
./server
```

`libpusa_core.so` 必须与 `server` 同目录（shared 运行期用 `libloading` 按 exe 目录查找）。

员工访问 `https://host/` 后用账号密码登录。登录成功后会话令牌存入
`localStorage.pusa_auth_token`，之后所有请求自动带 `Authorization: Bearer`；右上角
「用户管理」（仅管理员可见）可增删用户、重置密码。旧版 `?token=xxx` 一次性链接仍兼容。

## 4. 反代（SSE 必配）

镜像内的 `docker/Caddyfile` 已对 `/v1/*` 关闭缓冲；若外层再加自建反代，请照抄以下配置：

```nginx
location /v1/ {
    proxy_pass http://127.0.0.1:8500;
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

- **数据**：中间件按会话解析用户 → `data/<user>/pusa.db`。用户名只允许 `[a-z0-9_-]`，
  防止 `../` 跳出数据根目录。
- **工具**：不再全局禁用 `exec_bash`；管理员在后台按用户勾选白名单。管理员恒为全部工具，
  普通用户默认只有 `search_skills` / `search_market_skills`，文件浏览、文件内容搜索、
  写入与 shell 默认全部关闭。服务端在分派前按登录用户合并禁用清单，客户端无法解禁。
- **认证**：密码用 Argon2id 哈希，明文只存 0600 的 `users.json`；会话令牌为 32 字节随机数，
  默认 24 小时过期。同一 IP 或「IP+账号」连续失败 5 次锁定 15 分钟；登录失败不区分
  「用户不存在」与「密码错误」，避免账号枚举。所有响应带 `nosniff` / `DENY` /
  `no-referrer` / `no-store` 头。
- **权限**：`/v1/admin/*` 仅 `Admin` 角色可访问，普通用户返回 403；系统保留「至少一个启用的
  管理员」约束，无法把自己锁在外面。
- **公网**：务必加 HTTPS。用户管理页不提供「查看他人密码」，管理员请从服务器配置文件读取。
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