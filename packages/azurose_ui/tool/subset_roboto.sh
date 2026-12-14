#!/usr/bin/env bash
# Regenerates the bundled Roboto subsets from the upstream hinted fonts. The
# character set covers what Azurose displays: Latin and Latin-1 Supplement,
# Latin Extended-A/B, Latin Extended Additional (Vietnamese), combining
# diacritics, General Punctuation and currency symbols. Nothing else is
# bundled, and hinting is dropped (Flutter renders at any DPI from outlines, so
# the hinting tables are dead weight).
#
# Usage:
#   tool/subset_roboto.sh
#   AZUROSE_ROBOTO_SRC='/path/to/roboto/src/hinted' tool/subset_roboto.sh
#
# Without AZUROSE_ROBOTO_SRC the script downloads the upstream fonts at the
# commit pinned below. A local AZUROSE_ROBOTO_SRC must hold the same pinned
# files: their SHA-256 is checked either way.
#
# Requirements: fonttools 4.69.1 exactly (`pip install --user fonttools==4.69.1`)
# and curl. Output: fonts/roboto/Roboto-Regular.ttf and Roboto-Medium.ttf.
set -euo pipefail

pkg_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out_dir="$pkg_dir/fonts/roboto"

# google/roboto, pinned for reproducible output: src/hinted, 2017-01-05
# (Roboto 2.001047, the version the Material 3 type scale was drawn with).
upstream_commit=eaef3058ec9d4f426c013b29fae53345e1c36f67
upstream_base="https://raw.githubusercontent.com/google/roboto/${upstream_commit}/src/hinted"
regular_sha256=56a45233d29f11b4dfb86d248e921939d115778f87325e7ae8cc108383d6664d
medium_sha256=2879a5ecb7fbfa13a7fc3e2cdd7fecbf73aa45e91b541dfdfa2c442eed0aac21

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

verify_source() {
  local path="$1" expected="$2" actual
  actual="$(sha256_of "$path")"
  if [[ "$actual" != "$expected" ]]; then
    echo "SHA-256 mismatch for $path" >&2
    echo "  expected $expected" >&2
    echo "  actual   $actual" >&2
    echo "Use the pinned upstream file (see the header) or update the pin deliberately." >&2
    exit 1
  fi
}

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Reproducible output: fontTools stamps `head.modified` with the current time
# unless SOURCE_DATE_EPOCH is set, which would make every regeneration a binary
# diff. Pin it to the epoch (the pinned upstream commit date is irrelevant to
# the glyph data).
export SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-0}"

src_dir="$work"
if [[ -n "${AZUROSE_ROBOTO_SRC:-}" ]]; then
  src_dir="$AZUROSE_ROBOTO_SRC"
else
  for font in Roboto-Regular.ttf Roboto-Medium.ttf; do
    echo "downloading $upstream_base/$font"
    curl -fsSL "$upstream_base/$font" -o "$work/$font"
  done
fi

verify_source "$src_dir/Roboto-Regular.ttf" "$regular_sha256"
verify_source "$src_dir/Roboto-Medium.ttf" "$medium_sha256"

# Basic Latin, Latin-1 Supplement (without C1 controls), Latin Extended-A/B,
# combining diacritics, Latin Extended Additional (Vietnamese), General
# Punctuation and Currency Symbols. WP5.1 adds the two arrow glyphs the pinned
# Roboto has (up/down, for the Alt+↑/Alt+↓ shortcut hints) and the minus sign:
# ←, → and ↵ (U+21B5) do not exist in Roboto 2.001047 at all, so those hints
# keep relying on system fallback fonts on desktop.
unicode_ranges="U+0020-007E,U+00A0-00FF,U+0100-017F,U+0180-024F,U+0300-036F,U+1E00-1EFF,U+2000-206F,U+20A0-20CF,U+2191,U+2193,U+2212"

mkdir -p "$out_dir"

subset() {
  local weight="$1"
  local src="$src_dir/Roboto-$weight.ttf"
  local out="$out_dir/Roboto-$weight.ttf"
  local staged="$work/Roboto-$weight.ttf"
  echo "subsetting $src ($(wc -c <"$src") bytes)"
  # Keep the default layout feature set (kern, ccmp, mark, mkmk, ...) so
  # Vietnamese combining marks shape correctly, but drop hinting and its device
  # metrics: --no-hinting removes cvt/fpgm/prep and the glyph instructions,
  # --drop-tables removes hdmx/LTSH.
  python3 -m fontTools.subset "$src" \
    --unicodes="$unicode_ranges" \
    --no-hinting \
    --drop-tables+=hdmx,LTSH \
    --output-file="$staged"
  mv "$staged" "$out"
  echo "wrote $out ($(wc -c <"$out") bytes)"
}

subset Regular
subset Medium

python3 - "$out_dir" <<'PY'
import sys
from pathlib import Path
from fontTools.ttLib import TTFont

out_dir = Path(sys.argv[1])
samples = {
    0x00C0: "LATIN CAPITAL LETTER A WITH GRAVE",
    0x0111: "LATIN SMALL LETTER D WITH STROKE",
    0x01A1: "LATIN SMALL LETTER O WITH HORN",
    0x0301: "COMBINING ACUTE ACCENT",
    0x0323: "COMBINING DOT BELOW",
    0x1EA1: "LATIN SMALL LETTER A WITH DOT BELOW",
    0x1EBF: "LATIN SMALL LETTER E WITH CIRCUMFLEX AND ACUTE",
    0x1EF9: "LATIN SMALL LETTER Y WITH TILDE",
    0x2014: "EM DASH",
    0x2026: "HORIZONTAL ELLIPSIS",
    0x20AC: "EURO SIGN",
    0x2191: "UPWARDS ARROW",
    0x2193: "DOWNWARDS ARROW",
    0x2212: "MINUS SIGN",
}
hinting_tables = {"cvt ", "fpgm", "prep", "hdmx", "LTSH"}
total = 0
for weight in ("Regular", "Medium"):
    path = out_dir / f"Roboto-{weight}.ttf"
    font = TTFont(path)
    cmap = set(font.getBestCmap())
    missing = [f"U+{code:04X} {name}" for code, name in samples.items() if code not in cmap]
    if missing:
        sys.exit(f"{path} is missing glyphs: " + ", ".join(missing))
    leftover = hinting_tables.intersection(font.keys())
    if leftover:
        sys.exit(f"{path} still contains hinting tables: {sorted(leftover)}")
    total += path.stat().st_size
    print(f"{path.name}: {len(cmap)} codepoints, {len(font.getGlyphOrder())} glyphs")
print(f"total {total} bytes")
PY

echo "done"
