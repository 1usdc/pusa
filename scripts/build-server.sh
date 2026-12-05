#!/usr/bin/env bash
# 构建服务器版产物 → dist/server/{server, web/, libpusa_core.so, amd64/, arm64/}
#
# 分工：
#   - web（wasm）：在宿主机用 dx 构建，产物与架构无关，可直接复用；
#   - server + 闭源核心（.so）：必须在 Linux 里编译（cargo 交叉链接到 linux 太脆），
#     非 Linux 宿主机自动走 Docker。
#
# 用法：
#   bash scripts/build-server.sh                    # 默认 linux/amd64
#   PLATFORM=linux/arm64 bash scripts/build-server.sh
#   OUT_DIR=/tmp/out bash scripts/build-server.sh
#   SKIP_WEB=1 bash scripts/build-server.sh        # 复用已有 web 产物，只重编 server/.so
#
# 多架构镜像需各架构跑一次；web(wasm) 与架构无关，可用 SKIP_WEB=1 避免重复构建。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

PLATFORM="${PLATFORM:-linux/amd64}"
case "$PLATFORM" in
  linux/arm64|linux/aarch64) TRIPLE="aarch64-unknown-linux-gnu"; ARCH="arm64" ;;
  linux/amd64|linux/x86_64|"") TRIPLE="x86_64-unknown-linux-gnu"; ARCH="amd64" ;;
  *) echo "error: 不支持的 PLATFORM=$PLATFORM" >&2; exit 1 ;;
esac
OUT="${OUT_DIR:-${ROOT}/dist/server}"
OUT_REL="${OUT#${ROOT}/}"
IMAGE="${PUSA_BUILD_IMAGE:-rust:1.96-bookworm}"

if [[ "${SKIP_WEB:-0}" == "1" && -f "${OUT}/web/index.html" ]]; then
  echo "==> 1/3 复用 Web 前端（${OUT}/web）"
  WEB_OUT="${OUT}/web"
else
  echo "==> 1/3 构建 Web 前端（wasm，与架构无关）"
  if ! command -v dx >/dev/null 2>&1; then
    echo "error: 缺少 dx（dioxus-cli）：curl -sSL http://dioxus.dev/install.sh | sh" >&2
    exit 1
  fi
  (cd web && dx build --release --platform web --features same-origin-api)
  WEB_OUT="target/dx/web/release/web/public"
  [[ -f "${WEB_OUT}/index.html" ]] || {
    echo "error: 未找到 ${WEB_OUT}/index.html" >&2
    exit 1
  }
fi

echo "==> 2/3 构建 server + libpusa_core.so（${PLATFORM} / ${TRIPLE}）"
mkdir -p "${OUT}"
if [[ "$(uname -s)" == "Linux" ]]; then
  (cd pusa-core && cargo build --release)
  cargo build --release -p server
  # 先删再拷：原地覆盖一个曾被 dlopen 映射过的 .so 可能留下坏 inode。
  rm -f "${OUT}/libpusa_core.so"
  cp -f "pusa-core/target/release/libpusa_core.so" "${OUT}/libpusa_core.so"
  cp -f "target/release/server" "${OUT}/server"
else
  command -v docker >/dev/null 2>&1 || {
    echo "error: 当前是 $(uname -s)，需要 docker 才能在 Linux 里编译 server" >&2
    exit 1
  }
  # 用非 login shell：bash -l 会重读 /etc/profile，丢掉镜像 PATH 里的 /usr/local/cargo/bin
  docker run --rm --platform "${PLATFORM}" \
    -e OUT_REL="${OUT_REL}" \
    -v "${ROOT}":/src -w /src \
    "${IMAGE}" \
    bash -c '
      set -euo pipefail
      apt-get update -qq && apt-get install -y -qq pkg-config libssl-dev >/dev/null
      (cd pusa-core && cargo build --release)
      cargo build --release -p server
      BUILD_OUT="/src/${OUT_REL}"
      mkdir -p "${BUILD_OUT}"
      rm -f "${BUILD_OUT}/libpusa_core.so"
      cp -f pusa-core/target/release/libpusa_core.so "${BUILD_OUT}/libpusa_core.so"
      cp -f target/release/server "${BUILD_OUT}/server"
    '
fi

# 多架构镜像按 TARGETARCH 从对应目录取二进制；平铺文件保留给裸跑和旧脚本。
ARCH_DIR="${OUT}/${ARCH}"
mkdir -p "${ARCH_DIR}"
rm -f "${ARCH_DIR}/server" "${ARCH_DIR}/libpusa_core.so"
cp -f "${OUT}/server" "${ARCH_DIR}/server"
cp -f "${OUT}/libpusa_core.so" "${ARCH_DIR}/libpusa_core.so"

echo "==> 3/3 组装 ${OUT}"
rm -rf "${OUT}/web"
mkdir -p "${OUT}/web"
cp -R "${WEB_OUT}/." "${OUT}/web/"

cat <<EOF

完成：
  ${OUT}/server
  ${OUT}/web/
  ${OUT}/libpusa_core.so     # 必须与 server 同目录（shared 用 libloading 按 exe 目录查找）
  ${OUT}/${ARCH}/server     # 多架构镜像用（Dockerfile 按 TARGETARCH 选择）
  ${OUT}/${ARCH}/libpusa_core.so

启动：
  cd ${OUT}
  PUSA_USERS='alice:token-a,bob:token-b' \\
  PUSA_DATA_DIR=./data PUSA_WEB_DIR=./web \\
  PUSA_DISABLED_TOOLS=exec_bash \\
  OPENAI_API_KEY=sk-... BIND_ADDR=0.0.0.0:8787 ./server
EOF