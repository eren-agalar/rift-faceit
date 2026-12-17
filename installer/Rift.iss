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
#ifdef SmokeTest
Uninstallable=no
UsePreviousAppDir=no
#endif

[Languages]
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"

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

[Code]
function IsRiftUpdate: Boolean;
begin
  Result := ExpandConstant('{param:RIFTUPDATE|0}') = '1';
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
