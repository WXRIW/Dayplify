#!/bin/bash
# Run once before opening Xcode, and again whenever the Rust core changes.
set -euo pipefail
cd "$(dirname "$0")/../.."
export PATH="$HOME/.cargo/bin:$PATH"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
export MACOSX_DEPLOYMENT_TARGET=13.0 IPHONEOS_DEPLOYMENT_TARGET=16.0
export CARGO_TARGET_DIR="$PWD/target"
out="$PWD/apps/apple/Generated"
headers="$PWD/crates/core/include"
mkdir -p "$out"
for target in aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios-sim aarch64-apple-ios; do
    cargo rustc --locked --release --lib -p dayplify-core --target "$target" --crate-type staticlib
done
library() {
    printf '%s/%s/release/libdayplify_core.a' "$CARGO_TARGET_DIR" "$1"
}
stage="$(mktemp -d "$out/.build.XXXXXXXX")"
trap 'rm -rf "$stage"' EXIT
mac="$stage/libdayplify_core.a"
xcrun lipo -create "$(library aarch64-apple-darwin)" "$(library x86_64-apple-darwin)" -output "$mac"
archs=" $(xcrun lipo -archs "$mac") "
[[ "$archs" == *" arm64 "* && "$archs" == *" x86_64 "* ]] || {
    echo "Unexpected macOS architectures: $archs" >&2
    exit 1
}
# Xcode requires a new output path. Keep the previous framework available
# to concurrent builds until all three slices have been packaged.
framework="$out/DayplifyCore.xcframework"
next="$stage/DayplifyCore.xcframework"
xcodebuild -create-xcframework \
    -library "$mac" -headers "$headers" \
    -library "$(library aarch64-apple-ios-sim)" -headers "$headers" \
    -library "$(library aarch64-apple-ios)" -headers "$headers" \
    -output "$next"
if [[ ! -e "$framework" && ! -L "$framework" ]]; then
    mv "$next" "$framework"
elif [[ -f "$framework/Info.plist" && ! -L "$out" && ! -L "$framework" ]]; then
    xcrun swift - "$framework" "$next" <<'SWIFT'
import Foundation
let current = URL(fileURLWithPath: CommandLine.arguments[1])
let replacement = URL(fileURLWithPath: CommandLine.arguments[2])
_ = try FileManager.default.replaceItemAt(current, withItemAt: replacement)
SWIFT
else
    echo "Refusing to replace unexpected output: $framework" >&2
    exit 1
fi
echo "Installed $framework"
