# Changelog 📋

All notable changes to the `dustoff` project will be documented in this file.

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
