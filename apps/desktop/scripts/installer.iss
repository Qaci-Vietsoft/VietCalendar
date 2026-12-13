[Setup]
AppId=VietCalendar
AppName=VietCalendar
AppVersion={#MyVersion}
DefaultDirName={localappdata}\Programs\VietCalendar
DefaultGroupName=VietCalendar
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\..\dist
OutputBaseFilename=VietCalendar-windows-x64
UninstallDisplayIcon={app}\vietcalendar-desktop.exe

[Files]
Source: "..\..\..\target\release\vietcalendar-desktop.exe"; DestDir: "{app}"
Source: "..\assets\fonts\OFL-be-vietnam-pro.txt"; DestDir: "{app}"
Source: "..\LICENSE"; DestDir: "{app}"

[Icons]
Name: "{autoprograms}\VietCalendar"; Filename: "{app}\vietcalendar-desktop.exe"
