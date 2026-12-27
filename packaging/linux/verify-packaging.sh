#!/usr/bin/env bash
# WP5.10 packaging smoke test. Builds every Linux package from a synthetic Flutter bundle in a
# scratch directory (no root, no Flutter SDK, no ~/.azurose), then inspects each archive:
#   - /usr/lib/azurose/{azurose,lib/,data/} and the /usr/bin/azurose symlink
#   - data/fontconfig/azurose-fonts.conf, data/flutter_assets/, data/icudtl.dat
#   - libapp.so, libflutter_linux_gtk.so, libazurose_bridge.so
#   - desktop entry, hicolor icons and the versioned package metadata
#   - the GTK3 runtime dependency in every format
#   - SHA256SUMS.txt and the in-place tar.gz install/upgrade/uninstall path
#
#   packaging/linux/verify-packaging.sh
set -euo pipefail
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/../.." && pwd)
HELPER="$HERE/package-layout.py"
cd "$ROOT"

WORK=$(mktemp -d "${TMPDIR:-/tmp}/azurose-pkg-verify.XXXXXX")
trap 'rm -rf "$WORK"' EXIT
BUNDLE="$WORK/bundle"
DIST="$WORK/dist"
mkdir -p "$DIST"

FAILED=0
fail() {
  echo "FAIL: $*" >&2
  FAILED=1
}
ok() { echo "ok: $*"; }

# --- synthetic Flutter release bundle -------------------------------------------------------
mkdir -p "$BUNDLE/lib" "$BUNDLE/data/flutter_assets" "$BUNDLE/data/fontconfig"
printf '#!/bin/sh\nexit 0\n' > "$BUNDLE/azurose"
chmod 755 "$BUNDLE/azurose"
printf 'fake Dart AOT\n' > "$BUNDLE/lib/libapp.so"
printf 'fake Flutter engine\n' > "$BUNDLE/lib/libflutter_linux_gtk.so"
printf 'fake bridge\n' > "$BUNDLE/lib/libazurose_bridge.so"
ln -s libapp.so "$BUNDLE/lib/libapp.so.1"
printf 'fake ICU\n' > "$BUNDLE/data/icudtl.dat"
printf '{}\n' > "$BUNDLE/data/flutter_assets/AssetManifest.json"
printf 'extra\n' > "$BUNDLE/data/flutter_assets/extra.dat"
cp "$ROOT/app/linux/azurose-fonts.conf" "$BUNDLE/data/fontconfig/azurose-fonts.conf"

export BUNDLE_DIR="$BUNDLE" DIST_DIR="$DIST" SKIP_BUILD=1
if ! "$HERE/package-all.sh" >"$WORK/package-all.out" 2>"$WORK/package-all.err"; then
  cat "$WORK/package-all.err" >&2
  echo "FAIL: package-all.sh did not build the packages" >&2
  exit 1
fi
ok "package-all.sh built .tar.gz, .deb, .rpm, .pkg.tar.zst and SHA256SUMS.txt"

TARBALL=$(find "$DIST" -maxdepth 1 -name '*.tar.gz' | head -n 1)
DEB=$(find "$DIST" -maxdepth 1 -name '*.deb' | head -n 1)
RPM=$(find "$DIST" -maxdepth 1 -name '*.rpm' | head -n 1)
ARCHPKG=$(find "$DIST" -maxdepth 1 -name '*.pkg.tar.zst' | head -n 1)
for f in "$TARBALL" "$DEB" "$RPM" "$ARCHPKG"; do
  [ -n "$f" ] && [ -f "$f" ] || fail "missing package ($f)"
done
[ "$FAILED" = 0 ] || exit 1

PREFIX=$(basename "$TARBALL" .tar.gz)

list_entries() { python3 "$HELPER" entries "$1" > "$2"; }
has() {
  awk -F '\t' -v p="$2" -v t="${3:-}" '$2 == p && (t == "" || $1 == t) { found = 1 } END { exit !found }' "$1"
}
has_link_to() {
  awk -F '\t' -v p="$2" -v target="$3" \
    '$2 == p && $1 == "link" && $3 == target { found = 1 } END { exit !found }' "$1"
}
member_is() {
  if python3 "$HELPER" file "$1" "$2" | cmp -s - "$3"; then
    ok "$4 keeps its bundle content"
  else
    fail "$4 changed $2"
  fi
}
check_tar() {
  local list=$1
  local base=$PREFIX
  for rel in azurose lib/libapp.so lib/libflutter_linux_gtk.so lib/libazurose_bridge.so \
    data/icudtl.dat data/flutter_assets/AssetManifest.json data/flutter_assets/extra.dat \
    data/fontconfig/azurose-fonts.conf install.sh azurose.desktop LICENSE NOTICE.md \
    Roboto-LICENSE.txt icons/hicolor/512x512/apps/azurose.png \
    icons/hicolor/scalable/apps/azurose.svg icons/hicolor/symbolic/apps/azurose-symbolic.svg; do
    has "$list" "/$base/$rel" file || fail "tarball is missing $rel"
  done
  has_link_to "$list" "/$base/lib/libapp.so.1" "libapp.so" ||
    fail "tarball did not preserve the lib/ symlink"
  python3 "$HELPER" file "$TARBALL" "/$base/install.sh" | grep -qF "have_lib 'libgtk-3.so.0'" ||
    fail "tarball install.sh does not check the GTK3 runtime"
  member_is "$TARBALL" "/$base/data/fontconfig/azurose-fonts.conf" \
    "$ROOT/app/linux/azurose-fonts.conf" "tarball"
  ok "tarball bundle tree and metadata"
}
check_binary_package() {
  local file=$1
  local list=$2
  local name=$3
  for rel in usr/lib/azurose/azurose usr/lib/azurose/lib/libapp.so \
    usr/lib/azurose/lib/libflutter_linux_gtk.so usr/lib/azurose/lib/libazurose_bridge.so \
    usr/lib/azurose/data/icudtl.dat usr/lib/azurose/data/flutter_assets/AssetManifest.json \
    usr/lib/azurose/data/flutter_assets/extra.dat \
    usr/lib/azurose/data/fontconfig/azurose-fonts.conf \
    usr/share/applications/azurose.desktop \
    usr/share/icons/hicolor/512x512/apps/azurose.png \
    usr/share/icons/hicolor/scalable/apps/azurose.svg \
    usr/share/icons/hicolor/symbolic/apps/azurose-symbolic.svg; do
    has "$list" "/$rel" file || fail "$name is missing /$rel"
  done
  # Directory entries matter for clean removal (portable RPMs used to omit them).
  # RPMs must only own package-private dirs (not shared /usr/bin or /usr/lib owned by `filesystem`).
  for rel in usr/lib/azurose usr/lib/azurose/lib usr/lib/azurose/data \
    usr/lib/azurose/data/flutter_assets usr/lib/azurose/data/fontconfig; do
    has "$list" "/$rel" dir || fail "$name is missing the /$rel directory entry"
  done
  if [ "$name" = ".rpm" ]; then
    for rel in usr usr/bin usr/lib usr/share; do
      if has "$list" "/$rel" dir; then
        fail ".rpm must not own shared system directory /$rel"
      fi
    done
  else
    for rel in usr/bin usr/lib; do
      has "$list" "/$rel" dir || fail "$name is missing the /$rel directory entry"
    done
  fi
  has_link_to "$list" "/usr/bin/azurose" "../lib/azurose/azurose" ||
    fail "$name has no /usr/bin/azurose -> ../lib/azurose/azurose symlink"
  has_link_to "$list" "/usr/lib/azurose/lib/libapp.so.1" "libapp.so" ||
    fail "$name did not preserve the lib/ symlink"
  local desktop="$WORK/desktop-$name.txt"
  python3 "$HELPER" file "$file" /usr/share/applications/azurose.desktop > "$desktop" ||
    fail "$name has no desktop entry"
  for expected in 'Exec=/usr/bin/azurose %F' 'Icon=azurose' 'StartupWMClass=dev.okarin.azurose' \
    'Name=Azurose' 'MimeType=audio/flac;audio/mpeg;'; do
    grep -qF "$expected" "$desktop" || fail "$name desktop entry lacks: $expected"
  done
  member_is "$file" /usr/lib/azurose/data/fontconfig/azurose-fonts.conf \
    "$ROOT/app/linux/azurose-fonts.conf" "$name"
  ok "$name bundle tree, desktop entry, icons and symlink"
}

# --- tarball -------------------------------------------------------------------------------
TAR_LIST="$WORK/tar.entries"
list_entries "$TARBALL" "$TAR_LIST"
check_tar "$TAR_LIST"

# --- .deb ----------------------------------------------------------------------------------
DEB_LIST="$WORK/deb.entries"
list_entries "$DEB" "$DEB_LIST"
check_binary_package "$DEB" "$DEB_LIST" ".deb"
python3 "$HELPER" deb-control "$DEB" > "$WORK/deb.control"
grep -qE '^Depends:.*libgtk-3-0t64 \| libgtk-3-0' "$WORK/deb.control" ||
  fail ".deb does not depend on libgtk-3-0t64 | libgtk-3-0"
grep -q '^Package: azurose$' "$WORK/deb.control" || fail ".deb package name changed"
ok ".deb GTK3 dependency and package name"

# GLIBC/GLib detection must scan every bundle ELF, not only the small runner. A fake objdump
# reports GLIBC_2.34 for azurose and GLIBC_2.39 + a GLib 2.80 symbol for libazurose_bridge.so.
FAKEBIN="$WORK/fakebin"
mkdir -p "$FAKEBIN"
cat > "$FAKEBIN/objdump" <<'EOF'
#!/bin/sh
case "$2" in
  */azurose) echo "0000000000000000      DF *UND* 0000000000000000  GLIBC_2.34 printf" ;;
  */lib/libazurose_bridge.so)
    echo "0000000000000000      DF *UND* 0000000000000000  GLIBC_2.39 g_once_init_enter_pointer"
    echo "0000000000000000      DF *UND* 0000000000000000  GLIB_2.80 g_once_init_enter_pointer"
    i=0
    while [ "$i" -lt 2500 ]; do
      echo "0000000000000000      DF *UND* 0000000000000000  GLIBC_2.2.5 padding_symbol_$i"
      i=$((i + 1))
    done
    ;;
esac
EOF
chmod +x "$FAKEBIN/objdump"
GLIBC_DIST="$WORK/dist-glibc"
mkdir -p "$GLIBC_DIST"
if (cd "$WORK" && PATH="$FAKEBIN:$PATH" BUNDLE_DIR="$BUNDLE" DIST_DIR="$GLIBC_DIST" \
  SKIP_BUILD=1 "$HERE/package-deb.sh" >"$WORK/deb-glibc.out" 2>"$WORK/deb-glibc.err"); then
  DEB_GLIBC=$(find "$GLIBC_DIST" -maxdepth 1 -name '*.deb' | head -n 1)
  python3 "$HELPER" deb-control "$DEB_GLIBC" > "$WORK/deb-glibc.control"
  grep -q 'libc6 (>= 2.39)' "$WORK/deb-glibc.control" ||
    fail "GLIBC scan did not take the highest lib/*.so requirement"
  grep -q 'libglib2.0-0t64 (>= 2.80) | libglib2.0-0 (>= 2.80)' "$WORK/deb-glibc.control" ||
    fail "GLib 2.80 floor was not detected"
  ok ".deb takes the highest GLIBC floor and detects the GLib 2.80 symbol"
else
  cat "$WORK/deb-glibc.err" >&2
  fail "package-deb.sh failed with the fake objdump"
fi

# --- .rpm ----------------------------------------------------------------------------------
RPM_LIST="$WORK/rpm.entries"
list_entries "$RPM" "$RPM_LIST"
check_binary_package "$RPM" "$RPM_LIST" ".rpm"
if python3 "$HELPER" rpm-requires "$RPM" | grep -qx 'gtk3'; then
  ok ".rpm GTK3 dependency"
else
  fail ".rpm does not require gtk3"
fi
# The spec is used whenever the host has rpmbuild, so check it even though this run may use the
# portable fallback builder.
grep -qE '^Requires:[[:space:]]+gtk3$' "$HERE/azurose.spec" ||
  fail "azurose.spec does not require gtk3"
grep -q "makedepends=('rustup'" "$HERE/PKGBUILD" ||
  fail "PKGBUILD does not build with rustup (Cargokit needs it on PATH)"
ok "spec and PKGBUILD metadata declare gtk3 and rustup"

# --- .pkg.tar.zst --------------------------------------------------------------------------
ARCH_LIST="$WORK/arch.entries"
list_entries "$ARCHPKG" "$ARCH_LIST"
check_binary_package "$ARCHPKG" "$ARCH_LIST" ".pkg.tar.zst"
python3 "$HELPER" pkginfo "$ARCHPKG" > "$WORK/pkginfo"
grep -qx 'depend = gtk3' "$WORK/pkginfo" || fail ".pkg.tar.zst does not depend on gtk3"
grep -qx 'pkgname = azurose' "$WORK/pkginfo" || fail ".pkg.tar.zst package name changed"
ok ".pkg.tar.zst GTK3 dependency and package name"

# --- checksums -----------------------------------------------------------------------------
if [ "$(wc -l < "$DIST/SHA256SUMS.txt")" -eq 4 ]; then
  ok "SHA256SUMS.txt lists four packages"
else
  fail "SHA256SUMS.txt does not list four packages"
fi
if (cd "$DIST" && sha256sum -c --quiet SHA256SUMS.txt); then
  ok "SHA256SUMS.txt verifies"
else
  fail "SHA256SUMS.txt does not verify"
fi

# --- bundle discovery and incomplete-bundle guards -----------------------------------------
BROKEN="$WORK/broken-bundle"
cp -a "$BUNDLE" "$BROKEN"
rm -f "$BROKEN/lib/libazurose_bridge.so"
if BUNDLE_DIR="$BROKEN" DIST_DIR="$WORK/dist-broken" SKIP_BUILD=1 "$HERE/package-deb.sh" \
  >"$WORK/broken.out" 2>"$WORK/broken.err"; then
  fail "packaging accepted a bundle without lib/libazurose_bridge.so"
else
  grep -q 'lib/libazurose_bridge.so' "$WORK/broken.err" ||
    fail "the incomplete-bundle error does not name the missing file"
  ok "azurose_require_bundle rejects an incomplete bundle"
fi

RELCWD="$WORK/relative-cwd"
mkdir -p "$RELCWD"
cp -a "$BUNDLE" "$RELCWD/bundle"
if (cd "$RELCWD" && BUNDLE_DIR=bundle DIST_DIR=out SKIP_BUILD=1 "$HERE/package-deb.sh" \
  >"$WORK/relative.out" 2>"$WORK/relative.err"); then
  if find "$RELCWD/out" -maxdepth 1 -name '*.deb' | grep -q .; then
    ok "relative BUNDLE_DIR/DIST_DIR resolve against the caller's cwd"
  else
    fail "relative DIST_DIR did not receive the package"
  fi
else
  cat "$WORK/relative.err" >&2
  fail "relative BUNDLE_DIR/DIST_DIR were resolved against the repo root"
fi

ARCHROOT="$WORK/arch-root"
mkdir -p "$ARCHROOT/app/build/linux/x64/release/bundle" \
  "$ARCHROOT/app/build/linux/arm64/release/bundle"
SELECTED=$(BUNDLE_DIR= ROOT="$ARCHROOT" TAR_ARCH=x64 CALLER_PWD="$WORK" sh -c \
  '. "$1/lib.sh"; azurose_find_bundle; printf "%s\n" "$BUNDLE"' _ "$HERE")
if [ "$SELECTED" = "$ARCHROOT/app/build/linux/x64/release/bundle" ]; then
  ok "bundle discovery prefers the host Flutter architecture (x64)"
else
  fail "bundle discovery picked a different architecture: $SELECTED"
fi

# --- tarball install / upgrade over iced 1.0.0 / uninstall ---------------------------------
INSTALL_ROOT="$WORK/untar"
mkdir -p "$INSTALL_ROOT"
tar -C "$INSTALL_ROOT" -xzf "$TARBALL"
RELEASE="$INSTALL_ROOT/$PREFIX"
[ -d "$RELEASE" ] || fail "tarball did not unpack to $PREFIX"

smoke_install() {
  local home=$1
  local label=$2
  mkdir -p "$home"
  if ! HOME="$home" "$RELEASE/install.sh" >"$WORK/install-$label.log" 2>&1; then
    cat "$WORK/install-$label.log" >&2
    fail "$label install.sh failed"
    return
  fi
  local opt="$home/.local/opt/azurose"
  [ -x "$opt/azurose" ] || fail "$label: $opt/azurose is not executable"
  [ -f "$opt/lib/libapp.so" ] || fail "$label: bundle lib/ was not installed"
  [ -f "$opt/lib/libflutter_linux_gtk.so" ] || fail "$label: Flutter engine library missing"
  [ -f "$opt/lib/libazurose_bridge.so" ] || fail "$label: bridge library missing"
  [ -f "$opt/data/icudtl.dat" ] || fail "$label: data/icudtl.dat missing"
  [ -f "$opt/data/flutter_assets/extra.dat" ] || fail "$label: data/flutter_assets missing"
  [ -f "$opt/data/fontconfig/azurose-fonts.conf" ] ||
    fail "$label: data/fontconfig/azurose-fonts.conf missing"
  [ "$(readlink "$home/.local/bin/azurose")" = "$opt/azurose" ] ||
    fail "$label: ~/.local/bin/azurose is not linked to the bundle"
  grep -qF "Exec=$opt/azurose %F" "$home/.local/share/applications/azurose.desktop" ||
    fail "$label: desktop entry does not point at the installed bundle"
  grep -qF 'Icon=azurose' "$home/.local/share/applications/azurose.desktop" ||
    fail "$label: desktop entry lost its icon"
  [ ! -e "$opt/Azurose" ] || fail "$label: the iced-era Azurose binary was left behind"
}

HOME_A="$WORK/home-a"
mkdir -p "$HOME_A/.local/opt/azurose" "$HOME_A/.azurose"
printf 'legacy iced binary\n' > "$HOME_A/.local/opt/azurose/Azurose"
chmod 755 "$HOME_A/.local/opt/azurose/Azurose"
mkdir -p "$HOME_A/.local/opt/azurose/lib" "$HOME_A/.local/opt/azurose/data"
printf 'stale library\n' > "$HOME_A/.local/opt/azurose/lib/stale.so"
printf 'stale data\n' > "$HOME_A/.local/opt/azurose/data/stale.dat"
printf '{"library":["keep me"]}\n' > "$HOME_A/.azurose/settings.json"
LIBRARY_BEFORE=$(sha256sum "$HOME_A/.azurose/settings.json")
smoke_install "$HOME_A" "upgrade"
OPT_A="$HOME_A/.local/opt/azurose"
[ ! -e "$OPT_A/lib/stale.so" ] || fail "install left a stale lib/ file behind"
[ ! -e "$OPT_A/data/stale.dat" ] || fail "install left a stale data/ file behind"
LIBRARY_AFTER=$(sha256sum "$HOME_A/.azurose/settings.json")
[ "$LIBRARY_BEFORE" = "$LIBRARY_AFTER" ] || fail "install.sh touched ~/.azurose"
ok "tar.gz install upgrades in place, drops stale bundle files and keeps ~/.azurose"

HOME="$HOME_A" "$RELEASE/install.sh" uninstall >"$WORK/uninstall.log" 2>&1 ||
  fail "install.sh uninstall failed"
[ ! -e "$HOME_A/.local/opt/azurose" ] || fail "uninstall left ~/.local/opt/azurose behind"
[ ! -e "$HOME_A/.local/bin/azurose" ] || fail "uninstall left the launcher behind"
[ ! -e "$HOME_A/.local/share/applications/azurose.desktop" ] ||
  fail "uninstall left the desktop entry behind"
[ -f "$HOME_A/.azurose/settings.json" ] || fail "uninstall removed the library data"
ok "tar.gz uninstall removes the app and keeps ~/.azurose"

HOME_B="$WORK/home-b"
smoke_install "$HOME_B" "fresh"
[ ! -e "$HOME_B/.azurose" ] || fail "a fresh install created ~/.azurose"
ok "tar.gz install does not create ~/.azurose"

# --- staging swap: a failed copy must keep the working install -------------------------------
HOME_C="$WORK/home-c"
smoke_install "$HOME_C" "atomic"
OPT_C="$HOME_C/.local/opt/azurose"
printf 'old lib\n' > "$OPT_C/lib/old-marker.so"
printf 'old data\n' > "$OPT_C/data/old-marker.dat"
BROKEN_REL="$WORK/broken-release"
cp -a "$RELEASE" "$BROKEN_REL"
chmod 000 "$BROKEN_REL/data/icudtl.dat"
if [ "$(id -u)" -ne 0 ]; then
  if HOME="$HOME_C" "$BROKEN_REL/install.sh" >"$WORK/install-atomic.log" 2>&1; then
    fail "install.sh succeeded despite an unreadable bundle file"
  else
    [ -f "$OPT_C/lib/old-marker.so" ] ||
      fail "a failed install removed the live lib/ before staging finished"
    [ -f "$OPT_C/data/old-marker.dat" ] ||
      fail "a failed install removed the live data/ before staging finished"
    ok "a failed copy leaves the working install intact"
  fi
  chmod 644 "$BROKEN_REL/data/icudtl.dat"
else
  echo "skip: the atomic-install test needs a non-root user" >&2
fi

# --- install-from-ci ref selection ----------------------------------------------------------
CI_TEST="$WORK/ci-ref"
CI_ORIGIN="$WORK/ci-origin.git"
mkdir -p "$CI_TEST/packaging/linux"
cp "$HERE/install-from-ci.sh" "$CI_TEST/packaging/linux/"
git init -q "$CI_TEST"
git -C "$CI_TEST" config user.email test@example.invalid
git -C "$CI_TEST" config user.name "Azurose test"
printf 'a\n' > "$CI_TEST/a"
git -C "$CI_TEST" add a
git -C "$CI_TEST" commit -qm A
SHA_A=$(git -C "$CI_TEST" rev-parse HEAD)
printf 'b\n' > "$CI_TEST/b"
git -C "$CI_TEST" add b
git -C "$CI_TEST" commit -qm B
SHA_B=$(git -C "$CI_TEST" rev-parse HEAD)
git -C "$CI_TEST" checkout -q -B feature "$SHA_A"
git init -q --bare "$CI_ORIGIN"
git -C "$CI_TEST" remote add origin "$CI_ORIGIN"
# main contains HEAD but its tip is newer; dev is the branch whose tip is HEAD.
git -C "$CI_TEST" update-ref refs/remotes/origin/main "$SHA_B"
git -C "$CI_TEST" update-ref refs/remotes/origin/dev "$SHA_A"
if (cd "$CI_TEST" && ./packaging/linux/install-from-ci.sh --print-ref \
  >"$WORK/ci-ref-1.out" 2>"$WORK/ci-ref-1.err"); then
  if [ "$(cat "$WORK/ci-ref-1.out")" = "dev" ]; then
    ok "install-from-ci dispatches the ref whose tip equals HEAD"
  else
    fail "install-from-ci chose $(cat "$WORK/ci-ref-1.out") instead of dev"
  fi
else
  cat "$WORK/ci-ref-1.err" >&2
  fail "install-from-ci --print-ref failed for a pushed tip"
fi
# No ref tip equals HEAD: refuse to dispatch instead of building a different commit.
git -C "$CI_TEST" update-ref refs/remotes/origin/dev "$SHA_B"
if (cd "$CI_TEST" && ./packaging/linux/install-from-ci.sh --print-ref \
  >"$WORK/ci-ref-2.out" 2>"$WORK/ci-ref-2.err"); then
  fail "install-from-ci selected a ref whose tip is not HEAD"
else
  ok "install-from-ci refuses a ref that only contains HEAD"
fi

if [ "$FAILED" -ne 0 ]; then
  echo "packaging verification FAILED" >&2
  exit 1
fi
echo "packaging verification passed"
