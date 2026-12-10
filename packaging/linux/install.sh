#!/bin/sh
# Installs Azurose for the current user: the binary in ~/.local/opt/azurose,
# a launcher in ~/.local/bin, app drawer entry and icons under ~/.local/share.
#   ./install.sh            (from the extracted release folder, or packaging/linux in a checkout
#                            after `cargo build --release`)
#   ./install.sh uninstall
# Runtime needs: libmpv.so.2 (mpv), libasound.so.2 (ALSA), libpipewire-0.3 (linked by the
# default build), and a shell that hosts StatusNotifierItem tray icons for background play.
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

# Release folder: the binary sits next to this script as Azurose (or azurose).
# Checkout: packaging/linux/install.sh picks up target/release/azurose.
SRC=""
for f in "$HERE/Azurose" "$HERE/azurose" "$HERE/../../target/release/azurose"; do
  if [ -f "$f" ] && [ -x "$f" ]; then SRC="$f"; break; fi
done
[ -n "$SRC" ] || { echo "Azurose binary not found (run cargo build --release first)" >&2; exit 1; }
[ -d "$HERE/icons/hicolor" ] || { echo "icons/hicolor not found next to install.sh" >&2; exit 1; }

mkdir -p "$OPT" "$BIN" "$APPS"
# copy beside, then rename: replacing a running binary in place fails with "Text file busy"
install -m 755 "$SRC" "$OPT/Azurose.new" && mv -f "$OPT/Azurose.new" "$OPT/Azurose"
for f in $ICON_FILES; do
  install -D -m 644 "$HERE/icons/hicolor/$f" "$HICOLOR/$f"
done
ln -sf "$OPT/Azurose" "$BIN/azurose"
sed "s|@EXEC@|$OPT/Azurose|" "$HERE/azurose.desktop" > "$APPS/azurose.desktop"
refresh_caches

have_lib() { ldconfig -p 2>/dev/null | grep -q "$1"; }
have_lib 'libmpv.so.2' || echo "warning: libmpv.so.2 not found, install mpv (Arch: sudo pacman -S mpv, Debian/Ubuntu: sudo apt install libmpv2)" >&2
have_lib 'libasound.so.2' || echo "warning: libasound.so.2 not found, install alsa-lib (Debian/Ubuntu: libasound2)" >&2
have_lib 'libpipewire-0.3.so.0' || echo "warning: libpipewire-0.3.so.0 not found, install pipewire (the default build links it)" >&2
echo "Installed. Launch Azurose from the app drawer or run: azurose"
