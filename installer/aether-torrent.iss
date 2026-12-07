#define MyAppName "Aether"
#ifndef MyAppVersion
  #define MyAppVersion "3.3.0"
#endif
#ifndef OutputDirPath
  #define OutputDirPath "..\dist"
#endif
#ifndef OutputName
  #define OutputName "Aether-Setup-" + MyAppVersion + "-x86-x64"
#endif
#define HasX86Stage FileExists("stage\x86\aether-torrent.exe")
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
#if HasX86Stage
ArchitecturesAllowed=x86compatible x64compatible
#else
ArchitecturesAllowed=x64compatible
#endif
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputDirPath}
OutputBaseFilename={#OutputName}
SetupIconFile=aether.ico
UninstallDisplayIcon={app}\aether.ico
WizardImageFile=wizard-banner.bmp
WizardSmallImageFile=wizard-small.bmp
WizardImageStretch=yes
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ChangesAssociations=yes
CloseApplications=force
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "ukrainian"; MessagesFile: "compiler:Languages\Ukrainian.isl"

[CustomMessages]
english.UpdateWaitFailed=Aether is still running or could not be checked. Close it and run the installer again.
russian.UpdateWaitFailed=Aether ещё работает или его состояние не удалось проверить. Закройте приложение и запустите установщик снова.
french.UpdateWaitFailed=Aether est toujours ouvert ou son état ne peut pas être vérifié. Fermez l’application puis relancez le programme d’installation.
english.TaskAssocTorrent=Allow Aether to open .torrent files (Windows file association & "Open with")
english.TaskAssocMagnet=Allow Aether to open magnet: links from browsers
english.TaskGroupWindows=Windows permissions & integration:
english.AppDesc=Aether — Fast modern BitTorrent client for Windows
english.PrereqTitle=System Drivers & Runtimes Check
english.PrereqSubtitle=Aether checks essential Windows components so the application opens cleanly on every PC.
english.PrereqIntro=Before installing, verify the target architecture and required Microsoft system components (WebView2 Runtime & Visual C++ Redistributable). Missing components are often why apps fail to launch on fresh Windows systems:
english.ArchLabel=Target Architecture:
english.Arch64Value=Windows x64 (64-bit) — installing native 64-bit Aether binary
english.Arch32Value=Windows x86 (32-bit) — installing native 32-bit Aether binary
english.Wv2Label=Microsoft Edge WebView2 Runtime:
english.VcLabel=Microsoft Visual C++ 2015-2022 Redistributable:
english.StatusOk=[OK] Installed
english.StatusMissing=[MISSING] Required for reliable launch
english.ChkInstallWv2=Download and install Microsoft Edge WebView2 Runtime automatically
english.ChkInstallVc=Download and install Microsoft Visual C++ 2015-2022 Redistributable automatically
english.BtnRecheck=Re-check Status
english.BtnLinks=Open Microsoft Download Page
english.DownloadingTitle=Installing Required System Components
english.DownloadingSub=Downloading and installing Microsoft runtimes. Accept any Windows prompt if asked...
english.DownloadFail=Could not download or complete runtime installation (%1). You can install it manually from Microsoft or retry, then click "Re-check Status".

russian.TaskAssocTorrent=Разрешить Aether открывать .torrent файлы (ассоциация и «Открыть с помощью»)
russian.TaskAssocMagnet=Разрешить Aether открывать ссылки magnet: из браузеров
russian.TaskGroupWindows=Разрешения и интеграция с Windows:
russian.AppDesc=Aether — быстрый современный BitTorrent-клиент для Windows
russian.PrereqTitle=Проверка системных драйверов и компонентов
russian.PrereqSubtitle=Aether проверяет наличие системных библиотек Windows, чтобы программа запускалась на любом ПК.
russian.PrereqIntro=На многих ПК программы не открываются из-за отсутствия Microsoft WebView2 Runtime или библиотек Visual C++. Проверьте статус перед установкой:
russian.ArchLabel=Архитектура системы:
russian.Arch64Value=Windows x64 (64-бит) — будет установлена 64-битная версия Aether
russian.Arch32Value=Windows x86 (32-бит) — будет установлена 32-битная версия Aether
russian.Wv2Label=Microsoft Edge WebView2 Runtime (движок интерфейса):
russian.VcLabel=Microsoft Visual C++ 2015-2022 Redistributable:
russian.StatusOk=[OK] Установлено
russian.StatusMissing=[ОТСУТСТВУЕТ] Требуется для запуска
russian.ChkInstallWv2=Скачать и автоматически установить Microsoft Edge WebView2 Runtime
russian.ChkInstallVc=Скачать и автоматически установить Microsoft Visual C++ 2015-2022 Redistributable
russian.BtnRecheck=Проверить снова
russian.BtnLinks=Страница загрузки Microsoft
english.PrereqNote=Note: Missing components can prevent the application window from opening. You can install them right here or continue anyway.
russian.PrereqNote=Примечание: если нужный компонент отсутствует, окно программы может не открыться. Рекомендуем установить их прямо здесь.
french.PrereqNote=Remarque : des composants manquants peuvent empêcher l'ouverture de l'application. Vous pouvez les installer ici avant de continuer.
russian.DownloadingTitle=Установка системных компонентов
russian.DownloadingSub=Скачивание и установка драйверов Microsoft. Подтвердите запрос системы при необходимости...
russian.DownloadFail=Не удалось автоматически установить системный компонент (%1). Вы можете скачать его с сайта Microsoft или нажать «Проверить снова».

french.TaskAssocTorrent=Autoriser Aether à ouvrir les fichiers .torrent (association & « Ouvrir avec »)
french.TaskAssocMagnet=Autoriser Aether à ouvrir les liens magnet: depuis le navigateur
french.TaskGroupWindows=Autorisations et intégration Windows :
french.AppDesc=Aether — Client BitTorrent rapide et moderne pour Windows
french.PrereqTitle=Vérification des composants système
french.PrereqSubtitle=Aether vérifie les bibliothèques Windows requises afin que l'application démarre sur tous les PC.
french.PrereqIntro=Sur certains PC, les applications ne s'ouvrent pas sans Microsoft WebView2 Runtime ou Visual C++ Redistributable. Vérifiez leur état ci-dessous :
french.ArchLabel=Architecture cible :
french.Arch64Value=Windows x64 (64 bits) — installation de la version native 64 bits
french.Arch32Value=Windows x86 (32 bits) — installation de la version native 32 bits
french.Wv2Label=Microsoft Edge WebView2 Runtime :
french.VcLabel=Microsoft Visual C++ 2015-2022 Redistributable :
french.StatusOk=[OK] Installé
french.StatusMissing=[MANQUANT] Requis pour le lancement
french.ChkInstallWv2=Télécharger et installer Microsoft Edge WebView2 Runtime automatiquement
french.ChkInstallVc=Télécharger et installer Microsoft Visual C++ 2015-2022 Redistributable automatiquement
french.BtnRecheck=Vérifier à nouveau
french.BtnLinks=Page de téléchargement Microsoft
french.DownloadingTitle=Installation des composants requis
french.DownloadingSub=Téléchargement et installation des composants Microsoft en cours...
french.DownloadFail=Échec de l'installation automatique (%1). Vous pouvez l'installer depuis le site Microsoft puis cliquer sur « Vérifier à nouveau ».

german.UpdateWaitFailed=Aether wird noch ausgeführt oder konnte nicht überprüft werden. Schließen Sie die Anwendung und starten Sie das Setup erneut.
german.TaskAssocTorrent=Aether erlauben, .torrent-Dateien zu öffnen (Dateizuordnung & „Öffnen mit“)
german.TaskAssocMagnet=Aether erlauben, magnet:-Links aus Browsern zu öffnen
german.TaskGroupWindows=Windows-Berechtigungen & Integration:
german.AppDesc=Aether — Schneller moderner BitTorrent-Client für Windows
german.PrereqTitle=Prüfung der Systemkomponenten
german.PrereqSubtitle=Aether prüft wichtige Windows-Komponenten, damit die Anwendung auf jedem PC startet.
german.PrereqIntro=Auf manchen Systemen starten Apps ohne Microsoft WebView2 Runtime oder Visual C++ Redistributable nicht. Prüfen Sie den Status vor der Installation:
german.ArchLabel=Zielarchitektur:
german.Arch64Value=Windows x64 (64-Bit) — native 64-Bit-Version von Aether wird installiert
german.Arch32Value=Windows x86 (32-Bit) — native 32-Bit-Version von Aether wird installiert
german.Wv2Label=Microsoft Edge WebView2 Runtime:
german.VcLabel=Microsoft Visual C++ 2015–2022 Redistributable:
german.StatusOk=[OK] Installiert
german.StatusMissing=[FEHLT] Für den Start erforderlich
german.ChkInstallWv2=Microsoft Edge WebView2 Runtime automatisch herunterladen und installieren
german.ChkInstallVc=Microsoft Visual C++ 2015–2022 Redistributable automatisch herunterladen und installieren
german.BtnRecheck=Erneut prüfen
german.BtnLinks=Microsoft-Downloadseite öffnen
german.PrereqNote=Hinweis: Fehlende Komponenten können den Start verhindern. Installieren Sie sie direkt hier oder fahren Sie fort.
german.DownloadingTitle=Systemkomponenten werden installiert
german.DownloadingSub=Microsoft-Laufzeitkomponenten werden heruntergeladen und installiert...
german.DownloadFail=Automatische Installation fehlgeschlagen (%1). Sie können sie manuell von Microsoft installieren und auf „Erneut prüfen“ klicken.

spanish.UpdateWaitFailed=Aether sigue ejecutándose o no se pudo comprobar su estado. Ciérralo y ejecuta el instalador de nuevo.
spanish.TaskAssocTorrent=Permitir que Aether abra archivos .torrent (asociación y «Abrir con»)
spanish.TaskAssocMagnet=Permitir que Aether abra enlaces magnet: desde navegadores
spanish.TaskGroupWindows=Permisos e integración con Windows:
spanish.AppDesc=Aether — Cliente BitTorrent moderno y rápido para Windows
spanish.PrereqTitle=Comprobación de componentes del sistema
spanish.PrereqSubtitle=Aether verifica las bibliotecas esenciales de Windows para garantizar que la aplicación se inicie correctamente.
spanish.PrereqIntro=En algunos equipos las aplicaciones no se abren sin Microsoft WebView2 Runtime o Visual C++ Redistributable. Verifica su estado antes de instalar:
spanish.ArchLabel=Arquitectura de destino:
spanish.Arch64Value=Windows x64 (64 bits) — se instalará la versión nativa de 64 bits de Aether
spanish.Arch32Value=Windows x86 (32 bits) — se instalará la versión nativa de 32 bits de Aether
spanish.Wv2Label=Microsoft Edge WebView2 Runtime:
spanish.VcLabel=Microsoft Visual C++ 2015–2022 Redistributable:
spanish.StatusOk=[OK] Instalado
spanish.StatusMissing=[FALTA] Requerido para iniciar
spanish.ChkInstallWv2=Descargar e instalar Microsoft Edge WebView2 Runtime automáticamente
spanish.ChkInstallVc=Descargar e instalar Microsoft Visual C++ 2015–2022 Redistributable automáticamente
spanish.BtnRecheck=Volver a comprobar
spanish.BtnLinks=Abrir página de descarga de Microsoft
spanish.PrereqNote=Nota: si faltan componentes, la aplicación podría no abrirse. Puedes instalarlos aquí mismo antes de continuar.
spanish.DownloadingTitle=Instalando componentes del sistema
spanish.DownloadingSub=Descargando e instalando componentes de Microsoft. Acepta los avisos del sistema si aparecen...
spanish.DownloadFail=No se pudo completar la instalación automática (%1). Puedes instalarlo manualmente desde Microsoft y pulsar «Volver a comprobar».

ukrainian.UpdateWaitFailed=Aether усе ще працює або не вдалося перевірити його стан. Закрийте програму й запустіть інсталятор знову.
ukrainian.TaskAssocTorrent=Дозволити Aether відкривати файли .torrent (асоціація та «Відкрити за допомогою»)
ukrainian.TaskAssocMagnet=Дозволити Aether відкривати посилання magnet: з браузерів
ukrainian.TaskGroupWindows=Дозволи та інтеграція з Windows:
ukrainian.AppDesc=Aether — швидкий сучасний BitTorrent-клієнт для Windows
ukrainian.PrereqTitle=Перевірка системних компонентів
ukrainian.PrereqSubtitle=Aether перевіряє наявність бібліотек Windows, щоб програма запускалася на будь-якому ПК.
ukrainian.PrereqIntro=На деяких ПК програми не відкриваються без Microsoft WebView2 Runtime або Visual C++ Redistributable. Перевірте стан перед встановленням:
ukrainian.ArchLabel=Архітектура системи:
ukrainian.Arch64Value=Windows x64 (64-біт) — буде встановлено нативну 64-бітну версію Aether
ukrainian.Arch32Value=Windows x86 (32-біт) — буде встановлено нативну 32-бітну версію Aether
ukrainian.Wv2Label=Microsoft Edge WebView2 Runtime:
ukrainian.VcLabel=Microsoft Visual C++ 2015–2022 Redistributable:
ukrainian.StatusOk=[OK] Встановлено
ukrainian.StatusMissing=[ВІДСУТНІЙ] Потрібен для запуску
ukrainian.ChkInstallWv2=Завантажити та автоматично встановити Microsoft Edge WebView2 Runtime
ukrainian.ChkInstallVc=Завантажити та автоматично встановити Microsoft Visual C++ 2015–2022 Redistributable
ukrainian.BtnRecheck=Перевірити знову
ukrainian.BtnLinks=Сторінка завантаження Microsoft
ukrainian.PrereqNote=Примітка: якщо потрібний компонент відсутній, вікно програми може не відкритися. Рекомендуємо встановити їх тут.
ukrainian.DownloadingTitle=Встановлення системних компонентів
ukrainian.DownloadingSub=Завантаження та встановлення компонентів Microsoft. Підтвердіть запит системи за потреби...
ukrainian.DownloadFail=Не вдалося автоматично встановити компонент (%1). Можна завантажити його з сайту Microsoft і натиснути «Перевірити знову».

[Tasks]
Name: "assoc_torrent"; Description: "{cm:TaskAssocTorrent}"; GroupDescription: "{cm:TaskGroupWindows}"
Name: "assoc_magnet"; Description: "{cm:TaskAssocMagnet}"; GroupDescription: "{cm:TaskGroupWindows}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
; 64-bit native binaries
Source: "stage\x64\*"; DestDir: "{app}"; Flags: ignoreversion; Check: Is64BitInstallMode

; 32-bit native binaries
#if HasX86Stage
Source: "stage\x86\*"; DestDir: "{app}"; Flags: ignoreversion; Check: not Is64BitInstallMode
#endif

; Shared resources
Source: "aether.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\aether.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\aether.ico"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Aether\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Aether"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Aether\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "{cm:AppDesc}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Aether\Capabilities\FileAssociations"; ValueType: string; ValueName: ".torrent"; ValueData: "AetherTorrent.File"; Flags: uninsdeletevalue; Tasks: assoc_torrent
Root: HKA; Subkey: "Software\Aether\Capabilities\URLAssociations"; ValueType: string; ValueName: "magnet"; ValueData: "AetherTorrent.Magnet"; Flags: uninsdeletevalue; Tasks: assoc_magnet
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Aether"; ValueData: "Software\Aether\Capabilities"; Flags: uninsdeletevalue

Root: HKA; Subkey: "Software\Classes\.torrent"; ValueType: string; ValueName: ""; ValueData: "AetherTorrent.File"; Flags: uninsdeletevalue; Tasks: assoc_torrent
Root: HKA; Subkey: "Software\Classes\.torrent"; ValueType: string; ValueName: "Content Type"; ValueData: "application/x-bittorrent"; Flags: uninsdeletevalue; Tasks: assoc_torrent
Root: HKA; Subkey: "Software\Classes\.torrent\OpenWithProgids"; ValueType: string; ValueName: "AetherTorrent.File"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assoc_torrent
Root: HKA; Subkey: "Software\Classes\AetherTorrent.File"; ValueType: string; ValueName: ""; ValueData: "BitTorrent Metadata File"; Flags: uninsdeletekey; Tasks: assoc_torrent
Root: HKA; Subkey: "Software\Classes\AetherTorrent.File\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\aether.ico"",0"; Tasks: assoc_torrent
Root: HKA; Subkey: "Software\Classes\AetherTorrent.File\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: assoc_torrent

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
Filename: "{app}\{#MyAppExeName}"; Flags: nowait runasoriginaluser; Check: IsAetherUpdate

[Code]
function OpenProcess(Access: LongWord; InheritHandle: Boolean; ProcessId: LongWord): LongWord;
  external 'OpenProcess@kernel32.dll stdcall';
function WaitForSingleObject(Handle: LongWord; Milliseconds: LongWord): LongWord;
  external 'WaitForSingleObject@kernel32.dll stdcall';
function CloseHandle(Handle: LongWord): Boolean;
  external 'CloseHandle@kernel32.dll stdcall';

var
  PrereqPage: TWizardPage;
  DownloadPage: TDownloadWizardPage;
  LblArchVal, LblWv2Val, LblVcVal, LblNote: TNewStaticText;
  ChkWv2, ChkVc: TNewCheckBox;
  BtnRecheck, BtnMsLinks: TNewButton;
  Wv2Installed, VcInstalled: Boolean;
  Wv2Version, VcVersion: String;

function UpdateProcessId: Integer;
begin
  Result := StrToIntDef(ExpandConstant('{param:AETHERUPDATEPID|0}'), 0);
end;

function IsAetherUpdate: Boolean;
begin
  Result := UpdateProcessId > 0;
end;

function InitializeSetup: Boolean;
var
  Parent: LongWord;
begin
  Result := True;
  if not IsAetherUpdate then
    Exit;

  Parent := OpenProcess($00100000, False, UpdateProcessId);
  if Parent = 0 then
    Result := DLLGetLastError = 87
  else
  begin
    Result := WaitForSingleObject(Parent, 60000) = 0;
    CloseHandle(Parent);
  end;

  if not Result then
    MsgBox(CustomMessage('UpdateWaitFailed'), mbError, MB_OK);
end;

function DetectWebView2(var VerOut: String): Boolean;
var
  V: String;
  SubKey32, SubKey64: String;
begin
  Result := False;
  VerOut := '';
  SubKey32 := 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  SubKey64 := 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';

  if RegQueryStringValue(HKCU, SubKey32, 'pv', V) and (V <> '') and (V <> '0.0.0.0') then
  begin
    VerOut := V;
    Result := True;
    Exit;
  end;

  if IsWin64 then
  begin
    if RegQueryStringValue(HKLM64, SubKey64, 'pv', V) and (V <> '') and (V <> '0.0.0.0') then
    begin
      VerOut := V;
      Result := True;
      Exit;
    end;
    if RegQueryStringValue(HKLM64, SubKey32, 'pv', V) and (V <> '') and (V <> '0.0.0.0') then
    begin
      VerOut := V;
      Result := True;
      Exit;
    end;
  end
  else
  begin
    if RegQueryStringValue(HKLM32, SubKey32, 'pv', V) and (V <> '') and (V <> '0.0.0.0') then
    begin
      VerOut := V;
      Result := True;
      Exit;
    end;
  end;
end;

function DetectVCRedist(var VerOut: String): Boolean;
var
  Installed: Cardinal;
  V: String;
begin
  Result := False;
  VerOut := '';
  Installed := 0;

  if Is64BitInstallMode then
  begin
    if IsWin64 then
    begin
      if RegQueryDWordValue(HKLM64, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64', 'Installed', Installed) and (Installed = 1) then
      begin
        RegQueryStringValue(HKLM64, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64', 'Version', V);
        VerOut := V;
        Result := True;
        Exit;
      end;
      if RegQueryDWordValue(HKLM32, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64', 'Installed', Installed) and (Installed = 1) then
      begin
        RegQueryStringValue(HKLM32, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64', 'Version', V);
        VerOut := V;
        Result := True;
        Exit;
      end;
    end;
    if FileExists(ExpandConstant('{sys}\vcruntime140.dll')) then
    begin
      VerOut := '14.x (x64)';
      Result := True;
    end;
  end
  else
  begin
    if IsWin64 then
    begin
      if RegQueryDWordValue(HKLM32, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x86', 'Installed', Installed) and (Installed = 1) then
      begin
        RegQueryStringValue(HKLM32, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x86', 'Version', V);
        VerOut := V;
        Result := True;
        Exit;
      end;
    end
    else
    begin
      if RegQueryDWordValue(HKLM, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x86', 'Installed', Installed) and (Installed = 1) then
      begin
        RegQueryStringValue(HKLM, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x86', 'Version', V);
        VerOut := V;
        Result := True;
        Exit;
      end;
    end;
    if FileExists(ExpandConstant('{syswow64}\vcruntime140.dll')) or FileExists(ExpandConstant('{sys}\vcruntime140.dll')) then
    begin
      VerOut := '14.x (x86)';
      Result := True;
    end;
  end;
end;

procedure RefreshPrereqStatus;
begin
  if Is64BitInstallMode then
    LblArchVal.Caption := CustomMessage('Arch64Value')
  else
    LblArchVal.Caption := CustomMessage('Arch32Value');

  Wv2Installed := DetectWebView2(Wv2Version);
  if Wv2Installed then
  begin
    LblWv2Val.Caption := CustomMessage('StatusOk') + ' (' + Wv2Version + ')';
    LblWv2Val.Font.Color := $00699605; { Green }
    ChkWv2.Checked := False;
    ChkWv2.Enabled := False;
  end
  else
  begin
    LblWv2Val.Caption := CustomMessage('StatusMissing');
    LblWv2Val.Font.Color := $000B6EE6; { Amber-Orange }
    ChkWv2.Enabled := True;
    ChkWv2.Checked := True;
  end;

  VcInstalled := DetectVCRedist(VcVersion);
  if VcInstalled then
  begin
    if VcVersion <> '' then
      LblVcVal.Caption := CustomMessage('StatusOk') + ' (' + VcVersion + ')'
    else
      LblVcVal.Caption := CustomMessage('StatusOk');
    LblVcVal.Font.Color := $00699605; { Green }
    ChkVc.Checked := False;
    ChkVc.Enabled := False;
  end
  else
  begin
    LblVcVal.Caption := CustomMessage('StatusMissing');
    LblVcVal.Font.Color := $000B6EE6; { Amber-Orange }
    ChkVc.Enabled := True;
    ChkVc.Checked := True;
  end;
end;

procedure OnRecheckClick(Sender: TObject);
begin
  RefreshPrereqStatus;
end;

procedure OnMsLinksClick(Sender: TObject);
var
  ErrCode: Integer;
begin
  if not Wv2Installed then
    ShellExec('open', 'https://developer.microsoft.com/en-us/microsoft-edge/webview2/', '', '', SW_SHOWNORMAL, ewNoWait, ErrCode)
  else
    ShellExec('open', 'https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist', '', '', SW_SHOWNORMAL, ewNoWait, ErrCode);
end;

function OnDownloadProgress(const Url, FileName: String; const Progress, ProgressMax: Int64): Boolean;
begin
  if ProgressMax <> 0 then
    Log(Format('Downloading %s: %d of %d bytes.', [FileName, Progress, ProgressMax]))
  else
    Log(Format('Downloading %s: %d bytes.', [FileName, Progress]));
  Result := True;
end;

procedure CreatePrereqCard(ParentPage: TWizardPage; TopPos: Integer; TitleText: String; var ValueLbl: TNewStaticText);
var
  TitleLbl: TNewStaticText;
begin
  TitleLbl := TNewStaticText.Create(ParentPage);
  TitleLbl.Parent := ParentPage.Surface;
  TitleLbl.Left := ScaleX(0);
  TitleLbl.Top := ScaleY(TopPos);
  TitleLbl.Font.Style := [fsBold];
  TitleLbl.Caption := TitleText;

  ValueLbl := TNewStaticText.Create(ParentPage);
  ValueLbl.Parent := ParentPage.Surface;
  ValueLbl.Left := ScaleX(12);
  ValueLbl.Top := ScaleY(TopPos + 17);
  ValueLbl.Width := ParentPage.SurfaceWidth - ScaleX(12);
  ValueLbl.Caption := '';
end;

procedure InitializeWizard;
var
  IntroLbl: TNewStaticText;
begin
  PrereqPage := CreateCustomPage(wpWelcome, CustomMessage('PrereqTitle'), CustomMessage('PrereqSubtitle'));
  DownloadPage := CreateDownloadPage(CustomMessage('DownloadingTitle'), CustomMessage('DownloadingSub'), @OnDownloadProgress);

  IntroLbl := TNewStaticText.Create(PrereqPage);
  IntroLbl.Parent := PrereqPage.Surface;
  IntroLbl.Left := ScaleX(0);
  IntroLbl.Top := ScaleY(0);
  IntroLbl.Width := PrereqPage.SurfaceWidth;
  IntroLbl.WordWrap := True;
  IntroLbl.Caption := CustomMessage('PrereqIntro');

  CreatePrereqCard(PrereqPage, 46, CustomMessage('ArchLabel'), LblArchVal);
  LblArchVal.Font.Color := $00C97D02; { Cosmic Blue }

  CreatePrereqCard(PrereqPage, 92, CustomMessage('Wv2Label'), LblWv2Val);
  LblWv2Val.Font.Style := [fsBold];

  ChkWv2 := TNewCheckBox.Create(PrereqPage);
  ChkWv2.Parent := PrereqPage.Surface;
  ChkWv2.Left := ScaleX(12);
  ChkWv2.Top := ScaleY(130);
  ChkWv2.Width := PrereqPage.SurfaceWidth - ScaleX(16);
  ChkWv2.Caption := CustomMessage('ChkInstallWv2');

  CreatePrereqCard(PrereqPage, 160, CustomMessage('VcLabel'), LblVcVal);
  LblVcVal.Font.Style := [fsBold];

  ChkVc := TNewCheckBox.Create(PrereqPage);
  ChkVc.Parent := PrereqPage.Surface;
  ChkVc.Left := ScaleX(12);
  ChkVc.Top := ScaleY(198);
  ChkVc.Width := PrereqPage.SurfaceWidth - ScaleX(16);
  ChkVc.Caption := CustomMessage('ChkInstallVc');

  BtnRecheck := TNewButton.Create(PrereqPage);
  BtnRecheck.Parent := PrereqPage.Surface;
  BtnRecheck.Left := ScaleX(0);
  BtnRecheck.Top := ScaleY(232);
  BtnRecheck.Width := ScaleX(148);
  BtnRecheck.Height := ScaleY(26);
  BtnRecheck.Caption := CustomMessage('BtnRecheck');
  BtnRecheck.OnClick := @OnRecheckClick;

  BtnMsLinks := TNewButton.Create(PrereqPage);
  BtnMsLinks.Parent := PrereqPage.Surface;
  BtnMsLinks.Left := ScaleX(158);
  BtnMsLinks.Top := ScaleY(232);
  BtnMsLinks.Width := ScaleX(210);
  BtnMsLinks.Height := ScaleY(26);
  BtnMsLinks.Caption := CustomMessage('BtnLinks');
  BtnMsLinks.OnClick := @OnMsLinksClick;

  LblNote := TNewStaticText.Create(PrereqPage);
  LblNote.Parent := PrereqPage.Surface;
  LblNote.Left := ScaleX(0);
  LblNote.Top := ScaleY(268);
  LblNote.Width := PrereqPage.SurfaceWidth;
  LblNote.WordWrap := True;
  LblNote.Font.Color := $00646464;
  LblNote.Caption := CustomMessage('PrereqNote');

  RefreshPrereqStatus;
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var
  WantWv2, WantVc: Boolean;
  ErrCode: Integer;
  Wv2Exe, VcExe, VcUrl, VcName: String;
begin
  Result := True;
  if (CurPageID = PrereqPage.ID) and not IsAetherUpdate then
  begin
    WantWv2 := ChkWv2.Enabled and ChkWv2.Checked;
    WantVc := ChkVc.Enabled and ChkVc.Checked;

    if WantWv2 or WantVc then
    begin
      DownloadPage.Clear;
      if WantWv2 then
        DownloadPage.Add('https://go.microsoft.com/fwlink/p/?LinkId=2124703', 'MicrosoftEdgeWebview2Setup.exe', '');
      if WantVc then
      begin
        if Is64BitInstallMode then
        begin
          VcUrl := 'https://aka.ms/vs/17/release/vc_redist.x64.exe';
          VcName := 'vc_redist.x64.exe';
        end
        else
        begin
          VcUrl := 'https://aka.ms/vs/17/release/vc_redist.x86.exe';
          VcName := 'vc_redist.x86.exe';
        end;
        DownloadPage.Add(VcUrl, VcName, '');
      end;

      DownloadPage.Show;
      try
        try
          DownloadPage.Download;
          if WantWv2 then
          begin
            Wv2Exe := ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe');
            if FileExists(Wv2Exe) then
              ShellExec('open', Wv2Exe, '/silent /install', '', SW_SHOWNORMAL, ewWaitUntilTerminated, ErrCode);
          end;
          if WantVc then
          begin
            VcExe := ExpandConstant('{tmp}\' + VcName);
            if FileExists(VcExe) then
              ShellExec('open', VcExe, '/install /passive /norestart', '', SW_SHOWNORMAL, ewWaitUntilTerminated, ErrCode);
          end;
        except
          if DownloadPage.AbortedByUser then
            Log('Runtime download aborted by user.')
          else
            MsgBox(FmtMessage(CustomMessage('DownloadFail'), [GetExceptionMessage]), mbError, MB_OK);
        end;
      finally
        DownloadPage.Hide;
      end;
      RefreshPrereqStatus;
    end;
  end;
end;
