use home::home_dir;
use serde::{Deserialize, Serialize};
use std::fs::{create_dir_all, File};
use std::io::{Read, Write};
use std::path::PathBuf;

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
    let path = get_history_path().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, "Home directory not found")
    })?;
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
