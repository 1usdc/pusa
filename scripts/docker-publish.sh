#!/usr/bin/env bash
# 构建并推送服务器单镜像（前端 + Caddy + API）到 Docker Hub，默认 amd64 + arm64 多架构。
#
# 前置：分别构建两种架构的产物：
#   just build-server                       # amd64 → dist/server/amd64/
#   PLATFORM=linux/arm64 just build-server  # arm64 → dist/server/arm64/
#
# 用法：
#   just docker-publish                              # 推 amd64+arm64，:<版本>-<sha> 与 :latest
#   PLATFORMS=linux/amd64 just docker-publish        # 只推指定架构
#   TAG=v1 just docker-publish                       # 自定义 tag
#   PUSH=0 PLATFORM=linux/amd64 bash scripts/docker-publish.sh  # 本地单架构构建验证
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

NAMESPACE="${DOCKERHUB_NAMESPACE:-uba9}"
PLATFORM="${PLATFORM:-linux/amd64}"                       # 仅 PUSH=0 本地构建使用
PLATFORMS="${PLATFORMS:-linux/amd64,linux/arm64}"         # 推送时的多架构列表
PUSH="${PUSH:-1}"
DIST="${DIST:-${ROOT}/dist/server}"

IFS=',' read -ra PLATFORM_LIST <<< "${PLATFORMS}"
for p in "${PLATFORM_LIST[@]}"; do
  case "${p}" in
    linux/amd64|linux/arm64) ;;
    *) echo "error: 不支持的 PLATFORMS=${PLATFORMS}（只用 linux/amd64、linux/arm64）" >&2; exit 1 ;;
  esac
done

# —— 产物检查：漏一个就会在镜像里炸，不如在这里炸 ——
missing=0
if [[ ! -e "${DIST}/web/index.html" ]]; then
  echo "缺少 ${DIST}/web/index.html" >&2
  missing=1
fi
if (( PUSH )); then
  CHECK_PLATFORMS=("${PLATFORM_LIST[@]}")
else
  CHECK_PLATFORMS=("${PLATFORM}")
fi
for p in "${CHECK_PLATFORMS[@]}"; do
  arch="${p##*/}"
  for f in server libpusa_core.so; do
    if [[ ! -e "${DIST}/${arch}/${f}" ]]; then
      echo "缺少 ${DIST}/${arch}/${f}" >&2
      missing=1
    fi
  done
done
if (( missing )); then
  echo "" >&2
  echo "请先构建对应架构产物：" >&2
  for p in "${CHECK_PLATFORMS[@]}"; do
    echo "  PLATFORM=${p} just build-server" >&2
  done
  echo "（Dockerfile 按 TARGETARCH 从 dist/server/<arch>/ 取二进制）" >&2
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
echo "==> 平台: $([[ "${PUSH}" == "1" ]] && echo "${PLATFORMS}" || echo "${PLATFORM}")"
echo "==> 标签: ${TAG}"
echo "==> 推送: $([[ "${PUSH}" == "1" ]] && echo 是 || echo 否（仅本地构建）)"
echo ""

build_image() {
  local name="$1" dockerfile="$2"
  local plat="$([[ "${PUSH}" == "1" ]] && echo "${PLATFORMS}" || echo "${PLATFORM}")"
  local -a args=(buildx build --platform "${plat}" -f "${dockerfile}"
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
