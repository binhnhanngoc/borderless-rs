use std::path::PathBuf;
use std::process::Command;

/// Environment paths for BorderlessRS.
pub struct AppEnvironment;

impl AppEnvironment {
    pub const PRODUCT_NAME: &'static str = "BorderlessRS";

    pub fn exe_path() -> PathBuf {
        std::env::current_exe().unwrap_or_else(|_| PathBuf::from("borderless-rs.exe"))
    }

    /// Returns `%APPDATA%\BorderlessRS` with fallback chain.
    pub fn data_path() -> PathBuf {
        if let Some(app_data) = dirs::config_dir() {
            return app_data.join(Self::PRODUCT_NAME);
        }
        if let Some(exe_dir) = Self::exe_path().parent() {
            return exe_dir.to_path_buf();
        }
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }

    pub fn config_path() -> PathBuf {
        Self::data_path().join("config.bin")
    }

    pub fn extras_path() -> PathBuf {
        Self::data_path().join("ui_extras.json")
    }

    pub fn languages_path() -> PathBuf {
        Self::data_path().join("Languages")
    }

    pub fn logs_path() -> PathBuf {
        Self::data_path().join("Logs")
    }

    pub fn ensure_data_dir() -> std::io::Result<PathBuf> {
        let dir = Self::data_path();
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    pub fn open_data_folder() {
        let dir = Self::data_path();
        let _ = std::fs::create_dir_all(&dir);
        let dir_str = dir.to_string_lossy();
        #[cfg(windows)]
        {
            let _ = Command::new("explorer.exe")
                .arg(format!("/e,\"{dir_str}\",\"{dir_str}\""))
                .spawn();
        }
        #[cfg(not(windows))]
        {
            let _ = dir_str;
        }
    }

    pub fn open_url(url: &str) {
        let url = if url.starts_with("http://") || url.starts_with("https://") {
            url.to_string()
        } else {
            format!("https://{url}")
        };
        #[cfg(windows)]
        {
            let _ = Command::new("cmd")
                .args(["/C", "start", "", &url])
                .spawn();
        }
        #[cfg(not(windows))]
        {
            let _ = url;
        }
    }
}
