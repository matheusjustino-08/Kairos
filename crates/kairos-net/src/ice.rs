use matchbox_socket::RtcIceServerConfig;
use serde::{Deserialize, Serialize};

pub const DEFAULT_SIGNALING_URL: &str = "wss://kairos-signal.onrender.com";
pub const DEFAULT_STUN_URLS: &[&str] = &[
    "stun:stun.l.google.com:19302",
    "stun:stun1.l.google.com:19302",
];

fn default_signaling_url() -> String {
    DEFAULT_SIGNALING_URL.to_owned()
}

fn default_stun_urls() -> Vec<String> {
    DEFAULT_STUN_URLS.iter().map(|s| (*s).to_owned()).collect()
}

/// ICE / STUN / TURN (`coturn`) and signaling configuration persisted in `settings.toml` (`[network]`).
/// Can be overridden dynamically by `KAIROS_TURN_URLS`, `KAIROS_TURN_USER`, `KAIROS_TURN_PASS`,
/// `KAIROS_STUN_URLS`, and `KAIROS_SIGNAL_URL`. Never affects simulation determinism.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkIceConfig {
    #[serde(default = "default_signaling_url")]
    pub signaling_url: String,
    #[serde(default = "default_stun_urls")]
    pub stun_urls: Vec<String>,
    #[serde(default)]
    pub turn_urls: Vec<String>,
    #[serde(default)]
    pub turn_username: String,
    #[serde(default)]
    pub turn_credential: String,
}

impl Default for NetworkIceConfig {
    fn default() -> Self {
        Self {
            signaling_url: default_signaling_url(),
            stun_urls: default_stun_urls(),
            turn_urls: Vec::new(),
            turn_username: String::new(),
            turn_credential: String::new(),
        }
    }
}

impl NetworkIceConfig {
    /// Applies environment-variable overrides (`KAIROS_TURN_URLS`, `KAIROS_TURN_USER`,
    /// `KAIROS_TURN_PASS`, `KAIROS_STUN_URLS`, `KAIROS_SIGNAL_URL`) with STUN fallback.
    pub fn with_env_overrides(&self) -> Self {
        self.with_env_lookup(|key| std::env::var(key).ok())
    }

    pub fn with_env_lookup(&self, mut get_env: impl FnMut(&str) -> Option<String>) -> Self {
        let mut out = self.clone();
        if let Some(sig) = get_env("KAIROS_SIGNAL_URL") {
            let trimmed = sig.trim();
            if !trimmed.is_empty() {
                out.signaling_url = trimmed.to_owned();
            }
        }
        if let Some(stuns) = get_env("KAIROS_STUN_URLS") {
            let parsed = split_nonempty_csv(&stuns);
            if !parsed.is_empty() {
                out.stun_urls = parsed;
            }
        }
        if let Some(turns) = get_env("KAIROS_TURN_URLS") {
            let parsed = split_nonempty_csv(&turns);
            if !parsed.is_empty() {
                out.turn_urls = parsed;
            }
        }
        if let Some(user) = get_env("KAIROS_TURN_USER") {
            let trimmed = user.trim();
            if !trimmed.is_empty() {
                out.turn_username = trimmed.to_owned();
            }
        }
        if let Some(pass) = get_env("KAIROS_TURN_PASS") {
            let trimmed = pass.trim();
            if !trimmed.is_empty() {
                out.turn_credential = trimmed.to_owned();
            }
        }
        if out.stun_urls.is_empty() && out.turn_urls.is_empty() {
            out.stun_urls = default_stun_urls();
        }
        out
    }

    #[inline]
    pub fn has_turn(&self) -> bool {
        self.turn_urls.iter().any(|u| !u.trim().is_empty())
    }

    /// Converts configured STUN + TURN servers into Matchbox WebRTC `RtcIceServerConfig`.
    /// When no TURN servers are configured, falls back cleanly to public STUN.
    pub fn to_rtc_ice_config(&self) -> RtcIceServerConfig {
        let mut urls: Vec<String> = self
            .stun_urls
            .iter()
            .map(|u| u.trim())
            .filter(|u| !u.is_empty())
            .map(str::to_owned)
            .collect();

        if urls.is_empty() {
            urls = default_stun_urls();
        }

        let turn_clean: Vec<String> = self
            .turn_urls
            .iter()
            .map(|u| u.trim())
            .filter(|u| !u.is_empty())
            .map(str::to_owned)
            .collect();
        let has_turn = !turn_clean.is_empty();
        urls.extend(turn_clean);

        let username = if has_turn && !self.turn_username.trim().is_empty() {
            Some(self.turn_username.trim().to_owned())
        } else {
            None
        };
        let credential = if has_turn && !self.turn_credential.trim().is_empty() {
            Some(self.turn_credential.trim().to_owned())
        } else {
            None
        };

        RtcIceServerConfig {
            urls,
            username,
            credential,
        }
    }
}

fn split_nonempty_csv(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_falls_back_to_public_stun_without_turn_credentials() {
        let cfg = NetworkIceConfig::default();
        assert!(!cfg.has_turn());
        let rtc = cfg.to_rtc_ice_config();
        assert!(rtc.urls.iter().any(|u| u.starts_with("stun:")));
        assert_eq!(rtc.username, None);
        assert_eq!(rtc.credential, None);
    }

    #[test]
    fn env_overrides_inject_coturn_urls_and_credentials_with_stun_fallback() {
        let base = NetworkIceConfig::default();
        let resolved = base.with_env_lookup(|key| match key {
            "KAIROS_TURN_URLS" => Some("turn:turn.kairos.gg:3478, turns:turn.kairos.gg:5349".into()),
            "KAIROS_TURN_USER" => Some("kairos_user".into()),
            "KAIROS_TURN_PASS" => Some("s3cret_turn_pw".into()),
            "KAIROS_SIGNAL_URL" => Some("wss://signal.kairos.gg".into()),
            _ => None,
        });
        assert!(resolved.has_turn());
        assert_eq!(resolved.signaling_url, "wss://signal.kairos.gg");

        let rtc = resolved.to_rtc_ice_config();
        assert!(rtc.urls.iter().any(|u| u == "stun:stun.l.google.com:19302"));
        assert!(rtc.urls.iter().any(|u| u == "turn:turn.kairos.gg:3478"));
        assert!(rtc.urls.iter().any(|u| u == "turns:turn.kairos.gg:5349"));
        assert_eq!(rtc.username.as_deref(), Some("kairos_user"));
        assert_eq!(rtc.credential.as_deref(), Some("s3cret_turn_pw"));
    }
}
