#!/usr/bin/env bash
# Builds a Debian/Ubuntu .deb package from the release binary (no dpkg-deb required):
#   packaging/linux/package-deb.sh            -> dist/azurose_<version>_<arch>.deb
#   SKIP_BUILD=1 packaging/linux/package-deb.sh
set -euo pipefail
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
RAW_ARCH=$(uname -m)
case "$RAW_ARCH" in
  x86_64) DEB_ARCH=amd64 ;;
  aarch64) DEB_ARCH=arm64 ;;
  *) DEB_ARCH="$RAW_ARCH" ;;
esac

# Detect highest required GLIBC_ version symbol so libc6 dependency is accurate.
GLIBC_MIN=""
if command -v objdump >/dev/null 2>&1; then
  GLIBC_MIN=$(objdump -T "$BINARY" 2>/dev/null \
    | grep -oE 'GLIBC_[0-9]+\.[0-9]+(\.[0-9]+)?' \
    | sed 's/^GLIBC_//' \
    | sort -V \
    | tail -n 1 || true)
fi
if [ -n "$GLIBC_MIN" ]; then
  LIBC_DEP="libc6 (>= ${GLIBC_MIN})"
else
  LIBC_DEP="libc6"
fi

DIST="$ROOT/dist"
WORK="$DIST/.deb-work-$$"
DATA="$WORK/data"
CTRL="$WORK/control"
OUT="$DIST/azurose_${VERSION}_${DEB_ARCH}.deb"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$DIST" "$DATA/usr/bin" "$DATA/usr/share/applications" "$DATA/usr/share/doc/azurose" "$CTRL"

install -m 755 "$BINARY" "$DATA/usr/bin/azurose"
sed 's|@EXEC@|/usr/bin/azurose|' "$HERE/azurose.desktop" > "$DATA/usr/share/applications/azurose.desktop"
chmod 644 "$DATA/usr/share/applications/azurose.desktop"

ICON_FILES="16x16/apps/azurose.png 22x22/apps/azurose.png 24x24/apps/azurose.png
32x32/apps/azurose.png 48x48/apps/azurose.png 64x64/apps/azurose.png 128x128/apps/azurose.png
256x256/apps/azurose.png 512x512/apps/azurose.png scalable/apps/azurose.svg
symbolic/apps/azurose-symbolic.svg"
for f in $ICON_FILES; do
  install -D -m 644 "$HERE/icons/hicolor/$f" "$DATA/usr/share/icons/hicolor/$f"
done

install -m 644 "$ROOT/LICENSE" "$DATA/usr/share/doc/azurose/LICENSE"
install -m 644 "$ROOT/NOTICE.md" "$DATA/usr/share/doc/azurose/NOTICE.md"
install -m 644 "$ROOT/assets/fonts/Roboto-OFL.txt" "$DATA/usr/share/doc/azurose/Roboto-OFL.txt"

INSTALLED_KB=$(du -sk "$DATA" | awk '{print $1}')

cat > "$CTRL/control" <<EOF
Package: azurose
Version: ${VERSION}
Section: sound
Priority: optional
Architecture: ${DEB_ARCH}
Installed-Size: ${INSTALLED_KB}
Depends: ${LIBC_DEP}, libmpv2, libasound2t64 | libasound2, libpipewire-0.3-0
Recommends: yt-dlp, rsgain
Maintainer: Azurose Contributors <azurose@users.noreply.github.com>
Homepage: https://github.com/Okarin2507/azurose
Description: Native bit-perfect Linux music player
 Native Rust music player featuring gapless and Direct ALSA bit-perfect
 playback on libmpv and PipeWire, a 32-band parametric equalizer, synced
 lyrics, listening stats and recaps, YouTube Music streaming, and a
 Material 3 Expressive GPU-accelerated interface.
EOF

cat > "$CTRL/postinst" <<'EOF'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database /usr/share/applications || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t /usr/share/icons/hicolor 2>/dev/null || true
EOF
cp "$CTRL/postinst" "$CTRL/postrm"
chmod 755 "$CTRL/postinst" "$CTRL/postrm"

(cd "$DATA" && find usr -type f -print0 | LC_ALL=C sort -z | xargs -0 md5sum) > "$CTRL/md5sums"
chmod 644 "$CTRL/control" "$CTRL/md5sums"

printf '2.0\n' > "$WORK/debian-binary"
TAR_EPOCH="${SOURCE_DATE_EPOCH:-$(date +%s)}"
tar --sort=name --mtime="@${TAR_EPOCH}" --numeric-owner --owner=0 --group=0 --mode=go-w \
  -C "$CTRL" -czf "$WORK/control.tar.gz" ./control ./md5sums ./postinst ./postrm
tar --sort=name --mtime="@${TAR_EPOCH}" --numeric-owner --owner=0 --group=0 --mode=go-w \
  -C "$DATA" -czf "$WORK/data.tar.gz" ./usr

rm -f "$OUT"
ar rc "$OUT" "$WORK/debian-binary" "$WORK/control.tar.gz" "$WORK/data.tar.gz"
echo "$OUT"
