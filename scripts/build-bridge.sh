#!/usr/bin/env bash
# Builds the bridge (crates/bridge) in release and copies it where godot/portolan.gdextension looks for it.
#   scripts/build-bridge.sh [linux] [android] [android-x86_64]   (linux and android by default)
# android is arm64, for phones; android-x86_64 is for the emulator.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
NDK=${ANDROID_NDK_HOME:-$HOME/Android/Sdk/ndk/29.0.14206865}
LIB=libportolan_bridge.so

for target in ${@:-linux android}; do
  case $target in
    linux)
      cargo build --release -p portolan-bridge
      install -D target/release/$LIB godot/bin/linux/$LIB
      ;;
    android)
      # API 24 is Godot's minSdk.
      export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang
      cargo build --release -p portolan-bridge --target aarch64-linux-android
      install -D target/aarch64-linux-android/release/$LIB godot/bin/android/arm64/$LIB
      ;;
    android-x86_64)
      export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android24-clang
      cargo build --release -p portolan-bridge --target x86_64-linux-android
      install -D target/x86_64-linux-android/release/$LIB godot/bin/android/x86_64/$LIB
      ;;
    *) echo "unknown target: $target" >&2; exit 1 ;;
  esac
done
