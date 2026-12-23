//! Shows the logo from the first moments of Linux until the login screen has the display. It is
//! started in the initramfs and lives on after it, see `contrib/splash`.

mod logo;
mod screen;

use std::{
    env, fs, thread,
    time::{Duration, Instant},
};

use anyhow::{Result, bail};

use crate::{
    logo::Logo,
    screen::{Console, Devices, Screen},
};

const FRAME: Duration = Duration::from_millis(33);
/// Not every frame: the driver of the card comes once, and so does the compositor.
const LOOK_EVERY: u32 = 4;
/// From the moment when the compositor takes the console until its first picture, with room.
const AFTER_GRAPHICS: Duration = Duration::from_secs(8);
const AT_MOST: Duration = Duration::from_secs(90);

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["show", bmp] => show(&Logo::from_bmp(&fs::read(bmp)?)?),
        ["make", png, bmp, height] => {
            Ok(fs::write(bmp, Logo::from_png(&fs::read(png)?, height.parse()?)?.to_bmp())?)
        }
        _ => bail!("usage: chili-splash show LOGO.bmp | make LOGO.png LOGO.bmp HEIGHT"),
    }
}

fn show(logo: &Logo) -> Result<()> {
    let devices = Devices::open()?;
    let started = Instant::now();
    let mut screen: Option<Screen> = None;
    let mut graphics: Option<Instant> = None;
    for count in 0_u32.. {
        if count.is_multiple_of(LOOK_EVERY) {
            match devices.console() {
                Some(Console::Graphics) => {
                    graphics.get_or_insert_with(Instant::now);
                }
                Some(Console::Other) => break,
                // The compositor has gone again, and words may come in its place.
                Some(Console::Text) if graphics.is_some() => break,
                Some(Console::Text) | None => {}
            }
            if screen.as_ref().is_some_and(|screen| screen.is_replaced(&devices)) {
                screen = None;
            }
            // Not once there is a compositor: the switch would be for the screen that it has.
            if screen.is_none() && graphics.is_none() {
                screen = Screen::open(&devices, logo).ok();
            }
        }
        if graphics.is_some_and(|since| since.elapsed() > AFTER_GRAPHICS) || started.elapsed() > AT_MOST {
            break;
        }
        if let Some(on) = &screen
            && on.draw(logo, &logo.frame(started.elapsed().as_secs_f32())).is_err()
        {
            screen = None;
        }
        thread::sleep(FRAME);
    }
    Ok(())
}
