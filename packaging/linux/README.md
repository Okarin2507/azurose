# Linux packaging (Flutter)

These scripts package the **Flutter** app. They consume the release bundle produced by
`(cd app && flutter build linux --release)` — `app/build/linux/<x64|arm64>/release/bundle/` —
and never rebuild the bundle themselves unless asked to.

Every package installs the bundle **unchanged** at `/usr/lib/azurose/`:

```
/usr/lib/azurose/
  azurose                         # Flutter runner (the bundle root)
  lib/
    libapp.so
    libflutter_linux_gtk.so
    libazurose_bridge.so
  data/
    icudtl.dat
    flutter_assets/…              # AOT snapshot, Material fonts, shaders, version.json
    fontconfig/azurose-fonts.conf # WP4.5 policy, resolved from /proc/self/exe
/usr/bin/azurose -> ../lib/azurose/azurose
```

`data/` must stay complete: `main.cc` resolves `data/fontconfig/azurose-fonts.conf` next to the
real executable, and the Flutter engine reads `data/icudtl.dat` and `data/flutter_assets/`.
`azurose_stage_root` in `lib.sh` copies the tree with `cp -a`, so the `lib/` symlinks and every
asset survive byte for byte.

The desktop entry file name (`azurose.desktop`), package name (`azurose`), hicolor icons and MIME
types are unchanged from 1.0.0, so an install upgrades in place. `Exec` points at
`/usr/bin/azurose` (or `~/.local/opt/azurose/azurose` for the tarball), `Icon=azurose`, and
`StartupWMClass=dev.okarin.azurose` follows the Flutter runner's `g_set_prgname(APPLICATION_ID)`.

## Scripts

| Script | Does |
|---|---|
| `install.sh` | installs a release bundle for the current user in `~/.local/opt/azurose` (replacing the iced-era `Azurose` binary), a launcher in `~/.local/bin`, `azurose.desktop` and the hicolor icons. `install.sh uninstall` removes the app and keeps `~/.azurose`. |
| `package.sh` | packs the bundle plus `install.sh` into `dist/azurose-<version>-linux-<arch>.tar.gz`. |
| `package-deb.sh` | builds `dist/azurose_<version>_<arch>.deb` for Debian / Ubuntu / Mint (`ar` + `tar`, no `dpkg-deb` needed). Depends on `libgtk-3-0t64 \| libgtk-3-0`, libmpv, ALSA and PipeWire. |
| `package-rpm.sh` | builds `dist/azurose-<version>-1.<arch>.rpm` for Fedora / openSUSE / RHEL (uses `rpmbuild` + `azurose.spec` when available, else the portable `rpm-builder.py`). Requires `gtk3`. |
| `package-arch.sh` / `PKGBUILD` / `PKGBUILD-bin` | builds `dist/azurose-<version>-1-<arch>.pkg.tar.zst` (`bsdtar` + `zstd`) or installs via `makepkg -si`. Depends on `gtk3`. |
| `package-all.sh` | builds the bundle once and generates `.tar.gz`, `.deb`, `.rpm`, `.pkg.tar.zst` and `dist/SHA256SUMS.txt`. |
| `install-from-ci.sh` | downloads the `azurose-linux-bundle` artifact of `flutter.yml` for HEAD and installs it. |
| `verify-packaging.sh` | packages a synthetic bundle in a scratch directory and checks every format (layout, bundle tree, desktop entry, icons, GTK3 dependency, checksums, install/upgrade/uninstall). No root, no Flutter, no `~/.azurose`. |

Environment overrides, shared through `lib.sh`:

```bash
SKIP_BUILD=1 packaging/linux/package-all.sh          # reuse the current bundle
BUNDLE_DIR=/path/to/bundle packaging/linux/package-deb.sh
DIST_DIR=/tmp/azurose-dist packaging/linux/package-all.sh
FLUTTER=/path/to/flutter packaging/linux/package-all.sh
```

Release titles stay `Azurose X.Y.Z`; never append `(Linux)` or `(Linux x64)` to a release name.

## Icons

Installed icons live in `packaging/linux/icons/hicolor/` and are committed. After changing
`hicolor/scalable/apps/azurose.svg`, regenerate the PNGs:

```bash
cd packaging/linux/icons
for n in 16 22 24 32 48 64 128 256 512; do
  rsvg-convert -w $n -h $n hicolor/scalable/apps/azurose.svg -o hicolor/${n}x${n}/apps/azurose.png
done
rsvg-convert -w 128 -h 128 azurose-bare.svg -o tray-pixmap.png
```
