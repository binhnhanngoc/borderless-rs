use crate::models::ProcessDetails;
use crate::system::AppEnvironment;
use prost::Message;
use regex::Regex;
use std::fs;
use std::path::Path;

/// Simple screen/window rectangle matching System.Drawing.Rectangle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn from_ltrb(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        }
    }

    pub const fn left(&self) -> i32 {
        self.x
    }

    pub const fn top(&self) -> i32 {
        self.y
    }

    pub const fn right(&self) -> i32 {
        self.x + self.width
    }

    pub const fn bottom(&self) -> i32 {
        self.y + self.height
    }

    pub const fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Computes the smallest rectangle containing both `self` and `other`.
    pub fn union_with(&self, other: Rect) -> Rect {
        if self.is_empty() && self.x == 0 && self.y == 0 {
            return other;
        }
        let min_x = self.left().min(other.left());
        let min_y = self.top().min(other.top());
        let max_x = self.right().max(other.right());
        let max_y = self.bottom().max(other.bottom());
        Rect::from_ltrb(min_x, min_y, max_x, max_y)
    }
}

/// Protobuf-serializable rectangle.
#[derive(Clone, Copy, PartialEq, Eq, Message)]
pub struct PRectangle {
    #[prost(int32, tag = "1")]
    pub x: i32,
    #[prost(int32, tag = "2")]
    pub y: i32,
    #[prost(int32, tag = "3")]
    pub width: i32,
    #[prost(int32, tag = "4")]
    pub height: i32,
}

impl From<Rect> for PRectangle {
    fn from(r: Rect) -> Self {
        Self {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        }
    }
}

impl From<PRectangle> for Rect {
    fn from(r: PRectangle) -> Self {
        Self {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        }
    }
}

impl PRectangle {
    pub fn is_zero(&self) -> bool {
        self.x == 0 && self.y == 0 && self.width == 0 && self.height == 0
    }
}

/// Window sizing mode applied when making a favorite borderless.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum FavoriteSize {
    #[default]
    FullScreen = 0,
    SpecificSize = 1,
    NoChange = 2,
}

impl From<i32> for FavoriteSize {
    fn from(value: i32) -> Self {
        match value {
            1 => Self::SpecificSize,
            2 => Self::NoChange,
            _ => Self::FullScreen,
        }
    }
}

/// Matching rule type for a favorite entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum FavoriteType {
    #[default]
    Process = 0,
    Title = 1,
    Regex = 2,
}

impl FavoriteType {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Process => "Process",
            Self::Title => "Title",
            Self::Regex => "Regex",
        }
    }
}

impl From<i32> for FavoriteType {
    fn from(value: i32) -> Self {
        match value {
            1 => Self::Title,
            2 => Self::Regex,
            _ => Self::Process,
        }
    }
}

/// Protobuf wire representation of a `Favorite` entry.
#[derive(Clone, PartialEq, Message)]
pub struct FavoriteProto {
    #[prost(int32, optional, tag = "1")]
    pub fav_type: Option<i32>,
    #[prost(int32, optional, tag = "2")]
    pub size: Option<i32>,
    #[prost(string, optional, tag = "3")]
    pub search_text: Option<String>,
    #[prost(message, optional, tag = "4")]
    pub fav_screen: Option<PRectangle>,
    #[prost(int32, optional, tag = "5")]
    pub offset_l: Option<i32>,
    #[prost(int32, optional, tag = "6")]
    pub offset_t: Option<i32>,
    #[prost(int32, optional, tag = "7")]
    pub offset_r: Option<i32>,
    #[prost(int32, optional, tag = "8")]
    pub offset_b: Option<i32>,
    #[prost(bool, optional, tag = "9")]
    pub should_maximize: Option<bool>,
    #[prost(int32, optional, tag = "10")]
    pub position_x: Option<i32>,
    #[prost(int32, optional, tag = "11")]
    pub position_y: Option<i32>,
    #[prost(int32, optional, tag = "12")]
    pub position_w: Option<i32>,
    #[prost(int32, optional, tag = "13")]
    pub position_h: Option<i32>,
    #[prost(bool, optional, tag = "14")]
    pub remove_menus: Option<bool>,
    #[prost(bool, optional, tag = "15")]
    pub top_most: Option<bool>,
    #[prost(bool, optional, tag = "16")]
    pub hide_windows_taskbar: Option<bool>,
    #[prost(bool, optional, tag = "17")]
    pub hide_mouse_cursor: Option<bool>,
    #[prost(bool, optional, tag = "18")]
    pub delay_borderless: Option<bool>,
    #[prost(bool, optional, tag = "19")]
    pub mute_in_background: Option<bool>,
}

/// Domain model for a favorite entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Favorite {
    pub fav_type: FavoriteType,
    pub size: FavoriteSize,
    pub search_text: String,
    pub fav_screen: Option<PRectangle>,
    pub offset_l: i32,
    pub offset_t: i32,
    pub offset_r: i32,
    pub offset_b: i32,
    pub should_maximize: bool,
    pub position_x: i32,
    pub position_y: i32,
    pub position_w: i32,
    pub position_h: i32,
    pub remove_menus: bool,
    pub top_most: bool,
    pub hide_windows_taskbar: bool,
    pub hide_mouse_cursor: bool,
    pub delay_borderless: bool,
    pub mute_in_background: bool,
    // Runtime-only tracking fields (not persisted in config.bin)
    pub is_running: bool,
    pub running_pid: u32,
}

impl Default for Favorite {
    fn default() -> Self {
        Self {
            fav_type: FavoriteType::Process,
            size: FavoriteSize::FullScreen,
            search_text: String::new(),
            fav_screen: None,
            offset_l: 0,
            offset_t: 0,
            offset_r: 0,
            offset_b: 0,
            should_maximize: true,
            position_x: 0,
            position_y: 0,
            position_w: 0,
            position_h: 0,
            remove_menus: false,
            top_most: false,
            hide_windows_taskbar: false,
            hide_mouse_cursor: false,
            delay_borderless: false,
            mute_in_background: false,
            is_running: false,
            running_pid: 0,
        }
    }
}

impl Favorite {
    pub fn from_process_name(name: impl Into<String>) -> Self {
        Self {
            fav_type: FavoriteType::Process,
            search_text: name.into(),
            ..Self::default()
        }
    }

    pub fn from_window_title(title: impl Into<String>) -> Self {
        Self {
            fav_type: FavoriteType::Title,
            search_text: title.into(),
            ..Self::default()
        }
    }

    pub fn from_regex(pattern: impl Into<String>) -> Self {
        Self {
            fav_type: FavoriteType::Regex,
            search_text: pattern.into(),
            ..Self::default()
        }
    }

    pub fn from_window(pd: Option<&ProcessDetails>) -> Self {
        Self {
            search_text: pd.map(|p| p.binary_name.clone()).unwrap_or_default(),
            ..Self::default()
        }
    }

    /// Matches a ProcessDetails using Process name, exact WindowTitle, or Regex on WindowTitle.
    pub fn matches(&self, pd: &ProcessDetails) -> bool {
        match self.fav_type {
            FavoriteType::Process => pd.binary_name == self.search_text,
            FavoriteType::Title => pd.window_title == self.search_text,
            FavoriteType::Regex => Regex::new(&self.search_text)
                .map(|re| re.is_match(&pd.window_title))
                .unwrap_or(false),
        }
    }

    /// Formats a concise human-readable summary string for this favorite.
    pub fn display_string(&self) -> String {
        let max = if self.should_maximize { "[Max]" } else { "" };
        let muted = if self.mute_in_background { "[Muted]" } else { "" };
        let mode = if self.size == FavoriteSize::NoChange {
            "[NoSize]"
        } else {
            ""
        };
        let top = if self.top_most { "[Top]" } else { "" };
        let menus = if self.remove_menus { "[NoMenu]" } else { "" };
        let taskbar = if self.hide_windows_taskbar {
            "[NoTaskbar]"
        } else {
            ""
        };
        let mouse = if self.hide_mouse_cursor {
            "[NoMouse]"
        } else {
            ""
        };
        let delay = if self.delay_borderless { "[Delay]" } else { "" };

        let offset = if self.offset_l != 0
            || self.offset_r != 0
            || self.offset_t != 0
            || self.offset_b != 0
        {
            format!(
                "[{}L,{}R,{}T,{}B]",
                self.offset_l, self.offset_r, self.offset_t, self.offset_b
            )
        } else {
            String::new()
        };

        let position = if self.position_x != 0
            || self.position_y != 0
            || self.position_w != 0
            || self.position_h != 0
        {
            format!(
                "[{}x{}-{}x{}]",
                self.position_x,
                self.position_y,
                self.position_x + self.position_w,
                self.position_y + self.position_h
            )
        } else {
            String::new()
        };

        format!(
            "{} [{}] {}{}{}{}{}{}{}{}{}{}",
            self.search_text,
            self.fav_type.label(),
            max,
            muted,
            mode,
            top,
            menus,
            taskbar,
            mouse,
            delay,
            offset,
            position
        )
    }

    fn to_proto(&self) -> FavoriteProto {
        FavoriteProto {
            fav_type: (self.fav_type != FavoriteType::Process).then_some(self.fav_type as i32),
            size: (self.size != FavoriteSize::FullScreen).then_some(self.size as i32),
            search_text: (!self.search_text.is_empty()).then(|| self.search_text.clone()),
            fav_screen: self.fav_screen.filter(|r| !r.is_zero()),
            offset_l: (self.offset_l != 0).then_some(self.offset_l),
            offset_t: (self.offset_t != 0).then_some(self.offset_t),
            offset_r: (self.offset_r != 0).then_some(self.offset_r),
            offset_b: (self.offset_b != 0).then_some(self.offset_b),
            should_maximize: (!self.should_maximize).then_some(false),
            position_x: (self.position_x != 0).then_some(self.position_x),
            position_y: (self.position_y != 0).then_some(self.position_y),
            position_w: (self.position_w != 0).then_some(self.position_w),
            position_h: (self.position_h != 0).then_some(self.position_h),
            remove_menus: self.remove_menus.then_some(true),
            top_most: self.top_most.then_some(true),
            hide_windows_taskbar: self.hide_windows_taskbar.then_some(true),
            hide_mouse_cursor: self.hide_mouse_cursor.then_some(true),
            delay_borderless: self.delay_borderless.then_some(true),
            mute_in_background: self.mute_in_background.then_some(true),
        }
    }

    fn from_proto(p: FavoriteProto) -> Self {
        Self {
            fav_type: FavoriteType::from(p.fav_type.unwrap_or(0)),
            size: FavoriteSize::from(p.size.unwrap_or(0)),
            search_text: p.search_text.unwrap_or_default(),
            fav_screen: p.fav_screen.filter(|r| !r.is_zero()),
            offset_l: p.offset_l.unwrap_or(0),
            offset_t: p.offset_t.unwrap_or(0),
            offset_r: p.offset_r.unwrap_or(0),
            offset_b: p.offset_b.unwrap_or(0),
            should_maximize: p.should_maximize.unwrap_or(true),
            position_x: p.position_x.unwrap_or(0),
            position_y: p.position_y.unwrap_or(0),
            position_w: p.position_w.unwrap_or(0),
            position_h: p.position_h.unwrap_or(0),
            remove_menus: p.remove_menus.unwrap_or(false),
            top_most: p.top_most.unwrap_or(false),
            hide_windows_taskbar: p.hide_windows_taskbar.unwrap_or(false),
            hide_mouse_cursor: p.hide_mouse_cursor.unwrap_or(false),
            delay_borderless: p.delay_borderless.unwrap_or(false),
            mute_in_background: p.mute_in_background.unwrap_or(false),
            is_running: false,
            running_pid: 0,
        }
    }
}

/// Protobuf-serializable hidden process entry.
#[derive(Clone, PartialEq, Eq, Message)]
pub struct HiddenProcess {
    #[prost(string, tag = "1")]
    pub name: String,
}

impl HiddenProcess {
    /// Built-in list of system and utility processes hidden by default.
    pub const ALWAYS_HIDDEN_PROCESSES: &'static [&'static str] = &[
        // Skip self
        "borderless-rs",
        "borderlessrs",
        // Skip Windows core system processes
        "csrss",
        "smss",
        "lsass",
        "wininit",
        "svchost",
        "services",
        "winlogon",
        "dwm",
        "explorer",
        "taskmgr",
        "mmc",
        "rundll32",
        "vcredist_x86",
        "vcredist_x64",
        "msiexec",
        // Skip common video streaming software
        "xsplit",
        // Skip common web browsers
        "iexplore",
        "firefox",
        "chrome",
        "safari",
        // Skip launchers/misc.
        "iw4 console",
        "steam",
        "origin",
        "uplay",
    ];
}

#[derive(Clone, PartialEq, Message)]
pub struct AppSettingsProto {
    #[prost(bool, optional, tag = "1")]
    pub slow_window_detection: Option<bool>,
    #[prost(bool, optional, tag = "2")]
    pub view_all_process_details: Option<bool>,
    #[prost(bool, optional, tag = "3")]
    pub run_on_startup: Option<bool>,
    #[prost(bool, optional, tag = "4")]
    pub use_global_hotkey: Option<bool>,
    #[prost(bool, optional, tag = "5")]
    pub use_mouse_lock_hotkey: Option<bool>,
    #[prost(bool, optional, tag = "6")]
    pub use_mouse_hide_hotkey: Option<bool>,
    #[prost(bool, optional, tag = "7")]
    pub start_minimized: Option<bool>,
    #[prost(bool, optional, tag = "8")]
    pub hide_balloon_tips: Option<bool>,
    #[prost(bool, optional, tag = "9")]
    pub close_to_tray: Option<bool>,
    #[prost(bool, optional, tag = "10")]
    pub check_for_updates: Option<bool>,
    #[prost(bool, optional, tag = "11")]
    pub disable_steam_integration: Option<bool>,
    #[prost(string, optional, tag = "12")]
    pub default_culture: Option<String>,
    #[prost(bool, optional, tag = "13")]
    pub show_ad_on_start: Option<bool>,
}

/// Persistent application settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppSettings {
    pub slow_window_detection: bool,
    pub view_all_process_details: bool,
    pub run_on_startup: bool,
    pub use_global_hotkey: bool,
    pub use_mouse_lock_hotkey: bool,
    pub use_mouse_hide_hotkey: bool,
    pub start_minimized: bool,
    pub hide_balloon_tips: bool,
    pub close_to_tray: bool,
    pub check_for_updates: bool,
    pub disable_steam_integration: bool,
    pub default_culture: String,
    pub show_ad_on_start: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            slow_window_detection: false,
            view_all_process_details: false,
            run_on_startup: false,
            use_global_hotkey: false,
            use_mouse_lock_hotkey: false,
            use_mouse_hide_hotkey: false,
            start_minimized: false,
            hide_balloon_tips: false,
            close_to_tray: false,
            check_for_updates: true,
            disable_steam_integration: false,
            default_culture: "en-US".to_string(),
            show_ad_on_start: true,
        }
    }
}

impl AppSettings {
    fn to_proto(&self) -> AppSettingsProto {
        AppSettingsProto {
            slow_window_detection: self.slow_window_detection.then_some(true),
            view_all_process_details: self.view_all_process_details.then_some(true),
            run_on_startup: self.run_on_startup.then_some(true),
            use_global_hotkey: self.use_global_hotkey.then_some(true),
            use_mouse_lock_hotkey: self.use_mouse_lock_hotkey.then_some(true),
            use_mouse_hide_hotkey: self.use_mouse_hide_hotkey.then_some(true),
            start_minimized: self.start_minimized.then_some(true),
            hide_balloon_tips: self.hide_balloon_tips.then_some(true),
            close_to_tray: self.close_to_tray.then_some(true),
            check_for_updates: (!self.check_for_updates).then_some(false),
            disable_steam_integration: self.disable_steam_integration.then_some(true),
            default_culture: (self.default_culture != "en-US")
                .then(|| self.default_culture.clone()),
            show_ad_on_start: (!self.show_ad_on_start).then_some(false),
        }
    }

    fn from_proto(p: AppSettingsProto) -> Self {
        Self {
            slow_window_detection: p.slow_window_detection.unwrap_or(false),
            view_all_process_details: p.view_all_process_details.unwrap_or(false),
            run_on_startup: p.run_on_startup.unwrap_or(false),
            use_global_hotkey: p.use_global_hotkey.unwrap_or(false),
            use_mouse_lock_hotkey: p.use_mouse_lock_hotkey.unwrap_or(false),
            use_mouse_hide_hotkey: p.use_mouse_hide_hotkey.unwrap_or(false),
            start_minimized: p.start_minimized.unwrap_or(false),
            hide_balloon_tips: p.hide_balloon_tips.unwrap_or(false),
            close_to_tray: p.close_to_tray.unwrap_or(false),
            check_for_updates: p.check_for_updates.unwrap_or(true),
            disable_steam_integration: p.disable_steam_integration.unwrap_or(false),
            default_culture: p.default_culture.unwrap_or_else(|| "en-US".to_string()),
            show_ad_on_start: p.show_ad_on_start.unwrap_or(true),
        }
    }
}

#[derive(Clone, PartialEq, Message)]
struct ConfigProto {
    #[prost(message, repeated, tag = "1")]
    pub favorites: Vec<FavoriteProto>,
    #[prost(message, repeated, tag = "2")]
    pub hidden_processes: Vec<HiddenProcess>,
    #[prost(message, optional, tag = "3")]
    pub app_settings: Option<AppSettingsProto>,
}

/// Root application configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    pub favorites: Vec<Favorite>,
    pub hidden_processes: Vec<HiddenProcess>,
    pub app_settings: AppSettings,
}

impl Config {
    pub fn encode_bytes(&self) -> Vec<u8> {
        let proto = ConfigProto {
            favorites: self.favorites.iter().map(Favorite::to_proto).collect(),
            hidden_processes: self.hidden_processes.clone(),
            app_settings: Some(self.app_settings.to_proto()),
        };
        proto.encode_to_vec()
    }

    pub fn decode_bytes(bytes: &[u8]) -> Result<Self, prost::DecodeError> {
        let proto = ConfigProto::decode(bytes)?;
        Ok(Self {
            favorites: proto
                .favorites
                .into_iter()
                .map(Favorite::from_proto)
                .collect(),
            hidden_processes: proto.hidden_processes,
            app_settings: proto
                .app_settings
                .map(AppSettings::from_proto)
                .unwrap_or_default(),
        })
    }

    pub fn load_from_path(path: &Path) -> Self {
        if !path.exists() {
            let cfg = Self::default();
            let _ = cfg.save_to_path(path);
            return cfg;
        }
        match fs::read(path).ok().and_then(|b| Self::decode_bytes(&b).ok()) {
            Some(cfg) => cfg,
            None => {
                let _ = fs::remove_file(path);
                let cfg = Self::default();
                let _ = cfg.save_to_path(path);
                cfg
            }
        }
    }

    pub fn save_to_path(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("bin.tmp");
        fs::write(&tmp, self.encode_bytes())?;
        if let Err(_) = fs::rename(&tmp, path) {
            fs::write(path, self.encode_bytes())?;
            let _ = fs::remove_file(&tmp);
        }
        Ok(())
    }

    pub fn load() -> Self {
        Self::load_from_path(&AppEnvironment::config_path())
    }

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to_path(&AppEnvironment::config_path())
    }

    pub fn can_add_favorite(&self, search_text: &str) -> bool {
        !self.favorites.iter().any(|f| f.search_text == search_text)
    }

    pub fn add_favorite(&mut self, fav: Favorite) -> bool {
        if self.can_add_favorite(&fav.search_text) {
            self.favorites.push(fav);
            true
        } else {
            false
        }
    }

    pub fn remove_favorite(&mut self, search_text: &str) -> bool {
        let before = self.favorites.len();
        self.favorites.retain(|f| f.search_text != search_text);
        self.favorites.len() != before
    }

    pub fn exclude_process(&mut self, process_name: &str) -> bool {
        let trimmed = process_name.trim().to_lowercase();
        if trimmed.is_empty() || self.is_hidden(&trimmed) {
            return false;
        }
        self.hidden_processes.push(HiddenProcess { name: trimmed });
        true
    }

    pub fn reset_hidden_processes(&mut self) {
        self.hidden_processes.clear();
    }

    pub fn is_hidden(&self, process_name: &str) -> bool {
        let lower = process_name.trim().to_lowercase();
        HiddenProcess::ALWAYS_HIDDEN_PROCESSES
            .iter()
            .any(|&h| h == lower)
            || self
                .hidden_processes
                .iter()
                .any(|h| h.name.eq_ignore_ascii_case(&lower))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protobuf_roundtrip_preserves_defaults_and_fields() {
        let mut cfg = Config::default();
        cfg.app_settings.use_global_hotkey = true;
        cfg.app_settings.close_to_tray = true;
        cfg.app_settings.check_for_updates = false;
        cfg.app_settings.default_culture = "de-DE".to_string();

        let mut fav = Favorite::from_window_title("Elden Ring");
        fav.should_maximize = false;
        fav.offset_l = 4;
        fav.offset_r = -4;
        fav.offset_t = 2;
        fav.offset_b = -2;
        fav.top_most = true;
        fav.mute_in_background = true;
        fav.delay_borderless = true;
        fav.fav_screen = Some(PRectangle {
            x: 1920,
            y: 0,
            width: 2560,
            height: 1440,
        });
        cfg.add_favorite(fav.clone());
        cfg.exclude_process("Discord");

        let bytes = cfg.encode_bytes();
        let decoded = Config::decode_bytes(&bytes).expect("decode failed");
        assert_eq!(cfg, decoded);
        assert!(decoded.is_hidden("discord"));
        assert!(decoded.is_hidden("explorer"));
        assert!(!decoded.is_hidden("eldenring"));
    }

    #[test]
    fn default_omitted_proto_fields_use_expected_defaults() {
        // Empty protobuf buffer must decode with ShouldMaximize = true, CheckForUpdates = true, DefaultCulture = "en-US".
        let decoded = Config::decode_bytes(&[]).expect("empty decode");
        assert!(decoded.app_settings.check_for_updates);
        assert!(decoded.app_settings.show_ad_on_start);
        assert_eq!(decoded.app_settings.default_culture, "en-US");

        // A Favorite with only search_text set (tag 3) must default to should_maximize=true
        let fp = FavoriteProto {
            search_text: Some("game".into()),
            ..Default::default()
        };
        let f = Favorite::from_proto(fp);
        assert!(f.should_maximize);
        assert_eq!(f.fav_type, FavoriteType::Process);
        assert_eq!(f.size, FavoriteSize::FullScreen);
    }

    #[test]
    fn favorite_display_string_formats_flags_and_bounds() {
        let mut fav = Favorite::from_process_name("skyrim");
        fav.mute_in_background = true;
        fav.top_most = true;
        fav.offset_l = 10;
        fav.position_x = 100;
        fav.position_y = 200;
        fav.position_w = 1280;
        fav.position_h = 720;
        assert_eq!(
            fav.display_string(),
            "skyrim [Process] [Max][Muted][Top][10L,0R,0T,0B][100x200-1380x920]"
        );
    }

    #[test]
    fn favorite_matches_process_title_and_regex() {
        let pd = ProcessDetails {
            hwnd: 0x1234,
            pid: 42,
            binary_name: "MyGame".into(),
            window_title: "My Game v1.42 (DX12)".into(),
            manageable: true,
            ..Default::default()
        };
        assert!(Favorite::from_process_name("MyGame").matches(&pd));
        assert!(!Favorite::from_process_name("Other").matches(&pd));
        assert!(Favorite::from_window_title("My Game v1.42 (DX12)").matches(&pd));
        assert!(Favorite::from_regex(r"^My Game v\d+\.\d+").matches(&pd));
        assert!(!Favorite::from_regex(r"[invalid(").matches(&pd));
    }

    #[test]
    fn rect_union_computes_supersize_bounds() {
        let left = Rect::new(-1920, 0, 1920, 1080);
        let main = Rect::new(0, 0, 2560, 1440);
        let super_size = main.union_with(left);
        assert_eq!(super_size, Rect::new(-1920, 0, 4480, 1440));
    }
}
