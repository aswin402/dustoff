use home::home_dir;
use std::fs::{remove_dir_all, remove_file, set_permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct CacheSpec {
    pub name: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub paths: Vec<PathBuf>,
}

/// Helper to resolve a tilde path (~/...) to absolute path in home directory.
fn resolve_path(relative_path: &str) -> Option<PathBuf> {
    let home = home_dir()?;
    if relative_path == "~" {
        return Some(home);
    }
    if relative_path.starts_with("~/") {
        return Some(home.join(&relative_path[2..]));
    }
    Some(PathBuf::from(relative_path))
}

/// Returns the standard list of system-wide developer caches.
pub fn get_cache_specs() -> Vec<CacheSpec> {
    let mut specs = Vec::new();

    // 1. Rust / Cargo Cache
    let cargo_paths = vec![
        resolve_path("~/.cargo/registry/cache"),
        resolve_path("~/.cargo/registry/src"),
        resolve_path("~/.cargo/git/db"),
    ];
    specs.push(CacheSpec {
        name: "cargo",
        label: "Rust / Cargo Cache",
        description: "Cargo package registries cache, git databases, and extracted sources",
        paths: cargo_paths.into_iter().filter_map(|p| p).collect(),
    });

    // 2. Node.js / npm Cache
    let npm_paths = vec![resolve_path("~/.npm/_cacache")];
    specs.push(CacheSpec {
        name: "npm",
        label: "Node.js / npm Cache",
        description: "Global npm package caching directory",
        paths: npm_paths.into_iter().filter_map(|p| p).collect(),
    });

    // 3. Bun Cache
    let bun_paths = vec![resolve_path("~/.bun/install/cache")];
    specs.push(CacheSpec {
        name: "bun",
        label: "Bun Cache",
        description: "Bun's global install dependency cache",
        paths: bun_paths.into_iter().filter_map(|p| p).collect(),
    });

    // 4. Yarn Cache
    let yarn_paths = vec![
        resolve_path("~/.cache/yarn"),
        resolve_path("~/.yarn/berry/cache"),
    ];
    specs.push(CacheSpec {
        name: "yarn",
        label: "Yarn Cache",
        description: "Yarn v1 and modern Berry offline dependency caches",
        paths: yarn_paths.into_iter().filter_map(|p| p).collect(),
    });

    // 5. pnpm Cache
    let pnpm_paths = vec![
        resolve_path("~/.local/share/pnpm/store"),
        resolve_path("~/.pnpm-store"),
    ];
    specs.push(CacheSpec {
        name: "pnpm",
        label: "pnpm Store",
        description: "pnpm global content-addressable dependency store",
        paths: pnpm_paths.into_iter().filter_map(|p| p).collect(),
    });

    // 6. Python / pip Cache
    let pip_paths = vec![resolve_path("~/.cache/pip")];
    specs.push(CacheSpec {
        name: "pip",
        label: "Python / pip Cache",
        description: "Global pip HTTP and wheel cache",
        paths: pip_paths.into_iter().filter_map(|p| p).collect(),
    });

    // 7. Go Cache
    let go_paths = vec![
        resolve_path("~/.cache/go-build"),
        resolve_path("~/go/pkg/mod"),
    ];
    specs.push(CacheSpec {
        name: "go",
        label: "Go Cache & Modules",
        description: "Go build cache and read-only module package repository",
        paths: go_paths.into_iter().filter_map(|p| p).collect(),
    });

    // 8. Gradle Cache
    let gradle_paths = vec![resolve_path("~/.gradle/caches")];
    specs.push(CacheSpec {
        name: "gradle",
        label: "Gradle Cache",
        description: "Gradle wrapper distributions and dependency caches",
        paths: gradle_paths.into_iter().filter_map(|p| p).collect(),
    });

    // 9. Maven Cache (Local Repository)
    let maven_paths = vec![resolve_path("~/.m2/repository")];
    specs.push(CacheSpec {
        name: "maven",
        label: "Maven Repository",
        description: "Local Maven dependency artifact repository (~/.m2/repository)",
        paths: maven_paths.into_iter().filter_map(|p| p).collect(),
    });
    specs.push(CacheSpec {
        name: "docker",
        label: "Docker / Podman Cache",
        description: "Docker/Podman unused images, containers, volumes, and build caches",
        paths: vec![],
    });

    let global_config = crate::config::load_global_config();
    if let Some(custom_caches) = global_config.global_caches {
        for custom in custom_caches {
            let paths: Vec<PathBuf> = custom
                .paths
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

    specs
}

/// Calculate file count and total size (bytes) for a cache spec, optionally filtering by cutoff.
pub fn get_spec_stats(spec: &CacheSpec, cutoff: Option<SystemTime>) -> (u64, u64) {
    if spec.name == "docker" {
        return get_docker_stats();
    }

    let mut total_files = 0;
    let mut total_bytes = 0;

    for path in &spec.paths {
        let (files, bytes) = get_path_stats(path, cutoff);
        total_files += files;
        total_bytes += bytes;
    }

    (total_files, total_bytes)
}

/// Recurse path and get count/bytes, filtering by cutoff.
pub fn get_path_stats(path: &Path, cutoff: Option<SystemTime>) -> (u64, u64) {
    if !path.exists() {
        return (0, 0);
    }

    let mut total_bytes = 0;
    let mut file_count = 0;

    for entry in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            let metadata = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };

            if let Some(cutoff_time) = cutoff {
                let modified = metadata.modified().unwrap_or(SystemTime::now());
                if modified > cutoff_time {
                    continue; // Skip files newer than the cutoff duration
                }
            }

            total_bytes += metadata.len();
            file_count += 1;
        }
    }

    (file_count, total_bytes)
}

/// Recursively force remove directory by changing permissions to writeable first.
pub fn remove_dir_all_force(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        return Ok(());
    }

    // Set write permissions recursively to handle read-only caches (like Go pkg/mod)
    for entry in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
        let p = entry.path();
        if let Ok(metadata) = p.metadata() {
            let mut perms = metadata.permissions();
            if perms.readonly() {
                #[cfg(unix)]
                perms.set_mode(0o777);
                #[cfg(not(unix))]
                perms.set_readonly(false);
                let _ = set_permissions(p, perms);
            }
        }
    }

    remove_dir_all(path)
}

/// Cleans files in a cache path, obeying the cutoff time and dry_run flag.
/// Returns (files_deleted, bytes_deleted).
pub fn clean_cache_path(
    path: &Path,
    cutoff: Option<SystemTime>,
    dry_run: bool,
) -> std::io::Result<(u64, u64)> {
    if !path.exists() {
        return Ok((0, 0));
    }

    // If there is no cutoff, we can wipe the entire directory
    if cutoff.is_none() {
        let (files, bytes) = get_path_stats(path, None);
        if !dry_run {
            remove_dir_all_force(path)?;
        }
        return Ok((files, bytes));
    }

    let cutoff_time = cutoff.unwrap();
    let mut files_deleted = 0;
    let mut bytes_deleted = 0;
    let mut files_to_delete = Vec::new();

    // Walk and collect matching files
    for entry in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            let p = entry.path().to_path_buf();
            if let Ok(metadata) = p.metadata() {
                let modified = metadata.modified().unwrap_or(SystemTime::now());
                if modified <= cutoff_time {
                    files_to_delete.push((p, metadata.len()));
                }
            }
        }
    }

    // Delete files
    for (file_path, file_size) in &files_to_delete {
        bytes_deleted += file_size;
        files_deleted += 1;

        if !dry_run {
            if let Ok(metadata) = file_path.metadata() {
                let mut perms = metadata.permissions();
                if perms.readonly() {
                    #[cfg(unix)]
                    perms.set_mode(0o666);
                    #[cfg(not(unix))]
                    perms.set_readonly(false);
                    let _ = set_permissions(file_path, perms);
                }
            }
            remove_file(file_path)?;
        }
    }

    // Recursively clean empty directories bottom-up
    if !dry_run && !files_to_delete.is_empty() {
        let _ = clean_empty_dirs(path);
    }

    Ok((files_deleted, bytes_deleted))
}

/// Recursively delete empty directories.
fn clean_empty_dirs(path: &Path) -> std::io::Result<()> {
    if !path.is_dir() {
        return Ok(());
    }

    let mut entries = std::fs::read_dir(path)?;
    if entries.next().is_none() {
        // Directory is empty, delete it
        if let Ok(metadata) = path.metadata() {
            let mut perms = metadata.permissions();
            if perms.readonly() {
                #[cfg(unix)]
                perms.set_mode(0o777);
                #[cfg(not(unix))]
                perms.set_readonly(false);
                let _ = set_permissions(path, perms);
            }
        }
        let _ = std::fs::remove_dir(path);
        return Ok(());
    }

    // Iterate again to recurse into subdirectories
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        let entry_path = entry.path();
        if entry_path.is_dir() {
            clean_empty_dirs(&entry_path)?;
        }
    }

    // Check again after cleaning subdirectories
    let mut entries = std::fs::read_dir(path)?;
    if entries.next().is_none() {
        let _ = std::fs::remove_dir(path);
    }

    Ok(())
}

/// Helper to parse standard docker system df tab-separated output.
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

/// Queries local Docker or Podman CLI systems for cache usage.
pub fn get_docker_stats() -> (u64, u64) {
    use std::process::Command;

    // Check docker first
    let output = Command::new("docker")
        .args(&[
            "system",
            "df",
            "--format",
            "{{.Type}}\t{{.Reclaimable}}\t{{.TotalCount}}",
        ])
        .output();

    if let Ok(out) = output {
        if out.status.success() {
            if let Ok(stdout) = String::from_utf8(out.stdout) {
                return parse_docker_df_output(&stdout);
            }
        }
    }

    // Try podman fallback
    let output = Command::new("podman")
        .args(&[
            "system",
            "df",
            "--format",
            "{{.Type}}\t{{.Reclaimable}}\t{{.TotalCount}}",
        ])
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

/// Cleans unused container images, volumes, containers, and build cache.
pub fn clean_docker_cache(dry_run: bool) -> std::io::Result<(u64, u64)> {
    let (items, bytes) = get_docker_stats();
    if bytes == 0 {
        return Ok((0, 0));
    }

    if dry_run {
        return Ok((items, bytes));
    }

    use std::process::Command;

    // Check if docker CLI is available and functional
    let docker_check = Command::new("docker").args(&["system", "df"]).output();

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
        // Fallback or verify podman
        let podman_check = Command::new("podman").args(&["system", "df"]).output();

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_docker_df_output() {
        let sample = "Images\t2.096GB (24%)\t11\nContainers\t0B (0%)\t1\nLocal Volumes\t16.4GB (99%)\t9\nBuild Cache\t35.76MB\t41\n";
        let (items, bytes) = parse_docker_df_output(sample);
        assert_eq!(items, 62);
        assert_eq!(bytes, 19897425853);
    }
}
