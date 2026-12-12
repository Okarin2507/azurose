# Expressive adoption table: `material_ui` 1.13.0

The living list from `docs/FLUTTER_MIGRATION_PLAN.md` §3.6, filled in for the pinned version.
WP4.4 (2026-12-13). Re-check on every Flutter or `material_ui` upgrade (V-15):

1. read the `material_ui` changelog,
2. swap any component that has now shipped,
3. update its goldens,
4. update this file and the `AdaptiveScaffold` mapping if navigation changed.

**Version check (2026-12-13).** pub.dev reports 1.13.0 as the newest `material_ui`, published 2026-12-07, so the
pin in `pubspec.yaml` is current. It requires Flutter 3.47 / Dart 3.13; the repo toolchain is Flutter 3.50.3 /
Dart 3.14.3. The 1.12.0 changelog has no new Expressive pieces (semantics, tooltip and table fixes only).

## 1. Expressive components not shipped yet

Every row is a baseline M3 placeholder today. The placeholder column names where it is used.

| Expressive component | Placeholder in use | Shipped in `material_ui` | Swapped in WP / date |
|---|---|---|---|
| Navigation rail / bar (Expressive) | `NavigationRail` / `NavigationBar` (via `AdaptiveScaffold`; extended rail from 1200 dp, UX-D2) | not yet | |
| Connected button group | `IconButton`s, `SegmentedButton` | not yet | |
| Split button | `FilledButton` + `MenuAnchor` | not yet | |
| Docked / floating toolbar | surface container + `IconButton`s | not yet | |
| FAB menu | `FloatingActionButton` | not yet | |
| Expressive slider | `Slider` | not yet | |
| Wavy progress / loading indicator | `LinearProgressIndicator` / `CircularProgressIndicator` | not yet | |

## 2. Shipped Expressive pieces and how this package uses them

| Expressive piece | Since | Used here |
|---|---|---|
| `StyleVariant` enum (`material3`, `material3Expressive`) | 1.2.0 | `buildTheme` sets `material3Expressive` on the four button themes below. 1.13.0 has no single app-wide `ThemeData` field, so "app-wide" means every component theme that exposes a variant. |
| Expressive `IconButton` (shape, size and width variants, selectable state) | 1.5.0 | `iconButtonTheme` opts in. Screens use `isSelected` for toggles and `ButtonStyle.sizeVariant` / `iconButtonWidth` / `shape` variants for the large, filled play button (§3.6 mapping). |
| `MaterialShapes`, `RoundedPolygon`, `CornerRounding`, `MaterialShapeBorder` | 1.8.0 | Available; `theme/shapes.dart` re-exports the `MaterialShapes` catalogue. Nothing is shaped yet: which shape a cover uses is a UX-spec decision (G2), and the theme must not invent one. The package keeps no radii or state-layer table of its own. |
| `Springs` (standard and expressive spring tokens) | 1.11.0 | `AzuroseMotion` `ThemeExtension` exposes all twelve tokens; `buildTheme` installs the expressive set. |
| Expressive `ElevatedButton` with selectable states | 1.11.0 | `elevatedButtonTheme` opts in; `isSelected` makes it a toggle. |
| Expressive `FilledButton` and `FilledButton.tonal` with selectable states | 1.13.0 | `filledButtonTheme` opts in; `isSelected` makes it a toggle. |
| Expressive `OutlinedButton` with selectable states | 1.13.0 | `outlinedButtonTheme` opts in; `isSelected` makes it a toggle. |

Selectable state is a button parameter (`isSelected`), not a theme setting, so the app opts in per button where
§3.6 asks for a toggle (play/pause, shuffle, repeat, like) rather than everywhere.

## 3. Mapped components with no Expressive variant in 1.13.0

These stay on baseline M3 with no adoption row, because the plan's mapping table already picks them as the
permanent choice, not as an Expressive placeholder:

- `TextButton` (secondary actions) — `TextButtonThemeData` has no `variant` in 1.13.0, while the other four
  button themes do.
- `SegmentedButton` — no Expressive variant; its Expressive replacement is the connected button group (row 1).
- Dialogs, sheets, menus, tooltips, chips, dropdowns, search, list tiles, tabs, scrollbars, snackbars, `Slider`
  and the progress indicators: unchanged in 1.13.0, baseline M3.

## 4. Where the Expressive API lives in 1.13.0 (for reviewers)

- `StyleVariant`: `lib/src/theme_data.dart`.
- `variantOf(context)` resolvers: `icon_button_theme.dart`, `filled_button_theme.dart`,
  `elevated_button_theme.dart`, `outlined_button_theme.dart`.
- `Springs`: `lib/src/generated/motion_defaults_m3e.g.dart` (part of `motion.dart`).
- `MaterialShapes`: `lib/src/material_shapes.dart`.
- Expressive style selectors beyond the variant: `ButtonStyle.sizeVariant`, `ButtonStyle.iconButtonWidth`,
  `ButtonStyle.shape` (`ButtonSizeVariant`, `IconButtonWidthVariant`).
