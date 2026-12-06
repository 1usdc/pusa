#!/usr/bin/env bash
# 预构建 Rust 构建镜像，省掉每次 build-server 在容器里 apt-get 的时间。
#
# 用法：
#   bash scripts/builder-image.sh            # 默认 rust:1.96
#   RUST_VERSION=1.96 bash scripts/builder-image.sh
#
# 之后：
#   PUSA_BUILD_IMAGE=pusa-rust-builder:1.96 just build-server
set -euo pipefail

RUST_VERSION="${RUST_VERSION:-1.96}"
TAG="pusa-rust-builder:${RUST_VERSION}"

echo "==> 构建 ${TAG}（rust:${RUST_VERSION}-bookworm + pkg-config + libssl-dev）"
docker build -t "${TAG}" - <<EOF
FROM rust:${RUST_VERSION}-bookworm
ENV CARGO_NET_GIT_FETCH_WITH_CLI=true
RUN apt-get update \\
 && apt-get install -y --no-install-recommends pkg-config libssl-dev ca-certificates \\
 && rm -rf /var/lib/apt/lists/*
EOF

echo "==> 完成。用：PUSA_BUILD_IMAGE=${TAG} just build-server"