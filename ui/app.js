(() => {
  const CHART_COLORS = [
    "#5ac8fa", "#4ade80", "#a78bfa", "#f472b6",
    "#fbbf24", "#60a5fa", "#fb923c", "#2dd4bf"
  ];
  const SPEED_WINDOW_MS = 18000;
  const ENGINE_SAMPLE_MS = 100;

  const state = {
    snapshot: null,
    config: null,
    appMeta: null,
    filter: "all",
    search: "",
    selectedId: null,
    activeTab: "speed",
    peerMode: "country",
    showDown: true,
    showUp: true,
    deleteTarget: null,
    sankeyHitboxes: [],
    sankeyHoverIdx: -1,
    latestUpdateUrl: null,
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
    torrents: new Map(), // id -> { pct, downBps, upBps }
    peers: new Map(),    // addr -> { downBps }
    sankey: new Map(),   // key -> { share, speed }
  };

  const domCache = {
    torrents: new Map(), // id -> refs
    peers: new Map(),    // addr -> refs
    files: new Map(),    // `${tid}:${idx}` -> refs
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

  const colorParseCache = new Map();
  function colorWithAlpha(colorStr, alpha) {
    const raw = String(colorStr || "#5ac8fa").trim();
    let rgb = colorParseCache.get(raw);
    if (!rgb) {
      if (raw.startsWith("#")) {
        let hex = raw.slice(1);
        if (hex.length === 3) {
          hex = hex.split("").map((c) => c + c).join("");
        }
        if (hex.length >= 6) {
          const r = parseInt(hex.slice(0, 2), 16);
          const g = parseInt(hex.slice(2, 4), 16);
          const b = parseInt(hex.slice(4, 6), 16);
          if (Number.isFinite(r) && Number.isFinite(g) && Number.isFinite(b)) {
            rgb = `${r}, ${g}, ${b}`;
          }
        }
      } else {
        const m = raw.match(/rgba?\(\s*(\d+)[\s,]+(\d+)[\s,]+(\d+)/i);
        if (m) {
          rgb = `${m[1]}, ${m[2]}, ${m[3]}`;
        }
      }
      if (!rgb) rgb = "90, 200, 250";
      colorParseCache.set(raw, rgb);
    }
    return `rgba(${rgb}, ${Math.max(0, Math.min(1, alpha)).toFixed(3)})`;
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
    }
  };

  // Native window drag across entire titlebar (excluding interactive controls)
  const titlebar = document.getElementById("titlebar");
  titlebar.addEventListener("mousedown", (e) => {
    if (e.button !== 0) return;
    if (e.target.closest("button, input, a, label, .no-drag")) return;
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

  // Theme & Glass live controls
  function applyCssTheme(cfg) {
    if (!cfg) return;
    document.documentElement.dataset.theme = cfg.dark_mode ? "dark" : "light";
    const alpha = cfg.glass_effect ? cfg.glass_opacity : 1.0;
    const sideAlpha = cfg.glass_effect ? Math.max(0.45, cfg.glass_opacity - 0.05) : 1.0;
    document.documentElement.style.setProperty("--glass-alpha", alpha.toFixed(2));
    document.documentElement.style.setProperty("--glass-side", sideAlpha.toFixed(2));
    document.getElementById("toggleDark").checked = !!cfg.dark_mode;
    document.getElementById("toggleGlass").checked = !!cfg.glass_effect;
    document.getElementById("sliderOpacity").value = Math.round((cfg.glass_opacity || 0.82) * 100);
    document.getElementById("opacityRow").classList.toggle("hidden", !cfg.glass_effect);
  }

  document.getElementById("toggleDark").addEventListener("change", async (e) => {
    const res = await api("/api/config", "POST", { dark_mode: e.target.checked });
    if (res.ok) { state.config = res.config; applyCssTheme(state.config); }
  });

  document.getElementById("toggleGlass").addEventListener("change", async (e) => {
    const res = await api("/api/config", "POST", { glass_effect: e.target.checked });
    if (res.ok) { state.config = res.config; applyCssTheme(state.config); }
  });

  document.getElementById("sliderOpacity").addEventListener("input", (e) => {
    const val = Number(e.target.value) / 100;
    document.documentElement.style.setProperty("--glass-alpha", val.toFixed(2));
    document.documentElement.style.setProperty("--glass-side", Math.max(0.45, val - 0.05).toFixed(2));
  });
  document.getElementById("sliderOpacity").addEventListener("change", async (e) => {
    const res = await api("/api/config", "POST", { glass_opacity: Number(e.target.value) / 100 });
    if (res.ok) { state.config = res.config; applyCssTheme(state.config); }
  });

  // Settings Modal
  document.getElementById("btnOpenSettings").addEventListener("click", () => {
    const cfg = state.config;
    if (!cfg) return;
    document.getElementById("setDownloadDir").value = cfg.download_dir;
    document.getElementById("setDarkMode").checked = cfg.dark_mode;
    document.getElementById("setGlassEffect").checked = cfg.glass_effect;
    const pct = Math.round(cfg.glass_opacity * 100);
    document.getElementById("setOpacity").value = pct;
    document.getElementById("setOpacityVal").textContent = `${pct}%`;
    document.getElementById("setConfirmDelete").checked = cfg.confirm_delete;
    document.getElementById("setUtp").checked = cfg.enable_utp;
    document.getElementById("setDht").checked = cfg.enable_dht;
    document.getElementById("setLsd").checked = cfg.enable_lsd;
    document.getElementById("setUpnp").checked = cfg.enable_upnp;
    document.getElementById("setExtraTrackers").checked = cfg.enable_extra_trackers;
    document.getElementById("setMaxPeers").value = cfg.max_peers_per_torrent;
    document.getElementById("setPort").value = cfg.listen_port || "";
    document.getElementById("modalSettings").classList.remove("hidden");
  });

  document.getElementById("setOpacity").addEventListener("input", (e) => {
    document.getElementById("setOpacityVal").textContent = `${e.target.value}%`;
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
      dark_mode: document.getElementById("setDarkMode").checked,
      glass_effect: document.getElementById("setGlassEffect").checked,
      glass_opacity: Number(document.getElementById("setOpacity").value) / 100,
      confirm_delete: document.getElementById("setConfirmDelete").checked,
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
      showToast("Настройки сохранены");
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
      url: state.appMeta?.repo_url || "https://github.com/iDominiqe/ferrite-torrent"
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

  document.getElementById("btnModeCountry").addEventListener("click", () => {
    state.peerMode = "country";
    document.getElementById("btnModeCountry").classList.add("active");
    document.getElementById("btnModeIp").classList.remove("active");
  });
  document.getElementById("btnModeIp").addEventListener("click", () => {
    state.peerMode = "ip";
    document.getElementById("btnModeIp").classList.add("active");
    document.getElementById("btnModeCountry").classList.remove("active");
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

  function getStatusVisual(t) {
    if (t.status === "seeding") return { glyph: "↑", color: "var(--success)" };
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

  // Delegated listeners for Torrent List (zero loss across live updates)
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
        snap.ready ? "Нет активных загрузок" : "Запуск BitTorrent-сессии..."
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

      const vis = getStatusVisual(t);
      setText(refs.glyph, vis.glyph);
      refs.glyph.style.color = vis.color;
      setText(refs.title, t.name);
      refs.cellName.title = t.name;

      refs.fill.style.background = vis.color;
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
      refs.fill.style.background = pct >= 99.9 ? "var(--success)" : "var(--accent)";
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
    setText(document.getElementById("kpiLastLabel"), selected ? "Осталось" : "Активно");
    setText(
      document.getElementById("kpiLastValue"),
      selected
        ? selected.eta_label
        : (snap.torrents.length ? `${snap.torrents.length} торр.` : "—")
    );
  }

  function renderAll() {
    const snap = state.snapshot;
    if (!snap) return;

    // Sidebar status & counts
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

    // Validate selectedId
    let selected = getSelectedTorrent();
    if (state.selectedId !== null && !selected) {
      state.selectedId = null;
      if (state.activeTab === "files" || state.activeTab === "info") switchTab("speed");
    }

    ensureTimelineScope(snap, selected, performance.now());
    renderTorrentList(snap);

    // Inspector Deck header & static KPIs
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

  function drawSpeedChart(now, dt) {
    if (state.activeTab !== "speed" || !state.snapshot || deck.classList.contains("collapsed")) return;
    const canvas = document.getElementById("speedCanvas");
    const { ctx, w, h } = fitCanvas(canvas);
    ctx.clearRect(0, 0, w, h);
    if (w < 60 || h < 48) return;

    const styles = getComputedStyle(document.documentElement);
    const colDown = styles.getPropertyValue("--accent").trim() || "#5ac8fa";
    const colUp = styles.getPropertyValue("--accent-violet").trim() || "#a78bfa";
    const colGrid = styles.getPropertyValue("--border-subtle").trim() || "rgba(255,255,255,0.08)";
    const colText = styles.getPropertyValue("--text-secondary").trim() || "#767d8b";

    const cutoff = now - SPEED_WINDOW_MS;
    const visiblePts = smooth.timeline.filter((pt) => pt.t >= cutoff - 600);
    if (visiblePts.length < 2) return;

    const rawPeak = Math.max(
      64 * 1024,
      ...visiblePts.map((p) => Math.max(state.showDown ? p.down : 0, state.showUp ? p.up : 0))
    );
    smooth.chartPeak = lerpExp(smooth.chartPeak, rawPeak * 1.22, 5.2, dt);
    const scaleMax = Math.max(64 * 1024, smooth.chartPeak);

    const padTop = 24;
    const padBot = 12;
    const padLeft = 0;
    const padRight = 10;
    const plotW = Math.max(20, w - padLeft - padRight);
    const usableH = Math.max(14, h - padTop - padBot);

    // Subtle continuously scrolling vertical gridlines every 3 seconds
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

    // Horizontal gridlines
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

    function drawSpline(extractor, color) {
      const pts = visiblePts.map((p) => ({
        x: padLeft + Math.max(-0.04, Math.min(1.0, (p.t - cutoff) / SPEED_WINDOW_MS)) * plotW,
        y: h - padBot - Math.min(1, Math.max(0, extractor(p) / scaleMax)) * usableH,
      }));
      const liveVal = extractor({ down: smooth.downBps, up: smooth.upBps });
      const endY = h - padBot - Math.min(1, Math.max(0, liveVal / scaleMax)) * usableH;
      const endX = padLeft + plotW;
      if (endX - pts[pts.length - 1].x > 0.5) {
        pts.push({ x: endX, y: endY });
      } else {
        pts[pts.length - 1].x = endX;
        pts[pts.length - 1].y = endY;
      }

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

      ctx.strokeStyle = color;
      ctx.lineWidth = 2;
      ctx.shadowColor = color;
      ctx.shadowBlur = 12;
      ctx.stroke();

      ctx.shadowBlur = 0;
      ctx.lineTo(last.x, h);
      ctx.lineTo(pts[0].x, h);
      ctx.closePath();
      const grad = ctx.createLinearGradient(0, padTop, 0, h);
      grad.addColorStop(0, colorWithAlpha(color, 0.28));
      grad.addColorStop(1, colorWithAlpha(color, 0.0));
      ctx.fillStyle = grad;
      ctx.fill();

      // Glowing live endpoint pinned cleanly on the right edge
      ctx.beginPath();
      ctx.arc(last.x - 1, last.y, 4.5, 0, Math.PI * 2);
      ctx.fillStyle = color;
      ctx.shadowColor = color;
      ctx.shadowBlur = 14;
      ctx.fill();
      ctx.beginPath();
      ctx.arc(last.x - 1, last.y, 2, 0, Math.PI * 2);
      ctx.fillStyle = "#ffffff";
      ctx.fill();
      ctx.restore();
    }

    if (state.showUp) drawSpline((p) => p.up, colUp);
    if (state.showDown) drawSpline((p) => p.down, colDown);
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
    const colText = styles.getPropertyValue("--text-primary").trim() || "#edf1f5";
    const colMuted = styles.getPropertyValue("--text-secondary").trim() || "#767d8b";
    const colAccent = styles.getPropertyValue("--accent").trim() || "#5ac8fa";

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

    const targetLabel = selected ? selected.name : "Ваш клиент";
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

      setText(
        document.getElementById("headerSpeedBadge"),
        `↓ ${fmtSpeed(smooth.globalDownBps)} · ↑ ${fmtSpeed(smooth.globalUpBps)}`
      );
      setText(document.getElementById("kpiDownSpeed"), `↓ ${fmtSpeed(smooth.downBps)}`);
      setText(document.getElementById("kpiUpSpeed"), `↑ ${fmtSpeed(smooth.upBps)}`);
      setText(document.getElementById("kpiDownloaded"), fmtBytes(smooth.downloadedBytes));
      setText(document.getElementById("kpiUploaded"), fmtBytes(smooth.uploadedBytes));
      setText(
        document.getElementById("kpiRatio"),
        smooth.downloadedBytes > 0 ? (smooth.uploadedBytes / smooth.downloadedBytes).toFixed(2) : "0.00"
      );

      // Smoothly interpolate torrent rows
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
        const vis = getStatusVisual(t);
        const targetGlow = st.pct > 0.2 ? `0 0 10px ${vis.color}` : "none";
        if (refs.fill.style.boxShadow !== targetGlow) refs.fill.style.boxShadow = targetGlow;

        const pctStr = st.pct >= 99.95 ? "100%" : (st.pct > 0 && st.pct < 1 ? `${st.pct.toFixed(1)}%` : `${Math.round(st.pct)}%`);
        setText(refs.pctText, pctStr);
        refs.track.title = `${st.pct.toFixed(1)}%`;
        setText(refs.speedCell, formatTorrentSpeed(t, st.downBps, st.upBps));
      }

      // Smoothly interpolate peer bars when Peers tab is open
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

      // Append smooth sample to timeline (~60 Hz max)
      if (now - smooth.lastSamplePush >= 16) {
        smooth.timeline.push({
          t: now,
          down: smooth.downBps,
          up: smooth.upBps,
        });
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
      state.snapshot = data.snapshot;
      state.config = data.config;
      state.appMeta = data.app;

      if (firstLoad) {
        applyCssTheme(state.config);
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
