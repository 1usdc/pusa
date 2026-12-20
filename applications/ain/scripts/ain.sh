#!/usr/bin/env bash
# 移动端打包：Android 本机可打；iOS 需要 macOS + Xcode。
#
# 用法：
#   just ain                                  # 本机预览
#   just ain auto                             # macOS 打 Android+iOS，其它平台只打 Android
#   just ain android                          # 只打 Android
#   just ain ios                              # 只打 iOS（必须 macOS）
#
# 服务器地址在 App 登录页填写，不再需要打包时注入。
#
# 产物：
#   Android  target/dx/ain/release/android/**/*.apk
#   iOS      target/dx/ain/release/ios/**/*.app / *.ipa
#
# 前置：
#   - Dioxus CLI：curl -sSL https://dioxus.dev/install.sh | sh
#   - Android：JDK 17+、Android SDK（ANDROID_HOME / ANDROID_SDK_ROOT）、NDK
#   - iOS：macOS + Xcode（xcodebuild）、cocoapods（部分 dx 版本需要）
set -euo pipefail

cd "$(dirname "$0")/.."

platform="${1:-auto}"

if ! command -v dx >/dev/null 2>&1; then
  echo "error: 未找到 dx（Dioxus CLI）。安装：curl -sSL https://dioxus.dev/install.sh | sh" >&2
  exit 1
fi

warn_prereq() {
  local p="$1"
  if [[ "$p" == "android" ]]; then
    if [[ -z "${ANDROID_HOME:-}" && -z "${ANDROID_SDK_ROOT:-}" ]]; then
      echo "warning: 未检测到 ANDROID_HOME / ANDROID_SDK_ROOT，dx 可能找不到 Android SDK" >&2
    fi
    if [[ -z "${ANDROID_NDK_HOME:-}" ]]; then
      echo "warning: 未检测到 ANDROID_NDK_HOME，dx 需要 NDK 根目录（\$ANDROID_HOME/ndk/<版本>）" >&2
    fi
    if ! command -v java >/dev/null 2>&1; then
      echo "warning: 未检测到 java，Android 打包需要 JDK 17+" >&2
    fi
  elif [[ "$p" == "ios" ]]; then
    if [[ "$(uname -s)" != "Darwin" ]]; then
      echo "error: iOS 打包只能在 macOS 上执行（需要 Xcode）" >&2
      exit 1
    fi
    if ! command -v xcodebuild >/dev/null 2>&1; then
      echo "error: 未找到 xcodebuild，请先安装 Xcode 并执行 xcode-select --install" >&2
      exit 1
    fi
  fi
}

build_one() {
  local p="$1"
  warn_prereq "$p"
  echo "==> 打包 $p"
  ( cd ain-app && dx bundle --platform "$p" --release )
}

case "$platform" in
  auto)
    if [[ "$(uname -s)" == "Darwin" ]]; then
      build_one android
      build_one ios
    else
      build_one android
    fi
    ;;
  android|ios)
    build_one "$platform"
    ;;
  *)
    echo "error: 未知平台 '$platform'（可选：android / ios / auto）" >&2
    exit 1
    ;;
esac

echo
echo "==> 产物："
found=0
while IFS= read -r f; do
  found=1
  ls -lh "$f"
done < <(find target/dx ain-app/target/dx -type f \( -name '*.apk' -o -name '*.aab' -o -name '*.ipa' \) 2>/dev/null | sort)
if [[ "$found" == "0" ]]; then
  echo "（未在 target/dx 下找到 apk/ipa；dx 若已成功，请查看上面日志里的 bundle 路径）"
fi
