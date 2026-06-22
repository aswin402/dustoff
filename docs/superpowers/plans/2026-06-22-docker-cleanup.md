# Docker & Podman Cache Cleanup Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement safe detection, statistics parsing, and cleanup commands for Docker and Podman caches in `dustoff`.

**Architecture:** Extend global caches specification to run CLI execution fallbacks for Docker and Podman commands, calculate reclaimable space via custom stdout parsing, and clean caches using `prune` commands.

**Tech Stack:** Rust standard library `Command` API, custom size parsing, and unit tests.

## Global Constraints

* **Rust Style**: Avoid `.unwrap()` and `.expect()` in non-test code; propagate errors using `?` or `Result` types.
* **TDD approach**: Write tests before implementing functions.
* **VCS Safety**: Keep operations focused only on official CLI calls for runtimes; do not delete local paths manually.

---

### Task 1: Size Parser implementation in `utils.rs`

**Files:**
* Modify: [src/utils.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/utils.rs)

**Interfaces:**
* Produces: `parse_size(s: &str) -> Option<u64>`

- [ ] **Step 1: Write the failing tests**

  Add the following code to the bottom of [src/utils.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/utils.rs):
  ```rust
  #[cfg(test)]
  mod tests {
      use super::*;

      #[test]
      fn test_parse_size() {
          assert_eq!(parse_size("0B"), Some(0));
          assert_eq!(parse_size("0B (0%)"), Some(0));
          assert_eq!(parse_size("20.48kB"), Some(20971));
          assert_eq!(parse_size("35.76MB"), Some(37497077));
          assert_eq!(parse_size("2.096GB"), Some(2250552606));
          assert_eq!(parse_size("2.096GB (24%)"), Some(2250552606));
          assert_eq!(parse_size("invalid"), None);
      }
  }
  ```

- [ ] **Step 2: Run test to verify it fails**

  Run: `cargo test`
  Expected: Compile error: `cannot find function parse_size`

- [ ] **Step 3: Write minimal implementation**

  Add the `parse_size` function to [src/utils.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/utils.rs):
  ```rust
  /// Parses a size string (e.g. "2.096GB (24%)", "35.76MB") into bytes count.
  pub fn parse_size(s: &str) -> Option<u64> {
      let s = s.split('(').next()?.trim();
      let s = s.to_lowercase();
      if s.is_empty() {
          return None;
      }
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

- [ ] **Step 4: Run test to verify it passes**

  Run: `cargo test`
  Expected: PASS

- [ ] **Step 5: Commit**

  Run:
  ```bash
  git add src/utils.rs
  git commit -m "feat: implement byte size string parser with tests"
  ```

---

### Task 2: Docker Stats Calculation & Mock Parsing

**Files:**
* Modify: [src/cache.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/cache.rs)

**Interfaces:**
* Consumes: `parse_size` from `src/utils.rs`
* Produces: `parse_docker_df_output(stdout: &str) -> (u64, u64)` and `get_docker_stats() -> (u64, u64)`

- [ ] **Step 1: Write the failing tests**

  Add the following code to the bottom of [src/cache.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/cache.rs):
  ```rust
  #[cfg(test)]
  mod tests {
      use super::*;

      #[test]
      fn test_parse_docker_df_output() {
          let sample = "Images\t2.096GB (24%)\t11\nContainers\t0B (0%)\t1\nLocal Volumes\t16.4GB (99%)\t9\nBuild Cache\t35.76MB\t41\n";
          let (items, bytes) = parse_docker_df_output(sample);
          assert_eq!(items, 62);
          assert_eq!(bytes, 19897415596);
      }
  }
  ```

- [ ] **Step 2: Run test to verify it fails**

  Run: `cargo test`
  Expected: Compile error: `cannot find function parse_docker_df_output`

- [ ] **Step 3: Write minimal implementation**

  Implement parsing function, registration, and stats dispatch in [src/cache.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/cache.rs):
  
  ```rust
  pub fn parse_docker_df_output(stdout: &str) -> (u64, u64) {
      let mut total_items = 0;
      let mut total_bytes = 0;

      for line in stdout.lines() {
          let line = line.trim();
          if line.is_empty() {
              continue;
          }
          let parts: Vec<&str> = line.split('\t').collect();
          if parts.len() >= 2 {
              let reclaimable = parts[1];
              if let Some(bytes) = crate::utils::parse_size(reclaimable) {
                  total_bytes += bytes;
              }
          }
          if parts.len() >= 3 {
              if let Ok(count) = parts[2].trim().parse::<u64>() {
                  total_items += count;
              }
          } else if parts.len() >= 1 {
              total_items += 1;
          }
      }

      (total_items, total_bytes)
  }

  pub fn get_docker_stats() -> (u64, u64) {
      use std::process::Command;

      let output = Command::new("docker")
          .args(&["system", "df", "--format", "{{.Type}}\t{{.Reclaimable}}\t{{.Total}}"])
          .output();

      if let Ok(out) = output {
          if out.status.success() {
              if let Ok(stdout) = String::from_utf8(out.stdout) {
                  return parse_docker_df_output(&stdout);
              }
          }
      }

      let output = Command::new("podman")
          .args(&["system", "df", "--format", "{{.Type}}\t{{.Reclaimable}}\t{{.Total}}"])
          .output();

      if let Ok(out) = output {
          if out.status.success() {
              if let Ok(stdout) = String::from_utf8(out.stdout) {
                  return parse_docker_df_output(&stdout);
              }
          }
      }

      (0, 0)
  }
  ```

  Also register `"docker"` in `get_cache_specs()` and handle it in `get_spec_stats()`:
  
  ```rust
  // In get_cache_specs() at the end:
  specs.push(CacheSpec {
      name: "docker",
      label: "Docker / Podman Cache",
      description: "Docker/Podman unused images, containers, volumes, and build caches",
      paths: vec![],
  });
  ```

  Modify `get_spec_stats()` at line 140 of [src/cache.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/cache.rs):
  ```rust
  pub fn get_spec_stats(spec: &CacheSpec, cutoff: Option<SystemTime>) -> (u64, u64) {
      if spec.name == "docker" {
          return get_docker_stats();
      }
      // ... (existing loop code remains)
  ```

- [ ] **Step 4: Run test to verify it passes**

  Run: `cargo test`
  Expected: PASS

- [ ] **Step 5: Commit**

  Run:
  ```bash
  git add src/cache.rs
  git commit -m "feat: parse docker df output and register cache specs"
  ```

---

### Task 3: Cleanup Commands and Main CLI Routing

**Files:**
* Modify: [src/cache.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/cache.rs)
* Modify: [src/main.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/main.rs)

**Interfaces:**
* Consumes: `get_docker_stats` and `parse_docker_df_output`
* Produces: `clean_docker_cache(dry_run: bool) -> std::io::Result<(u64, u64)>`

- [ ] **Step 1: Write implementation of `clean_docker_cache`**

  Add to [src/cache.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/cache.rs):
  ```rust
  pub fn clean_docker_cache(dry_run: bool) -> std::io::Result<(u64, u64)> {
      let (items, bytes) = get_docker_stats();
      if bytes == 0 {
          return Ok((0, 0));
      }

      if dry_run {
          return Ok((items, bytes));
      }

      use std::process::Command;

      let docker_check = Command::new("docker")
          .args(&["system", "df"])
          .output();

      let is_docker = match docker_check {
          Ok(out) => out.status.success(),
          Err(_) => false,
      };

      if is_docker {
          let _ = Command::new("docker")
              .args(&["system", "prune", "-f", "--volumes"])
              .output();
          let _ = Command::new("docker")
              .args(&["builder", "prune", "-f"])
              .output();
      } else {
          let podman_check = Command::new("podman")
              .args(&["system", "df"])
              .output();
          
          let is_podman = match podman_check {
              Ok(out) => out.status.success(),
              Err(_) => false,
          };

          if is_podman {
              let _ = Command::new("podman")
                  .args(&["system", "prune", "-f", "--volumes"])
                  .output();
          }
      }

      Ok((items, bytes))
  }
  ```

- [ ] **Step 2: Connect routing in `main.rs`**

  Modify [src/main.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/main.rs):
  1. Add `clean_docker_cache` to imports from `cache` (around line 13):
     ```rust
     use cache::{clean_cache_path, get_cache_specs, get_spec_stats, remove_dir_all_force, clean_docker_cache};
     ```
  2. Add `docker: bool` to the clean command arguments and clean CLI enum (around line 108):
     ```rust
     /// Clean only Docker cache
     #[arg(long)]
     docker: bool,
     ```
  3. Propagate to `main()` routing (around line 136):
     ```rust
     Commands::Clean {
         // ... (existing)
         maven,
         docker,
     } => {
         // ...
         run_global_clean(
             // ...
             maven,
             docker,
         )?;
     }
     ```
  4. Implement filter check in `run_global_clean()` (around line 318):
     ```rust
     let has_filter = cargo || npm || bun || yarn || pnpm || pip || go || gradle || maven || docker;
     if has_filter {
         specs.retain(|spec| match spec.name {
             // ...
             "maven" => maven,
             "docker" => docker,
             _ => false,
         });
     }
     ```
  5. Intercept folder cleaner loops in `run_global_clean()` (around line 425):
     ```rust
     for (spec, _, _) in results {
         println!("Cleaning {}...", spec.label.cyan());
         let mut deleted_files = 0;
         let mut deleted_bytes = 0;

         if spec.name == "docker" {
             match clean_docker_cache(dry_run) {
                 Ok((files, bytes)) => {
                     deleted_files += files;
                     deleted_bytes += bytes;
                 }
                 Err(e) => {
                     eprintln!("  {} Failed to clean Docker: {}", "Error:".red(), e);
                 }
             }
         } else {
             for path in &spec.paths {
                 match clean_cache_path(path, cutoff, dry_run) {
                     Ok((files, bytes)) => {
                         deleted_files += files;
                         deleted_bytes += bytes;
                     }
                     Err(e) => {
                         eprintln!(
                             "  {} Failed to clean path {}: {}",
                             "Error:".red(),
                             path.display(),
                             e
                         );
                     }
                 }
             }
         }
     ```

- [ ] **Step 3: Verify compilation & tests**

  Run: `cargo test`
  Expected: PASS

  Run: `cargo build`
  Expected: Build succeeds

- [ ] **Step 4: Commit**

  Run:
  ```bash
  git add src/cache.rs src/main.rs
  git commit -m "feat: integrate docker cleanup commands and cli routes"
  ```
