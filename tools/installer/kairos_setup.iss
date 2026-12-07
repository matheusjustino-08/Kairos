; KAIROS v1.0 Windows Installer (Inno Setup 6)
; Compiles dist\kairos-v1.0-windows\* into dist\KAIROS-Setup-v1.0.exe

#define MyAppName "KAIROS 3D Arena"
#define MyAppVersion "1.0.0"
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
LicenseFile=..\..\README.md
OutputDir=..\..\dist
OutputBaseFilename=KAIROS-Setup-v1.0
Compression=lzma2/normal
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\..\dist\kairos-v1.0-windows\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\KAIROS Launcher"; Filename: "{app}\{#MyAppLauncherExe}"
Name: "{group}\KAIROS Arena Direct"; Filename: "{app}\{#MyAppEngineExe}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\KAIROS 3D Arena"; Filename: "{app}\{#MyAppLauncherExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppLauncherExe}"; Description: "{cm:LaunchProgram,KAIROS Launcher}"; Flags: nowait postinstall skipifsilent
