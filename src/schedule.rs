use anyhow::{anyhow, Result};
use colored::Colorize;
use std::io::Write as IoWrite;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledJob {
    pub name: String,
    pub cron: String,
    pub args: String,
}

fn get_exe_path() -> String {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "dustoff".to_string())
}

pub fn read_crontab() -> Result<String> {
    let output = Command::new("crontab").arg("-l").output();

    match output {
        Ok(out) => {
            if out.status.success() {
                Ok(String::from_utf8_lossy(&out.stdout).into_owned())
            } else {
                let stderr = String::from_utf8_lossy(&out.stderr);
                if stderr.contains("no crontab") {
                    Ok(String::new())
                } else {
                    Err(anyhow!("Failed to read crontab: {}", stderr.trim()))
                }
            }
        }
        Err(e) => Err(anyhow!("Could not execute crontab: {}", e)),
    }
}

pub fn write_crontab(content: &str) -> Result<()> {
    let mut child = Command::new("crontab")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| anyhow!("Could not execute crontab: {}", e))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(content.as_bytes())
            .map_err(|e| anyhow!("Failed to write to crontab stdin: {}", e))?;
    }

    let out = child
        .wait_with_output()
        .map_err(|e| anyhow!("Failed waiting for crontab process: {}", e))?;

    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        Err(anyhow!("Failed to update crontab: {}", stderr.trim()))
    }
}

pub fn run_schedule_add(name: &str, cron: &str, args: &str) -> Result<()> {
    let is_special = matches!(
        cron.trim(),
        "@reboot"
            | "@yearly"
            | "@annually"
            | "@monthly"
            | "@weekly"
            | "@daily"
            | "@midnight"
            | "@hourly"
    );
    let fields = cron.split_whitespace().count();
    if !is_special && fields != 5 {
        return Err(anyhow!(
            "Cron expression must have exactly 5 fields (e.g., \"0 2 * * *\") or a special shortcut (e.g., \"@reboot\"), found {}",
            fields
        ));
    }

    let current = read_crontab()?;
    let job = ScheduledJob {
        name: name.to_string(),
        cron: cron.to_string(),
        args: args.to_string(),
    };
    let updated = update_crontab_string(&current, &job);
    write_crontab(&updated)?;
    println!(
        "{} Successfully scheduled task '{}'.",
        "Done:".green(),
        name.bold()
    );
    Ok(())
}

pub fn run_schedule_remove(name: &str) -> Result<()> {
    let current = read_crontab()?;
    let jobs = parse_crontab_string(&current);
    if !jobs.iter().any(|j| j.name == name) {
        println!(
            "{} No scheduled task found with name '{}'.",
            "Warning:".yellow(),
            name.bold()
        );
        return Ok(());
    }

    let updated = remove_from_crontab_string(&current, name);
    write_crontab(&updated)?;
    println!(
        "{} Successfully removed scheduled task '{}'.",
        "Done:".green(),
        name.bold()
    );
    Ok(())
}

pub fn run_schedule_list() -> Result<()> {
    let current = read_crontab()?;
    let jobs = parse_crontab_string(&current);

    if jobs.is_empty() {
        println!("{}", "No scheduled dustoff tasks found.".yellow());
        return Ok(());
    }

    println!("{}", "DUSTOFF - Scheduled Clean Runs".bold().cyan());
    println!("{}", "=".repeat(80).cyan());
    println!(
        "{:<20} {:<15} {:<40}",
        "Task Name".bold(),
        "Schedule (Cron)".bold(),
        "Command Arguments".bold()
    );
    println!("{}", "-".repeat(80));

    for job in jobs {
        println!(
            "{:<20} {:<15} {:<40}",
            job.name.green(),
            job.cron.yellow(),
            job.args.dimmed()
        );
    }
    println!("{}", "=".repeat(80));
    Ok(())
}

/// Parses the crontab string and extracts any active dustoff-managed jobs.
pub fn parse_crontab_string(content: &str) -> Vec<ScheduledJob> {
    let mut jobs = Vec::new();
    let lines: Vec<&str> = content.lines().collect();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i].trim();
        if line.starts_with("# >>> DUSTOFF START: ") && line.ends_with(" >>>") {
            if let Some(name) = line
                .strip_prefix("# >>> DUSTOFF START: ")
                .and_then(|s| s.strip_suffix(" >>>"))
            {
                let name = name.to_string();
                if i + 1 < lines.len() {
                    let cmd_line = lines[i + 1].trim();
                    let tokens: Vec<&str> = cmd_line.split_whitespace().collect();
                    if tokens.len() >= 2 {
                        let is_special = tokens[0].starts_with('@');
                        if is_special {
                            let cron = tokens[0].to_string();
                            let args = tokens[2..].join(" ");
                            jobs.push(ScheduledJob { name, cron, args });
                        } else if tokens.len() >= 6 {
                            let cron = tokens[0..5].join(" ");
                            let args = tokens[6..].join(" ");
                            jobs.push(ScheduledJob { name, cron, args });
                        }
                    }
                }
            }
        }
        i += 1;
    }
    jobs
}

/// Updates the crontab string, replacing an existing job of the same name or appending a new one.
pub fn update_crontab_string(content: &str, job: &ScheduledJob) -> String {
    let exe_path = get_exe_path();
    let start_marker = format!("# >>> DUSTOFF START: {} >>>", job.name);
    let end_marker = format!("# <<< DUSTOFF END: {} <<<", job.name);
    let new_block = format!(
        "{}\n{} {} {}\n{}",
        start_marker, job.cron, exe_path, job.args, end_marker
    );

    let lines: Vec<&str> = content.lines().collect();
    let mut output = Vec::new();
    let mut in_block = false;
    let mut replaced = false;

    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        if line == start_marker {
            in_block = true;
            output.push(new_block.as_str());
            replaced = true;
            i += 1;
            continue;
        }
        if line == end_marker {
            in_block = false;
            i += 1;
            continue;
        }
        if in_block {
            i += 1;
            continue;
        }
        output.push(lines[i]);
        i += 1;
    }

    if !replaced {
        let mut result = content.trim_end().to_string();
        if !result.is_empty() {
            result.push('\n');
        }
        result.push_str(&new_block);
        result.push('\n');
        result
    } else {
        let mut result = output.join("\n");
        if !result.is_empty() {
            result.push('\n');
        }
        result
    }
}

/// Removes a scheduled job from the crontab string by name.
pub fn remove_from_crontab_string(content: &str, name: &str) -> String {
    let start_marker = format!("# >>> DUSTOFF START: {} >>>", name);
    let end_marker = format!("# <<< DUSTOFF END: {} <<<", name);

    let lines: Vec<&str> = content.lines().collect();
    let mut output = Vec::new();
    let mut in_block = false;

    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        if line == start_marker {
            in_block = true;
            i += 1;
            continue;
        }
        if line == end_marker {
            in_block = false;
            i += 1;
            continue;
        }
        if in_block {
            i += 1;
            continue;
        }
        output.push(lines[i]);
        i += 1;
    }

    let mut result = output.join("\n");
    if !result.is_empty() {
        result.push('\n');
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_crontab() {
        let sample = r#"
# Some user comments
0 5 * * 1 echo "hello"
# >>> DUSTOFF START: weekly_clean >>>
0 9 * * 1 /usr/bin/dustoff clean -y --older-than 14d
# <<< DUSTOFF END: weekly_clean <<<
# Another comment
"#;
        let jobs = parse_crontab_string(sample);
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].name, "weekly_clean");
        assert_eq!(jobs[0].cron, "0 9 * * 1");
        assert_eq!(jobs[0].args, "clean -y --older-than 14d");
    }

    #[test]
    fn test_add_new_job() {
        let initial = "0 5 * * 1 echo \"hello\"\n";
        let job = ScheduledJob {
            name: "nightly".to_string(),
            cron: "0 2 * * *".to_string(),
            args: "clean -y --path /tmp".to_string(),
        };
        let updated = update_crontab_string(initial, &job);
        assert!(updated.contains("# >>> DUSTOFF START: nightly >>>"));
        assert!(updated.contains("0 2 * * *"));
        assert!(updated.contains("clean -y --path /tmp"));
        assert!(updated.contains("# <<< DUSTOFF END: nightly <<<"));
        assert!(updated.starts_with("0 5 * * 1 echo \"hello\""));
    }

    #[test]
    fn test_update_existing_job() {
        let initial = r#"0 5 * * 1 echo "hello"
# >>> DUSTOFF START: nightly >>>
0 2 * * * /usr/bin/dustoff clean -y --path /tmp
# <<< DUSTOFF END: nightly <<<
# Other comment
"#;
        let job = ScheduledJob {
            name: "nightly".to_string(),
            cron: "0 4 * * *".to_string(),
            args: "clean -y".to_string(),
        };
        let updated = update_crontab_string(initial, &job);
        assert!(updated.contains("0 4 * * *"));
        assert!(updated.contains("clean -y"));
        assert!(!updated.contains("clean -y --path /tmp"));
        assert!(updated.contains("# Other comment"));
    }

    #[test]
    fn test_remove_job() {
        let initial = r#"0 5 * * 1 echo "hello"
# >>> DUSTOFF START: nightly >>>
0 2 * * * /usr/bin/dustoff clean -y --path /tmp
# <<< DUSTOFF END: nightly <<<
# Other comment
"#;
        let updated = remove_from_crontab_string(initial, "nightly");
        assert!(!updated.contains("nightly"));
        assert!(updated.contains("0 5 * * 1 echo \"hello\""));
        assert!(updated.contains("# Other comment"));
    }

    #[test]
    fn test_special_cron_shortcuts() {
        let sample = r#"
# Some user comments
# >>> DUSTOFF START: boot_clean >>>
@reboot /usr/bin/dustoff clean -y --older-than 7d
# <<< DUSTOFF END: boot_clean <<<
"#;
        let jobs = parse_crontab_string(sample);
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].name, "boot_clean");
        assert_eq!(jobs[0].cron, "@reboot");
        assert_eq!(jobs[0].args, "clean -y --older-than 7d");
    }
}
