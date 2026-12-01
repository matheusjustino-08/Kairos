use crate::ModError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KairosUri {
    JoinRoom { room_code: String },
    Mod { mod_id: String },
}

impl KairosUri {
    /// Parses a `kairos://join/<ROOM_CODE>` or `kairos://mod/<MOD_ID>` URI securely.
    pub fn parse(raw: &str) -> Result<Self, ModError> {
        let trimmed = raw.trim();
        let rest = trimmed
            .strip_prefix("kairos://")
            .ok_or_else(|| ModError::Validation(format!("expected kairos:// URI, got '{trimmed}'")))?;

        let rest = rest.trim_end_matches('/');
        if let Some(room) = rest.strip_prefix("join/") {
            let clean = room.trim().to_ascii_uppercase();
            if clean.len() == 6 && clean.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Ok(Self::JoinRoom { room_code: clean });
            }
            return Err(ModError::Validation(format!(
                "invalid kairos://join room code '{room}'"
            )));
        }

        if let Some(mod_id) = rest.strip_prefix("mod/") {
            let clean = mod_id.trim();
            if is_valid_mod_slug(clean) {
                return Ok(Self::Mod {
                    mod_id: clean.to_owned(),
                });
            }
            return Err(ModError::Validation(format!(
                "invalid kairos://mod identifier '{mod_id}'"
            )));
        }

        Err(ModError::Validation(format!(
            "unsupported kairos:// action in '{trimmed}'"
        )))
    }

    pub fn to_uri_string(&self) -> String {
        match self {
            Self::JoinRoom { room_code } => format!("kairos://join/{room_code}"),
            Self::Mod { mod_id } => format!("kairos://mod/{mod_id}"),
        }
    }
}

pub fn is_valid_mod_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 64
        && !slug.contains("..")
        && slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_kairos_uris_and_rejects_traversal() {
        assert_eq!(
            KairosUri::parse("kairos://join/k9p4x2/").unwrap(),
            KairosUri::JoinRoom {
                room_code: "K9P4X2".into()
            }
        );
        assert_eq!(
            KairosUri::parse("kairos://mod/kuro-cyber-pack_1").unwrap(),
            KairosUri::Mod {
                mod_id: "kuro-cyber-pack_1".into()
            }
        );
        assert!(KairosUri::parse("https://kairos.gg/mod/base").is_err());
        assert!(KairosUri::parse("kairos://mod/../evil").is_err());
        assert!(KairosUri::parse("kairos://mod/a/b").is_err());
        assert!(KairosUri::parse("kairos://join/TOOLONG1").is_err());
    }
}
