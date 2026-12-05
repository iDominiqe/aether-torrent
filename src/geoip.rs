use std::{
    collections::{HashMap, HashSet},
    net::{IpAddr, Ipv4Addr},
    sync::{Arc, Mutex, RwLock},
    time::Duration,
};

use eframe::egui;
use serde::Deserialize;
use tokio::sync::mpsc;
use tracing::{debug, warn};

use crate::{config::geoip_cache_path, models::GeoLocation};

/// Asynchronous, cached IP-to-Country resolver with persistent disk cache.
pub struct GeoIpResolver {
    cache: RwLock<HashMap<IpAddr, GeoLocation>>,
    pending: Mutex<HashSet<IpAddr>>,
    lookup_tx: mpsc::UnboundedSender<IpAddr>,
}

impl GeoIpResolver {
    /// Starts the background GeoIP batch lookup worker on the active Tokio runtime.
    pub fn start(ctx: egui::Context) -> Arc<Self> {
        let initial_cache = load_disk_cache();
        let (lookup_tx, lookup_rx) = mpsc::unbounded_channel();

        let resolver = Arc::new(Self {
            cache: RwLock::new(initial_cache),
            pending: Mutex::new(HashSet::new()),
            lookup_tx,
        });

        let worker_ref = Arc::clone(&resolver);
        tokio::spawn(async move {
            run_geoip_worker(worker_ref, lookup_rx, ctx).await;
        });

        resolver
    }

    /// Returns a cached/local `GeoLocation` immediately, or queues an async lookup and returns a placeholder.
    pub fn lookup_or_queue(&self, ip: IpAddr) -> GeoLocation {
        if is_local_or_special(ip) {
            return GeoLocation::local();
        }

        if let Some(found) = self
            .cache
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&ip)
            .cloned()
        {
            return found;
        }

        let newly_queued = {
            let mut pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
            pending.insert(ip)
        };

        if newly_queued {
            let _ = self.lookup_tx.send(ip);
        }

        GeoLocation::pending()
    }
}

/// Checks whether an IP belongs to loopback, private RFC1918, link-local, CGNAT, or multicast ranges.
pub fn is_local_or_special(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_local_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_local_v4(mapped);
            }
            let seg0 = v6.segments()[0];
            let is_unique_local = (seg0 & 0xfe00) == 0xfc00;
            let is_link_local = (seg0 & 0xffc0) == 0xfe80;
            v6.is_loopback() || v6.is_unspecified() || v6.is_multicast() || is_unique_local || is_link_local
        }
    }
}

fn is_local_v4(v4: Ipv4Addr) -> bool {
    let oct = v4.octets();
    let is_cgnat = oct[0] == 100 && (64..=127).contains(&oct[1]);
    v4.is_private()
        || v4.is_loopback()
        || v4.is_link_local()
        || v4.is_broadcast()
        || v4.is_unspecified()
        || v4.is_multicast()
        || is_cgnat
}

#[derive(Deserialize)]
struct IpApiBatchItem {
    status: String,
    query: String,
    #[serde(default)]
    country: String,
    #[serde(rename = "countryCode", default)]
    country_code: String,
    #[serde(default)]
    city: String,
    #[serde(default)]
    isp: String,
}

#[derive(Deserialize)]
struct IpWhoIsItem {
    success: bool,
    #[serde(default)]
    country: String,
    #[serde(default)]
    country_code: String,
    #[serde(default)]
    city: String,
    #[serde(default)]
    connection: Option<IpWhoIsConnection>,
}

#[derive(Deserialize)]
struct IpWhoIsConnection {
    #[serde(default)]
    isp: String,
}

async fn run_geoip_worker(
    resolver: Arc<GeoIpResolver>,
    mut rx: mpsc::UnboundedReceiver<IpAddr>,
    ctx: egui::Context,
) {
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent("FerriteTorrent/0.2")
        .build()
    {
        Ok(c) => c,
        Err(err) => {
            warn!(error = %err, "Failed to initialize GeoIP HTTP client");
            return;
        }
    };

    while let Some(first_ip) = rx.recv().await {
        // Coalesce burst of newly discovered peers into a single batch request.
        tokio::time::sleep(Duration::from_millis(800)).await;

        let mut batch = vec![first_ip];
        while batch.len() < 80 {
            match rx.try_recv() {
                Ok(ip) => {
                    if !batch.contains(&ip) {
                        batch.push(ip);
                    }
                }
                Err(_) => break,
            }
        }

        let resolved = fetch_batch(&client, &batch).await;

        {
            let mut cache = resolver.cache.write().unwrap_or_else(|e| e.into_inner());
            let mut pending = resolver.pending.lock().unwrap_or_else(|e| e.into_inner());
            for ip in &batch {
                let loc = resolved
                    .get(ip)
                    .cloned()
                    .unwrap_or_else(GeoLocation::unknown);
                cache.insert(*ip, loc);
                pending.remove(ip);
            }
        }

        save_disk_cache(&resolver);
        ctx.request_repaint();

        // Respect upstream rate limits before issuing the next batch.
        tokio::time::sleep(Duration::from_millis(1200)).await;
    }
}

async fn fetch_batch(client: &reqwest::Client, ips: &[IpAddr]) -> HashMap<IpAddr, GeoLocation> {
    let mut out = HashMap::new();
    let payload: Vec<String> = ips.iter().map(ToString::to_string).collect();

    match client
        .post("http://ip-api.com/batch?fields=status,query,country,countryCode,city,isp&lang=ru")
        .json(&payload)
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => {
            if let Ok(items) = resp.json::<Vec<IpApiBatchItem>>().await {
                for item in items {
                    if item.status == "success"
                        && let Ok(ip) = item.query.parse::<IpAddr>()
                    {
                        out.insert(
                            ip,
                            GeoLocation {
                                country_code: if item.country_code.is_empty() {
                                    "UN".to_string()
                                } else {
                                    item.country_code
                                },
                                country_name: if item.country.is_empty() {
                                    "Неизвестно".to_string()
                                } else {
                                    item.country
                                },
                                city: item.city,
                                isp: item.isp,
                            },
                        );
                    }
                }
            }
        }
        Ok(resp) => {
            debug!(status = %resp.status(), "ip-api batch returned non-success status");
        }
        Err(err) => {
            debug!(error = %err, "ip-api batch request failed, trying fallback");
        }
    }

    // Fallback for up to 5 missing IPs via HTTPS ipwho.is
    let missing: Vec<IpAddr> = ips
        .iter()
        .copied()
        .filter(|ip| !out.contains_key(ip))
        .take(5)
        .collect();

    for ip in missing {
        let url = format!("https://ipwho.is/{ip}?lang=ru");
        if let Ok(resp) = client.get(&url).send().await
            && resp.status().is_success()
            && let Ok(item) = resp.json::<IpWhoIsItem>().await
            && item.success
        {
            out.insert(
                ip,
                GeoLocation {
                    country_code: if item.country_code.is_empty() {
                        "UN".to_string()
                    } else {
                        item.country_code
                    },
                    country_name: if item.country.is_empty() {
                        "Неизвестно".to_string()
                    } else {
                        item.country
                    },
                    city: item.city,
                    isp: item.connection.map(|c| c.isp).unwrap_or_default(),
                },
            );
        }
    }

    out
}

fn load_disk_cache() -> HashMap<IpAddr, GeoLocation> {
    let Some(path) = geoip_cache_path() else {
        return HashMap::new();
    };
    if !path.exists() {
        return HashMap::new();
    }
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return HashMap::new();
    };
    let Ok(parsed) = serde_json::from_str::<HashMap<String, GeoLocation>>(&raw) else {
        return HashMap::new();
    };

    parsed
        .into_iter()
        .filter_map(|(k, v)| k.parse::<IpAddr>().ok().map(|ip| (ip, v)))
        .collect()
}

fn save_disk_cache(resolver: &GeoIpResolver) {
    let Some(path) = geoip_cache_path() else {
        return;
    };
    if let Some(parent) = path.parent()
        && std::fs::create_dir_all(parent).is_err()
    {
        return;
    }

    let snapshot: HashMap<String, GeoLocation> = {
        let guard = resolver.cache.read().unwrap_or_else(|e| e.into_inner());
        guard
            .iter()
            .filter(|(_, v)| v.country_code != ".." && v.country_code != "UN")
            .take(5000)
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    };

    if let Ok(json) = serde_json::to_string(&snapshot) {
        let _ = std::fs::write(&path, json);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn detects_local_and_public_ips() {
        assert!(is_local_or_special("127.0.0.1".parse().unwrap()));
        assert!(is_local_or_special("192.168.1.42".parse().unwrap()));
        assert!(is_local_or_special("10.0.0.5".parse().unwrap()));
        assert!(is_local_or_special("100.64.12.1".parse().unwrap()));
        assert!(is_local_or_special("::1".parse().unwrap()));
        assert!(is_local_or_special("fe80::1".parse().unwrap()));
        assert!(!is_local_or_special("95.216.0.1".parse().unwrap()));
        assert!(!is_local_or_special("8.8.8.8".parse().unwrap()));
    }
}
