# Aether v3.0.0 — Modern BitTorrent Client for Windows (x86 & x64)

**Aether** (*«эфир, через который идут сигналы»*) is a lightweight, high-throughput BitTorrent client for **Windows (32-bit x86 & 64-bit x64)** built with a **Rust + `librqbit`** async engine and a fluid 60 FPS glassmorphic desktop UI rendered via **Edge WebView2 (`tao` + `wry`)**.

---

## Key Features (v3.0.0)

- **Multi-Language Interface (`EN` / `RU` / `FR`)**: English as primary language, with instant live switching between **English**, **Русский**, and **Français** across the main window, desktop HUD widgets, native Windows system tray menu, and installer.
- **Bandwidth Usage Analytics**: Persistent cumulative traffic ledger (`bandwidth.json`) tracking **Today (24h)**, **This Week (7d)**, **This Month (30d)**, and **All-Time** downloaded & uploaded bytes with an interactive 7D/30D daily bar chart.
- **Dynamic Island & 4 Switchable HUD Widgets**:
  - **Dynamic Island** (`island`) — top-center cosmic pill HUD that expands smoothly on hover with live down/up speeds, equalizer indicator, and progress.
  - **Corner Card** (`corner_card`) — compact floating bottom-right glass card.
  - **Cyber Bar** (`cyber_bar`) — slim speed telemetry strip.
  - **Floating Orb** (`orb`) — circular orbital progress medallion.
- **60 FPS Transfer Visualizations & Node Hub Graph**: Smooth spline speed waveforms with download/upload color gradients, Sankey peer/country flow view, GeoIP country + IP breakdown, and an interactive PC-center Peer Node Hub star graph.
- **Dual Architecture Support (Windows x86 & x64) + Runtime Pre-check**:
  - Unified **`Aether-Setup-3.0.0-x86-x64.exe`** automatically installs native `x64` (`x86_64-pc-windows-gnu`) or `x86` (`i686-pc-windows-gnu`) binaries.
  - Interactive installer prerequisites page checks **Microsoft Edge WebView2 Runtime** and **Microsoft Visual C++ 2015–2022 Redistributable**, explains missing components, and supports one-click automatic download & installation.
  - Startup safety dialog notifies the user if required Windows runtimes are missing.
- **Background Tray Mode, Gaming Speed Limiter & Themes**: Close-to-tray background operation, Windows `.torrent` / `magnet:` associations, manual & Gaming bandwidth limits, and 6 Flat/Cosmic/New Year themes with live dynamically generated tray/window icons.

---

## Core Engine Choice (`librqbit` v9.1.0)

- **High-performance async I/O** (`tokio`) supporting DHT, PEX, LSD, uTP, UPnP port forwarding, HTTP/UDP trackers, magnet links, and `.torrent` metadata files.
- **Single-binary static reliability** in Rust with strict `#![deny(clippy::unwrap_used, clippy::expect_used)]` error handling across runtime user flows.
- **Apache-2.0** permissive license.

---

## Project Architecture

```text
aether-torrent/
├── src/
│   ├── main.rs        # Single-instance activation, missing-runtime Win32 dialog, entrypoint
│   ├── engine.rs      # librqbit v9.1.0 session, telemetry loop, speed limiter, bandwidth tracking
│   ├── bandwidth.rs   # Persistent Today / 7d / 30d / All-Time daily byte ledger
│   ├── server.rs      # Localhost Axum API + static UI / widget routes
│   ├── window.rs      # tao + wry multi-window orchestration, Dynamic Island geometry, Win32 DWM styling
│   ├── tray.rs        # 32/64-bit native Win32 system tray icon, EN/RU/FR context menu & balloons
│   ├── icon.rs        # Procedural cosmic & theme-aware RGBA/HICON/ICO/BMP asset renderer
│   ├── geoip.rs       # Offline IP geolocation & country aggregation
│   ├── config.rs      # Persistent JSON configuration & safe path defaults
│   ├── models.rs      # Shared API & telemetry DTOs
│   └── updater.rs     # GitHub Releases semver update checker
├── ui/
│   ├── index.html     # Main desktop UI + Bandwidth Usage view + Settings
│   ├── widget.html    # Dynamic Island + Corner Card + Cyber Bar + Orb HUD
│   ├── styles.css     # Themes, glassmorphism & responsive layout
│   └── app.js         # 60 FPS canvas animations, EN/RU/FR i18n, WebSocket/polling telemetry
└── installer/
    └── aether-torrent.iss  # Dual x86/x64 Inno Setup 6 interactive installer
```

---

## Build on Windows

### Prerequisites
- Rust toolchain (`x86_64-pc-windows-gnu` and `i686-pc-windows-gnu`)
- MinGW-w64 UCRT (`mingw64` for x64, `mingw32` i686 for x86)
- Inno Setup 6 (`ISCC.exe`) for building the unified installer

```powershell
# Run unit tests & clippy lints
cargo test
cargo clippy --all-targets -- -D warnings

# Build 64-bit release
cargo build --release --target x86_64-pc-windows-gnu

# Build 32-bit release (with 32-bit MinGW-w64 in PATH)
cargo build --release --target i686-pc-windows-gnu

# Export .ico and installer wizard BMPs, then build unified setup
cargo test export_installer_assets -- --ignored
& "C:\Users\qrin1x\AppData\Local\Programs\Inno Setup 6\ISCC.exe" "installer\aether-torrent.iss"
```

### Publishing an update

Set the release version in `Cargo.toml` and refresh `Cargo.lock`. Stage each
release executable and its matching `WebView2Loader.dll` under
`installer/stage/x64` and `installer/stage/x86`. Pass that same version to
ISCC with `/DMyAppVersion=<version>`, then publish the resulting
`Aether-Setup-<version>-x86-x64.exe` in the stable GitHub release tagged
`v<version>`. Aether requires the SHA-256 digest that GitHub generates for
the uploaded asset. Users on a build with the updater can install from
**About** while older builds can download the new installer from the release.

---

## Краткое описание (RU)

**Aether v3.0.0** — быстрый BitTorrent-клиент для **Windows (32-бит x86 и 64-бит x64)** на базе Rust (`librqbit` v9.1.0) и WebView2:

- **Три языка интерфейса**: английский (по умолчанию), русский и французский — во всём приложении, виджетах, системном трее и установщике.
- **Bandwidth Usage**: учёт скачанного и отданного трафика за **День (24ч)**, **Неделю (7д)**, **Месяц (30д)** и **Всё время** с графиком по дням.
- **Dynamic Island и 4 режима виджета**: верхняя динамическая «пилюля» (Dynamic Island), раскрывающаяся при наведении, карточка в углу, полоса скорости и орбитальная сфера.
- **Интерактивный установщик `x86 + x64`**: проверяет наличие **Microsoft Edge WebView2 Runtime** и **Visual C++ 2015–2022 Redistributable** до установки и умеет автоматически скачивать и устанавливать недостающие системные компоненты.

## Limitations

- Built primarily for **Windows 10 / Windows 11 (x86 & x64)** (relies on Edge WebView2 Runtime and Win32 tray/DWM APIs).
- Country detection uses compact built-in IPv4/IPv6 prefix heuristics offline rather than a full external GeoLite2 database.
