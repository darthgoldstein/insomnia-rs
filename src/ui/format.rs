//! Human-readable formatting for sizes, durations and times.

pub fn format_size(n: usize) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1024 * 1024 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else {
        format!("{:.1} MB", n as f64 / 1024.0 / 1024.0)
    }
}

pub fn format_time(ms: u128) -> String {
    if ms < 1000 {
        format!("{ms} ms")
    } else {
        format!("{:.2} s", ms as f64 / 1000.0)
    }
}

pub fn time_ago(secs_then: u64) -> String {
    let now = crate::model::now_secs();
    let d = now.saturating_sub(secs_then);
    match d {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", d / 60),
        3600..=86399 => format!("{} hr ago", d / 3600),
        _ => format!("{} days ago", d / 86400),
    }
}
