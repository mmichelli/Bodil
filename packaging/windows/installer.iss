; Installasjonsprogrammet for Windows (Inno Setup). Bygges av CI fra appen i «out»:
;   iscc packaging\windows\installer.iss
; Installerer for brukeren som er logget inn, uten administratorrettigheter. Vinduet
; ekorn-app.exe, hjelpeprogrammet ekorn-tjeneste.exe, terminalprogrammet ekorn.exe og
; assistenttjeneren ekorn-mcp.exe ligger side om side. Vinduet heter ekorn-app.exe, som på
; Linux: Windows skiller ikke Ekorn.exe fra ekorn.exe. Mappa legges i brukerens PATH, så
; ekorn virker i terminalen.
#ifndef Versjon
  #define Versjon "0.2.0"
#endif

[Setup]
AppId={{3F7A0C52-8E1D-4B6A-9C3E-5D2B7A41E0C8}
AppName=Ekorn
AppVersion={#Versjon}
AppPublisher=Ekorn
AppPublisherURL=https://github.com/mmichelli/Ekorn
DefaultDirName={autopf}\Ekorn
DefaultGroupName=Ekorn
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\..\target
OutputBaseFilename=Ekorn-Setup
SetupIconFile=..\icons\ekorn.ico
UninstallDisplayIcon={app}\ekorn-app.exe
UninstallDisplayName=Ekorn
ChangesEnvironment=yes
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
ShowLanguageDialog=auto

[Languages]
Name: "nb"; MessagesFile: "compiler:Languages\Norwegian.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "..\..\out\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\Ekorn"; Filename: "{app}\ekorn-app.exe"
Name: "{autodesktop}\Ekorn"; Filename: "{app}\ekorn-app.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Registry]
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}"; Check: IkkeIPath(ExpandConstant('{app}'))

[Code]
function IkkeIPath(Mappe: string): Boolean;
var
  Sti: string;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Sti) then
  begin
    Result := True;
    exit;
  end;
  Result := Pos(';' + Uppercase(Mappe) + ';', ';' + Uppercase(Sti) + ';') = 0;
end;

procedure CurUninstallStepChanged(Steg: TUninstallStep);
var
  Sti, Mappe: string;
  P: Integer;
begin
  if Steg <> usPostUninstall then exit;
  if not RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Sti) then exit;
  Mappe := ExpandConstant('{app}');
  P := Pos(';' + Uppercase(Mappe), Uppercase(Sti));
  if P > 0 then
  begin
    Delete(Sti, P, Length(Mappe) + 1);
    RegWriteExpandStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Sti);
  end;
end;

[Run]
Filename: "{app}\ekorn-app.exe"; Description: "{cm:LaunchProgram,Ekorn}"; Flags: nowait postinstall skipifsilent
