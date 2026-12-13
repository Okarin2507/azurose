# Structure checks (WP4.10)

CI enforcement of the code-organization rules in
[`docs/FLUTTER_MIGRATION_PLAN.md`](../../docs/FLUTTER_MIGRATION_PLAN.md) §3.8, plus the Rust
dependency graph of §3.4. They need no extra packages: Dart comes with Flutter, the crate check
uses `cargo metadata` and `jq`, and the README check is bash.

The `structure` job in [`.github/workflows/flutter.yml`](../../.github/workflows/flutter.yml) runs
every check's fixture self-test first, then the checks against the real tree. Run the same
commands locally before pushing:

```bash
export PATH="$HOME/develop/flutter/bin:$PATH"   # Dart; see docs/DEVELOPMENT.md §1
dart tools/lint/check_dart_imports.dart
tools/lint/check_crate_deps.sh
tools/lint/check_feature_readmes.sh
```

Every finding is printed as `path:line: rule: message` and makes the command exit 1. Bad usage
exits 2. The self-tests do not touch the real tree:

```bash
dart tools/lint/check_dart_imports.dart --self-test
tools/lint/check_crate_deps.sh --self-test
tools/lint/check_feature_readmes.sh --self-test
```

## `check_dart_imports.dart`

Checks, over `app/lib/` and `packages/azurose_ui/lib/` (generated code exempt):

| Rule | What fails |
|---|---|
| §3.8 Dart rule 1 | `core` imports `features` or `app`; a feature imports another feature other than through `<feature>.dart`; anything outside `core/bridge` imports `app/lib/src/rust/`; `azurose_ui` imports the app |
| §3.8 Dart rule 3 | a file over 500 lines. Over 300 is a warning, never a failure |
| §3.8 Dart rule 4 | a file name that is not `snake_case.dart`; a `presentation/pages/` file not ending in `_page.dart`; a `presentation/sections/` file not ending in `_section.dart`; an `application/` file not ending in `_controller.dart` or `_notifier.dart` |
| §3.8 Dart app layout | a Dart file directly in `app/lib/` other than `main.dart`; a file directly in `core/` or `src/`; a file directly in `features/`; a feature-root file other than the `<feature>.dart` barrel; a file directly in `packages/azurose_ui/lib/` other than `azurose_ui.dart` |
| §3.8 Dart rule 6 | a relative `import` instead of a `package:` one |

Generated code is `app/lib/src/rust/**`, `app/lib/core/l10n/gen/**`, `*.g.dart` and
`*.freezed.dart`. Feature barrels (`features/<f>/<f>.dart`) are the only cross-feature import.

## `check_crate_deps.sh`

Uses `cargo metadata --format-version 1 --locked --no-deps` and the rule program in the script:

| Rule | What fails |
|---|---|
| §3.8 Rust rule 1 | `azurose-core` depends on any workspace crate; `azurose-engine` depends on anything except `azurose-core` and `azurose-online`; an `audio-*`, `platform-*` or `online` crate depends on anything except `azurose-core` (the one documented edge is `azurose-audio-mpv → azurose-audio-linux` on Linux); anything other than the hosts `azurose-bridge` / `azurose-cli` depends on an audio/platform crate; anything depends on a host; any crate depends on `iced`; only `azurose-bridge` uses `flutter_rust_bridge` / `uniffi` |
| §3.8 Rust rule 4 | a **new** `.rs` file over 600 lines (`frb_generated.rs` exempt) |

Files already over 600 lines are recorded in
[`rust_size_allowlist.txt`](rust_size_allowlist.txt) with a comment: they pass, and a WP that
touches one should split it and remove the line. `--strict` ignores the allowlist. `--deps-only`
skips the size scan. `jq` is required (ubuntu-latest has it; Arch: `pacman -S jq`).

## `check_feature_readmes.sh`

Every `app/lib/features/<feature>/` needs `README.md` of at most 30 lines, with a level-1 title
and the headings **Purpose**, **Routes**, **Commands sent**, **Events read** and **Selectors**
(`**Purpose.**` and `## Purpose` both work). Copy
[`feature_readme_template.md`](feature_readme_template.md) when you add a feature; the existing
feature READMEs are the reference.

## Allowlists

[`dart_allowlist.txt`](dart_allowlist.txt) records the P4 findings that predate the check. Each
line is:

```
<path> | <rule> | <detail> | <why it is allowed>
```

Allowed findings are printed on every run but do not fail CI; **new** findings do. Remove an
entry when you fix it, and run with `--strict` to see the remaining ones as failures. The detail
is the exact string after `rule:` in the printed finding (or after `allowlisted:`).

Do not add an allowlist entry for new code. The only reason for one is a pre-existing finding
owned by another work package; note that WP in the reason.
