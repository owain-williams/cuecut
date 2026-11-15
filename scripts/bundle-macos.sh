#!/usr/bin/env bash
# Builds a release binary and assembles "Riot Asset Slicer.app".
#
#   scripts/bundle-macos.sh [--zip]
#
# Output: target/release/bundle/osx/Riot Asset Slicer.app
#         target/release/bundle/osx/Riot-Asset-Slicer-<version>-macos.zip (with --zip)
#
# Set CARGO_BUILD_TARGET (e.g. aarch64-apple-darwin) to bundle a specific target.
# Signs with a Developer ID identity if present; notarizes when NOTARY_PROFILE is set.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

APP_NAME="Riot Asset Slicer"
BUNDLE_ID="com.riot.assetslicer"
EXECUTABLE="riot-asset-slicer"
MIN_MACOS="11.0"
ZIP=0
[ "${1:-}" = "--zip" ] && ZIP=1

VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' Cargo.toml)"
[ -n "$VERSION" ] || { echo "could not read version from Cargo.toml" >&2; exit 1; }

cargo build --release -p app

TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
if [ -n "${CARGO_BUILD_TARGET:-}" ]; then
    RELEASE_DIR="$TARGET_DIR/$CARGO_BUILD_TARGET/release"
else
    RELEASE_DIR="$TARGET_DIR/release"
fi
OUT_DIR="$RELEASE_DIR/bundle/osx"
APP="$OUT_DIR/$APP_NAME.app"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$RELEASE_DIR/$EXECUTABLE" "$APP/Contents/MacOS/$EXECUTABLE"
cp "$ROOT/assets/icons/AppIcon.icns" "$APP/Contents/Resources/AppIcon.icns"
printf 'APPL????' > "$APP/Contents/PkgInfo"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>$APP_NAME</string>
    <key>CFBundleExecutable</key>
    <string>$EXECUTABLE</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>$BUNDLE_ID</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>$APP_NAME</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$VERSION</string>
    <key>CFBundleVersion</key>
    <string>$VERSION</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.developer-tools</string>
    <key>LSMinimumSystemVersion</key>
    <string>$MIN_MACOS</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
</dict>
</plist>
PLIST

plutil -lint "$APP/Contents/Info.plist"

# --- Code signing / notarization -------------------------------------------
# SIGN_IDENTITY  Developer ID identity to sign with. Defaults to the first
#                "Developer ID Application" identity in the keychain. Set to "-"
#                to skip signing.
# NOTARY_PROFILE notarytool keychain profile (created once with
#                `xcrun notarytool store-credentials <profile> ...`). When set,
#                the signed app is submitted to Apple, waited on, and stapled.
if [ -z "${SIGN_IDENTITY:-}" ]; then
    SIGN_IDENTITY="$(security find-identity -v -p codesigning \
        | sed -n 's/.*"\(Developer ID Application: [^"]*\)".*/\1/p' | head -1)"
fi
if [ -n "$SIGN_IDENTITY" ] && [ "$SIGN_IDENTITY" != "-" ]; then
    codesign --force --options runtime --timestamp \
        --sign "$SIGN_IDENTITY" "$APP"
    codesign --verify --deep --strict --verbose=2 "$APP"
    echo "signed with: $SIGN_IDENTITY"
    if [ -n "${NOTARY_PROFILE:-}" ]; then
        NOTARY_ZIP="$OUT_DIR/notarize.zip"
        rm -f "$NOTARY_ZIP"
        ditto -c -k --keepParent "$APP" "$NOTARY_ZIP"
        xcrun notarytool submit "$NOTARY_ZIP" --keychain-profile "$NOTARY_PROFILE" --wait
        rm -f "$NOTARY_ZIP"
        xcrun stapler staple "$APP"
        xcrun stapler validate "$APP"
        spctl --assess --type execute --verbose=2 "$APP"
    else
        echo "not notarized (set NOTARY_PROFILE to notarize)"
    fi
else
    echo "unsigned: no Developer ID Application identity (Gatekeeper will block downloads)"
fi
# ---------------------------------------------------------------------------

echo "bundled: $APP"

if [ "$ZIP" -eq 1 ]; then
    ZIP_PATH="$OUT_DIR/Riot-Asset-Slicer-$VERSION-macos.zip"
    rm -f "$ZIP_PATH"
    ditto -c -k --keepParent "$APP" "$ZIP_PATH"
    echo "zipped: $ZIP_PATH"
fi
