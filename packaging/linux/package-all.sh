#!/bin/sh
# Builds the Flutter Linux release bundle once and generates all Linux distribution packages:
#   - Universal tarball (.tar.gz)
#   - Debian / Ubuntu (.deb)
#   - Fedora / openSUSE / RHEL (.rpm)
#   - Arch Linux (.pkg.tar.zst)
#   - SHA256SUMS.txt
# Pass SKIP_BUILD=1 to reuse app/build/linux/*/release/bundle, or BUNDLE_DIR to package one.
set -eu
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/../.." && pwd)
CALLER_PWD=$PWD
cd "$ROOT"
. "$HERE/lib.sh"
azurose_setup
azurose_build_bundle
azurose_require_bundle

# The per-format scripts detect the same bundle; pass it and the output directory explicitly so a
# bundle that appeared during this run is always the one packaged.
export BUNDLE_DIR="$BUNDLE"
export DIST_DIR="$DIST"
TAR_OUT=$(SKIP_BUILD=1 "$HERE/package.sh")
DEB_OUT=$(SKIP_BUILD=1 "$HERE/package-deb.sh")
RPM_OUT=$(SKIP_BUILD=1 "$HERE/package-rpm.sh")
ARCH_OUT=$(SKIP_BUILD=1 "$HERE/package-arch.sh")

(
  cd "$DIST"
  sha256sum \
    "$(basename "$TAR_OUT")" \
    "$(basename "$DEB_OUT")" \
    "$(basename "$RPM_OUT")" \
    "$(basename "$ARCH_OUT")" \
    > SHA256SUMS.txt
)

echo "Built packages in $DIST:" >&2
ls -lh "$TAR_OUT" "$DEB_OUT" "$RPM_OUT" "$ARCH_OUT" "$DIST/SHA256SUMS.txt" >&2
