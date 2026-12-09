#!/usr/bin/env bash
# 构建服务器版产物 → dist/server/{server, web/, libpusa_core.so, amd64/, arm64/}
# 默认一次构建 amd64 + arm64 两种架构，web(wasm) 只构建一次。
#
# 分工：
#   - web（wasm）：在宿主机用 dx 构建，产物与架构无关，可复用；
#   - server + 闭源核心（.so）：在匹配架构的 Linux 里编译，非本机架构自动走 Docker。
#
# 用法：
#   bash scripts/build-server.sh                         # 默认 amd64 + arm64
#   PLATFORMS=linux/amd64 bash scripts/build-server.sh   # 只构建指定架构
#   PLATFORM=linux/arm64 bash scripts/build-server.sh    # 兼容旧变量，只构建一个架构
#   OUT_DIR=/tmp/out bash scripts/build-server.sh
#   SKIP_WEB=1 bash scripts/build-server.sh              # 复用已有 web 产物
#   NO_FORCE=1 bash scripts/build-server.sh              # 关闭默认强制重编译（复用 Cargo 缓存）
#   bash scripts/build-server.sh fast                    # fast：不清缓存 + sccache + [profile.release-fast]
# 默认 FORCE=1：先清 Cargo/dx 缓存和旧 web 产物，避免拿到过期 wasm/二进制。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

OUT="${OUT_DIR:-${ROOT}/dist/server}"
OUT_REL="${OUT#${ROOT}/}"
IMAGE="${PUSA_BUILD_IMAGE:-rust:1.96-bookworm}"

# 默认 full：清掉 Cargo/dx 缓存和旧 web 产物，避免“源码没变”的假命中。
# fast：保留 Cargo 目标缓存，并用 sccache 加速宿主机侧的 Rust 编译（dx build）。
# 需要复用缓存但不用 sccache 时可设 NO_FORCE=1；只复用 web 时仍可用 SKIP_WEB=1。
MODE="${1:-${MODE:-full}}"
if [[ "${MODE}" == "fast" ]]; then
  FORCE=0
  if ! command -v sccache >/dev/null 2>&1; then
    echo "error: fast 模式需要 sccache，但未在 PATH 中找到（command -v sccache）" >&2
    exit 1
  fi
  export RUSTC_WRAPPER=sccache
  export SCCACHE_DIR="${SCCACHE_DIR:-${HOME}/.cache/sccache}"
  echo "==> fast 模式：保留 Cargo 缓存，RUSTC_WRAPPER=sccache（缓存目录 ${SCCACHE_DIR}）"
else
  FORCE="${FORCE:-1}"
fi

# profile：fast 用 [profile.release-fast]，默认用 release。
if [[ "${MODE}" == "fast" ]]; then
  CARGO_PROFILE_ARGS=(--profile release-fast)
  PROFILE_FLAG="--profile release-fast"
  PROFILE_DIR="release-fast"
  DX_PROFILE_ARGS=(--profile release-fast)
else
  CARGO_PROFILE_ARGS=(--release)
  PROFILE_FLAG="--release"
  PROFILE_DIR="release"
  DX_PROFILE_ARGS=(--release)
fi
# dx 0.7 即使 --profile release-fast，产物目录仍是 target/dx/web/release/
WEB_OUT="target/dx/web/release/web/public"

if [[ "${FORCE}" == "1" ]]; then
  echo "==> 强制重编译（FORCE=1；NO_FORCE=1 可关闭）"
  cargo clean --workspace 2>/dev/null || true
  cargo clean --manifest-path pusa-core/Cargo.toml 2>/dev/null || true
  if [[ "${SKIP_WEB:-0}" != "1" ]]; then
    rm -rf "${OUT}/web" "${ROOT}/target/dx/web/release"
  fi
fi

if [[ -n "${PLATFORM:-}" ]]; then
  PLATFORMS="${PLATFORM}"
else
  PLATFORMS="${PLATFORMS:-linux/amd64,linux/arm64}"
fi

IFS=',' read -ra RAW_PLATFORMS <<< "${PLATFORMS}"
declare -a PLATFORM_LIST=()
for p in "${RAW_PLATFORMS[@]}"; do
  case "${p}" in
    linux/amd64|linux/x86_64)  PLATFORM_LIST+=("linux/amd64") ;;
    linux/arm64|linux/aarch64) PLATFORM_LIST+=("linux/arm64") ;;
    *) echo "error: 不支持的 PLATFORMS=${PLATFORMS}（只用 linux/amd64、linux/arm64）" >&2; exit 1 ;;
  esac
done

case "$(uname -m)" in
  x86_64|amd64)  HOST_ARCH="amd64" ;;
  aarch64|arm64) HOST_ARCH="arm64" ;;
  *) HOST_ARCH="" ;;
esac

REUSE_WEB=0
if [[ "${SKIP_WEB:-0}" == "1" && -f "${OUT}/web/index.html" ]]; then
  echo "==> 1/2 复用 Web 前端（${OUT}/web）"
  REUSE_WEB=1
else
  echo "==> 1/2 构建 Web 前端（wasm，与架构无关）"
  # Tailwind：已装好 node_modules 就重新生成，否则用已提交的产物继续。
  if [[ -x node_modules/.bin/tailwindcss ]]; then
    npx tailwindcss -i ui/assets/css/app.css -o ui/assets/css/styles.css --minify
  else
    echo "warn: 缺少 node_modules/.bin/tailwindcss，跳过 Tailwind 生成（使用已提交的 ui/assets/css/styles.css）" >&2
  fi
  if ! command -v dx >/dev/null 2>&1; then
    echo "error: 缺少 dx（dioxus-cli）：curl -sSL http://dioxus.dev/install.sh | sh" >&2
    exit 1
  fi
  (cd web && dx build "${DX_PROFILE_ARGS[@]}" --platform web --features same-origin-api)
  [[ -f "${WEB_OUT}/index.html" ]] || {
    echo "error: 未找到 ${WEB_OUT}/index.html" >&2
    exit 1
  }
fi

mkdir -p "${OUT}"
declare -a BUILT=()
FIRST=1
for p in "${PLATFORM_LIST[@]}"; do
  case "${p}" in
    linux/arm64) TRIPLE="aarch64-unknown-linux-gnu"; ARCH="arm64" ;;
    linux/amd64) TRIPLE="x86_64-unknown-linux-gnu";  ARCH="amd64" ;;
  esac

  echo "==> 2/2 构建 server + libpusa_core.so（${p} / ${TRIPLE}）"
  if [[ "$(uname -s)" == "Linux" && -n "${HOST_ARCH}" && "${HOST_ARCH}" == "${ARCH}" ]]; then
    (cd pusa-core && cargo build "${CARGO_PROFILE_ARGS[@]}")
    cargo build "${CARGO_PROFILE_ARGS[@]}" -p server
  else
    command -v docker >/dev/null 2>&1 || {
      echo "error: 构建 ${p} 需要 docker（当前 $(uname -s)/$(uname -m) 与目标架构不同）" >&2
      exit 1
    }
    # 用非 login shell：bash -l 会重读 /etc/profile，丢掉镜像 PATH 里的 /usr/local/cargo/bin
    docker run --rm --platform "${p}" \
      -e OUT_REL="${OUT_REL}" \
      -e PROFILE_FLAG="${PROFILE_FLAG}" \
      -e PROFILE_DIR="${PROFILE_DIR}" \
      -e CARGO_NET_OFFLINE=true \
      -v "${ROOT}":/src \
      -v "${HOME}/.cargo/git:/usr/local/cargo/git" \
      -v "${HOME}/.cargo/registry:/usr/local/cargo/registry" \
      -w /src \
      "${IMAGE}" \
      bash -c '
        set -euo pipefail
        apt-get update -qq && apt-get install -y -qq pkg-config libssl-dev >/dev/null
        # 复用宿主机 cargo 缓存，避免容器内再连 crates.io / GitHub。
        (cd pusa-core && cargo build --offline ${PROFILE_FLAG})
        cargo build --offline ${PROFILE_FLAG} -p server
        BUILD_OUT="/src/${OUT_REL}"
        mkdir -p "${BUILD_OUT}"
        cp -f pusa-core/target/${PROFILE_DIR}/libpusa_core.so "${BUILD_OUT}/libpusa_core.so"
        cp -f target/${PROFILE_DIR}/server "${BUILD_OUT}/server"
      '
  fi

  # 先删再拷：原地覆盖一个曾被 dlopen 映射过的 .so 可能留下坏 inode。
  ARCH_DIR="${OUT}/${ARCH}"
  mkdir -p "${ARCH_DIR}"
  rm -f "${ARCH_DIR}/server" "${ARCH_DIR}/libpusa_core.so"
  cp -f "${OUT}/server" "${ARCH_DIR}/server"
  cp -f "${OUT}/libpusa_core.so" "${ARCH_DIR}/libpusa_core.so"
  if (( FIRST )); then
    rm -f "${OUT}/server" "${OUT}/libpusa_core.so"
    cp -f "${ARCH_DIR}/server" "${OUT}/server"
    cp -f "${ARCH_DIR}/libpusa_core.so" "${OUT}/libpusa_core.so"
    FIRST=0
  fi
  BUILT+=("${ARCH}")
done

if (( ! REUSE_WEB )); then
  echo "==> 组装 ${OUT}/web"
  rm -rf "${OUT}/web"
  mkdir -p "${OUT}/web"
  cp -R "${WEB_OUT}/." "${OUT}/web/"
fi

printf '\n完成：\n'
printf '  %s/web/\n' "${OUT}"
for arch in "${BUILT[@]}"; do
  printf '  %s/%s/server\n' "${OUT}" "${arch}"
  printf '  %s/%s/libpusa_core.so\n' "${OUT}" "${arch}"
done
printf '  %s/server / libpusa_core.so  # 平铺文件取第一个架构，供裸跑/旧脚本使用\n\n' "${OUT}"
