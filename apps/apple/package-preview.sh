#!/bin/bash
# Local developer previews. This script never selects a Developer ID, submits
# an archive or exports an installable iOS distribution package.
set -euo pipefail
cd "$(dirname "$0")"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
project="$PWD/Dayplify.xcodeproj"
artifacts="$(cd ../.. && pwd)/artifacts"
derived="$artifacts/AppleBuild"
mkdir -p "$artifacts"
output="$(mktemp -d "$artifacts/apple-preview.XXXXXXXX")"

# Cargo checks whether the core changed since the previous preview. An existing
# XCFramework alone does not guarantee the apps will link the current sources.
bash build-core.sh
xcodebuild -quiet -project "$project" -scheme Dayplify-macOS -configuration Release \
    -destination 'generic/platform=macOS' -derivedDataPath "$derived" \
    CODE_SIGN_IDENTITY=- ARCHS="arm64 x86_64" ONLY_ACTIVE_ARCH=NO build
xcodebuild -quiet -project "$project" -scheme Dayplify-iOS -configuration Release \
    -destination 'generic/platform=iOS Simulator' -derivedDataPath "$derived" build

products="$derived/Build/Products"
mac="$products/Release/Dayplify.app"
sim="$products/Release-iphonesimulator/Dayplify.app"
version="$(plutil -extract CFBundleShortVersionString raw "$mac/Contents/Info.plist")"
[[ "$version" == "$(plutil -extract CFBundleShortVersionString raw "$sim/Info.plist")" ]]
[[ -d "$sim/PlugIns/DayplifyWidget.appex" && -d "$sim/PlugIns/DayplifyShare.appex" ]]
cmp ../../LICENSE "$mac/Contents/Resources/LICENSE"
cmp ../../LICENSE "$sim/LICENSE"
architectures=" $(xcrun lipo -archs "$mac/Contents/MacOS/Dayplify") "
[[ "$architectures" == *" arm64 "* && "$architectures" == *" x86_64 "* ]]
codesign --verify --deep --strict "$mac"
codesign --verify --deep --strict "$sim"
mkdir "$output/Volume"
ditto "$mac" "$output/Volume/Dayplify.app"
ln -s /Applications "$output/Volume/Applications"
cd "$output"
dmg="Dayplify-$version-macOS-Universal-Preview.dmg"
simzip="Dayplify-$version-iOS-Simulator-arm64.zip"
hdiutil create -quiet -volname "Dayplify $version" -srcfolder Volume -format UDZO "$dmg"
hdiutil verify -quiet "$dmg"
ditto -ck --keepParent "$sim" "$simzip"
unzip -tq "$simzip"
shasum -a 256 "$dmg" "$simzip" > SHA256SUMS
echo "$output"
