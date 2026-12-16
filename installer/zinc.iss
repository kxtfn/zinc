#ifndef AppVersion
  #error AppVersion required. Use installer/build.ps1
#endif

[Setup]
AppId={{BA31AF04-309D-4ACE-83B6-2BA4285B4E64}
AppName=Zinc
AppVersion={#AppVersion}
AppVerName=Zinc {#AppVersion}
AppPublisher=kxtfn
AppPublisherURL=https://github.com/kxtfn/zinc
AppSupportURL=https://github.com/kxtfn/zinc/issues
AppUpdatesURL=https://github.com/kxtfn/zinc/releases
DefaultDirName={%LOCALAPPDATA}\Programs\Zinc
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
DisableProgramGroupPage=yes
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\dist
OutputBaseFilename=Zinc-Setup-{#AppVersion}-x64
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\Zinc.exe
UninstallDisplayName=Zinc
CloseApplications=yes
RestartApplications=no
VersionInfoVersion={#AppVersion}
VersionInfoProductName=Zinc
VersionInfoDescription=Zinc Setup
#ifdef SmokeTest
Uninstallable=no
CreateUninstallRegKey=no
UsePreviousAppDir=no
#endif

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "uk"; MessagesFile: "compiler:Languages\Ukrainian.isl"

[CustomMessages]
en.StartInTray=Start Zinc in the system tray when I sign in
ru.StartInTray=Запускать Zinc в трее при входе в Windows
uk.StartInTray=Запускати Zinc у треї під час входу в Windows

[Tasks]
Name: "startup"; Description: "{cm:StartInTray}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#ExeFile}"; DestDir: "{app}"; DestName: "Zinc.exe"; Flags: ignoreversion
Source: "..\docs\guide.ru.md"; DestDir: "{app}"; Flags: ignoreversion

#ifndef SmokeTest
[InstallDelete]
Type: files; Name: "{userstartup}\Zinc.lnk"; Tasks: not startup

[Icons]
Name: "{userstartup}\Zinc"; Filename: "{app}\Zinc.exe"; Parameters: "--tray"; Tasks: startup
Name: "{autoprograms}\Zinc"; Filename: "{app}\Zinc.exe"
Name: "{autodesktop}\Zinc"; Filename: "{app}\Zinc.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Zinc.exe"; Parameters: "--tray"; Description: "{cm:LaunchProgram,Zinc}"; Flags: nowait postinstall skipifsilent
#endif
