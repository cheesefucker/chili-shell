use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use chili_ipc::{
    Area, Choice, Event, Mode, ModeRequest, Opener, Panel, Request, RotationRequest, Source, State, Switch,
    Visibility, link::{LinkAsk, Quality, Screen, Sound}, socket_path,
};
use clap::{Parser, Subcommand, ValueEnum};

const START_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Parser)]
#[command(version, about = "Control chili-shell")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the current state
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Switch between the laptop and tablet layouts
    Mode { mode: ModeArg },
    /// Pin the laptop bar, or hide it until the pointer touches the left edge
    Bar { action: VisibilityArg },
    /// Show or hide the on-screen keyboard
    Keyboard { action: VisibilityArg },
    /// Rotate the built-in display
    Rotate { rotation: RotationArg },
    /// Open a part of the shell
    Open { panel: PanelArg },
    Close {
        /// Any panel if not given
        panel: Option<PanelArg>,
    },
    /// Open a part of the shell, or close it if it is open
    Toggle { panel: PanelArg },
    /// Pull a panel out with a finger, from 0 to 1
    Pull {
        panel: PanelArg,
        amount: f64,
        /// The swipe it belongs to, by the time it began, in milliseconds
        #[arg(long, default_value = "0")]
        swipe: f64,
        /// When the finger was there, in milliseconds
        #[arg(long, default_value = "0")]
        at: f64,
    },
    /// Let a pulled panel go: it opens if it was pulled far enough
    #[command(allow_negative_numbers = true)]
    Drop {
        panel: PanelArg,
        /// Speed of the finger when it left, in pixels per second along the swipe
        #[arg(default_value = "0.0")]
        speed: f64,
        /// The swipe it belongs to, by the time it began, in milliseconds
        #[arg(long, default_value = "0")]
        swipe: f64,
        /// When the finger left, in milliseconds
        #[arg(long, default_value = "0")]
        at: f64,
    },
    /// Print which panels of the shell are open, for the touchpad gestures
    Panels,
    /// Lock the screen
    Lock {
        /// Wait for the shell to start, for use at login
        #[arg(long)]
        wait: bool,
    },
    /// Turn the screens off and draw nothing, while the programs work on. Any key ends it too
    Server {
        #[arg(value_enum, default_value = "toggle")]
        action: SwitchArg,
    },
    /// Take a screenshot and draw on it
    Screenshot {
        #[arg(value_enum, default_value = "region")]
        area: AreaArg,
    },
    /// Set the wallpaper
    Wallpaper { image: PathBuf },
    /// Set the brightness of the display in percent, or change it with +10 or -10
    #[command(allow_negative_numbers = true)]
    Brightness { percent: String },
    /// Show which programs open links, folders and files, or choose one
    Default {
        /// Such as browser, files, terminal, text, image, video or audio
        kind: Option<String>,
        /// Its name; without it those that can open this kind are shown
        #[arg(conflicts_with = "reset")]
        program: Option<String>,
        /// Leave the choice to the system again
        #[arg(long, requires = "kind")]
        reset: bool,
    },
    /// Open a link on another computer, or offer it files
    Send {
        /// Links and files; without them the link of the clipboard
        what: Vec<String>,
        /// Its name, if there are some
        #[arg(long)]
        to: Option<String>,
    },
    /// Work on another computer with the mouse and the keys of this one, or come back
    Control {
        /// Its name, if there are some
        #[arg(long)]
        to: Option<String>,
    },
    /// Hear the sound of another computer here and not there, or stop
    Listen {
        /// Its name, if there are some
        #[arg(long)]
        to: Option<String>,
    },
    /// Let another computer play the sound of this one, or stop
    Cast {
        /// Its name, if there are some
        #[arg(long)]
        to: Option<String>,
    },
    /// Show the screen of another computer here and work on it, or close it. With a choice of
    /// frames, quality or sound only that is changed, also while it is seen
    View {
        /// Its name, if there are some
        #[arg(long, conflicts_with_all = ["frames", "quality", "sound", "screen"])]
        to: Option<String>,
        /// Frames in a second, such as 30, 60 or 120
        #[arg(long, value_parser = clap::value_parser!(u32).range(10..=240))]
        frames: Option<u32>,
        #[arg(long)]
        quality: Option<QualityArg>,
        /// Where its sound is heard
        #[arg(long)]
        sound: Option<SoundArg>,
        /// Which of its screens is seen
        #[arg(long)]
        screen: Option<ScreenArg>,
    },
    /// Draw on another computer with the pen of this one, or stop
    Tablet {
        /// Its name, if there are some
        #[arg(long)]
        to: Option<String>,
    },
    /// Read plans for the calendar from a picture: a poster, a ticket, a chat. Without a file it is
    /// the one in the clipboard
    Plan {
        #[arg(conflicts_with = "region")]
        image: Option<PathBuf>,
        /// Take a part of the screen
        #[arg(long)]
        region: bool,
    },
    /// Read the config file again
    Reload,
}

#[derive(Clone, Copy, ValueEnum)]
enum QualityArg {
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, ValueEnum)]
enum ScreenArg {
    /// The one on its monitor
    Same,
    /// One more, that is only here
    Second,
    /// The only one, while its monitors are off
    Only,
}

#[derive(Clone, Copy, ValueEnum)]
enum SoundArg {
    /// Only on this computer
    Here,
    /// Only on the one that is seen
    There,
    Both,
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    /// Follow the tablet switch
    Auto,
    Laptop,
    Tablet,
    Toggle,
}

#[derive(Clone, Copy, ValueEnum)]
enum VisibilityArg {
    Show,
    Hide,
    Toggle,
}

#[derive(Clone, Copy, ValueEnum)]
enum SwitchArg {
    On,
    Off,
    Toggle,
}

#[derive(Clone, Copy, ValueEnum)]
enum AreaArg {
    Screen,
    Region,
}

#[derive(Clone, Copy, ValueEnum)]
enum PanelArg {
    Launcher,
    /// The launcher, and in tablet mode the search without the menu of programs
    Search,
    /// Clipboard history in the launcher
    Clipboard,
    /// Emoji in the launcher
    Emoji,
    /// Volume, brightness, modes and notifications
    Control,
    /// Sleep, server mode, log out, restart and shut down
    Power,
    /// All workspaces and windows
    Overview,
    /// Tools for the pen
    Pen,
    /// Clock, calendar, player, load and language models
    Dashboard,
    /// Volume
    Sound,
    /// Brightness
    Light,
    /// Switches of the system
    Modes,
    /// Notifications
    News,
    /// The time
    Clock,
    /// A month
    Calendar,
    /// What plays now
    Player,
    /// Load of the computer
    Hardware,
    /// The language model that works now
    Model,
    /// All language models
    Models,
    /// Wi-Fi networks
    Wifi,
    /// Bluetooth devices
    Bluetooth,
    /// Pictures for the wallpaper
    Wallpapers,
    /// All settings
    Settings,
}

#[derive(Clone, Copy, ValueEnum)]
enum RotationArg {
    /// Follow the accelerometer in tablet mode
    Auto,
    /// Keep the current orientation
    Lock,
    Normal,
    Left,
    Inverted,
    Right,
}

impl From<VisibilityArg> for Visibility {
    fn from(arg: VisibilityArg) -> Self {
        match arg {
            VisibilityArg::Show => Visibility::Show,
            VisibilityArg::Hide => Visibility::Hide,
            VisibilityArg::Toggle => Visibility::Toggle,
        }
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let panels = matches!(cli.command, Command::Panels);
    let status = match cli.command {
        Command::Status { json } => Some(json),
        _ => None,
    };
    let request = match cli.command {
        Command::Status { .. } => Request::Status,
        Command::Mode { mode } => Request::Mode {
            mode: match mode {
                ModeArg::Auto => ModeRequest::Auto,
                ModeArg::Laptop => ModeRequest::Laptop,
                ModeArg::Tablet => ModeRequest::Tablet,
                ModeArg::Toggle => ModeRequest::Toggle,
            },
        },
        Command::Bar { action } => Request::Bar { bar: action.into() },
        Command::Keyboard { action } => Request::Keyboard {
            keyboard: action.into(),
        },
        Command::Rotate { rotation } => Request::Rotate {
            rotate: match rotation {
                RotationArg::Auto => RotationRequest::Auto,
                RotationArg::Lock => RotationRequest::Lock,
                RotationArg::Normal => RotationRequest::Normal,
                RotationArg::Left => RotationRequest::Left,
                RotationArg::Inverted => RotationRequest::Inverted,
                RotationArg::Right => RotationRequest::Right,
            },
        },
        Command::Open { panel } => open(panel, Visibility::Show),
        Command::Close { panel } => open(panel.unwrap_or(PanelArg::Launcher), Visibility::Hide),
        Command::Toggle { panel } => open(panel, Visibility::Toggle),
        Command::Pull {
            panel,
            amount,
            swipe,
            at,
        } => Request::Pull {
            panel: as_panel(panel),
            amount,
            swipe,
            at,
        },
        Command::Drop {
            panel,
            speed,
            swipe,
            at,
        } => Request::Drop {
            panel: as_panel(panel),
            speed,
            swipe,
            at,
        },
        Command::Panels => Request::Panels {
            launcher: None,
            dashboard: None,
        },
        Command::Lock { wait } => {
            if wait {
                wait_for_shell()?;
            }
            Request::Lock
        }
        Command::Server { action } => Request::Server {
            server: match action {
                SwitchArg::On => Switch::On,
                SwitchArg::Off => Switch::Off,
                SwitchArg::Toggle => Switch::Toggle,
            },
        },
        Command::Screenshot { area } => Request::Screenshot {
            area: match area {
                AreaArg::Screen => Area::Screen,
                AreaArg::Region => Area::Region,
            },
        },
        Command::Wallpaper { image } => Request::Wallpaper {
            path: std::path::absolute(image)?
                .into_os_string()
                .into_string()
                .map_err(|path| anyhow::anyhow!("{} is not UTF-8", path.display()))?,
        },
        Command::Plan { region: true, .. } => Request::Plan { from: Source::Region },
        Command::Plan { image: None, .. } => Request::Plan { from: Source::Clipboard },
        Command::Plan { image: Some(image), .. } => {
            let path = std::fs::canonicalize(&image).with_context(|| image.display().to_string())?;
            let path = path.into_os_string().into_string().map_err(|path| anyhow::anyhow!("{} is not UTF-8", path.display()))?;
            Request::Plan { from: Source::File(path) }
        }
        Command::Brightness { percent } => Request::Brightness {
            percent: brightness(&percent)?,
        },
        Command::Default {
            kind,
            program,
            reset,
        } => return default_programs(kind, program, reset),
        Command::Send { what, to } => return send_there(what, to),
        Command::Control { to } => Request::Link { link: LinkAsk::Steer { id: to, tablet: false } },
        Command::View { to, frames: None, quality: None, sound: None, screen: None } => Request::Link { link: LinkAsk::View { id: to } },
        Command::View { frames, quality, sound, screen, .. } => Request::Link {
            link: LinkAsk::Stream {
                frames,
                quality: quality.map(|q| match q {
                    QualityArg::Low => Quality::Low,
                    QualityArg::Medium => Quality::Medium,
                    QualityArg::High => Quality::High,
                }),
                sound: sound.map(|s| match s {
                    SoundArg::Here => Sound::Here,
                    SoundArg::There => Sound::There,
                    SoundArg::Both => Sound::Both,
                }),
                screen: screen.map(|s| match s {
                    ScreenArg::Same => Screen::Same,
                    ScreenArg::Second => Screen::Second,
                    ScreenArg::Only => Screen::Only,
                }),
            },
        },
        Command::Listen { to } => Request::Link { link: LinkAsk::Listen { id: to } },
        Command::Cast { to } => Request::Link { link: LinkAsk::Cast { id: to } },
        Command::Tablet { to } => Request::Link { link: LinkAsk::Steer { id: to, tablet: true } },
        Command::Reload => Request::Reload,
    };

    let state = send(request)?;
    if panels {
        println!("{} {}", state.panels.panel_launcher, state.panels.panel_dashboard);
        return Ok(());
    }
    if let Some(json) = status {
        if json {
            println!("{}", serde_json::to_string(&state)?);
        } else {
            print_state(&state);
        }
    }
    Ok(())
}

fn send_there(mut what: Vec<String>, to: Option<String>) -> Result<()> {
    if what.is_empty() {
        let output = std::process::Command::new("wl-paste").args(["--no-newline", "--type", "text"]).output().context("wl-paste")?;
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if !is_link(&text) {
            bail!("there is no link in the clipboard");
        }
        what.push(text);
    }
    for one in what {
        let what = if is_link(&one) {
            one
        } else {
            let path = std::fs::canonicalize(&one).with_context(|| one.clone())?;
            path.into_os_string().into_string().map_err(|path| anyhow::anyhow!("{} is not UTF-8", path.display()))?
        };
        send(Request::Link { link: LinkAsk::Send { id: to.clone(), what } })?;
    }
    Ok(())
}

fn is_link(text: &str) -> bool {
    text.starts_with("https://") || text.starts_with("http://")
}

fn as_panel(arg: PanelArg) -> Panel {
    match arg {
        PanelArg::Launcher => Panel::Launcher,
        PanelArg::Search => Panel::Search,
        PanelArg::Clipboard => Panel::Clipboard,
        PanelArg::Emoji => Panel::Emoji,
        PanelArg::Control => Panel::Control,
        PanelArg::Power => Panel::Power,
        PanelArg::Overview => Panel::Overview,
        PanelArg::Pen => Panel::Pen,
        PanelArg::Dashboard => Panel::Dashboard,
        PanelArg::Sound => Panel::Sound,
        PanelArg::Light => Panel::Light,
        PanelArg::Modes => Panel::Modes,
        PanelArg::News => Panel::News,
        PanelArg::Clock => Panel::Clock,
        PanelArg::Calendar => Panel::Calendar,
        PanelArg::Player => Panel::Player,
        PanelArg::Hardware => Panel::Hardware,
        PanelArg::Model => Panel::Model,
        PanelArg::Models => Panel::Models,
        PanelArg::Wifi => Panel::Wifi,
        PanelArg::Bluetooth => Panel::Bluetooth,
        PanelArg::Wallpapers => Panel::Wallpapers,
        PanelArg::Settings => Panel::Settings,
    }
}

fn open(arg: PanelArg, action: Visibility) -> Request {
    Request::Panel {
        panel: as_panel(arg),
        action,
    }
}

/// The shell is ready once it is able to lock the screen.
fn wait_for_shell() -> Result<()> {
    let started = Instant::now();
    loop {
        match send(Request::Lock) {
            Ok(_) => return Ok(()),
            Err(error) if started.elapsed() > START_TIMEOUT => return Err(error),
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
}

fn brightness(argument: &str) -> Result<u8> {
    let number: i16 = argument
        .trim_end_matches('%')
        .parse()
        .context("brightness is a number")?;
    let percent = if argument.starts_with(['+', '-']) {
        let current = send(Request::Status)?
            .brightness
            .context("the brightness of this display cannot be set")?;
        i16::from(current).saturating_add(number)
    } else {
        number
    };
    Ok(percent.clamp(1, 100) as u8)
}

fn default_programs(kind: Option<String>, program: Option<String>, reset: bool) -> Result<()> {
    let request = match &kind {
        Some(kind) if reset || program.is_some() => Request::Default {
            kind: kind.clone(),
            program: program.clone(),
        },
        _ => Request::Defaults,
    };
    let Event::Defaults { openers, .. } = ask(request)? else {
        bail!("unexpected reply from chili-shell");
    };
    let chosen = |opener: &Opener| {
        let name = opener.program.as_ref().map_or("-", |found| &found.name);
        let state = match opener.choice {
            Choice::Set => String::new(),
            Choice::Part => format!("  {} of {} types", opener.opens, opener.total),
            Choice::Missing => "  not installed".into(),
            Choice::Nobody => "  not chosen".into(),
        };
        println!("{:<10} {name}{state}", opener.id);
        if !opener.note.is_empty() {
            println!("{:<10} {}", "", opener.note);
        }
    };
    let Some(kind) = kind else {
        openers.iter().for_each(chosen);
        return Ok(());
    };
    let opener = openers
        .iter()
        .find(|opener| opener.id == kind)
        .with_context(|| format!("no such kind: {kind:?}, see chili default"))?;
    chosen(opener);
    if program.is_none() && !reset {
        for found in &opener.programs {
            println!("  {:<40} {}", found.id, found.name);
        }
    }
    Ok(())
}

fn send(request: Request) -> Result<State> {
    match ask(request)? {
        Event::State(state) => Ok(state),
        _ => bail!("unexpected reply from chili-shell"),
    }
}

fn ask(request: Request) -> Result<Event<serde_json::Value>> {
    let path = socket_path().context("neither CHILI_SOCKET nor XDG_RUNTIME_DIR is set")?;
    let mut stream = UnixStream::connect(&path)
        .with_context(|| format!("chili-shell is not reachable at {}", path.display()))?;
    writeln!(stream, "{}", serde_json::to_string(&request)?)?;

    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    match serde_json::from_str::<Event<serde_json::Value>>(&line)
        .context("unexpected reply from chili-shell")?
    {
        Event::Error { message } => bail!(message),
        event => Ok(event),
    }
}

fn print_state(state: &State) {
    let name = |mode: Mode| match mode {
        Mode::Laptop => "laptop",
        Mode::Tablet => "tablet",
    };
    let source = if state.forced.is_some() {
        "forced"
    } else {
        "auto"
    };
    println!("mode:   {} ({source})", name(state.mode));
    println!("switch: {}", state.switch.map_or("not found", name));
    let shown = |visible: bool| if visible { "visible" } else { "hidden" };
    println!("bar:    {}", shown(state.bar_visible));
    println!("keys:   {}", shown(state.keyboard_visible));
    println!("server: {}", if state.server { "on" } else { "off" });
    println!(
        "rotate: {}° ({})",
        u16::from(state.transform) * 90,
        if state.rotation_locked {
            "locked"
        } else {
            "auto"
        }
    );
}
