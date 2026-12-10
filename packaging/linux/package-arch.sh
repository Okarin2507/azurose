#!/usr/bin/env bash
# Builds an Arch Linux .pkg.tar.zst package from the release binary:
#   packaging/linux/package-arch.sh            -> dist/azurose-<version>-1-<arch>.pkg.tar.zst
#   SKIP_BUILD=1 packaging/linux/package-arch.sh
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
ARCH=$(uname -m)
DIST="$ROOT/dist"
WORK="$DIST/.arch-work-$$"
PKG="$WORK/pkg"
OUT="$DIST/azurose-${VERSION}-1-${ARCH}.pkg.tar.zst"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$DIST" "$PKG/usr/bin" "$PKG/usr/share/applications" "$PKG/usr/share/licenses/azurose"

install -m 755 "$BINARY" "$PKG/usr/bin/azurose"
sed 's|@EXEC@|/usr/bin/azurose|' "$HERE/azurose.desktop" > "$PKG/usr/share/applications/azurose.desktop"
chmod 644 "$PKG/usr/share/applications/azurose.desktop"

ICON_FILES="16x16/apps/azurose.png 22x22/apps/azurose.png 24x24/apps/azurose.png
32x32/apps/azurose.png 48x48/apps/azurose.png 64x64/apps/azurose.png 128x128/apps/azurose.png
256x256/apps/azurose.png 512x512/apps/azurose.png scalable/apps/azurose.svg
symbolic/apps/azurose-symbolic.svg"
for f in $ICON_FILES; do
  install -D -m 644 "$HERE/icons/hicolor/$f" "$PKG/usr/share/icons/hicolor/$f"
done

install -m 644 "$ROOT/LICENSE" "$PKG/usr/share/licenses/azurose/LICENSE"
install -m 644 "$ROOT/NOTICE.md" "$PKG/usr/share/licenses/azurose/NOTICE.md"
install -m 644 "$ROOT/assets/fonts/Roboto-OFL.txt" "$PKG/usr/share/licenses/azurose/Roboto-OFL.txt"

SIZE_BYTES=$(du -sb "$PKG" | awk '{print $1}')
BUILDDATE="${SOURCE_DATE_EPOCH:-$(date +%s)}"

cat > "$PKG/.PKGINFO" <<EOF
pkgname = azurose
pkgbase = azurose
pkgver = ${VERSION}-1
pkgdesc = Native, bit-perfect music player for Linux with 32-band PEQ and Material 3 UI
url = https://github.com/Okarin2507/azurose
builddate = ${BUILDDATE}
packager = Azurose Release Builder <azurose@users.noreply.github.com>
size = ${SIZE_BYTES}
arch = ${ARCH}
license = EUPL-1.2
depend = mpv
depend = alsa-lib
depend = pipewire
depend = hicolor-icon-theme
optdepend = rsgain: ReplayGain 2.0 loudness scanning
optdepend = yt-dlp: YouTube Music streaming and browser cookie import
optdepend = deno: JavaScript runtime recommended for yt-dlp
optdepend = nodejs: alternative JavaScript runtime for yt-dlp
EOF

(cd "$PKG" && bsdtar --no-fflags --uid 0 --gid 0 --uname root --gname root -czf .MTREE \
  --format=mtree --options='!all,use-set,type,uid,gid,mode,time,size,md5,sha256,link' .PKGINFO usr)

rm -f "$OUT"
(cd "$PKG" && bsdtar --no-fflags --uid 0 --gid 0 --uname root --gname root -cf - .PKGINFO .MTREE usr \
  | zstd -q -T0 -o "$OUT")
echo "$OUT"
