#!/usr/bin/env bash
# Builds an Arch Linux .pkg.tar.zst from the Flutter Linux release bundle:
#   packaging/linux/package-arch.sh            -> dist/azurose-<version>-1-<arch>.pkg.tar.zst
#   SKIP_BUILD=1 packaging/linux/package-arch.sh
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

WORK="$DIST/.arch-work-$$"
PKG="$WORK/pkg"
OUT="$DIST/azurose-${VERSION}-1-${RAW_ARCH}.pkg.tar.zst"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$PKG"

azurose_stage_root "$PKG" "$PKG/usr/share/licenses/azurose"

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
arch = ${RAW_ARCH}
license = EUPL-1.2
depend = gtk3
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
