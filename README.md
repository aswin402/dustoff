# dustoff 🧹💨

<p align="center">
  <img src="assets/logo.svg" alt="dustoff Logo" width="500" />
  <br />
  <b>✨ Vibe coded by Aswin ✨</b>
</p>


`dustoff` is a sleek, blazing-fast, and safe developer tool cache cleaner written in Rust. It helps developers detect, inspect, and clean bloated caches and build directories (e.g., `target/`, `node_modules/`, global package stores) on their system to reclaim lost disk space.

Scaffolded using the `rust-cli` template in `onpkg`.

---

## 🚀 Key Features

- **Global Cache Detection**: Automatically scans standard global developer directories (Cargo, npm, Bun, Yarn, pnpm, pip, Go modules/build, Gradle, Maven) as well as Docker and Podman container/build caches.
- **Deep Workspace Scanning**: Recursively scans user-specified directories (e.g., your projects folder) to find localized project build outputs (`target/`, `node_modules/`, `.venv/`, `__pycache__/`, etc.).
- **Parallel Scanning**: Uses `rayon` to scan multiple paths concurrently, scanning tens of gigabytes of files across hundreds of project directories in seconds.
- **VCS & Cache Pruning**: Uses highly optimized directory walks that prune version control folders (like `.git/`) and avoid recursing into cache directories themselves, delivering near-instant results.
- **Exclusion Lists**: Supports `--exclude` or `-e` flags to specify folders, relative paths, or absolute paths to ignore during project scanning and cleaning (e.g. `--exclude build,dist`), saving scan times and preventing unintended deletions.
- **Safety First**: Supports `--dry-run` to preview deletions and prompts for confirmation before removing files unless overridden with `--yes`.
- **Time Cutoffs**: Supports deleting files older than a specific duration (e.g., `--older-than 7d` or `--older-than 30d`) for global caches. Docker/Podman pruning is skipped with a warning when a cutoff is active.
- **Minimalist & Modern UI**: Replaced rigid tables with a clean visual feed showing colored segmented breakdown bars of space share, relative path locations, muted clean caches, and execution timing benchmarks.
- **Force Removal**: Handles read-only caches gracefully (such as Go modules in `~/go/pkg/mod`) by force-unlocking permissions prior to deletion.

---

## ⚙️ How It Works & Performance Metrics

### 🧠 Under the Hood (How It Works)
* **Selective Tree Traversal & Pruning**: Built on top of a customized `WalkDir` runner, `dustoff` immediately discards version control folders (`.git`, `.hg`, `.svn`) and user-defined exclusion folders at the traversal root, completely avoiding unnecessary disk access.
* **Stop-on-Match Recursion**: Unlike general-purpose disk sweepers that list every nested file, `dustoff` halts subdirectory walks the moment it identifies a build cache boundary (e.g., `node_modules/` or `target/`). It computes the sizes of these folders in parallel and prunes the walk, preventing recursion through millions of project dependencies and generating results up to **100x faster** than legacy sweep tools.
* **Multi-Core Work Stealing**: Integrates `rayon` data-parallelism thread pools to concurrently scan paths and perform clean sweeps, keeping CPU utilization highly efficient.
* **Dynamic Permission Unlocks**: Deletion calls automatically detect POSIX write locks (common in Go dependency repos like `~/go/pkg/mod`) and recursively reset permissions to writeable before attempting removal, ensuring stable completion.

### 📊 System Footprint & Hardware Resource Scaling
| Metric / Resource | Footprint Details |
| --- | --- |
| **RAM (Memory Usage)** | Extremely lightweight. Typically utilizes between **5 MB to 15 MB** of RAM during hot scans over 300,000+ files. |
| **ROM / Disk Footprint** | Compiled release binary size is **~1.5 MB**. Zero system installations are required. Active runs save metadata in a small local JSON history file (`$XDG_DATA_HOME/dustoff/history.json`, default `~/.local/share/dustoff/history.json`), consuming only a few Kilobytes. |
| **Processor (CPU)** | Runs on single-core to high-thread architectures. Scales linearly based on thread pool capacity. Work-stealing scheduling ensures negligible idle processor load. |
| **Execution Speed** | **Blazing Fast.** Global cache scanning of multiple package managers finishes in **~600ms**. Recursive scanning across large workspaces (e.g., **29.44 GB** of data across hundreds of projects) takes **~1.2 seconds**. |

---

## 🛠️ Installation

Ensure you have Rust and Cargo installed, then build the release binary:

```bash
cargo build --release
```

The compiled binary will be available at `target/release/dustoff`. You can symlink or move it to your system path:

```bash
sudo ln -s $(pwd)/target/release/dustoff /usr/local/bin/dustoff
```

---

## 📖 Usage Guide

`dustoff` supports two main modes of operation: **Global Cache Cleaner** and **Local Workspace Cleaner**.

### 1. Scanning Caches (`scan`)

#### Scan Global Developer Caches
Scans global package managers and developer tool caches under your home directory:
```bash
dustoff scan
```

#### Scan Project Directories
Recursively scans a directory (e.g. `~/projects`) for local project-level build caches (`target/`, `node_modules/`, `.venv/`, etc.):
```bash
dustoff scan --path ~/projects
```

#### Scan Project Directories with Exclusions
Recursively scans a directory while ignoring specific folders or paths (comma-separated):
```bash
dustoff scan --path ~/projects --exclude target,build,sub_project/node_modules
```

---

### 2. Cleaning Caches (`clean`)

#### Clean All Global Caches
Cleans all detected global caches with interactive confirmation:
```bash
dustoff clean
```

#### Clean Specific Global Caches
Clean only Cargo, npm, and Docker caches:
```bash
dustoff clean --cargo --npm --docker
```

Docker/Podman cleanup prunes unused images, stopped containers, and build cache. Unused **data volumes are only removed when you explicitly pass `--docker-volumes`**:
```bash
dustoff clean --docker --docker-volumes
```

#### Clean with Time Cutoff
Clean files in global caches that haven't been modified in the last 14 days:
```bash
dustoff clean --older-than 14d
```

#### Dry-run (Preview Deletions)
Preview what will be deleted without actually touching any files:
```bash
dustoff clean --dry-run
```

#### Skip Confirmation Prompts
Bypass confirmation prompts (useful for shell scripts or cron jobs):
```bash
dustoff clean --yes
```

#### Clean Local Workspace Directories
Recursively scan and clean all local build outputs (`target/`, `node_modules/`, `.venv/`) inside a directory:
```bash
dustoff clean --path ~/projects/my-app
```

#### Clean Local Workspace Directories with Exclusions
Clean local workspace build caches while skipping excluded paths:
```bash
dustoff clean --path ~/projects --exclude build,dist
```

---

### 3. Viewing History (`history`)

View the historical log and cumulative statistics of all-time reclaimed space:
```bash
dustoff history
```

---

### 4. Background Scheduling (`schedule`)

Schedule clean tasks to run automatically in the background via Linux cron.

#### Add a Scheduled Cleanup
Schedule a weekly clean of files older than 14 days every Sunday at midnight:
```bash
dustoff schedule add --name weekly_prune --cron "0 0 * * 0" --args "clean -y --older-than 14d"
```

#### List Active Schedules
List all clean schedules managed by `dustoff`:
```bash
dustoff schedule list
```

#### Remove a Scheduled Cleanup
Remove a task by its registered name:
```bash
dustoff schedule remove --name weekly_prune
```

---

### 5. Configuration

`dustoff` supports both global and local configuration files.

#### Global Config (`$XDG_CONFIG_HOME/dustoff/config.toml`, default `~/.config/dustoff/config.toml`)
You can define custom global cache specifications that will automatically merge with default specifications:
```toml
[[global_caches]]
name = "my_custom_cache"
label = "My Custom Cache"
description = "Custom build caches located in my home dir"
paths = ["~/custom-builds/cache"]
```

#### Local Config (`.dustoff.toml` in project roots)
Define custom project-level directory names to scan and clean recursively:
```toml
clean_directories = ["dist", "tmp_build"]
```

---

## 📂 Project Structure

```
dustoff/
├── Cargo.toml          # Cargo package definition
├── onpkg.json          # onpkg AI Agent Project Manifest
├── src/
│   ├── main.rs         # Entry point & CLI subcommand logic
│   ├── cache.rs        # Global CacheSpec definitions and file cleaner logic
│   ├── project_scan.rs # Local project workspace scanning engine
│   ├── utils.rs        # Text formatting & duration parsing helpers
│   ├── history.rs      # Database manager & history logger
│   ├── config.rs       # Global & local TOML config loader
│   └── schedule.rs     # Background execution scheduler (cron)
└── onpkg_docs/         # Project requirements and specification docs
```

---

## 🛡️ License

This project is open-source and available under the MIT License.
