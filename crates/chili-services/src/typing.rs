use std::{
    collections::HashMap,
    fs::File,
    io::Write,
    os::fd::AsFd,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread,
    time::Instant,
};

use anyhow::{Context, Result};
use chili_ipc::{Key, KeyAction, Modifier, TextField};
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_keyboard::KeymapFormat, wl_registry, wl_seat::WlSeat},
};
use wayland_protocols_misc::{
    zwp_input_method_v2::client::{
        zwp_input_method_manager_v2::ZwpInputMethodManagerV2,
        zwp_input_method_v2::{self, ZwpInputMethodV2},
    },
    zwp_virtual_keyboard_v1::client::{
        zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
        zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
    },
};

use crate::{
    hub::Hub,
    keymap::{Keymap, Position},
};

const PRESSED: u32 = 1;
const RELEASED: u32 = 0;

/// The input method, which can insert text that has no key.
#[derive(Default)]
struct TextInput {
    method: Option<ZwpInputMethodV2>,
    active: AtomicBool,
    /// Number of `done` events, which the protocol wants back on commit.
    serial: AtomicU32,
    /// There is a draft after the caret.
    drafted: AtomicBool,
}

/// Types on behalf of the on-screen keyboard.
pub struct Typist {
    connection: Connection,
    keyboard: ZwpVirtualKeyboardV1,
    text_input: Arc<TextInput>,
    keymap: Keymap,
    started: Instant,
    /// Keys held down, by the name they were pressed with.
    held: Mutex<HashMap<String, Position>>,
}

impl Typist {
    pub fn start(layouts: &[String], hub: &Arc<Hub>) -> Result<Self> {
        let connection = Connection::connect_to_env()?;
        let (globals, queue) = registry_queue_init::<Focus>(&connection)?;
        let handle = queue.handle();
        let seat: WlSeat = globals.bind(&handle, 1..=1, ())?;

        let keyboard = globals
            .bind::<ZwpVirtualKeyboardManagerV1, _, _>(&handle, 1..=1, ())
            .context("the compositor has no virtual keyboards")?
            .create_virtual_keyboard(&seat, &handle, ());
        let keymap = Keymap::new(layouts)?;
        let file = keymap_file(&keymap.text)?;
        keyboard.keymap(
            KeymapFormat::XkbV1.into(),
            file.as_fd(),
            keymap.text.len() as u32 + 1,
        );

        let method = globals
            .bind::<ZwpInputMethodManagerV2, _, _>(&handle, 1..=1, ())
            .inspect_err(|error| log::warn!("text fields are not tracked: {error}"))
            .map(|manager| manager.get_input_method(&seat, &handle, ()))
            .ok();
        let text_input = Arc::new(TextInput {
            method,
            ..TextInput::default()
        });
        connection.flush()?;

        thread::spawn({
            let hub = hub.clone();
            let text_input = text_input.clone();
            move || follow(queue, hub, text_input)
        });
        Ok(Self {
            connection,
            keyboard,
            text_input,
            keymap,
            started: Instant::now(),
            held: Mutex::default(),
        })
    }

    pub fn key(&self, key: &Key) -> Result<()> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        // A program must not take the key for a part of the draft.
        if key.action != KeyAction::Release {
            self.text_input.draft("");
        }
        if key.action == KeyAction::Release {
            if let Some(position) = held.remove(&key.key) {
                self.send(position, RELEASED);
                self.modifiers(0, position.group);
            }
        } else {
            let Some(position) = self.keymap.find(&key.key, &key.layout) else {
                return self.text_input.insert(&key.key, &self.connection);
            };
            self.modifiers(modifier_mask(&key.mods, position.shift), position.group);
            self.send(position, PRESSED);
            if key.action == KeyAction::Tap {
                self.send(position, RELEASED);
                self.modifiers(0, position.group);
            } else {
                held.insert(key.key.clone(), position);
            }
        }
        self.connection.flush()?;
        Ok(())
    }

    /// Shows text after the caret that is not typed yet, where the field can do that.
    pub fn draft(&self, text: &str) -> Result<()> {
        self.text_input.draft(text);
        self.connection.flush()?;
        Ok(())
    }

    fn send(&self, position: Position, state: u32) {
        let time = self.started.elapsed().as_millis() as u32;
        self.keyboard.key(time, position.code, state);
    }

    fn modifiers(&self, mask: u32, group: u32) {
        self.keyboard.modifiers(mask, 0, 0, group);
    }
}

impl TextInput {
    fn draft(&self, text: &str) {
        let had = self.drafted.load(Ordering::Acquire);
        if let Some(method) = self.method.as_ref().filter(|_| self.active.load(Ordering::Acquire) && (had || !text.is_empty())) {
            method.set_preedit_string(text.to_owned(), 0, 0);
            method.commit(self.serial.load(Ordering::Acquire));
            self.drafted.store(!text.is_empty(), Ordering::Release);
        }
    }

    fn insert(&self, text: &str, connection: &Connection) -> Result<()> {
        let method = self
            .method
            .as_ref()
            .filter(|_| text.chars().count() == 1 && self.active.load(Ordering::Acquire))
            .with_context(|| format!("no key for {text:?}"))?;
        method.commit_string(text.to_owned());
        method.commit(self.serial.load(Ordering::Acquire));
        connection.flush()?;
        Ok(())
    }
}

/// Bits of the real modifiers, which XKB keeps in this order since X11.
fn modifier_mask(mods: &[Modifier], shift: bool) -> u32 {
    mods.iter()
        .map(|modifier| match modifier {
            Modifier::Shift => 1,
            Modifier::Ctrl => 1 << 2,
            Modifier::Alt => 1 << 3,
            Modifier::Super => 1 << 6,
        })
        .fold(u32::from(shift), |mask, bit| mask | bit)
}

fn keymap_file(text: &str) -> Result<File> {
    let fd = rustix::fs::memfd_create("chili-keymap", rustix::fs::MemfdFlags::CLOEXEC)?;
    let mut file = File::from(fd);
    file.write_all(text.as_bytes())?;
    file.write_all(&[0])?;
    Ok(file)
}

fn follow(mut queue: EventQueue<Focus>, hub: Arc<Hub>, text_input: Arc<TextInput>) {
    let mut focus = Focus {
        hub,
        text_input,
        active: false,
        field: TextField::Text,
    };
    loop {
        if let Err(error) = queue.blocking_dispatch(&mut focus) {
            log::info!("the compositor is gone: {error}");
            std::process::exit(0);
        }
    }
}

/// Collects the input method events, which take effect together on `done`.
struct Focus {
    hub: Arc<Hub>,
    text_input: Arc<TextInput>,
    active: bool,
    field: TextField,
}

impl Dispatch<ZwpInputMethodV2, ()> for Focus {
    fn event(
        focus: &mut Self,
        _: &ZwpInputMethodV2,
        event: zwp_input_method_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwp_input_method_v2::Event;
        match event {
            Event::Activate => {
                focus.active = true;
                focus.field = TextField::Text;
            }
            Event::Deactivate => {
                focus.active = false;
                focus.text_input.drafted.store(false, Ordering::Release);
            }
            Event::ContentType { purpose, .. } => {
                let purpose = match purpose {
                    WEnum::Value(purpose) => purpose as u32,
                    WEnum::Unknown(purpose) => purpose,
                };
                focus.field = text_field(purpose);
            }
            Event::Done => {
                focus.text_input.serial.fetch_add(1, Ordering::AcqRel);
                focus
                    .text_input
                    .active
                    .store(focus.active, Ordering::Release);
                focus
                    .hub
                    .set_text_field(focus.active.then_some(focus.field));
            }
            Event::Unavailable => {
                log::warn!("another input method is running, text fields are not tracked");
                focus.hub.set_text_field(None);
            }
            _ => {}
        }
    }
}

/// Maps `zwp_text_input_v3.content_purpose`.
fn text_field(purpose: u32) -> TextField {
    match purpose {
        2..=4 | 9..=12 => TextField::Number,
        8 => TextField::Password,
        13 => TextField::Terminal,
        _ => TextField::Text,
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Focus {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Focus: ignore WlSeat);
delegate_noop!(Focus: ZwpVirtualKeyboardManagerV1);
delegate_noop!(Focus: ZwpVirtualKeyboardV1);
delegate_noop!(Focus: ZwpInputMethodManagerV2);
