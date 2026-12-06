use std::{
    collections::BTreeMap,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::{
    config::bandwidth_stats_path,
    models::{BandwidthSummaryView, DailyBandwidthPoint},
};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DailyUsage {
    pub down_bytes: u64,
    pub up_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct BandwidthStore {
    pub all_time_down_bytes: u64,
    pub all_time_up_bytes: u64,
    pub daily: BTreeMap<String, DailyUsage>,
}

/// Persistent cumulative bandwidth ledger (Today, 7-Day Week, 30-Day Month, All-Time).
pub struct BandwidthTracker {
    store: BandwidthStore,
    dirty: bool,
}

impl BandwidthTracker {
    pub fn load() -> Self {
        let Some(path) = bandwidth_stats_path() else {
            return Self {
                store: BandwidthStore::default(),
                dirty: false,
            };
        };
        if !path.exists() {
            return Self {
                store: BandwidthStore::default(),
                dirty: false,
            };
        }
        match std::fs::read_to_string(&path) {
            Ok(raw) => match serde_json::from_str::<BandwidthStore>(&raw) {
                Ok(mut store) => {
                    prune_old_days(&mut store, current_unix_secs());
                    Self {
                        store,
                        dirty: false,
                    }
                }
                Err(err) => {
                    warn!(?path, error = %err, "Failed to parse bandwidth_stats.json, resetting");
                    Self {
                        store: BandwidthStore::default(),
                        dirty: false,
                    }
                }
            },
            Err(err) => {
                warn!(?path, error = %err, "Failed to read bandwidth_stats.json");
                Self {
                    store: BandwidthStore::default(),
                    dirty: false,
                }
            }
        }
    }

    pub fn record_delta(&mut self, down_delta: u64, up_delta: u64) {
        if down_delta == 0 && up_delta == 0 {
            return;
        }
        let now_secs = current_unix_secs();
        let today = date_days_ago(now_secs, 0);

        self.store.all_time_down_bytes = self.store.all_time_down_bytes.saturating_add(down_delta);
        self.store.all_time_up_bytes = self.store.all_time_up_bytes.saturating_add(up_delta);

        let entry = self.store.daily.entry(today).or_default();
        entry.down_bytes = entry.down_bytes.saturating_add(down_delta);
        entry.up_bytes = entry.up_bytes.saturating_add(up_delta);
        self.dirty = true;
    }

    pub fn flush(&mut self) {
        if !self.dirty {
            return;
        }
        prune_old_days(&mut self.store, current_unix_secs());
        if let Some(path) = bandwidth_stats_path() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string_pretty(&self.store)
                && std::fs::write(&path, json).is_ok()
            {
                self.dirty = false;
            }
        }
    }

    pub fn reset(&mut self) {
        self.store = BandwidthStore::default();
        self.dirty = true;
        self.flush();
    }

    pub fn summary(&self) -> BandwidthSummaryView {
        summarize_store(&self.store, current_unix_secs())
    }
}

pub fn summarize_store(store: &BandwidthStore, now_secs: u64) -> BandwidthSummaryView {
    let today_key = date_days_ago(now_secs, 0);
    let today = store.daily.get(&today_key).cloned().unwrap_or_default();

    let mut week_down = 0u64;
    let mut week_up = 0u64;
    let mut month_down = 0u64;
    let mut month_up = 0u64;
    let mut daily_series = Vec::with_capacity(30);

    for offset in (0..30u32).rev() {
        let key = date_days_ago(now_secs, offset);
        let usage = store.daily.get(&key).cloned().unwrap_or_default();
        if offset < 7 {
            week_down = week_down.saturating_add(usage.down_bytes);
            week_up = week_up.saturating_add(usage.up_bytes);
        }
        month_down = month_down.saturating_add(usage.down_bytes);
        month_up = month_up.saturating_add(usage.up_bytes);

        let short_label = key.get(5..10).unwrap_or(&key).to_string();
        daily_series.push(DailyBandwidthPoint {
            date: short_label,
            down_bytes: usage.down_bytes,
            up_bytes: usage.up_bytes,
        });
    }

    BandwidthSummaryView {
        today_down_bytes: today.down_bytes,
        today_up_bytes: today.up_bytes,
        week_down_bytes: week_down,
        week_up_bytes: week_up,
        month_down_bytes: month_down,
        month_up_bytes: month_up,
        all_time_down_bytes: store.all_time_down_bytes,
        all_time_up_bytes: store.all_time_up_bytes,
        daily_series,
    }
}

fn prune_old_days(store: &mut BandwidthStore, now_secs: u64) {
    let min_keep = date_days_ago(now_secs, 370);
    store.daily.retain(|k, _| k.as_str() >= min_keep.as_str());
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Returns `"YYYY-MM-DD"` in UTC `days_back` days prior to `unix_secs`.
pub fn date_days_ago(unix_secs: u64, days_back: u32) -> String {
    let unix_days = (unix_secs / 86_400) as i64 - i64::from(days_back);
    let (y, m, d) = civil_from_days(unix_days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Howard Hinnant's civil-from-days conversion (days since 1970-01-01 -> `(year, month, day)`).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn converts_unix_days_accurately() {
        assert_eq!(date_days_ago(0, 0), "1970-01-01");
        assert_eq!(date_days_ago(1_765_000_000, 0), "2025-12-06");
        assert_eq!(date_days_ago(1_765_000_000, 6), "2025-11-30");
    }

    #[test]
    fn summarizes_today_week_month_and_all_time() {
        let now_secs = 1_765_000_000; // 2025-12-06
        let mut store = BandwidthStore {
            all_time_down_bytes: 5_000,
            all_time_up_bytes: 2_000,
            daily: BTreeMap::new(),
        };
        store.daily.insert(
            date_days_ago(now_secs, 0),
            DailyUsage {
                down_bytes: 100,
                up_bytes: 40,
            },
        );
        store.daily.insert(
            date_days_ago(now_secs, 4),
            DailyUsage {
                down_bytes: 200,
                up_bytes: 60,
            },
        );
        store.daily.insert(
            date_days_ago(now_secs, 20),
            DailyUsage {
                down_bytes: 700,
                up_bytes: 300,
            },
        );
        store.daily.insert(
            date_days_ago(now_secs, 90),
            DailyUsage {
                down_bytes: 4_000,
                up_bytes: 1_600,
            },
        );

        let sum = summarize_store(&store, now_secs);
        assert_eq!(sum.today_down_bytes, 100);
        assert_eq!(sum.today_up_bytes, 40);
        assert_eq!(sum.week_down_bytes, 300);
        assert_eq!(sum.week_up_bytes, 100);
        assert_eq!(sum.month_down_bytes, 1_000);
        assert_eq!(sum.month_up_bytes, 400);
        assert_eq!(sum.all_time_down_bytes, 5_000);
        assert_eq!(sum.all_time_up_bytes, 2_000);
        assert_eq!(sum.daily_series.len(), 30);
    }
}
