#!/usr/bin/env bash
# 本地构建 → 直接把镜像 tar 传到服务器 → 用 ssh 远程控制启动。
# 完全不经过 Docker Hub：不 buildx 多架构、不 push、服务器不 pull。
#
# 两种服务器状态都支持：
#   - 已装过（有 ${DIR}/.env）：只换镜像 + 重建容器，保留数据与配置
#   - 零基础（干净机器）：自动走一次离线初始化，建目录 / 装 Docker（缺则装）/
#     生成 .env 与 compose / 加载镜像 / 启动，全程不拉 registry
#
# 服务器上是 root 或普通用户（ubuntu 等）都支持：非 root 自动用 sudo -n，
# 包传到远端 $HOME 再 docker load，不依赖对安装目录的写权限。
#
# 用法：
#   HOST=root@1.2.3.4 bash scripts/deploy-ssh.sh            # 构建 + 传包 + 初始化或升级（默认）
#   HOST=ubuntu@1.2.3.4 bash scripts/deploy-ssh.sh          # 普通用户，走 sudo -n
#   HOST=<host> bash scripts/deploy-ssh.sh up               # 只重新拉起（用服务器上已有镜像）
#   HOST=<host> bash scripts/deploy-ssh.sh status           # 看容器状态 / 健康
#   HOST=<host> bash scripts/deploy-ssh.sh logs             # 跟日志
#
# 部署参数统一放 docker/.env（just / compose 共用的 dotenv，已被 .gitignore 的 `.env` 规则忽略）：
#   HOST=root@1.2.3.4      服务器地址，ssh 走默认 22 端口
#   DIR=/opt/pusa          可选，服务器安装目录
#   SSH_OPTS="-p 2222"     可选，只有非 22 端口时才需要
# 写好后直接 `just deploy-ssh`，不用再带环境变量。
#
# 常用变量：
#   DIR=/opt/pusa        服务器安装目录
#   PREFIX=uba9          镜像命名空间（零基础初始化时决定 .env 里的镜像名）
#   SKIP_BUILD=1         强制复用 dist/server 现有产物，不重新编译
#   REBUILD=1            强制重新构建产物与镜像
#   SKIP_WEB=1           复用已有 web 产物（只重编 Rust 侧）
#   TAG=xxx              自定义镜像 tag（默认 <版本>-<sha>[-dirty]，同 docker-publish）
#   SSH_OPTS="-p 2222"   给 ssh/rsync/scp 追加参数（默认 22 端口）
#   NO_SUDO=1            非 root 且已在 docker 组、安装目录可写时，强制不用 sudo
#   KEEP_TAR=0           传完删掉本地 dist/pusa-server-*.tar.gz（默认保留，便于重传/回滚）
#
# 前提：本机能 ssh 免密登录；非 root 用户需要免密 sudo（`sudo -n true` 能过，
# 云主机 ubuntu 用户默认就是 NOPASSWD）。零基础机器若连 Docker 都没有，
# 初始化阶段仍会联网装 Docker（官方源 → GitHub → Gitee 三级回退）。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

ACTION="${1:-deploy}"
MODE="${2:-${MODE:-full}}"
HOST="${HOST:-}"
DIR="${DIR:-}"
SSH_OPTS="${SSH_OPTS:-}"

# 从 docker/.env 取单个键：只读需要的几项，不整文件 source，
# 免得把 OPENAI_API_KEY 之类的值带进脚本环境。
dotenv_get() {
  local key="$1" file="${ROOT}/docker/.env" line val="" count
  [[ -f "${file}" ]] || return 0
  count="$(grep -cE "^[[:space:]]*${key}[[:space:]]*=" "${file}" 2>/dev/null || true)"
  if [[ "${count:-0}" -gt 1 ]]; then
    printf '\033[33m!!\033[0m docker/.env 里 %s 写了 %s 次，按最后一行生效\n' "${key}" "${count}" >&2
  fi
  # 与 dotenvy（just 的 dotenv）一致：重复键取最后一个
  line="$(grep -E "^[[:space:]]*${key}[[:space:]]*=" "${file}" 2>/dev/null | tail -1 || true)"
  [[ -n "${line}" ]] || return 0
  val="${line#*=}"
  val="${val%$'\r'}"
  val="${val#"${val%%[![:space:]]*}"}"
  val="${val%"${val##*[![:space:]]}"}"
  if [[ ${#val} -ge 2 && ( "${val}" == \"*\" || "${val}" == \'*\' ) ]]; then
    val="${val:1:${#val}-2}"
  fi
  printf '%s' "${val}"
}

# 优先级：环境变量 > docker/.env > 内置默认值
[[ -n "${HOST}"     ]] || HOST="$(dotenv_get HOST)"
[[ -n "${DIR}"      ]] || DIR="$(dotenv_get DIR)"
[[ -n "${SSH_OPTS}" ]] || SSH_OPTS="$(dotenv_get SSH_OPTS)"
[[ -n "${PREFIX:-}" ]] || PREFIX="$(dotenv_get PREFIX)"
[[ -n "${PREFIX:-}" ]] || PREFIX="$(dotenv_get DOCKERHUB_NAMESPACE)"
[[ -n "${TAG:-}"    ]] || TAG="$(dotenv_get TAG)"
[[ -n "${PORT:-}"   ]] || PORT="$(dotenv_get PUSA_PORT)"
[[ -n "${PUSA_ERP_SA_PASSWORD:-}" ]] || PUSA_ERP_SA_PASSWORD="$(dotenv_get PUSA_ERP_SA_PASSWORD)"
PUSA_ERP_SA_PASSWORD="${PUSA_ERP_SA_PASSWORD:-FactoryErp@2026}"
[[ -n "${PUSA_EXTENSIONS_HOST_DIR:-}" ]] || PUSA_EXTENSIONS_HOST_DIR="$(dotenv_get PUSA_EXTENSIONS_HOST_DIR)"
[[ -n "${PUSA_PLUGIN_UPSTREAM_HOSTS:-}" ]] || PUSA_PLUGIN_UPSTREAM_HOSTS="$(dotenv_get PUSA_PLUGIN_UPSTREAM_HOSTS)"
PUSA_PLUGIN_UPSTREAM_HOSTS="${PUSA_PLUGIN_UPSTREAM_HOSTS:-factory-erp-ai}"
[[ -n "${PUSA_PLUGIN_SERVICE_TOKEN:-}" ]] || PUSA_PLUGIN_SERVICE_TOKEN="$(dotenv_get PUSA_PLUGIN_SERVICE_TOKEN)"
[[ -n "${PUSA_PLUGIN_SERVICE_TOKENS:-}" ]] || PUSA_PLUGIN_SERVICE_TOKENS="$(dotenv_get PUSA_PLUGIN_SERVICE_TOKENS)"
# 只同步这一项密钥到远端 .env（不打印）；插件容器不会拿到它。
[[ -n "${OPENAI_API_KEY:-}" ]] || OPENAI_API_KEY="$(dotenv_get OPENAI_API_KEY)"
[[ -n "${OPENAI_BASE_URL:-}" ]] || OPENAI_BASE_URL="$(dotenv_get OPENAI_BASE_URL)"
if [[ -z "${PUSA_PLUGIN_SERVICE_TOKEN}" ]]; then
  PUSA_PLUGIN_SERVICE_TOKEN="$(python3 -c 'import secrets; print(secrets.token_hex(32))' 2>/dev/null || openssl rand -hex 32)"
  printf 'PUSA_PLUGIN_SERVICE_TOKEN=%s\n' "${PUSA_PLUGIN_SERVICE_TOKEN}" >> "${ROOT}/docker/.env"
fi
if [[ -z "${PUSA_PLUGIN_SERVICE_TOKENS}" ]]; then
  PUSA_PLUGIN_SERVICE_TOKENS="factory-erp-ai:${PUSA_PLUGIN_SERVICE_TOKEN}"
  printf 'PUSA_PLUGIN_SERVICE_TOKENS=%s\n' "${PUSA_PLUGIN_SERVICE_TOKENS}" >> "${ROOT}/docker/.env"
fi
DIR="${DIR:-/opt/pusa}"

# scp 的端口参数是大写 -P（小写 -p 是"保留时间戳"），直接透传 SSH_OPTS 会把 "60044"
# 当成本地文件名。这里把独立的 -p <port> 转成 -P <port>，其余 -o 之类的原样保留。
SCP_OPTS="$(printf '%s' "${SSH_OPTS}" | sed -E 's/(^|[[:space:]])-p([[:space:]]|$)/\1-P\2/g')"

# 兼容旧约定：仓库根 .env.deploy 里只写了 HOST 时依然生效（优先级最低）
if [[ -z "${HOST}" && -f "${ROOT}/.env.deploy" ]]; then
  # shellcheck disable=SC1091
  source "${ROOT}/.env.deploy"
  DIR="${DIR:-/opt/pusa}"
fi

info() { printf '\033[36m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[33m!!\033[0m %s\n' "$*" >&2; }
die()  { printf '\033[31merror:\033[0m %s\n' "$*" >&2; exit 1; }

sshx() { ssh ${SSH_OPTS} "$HOST" "$@"; }

[[ -n "${HOST}" ]] || die "缺少 HOST：在 docker/.env 里加一行 HOST=root@1.2.3.4（或临时 HOST=… bash scripts/deploy-ssh.sh）"

# —— 动作：users / admin —— 读取服务器上的账号密码（users.json）
# 容器以 root 运行，写出的 users.json 属 root:root 600，宿主机普通用户 cat 会被拒；
# 所以优先用 docker exec 在容器里读（junda 在 docker 组即可），宿主机可读时再退回直读。
if [[ "${ACTION}" == "users" || "${ACTION}" == "admin" ]]; then
  REMOTE_USERS="${DIR}/data/users.json"
  USERS_JSON=""

  if sshx "docker inspect -f '{{.State.Running}}' pusa-server 2>/dev/null" 2>/dev/null | grep -q true; then
    info "读取 ${HOST}:pusa-server:/work/data/users.json（经 docker exec）"
    USERS_JSON="$(sshx "docker exec pusa-server cat /work/data/users.json" 2>/dev/null || true)"
  fi

  if [[ -z "${USERS_JSON}" ]] && sshx "test -r '${REMOTE_USERS}'" 2>/dev/null; then
    info "读取 ${HOST}:${REMOTE_USERS}"
    USERS_JSON="$(sshx "cat '${REMOTE_USERS}'" 2>/dev/null || true)"
  fi

  if [[ -z "${USERS_JSON}" ]]; then
    die "读不到 ${REMOTE_USERS}：
      - 容器没在跑？先 just deploy-ssh up / status
      - 或文件属 root:root 600（容器以 root 运行），宿主机 junda 无读权限；
        手工查看：ssh ${HOST} 'docker exec pusa-server cat /work/data/users.json'"
  fi

  if ! printf '%s' "${USERS_JSON}" | python3 "${ROOT}/scripts/show-users.py"; then
    warn "解析失败，直接输出原文："
    printf '%s\n' "${USERS_JSON}"
  fi
  exit 0
fi

# —— 0. 探测远端身份：root / 普通用户 / 是否需要 sudo ——
info "连接 ${HOST} …"
REMOTE_UID="$(sshx 'id -u')" || die "ssh 连不上 ${HOST}（确认免密登录、端口 22 可达）"

if [[ "${REMOTE_UID}" == "0" ]]; then
  SUDO=""
  info "远端用户：root"
elif [[ "${NO_SUDO:-0}" == "1" ]]; then
  SUDO=""
  info "远端用户：uid=${REMOTE_UID}（NO_SUDO=1，不用 sudo）"
else
  sshx 'sudo -n true' >/dev/null 2>&1 || die "远端是普通用户（uid=${REMOTE_UID}），且 sudo -n 不可用。
      任选其一：① 给该用户配 NOPASSWD 的 sudo；② 用 root 登录（HOST=root@…）；
              ③ 该用户已在 docker 组且 ${DIR} 可写时，加 NO_SUDO=1。"
  SUDO="sudo -n "
  info "远端用户：uid=${REMOTE_UID}（使用 sudo -n）"
fi

REMOTE_MACHINE="$(sshx 'uname -m')"
case "${REMOTE_MACHINE}" in
  x86_64|amd64)  ARCH="amd64" ;;
  aarch64|arm64) ARCH="arm64" ;;
  *) die "无法识别的服务器架构 ${REMOTE_MACHINE}" ;;
esac
info "服务器架构：${ARCH}"

REMOTE_HOME="$(sshx 'echo "$HOME"')"
[[ -n "${REMOTE_HOME}" ]] || die "取不到远端 \$HOME"

# —— 1. 判断是首次初始化还是升级 ——
REMOTE_ENV="$(sshx "${SUDO}cat ${DIR}/.env 2>/dev/null || true")"
env_of() { printf '%s\n' "${REMOTE_ENV}" | grep -E "^$1=" | head -1 | cut -d= -f2- || true; }

if [[ -n "${REMOTE_ENV}" ]]; then
  BOOTSTRAP=0
  IMAGE_SERVER="$(env_of PUSA_IMAGE_SERVER)"; IMAGE_SERVER="${IMAGE_SERVER:-uba9/pusa-server}"
  NAMESPACE="${IMAGE_SERVER%%/*}"
  PORT="$(env_of PUSA_PORT)"; PORT="${PORT:-8080}"
  info "检测到 ${DIR}/.env → 升级模式"

  # docker 命令前缀：能直接跑就直接跑，否则套 sudo
  if [[ "${REMOTE_UID}" == "0" ]] || sshx 'docker info >/dev/null 2>&1'; then
    DK="docker"
  else
    [[ -n "${SUDO}" ]] || die "远端 docker 需要 root 权限，但你指定了 NO_SUDO=1"
    sshx "${SUDO}docker info >/dev/null 2>&1" || die "远端 docker 不可用（守护进程未启动或权限不足）"
    DK="${SUDO}docker"
  fi
else
  BOOTSTRAP=1
  DK=""
  NAMESPACE="${PREFIX:-uba9}"
  IMAGE_SERVER="${NAMESPACE}/pusa-server"
  PORT="${PORT:-8080}"
  info "未检测到 ${DIR}/.env → 零基础离线初始化"
fi
info "镜像：${IMAGE_SERVER}（命名空间 ${NAMESPACE}）"

# —— 纯远程的快捷动作（都需要已初始化）——
if [[ "${ACTION}" != "deploy" ]]; then
  (( BOOTSTRAP == 0 )) || die "服务器还没初始化（无 ${DIR}/.env），up / status / logs 暂不可用；先跑一次 deploy。"
  compose_cmd() { printf '%sbash -c "cd %s && %s compose %s"' "${SUDO}" "${DIR}" "${DK}" "$*"; }
  case "${ACTION}" in
    status)
      sshx "$(compose_cmd ps)"
      sshx "${DK} inspect -f 'health={{.State.Health.Status}} image={{.Config.Image}}' pusa-server 2>/dev/null || true"
      exit 0 ;;
    logs)
      sshx "${DK} logs -f --tail 100 pusa-server"
      exit 0 ;;
    up)
      info "重新拉起服务器上的现有镜像"
      sshx "${DK} network inspect pusa-net >/dev/null 2>&1 || ${DK} network create pusa-net" \
        || die "无法创建共享网络 pusa-net"
      sshx "$(compose_cmd 'up -d --build --remove-orphans')"
      exit 0 ;;
    *) die "未知动作 ${ACTION}（可用：deploy / up / status / logs）" ;;
  esac
fi

# —— tag 计算：与 scripts/docker-publish.sh 保持一致 ——
if [[ -z "${TAG:-}" ]]; then
  VER="$(awk '
    /^\[package\]/ { in_pkg = 1; next }
    /^\[/ { in_pkg = 0 }
    in_pkg && $0 ~ /^version[[:space:]]*=/ {
      gsub(/"/, "", $0); sub(/^version[[:space:]]*=[[:space:]]*/, "", $0)
      gsub(/[[:space:]]/, "", $0); print $0; exit
    }' desktop/Cargo.toml 2>/dev/null || true)"
  [[ -n "${VER}" ]] || VER="0.0.0"
  SHA="$(git rev-parse --short HEAD 2>/dev/null || echo nogit)"
  DIRTY=""
  if [[ -n "$(git status --porcelain 2>/dev/null | head -1)" ]]; then DIRTY="-dirty"; fi
  TAG="${VER}-${SHA}${DIRTY}"
fi
info "tag：${TAG}"

# —— 2. 构建产物（web + 目标架构 server/.so）——
# 默认智能跳过：dist/server 里的产物比源码新就不再重编（改代码后自动重建）。
#   SKIP_BUILD=1  强制复用现有产物（不检查新旧）
#   REBUILD=1     强制重新构建
BUILT_BIN="dist/server/${ARCH}/server"
BUILT_WEB="dist/server/web/index.html"

# 源码里是否存在比 $1 更新的文件（含依赖 crate 与 vendor 预编译库）
sources_newer_than() {
  local ref="$1" hit=""
  hit="$(find protocol/src shared/src server/src web/src ui/src ui/assets \
              protocol/Cargo.toml shared/Cargo.toml server/Cargo.toml \
              web/Cargo.toml ui/Cargo.toml \
              Cargo.toml Cargo.lock vendor/pusa-core \
              -type f -newer "${ref}" -print -quit 2>/dev/null || true)"
  [[ -n "${hit}" ]]
}

if [[ "${REBUILD:-0}" == "1" ]]; then
  info "强制构建（REBUILD=1）"
  env -u PLATFORMS PLATFORM="linux/${ARCH}" SKIP_WEB="${SKIP_WEB:-0}" MODE="${MODE}" \
    bash scripts/build-server.sh
elif [[ "${SKIP_BUILD:-0}" == "1" ]]; then
  info "跳过构建（SKIP_BUILD=1），复用 dist/server"
  [[ -f "${BUILT_BIN}" && -f "${BUILT_WEB}" ]] \
    || die "dist/server 里缺少 ${ARCH} 或 web 产物，去掉 SKIP_BUILD=1 重新构建"
elif [[ -f "${BUILT_BIN}" && -f "${BUILT_WEB}" ]] \
     && ! sources_newer_than "${BUILT_BIN}" && ! sources_newer_than "${BUILT_WEB}"; then
  info "产物已是最新，跳过构建（源码有改动会自动重建；强制重建用 REBUILD=1）"
  SKIP_BUILD=1
else
  info "构建 ${ARCH} 产物（PLATFORM=linux/${ARCH}）"
  env -u PLATFORMS \
    PLATFORM="linux/${ARCH}" \
    SKIP_WEB="${SKIP_WEB:-0}" \
    MODE="${MODE}" \
    bash scripts/build-server.sh
fi

# —— 3. 本地构建单架构镜像（--load 到本机，不 push）——
# 注意：仅“有同 tag 镜像”不足以复用——镜像可能比刚编出的 web/server 产物还旧。
# 只有镜像创建时间不早于两个产物时才跳过构建，避免把旧 wasm 推上服务器。
IMAGE="${IMAGE_SERVER}:${TAG}"
REUSE_IMAGE=0
if [[ "${SKIP_BUILD:-0}" == "1" && "${REBUILD:-0}" != "1" ]] \
   && docker image inspect "${IMAGE}" >/dev/null 2>&1; then
  IMG_CREATED="$(docker image inspect --format '{{.Created}}' "${IMAGE}" 2>/dev/null || true)"
  if python3 - "${IMG_CREATED}" "${BUILT_BIN}" "${BUILT_WEB}" <<'PY'
import datetime
import os
import re
import sys

created, *paths = sys.argv[1:]
match = re.match(r'(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)(?:\.\d+)?(Z|[+-]\d\d:\d\d)?', created)
if not match:
    raise SystemExit(1)
tz = match.group(2) or '+00:00'
stamp = datetime.datetime.fromisoformat(match.group(1) + ('+00:00' if tz == 'Z' else tz)).timestamp()
raise SystemExit(0 if all(stamp >= os.path.getmtime(p) for p in paths) else 1)
PY
  then
    REUSE_IMAGE=1
  fi
fi
if (( REUSE_IMAGE )); then
  info "本地镜像 ${IMAGE} 比产物新，跳过镜像构建（REBUILD=1 可强制重建）"
else
  info "本地构建镜像（不做多架构、不 push）"
  env -u PLATFORMS \
    PUSH=0 \
    PLATFORM="linux/${ARCH}" \
    TAG="${TAG}" \
    DOCKERHUB_NAMESPACE="${NAMESPACE}" \
    MODE="${MODE}" \
    bash scripts/docker-publish.sh
fi

docker image inspect "${IMAGE}" >/dev/null 2>&1 || die "本地没有镜像 ${IMAGE}"

# —— 4. 打包 + 传到远端 $HOME（不依赖对安装目录的写权限）——
STAMP="$(date +%Y%m%d%H%M%S)"
LOCAL_TAR="${ROOT}/dist/pusa-server-${TAG}-${STAMP}.tar.gz"
REMOTE_TAR="${REMOTE_HOME}/pusa-image.tar.gz"
# 没重建产物时，直接复用同 tag 的上一个包，省掉一次 docker save（几百 MB 写盘）
REUSE_TAR=""
if [[ "${SKIP_BUILD:-0}" == "1" && "${REBUILD:-0}" != "1" ]]; then
  REUSE_TAR="$(ls -1t "${ROOT}/dist"/pusa-server-"${TAG}"-*.tar.gz 2>/dev/null | head -1 || true)"
fi
if [[ -n "${REUSE_TAR}" ]]; then
  LOCAL_TAR="${REUSE_TAR}"
  info "复用已有镜像包 $(basename "${LOCAL_TAR}")（$(du -h "${LOCAL_TAR}" | awk '{print $1}')）"
else
  info "打包镜像 → $(basename "${LOCAL_TAR}")"
  docker save "${IMAGE}" | gzip -1 > "${LOCAL_TAR}"
fi
info "包大小 $(du -h "${LOCAL_TAR}" | awk '{print $1}')，开始传输到 ${REMOTE_TAR}"

if command -v rsync >/dev/null 2>&1 && sshx 'command -v rsync >/dev/null 2>&1' 2>/dev/null; then
  # rsync 可续传，断线后重跑同一条命令即可接着传
  rsync -P --partial --inplace -e "ssh ${SSH_OPTS}" "${LOCAL_TAR}" "${HOST}:pusa-image.tar.gz"
else
  warn "远端没有 rsync，退回 scp（不可续传）"
  scp ${SCP_OPTS} "${LOCAL_TAR}" "${HOST}:pusa-image.tar.gz"
fi

# —— 5a. 零基础：用离线包跑一次 server-install.sh（建目录 / 装 Docker / 生成 .env + compose）——
if (( BOOTSTRAP )); then
  INSTALL_REMOTE="${REMOTE_HOME}/pusa-install.sh"
  info "上传安装脚本 → ${INSTALL_REMOTE}"
  scp ${SCP_OPTS} scripts/server-install.sh "${HOST}:pusa-install.sh"

  info "离线初始化（不拉 registry）"
  if ! sshx "${SUDO}bash ${INSTALL_REMOTE} --dir ${DIR} --local-image ${REMOTE_TAR} --tag ${TAG} --prefix ${NAMESPACE} --platform linux/${ARCH} --port ${PORT} --no-openai"; then
    sshx "rm -f ${INSTALL_REMOTE}" >/dev/null 2>&1 || true
    die "离线初始化失败，见上面的输出"
  fi
  sshx "rm -f ${INSTALL_REMOTE}" >/dev/null 2>&1 || true

  # 回读初始化后的实际配置，用于结尾提示
  REMOTE_ENV="$(sshx "${SUDO}cat ${DIR}/.env 2>/dev/null || true")"
  PORT="$(env_of PUSA_PORT)"; PORT="${PORT:-8080}"

  echo
  echo "————————————————————————————————————————"
  echo " 已在线完成零基础初始化：${IMAGE}"
  echo " 服务器： ${HOST}:${DIR}"
  echo " 访问：   http://<服务器IP>:${PORT}"
echo " ERP 插件： 登录后从「我的扩展」打开，或访问 http://<服务器IP>:${PORT}/v1/plugins/factory-erp-ai/ui/"
  echo " 下一步： 在 ${DIR}/.env 里填 OPENAI_API_KEY（当前为空），然后 deploy-ssh up"
  echo " 管理员： 用户名 admin，密码在 ${DIR}/data/users.json（权限 600）"
  echo " 状态：   HOST=${HOST} bash scripts/deploy-ssh.sh status"
  echo "————————————————————————————————————————"
  if [[ "${KEEP_TAR:-1}" != "1" ]]; then
    rm -f "${LOCAL_TAR}"
  fi
  exit 0
fi

# —— 5b. 升级：加载镜像 + 改 .env + 重建容器 ——
# 远端脚本单独成文件传过去，避免 sudo/bash -c 的层层转义问题。
REMOTE_SH="$(mktemp -t pusa-deploy)"
trap 'rm -f "${REMOTE_SH}"' EXIT
{
  printf 'set -euo pipefail\n\n'
  printf 'DK=%q\nSUDO=%q\nDIR=%q\nTAR=%q\nIMAGE_SERVER=%q\nARCH=%q\nTAG=%q\nPUSA_ERP_SA_PASSWORD=%q\nPUSA_EXTENSIONS_HOST_DIR=%q\nPUSA_PLUGIN_UPSTREAM_HOSTS=%q\nPUSA_PLUGIN_SERVICE_TOKEN=%q\nPUSA_PLUGIN_SERVICE_TOKENS=%q\nOPENAI_API_KEY=%q\nOPENAI_BASE_URL=%q\n\n' \
    "${DK}" "${SUDO}" "${DIR}" "${REMOTE_TAR}" "${IMAGE_SERVER}" "${ARCH}" "${TAG}" "${PUSA_ERP_SA_PASSWORD}" "${PUSA_EXTENSIONS_HOST_DIR}" "${PUSA_PLUGIN_UPSTREAM_HOSTS}" "${PUSA_PLUGIN_SERVICE_TOKEN}" "${PUSA_PLUGIN_SERVICE_TOKENS}" "${OPENAI_API_KEY}" "${OPENAI_BASE_URL}"
  cat <<'REMOTE'
echo "==> docker load"
gunzip -c "${TAR}" | ${DK} load
rm -f "${TAR}"

echo "==> 同步 .env（IMAGE_TAG / PUSA_PLATFORM / PUSA_IMAGE_SERVER）"
TMP_ENV="$(mktemp)"
trap 'rm -f "${TMP_ENV}"' EXIT
${SUDO}cat "${DIR}/.env" > "${TMP_ENV}"

set_env() {
  local k="$1" v="$2"
  if grep -q "^${k}=" "${TMP_ENV}"; then
    awk -v k="${k}" -v v="${v}" 'BEGIN{FS=OFS="="} $1==k{print k "=" v; next} {print}' "${TMP_ENV}" > "${TMP_ENV}.new"
    mv "${TMP_ENV}.new" "${TMP_ENV}"
  else
    printf '%s=%s\n' "${k}" "${v}" >> "${TMP_ENV}"
  fi
}
set_env PUSA_IMAGE_SERVER "${IMAGE_SERVER}"
set_env PUSA_PLATFORM "linux/${ARCH}"
set_env IMAGE_TAG "${TAG}"
set_env PUSA_ERP_SA_PASSWORD "${PUSA_ERP_SA_PASSWORD}"
set_env PUSA_PLUGIN_UPSTREAM_HOSTS "${PUSA_PLUGIN_UPSTREAM_HOSTS}"
set_env PUSA_PLUGIN_SERVICE_TOKEN "${PUSA_PLUGIN_SERVICE_TOKEN}"
set_env PUSA_PLUGIN_SERVICE_TOKENS "${PUSA_PLUGIN_SERVICE_TOKENS}"
if [[ -n "${OPENAI_API_KEY}" ]]; then
  set_env OPENAI_API_KEY "${OPENAI_API_KEY}"
fi
if [[ -n "${OPENAI_BASE_URL}" ]]; then
  set_env OPENAI_BASE_URL "${OPENAI_BASE_URL}"
fi
if [[ -n "${PUSA_EXTENSIONS_HOST_DIR}" ]]; then
  set_env PUSA_EXTENSIONS_HOST_DIR "${PUSA_EXTENSIONS_HOST_DIR}"
fi

${SUDO}cp "${TMP_ENV}" "${DIR}/.env"
${SUDO}chmod 600 "${DIR}/.env"

echo "==> 确保共享网络 pusa-net"
${DK} network inspect pusa-net >/dev/null 2>&1 || ${DK} network create pusa-net

echo "==> 重建容器"
${DK} rm -f pusa-web >/dev/null 2>&1 || true
${SUDO}bash -c "cd ${DIR} && ${DK} compose up -d --build --pull never --remove-orphans --force-recreate"

echo "==> 等待 healthy"
st=""
for _ in $(seq 1 90); do
  st="$(${DK} inspect -f '{{.State.Health.Status}}' pusa-server 2>/dev/null || echo starting)"
  if [[ "${st}" == "healthy" ]]; then break; fi
  if [[ "${st}" == "unhealthy" ]]; then ${DK} logs --tail 40 pusa-server || true; exit 1; fi
  sleep 2
done
if [[ "${st}" == "healthy" ]]; then
  if ${DK} exec pusa-server python3 -c "import urllib.request; urllib.request.urlopen('http://127.0.0.1/health', timeout=3)" >/dev/null 2>&1; then
    echo "==> 健康检查通过（Caddy → server）"
  else
    echo "!! /health 校验失败，看日志：${DK} logs pusa-server" >&2
  fi
else
  echo "!! 180s 内未 healthy，看日志：${DK} logs -f pusa-server" >&2
fi

echo "==> 当前保留的 pusa-server 镜像 tag："
${DK} images --format '  {{.Repository}}:{{.Tag}}  {{.Size}}' | grep pusa-server || true
REMOTE
} > "${REMOTE_SH}"

info "上传最新 docker-compose.yml（包含插件代理端口与白名单）"
REMOTE_COMPOSE="${REMOTE_HOME}/pusa-docker-compose.yml"
scp ${SCP_OPTS} docker/docker-compose.yml "${HOST}:${REMOTE_COMPOSE}"
sshx "${SUDO}cp '${REMOTE_COMPOSE}' '${DIR}/docker-compose.yml'"

info "服务器加载镜像并重启"
sshx 'bash -s' < "${REMOTE_SH}"

echo
echo "————————————————————————————————————————"
echo " 已部署 ${IMAGE}"
echo " 服务器： ${HOST}:${DIR}"
echo " 访问：   http://<服务器IP>:${PORT}"
echo " ERP 插件： 登录后从「我的扩展」打开，或访问 http://<服务器IP>:${PORT}/v1/plugins/factory-erp-ai/ui/"
echo " 状态：   HOST=${HOST} bash scripts/deploy-ssh.sh status"
echo " 日志：   HOST=${HOST} bash scripts/deploy-ssh.sh logs"
echo " 回滚：   把 ${DIR}/.env 的 IMAGE_TAG 改回旧 tag，再执行 deploy-ssh up"
echo "————————————————————————————————————————"

if [[ "${KEEP_TAR:-1}" != "1" ]]; then
  rm -f "${LOCAL_TAR}"
fi