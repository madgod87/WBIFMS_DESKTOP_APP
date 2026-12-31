; WBIFMS Tauri Desktop Window — Seamless Update Installer (Inno Setup 6)
; Upgrades RIGHT OVER an existing browser-based wbifms-desktop.exe installation OR an older wbifms-tauri.exe!
; - Same AppId & DefaultDirName & UsePreviousAppDir=yes -> targets the exact existing install folder
; - Stops running wbifms-desktop.exe AND wbifms-tauri.exe (releasing SQLite locks & port 18475)
; - Auto-backs up wbifms.db, wbifms.db-wal, and profiles.json in %LOCALAPPDATA%\gov.wb\wbifms-desktop\data\pre_update_backups\
; - Installs self-contained wbifms-tauri.exe (Typst embedded inside!)
; - Replaces old wbifms-desktop.exe & updates Start Menu, Desktop, Startup, and App Paths to wbifms-tauri.exe
; - Preserves ALL existing office data, allotment PDFs, profiles, and settings untouched!

#ifndef MyAppVersion
  #define MyAppVersion "1.4.14"
#endif
#define MyAppName "WBIFMS Bill & Allotment Manager"
#define MyAppPublisher "madgod87"
#define MyAppExeName "wbifms-tauri.exe"
#define MyAppLegacyExeName "wbifms-desktop.exe"
#define MyAppUserModelId "gov.wb.wbifms.desktop"

[Setup]
AppId={{8F5B1E2D-9C4A-4B7E-A123-WBIFMSDESKTOP1}
AppName={#MyAppName} (Tauri Update)
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\WBIFMS Desktop
DisableDirPage=auto
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=output
OutputBaseFilename=WBIFMS_Tauri_Update_v{#MyAppVersion}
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
Name: "desktopicon"; Description: "Create or refresh Desktop shortcut to open the new Tauri window"; GroupDescription: "Shortcuts:"
Name: "autostart"; Description: "Start WBIFMS Desktop (Tauri Window) automatically when Windows starts"; GroupDescription: "Windows Integration:"; Flags: unchecked
Name: "taskbarhint"; Description: "Show steps to pin WBIFMS Desktop to the Taskbar after update"; GroupDescription: "Windows Integration:"; Flags: unchecked

[InstallDelete]
; Remove legacy nested Start Menu folder created by v1.1.0
Type: files; Name: "{autoprograms}\{#MyAppName}\{#MyAppName}.lnk"
Type: dirifempty; Name: "{autoprograms}\{#MyAppName}"
; Remove the old browser-launcher exe so shortcuts/Win+R always open the new Tauri window
Type: files; Name: "{app}\{#MyAppLegacyExeName}"

[Files]
Source: "..\portable\windows\wbifms-tauri.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\portable\windows\TYPST_LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\portable\windows\TYPST_NOTICE.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; AppUserModelID: "{#MyAppUserModelId}"; Comment: "Launch WBIFMS Bill & Allotment Manager (Desktop Window)"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; AppUserModelID: "{#MyAppUserModelId}"; Comment: "Launch WBIFMS Bill & Allotment Manager (Desktop Window)"; Tasks: desktopicon

[Registry]
; Clean up old browser exe App Paths entry and point Win+R / Windows Search to wbifms-tauri.exe
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#MyAppLegacyExeName}"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#MyAppExeName}"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#MyAppExeName}"; ValueType: string; ValueName: "Path"; ValueData: "{app}"; Flags: uninsdeletekey
; Update existing Startup entry (same value name "WBIFMSDesktop") to launch the Tauri window
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "WBIFMSDesktop"; ValueData: """{app}\{#MyAppExeName}"""; Tasks: autostart; Flags: uninsdeletevalue

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Launch WBIFMS Bill & Allotment Manager (Tauri Desktop Window)"; Flags: nowait postinstall skipifsilent

[Code]
procedure StopRunningWbifmsProcesses();
var
  ResultCode: Integer;
begin
  Exec('taskkill.exe', '/F /IM wbifms-desktop.exe /T', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec('taskkill.exe', '/F /IM wbifms-tauri.exe /T', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(800);
end;

procedure BackupUserDatabaseBeforeUpdate();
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
    CopyFile(DbFile, BackupDir + '\wbifms_before_tauri_update_v{#MyAppVersion}_' + Stamp + '.db', False);
    if FileExists(DbFile + '-wal') then
      CopyFile(DbFile + '-wal', BackupDir + '\wbifms_before_tauri_update_v{#MyAppVersion}_' + Stamp + '.db-wal', False);
    if FileExists(DataDir + '\profiles.json') then
      CopyFile(DataDir + '\profiles.json', BackupDir + '\profiles_before_tauri_update_v{#MyAppVersion}_' + Stamp + '.json', False);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopRunningWbifmsProcesses();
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
