# Onboarding

**Purpose.** First-run screen (UX_SPEC §4.10 S16): while no library source exists and the library is empty, the user picks music folders (desktop portal picker, Android media access, iOS document picker/Files app), or single files on iOS, or skips; picking sends the scan and lands in Library behind the scan banner.

**Routes.** `/welcome` (top-level, outside the shell; the router gates every location here while first run is required, and back to Library once it ends).

**Commands sent.** `pickMusicFolders` (desktop bridge picker read), `IosPlatform.pickIosMusicFolders` and `IosPlatform.pickIosMusicFiles` on iOS (WP9.7), `scanFolders` (`Library::ScanFolders` with persisting folder settings in the engine), plus the `ui.onboarding_skipped` flag through `uiState`/`setUiState` (GAP-U1, no new file).

**Events read.** None directly; the gate derives from the projection: `LibraryMeta.folderCount == 0 && trackCount == 0`, no scan running, not skipped, no folders chosen this session.

**Selectors.** `onboardingControllerProvider`, `onboardingRequiredProvider` (read by the router), `projectionProvider`.

**Structure.** `application/` holds first-run detection (projection-only, no marker file, so upgrades with folders never show it) and the pick/skip flow; `presentation/pages` the welcome screen, built from the shared state parts (§8).
