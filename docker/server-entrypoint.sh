#!/usr/bin/env bash
# 单容器同时跑后端 API 与 Caddy：任一进程退出则整个容器退出，由 Docker 重启策略拉起。
set -euo pipefail

/work/server &
server_pid=$!

caddy run --config /etc/caddy/Caddyfile --adapter caddyfile &
caddy_pid=$!

cleanup() {
  kill "$server_pid" "$caddy_pid" 2>/dev/null || true
  wait "$server_pid" 2>/dev/null || true
  wait "$caddy_pid" 2>/dev/null || true
}
trap cleanup EXIT INT TERM

status=0
wait -n "$server_pid" "$caddy_pid" || status=$?

# 后端退出视为致命：不能只留 Caddy 在跑却让健康检查误判为可用。
if ! kill -0 "$server_pid" 2>/dev/null; then
  echo "pusa-server 后端已退出" >&2
  exit 1
fi

exit "$status"
