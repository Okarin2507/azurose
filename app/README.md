# Azurose (Flutter app)

The Flutter application (Linux, Windows, Android, and iOS runners): the composition root (`lib/app/`), the
typed bridge boundary (`lib/core/bridge/{api,models,frb}/`), projection state (`lib/core/state/`),
unified action catalogue (`lib/core/actions/`), and vertical feature slices (`lib/features/`).
Generated `flutter_rust_bridge` bindings live in `lib/src/rust/` and are never edited by hand.

- Build and run: [`../docs/DEVELOPMENT.md`](../docs/DEVELOPMENT.md)
- Windows testing checklist: [`../docs/WINDOWS_TEST_CHECKLIST.md`](../docs/WINDOWS_TEST_CHECKLIST.md)
- iOS sideloading and device checklist: [`../docs/IOS_SIDELOAD.md`](../docs/IOS_SIDELOAD.md)
- Layout, import, UI, and performance rules: [`../Guideline.md`](../Guideline.md)
- Native build hook: [`rust_builder/README.md`](rust_builder/README.md)
