# Changelog 📋

All notable changes to the `dustoff` project will be documented in this file.

## [0.2.1] - 2026-08-23

### Added
- **XDG Base Directory Support**: Global config now resolves from `$XDG_CONFIG_HOME/dustoff/config.toml` and history from `$XDG_DATA_HOME/dustoff/history.json`, falling back to the legacy home-relative paths.
- **Animated Terminal Output**: Scans now show a live braille spinner with progress count and elapsed time, and the space breakdown bar fills left-to-right on interactive terminals. Animations auto-disable for pipes/CI and can be forced off with `DUSTOFF_NO_ANIMATION=1`.

### Changed
- **Dropped `chrono` Dependency**: History timestamps are now produced by a small internal UTC formatter (`utils::utc_now_string`), removing the last heavyweight date-time crate.
- **Single-Pass Force Removal**: `remove_dir_all_force` now chmods each parent directory just in time during one bottom-up walk instead of walking the tree twice; an up-front chmod sweep remains as a fallback for exotic trees.
- **Resilient File Sweeps**: `clean --older-than` no longer aborts mid-cache when a single file fails to delete; failures are reported and counted accurately.
- **Terminal-Aware UI**: Breakdown bar width now adapts to terminal size instead of a hardcoded 50 columns; colors are centralized in a `BarColor` enum replacing duplicated magic strings across modules.
- **Measured Docker Reclaim**: Docker/Podman cleanup now re-queries the runtime after pruning and reports the measured difference instead of the pre-prune estimate.
- **Bounded History**: Cleanup history keeps at most the last 500 entries so the JSON log cannot grow indefinitely.

### Fixed
- **Cron Expression Validation**: `schedule add` now validates cron fields semantically (ranges, lists, steps) instead of only counting fields, rejecting expressions like `99 99 * * *` that would silently never fire.
- **History Data Loss**: A corrupt `history.json` is now backed up as `history.json.corrupt-<timestamp>` instead of being silently overwritten on the next clean.

---

## [0.2.0] - 2026-07-08

### Added
- **Expanded Local Cache Detection**: Added conservative detection for `.next`, `.turbo`, `.parcel-cache`, `coverage`, `dist`, `build`, and `out` under recognized project roots.
- **Environment-Aware Global Cache Paths**: Added support for common tool environment overrides including `CARGO_HOME`, `NPM_CONFIG_CACHE`, `BUN_INSTALL`, `YARN_CACHE_FOLDER`, `PIP_CACHE_DIR`, `GOCACHE`, `GOMODCACHE`, and `GRADLE_USER_HOME`.
- **Config Validation**: Added validation for custom global caches and local `.dustoff.toml` clean directory entries, rejecting duplicates, reserved names, empty fields, and unsafe path-like local entries.
- **CLI Integration Coverage**: Added end-to-end tests for scanning, dry-run cleanup, actual local cleanup, history output, malformed config warnings, and schedule add/list/remove flows.
- **Safe Schedule Test Backend**: Added `DUSTOFF_CRONTAB_FILE` override for testing schedule commands without touching the user crontab.
- **Project Metadata**: Added `Cargo.lock`, `LICENSE`, and improved `.gitignore` handling for a binary crate.

### Changed
- **Safer Cleanup Accounting**: Cleanup history now records actual successful deletions instead of pre-clean estimates.
- **Safer Permission Unlocking**: Replaced broad `0o777` / `0o666` permission changes with owner-only write permission expansion before deletion.
- **Owned Cache Specs**: Refactored `CacheSpec` to own string fields, removing leaked custom config strings.
- **Version Display**: CLI and local install/update scripts now derive the displayed version from Cargo metadata instead of duplicating literals.
- **Cron Serialization**: Schedule commands now quote executable paths and preserve quoted argument tails when parsing managed cron entries.

### Fixed
- Fixed `cargo test` failing under a parent workspace by making this crate an independent workspace.
- Fixed Docker/Podman cleanup reporting success even when prune commands failed.
- Fixed duration parsing overflow for very large `--older-than` inputs.
- Fixed silent malformed config fallback by surfacing warnings before using safe defaults.

---

## [0.1.6] - 2026-06-23

### Added
- **Modern Minimalist CLI UI**: Redesigned console visuals for a premium, sleek developer experience.
- **Segmented Colored Breakdown Bar**: Multi-colored space allocation bar matching cache color identities (Rust `red`, Bun `yellow`, Docker `bright_cyan`, etc.).
- **Concise Layout**: Replaced ASCII table borders with formatted single-line outputs, muting clean rows to emphasize bloated ones.
- **Relative Path Display**: Local scan routes display relative paths (e.g. `./target`) starting from scanned directories.
- **Benchmarking / Timing Diagnostics**: Benchmarks operations and displays scanning durations in milliseconds/seconds.
- **Subcommand Option Defaults**: Defaulted no-subcommand calls to global scans, enhancing minimalist command-line UX.
- **Interactive MultiSelect Theme**: Customized checkboxes (`✔`, `☐`) and indicator arrows (`❯`) to unify prompt aesthetics.

---

## [0.1.5] - 2026-06-22

### Added
- **CLI Cron Scheduling (`dustoff schedule`)**: Added native Linux crontab integration allowing developers to schedule automated clean runs directly from the command line.
- **Schedule Management Commands**:
  - `dustoff schedule add`: Installs/overwrites a named clean task.
  - `dustoff schedule list`: Renders a table of all active scheduled clean tasks.
  - `dustoff schedule remove`: Safely removes a task by name.
- **Safe Block Modification**: Integrates block comments inside crontab to identify and modify task blocks without touching any other custom crontab commands.
- **Unit and Integration Tests**: Added test suite verifying block parsing, additions, modifications, and removals.

---

## [0.1.4] - 2026-06-22

### Added
- **Directory Exclusion Lists (`--exclude` / `-e`)**: Added the option to pass directories or paths to exclude from project scans and clean operations.
- **WalkDir Pruning Optimization**: Directory exclusions are checked during traversal, preventing costly recursions into excluded directories.
- **Unit and Integration Tests**: Added test cases under `src/project_scan.rs` (`test_scan_with_exclusions`) validating folder-level and path-level exclusion checks.

---

## [0.1.3] - 2026-06-22

### Added
- **Configuration Files Support (`.dustoff.toml`)**: Added TOML parsing to load config options globally and locally.
- **Global Config (`~/.config/dustoff/config.toml`)**: Allows users to specify custom global cache specs (name, label, description, paths) that dynamically merge with defaults.
- **Local Config (`.dustoff.toml`)**: Allows users to define custom project-level directory names to clean (e.g. `dist/`, `tmp_build/`) which are dynamically processed during scanner crawls with pruning rules.
- **Unit Tests**:
  - `test_global_config_parsing` and `test_local_config_parsing` in `src/config.rs`: Validates correct deserialization of TOML configuration inputs.
  - `test_scan_local_config_custom_dirs` in `src/project_scan.rs`: Validates dynamic directory scan walks with local `.dustoff.toml` mock directories.

---

## [0.1.2] - 2026-06-22

### Added
- **Cleanup History Log**: Added tracking database `~/.local/share/dustoff/history.json` to log disk space reclamation runs.
- **Subcommand `dustoff history`**: Renders a neat terminal table showing timestamps, run type (Global or Local), targets, files cleaned, and size reclaimed, along with all-time cumulative totals.
- **Clean hooks**: Automatically record successful runs from global and project workspace clean commands.
- **Dependencies**: Added lightweight serde, serde_json, and chrono crates.

### Fixed
- Fixed Docker template formatting command parsing by querying `.TotalCount` instead of `.Total`.

---

## [0.1.1] - 2026-06-22

### Added
- **Docker & Podman Cache Scanning**: `dustoff` can now scan Docker/Podman engines to check for reclaimable storage bytes across Images, Containers, Volumes, and Build Caches.
- **Docker & Podman Cache Cleanup**: Wipes unused resources safely using official commands (`docker system prune -f --volumes` + `docker builder prune -f` or `podman` equivalents) without needing direct root directory permissions.
- **CLI Filter `--docker`**: Added command line flag to selectively clean container caches (e.g. `dustoff clean --docker`).
- **TUI Checklist Integration**: Added "Docker / Podman Cache" to the global cleanup checklist in interactive mode.
- **Unit Tests**:
  - `test_parse_size` in `src/utils.rs`: Validates byte conversion for unit strings like `GB`, `MB`, `kB`, `B` including parenthesized percentages.
  - `test_parse_docker_df_output` in `src/cache.rs`: Validates correct summation of counts and bytes from mocked CLI outputs.

### Changed
- Refactored `get_spec_stats` and `run_global_clean` to dynamically support command-based caches (which do not map to static filesystem paths) alongside standard folder sweeps.
- Incremented the project version to `0.1.1`.
