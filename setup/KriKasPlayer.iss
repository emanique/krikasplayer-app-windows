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

[Setup]
AppId={{9B7477C6-8E3D-4EA7-A128-EB249D052C6C}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=KriKas
DefaultDirName={localappdata}\Programs\KriKas Player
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

; The program had another file name until 1.3.0. An installation of then stays in its folder.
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
function OpensThisApp(const Target: String): Boolean;
begin
  Result := (CompareText(Target, ExpandConstant('{app}\{#AppExeName}')) = 0)
    or (CompareText(Target, ExpandConstant('{app}\{#OldExeName}')) = 0);
end;

// Shortcuts that open the old file name, such as the ones pinned to the taskbar.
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
        if CompareText(Link.TargetPath, ExpandConstant('{app}\{#OldExeName}')) = 0 then
        begin
          Link.TargetPath := ExpandConstant('{app}\{#AppExeName}');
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
  end;
end;
