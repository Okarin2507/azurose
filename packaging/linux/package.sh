#!/bin/sh
# Builds the release binary and packs it with install.sh, the desktop entry and the icons:
#   packaging/linux/package.sh            -> dist/azurose-<version>-linux-<arch>.tar.gz
#   SKIP_BUILD=1 packaging/linux/package.sh   (reuse target/release/azurose)
set -eu
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/../.." && pwd)
cd "$ROOT"

if [ "${SKIP_BUILD:-0}" != "1" ]; then
  cargo build --release --locked -p azurose-app
fi
BINARY="$ROOT/target/release/azurose"
[ -x "$BINARY" ] || { echo "missing $BINARY" >&2; exit 1; }

VERSION=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -n 1)
[ -n "$VERSION" ] || { echo "workspace version not found in Cargo.toml" >&2; exit 1; }
ARCH=$(uname -m)
case "$ARCH" in x86_64) ARCH=x64 ;; aarch64) ARCH=arm64 ;; esac
NAME="azurose-$VERSION-linux-$ARCH"

DIST="$ROOT/dist"
STAGE="$DIST/$NAME"
rm -rf "$STAGE"
mkdir -p "$STAGE"
install -m 755 "$BINARY" "$STAGE/Azurose"
install -m 755 "$HERE/install.sh" "$STAGE/install.sh"
install -m 644 "$HERE/azurose.desktop" "$STAGE/azurose.desktop"
cp -R "$HERE/icons" "$STAGE/icons"
install -m 644 "$ROOT/LICENSE" "$STAGE/LICENSE"
install -m 644 "$ROOT/NOTICE.md" "$STAGE/NOTICE.md"
install -m 644 "$ROOT/assets/fonts/Roboto-OFL.txt" "$STAGE/Roboto-OFL.txt"

tar -C "$DIST" -czf "$DIST/$NAME.tar.gz" "$NAME"
rm -rf "$STAGE"
echo "$DIST/$NAME.tar.gz"
