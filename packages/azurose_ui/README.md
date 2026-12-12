# azurose_ui

Azurose's Material 3 Expressive theme layer (`docs/FLUTTER_MIGRATION_PLAN.md` §3.6): the app theme, the
adaptive navigation scaffold and the icon set. Every Material widget comes from the official
[`material_ui`](https://pub.dev/packages/material_ui) package; this package never builds a Material component.

- **Pinned `material_ui`:** `1.13.0` exactly (no caret). It is also the newest version on pub.dev as of
  2026-12-13, and needs Flutter 3.47 / Dart 3.13 or newer. The package does not commit `pubspec.lock`
  (Dart convention for packages).
- **Licence:** the package code is EUPL-1.2 like the repository (see [`../../LICENSE`](../../LICENSE)); the
  bundled fonts are Apache-2.0 (see [Fonts](#fonts) and [`../../NOTICE.md`](../../NOTICE.md)).
- **No component kit.** If an Expressive component has not shipped, the app uses the baseline M3 counterpart from
  the §3.6 mapping table and the gap is logged in [`EXPRESSIVE_ADOPTION.md`](EXPRESSIVE_ADOPTION.md).
- **No custom styling.** Colours, shapes, motion and state layers come from official tokens
  (§3.6 rule 4); hardcoded colours, font sizes and radii are not allowed.

## Public API

Import `package:azurose_ui/azurose_ui.dart`; `material_ui` is imported separately by the app.

### Theme

| API | Purpose |
|---|---|
| `buildTheme(seed: Color, brightness: Brightness)` | The `ThemeData` the app runs with. |
| `buildColorScheme(seed: Color, brightness: Brightness)` | `ColorScheme.fromSeed` with `DynamicSchemeVariant.tonalSpot`, the variant Azurose 1.0 uses. |
| `AzuroseMotion` (`AzuroseMotionScheme`) | The official `Springs` tokens as a `ThemeExtension`; `AzuroseMotion.of(context)`, sets `standard` / `expressive`. |
| `AzuroseShapes` | The Material 3 shape-scale corner radii, for custom widgets only. |
| `AzuroseStateLayers` | The Material 3 state-layer opacities, for custom widgets only. |
| `AzuroseTypography` | The bundled Roboto family name, package and weights. |

`buildTheme` sets:

- the Expressive `StyleVariant` on every component that has one in 1.13.0: `iconButtonTheme`,
  `filledButtonTheme`, `elevatedButtonTheme`, `outlinedButtonTheme`;
- the Tonal Spot scheme from the seed (Rust `scheme_seed()`);
- the Material 3 type scale with the bundled Roboto;
- `AzuroseMotion.expressive` in `extensions`.

It leaves component shapes, motion and state layers on the library defaults, so they follow the official tokens.

### Adaptive navigation

| API | Purpose |
|---|---|
| `AdaptiveScaffold` | Navigation plus body; switches component with the window size class. |
| `AdaptiveDestination` | One destination: `icon`, `selectedIcon`, `label`. |
| `WindowSizeClass` | `compact`, `medium`, `expanded`, `large`, `extraLarge`, from window width. |
| `AdaptiveNavigation` | `bar`, `rail`, `railWithLabels`, `drawer`. |

| Window width | Navigation | §3.6 class |
|---|---|---|
| < 600 dp | `NavigationBar` at the bottom | compact |
| 600–839 dp | `NavigationRail`, icons only | medium |
| 840–1199 dp | `NavigationRail`, icons and labels | expanded |
| ≥ 1200 dp | standard, always visible `NavigationDrawer` | large / extra-large |

The widget is dumb: destinations, selected index, callback and body in; no state, no bridge, no logic. Player
bars, supporting panes and app bars belong to the app shell (`app/lib/app/shell/`, WP4.2 and P5).

### Icons

`AzuroseIcons` holds the bundled Material Symbols Rounded glyphs; use these instead of `Icons.*`. The subset is
the glyph list in [`tool/symbols.txt`](tool/symbols.txt), and `AzuroseIcons.all` exposes it by Material Symbols
name.

## Fonts

All fonts are Apache-2.0; the licence files sit next to them.

| File | Source | Bytes |
|---|---|---|
| `fonts/roboto/Roboto-Regular.ttf` | [google/roboto](https://github.com/google/roboto) `src/hinted/` | 515,100 |
| `fonts/roboto/Roboto-Medium.ttf` | [google/roboto](https://github.com/google/roboto) `src/hinted/` | 511,592 |
| `fonts/material_symbols/MaterialSymbolsRounded.ttf` | subset of [google/material-design-icons](https://github.com/google/material-design-icons) `variablefont/` | 8,172 |

Total 1,034,864 bytes (~1.03 MB). Only the two Roboto weights the M3 type scale uses (400, 500) are bundled
(§7.3 rule 7); the Material Symbols Rounded file is a subset with only the glyphs in `tool/symbols.txt`.

### Regenerate the icon subset

`tool/subset_symbols.sh` needs `fonttools` (`pip install --user fonttools`) and, unless
`AZUROSE_SYMBOLS_SRC` points at a local copy of the upstream variable font, `curl`:

```sh
cd packages/azurose_ui
tool/subset_symbols.sh
# or: AZUROSE_SYMBOLS_SRC='/path/MaterialSymbolsRounded[FILL,GRAD,opsz,wght].ttf' tool/subset_symbols.sh
```

To add a glyph: add `<material symbols name> <codepoint>` to `tool/symbols.txt`, add the matching
`AzuroseIcons` constant, then run the script. The script checks that every listed codepoint is in the output;
`test/icons/azurose_icons_test.dart` fails if the list, the constants and the file drift apart. Output is
byte-reproducible: the script pins `SOURCE_DATE_EPOCH`, because fontTools otherwise stamps the current time
into the font header.

## Verification

```sh
cd packages/azurose_ui
flutter analyze          # zero warnings (§3.8)
flutter test
```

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
