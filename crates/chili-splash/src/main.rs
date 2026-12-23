//! Shows the logo from the first moments of Linux until the login screen takes the display. It is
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

/// Where the screen does not tell when it is between two pictures.
const FRAME: Duration = Duration::from_millis(33);
/// Not at every frame: the driver of the card comes once, and so does the compositor.
const LOOK_EVERY: Duration = Duration::from_millis(50);
/// The compositor needs about half a second from taking the console to its first picture.
const FADE: Duration = Duration::from_millis(450);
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
    let mut looked: Option<Instant> = None;
    while started.elapsed() < AT_MOST {
        if looked.is_none_or(|at| at.elapsed() >= LOOK_EVERY) {
            looked = Some(Instant::now());
            match devices.console() {
                Some(Console::Graphics) => {
                    graphics.get_or_insert_with(Instant::now);
                }
                Some(Console::Other) => return Ok(()),
                // The compositor has gone again, and words may come in its place.
                Some(Console::Text) if graphics.is_some() => break,
                Some(Console::Text) | None => {}
            }
            if screen.as_ref().is_some_and(|screen| screen.is_replaced(&devices)) {
                screen = None;
            }
            // Not once there is a compositor: the switch would be for the screen that it has.
            if screen.is_none() && graphics.is_none() {
                let now = logo.frame(started.elapsed().as_secs_f32(), 1.0);
                screen = Screen::open(&devices, logo, &now).ok();
            }
        }
        let gone = graphics.map_or(0.0, |since| since.elapsed().as_secs_f32() / FADE.as_secs_f32());
        if gone >= 1.0 {
            break;
        }
        let pixels = logo.frame(started.elapsed().as_secs_f32(), 1.0 - gone);
        if !screen.as_ref().is_some_and(Screen::wait) {
            thread::sleep(FRAME);
        }
        if screen.as_ref().is_some_and(|on| on.draw(logo, &pixels).is_err()) {
            screen = None;
        }
    }
    // The console has this picture for as long as nobody draws, also between the login screen and
    // the session: the logo would be seen there once more.
    if let Some(on) = screen.filter(|_| graphics.is_some()) {
        on.clear()?;
    }
    Ok(())
}
