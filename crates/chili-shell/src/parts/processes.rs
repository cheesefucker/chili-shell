//! The programs that take the most of the processor or of the memory.

use chili_gfx::Pass;

use super::{Part, Watching, meter, words, words_right, words_width};
use crate::{
    shell::Shell,
    system::monitor::size,
    ui::{
        input::{Input, LEFT, Pointer, inside},
        marks::charge,
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS},
    },
};

pub struct Processes {
    watching: Watching,
    pointer: Pointer,
    by_memory: bool,
    head: Spring,
    tail: Spring,
    tabs: [[f32; 4]; 2],
    pressed: Option<usize>,
}

impl Processes {
    pub fn new() -> Self {
        Self {
            watching: Watching::default(),
            pointer: Pointer::default(),
            by_memory: false,
            head: Spring::new(-1.0, 400.0, 40.0).precision(0.05),
            tail: Spring::new(-1.0, 400.0, 40.0).precision(0.05),
            tabs: [[0.0; 4]; 2],
            pressed: None,
        }
    }
}

impl Part for Processes {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        self.watching.start(shell, true);
        let tab = self.tabs[usize::from(self.by_memory)];
        if self.head.value < 0.0 {
            self.head = Spring::new(tab[0], 400.0, 40.0).precision(0.05);
            self.tail = Spring::new(tab[0] + tab[2], 400.0, 40.0).precision(0.05);
        }
        self.head.set(tab[0]);
        self.tail.set(tab[0] + tab[2]);
        let a = self.head.step(dt);
        let b = self.tail.step(dt);
        a || b || true
    }

    fn close(&mut self, shell: &Shell) {
        self.watching.stop(shell, true);
    }

    fn input(&mut self, _shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        let over = self.pointer.at.and_then(|p| self.tabs.iter().position(|r| inside(*r, p)));
        match input {
            Input::Press(LEFT) => self.pressed = over,
            Input::Release(LEFT) => {
                if let Some(tab) = self.pressed.take().filter(|t| Some(*t) == over) {
                    let memory = tab == 1;
                    // The near edge leads, the far one follows.
                    let right = memory && !self.by_memory;
                    let (fast, slow) = ((700.0, 52.0), (400.0, 40.0));
                    let (h, t) = if right { (slow, fast) } else { (fast, slow) };
                    self.head = Spring::new(self.head.value, h.0, h.1).precision(0.05);
                    self.tail = Spring::new(self.tail.value, t.0, t.1).precision(0.05);
                    self.by_memory = memory;
                }
            }
            _ => {}
        }
        true
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size_: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size_;
        let th = paint.measure("A", Font::mono(LETTERS))[1];
        words(paint, "Programs", LETTERS, 18.0, 8.0 + (32.0 - th) / 2.0, theme.text);
        // The tabs.
        let names = ["Processor", "Memory"];
        let widths: Vec<f32> = names.iter().map(|n| words_width(paint, n, LETTERS) + 20.0).collect();
        let mut x = w - 14.0 - widths.iter().sum::<f32>();
        for (i, name) in names.iter().enumerate() {
            self.tabs[i] = [x, 8.0, widths[i], 32.0];
            x += widths[i];
        }
        if self.head.value >= 0.0 {
            let left = (self.head.value.min(self.tail.value - 10.0) / 2.0).round() * 2.0;
            let width = ((self.tail.value - self.head.value).max(10.0) / 2.0).round() * 2.0;
            charge(paint, theme, shell.look.drift, [left, 8.0, width, 32.0], RADIUS);
        }
        let over = self.pointer.at.and_then(|p| self.tabs.iter().position(|r| inside(*r, p)));
        for (i, name) in names.iter().enumerate() {
            let rect = self.tabs[i];
            let active = usize::from(self.by_memory) == i;
            let ink = if active || over == Some(i) { theme.text } else { theme.dull() };
            words(paint, name, LETTERS, rect[0] + 10.0, rect[1] + (32.0 - th) / 2.0, ink);
        }
        let load = shell.load.borrow();
        let mut most: Vec<_> = load.tasks.iter().collect();
        if self.by_memory {
            most.sort_by(|a, b| b.memory.total_cmp(&a.memory));
        } else {
            most.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
        }
        most.truncate(6);
        if most.is_empty() {
            paint.centered("COUNTING", Font::mono(LETTERS), [0.0, 0.0, w, h], theme.text_dim);
            return;
        }
        let key = |t: &crate::system::monitor::Task| if self.by_memory { t.memory as f32 } else { t.cpu };
        let summit = key(most[0]).max(0.01);
        let width = w - 36.0;
        let small = paint.measure("A", Font::mono(18.0))[1];
        for (i, task) in most.iter().enumerate() {
            let y = 46.0 + i as f32 * 30.0;
            paint.with_clip([18.0, y, 250.0, 30.0], |paint| {
                words(paint, &task.name, 18.0, 18.0, y + (30.0 - small) / 2.0, theme.text);
            });
            if task.count > 1 {
                words(paint, &format!("×{}", task.count), LETTERS, 280.0, y + (30.0 - th) / 2.0, theme.text_dim);
            }
            meter(paint, theme, [338.0, y + 9.0, width - 530.0, 12.0], shell.look.drift, key(task) / summit, if i == 0 { theme.accent } else { theme.text });
            let cpu = format!("{:.1}%", task.cpu * 100.0);
            let big = paint.measure("A", Font::mono(19.0))[1];
            words_right(paint, &cpu, 19.0, 18.0 + width - 110.0, y + (30.0 - big) / 2.0, 100.0, if self.by_memory { theme.text_dim } else { theme.text });
            words_right(paint, &size(task.memory), 19.0, 18.0 + width, y + (30.0 - big) / 2.0, 100.0, if self.by_memory { theme.text } else { theme.text_dim });
        }
    }
}
