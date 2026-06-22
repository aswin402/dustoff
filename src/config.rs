use home::home_dir;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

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
