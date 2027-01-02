# Windows packaging (Flutter + Inno Setup)

Azurose for Windows (`x64`) ships in two formats on GitHub Releases:

1. **Installer:** `azurose-<version>-windows-x64-setup.exe` (unsigned Inno Setup 6 installer, per-user by default with optional system-wide install).
2. **Portable archive:** `azurose-<version>-windows-x64.zip` (extract anywhere and run `azurose.exe`).

Both packages include the complete Flutter release bundle, `azurose_bridge.dll`, a SHA-256-verified GPL-3.0 `libmpv-2.dll`, app-local Visual C++ Runtime DLLs (`vcruntime140.dll`, `vcruntime140_1.dll`, `msvcp140.dll`, …), and the license notices (`LICENSES.txt`, `LICENSE-GPL-3.0.txt`, `LICENSE-EUPL-1.2.txt`).

## Windows SmartScreen note (unsigned release)

Azurose is distributed as a free open-source release without a paid Authenticode code-signing certificate. On the first launch of `azurose-<version>-windows-x64-setup.exe` (or `azurose.exe` from the portable ZIP), Windows Defender SmartScreen may display **"Windows protected your PC"**:

1. Verify the file's SHA-256 checksum against `SHA256SUMS.txt` from the GitHub Release:
   ```powershell
   Get-FileHash .\azurose-<version>-windows-x64-setup.exe -Algorithm SHA256
   ```
2. Click **More info** in the SmartScreen dialog.
3. Click **Run anyway**.

## User data & upgrades

- User data (library, playlists, listening history, settings, cover cache) is stored in `%APPDATA%\Azurose` (or `AZUROSE_APPDIR` when set).
- Upgrading with a newer `azurose-<version>-windows-x64-setup.exe` replaces the previous installation in place (fixed Inno Setup `AppId`) and keeps all user data intact.
- Uninstalling Azurose removes only the application files; `%APPDATA%\Azurose` is never deleted.

## Building packages locally (Windows x64)

Prerequisites: Flutter SDK, Rust MSVC toolchain (`rust-toolchain.toml`), Visual Studio Build Tools (C++ workload with VC++ Redistributable CRT), and Inno Setup 6.3+ (`ISCC.exe`).

```powershell
# 1. Build the Flutter Windows release bundle (compiles azurose_bridge.dll via Cargokit)
cd app
flutter build windows --release
cd ..

# 2. Place libmpv-2.dll next to azurose.exe (see .github/workflows/windows.yml for the pinned SHA-256)

# 3. Package portable ZIP + Inno Setup installer + SHA256SUMS.txt into dist\windows\
pwsh -File packaging\windows\package.ps1
```

Options:
- `-BundleDir <path>`: custom release directory (defaults to `app\build\windows\x64\runner\Release`).
- `-DistDir <path>`: output directory (defaults to `dist\windows`).
- `-Version <x.y.z>`: override version (defaults to `[workspace.package] version` in `Cargo.toml`).
- `-SkipInstaller`: build only the portable ZIP and `SHA256SUMS.txt`.

## Manual verification & performance checks

See [`docs/WINDOWS_TEST_CHECKLIST.md`](../../docs/WINDOWS_TEST_CHECKLIST.md) for the WinBoat / native Windows & USB DAC test runbook and `tools/perf/windows-measure.ps1` baseline commands.
