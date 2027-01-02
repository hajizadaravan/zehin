; This Source Code Form is subject to the terms of the Mozilla Public
; License, v. 2.0. If a copy of the MPL was not distributed with this
; file, You can obtain one at https://mozilla.org/MPL/2.0/.

; The name people see, 0.1 for 0.1.2701.93-alpha. The whole number stands beside it.
#define Rest Copy(AppVersion, Pos(".", AppVersion) + 1)
#define ShortName Copy(AppVersion, 1, Pos(".", AppVersion) + Pos(".", Rest) - 1)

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
UsePreviousTasks=no
ShowLanguageDialog=no
UsePreviousLanguage=no
LanguageDetectionMethod=uilanguage
ChangesAssociations=yes
; Two at once would remove files of each other.
SetupMutex=ZehinSetup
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

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "az"; MessagesFile: "Azerbaijani.isl"

[Messages]
en.SelectTasksLabel2=Choose how you want to open Zehin.
az.SelectTasksLabel2=Zehin-i necə açmaq istədiyinizi seçin.
#if Pos("-alpha", AppVersion) > 0
en.WelcomeLabel1=Welcome to Zehin {#ShortName} Alpha
az.WelcomeLabel1=Zehin {#ShortName} Alpha-ya xoş gəlmisiniz
en.WelcomeLabel2=This is a test version of Zehin. Keep a backup of your notes while you try it.%n%nSetup will install version {#AppVersion} for your Windows account.
az.WelcomeLabel2=Bu, Zehin-in sınaq versiyasıdır. Sınaq müddətində qeydlərinizin ehtiyat nüsxəsini saxlayın.%n%n{#AppVersion} versiyası yalnız sizin Windows hesabınız üçün quraşdırılacaq.
#endif

[CustomMessages]
en.DesktopIcon=Create a Zehin icon on the desktop
az.DesktopIcon=İş masasına Zehin nişanı əlavə et
en.FolderMenu=Add “Open in Zehin” to the right-click menu for folders
az.FolderMenu=Qovluqların sağ klik menyusuna “Zehin-də aç” əlavə et
en.FolderMenuMore=Add “Open in Zehin” to the right-click menu for folders (under “Show more options”)
az.FolderMenuMore=Qovluqların sağ klik menyusuna “Zehin-də aç” əlavə et (əlavə seçimlərin içində)
en.OpenFolder=Open in Zehin
az.OpenFolder=Zehin-də aç
en.OpenZehin=Open Zehin
az.OpenZehin=Zehin-i aç
en.RepairTitle=Repair Zehin
az.RepairTitle=Zehin-i bərpa et
en.RepairText=Zehin {#AppVersion} is already installed. Setup will install it again.
az.RepairText=Zehin {#AppVersion} artıq quraşdırılıb. Bu versiya yenidən quraşdırılacaq.
en.RepairButton=Repair
az.RepairButton=Bərpa et
en.UpdateTitle=Update Zehin
az.UpdateTitle=Zehin-i yenilə
en.UpdateText=Setup will replace Zehin %1 with {#AppVersion}.
az.UpdateText=Zehin %1 əvəzinə {#AppVersion} quraşdırılacaq.
en.UpdateButton=Update
az.UpdateButton=Yenilə
en.KeepNotes=Your notes and settings stay as they are. If Zehin is open, Setup saves your writing and closes it.
az.KeepNotes=Qeydləriniz və ayarlarınız olduğu kimi qalacaq. Zehin açıqdırsa, yazdıqlarınız saxlanacaq və proqram bağlanacaq.
#define HasNews (AppVersion == "0.1.2701.77-alpha")
#if HasNews
en.WhatsNew=What’s new%n• Search in all notes, with results while you type.%n• See which notes link to the open one, and open the note of today with one key.
az.WhatsNew=Yeniliklər%n• Bütün qeydlərdə axtarış: nəticələr yazdıqca görünür.%n• Açıq qeydə hansı qeydlərin keçid verdiyini görün, günün qeydini bir düymə ilə açın.
#endif
en.UpToDate=Zehin is up to date
az.UpToDate=Zehin-in son versiyası quraşdırılıb
en.Installed=Zehin {#AppVersion} is installed.
az.Installed=Zehin {#AppVersion} quraşdırıldı.
en.CloseForSetup=Zehin is still open and may need an answer from you. Close its window, then try again.
az.CloseForSetup=Zehin hələ açıqdır və cavabınızı gözləyə bilər. Pəncərəni bağlayıb yenidən cəhd edin.
en.CloseForUninstall=Zehin is still open. Close its window, then try again.
az.CloseForUninstall=Zehin hələ açıqdır. Pəncərəni bağlayıb yenidən cəhd edin.

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; Check: SelectDesktopIcon
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; Check: not SelectDesktopIcon; Flags: unchecked
Name: "foldermenu"; Description: "{code:FolderMenuText}"; Check: HasFolderMenu
Name: "foldermenu"; Description: "{code:FolderMenuText}"; Check: not HasFolderMenu; Flags: unchecked

[Files]
Source: "..\..\build\cargo\release\zehin-agent.exe"; DestDir: "{app}\bin"; DestName: "zehin.exe"; Flags: ignoreversion
Source: "..\..\build\package\vcruntime*.dll"; DestDir: "{app}\bin"; Flags: ignoreversion
Source: "..\..\build\package\*"; DestDir: "{app}\{#AppVersion}"; Flags: ignoreversion recursesubdirs
Source: "..\..\build\zehin-launcher.exe"; DestDir: "{app}"; DestName: "zehin.exe"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Zehin"; Filename: "{app}\zehin.exe"; AppUserModelID: "Hajizada.Zehin"
Name: "{userdesktop}\Zehin"; Filename: "{app}\zehin.exe"; AppUserModelID: "Hajizada.Zehin"; Tasks: desktopicon

[InstallDelete]
Type: files; Name: "{userdesktop}\Zehin.lnk"; Tasks: not desktopicon; Check: HasDesktopIcon

#define FolderKey "Software\Classes\Directory\shell\Zehin"
[Registry]
Root: HKCU; Subkey: "{#FolderKey}"; ValueType: string; ValueData: "{cm:OpenFolder}"; Tasks: foldermenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "{#FolderKey}"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\zehin.exe"""; Tasks: foldermenu
Root: HKCU; Subkey: "{#FolderKey}\command"; ValueType: string; ValueData: """{app}\zehin.exe"" ""%1"""; Tasks: foldermenu
Root: HKCU; Subkey: "{#FolderKey}"; Tasks: not foldermenu; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Zehin\Installer"; ValueType: string; ValueName: "Executable"; ValueData: "{app}\{#AppVersion}\zehin.exe"; Flags: uninsdeletevalue uninsdeletekeyifempty

[Run]
Filename: "{app}\zehin.exe"; Description: "{cm:OpenZehin}"; Flags: postinstall nowait skipifsilent

; Agents would otherwise go on calling a program that is gone.
[UninstallRun]
Filename: "{app}\bin\zehin.exe"; Parameters: "setup --remove --apply --agents claude,codex"; RunOnceId: "Agents"; Flags: runhidden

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

// Read the actual choices so a deleted shortcut stays gone on the next update.
function HasDesktopIcon: Boolean;
var
  Shell, Link: Variant;
  Path, Target: String;
begin
  Result := False;
  Path := ExpandConstant('{userdesktop}\Zehin.lnk');
  if not FileExists(Path) then
    Exit;
  try
    Shell := CreateOleObject('WScript.Shell');
    Link := Shell.CreateShortcut(Path);
    Target := Link.TargetPath;
    Result := CompareText(Target, ExpandConstant('{app}\zehin.exe')) = 0;
  except
    Log('Cannot read the desktop shortcut: ' + GetExceptionMessage);
  end;
end;

function SelectDesktopIcon: Boolean;
begin
  if FileExists(ExpandConstant('{userdesktop}\Zehin.lnk')) then
    Result := HasDesktopIcon
  else
    Result := (Before = '') and not WizardSilent;
end;

// Windows 11 keeps entries like this one in the second part of the menu.
function FolderMenuText(Param: String): String;
var
  Windows: TWindowsVersion;
begin
  GetWindowsVersionEx(Windows);
  if Windows.Build >= 22000 then
    Result := CustomMessage('FolderMenuMore')
  else
    Result := CustomMessage('FolderMenu');
end;

function HasFolderMenu: Boolean;
begin
  Result := RegKeyExists(HKCU, '{#FolderKey}\command');
end;

procedure InitializeWizard;
begin
  if Before = '' then
    Exit;
  if Before = '{#AppVersion}' then
  begin
    WizardForm.WelcomeLabel1.Caption := CustomMessage('RepairTitle');
    WizardForm.WelcomeLabel2.Caption := CustomMessage('RepairText');
  end
  else
  begin
    WizardForm.WelcomeLabel1.Caption := CustomMessage('UpdateTitle');
    WizardForm.WelcomeLabel2.Caption := FmtMessage(CustomMessage('UpdateText'), [Before]);
#if HasNews
    WizardForm.WelcomeLabel2.Caption := WizardForm.WelcomeLabel2.Caption + #13#10#13#10 + CustomMessage('WhatsNew');
#endif
  end;
  WizardForm.WelcomeLabel2.Caption := WizardForm.WelcomeLabel2.Caption + #13#10#13#10 +
    CustomMessage('KeepNotes');
  WizardForm.AdjustLabelHeight(WizardForm.WelcomeLabel1);
  WizardForm.WelcomeLabel2.Top := WizardForm.WelcomeLabel1.Top + WizardForm.WelcomeLabel1.Height + ScaleY(8);
  WizardForm.AdjustLabelHeight(WizardForm.WelcomeLabel2);
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = wpReady) and (Before <> '');
end;

procedure CurPageChanged(PageID: Integer);
begin
  if Before = '' then
    Exit;
  if PageID = wpSelectTasks then
  begin
    if Before = '{#AppVersion}' then
      WizardForm.NextButton.Caption := CustomMessage('RepairButton')
    else
      WizardForm.NextButton.Caption := CustomMessage('UpdateButton');
  end;
  if PageID = wpFinished then
  begin
    WizardForm.FinishedHeadingLabel.Caption := CustomMessage('UpToDate');
    WizardForm.FinishedLabel.Caption := CustomMessage('Installed');
    WizardForm.AdjustLabelHeight(WizardForm.FinishedHeadingLabel);
    WizardForm.FinishedLabel.Top := WizardForm.FinishedHeadingLabel.Top + WizardForm.FinishedHeadingLabel.Height + ScaleY(8);
    WizardForm.AdjustLabelHeight(WizardForm.FinishedLabel);
    WizardForm.RunList.Top := WizardForm.FinishedLabel.Top + WizardForm.FinishedLabel.Height + ScaleY(12);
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
      Result := CustomMessage('CloseForSetup');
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
    SuppressibleMsgBox(CustomMessage('CloseForUninstall'), mbError, MB_OK, IDOK);
end;
