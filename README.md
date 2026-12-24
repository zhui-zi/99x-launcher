# 99x launcher

A lightweight, native **Rust + GPUI Kit** desktop community server launcher for **Counter-Strike 2 (CS2)** built on Zed's GPU-accelerated GPUI engine and `gpui-component`, supporting **EXG**, **ZED**, **FYS**, and custom servers.

## Features

- **Native GPUI Kit Desktop UI**: Built with `gpui-kit` (`gpui` + `gpui-base` + `gpui-component` + bundled Lucide SVG icons), featuring DirectWrite subpixel CJK typography, native frameless `TitleBar`, spring-animated segmented `TabBar`, split-pane server browser with native `Switch` and `Progress` components, docked right A2S server inspector, native `StatusBar`, and automatic Windows light/dark themes.
- **Multi-Community Server Browser**: Instant switching between **EXG**, **ZED**, and **FYS** communities with startup prefetching, per-community caching, search, collapsible mode groups, sorting, card/table views, favorites, and custom servers via async UDP `A2S_INFO` / `A2S_PLAYERS`.
- **Multi-Server Auto-Join with GSI Verification**: Concurrent A2S polling across multiple servers, in-memory synthesized D5-A5-D6 chime audio via Win32 `PlaySoundW`, native Windows Toast notifications, Steam launch, GSI-backed join confirmation, reserved-slot warnings, and automatic resume on failed joins.
- **Map Change Monitor**: Per-server and keyword-based (English/Chinese) map change tracking with desktop notifications and chime alerts.
- **Modular CS2 CFG Studio**: Direct `autoexec.cfg` / `.cfg` management with first-time `.bak` backup, 246 EXG/FYS/common presets, custom kaomoji chat bind builder, `cs2_user_keys_0_slot0.vcfg` conflict detection, and live multiline `Textarea` editing.
- **Workshop Map Cleaner**: Scans Steam Workshop (`730`) and `game/csgo/maps`, resolves Workshop titles via Steam Web API in batches, and safely moves selected maps to the Windows Recycle Bin.
- **Analytics & System Tray**: Local CS2 GSI HTTP server (`127.0.0.1:49970`) for live map/round/playtime tracking, interactive GPUI Kit `AreaChart` for EXG 24h online trends, single-instance mutex, and system tray background operation.
- **Seamless Config Migration**: Reads and writes `%APPDATA%\99x-launcher\99x-launcher-data.json` using the same JSON schema as v1.x.

## Tech Stack

- **Rust** (Edition 2024) + `gpui-kit` (`1.0.0`: GPUI D3D11 + DirectWrite + `gpui-component` + `gpui-kit-assets`)
- **Tokio** async runtime (UDP A2S queries, local GSI HTTP server, concurrent auto-join)
- **reqwest** (`native-tls` / Windows SChannel), `tray-icon`, `tauri-winrt-notification`, `rfd`, `trash`, `windows-sys`

## Build from Source

```powershell
cargo run                # Development run
cargo test               # Run unit tests
cargo build --release    # Build standalone target/release/99x-launcher.exe
```

## License

Licensed under the [MIT License](LICENSE).
