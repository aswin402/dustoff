# Architecture & Design Decisions 🏗️

This document explains the software architecture and module layout of `dustoff`.

## Module Layout

`dustoff` is structured into small, single-responsibility Rust modules:

```text
src/
├── main.rs         # Command routing, CLI argument definitions, and UI print templates
├── cache.rs        # Global cache definitions (specs), statistic collectors, and file cleaners
├── project_scan.rs # Project workspace crawler and directory-pruning analyzer
└── utils.rs        # Text formatting (human-readable bytes) and duration parser
```

---

## Technical Architecture

The architecture of `dustoff` is built around three core layers:

```mermaid
graph TD
    A[main.rs: Command Line & TUI Interface] --> B[cache.rs: Cache specifications & cleaners]
    A --> C[project_scan.rs: Deep directory crawler]
    B --> D[utils.rs: Size & Time utilities]
    C --> D
```

### 1. The Cache Specifications (`src/cache.rs`)
The system defines global caches using the `CacheSpec` struct:
```rust
pub struct CacheSpec {
    pub name: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub paths: Vec<PathBuf>,
}
```
* **Dynamic Resolution**: Paths containing `~/` (like `~/.cargo`) are dynamically resolved at runtime using the `home` crate to point to the active user's home directory.
* **Force Permission Cleaner**: Wiping read-only cache directories (like Go's module cache) requires changing their file permissions first. `remove_dir_all_force` recursively changes permissions to writable (`0o777` on Unix, or `set_readonly(false)` on Windows) before executing `remove_dir_all`.
* **Command-based Caches**: Some cache specifications, such as `docker`, do not map directly to paths in the file system. Instead, they define empty `paths` and rely on custom execution handlers (`get_docker_stats` and `clean_docker_cache`) that communicate with container runtime APIs using shell CLI command outputs. Time cutoffs are not expressible through the prune CLI, so a cutoff request skips Docker with a warning; data volumes are only pruned with explicit `--docker-volumes`.

### 2. Workspace Scanning Engine (`src/project_scan.rs`)
Scanning a large local workspace folder like `~/projects` is typically an I/O bottleneck. `dustoff` optimizes this in two stages:
1. **Pruned Recursive Walk & Exclusions**: Walking directories recursively using `WalkDir` is filtered by a pruning closure. If the scanner encounters a version control directory (`.git`, `.hg`), a cache directory (`target`, `node_modules`, `.venv`), or any directory matching the user-specified exclusion list (by exact folder name, relative path, or absolute path), it prunes it (returns `false`), telling `WalkDir` not to traverse inside. This avoids wasting hours iterating millions of dependency sub-files or scanning excluded projects.
2. **Parallel Size Computation**: Once the cache paths are collected, `dustoff` uses `rayon` (`into_par_iter()`) to compute the file count and total size of each matched folder concurrently on separate threads.

### 3. Argument Parsing & UI layer (`src/main.rs`)
* **Clap integration**: CLI commands are parsed using `clap`'s derive features. The ASCII logo is bound to `before_help` to ensure a sleek brand experience when `--help` or `-h` is requested.
* **Terminal Selector (TUI)**: Standard yes/no prompts are bypassed by default in interactive mode. Instead, we use `dialoguer`'s `MultiSelect` styled with `ColorfulTheme` to render a terminal list prompt.

---

## Safety Decisions
* **Dry Run**: Every cleaning action can be run with `--dry-run`, which goes through the exact scanning and deletion selection process but skips the `std::fs` write/delete actions.
* **VCS Exclusion**: Pruning `.git/` folders is hardcoded into the directory walker. This guarantees that `dustoff` will never accidentally enter and corrupt your git repositories.
