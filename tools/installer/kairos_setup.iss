; KAIROS Windows Installer (Inno Setup 6)
; Compiles dist\kairos-<tag>-windows\* into dist\KAIROS-Setup-<tag>.exe

#define MyAppName "KAIROS 3D Arena"
#ifndef MyAppVersion
  #define MyAppVersion "1.0.4"
#endif
#ifndef MyAppTag
  #define MyAppTag "v1.0.4"
#endif
#define MyAppPublisher "Matheus Justino / KAIROS Project"
#define MyAppURL "https://github.com/matheusjustino-08/Kairos"
#define MyAppLauncherExe "kairos-launcher.exe"
#define MyAppEngineExe "kairos-app.exe"

[Setup]
AppId={{8E74F89A-4B6D-4187-A661-991A2B5E42C1}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={autopf}\KAIROS
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
LicenseFile=license_en.txt
OutputDir=..\..\dist
OutputBaseFilename=KAIROS-Setup-{#MyAppTag}
Compression=lzma2/normal
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"; LicenseFile: "license_en.txt"
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"; LicenseFile: "license_pt_BR.txt"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"; LicenseFile: "license_es.txt"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\..\dist\kairos-{#MyAppTag}-windows\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\KAIROS Launcher"; Filename: "{app}\{#MyAppLauncherExe}"
Name: "{group}\KAIROS Arena Direct"; Filename: "{app}\{#MyAppEngineExe}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\KAIROS 3D Arena"; Filename: "{app}\{#MyAppLauncherExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppLauncherExe}"; Description: "{cm:LaunchProgram,KAIROS Launcher}"; Flags: nowait postinstall skipifsilent
