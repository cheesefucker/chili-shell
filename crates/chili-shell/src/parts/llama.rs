//! The language models in the drawer: the one that works, the video card under it, and all that
//! are here. The widgets of the dashboard are in the repository of `llamactl`.

use chili_gfx::Pass;
use serde_json::Value;

use super::{
    Part, host::pair, scope,
    list::{Done, ListPart, Row},
};
use crate::{
    shell::Shell,
    system::llama::{gigabytes, number, run, text, tokens},
    ui::{
        button::Button,
        input::{Input, LEFT, Pointer, inside},
        paint::Paint,
    },
};

/// Keeps `llamactl watch` going while a part is open.
#[derive(Default)]
struct Watching(bool);

impl Watching {
    fn start(&mut self, shell: &Shell) {
        if !self.0 {
            self.0 = true;
            shell.watch_llama(true);
        }
        shell.llama.borrow_mut().tick();
    }

    fn stop(&mut self, shell: &Shell) {
        if self.0 {
            self.0 = false;
            shell.watch_llama(false);
        }
    }
}

fn speeds(shell: &Shell) -> Vec<f32> {
    let llama = shell.llama.borrow();
    let peak = llama.speeds.iter().fold(10.0_f32, |a, b| a.max(*b));
    llama.speeds.iter().map(|s| s / peak).collect()
}

fn heat(gpu: Option<&Value>, most: usize) -> (String, bool) {
    let temps: Vec<f64> = gpu
        .and_then(|g| g.get("temps"))
        .and_then(Value::as_array)
        .map(|t| t.iter().map(|t| number(t, "value")).collect())
        .unwrap_or_default();
    let text = temps.iter().take(most).map(|t| format!("{}°", t.round())).collect::<Vec<_>>().join(" ");
    (if text.is_empty() { "–".into() } else { text }, temps.iter().any(|t| *t > 90.0))
}

fn row(model: &Value, waiting: &str) -> Row {
    let name = text(model, "name");
    let mut detail = vec![format!("{}k", (number(model, "limit") / 1024.0).round())];
    if model.get("exists").and_then(Value::as_bool) == Some(false) {
        detail.push("no file".into());
    } else if number(model, "size") > 0.0 {
        detail.push(format!("{} GB", gigabytes(number(model, "size"))));
    }
    if !text(model, "spec").is_empty() {
        detail.push(text(model, "spec").to_owned());
    }
    Row {
        id: name.to_owned(),
        icon: if model.get("vision").and_then(Value::as_bool) == Some(true) { "visibility" } else { "deployed_code" }.into(),
        title: name.to_owned(),
        detail: detail.join(" · "),
        active: text(model, "status") == "loaded",
        busy: waiting == name || text(model, "status") == "loading",
        extra: 0.0,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Key {
    Unload,
    Restart,
}

/// Buttons beside the switch of a list: unload and restart.
struct Keys {
    pointer: Pointer,
    hits: Vec<(Key, [f32; 4])>,
    pressed: Option<Key>,
}

impl Keys {
    fn new() -> Self {
        Self { pointer: Pointer::default(), hits: Vec::new(), pressed: None }
    }

    /// Takes the pointer; returns whether one of the keys took it.
    fn input(&mut self, input: Input) -> bool {
        self.pointer.feed(input);
        let over = self.pointer.at.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(k, _)| *k);
        match input {
            Input::Press(LEFT) if over.is_some() => {
                self.pressed = over;
                true
            }
            Input::Release(LEFT) if self.pressed.is_some() => {
                if self.pressed.take() == over {
                    match over {
                        Some(Key::Unload) => run(&["unload"]),
                        Some(Key::Restart) => run(&["restart"]),
                        None => {}
                    }
                }
                true
            }
            _ => false,
        }
    }

    fn draw(&mut self, paint: &mut Paint, shell: &Shell, right: f32, y: f32) {
        let theme = &shell.theme;
        let llama = shell.llama.borrow();
        let over = self.pointer.at.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(k, _)| *k);
        let mut x = right;
        self.hits.clear();
        for (key, label, enabled) in [(Key::Restart, "RESTART", llama.online), (Key::Unload, "UNLOAD", llama.model().is_some())] {
            let mut button = Button::words(label);
            button.enabled = enabled;
            button.hovered = over == Some(key);
            button.pressed = button.hovered && self.pressed == Some(key);
            let bw = button.width(paint);
            x -= bw;
            let rect = [x, y, bw, 30.0];
            button.draw(paint, theme, rect);
            if enabled {
                self.hits.push((key, rect));
            }
            x -= 8.0;
        }
    }
}

/// The models in the drawer: a card of the one that works, then the shelf.
pub struct Models {
    watching: Watching,
    list: ListPart,
    keys: Keys,
}

impl Models {
    pub fn new(shell: &Shell) -> Self {
        Self {
            watching: Watching::default(),
            list: ListPart::new("Models", "No models", shell.llama.borrow().running()),
            keys: Keys::new(),
        }
    }

    fn facts(shell: &Shell) -> Vec<(&'static str, String, bool)> {
        let llama = shell.llama.borrow();
        let model = llama.model();
        let gpu = llama.gpu();
        let get = |key: &str| model.map_or(0.0, |m| number(m, key));
        let gpu_get = |key: &str| gpu.map_or(0.0, |g| number(g, key));
        let mut facts = Vec::new();
        if model.is_some() {
            let read = if get("promptSpeed") > 0.0 { get("promptSpeed") } else { get("avgPrompt") };
            let drafts = model.and_then(|m| m.get("specAccept")).and_then(Value::as_f64).filter(|a| *a >= 0.0);
            facts.push(("Ctx", format!("{}/{}", tokens(get("used")), tokens(get("nCtx"))), false));
            facts.push(("Read", format!("{} t/s", read.round()), false));
            facts.push(("Cached", format!("{}/{}", tokens(get("promptCached")), tokens(get("promptTokens"))), false));
            facts.push(("Draft", drafts.map_or("–".into(), |a| format!("{}%", (a * 100.0).round())), false));
        }
        let (heat, hot) = heat(gpu, 2);
        facts.push(("Power", format!("{}W", gpu_get("power").round()), false));
        facts.push(("Heat", heat, hot));
        facts.push(("Fan", format!("{}", gpu_get("fan")), false));
        facts.push(("Evict", format!("{}M", (gpu_get("evicted") / 1048576.0).round()), gpu_get("evicted") > 0.0));
        facts
    }

    fn card_height(shell: &Shell) -> f32 {
        let llama = shell.llama.borrow();
        if !llama.online {
            return 0.0;
        }
        let mut tall = 0.0;
        if llama.model().is_some() {
            tall += 64.0 + 10.0;
        }
        if llama.gpu().is_some() {
            tall += 30.0 + 4.0 + 14.0 + 10.0;
        }
        drop(llama);
        tall + Self::facts(shell).len().div_ceil(2) as f32 * 30.0 + 10.0 + 30.0 + 12.0
    }
}

impl Part for Models {
    fn bare(&mut self) {
        self.list.head = 0.0;
    }

    fn scrolls(&self) -> bool {
        self.list.scrolls()
    }

    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        self.watching.start(shell);
        self.list.top = Self::card_height(shell);
        let running = shell.llama.borrow().running();
        self.list.update(running, dt) || true
    }

    fn deadline(&self) -> Option<std::time::Instant> {
        self.list.deadline()
    }

    fn close(&mut self, shell: &Shell) {
        self.watching.stop(shell);
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        if self.keys.input(input) {
            return true;
        }
        let (taken, done) = self.list.input(input);
        match done {
            Some(Done::Toggled) => shell.llama.borrow().toggle_service(),
            Some(Done::Clicked(name)) => shell.llama.borrow_mut().toggle_model(&name),
            _ => {}
        }
        taken
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size_: [f32; 2]) {
        let theme = &shell.theme;
        let [w, _] = size_;
        let rows: Vec<Row> = {
            let llama = shell.llama.borrow();
            llama.models().iter().map(|m| row(m, &llama.waiting)).collect()
        };
        let running = shell.llama.borrow().running();
        self.list.draw(shell, paint, size_, running, &rows, |_, _, _| {});
        if self.list.top <= 0.0 {
            self.keys.hits.clear();
            return;
        }
        let (x, width) = (18.0, w - 36.0);
        let mut y = self.list.head.max(6.0);
        let (has_model, gpu) = {
            let llama = shell.llama.borrow();
            let gpu = llama.gpu().map(|g| (number(g, "llamaVram"), number(g, "otherVram"), number(g, "vramTotal")));
            (llama.model().is_some(), gpu)
        };
        if has_model {
            scope(paint, theme, [x, y, width, 64.0], shell.look.drift, 0.0, 0.0, &speeds(shell), theme.text);
            y += 64.0 + 10.0;
        }
        if let Some((own, other, total)) = gpu {
            pair(paint, shell, "VRAM", &format!("{}+{}/{}G", gigabytes(own), gigabytes(other), gigabytes(total)), theme.text, x, y, width);
            y += 34.0;
            let (part, extra) = if total > 0.0 { ((own / total) as f32, (other / total) as f32) } else { (0.0, 0.0) };
            crate::ui::marks::Marks::new(theme, "code").draw(paint, [x, y, width, 14.0], |u| {
                u.float(shell.look.drift).float(part).float(extra).vec4(theme.accent);
            });
            y += 14.0 + 10.0;
        }
        let facts = Self::facts(shell);
        let cell = (width - 20.0) / 2.0;
        for (i, (title, value, bad)) in facts.iter().enumerate() {
            pair(paint, shell, title, value, if *bad { theme.error } else { theme.text }, x + (i % 2) as f32 * (cell + 20.0), y + (i / 2) as f32 * 30.0, cell);
        }
        y += facts.len().div_ceil(2) as f32 * 30.0 + 10.0;
        // The keys sit at the left under the card.
        let keys_w = {
            let unload = Button::words("UNLOAD").width(paint);
            let restart = Button::words("RESTART").width(paint);
            unload + restart + 8.0
        };
        self.keys.draw(paint, shell, x + keys_w, y);
    }
}
