//! The framebuffer and the console of the kernel. A plain framebuffer is enough: the compositor
//! takes the screen from it whenever it is ready, without a word to anybody.

use std::{
    ffi::CStr,
    fs::File,
    io,
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::fs::{FileExt, MetadataExt},
    },
};

use crate::logo::Logo;

const FBIOGET_VSCREENINFO: libc::c_ulong = 0x4600;
const FBIOPUT_VSCREENINFO: libc::c_ulong = 0x4601;
const FBIOGET_FSCREENINFO: libc::c_ulong = 0x4602;
const FB_ACTIVATE_FORCE: u32 = 128;
const KDGETMODE: libc::c_ulong = 0x4B3B;
const KD_GRAPHICS: libc::c_int = 1;
const VT_GETSTATE: libc::c_ulong = 0x5603;

/// `/dev`, held open: the root of the initramfs goes away under this program, and this stays.
pub struct Devices(File);

#[derive(Clone, Copy, PartialEq)]
pub enum Console {
    Text,
    Graphics,
    /// Somebody has gone to another console and wants to read there.
    Other,
}

impl Devices {
    pub fn open() -> io::Result<Self> {
        File::open("/dev").map(Self)
    }

    fn device(&self, name: &CStr, flags: libc::c_int) -> io::Result<File> {
        let flags = flags | libc::O_CLOEXEC | libc::O_NOCTTY;
        // SAFETY: the name ends with a zero, and the descriptor is owned by nobody else.
        unsafe {
            let fd = libc::openat(self.0.as_raw_fd(), name.as_ptr(), flags);
            if fd < 0 { Err(io::Error::last_os_error()) } else { Ok(File::from_raw_fd(fd)) }
        }
    }

    pub fn console(&self) -> Option<Console> {
        let console = self.device(c"tty0", libc::O_RDWR).ok()?;
        let mut mode: libc::c_int = 0;
        let mut state = [0_u16; 3];
        // SAFETY: the kernel writes an int and a vt_stat, which is three shorts.
        let known = unsafe {
            libc::ioctl(console.as_raw_fd(), KDGETMODE as _, &mut mode) == 0
                && libc::ioctl(console.as_raw_fd(), VT_GETSTATE as _, &mut state) == 0
        };
        known.then_some(match (state[0], mode) {
            (2.., _) => Console::Other,
            (_, KD_GRAPHICS) => Console::Graphics,
            _ => Console::Text,
        })
    }
}

pub struct Screen {
    file: File,
    width: usize,
    height: usize,
    stride: usize,
    /// Where the visible part begins.
    start: usize,
    /// The bytes of red, green and blue in a pixel.
    order: [usize; 3],
}

impl Screen {
    pub fn open(devices: &Devices, logo: &Logo) -> io::Result<Self> {
        let file = devices.device(c"fb0", libc::O_RDWR)?;
        let mut var = [0_u32; 40];
        let mut fix = [0_u64; 10];
        // SAFETY: the sizes are those of fb_var_screeninfo and fb_fix_screeninfo of 64 bits.
        let known = unsafe {
            libc::ioctl(file.as_raw_fd(), FBIOGET_VSCREENINFO as _, &mut var) == 0
                && libc::ioctl(file.as_raw_fd(), FBIOGET_FSCREENINFO as _, &mut fix) == 0
        };
        if !known {
            return Err(io::Error::last_os_error());
        }
        let colours = [8, 11, 14].map(|at| (var[at], var[at + 1]));
        if var[6] != 32 || colours.iter().any(|(offset, length)| offset % 8 != 0 || *offset > 24 || *length != 8) {
            return Err(io::Error::other("the pixels are of another kind"));
        }
        let stride = (fix[6] & 0xffff_ffff) as usize;
        let screen = Self {
            file,
            width: var[0] as usize,
            height: var[1] as usize,
            stride,
            start: var[5] as usize * stride + var[4] as usize * 4,
            order: colours.map(|(offset, _)| offset as usize / 8),
        };
        // All of it first and only then the switch, which is needed where the driver still shows
        // the picture of the firmware from a memory of its own.
        let black = vec![0; screen.width * 4];
        for y in 0..screen.height {
            screen.file.write_all_at(&black, (screen.start + y * stride) as u64)?;
        }
        screen.draw(logo, &logo.pixels)?;
        var[21] = FB_ACTIVATE_FORCE;
        // SAFETY: the same struct as above. A refusal changes nothing.
        unsafe { libc::ioctl(screen.file.as_raw_fd(), FBIOPUT_VSCREENINFO as _, &mut var) };
        Ok(screen)
    }

    /// Whether the driver of the card has come and taken the place of the first framebuffer.
    pub fn is_replaced(&self, devices: &Devices) -> bool {
        let now = devices.device(c"fb0", libc::O_RDWR).and_then(|file| file.metadata());
        match (now, self.file.metadata()) {
            (Ok(now), Ok(own)) => now.ino() != own.ino(),
            _ => true,
        }
    }

    pub fn draw(&self, logo: &Logo, pixels: &[[u8; 3]]) -> io::Result<()> {
        let left = self.width.saturating_sub(logo.width) / 2;
        let top = self.height.saturating_sub(logo.height) / 2;
        let mut line = vec![0; logo.width.min(self.width) * 4];
        for (y, row) in pixels.chunks_exact(logo.width).take(self.height).enumerate() {
            for (to, from) in line.chunks_exact_mut(4).zip(row) {
                for (at, colour) in self.order.iter().zip(from) {
                    to[*at] = *colour;
                }
            }
            self.file.write_all_at(&line, (self.start + (top + y) * self.stride + left * 4) as u64)?;
        }
        Ok(())
    }
}
