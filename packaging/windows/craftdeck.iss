; CraftDeck's Windows installer (Inno Setup 6): one CraftDeck-Setup.exe that installs CraftDeck,
; SketchDeck, FrameDeck and MotionDeck. Based on SketchDeck's lumen.iss (sketchdeck\packaging\windows).
;
; Build:
;   ISCC.exe /DAppVersion=1.2 /DSourceDir=<folder> /O<out folder> packaging\windows\craftdeck.iss
;
; <folder> holds one subfolder per app, laid out as it is installed:
;   CraftDeck\craftdeck.exe
;   SketchDeck\lumen.exe, team.key (optional), tools\ (optional), ai\ (canvas-mcp + ai\runtime-<n>)
;   FrameDeck\videokit.exe, videokit-cli.exe, NOTICE and OFL-*.txt (licences, when there are any)
;   MotionDeck\motionkit.exe, motionkit-cli.exe, NOTICE and OFL-*.txt (when there are any)
;
; Switches for testing on a developer's machine only (never in the real build):
;   /DNoAI                    no SketchDeck ai\ folder (agents won't work in SketchDeck)
;   /DAllowMissingHelpers     FrameDeck/MotionDeck -cli helpers may be missing
;   /DNoOldSketchDeckRemoval  don't remove an old SketchDeck 1.x copy after installing
;   /DStartMenu="{autoprograms}\CraftDeck test"   Start menu shortcuts in a folder of their own,
;                             so a test never replaces the real SketchDeck shortcut
;
; - Installs for the current user only (no admin password). The person picks the folder, on any
;   drive (default %LOCALAPPDATA%\Programs\CraftDeck). CraftDeck updates the apps by running this
;   installer again, so the folder must be one they can write to; a protected folder such as
;   C:\Program Files is refused with a message.
; - Start menu shortcuts for all four apps; CraftDeck on the desktop (ticked by default).
; - File types (ticked by default): .sketchdeck (SketchDeck), .framedeck (FrameDeck), .motiondeck
;   (MotionDeck), plus the older .lumen, .fcproj and .ecproj/.ecprojx, for this person only;
;   removed again on uninstall.
; - One "CraftDeck" entry in Settings > Apps. Uninstalling removes the four programs, never the
;   person's files or settings (%APPDATA%\Lumen, %APPDATA%\FrameDeck, %APPDATA%\MotionDeck, ...).
; - Updates: CraftDeck downloads this installer, closes itself and runs it with
;   /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /RESTARTCRAFTDECK /DIR="<the current folder>";
;   /RESTARTCRAFTDECK opens CraftDeck again when the update is done (see [Run]).

#ifndef AppVersion
  #define AppVersion "0.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\..\dist\CraftDeck"
#endif

; Each app's settings would move next to the program (portable mode) if one of these were
; installed beside it.
#if FileExists(SourceDir + "\FrameDeck\portable.txt") || FileExists(SourceDir + "\MotionDeck\portable.txt") || FileExists(SourceDir + "\MotionDeck\Motion.portable") || FileExists(SourceDir + "\SketchDeck\portable")
  #error A portable-mode marker is in SourceDir: remove it, installed apps keep their settings in the person's profile
#endif

; SketchDeck's AI runtime folder's name (ai\runtime-<number>), which changes with the versions in it.
#ifndef NoAI
  #define RuntimeSearch FindFirst(SourceDir + "\SketchDeck\ai\runtime-*", faDirectory)
  #if !RuntimeSearch
    #error SketchDeck's AI connection is missing: run sketchdeck\packaging\ai-bridge.mjs into <SourceDir>\SketchDeck\ai first
  #endif
  #define Runtime FindGetFileName(RuntimeSearch)
#endif

#ifndef StartMenu
  #define StartMenu "{autoprograms}"
#endif

#ifdef AllowMissingHelpers
  #define Helper "skipifsourcedoesntexist"
#else
  #define Helper ""
#endif

[Setup]
; Never change AppId: it is how an update finds the installed copy.
AppId={{8CDCAD38-61F5-4313-BC40-EFE51F44A799}
AppName=CraftDeck
AppVersion={#AppVersion}
AppVerName=CraftDeck {#AppVersion}
AppPublisher=91Ninjas
VersionInfoVersion={#AppVersion}
VersionInfoCompany=91Ninjas
VersionInfoDescription=CraftDeck Setup
VersionInfoProductName=CraftDeck
DefaultDirName={autopf}\CraftDeck
DefaultGroupName=CraftDeck
DisableProgramGroupPage=yes
; Always ask where to install (an update run from CraftDeck passes /DIR and is silent).
DisableDirPage=no
UsePreviousAppDir=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputBaseFilename=CraftDeck-Setup
SetupIconFile=..\..\assets\craftdeck.ico
UninstallDisplayIcon={app}\CraftDeck\craftdeck.exe
UninstallDisplayName=CraftDeck
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
ChangesAssociations=yes
; A by-hand install asks to close the apps; a silent update closes what still holds their files
; (force) instead of giving up: the four apps, their -cli helpers and CraftDeck's AI connection.
CloseApplications=force
; ...but not SketchDeck's AI runtime, which AI apps keep running: its files stay as they are (see [Files]).
CloseApplicationsFilterExcludes=node.exe,python*.exe,python*.dll,vcruntime*.dll
RestartApplications=no
; Always a log (%TEMP%\Setup Log <date> #nnn.txt), so a failed update can be looked into.
SetupLogging=yes

[Messages]
SetupAppTitle=CraftDeck
SetupWindowTitle=CraftDeck Setup

[Tasks]
Name: "desktopicon"; Description: "Put a CraftDeck shortcut on the desktop"; GroupDescription: "Shortcuts:"
Name: "fileassoc"; Description: "Open SketchDeck, FrameDeck and MotionDeck files with a double-click"; GroupDescription: "Files:"

[Files]
; ---- CraftDeck ----
Source: "{#SourceDir}\CraftDeck\craftdeck.exe"; DestDir: "{app}\CraftDeck"; Flags: ignoreversion
Source: "{#SourceDir}\CraftDeck\OFL-*.txt"; DestDir: "{app}\CraftDeck"; Flags: ignoreversion skipifsourcedoesntexist

; ---- SketchDeck ----
Source: "{#SourceDir}\SketchDeck\lumen.exe"; DestDir: "{app}\SketchDeck"; Flags: ignoreversion
Source: "{#SourceDir}\SketchDeck\team.key"; DestDir: "{app}\SketchDeck"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#SourceDir}\SketchDeck\tools\*"; DestDir: "{app}\SketchDeck\tools"; Flags: ignoreversion recursesubdirs skipifsourcedoesntexist
#ifndef NoAI
; What connects AI apps (sketchdeck\packaging\ai-bridge.mjs). The AI apps keep its runtime (Node,
; Python) running, so a runtime folder is never replaced: a new version has another name.
Source: "{#SourceDir}\SketchDeck\ai\*"; DestDir: "{app}\SketchDeck\ai"; Excludes: "\runtime-*"; Flags: ignoreversion recursesubdirs
Source: "{#SourceDir}\SketchDeck\ai\{#Runtime}\*"; DestDir: "{app}\SketchDeck\ai\{#Runtime}"; Flags: onlyifdoesntexist recursesubdirs
#endif

; ---- FrameDeck (the files of framedeck\packaging\windows\videokit.wxs) ----
Source: "{#SourceDir}\FrameDeck\videokit.exe"; DestDir: "{app}\FrameDeck"; Flags: ignoreversion
Source: "{#SourceDir}\FrameDeck\videokit-cli.exe"; DestDir: "{app}\FrameDeck"; Flags: ignoreversion {#Helper}
; Licence notices. framedeck\NOTICE doesn't exist in the repo yet (its packaging scripts expect one).
Source: "{#SourceDir}\FrameDeck\NOTICE"; DestDir: "{app}\FrameDeck"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#SourceDir}\FrameDeck\OFL-*.txt"; DestDir: "{app}\FrameDeck"; Flags: ignoreversion skipifsourcedoesntexist

; ---- MotionDeck (the files of motiondeck\packaging\windows\motionkit.wxs) ----
Source: "{#SourceDir}\MotionDeck\motionkit.exe"; DestDir: "{app}\MotionDeck"; Flags: ignoreversion
Source: "{#SourceDir}\MotionDeck\motionkit-cli.exe"; DestDir: "{app}\MotionDeck"; Flags: ignoreversion {#Helper}
; motiondeck\NOTICE doesn't exist in the repo yet either.
Source: "{#SourceDir}\MotionDeck\NOTICE"; DestDir: "{app}\MotionDeck"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#SourceDir}\MotionDeck\OFL-*.txt"; DestDir: "{app}\MotionDeck"; Flags: ignoreversion skipifsourcedoesntexist

[InstallDelete]
; The shortcuts from when SketchDeck was called Lumen; [Icons] makes the new ones.
Type: files; Name: "{#StartMenu}\Lumen.lnk"
Type: files; Name: "{autodesktop}\Lumen.lnk"

[Icons]
Name: "{#StartMenu}\CraftDeck"; Filename: "{app}\CraftDeck\craftdeck.exe"; WorkingDir: "{app}\CraftDeck"
Name: "{#StartMenu}\SketchDeck"; Filename: "{app}\SketchDeck\lumen.exe"; WorkingDir: "{app}\SketchDeck"
Name: "{#StartMenu}\FrameDeck"; Filename: "{app}\FrameDeck\videokit.exe"; WorkingDir: "{app}\FrameDeck"
Name: "{#StartMenu}\MotionDeck"; Filename: "{app}\MotionDeck\motionkit.exe"; WorkingDir: "{app}\MotionDeck"
Name: "{autodesktop}\CraftDeck"; Filename: "{app}\CraftDeck\craftdeck.exe"; WorkingDir: "{app}\CraftDeck"; Tasks: desktopicon

[Registry]
; File types, for this person only (HKA is HKEY_CURRENT_USER here). Each app opens the file it is given.
; SketchDeck: .sketchdeck (new files) and .lumen (files saved by older versions)
Root: HKA; Subkey: "Software\Classes\.sketchdeck"; ValueType: string; ValueName: ""; ValueData: "SketchDeck.Design"; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.sketchdeck\OpenWithProgids"; ValueType: string; ValueName: "SketchDeck.Design"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.lumen"; ValueType: string; ValueName: ""; ValueData: "SketchDeck.Design"; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.lumen\OpenWithProgids"; ValueType: string; ValueName: "SketchDeck.Design"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\SketchDeck.Design"; ValueType: string; ValueName: ""; ValueData: "SketchDeck design"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\SketchDeck.Design\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\SketchDeck\lumen.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\SketchDeck.Design\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\SketchDeck\lumen.exe"" ""%1"""; Tasks: fileassoc
; FrameDeck: .framedeck (new projects) and .fcproj (projects saved by older versions)
Root: HKA; Subkey: "Software\Classes\.framedeck"; ValueType: string; ValueName: ""; ValueData: "FrameDeck.Project"; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.framedeck\OpenWithProgids"; ValueType: string; ValueName: "FrameDeck.Project"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.fcproj"; ValueType: string; ValueName: ""; ValueData: "FrameDeck.Project"; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.fcproj\OpenWithProgids"; ValueType: string; ValueName: "FrameDeck.Project"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\FrameDeck.Project"; ValueType: string; ValueName: ""; ValueData: "FrameDeck project"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\FrameDeck.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\FrameDeck\videokit.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\FrameDeck.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\FrameDeck\videokit.exe"" ""%1"""; Tasks: fileassoc
; MotionDeck: .motiondeck (new projects), and .ecproj and its XML copy .ecprojx (saved by older
; versions). New XML copies are plain .xml, which is left to whatever opens .xml.
Root: HKA; Subkey: "Software\Classes\.motiondeck"; ValueType: string; ValueName: ""; ValueData: "MotionDeck.Project"; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.motiondeck\OpenWithProgids"; ValueType: string; ValueName: "MotionDeck.Project"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.ecproj"; ValueType: string; ValueName: ""; ValueData: "MotionDeck.Project"; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.ecproj\OpenWithProgids"; ValueType: string; ValueName: "MotionDeck.Project"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.ecprojx"; ValueType: string; ValueName: ""; ValueData: "MotionDeck.Project"; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.ecprojx\OpenWithProgids"; ValueType: string; ValueName: "MotionDeck.Project"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\MotionDeck.Project"; ValueType: string; ValueName: ""; ValueData: "MotionDeck project"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\MotionDeck.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\MotionDeck\motionkit.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\MotionDeck.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\MotionDeck\motionkit.exe"" ""%1"""; Tasks: fileassoc

[Run]
Filename: "{app}\CraftDeck\craftdeck.exe"; Description: "Open CraftDeck"; WorkingDir: "{app}\CraftDeck"; Flags: nowait postinstall skipifsilent
; An update CraftDeck started (silent, /RESTARTCRAFTDECK): CraftDeck closed for it, so it opens again.
Filename: "{app}\CraftDeck\craftdeck.exe"; WorkingDir: "{app}\CraftDeck"; Flags: nowait skipifnotsilent; Check: RestartCraftDeck

[UninstallDelete]
; What SketchDeck itself leaves beside the program (update leftovers, the AI connection).
; Settings in %APPDATA% stay, and so does everything the person made.
Type: filesandordirs; Name: "{app}\SketchDeck\.lumen-update"
Type: filesandordirs; Name: "{app}\SketchDeck\ai"
Type: files; Name: "{app}\SketchDeck\.lumen.exe.old"
Type: files; Name: "{app}\SketchDeck\.lumen-update.log"
Type: files; Name: "{app}\SketchDeck\.lumen-update-result.txt"

[Code]
// An old updater may pass its folder in Windows' long form (/DIR="\\?\D:\...", "\\?\UNC\..."),
// which the folder check refuses ("?"). The usual form instead, before the folder is checked.
function PlainDir(Dir: String): String;
begin
  Result := Dir;
  if Copy(Result, 1, 8) = '\\?\UNC\' then
    Result := '\\' + Copy(Result, 9, Length(Result))
  else if Copy(Result, 1, 4) = '\\?\' then
    Result := Copy(Result, 5, Length(Result));
end;

procedure InitializeWizard;
begin
  WizardForm.DirEdit.Text := PlainDir(WizardForm.DirEdit.Text);
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpSelectDir then
    WizardForm.DirEdit.Text := PlainDir(WizardForm.DirEdit.Text);
end;

// /RESTARTCRAFTDECK on the command line: CraftDeck's own update, which opens CraftDeck again after.
function RestartCraftDeck: Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), '/RESTARTCRAFTDECK') = 0 then
      Result := True;
end;

// Text for a single-quoted PowerShell string.
function PsQuoted(S: String): String;
begin
  Result := S;
  StringChangeEx(Result, '''', '''''', True);
  Result := '''' + Result + '''';
end;

// A silent update (run by CraftDeck, which has closed): wait until nothing runs from the
// install folder any more, so every file can be replaced. The helpers (tunnel, -cli agents,
// CraftDeck's AI connection after 10 s) are closed; the apps get up to a minute, then
// CloseApplications closes what is left. SketchDeck's AI runtime and this installer are left out.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
  Script: String;
begin
  Result := '';
  if not WizardSilent then
    Exit;
  Script := '$d = ' + PsQuoted(AddBackslash(ExpandConstant('{app}'))) + '; ' +
    '$self = ' + PsQuoted(ExpandConstant('{srcexe}')) + '; ' +
    'for ($i = 0; $i -lt 60; $i++) { ' +
    '$p = @(Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($d, [StringComparison]::OrdinalIgnoreCase) ' +
    '-and -not $_.Path.StartsWith($d + ''SketchDeck\ai\'', [StringComparison]::OrdinalIgnoreCase) ' +
    '-and -not $_.Path.StartsWith($d + ''SketchDeck\.lumen-update\'', [StringComparison]::OrdinalIgnoreCase) ' +
    '-and -not [string]::Equals($_.Path, $self, [StringComparison]::OrdinalIgnoreCase) }); ' +
    'if ($p.Count -eq 0) { break }; ' +
    '$p | Where-Object { $_.ProcessName -in @(''cloudflared'', ''videokit-cli'', ''motionkit-cli'') -or ($i -ge 10 -and $_.ProcessName -eq ''craftdeck'') } | Stop-Process -Force -ErrorAction SilentlyContinue; ' +
    'Start-Sleep -Seconds 1 }; Start-Sleep -Seconds 1';
  Exec('powershell.exe', '-NoProfile -NonInteractive -WindowStyle Hidden -Command "' + Script + '"', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

#ifndef NoOldSketchDeckRemoval
// SketchDeck 1.x had its own installer (lumen.iss, this AppId). Once CraftDeck is installed, that
// copy is uninstalled silently: it removes only its program files and shortcuts. The person's
// files and settings (%APPDATA%\Lumen) stay, and the new SketchDeck uses the same settings.
const
  OldSketchDeckKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{7C3F2A9E-4B1D-4E8A-9C55-2F6D8B1A0E47}_is1';

function SameFolder(A, B: String): Boolean;
begin
  Result := CompareText(AddBackslash(PlainDir(A)), AddBackslash(PlainDir(B))) = 0;
end;

procedure RemoveOldSketchDeck;
var
  Uninstaller, OldDir: String;
  Code: Integer;
begin
  if not RegQueryStringValue(HKCU, OldSketchDeckKey, 'UninstallString', Uninstaller) then
    Exit;
  Uninstaller := RemoveQuotes(Uninstaller);
  if not RegQueryStringValue(HKCU, OldSketchDeckKey, 'InstallLocation', OldDir) or (OldDir = '') then
    OldDir := ExtractFilePath(Uninstaller);
  if SameFolder(OldDir, ExpandConstant('{app}\SketchDeck')) then
  begin
    // The old copy was in the very folder the new SketchDeck now uses: its uninstaller would
    // delete the new files. Only its Settings > Apps entry and uninstaller go.
    Log('The old SketchDeck was in ' + OldDir + ', now the new SketchDeck: removing only its entry');
    DeleteFile(AddBackslash(OldDir) + 'unins000.exe');
    DeleteFile(AddBackslash(OldDir) + 'unins000.dat');
    RegDeleteKeyIncludingSubkeys(HKCU, OldSketchDeckKey);
    Exit;
  end;
  if not FileExists(Uninstaller) then
  begin
    Log('The old SketchDeck''s uninstaller is gone (' + Uninstaller + '): removing its entry');
    RegDeleteKeyIncludingSubkeys(HKCU, OldSketchDeckKey);
    Exit;
  end;
  Log('Removing the old SketchDeck: ' + Uninstaller);
  if Exec(Uninstaller, '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART', '', SW_HIDE, ewWaitUntilTerminated, Code) then
    Log('The old SketchDeck''s uninstaller finished with code ' + IntToStr(Code))
  else
    Log('The old SketchDeck''s uninstaller didn''t start: ' + SysErrorMessage(Code));
  // It removed its Start menu shortcut, which has the same name as the new one: put that back.
  if not FileExists(ExpandConstant('{#StartMenu}\SketchDeck.lnk')) then
    CreateShellLink(ExpandConstant('{#StartMenu}\SketchDeck.lnk'), 'SketchDeck', ExpandConstant('{app}\SketchDeck\lumen.exe'),
      '', ExpandConstant('{app}\SketchDeck'), '', 0, SW_SHOWNORMAL);
end;
#endif

procedure CurStepChanged(CurStep: TSetupStep);
#ifndef NoAI
var
  Found: TFindRec;
  Ai: String;
#endif
begin
  if CurStep <> ssPostInstall then
    Exit;
#ifndef NoAI
  // SketchDeck's AI runtimes of earlier versions go once no AI app runs them (Windows won't
  // delete a running node.exe).
  Ai := ExpandConstant('{app}\SketchDeck\ai\');
  if FindFirst(Ai + 'runtime-*', Found) then
  try
    repeat
      if CompareText(Found.Name, '{#Runtime}') <> 0 then
        if (not FileExists(Ai + Found.Name + '\node.exe')) or DeleteFile(Ai + Found.Name + '\node.exe') then
          DelTree(Ai + Found.Name, True, True, True);
    until not FindNext(Found);
  finally
    FindClose(Found);
  end;
#endif
#ifndef NoOldSketchDeckRemoval
  RemoveOldSketchDeck;
#endif
end;

// The outermost folder of Dir that doesn't exist yet; '' when Dir exists.
function FirstMissingDir(Dir: String): String;
begin
  Result := '';
  Dir := RemoveBackslashUnlessRoot(Dir);
  while (Dir <> '') and not DirExists(Dir) do
  begin
    Result := Dir;
    if ExtractFileDir(Dir) = Dir then
      Break;
    Dir := ExtractFileDir(Dir);
  end;
end;

// CraftDeck must be able to write to its own folder to update the apps. Folders made for the
// check are removed again, so Setup makes them itself and the uninstaller removes them.
function NextButtonClick(CurPageID: Integer): Boolean;
var
  Probe, Missing, Dir: String;
begin
  Result := True;
  if CurPageID = wpSelectDir then
  begin
    Missing := FirstMissingDir(WizardDirValue);
    if Missing <> '' then
      if not ForceDirectories(WizardDirValue) then
      begin
        MsgBox('CraftDeck can''t be installed in this folder: you don''t have permission to write there.' #13#10 #13#10 'Choose a folder of your own, for example D:\CraftDeck.', mbError, MB_OK);
        Result := False;
        Exit;
      end;
    Probe := AddBackslash(WizardDirValue) + '.craftdeck-write-test';
    if SaveStringToFile(Probe, 'x', False) then
      DeleteFile(Probe)
    else
    begin
      MsgBox('CraftDeck can''t be installed in this folder: you don''t have permission to write there, and CraftDeck needs to update its apps.' #13#10 #13#10 'Choose a folder of your own, for example D:\CraftDeck.', mbError, MB_OK);
      Result := False;
    end;
    // From the chosen folder up to the first one made here; RemoveDir only removes empty folders.
    if Missing <> '' then
    begin
      Dir := RemoveBackslashUnlessRoot(WizardDirValue);
      while (Length(Dir) >= Length(Missing)) and RemoveDir(Dir) do
        Dir := ExtractFileDir(Dir);
      Log('Folder check: ' + Missing + ' removed again: ' + IntToStr(Ord(not DirExists(Missing))));
    end;
  end;
end;
