# BorderlessRS

> **Play your favorite games and desktop apps in true borderless fullscreen — a fast, native Windows utility written in Rust.**

![Version](https://img.shields.io/badge/version-1.0.0-06b6d4)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078d4)
![Rust](https://img.shields.io/badge/built%20with-Rust%20%2B%20egui-f97316)
![License](https://img.shields.io/badge/license-GPL--2.0--or--later-10b981)

BorderlessRS removes window borders, title bars, and frames from running games and applications, stretches or positions them cleanly across single or multi-monitor setups, and automates per-game profiles in the background with a modern native desktop UI (`egui`/`eframe` + direct Win32 APIs).

![BorderlessRS Running Applications](docs/screenshots/running-apps.png)

---

## Screenshots

| **Running Applications** | **Favorites & Rule Inspector** |
| :---: | :---: |
| ![Running Applications](docs/screenshots/running-apps.png) | ![Favorites & Rule Inspector](docs/screenshots/favorites.png) |
| Live window list with app icons, filter chips, one-click Borderless/Restore, and quick rule creation. | Split-pane rule manager with Process/Title/RegEx matching, live regex tester, geometry, and per-app options. |

| **Display Topology & Presets** | **Settings & Utilities** |
| :---: | :---: |
| ![Display Topology & Presets](docs/screenshots/displays.png) | ![Settings & Utilities](docs/screenshots/settings.png) |
| Visual multi-monitor layout map, SuperSize! multi-display spanning, and quick resolution presets. | Dark/Light themes, 5 accent presets, 12 languages, global hotkeys, startup/tray options, and system tools. |

---

## Key Features

### Window Conversion & Restoration
- **Instant Borderless Conversion**: Strips standard window chrome (`WS_CAPTION`, `WS_THICKFRAME`, `WS_SYSMENU`, `WS_MAXIMIZEBOX`, `WS_MINIMIZEBOX`) and extended frame styles (`WS_EX_DLGMODALFRAME`, `WS_EX_COMPOSITED`, `WS_EX_WINDOWEDGE`, `WS_EX_CLIENTEDGE`, `WS_EX_LAYERED`, `WS_EX_STATICEDGE`, `WS_EX_TOOLWINDOW`, `WS_EX_APPWINDOW`).
- **One-Click Restoration**: Saves each window's original Win32 style flags and rectangle before modification so you can restore the original framed window at any time.
- **Engine-Aware Delayed Stripping**: Automatically detects Unreal Engine (`unreal`) and GameMaker (`YYGameMakerYY`) windows and strips `WS_OVERLAPPEDWINDOW` cleanly after initialization.
- **Full Process & Style Details**: Optional inspection mode displaying PIDs, window handles, and raw hex `GWL_STYLE` / `GWL_EXSTYLE` bitmasks.

### Automatic Favorites & Rule Inspector
- **Flexible Matching**: Match windows automatically by **Process Name** (without `.exe`), exact **Window Title**, or **Regular Expression** (`regex`), complete with a **live regex tester** against currently running windows.
- **Per-Rule Enable, Pause & Pin**: Toggle individual favorites on/off without deleting them, pin high-priority rules to the top, or pause the background `Auto-Favorites` watcher from the sidebar.
- **Geometry & Sizing Modes**:
  - **Full Screen**: Auto-maximize or stretch to monitor bounds with per-edge pixel adjustments (`L / R / T / B`).
  - **Custom Size**: Specify exact `X / Y / W / H` coordinates manually or draw a target region interactively using the **Desktop Area Selector** overlay.
  - **No Size Change**: Strip borders in place without altering window dimensions.
- **Per-App Behavior Toggles**:
  - **Always On Top** (`HWND_TOPMOST`), **Remove Menus**, and **Delay Borderless** (10s delay).
  - **Hide Mouse Cursor** and **Hide Windows Taskbar** while active.
  - **Mute In Background**: Automatically mutes the game's audio session via Windows Core Audio COM (`IAudioSessionControl` / `ISimpleAudioVolume`) whenever it loses foreground focus (`SetWinEventHook(EVENT_SYSTEM_FOREGROUND)`), and unmutes when refocused.
- **JSON Import & Export**: Back up or share favorite profiles as human-readable JSON bundles (`merge` or `replace` modes).

### Multi-Monitor Topology & Quick Presets
- **Interactive Display Map**: Visualizes connected monitors with relative positioning, resolutions, work areas, and primary display indicators.
- **SuperSize! Multi-Monitor Spanning**: Stretch a borderless window across the combined bounding box of all connected displays.
- **Quick Resolution Presets**: Apply centered `1920×1080 (1080p)`, `2560×1440 (1440p)`, `2560×1080 (21:9)`, `3440×1440 (21:9)`, `1280×720 (720p)`, `Centered 85%`, `Left Half`, or `Right Half` layouts (filtered automatically to fit the selected monitor).

### Customization, Localization & System Integration
- **Modern Theming**: **Dark** and **Light** modes with 5 accent presets (**Cyan**, **Violet**, **Emerald**, **Amber**, **Rose**) and optional floating toast notifications.
- **Activity Log**: Live, filterable ring buffer (up to 250 events) tracking borderless conversions, restores, hotkeys, favorite changes, and system alerts.
- **12 Embedded Languages**: Built-in packs for `de-DE`, `en-US`, `es-419`, `fr-FR`, `it-IT`, `ja-JP`, `ko-KR`, `pl-PL`, `ru-RU`, `sl-SI`, `zh-CN`, and `zh-TW`, plus support for custom `.lang` files or a `Languages.zip` placed alongside the executable.
- **System Tray & AutoStart**: Minimize-to-tray, close-to-tray, `--minimize` / `--silent` startup flags, Windows Task Scheduler registration (`BorderlessRS` logon task with 10s delay), `[ADMIN]` indicator when elevated, and an exit safety guard preventing accidental exit while the Windows taskbar is hidden.

---

## Global Hotkeys

Global hotkeys run on a dedicated Win32 message thread (`RegisterHotKey`) and can each be enabled/disabled independently in **Settings**:

| Hotkey | Action |
| :--- | :--- |
| `Win + F6` | Toggle borderless mode on the active foreground window |
| `Scroll Lock` | Lock or unlock the mouse cursor to the active window's client area |
| `Win + Scroll Lock` | Toggle global mouse cursor visibility |

---

## CLI Usage & Startup Flags

BorderlessRS supports both desktop GUI startup flags and headless CLI subcommands:

```powershell
# Launch GUI minimized and silent (suppresses tray balloon tips)
borderless-rs.exe --minimize --silent

# List visible manageable windows (-v shows PID and hex Win32 styles)
borderless-rs.exe list
borderless-rs.exe list -v

# List connected monitors, work areas, and combined SuperSize bounds
borderless-rs.exe monitors

# Make the first matching window (by process name or title substring) borderless
borderless-rs.exe borderless notepad

# Toggle Windows taskbar visibility
borderless-rs.exe toggle-taskbar
```

> [!NOTE]
> Release builds embed `assets/app.manifest` (`highestAvailable` UAC execution level) so BorderlessRS can manage elevated game windows without UIPI `Access Denied` errors. Debug builds embed `assets/app.debug.manifest` (`asInvoker`) so local runs, `cargo test`, and non-elevated CLI invocations work without UAC elevation prompts.

---

## Configuration & Data Files

All user data is stored under `%APPDATA%\BorderlessRS\`:

| File / Folder | Format | Purpose |
| :--- | :--- | :--- |
| `config.bin` | Protocol Buffers (`prost`) | Favorites, hidden processes, and `AppSettings` (written atomically) |
| `ui_extras.json` | JSON | Theme mode, accent preset, toast setting, and per-favorite enabled/pinned state |
| `Languages\` | `.lang` text packs | Optional custom localization overrides |
| `Logs\` | Log folder | Application logs directory |

---

## Build, Test & Architecture

### Prerequisites
- Windows 10 or Windows 11 (x86_64)
- [Rust toolchain](https://rustup.rs/) (2021 edition) with MSVC target (`x86_64-pc-windows-msvc`)

### Commands

```powershell
# Run unit & Win32 integration tests
cargo test

# Build debug binary (asInvoker manifest, stdout attached for CLI)
cargo build

# Build optimized release binary (opt-level = "s", LTO, stripped, highestAvailable UAC)
cargo build --release
```

### Project Layout

```text
src/
├── main.rs              # CLI dispatch, HookService/ProcessWatcher startup, eframe launch
├── lib.rs               # Library crate root
├── core/
│   ├── activity.rs      # Activity ring buffer & toast notification state
│   ├── languages.rs     # Embedded & disk .lang localization manager
│   └── watcher.rs       # Background window polling & auto-favorites engine
├── models/
│   ├── config.rs        # Protobuf-backed Config, Favorite, AppSettings & HiddenProcess
│   ├── extras.rs        # Sidecar ui_extras.json & JSON favorites import/export
│   └── process.rs       # ProcessDetails & original window state snapshot
├── system/
│   ├── autostart.rs     # Windows Task Scheduler logon task registration
│   ├── cli.rs           # clap startup options & CLI subcommands
│   └── env.rs           # %APPDATA%\BorderlessRS paths & shell helpers
├── ui/
│   ├── app.rs           # Main BorderlessApp shell, sidebar navigation, modals & tray lifecycle
│   ├── apps_view.rs     # Running Applications view
│   ├── favorites_view.rs# Favorites list & split Inspector Drawer
│   ├── monitors_view.rs # Display topology map & quick resolution presets
│   ├── activity_view.rs # Activity Log view & toast overlay
│   ├── settings_view.rs # Settings & Utilities page
│   ├── theme.rs         # Dark/Light palettes & accent presets
│   ├── tray.rs          # Native Win32 system tray icon & menu
│   ├── icons.rs         # Process icon extraction & egui texture cache
│   └── widgets.rs       # Custom toggles, pills, keycaps, cards & vector icons
└── win32/
    ├── area_selector.rs # Transparent layered desktop drag-selection overlay
    ├── audio.rs         # Windows Core Audio COM per-PID mute/unmute
    ├── enumerate.rs     # Two-pass EnumWindows & hung-safe window title queries
    ├── file_dialog.rs   # Native Win32 Open/Save JSON file dialogs
    ├── hooks.rs         # Dedicated message-only thread for WinEventHook & RegisterHotKey
    ├── icons.rs         # Win32 HICON extraction to RGBA
    ├── manipulation.rs  # Borderless conversion, delayed engine handling & restore
    ├── monitors.rs      # Monitor enumeration & SuperSize bounding rect
    ├── styles.rs        # Win32 style/ex-style bitmask constants & helpers
    ├── system_ui.rs     # Taskbar visibility, cursor visibility & mouse ClipCursor lock
    └── uac.rs           # Process token elevation check
```

---

## License

GPL-2.0-or-later.
