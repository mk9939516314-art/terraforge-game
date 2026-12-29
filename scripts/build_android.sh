#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export ANDROID_HOME="${ANDROID_HOME:-/opt/android-sdk}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/28.2.13676358}"
JNI_LIBS="$ROOT/android-app/app/src/main/jniLibs"

mkdir -p "$JNI_LIBS"

echo "==> Building terraforge-android for arm64-v8a, armeabi-v7a, x86_64"
RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384" \
  cargo ndk \
    -t arm64-v8a \
    -t armeabi-v7a \
    -t x86_64 \
    -P 28 \
    -o "$JNI_LIBS" \
    --manifest-path "$ROOT/Cargo.toml" \
    build -p terraforge-android --release

READELF="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readelf"
for abi in arm64-v8a x86_64; do
  SO="$JNI_LIBS/$abi/libterraforge_android.so"
  echo "==> Verifying 16 KB ELF LOAD alignment for $SO"
  ALIGN_LINES=$("$READELF" -l "$SO" | grep "LOAD" || true)
  echo "$ALIGN_LINES"
  if echo "$ALIGN_LINES" | grep -qvE "0x4000|0x10000"; then
    echo "ERROR: $SO has LOAD segment not aligned to 16 KB (0x4000)!"
    exit 1
  fi
done

echo "==> Building Android APK with Gradle"
gradle -p "$ROOT/android-app" assembleDebug --no-daemon

APK_OUT="$ROOT/android-app/app/build/outputs/apk/debug/app-debug.apk"
ls -lh "$APK_OUT"
sha256sum "$APK_OUT"
