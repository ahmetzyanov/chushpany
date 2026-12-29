#!/bin/sh
# Chushpany.app из бинарника, упакованный в zip: его качают и люди, и обновление (src/update.rs).
#   sh tools/macos-app.sh target/release/chushpany chushpany-macos-arm64.zip
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
app="$tmp/Chushpany.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$1" "$app/Contents/MacOS/chushpany"
cp "$(dirname "$0")/../assets/icon.icns" "$app/Contents/Resources/icon.icns"
cat > "$app/Contents/Info.plist" <<'X'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>ru.ahmetzyanoff.chushpany</string>
<key>CFBundleName</key><string>Чушпаны</string>
<key>CFBundleExecutable</key><string>chushpany</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>LSApplicationCategoryType</key><string>public.app-category.games</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSMicrophoneUsageDescription</key><string>Чтобы вас слышали те, кто рядом в игре</string>
</dict></plist>
X
# подпись без сертификата: с ней игру из браузера можно разрешить в настройках, без неё macOS зовёт её повреждённой
codesign --force --sign - "$app"
ditto -c -k --keepParent "$app" "$2"
