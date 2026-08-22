use anyhow::Result;
use clap::{Parser, Subcommand};
use colored::Colorize;
use std::path::PathBuf;
use std::time::SystemTime;

mod cache;
mod commands;
mod config;
mod history;
mod project_scan;
mod schedule;
mod ui;
mod utils;

use commands::clean::{run_global_clean, run_project_clean, GlobalCleanOptions};
use commands::history::run_history;
use commands::scan::{run_global_scan, run_project_scan};
use utils::parse_duration;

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

        /// Also prune unused Docker/Podman data volumes (destructive)
        #[arg(long)]
        docker_volumes: bool,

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
            docker_volumes,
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
                let ignored_filters = [
                    ("--cargo", cargo),
                    ("--npm", npm),
                    ("--bun", bun),
                    ("--yarn", yarn),
                    ("--pnpm", pnpm),
                    ("--pip", pip),
                    ("--go", go),
                    ("--gradle", gradle),
                    ("--maven", maven),
                    ("--docker", docker),
                    ("--docker-volumes", docker_volumes),
                ]
                .into_iter()
                .filter(|&(_, set)| set)
                .map(|(flag, _)| flag)
                .collect::<Vec<_>>();
                if !ignored_filters.is_empty() {
                    println!(
                        "{} Global cache filters ({}) are not supported for local project cleanup. Ignoring them.",
                        "Warning:".yellow(),
                        ignored_filters.join(", ")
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
                run_global_clean(GlobalCleanOptions {
                    dry_run,
                    yes,
                    cutoff,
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
                    docker_volumes,
                })?;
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
