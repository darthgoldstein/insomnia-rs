; One installer for both processors: it holds the x86-64 and the ARM64 program and installs the one that fits.
; Build with Inno Setup 6.3 or later:
;   ISCC /DVersion=1.0.0 /DX64=<folder with rustomnia.exe> /DArm64=<folder> /DOut=<folder> rustomnia.iss

[Setup]
AppId={{7E2B9C4A-3D1F-4B8E-9A60-5C2D8F1B4E73}
AppName=rustomnia
AppVersion={#Version}
AppVerName=rustomnia {#Version}
AppPublisher=rustomnia contributors
AppPublisherURL=https://github.com/darthgoldstein/insomnia-rs
DefaultDirName={autopf}\rustomnia
DisableProgramGroupPage=yes
; Installs for the current user, with no administrator prompt.
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible or arm64
ArchitecturesInstallIn64BitMode=x64compatible or arm64
OutputDir={#Out}
OutputBaseFilename=rustomnia-{#Version}-windows-setup
SetupIconFile=..\..\assets\icon\rustomnia.ico
UninstallDisplayIcon={app}\rustomnia.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#X64}\rustomnia.exe"; DestDir: "{app}"; Flags: ignoreversion; Check: not IsArm64
Source: "{#Arm64}\rustomnia.exe"; DestDir: "{app}"; Flags: ignoreversion solidbreak; Check: IsArm64
Source: "..\..\LICENSE-APACHE"; DestDir: "{app}"
Source: "..\..\LICENSE-MIT"; DestDir: "{app}"
Source: "..\..\NOTICE"; DestDir: "{app}"
Source: "..\..\THIRD_PARTY_LICENSES.md"; DestDir: "{app}"

[Icons]
Name: "{autoprograms}\rustomnia"; Filename: "{app}\rustomnia.exe"
Name: "{autodesktop}\rustomnia"; Filename: "{app}\rustomnia.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\rustomnia.exe"; Description: "{cm:LaunchProgram,rustomnia}"; Flags: nowait postinstall skipifsilent
