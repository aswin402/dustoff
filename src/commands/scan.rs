use anyhow::Result;
use colored::Colorize;
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::Path;

use crate::cache::{self, get_cache_specs, get_spec_stats};
use crate::project_scan::scan_project_caches;
use crate::ui::{get_breakdown_bar, get_cache_icon, get_project_icon, print_header};
use crate::utils::{format_count, format_size};

pub fn run_global_scan() -> Result<()> {
    let start_time = std::time::Instant::now();
    print_header("Scanning global developer caches...", "");
    let specs = get_cache_specs();

    let mut results: Vec<(&cache::CacheSpec, u64, u64)> = specs
        .par_iter()
        .map(|spec| {
            let (files, bytes) = get_spec_stats(spec, None);
            (spec, files, bytes)
        })
        .collect();

    let duration = start_time.elapsed();

    let total_bytes: u64 = results.iter().map(|(_, _, bytes)| bytes).sum();
    let total_files: u64 = results.iter().map(|(_, files, _)| files).sum();

    results.sort_by_key(|&(_, _, bytes)| std::cmp::Reverse(bytes));

    let mut bar_items = Vec::new();
    for (spec, _, bytes) in &results {
        let color = match spec.name.as_str() {
            "cargo" => "red",
            "npm" => "green",
            "bun" => "yellow",
            "yarn" => "blue",
            "pnpm" => "bright_yellow",
            "pip" => "green",
            "go" => "cyan",
            "gradle" => "magenta",
            "maven" => "blue",
            "docker" => "bright_cyan",
            _ => "white",
        };
        bar_items.push((spec.label.as_str(), *bytes, color));
    }

    println!("Reclaimable Space Breakdown:");
    let breakdown_bar = get_breakdown_bar(&bar_items, total_bytes, 50);
    println!(
        "{} {}\n",
        breakdown_bar,
        format_size(total_bytes).bold().yellow()
    );

    for (spec, files, bytes) in &results {
        let icon = get_cache_icon(&spec.name);

        if *bytes > 0 {
            let share = if total_bytes > 0 {
                (*bytes as f64 / total_bytes as f64 * 100.0).round() as usize
            } else {
                0
            };
            println!(
                "{} {}  •  {} ({}%)  •  {} files",
                icon,
                spec.label.bold().green(),
                format_size(*bytes).yellow().bold(),
                share,
                format_count(*files)
            );
            println!("   └─ {}\n", spec.description.dimmed());
        } else {
            println!("{} {}  •  {}", icon, spec.label.dimmed(), "Clean".dimmed());
        }
    }

    println!(
        "Scan completed in {:.2?}. Reclaimable space: {} ({} files)",
        duration,
        format_size(total_bytes).bold().yellow(),
        format_count(total_files)
    );

    println!(
        "\nRun {} to clean these caches.",
        "dustoff clean".bold().cyan()
    );
    Ok(())
}

pub fn run_project_scan(scan_path: &Path, exclude: &[String]) -> Result<()> {
    let start_time = std::time::Instant::now();
    let scan_path_abs =
        std::fs::canonicalize(scan_path).unwrap_or_else(|_| scan_path.to_path_buf());

    print_header(
        "Scanning project caches under:",
        &scan_path_abs.display().to_string(),
    );

    let project_caches = scan_project_caches(&scan_path_abs, exclude);
    let duration = start_time.elapsed();

    if project_caches.is_empty() {
        println!(
            "{}",
            "No project caches (node_modules, target, venv) found.".green()
        );
        println!("Scan completed in {:.2?}.", duration);
        return Ok(());
    }

    let mut project_caches = project_caches;
    project_caches.sort_by_key(|c| std::cmp::Reverse(c.size_bytes));

    let total_bytes: u64 = project_caches.iter().map(|c| c.size_bytes).sum();
    let total_files: u64 = project_caches.iter().map(|c| c.file_count).sum();

    let mut type_sizes = HashMap::new();
    for cache in &project_caches {
        *type_sizes.entry(cache.project_type).or_insert(0) += cache.size_bytes;
    }

    let mut bar_items = Vec::new();
    for (ptype, bytes) in &type_sizes {
        let color = match *ptype {
            "Rust" => "red",
            "Node.js" => "green",
            "Python" => "yellow",
            "Java/Kotlin" => "magenta",
            _ => "white",
        };
        bar_items.push((*ptype, *bytes, color));
    }
    bar_items.sort_by_key(|&(_, bytes, _)| std::cmp::Reverse(bytes));

    println!("Reclaimable Space Breakdown:");
    let breakdown_bar = get_breakdown_bar(&bar_items, total_bytes, 50);
    println!(
        "{} {}\n",
        breakdown_bar,
        format_size(total_bytes).bold().yellow()
    );

    for cache in &project_caches {
        let icon = get_project_icon(cache.project_type);

        let share = if total_bytes > 0 {
            (cache.size_bytes as f64 / total_bytes as f64 * 100.0).round() as usize
        } else {
            0
        };

        let display_path = if let Ok(rel) = cache.path.strip_prefix(&scan_path_abs) {
            format!("./{}", rel.display())
        } else {
            cache.path.display().to_string()
        };

        println!(
            "{} {} ({} cache)  •  {} ({}%)  •  {} files",
            icon,
            cache.project_type.bold().green(),
            cache.name.cyan(),
            format_size(cache.size_bytes).yellow().bold(),
            share,
            format_count(cache.file_count)
        );
        println!("   └─ {}\n", display_path.dimmed());
    }

    println!(
        "Scan completed in {:.2?}. Reclaimable space: {} ({} files)",
        duration,
        format_size(total_bytes).bold().yellow(),
        format_count(total_files)
    );

    println!(
        "\nRun {} to clean these directories.",
        format!("dustoff clean --path {}", scan_path.display())
            .bold()
            .cyan()
    );
    Ok(())
}
