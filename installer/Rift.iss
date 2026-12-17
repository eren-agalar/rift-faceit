[Setup]
AppId=eren-agalar.rift-faceit
AppName=Rift
AppVersion={#AppVersion}
VersionInfoVersion={#AppVersion}.0
AppPublisher=eren-agalar
AppPublisherURL=https://github.com/eren-agalar/rift-faceit
AppSupportURL=https://github.com/eren-agalar/rift-faceit/issues
AppUpdatesURL=https://github.com/eren-agalar/rift-faceit/releases
DefaultDirName={localappdata}\Programs\Rift
DisableDirPage=auto
DefaultGroupName=Rift
DisableProgramGroupPage=yes
OutputDir={#OutDir}
OutputBaseFilename=Rift-Setup
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
SetupIconFile=..\assets\rift.ico
UninstallDisplayIcon={app}\Rift.exe
CloseApplications=no
RestartApplications=no
PrivilegesRequired=lowest
ShowLanguageDialog=yes
LanguageDetectionMethod=none
UsePreviousLanguage=yes
#ifdef SmokeTest
Uninstallable=no
UsePreviousAppDir=no
#endif

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "tr"; MessagesFile: "compiler:Languages\Turkish.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Files]
Source: "{#BinDir}\rift.exe"; DestDir: "{app}"; DestName: "Rift.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion

#ifndef SmokeTest
[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Icons]
Name: "{userprograms}\Rift"; Filename: "{app}\Rift.exe"
Name: "{userdesktop}\Rift"; Filename: "{app}\Rift.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Rift.exe"; Description: "{cm:LaunchProgram,Rift}"; Flags: nowait postinstall skipifsilent; Check: IsInitialSetup
Filename: "{app}\Rift.exe"; Flags: nowait; Check: IsRiftUpdate
#endif

[UninstallDelete]
Type: files; Name: "{app}\rift-language.txt"

[Code]
function IsRiftUpdate: Boolean;
begin
  Result := ExpandConstant('{param:RIFTUPDATE|0}') = '1';
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Target, Locale: String;
begin
  if CurStep <> ssPostInstall then Exit;
  Target := ExpandConstant('{app}\rift-language.txt');
  Locale := ActiveLanguage;
  if IsRiftUpdate then begin
    if FileExists(Target) then Exit;
    { Upgrading the Turkish-only 1.6 series without showing Setup. }
    Locale := 'tr';
  end;
  if not SaveStringToFile(Target, AnsiString(Locale), False) then
    RaiseException(SetupMessage(msgErrorCreatingTemp) + ' ' + Target);
end;

function IsInitialSetup: Boolean;
begin
  Result := not IsRiftUpdate;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if IsRiftUpdate then Sleep(1500);
end;
