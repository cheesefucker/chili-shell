use chili_gfx::Pass;
use chili_ipc::{Request, RotationRequest};
use chili_services::config::Turn;
use toml::Value;

use super::{
    Part,
    list::{Done, ListPart, Row},
    words,
};
use crate::{
    settings::prefs::Prefs,
    shell::Shell,
    ui::{input::Input, paint::Paint, theme::LETTERS},
};

const HEAD: f32 = 46.0;
/// The turns, as the config names them, in the order of their quarters.
const TURNS: [(Turn, &str, &str, &str); 4] = [
    (Turn::Normal, "normal", "0°", "Landscape"),
    (Turn::Left, "left", "90°", "Portrait"),
    (Turn::Inverted, "inverted", "180°", "Landscape, upside down"),
    (Turn::Right, "right", "270°", "Portrait, upside down"),
];

pub const HEIGHT: f32 = HEAD + 4.0 * 58.0 + 8.0;

/// How the screen stands in laptop mode.
pub struct Turns {
    list: ListPart,
}

impl Turns {
    pub fn new() -> Self {
        let mut list = ListPart::new("Rotation", "", true);
        // There is nothing to switch, so the title is drawn here.
        list.head = 0.0;
        list.top = HEAD;
        Self { list }
    }

    fn pick(shell: &Shell, name: &str) {
        let Some((turn, ..)) = TURNS.iter().find(|t| t.1 == name) else { return };
        if shell.config.rotation.laptop != *turn {
            Prefs::put(&shell.config, "rotation.laptop", Value::String(name.to_owned()));
        } else if shell.state.transform != *turn as u8 {
            // It was turned by a command since then.
            shell.ask(Request::Rotate { rotate: RotationRequest::Auto });
        }
    }
}

impl Part for Turns {
    fn bare(&mut self) {
        self.list.top = 0.0;
    }

    fn scrolls(&self) -> bool {
        self.list.scrolls()
    }

    fn update(&mut self, _: &Shell, dt: f32) -> bool {
        self.list.update(true, dt)
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        let (changed, done) = self.list.input(input);
        if let Some(Done::Clicked(name)) = done {
            Self::pick(shell, &name);
        }
        changed
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _: &mut Vec<Pass>, size: [f32; 2]) {
        if self.list.top > 0.0 {
            words(paint, self.list.title, LETTERS, 18.0, 14.0, shell.theme.text);
        }
        let rows = TURNS.map(|(turn, name, title, detail)| Row {
            id: name.into(),
            icon: if turn as u8 % 2 == 0 { "stay_current_landscape" } else { "stay_current_portrait" }.into(),
            title: title.into(),
            detail: detail.into(),
            active: shell.state.transform == turn as u8,
            busy: false,
            extra: 0.0,
        });
        self.list.draw(shell, paint, size, true, &rows, |_, _, _| {});
    }
}
