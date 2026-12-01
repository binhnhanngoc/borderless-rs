# BorderlessRS

A lightweight, native Windows Rust utility for running games and desktop applications in borderless fullscreen windows.

## Features

- **Borderless Window Conversion & Restoration**: Strips standard/extended window chrome (`WS_CAPTION`, `WS_THICKFRAME`, `WS_SYSMENU`, `WS_EX_WINDOWEDGE`, `WS_EX_CLIENTEDGE`, etc.) and saves original styles & geometry for one-click restoration.
- **Automatic Favorites Engine**: Match windows by Process Name, Window Title, or Regular Expression (`regex`), with per-favorite options:
  - Full Screen, No Size Change, or Specific Window Size (manual pixel entry or interactive mouse **Desktop Area Selector** overlay)
  - Auto-Maximize & per-edge pixel bounds adjustments (`L / R / T / B`)
  - Multi-monitor targeting + **SuperSize!** spanning all displays
  - Always On Top, Remove Menus, Delay Borderless (10s), Hide Mouse Cursor, Hide Windows Taskbar, and **Mute In Background** (Windows Core Audio COM + `SetWinEventHook`)
  - Delayed style-stripping support for Unreal Engine & GameMaker (`YYGameMakerYY`) windows
- **Global Hotkeys** (dedicated Win32 message thread):
  - `Win + F6`: Toggle borderless on the active foreground window
  - `Scroll Lock`: Lock/unlock cursor to the foreground window client area
  - `Win + Scroll Lock`: Toggle global mouse cursor visibility
- **Binary Configuration**: Persists favorites and settings to `%APPDATA%\BorderlessRS\config.bin` using Protocol Buffers (with atomic saves).
- **12 Embedded Languages**: `de-DE`, `en-US`, `es-419`, `fr-FR`, `it-IT`, `ja-JP`, `ko-KR`, `pl-PL`, `ru-RU`, `sl-SI`, `zh-CN`, `zh-TW` (plus custom `.lang` / `Languages.zip` overrides).
- **System Tray & AutoStart**: Minimize-to-tray, close-to-tray, `--minimize` / `--silent` flags, UAC `[Administrator]` indicator, and Windows Task Scheduler startup task registration (`BorderlessRS`).
- **Headless CLI Subcommands**:
  - `borderless-rs list [-v]`
  - `borderless-rs monitors`
  - `borderless-rs borderless <query>`
  - `borderless-rs toggle-taskbar`

## Build & Run

```powershell
# Run unit tests
cargo test

# Build optimized Windows release binary
cargo build --release

# Launch GUI
.\target\release\borderless-rs.exe
```

## License

GPL-2.0-or-later.
