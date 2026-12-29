//! What is read from the net. It is done by `curl`, away from the screen.

use std::{
    io::Write,
    process::{Command, Stdio},
};

use anyhow::{Context, Result, ensure};

pub fn curl(args: &[&str]) -> Result<Vec<u8>> {
    run(&["-sSfL", "--proto", "=https", "--connect-timeout", "15"], args, b"")
}

/// The options with the addresses go past the arguments, where every user of the computer could see them.
pub fn quiet(args: &[&str], options: &str) -> Result<Vec<u8>> {
    run(&["-sSfL", "--proto", "=https", "--connect-timeout", "15", "-K", "-"], args, options.as_bytes())
}

/// Asks a server that may be on this very computer. The body, if there is one, is JSON.
pub fn near(args: &[&str], body: &[u8]) -> Result<Vec<u8>> {
    let sends: &[&str] = if body.is_empty() { &[] } else { &["-H", "Content-Type: application/json", "--data-binary", "@-"] };
    run(&[&["-sS", "--proto", "=http,https", "--connect-timeout", "5"], sends].concat(), args, body)
}

fn run(first: &[&str], args: &[&str], input: &[u8]) -> Result<Vec<u8>> {
    let mut child = Command::new("curl")
        .args(first)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("curl is not installed")?;
    if let Some(mut to) = child.stdin.take() {
        // One that ends early tells why itself.
        let _ = to.write_all(input);
    }
    let done = child.wait_with_output()?;
    ensure!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr).trim());
    Ok(done.stdout)
}
