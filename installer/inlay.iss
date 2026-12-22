; Build: ISCC /DVersion=1.2.3 installer\inlay.iss (after `cargo build --release`).
#ifndef Version
  #error Pass /DVersion=x.y.z
#endif

[Setup]
AppId={{6E0B4C1D-3B7A-4E55-9D0B-1A7C2F9B8E41}
AppName=Inlay
AppVersion={#Version}
AppPublisher=Vaelit (NekoPoint)
AppPublisherURL=https://github.com/NekoPoint/inlay
DefaultDirName={autopf}\Inlay
; "Above the Start menu" only works from Program Files.
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
AppMutex=Local\OverlayInput.SingleInstance
SetupIconFile=..\assets\windows\app.ico
UninstallDisplayIcon={app}\inlay.exe
OutputDir=..\target\installer
OutputBaseFilename=inlay-v{#Version}-setup
WizardStyle=modern
; The HKCU entry below is the app's own autostart value, removed on uninstall.
UsedUserAreasWarning=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[CustomMessages]
en.OverStart=Draw cursor effects above the Start menu and search (adds a certificate made on this PC to Windows' trusted list)
ru.OverStart=Рисовать эффекты курсора поверх меню «Пуск» и поиска (добавит в доверенные Windows сертификат, созданный на этом ПК)
en.OverStartFailed=Could not sign Inlay, so it was installed without drawing above the Start menu.
ru.OverStartFailed=Не удалось подписать Inlay, поэтому он установлен без показа поверх меню «Пуск».

[Tasks]
Name: "desktop"; Description: "{cm:CreateDesktopIcon}"
Name: "overstart"; Description: "{cm:OverStart}"; Flags: unchecked

[Files]
Source: "..\target\release\inlay.exe"; DestDir: "{app}"; Flags: ignoreversion
; Never patched or signed: the app window runs from it, see WINDOW_EXE.
Source: "..\target\release\inlay.exe"; DestDir: "{app}"; DestName: "inlay-window.exe"; Flags: ignoreversion
Source: "uiaccess.ps1"; DestDir: "{app}"; Flags: ignoreversion
; Tells inlay.exe to keep its data in %APPDATA%\Inlay.
Source: "installed.marker"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE-MIT"; DestDir: "{app}"
Source: "..\LICENSE-VPSL"; DestDir: "{app}"
Source: "..\THIRD_PARTY_LICENSES.html"; DestDir: "{app}"; Flags: skipifsourcedoesntexist

[Icons]
Name: "{autoprograms}\Inlay"; Filename: "{app}\inlay.exe"
Name: "{autodesktop}\Inlay"; Filename: "{app}\inlay.exe"; Tasks: desktop

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Inlay"; Flags: dontcreatekey uninsdeletevalue

[Run]
; shellexec: a UIAccess program can't be started with CreateProcess.
Filename: "{app}\inlay.exe"; Description: "{cm:LaunchProgram,Inlay}"; Flags: postinstall nowait skipifsilent shellexec runasoriginaluser

[Code]
function UiAccess(Mode: String): Boolean;
var
  Code: Integer;
begin
  Result := Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    '-NoProfile -ExecutionPolicy Bypass -File "' + ExpandConstant('{app}\uiaccess.ps1') + '" ' + Mode,
    '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep <> ssPostInstall then
    exit;
  if WizardIsTaskSelected('overstart') then
  begin
    if not UiAccess('enable') then
      SuppressibleMsgBox(CustomMessage('OverStartFailed'), mbError, MB_OK, IDOK);
  end
  else
    { An upgrade may have had it: drop the certificate. }
    UiAccess('disable');
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    UiAccess('disable');
end;
