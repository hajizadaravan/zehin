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
UninstallDisplayIcon={app}\{#AppVersion}\zehin.exe

#if Pos("-alpha", AppVersion) > 0
[Messages]
WelcomeLabel1=Welcome to Zehin Alpha
WelcomeLabel2=This is a test version of Zehin. Keep a backup of your notes while you try it.%n%nSetup will install Zehin {#AppVersion} for your Windows account.
#endif

[Files]
Source: "..\..\build\package\*"; DestDir: "{app}\{#AppVersion}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{userprograms}\Zehin"; Filename: "{app}\{#AppVersion}\zehin.exe"

[Registry]
Root: HKCU; Subkey: "Software\Zehin\Installer"; ValueType: string; ValueName: "Executable"; ValueData: "{app}\{#AppVersion}\zehin.exe"; Flags: uninsdeletevalue uninsdeletekeyifempty

[Run]
Filename: "{app}\{#AppVersion}\zehin.exe"; Description: "Open Zehin"; Flags: postinstall nowait skipifsilent
