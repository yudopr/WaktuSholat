#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=13.0
mode="${BUILD_MODE:-release}"
if [[ "$mode" != release && "$mode" != debug ]]; then echo 'BUILD_MODE must be debug or release' >&2; exit 1; fi
tools="$PWD/target/universal-tools"
if [[ -x "$tools/cargo/bin/rustup" ]]; then
    export RUSTUP_HOME="$tools/rustup"
    export PATH="$tools/cargo/bin:$PATH"
fi
arm=aarch64-apple-darwin
intel=x86_64-apple-darwin
target_dir="${CARGO_TARGET_DIR:-target}"
args=(--locked --target-dir "$target_dir" --target "$arm" --target "$intel")
if [[ "$mode" == release ]]; then args+=(--release); fi
cargo build "${args[@]}"
bundle="${BUNDLE_PATH:-dist/WaktuSholat.app}"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
executable="$bundle/Contents/MacOS/waktusholat"
xcrun lipo -create "$target_dir/$arm/$mode/waktusholat" "$target_dir/$intel/$mode/waktusholat" -output "$executable.new"
for arch in arm64 x86_64; do
    xcrun lipo "$executable.new" -verify_arch "$arch"
done
mv -f "$executable.new" "$executable"
cp resources/Info.plist "$bundle/Contents/Info.plist"
if [[ -f resources/AppIcon.png && ( ! -f resources/AppIcon.icns || resources/AppIcon.png -nt resources/AppIcon.icns ) ]]; then
    iconset=dist/AppIcon.iconset
    mkdir -p "$iconset"
    for size in 16 32 128 256 512; do
        sips -z "$size" "$size" resources/AppIcon.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
        double=$((size * 2))
        sips -z "$double" "$double" resources/AppIcon.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
    done
    iconutil -c icns "$iconset" -o resources/AppIcon.icns
fi
if [[ -f resources/AppIcon.icns ]]; then cp resources/AppIcon.icns "$bundle/Contents/Resources/"; fi
plutil -lint "$bundle/Contents/Info.plist"
codesign --force --sign - "$bundle"
codesign --verify --strict --all-architectures "$bundle"
xcrun lipo -info "$executable"
