//! The block over the others: a page of the edit mode of the dashboard, or a plan.

use std::time::Instant;

use chili_gfx::Pass;

use super::{Part, event::Card, workshop::Workshop};
use crate::{
    panels::Sheet,
    shell::Shell,
    ui::{
        input::{Input, Key, Stroke},
        paint::Paint,
    },
};

#[derive(Default)]
pub struct Over {
    workshop: Workshop,
    card: Card,
    /// A plan is seen, and it stays while the block leaves.
    plan: bool,
}

impl Over {
    fn part(&self) -> &dyn Part {
        if self.plan { &self.card } else { &self.workshop }
    }

    fn part_mut(&mut self) -> &mut dyn Part {
        if self.plan { &mut self.card } else { &mut self.workshop }
    }
}

impl Part for Over {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        let plan = shell.panels.borrow().sheet.as_ref().map(|s| matches!(s, Sheet::Plan(..)));
        if let Some(plan) = plan.filter(|plan| *plan != self.plan) {
            self.part_mut().close(shell);
            self.plan = plan;
        }
        self.part_mut().update(shell, dt)
    }

    fn deadline(&self) -> Option<Instant> {
        self.part().deadline()
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.part_mut().input(shell, input)
    }

    fn fingers(&mut self, shell: &Shell, stroke: Stroke) -> bool {
        self.part_mut().fingers(shell, stroke)
    }

    fn busy(&self) -> bool {
        self.part().busy()
    }

    fn scrolls(&self) -> bool {
        self.part().scrolls()
    }

    fn calm(&self) -> bool {
        self.part().calm()
    }

    fn typing(&self) -> bool {
        self.part().typing()
    }

    fn sight(&self) -> Option<[f32; 2]> {
        self.part().sight()
    }

    fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        self.part_mut().key(shell, key)
    }

    fn escape(&mut self, shell: &Shell) -> bool {
        self.part_mut().escape(shell)
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, size: [f32; 2]) {
        self.part_mut().draw(shell, paint, passes, size);
    }

    fn close(&mut self, shell: &Shell) {
        self.part_mut().close(shell);
    }
}
