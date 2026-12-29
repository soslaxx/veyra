[Setup]
AppId={{57A65C07-2EC0-4C8F-A601-DCA47A8B8452}
AppName=Veyra
AppVersion=0.3.1
DefaultDirName={autopf}\Veyra
DefaultGroupName=Veyra
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\..\assets\veyra.ico
UninstallDisplayIcon={app}\veyra.exe
OutputDir=..\..\dist
OutputBaseFilename=Veyra-Setup-x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=no
RestartApplications=no
LicenseFile=..\..\LICENSE

[Languages]
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Files]
Source: "..\..\dist\Veyra\veyra.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\Veyra\veyra-helper.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\Veyra\veyra-awg.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\Veyra\wintun.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\Veyra\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\..\dist\Veyra\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Veyra"; Filename: "{app}\veyra.exe"
Name: "{group}\Удалить Veyra"; Filename: "{uninstallexe}"
