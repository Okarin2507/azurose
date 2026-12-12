# Azurose desktop (iced) — frozen

The iced desktop app (`azurose` binary, crate `azurose-app`) moved here at gate G1 (2026-12-12) of the Flutter
migration (`docs/FLUTTER_MIGRATION_PLAN.md`, §4/P1, D-21). It is **not part of the workspace and is not built**: its
`Cargo.toml` still uses `workspace = true` dependencies, and the shared crates in `crates/` keep changing in P2–P3.

- The buildable source of truth is the tag `legacy-desktop-1.0.0` (release Azurose 1.0.0).
- Data-loss hotfixes branch from that tag (plan §10.4).
- Linux packaging for this app stays in `packaging/linux/`; build from the tag to use it.
- This folder is reference material for the Flutter port and is removed at the cutover (P7).
