#define MyAppName "Aether"
#define MyAppVersion "2.0.0"
#define MyAppPublisher "iDominiqe"
#define MyAppURL "https://github.com/iDominiqe/aether-torrent"
#define MyAppExeName "aether-torrent.exe"

[Setup]
AppId={{8D6B9E17-4A2B-4E12-A9C4-281F0B5F7A10}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=Aether-Setup-{#MyAppVersion}-x64
SetupIconFile=aether.ico
UninstallDisplayIcon={app}\aether.ico
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ChangesAssociations=yes

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "assoc_torrent"; Description: "Разрешить Aether открывать .torrent файлы (ассоциация файлов и «Открыть с помощью»)"; GroupDescription: "Разрешения и интеграция с Windows:"
Name: "assoc_magnet"; Description: "Разрешить Aether открывать ссылки magnet: из браузеров"; GroupDescription: "Разрешения и интеграция с Windows:"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "stage\aether-torrent.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "stage\WebView2Loader.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "aether.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\aether.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\aether.ico"; Tasks: desktopicon

[Registry]
; Default Apps & OpenWithProgids permissions for Windows 10/11
Root: HKA; Subkey: "Software\Aether\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Aether"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Aether\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Aether — быстрый BitTorrent-клиент для Windows"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Aether\Capabilities\FileAssociations"; ValueType: string; ValueName: ".torrent"; ValueData: "AetherTorrent.File"; Flags: uninsdeletevalue; Tasks: assoc_torrent
Root: HKA; Subkey: "Software\Aether\Capabilities\URLAssociations"; ValueType: string; ValueName: "magnet"; ValueData: "AetherTorrent.Magnet"; Flags: uninsdeletevalue; Tasks: assoc_magnet
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Aether"; ValueData: "Software\Aether\Capabilities"; Flags: uninsdeletevalue

; .torrent file association + "Open with" menu registration
Root: HKA; Subkey: "Software\Classes\.torrent"; ValueType: string; ValueName: ""; ValueData: "AetherTorrent.File"; Flags: uninsdeletevalue; Tasks: assoc_torrent
Root: HKA; Subkey: "Software\Classes\.torrent"; ValueType: string; ValueName: "Content Type"; ValueData: "application/x-bittorrent"; Flags: uninsdeletevalue; Tasks: assoc_torrent
Root: HKA; Subkey: "Software\Classes\.torrent\OpenWithProgids"; ValueType: string; ValueName: "AetherTorrent.File"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assoc_torrent
Root: HKA; Subkey: "Software\Classes\AetherTorrent.File"; ValueType: string; ValueName: ""; ValueData: "BitTorrent Metadata File"; Flags: uninsdeletekey; Tasks: assoc_torrent
Root: HKA; Subkey: "Software\Classes\AetherTorrent.File\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\aether.ico"",0"; Tasks: assoc_torrent
Root: HKA; Subkey: "Software\Classes\AetherTorrent.File\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: assoc_torrent

; magnet: URI protocol handler
Root: HKA; Subkey: "Software\Classes\magnet"; ValueType: string; ValueName: ""; ValueData: "URL:Magnet Link"; Flags: uninsdeletekey; Tasks: assoc_magnet
Root: HKA; Subkey: "Software\Classes\magnet"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""; Tasks: assoc_magnet
Root: HKA; Subkey: "Software\Classes\magnet\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\aether.ico"",0"; Tasks: assoc_magnet
Root: HKA; Subkey: "Software\Classes\magnet\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: assoc_magnet
Root: HKA; Subkey: "Software\Classes\AetherTorrent.Magnet"; ValueType: string; ValueName: ""; ValueData: "URL:Magnet Link"; Flags: uninsdeletekey; Tasks: assoc_magnet
Root: HKA; Subkey: "Software\Classes\AetherTorrent.Magnet"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""; Tasks: assoc_magnet
Root: HKA; Subkey: "Software\Classes\AetherTorrent.Magnet\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\aether.ico"",0"; Tasks: assoc_magnet
Root: HKA; Subkey: "Software\Classes\AetherTorrent.Magnet\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: assoc_magnet

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
