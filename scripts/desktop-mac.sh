#!/usr/bin/env bash
# 本机 macOS 打包发版：dx bundle --release → 清 target/dx 中间 .app → 嵌入 dylib → Velopack
#   → desktop/dist/velopack/（.dmg / full+delta .nupkg / releases.<channel>.json；始终 --noInst 不出 .pkg）
#
# 用法：
#   just desktop-mac                         # 先把 desktop/Cargo.toml patch 位 +1
#   BUMP=0 just desktop-mac                  # 不改版号，按当前 version 打包
#   NOTARIZE=0 just desktop-mac              # 只签名，跳过 Apple 公证
#   VELOPACK=0 just desktop-mac              # 旧流程：codesign + DMG（无应用内更新）
# 凭证：.env.signing（MACOS_SIGNING_IDENTITY / APPLE_ID / APPLE_APP_SPECIFIC_PASSWORD / APPLE_TEAM_ID）
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

if [[ "$(uname -s)" != "Darwin" ]]; then
	echo "❌ just desktop-mac 只能在 macOS 上跑" >&2
	exit 1
fi

if ! command -v dx >/dev/null 2>&1; then
	echo "❌ 未找到 dx，请先安装 dioxus-cli（与 CI 对齐：dx --version）" >&2
	exit 1
fi

bump="${BUMP:-1}"
if [[ "${bump}" == "1" ]]; then
	echo "== 0) desktop/Cargo.toml patch +1 =="
	python3 - "${ROOT}" <<'PY'
import re
import sys
from pathlib import Path

root = Path(sys.argv[1])
toml_path = root / "desktop" / "Cargo.toml"
text = toml_path.read_text()
m = re.search(r'(?m)^version = "(\d+)\.(\d+)\.(\d+)"', text)
if not m:
    sys.exit("desktop/Cargo.toml 没有 version = \"X.Y.Z\"")
major, minor, patch = (int(m.group(1)), int(m.group(2)), int(m.group(3)))
new = f"{major}.{minor}.{patch + 1}"
text, n = re.subn(r'(?m)^version = "\d+\.\d+\.\d+"', f'version = "{new}"', text, count=1)
if n != 1:
    sys.exit("未能改写 desktop/Cargo.toml 的 version")
toml_path.write_text(text)

lock_path = root / "Cargo.lock"
lock = lock_path.read_text()
lock, n = re.subn(
    r'(name = "desktop"\nversion = ")\d+\.\d+\.\d+(")',
    rf"\g<1>{new}\2",
    lock,
    count=1,
)
if n != 1:
    sys.exit("未能改写 Cargo.lock 里 desktop 的 version")
lock_path.write_text(lock)
print(f"version {major}.{minor}.{patch} → {new}")
PY
fi

echo "== 0b) 同步 README 里 macOS 安装包的版本号 =="
python3 - "${ROOT}" <<'PY'
import re
import sys
from pathlib import Path

root = Path(sys.argv[1])
m = re.search(r'(?m)^version = "(\d+\.\d+\.\d+)"', (root / "desktop" / "Cargo.toml").read_text())
if not m:
    sys.exit("desktop/Cargo.toml 没有 version")
ver = m.group(1)

readme = root / "README.md"
text = readme.read_text()
text, n = re.subn(
    r"Pusa-(?:<版本>|\d+\.\d+\.\d+)-macos-arm64\.dmg",
    f"Pusa-{ver}-macos-arm64.dmg",
    text,
    count=1,
)
if n == 1:
    readme.write_text(text)
print(f"README: Pusa-{ver}-macos-arm64.dmg")
PY

echo "== 1) 清空 desktop/dist =="
rm -rf "${ROOT}/desktop/dist"
mkdir -p "${ROOT}/desktop/dist"

echo "== 2) dx bundle --release（desktop/）=="
# 与 CI 一致：在 desktop crate 目录 bundle，不传 --target，用 host 默认目标
# dx 会先写 target/dx/.../Pusa.app，再落到 desktop/dist（Dioxus.toml out_dir）
(
	cd "${ROOT}/desktop"
	dx bundle --release
)

echo "== 2b) 清理 dx 中间产物 target/dx（保留 desktop/dist）=="
dist_app="$(find "${ROOT}/desktop/dist" -maxdepth 1 -name '*.app' -type d 2>/dev/null | head -n1)"
if [[ -z "${dist_app}" ]]; then
	echo "❌ desktop/dist 下没有 .app，中止（避免误删唯一产物）" >&2
	exit 1
fi
# staging：target/dx/desktop/bundle/macos/macos/Pusa.app（及同目录未签名 dmg）
rm -rf "${ROOT}/target/dx/desktop/bundle/macos"
if [[ -d "${ROOT}/target/dx" ]]; then
	find "${ROOT}/target/dx" -type f -name '*.dmg' -delete 2>/dev/null || true
fi
echo "✓ 已保留 ${dist_app}，已删除 target/dx 中间包"

# extensions/ 与 skills/ 是开发期专用目录，源码里的不会被 dx 打进 bundle；这里兜底校验，
# 一旦将来有人往 [bundle].resources 或打包脚本里塞了源码目录，发版直接失败。
bash "${ROOT}/scripts/check-bundle-clean.sh" "${dist_app}"

echo "== 3) 嵌入 libpusa_core.dylib =="
bash "${ROOT}/scripts/embed-pusa-core-macos.sh"

if [[ "${VELOPACK:-1}" == "1" ]]; then
	echo "== 4) Velopack 打包（vpk 签名 + 公证 + 增量包）=="
	bash "${ROOT}/scripts/velopack-pack-mac.sh"
	echo "✓ 本机 macOS Velopack 包已就绪：${ROOT}/desktop/dist/velopack/"
else
	echo "== 4) 签名 + 公证（VELOPACK=0：旧 DMG 流程，不支持应用内更新）=="
	bash "${ROOT}/scripts/macos-sign-notarize.sh"
	echo "✓ 本机 macOS 包已就绪：${ROOT}/desktop/dist/"
	ls -lh "${ROOT}/desktop/dist/"*.dmg 2>/dev/null || ls -lh "${ROOT}/desktop/dist/"
fi
