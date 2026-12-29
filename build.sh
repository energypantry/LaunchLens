#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
export MACOSX_DEPLOYMENT_TARGET=14.0
app=build/LaunchLens.app
mkdir -p "$app/Contents/"{MacOS,Helpers,Resources} build/AppIcon.iconset build/modules
cargo build --release --locked
cp target/release/launchlens "$app/Contents/Helpers/"
cp mac/Info.plist "$app/Contents/"
for n in 16 32 128 256 512; do
  sips -z "$n" "$n" assets/Icon.png --out "build/AppIcon.iconset/icon_${n}x${n}.png" >/dev/null
  sips -z "$((2*n))" "$((2*n))" assets/Icon.png --out "build/AppIcon.iconset/icon_${n}x${n}@2x.png" >/dev/null
done
iconutil -c icns build/AppIcon.iconset -o "$app/Contents/Resources/AppIcon.icns"
xcrun swiftc -swift-version 5 -target "$(uname -m)-apple-macosx14.0" -module-cache-path "$PWD/build/modules" -parse-as-library -O mac/*.swift -o "$app/Contents/MacOS/LaunchLens"
codesign -f -s - "$app/Contents/Helpers/launchlens"
codesign -f -s - "$app"
codesign --verify --deep --strict "$app"
echo "$PWD/$app"
