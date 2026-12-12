#!/usr/bin/env bash
# Regenerates the bundled Material Symbols Rounded subset from the upstream
# variable font. The glyph set comes from tool/symbols.txt; nothing else is
# bundled.
#
# Usage:
#   tool/subset_symbols.sh
#   AZUROSE_SYMBOLS_SRC='/path/MaterialSymbolsRounded[FILL,GRAD,opsz,wght].ttf' tool/subset_symbols.sh
#
# Without AZUROSE_SYMBOLS_SRC the script downloads the upstream font at the
# commit pinned below. A local AZUROSE_SYMBOLS_SRC must be the same pinned file:
# its SHA-256 is checked either way.
#
# Requirements: fonttools 4.69.1 exactly (`pip install --user fonttools==4.69.1`)
# and curl. Output: fonts/material_symbols/MaterialSymbolsRounded.ttf, a static
# instance at FILL=0, GRAD=0, opsz=24, wght=400 (Flutter's Icon widget does not
# drive variable axes, so the subset is instanced rather than kept variable).
set -euo pipefail

pkg_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
symbols="$pkg_dir/tool/symbols.txt"
out="$pkg_dir/fonts/material_symbols/MaterialSymbolsRounded.ttf"

# google/material-design-icons, pinned for reproducible output.
upstream_commit=10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7
upstream_url="https://raw.githubusercontent.com/google/material-design-icons/${upstream_commit}/variablefont/MaterialSymbolsRounded%5BFILL%2CGRAD%2Copsz%2Cwght%5D.ttf"
source_sha256=7e74e36533ccee12c2b81e75bfcf3ccf123d3bb7e7e46d65d94445f23db0c97c

# Font binaries are reproducible only per fontTools release; a different
# version rewrites the tables and stamping rules.
fonttools_version=4.69.1

installed_fonttools="$(python3 -c 'import fontTools; print(fontTools.version)' 2>/dev/null || true)"
if [[ "$installed_fonttools" != "$fonttools_version" ]]; then
  echo "fonttools $fonttools_version required (found: ${installed_fonttools:-none})" >&2
  echo "run: pip install --user fonttools==$fonttools_version" >&2
  exit 1
fi

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Reproducible output: fontTools stamps `head.modified` with the current time
# unless SOURCE_DATE_EPOCH is set, which would make every regeneration a binary
# diff. Pin it to the epoch (the pinned upstream commit date is irrelevant to
# the glyph data).
export SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-0}"

if [[ -n "${AZUROSE_SYMBOLS_SRC:-}" ]]; then
  src="$AZUROSE_SYMBOLS_SRC"
else
  src="$work/MaterialSymbolsRounded[FILL,GRAD,opsz,wght].ttf"
  echo "downloading $upstream_url"
  curl -fsSL "$upstream_url" -o "$src"
fi

actual_sha256="$(sha256_of "$src")"
if [[ "$actual_sha256" != "$source_sha256" ]]; then
  echo "SHA-256 mismatch for $src" >&2
  echo "  expected $source_sha256" >&2
  echo "  actual   $actual_sha256" >&2
  echo "Use the pinned upstream file (see the header) or update the pin deliberately." >&2
  exit 1
fi

# "home e9b2" -> "U+E9B2"
unicodes="$(awk '!/^#/ && NF {printf "%sU+%s", (n++ ? "," : ""), toupper($2)}' "$symbols")"
if [[ -z "$unicodes" ]]; then
  echo "no codepoints found in $symbols" >&2
  exit 1
fi

mkdir -p "$(dirname "$out")"

# Drop shaping tables (icons are drawn by codepoint, never shaped), hinting and
# glyph names: they are a large share of an icon font and none is used.
python3 -m fontTools.subset "$src" \
  --unicodes="$unicodes" \
  --layout-features='' \
  --no-hinting \
  --desubroutinize \
  --output-file="$work/subset.ttf"

python3 -m fontTools.varLib.instancer \
  "$work/subset.ttf" \
  FILL=0 GRAD=0 opsz=24 wght=400 \
  --output "$out"

python3 - "$out" "$symbols" <<'PY'
import sys
from fontTools.ttLib import TTFont

font = TTFont(sys.argv[1])
cmap = set(font.getBestCmap())
missing = []
for line in open(sys.argv[2], encoding="utf-8"):
    line = line.strip()
    if not line or line.startswith("#"):
        continue
    name, codepoint = line.split()
    if int(codepoint, 16) not in cmap:
        missing.append(f"{name} (U+{codepoint.upper()})")
if missing:
    sys.exit("subset is missing glyphs: " + ", ".join(missing))
print(f"{len(cmap)} glyphs in {sys.argv[1]}")
PY

echo "wrote $out ($(wc -c <"$out") bytes)"
