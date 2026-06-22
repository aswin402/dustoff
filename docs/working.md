# How It Works ⚙️

This document describes the step-by-step execution flow of `dustoff` when running different subcommands.

---

## 🔍 Scan Execution Flow

When you run `dustoff scan`:

```mermaid
sequenceDiagram
    participant User as Terminal User
    participant CLI as main.rs
    participant Engine as cache.rs / project_scan.rs
    participant FS as File System
    
    User->>CLI: dustoff scan (or scan --path <dir>)
    CLI->>CLI: print_logo()
    alt Global Scan
        CLI->>Engine: get_cache_specs()
        Engine->>FS: Check if paths exist (or run docker/podman system df)
        Engine->>Engine: par_iter() to fetch directory sizes concurrently
        Engine->>CLI: Return file count and byte sizes
        CLI->>User: Display global scan results table
    else Local Path Scan
        CLI->>Engine: scan_project_caches(path, exclude)
        Engine->>FS: WalkDir with pruning (skip .git, target, node_modules child recursion, and exclude lists)
        Engine->>Engine: par_iter() to compute size of found cache dirs concurrently
        Engine->>CLI: Return ProjectCache list
        CLI->>User: Display local scan results table
    end
```

---

## 🧹 Clean Execution Flow

When you run `dustoff clean`:

1. **Parameters & Cutoffs**:
   * If `--older-than <duration>` is provided, `dustoff` parses it (e.g. `7d` -> `7 * 24 * 3600 seconds`) and subtracts it from `SystemTime::now()` to set a `cutoff` timestamp.
2. **Scanner Selection**:
   * If a `--path <dir>` is specified, `dustoff` performs a workspace scan to locate local cache folders.
   * Otherwise, `dustoff` fetches the global `CacheSpec` list (retaining only specific ones if filters like `--cargo`, `--npm`, or `--docker` were set).
3. **Calculating Bloat**:
   * The program calculates files and sizes matching the clean filters (and cutoff date if set). If the matching size is `0 B`, it exits early indicating the directories are clean.
4. **TUI Selection Prompt**:
   * If `--yes` is **not** passed (interactive mode):
     * `dustoff` renders the `MultiSelect` terminal TUI listing each bloated target directory.
     * The user checks the targets to clean and confirms.
5. **Execution**:
   * **Dry-Run Mode (`--dry-run`)**: The program prints what files/sizes *would* be deleted.
   * **Write Mode**: The program deletes files.
      * For full cache clears (no cutoff): Wipes directories using `remove_dir_all_force` or executes prune commands for Docker/Podman.
     * For partial clears (older-than cutoff): Collects individual files matching the age criteria, deletes them, and prunes remaining empty folders.
