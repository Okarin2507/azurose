#!/bin/sh
# Builds a Fedora / openSUSE / RHEL .rpm package from the release binary:
#   packaging/linux/package-rpm.sh            -> dist/azurose-<version>-1.<arch>.rpm
#   SKIP_BUILD=1 packaging/linux/package-rpm.sh
# Uses native `rpmbuild` when available, otherwise falls back to the portable rpm-builder.py.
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
DIST="$ROOT/dist"
OUT="$DIST/azurose-${VERSION}-1.${ARCH}.rpm"
WORK="$DIST/.rpm-work-$$"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$DIST" "$WORK"

ICON_FILES="16x16/apps/azurose.png 22x22/apps/azurose.png 24x24/apps/azurose.png
32x32/apps/azurose.png 48x48/apps/azurose.png 64x64/apps/azurose.png 128x128/apps/azurose.png
256x256/apps/azurose.png 512x512/apps/azurose.png scalable/apps/azurose.svg
symbolic/apps/azurose-symbolic.svg"

if command -v rpmbuild >/dev/null 2>&1; then
  mkdir -p "$WORK/SOURCES" "$WORK/SPECS" "$WORK/RPMS" "$WORK/BUILD" "$WORK/BUILDROOT"
  install -m 755 "$BINARY" "$WORK/SOURCES/azurose"
  sed 's|@EXEC@|/usr/bin/azurose|' "$HERE/azurose.desktop" > "$WORK/SOURCES/azurose.desktop"
  cp -R "$HERE/icons/hicolor" "$WORK/SOURCES/hicolor"
  install -m 644 "$ROOT/LICENSE" "$WORK/SOURCES/LICENSE"
  install -m 644 "$ROOT/NOTICE.md" "$WORK/SOURCES/NOTICE.md"
  install -m 644 "$ROOT/assets/fonts/Roboto-OFL.txt" "$WORK/SOURCES/Roboto-OFL.txt"
  sed "s|@VERSION@|$VERSION|g" "$HERE/azurose.spec" > "$WORK/SPECS/azurose.spec"
  rpmbuild --define "_topdir $WORK" -bb "$WORK/SPECS/azurose.spec" >/dev/null
  RPM_BUILT=$(find "$WORK/RPMS" -name "azurose-${VERSION}-*.${ARCH}.rpm" | head -n 1)
  [ -n "$RPM_BUILT" ] || { echo "rpmbuild did not produce expected RPM" >&2; exit 1; }
  cp "$RPM_BUILT" "$OUT"
else
  STAGE="$WORK/root"
  mkdir -p "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/licenses/azurose"
  install -m 755 "$BINARY" "$STAGE/usr/bin/azurose"
  sed 's|@EXEC@|/usr/bin/azurose|' "$HERE/azurose.desktop" > "$STAGE/usr/share/applications/azurose.desktop"
  chmod 644 "$STAGE/usr/share/applications/azurose.desktop"
  for f in $ICON_FILES; do
    install -D -m 644 "$HERE/icons/hicolor/$f" "$STAGE/usr/share/icons/hicolor/$f"
  done
  install -m 644 "$ROOT/LICENSE" "$STAGE/usr/share/licenses/azurose/LICENSE"
  install -m 644 "$ROOT/NOTICE.md" "$STAGE/usr/share/licenses/azurose/NOTICE.md"
  install -m 644 "$ROOT/assets/fonts/Roboto-OFL.txt" "$STAGE/usr/share/licenses/azurose/Roboto-OFL.txt"
  python3 "$HERE/rpm-builder.py" \
    --root "$STAGE" \
    --name azurose \
    --version "$VERSION" \
    --release 1 \
    --arch "$ARCH" \
    --output "$OUT"
fi

echo "$OUT"
