; Inno Setup script for OpenShellMenu
; Builds a self-contained Windows x64 Setup.exe for the native Windows 11 context-menu manager.
; Defaults to Simplified Chinese wizard UI with desktop shortcut enabled by default.

#define MyAppName "OpenShellMenu"
#ifndef MyAppVersion
#define MyAppVersion "0.1.5"
#endif
#define MyAppPublisher "pandaJS404"
#define MyAppURL "https://github.com/pandaJS404/OpenShellMenu"
#define MyAppExeName "OpenShellMenu.exe"
#ifndef ChineseIsl
#define ChineseIsl "languages\ChineseSimplified.isl"
#endif

[Setup]
AppId={{8F3B4D1E-2C7A-4F62-9D15-7A6E3C2B9011}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} v{#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\target\installer
OutputBaseFilename=OpenShellMenu-v{#MyAppVersion}-Setup-x64
SetupIconFile=..\assets\icon.ico
LicenseFile=..\LICENSE
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ShowLanguageDialog=no
LanguageDetectionMethod=none
CloseApplications=yes
RestartApplications=yes
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
VersionInfoVersion={#MyAppVersion}
VersionInfoProductName={#MyAppName}
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription=OpenShellMenu - Native Windows 11 Context-Menu Manager

[Languages]
Name: "chinesesimplified"; MessagesFile: "{#ChineseIsl}"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
chinesesimplified.DesktopIconTask=创建桌面快捷方式(&D)
english.DesktopIconTask=Create a &desktop shortcut
chinesesimplified.LaunchAppTask=立即启动 {#MyAppName}
english.LaunchAppTask=Launch {#MyAppName}

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopIconTask}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\osm-probe.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\TESTING.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Comment: "OpenShellMenu - Windows 11 Context-Menu Manager"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon; Comment: "OpenShellMenu - Windows 11 Context-Menu Manager"

[Run]
Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Description: "{cm:LaunchAppTask}"; Flags: nowait postinstall skipifsilent runasoriginaluser
