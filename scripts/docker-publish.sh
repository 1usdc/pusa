#!/usr/bin/env bash
# 构建并推送服务器镜像到 Docker Hub（也适用任意 registry，改 DOCKERHUB_NAMESPACE 即可）。
#
# 前置：先 `PLATFORM=... just build-server` 产出 dist/server/{server,web/,libpusa_core.so}
#
# 用法：
#   just docker-publish                      # 默认 linux/arm64，推 :<版本>-<sha> 与 :latest
#   PLATFORM=linux/amd64 just docker-publish
#   TAG=v1 just docker-publish               # 自定义 tag
#   PUSH=0 bash scripts/docker-publish.sh    # 只构建不推送（本地验证）
#   ONLY=server bash scripts/docker-publish.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

NAMESPACE="${DOCKERHUB_NAMESPACE:-uba9}"
PLATFORM="${PLATFORM:-linux/arm64}"
PUSH="${PUSH:-1}"
ONLY="${ONLY:-}"
DIST="${DIST:-${ROOT}/dist/server}"

case "${PLATFORM}" in
  linux/arm64|linux/amd64|linux/arm/v7) ;;
  *) echo "error: 不支持的 PLATFORM=${PLATFORM}（只用 linux/arm64 或 linux/amd64）" >&2; exit 1 ;;
esac

# —— 产物检查：漏一个就会在镜像里炸，不如在这里炸 ——
missing=0
for f in server libpusa_core.so web/index.html; do
  [[ -e "${DIST}/${f}" ]] || { echo "缺少 ${DIST}/${f}" >&2; missing=1; }
done
if (( missing )); then
  echo "" >&2
  echo "请先构建产物：  PLATFORM=${PLATFORM} just build-server" >&2
  echo "（dist/server 里的二进制必须是 ${PLATFORM} 架构，mac 产物进镜像会 exec format error）" >&2
  exit 1
fi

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
echo "==> 平台: ${PLATFORM}"
echo "==> 标签: ${TAG}"
echo "==> 推送: $([[ "${PUSH}" == "1" ]] && echo 是 || echo 否（仅本地构建）)"
echo ""

build_image() {
  local name="$1" dockerfile="$2"
  local -a args=(buildx build --platform "${PLATFORM}" -f "${dockerfile}"
    -t "${NAMESPACE}/${name}:${TAG}" --provenance=false)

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

  echo "==> 构建 ${name}（${dockerfile}）"
  docker "${args[@]}" .
  echo "    ✓ ${NAMESPACE}/${name}:${TAG}"
  echo ""
}

if [[ "${ONLY}" != "web" ]]; then
  build_image pusa-server docker/Dockerfile.server
fi
if [[ "${ONLY}" != "server" ]]; then
  build_image pusa-web docker/Dockerfile.web
fi

if [[ "${PUSH}" != "1" ]]; then
  echo "已完成本地构建（未推送）。推送用：just docker-publish"
  exit 0
fi

cat <<EOF
已推送：
  ${NAMESPACE}/pusa-server:${TAG}
  ${NAMESPACE}/pusa-web:${TAG}

服务器升级：
  sudo bash server-install.sh --upgrade --tag ${TAG}
EOF