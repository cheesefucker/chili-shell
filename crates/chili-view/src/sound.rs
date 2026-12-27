//! Lets the sound of another computer be heard: two channels of 48000 numbers in a second. It has little
//! in store, and leaves something out when it is late.

use std::{
    io::{Read, Write},
    os::fd::AsRawFd,
    process::{Command, Stdio},
};

use anyhow::{Context, Result};

/// The bytes of a millisecond.
const MS: usize = 48 * 4;
/// So much may wait before something is left out, and so much is left then.
const LATE: usize = 150 * MS;
const FINE: usize = 20 * MS;
const PIECE: usize = 10 * MS;
/// What is on its way out.
const STORE: usize = 8192;

/// Whether a piece is left out, when so much waits behind it.
fn leaves(waits: usize, before: bool) -> bool {
    waits > if before { FINE } else { LATE }
}

pub fn run() -> Result<()> {
    let mut player = Command::new("pacat")
        .args(["--playback", "--raw", "--format=s16le", "--rate=48000", "--channels=2", "--latency-msec=40", "--client-name=chili-shell", "--stream-name=Another computer"])
        .stdin(Stdio::piped())
        .spawn()
        .context("pacat")?;
    let mut to = player.stdin.take().context("pacat does not listen")?;
    // SAFETY: the pipe is open, and only its size changes.
    unsafe { libc::fcntl(to.as_raw_fd(), libc::F_SETPIPE_SZ, STORE as libc::c_int) };
    let mut from = std::io::stdin().lock();
    let mut piece = [0; PIECE];
    let mut late = false;
    // Whole pieces only, or the two channels would change places.
    while from.read_exact(&mut piece).is_ok() {
        let mut waits: libc::c_int = 0;
        // SAFETY: the number lives through the call.
        unsafe { libc::ioctl(0, libc::FIONREAD, &raw mut waits) };
        late = leaves(waits.max(0) as usize, late);
        if !late {
            to.write_all(&piece)?;
        }
    }
    drop(to);
    player.wait()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_late_is_left_out_until_little_waits() {
        assert!(!leaves(100 * MS, false));
        assert!(leaves(200 * MS, false));
        assert!(leaves(100 * MS, true));
        assert!(!leaves(10 * MS, true));
    }
}
