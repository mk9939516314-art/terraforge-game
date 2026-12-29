#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export ANDROID_HOME="${ANDROID_HOME:-/opt/android-sdk}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/28.2.13676358}"
JNI_LIBS="$ROOT/android-app/app/src/main/jniLibs"

mkdir -p "$JNI_LIBS" "$ROOT/dist" "$ROOT/android-app/app/src/main/assets"

echo "==> Generating TerraForge full original asset pack (music, SFX, 64x64 HD atlases, registries)"
cargo run --release --manifest-path "$ROOT/Cargo.toml" -p terraforge-desktop-testbed -- --gen-assets "$ROOT/android-app/app/src/main/assets"
du -sh "$ROOT/android-app/app/src/main/assets"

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

echo "==> Building signed release APK with Gradle"
gradle -p "$ROOT/android-app" assembleRelease --no-daemon --max-workers=2

APK_SRC="$ROOT/android-app/app/build/outputs/apk/release/app-release.apk"
APK_DST="$ROOT/dist/TerraForge.apk"
cp "$APK_SRC" "$APK_DST"

"$ANDROID_HOME/build-tools/35.0.0/apksigner" verify --verbose "$APK_DST"
sha256sum "$APK_DST" | tee "$ROOT/dist/TerraForge.apk.sha256"
ls -lh "$APK_DST"
