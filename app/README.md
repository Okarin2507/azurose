# Azurose (Flutter app)

The Flutter app (Linux, Android and iOS runners): the composition root (`lib/app/`), the bridge
wrappers (`lib/core/bridge/`) and the feature slices (`lib/features/`). Generated frb bindings
live in `lib/src/rust/` and are never edited by hand.

- Build and run: [`../docs/DEVELOPMENT.md`](../docs/DEVELOPMENT.md) ("Flutter app").
- iOS sideloading, free-Apple-ID limits and the device checklist: [`../docs/IOS_SIDELOAD.md`](../docs/IOS_SIDELOAD.md).
- Layout, import rules and Riverpod style: [`../docs/FLUTTER_MIGRATION_PLAN.md`](../docs/FLUTTER_MIGRATION_PLAN.md) §3.8.
- UI rules and screen specs: [`../docs/UX_SPEC.md`](../docs/UX_SPEC.md) and plan §3.6.
- The native build hook: [`rust_builder/README.md`](rust_builder/README.md).
