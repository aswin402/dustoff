# Project Files Directory 📂

This document details the layout, paths, and contents of all files in the `dustoff` codebase.

---

## 📂 Source Code (`src/`)

### 1. `src/main.rs`
* **Purpose**: Entry point. CLI argument parser and controller.
* **Key Functions**:
  * `main()`: Parses args using clap and routes commands to appropriate functions.
  * `print_logo()`: Prints the brand ASCII header to stdout.
  * `run_global_scan()`: Controls global cache stats retrieval and formatted table printing.
  * `run_project_scan(scan_path)`: Scans and prints table results for a project path.
  * `run_global_clean(...)`: Prompts user via TUI multi-select and cleans global package caches.
  * `run_project_clean(...)`: Prompts user via TUI multi-select and deletes matched local project cache directories.

### 2. `src/cache.rs`
* **Purpose**: Core data models for global developer caches and direct I/O deletion commands.
* **Key Components**:
  * `CacheSpec`: Struct defining a cache's name, label, description, and list of paths.
  * `get_cache_specs()`: Returns the preconfigured list of global caches.
  * `get_spec_stats(spec, cutoff)`: Sums total files/bytes for a spec's paths.
  * `clean_cache_path(path, cutoff, dry_run)`: Wipes matching files inside a directory and prunes empty folders.
  * `remove_dir_all_force(path)`: Dynamically changes folder/file permissions to writeable before calling `remove_dir_all`.
  * `clean_docker_cache(dry_run)`: Wipes Docker/Podman cache systems using prune command lines.
  * `parse_docker_df_output(stdout)`: Parses CLI stdout into summed items and reclaimable bytes count.
  * `get_docker_stats()`: Executes active runtime command-line system check to retrieve storage usage.

### 3. `src/project_scan.rs`
* **Purpose**: Recursive folder scan engine for local project workspaces.
* **Key Components**:
  * `ProjectCache`: Struct describing a matched project folder (e.g. `node_modules`).
  * `scan_project_caches(root_path, exclude_dirs)`: Discovers project caches by recursively checking directories while pruning VCS, custom exclusion paths, and cache child directories, then calculates sizes in parallel using `rayon`.

### 4. `src/utils.rs`
* **Purpose**: Helper utilities for textual conversions.
* **Key Functions**:
  * `format_size(bytes)`: Formats integers into human-readable strings (e.g., `3.42 GB`).
  * `parse_duration(string)`: Parses string intervals like `7d`, `30d`, `12h` into `std::time::Duration`.
  * `parse_size(string)`: Converts strings representing storage space (e.g., `2.096GB`) back to raw `u64` bytes.

### 5. `src/schedule.rs`
* **Purpose**: Background execution scheduler through crontab interface.
* **Key Components**:
  * `ScheduledJob`: Struct holding name, cron string, and CLI clean arguments.
  * `parse_crontab_string(...)` / `update_crontab_string(...)` / `remove_from_crontab_string(...)`: Parses and edits raw crontab configurations inside tagged comment delimiters.
  * `read_crontab()` / `write_crontab(...)`: Runs crontab processes for subprocess I/O.
  * `run_schedule_add(...)` / `run_schedule_list()` / `run_schedule_remove(...)`: Orchestrates the CLI commands.

---

## 🔧 Installation & Build Scripts (`/`)

### 1. `localinstall.sh`
* **Purpose**: Development installer.
* **Actions**: Builds the project using `cargo build --release`, makes sure `$HOME/.local/bin` exists, copy/installs the `dustoff` binary, and verifies it is present in the path.

### 2. `localupdate.sh`
* **Purpose**: Development updater.
* **Actions**: Rebuilds the project and replaces the global binary `~/.local/bin/dustoff` with the fresh compile.

### 3. `Cargo.toml`
* **Purpose**: Rust compiler configuration and dependency manifest.
* **Dependencies**:
  * `clap`: Command line argument parser.
  * `anyhow`: Convenient error propagation.
  * `walkdir`: File system walker.
  * `rayon`: Data-parallelism library.
  * `dialoguer`: Interactive terminal prompts.
  * `colored`: Terminal color outputs.
  * `home`: User home directory resolver.
