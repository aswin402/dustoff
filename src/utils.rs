use std::time::Duration;

/// Formats a byte size into human-readable format.
pub fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    const TB: u64 = GB * 1024;

    if bytes >= TB {
        format!("{:.2} TB", bytes as f64 / TB as f64)
    } else if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.2} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

/// Parses a duration string (e.g. "7d", "30d", "12h") into a Duration.
pub fn parse_duration(s: &str) -> Option<Duration> {
    let s = s.trim().to_lowercase();
    if s.is_empty() {
        return None;
    }

    let mut number_part = String::new();
    let mut unit_part = String::new();

    for c in s.chars() {
        if c.is_ascii_digit() {
            number_part.push(c);
        } else {
            unit_part.push(c);
        }
    }

    let num: u64 = number_part.parse().ok()?;
    let seconds_per_unit = match unit_part.as_str() {
        "d" | "day" | "days" => 24 * 3600,
        "h" | "hour" | "hours" => 3600,
        "m" | "min" | "mins" | "minute" | "minutes" => 60,
        "s" | "sec" | "secs" | "second" | "seconds" => 1,
        "" => 24 * 3600, // default to days
        _ => return None,
    };

    let seconds = num.checked_mul(seconds_per_unit)?;
    Some(Duration::from_secs(seconds))
}

/// Parses a size string (e.g. "2.096GB (24%)", "35.76MB") into bytes count.
pub fn parse_size(s: &str) -> Option<u64> {
    let s = s.split('(').next()?.trim();
    let s = s.to_lowercase();
    if s.is_empty() {
        return None;
    }
    let suffix_start = s.chars().position(|c| c.is_alphabetic())?;
    let (num_str, suffix) = s.split_at(suffix_start);
    let num: f64 = num_str.trim().parse().ok()?;

    let multiplier = match suffix {
        "tb" | "t" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        "gb" | "g" => 1024.0 * 1024.0 * 1024.0,
        "mb" | "m" => 1024.0 * 1024.0,
        "kb" | "k" => 1024.0,
        "b" => 1.0,
        _ => return None,
    };
    Some((num * multiplier) as u64)
}

/// Formats a count with commas.
pub fn format_count(count: u64) -> String {
    let s = count.to_string();
    let bytes = s.as_bytes();
    let mut result = String::new();
    let len = bytes.len();
    for (i, &byte) in bytes.iter().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            result.push(',');
        }
        result.push(byte as char);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_size() {
        assert_eq!(parse_size("0B"), Some(0));
        assert_eq!(parse_size("0B (0%)"), Some(0));
        assert_eq!(parse_size("20.48kB"), Some(20971));
        assert_eq!(parse_size("35.76MB"), Some(37497077));
        assert_eq!(parse_size("2.096GB"), Some(2250562863));
        assert_eq!(parse_size("2.096GB (24%)"), Some(2250562863));
        assert_eq!(parse_size("invalid"), None);
    }

    #[test]
    fn test_format_count() {
        assert_eq!(format_count(0), "0");
        assert_eq!(format_count(999), "999");
        assert_eq!(format_count(1000), "1,000");
        assert_eq!(format_count(1250350), "1,250,350");
    }

    #[test]
    fn test_parse_duration_rejects_overflow() {
        assert_eq!(parse_duration("18446744073709551615d"), None);
    }
}
