# Design Spec: Configuration Files Support (.dustoff.toml) ⚙️

This specification details how `dustoff` will support global and local TOML configuration files to allow developers to configure custom caches and directories.

---

## 1. Overview & Goals

Developers often need to sweep custom build folders that are unique to their project or toolchain (e.g. `dist/`, `tmp_build/`) which are not included in the standard default clean lists. We want to support:
1. **Global Configuration (`~/.config/dustoff/config.toml`)**: For defining custom global cache managers.
2. **Local Configuration (`.dustoff.toml` in project roots)**: For specifying custom project-level directory paths to scan and clean.

### Goals:
* Support standard TOML configuration format.
* Append custom global caches defined in global configs to the default `CacheSpec` list.
* Dynamically scan local `.dustoff.toml` files during recursive workspace crawls and automatically add them to target matches with pruning rules.

---

## 2. Detailed Design

### A. Dependencies Update in [Cargo.toml](file:///home/aswin/programming/vscode/myProjects/dustoff/Cargo.toml)
We will add `toml` for parsing:
```toml
toml = "0.8"
```

### B. Configuration File Schema & Loader in [src/config.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/config.rs)
Create a new file `src/config.rs` to parse configuration layouts:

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

### C. Integrating Custom Global Caches in [src/cache.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/cache.rs)
In `get_cache_specs()`, load the global config and parse paths:
```rust
    let global_config = crate::config::load_global_config();
    if let Some(custom_caches) = global_config.global_caches {
        for custom in custom_caches {
            let paths: Vec<PathBuf> = custom.paths
                .iter()
                .filter_map(|p| resolve_path(p))
                .collect();
            
            // Leak strings to static references since CacheSpec expects static lifetimes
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

### D. Integrating Local Configs in [src/project_scan.rs](file:///home/aswin/programming/vscode/myProjects/dustoff/src/project_scan.rs)
In `scan_project_caches()`, check for `.dustoff.toml` files:
```rust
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
                    return false; // Prune recursion!
                }
            }
        }
```

---

## 3. Verification Plan

### Test Scenarios:
1. **Mock TOML Validation**: Write unit tests in `src/config.rs` validating that valid and invalid TOML inputs for `GlobalConfig` and `LocalConfig` are handled correctly.
2. **Global Custom Spec**: Create a mock global `config.toml` registering a custom spec named `"my_custom_cache"` and check if it gets populated in `get_cache_specs()`.
3. **Local .dustoff.toml Crawl**: Create a temporary directory structure containing a `.dustoff.toml` file mapping `["dist", "tmp_build"]` along with corresponding directories. Run workspace scanner on it and verify that it matches these folders as `ProjectCache` targets with type `"Custom"`.
