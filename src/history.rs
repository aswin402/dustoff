use home::home_dir;
use serde::{Deserialize, Serialize};
use std::fs::{create_dir_all, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Upper bound on stored entries so the JSON log cannot grow unboundedly.
const MAX_HISTORY_ENTRIES: usize = 500;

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

/// Resolves the history file location: `$XDG_DATA_HOME/dustoff/history.json`,
/// falling back to `~/.local/share/dustoff/history.json`.
pub fn get_history_path() -> Option<PathBuf> {
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| home_dir().map(|home| home.join(".local/share")))?;
    Some(data_home.join("dustoff").join("history.json"))
}

pub fn load_history() -> HistoryLog {
    match get_history_path() {
        Some(path) => load_history_from(&path),
        None => HistoryLog::default(),
    }
}

pub fn load_history_from(path: &Path) -> HistoryLog {
    if !path.exists() {
        return HistoryLog::default();
    }
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return HistoryLog::default(),
    };
    let mut contents = String::new();
    if file.read_to_string(&mut contents).is_err() {
        return HistoryLog::default();
    }
    match serde_json::from_str(&contents) {
        Ok(log) => log,
        Err(err) => {
            // Never silently destroy stats we cannot read: move the corrupt
            // file aside and start a fresh log.
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let backup = path.with_extension(format!("json.corrupt-{stamp}"));
            eprintln!(
                "Warning: history file {} is corrupt ({}); backing it up to {}",
                path.display(),
                err,
                backup.display()
            );
            let _ = std::fs::rename(path, &backup);
            HistoryLog::default()
        }
    }
}

pub fn save_history_to(path: &Path, log: &HistoryLog) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        create_dir_all(parent)?;
    }
    let serialized = serde_json::to_string_pretty(log)?;
    let mut file = File::create(path)?;
    file.write_all(serialized.as_bytes())?;
    Ok(())
}

pub fn append_history_entry(entry: HistoryEntry) {
    if let Some(path) = get_history_path() {
        append_history_entry_to(&path, entry);
    }
}

fn append_history_entry_to(path: &Path, entry: HistoryEntry) {
    let mut log = load_history_from(path);
    log.entries.push(entry);
    if log.entries.len() > MAX_HISTORY_ENTRIES {
        let excess = log.entries.len() - MAX_HISTORY_ENTRIES;
        log.entries.drain(0..excess);
    }
    let _ = save_history_to(path, &log);
}
#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entry() -> HistoryEntry {
        HistoryEntry {
            timestamp: "2026-06-22 18:30:00 UTC".to_string(),
            action_type: "Clean Global".to_string(),
            bytes_reclaimed: 1024,
            files_cleaned: 10,
            targets: vec!["cargo".to_string(), "npm".to_string()],
        }
    }

    #[test]
    fn test_history_serialization() {
        let mut log = HistoryLog::default();
        log.entries.push(sample_entry());

        let serialized = serde_json::to_string(&log).unwrap();
        let deserialized: HistoryLog = serde_json::from_str(&serialized).unwrap();
        assert_eq!(deserialized.entries.len(), 1);
        assert_eq!(deserialized.entries[0].bytes_reclaimed, 1024);
    }

    #[test]
    fn test_corrupt_history_is_backed_up_not_destroyed() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("history.json");
        std::fs::write(&path, "{not valid json").unwrap();

        let log = load_history_from(&path);

        assert!(log.entries.is_empty());
        assert!(!path.exists(), "corrupt file must be moved aside");
        let backups: Vec<_> = std::fs::read_dir(temp.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".corrupt-"))
            .collect();
        assert_eq!(backups.len(), 1, "exactly one corrupt backup expected");
    }

    #[test]
    fn test_round_trip_via_file_helpers() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("nested").join("history.json");

        let mut log = HistoryLog::default();
        log.entries.push(sample_entry());
        save_history_to(&path, &log).unwrap();

        let loaded = load_history_from(&path);
        assert_eq!(loaded.entries.len(), 1);
        assert_eq!(loaded.entries[0].targets, vec!["cargo", "npm"]);
    }

    #[test]
    fn test_append_caps_entry_count() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("history.json");

        for i in 0..(MAX_HISTORY_ENTRIES + 50) {
            let mut entry = sample_entry();
            entry.bytes_reclaimed = i as u64;
            append_history_entry_to(&path, entry);
        }

        let log = load_history_from(&path);
        assert_eq!(log.entries.len(), MAX_HISTORY_ENTRIES);
        // Oldest entries were dropped: first kept entry is the 50th pushed.
        assert_eq!(log.entries[0].bytes_reclaimed, 50);
        assert_eq!(
            log.entries.last().unwrap().bytes_reclaimed,
            (MAX_HISTORY_ENTRIES + 49) as u64
        );
    }
}
