# Design Spec: Docker & Podman Cache Cleanup Integration 🐳

This specification details how `dustoff` will detect, scan, and clean Docker and Podman caches (unused images, containers, volumes, and build cache) to reclaim disk space.

---

## 1. Overview & Goals

Docker and Podman use local container runtimes that write layers, volumes, and build outputs directly to system directories (e.g. `/var/lib/docker`). Wiping these directories manually is hazardous and requires root permissions. The safest and most robust way to clean these caches is by using the official CLI APIs: `docker system df` / `docker system prune` and `podman system df` / `podman system prune`.

### Goals:
* Automatically detect if Docker or Podman is active and running.
* Query the size of reclaimable container resources and display them in the global scan table.
* Clean these resources safely upon user selection.
* Degrade gracefully if container runtimes are not installed or are inactive.

---

## 2. Detailed Design

### A. Size Parsing in [src/utils.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/utils.rs)
We need a robust parser `parse_size` to convert output strings from CLI commands (e.g. `"2.096GB"`, `"35.76MB"`, `"20.48kB"`) to raw `u64` bytes.

```rust
pub fn parse_size(s: &str) -> Option<u64> {
    let s = s.trim().to_lowercase();
    let suffix_start = s.chars().position(|c| c.is_alphabetic())?;
    let (num_str, suffix) = s.split_at(suffix_start);
    let num: f64 = num_str.trim().parse().ok()?;
    
    let multiplier = match suffix {
        "tb" | "t" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        "gb" | "g" => 1024.0 * 1024.0 * 1024.0,
        "mb" | "m" => 1024.0 * 1024.0,
        "kb" | "k" => 1024.0,
        "b" => 1.0,
        _ => return None,
    };
    Some((num * multiplier) as u64)
}
```

### B. Global Cache Registration in [src/cache.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/cache.rs)
We will register Docker in `get_cache_specs()` as a custom `CacheSpec` with empty `paths`:

```rust
specs.push(CacheSpec {
    name: "docker",
    label: "Docker / Podman Cache",
    description: "Docker/Podman unused images, containers, volumes, and build caches",
    paths: vec![],
});
```

### C. Stats Retrieval in [src/cache.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/cache.rs)
We will implement custom stats retrieval when `spec.name == "docker"`:
1. Attempt to run `docker system df --format '{{.Type}}\t{{.Reclaimable}}\t{{.Total}}'`.
2. If `docker` command is not found or fails (e.g., daemon not running), attempt to run the equivalent `podman` command.
3. Parse the tab-separated lines:
   * Reclaimable string: Strip percentage `2.096GB (24%)` -> `2.096GB` and pass to `parse_size`.
   * Items string: Parse the `Total` count as a `u64` to represent the item/file count.
4. Sum all values and return `(total_items, total_bytes)`. Return `(0, 0)` if both CLI checks fail.

### D. Cleanup Execution in [src/cache.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/cache.rs)
We will implement `clean_docker_cache(dry_run: bool) -> Result<(u64, u64)>`:
1. Check which client is active.
2. If `dry_run` is true, calculate and return the potential space reclaimed.
3. If `dry_run` is false, run:
   * **Docker**: `docker system prune -f --volumes` and `docker builder prune -f`.
   * **Podman**: `podman system prune -f --volumes`.
4. Return the cleaned stats.

### E. Main Routing Integration in [src/main.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/main.rs)
In `run_global_clean()`, if the spec name is `"docker"`, instead of iterating `paths`, we will call `clean_docker_cache`:
```rust
if spec.name == "docker" {
    match clean_docker_cache(dry_run) {
        Ok((items, bytes)) => {
            deleted_files += items;
            deleted_bytes += bytes;
        }
        Err(e) => {
            eprintln!("  {} Failed to clean Docker: {}", "Error:".red(), e);
        }
    }
}
```

---

## 3. Verification Plan

### Test Scenarios:
1. **Docker Installed & Running**: Run `cargo run -- scan` and verify that "Docker / Podman Cache" appears in the scan output with its correct size and items.
2. **Dry Run Clean**: Run `cargo run -- clean --docker --dry-run` and verify that it prints the correct reclaimable size and does not delete anything.
3. **Actual Clean**: Run `cargo run -- clean --docker` and verify that the prune commands run and report success.
4. **Daemon Stopped or Missing CLI**: Temporarily stop Docker or test exit code mockups to verify it displays `0 B / Clean` and does not crash.
