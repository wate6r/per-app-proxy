![Rust](https://img.shields.io/badge/Rust-stable-orange)
![Windows](https://img.shields.io/badge/Platform-Windows-blue)
![License](https://img.shields.io/badge/License-MIT-green)
![Release](https://img.shields.io/github/v/release/wate6r/per-app-proxy)

# Per-App Proxy

Automatic per-process proxy routing for Windows. Matches running applications
to proxy or direct rules and pushes `PROCESS-NAME` rules to a Mihomo-compatible
Clash core in real time.

---

## Features

- **Process Discovery** -- Enumerates all running Windows processes via
  `CreateToolhelp32Snapshot`
- **Built-in App Database** -- Classifies 15+ common applications (Cursor,
  ChatGPT, VS Code, WeChat, QQ, Chrome, Edge, ...)
- **User Rule Override** -- Configure `proxy_apps` and `direct_apps` in
  `config.json` for per-app control
- **Automatic Rule Push** -- Builds `PROCESS-NAME` rules and applies them to
  the connected Clash core via External Controller REST API
- **Config Backup and Crash Recovery** -- `original`, `working`, and
  `pre_update` backups with SHA-256 integrity verification
- **Config Safety Guard** -- Refuses to apply rules when the count drops
  suspiciously (over 50% reduction when over 100 existing rules)

---

## Architecture

```
main.rs (CLI entry)
  |
  +-- bootstrap      Crash recovery + initial backup
  +-- orchestrator    Polling loop: snapshot -> classify -> push
        |
        +-- process_monitor   CreateToolhelp32Snapshot
        +-- classifier        User rules > AppDatabase > Default
        +-- rule_builder      PROCESS-NAME rule generation
        +-- config_modifier   serde_json::Value-based JSON manipulation
        +-- config_applier    fetch -> backup -> build -> apply -> verify
              |
              +-- http_client    ureq-based synchronous REST client
              +-- restore        BackupMetadata, recovery, atomic writes
```

All business logic lives in the library crate (`src/lib.rs`). `main.rs` is
responsible only for CLI argument parsing and wiring.

---

## System Requirements

| Component | Requirement |
|-----------|-------------|
| OS | Windows 10 / Windows 11 |
| Rust | 1.70+ (edition 2021) |
| Clash Core | **Mihomo-compatible** (Mihomo, Clash Meta, Clash Verge Rev, Clash Nyanpasu) |
| Clash API | External Controller enabled, accessible via HTTP |

> **Important:** This tool requires `PROCESS-NAME` rule support, which is a
> Mihomo / Clash Meta extension. Clash Premium (closed-source kernel) does
> **not** support this rule type and will not work with this tool.

---

## Installation

### From Source

```bash
git clone https://github.com/wate6r/per-app-proxy.git
cd per-app-proxy
cargo build --release
```

The binary will be at `target/release/per-app-proxy.exe`.

### First Run

On first run, the program auto-discovers your Clash for Windows configuration
(external-controller URL and secret) from `%USERPROFILE%\.config\clash\config.yaml`.

It creates a configuration directory at `%APPDATA%\PerAppProxy\` with:

```
PerAppProxy/
  config.json          Application configuration
  backup/
    original.backup    First Clash config snapshot (never overwritten)
    original.meta.json SHA-256 metadata for original
    working.backup     Latest successfully-applied config
    working.meta.json  SHA-256 metadata for working
    pre_update.backup  Pre-push snapshot (for crash recovery)
    pre_update.meta.json
  state/
    running.json       Indicates process is alive (removed on clean exit)
```

---

## Usage

```bash
# Start background orchestrator (polls every 2 seconds)
per-app-proxy --serve

# Restore original Clash configuration
per-app-proxy --restore

# Classify a specific process
per-app-proxy --classify Cursor.exe

# List all running processes
per-app-proxy --processes
```

---

## Configuration

Edit `%APPDATA%\PerAppProxy\config.json`:

```json
{
  "version": 1,
  "clash_api_url": "http://127.0.0.1:9090",
  "clash_api_secret": null,
  "log_level": "info",
  "proxy_apps": ["Cursor.exe"],
  "direct_apps": ["WeChat.exe"]
}
```

| Field | Description |
|-------|-------------|
| `clash_api_url` | External Controller address (scheme + host + port) |
| `clash_api_secret` | API secret (null if none) |
| `proxy_apps` | Processes that always use proxy |
| `direct_apps` | Processes that always use direct connection |

User rules in `proxy_apps` / `direct_apps` always take priority over the
built-in app database.

---

## Known Limitations (v0.1.0)

- **Windows only** -- Uses Win32 APIs for process enumeration
- **Mihomo only** -- Requires `PROCESS-NAME` rule support
- **No GUI** -- CLI-only; GUI planned for a future milestone
- **Exact process name matching only** -- No wildcards, no path matching
- **No domain-based routing** -- Entire process goes through one route
- **Sync HTTP client** -- ureq-based; async planned for future
- **Polling-based** -- 2-second fixed interval; no event-driven detection

---

## Roadmap

| Milestone | Scope |
|-----------|-------|
| v0.1.0 | Core: process detection, classification, auto rule push, crash recovery |
| v0.2.0 | GUI (Tauri), system tray, log window |
| v0.3.0 | Browser domain routing, rule import/export |
| v0.4.0 | Linux/macOS support, async HTTP, event-driven detection |

---

## License

MIT