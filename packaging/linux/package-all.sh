#!/bin/sh
# Builds the release binary once and generates all Linux distribution packages in dist/:
#   - Universal tarball (.tar.gz)
#   - Debian / Ubuntu (.deb)
#   - Fedora / openSUSE / RHEL (.rpm)
#   - Arch Linux (.pkg.tar.zst)
#   - SHA256SUMS.txt
# Pass SKIP_BUILD=1 to reuse an existing target/release/azurose binary.
set -eu
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/../.." && pwd)
cd "$ROOT"

if [ "${SKIP_BUILD:-0}" != "1" ]; then
  cargo build --release --locked -p azurose-app
fi

TAR_OUT=$(SKIP_BUILD=1 "$HERE/package.sh")
DEB_OUT=$(SKIP_BUILD=1 "$HERE/package-deb.sh")
RPM_OUT=$(SKIP_BUILD=1 "$HERE/package-rpm.sh")
ARCH_OUT=$(SKIP_BUILD=1 "$HERE/package-arch.sh")

(
  cd "$ROOT/dist"
  sha256sum \
    "$(basename "$TAR_OUT")" \
    "$(basename "$DEB_OUT")" \
    "$(basename "$RPM_OUT")" \
    "$(basename "$ARCH_OUT")" \
    > SHA256SUMS.txt
)

echo "Built packages in $ROOT/dist:"
ls -lh "$TAR_OUT" "$DEB_OUT" "$RPM_OUT" "$ARCH_OUT" "$ROOT/dist/SHA256SUMS.txt"
