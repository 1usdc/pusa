#!/usr/bin/env bash
# 构建并推送服务器单镜像（前端 + Caddy + API）到 Docker Hub，默认 amd64 + arm64 多架构。
#
# 产物缺失时会自动调用 build-server.sh 构建，无需手工逐架构执行。
#
# 用法：
#   just docker-publish                              # 推 amd64+arm64，:<版本>-<sha> 与 :latest
#   PLATFORMS=linux/amd64 just docker-publish        # 只推指定架构
#   TAG=v1 just docker-publish                       # 自定义 tag
#   PUSH=0 PLATFORM=linux/amd64 bash scripts/docker-publish.sh  # 本地单架构构建验证
#   DOCKER_BUILD_NETWORK=bridge just docker-publish             # 不用 host 网络（如 CI 直连环境）
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

NAMESPACE="${DOCKERHUB_NAMESPACE:-uba9}"
PLATFORM="${PLATFORM:-linux/amd64}"                       # 仅 PUSH=0 本地构建使用
PLATFORMS="${PLATFORMS:-linux/amd64,linux/arm64}"         # 推送时的多架构列表
PUSH="${PUSH:-1}"
DIST="${DIST:-${ROOT}/dist/server}"
# 本机 Clash/Mihomo fake-ip 会让 buildx bridge 网络里的 apt 连不上 198.18.x.x，
# 默认复用宿主机网络；设为 bridge 可关闭。
DOCKER_BUILD_NETWORK="${DOCKER_BUILD_NETWORK:-host}"

IFS=',' read -ra PLATFORM_LIST <<< "${PLATFORMS}"
for p in "${PLATFORM_LIST[@]}"; do
  case "${p}" in
    linux/amd64|linux/arm64) ;;
    *) echo "error: 不支持的 PLATFORMS=${PLATFORMS}（只用 linux/amd64、linux/arm64）" >&2; exit 1 ;;
  esac
done

# —— 产物：缺失就调用一次 build-server（默认双架构），构建后仍缺才报错 ——
if (( PUSH )); then
  CHECK_PLATFORMS=("${PLATFORM_LIST[@]}")
  BUILD_PLATFORMS="${PLATFORMS}"
else
  CHECK_PLATFORMS=("${PLATFORM}")
  BUILD_PLATFORMS="${PLATFORM}"
fi

need_build=0
[[ -e "${DIST}/web/index.html" ]] || need_build=1
for p in "${CHECK_PLATFORMS[@]}"; do
  arch="${p##*/}"
  for f in server libpusa_core.so; do
    [[ -e "${DIST}/${arch}/${f}" ]] || need_build=1
  done
done
if (( need_build )); then
  echo "==> 自动构建产物（PLATFORMS=${BUILD_PLATFORMS}）"
  env -u PLATFORM OUT_DIR="${DIST}" PLATFORMS="${BUILD_PLATFORMS}" \
    bash "${ROOT}/scripts/build-server.sh"
fi

missing=0
for p in "${CHECK_PLATFORMS[@]}"; do
  arch="${p##*/}"
  for f in server libpusa_core.so; do
    if [[ ! -e "${DIST}/${arch}/${f}" ]]; then
      echo "error: 构建后仍缺少 ${DIST}/${arch}/${f}" >&2
      missing=1
    fi
  done
done
if [[ ! -e "${DIST}/web/index.html" ]]; then
  echo "error: 构建后仍缺少 ${DIST}/web/index.html" >&2
  missing=1
fi
(( missing == 0 )) || exit 1

# —— tag：<desktop 版本>-<git sha>[-dirty]，便于回滚时对得上代码 ——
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

echo "==> 仓库: ${NAMESPACE}"
echo "==> 平台: $([[ "${PUSH}" == "1" ]] && echo "${PLATFORMS}" || echo "${PLATFORM}")"
echo "==> 标签: ${TAG}"
echo "==> 推送: $([[ "${PUSH}" == "1" ]] && echo 是 || echo 否（仅本地构建）)"
echo ""

build_image() {
  local name="$1" dockerfile="$2"
  local plat="$([[ "${PUSH}" == "1" ]] && echo "${PLATFORMS}" || echo "${PLATFORM}")"
  local -a args=(buildx build --platform "${plat}" -f "${dockerfile}"
    -t "${NAMESPACE}/${name}:${TAG}" --provenance=false)
  if [[ -n "${DOCKER_BUILD_NETWORK}" ]]; then
    args+=(--network "${DOCKER_BUILD_NETWORK}")
  fi

  # latest 只在推送到默认 tag 时覆盖，避免用旧产物把 latest 往回退。
  if [[ "${PUSH}" == "1" && -z "${TAG_IS_OLD:-}" ]]; then
    args+=(-t "${NAMESPACE}/${name}:latest")
  fi

  if [[ "${PUSH}" == "1" ]]; then
    args+=(--push)
  else
    # --load 只支持单平台，正好这里的 PLATFORM 就是单平台。
    args+=(--load)
  fi

  echo "==> 构建 ${name}（${dockerfile}，${plat}）"
  docker "${args[@]}" .
  echo "    ✓ ${NAMESPACE}/${name}:${TAG}"
  echo ""
}

build_image pusa-server docker/Dockerfile.server

if [[ "${PUSH}" != "1" ]]; then
  echo "已完成本地构建（未推送）。推送用：just docker-publish"
  exit 0
fi

cat <<EOF
已推送多架构镜像：
  ${NAMESPACE}/pusa-server:${TAG}
  ${NAMESPACE}/pusa-server:latest

服务器升级（自动检测，无需 --upgrade）：
  sudo bash server-install.sh --tag ${TAG}
EOF
