use home::home_dir;
use std::fs::{remove_dir, remove_dir_all, remove_file, set_permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct CacheSpec {
    pub name: String,
    pub label: String,
    pub description: String,
    pub paths: Vec<PathBuf>,
}

impl CacheSpec {
    fn new(name: &str, label: &str, description: &str, paths: Vec<PathBuf>) -> Self {
        Self {
            name: name.to_string(),
            label: label.to_string(),
            description: description.to_string(),
            paths,
        }
    }
}

/// Helper to resolve a tilde path (~/...) to absolute path in home directory.
fn resolve_path(relative_path: &str) -> Option<PathBuf> {
    let home = home_dir()?;
    if relative_path == "~" {
        return Some(home);
    }
    if let Some(stripped) = relative_path.strip_prefix("~/") {
        return Some(home.join(stripped));
    }
    Some(PathBuf::from(relative_path))
}

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn path_from_env_or_default(
    env_base: Option<PathBuf>,
    default_path: &str,
    suffix: &[&str],
) -> Option<PathBuf> {
    if let Some(mut path) = env_base {
        for component in suffix {
            path.push(component);
        }
        return Some(path);
    }
    resolve_path(default_path)
}

#[cfg(unix)]
fn owner_writable_mode(current: u32, is_dir: bool) -> u32 {
    if is_dir {
        current | 0o700
    } else {
        current | 0o600
    }
}

/// Returns the standard list of system-wide developer caches.
pub fn get_cache_specs() -> Vec<CacheSpec> {
    let mut specs = Vec::new();

    // 1. Rust / Cargo Cache
    let cargo_home = env_path("CARGO_HOME");
    let cargo_paths = vec![
        path_from_env_or_default(
            cargo_home.clone(),
            "~/.cargo/registry/cache",
            &["registry", "cache"],
        ),
        path_from_env_or_default(
            cargo_home.clone(),
            "~/.cargo/registry/src",
            &["registry", "src"],
        ),
        path_from_env_or_default(cargo_home, "~/.cargo/git/db", &["git", "db"]),
    ];
    specs.push(CacheSpec::new(
        "cargo",
        "Rust / Cargo Cache",
        "Cargo package registries cache, git databases, and extracted sources",
        cargo_paths.into_iter().flatten().collect(),
    ));

    // npm reads lowercase `npm_config_*` env vars on Linux; keep the uppercase
    // spelling as a secondary fallback.
    let npm_cache = env_path("npm_config_cache").or_else(|| env_path("NPM_CONFIG_CACHE"));
    let npm_paths = vec![path_from_env_or_default(npm_cache, "~/.npm/_cacache", &[])];
    specs.push(CacheSpec::new(
        "npm",
        "Node.js / npm Cache",
        "Global npm package caching directory",
        npm_paths.into_iter().flatten().collect(),
    ));

    // 3. Bun Cache
    let bun_paths = vec![path_from_env_or_default(
        env_path("BUN_INSTALL"),
        "~/.bun/install/cache",
        &["install", "cache"],
    )];
    specs.push(CacheSpec::new(
        "bun",
        "Bun Cache",
        "Bun's global install dependency cache",
        bun_paths.into_iter().flatten().collect(),
    ));

    // 4. Yarn Cache
    let yarn_paths = vec![
        path_from_env_or_default(env_path("YARN_CACHE_FOLDER"), "~/.cache/yarn", &[]),
        resolve_path("~/.yarn/berry/cache"),
    ];
    specs.push(CacheSpec::new(
        "yarn",
        "Yarn Cache",
        "Yarn v1 and modern Berry offline dependency caches",
        yarn_paths.into_iter().flatten().collect(),
    ));

    // 5. pnpm Cache
    let pnpm_paths = vec![
        resolve_path("~/.local/share/pnpm/store"),
        resolve_path("~/.pnpm-store"),
    ];
    specs.push(CacheSpec::new(
        "pnpm",
        "pnpm Store",
        "pnpm global content-addressable dependency store",
        pnpm_paths.into_iter().flatten().collect(),
    ));

    // 6. Python / pip Cache
    let pip_paths = vec![path_from_env_or_default(
        env_path("PIP_CACHE_DIR"),
        "~/.cache/pip",
        &[],
    )];
    specs.push(CacheSpec::new(
        "pip",
        "Python / pip Cache",
        "Global pip HTTP and wheel cache",
        pip_paths.into_iter().flatten().collect(),
    ));

    // 7. Go Cache
    let go_paths = vec![
        path_from_env_or_default(env_path("GOCACHE"), "~/.cache/go-build", &[]),
        path_from_env_or_default(env_path("GOMODCACHE"), "~/go/pkg/mod", &[]),
    ];
    specs.push(CacheSpec::new(
        "go",
        "Go Cache & Modules",
        "Go build cache and read-only module package repository",
        go_paths.into_iter().flatten().collect(),
    ));

    // 8. Gradle Cache
    let gradle_paths = vec![path_from_env_or_default(
        env_path("GRADLE_USER_HOME"),
        "~/.gradle/caches",
        &["caches"],
    )];
    specs.push(CacheSpec::new(
        "gradle",
        "Gradle Cache",
        "Gradle wrapper distributions and dependency caches",
        gradle_paths.into_iter().flatten().collect(),
    ));

    // 9. Maven Cache (Local Repository)
    let maven_paths = vec![resolve_path("~/.m2/repository")];
    specs.push(CacheSpec::new(
        "maven",
        "Maven Repository",
        "Local Maven dependency artifact repository (~/.m2/repository)",
        maven_paths.into_iter().flatten().collect(),
    ));
    specs.push(CacheSpec::new(
        "docker",
        "Docker / Podman Cache",
        "Docker/Podman unused images, containers, volumes, and build caches",
        vec![],
    ));

    let global_config = crate::config::load_global_config();
    if let Some(custom_caches) = global_config.global_caches {
        for custom in custom_caches {
            let paths: Vec<PathBuf> = custom
                .paths
                .iter()
                .filter_map(|p| resolve_path(p))
                .collect();

            specs.push(CacheSpec {
                name: custom.name,
                label: custom.label,
                description: custom.description,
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

/// Recursively removes a directory, handling read-only caches (like Go
/// pkg/mod). Deleting a child only requires write permission on its parent,
/// so a single bottom-up pass chmods each parent just in time instead of
/// walking the whole tree twice. Falls back to an up-front chmod sweep plus
/// `remove_dir_all` if the fast path leaves anything behind (e.g. unreadable
/// subdirectories).
pub fn remove_dir_all_force(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        return Ok(());
    }

    let mut unlocked_parent: Option<PathBuf> = None;
    for entry in WalkDir::new(path)
        .contents_first(true)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let p = entry.path();
        if p == path {
            continue;
        }
        let Some(parent) = p.parent() else {
            continue;
        };
        if unlocked_parent.as_deref() != Some(parent) {
            make_owner_writable(parent);
            unlocked_parent = Some(parent.to_path_buf());
        }
        if entry.file_type().is_dir() {
            let _ = remove_dir(p);
        } else {
            let _ = remove_file(p);
        }
    }

    match remove_dir(path) {
        Ok(()) => Ok(()),
        Err(first_err) => {
            // Recovery: unlock the whole tree, then delegate to std.
            for entry in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
                make_owner_writable(entry.path());
            }
            remove_dir_all(path).map_err(|_| first_err)
        }
    }
}

/// Grants the owner write permission on a path if it is missing.
fn make_owner_writable(path: &Path) {
    let Ok(metadata) = path.metadata() else {
        return;
    };
    let mut perms = metadata.permissions();
    if perms.readonly() {
        #[cfg(unix)]
        perms.set_mode(owner_writable_mode(perms.mode(), metadata.is_dir()));
        #[cfg(not(unix))]
        perms.set_readonly(false);
        let _ = set_permissions(path, perms);
    }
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

    // Delete files, tolerating individual failures so one bad file does not
    // abort the whole sweep.
    for (file_path, file_size) in &files_to_delete {
        bytes_deleted += file_size;
        files_deleted += 1;

        if !dry_run {
            if let Ok(metadata) = file_path.metadata() {
                let mut perms = metadata.permissions();
                if perms.readonly() {
                    #[cfg(unix)]
                    perms.set_mode(owner_writable_mode(perms.mode(), false));
                    #[cfg(not(unix))]
                    perms.set_readonly(false);
                    let _ = set_permissions(file_path, perms);
                }
            }
            if let Err(e) = remove_file(file_path) {
                files_deleted -= 1;
                bytes_deleted -= file_size;
                eprintln!("Failed to delete {}: {}", file_path.display(), e);
            }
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
                perms.set_mode(owner_writable_mode(perms.mode(), metadata.is_dir()));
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
        } else if !parts.is_empty() {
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
        .args([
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
        .args([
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
pub fn clean_docker_cache(include_volumes: bool, dry_run: bool) -> std::io::Result<(u64, u64)> {
    let (items, bytes) = get_docker_stats();
    if bytes == 0 {
        return Ok((0, 0));
    }

    if dry_run {
        return Ok((items, bytes));
    }

    use std::io::{Error, ErrorKind};
    use std::process::Command;

    let docker_check = Command::new("docker").args(["system", "df"]).output();
    let is_docker = docker_check.as_ref().is_ok_and(|out| out.status.success());

    if is_docker {
        let mut system_args = vec!["system", "prune", "-f"];
        if include_volumes {
            system_args.push("--volumes");
        }
        run_prune_command("docker", &system_args)?;
        run_prune_command("docker", &["builder", "prune", "-f"])?;
        return Ok(diff_docker_stats(items, bytes));
    }

    let podman_check = Command::new("podman").args(["system", "df"]).output();
    let is_podman = podman_check.as_ref().is_ok_and(|out| out.status.success());

    if is_podman {
        let mut system_args = vec!["system", "prune", "-f"];
        if include_volumes {
            system_args.push("--volumes");
        }
        run_prune_command("podman", &system_args)?;
        return Ok(diff_docker_stats(items, bytes));
    }

    Err(Error::new(
        ErrorKind::NotFound,
        "No working Docker or Podman runtime found",
    ))
}
/// Reports what a prune actually reclaimed by re-querying the runtime and
/// taking the difference from the pre-prune estimate.
fn diff_docker_stats(before_items: u64, before_bytes: u64) -> (u64, u64) {
    let (after_items, after_bytes) = get_docker_stats();
    (
        before_items.saturating_sub(after_items),
        before_bytes.saturating_sub(after_bytes),
    )
}

fn run_prune_command(program: &str, args: &[&str]) -> std::io::Result<()> {
    use std::io::Error;
    use std::process::Command;

    let output = Command::new(program).args(args).output()?;
    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    Err(Error::other(format!(
        "{} {} failed: {}",
        program,
        args.join(" "),
        stderr.trim()
    )))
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

    #[cfg(unix)]
    #[test]
    fn test_owner_writable_mode_does_not_open_world_permissions() {
        assert_eq!(owner_writable_mode(0o444, false), 0o644);
        assert_eq!(owner_writable_mode(0o555, true), 0o755);
    }

    #[test]
    fn test_path_from_env_or_default_uses_env_base_with_suffix() {
        let path = path_from_env_or_default(
            Some(PathBuf::from("/tmp/cargo-home")),
            "~/.cargo/registry/cache",
            &["registry", "cache"],
        )
        .unwrap();
        assert_eq!(path, PathBuf::from("/tmp/cargo-home/registry/cache"));
    }

    #[test]
    fn test_path_from_env_or_default_falls_back_to_default() {
        let path = path_from_env_or_default(None, "/tmp/default-cache", &[]).unwrap();
        assert_eq!(path, PathBuf::from("/tmp/default-cache"));
    }

    #[cfg(unix)]
    #[test]
    fn test_remove_dir_all_force_handles_readonly_tree() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("modcache");
        let nested = root.join("pkg").join("dep");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("f.txt"), "x").unwrap();
        fs::write(root.join("pkg").join("g.txt"), "y").unwrap();

        // Simulate a Go module cache: read-only files and directories.
        for file in [nested.join("f.txt"), root.join("pkg").join("g.txt")] {
            fs::set_permissions(&file, PermissionsExt::from_mode(0o444)).unwrap();
        }
        fs::set_permissions(&nested, PermissionsExt::from_mode(0o555)).unwrap();
        fs::set_permissions(root.join("pkg"), PermissionsExt::from_mode(0o555)).unwrap();
        fs::set_permissions(&root, PermissionsExt::from_mode(0o555)).unwrap();

        remove_dir_all_force(&root).unwrap();
        assert!(!root.exists(), "read-only tree must be fully removed");
    }
}
