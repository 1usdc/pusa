#!/usr/bin/env bash
# 发版产物体检：`extensions/` 与 `skills/` 是**开发期专用目录**，只活在源码树里，
# 绝不能进安装包。本脚本扫描 bundle 目录，发现即失败，阻断发版流程。
#
# 用法： check-bundle-clean.sh <bundle 路径>   # .app / 解包目录 / NSIS staging 均可
set -euo pipefail

target="${1:?用法: check-bundle-clean.sh <bundle 路径>}"
if [[ ! -e "${target}" ]]; then
	echo "❌ 体检目标不存在：${target}" >&2
	exit 1
fi

hits="$(find "${target}" -type d \( -name extensions -o -name skills \) 2>/dev/null || true)"
if [[ -n "${hits}" ]]; then
	echo "❌ 发版产物里出现了开发期目录（extensions / skills 不应打包）：" >&2
	echo "${hits}" | sed 's/^/   /' >&2
	echo "   检查 Dioxus.toml [bundle].resources、scripts/ 里是否有把源码目录拷进 bundle 的步骤。" >&2
	exit 1
fi

echo "✓ 产物干净（无 extensions / skills）：${target}"
