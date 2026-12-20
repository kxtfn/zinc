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

en.ApoTask=Install Equalizer APO (for Zinc’s system-wide equalizer)
ru.ApoTask=Установить Equalizer APO (для системного эквалайзера Zinc)
uk.ApoTask=Встановити Equalizer APO (для системного еквалайзера Zinc)
en.ApoGroup=Optional component · Internet and administrator approval required
ru.ApoGroup=Дополнительно · нужны интернет и права администратора
uk.ApoGroup=Додатково · потрібні інтернет і права адміністратора
en.ApoDownload=Downloading Equalizer APO
ru.ApoDownload=Загрузка Equalizer APO
uk.ApoDownload=Завантаження Equalizer APO
en.ApoDevice=Select your speakers or headphones in the Equalizer APO wizard. Restart Windows if prompted.
ru.ApoDevice=В мастере Equalizer APO выберите колонки или наушники. При необходимости перезагрузите Windows.
uk.ApoDevice=У майстрі Equalizer APO виберіть динаміки або навушники. За потреби перезавантажте Windows.
en.ApoFailed=Zinc is installed. Equalizer APO setup did not finish. You can try again or download it from https://sourceforge.net/projects/equalizerapo/
ru.ApoFailed=Zinc установлен. Установку Equalizer APO завершить не удалось. Повторите попытку или скачайте компонент с https://sourceforge.net/projects/equalizerapo/
uk.ApoFailed=Zinc встановлено. Встановлення Equalizer APO не завершено. Повторіть спробу або завантажте компонент із https://sourceforge.net/projects/equalizerapo/
en.ApoLink=To connect Zinc, open Equalizer in Zinc, export the profile and enable automatic updates. In the Equalizer APO Configuration Editor add an Include for the copied Zinc-EQ.txt path. Save the configuration.
ru.ApoLink=Для подключения профилей откройте «Эквалайзер» в Zinc, экспортируйте профиль и включите автообновление. В Configuration Editor программы Equalizer APO добавьте Include со скопированным путём к Zinc-EQ.txt и сохраните конфигурацию.
uk.ApoLink=Для підключення профілів відкрийте еквалайзер у Zinc, експортуйте профіль та ввімкніть автооновлення. У Configuration Editor програми Equalizer APO додайте Include зі скопійованим шляхом до Zinc-EQ.txt і збережіть конфігурацію.

[Tasks]
Name: "startup"; Description: "{cm:StartInTray}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

Name: "equalizerapo"; Description: "{cm:ApoTask}"; GroupDescription: "{cm:ApoGroup}"; Flags: unchecked checkedonce; Check: CanOfferAPO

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

[Code]
#ifdef SmokeTest
function CanOfferAPO: Boolean;
begin
  Result := True;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('equalizerapo') then
    SaveStringToFile(ExpandConstant('{app}\apo-selected.txt'), CustomMessage('ApoTask'), False);
end;
#else
const
  ApoExe = 'EqualizerAPO-x64-1.4.2.exe';
  ApoURL = 'https://downloads.sourceforge.net/project/equalizerapo/1.4.2/EqualizerAPO-x64-1.4.2.exe';
  ApoSHA256 = '7403be7427bbe1936a40dded082829b6e217fc4f5990fee5cba501f0ae055afa';

var
  ApoPage: TDownloadWizardPage;

function ApoInstalled: Boolean;
var
  Root: String;
begin
  Result := RegKeyExists(HKLM64, 'SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\EqualizerAPO') or
            RegKeyExists(HKLM32, 'SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\EqualizerAPO');
  if Result then Exit;
  if not RegQueryStringValue(HKLM64, 'SOFTWARE\EqualizerAPO', 'InstallPath', Root) then
    Root := ExpandConstant('{commonpf64}\EqualizerAPO');
  Result := FileExists(AddBackslash(Root) + 'Editor.exe') or
            FileExists(AddBackslash(Root) + 'DeviceSelector.exe') or
            FileExists(AddBackslash(Root) + 'Configurator.exe');
end;

function CanOfferAPO: Boolean;
begin
  Result := (not WizardSilent) and IsX64 and (not ApoInstalled);
end;

procedure InitializeWizard;
begin
  ApoPage := CreateDownloadPage(CustomMessage('ApoDownload'), CustomMessage('ApoDevice'), nil);
end;

procedure InstallAPO;
var
  ExitCode: Integer;
  Path: String;
begin
  Path := ExpandConstant('{tmp}\') + ApoExe;
  ApoPage.Clear;
  ApoPage.Add(ApoURL, ApoExe, ApoSHA256);
  ApoPage.Show;
  try
    try
      ApoPage.Download;
      if CompareText(GetSHA256OfFile(Path), ApoSHA256) <> 0 then
        RaiseException('SHA-256 mismatch');
      if not ShellExec('runas', Path, '', ExpandConstant('{tmp}'), SW_SHOWNORMAL, ewWaitUntilTerminated, ExitCode) then
        RaiseException(SysErrorMessage(ExitCode));
      Log(Format('Equalizer APO setup returned %d', [ExitCode]));
      if ((ExitCode <> 0) and (ExitCode <> 3010)) or (not ApoInstalled) then
        MsgBox(CustomMessage('ApoFailed'), mbInformation, MB_OK)
      else
        MsgBox(CustomMessage('ApoLink'), mbInformation, MB_OK);
    except
      Log('Equalizer APO: ' + GetExceptionMessage);
      MsgBox(CustomMessage('ApoFailed') + #13#10 + GetExceptionMessage, mbInformation, MB_OK);
    end;
  finally
    ApoPage.Hide;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep <> ssPostInstall then Exit;
  if CanOfferAPO and WizardIsTaskSelected('equalizerapo') then
    InstallAPO;
end;
#endif

