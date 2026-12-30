; WBIFMS Desktop — Lightweight Update Package (Inno Setup 6)
; Updates ONLY wbifms-desktop.exe (omits the 50 MB typst.exe for a tiny ~8 MB download).
; Also updates Windows Start Menu / Search shortcuts, Desktop icon, and optional startup entry.
; Automatically takes a safety copy of wbifms.db before replacing the executable.

#define MyAppName "WBIFMS Bill & Allotment Manager"
#define MyAppVersion "1.4.14"
#define MyAppPublisher "madgod87"
#define MyAppExeName "wbifms-desktop.exe"
#define MyAppUserModelId "gov.wb.wbifms.desktop"

[Setup]
AppId={{8F5B1E2D-9C4A-4B7E-A123-WBIFMSDESKTOP1}
AppName={#MyAppName} (Update)
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\WBIFMS Desktop
DisableDirPage=auto
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=output
OutputBaseFilename=WBIFMS_Desktop_Update_v{#MyAppVersion}
SetupIconFile=app_icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=yes
UsePreviousAppDir=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create or refresh Desktop shortcut with the new app icon"; GroupDescription: "Shortcuts:"
Name: "autostart"; Description: "Start WBIFMS Desktop automatically when Windows starts"; GroupDescription: "Windows Integration:"; Flags: unchecked
Name: "taskbarhint"; Description: "Show steps to pin WBIFMS Desktop to the Taskbar after update"; GroupDescription: "Windows Integration:"; Flags: unchecked

[InstallDelete]
; Remove legacy nested Start Menu folder created by v1.1.0 so Windows Search shows one clean entry
Type: files; Name: "{autoprograms}\{#MyAppName}\{#MyAppName}.lnk"
Type: dirifempty; Name: "{autoprograms}\{#MyAppName}"

[Files]
Source: "..\portable\windows\wbifms-desktop.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; Top-level Start Menu shortcut so Windows Menu & Search always find the app immediately
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; AppUserModelID: "{#MyAppUserModelId}"; Comment: "Launch WBIFMS Bill & Allotment Manager"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; AppUserModelID: "{#MyAppUserModelId}"; Comment: "Launch WBIFMS Bill & Allotment Manager"; Tasks: desktopicon

[Registry]
; Register in App Paths for Windows Search and Win+R ("wbifms-desktop.exe")
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#MyAppExeName}"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#MyAppExeName}"; ValueType: string; ValueName: "Path"; ValueData: "{app}"; Flags: uninsdeletekey
; Optional Windows startup entry
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "WBIFMSDesktop"; ValueData: """{app}\{#MyAppExeName}"""; Tasks: autostart; Flags: uninsdeletevalue

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Launch updated WBIFMS Desktop"; Flags: nowait postinstall skipifsilent

[Code]
procedure BackupUserDatabaseBeforeUpdate();
var
  DataDir, DbFile, BackupDir, Stamp, DestFile: string;
begin
  DataDir := ExpandConstant('{localappdata}\gov.wb\wbifms-desktop\data');
  DbFile := DataDir + '\wbifms.db';
  if FileExists(DbFile) then
  begin
    BackupDir := DataDir + '\pre_update_backups';
    ForceDirectories(BackupDir);
    Stamp := GetDateTimeString('yyyymmdd_hhnnss', '-', '-');
    DestFile := BackupDir + '\wbifms_before_update_v{#MyAppVersion}_' + Stamp + '.db';
    CopyFile(DbFile, DestFile, False);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  BackupUserDatabaseBeforeUpdate();
  Result := '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('taskbarhint') and (not WizardSilent) then
  begin
    MsgBox('To pin WBIFMS Bill & Allotment Manager to your Taskbar:' + #13#10 + #13#10 +
           'Windows 10/11 does not allow installers to pin apps automatically.' + #13#10 + #13#10 +
           '1. Press the Windows key and type "WBIFMS".' + #13#10 +
           '2. Right-click "WBIFMS Bill & Allotment Manager" and click "Pin to taskbar".' + #13#10 +
           '   (Or right-click the Desktop shortcut -> Show more options -> Pin to taskbar.)',
           mbInformation, MB_OK);
  end;
end;
