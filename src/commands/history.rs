use anyhow::Result;
use colored::Colorize;

use crate::history;
use crate::ui::print_logo;
use crate::utils::{format_count, format_size};

pub fn run_history() -> Result<()> {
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
            format_count(entry.files_cleaned),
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
        format_count(total_files),
        format_size(total_bytes).bold().yellow()
    );

    Ok(())
}
