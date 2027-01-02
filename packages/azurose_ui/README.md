# azurose_ui

Azurose's Material 3 Expressive theme layer (`Guideline.md` §4): the app theme, the
adaptive navigation scaffold, the shared composite widgets (`CoverImage`, `AlbumCard`, `TrackRow`,
`NowPlayingSurface`, `ActionMenu`, `SkeletonBox`, `StateMessage`), Lenis smooth scrolling, and the
icon set. Every Material widget comes from the official
[`material_ui`](https://pub.dev/packages/material_ui) package; this package never builds a Material component.

- **Pinned `material_ui`:** `1.13.0` exactly (no caret). It is also the newest version on pub.dev as of
  2026-12-13, and needs Flutter 3.47 / Dart 3.13 or newer. The package does not commit `pubspec.lock`
  (Dart convention for packages); the app's `pubspec.lock` (WP4.2) pins the resolved version and its
  transitive `material_color_utilities`, so app builds are reproducible.
- **Licence:** the package code is EUPL-1.2 like the repository (see [`../../LICENSE`](../../LICENSE)); the
  bundled fonts are Apache-2.0 (see [Fonts](#fonts) and [`../../NOTICE.md`](../../NOTICE.md)).
- **No component kit.** If an Expressive component has not shipped, the app uses the baseline M3 counterpart from
  the §3.6 mapping table and the gap is logged in [`EXPRESSIVE_ADOPTION.md`](EXPRESSIVE_ADOPTION.md).
- **Official theme styling only.** Colours, shapes, motion and state layers come from official `ThemeData`
  component themes and `ColorScheme` tokens (§3.6 rule 4, D-32); hardcoded colours and font sizes are not allowed.

## Public API

Import `package:azurose_ui/azurose_ui.dart`; `material_ui` is imported separately by the app.

### Theme

| API | Purpose |
|---|---|
| `buildTheme(seed: Color, brightness: Brightness, {variant})` | The `ThemeData` the app runs with; `variant` defaults to Tonal Spot and exists for the O-14 evidence goldens. |
| `buildColorScheme(seed: Color, brightness: Brightness, {variant})` | `ColorScheme.fromSeed` with `DynamicSchemeVariant.tonalSpot` by default, the variant Azurose 1.0 uses. |
| `AzuroseMotion` (`AzuroseMotionScheme`) | Official `Springs`, easing curves (`emphasizedDecelerate`, `emphasizedAccelerate`, `standardCurve`), and duration tokens (`fastDuration`..`slowDuration`, `resolveDuration`) as a `ThemeExtension`; `AzuroseMotion.of(context)`, sets `standard` / `expressive`. |
| `AzuroseTypography` | The bundled Roboto family name, asset-qualified family, package and weights. |
| `MaterialShapes` (re-exported) | The official shape catalogue, for the custom widgets §3.6 allows. Nothing is shaped yet. |

`buildTheme` sets:

- the Expressive `StyleVariant` on every component that has one in 1.13.0: `iconButtonTheme`,
  `filledButtonTheme`, `elevatedButtonTheme`, `outlinedButtonTheme`;
- the Tonal Spot scheme from the seed (Rust `scheme_seed()`);
- the Material 3 type scale with the bundled Roboto; non-Latin scripts reach the system fonts
  through fontconfig, with the app's bundle rejecting bitmap fonts (see [Fonts](#fonts));
- `AzuroseMotion.expressive` in `extensions`;
- tonal component themes built purely from the scheme roles: borderless pill `SearchBar`,
  clean `Slider` thumb without the dark shadow, filled rounded `InputDecoration`, unified
  `MenuTheme`/`MenuButtonTheme`/`DropdownMenuTheme`/`PopupMenuTheme`, `BottomSheetTheme`,
  `DialogTheme`, `Card`, `Chip`, `NavigationRail`/`NavigationBar`, `TabBar` and pill `Scrollbar` themes.

Custom widgets use `MaterialShapes` and the scheme roles directly; standard Material components follow the
official component themes configured in `buildTheme`.

### Adaptive navigation

| API | Purpose |
|---|---|
| `AdaptiveScaffold` | Navigation, body and an optional full-width `bottomBar`; switches component with the window size class. |
| `AdaptiveDestination` | One destination: `icon`, `selectedIcon`, `label`. |
| `WindowSizeClass` | `compact`, `medium`, `expanded`, `large`, `extraLarge`, from window width. |
| `AdaptiveNavigation` | `bar`, `rail`, `railWithLabels`, `extendedRail`. |

| Window width | Navigation | UX-D2 class |
|---|---|---|
| < 600 dp | `NavigationBar` at the bottom | compact |
| 600–839 dp | `NavigationRail`, selected label only | medium |
| 840–1199 dp | `NavigationRail`, all labels | expanded |
| ≥ 1200 dp | extended `NavigationRail` (`extended: true`) | large / extra-large |

The size classes use exclusive upper bounds (600, 840, 1200, 1600 dp), so fractional widths such as
599.5 dp are compact. Large and extra-large use the extended rail rather than the drawer §3.6 sketched
(UX decision UX-D2): one navigation component across every desktop width.

The widget is dumb: destinations, selected index, callback, body and an optional `bottomBar` in; no state, no
bridge, no logic. Optional `railDestinations`, `railSelectedIndex` (nullable for off-rail routes such as desktop
`/search`), `onRailDestinationSelected`, and `showRailToggle` let desktop shells keep a fixed compact rail without
duplicating title-bar destinations while mobile retains the full bottom bar. Its one piece of state is the body's
`GlobalKey`, so a stateful screen survives a resize that swaps the navigation component.

`bottomBar` is a full-width slot below the body **and** the rail, and above the compact `NavigationBar`; the app
shell puts its player bar there so it spans the whole window (UX_SPEC §2.4). Supporting panes and app bars still
belong to the app shell (`app/lib/app/shell/`, WP4.2 and P5).

### Shared composite widgets (WP5.0)

These are the only custom widgets §3.6 allows, because Material has no component for them. They are
app-agnostic: plain data, labels and callbacks in; no bridge model, no localisation, no business
logic. They compose official components and scheme roles only.

| Widget | Purpose |
|---|---|
| `CoverImage` | A cover from a Rust cover-cache path, decoded at `cacheWidth`/`cacheHeight` = laid-out size × DPR (or an optional known `decodeExtent` without a `LayoutBuilder`), with `gaplessPlayback`, a letter-tile placeholder and an error fallback. |
| `AlbumCard` | A filled `Card` on `surfaceContainerLow`: square cover, bold title, muted subtitle/quality data label, official selection checkbox, hover/focus play button mounted only while actions show, and the menu; `Enter` plays, `Alt+Enter` opens, `Space` selects. Hover is suppressed while an ancestor is scrolling. |
| `TrackRow` | A `ListTile` row: number or 40 dp cover, title, muted subtitle/duration, equalizer for the playing row, `ListTile.selected`, hover-suppressed action slots and the catalogue's menu; Enter / Ctrl+Enter / Shift+Enter / Space. |
| `NowPlayingSurface` | The cover + title/artist block for the bar, mini player and full player; a position tick rebuilds only its `LinearProgressIndicator`. |
| `ActionMenuButton` | The one lazy action-menu presenter: a light trigger `IconButton` (or custom `triggerBuilder`) until opened, then `MenuAnchor` on wide windows or `showAzuroseBottomSheet` on compact, from `UiMenuSection`/`UiMenuAction` (with optional `selected` checkmark and `danger` styling) or a deferred `sectionsBuilder`. |
| `AzuroseAnimatedPresence` | Spring-driven 0..1 presence transition on `AzuroseMotion` (`spatialDefault` / `spatialFast`) that unmounts hidden children and snaps when `MediaQuery.disableAnimations` is active. |
| `PaneSwitcher` | Non-overlapping M3 Expressive fade-through / shared-axis transition for tab, pane, search, and recap swaps (`AzuroseMotion.mediumDuration`, instant snap when reduced motion is active). |
| `StatusBannerCard` | Spring-animated floating status card with smooth height resizing (`AnimatedSize`) for bottom-right background progress and notices. |
| `showAzuroseAdaptiveDialog` / `showAzuroseBottomSheet` | Responsive dialog and modal bottom-sheet helpers with unified M3 styling and `azuroseDialogAnimationStyle` reduced-motion snapping. |
| `SlidingPillBar` | A horizontal pill navigation bar with an expressive `SpringSimulation` sliding indicator (`AzuroseMotion.spatialDefault`), scale/fade-out on null active index, and zero-ticker snap when animations are disabled. |

### Smooth scrolling

| API | Purpose |
|---|---|
| `AzuroseScrollBehavior` | `MaterialScrollBehavior` wired into the app: Lenis wheel glides and `LenisDesktopScrollPhysics` (`PointerPanZoom` touchpad exponential coast) on desktop vertical scrollables, plus `ScrollGlideScope` tracking everywhere. |
| `LenisSmoothScroll` | One scrollable's VSync-damped wheel glide and 1:1 trackpad movement, resolved from its own `ScrollableState` (works without a controller or with a shared primary controller). No idle ticker; modified wheels, reduced motion, pointer-down, inertia-cancel and pan/zoom cancel or stay native. |
| `LenisScrollActivity` / `LenisTrackpadActivity` | Continuous `ScrollActivity` drivers: one `ScrollStart`/`ScrollEnd` pair per glide via `setPixels`, retarget in place, and trackpad kinetic coast (`FLING_LAMBDA=3.2`). |
| `LenisDesktopScrollPhysics` / `LenisBallisticSimulation` | Desktop `ScrollPhysics` matching iced's exponential touchpad coast (`FLING_LAMBDA=3.2`, min 120, max 6000, stop 24 px/s) for Linux Wayland `PointerPanZoom` swipes, honoring `disableAnimations`. |
| `lenisStep` / `lenisWheelDelta` / `lenisReleaseVelocity` | Pure math matching legacy iced `STEP=100`, `LAMBDA=8.5`, `SETTLE_PX=0.5`, fling constants and 100 ms touchpad velocity window. |
| `ScrollGlideScope` | Inherited `ValueListenable<bool>` of active scrolling/gliding; `isScrollingOf(context)` reads without registering a rebuild. |

### Icons

`AzuroseIcons` holds the bundled Material Symbols Rounded glyphs; use these instead of `Icons.*`. The subset is
the glyph list in [`tool/symbols.txt`](tool/symbols.txt), and `AzuroseIcons.all` exposes it by Material Symbols
name.

## Fonts

All fonts are Apache-2.0; the licence files sit next to them.

| File | Source | Bytes |
|---|---|---|
| `fonts/roboto/Roboto-Regular.ttf` | [google/roboto](https://github.com/google/roboto) `src/hinted/`, subset | 81,912 |
| `fonts/roboto/Roboto-Medium.ttf` | [google/roboto](https://github.com/google/roboto) `src/hinted/`, subset | 81,508 |
| `fonts/material_symbols/MaterialSymbolsRounded.ttf` | subset of [google/material-design-icons](https://github.com/google/material-design-icons) `variablefont/` | 8,172 |

Total 171,592 bytes (~168 KiB). Only the two Roboto weights the M3 type scale uses (400, 500) are bundled
(§7.3 rule 7). Each file is a subset:

- **Roboto:** Basic Latin, Latin-1 Supplement, Latin Extended-A/B, Latin Extended Additional (Vietnamese),
  combining diacritics U+0300–U+036F, General Punctuation and Currency Symbols, with hinting and the
  `hdmx`/`LTSH` device-metric tables dropped. The full fonts were 515,100 and 511,592 bytes; the subsets save
  863,272 bytes (84 %) because Flutter renders outlines at any DPI and never needs hinting.
- **Material Symbols Rounded:** only the glyphs in [`tool/symbols.txt`](tool/symbols.txt).

The bundled Roboto is a Latin/Vietnamese subset. Non-Latin scripts use the system fonts
through fontconfig; the theme deliberately does **not** set a family fallback list (every
listed family is mapped into PSS even for a Latin-only library). Fontconfig can rank a bitmap
PCF font first for a script by charset (seen for Thai, Arabic, Devanagari, Ethiopic and
Tibetan on the reference machine), and Skia paints those as blank glyphs: Thai, Devanagari
and Ethiopic rendered blank there, Arabic and Tibetan happened to render.
The app's bundle ships [`app/linux/azurose-fonts.conf`](../../app/linux/azurose-fonts.conf),
installed to `data/fontconfig/azurose-fonts.conf`; `main.cc` points `FONTCONFIG_FILE` at it
(unless the user set one) and it rejects every non-scalable font while including the system
configuration. The theme uses `ThemeData(fontFamily: AzuroseTypography.assetFamily)`.

Both scripts need **fonttools 4.69.1 exactly** (`python3 -c 'import fontTools; print(fontTools.version)'`;
`pip install --user fonttools==4.69.1`) and `curl`. A different fontTools version changes the binary output, so
the scripts fail fast instead of writing a non-reproducible file. Each script also checks the SHA-256 of every
downloaded source font against the pinned upstream file.

### Regenerate the icon subset

```sh
cd packages/azurose_ui
tool/subset_symbols.sh
# or: AZUROSE_SYMBOLS_SRC='/path/MaterialSymbolsRounded[FILL,GRAD,opsz,wght].ttf' tool/subset_symbols.sh
```

To add a glyph: add `<material symbols name> <codepoint>` to `tool/symbols.txt`, add the matching
`AzuroseIcons` constant, then run the script. The script checks that every listed codepoint is in the output;
`test/icons/azurose_icons_test.dart` fails if the list, the constants and the file drift apart.

### Regenerate the Roboto subsets

```sh
cd packages/azurose_ui
tool/subset_roboto.sh
# or: AZUROSE_ROBOTO_SRC='/path/to/roboto/src/hinted' tool/subset_roboto.sh
```

The script downloads `src/hinted/Roboto-Regular.ttf` and `Roboto-Medium.ttf` at the pinned commit, subsets them
to the character set above and drops hinting. A local `AZUROSE_ROBOTO_SRC` directory must contain the same pinned
files; their SHA-256 is checked either way.

Both scripts pin `SOURCE_DATE_EPOCH`, because fontTools otherwise stamps the current time into the font header.
The output is byte-reproducible: running a script twice gives the same SHA-256.

## Verification

```sh
cd packages/azurose_ui
flutter analyze          # zero warnings (§3.8)
flutter test
```

Tests do not depend on the working directory: fixture and tool paths are resolved from the package root
(`test/support/package_root.dart`) instead of `Directory.current`.

The cross-check fixture is generated from `azurose-core` and compared, informatively only, by
`test/crosscheck/scheme_crosscheck_test.dart`:

```sh
cargo run -q -p azurose-core --example scheme_roles_json \
  > packages/azurose_ui/test/crosscheck/fixtures/rust_schemes.json
```

Result with `material_ui` 1.13.0 (Dart `material_color_utilities` 0.13.0 against `material-colors` 0.4): dark
mode matches on all 31 roles; light mode differs only on the four `on_*_container` roles, where the Dart
implementation uses palette tone 30 and the Rust one tone 10. The test reports the differences and passes
either way; it is an information source for P7, not a gate.

## Upgrading `material_ui`

1. Check the newest version on pub.dev and read its `CHANGELOG.md` for new Expressive pieces.
2. Bump the exact pin in `pubspec.yaml`.
3. Fill in [`EXPRESSIVE_ADOPTION.md`](EXPRESSIVE_ADOPTION.md): swap any placeholder whose component has shipped.
4. Run `flutter analyze` and `flutter test`; re-run the cross-check fixture if `material_color_utilities` moved.
