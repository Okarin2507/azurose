#!/bin/sh
# Installs Azurose for the current user from a Flutter release bundle: the bundle in
# ~/.local/opt/azurose, a launcher in ~/.local/bin, app drawer entry and icons under
# ~/.local/share.
#   ./install.sh            (from the extracted release folder, or packaging/linux in a checkout
#                            after `flutter build linux --release`)
#   ./install.sh uninstall
# Runtime needs: libgtk-3.so.0 (GTK 3), libmpv.so.2 (mpv), libasound.so.2 (ALSA),
# libpipewire-0.3 (linked by the default build), and a shell that hosts StatusNotifierItem tray
# icons for background play. Your library in ~/.azurose is never touched.
set -eu
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
OPT="$HOME/.local/opt/azurose"
BIN="$HOME/.local/bin"
APPS="$HOME/.local/share/applications"
HICOLOR="$HOME/.local/share/icons/hicolor"
# Every icon the installer owns, relative to $HICOLOR.
ICON_FILES="16x16/apps/azurose.png 22x22/apps/azurose.png 24x24/apps/azurose.png
32x32/apps/azurose.png 48x48/apps/azurose.png 64x64/apps/azurose.png 128x128/apps/azurose.png
256x256/apps/azurose.png 512x512/apps/azurose.png scalable/apps/azurose.svg
symbolic/apps/azurose-symbolic.svg"

refresh_caches() {
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APPS" || true
  command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$HICOLOR" 2>/dev/null || true
}

if [ "${1:-}" = "uninstall" ]; then
  rm -rf "$OPT" "$BIN/azurose" "$APPS/azurose.desktop"
  for f in $ICON_FILES; do rm -f "$HICOLOR/$f"; done
  refresh_caches
  echo "Azurose removed. Your library in ~/.azurose was kept."
  exit 0
fi

# Release folder: the bundle (azurose, lib/, data/) sits next to this script.
# Checkout: packaging/linux/install.sh picks up app/build/linux/*/release/bundle.
BUNDLE=""
for d in "$HERE" "$HERE/../../app/build/linux"/*/release/bundle; do
  if [ -x "$d/azurose" ] && [ -d "$d/lib" ] && [ -d "$d/data" ]; then
    BUNDLE=$d
    break
  fi
done
[ -n "$BUNDLE" ] || {
  echo "Flutter bundle not found (expected azurose, lib/ and data/ next to install.sh)." >&2
  echo "Build it with: (cd app && flutter build linux --release)" >&2
  exit 1
}
[ -e "$BUNDLE/data/fontconfig/azurose-fonts.conf" ] || {
  echo "bundle is missing data/fontconfig/azurose-fonts.conf" >&2
  exit 1
}
[ -d "$HERE/icons/hicolor" ] || { echo "icons/hicolor not found next to install.sh" >&2; exit 1; }

mkdir -p "$OPT" "$BIN" "$APPS"
# Remove the iced-era binary before copying; a 1.0.0 upgrade must not leave it behind.
rm -f "$OPT/Azurose"
# Stage the new bundle beside the live one, then swap it in. A failed copy leaves the working
# install intact, and replacing the directories wholesale drops files the new bundle no longer has.
rm -rf "$OPT/azurose.new" "$OPT/lib.new" "$OPT/data.new"
# copy beside, then rename: replacing a running binary in place fails with "Text file busy"
install -m 755 "$BUNDLE/azurose" "$OPT/azurose.new"
cp -a "$BUNDLE/lib" "$OPT/lib.new"
cp -a "$BUNDLE/data" "$OPT/data.new"
rm -rf "$OPT/lib" "$OPT/data"
mv "$OPT/lib.new" "$OPT/lib"
mv "$OPT/data.new" "$OPT/data"
mv -f "$OPT/azurose.new" "$OPT/azurose"

apply_high_hz_engine() {
  [ "${AZUROSE_SKIP_HIGH_HZ_VSYNC:-0}" = "1" ] && return 0
  [ "$(uname -m)" = "x86_64" ] || return 0
  [ -f "$OPT/lib/libflutter_linux_gtk.so" ] || return 0
  if grep -a -q 'AZUROSE_DISABLE_HIGH_HZ_VSYNC' "$OPT/lib/libflutter_linux_gtk.so" 2>/dev/null; then
    return 0
  fi
  ENGINE_SCRIPT="$HERE/../../tools/linux-engine/install-patched-engine.sh"
  if [ -n "${AZUROSE_PATCHED_ENGINE:-}" ]; then
    if [ -f "$ENGINE_SCRIPT" ] && command -v bash >/dev/null 2>&1; then
      bash "$ENGINE_SCRIPT" "$AZUROSE_PATCHED_ENGINE" --bundle "$OPT"
    elif [ -f "$AZUROSE_PATCHED_ENGINE" ]; then
      cp -a "$OPT/lib/libflutter_linux_gtk.so" "$OPT/lib/libflutter_linux_gtk.so.stock"
      cp -a "$AZUROSE_PATCHED_ENGINE" "$OPT/lib/libflutter_linux_gtk.so.tmp"
      chmod 0755 "$OPT/lib/libflutter_linux_gtk.so.tmp"
      mv -f "$OPT/lib/libflutter_linux_gtk.so.tmp" "$OPT/lib/libflutter_linux_gtk.so"
    else
      echo "warning: AZUROSE_PATCHED_ENGINE not found: $AZUROSE_PATCHED_ENGINE" >&2
    fi
    return 0
  fi
  # From a git checkout, automatically re-apply the cached high-Hz engine (if present).
  if [ -f "$ENGINE_SCRIPT" ] && command -v bash >/dev/null 2>&1; then
    rc=0
    bash "$ENGINE_SCRIPT" --cached --bundle "$OPT" || rc=$?
    if [ "$rc" -eq 3 ]; then
      echo "tip: run tools/linux-engine/install-patched-engine.sh --from-ci --bundle \"$OPT\" for high-Hz VSync" >&2
    elif [ "$rc" -ne 0 ]; then
      echo "warning: kept stock 60 Hz Flutter engine (high-Hz patch install exited with $rc)" >&2
    fi
  fi
}
apply_high_hz_engine

for f in $ICON_FILES; do
  install -D -m 644 "$HERE/icons/hicolor/$f" "$HICOLOR/$f"
done
ln -sf "$OPT/azurose" "$BIN/azurose"
sed "s|@EXEC@|$OPT/azurose|" "$HERE/azurose.desktop" > "$APPS/azurose.desktop"
refresh_caches

have_lib() { ldconfig -p 2>/dev/null | grep -q "$1"; }
have_lib 'libgtk-3.so.0' || echo "warning: libgtk-3.so.0 not found, install GTK 3 (Arch: sudo pacman -S gtk3, Debian/Ubuntu: sudo apt install libgtk-3-0, Fedora: sudo dnf install gtk3)" >&2
have_lib 'libmpv.so.2' || echo "warning: libmpv.so.2 not found, install mpv (Arch: sudo pacman -S mpv, Debian/Ubuntu: sudo apt install libmpv2)" >&2
have_lib 'libasound.so.2' || echo "warning: libasound.so.2 not found, install alsa-lib (Debian/Ubuntu: libasound2)" >&2
have_lib 'libpipewire-0.3.so.0' || echo "warning: libpipewire-0.3.so.0 not found, install pipewire (the default build links it)" >&2
echo "Installed. Launch Azurose from the app drawer or run: azurose"
