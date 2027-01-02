; Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
; SPDX-License-Identifier: GPL-3.0-only

; The installer for Windows. `build_package.py --installer` gives it `Version`, `Package`, the folder with the files,
; and `Name`, the one of the installer.

[Setup]
; Never changes: it is how Windows knows that a new version takes the place of the one before.
AppId={{5AC203D1-DEA0-4479-98B0-3BE53B6EA85D}
AppName=Kinetix
AppVersion={#Version}
AppPublisher=Kinetix Hub
AppPublisherURL=https://github.com/kinetix-hub/kinetix-client
VersionInfoVersion={#Version}
; In the folder of the user, so that nobody needs the password of the computer, and a new version can be put there.
PrivilegesRequired=lowest
DefaultDirName={autopf}\Kinetix
DisableProgramGroupPage=yes
DisableWelcomePage=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=icon\kinetix.ico
UninstallDisplayIcon={app}\Kinetix.exe
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputBaseFilename={#Name}
; The copy that keeps the log has no window, and cannot be asked to close. Who installs by hand is told before.
CloseApplications=force
RestartApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[CustomMessages]
en.Kept=These files were changed by you, and the new version has its own. Yours were copied to:
pt.Kept=Estes arquivos foram mudados por você, e a versão nova tem os dela. Os seus foram copiados para:

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[InstallDelete]
; A window that the new version does not have would still be read.
Type: filesandordirs; Name: "{app}\interface"
Type: filesandordirs; Name: "{app}\locales"
#ifexist Package + "\assets\things\catalog-content.json"
Type: filesandordirs; Name: "{app}\assets\things"
#endif

[Files]
Source: "{#Package}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Kinetix"; Filename: "{app}\Kinetix.exe"
Name: "{autodesktop}\Kinetix"; Filename: "{app}\Kinetix.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Kinetix.exe"; Description: "{cm:LaunchProgram,Kinetix}"; Flags: nowait postinstall skipifsilent
; The client that asked for its new version.
Filename: "{app}\Kinetix.exe"; Flags: nowait; Check: WantsToOpen

[Code]
function WantsToOpen: Boolean;
begin
  Result := ExpandConstant('{param:OPEN|0}') = '1';
end;

{ What was installed is in files.sha256. A file that is not as it came was changed by the player, and is copied to the
  folder of the settings before the new version takes its place. }
procedure KeepWhatChanged;
var
  Lines: TArrayOfString;
  Index: Integer;
  Name, From, Folder, Target, Told: String;
begin
  if not LoadStringsFromFile(ExpandConstant('{app}\files.sha256'), Lines) then
    exit;
  Folder := ExpandConstant('{userappdata}\Kinetix\changed-files\') + GetDateTimeString('yyyy-mm-dd-hhnnss', #0, #0);
  for Index := 0 to GetArrayLength(Lines) - 1 do
  begin
    Name := Copy(Lines[Index], 67, MAXINT);
    StringChangeEx(Name, '/', '\', True);
    From := ExpandConstant('{app}\') + Name;
    if (Name <> '') and FileExists(From) and (CompareText(GetSHA256OfFile(From), Copy(Lines[Index], 1, 64)) <> 0) then
    begin
      Target := Folder + '\' + Name;
      if ForceDirectories(ExtractFileDir(Target)) and CopyFile(From, Target, False) then
        Told := Told + #13#10 + Name;
    end;
  end;
  if Told <> '' then
  begin
    Log('kept in ' + Folder + Told);
    if Length(Told) > 800 then
      Told := Copy(Told, 1, 800) + '...';
    SuppressibleMsgBox(CustomMessage('Kept') + #13#10 + Folder + #13#10 + Told, mbInformation, MB_OK, IDOK);
  end;
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step = ssInstall then
    KeepWhatChanged;
end;
