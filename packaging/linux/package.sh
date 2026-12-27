#!/bin/sh
# Builds the Flutter Linux release bundle and packs it as a relocatable tarball:
#   packaging/linux/package.sh            -> dist/azurose-<version>-linux-<arch>.tar.gz
#   SKIP_BUILD=1 packaging/linux/package.sh   (reuse app/build/linux/*/release/bundle)
#
# The archive root is the bundle itself (azurose, lib/ and data/) plus install.sh, the desktop
# entry, icons and licenses. install.sh copies the bundle to ~/.local/opt/azurose unchanged.
set -eu
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/../.." && pwd)
CALLER_PWD=$PWD
cd "$ROOT"
. "$HERE/lib.sh"
azurose_setup
azurose_build_bundle
azurose_require_bundle

NAME="azurose-$VERSION-linux-$TAR_ARCH"
STAGE="$DIST/$NAME"
rm -rf "$STAGE"
mkdir -p "$STAGE"

cp -a "$BUNDLE/." "$STAGE/"
chmod 755 "$STAGE/azurose"
install -m 755 "$HERE/install.sh" "$STAGE/install.sh"
install -m 644 "$HERE/azurose.desktop" "$STAGE/azurose.desktop"
cp -R "$HERE/icons" "$STAGE/icons"
install -m 644 "$ROOT/LICENSE" "$STAGE/LICENSE"
install -m 644 "$ROOT/NOTICE.md" "$STAGE/NOTICE.md"
install -m 644 "$ROOT/packages/azurose_ui/fonts/roboto/LICENSE.txt" "$STAGE/Roboto-LICENSE.txt"

tar -C "$DIST" -czf "$DIST/$NAME.tar.gz" "$NAME"
rm -rf "$STAGE"
echo "$DIST/$NAME.tar.gz"
