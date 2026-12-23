//! The password the hand types on the lock screen, shared by the screens of all outputs.

use std::{sync::Arc, time::Instant};

use super::pam::{self, Outcome, Secret};

pub struct Auth {
    pub buffer: Secret,
    pub message: String,
    pub busy: bool,
    /// When the last try failed, to shake the field.
    pub failed_at: Option<Instant>,
    /// When something was typed, to stir the picture.
    pub typed_at: Option<Instant>,
    fingers: u32,
    post: Arc<dyn Fn(Outcome, bool) + Send + Sync>,
}

impl Auth {
    /// `post` gets the outcome and whether it came from the finger.
    pub fn new(post: impl Fn(Outcome, bool) + Send + Sync + 'static) -> Self {
        Self {
            buffer: Secret::default(),
            message: String::new(),
            busy: false,
            failed_at: None,
            typed_at: None,
            fingers: 0,
            post: Arc::new(post),
        }
    }

    pub fn reset(&mut self) {
        self.buffer.clear();
        self.message.clear();
        // The next lock does not shake for what was wrong before this one opened.
        self.failed_at = None;
        self.fingers = 0;
    }

    pub fn type_text(&mut self, text: &str) {
        if !self.busy && self.buffer.len() < 256 {
            self.buffer.push_str(text);
            self.message.clear();
            self.typed_at = Some(Instant::now());
        }
    }

    pub fn erase(&mut self, everything: bool) {
        if !self.busy {
            if everything {
                self.buffer.clear();
            } else {
                self.buffer.pop();
            }
            self.typed_at = Some(Instant::now());
        }
    }

    /// Checks what was typed with `check`, on a thread of its own.
    pub fn submit(&mut self, check: impl FnOnce(Secret) -> Outcome + Send + 'static) {
        if self.busy || self.buffer.is_empty() {
            return;
        }
        self.message.clear();
        self.busy = true;
        let password = self.buffer.copy();
        let post = self.post_handle();
        std::thread::Builder::new()
            .name("chili-pam".into())
            .spawn(move || post(check(password), false))
            .map_err(|_| self.message = "Cannot check the password".into())
            .ok();
        if !self.message.is_empty() {
            self.busy = false;
        }
    }

    /// Waits for a finger on the reader, a few times.
    pub fn finger(&mut self) {
        if self.fingers >= 5 {
            return;
        }
        self.fingers += 1;
        let post = self.post_handle();
        let _ = std::thread::Builder::new()
            .name("chili-finger".into())
            .spawn(move || post(pam::check("fingerprint", None), true));
    }

    fn post_handle(&self) -> impl Fn(Outcome, bool) + Send + 'static {
        let post = self.post.clone();
        move |outcome, finger| post(outcome, finger)
    }

    /// The outcome came back; returns whether the screen opens.
    pub fn answered(&mut self, outcome: Outcome, finger: bool) -> bool {
        match outcome {
            Outcome::Passed => {
                self.busy = false;
                self.reset();
                true
            }
            Outcome::Failed(text) | Outcome::Broken(text) if !finger => {
                self.busy = false;
                self.buffer.clear();
                if self.message.is_empty() {
                    self.message = text;
                }
                self.failed_at = Some(Instant::now());
                false
            }
            _ => false,
        }
    }
}
