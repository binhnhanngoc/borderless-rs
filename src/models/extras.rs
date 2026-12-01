//! Sidecar UI preferences, per-favorite enable/pin metadata, and JSON import/export
//! kept separate from `config.bin` so protobuf wire compatibility stays 100% intact.

use crate::models::{Config, Favorite, FavoriteSize, FavoriteType, PRectangle};
use crate::system::AppEnvironment;
use chrono::Local;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AccentPreset {
    #[default]
    Cyan,
    Violet,
    Emerald,
    Amber,
    Rose,
}

impl AccentPreset {
    pub const ALL: &'static [AccentPreset] = &[
        AccentPreset::Cyan,
        AccentPreset::Violet,
        AccentPreset::Emerald,
        AccentPreset::Amber,
        AccentPreset::Rose,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Cyan => "Cyan",
            Self::Violet => "Violet",
            Self::Emerald => "Emerald",
            Self::Amber => "Amber",
            Self::Rose => "Rose",
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiExtras {
    pub theme_mode: ThemeMode,
    pub accent: AccentPreset,
    pub disabled_favorites: HashSet<String>,
    pub pinned_favorites: HashSet<String>,
    #[serde(default = "default_true")]
    pub show_toasts: bool,
}

impl Default for UiExtras {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Dark,
            accent: AccentPreset::Cyan,
            disabled_favorites: HashSet::new(),
            pinned_favorites: HashSet::new(),
            show_toasts: true,
        }
    }
}

impl UiExtras {
    pub fn load() -> Self {
        Self::load_from_path(&AppEnvironment::extras_path())
    }

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to_path(&AppEnvironment::extras_path())
    }

    pub fn load_from_path(path: &Path) -> Self {
        if !path.exists() {
            return Self::default();
        }
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_to_path(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, &json)?;
        if fs::rename(&tmp, path).is_err() {
            fs::write(path, &json)?;
            let _ = fs::remove_file(&tmp);
        }
        Ok(())
    }

    pub fn is_favorite_enabled(&self, key: &str) -> bool {
        !self.disabled_favorites.contains(key)
    }

    pub fn set_favorite_enabled(&mut self, key: &str, enabled: bool) {
        if enabled {
            self.disabled_favorites.remove(key);
        } else {
            self.disabled_favorites.insert(key.to_string());
        }
    }

    pub fn is_favorite_pinned(&self, key: &str) -> bool {
        self.pinned_favorites.contains(key)
    }

    pub fn set_favorite_pinned(&mut self, key: &str, pinned: bool) {
        if pinned {
            self.pinned_favorites.insert(key.to_string());
        } else {
            self.pinned_favorites.remove(key);
        }
    }

    pub fn rename_favorite_key(&mut self, old_key: &str, new_key: &str) {
        if old_key == new_key {
            return;
        }
        if self.disabled_favorites.remove(old_key) {
            self.disabled_favorites.insert(new_key.to_string());
        }
        if self.pinned_favorites.remove(old_key) {
            self.pinned_favorites.insert(new_key.to_string());
        }
    }

    pub fn remove_favorite_key(&mut self, key: &str) {
        self.disabled_favorites.remove(key);
        self.pinned_favorites.remove(key);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RectJson {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl From<PRectangle> for RectJson {
    fn from(r: PRectangle) -> Self {
        Self {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        }
    }
}

impl From<RectJson> for PRectangle {
    fn from(r: RectJson) -> Self {
        Self {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FavoriteTypeJson {
    Process,
    Title,
    Regex,
}

impl From<FavoriteType> for FavoriteTypeJson {
    fn from(t: FavoriteType) -> Self {
        match t {
            FavoriteType::Process => Self::Process,
            FavoriteType::Title => Self::Title,
            FavoriteType::Regex => Self::Regex,
        }
    }
}

impl From<FavoriteTypeJson> for FavoriteType {
    fn from(t: FavoriteTypeJson) -> Self {
        match t {
            FavoriteTypeJson::Process => Self::Process,
            FavoriteTypeJson::Title => Self::Title,
            FavoriteTypeJson::Regex => Self::Regex,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FavoriteSizeJson {
    Fullscreen,
    Specific,
    NoChange,
}

impl From<FavoriteSize> for FavoriteSizeJson {
    fn from(s: FavoriteSize) -> Self {
        match s {
            FavoriteSize::FullScreen => Self::Fullscreen,
            FavoriteSize::SpecificSize => Self::Specific,
            FavoriteSize::NoChange => Self::NoChange,
        }
    }
}

impl From<FavoriteSizeJson> for FavoriteSize {
    fn from(s: FavoriteSizeJson) -> Self {
        match s {
            FavoriteSizeJson::Fullscreen => Self::FullScreen,
            FavoriteSizeJson::Specific => Self::SpecificSize,
            FavoriteSizeJson::NoChange => Self::NoChange,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavoriteJson {
    pub fav_type: FavoriteTypeJson,
    pub size: FavoriteSizeJson,
    pub search_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fav_screen: Option<RectJson>,
    #[serde(default)]
    pub offset_l: i32,
    #[serde(default)]
    pub offset_t: i32,
    #[serde(default)]
    pub offset_r: i32,
    #[serde(default)]
    pub offset_b: i32,
    #[serde(default = "default_true")]
    pub should_maximize: bool,
    #[serde(default)]
    pub position_x: i32,
    #[serde(default)]
    pub position_y: i32,
    #[serde(default)]
    pub position_w: i32,
    #[serde(default)]
    pub position_h: i32,
    #[serde(default)]
    pub remove_menus: bool,
    #[serde(default)]
    pub top_most: bool,
    #[serde(default)]
    pub hide_windows_taskbar: bool,
    #[serde(default)]
    pub hide_mouse_cursor: bool,
    #[serde(default)]
    pub delay_borderless: bool,
    #[serde(default)]
    pub mute_in_background: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub pinned: bool,
}

impl FavoriteJson {
    pub fn from_favorite(fav: &Favorite, extras: &UiExtras) -> Self {
        Self {
            fav_type: fav.fav_type.into(),
            size: fav.size.into(),
            search_text: fav.search_text.clone(),
            fav_screen: fav.fav_screen.filter(|r| !r.is_zero()).map(RectJson::from),
            offset_l: fav.offset_l,
            offset_t: fav.offset_t,
            offset_r: fav.offset_r,
            offset_b: fav.offset_b,
            should_maximize: fav.should_maximize,
            position_x: fav.position_x,
            position_y: fav.position_y,
            position_w: fav.position_w,
            position_h: fav.position_h,
            remove_menus: fav.remove_menus,
            top_most: fav.top_most,
            hide_windows_taskbar: fav.hide_windows_taskbar,
            hide_mouse_cursor: fav.hide_mouse_cursor,
            delay_borderless: fav.delay_borderless,
            mute_in_background: fav.mute_in_background,
            enabled: extras.is_favorite_enabled(&fav.search_text),
            pinned: extras.is_favorite_pinned(&fav.search_text),
        }
    }

    pub fn into_favorite(self) -> (Favorite, bool, bool) {
        let fav = Favorite {
            fav_type: self.fav_type.into(),
            size: self.size.into(),
            search_text: self.search_text,
            fav_screen: self
                .fav_screen
                .map(PRectangle::from)
                .filter(|r| !r.is_zero()),
            offset_l: self.offset_l,
            offset_t: self.offset_t,
            offset_r: self.offset_r,
            offset_b: self.offset_b,
            should_maximize: self.should_maximize,
            position_x: self.position_x,
            position_y: self.position_y,
            position_w: self.position_w,
            position_h: self.position_h,
            remove_menus: self.remove_menus,
            top_most: self.top_most,
            hide_windows_taskbar: self.hide_windows_taskbar,
            hide_mouse_cursor: self.hide_mouse_cursor,
            delay_borderless: self.delay_borderless,
            mute_in_background: self.mute_in_background,
            is_running: false,
            running_pid: 0,
        };
        (fav, self.enabled, self.pinned)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavoritesExportBundle {
    pub version: u32,
    pub exported_at: String,
    pub favorites: Vec<FavoriteJson>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportSummary {
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
}

pub fn export_favorites_json(
    favorites: &[Favorite],
    extras: &UiExtras,
) -> Result<String, serde_json::Error> {
    let bundle = FavoritesExportBundle {
        version: 1,
        exported_at: Local::now().to_rfc3339(),
        favorites: favorites
            .iter()
            .map(|f| FavoriteJson::from_favorite(f, extras))
            .collect(),
    };
    serde_json::to_string_pretty(&bundle)
}

pub fn import_favorites_json(
    raw_json: &str,
    config: &mut Config,
    extras: &mut UiExtras,
    replace_existing: bool,
) -> Result<ImportSummary, String> {
    let items: Vec<FavoriteJson> =
        if let Ok(bundle) = serde_json::from_str::<FavoritesExportBundle>(raw_json) {
            bundle.favorites
        } else if let Ok(list) = serde_json::from_str::<Vec<FavoriteJson>>(raw_json) {
            list
        } else {
            return Err("Invalid JSON format: expected BorderlessRS favorites bundle or array.".into());
        };

    // Validate all entries before mutating state.
    let mut validated: Vec<(Favorite, bool, bool)> = Vec::with_capacity(items.len());
    let mut seen_keys = HashSet::new();
    for mut item in items {
        item.search_text = item.search_text.trim().to_string();
        if item.search_text.is_empty() {
            continue;
        }
        if matches!(item.fav_type, FavoriteTypeJson::Regex)
            && Regex::new(&item.search_text).is_err()
        {
            return Err(format!("Invalid regex pattern in import: '{}'", item.search_text));
        }
        if seen_keys.insert(item.search_text.clone()) {
            validated.push(item.into_favorite());
        }
    }

    let mut summary = ImportSummary::default();

    if replace_existing {
        config.favorites.clear();
        extras.disabled_favorites.clear();
        extras.pinned_favorites.clear();
        for (fav, enabled, pinned) in validated {
            extras.set_favorite_enabled(&fav.search_text, enabled);
            extras.set_favorite_pinned(&fav.search_text, pinned);
            config.favorites.push(fav);
            summary.added += 1;
        }
        return Ok(summary);
    }

    for (fav, enabled, pinned) in validated {
        if let Some(existing) = config
            .favorites
            .iter_mut()
            .find(|f| f.search_text == fav.search_text)
        {
            *existing = fav.clone();
            extras.set_favorite_enabled(&fav.search_text, enabled);
            extras.set_favorite_pinned(&fav.search_text, pinned);
            summary.updated += 1;
        } else {
            extras.set_favorite_enabled(&fav.search_text, enabled);
            extras.set_favorite_pinned(&fav.search_text, pinned);
            config.favorites.push(fav);
            summary.added += 1;
        }
    }

    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_extras_roundtrip_and_key_helpers() {
        let mut extras = UiExtras {
            theme_mode: ThemeMode::Light,
            accent: AccentPreset::Violet,
            show_toasts: false,
            ..Default::default()
        };
        extras.set_favorite_enabled("gameA", false);
        extras.set_favorite_pinned("gameB", true);

        let dir = std::env::temp_dir().join("borderless_rs_extras_test");
        let path = dir.join("ui_extras.json");
        extras.save_to_path(&path).expect("save extras");
        let loaded = UiExtras::load_from_path(&path);
        assert_eq!(extras, loaded);
        assert!(!loaded.is_favorite_enabled("gameA"));
        assert!(loaded.is_favorite_enabled("gameB"));
        assert!(loaded.is_favorite_pinned("gameB"));

        let mut renamed = loaded;
        renamed.rename_favorite_key("gameA", "gameA_v2");
        assert!(renamed.is_favorite_enabled("gameA"));
        assert!(!renamed.is_favorite_enabled("gameA_v2"));
        renamed.remove_favorite_key("gameB");
        assert!(!renamed.is_favorite_pinned("gameB"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn favorites_json_export_and_import_merge_and_replace() {
        let mut cfg = Config::default();
        let mut fav1 = Favorite::from_process_name("eldenring");
        fav1.mute_in_background = true;
        fav1.top_most = true;
        let fav2 = Favorite::from_regex(r"^Cyberpunk.*$");
        cfg.add_favorite(fav1);
        cfg.add_favorite(fav2);

        let mut extras = UiExtras::default();
        extras.set_favorite_enabled("eldenring", false);
        extras.set_favorite_pinned(r"^Cyberpunk.*$", true);

        let json = export_favorites_json(&cfg.favorites, &extras).expect("export json");

        // Import into another config via merge
        let mut target_cfg = Config::default();
        target_cfg.add_favorite(Favorite::from_process_name("existing_game"));
        let mut target_extras = UiExtras::default();
        let sum = import_favorites_json(&json, &mut target_cfg, &mut target_extras, false)
            .expect("merge import");
        assert_eq!(sum.added, 2);
        assert_eq!(sum.updated, 0);
        assert_eq!(target_cfg.favorites.len(), 3);
        assert!(!target_extras.is_favorite_enabled("eldenring"));
        assert!(target_extras.is_favorite_pinned(r"^Cyberpunk.*$"));

        // Merge again updates existing entries
        let sum2 = import_favorites_json(&json, &mut target_cfg, &mut target_extras, false)
            .expect("second merge");
        assert_eq!(sum2.added, 0);
        assert_eq!(sum2.updated, 2);

        // Replace mode clears unrelated entries
        let sum3 = import_favorites_json(&json, &mut target_cfg, &mut target_extras, true)
            .expect("replace import");
        assert_eq!(sum3.added, 2);
        assert_eq!(target_cfg.favorites.len(), 2);
    }

    #[test]
    fn favorites_json_import_rejects_invalid_json_or_regex() {
        let mut cfg = Config::default();
        let mut extras = UiExtras::default();

        assert!(import_favorites_json("{not valid json", &mut cfg, &mut extras, false).is_err());

        let bad_regex = r#"[{"fav_type":"regex","size":"fullscreen","search_text":"[unclosed("}]"#;
        assert!(import_favorites_json(bad_regex, &mut cfg, &mut extras, false).is_err());
    }
}
