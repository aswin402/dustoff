use anyhow::Result;
use clap::{Parser, Subcommand};
use colored::Colorize;
use dialoguer::{theme::ColorfulTheme, Confirm, MultiSelect};
use rayon::prelude::*;
use std::path::PathBuf;
use std::time::SystemTime;

mod cache;
mod config;
mod history;
mod project_scan;
mod schedule;
mod utils;

use cache::{
    clean_cache_path, clean_docker_cache, get_cache_specs, get_spec_stats, remove_dir_all_force,
};
use project_scan::scan_project_caches;
use utils::{format_size, parse_duration};

fn print_logo() {
    println!(
        "\n{} {} • {}",
        "🧹 dustoff".cyan().bold(),
        format!("v{}", env!("CARGO_PKG_VERSION")).magenta(),
        "Sleek developer tool cache cleaner".dimmed()
    );
}

fn print_header(action: &str, target: &str) {
    print_logo();
    if target.is_empty() {
        println!("{} {}", "❯".cyan().bold(), action.bold());
    } else {
        println!(
            "{} {} {}",
            "❯".cyan().bold(),
            action.bold(),
            target.dimmed()
        );
    }
    println!();
}

#[allow(clippy::field_reassign_with_default)]
fn get_custom_theme() -> ColorfulTheme {
    let mut theme = ColorfulTheme::default();
    theme.prompt_prefix = dialoguer::console::style("❯".to_string()).cyan().bold();
    theme.prompt_suffix = dialoguer::console::style("".to_string());
    theme.success_prefix = dialoguer::console::style("✔".to_string()).green().bold();
    theme.success_suffix = dialoguer::console::style("".to_string());
    theme.checked_item_prefix = dialoguer::console::style("✔".to_string()).green().bold();
    theme.unchecked_item_prefix = dialoguer::console::style("☐".to_string()).dim();
    theme.active_item_prefix = dialoguer::console::style("❯".to_string()).cyan().bold();
    theme.inactive_item_prefix = dialoguer::console::style(" ".to_string());
    theme
}

fn get_breakdown_bar(items: &[(&str, u64, &str)], total_bytes: u64, width: usize) -> String {
    if total_bytes == 0 {
        return format!("[{}]", "░".repeat(width).dimmed());
    }

    let mut segments = Vec::new();
    for &(name, bytes, color) in items {
        if bytes > 0 {
            segments.push((name, bytes, color, 0));
        }
    }

    if segments.is_empty() {
        return format!("[{}]", "░".repeat(width).dimmed());
    }

    // Give each at least 1 char
    let mut remaining_width = width;
    if segments.len() <= width {
        for seg in &mut segments {
            seg.3 = 1;
            remaining_width -= 1;
        }
    } else {
        segments.sort_by_key(|&(_, bytes, _, _)| std::cmp::Reverse(bytes));
        for seg in segments.iter_mut().take(width) {
            seg.3 = 1;
        }
        remaining_width = 0;
    }

    if remaining_width > 0 {
        let total_active_bytes: u64 = segments.iter().map(|&(_, b, _, _)| b).sum();
        let mut allocated = 0;
        for seg in &mut segments {
            let share = seg.1 as f64 / total_active_bytes as f64;
            let extra = (share * remaining_width as f64).round() as usize;
            seg.3 += extra;
            allocated += extra;
        }

        if allocated > remaining_width {
            let mut diff = allocated - remaining_width;
            while diff > 0 {
                if let Some(seg) = segments.iter_mut().filter(|s| s.3 > 1).max_by_key(|s| s.1) {
                    seg.3 -= 1;
                    diff -= 1;
                } else {
                    break;
                }
            }
        } else if allocated < remaining_width {
            let diff = remaining_width - allocated;
            if let Some(max_seg) = segments.iter_mut().max_by_key(|s| s.1) {
                max_seg.3 += diff;
            }
        }
    }

    let mut bar = String::new();
    bar.push('[');
    for (_, _, color, count) in segments {
        if count == 0 {
            continue;
        }
        let chunk = "█".repeat(count);
        let colored_chunk = match color {
            "red" => chunk.red().to_string(),
            "green" => chunk.green().to_string(),
            "yellow" => chunk.yellow().to_string(),
            "blue" => chunk.blue().to_string(),
            "magenta" => chunk.magenta().to_string(),
            "cyan" => chunk.cyan().to_string(),
            "bright_yellow" => chunk.bright_yellow().to_string(),
            "bright_cyan" => chunk.bright_cyan().to_string(),
            _ => chunk.white().to_string(),
        };
        bar.push_str(&colored_chunk);
    }
    bar.push(']');
    bar
}

fn get_cache_icon(name: &str) -> &'static str {
    match name {
        "cargo" => "🦀",
        "npm" => "🟢",
        "bun" => "🍞",
        "yarn" => "🐱",
        "pnpm" => "📦",
        "pip" => "🐍",
        "go" => "🐹",
        "gradle" => "🐘",
        "maven" => "📦",
        "docker" => "🐳",
        _ => "⚙️ ",
    }
}

#[derive(Parser)]
#[command(
    name = "dustoff",
    version,
    about = "Sleek and blazing fast developer tool cache cleaner for Linux",
    long_about = "dustoff is a fast, safe, and modern command-line utility written in Rust to help developers detect, inspect, and clean bloated caches and build outputs (e.g., target, node_modules, npm cache, pip cache, go build cache) to reclaim disk space."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Scan global developer caches or a specific project directory for bloat
    Scan {
        /// Optional path to scan recursively for project-level cache directories (target, node_modules, venv)
        #[arg(short, long)]
        path: Option<PathBuf>,

        /// Directories or paths to exclude from scanning
        #[arg(short, long, value_delimiter = ',')]
        exclude: Vec<String>,
    },
    /// Clean developer caches and project build directories
    Clean {
        /// Optional path to clean recursively for project-level cache directories (target, node_modules, venv)
        #[arg(short, long)]
        path: Option<PathBuf>,

        /// Preview what would be deleted without actually deleting
        #[arg(short, long)]
        dry_run: bool,

        /// Skip confirmation prompts
        #[arg(short, long)]
        yes: bool,

        /// Only delete files older than duration (e.g., 7d, 30d, 12h)
        #[arg(short, long)]
        older_than: Option<String>,

        /// Clean only Rust / Cargo cache
        #[arg(long)]
        cargo: bool,

        /// Clean only Node.js / npm cache
        #[arg(long)]
        npm: bool,

        /// Clean only Bun cache
        #[arg(long)]
        bun: bool,

        /// Clean only Yarn cache
        #[arg(long)]
        yarn: bool,

        /// Clean only pnpm cache
        #[arg(long)]
        pnpm: bool,

        /// Clean only Python / pip cache
        #[arg(long)]
        pip: bool,

        /// Clean only Go cache & modules
        #[arg(long)]
        go: bool,

        /// Clean only Gradle cache
        #[arg(long)]
        gradle: bool,

        /// Clean only Maven repository
        #[arg(long)]
        maven: bool,

        /// Clean only Docker / Podman cache
        #[arg(long)]
        docker: bool,

        /// Directories or paths to exclude from scanning (local project directories only)
        #[arg(short, long, value_delimiter = ',')]
        exclude: Vec<String>,
    },
    /// View history of cleanup operations and space reclaimed
    History,
    /// Manage automated background cleanup schedules (via cron)
    Schedule {
        #[command(subcommand)]
        command: ScheduleCommands,
    },
}

#[derive(Subcommand)]
enum ScheduleCommands {
    /// Add a new scheduled clean task
    Add {
        /// Unique alphanumeric name for the task
        #[arg(short, long)]
        name: String,

        /// Cron expression for timing (5 fields: min hour day month weekday)
        #[arg(short, long)]
        cron: String,

        /// Arguments to pass to dustoff clean (e.g., "clean -y --older-than 7d")
        #[arg(short, long)]
        args: String,
    },
    /// List all scheduled dustoff cleanup tasks
    List,
    /// Remove a scheduled clean task by name
    Remove {
        /// Name of the scheduled task to remove
        #[arg(short, long)]
        name: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Scan { path, exclude }) => {
            if let Some(scan_path) = path {
                run_project_scan(&scan_path, &exclude)?;
            } else {
                if !exclude.is_empty() {
                    println!(
                        "{} Exclusion lists are not supported for global scans. Ignoring `--exclude`.",
                        "Warning:".yellow()
                    );
                }
                run_global_scan()?;
            }
        }
        Some(Commands::Clean {
            path,
            dry_run,
            yes,
            older_than,
            cargo,
            npm,
            bun,
            yarn,
            pnpm,
            pip,
            go,
            gradle,
            maven,
            docker,
            exclude,
        }) => {
            let cutoff = if let Some(ref ot) = older_than {
                let duration = parse_duration(ot).ok_or_else(|| {
                    anyhow::anyhow!("Invalid duration format (e.g., 7d, 30d, 12h)")
                })?;
                let cutoff_time = SystemTime::now() - duration;
                Some(cutoff_time)
            } else {
                None
            };

            if let Some(clean_path) = path {
                if older_than.is_some() {
                    println!(
                        "{} Time cutoff is not supported for local project directory cleanup. Ignoring `--older-than`.",
                        "Warning:".yellow()
                    );
                }
                run_project_clean(&clean_path, &exclude, dry_run, yes)?;
            } else {
                if !exclude.is_empty() {
                    println!(
                        "{} Exclusion lists are not supported for global cleanup. Ignoring `--exclude`.",
                        "Warning:".yellow()
                    );
                }
                run_global_clean(
                    dry_run, yes, cutoff, cargo, npm, bun, yarn, pnpm, pip, go, gradle, maven,
                    docker,
                )?;
            }
        }
        Some(Commands::History) => {
            run_history()?;
        }
        Some(Commands::Schedule { command }) => match command {
            ScheduleCommands::Add { name, cron, args } => {
                schedule::run_schedule_add(&name, &cron, &args)?;
            }
            ScheduleCommands::List => {
                schedule::run_schedule_list()?;
            }
            ScheduleCommands::Remove { name } => {
                schedule::run_schedule_remove(&name)?;
            }
        },
        None => {
            run_global_scan()?;
        }
    }

    Ok(())
}

fn run_global_scan() -> Result<()> {
    let start_time = std::time::Instant::now();
    print_header("Scanning global developer caches...", "");
    let specs = get_cache_specs();

    // Compute stats in parallel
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

    // Sort results by size descending
    results.sort_by_key(|&(_, _, bytes)| std::cmp::Reverse(bytes));

    // Print breakdown bar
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
                utils::format_count(*files)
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
        utils::format_count(total_files)
    );

    println!(
        "\nRun {} to clean these caches.",
        "dustoff clean".bold().cyan()
    );
    Ok(())
}

fn run_project_scan(scan_path: &std::path::Path, exclude: &[String]) -> Result<()> {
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

    // Sort by size descending
    let mut project_caches = project_caches;
    project_caches.sort_by_key(|c| std::cmp::Reverse(c.size_bytes));

    let total_bytes: u64 = project_caches.iter().map(|c| c.size_bytes).sum();
    let total_files: u64 = project_caches.iter().map(|c| c.file_count).sum();

    // Print breakdown bar
    let mut type_sizes = std::collections::HashMap::new();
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

    // Print details of each project cache
    for cache in &project_caches {
        let icon = match cache.project_type {
            "Rust" => "🦀",
            "Node.js" => "🟢",
            "Python" => "🐍",
            "Java/Kotlin" => "☕",
            "Custom" => "⚙️ ",
            _ => "📂",
        };

        let share = if total_bytes > 0 {
            (cache.size_bytes as f64 / total_bytes as f64 * 100.0).round() as usize
        } else {
            0
        };

        // Compute relative path if possible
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
            utils::format_count(cache.file_count)
        );
        println!("   └─ {}\n", display_path.dimmed());
    }

    println!(
        "Scan completed in {:.2?}. Reclaimable space: {} ({} files)",
        duration,
        format_size(total_bytes).bold().yellow(),
        utils::format_count(total_files)
    );

    println!(
        "\nRun {} to clean these directories.",
        format!("dustoff clean --path {}", scan_path.display())
            .bold()
            .cyan()
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn run_global_clean(
    dry_run: bool,
    yes: bool,
    cutoff: Option<SystemTime>,
    cargo: bool,
    npm: bool,
    bun: bool,
    yarn: bool,
    pnpm: bool,
    pip: bool,
    go: bool,
    gradle: bool,
    maven: bool,
    docker: bool,
) -> Result<()> {
    let start_time = std::time::Instant::now();
    print_header("Cleaning global developer caches...", "");
    let mut specs = get_cache_specs();

    // If specific flags are set, only retain those specs
    let has_filter = cargo || npm || bun || yarn || pnpm || pip || go || gradle || maven || docker;
    if has_filter {
        specs.retain(|spec| match spec.name.as_str() {
            "cargo" => cargo,
            "npm" => npm,
            "bun" => bun,
            "yarn" => yarn,
            "pnpm" => pnpm,
            "pip" => pip,
            "go" => go,
            "gradle" => gradle,
            "maven" => maven,
            "docker" => docker,
            _ => false,
        });
    }

    // Compute potential space to reclaim
    let mut results: Vec<(&cache::CacheSpec, u64, u64)> = specs
        .par_iter()
        .map(|spec| {
            let (files, bytes) = get_spec_stats(spec, cutoff);
            (spec, files, bytes)
        })
        .collect();

    // If we have no filter and we are not in non-interactive ('yes') mode, show the TUI MultiSelect!
    if !has_filter && !yes {
        let items: Vec<String> = results
            .iter()
            .map(|(spec, files, bytes)| {
                let icon = get_cache_icon(&spec.name);
                format!(
                    "{} {:<25} • size: {:>10} • files: {}",
                    icon,
                    spec.label,
                    format_size(*bytes),
                    utils::format_count(*files)
                )
            })
            .collect();

        // Check bloated files by default, clean ones unchecked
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

        // Filter results to only selected ones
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

    if !dry_run && !yes {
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
            match clean_docker_cache(dry_run) {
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
                match clean_cache_path(path, cutoff, dry_run) {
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

        if dry_run {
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

    if !dry_run && actual_bytes_reclaimed > 0 {
        let timestamp = chrono::Utc::now()
            .format("%Y-%m-%d %H:%M:%S UTC")
            .to_string();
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
    if !dry_run {
        println!(
            "\n{} {}\nCleanup complete in {:.2?}.",
            "✔".green().bold(),
            "All selected caches have been cleaned.".green().bold(),
            duration
        );
    }

    Ok(())
}

fn run_project_clean(
    clean_path: &std::path::Path,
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

    let mut project_caches = scan_project_caches(&clean_path_abs, exclude);

    if project_caches.is_empty() {
        println!(
            "{}",
            "No local project caches (node_modules, target, venv) found.".green()
        );
        return Ok(());
    }

    // Interactive multi-select for project caches if yes is false
    if !yes {
        let items: Vec<String> = project_caches
            .iter()
            .map(|cache| {
                let icon = match cache.project_type {
                    "Rust" => "🦀",
                    "Node.js" => "🟢",
                    "Python" => "🐍",
                    "Java/Kotlin" => "☕",
                    "Custom" => "⚙️ ",
                    _ => "📂",
                };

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
        let timestamp = chrono::Utc::now()
            .format("%Y-%m-%d %H:%M:%S UTC")
            .to_string();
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

fn run_history() -> Result<()> {
    print_logo();
    let log = history::load_history();
    if log.entries.is_empty() {
        println!("{}", "No cleanup history found.".yellow());
        return Ok(());
    }

    println!("\n🧹 {}", "Cleanup History Log".bold().cyan());
    println!("{}", "─".repeat(50).dimmed());

    let mut total_runs = 0;
    let mut total_files = 0;
    let mut total_bytes = 0;

    for entry in &log.entries {
        let targets_str = entry.targets.join(", ");

        println!(
            "{} {}  •  {}",
            "●".cyan(),
            entry.timestamp.green(),
            entry.action_type.bold()
        );
        println!(
            "   {} {} files cleared  •  {}",
            "Reclaimed:".dimmed(),
            utils::format_count(entry.files_cleaned),
            format_size(entry.bytes_reclaimed).yellow().bold()
        );
        println!("   {} {}\n", "Targets:  ".dimmed(), targets_str.dimmed());

        total_runs += 1;
        total_files += entry.files_cleaned;
        total_bytes += entry.bytes_reclaimed;
    }

    println!("{}", "─".repeat(50).dimmed());
    println!(
        "{} {} runs  •  {} files  •  {}",
        "Total Summary:".bold().cyan(),
        total_runs,
        utils::format_count(total_files),
        format_size(total_bytes).bold().yellow()
    );

    Ok(())
}
