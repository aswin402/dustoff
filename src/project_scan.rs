use crate::cache::get_path_stats;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct ProjectCache {
    pub path: PathBuf,
    pub project_type: &'static str, // "Rust", "Node.js", "Python", "Java/Kotlin"
    pub name: String,               // "target", "node_modules", etc.
    pub size_bytes: u64,
    pub file_count: u64,
}

struct FoundPath {
    path: PathBuf,
    project_type: &'static str,
    name: String,
}

fn is_node_project(path: &Path) -> bool {
    path.join("package.json").exists()
}

fn is_rust_project(path: &Path) -> bool {
    path.join("Cargo.toml").exists()
}

fn is_python_project(path: &Path) -> bool {
    path.join("requirements.txt").exists()
        || path.join("pyproject.toml").exists()
        || path.join("setup.py").exists()
        || path.join("Pipfile").exists()
}

fn is_java_project(path: &Path) -> bool {
    path.join("pom.xml").exists()
        || path.join("build.gradle").exists()
        || path.join("settings.gradle").exists()
}

fn project_type_for_root(path: &Path) -> Option<&'static str> {
    if is_node_project(path) {
        Some("Node.js")
    } else if is_rust_project(path) {
        Some("Rust")
    } else if is_python_project(path) {
        Some("Python")
    } else if is_java_project(path) {
        Some("Java/Kotlin")
    } else {
        None
    }
}

fn is_frontend_cache_dir(name: &str) -> bool {
    matches!(name, ".next" | ".turbo" | ".parcel-cache" | "coverage")
}

fn is_generic_build_output(name: &str) -> bool {
    matches!(name, "dist" | "build" | "out")
}

/// Recursively scans a root directory for project-level cache and build directories.
/// Uses WalkDir to prune traversal of known directories, and Rayon to compute sizes in parallel.
pub fn scan_project_caches(root_path: &Path, exclude_dirs: &[String]) -> Vec<ProjectCache> {
    if !root_path.exists() {
        return Vec::new();
    }

    let found_paths = Mutex::new(Vec::new());

    // Step 1: Scan and discover paths (pruning recursion into cache folders for maximum speed)
    let walker = WalkDir::new(root_path).into_iter().filter_entry(|entry| {
        let path = entry.path();
        if !path.is_dir() {
            return true;
        }

        let file_name = match path.file_name().and_then(|s| s.to_str()) {
            Some(name) => name,
            None => return true,
        };

        // Ignore version control systems entirely
        if file_name == ".git" || file_name == ".hg" || file_name == ".svn" {
            return false;
        }

        // Exclude directories specified by the user
        if exclude_dirs.iter().any(|ex| {
            if file_name == ex {
                return true;
            }
            if let Ok(rel_path) = path.strip_prefix(root_path) {
                if rel_path.to_string_lossy() == *ex {
                    return true;
                }
            }
            path.to_string_lossy() == *ex
        }) {
            return false;
        }

        let parent = path.parent().unwrap_or(path);

        // Check for Node.js node_modules
        if file_name == "node_modules" && parent.join("package.json").exists() {
            found_paths.lock().unwrap().push(FoundPath {
                path: path.to_path_buf(),
                project_type: "Node.js",
                name: "node_modules".to_string(),
            });
            return false; // Prune: do not walk inside node_modules
        }

        // Check for Rust / Java build target
        if file_name == "target" {
            let is_rust = is_rust_project(parent);
            let is_java = is_java_project(parent);
            if is_rust || is_java {
                found_paths.lock().unwrap().push(FoundPath {
                    path: path.to_path_buf(),
                    project_type: if is_rust { "Rust" } else { "Java/Kotlin" },
                    name: "target".to_string(),
                });
                return false; // Prune
            }
        }

        // Check for Python virtual environments
        if file_name == "venv" || file_name == ".venv" {
            let is_python = is_python_project(parent);
            if is_python {
                found_paths.lock().unwrap().push(FoundPath {
                    path: path.to_path_buf(),
                    project_type: "Python",
                    name: file_name.to_string(),
                });
                return false; // Prune
            }
        }

        // Python caches
        if file_name == "__pycache__" {
            found_paths.lock().unwrap().push(FoundPath {
                path: path.to_path_buf(),
                project_type: "Python",
                name: "__pycache__".to_string(),
            });
            return false; // Prune
        }

        // Python pytest / mypy caches
        if file_name == ".pytest_cache" || file_name == ".mypy_cache" {
            found_paths.lock().unwrap().push(FoundPath {
                path: path.to_path_buf(),
                project_type: "Python",
                name: file_name.to_string(),
            });
            return false; // Prune
        }

        // Gradle build cache directory (local to project)
        if file_name == ".gradle" {
            let is_gradle =
                parent.join("build.gradle").exists() || parent.join("settings.gradle").exists();
            if is_gradle {
                found_paths.lock().unwrap().push(FoundPath {
                    path: path.to_path_buf(),
                    project_type: "Java/Kotlin",
                    name: ".gradle".to_string(),
                });
                return false; // Prune
            }
        }

        // Frontend and generic build outputs are only considered under recognized project roots.
        if let Some(project_type) = project_type_for_root(parent) {
            if (project_type == "Node.js" && is_frontend_cache_dir(file_name))
                || is_generic_build_output(file_name)
            {
                found_paths.lock().unwrap().push(FoundPath {
                    path: path.to_path_buf(),
                    project_type,
                    name: file_name.to_string(),
                });
                return false; // Prune
            }
        }

        // Check for project-local .dustoff.toml custom targets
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

        true
    });

    // Run the walker to completion to gather all paths
    for entry in walker {
        let _ = entry; // Just drive the iteration
    }

    let discovered = found_paths.into_inner().unwrap();

    // Step 2: Compute sizes in parallel using Rayon
    discovered
        .into_par_iter()
        .map(|fp| {
            let (files, size) = get_path_stats(&fp.path, None);
            ProjectCache {
                path: fp.path,
                project_type: fp.project_type,
                name: fp.name,
                size_bytes: size,
                file_count: files,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{create_dir_all, File};
    use std::io::Write;

    #[test]
    fn test_scan_local_config_custom_dirs() {
        let temp = std::env::temp_dir().join("dustoff_test_config");
        let project = temp.join("my_project");
        let dist = project.join("dist");
        let tmp_build = project.join("tmp_build");

        let _ = std::fs::remove_dir_all(&temp); // Clean up prior runs if any

        create_dir_all(&dist).unwrap();
        create_dir_all(&tmp_build).unwrap();

        // Write .dustoff.toml
        let mut config = File::create(project.join(".dustoff.toml")).unwrap();
        config
            .write_all(b"clean_directories = [\"dist\", \"tmp_build\"]")
            .unwrap();

        // Write dummy files
        let mut file1 = File::create(dist.join("file1.txt")).unwrap();
        file1.write_all(b"dummy content").unwrap();

        let mut file2 = File::create(tmp_build.join("file2.txt")).unwrap();
        file2.write_all(b"dummy build content").unwrap();

        let caches = scan_project_caches(&project, &[]);
        assert_eq!(caches.len(), 2);

        let dist_cache = caches.iter().find(|c| c.name == "dist").unwrap();
        assert_eq!(dist_cache.project_type, "Custom");
        assert_eq!(dist_cache.file_count, 1);
        assert_eq!(dist_cache.size_bytes, 13); // "dummy content" is 13 bytes

        let tmp_cache = caches.iter().find(|c| c.name == "tmp_build").unwrap();
        assert_eq!(tmp_cache.project_type, "Custom");
        assert_eq!(tmp_cache.file_count, 1);
        assert_eq!(tmp_cache.size_bytes, 19); // "dummy build content" is 19 bytes

        // Clean up
        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn test_scan_frontend_framework_caches() {
        let temp = std::env::temp_dir().join("dustoff_test_frontend_caches");
        let project = temp.join("web_app");
        let next = project.join(".next");
        let turbo = project.join(".turbo");
        let parcel = project.join(".parcel-cache");
        let coverage = project.join("coverage");

        let _ = std::fs::remove_dir_all(&temp);
        create_dir_all(&next).unwrap();
        create_dir_all(&turbo).unwrap();
        create_dir_all(&parcel).unwrap();
        create_dir_all(&coverage).unwrap();
        File::create(project.join("package.json")).unwrap();
        File::create(next.join("build.bin")).unwrap();
        File::create(turbo.join("cache.bin")).unwrap();
        File::create(parcel.join("cache.bin")).unwrap();
        File::create(coverage.join("lcov.info")).unwrap();

        let caches = scan_project_caches(&project, &[]);
        assert_eq!(caches.len(), 4);
        assert!(caches.iter().any(|c| c.name == ".next"));
        assert!(caches.iter().any(|c| c.name == ".turbo"));
        assert!(caches.iter().any(|c| c.name == ".parcel-cache"));
        assert!(caches.iter().any(|c| c.name == "coverage"));
        assert!(caches.iter().all(|c| c.project_type == "Node.js"));

        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn test_scan_generic_build_outputs_under_project_markers() {
        let temp = std::env::temp_dir().join("dustoff_test_generic_build_outputs");
        let project = temp.join("node_app");
        let dist = project.join("dist");
        let build = project.join("build");
        let out = project.join("out");

        let _ = std::fs::remove_dir_all(&temp);
        create_dir_all(&dist).unwrap();
        create_dir_all(&build).unwrap();
        create_dir_all(&out).unwrap();
        File::create(project.join("package.json")).unwrap();
        File::create(dist.join("bundle.js")).unwrap();
        File::create(build.join("bundle.js")).unwrap();
        File::create(out.join("bundle.js")).unwrap();

        let caches = scan_project_caches(&project, &[]);
        assert_eq!(caches.len(), 3);
        assert!(caches.iter().any(|c| c.name == "dist"));
        assert!(caches.iter().any(|c| c.name == "build"));
        assert!(caches.iter().any(|c| c.name == "out"));

        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn test_generic_build_outputs_are_ignored_without_project_marker() {
        let temp = std::env::temp_dir().join("dustoff_test_ignore_generic_outputs");
        let folder = temp.join("random_folder");
        let dist = folder.join("dist");

        let _ = std::fs::remove_dir_all(&temp);
        create_dir_all(&dist).unwrap();
        File::create(dist.join("data.txt")).unwrap();

        let caches = scan_project_caches(&folder, &[]);
        assert!(caches.is_empty());

        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn test_scan_with_exclusions() {
        let temp = std::env::temp_dir().join("dustoff_test_exclude");
        let project = temp.join("my_project");
        let node_modules = project.join("node_modules");
        let target = project.join("target");
        let sub_project = project.join("sub_project");
        let sub_target = sub_project.join("target");

        let _ = std::fs::remove_dir_all(&temp);

        create_dir_all(&node_modules).unwrap();
        create_dir_all(&target).unwrap();
        create_dir_all(&sub_target).unwrap();

        // Write Cargo.toml / package.json to make them valid caches
        File::create(project.join("Cargo.toml")).unwrap();
        File::create(project.join("package.json")).unwrap();
        File::create(sub_project.join("Cargo.toml")).unwrap();

        // 1. Without exclusions
        let caches = scan_project_caches(&project, &[]);
        assert_eq!(caches.len(), 3);

        // 2. Exclude by exact folder name "target" (should exclude both target dirs)
        let caches_ex_target = scan_project_caches(&project, &["target".to_string()]);
        assert_eq!(caches_ex_target.len(), 1);
        assert_eq!(caches_ex_target[0].name, "node_modules");

        // 3. Exclude by sub-directory prune "sub_project"
        let caches_ex_sub = scan_project_caches(&project, &["sub_project".to_string()]);
        assert_eq!(caches_ex_sub.len(), 2);
        assert!(caches_ex_sub.iter().any(|c| c.name == "node_modules"));
        assert!(caches_ex_sub
            .iter()
            .any(|c| c.name == "target" && c.path == target));

        // 4. Exclude by relative path "sub_project/target"
        let caches_ex_rel = scan_project_caches(&project, &["sub_project/target".to_string()]);
        assert_eq!(caches_ex_rel.len(), 2);
        assert!(caches_ex_rel.iter().any(|c| c.name == "node_modules"));
        assert!(caches_ex_rel
            .iter()
            .any(|c| c.name == "target" && c.path == target));

        // Clean up
        let _ = std::fs::remove_dir_all(&temp);
    }
}
