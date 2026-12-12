# Linux packaging

These scripts package the **iced** app (`cargo build -p azurose-app`), which moved to `legacy/desktop-iced/` at gate
G1 and is no longer in the workspace. Run them from a checkout of the tag `legacy-desktop-1.0.0`. CI no longer runs
them. The Flutter app gets its packaging at the cutover (P7, `docs/FLUTTER_MIGRATION_PLAN.md`); the desktop file,
icons and spec here are the starting point.
