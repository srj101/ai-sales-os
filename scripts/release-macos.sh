#!/usr/bin/env bash
set -euo pipefail

# Builds AI Sales OS release (.app + .dmg), installs the updated app into /Applications,
# computes SHA-256, pushes the git tag, and publishes the GitHub Release.
# Usage: ./scripts/release-macos.sh 0.1.2 "Release notes summary"

VERSION="${1:-}"
NOTES="${2:-AI Sales OS v${VERSION} release for macOS Apple Silicon (arm64).}"

if [[ -z "$VERSION" ]]; then
  echo "Usage: ./scripts/release-macos.sh <version> [notes]"
  exit 1
fi

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="AI Sales OS"
DMG="$ROOT_DIR/target/release/bundle/dmg/${APP_NAME}_${VERSION}_aarch64.dmg"
MOUNT="$(mktemp -d /tmp/ai-sales-os-dmg.XXXXXX)"
CHECKSUM_FILE="/tmp/AI_Sales_OS_${VERSION}_aarch64.dmg.sha256"

echo "==> Running workspace checks..."
(cd "$ROOT_DIR" && ./scripts/check.sh)

echo "==> Building release .app and .dmg for v${VERSION}..."
SIGN_ID="${APPLE_SIGNING_IDENTITY:-}"
if [[ -z "$SIGN_ID" ]]; then
  SIGN_ID="$(security find-identity -v -p codesigning 2>/dev/null | sed -n 's/.*"\(Apple Development:[^"]*\)".*/\1/p' | head -n 1 || true)"
fi
if [[ -n "$SIGN_ID" ]]; then
  echo "==> Signing with stable local identity: ${SIGN_ID}"
  (cd "$ROOT_DIR/apps/desktop" && APPLE_SIGNING_IDENTITY="$SIGN_ID" pnpm tauri build --bundles app,dmg)
else
  echo "==> No local Apple Development certificate found; building with ad-hoc signature."
  (cd "$ROOT_DIR/apps/desktop" && pnpm tauri build --bundles app,dmg)
fi

if [[ ! -f "$DMG" ]]; then
  echo "Expected DMG not found: $DMG"
  exit 1
fi

echo "==> Installing updated ${APP_NAME}.app to /Applications..."
if pgrep -f "${APP_NAME}.app/Contents/MacOS/ai-sales-os-desktop" >/dev/null 2>&1; then
  echo "==> Closing running ${APP_NAME} gracefully before updating..."
  osascript -e "tell application \"${APP_NAME}\" to quit" >/dev/null 2>&1 || true
  for _ in 1 2 3 4 5; do
    if ! pgrep -f "${APP_NAME}.app/Contents/MacOS/ai-sales-os-desktop" >/dev/null 2>&1; then
      break
    fi
    sleep 1
  done
  pkill -f "${APP_NAME}.app/Contents/MacOS/ai-sales-os-desktop" >/dev/null 2>&1 || true
fi
hdiutil attach "$DMG" -mountpoint "$MOUNT" -nobrowse -quiet
rm -rf "/Applications/${APP_NAME}.app"
ditto "$MOUNT/${APP_NAME}.app" "/Applications/${APP_NAME}.app"
hdiutil detach "$MOUNT" -quiet
rmdir "$MOUNT"
touch "/Applications/${APP_NAME}.app"
codesign -dv --verbose=2 "/Applications/${APP_NAME}.app" 2>&1 | grep -E "Identifier=|Authority=|Signature=" || true
open -a "${APP_NAME}" || true

echo "==> Generating SHA-256 checksum..."
(cd "$(dirname "$DMG")" && shasum -a 256 "$(basename "$DMG")") > "$CHECKSUM_FILE"
cat "$CHECKSUM_FILE"

echo "==> Tagging v${VERSION} and publishing GitHub Release..."
(cd "$ROOT_DIR" && git tag -a "v${VERSION}" -m "${APP_NAME} v${VERSION}" && git push origin "v${VERSION}")
gh release create "v${VERSION}" "$DMG" "$CHECKSUM_FILE" \
  --title "${APP_NAME} v${VERSION} (macOS Apple Silicon)" \
  --notes "$NOTES" \
  --latest

echo "==> Done! Updated /Applications/${APP_NAME}.app and published v${VERSION}."
