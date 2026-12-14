#!/usr/bin/env bash
# Builds a Debian/Ubuntu .deb from the Flutter Linux release bundle (no dpkg-deb required):
#   packaging/linux/package-deb.sh            -> dist/azurose_<version>_<arch>.deb
#   SKIP_BUILD=1 packaging/linux/package-deb.sh
#
# Layout: /usr/lib/azurose/{azurose,lib/,data/} with /usr/bin/azurose -> ../lib/azurose/azurose.
set -euo pipefail
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/../.." && pwd)
CALLER_PWD=$PWD
cd "$ROOT"
. "$HERE/lib.sh"
azurose_setup
azurose_build_bundle
azurose_require_bundle

BINARY="$BUNDLE/azurose"

# Detect the highest required GLIBC_ version and any GLib 2.80 floor across the whole bundle,
# not only the small runner: libazurose_bridge.so links newer symbols than azurose itself.
GLIBC_MIN=""
GLIB_280=0
if command -v objdump >/dev/null 2>&1; then
  GLIBC_MIN=$(
    for f in "$BINARY" "$BUNDLE"/lib/*; do
      [ -f "$f" ] || continue
      objdump -T "$f" 2>/dev/null || true
    done | grep -oE 'GLIBC_[0-9]+\.[0-9]+(\.[0-9]+)?' | sed 's/^GLIBC_//' | sort -V | tail -n 1 || true
  )
  for f in "$BINARY" "$BUNDLE"/lib/*; do
    [ -f "$f" ] || continue
    if { objdump -T "$f" 2>/dev/null || true; } | grep -F 'g_once_init_enter_pointer' >/dev/null; then
      GLIB_280=1
      break
    fi
  done
fi
if [ -n "$GLIBC_MIN" ]; then
  LIBC_DEP="libc6 (>= ${GLIBC_MIN})"
else
  LIBC_DEP="libc6"
fi
GLIB_DEP=""
if [ "$GLIB_280" = 1 ]; then
  GLIB_DEP=", libglib2.0-0t64 (>= 2.80) | libglib2.0-0 (>= 2.80)"
fi

WORK="$DIST/.deb-work-$$"
DATA="$WORK/data"
CTRL="$WORK/control"
OUT="$DIST/azurose_${VERSION}_${DEB_ARCH}.deb"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$DATA" "$CTRL"

azurose_stage_root "$DATA" "$DATA/usr/share/doc/azurose"

INSTALLED_KB=$(du -sk "$DATA" | awk '{print $1}')

cat > "$CTRL/control" <<EOF
Package: azurose
Version: ${VERSION}
Section: sound
Priority: optional
Architecture: ${DEB_ARCH}
Installed-Size: ${INSTALLED_KB}
Depends: ${LIBC_DEP}${GLIB_DEP}, libgtk-3-0t64 | libgtk-3-0, libmpv2, libasound2t64 | libasound2, libpipewire-0.3-0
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

# md5sums covers regular files only; /usr/bin/azurose is a symlink and is not listed.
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
