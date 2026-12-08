use std::time::{Duration, SystemTime, UNIX_EPOCH};

use kairos_sim::{SimEvent, SimEventKind};
use serde_json::{Value, json};

#[derive(Clone, Debug)]
pub struct TelemetryClient {
    enabled: bool,
    endpoint: String,
    session_id: String,
    locale: String,
    last_match_over_frame: Option<u32>,
}

impl TelemetryClient {
    pub fn new(enabled: bool, signaling_url: &str, locale: &str) -> Self {
        let endpoint = normalize_events_endpoint(signaling_url);
        let now_nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let session_id = format!("g_{:x}_{:x}", std::process::id(), now_nanos & 0xFFFF_FFFF_FFFF);
        Self {
            enabled: enabled && !endpoint.is_empty(),
            endpoint,
            session_id,
            locale: locale.trim().to_owned(),
            last_match_over_frame: None,
        }
    }

    pub fn disabled() -> Self {
        Self {
            enabled: false,
            endpoint: String::new(),
            session_id: String::new(),
            locale: "en".to_owned(),
            last_match_over_frame: None,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub fn emit(&self, event_name: &str, meta: Value) {
        if !self.enabled || self.endpoint.is_empty() {
            return;
        }
        let payload = json!({
            "source": "game",
            "event_name": event_name,
            "session_id": self.session_id,
            "locale": self.locale,
            "os": std::env::consts::OS,
            "app_version": env!("CARGO_PKG_VERSION"),
            "meta": meta,
        });
        let Ok(body) = serde_json::to_string(&payload) else {
            return;
        };
        let endpoint = self.endpoint.clone();
        std::thread::spawn(move || {
            let agent = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_millis(2500)))
                .build()
                .new_agent();
            let _ = agent
                .post(&endpoint)
                .header("Content-Type", "application/json")
                .send(&body);
        });
    }

    pub fn observe_sim_events(
        &mut self,
        events: &[SimEvent],
        p1_fighter: &str,
        p2_fighter: &str,
        arena_id: &str,
        mode_label: &str,
    ) {
        if !self.enabled {
            return;
        }
        for ev in events {
            if let SimEventKind::MatchOver {
                winner,
                p1_rounds,
                p2_rounds,
            } = ev.kind
            {
                if self.last_match_over_frame == Some(ev.frame) {
                    continue;
                }
                self.last_match_over_frame = Some(ev.frame);
                self.emit(
                    "match_complete",
                    json!({
                        "p1_fighter": p1_fighter,
                        "p2_fighter": p2_fighter,
                        "arena": arena_id,
                        "mode": mode_label,
                        "winner": winner,
                        "p1_rounds": p1_rounds,
                        "p2_rounds": p2_rounds,
                    }),
                );
            }
        }
    }
}

pub fn normalize_events_endpoint(raw_signaling_url: &str) -> String {
    let trimmed = raw_signaling_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return String::new();
    }
    let http_base = if let Some(rest) = trimmed.strip_prefix("wss://") {
        format!("https://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("ws://") {
        format!("http://{rest}")
    } else if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        trimmed.to_owned()
    } else {
        return String::new();
    };
    format!("{http_base}/insights/event")
}

#[cfg(test)]
mod tests {
    use super::*;
    use kairos_sim::SimEventKind;

    #[test]
    fn normalizes_ws_and_http_signaling_urls_to_insights_endpoint() {
        assert_eq!(
            normalize_events_endpoint("wss://kairos-signal.onrender.com/"),
            "https://kairos-signal.onrender.com/insights/event"
        );
        assert_eq!(
            normalize_events_endpoint("ws://127.0.0.1:3536"),
            "http://127.0.0.1:3536/insights/event"
        );
        assert_eq!(
            normalize_events_endpoint("https://signal.example.org"),
            "https://signal.example.org/insights/event"
        );
        assert_eq!(normalize_events_endpoint(""), "");
    }

    #[test]
    fn disabled_client_never_emits_and_respects_flag() {
        let mut client = TelemetryClient::disabled();
        assert!(!client.is_enabled());
        assert_eq!(client.endpoint(), "");

        // Calling emit / observe_sim_events on disabled client is a clean synchronous no-op
        client.emit("game_start", json!({ "profile": "default" }));
        client.observe_sim_events(
            &[SimEvent {
                frame: 120,
                seq: 0,
                kind: SimEventKind::MatchOver {
                    winner: Some(0),
                    p1_rounds: 2,
                    p2_rounds: 0,
                },
                pos: kairos_math::Vec3Fix::ZERO,
            }],
            "kuro",
            "kaze",
            "octagon_dojo",
            "versus",
        );

        let opt_out = TelemetryClient::new(false, "wss://kairos-signal.onrender.com", "pt-BR");
        assert!(!opt_out.is_enabled());
        client = TelemetryClient::new(true, "wss://kairos-signal.onrender.com", "pt-BR");
        assert!(client.is_enabled());
        assert_eq!(
            client.endpoint(),
            "https://kairos-signal.onrender.com/insights/event"
        );
    }
}
