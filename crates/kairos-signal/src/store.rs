use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::lobby::{LeaderboardEntry, MatchRecord};

const DEFAULT_SIGNAL_STATE_PATH: &str = "data/signal_state.json";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct PersistedSignalSnapshot {
    #[serde(default)]
    leaderboard: BTreeMap<String, LeaderboardEntry>,
    #[serde(default)]
    history: Vec<MatchRecord>,
    #[serde(default)]
    next_seq: u64,
    #[serde(default)]
    event_counts: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EcosystemEventPayload {
    pub source: String,
    pub event_name: String,
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub locale: String,
    #[serde(default)]
    pub os: String,
    #[serde(default)]
    pub app_version: String,
    #[serde(default)]
    pub meta: serde_json::Value,
}

#[derive(Clone, Debug)]
pub struct SignalStore {
    json_path: Option<PathBuf>,
    supabase_url: Option<String>,
    supabase_key: Option<String>,
}

impl Default for SignalStore {
    fn default() -> Self {
        Self::in_memory()
    }
}

impl SignalStore {
    pub fn in_memory() -> Self {
        Self {
            json_path: None,
            supabase_url: None,
            supabase_key: None,
        }
    }

    pub fn with_json_path(path: impl Into<PathBuf>) -> Self {
        Self {
            json_path: Some(path.into()),
            supabase_url: None,
            supabase_key: None,
        }
    }

    pub fn from_env() -> Self {
        let json_path = std::env::var("SIGNAL_STATE_PATH")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_SIGNAL_STATE_PATH));
        let supabase_url = std::env::var("SUPABASE_URL")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_owned())
            .filter(|s| !s.is_empty());
        let supabase_key = std::env::var("SUPABASE_SERVICE_ROLE_KEY")
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());
        Self {
            json_path: Some(json_path),
            supabase_url,
            supabase_key,
        }
    }

    pub fn is_supabase_configured(&self) -> bool {
        self.supabase_url.is_some() && self.supabase_key.is_some()
    }

    pub fn json_path(&self) -> Option<&Path> {
        self.json_path.as_deref()
    }

    /// Hydrates initial ELO stats and match history from Supabase PostgREST when configured,
    /// falling back seamlessly to the local atomic JSON snapshot (`SIGNAL_STATE_PATH`).
    pub fn load_initial(&self) -> (BTreeMap<String, LeaderboardEntry>, Vec<MatchRecord>, u64) {
        if let (Some(url), Some(key)) = (&self.supabase_url, &self.supabase_key)
            && let Ok((lb, hist, seq)) = load_from_supabase(url, key)
        {
            return (lb, hist, seq);
        }

        if let Some(ref path) = self.json_path
            && let Ok(txt) = fs::read_to_string(path)
            && let Ok(snap) = serde_json::from_str::<PersistedSignalSnapshot>(&txt)
        {
            let max_id = snap.history.iter().map(|r| r.id).max().unwrap_or(0);
            return (snap.leaderboard, snap.history, snap.next_seq.max(max_id));
        }

        (BTreeMap::new(), Vec::new(), 0)
    }

    pub fn load_event_counts(&self) -> BTreeMap<String, u64> {
        if let Some(ref path) = self.json_path
            && let Ok(txt) = fs::read_to_string(path)
            && let Ok(snap) = serde_json::from_str::<PersistedSignalSnapshot>(&txt)
        {
            return snap.event_counts;
        }
        BTreeMap::new()
    }

    /// Saves full leaderboard, match history, and aggregated event counts locally with atomic rename
    /// and asynchronously replicates updates to Supabase PostgREST if configured.
    pub fn persist_snapshot(
        &self,
        leaderboard: BTreeMap<String, LeaderboardEntry>,
        history: Vec<MatchRecord>,
        next_seq: u64,
        latest_record: Option<MatchRecord>,
        event_counts: BTreeMap<String, u64>,
    ) {
        if let Some(ref path) = self.json_path {
            let snap = PersistedSignalSnapshot {
                leaderboard: leaderboard.clone(),
                history: history.clone(),
                next_seq,
                event_counts,
            };
            if let Ok(json) = serde_json::to_string_pretty(&snap) {
                let _ = write_atomic(path, json.as_bytes());
            }
        }

        if let (Some(url), Some(key), Some(rec)) =
            (self.supabase_url.clone(), self.supabase_key.clone(), latest_record)
        {
            let p1_key = rec.p1_name.to_ascii_lowercase();
            let p2_key = rec.p2_name.to_ascii_lowercase();
            let p1_stat = leaderboard.get(&p1_key).cloned();
            let p2_stat = leaderboard.get(&p2_key).cloned();
            tokio::task::spawn_blocking(move || {
                let _ = push_to_supabase(&url, &key, p1_stat, p2_stat, rec);
            });
        }
    }

    /// Forwards an anonymous ecosystem event asynchronously to Supabase `ecosystem_events` if configured.
    pub fn persist_ecosystem_event(&self, event: EcosystemEventPayload) {
        if let (Some(url), Some(key)) = (self.supabase_url.clone(), self.supabase_key.clone()) {
            tokio::task::spawn_blocking(move || {
                let _ = push_event_to_supabase(&url, &key, event);
            });
        }
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), std::io::Error> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SupabasePlayerRow {
    player_key: String,
    player_name: String,
    elo: i32,
    wins: u32,
    losses: u32,
    wo_losses: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SupabaseMatchRow {
    id: u64,
    p1_name: String,
    p2_name: String,
    p1_fighter: String,
    p2_fighter: String,
    winner_side: Option<u8>,
    p1_rounds: u8,
    p2_rounds: u8,
    elo_delta_p1: i32,
    is_wo: bool,
    timestamp_unix: u64,
}

fn supabase_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(4)))
        .build()
        .new_agent()
}

#[inline]
pub(crate) fn should_send_bearer_header(service_key: &str) -> bool {
    !service_key.trim().starts_with("sb_")
}

fn load_from_supabase(
    base_url: &str,
    service_key: &str,
) -> Result<(BTreeMap<String, LeaderboardEntry>, Vec<MatchRecord>, u64), String> {
    let agent = supabase_agent();
    let send_bearer = should_send_bearer_header(service_key);

    let mut lb_req = agent
        .get(&format!("{base_url}/rest/v1/signal_leaderboard?select=*"))
        .header("apikey", service_key);
    if send_bearer {
        lb_req = lb_req.header("Authorization", &format!("Bearer {service_key}"));
    }
    let mut lb_resp = lb_req.call().map_err(|e| e.to_string())?;
    let lb_body = lb_resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let rows: Vec<SupabasePlayerRow> =
        serde_json::from_str(&lb_body).map_err(|e| e.to_string())?;

    let mut leaderboard = BTreeMap::new();
    for r in rows {
        leaderboard.insert(
            r.player_key.to_ascii_lowercase(),
            LeaderboardEntry {
                player_name: r.player_name,
                elo: r.elo,
                wins: r.wins,
                losses: r.losses,
                wo_losses: r.wo_losses,
            },
        );
    }

    let mut hist_req = agent
        .get(&format!(
            "{base_url}/rest/v1/signal_match_history?select=*&order=id.desc&limit=100"
        ))
        .header("apikey", service_key);
    if send_bearer {
        hist_req = hist_req.header("Authorization", &format!("Bearer {service_key}"));
    }
    let mut hist_resp = hist_req.call().map_err(|e| e.to_string())?;
    let hist_body = hist_resp
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let mrows: Vec<SupabaseMatchRow> =
        serde_json::from_str(&hist_body).map_err(|e| e.to_string())?;
    let history: Vec<MatchRecord> = mrows
        .into_iter()
        .map(|m| MatchRecord {
            id: m.id,
            p1_name: m.p1_name,
            p2_name: m.p2_name,
            p1_fighter: m.p1_fighter,
            p2_fighter: m.p2_fighter,
            winner_side: m.winner_side,
            p1_rounds: m.p1_rounds,
            p2_rounds: m.p2_rounds,
            elo_delta_p1: m.elo_delta_p1,
            is_wo: m.is_wo,
            timestamp_unix: m.timestamp_unix,
        })
        .collect();
    let max_id = history.iter().map(|r| r.id).max().unwrap_or(0);
    Ok((leaderboard, history, max_id))
}

fn push_to_supabase(
    base_url: &str,
    service_key: &str,
    p1: Option<LeaderboardEntry>,
    p2: Option<LeaderboardEntry>,
    rec: MatchRecord,
) -> Result<(), String> {
    let agent = supabase_agent();
    let send_bearer = should_send_bearer_header(service_key);

    let stats_rows: Vec<SupabasePlayerRow> = [p1, p2]
        .into_iter()
        .flatten()
        .map(|e| SupabasePlayerRow {
            player_key: e.player_name.to_ascii_lowercase(),
            player_name: e.player_name,
            elo: e.elo,
            wins: e.wins,
            losses: e.losses,
            wo_losses: e.wo_losses,
        })
        .collect();
    if !stats_rows.is_empty()
        && let Ok(payload) = serde_json::to_string(&stats_rows)
    {
        let mut req = agent
            .post(&format!(
                "{base_url}/rest/v1/signal_leaderboard?on_conflict=player_key"
            ))
            .header("apikey", service_key)
            .header("Content-Type", "application/json")
            .header("Prefer", "resolution=merge-duplicates");
        if send_bearer {
            req = req.header("Authorization", &format!("Bearer {service_key}"));
        }
        let _ = req.send(&payload);
    }

    let match_row = SupabaseMatchRow {
        id: rec.id,
        p1_name: rec.p1_name,
        p2_name: rec.p2_name,
        p1_fighter: rec.p1_fighter,
        p2_fighter: rec.p2_fighter,
        winner_side: rec.winner_side,
        p1_rounds: rec.p1_rounds,
        p2_rounds: rec.p2_rounds,
        elo_delta_p1: rec.elo_delta_p1,
        is_wo: rec.is_wo,
        timestamp_unix: rec.timestamp_unix,
    };
    if let Ok(payload) = serde_json::to_string(&match_row) {
        let mut req = agent
            .post(&format!("{base_url}/rest/v1/signal_match_history"))
            .header("apikey", service_key)
            .header("Content-Type", "application/json");
        if send_bearer {
            req = req.header("Authorization", &format!("Bearer {service_key}"));
        }
        let _ = req.send(&payload);
    }
    Ok(())
}

fn push_event_to_supabase(
    base_url: &str,
    service_key: &str,
    event: EcosystemEventPayload,
) -> Result<(), String> {
    let agent = supabase_agent();
    let send_bearer = should_send_bearer_header(service_key);
    let payload = serde_json::to_string(&event).map_err(|e| e.to_string())?;
    let mut req = agent
        .post(&format!("{base_url}/rest/v1/ecosystem_events"))
        .header("apikey", service_key)
        .header("Content-Type", "application/json");
    if send_bearer {
        req = req.header("Authorization", &format!("Bearer {service_key}"));
    }
    let _ = req.send(&payload);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::should_send_bearer_header;

    #[test]
    fn skips_bearer_header_for_modern_supabase_secret_keys_and_keeps_it_for_jwt_keys() {
        assert!(!should_send_bearer_header("sb_secret_example_key"));
        assert!(!should_send_bearer_header("sb_publishable_example_key"));
        assert!(should_send_bearer_header("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.payload.sig"));
    }
}
