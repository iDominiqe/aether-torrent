use std::{
    collections::{HashMap, HashSet},
    io::Read,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use axum::{
    Json,
    body::Body,
    extract::Query,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use tokio::process::Command;

use crate::{config, media_engine};

pub const DEFAULT_EPG_URL: &str = "https://iptvx.one/epg/epg_lite.xml.gz";
const IPTV_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const EPG_CACHE_TTL_SECS: u64 = 1800;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IptvPlaylistConfig {
    pub id: String,
    pub name: String,
    pub source_type: String,
    pub source: String,
    #[serde(default)]
    pub epg_url: String,
}

fn builtin_presets() -> Vec<IptvPlaylistConfig> {
    vec![
        IptvPlaylistConfig {
            id: "preset_ru_hd".to_string(),
            name: "🇷🇺 ТВ Россия + Кино + EPG".to_string(),
            source_type: "preset".to_string(),
            source: "https://ngrch.github.io/iptv/ru.m3u".to_string(),
            epg_url: DEFAULT_EPG_URL.to_string(),
        },
        IptvPlaylistConfig {
            id: "preset_ua".to_string(),
            name: "🇺🇦 ТВ Украина (Free-TV)".to_string(),
            source_type: "preset".to_string(),
            source: "https://raw.githubusercontent.com/Free-TV/IPTV/master/playlists/playlist_ukraine.m3u8".to_string(),
            epg_url: DEFAULT_EPG_URL.to_string(),
        },
        IptvPlaylistConfig {
            id: "preset_rus_org".to_string(),
            name: "🇷🇺 Русские каналы (iptv-org)".to_string(),
            source_type: "preset".to_string(),
            source: "https://iptv-org.github.io/iptv/languages/rus.m3u".to_string(),
            epg_url: DEFAULT_EPG_URL.to_string(),
        },
        IptvPlaylistConfig {
            id: "preset_movies".to_string(),
            name: "🎬 Кино и сериалы (iptv-org)".to_string(),
            source_type: "preset".to_string(),
            source: "https://iptv-org.github.io/iptv/categories/movies.m3u".to_string(),
            epg_url: DEFAULT_EPG_URL.to_string(),
        },
        IptvPlaylistConfig {
            id: "preset_animation".to_string(),
            name: "✨ Анимация и аниме (iptv-org)".to_string(),
            source_type: "preset".to_string(),
            source: "https://iptv-org.github.io/iptv/categories/animation.m3u".to_string(),
            epg_url: String::new(),
        },
        IptvPlaylistConfig {
            id: "preset_music".to_string(),
            name: "🎵 Музыка (iptv-org)".to_string(),
            source_type: "preset".to_string(),
            source: "https://iptv-org.github.io/iptv/categories/music.m3u".to_string(),
            epg_url: DEFAULT_EPG_URL.to_string(),
        },
        IptvPlaylistConfig {
            id: "preset_world".to_string(),
            name: "🌍 Все каналы мира (iptv-org)".to_string(),
            source_type: "preset".to_string(),
            source: "https://iptv-org.github.io/iptv/index.m3u".to_string(),
            epg_url: DEFAULT_EPG_URL.to_string(),
        },
    ]
}

fn playlists_file() -> PathBuf {
    config::iptv_dir().join("playlists.json")
}

fn load_custom_playlists() -> Vec<IptvPlaylistConfig> {
    let path = playlists_file();
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<IptvPlaylistConfig>>(&raw).unwrap_or_default()
}

fn save_custom_playlists(list: &[IptvPlaylistConfig]) -> Result<(), String> {
    let dir = config::iptv_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Не удалось создать папку IPTV: {e}"))?;
    let json = serde_json::to_string_pretty(list)
        .map_err(|e| format!("Ошибка сериализации плейлистов: {e}"))?;
    std::fs::write(playlists_file(), json)
        .map_err(|e| format!("Не удалось сохранить плейлисты: {e}"))?;
    Ok(())
}

fn all_playlists() -> (Vec<IptvPlaylistConfig>, Vec<IptvPlaylistConfig>) {
    let custom = load_custom_playlists();
    let presets = builtin_presets();
    (custom, presets)
}

#[derive(Serialize)]
pub struct PlaylistsResp {
    pub ok: bool,
    pub custom: Vec<IptvPlaylistConfig>,
    pub presets: Vec<IptvPlaylistConfig>,
    pub default_epg_url: String,
}

pub async fn iptv_playlists() -> Json<PlaylistsResp> {
    let (custom, presets) = all_playlists();
    Json(PlaylistsResp {
        ok: true,
        custom,
        presets,
        default_epg_url: DEFAULT_EPG_URL.to_string(),
    })
}

#[derive(Deserialize)]
pub struct AddPlaylistReq {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default = "default_url_type")]
    pub source_type: String,
    pub source: String,
    #[serde(default)]
    pub epg_url: String,
}

fn default_url_type() -> String {
    "url".to_string()
}

#[derive(Serialize)]
pub struct SavePlaylistResp {
    pub ok: bool,
    pub playlist: Option<IptvPlaylistConfig>,
    pub message: Option<String>,
}

pub async fn iptv_save_playlist(
    Json(req): Json<AddPlaylistReq>,
) -> (StatusCode, Json<SavePlaylistResp>) {
    let name = req.name.trim().to_string();
    let source = req.source.trim().to_string();
    let epg_url = req.epg_url.trim().to_string();
    let source_type = match req.source_type.as_str() {
        "file" => "file".to_string(),
        _ => "url".to_string(),
    };

    if name.is_empty() || source.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(SavePlaylistResp {
                ok: false,
                playlist: None,
                message: Some("Укажите название и путь/URL плейлиста".to_string()),
            }),
        );
    }

    if source_type == "url" && !(source.starts_with("http://") || source.starts_with("https://")) {
        return (
            StatusCode::BAD_REQUEST,
            Json(SavePlaylistResp {
                ok: false,
                playlist: None,
                message: Some("URL плейлиста должен начинаться с http:// или https://".to_string()),
            }),
        );
    }

    let mut list = load_custom_playlists();
    let id = if !req.id.trim().is_empty() && !req.id.starts_with("preset_") {
        req.id.trim().to_string()
    } else {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        format!("pl_{now_ms}")
    };

    let item = IptvPlaylistConfig {
        id: id.clone(),
        name,
        source_type,
        source,
        epg_url,
    };

    if let Some(pos) = list.iter().position(|x| x.id == id) {
        list[pos] = item.clone();
    } else {
        list.push(item.clone());
    }

    if let Err(err) = save_custom_playlists(&list) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(SavePlaylistResp {
                ok: false,
                playlist: None,
                message: Some(err),
            }),
        );
    }

    (
        StatusCode::OK,
        Json(SavePlaylistResp {
            ok: true,
            playlist: Some(item),
            message: None,
        }),
    )
}

#[derive(Deserialize)]
pub struct DeletePlaylistReq {
    pub id: String,
}

#[derive(Serialize)]
pub struct SimpleIptvResp {
    pub ok: bool,
    pub message: Option<String>,
}

pub async fn iptv_delete_playlist(Json(req): Json<DeletePlaylistReq>) -> Json<SimpleIptvResp> {
    let mut list = load_custom_playlists();
    let before = list.len();
    list.retain(|x| x.id != req.id.trim());
    if list.len() != before
        && let Err(err) = save_custom_playlists(&list)
    {
        return Json(SimpleIptvResp {
            ok: false,
            message: Some(err),
        });
    }
    Json(SimpleIptvResp {
        ok: true,
        message: None,
    })
}

#[derive(Serialize)]
pub struct PickM3uResp {
    pub ok: bool,
    pub path: Option<String>,
    pub name: Option<String>,
}

pub async fn iptv_pick_m3u() -> Json<PickM3uResp> {
    let picked = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Выберите M3U / M3U8 плейлист")
            .add_filter("IPTV Плейлист", &["m3u", "m3u8"])
            .pick_file()
    })
    .await
    .ok()
    .flatten();

    match picked {
        Some(path) => {
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Локальный плейлист")
                .to_string();
            Json(PickM3uResp {
                ok: true,
                path: Some(path.to_string_lossy().to_string()),
                name: Some(name),
            })
        }
        None => Json(PickM3uResp {
            ok: false,
            path: None,
            name: None,
        }),
    }
}

#[derive(Deserialize)]
pub struct ChannelsQuery {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub url: String,
}

#[derive(Serialize, Clone)]
pub struct IptvChannel {
    pub id: String,
    pub name: String,
    pub tvg_id: String,
    pub tvg_name: String,
    pub logo: String,
    pub group: String,
    pub url: String,
    pub is_hls: bool,
    pub catchup: String,
    pub catchup_days: u32,
    pub catchup_source: String,
    pub timeshift: u32,
}

#[derive(Serialize)]
pub struct ChannelsResp {
    pub ok: bool,
    pub playlist_name: String,
    pub detected_epg_url: String,
    pub groups: Vec<String>,
    pub channels: Vec<IptvChannel>,
    pub message: Option<String>,
}

fn build_iptv_client(timeout_secs: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(IPTV_UA)
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|e| e.to_string())
}

pub async fn iptv_channels(Query(query): Query<ChannelsQuery>) -> Json<ChannelsResp> {
    let (custom, presets) = all_playlists();
    let target = if !query.id.trim().is_empty() {
        custom
            .into_iter()
            .chain(presets.into_iter())
            .find(|p| p.id == query.id.trim())
    } else if !query.url.trim().is_empty() {
        Some(IptvPlaylistConfig {
            id: "direct".to_string(),
            name: "Плейлист".to_string(),
            source_type: "url".to_string(),
            source: query.url.trim().to_string(),
            epg_url: String::new(),
        })
    } else {
        presets.into_iter().next()
    };

    let Some(pl) = target else {
        return Json(ChannelsResp {
            ok: false,
            playlist_name: String::new(),
            detected_epg_url: String::new(),
            groups: Vec::new(),
            channels: Vec::new(),
            message: Some("Плейлист не найден".to_string()),
        });
    };

    let raw_text = if pl.source_type == "file" {
        match tokio::fs::read_to_string(&pl.source).await {
            Ok(s) => s,
            Err(err) => {
                return Json(ChannelsResp {
                    ok: false,
                    playlist_name: pl.name,
                    detected_epg_url: pl.epg_url,
                    groups: Vec::new(),
                    channels: Vec::new(),
                    message: Some(format!("Не удалось прочитать файл плейлиста: {err}")),
                });
            }
        }
    } else {
        let client = match build_iptv_client(18) {
            Ok(c) => c,
            Err(err) => {
                return Json(ChannelsResp {
                    ok: false,
                    playlist_name: pl.name,
                    detected_epg_url: pl.epg_url,
                    groups: Vec::new(),
                    channels: Vec::new(),
                    message: Some(err),
                });
            }
        };
        match client.get(&pl.source).send().await {
            Ok(resp) if resp.status().is_success() => match resp.text().await {
                Ok(t) => t,
                Err(err) => {
                    return Json(ChannelsResp {
                        ok: false,
                        playlist_name: pl.name,
                        detected_epg_url: pl.epg_url,
                        groups: Vec::new(),
                        channels: Vec::new(),
                        message: Some(format!("Ошибка кодировки плейлиста: {err}")),
                    });
                }
            },
            Ok(resp) => {
                return Json(ChannelsResp {
                    ok: false,
                    playlist_name: pl.name,
                    detected_epg_url: pl.epg_url,
                    groups: Vec::new(),
                    channels: Vec::new(),
                    message: Some(format!("Сервер плейлиста вернул HTTP {}", resp.status())),
                });
            }
            Err(err) => {
                return Json(ChannelsResp {
                    ok: false,
                    playlist_name: pl.name,
                    detected_epg_url: pl.epg_url,
                    groups: Vec::new(),
                    channels: Vec::new(),
                    message: Some(format!("Не удалось загрузить плейлист: {err}")),
                });
            }
        }
    };

    let (header_epg, channels) = parse_m3u(&raw_text);
    let mut seen_groups = HashSet::new();
    let mut groups = Vec::new();
    for ch in &channels {
        if !ch.group.is_empty() && seen_groups.insert(ch.group.clone()) {
            groups.push(ch.group.clone());
        }
    }

    let detected_epg_url = if !pl.epg_url.is_empty() {
        pl.epg_url
    } else if !header_epg.is_empty() {
        header_epg
    } else {
        DEFAULT_EPG_URL.to_string()
    };

    let message = if channels.is_empty() {
        Some("В плейлисте не найдено каналов".to_string())
    } else {
        None
    };

    Json(ChannelsResp {
        ok: true,
        playlist_name: pl.name,
        detected_epg_url,
        groups,
        channels,
        message,
    })
}

fn extract_m3u_attr(line: &str, key: &str) -> String {
    let patterns = [format!(r#"{key}=""#), format!(r#"{key}='"#)];
    for (pidx, pat) in patterns.iter().enumerate() {
        let quote = if pidx == 0 { '"' } else { '\'' };
        if let Some(pos) = find_attr_ignore_case(line, pat) {
            let rest = &line[pos + pat.len()..];
            if let Some(end) = rest.find(quote) {
                return rest[..end].trim().to_string();
            }
        }
    }
    String::new()
}

fn find_attr_ignore_case(haystack: &str, needle: &str) -> Option<usize> {
    let h_low = haystack.to_ascii_lowercase();
    let n_low = needle.to_ascii_lowercase();
    let mut search_from = 0usize;
    while let Some(rel) = h_low[search_from..].find(&n_low) {
        let abs = search_from + rel;
        let boundary_ok = abs == 0
            || haystack.as_bytes()[abs - 1].is_ascii_whitespace()
            || haystack.as_bytes()[abs - 1] == b',';
        if boundary_ok {
            return Some(abs);
        }
        search_from = abs + 1;
    }
    None
}

/// Splits `#EXTINF:... ,Title` at the comma outside quotes.
fn split_extinf_title(line: &str) -> (&str, String) {
    let mut in_quotes = false;
    let mut quote_char = '"';
    for (idx, ch) in line.char_indices() {
        if in_quotes {
            if ch == quote_char {
                in_quotes = false;
            }
        } else if ch == '"' || ch == '\'' {
            in_quotes = true;
            quote_char = ch;
        } else if ch == ',' {
            return (&line[..idx], line[idx + 1..].trim().to_string());
        }
    }
    (line, String::new())
}

fn parse_m3u(raw: &str) -> (String, Vec<IptvChannel>) {
    let clean = raw.trim_start_matches('\u{feff}');
    let mut header_epg = String::new();
    let mut channels = Vec::new();

    let mut cur_name = String::new();
    let mut cur_tvg_id = String::new();
    let mut cur_tvg_name = String::new();
    let mut cur_logo = String::new();
    let mut cur_group = String::new();
    let mut cur_catchup = String::new();
    let mut cur_catchup_days = 0u32;
    let mut cur_catchup_source = String::new();
    let mut cur_timeshift = 0u32;
    let mut pending = false;

    for raw_line in clean.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("#EXTM3U") {
            let epg = extract_m3u_attr(line, "url-tvg");
            let x_epg = extract_m3u_attr(line, "x-tvg-url");
            if !epg.is_empty() {
                header_epg = epg;
            } else if !x_epg.is_empty() {
                header_epg = x_epg;
            }
            continue;
        }
        if line.starts_with("#EXTINF:") {
            let (meta, title) = split_extinf_title(line);
            cur_name = title;
            cur_tvg_id = extract_m3u_attr(meta, "tvg-id");
            cur_tvg_name = extract_m3u_attr(meta, "tvg-name");
            cur_logo = extract_m3u_attr(meta, "tvg-logo");
            cur_group = extract_m3u_attr(meta, "group-title");
            cur_catchup = extract_m3u_attr(meta, "catchup");
            cur_catchup_days = extract_m3u_attr(meta, "catchup-days")
                .parse::<u32>()
                .unwrap_or(0);
            cur_catchup_source = extract_m3u_attr(meta, "catchup-source");
            cur_timeshift = extract_m3u_attr(meta, "timeshift")
                .parse::<u32>()
                .unwrap_or_else(|_| cur_catchup_days);
            if cur_name.is_empty() && !cur_tvg_name.is_empty() {
                cur_name = cur_tvg_name.clone();
            }
            pending = true;
            continue;
        }
        if let Some(grp) = line.strip_prefix("#EXTGRP:") {
            if cur_group.is_empty() {
                cur_group = grp.trim().to_string();
            }
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        if !pending && !(line.starts_with("http://") || line.starts_with("https://")) {
            continue;
        }

        let ch_name = if cur_name.is_empty() {
            format!("Канал #{}", channels.len() + 1)
        } else {
            cur_name.clone()
        };
        let group = if cur_group.is_empty() {
            "Общие".to_string()
        } else {
            cur_group.clone()
        };
        let url_low = line.to_ascii_lowercase();
        let is_hls = url_low.contains(".m3u8") || url_low.contains("m3u8");
        let id = format!(
            "ch_{}",
            simple_hash(&format!("{ch_name}|{line}"))
        );

        channels.push(IptvChannel {
            id,
            name: ch_name,
            tvg_id: cur_tvg_id.clone(),
            tvg_name: cur_tvg_name.clone(),
            logo: cur_logo.clone(),
            group,
            url: line.to_string(),
            is_hls,
            catchup: cur_catchup.clone(),
            catchup_days: cur_catchup_days,
            catchup_source: cur_catchup_source.clone(),
            timeshift: cur_timeshift,
        });

        cur_name.clear();
        cur_tvg_id.clear();
        cur_tvg_name.clear();
        cur_logo.clear();
        cur_group.clear();
        cur_catchup.clear();
        cur_catchup_days = 0;
        cur_catchup_source.clear();
        cur_timeshift = 0;
        pending = false;
    }

    channels.sort_by_key(|c| {
        let lower = c.name.to_ascii_lowercase();
        let deprioritize = lower.contains("[geo-blocked]") || lower.contains("[not 24/7]");
        u8::from(deprioritize)
    });

    (header_epg, channels)
}

fn simple_hash(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in s.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

// ===== XMLTV EPG Parser & Matcher =====

#[derive(Clone, Serialize)]
pub struct EpgProgram {
    pub start_ts: i64,
    pub stop_ts: i64,
    pub title: String,
    pub desc: String,
}

#[derive(Clone)]
struct CachedEpg {
    fetched_at: Instant,
    programs_by_ch: HashMap<String, Vec<EpgProgram>>,
    lower_id_map: HashMap<String, String>,
    norm_name_map: HashMap<String, String>,
}

static EPG_CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<String, CachedEpg>>> =
    std::sync::OnceLock::new();

fn epg_cache() -> &'static std::sync::Mutex<HashMap<String, CachedEpg>> {
    EPG_CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

#[derive(Deserialize)]
pub struct EpgMatchChannelReq {
    pub key: String,
    #[serde(default)]
    pub tvg_id: String,
    #[serde(default)]
    pub tvg_name: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Deserialize)]
pub struct EpgMatchReq {
    #[serde(default)]
    pub epg_url: String,
    #[serde(default)]
    pub channels: Vec<EpgMatchChannelReq>,
}

#[derive(Serialize)]
pub struct EpgMatchResp {
    pub ok: bool,
    pub loaded_channels: usize,
    pub programs: HashMap<String, Vec<EpgProgram>>,
    pub message: Option<String>,
}

pub async fn iptv_epg_match(Json(req): Json<EpgMatchReq>) -> Json<EpgMatchResp> {
    let url = if req.epg_url.trim().is_empty() {
        DEFAULT_EPG_URL.to_string()
    } else {
        req.epg_url.trim().to_string()
    };

    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Json(EpgMatchResp {
            ok: false,
            loaded_channels: 0,
            programs: HashMap::new(),
            message: Some("Некорректный URL телепрограммы (EPG)".to_string()),
        });
    }

    let store = match get_or_fetch_epg(&url).await {
        Ok(s) => s,
        Err(err) => {
            return Json(EpgMatchResp {
                ok: false,
                loaded_channels: 0,
                programs: HashMap::new(),
                message: Some(err),
            });
        }
    };

    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let min_ts = now_ts - 86_400;
    let max_ts = now_ts + 86_400;

    let mut programs: HashMap<String, Vec<EpgProgram>> = HashMap::new();
    for ch in req.channels.into_iter().take(600) {
        let matched_id = (!ch.tvg_id.is_empty() && store.programs_by_ch.contains_key(&ch.tvg_id))
            .then(|| ch.tvg_id.clone())
            .or_else(|| {
                if ch.tvg_id.is_empty() {
                    None
                } else {
                    store.lower_id_map.get(&ch.tvg_id.to_lowercase()).cloned()
                }
            })
            .or_else(|| {
                let n1 = normalize_channel_name(&ch.tvg_name);
                if n1.is_empty() {
                    None
                } else {
                    store.norm_name_map.get(&n1).cloned()
                }
            })
            .or_else(|| {
                let n2 = normalize_channel_name(&ch.name);
                if n2.is_empty() {
                    None
                } else {
                    store.norm_name_map.get(&n2).cloned()
                }
            });

        if let Some(id) = matched_id
            && let Some(list) = store.programs_by_ch.get(&id)
        {
            let filtered: Vec<EpgProgram> = list
                .iter()
                .filter(|p| p.stop_ts >= min_ts && p.start_ts <= max_ts)
                .cloned()
                .collect();
            if !filtered.is_empty() {
                programs.insert(ch.key, filtered);
            }
        }
    }

    Json(EpgMatchResp {
        ok: true,
        loaded_channels: store.programs_by_ch.len(),
        programs,
        message: None,
    })
}

async fn get_or_fetch_epg(url: &str) -> Result<CachedEpg, String> {
    {
        let guard = epg_cache().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = guard.get(url)
            && entry.fetched_at.elapsed().as_secs() < EPG_CACHE_TTL_SECS
        {
            return Ok(entry.clone());
        }
    }

    let client = build_iptv_client(25)?;
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки EPG: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Сервер EPG вернул HTTP {}", resp.status()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Ошибка чтения EPG: {e}"))?;
    if bytes.len() > 28 * 1024 * 1024 {
        return Err("Файл EPG слишком большой (>28 МБ)".to_string());
    }

    let xml = tokio::task::spawn_blocking(move || {
        let is_gzip = bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b;
        let text = if is_gzip {
            let mut decoder = GzDecoder::new(&bytes[..]);
            let mut buf = String::new();
            decoder
                .read_to_string(&mut buf)
                .map_err(|e| format!("Ошибка распаковки EPG .gz: {e}"))?;
            buf
        } else {
            String::from_utf8_lossy(&bytes).to_string()
        };
        Ok::<CachedEpg, String>(parse_xmltv(&text))
    })
    .await
    .map_err(|e| e.to_string())??;

    let mut guard = epg_cache().lock().unwrap_or_else(|e| e.into_inner());
    guard.insert(url.to_string(), xml.clone());
    Ok(xml)
}

fn normalize_channel_name(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn unescape_xml(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
}

fn extract_xml_attr(tag: &str, attr: &str) -> String {
    for quote in ['"', '\''] {
        let pat = format!("{attr}={quote}");
        if let Some(pos) = tag.find(&pat) {
            let rest = &tag[pos + pat.len()..];
            if let Some(end) = rest.find(quote) {
                return unescape_xml(rest[..end].trim());
            }
        }
    }
    String::new()
}

fn extract_inner_tag_text(block: &str, tag_name: &str) -> String {
    let open_prefix = format!("<{tag_name}");
    let close_tag = format!("</{tag_name}>");
    let Some(start_tag) = block.find(&open_prefix) else {
        return String::new();
    };
    let rest = &block[start_tag..];
    let Some(gt) = rest.find('>') else {
        return String::new();
    };
    let after_gt = &rest[gt + 1..];
    let Some(end_pos) = after_gt.find(&close_tag) else {
        return String::new();
    };
    let raw = after_gt[..end_pos].trim();
    let cleaned = raw
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
        .unwrap_or(raw);
    unescape_xml(cleaned.trim())
}

/// Converts Gregorian `(year, month, day)` to Unix days since 1970-01-01 (Howard Hinnant algorithm).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let m = m as i64;
    let d = d as i64;
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Parses XMLTV timestamps like `20261207200000 +0300` into UTC Unix timestamp seconds.
fn parse_xmltv_time(raw: &str) -> Option<i64> {
    let mut parts = raw.split_whitespace();
    let dt = parts.next()?;
    if dt.len() < 12 {
        return None;
    }
    let y: i64 = dt.get(0..4)?.parse().ok()?;
    let m: u32 = dt.get(4..6)?.parse().ok()?;
    let d: u32 = dt.get(6..8)?.parse().ok()?;
    let hh: i64 = dt.get(8..10)?.parse().ok()?;
    let mm: i64 = dt.get(10..12)?.parse().ok()?;
    let ss: i64 = dt.get(12..14).and_then(|s| s.parse().ok()).unwrap_or(0);

    let tz_offset_secs = if let Some(tz) = parts.next() {
        let sign: i64 = if tz.starts_with('-') { -1 } else { 1 };
        let digits = tz.trim_start_matches(['+', '-']);
        if digits.len() >= 4 {
            let th: i64 = digits[0..2].parse().unwrap_or(0);
            let tm: i64 = digits[2..4].parse().unwrap_or(0);
            sign * (th * 3600 + tm * 60)
        } else {
            0
        }
    } else {
        0
    };

    let days = days_from_civil(y, m, d);
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss - tz_offset_secs)
}

fn parse_xmltv(xml: &str) -> CachedEpg {
    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let keep_min = now_ts - 2 * 86_400;
    let keep_max = now_ts + 2 * 86_400;

    let mut programs_by_ch: HashMap<String, Vec<EpgProgram>> = HashMap::new();
    let mut lower_id_map: HashMap<String, String> = HashMap::new();
    let mut norm_name_map: HashMap<String, String> = HashMap::new();

    let mut pos = 0usize;
    while let Some(rel) = xml[pos..].find("<channel") {
        let start = pos + rel;
        let rest = &xml[start..];
        let Some(end_rel) = rest.find("</channel>") else {
            break;
        };
        let block = &rest[..end_rel];
        if let Some(gt) = block.find('>') {
            let head = &block[..gt];
            let id = extract_xml_attr(head, "id");
            if !id.is_empty() {
                lower_id_map
                    .entry(id.to_lowercase())
                    .or_insert_with(|| id.clone());
                let mut search_dn = gt + 1;
                while let Some(dn_rel) = block[search_dn..].find("<display-name") {
                    let dn_abs = search_dn + dn_rel;
                    let dn_text = extract_inner_tag_text(&block[dn_abs..], "display-name");
                    let norm = normalize_channel_name(&dn_text);
                    if !norm.is_empty() {
                        norm_name_map.entry(norm).or_insert_with(|| id.clone());
                    }
                    search_dn = dn_abs + 13;
                }
            }
        }
        pos = start + end_rel + 10;
    }

    pos = 0;
    while let Some(rel) = xml[pos..].find("<programme") {
        let start = pos + rel;
        let rest = &xml[start..];
        let Some(end_rel) = rest.find("</programme>") else {
            break;
        };
        let block = &rest[..end_rel];
        if let Some(gt) = block.find('>') {
            let head = &block[..gt];
            let ch_id = extract_xml_attr(head, "channel");
            let start_str = extract_xml_attr(head, "start");
            let stop_str = extract_xml_attr(head, "stop");
            if !ch_id.is_empty()
                && let (Some(start_ts), Some(stop_ts)) =
                    (parse_xmltv_time(&start_str), parse_xmltv_time(&stop_str))
                && stop_ts >= keep_min
                && start_ts <= keep_max
            {
                let title = extract_inner_tag_text(block, "title");
                if !title.is_empty() {
                    let desc = extract_inner_tag_text(block, "desc");
                    lower_id_map
                        .entry(ch_id.to_lowercase())
                        .or_insert_with(|| ch_id.clone());
                    programs_by_ch.entry(ch_id).or_default().push(EpgProgram {
                        start_ts,
                        stop_ts,
                        title,
                        desc,
                    });
                }
            }
        }
        pos = start + end_rel + 12;
    }

    for progs in programs_by_ch.values_mut() {
        progs.sort_by_key(|p| p.start_ts);
    }

    CachedEpg {
        fetched_at: Instant::now(),
        programs_by_ch,
        lower_id_map,
        norm_name_map,
    }
}

// ===== HLS CORS Proxy & Live FFmpeg Stream =====

#[derive(Deserialize)]
pub struct ProxyQuery {
    #[serde(default)]
    pub url: String,
}

fn encode_uri_component(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

fn rewrite_m3u8_line_uris(line: &str, base: &url::Url) -> String {
    let mut out = String::with_capacity(line.len() + 32);
    let mut rest = line;
    while let Some(pos) = rest.find("URI=\"") {
        let prefix = &rest[..pos + 5];
        out.push_str(prefix);
        let after = &rest[pos + 5..];
        if let Some(end_q) = after.find('"') {
            let raw_uri = &after[..end_q];
            if let Ok(resolved) = base.join(raw_uri) {
                out.push_str("/api/iptv/proxy?url=");
                out.push_str(&encode_uri_component(resolved.as_str()));
            } else {
                out.push_str(raw_uri);
            }
            out.push('"');
            rest = &after[end_q + 1..];
        } else {
            out.push_str(after);
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn rewrite_m3u8_playlist(body: &str, base: &url::Url) -> String {
    let mut out = String::with_capacity(body.len() * 2);
    for raw_line in body.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') {
            if line.contains("URI=\"") {
                out.push_str(&rewrite_m3u8_line_uris(line, base));
            } else {
                out.push_str(line);
            }
            out.push('\n');
            continue;
        }
        if let Ok(resolved) = base.join(line) {
            out.push_str("/api/iptv/proxy?url=");
            out.push_str(&encode_uri_component(resolved.as_str()));
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

pub async fn iptv_proxy(Query(query): Query<ProxyQuery>) -> Response {
    let raw = query.url.trim();
    let Ok(parsed) = url::Url::parse(raw) else {
        return (StatusCode::BAD_REQUEST, "Некорректный URL потока").into_response();
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return (StatusCode::BAD_REQUEST, "Поддерживается только http/https").into_response();
    }

    let Ok(client) = build_iptv_client(18) else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "HTTP client error").into_response();
    };
    let Ok(resp) = client.get(parsed.clone()).send().await else {
        return (StatusCode::BAD_GATEWAY, "Не удалось подключиться к каналу").into_response();
    };
    if !resp.status().is_success() {
        return (
            StatusCode::BAD_GATEWAY,
            format!("Источник канала вернул HTTP {}", resp.status()),
        )
            .into_response();
    }

    let final_url = resp.url().clone();
    let content_type = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_playlist = content_type.contains("mpegurl")
        || final_url.path().to_ascii_lowercase().contains(".m3u8");

    if is_playlist {
        let Ok(text) = resp.text().await else {
            return (StatusCode::BAD_GATEWAY, "Ошибка чтения M3U8 плейлиста").into_response();
        };
        let body = if text.trim_start().starts_with("#EXTM3U") {
            rewrite_m3u8_playlist(&text, &final_url)
        } else {
            text
        };
        let mut out = Response::new(Body::from(body));
        *out.status_mut() = StatusCode::OK;
        out.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/vnd.apple.mpegurl; charset=utf-8"),
        );
        out.headers_mut().insert(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            HeaderValue::from_static("*"),
        );
        out.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        );
        return out;
    }

    let ctype_header = if content_type.is_empty() {
        HeaderValue::from_static("application/octet-stream")
    } else {
        HeaderValue::from_str(&content_type)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"))
    };
    let stream = resp.bytes_stream();
    let mut out = Response::new(Body::from_stream(stream));
    *out.status_mut() = StatusCode::OK;
    out.headers_mut().insert(header::CONTENT_TYPE, ctype_header);
    out.headers_mut().insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    out.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    out
}

#[derive(Deserialize)]
pub struct LiveQuery {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub transcode: u8,
}

pub async fn iptv_live(Query(query): Query<LiveQuery>) -> Response {
    let raw = query.url.trim();
    let Ok(parsed) = url::Url::parse(raw) else {
        return (StatusCode::BAD_REQUEST, "Некорректный URL канала").into_response();
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return (StatusCode::BAD_REQUEST, "Поддерживается только http/https").into_response();
    }

    let Some((ff_bin, _)) = media_engine::find_ffmpeg_bins() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "Встроенный движок FFmpeg не установлен",
        )
            .into_response();
    };

    let mut args = vec![
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-user_agent".to_string(),
        IPTV_UA.to_string(),
        "-reconnect".to_string(),
        "1".to_string(),
        "-reconnect_streamed".to_string(),
        "1".to_string(),
        "-reconnect_delay_max".to_string(),
        "5".to_string(),
        "-fflags".to_string(),
        "+genpts+discardcorrupt".to_string(),
        "-i".to_string(),
        parsed.to_string(),
        "-map".to_string(),
        "0:v:0".to_string(),
        "-map".to_string(),
        "0:a:0?".to_string(),
        "-sn".to_string(),
    ];

    if query.transcode == 1 {
        let (encoder, _) = media_engine::detect_hw_encoder(&ff_bin).await;
        media_engine::push_hw_encoder_args(&mut args, &encoder);
    } else {
        args.push("-c:v".to_string());
        args.push("copy".to_string());
    }

    args.extend([
        "-c:a".to_string(),
        "aac".to_string(),
        "-ac".to_string(),
        "2".to_string(),
        "-b:a".to_string(),
        "160k".to_string(),
        "-af".to_string(),
        "aresample=async=1:first_pts=0".to_string(),
        "-f".to_string(),
        "mp4".to_string(),
        "-movflags".to_string(),
        "frag_keyframe+empty_moov+default_base_moof".to_string(),
        "-reset_timestamps".to_string(),
        "1".to_string(),
        "pipe:1".to_string(),
    ]);

    let mut cmd = Command::new(&ff_bin);
    cmd.args(&args);
    media_engine::stream_child_mp4(cmd)
}
