; This Source Code Form is subject to the terms of the Mozilla Public
; License, v. 2.0. If a copy of the MPL was not distributed with this
; file, You can obtain one at https://mozilla.org/MPL/2.0/.

[Setup]
AppId=Zehin
AppName=Zehin
AppVersion={#AppVersion}
VersionInfoProductName=Zehin
VersionInfoProductTextVersion={#AppVersion}
VersionInfoTextVersion={#AppVersion}
AppPublisher=Ravan Hajizada
AppPublisherURL=https://github.com/hajizadaravan/zehin
AppUpdatesURL=https://github.com/hajizadaravan/zehin/releases
DefaultDirName={localappdata}\Programs\Zehin
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
DisableWelcomePage=no
DisableDirPage=yes
UsePreviousAppDir=yes
CloseApplications=no
RestartApplications=no
OutputDir=..\..\build
OutputBaseFilename=zehin-windows-x86_64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile=artwork\zehin.ico
WizardImageFile=artwork\wizard.bmp
WizardSmallImageFile=artwork\small.bmp
UninstallDisplayIcon={app}\zehin.exe

#if Pos("-alpha", AppVersion) > 0
[Messages]
WelcomeLabel1=Welcome to Zehin Alpha
WelcomeLabel2=This is a test version of Zehin. Keep a backup of your notes while you try it.%n%nSetup will install Zehin {#AppVersion} for your Windows account.
#endif

[Files]
Source: "..\..\build\package\*"; DestDir: "{app}\{#AppVersion}"; Flags: ignoreversion recursesubdirs
Source: "..\..\build\zehin-launcher.exe"; DestDir: "{app}"; DestName: "zehin.exe"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Zehin"; Filename: "{app}\zehin.exe"; AppUserModelID: "Hajizada.Zehin"

[Registry]
Root: HKCU; Subkey: "Software\Zehin\Installer"; ValueType: string; ValueName: "Executable"; ValueData: "{app}\{#AppVersion}\zehin.exe"; Flags: uninsdeletevalue uninsdeletekeyifempty

[Run]
Filename: "{app}\zehin.exe"; Description: "Open Zehin"; Flags: postinstall nowait skipifsilent

[UninstallDelete]
Type: dirifempty; Name: "{app}"

[Code]
var
  Before: String;

function InitializeSetup: Boolean;
var
  Executable: String;
begin
  if RegQueryStringValue(HKCU, 'Software\Zehin\Installer', 'Executable', Executable) and FileExists(Executable) then
    Before := ExtractFileName(ExtractFileDir(Executable));
  Result := True;
end;

procedure InitializeWizard;
begin
  if Before = '' then
    Exit;
  if Before = '{#AppVersion}' then
  begin
    WizardForm.WelcomeLabel1.Caption := 'Repair Zehin';
    WizardForm.WelcomeLabel2.Caption := 'Zehin {#AppVersion} is already installed. Setup will install it again.';
  end
  else
  begin
    WizardForm.WelcomeLabel1.Caption := 'Update Zehin';
    WizardForm.WelcomeLabel2.Caption := 'Setup will replace Zehin ' + Before + ' with {#AppVersion}.';
  end;
  WizardForm.WelcomeLabel2.Caption := WizardForm.WelcomeLabel2.Caption + #13#10#13#10 +
    'Your notes and settings stay as they are. If Zehin is open, Setup saves your writing and closes it.';
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = wpReady) and (Before <> '');
end;

procedure CurPageChanged(PageID: Integer);
begin
  if Before = '' then
    Exit;
  if PageID = wpWelcome then
  begin
    if Before = '{#AppVersion}' then
      WizardForm.NextButton.Caption := 'Repair'
    else
      WizardForm.NextButton.Caption := 'Update';
  end;
  if PageID = wpFinished then
  begin
    WizardForm.FinishedHeadingLabel.Caption := 'Zehin is up to date';
    WizardForm.FinishedLabel.Caption := 'Zehin {#AppVersion} is installed.';
  end;
end;

function IsOpen: Boolean;
var
  Code: Integer;
begin
  Result := Exec(ExpandConstant('{cmd}'), '/C tasklist /FI "IMAGENAME eq zehin.exe" /FI "USERNAME eq %USERNAME%" /NH | find /I "zehin.exe"',
    '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
end;

// Asks every window to close, the way its close button does. Zehin saves first.
function CloseZehin: Boolean;
var
  Code, Tries: Integer;
begin
  Result := not IsOpen;
  if Result then
    Exit;
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM zehin.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  for Tries := 1 to 20 do
  begin
    Sleep(500);
    Result := not IsOpen;
    if Result then
      Exit;
  end;
end;

// An update from inside Zehin leaves the windows open. It says so with this flag.
function KeepsWindows: Boolean;
begin
  Result := Pos('/NOCLOSEAPPLICATIONS', Uppercase(GetCmdTail)) > 0;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  // Nested, because every part of a condition is carried out here.
  if not KeepsWindows then
    if not CloseZehin then
      Result := 'Zehin is still open and may need an answer from you. Close its window, then try again.';
end;

// Someone may have put notes next to the program. Only a folder that holds
// nothing but what the new version holds too is Setup's to remove.
function HoldsOnlyZehin(const Folder: String): Boolean;
var
  Found: TFindRec;
  Here: String;
begin
  Result := True;
  if FindFirst(Folder + '\*', Found) then
  try
    repeat
      Here := ExpandConstant('{app}\{#AppVersion}\') + Found.Name;
      if not (FileExists(Here) or DirExists(Here)) then
        Result := False;
    until not FindNext(Found);
  finally
    FindClose(Found);
  end;
end;

// Windows does not delete a program that runs, so an open version stays complete.
procedure RemoveOtherVersions;
var
  Found: TFindRec;
  Folder: String;
begin
  if FindFirst(ExpandConstant('{app}\*'), Found) then
  try
    repeat
      // Version folders begin with a digit. This also passes over "." and "..",
      // which are this folder and the one around it.
      if (Found.Attributes and FILE_ATTRIBUTE_DIRECTORY <> 0) and (Found.Name <> '{#AppVersion}')
        and (Pos(Copy(Found.Name, 1, 1), '0123456789') > 0) then
      begin
        Folder := ExpandConstant('{app}\') + Found.Name;
        if HoldsOnlyZehin(Folder) then
        begin
          if FileExists(Folder + '\zehin.exe') then
            DeleteFile(Folder + '\zehin.exe');
          if not FileExists(Folder + '\zehin.exe') then
            DelTree(Folder, True, True, True);
        end;
      end;
    until not FindNext(Found);
  finally
    FindClose(Found);
  end;
end;

// A shortcut that someone pinned or copied may point to the version it was made
// from. It becomes a copy of the one in the Start menu, which always opens the
// installed version.
procedure RenewShortcuts(const Folder: String);
var
  Found: TFindRec;
  Shell, Link: Variant;
  Target: String;
begin
  try
    Shell := CreateOleObject('WScript.Shell');
    if FindFirst(Folder + '\*.lnk', Found) then
    try
      repeat
        Link := Shell.CreateShortcut(Folder + '\' + Found.Name);
        Target := Link.TargetPath;
        Target := Lowercase(Target);
        if (Pos(Lowercase(ExpandConstant('{app}\')), Target) = 1) and (ExtractFileName(Target) = 'zehin.exe')
          and (Target <> Lowercase(ExpandConstant('{app}\zehin.exe'))) then
          CopyFile(ExpandConstant('{userprograms}\Zehin.lnk'), Folder + '\' + Found.Name, False);
      until not FindNext(Found);
    finally
      FindClose(Found);
    end;
  except
    Log('Shortcuts stay as they are: ' + GetExceptionMessage);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    RenewShortcuts(ExpandConstant('{userappdata}\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar'));
    RenewShortcuts(ExpandConstant('{userdesktop}'));
    RemoveOtherVersions;
  end;
end;

function InitializeUninstall: Boolean;
begin
  Result := CloseZehin;
  if not Result then
    SuppressibleMsgBox('Zehin is still open. Close its window, then try again.', mbError, MB_OK, IDOK);
end;
