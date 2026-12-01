use clap::{Parser, Subcommand};

/// Command-line startup options and optional headless CLI utilities for BorderlessRS.
#[derive(Debug, Clone, Parser)]
#[command(
    name = "borderless-rs",
    version = env!("CARGO_PKG_VERSION"),
    about = "BorderlessRS — Play your favorite games in a borderless window"
)]
pub struct StartupOptions {
    /// Starts the application in a minimized state.
    #[arg(short = 'm', long = "minimize", default_value_t = false)]
    pub minimize: bool,

    /// Starts the application silently (suppresses tray notifications).
    #[arg(short = 's', long = "silent", default_value_t = false)]
    pub silent: bool,

    /// Optional headless CLI action; omit to launch the desktop GUI.
    #[command(subcommand)]
    pub command: Option<CliCommand>,
}

#[derive(Debug, Clone, Subcommand)]
pub enum CliCommand {
    /// List visible manageable windows.
    List {
        /// Show hex standard/extended Win32 styles and PIDs.
        #[arg(short = 'v', long = "verbose")]
        verbose: bool,
    },
    /// List connected display monitors and SuperSize bounds.
    Monitors,
    /// Make the first window matching process name or title borderless.
    Borderless {
        /// Process binary name or substring of window title.
        query: String,
    },
    /// Toggle Windows taskbar visibility.
    ToggleTaskbar,
}
