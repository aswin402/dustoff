use anyhow::{bail, Context, Result};
use home::home_dir;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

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
    match try_load_global_config(&path) {
        Ok(config) => config,
        Err(err) => {
            eprintln!("Warning: {}", err);
            GlobalConfig::default()
        }
    }
}

pub fn try_load_global_config(path: &Path) -> Result<GlobalConfig> {
    if !path.exists() {
        return Ok(GlobalConfig::default());
    }
    let mut file = File::open(path)
        .with_context(|| format!("failed to open global config at {}", path.display()))?;
    let mut contents = String::new();
    file.read_to_string(&mut contents)
        .with_context(|| format!("failed to read global config at {}", path.display()))?;
    let config: GlobalConfig = toml::from_str(&contents)
        .with_context(|| format!("failed to parse global config at {}", path.display()))?;
    validate_global_config(&config)?;
    Ok(config)
}

pub fn load_local_config(path: &Path) -> LocalConfig {
    match try_load_local_config(path) {
        Ok(config) => config,
        Err(err) => {
            eprintln!("Warning: {}", err);
            LocalConfig::default()
        }
    }
}

pub fn try_load_local_config(path: &Path) -> Result<LocalConfig> {
    if !path.exists() {
        return Ok(LocalConfig::default());
    }
    let mut file = File::open(path)
        .with_context(|| format!("failed to open local config at {}", path.display()))?;
    let mut contents = String::new();
    file.read_to_string(&mut contents)
        .with_context(|| format!("failed to read local config at {}", path.display()))?;
    let config: LocalConfig = toml::from_str(&contents)
        .with_context(|| format!("failed to parse local config at {}", path.display()))?;
    validate_local_config(&config)?;
    Ok(config)
}

fn validate_global_config(config: &GlobalConfig) -> Result<()> {
    let Some(caches) = &config.global_caches else {
        return Ok(());
    };

    let reserved = [
        "cargo", "npm", "bun", "yarn", "pnpm", "pip", "go", "gradle", "maven", "docker",
    ];
    let mut seen = HashSet::new();

    for cache in caches {
        let name = cache.name.trim();
        if name.is_empty() {
            bail!("empty global cache name");
        }
        if reserved.contains(&name) {
            bail!("reserved global cache name: {}", name);
        }
        if !seen.insert(name.to_string()) {
            bail!("duplicate global cache name: {}", name);
        }
        if cache.label.trim().is_empty() {
            bail!("empty label for global cache: {}", name);
        }
        if cache.description.trim().is_empty() {
            bail!("empty description for global cache: {}", name);
        }
        if cache.paths.is_empty() {
            bail!("global cache {} has no paths", name);
        }
        for path in &cache.paths {
            if path.trim().is_empty() {
                bail!("empty path for global cache: {}", name);
            }
        }
    }

    Ok(())
}

fn validate_local_config(config: &LocalConfig) -> Result<()> {
    let Some(dirs) = &config.clean_directories else {
        return Ok(());
    };

    let mut seen = HashSet::new();
    for dir in dirs {
        let dir = dir.trim();
        if !is_valid_clean_directory(dir) {
            bail!("invalid clean directory: {}", dir);
        }
        if !seen.insert(dir.to_string()) {
            bail!("duplicate clean directory: {}", dir);
        }
    }

    Ok(())
}

fn is_valid_clean_directory(dir: &str) -> bool {
    if dir.is_empty() || dir == "." || dir == ".." {
        return false;
    }

    let path = Path::new(dir);
    if path.is_absolute() {
        return false;
    }

    let mut components = path.components();
    let Some(Component::Normal(_)) = components.next() else {
        return false;
    };
    components.next().is_none()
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

    #[test]
    fn test_try_load_local_config_reports_invalid_toml() {
        let temp = std::env::temp_dir().join("dustoff_bad_local_config.toml");
        std::fs::write(&temp, "clean_directories = [").unwrap();

        let err = try_load_local_config(&temp).unwrap_err();
        assert!(err.to_string().contains("failed to parse local config"));

        let _ = std::fs::remove_file(temp);
    }

    #[test]
    fn test_try_load_global_config_rejects_duplicate_cache_names() {
        let temp = std::env::temp_dir().join("dustoff_duplicate_global_config.toml");
        std::fs::write(
            &temp,
            r#"
                [[global_caches]]
                name = "custom"
                label = "Custom A"
                description = "First custom cache"
                paths = ["~/a"]

                [[global_caches]]
                name = "custom"
                label = "Custom B"
                description = "Second custom cache"
                paths = ["~/b"]
            "#,
        )
        .unwrap();

        let err = try_load_global_config(&temp).unwrap_err();
        assert!(err.to_string().contains("duplicate global cache name"));

        let _ = std::fs::remove_file(temp);
    }

    #[test]
    fn test_try_load_global_config_rejects_reserved_cache_name() {
        let temp = std::env::temp_dir().join("dustoff_reserved_global_config.toml");
        std::fs::write(
            &temp,
            r#"
                [[global_caches]]
                name = "docker"
                label = "Docker Override"
                description = "Should not shadow built-in docker cache"
                paths = ["~/docker"]
            "#,
        )
        .unwrap();

        let err = try_load_global_config(&temp).unwrap_err();
        assert!(err.to_string().contains("reserved global cache name"));

        let _ = std::fs::remove_file(temp);
    }

    #[test]
    fn test_try_load_global_config_rejects_empty_path() {
        let temp = std::env::temp_dir().join("dustoff_empty_path_global_config.toml");
        std::fs::write(
            &temp,
            r#"
                [[global_caches]]
                name = "custom"
                label = "Custom Cache"
                description = "Bad custom cache"
                paths = [""]
            "#,
        )
        .unwrap();

        let err = try_load_global_config(&temp).unwrap_err();
        assert!(err.to_string().contains("empty path"));

        let _ = std::fs::remove_file(temp);
    }

    #[test]
    fn test_try_load_local_config_rejects_duplicate_clean_directories() {
        let temp = std::env::temp_dir().join("dustoff_duplicate_local_config.toml");
        std::fs::write(&temp, r#"clean_directories = ["dist", "dist"]"#).unwrap();

        let err = try_load_local_config(&temp).unwrap_err();
        assert!(err.to_string().contains("duplicate clean directory"));

        let _ = std::fs::remove_file(temp);
    }

    #[test]
    fn test_try_load_local_config_rejects_path_like_clean_directory() {
        let temp = std::env::temp_dir().join("dustoff_path_like_local_config.toml");
        std::fs::write(&temp, r#"clean_directories = ["../dist"]"#).unwrap();

        let err = try_load_local_config(&temp).unwrap_err();
        assert!(err.to_string().contains("invalid clean directory"));

        let _ = std::fs::remove_file(temp);
    }
}
