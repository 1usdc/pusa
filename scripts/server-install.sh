#!/usr/bin/env bash
# Pusa 服务器一键部署 / 升级（自包含，不需要 clone 仓库）。
#
# 首次安装：
#   curl -fsSL https://raw.githubusercontent.com/1usdc/pusa/main/scripts/server-install.sh -o pusa-install.sh
#   sudo bash pusa-install.sh --users alice,bob,carol
#
# 升级（保留令牌与数据）：
#   sudo bash pusa-install.sh --upgrade
#   sudo bash pusa-install.sh --upgrade --tag 1.1.13-11abaf1
#
# 常用参数：
#   --dir /opt/pusa          安装目录（默认 /opt/pusa）
#   --users a,b,c            首次安装生成哪些账号
#   --tag <tag>              镜像 tag（默认 latest）
#   --port 8080              对外端口（默认 8080）
#   --prefix uba9            镜像命名空间（默认 uba9）
#   --platform linux/arm64   镜像架构（默认按 uname -m 自动判断）
#   --with-watchtower        开启 5 分钟自动拉新镜像
#   --install-docker         没装 docker 时自动安装（失败依次回退 GitHub/阿里云、Gitee 国内源）
#   --no-openai              跳过 OPENAI_API_KEY 交互（用它自己的环境变量/后续手填）
set -euo pipefail

DIR="/opt/pusa"
USERS="alice"
TAG_ARG=""
PORT_ARG=""
PREFIX_ARG=""
PLATFORM=""
UPGRADE=0
WATCHTOWER=0
INSTALL_DOCKER=0
SKIP_OPENAI=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --dir) DIR="${2:?}"; shift 2 ;;
    --users) USERS="${2:?}"; shift 2 ;;
    --tag) TAG_ARG="${2:?}"; shift 2 ;;
    --port) PORT_ARG="${2:?}"; shift 2 ;;
    --prefix) PREFIX_ARG="${2:?}"; shift 2 ;;
    --platform) PLATFORM="${2:?}"; shift 2 ;;
    --upgrade) UPGRADE=1; shift ;;
    --with-watchtower) WATCHTOWER=1; shift ;;
    --install-docker) INSTALL_DOCKER=1; shift ;;
    --no-openai) SKIP_OPENAI=1; shift ;;
    -h|--help) sed -n '2,22p' "$0"; exit 0 ;;
    *) echo "未知参数：$1（--help 查看用法）" >&2; exit 1 ;;
  esac
done

info() { printf '\033[36m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[33m!!\033[0m %s\n' "$*" >&2; }
die()  { printf '\033[31merror:\033[0m %s\n' "$*" >&2; exit 1; }

# —— Docker 安装：官方源失败时自动回退国内可用源 ——
install_docker() {
  local spec label url
  for spec in \
    "官方脚本|https://get.docker.com" \
    "GitHub 官方脚本 + 阿里云包源|https://raw.githubusercontent.com/docker/docker-install/master/install.sh" \
    "Gitee 镜像 + 阿里云包源|https://gitee.com/tech-shrimp/docker_installer/releases/download/latest/linux.sh"; do
    label="${spec%%|*}"
    url="${spec#*|}"
    info "安装 Docker（${label}）"
    if curl -fsSL "${url}" | sh -s -- --mirror Aliyun; then
      command -v docker >/dev/null 2>&1 && return 0
      warn "${label} 执行完但未找到 docker，继续下一个源"
    else
      warn "${label} 失败，继续下一个源"
    fi
  done
  die "Docker 安装失败：官方源与国内回退源都不可用，请手动安装后重试"
}

# —— 架构 ——
if [[ -z "${PLATFORM}" ]]; then
  case "$(uname -m)" in
    aarch64|arm64) PLATFORM="linux/arm64" ;;
    x86_64|amd64)  PLATFORM="linux/amd64" ;;
    *) die "无法识别的架构 $(uname -m)，请显式指定 --platform" ;;
  esac
fi
info "目标架构：${PLATFORM}（$(uname -m)）"

# —— docker ——
if ! command -v docker >/dev/null 2>&1; then
  if (( INSTALL_DOCKER )); then
    install_docker
  else
    die "未安装 Docker。先执行安装，或加 --install-docker 让脚本代装（含国内源回退）：
  curl -fsSL https://get.docker.com | sh"
  fi
fi
docker info >/dev/null 2>&1 || die "Docker 守护进程不可用（没启动，或当前用户无权限）。试试：sudo systemctl start docker"
docker compose version >/dev/null 2>&1 || die "缺少 docker compose v2 插件。Debian/Ubuntu：apt install docker-compose-plugin"

# —— 目录 ——
mkdir -p "${DIR}/data"
cd "${DIR}"

env_get() { grep -E "^${1}=" .env 2>/dev/null | head -1 | cut -d= -f2- || true; }

# —— 已安装则沿用现有配置：没显式传的参数一律不动 ——
if [[ -f .env ]]; then
  [[ -n "${TAG_ARG}" ]]    || TAG_ARG="$(env_get IMAGE_TAG)"
  [[ -n "${PORT_ARG}" ]]   || PORT_ARG="$(env_get PUSA_PORT)"
  [[ -n "${PREFIX_ARG}" ]] || PREFIX_ARG="$(dirname "$(env_get PUSA_IMAGE_SERVER)")"
  if (( UPGRADE == 0 )); then
    warn "${DIR}/.env 已存在，沿用现有令牌与配置（只按参数更新并重启）"
  fi
elif (( UPGRADE )); then
  die "找不到 ${DIR}/.env，--upgrade 需要先完成一次安装"
fi

TAG="${TAG_ARG:-latest}"
PORT="${PORT_ARG:-8080}"
PREFIX="${PREFIX_ARG:-uba9}"
[[ "${PREFIX}" != "." && -n "${PREFIX}" ]] || PREFIX="uba9"

if [[ ! -f .env ]]; then
  info "生成账号令牌：${USERS}"
  TOKENS=""
  IFS=',' read -ra LIST <<< "${USERS}"
  for u in "${LIST[@]}"; do
    u="$(echo "${u}" | tr '[:upper:]' '[:lower:]' | tr -cd 'a-z0-9_-')"
    [[ -n "${u}" ]] || die "非法用户名（只允许 a-z0-9_-）"
    if command -v openssl >/dev/null 2>&1; then
      t="$(openssl rand -hex 24)"
    else
      t="$(head -c 24 /dev/urandom | od -An -tx1 | tr -d ' \n')"
    fi
    TOKENS="${TOKENS}${TOKENS:+,}${u}:${t}"
  done

  OPENAI_KEY="${OPENAI_API_KEY:-}"
  if [[ -z "${OPENAI_KEY}" ]] && (( SKIP_OPENAI == 0 )) && [[ -t 0 ]]; then
    read -r -p "OPENAI_API_KEY（回车跳过，之后可在 .env 里补）： " OPENAI_KEY || true
  fi

  umask 077
  cat > .env <<EOF
# Pusa 部署配置（含明文令牌，权限 600，不要提交到 git）
PUSA_PLATFORM=${PLATFORM}
IMAGE_TAG=${TAG}
PUSA_PORT=${PORT}
PUSA_IMAGE_SERVER=${PREFIX}/pusa-server
PUSA_IMAGE_WEB=${PREFIX}/pusa-web
PUSA_USERS=${TOKENS}
PUSA_DISABLED_TOOLS=exec_bash
OPENAI_API_KEY=${OPENAI_KEY}
RUST_LOG=info
EOF
  umask 022
  info "已写入 ${DIR}/.env"
fi

chmod 600 .env

set_env() {
  local key="$1" val="$2"
  grep -q "^${key}=" .env || { echo "${key}=${val}" >> .env; return; }
  awk -v k="${key}" -v v="${val}" 'BEGIN{FS=OFS="="} $1==k{print k "=" v; next} {print}' .env > .env.tmp
  chmod 600 .env.tmp   # mv 会继承临时文件的权限，不在这里收紧就会变成 644
  mv .env.tmp .env
}
set_env PUSA_PLATFORM "${PLATFORM}"
set_env IMAGE_TAG "${TAG}"
set_env PUSA_PORT "${PORT}"
set_env PUSA_IMAGE_SERVER "${PREFIX}/pusa-server"
set_env PUSA_IMAGE_WEB "${PREFIX}/pusa-web"

# —— compose（内嵌，避免服务器上没有仓库文件）——
# 与 docker/docker-compose.yml 保持等价，改动需两份同步。
cat > docker-compose.yml <<'YAML'
name: pusa
services:
  server:
    image: "${PUSA_IMAGE_SERVER}:${IMAGE_TAG}"
    platform: "${PUSA_PLATFORM}"
    container_name: pusa-server
    user: root
    environment:
      BIND_ADDR: "0.0.0.0:8787"
      PUSA_DATA_DIR: /work/data
      PUSA_USERS: "${PUSA_USERS}"
      PUSA_DISABLED_TOOLS: "${PUSA_DISABLED_TOOLS:-exec_bash}"
      OPENAI_API_KEY: "${OPENAI_API_KEY}"
      RUST_LOG: "${RUST_LOG:-info}"
    volumes:
      # 每员工一个 sqlite：./data/<user>/pusa.db
      - ./data:/work/data
      # 不挂 ./skills：技能已烤进镜像，挂一个空目录会把镜像内技能全部遮住。
    labels:
      - "com.centurylinklabs.watchtower.enable=true"
    restart: unless-stopped
    healthcheck:
      test: ["CMD", "python3", "-c", "import urllib.request; urllib.request.urlopen('http://127.0.0.1:8787/health', timeout=3)"]
      interval: 5s
      timeout: 4s
      retries: 5
      start_period: 20s

  web:
    image: "${PUSA_IMAGE_WEB}:${IMAGE_TAG}"
    platform: "${PUSA_PLATFORM}"
    container_name: pusa-web
    depends_on:
      server:
        condition: service_healthy
    ports:
      - "${PUSA_PORT}:80"
    labels:
      - "com.centurylinklabs.watchtower.enable=true"
    restart: unless-stopped

  watchtower:
    image: containrrr/watchtower:1.7.1
    platform: "${PUSA_PLATFORM}"
    container_name: pusa-watchtower
    profiles: ["autoupdate"]
    volumes:
      - /var/run/docker.sock:/var/run/docker.sock
    environment:
      WATCHTOWER_CLEANUP: "true"
      WATCHTOWER_POLL_INTERVAL: 300
      WATCHTOWER_LABEL_ENABLE: "true"
      WATCHTOWER_ROLLING_RESTART: "true"
    restart: unless-stopped
YAML

info "拉取镜像 ${PREFIX}/pusa-server:${TAG}"
docker compose pull || die "拉取失败。私有仓库需要先 docker login；或确认该 tag 已推送"

info "启动 / 重启"
if (( WATCHTOWER )); then
  docker compose --profile autoupdate up -d
else
  docker compose up -d server web
fi

# —— 等待 server healthy ——
info "等待 server 就绪"
st=""
for _ in $(seq 1 90); do
  st="$(docker inspect -f '{{.State.Health.Status}}' pusa-server 2>/dev/null || echo starting)"
  [[ "${st}" == "healthy" ]] && break
  if [[ "${st}" == "unhealthy" ]]; then
    docker logs --tail 40 pusa-server || true
    die "server 不健康，日志见上"
  fi
  sleep 2
done
[[ "${st}" == "healthy" ]] || warn "180s 内未进入 healthy，继续观察：docker logs -f pusa-server"

# —— 走容器内部校验，绕开防火墙 ——
if docker exec pusa-web curl -fsS http://server:8787/health >/dev/null 2>&1; then
  info "健康检查通过（web → server）"
else
  warn "/health 校验失败，检查：docker logs pusa-server"
fi

# macOS/精简发行版没有 hostname -I，失败不能触发 set -e
HOST_IP="$( (hostname -I 2>/dev/null || true) | awk '{print $1}')"
[[ -n "${HOST_IP}" ]] || HOST_IP="<服务器IP>"

echo
echo "————————————————————————————————————————"
echo " Pusa 已就绪： http://${HOST_IP}:${PORT}"
echo
echo " 账号令牌（发给对应同事；只在这里显示，也可稍后看 ${DIR}/.env）："
IFS=',' read -ra TS <<< "$(env_get PUSA_USERS)"
for kv in "${TS[@]}"; do
  [[ -n "${kv}" ]] || continue
  printf '   %-8s http://%s:%s/?token=%s\n' "${kv%%:*}" "${HOST_IP}" "${PORT}" "${kv#*:}"
done
echo
echo " 数据目录： ${DIR}/data/<用户名>/pusa.db"
echo " 配置文件： ${DIR}/.env（600，含明文令牌）"
echo " 日志：     docker logs -f pusa-server"
echo " 状态：     docker compose -f ${DIR}/docker-compose.yml ps"
echo "————————————————————————————————————————"
echo
echo "对外提供服务前请加 HTTPS 反代（令牌在 URL 里，且 SSE 需要关 proxy_buffering）。"