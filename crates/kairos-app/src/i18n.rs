use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Supported localization codes for the KAIROS engine shell (`kairos-app`).
///
/// Strictly isolated from `kairos-sim` and `kairos-math` to preserve rollback determinism.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Locale {
    En,
    PtBr,
    Es,
}

impl Locale {
    pub const ALL: [Self; 3] = [Self::En, Self::PtBr, Self::Es];

    #[inline]
    pub const fn as_code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::PtBr => "pt-BR",
            Self::Es => "es",
        }
    }

    #[inline]
    pub const fn next(self) -> Self {
        match self {
            Self::En => Self::PtBr,
            Self::PtBr => Self::Es,
            Self::Es => Self::En,
        }
    }

    /// Parses BCP-47 / POSIX locale tags (e.g. `"pt-BR"`, `"pt_BR.UTF-8"`, `"es-419"`, `"en"`),
    /// falling back to [`Locale::En`].
    pub fn from_tag(tag: &str) -> Self {
        let lower = tag.trim().to_ascii_lowercase();
        if lower.starts_with("pt") {
            Self::PtBr
        } else if lower.starts_with("es") {
            Self::Es
        } else {
            Self::En
        }
    }

    /// Detects the active locale from `--lang <code>` CLI arguments, then environment
    /// variables (`KAIROS_LANG`, `LC_ALL`, `LANG`), falling back to `en`.
    pub fn detect_from_args_or_env(args: &[String]) -> Self {
        if let Some(tag) = args
            .windows(2)
            .find(|w| w[0] == "--lang")
            .map(|w| w[1].as_str())
        {
            return Self::from_tag(tag);
        }

        for arg in args {
            if let Some(tag) = arg.strip_prefix("--lang=") {
                return Self::from_tag(tag);
            }
        }

        for var in ["KAIROS_LANG", "LC_ALL", "LANG"] {
            if let Ok(val) = std::env::var(var)
                && !val.trim().is_empty()
            {
                return Self::from_tag(&val);
            }
        }

        Self::En
    }
}

#[derive(Debug)]
pub enum I18nError {
    NotFound(String),
    Io { path: PathBuf, source: std::io::Error },
    Toml { path: PathBuf, source: toml::de::Error },
}

impl fmt::Display for I18nError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(msg) => write!(f, "locales directory not found: {msg}"),
            Self::Io { path, source } => {
                write!(f, "failed to read {}: {source}", path.display())
            }
            Self::Toml { path, source } => {
                write!(f, "failed to parse {}: {source}", path.display())
            }
        }
    }
}

impl std::error::Error for I18nError {}

/// Runtime translation catalog loaded from external `/locales/*.toml` files.
#[derive(Clone, Debug)]
pub struct I18n {
    catalogs: BTreeMap<Locale, BTreeMap<String, String>>,
}

impl I18n {
    /// Finds `/locales/` from cwd or workspace ancestors and loads `en`, `pt-BR`, and `es`.
    pub fn load_default() -> Result<Self, I18nError> {
        let dir = Self::find_locales_dir()?;
        Self::load_from_dir(&dir)
    }

    /// Embedded English fallback used exclusively if loading `/locales/` from disk fails
    /// before error reporting.
    pub fn emergency_en() -> Self {
        let mut catalogs = BTreeMap::new();
        if let Ok(val) = toml::from_str::<toml::Value>(include_str!("../../../locales/en.toml")) {
            let mut map = BTreeMap::new();
            flatten_toml("", &val, &mut map);
            catalogs.insert(Locale::En, map);
        }
        Self { catalogs }
    }

    pub fn find_locales_dir() -> Result<PathBuf, I18nError> {
        let direct = PathBuf::from("locales");
        if direct.join("en.toml").is_file() {
            return Ok(direct);
        }

        if let Ok(cwd) = std::env::current_dir() {
            for ancestor in cwd.ancestors() {
                let candidate = ancestor.join("locales");
                if candidate.join("en.toml").is_file() {
                    return Ok(candidate);
                }
            }
        }

        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        for ancestor in manifest_dir.ancestors() {
            let candidate = ancestor.join("locales");
            if candidate.join("en.toml").is_file() {
                return Ok(candidate);
            }
        }

        Err(I18nError::NotFound(
            "could not locate locales/en.toml from cwd or workspace root".into(),
        ))
    }

    pub fn load_from_dir(dir: &Path) -> Result<Self, I18nError> {
        let mut catalogs = BTreeMap::new();
        for locale in Locale::ALL {
            let path = dir.join(format!("{}.toml", locale.as_code()));
            if !path.is_file() {
                if locale == Locale::En {
                    return Err(I18nError::NotFound(format!(
                        "required base catalog {} is missing",
                        path.display()
                    )));
                }
                continue;
            }
            let text = fs::read_to_string(&path).map_err(|source| I18nError::Io {
                path: path.clone(),
                source,
            })?;
            let value: toml::Value = toml::from_str(&text).map_err(|source| I18nError::Toml {
                path: path.clone(),
                source,
            })?;
            let mut flattened = BTreeMap::new();
            flatten_toml("", &value, &mut flattened);
            catalogs.insert(locale, flattened);
        }

        Ok(Self { catalogs })
    }

    /// Resolves `key` for `locale`, automatically falling back to `Locale::En`, and
    /// returning `key` itself if missing in every catalog.
    pub fn get<'a>(&'a self, locale: Locale, key: &'a str) -> &'a str {
        if let Some(table) = self.catalogs.get(&locale)
            && let Some(val) = table.get(key)
        {
            return val.as_str();
        }
        if locale != Locale::En
            && let Some(en_table) = self.catalogs.get(&Locale::En)
            && let Some(val) = en_table.get(key)
        {
            return val.as_str();
        }
        key
    }

    /// Resolves `key` with fallback to `en` and substitutes `{placeholder}` variables.
    pub fn format(&self, locale: Locale, key: &str, vars: &[(&str, &str)]) -> String {
        let mut out = self.get(locale, key).to_owned();
        for (name, value) in vars {
            let pattern = format!("{{{name}}}");
            out = out.replace(&pattern, value);
        }
        out
    }

    pub fn keys_for(&self, locale: Locale) -> impl Iterator<Item = &str> {
        self.catalogs
            .get(&locale)
            .into_iter()
            .flat_map(|m| m.keys().map(String::as_str))
    }
}

fn flatten_toml(prefix: &str, value: &toml::Value, out: &mut BTreeMap<String, String>) {
    match value {
        toml::Value::Table(table) => {
            for (k, v) in table {
                let next_key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten_toml(&next_key, v, out);
            }
        }
        toml::Value::String(s) => {
            out.insert(prefix.to_owned(), s.clone());
        }
        other => {
            out.insert(prefix.to_owned(), other.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_engine_locales_with_full_key_parity() {
        let i18n = I18n::load_default().expect("locales directory must load");

        let en_keys: Vec<&str> = i18n.keys_for(Locale::En).collect();
        assert!(!en_keys.is_empty());

        for locale in [Locale::PtBr, Locale::Es] {
            let locale_keys: Vec<&str> = i18n.keys_for(locale).collect();
            assert_eq!(
                locale_keys,
                en_keys,
                "locale {} keys must match en.toml 100%",
                locale.as_code()
            );
        }
    }

    #[test]
    fn falls_back_to_english_when_key_missing_in_target_locale() {
        let mut catalogs = BTreeMap::new();
        let mut en = BTreeMap::new();
        en.insert("menu.quit".into(), "Quit".into());
        en.insert("menu.only_en".into(), "English Only".into());

        let mut pt = BTreeMap::new();
        pt.insert("menu.quit".into(), "Sair".into());

        catalogs.insert(Locale::En, en);
        catalogs.insert(Locale::PtBr, pt);

        let i18n = I18n { catalogs };
        assert_eq!(i18n.get(Locale::PtBr, "menu.quit"), "Sair");
        assert_eq!(i18n.get(Locale::PtBr, "menu.only_en"), "English Only");
        assert_eq!(i18n.get(Locale::PtBr, "missing.key"), "missing.key");
    }

    #[test]
    fn formats_placeholders_and_detects_locale_tags() {
        let i18n = I18n::load_default().expect("locales directory must load");
        let title = i18n.format(
            Locale::PtBr,
            "app.window_title",
            &[
                ("p1", "Kuro"),
                ("p2", "Kuro"),
                ("arena", "Dojo Octogonal"),
                ("rollback", "4"),
                ("lang", "pt-BR"),
            ],
        );
        assert!(title.contains("Dojo Octogonal"));
        assert!(title.contains("pt-BR"));

        assert_eq!(Locale::from_tag("pt_BR.UTF-8"), Locale::PtBr);
        assert_eq!(Locale::from_tag("es-419"), Locale::Es);
        assert_eq!(Locale::from_tag("en-US"), Locale::En);
        assert_eq!(Locale::from_tag("fr"), Locale::En);
        assert_eq!(
            Locale::detect_from_args_or_env(&["kairos".into(), "--lang".into(), "es".into()]),
            Locale::Es
        );
    }
}
