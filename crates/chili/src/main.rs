use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
};

use anyhow::{Context, Result, bail};
use chili_ipc::{
    Event, Mode, ModeRequest, Request, RotationRequest, State, Visibility, socket_path,
};
use clap::{Parser, Subcommand, ValueEnum};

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
    /// Show or hide the laptop bar
    Bar { action: VisibilityArg },
    /// Show or hide the on-screen keyboard
    Keyboard { action: VisibilityArg },
    /// Rotate the built-in display
    Rotate { rotation: RotationArg },
    /// Read the config file again
    Reload,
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
        Command::Reload => Request::Reload,
    };

    let state = send(request)?;
    if let Command::Status { json } = cli.command {
        if json {
            println!("{}", serde_json::to_string(&state)?);
        } else {
            print_state(&state);
        }
    }
    Ok(())
}

fn send(request: Request) -> Result<State> {
    let path = socket_path().context("neither CHILI_SOCKET nor XDG_RUNTIME_DIR is set")?;
    let mut stream = UnixStream::connect(&path)
        .with_context(|| format!("chili-d is not reachable at {}", path.display()))?;
    writeln!(stream, "{}", serde_json::to_string(&request)?)?;

    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    match serde_json::from_str::<Event<serde_json::Value>>(&line)
        .context("unexpected reply from chili-d")?
    {
        Event::State(state) => Ok(state),
        Event::Error { message } => bail!(message),
        Event::Config { .. } => bail!("unexpected reply from chili-d"),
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
