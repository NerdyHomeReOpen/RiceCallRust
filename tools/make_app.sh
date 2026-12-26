#!/bin/bash
# Wraps the built program in "target/RiceCall Rust.app", so that macOS asks for the microphone and the sound of the
# computer in its name; started from the terminal, the permissions would be those of the terminal.
# Only for trying it on this Mac: not signed, not an installer.
set -euo pipefail
cd "$(dirname "$0")/.."
binary=target/release/ricecall-rust
[ -x "$binary" ] || { echo "Build it first: cargo build --release" >&2; exit 1; }
app="target/RiceCall Rust.app"
mkdir -p "$app/Contents/MacOS"
cp "$binary" "$app/Contents/MacOS/ricecall-rust"
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleExecutable</key><string>ricecall-rust</string>
	<key>CFBundleIdentifier</key><string>com.ricecall.rust.trial</string>
	<key>CFBundleName</key><string>RiceCall Rust</string>
	<key>CFBundlePackageType</key><string>APPL</string>
	<key>CFBundleShortVersionString</key><string>0.1.0</string>
	<key>LSMinimumSystemVersion</key><string>12.0</string>
	<key>NSHighResolutionCapable</key><true/>
	<key>NSMicrophoneUsageDescription</key><string>拿麥說話時使用麥克風。</string>
	<key>NSAudioCaptureUsageDescription</key><string>開啟混音時，把電腦播放的聲音加進你的聲音。</string>
</dict>
</plist>
PLIST
echo "$app"
