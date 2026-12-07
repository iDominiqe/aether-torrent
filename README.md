<div align="center">

<img src="docs/assets/hero-banner.png" alt="Aether BitTorrent Client for Windows" width="100%" />

<br />
<br />

[![Latest Release](https://img.shields.io/github/v/release/iDominiqe/aether-torrent?style=for-the-badge&color=38bdf8&labelColor=0b1126)](https://github.com/iDominiqe/aether-torrent/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/iDominiqe/aether-torrent/total?style=for-the-badge&color=8b5cf6&labelColor=0b1126)](https://github.com/iDominiqe/aether-torrent/releases)
[![Platform](https://img.shields.io/badge/Windows-10%20%2F%2011%20x86%20%26%20x64-0ea5e9?style=for-the-badge&logo=windows&logoColor=white&labelColor=0b1126)](https://github.com/iDominiqe/aether-torrent/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-librqbit%209.1-f97316?style=for-the-badge&logo=rust&logoColor=white&labelColor=0b1126)](Cargo.toml)
[![Languages](https://img.shields.io/badge/Languages-EN%20%C2%B7%20RU%20%C2%B7%20FR%20%C2%B7%20DE%20%C2%B7%20ES%20%C2%B7%20UK-10b981?style=for-the-badge&labelColor=0b1126)](#installer--multilingual-support)
[![License](https://img.shields.io/badge/License-MIT-6366f1?style=for-the-badge&labelColor=0b1126)](LICENSE)

<h3>Cosmic Glassmorphic BitTorrent Client for Windows (x86 &amp; x64) — Fast, Native &amp; Effortlessly Fluid</h3>

**[Download Aether v3.3.0 Installer](https://github.com/iDominiqe/aether-torrent/releases/latest)** · **[English](#key-features)** · **[Русский](#-краткое-описание-ru)** · **[Français](#-présentation-fr)**

</div>

---

## Visual Showcase

<table>
  <tr>
    <td align="center" width="52%">
      <img src="docs/assets/app-preview.png" alt="Aether Main Window" width="100%" />
      <br />
      <sub><b>Main Workspace</b> — 60 FPS telemetry, Gaming Mode, System Tray &amp; Mica Glass</sub>
    </td>
    <td align="center" width="48%">
      <img src="docs/assets/installer-preview.png" alt="Aether Cosmic Glass 6-Language Installer" width="100%" />
      <br />
      <sub><b>Cosmic Glass Setup (v3.3.0)</b> — Universal <code>x86 + x64</code>, <code>EN | RU | FR | DE | ES | UK</code> &amp; runtime auto-check</sub>
    </td>
  </tr>
</table>

---

## Key Features

| Area | Highlights |
| :--- | :--- |
| **Async Rust Engine** | Powered by **`librqbit` v9.1.0** + Tokio: DHT, PEX, LSD, uTP + TCP Dual-Stack, UPnP port forwarding, `.torrent` files & `magnet:` links. |
| **Watch Hub & Cinema Player** | TMDB / Cinemeta catalog with trailers, cast filmographies, collections, Torrentio + JacRed + AniLiberty + Lampac sources, and built-in **FFmpeg + GPU (NVENC/QSV/AMF) + HLS.js** player for MKV, HEVC 10-bit, AC3/DTS, multi-audio switching, embedded/OpenSubtitles, bookmarks & release calendar. |
| **RAM Streaming & Auto-Cleanup** | Watch torrents instantly without filling your disk via optional RAM-only TorrServer sidecar or auto-cleaned temporary streams, or start watching active downloads immediately. |
| **IPTV & XMLTV EPG** | Built-in Live TV tab with M3U/M3U8 playlists (presets, URL, local `.m3u`), XMLTV `.xml`/`.xml.gz` EPG guide with progress & catchup archive, CORS proxy, and live FFmpeg remux. |
| **Cosmic Glass & 20 Themes** | Hardware Windows 11 Mica + Windows 10 Acrylic fallback, small-screen DPI auto-sizing, dynamic icons, and 20 curated palettes. |
| **System Tray & Gaming Mode** | Close-to-tray background operation with live speed tooltip, quick pause/resume menu, and one-click low-ping Gaming bandwidth limits. |
| **60 FPS Visualizations** | Live **Data Strings**, **Country Nodes Hub** (offline GeoIP), **Spectral Aurora**, **Harmonic Grid**, and **Timeline Spline** charts. |
| **Zero-CPU Idle Mode** | Adaptive telemetry & polling automatically throttle down when idle or minimized to tray; single WebView2 renderer reduces RAM usage. |
| **Bandwidth Usage Ledger** | Persistent traffic analytics (`Today 24h`, `7 Days`, `30 Days`, `All-Time`) with daily stacked bar charts. |
| **In-App Auto-Updater** | Check for updates directly in **Settings** or **About**, download with live progress, verify **SHA-256** digest, and install seamlessly. |
| **Universal x86 + x64 Setup** | Single-file `Aether-Setup-3.3.0-x86-x64.exe` installs native **64-bit** or **32-bit** builds with live **6-language UI** & **WebView2 / VC++** auto-install. |

---

## 20 Curated Themes

Every theme pairs calibrated progress gradients, custom window/tray icon generation, and atmospheric artwork:

<table>
  <tr>
    <td align="center" width="25%"><img src="ui/theme-art/aurora_drift.webp" width="100%" alt="Aurora Drift" /><br /><sub><b>Aurora Drift</b></sub></td>
    <td align="center" width="25%"><img src="ui/theme-art/orbital_relay.webp" width="100%" alt="Orbital Relay" /><br /><sub><b>Orbital Relay</b></sub></td>
    <td align="center" width="25%"><img src="ui/theme-art/abyssal_sonar.webp" width="100%" alt="Abyssal Sonar" /><br /><sub><b>Abyssal Sonar</b></sub></td>
    <td align="center" width="25%"><img src="ui/theme-art/foxfire_grove.webp" width="100%" alt="Foxfire Grove" /><br /><sub><b>Foxfire Grove</b></sub></td>
  </tr>
  <tr>
    <td align="center" width="25%"><img src="ui/theme-art/midnight_respawn.webp" width="100%" alt="Midnight Respawn" /><br /><sub><b>Midnight Respawn</b></sub></td>
    <td align="center" width="25%"><img src="ui/theme-art/phantom_district.webp" width="100%" alt="Phantom District" /><br /><sub><b>Phantom District</b></sub></td>
    <td align="center" width="25%"><img src="ui/theme-art/night_train.webp" width="100%" alt="Night Train" /><br /><sub><b>Night Train</b></sub></td>
    <td align="center" width="25%"><img src="ui/theme-art/sakura_ink.webp" width="100%" alt="Sakura Ink" /><br /><sub><b>Sakura Ink</b></sub></td>
  </tr>
</table>

<details>
<summary>View all 20 built-in themes</summary>

`Aether Cosmic` · `Aurora Drift` · `Copper Circuit` · `Glacier Glass` · `Yuki Matsuri` · `Midnight Respawn` · `Phantom District` · `Orbital Relay` · `Emberkeep` · `Foxfire Grove` · `Sakura Ink` · `Graphite Studio` · `Manga Noir` · `Abyssal Sonar` · `Night Train` · `New Year (Festive)` · `Nordic Slate Flat` · `Nebula Mocha Flat` · `Solaris Carbon Flat` · `Daylight Minimal Flat`

</details>

---

## Installer & Multilingual Support

The unified **`Aether-Setup-3.3.0-x86-x64.exe`** runs natively on both **32-bit and 64-bit Windows** and ships a custom **Cosmic Glass** installer (`installer/setup-ui` + `installer/setup-sfx`) wrapped cleanly around Inno Setup 6:

- **Native 32-bit (`x86`) & 64-bit (`x64`) Payloads**: Automatically installs the matching native binary (`x86_64-pc-windows-gnu` or `i686-pc-windows-gnu`) and architecture-specific runtimes.
- **6 Built-In Installer Languages**: Switch instantly between **English (`EN`)**, **Русский (`RU`)**, **Français (`FR`)**, **Deutsch (`DE`)**, **Español (`ES`)**, and **Українська (`UK`)** (auto-detected from Windows UI language).
- **Pre-flight Runtime Verification**: Checks **Microsoft Edge WebView2 Runtime** and **Visual C++ 2015–2022 Redistributable** and downloads/installs missing components automatically.
- **Zero-Runtime-Dependency SFX**: Automatically launches the classic 6-language Inno Setup wizard on systems where WebView2 is not yet present, and forwards `/SILENT` / `/AETHERUPDATEPID=` flags directly for in-app auto-updates.

---

## Project Architecture

```text
aether-torrent/
├── src/
│   ├── main.rs            # Single-instance lock, runtime safety check, Tokio entrypoint
│   ├── engine.rs          # librqbit v9.1.0 session, telemetry, speed limiter & bandwidth ledger
│   ├── bandwidth.rs       # Persistent Today / 7d / 30d / All-Time daily byte ledger
│   ├── watch.rs           # TMDB / Cinemeta catalog, Torrentio + JacRed + AniLiberty + Lampac
│   ├── media_engine.rs    # Built-in FFmpeg/FFprobe stream remux, GPU transcode & subtitle sync
│   ├── torrserver.rs      # Managed RAM-only TorrServer sidecar lifecycle
│   ├── iptv.rs            # IPTV M3U playlists, XMLTV EPG matcher, HLS proxy & live TV stream
│   ├── server.rs          # Localhost Axum API + static WebView routes
│   ├── window.rs          # tao + wry window orchestration, DPI clamping & DWM Mica/Acrylic glass
│   ├── tray.rs            # Native Win32 system tray icon & EN/RU/FR context menu
│   ├── themes.rs          # Theme palette & artwork registry
│   ├── icon.rs            # Procedural theme-aware RGBA / HICON / ICO renderer
│   ├── geoip.rs           # Offline IP geolocation & country aggregation
│   ├── config.rs          # Persistent JSON config & safe Windows paths
│   └── updater.rs         # GitHub Releases semver + SHA-256 verified auto-updater
├── ui/
│   ├── index.html         # Main UI, Settings (with Check for Updates), About & Bandwidth View
│   ├── styles.css         # Glassmorphism, layout & animations
│   ├── themes.css         # 20 theme definitions
│   ├── hls.min.js         # Bundled offline HLS.js player library
│   ├── iptv.js            # IPTV channels, favorites & EPG schedule controller
│   └── app.js             # 60 FPS canvas visualizers, Cinema Player, Watch Hub & i18n
├── installer/
│   ├── setup-ui/          # Native Cosmic Glass 6-language installer frontend (tao + wry)
│   ├── setup-sfx/         # Zero-dependency single-EXE SFX & silent update forwarder
│   └── aether-torrent.iss # 6-language Inno Setup 6 payload & Windows associations
├── scripts/
│   └── build-installer.ps1 # End-to-end release + installer packaging script
└── docs/assets/           # Repository showcase visuals
```

---

## Build & Package on Windows

### Prerequisites
- Rust toolchain (`x86_64-pc-windows-gnu`) + MinGW-w64 UCRT (`gcc`)
- [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`ISCC.exe`)

```powershell
# Run unit tests & clippy lints
cargo +stable-x86_64-pc-windows-gnu test --target x86_64-pc-windows-gnu
cargo +stable-x86_64-pc-windows-gnu clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings

# Build Aether + 6-language Cosmic Glass Setup into dist\Aether-Setup-<version>-x86-x64.exe
powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1
```

---

## Краткое описание (RU)

**Aether v3.3.0** — быстрый и стабильный BitTorrent-клиент для **Windows 10 / 11 (32-бит x86 и 64-бит x64)** на Rust (`librqbit` v9.1.0) и WebView2:

- **Раздел «Смотреть» + Встроенный Cinema Player (FFmpeg + HLS)**: каталог фильмов, сериалов и аниме, трейлеры, актёры и франшизы, поиск торрентов (Torrentio + JacRed) и балансеров (AniLiberty / Lampac), воспроизведение любых форматов (MKV, HEVC 10-bit, AC3/DTS) прямо внутри плеера с переключением озвучки и субтитров, просмотр в RAM через TorrServer или сразу во время скачивания.
- **ТВ / IPTV + Телепрограмма (EPG)**: готовые каналы и свои M3U-плейлисты, программа передач XMLTV с прогрессом и архивом, встроенный прокси и потоковый движок без внешних плееров.
- **Универсальный установщик `x86 + x64` (6 языков)**: работает на любых 32- и 64-битных ПК, мгновенно переключает **EN / RU / FR / DE / ES / UK**, корректно закрывает запущенный клиент перед обновлением, проверяет и автоматически доустанавливает **WebView2 Runtime** и **Visual C++ Redistributable**.
- **Стабильность и экономия памяти**: единый профиль WebView2 в `%LOCALAPPDATA%` (без ошибок прав доступа в `Program Files`), авто-адаптация окна под небольшие экраны (1366×768 / высокий DPI), фоллбек стекла для Windows 10 (Acrylic) и нулевая нагрузка на CPU в фоне / трее.
- **Проверка обновлений в Настройках и «О программе»**: проверяйте новые релизы на GitHub, отслеживайте прогресс скачивания и устанавливайте обновления с проверкой SHA-256 прямо из настроек.
- **Системный трей, Игровой режим и 20 тем**: фоновая работа в трее, быстрый лимит скорости для низкого пинга, графики 60 FPS и учёт трафика за 24ч / 7д / 30д / всё время.

---

## Présentation (FR)

**Aether v3.3.0** est un client BitTorrent natif pour **Windows 10 / 11 (x86 & x64)** conçu en Rust (`librqbit` v9.1.0) avec interface WebView2 vitrée :

- **Installateur universel Cosmic Glass (`x86 + x64`)** : 6 langues instantanées (**EN / RU / FR / DE / ES / UK**), fermeture automatique avant mise à jour et vérification de **WebView2 Runtime** et **Visual C++ Redistributable**.
- **Optimisé pour tous les PC** : profil WebView2 dans `%LOCALAPPDATA%`, adaptation automatique aux petits écrans, repli Acrylic sur Windows 10 et consommation CPU quasi nulle en arrière-plan.
- **Mises à jour intégrées dans les Paramètres** : vérifiez, téléchargez et installez les nouvelles versions vérifiées par SHA-256 en un clic.
- **Barre système, Mode Jeu & 20 thèmes** : gestion depuis la barre des tâches, limitation faible latence et statistiques de bande passante persistantes.

---

<div align="center">
  <sub>MIT License · Built with Rust, <code>librqbit</code>, <code>tao</code> &amp; <code>wry</code></sub>
</div>
