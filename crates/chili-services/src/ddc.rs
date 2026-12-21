//! Brightness of external monitors, through DDC/CI with ddcutil.

use anyhow::{Context, Result, bail};
use tokio::process::Command;

/// The VCP feature of the brightness.
const BRIGHTNESS: &str = "10";

#[derive(Debug, Clone)]
pub struct Ddc {
    /// I2C buses of the monitors that answer, the first one is read.
    buses: Vec<u32>,
}

impl Ddc {
    /// Monitors that cannot be controlled are left out by ddcutil.
    pub async fn find() -> Option<Self> {
        let output = ddcutil(&["--terse", "detect"]).await.ok()?;
        let buses: Vec<u32> = output
            .split("\n\n")
            .filter(|display| display.starts_with("Display "))
            .filter_map(|display| {
                display
                    .lines()
                    .find_map(|line| line.trim().strip_prefix("I2C bus:"))
                    .and_then(|path| path.trim().strip_prefix("/dev/i2c-"))
                    .and_then(|number| number.parse().ok())
            })
            .collect();
        (!buses.is_empty()).then_some(Self { buses })
    }

    pub async fn percent(&self) -> Result<u8> {
        let (current, max) = self.read(self.buses[0]).await?;
        Ok((f64::from(current.min(max)) / f64::from(max) * 100.0).round() as u8)
    }

    /// All the monitors get the same brightness.
    pub async fn set(&self, percent: u8) -> Result<()> {
        for &bus in &self.buses {
            let (_, max) = self.read(bus).await?;
            let raw = (f64::from(max) * f64::from(percent.min(100)) / 100.0).round() as u32;
            ddcutil(&[
                "--bus",
                &bus.to_string(),
                "--noverify",
                "setvcp",
                BRIGHTNESS,
                &raw.to_string(),
            ])
            .await?;
        }
        Ok(())
    }

    async fn read(&self, bus: u32) -> Result<(u32, u32)> {
        let output = ddcutil(&["--bus", &bus.to_string(), "--terse", "getvcp", BRIGHTNESS]).await?;
        parse_reading(&output).with_context(|| format!("unexpected answer: {}", output.trim()))
    }
}

/// Such as "VCP 10 C 73 100": a continuous feature, its value and the maximum.
fn parse_reading(output: &str) -> Option<(u32, u32)> {
    let mut words = output.split_whitespace();
    if words.next()? != "VCP" || words.next()? != BRIGHTNESS || words.next()? != "C" {
        return None;
    }
    let current = words.next()?.parse().ok()?;
    let max = words.next()?.parse().ok().filter(|max| *max > 0)?;
    Some((current, max))
}

async fn ddcutil(arguments: &[&str]) -> Result<String> {
    let output = Command::new("ddcutil")
        .args(arguments)
        .kill_on_drop(true)
        .output()
        .await
        .context("ddcutil does not run")?;
    if !output.status.success() {
        bail!(
            "ddcutil {}: {}",
            arguments.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_is_parsed() {
        assert_eq!(parse_reading("VCP 10 C 73 100\n"), Some((73, 100)));
        assert_eq!(parse_reading("VCP 10 C 5 0\n"), None);
        assert_eq!(parse_reading("VCP 10 ERR\n"), None);
    }
}
