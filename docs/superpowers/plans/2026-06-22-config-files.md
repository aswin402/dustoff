# Configuration Files Support Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement support for a global config (`~/.config/dustoff/config.toml`) and local project configs (`.dustoff.toml`) to allow developers to configure custom caches and scan targets.

**Architecture:** Add `toml` dependency. Read and deserialize TOML files. Merge custom global specifications in `src/cache.rs` and dynamically check local project files inside `src/project_scan.rs`.

**Tech Stack:** Rust `toml` parser, `serde` deserializer, and unit tests.

## Global Constraints

* **Rust Style**: Avoid `.unwrap()` and `.expect()` in non-test code; propagate errors using standard `Result`/`Option` types.
* **TDD approach**: Write configuration unit tests before implementing.
* **Memory Safety**: Handle box leaks carefully when creating dynamic static strings.

---

### Task 1: Update dependencies in `Cargo.toml`

**Files:**
* Modify: [Cargo.toml](file:///home/aswin/programming/vscode/myProjects/dustoff/Cargo.toml)

- [ ] **Step 1: Add dependencies to `Cargo.toml`**

  Modify [Cargo.toml](file:///home/aswin/programming/vscode/myProjects/dustoff/Cargo.toml) (around line 14):
  ```toml
  toml = "0.8"
  ```

- [ ] **Step 2: Run cargo check to verify dependencies compile**

  Run: `cargo check`
  Expected: Successful compilation.

- [ ] **Step 3: Commit**

  Run:
  ```bash
  git add Cargo.toml
  git commit -m "chore: add toml parser crate dependency"
  ```

---

### Task 2: Implement `config.rs` module

**Files:**
* Create: [src/config.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/config.rs)
* Modify: [src/main.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/main.rs)

**Interfaces:**
* Produces: `CustomCacheSpec`, `GlobalConfig`, `LocalConfig`, `load_global_config()`, and `load_local_config()`.

- [ ] **Step 1: Write the failing tests**

  Create [src/config.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/config.rs) containing:
  ```rust
  #[cfg(test)]
  mod tests {
      use super::*;

      #[test]
      fn test_global_config_parsing() {
          let toml_str = r#"
              [[global_caches]]
              name = "custom"
              label = "Custom Cache"
              description = "Test custom cache"
              paths = ["~/custom-path"]
          "#;
          let config: GlobalConfig = toml::from_str(toml_str).unwrap();
          let specs = config.global_caches.unwrap();
          assert_eq!(specs.len(), 1);
          assert_eq!(specs[0].name, "custom");
      }

      #[test]
      fn test_local_config_parsing() {
          let toml_str = r#"
              clean_directories = ["dist", "tmp_build"]
          "#;
          let config: LocalConfig = toml::from_str(toml_str).unwrap();
          let dirs = config.clean_directories.unwrap();
          assert_eq!(dirs.len(), 2);
          assert_eq!(dirs[0], "dist");
          assert_eq!(dirs[1], "tmp_build");
      }
  }
  ```

  Declare `mod config;` at the top of [src/main.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/main.rs) (around line 13):
  ```rust
  mod history;
  mod config;
  ```

- [ ] **Step 2: Run test to verify compile failure**

  Run: `cargo test`
  Expected: Compile error: `GlobalConfig` and `LocalConfig` types not found.

- [ ] **Step 3: Write implementation**

  Implement config loading functions in [src/config.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/config.rs):
  ```rust
  use serde::{Serialize, Deserialize};
  use std::fs::File;
  use std::io::Read;
  use std::path::{Path, PathBuf};
  use home::home_dir;

  #[derive(Debug, Serialize, Deserialize, Clone)]
  pub struct CustomCacheSpec {
      pub name: String,
      pub label: String,
      pub description: String,
      pub paths: Vec<String>,
  }

  #[derive(Debug, Serialize, Deserialize, Clone, Default)]
  pub struct GlobalConfig {
      pub global_caches: Option<Vec<CustomCacheSpec>>,
  }

  #[derive(Debug, Serialize, Deserialize, Clone, Default)]
  pub struct LocalConfig {
      pub clean_directories: Option<Vec<String>>,
  }

  pub fn get_global_config_path() -> Option<PathBuf> {
      let home = home_dir()?;
      Some(home.join(".config/dustoff/config.toml"))
  }

  pub fn load_global_config() -> GlobalConfig {
      let path = match get_global_config_path() {
          Some(p) => p,
          None => return GlobalConfig::default(),
      };
      if !path.exists() {
          return GlobalConfig::default();
      }
      let mut file = match File::open(&path) {
          Ok(f) => f,
          Err(_) => return GlobalConfig::default(),
      };
      let mut contents = String::new();
      if file.read_to_string(&mut contents).is_err() {
          return GlobalConfig::default();
      }
      toml::from_str(&contents).unwrap_or_default()
  }

  pub fn load_local_config(path: &Path) -> LocalConfig {
      if !path.exists() {
          return LocalConfig::default();
      }
      let mut file = match File::open(path) {
          Ok(f) => f,
          Err(_) => return LocalConfig::default(),
      };
      let mut contents = String::new();
      if file.read_to_string(&mut contents).is_err() {
          return LocalConfig::default();
      }
      toml::from_str(&contents).unwrap_or_default()
  }
  ```

- [ ] **Step 4: Run test to verify it passes**

  Run: `cargo test`
  Expected: PASS

- [ ] **Step 5: Commit**

  Run:
  ```bash
  git add src/config.rs src/main.rs
  git commit -m "feat: implement global and local TOML loaders with tests"
  ```

---

### Task 3: Integrations & Directory Sweeps

**Files:**
* Modify: [src/cache.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/cache.rs)
* Modify: [src/project_scan.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/project_scan.rs)

**Interfaces:**
* Consumes: `load_global_config`, `load_local_config` from `src/config.rs`

- [ ] **Step 1: Integrate global configs into `src/cache.rs`**

  Load and merge config in `get_cache_specs()` in [src/cache.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/cache.rs) right before returning specs (around line 137):
  ```rust
      let global_config = crate::config::load_global_config();
      if let Some(custom_caches) = global_config.global_caches {
          for custom in custom_caches {
              let paths: Vec<PathBuf> = custom.paths
                  .iter()
                  .filter_map(|p| resolve_path(p))
                  .collect();
              
              let name = Box::leak(custom.name.into_boxed_str());
              let label = Box::leak(custom.label.into_boxed_str());
              let description = Box::leak(custom.description.into_boxed_str());

              specs.push(CacheSpec {
                  name,
                  label,
                  description,
                  paths,
              });
          }
      }
  ```

- [ ] **Step 2: Integrate local configs into scanner**

  Update the walker check in `scan_project_caches()` in [src/project_scan.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/project_scan.rs) (around line 125):
  ```rust
          // Check for project-local .dustoff.toml custom targets
          let parent = path.parent().unwrap_or(path);
          let local_config_path = parent.join(".dustoff.toml");
          if local_config_path.exists() {
              let local_config = crate::config::load_local_config(&local_config_path);
              if let Some(dirs) = local_config.clean_directories {
                  if dirs.contains(&file_name.to_string()) {
                      found_paths.lock().unwrap().push(FoundPath {
                          path: path.to_path_buf(),
                          project_type: "Custom",
                          name: file_name.to_string(),
                      });
                      return false; // Prune recursion
                  }
              }
          }
  ```

- [ ] **Step 3: Verify build and test suite**

  Run: `cargo test`
  Expected: PASS

  Run: `cargo build`
  Expected: SUCCESS

- [ ] **Step 4: Commit**

  Run:
  ```bash
  git add src/cache.rs src/project_scan.rs
  git commit -m "feat: support custom global caches and local project-level sweeps"
  ```
