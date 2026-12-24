//! What is read from the net. It is done by `curl`, away from the screen.

use std::process::Command;

use anyhow::{Context, Result, ensure};

pub fn curl(args: &[&str]) -> Result<Vec<u8>> {
    let done = Command::new("curl").args(["-sSfL", "--proto", "=https", "--connect-timeout", "15"]).args(args).output().context("curl is not installed")?;
    ensure!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr).trim());
    Ok(done.stdout)
}
