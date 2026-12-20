; Installasjonsprogrammet for Windows (Inno Setup). Bygges av CI fra appen i «out»:
;   iscc packaging\windows\installer.iss
; Installerer for brukeren som er logget inn, uten administratorrettigheter. Ekorn.exe,
; hjelpeprogrammet ekorn-tjeneste.exe, terminalprogrammet ekorn.exe og assistenttjeneren
; ekorn-mcp.exe ligger side om side.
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
UninstallDisplayIcon={app}\Ekorn.exe
UninstallDisplayName=Ekorn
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
Name: "{autoprograms}\Ekorn"; Filename: "{app}\Ekorn.exe"
Name: "{autodesktop}\Ekorn"; Filename: "{app}\Ekorn.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Run]
Filename: "{app}\Ekorn.exe"; Description: "{cm:LaunchProgram,Ekorn}"; Flags: nowait postinstall skipifsilent
