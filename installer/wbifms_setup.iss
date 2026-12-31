; WBIFMS Standalone (Browser Mode) — Full Windows Installer (Inno Setup 6)
; Typst is embedded INSIDE wbifms-desktop.exe (self-contained single binary).
; User database & allotment PDFs live separately in %LOCALAPPDATA%\gov.wb\wbifms-desktop\data\
; and are automatically backed up before upgrading and NEVER overwritten!

#ifndef MyAppVersion
  #define MyAppVersion "1.4.14"
#endif
#define MyAppName "WBIFMS Bill & Allotment Manager"
#define MyAppPublisher "madgod87"
#define MyAppExeName "wbifms-desktop.exe"
#define MyAppUserModelId "gov.wb.wbifms.desktop"

[Setup]
AppId={{8F5B1E2D-9C4A-4B7E-A123-WBIFMSDESKTOP1}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\WBIFMS Desktop
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=output
OutputBaseFilename=WBIFMS_Desktop_Setup_v{#MyAppVersion}
SetupIconFile=app_icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "Shortcuts:"
Name: "autostart"; Description: "Start WBIFMS Desktop automatically when Windows starts"; GroupDescription: "Windows Integration:"; Flags: unchecked
Name: "taskbarhint"; Description: "Show steps to pin WBIFMS Desktop to the Taskbar after setup"; GroupDescription: "Windows Integration:"; Flags: unchecked

[InstallDelete]
; Remove legacy nested Start Menu folder created by v1.1.0 so Windows Search shows one clean entry
Type: files; Name: "{autoprograms}\{#MyAppName}\{#MyAppName}.lnk"
Type: dirifempty; Name: "{autoprograms}\{#MyAppName}"

[Files]
Source: "..\portable\windows\wbifms-desktop.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\portable\windows\TYPST_LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\portable\windows\TYPST_NOTICE.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; AppUserModelID: "{#MyAppUserModelId}"; Comment: "Launch WBIFMS Bill & Allotment Manager"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; AppUserModelID: "{#MyAppUserModelId}"; Comment: "Launch WBIFMS Bill & Allotment Manager"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#MyAppExeName}"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#MyAppExeName}"; ValueType: string; ValueName: "Path"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "WBIFMSDesktop"; ValueData: """{app}\{#MyAppExeName}"""; Tasks: autostart; Flags: uninsdeletevalue

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[Code]
procedure StopRunningWbifmsProcesses();
var
  ResultCode: Integer;
begin
  Exec('taskkill.exe', '/F /IM wbifms-desktop.exe /T', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec('taskkill.exe', '/F /IM wbifms-tauri.exe /T', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(600);
end;

procedure BackupUserDatabaseBeforeUpgrade();
var
  DataDir, DbFile, BackupDir, Stamp: string;
begin
  DataDir := ExpandConstant('{localappdata}\gov.wb\wbifms-desktop\data');
  DbFile := DataDir + '\wbifms.db';
  if FileExists(DbFile) then
  begin
    BackupDir := DataDir + '\pre_update_backups';
    ForceDirectories(BackupDir);
    Stamp := GetDateTimeString('yyyymmdd_hhnnss', '-', '-');
    CopyFile(DbFile, BackupDir + '\wbifms_before_v{#MyAppVersion}_' + Stamp + '.db', False);
    if FileExists(DbFile + '-wal') then
      CopyFile(DbFile + '-wal', BackupDir + '\wbifms_before_v{#MyAppVersion}_' + Stamp + '.db-wal', False);
    if FileExists(DataDir + '\profiles.json') then
      CopyFile(DataDir + '\profiles.json', BackupDir + '\profiles_before_v{#MyAppVersion}_' + Stamp + '.json', False);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopRunningWbifmsProcesses();
  BackupUserDatabaseBeforeUpgrade();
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

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  DataDir: string;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    DataDir := ExpandConstant('{localappdata}\gov.wb\wbifms-desktop\data');
    if DirExists(DataDir) then
    begin
      if MsgBox('Do you ALSO want to DELETE your WBIFMS database and attached PDFs?' + #13#10 + #13#10 +
                'Click NO (recommended) to keep all your office data safe.',
                mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      begin
        DelTree(DataDir, True, True, True);
      end;
    end;
  end;
end;
