#!/usr/bin/env bash
# 打包 pusa-core 的 Linux 产物 → vendor/pusa-core/x86_64-unknown-linux-gnu/libpusa_core.so
#
# 两种路径：
#  1. 本机就是 Linux：直接 `just pack`（TARGET 由脚本给出）；
#  2. macOS / Windows 开发机：用 Docker 里的 rust 镜像原生编译（交叉链接太容易踩坑）。
#
# 用法：
#   bash scripts/pusa-core-pack-linux.sh                  # 默认 x86_64
#   bash scripts/pusa-core-pack-linux.sh aarch64-unknown-linux-gnu
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TRIPLE="${1:-x86_64-unknown-linux-gnu}"
CORE="$ROOT/pusa-core"
VENDOR="$ROOT/vendor/pusa-core/$TRIPLE"

if [[ ! -d "$CORE" ]]; then
  echo "error: 缺少 $CORE（闭源核心源码不在本仓库）" >&2
  exit 1
fi

write_pack_info() {
  local rustc_info="$1"
  mkdir -p "$VENDOR"
  {
    echo "triple=$TRIPLE"
    echo "lib=libpusa_core.so"
    echo "packed_at=$(date -u +%Y%m%dT%H%M%SZ)"
    echo "$rustc_info"
  } > "$VENDOR/PACK_INFO.txt"
}

HOST_OS="$(uname -s)"
HOST_ARCH="$(uname -m)"

if [[ "$HOST_OS" == "Linux" ]]; then
  echo "==> 本机 Linux 原生编译 ($TRIPLE)"
  cd "$CORE"
  TARGET="$TRIPLE" just pack
  exit 0
fi

# ---- 非 Linux：走 Docker ----
if ! command -v docker >/dev/null 2>&1; then
  cat >&2 <<EOF
error: 当前是 $HOST_OS，无法直接产出 Linux 二进制，且未检测到 docker。
  可选：
    1) 安装 Docker Desktop 后重跑；
    2) 在 Linux 机器 / CI 上执行：cd pusa-core && TARGET=$TRIPLE just pack；
    3) 只做 macOS 部署时忽略本步骤。
EOF
  exit 1
fi

IMAGE="${PUSA_BUILD_IMAGE:-rust:1.96-bookworm}"
echo "==> Docker 编译 ($IMAGE, $TRIPLE)"

# 说明：镜像本身就是 amd64 linux-gnu，默认 target == 目标，无需 --target。
# 若目标为 aarch64，则需镜像内具备对应交叉工具链（本脚本只覆盖同架构）。
# 用非 login shell：bash -l 会重读 /etc/profile，丢掉镜像 PATH 里的 /usr/local/cargo/bin
docker run --rm \
  -v "$ROOT":/work \
  -w /work/pusa-core \
  -e CARGO_TARGET_DIR=/work/pusa-core/target \
  "$IMAGE" \
  bash -c '
    set -euo pipefail
    apt-get update -qq && apt-get install -y -qq pkg-config >/dev/null
    cargo build --release
    cp -f target/release/libpusa_core.so /work/.tmp-libpusa_core.so
    rustc -vV > /work/.tmp-rustc-info.txt
  '

mkdir -p "$VENDOR"
rm -f "$VENDOR/libpusa_core.so"
mv -f "$ROOT/.tmp-libpusa_core.so" "$VENDOR/libpusa_core.so"
write_pack_info "$(cat "$ROOT/.tmp-rustc-info.txt")"
rm -f "$ROOT/.tmp-rustc-info.txt"

echo "installed: $VENDOR/libpusa_core.so"
echo "提示：产物来自 Linux 容器，宿主机 cargo check 不会用到它（但部署时会被 shared 加载）。"