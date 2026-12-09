; Inno Setup script for the Windows installer, built by .github/workflows/release.yml:
;   iscc /DAppVersion=1.0.0 /DSourceExe=target\release\dotnote.exe packaging\windows\dotnote.iss
;
; Installs per user (no admin) into %LOCALAPPDATA%\Programs\Dotnote, so the
; in-app updater can replace Dotnote.exe there without asking for admin rights.

#ifndef AppVersion
  #error Pass /DAppVersion=x.y.z
#endif
#ifndef SourceExe
  #define SourceExe "..\..\target\release\dotnote.exe"
#endif

[Setup]
; Never change AppId: Windows uses it to find an existing install to upgrade.
AppId={{81B9876A-6CBF-4A1D-89FE-AD0DCF679931}
AppName=Dotnote
AppVersion={#AppVersion}
AppPublisher=Sofyan
AppPublisherURL=https://github.com/sofyan-rs/dotnote-gpui
AppSupportURL=https://github.com/sofyan-rs/dotnote-gpui/issues
AppUpdatesURL=https://github.com/sofyan-rs/dotnote-gpui/releases
DefaultDirName={autopf}\Dotnote
DefaultGroupName=Dotnote
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=dotnote.ico
UninstallDisplayIcon={app}\Dotnote.exe
UninstallDisplayName=Dotnote
OutputDir=..\..
OutputBaseFilename=Dotnote-{#AppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
; Tell Explorer the .md association below changed, so "Open with" lists Dotnote at once.
ChangesAssociations=yes

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "Dotnote.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Dotnote"; Filename: "{app}\Dotnote.exe"
Name: "{autodesktop}\Dotnote"; Filename: "{app}\Dotnote.exe"; Tasks: desktopicon

[Registry]
; Offer Dotnote in Explorer's "Open with" for markdown notes, without taking
; over the user's default app for .md (they can pick Dotnote as the default).
; Per user (HKA = HKCU with PrivilegesRequired=lowest). Removed on uninstall.
; A double-clicked note runs `Dotnote.exe "path"`; a running Dotnote gets it
; (single_instance.rs) instead of a second window opening.
Root: HKA; Subkey: "Software\Classes\Dotnote.Markdown"; ValueType: string; ValueName: ""; ValueData: "Markdown Note"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Dotnote.Markdown\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\Dotnote.exe,0"
Root: HKA; Subkey: "Software\Classes\Dotnote.Markdown\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\Dotnote.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\.md\OpenWithProgids"; ValueType: string; ValueName: "Dotnote.Markdown"; ValueData: ""; Flags: uninsdeletevalue
; How Explorer names and lists the app itself in "Open with".
Root: HKA; Subkey: "Software\Classes\Applications\Dotnote.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Dotnote"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\Dotnote.exe\SupportedTypes"; ValueType: string; ValueName: ".md"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\Dotnote.exe\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\Dotnote.exe"" ""%1"""

[Run]
Filename: "{app}\Dotnote.exe"; Description: "{cm:LaunchProgram,Dotnote}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Left behind by the in-app updater until the next launch.
Type: files; Name: "{app}\Dotnote.exe.old"
