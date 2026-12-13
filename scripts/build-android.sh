#!/bin/sh
# Cross-link a native Android executable. No device or emulator execution.
set -eu
repo=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
cd "$repo"
ndk="${ANDROID_NDK_LATEST_HOME:-}"
if [ -z "$ndk" ]; then ndk="${ANDROID_NDK_HOME:-}"; fi
if [ -z "$ndk" ]; then
    echo 'Укажите ANDROID_NDK_HOME или ANDROID_NDK_LATEST_HOME.' >&2
    exit 1
fi
toolchain="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
linker="$toolchain/aarch64-linux-android26-clang"
[ -x "$linker" ] && [ -x "$toolchain/llvm-readelf" ] || {
    echo 'Требуется Linux x86_64 Android NDK с API 26.' >&2
    exit 1
}
rustup target add aarch64-linux-android --toolchain stable
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$linker"
export CC_aarch64_linux_android="$linker"
export AR_aarch64_linux_android="$toolchain/llvm-ar"
cargo +stable build --release --locked --target aarch64-linux-android
bin=target/aarch64-linux-android/release/systemrevive
test -x "$bin"
LC_ALL=C "$toolchain/llvm-readelf" -h "$bin" | grep -Eq 'Machine:.*AArch64'
LC_ALL=C "$toolchain/llvm-readelf" -l "$bin" | grep -F '/system/bin/linker64'
LC_ALL=C "$toolchain/llvm-readelf" -d "$bin"
printf '%s\n' 'Android ARM64 NDK link: PASS (device execution not tested)'
