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
AppVerName={#MyAppName} {#MyAppVersion}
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
SetupIconFile=..\..\launcher\src-tauri\icons\icon.ico
UninstallDisplayIcon={app}\{#MyAppLauncherExe}
DisableWelcomePage=no
WizardStyle=modern
WizardImageFile=wizard_sidebar.bmp
WizardSmallImageFile=wizard_small.bmp
WizardImageStretch=yes
WizardResizable=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"; LicenseFile: "license_en.txt"
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"; LicenseFile: "license_pt_BR.txt"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"; LicenseFile: "license_es.txt"

[Messages]
english.WelcomeLabel1=Welcome to [name/ver]
english.WelcomeLabel2=Install the KAIROS Launcher, 60Hz Rollback 3D Arena Engine, and Mod Studio on your computer.%n%nIncludes official fighters, arena stages, and .kpack modpack support. Click Next to continue.
english.FinishedHeadingLabel=Ready to enter the Arena
brazilianportuguese.WelcomeLabel1=Bem-vindo ao [name/ver]
brazilianportuguese.WelcomeLabel2=Instale o KAIROS Launcher, a engine 3D de luta com rollback a 60Hz e o Mod Studio no seu computador.%n%nInclui lutadores oficiais, arenas e suporte completo a modpacks .kpack. Clique em Avançar para continuar.
brazilianportuguese.FinishedHeadingLabel=Pronto para entrar na Arena
spanish.WelcomeLabel1=Bienvenido a [name/ver]
spanish.WelcomeLabel2=Instala KAIROS Launcher, el motor de lucha 3D con rollback a 60Hz y Mod Studio en tu equipo.%n%nIncluye luchadores oficiales, arenas y soporte completo para paquetes .kpack. Haz clic en Siguiente para continuar.
spanish.FinishedHeadingLabel=Listo para entrar a la Arena

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: checkedonce

[Files]
Source: "..\..\dist\kairos-{#MyAppTag}-windows\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\KAIROS Launcher"; Filename: "{app}\{#MyAppLauncherExe}"; IconFilename: "{app}\{#MyAppLauncherExe}"
Name: "{group}\KAIROS Arena Direct"; Filename: "{app}\{#MyAppEngineExe}"; IconFilename: "{app}\{#MyAppLauncherExe}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\KAIROS 3D Arena"; Filename: "{app}\{#MyAppLauncherExe}"; IconFilename: "{app}\{#MyAppLauncherExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppLauncherExe}"; Description: "{cm:LaunchProgram,KAIROS Launcher}"; Flags: nowait postinstall skipifsilent
