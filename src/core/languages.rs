use crate::system::AppEnvironment;
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::Path;

/// Built-in language packs embedded directly into the binary.
const EMBEDDED_LANGUAGES: &[(&str, &str, &str)] = &[
    ("de-DE", "Deutsch (Deutschland)", include_str!("../../assets/languages/de-DE.lang")),
    ("en-US", "English (United States)", include_str!("../../assets/languages/en-US.lang")),
    ("es-419", "Español (Latinoamérica)", include_str!("../../assets/languages/es-419.lang")),
    ("fr-FR", "Français (France)", include_str!("../../assets/languages/fr-FR.lang")),
    ("it-IT", "Italiano (Italia)", include_str!("../../assets/languages/it-IT.lang")),
    ("ja-JP", "日本語 (日本)", include_str!("../../assets/languages/ja-JP.lang")),
    ("ko-KR", "한국어 (대한민국)", include_str!("../../assets/languages/ko-KR.lang")),
    ("pl-PL", "Polski (Polska)", include_str!("../../assets/languages/pl-PL.lang")),
    ("ru-RU", "Русский (Россия)", include_str!("../../assets/languages/ru-RU.lang")),
    ("sl-SI", "Slovenščina (Slovenija)", include_str!("../../assets/languages/sl-SI.lang")),
    ("zh-CN", "中文 (中国)", include_str!("../../assets/languages/zh-CN.lang")),
    ("zh-TW", "中文 (台灣)", include_str!("../../assets/languages/zh-TW.lang")),
];

#[derive(Debug, Clone)]
pub struct LanguagePack {
    pub culture: String,
    pub display_name: String,
    pub entries: BTreeMap<String, String>,
}

impl LanguagePack {
    pub fn parse(culture: &str, display_name: &str, content: &str) -> Self {
        let mut entries = BTreeMap::new();
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('|') {
                let key = k.trim().to_lowercase();
                let val = v.trim().replace("\\r\\n", "\n").replace("\\n", "\n");
                entries.entry(key).or_insert(val);
            }
        }
        Self {
            culture: culture.to_string(),
            display_name: display_name.to_string(),
            entries,
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(&key.to_lowercase()).map(|s| s.as_str())
    }
}

/// Localization manager with embedded language packs and optional disk overrides.
#[derive(Debug, Clone)]
pub struct LanguageManager {
    pub current_culture: String,
    pub languages: BTreeMap<String, LanguagePack>,
}

impl LanguageManager {
    pub fn load(default_culture: &str) -> Self {
        let mut languages = BTreeMap::new();

        // 1. Load embedded language packs first.
        for &(culture, display, content) in EMBEDDED_LANGUAGES {
            languages.insert(
                culture.to_string(),
                LanguagePack::parse(culture, display, content),
            );
        }

        // 2. If a Languages.zip sits beside the executable, extract it to DataPath/Languages.
        let zip_path = Path::new("Languages.zip");
        if zip_path.exists() {
            let _ = Self::extract_languages_zip(zip_path, &AppEnvironment::languages_path());
        }

        // 3. Overlay any custom .lang files present in %APPDATA%\...\Languages.
        let lang_dir = AppEnvironment::languages_path();
        if let Ok(read_dir) = fs::read_dir(&lang_dir) {
            for entry in read_dir.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("lang") {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        if let Ok(content) = fs::read_to_string(&path) {
                            let display = languages
                                .get(stem)
                                .map(|l| l.display_name.clone())
                                .unwrap_or_else(|| stem.to_string());
                            let pack = LanguagePack::parse(stem, &display, &content);
                            if !pack.entries.is_empty() {
                                languages.insert(stem.to_string(), pack);
                            }
                        }
                    }
                }
            }
        }

        let current_culture = if languages.contains_key(default_culture) {
            default_culture.to_string()
        } else {
            "en-US".to_string()
        };

        Self {
            current_culture,
            languages,
        }
    }

    fn extract_languages_zip(zip_path: &Path, out_dir: &Path) -> Result<(), String> {
        let file = fs::File::open(zip_path).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            let Some(enclosed) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
                continue;
            };
            let dest = out_dir.join(enclosed);
            if entry.is_dir() {
                fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
            } else {
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut buf = Vec::new();
                entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
                fs::write(&dest, buf).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    pub fn set_culture(&mut self, culture: &str) -> bool {
        if self.languages.contains_key(culture) {
            self.current_culture = culture.to_string();
            true
        } else {
            false
        }
    }

    /// Looks up a translation key with automatic fallback to `en-US` and finally the key itself.
    pub fn t<'a>(&'a self, key: &'a str) -> &'a str {
        if let Some(pack) = self.languages.get(&self.current_culture) {
            if let Some(val) = pack.get(key) {
                return val;
            }
        }
        if let Some(en) = self.languages.get("en-US") {
            if let Some(val) = en.get(key) {
                return val;
            }
        }
        key
    }

    pub fn available_languages(&self) -> Vec<(&str, &str)> {
        self.languages
            .values()
            .map(|p| (p.culture.as_str(), p.display_name.as_str()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_all_12_shipped_languages_and_resolves_keys() {
        let mgr = LanguageManager::load("en-US");
        assert!(mgr.languages.len() >= 12);
        assert_eq!(mgr.t("toolStripOptions"), "Options");
        assert_eq!(mgr.t("superSize"), "SuperSize!");
        assert_eq!(mgr.t("missing_key_fallback"), "missing_key_fallback");
    }

    #[test]
    fn switches_culture_and_falls_back_cleanly() {
        let mut mgr = LanguageManager::load("de-DE");
        assert_eq!(mgr.current_culture, "de-DE");
        assert!(!mgr.t("toolStripOptions").is_empty());
        assert!(mgr.set_culture("ja-JP"));
        assert_eq!(mgr.current_culture, "ja-JP");
    }
}
