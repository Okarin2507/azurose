# Shared helpers for the Linux packaging scripts. Source after setting HERE and ROOT:
#
#   HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
#   ROOT=$(CDPATH= cd -- "$HERE/../.." && pwd)
#   . "$HERE/lib.sh"
#   azurose_setup
#   azurose_build_bundle
#   azurose_require_bundle
#
# Every script accepts the same overrides:
#   BUNDLE_DIR=$path      package an existing Flutter release bundle instead of building one
#   DIST_DIR=$path        write packages there instead of <repo>/dist
#   SKIP_BUILD=1          never run `flutter build linux --release`
#   FLUTTER=$path         flutter executable (default: `flutter` on PATH)
#   CALLER_PWD=$path      internal: the cwd before the script cd'd to the repo root, so relative
#                         BUNDLE_DIR/DIST_DIR values resolve against the caller's cwd.
#
# WP5.10: packages install the complete Flutter bundle unchanged at
# /usr/lib/azurose/{azurose,lib/,data/} and link /usr/bin/azurose to it. `data/` keeps
# fontconfig/azurose-fonts.conf, flutter_assets/ and icudtl.dat; main.cc resolves the font
# config from /proc/self/exe, which the kernel resolves through the /usr/bin symlink.

AZUROSE_ICONS="16x16/apps/azurose.png 22x22/apps/azurose.png 24x24/apps/azurose.png
32x32/apps/azurose.png 48x48/apps/azurose.png 64x64/apps/azurose.png 128x128/apps/azurose.png
256x256/apps/azurose.png 512x512/apps/azurose.png scalable/apps/azurose.svg
symbolic/apps/azurose-symbolic.svg"

azurose_find_bundle() {
  if [ -n "${BUNDLE_DIR:-}" ]; then
    case $BUNDLE_DIR in
      /*) ;;
      *) BUNDLE_DIR=${CALLER_PWD:-$PWD}/$BUNDLE_DIR ;;
    esac
    BUNDLE=$(CDPATH= cd -- "$BUNDLE_DIR" && pwd) || {
      echo "BUNDLE_DIR is not a directory: $BUNDLE_DIR" >&2
      exit 1
    }
    return
  fi
  BUNDLE=""
  # Prefer the bundle matching this machine's Flutter arch (x64/arm64) so a checkout that has
  # bundles for several architectures never packages the wrong one.
  if [ -n "${TAR_ARCH:-}" ] && [ -d "$ROOT/app/build/linux/$TAR_ARCH/release/bundle" ]; then
    BUNDLE=$ROOT/app/build/linux/$TAR_ARCH/release/bundle
    return
  fi
  for d in "$ROOT"/app/build/linux/*/release/bundle; do
    if [ -d "$d" ]; then
      BUNDLE=$d
      break
    fi
  done
}

azurose_setup() {
  VERSION=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n 1)
  [ -n "$VERSION" ] || {
    echo "workspace version not found in Cargo.toml" >&2
    exit 1
  }
  APP_VERSION=$(sed -n 's/^version:[[:space:]]*\([^+[:space:]]*\).*/\1/p' "$ROOT/app/pubspec.yaml" | head -n 1)
  if [ -n "$APP_VERSION" ] && [ "$APP_VERSION" != "$VERSION" ]; then
    echo "version mismatch: Cargo.toml has $VERSION, app/pubspec.yaml has $APP_VERSION" >&2
    exit 1
  fi

  RAW_ARCH=$(uname -m)
  case "$RAW_ARCH" in
    x86_64) DEB_ARCH=amd64; TAR_ARCH=x64 ;;
    aarch64) DEB_ARCH=arm64; TAR_ARCH=arm64 ;;
    *) DEB_ARCH=$RAW_ARCH; TAR_ARCH=$RAW_ARCH ;;
  esac

  DIST=${DIST_DIR:-"$ROOT/dist"}
  case $DIST in
    /*) ;;
    *) DIST=${CALLER_PWD:-$PWD}/$DIST ;;
  esac
  mkdir -p "$DIST"
  DIST=$(CDPATH= cd -- "$DIST" && pwd)
  azurose_find_bundle
}

azurose_build_bundle() {
  [ "${SKIP_BUILD:-0}" = "1" ] && return 0
  [ -n "${BUNDLE_DIR:-}" ] && return 0
  FLUTTER_BIN=${FLUTTER:-flutter}
  command -v "$FLUTTER_BIN" >/dev/null 2>&1 || {
    echo "$FLUTTER_BIN not found: install the Flutter SDK or set FLUTTER=/path/to/flutter" >&2
    exit 1
  }
  echo "Building the Flutter Linux release bundle ..." >&2
  (cd "$ROOT/app" && "$FLUTTER_BIN" build linux --release --split-debug-info=build/debug-info) >&2
  azurose_find_bundle
}

azurose_require_bundle() {
  [ -n "$BUNDLE" ] || {
    echo "Flutter bundle not found under app/build/linux/*/release/bundle." >&2
    echo "Build it with: (cd app && flutter build linux --release), or set BUNDLE_DIR." >&2
    exit 1
  }
  missing=""
  for rel in azurose lib/libapp.so lib/libflutter_linux_gtk.so lib/libazurose_bridge.so \
    data/icudtl.dat data/fontconfig/azurose-fonts.conf; do
    [ -e "$BUNDLE/$rel" ] || missing="$missing $rel"
  done
  [ -d "$BUNDLE/data/flutter_assets" ] || missing="$missing data/flutter_assets/"
  [ -x "$BUNDLE/azurose" ] || missing="$missing (executable) azurose"
  [ -z "$missing" ] || {
    echo "incomplete Flutter bundle at $BUNDLE:$missing" >&2
    echo "Rebuild it with: (cd app && flutter build linux --release)" >&2
    exit 1
  }
}

# Install the bundle plus desktop entry, icons and licenses into a package root. The bundle is
# copied verbatim (cp -a) so data/, lib/ and every override stay exactly as Flutter produced them.
#   $1 package root (staging directory)
#   $2 license directory inside that root
azurose_stage_root() {
  prefix=$1
  licenses=$2
  mkdir -p "$prefix/usr/lib/azurose" "$prefix/usr/bin" \
    "$prefix/usr/share/applications" "$prefix/usr/share/icons/hicolor" "$licenses"
  cp -a "$BUNDLE/." "$prefix/usr/lib/azurose/"
  chmod 755 "$prefix/usr/lib/azurose/azurose"
  rm -f "$prefix/usr/bin/azurose"
  ln -s ../lib/azurose/azurose "$prefix/usr/bin/azurose"
  sed 's|@EXEC@|/usr/bin/azurose|' "$HERE/azurose.desktop" \
    > "$prefix/usr/share/applications/azurose.desktop"
  chmod 644 "$prefix/usr/share/applications/azurose.desktop"
  for f in $AZUROSE_ICONS; do
    install -D -m 644 "$HERE/icons/hicolor/$f" "$prefix/usr/share/icons/hicolor/$f"
  done
  install -m 644 "$ROOT/LICENSE" "$licenses/LICENSE"
  install -m 644 "$ROOT/NOTICE.md" "$licenses/NOTICE.md"
  install -m 644 "$ROOT/packages/azurose_ui/fonts/roboto/LICENSE.txt" "$licenses/Roboto-LICENSE.txt"
}
