(() => {
  const FAVS_KEY = "aether_iptv_favs_v1";
  const LAST_PL_KEY = "aether_iptv_last_pl_v1";

  const iptvState = {
    loadedOnce: false,
    playlists: [],
    activePlaylistId: "",
    epgUrl: "",
    channels: [],
    groups: [],
    activeGroup: "all",
    search: "",
    favOnly: false,
    epgMap: new Map(),
    selectedChannelId: "",
    refreshTimer: null,
  };

  function escHtml(s) {
    return String(s ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  async function apiJson(url, method = "GET", body = null) {
    const opts = { method, headers: {} };
    if (body !== null) {
      opts.headers["Content-Type"] = "application/json";
      opts.body = JSON.stringify(body);
    }
    const resp = await fetch(url, opts);
    return resp.json();
  }

  function toast(msg, err = false) {
    if (window.AetherWatch?.showToast) window.AetherWatch.showToast(msg, err);
  }

  function loadFavs() {
    try {
      const arr = JSON.parse(localStorage.getItem(FAVS_KEY) || "[]");
      return new Set(Array.isArray(arr) ? arr : []);
    } catch {
      return new Set();
    }
  }

  function saveFavs(set) {
    try {
      localStorage.setItem(FAVS_KEY, JSON.stringify([...set]));
    } catch {}
  }

  function fmtTimeHm(unixSec) {
    const d = new Date(unixSec * 1000);
    return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  }

  function getNowNext(chId) {
    const list = iptvState.epgMap.get(chId);
    if (!list || !list.length) return { now: null, next: null, pct: 0 };
    const nowSec = Math.floor(Date.now() / 1000);
    let nowProg = null;
    let nextProg = null;
    for (let i = 0; i < list.length; i++) {
      const p = list[i];
      if (p.start_ts <= nowSec && p.stop_ts > nowSec) {
        nowProg = p;
        nextProg = list[i + 1] || null;
        break;
      }
      if (p.start_ts > nowSec) {
        nextProg = p;
        break;
      }
    }
    let pct = 0;
    if (nowProg && nowProg.stop_ts > nowProg.start_ts) {
      pct = Math.min(100, Math.max(0, ((nowSec - nowProg.start_ts) / (nowProg.stop_ts - nowProg.start_ts)) * 100));
    }
    return { now: nowProg, next: nextProg, pct };
  }

  async function ensureLoaded() {
    if (iptvState.loadedOnce) return;
    iptvState.loadedOnce = true;
    await loadPlaylists();
    if (!iptvState.refreshTimer) {
      iptvState.refreshTimer = setInterval(() => {
        if (!document.getElementById("iptvSection").classList.contains("hidden")) {
          renderChannels();
        }
      }, 30000);
    }
  }

  async function loadPlaylists(selectId = null) {
    const res = await apiJson("/api/iptv/playlists");
    if (!res.ok) return;
    const all = [...(res.custom || []), ...(res.presets || [])];
    iptvState.playlists = all;

    const sel = document.getElementById("iptvPlaylistSelect");
    sel.innerHTML = "";
    if (res.custom && res.custom.length) {
      const og = document.createElement("optgroup");
      og.label = "Мои плейлисты";
      for (const p of res.custom) {
        const opt = document.createElement("option");
        opt.value = p.id;
        opt.textContent = p.name;
        og.appendChild(opt);
      }
      sel.appendChild(og);
    }
    if (res.presets && res.presets.length) {
      const og = document.createElement("optgroup");
      og.label = "Готовые открытые плейлисты";
      for (const p of res.presets) {
        const opt = document.createElement("option");
        opt.value = p.id;
        opt.textContent = p.name;
        og.appendChild(opt);
      }
      sel.appendChild(og);
    }

    let savedId = selectId || "";
    if (!savedId) {
      try {
        savedId = localStorage.getItem(LAST_PL_KEY) || "";
        if (savedId === "preset_rus") savedId = "preset_ru_hd";
      } catch {}
    }
    const chosen = all.find((x) => x.id === savedId) || all[0];
    if (chosen) {
      sel.value = chosen.id;
      iptvState.activePlaylistId = chosen.id;
      updateDeletePlBtn();
      await loadChannels(chosen.id);
    }
  }

  function updateDeletePlBtn() {
    const isCustom = iptvState.activePlaylistId && !iptvState.activePlaylistId.startsWith("preset_");
    document.getElementById("btnIptvDeletePl").classList.toggle("hidden", !isCustom);
  }

  async function loadChannels(plId) {
    try {
      localStorage.setItem(LAST_PL_KEY, plId);
    } catch {}
    const statusEl = document.getElementById("iptvStatusText");
    const listEl = document.getElementById("iptvChannelList");
    statusEl.textContent = "Загрузка списка каналов...";
    listEl.innerHTML = "";
    iptvState.activeGroup = "all";
    iptvState.epgMap.clear();
    document.getElementById("iptvEpgPanel").classList.add("hidden");

    const res = await apiJson(`/api/iptv/channels?id=${encodeURIComponent(plId)}`);
    if (!res.ok) {
      statusEl.textContent = res.message || "Не удалось загрузить плейлист";
      return;
    }

    iptvState.channels = res.channels || [];
    iptvState.groups = res.groups || [];
    iptvState.epgUrl = res.detected_epg_url || "";
    renderGroups();
    renderChannels();
    statusEl.textContent = `Каналов: ${iptvState.channels.length} · Загрузка телепрограммы (EPG)...`;

    await fetchEpgForChannels();
  }

  async function fetchEpgForChannels() {
    const statusEl = document.getElementById("iptvStatusText");
    if (!iptvState.channels.length || !iptvState.epgUrl) {
      statusEl.textContent = `Каналов: ${iptvState.channels.length}`;
      return;
    }
    const payload = {
      epg_url: iptvState.epgUrl,
      channels: iptvState.channels.slice(0, 350).map((c) => ({
        key: c.id,
        tvg_id: c.tvg_id || "",
        tvg_name: c.tvg_name || "",
        name: c.name || "",
      })),
    };
    try {
      const res = await apiJson("/api/iptv/epg/match", "POST", payload);
      if (res.ok && res.programs) {
        iptvState.epgMap = new Map(Object.entries(res.programs));
        const matchedCount = iptvState.epgMap.size;
        statusEl.textContent = `Каналов: ${iptvState.channels.length} · EPG для ${matchedCount} каналов`;
        renderChannels();
        if (iptvState.selectedChannelId) {
          const ch = iptvState.channels.find((x) => x.id === iptvState.selectedChannelId);
          if (ch) renderEpgPanel(ch);
        }
      } else {
        statusEl.textContent = `Каналов: ${iptvState.channels.length} · ${res.message || "EPG недоступен"}`;
      }
    } catch {
      statusEl.textContent = `Каналов: ${iptvState.channels.length} · EPG не загружен`;
    }
  }

  function renderGroups() {
    const bar = document.getElementById("iptvGroupBar");
    bar.innerHTML = "";
    const allBtn = document.createElement("button");
    allBtn.type = "button";
    allBtn.className = `watch-cat-btn${iptvState.activeGroup === "all" ? " active" : ""}`;
    allBtn.textContent = `Все (${iptvState.channels.length})`;
    allBtn.addEventListener("click", () => {
      iptvState.activeGroup = "all";
      renderGroups();
      renderChannels();
    });
    bar.appendChild(allBtn);

    for (const grp of iptvState.groups.slice(0, 26)) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `watch-cat-btn${iptvState.activeGroup === grp ? " active" : ""}`;
      btn.textContent = grp;
      btn.addEventListener("click", () => {
        iptvState.activeGroup = grp;
        renderGroups();
        renderChannels();
      });
      bar.appendChild(btn);
    }
  }

  function getFilteredChannels() {
    const q = iptvState.search.trim().toLowerCase();
    const favs = loadFavs();
    return iptvState.channels.filter((ch) => {
      if (iptvState.favOnly && !favs.has(ch.id)) return false;
      if (iptvState.activeGroup !== "all" && ch.group !== iptvState.activeGroup) return false;
      if (q && !(ch.name || "").toLowerCase().includes(q) && !(ch.group || "").toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  }

  function buildCatchupUrl(ch, prog) {
    if (!prog || !ch) return null;
    const utcStart = Math.floor(prog.start_ts);
    const utcEnd = Math.floor(prog.stop_ts);
    const duration = Math.max(60, utcEnd - utcStart);
    if (ch.catchup_source) {
      return ch.catchup_source
        .replace(/\$\{start\}|\{start\}|\{utc\}/gi, String(utcStart))
        .replace(/\$\{end\}|\{end\}|\{lutc\}/gi, String(utcEnd))
        .replace(/\$\{duration\}|\{duration\}/gi, String(duration));
    }
    if (ch.catchup === "append" || ch.timeshift > 0) {
      const sep = ch.url.includes("?") ? "&" : "?";
      return `${ch.url}${sep}utc=${utcStart}&lutc=${Math.floor(Date.now() / 1000)}`;
    }
    return null;
  }

  function playChannel(ch, customStreamUrl = null, suffix = "") {
    iptvState.selectedChannelId = ch.id;
    renderChannels();
    renderEpgPanel(ch);

    const list = getFilteredChannels();
    const entries = list.map((c, idx) => ({
      index: idx,
      name: c.name,
      stream_url: c.is_hls
        ? `/api/iptv/proxy?url=${encodeURIComponent(c.url)}`
        : `/api/iptv/live?url=${encodeURIComponent(c.url)}`,
      fallback_live_url: `/api/iptv/live?url=${encodeURIComponent(c.url)}`,
      fallback_transcode_url: `/api/iptv/live?url=${encodeURIComponent(c.url)}&transcode=1`,
      raw_url: c.url,
      is_hls: c.is_hls,
      is_live: true,
    }));

    let idx = list.findIndex((c) => c.id === ch.id);
    if (idx < 0) idx = 0;

    if (customStreamUrl && entries[idx]) {
      entries[idx].stream_url = customStreamUrl.includes(".m3u8")
        ? `/api/iptv/proxy?url=${encodeURIComponent(customStreamUrl)}`
        : `/api/iptv/live?url=${encodeURIComponent(customStreamUrl)}`;
      entries[idx].fallback_live_url = `/api/iptv/live?url=${encodeURIComponent(customStreamUrl)}`;
      entries[idx].fallback_transcode_url = `/api/iptv/live?url=${encodeURIComponent(customStreamUrl)}&transcode=1`;
      entries[idx].is_hls = customStreamUrl.includes(".m3u8");
      entries[idx].name = suffix ? `${ch.name} (${suffix})` : ch.name;
    }

    if (window.AetherWatch?.playIptvPlaylist) {
      window.AetherWatch.playIptvPlaylist(entries, idx);
    }
  }

  function renderEpgPanel(ch) {
    const panel = document.getElementById("iptvEpgPanel");
    const titleEl = document.getElementById("iptvEpgChTitle");
    const subEl = document.getElementById("iptvEpgChSub");
    const listEl = document.getElementById("iptvEpgSchedule");

    titleEl.textContent = ch.name;
    subEl.textContent = ch.group || "ТВ";
    panel.classList.remove("hidden");

    const progs = iptvState.epgMap.get(ch.id) || [];
    if (!progs.length) {
      listEl.innerHTML = `<div class="watch-status-text">Программа передач для этого канала не найдена.</div>`;
      return;
    }

    const nowSec = Math.floor(Date.now() / 1000);
    listEl.innerHTML = "";
    let nowRow = null;
    for (const p of progs) {
      const isNow = p.start_ts <= nowSec && p.stop_ts > nowSec;
      const isPast = p.stop_ts <= nowSec;
      const row = document.createElement("div");
      row.className = `iptv-epg-row${isNow ? " now" : ""}`;
      const catchUrl = isPast ? buildCatchupUrl(ch, p) : null;
      row.innerHTML = `
        <div class="iptv-epg-row-time">
          <span>${fmtTimeHm(p.start_ts)} – ${fmtTimeHm(p.stop_ts)}${isNow ? " · СЕЙЧАС" : ""}</span>
          ${catchUrl ? `<button class="mini-ghost iptv-catch-btn" type="button">▶ Архив</button>` : ""}
        </div>
        <div>${escHtml(p.title)}</div>
        ${p.desc ? `<div class="watch-card-sub">${escHtml(p.desc.slice(0, 140))}</div>` : ""}
      `;
      if (catchUrl) {
        row.querySelector(".iptv-catch-btn").addEventListener("click", (e) => {
          e.stopPropagation();
          playChannel(ch, catchUrl, p.title);
        });
      }
      if (isNow) nowRow = row;
      listEl.appendChild(row);
    }
    if (nowRow) {
      nowRow.scrollIntoView({ block: "center" });
    }
  }

  function renderChannels() {
    const listEl = document.getElementById("iptvChannelList");
    const filtered = getFilteredChannels();
    const favs = loadFavs();
    listEl.innerHTML = "";

    if (!filtered.length) {
      listEl.innerHTML = `<div class="watch-status-text">Каналы не найдены под выбранный фильтр.</div>`;
      return;
    }

    for (const ch of filtered.slice(0, 300)) {
      const card = document.createElement("div");
      card.className = `iptv-ch-card${ch.id === iptvState.selectedChannelId ? " active" : ""}`;
      const epg = getNowNext(ch.id);
      const isFav = favs.has(ch.id);
      const initial = escHtml((ch.name || "?").trim().charAt(0).toUpperCase() || "T");

      card.innerHTML = `
        <div class="iptv-ch-head">
          ${ch.logo
            ? `<img class="iptv-ch-logo" src="${escHtml(ch.logo)}" loading="lazy" alt="" />`
            : `<div class="iptv-ch-logo-fallback">${initial}</div>`}
          <div class="iptv-ch-info">
            <div class="iptv-ch-name">${escHtml(ch.name)}</div>
            <div class="iptv-ch-group">${escHtml(ch.group)}${ch.catchup || ch.timeshift ? " · Архив" : ""}</div>
          </div>
          <div class="iptv-ch-actions">
            <button class="mini-ghost iptv-epg-open" type="button" title="Телепрограмма">EPG</button>
            <button class="iptv-fav-btn${isFav ? " active" : ""}" type="button" title="Избранное">${isFav ? "★" : "☆"}</button>
          </div>
        </div>
        ${epg.now ? `
          <div class="iptv-epg-now">${fmtTimeHm(epg.now.start_ts)} ${escHtml(epg.now.title)}</div>
          <div class="iptv-epg-bar"><div class="iptv-epg-fill" style="width:${epg.pct.toFixed(0)}%"></div></div>
        ` : ""}
        ${epg.next ? `<div class="iptv-epg-next">Далее ${fmtTimeHm(epg.next.start_ts)}: ${escHtml(epg.next.title)}</div>` : ""}
      `;

      const img = card.querySelector("img");
      if (img) {
        img.addEventListener("error", () => {
          img.replaceWith(Object.assign(document.createElement("div"), {
            className: "iptv-ch-logo-fallback",
            textContent: (ch.name || "?").trim().charAt(0).toUpperCase() || "T",
          }));
        });
      }
      card.querySelector(".iptv-fav-btn").addEventListener("click", (e) => {
        e.stopPropagation();
        const set = loadFavs();
        if (set.has(ch.id)) set.delete(ch.id);
        else set.add(ch.id);
        saveFavs(set);
        renderChannels();
      });
      card.querySelector(".iptv-epg-open").addEventListener("click", (e) => {
        e.stopPropagation();
        iptvState.selectedChannelId = ch.id;
        renderChannels();
        renderEpgPanel(ch);
      });
      card.addEventListener("click", () => playChannel(ch));
      listEl.appendChild(card);
    }
  }

  // Event wiring
  document.getElementById("iptvPlaylistSelect").addEventListener("change", (e) => {
    iptvState.activePlaylistId = e.target.value;
    updateDeletePlBtn();
    loadChannels(iptvState.activePlaylistId);
  });
  document.getElementById("iptvSearchInput").addEventListener("input", (e) => {
    iptvState.search = e.target.value || "";
    renderChannels();
  });
  document.getElementById("btnIptvFavOnly").addEventListener("click", (e) => {
    iptvState.favOnly = !iptvState.favOnly;
    e.currentTarget.classList.toggle("active", iptvState.favOnly);
    renderChannels();
  });
  document.getElementById("btnIptvReloadEpg").addEventListener("click", () => fetchEpgForChannels());
  document.getElementById("btnIptvCloseEpg").addEventListener("click", () => {
    document.getElementById("iptvEpgPanel").classList.add("hidden");
  });

  document.getElementById("btnIptvAddUrl").addEventListener("click", () => {
    document.getElementById("iptvAddName").value = "";
    document.getElementById("iptvAddUrl").value = "";
    document.getElementById("iptvAddEpg").value = "";
    document.getElementById("modalIptvAdd").classList.remove("hidden");
  });

  document.getElementById("btnIptvSaveModal").addEventListener("click", async () => {
    const name = document.getElementById("iptvAddName").value.trim();
    const source = document.getElementById("iptvAddUrl").value.trim();
    const epg_url = document.getElementById("iptvAddEpg").value.trim();
    if (!name || !source) {
      toast("Укажите название и ссылку M3U", true);
      return;
    }
    const res = await apiJson("/api/iptv/playlists", "POST", {
      name,
      source_type: "url",
      source,
      epg_url,
    });
    if (res.ok && res.playlist) {
      document.getElementById("modalIptvAdd").classList.add("hidden");
      toast("Плейлист добавлен");
      await loadPlaylists(res.playlist.id);
    } else {
      toast(res.message || "Ошибка сохранения плейлиста", true);
    }
  });

  document.getElementById("btnIptvPickFile").addEventListener("click", async () => {
    const picked = await apiJson("/api/iptv/pick-m3u", "POST");
    if (!picked.ok || !picked.path) return;
    const res = await apiJson("/api/iptv/playlists", "POST", {
      name: picked.name || "Локальный M3U",
      source_type: "file",
      source: picked.path,
      epg_url: "",
    });
    if (res.ok && res.playlist) {
      toast(`Загружен: ${res.playlist.name}`);
      await loadPlaylists(res.playlist.id);
    } else {
      toast(res.message || "Не удалось сохранить файл плейлиста", true);
    }
  });

  document.getElementById("btnIptvDeletePl").addEventListener("click", async () => {
    const id = iptvState.activePlaylistId;
    if (!id || id.startsWith("preset_")) return;
    await apiJson("/api/iptv/playlists/delete", "POST", { id });
    toast("Плейлист удалён");
    await loadPlaylists();
  });

  window.AetherIptv = {
    ensureLoaded,
    exportFavs: () => [...loadFavs()],
    importFavs: (arr) => {
      if (Array.isArray(arr)) saveFavs(new Set(arr));
    },
  };
})();
