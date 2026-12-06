(() => {
  const CHART_COLORS = [
    "#38bdf8", "#34d399", "#a78bfa", "#f472b6",
    "#fbbf24", "#60a5fa", "#fb923c", "#2dd4bf"
  ];
  const SPEED_WINDOW_MS = 18000;
  const ENGINE_SAMPLE_MS = 100;

  const PALETTE_PRESETS = {
    cosmic: { dl: ["#a855f7", "#3b82f6", "#22d3ee"], seed: ["#10b981", "#34d399"] },
    warm:   { dl: ["#fb7185", "#a855f7", "#38bdf8"], seed: ["#f59e0b", "#fb7185"] },
    cool:   { dl: ["#3b82f6", "#22d3ee", "#34d399"], seed: ["#2dd4bf", "#38bdf8"] },
    festive:{ dl: ["#ef4444", "#f59e0b", "#10b981"], seed: ["#fbbf24", "#34d399"] },
  };

  const BRAND_SVGS = {
    new_year: `<svg viewBox="0 0 24 24" fill="none"><path d="M12 2.5V21.5M3.8 7.2L20.2 16.8M20.2 7.2L3.8 16.8" stroke="currentColor" stroke-width="1.65" stroke-linecap="round"/><circle cx="12" cy="12" r="2.6" fill="currentColor"/></svg>`,
    flat_nord: `<svg viewBox="0 0 24 24" fill="none"><polygon points="12,3 21,12 12,21 3,12" stroke="currentColor" stroke-width="1.7" fill="none"/><polygon points="12,8 16,12 12,16 8,12" fill="currentColor"/></svg>`,
    flat_solaris: `<svg viewBox="0 0 24 24" fill="none"><circle cx="12" cy="12" r="7.5" stroke="currentColor" stroke-width="1.7"/><circle cx="12" cy="12" r="3.4" fill="currentColor"/></svg>`,
    default: `<svg viewBox="0 0 24 24" fill="none"><ellipse cx="12" cy="12" rx="9" ry="4.2" transform="rotate(-28 12 12)" stroke="currentColor" stroke-width="1.6"/><ellipse cx="12" cy="12" rx="7.2" ry="4.5" transform="rotate(34 12 12)" stroke="currentColor" stroke-opacity="0.55" stroke-width="1.3"/><circle cx="12" cy="12" r="2.4" fill="currentColor"/></svg>`,
  };

  const state = {
    snapshot: null,
    config: null,
    appMeta: null,
    filter: "all",
    search: "",
    selectedId: null,
    activeTab: "speed",
    peerMode: "hub",
    showDown: true,
    showUp: true,
    deleteTarget: null,
    sankeyHitboxes: [],
    sankeyHoverIdx: -1,
    latestUpdateUrl: null,
    snowParticles: [],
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
        if (Number.isFinite(r) && Number.isFinite(g) && Number.isFinite(b)) {
          res = [r, g, b];
        }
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
    const r = Math.round(a[0] + (b[0] - a[0]) * u);
    const g = Math.round(a[1] + (b[1] - a[1]) * u);
    const bl = Math.round(a[2] + (b[2] - a[2]) * u);
    return `rgb(${r}, ${g}, ${bl})`;
  }

  function getActivePalette(cfg = state.config) {
    const key = cfg?.progress_palette || "cosmic";
    if (key === "custom" && cfg) {
      return {
        dl: [cfg.custom_dl_start || "#a855f7", cfg.custom_dl_mid || "#3b82f6", cfg.custom_dl_end || "#22d3ee"],
        seed: [cfg.custom_seed_start || "#10b981", cfg.custom_seed_end || "#34d399"],
      };
    }
    return PALETTE_PRESETS[key] || PALETTE_PRESETS.cosmic;
  }

  function computeProgressVisual(pct, status) {
    const pal = getActivePalette();
    if (status === "paused") {
      return {
        bg: "var(--text-secondary)",
        glow: "var(--text-secondary)",
      };
    }
    if (status === "initializing") {
      return {
        bg: "var(--warning)",
        glow: "var(--warning)",
      };
    }
    if (status === "error") {
      return {
        bg: "var(--danger)",
        glow: "var(--danger)",
      };
    }
    if (status === "seeding" || pct >= 99.95) {
      const [s0, s1] = pal.seed;
      return {
        bg: `linear-gradient(90deg, ${s0}, ${s1})`,
        glow: s1,
      };
    }
    const [c0, c1, c2] = pal.dl;
    const f = Math.max(0, Math.min(1, pct / 100));
    if (f <= 0.5) {
      const tip = lerpHexColor(c0, c1, f * 2);
      return {
        bg: `linear-gradient(90deg, ${c0}, ${tip})`,
        glow: tip,
      };
    }
    const tip = lerpHexColor(c1, c2, (f - 0.5) * 2);
    return {
      bg: `linear-gradient(90deg, ${c0}, ${c1}, ${tip})`,
      glow: tip,
    };
  }

  function fmtBytes(bytes) {
    if (!bytes || bytes <= 0) return "0 Б";
    const units = ["Б", "КБ", "МБ", "ГБ", "ТБ"];
    let val = Number(bytes);
    let i = 0;
    while (val >= 1024 && i < units.length - 1) {
      val /= 1024;
      i++;
    }
    const fixed = i === 0 ? 0 : i >= 3 ? 2 : 1;
    return `${val.toFixed(fixed)} ${units[i]}`;
  }

  function fmtSpeed(bps) {
    return `${fmtBytes(bps)}/с`;
  }

  function formatLimitSummary(snap) {
    if (!snap) return "Без лимита";
    const dl = snap.download_limit_bps || 0;
    const ul = snap.upload_limit_bps || 0;
    if (dl === 0 && ul === 0) return "Без лимита";
    const dlStr = dl > 0 ? `↓${fmtSpeed(dl)}` : "↓∞";
    const ulStr = ul > 0 ? `↑${fmtSpeed(ul)}` : "↑∞";
    return `${dlStr} ${ulStr}`;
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
      maxBtn.title = max ? "Восстановить" : "Развернуть";
      maxBtn.innerHTML = max
        ? `<svg viewBox="0 0 12 12"><rect x="3.5" y="1.8" width="6.5" height="6.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.25"/><rect x="1.8" y="3.5" width="6.5" height="6.5" rx="1" fill="var(--bg-sidebar)" stroke="currentColor" stroke-width="1.25"/></svg>`
        : `<svg viewBox="0 0 12 12"><rect x="2.2" y="2.2" width="7.6" height="7.6" rx="1.2" fill="none" stroke="currentColor" stroke-width="1.35"/></svg>`;
    }
  };

  // Native window drag across entire titlebar
  const titlebar = document.getElementById("titlebar");
  titlebar.addEventListener("mousedown", (e) => {
    if (e.button !== 0) return;
    if (e.target.closest("button, input, select, a, label, .no-drag")) return;
    e.preventDefault();
    if (e.detail === 2) {
      postIpc("toggle_maximize");
    } else {
      postIpc("drag");
    }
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

  // Topbar & Empty state actions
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
      showToast(res.error || "В буфере обмена нет magnet-ссылки", true);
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
      errEl.textContent = res.error || "Некорректная ссылка в буфере";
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
      errEl.textContent = res.message || "Ошибка добавления";
      errEl.classList.remove("hidden");
    }
  });

  document.getElementById("magnetInput").addEventListener("keydown", (e) => {
    if (e.key === "Enter") document.getElementById("btnSubmitMagnet").click();
  });

  // Search & Filter Navigation
  document.getElementById("searchInput").addEventListener("input", (e) => {
    state.search = e.target.value.trim().toLowerCase();
    renderAll();
  });

  document.getElementById("filterNav").addEventListener("click", (e) => {
    const btn = e.target.closest(".nav-item");
    if (!btn) return;
    state.filter = btn.dataset.filter;
    document.querySelectorAll(".nav-item").forEach((n) => n.classList.toggle("active", n === btn));
    renderAll();
  });

  // Folder controls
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
        showToast(`Папка загрузки: ${res.path}`);
      }
    }
  });

  // Theme, Glass & Visualizer Sync
  function applyCssTheme(cfg) {
    if (!cfg) return;
    const theme = cfg.theme || "aether_dark";
    document.documentElement.dataset.theme = theme;
    const alpha = cfg.glass_effect ? (cfg.glass_opacity || 0.82) : 1.0;
    const sideAlpha = cfg.glass_effect ? Math.max(0.42, (cfg.glass_opacity || 0.82) - 0.05) : 1.0;
    document.documentElement.style.setProperty("--glass-alpha", alpha.toFixed(2));
    document.documentElement.style.setProperty("--glass-side", sideAlpha.toFixed(2));

    document.getElementById("toggleGlass").checked = !!cfg.glass_effect;
    document.getElementById("sliderOpacity").value = Math.round((cfg.glass_opacity || 0.82) * 100);
    document.getElementById("opacityRow").classList.toggle("hidden", !cfg.glass_effect);
    document.getElementById("sidebarThemeSelect").value = theme;

    const emblem = document.getElementById("brandEmblem");
    emblem.innerHTML = BRAND_SVGS[theme] || BRAND_SVGS.default;

    // Ambient snowfall on New Year theme
    const amb = document.getElementById("ambientCanvas");
    amb.classList.toggle("hidden", theme !== "new_year");
    if (theme === "new_year" && state.snowParticles.length === 0) {
      state.snowParticles = Array.from({ length: 42 }, () => ({
        x: Math.random(),
        y: Math.random(),
        r: 1.0 + Math.random() * 2.0,
        v: 0.025 + Math.random() * 0.045,
        drift: (Math.random() - 0.5) * 0.02,
        a: 0.25 + Math.random() * 0.5,
      }));
    }

    // Gaming pill state
    const isGaming = cfg.speed_profile === "gaming";
    document.getElementById("btnGamingMode").classList.toggle("active", isGaming);

    // Sync visualizer pills
    const viz = cfg.chart_style || "strings";
    document.querySelectorAll(".viz-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.viz === viz);
    });
  }

  document.getElementById("sidebarThemeSelect").addEventListener("change", async (e) => {
    const res = await api("/api/config", "POST", { theme: e.target.value });
    if (res.ok) {
      state.config = res.config;
      applyCssTheme(state.config);
    }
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

  // 1-click Gaming Mode toggle in Titlebar
  document.getElementById("btnGamingMode").addEventListener("click", async () => {
    if (!state.config) return;
    const nextProfile = state.config.speed_profile === "gaming" ? "unlimited" : "gaming";
    const res = await api("/api/config", "POST", { speed_profile: nextProfile });
    if (res.ok) {
      state.config = res.config;
      applyCssTheme(state.config);
      showToast(
        nextProfile === "gaming"
          ? `Игровой режим включён (↓ ${state.config.gaming_download_kbps} КБ/с · ↑ ${state.config.gaming_upload_kbps} КБ/с)`
          : "Игровой режим выключен — сняты лимиты скорости"
      );
      refreshState();
    }
  });

  // Visualizer switcher pills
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

  // Settings Modal helpers & live preview
  function updateSettingsPalettePreview() {
    const key = document.getElementById("setProgressPalette").value;
    document.getElementById("customPaletteRow").classList.toggle("hidden", key !== "custom");
    const pal = key === "custom"
      ? {
          dl: [
            document.getElementById("setColDlStart").value,
            document.getElementById("setColDlMid").value,
            document.getElementById("setColDlEnd").value,
          ],
          seed: [
            document.getElementById("setColSeedStart").value,
            document.getElementById("setColSeedEnd").value,
          ],
        }
      : (PALETTE_PRESETS[key] || PALETTE_PRESETS.cosmic);
    document.getElementById("previewDlBar").style.background = `linear-gradient(90deg, ${pal.dl[0]}, ${pal.dl[1]}, ${pal.dl[2]})`;
    document.getElementById("previewSeedBar").style.background = `linear-gradient(90deg, ${pal.seed[0]}, ${pal.seed[1]})`;
  }

  function openSettingsModal(scrollToSpeed = false) {
    const cfg = state.config;
    if (!cfg) return;
    document.getElementById("setDownloadDir").value = cfg.download_dir;
    document.getElementById("setTheme").value = cfg.theme || "aether_dark";
    document.getElementById("setGlassEffect").checked = !!cfg.glass_effect;
    const pct = Math.round((cfg.glass_opacity || 0.82) * 100);
    document.getElementById("setOpacity").value = pct;
    document.getElementById("setOpacityVal").textContent = `${pct}%`;
    document.getElementById("setCloseToTray").checked = !!cfg.close_to_tray;
    document.getElementById("setShowMiniWidget").checked = cfg.show_mini_widget !== false;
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
      theme: document.getElementById("setTheme").value,
      glass_effect: document.getElementById("setGlassEffect").checked,
      glass_opacity: Number(document.getElementById("setOpacity").value) / 100,
      close_to_tray: document.getElementById("setCloseToTray").checked,
      show_mini_widget: document.getElementById("setShowMiniWidget").checked,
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
      listen_port
    };

    const res = await api("/api/config", "POST", payload);
    if (res.ok) {
      state.config = res.config;
      applyCssTheme(state.config);
      document.getElementById("modalSettings").classList.add("hidden");
      showToast("Настройки сохранены и применены");
      refreshState();
    } else {
      showToast(res.message || "Ошибка сохранения настроек", true);
    }
  });

  // About & Updates Modal
  document.getElementById("btnOpenAbout").addEventListener("click", () => {
    const meta = state.appMeta;
    if (meta) {
      document.getElementById("aboutVersion").textContent = `Версия ${meta.version} • Windows x64`;
      document.getElementById("aboutEngine").textContent = meta.engine;
      document.getElementById("aboutUi").textContent = meta.ui_stack;
      document.getElementById("aboutProtocols").innerHTML = meta.protocols
        .map((p) => `<span class="proto-chip">${escHtml(p)}</span>`)
        .join("");
    }
    document.getElementById("updateStatus").classList.add("hidden");
    document.getElementById("updateDownloadBtn").classList.add("hidden");
    document.getElementById("modalAbout").classList.remove("hidden");
  });

  document.getElementById("btnOpenGitHub").addEventListener("click", () => {
    api("/api/system/open-url", "POST", {
      url: state.appMeta?.repo_url || "https://github.com/iDominiqe/aether-torrent"
    });
  });

  document.getElementById("btnCheckUpdates").addEventListener("click", async () => {
    const btn = document.getElementById("btnCheckUpdates");
    const statusEl = document.getElementById("updateStatus");
    const linkEl = document.getElementById("updateDownloadBtn");
    btn.disabled = true;
    btn.textContent = "Проверяем...";
    statusEl.classList.add("hidden");
    linkEl.classList.add("hidden");

    try {
      const res = await api("/api/updates/check");
      statusEl.textContent = res.message;
      statusEl.style.color = res.is_error
        ? "var(--danger)"
        : res.update_available
          ? "var(--accent)"
          : "var(--success)";
      statusEl.classList.remove("hidden");

      if (res.update_available) {
        state.latestUpdateUrl = res.installer_url || res.release_url;
        linkEl.textContent = res.installer_url
          ? `Скачать установщик v${res.latest_version}`
          : `Открыть релиз v${res.latest_version} на GitHub`;
        linkEl.classList.remove("hidden");
      }
    } catch {
      statusEl.textContent = "Ошибка при проверке обновлений";
      statusEl.style.color = "var(--danger)";
      statusEl.classList.remove("hidden");
    } finally {
      btn.disabled = false;
      btn.textContent = "Проверить обновления";
    }
  });

  document.getElementById("updateDownloadBtn").addEventListener("click", (e) => {
    e.preventDefault();
    if (state.latestUpdateUrl) {
      api("/api/system/open-url", "POST", { url: state.latestUpdateUrl });
    }
  });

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
    document.getElementById("deletePrompt").textContent = `Удалить «${torrent.name}» из списка загрузок?`;
    document.getElementById("deleteWithFiles").checked = forceFilesChecked;
    document.getElementById("deleteWarn").classList.toggle("hidden", !forceFilesChecked);
    document.getElementById("modalDelete").classList.remove("hidden");
  }

  // Modal close buttons & keyboard shortcuts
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
      if (tag !== "INPUT" && tag !== "TEXTAREA") {
        pasteAndOpenMagnet();
      }
    }
  });

  // Deck tabs, collapse & splitter resize
  const deck = document.getElementById("inspectorDeck");
  document.getElementById("btnCollapseDeck").addEventListener("click", () => {
    const collapsed = deck.classList.toggle("collapsed");
    document.getElementById("btnCollapseDeck").textContent = collapsed ? "▲" : "▼";
  });

  document.getElementById("btnResetScope").addEventListener("click", () => {
    state.selectedId = null;
    if (state.activeTab === "files" || state.activeTab === "info") {
      switchTab("speed");
    }
    renderAll();
  });

  function switchTab(tabName) {
    state.activeTab = tabName;
    deck.classList.remove("collapsed");
    document.getElementById("btnCollapseDeck").textContent = "▼";
    document.querySelectorAll(".tab-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.tab === tabName);
    });
    const map = { speed: "tabSpeed", peers: "tabPeers", files: "tabFiles", info: "tabInfo" };
    document.querySelectorAll(".tab-pane").forEach((p) => {
      p.classList.toggle("active", p.id === map[tabName]);
    });
  }

  document.querySelectorAll(".tab-btn").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.dataset.tab));
  });

  // Splitter dragging
  const splitter = document.getElementById("deckSplitter");
  let splitting = false;
  splitter.addEventListener("mousedown", (e) => {
    if (e.button === 0) {
      e.preventDefault();
      splitting = true;
    }
  });
  window.addEventListener("mousemove", (e) => {
    if (!splitting) return;
    const h = Math.max(175, Math.min(window.innerHeight - 190, window.innerHeight - e.clientY - 2));
    deck.classList.remove("collapsed");
    deck.style.height = `${h}px`;
  });
  window.addEventListener("mouseup", () => { splitting = false; });

  // Speed curve & peer mode buttons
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

  // Files select/clear all
  document.getElementById("btnFilesSelectAll").addEventListener("click", () => {
    const t = getSelectedTorrent();
    if (!t) return;
    api(`/api/torrent/${t.id}/files`, "POST", {
      included_indices: t.files.map((f) => f.index)
    }).then(refreshState);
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
      btn.addEventListener("click", () => {
        hideContextMenu();
        item.action();
      });
      ctxMenu.appendChild(btn);
    });
    ctxMenu.classList.remove("hidden");
    const rect = ctxMenu.getBoundingClientRect();
    const left = Math.min(x, window.innerWidth - rect.width - 8);
    const top = Math.min(y, window.innerHeight - rect.height - 8);
    ctxMenu.style.left = `${Math.max(8, left)}px`;
    ctxMenu.style.top = `${Math.max(8, top)}px`;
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
    if (t.status === "seeding") return upBps >= 8 ? `↑ ${fmtSpeed(upBps)}` : "↑ 0 Б/с";
    if (downBps >= 8) return `↓ ${fmtSpeed(downBps)}`;
    if (upBps >= 8) return `↑ ${fmtSpeed(upBps)}`;
    return "0 Б/с";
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
      smooth.downloadedBytes = selected
        ? selected.progress_bytes
        : snap.torrents.reduce((s, t) => s + t.progress_bytes, 0);
      smooth.uploadedBytes = selected
        ? selected.uploaded_bytes
        : snap.torrents.reduce((s, t) => s + t.uploaded_bytes, 0);
      const peak = Math.max(
        64 * 1024,
        ...history.map((p) => Math.max(state.showDown ? p.down_bps : 0, state.showUp ? p.up_bps : 0))
      );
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

    const actionBtn = e.target.closest(".row-action-btn");
    if (actionBtn) {
      e.stopPropagation();
      const isStopped = t.status === "paused" || t.status === "error";
      api(`/api/torrent/${t.id}/${isStopped ? "resume" : "pause"}`, "POST").then(refreshState);
      return;
    }

    state.selectedId = state.selectedId === id ? null : id;
    if (state.selectedId === null && (state.activeTab === "files" || state.activeTab === "info")) {
      switchTab("speed");
    }
    renderAll();
  });

  listEl.addEventListener("dblclick", (e) => {
    if (e.target.closest(".row-action-btn")) return;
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
    openContextMenu(e.clientX, e.clientY, [
      {
        label: isStopped ? "▶  Возобновить загрузку" : "⏸  Приостановить загрузку",
        action: () => api(`/api/torrent/${t.id}/${isStopped ? "resume" : "pause"}`, "POST").then(refreshState)
      },
      "sep",
      {
        label: "📄  Открыть файл / папку",
        action: () => api("/api/system/open-file", "POST", { path: targetPath })
          .then((r) => { if (!r.ok && r.message) showToast(r.message, true); })
      },
      {
        label: "📂  Показать в Проводнике",
        action: () => api("/api/system/reveal", "POST", { path: targetPath })
          .then((r) => { if (!r.ok && r.message) showToast(r.message, true); })
      },
      "sep",
      {
        label: "🌍  Страны и IP пиров",
        action: () => { state.selectedId = t.id; switchTab("peers"); renderAll(); }
      },
      {
        label: "📁  Файлы торрента",
        action: () => { state.selectedId = t.id; switchTab("files"); renderAll(); }
      },
      {
        label: "📋  Копировать Magnet-ссылку",
        action: () => api("/api/system/copy", "POST", { text: `magnet:?xt=urn:btih:${t.info_hash}` })
          .then(() => showToast("Magnet-ссылка скопирована"))
      },
      {
        label: "📋  Копировать InfoHash",
        action: () => api("/api/system/copy", "POST", { text: t.info_hash })
          .then(() => showToast("InfoHash скопирован"))
      },
      "sep",
      { label: "🗑  Удалить из списка", action: () => requestDelete(t, false) },
      { label: "✕  Удалить вместе с файлами...", danger: true, action: () => requestDelete(t, true) }
    ]);
  });

  // Delegated listeners for Peer List
  const peerListEl = document.getElementById("peerList");
  peerListEl.addEventListener("contextmenu", (e) => {
    const card = e.target.closest(".peer-card");
    if (!card) return;
    e.preventDefault();
    const addr = card.dataset.addr;
    const ip = card.dataset.ip;
    openContextMenu(e.clientX, e.clientY, [
      {
        label: "📋  Копировать IP:Порт",
        action: () => api("/api/system/copy", "POST", { text: addr }).then(() => showToast("Адрес пира скопирован"))
      },
      {
        label: "📋  Копировать IP",
        action: () => api("/api/system/copy", "POST", { text: ip }).then(() => showToast("IP пира скопирован"))
      }
    ]);
  });

  // Delegated listeners for Files List
  const filesListEl = document.getElementById("filesList");
  filesListEl.addEventListener("change", (e) => {
    const cb = e.target;
    if (!cb || cb.type !== "checkbox") return;
    const row = cb.closest(".file-row");
    if (!row) return;
    const tid = Number(row.dataset.torrentId);
    const fidx = Number(row.dataset.fileIndex);
    const torrent = getTorrentById(tid);
    if (!torrent) return;
    const next = torrent.files
      .filter((item) => (item.index === fidx ? cb.checked : item.included))
      .map((item) => item.index);
    api(`/api/torrent/${torrent.id}/files`, "POST", { included_indices: next }).then(refreshState);
  });

  filesListEl.addEventListener("dblclick", (e) => {
    if (e.target.tagName === "INPUT") return;
    const row = e.target.closest(".file-row");
    if (!row) return;
    api("/api/system/open-file", "POST", { path: row.dataset.fullPath })
      .then((r) => { if (!r.ok && r.message) showToast(r.message, true); });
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

    openContextMenu(e.clientX, e.clientY, [
      {
        label: "📄  Открыть файл",
        action: () => api("/api/system/open-file", "POST", { path: fullPath })
          .then((r) => { if (!r.ok && r.message) showToast(r.message, true); })
      },
      {
        label: "📂  Показать в Проводнике",
        action: () => api("/api/system/reveal", "POST", { path: fullPath })
          .then((r) => { if (!r.ok && r.message) showToast(r.message, true); })
      },
      "sep",
      {
        label: file.included ? "✕  Исключить из загрузки" : "✓  Включить в загрузку",
        action: () => {
          const next = torrent.files
            .filter((item) => (item.index === fidx ? !file.included : item.included))
            .map((item) => item.index);
          api(`/api/torrent/${torrent.id}/files`, "POST", { included_indices: next }).then(refreshState);
        }
      },
      {
        label: "📋  Копировать путь",
        action: () => api("/api/system/copy", "POST", { text: fullPath }).then(() => showToast("Путь скопирован"))
      }
    ]);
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

    const actionBtn = document.createElement("button");
    actionBtn.className = "row-action-btn";

    row.append(cellName, progCell, speedCell, sizeCell, etaCell, seedsPeersCell, actionBtn);

    const pct = Math.max(0, Math.min(100, (t.progress_fraction || 0) * 100));
    smooth.torrents.set(t.id, {
      pct,
      downBps: t.download_speed_bps || 0,
      upBps: t.upload_speed_bps || 0,
    });

    return {
      row,
      cellName,
      glyph,
      title,
      track,
      fill,
      pctText,
      speedCell,
      sizeCell,
      etaCell,
      seedsPeersCell,
      actionBtn,
    };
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
      setText(
        document.getElementById("emptyTitle"),
        snap.ready ? "Эфир чист — нет загрузок" : "Запуск BitTorrent-сессии..."
      );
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

      const vis = getStatusGlyph(t);
      setText(refs.glyph, vis.glyph);
      refs.glyph.style.color = vis.color;
      setText(refs.title, t.name);
      refs.cellName.title = t.name;

      const sizeStr = t.total_bytes > 0 ? fmtBytes(t.total_bytes) : "—";
      const etaStr = t.error_message ? "Ошибка" : t.eta_label;
      setText(refs.sizeCell, sizeStr);
      refs.etaCell.className = `num ${t.error_message ? "cell-error" : "cell-muted"}`;
      setText(refs.etaCell, etaStr);
      setText(refs.seedsPeersCell, `${t.peers_seeders} / ${t.peers_live}`);

      setText(refs.actionBtn, isStopped ? "▶" : "⏸");
      refs.actionBtn.title = isStopped ? "Возобновить" : "Пауза";

      const targetChild = listEl.children[idx];
      if (targetChild !== refs.row) {
        listEl.insertBefore(refs.row, targetChild || null);
      }
    });

    for (const [id, refs] of domCache.torrents.entries()) {
      if (!visibleIds.has(id) && refs.row.parentElement === listEl) {
        refs.row.remove();
      }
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
      `Подключено: ${peers.length}  •  Стран: ${countries.length}`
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
      refs.card.title = `${p.addr}\nКлиент: ${p.client_name || "-"}\nПолучено: ${fmtBytes(p.fetched_bytes)} · Отдано: ${fmtBytes(p.uploaded_bytes)}\n(ПКМ — скопировать адрес)`;
      setText(refs.badge, p.country_code);
      refs.badge.style.color = color;
      refs.badge.style.background = colorWithAlpha(color, 0.14);
      refs.badge.style.borderColor = colorWithAlpha(color, 0.4);

      setText(refs.ipSpan, p.ip);
      setText(refs.protoSpan, p.protocol || "");
      refs.protoSpan.style.display = p.protocol ? "" : "none";
      setText(refs.sub, sub);
      refs.fill.style.background = color;

      const targetChild = peerListEl.children[idx];
      if (targetChild !== refs.card) {
        peerListEl.insertBefore(refs.card, targetChild || null);
      }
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
    setText(
      document.getElementById("filesSummary"),
      `Выбрано: ${selectedCount} из ${torrent.files.length}  (ПКМ по файлу — открыть или показать в папке)`
    );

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
        empty.textContent = "Ожидание получения списка файлов от пиров...";
        filesListEl.appendChild(empty);
      }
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

      if (document.activeElement !== refs.cb && refs.cb.checked !== !!f.included) {
        refs.cb.checked = !!f.included;
      }

      setText(refs.nameEl, f.name);
      refs.nameEl.title = f.name;
      setText(refs.sizeEl, fmtBytes(f.length));
      setStyleWidth(refs.fill, pct);
      const pvis = computeProgressVisual(pct, pct >= 99.95 ? "seeding" : "downloading");
      if (refs.fill.style.background !== pvis.bg) refs.fill.style.background = pvis.bg;
      setText(refs.pctEl, `${pct.toFixed(0)}%`);

      const targetChild = filesListEl.children[idx];
      if (targetChild !== refs.row) {
        filesListEl.insertBefore(refs.row, targetChild || null);
      }
    });

    for (const [key, refs] of domCache.files.entries()) {
      if (!keepKeys.has(key)) {
        refs.row.remove();
        domCache.files.delete(key);
      }
    }
  }

  function ensureInfoGridBuilt() {
    if (domCache.infoBuilt && domCache.infoRefs) return domCache.infoRefs;
    const grid = document.getElementById("infoGrid");
    const protoList = (state.appMeta?.protocols || [])
      .map((p) => `<span class="proto-chip">${escHtml(p)}</span>`)
      .join("");
    grid.innerHTML = `
      <div class="info-key">Статус</div><div id="infoStatusVal" class="info-val"></div>
      <div class="info-key">Папка сохранения</div>
      <div class="info-val">
        <span id="infoFolderVal"></span>
        <button id="infoOpenDirBtn" class="mini-ghost">Открыть</button>
      </div>
      <div class="info-key">InfoHash</div>
      <div class="info-val">
        <code id="infoHashVal"></code>
        <button id="infoCopyHashBtn" class="mini-ghost">Копировать</button>
        <button id="infoCopyMagnetBtn" class="mini-ghost">Magnet</button>
      </div>
      <div class="info-key">Скачано / Отдано</div><div id="infoBytesVal" class="info-val"></div>
      <div class="info-key">Частей / Пиров</div><div id="infoPiecesVal" class="info-val"></div>
      <div class="info-key">Протоколы</div><div class="info-val"><div id="infoProtoPills" class="protocol-pills">${protoList}</div></div>
      <div id="infoErrKey" class="info-key hidden" style="color:var(--danger)">Ошибка</div>
      <div id="infoErrVal" class="info-val hidden" style="color:var(--danger)"></div>
    `;

    document.getElementById("infoOpenDirBtn").addEventListener("click", () => {
      const t = getSelectedTorrent();
      if (t) api("/api/system/open-folder", "POST", { path: t.output_folder });
    });
    document.getElementById("infoCopyHashBtn").addEventListener("click", () => {
      const t = getSelectedTorrent();
      if (t) api("/api/system/copy", "POST", { text: t.info_hash }).then(() => showToast("InfoHash скопирован"));
    });
    document.getElementById("infoCopyMagnetBtn").addEventListener("click", () => {
      const t = getSelectedTorrent();
      if (t) api("/api/system/copy", "POST", { text: `magnet:?xt=urn:btih:${t.info_hash}` }).then(() => showToast("Magnet-ссылка скопирована"));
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
    setText(refs.status, t.status_label);
    setText(refs.folder, t.output_folder);
    setText(refs.hash, t.info_hash);
    setText(refs.bytes, `${fmtBytes(t.progress_bytes)} / ${fmtBytes(t.uploaded_bytes)}`);
    setText(refs.pieces, `${t.total_pieces} частей • ${t.peers_live} подкл. / ${t.peers_seeders} сидов / ${t.peers_seen} всего`);
    if (refs.protos && !refs.protos.children.length && state.appMeta?.protocols) {
      refs.protos.innerHTML = state.appMeta.protocols.map((p) => `<span class="proto-chip">${escHtml(p)}</span>`).join("");
    }
    const hasErr = !!t.error_message;
    refs.errKey.classList.toggle("hidden", !hasErr);
    refs.errVal.classList.toggle("hidden", !hasErr);
    if (hasErr) setText(refs.errVal, t.error_message);
  }

  function renderStaticKpis(snap, selected) {
    const seeds = selected
      ? selected.peers_seeders
      : snap.torrents.reduce((s, t) => s + t.peers_seeders, 0);
    const peers = selected
      ? selected.peers_live
      : snap.torrents.reduce((s, t) => s + t.peers_live, 0);
    const countries = selected ? selected.countries.length : snap.all_countries.length;

    setText(document.getElementById("kpiSeeds"), String(seeds));
    setText(document.getElementById("kpiPeersCountries"), `${peers} / ${countries}`);
    setText(document.getElementById("kpiLastLabel"), selected ? "Осталось" : "Лимит");
    setText(
      document.getElementById("kpiLastValue"),
      selected ? selected.eta_label : formatLimitSummary(snap)
    );
  }

  function renderAll() {
    const snap = state.snapshot;
    if (!snap) return;

    const dot = document.getElementById("statusDot");
    const stText = document.getElementById("statusText");
    const dotClass = snap.init_error
      ? "status-dot error"
      : (snap.ready ? "status-dot ready" : "status-dot");
    if (dot.className !== dotClass) dot.className = dotClass;

    if (snap.init_error) {
      setText(stText, "Ошибка движка");
    } else if (!snap.ready) {
      setText(stText, "Запуск сессии...");
    } else {
      const parts = [];
      if (snap.dht_enabled) parts.push("DHT");
      if (snap.utp_enabled) parts.push("uTP");
      setText(stText, parts.length ? `${parts.join(" · ")} активны` : "Трекеры активны");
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

    const peerCount = selected ? selected.peers.length : snap.all_peers.length;
    setText(document.getElementById("tabPeerCount"), peerCount);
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
    if (selected) {
      renderFilesTab(selected);
      renderInfoTab(selected);
    }
  }

  // HiDPI Canvas Utilities
  function fitCanvas(canvas) {
    const rect = canvas.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const w = Math.max(1, Math.floor(rect.width));
    const h = Math.max(1, Math.floor(rect.height));
    if (canvas.width !== w * dpr || canvas.height !== h * dpr) {
      canvas.width = w * dpr;
      canvas.height = h * dpr;
    }
    const ctx = canvas.getContext("2d");
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    return { ctx, w, h };
  }

  function updateSnowCanvas(dt) {
    if (state.config?.theme !== "new_year" || !state.snowParticles.length) return;
    const canvas = document.getElementById("ambientCanvas");
    const { ctx, w, h } = fitCanvas(canvas);
    ctx.clearRect(0, 0, w, h);
    state.snowParticles.forEach((p) => {
      p.y += p.v * dt;
      p.x += p.drift * dt;
      if (p.y > 1.02) { p.y = -0.02; p.x = Math.random(); }
      if (p.x < 0) p.x += 1;
      if (p.x > 1) p.x -= 1;
      ctx.beginPath();
      ctx.arc(p.x * w, p.y * h, p.r, 0, Math.PI * 2);
      ctx.fillStyle = `rgba(255, 250, 235, ${p.a})`;
      ctx.fill();
    });
  }

  // Visualizer 1: Data Strings (Left = Скачивание ↓, Right = Раздача ↑, Center = Aether Core)
  function drawStringsViz(ctx, w, h, now, dlNorm, ulNorm, pal, colText) {
    const t = now * 0.0012;
    const cx = w * 0.5;
    const cy = h * 0.52;
    const numStrings = 42;

    ctx.save();
    ctx.beginPath();
    ctx.rect(0, 0, w, h);
    ctx.clip();

    // Subtle vertical center axis line
    const axisGrad = ctx.createLinearGradient(0, 12, 0, h - 12);
    axisGrad.addColorStop(0, "rgba(255,255,255,0)");
    axisGrad.addColorStop(0.5, colorWithAlpha(pal.dl[2], 0.38));
    axisGrad.addColorStop(1, "rgba(255,255,255,0)");
    ctx.strokeStyle = axisGrad;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(cx, 12);
    ctx.lineTo(cx, h - 12);
    ctx.stroke();

    // Left Side: Скачивание (Download) fiber bundle converging to center
    if (state.showDown) {
      const spread = 0.24 + dlNorm * 0.72;
      const dlGrad = ctx.createLinearGradient(0, 0, cx, 0);
      dlGrad.addColorStop(0, colorWithAlpha(pal.dl[0], 0.16 + dlNorm * 0.45));
      dlGrad.addColorStop(0.55, colorWithAlpha(pal.dl[1], 0.35 + dlNorm * 0.5));
      dlGrad.addColorStop(1, colorWithAlpha(pal.dl[2], 0.78));

      ctx.strokeStyle = dlGrad;
      for (let i = 0; i < numStrings; i++) {
        const frac = (i / (numStrings - 1)) * 2 - 1; // -1 .. 1
        const wave = Math.sin(t * 1.45 + i * 0.38) * (4 + dlNorm * 14);
        const startY = cy + frac * (h * 0.46 * spread) + wave;
        const c1x = cx * 0.38;
        const c1y = cy + frac * (h * 0.34 * spread) + Math.cos(t * 1.1 + i * 0.25) * (6 + dlNorm * 10);
        const c2x = cx * 0.78;
        const c2y = cy + frac * (h * 0.08 * spread);

        ctx.lineWidth = 0.75 + dlNorm * 0.65;
        ctx.beginPath();
        ctx.moveTo(-6, startY);
        ctx.bezierCurveTo(c1x, c1y, c2x, c2y, cx, cy + frac * 3);
        ctx.stroke();

        // Streaming photon dots moving Left -> Center when downloading
        if (dlNorm > 0.015 && i % 3 === 0) {
          const speedHz = 0.25 + dlNorm * 1.15;
          const pt = (t * speedHz + i * 0.17) % 1;
          const u = 1 - pt;
          const px = u*u*u*(-6) + 3*u*u*pt*c1x + 3*u*pt*pt*c2x + pt*pt*pt*cx;
          const py = u*u*u*startY + 3*u*u*pt*c1y + 3*u*pt*pt*c2y + pt*pt*pt*(cy + frac * 3);
          ctx.fillStyle = "#ffffff";
          ctx.beginPath();
          ctx.arc(px, py, 1.3 + dlNorm * 1.1, 0, Math.PI * 2);
          ctx.fill();
        }
      }
    }

    // Right Side: Раздача (Upload) fiber bundle radiating from center
    if (state.showUp) {
      const spread = 0.22 + ulNorm * 0.74;
      const ulGrad = ctx.createLinearGradient(cx, 0, w, 0);
      ulGrad.addColorStop(0, colorWithAlpha(pal.dl[2], 0.65));
      ulGrad.addColorStop(0.45, colorWithAlpha(pal.seed[0], 0.38 + ulNorm * 0.5));
      ulGrad.addColorStop(1, colorWithAlpha(pal.seed[1], 0.16 + ulNorm * 0.45));

      ctx.strokeStyle = ulGrad;
      for (let i = 0; i < numStrings; i++) {
        const frac = (i / (numStrings - 1)) * 2 - 1;
        const wave = Math.cos(t * 1.35 + i * 0.42) * (4 + ulNorm * 14);
        const endY = cy + frac * (h * 0.46 * spread) + wave;
        const c1x = cx + (w - cx) * 0.24;
        const c1y = cy + frac * (h * 0.09 * spread);
        const c2x = cx + (w - cx) * 0.64;
        const c2y = cy + frac * (h * 0.34 * spread) + Math.sin(t * 1.1 + i * 0.27) * (6 + ulNorm * 10);

        ctx.lineWidth = 0.75 + ulNorm * 0.65;
        ctx.beginPath();
        ctx.moveTo(cx, cy + frac * 3);
        ctx.bezierCurveTo(c1x, c1y, c2x, c2y, w + 6, endY);
        ctx.stroke();

        if (ulNorm > 0.015 && i % 3 === 0) {
          const speedHz = 0.25 + ulNorm * 1.15;
          const pt = (t * speedHz + i * 0.21) % 1;
          const u = 1 - pt;
          const px = u*u*u*cx + 3*u*u*pt*c1x + 3*u*pt*pt*c2x + pt*pt*pt*(w + 6);
          const py = u*u*u*(cy + frac * 3) + 3*u*u*pt*c1y + 3*u*pt*pt*c2y + pt*pt*pt*endY;
          ctx.fillStyle = "#ffffff";
          ctx.beginPath();
          ctx.arc(px, py, 1.3 + ulNorm * 1.1, 0, Math.PI * 2);
          ctx.fill();
        }
      }
    }

    // Center Aether Singularity Orb
    const orbR = 16 + (dlNorm + ulNorm) * 14;
    const orbGrad = ctx.createRadialGradient(cx, cy, 0, cx, cy, orbR);
    orbGrad.addColorStop(0, "rgba(255,255,255,0.92)");
    orbGrad.addColorStop(0.28, colorWithAlpha(pal.dl[2], 0.55));
    orbGrad.addColorStop(1, "rgba(0,0,0,0)");
    ctx.fillStyle = orbGrad;
    ctx.beginPath();
    ctx.arc(cx, cy, orbR, 0, Math.PI * 2);
    ctx.fill();

    // Side HUD captions
    ctx.font = "600 10.5px Segoe UI, sans-serif";
    ctx.fillStyle = colText;
    ctx.textAlign = "left";
    ctx.fillText(`↓ СКАЧИВАНИЕ · ${fmtSpeed(smooth.downBps)}`, 12, 16);
    ctx.textAlign = "right";
    ctx.fillText(`${fmtSpeed(smooth.upBps)} · РАЗДАЧА ↑`, w - 12, 16);
    ctx.restore();
  }

  // Visualizer 2: Spectral Aurora Plumes (Left = Download Start/Mid/End, Right = Upload Seed)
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
      ctx.beginPath();
      ctx.ellipse(p.x, base, rx, height, 0, Math.PI, Math.PI * 2);
      ctx.fill();
    });

    // Subtle glowing horizon floor
    const floorGrad = ctx.createLinearGradient(0, 0, w, 0);
    floorGrad.addColorStop(0, pal.dl[0]);
    floorGrad.addColorStop(0.3, pal.dl[1]);
    floorGrad.addColorStop(0.52, pal.dl[2]);
    floorGrad.addColorStop(0.75, pal.seed[0]);
    floorGrad.addColorStop(1, pal.seed[1]);
    ctx.fillStyle = floorGrad;
    ctx.fillRect(0, base - 1.5, w, 2);

    // Subtle divider
    ctx.strokeStyle = colorWithAlpha(colText, 0.16);
    ctx.setLineDash([3, 4]);
    ctx.beginPath();
    ctx.moveTo(cx, 22);
    ctx.lineTo(cx, base - 4);
    ctx.stroke();
    ctx.setLineDash([]);

    ctx.font = "600 10.5px Segoe UI, sans-serif";
    ctx.fillStyle = colText;
    ctx.textAlign = "left";
    ctx.fillText(`↓ ВХОДЯЩИЙ СПЕКТР · ${fmtSpeed(smooth.downBps)}`, 12, 16);
    ctx.textAlign = "right";
    ctx.fillText(`${fmtSpeed(smooth.upBps)} · ИСХОДЯЩИЙ ↑`, w - 12, 16);
    ctx.restore();
  }

  // Visualizer 3: Harmonic Multi-Wave Oscilloscope Grid (Image 2 Right)
  function drawHarmonicViz(ctx, w, h, now, dlNorm, ulNorm, pal, colGrid, colText) {
    const t = now * 0.0018;
    const padTop = 24;
    const padBot = 14;
    const usableH = Math.max(20, h - padTop - padBot);

    ctx.save();
    // Crisp technical XY grid
    ctx.strokeStyle = colorWithAlpha(pal.dl[1], 0.18);
    ctx.lineWidth = 1;
    const cols = 10;
    for (let c = 1; c < cols; c++) {
      const x = Math.round((w * c) / cols) + 0.5;
      ctx.beginPath();
      ctx.moveTo(x, padTop - 4);
      ctx.lineTo(x, h - padBot + 4);
      ctx.stroke();
    }
    ctx.strokeStyle = colGrid;
    [0.2, 0.4, 0.6, 0.8].forEach((f) => {
      const y = Math.round(h - padBot - usableH * f) + 0.5;
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(w, y);
      ctx.stroke();
    });

    const waves = [];
    if (state.showDown) {
      waves.push(
        { col: pal.dl[2], freq: 3.1, spd: 1.4, focus: 0.25, norm: dlNorm, width: 1.9 },
        { col: pal.dl[0], freq: 4.4, spd: -1.1, focus: 0.30, norm: dlNorm * 0.72, width: 1.35 }
      );
    }
    if (state.showUp) {
      waves.push(
        { col: pal.seed[1], freq: 3.5, spd: 1.25, focus: 0.76, norm: ulNorm, width: 1.8 }
      );
    }

    const steps = Math.max(48, Math.floor(w / 4));
    waves.forEach((wv) => {
      ctx.beginPath();
      for (let i = 0; i <= steps; i++) {
        const u = i / steps;
        const x = u * w;
        const dist = (u - wv.focus) / 0.28;
        const env = Math.exp(-dist * dist);
        const carrier = 0.5 + 0.5 * Math.sin(u * Math.PI * wv.freq - t * wv.spd);
        const harmonic = 0.5 + 0.5 * Math.cos(u * Math.PI * (wv.freq * 1.9) + t * 0.9);
        const amp = (0.04 + wv.norm * 0.84) * env * (0.45 + 0.35 * carrier + 0.2 * harmonic);
        const y = h - padBot - Math.min(1, amp) * usableH;
        if (i === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.strokeStyle = wv.col;
      ctx.lineWidth = wv.width;
      ctx.shadowColor = wv.col;
      ctx.shadowBlur = 10;
      ctx.stroke();
      ctx.shadowBlur = 0;
    });

    ctx.font = "600 10.5px Segoe UI, sans-serif";
    ctx.fillStyle = colText;
    ctx.textAlign = "left";
    ctx.fillText(`↓ СКАЧИВАНИЕ: ${fmtSpeed(smooth.downBps)}`, 10, 15);
    ctx.textAlign = "right";
    ctx.fillText(`РАЗДАЧА: ${fmtSpeed(smooth.upBps)} ↑`, w - 10, 15);
    ctx.restore();
  }

  // Visualizer 4: Classic Continuous Scrolling Spline
  function drawSplineViz(ctx, w, h, now, scaleMax, rawPeak, pal, colGrid, colText) {
    const cutoff = now - SPEED_WINDOW_MS;
    const visiblePts = smooth.timeline.filter((pt) => pt.t >= cutoff - 600);
    if (visiblePts.length < 2) return;

    const padTop = 24;
    const padBot = 12;
    const padLeft = 0;
    const padRight = 10;
    const plotW = Math.max(20, w - padLeft - padRight);
    const usableH = Math.max(14, h - padTop - padBot);

    const gridInterval = 3000;
    const firstTick = Math.floor(cutoff / gridInterval) * gridInterval;
    ctx.strokeStyle = colorWithAlpha(colText, 0.12);
    ctx.lineWidth = 1;
    for (let gt = firstTick; gt <= now; gt += gridInterval) {
      const gx = padLeft + ((gt - cutoff) / SPEED_WINDOW_MS) * plotW;
      if (gx >= padLeft && gx <= padLeft + plotW) {
        ctx.beginPath();
        ctx.moveTo(gx, padTop - 4);
        ctx.lineTo(gx, h - padBot + 4);
        ctx.stroke();
      }
    }

    ctx.strokeStyle = colGrid;
    [0.25, 0.5, 0.75].forEach((f) => {
      const y = Math.round(h - padBot - usableH * f) + 0.5;
      ctx.beginPath();
      ctx.moveTo(padLeft, y);
      ctx.lineTo(w, y);
      ctx.stroke();
    });

    ctx.fillStyle = colText;
    ctx.font = "10.5px Segoe UI, sans-serif";
    ctx.fillText(`Пик: ${fmtSpeed(rawPeak)}`, 10, 15);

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

      ctx.save();
      ctx.beginPath();
      ctx.moveTo(pts[0].x, pts[0].y);
      for (let i = 0; i < pts.length - 1; i++) {
        const xc = (pts[i].x + pts[i + 1].x) * 0.5;
        const yc = (pts[i].y + pts[i + 1].y) * 0.5;
        ctx.quadraticCurveTo(pts[i].x, pts[i].y, xc, yc);
      }
      const last = pts[pts.length - 1];
      ctx.lineTo(last.x, last.y);

      const lineGrad = ctx.createLinearGradient(0, 0, w, 0);
      strokeColors.forEach((c, idx) => lineGrad.addColorStop(idx / Math.max(1, strokeColors.length - 1), c));
      ctx.strokeStyle = lineGrad;
      ctx.lineWidth = 2.1;
      ctx.shadowColor = glowColor;
      ctx.shadowBlur = 12;
      ctx.stroke();

      ctx.shadowBlur = 0;
      ctx.lineTo(last.x, h);
      ctx.lineTo(pts[0].x, h);
      ctx.closePath();
      const grad = ctx.createLinearGradient(0, padTop, 0, h);
      grad.addColorStop(0, colorWithAlpha(glowColor, 0.28));
      grad.addColorStop(1, colorWithAlpha(glowColor, 0.0));
      ctx.fillStyle = grad;
      ctx.fill();

      ctx.beginPath();
      ctx.arc(last.x - 1, last.y, 4.5, 0, Math.PI * 2);
      ctx.fillStyle = glowColor;
      ctx.shadowColor = glowColor;
      ctx.shadowBlur = 14;
      ctx.fill();
      ctx.beginPath();
      ctx.arc(last.x - 1, last.y, 2, 0, Math.PI * 2);
      ctx.fillStyle = "#ffffff";
      ctx.fill();
      ctx.restore();
    }

    if (state.showUp) drawSpline((p) => p.up, pal.seed, pal.seed[1]);
    if (state.showDown) drawSpline((p) => p.down, pal.dl, pal.dl[2]);
  }

  // Visualizer 5: Central PC / File Hub connected via directional wires to Country nodes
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

    // Dotted topological matrix background
    ctx.save();
    ctx.fillStyle = colorWithAlpha(colMuted, 0.14);
    for (let x = 14; x < w; x += 20) {
      for (let y = 14; y < h; y += 20) {
        ctx.fillRect(x, y, 1.2, 1.2);
      }
    }

    const cx = w * 0.5;
    const cy = h * 0.52;
    const hubW = Math.min(188, Math.max(146, w * 0.28));
    const hubH = 66;
    const hubX = cx - hubW * 0.5;
    const hubY = cy - hubH * 0.5;
    const timeSec = nowMs * 0.001;

    // Aggregate top 8 countries cleanly
    const take = countries.length > 8 ? 7 : countries.length;
    const rawItems = countries.slice(0, take).map((c) => ({
      code: c.country_code,
      name: c.country_name,
      peers: c.peer_count,
      dlSpeed: c.download_speed_bps || 0,
      ulSpeed: c.upload_speed_bps || 0,
      dlBytes: c.downloaded_bytes || 0,
      ulBytes: c.uploaded_bytes || 0,
      ips: c.sample_ips || [],
    }));
    if (countries.length > take) {
      const rest = countries.slice(take);
      rawItems.push({
        code: `+${rest.length}`,
        name: "Другие страны",
        peers: rest.reduce((s, c) => s + c.peer_count, 0),
        dlSpeed: rest.reduce((s, c) => s + (c.download_speed_bps || 0), 0),
        ulSpeed: rest.reduce((s, c) => s + (c.upload_speed_bps || 0), 0),
        dlBytes: rest.reduce((s, c) => s + (c.downloaded_bytes || 0), 0),
        ulBytes: rest.reduce((s, c) => s + (c.uploaded_bytes || 0), 0),
        ips: [],
      });
    }

    const nodeW = Math.min(138, Math.max(106, (w - hubW) * 0.25));
    const nodeH = 30;
    const marginX = Math.max(10, Math.min(20, (w - hubW) * 0.06));
    const leftItems = rawItems.filter((_, i) => i % 2 === 0);
    const rightItems = rawItems.filter((_, i) => i % 2 === 1);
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
        if (!sm) {
          sm = { dl: c.dlSpeed, ul: c.ulSpeed };
          smooth.sankey.set(key, sm);
        } else {
          sm.dl = lerpExp(sm.dl, c.dlSpeed, 8.5, dt);
          sm.ul = lerpExp(sm.ul, c.ulSpeed, 8.5, dt);
        }

        const nx = isLeft ? marginX : (w - marginX - nodeW);
        const ny = startY + idx * (nodeH + gap);
        const pNodeX = isLeft ? nx + nodeW : nx;
        const pNodeY = ny + nodeH * 0.5;
        const spreadOffset = (idx - (count - 1) * 0.5) * 9;
        const pHubX = isLeft ? hubX : hubX + hubW;
        const pHubY = cy + Math.max(-20, Math.min(20, spreadOffset));

        const isSendingUp = sm.ul >= 8 || (sm.dl < 8 && c.ulBytes > c.dlBytes);
        const isGivingDown = sm.dl >= 8 || (!isSendingUp && (c.dlBytes > 0 || c.peers > 0));
        const wireCol = isSendingUp && !isGivingDown
          ? pal.seed[1]
          : isSendingUp && isGivingDown
            ? "#34d399"
            : pal.dl[2];

        const globalIdx = isLeft ? idx * 2 : idx * 2 + 1;
        const badgeCol = CHART_COLORS[globalIdx % CHART_COLORS.length];
        const hovered = collectHitboxes && state.sankeyHoverIdx === hitboxes.length;

        hitboxes.push({
          x0: nx - 2,
          y0: ny - 2,
          x1: nx + nodeW + 2,
          y1: ny + nodeH + 2,
          tooltip: `${c.name} [${c.code}]\nПиров: ${c.peers}\nСкачивание от страны: ↓ ${fmtSpeed(sm.dl)}\nРаздача в страну: ↑ ${fmtSpeed(sm.ul)}\nСкачано: ${fmtBytes(c.dlBytes)} · Отдано: ${fmtBytes(c.ulBytes)}${c.ips.length ? `\nIP: ${c.ips.join(", ")}` : ""}`
        });

        // Curved wire
        const span = Math.abs(pHubX - pNodeX);
        const dx = span * 0.48;
        const c1x = isLeft ? pNodeX + dx : pNodeX - dx;
        const c2x = isLeft ? pHubX - dx : pHubX + dx;

        ctx.save();
        ctx.beginPath();
        ctx.moveTo(pNodeX, pNodeY);
        ctx.bezierCurveTo(c1x, pNodeY, c2x, pHubY, pHubX, pHubY);
        ctx.strokeStyle = colorWithAlpha(wireCol, hovered ? 0.92 : 0.56);
        ctx.lineWidth = hovered ? 2.1 : 1.5;
        if (hovered || sm.dl >= 8 || sm.ul >= 8) {
          ctx.shadowColor = wireCol;
          ctx.shadowBlur = hovered ? 12 : 7;
        }
        ctx.stroke();
        ctx.shadowBlur = 0;

        // Animated pulses: Country -> Hub when downloading, Hub -> Country when uploading
        if (sm.dl >= 8 || (c.dlBytes > 0 && !isSendingUp)) {
          const pulses = sm.dl >= 8 ? 2 : 1;
          const spd = sm.dl >= 8 ? 0.58 : 0.18;
          for (let k = 0; k < pulses; k++) {
            const pt = (timeSec * spd + k / pulses + globalIdx * 0.19) % 1;
            const px = cubicPt(pNodeX, c1x, c2x, pHubX, pt);
            const py = cubicPt(pNodeY, pNodeY, pHubY, pHubY, pt);
            ctx.beginPath();
            ctx.arc(px, py, 2.1, 0, Math.PI * 2);
            ctx.fillStyle = "#ffffff";
            ctx.shadowColor = pal.dl[2];
            ctx.shadowBlur = 8;
            ctx.fill();
            ctx.shadowBlur = 0;
          }
        }
        if (sm.ul >= 8 || (c.ulBytes > 0 && isSendingUp)) {
          const pulses = sm.ul >= 8 ? 2 : 1;
          const spd = sm.ul >= 8 ? 0.54 : 0.16;
          for (let k = 0; k < pulses; k++) {
            const pt = 1 - ((timeSec * spd + k / pulses + globalIdx * 0.23) % 1);
            const px = cubicPt(pNodeX, c1x, c2x, pHubX, pt);
            const py = cubicPt(pNodeY, pNodeY, pHubY, pHubY, pt);
            ctx.beginPath();
            ctx.arc(px, py, 2.0, 0, Math.PI * 2);
            ctx.fillStyle = "#fef3c7";
            ctx.shadowColor = pal.seed[1];
            ctx.shadowBlur = 8;
            ctx.fill();
            ctx.shadowBlur = 0;
          }
        }

        // Inline flow pill on midpoint of wire
        const midX = cubicPt(pNodeX, c1x, c2x, pHubX, 0.52);
        const midY = cubicPt(pNodeY, pNodeY, pHubY, pHubY, 0.52);
        const wireLabel = sm.dl >= 8 && sm.ul >= 8
          ? `↓${fmtSpeed(sm.dl)} ↑${fmtSpeed(sm.ul)}`
          : sm.dl >= 8
            ? `↓ ${fmtSpeed(sm.dl)}`
            : sm.ul >= 8
              ? `↑ ${fmtSpeed(sm.ul)}`
              : c.dlBytes > 0
                ? `↓ ${fmtBytes(c.dlBytes)}`
                : `${c.peers} пир.`;

        ctx.font = "600 9.5px Segoe UI, sans-serif";
        const tw = ctx.measureText(wireLabel).width + 12;
        ctx.fillStyle = colSurface;
        ctx.strokeStyle = colorWithAlpha(wireCol, 0.48);
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.roundRect(midX - tw * 0.5, midY - 8.5, tw, 17, 8.5);
        ctx.fill();
        ctx.stroke();
        ctx.fillStyle = wireCol;
        ctx.textAlign = "center";
        ctx.textBaseline = "middle";
        ctx.fillText(wireLabel, midX, midY + 0.5);

        // Glowing node ports
        ctx.beginPath();
        ctx.arc(pNodeX, pNodeY, 3.3, 0, Math.PI * 2);
        ctx.fillStyle = badgeCol;
        ctx.fill();
        ctx.beginPath();
        ctx.arc(pHubX, pHubY, 3.6, 0, Math.PI * 2);
        ctx.fillStyle = wireCol;
        ctx.shadowColor = wireCol;
        ctx.shadowBlur = 10;
        ctx.fill();
        ctx.shadowBlur = 0;

        // Country Node card
        ctx.fillStyle = colSurface;
        ctx.strokeStyle = hovered ? badgeCol : colorWithAlpha(badgeCol, 0.36);
        ctx.lineWidth = hovered ? 1.5 : 1;
        ctx.beginPath();
        ctx.roundRect(nx, ny, nodeW, nodeH, 8);
        ctx.fill();
        ctx.stroke();

        // Country Badge
        ctx.fillStyle = colorWithAlpha(badgeCol, 0.18);
        ctx.beginPath();
        ctx.roundRect(nx + 6, ny + 6, 26, 18, 4.5);
        ctx.fill();
        ctx.fillStyle = badgeCol;
        ctx.font = "700 9px Segoe UI, sans-serif";
        ctx.textAlign = "center";
        ctx.fillText(c.code.slice(0, 3), nx + 19, ny + 15.5);

        // Country Name + peer count
        ctx.textAlign = "left";
        ctx.fillStyle = colText;
        ctx.font = "600 10.5px Segoe UI, sans-serif";
        const maxChars = nodeW >= 128 ? 11 : 8;
        const shortName = c.name.length > maxChars ? `${c.name.slice(0, maxChars - 1)}…` : c.name;
        ctx.fillText(`${shortName} · ${c.peers}`, nx + 38, ny + 15.5);
        ctx.restore();
      });
    };

    drawSide(leftItems, true);
    drawSide(rightItems, false);

    // Central Hub Card (Your PC or Selected Torrent File)
    const hubHovered = collectHitboxes && state.sankeyHoverIdx === hitboxes.length;
    const statusText = smooth.downBps >= 8
      ? "Скачивание"
      : smooth.upBps >= 8
        ? "Раздача"
        : peers.length > 0
          ? "Подключён"
          : "Ожидание";
    const statusCol = smooth.downBps >= 8
      ? pal.dl[2]
      : smooth.upBps >= 8
        ? pal.seed[1]
        : peers.length > 0
          ? "#34d399"
          : colMuted;

    hitboxes.push({
      x0: hubX,
      y0: hubY,
      x1: hubX + hubW,
      y1: hubY + hubH,
      tooltip: `${selected ? selected.name : "Твой ПК · Aether"}\nСтраны: ${countries.length} · Пиров: ${peers.length}\n↓ ${fmtSpeed(smooth.downBps)} · ↑ ${fmtSpeed(smooth.upBps)}`
    });

    ctx.save();
    ctx.fillStyle = colSurface;
    ctx.strokeStyle = hubHovered ? pal.dl[2] : colorWithAlpha(statusCol, 0.5);
    ctx.lineWidth = 1.4;
    ctx.shadowColor = colorWithAlpha(statusCol, 0.28);
    ctx.shadowBlur = 22;
    ctx.beginPath();
    ctx.roundRect(hubX, hubY, hubW, hubH, 12);
    ctx.fill();
    ctx.shadowBlur = 0;
    ctx.stroke();

    // Top/Bottom glowing anchor gems matching reference image
    [hubY, hubY + hubH].forEach((py, idx) => {
      const gemCol = idx === 0 ? pal.dl[2] : pal.seed[1];
      ctx.beginPath();
      ctx.arc(cx, py, 3.6, 0, Math.PI * 2);
      ctx.fillStyle = gemCol;
      ctx.shadowColor = gemCol;
      ctx.shadowBlur = 10;
      ctx.fill();
      ctx.beginPath();
      ctx.arc(cx, py, 1.5, 0, Math.PI * 2);
      ctx.fillStyle = "#ffffff";
      ctx.fill();
    });
    ctx.shadowBlur = 0;

    // Hub Left Icon Box (Monitor for PC / File icon for selected torrent)
    ctx.fillStyle = colorWithAlpha(colMuted, 0.14);
    ctx.beginPath();
    ctx.roundRect(hubX + 10, hubY + 10, 26, 26, 7);
    ctx.fill();
    ctx.strokeStyle = pal.dl[2];
    ctx.lineWidth = 1.4;
    if (selected) {
      ctx.strokeRect(hubX + 17.5, hubY + 15.5, 11, 14);
      ctx.beginPath();
      ctx.moveTo(hubX + 20, hubY + 21);
      ctx.lineTo(hubX + 26, hubY + 21);
      ctx.moveTo(hubX + 20, hubY + 24.5);
      ctx.lineTo(hubX + 26, hubY + 24.5);
      ctx.stroke();
    } else {
      ctx.strokeRect(hubX + 16, hubY + 16.5, 14, 9.5);
      ctx.beginPath();
      ctx.moveTo(hubX + 20, hubY + 29);
      ctx.lineTo(hubX + 26, hubY + 29);
      ctx.stroke();
    }

    // Hub Title & Speed Subtitle
    ctx.textAlign = "left";
    ctx.textBaseline = "middle";
    ctx.fillStyle = colText;
    ctx.font = "700 11.5px Segoe UI, sans-serif";
    const hubName = selected ? selected.name : "Твой ПК";
    const maxHubChars = hubW >= 170 ? 17 : 12;
    ctx.fillText(hubName.length > maxHubChars ? `${hubName.slice(0, maxHubChars - 1)}…` : hubName, hubX + 43, hubY + 18);

    ctx.fillStyle = colMuted;
    ctx.font = "500 10px Segoe UI, sans-serif";
    ctx.fillText(`↓ ${fmtSpeed(smooth.downBps)} · ↑ ${fmtSpeed(smooth.upBps)}`, hubX + 43, hubY + 31);

    // Hub Footer: stacked mini dots + Status badge ("Connected")
    const dotCount = Math.min(3, Math.max(1, countries.length));
    for (let d = 0; d < dotCount; d++) {
      ctx.beginPath();
      ctx.arc(hubX + 16 + d * 8, hubY + 51, 5, 0, Math.PI * 2);
      ctx.fillStyle = countries.length ? CHART_COLORS[d % CHART_COLORS.length] : colMuted;
      ctx.fill();
      ctx.strokeStyle = colSurface;
      ctx.lineWidth = 1.4;
      ctx.stroke();
    }
    ctx.fillStyle = colMuted;
    ctx.font = "600 9.5px Segoe UI, sans-serif";
    ctx.fillText(`${countries.length} стр · ${peers.length} п.`, hubX + 22 + dotCount * 8, hubY + 51.5);

    ctx.font = "600 9.5px Segoe UI, sans-serif";
    const stW = ctx.measureText(statusText).width + 12;
    const stX = hubX + hubW - stW - 9;
    const stY = hubY + 42.5;
    ctx.fillStyle = colorWithAlpha(statusCol, 0.16);
    ctx.strokeStyle = colorWithAlpha(statusCol, 0.45);
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.roundRect(stX, stY, stW, 17, 5);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = statusCol;
    ctx.textAlign = "center";
    ctx.fillText(statusText, stX + stW * 0.5, stY + 8.8);

    ctx.restore();
    if (collectHitboxes) {
      state.sankeyHitboxes = hitboxes;
    }
  }

  function drawSpeedChart(now, dt) {
    if (state.activeTab !== "speed" || !state.snapshot || deck.classList.contains("collapsed")) return;
    const canvas = document.getElementById("speedCanvas");
    const { ctx, w, h } = fitCanvas(canvas);
    ctx.clearRect(0, 0, w, h);
    if (w < 60 || h < 48) return;

    const styles = getComputedStyle(document.documentElement);
    const colGrid = styles.getPropertyValue("--border-subtle").trim() || "rgba(255,255,255,0.08)";
    const colText = styles.getPropertyValue("--text-secondary").trim() || "#838ea3";

    const cutoff = now - SPEED_WINDOW_MS;
    const visiblePts = smooth.timeline.filter((pt) => pt.t >= cutoff - 600);
    const rawPeak = Math.max(
      64 * 1024,
      smooth.downBps,
      smooth.upBps,
      ...visiblePts.map((p) => Math.max(state.showDown ? p.down : 0, state.showUp ? p.up : 0))
    );
    smooth.chartPeak = lerpExp(smooth.chartPeak, rawPeak * 1.22, 5.2, dt);
    const scaleMax = Math.max(64 * 1024, smooth.chartPeak);
    const dlNorm = Math.min(1, smooth.downBps / scaleMax);
    const ulNorm = Math.min(1, smooth.upBps / scaleMax);
    const pal = getActivePalette();

    const mode = state.config?.chart_style || "strings";
    if (mode === "nodes") {
      drawNodeHubGraph(ctx, w, h, now, dt, false);
    } else if (mode === "aurora") {
      drawAuroraViz(ctx, w, h, now, dlNorm, ulNorm, pal, colText);
    } else if (mode === "harmonic") {
      drawHarmonicViz(ctx, w, h, now, dlNorm, ulNorm, pal, colGrid, colText);
    } else if (mode === "spline") {
      drawSplineViz(ctx, w, h, now, scaleMax, rawPeak, pal, colGrid, colText);
    } else {
      drawStringsViz(ctx, w, h, now, dlNorm, ulNorm, pal, colText);
    }
  }

  function buildSankeyNodes(selected, dt) {
    const snap = state.snapshot;
    const peers = selected ? selected.peers : snap.all_peers;
    const countries = selected ? selected.countries : snap.all_countries;
    let rawNodes = [];

    if (state.peerMode === "country") {
      const take = countries.length > 6 ? 5 : countries.length;
      rawNodes = countries.slice(0, take).map((c) => ({
        key: `c:${c.country_code}:${c.country_name}`,
        badge: c.country_code,
        title: c.country_name,
        targetShare: c.share_fraction,
        targetSpeed: c.download_speed_bps,
        bytes: c.downloaded_bytes,
        tooltip: `${c.country_name} [${c.country_code}]\nПиров: ${c.peer_count}\nСкорость: ↓ ${fmtSpeed(c.download_speed_bps)}\nСкачано: ${fmtBytes(c.downloaded_bytes)}${c.sample_ips.length ? `\nIP: ${c.sample_ips.join(", ")}` : ""}`
      }));
      if (countries.length > take) {
        const rest = countries.slice(take);
        const share = rest.reduce((s, c) => s + c.share_fraction, 0);
        const speed = rest.reduce((s, c) => s + c.download_speed_bps, 0);
        const bytes = rest.reduce((s, c) => s + c.downloaded_bytes, 0);
        const pcount = rest.reduce((s, c) => s + c.peer_count, 0);
        rawNodes.push({
          key: "c:other",
          badge: "+",
          title: `Другие (${rest.length})`,
          targetShare: share,
          targetSpeed: speed,
          bytes,
          tooltip: `Ещё ${rest.length} стран\nПиров: ${pcount}\nСкорость: ↓ ${fmtSpeed(speed)}\nСкачано: ${fmtBytes(bytes)}`
        });
      }
    } else {
      const totSpeed = peers.reduce((s, p) => s + p.download_speed_bps, 0);
      const totBytes = peers.reduce((s, p) => s + p.fetched_bytes, 0);
      rawNodes = peers.slice(0, 6).map((p) => {
        const share = totSpeed > 0
          ? p.download_speed_bps / totSpeed
          : totBytes > 0
            ? p.fetched_bytes / totBytes
            : 1 / Math.max(1, Math.min(6, peers.length));
        return {
          key: `ip:${p.addr}`,
          badge: p.country_code,
          title: p.ip,
          targetShare: share,
          targetSpeed: p.download_speed_bps,
          bytes: p.fetched_bytes,
          tooltip: `${p.addr} (${p.country_name}${p.city ? `, ${p.city}` : ""})\nПровайдер: ${p.isp || "-"}\nКлиент: ${p.client_name || "-"}\nСкорость: ↓ ${fmtSpeed(p.download_speed_bps)}\nСкачано: ${fmtBytes(p.fetched_bytes)}`
        };
      });
    }

    return rawNodes.map((n) => {
      let s = smooth.sankey.get(n.key);
      if (!s) {
        s = { share: n.targetShare, speed: n.targetSpeed };
        smooth.sankey.set(n.key, s);
      } else {
        s.share = lerpExp(s.share, n.targetShare, 8.0, dt);
        s.speed = lerpExp(s.speed, n.targetSpeed, 8.0, dt);
      }
      const speedShown = s.speed >= 8 ? fmtSpeed(s.speed) : fmtBytes(n.bytes);
      return {
        badge: n.badge,
        title: n.title,
        sub: `${Math.round(s.share * 100)}% · ${speedShown}`,
        share: s.share,
        speed: s.speed,
        bytes: n.bytes,
        tooltip: n.tooltip,
      };
    });
  }

  function cubicPt(p0, p1, p2, p3, t) {
    const u = 1 - t;
    return u * u * u * p0 + 3 * u * u * t * p1 + 3 * u * t * t * p2 + t * t * t * p3;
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
      if (w >= 200 && h >= 60) {
        drawNodeHubGraph(ctx, w, h, nowMs, dt, true);
      }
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

    const padY = 12;
    const leftArea = Math.min(230, Math.max(165, w * 0.36));
    const rightArea = Math.min(138, Math.max(100, w * 0.22));
    const xSrc = leftArea;
    const xDst = w - rightArea;
    const usableH = Math.max(30, h - padY * 2);
    const gap = 7;
    const minH = 14;
    const flexH = Math.max(0, usableH - gap * Math.max(0, nodes.length - 1) - minH * nodes.length);
    const sumShare = Math.max(0.01, nodes.reduce((s, n) => s + Math.max(0.01, n.share), 0));

    const dstTop = padY + 4;
    const dstH = Math.max(20, usableH - 8);

    ctx.save();
    ctx.fillStyle = colAccent;
    ctx.shadowColor = colAccent;
    ctx.shadowBlur = 10;
    ctx.beginPath();
    ctx.roundRect(xDst, dstTop, 6, dstH, 3);
    ctx.fill();
    ctx.restore();

    const targetLabel = selected ? selected.name : "Ваш Aether";
    const targetSpeed = smooth.downBps;
    ctx.save();
    ctx.beginPath();
    ctx.rect(xDst + 10, 0, rightArea - 14, h);
    ctx.clip();
    ctx.fillStyle = colText;
    ctx.font = "600 11.5px Segoe UI, sans-serif";
    ctx.fillText(targetLabel.length > 14 ? `${targetLabel.slice(0, 13)}…` : targetLabel, xDst + 14, h * 0.5 - 4);
    ctx.fillStyle = colAccent;
    ctx.font = "600 11px Segoe UI, sans-serif";
    ctx.fillText(`↓ ${fmtSpeed(targetSpeed)}`, xDst + 14, h * 0.5 + 12);
    ctx.restore();

    let curY = padY;
    let curDstY = dstTop;
    const hitboxes = [];
    const timeSec = nowMs / 1000;

    nodes.forEach((node, idx) => {
      const weight = Math.max(0.01, node.share) / sumShare;
      const srcH = minH + flexH * weight;
      const dstSliceH = Math.max(4, dstH * weight);
      const y0 = curY;
      const y1 = y0 + srcH;
      const dy0 = curDstY;
      const dy1 = dy0 + dstSliceH;
      curY = y1 + gap;
      curDstY = dy1;

      const color = CHART_COLORS[idx % CHART_COLORS.length];
      const hovered = state.sankeyHoverIdx === idx;
      hitboxes.push({ x0: 4, y0: y0 - 2, x1: xDst, y1: y1 + 2, tooltip: node.tooltip });

      const dx = (xDst - (xSrc + 5)) * 0.48;
      const xStart = xSrc + 5;
      const grad = ctx.createLinearGradient(xStart, 0, xDst, 0);
      grad.addColorStop(0, colorWithAlpha(color, hovered ? 0.47 : 0.25));
      grad.addColorStop(1, colorWithAlpha(colAccent, hovered ? 0.40 : 0.19));

      ctx.beginPath();
      ctx.moveTo(xStart, y0);
      ctx.bezierCurveTo(xStart + dx, y0, xDst - dx, dy0, xDst, dy0);
      ctx.lineTo(xDst, dy1);
      ctx.bezierCurveTo(xDst - dx, dy1, xStart + dx, y1, xStart, y1);
      ctx.closePath();
      ctx.fillStyle = grad;
      ctx.fill();

      if (node.speed > 0 || node.bytes > 0) {
        const count = node.speed > 0 ? 3 : 1;
        const hz = node.speed > 0 ? 0.55 : 0.16;
        for (let p = 0; p < count; p++) {
          const t = (timeSec * hz + p / count + idx * 0.13) % 1;
          const px = cubicPt(xStart, xStart + dx, xDst - dx, xDst, t);
          const py = cubicPt((y0 + y1) * 0.5, (y0 + y1) * 0.5, (dy0 + dy1) * 0.5, (dy0 + dy1) * 0.5, t);
          ctx.beginPath();
          ctx.arc(px, py, 2.2, 0, Math.PI * 2);
          ctx.fillStyle = "#ffffff";
          ctx.shadowColor = color;
          ctx.shadowBlur = 8;
          ctx.fill();
          ctx.shadowBlur = 0;
        }
      }

      ctx.save();
      ctx.fillStyle = color;
      if (hovered) {
        ctx.shadowColor = color;
        ctx.shadowBlur = 10;
      }
      ctx.beginPath();
      ctx.roundRect(xSrc, y0, 5, srcH, 2.5);
      ctx.fill();
      ctx.restore();

      ctx.save();
      ctx.beginPath();
      ctx.rect(0, y0 - 4, xSrc - 8, srcH + 8);
      ctx.clip();

      const midY = (y0 + y1) * 0.5;
      ctx.fillStyle = colorWithAlpha(color, 0.16);
      ctx.strokeStyle = colorWithAlpha(color, 0.5);
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.roundRect(8, midY - 8, 28, 16, 4);
      ctx.fill();
      ctx.stroke();

      ctx.fillStyle = color;
      ctx.font = "700 9.5px Segoe UI, sans-serif";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(node.badge, 22, midY + 0.5);

      ctx.textAlign = "left";
      ctx.fillStyle = colText;
      ctx.font = "600 11px Segoe UI, sans-serif";
      const labelTitle = node.title.length > 15 ? `${node.title.slice(0, 14)}…` : node.title;
      if (srcH >= 24) {
        ctx.fillText(labelTitle, 42, midY - 5.5);
        ctx.fillStyle = colMuted;
        ctx.font = "10px Segoe UI, sans-serif";
        ctx.fillText(node.sub, 42, midY + 7);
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
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    const idx = state.sankeyHitboxes.findIndex((b) => x >= b.x0 && x <= b.x1 && y >= b.y0 && y <= b.y1);
    state.sankeyHoverIdx = idx;
    if (idx >= 0) {
      sankeyTip.textContent = state.sankeyHitboxes[idx].tooltip;
      sankeyTip.style.left = `${Math.min(rect.width - 210, x + 12)}px`;
      sankeyTip.style.top = `${Math.max(8, Math.min(rect.height - 80, y + 10))}px`;
      sankeyTip.classList.remove("hidden");
    } else {
      sankeyTip.classList.add("hidden");
    }
  });
  sankeyCanvas.addEventListener("mouseleave", () => {
    state.sankeyHoverIdx = -1;
    sankeyTip.classList.add("hidden");
  });

  // Unified 60-144 FPS interpolation & rendering loop
  function animLoop(now) {
    const dt = Math.min(0.1, Math.max(0.001, (now - smooth.lastFrameMs) / 1000));
    smooth.lastFrameMs = now;

    updateSnowCanvas(dt);

    const snap = state.snapshot;
    if (snap) {
      const selected = getSelectedTorrent();
      ensureTimelineScope(snap, selected, now);

      smooth.globalDownBps = lerpExp(smooth.globalDownBps, snap.total_download_bps || 0, 9.0, dt);
      smooth.globalUpBps = lerpExp(smooth.globalUpBps, snap.total_upload_bps || 0, 9.0, dt);

      const targetDown = selected ? selected.download_speed_bps : snap.total_download_bps;
      const targetUp = selected ? selected.upload_speed_bps : snap.total_upload_bps;
      const targetDl = selected
        ? selected.progress_bytes
        : snap.torrents.reduce((s, t) => s + t.progress_bytes, 0);
      const targetUl = selected
        ? selected.uploaded_bytes
        : snap.torrents.reduce((s, t) => s + t.uploaded_bytes, 0);

      smooth.downBps = lerpExp(smooth.downBps, targetDown || 0, 9.5, dt);
      smooth.upBps = lerpExp(smooth.upBps, targetUp || 0, 9.5, dt);
      smooth.downloadedBytes = lerpExp(smooth.downloadedBytes, targetDl || 0, 12.0, dt);
      smooth.uploadedBytes = lerpExp(smooth.uploadedBytes, targetUl || 0, 12.0, dt);

      const capTag = (snap.download_limit_bps || snap.upload_limit_bps) ? " · Лимит" : "";
      setText(
        document.getElementById("headerSpeedBadge"),
        `↓ ${fmtSpeed(smooth.globalDownBps)} · ↑ ${fmtSpeed(smooth.globalUpBps)}${capTag}`
      );
      setText(document.getElementById("kpiDownSpeed"), `↓ ${fmtSpeed(smooth.downBps)}`);
      setText(document.getElementById("kpiUpSpeed"), `↑ ${fmtSpeed(smooth.upBps)}`);
      setText(document.getElementById("kpiDownloaded"), fmtBytes(smooth.downloadedBytes));
      setText(document.getElementById("kpiUploaded"), fmtBytes(smooth.uploadedBytes));
      setText(
        document.getElementById("kpiRatio"),
        smooth.downloadedBytes > 0 ? (smooth.uploadedBytes / smooth.downloadedBytes).toFixed(2) : "0.00"
      );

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
          if (!ps) {
            ps = { downBps: p.download_speed_bps || 0 };
            smooth.peers.set(p.addr, ps);
          } else {
            ps.downBps = lerpExp(ps.downBps, p.download_speed_bps || 0, 9.0, dt);
          }
          const pct = ps.downBps >= 8 ? Math.max(6, (ps.downBps / maxSpeed) * 100) : 0;
          setStyleWidth(refs.fill, pct);
          setText(refs.speedSpan, `↓ ${fmtSpeed(ps.downBps)}`);
          refs.speedSpan.style.color = ps.downBps >= 8 ? "var(--accent)" : "var(--text-secondary)";
        }
      }

      if (now - smooth.lastSamplePush >= 16) {
        smooth.timeline.push({ t: now, down: smooth.downBps, up: smooth.upBps });
        smooth.lastSamplePush = now;
        const minKeep = now - SPEED_WINDOW_MS - 1000;
        while (smooth.timeline.length > 2 && smooth.timeline[1].t < minKeep) {
          smooth.timeline.shift();
        }
      }

      drawSpeedChart(now, dt);
      drawSankeyChart(now, dt);
    }

    requestAnimationFrame(animLoop);
  }
  requestAnimationFrame(animLoop);

  let inFlight = false;
  async function refreshState() {
    if (inFlight) return;
    inFlight = true;
    try {
      const data = await api("/api/state");
      const firstLoad = state.config === null;
      const profileChanged = state.config && data.config && state.config.speed_profile !== data.config.speed_profile;
      state.snapshot = data.snapshot;
      state.config = data.config;
      state.appMeta = data.app;

      if (firstLoad || profileChanged) {
        applyCssTheme(state.config);
      }
      if (firstLoad) {
        document.getElementById("sidebarVersion").textContent = `v${data.app.version}`;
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

  async function pollLoop() {
    await refreshState();
    setTimeout(pollLoop, 120);
  }
  pollLoop();
})();
