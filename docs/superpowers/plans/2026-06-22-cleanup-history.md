# Cleanup History Log Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Record every successful `dustoff` clean run and display a history log table with cumulative stats using the `dustoff history` command.

**Architecture:** Add `serde`, `serde_json`, and `chrono` to track history globally in `~/.local/share/dustoff/history.json`. Expose standard load/save methods, and query history outputs.

**Tech Stack:** Rust `serde`, `serde_json`, `chrono`, and unit tests.

## Global Constraints

* **Rust Style**: Avoid `.unwrap()` and `.expect()` in non-test code; propagate errors using standard `Result` propagation.
* **TDD approach**: Write mock/database unit tests before implementing.
* **Data Privacy**: Store logs only locally under the user's home directory path.

---

### Task 1: Update dependencies in `Cargo.toml`

**Files:**
* Modify: [Cargo.toml](file:///file:///home/aswin/programming/vscode/myProjects/dustoff/Cargo.toml)

- [ ] **Step 1: Add dependencies to `Cargo.toml`**

  Modify [Cargo.toml](file:///home/aswin/programming/vscode/myProjects/dustoff/Cargo.toml) (around line 6):
  ```toml
  [dependencies]
  clap = { version = "4.5", features = ["derive"] }
  anyhow = "1.0"
  walkdir = "2.5.0"
  rayon = "1.12.0"
  dialoguer = "0.12.0"
  colored = "3.1.1"
  home = "0.5.12"
  serde = { version = "1.0", features = ["derive"] }
  serde_json = "1.0"
  chrono = { version = "0.4", default-features = false, features = ["clock", "std"] }
  ```

- [ ] **Step 2: Run cargo check to verify dependencies build**

  Run: `cargo check`
  Expected: Successful compilation of dependencies and the target workspace binary.

- [ ] **Step 3: Commit**

  Run:
  ```bash
  git add Cargo.toml
  git commit -m "chore: add serde, serde_json, and chrono dependencies"
  ```

---

### Task 2: Implement `history.rs` module

**Files:**
* Create: [src/history.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/history.rs)
* Modify: [src/main.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/main.rs)

**Interfaces:**
* Produces: `HistoryEntry` struct, `get_history_path()`, `load_history()`, `save_history()`, and `append_history_entry()`.

- [ ] **Step 1: Write the failing tests**

  Create [src/history.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/history.rs) containing:
  ```rust
  #[cfg(test)]
  mod tests {
      use super::*;

      #[test]
      fn test_history_serialization() {
          let mut log = HistoryLog::default();
          log.entries.push(HistoryEntry {
              timestamp: "2026-06-22 18:30:00 UTC".to_string(),
              action_type: "Clean Global".to_string(),
              bytes_reclaimed: 1024,
              files_cleaned: 10,
              targets: vec!["cargo".to_string(), "npm".to_string()],
          });

          let serialized = serde_json::to_string(&log).unwrap();
          let deserialized: HistoryLog = serde_json::from_str(&serialized).unwrap();
          assert_eq!(deserialized.entries.len(), 1);
          assert_eq!(deserialized.entries[0].bytes_reclaimed, 1024);
      }
  }
  ```

  And declare `mod history;` at the top of [src/main.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/main.rs) (around line 12):
  ```rust
  mod cache;
  mod project_scan;
  mod utils;
  mod history;
  ```

- [ ] **Step 2: Run test to verify compile failure**

  Run: `cargo test`
  Expected: Compile error: `HistoryLog` and `HistoryEntry` are not defined.

- [ ] **Step 3: Write implementation**

  Implement the history logic in [src/history.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/history.rs):
  ```rust
  use serde::{Serialize, Deserialize};
  use std::fs::{create_dir_all, File};
  use std::io::{Read, Write};
  use std::path::PathBuf;
  use home::home_dir;

  #[derive(Debug, Serialize, Deserialize, Clone)]
  pub struct HistoryEntry {
      pub timestamp: String,
      pub action_type: String,
      pub bytes_reclaimed: u64,
      pub files_cleaned: u64,
      pub targets: Vec<String>,
  }

  #[derive(Debug, Serialize, Deserialize, Clone, Default)]
  pub struct HistoryLog {
      pub entries: Vec<HistoryEntry>,
  }

  pub fn get_history_path() -> Option<PathBuf> {
      let home = home_dir()?;
      Some(home.join(".local/share/dustoff/history.json"))
  }

  pub fn load_history() -> HistoryLog {
      let path = match get_history_path() {
          Some(p) => p,
          None => return HistoryLog::default(),
      };
      if !path.exists() {
          return HistoryLog::default();
      }
      let mut file = match File::open(&path) {
          Ok(f) => f,
          Err(_) => return HistoryLog::default(),
      };
      let mut contents = String::new();
      if file.read_to_string(&mut contents).is_err() {
          return HistoryLog::default();
      }
      serde_json::from_str(&contents).unwrap_or_default()
  }

  pub fn save_history(log: &HistoryLog) -> std::io::Result<()> {
      let path = get_history_path()
          .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "Home directory not found"))?;
      if let Some(parent) = path.parent() {
          create_dir_all(parent)?;
      }
      let serialized = serde_json::to_string_pretty(log)?;
      let mut file = File::create(path)?;
      file.write_all(serialized.as_bytes())?;
      Ok(())
  }

  pub fn append_history_entry(entry: HistoryEntry) {
      let mut log = load_history();
      log.entries.push(entry);
      let _ = save_history(&log);
  }
  ```

- [ ] **Step 4: Run test to verify it passes**

  Run: `cargo test`
  Expected: PASS

- [ ] **Step 5: Commit**

  Run:
  ```bash
  git add src/history.rs src/main.rs
  git commit -m "feat: implement history schema and load/save operations with tests"
  ```

---

### Task 3: CLI Commands & Clean Hook Integration

**Files:**
* Modify: [src/main.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/main.rs)

**Interfaces:**
* Consumes: `append_history_entry`, `HistoryEntry` from `src/history.rs`

- [ ] **Step 1: Register History command in commands list**

  Add variant to `enum Commands` in [src/main.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/main.rs) (around line 109):
  ```rust
      /// View history of cleanup operations and space reclaimed
      History,
  ```

- [ ] **Step 2: Add matching branch in main()**

  In `main()` in [src/main.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/main.rs) (around line 125):
  ```rust
          Commands::History => {
              run_history()?;
          }
  ```

- [ ] **Step 3: Implement `run_history()`**

  Add the `run_history()` function to the end of [src/main.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/main.rs) (around line 580):
  ```rust
  fn run_history() -> Result<()> {
      print_logo();
      let log = history::load_history();
      if log.entries.is_empty() {
          println!("{}", "No cleanup history found.".yellow());
          return Ok(());
      }

      println!("{}", "DUSTOFF - Cleanup History Log".bold().cyan());
      println!("{}", "=".repeat(95).cyan());
      println!(
          "{:<22} {:<15} {:<15} {:<15} {:<20}",
          "Date & Time".bold(),
          "Action".bold(),
          "Files Cleaned".bold(),
          "Size Reclaimed".bold(),
          "Targets Affected".bold()
      );
      println!("{}", "-".repeat(95));

      let mut total_runs = 0;
      let mut total_files = 0;
      let mut total_bytes = 0;

      for entry in &log.entries {
          let targets_str = entry.targets.join(", ");
          let targets_truncated = if targets_str.len() > 20 {
              format!("{}...", &targets_str[..17])
          } else {
              targets_str
          };

          println!(
              "{:<22} {:<15} {:<15} {:<15} {:<20}",
              entry.timestamp.green(),
              entry.action_type.cyan(),
              entry.files_cleaned,
              format_size(entry.bytes_reclaimed).yellow(),
              targets_truncated.dimmed()
          );
          total_runs += 1;
          total_files += entry.files_cleaned;
          total_bytes += entry.bytes_reclaimed;
      }

      println!("{}", "=".repeat(95));
      println!(
          "{}: {} | {}: {} | {}: {}",
          "Total Clean Runs".bold().cyan(),
          total_runs,
          "Total Files Cleared".bold().cyan(),
          total_files,
          "Total Reclaimed All-Time".bold().yellow(),
          format_size(total_bytes).bold().yellow()
      );

      Ok(())
  }
  ```

- [ ] **Step 4: Integrate logging hooks**

  * Hook in `run_global_clean()` (around line 465):
    Right before `if !dry_run { println!("\n{}", "Cleanup complete! All selected caches have been cleaned.".green().bold()); }` add:
    ```rust
    if !dry_run && total_bytes > 0 {
        let timestamp = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
        let targets = results.iter().map(|(spec, _, _)| spec.name.to_string()).collect();
        let entry = history::HistoryEntry {
            timestamp,
            action_type: "Clean Global".to_string(),
            bytes_reclaimed: total_bytes,
            files_cleaned: total_files,
            targets,
        };
        history::append_history_entry(entry);
    }
    ```

  * Hook in `run_project_clean()` (around line 574):
    Right before `if !dry_run { println!("\n{}", "Cleanup complete! All local project caches have been removed.".green().bold()); }` add:
    ```rust
    if !dry_run && total_bytes > 0 {
        let timestamp = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
        let targets = project_caches.iter().map(|c| c.name.clone()).collect();
        let entry = history::HistoryEntry {
            timestamp,
            action_type: "Clean Local".to_string(),
            bytes_reclaimed: total_bytes,
            files_cleaned: total_files,
            targets,
        };
        history::append_history_entry(entry);
    }
    ```

- [ ] **Step 5: Verify build & run tests**

  Run: `cargo test`
  Expected: PASS

  Run: `cargo build`
  Expected: DEV build compiles without warnings.

- [ ] **Step 6: Commit**

  Run:
  ```bash
  git add src/main.rs
  git commit -m "feat: hook clean subcommands to write to history database"
  ```
