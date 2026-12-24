//! The on-screen keyboard: a layer at the bottom of the focused output that pushes the windows
//! up. A hand moves it and pulls it larger or smaller; lifted off the edge it lies over the
//! windows. Its keys go to the typist of the services; the space above it is for previews.

mod guess;
mod layouts;
mod shape;
mod think;
mod words;

use std::{
    collections::HashMap,
    ffi::c_void,
    time::{Duration, Instant},
};

use anyhow::Result;
use chili_gfx::{Output, Pass, Renderer, Scene};
use chili_services::bubble::Picture;
use chili_ipc::{Key as Sent, KeyAction, Modifier, Request, TextField, Visibility};
use smithay_client_toolkit::{
    compositor::CompositorState,
    reexports::client::{QueueHandle, protocol::wl_surface::WlSurface},
    seat::pointer::{PointerEvent, PointerEventKind},
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer},
    },
};

use crate::{
    app::App,
    shell::Shell,
    surface::Surface,
    ui::{
        input::{LEFT, inside},
        motion::Spring,
        paint::Paint,
        tube::Tube,
        text::{Font, Text},
        theme::{LETTERS, RADIUS, Theme},
    },
};
use layouts::{Action, Kind, Page, Spec};
pub use shape::Form;
use shape::{Grab, Shape};
pub use guess::{Guesser, Told};
use guess::Ask;
use words::Typing;

const GAP: f32 = 8.0;
const TOOLS: f32 = 48.0;
/// A row over the letters: the digits, or the signs of a terminal.
const STRIP: f32 = 44.0;
/// The least width of a sign there.
const SIGN: f32 = 44.0;
/// Under this width it has the keys of a phone.
const NARROW: f32 = 900.0;
/// The bar above the keys, by which it is moved, and its corners, by which it is pulled.
const BAR: f32 = 60.0;
const CORNER: f32 = 48.0;
const FOOT: f32 = 16.0;
const HOLD: Duration = Duration::from_millis(320);
/// No program repeats a key sooner.
const REPEATS: Duration = Duration::from_millis(150);
const TWICE: Duration = Duration::from_millis(350);
const STICKY: Duration = Duration::from_secs(4);

/// A key by its row and place: the tools are row 255, the rows over the letters 253 and 254, the second half of a split space is 1.
type Id = (u8, u8, u8);

struct Placed {
    id: Id,
    rect: [f32; 4],
    spec: Spec,
}

struct Press {
    id: Id,
    spec: Spec,
    x: f32,
    held: bool,
    done: bool,
    travelled: bool,
    since: Instant,
}

/// The characters offered on a long press.
struct Offer {
    options: Vec<char>,
    index: usize,
    at: [f32; 2],
}

pub struct Keyboard {
    surface: Option<Surface>,
    output: String,
    /// The windows make room for it. While a finger only pulls it out, it lies over them.
    settled: bool,
    scene: Scene,
    last: Option<Instant>,
    slide: Spring,
    /// The keys are a tube too.
    tube: Tube,
    /// Where the board stands.
    panel: [f32; 4],
    /// The surface it moves on.
    area: [f32; 2],
    /// The height of the surface and the room kept for the keys, as last asked.
    asked: (f32, i32),
    grab: Option<Grab>,
    /// The middle of its handle.
    handle: f32,
    page: Page,
    /// 0 off, 1 for the next key, 2 locked.
    shift: u8,
    shifted: Option<Instant>,
    mods: HashMap<Modifier, u8>,
    sticky: Option<(Instant, Modifier)>,
    /// The place of the language among the layouts, in a terminal and elsewhere.
    languages: [Option<usize>; 2],
    /// A terminal has the focus.
    terminal: bool,
    functions: bool,
    /// The window or the panel that is typed into.
    target: String,
    typing: Typing,
    /// What was typed in other windows.
    elsewhere: HashMap<String, String>,
    guesser: Option<Guesser>,
    /// The questions to it so far; only the answer to the last one counts.
    asked_words: u64,
    /// The one word that is offered.
    offered: Option<String>,
    /// What floats beside the caret of it: what is typed already, and the word.
    floats: Option<(String, String)>,
    /// It is to be drawn again.
    changed: bool,
    /// The caret is somewhere else, and the next word is to be asked for.
    stale: bool,
    split: Option<bool>,
    field: Option<TextField>,
    keys: Vec<Placed>,
    springs: HashMap<Id, Spring>,
    press: Option<Press>,
    offer: Option<Offer>,
    pointer: [f32; 2],
    /// Where it takes the pointer, as last told.
    region: [i32; 4],
    /// Drawn inside the lock: what is typed stays here, and goes nowhere else.
    embedded: bool,
    typed: std::cell::RefCell<Vec<String>>,
    hide_asked: bool,
}

/// How tall the keys are on an output of this size.
pub fn height(shell: &Shell, size: [f32; 2]) -> f32 {
    shell.keys_form.get().shape(size).height(common(shell, size, false), size[1])
}

/// The same beside a password, where there is nothing over the letters.
pub fn embedded_height(shell: &Shell, size: [f32; 2]) -> f32 {
    shell.keys_form.get().shape(size).height(common(shell, size, true), size[1])
}

/// Puts a picture beside the caret of the program, or takes it away.
fn show(shell: &Shell, picture: Option<&Picture>) {
    if let Some(typist) = &shell.services.typist
        && let Err(error) = typist.show(picture)
    {
        log::warn!("cannot show the guess: {error:#}");
    }
}

/// What the windows leave free for them. Lifted off the edge they lie over the windows.
pub fn room(shell: &Shell, size: [f32; 2]) -> f32 {
    if shell.keys_form.get().shape(size).lift > 0.0 { 0.0 } else { height(shell, size) }
}

/// Whether the window in focus is a terminal.
fn in_terminal(shell: &Shell) -> bool {
    if !shell.panels.borrow().open.is_empty() {
        return false;
    }
    if shell.state.text_field == Some(TextField::Terminal) {
        return true;
    }
    let hypr = &shell.hypr;
    let class = hypr.clients.iter().find(|c| c.address == hypr.active_window).map_or("", |c| c.class.as_str());
    shell.config.keyboard.terminals.iter().any(|t| t.eq_ignore_ascii_case(class))
}

/// The models of the languages, as they are in the settings.
fn links(shell: &Shell) -> Vec<(String, String)> {
    let config = &shell.config.keyboard;
    let link = |on: bool, link: &String| if on { link.clone() } else { String::new() };
    vec![("us".into(), link(config.neural_us, &config.model_us)), ("ru".into(), link(config.neural_ru, &config.model_ru))]
}

/// The height while nobody has pulled it.
fn common(shell: &Shell, size: [f32; 2], embedded: bool) -> f32 {
    let landscape = size[0] > size[1];
    let tall = if landscape { 426.0_f32.min(size[1] * 0.42) } else { 460.0_f32.min(size[1] * 0.27) };
    let tall = if embedded { tall } else { tall + STRIP + GAP };
    (tall * shell.config.keyboard.scale as f32).round()
}

impl Keyboard {
    pub fn new() -> Self {
        Self {
            surface: None,
            output: String::new(),
            settled: false,
            scene: Scene::default(),
            last: None,
            slide: Spring::new(1.0, 190.0, 26.0).precision(0.002),
            tube: Tube::new(),
            panel: [0.0; 4],
            area: [0.0; 2],
            asked: (0.0, 0),
            grab: None,
            handle: 0.0,
            page: Page::Letters,
            shift: 0,
            shifted: None,
            mods: HashMap::new(),
            sticky: None,
            languages: [None; 2],
            terminal: false,
            functions: false,
            target: String::new(),
            typing: Typing::default(),
            elsewhere: HashMap::new(),
            guesser: None,
            asked_words: 0,
            offered: None,
            floats: None,
            changed: false,
            stale: false,
            split: None,
            field: None,
            keys: Vec::new(),
            springs: HashMap::new(),
            press: None,
            offer: None,
            pointer: [0.0; 2],
            region: [0; 4],
            embedded: false,
            typed: std::cell::RefCell::new(Vec::new()),
            hide_asked: false,
        }
    }

    /// Keys drawn inside the lock, which type into its password.
    pub fn embedded() -> Self {
        Self { embedded: true, ..Self::new() }
    }

    /// The keys pressed inside the lock since it was asked last.
    pub fn take_typed(&self) -> Vec<String> {
        std::mem::take(&mut *self.typed.borrow_mut())
    }

    /// Its hide key was pressed.
    pub fn take_hide(&mut self) -> bool {
        std::mem::take(&mut self.hide_asked)
    }

    /// A finger is on a key.
    pub fn pressed(&self) -> bool {
        self.press.is_some() || self.grab.is_some()
    }

    /// Where it stands on the surface it is drawn in.
    pub fn panel(&self) -> [f32; 4] {
        self.panel
    }

    /// The pointer of the surface it is drawn in.
    pub fn input(&mut self, shell: &Shell, input: crate::ui::input::Input) {
        use crate::ui::input::Input;
        match input {
            Input::Move(at) => {
                self.pointer = at;
                self.drag(shell, at);
            }
            Input::Press(LEFT) => self.begin(shell, self.pointer),
            Input::Release(LEFT) | Input::Leave => self.finish(shell),
            _ => {}
        }
    }

    /// Draws the keys at the bottom of a surface of this size; returns whether they still move.
    /// Nothing shows what was pressed: it would give a password away.
    pub fn draw_into(&mut self, shell: &Shell, paint: &mut Paint, size: [f32; 2], dt: f32) -> bool {
        self.place(shell, size, 0.0);
        let pressed = self.press.as_ref().filter(|p| !p.done || p.held).map(|p| p.id);
        let mut moving = false;
        for key in &self.keys {
            let spring = self.springs.entry(key.id).or_insert_with(|| Spring::new(0.0, 320.0, 15.0).precision(0.01));
            let down = pressed == Some(key.id);
            spring.stiffness = if down { 1400.0 } else { 320.0 };
            spring.damping = if down { 50.0 } else { 15.0 };
            spring.set(if down { 1.0 } else { 0.0 });
            moving |= spring.step(dt);
        }
        let theme = &shell.theme;
        draw_zone(paint, theme, [0.0, self.panel[1], size[0], self.panel[3]]);
        draw_ground(paint, theme, self.panel, true, self.grab.is_some(), self.handle);
        let split = self.split.unwrap_or(shell.config.keyboard.split);
        for key in &self.keys {
            let value = self.springs.get(&key.id).map_or(0.0, |s| s.value);
            let engaged = match key.spec.action {
                Some(Action::Shift) => self.shift > 0,
                Some(Action::Split) => split,
                _ => key.spec.modifier.is_some_and(|m| self.mods.get(&m).copied().unwrap_or(0) > 0),
            };
            let locked = key.spec.action == Some(Action::Shift) && self.shift == 2;
            draw_key(paint, theme, key, value, engaged, locked, self.shift > 0);
        }
        moving
    }

    pub fn owns(&self, wl: &WlSurface) -> bool {
        self.surface.as_ref().is_some_and(|s| s.is(wl))
    }

    /// On which screen it is, if it is there.
    pub fn whereabouts(&self) -> Option<(&str, &Surface)> {
        self.surface.as_ref().map(|s| (self.output.as_str(), s))
    }

    pub fn surface_mut(&mut self, wl: &WlSurface) -> Option<&mut Surface> {
        self.surface.as_mut().filter(|s| s.is(wl))
    }

    pub fn configure(&mut self, wl: &WlSurface, size: (u32, u32)) {
        if let Some(surface) = self.surface_mut(wl) {
            surface.configure(size);
        }
    }

    fn wake(&mut self) {
        if let Some(surface) = &mut self.surface {
            surface.damage_all();
        }
    }

    /// The timers: a long press, and sticky modifiers.
    pub fn deadline(&self) -> Option<Instant> {
        let hold = self
            .press
            .as_ref()
            .filter(|p| !p.done && !p.held && self.offer.is_none() && (!p.spec.hold.is_empty() || self.takes(&p.spec.key, p.id)))
            .map(|p| p.since + HOLD);
        let sticky = self.sticky.map(|(at, _)| at + STICKY);
        hold.into_iter().chain(sticky).min()
    }

    pub fn tick(&mut self, shell: &Shell, now: Instant) {
        if let Some(press) = &self.press
            && !press.done
            && now >= press.since + HOLD
            && self.takes(&press.spec.key, press.id)
        {
            let spec = press.spec.clone();
            if let Some(press) = &mut self.press {
                press.done = true;
            }
            self.tap(shell, &spec, None);
            self.wake();
        }
        if let Some(press) = &self.press
            && !press.done
            && !press.held
            && self.offer.is_none()
            && !press.spec.hold.is_empty()
            && now >= press.since + HOLD
        {
            let rect = self.keys.iter().find(|k| k.id == press.id).map_or([0.0; 4], |k| k.rect);
            let options: Vec<char> = press.spec.hold.chars().collect();
            let cell = 56.0;
            let width = options.len() as f32 * cell + 12.0;
            let room = self.surface.as_ref().map_or(0.0, |s| s.width as f32);
            let x = (rect[0] + rect[2] / 2.0 - cell / 2.0 - 6.0).min(room - width).max(0.0);
            self.offer = Some(Offer { options, index: 0, at: [x, (rect[1] - 68.0 - 6.0).max(0.0)] });
            self.wake();
        }
        if let Some((at, modifier)) = self.sticky
            && now >= at + STICKY
        {
            self.sticky = None;
            if self.mods.get(&modifier) == Some(&1) {
                self.release_sticky();
                self.wake();
            }
        }
    }

    fn languages(shell: &Shell) -> &[String] {
        &shell.config.keyboard.layouts
    }

    fn language<'a>(&self, shell: &'a Shell) -> &'a str {
        let all = Self::languages(shell);
        if all.is_empty() { "us" } else { &all[self.place_of_language(shell) % all.len()] }
    }

    /// A terminal begins with English, whatever is typed elsewhere.
    fn place_of_language(&self, shell: &Shell) -> usize {
        self.languages[usize::from(self.terminal)].unwrap_or_else(|| {
            if self.terminal { Self::languages(shell).iter().position(|l| l == "us").unwrap_or(0) } else { 0 }
        })
    }

    /// Words are offered here: in a field that can show them, and not for a password or a number.
    fn suggests(&self, shell: &Shell) -> bool {
        shell.config.keyboard.suggest
            && !self.embedded
            && matches!(shell.state.text_field, Some(field) if !matches!(field, TextField::Password | TextField::Number))
    }

    fn learn(&mut self, shell: &Shell, word: &str) {
        // A terminal, or a program that does not tell of its fields, may ask for a password there.
        if shell.config.keyboard.learn && !self.terminal && shell.state.text_field == Some(TextField::Text) {
            let language = self.language(shell).to_owned();
            if let Some(guesser) = &self.guesser {
                guesser.learn(&language, word);
            }
        }
    }

    /// Asks for the word that is meant. Until the answer comes, the last one stays if it still fits.
    fn offer_word(&mut self, shell: &Shell) {
        self.asked_words += 1;
        if !self.suggests(shell) {
            self.offered = None;
            self.changed = true;
            return;
        }
        let Typing { word, before, .. } = &self.typing;
        if word.is_empty() || self.offered.as_ref().is_some_and(|offered| offered == word || !offered.starts_with(word.as_str())) {
            self.offered = None;
        }
        let ask = Ask { count: self.asked_words, language: self.language(shell).to_owned(), before: before.clone(), word: word.clone(), shown: self.offered.clone() };
        self.wake_guesser(shell);
        if let Some(guesser) = &self.guesser {
            guesser.ask(ask);
        }
        // Without a word the last one stays for a moment, until the answer is here.
        self.changed |= self.offered.is_some();
    }

    /// The guess floats beside the caret, over the program.
    fn float(&mut self, shell: &Shell, text: &mut Text, size: [f32; 2], scale: f32) {
        self.changed = false;
        let floats = self.offered.clone().map(|word| (self.typing.word.clone(), word));
        if floats == self.floats {
            return;
        }
        self.floats = floats;
        // Lifted off the edge the keys may be over the caret, where a tall popup would take their touches.
        let screen = (shell.keys_form.get().shape(size).lift <= 0.0).then_some(size[1] as i32);
        let theme = &shell.theme;
        let picture = self.floats.as_ref().map(|(typed, word)| {
            // One that puts right what is typed is bright as a whole.
            let (done, rest) = word.strip_prefix(typed.as_str()).map_or(("", word.as_str()), |rest| (typed.as_str(), rest));
            let words = [(done, theme.text_dim), (rest, theme.text)];
            let (pixels, [width, height], plate) = text.plate(&words, Font::mono(LETTERS), scale, theme.surface, theme.text_dim);
            Picture { pixels, width, height, size: plate, screen }
        });
        show(shell, picture.as_ref());
    }

    /// This key takes the guess when it is let go, and is itself when it is held.
    fn takes(&self, key: &str, id: Id) -> bool {
        key == "Tab" && id.0 < 200 && self.offered.is_some() && self.shift == 0 && self.mods.values().all(|v| *v == 0)
    }

    fn wake_guesser(&mut self, shell: &Shell) {
        if self.guesser.is_none() {
            let post = shell.post();
            let guesser = Guesser::start(move |told| post(crate::shell::Message::Guess(told)));
            guesser.wake(self.language(shell), links(shell));
            self.guesser = Some(guesser);
        }
    }

    /// The settings were read again.
    pub fn configured(&mut self, shell: &Shell) {
        self.stale = true;
        if let Some(guesser) = &self.guesser {
            // Hidden, it needs no model in memory, only on the disk.
            guesser.wake(if self.surface.is_some() { self.language(shell) } else { "" }, links(shell));
        }
    }

    pub fn guessed(&mut self, count: u64, word: Option<String>) {
        if count == self.asked_words {
            self.offered = word;
            self.changed = true;
            self.wake();
        }
    }

    /// What is typed is somewhere else now: a program was touched, or another one has the focus.
    pub fn restart(&mut self) {
        self.typing.restart();
        self.elsewhere_now();
    }

    /// The guess is for another place, and there will be a new one.
    fn elsewhere_now(&mut self) {
        self.offered = None;
        self.asked_words += 1;
        self.stale = true;
        self.wake();
    }

    /// Follows what was sent, to know the word before the caret.
    fn note(&mut self, shell: &Shell, spec: &Spec, char: Option<char>) {
        if !self.suggests(shell) {
            self.typing.forget();
            self.offered = None;
            self.asked_words += 1;
            self.changed = true;
            return;
        }
        if spec.ctrl || self.mods.values().any(|v| *v > 0) {
            self.typing.forget();
        } else {
            let key = char.map_or_else(|| spec.key.clone(), |c| c.to_string());
            let key = if self.shift > 0 && key.chars().count() == 1 { key.to_uppercase() } else { key };
            if let Some(word) = self.typing.typed(&key) {
                self.learn(shell, &word);
            }
        }
        self.offer_word(shell);
    }

    /// A key that was tapped. A sign after a suggestion stands at its word, without the space.
    fn tap(&mut self, shell: &Shell, spec: &Spec, char: Option<char>) {
        let key = char.or_else(|| spec.key.chars().next().filter(|_| spec.key.chars().count() == 1));
        if self.typing.spaced && key.is_some_and(|c| ".,!?:;)…".contains(c)) {
            self.type_key(shell, "BackSpace".into());
        }
        self.send(shell, spec, KeyAction::Tap, char);
        self.note(shell, spec, char);
    }

    /// Puts a suggestion in the place of the word before the caret.
    fn choose(&mut self, shell: &Shell, word: &str) {
        let (gone, rest) = self.typing.become_word(word);
        self.replace(shell, gone, &rest);
        self.type_key(shell, "space".into());
        self.learn(shell, word);
        self.offered = None;
        self.offer_word(shell);
    }

    fn replace(&self, shell: &Shell, gone: usize, rest: &str) {
        for _ in 0..gone {
            self.type_key(shell, "BackSpace".into());
        }
        for c in rest.chars() {
            self.type_key(shell, c.to_string());
        }
    }

    /// A tap of a key with nothing held.
    fn type_key(&self, shell: &Shell, key: String) {
        self.pass(shell, Sent { key, action: KeyAction::Tap, mods: Vec::new(), layout: self.language(shell).to_owned() });
    }

    /// Opens or closes it with the state of the services, on the focused output.
    pub fn sync(app: &mut App, qh: &QueueHandle<App>) {
        let wanted = app.shell.state.keyboard_visible;
        let pulled = app.shell.keyboard_pulled.borrow().clone().filter(|_| !wanted);
        let focused = pulled.as_ref().map_or_else(|| app.shell.focused_screen(), |(name, _)| name.clone());
        let part = pulled.map(|(_, part)| part);
        let board = &mut app.board;
        // What was let go too early slides back before it is gone.
        let leaves = !board.settled && board.slide.value < 0.98;
        if board.surface.is_some() && (!wanted && part.is_none() && !leaves || board.output != focused) {
            if let Some(mut surface) = board.surface.take() {
                surface.destroy(&mut app.renderer);
            }
            if let Some(guesser) = &board.guesser {
                guesser.rest();
            }
            board.offered = None;
            board.asked_words += 1;
            board.floats = None;
            show(&app.shell, None);
            board.press = None;
            board.offer = None;
            board.grab = None;
            board.slide.jump(1.0);
        }
        // It changes its form, or the screen was turned.
        if wanted && part.is_none() && board.surface.is_some() {
            board.settled = true;
            board.slide.set(0.0);
        }
        // A screen has no size until it is configured, and a layer without a height is an error.
        let size = app.screens.iter().find(|s| s.name == board.output).map(|s| s.size()).filter(|s| s[1] >= 1.0);
        if let (Some(surface), Some(size)) = (&mut board.surface, size) {
            // The windows go up with the keyboard that is pulled out. When it changes its form they move
            // when the hand is gone, and not under it.
            let zone = match (board.settled, board.grab) {
                (false, _) => {
                    let part = part.unwrap_or(1.0 - board.slide.value).clamp(0.0, 1.0);
                    // The floor of the screen still keeps its own part.
                    (part * room(&app.shell, size) - app.shell.floor()).max(0.0) as i32
                }
                (true, Some(_)) => board.asked.1,
                (true, None) => room(&app.shell, size) as i32,
            };
            if board.asked != (size[1], zone) {
                board.asked = (size[1], zone);
                let layer = surface.layer();
                layer.set_size(0, size[1] as u32);
                layer.set_exclusive_zone(zone);
                layer.commit();
                surface.damage_all();
            }
        }
        let target = format!("{} {}", app.shell.hypr.active_window, app.shell.panels.borrow().open);
        if target != board.target {
            let before = board.elsewhere.remove(&target).unwrap_or_default();
            let old = std::mem::replace(&mut board.target, target);
            let typed = board.typing.go(before);
            if !typed.is_empty() {
                // Windows come and go, and nobody goes back to all of them.
                if board.elsewhere.len() >= 16 {
                    board.elsewhere.clear();
                }
                board.elsewhere.insert(old, typed);
            }
            board.elsewhere_now();
        }
        let terminal = in_terminal(&app.shell);
        if terminal != board.terminal {
            board.terminal = terminal;
            board.functions = false;
            board.shift = 0;
            board.mods.clear();
            board.wake();
        }
        // What the focused field wants.
        let field = app.shell.state.text_field;
        if field != board.field {
            board.field = field;
            if field == Some(TextField::Number) {
                board.page = Page::Number;
            } else if board.page == Page::Number {
                board.page = Page::Letters;
            }
            board.shift = 0;
            board.mods.clear();
            board.restart();
        }
        if let Some(surface) = &mut board.surface {
            if let Some(part) = part {
                if board.slide.value != 1.0 - part {
                    board.slide.jump(1.0 - part);
                    surface.damage_all();
                }
            } else if !board.settled && board.slide.target != 1.0 {
                board.slide.set(1.0);
                surface.damage_all();
            }
            return;
        }
        if !wanted && part.is_none() {
            return;
        }
        let Some(screen) = app.screens.iter().find(|s| s.name == focused).or(app.screens.first()) else {
            return;
        };
        let output = screen.output.clone();
        let size = screen.size();
        if size[1] < 1.0 {
            return;
        }
        let zone = if wanted { room(&app.shell, size) as i32 } else { 0 };
        let name = screen.name.clone();
        let wl = app.compositor.create_surface(qh);
        let layer = app.layers.create_layer_surface(qh, wl, Layer::Overlay, Some("chili-keyboard"), Some(&output));
        layer.set_anchor(Anchor::LEFT | Anchor::RIGHT | Anchor::BOTTOM);
        layer.set_size(0, size[1] as u32);
        layer.set_exclusive_zone(zone);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
        let surface = Surface::new(app, qh, layer);
        let board = &mut app.board;
        board.surface = Some(surface);
        if app.shell.config.keyboard.suggest {
            board.wake_guesser(&app.shell);
            // The model may have gone to rest.
            board.configured(&app.shell);
        }
        board.region = [0; 4];
        board.output = name;
        board.asked = (size[1], zone);
        board.settled = wanted;
        board.slide.jump(1.0 - part.unwrap_or(0.0));
        if wanted {
            board.slide.set(0.0);
        }
    }

    fn release_sticky(&mut self) {
        if self.shift == 1 {
            self.shift = 0;
        }
        self.mods.retain(|_, v| *v == 2);
    }

    fn send(&self, shell: &Shell, spec: &Spec, action: KeyAction, char: Option<char>) {
        let key = char.map_or_else(|| spec.key.clone(), |c| c.to_string());
        if key.is_empty() {
            return;
        }
        let mut mods: Vec<Modifier> = self.mods.iter().filter(|(_, v)| **v > 0).map(|(m, _)| *m).collect();
        if spec.ctrl && !mods.contains(&Modifier::Ctrl) {
            mods.push(Modifier::Ctrl);
        }
        // A shortcut is that of the Latin letter on the key.
        let mut layout = self.language(shell).to_owned();
        let mut key = key;
        if mods.iter().any(|m| *m != Modifier::Shift)
            && let Some(latin) = key.chars().next().and_then(layouts::latin)
        {
            key = latin.to_string();
            layout = "us".into();
        }
        let single = key.chars().count() == 1;
        let upper = self.shift > 0 && single && key.to_uppercase() != key;
        if self.shift > 0 && !upper {
            mods.push(Modifier::Shift);
        }
        let key = if upper { key.to_uppercase() } else { key };
        if self.embedded {
            if matches!(action, KeyAction::Tap | KeyAction::Press) {
                self.typed.borrow_mut().push(key);
            }
            return;
        }
        self.pass(shell, Sent { key, action, mods, layout });
    }

    fn pass(&self, shell: &Shell, sent: Sent) {
        // A shell under test does not type into the window in focus.
        if std::env::var_os("CHILI_DRY_KEYS").is_some() {
            log::info!("the keyboard would send {sent:?}");
            return;
        }
        shell.ask(Request::Key(sent));
    }

    fn act(&mut self, shell: &Shell, action: Action) {
        match action {
            Action::Shift => {
                let twice = self.shifted.is_some_and(|at| at.elapsed() < TWICE);
                self.shift = match self.shift {
                    0 => 1,
                    1 if twice => 2,
                    _ => 0,
                };
                self.shifted = Some(Instant::now());
            }
            Action::Layer => self.page = if self.page == Page::Letters { Page::Symbols } else { Page::Letters },
            Action::More => self.page = if self.page == Page::More { Page::Symbols } else { Page::More },
            Action::Language => {
                let next = (self.place_of_language(shell) + 1) % Self::languages(shell).len().max(1);
                self.languages[usize::from(self.terminal)] = Some(next);
                self.typing.forget();
                self.elsewhere_now();
            }
            Action::Functions => self.functions = !self.functions,
            Action::Hide if self.embedded => self.hide_asked = true,
            Action::Hide => shell.ask(Request::Keyboard { keyboard: Visibility::Hide }),
            Action::Split => {
                let split = self.split.unwrap_or(shell.config.keyboard.split);
                self.split = Some(!split);
            }
            Action::Fill => {
                let form = shell.keys_form.get().turn(self.area);
                shell.keys_form.set(form);
                form.save();
            }
        }
    }

    /// The key nearest to a point: its row by height, and within 80 pixels across.
    fn key_at(&self, p: [f32; 2]) -> Option<&Placed> {
        let row_of = |k: &Placed| (k.rect[1] - GAP / 2.0..k.rect[1] + k.rect[3] + GAP / 2.0).contains(&p[1]);
        let row = self.keys.iter().find(|k| row_of(k)).map(|k| k.id.0)?;
        self.keys
            .iter()
            .filter(|k| k.id.0 == row)
            .map(|k| (k, (k.rect[0] - p[0]).max(p[0] - k.rect[0] - k.rect[2]).max(0.0)))
            .filter(|(_, away)| *away < 80.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
    }

    fn begin(&mut self, shell: &Shell, p: [f32; 2]) {
        if let Some(press) = self.press.take() {
            self.press = Some(press);
            self.finish(shell);
        }
        // The bar above the keys is its handle, but for its own keys and the corners.
        let [x, y, w, _] = self.panel;
        if p[1] < y + BAR && !self.keys.iter().any(|k| k.id.0 == 255 && inside(k.rect, p)) {
            self.grab = Some(if p[0] < x + CORNER {
                Grab::Left([p[0] - x, p[1] - y])
            } else if p[0] > x + w - CORNER {
                Grab::Right([p[0] - x - w, p[1] - y])
            } else {
                Grab::Whole([p[0] - x, p[1] - y])
            });
            return;
        }
        let Some(placed) = self.key_at(p) else { return };
        let (id, spec) = (placed.id, placed.spec.clone());
        let loud = shell.config.keyboard.sound.clamp(0.0, 1.0) as f32;
        if loud > 0.0 {
            let _ = shell.sound.send(crate::system::audio::Ask::Click { low: spec.kind != Kind::Letter, loud });
        }
        let mut press = Press { id, spec: spec.clone(), x: p[0], held: false, done: false, travelled: false, since: Instant::now() };
        if spec.repeat {
            press.held = true;
            self.send(shell, &spec, KeyAction::Press, None);
            self.note(shell, &spec, None);
        } else if let Some(action) = spec.action {
            self.act(shell, action);
            press.done = true;
        } else if let Some(modifier) = spec.modifier {
            let next = (self.mods.get(&modifier).copied().unwrap_or(0) + 1) % 3;
            self.mods.insert(modifier, next);
            self.sticky = Some((Instant::now(), modifier));
            press.done = true;
        }
        self.press = Some(press);
    }

    fn drag(&mut self, shell: &Shell, p: [f32; 2]) {
        if let Some(grab) = self.grab {
            let rect = grab.pull(p, self.panel, self.area);
            let form = shell.keys_form.get();
            let mut shape = Shape::of(rect, self.area, common(shell, self.area, self.embedded));
            // Beside a password it stays at the edge, and is as high as before elsewhere.
            if self.embedded {
                shape.lift = form.shape(self.area).lift;
            }
            shell.keys_form.set(form.with(self.area, shape));
            return;
        }
        let Some(press) = &self.press else { return };
        if press.done {
            return;
        }
        if let Some(offer) = &mut self.offer {
            let at = ((p[0] - offer.at[0] - 6.0) / 56.0).floor();
            offer.index = (at.max(0.0) as usize).min(offer.options.len().saturating_sub(1));
            return;
        }
        // The space moves the caret.
        if press.spec.key == "space" {
            let step = 18.0;
            let mut sends = Vec::new();
            let press = self.press.as_mut().expect("there is a press");
            while (p[0] - press.x).abs() >= if press.travelled { step } else { 2.0 * step } {
                let right = p[0] > press.x;
                press.travelled = true;
                press.x += if right { step } else { -step };
                sends.push(if right { "Right" } else { "Left" });
            }
            for key in sends {
                let spec = layouts::plain_key(key);
                self.tap(shell, &spec, None);
            }
            return;
        }
        // Any other key stays the one that was touched, wherever the finger slips.
    }

    fn finish(&mut self, shell: &Shell) {
        if self.grab.take().is_some() {
            shell.keys_form.get().save();
        }
        let Some(mut press) = self.press.take() else { return };
        if press.done {
            return;
        }
        press.done = true;
        if press.held {
            self.send(shell, &press.spec, KeyAction::Release, None);
            // It has repeated, nobody knows how often.
            if press.since.elapsed() > REPEATS {
                self.typing.forget();
                self.elsewhere_now();
            }
        } else if let Some(offer) = self.offer.take() {
            self.tap(shell, &press.spec, offer.options.get(offer.index).copied());
        } else if self.takes(&press.spec.key, press.id) {
            if let Some(word) = self.offered.clone() {
                self.choose(shell, &word);
            }
        } else if !press.travelled {
            self.tap(shell, &press.spec, None);
        }
        self.release_sticky();
    }

    pub fn pointer(&mut self, shell: &Shell, event: &PointerEvent) {
        let at = [event.position.0 as f32, event.position.1 as f32];
        match event.kind {
            PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                self.pointer = at;
                self.drag(shell, at);
            }
            PointerEventKind::Press { button: LEFT, .. } => self.begin(shell, self.pointer),
            PointerEventKind::Release { button: LEFT, .. } => self.finish(shell),
            PointerEventKind::Leave { .. } => self.finish(shell),
            _ => return,
        }
        self.wake();
    }

    /// The rows between the bar and the letters, on a keyboard so wide.
    fn strips(&self, wide: f32) -> Vec<Vec<Spec>> {
        if self.embedded || self.page == Page::Number {
            return Vec::new();
        }
        let narrow = wide < NARROW;
        if self.terminal {
            // The interrupt is always there, if not among the tools.
            let control = usize::from(!self.functions && (narrow || room_for_controls(wide) == 0));
            let sides = if narrow { 16.0 } else { 40.0 };
            let room = ((wide - sides + GAP) / (SIGN + GAP)) as usize;
            let signs = [layouts::controls(control), layouts::signs(room - control, self.functions)].concat();
            if !narrow {
                return vec![signs];
            }
            let mut moves = layouts::moves();
            moves.push(layouts::functions(self.functions));
            return vec![moves, signs];
        }
        vec![layouts::idle(self.page)]
    }

    /// Where the keys are, in the coordinates of the surface. `away` tells how far down it is
    /// gone, from 0 to 1.
    fn place(&mut self, shell: &Shell, size: [f32; 2], away: f32) {
        let language = self.language(shell).to_owned();
        let many = Self::languages(shell).len() > 1;
        self.area = size;
        let mut shape = shell.keys_form.get().shape(size);
        if self.embedded {
            shape.lift = 0.0;
        }
        let [x, y, wide, board] = shape.rect(size, common(shell, size, self.embedded));
        let top = y + (size[1] - y) * away;
        self.panel = [x, top, wide, board];
        if wide < NARROW {
            let strips = self.strips(wide);
            let over = strips.len() as f32 * (STRIP + GAP);
            self.keys = place_small(layouts::small(&language, self.page, many), self.panel, over, shape.is_full());
            self.keys.extend(place_strips(strips, x + 8.0, top + BAR, wide - 16.0));
            self.handle = x + wide / 2.0;
            return;
        }
        let rows = layouts::rows(&language, self.page, many);
        let split = self.split.unwrap_or(shell.config.keyboard.split);
        let left = x + 20.0;
        let width = wide - 40.0;
        let inner_top = top + 14.0;
        let inner_h = board - 14.0 - FOOT;
        let strips = self.strips(wide);
        let over = strips.len() as f32 * (STRIP + GAP);
        let row_h = (inner_h - TOOLS - over - rows.len() as f32 * GAP) / rows.len() as f32;
        let mut keys = place_strips(strips, left, inner_top + TOOLS, width);
        let mut tools = layouts::tools();
        if self.terminal && !self.embedded {
            tools.push(layouts::functions(self.functions));
            tools.extend(layouts::controls(room_for_controls(wide)));
        }
        // Between the corners.
        let (first, last) = (x + CORNER + 8.0, x + wide - CORNER - 8.0);
        let tools_end = first + tools.len() as f32 * (72.0 + GAP);
        for (i, spec) in tools.into_iter().enumerate() {
            keys.push(Placed { id: (255, i as u8, 0), rect: [first + i as f32 * (72.0 + GAP), inner_top, 72.0, 40.0], spec });
        }
        keys.push(Placed { id: (255, 100, 0), rect: [last - 64.0, inner_top, 64.0, 40.0], spec: layouts::split() });
        keys.push(Placed { id: (255, 101, 0), rect: [last - 128.0 - GAP, inner_top, 64.0, 40.0], spec: layouts::fill(shape.is_full()) });
        // In the middle, if the tools do not reach it.
        self.handle = (x + wide / 2.0).max((tools_end + last - 128.0 - GAP) / 2.0);
        let number = self.page == Page::Number;
        let board_w = if number { width.min(row_h * 6.5) } else { width };
        let board_x = left + (width - board_w) / 2.0;
        let hole = if split && !number { width * 0.26 } else { 0.0 };
        let board_top = inner_top + inner_h - rows.len() as f32 * row_h - (rows.len() - 1) as f32 * GAP;
        for (r, row) in rows.into_iter().enumerate() {
            let units: f32 = row.iter().map(|k| k.width).sum();
            let unit = (board_w - hole - (row.len() - 1) as f32 * GAP) / units;
            let middle = {
                let mut sum = 0.0;
                row.iter().position(|k| {
                    sum += k.width;
                    sum >= units / 2.0 - 0.01
                })
            };
            let y = board_top + r as f32 * (row_h + GAP);
            let mut x = board_x;
            for (c, spec) in row.into_iter().enumerate() {
                let w = spec.width * unit;
                let widened = hole > 0.0 && Some(c) == middle;
                if widened && spec.key == "space" {
                    keys.push(Placed { id: (r as u8, c as u8, 1), rect: [x + hole + w / 2.0, y, w / 2.0, row_h], spec: spec.clone() });
                    keys.push(Placed { id: (r as u8, c as u8, 0), rect: [x, y, w / 2.0, row_h], spec });
                } else {
                    keys.push(Placed { id: (r as u8, c as u8, 0), rect: [x, y, w, row_h], spec });
                }
                x += w + GAP + if widened { hole } else { 0.0 };
            }
        }
        self.keys = keys;
    }

    pub fn draw(
        &mut self,
        shell: &Shell,
        text: &mut Text,
        renderer: &mut Renderer,
        compositor: &CompositorState,
        display: *mut c_void,
        qh: &QueueHandle<App>,
    ) {
        if let Err(error) = self.paint(shell, text, renderer, compositor, display, qh) {
            log::error!("cannot draw the keyboard: {error:#}");
        }
    }

    fn paint(
        &mut self,
        shell: &Shell,
        text: &mut Text,
        renderer: &mut Renderer,
        compositor: &CompositorState,
        display: *mut c_void,
        qh: &QueueHandle<App>,
    ) -> Result<()> {
        let Some(surface) = self.surface.as_ref().filter(|s| s.ready()) else {
            return Ok(());
        };
        let size = [surface.width as f32, surface.height as f32];
        let scale = surface.scale as f32;
        let now = Instant::now();
        let dt = self.last.map_or(1.0 / 60.0, |l| now.duration_since(l).as_secs_f32()).min(0.1);
        self.last = Some(now);
        if std::mem::take(&mut self.stale) {
            self.offer_word(shell);
        }
        if self.changed {
            self.float(shell, text, size, scale);
        }
        let mut moving = self.slide.step(dt);
        self.place(shell, size, self.slide.value.max(0.0));
        for i in 0..self.keys.len() {
            if self.takes(&self.keys[i].spec.key, self.keys[i].id) {
                self.keys[i].spec.kind = Kind::Taker;
            }
        }
        let [_, top, ..] = self.panel;
        let theme = &shell.theme;
        self.tube.warm = (1.2 - self.slide.value * 1.2).clamp(0.0, 1.0);
        self.tube.moving = self.slide.moving();
        let pressed = self.press.as_ref().filter(|p| !p.done || p.held).map(|p| p.id);
        for key in &self.keys {
            let spring = self.springs.entry(key.id).or_insert_with(|| Spring::new(0.0, 320.0, 15.0).precision(0.01));
            let down = pressed == Some(key.id);
            spring.stiffness = if down { 1400.0 } else { 320.0 };
            spring.damping = if down { 50.0 } else { 15.0 };
            spring.set(if down { 1.0 } else { 0.0 });
            moving |= spring.step(dt);
        }
        // The room the windows left for it. It changes with them, when the hand is gone.
        let tall = match self.grab {
            Some(_) => self.asked.1 as f32,
            None => room(shell, size),
        };
        let zone = [0.0, if self.grab.is_some() { size[1] - tall } else { top }, size[0], tall];
        // One picture of the keys and of what is beside them.
        let area = if tall > 0.0 {
            let y = zone[1].min(top);
            [0.0, y, size[0], (zone[1] + tall).max(top + self.panel[3]) - y]
        } else {
            self.panel
        };
        self.tube.place = [area[0], area[1]];
        moving |= self.tube.step(dt, theme);
        self.scene.clear();
        let mut passes = Vec::new();
        {
            let mut paint = Paint { scene: &mut self.scene, text, renderer, scale, clip: None, origin: [0.0, 0.0] };
            let paint = &mut paint;
            let (keys, springs, mods, shift) = (&self.keys, &self.springs, &self.mods, self.shift);
            let split = self.split.unwrap_or(shell.config.keyboard.split);
            let (panel, low, grabbed, handle) = (self.panel, shell.keys_form.get().shape(size).lift <= 0.0, self.grab.is_some(), self.handle);
            self.tube.draw(paint, &mut passes, theme, &shell.look, area, |paint, _| {
                paint.with_origin([-area[0], -area[1]], |paint| {
                    if tall > 0.0 {
                        draw_zone(paint, theme, zone);
                    }
                    draw_ground(paint, theme, panel, low, grabbed, handle);
                    for key in keys {
                        let value = springs.get(&key.id).map_or(0.0, |s| s.value);
                        let engaged = match key.spec.action {
                            Some(Action::Shift) => shift > 0,
                            Some(Action::Split) => split,
                            _ => key.spec.modifier.is_some_and(|m| mods.get(&m).copied().unwrap_or(0) > 0),
                        };
                        let locked = key.spec.action == Some(Action::Shift) && shift == 2;
                        draw_key(paint, theme, key, value, engaged, locked, shift > 0);
                    }
                });
            });
            if let Some(offer) = &self.offer {
                let rect = [offer.at[0], offer.at[1], offer.options.len() as f32 * 56.0 + 12.0, 68.0];
                paint.outline(rect, theme.surface, theme.text, 2.0, 0.0);
                for (i, c) in offer.options.iter().enumerate() {
                    let cell = [rect[0] + 6.0 + i as f32 * 56.0, rect[1] + 6.0, 56.0, 56.0];
                    let current = i == offer.index;
                    if current {
                        paint.rect(cell, theme.accent, 0.0);
                    }
                    let text = if self.shift > 0 { c.to_uppercase().to_string() } else { c.to_string() };
                    paint.centered(&text, Font::mono(LETTERS * 2.0), cell, if current { theme.surface } else { theme.text });
                }
            }
        }
        let surface = self.surface.as_mut().expect("it was there");
        // What is not under it lets the pointer through to the windows, and the lowest line of a tablet to
        // the way up from the bottom.
        let grip = if shell.tablet() { crate::views::tablet::GRIP } else { 0.0 };
        // While it is dragged, a quick hand does not leave it behind.
        let [x, _, wide, high] = self.panel;
        let panel = if self.grab.is_some() {
            [0.0, 0.0, size[0], size[1] - grip]
        } else if tall > 0.0 {
            [0.0, top, size[0], (size[1] - grip - top).min(tall)]
        } else {
            [x, top, wide, (size[1] - grip - top).min(high)]
        }
        .map(|v| v as i32);
        if panel != self.region {
            self.region = panel;
            surface.set_input(compositor, Some(&[panel]));
        }
        passes.push(Pass { output: Output::Screen, size, origin: [0.0, 0.0], clear: Some([0.0; 4]), scene: std::mem::take(&mut self.scene) });
        let result = surface.present(renderer, display, qh, &mut passes);
        if let Some(last) = passes.last_mut() {
            self.scene = std::mem::take(&mut last.scene);
        }
        if moving {
            surface.damage_all();
        } else {
            self.last = None;
        }
        result
    }
}

/// The keys of a narrow keyboard: every row is as wide as its keys need, in the middle.
fn place_small(rows: Vec<Vec<Spec>>, [x, top, w, h]: [f32; 4], over: f32, full: bool) -> Vec<Placed> {
    let mut keys = vec![
        Placed { id: (255, 101, 0), rect: [x + CORNER + 8.0, top + 12.0, 64.0, 40.0], spec: layouts::fill(full) },
        Placed { id: (255, 102, 0), rect: [x + w - CORNER - 72.0, top + 12.0, 64.0, 40.0], spec: layouts::hide() },
    ];
    let count = rows.len() as f32;
    let row_h = (h - BAR - over - FOOT - (count - 1.0) * GAP) / count;
    let wide = w - 16.0;
    // As wide as in the fullest row.
    let unit = rows
        .iter()
        .map(|row| (wide - (row.len() - 1) as f32 * GAP) / row.iter().map(|k| k.width).sum::<f32>())
        .fold(f32::MAX, f32::min);
    for (r, row) in rows.into_iter().enumerate() {
        let gaps = (row.len() - 1) as f32 * GAP;
        let units: f32 = row.iter().map(|k| k.width).sum();
        // Rows with keys that are not letters go from edge to edge.
        let mixed = row.iter().any(|k| k.kind != Kind::Letter);
        let own = if mixed { (wide - gaps) / units } else { unit };
        let mut at = x + 8.0 + (wide - gaps - units * own) / 2.0;
        let y = top + BAR + over + r as f32 * (row_h + GAP);
        for (c, spec) in row.into_iter().enumerate() {
            let key_w = spec.width * own;
            keys.push(Placed { id: (r as u8, c as u8, 0), rect: [at, y, key_w, row_h], spec });
            at += key_w + GAP;
        }
    }
    keys
}

/// How many keys with Ctrl stand among the tools of a terminal. The handle keeps its place.
fn room_for_controls(wide: f32) -> usize {
    let free = wide - 2.0 * CORNER - 16.0 - 128.0 - GAP - 160.0;
    ((free / (72.0 + GAP)) as usize).saturating_sub(layouts::tools().len() + 1)
}

/// The rows over the letters.
fn place_strips(strips: Vec<Vec<Spec>>, x: f32, top: f32, wide: f32) -> Vec<Placed> {
    let mut keys = Vec::new();
    let last = strips.len();
    for (r, row) in strips.into_iter().enumerate() {
        let units = row.iter().map(|k| k.width).sum::<f32>();
        let unit = (wide - row.len().saturating_sub(1) as f32 * GAP) / units.max(1.0);
        let y = top + r as f32 * (STRIP + GAP);
        let mut at = x;
        for (c, spec) in row.into_iter().enumerate() {
            let w = spec.width * unit;
            keys.push(Placed { id: (255 - (last - r) as u8, c as u8, 0), rect: [at, y, w, STRIP], spec });
            at += w + GAP;
        }
    }
    keys
}

/// What is beside a narrow keyboard at the edge, over the whole width.
fn draw_zone(paint: &mut Paint, theme: &Theme, zone: [f32; 4]) {
    paint.rect(zone, theme.surface, 0.0);
    paint.rect([zone[0], zone[1], zone[2], 2.0], theme.text, 0.0);
}

/// What the keys lie on, with the handle and the corners. The line over it is that of the edge:
/// one that lies over the windows has no frame.
fn draw_ground(paint: &mut Paint, theme: &Theme, panel: [f32; 4], low: bool, grabbed: bool, handle: f32) {
    let [x, y, w, _] = panel;
    paint.rect(panel, theme.surface, 0.0);
    if low {
        paint.rect([x, y, w, 2.0], theme.text, 0.0);
    }
    let long = if grabbed { 88.0 } else { 64.0 };
    let tone = if grabbed { theme.text } else { theme.text_dim };
    paint.rect([(handle - long / 2.0).round(), y + 30.0, long, 4.0], tone, 2.0);
    // The corners are pulled.
    for left in [x + 14.0, x + w - 14.0 - 20.0] {
        paint.rect([left, y + 14.0, 20.0, 3.0], tone, 0.0);
        let side = if left < x + w / 2.0 { left } else { left + 17.0 };
        paint.rect([side, y + 14.0, 3.0, 20.0], tone, 0.0);
    }
}

fn label(spec: &Spec, upper: bool) -> String {
    if upper && spec.key.chars().count() == 1 { spec.label.to_uppercase() } else { spec.label.clone() }
}

/// Whole steps, and one in between for small keys.
fn letter_zoom(fits: f32) -> f32 {
    if (1.5..2.0).contains(&fits) { 1.5 } else { fits.floor().clamp(1.0, 3.0) }
}

fn draw_key(paint: &mut Paint, theme: &Theme, key: &Placed, press: f32, engaged: bool, locked: bool, upper: bool) {
    let spec = &key.spec;
    let bright = engaged || spec.kind == Kind::Primary;
    let plate = if bright { theme.text } else { theme.surface };
    let ink = if bright {
        theme.surface
    } else if matches!(spec.kind, Kind::Letter | Kind::Taker) {
        theme.text
    } else {
        theme.text_dim
    };
    let border = if bright {
        theme.text
    } else if matches!(spec.kind, Kind::Letter | Kind::Taker) {
        theme.text_dim
    } else {
        theme.low
    };
    let lit = press > 0.4;
    paint.outline(key.rect, if lit { theme.accent } else { plate }, border, 1.0, RADIUS);
    let ink = if lit { theme.surface } else { ink };
    let sunk = ((press.max(0.0) * 2.0).round() * 2.0).min(6.0);
    let [x, y, w, h] = key.rect;
    let place = [x, y + sunk, w, h];
    if !spec.icon.is_empty() {
        let icon = if locked { "shift_lock" } else { spec.icon };
        let zoom = if w.min(h) > 90.0 { 2.0 } else { 1.0 };
        paint.centered(icon, Font::icons(20.0 * zoom), place, ink);
    } else {
        let zoom = if spec.kind == Kind::Letter { letter_zoom((h * 0.5).min(w * 0.7) / 16.0) } else { 1.0 };
        paint.centered(&label(spec, upper), Font::mono(LETTERS * zoom), place, ink);
    }
    if !spec.hint.is_empty() {
        let size = paint.measure(&spec.hint, Font::mono(LETTERS));
        paint.label(&spec.hint, Font::mono(LETTERS), x + w - 8.0 - size[0], y + 5.0, theme.text_dim);
    }
}
