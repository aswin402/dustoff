# Design Spec: Cleanup History Log 📋

This specification details how `dustoff` will track, record, and display historical data of disk space reclamation runs.

---

## 1. Overview & Goals

As developers use `dustoff` over time, it is useful to track how much cumulative SSD disk space has been saved. We want to record every successful cleaning operation (non-dry-run) into a global user-level JSON database and display these statistics in a neat terminal table using a new subcommand: `dustoff history`.

### Goals:
* Record cleanup sessions including timestamps, run type (Global or Local), targets, file counts, and reclaimed bytes.
* Save logs globally in `~/.local/share/dustoff/history.json`.
* Render a formatted table of recent clean operations.
* Calculate and display cumulative all-time metrics.

---

## 2. Detailed Design

### A. Dependencies Update in [Cargo.toml](file:///home/aswin/programming/vscode/myProjects/dustoff/Cargo.toml)
We will add `serde`, `serde_json`, and `chrono` to parse and serialize history database files:
```toml
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
chrono = { version = "0.4", default-features = false, features = ["clock", "std"] }
```

### B. History Data Model & I/O in [src/history.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/history.rs)
Create a new file `src/history.rs` to manage the schema and reads/writes:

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

### C. CLI Integration in [src/main.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/main.rs)
1. Add `src/history.rs` as `mod history;` to `src/main.rs`.
2. Register `History` subcommand:
   ```rust
   #[derive(Subcommand)]
   enum Commands {
       // ...
       /// View history of cleanup operations and space reclaimed
       History,
   }
   ```
3. Map subcommand in `main()`:
   ```rust
   Commands::History => {
       run_history()?;
   }
   ```
4. Implement `run_history()`:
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

5. Record successful clean runs:
   * **Global Clean**: At the end of `run_global_clean()`, if `!dry_run` and `total_bytes > 0`, format timestamp via `chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string()` and call `append_history_entry()`.
   * **Local Clean**: At the end of `run_project_clean()`, if `!dry_run` and `total_bytes > 0`, do the same.

---

## 3. Verification Plan

### Test Scenarios:
1. **Empty History**: Run `cargo run -- history` on a clean machine (without `history.json` file) and verify it prints `"No cleanup history found."` without crashing.
2. **Perform Deletion**: Run a cleanup (e.g. `cargo run -- clean --docker` or standard global clean). Verify that it deletes successfully.
3. **Verify Entry**: Run `cargo run -- history` and verify that the clean operation appears in the table with correct timestamp, files count, bytes reclaimed, and list of targets.
4. **All-Time Summary**: Verify the cumulative all-time metrics are calculated and displayed correctly at the bottom of the table.
