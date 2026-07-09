use colored::Colorize;
use dialoguer::theme::ColorfulTheme;

pub fn print_logo() {
    println!(
        "\n{} {} • {}",
        "🧹 dustoff".cyan().bold(),
        format!("v{}", env!("CARGO_PKG_VERSION")).magenta(),
        "Sleek developer tool cache cleaner".dimmed()
    );
}

pub fn print_header(action: &str, target: &str) {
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
pub fn get_custom_theme() -> ColorfulTheme {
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

pub fn get_breakdown_bar(items: &[(&str, u64, &str)], total_bytes: u64, width: usize) -> String {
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

pub fn get_cache_icon(name: &str) -> &'static str {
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

pub fn get_project_icon(project_type: &str) -> &'static str {
    match project_type {
        "Rust" => "🦀",
        "Node.js" => "🟢",
        "Python" => "🐍",
        "Java/Kotlin" => "☕",
        "Custom" => "⚙️ ",
        _ => "📂",
    }
}
