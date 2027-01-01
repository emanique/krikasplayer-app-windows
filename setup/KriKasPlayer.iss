#ifndef AppVersion
  #define AppVersion "1.0.5"
#endif

#ifndef BuildRoot
  #define BuildRoot "..\target\release"
#endif

#ifndef ArtifactsDir
  #define ArtifactsDir "..\artifacts"
#endif

#define AppName "KriKas Player"
#define AppExeName "KriKasPlayer.exe"
#define OldExeName "stremio-native.exe"
#define OldDirName "stremio-native"
#define AppGuid "9B7477C6-8E3D-4EA7-A128-EB249D052C6C"

[Setup]
AppId={{{#AppGuid}}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=KriKas
; The folder of the installation that is there, unless it still has the name of until 1.3.2.
DefaultDirName={code:InstallationFolder}
UsePreviousAppDir=no
DefaultGroupName=KriKas Player
UsePreviousGroup=no
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Older clients launch Setup before their shutdown has completed. Restart Manager
; still requests a graceful close first; force is the fallback for a stuck client.
CloseApplications=force
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; Portuguese, the first language, is proposed on any Windows; the other one is chosen in the dialog
; or with /LANG, which the app gives when it updates itself.
LanguageDetectionMethod=none
ShowLanguageDialog=yes
OutputDir={#ArtifactsDir}
OutputBaseFilename=KriKasPlayerSetup-v{#AppVersion}-x64
SetupIconFile=..\app\assets\app.ico
UninstallDisplayIcon={app}\{#AppExeName}
VersionInfoVersion={#AppVersion}
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#AppVersion}

[Languages]
Name: "portuguese"; MessagesFile: "compiler:Languages\Portuguese.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
portuguese.StartupTask=Iniciar o KriKas Player quando entro no Windows
portuguese.StartupGroup=Arranque:
portuguese.MagnetTask=Abrir os links magnet com o KriKas Player
portuguese.MagnetGroup=Links:
english.StartupTask=Start KriKas Player when I sign in
english.StartupGroup=Startup:
english.MagnetTask=Open magnet links with KriKas Player
english.MagnetGroup=Link handling:

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "startup"; Description: "{cm:StartupTask}"; GroupDescription: "{cm:StartupGroup}"; Flags: unchecked
Name: "magnet"; Description: "{cm:MagnetTask}"; GroupDescription: "{cm:MagnetGroup}"; Flags: unchecked

; The program had another file name until 1.3.1.
[InstallDelete]
Type: files; Name: "{app}\{#OldExeName}"

[Files]
Source: "{#BuildRoot}\krikas-player.exe"; DestDir: "{app}"; DestName: "{#AppExeName}"; Flags: ignoreversion
Source: "{#BuildRoot}\libmpv-2.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BuildRoot}\msvc-runtime\*.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BuildRoot}\licenses\mpv\LICENSE.GPL"; DestDir: "{app}\licenses\mpv"; Flags: ignoreversion
Source: "{#BuildRoot}\licenses\mpv\LICENSE.LGPL"; DestDir: "{app}\licenses\mpv"; Flags: ignoreversion

; AppUserModelID must match SetCurrentProcessExplicitAppUserModelID in the app so
; Windows resolves the friendly name and icon shown in the media overlay / taskbar.
[Icons]
Name: "{group}\KriKas Player"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"; AppUserModelID: "com.stremio.native"
Name: "{autodesktop}\KriKas Player"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon; AppUserModelID: "com.stremio.native"
Name: "{userstartup}\KriKas Player"; Filename: "{app}\{#AppExeName}"; Parameters: "--start-hidden"; WorkingDir: "{app}"; Tasks: startup; AppUserModelID: "com.stremio.native"

[Registry]
Root: HKCU; Subkey: "Software\Classes\stremio"; ValueType: string; ValueData: "URL:Stremio Protocol"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\stremio"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\stremio\DefaultIcon"; ValueType: string; ValueData: "{app}\{#AppExeName},0"
Root: HKCU; Subkey: "Software\Classes\stremio\shell\open\command"; ValueType: string; ValueData: """{app}\{#AppExeName}"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\magnet"; ValueType: string; ValueData: "URL:Magnet Protocol"; Flags: uninsdeletekey; Tasks: magnet
Root: HKCU; Subkey: "Software\Classes\magnet"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""; Tasks: magnet
Root: HKCU; Subkey: "Software\Classes\magnet\DefaultIcon"; ValueType: string; ValueData: "{app}\{#AppExeName},0"; Tasks: magnet
Root: HKCU; Subkey: "Software\Classes\magnet\shell\open\command"; ValueType: string; ValueData: """{app}\{#AppExeName}"" ""%1"""; Tasks: magnet

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#AppName}}"; WorkingDir: "{app}"; Flags: nowait postinstall

; The shortcuts were called "Stremio" (the name the official app uses) and then "Stremio
; Native", and the program had another file name. Change only the ones that open this app; the
; official app's are left alone.
[Code]
var
  PreviousDir: String;

function InitializeSetup(): Boolean;
begin
  if not RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{{#AppGuid}}_is1',
    'Inno Setup: App Path', PreviousDir) then PreviousDir := '';
  PreviousDir := RemoveBackslashUnlessRoot(PreviousDir);
  Result := True;
end;

function InstallationFolder(Param: String): String;
begin
  if (PreviousDir = '') or (CompareText(ExtractFileName(PreviousDir), '{#OldDirName}') = 0) then
    Result := ExpandConstant('{localappdata}\Programs\KriKas Player')
  else
    Result := PreviousDir;
end;

// True when this installation leaves the folder with the old name.
function LeavesOldFolder(): Boolean;
begin
  Result := (CompareText(ExtractFileName(PreviousDir), '{#OldDirName}') = 0)
    and (CompareText(PreviousDir, ExpandConstant('{app}')) <> 0);
end;

// The app may be open from the old folder, where Setup does not look by itself.
procedure RegisterExtraCloseApplicationsResources;
begin
  if not LeavesOldFolder() then Exit;
  RegisterExtraCloseApplicationsResource(False, PreviousDir + '\{#AppExeName}');
  RegisterExtraCloseApplicationsResource(False, PreviousDir + '\{#OldExeName}');
end;

// Removes from the old folder what Setup put there. Anything else stays, and the folder with it.
procedure RemoveOldFolder();
var
  Found: TFindRec;
  Attempt: Integer;
begin
  if not LeavesOldFolder() or not DirExists(PreviousDir) then Exit;
  // The app that was open can take a moment to end.
  for Attempt := 1 to 40 do
  begin
    DeleteFile(PreviousDir + '\{#AppExeName}');
    DeleteFile(PreviousDir + '\{#OldExeName}');
    if not FileExists(PreviousDir + '\{#AppExeName}') and not FileExists(PreviousDir + '\{#OldExeName}') then Break;
    Sleep(250);
  end;
  if FindFirst(ExpandConstant('{app}\*.dll'), Found) then
  try
    repeat
      DeleteFile(PreviousDir + '\' + Found.Name);
    until not FindNext(Found);
  finally
    FindClose(Found);
  end;
  DeleteFile(PreviousDir + '\licenses\mpv\LICENSE.GPL');
  DeleteFile(PreviousDir + '\licenses\mpv\LICENSE.LGPL');
  RemoveDir(PreviousDir + '\licenses\mpv');
  RemoveDir(PreviousDir + '\licenses');
  DeleteFile(PreviousDir + '\unins000.exe');
  DeleteFile(PreviousDir + '\unins000.dat');
  DeleteFile(PreviousDir + '\unins000.msg');
  if not RemoveDir(PreviousDir) then
    Log('The old folder has other files and stays: ' + PreviousDir);
end;

function OpensOldFile(const Target: String): Boolean;
begin
  Result := (CompareText(Target, ExpandConstant('{app}\{#OldExeName}')) = 0)
    or (LeavesOldFolder() and ((CompareText(Target, PreviousDir + '\{#AppExeName}') = 0)
      or (CompareText(Target, PreviousDir + '\{#OldExeName}') = 0)));
end;

function OpensThisApp(const Target: String): Boolean;
begin
  Result := (CompareText(Target, ExpandConstant('{app}\{#AppExeName}')) = 0) or OpensOldFile(Target);
end;

// Shortcuts that open the file of before, such as the ones pinned to the taskbar.
procedure RetargetShortcuts(const Folder: String);
var
  Shell, Link: Variant;
  Found: TFindRec;
begin
  if not FindFirst(Folder + '\*.lnk', Found) then Exit;
  try
    repeat
      try
        Shell := CreateOleObject('WScript.Shell');
        Link := Shell.CreateShortcut(Folder + '\' + Found.Name);
        if OpensOldFile(Link.TargetPath) then
        begin
          Link.TargetPath := ExpandConstant('{app}\{#AppExeName}');
          Link.WorkingDirectory := ExpandConstant('{app}');
          Link.IconLocation := ExpandConstant('{app}\{#AppExeName},0');
          Link.Save;
        end;
      except
        Log('Shortcut not changed: ' + Found.Name);
      end;
    until not FindNext(Found);
  finally
    FindClose(Found);
  end;
end;

procedure RenameOldShortcut(const Folder, OldName, NewFolder: String);
var
  Shell, Link: Variant;
  OldPath, NewPath: String;
begin
  OldPath := Folder + '\' + OldName + '.lnk';
  NewPath := NewFolder + '\KriKas Player.lnk';
  if not FileExists(OldPath) then Exit;
  try
    Shell := CreateOleObject('WScript.Shell');
    Link := Shell.CreateShortcut(OldPath);
    if not OpensThisApp(Link.TargetPath) then Exit;
    if FileExists(NewPath) then
      DeleteFile(OldPath)
    else
      RenameFile(OldPath, NewPath);
  except
    Log('Old shortcut kept: ' + OldPath);
  end;
end;

procedure RenameOldShortcuts(const OldName: String);
begin
  RenameOldShortcut(ExpandConstant('{autodesktop}'), OldName, ExpandConstant('{autodesktop}'));
  RenameOldShortcut(ExpandConstant('{userstartup}'), OldName, ExpandConstant('{userstartup}'));
  RenameOldShortcut(ExpandConstant('{userprograms}\') + OldName, OldName, ExpandConstant('{group}'));
  RemoveDir(ExpandConstant('{userprograms}\') + OldName);
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Pinned: String;
begin
  if CurStep = ssPostInstall then
  begin
    RenameOldShortcuts('Stremio');
    RenameOldShortcuts('Stremio Native');
    Pinned := ExpandConstant('{userappdata}\Microsoft\Internet Explorer\Quick Launch\User Pinned');
    RetargetShortcuts(ExpandConstant('{autodesktop}'));
    RetargetShortcuts(ExpandConstant('{userstartup}'));
    RetargetShortcuts(ExpandConstant('{group}'));
    RetargetShortcuts(Pinned + '\TaskBar');
    RetargetShortcuts(Pinned + '\StartMenu');
    RemoveOldFolder();
  end;
end;
