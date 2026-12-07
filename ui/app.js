(() => {
  const CHART_COLORS = [
    "#38bdf8", "#34d399", "#a78bfa", "#f472b6",
    "#fbbf24", "#60a5fa", "#fb923c", "#2dd4bf"
  ];
  const SPEED_WINDOW_MS = 18000;
  const ENGINE_SAMPLE_MS = 100;
  const SONAR_PULSE_MS = 1100;

  const PALETTE_PRESETS = {
    cosmic: { dl: ["#a855f7", "#3b82f6", "#22d3ee"], seed: ["#10b981", "#34d399"] },
    warm:   { dl: ["#fb7185", "#a855f7", "#38bdf8"], seed: ["#f59e0b", "#fb7185"] },
    cool:   { dl: ["#3b82f6", "#22d3ee", "#34d399"], seed: ["#2dd4bf", "#38bdf8"] },
    festive:{ dl: ["#ef4444", "#f59e0b", "#10b981"], seed: ["#fbbf24", "#34d399"] },
  };

  const sidebarThemeSelect = document.getElementById("sidebarThemeSelect");
  const settingsThemeSelect = document.getElementById("setTheme");
  for (const [id, { name }] of Object.entries(AetherThemes)) {
    sidebarThemeSelect.add(new Option(name, id));
    settingsThemeSelect.add(new Option(name, id));
  }

  const ambientCanvas = document.getElementById("ambientCanvas");
  const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");
  const festiveSnow = { shape: "snow", color: "#fffaeb", count: 42, speed: 0.048, drift: 0.02 };
  let ambientTheme = null;
  let ambientParticles = [];
  let ambientElapsed = 0;
  const sonar = { scope: null, source: null, addresses: new Set(), points: [], pulse: null };

  const BRAND_SVGS = {
    new_year: `<svg viewBox="0 0 24 24" fill="none"><path d="M12 2.5V21.5M3.8 7.2L20.2 16.8M20.2 7.2L3.8 16.8" stroke="currentColor" stroke-width="1.65" stroke-linecap="round"/><circle cx="12" cy="12" r="2.6" fill="currentColor"/></svg>`,
    flat_nord: `<svg viewBox="0 0 24 24" fill="none"><polygon points="12,3 21,12 12,21 3,12" stroke="currentColor" stroke-width="1.7" fill="none"/><polygon points="12,8 16,12 12,16 8,12" fill="currentColor"/></svg>`,
    flat_solaris: `<svg viewBox="0 0 24 24" fill="none"><circle cx="12" cy="12" r="7.5" stroke="currentColor" stroke-width="1.7"/><circle cx="12" cy="12" r="3.4" fill="currentColor"/></svg>`,
    default: `<svg viewBox="0 0 24 24" fill="none"><ellipse cx="12" cy="12" rx="9" ry="4.2" transform="rotate(-28 12 12)" stroke="currentColor" stroke-width="1.6"/><ellipse cx="12" cy="12" rx="7.2" ry="4.5" transform="rotate(34 12 12)" stroke="currentColor" stroke-opacity="0.55" stroke-width="1.3"/><circle cx="12" cy="12" r="2.4" fill="currentColor"/></svg>`,
  };

  const I18N = {
    en: {
      units: ["B", "KB", "MB", "GB", "TB"],
      per_sec: "/s",
      add_file: "+ File", add_file_tip: "Open .torrent files",
      add_magnet: "+ Magnet", add_magnet_tip: "Add magnet link or URL",
      paste_btn: "Paste", paste_btn_tip: "Paste magnet from clipboard (Ctrl+V)",
      search_placeholder: "Search torrents...",
      gaming_btn: "Gaming", gaming_tip: "Gaming Mode — prioritize low ping and cap speed",
      speed_badge_tip: "Configure speed limits",
      win_min: "Minimize", win_max: "Maximize", win_restore: "Restore", win_close: "Minimize to tray / Exit",
      sec_overview: "OVERVIEW", flt_all: "All", flt_active: "Active", flt_completed: "Completed", flt_paused: "Paused", flt_error: "Errors", nav_watch: "Watch",
      sec_explorer: "EXPLORER", downloads_dir: "Downloads", open_downloads_tip: "Open downloads folder", change_short: "Edit",
      sec_system: "STYLE & SYSTEM", theme_select_tip: "Theme & App Icon",
      thm_cosmic: "✦ Aether Cosmic", thm_newyear: "❄ New Year", thm_nord: "▪ Nordic Flat", thm_mocha: "▪ Mocha Flat", thm_solaris: "▪ Solaris Flat", thm_light: "▪ Daylight Flat",
      transparency: "Transparency", opacity_label: "Density",
      nav_settings: "Settings", nav_about: "About", nav_quit: "Quit", quit_tip: "Completely exit Aether",
      col_name: "NAME", col_progress: "PROGRESS", col_speed: "SPEED", col_size: "SIZE", col_eta: "ETA", col_seeds_peers: "SEEDS / PEERS",
      empty_title: "Aether is idle — no transfers", empty_starting: "Starting BitTorrent session...",
      empty_desc: "Drop a .torrent file directly into this window, add via top bar, or paste a magnet link (Ctrl+V).",
      empty_open_file: "Open .torrent", empty_add_magnet: "Add Magnet",
      tab_speed: "Speed & Visuals", tab_peers: "Countries & IP", tab_bandwidth: "Bandwidth Usage", tab_files: "Files", tab_info: "Details",
      all_torrents_btn: "All Torrents",
      pane_signals: "AETHER SIGNALS", viz_strings: "Strings", viz_nodes: "Nodes", viz_aurora: "Aurora", viz_harmonic: "Waves", viz_spline: "Spline",
      lbl_download_short: "DOWNLOAD ↓", lbl_upload_short: "UPLOAD ↑",
      kpi_header: "DOWNLOAD / UPLOAD PER SEC", kpi_seeds: "Seeds", kpi_ratio: "Ratio", kpi_downloaded: "Downloaded", kpi_uploaded: "Uploaded", kpi_peers_countries: "Peers / Countries", kpi_limit: "Limit", kpi_eta: "Remaining",
      unlimited: "Unlimited", limit_tag: "Capped",
      pane_peer_flows: "PEER TRAFFIC & COUNTRY TOPOLOGY", mode_hub: "Nodes (PC Center)", mode_sankey: "Sankey Flow", mode_ip: "By IP",
      sankey_empty: "No active peer connections yet — country flows animate automatically during downloads or seeding.",
      pane_bw_usage: "BANDWIDTH USAGE ANALYTICS", bw_7d: "7 Days", bw_30d: "30 Days", bw_reset: "Reset Stats",
      bw_today: "Today (24h)", bw_week: "Last 7 Days (Week)", bw_month: "Last 30 Days (Month)", bw_all: "All Time",
      bw_reset_done: "Bandwidth statistics cleared",
      files_select_all: "Select All", files_clear_all: "Unselect All",
      drop_hint: "Drop .torrent file to add to Aether",
      modal_magnet_title: "Add Magnet Link or URL", modal_magnet_label: "Magnet Link, HTTP(S) URL or 40-char InfoHash",
      save_folder: "Save Folder", browse_btn: "Browse...", start_paused: "Add in paused state", cancel_btn: "Cancel", add_btn: "Add",
      modal_delete_title: "Remove Torrent", delete_with_files: "Also delete downloaded files from disk",
      delete_warn: "Warning: files on disk will be permanently deleted.", delete_btn: "Delete",
      modal_settings_title: "Aether Settings", default_download_folder: "Default Download Folder",
      set_sec_appearance: "Language, Theme & Window", set_language: "Language", set_theme: "Theme & App Icon",
      set_glass_density: "Glass Density:", set_glass_chk: "Windows Hardware Glass (DWM Mica / Acrylic)",
      set_tray_chk: "Minimize to System Tray (background mode) on close",
      set_confirm_chk: "Confirm before removing torrents",
      set_sec_visuals: "Speed Visualizer & 3-Stage Progress Palette", set_chart_style: "Chart Style (Left ↓ · Right ↑)",
      opt_viz_strings: "Data Strings (Aether Fibers)", opt_viz_nodes: "Country Nodes (PC / File Hub)", opt_viz_aurora: "Spectral Aurora Plumes", opt_viz_harmonic: "Harmonic Multi-Wave Grid", opt_viz_spline: "Timeline Spline",
      set_palette: "Progress Stages Palette (0→50→100% / Seed)",
      pal_cosmic: "Theme defaults", pal_warm: "Supernova (Coral → Purple → Sky)", pal_cool: "Cryo Stream (Blue → Cyan → Emerald)", pal_festive: "Festive (Ruby → Gold → Emerald)", pal_custom: "Custom Palette...",
      pal_c1: "Start 0%", pal_c2: "Mid 50%", pal_c3: "End 100%", pal_s1: "Seed 1", pal_s2: "Seed 2",
      preview_dl: "Downloading:", preview_seed: "Seeding:",
      set_sec_limits: "Bandwidth Limits & Gaming Mode (Applied Instantly)", set_speed_profile: "Traffic Profile",
      prof_unlimited: "Unlimited (Full Speed)", prof_gaming: "🎮 Gaming Mode (Low Ping Priority)", prof_stream: "💼 Work & Streaming (8 MB/s ↓ / 1 MB/s ↑)", prof_custom: "⚙️ Custom Manual Limits (KB/s)",
      set_gaming_dl: "Gaming Mode: Download (KB/s)", set_gaming_ul: "Gaming Mode: Upload (KB/s)",
      set_custom_dl: "Manual Cap: Download (KB/s, 0 = ∞)", set_custom_ul: "Manual Cap: Upload (KB/s, 0 = ∞)",
      set_sec_network: "BitTorrent Protocols & Network",
      net_utp: "uTP (BEP-29) + TCP Dual-Stack — fast congestion-aware transport",
      net_dht: "DHT (BEP-5) — trackerless distributed peer discovery",
      net_lsd: "LSD (BEP-14) — local area peer discovery",
      net_upnp: "UPnP / NAT automatic port forwarding",
      net_trackers: "Auto-append fallback public bootstrap trackers",
      net_max_peers: "Max Peers per Torrent", net_port: "Listen Port (empty = auto)",
      set_sec_updates: "Updates",
      set_hint: "Language, themes, icons, visualizers, and speed limits apply instantly; port/protocol changes take effect on restart.",
      save_btn: "Save",
      modal_about_title: "About Aether",
      about_desc: "Cosmic native BitTorrent client built in Rust with hardware Windows glass, Gaming Mode, multi-language interface, and real-time bandwidth analytics.",
      about_engine_lbl: "Engine:", about_ui_lbl: "UI Stack:", about_arch_lbl: "Platform:", about_lic_lbl: "License:",
      check_updates_btn: "Check for Updates", checking: "Checking...",
      install_update_btn: "Download and install", open_release_btn: "Open release",
      update_available: "Aether v{version} is available.", update_current: "You have the latest version.",
      update_check_error: "Could not check for updates. Try again later.",
      update_fetching: "Downloading the installer…", update_restarting: "Aether will restart to install the update.",
      update_install_error: "The update could not start. Try again or open the release.",
      st_initializing: "Metadata...", st_downloading: "Downloading", st_seeding: "Seeding", st_paused: "Paused", st_error: "Error",
      eta_done: "Done", eta_paused: "Paused", eta_error: "Error",
      status_engine_err: "Engine Error", status_starting: "Starting session...", status_active: "active", status_trackers: "Trackers active",
      hub_pc: "Your PC", hub_connected: "Connected", hub_waiting: "Idle",
      ctx_resume: "▶  Resume Download", ctx_pause: "⏸  Pause Download", ctx_open: "📄  Open File / Folder", ctx_reveal: "📂  Show in Explorer",
      ctx_peers: "🌍  Countries & Peers", ctx_files: "📁  Torrent Files", ctx_copy_magnet: "📋  Copy Magnet Link", ctx_copy_hash: "📋  Copy InfoHash",
      ctx_del_list: "🗑  Remove from List", ctx_del_files: "✕  Remove with Files...",
      ctx_copy_ipport: "📋  Copy IP:Port", ctx_copy_ip: "📋  Copy IP", ctx_open_file: "📄  Open File", ctx_exclude: "✕  Skip File", ctx_include: "✓  Include File", ctx_copy_path: "📋  Copy Path",
      toast_saved: "Settings saved and applied", toast_save_err: "Failed to save settings", toast_copied_magnet: "Magnet copied", toast_copied_hash: "InfoHash copied", toast_copied_peer: "Peer address copied", toast_copied_ip: "Peer IP copied", toast_copied_path: "Path copied",
      toast_gaming_on: "Gaming Mode ON", toast_gaming_off: "Gaming Mode OFF — limits cleared",
      your_client: "Your Aether", other_countries: "Other Countries",
      connected_lbl: "Connected", countries_lbl: "Countries", peers_lbl: "Peers", peak_lbl: "Peak",
      files_waiting: "Waiting for file list from peers...",
      day_d: "d", hour_h: "h", min_m: "m", sec_s: "s",
    },
    ru: {
      units: ["Б", "КБ", "МБ", "ГБ", "ТБ"],
      per_sec: "/с",
      add_file: "+ Файл", add_file_tip: "Открыть .torrent файлы",
      add_magnet: "+ Magnet", add_magnet_tip: "Добавить magnet-ссылку или URL",
      paste_btn: "Буфер", paste_btn_tip: "Вставить magnet-ссылку из буфера (Ctrl+V)",
      search_placeholder: "Поиск в эфире...",
      gaming_btn: "Игровой", gaming_tip: "Игровой режим — оптимизация пинга и лимит скорости",
      speed_badge_tip: "Настроить ограничение скорости",
      win_min: "Свернуть", win_max: "Развернуть", win_restore: "Восстановить", win_close: "Свернуть в трей / Закрыть",
      sec_overview: "ОБЗОР", flt_all: "Все", flt_active: "Активные", flt_completed: "Завершённые", flt_paused: "На паузе", flt_error: "Ошибки", nav_watch: "Смотреть",
      sec_explorer: "ПРОВОДНИК", downloads_dir: "Загрузки", open_downloads_tip: "Открыть папку загрузок", change_short: "Изм.",
      sec_system: "ОФОРМЛЕНИЕ И СИСТЕМА", theme_select_tip: "Тема и значок приложения",
      thm_cosmic: "✦ Aether Cosmic", thm_newyear: "❄ Новогодняя", thm_nord: "▪ Nordic Flat", thm_mocha: "▪ Mocha Flat", thm_solaris: "▪ Solaris Flat", thm_light: "▪ Daylight Flat",
      transparency: "Прозрачность", opacity_label: "Плотность",
      nav_settings: "Настройки", nav_about: "О программе", nav_quit: "Выход", quit_tip: "Полностью завершить работу Aether",
      col_name: "НАЗВАНИЕ", col_progress: "ПРОГРЕСС", col_speed: "СКОРОСТЬ", col_size: "РАЗМЕР", col_eta: "ОСТАЛОСЬ", col_seeds_peers: "СИДЫ / ПИРЫ",
      empty_title: "Эфир чист — нет загрузок", empty_starting: "Запуск BitTorrent-сессии...",
      empty_desc: "Перетащите .torrent файл прямо в окно, добавьте через панель сверху или вставьте magnet-ссылку (Ctrl+V).",
      empty_open_file: "Открыть .torrent", empty_add_magnet: "Добавить Magnet",
      tab_speed: "Визуализация и скорость", tab_peers: "Страны и IP", tab_bandwidth: "Трафик и история", tab_files: "Файлы", tab_info: "Сведения",
      all_torrents_btn: "Весь эфир",
      pane_signals: "СИГНАЛЫ ЭФИРА", viz_strings: "Нити", viz_nodes: "Узлы", viz_aurora: "Сияние", viz_harmonic: "Волны", viz_spline: "Сплайн",
      lbl_download_short: "СКАЧИВАНИЕ ↓", lbl_upload_short: "РАЗДАЧА ↑",
      kpi_header: "СКАЧИВАНИЕ / РАЗДАЧА В СЕК", kpi_seeds: "Сиды", kpi_ratio: "Рейтинг", kpi_downloaded: "Скачано", kpi_uploaded: "Отдано", kpi_peers_countries: "Пиры / Страны", kpi_limit: "Лимит", kpi_eta: "Осталось",
      unlimited: "Без лимита", limit_tag: "Лимит",
      pane_peer_flows: "ПОТОКИ ТРАФИКА И ТОПОЛОГИЯ СТРАН", mode_hub: "Узлы (ПК в центре)", mode_sankey: "Потоки Sankey", mode_ip: "По IP-адресам",
      sankey_empty: "Нет активных подключений к пирам — диаграмма оживёт автоматически во время загрузки.",
      pane_bw_usage: "СТАТИСТИКА ТРАФИКА (ДЕНЬ · НЕДЕЛЯ · МЕСЯЦ · ВСЁ ВРЕМЯ)", bw_7d: "7 дней", bw_30d: "30 дней", bw_reset: "Сбросить",
      bw_today: "Сегодня (24ч)", bw_week: "За неделю (7 дней)", bw_month: "За месяц (30 дней)", bw_all: "За всё время",
      bw_reset_done: "Статистика трафика сброшена",
      files_select_all: "Выбрать все", files_clear_all: "Снять все",
      drop_hint: "Отпустите .torrent файл для добавления в Aether",
      modal_magnet_title: "Добавить Magnet-ссылку или URL", modal_magnet_label: "Magnet-ссылка, HTTP(S) URL или 40-символьный InfoHash",
      save_folder: "Папка сохранения", browse_btn: "Обзор...", start_paused: "Добавить на паузе", cancel_btn: "Отмена", add_btn: "Добавить",
      modal_delete_title: "Удаление торрента", delete_with_files: "Также удалить скачанные файлы с диска",
      delete_warn: "Внимание: файлы на диске будут удалены безвозвратно.", delete_btn: "Удалить",
      modal_settings_title: "Настройки Aether", default_download_folder: "Папка загрузки по умолчанию",
      set_sec_appearance: "Язык, тема и окно", set_language: "Язык интерфейса", set_theme: "Тема и значок приложения",
      set_glass_density: "Плотность стекла:", set_glass_chk: "Аппаратное стекло Windows (DWM Mica / Acrylic)",
      set_tray_chk: "Сворачивать в трей (фоновая работа) при закрытии окна",
      set_confirm_chk: "Спрашивать подтверждение перед удалением",
      set_sec_visuals: "Визуализация графика и палитра 3 стадий прогресса", set_chart_style: "Стиль визуализации (Слева ↓ · Справа ↑)",
      opt_viz_strings: "Нити эфира (Data Strings)", opt_viz_nodes: "Узлы и страны (ПК / Файл в центре)", opt_viz_aurora: "Спектральное сияние (Aurora)", opt_viz_harmonic: "Гармонические волны", opt_viz_spline: "Временной сплайн",
      set_palette: "Палитра прогресса (0→50→100% / Раздача)",
      pal_cosmic: "Цвета выбранной темы", pal_warm: "Сверхновая (Коралл → Пурпур → Голубой)", pal_cool: "Крио-поток (Синий → Циан → Изумруд)", pal_festive: "Новогодний (Рубин → Золото → Изумруд)", pal_custom: "Своя палитра...",
      pal_c1: "Начало 0%", pal_c2: "Середина 50%", pal_c3: "Финал 100%", pal_s1: "Раздача 1", pal_s2: "Раздача 2",
      preview_dl: "Скачивание:", preview_seed: "Раздача:",
      set_sec_limits: "Ограничение скорости и Игровой режим (применяется сразу)", set_speed_profile: "Профиль трафика",
      prof_unlimited: "Без ограничений (максимальная скорость)", prof_gaming: "🎮 Игровой режим (низкий пинг)", prof_stream: "💼 Работа и стриминг (8 МБ/с ↓ / 1 МБ/с ↑)", prof_custom: "⚙️ Вручную (свои лимиты в КБ/с)",
      set_gaming_dl: "Игровой режим: Скачивание (КБ/с)", set_gaming_ul: "Игровой режим: Отдача (КБ/с)",
      set_custom_dl: "Ручной лимит: Скачивание (КБ/с, 0 = ∞)", set_custom_ul: "Ручной лимит: Отдача (КБ/с, 0 = ∞)",
      set_sec_network: "Протоколы BitTorrent и сеть",
      net_utp: "uTP (BEP-29) + TCP Dual-Stack — быстрый транспорт",
      net_dht: "DHT (BEP-5) — поиск пиров без трекеров",
      net_lsd: "LSD (BEP-14) — локальное обнаружение пиров",
      net_upnp: "UPnP / NAT-проброс входящего порта",
      net_trackers: "Автоподключение резервных трекеров",
      net_max_peers: "Макс. пиров на торрент", net_port: "Порт (пусто = авто)",
      set_sec_updates: "Обновления",
      set_hint: "Язык, темы, значки, графики и лимиты применяются мгновенно; сетевой порт — после перезапуска.",
      save_btn: "Сохранить",
      modal_about_title: "О программе Aether",
      about_desc: "Нативный BitTorrent-клиент на Rust с аппаратным стеклом Windows, игровым режимом, мультиязычным интерфейсом и статистикой трафика.",
      about_engine_lbl: "Ядро:", about_ui_lbl: "Интерфейс:", about_arch_lbl: "Платформа:", about_lic_lbl: "Лицензия:",
      check_updates_btn: "Проверить обновления", checking: "Проверяем...",
      install_update_btn: "Скачать и установить", open_release_btn: "Открыть релиз",
      update_available: "Доступна Aether v{version}.", update_current: "Установлена актуальная версия.",
      update_check_error: "Не удалось проверить обновления. Попробуйте ещё раз позже.",
      update_fetching: "Скачиваем установщик…", update_restarting: "Aether перезапустится для установки.",
      update_install_error: "Не удалось начать обновление. Повторите попытку или откройте релиз.",
      st_initializing: "Метаданные...", st_downloading: "Скачивание", st_seeding: "Раздача", st_paused: "Пауза", st_error: "Ошибка",
      eta_done: "Готово", eta_paused: "Пауза", eta_error: "Ошибка",
      status_engine_err: "Ошибка движка", status_starting: "Запуск сессии...", status_active: "активны", status_trackers: "Трекеры активны",
      hub_pc: "Твой ПК", hub_connected: "Подключён", hub_waiting: "Ожидание",
      ctx_resume: "▶  Возобновить загрузку", ctx_pause: "⏸  Приостановить загрузку", ctx_open: "📄  Открыть файл / папку", ctx_reveal: "📂  Показать в Проводнике",
      ctx_peers: "🌍  Страны и IP пиров", ctx_files: "📁  Файлы торрента", ctx_copy_magnet: "📋  Копировать Magnet", ctx_copy_hash: "📋  Копировать InfoHash",
      ctx_del_list: "🗑  Удалить из списка", ctx_del_files: "✕  Удалить вместе с файлами...",
      ctx_copy_ipport: "📋  Копировать IP:Порт", ctx_copy_ip: "📋  Копировать IP", ctx_open_file: "📄  Открыть файл", ctx_exclude: "✕  Исключить файл", ctx_include: "✓  Включить файл", ctx_copy_path: "📋  Копировать путь",
      toast_saved: "Настройки сохранены и применены", toast_save_err: "Ошибка сохранения настроек", toast_copied_magnet: "Magnet скопирован", toast_copied_hash: "InfoHash скопирован", toast_copied_peer: "Адрес пира скопирован", toast_copied_ip: "IP пира скопирован", toast_copied_path: "Путь скопирован",
      toast_gaming_on: "Игровой режим включён", toast_gaming_off: "Игровой режим выключен — лимиты сняты",
      your_client: "Ваш Aether", other_countries: "Другие страны",
      connected_lbl: "Подключено", countries_lbl: "Стран", peers_lbl: "Пиров", peak_lbl: "Пик",
      files_waiting: "Ожидание списка файлов от пиров...",
      day_d: "д", hour_h: "ч", min_m: "м", sec_s: "с",
    },
    fr: {
      units: ["o", "Ko", "Mo", "Go", "To"],
      per_sec: "/s",
      add_file: "+ Fichier", add_file_tip: "Ouvrir des fichiers .torrent",
      add_magnet: "+ Magnet", add_magnet_tip: "Ajouter un lien magnet ou URL",
      paste_btn: "Coller", paste_btn_tip: "Coller un lien magnet (Ctrl+V)",
      search_placeholder: "Rechercher dans Aether...",
      gaming_btn: "Mode Jeu", gaming_tip: "Mode Jeu — priorité faible latence et limite de débit",
      speed_badge_tip: "Configurer les limites de vitesse",
      win_min: "Réduire", win_max: "Agrandir", win_restore: "Restaurer", win_close: "Réduire dans la zone de notification",
      sec_overview: "APERÇU", flt_all: "Tous", flt_active: "Actifs", flt_completed: "Terminés", flt_paused: "En pause", flt_error: "Erreurs", nav_watch: "Regarder",
      sec_explorer: "EXPLORATEUR", downloads_dir: "Téléchargements", open_downloads_tip: "Ouvrir le dossier", change_short: "Modif.",
      sec_system: "STYLE & SYSTÈME", theme_select_tip: "Thème et icône de l'application",
      thm_cosmic: "✦ Aether Cosmic", thm_newyear: "❄ Nouvel An", thm_nord: "▪ Nordic Flat", thm_mocha: "▪ Mocha Flat", thm_solaris: "▪ Solaris Flat", thm_light: "▪ Daylight Flat",
      transparency: "Transparence", opacity_label: "Opacité",
      nav_settings: "Paramètres", nav_about: "À propos", nav_quit: "Quitter", quit_tip: "Fermer complètement Aether",
      col_name: "NOM", col_progress: "PROGRESSION", col_speed: "VITESSE", col_size: "TAILLE", col_eta: "RESTANT", col_seeds_peers: "SOURCES / PAIRS",
      empty_title: "Aether est prêt — aucun transfert", empty_starting: "Démarrage de la session BitTorrent...",
      empty_desc: "Glissez-déposez un fichier .torrent ici, utilisez la barre supérieure ou collez un lien magnet (Ctrl+V).",
      empty_open_file: "Ouvrir .torrent", empty_add_magnet: "Ajouter Magnet",
      tab_speed: "Vitesse & Visuels", tab_peers: "Pays & IP", tab_bandwidth: "Consommation", tab_files: "Fichiers", tab_info: "Détails",
      all_torrents_btn: "Tous les torrents",
      pane_signals: "SIGNAUX AETHER", viz_strings: "Fils", viz_nodes: "Nœuds", viz_aurora: "Aurore", viz_harmonic: "Ondes", viz_spline: "Courbe",
      lbl_download_short: "TÉLÉCH. ↓", lbl_upload_short: "ENVOI ↑",
      kpi_header: "TÉLÉCHARGEMENT / ENVOI PAR SEC", kpi_seeds: "Sources", kpi_ratio: "Ratio", kpi_downloaded: "Téléchargé", kpi_uploaded: "Envoyé", kpi_peers_countries: "Pairs / Pays", kpi_limit: "Limite", kpi_eta: "Restant",
      unlimited: "Illimité", limit_tag: "Limité",
      pane_peer_flows: "FLUX DES PAIRS & TOPOLOGIE DES PAYS", mode_hub: "Nœuds (PC au centre)", mode_sankey: "Flux Sankey", mode_ip: "Par IP",
      sankey_empty: "Aucune connexion active — les flux s'animeront automatiquement durant le transfert.",
      pane_bw_usage: "HISTORIQUE DE BANDE PASSANTE (JOUR · SEMAINE · MOIS · TOTAL)", bw_7d: "7 jours", bw_30d: "30 jours", bw_reset: "Réinitialiser",
      bw_today: "Aujourd'hui (24h)", bw_week: "7 derniers jours", bw_month: "30 derniers jours", bw_all: "Tout le temps",
      bw_reset_done: "Statistiques réinitialisées",
      files_select_all: "Tout cocher", files_clear_all: "Tout décocher",
      drop_hint: "Déposez le fichier .torrent pour l'ajouter à Aether",
      modal_magnet_title: "Ajouter un lien Magnet ou URL", modal_magnet_label: "Lien Magnet, URL HTTP(S) ou InfoHash (40 hex)",
      save_folder: "Dossier de destination", browse_btn: "Parcourir...", start_paused: "Ajouter en pause", cancel_btn: "Annuler", add_btn: "Ajouter",
      modal_delete_title: "Supprimer le torrent", delete_with_files: "Supprimer aussi les fichiers sur le disque",
      delete_warn: "Attention : les fichiers seront définitivement supprimés.", delete_btn: "Supprimer",
      modal_settings_title: "Paramètres Aether", default_download_folder: "Dossier par défaut",
      set_sec_appearance: "Langue, Thème et Fenêtre", set_language: "Langue", set_theme: "Thème et Icône",
      set_glass_density: "Opacité verre :", set_glass_chk: "Effet verre Windows (DWM Mica / Acrylic)",
      set_tray_chk: "Réduire dans la zone de notification à la fermeture",
      set_confirm_chk: "Confirmer avant de supprimer un torrent",
      set_sec_visuals: "Visualisation & Palette 3 étapes", set_chart_style: "Style graphique (Gauche ↓ · Droite ↑)",
      opt_viz_strings: "Fils de données (Data Strings)", opt_viz_nodes: "Nœuds pays (PC / Fichier)", opt_viz_aurora: "Aurore spectrale", opt_viz_harmonic: "Ondes harmoniques", opt_viz_spline: "Courbe temporelle",
      set_palette: "Palette de progression (0→50→100% / Envoi)",
      pal_cosmic: "Couleurs du thème", pal_warm: "Supernova (Corail → Pourpre → Ciel)", pal_cool: "Cryo (Bleu → Cyan → Émeraude)", pal_festive: "Festif (Rubis → Or → Émeraude)", pal_custom: "Palette personnalisée...",
      pal_c1: "Début 0%", pal_c2: "Milieu 50%", pal_c3: "Fin 100%", pal_s1: "Envoi 1", pal_s2: "Envoi 2",
      preview_dl: "Téléchargement :", preview_seed: "Partage :",
      set_sec_limits: "Limites de débit & Mode Jeu (Instantané)", set_speed_profile: "Profil réseau",
      prof_unlimited: "Illimité (Vitesse maximale)", prof_gaming: "🎮 Mode Jeu (Latence faible)", prof_stream: "💼 Streaming & Travail (8 Mo/s ↓ / 1 Mo/s ↑)", prof_custom: "⚙️ Limites manuelles (Ko/s)",
      set_gaming_dl: "Mode Jeu : Téléchargement (Ko/s)", set_gaming_ul: "Mode Jeu : Envoi (Ko/s)",
      set_custom_dl: "Manuel : Téléchargement (Ko/s, 0 = ∞)", set_custom_ul: "Manuel : Envoi (Ko/s, 0 = ∞)",
      set_sec_network: "Protocoles BitTorrent & Réseau",
      net_utp: "uTP (BEP-29) + TCP Dual-Stack — transport optimisé",
      net_dht: "DHT (BEP-5) — découverte décentralisée",
      net_lsd: "LSD (BEP-14) — découverte réseau local",
      net_upnp: "UPnP / NAT redirection de port automatique",
      net_trackers: "Ajouter des trackers publics de secours",
      net_max_peers: "Max pairs par torrent", net_port: "Port d'écoute (vide = auto)",
      set_sec_updates: "Mises à jour",
      set_hint: "Langue, thèmes, icônes, graphiques et limites s'appliquent instantanément ; le port nécessite un redémarrage.",
      save_btn: "Enregistrer",
      modal_about_title: "À propos d'Aether",
      about_desc: "Client BitTorrent natif en Rust avec transparence Windows, mode Jeu, interface multilingue et statistiques de bande passante.",
      about_engine_lbl: "Moteur :", about_ui_lbl: "Interface :", about_arch_lbl: "Plateforme :", about_lic_lbl: "Licence :",
      check_updates_btn: "Vérifier les mises à jour", checking: "Vérification...",
      install_update_btn: "Télécharger et installer", open_release_btn: "Ouvrir la version",
      update_available: "Aether v{version} est disponible.", update_current: "Vous utilisez la dernière version.",
      update_check_error: "Impossible de vérifier les mises à jour. Réessayez plus tard.",
      update_fetching: "Téléchargement du programme d’installation…", update_restarting: "Aether va redémarrer pour installer la mise à jour.",
      update_install_error: "La mise à jour n’a pas démarré. Réessayez ou ouvrez la version.",
      st_initializing: "Métadonnées...", st_downloading: "Téléchargement", st_seeding: "Partage", st_paused: "Pause", st_error: "Erreur",
      eta_done: "Terminé", eta_paused: "Pause", eta_error: "Erreur",
      status_engine_err: "Erreur moteur", status_starting: "Démarrage...", status_active: "actifs", status_trackers: "Trackers actifs",
      hub_pc: "Votre PC", hub_connected: "Connecté", hub_waiting: "En attente",
      ctx_resume: "▶  Reprendre", ctx_pause: "⏸  Mettre en pause", ctx_open: "📄  Ouvrir fichier / dossier", ctx_reveal: "📂  Afficher dans l'Explorateur",
      ctx_peers: "🌍  Pays et Pairs", ctx_files: "📁  Fichiers", ctx_copy_magnet: "📋  Copier Magnet", ctx_copy_hash: "📋  Copier InfoHash",
      ctx_del_list: "🗑  Retirer de la liste", ctx_del_files: "✕  Supprimer avec les fichiers...",
      ctx_copy_ipport: "📋  Copier IP:Port", ctx_copy_ip: "📋  Copier IP", ctx_open_file: "📄  Ouvrir le fichier", ctx_exclude: "✕  Exclure", ctx_include: "✓  Inclure", ctx_copy_path: "📋  Copier le chemin",
      toast_saved: "Paramètres enregistrés", toast_save_err: "Erreur d'enregistrement", toast_copied_magnet: "Magnet copié", toast_copied_hash: "InfoHash copié", toast_copied_peer: "Adresse copiée", toast_copied_ip: "IP copiée", toast_copied_path: "Chemin copié",
      toast_gaming_on: "Mode Jeu activé", toast_gaming_off: "Mode Jeu désactivé",
      your_client: "Votre Aether", other_countries: "Autres pays",
      connected_lbl: "Connectés", countries_lbl: "Pays", peers_lbl: "Pairs", peak_lbl: "Pic",
      files_waiting: "En attente de la liste des fichiers...",
      day_d: "j", hour_h: "h", min_m: "m", sec_s: "s",
    }
  };

  const state = {
    snapshot: null,
    config: null,
    appMeta: null,
    lang: "en",
    filter: "all",
    search: "",
    selectedId: null,
    activeTab: "speed",
    peerMode: "hub",
    bwDays: 30,
    bwHitboxes: [],
    bwHoverIdx: -1,
    showDown: true,
    showUp: true,
    deleteTarget: null,
    sankeyHitboxes: [],
    sankeyHoverIdx: -1,
  };

  const smooth = {
    globalDownBps: 0,
    globalUpBps: 0,
    downBps: 0,
    upBps: 0,
    downloadedBytes: 0,
    uploadedBytes: 0,
    chartPeak: 64 * 1024,
    timeline: [],
    timelineScopeKey: "",
    lastSamplePush: 0,
    lastFrameMs: performance.now(),
    torrents: new Map(),
    peers: new Map(),
    sankey: new Map(),
  };

  const domCache = {
    torrents: new Map(),
    peers: new Map(),
    files: new Map(),
    infoBuilt: false,
    infoRefs: null,
  };

  function tr(key) {
    const dict = I18N[state.lang] || I18N.en;
    return dict[key] ?? I18N.en[key] ?? key;
  }

  function applyTranslations(lang) {
    state.lang = I18N[lang] ? lang : "en";
    document.documentElement.lang = state.lang;
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const k = el.dataset.i18n;
      const val = tr(k);
      if (val !== undefined) el.textContent = val;
    });
    document.querySelectorAll("[data-i18n-title]").forEach((el) => {
      const val = tr(el.dataset.i18nTitle);
      if (val !== undefined) el.title = val;
    });
    document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => {
      const val = tr(el.dataset.i18nPlaceholder);
      if (val !== undefined) el.placeholder = val;
    });
    if (state.snapshot) renderAll();
  }

  function postIpc(msg) {
    if (window.ipc && typeof window.ipc.postMessage === "function") {
      window.ipc.postMessage(msg);
    }
  }

  async function api(url, method = "GET", body = null) {
    const opts = { method, headers: {} };
    if (body !== null) {
      opts.headers["Content-Type"] = "application/json";
      opts.body = JSON.stringify(body);
    }
    const res = await fetch(url, opts);
    return res.json();
  }

  function setText(el, text) {
    if (!el) return;
    const str = String(text ?? "");
    if (el._cachedText !== str) {
      el._cachedText = str;
      el.textContent = str;
    }
  }

  function setStyleWidth(el, pct) {
    if (!el) return;
    const clamped = Math.max(0, Math.min(100, pct));
    if (el._cachedPct === undefined || Math.abs(el._cachedPct - clamped) >= 0.04) {
      el._cachedPct = clamped;
      el.style.width = `${clamped.toFixed(2)}%`;
    }
  }

  function lerpExp(cur, target, speed, dt) {
    if (!Number.isFinite(cur)) return target;
    const next = cur + (target - cur) * (1 - Math.exp(-speed * dt));
    if (target === 0 && Math.abs(next) < 8) return 0;
    return next;
  }

  const rgbCache = new Map();
  function parseRgbTuple(colorStr) {
    const raw = String(colorStr || "#38bdf8").trim();
    const cached = rgbCache.get(raw);
    if (cached) return cached;
    let res = [56, 189, 248];
    if (raw.startsWith("#")) {
      let hex = raw.slice(1);
      if (hex.length === 3) hex = hex.split("").map((c) => c + c).join("");
      if (hex.length >= 6) {
        const r = parseInt(hex.slice(0, 2), 16);
        const g = parseInt(hex.slice(2, 4), 16);
        const b = parseInt(hex.slice(4, 6), 16);
        if (Number.isFinite(r) && Number.isFinite(g) && Number.isFinite(b)) res = [r, g, b];
      }
    } else {
      const m = raw.match(/rgba?\(\s*(\d+)[\s,]+(\d+)[\s,]+(\d+)/i);
      if (m) res = [Number(m[1]), Number(m[2]), Number(m[3])];
    }
    rgbCache.set(raw, res);
    return res;
  }

  function colorWithAlpha(colorStr, alpha) {
    const [r, g, b] = parseRgbTuple(colorStr);
    return `rgba(${r}, ${g}, ${b}, ${Math.max(0, Math.min(1, alpha)).toFixed(3)})`;
  }

  function lerpHexColor(cA, cB, t) {
    const a = parseRgbTuple(cA);
    const b = parseRgbTuple(cB);
    const u = Math.max(0, Math.min(1, t));
    return `rgb(${Math.round(a[0] + (b[0] - a[0]) * u)}, ${Math.round(a[1] + (b[1] - a[1]) * u)}, ${Math.round(a[2] + (b[2] - a[2]) * u)})`;
  }

  function getActivePalette(cfg = state.config) {
    const key = cfg?.progress_palette || "cosmic";
    if (key === "custom" && cfg) {
      return {
        dl: [cfg.custom_dl_start || "#a855f7", cfg.custom_dl_mid || "#3b82f6", cfg.custom_dl_end || "#22d3ee"],
        seed: [cfg.custom_seed_start || "#10b981", cfg.custom_seed_end || "#34d399"],
      };
    }
    if (key === "cosmic" && Object.hasOwn(AetherThemes, cfg?.theme)) return AetherThemes[cfg.theme];
    return PALETTE_PRESETS[key] || PALETTE_PRESETS.cosmic;
  }

  function computeProgressVisual(pct, status) {
    const pal = getActivePalette();
    if (status === "paused") return { bg: "var(--text-secondary)", glow: "var(--text-secondary)" };
    if (status === "initializing") return { bg: "var(--warning)", glow: "var(--warning)" };
    if (status === "error") return { bg: "var(--danger)", glow: "var(--danger)" };
    if (status === "seeding" || pct >= 99.95) {
      const [s0, s1] = pal.seed;
      return { bg: `linear-gradient(90deg, ${s0}, ${s1})`, glow: s1 };
    }
    const [c0, c1, c2] = pal.dl;
    const f = Math.max(0, Math.min(1, pct / 100));
    if (f <= 0.5) {
      const tip = lerpHexColor(c0, c1, f * 2);
      return { bg: `linear-gradient(90deg, ${c0}, ${tip})`, glow: tip };
    }
    const tip = lerpHexColor(c1, c2, (f - 0.5) * 2);
    return { bg: `linear-gradient(90deg, ${c0}, ${c1}, ${tip})`, glow: tip };
  }

  function fmtBytes(bytes) {
    const units = tr("units");
    if (!bytes || bytes <= 0) return `0 ${units[0]}`;
    let val = Number(bytes);
    let i = 0;
    while (val >= 1024 && i < units.length - 1) { val /= 1024; i++; }
    const fixed = i === 0 ? 0 : i >= 3 ? 2 : 1;
    return `${val.toFixed(fixed)} ${units[i]}`;
  }

  function fmtSpeed(bps) {
    return `${fmtBytes(bps)}${tr("per_sec")}`;
  }

  function computeLocalizedEta(t) {
    if (t.finished || t.status === "seeding") return tr("eta_done");
    if (t.status === "paused") return tr("eta_paused");
    if (t.status === "error" || t.error_message) return tr("eta_error");
    if (t.eta_seconds === null || t.eta_seconds === undefined) return "∞";
    const s = t.eta_seconds;
    if (s === 0) return `< 1${tr("sec_s")}`;
    const h = Math.floor(s / 3600);
    const m = Math.floor((s % 3600) / 60);
    const rem = s % 60;
    if (h >= 24) return `${Math.floor(h / 24)}${tr("day_d")} ${h % 24}${tr("hour_h")}`;
    if (h > 0) return `${h}${tr("hour_h")} ${m}${tr("min_m")}`;
    if (m > 0) return `${m}${tr("min_m")} ${rem}${tr("sec_s")}`;
    return `${rem}${tr("sec_s")}`;
  }

  function getLocalizedStatus(t) {
    const map = {
      initializing: tr("st_initializing"),
      downloading: tr("st_downloading"),
      seeding: tr("st_seeding"),
      paused: tr("st_paused"),
      error: tr("st_error"),
    };
    return map[t.status] || t.status_label;
  }

  function formatLimitSummary(snap) {
    if (!snap) return tr("unlimited");
    const dl = snap.download_limit_bps || 0;
    const ul = snap.upload_limit_bps || 0;
    if (dl === 0 && ul === 0) return tr("unlimited");
    return `${dl > 0 ? `↓${fmtSpeed(dl)}` : "↓∞"} ${ul > 0 ? `↑${fmtSpeed(ul)}` : "↑∞"}`;
  }

  function escHtml(str) {
    return String(str ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function showToast(msg, isError = false) {
    const stack = document.getElementById("toastStack");
    const el = document.createElement("div");
    el.className = `toast${isError ? " error" : ""}`;
    el.textContent = msg;
    stack.appendChild(el);
    setTimeout(() => {
      el.style.opacity = "0";
      el.style.transition = "opacity 260ms ease";
      setTimeout(() => el.remove(), 280);
    }, 4000);
  }

  window.__setDropOverlay = (visible) => {
    document.getElementById("dropOverlay").classList.toggle("hidden", !visible);
  };

  window.__setMaximized = (isMax) => {
    const max = !!isMax;
    document.body.classList.toggle("is-maximized", max);
    document.getElementById("appShell").classList.toggle("is-maximized", max);
    const maxBtn = document.getElementById("btnWinMax");
    if (maxBtn) {
      maxBtn.title = max ? tr("win_restore") : tr("win_max");
      maxBtn.innerHTML = max
        ? `<svg viewBox="0 0 12 12"><rect x="3.5" y="1.8" width="6.5" height="6.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.25"/><rect x="1.8" y="3.5" width="6.5" height="6.5" rx="1" fill="var(--bg-sidebar)" stroke="currentColor" stroke-width="1.25"/></svg>`
        : `<svg viewBox="0 0 12 12"><rect x="2.2" y="2.2" width="7.6" height="7.6" rx="1.2" fill="none" stroke="currentColor" stroke-width="1.35"/></svg>`;
    }
  };

  // Titlebar drag & resize
  document.getElementById("titlebar").addEventListener("mousedown", (e) => {
    if (e.button !== 0) return;
    if (e.target.closest("button, input, select, a, label, .no-drag")) return;
    e.preventDefault();
    if (e.detail === 2) postIpc("toggle_maximize");
    else postIpc("drag");
  });

  document.querySelectorAll("[data-dir]").forEach((el) => {
    el.addEventListener("mousedown", (e) => {
      if (e.button === 0) {
        e.preventDefault();
        postIpc(`resize:${el.dataset.dir}`);
      }
    });
  });

  document.getElementById("btnWinMin").addEventListener("click", () => postIpc("minimize"));
  document.getElementById("btnWinMax").addEventListener("click", () => postIpc("toggle_maximize"));
  document.getElementById("btnWinClose").addEventListener("click", () => postIpc("close"));
  document.getElementById("btnQuitApp").addEventListener("click", () => postIpc("quit"));

  document.getElementById("btnAddFile").addEventListener("click", () => api("/api/torrent/pick-file", "POST"));
  document.getElementById("btnEmptyFile").addEventListener("click", () => api("/api/torrent/pick-file", "POST"));

  function openMagnetModal(prefill = "") {
    const modal = document.getElementById("modalMagnet");
    document.getElementById("magnetInput").value = prefill;
    document.getElementById("magnetFolderInput").value = state.config?.download_dir || "";
    document.getElementById("magnetStartPaused").checked = false;
    document.getElementById("magnetError").classList.add("hidden");
    modal.classList.remove("hidden");
    setTimeout(() => document.getElementById("magnetInput").focus(), 40);
  }

  document.getElementById("btnAddMagnet").addEventListener("click", () => openMagnetModal(""));
  document.getElementById("btnEmptyMagnet").addEventListener("click", () => openMagnetModal(""));

  async function pasteAndOpenMagnet() {
    const res = await api("/api/torrent/paste-magnet", "POST");
    if (res.ok && res.normalized) {
      openMagnetModal(res.normalized);
    } else {
      showToast(res.error || "No magnet link in clipboard", true);
    }
  }

  document.getElementById("btnPasteMagnet").addEventListener("click", pasteAndOpenMagnet);
  document.getElementById("btnModalPaste").addEventListener("click", async () => {
    const res = await api("/api/torrent/paste-magnet", "POST");
    if (res.ok && res.normalized) {
      document.getElementById("magnetInput").value = res.normalized;
      document.getElementById("magnetError").classList.add("hidden");
    } else {
      const errEl = document.getElementById("magnetError");
      errEl.textContent = res.error || "Invalid link in clipboard";
      errEl.classList.remove("hidden");
    }
  });

  document.getElementById("btnModalPickFolder").addEventListener("click", async () => {
    const res = await api("/api/system/pick-folder", "POST", {
      initial: document.getElementById("magnetFolderInput").value
    });
    if (res.path) document.getElementById("magnetFolderInput").value = res.path;
  });

  document.getElementById("btnSubmitMagnet").addEventListener("click", async () => {
    const url = document.getElementById("magnetInput").value;
    const output_folder = document.getElementById("magnetFolderInput").value;
    const start_paused = document.getElementById("magnetStartPaused").checked;
    const res = await api("/api/torrent/add-magnet", "POST", { url, output_folder, start_paused });
    if (res.ok) {
      document.getElementById("modalMagnet").classList.add("hidden");
      refreshState();
    } else {
      const errEl = document.getElementById("magnetError");
      errEl.textContent = res.message || "Error";
      errEl.classList.remove("hidden");
    }
  });

  document.getElementById("magnetInput").addEventListener("keydown", (e) => {
    if (e.key === "Enter") document.getElementById("btnSubmitMagnet").click();
  });

  document.getElementById("searchInput").addEventListener("input", (e) => {
    state.search = e.target.value.trim().toLowerCase();
    renderAll();
  });

  document.getElementById("filterNav").addEventListener("click", (e) => {
    const btn = e.target.closest(".nav-item");
    if (!btn) return;
    state.filter = btn.dataset.filter;
    document.querySelectorAll(".nav-item").forEach((n) => n.classList.toggle("active", n === btn));
    const isWatch = state.filter === "watch";
    const isIptv = state.filter === "iptv";
    const isMediaView = isWatch || isIptv;
    document.getElementById("watchSection").classList.toggle("hidden", !isWatch);
    document.getElementById("iptvSection").classList.toggle("hidden", !isIptv);
    document.querySelector(".table-section").classList.toggle("hidden", isMediaView);
    document.getElementById("deckSplitter").classList.toggle("hidden", isMediaView);
    document.getElementById("inspectorDeck").classList.toggle("hidden", isMediaView);
    if (!isMediaView) {
      document.getElementById("watchPlayerBox").classList.add("hidden");
    } else if (watchState.currentStreamUrl) {
      document.getElementById("watchPlayerBox").classList.remove("hidden");
    }
    if (isWatch) {
      ensureWatchLoaded();
    } else if (isIptv && window.AetherIptv) {
      window.AetherIptv.ensureLoaded();
    } else if (!isMediaView) {
      renderAll();
    }
  });

  document.getElementById("btnOpenDownloads").addEventListener("click", () => {
    if (state.config?.download_dir) {
      api("/api/system/open-folder", "POST", { path: state.config.download_dir });
    }
  });

  document.getElementById("btnChangeDownloads").addEventListener("click", async () => {
    const res = await api("/api/system/pick-folder", "POST", {
      initial: state.config?.download_dir || ""
    });
    if (res.path) {
      const saved = await api("/api/config", "POST", { download_dir: res.path });
      if (saved.ok) {
        state.config = saved.config;
        showToast(res.path);
      }
    }
  });

  function applyCssTheme(cfg) {
    if (!cfg) return;
    const theme = cfg.theme || "aether_dark";
    const lang = cfg.language || "en";
    document.documentElement.dataset.theme = theme;
    const alpha = cfg.glass_effect ? (cfg.glass_opacity || 0.82) : 1.0;
    const sideAlpha = cfg.glass_effect ? Math.max(0.42, (cfg.glass_opacity || 0.82) - 0.05) : 1.0;
    document.documentElement.style.setProperty("--glass-alpha", alpha.toFixed(2));
    document.documentElement.style.setProperty("--glass-side", sideAlpha.toFixed(2));
    if (Object.hasOwn(AetherThemes, theme)) {
      const palette = getActivePalette(cfg);
      document.documentElement.style.setProperty("--curve-download", palette.dl[2]);
      document.documentElement.style.setProperty("--curve-upload", palette.seed[1]);
    } else {
      document.documentElement.style.removeProperty("--curve-download");
      document.documentElement.style.removeProperty("--curve-upload");
    }

    document.getElementById("toggleGlass").checked = !!cfg.glass_effect;
    document.getElementById("sliderOpacity").value = Math.round((cfg.glass_opacity || 0.82) * 100);
    document.getElementById("opacityRow").classList.toggle("hidden", !cfg.glass_effect);
    sidebarThemeSelect.value = theme;
    document.getElementById("sidebarLangSelect").value = lang;

    document.getElementById("brandEmblem").innerHTML = BRAND_SVGS[theme] || BRAND_SVGS.default;

    setAmbientTheme(theme);

    document.getElementById("btnGamingMode").classList.toggle("active", cfg.speed_profile === "gaming");
    const viz = cfg.chart_style || "strings";
    document.querySelectorAll(".viz-btn").forEach((b) => b.classList.toggle("active", b.dataset.viz === viz));

    if (lang !== state.lang) applyTranslations(lang);
  }

  document.getElementById("sidebarLangSelect").addEventListener("change", async (e) => {
    const lang = e.target.value;
    applyTranslations(lang);
    const res = await api("/api/config", "POST", { language: lang });
    if (res.ok) state.config = res.config;
  });

  let themeWrite = Promise.resolve();
  sidebarThemeSelect.addEventListener("change", (e) => {
    const theme = e.target.value;
    themeWrite = themeWrite.then(async () => {
      try {
        const res = await api("/api/config", "POST", { theme });
        if (!res.ok) throw new Error("Theme save failed");
        state.config = res.config;
      } catch {
        showToast(tr("toast_save_err"), true);
      }
      applyCssTheme(state.config);
    });
  });

  document.getElementById("toggleGlass").addEventListener("change", async (e) => {
    const res = await api("/api/config", "POST", { glass_effect: e.target.checked });
    if (res.ok) { state.config = res.config; applyCssTheme(state.config); }
  });

  document.getElementById("sliderOpacity").addEventListener("input", (e) => {
    const val = Number(e.target.value) / 100;
    document.documentElement.style.setProperty("--glass-alpha", val.toFixed(2));
    document.documentElement.style.setProperty("--glass-side", Math.max(0.42, val - 0.05).toFixed(2));
  });
  document.getElementById("sliderOpacity").addEventListener("change", async (e) => {
    const res = await api("/api/config", "POST", { glass_opacity: Number(e.target.value) / 100 });
    if (res.ok) { state.config = res.config; applyCssTheme(state.config); }
  });

  document.getElementById("btnGamingMode").addEventListener("click", async () => {
    if (!state.config) return;
    const nextProfile = state.config.speed_profile === "gaming" ? "unlimited" : "gaming";
    const res = await api("/api/config", "POST", { speed_profile: nextProfile });
    if (res.ok) {
      state.config = res.config;
      applyCssTheme(state.config);
      showToast(nextProfile === "gaming" ? tr("toast_gaming_on") : tr("toast_gaming_off"));
      refreshState();
    }
  });

  document.querySelectorAll(".viz-btn").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const viz = btn.dataset.viz;
      if (!state.config) return;
      state.config.chart_style = viz;
      applyCssTheme(state.config);
      const res = await api("/api/config", "POST", { chart_style: viz });
      if (res.ok) state.config = res.config;
    });
  });

  // Bandwidth Tab Controls
  document.getElementById("btnBw7D").addEventListener("click", () => {
    state.bwDays = 7;
    document.getElementById("btnBw7D").classList.add("active");
    document.getElementById("btnBw30D").classList.remove("active");
    drawBandwidthChart();
  });
  document.getElementById("btnBw30D").addEventListener("click", () => {
    state.bwDays = 30;
    document.getElementById("btnBw30D").classList.add("active");
    document.getElementById("btnBw7D").classList.remove("active");
    drawBandwidthChart();
  });
  document.getElementById("btnResetBandwidth").addEventListener("click", async () => {
    await api("/api/bandwidth/reset", "POST");
    showToast(tr("bw_reset_done"));
    refreshState();
  });

  function updateSettingsPalettePreview() {
    const key = document.getElementById("setProgressPalette").value;
    document.getElementById("customPaletteRow").classList.toggle("hidden", key !== "custom");
    const pal = key === "custom"
      ? {
          dl: [document.getElementById("setColDlStart").value, document.getElementById("setColDlMid").value, document.getElementById("setColDlEnd").value],
          seed: [document.getElementById("setColSeedStart").value, document.getElementById("setColSeedEnd").value],
        }
      : getActivePalette({ progress_palette: key, theme: settingsThemeSelect.value });
    document.getElementById("previewDlBar").style.background = `linear-gradient(90deg, ${pal.dl[0]}, ${pal.dl[1]}, ${pal.dl[2]})`;
    document.getElementById("previewSeedBar").style.background = `linear-gradient(90deg, ${pal.seed[0]}, ${pal.seed[1]})`;
  }

  function openSettingsModal(scrollToSpeed = false) {
    const cfg = state.config;
    if (!cfg) return;
    document.getElementById("setDownloadDir").value = cfg.download_dir;
    document.getElementById("setLanguage").value = cfg.language || "en";
    settingsThemeSelect.value = cfg.theme || "aether_dark";
    document.getElementById("setGlassEffect").checked = !!cfg.glass_effect;
    const pct = Math.round((cfg.glass_opacity || 0.82) * 100);
    document.getElementById("setOpacity").value = pct;
    document.getElementById("setOpacityVal").textContent = `${pct}%`;
    document.getElementById("setCloseToTray").checked = !!cfg.close_to_tray;
    document.getElementById("setConfirmDelete").checked = !!cfg.confirm_delete;

    document.getElementById("setChartStyle").value = cfg.chart_style || "strings";
    document.getElementById("setProgressPalette").value = cfg.progress_palette || "cosmic";
    document.getElementById("setColDlStart").value = cfg.custom_dl_start || "#a855f7";
    document.getElementById("setColDlMid").value = cfg.custom_dl_mid || "#3b82f6";
    document.getElementById("setColDlEnd").value = cfg.custom_dl_end || "#22d3ee";
    document.getElementById("setColSeedStart").value = cfg.custom_seed_start || "#10b981";
    document.getElementById("setColSeedEnd").value = cfg.custom_seed_end || "#34d399";
    updateSettingsPalettePreview();

    document.getElementById("setSpeedProfile").value = cfg.speed_profile || "unlimited";
    document.getElementById("setGamingDlKbps").value = cfg.gaming_download_kbps ?? 2048;
    document.getElementById("setGamingUlKbps").value = cfg.gaming_upload_kbps ?? 256;
    document.getElementById("setCustomDlKbps").value = cfg.custom_download_kbps ?? 0;
    document.getElementById("setCustomUlKbps").value = cfg.custom_upload_kbps ?? 0;

    document.getElementById("setUtp").checked = !!cfg.enable_utp;
    document.getElementById("setDht").checked = !!cfg.enable_dht;
    document.getElementById("setLsd").checked = !!cfg.enable_lsd;
    document.getElementById("setUpnp").checked = !!cfg.enable_upnp;
    document.getElementById("setExtraTrackers").checked = !!cfg.enable_extra_trackers;
    document.getElementById("setMaxPeers").value = cfg.max_peers_per_torrent;
    document.getElementById("setPort").value = cfg.listen_port || "";

    document.getElementById("setWatchStreamMode").value = cfg.watch_stream_mode || "builtin";
    document.getElementById("setExternalPlayer").value = cfg.external_player || "auto";
    document.getElementById("setTorrServerUrl").value = cfg.torrserver_url || "http://127.0.0.1:8090";
    document.getElementById("setLampacUrl").value = cfg.lampac_url || "";
    document.getElementById("setJacredUrl").value = cfg.jacred_url || "https://jr.maxvol.pro";
    document.getElementById("setTmdbApiKey").value = cfg.tmdb_api_key || "";
    document.getElementById("setWatchAutoCleanup").checked = cfg.watch_auto_cleanup_temp !== false;

    pollTorrServerStatus();
    renderUpdateControls();
    document.getElementById("modalSettings").classList.remove("hidden");
    if (scrollToSpeed) {
      setTimeout(() => document.getElementById("speedLimitSection").scrollIntoView({ behavior: "smooth" }), 30);
    }
  }

  document.getElementById("btnOpenSettings").addEventListener("click", () => openSettingsModal(false));
  document.getElementById("headerSpeedBadge").addEventListener("click", () => openSettingsModal(true));

  document.getElementById("setOpacity").addEventListener("input", (e) => {
    document.getElementById("setOpacityVal").textContent = `${e.target.value}%`;
  });
  ["setProgressPalette", "setColDlStart", "setColDlMid", "setColDlEnd", "setColSeedStart", "setColSeedEnd"].forEach((id) => {
    document.getElementById(id).addEventListener("input", updateSettingsPalettePreview);
    document.getElementById(id).addEventListener("change", updateSettingsPalettePreview);
  });

  document.getElementById("btnSetPickDir").addEventListener("click", async () => {
    const res = await api("/api/system/pick-folder", "POST", {
      initial: document.getElementById("setDownloadDir").value
    });
    if (res.path) document.getElementById("setDownloadDir").value = res.path;
  });

  document.getElementById("btnSaveSettings").addEventListener("click", async () => {
    const portStr = document.getElementById("setPort").value.trim();
    const listen_port = portStr === "" ? null : Number(portStr);
    const maxPeers = Number(document.getElementById("setMaxPeers").value) || 128;

    const payload = {
      download_dir: document.getElementById("setDownloadDir").value,
      language: document.getElementById("setLanguage").value,
      theme: document.getElementById("setTheme").value,
      glass_effect: document.getElementById("setGlassEffect").checked,
      glass_opacity: Number(document.getElementById("setOpacity").value) / 100,
      close_to_tray: document.getElementById("setCloseToTray").checked,
      confirm_delete: document.getElementById("setConfirmDelete").checked,
      chart_style: document.getElementById("setChartStyle").value,
      progress_palette: document.getElementById("setProgressPalette").value,
      custom_dl_start: document.getElementById("setColDlStart").value,
      custom_dl_mid: document.getElementById("setColDlMid").value,
      custom_dl_end: document.getElementById("setColDlEnd").value,
      custom_seed_start: document.getElementById("setColSeedStart").value,
      custom_seed_end: document.getElementById("setColSeedEnd").value,
      speed_profile: document.getElementById("setSpeedProfile").value,
      gaming_download_kbps: Math.max(0, Number(document.getElementById("setGamingDlKbps").value) || 0),
      gaming_upload_kbps: Math.max(0, Number(document.getElementById("setGamingUlKbps").value) || 0),
      custom_download_kbps: Math.max(0, Number(document.getElementById("setCustomDlKbps").value) || 0),
      custom_upload_kbps: Math.max(0, Number(document.getElementById("setCustomUlKbps").value) || 0),
      enable_utp: document.getElementById("setUtp").checked,
      enable_dht: document.getElementById("setDht").checked,
      enable_lsd: document.getElementById("setLsd").checked,
      enable_upnp: document.getElementById("setUpnp").checked,
      enable_extra_trackers: document.getElementById("setExtraTrackers").checked,
      max_peers_per_torrent: maxPeers,
      listen_port,
      watch_stream_mode: document.getElementById("setWatchStreamMode").value,
      external_player: document.getElementById("setExternalPlayer").value,
      torrserver_url: document.getElementById("setTorrServerUrl").value.trim(),
      lampac_url: document.getElementById("setLampacUrl").value.trim(),
      jacred_url: document.getElementById("setJacredUrl").value.trim(),
      tmdb_api_key: document.getElementById("setTmdbApiKey").value.trim(),
      watch_auto_cleanup_temp: document.getElementById("setWatchAutoCleanup").checked
    };

    const res = await api("/api/config", "POST", payload);
    if (res.ok) {
      state.config = res.config;
      applyCssTheme(state.config);
      document.getElementById("modalSettings").classList.add("hidden");
      showToast(tr("toast_saved"));
      refreshState();
    } else {
      showToast(res.message || tr("toast_save_err"), true);
    }
  });

  // About & Settings Updates Controls
  const updateControlSets = [
    {
      check: document.getElementById("btnCheckUpdates"),
      install: document.getElementById("btnInstallUpdate"),
      release: document.getElementById("updateDownloadBtn"),
      status: document.getElementById("updateStatus"),
      notes: document.getElementById("updateNotes"),
      progress: document.getElementById("updateProgress"),
    },
    {
      check: document.getElementById("btnSettingsCheckUpdates"),
      install: document.getElementById("btnSettingsInstallUpdate"),
      release: document.getElementById("settingsUpdateDownloadBtn"),
      status: document.getElementById("settingsUpdateStatus"),
      notes: null,
      progress: document.getElementById("settingsUpdateProgress"),
    },
  ];
  const updateBadge = document.getElementById("sidebarVersion");
  let updateResult = null;
  let updateRequest = null;
  let updatePhase = null;
  let notifiedVersion = null;

  function updateNotice(version) {
    return tr("update_available").replace("{version}", version);
  }

  function renderUpdateControls() {
    const available = !!updateResult?.update_available;
    const phase = updatePhase?.phase;
    const busy = phase === "downloading" || phase === "ready";

    updateBadge.classList.toggle("update-available", available);
    if (available) {
      updateBadge.textContent = `v${updateResult.latest_version}`;
      updateBadge.title = updateNotice(updateResult.latest_version);
    } else {
      if (state.appMeta) updateBadge.textContent = `v${state.appMeta.version}`;
      updateBadge.removeAttribute("title");
    }

    let message = "";
    let kind = "";
    if (phase === "downloading") message = tr("update_fetching");
    else if (phase === "ready") message = tr("update_restarting");
    else if (phase === "failed") { message = tr("update_install_error"); kind = "error"; }
    else if (updateResult?.is_error) { message = tr("update_check_error"); kind = "error"; }
    else if (available) { message = updateNotice(updateResult.latest_version); kind = "available"; }
    else if (updateResult) message = tr("update_current");

    for (const set of updateControlSets) {
      set.check.disabled = !!updateRequest || busy;
      set.check.textContent = tr(updateRequest ? "checking" : "check_updates_btn");
      set.install.disabled = busy;
      set.install.classList.toggle("hidden", !available || !updateResult?.can_install || !window.ipc);
      set.release.classList.toggle("hidden", !available);
      set.release.href = updateResult?.release_url || "#";
      if (set.notes) {
        set.notes.textContent = available ? updateResult.notes : "";
        set.notes.classList.toggle("hidden", !set.notes.textContent);
      }
      set.status.textContent = message;
      set.status.dataset.kind = kind;
      set.status.classList.toggle("hidden", !message);
      set.progress.classList.toggle("hidden", phase !== "downloading");
      set.progress.setAttribute("aria-label", tr("update_fetching"));
      if (updatePhase?.total) set.progress.value = (100 * updatePhase.bytes) / updatePhase.total;
      else set.progress.removeAttribute("value");
    }
  }

  document.getElementById("btnOpenAbout").addEventListener("click", () => {
    const meta = state.appMeta;
    if (meta) {
      document.getElementById("aboutVersion").textContent = `v${meta.version} • ${meta.arch || "Windows"}`;
      document.getElementById("aboutEngine").textContent = meta.engine;
      document.getElementById("aboutUi").textContent = meta.ui_stack;
      document.getElementById("aboutArch").textContent = meta.arch || "Windows";
      document.getElementById("aboutProtocols").innerHTML = meta.protocols
        .map((p) => `<span class="proto-chip">${escHtml(p)}</span>`)
        .join("");
    }
    renderUpdateControls();
    document.getElementById("modalAbout").classList.remove("hidden");
  });

  document.getElementById("btnOpenGitHub").addEventListener("click", () => {
    api("/api/system/open-url", "POST", {
      url: state.appMeta?.repo_url || "https://github.com/iDominiqe/aether-torrent"
    });
  });

  function checkForUpdates(automatic = false) {
    if (updateRequest) return updateRequest;
    if (updatePhase?.phase === "downloading" || updatePhase?.phase === "ready") return;
    if (!automatic) updatePhase = null;
    updateRequest = api("/api/updates/check").then((result) => {
      if (result.is_error && automatic) return;
      updateResult = result;
      if (automatic && result.update_available && notifiedVersion !== result.latest_version) {
        notifiedVersion = result.latest_version;
        if (document.visibilityState === "visible") showToast(updateNotice(result.latest_version));
      }
    }).catch(() => {
      if (!automatic) updateResult = { is_error: true };
    }).finally(() => {
      updateRequest = null;
      renderUpdateControls();
    });
    renderUpdateControls();
    return updateRequest;
  }

  async function startUpdateInstall() {
    if (!updateResult?.can_install || updateControlSets.some((s) => s.install.disabled)) return;
    const attempt = Date.now();
    const acknowledgedBy = attempt + 6_000;
    const giveUpAt = attempt + 340_000;
    updatePhase = { phase: "downloading" };
    renderUpdateControls();
    try {
      postIpc(`install_update:${attempt}:${updateResult.latest_version}`);
    } catch {
      updatePhase = { phase: "failed" };
      renderUpdateControls();
      return;
    }
    let acknowledged = false;
    while (Date.now() < (acknowledged ? giveUpAt : acknowledgedBy)) {
      try {
        const next = await api("/api/updates/install-status");
        if (next.attempt === attempt) {
          acknowledged = true;
          updatePhase = next;
          renderUpdateControls();
          if (next.phase === "ready" || next.phase === "failed") return;
        }
      } catch {
        // The app may be shutting down after handing the update to Setup.
      }
      await new Promise((resolve) => setTimeout(resolve, 400));
    }
    updatePhase = { phase: "failed" };
    renderUpdateControls();
  }

  for (const set of updateControlSets) {
    set.check.addEventListener("click", () => checkForUpdates());
    set.release.addEventListener("click", (e) => {
      e.preventDefault();
      if (updateResult?.release_url) {
        api("/api/system/open-url", "POST", { url: updateResult.release_url });
      }
    });
    set.install.addEventListener("click", startUpdateInstall);
  }

  window.__refreshUpdateNotice = () => checkForUpdates(true);
  setTimeout(window.__refreshUpdateNotice, 2_000);

  // Delete modal
  document.getElementById("deleteWithFiles").addEventListener("change", (e) => {
    document.getElementById("deleteWarn").classList.toggle("hidden", !e.target.checked);
  });

  document.getElementById("btnConfirmDelete").addEventListener("click", async () => {
    if (!state.deleteTarget) return;
    const delete_files = document.getElementById("deleteWithFiles").checked;
    await api(`/api/torrent/${state.deleteTarget.id}/delete`, "POST", { delete_files });
    document.getElementById("modalDelete").classList.add("hidden");
    state.deleteTarget = null;
    refreshState();
  });

  function requestDelete(torrent, forceFilesChecked = false) {
    if (!forceFilesChecked && state.config && !state.config.confirm_delete) {
      api(`/api/torrent/${torrent.id}/delete`, "POST", { delete_files: false }).then(refreshState);
      return;
    }
    state.deleteTarget = torrent;
    document.getElementById("deletePrompt").textContent = `${torrent.name}?`;
    document.getElementById("deleteWithFiles").checked = forceFilesChecked;
    document.getElementById("deleteWarn").classList.toggle("hidden", !forceFilesChecked);
    document.getElementById("modalDelete").classList.remove("hidden");
  }

  document.querySelectorAll("[data-close]").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.getElementById(btn.dataset.close).classList.add("hidden");
    });
  });

  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      hideContextMenu();
      document.querySelectorAll(".modal-backdrop").forEach((m) => m.classList.add("hidden"));
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "v") {
      const tag = document.activeElement?.tagName;
      if (tag !== "INPUT" && tag !== "TEXTAREA") pasteAndOpenMagnet();
    }
  });

  const deck = document.getElementById("inspectorDeck");
  document.getElementById("btnCollapseDeck").addEventListener("click", () => {
    const collapsed = deck.classList.toggle("collapsed");
    document.getElementById("btnCollapseDeck").textContent = collapsed ? "▲" : "▼";
  });

  document.getElementById("btnResetScope").addEventListener("click", () => {
    state.selectedId = null;
    if (state.activeTab === "files" || state.activeTab === "info") switchTab("speed");
    renderAll();
  });

  function switchTab(tabName) {
    state.activeTab = tabName;
    deck.classList.remove("collapsed");
    document.getElementById("btnCollapseDeck").textContent = "▼";
    document.querySelectorAll(".tab-btn").forEach((b) => b.classList.toggle("active", b.dataset.tab === tabName));
    const map = { speed: "tabSpeed", peers: "tabPeers", bandwidth: "tabBandwidth", files: "tabFiles", info: "tabInfo" };
    document.querySelectorAll(".tab-pane").forEach((p) => p.classList.toggle("active", p.id === map[tabName]));
    if (tabName === "bandwidth") drawBandwidthChart();
  }

  document.querySelectorAll(".tab-btn").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.dataset.tab));
  });

  const splitter = document.getElementById("deckSplitter");
  let splitting = false;
  splitter.addEventListener("mousedown", (e) => {
    if (e.button === 0) { e.preventDefault(); splitting = true; }
  });
  window.addEventListener("mousemove", (e) => {
    if (!splitting) return;
    const h = Math.max(175, Math.min(window.innerHeight - 190, window.innerHeight - e.clientY - 2));
    deck.classList.remove("collapsed");
    deck.style.height = `${h}px`;
    if (state.activeTab === "bandwidth") drawBandwidthChart();
  });
  window.addEventListener("mouseup", () => { splitting = false; });

  document.getElementById("btnCurveDown").addEventListener("click", () => {
    state.showDown = !state.showDown;
    document.getElementById("btnCurveDown").classList.toggle("active-down", state.showDown);
  });
  document.getElementById("btnCurveUp").addEventListener("click", () => {
    state.showUp = !state.showUp;
    document.getElementById("btnCurveUp").classList.toggle("active-up", state.showUp);
  });

  document.getElementById("btnModeHub").addEventListener("click", () => {
    state.peerMode = "hub";
    document.getElementById("btnModeHub").classList.add("active");
    document.getElementById("btnModeCountry").classList.remove("active");
    document.getElementById("btnModeIp").classList.remove("active");
  });
  document.getElementById("btnModeCountry").addEventListener("click", () => {
    state.peerMode = "country";
    document.getElementById("btnModeHub").classList.remove("active");
    document.getElementById("btnModeCountry").classList.add("active");
    document.getElementById("btnModeIp").classList.remove("active");
  });
  document.getElementById("btnModeIp").addEventListener("click", () => {
    state.peerMode = "ip";
    document.getElementById("btnModeHub").classList.remove("active");
    document.getElementById("btnModeCountry").classList.remove("active");
    document.getElementById("btnModeIp").classList.add("active");
  });

  document.getElementById("btnFilesSelectAll").addEventListener("click", () => {
    const t = getSelectedTorrent();
    if (!t) return;
    api(`/api/torrent/${t.id}/files`, "POST", { included_indices: t.files.map((f) => f.index) }).then(refreshState);
  });
  document.getElementById("btnFilesClearAll").addEventListener("click", () => {
    const t = getSelectedTorrent();
    if (!t) return;
    api(`/api/torrent/${t.id}/files`, "POST", { included_indices: [] }).then(refreshState);
  });

  // Context Menu
  const ctxMenu = document.getElementById("contextMenu");
  function hideContextMenu() {
    ctxMenu.classList.add("hidden");
    ctxMenu.innerHTML = "";
  }
  window.addEventListener("click", (e) => {
    if (!ctxMenu.contains(e.target)) hideContextMenu();
  });

  function openContextMenu(x, y, items) {
    ctxMenu.innerHTML = "";
    items.forEach((item) => {
      if (item === "sep") {
        const sep = document.createElement("div");
        sep.className = "ctx-sep";
        ctxMenu.appendChild(sep);
        return;
      }
      const btn = document.createElement("button");
      btn.className = `ctx-item${item.danger ? " danger" : ""}`;
      btn.textContent = item.label;
      btn.addEventListener("click", () => { hideContextMenu(); item.action(); });
      ctxMenu.appendChild(btn);
    });
    ctxMenu.classList.remove("hidden");
    const rect = ctxMenu.getBoundingClientRect();
    ctxMenu.style.left = `${Math.max(8, Math.min(x, window.innerWidth - rect.width - 8))}px`;
    ctxMenu.style.top = `${Math.max(8, Math.min(y, window.innerHeight - rect.height - 8))}px`;
  }

  function resolveTorrentTarget(t) {
    if (t.files && t.files.length === 1) {
      const sep = t.output_folder.includes("\\") ? "\\" : "/";
      return `${t.output_folder}${t.output_folder.endsWith(sep) ? "" : sep}${t.files[0].name}`;
    }
    return t.output_folder;
  }

  function matchesFilter(t, filter) {
    switch (filter) {
      case "active": return t.status === "initializing" || t.status === "downloading" || t.status === "seeding";
      case "completed": return t.finished && t.status !== "error";
      case "paused": return t.status === "paused";
      case "error": return t.status === "error";
      default: return true;
    }
  }

  function getSelectedTorrent() {
    if (state.selectedId === null || !state.snapshot) return null;
    return state.snapshot.torrents.find((t) => t.id === state.selectedId) || null;
  }

  function getTorrentById(id) {
    if (!state.snapshot) return null;
    return state.snapshot.torrents.find((t) => t.id === id) || null;
  }

  function getStatusGlyph(t) {
    if (t.status === "seeding") return { glyph: "↑", color: getActivePalette().seed[1] };
    if (t.status === "paused") return { glyph: "⏸", color: "var(--text-secondary)" };
    if (t.status === "initializing") return { glyph: "◌", color: "var(--warning)" };
    if (t.status === "error") return { glyph: "!", color: "var(--danger)" };
    return { glyph: "↓", color: "var(--accent)" };
  }

  function formatTorrentSpeed(t, downBps, upBps) {
    if (t.status === "paused" || t.status === "error") return "—";
    if (t.status === "seeding") return upBps >= 8 ? `↑ ${fmtSpeed(upBps)}` : `↑ ${fmtSpeed(0)}`;
    if (downBps >= 8) return `↓ ${fmtSpeed(downBps)}`;
    if (upBps >= 8) return `↑ ${fmtSpeed(upBps)}`;
    return fmtSpeed(0);
  }

  function ensureTimelineScope(snap, selected, now) {
    const scopeKey = selected ? `t:${selected.id}` : "global";
    if (smooth.timelineScopeKey !== scopeKey) {
      smooth.timelineScopeKey = scopeKey;
      const history = (selected ? selected.speed_history : snap.speed_history) || [];
      const len = history.length;
      smooth.timeline = history.map((pt, idx) => ({
        t: now - (len - 1 - idx) * ENGINE_SAMPLE_MS,
        down: pt.down_bps || 0,
        up: pt.up_bps || 0,
      }));
      smooth.downBps = selected ? selected.download_speed_bps : snap.total_download_bps;
      smooth.upBps = selected ? selected.upload_speed_bps : snap.total_upload_bps;
      smooth.downloadedBytes = selected ? selected.progress_bytes : snap.torrents.reduce((s, t) => s + t.progress_bytes, 0);
      smooth.uploadedBytes = selected ? selected.uploaded_bytes : snap.torrents.reduce((s, t) => s + t.uploaded_bytes, 0);
      const peak = Math.max(64 * 1024, ...history.map((p) => Math.max(state.showDown ? p.down_bps : 0, state.showUp ? p.up_bps : 0)));
      smooth.chartPeak = peak * 1.22;
      smooth.lastSamplePush = now;
    }
  }

  // Delegated listeners for Torrent List
  const listEl = document.getElementById("torrentList");
  listEl.addEventListener("click", (e) => {
    const row = e.target.closest(".torrent-row");
    if (!row) return;
    const id = Number(row.dataset.id);
    const t = getTorrentById(id);
    if (!t) return;

    const watchBtn = e.target.closest(".row-watch-btn");
    if (watchBtn) {
      e.stopPropagation();
      openTorrentInWatchPlayer(t);
      return;
    }

    const actionBtn = e.target.closest(".row-action-btn");
    if (actionBtn) {
      e.stopPropagation();
      const isStopped = t.status === "paused" || t.status === "error";
      api(`/api/torrent/${t.id}/${isStopped ? "resume" : "pause"}`, "POST").then(refreshState);
      return;
    }

    state.selectedId = state.selectedId === id ? null : id;
    if (state.selectedId === null && (state.activeTab === "files" || state.activeTab === "info")) switchTab("speed");
    renderAll();
  });

  listEl.addEventListener("dblclick", (e) => {
    if (e.target.closest(".row-action-btn") || e.target.closest(".row-watch-btn")) return;
    const row = e.target.closest(".torrent-row");
    if (!row) return;
    const t = getTorrentById(Number(row.dataset.id));
    if (!t) return;
    api("/api/system/open-file", "POST", { path: resolveTorrentTarget(t) })
      .then((r) => { if (!r.ok && r.message) showToast(r.message, true); });
  });

  listEl.addEventListener("contextmenu", (e) => {
    const row = e.target.closest(".torrent-row");
    if (!row) return;
    e.preventDefault();
    const t = getTorrentById(Number(row.dataset.id));
    if (!t) return;
    const targetPath = resolveTorrentTarget(t);
    const isStopped = t.status === "paused" || t.status === "error";
    const menuItems = [];
    if (getTorrentVideoFiles(t).length > 0) {
      menuItems.push({ label: "▶ Смотреть сейчас (поток)", action: () => openTorrentInWatchPlayer(t) });
      menuItems.push("sep");
    }
    menuItems.push(
      { label: isStopped ? tr("ctx_resume") : tr("ctx_pause"), action: () => api(`/api/torrent/${t.id}/${isStopped ? "resume" : "pause"}`, "POST").then(refreshState) },
      "sep",
      { label: tr("ctx_open"), action: () => api("/api/system/open-file", "POST", { path: targetPath }).then((r) => { if (!r.ok && r.message) showToast(r.message, true); }) },
      { label: tr("ctx_reveal"), action: () => api("/api/system/reveal", "POST", { path: targetPath }).then((r) => { if (!r.ok && r.message) showToast(r.message, true); }) },
      "sep",
      { label: tr("ctx_peers"), action: () => { state.selectedId = t.id; switchTab("peers"); renderAll(); } },
      { label: tr("ctx_files"), action: () => { state.selectedId = t.id; switchTab("files"); renderAll(); } },
      { label: tr("ctx_copy_magnet"), action: () => api("/api/system/copy", "POST", { text: `magnet:?xt=urn:btih:${t.info_hash}` }).then(() => showToast(tr("toast_copied_magnet"))) },
      { label: tr("ctx_copy_hash"), action: () => api("/api/system/copy", "POST", { text: t.info_hash }).then(() => showToast(tr("toast_copied_hash"))) },
      "sep",
      { label: tr("ctx_del_list"), action: () => requestDelete(t, false) },
      { label: tr("ctx_del_files"), danger: true, action: () => requestDelete(t, true) }
    );
    openContextMenu(e.clientX, e.clientY, menuItems);
  });

  const peerListEl = document.getElementById("peerList");
  peerListEl.addEventListener("contextmenu", (e) => {
    const card = e.target.closest(".peer-card");
    if (!card) return;
    e.preventDefault();
    openContextMenu(e.clientX, e.clientY, [
      { label: tr("ctx_copy_ipport"), action: () => api("/api/system/copy", "POST", { text: card.dataset.addr }).then(() => showToast(tr("toast_copied_peer"))) },
      { label: tr("ctx_copy_ip"), action: () => api("/api/system/copy", "POST", { text: card.dataset.ip }).then(() => showToast(tr("toast_copied_ip"))) }
    ]);
  });

  const filesListEl = document.getElementById("filesList");
  filesListEl.addEventListener("change", (e) => {
    const cb = e.target;
    if (!cb || cb.type !== "checkbox") return;
    const row = cb.closest(".file-row");
    if (!row) return;
    const torrent = getTorrentById(Number(row.dataset.torrentId));
    const fidx = Number(row.dataset.fileIndex);
    if (!torrent) return;
    const next = torrent.files.filter((item) => (item.index === fidx ? cb.checked : item.included)).map((item) => item.index);
    api(`/api/torrent/${torrent.id}/files`, "POST", { included_indices: next }).then(refreshState);
  });

  filesListEl.addEventListener("dblclick", (e) => {
    if (e.target.tagName === "INPUT") return;
    const row = e.target.closest(".file-row");
    if (!row) return;
    api("/api/system/open-file", "POST", { path: row.dataset.fullPath }).then((r) => { if (!r.ok && r.message) showToast(r.message, true); });
  });

  filesListEl.addEventListener("contextmenu", (e) => {
    const row = e.target.closest(".file-row");
    if (!row) return;
    e.preventDefault();
    const tid = Number(row.dataset.torrentId);
    const fidx = Number(row.dataset.fileIndex);
    const fullPath = row.dataset.fullPath;
    const torrent = getTorrentById(tid);
    const file = torrent?.files.find((f) => f.index === fidx);
    if (!torrent || !file) return;
    const fMenu = [];
    if (isVideoName(file.name)) {
      fMenu.push({ label: "▶ Смотреть файл в плеере", action: () => openTorrentInWatchPlayer(torrent, file.index) });
      fMenu.push("sep");
    }
    fMenu.push(
      { label: tr("ctx_open_file"), action: () => api("/api/system/open-file", "POST", { path: fullPath }).then((r) => { if (!r.ok && r.message) showToast(r.message, true); }) },
      { label: tr("ctx_reveal"), action: () => api("/api/system/reveal", "POST", { path: fullPath }).then((r) => { if (!r.ok && r.message) showToast(r.message, true); }) },
      "sep",
      {
        label: file.included ? tr("ctx_exclude") : tr("ctx_include"),
        action: () => {
          const next = torrent.files.filter((item) => (item.index === fidx ? !file.included : item.included)).map((item) => item.index);
          api(`/api/torrent/${torrent.id}/files`, "POST", { included_indices: next }).then(refreshState);
        }
      },
      { label: tr("ctx_copy_path"), action: () => api("/api/system/copy", "POST", { text: fullPath }).then(() => showToast(tr("toast_copied_path"))) }
    );
    openContextMenu(e.clientX, e.clientY, fMenu);
  });

  function createTorrentRow(t) {
    const row = document.createElement("div");
    row.className = "torrent-row";
    row.dataset.id = String(t.id);

    const cellName = document.createElement("div");
    cellName.className = "cell-name";
    const glyph = document.createElement("span");
    glyph.className = "row-glyph";
    const title = document.createElement("span");
    title.className = "row-title";
    cellName.append(glyph, title);

    const progCell = document.createElement("div");
    progCell.className = "progress-cell";
    const track = document.createElement("div");
    track.className = "progress-track";
    const fill = document.createElement("div");
    fill.className = "progress-fill";
    track.appendChild(fill);
    const pctText = document.createElement("span");
    pctText.className = "progress-pct";
    progCell.append(track, pctText);

    const speedCell = document.createElement("div");
    speedCell.className = "num cell-speed";
    const sizeCell = document.createElement("div");
    sizeCell.className = "num cell-primary";
    const etaCell = document.createElement("div");
    etaCell.className = "num cell-muted";
    const seedsPeersCell = document.createElement("div");
    seedsPeersCell.className = "num cell-muted";
    const actionsWrap = document.createElement("div");
    actionsWrap.className = "row-actions-wrap";
    const watchBtn = document.createElement("button");
    watchBtn.className = "row-watch-btn hidden";
    watchBtn.type = "button";
    watchBtn.textContent = "▶";
    watchBtn.title = "Смотреть сразу (поток)";
    const actionBtn = document.createElement("button");
    actionBtn.className = "row-action-btn";
    actionsWrap.append(watchBtn, actionBtn);

    row.append(cellName, progCell, speedCell, sizeCell, etaCell, seedsPeersCell, actionsWrap);
    smooth.torrents.set(t.id, {
      pct: Math.max(0, Math.min(100, (t.progress_fraction || 0) * 100)),
      downBps: t.download_speed_bps || 0,
      upBps: t.upload_speed_bps || 0,
    });
    return { row, cellName, glyph, title, track, fill, pctText, speedCell, sizeCell, etaCell, seedsPeersCell, watchBtn, actionBtn };
  }

  function renderTorrentList(snap) {
    const emptyEl = document.getElementById("emptyState");
    const liveIds = new Set(snap.torrents.map((t) => t.id));
    for (const [id, refs] of domCache.torrents.entries()) {
      if (!liveIds.has(id)) {
        refs.row.remove();
        domCache.torrents.delete(id);
        smooth.torrents.delete(id);
      }
    }

    const filtered = snap.torrents.filter((t) => {
      if (!matchesFilter(t, state.filter)) return false;
      if (!state.search) return true;
      return t.name.toLowerCase().includes(state.search) || t.info_hash.toLowerCase().includes(state.search);
    });

    if (snap.torrents.length === 0) {
      Array.from(listEl.children).forEach((el) => el.remove());
      setText(document.getElementById("emptyTitle"), snap.ready ? tr("empty_title") : tr("empty_starting"));
      emptyEl.classList.remove("hidden");
      return;
    }
    emptyEl.classList.add("hidden");

    const visibleIds = new Set();
    filtered.forEach((t, idx) => {
      visibleIds.add(t.id);
      let refs = domCache.torrents.get(t.id);
      if (!refs) {
        refs = createTorrentRow(t);
        domCache.torrents.set(t.id, refs);
      }
      const isSelected = state.selectedId === t.id;
      const isPaused = t.status === "paused";
      const isStopped = t.status === "paused" || t.status === "error";
      const targetClass = `torrent-row${isSelected ? " selected" : ""}${isPaused ? " paused" : ""}`;
      if (refs.row.className !== targetClass) refs.row.className = targetClass;
      if (refs.row.dataset.status !== t.status) refs.row.dataset.status = t.status;

      const vis = getStatusGlyph(t);
      setText(refs.glyph, vis.glyph);
      refs.glyph.style.color = vis.color;
      setText(refs.title, t.name);
      refs.cellName.title = t.name;

      setText(refs.sizeCell, t.total_bytes > 0 ? fmtBytes(t.total_bytes) : "—");
      refs.etaCell.className = `num ${t.error_message ? "cell-error" : "cell-muted"}`;
      setText(refs.etaCell, computeLocalizedEta(t));
      setText(refs.seedsPeersCell, `${t.peers_seeders} / ${t.peers_live}`);
      refs.watchBtn.classList.toggle("hidden", getTorrentVideoFiles(t).length === 0);
      setText(refs.actionBtn, isStopped ? "▶" : "⏸");

      if (listEl.children[idx] !== refs.row) listEl.insertBefore(refs.row, listEl.children[idx] || null);
    });

    for (const [id, refs] of domCache.torrents.entries()) {
      if (!visibleIds.has(id) && refs.row.parentElement === listEl) refs.row.remove();
    }
  }

  function createPeerCard(p) {
    const card = document.createElement("div");
    card.className = "peer-card";
    card.dataset.addr = p.addr;
    card.dataset.ip = p.ip;
    const badge = document.createElement("span");
    badge.className = "cc-badge";
    const meta = document.createElement("div");
    meta.className = "peer-meta";
    const ipLine = document.createElement("div");
    ipLine.className = "peer-ip-line";
    const ipSpan = document.createElement("span");
    const protoSpan = document.createElement("span");
    protoSpan.className = "peer-proto";
    ipLine.append(ipSpan, protoSpan);
    const sub = document.createElement("div");
    sub.className = "peer-sub";
    meta.append(ipLine, sub);
    const speedCol = document.createElement("div");
    speedCol.className = "peer-speed-col";
    const speedSpan = document.createElement("span");
    const miniBar = document.createElement("div");
    miniBar.className = "peer-mini-bar";
    const fill = document.createElement("div");
    fill.className = "peer-mini-fill";
    miniBar.appendChild(fill);
    speedCol.append(speedSpan, miniBar);
    card.append(badge, meta, speedCol);
    smooth.peers.set(p.addr, { downBps: p.download_speed_bps || 0 });
    return { card, badge, ipSpan, protoSpan, sub, speedSpan, fill };
  }

  function renderPeerCards(snap, selected) {
    const peers = selected ? selected.peers : snap.all_peers;
    const countries = selected ? selected.countries : snap.all_countries;
    setText(
      document.getElementById("peersSummary"),
      `${tr("connected_lbl")}: ${peers.length}  •  ${tr("countries_lbl")}: ${countries.length}`
    );

    const slice = peers.slice(0, 80);
    const keepAddrs = new Set(slice.map((p) => p.addr));
    for (const [addr, refs] of domCache.peers.entries()) {
      if (!keepAddrs.has(addr)) {
        refs.card.remove();
        domCache.peers.delete(addr);
        smooth.peers.delete(addr);
      }
    }

    slice.forEach((p, idx) => {
      let refs = domCache.peers.get(p.addr);
      if (!refs) {
        refs = createPeerCard(p);
        domCache.peers.set(p.addr, refs);
      }
      const color = CHART_COLORS[idx % CHART_COLORS.length];
      const place = p.city ? `${p.country_name}, ${p.city}` : p.country_name;
      const sub = p.isp ? `${place} · ${p.isp}` : place;

      refs.card.dataset.ip = p.ip;
      refs.card.title = `${p.addr}\n${p.client_name || "-"}\n↓ ${fmtBytes(p.fetched_bytes)} · ↑ ${fmtBytes(p.uploaded_bytes)}`;
      setText(refs.badge, p.country_code);
      refs.badge.style.color = color;
      refs.badge.style.background = colorWithAlpha(color, 0.14);
      refs.badge.style.borderColor = colorWithAlpha(color, 0.4);
      setText(refs.ipSpan, p.ip);
      setText(refs.protoSpan, p.protocol || "");
      refs.protoSpan.style.display = p.protocol ? "" : "none";
      setText(refs.sub, sub);
      refs.fill.style.background = color;
      if (peerListEl.children[idx] !== refs.card) peerListEl.insertBefore(refs.card, peerListEl.children[idx] || null);
    });
  }

  function createFileRow(torrentId, f) {
    const row = document.createElement("div");
    row.className = "file-row";
    row.dataset.torrentId = String(torrentId);
    row.dataset.fileIndex = String(f.index);
    const cb = document.createElement("input");
    cb.type = "checkbox";
    const nameEl = document.createElement("span");
    nameEl.className = "file-name";
    const sizeEl = document.createElement("span");
    sizeEl.className = "num cell-muted";
    const track = document.createElement("div");
    track.className = "progress-track";
    const fill = document.createElement("div");
    fill.className = "progress-fill";
    track.appendChild(fill);
    const pctEl = document.createElement("span");
    pctEl.className = "num cell-muted";
    row.append(cb, nameEl, sizeEl, track, pctEl);
    return { row, cb, nameEl, sizeEl, fill, pctEl };
  }

  function renderFilesTab(torrent) {
    const selectedCount = torrent.files.filter((f) => f.included).length;
    setText(document.getElementById("filesSummary"), `${selectedCount} / ${torrent.files.length}`);

    if (!torrent.files.length) {
      for (const refs of domCache.files.values()) refs.row.remove();
      domCache.files.clear();
      let empty = document.getElementById("filesEmptyMsg");
      if (!empty) {
        empty = document.createElement("div");
        empty.id = "filesEmptyMsg";
        empty.className = "pane-meta";
        empty.style.padding = "18px";
        empty.style.textAlign = "center";
        filesListEl.appendChild(empty);
      }
      setText(empty, tr("files_waiting"));
      return;
    }

    const oldEmpty = document.getElementById("filesEmptyMsg");
    if (oldEmpty) oldEmpty.remove();

    const sep = torrent.output_folder.includes("\\") ? "\\" : "/";
    const base = torrent.output_folder.endsWith(sep) ? torrent.output_folder : `${torrent.output_folder}${sep}`;
    const keepKeys = new Set();

    torrent.files.forEach((f, idx) => {
      const key = `${torrent.id}:${f.index}`;
      keepKeys.add(key);
      let refs = domCache.files.get(key);
      if (!refs) {
        refs = createFileRow(torrent.id, f);
        domCache.files.set(key, refs);
      }
      const fullPath = `${base}${f.name}`;
      const pct = f.length > 0 ? Math.min(100, (f.downloaded_bytes / f.length) * 100) : (f.included ? 100 : 0);

      refs.row.dataset.fullPath = fullPath;
      const targetClass = `file-row${f.included ? "" : " excluded"}`;
      if (refs.row.className !== targetClass) refs.row.className = targetClass;
      if (document.activeElement !== refs.cb && refs.cb.checked !== !!f.included) refs.cb.checked = !!f.included;

      setText(refs.nameEl, f.name);
      refs.nameEl.title = f.name;
      setText(refs.sizeEl, fmtBytes(f.length));
      setStyleWidth(refs.fill, pct);
      const pvis = computeProgressVisual(pct, pct >= 99.95 ? "seeding" : "downloading");
      if (refs.fill.style.background !== pvis.bg) refs.fill.style.background = pvis.bg;
      setText(refs.pctEl, `${pct.toFixed(0)}%`);
      if (filesListEl.children[idx] !== refs.row) filesListEl.insertBefore(refs.row, filesListEl.children[idx] || null);
    });

    for (const [key, refs] of domCache.files.entries()) {
      if (!keepKeys.has(key)) { refs.row.remove(); domCache.files.delete(key); }
    }
  }

  function ensureInfoGridBuilt() {
    if (domCache.infoBuilt && domCache.infoRefs) return domCache.infoRefs;
    const grid = document.getElementById("infoGrid");
    const protoList = (state.appMeta?.protocols || []).map((p) => `<span class="proto-chip">${escHtml(p)}</span>`).join("");
    grid.innerHTML = `
      <div id="infoStatusKey" class="info-key">Status</div><div id="infoStatusVal" class="info-val"></div>
      <div id="infoFolderKey" class="info-key">Save Folder</div>
      <div class="info-val"><span id="infoFolderVal"></span><button id="infoOpenDirBtn" class="mini-ghost">Open</button></div>
      <div class="info-key">InfoHash</div>
      <div class="info-val"><code id="infoHashVal"></code><button id="infoCopyHashBtn" class="mini-ghost">Hash</button><button id="infoCopyMagnetBtn" class="mini-ghost">Magnet</button></div>
      <div id="infoBytesKey" class="info-key">Downloaded / Uploaded</div><div id="infoBytesVal" class="info-val"></div>
      <div id="infoPiecesKey" class="info-key">Pieces / Peers</div><div id="infoPiecesVal" class="info-val"></div>
      <div id="infoProtoKey" class="info-key">Protocols</div><div class="info-val"><div id="infoProtoPills" class="protocol-pills">${protoList}</div></div>
      <div id="infoErrKey" class="info-key hidden" style="color:var(--danger)">Error</div>
      <div id="infoErrVal" class="info-val hidden" style="color:var(--danger)"></div>
    `;
    document.getElementById("infoOpenDirBtn").addEventListener("click", () => {
      const t = getSelectedTorrent();
      if (t) api("/api/system/open-folder", "POST", { path: t.output_folder });
    });
    document.getElementById("infoCopyHashBtn").addEventListener("click", () => {
      const t = getSelectedTorrent();
      if (t) api("/api/system/copy", "POST", { text: t.info_hash }).then(() => showToast(tr("toast_copied_hash")));
    });
    document.getElementById("infoCopyMagnetBtn").addEventListener("click", () => {
      const t = getSelectedTorrent();
      if (t) api("/api/system/copy", "POST", { text: `magnet:?xt=urn:btih:${t.info_hash}` }).then(() => showToast(tr("toast_copied_magnet")));
    });
    domCache.infoRefs = {
      status: document.getElementById("infoStatusVal"),
      folder: document.getElementById("infoFolderVal"),
      hash: document.getElementById("infoHashVal"),
      bytes: document.getElementById("infoBytesVal"),
      pieces: document.getElementById("infoPiecesVal"),
      protos: document.getElementById("infoProtoPills"),
      errKey: document.getElementById("infoErrKey"),
      errVal: document.getElementById("infoErrVal"),
    };
    domCache.infoBuilt = true;
    return domCache.infoRefs;
  }

  function renderInfoTab(t) {
    const refs = ensureInfoGridBuilt();
    setText(refs.status, getLocalizedStatus(t));
    setText(refs.folder, t.output_folder);
    setText(refs.hash, t.info_hash);
    setText(refs.bytes, `${fmtBytes(t.progress_bytes)} / ${fmtBytes(t.uploaded_bytes)}`);
    setText(refs.pieces, `${t.total_pieces} · ${t.peers_live} (${t.peers_seeders} / ${t.peers_seen})`);
    if (refs.protos && !refs.protos.children.length && state.appMeta?.protocols) {
      refs.protos.innerHTML = state.appMeta.protocols.map((p) => `<span class="proto-chip">${escHtml(p)}</span>`).join("");
    }
    const hasErr = !!t.error_message;
    refs.errKey.classList.toggle("hidden", !hasErr);
    refs.errVal.classList.toggle("hidden", !hasErr);
    if (hasErr) setText(refs.errVal, t.error_message);
  }

  function renderBandwidthTab(snap) {
    const bw = snap.bandwidth;
    if (!bw) return;
    setText(document.getElementById("bwTodayTotal"), fmtBytes((bw.today_down_bytes || 0) + (bw.today_up_bytes || 0)));
    setText(document.getElementById("bwTodaySplit"), `↓ ${fmtBytes(bw.today_down_bytes)} · ↑ ${fmtBytes(bw.today_up_bytes)}`);
    setText(document.getElementById("bwWeekTotal"), fmtBytes((bw.week_down_bytes || 0) + (bw.week_up_bytes || 0)));
    setText(document.getElementById("bwWeekSplit"), `↓ ${fmtBytes(bw.week_down_bytes)} · ↑ ${fmtBytes(bw.week_up_bytes)}`);
    setText(document.getElementById("bwMonthTotal"), fmtBytes((bw.month_down_bytes || 0) + (bw.month_up_bytes || 0)));
    setText(document.getElementById("bwMonthSplit"), `↓ ${fmtBytes(bw.month_down_bytes)} · ↑ ${fmtBytes(bw.month_up_bytes)}`);
    setText(document.getElementById("bwAllTotal"), fmtBytes((bw.all_time_down_bytes || 0) + (bw.all_time_up_bytes || 0)));
    setText(document.getElementById("bwAllSplit"), `↓ ${fmtBytes(bw.all_time_down_bytes)} · ↑ ${fmtBytes(bw.all_time_up_bytes)}`);
    if (state.activeTab === "bandwidth") drawBandwidthChart();
  }

  function renderStaticKpis(snap, selected) {
    const seeds = selected ? selected.peers_seeders : snap.torrents.reduce((s, t) => s + t.peers_seeders, 0);
    const peers = selected ? selected.peers_live : snap.torrents.reduce((s, t) => s + t.peers_live, 0);
    const countries = selected ? selected.countries.length : snap.all_countries.length;

    setText(document.getElementById("kpiSeeds"), String(seeds));
    setText(document.getElementById("kpiPeersCountries"), `${peers} / ${countries}`);
    setText(document.getElementById("kpiLastLabel"), selected ? tr("kpi_eta") : tr("kpi_limit"));
    setText(document.getElementById("kpiLastValue"), selected ? computeLocalizedEta(selected) : formatLimitSummary(snap));
  }

  function renderAll() {
    const snap = state.snapshot;
    if (!snap) return;

    const dot = document.getElementById("statusDot");
    const stText = document.getElementById("statusText");
    const dotClass = snap.init_error ? "status-dot error" : (snap.ready ? "status-dot ready" : "status-dot");
    if (dot.className !== dotClass) dot.className = dotClass;

    if (snap.init_error) setText(stText, tr("status_engine_err"));
    else if (!snap.ready) setText(stText, tr("status_starting"));
    else {
      const parts = [];
      if (snap.dht_enabled) parts.push("DHT");
      if (snap.utp_enabled) parts.push("uTP");
      setText(stText, parts.length ? `${parts.join(" · ")} ${tr("status_active")}` : tr("status_trackers"));
    }

    ["all", "active", "completed", "paused", "error"].forEach((key) => {
      const el = document.querySelector(`[data-count="${key}"]`);
      if (el) setText(el, snap.torrents.filter((t) => matchesFilter(t, key)).length);
    });

    let selected = getSelectedTorrent();
    if (state.selectedId !== null && !selected) {
      state.selectedId = null;
      if (state.activeTab === "files" || state.activeTab === "info") switchTab("speed");
    }

    ensureTimelineScope(snap, selected, performance.now());
    renderTorrentList(snap);

    setText(document.getElementById("tabPeerCount"), selected ? selected.peers.length : snap.all_peers.length);
    document.getElementById("tabFilesBtn").classList.toggle("hidden", !selected);
    document.getElementById("tabInfoBtn").classList.toggle("hidden", !selected);
    document.getElementById("btnResetScope").classList.toggle("hidden", !selected);

    const scopeEl = document.getElementById("selectedScopeTitle");
    if (selected) {
      setText(document.getElementById("tabFileCount"), selected.files.length);
      setText(scopeEl, `—  ${selected.name}`);
      scopeEl.classList.remove("hidden");
    } else {
      scopeEl.classList.add("hidden");
    }

    renderStaticKpis(snap, selected);
    renderPeerCards(snap, selected);
    renderBandwidthTab(snap);
    if (selected) {
      renderFilesTab(selected);
      renderInfoTab(selected);
    }
  }

  function fitCanvas(canvas) {
    const rect = canvas.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const w = Math.max(1, Math.floor(rect.width));
    const h = Math.max(1, Math.floor(rect.height));
    const width = Math.round(w * dpr);
    const height = Math.round(h * dpr);
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    const ctx = canvas.getContext("2d");
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    return { ctx, w, h };
  }

  function drawBandwidthChart() {
    if (state.activeTab !== "bandwidth" || !state.snapshot?.bandwidth || deck.classList.contains("collapsed")) return;
    const canvas = document.getElementById("bandwidthCanvas");
    const { ctx, w, h } = fitCanvas(canvas);
    ctx.clearRect(0, 0, w, h);
    if (w < 80 || h < 60) return;

    const series = (state.snapshot.bandwidth.daily_series || []).slice(-state.bwDays);
    if (!series.length) return;

    const styles = getComputedStyle(document.documentElement);
    const colGrid = styles.getPropertyValue("--border-subtle").trim() || "rgba(255,255,255,0.08)";
    const colMuted = styles.getPropertyValue("--text-secondary").trim() || "#838ea3";
    const pal = getActivePalette();

    const maxBytes = Math.max(1024 * 1024, ...series.map((d) => (d.down_bytes || 0) + (d.up_bytes || 0)));
    const padL = 12, padR = 12, padT = 22, padB = 22;
    const plotW = Math.max(20, w - padL - padR);
    const usableH = Math.max(18, h - padT - padB);

    ctx.strokeStyle = colGrid;
    ctx.lineWidth = 1;
    [0.33, 0.66, 1.0].forEach((f) => {
      const y = Math.round(h - padB - usableH * f) + 0.5;
      ctx.beginPath(); ctx.moveTo(padL, y); ctx.lineTo(w - padR, y); ctx.stroke();
    });
    ctx.fillStyle = colMuted;
    ctx.font = "10px Segoe UI, sans-serif";
    ctx.fillText(`${tr("peak_lbl")}: ${fmtBytes(maxBytes)}`, padL, 14);

    const step = plotW / series.length;
    const barW = Math.max(4, Math.min(24, step * 0.62));
    const hitboxes = [];

    series.forEach((pt, idx) => {
      const x = padL + idx * step + (step - barW) * 0.5;
      const dlH = ((pt.down_bytes || 0) / maxBytes) * usableH;
      const ulH = ((pt.up_bytes || 0) / maxBytes) * usableH;
      const hovered = state.bwHoverIdx === idx;
      const totalH = Math.max(2, dlH + ulH);

      hitboxes.push({
        x0: padL + idx * step,
        x1: padL + (idx + 1) * step,
        tooltip: `${pt.date}\n↓ ${fmtBytes(pt.down_bytes)}\n↑ ${fmtBytes(pt.up_bytes)}`
      });

      const yBase = h - padB;
      if (dlH > 0) {
        ctx.fillStyle = hovered ? pal.dl[2] : colorWithAlpha(pal.dl[1], 0.85);
        ctx.beginPath();
        ctx.roundRect(x, yBase - dlH, barW, dlH, ulH > 0 ? [0, 0, 3, 3] : 3);
        ctx.fill();
      }
      if (ulH > 0) {
        ctx.fillStyle = hovered ? pal.seed[1] : colorWithAlpha(pal.seed[0], 0.85);
        ctx.beginPath();
        ctx.roundRect(x, yBase - totalH, barW, ulH, dlH > 0 ? [3, 3, 0, 0] : 3);
        ctx.fill();
      }
      if (dlH === 0 && ulH === 0) {
        ctx.fillStyle = colorWithAlpha(colMuted, 0.22);
        ctx.fillRect(x, yBase - 2, barW, 2);
      }

      if (state.bwDays <= 7 || idx % 5 === 0 || idx === series.length - 1) {
        ctx.fillStyle = colMuted;
        ctx.font = "9.5px Segoe UI, sans-serif";
        ctx.textAlign = "center";
        ctx.fillText(pt.date, x + barW * 0.5, h - 7);
      }
    });
    state.bwHitboxes = hitboxes;
  }

  const bwCanvas = document.getElementById("bandwidthCanvas");
  const bwTip = document.getElementById("bwTooltip");
  bwCanvas.addEventListener("mousemove", (e) => {
    const rect = bwCanvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const idx = state.bwHitboxes.findIndex((b) => x >= b.x0 && x <= b.x1);
    state.bwHoverIdx = idx;
    if (idx >= 0) {
      bwTip.textContent = state.bwHitboxes[idx].tooltip;
      bwTip.style.left = `${Math.min(rect.width - 135, x + 12)}px`;
      bwTip.style.top = "12px";
      bwTip.classList.remove("hidden");
    } else {
      bwTip.classList.add("hidden");
    }
    drawBandwidthChart();
  });
  bwCanvas.addEventListener("mouseleave", () => {
    state.bwHoverIdx = -1;
    bwTip.classList.add("hidden");
    drawBandwidthChart();
  });

  settingsThemeSelect.addEventListener("change", updateSettingsPalettePreview);

  function setAmbientTheme(theme) {
    const effect = theme === "new_year"
      ? festiveSnow
      : (Object.hasOwn(AetherThemes, theme) ? AetherThemes[theme].particles : null);
    if (effect === ambientTheme) return;
    ambientTheme = effect;
    ambientCanvas.classList.toggle("hidden", !effect);
    ambientElapsed = 0;
    ambientParticles = effect ? Array.from({ length: effect.count }, () => ({
      x: Math.random(),
      y: Math.random(),
      r: 0.7 + Math.random() * 1.8,
      v: effect.speed * (0.55 + Math.random() * 0.9),
      drift: (Math.random() - 0.5) * effect.drift,
      phase: Math.random() * Math.PI * 2,
      opacity: 0.18 + Math.random() * 0.42,
    })) : [];
  }

  function drawAmbientParticles(dt, now) {
    if (!ambientTheme || reducedMotion.matches) return;
    ambientElapsed += dt;
    if (ambientElapsed < 1 / 30) return;
    const step = ambientElapsed;
    ambientElapsed = 0;
    const { ctx, w, h } = fitCanvas(ambientCanvas);
    ctx.clearRect(0, 0, w, h);
    const { shape, color } = ambientTheme;
    ambientParticles.forEach((p) => {
      p.y += p.v * step;
      p.x += p.drift * step;
      if (p.y > 1.02 || p.y < -0.02) {
        p.y = p.v > 0 ? -0.02 : 1.02;
        p.x = Math.random();
      }
      if (p.x < 0) p.x += 1;
      if (p.x > 1) p.x -= 1;
      const x = p.x * w;
      const y = p.y * h;
      const phase = now * 0.001 + p.phase;
      ctx.fillStyle = colorWithAlpha(color, shape === "glow" ? p.opacity * (0.55 + 0.4 * Math.sin(phase)) : p.opacity);
      if (shape === "pixel") {
        ctx.fillRect(Math.round(x), Math.round(y), Math.ceil(p.r), Math.ceil(p.r));
        return;
      }
      ctx.beginPath();
      if (shape === "petal") ctx.ellipse(x, y, p.r * 1.9, p.r, phase, 0, Math.PI * 2);
      else ctx.arc(x, y, p.r, 0, Math.PI * 2);
      ctx.fill();
    });
  }

  function drawStringsViz(ctx, w, h, now, dlNorm, ulNorm, pal, colText) {
    const t = now * 0.0012;
    const cx = w * 0.5;
    const cy = h * 0.52;
    const numStrings = 42;

    ctx.save();
    ctx.beginPath(); ctx.rect(0, 0, w, h); ctx.clip();

    const axisGrad = ctx.createLinearGradient(0, 12, 0, h - 12);
    axisGrad.addColorStop(0, "rgba(255,255,255,0)");
    axisGrad.addColorStop(0.5, colorWithAlpha(pal.dl[2], 0.38));
    axisGrad.addColorStop(1, "rgba(255,255,255,0)");
    ctx.strokeStyle = axisGrad;
    ctx.lineWidth = 1;
    ctx.beginPath(); ctx.moveTo(cx, 12); ctx.lineTo(cx, h - 12); ctx.stroke();

    if (state.showDown) {
      const spread = 0.24 + dlNorm * 0.72;
      const dlGrad = ctx.createLinearGradient(0, 0, cx, 0);
      dlGrad.addColorStop(0, colorWithAlpha(pal.dl[0], 0.16 + dlNorm * 0.45));
      dlGrad.addColorStop(0.55, colorWithAlpha(pal.dl[1], 0.35 + dlNorm * 0.5));
      dlGrad.addColorStop(1, colorWithAlpha(pal.dl[2], 0.78));
      ctx.strokeStyle = dlGrad;
      for (let i = 0; i < numStrings; i++) {
        const frac = (i / (numStrings - 1)) * 2 - 1;
        const startY = cy + frac * (h * 0.46 * spread) + Math.sin(t * 1.45 + i * 0.38) * (4 + dlNorm * 14);
        const c1x = cx * 0.38, c1y = cy + frac * (h * 0.34 * spread) + Math.cos(t * 1.1 + i * 0.25) * (6 + dlNorm * 10);
        const c2x = cx * 0.78, c2y = cy + frac * (h * 0.08 * spread);
        ctx.lineWidth = 0.75 + dlNorm * 0.65;
        ctx.beginPath(); ctx.moveTo(-6, startY); ctx.bezierCurveTo(c1x, c1y, c2x, c2y, cx, cy + frac * 3); ctx.stroke();

        if (dlNorm > 0.015 && i % 3 === 0) {
          const pt = (t * (0.25 + dlNorm * 1.15) + i * 0.17) % 1;
          const u = 1 - pt;
          const px = u*u*u*(-6) + 3*u*u*pt*c1x + 3*u*pt*pt*c2x + pt*pt*pt*cx;
          const py = u*u*u*startY + 3*u*u*pt*c1y + 3*u*pt*pt*c2y + pt*pt*pt*(cy + frac * 3);
          ctx.fillStyle = "#ffffff"; ctx.beginPath(); ctx.arc(px, py, 1.3 + dlNorm * 1.1, 0, Math.PI * 2); ctx.fill();
        }
      }
    }

    if (state.showUp) {
      const spread = 0.22 + ulNorm * 0.74;
      const ulGrad = ctx.createLinearGradient(cx, 0, w, 0);
      ulGrad.addColorStop(0, colorWithAlpha(pal.dl[2], 0.65));
      ulGrad.addColorStop(0.45, colorWithAlpha(pal.seed[0], 0.38 + ulNorm * 0.5));
      ulGrad.addColorStop(1, colorWithAlpha(pal.seed[1], 0.16 + ulNorm * 0.45));
      ctx.strokeStyle = ulGrad;
      for (let i = 0; i < numStrings; i++) {
        const frac = (i / (numStrings - 1)) * 2 - 1;
        const endY = cy + frac * (h * 0.46 * spread) + Math.cos(t * 1.35 + i * 0.42) * (4 + ulNorm * 14);
        const c1x = cx + (w - cx) * 0.24, c1y = cy + frac * (h * 0.09 * spread);
        const c2x = cx + (w - cx) * 0.64, c2y = cy + frac * (h * 0.34 * spread) + Math.sin(t * 1.1 + i * 0.27) * (6 + ulNorm * 10);
        ctx.lineWidth = 0.75 + ulNorm * 0.65;
        ctx.beginPath(); ctx.moveTo(cx, cy + frac * 3); ctx.bezierCurveTo(c1x, c1y, c2x, c2y, w + 6, endY); ctx.stroke();

        if (ulNorm > 0.015 && i % 3 === 0) {
          const pt = (t * (0.25 + ulNorm * 1.15) + i * 0.21) % 1;
          const u = 1 - pt;
          const px = u*u*u*cx + 3*u*u*pt*c1x + 3*u*pt*pt*c2x + pt*pt*pt*(w + 6);
          const py = u*u*u*(cy + frac * 3) + 3*u*u*pt*c1y + 3*u*pt*pt*c2y + pt*pt*pt*endY;
          ctx.fillStyle = "#ffffff"; ctx.beginPath(); ctx.arc(px, py, 1.3 + ulNorm * 1.1, 0, Math.PI * 2); ctx.fill();
        }
      }
    }

    const orbR = 16 + (dlNorm + ulNorm) * 14;
    const orbGrad = ctx.createRadialGradient(cx, cy, 0, cx, cy, orbR);
    orbGrad.addColorStop(0, "rgba(255,255,255,0.92)");
    orbGrad.addColorStop(0.28, colorWithAlpha(pal.dl[2], 0.55));
    orbGrad.addColorStop(1, "rgba(0,0,0,0)");
    ctx.fillStyle = orbGrad; ctx.beginPath(); ctx.arc(cx, cy, orbR, 0, Math.PI * 2); ctx.fill();

    ctx.font = "600 10.5px Segoe UI, sans-serif";
    ctx.fillStyle = colText;
    ctx.textAlign = "left"; ctx.fillText(`${tr("lbl_download_short")} · ${fmtSpeed(smooth.downBps)}`, 12, 16);
    ctx.textAlign = "right"; ctx.fillText(`${fmtSpeed(smooth.upBps)} · ${tr("lbl_upload_short")}`, w - 12, 16);
    ctx.restore();
  }

  function drawAuroraViz(ctx, w, h, now, dlNorm, ulNorm, pal, colText) {
    const t = now * 0.0014;
    const base = h - 10;
    const cx = w * 0.52;
    const plumes = [];
    if (state.showDown) {
      plumes.push(
        { x: w * 0.13, col: pal.dl[0], amp: 0.25 + dlNorm * 0.68, phase: 0.0 },
        { x: w * 0.29, col: pal.dl[1], amp: 0.22 + dlNorm * 0.62, phase: 1.5 },
        { x: w * 0.44, col: pal.dl[2], amp: 0.20 + dlNorm * 0.58, phase: 3.1 }
      );
    }
    if (state.showUp) {
      plumes.push(
        { x: w * 0.69, col: pal.seed[0], amp: 0.20 + ulNorm * 0.64, phase: 0.8 },
        { x: w * 0.86, col: pal.seed[1], amp: 0.22 + ulNorm * 0.68, phase: 2.3 }
      );
    }
    ctx.save();
    plumes.forEach((p) => {
      const pulse = 0.88 + 0.12 * Math.sin(t + p.phase);
      const height = Math.max(26, (h - 30) * p.amp * pulse);
      const rx = w * 0.19;
      const g = ctx.createRadialGradient(p.x, base, 4, p.x, base - height * 0.28, Math.max(rx, height));
      g.addColorStop(0, colorWithAlpha(p.col, 0.58));
      g.addColorStop(0.45, colorWithAlpha(p.col, 0.26));
      g.addColorStop(1, colorWithAlpha(p.col, 0.0));
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.ellipse(p.x, base, rx, height, 0, Math.PI, Math.PI * 2); ctx.fill();
    });
    const floorGrad = ctx.createLinearGradient(0, 0, w, 0);
    floorGrad.addColorStop(0, pal.dl[0]); floorGrad.addColorStop(0.3, pal.dl[1]); floorGrad.addColorStop(0.52, pal.dl[2]); floorGrad.addColorStop(0.75, pal.seed[0]); floorGrad.addColorStop(1, pal.seed[1]);
    ctx.fillStyle = floorGrad; ctx.fillRect(0, base - 1.5, w, 2);
    ctx.strokeStyle = colorWithAlpha(colText, 0.16); ctx.setLineDash([3, 4]);
    ctx.beginPath(); ctx.moveTo(cx, 22); ctx.lineTo(cx, base - 4); ctx.stroke(); ctx.setLineDash([]);
    ctx.font = "600 10.5px Segoe UI, sans-serif"; ctx.fillStyle = colText;
    ctx.textAlign = "left"; ctx.fillText(`${tr("lbl_download_short")} · ${fmtSpeed(smooth.downBps)}`, 12, 16);
    ctx.textAlign = "right"; ctx.fillText(`${fmtSpeed(smooth.upBps)} · ${tr("lbl_upload_short")}`, w - 12, 16);
    ctx.restore();
  }

  function drawHarmonicViz(ctx, w, h, now, dlNorm, ulNorm, pal, colGrid, colText) {
    const t = now * 0.0018;
    const padTop = 24, padBot = 14, usableH = Math.max(20, h - padTop - padBot);
    ctx.save();
    ctx.strokeStyle = colorWithAlpha(pal.dl[1], 0.18); ctx.lineWidth = 1;
    for (let c = 1; c < 10; c++) {
      const x = Math.round((w * c) / 10) + 0.5;
      ctx.beginPath(); ctx.moveTo(x, padTop - 4); ctx.lineTo(x, h - padBot + 4); ctx.stroke();
    }
    ctx.strokeStyle = colGrid;
    [0.2, 0.4, 0.6, 0.8].forEach((f) => {
      const y = Math.round(h - padBot - usableH * f) + 0.5;
      ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(w, y); ctx.stroke();
    });

    const waves = [];
    if (state.showDown) {
      waves.push(
        { col: pal.dl[2], freq: 3.1, spd: 1.4, focus: 0.25, norm: dlNorm, width: 1.9 },
        { col: pal.dl[0], freq: 4.4, spd: -1.1, focus: 0.30, norm: dlNorm * 0.72, width: 1.35 }
      );
    }
    if (state.showUp) waves.push({ col: pal.seed[1], freq: 3.5, spd: 1.25, focus: 0.76, norm: ulNorm, width: 1.8 });

    const steps = Math.max(48, Math.floor(w / 4));
    waves.forEach((wv) => {
      ctx.beginPath();
      for (let i = 0; i <= steps; i++) {
        const u = i / steps;
        const dist = (u - wv.focus) / 0.28;
        const env = Math.exp(-dist * dist);
        const carrier = 0.5 + 0.5 * Math.sin(u * Math.PI * wv.freq - t * wv.spd);
        const harmonic = 0.5 + 0.5 * Math.cos(u * Math.PI * (wv.freq * 1.9) + t * 0.9);
        const amp = (0.04 + wv.norm * 0.84) * env * (0.45 + 0.35 * carrier + 0.2 * harmonic);
        const y = h - padBot - Math.min(1, amp) * usableH;
        if (i === 0) ctx.moveTo(u * w, y); else ctx.lineTo(u * w, y);
      }
      ctx.strokeStyle = wv.col; ctx.lineWidth = wv.width; ctx.shadowColor = wv.col; ctx.shadowBlur = 10; ctx.stroke(); ctx.shadowBlur = 0;
    });

    ctx.font = "600 10.5px Segoe UI, sans-serif"; ctx.fillStyle = colText;
    ctx.textAlign = "left"; ctx.fillText(`${tr("lbl_download_short")}: ${fmtSpeed(smooth.downBps)}`, 10, 15);
    ctx.textAlign = "right"; ctx.fillText(`${tr("lbl_upload_short")}: ${fmtSpeed(smooth.upBps)}`, w - 10, 15);
    ctx.restore();
  }

  function drawSplineViz(ctx, w, h, now, scaleMax, rawPeak, pal, colGrid, colText, stepped = false) {
    const cutoff = now - SPEED_WINDOW_MS;
    const visiblePts = smooth.timeline.filter((pt) => pt.t >= cutoff - 600);
    if (visiblePts.length < 2) return;
    const padTop = 24, padBot = 12, padLeft = 0, padRight = 10;
    const plotW = Math.max(20, w - padLeft - padRight), usableH = Math.max(14, h - padTop - padBot);

    const gridInterval = 3000;
    const firstTick = Math.floor(cutoff / gridInterval) * gridInterval;
    ctx.strokeStyle = colorWithAlpha(colText, 0.12); ctx.lineWidth = 1;
    for (let gt = firstTick; gt <= now; gt += gridInterval) {
      const gx = padLeft + ((gt - cutoff) / SPEED_WINDOW_MS) * plotW;
      if (gx >= padLeft && gx <= padLeft + plotW) { ctx.beginPath(); ctx.moveTo(gx, padTop - 4); ctx.lineTo(gx, h - padBot + 4); ctx.stroke(); }
    }
    ctx.strokeStyle = colGrid;
    [0.25, 0.5, 0.75].forEach((f) => {
      const y = Math.round(h - padBot - usableH * f) + 0.5;
      ctx.beginPath(); ctx.moveTo(padLeft, y); ctx.lineTo(w, y); ctx.stroke();
    });
    ctx.fillStyle = colText; ctx.font = "10.5px Segoe UI, sans-serif";
    ctx.fillText(`${tr("peak_lbl")}: ${fmtSpeed(rawPeak)}`, 10, 15);

    function drawSpline(extractor, strokeColors, glowColor) {
      const pts = visiblePts.map((p) => ({
        x: padLeft + Math.max(-0.04, Math.min(1.0, (p.t - cutoff) / SPEED_WINDOW_MS)) * plotW,
        y: h - padBot - Math.min(1, Math.max(0, extractor(p) / scaleMax)) * usableH,
      }));
      const liveVal = extractor({ down: smooth.downBps, up: smooth.upBps });
      const endY = h - padBot - Math.min(1, Math.max(0, liveVal / scaleMax)) * usableH;
      const endX = padLeft + plotW;
      if (endX - pts[pts.length - 1].x > 0.5) pts.push({ x: endX, y: endY });
      else { pts[pts.length - 1].x = endX; pts[pts.length - 1].y = endY; }

      ctx.save(); ctx.beginPath(); ctx.moveTo(pts[0].x, pts[0].y);
      for (let i = 0; i < pts.length - 1; i++) {
        const next = pts[i + 1];
        if (stepped) {
          ctx.lineTo(next.x, pts[i].y);
          ctx.lineTo(next.x, next.y);
        } else {
          ctx.quadraticCurveTo(pts[i].x, pts[i].y, (pts[i].x + next.x) * 0.5, (pts[i].y + next.y) * 0.5);
        }
      }
      const last = pts[pts.length - 1];
      ctx.lineTo(last.x, last.y);
      const lineGrad = ctx.createLinearGradient(0, 0, w, 0);
      strokeColors.forEach((c, idx) => lineGrad.addColorStop(idx / Math.max(1, strokeColors.length - 1), c));
      ctx.strokeStyle = lineGrad; ctx.lineWidth = 2.1; ctx.shadowColor = glowColor; ctx.shadowBlur = 12; ctx.stroke();

      ctx.shadowBlur = 0; ctx.lineTo(last.x, h); ctx.lineTo(pts[0].x, h); ctx.closePath();
      const grad = ctx.createLinearGradient(0, padTop, 0, h);
      grad.addColorStop(0, colorWithAlpha(glowColor, 0.28)); grad.addColorStop(1, colorWithAlpha(glowColor, 0.0));
      ctx.fillStyle = grad; ctx.fill();

      ctx.beginPath(); ctx.arc(last.x - 1, last.y, 4.5, 0, Math.PI * 2); ctx.fillStyle = glowColor; ctx.shadowColor = glowColor; ctx.shadowBlur = 14; ctx.fill();
      ctx.beginPath(); ctx.arc(last.x - 1, last.y, 2, 0, Math.PI * 2); ctx.fillStyle = "#ffffff"; ctx.fill();
      ctx.restore();
    }
    if (state.showUp) drawSpline((p) => p.up, pal.seed, pal.seed[1]);
    if (state.showDown) drawSpline((p) => p.down, pal.dl, pal.dl[2]);
  }

  function cubicPt(p0, p1, p2, p3, t) {
    const u = 1 - t;
    return u * u * u * p0 + 3 * u * u * t * p1 + 3 * u * t * t * p2 + t * t * t * p3;
  }

  function drawNodeHubGraph(ctx, w, h, nowMs, dt, collectHitboxes) {
    const snap = state.snapshot;
    if (!snap) return;
    const selected = getSelectedTorrent();
    const countries = selected ? selected.countries : snap.all_countries;
    const peers = selected ? selected.peers : snap.all_peers;
    const styles = getComputedStyle(document.documentElement);
    const colText = styles.getPropertyValue("--text-primary").trim() || "#eef2f9";
    const colMuted = styles.getPropertyValue("--text-secondary").trim() || "#838ea3";
    const colSurface = styles.getPropertyValue("--bg-menu").trim() || "rgba(14, 17, 26, 0.94)";
    const pal = getActivePalette();

    ctx.save();
    ctx.fillStyle = colorWithAlpha(colMuted, 0.14);
    for (let x = 14; x < w; x += 20) {
      for (let y = 14; y < h; y += 20) ctx.fillRect(x, y, 1.2, 1.2);
    }

    const cx = w * 0.5, cy = h * 0.52;
    const hubW = Math.min(188, Math.max(146, w * 0.28)), hubH = 66;
    const hubX = cx - hubW * 0.5, hubY = cy - hubH * 0.5;
    const timeSec = nowMs * 0.001;

    const take = countries.length > 8 ? 7 : countries.length;
    const rawItems = countries.slice(0, take).map((c) => ({
      code: c.country_code, name: c.country_name, peers: c.peer_count,
      dlSpeed: c.download_speed_bps || 0, ulSpeed: c.upload_speed_bps || 0,
      dlBytes: c.downloaded_bytes || 0, ulBytes: c.uploaded_bytes || 0, ips: c.sample_ips || [],
    }));
    if (countries.length > take) {
      const rest = countries.slice(take);
      rawItems.push({
        code: `+${rest.length}`, name: tr("other_countries"), peers: rest.reduce((s, c) => s + c.peer_count, 0),
        dlSpeed: rest.reduce((s, c) => s + (c.download_speed_bps || 0), 0), ulSpeed: rest.reduce((s, c) => s + (c.upload_speed_bps || 0), 0),
        dlBytes: rest.reduce((s, c) => s + (c.downloaded_bytes || 0), 0), ulBytes: rest.reduce((s, c) => s + (c.uploaded_bytes || 0), 0), ips: [],
      });
    }

    const nodeW = Math.min(138, Math.max(106, (w - hubW) * 0.25)), nodeH = 30;
    const marginX = Math.max(10, Math.min(20, (w - hubW) * 0.06));
    const hitboxes = [];

    const drawSide = (items, isLeft) => {
      const count = items.length;
      if (!count) return;
      const gap = Math.min(10, Math.max(4, (h - 36 - count * nodeH) / Math.max(1, count)));
      const totalH = count * nodeH + (count - 1) * gap;
      const startY = Math.max(20, cy - totalH * 0.5);

      items.forEach((c, idx) => {
        const key = `hub:${c.code}:${c.name}`;
        let sm = smooth.sankey.get(key);
        if (!sm) { sm = { dl: c.dlSpeed, ul: c.ulSpeed }; smooth.sankey.set(key, sm); }
        else { sm.dl = lerpExp(sm.dl, c.dlSpeed, 8.5, dt); sm.ul = lerpExp(sm.ul, c.ulSpeed, 8.5, dt); }

        const nx = isLeft ? marginX : (w - marginX - nodeW);
        const ny = startY + idx * (nodeH + gap);
        const pNodeX = isLeft ? nx + nodeW : nx, pNodeY = ny + nodeH * 0.5;
        const pHubX = isLeft ? hubX : hubX + hubW;
        const pHubY = cy + Math.max(-20, Math.min(20, (idx - (count - 1) * 0.5) * 9));

        const isSendingUp = sm.ul >= 8 || (sm.dl < 8 && c.ulBytes > c.dlBytes);
        const isGivingDown = sm.dl >= 8 || (!isSendingUp && (c.dlBytes > 0 || c.peers > 0));
        const wireCol = isSendingUp && !isGivingDown ? pal.seed[1] : (isSendingUp && isGivingDown ? "#34d399" : pal.dl[2]);

        const globalIdx = isLeft ? idx * 2 : idx * 2 + 1;
        const badgeCol = CHART_COLORS[globalIdx % CHART_COLORS.length];
        const hovered = collectHitboxes && state.sankeyHoverIdx === hitboxes.length;

        hitboxes.push({
          x0: nx - 2, y0: ny - 2, x1: nx + nodeW + 2, y1: ny + nodeH + 2,
          tooltip: `${c.name} [${c.code}]\n${tr("peers_lbl")}: ${c.peers}\n↓ ${fmtSpeed(sm.dl)} · ↑ ${fmtSpeed(sm.ul)}\n${tr("kpi_downloaded")}: ${fmtBytes(c.dlBytes)} · ${tr("kpi_uploaded")}: ${fmtBytes(c.ulBytes)}${c.ips.length ? `\nIP: ${c.ips.join(", ")}` : ""}`
        });

        const dx = Math.abs(pHubX - pNodeX) * 0.48;
        const c1x = isLeft ? pNodeX + dx : pNodeX - dx, c2x = isLeft ? pHubX - dx : pHubX + dx;

        ctx.save();
        ctx.beginPath(); ctx.moveTo(pNodeX, pNodeY); ctx.bezierCurveTo(c1x, pNodeY, c2x, pHubY, pHubX, pHubY);
        ctx.strokeStyle = colorWithAlpha(wireCol, hovered ? 0.92 : 0.56);
        ctx.lineWidth = hovered ? 2.1 : 1.5;
        if (hovered || sm.dl >= 8 || sm.ul >= 8) { ctx.shadowColor = wireCol; ctx.shadowBlur = hovered ? 12 : 7; }
        ctx.stroke(); ctx.shadowBlur = 0;

        if (sm.dl >= 8 || (c.dlBytes > 0 && !isSendingUp)) {
          const pulses = sm.dl >= 8 ? 2 : 1, spd = sm.dl >= 8 ? 0.58 : 0.18;
          for (let k = 0; k < pulses; k++) {
            const pt = (timeSec * spd + k / pulses + globalIdx * 0.19) % 1;
            ctx.beginPath(); ctx.arc(cubicPt(pNodeX, c1x, c2x, pHubX, pt), cubicPt(pNodeY, pNodeY, pHubY, pHubY, pt), 2.1, 0, Math.PI * 2);
            ctx.fillStyle = "#ffffff"; ctx.shadowColor = pal.dl[2]; ctx.shadowBlur = 8; ctx.fill(); ctx.shadowBlur = 0;
          }
        }
        if (sm.ul >= 8 || (c.ulBytes > 0 && isSendingUp)) {
          const pulses = sm.ul >= 8 ? 2 : 1, spd = sm.ul >= 8 ? 0.54 : 0.16;
          for (let k = 0; k < pulses; k++) {
            const pt = 1 - ((timeSec * spd + k / pulses + globalIdx * 0.23) % 1);
            ctx.beginPath(); ctx.arc(cubicPt(pNodeX, c1x, c2x, pHubX, pt), cubicPt(pNodeY, pNodeY, pHubY, pHubY, pt), 2.0, 0, Math.PI * 2);
            ctx.fillStyle = "#fef3c7"; ctx.shadowColor = pal.seed[1]; ctx.shadowBlur = 8; ctx.fill(); ctx.shadowBlur = 0;
          }
        }

        const midX = cubicPt(pNodeX, c1x, c2x, pHubX, 0.52), midY = cubicPt(pNodeY, pNodeY, pHubY, pHubY, 0.52);
        const wireLabel = sm.dl >= 8 && sm.ul >= 8 ? `↓${fmtSpeed(sm.dl)} ↑${fmtSpeed(sm.ul)}`
          : sm.dl >= 8 ? `↓ ${fmtSpeed(sm.dl)}` : sm.ul >= 8 ? `↑ ${fmtSpeed(sm.ul)}` : (c.dlBytes > 0 ? `↓ ${fmtBytes(c.dlBytes)}` : `${c.peers}`);
        ctx.font = "600 9.5px Segoe UI, sans-serif";
        const tw = ctx.measureText(wireLabel).width + 12;
        ctx.fillStyle = colSurface; ctx.strokeStyle = colorWithAlpha(wireCol, 0.48); ctx.lineWidth = 1;
        ctx.beginPath(); ctx.roundRect(midX - tw * 0.5, midY - 8.5, tw, 17, 8.5); ctx.fill(); ctx.stroke();
        ctx.fillStyle = wireCol; ctx.textAlign = "center"; ctx.textBaseline = "middle"; ctx.fillText(wireLabel, midX, midY + 0.5);

        ctx.beginPath(); ctx.arc(pNodeX, pNodeY, 3.3, 0, Math.PI * 2); ctx.fillStyle = badgeCol; ctx.fill();
        ctx.beginPath(); ctx.arc(pHubX, pHubY, 3.6, 0, Math.PI * 2); ctx.fillStyle = wireCol; ctx.shadowColor = wireCol; ctx.shadowBlur = 10; ctx.fill(); ctx.shadowBlur = 0;

        ctx.fillStyle = colSurface; ctx.strokeStyle = hovered ? badgeCol : colorWithAlpha(badgeCol, 0.36); ctx.lineWidth = hovered ? 1.5 : 1;
        ctx.beginPath(); ctx.roundRect(nx, ny, nodeW, nodeH, 8); ctx.fill(); ctx.stroke();

        ctx.fillStyle = colorWithAlpha(badgeCol, 0.18);
        ctx.beginPath(); ctx.roundRect(nx + 6, ny + 6, 26, 18, 4.5); ctx.fill();
        ctx.fillStyle = badgeCol; ctx.font = "700 9px Segoe UI, sans-serif"; ctx.textAlign = "center";
        ctx.fillText(c.code.slice(0, 3), nx + 19, ny + 15.5);

        ctx.textAlign = "left"; ctx.fillStyle = colText; ctx.font = "600 10.5px Segoe UI, sans-serif";
        const maxChars = nodeW >= 128 ? 11 : 8;
        const shortName = c.name.length > maxChars ? `${c.name.slice(0, maxChars - 1)}…` : c.name;
        ctx.fillText(`${shortName} · ${c.peers}`, nx + 38, ny + 15.5);
        ctx.restore();
      });
    };

    drawSide(rawItems.filter((_, i) => i % 2 === 0), true);
    drawSide(rawItems.filter((_, i) => i % 2 === 1), false);

    const hubHovered = collectHitboxes && state.sankeyHoverIdx === hitboxes.length;
    const statusText = smooth.downBps >= 8 ? tr("st_downloading") : smooth.upBps >= 8 ? tr("st_seeding") : (peers.length > 0 ? tr("hub_connected") : tr("hub_waiting"));
    const statusCol = smooth.downBps >= 8 ? pal.dl[2] : smooth.upBps >= 8 ? pal.seed[1] : (peers.length > 0 ? "#34d399" : colMuted);

    hitboxes.push({
      x0: hubX, y0: hubY, x1: hubX + hubW, y1: hubY + hubH,
      tooltip: `${selected ? selected.name : tr("hub_pc")}\n${tr("countries_lbl")}: ${countries.length} · ${tr("peers_lbl")}: ${peers.length}\n↓ ${fmtSpeed(smooth.downBps)} · ↑ ${fmtSpeed(smooth.upBps)}`
    });

    ctx.save();
    ctx.fillStyle = colSurface; ctx.strokeStyle = hubHovered ? pal.dl[2] : colorWithAlpha(statusCol, 0.5);
    ctx.lineWidth = 1.4; ctx.shadowColor = colorWithAlpha(statusCol, 0.28); ctx.shadowBlur = 22;
    ctx.beginPath(); ctx.roundRect(hubX, hubY, hubW, hubH, 12); ctx.fill(); ctx.shadowBlur = 0; ctx.stroke();

    [hubY, hubY + hubH].forEach((py, idx) => {
      const gemCol = idx === 0 ? pal.dl[2] : pal.seed[1];
      ctx.beginPath(); ctx.arc(cx, py, 3.6, 0, Math.PI * 2); ctx.fillStyle = gemCol; ctx.shadowColor = gemCol; ctx.shadowBlur = 10; ctx.fill();
      ctx.beginPath(); ctx.arc(cx, py, 1.5, 0, Math.PI * 2); ctx.fillStyle = "#ffffff"; ctx.fill();
    });
    ctx.shadowBlur = 0;

    ctx.fillStyle = colorWithAlpha(colMuted, 0.14);
    ctx.beginPath(); ctx.roundRect(hubX + 10, hubY + 10, 26, 26, 7); ctx.fill();
    ctx.strokeStyle = pal.dl[2]; ctx.lineWidth = 1.4;
    if (selected) {
      ctx.strokeRect(hubX + 17.5, hubY + 15.5, 11, 14);
      ctx.beginPath(); ctx.moveTo(hubX + 20, hubY + 21); ctx.lineTo(hubX + 26, hubY + 21); ctx.moveTo(hubX + 20, hubY + 24.5); ctx.lineTo(hubX + 26, hubY + 24.5); ctx.stroke();
    } else {
      ctx.strokeRect(hubX + 16, hubY + 16.5, 14, 9.5);
      ctx.beginPath(); ctx.moveTo(hubX + 20, hubY + 29); ctx.lineTo(hubX + 26, hubY + 29); ctx.stroke();
    }

    ctx.textAlign = "left"; ctx.textBaseline = "middle"; ctx.fillStyle = colText; ctx.font = "700 11.5px Segoe UI, sans-serif";
    const hubName = selected ? selected.name : tr("hub_pc");
    const maxHubChars = hubW >= 170 ? 17 : 12;
    ctx.fillText(hubName.length > maxHubChars ? `${hubName.slice(0, maxHubChars - 1)}…` : hubName, hubX + 43, hubY + 18);
    ctx.fillStyle = colMuted; ctx.font = "500 10px Segoe UI, sans-serif";
    ctx.fillText(`↓ ${fmtSpeed(smooth.downBps)} · ↑ ${fmtSpeed(smooth.upBps)}`, hubX + 43, hubY + 31);

    const dotCount = Math.min(3, Math.max(1, countries.length));
    for (let d = 0; d < dotCount; d++) {
      ctx.beginPath(); ctx.arc(hubX + 16 + d * 8, hubY + 51, 5, 0, Math.PI * 2);
      ctx.fillStyle = countries.length ? CHART_COLORS[d % CHART_COLORS.length] : colMuted; ctx.fill();
      ctx.strokeStyle = colSurface; ctx.lineWidth = 1.4; ctx.stroke();
    }
    ctx.fillStyle = colMuted; ctx.font = "600 9.5px Segoe UI, sans-serif";
    ctx.fillText(`${countries.length} · ${peers.length}`, hubX + 22 + dotCount * 8, hubY + 51.5);

    ctx.font = "600 9.5px Segoe UI, sans-serif";
    const stW = ctx.measureText(statusText).width + 12, stX = hubX + hubW - stW - 9, stY = hubY + 42.5;
    ctx.fillStyle = colorWithAlpha(statusCol, 0.16); ctx.strokeStyle = colorWithAlpha(statusCol, 0.45); ctx.lineWidth = 1;
    ctx.beginPath(); ctx.roundRect(stX, stY, stW, 17, 5); ctx.fill(); ctx.stroke();
    ctx.fillStyle = statusCol; ctx.textAlign = "center"; ctx.fillText(statusText, stX + stW * 0.5, stY + 8.8);
    ctx.restore();

    if (collectHitboxes) state.sankeyHitboxes = hitboxes;
  }

  function drawSpeedChart(now, dt) {
    if (state.activeTab !== "speed" || !state.snapshot || deck.classList.contains("collapsed")) {
      sonar.scope = null;
      return;
    }
    const canvas = document.getElementById("speedCanvas");
    const { ctx, w, h } = fitCanvas(canvas);
    ctx.clearRect(0, 0, w, h);
    if (w < 60 || h < 48) return;

    const styles = getComputedStyle(document.documentElement);
    const colGrid = styles.getPropertyValue("--border-subtle").trim() || "rgba(255,255,255,0.08)";
    const colText = styles.getPropertyValue("--text-secondary").trim() || "#838ea3";
    const cutoff = now - SPEED_WINDOW_MS;
    const visiblePts = smooth.timeline.filter((pt) => pt.t >= cutoff - 600);
    const rawPeak = Math.max(64 * 1024, smooth.downBps, smooth.upBps, ...visiblePts.map((p) => Math.max(state.showDown ? p.down : 0, state.showUp ? p.up : 0)));
    smooth.chartPeak = lerpExp(smooth.chartPeak, rawPeak * 1.22, 5.2, dt);
    const scaleMax = Math.max(64 * 1024, smooth.chartPeak);
    const dlNorm = Math.min(1, smooth.downBps / scaleMax), ulNorm = Math.min(1, smooth.upBps / scaleMax);
    const pal = getActivePalette();

    const mode = state.config?.chart_style || "strings";
    const theme = Object.hasOwn(AetherThemes, state.config?.theme) ? AetherThemes[state.config.theme] : null;
    const trace = mode === "strings" ? theme?.trace : null;
    if (trace !== "sonar") sonar.scope = null;
    if (mode === "nodes") drawNodeHubGraph(ctx, w, h, now, dt, false);
    else if (mode === "aurora") drawAuroraViz(ctx, w, h, now, dlNorm, ulNorm, pal, colText);
    else if (mode === "harmonic") drawHarmonicViz(ctx, w, h, now, dlNorm, ulNorm, pal, colGrid, colText);
    else if (trace === "sonar") drawSonarViz(ctx, w, h, now, scaleMax, visiblePts, pal, colText);
    else if (mode === "spline" || trace) {
      drawSplineViz(ctx, w, h, now, scaleMax, rawPeak, pal, colGrid, colText, trace === "stepped");
    }
    else drawStringsViz(ctx, w, h, now, dlNorm, ulNorm, pal, colText);
  }

  function sonarPosition(address) {
    let hash = 2166136261;
    for (const char of address) hash = Math.imul(hash ^ char.charCodeAt(0), 16777619);
    const angle = ((hash >>> 0) / 4294967296) * Math.PI * 2;
    const distance = 0.23 + ((hash >>> 3) % 97) / 150;
    return { x: Math.cos(angle) * distance, y: Math.sin(angle) * distance };
  }

  function updateSonarPeers(peers, scope, now) {
    if (sonar.scope === scope && sonar.source === peers) return;
    const addresses = new Set(peers.map((peer) => peer.addr));
    if (sonar.scope !== scope) {
      sonar.pulse = null;
    } else if (!sonar.pulse || now - sonar.pulse.started >= SONAR_PULSE_MS) {
      for (const address of addresses) {
        if (!sonar.addresses.has(address)) {
          sonar.pulse = { address, point: sonarPosition(address), started: now };
          break;
        }
      }
    }
    sonar.scope = scope;
    sonar.source = peers;
    sonar.addresses = addresses;
    sonar.points = Array.from(addresses).slice(0, 18).map(sonarPosition);
    if (sonar.pulse && !addresses.has(sonar.pulse.address)) sonar.pulse = null;
  }

  function drawSonarViz(ctx, w, h, now, scaleMax, samples, palette, textColor) {
    const selected = getSelectedTorrent();
    updateSonarPeers(selected?.peers ?? state.snapshot.all_peers, selected?.id ?? "global", now);

    const x = w / 2;
    const y = h * 0.45;
    const radius = Math.min(w / 3, h * 0.34);
    const accent = palette.dl[2];
    const upload = palette.seed[1];

    function circle(px, py, size) {
      ctx.beginPath();
      ctx.arc(px, py, size, 0, Math.PI * 2);
    }

    ctx.save();
    ctx.lineWidth = 1;
    for (const fraction of [0.25, 0.5, 0.75, 1, 1.27]) {
      circle(x, y, radius * fraction);
      ctx.strokeStyle = colorWithAlpha(accent, fraction === 1 ? 0.46 : 0.18);
      ctx.stroke();
    }
    ctx.strokeStyle = colorWithAlpha(accent, 0.18);
    ctx.beginPath();
    ctx.moveTo(x - radius * 1.27, y);
    ctx.lineTo(x + radius * 1.27, y);
    ctx.moveTo(x, y - radius * 1.27);
    ctx.lineTo(x, y + radius * 1.27);
    ctx.stroke();
    ctx.fillStyle = colorWithAlpha(accent, 0.72);
    for (const point of sonar.points) {
      circle(x + point.x * radius, y + point.y * radius, 2.2);
      ctx.fill();
    }
    ctx.shadowColor = accent;
    ctx.shadowBlur = 9;
    circle(x, y, 2.6);
    ctx.fill();
    ctx.shadowBlur = 0;

    const pulse = sonar.pulse;
    const age = pulse ? (now - pulse.started) / SONAR_PULSE_MS : 1;
    if (age < 1) {
      const px = x + pulse.point.x * radius;
      const py = y + pulse.point.y * radius;
      const motionAge = reducedMotion.matches ? 0 : age;
      circle(px, py, 5 + motionAge * radius * 0.55);
      ctx.strokeStyle = colorWithAlpha(accent, (1 - age) * 0.82);
      ctx.stroke();
      circle(px, py, 3);
      ctx.fillStyle = accent;
      ctx.fill();
    }

    function drawTrace(key, color, baseline) {
      ctx.strokeStyle = colorWithAlpha(color, 0.8);
      ctx.beginPath();
      ctx.moveTo(8, baseline);
      for (const sample of samples) {
        const progress = Math.max(0, Math.min(1, (sample.t - now + SPEED_WINDOW_MS) / SPEED_WINDOW_MS));
        const level = Math.min(1, sample[key] / scaleMax);
        ctx.lineTo(8 + progress * (w - 16), baseline - level * h * 0.12);
      }
      const speed = key === "down" ? smooth.downBps : smooth.upBps;
      ctx.lineTo(w - 8, baseline - Math.min(1, speed / scaleMax) * h * 0.12);
      ctx.stroke();
    }
    if (state.showDown) drawTrace("down", accent, h - 15);
    if (state.showUp) drawTrace("up", upload, h - 6);

    ctx.font = "600 10.5px Segoe UI, sans-serif";
    ctx.fillStyle = textColor;
    ctx.textAlign = "left";
    ctx.fillText(`${tr("lbl_download_short")} · ${fmtSpeed(smooth.downBps)}`, 10, 15);
    ctx.textAlign = "right";
    ctx.fillText(`${fmtSpeed(smooth.upBps)} · ${tr("lbl_upload_short")}`, w - 10, 15);
    ctx.restore();
  }

  function buildSankeyNodes(selected, dt) {
    const snap = state.snapshot;
    const peers = selected ? selected.peers : snap.all_peers;
    const countries = selected ? selected.countries : snap.all_countries;
    let rawNodes = [];
    if (state.peerMode === "country") {
      const take = countries.length > 6 ? 5 : countries.length;
      rawNodes = countries.slice(0, take).map((c) => ({
        key: `c:${c.country_code}:${c.country_name}`, badge: c.country_code, title: c.country_name,
        targetShare: c.share_fraction, targetSpeed: c.download_speed_bps, bytes: c.downloaded_bytes,
        tooltip: `${c.country_name} [${c.country_code}]\n${tr("peers_lbl")}: ${c.peer_count}\n↓ ${fmtSpeed(c.download_speed_bps)}\n${fmtBytes(c.downloaded_bytes)}${c.sample_ips.length ? `\nIP: ${c.sample_ips.join(", ")}` : ""}`
      }));
      if (countries.length > take) {
        const rest = countries.slice(take);
        rawNodes.push({
          key: "c:other", badge: "+", title: `${tr("other_countries")} (${rest.length})`,
          targetShare: rest.reduce((s, c) => s + c.share_fraction, 0),
          targetSpeed: rest.reduce((s, c) => s + c.download_speed_bps, 0),
          bytes: rest.reduce((s, c) => s + c.downloaded_bytes, 0),
          tooltip: `${rest.length} ${tr("countries_lbl")}`
        });
      }
    } else {
      const totSpeed = peers.reduce((s, p) => s + p.download_speed_bps, 0);
      const totBytes = peers.reduce((s, p) => s + p.fetched_bytes, 0);
      rawNodes = peers.slice(0, 6).map((p) => {
        const share = totSpeed > 0 ? p.download_speed_bps / totSpeed : totBytes > 0 ? p.fetched_bytes / totBytes : 1 / Math.max(1, Math.min(6, peers.length));
        return {
          key: `ip:${p.addr}`, badge: p.country_code, title: p.ip, targetShare: share, targetSpeed: p.download_speed_bps, bytes: p.fetched_bytes,
          tooltip: `${p.addr} (${p.country_name}${p.city ? `, ${p.city}` : ""})\n${p.isp || "-"}\n↓ ${fmtSpeed(p.download_speed_bps)}`
        };
      });
    }
    return rawNodes.map((n) => {
      let s = smooth.sankey.get(n.key);
      if (!s) { s = { share: n.targetShare, speed: n.targetSpeed }; smooth.sankey.set(n.key, s); }
      else { s.share = lerpExp(s.share, n.targetShare, 8.0, dt); s.speed = lerpExp(s.speed, n.targetSpeed, 8.0, dt); }
      return {
        badge: n.badge, title: n.title,
        sub: `${Math.round(s.share * 100)}% · ${s.speed >= 8 ? fmtSpeed(s.speed) : fmtBytes(n.bytes)}`,
        share: s.share, speed: s.speed, bytes: n.bytes, tooltip: n.tooltip,
      };
    });
  }

  function drawSankeyChart(nowMs, dt) {
    if (state.activeTab !== "peers" || !state.snapshot || deck.classList.contains("collapsed")) return;
    const canvas = document.getElementById("sankeyCanvas");
    const emptyEl = document.getElementById("sankeyEmpty");
    const selected = getSelectedTorrent();
    const peers = selected ? selected.peers : state.snapshot.all_peers;

    if (state.peerMode === "hub") {
      emptyEl.classList.add("hidden");
      const { ctx, w, h } = fitCanvas(canvas);
      ctx.clearRect(0, 0, w, h);
      if (w >= 200 && h >= 60) drawNodeHubGraph(ctx, w, h, nowMs, dt, true);
      return;
    }

    if (!peers.length) {
      emptyEl.classList.remove("hidden");
      const { ctx, w, h } = fitCanvas(canvas);
      ctx.clearRect(0, 0, w, h);
      state.sankeyHitboxes = [];
      return;
    }
    emptyEl.classList.add("hidden");

    const { ctx, w, h } = fitCanvas(canvas);
    ctx.clearRect(0, 0, w, h);
    if (w < 200 || h < 60) return;

    const nodes = buildSankeyNodes(selected, dt);
    const styles = getComputedStyle(document.documentElement);
    const colText = styles.getPropertyValue("--text-primary").trim() || "#eef2f9";
    const colMuted = styles.getPropertyValue("--text-secondary").trim() || "#838ea3";
    const colAccent = styles.getPropertyValue("--accent").trim() || "#38bdf8";

    const padY = 12, leftArea = Math.min(230, Math.max(165, w * 0.36)), rightArea = Math.min(138, Math.max(100, w * 0.22));
    const xSrc = leftArea, xDst = w - rightArea, usableH = Math.max(30, h - padY * 2), gap = 7, minH = 14;
    const flexH = Math.max(0, usableH - gap * Math.max(0, nodes.length - 1) - minH * nodes.length);
    const sumShare = Math.max(0.01, nodes.reduce((s, n) => s + Math.max(0.01, n.share), 0));
    const dstTop = padY + 4, dstH = Math.max(20, usableH - 8);

    ctx.save(); ctx.fillStyle = colAccent; ctx.shadowColor = colAccent; ctx.shadowBlur = 10;
    ctx.beginPath(); ctx.roundRect(xDst, dstTop, 6, dstH, 3); ctx.fill(); ctx.restore();

    const targetLabel = selected ? selected.name : tr("your_client");
    ctx.save(); ctx.beginPath(); ctx.rect(xDst + 10, 0, rightArea - 14, h); ctx.clip();
    ctx.fillStyle = colText; ctx.font = "600 11.5px Segoe UI, sans-serif";
    ctx.fillText(targetLabel.length > 14 ? `${targetLabel.slice(0, 13)}…` : targetLabel, xDst + 14, h * 0.5 - 4);
    ctx.fillStyle = colAccent; ctx.font = "600 11px Segoe UI, sans-serif";
    ctx.fillText(`↓ ${fmtSpeed(smooth.downBps)}`, xDst + 14, h * 0.5 + 12);
    ctx.restore();

    let curY = padY, curDstY = dstTop;
    const hitboxes = [], timeSec = nowMs / 1000;
    nodes.forEach((node, idx) => {
      const weight = Math.max(0.01, node.share) / sumShare;
      const srcH = minH + flexH * weight, dstSliceH = Math.max(4, dstH * weight);
      const y0 = curY, y1 = y0 + srcH, dy0 = curDstY, dy1 = dy0 + dstSliceH;
      curY = y1 + gap; curDstY = dy1;
      const color = CHART_COLORS[idx % CHART_COLORS.length], hovered = state.sankeyHoverIdx === idx;
      hitboxes.push({ x0: 4, y0: y0 - 2, x1: xDst, y1: y1 + 2, tooltip: node.tooltip });

      const dx = (xDst - (xSrc + 5)) * 0.48, xStart = xSrc + 5;
      const grad = ctx.createLinearGradient(xStart, 0, xDst, 0);
      grad.addColorStop(0, colorWithAlpha(color, hovered ? 0.47 : 0.25));
      grad.addColorStop(1, colorWithAlpha(colAccent, hovered ? 0.40 : 0.19));
      ctx.beginPath(); ctx.moveTo(xStart, y0); ctx.bezierCurveTo(xStart + dx, y0, xDst - dx, dy0, xDst, dy0);
      ctx.lineTo(xDst, dy1); ctx.bezierCurveTo(xDst - dx, dy1, xStart + dx, y1, xStart, y1); ctx.closePath(); ctx.fillStyle = grad; ctx.fill();

      if (node.speed > 0 || node.bytes > 0) {
        const count = node.speed > 0 ? 3 : 1, hz = node.speed > 0 ? 0.55 : 0.16;
        for (let p = 0; p < count; p++) {
          const t = (timeSec * hz + p / count + idx * 0.13) % 1;
          ctx.beginPath(); ctx.arc(cubicPt(xStart, xStart + dx, xDst - dx, xDst, t), cubicPt((y0 + y1) * 0.5, (y0 + y1) * 0.5, (dy0 + dy1) * 0.5, (dy0 + dy1) * 0.5, t), 2.2, 0, Math.PI * 2);
          ctx.fillStyle = "#ffffff"; ctx.shadowColor = color; ctx.shadowBlur = 8; ctx.fill(); ctx.shadowBlur = 0;
        }
      }

      ctx.save(); ctx.fillStyle = color; if (hovered) { ctx.shadowColor = color; ctx.shadowBlur = 10; }
      ctx.beginPath(); ctx.roundRect(xSrc, y0, 5, srcH, 2.5); ctx.fill(); ctx.restore();
      ctx.save(); ctx.beginPath(); ctx.rect(0, y0 - 4, xSrc - 8, srcH + 8); ctx.clip();
      const midY = (y0 + y1) * 0.5;
      ctx.fillStyle = colorWithAlpha(color, 0.16); ctx.strokeStyle = colorWithAlpha(color, 0.5); ctx.lineWidth = 1;
      ctx.beginPath(); ctx.roundRect(8, midY - 8, 28, 16, 4); ctx.fill(); ctx.stroke();
      ctx.fillStyle = color; ctx.font = "700 9.5px Segoe UI, sans-serif"; ctx.textAlign = "center"; ctx.textBaseline = "middle";
      ctx.fillText(node.badge, 22, midY + 0.5);
      ctx.textAlign = "left"; ctx.fillStyle = colText; ctx.font = "600 11px Segoe UI, sans-serif";
      const labelTitle = node.title.length > 15 ? `${node.title.slice(0, 14)}…` : node.title;
      if (srcH >= 24) {
        ctx.fillText(labelTitle, 42, midY - 5.5); ctx.fillStyle = colMuted; ctx.font = "10px Segoe UI, sans-serif"; ctx.fillText(node.sub, 42, midY + 7);
      } else {
        ctx.fillText(`${labelTitle} · ${node.sub}`, 42, midY);
      }
      ctx.restore();
    });
    state.sankeyHitboxes = hitboxes;
  }

  const sankeyCanvas = document.getElementById("sankeyCanvas");
  const sankeyTip = document.getElementById("sankeyTooltip");
  sankeyCanvas.addEventListener("mousemove", (e) => {
    const rect = sankeyCanvas.getBoundingClientRect();
    const x = e.clientX - rect.left, y = e.clientY - rect.top;
    const idx = state.sankeyHitboxes.findIndex((b) => x >= b.x0 && x <= b.x1 && y >= b.y0 && y <= b.y1);
    state.sankeyHoverIdx = idx;
    if (idx >= 0) {
      sankeyTip.textContent = state.sankeyHitboxes[idx].tooltip;
      sankeyTip.style.left = `${Math.min(rect.width - 210, x + 12)}px`;
      sankeyTip.style.top = `${Math.max(8, Math.min(rect.height - 80, y + 10))}px`;
      sankeyTip.classList.remove("hidden");
    } else sankeyTip.classList.add("hidden");
  });
  sankeyCanvas.addEventListener("mouseleave", () => {
    state.sankeyHoverIdx = -1;
    sankeyTip.classList.add("hidden");
  });

  let animRaf = null;
  function animLoop(now) {
    if (document.hidden) {
      animRaf = null;
      return;
    }
    const dt = Math.min(0.1, Math.max(0.001, (now - smooth.lastFrameMs) / 1000));
    smooth.lastFrameMs = now;
    drawAmbientParticles(dt, now);

    const snap = state.snapshot;
    if (snap) {
      const selected = getSelectedTorrent();
      ensureTimelineScope(snap, selected, now);

      smooth.globalDownBps = lerpExp(smooth.globalDownBps, snap.total_download_bps || 0, 9.0, dt);
      smooth.globalUpBps = lerpExp(smooth.globalUpBps, snap.total_upload_bps || 0, 9.0, dt);

      const targetDown = selected ? selected.download_speed_bps : snap.total_download_bps;
      const targetUp = selected ? selected.upload_speed_bps : snap.total_upload_bps;
      const targetDl = selected ? selected.progress_bytes : snap.torrents.reduce((s, t) => s + t.progress_bytes, 0);
      const targetUl = selected ? selected.uploaded_bytes : snap.torrents.reduce((s, t) => s + t.uploaded_bytes, 0);

      smooth.downBps = lerpExp(smooth.downBps, targetDown || 0, 9.5, dt);
      smooth.upBps = lerpExp(smooth.upBps, targetUp || 0, 9.5, dt);
      smooth.downloadedBytes = lerpExp(smooth.downloadedBytes, targetDl || 0, 12.0, dt);
      smooth.uploadedBytes = lerpExp(smooth.uploadedBytes, targetUl || 0, 12.0, dt);

      const capTag = (snap.download_limit_bps || snap.upload_limit_bps) ? ` · ${tr("limit_tag")}` : "";
      setText(document.getElementById("headerSpeedBadge"), `↓ ${fmtSpeed(smooth.globalDownBps)} · ↑ ${fmtSpeed(smooth.globalUpBps)}${capTag}`);
      setText(document.getElementById("kpiDownSpeed"), `↓ ${fmtSpeed(smooth.downBps)}`);
      setText(document.getElementById("kpiUpSpeed"), `↑ ${fmtSpeed(smooth.upBps)}`);
      setText(document.getElementById("kpiDownloaded"), fmtBytes(smooth.downloadedBytes));
      setText(document.getElementById("kpiUploaded"), fmtBytes(smooth.uploadedBytes));
      setText(document.getElementById("kpiRatio"), smooth.downloadedBytes > 0 ? (smooth.uploadedBytes / smooth.downloadedBytes).toFixed(2) : "0.00");

      for (const t of snap.torrents) {
        const refs = domCache.torrents.get(t.id);
        if (!refs || refs.row.parentElement !== listEl) continue;
        let st = smooth.torrents.get(t.id);
        const targetPct = Math.max(0, Math.min(100, (t.progress_fraction || 0) * 100));
        if (!st) {
          st = { pct: targetPct, downBps: t.download_speed_bps || 0, upBps: t.upload_speed_bps || 0 };
          smooth.torrents.set(t.id, st);
        } else {
          st.pct = lerpExp(st.pct, targetPct, 10.0, dt);
          st.downBps = lerpExp(st.downBps, t.download_speed_bps || 0, 9.5, dt);
          st.upBps = lerpExp(st.upBps, t.upload_speed_bps || 0, 9.5, dt);
        }
        setStyleWidth(refs.fill, st.pct);
        const pvis = computeProgressVisual(st.pct, t.status);
        if (refs.fill.style.background !== pvis.bg) refs.fill.style.background = pvis.bg;
        const targetGlow = st.pct > 0.2 ? `0 0 10px ${pvis.glow}` : "none";
        if (refs.fill.style.boxShadow !== targetGlow) refs.fill.style.boxShadow = targetGlow;
        const pctStr = st.pct >= 99.95 ? "100%" : (st.pct > 0 && st.pct < 1 ? `${st.pct.toFixed(1)}%` : `${Math.round(st.pct)}%`);
        setText(refs.pctText, pctStr);
        refs.track.title = `${st.pct.toFixed(1)}%`;
        setText(refs.speedCell, formatTorrentSpeed(t, st.downBps, st.upBps));
      }

      if (state.activeTab === "peers" && !deck.classList.contains("collapsed")) {
        const peers = selected ? selected.peers : snap.all_peers;
        const maxSpeed = Math.max(1, ...peers.map((p) => p.download_speed_bps));
        for (const p of peers.slice(0, 80)) {
          const refs = domCache.peers.get(p.addr);
          if (!refs) continue;
          let ps = smooth.peers.get(p.addr);
          if (!ps) { ps = { downBps: p.download_speed_bps || 0 }; smooth.peers.set(p.addr, ps); }
          else ps.downBps = lerpExp(ps.downBps, p.download_speed_bps || 0, 9.0, dt);
          setStyleWidth(refs.fill, ps.downBps >= 8 ? Math.max(6, (ps.downBps / maxSpeed) * 100) : 0);
          setText(refs.speedSpan, `↓ ${fmtSpeed(ps.downBps)}`);
          refs.speedSpan.style.color = ps.downBps >= 8 ? "var(--accent)" : "var(--text-secondary)";
        }
      }

      if (now - smooth.lastSamplePush >= 16) {
        smooth.timeline.push({ t: now, down: smooth.downBps, up: smooth.upBps });
        smooth.lastSamplePush = now;
        const minKeep = now - SPEED_WINDOW_MS - 1000;
        while (smooth.timeline.length > 2 && smooth.timeline[1].t < minKeep) smooth.timeline.shift();
      }

      drawSpeedChart(now, dt);
      drawSankeyChart(now, dt);
    }
    animRaf = requestAnimationFrame(animLoop);
  }
  animRaf = requestAnimationFrame(animLoop);

  let inFlight = false;
  let pollTimer = null;
  async function refreshState() {
    if (inFlight) return;
    inFlight = true;
    try {
      const data = await api("/api/state");
      const firstLoad = state.config === null;
      const cfgChanged = state.config && data.config && (
        state.config.speed_profile !== data.config.speed_profile ||
        state.config.language !== data.config.language ||
        state.config.progress_palette !== data.config.progress_palette ||
        document.documentElement.dataset.theme !== data.config.theme
      );
      state.snapshot = data.snapshot;
      state.config = data.config;
      state.appMeta = data.app;

      if (firstLoad || cfgChanged) {
        applyCssTheme(state.config);
      }
      if (firstLoad) {
        applyTranslations(state.config?.language || "en");
        renderUpdateControls();
      }
      if (data.toasts && data.toasts.length) {
        data.toasts.forEach((t) => showToast(t.message, t.is_error));
      }
      renderAll();
    } catch {
      // Transient poll miss while closing
    } finally {
      inFlight = false;
    }
  }

  function nextPollDelayMs() {
    if (document.hidden) return 1500;
    const snap = state.snapshot;
    if (snap && (
      snap.total_download_bps > 0 ||
      snap.total_upload_bps > 0 ||
      snap.torrents.some((t) => t.status === "initializing" || t.status === "downloading")
    )) {
      return 150;
    }
    return 500;
  }

  async function pollLoop() {
    if (!document.hidden) {
      await refreshState();
    }
    pollTimer = setTimeout(pollLoop, nextPollDelayMs());
  }

  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) {
      smooth.lastFrameMs = performance.now();
      if (!animRaf) animRaf = requestAnimationFrame(animLoop);
      if (pollTimer) {
        clearTimeout(pollTimer);
        pollTimer = null;
      }
      pollLoop();
    }
  });

  // ===== Watch / TorrServer / Balancers / Aether Cinema Player =====
  const WATCH_HISTORY_KEY = "aether_watch_history_v1";
  const WATCH_BOOKMARKS_KEY = "aether_watch_bookmarks_v1";
  const WATCH_EPS_KEY = "aether_watch_watched_eps_v1";
  const WATCH_VOL_KEY = "aether_watch_vol_v1";
  const VIDEO_EXTS = [".mkv", ".mp4", ".avi", ".webm", ".mov", ".m4v", ".ts", ".wmv"];

  function loadBookmarks() {
    try {
      const obj = JSON.parse(localStorage.getItem(WATCH_BOOKMARKS_KEY) || "{}");
      return {
        fav: Array.isArray(obj.fav) ? obj.fav : [],
        later: Array.isArray(obj.later) ? obj.later : [],
        watching: Array.isArray(obj.watching) ? obj.watching : [],
        watched: Array.isArray(obj.watched) ? obj.watched : [],
      };
    } catch {
      return { fav: [], later: [], watching: [], watched: [] };
    }
  }

  function saveBookmarks(bm) {
    try {
      localStorage.setItem(WATCH_BOOKMARKS_KEY, JSON.stringify(bm));
    } catch {}
  }

  function itemStableKey(item) {
    return item.id || `${item.media_type || "movie"}_${item.tmdb_id || item.title}`;
  }

  function isBookmarked(item, folder) {
    const key = itemStableKey(item);
    return loadBookmarks()[folder]?.some((x) => x.key === key);
  }

  function toggleBookmark(item, folder) {
    const bm = loadBookmarks();
    const key = itemStableKey(item);
    const arr = bm[folder] || [];
    const idx = arr.findIndex((x) => x.key === key);
    if (idx >= 0) {
      arr.splice(idx, 1);
    } else {
      arr.unshift({
        key,
        id: item.id || key,
        title: item.title,
        original_title: item.original_title || item.title,
        year: item.year || "",
        media_type: item.media_type || "movie",
        poster: item.poster || "",
        backdrop: item.backdrop || "",
        overview: item.overview || "",
        rating: item.rating || "",
        tmdb_id: item.tmdb_id || null,
        imdb_id: watchState.imdbId || item.imdb_id || null,
      });
    }
    bm[folder] = arr.slice(0, 120);
    saveBookmarks(bm);
    updateBookmarkButtons(item);
  }

  function updateBookmarkButtons(item) {
    document.querySelectorAll(".watch-bm-btn").forEach((btn) => {
      btn.classList.toggle("active", !!(item && isBookmarked(item, btn.dataset.bm)));
    });
  }

  function loadWatchedEps() {
    try {
      const obj = JSON.parse(localStorage.getItem(WATCH_EPS_KEY) || "{}");
      return obj && typeof obj === "object" ? obj : {};
    } catch {
      return {};
    }
  }

  function saveWatchedEps(map) {
    try {
      localStorage.setItem(WATCH_EPS_KEY, JSON.stringify(map));
    } catch {}
  }

  function epKey(tmdbId, s, e) {
    return `${tmdbId}:S${s}E${e}`;
  }

  function isEpWatched(tmdbId, s, e) {
    if (!tmdbId) return false;
    return !!loadWatchedEps()[epKey(tmdbId, s, e)];
  }

  function setEpWatched(tmdbId, s, e, val) {
    if (!tmdbId) return;
    const map = loadWatchedEps();
    const k = epKey(tmdbId, s, e);
    if (val) map[k] = true;
    else delete map[k];
    saveWatchedEps(map);
  }

  function isVideoName(name) {
    const low = (name || "").toLowerCase();
    return VIDEO_EXTS.some((ext) => low.endsWith(ext));
  }

  function getTorrentVideoFiles(t) {
    if (!t || !Array.isArray(t.files)) return [];
    return t.files.filter((f) => isVideoName(f.name));
  }

  function openTorrentInWatchPlayer(t, preferredFileIndex = null) {
    const files = getTorrentVideoFiles(t);
    if (!files.length) {
      showToast("В этом торренте пока не найдено видеофайлов", true);
      return;
    }
    const watchNavBtn = document.querySelector('#filterNav .nav-item[data-filter="watch"]');
    if (watchNavBtn) {
      watchNavBtn.click();
    }
    cleanupActiveTempStream(false);
    watchState.activeTorrentId = t.id;
    watchState.activeTempTorrentId = null;
    watchState.activeTorrServerHash = "";
    watchState.selectedItem = { title: t.name, media_type: "movie", id: `local_${t.id}` };
    updatePlayerModeUI();
    const entries = files.map((f) => ({
      index: f.index,
      name: f.name,
      size: f.length,
      stream_url: `/api/stream/${t.id}/${f.index}/${encodeURIComponent(f.name)}`,
    }));
    const startIdx = preferredFileIndex !== null
      ? Math.max(0, entries.findIndex((e) => e.index === preferredFileIndex))
      : 0;
    setPlayerPlaylist(entries, startIdx, t.name, false);
  }

  const watchState = {
    loadedOnce: false,
    category: "home",
    page: 1,
    lastQuery: "",
    shelves: [],
    items: [],
    selectedItem: null,
    imdbId: "",
    seasons: [],
    season: 1,
    episode: 1,
    activeSourceTab: "torrents",
    rawTorrents: [],
    torrentFilter: "all",
    torrentSort: "default",
    currentStreamUrl: "",
    currentTitle: "",
    currentIsHls: false,
    activeTorrentId: null,
    activeTempTorrentId: null,
    activeTorrServerHash: "",
    torrserverPollTimer: null,
    playlist: [],
    playlistIndex: 0,
    qualities: [],
    hls: null,
    pendingResumeTime: 0,
    lastHistorySaveMs: 0,
    idleTimer: null,
    feedbackTimer: null,
    statsTimer: null,
    seeking: false,
    playGeneration: 0,
    transcodeMode: false,
    transcodeBaseUrl: "",
    transcodeOffsetSec: 0,
    probedDuration: 0,
    canCopyVideo: false,
    audioTracks: [],
    activeAudioIdx: 0,
    embeddedSubs: [],
    maxHeight: 0,
    hwEncoder: "",
    hwLabel: "",
    seekPreviewSec: null,
    engineAvailable: true,
    enginePollTimer: null,
    isLiveTv: false,
    liveAttemptStage: 0,
    aspectIdx: 0,
    subOffsetSec: 0,
    subScale: 1.05,
    picBright: 100,
    picContrast: 100,
    picSat: 100,
    nextCountdownTimer: null,
    nextPromptShownForIdx: -1,
    activeBookmarkTab: "fav",
    trailers: [],
    activeTrailerUrl: "",
    personPrevMode: "home",
    discoverParams: null,
  };

  function ensureWatchLoaded() {
    if (!watchState.loadedOnce) {
      watchState.loadedOnce = true;
      loadWatchHome();
    } else if (watchState.category === "local") {
      renderLocalVideoTorrents();
    }
  }

  function loadWatchHistory() {
    try {
      const raw = localStorage.getItem(WATCH_HISTORY_KEY);
      const arr = raw ? JSON.parse(raw) : [];
      return Array.isArray(arr) ? arr : [];
    } catch (_) {
      return [];
    }
  }

  function saveWatchHistoryEntry(entry) {
    if (!entry || !entry.key) return;
    const list = loadWatchHistory().filter((x) => x.key !== entry.key);
    list.unshift(entry);
    try {
      localStorage.setItem(WATCH_HISTORY_KEY, JSON.stringify(list.slice(0, 18)));
    } catch (_) {}
    if (watchState.category === "home") renderContinueWatching();
  }

  function formatDuration(sec) {
    if (!Number.isFinite(sec) || sec < 0) return "00:00";
    const total = Math.floor(sec);
    const h = Math.floor(total / 3600);
    const m = Math.floor((total % 3600) / 60);
    const s = total % 60;
    const mm = String(m).padStart(2, "0");
    const ss = String(s).padStart(2, "0");
    return h > 0 ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
  }

  function buildWatchCard(item, resumeEntry = null) {
    const card = document.createElement("div");
    card.className = "watch-card";
    const initial = escHtml((item.title || "?").trim().charAt(0).toUpperCase() || "A");
    const pct = resumeEntry && resumeEntry.duration > 10
      ? Math.min(100, Math.max(2, Math.round((resumeEntry.time / resumeEntry.duration) * 100)))
      : 0;
    card.innerHTML = `
      <div class="watch-poster-wrap">
        ${item.poster
          ? `<img src="${escHtml(item.poster)}" loading="lazy" alt="" />`
          : `<div class="watch-poster-fallback">${initial}</div>`}
        ${item.rating ? `<span class="watch-rating">★ ${escHtml(item.rating)}</span>` : ""}
        ${pct > 0 ? `<div class="watch-resume-bar"><div class="watch-resume-fill" style="width:${pct}%"></div></div>` : ""}
      </div>
      <div class="watch-card-body">
        <div class="watch-card-title">${escHtml(item.title)}</div>
        <div class="watch-card-sub">${
          resumeEntry
            ? `${formatDuration(resumeEntry.time)} / ${formatDuration(resumeEntry.duration)}`
            : `${escHtml(item.year || "")}${item.year ? " · " : ""}${item.media_type === "tv" ? "Сериал" : "Фильм"}`
        }</div>
      </div>
    `;
    const img = card.querySelector("img");
    if (img) {
      img.addEventListener("error", () => {
        if (img.src.includes("imagetmdb.com") && !img.dataset.retried) {
          img.dataset.retried = "1";
          img.src = img.src.replace("imagetmdb.com", "image.tmdb.org");
        } else {
          img.replaceWith(Object.assign(document.createElement("div"), {
            className: "watch-poster-fallback",
            textContent: (item.title || "?").trim().charAt(0).toUpperCase() || "A",
          }));
        }
      });
    }
    card.addEventListener("click", () => {
      if (resumeEntry && resumeEntry.streamUrl) {
        openWatchDetail(item);
        watchState.pendingResumeTime = resumeEntry.time || 0;
        playStreamUrl(resumeEntry.streamUrl, resumeEntry.fileTitle || item.title, !!resumeEntry.isHls);
      } else {
        openWatchDetail(item);
      }
    });
    return card;
  }

  function renderContinueWatching() {
    const wrap = document.getElementById("watchContinueWrap");
    const row = document.getElementById("watchContinueRow");
    const list = loadWatchHistory();
    if (!list.length) {
      wrap.classList.add("hidden");
      row.innerHTML = "";
      return;
    }
    wrap.classList.remove("hidden");
    row.innerHTML = "";
    for (const entry of list) {
      row.appendChild(buildWatchCard({
        id: entry.key,
        title: entry.title,
        original_title: entry.original_title || entry.title,
        year: entry.year || "",
        media_type: entry.media_type || "movie",
        poster: entry.poster || "",
        backdrop: entry.backdrop || "",
        overview: entry.overview || "",
        rating: entry.rating || "",
        tmdb_id: entry.tmdb_id || null,
        imdb_id: entry.imdb_id || null,
      }, entry));
    }
  }

  function showWatchPane(mode) {
    document.getElementById("watchDetailView").classList.toggle("hidden", mode !== "detail");
    document.getElementById("watchPersonView").classList.toggle("hidden", mode !== "person");
    document.getElementById("watchCalendarWrap").classList.toggle("hidden", mode !== "calendar");
    document.getElementById("watchHomeWrap").classList.toggle("hidden", mode !== "home");
    document.getElementById("watchGridWrap").classList.toggle("hidden", mode !== "grid");
    document.getElementById("watchDiscoverBar").classList.toggle("hidden", watchState.category !== "discover" || mode !== "grid");
    document.getElementById("watchBookmarksBar").classList.toggle("hidden", watchState.category !== "bookmarks" || mode !== "grid");
  }

  function renderBookmarksGrid(folder = watchState.activeBookmarkTab) {
    watchState.activeBookmarkTab = folder;
    showWatchPane("grid");
    resetGridLayout();
    document.querySelectorAll(".watch-bm-tab").forEach((b) => b.classList.toggle("active", b.dataset.bm === folder));
    const list = loadBookmarks()[folder] || [];
    const statusEl = document.getElementById("watchStatusText");
    const gridEl = document.getElementById("watchGrid");
    document.getElementById("watchLoadMoreWrap").classList.add("hidden");
    gridEl.innerHTML = "";
    statusEl.textContent = list.length
      ? `В списке: ${list.length}`
      : "Этот список пока пуст — добавьте фильмы или сериалы прямо из карточки.";
    for (const item of list) {
      gridEl.appendChild(buildWatchCard(item));
    }
  }

  async function renderReleaseCalendar() {
    showWatchPane("calendar");
    const statusEl = document.getElementById("watchCalendarStatus");
    const listEl = document.getElementById("watchCalendarList");
    const bm = loadBookmarks();
    const history = loadWatchHistory();
    const idSet = new Set();
    [...(bm.watching || []), ...(bm.fav || []), ...(bm.later || []), ...history].forEach((x) => {
      if (x && x.media_type === "tv" && x.tmdb_id) idSet.add(String(x.tmdb_id));
    });
    const ids = [...idSet].slice(0, 20);
    if (!ids.length) {
      statusEl.textContent = "Добавьте сериалы в «Смотрю» или «Избранное», чтобы видеть даты выхода новых серий.";
      listEl.innerHTML = "";
      return;
    }
    statusEl.textContent = "Проверка графика выхода серий...";
    listEl.innerHTML = "";
    const res = await api(`/api/watch/calendar?ids=${encodeURIComponent(ids.join(","))}`);
    if (!res.ok) {
      statusEl.textContent = "Не удалось загрузить календарь релизов.";
      return;
    }
    const allRows = [
      ...(res.upcoming || []).map((x) => ({ ...x, kind: "Скоро выйдет" })),
      ...(res.recent || []).map((x) => ({ ...x, kind: "Недавно вышла" })),
    ];
    if (!allRows.length) {
      statusEl.textContent = "По выбранным сериалам сейчас нет активного расписания серий.";
      return;
    }
    statusEl.textContent = `Ближайшие и свежие серии (${allRows.length}):`;
    for (const r of allRows) {
      const div = document.createElement("div");
      div.className = "watch-source-row";
      div.innerHTML = `
        <div class="watch-source-info">
          <div class="watch-source-title">${escHtml(r.show_name)} — S${r.season_number}E${r.episode_number}${r.episode_name ? ` · ${escHtml(r.episode_name)}` : ""}</div>
          <div class="watch-source-meta">
            <span class="${r.kind === "Скоро выйдет" ? "watch-tag-source" : "watch-tag-ru"}">${r.kind}</span>
            <span>Дата: ${escHtml(r.air_date)}</span>
            ${r.status ? `<span>${escHtml(r.status)}</span>` : ""}
          </div>
        </div>
        <div class="watch-source-actions">
          <button class="primary-btn mini-btn" type="button">Открыть</button>
        </div>
      `;
      div.querySelector("button").addEventListener("click", () => {
        openWatchDetail({
          id: `tmdb_${r.tmdb_id}`,
          title: r.show_name,
          original_title: r.show_name,
          year: "",
          media_type: "tv",
          poster: r.poster || "",
          backdrop: "",
          overview: "",
          rating: "",
          tmdb_id: r.tmdb_id,
          imdb_id: null,
        });
      });
      listEl.appendChild(div);
    }
  }

  async function runDiscoverSearch(overrides = null, page = 1, append = false) {
    showWatchPane("grid");
    resetGridLayout();
    watchState.page = page;
    const baseParams = overrides || {
      media_type: document.getElementById("discType").value || "movie",
      genre: document.getElementById("discGenre").value || "",
      year_from: document.getElementById("discYearFrom").value.trim(),
      year_to: document.getElementById("discYearTo").value.trim(),
      rating_min: document.getElementById("discRating").value || "",
      country: document.getElementById("discCountry").value || "",
      sort: document.getElementById("discSort").value || "popularity.desc",
    };
    watchState.discoverParams = baseParams;
    const statusEl = document.getElementById("watchStatusText");
    const gridEl = document.getElementById("watchGrid");
    const moreWrap = document.getElementById("watchLoadMoreWrap");
    if (!append) {
      statusEl.textContent = baseParams._label ? `Подборка: ${baseParams._label}...` : "Подбор по фильтру...";
      gridEl.innerHTML = "";
      moreWrap.classList.add("hidden");
    }
    const qs = new URLSearchParams({ page: String(page) });
    Object.entries(baseParams).forEach(([k, v]) => {
      if (!k.startsWith("_") && v !== "" && v !== null && v !== undefined) qs.set(k, String(v));
    });
    const res = await api(`/api/watch/discover?${qs.toString()}`);
    if (!res.ok) {
      if (!append) statusEl.textContent = res.message || "Ошибка загрузки подборки";
      return;
    }
    const items = res.items || [];
    watchState.items = append ? watchState.items.concat(items) : items;
    statusEl.textContent = items.length || append
      ? `${baseParams._label ? `${baseParams._label} · ` : ""}Найдено: ${watchState.items.length}`
      : "По выбранным параметрам ничего не найдено.";
    for (const it of items) {
      gridEl.appendChild(buildWatchCard(it));
    }
    moreWrap.classList.toggle("hidden", items.length < 10);
  }

  async function openPersonDetail(personId) {
    if (!personId) return;
    watchState.personPrevMode = !document.getElementById("watchDetailView").classList.contains("hidden") ? "detail" : "home";
    showWatchPane("person");
    document.getElementById("watchPersonName").textContent = "Загрузка...";
    document.getElementById("watchPersonSub").textContent = "";
    document.getElementById("watchPersonBio").textContent = "";
    document.getElementById("watchPersonCredits").innerHTML = "";
    const photoEl = document.getElementById("watchPersonPhoto");
    photoEl.src = "";
    photoEl.style.display = "none";

    const res = await api(`/api/watch/person?id=${encodeURIComponent(String(personId))}`);
    if (!res.ok) {
      document.getElementById("watchPersonName").textContent = "Не удалось загрузить данные";
      return;
    }
    document.getElementById("watchPersonName").textContent = res.name;
    document.getElementById("watchPersonSub").textContent = [res.birthday, res.place_of_birth].filter(Boolean).join(" · ");
    document.getElementById("watchPersonBio").textContent = res.biography || "";
    if (res.photo) {
      photoEl.src = res.photo;
      photoEl.style.display = "block";
    }
    const creditsEl = document.getElementById("watchPersonCredits");
    for (const it of res.credits || []) {
      creditsEl.appendChild(buildWatchCard(it));
    }
  }

  async function loadWatchHome() {
    showWatchPane("home");
    renderContinueWatching();
    const container = document.getElementById("watchShelvesContainer");
    if (!watchState.shelves.length) {
      container.innerHTML = `<div class="watch-status-text">Загрузка подборок...</div>`;
    }
    const res = await api("/api/watch/home");
    if (!res.ok || !res.shelves || !res.shelves.length) {
      container.innerHTML = `<div class="watch-status-text">${escHtml(res.message || "Не удалось загрузить подборки")}</div>`;
      return;
    }
    watchState.shelves = res.shelves;
    container.innerHTML = "";
    for (const shelf of res.shelves) {
      const sec = document.createElement("div");
      sec.className = "watch-shelf";
      sec.innerHTML = `
        <div class="watch-shelf-head">
          <h3 class="watch-shelf-title">${escHtml(shelf.title)}</h3>
          <div class="watch-shelf-nav">
            <button class="watch-shelf-arrow" data-dir="-1" type="button" title="Влево">‹</button>
            <button class="watch-shelf-arrow" data-dir="1" type="button" title="Вправо">›</button>
          </div>
        </div>
        <div class="watch-shelf-row"></div>
      `;
      const rowEl = sec.querySelector(".watch-shelf-row");
      for (const item of shelf.items) {
        rowEl.appendChild(buildWatchCard(item));
      }
      sec.querySelectorAll(".watch-shelf-arrow").forEach((btn) => {
        btn.addEventListener("click", () => {
          const dir = Number(btn.dataset.dir) || 1;
          rowEl.scrollBy({ left: dir * 480, behavior: "smooth" });
        });
      });
      container.appendChild(sec);
    }
  }

  async function searchWatchCatalog(q, category = watchState.category, page = 1, append = false) {
    if (!q && category === "home") {
      loadWatchHome();
      return;
    }
    if (!q && category === "local") {
      renderLocalVideoTorrents();
      return;
    }
    showWatchPane("grid");
    watchState.page = page;
    watchState.lastQuery = q;

    const statusEl = document.getElementById("watchStatusText");
    const gridEl = document.getElementById("watchGrid");
    const moreWrap = document.getElementById("watchLoadMoreWrap");
    if (!append) {
      statusEl.textContent = q ? `Поиск «${q}»...` : "Загрузка каталога...";
      gridEl.innerHTML = "";
      moreWrap.classList.add("hidden");
    }

    const res = await api(`/api/watch/search?q=${encodeURIComponent(q)}&category=${encodeURIComponent(category)}&page=${page}`);
    if (!res.ok) {
      if (!append) statusEl.textContent = res.message || "Не удалось загрузить каталог";
      return;
    }
    const newItems = res.items || [];
    watchState.items = append ? watchState.items.concat(newItems) : newItems;
    statusEl.textContent = watchState.items.length
      ? (q ? `Найдено: ${watchState.items.length} (${res.source.toUpperCase()})` : `Каталог: ${watchState.items.length} (${res.source.toUpperCase()})`)
      : "Ничего не найдено — попробуйте другой запрос или вставьте magnet напрямую.";

    for (const item of newItems) {
      gridEl.appendChild(buildWatchCard(item));
    }
    moreWrap.classList.toggle("hidden", res.source !== "tmdb" || newItems.length < 10);
  }

  function renderLocalVideoTorrents() {
    showWatchPane("grid");
    const statusEl = document.getElementById("watchStatusText");
    const gridEl = document.getElementById("watchGrid");
    document.getElementById("watchLoadMoreWrap").classList.add("hidden");
    gridEl.innerHTML = "";

    const videoExts = [".mkv", ".mp4", ".avi", ".webm", ".mov", ".m4v", ".ts", ".wmv"];
    const torrents = (state.snapshot && state.snapshot.torrents) || [];
    const matches = [];
    for (const t of torrents) {
      const files = (t.files || []).filter((f) => {
        const low = (f.name || "").toLowerCase();
        return videoExts.some((ext) => low.endsWith(ext));
      });
      if (files.length) matches.push({ torrent: t, files });
    }

    if (!matches.length) {
      statusEl.textContent = "В ваших загрузках пока нет торрентов с видеофайлами.";
      return;
    }
    statusEl.textContent = `Локальные видео-раздачи: ${matches.length}`;
    gridEl.style.display = "flex";
    gridEl.style.flexDirection = "column";
    for (const { torrent, files } of matches) {
      const div = document.createElement("div");
      div.className = "watch-source-row";
      const pct = Math.round((torrent.progress_fraction || 0) * 100);
      div.innerHTML = `
        <div class="watch-source-info">
          <div class="watch-source-title">${escHtml(torrent.name)}</div>
          <div class="watch-source-meta">
            <span class="watch-tag-source">Локально · ${pct}%</span>
            <span>Файлов видео: ${files.length}</span>
            <span>${fmtBytes(torrent.total_bytes || 0)}</span>
          </div>
        </div>
        <div class="watch-source-actions">
          <button class="primary-btn mini-btn" type="button">▶ Смотреть</button>
        </div>
      `;
      div.querySelector("button").addEventListener("click", () => {
        watchState.activeTorrentId = torrent.id;
        watchState.selectedItem = { title: torrent.name, media_type: "movie", id: `local_${torrent.id}` };
        const entries = files.map((f) => ({
          index: f.index,
          name: f.name,
          size: f.length,
          stream_url: `/api/stream/${torrent.id}/${f.index}/${encodeURIComponent(f.name)}`,
        }));
        setPlayerPlaylist(entries, 0, torrent.name, false);
      });
      gridEl.appendChild(div);
    }
  }

  function resetGridLayout() {
    const gridEl = document.getElementById("watchGrid");
    gridEl.style.display = "";
    gridEl.style.flexDirection = "";
  }

  function updateMarkEpBtn() {
    const btn = document.getElementById("btnWatchMarkEp");
    const tid = watchState.selectedItem?.tmdb_id;
    if (!btn || !tid) return;
    const watched = isEpWatched(tid, watchState.season, watchState.episode);
    btn.textContent = watched ? "✓ Просмотрено" : "✓ Отметить серию";
    btn.classList.toggle("active", watched);
  }

  function populateEpisodeSelectors(seasons) {
    const bar = document.getElementById("watchEpisodeBar");
    const sSel = document.getElementById("watchSeasonSelect");
    const eSel = document.getElementById("watchEpisodeSelect");
    if (!seasons || !seasons.length) {
      bar.classList.add("hidden");
      return;
    }
    const tid = watchState.selectedItem?.tmdb_id;
    sSel.innerHTML = "";
    for (const s of seasons) {
      const opt = document.createElement("option");
      opt.value = String(s.season_number);
      opt.textContent = `${s.season_number} (${s.episode_count} сер.)`;
      sSel.appendChild(opt);
    }
    const fillEpisodes = (seasonNum) => {
      const found = seasons.find((x) => x.season_number === seasonNum) || seasons[0];
      const count = Math.max(1, Math.min(200, found?.episode_count || 1));
      eSel.innerHTML = "";
      for (let i = 1; i <= count; i++) {
        const opt = document.createElement("option");
        opt.value = String(i);
        opt.textContent = isEpWatched(tid, found.season_number, i) ? `✓ Серия ${i}` : `Серия ${i}`;
        eSel.appendChild(opt);
      }
      watchState.season = found.season_number;
      watchState.episode = 1;
      updateMarkEpBtn();
    };
    fillEpisodes(seasons[0].season_number);
    sSel.onchange = () => {
      fillEpisodes(Number(sSel.value) || 1);
      loadWatchSources();
    };
    eSel.onchange = () => {
      watchState.episode = Number(eSel.value) || 1;
      updateMarkEpBtn();
      loadWatchSources();
    };
    bar.classList.remove("hidden");
  }

  function openTrailerModal(idx = 0) {
    const list = watchState.trailers || [];
    if (!list.length) return;
    const chosen = list[idx] || list[0];
    watchState.activeTrailerUrl = `https://www.youtube.com/watch?v=${encodeURIComponent(chosen.key)}`;
    document.getElementById("trailerModalTitle").textContent = chosen.name || "Трейлер";
    document.getElementById("trailerIframe").src =
      `https://www.youtube-nocookie.com/embed/${encodeURIComponent(chosen.key)}?autoplay=1&rel=0`;
    const picker = document.getElementById("trailerPickerRow");
    picker.innerHTML = "";
    if (list.length > 1) {
      list.forEach((trItem, i) => {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = `watch-flt-btn${i === idx ? " active" : ""}`;
        btn.textContent = trItem.name || `Трейлер ${i + 1}`;
        btn.addEventListener("click", () => openTrailerModal(i));
        picker.appendChild(btn);
      });
    }
    document.getElementById("modalTrailer").classList.remove("hidden");
  }

  function closeTrailerModal() {
    document.getElementById("trailerIframe").src = "about:blank";
    document.getElementById("modalTrailer").classList.add("hidden");
  }

  async function openWatchDetail(item) {
    watchState.selectedItem = item;
    watchState.imdbId = item.imdb_id || "";
    watchState.seasons = [];
    watchState.season = 1;
    watchState.episode = 1;
    watchState.rawTorrents = [];
    watchState.torrentFilter = "all";
    watchState.trailers = [];
    document.querySelectorAll(".watch-flt-btn").forEach((b) => b.classList.toggle("active", b.dataset.tflt === "all"));
    document.getElementById("watchEpisodeBar").classList.add("hidden");
    document.getElementById("btnWatchTrailer").classList.add("hidden");
    document.getElementById("watchDetailBadges").innerHTML = "";
    const tagEl = document.getElementById("watchDetailTagline");
    tagEl.textContent = "";
    tagEl.classList.add("hidden");
    document.getElementById("watchCollectionSection").classList.add("hidden");
    document.getElementById("watchCastSection").classList.add("hidden");
    document.getElementById("watchSimilarSection").classList.add("hidden");
    updateBookmarkButtons(item);
    showWatchPane("detail");

    const bgEl = document.getElementById("watchDetailBackdrop");
    const bgUrl = item.backdrop || item.poster || "";
    bgEl.style.backgroundImage = bgUrl ? `url("${bgUrl.replace(/"/g, "")}")` : "none";

    const posterEl = document.getElementById("watchDetailPoster");
    posterEl.src = item.poster || "";
    posterEl.style.display = item.poster ? "block" : "none";
    document.getElementById("watchDetailTitle").textContent = item.title;
    document.getElementById("watchDetailSub").textContent = [
      item.original_title && item.original_title !== item.title ? item.original_title : "",
      item.year,
      item.rating ? `★ ${item.rating}` : "",
    ].filter(Boolean).join(" · ");
    document.getElementById("watchDetailOverview").textContent = item.overview || "";
    document.getElementById("watchSourcesList").innerHTML = `<div class="watch-status-text">Загрузка метаданных и источников...</div>`;

    if (item.tmdb_id) {
      const meta = await api(`/api/watch/meta?media_type=${encodeURIComponent(item.media_type)}&tmdb_id=${item.tmdb_id}`);
      if (meta.ok) {
        if (meta.imdb_id) watchState.imdbId = meta.imdb_id;
        if (item.media_type === "tv" && meta.seasons && meta.seasons.length) {
          watchState.seasons = meta.seasons;
          populateEpisodeSelectors(meta.seasons);
        }
        if (meta.tagline) {
          tagEl.textContent = `«${meta.tagline}»`;
          tagEl.classList.remove("hidden");
        }
        const badges = [];
        if (meta.vote_average) badges.push(`★ TMDB ${meta.vote_average}`);
        if (meta.imdb_id) badges.push(`IMDb ${meta.imdb_id}`);
        if (meta.runtime > 0) badges.push(`${meta.runtime} мин`);
        if (meta.genres && meta.genres.length) badges.push(...meta.genres.slice(0, 4));
        if (meta.next_episode) {
          badges.push(`Следующая серия: S${meta.next_episode.season_number}E${meta.next_episode.episode_number} (${meta.next_episode.air_date})`);
        }
        document.getElementById("watchDetailBadges").innerHTML = badges
          .map((b) => `<span class="watch-meta-pill">${escHtml(b)}</span>`)
          .join("");

        watchState.trailers = meta.trailers || [];
        document.getElementById("btnWatchTrailer").classList.toggle("hidden", watchState.trailers.length === 0);

        if (meta.collection && meta.collection.parts && meta.collection.parts.length > 1) {
          document.getElementById("watchCollectionTitle").textContent = meta.collection.name || "Части франшизы";
          const cRow = document.getElementById("watchCollectionRow");
          cRow.innerHTML = "";
          for (const part of meta.collection.parts) cRow.appendChild(buildWatchCard(part));
          document.getElementById("watchCollectionSection").classList.remove("hidden");
        }

        if (meta.cast && meta.cast.length) {
          const castRow = document.getElementById("watchCastRow");
          castRow.innerHTML = "";
          for (const person of meta.cast) {
            const pCard = document.createElement("div");
            pCard.className = "watch-cast-card";
            pCard.innerHTML = `
              ${person.photo
                ? `<img class="watch-cast-photo" src="${escHtml(person.photo)}" loading="lazy" alt="" />`
                : `<div class="watch-cast-fallback">${escHtml((person.name || "?").charAt(0).toUpperCase())}</div>`}
              <div class="watch-cast-body">
                <div class="watch-cast-name">${escHtml(person.name)}</div>
                <div class="watch-cast-role">${escHtml(person.role)}</div>
              </div>
            `;
            pCard.addEventListener("click", () => openPersonDetail(person.id));
            castRow.appendChild(pCard);
          }
          document.getElementById("watchCastSection").classList.remove("hidden");
        }

        if (meta.similar && meta.similar.length) {
          const sRow = document.getElementById("watchSimilarRow");
          sRow.innerHTML = "";
          for (const sim of meta.similar) sRow.appendChild(buildWatchCard(sim));
          document.getElementById("watchSimilarSection").classList.remove("hidden");
        }
      }
    }
    loadWatchSources();
  }

  function qualityRank(row) {
    switch (row.resolution) {
      case "2160p": return 4;
      case "1080p": return 3;
      case "720p": return 2;
      case "480p": return 1;
      default: return 0;
    }
  }

  function renderFilteredTorrents() {
    const listEl = document.getElementById("watchSourcesList");
    const countEl = document.getElementById("watchSourceCount");
    const item = watchState.selectedItem;
    if (!item) return;

    const flt = watchState.torrentFilter;
    let list = watchState.rawTorrents.filter((r) => {
      if (flt === "ru") return !!r.is_ru;
      if (flt === "4k") return r.resolution === "2160p";
      if (flt === "1080p") return r.resolution === "1080p";
      if (flt === "720p") return r.resolution === "720p";
      if (flt === "hdr") return !!r.hdr;
      return true;
    });

    const sortMode = watchState.torrentSort;
    if (sortMode === "seeds") {
      list = [...list].sort((a, b) => (b.seeds || 0) - (a.seeds || 0));
    } else if (sortMode === "quality") {
      list = [...list].sort((a, b) => qualityRank(b) - qualityRank(a) || (b.seeds || 0) - (a.seeds || 0));
    } else if (sortMode === "size") {
      list = [...list].sort((a, b) => (b.size_bytes || 0) - (a.size_bytes || 0));
    }

    countEl.textContent = `${list.length} из ${watchState.rawTorrents.length}`;
    if (!list.length) {
      listEl.innerHTML = `<div class="watch-status-text">Нет раздач под выбранный фильтр. Сбросьте фильтр или нажмите «+ Magnet в поток».</div>`;
      return;
    }

    listEl.innerHTML = "";
    for (const row of list) {
      const div = document.createElement("div");
      div.className = "watch-source-row";
      const sizeLabel = row.size_str || (row.size_bytes ? fmtBytes(row.size_bytes) : "—");
      div.innerHTML = `
        <div class="watch-source-info">
          <div class="watch-source-title">${escHtml(row.title)}</div>
          <div class="watch-source-meta">
            <span class="watch-tag-source">${escHtml(row.source || "Torrent")}</span>
            ${row.is_ru ? `<span class="watch-tag-ru">RU</span>` : ""}
            ${row.resolution ? `<span>${escHtml(row.resolution)}</span>` : (row.quality ? `<span>${escHtml(row.quality)}</span>` : "")}
            ${row.hdr ? `<span class="watch-tag-hdr">HDR</span>` : ""}
            ${row.voices ? `<span>${escHtml(row.voices)}</span>` : ""}
            <span>${escHtml(sizeLabel)}</span>
            <span>Сиды: ${row.seeds}</span>
            ${row.tracker ? `<span>${escHtml(row.tracker)}</span>` : ""}
          </div>
        </div>
        <div class="watch-source-actions">
          <button class="primary-btn mini-btn btn-watch-play" type="button">▶ Смотреть</button>
          <button class="ghost-btn mini-btn btn-watch-dl" type="button">+ Скачать</button>
        </div>
      `;
      div.querySelector(".btn-watch-play").addEventListener("click", () => {
        streamMagnetInPlayer(row.magnet, item.title, item.poster, row.file_idx ?? null);
      });
      div.querySelector(".btn-watch-dl").addEventListener("click", async () => {
        const addRes = await api("/api/torrent/add-magnet", "POST", { url: row.magnet });
        if (addRes.ok) showToast("Торрент добавлен в Загрузки");
        else showToast(addRes.message || "Ошибка добавления", true);
      });
      listEl.appendChild(div);
    }
  }

  async function loadWatchSources() {
    const item = watchState.selectedItem;
    const listEl = document.getElementById("watchSourcesList");
    const filterBar = document.getElementById("watchFilterBar");
    if (!item) return;

    if (watchState.activeSourceTab === "torrents") {
      filterBar.classList.remove("hidden");
      listEl.innerHTML = `<div class="watch-status-text">Поиск торрент-раздач (Torrentio + JacRed)...</div>`;
      const params = new URLSearchParams({
        q: item.title || "",
        original_title: item.original_title || "",
        year: item.year || "",
        media_type: item.media_type || "movie",
        imdb_id: watchState.imdbId || "",
      });
      if (item.media_type === "tv") {
        params.set("season", String(watchState.season));
        params.set("episode", String(watchState.episode));
      }
      const res = await api(`/api/watch/torrents?${params.toString()}`);
      if (!res.ok) {
        watchState.rawTorrents = [];
        document.getElementById("watchSourceCount").textContent = "";
        listEl.innerHTML = `<div class="watch-status-text">${escHtml(res.message || "Ошибка поиска торрентов")}</div>`;
        return;
      }
      watchState.rawTorrents = res.items || [];
      if (!watchState.rawTorrents.length) {
        document.getElementById("watchSourceCount").textContent = "0";
        listEl.innerHTML = `<div class="watch-status-text">Раздачи не найдены. Попробуйте «+ Magnet в поток» или другой запрос.</div>`;
        return;
      }
      renderFilteredTorrents();
    } else {
      filterBar.classList.add("hidden");
      listEl.innerHTML = `<div class="watch-status-text">Запрос онлайн-балансеров (AniLiberty / Lampac)...</div>`;
      const params = new URLSearchParams({
        title: item.title || "",
        original_title: item.original_title || "",
        year: item.year || "",
      });
      if (item.tmdb_id) params.set("tmdb_id", String(item.tmdb_id));
      if (watchState.imdbId) params.set("imdb_id", watchState.imdbId);

      const res = await api(`/api/watch/balancers?${params.toString()}`);
      const hasStreams = res.streams && res.streams.length > 0;
      const hasBalancers = res.balancers && res.balancers.length > 0;

      if (!hasStreams && !hasBalancers) {
        listEl.innerHTML = `
          <div class="watch-source-row">
            <div class="watch-source-info">
              <div class="watch-source-title">Онлайн-балансеры</div>
              <div class="watch-source-meta">${escHtml(res.message || "Потоки не найдены.")}</div>
            </div>
            ${!res.lampac_url ? `<button class="primary-btn mini-btn" id="btnInlineOpenSources" type="button">Настроить Lampac</button>` : ""}
          </div>
        `;
        document.getElementById("btnInlineOpenSources")?.addEventListener("click", () => openSettingsModal(false));
        return;
      }

      listEl.innerHTML = "";
      if (hasStreams) {
        const entries = res.streams.map((s, idx) => ({
          index: idx,
          name: s.episode || s.title,
          stream_url: s.url,
          is_hls: !!s.is_hls,
          qualities: s.qualities || [],
        }));
        res.streams.forEach((s, idx) => {
          const div = document.createElement("div");
          div.className = "watch-source-row";
          const epTitle = s.episode ? `${s.title} — ${s.episode}` : s.title;
          div.innerHTML = `
            <div class="watch-source-info">
              <div class="watch-source-title">${escHtml(epTitle)}</div>
              <div class="watch-source-meta">
                <span class="watch-tag-source">${escHtml(s.balancer)}</span>
                <span class="watch-tag-ru">RU</span>
                ${s.quality ? `<span>${escHtml(s.quality)}</span>` : ""}
              </div>
            </div>
            <div class="watch-source-actions">
              <button class="primary-btn mini-btn btn-hls-play" type="button">▶ Смотреть</button>
            </div>
          `;
          div.querySelector(".btn-hls-play").addEventListener("click", () => {
            watchState.activeTorrentId = null;
            setPlayerPlaylist(entries, idx, item.title, true);
          });
          listEl.appendChild(div);
        });
      }
      if (hasBalancers) {
        for (const b of res.balancers) {
          const div = document.createElement("div");
          div.className = "watch-source-row";
          div.innerHTML = `
            <div class="watch-source-info">
              <div class="watch-source-title">${escHtml(b.name)}</div>
              <div class="watch-source-meta"><span>${escHtml(b.url)}</span></div>
            </div>
            <div class="watch-source-actions">
              <button class="primary-btn mini-btn" type="button">▶ Открыть</button>
            </div>
          `;
          div.querySelector("button").addEventListener("click", async () => {
            showToast(`Запрос ${b.name}...`);
            const resolved = await api(`/api/watch/lampac-resolve?url=${encodeURIComponent(b.url)}`);
            if (resolved.ok && resolved.streams && resolved.streams.length) {
              const entries = resolved.streams.map((s, idx) => ({
                index: idx,
                name: s.episode ? `${s.title} (${s.episode})` : s.title,
                stream_url: s.url,
                is_hls: !!s.is_hls,
                qualities: s.qualities || [],
              }));
              watchState.activeTorrentId = null;
              setPlayerPlaylist(entries, 0, item.title, false);
            } else {
              api("/api/system/open-url", "POST", { url: b.url });
            }
          });
          listEl.appendChild(div);
        }
      }
    }
  }

  function cleanupActiveTempStream(keep = false) {
    const tid = watchState.activeTempTorrentId;
    const tsh = watchState.activeTorrServerHash;
    watchState.activeTempTorrentId = null;
    watchState.activeTorrServerHash = "";
    if (tid !== null || tsh) {
      api("/api/watch/stream-cleanup", "POST", {
        torrent_id: tid,
        torrserver_hash: tsh || null,
        keep: !!keep,
      }).catch(() => {});
    }
    updatePlayerModeUI();
  }

  function updatePlayerModeUI() {
    const keepBtn = document.getElementById("btnPlayerKeepTemp");
    const badge = document.getElementById("playerModeBadge");
    if (!keepBtn || !badge) return;
    if (watchState.activeTempTorrentId !== null) {
      keepBtn.classList.remove("hidden");
      badge.textContent = "Временный кэш";
      badge.classList.remove("hidden");
    } else if (watchState.activeTorrServerHash) {
      keepBtn.classList.add("hidden");
      badge.textContent = "RAM · 0 Б на диске";
      badge.classList.remove("hidden");
    } else {
      keepBtn.classList.add("hidden");
      badge.classList.add("hidden");
    }
  }

  async function streamMagnetInPlayer(magnet, title, poster, fileIdx = null) {
    cleanupActiveTempStream(false);
    showToast("Подключение к торренту и буферизация...");
    const res = await api("/api/watch/stream-magnet", "POST", {
      magnet,
      title: title || "",
      poster: poster || "",
      file_idx: fileIdx,
    });
    if (!res.ok || !res.files || !res.files.length) {
      showToast(res.message || "Не удалось получить видеофайлы из торрента (дождитесь метаданных)", true);
      return;
    }
    watchState.activeTorrentId = typeof res.torrent_id === "number" ? res.torrent_id : null;
    watchState.activeTempTorrentId = res.is_temporary && typeof res.torrent_id === "number" ? res.torrent_id : null;
    watchState.activeTorrServerHash = res.torrserver_hash || "";
    updatePlayerModeUI();
    const startIdx = typeof res.preferred_index === "number" ? res.preferred_index : 0;
    setPlayerPlaylist(res.files, startIdx, title, false);
  }

  function setPlayerPlaylist(entries, startIdx, baseTitle, isHls) {
    watchState.playlist = entries || [];
    watchState.playlistIndex = Math.max(0, Math.min(startIdx, watchState.playlist.length - 1));
    document.getElementById("playerDrawerTitle").textContent = (entries && entries[0]?.is_live) ? "Телеканалы" : "Плейлист / Серии";
    const hasMulti = watchState.playlist.length > 1;
    document.getElementById("btnPlayerPlaylist").classList.toggle("hidden", !hasMulti);
    document.getElementById("btnPlayerPrev").classList.toggle("hidden", !hasMulti);
    document.getElementById("btnPlayerNext").classList.toggle("hidden", !hasMulti);
    renderPlaylistDrawer(baseTitle);
    const cur = watchState.playlist[watchState.playlistIndex];
    if (cur) {
      const fullTitle = baseTitle ? `${baseTitle} — ${cur.name}` : cur.name;
      watchState.qualities = cur.qualities || [];
      playStreamUrl(cur.stream_url, fullTitle, typeof cur.is_hls === "boolean" ? cur.is_hls : isHls);
    }
  }

  function renderPlaylistDrawer(baseTitle) {
    const list = document.getElementById("playerPlaylistList");
    list.innerHTML = "";
    watchState.playlist.forEach((f, idx) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `player-playlist-item${idx === watchState.playlistIndex ? " active" : ""}`;
      btn.textContent = (f.name || `Файл #${idx + 1}`).split(/[\\/]/).pop();
      btn.addEventListener("click", () => {
        watchState.playlistIndex = idx;
        watchState.qualities = f.qualities || [];
        renderPlaylistDrawer(baseTitle);
        const fullTitle = baseTitle ? `${baseTitle} — ${f.name}` : f.name;
        playStreamUrl(f.stream_url, fullTitle, typeof f.is_hls === "boolean" ? f.is_hls : watchState.currentIsHls);
        document.getElementById("playerPlaylistDrawer").classList.add("hidden");
      });
      list.appendChild(btn);
    });
  }

  function destroyHls() {
    if (watchState.hls) {
      try {
        watchState.hls.destroy();
      } catch (_) {}
      watchState.hls = null;
    }
  }

  function getVirtualTime() {
    const v = document.getElementById("watchVideo");
    const cur = v && Number.isFinite(v.currentTime) ? v.currentTime : 0;
    return watchState.transcodeMode ? watchState.transcodeOffsetSec + cur : cur;
  }

  function getVirtualDuration() {
    const v = document.getElementById("watchVideo");
    if (watchState.transcodeMode && watchState.probedDuration > 0) {
      return watchState.probedDuration;
    }
    return v && Number.isFinite(v.duration) ? v.duration : 0;
  }

  function buildTranscodeUrl(startSec) {
    const vcopy = watchState.canCopyVideo && watchState.maxHeight === 0 ? 1 : 0;
    const params = new URLSearchParams({
      url: watchState.transcodeBaseUrl,
      audio: String(watchState.activeAudioIdx || 0),
      start: Math.max(0, startSec).toFixed(2),
      vcopy: String(vcopy),
      max_h: String(watchState.maxHeight || 0),
    });
    return `/api/watch/transcode?${params.toString()}`;
  }

  function updateEngineBadge() {
    const badge = document.getElementById("playerEngineBadge");
    if (!badge) return;
    if (!watchState.transcodeMode) {
      badge.classList.add("hidden");
      badge.textContent = "";
      return;
    }
    const label = watchState.canCopyVideo && watchState.maxHeight === 0
      ? "Direct Remux"
      : (watchState.hwLabel || "FFmpeg");
    badge.textContent = label;
    badge.classList.remove("hidden");
  }

  function populateAudioTracks(tracks, selectedIdx) {
    const sel = document.getElementById("playerAudioSelect");
    if (!sel) return;
    sel.innerHTML = "";
    if (!tracks || !tracks.length) {
      sel.classList.add("hidden");
      return;
    }
    for (const trk of tracks) {
      const opt = document.createElement("option");
      opt.value = String(trk.index);
      opt.textContent = `🎙 ${trk.label}`;
      if (trk.index === selectedIdx) opt.selected = true;
      sel.appendChild(opt);
    }
    sel.classList.remove("hidden");
  }

  function populateTranscodeQualities(sourceHeight) {
    const sel = document.getElementById("playerQualitySelect");
    sel.innerHTML = "";
    const choices = [{ val: 0, label: sourceHeight > 0 ? `Оригинал (${sourceHeight}p)` : "Оригинал" }];
    for (const h of [1080, 720, 480]) {
      if (sourceHeight <= 0 || h < sourceHeight) {
        choices.push({ val: h, label: `${h}p` });
      }
    }
    for (const c of choices) {
      const opt = document.createElement("option");
      opt.value = String(c.val);
      opt.textContent = c.label;
      if (c.val === watchState.maxHeight) opt.selected = true;
      sel.appendChild(opt);
    }
    sel.onchange = () => {
      const nextH = Number(sel.value) || 0;
      if (nextH === watchState.maxHeight) return;
      const resume = getVirtualTime();
      watchState.maxHeight = nextH;
      updateEngineBadge();
      startTranscodeAt(resume);
    };
    sel.classList.toggle("hidden", choices.length <= 1);
  }

  function applySelectedSubtitle() {
    clearVideoTracks();
    const sel = document.getElementById("playerSubSelect");
    const video = document.getElementById("watchVideo");
    const rawUrl = sel ? sel.value : "";
    if (!rawUrl) return;
    const totalOffset = (watchState.transcodeMode ? watchState.transcodeOffsetSec : 0) - (watchState.subOffsetSec || 0);
    let finalUrl = rawUrl;
    if (Math.abs(totalOffset) > 0.1) {
      const sep = finalUrl.includes("?") ? "&" : "?";
      finalUrl = `${finalUrl}${sep}offset=${Math.max(0, totalOffset).toFixed(2)}`;
    }
    const track = document.createElement("track");
    track.kind = "subtitles";
    track.label = sel.selectedOptions[0]?.textContent || "Subtitles";
    track.srclang = "ru";
    track.default = true;
    track.src = finalUrl;
    video.appendChild(track);
    setTimeout(() => {
      if (video.textTracks && video.textTracks[0]) {
        video.textTracks[0].mode = "showing";
      }
    }, 80);
  }

  function applyVideoPictureFilter() {
    const v = document.getElementById("watchVideo");
    if (!v) return;
    const base = `brightness(${watchState.picBright}%) contrast(${watchState.picContrast}%) saturate(${watchState.picSat}%)`;
    v.style.filter = (watchState.picBright === 100 && watchState.picContrast === 100 && watchState.picSat === 100) ? "" : base;
  }

  const ASPECT_MODES = [
    { cls: "", label: "Вместить" },
    { cls: "fit-cover", label: "Заполнить" },
    { cls: "fit-fill", label: "Растянуть" },
    { cls: "fit-zoom21", label: "21:9 Кроп" },
  ];

  function applyAspectMode() {
    const v = document.getElementById("watchVideo");
    const btn = document.getElementById("btnPlayerAspect");
    const mode = ASPECT_MODES[watchState.aspectIdx % ASPECT_MODES.length];
    v.classList.remove("fit-cover", "fit-fill", "fit-zoom21");
    if (mode.cls) v.classList.add(mode.cls);
    if (btn) btn.textContent = mode.label;
  }

  function cancelNextCountdown() {
    if (watchState.nextCountdownTimer) {
      clearInterval(watchState.nextCountdownTimer);
      watchState.nextCountdownTimer = null;
    }
    document.getElementById("playerNextOverlay").classList.add("hidden");
  }

  function startNextCountdown() {
    if (watchState.isLiveTv || watchState.nextCountdownTimer) return;
    if (watchState.playlistIndex + 1 >= watchState.playlist.length) return;
    if (watchState.nextPromptShownForIdx === watchState.playlistIndex) return;
    watchState.nextPromptShownForIdx = watchState.playlistIndex;
    const nextItem = watchState.playlist[watchState.playlistIndex + 1];
    document.getElementById("playerNextTitle").textContent = (nextItem?.name || "Следующая серия").split(/[\\/]/).pop();
    let left = 15;
    document.getElementById("playerNextCountdown").textContent = String(left);
    document.getElementById("playerNextOverlay").classList.remove("hidden");
    watchState.nextCountdownTimer = setInterval(() => {
      left -= 1;
      document.getElementById("playerNextCountdown").textContent = String(Math.max(0, left));
      if (left <= 0) {
        cancelNextCountdown();
        document.getElementById("btnPlayerNext").click();
      }
    }, 1000);
  }

  function startTranscodeAt(startSec) {
    const video = document.getElementById("watchVideo");
    const maxPos = watchState.probedDuration > 2 ? watchState.probedDuration - 1 : Infinity;
    const clamped = Math.max(0, Math.min(startSec || 0, maxPos));
    const rate = Number(document.getElementById("playerSpeedSelect").value) || 1;
    watchState.transcodeOffsetSec = clamped;
    document.getElementById("playerErrorOverlay").classList.add("hidden");
    document.getElementById("playerBufferOverlay").classList.remove("hidden");
    document.getElementById("playerBufferText").textContent = "Подготовка потока...";
    updateEngineBadge();
    video.src = buildTranscodeUrl(clamped);
    video.playbackRate = rate;
    video.play().catch(() => {});
    applySelectedSubtitle();
    syncTimeAndProgress();
    resetPlayerIdleTimer();
  }

  function seekVirtualTo(targetSec) {
    const video = document.getElementById("watchVideo");
    const dur = getVirtualDuration();
    const clamped = dur > 0 ? Math.max(0, Math.min(targetSec, Math.max(0, dur - 0.5))) : Math.max(0, targetSec);
    if (!watchState.transcodeMode) {
      if (Number.isFinite(video.duration) && video.duration > 0) {
        video.currentTime = clamped;
        syncTimeAndProgress();
      }
      return;
    }
    const rel = clamped - watchState.transcodeOffsetSec;
    let maxBuf = 0;
    if (video.buffered && video.buffered.length > 0) {
      maxBuf = video.buffered.end(video.buffered.length - 1);
    }
    if (rel >= 0 && rel <= maxBuf) {
      video.currentTime = rel;
      syncTimeAndProgress();
    } else {
      startTranscodeAt(clamped);
    }
  }

  function updateQualitySelector() {
    const sel = document.getElementById("playerQualitySelect");
    if (watchState.transcodeMode) return;
    sel.innerHTML = "";
    if (watchState.qualities && watchState.qualities.length > 1) {
      for (const q of watchState.qualities) {
        const opt = document.createElement("option");
        opt.value = q.url;
        opt.textContent = q.label;
        if (q.url === watchState.currentStreamUrl) opt.selected = true;
        sel.appendChild(opt);
      }
      sel.onchange = () => {
        const target = sel.value;
        if (!target || target === watchState.currentStreamUrl) return;
        watchState.pendingResumeTime = getVirtualTime();
        playStreamUrl(target, watchState.currentTitle, target.includes(".m3u8"));
      };
      sel.classList.remove("hidden");
      return;
    }

    if (watchState.hls && watchState.hls.levels && watchState.hls.levels.length > 1) {
      const autoOpt = document.createElement("option");
      autoOpt.value = "-1";
      autoOpt.textContent = "Авто";
      sel.appendChild(autoOpt);
      watchState.hls.levels.forEach((lvl, idx) => {
        const opt = document.createElement("option");
        opt.value = String(idx);
        opt.textContent = lvl.height ? `${lvl.height}p` : `Ур. ${idx + 1}`;
        sel.appendChild(opt);
      });
      sel.value = String(watchState.hls.currentLevel);
      sel.onchange = () => {
        if (watchState.hls) watchState.hls.currentLevel = Number(sel.value);
      };
      sel.classList.remove("hidden");
      return;
    }

    sel.classList.add("hidden");
  }

  async function loadSubtitlesForPlayer(embeddedSubs = [], gen = watchState.playGeneration) {
    const sel = document.getElementById("playerSubSelect");
    const prevValue = sel.value;
    sel.innerHTML = `<option value="">CC Выкл</option>`;
    clearVideoTracks();

    for (const sub of embeddedSubs) {
      const opt = document.createElement("option");
      opt.value = `/api/watch/embedded-sub?url=${encodeURIComponent(watchState.transcodeBaseUrl || watchState.currentStreamUrl)}&sub_idx=${sub.index}`;
      opt.textContent = `CC [Встроенные] ${sub.label}`;
      sel.appendChild(opt);
    }

    if (!watchState.imdbId || !watchState.imdbId.startsWith("tt")) return;

    const item = watchState.selectedItem || {};
    const params = new URLSearchParams({
      media_type: item.media_type || "movie",
      imdb_id: watchState.imdbId,
    });
    if (item.media_type === "tv") {
      params.set("season", String(watchState.season));
      params.set("episode", String(watchState.episode));
    }
    const res = await api(`/api/watch/subtitles?${params.toString()}`);
    if (gen !== watchState.playGeneration || !res.ok || !res.subtitles) return;
    for (const sub of res.subtitles) {
      const opt = document.createElement("option");
      opt.value = sub.url;
      opt.textContent = `CC ${sub.label}`;
      sel.appendChild(opt);
    }
    if (prevValue && [...sel.options].some((o) => o.value === prevValue)) {
      sel.value = prevValue;
      applySelectedSubtitle();
    }
  }

  function clearVideoTracks() {
    const v = document.getElementById("watchVideo");
    v.querySelectorAll("track").forEach((t) => t.remove());
  }

  function updatePlayerTorrentStats() {
    const pill = document.getElementById("playerTorrentStats");
    const bufSub = document.getElementById("playerBufferSub");
    if (watchState.activeTorrentId === null) {
      pill.classList.add("hidden");
      bufSub.textContent = "";
      return;
    }
    const torrents = (state.snapshot && state.snapshot.torrents) || [];
    const t = torrents.find((x) => x.id === watchState.activeTorrentId);
    if (!t) {
      pill.classList.add("hidden");
      return;
    }
    const pct = ((t.progress_fraction || 0) * 100).toFixed(1);
    const txt = `↓ ${fmtBytes(t.download_speed_bps || 0)}/с · ${t.peers_seeders || 0} сид. · ${pct}%`;
    pill.textContent = txt;
    pill.classList.remove("hidden");
    if (!document.getElementById("playerBufferOverlay").classList.contains("hidden")) {
      bufSub.textContent = txt;
    }
  }

  async function playStreamUrl(url, fullTitle, isHls = false, liveStage = 0) {
    const box = document.getElementById("watchPlayerBox");
    const video = document.getElementById("watchVideo");
    const titleEl = document.getElementById("watchPlayerTitle");
    const gen = ++watchState.playGeneration;

    cancelNextCountdown();
    destroyHls();
    video.pause();
    video.removeAttribute("src");
    video.load();

    const curPlaylistEntry = watchState.playlist[watchState.playlistIndex];
    watchState.isLiveTv = !!(curPlaylistEntry && curPlaylistEntry.is_live);
    watchState.liveAttemptStage = liveStage;
    watchState.nextPromptShownForIdx = -1;
    watchState.transcodeMode = false;
    watchState.transcodeBaseUrl = "";
    watchState.transcodeOffsetSec = 0;
    watchState.probedDuration = 0;
    watchState.canCopyVideo = false;
    watchState.audioTracks = [];
    watchState.activeAudioIdx = 0;
    watchState.embeddedSubs = [];
    watchState.maxHeight = 0;
    watchState.hwEncoder = "";
    watchState.hwLabel = "";
    watchState.seekPreviewSec = null;
    updateEngineBadge();
    document.getElementById("playerLiveBadge").classList.toggle("hidden", !watchState.isLiveTv);
    document.getElementById("playerAudioSelect").classList.add("hidden");
    document.getElementById("btnPlayerInstallEngine").classList.add("hidden");
    document.getElementById("playerErrorOverlay").classList.add("hidden");
    document.getElementById("playerBufferOverlay").classList.remove("hidden");
    document.getElementById("playerBufferText").textContent = watchState.isLiveTv
      ? (liveStage > 0 ? "Переподключение через встроенный FFmpeg..." : "Подключение к каналу...")
      : "Буферизация потока...";

    const isServerMp4Stream = url.startsWith("/api/iptv/live") || url.startsWith("/api/watch/transcode");
    watchState.currentStreamUrl = url;
    watchState.currentTitle = fullTitle;
    watchState.currentIsHls = !isServerMp4Stream && (isHls || url.includes(".m3u8") || (curPlaylistEntry && curPlaylistEntry.is_hls));
    titleEl.textContent = fullTitle;
    box.classList.remove("hidden");
    box.scrollIntoView({ behavior: "smooth", block: "nearest" });

    updatePlayerTorrentStats();
    if (watchState.statsTimer) clearInterval(watchState.statsTimer);
    watchState.statsTimer = setInterval(updatePlayerTorrentStats, 1000);

    if (watchState.currentIsHls && window.Hls && window.Hls.isSupported()) {
      loadSubtitlesForPlayer([], gen);
      const hls = new window.Hls();
      hls.loadSource(url);
      hls.attachMedia(video);
      hls.on(window.Hls.Events.MANIFEST_PARSED, () => {
        updateQualitySelector();
        if (watchState.pendingResumeTime > 0) {
          video.currentTime = watchState.pendingResumeTime;
          watchState.pendingResumeTime = 0;
        }
        video.play().catch(() => {});
      });
      hls.on(window.Hls.Events.ERROR, (_, data) => {
        if (data && data.fatal) {
          if (watchState.isLiveTv && liveStage < 1 && curPlaylistEntry && curPlaylistEntry.fallback_live_url) {
            playStreamUrl(curPlaylistEntry.fallback_live_url, fullTitle, false, 1);
            return;
          }
          showPlayerCodecError(
            watchState.isLiveTv ? "Канал сейчас недоступен" : "Ошибка загрузки HLS-потока",
            watchState.isLiveTv
              ? "Источник не отвечает (офлайн или геоблок). Переключите канал или попробуйте другой плейлист."
              : "Попробуйте другое качество или откройте поток во внешнем плеере."
          );
        }
      });
      watchState.hls = hls;
      resetPlayerIdleTimer();
      return;
    }

    const isLocalStream = !watchState.isLiveTv && !isServerMp4Stream && (url.startsWith("/") || url.startsWith("http://127.0.0.1") || url.startsWith("http://localhost"));
    if (isLocalStream) {
      document.getElementById("playerBufferText").textContent = "Анализ формата и дорожек...";
      const probe = await api(`/api/watch/probe?url=${encodeURIComponent(url)}`);
      if (gen !== watchState.playGeneration) return;
      watchState.engineAvailable = !!probe.available;
      if (probe.ok && probe.available && probe.needs_remux) {
        watchState.transcodeMode = true;
        watchState.transcodeBaseUrl = url;
        watchState.probedDuration = probe.duration || 0;
        watchState.canCopyVideo = !!probe.can_copy_video;
        watchState.audioTracks = probe.audio_tracks || [];
        watchState.embeddedSubs = probe.subtitle_tracks || [];
        watchState.hwEncoder = probe.hw_encoder || "libx264";
        watchState.hwLabel = probe.hw_label || "FFmpeg";

        const ruTrack = watchState.audioTracks.find((a) =>
          (a.lang || "").toLowerCase().startsWith("ru") || /rus|русс/i.test(a.label || "")
        );
        watchState.activeAudioIdx = ruTrack ? ruTrack.index : 0;
        populateAudioTracks(watchState.audioTracks, watchState.activeAudioIdx);
        populateTranscodeQualities(probe.height || 0);
        loadSubtitlesForPlayer(watchState.embeddedSubs, gen);

        const resume = watchState.pendingResumeTime || 0;
        watchState.pendingResumeTime = 0;
        startTranscodeAt(resume);
        return;
      }
    }

    loadSubtitlesForPlayer([], gen);
    document.getElementById("playerBufferText").textContent = watchState.isLiveTv ? "Запуск прямого эфира (FFmpeg)..." : "Буферизация потока...";
    video.src = url;
    updateQualitySelector();
    video.play().catch(() => {});
    resetPlayerIdleTimer();
  }

  function showPlayerCodecError(title, desc) {
    document.getElementById("playerBufferOverlay").classList.add("hidden");
    document.getElementById("playerErrorTitle").textContent = title;
    document.getElementById("playerErrorDesc").textContent = desc;
    const isLive = !!watchState.isLiveTv;
    document.getElementById("btnPlayerErrorNextCh").classList.toggle("hidden", !isLive || watchState.playlist.length <= 1);
    document.getElementById("btnPlayerErrorRetry").classList.toggle("hidden", !isLive);
    document.getElementById("btnPlayerErrorExternal").classList.toggle("hidden", isLive);
    document.getElementById("btnPlayerInstallEngine").classList.toggle("hidden", isLive || !!watchState.engineAvailable);
    document.getElementById("playerErrorOverlay").classList.remove("hidden");
  }

  async function installBuiltinMediaEngine() {
    const btn = document.getElementById("btnPlayerInstallEngine");
    if (btn) {
      btn.disabled = true;
      btn.textContent = "⏳ Скачивание FFmpeg...";
    }
    showToast("Установка встроенного медиа-движка (FFmpeg)...");
    await api("/api/watch/engine/install", "POST");
    const poll = async () => {
      const st = await api("/api/watch/engine/status");
      if (st.available) {
        watchState.engineAvailable = true;
        if (btn) {
          btn.disabled = false;
          btn.textContent = "⚡ Установить встроенный движок (FFmpeg)";
          btn.classList.add("hidden");
        }
        showToast(`Медиа-движок установлен (${st.hw_label || "FFmpeg"})`);
        if (watchState.currentStreamUrl) {
          playStreamUrl(watchState.currentStreamUrl, watchState.currentTitle, watchState.currentIsHls);
        }
        return;
      }
      if (st.installing) {
        if (btn) btn.textContent = `⏳ Загрузка FFmpeg: ${st.progress_pct || 0}%`;
        watchState.enginePollTimer = setTimeout(poll, 900);
      } else {
        if (btn) {
          btn.disabled = false;
          btn.textContent = "⚡ Повторить установку FFmpeg";
        }
        showToast(st.message || "Не удалось установить FFmpeg", true);
      }
    };
    watchState.enginePollTimer = setTimeout(poll, 700);
  }

  function showCenterFeedback(text) {
    const el = document.getElementById("playerCenterFeedback");
    el.textContent = text;
    el.classList.remove("hidden");
    if (watchState.feedbackTimer) clearTimeout(watchState.feedbackTimer);
    watchState.feedbackTimer = setTimeout(() => el.classList.add("hidden"), 700);
  }

  function resetPlayerIdleTimer() {
    const stage = document.getElementById("watchPlayerStage");
    const video = document.getElementById("watchVideo");
    stage.classList.remove("idle");
    if (watchState.idleTimer) clearTimeout(watchState.idleTimer);
    if (!video.paused && !video.ended) {
      watchState.idleTimer = setTimeout(() => {
        if (document.getElementById("playerPlaylistDrawer").classList.contains("hidden")) {
          stage.classList.add("idle");
        }
      }, 2600);
    }
  }

  function syncPlayButtons() {
    const video = document.getElementById("watchVideo");
    const paused = video.paused || video.ended;
    document.getElementById("iconPlayerPlay").classList.toggle("hidden", !paused);
    document.getElementById("iconPlayerPause").classList.toggle("hidden", paused);
  }

  function syncTimeAndProgress() {
    const video = document.getElementById("watchVideo");
    const dur = getVirtualDuration();
    const cur = getVirtualTime();
    const shownCur = watchState.seeking && watchState.seekPreviewSec !== null ? watchState.seekPreviewSec : cur;
    document.getElementById("playerTime").textContent = watchState.isLiveTv
      ? `${formatDuration(shownCur)} · Прямой эфир`
      : `${formatDuration(shownCur)} / ${formatDuration(dur)}`;

    if (dur > 0) {
      const pct = Math.min(100, Math.max(0, (shownCur / dur) * 100));
      document.getElementById("playerSeekFill").style.width = `${pct}%`;
      document.getElementById("playerSeekThumb").style.left = `${pct}%`;
    } else if (watchState.isLiveTv) {
      document.getElementById("playerSeekFill").style.width = "100%";
      document.getElementById("playerSeekThumb").style.left = "100%";
    }
    if (dur > 0 && video.buffered && video.buffered.length > 0) {
      const bEnd = video.buffered.end(video.buffered.length - 1)
        + (watchState.transcodeMode ? watchState.transcodeOffsetSec : 0);
      const bpct = Math.min(100, Math.max(0, (bEnd / dur) * 100));
      document.getElementById("playerSeekBuffered").style.width = `${bpct}%`;
    }

    if (!watchState.isLiveTv && dur > 60 && dur - cur <= 15 && cur > 10 && !video.paused) {
      startNextCountdown();
    }

    const now = Date.now();
    if (!watchState.isLiveTv && !watchState.seeking && dur > 15 && cur > 5 && now - watchState.lastHistorySaveMs > 5000 && watchState.selectedItem) {
      watchState.lastHistorySaveMs = now;
      const it = watchState.selectedItem;
      if (it.media_type === "tv" && it.tmdb_id && cur / dur >= 0.85 && !isEpWatched(it.tmdb_id, watchState.season, watchState.episode)) {
        setEpWatched(it.tmdb_id, watchState.season, watchState.episode, true);
        updateMarkEpBtn();
      }
      saveWatchHistoryEntry({
        key: it.id || `m_${it.title}`,
        title: it.title,
        original_title: it.original_title || it.title,
        year: it.year || "",
        media_type: it.media_type || "movie",
        poster: it.poster || "",
        backdrop: it.backdrop || "",
        overview: it.overview || "",
        rating: it.rating || "",
        tmdb_id: it.tmdb_id || null,
        imdb_id: watchState.imdbId || it.imdb_id || null,
        streamUrl: watchState.currentStreamUrl,
        isHls: watchState.currentIsHls,
        fileTitle: watchState.currentTitle,
        time: cur,
        duration: dur,
        updatedAt: now,
      });
    }
  }

  function seekToClientX(clientX, commit = true) {
    const track = document.getElementById("playerSeekTrack");
    const rect = track.getBoundingClientRect();
    const ratio = Math.min(1, Math.max(0, (clientX - rect.left) / Math.max(1, rect.width)));
    const dur = getVirtualDuration();
    if (dur <= 0) return;
    const targetSec = ratio * dur;
    watchState.seekPreviewSec = targetSec;
    if (commit) {
      seekVirtualTo(targetSec);
      watchState.seekPreviewSec = null;
    } else {
      syncTimeAndProgress();
    }
  }

  function closeWatchPlayer() {
    const video = document.getElementById("watchVideo");
    const cur = getVirtualTime();
    const dur = getVirtualDuration();
    if (cur > 5 && dur > 15 && !watchState.isLiveTv && watchState.selectedItem) {
      watchState.lastHistorySaveMs = 0;
      syncTimeAndProgress();
    }
    cancelNextCountdown();
    document.getElementById("playerSubPopover").classList.add("hidden");
    document.getElementById("playerPicPopover").classList.add("hidden");
    document.getElementById("playerLiveBadge").classList.add("hidden");
    watchState.playGeneration += 1;
    if (watchState.statsTimer) {
      clearInterval(watchState.statsTimer);
      watchState.statsTimer = null;
    }
    if (watchState.enginePollTimer) {
      clearTimeout(watchState.enginePollTimer);
      watchState.enginePollTimer = null;
    }
    destroyHls();
    clearVideoTracks();
    video.pause();
    video.removeAttribute("src");
    video.load();
    watchState.transcodeMode = false;
    watchState.transcodeBaseUrl = "";
    watchState.transcodeOffsetSec = 0;
    watchState.probedDuration = 0;
    watchState.audioTracks = [];
    watchState.embeddedSubs = [];
    watchState.seekPreviewSec = null;
    updateEngineBadge();
    document.getElementById("playerAudioSelect").classList.add("hidden");
    watchState.activeTorrentId = null;
    cleanupActiveTempStream(false);
    document.getElementById("playerPlaylistDrawer").classList.add("hidden");
    document.getElementById("watchPlayerBox").classList.add("hidden");
    if (document.fullscreenElement) {
      document.exitFullscreen().catch(() => {});
    }
  }

  // Player DOM Events
  (() => {
    const video = document.getElementById("watchVideo");
    const stage = document.getElementById("watchPlayerStage");
    const seekWrap = document.getElementById("playerSeekWrap");
    const seekTip = document.getElementById("playerSeekTip");
    const volSlider = document.getElementById("playerVolume");

    try {
      const savedVol = Number(localStorage.getItem(WATCH_VOL_KEY));
      if (Number.isFinite(savedVol) && savedVol >= 0 && savedVol <= 1) {
        video.volume = savedVol;
        volSlider.value = String(savedVol);
      }
    } catch (_) {}

    const syncVolIcons = () => {
      const muted = video.muted || video.volume === 0;
      document.getElementById("iconVolOn").classList.toggle("hidden", muted);
      document.getElementById("iconVolOff").classList.toggle("hidden", !muted);
    };
    syncVolIcons();

    video.addEventListener("loadstart", () => {
      document.getElementById("playerBufferOverlay").classList.remove("hidden");
    });
    video.addEventListener("waiting", () => {
      document.getElementById("playerBufferOverlay").classList.remove("hidden");
    });
    video.addEventListener("canplay", () => {
      document.getElementById("playerBufferOverlay").classList.add("hidden");
    });
    video.addEventListener("playing", () => {
      document.getElementById("playerBufferOverlay").classList.add("hidden");
      document.getElementById("playerErrorOverlay").classList.add("hidden");
      syncPlayButtons();
      resetPlayerIdleTimer();
    });
    video.addEventListener("pause", () => {
      syncPlayButtons();
      resetPlayerIdleTimer();
    });
    video.addEventListener("loadedmetadata", () => {
      if (!watchState.transcodeMode && watchState.pendingResumeTime > 0 && Number.isFinite(video.duration)) {
        video.currentTime = Math.min(watchState.pendingResumeTime, Math.max(0, video.duration - 2));
        watchState.pendingResumeTime = 0;
      }
      if (!watchState.transcodeMode && video.videoWidth === 0 && /\.(mkv|avi|ts|wmv)(\?|$)/i.test(watchState.currentStreamUrl)) {
        showPlayerCodecError(
          "Видеокодек не поддерживается напрямую",
          watchState.engineAvailable
            ? "Не удалось декодировать поток. Попробуйте внешний плеер MPV или VLC."
            : "Установите встроенный движок FFmpeg (1 клик) для MKV / HEVC / AC3 / DTS или откройте в MPV / VLC."
        );
      }
      syncTimeAndProgress();
    });
    video.addEventListener("timeupdate", syncTimeAndProgress);
    video.addEventListener("progress", syncTimeAndProgress);
    video.addEventListener("error", () => {
      if (!video.getAttribute("src") && !watchState.hls) return;
      if (watchState.isLiveTv) {
        const cur = watchState.playlist[watchState.playlistIndex];
        if (watchState.liveAttemptStage === 0 && cur && cur.fallback_live_url) {
          playStreamUrl(cur.fallback_live_url, watchState.currentTitle, false, 1);
          return;
        }
        if (watchState.liveAttemptStage === 1 && cur && cur.fallback_transcode_url) {
          playStreamUrl(cur.fallback_transcode_url, watchState.currentTitle, false, 2);
          return;
        }
        showPlayerCodecError(
          "Канал сейчас недоступен",
          "Источник не отвечает (офлайн или геоблок). Переключите канал или попробуйте другой плейлист."
        );
        return;
      }
      showPlayerCodecError(
        "Не удалось воспроизвести во встроенном плеере",
        watchState.engineAvailable
          ? "Проверьте доступность пиров/источника или откройте поток во внешнем плеере (MPV / VLC)."
          : "Для MKV, HEVC 10-bit, AC3 и DTS установите встроенный движок FFmpeg или откройте поток в MPV / VLC."
      );
    });
    video.addEventListener("ended", () => {
      if (watchState.playlistIndex + 1 < watchState.playlist.length) {
        document.getElementById("btnPlayerNext").click();
      } else {
        syncPlayButtons();
      }
    });

    stage.addEventListener("mousemove", resetPlayerIdleTimer);
    video.addEventListener("click", () => {
      if (video.paused) video.play().catch(() => {});
      else video.pause();
      showCenterFeedback(video.paused ? "Пауза" : "▶");
    });
    video.addEventListener("dblclick", () => {
      document.getElementById("btnPlayerFullscreen").click();
    });

    document.getElementById("btnPlayerPlay").addEventListener("click", () => {
      if (video.paused) video.play().catch(() => {});
      else video.pause();
    });
    document.getElementById("btnPlayerBack10").addEventListener("click", () => {
      seekVirtualTo(getVirtualTime() - 10);
      showCenterFeedback("-10с");
    });
    document.getElementById("btnPlayerFwd10").addEventListener("click", () => {
      seekVirtualTo(getVirtualTime() + 10);
      showCenterFeedback("+10с");
    });
    document.getElementById("btnPlayerPrev").addEventListener("click", () => {
      if (watchState.playlistIndex > 0) {
        watchState.playlistIndex -= 1;
        const f = watchState.playlist[watchState.playlistIndex];
        watchState.qualities = f.qualities || [];
        const base = watchState.selectedItem?.title || "";
        renderPlaylistDrawer(base);
        playStreamUrl(f.stream_url, base ? `${base} — ${f.name}` : f.name, typeof f.is_hls === "boolean" ? f.is_hls : watchState.currentIsHls);
      }
    });
    document.getElementById("btnPlayerNext").addEventListener("click", () => {
      if (watchState.playlistIndex + 1 < watchState.playlist.length) {
        watchState.playlistIndex += 1;
        const f = watchState.playlist[watchState.playlistIndex];
        watchState.qualities = f.qualities || [];
        const base = watchState.selectedItem?.title || "";
        renderPlaylistDrawer(base);
        playStreamUrl(f.stream_url, base ? `${base} — ${f.name}` : f.name, typeof f.is_hls === "boolean" ? f.is_hls : watchState.currentIsHls);
      }
    });

    document.getElementById("btnPlayerMute").addEventListener("click", () => {
      video.muted = !video.muted;
      syncVolIcons();
    });
    volSlider.addEventListener("input", () => {
      video.volume = Number(volSlider.value);
      video.muted = video.volume === 0;
      syncVolIcons();
      try { localStorage.setItem(WATCH_VOL_KEY, String(video.volume)); } catch (_) {}
    });

    document.getElementById("playerSpeedSelect").addEventListener("change", (e) => {
      video.playbackRate = Number(e.target.value) || 1;
    });
    document.getElementById("playerAudioSelect").addEventListener("change", (e) => {
      const nextIdx = Number(e.target.value) || 0;
      if (!watchState.transcodeMode || nextIdx === watchState.activeAudioIdx) return;
      const cur = getVirtualTime();
      watchState.activeAudioIdx = nextIdx;
      const trackLabel = e.target.selectedOptions[0]?.textContent || `Трек ${nextIdx + 1}`;
      showCenterFeedback(trackLabel);
      startTranscodeAt(cur);
    });
    document.getElementById("playerSubSelect").addEventListener("change", () => {
      applySelectedSubtitle();
    });

    document.getElementById("btnPlayerAspect").addEventListener("click", () => {
      watchState.aspectIdx = (watchState.aspectIdx + 1) % ASPECT_MODES.length;
      applyAspectMode();
      showCenterFeedback(ASPECT_MODES[watchState.aspectIdx].label);
    });

    document.getElementById("btnPlayerSubConfig").addEventListener("click", () => {
      document.getElementById("playerPicPopover").classList.add("hidden");
      document.getElementById("playerSubPopover").classList.toggle("hidden");
    });
    document.getElementById("playerSubSizeSlider").addEventListener("input", (e) => {
      const pct = Number(e.target.value) || 105;
      watchState.subScale = pct / 100;
      document.getElementById("playerSubSizeVal").textContent = `${pct}%`;
      document.getElementById("watchPlayerStage").style.setProperty("--sub-scale", String(watchState.subScale));
    });
    const shiftSub = (delta) => {
      watchState.subOffsetSec = delta === null ? 0 : Number((watchState.subOffsetSec + delta).toFixed(1));
      document.getElementById("playerSubOffsetVal").textContent = `${watchState.subOffsetSec >= 0 ? "+" : ""}${watchState.subOffsetSec.toFixed(1)}с`;
      applySelectedSubtitle();
    };
    document.getElementById("btnSubOffsetMinus").addEventListener("click", () => shiftSub(-0.5));
    document.getElementById("btnSubOffsetReset").addEventListener("click", () => shiftSub(null));
    document.getElementById("btnSubOffsetPlus").addEventListener("click", () => shiftSub(0.5));

    document.getElementById("btnPlayerPicture").addEventListener("click", () => {
      document.getElementById("playerSubPopover").classList.add("hidden");
      document.getElementById("playerPicPopover").classList.toggle("hidden");
    });
    const bindPicSlider = (id, key, valId) => {
      document.getElementById(id).addEventListener("input", (e) => {
        const v = Number(e.target.value) || 100;
        watchState[key] = v;
        document.getElementById(valId).textContent = `${v}%`;
        applyVideoPictureFilter();
      });
    };
    bindPicSlider("picBrightSlider", "picBright", "picBrightVal");
    bindPicSlider("picContrastSlider", "picContrast", "picContrastVal");
    bindPicSlider("picSatSlider", "picSat", "picSatVal");
    document.getElementById("btnPicReset").addEventListener("click", () => {
      watchState.picBright = 100;
      watchState.picContrast = 100;
      watchState.picSat = 100;
      document.getElementById("picBrightSlider").value = "100";
      document.getElementById("picContrastSlider").value = "100";
      document.getElementById("picSatSlider").value = "100";
      document.getElementById("picBrightVal").textContent = "100%";
      document.getElementById("picContrastVal").textContent = "100%";
      document.getElementById("picSatVal").textContent = "100%";
      applyVideoPictureFilter();
    });

    document.getElementById("btnPlayerNextNow").addEventListener("click", () => {
      cancelNextCountdown();
      document.getElementById("btnPlayerNext").click();
    });
    document.getElementById("btnPlayerNextCancel").addEventListener("click", cancelNextCountdown);

    document.getElementById("btnPlayerPip").addEventListener("click", async () => {
      try {
        if (document.pictureInPictureElement) await document.exitPictureInPicture();
        else if (video.requestPictureInPicture) await video.requestPictureInPicture();
      } catch (_) {
        showToast("Picture-in-Picture недоступен для этого видео", true);
      }
    });
    document.getElementById("btnPlayerFullscreen").addEventListener("click", () => {
      if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
      else stage.requestFullscreen?.().catch(() => {});
    });

    document.getElementById("btnPlayerPlaylist").addEventListener("click", () => {
      document.getElementById("playerPlaylistDrawer").classList.toggle("hidden");
    });
    document.getElementById("btnClosePlaylist").addEventListener("click", () => {
      document.getElementById("playerPlaylistDrawer").classList.add("hidden");
    });

    seekWrap.addEventListener("pointerdown", (e) => {
      watchState.seeking = true;
      seekToClientX(e.clientX, !watchState.transcodeMode);
    });
    window.addEventListener("pointermove", (e) => {
      if (watchState.seeking) seekToClientX(e.clientX, !watchState.transcodeMode);
    });
    window.addEventListener("pointerup", () => {
      if (watchState.seeking && watchState.transcodeMode && watchState.seekPreviewSec !== null) {
        const target = watchState.seekPreviewSec;
        watchState.seekPreviewSec = null;
        watchState.seeking = false;
        seekVirtualTo(target);
        return;
      }
      watchState.seeking = false;
      watchState.seekPreviewSec = null;
    });
    seekWrap.addEventListener("mousemove", (e) => {
      const dur = getVirtualDuration();
      if (dur <= 0) {
        seekTip.classList.add("hidden");
        return;
      }
      const rect = seekWrap.getBoundingClientRect();
      const ratio = Math.min(1, Math.max(0, (e.clientX - rect.left) / Math.max(1, rect.width)));
      seekTip.textContent = formatDuration(ratio * dur);
      seekTip.style.left = `${ratio * 100}%`;
      seekTip.classList.remove("hidden");
    });
    seekWrap.addEventListener("mouseleave", () => seekTip.classList.add("hidden"));

    document.addEventListener("keydown", (e) => {
      if (document.getElementById("watchPlayerBox").classList.contains("hidden")) return;
      const tag = (e.target && e.target.tagName) || "";
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      if (e.code === "Space" || e.code === "KeyK") {
        e.preventDefault();
        if (video.paused) video.play().catch(() => {}); else video.pause();
        showCenterFeedback(video.paused ? "Пауза" : "▶");
      } else if (e.code === "ArrowLeft") {
        e.preventDefault();
        seekVirtualTo(getVirtualTime() - 10);
        showCenterFeedback("-10с");
      } else if (e.code === "ArrowRight") {
        e.preventDefault();
        seekVirtualTo(getVirtualTime() + 10);
        showCenterFeedback("+10с");
      } else if (e.code === "ArrowUp") {
        e.preventDefault();
        video.volume = Math.min(1, video.volume + 0.08);
        volSlider.value = String(video.volume);
        syncVolIcons();
      } else if (e.code === "ArrowDown") {
        e.preventDefault();
        video.volume = Math.max(0, video.volume - 0.08);
        volSlider.value = String(video.volume);
        syncVolIcons();
      } else if (e.code === "KeyM") {
        video.muted = !video.muted;
        syncVolIcons();
      } else if (e.code === "KeyF") {
        document.getElementById("btnPlayerFullscreen").click();
      } else if (e.code === "Escape") {
        if (!document.getElementById("playerPlaylistDrawer").classList.contains("hidden")) {
          document.getElementById("playerPlaylistDrawer").classList.add("hidden");
        }
      }
    });
  })();

  // Watch Navigation & Toolbar Events
  document.getElementById("btnWatchSearch").addEventListener("click", () => {
    resetGridLayout();
    const q = document.getElementById("watchSearchInput").value.trim();
    searchWatchCatalog(q, watchState.category, 1, false);
  });
  document.getElementById("watchSearchInput").addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      resetGridLayout();
      searchWatchCatalog(e.target.value.trim(), watchState.category, 1, false);
    }
  });
  document.getElementById("watchCategoryBar").addEventListener("click", (e) => {
    const btn = e.target.closest(".watch-cat-btn");
    if (!btn) return;
    resetGridLayout();
    watchState.category = btn.dataset.cat || "home";
    if (watchState.category !== "discover") watchState.discoverParams = null;
    document.querySelectorAll(".watch-cat-btn").forEach((b) => b.classList.toggle("active", b === btn));
    if (watchState.category === "home") {
      document.getElementById("watchSearchInput").value = "";
      loadWatchHome();
    } else if (watchState.category === "local") {
      renderLocalVideoTorrents();
    } else if (watchState.category === "discover") {
      runDiscoverSearch(null, 1, false);
    } else if (watchState.category === "bookmarks") {
      renderBookmarksGrid(watchState.activeBookmarkTab);
    } else if (watchState.category === "calendar") {
      renderReleaseCalendar();
    } else {
      searchWatchCatalog(document.getElementById("watchSearchInput").value.trim(), watchState.category, 1, false);
    }
  });
  document.getElementById("btnDiscApply").addEventListener("click", () => runDiscoverSearch(null, 1, false));
  document.getElementById("watchBookmarksBar").addEventListener("click", (e) => {
    const btn = e.target.closest(".watch-bm-tab");
    if (btn) renderBookmarksGrid(btn.dataset.bm);
  });
  document.getElementById("watchStudioBar").addEventListener("click", (e) => {
    const chip = e.target.closest(".watch-studio-chip");
    if (!chip) return;
    const presets = {
      netflix: { media_type: "tv", network: "213", _label: "Netflix" },
      hbo: { media_type: "tv", network: "49", _label: "HBO" },
      apple: { media_type: "tv", network: "2552", _label: "Apple TV+" },
      disney: { media_type: "tv", network: "2739", _label: "Disney+" },
      pixar: { media_type: "movie", company: "3", _label: "Pixar" },
      a24: { media_type: "movie", company: "41077", _label: "A24" },
      marvel: { media_type: "movie", company: "420", _label: "Marvel Studios" },
      anime_new: { media_type: "tv", genre: "16", lang: "ja", sort: "first_air_date.desc", _label: "Аниме-онгоинги" },
    };
    const cfg = presets[chip.dataset.studio];
    if (cfg) {
      watchState.category = "trending";
      runDiscoverSearch(cfg, 1, false);
    }
  });
  document.getElementById("btnWatchLoadMore").addEventListener("click", () => {
    if (watchState.discoverParams && (watchState.category === "discover" || watchState.discoverParams._label)) {
      runDiscoverSearch(watchState.discoverParams, watchState.page + 1, true);
    } else {
      searchWatchCatalog(watchState.lastQuery, watchState.category, watchState.page + 1, true);
    }
  });
  document.getElementById("btnWatchTrailer").addEventListener("click", () => openTrailerModal(0));
  document.getElementById("btnCloseTrailer").addEventListener("click", closeTrailerModal);
  document.getElementById("btnDoneTrailer").addEventListener("click", closeTrailerModal);
  document.getElementById("btnTrailerOpenBrowser").addEventListener("click", () => {
    if (watchState.activeTrailerUrl) api("/api/system/open-url", "POST", { url: watchState.activeTrailerUrl });
  });
  document.querySelectorAll(".watch-bm-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      if (watchState.selectedItem) {
        toggleBookmark(watchState.selectedItem, btn.dataset.bm);
      }
    });
  });
  document.getElementById("btnWatchMarkEp").addEventListener("click", () => {
    const tid = watchState.selectedItem?.tmdb_id;
    if (!tid) return;
    const next = !isEpWatched(tid, watchState.season, watchState.episode);
    setEpWatched(tid, watchState.season, watchState.episode, next);
    const eSel = document.getElementById("watchEpisodeSelect");
    const opt = eSel.selectedOptions[0];
    if (opt) opt.textContent = next ? `✓ Серия ${watchState.episode}` : `Серия ${watchState.episode}`;
    updateMarkEpBtn();
  });
  document.getElementById("btnWatchPersonBack").addEventListener("click", () => {
    showWatchPane(watchState.personPrevMode === "detail" && watchState.selectedItem ? "detail" : "home");
  });
  document.getElementById("btnClearWatchHistory").addEventListener("click", () => {
    try { localStorage.removeItem(WATCH_HISTORY_KEY); } catch (_) {}
    renderContinueWatching();
  });
  document.getElementById("btnWatchFindEpisode").addEventListener("click", () => {
    watchState.season = Number(document.getElementById("watchSeasonSelect").value) || 1;
    watchState.episode = Number(document.getElementById("watchEpisodeSelect").value) || 1;
    updateMarkEpBtn();
    loadWatchSources();
  });
  document.getElementById("btnWatchBack").addEventListener("click", () => {
    if (watchState.category === "home" && !document.getElementById("watchSearchInput").value.trim()) {
      showWatchPane("home");
    } else {
      showWatchPane("grid");
    }
  });

  document.getElementById("btnExportProfile").addEventListener("click", async () => {
    const plRes = await api("/api/iptv/playlists");
    const payload = {
      version: 1,
      history: loadWatchHistory(),
      bookmarks: loadBookmarks(),
      watched_episodes: loadWatchedEps(),
      iptv_favs: window.AetherIptv ? window.AetherIptv.exportFavs() : [],
      iptv_playlists: (plRes && plRes.custom) || [],
    };
    const res = await api("/api/watch/profile/export", "POST", { data: payload });
    if (res.ok && res.path) showToast(`Профиль сохранён: ${res.path}`);
    else if (res.message) showToast(res.message, true);
  });

  document.getElementById("btnImportProfile").addEventListener("click", async () => {
    const res = await api("/api/watch/profile/import", "POST");
    if (!res.ok || !res.data) {
      if (res.message) showToast(res.message, true);
      return;
    }
    const d = res.data;
    try {
      if (Array.isArray(d.history)) localStorage.setItem(WATCH_HISTORY_KEY, JSON.stringify(d.history));
      if (d.bookmarks) saveBookmarks(d.bookmarks);
      if (d.watched_episodes) saveWatchedEps(d.watched_episodes);
      if (Array.isArray(d.iptv_favs) && window.AetherIptv) window.AetherIptv.importFavs(d.iptv_favs);
      if (Array.isArray(d.iptv_playlists)) {
        for (const pl of d.iptv_playlists) {
          await api("/api/iptv/playlists", "POST", pl);
        }
      }
      renderContinueWatching();
      showToast("Профиль успешно импортирован");
    } catch {
      showToast("Не удалось применить данные профиля", true);
    }
  });
  document.getElementById("btnWatchSettings").addEventListener("click", () => openSettingsModal(false));
  document.getElementById("btnWatchMagnet").addEventListener("click", async () => {
    const magnet = window.prompt("Вставьте magnet-ссылку для потокового просмотра:");
    if (magnet && magnet.trim()) {
      watchState.selectedItem = { title: "Поток", media_type: "movie", id: "magnet_direct" };
      await streamMagnetInPlayer(magnet.trim(), "Поток", "");
    }
  });
  document.querySelectorAll(".watch-src-tab").forEach((btn) => {
    btn.addEventListener("click", () => {
      watchState.activeSourceTab = btn.dataset.src;
      document.querySelectorAll(".watch-src-tab").forEach((b) => b.classList.toggle("active", b === btn));
      loadWatchSources();
    });
  });
  document.getElementById("watchFilterBar").addEventListener("click", (e) => {
    const btn = e.target.closest(".watch-flt-btn");
    if (!btn) return;
    watchState.torrentFilter = btn.dataset.tflt || "all";
    document.querySelectorAll(".watch-flt-btn").forEach((b) => b.classList.toggle("active", b === btn));
    renderFilteredTorrents();
  });
  document.getElementById("watchTorrentSort").addEventListener("change", (e) => {
    watchState.torrentSort = e.target.value || "default";
    renderFilteredTorrents();
  });

  const openExternalAction = async () => {
    if (!watchState.currentStreamUrl) return;
    const res = await api("/api/watch/play-external", "POST", { url: watchState.currentStreamUrl });
    if (res.ok) showToast("Поток передан во внешний плеер");
    else showToast(res.message || "Не удалось запустить внешний плеер", true);
  };
  const copyUrlAction = async () => {
    if (!watchState.currentStreamUrl) return;
    const full = watchState.currentStreamUrl.startsWith("/")
      ? `${window.location.origin}${watchState.currentStreamUrl}`
      : watchState.currentStreamUrl;
    await api("/api/system/copy", "POST", { text: full });
    showToast("Ссылка потока скопирована");
  };

  async function pollTorrServerStatus() {
    const ramBtn = document.getElementById("btnWatchRamToggle");
    const stEl = document.getElementById("settingsTorrServerStatus");
    const startBtn = document.getElementById("btnSettingsTorrServerStart");
    const stopBtn = document.getElementById("btnSettingsTorrServerStop");
    const res = await api("/api/watch/torrserver/status");
    const isRamMode = state.config && state.config.watch_stream_mode === "torrserver";

    if (res.downloading) {
      ramBtn.textContent = `⏳ RAM: ${res.progress_pct || 0}%`;
      ramBtn.classList.remove("ram-active");
      if (stEl) stEl.textContent = `Скачивание TorrServer: ${res.progress_pct || 0}%...`;
      scheduleTorrServerPoll();
      return res;
    }

    if (res.running && isRamMode) {
      ramBtn.textContent = "⚡ RAM: Вкл (TorrServer)";
      ramBtn.classList.add("ram-active");
    } else if (res.running) {
      ramBtn.textContent = "⚡ RAM: Готов";
      ramBtn.classList.remove("ram-active");
    } else {
      ramBtn.textContent = "⚡ RAM-режим";
      ramBtn.classList.remove("ram-active");
    }

    if (stEl) {
      if (res.message && !res.running) {
        stEl.textContent = `Ошибка: ${res.message}`;
      } else if (res.running) {
        stEl.textContent = `TorrServer запущен (${res.url}) · режим RAM без записи на диск`;
      } else if (res.installed) {
        stEl.textContent = "TorrServer установлен, остановлен";
      } else {
        stEl.textContent = "TorrServer не установлен (скачается автоматически при включении ~61 МБ)";
      }
    }
    if (startBtn && stopBtn) {
      startBtn.classList.toggle("hidden", !!res.running);
      stopBtn.classList.toggle("hidden", !res.running);
    }
    return res;
  }

  function scheduleTorrServerPoll() {
    if (watchState.torrserverPollTimer) clearTimeout(watchState.torrserverPollTimer);
    watchState.torrserverPollTimer = setTimeout(async () => {
      const st = await pollTorrServerStatus();
      if (st && st.running) {
        await refreshState();
        showToast("TorrServer запущен в RAM-режиме (0 Б на диске)");
      } else if (st && !st.message) {
        scheduleTorrServerPoll();
      }
    }, 900);
  }

  async function startTorrServerRamMode() {
    showToast("Запуск TorrServer в RAM-режиме...");
    await api("/api/watch/torrserver/start", "POST");
    scheduleTorrServerPoll();
  }

  async function stopTorrServerRamMode() {
    await api("/api/watch/torrserver/stop", "POST");
    await refreshState();
    await pollTorrServerStatus();
    showToast("TorrServer остановлен, включён встроенный режим");
  }

  document.getElementById("btnWatchRamToggle").addEventListener("click", async () => {
    const st = await pollTorrServerStatus();
    const isRamMode = state.config && state.config.watch_stream_mode === "torrserver";
    if (st.running && isRamMode) {
      const saved = await api("/api/config", "POST", { watch_stream_mode: "builtin" });
      if (saved.ok) state.config = saved.config;
      await pollTorrServerStatus();
      showToast("Переключено на встроенный режим (с автоочисткой)");
    } else if (st.running) {
      const saved = await api("/api/config", "POST", { watch_stream_mode: "torrserver", torrserver_url: st.url });
      if (saved.ok) state.config = saved.config;
      await pollTorrServerStatus();
      showToast("Включён RAM-режим TorrServer");
    } else {
      await startTorrServerRamMode();
    }
  });
  document.getElementById("btnSettingsTorrServerStart").addEventListener("click", startTorrServerRamMode);
  document.getElementById("btnSettingsTorrServerStop").addEventListener("click", stopTorrServerRamMode);
  document.getElementById("btnPlayerKeepTemp").addEventListener("click", () => {
    cleanupActiveTempStream(true);
    showToast("Торрент сохранён на диске и не будет удалён");
  });

  document.getElementById("btnWatchClosePlayer").addEventListener("click", closeWatchPlayer);
  document.getElementById("btnPlayerErrorNextCh").addEventListener("click", () => {
    document.getElementById("btnPlayerNext").click();
  });
  document.getElementById("btnPlayerErrorRetry").addEventListener("click", () => {
    const cur = watchState.playlist[watchState.playlistIndex];
    if (cur) {
      playStreamUrl(cur.stream_url, cur.name || watchState.currentTitle, !!cur.is_hls, 0);
    } else if (watchState.currentStreamUrl) {
      playStreamUrl(watchState.currentStreamUrl, watchState.currentTitle, watchState.currentIsHls, 0);
    }
  });
  document.getElementById("btnPlayerInstallEngine").addEventListener("click", installBuiltinMediaEngine);
  document.getElementById("btnWatchExternal").addEventListener("click", openExternalAction);
  document.getElementById("btnPlayerErrorExternal").addEventListener("click", openExternalAction);
  document.getElementById("btnWatchCopyUrl").addEventListener("click", copyUrlAction);
  document.getElementById("btnPlayerErrorCopy").addEventListener("click", copyUrlAction);

  window.AetherWatch = {
    showToast,
    escHtml,
    playIptvPlaylist: (entries, idx) => {
      watchState.activeTorrentId = null;
      cleanupActiveTempStream(false);
      document.getElementById("playerDrawerTitle").textContent = "Телеканалы";
      setPlayerPlaylist(entries, idx, "", true);
    },
  };

  pollTorrServerStatus();
  pollLoop();
})();
