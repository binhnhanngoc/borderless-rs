pub mod config;
pub mod extras;
pub mod process;

pub use config::{AppSettings, Config, Favorite, FavoriteSize, FavoriteType, HiddenProcess, PRectangle, Rect};
pub use extras::{
    export_favorites_json, import_favorites_json, AccentPreset, FavoritesExportBundle,
    ImportSummary, ThemeMode, UiExtras,
};
pub use process::ProcessDetails;
