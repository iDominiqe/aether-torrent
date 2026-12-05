(() => {
  const CHART_COLORS = [
    "#5ac8fa", "#4ade80", "#a78bfa", "#f472b6",
    "#fbbf24", "#60a5fa", "#fb923c", "#2dd4bf"
  ];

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

  // Window drag & resize bindings
  const dragEl = document.getElementById("titlebarDrag");
  dragEl.addEventListener("mousedown", (e) => {
    if (e.target.closest("input")) return;
    if (e.button === 0) postIpc("drag");
  });
  dragEl.addEventListener("dblclick", (e) => {
    if (e.target.closest("input")) return;
    postIpc("toggle_maximize");
  });

  document.querySelectorAll("[data-dir]").forEach((el) => {
    el.addEventListener("mousedown", (e) => {
      if (e.button === 0) postIpc(`resize:${el.dataset.dir}`);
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
    drawCharts();
  }

  document.querySelectorAll(".tab-btn").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.dataset.tab));
  });

  // Splitter dragging
  const splitter = document.getElementById("deckSplitter");
  let splitting = false;
  splitter.addEventListener("mousedown", (e) => {
    if (e.button === 0) splitting = true;
  });
  window.addEventListener("mousemove", (e) => {
    if (!splitting) return;
    const h = Math.max(175, Math.min(window.innerHeight - 190, window.innerHeight - e.clientY - 2));
    deck.classList.remove("collapsed");
    deck.style.height = `${h}px`;
    drawCharts();
  });
  window.addEventListener("mouseup", () => { splitting = false; });

  // Speed curve & peer mode buttons
  document.getElementById("btnCurveDown").addEventListener("click", () => {
    state.showDown = !state.showDown;
    document.getElementById("btnCurveDown").classList.toggle("active-down", state.showDown);
    drawSpeedChart();
  });
  document.getElementById("btnCurveUp").addEventListener("click", () => {
    state.showUp = !state.showUp;
    document.getElementById("btnCurveUp").classList.toggle("active-up", state.showUp);
    drawSpeedChart();
  });

  document.getElementById("btnModeCountry").addEventListener("click", () => {
    state.peerMode = "country";
    document.getElementById("btnModeCountry").classList.add("active");
    document.getElementById("btnModeIp").classList.remove("active");
    drawSankeyChart();
  });
  document.getElementById("btnModeIp").addEventListener("click", () => {
    state.peerMode = "ip";
    document.getElementById("btnModeIp").classList.add("active");
    document.getElementById("btnModeCountry").classList.remove("active");
    drawSankeyChart();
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

  function renderAll() {
    const snap = state.snapshot;
    if (!snap) return;

    // Sidebar status & counts
    const dot = document.getElementById("statusDot");
    const stText = document.getElementById("statusText");
    dot.className = "status-dot";
    if (snap.init_error) {
      dot.classList.add("error");
      stText.textContent = "Ошибка движка";
    } else if (!snap.ready) {
      stText.textContent = "Запуск сессии...";
    } else {
      dot.classList.add("ready");
      const parts = [];
      if (snap.dht_enabled) parts.push("DHT");
      if (snap.utp_enabled) parts.push("uTP");
      stText.textContent = parts.length ? `${parts.join(" · ")} активны` : "Трекеры активны";
    }

    ["all", "active", "completed", "paused", "error"].forEach((key) => {
      const el = document.querySelector(`[data-count="${key}"]`);
      if (el) el.textContent = snap.torrents.filter((t) => matchesFilter(t, key)).length;
    });

    // Validate selectedId
    let selected = getSelectedTorrent();
    if (state.selectedId !== null && !selected) {
      state.selectedId = null;
      if (state.activeTab === "files" || state.activeTab === "info") switchTab("speed");
    }

    // Torrent List
    const listEl = document.getElementById("torrentList");
    const emptyEl = document.getElementById("emptyState");
    const filtered = snap.torrents.filter((t) => {
      if (!matchesFilter(t, state.filter)) return false;
      if (!state.search) return true;
      return t.name.toLowerCase().includes(state.search) || t.info_hash.toLowerCase().includes(state.search);
    });

    if (snap.torrents.length === 0) {
      listEl.innerHTML = "";
      document.getElementById("emptyTitle").textContent = snap.ready ? "Нет активных загрузок" : "Запуск BitTorrent-сессии...";
      emptyEl.classList.remove("hidden");
    } else {
      emptyEl.classList.add("hidden");
      listEl.innerHTML = "";
      filtered.forEach((t) => {
        const row = document.createElement("div");
        const isPaused = t.status === "paused";
        row.className = `torrent-row${state.selectedId === t.id ? " selected" : ""}${isPaused ? " paused" : ""}`;

        let glyph = "↓";
        let color = "var(--accent)";
        if (t.status === "seeding") { glyph = "↑"; color = "var(--success)"; }
        else if (t.status === "paused") { glyph = "⏸"; color = "var(--text-secondary)"; }
        else if (t.status === "initializing") { glyph = "◌"; color = "var(--warning)"; }
        else if (t.status === "error") { glyph = "!"; color = "var(--danger)"; }

        const pct = Math.max(0, Math.min(100, (t.progress_fraction || 0) * 100));
        const sizeStr = t.total_bytes > 0 ? fmtBytes(t.total_bytes) : "—";
        const etaStr = t.error_message ? "Ошибка" : t.eta_label;
        const glow = pct > 0.2 ? `box-shadow: 0 0 10px ${color};` : "";

        row.innerHTML = `
          <div class="cell-name" title="${escHtml(t.name)}">
            <span class="row-glyph" style="color:${color}">${glyph}</span>
            <span class="row-title">${escHtml(t.name)}</span>
          </div>
          <div class="progress-track" title="${pct.toFixed(1)}%">
            <div class="progress-fill" style="width:${pct.toFixed(2)}%;background:${color};${glow}"></div>
          </div>
          <div class="num cell-primary">${sizeStr}</div>
          <div class="num ${t.error_message ? "cell-error" : "cell-muted"}">${escHtml(etaStr)}</div>
          <div class="num cell-muted">${t.peers_seeders}</div>
          <div class="num cell-muted">${t.peers_live}</div>
        `;

        row.addEventListener("click", () => {
          state.selectedId = state.selectedId === t.id ? null : t.id;
          if (state.selectedId === null && (state.activeTab === "files" || state.activeTab === "info")) {
            switchTab("speed");
          }
          renderAll();
        });

        row.addEventListener("dblclick", () => {
          api("/api/system/open-file", "POST", { path: resolveTorrentTarget(t) })
            .then((r) => { if (!r.ok && r.message) showToast(r.message, true); });
        });

        row.addEventListener("contextmenu", (e) => {
          e.preventDefault();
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

        listEl.appendChild(row);
      });
    }

    // Inspector Deck header & KPIs
    const peerCount = selected ? selected.peers.length : snap.all_peers.length;
    document.getElementById("tabPeerCount").textContent = peerCount;
    document.getElementById("tabFilesBtn").classList.toggle("hidden", !selected);
    document.getElementById("tabInfoBtn").classList.toggle("hidden", !selected);
    document.getElementById("btnResetScope").classList.toggle("hidden", !selected);
    const scopeEl = document.getElementById("selectedScopeTitle");
    if (selected) {
      document.getElementById("tabFileCount").textContent = selected.files.length;
      scopeEl.textContent = `—  ${selected.name}`;
      scopeEl.classList.remove("hidden");
    } else {
      scopeEl.classList.add("hidden");
    }

    renderKpis(snap, selected);
    renderPeerCards(snap, selected);
    if (selected) {
      renderFilesTab(selected);
      renderInfoTab(selected);
    }
    drawCharts();
  }

  function renderKpis(snap, selected) {
    const down = selected ? selected.download_speed_bps : snap.total_download_bps;
    const up = selected ? selected.upload_speed_bps : snap.total_upload_bps;
    const dl = selected
      ? selected.progress_bytes
      : snap.torrents.reduce((s, t) => s + t.progress_bytes, 0);
    const ul = selected
      ? selected.uploaded_bytes
      : snap.torrents.reduce((s, t) => s + t.uploaded_bytes, 0);
    const seeds = selected
      ? selected.peers_seeders
      : snap.torrents.reduce((s, t) => s + t.peers_seeders, 0);
    const peers = selected
      ? selected.peers_live
      : snap.torrents.reduce((s, t) => s + t.peers_live, 0);
    const countries = selected ? selected.countries.length : snap.all_countries.length;

    document.getElementById("kpiDownSpeed").textContent = `↓ ${fmtSpeed(down)}`;
    document.getElementById("kpiUpSpeed").textContent = `↑ ${fmtSpeed(up)}`;
    document.getElementById("kpiSeeds").textContent = String(seeds);
    document.getElementById("kpiRatio").textContent = dl > 0 ? (ul / dl).toFixed(2) : "0.00";
    document.getElementById("kpiDownloaded").textContent = fmtBytes(dl);
    document.getElementById("kpiUploaded").textContent = fmtBytes(ul);
    document.getElementById("kpiPeersCountries").textContent = `${peers} / ${countries}`;
    document.getElementById("kpiLastLabel").textContent = selected ? "Осталось" : "Активно";
    document.getElementById("kpiLastValue").textContent = selected
      ? selected.eta_label
      : (snap.torrents.length ? `${snap.torrents.length} торр.` : "—");
  }

  function renderPeerCards(snap, selected) {
    const peers = selected ? selected.peers : snap.all_peers;
    const countries = selected ? selected.countries : snap.all_countries;
    document.getElementById("peersSummary").textContent =
      `Подключено: ${peers.length}  •  Стран: ${countries.length}`;

    const container = document.getElementById("peerList");
    container.innerHTML = "";
    const maxSpeed = Math.max(1, ...peers.map((p) => p.download_speed_bps));

    peers.slice(0, 80).forEach((p, idx) => {
      const color = CHART_COLORS[idx % CHART_COLORS.length];
      const place = p.city ? `${p.country_name}, ${p.city}` : p.country_name;
      const sub = p.isp ? `${place} · ${p.isp}` : place;
      const pct = p.download_speed_bps > 0 ? Math.max(6, (p.download_speed_bps / maxSpeed) * 100) : 0;

      const card = document.createElement("div");
      card.className = "peer-card";
      card.title = `${p.addr}\nКлиент: ${p.client_name || "-"}\nПолучено: ${fmtBytes(p.fetched_bytes)} · Отдано: ${fmtBytes(p.uploaded_bytes)}\n(ПКМ — скопировать адрес)`;
      card.innerHTML = `
        <span class="cc-badge" style="color:${color};background:${color}22;border-color:${color}66">${escHtml(p.country_code)}</span>
        <div class="peer-meta">
          <div class="peer-ip-line">
            <span>${escHtml(p.ip)}</span>
            ${p.protocol ? `<span class="peer-proto">${escHtml(p.protocol)}</span>` : ""}
          </div>
          <div class="peer-sub">${escHtml(sub)}</div>
        </div>
        <div class="peer-speed-col">
          <span style="color:${p.download_speed_bps > 0 ? "var(--accent)" : "var(--text-secondary)"}">↓ ${fmtSpeed(p.download_speed_bps)}</span>
          <div class="peer-mini-bar"><div class="peer-mini-fill" style="width:${pct.toFixed(1)}%;background:${color}"></div></div>
        </div>
      `;

      card.addEventListener("contextmenu", (e) => {
        e.preventDefault();
        openContextMenu(e.clientX, e.clientY, [
          {
            label: "📋  Копировать IP:Порт",
            action: () => api("/api/system/copy", "POST", { text: p.addr }).then(() => showToast("Адрес пира скопирован"))
          },
          {
            label: "📋  Копировать IP",
            action: () => api("/api/system/copy", "POST", { text: p.ip }).then(() => showToast("IP пира скопирован"))
          }
        ]);
      });

      container.appendChild(card);
    });
  }

  function renderFilesTab(torrent) {
    const list = document.getElementById("filesList");
    const selectedCount = torrent.files.filter((f) => f.included).length;
    document.getElementById("filesSummary").textContent =
      `Выбрано: ${selectedCount} из ${torrent.files.length}  (ПКМ по файлу — открыть или показать в папке)`;

    list.innerHTML = "";
    if (!torrent.files.length) {
      list.innerHTML = `<div class="pane-meta" style="padding:18px;text-align:center;">Ожидание получения списка файлов от пиров...</div>`;
      return;
    }

    const sep = torrent.output_folder.includes("\\") ? "\\" : "/";
    const base = torrent.output_folder.endsWith(sep) ? torrent.output_folder : `${torrent.output_folder}${sep}`;

    torrent.files.forEach((f) => {
      const fullPath = `${base}${f.name}`;
      const pct = f.length > 0 ? Math.min(100, (f.downloaded_bytes / f.length) * 100) : (f.included ? 100 : 0);
      const row = document.createElement("div");
      row.className = `file-row${f.included ? "" : " excluded"}`;
      row.innerHTML = `
        <input type="checkbox" ${f.included ? "checked" : ""} />
        <span class="file-name" title="${escHtml(f.name)}">${escHtml(f.name)}</span>
        <span class="num cell-muted">${fmtBytes(f.length)}</span>
        <div class="progress-track"><div class="progress-fill" style="width:${pct.toFixed(1)}%;background:${pct >= 99.9 ? "var(--success)" : "var(--accent)"}"></div></div>
        <span class="num cell-muted">${pct.toFixed(0)}%</span>
      `;

      const cb = row.querySelector("input");
      cb.addEventListener("change", () => {
        const next = torrent.files
          .filter((item) => (item.index === f.index ? cb.checked : item.included))
          .map((item) => item.index);
        api(`/api/torrent/${torrent.id}/files`, "POST", { included_indices: next }).then(refreshState);
      });

      row.addEventListener("dblclick", () => {
        api("/api/system/open-file", "POST", { path: fullPath })
          .then((r) => { if (!r.ok && r.message) showToast(r.message, true); });
      });

      row.addEventListener("contextmenu", (e) => {
        e.preventDefault();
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
            label: f.included ? "✕  Исключить из загрузки" : "✓  Включить в загрузку",
            action: () => {
              const next = torrent.files
                .filter((item) => (item.index === f.index ? !f.included : item.included))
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

      list.appendChild(row);
    });
  }

  function renderInfoTab(t) {
    const grid = document.getElementById("infoGrid");
    const protoList = (state.appMeta?.protocols || []).map((p) => `<span class="proto-chip">${escHtml(p)}</span>`).join("");
    grid.innerHTML = `
      <div class="info-key">Статус</div><div class="info-val">${escHtml(t.status_label)}</div>
      <div class="info-key">Папка сохранения</div>
      <div class="info-val">
        <span>${escHtml(t.output_folder)}</span>
        <button id="infoOpenDirBtn" class="mini-ghost">Открыть</button>
      </div>
      <div class="info-key">InfoHash</div>
      <div class="info-val">
        <code>${escHtml(t.info_hash)}</code>
        <button id="infoCopyHashBtn" class="mini-ghost">Копировать</button>
        <button id="infoCopyMagnetBtn" class="mini-ghost">Magnet</button>
      </div>
      <div class="info-key">Скачано / Отдано</div><div class="info-val">${fmtBytes(t.progress_bytes)} / ${fmtBytes(t.uploaded_bytes)}</div>
      <div class="info-key">Частей / Пиров</div><div class="info-val">${t.total_pieces} частей • ${t.peers_live} подкл. / ${t.peers_seeders} сидов / ${t.peers_seen} всего</div>
      <div class="info-key">Протоколы</div><div class="info-val"><div class="protocol-pills">${protoList}</div></div>
      ${t.error_message ? `<div class="info-key" style="color:var(--danger)">Ошибка</div><div class="info-val" style="color:var(--danger)">${escHtml(t.error_message)}</div>` : ""}
    `;
    document.getElementById("infoOpenDirBtn").onclick = () => api("/api/system/open-folder", "POST", { path: t.output_folder });
    document.getElementById("infoCopyHashBtn").onclick = () => api("/api/system/copy", "POST", { text: t.info_hash }).then(() => showToast("InfoHash скопирован"));
    document.getElementById("infoCopyMagnetBtn").onclick = () => api("/api/system/copy", "POST", { text: `magnet:?xt=urn:btih:${t.info_hash}` }).then(() => showToast("Magnet-ссылка скопирована"));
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

  function drawSpeedChart() {
    if (state.activeTab !== "speed" || !state.snapshot) return;
    const canvas = document.getElementById("speedCanvas");
    const { ctx, w, h } = fitCanvas(canvas);
    ctx.clearRect(0, 0, w, h);
    if (w < 40 || h < 40) return;

    const selected = getSelectedTorrent();
    const history = selected ? selected.speed_history : state.snapshot.speed_history;
    if (!history || history.length < 2) return;

    const styles = getComputedStyle(document.documentElement);
    const colDown = styles.getPropertyValue("--accent").trim() || "#5ac8fa";
    const colUp = styles.getPropertyValue("--accent-violet").trim() || "#a78bfa";
    const colGrid = styles.getPropertyValue("--border-subtle").trim();
    const colText = styles.getPropertyValue("--text-secondary").trim();

    // Subtle horizontal gridlines
    ctx.strokeStyle = colGrid;
    ctx.lineWidth = 1;
    [0.25, 0.5, 0.75].forEach((f) => {
      const y = Math.round(h - h * f) + 0.5;
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(w, y);
      ctx.stroke();
    });

    const peak = Math.max(
      64 * 1024,
      ...history.map((p) => Math.max(state.showDown ? p.down_bps : 0, state.showUp ? p.up_bps : 0))
    );
    const scaleMax = peak * 1.18;

    ctx.fillStyle = colText;
    ctx.font = "10.5px Segoe UI, sans-serif";
    ctx.fillText(`Пик: ${fmtSpeed(peak)}`, 10, 16);

    function drawSpline(extractor, color) {
      const padTop = 22;
      const padBot = 10;
      const usableH = Math.max(12, h - padTop - padBot);
      const pts = history.map((p, idx) => ({
        x: (idx / (history.length - 1)) * w,
        y: h - padBot - (Math.min(1, extractor(p) / scaleMax) * usableH)
      }));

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

      // Stroke with neon glow
      ctx.strokeStyle = color;
      ctx.lineWidth = 2;
      ctx.shadowColor = color;
      ctx.shadowBlur = 12;
      ctx.stroke();

      // Vertical gradient fill
      ctx.shadowBlur = 0;
      ctx.lineTo(last.x, h);
      ctx.lineTo(pts[0].x, h);
      ctx.closePath();
      const grad = ctx.createLinearGradient(0, padTop, 0, h);
      grad.addColorStop(0, `${color}48`);
      grad.addColorStop(1, `${color}00`);
      ctx.fillStyle = grad;
      ctx.fill();

      // Glowing live endpoint
      ctx.beginPath();
      ctx.arc(last.x - 3, last.y, 4.5, 0, Math.PI * 2);
      ctx.fillStyle = color;
      ctx.shadowColor = color;
      ctx.shadowBlur = 14;
      ctx.fill();
      ctx.beginPath();
      ctx.arc(last.x - 3, last.y, 2, 0, Math.PI * 2);
      ctx.fillStyle = "#ffffff";
      ctx.fill();
      ctx.restore();
    }

    if (state.showUp) drawSpline((p) => p.up_bps, colUp);
    if (state.showDown) drawSpline((p) => p.down_bps, colDown);
  }

  function buildSankeyNodes(selected) {
    const snap = state.snapshot;
    const peers = selected ? selected.peers : snap.all_peers;
    const countries = selected ? selected.countries : snap.all_countries;

    if (state.peerMode === "country") {
      const take = countries.length > 6 ? 5 : countries.length;
      const list = countries.slice(0, take).map((c) => ({
        badge: c.country_code,
        title: c.country_name,
        sub: `${Math.round(c.share_fraction * 100)}% · ${c.download_speed_bps > 0 ? fmtSpeed(c.download_speed_bps) : fmtBytes(c.downloaded_bytes)}`,
        share: c.share_fraction,
        speed: c.download_speed_bps,
        bytes: c.downloaded_bytes,
        tooltip: `${c.country_name} [${c.country_code}]\nПиров: ${c.peer_count}\nСкорость: ↓ ${fmtSpeed(c.download_speed_bps)}\nСкачано: ${fmtBytes(c.downloaded_bytes)}${c.sample_ips.length ? `\nIP: ${c.sample_ips.join(", ")}` : ""}`
      }));
      if (countries.length > take) {
        const rest = countries.slice(take);
        const share = rest.reduce((s, c) => s + c.share_fraction, 0);
        const speed = rest.reduce((s, c) => s + c.download_speed_bps, 0);
        const bytes = rest.reduce((s, c) => s + c.downloaded_bytes, 0);
        const pcount = rest.reduce((s, c) => s + c.peer_count, 0);
        list.push({
          badge: "+",
          title: `Другие (${rest.length})`,
          sub: `${Math.round(share * 100)}% · ${pcount} пиров`,
          share,
          speed,
          bytes,
          tooltip: `Ещё ${rest.length} стран\nПиров: ${pcount}\nСкорость: ↓ ${fmtSpeed(speed)}\nСкачано: ${fmtBytes(bytes)}`
        });
      }
      return list;
    }

    const totSpeed = peers.reduce((s, p) => s + p.download_speed_bps, 0);
    const totBytes = peers.reduce((s, p) => s + p.fetched_bytes, 0);
    return peers.slice(0, 6).map((p) => {
      const share = totSpeed > 0
        ? p.download_speed_bps / totSpeed
        : totBytes > 0
          ? p.fetched_bytes / totBytes
          : 1 / Math.max(1, Math.min(6, peers.length));
      return {
        badge: p.country_code,
        title: p.ip,
        sub: `${Math.round(share * 100)}% · ${p.download_speed_bps > 0 ? fmtSpeed(p.download_speed_bps) : fmtBytes(p.fetched_bytes)}`,
        share,
        speed: p.download_speed_bps,
        bytes: p.fetched_bytes,
        tooltip: `${p.addr} (${p.country_name}${p.city ? `, ${p.city}` : ""})\nПровайдер: ${p.isp || "-"}\nКлиент: ${p.client_name || "-"}\nСкорость: ↓ ${fmtSpeed(p.download_speed_bps)}\nСкачано: ${fmtBytes(p.fetched_bytes)}`
      };
    });
  }

  function cubicPt(p0, p1, p2, p3, t) {
    const u = 1 - t;
    return u * u * u * p0 + 3 * u * u * t * p1 + 3 * u * t * t * p2 + t * t * t * p3;
  }

  function drawSankeyChart(nowMs = performance.now()) {
    if (state.activeTab !== "peers" || !state.snapshot) return;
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

    const nodes = buildSankeyNodes(selected);
    const styles = getComputedStyle(document.documentElement);
    const colText = styles.getPropertyValue("--text-primary").trim();
    const colMuted = styles.getPropertyValue("--text-secondary").trim();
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

    // Target destination bar on the right
    ctx.save();
    ctx.fillStyle = colAccent;
    ctx.shadowColor = colAccent;
    ctx.shadowBlur = 10;
    ctx.beginPath();
    ctx.roundRect(xDst, dstTop, 6, dstH, 3);
    ctx.fill();
    ctx.restore();

    const targetLabel = selected ? selected.name : "Ваш клиент";
    const targetSpeed = selected ? selected.download_speed_bps : state.snapshot.total_download_bps;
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

      // Smooth Cubic Bezier Sankey Ribbon
      const dx = (xDst - (xSrc + 5)) * 0.48;
      const xStart = xSrc + 5;
      const grad = ctx.createLinearGradient(xStart, 0, xDst, 0);
      grad.addColorStop(0, `${color}${hovered ? "78" : "40"}`);
      grad.addColorStop(1, `${colAccent}${hovered ? "66" : "30"}`);

      ctx.beginPath();
      ctx.moveTo(xStart, y0);
      ctx.bezierCurveTo(xStart + dx, y0, xDst - dx, dy0, xDst, dy0);
      ctx.lineTo(xDst, dy1);
      ctx.bezierCurveTo(xDst - dx, dy1, xStart + dx, y1, xStart, y1);
      ctx.closePath();
      ctx.fillStyle = grad;
      ctx.fill();

      // Animated flowing data particles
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

      // Source bar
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

      // Left country/IP label strictly clipped before xSrc
      ctx.save();
      ctx.beginPath();
      ctx.rect(0, y0 - 4, xSrc - 8, srcH + 8);
      ctx.clip();

      const midY = (y0 + y1) * 0.5;
      ctx.fillStyle = `${color}28`;
      ctx.strokeStyle = `${color}80`;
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

  function drawCharts() {
    drawSpeedChart();
    drawSankeyChart();
  }

  // Smooth 60fps animation loop for Sankey particles while Peers tab is visible
  function animLoop(now) {
    if (state.activeTab === "peers" && !deck.classList.contains("collapsed") && state.snapshot) {
      drawSankeyChart(now);
    }
    requestAnimationFrame(animLoop);
  }
  requestAnimationFrame(animLoop);

  window.addEventListener("resize", drawCharts);

  async function refreshState() {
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
    }
  }

  refreshState();
  setInterval(refreshState, 250);
})();
