; Azurose for Windows — Inno Setup Installer Script (WP8.5)
;
; Builds an unsigned x64 installer (`azurose-<version>-windows-x64-setup.exe`) from a staged
; Flutter + Rust + libmpv + app-local VC++ runtime directory.
;
; Required preprocessor defines (passed by packaging\windows\package.ps1):
;   /DMyAppVersion=1.0.0
;   /DMySourceDir=C:\path\to\staged\bundle
;   /DMyOutputDir=C:\path\to\dist

#ifndef MyAppVersion
  #define MyAppVersion "1.0.0"
#endif

#ifndef MySourceDir
  #define MySourceDir "..\..\app\build\windows\x64\runner\Release"
#endif

#ifndef MyOutputDir
  #define MyOutputDir "..\..\dist\windows"
#endif

#define MyAppName "Azurose"
#define MyAppPublisher "Okarin2507"
#define MyAppURL "https://github.com/Okarin2507/azurose"
#define MyAppExeName "azurose.exe"

[Setup]
; Fixed GUID so upgrades always replace the previous install in place.
AppId={{7B6F5C4A-8E12-4A9D-B73E-1C4A92E84D10}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
; Per-user install by default (no UAC required); admin can optionally install for all users.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Show combined EUPL-1.2 + GPL-3.0 (libmpv-2.dll) + third-party notice.
LicenseFile=LICENSES.txt
OutputDir={#MyOutputDir}
OutputBaseFilename=azurose-{#MyAppVersion}-windows-x64-setup
SetupIconFile=..\..\app\windows\runner\resources\app_icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
; Never wipe %APPDATA%\Azurose user data on uninstall.
UninstallFilesDir={app}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
; Prune stale or renamed Flutter assets on in-place upgrades (never touches %APPDATA%\Azurose).
Type: filesandordirs; Name: "{app}\data\flutter_assets"

[Files]
Source: "{#MySourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
; Register `azurose.exe` in Windows App Paths so `azurose` launches cleanly from Run / ShellExecute.
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#MyAppExeName}"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#MyAppExeName}"; ValueType: string; ValueName: "Path"; ValueData: "{app}"; Flags: uninsdeletekey

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
