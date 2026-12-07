use std::{
    collections::HashSet,
    io::SeekFrom,
    sync::{Mutex, OnceLock},
    time::Duration,
};

use axum::{
    Json,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;
use tracing::warn;

use crate::{
    config,
    engine::{EngineCommand, EngineHandle},
    models::validate_magnet_or_url,
    server::ServerState,
    torrserver,
};

static TEMP_STREAM_IDS: OnceLock<Mutex<HashSet<usize>>> = OnceLock::new();

fn temp_ids_lock() -> &'static Mutex<HashSet<usize>> {
    TEMP_STREAM_IDS.get_or_init(|| Mutex::new(HashSet::new()))
}

pub fn cleanup_all_temp_streams(engine: &EngineHandle) {
    let ids: Vec<usize> = {
        let mut guard = temp_ids_lock().lock().unwrap_or_else(|e| e.into_inner());
        guard.drain().collect()
    };
    for id in ids {
        engine.send(EngineCommand::Delete {
            id,
            delete_files: true,
        });
    }
}

const DEFAULT_TMDB_PROXY: &str = "https://apitmdb.cub.red/3";
const DEFAULT_TMDB_KEY: &str = "4ef0d7355d9ffb5151e987764708ce96";
const DEFAULT_TMDB_IMG: &str = "https://imagetmdb.com/t/p/w342";
const DEFAULT_TMDB_BACKDROP: &str = "https://imagetmdb.com/t/p/w780";
const TORRENTIO_BASE: &str = "https://torrentio.strem.fun/providers=yts,eztv,rarbg,1337x,thepiratebay,kickasstorrents,torrentgalaxy,nyaasi,rutracker,rutor|language=russian";
const ANILIBERTY_BASE: &str = "https://aniliberty.top/api/v1";
const CINEMETA_BASE: &str = "https://v3-cinemeta.strem.io";
const OPENSUBS_BASE: &str = "https://opensubtitles-v3.strem.io";

const DEFAULT_TRACKERS: [&str; 6] = [
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://exodus.desync.com:6969/announce",
    "udp://open.demonii.com:1337/announce",
    "http://bt.t-ru.org/ann?magnet",
];

fn build_http_client(timeout_secs: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent("AetherTorrent/3.2 (Mozilla/5.0)")
        .build()
        .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
pub struct StreamPath {
    pub id: usize,
    pub file_id: usize,
    #[serde(default)]
    pub _filename: Option<String>,
}

pub async fn stream_torrent_file(
    State(state): State<ServerState>,
    Path(StreamPath { id, file_id, .. }): Path<StreamPath>,
    headers: HeaderMap,
) -> Response {
    let (mut stream, total_len, filename) = match state.engine.open_file_stream(id, file_id).await {
        Ok(res) => res,
        Err(err) => {
            return (StatusCode::NOT_FOUND, format!("Stream error: {err}")).into_response();
        }
    };
    if total_len == 0 {
        return (StatusCode::NOT_FOUND, "Empty file").into_response();
    }

    let parsed_range = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| parse_byte_range(s, total_len));

    let (status, start, end) = match parsed_range {
        Some((s, e)) if s < total_len && s <= e => (StatusCode::PARTIAL_CONTENT, s, e),
        Some(_) => {
            let mut resp = Response::new(Body::empty());
            *resp.status_mut() = StatusCode::RANGE_NOT_SATISFIABLE;
            if let Ok(val) = HeaderValue::from_str(&format!("bytes */{total_len}")) {
                resp.headers_mut().insert(header::CONTENT_RANGE, val);
            }
            return resp;
        }
        None => (StatusCode::OK, 0, total_len - 1),
    };

    if start > 0
        && let Err(err) = stream.seek(SeekFrom::Start(start)).await
    {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Seek failed: {err}"),
        )
            .into_response();
    }

    let content_len = end.saturating_sub(start).saturating_add(1);
    let reader = stream.take(content_len);
    let body = Body::from_stream(ReaderStream::with_capacity(reader, 64 * 1024));

    let mut resp = Response::new(body);
    *resp.status_mut() = status;

    let h = resp.headers_mut();
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(mime_for_filename(&filename)),
    );
    if let Ok(val) = HeaderValue::from_str(&content_len.to_string()) {
        h.insert(header::CONTENT_LENGTH, val);
    }
    if status == StatusCode::PARTIAL_CONTENT
        && let Ok(val) = HeaderValue::from_str(&format!("bytes {start}-{end}/{total_len}"))
    {
        h.insert(header::CONTENT_RANGE, val);
    }

    resp
}

fn parse_byte_range(header_val: &str, total_len: u64) -> Option<(u64, u64)> {
    let spec = header_val.trim().strip_prefix("bytes=")?;
    let (start_s, end_s) = spec.split_once('-')?;
    if start_s.is_empty() {
        let suffix = end_s.trim().parse::<u64>().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total_len.saturating_sub(suffix);
        return Some((start, total_len - 1));
    }
    let start = start_s.trim().parse::<u64>().ok()?;
    let end = if end_s.trim().is_empty() {
        total_len - 1
    } else {
        end_s.trim().parse::<u64>().ok()?.min(total_len - 1)
    };
    Some((start, end))
}

fn mime_for_filename(name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".mp4") || lower.ends_with(".m4v") {
        "video/mp4"
    } else if lower.ends_with(".webm") {
        "video/webm"
    } else if lower.ends_with(".mkv") {
        "video/x-matroska"
    } else if lower.ends_with(".avi") {
        "video/x-msvideo"
    } else if lower.ends_with(".mov") {
        "video/quicktime"
    } else if lower.ends_with(".ts") {
        "video/mp2t"
    } else if lower.ends_with(".mp3") {
        "audio/mpeg"
    } else if lower.ends_with(".flac") {
        "audio/flac"
    } else {
        "application/octet-stream"
    }
}

fn resolve_tmdb_endpoints(state: &ServerState) -> (Vec<(String, String)>, String) {
    let (lampac_url, tmdb_key) = {
        let cfg = state.config.read().unwrap_or_else(|e| e.into_inner());
        (
            cfg.lampac_url.trim().trim_end_matches('/').to_string(),
            cfg.tmdb_api_key.trim().to_string(),
        )
    };

    let mut endpoints = Vec::new();
    if !tmdb_key.is_empty() {
        endpoints.push(("https://api.themoviedb.org/3".to_string(), tmdb_key));
    }
    if !lampac_url.is_empty() {
        endpoints.push((format!("{lampac_url}/tmdb/3"), DEFAULT_TMDB_KEY.to_string()));
    }
    endpoints.push((
        DEFAULT_TMDB_PROXY.to_string(),
        DEFAULT_TMDB_KEY.to_string(),
    ));
    (endpoints, lampac_url)
}

#[derive(Deserialize)]
pub struct WatchSearchQuery {
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Serialize, Clone)]
pub struct WatchMediaItem {
    pub id: String,
    pub title: String,
    pub original_title: String,
    pub year: String,
    pub media_type: String,
    pub poster: String,
    pub backdrop: String,
    pub overview: String,
    pub rating: String,
    pub tmdb_id: Option<u64>,
    pub imdb_id: Option<String>,
}

#[derive(Serialize)]
pub struct WatchSearchResp {
    pub ok: bool,
    pub source: String,
    pub items: Vec<WatchMediaItem>,
    pub message: Option<String>,
}

pub async fn watch_search(
    State(state): State<ServerState>,
    Query(query): Query<WatchSearchQuery>,
) -> Json<WatchSearchResp> {
    let q = query.q.trim().to_string();
    let category = query.category.trim().to_ascii_lowercase();
    let page = query.page.unwrap_or(1).max(1);
    let client = match build_http_client(10) {
        Ok(c) => c,
        Err(err) => {
            return Json(WatchSearchResp {
                ok: false,
                source: "error".to_string(),
                items: Vec::new(),
                message: Some(err),
            });
        }
    };

    let (endpoints, _) = resolve_tmdb_endpoints(&state);
    for (base, api_key) in endpoints {
        if let Ok(items) = fetch_tmdb(&client, &base, &api_key, &q, &category, page).await
            && !items.is_empty()
        {
            return Json(WatchSearchResp {
                ok: true,
                source: "tmdb".to_string(),
                items,
                message: None,
            });
        }
    }

    if page > 1 {
        return Json(WatchSearchResp {
            ok: true,
            source: "cinemeta".to_string(),
            items: Vec::new(),
            message: None,
        });
    }

    match fetch_cinemeta_catalog(&client, &q, &category).await {
        Ok(items) => Json(WatchSearchResp {
            ok: true,
            source: "cinemeta".to_string(),
            items,
            message: None,
        }),
        Err(err) => Json(WatchSearchResp {
            ok: false,
            source: "cinemeta".to_string(),
            items: Vec::new(),
            message: Some(format!("Не удалось загрузить каталог: {err}")),
        }),
    }
}

#[derive(Serialize)]
pub struct WatchShelf {
    pub id: String,
    pub title: String,
    pub items: Vec<WatchMediaItem>,
}

#[derive(Serialize)]
pub struct WatchHomeResp {
    pub ok: bool,
    pub shelves: Vec<WatchShelf>,
    pub message: Option<String>,
}

pub async fn watch_home(State(state): State<ServerState>) -> Json<WatchHomeResp> {
    let client = match build_http_client(10) {
        Ok(c) => c,
        Err(err) => {
            return Json(WatchHomeResp {
                ok: false,
                shelves: Vec::new(),
                message: Some(err),
            });
        }
    };

    let (endpoints, _) = resolve_tmdb_endpoints(&state);
    for (base, api_key) in endpoints {
        let st_q = DiscoverQuery {
            media_type: "tv".to_string(),
            network: "213|49".to_string(),
            sort: "popularity.desc".to_string(),
            ..Default::default()
        };
        let top_q = DiscoverQuery {
            media_type: "movie".to_string(),
            rating_min: Some(7.5),
            sort: "vote_average.desc".to_string(),
            ..Default::default()
        };
        let (tr, mv, tv, an, st, top) = tokio::join!(
            fetch_tmdb(&client, &base, &api_key, "", "trending", 1),
            fetch_tmdb(&client, &base, &api_key, "", "movies", 1),
            fetch_tmdb(&client, &base, &api_key, "", "series", 1),
            fetch_tmdb(&client, &base, &api_key, "", "anime", 1),
            fetch_tmdb_discover(&client, &base, &api_key, &st_q),
            fetch_tmdb_discover(&client, &base, &api_key, &top_q),
        );

        let mut shelves = Vec::new();
        for (id, title, res) in [
            ("trending", "Сейчас смотрят", tr),
            ("movies", "Популярные фильмы", mv),
            ("series", "Популярные сериалы", tv),
            ("streaming", "Хиты Netflix и HBO", st),
            ("anime", "Популярное аниме", an),
            ("top_rated", "Высокий рейтинг", top),
        ] {
            if let Ok(items) = res
                && !items.is_empty()
            {
                shelves.push(WatchShelf {
                    id: id.to_string(),
                    title: title.to_string(),
                    items,
                });
            }
        }

        if !shelves.is_empty() {
            return Json(WatchHomeResp {
                ok: true,
                shelves,
                message: None,
            });
        }
    }

    let (mv, tv) = tokio::join!(
        fetch_cinemeta_catalog(&client, "", "movies"),
        fetch_cinemeta_catalog(&client, "", "series"),
    );
    let mut shelves = Vec::new();
    if let Ok(items) = mv
        && !items.is_empty()
    {
        shelves.push(WatchShelf {
            id: "movies".to_string(),
            title: "Популярные фильмы".to_string(),
            items,
        });
    }
    if let Ok(items) = tv
        && !items.is_empty()
    {
        shelves.push(WatchShelf {
            id: "series".to_string(),
            title: "Популярные сериалы".to_string(),
            items,
        });
    }

    Json(WatchHomeResp {
        ok: !shelves.is_empty(),
        shelves,
        message: None,
    })
}

fn parse_tmdb_item(item: &serde_json::Value, forced_type: Option<&str>) -> Option<WatchMediaItem> {
    let media_type = forced_type
        .map(ToOwned::to_owned)
        .or_else(|| {
            item.get("media_type")
                .and_then(|v| v.as_str())
                .map(ToOwned::to_owned)
        })
        .unwrap_or_else(|| {
            if item.get("first_air_date").is_some() {
                "tv".to_string()
            } else {
                "movie".to_string()
            }
        });
    if media_type == "person" {
        return None;
    }
    let title = item
        .get("title")
        .or_else(|| item.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if title.is_empty() {
        return None;
    }
    let original_title = item
        .get("original_title")
        .or_else(|| item.get("original_name"))
        .and_then(|v| v.as_str())
        .unwrap_or(&title)
        .to_string();
    let date = item
        .get("release_date")
        .or_else(|| item.get("first_air_date"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let year = date.chars().take(4).collect::<String>();
    let poster = item
        .get("poster_path")
        .and_then(|v| v.as_str())
        .map(|p| format!("{DEFAULT_TMDB_IMG}{p}"))
        .unwrap_or_default();
    let backdrop = item
        .get("backdrop_path")
        .and_then(|v| v.as_str())
        .map(|p| format!("{DEFAULT_TMDB_BACKDROP}{p}"))
        .unwrap_or_default();
    let overview = item
        .get("overview")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let rating = item
        .get("vote_average")
        .and_then(|v| v.as_f64())
        .filter(|&r| r > 0.0)
        .map(|r| format!("{r:.1}"))
        .unwrap_or_default();
    let tmdb_id = item.get("id").and_then(|v| v.as_u64());

    Some(WatchMediaItem {
        id: format!("tmdb_{}", tmdb_id.unwrap_or(0)),
        title,
        original_title,
        year,
        media_type,
        poster,
        backdrop,
        overview,
        rating,
        tmdb_id,
        imdb_id: None,
    })
}

async fn fetch_tmdb(
    client: &reqwest::Client,
    base: &str,
    api_key: &str,
    q: &str,
    category: &str,
    page: u32,
) -> anyhow::Result<Vec<WatchMediaItem>> {
    let (path, forced_type) = if !q.is_empty() {
        ("/search/multi", None)
    } else {
        match category {
            "movies" => ("/movie/popular", Some("movie")),
            "series" => ("/tv/popular", Some("tv")),
            "anime" => ("/discover/tv", Some("tv")),
            _ => ("/trending/all/week", None),
        }
    };

    let mut url = url::Url::parse(&format!("{base}{path}"))?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("language", "ru-RU");
        pairs.append_pair("page", &page.to_string());
        if !api_key.is_empty() {
            pairs.append_pair("api_key", api_key);
        }
        if !q.is_empty() {
            pairs.append_pair("query", q);
            pairs.append_pair("include_adult", "false");
        } else if category == "anime" {
            pairs.append_pair("with_genres", "16");
            pairs.append_pair("with_original_language", "ja");
            pairs.append_pair("sort_by", "popularity.desc");
        }
    }

    let val: serde_json::Value = client.get(url).send().await?.json().await?;
    let results = val
        .get("results")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let out = results
        .into_iter()
        .take(28)
        .filter_map(|item| parse_tmdb_item(&item, forced_type))
        .collect();
    Ok(out)
}

async fn fetch_cinemeta_catalog(
    client: &reqwest::Client,
    q: &str,
    category: &str,
) -> anyhow::Result<Vec<WatchMediaItem>> {
    let mut urls = Vec::new();
    if q.is_empty() {
        if category == "series" {
            urls.push((
                format!("{CINEMETA_BASE}/catalog/series/top.json"),
                "tv".to_string(),
            ));
        } else {
            urls.push((
                format!("{CINEMETA_BASE}/catalog/movie/top.json"),
                "movie".to_string(),
            ));
        }
    } else {
        let encoded = encode_uri_component(q);
        if category != "series" {
            urls.push((
                format!("{CINEMETA_BASE}/catalog/movie/top/search={encoded}.json"),
                "movie".to_string(),
            ));
        }
        if category != "movies" {
            urls.push((
                format!("{CINEMETA_BASE}/catalog/series/top/search={encoded}.json"),
                "tv".to_string(),
            ));
        }
    }

    let mut out = Vec::new();
    for (url, default_type) in urls {
        let Ok(resp) = client.get(&url).send().await else {
            continue;
        };
        let Ok(val) = resp.json::<serde_json::Value>().await else {
            continue;
        };
        let Some(metas) = val.get("metas").and_then(|v| v.as_array()) else {
            continue;
        };
        for m in metas.iter().take(18) {
            let title = m
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if title.is_empty() {
                continue;
            }
            let imdb_id = m
                .get("imdb_id")
                .or_else(|| m.get("id"))
                .and_then(|v| v.as_str())
                .filter(|s| s.starts_with("tt"))
                .map(ToOwned::to_owned);
            let mtype = match m.get("type").and_then(|v| v.as_str()) {
                Some("series") => "tv".to_string(),
                Some("movie") => "movie".to_string(),
                _ => default_type.clone(),
            };
            let year = m
                .get("releaseInfo")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .chars()
                .take(4)
                .collect();
            let poster = m
                .get("poster")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let overview = m
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let rating = m
                .get("imdbRating")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            out.push(WatchMediaItem {
                id: imdb_id
                    .clone()
                    .unwrap_or_else(|| format!("cm_{}", out.len())),
                title: title.clone(),
                original_title: title,
                year,
                media_type: mtype,
                poster,
                backdrop: String::new(),
                overview,
                rating,
                tmdb_id: None,
                imdb_id,
            });
        }
    }
    Ok(out)
}

#[derive(Deserialize)]
pub struct WatchMetaQuery {
    #[serde(default)]
    pub media_type: String,
    pub tmdb_id: Option<u64>,
}

#[derive(Serialize)]
pub struct SeasonInfo {
    pub season_number: u32,
    pub episode_count: u32,
    pub name: String,
}

#[derive(Serialize, Clone)]
pub struct EpisodeAirInfo {
    pub season_number: u32,
    pub episode_number: u32,
    pub name: String,
    pub air_date: String,
}

#[derive(Serialize)]
pub struct TrailerItem {
    pub key: String,
    pub name: String,
    pub site: String,
}

#[derive(Serialize)]
pub struct PersonCredit {
    pub id: u64,
    pub name: String,
    pub role: String,
    pub photo: String,
}

#[derive(Serialize)]
pub struct CollectionInfo {
    pub id: u64,
    pub name: String,
    pub parts: Vec<WatchMediaItem>,
}

#[derive(Serialize, Default)]
pub struct WatchMetaResp {
    pub ok: bool,
    pub imdb_id: Option<String>,
    pub seasons: Vec<SeasonInfo>,
    pub tagline: String,
    pub runtime: u32,
    pub genres: Vec<String>,
    pub vote_average: String,
    pub status: String,
    pub next_episode: Option<EpisodeAirInfo>,
    pub last_episode: Option<EpisodeAirInfo>,
    pub trailers: Vec<TrailerItem>,
    pub cast: Vec<PersonCredit>,
    pub collection: Option<CollectionInfo>,
    pub similar: Vec<WatchMediaItem>,
}

fn extract_youtube_trailers(val: &serde_json::Value) -> Vec<TrailerItem> {
    let mut items = Vec::new();
    let Some(arr) = val
        .get("videos")
        .and_then(|v| v.get("results"))
        .or_else(|| val.get("results"))
        .and_then(|v| v.as_array())
    else {
        return items;
    };
    for v in arr {
        let site = v.get("site").and_then(|x| x.as_str()).unwrap_or("");
        let key = v.get("key").and_then(|x| x.as_str()).unwrap_or("");
        let kind = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
        if site.eq_ignore_ascii_case("YouTube")
            && !key.is_empty()
            && matches!(kind, "Trailer" | "Teaser" | "Clip" | "")
        {
            items.push(TrailerItem {
                key: key.to_string(),
                name: v
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or("Трейлер")
                    .to_string(),
                site: "YouTube".to_string(),
            });
        }
    }
    items
}

fn parse_episode_air(val: Option<&serde_json::Value>) -> Option<EpisodeAirInfo> {
    let ep = val?;
    let air_date = ep
        .get("air_date")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if air_date.is_empty() {
        return None;
    }
    Some(EpisodeAirInfo {
        season_number: ep.get("season_number").and_then(|v| v.as_u64()).unwrap_or(1) as u32,
        episode_number: ep.get("episode_number").and_then(|v| v.as_u64()).unwrap_or(1) as u32,
        name: ep
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        air_date,
    })
}

pub async fn watch_meta(
    State(state): State<ServerState>,
    Query(query): Query<WatchMetaQuery>,
) -> Json<WatchMetaResp> {
    let Some(tmdb_id) = query.tmdb_id else {
        return Json(WatchMetaResp::default());
    };
    let media_type = if query.media_type == "tv" {
        "tv"
    } else {
        "movie"
    };
    let Ok(client) = build_http_client(10) else {
        return Json(WatchMetaResp::default());
    };

    let (endpoints, _) = resolve_tmdb_endpoints(&state);
    for (base, api_key) in endpoints {
        let mut detail_url = match url::Url::parse(&format!("{base}/{media_type}/{tmdb_id}")) {
            Ok(u) => u,
            Err(_) => continue,
        };
        {
            let mut p = detail_url.query_pairs_mut();
            p.append_pair("language", "ru-RU");
            p.append_pair(
                "append_to_response",
                "external_ids,videos,credits,similar,recommendations",
            );
            if !api_key.is_empty() {
                p.append_pair("api_key", &api_key);
            }
        }

        let Ok(resp) = client.get(detail_url).send().await else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(val) = resp.json::<serde_json::Value>().await else {
            continue;
        };

        let imdb_id = val
            .get("external_ids")
            .and_then(|e| e.get("imdb_id"))
            .or_else(|| val.get("imdb_id"))
            .and_then(|v| v.as_str())
            .filter(|s| s.starts_with("tt"))
            .map(ToOwned::to_owned);

        let mut seasons = Vec::new();
        if let Some(arr) = val.get("seasons").and_then(|v| v.as_array()) {
            let mut specials = Vec::new();
            for s in arr {
                let snum = s.get("season_number").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                let ep_count = s
                    .get("episode_count")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(1)
                    .max(1) as u32;
                let name = s
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let info = SeasonInfo {
                    season_number: snum,
                    episode_count: ep_count,
                    name: if name.is_empty() {
                        format!("Сезон {snum}")
                    } else {
                        name
                    },
                };
                if snum == 0 {
                    specials.push(info);
                } else {
                    seasons.push(info);
                }
            }
            if seasons.is_empty() {
                seasons = specials;
            }
        }

        let tagline = val
            .get("tagline")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let runtime = val
            .get("runtime")
            .and_then(|v| v.as_u64())
            .or_else(|| {
                val.get("episode_run_time")
                    .and_then(|a| a.as_array())
                    .and_then(|a| a.first())
                    .and_then(|v| v.as_u64())
            })
            .unwrap_or(0) as u32;
        let genres: Vec<String> = val
            .get("genres")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|g| g.get("name").and_then(|n| n.as_str()).map(ToOwned::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let vote_average = val
            .get("vote_average")
            .and_then(|v| v.as_f64())
            .filter(|&r| r > 0.0)
            .map(|r| format!("{r:.1}"))
            .unwrap_or_default();
        let status = val
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let next_episode = parse_episode_air(val.get("next_episode_to_air"));
        let last_episode = parse_episode_air(val.get("last_episode_to_air"));

        let mut trailers = extract_youtube_trailers(&val);
        if trailers.is_empty()
            && let Ok(mut v_url) = url::Url::parse(&format!("{base}/{media_type}/{tmdb_id}/videos"))
        {
            v_url.query_pairs_mut().append_pair("language", "en-US");
            if !api_key.is_empty() {
                v_url.query_pairs_mut().append_pair("api_key", &api_key);
            }
            if let Ok(vr) = client.get(v_url).send().await
                && let Ok(vv) = vr.json::<serde_json::Value>().await
            {
                trailers = extract_youtube_trailers(&vv);
            }
        }
        trailers.truncate(6);

        let mut cast = Vec::new();
        let mut seen_people = HashSet::new();
        if let Some(crew) = val
            .get("credits")
            .and_then(|c| c.get("crew"))
            .and_then(|v| v.as_array())
        {
            for p in crew {
                let job = p.get("job").and_then(|v| v.as_str()).unwrap_or("");
                if job != "Director" {
                    continue;
                }
                if let Some(pid) = p.get("id").and_then(|v| v.as_u64())
                    && seen_people.insert(pid)
                {
                    let name = p.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let photo = p
                        .get("profile_path")
                        .and_then(|v| v.as_str())
                        .map(|pp| format!("https://imagetmdb.com/t/p/w185{pp}"))
                        .unwrap_or_default();
                    if !name.is_empty() {
                        cast.push(PersonCredit {
                            id: pid,
                            name,
                            role: "Режиссёр".to_string(),
                            photo,
                        });
                    }
                }
            }
        }
        if let Some(actors) = val
            .get("credits")
            .and_then(|c| c.get("cast"))
            .and_then(|v| v.as_array())
        {
            for p in actors.iter().take(16) {
                if let Some(pid) = p.get("id").and_then(|v| v.as_u64())
                    && seen_people.insert(pid)
                {
                    let name = p.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let role = p
                        .get("character")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Актёр")
                        .to_string();
                    let photo = p
                        .get("profile_path")
                        .and_then(|v| v.as_str())
                        .map(|pp| format!("https://imagetmdb.com/t/p/w185{pp}"))
                        .unwrap_or_default();
                    if !name.is_empty() {
                        cast.push(PersonCredit {
                            id: pid,
                            name,
                            role,
                            photo,
                        });
                    }
                }
            }
        }

        let mut collection = None;
        if let Some(col_id) = val
            .get("belongs_to_collection")
            .and_then(|c| c.get("id"))
            .and_then(|v| v.as_u64())
            && let Ok(mut c_url) = url::Url::parse(&format!("{base}/collection/{col_id}"))
        {
            c_url.query_pairs_mut().append_pair("language", "ru-RU");
            if !api_key.is_empty() {
                c_url.query_pairs_mut().append_pair("api_key", &api_key);
            }
            if let Ok(cr) = client.get(c_url).send().await
                && let Ok(cv) = cr.json::<serde_json::Value>().await
            {
                let cname = cv
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Франшиза")
                    .to_string();
                let mut parts: Vec<WatchMediaItem> = cv
                    .get("parts")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|p| parse_tmdb_item(p, Some("movie")))
                            .collect()
                    })
                    .unwrap_or_default();
                parts.sort_by(|a, b| a.year.cmp(&b.year));
                if !parts.is_empty() {
                    collection = Some(CollectionInfo {
                        id: col_id,
                        name: cname,
                        parts,
                    });
                }
            }
        }

        let mut similar = Vec::new();
        let mut seen_sim = HashSet::new();
        for key in ["recommendations", "similar"] {
            if let Some(arr) = val
                .get(key)
                .and_then(|x| x.get("results"))
                .and_then(|x| x.as_array())
            {
                for item in arr {
                    if let Some(parsed) = parse_tmdb_item(item, Some(media_type))
                        && let Some(tid) = parsed.tmdb_id
                        && tid != tmdb_id
                        && seen_sim.insert(tid)
                    {
                        similar.push(parsed);
                    }
                }
            }
        }
        similar.truncate(16);

        return Json(WatchMetaResp {
            ok: true,
            imdb_id,
            seasons,
            tagline,
            runtime,
            genres,
            vote_average,
            status,
            next_episode,
            last_episode,
            trailers,
            cast,
            collection,
            similar,
        });
    }

    Json(WatchMetaResp::default())
}

#[derive(Deserialize)]
pub struct PersonQuery {
    pub id: u64,
}

#[derive(Serialize, Default)]
pub struct WatchPersonResp {
    pub ok: bool,
    pub id: u64,
    pub name: String,
    pub biography: String,
    pub birthday: String,
    pub place_of_birth: String,
    pub photo: String,
    pub credits: Vec<WatchMediaItem>,
}

pub async fn watch_person(
    State(state): State<ServerState>,
    Query(query): Query<PersonQuery>,
) -> Json<WatchPersonResp> {
    let Ok(client) = build_http_client(10) else {
        return Json(WatchPersonResp::default());
    };
    let (endpoints, _) = resolve_tmdb_endpoints(&state);
    for (base, api_key) in endpoints {
        let mut url = match url::Url::parse(&format!("{base}/person/{}", query.id)) {
            Ok(u) => u,
            Err(_) => continue,
        };
        {
            let mut p = url.query_pairs_mut();
            p.append_pair("language", "ru-RU");
            p.append_pair("append_to_response", "combined_credits");
            if !api_key.is_empty() {
                p.append_pair("api_key", &api_key);
            }
        }
        let Ok(resp) = client.get(url).send().await else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(val) = resp.json::<serde_json::Value>().await else {
            continue;
        };
        let name = val
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if name.is_empty() {
            continue;
        }
        let biography = val
            .get("biography")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let birthday = val
            .get("birthday")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let place_of_birth = val
            .get("place_of_birth")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let photo = val
            .get("profile_path")
            .and_then(|v| v.as_str())
            .map(|p| format!("https://imagetmdb.com/t/p/w342{p}"))
            .unwrap_or_default();

        let mut seen = HashSet::new();
        let mut scored: Vec<(f64, WatchMediaItem)> = Vec::new();
        for section in ["cast", "crew"] {
            if let Some(arr) = val
                .get("combined_credits")
                .and_then(|c| c.get(section))
                .and_then(|v| v.as_array())
            {
                for item in arr {
                    if let Some(parsed) = parse_tmdb_item(item, None)
                        && !parsed.poster.is_empty()
                    {
                        let key = format!("{}_{}", parsed.media_type, parsed.tmdb_id.unwrap_or(0));
                        if seen.insert(key) {
                            let pop = item.get("popularity").and_then(|v| v.as_f64()).unwrap_or(0.0);
                            scored.push((pop, parsed));
                        }
                    }
                }
            }
        }
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        let credits = scored.into_iter().take(40).map(|(_, x)| x).collect();

        return Json(WatchPersonResp {
            ok: true,
            id: query.id,
            name,
            biography,
            birthday,
            place_of_birth,
            photo,
            credits,
        });
    }

    Json(WatchPersonResp::default())
}

#[derive(Deserialize, Default)]
pub struct DiscoverQuery {
    #[serde(default)]
    pub media_type: String,
    #[serde(default)]
    pub genre: String,
    #[serde(default)]
    pub year_from: Option<u32>,
    #[serde(default)]
    pub year_to: Option<u32>,
    #[serde(default)]
    pub rating_min: Option<f64>,
    #[serde(default)]
    pub country: String,
    #[serde(default)]
    pub sort: String,
    #[serde(default)]
    pub network: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub page: Option<u32>,
}

async fn fetch_tmdb_discover(
    client: &reqwest::Client,
    base: &str,
    api_key: &str,
    query: &DiscoverQuery,
) -> anyhow::Result<Vec<WatchMediaItem>> {
    let mtype = if query.media_type == "tv" {
        "tv"
    } else {
        "movie"
    };
    let sort = match query.sort.as_str() {
        "vote_average.desc" | "popularity.desc" | "revenue.desc" => query.sort.as_str(),
        "primary_release_date.desc" => {
            if mtype == "tv" {
                "first_air_date.desc"
            } else {
                "primary_release_date.desc"
            }
        }
        _ => "popularity.desc",
    };

    let mut url = url::Url::parse(&format!("{base}/discover/{mtype}"))?;
    {
        let mut p = url.query_pairs_mut();
        p.append_pair("language", "ru-RU");
        p.append_pair("page", &query.page.unwrap_or(1).max(1).to_string());
        p.append_pair("sort_by", sort);
        p.append_pair("include_adult", "false");
        if !api_key.is_empty() {
            p.append_pair("api_key", api_key);
        }
        if !query.genre.trim().is_empty() {
            p.append_pair("with_genres", query.genre.trim());
        }
        if let Some(yf) = query.year_from.filter(|&y| y >= 1920) {
            let key = if mtype == "tv" {
                "first_air_date.gte"
            } else {
                "primary_release_date.gte"
            };
            p.append_pair(key, &format!("{yf}-01-01"));
        }
        if let Some(yt) = query.year_to.filter(|&y| y >= 1920) {
            let key = if mtype == "tv" {
                "first_air_date.lte"
            } else {
                "primary_release_date.lte"
            };
            p.append_pair(key, &format!("{yt}-12-31"));
        }
        if let Some(r) = query.rating_min.filter(|&r| r > 0.0) {
            p.append_pair("vote_average.gte", &format!("{r:.1}"));
            p.append_pair("vote_count.gte", "50");
        } else if sort == "vote_average.desc" {
            p.append_pair("vote_count.gte", "200");
        }
        if !query.country.trim().is_empty() {
            p.append_pair("with_origin_country", query.country.trim());
        }
        if !query.network.trim().is_empty() && mtype == "tv" {
            p.append_pair("with_networks", query.network.trim());
        }
        if !query.company.trim().is_empty() {
            p.append_pair("with_companies", query.company.trim());
        }
        if !query.lang.trim().is_empty() {
            p.append_pair("with_original_language", query.lang.trim());
        }
    }

    let val: serde_json::Value = client.get(url).send().await?.json().await?;
    let results = val
        .get("results")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    Ok(results
        .into_iter()
        .take(28)
        .filter_map(|item| parse_tmdb_item(&item, Some(mtype)))
        .collect())
}

pub async fn watch_discover(
    State(state): State<ServerState>,
    Query(query): Query<DiscoverQuery>,
) -> Json<WatchSearchResp> {
    let client = match build_http_client(10) {
        Ok(c) => c,
        Err(err) => {
            return Json(WatchSearchResp {
                ok: false,
                source: "error".to_string(),
                items: Vec::new(),
                message: Some(err),
            });
        }
    };
    let (endpoints, _) = resolve_tmdb_endpoints(&state);
    for (base, api_key) in endpoints {
        if let Ok(items) = fetch_tmdb_discover(&client, &base, &api_key, &query).await {
            return Json(WatchSearchResp {
                ok: true,
                source: "tmdb".to_string(),
                items,
                message: None,
            });
        }
    }
    Json(WatchSearchResp {
        ok: false,
        source: "tmdb".to_string(),
        items: Vec::new(),
        message: Some("Не удалось загрузить подборку".to_string()),
    })
}

#[derive(Deserialize)]
pub struct CalendarQuery {
    #[serde(default)]
    pub ids: String,
}

#[derive(Serialize)]
pub struct CalendarEntry {
    pub tmdb_id: u64,
    pub show_name: String,
    pub poster: String,
    pub status: String,
    pub air_date: String,
    pub season_number: u32,
    pub episode_number: u32,
    pub episode_name: String,
}

#[derive(Serialize)]
pub struct CalendarResp {
    pub ok: bool,
    pub upcoming: Vec<CalendarEntry>,
    pub recent: Vec<CalendarEntry>,
}

pub async fn watch_calendar(
    State(state): State<ServerState>,
    Query(query): Query<CalendarQuery>,
) -> Json<CalendarResp> {
    let ids: Vec<u64> = query
        .ids
        .split(',')
        .filter_map(|s| s.trim().parse::<u64>().ok())
        .take(20)
        .collect();
    if ids.is_empty() {
        return Json(CalendarResp {
            ok: true,
            upcoming: Vec::new(),
            recent: Vec::new(),
        });
    }
    let Ok(client) = build_http_client(10) else {
        return Json(CalendarResp {
            ok: false,
            upcoming: Vec::new(),
            recent: Vec::new(),
        });
    };
    let (endpoints, _) = resolve_tmdb_endpoints(&state);
    let Some((base, api_key)) = endpoints.into_iter().next() else {
        return Json(CalendarResp {
            ok: false,
            upcoming: Vec::new(),
            recent: Vec::new(),
        });
    };

    let mut handles = Vec::new();
    for id in ids {
        let client = client.clone();
        let base = base.clone();
        let api_key = api_key.clone();
        handles.push(tokio::spawn(async move {
            let mut url = url::Url::parse(&format!("{base}/tv/{id}")).ok()?;
            url.query_pairs_mut().append_pair("language", "ru-RU");
            if !api_key.is_empty() {
                url.query_pairs_mut().append_pair("api_key", &api_key);
            }
            let resp = client.get(url).send().await.ok()?;
            if !resp.status().is_success() {
                return None;
            }
            resp.json::<serde_json::Value>().await.ok().map(|v| (id, v))
        }));
    }

    let mut upcoming = Vec::new();
    let mut recent = Vec::new();
    for h in handles {
        if let Ok(Some((id, v))) = h.await {
            let show_name = v
                .get("name")
                .and_then(|x| x.as_str())
                .unwrap_or("Сериал")
                .to_string();
            let poster = v
                .get("poster_path")
                .and_then(|x| x.as_str())
                .map(|p| format!("{DEFAULT_TMDB_IMG}{p}"))
                .unwrap_or_default();
            let status = v
                .get("status")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();

            if let Some(ep) = parse_episode_air(v.get("next_episode_to_air")) {
                upcoming.push(CalendarEntry {
                    tmdb_id: id,
                    show_name: show_name.clone(),
                    poster: poster.clone(),
                    status: status.clone(),
                    air_date: ep.air_date,
                    season_number: ep.season_number,
                    episode_number: ep.episode_number,
                    episode_name: ep.name,
                });
            }
            if let Some(ep) = parse_episode_air(v.get("last_episode_to_air")) {
                recent.push(CalendarEntry {
                    tmdb_id: id,
                    show_name,
                    poster,
                    status,
                    air_date: ep.air_date,
                    season_number: ep.season_number,
                    episode_number: ep.episode_number,
                    episode_name: ep.name,
                });
            }
        }
    }

    upcoming.sort_by(|a, b| a.air_date.cmp(&b.air_date));
    recent.sort_by(|a, b| b.air_date.cmp(&a.air_date));

    Json(CalendarResp {
        ok: true,
        upcoming,
        recent,
    })
}

#[derive(Deserialize)]
pub struct ProfileExportReq {
    pub data: serde_json::Value,
}

#[derive(Serialize)]
pub struct ProfileExportResp {
    pub ok: bool,
    pub path: Option<String>,
    pub message: Option<String>,
}

pub async fn watch_profile_export(
    Json(req): Json<ProfileExportReq>,
) -> Json<ProfileExportResp> {
    let pretty = match serde_json::to_string_pretty(&req.data) {
        Ok(s) => s,
        Err(err) => {
            return Json(ProfileExportResp {
                ok: false,
                path: None,
                message: Some(err.to_string()),
            });
        }
    };
    let picked = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Экспорт профиля Aether")
            .set_file_name("aether-profile.json")
            .add_filter("JSON", &["json"])
            .save_file()
    })
    .await
    .ok()
    .flatten();

    let Some(path) = picked else {
        return Json(ProfileExportResp {
            ok: false,
            path: None,
            message: None,
        });
    };

    match tokio::fs::write(&path, pretty).await {
        Ok(()) => Json(ProfileExportResp {
            ok: true,
            path: Some(path.to_string_lossy().to_string()),
            message: None,
        }),
        Err(err) => Json(ProfileExportResp {
            ok: false,
            path: None,
            message: Some(format!("Ошибка записи файла: {err}")),
        }),
    }
}

#[derive(Serialize)]
pub struct ProfileImportResp {
    pub ok: bool,
    pub data: Option<serde_json::Value>,
    pub message: Option<String>,
}

pub async fn watch_profile_import() -> Json<ProfileImportResp> {
    let picked = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Импорт профиля Aether")
            .add_filter("JSON", &["json"])
            .pick_file()
    })
    .await
    .ok()
    .flatten();

    let Some(path) = picked else {
        return Json(ProfileImportResp {
            ok: false,
            data: None,
            message: None,
        });
    };

    match tokio::fs::read_to_string(&path).await {
        Ok(raw) => match serde_json::from_str::<serde_json::Value>(&raw) {
            Ok(data) => Json(ProfileImportResp {
                ok: true,
                data: Some(data),
                message: None,
            }),
            Err(err) => Json(ProfileImportResp {
                ok: false,
                data: None,
                message: Some(format!("Некорректный JSON-профиль: {err}")),
            }),
        },
        Err(err) => Json(ProfileImportResp {
            ok: false,
            data: None,
            message: Some(format!("Не удалось прочитать файл: {err}")),
        }),
    }
}

#[derive(Deserialize)]
pub struct WatchTorrentsQuery {
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub original_title: String,
    #[serde(default)]
    pub year: String,
    #[serde(default)]
    pub media_type: String,
    #[serde(default)]
    pub imdb_id: String,
    pub season: Option<u32>,
    pub episode: Option<u32>,
}

#[derive(Serialize, Clone)]
pub struct WatchTorrentResult {
    pub title: String,
    pub magnet: String,
    pub size_bytes: u64,
    pub size_str: String,
    pub seeds: u64,
    pub peers: u64,
    pub quality: String,
    pub resolution: String,
    pub hdr: bool,
    pub voices: String,
    pub tracker: String,
    pub source: String,
    pub file_idx: Option<usize>,
    pub is_ru: bool,
}

#[derive(Serialize)]
pub struct WatchTorrentsResp {
    pub ok: bool,
    pub items: Vec<WatchTorrentResult>,
    pub message: Option<String>,
}

fn detect_resolution(quality: &str, title: &str) -> String {
    let combined = format!("{quality} {title}").to_ascii_lowercase();
    if combined.contains("2160") || combined.contains("4k") || combined.contains("uhd") {
        "2160p".to_string()
    } else if combined.contains("1080") {
        "1080p".to_string()
    } else if combined.contains("720") {
        "720p".to_string()
    } else if combined.contains("480") {
        "480p".to_string()
    } else {
        String::new()
    }
}

fn detect_hdr(quality: &str, title: &str) -> bool {
    let combined = format!(" {quality} {title} ").to_ascii_lowercase();
    combined.contains("hdr")
        || combined.contains("dolby vision")
        || combined.contains(" dv ")
        || combined.contains("dovi")
}

pub async fn watch_torrents(
    State(state): State<ServerState>,
    Query(query): Query<WatchTorrentsQuery>,
) -> Json<WatchTorrentsResp> {
    let q = query.q.trim().to_string();
    let original_title = query.original_title.trim().to_string();
    let imdb_id = query.imdb_id.trim().to_string();
    if q.is_empty() && original_title.is_empty() && !imdb_id.starts_with("tt") {
        return Json(WatchTorrentsResp {
            ok: true,
            items: Vec::new(),
            message: None,
        });
    }

    let jacred_url = {
        let cfg = state.config.read().unwrap_or_else(|e| e.into_inner());
        cfg.jacred_url.trim().trim_end_matches('/').to_string()
    };

    let client = match build_http_client(12) {
        Ok(c) => c,
        Err(err) => {
            return Json(WatchTorrentsResp {
                ok: false,
                items: Vec::new(),
                message: Some(err),
            });
        }
    };

    let season = query.season.unwrap_or(1).max(1);
    let episode = query.episode.unwrap_or(1).max(1);
    let is_tv = query.media_type == "tv" || query.media_type == "series";

    let tio_fut = async {
        if imdb_id.starts_with("tt") {
            fetch_torrentio(&client, &imdb_id, is_tv, season, episode).await
        } else {
            Ok(Vec::new())
        }
    };

    let jr_fut = async {
        if jacred_url.is_empty() {
            Ok(Vec::new())
        } else {
            fetch_jacred(&client, &jacred_url, &q, &original_title, query.year.trim()).await
        }
    };

    let (tio_res, jr_res) = tokio::join!(tio_fut, jr_fut);

    let mut combined = Vec::new();
    let mut errors = Vec::new();

    match tio_res {
        Ok(items) => combined.extend(items),
        Err(err) => errors.push(format!("Torrentio: {err}")),
    }
    match jr_res {
        Ok(items) => combined.extend(items),
        Err(err) => errors.push(format!("JacRed: {err}")),
    }

    let mut seen_hashes = HashSet::new();
    let mut deduped = Vec::new();
    for item in combined {
        if let Some(hash) = extract_btih(&item.magnet) {
            let key = format!("{hash}:{}", item.file_idx.unwrap_or(usize::MAX));
            if !seen_hashes.insert(key) {
                continue;
            }
        }
        deduped.push(item);
    }

    let target_year = query.year.trim();
    deduped.sort_by(|a, b| {
        let a_yr = !target_year.is_empty() && a.title.contains(target_year);
        let b_yr = !target_year.is_empty() && b.title.contains(target_year);
        b.is_ru
            .cmp(&a.is_ru)
            .then_with(|| b_yr.cmp(&a_yr))
            .then_with(|| b.seeds.cmp(&a.seeds))
    });
    deduped.truncate(80);

    let ok = !deduped.is_empty() || errors.is_empty();
    let message = if deduped.is_empty() && !errors.is_empty() {
        Some(errors.join(" | "))
    } else {
        None
    };

    Json(WatchTorrentsResp {
        ok,
        items: deduped,
        message,
    })
}

async fn fetch_torrentio(
    client: &reqwest::Client,
    imdb_id: &str,
    is_tv: bool,
    season: u32,
    episode: u32,
) -> Result<Vec<WatchTorrentResult>, String> {
    let url = if is_tv {
        format!("{TORRENTIO_BASE}/stream/series/{imdb_id}:{season}:{episode}.json")
    } else {
        format!("{TORRENTIO_BASE}/stream/movie/{imdb_id}.json")
    };

    let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let val: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let streams = val
        .get("streams")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut out = Vec::new();
    for s in streams {
        let Some(hash) = s.get("infoHash").and_then(|v| v.as_str()) else {
            continue;
        };
        let hash = hash.trim().to_ascii_lowercase();
        if hash.is_empty() {
            continue;
        }
        let file_idx = s
            .get("fileIdx")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize);
        let raw_name = s.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let quality = raw_name
            .lines()
            .skip(1)
            .collect::<Vec<_>>()
            .join(" ")
            .trim()
            .to_string();

        let raw_title = s.get("title").and_then(|v| v.as_str()).unwrap_or("");
        let lines: Vec<&str> = raw_title.lines().collect();
        let display_title = lines
            .first()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .unwrap_or("Torrent")
            .to_string();

        let (seeds, size_str, tracker) = parse_torrentio_meta(raw_title);
        let is_ru = raw_title.contains('🇷')
            || contains_cyrillic(raw_title)
            || raw_title.to_ascii_lowercase().contains("rus")
            || matches!(
                tracker.to_ascii_lowercase().as_str(),
                "rutracker" | "rutor" | "kinozal" | "nnmclub"
            );

        let mut trackers = Vec::new();
        if let Some(srcs) = s.get("sources").and_then(|v| v.as_array()) {
            for src in srcs {
                if let Some(tr) = src.as_str().and_then(|x| x.strip_prefix("tracker:")) {
                    trackers.push(tr.to_string());
                }
            }
        }
        for dt in DEFAULT_TRACKERS {
            if !trackers.iter().any(|t| t == dt) {
                trackers.push(dt.to_string());
            }
        }
        let mut magnet = format!(
            "magnet:?xt=urn:btih:{hash}&dn={}",
            encode_uri_component(&display_title)
        );
        for tr in trackers.into_iter().take(12) {
            magnet.push_str("&tr=");
            magnet.push_str(&encode_uri_component(&tr));
        }

        let resolution = detect_resolution(&quality, &display_title);
        let hdr = detect_hdr(&quality, &display_title);

        out.push(WatchTorrentResult {
            title: display_title,
            magnet,
            size_bytes: 0,
            size_str,
            seeds,
            peers: 0,
            quality,
            resolution,
            hdr,
            voices: String::new(),
            tracker,
            source: "Torrentio".to_string(),
            file_idx,
            is_ru,
        });
    }
    Ok(out)
}

fn parse_torrentio_meta(raw_title: &str) -> (u64, String, String) {
    let mut seeds = 0u64;
    let mut size_str = String::new();
    let mut tracker = String::new();

    for line in raw_title.lines().skip(1) {
        if let Some(pos) = line.find("👤") {
            let after = line[pos + "👤".len()..].trim_start();
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = digits.parse::<u64>() {
                seeds = n;
            }
        }
        if let Some(pos) = line.find("💾") {
            let after = line[pos + "💾".len()..].trim_start();
            let val = after.split("⚙️").next().unwrap_or(after).trim();
            if !val.is_empty() {
                size_str = val.to_string();
            }
        }
        if let Some(pos) = line.find("⚙️") {
            let after = line[pos + "⚙️".len()..].trim();
            if !after.is_empty() {
                tracker = after.to_string();
            }
        }
    }
    (seeds, size_str, tracker)
}

async fn fetch_jacred(
    client: &reqwest::Client,
    jacred_url: &str,
    q: &str,
    original_title: &str,
    year: &str,
) -> Result<Vec<WatchTorrentResult>, String> {
    let mut queries = Vec::new();
    if !q.is_empty() {
        queries.push(q.to_string());
    }
    if !original_title.is_empty() && !original_title.eq_ignore_ascii_case(q) {
        queries.push(original_title.to_string());
    }

    let mut all_rows = Vec::new();
    let mut last_err = None;

    for term in queries {
        let Ok(mut url) = url::Url::parse(&format!("{jacred_url}/api/v1.0/torrents")) else {
            return Err("Некорректный URL JacRed".to_string());
        };
        url.query_pairs_mut().append_pair("search", &term);

        match client.get(url).send().await {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(arr) = resp.json::<Vec<serde_json::Value>>().await
                    && !arr.is_empty()
                {
                    all_rows = arr;
                    break;
                }
            }
            Ok(resp) => last_err = Some(format!("HTTP {}", resp.status())),
            Err(err) => last_err = Some(err.to_string()),
        }
    }

    if all_rows.is_empty()
        && let Some(err) = last_err
    {
        return Err(err);
    }

    let valid_year = year.len() == 4 && year.chars().all(|c| c.is_ascii_digit());
    let mut out = Vec::new();

    for row in all_rows {
        let magnet = row
            .get("magnet")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if magnet.is_empty() {
            continue;
        }
        let title = row
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Торрент")
            .to_string();
        let size_bytes = row.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
        let size_str = row
            .get("sizeName")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let seeds = row.get("sid").and_then(|v| v.as_u64()).unwrap_or(0);
        let peers = row.get("pir").and_then(|v| v.as_u64()).unwrap_or(0);
        let quality = row
            .get("quality")
            .and_then(|v| {
                v.as_u64()
                    .map(|n| format!("{n}p"))
                    .or_else(|| v.as_str().map(ToOwned::to_owned))
            })
            .unwrap_or_default();
        let voices = row
            .get("voices")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let tracker = row
            .get("tracker")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let released = row
            .get("relased")
            .and_then(|v| v.as_u64())
            .map(|y| y.to_string())
            .unwrap_or_default();

        if valid_year && !released.is_empty() && released != year && !title.contains(year) {
            continue;
        }

        let is_ru = !voices.is_empty()
            || contains_cyrillic(&title)
            || matches!(
                tracker.to_ascii_lowercase().as_str(),
                "rutor"
                    | "rutracker"
                    | "kinozal"
                    | "nnmclub"
                    | "megapeer"
                    | "bitru"
                    | "selezen"
                    | "toloka"
            );

        let resolution = detect_resolution(&quality, &title);
        let hdr = detect_hdr(&quality, &title);

        out.push(WatchTorrentResult {
            title,
            magnet,
            size_bytes,
            size_str,
            seeds,
            peers,
            quality,
            resolution,
            hdr,
            voices,
            tracker,
            source: "JacRed".to_string(),
            file_idx: None,
            is_ru,
        });
    }

    Ok(out)
}

fn contains_cyrillic(s: &str) -> bool {
    s.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c))
}

fn extract_btih(magnet: &str) -> Option<String> {
    let lower = magnet.to_ascii_lowercase();
    let idx = lower.find("xt=urn:btih:")?;
    let rest = &lower[idx + "xt=urn:btih:".len()..];
    let hash: String = rest.chars().take_while(|c| *c != '&').collect();
    if hash.is_empty() { None } else { Some(hash) }
}

#[derive(Deserialize)]
pub struct WatchBalancersQuery {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub original_title: String,
    #[serde(default)]
    pub year: String,
    #[serde(default)]
    pub tmdb_id: Option<u64>,
    #[serde(default)]
    pub imdb_id: Option<String>,
}

#[derive(Serialize)]
pub struct BalancerEntry {
    pub name: String,
    pub url: String,
}

#[derive(Serialize, Clone)]
pub struct StreamQuality {
    pub label: String,
    pub url: String,
}

#[derive(Serialize)]
pub struct OnlineStreamItem {
    pub balancer: String,
    pub title: String,
    pub episode: Option<String>,
    pub quality: String,
    pub url: String,
    pub is_hls: bool,
    pub qualities: Vec<StreamQuality>,
}

#[derive(Serialize)]
pub struct WatchBalancersResp {
    pub ok: bool,
    pub configured: bool,
    pub lampac_url: String,
    pub balancers: Vec<BalancerEntry>,
    pub streams: Vec<OnlineStreamItem>,
    pub message: Option<String>,
}

pub async fn watch_balancers(
    State(state): State<ServerState>,
    Query(query): Query<WatchBalancersQuery>,
) -> Json<WatchBalancersResp> {
    let lampac_url = {
        let cfg = state.config.read().unwrap_or_else(|e| e.into_inner());
        cfg.lampac_url.trim().trim_end_matches('/').to_string()
    };

    let client = match build_http_client(10) {
        Ok(c) => c,
        Err(err) => {
            return Json(WatchBalancersResp {
                ok: false,
                configured: !lampac_url.is_empty(),
                lampac_url,
                balancers: Vec::new(),
                streams: Vec::new(),
                message: Some(err),
            });
        }
    };

    let al_fut = fetch_aniliberty_streams(&client, &query.title, &query.original_title);
    let lampac_fut = async {
        if lampac_url.is_empty() {
            Ok(Vec::new())
        } else {
            fetch_lampac_balancers(&client, &lampac_url, &query).await
        }
    };

    let (streams_res, balancers_res) = tokio::join!(al_fut, lampac_fut);
    let streams = streams_res.unwrap_or_default();
    let (balancers, lampac_msg) = match balancers_res {
        Ok(b) => (b, None),
        Err(err) => (Vec::new(), Some(err)),
    };

    let configured = !lampac_url.is_empty() || !streams.is_empty();
    let message = if !streams.is_empty() || !balancers.is_empty() {
        None
    } else if let Some(msg) = lampac_msg {
        Some(msg)
    } else if lampac_url.is_empty() {
        Some("Онлайн-потоки для этого тайтла не найдены (встроенный онлайн-балансер AniLiberty — для аниме). Используйте вкладку «Торренты (Поток)» — там уже работают Torrentio и JacRed, либо укажите URL Lampac в Настройках.".to_string())
    } else {
        Some("Балансеры для этого тайтла не найдены.".to_string())
    };

    Json(WatchBalancersResp {
        ok: true,
        configured,
        lampac_url,
        balancers,
        streams,
        message,
    })
}

async fn fetch_aniliberty_streams(
    client: &reqwest::Client,
    title: &str,
    original_title: &str,
) -> Result<Vec<OnlineStreamItem>, String> {
    let mut terms = Vec::new();
    if !title.trim().is_empty() {
        terms.push(title.trim().to_string());
    }
    if !original_title.trim().is_empty() && !original_title.trim().eq_ignore_ascii_case(title.trim())
    {
        terms.push(original_title.trim().to_string());
    }
    if terms.is_empty() {
        return Ok(Vec::new());
    }

    let mut matched_id: Option<(u64, String)> = None;
    for term in &terms {
        let Ok(mut url) = url::Url::parse(&format!("{ANILIBERTY_BASE}/app/search/releases")) else {
            continue;
        };
        url.query_pairs_mut().append_pair("query", term);
        let Ok(resp) = client.get(url).send().await else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(arr) = resp.json::<Vec<serde_json::Value>>().await else {
            continue;
        };
        let norm_terms: Vec<String> = terms.iter().map(|t| t.to_lowercase()).collect();
        for rel in &arr {
            let main = rel
                .get("name")
                .and_then(|n| n.get("main"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let eng = rel
                .get("name")
                .and_then(|n| n.get("english"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let main_l = main.to_lowercase();
            let eng_l = eng.to_lowercase();
            if norm_terms.iter().any(|t| {
                (!main_l.is_empty() && (main_l.contains(t) || t.contains(&main_l)))
                    || (!eng_l.is_empty() && (eng_l.contains(t) || t.contains(&eng_l)))
            }) && let Some(id) = rel.get("id").and_then(|v| v.as_u64())
            {
                matched_id = Some((id, main.to_string()));
                break;
            }
        }
        if matched_id.is_some() {
            break;
        }
    }

    let Some((rel_id, rel_name)) = matched_id else {
        return Ok(Vec::new());
    };

    let resp = client
        .get(format!("{ANILIBERTY_BASE}/anime/releases/{rel_id}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Ok(Vec::new());
    }
    let val: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let episodes = val
        .get("episodes")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut out = Vec::new();
    for ep in episodes.into_iter().take(60) {
        let ord = ep.get("ordinal").and_then(|v| v.as_u64()).unwrap_or(1);
        let ep_name = ep
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| format!("Серия {ord} — {s}"))
            .unwrap_or_else(|| format!("Серия {ord}"));

        let mut qualities = Vec::new();
        for (field, label) in [
            ("hls_1080", "1080p"),
            ("hls_720", "720p"),
            ("hls_480", "480p"),
        ] {
            if let Some(u) = ep.get(field).and_then(|v| v.as_str())
                && !u.is_empty()
            {
                qualities.push(StreamQuality {
                    label: label.to_string(),
                    url: u.to_string(),
                });
            }
        }
        let Some(best) = qualities.first().cloned() else {
            continue;
        };

        out.push(OnlineStreamItem {
            balancer: "AniLiberty (HLS)".to_string(),
            title: rel_name.clone(),
            episode: Some(ep_name),
            quality: best.label,
            url: best.url,
            is_hls: true,
            qualities,
        });
    }
    Ok(out)
}

async fn fetch_lampac_balancers(
    client: &reqwest::Client,
    lampac_url: &str,
    query: &WatchBalancersQuery,
) -> Result<Vec<BalancerEntry>, String> {
    let Ok(mut url) = url::Url::parse(&format!("{lampac_url}/lite/events")) else {
        return Err("Некорректный URL Lampac".to_string());
    };
    {
        let mut p = url.query_pairs_mut();
        if !query.title.is_empty() {
            p.append_pair("title", &query.title);
        }
        if !query.original_title.is_empty() {
            p.append_pair("original_title", &query.original_title);
        }
        if !query.year.is_empty() {
            p.append_pair("year", &query.year);
        }
        if let Some(id) = query.tmdb_id {
            p.append_pair("id", &id.to_string());
        }
        if let Some(ref imdb) = query.imdb_id
            && !imdb.is_empty()
        {
            p.append_pair("imdb_id", imdb);
        }
    }

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Ошибка подключения к Lampac: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Lampac вернул статус {}", resp.status()));
    }
    let val: serde_json::Value = resp.json().await.unwrap_or(serde_json::Value::Null);
    let mut balancers = Vec::new();
    if let Some(arr) = val.as_array() {
        for item in arr {
            let name = item
                .get("name")
                .or_else(|| item.get("balanser"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let b_url = item
                .get("url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if !name.is_empty() && !b_url.is_empty() {
                balancers.push(BalancerEntry { name, url: b_url });
            }
        }
    }
    Ok(balancers)
}

#[derive(Deserialize)]
pub struct LampacResolveQuery {
    #[serde(default)]
    pub url: String,
}

#[derive(Serialize)]
pub struct LampacResolveResp {
    pub ok: bool,
    pub streams: Vec<OnlineStreamItem>,
    pub message: Option<String>,
}

pub async fn watch_lampac_resolve(
    State(state): State<ServerState>,
    Query(query): Query<LampacResolveQuery>,
) -> (StatusCode, Json<LampacResolveResp>) {
    let lampac_url = {
        let cfg = state.config.read().unwrap_or_else(|e| e.into_inner());
        cfg.lampac_url.trim().trim_end_matches('/').to_string()
    };
    if lampac_url.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(LampacResolveResp {
                ok: false,
                streams: Vec::new(),
                message: Some("URL Lampac не настроен".to_string()),
            }),
        );
    }

    let raw = query.url.trim();
    let Ok(base_parsed) = url::Url::parse(&lampac_url) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(LampacResolveResp {
                ok: false,
                streams: Vec::new(),
                message: Some("Некорректный URL Lampac в настройках".to_string()),
            }),
        );
    };
    let Ok(mut target_url) = url::Url::parse(raw) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(LampacResolveResp {
                ok: false,
                streams: Vec::new(),
                message: Some("Некорректный URL балансера".to_string()),
            }),
        );
    };

    if target_url.host_str() != base_parsed.host_str()
        || target_url.scheme() != base_parsed.scheme()
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(LampacResolveResp {
                ok: false,
                streams: Vec::new(),
                message: Some("URL должен принадлежать настроенному хосту Lampac".to_string()),
            }),
        );
    }

    let has_rjson = target_url.query_pairs().any(|(k, _)| k == "rjson");
    if !has_rjson {
        target_url.query_pairs_mut().append_pair("rjson", "true");
    }

    let client = match build_http_client(12) {
        Ok(c) => c,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(LampacResolveResp {
                    ok: false,
                    streams: Vec::new(),
                    message: Some(err),
                }),
            );
        }
    };

    let Ok(resp) = client.get(target_url).send().await else {
        return (
            StatusCode::BAD_GATEWAY,
            Json(LampacResolveResp {
                ok: false,
                streams: Vec::new(),
                message: Some("Не удалось получить ответ от Lampac".to_string()),
            }),
        );
    };
    let Ok(val) = resp.json::<serde_json::Value>().await else {
        return (
            StatusCode::OK,
            Json(LampacResolveResp {
                ok: false,
                streams: Vec::new(),
                message: Some("Балансер вернул не JSON — откройте во внешнем окне".to_string()),
            }),
        );
    };

    let mut streams = Vec::new();
    extract_lampac_streams(&val, &mut streams);

    (
        StatusCode::OK,
        Json(LampacResolveResp {
            ok: !streams.is_empty(),
            streams,
            message: None,
        }),
    )
}

fn extract_lampac_streams(val: &serde_json::Value, out: &mut Vec<OnlineStreamItem>) {
    match val {
        serde_json::Value::Array(arr) => {
            for item in arr {
                extract_lampac_streams(item, out);
            }
        }
        serde_json::Value::Object(obj) => {
            if let Some(data) = obj.get("data") {
                extract_lampac_streams(data, out);
            }
            if let Some(voices) = obj.get("voices") {
                extract_lampac_streams(voices, out);
            }
            if let Some(seasons) = obj.get("seasons") {
                extract_lampac_streams(seasons, out);
            }
            if let Some(episodes) = obj.get("episodes") {
                extract_lampac_streams(episodes, out);
            }

            let title = obj
                .get("title")
                .or_else(|| obj.get("translate"))
                .or_else(|| obj.get("voice"))
                .and_then(|v| v.as_str())
                .unwrap_or("Поток")
                .to_string();

            let mut qualities = Vec::new();
            if let Some(qmap) = obj.get("quality").and_then(|v| v.as_object()) {
                for (qlabel, qval) in qmap {
                    if let Some(u) = qval.as_str()
                        && (u.starts_with("http://") || u.starts_with("https://"))
                    {
                        qualities.push(StreamQuality {
                            label: qlabel.clone(),
                            url: u.to_string(),
                        });
                    }
                }
            }
            let direct_url = obj
                .get("url")
                .or_else(|| obj.get("file"))
                .and_then(|v| v.as_str())
                .filter(|u| u.starts_with("http://") || u.starts_with("https://"));

            if let Some(u) = direct_url {
                if qualities.is_empty() {
                    qualities.push(StreamQuality {
                        label: "Auto".to_string(),
                        url: u.to_string(),
                    });
                }
                let best = qualities
                    .first()
                    .map(|q| (q.label.clone(), q.url.clone()))
                    .unwrap_or_else(|| ("Auto".to_string(), u.to_string()));
                out.push(OnlineStreamItem {
                    balancer: "Lampac".to_string(),
                    title,
                    episode: obj
                        .get("s")
                        .and_then(|s| s.as_u64())
                        .zip(obj.get("e").and_then(|e| e.as_u64()))
                        .map(|(s, e)| format!("S{s}E{e}")),
                    quality: best.0,
                    url: best.1.clone(),
                    is_hls: best.1.contains(".m3u8"),
                    qualities,
                });
            } else if !qualities.is_empty() {
                let best = &qualities[0];
                out.push(OnlineStreamItem {
                    balancer: "Lampac".to_string(),
                    title,
                    episode: None,
                    quality: best.label.clone(),
                    url: best.url.clone(),
                    is_hls: best.url.contains(".m3u8"),
                    qualities,
                });
            }
        }
        _ => {}
    }
}

#[derive(Deserialize)]
pub struct WatchSubtitlesQuery {
    #[serde(default)]
    pub media_type: String,
    #[serde(default)]
    pub imdb_id: String,
    pub season: Option<u32>,
    pub episode: Option<u32>,
}

#[derive(Serialize)]
pub struct SubtitleEntry {
    pub id: String,
    pub lang: String,
    pub label: String,
    pub url: String,
}

#[derive(Serialize)]
pub struct WatchSubtitlesResp {
    pub ok: bool,
    pub subtitles: Vec<SubtitleEntry>,
}

pub async fn watch_subtitles(Query(query): Query<WatchSubtitlesQuery>) -> Json<WatchSubtitlesResp> {
    let imdb_id = query.imdb_id.trim();
    if !imdb_id.starts_with("tt") {
        return Json(WatchSubtitlesResp {
            ok: false,
            subtitles: Vec::new(),
        });
    }

    let is_tv = query.media_type == "tv" || query.media_type == "series";
    let season = query.season.unwrap_or(1).max(1);
    let episode = query.episode.unwrap_or(1).max(1);
    let url = if is_tv {
        format!("{OPENSUBS_BASE}/subtitles/series/{imdb_id}:{season}:{episode}.json")
    } else {
        format!("{OPENSUBS_BASE}/subtitles/movie/{imdb_id}.json")
    };

    let Ok(client) = build_http_client(8) else {
        return Json(WatchSubtitlesResp {
            ok: false,
            subtitles: Vec::new(),
        });
    };

    let Ok(resp) = client.get(url).send().await else {
        return Json(WatchSubtitlesResp {
            ok: false,
            subtitles: Vec::new(),
        });
    };
    if !resp.status().is_success() {
        return Json(WatchSubtitlesResp {
            ok: false,
            subtitles: Vec::new(),
        });
    }
    let Ok(val) = resp.json::<serde_json::Value>().await else {
        return Json(WatchSubtitlesResp {
            ok: false,
            subtitles: Vec::new(),
        });
    };

    let raw_subs = val
        .get("subtitles")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut ranked = Vec::new();
    for (idx, s) in raw_subs.into_iter().enumerate() {
        let lang = s
            .get("lang")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let raw_url = s
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if raw_url.is_empty() {
            continue;
        }
        let prio = if lang == "rus" || lang == "ru" {
            0
        } else if lang == "eng" || lang == "en" {
            1
        } else if lang == "ukr" || lang == "uk" {
            2
        } else {
            3
        };
        if prio > 2 {
            continue;
        }
        let id = s
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let label = match lang.as_str() {
            "rus" | "ru" => format!("Русский #{}", idx + 1),
            "eng" | "en" => format!("English #{}", idx + 1),
            "ukr" | "uk" => format!("Українська #{}", idx + 1),
            _ => format!("{lang} #{}", idx + 1),
        };
        ranked.push((
            prio,
            SubtitleEntry {
                id: if id.is_empty() {
                    format!("sub_{idx}")
                } else {
                    id
                },
                lang,
                label,
                url: format!("/api/watch/subtitle-vtt?url={}", encode_uri_component(&raw_url)),
            },
        ));
    }

    ranked.sort_by_key(|(prio, _)| *prio);
    let subtitles: Vec<SubtitleEntry> = ranked.into_iter().take(12).map(|(_, e)| e).collect();

    Json(WatchSubtitlesResp {
        ok: true,
        subtitles,
    })
}

#[derive(Deserialize)]
pub struct SubtitleVttQuery {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub offset: f64,
}

pub async fn watch_subtitle_vtt(Query(query): Query<SubtitleVttQuery>) -> Response {
    let raw = query.url.trim();
    let Ok(parsed) = url::Url::parse(raw) else {
        return (StatusCode::BAD_REQUEST, "Invalid subtitle URL").into_response();
    };
    let host = parsed.host_str().unwrap_or("");
    let allowed_host = host.ends_with(".strem.io")
        || host == "strem.io"
        || host.ends_with(".opensubtitles.org")
        || host == "opensubtitles.org";
    if parsed.scheme() != "https" || !allowed_host {
        return (StatusCode::BAD_REQUEST, "Subtitle host not allowed").into_response();
    }

    let Ok(client) = build_http_client(10) else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "Client error").into_response();
    };

    let Ok(resp) = client.get(parsed).send().await else {
        return (StatusCode::BAD_GATEWAY, "Failed to fetch subtitle").into_response();
    };
    if !resp.status().is_success() {
        return (StatusCode::BAD_GATEWAY, "Subtitle upstream error").into_response();
    }
    let Ok(text) = resp.text().await else {
        return (StatusCode::BAD_GATEWAY, "Invalid subtitle encoding").into_response();
    };

    let vtt = crate::media_engine::shift_vtt_timestamps(&srt_to_vtt(&text), query.offset);
    let mut out = Response::new(Body::from(vtt));
    *out.status_mut() = StatusCode::OK;
    out.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/vtt; charset=utf-8"),
    );
    out
}

fn srt_to_vtt(raw: &str) -> String {
    let clean = raw.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    if clean.trim_start().starts_with("WEBVTT") {
        return clean;
    }
    let mut out = String::with_capacity(clean.len() + 16);
    out.push_str("WEBVTT\n\n");
    for line in clean.lines() {
        if line.contains("-->") {
            out.push_str(&line.replace(',', "."));
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

#[derive(Deserialize)]
pub struct StreamMagnetReq {
    pub magnet: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub poster: String,
    #[serde(default)]
    pub file_idx: Option<usize>,
}

#[derive(Serialize)]
pub struct StreamFileEntry {
    pub index: usize,
    pub name: String,
    pub size: u64,
    pub stream_url: String,
}

#[derive(Serialize)]
pub struct StreamMagnetResp {
    pub ok: bool,
    pub mode: String,
    pub torrent_id: Option<usize>,
    pub torrserver_hash: Option<String>,
    pub is_temporary: bool,
    pub preferred_index: Option<usize>,
    pub files: Vec<StreamFileEntry>,
    pub message: Option<String>,
}

pub async fn watch_stream_magnet(
    State(state): State<ServerState>,
    Json(req): Json<StreamMagnetReq>,
) -> (StatusCode, Json<StreamMagnetResp>) {
    let magnet = match validate_magnet_or_url(&req.magnet) {
        Ok(m) => m,
        Err(err) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(StreamMagnetResp {
                    ok: false,
                    mode: "builtin".to_string(),
                    torrent_id: None,
                    torrserver_hash: None,
                    is_temporary: false,
                    preferred_index: None,
                    files: Vec::new(),
                    message: Some(err.to_string()),
                }),
            );
        }
    };

    let (mode, torrserver_url, auto_cleanup) = {
        let cfg = state.config.read().unwrap_or_else(|e| e.into_inner());
        (
            cfg.watch_stream_mode.clone(),
            cfg.torrserver_url.trim().trim_end_matches('/').to_string(),
            cfg.watch_auto_cleanup_temp,
        )
    };

    if mode == "torrserver" && !torrserver_url.is_empty() {
        if !torrserver::check_echo(&torrserver_url).await && torrserver::is_installed() {
            let _ = tokio::time::timeout(
                Duration::from_secs(4),
                torrserver::ensure_installed_and_started(8090),
            )
            .await;
        }
        match stream_via_torrserver(&torrserver_url, &magnet, &req.title, &req.poster).await {
            Ok((files, hash)) => {
                let preferred_index = resolve_preferred_pos(&files, req.file_idx);
                return (
                    StatusCode::OK,
                    Json(StreamMagnetResp {
                        ok: true,
                        mode: "torrserver".to_string(),
                        torrent_id: None,
                        torrserver_hash: Some(hash),
                        is_temporary: false,
                        preferred_index,
                        files,
                        message: None,
                    }),
                );
            }
            Err(err) => {
                warn!(error = %err, "TorrServer request failed");
                return (
                    StatusCode::BAD_GATEWAY,
                    Json(StreamMagnetResp {
                        ok: false,
                        mode: "torrserver".to_string(),
                        torrent_id: None,
                        torrserver_hash: None,
                        is_temporary: false,
                        preferred_index: None,
                        files: Vec::new(),
                        message: Some(format!("TorrServer недоступен: {err}")),
                    }),
                );
            }
        }
    }

    let out_dir = if auto_cleanup {
        let dir = config::stream_cache_dir();
        let _ = std::fs::create_dir_all(&dir);
        Some(dir)
    } else {
        None
    };

    let (torrent_id, already_managed) = match state.engine.add_magnet_for_stream(magnet, out_dir).await
    {
        Ok(res) => res,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(StreamMagnetResp {
                    ok: false,
                    mode: "builtin".to_string(),
                    torrent_id: None,
                    torrserver_hash: None,
                    is_temporary: false,
                    preferred_index: None,
                    files: Vec::new(),
                    message: Some(err),
                }),
            );
        }
    };

    let is_temporary = !already_managed && auto_cleanup;
    if is_temporary {
        let mut guard = temp_ids_lock().lock().unwrap_or_else(|e| e.into_inner());
        guard.insert(torrent_id);
    }

    let mut files = Vec::new();
    for _ in 0..24 {
        let snap = state.engine.snapshot();
        if let Some(t) = snap.torrents.iter().find(|t| t.id == torrent_id)
            && !t.files.is_empty()
        {
            files = t
                .files
                .iter()
                .map(|f| StreamFileEntry {
                    index: f.index,
                    name: f.name.clone(),
                    size: f.length,
                    stream_url: format!(
                        "/api/stream/{torrent_id}/{}/{}",
                        f.index,
                        encode_uri_component(&f.name)
                    ),
                })
                .collect();
            break;
        }
        tokio::time::sleep(Duration::from_millis(350)).await;
    }

    let video_files: Vec<StreamFileEntry> = files
        .iter()
        .filter(|f| is_video_filename(&f.name))
        .map(|f| StreamFileEntry {
            index: f.index,
            name: f.name.clone(),
            size: f.size,
            stream_url: f.stream_url.clone(),
        })
        .collect();

    let final_files = if video_files.is_empty() {
        files
    } else {
        video_files
    };
    let preferred_index = resolve_preferred_pos(&final_files, req.file_idx);

    (
        StatusCode::OK,
        Json(StreamMagnetResp {
            ok: true,
            mode: "builtin".to_string(),
            torrent_id: Some(torrent_id),
            torrserver_hash: None,
            is_temporary,
            preferred_index,
            files: final_files,
            message: None,
        }),
    )
}

fn resolve_preferred_pos(files: &[StreamFileEntry], file_idx: Option<usize>) -> Option<usize> {
    let target = file_idx?;
    files.iter().position(|f| f.index == target)
}

async fn stream_via_torrserver(
    base_url: &str,
    magnet: &str,
    title: &str,
    poster: &str,
) -> anyhow::Result<(Vec<StreamFileEntry>, String)> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()?;

    let payload = serde_json::json!({
        "action": "add",
        "link": magnet,
        "title": title,
        "poster": poster,
        "save_to_db": false
    });
    let added: serde_json::Value = client
        .post(format!("{base_url}/torrents"))
        .json(&payload)
        .send()
        .await?
        .json()
        .await?;

    let hash = added
        .get("hash")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("TorrServer не вернул hash"))?
        .to_string();

    let mut file_stats = Vec::new();
    for _ in 0..16 {
        let info: serde_json::Value = client
            .post(format!("{base_url}/torrents"))
            .json(&serde_json::json!({ "action": "get", "hash": hash }))
            .send()
            .await?
            .json()
            .await?;
        if let Some(arr) = info.get("file_stats").and_then(|v| v.as_array())
            && !arr.is_empty()
        {
            file_stats = arr.clone();
            break;
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }

    let mut out = Vec::new();
    for fs in file_stats {
        let id = fs.get("id").and_then(|v| v.as_u64()).unwrap_or(1) as usize;
        let path = fs
            .get("path")
            .and_then(|v| v.as_str())
            .unwrap_or("video.mkv")
            .to_string();
        let size = fs.get("length").and_then(|v| v.as_u64()).unwrap_or(0);
        let fname = path.rsplit(['/', '\\']).next().unwrap_or(&path);
        let stream_url = format!(
            "{base_url}/stream/{}?link={hash}&index={id}&play",
            encode_uri_component(fname)
        );
        out.push(StreamFileEntry {
            index: id,
            name: path,
            size,
            stream_url,
        });
    }
    Ok((out, hash))
}

#[derive(Deserialize)]
pub struct StreamCleanupReq {
    #[serde(default)]
    pub torrent_id: Option<usize>,
    #[serde(default)]
    pub torrserver_hash: Option<String>,
    #[serde(default)]
    pub keep: bool,
}

#[derive(Serialize)]
pub struct SimpleOkResp {
    pub ok: bool,
    pub message: Option<String>,
}

pub async fn watch_stream_cleanup(
    State(state): State<ServerState>,
    Json(req): Json<StreamCleanupReq>,
) -> Json<SimpleOkResp> {
    if let Some(id) = req.torrent_id {
        let was_temp = {
            let mut guard = temp_ids_lock().lock().unwrap_or_else(|e| e.into_inner());
            guard.remove(&id)
        };
        if was_temp && !req.keep {
            state.engine.send(EngineCommand::Delete {
                id,
                delete_files: true,
            });
        }
    }

    if let Some(ref hash) = req.torrserver_hash
        && !hash.trim().is_empty()
        && !req.keep
    {
        let ts_url = {
            let cfg = state.config.read().unwrap_or_else(|e| e.into_inner());
            cfg.torrserver_url.trim().trim_end_matches('/').to_string()
        };
        if !ts_url.is_empty()
            && let Ok(client) = build_http_client(3)
        {
            let _ = client
                .post(format!("{ts_url}/torrents"))
                .json(&serde_json::json!({ "action": "rem", "hash": hash.trim() }))
                .send()
                .await;
        }
    }

    Json(SimpleOkResp {
        ok: true,
        message: None,
    })
}

pub async fn watch_torrserver_status(
    State(state): State<ServerState>,
) -> Json<torrserver::TorrServerStatusResp> {
    let url = {
        let cfg = state.config.read().unwrap_or_else(|e| e.into_inner());
        cfg.torrserver_url.clone()
    };
    Json(torrserver::get_status(&url).await)
}

#[derive(Serialize)]
pub struct TorrServerStartResp {
    pub ok: bool,
    pub status: String,
    pub message: Option<String>,
}

pub async fn watch_torrserver_start(State(state): State<ServerState>) -> Json<TorrServerStartResp> {
    let cfg_arc = std::sync::Arc::clone(&state.config);
    tokio::spawn(async move {
        if let Ok(url) = torrserver::ensure_installed_and_started(8090).await {
            let mut guard = cfg_arc.write().unwrap_or_else(|e| e.into_inner());
            guard.watch_stream_mode = "torrserver".to_string();
            guard.torrserver_url = url;
            let _ = guard.save();
        }
    });

    Json(TorrServerStartResp {
        ok: true,
        status: "starting".to_string(),
        message: None,
    })
}

pub async fn watch_torrserver_stop(State(state): State<ServerState>) -> Json<SimpleOkResp> {
    torrserver::stop_managed();
    {
        let mut guard = state.config.write().unwrap_or_else(|e| e.into_inner());
        guard.watch_stream_mode = "builtin".to_string();
        let _ = guard.save();
    }
    Json(SimpleOkResp {
        ok: true,
        message: None,
    })
}

fn is_video_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".mkv", ".mp4", ".avi", ".webm", ".mov", ".m4v", ".ts", ".wmv"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

fn encode_uri_component(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

#[derive(Deserialize)]
pub struct PlayExternalReq {
    pub url: String,
}

#[derive(Serialize)]
pub struct PlayExternalResp {
    pub ok: bool,
    pub message: Option<String>,
}

pub async fn watch_play_external(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<PlayExternalReq>,
) -> Json<PlayExternalResp> {
    let full_url = if req.url.starts_with('/') {
        let host = headers
            .get(header::HOST)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("127.0.0.1");
        format!("http://{host}{}", req.url)
    } else {
        req.url.clone()
    };

    if !(full_url.starts_with("http://") || full_url.starts_with("https://")) {
        return Json(PlayExternalResp {
            ok: false,
            message: Some("Поддерживаются только http/https ссылки".to_string()),
        });
    }

    let player = {
        let cfg = state.config.read().unwrap_or_else(|e| e.into_inner());
        cfg.external_player.clone()
    };

    let launched = launch_external_player(&player, &full_url);
    Json(PlayExternalResp {
        ok: launched.is_ok(),
        message: launched.err(),
    })
}

fn launch_external_player(pref: &str, url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let candidates: Vec<&str> = match pref {
            "mpv" => vec!["mpv", r"C:\Program Files\mpv\mpv.exe"],
            "vlc" => vec![
                "vlc",
                r"C:\Program Files\VideoLAN\VLC\vlc.exe",
                r"C:\Program Files (x86)\VideoLAN\VLC\vlc.exe",
            ],
            "potplayer" => vec![
                r"C:\Program Files\DAUM\PotPlayer\PotPlayerMini64.exe",
                r"C:\Program Files (x86)\DAUM\PotPlayer\PotPlayerMini.exe",
            ],
            _ => vec![
                "mpv",
                r"C:\Program Files\VideoLAN\VLC\vlc.exe",
                r"C:\Program Files\DAUM\PotPlayer\PotPlayerMini64.exe",
                "vlc",
            ],
        };

        for bin in candidates {
            if std::process::Command::new(bin)
                .arg(url)
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .is_ok()
            {
                return Ok(());
            }
        }

        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Не удалось открыть внешний плеер: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (pref, url);
        Err("Внешний плеер поддерживается только на Windows".to_string())
    }
}
