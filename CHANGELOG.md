# Changelog

## v0.1.0 (2026-07-21)

### Added

- Per-app process routing via PROCESS-NAME rules
- Windows process detection (CreateToolhelp32Snapshot)
- Three-tier classifier: user rules > built-in database > default
- Built-in app database (15+ applications across AI, Dev, Browser, Domestic categories)
- Automatic rule generation and push to Clash External Controller
- Config backup system (original / working / pre_update) with SHA-256 integrity checks
- Crash recovery with configurable recovery policy (PreUpdateThenOriginal)
- Atomic file writes for all config/backup/state operations
- Config safety guard against suspicious rule count drops
- CfwDiscovery: auto-detect Clash for Windows external-controller and secret
- Centralized PathManager (no hard-coded paths)
- CLI: --serve, --restore, --classify, --processes
- Ctrl+C graceful shutdown with AtomicBool-based handler
- Release profile: LTO, single codegen unit, symbol stripping, size optimization
- 73 integration and unit tests

### Fixed

- Windows crate features pruned to only those actually used
- Config validation uses serde_json::Value tree comparison (not string comparison)
- BackupMetadata SHA-256 verification on every read

### Known Issues

- Requires Mihomo-compatible Clash core (Clash Premium not supported)
- Running state not cleaned on panic/unwind (relies on crash detection)
- Parsing of inline app_db.json categories panics on unknown values (compile-time data)