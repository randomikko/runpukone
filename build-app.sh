#!/bin/sh
# Builds target/Runpukone.app, which can be moved to Applications.
set -eu
cd "$(dirname "$0")"

cargo build --release -p runpukone --target-dir target
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)

app=target/Runpukone.app
iconset=target/Runpukone.iconset
rm -rf "$app" "$iconset"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$iconset"
cp target/release/runpukone "$app/Contents/MacOS/Runpukone"

for size in 16 32 128 256 512; do
    double=$((size * 2))
    sips -z $size $size crates/app/icon.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
    sips -z $double $double crates/app/icon.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil --convert icns "$iconset" --output "$app/Contents/Resources/Runpukone.icns"
rm -r "$iconset"

cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>Runpukone</string>
    <key>CFBundleIdentifier</key>
    <string>app.runpukone</string>
    <key>CFBundleExecutable</key>
    <string>Runpukone</string>
    <key>CFBundleIconFile</key>
    <string>Runpukone</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleShortVersionString</key>
    <string>$version</string>
    <key>CFBundleVersion</key>
    <string>$version</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.music</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
PLIST

# Signed only for this Mac. On others macOS warns that it can't check the app.
codesign --force --sign - "$app" 2>/dev/null
echo "Built $app"
