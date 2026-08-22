# Key Features 🚀

`dustoff` comes packed with powerful features designed specifically for modern developers.

## 🧹 1. Global Cache Scanning & Cleaning
Automatically detects and cleans global package caches, compiler build outputs, and offline libraries under the home directory:
* **Rust**: Cargo registry cache (`~/.cargo/registry/cache`), extracted sources (`~/.cargo/registry/src`), and git databases (`~/.cargo/git/db`).
* **Node.js**: npm global package cache (`~/.npm/_cacache`).
* **Bun**: Bun install cache (`~/.bun/install/cache`).
* **Yarn**: Yarn v1 cache (`~/.cache/yarn`) and modern Berry cache (`~/.yarn/berry/cache`).
* **pnpm**: pnpm content-addressable store (`~/.local/share/pnpm/store` or `~/.pnpm-store`).
* **Python**: pip wheel and HTTP cache (`~/.cache/pip`).
* **Go**: Go build cache (`~/.cache/go-build`) and Go modules (`~/go/pkg/mod`).
* **Gradle**: Gradle wrapper distributions and dependency caches (`~/.gradle/caches`).
* **Maven**: Maven local artifacts (`~/.m2/repository`).
* **Docker / Podman**: Unused images, stopped containers, and build caches queried and pruned via CLI runtimes. Data volumes are only pruned with the explicit `--docker-volumes` flag.

---

## 📂 2. Deep Project Workspace Scanner
Finds build caches and dependency directories nested inside your development folders (e.g. `dustoff scan --path ~/projects`):
* **Rust target folders**: `target/` next to a `Cargo.toml`.
* **Node.js modules**: `node_modules/` next to a `package.json`.
* **Python environments & caches**: `venv/`, `.venv/`, `__pycache__/`, `.pytest_cache/`, and `.mypy_cache/`.
* **Gradle build cache**: `.gradle/` next to a `build.gradle` or `settings.gradle`.

---

## ⚡ 3. High-Performance Parallel Engine
* **Concurrent Scanning**: Leverages `rayon` to spawn parallel threads for calculating directory sizes and counting files, completing scans of tens of gigabytes in seconds.
* **Pruned Walks**: Prevents walking into massive, unrelated directories. Version control folders (like `.git/`, `.hg/`, `.svn/`) are pruned instantly. If a project cache directory (like `node_modules` or `target`) is encountered, `dustoff` records its stats and prunes traversal, avoiding wasting I/O on nested files.

---

## 🎨 4. Minimalist Terminal UI (TUI) & UX
Redesigned visual output and interactive options for a premium terminal experience:
* **Single-line Header**: Sleek nameplate logo and description.
* **Proportional breakdown bars**: Multi-colored space allocation bar matching cache identities (Rust `red`, Bun `yellow`, Docker `bright_cyan`, etc.) showing disk share.
* **Muted Clean Rows**: Clean caches are printed as subtle, single-line muted rows, drawing the eye directly to bloated items which are styled in bold green.
* **Execution Benchmarking**: Times and displays overall scanning speed in milliseconds/seconds (e.g. `Scan completed in 680.48ms`).
* **Subcommand Defaults**: Running `dustoff` with no subcommands defaults directly to a global scan instead of printing a verbose clap syntax error.
* **Interactive MultiSelect Theme**: Customized interactive prompts to use clean checkboxes (`✔`, `☐`) and cyan selection pointers (`❯`).

---

## 🛡️ 5. Built-in Safety & Security
* **VCS Exclusion**: The scanner will never recurse into `.git` folders, ensuring your repository history is completely untouched.
* **Dry Run Support**: Run with `--dry-run` or `-d` to preview exactly what files would be deleted, along with their sizes, without writing any changes to disk.
* **Force Permissions**: Go modules (`~/go/pkg/mod`) are saved as read-only by Go. `dustoff` contains a custom recursive unlocker that changes file and directory permissions to writeable before removing them, avoiding permission denied crashes.
* **Non-Interactive Mode**: Use `--yes` or `-y` to bypass TUI prompt overlays and script updates directly.

---

## 📊 6. Cleanup History Log
Tracks and reports cumulative disk space reclaimed over time (viewable via `dustoff history`):
* **Audit Database**: Saves cleanup session metadata locally in `$XDG_DATA_HOME/dustoff/history.json` (default `~/.local/share/dustoff/history.json`). A corrupt file is backed up as `history.json.corrupt-<timestamp>` rather than overwritten.
* **Details Recorded**: Logs timestamps, action type (Global/Local), targets affected, file counts, and reclaimed bytes.
* **Summary Stats**: Calculates and displays total clean runs, total files deleted, and all-time cumulative disk space reclaimed.

---

## 🚫 7. Directory & Path Exclusion Lists
* **Command line flag `--exclude` (or `-e`)**: Allows you to exclude specific directory names or paths from recursive project scans and clean operations.
* **Smart Matching**: Excludes folders matching:
  - The exact folder name (e.g. `test_dir`).
  - The relative path from the scanned root (e.g. `src/tmp`).
  - The absolute path.
* **Traversal Pruning**: Instantly prunes the directory tree when matching an excluded directory, saving CPU cycles and disk I/O.

---

## 📅 8. CLI-Managed Background Scheduling (via Cron)
* **Linux Crontab Integration**: Seamlessly interface with the system crontab (`crontab -l`, `crontab -`) to schedule automated cleanups without running background daemon processes or eating RAM.
* **Granular Management**:
  - `dustoff schedule add --name <name> --cron <expr> --args <args>`: Registers a new cron job. Expressions are validated semantically (field ranges, lists, ranges, and steps), not just field counts.
  - `dustoff schedule list`: Renders a table of all registered dustoff schedules.
  - `dustoff schedule remove --name <name>`: Safely cleans up and deletes job entries from user crontab.
* **Block Tagging Isolation**: Encapsulates scheduled clean commands inside comments, preventing dustoff from ever touching any other user-defined cron jobs.

---

## ⚡ 9. Performance Specs & Resource Requirements

* **RAM Footprint**: Extremely lightweight, using **5 MB to 15 MB** of RAM during hot scans.
* **ROM / Disk Footprint**: Release binary size is **~1.5 MB**. Zero system installations are required. Data history stored in a single JSON file of only a few Kilobytes.
* **Processor (CPU)**: Integrates `rayon` to utilize all available physical cores/threads via work-stealing scheduling.
* **Execution Speed**: **Blazing Fast.** Global cache scanning finishes in **~600ms**; recursive scanning across large workspaces (e.g. **29.44 GB** of data across hundreds of projects) takes **~1.2 seconds**.


