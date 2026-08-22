use anyhow::Result;
use colored::Colorize;
use dialoguer::{Confirm, MultiSelect};
use rayon::prelude::*;
use std::path::Path;
use std::time::SystemTime;

use crate::cache::{
    self, clean_cache_path, clean_docker_cache, get_cache_specs, get_spec_stats,
    remove_dir_all_force,
};
use crate::history;
use crate::project_scan::scan_project_caches;
use crate::ui::{get_cache_icon, get_custom_theme, get_project_icon, print_header, ScanSpinner};
use crate::utils::{format_count, format_size};

pub struct GlobalCleanOptions {
    pub dry_run: bool,
    pub yes: bool,
    pub cutoff: Option<SystemTime>,
    pub cargo: bool,
    pub npm: bool,
    pub bun: bool,
    pub yarn: bool,
    pub pnpm: bool,
    pub pip: bool,
    pub go: bool,
    pub gradle: bool,
    pub maven: bool,
    pub docker: bool,
    pub docker_volumes: bool,
}

pub fn run_global_clean(options: GlobalCleanOptions) -> Result<()> {
    let start_time = std::time::Instant::now();
    print_header("Cleaning global developer caches...", "");
    let mut specs = get_cache_specs();

    let has_filter = options.cargo
        || options.npm
        || options.bun
        || options.yarn
        || options.pnpm
        || options.pip
        || options.go
        || options.gradle
        || options.maven
        || options.docker;
    if has_filter {
        specs.retain(|spec| match spec.name.as_str() {
            "cargo" => options.cargo,
            "npm" => options.npm,
            "bun" => options.bun,
            "yarn" => options.yarn,
            "pnpm" => options.pnpm,
            "pip" => options.pip,
            "go" => options.go,
            "gradle" => options.gradle,
            "maven" => options.maven,
            "docker" => options.docker,
            _ => false,
        });
    }
    let mut spinner = ScanSpinner::start(format!("Scanning {} caches", specs.len()));
    let mut results: Vec<(&cache::CacheSpec, u64, u64)> = specs
        .par_iter()
        .map(|spec| {
            let stats = get_spec_stats(spec, options.cutoff);
            spinner.tick();
            (spec, stats.0, stats.1)
        })
        .collect();
    spinner.finish();

    if !has_filter && !options.yes {
        let items: Vec<String> = results
            .iter()
            .map(|(spec, files, bytes)| {
                let icon = get_cache_icon(&spec.name);
                format!(
                    "{} {:<25} • size: {:>10} • files: {}",
                    icon,
                    spec.label,
                    format_size(*bytes),
                    format_count(*files)
                )
            })
            .collect();

        let defaults: Vec<bool> = results.iter().map(|(_, files, _)| *files > 0).collect();

        if items.is_empty() {
            println!("{}", "No caches found on system.".yellow());
            return Ok(());
        }

        let theme = get_custom_theme();
        let selections = MultiSelect::with_theme(&theme)
            .with_prompt("Select developer caches to clean (Space to toggle, Enter to confirm)")
            .items(&items)
            .defaults(&defaults)
            .interact_opt()?;

        let selected_indices = match selections {
            Some(indices) => indices,
            None => {
                println!("{}", "Operation aborted.".red());
                return Ok(());
            }
        };

        if selected_indices.is_empty() {
            println!("{}", "No caches selected for cleaning.".yellow());
            return Ok(());
        }

        let mut filtered_results = Vec::new();
        for &idx in &selected_indices {
            filtered_results.push(results[idx]);
        }
        results = filtered_results;
    }

    let total_bytes: u64 = results.iter().map(|(_, _, bytes)| bytes).sum();
    let total_files: u64 = results.iter().map(|(_, files, _)| files).sum();

    if total_bytes == 0 {
        println!("{}", "All selected caches are already clean!".green());
        return Ok(());
    }

    println!(
        "Found {} files matching criteria, totaling {}",
        total_files.to_string().bold(),
        format_size(total_bytes).bold().yellow()
    );

    if !options.dry_run && !options.yes {
        let prompt_msg = format!(
            "Do you want to proceed with deleting {} of files?",
            format_size(total_bytes).bold().yellow()
        );
        if !Confirm::with_theme(&get_custom_theme())
            .with_prompt(prompt_msg)
            .default(false)
            .interact()?
        {
            println!("{}", "Operation aborted.".red());
            return Ok(());
        }
    }

    println!("\n{}", "Cleaning selected caches...".cyan());

    let mut actual_files_cleaned = 0;
    let mut actual_bytes_reclaimed = 0;
    let mut actual_targets = Vec::new();

    for &(spec, _, _) in &results {
        println!("🧹 Cleaning {}...", spec.label.cyan());
        let mut deleted_files = 0;
        let mut deleted_bytes = 0;

        if spec.name == "docker" {
            if options.cutoff.is_some() {
                println!(
                    "  {} Time cutoff is not supported for Docker/Podman pruning. Skipping.",
                    "Warning:".yellow()
                );
                continue;
            }
            match clean_docker_cache(options.docker_volumes, options.dry_run) {
                Ok((files, bytes)) => {
                    deleted_files += files;
                    deleted_bytes += bytes;
                }
                Err(e) => {
                    eprintln!("  {} Failed to clean Docker: {}", "Error:".red(), e);
                }
            }
        } else {
            for path in &spec.paths {
                match clean_cache_path(path, options.cutoff, options.dry_run) {
                    Ok((files, bytes)) => {
                        deleted_files += files;
                        deleted_bytes += bytes;
                    }
                    Err(e) => {
                        eprintln!(
                            "  {} Failed to clean path {}: {}",
                            "Error:".red(),
                            path.display(),
                            e
                        );
                    }
                }
            }
        }

        if options.dry_run {
            println!(
                "  ✦ Would delete {} files ({})",
                deleted_files,
                format_size(deleted_bytes).yellow()
            );
        } else {
            println!(
                "  ✔ Deleted {} files ({})",
                deleted_files,
                format_size(deleted_bytes).green()
            );
            actual_files_cleaned += deleted_files;
            actual_bytes_reclaimed += deleted_bytes;
            if deleted_files > 0 || deleted_bytes > 0 {
                actual_targets.push(spec.name.to_string());
            }
        }
    }

    if !options.dry_run && actual_bytes_reclaimed > 0 {
        let timestamp = crate::utils::utc_now_string();
        let targets = actual_targets;
        let entry = history::HistoryEntry {
            timestamp,
            action_type: "Clean Global".to_string(),
            bytes_reclaimed: actual_bytes_reclaimed,
            files_cleaned: actual_files_cleaned,
            targets,
        };
        history::append_history_entry(entry);
    }

    let duration = start_time.elapsed();
    if !options.dry_run {
        println!(
            "\n{} {}\nCleanup complete in {:.2?}.",
            "✔".green().bold(),
            "All selected caches have been cleaned.".green().bold(),
            duration
        );
    }

    Ok(())
}

pub fn run_project_clean(
    clean_path: &Path,
    exclude: &[String],
    dry_run: bool,
    yes: bool,
) -> Result<()> {
    let start_time = std::time::Instant::now();
    let clean_path_abs =
        std::fs::canonicalize(clean_path).unwrap_or_else(|_| clean_path.to_path_buf());

    print_header(
        "Cleaning project caches under:",
        &clean_path_abs.display().to_string(),
    );

    let mut spinner = ScanSpinner::start("Scanning project directories");
    let mut project_caches = scan_project_caches(&clean_path_abs, exclude);
    spinner.finish();

    if project_caches.is_empty() {
        println!(
            "{}",
            "No local project caches (node_modules, target, venv) found.".green()
        );
        return Ok(());
    }

    if !yes {
        let items: Vec<String> = project_caches
            .iter()
            .map(|cache| {
                let icon = get_project_icon(cache.project_type);

                let display_path = if let Ok(rel) = cache.path.strip_prefix(&clean_path_abs) {
                    format!("./{}", rel.display())
                } else {
                    cache.path.display().to_string()
                };

                format!(
                    "{} {:<12} ({:<10}) • {}",
                    icon,
                    cache.project_type,
                    format_size(cache.size_bytes),
                    display_path
                )
            })
            .collect();

        let defaults = vec![true; project_caches.len()];

        let theme = get_custom_theme();
        let selections = MultiSelect::with_theme(&theme)
            .with_prompt("Select project build caches to clean (Space to select, Enter to confirm)")
            .items(&items)
            .defaults(&defaults)
            .interact_opt()?;

        let selected_indices = match selections {
            Some(indices) => indices,
            None => {
                println!("{}", "Operation aborted.".red());
                return Ok(());
            }
        };

        if selected_indices.is_empty() {
            println!("{}", "No project caches selected for cleaning.".yellow());
            return Ok(());
        }

        let mut filtered_caches = Vec::new();
        for &idx in &selected_indices {
            filtered_caches.push(project_caches[idx].clone());
        }
        project_caches = filtered_caches;
    }

    let total_bytes: u64 = project_caches.iter().map(|c| c.size_bytes).sum();
    let total_files: u64 = project_caches.iter().map(|c| c.file_count).sum();

    println!(
        "Found {} local caches across projects, totaling {}",
        project_caches.len().to_string().bold(),
        format_size(total_bytes).bold().yellow()
    );

    if !dry_run && !yes {
        let prompt_msg = format!(
            "Do you want to proceed with deleting these {} project caches ({} files)?",
            project_caches.len(),
            total_files
        );
        if !Confirm::with_theme(&get_custom_theme())
            .with_prompt(prompt_msg)
            .default(false)
            .interact()?
        {
            println!("{}", "Operation aborted.".red());
            return Ok(());
        }
    }

    println!("\n{}", "Cleaning project directories...".cyan());

    let mut actual_files_cleaned = 0;
    let mut actual_bytes_reclaimed = 0;
    let mut actual_targets = Vec::new();

    for cache in &project_caches {
        let display_path = if let Ok(rel) = cache.path.strip_prefix(&clean_path_abs) {
            format!("./{}", rel.display())
        } else {
            cache.path.display().to_string()
        };

        if dry_run {
            println!(
                "  ✦ Would delete {} ({}) at {}",
                cache.name.bold(),
                format_size(cache.size_bytes),
                display_path.dimmed()
            );
        } else {
            println!(
                "🧹 Deleting {} ({}) at {}...",
                cache.name.cyan(),
                format_size(cache.size_bytes).yellow(),
                display_path.dimmed()
            );
            match remove_dir_all_force(&cache.path) {
                Ok(_) => {
                    println!("  ✔ Deleted {}", cache.name.green());
                    actual_files_cleaned += cache.file_count;
                    actual_bytes_reclaimed += cache.size_bytes;
                    actual_targets.push(cache.name.clone());
                }
                Err(e) => {
                    eprintln!("  {} Failed to delete: {}", "Error:".red(), e);
                }
            }
        }
    }

    if !dry_run && actual_bytes_reclaimed > 0 {
        let timestamp = crate::utils::utc_now_string();
        let targets = actual_targets;
        let entry = history::HistoryEntry {
            timestamp,
            action_type: "Clean Local".to_string(),
            bytes_reclaimed: actual_bytes_reclaimed,
            files_cleaned: actual_files_cleaned,
            targets,
        };
        history::append_history_entry(entry);
    }

    let duration = start_time.elapsed();
    if !dry_run {
        println!(
            "\n{} {}\nCleanup complete in {:.2?}.",
            "✔".green().bold(),
            "All local project caches have been removed.".green().bold(),
            duration
        );
    }

    Ok(())
}
