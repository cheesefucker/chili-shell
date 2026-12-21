mod app;
mod screen;
mod surface;

use std::time::Duration;

use anyhow::{Context, Result};
use calloop::EventLoop;
use env_logger::Env;
use smithay_client_toolkit::reexports::{
    calloop_wayland_source::WaylandSource,
    client::{Connection, globals::registry_queue_init},
};

use crate::app::App;

fn main() -> Result<()> {
    env_logger::Builder::from_env(Env::default().default_filter_or("info")).init();
    let conn = Connection::connect_to_env().context("no Wayland session")?;
    let (globals, queue) = registry_queue_init(&conn)?;
    let qh = queue.handle();
    let mut event_loop: EventLoop<App> = EventLoop::try_new()?;
    WaylandSource::new(conn.clone(), queue)
        .insert(event_loop.handle())
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    let mut app = App::new(&conn, &globals, &qh)?;
    let quit_after = std::env::var("CHILI_QUIT_AFTER")
        .ok()
        .and_then(|s| s.parse::<f64>().ok());
    while !app.exit {
        event_loop.dispatch(None::<Duration>, &mut app)?;
        if quit_after.is_some_and(|q| app.started.elapsed().as_secs_f64() > q) {
            break;
        }
    }
    for screen in &mut app.screens {
        screen.destroy(&mut app.renderer);
    }
    Ok(())
}
