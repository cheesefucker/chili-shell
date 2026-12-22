//! What the computer is: its name, its kernel, how long it is up, how worn its battery is.

use std::fs;

pub fn name() -> String {
    fs::read_to_string("/proc/sys/kernel/hostname").map(|s| s.trim().to_owned()).unwrap_or_default()
}

pub fn kernel() -> String {
    fs::read_to_string("/proc/sys/kernel/osrelease").map(|s| s.trim().to_owned()).unwrap_or_default()
}

/// Seconds since the start.
pub fn uptime() -> f64 {
    fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|n| n.parse().ok()))
        .unwrap_or(0.0)
}

/// How much of its first capacity the battery keeps, in percent.
pub fn health() -> Option<f64> {
    let read = |path: std::path::PathBuf| fs::read_to_string(path).ok()?.trim().parse::<f64>().ok();
    for entry in fs::read_dir("/sys/class/power_supply").ok()?.flatten() {
        let path = entry.path();
        if fs::read_to_string(path.join("type")).is_ok_and(|t| t.trim() == "Battery") {
            let full = read(path.join("energy_full")).or_else(|| read(path.join("charge_full")))?;
            let design = read(path.join("energy_full_design")).or_else(|| read(path.join("charge_full_design")))?;
            if design > 0.0 {
                return Some(full / design * 100.0);
            }
        }
    }
    None
}

/// A span of time as the shell writes it: `2d 3h`, `4h 10m`, `12m`, `40s`.
pub fn span(seconds: f64) -> String {
    let minutes = (seconds / 60.0).floor() as u64;
    let hours = minutes / 60;
    let days = hours / 24;
    if days > 0 {
        format!("{days}d {}h", hours % 24)
    } else if hours > 0 {
        format!("{hours}h {}m", minutes % 60)
    } else if minutes > 0 {
        format!("{minutes}m")
    } else {
        format!("{}s", seconds.max(0.0).floor())
    }
}
