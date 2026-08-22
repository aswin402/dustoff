use std::io::{self, IsTerminal, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use colored::Colorize;
use dialoguer::console::style;
use dialoguer::theme::ColorfulTheme;

/// Colors used by the breakdown bar. Single source of truth for the
/// style mapping; previously duplicated as magic strings across modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarColor {
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    BrightYellow,
    BrightCyan,
    White,
}

impl BarColor {
    pub fn paint(self, text: &str) -> String {
        match self {
            BarColor::Red => text.red().to_string(),
            BarColor::Green => text.green().to_string(),
            BarColor::Yellow => text.yellow().to_string(),
            BarColor::Blue => text.blue().to_string(),
            BarColor::Magenta => text.magenta().to_string(),
            BarColor::Cyan => text.cyan().to_string(),
            BarColor::BrightYellow => text.bright_yellow().to_string(),
            BarColor::BrightCyan => text.bright_cyan().to_string(),
            BarColor::White => text.white().to_string(),
        }
    }
}

/// Color assignment for built-in global caches.
pub fn bar_color_for_cache(name: &str) -> BarColor {
    match name {
        "cargo" => BarColor::Red,
        "npm" | "pip" => BarColor::Green,
        "bun" => BarColor::Yellow,
        "yarn" | "maven" => BarColor::Blue,
        "pnpm" => BarColor::BrightYellow,
        "go" => BarColor::Cyan,
        "gradle" => BarColor::Magenta,
        "docker" => BarColor::BrightCyan,
        _ => BarColor::White,
    }
}

/// Color assignment for local project types.
pub fn bar_color_for_project(project_type: &str) -> BarColor {
    match project_type {
        "Rust" => BarColor::Red,
        "Node.js" => BarColor::Green,
        "Python" => BarColor::Yellow,
        "Java/Kotlin" => BarColor::Magenta,
        _ => BarColor::White,
    }
}

/// Animations require an interactive terminal and are disabled explicitly
/// via `DUSTOFF_NO_ANIMATION=1` (used by tests and CI).
pub fn animations_enabled() -> bool {
    io::stdout().is_terminal() && std::env::var_os("DUSTOFF_NO_ANIMATION").is_none()
}

/// Breakdown-bar width derived from the real terminal size, so narrow
/// terminals no longer get a wrapped bar.
pub fn bar_width() -> usize {
    let cols = dialoguer::console::Term::stdout()
        .size_checked()
        .map(|(_, columns)| columns as usize);
    match cols {
        Some(cols) if cols >= 62 => (cols - 42).clamp(20, 60),
        _ => 50,
    }
}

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

pub fn get_custom_theme() -> ColorfulTheme {
    ColorfulTheme {
        prompt_prefix: style("❯".to_string()).cyan().bold(),
        prompt_suffix: style(String::new()),
        success_prefix: style("✔".to_string()).green().bold(),
        success_suffix: style(String::new()),
        checked_item_prefix: style("✔".to_string()).green().bold(),
        unchecked_item_prefix: style("☐".to_string()).dim(),
        active_item_prefix: style("❯".to_string()).cyan().bold(),
        inactive_item_prefix: style(" ".to_string()),
        ..Default::default()
    }
}

type Segment<'a> = (&'a str, u64, BarColor);

/// Distributes `width` cells across non-empty segments proportional to
/// their byte share, guaranteeing every visible segment at least one cell
/// and the exact total width.
fn allocate_counts(items: &[Segment], width: usize) -> Vec<(BarColor, usize)> {
    let mut segments: Vec<(u64, BarColor, usize)> = items
        .iter()
        .filter(|&&(_, bytes, _)| bytes > 0)
        .map(|&(_, bytes, color)| (bytes, color, 0))
        .collect();

    if segments.is_empty() || width == 0 {
        return Vec::new();
    }

    let mut remaining_width = width;
    if segments.len() <= width {
        for seg in &mut segments {
            seg.2 = 1;
            remaining_width -= 1;
        }
    } else {
        segments.sort_by_key(|&(bytes, _, _)| std::cmp::Reverse(bytes));
        for seg in segments.iter_mut().take(width) {
            seg.2 = 1;
        }
        remaining_width = 0;
    }

    if remaining_width > 0 {
        let total_active_bytes: u64 = segments.iter().map(|&(bytes, _, _)| bytes).sum();
        let mut allocated = 0;
        for seg in &mut segments {
            let share = seg.0 as f64 / total_active_bytes as f64;
            let extra = (share * remaining_width as f64).round() as usize;
            seg.2 += extra;
            allocated += extra;
        }

        if allocated > remaining_width {
            let mut diff = allocated - remaining_width;
            while diff > 0 {
                if let Some(seg) = segments.iter_mut().filter(|s| s.2 > 1).max_by_key(|s| s.0) {
                    seg.2 -= 1;
                    diff -= 1;
                } else {
                    break;
                }
            }
        } else if allocated < remaining_width {
            let diff = remaining_width - allocated;
            if let Some(max_seg) = segments.iter_mut().max_by_key(|s| s.0) {
                max_seg.2 += diff;
            }
        }
    }

    segments
        .into_iter()
        .map(|(_, color, count)| (color, count))
        .collect()
}

/// Static (non-animated) breakdown bar string.
pub fn breakdown_bar_string(items: &[Segment], total_bytes: u64, width: usize) -> String {
    let counts = allocate_counts(items, width);
    if counts.is_empty() {
        return format!("[{}]", "░".repeat(width).dimmed());
    }
    let body: String = counts
        .iter()
        .map(|&(color, count)| color.paint(&"█".repeat(count)))
        .collect();
    format!("[{body}]")
}

/// Prints the breakdown bar with a left-to-right fill animation on
/// interactive terminals; falls back to a plain single-line print otherwise.
pub fn print_breakdown_bar(items: &[Segment], total_bytes: u64) {
    let width = bar_width();
    let counts = allocate_counts(items, width);
    let chunks: Vec<String> = counts
        .iter()
        .filter(|&&(_, count)| count > 0)
        .map(|&(color, count)| color.paint(&"█".repeat(count)))
        .collect();

    if !animations_enabled() || chunks.is_empty() {
        println!("{}", breakdown_bar_string(items, total_bytes, width));
        return;
    }

    let track = "░".repeat(width).dimmed().to_string();
    let step_delay = Duration::from_millis((400 / chunks.len() as u64).clamp(6, 24));
    let mut shown = String::new();
    for chunk in &chunks {
        shown.push_str(chunk);
        print!("\r\x1b[2K[{shown}{track}]");
        let _ = io::stdout().flush();
        thread::sleep(step_delay);
    }
    println!("\r\x1b[2K[{}]", chunks.concat());
}

const SPINNER_FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// Live progress spinner drawn on stdout while a blocking scan runs.
/// Shows a monotonically increasing tick count plus elapsed time; inert
/// (no output, no thread) when animations are disabled.
pub struct ScanSpinner {
    stop: Arc<AtomicBool>,
    counter: Arc<AtomicU64>,
    label: String,
    handle: Option<JoinHandle<()>>,
    enabled: bool,
}

impl ScanSpinner {
    pub fn start(label: impl Into<String>) -> Self {
        let enabled = animations_enabled();
        let mut spinner = Self {
            stop: Arc::new(AtomicBool::new(false)),
            counter: Arc::new(AtomicU64::new(0)),
            label: label.into(),
            handle: None,
            enabled,
        };
        if !enabled {
            return spinner;
        }

        let stop = Arc::clone(&spinner.stop);
        let counter = Arc::clone(&spinner.counter);
        let label = spinner.label.clone();
        spinner.handle = Some(thread::spawn(move || {
            let start = Instant::now();
            let mut frame = 0;
            while !stop.load(Ordering::Relaxed) {
                let done = counter.load(Ordering::Relaxed);
                let detail = if done > 0 {
                    format!(" · {}", done.to_string().dimmed())
                } else {
                    String::new()
                };
                let line = format!(
                    "\r\x1b[2K{} {}{} · {:.1?}",
                    SPINNER_FRAMES[frame % SPINNER_FRAMES.len()].cyan().bold(),
                    label.bold(),
                    detail,
                    start.elapsed()
                );
                let _ = io::stdout().write_all(line.as_bytes());
                let _ = io::stdout().flush();
                thread::sleep(Duration::from_millis(80));
                frame += 1;
            }
        }));
        spinner
    }

    /// Marks one unit of work complete (e.g. one scanned cache spec).
    pub fn tick(&self) {
        self.counter.fetch_add(1, Ordering::Relaxed);
    }

    /// Stops the animation and clears its line; safe to call multiple times.
    pub fn finish(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        if self.enabled {
            let _ = io::stdout().write_all(b"\r\x1b[2K");
            let _ = io::stdout().flush();
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_allocate_counts_preserves_total_width() {
        let items: Vec<Segment> = vec![
            ("a", 700, BarColor::Red),
            ("b", 200, BarColor::Green),
            ("c", 100, BarColor::Blue),
        ];
        let counts = allocate_counts(&items, 50);
        assert_eq!(counts.iter().map(|c| c.1).sum::<usize>(), 50);
        assert_eq!(counts.len(), 3);
    }

    #[test]
    fn test_allocate_counts_caps_at_segment_count() {
        let items: Vec<Segment> = vec![("a", 5, BarColor::Red), ("b", 5, BarColor::Green)];
        let counts = allocate_counts(&items, 50);
        assert_eq!(counts.iter().map(|c| c.1).sum::<usize>(), 50);
    }

    #[test]
    fn test_zero_total_yields_empty_bar() {
        let items: Vec<Segment> = vec![("a", 0, BarColor::Red)];
        assert!(allocate_counts(&items, 10).is_empty());
        assert_eq!(
            breakdown_bar_string(&items, 0, 10),
            format!("[{}]", "░".repeat(10).dimmed())
        );
    }

    #[test]
    fn test_every_reserved_cache_name_has_a_color() {
        // Mirrors the reserved names validated in config.rs; each must map
        // to a defined color rather than the white default.
        for name in [
            "cargo", "npm", "bun", "yarn", "pnpm", "pip", "go", "gradle", "maven", "docker",
        ] {
            assert_ne!(
                bar_color_for_cache(name),
                BarColor::White,
                "cache '{name}' fell back to default color"
            );
        }
    }
}
