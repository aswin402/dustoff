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

const LOGO_TEXT: &str = r#"
  ______   __    __   ______   ________   ______   ________  ________ 
 /      \ /  |  /  | /      \ /        | /      \ /        |/        |
/$$$$$$  |$$ |  $$ |/$$$$$$  |$$$$$$$$/ /$$$$$$  |$$$$$$$$/ $$$$$$$$/ 
$$ |  $$ |$$ |  $$ |$$ \__$$/    $$ |   $$ |  $$ |$$ |__    $$ |__    
$$ |  $$ |$$ |  $$ |$$      \    $$ |   $$ |  $$ |$$    |   $$    |   
$$ |  $$ |$$ |  $$ | $$$$$$  |   $$ |   $$ |  $$ |$$$$$/    $$$$$/    
$$ |__$$ |$$ \__$$ |/  \__$$ |   $$ |   $$ \__$$ |$$ |      $$ |      
$$    $$/ $$    $$/  $$    $$/   $$ |   $$    $$/ $$ |      $$ |      
 $$$$$$/   $$$$$$/    $$$$$$/    $$/     $$$$$$/  $$/       $$/       
"#;

fn print_logo() {
    println!("{}", LOGO_TEXT.cyan().bold());
    println!("  Sleek & Blazing Fast Developer Tool Cache Cleaner for Linux\n");
}

#[derive(Parser)]
#[command(
    name = "dustoff",
    version = "0.1.5",
    before_help = LOGO_TEXT,
    about = "Sleek and blazing fast developer tool cache cleaner for Linux",
    long_about = "dustoff is a fast, safe, and modern command-line utility written in Rust to help developers detect, inspect, and clean bloated caches and build outputs (e.g., target, node_modules, npm cache, pip cache, go build cache) to reclaim disk space."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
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
        Commands::Scan { path, exclude } => {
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
        Commands::Clean {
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
        } => {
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
        Commands::History => {
            run_history()?;
        }
        Commands::Schedule { command } => match command {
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
    }

    Ok(())
}

fn run_global_scan() -> Result<()> {
    print_logo();
    println!("{}", "Scanning global developer caches...".cyan());
    let specs = get_cache_specs();

    // Compute stats in parallel
    let results: Vec<(&cache::CacheSpec, u64, u64)> = specs
        .par_iter()
        .map(|spec| {
            let (files, bytes) = get_spec_stats(spec, None);
            (spec, files, bytes)
        })
        .collect();

    println!(
        "\n{}",
        "DUSTOFF - Global Developer Caches Scan Results"
            .bold()
            .cyan()
    );
    println!("{}", "=".repeat(85).cyan());
    println!(
        "{:<28} {:<12} {:<12} {:<15} {:<15}",
        "Cache Name".bold(),
        "Paths Count".bold(),
        "File Count".bold(),
        "Total Size".bold(),
        "Status".bold()
    );
    println!("{}", "-".repeat(85));

    let mut total_files = 0;
    let mut total_bytes = 0;

    for (spec, files, bytes) in &results {
        let (size_str, status_str) = if *files > 0 {
            (format_size(*bytes).yellow(), "Bloated".red())
        } else {
            ("0 B".dimmed(), "Clean".green())
        };

        println!(
            "{:<28} {:<12} {:<12} {:<15} {:<15}",
            spec.label.green(),
            spec.paths.len(),
            files,
            size_str,
            status_str
        );
        println!("  {}", spec.description.dimmed());
        total_files += files;
        total_bytes += bytes;
    }

    println!("{}", "=".repeat(85));
    println!(
        "{:<28} {:<12} {:<12} {:<15}",
        "Total Reclaimable".bold(),
        "",
        total_files.to_string().bold(),
        format_size(total_bytes).bold().yellow()
    );

    println!(
        "\nRun {} to clean these caches.",
        "dustoff clean".bold().cyan()
    );
    Ok(())
}

fn run_project_scan(scan_path: &std::path::Path, exclude: &[String]) -> Result<()> {
    print_logo();
    let scan_path_abs =
        std::fs::canonicalize(scan_path).unwrap_or_else(|_| scan_path.to_path_buf());

    println!(
        "{} project caches under: {}",
        "Scanning".cyan(),
        scan_path_abs.display().to_string().bold()
    );

    let project_caches = scan_project_caches(&scan_path_abs, exclude);

    if project_caches.is_empty() {
        println!(
            "\n{}",
            "No local project caches (node_modules, target, venv) found.".green()
        );
        return Ok(());
    }

    println!(
        "\n{}",
        "DUSTOFF - Local Project Caches Scan Results".bold().cyan()
    );
    println!("{}", "=".repeat(105).cyan());
    println!(
        "{:<15} {:<18} {:<12} {:<15} {:<40}",
        "Project Type".bold(),
        "Cache Type".bold(),
        "File Count".bold(),
        "Size".bold(),
        "Location".bold()
    );
    println!("{}", "-".repeat(105));

    let mut total_files = 0;
    let mut total_bytes = 0;

    for cache in &project_caches {
        println!(
            "{:<15} {:<18} {:<12} {:<15} {:<40}",
            cache.project_type.green(),
            cache.name,
            cache.file_count,
            format_size(cache.size_bytes).yellow(),
            cache.path.display().to_string().dimmed()
        );
        total_files += cache.file_count;
        total_bytes += cache.size_bytes;
    }

    println!("{}", "=".repeat(105));
    println!(
        "{:<15} {:<18} {:<12} {:<15}",
        "Total Reclaimable".bold(),
        "",
        total_files.to_string().bold(),
        format_size(total_bytes).bold().yellow()
    );

    println!(
        "\nRun {} to clean these directories.",
        format!("dustoff clean --path {}", scan_path.display())
            .bold()
            .cyan()
    );
    Ok(())
}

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
    print_logo();
    let mut specs = get_cache_specs();

    // If specific flags are set, only retain those specs
    let has_filter = cargo || npm || bun || yarn || pnpm || pip || go || gradle || maven || docker;
    if has_filter {
        specs.retain(|spec| match spec.name {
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
                format!(
                    "{} (files: {}, size: {})",
                    spec.label,
                    files,
                    format_size(*bytes).yellow()
                )
            })
            .collect();

        // Check bloated files by default, clean ones unchecked
        let defaults: Vec<bool> = results.iter().map(|(_, files, _)| *files > 0).collect();

        if items.is_empty() {
            println!("{}", "No caches found on system.".yellow());
            return Ok(());
        }

        let selections = MultiSelect::with_theme(&ColorfulTheme::default())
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
        "\nFound {} files matching criteria, totaling {}",
        total_files.to_string().bold(),
        format_size(total_bytes).bold().yellow()
    );

    if !dry_run && !yes {
        let prompt_msg = format!(
            "Do you want to proceed with deleting {} of files?",
            format_size(total_bytes).bold().yellow()
        );
        if !Confirm::with_theme(&ColorfulTheme::default())
            .with_prompt(prompt_msg)
            .default(false)
            .interact()?
        {
            println!("{}", "Operation aborted.".red());
            return Ok(());
        }
    }

    println!("\n{}", "Cleaning selected caches...".cyan());

    for &(spec, _, _) in &results {
        println!("Cleaning {}...", spec.label.cyan());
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
                "  {} Would delete {} files ({})",
                "Dry-run:".yellow(),
                deleted_files,
                format_size(deleted_bytes)
            );
        } else {
            println!(
                "  {} Deleted {} files ({})",
                "Done:".green(),
                deleted_files,
                format_size(deleted_bytes)
            );
        }
    }

    if !dry_run && total_bytes > 0 {
        let timestamp = chrono::Utc::now()
            .format("%Y-%m-%d %H:%M:%S UTC")
            .to_string();
        let targets = results
            .iter()
            .map(|(spec, _, _)| spec.name.to_string())
            .collect();
        let entry = history::HistoryEntry {
            timestamp,
            action_type: "Clean Global".to_string(),
            bytes_reclaimed: total_bytes,
            files_cleaned: total_files,
            targets,
        };
        history::append_history_entry(entry);
    }

    if !dry_run {
        println!(
            "\n{}",
            "Cleanup complete! All selected caches have been cleaned."
                .green()
                .bold()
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
    print_logo();
    let clean_path_abs =
        std::fs::canonicalize(clean_path).unwrap_or_else(|_| clean_path.to_path_buf());

    println!(
        "{} project caches under: {}",
        "Scanning".cyan(),
        clean_path_abs.display().to_string().bold()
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
                format!(
                    "{:<12} ({:<10}) - {}",
                    cache.project_type,
                    format_size(cache.size_bytes),
                    cache.path.display().to_string().dimmed()
                )
            })
            .collect();

        let defaults = vec![true; project_caches.len()];

        let selections = MultiSelect::with_theme(&ColorfulTheme::default())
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
        "\nFound {} local caches across projects, totaling {}",
        project_caches.len().to_string().bold(),
        format_size(total_bytes).bold().yellow()
    );

    if !dry_run && !yes {
        let prompt_msg = format!(
            "Do you want to proceed with deleting these {} project caches ({} files)?",
            project_caches.len(),
            total_files
        );
        if !Confirm::with_theme(&ColorfulTheme::default())
            .with_prompt(prompt_msg)
            .default(false)
            .interact()?
        {
            println!("{}", "Operation aborted.".red());
            return Ok(());
        }
    }

    println!("\n{}", "Cleaning project directories...".cyan());

    for cache in &project_caches {
        if dry_run {
            println!(
                "  {} Would delete {} ({}): {}",
                "Dry-run:".yellow(),
                cache.name.bold(),
                format_size(cache.size_bytes),
                cache.path.display().to_string().dimmed()
            );
        } else {
            println!(
                "Deleting {} ({}) at {}...",
                cache.name.cyan(),
                format_size(cache.size_bytes).yellow(),
                cache.path.display().to_string().dimmed()
            );
            match remove_dir_all_force(&cache.path) {
                Ok(_) => {}
                Err(e) => {
                    eprintln!("  {} Failed to delete: {}", "Error:".red(), e);
                }
            }
        }
    }

    if !dry_run && total_bytes > 0 {
        let timestamp = chrono::Utc::now()
            .format("%Y-%m-%d %H:%M:%S UTC")
            .to_string();
        let targets = project_caches.iter().map(|c| c.name.clone()).collect();
        let entry = history::HistoryEntry {
            timestamp,
            action_type: "Clean Local".to_string(),
            bytes_reclaimed: total_bytes,
            files_cleaned: total_files,
            targets,
        };
        history::append_history_entry(entry);
    }

    if !dry_run {
        println!(
            "\n{}",
            "Cleanup complete! All local project caches have been removed."
                .green()
                .bold()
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

    println!("{}", "DUSTOFF - Cleanup History Log".bold().cyan());
    println!("{}", "=".repeat(95).cyan());
    println!(
        "{:<22} {:<15} {:<15} {:<15} {:<20}",
        "Date & Time".bold(),
        "Action".bold(),
        "Files Cleaned".bold(),
        "Size Reclaimed".bold(),
        "Targets Affected".bold()
    );
    println!("{}", "-".repeat(95));

    let mut total_runs = 0;
    let mut total_files = 0;
    let mut total_bytes = 0;

    for entry in &log.entries {
        let targets_str = entry.targets.join(", ");
        let targets_truncated = if targets_str.len() > 20 {
            format!("{}...", &targets_str[..17])
        } else {
            targets_str
        };

        println!(
            "{:<22} {:<15} {:<15} {:<15} {:<20}",
            entry.timestamp.green(),
            entry.action_type.cyan(),
            entry.files_cleaned,
            format_size(entry.bytes_reclaimed).yellow(),
            targets_truncated.dimmed()
        );
        total_runs += 1;
        total_files += entry.files_cleaned;
        total_bytes += entry.bytes_reclaimed;
    }

    println!("{}", "=".repeat(95));
    println!(
        "{}: {} | {}: {} | {}: {}",
        "Total Clean Runs".bold().cyan(),
        total_runs,
        "Total Files Cleared".bold().cyan(),
        total_files,
        "Total Reclaimed All-Time".bold().yellow(),
        format_size(total_bytes).bold().yellow()
    );

    Ok(())
}
