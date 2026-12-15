#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
export SDKROOT="${SDKROOT:-$(xcrun --sdk macosx --show-sdk-path)}"

cargo build --release
version="$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"
app="target/release/Lazy Disk.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/lazy-disk "$app/Contents/MacOS/lazy-disk"
cp packaging/icon/LazyDisk.icns "$app/Contents/Resources/LazyDisk.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Lazy Disk</string>
  <key>CFBundleDisplayName</key><string>Lazy Disk</string>
  <key>CFBundleIdentifier</key><string>app.lazydisk</string>
  <key>CFBundleExecutable</key><string>lazy-disk</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>LazyDisk</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>CFBundleShortVersionString</key><string>${version}</string>
  <key>CFBundleVersion</key><string>${version}</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
codesign --force --sign - "$app"
tarball="target/release/LazyDisk-${version}-arm64.tar.gz"
tar -czf "$tarball" -C target/release "Lazy Disk.app"
echo "$app"
echo "$tarball"
shasum -a 256 "$tarball" | cut -d' ' -f1
