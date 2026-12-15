const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];

#[expect(clippy::cast_precision_loss, reason = "a size shown with one decimal needs no more precision")]
fn as_f64(value: u64) -> f64 {
    value as f64
}

pub fn size(bytes: u64) -> String {
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = as_f64(bytes);
    let mut unit = "B";
    for name in UNITS {
        value /= 1000.0;
        unit = name;
        if value < 999.95 {
            break;
        }
    }
    let text = format!("{value:.1}");
    let text = text.strip_suffix(".0").unwrap_or(&text);
    format!("{text} {unit}")
}

pub fn count(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

#[expect(clippy::cast_precision_loss, reason = "a rounded display value")]
pub fn short(value: u64) -> String {
    match value {
        0..10_000 => count(value),
        10_000..999_500 => format!("{:.0}k", value as f64 / 1e3),
        _ => format!("{:.1}M", value as f64 / 1e6),
    }
}

pub fn seconds(value: f64) -> String {
    if value < 10.0 { format!("{value:.1} s") } else { format!("{value:.0} s") }
}

pub fn ago(then: u64, now: u64) -> String {
    let seconds = now.saturating_sub(then);
    match seconds {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", seconds / 60),
        3600..86_400 => format!("{} h ago", seconds / 3600),
        86_400..172_800 => "yesterday".into(),
        _ => format!("{} days ago", seconds / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_like_the_finder() {
        assert_eq!(size(0), "0 B");
        assert_eq!(size(999), "999 B");
        assert_eq!(size(1000), "1 KB");
        assert_eq!(size(129_700_000), "129.7 MB");
        assert_eq!(size(18_000_000_000), "18 GB");
        assert_eq!(size(382_900_000_000), "382.9 GB");
        assert_eq!(size(999_990_000_000), "1 TB");
    }

    #[test]
    fn ages_read_naturally() {
        assert_eq!(ago(100, 130), "just now");
        assert_eq!(ago(0, 7200), "2 h ago");
        assert_eq!(ago(0, 90_000), "yesterday");
        assert_eq!(ago(0, 3 * 86_400), "3 days ago");
    }

    #[test]
    fn counts_group_thousands() {
        assert_eq!(count(7), "7");
        assert_eq!(count(1234), "1 234");
        assert_eq!(count(6_403_174), "6 403 174");
    }

    #[test]
    fn short_counts_round() {
        assert_eq!(short(987), "987");
        assert_eq!(short(9_876), "9 876");
        assert_eq!(short(284_713), "285k");
        assert_eq!(short(999_700), "1.0M");
        assert_eq!(short(2_373_183), "2.4M");
    }
}
