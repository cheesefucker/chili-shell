
mod app;
mod capture;
mod carry;
mod crossing;
mod dash;
mod edges;
mod asker;
mod hands;
mod idle;
mod keyboard;
mod lock;
mod panels;
mod parts;
mod pen;
mod protocols;
mod rim;
mod screen;
mod serving;
mod settings;
mod shell;
mod surface;
mod trail;
mod system;
mod ui;
mod views;

use std::{sync::Arc, thread, time::Duration};

use anyhow::{Context, Result};
use calloop::{EventLoop, channel};
use chili_services::server;
use env_logger::Env;
use smithay_client_toolkit::reexports::{
    calloop_wayland_source::WaylandSource,
    client::{Connection, globals::registry_queue_init},
};

use crate::{
    app::App,
    shell::{Message, Shell},
    ui::text::Text,
};

const FONTS: &[(&str, &[u8])] = &[
    ("Chili Mono", include_bytes!("../../../fonts/ChiliMono.ttf")),
    ("Chili Icons", include_bytes!("../../../fonts/ChiliIcons.ttf")),
];

fn main() -> Result<()> {
    env_logger::Builder::from_env(Env::default().default_filter_or("info")).init();
    if std::env::args().nth(1).as_deref() == Some("--forget") {
        return chili_services::forget();
    }
    chili_services::keep::hook();
    let greets = system::greetd::greets();
    let socket =
        chili_ipc::socket_path().context("neither CHILI_SOCKET nor XDG_RUNTIME_DIR is set")?;
    let listener = server::bind(&socket)?;
    let services = Arc::new(if greets { chili_services::start_greeter()? } else { chili_services::start()? });

    let conn = Connection::connect_to_env().context("no Wayland session")?;
    let (globals, queue) = registry_queue_init(&conn)?;
    let qh = queue.handle();
    let mut event_loop: EventLoop<App> = EventLoop::try_new()?;
    WaylandSource::new(conn.clone(), queue)
        .insert(event_loop.handle())
        .map_err(|error| anyhow::anyhow!("{error}"))?;

    let (sender, receiver) = channel::channel::<Message>();
    {
        let sender = std::sync::Mutex::new(sender.clone());
        services.hub.listen(Box::new(move |event| {
            if let Ok(sender) = sender.lock() {
                let _ = sender.send(Message::Event(Box::new(event.clone())));
            }
        }));
    }
    let qh_messages = qh.clone();
    event_loop
        .handle()
        .insert_source(receiver, move |event, _, app: &mut App| {
            if let channel::Event::Msg(message) = event {
                app.message(message, &qh_messages);
            }
        })
        .map_err(|error| anyhow::anyhow!("{error}"))?;

    thread::spawn({
        let services = services.clone();
        move || {
            if let Err(error) = server::run(listener, services) {
                log::error!("the socket is gone: {error:#}");
            }
        }
    });
    log::info!("listening on {}", socket.display());

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("chili-system")
        .enable_all()
        .build()?;
    let shell = Shell::new(services, sender.clone(), runtime.handle().clone());
    // The first measure, for the sizes of the blocks of the load.
    shell.ask(chili_ipc::Request::Stats);
    {
        let post = shell.post();
        system::status::spawn(&shell.runtime, move |system| {
            post(Message::System(Box::new(system)))
        });
    }
    {
        let sender = std::sync::Mutex::new(sender.clone());
        system::hyprland::spawn(move |hypr| {
            if let Ok(sender) = sender.lock() {
                let _ = sender.send(Message::Hypr(Box::new(hypr)));
            }
        });
    }
    // The clock changes every minute; the shell looks at it then.
    event_loop
        .handle()
        .insert_source(
            calloop::timer::Timer::from_duration(Duration::from_secs(
                system::time::now().to_next_minute(),
            )),
            |_, _, app: &mut App| {
                let now = system::time::now();
                app.shell.now = now;
                app.shell.memos.get_mut().tire();
                for screen in &mut app.screens {
                    screen.changed(&app.shell);
                }
                calloop::timer::TimeoutAction::ToDuration(Duration::from_secs(now.to_next_minute()))
            },
        )
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    if !greets {
        hands::follow(&shell);
    }
    let text = Text::new(FONTS);
    let mut app = App::new(&conn, &globals, &qh, shell, text)?;
    if greets {
        lock::Locker::start(&mut app, &qh);
    } else if lock::was_locked() {
        log::warn!("the last shell fell while the session was locked: locking again");
        app.shell.ask(chili_ipc::Request::Lock);
    }
    if !greets {
        serving::Serving::resume(&app);
    }
    app.loop_handle = Some(event_loop.handle());
    let quit_after = std::env::var("CHILI_QUIT_AFTER")
        .ok()
        .and_then(|s| s.parse::<f64>().ok());
    while !app.exit {
        event_loop.dispatch(quit_after.map(|_| Duration::from_millis(200)), &mut app)?;
        if quit_after.is_some_and(|q| app.started.elapsed().as_secs_f64() > q) {
            break;
        }
    }
    for screen in &mut app.screens {
        screen.destroy(&mut app.renderer);
    }
    let _ = std::fs::remove_file(&socket);
    // Without a login something has to come instead of it, see `bin/chili-greeter`.
    anyhow::ensure!(!greets || app.exit, "nobody has logged in");
    Ok(())
}
