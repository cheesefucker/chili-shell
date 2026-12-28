//! Notes: a list of them, and a page to write the one that is open.

use std::{
    collections::BTreeSet,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use chili_gfx::Pass;
use chili_ipc::{Request, Visibility, link::Note};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

use super::{
    Part, rule,
    shared::{self, Clock},
};
use crate::{
    shell::{Message, Shell},
    system::{
        pam::Secret,
        time,
        vault::{Key as VaultKey, Vault},
    },
    ui::{
        button::Button,
        editor::{Act, Editor, shortcut},
        input::{Input, Key, Keysym, LEFT, Pointer, inside, scrolled},
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS, read_state, state_dir, write_state},
    },
    views::gate::{Face, Gate, TALL, Touch, WIDE},
};

const FILE: &str = "memos.json";
const HEAD: f32 = 46.0;
const SIDE: f32 = 18.0;
const ROW: f32 = 62.0;
const TOOL: f32 = 34.0;
/// How long a note tells that it was copied.
const TELLS: Duration = Duration::from_millis(1200);
/// What was written goes to the disk this long after.
const SAVES: Duration = Duration::from_secs(1);
/// The secret notes are locked when nobody touches the page for so long, also behind a closed dashboard.
const RESTS: Duration = Duration::from_secs(10 * 60);
/// The fewest letters of a master password.
const FEWEST: usize = 12;
/// The first line of a secret note that has no other.
const NAME: &str = "Secret note";
/// Under a secret note.
const FOOT: f32 = 26.0;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memo {
    pub text: String,
    /// In seconds since 1970.
    pub at: i64,
    /// All the words of a secret note. Its `text` is only the first line of them.
    #[serde(skip_serializing_if = "Option::is_none")]
    sealed: Option<String>,
    /// The other computers know it by this. A secret one has none, for nobody is told of it.
    #[serde(skip_serializing_if = "String::is_empty")]
    id: String,
    edited: i64,
    #[serde(skip_serializing_if = "Clock::is_empty")]
    clock: Clock,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    twin: bool,
}

/// What is left of a note that was thrown away, so that no other computer brings it back.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
struct Grave {
    id: String,
    clock: Clock,
    at: i64,
}

/// After this time every computer has heard of it.
const FORGOTTEN: i64 = 400 * 24 * 60 * 60;

/// What came of a master password.
pub struct Unlocked {
    count: u64,
    /// The key, with its vault if that is new. Nothing if the password was wrong.
    result: anyhow::Result<Option<(Option<Vault>, VaultKey)>>,
}

/// The notes on the disk, and the one that is open.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memos {
    list: Vec<Memo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    vault: Option<Vault>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    graves: Vec<Grave>,
    /// The number of this computer.
    #[serde(skip)]
    me: String,
    /// What has changed, and what of it is on the disk and can be told.
    #[serde(skip)]
    fresh: BTreeSet<String>,
    #[serde(skip)]
    told: BTreeSet<String>,
    /// The turn that another computer has made.
    #[serde(skip)]
    theirs: Option<u64>,
    /// An unfinished line of an older version; it becomes a note.
    #[serde(skip_serializing_if = "String::is_empty")]
    draft: String,
    /// The one that was thrown away last, and its place.
    #[serde(skip)]
    gone: Option<(usize, Memo)>,
    #[serde(skip)]
    open: Option<usize>,
    /// Grows when another note is opened.
    #[serde(skip)]
    turn: u64,
    #[serde(skip)]
    changed: Option<Instant>,
    /// The page waits for the clipboard, and what came from there.
    #[serde(skip)]
    waits: bool,
    #[serde(skip)]
    pasted: Option<String>,
    /// It is here while the secret notes can be read.
    #[serde(skip)]
    key: Option<VaultKey>,
    /// The words of the secret note that is open.
    #[serde(skip)]
    bare: Option<Zeroizing<String>>,
    /// The page is on the screen.
    #[serde(skip)]
    seen: bool,
    /// When a hand was last on the page.
    #[serde(skip)]
    used: Option<Instant>,
    /// The open note becomes a secret one as soon as there is a key.
    #[serde(skip)]
    wish: bool,
    /// How many passwords were tried, and whether the last one is still checked.
    #[serde(skip)]
    checks: u64,
    #[serde(skip)]
    checking: bool,
    /// Why the gate is still shut.
    #[serde(skip)]
    trouble: &'static str,
    /// The letters that were drawn have to be forgotten.
    #[serde(skip)]
    stale: bool,
}

impl Memos {
    pub fn load() -> Self {
        let mut memos: Self = read_state(FILE).unwrap_or_default();
        let draft = std::mem::take(&mut memos.draft);
        if !draft.trim().is_empty() {
            memos.list.insert(0, Memo { text: draft, at: now(), ..Memo::default() });
        }
        memos.me = me();
        memos.begin();
        memos
    }

    /// Gives the notes of an older version their numbers.
    fn begin(&mut self) {
        let old: Vec<usize> = (0..self.list.len()).filter(|i| self.list[*i].sealed.is_none() && self.list[*i].id.is_empty()).collect();
        if old.is_empty() {
            return;
        }
        // Their only copy is not to depend on what is new here.
        if let Err(error) = std::fs::copy(state_dir().join(FILE), spare_file()) {
            log::warn!("no copy of the notes: {error}");
        }
        for index in old {
            let at = self.list[index].at;
            self.stamp(index, at);
        }
        self.save();
    }

    fn save(&mut self) {
        let old = now() - FORGOTTEN;
        self.graves.retain(|g| g.at > old);
        // The tests are not to touch the notes of whoever runs them.
        if !cfg!(test) {
            write_state(FILE, self);
        }
        self.changed = None;
        self.told.append(&mut self.fresh);
    }

    /// This computer has changed the note.
    fn stamp(&mut self, index: usize, at: i64) {
        let Some(memo) = self.list.get_mut(index).filter(|m| m.sealed.is_none()) else { return };
        if memo.id.is_empty() {
            memo.id = new_number();
        }
        *memo.clock.entry(self.me.clone()).or_default() += 1;
        memo.edited = at;
        memo.twin = false;
        self.fresh.insert(memo.id.clone());
    }

    /// This computer has thrown it away.
    fn bury(&mut self, id: &str, mut clock: Clock) {
        if id.is_empty() {
            return;
        }
        *clock.entry(self.me.clone()).or_default() += 1;
        self.graves.retain(|g| g.id != id);
        self.graves.push(Grave { id: id.to_owned(), clock, at: now() });
        self.fresh.insert(id.to_owned());
    }

    /// The note with this number as it is told to others, also one that is gone.
    fn note(&self, id: &str) -> Option<Note> {
        let live = self.list.iter().find(|m| m.id == id && m.sealed.is_none());
        let live = live.map(|m| Note { id: id.into(), text: m.text.clone(), at: m.at, edited: m.edited, clock: m.clock.clone(), gone: false, twin: m.twin });
        live.or_else(|| self.graves.iter().find(|g| g.id == id).map(|g| Note { id: id.into(), at: g.at, edited: g.at, clock: g.clock.clone(), gone: true, ..Note::default() }))
    }

    /// All that the other computers may know.
    pub fn all(&self) -> Vec<Note> {
        let ids = self.list.iter().map(|m| &m.id).chain(self.graves.iter().map(|g| &g.id));
        ids.filter(|id| !id.is_empty()).filter_map(|id| self.note(id)).filter(shared::fits).collect()
    }

    /// What is to be told now; it is told once.
    pub fn news(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.told).iter().filter_map(|id| self.note(id)).filter(shared::fits).collect()
    }

    /// The notes of another computer. When there are none, it wants to hear all of these.
    pub fn receive(&mut self, notes: Vec<Note>) {
        if notes.is_empty() {
            let ids: Vec<String> = self.all().into_iter().map(|n| n.id).collect();
            self.told.extend(ids);
            return;
        }
        let mut changed = false;
        for theirs in notes.into_iter().filter(shared::fits) {
            // Nobody else knows the number of a secret note.
            let mine = self.note(&theirs.id);
            let (kept, spare) = shared::meet(mine.as_ref(), &theirs);
            if kept != theirs {
                // It does not know this yet.
                self.told.insert(kept.id.clone());
            }
            if Some(&kept) != mine.as_ref() {
                changed = true;
                self.put(kept);
            }
            if let Some(spare) = spare {
                let mine = self.note(&spare.id);
                let (kept, _) = shared::meet(mine.as_ref(), &spare);
                if Some(&kept) != mine.as_ref() {
                    changed = true;
                    self.put(kept);
                }
            }
        }
        if changed {
            self.save();
        }
    }

    fn put(&mut self, note: Note) {
        self.told.insert(note.id.clone());
        self.graves.retain(|g| g.id != note.id);
        let index = self.list.iter().position(|m| m.id == note.id);
        if note.gone {
            if let Some(index) = index {
                self.list.remove(index);
                self.closed_up(index);
            }
            self.graves.push(Grave { id: note.id, clock: note.clock, at: note.at });
            return;
        }
        let memo = Memo { text: note.text, at: note.at, sealed: None, id: note.id, edited: note.edited, clock: note.clock, twin: note.twin };
        if let Some(index) = index {
            let other = self.list[index].text != memo.text;
            self.list[index] = memo;
            if other && self.open == Some(index) {
                self.turn += 1;
                self.theirs = Some(self.turn);
            }
        } else {
            // The newest is the first.
            let index = self.list.iter().position(|m| m.at < memo.at).unwrap_or(self.list.len());
            self.list.insert(index, memo);
            self.open = self.open.map(|open| if open >= index { open + 1 } else { open });
        }
    }

    /// The note at this place is not there any more.
    fn closed_up(&mut self, index: usize) {
        match self.open {
            Some(open) if open == index => {
                self.open = None;
                self.bare = None;
                self.wish = false;
                self.turn += 1;
            }
            Some(open) if open > index => self.open = Some(open - 1),
            _ => {}
        }
    }

    /// Nothing is left of the notes without a word.
    fn tidy(&mut self) {
        let before = self.list.len();
        let mut at = 0;
        let open = self.open;
        let mut lost = Vec::new();
        self.list.retain_mut(|memo| {
            let kept = memo.sealed.is_some() || !memo.text.trim().is_empty();
            if !kept {
                lost.push((std::mem::take(&mut memo.id), std::mem::take(&mut memo.clock)));
                self.open = match (self.open, open) {
                    (_, Some(o)) if o == at => None,
                    (Some(now), Some(o)) if o > at => Some(now - 1),
                    (now, _) => now,
                };
            }
            at += 1;
            kept
        });
        for (id, clock) in lost {
            self.bury(&id, clock);
        }
        if self.list.len() != before {
            self.turn += 1;
            self.changed.get_or_insert_with(Instant::now);
        }
    }

    /// Opens a note, or an empty page.
    fn show(&mut self, index: Option<usize>) {
        if index.is_some() && index == self.open {
            return;
        }
        // The empty ones that go may stand before it.
        let lost = self.list.iter().take(index.unwrap_or(0)).filter(|m| m.sealed.is_none() && m.text.trim().is_empty()).count();
        self.tidy();
        self.open = index.map(|i| i - lost).filter(|i| *i < self.list.len());
        self.wish = false;
        self.enter();
    }

    fn current(&self) -> Option<&Memo> {
        self.open.and_then(|i| self.list.get(i))
    }

    /// The open note is a secret one.
    fn secret(&self) -> bool {
        self.current().is_some_and(|m| m.sealed.is_some())
    }

    /// A password is needed before the page can be seen.
    fn shut(&self) -> bool {
        self.wish || (self.secret() && self.bare.is_none())
    }

    /// There is nothing secret yet, so the password is a new one.
    fn fresh(&self) -> bool {
        !self.list.iter().chain(self.gone.as_ref().map(|(_, memo)| memo)).any(|m| m.sealed.is_some())
    }

    /// Reads the note that was opened, if it is secret and there is a key.
    fn enter(&mut self) {
        self.bare = None;
        self.trouble = "";
        self.turn += 1;
        let sealed = self.current().and_then(|m| m.sealed.as_ref());
        if let (Some(sealed), Some(key)) = (sealed, &self.key) {
            match key.unseal(sealed) {
                Ok(words) => self.bare = Some(words),
                Err(error) => {
                    log::warn!("a secret note can not be read: {error:#}");
                    self.trouble = "The note is damaged";
                }
            }
        }
    }

    /// Makes a secret note of the open one, or begins one.
    fn hide(&mut self, at: i64) {
        self.wish = false;
        let Some(key) = &self.key else { return };
        let old = self.open.and_then(|i| self.list.get(i)).map_or("", |m| &m.text);
        // The first line stays in sight, and the only one may be the secret itself.
        let named = old.lines().filter(|l| !l.trim().is_empty()).count() > 1;
        let words = Zeroizing::new(if named { old.to_owned() } else { format!("{NAME}\n{}", old.trim()) });
        let sealed = match key.seal(&words) {
            Ok(sealed) => sealed,
            Err(error) => {
                log::warn!("the note stays as it was: {error:#}");
                return;
            }
        };
        let index = *self.open.get_or_insert_with(|| {
            self.list.insert(0, Memo { at, ..Memo::default() });
            self.gone = None;
            0
        });
        let memo = &mut self.list[index];
        memo.text.zeroize();
        memo.text = name(&words);
        memo.sealed = Some(sealed);
        memo.twin = false;
        // What was told to the others goes there, and nobody hears of it as a secret.
        let (id, clock) = (std::mem::take(&mut memo.id), std::mem::take(&mut memo.clock));
        self.bury(&id, clock);
        // The copy from before the sharing has these words in the open.
        if !cfg!(test) {
            let _ = std::fs::remove_file(spare_file());
        }
        self.bare = Some(words);
        self.trouble = "";
        self.stale = true;
        self.turn += 1;
    }

    /// Forgets the key and all that was read with it.
    fn lock(&mut self) {
        self.key = None;
        self.bare = None;
        self.used = None;
        self.wish = false;
        self.checking = false;
        self.checks += 1;
        self.trouble = "";
        self.stale = true;
        self.turn += 1;
    }

    /// Nobody looks at the notes any more.
    pub fn leave(&mut self) {
        let secret = self.secret();
        if secret || self.key.is_some() || self.shut() || self.checking {
            self.lock();
        }
        if secret {
            self.open = None;
        }
    }

    /// Locks after a while without a hand.
    pub fn tire(&mut self) {
        if self.used.is_some_and(|at| at.elapsed() >= RESTS) {
            if self.seen {
                self.lock();
            } else {
                self.leave();
            }
        }
    }

    fn touch(&mut self) {
        if self.key.is_some() {
            self.used = Some(Instant::now());
        }
    }

    /// Whether the letters that were drawn have to be forgotten; tells it once.
    pub fn forgets(&mut self) -> bool {
        std::mem::take(&mut self.stale)
    }

    /// Checks a password, or begins with a new one. It takes a while, so the answer is a message.
    fn unlock(&mut self, shell: &Shell, password: Secret) {
        self.checks += 1;
        self.checking = true;
        self.trouble = "";
        let count = self.checks;
        let fresh = self.fresh();
        let vault = self.vault.clone();
        let post = shell.post();
        std::thread::spawn(move || {
            let result = match vault {
                _ if fresh => Vault::new(password.as_str()).map(|(vault, key)| Some((Some(vault), key))),
                Some(vault) => vault.unlock(password.as_str()).map(|key| key.map(|key| (None, key))),
                None => Err(anyhow::anyhow!("the file has secret notes and no vault")),
            };
            post(Message::Unlocked(Unlocked { count, result }));
        });
    }

    pub fn unlocked(&mut self, told: Unlocked) {
        // It was locked in the meantime.
        if !self.checking || told.count != self.checks {
            return;
        }
        self.checking = false;
        match told.result {
            Ok(Some((vault, key))) => {
                if vault.is_some() {
                    self.vault = vault;
                }
                self.key = Some(key);
                self.used = Some(Instant::now());
                if self.wish {
                    self.hide(now());
                    self.save();
                } else {
                    self.enter();
                }
            }
            Ok(None) => self.trouble = "Wrong password",
            Err(error) => {
                log::warn!("the secret notes stay locked: {error:#}");
                self.trouble = "It does not work, see the log";
            }
        }
    }

    fn written(&self) -> &str {
        match self.current() {
            Some(memo) if memo.sealed.is_some() => self.bare.as_ref().map_or("", |words| words.as_str()),
            Some(memo) => &memo.text,
            None => "",
        }
    }

    /// The words of the page. The first ones on an empty page begin a note.
    fn write(&mut self, text: &str, at: i64) {
        // What can not be read is not written over.
        if self.shut() {
            return;
        }
        if self.secret() {
            self.write_secret(text);
            return;
        }
        if self.open.is_none() && !text.is_empty() {
            self.list.insert(0, Memo { at, ..Memo::default() });
            self.open = Some(0);
            self.gone = None;
        }
        // The same words again are no change, or two pages would tell them to each other.
        if let Some(index) = self.open
            && let Some(memo) = self.list.get_mut(index).filter(|m| m.text != text)
        {
            text.clone_into(&mut memo.text);
            self.stamp(index, at);
            self.changed = Some(Instant::now());
        }
    }

    fn write_secret(&mut self, text: &str) {
        let (Some(key), Some(memo)) = (&self.key, self.open.and_then(|i| self.list.get_mut(i))) else { return };
        match key.seal(text) {
            Ok(sealed) => {
                memo.sealed = Some(sealed);
                memo.text = name(text);
                self.bare = Some(Zeroizing::new(text.to_owned()));
                self.changed = Some(Instant::now());
            }
            Err(error) => log::warn!("the secret note is not saved: {error:#}"),
        }
    }

    fn remove(&mut self, index: usize) {
        if index >= self.list.len() {
            return;
        }
        let memo = self.list.remove(index);
        self.bury(&memo.id, memo.clock.clone());
        self.gone = Some((index, memo));
        self.closed_up(index);
    }

    fn bring_back(&mut self) {
        if let Some((index, memo)) = self.gone.take() {
            self.tidy();
            let index = index.min(self.list.len());
            // It is newer than its grave, and another computer may have it again already.
            let mut memo = memo;
            if let Some(at) = self.graves.iter().position(|g| g.id == memo.id) {
                memo.clock = self.graves.remove(at).clock;
            } else if self.list.iter().any(|m| m.id == memo.id && !m.id.is_empty()) {
                memo.id = String::new();
                memo.clock = Clock::new();
            }
            self.list.insert(index, memo);
            self.stamp(index, now());
            self.open = Some(index);
            self.wish = false;
            self.enter();
        }
    }

    /// What was in the clipboard. It may come when nobody waits for it any more.
    pub fn arrived(&mut self, text: String) {
        if std::mem::take(&mut self.waits) {
            self.pasted = Some(text);
        }
    }
}

/// What the list tells of a secret note: its first line and nothing else, also if that is empty.
fn name(words: &str) -> String {
    let first = words.lines().next().unwrap_or_default().trim();
    if first.is_empty() { NAME.to_owned() } else { first.chars().take(80).collect() }
}

/// The notes as they were before they were shared.
fn spare_file() -> PathBuf {
    state_dir().join(format!("{FILE}.before-sharing"))
}

/// A number that no other note has.
pub fn new_number() -> String {
    let mut bytes = [0; 12];
    if getrandom::fill(&mut bytes).is_err() {
        let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        return shared::number(&[&me(), &since.as_nanos().to_string()]);
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The number of this computer. It is not in the file, which may be copied to another one.
pub fn me() -> String {
    let machine = std::fs::read_to_string("/etc/machine-id").unwrap_or_default();
    shared::number(&["chili-shell notes", machine.trim(), &state_dir().to_string_lossy()])
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Today the time, and the day before that.
fn date(at: i64) -> String {
    let (at, today) = (time::at(at), time::now());
    if (at.year, at.month, at.day) == (today.year, today.month, today.day) {
        format!("{}:{}", at.hours(), at.minutes())
    } else {
        format!("{} {}", at.day, &at.month_name()[..3])
    }
}

/// The first line with words, and what comes after it. A line as long as a book is not needed.
fn heads(text: &str) -> [String; 2] {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    std::array::from_fn(|_| lines.next().unwrap_or_default().chars().take(80).collect())
}

/// Asks for the text of the clipboard; the program that has it may be slow.
fn paste(shell: &Shell) {
    shell.memos.borrow_mut().waits = true;
    fetch(shell);
}

/// The text comes as a message, if there is any.
pub fn fetch(shell: &Shell) {
    let post = shell.post();
    std::thread::spawn(move || {
        let output = std::process::Command::new("wl-paste").args(["--no-newline", "--type", "text"]).output();
        match output {
            Ok(output) if output.status.success() => {
                post(Message::Pasted(String::from_utf8_lossy(&output.stdout).into_owned()));
            }
            Ok(_) => log::info!("there is no text in the clipboard"),
            Err(error) => log::warn!("wl-paste: {error}"),
        }
    });
}

/// What can be clicked, and what the hand went down on.
pub(super) struct Hits<T> {
    pub pointer: Pointer,
    pub rects: Vec<(T, [f32; 4])>,
    pressed: Option<T>,
}

impl<T> Default for Hits<T> {
    fn default() -> Self {
        Self { pointer: Pointer::default(), rects: Vec::new(), pressed: None }
    }
}

impl<T: Copy + PartialEq> Hits<T> {
    /// What is under the hand.
    pub fn under(&self) -> Option<T> {
        let at = self.pointer.at?;
        self.rects.iter().find(|(_, rect)| inside(*rect, at)).map(|(hit, _)| *hit)
    }

    /// Whether it is held down now.
    pub fn pressed(&self, hit: T) -> bool {
        self.pressed == Some(hit) && self.under() == Some(hit)
    }

    /// What was held is no longer.
    pub fn let_go(&mut self) {
        self.pressed = None;
    }

    /// Returns what was clicked.
    pub fn feed(&mut self, input: Input) -> Option<T> {
        self.pointer.feed(input);
        match input {
            Input::Leave => self.pressed = None,
            Input::Press(LEFT) => self.pressed = self.under(),
            Input::Release(LEFT) => {
                let pressed = self.pressed.take();
                return self.under().filter(|hit| Some(*hit) == pressed);
            }
            _ => {}
        }
        None
    }

    pub fn button(&mut self, shell: &Shell, paint: &mut Paint, mut button: Button, hit: T, rect: [f32; 4], enabled: bool) {
        if enabled {
            self.rects.push((hit, rect));
        }
        button.enabled = enabled;
        button.hovered = self.under() == Some(hit);
        button.pressed = button.hovered && self.pressed == Some(hit);
        button.draw(paint, &shell.theme, rect);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Slip {
    New,
    Undo,
    Open(usize),
    Copy(usize),
    Remove(usize),
}

/// The list of the notes.
#[derive(Default)]
pub struct Slips {
    hits: Hits<Slip>,
    scroll: f32,
    more: f32,
    copied: Option<(usize, Instant)>,
}

impl Part for Slips {
    fn update(&mut self, _shell: &Shell, _dt: f32) -> bool {
        if self.copied.is_some_and(|(_, at)| at.elapsed() >= TELLS) {
            self.copied = None;
        }
        false
    }

    fn deadline(&self) -> Option<Instant> {
        self.copied.map(|(_, at)| at + TELLS)
    }

    fn scrolls(&self) -> bool {
        self.more > 1.0
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        if let Input::Scroll { dy, fingers } = input {
            self.scroll = (self.scroll + scrolled(dy, fingers, 40.0)).clamp(0.0, self.more.max(0.0));
        }
        let Some(hit) = self.hits.feed(input) else {
            return true;
        };
        let mut memos = shell.memos.borrow_mut();
        match hit {
            Slip::New => {
                memos.show(None);
                self.scroll = 0.0;
            }
            Slip::Open(index) => memos.show(Some(index)),
            Slip::Copy(index) => {
                if let Some(memo) = memos.list.get(index) {
                    crate::settings::copy(&memo.text);
                    self.copied = Some((index, Instant::now()));
                }
                return true;
            }
            Slip::Remove(index) => {
                memos.remove(index);
                memos.save();
            }
            Slip::Undo => {
                memos.bring_back();
                memos.save();
            }
        }
        self.copied = None;
        true
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        let memos = shell.memos.borrow();
        self.hits.rects.clear();
        let undo = memos.gone.is_some();
        let wide = w - 20.0 - if undo { TOOL + 6.0 } else { 0.0 };
        self.hits.button(shell, paint, Button::words("New note"), Slip::New, [10.0, 6.0, wide, TOOL], true);
        if undo {
            self.hits.button(shell, paint, Button::icon("undo"), Slip::Undo, [w - 10.0 - TOOL, 6.0, TOOL, TOOL], true);
        }
        rule(paint, theme, 0.0, HEAD, w, false);

        let font = Font::mono(LETTERS);
        let small = Font::mono(13.0);
        let area = [6.0, HEAD + 6.0, w - 12.0, h - HEAD - 12.0];
        if memos.list.is_empty() {
            paint.centered("No notes", font, area, theme.text_dim);
        }
        self.more = memos.list.len() as f32 * ROW - area[3];
        self.scroll = self.scroll.clamp(0.0, self.more.max(0.0));
        let at = self.hits.pointer.at.filter(|p| inside(area, *p));
        let bottom = area[1] + area[3];
        paint.with_clip(area, |paint| {
            for (index, memo) in memos.list.iter().enumerate() {
                let y = area[1] + index as f32 * ROW - self.scroll.round();
                let row = [area[0], y, area[2], ROW - 2.0];
                let seen = y.max(area[1]);
                let tall = (y + row[3]).min(bottom) - seen;
                if tall <= 0.0 {
                    continue;
                }
                let open = memos.open == Some(index);
                if open || at.is_some_and(|p| inside(row, p)) {
                    paint.rect(row, theme.hover(), RADIUS);
                }
                if open {
                    paint.rect([row[0], y + 8.0, 3.0, row[3] - 16.0], theme.accent, 1.0);
                }
                let icons = row[0] + row[2] - 2.0 * TOOL - 2.0;
                let [title, more] = heads(&memo.text);
                let copied = self.copied.is_some_and(|(i, _)| i == index);
                let told = if copied { "Copied".to_owned() } else { date(memo.at) };
                let more = if memo.sealed.is_some() { "Secret".to_owned() } else if memo.twin { "Another version".to_owned() } else { more };
                let below = if more.is_empty() || copied { told } else { format!("{told}  {more}") };
                paint.with_clip([SIDE, seen, icons - SIDE - 6.0, tall], |paint| {
                    let title = if title.is_empty() { "Empty" } else { &title };
                    paint.label(title, font, SIDE, y + 9.0, theme.text);
                    paint.label(&below, small, SIDE, y + 34.0, if copied { theme.accent } else { theme.dull() });
                });
                let first = match (&memo.sealed, &memos.key) {
                    (None, _) => ("content_copy", Slip::Copy(index)),
                    (Some(_), None) => ("lock", Slip::Open(index)),
                    (Some(_), Some(_)) => ("lock_open", Slip::Open(index)),
                };
                for (i, (icon, hit)) in [first, ("close", Slip::Remove(index))].into_iter().enumerate() {
                    let rect = [icons + i as f32 * TOOL, y, TOOL, row[3]];
                    let lit = at.is_some_and(|p| inside(rect, p));
                    let tone = if i == 0 { theme.accent } else { theme.error };
                    paint.centered(icon, Font::icons(18.0), rect, if lit { tone } else { theme.text_dim });
                    // What the edge hides is not to be hit.
                    self.hits.rects.push((hit, [rect[0], seen, TOOL, tall]));
                }
                self.hits.rects.push((Slip::Open(index), [row[0], seen, row[2], tall]));
            }
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tool {
    Undo,
    Redo,
    All,
    Copy,
    Paste,
    /// Makes the note secret, or locks it.
    Lock,
    /// Shows what the dots hide.
    Eye,
    /// The password is written, and the keys are wanted for it.
    Submit,
    Keys,
}

const TOOLS: [(&str, Tool); 7] = [
    ("visibility", Tool::Eye),
    ("lock", Tool::Lock),
    ("undo", Tool::Undo), ("redo", Tool::Redo), ("select_all", Tool::All), ("content_copy", Tool::Copy), ("content_paste", Tool::Paste),
];

/// The page: the words of the note that is open.
#[derive(Default)]
pub struct Paper {
    editor: Editor,
    turn: Option<u64>,
    /// A tablet has to be asked for its keyboard first.
    focused: bool,
    hits: Hits<Tool>,
    area: [f32; 4],
    copied: Option<Instant>,
    saves: Option<Instant>,
    /// When the secret notes are locked by themselves.
    rests: Option<Instant>,
    /// The open note is secret, a password is needed for the page, and it is a new one.
    secret: bool,
    shut: bool,
    fresh: bool,
    /// The dots are lifted.
    bare: bool,
    gate: Option<Gate>,
    password: Secret,
    /// A new password has to be written twice.
    first: Option<Secret>,
    /// What is wrong with the new one.
    trouble: &'static str,
}

impl Drop for Paper {
    fn drop(&mut self) {
        self.editor.wipe();
    }
}

impl Paper {
    fn keep(&self, shell: &Shell) {
        shell.memos.borrow_mut().write(self.editor.text(), now());
    }

    fn act(&mut self, shell: &Shell, act: Act) {
        match act {
            Act::Changed => self.keep(shell),
            Act::Copy | Act::Cut => {
                let line = self.editor.line();
                let picked = self.editor.picked().or((self.secret && act == Act::Copy && !line.is_empty()).then_some(line));
                if let Some(picked) = picked {
                    self.copy(picked);
                    self.copied = Some(Instant::now());
                    if act == Act::Cut {
                        self.editor.put("");
                        self.keep(shell);
                    }
                }
            }
            Act::Paste => paste(shell),
            Act::Nothing | Act::Moved => {}
        }
    }

    fn run(&mut self, shell: &Shell, tool: Tool) {
        match tool {
            Tool::Undo | Tool::Redo => {
                if self.editor.undo(tool == Tool::Undo) {
                    self.keep(shell);
                }
            }
            Tool::All => self.editor.select_all(),
            Tool::Copy if self.secret => self.act(shell, Act::Copy),
            // Without a selection it is the whole note.
            Tool::Copy => {
                self.copy(self.editor.picked().unwrap_or(self.editor.text()));
                self.copied = Some(Instant::now());
            }
            Tool::Paste => paste(shell),
            Tool::Eye => self.bare = !self.bare,
            Tool::Lock => {
                let mut memos = shell.memos.borrow_mut();
                if memos.wish {
                    memos.wish = false;
                } else if memos.secret() {
                    memos.lock();
                } else if memos.key.is_some() {
                    memos.hide(now());
                    memos.save();
                } else {
                    memos.wish = true;
                    memos.trouble = "";
                    drop(memos);
                    self.ask_keys(shell);
                }
            }
            Tool::Submit => self.submit(shell),
            Tool::Keys => self.ask_keys(shell),
        }
    }

    fn copy(&self, words: &str) {
        if self.secret {
            crate::settings::copy_secret(words);
        } else {
            crate::settings::copy(words);
        }
    }

    fn ask_keys(&mut self, shell: &Shell) {
        self.focused = true;
        if shell.tablet() {
            shell.ask(Request::Keyboard { keyboard: Visibility::Show });
        }
    }

    /// The password is written.
    fn submit(&mut self, shell: &Shell) {
        if self.password.is_empty() || shell.memos.borrow().checking {
            return;
        }
        let password = std::mem::take(&mut self.password);
        self.trouble = "";
        if !self.fresh {
            shell.memos.borrow_mut().unlock(shell, password);
            return;
        }
        match self.first.take() {
            None if password.len() < FEWEST => self.trouble = "At least 12 letters",
            None => self.first = Some(password),
            Some(first) if first.as_str() == password.as_str() => shell.memos.borrow_mut().unlock(shell, password),
            Some(_) => self.trouble = "Not the same, once more",
        }
    }

    /// A key while the page is shut.
    fn password_key(&mut self, shell: &Shell, key: &Key) -> bool {
        match key.sym {
            Keysym::Tab | Keysym::ISO_Left_Tab | Keysym::Escape => return false,
            Keysym::Return | Keysym::KP_Enter => self.submit(shell),
            Keysym::BackSpace if key.ctrl => self.password.clear(),
            Keysym::BackSpace => self.password.pop(),
            _ if key.ctrl || key.alt => return false,
            _ => {
                let Some(text) = key.text.as_deref().filter(|t| !t.is_empty() && !t.chars().any(char::is_control)) else {
                    return false;
                };
                let mut memos = shell.memos.borrow_mut();
                if !memos.checking {
                    self.password.push_str(text);
                    self.trouble = "";
                    memos.trouble = "";
                }
            }
        }
        true
    }

    /// The place of the password instead of the page.
    fn draw_gate(&mut self, shell: &Shell, paint: &mut Paint, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        let memos = shell.memos.borrow();
        let wide = WIDE.min(w - 2.0 * SIDE);
        let rect = [((w - wide) / 2.0).round(), (HEAD + (h - HEAD - TALL) / 2.0).round(), wide, TALL];
        let above = if self.fresh { "A master password for secret notes" } else { "Secret notes are locked" };
        let font = Font::mono(LETTERS);
        let size = paint.measure(above, font);
        paint.label(above, font, ((w - size[0]) / 2.0).round(), rect[1] - size[1] - 16.0, theme.text);
        paint.outline(rect, [0.0; 4], theme.edge(), 1.0, RADIUS);
        let trouble = if self.trouble.is_empty() { memos.trouble } else { self.trouble };
        let hint = match trouble {
            "" if self.first.is_some() => "Once more",
            "" => "Password",
            trouble => trouble,
        };
        let face = Face { wrong: !trouble.is_empty(), hint, echo: None, keys: false, enabled: true };
        if let Some(gate) = &self.gate {
            for (touch, place) in gate.draw(shell, paint, rect, &face, self.hits.pointer.at) {
                let tool = match touch {
                    Touch::Submit => Tool::Submit,
                    Touch::Keys => Tool::Keys,
                };
                self.hits.rects.push((tool, place));
            }
        }
        if self.fresh {
            let small = Font::mono(13.0);
            for (i, line) in ["Four or five random words are good.", "Nobody can restore it: without it the notes are lost."].into_iter().enumerate() {
                let size = paint.measure(line, small);
                paint.label(line, small, ((w - size[0]) / 2.0).round(), rect[1] + TALL + 16.0 + i as f32 * (size[1] + 4.0), theme.dull());
            }
        }
        self.area = rect;
    }

    fn local(&self, p: [f32; 2]) -> [f32; 2] {
        [p[0] - self.area[0], p[1] - self.area[1]]
    }
}

impl Part for Paper {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        let mut memos = shell.memos.borrow_mut();
        memos.seen = true;
        memos.tire();
        if self.turn != Some(memos.turn) {
            self.turn = Some(memos.turn);
            if memos.theirs == self.turn && !memos.secret() {
                self.editor.renew(memos.written());
            } else {
                self.editor.load(memos.written());
            }
            self.bare = false;
        }
        self.secret = memos.secret();
        self.shut = memos.shut();
        self.fresh = memos.fresh();
        self.editor.veiled = self.secret && !self.bare;
        self.rests = memos.used.map(|at| at + RESTS);
        if let Some(mut words) = memos.pasted.take() {
            if !self.shut {
                self.editor.put(&words);
                memos.write(self.editor.text(), now());
            }
            words.zeroize();
        }
        if !self.shut {
            self.password.clear();
            self.first = None;
            self.trouble = "";
        }
        let gate = self.gate.get_or_insert_with(Gate::new);
        gate.feed(self.password.len(), memos.checking);
        let busy = gate.update(dt) && self.shut;
        if memos.changed.is_some_and(|at| at.elapsed() >= SAVES) {
            memos.save();
        }
        self.saves = memos.changed.map(|at| at + SAVES);
        if self.copied.is_some_and(|at| at.elapsed() >= TELLS) {
            self.copied = None;
        }
        busy
    }

    fn deadline(&self) -> Option<Instant> {
        let told = self.copied.map(|at| at + TELLS);
        self.editor.deadline(self.focused).into_iter().chain(told).chain(self.saves).chain(self.rests).min()
    }

    fn busy(&self) -> bool {
        !self.shut && self.editor.selecting() && self.focused
    }

    fn scrolls(&self) -> bool {
        !self.shut && self.editor.scrolls()
    }

    fn typing(&self) -> bool {
        self.focused
    }

    fn sight(&self) -> Option<[f32; 2]> {
        if self.shut {
            return Some([self.area[1], self.area[1] + self.area[3]]);
        }
        Some(self.editor.sight().map(|y| y + self.area[1]))
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        if let Some(tool) = self.hits.feed(input) {
            self.run(shell, tool);
        }
        shell.memos.borrow_mut().touch();
        if self.shut {
            if input == Input::Release(LEFT) && self.hits.pointer.at.is_some_and(|p| inside(self.area, p)) {
                self.ask_keys(shell);
            }
            return true;
        }
        match input {
            Input::Press(LEFT) => {
                if let Some(p) = self.hits.pointer.at.filter(|p| p[1] > HEAD) {
                    self.editor.press(self.local(p));
                }
            }
            Input::Move(p) => self.editor.drag(self.local(p)),
            Input::Release(LEFT) => {
                if self.editor.selecting() && shell.tablet() {
                    self.focused = true;
                    shell.ask(Request::Keyboard { keyboard: Visibility::Show });
                }
                self.editor.release();
            }
            Input::Leave => self.editor.release(),
            Input::Scroll { dy, fingers } => self.editor.scroll(scrolled(dy, fingers, 40.0)),
            _ => {}
        }
        true
    }

    fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        if shell.tablet() && !self.focused {
            return false;
        }
        shell.memos.borrow_mut().touch();
        if self.shut {
            return self.password_key(shell, key);
        }
        if shortcut(key, 'n') {
            shell.memos.borrow_mut().show(None);
            return true;
        }
        // On an empty page the arrows turn the themes, and Tab does it always.
        let turns = matches!(key.sym, Keysym::Left | Keysym::Right) && self.editor.text().is_empty();
        if turns || matches!(key.sym, Keysym::Tab | Keysym::ISO_Left_Tab) {
            return false;
        }
        let act = self.editor.key(key);
        self.act(shell, act);
        act != Act::Nothing
    }

    fn close(&mut self, shell: &Shell) {
        self.focused = false;
        self.password.clear();
        self.first = None;
        let mut memos = shell.memos.borrow_mut();
        memos.waits = false;
        memos.pasted = None;
        memos.tidy();
        if memos.changed.is_some() {
            memos.save();
        }
        if memos.secret() || memos.shut() {
            self.editor.wipe();
            self.turn = None;
        }
        memos.seen = false;
        // With the key they stay open for a while, see `RESTS`.
        if memos.key.is_none() {
            memos.leave();
        }
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        let font = Font::mono(LETTERS);
        self.focused |= !shell.tablet();
        self.hits.rects.clear();
        let told = if self.copied.is_some() {
            if self.secret { "Copied for 30 s" } else { "Copied" }.to_owned()
        } else {
            let memos = shell.memos.borrow();
            memos.current().map_or_else(|| "New note".to_owned(), |m| date(m.at))
        };
        let tall = paint.measure(&told, font)[1];
        paint.label(&told, font, SIDE, (HEAD - tall) / 2.0, if self.copied.is_some() { theme.accent } else { theme.dull() });
        let (wish, checking) = {
            let memos = shell.memos.borrow();
            (memos.wish, memos.checking)
        };
        let first = w - 10.0 - TOOLS.len() as f32 * (TOOL + 6.0) + 6.0;
        let written = !self.editor.text().is_empty();
        for (i, (icon, tool)) in TOOLS.into_iter().enumerate() {
            // Only a secret note has something to uncover.
            if tool == Tool::Eye && (!self.secret || self.shut) {
                continue;
            }
            let enabled = match tool {
                Tool::Lock => !checking && (wish || !self.shut),
                _ if self.shut => false,
                Tool::Eye | Tool::Submit | Tool::Keys => true,
                Tool::Undo => self.editor.can_undo(),
                Tool::Redo => self.editor.can_redo(),
                Tool::All | Tool::Copy => written,
                Tool::Paste => true,
            };
            let rect = [first + i as f32 * (TOOL + 6.0), 6.0, TOOL, TOOL];
            let mut button = Button::icon(icon);
            button.active = tool == Tool::Eye && self.bare || tool == Tool::Lock && (self.secret || wish);
            self.hits.button(shell, paint, button, tool, rect, enabled);
        }
        rule(paint, theme, 0.0, HEAD, w, false);
        if self.shut {
            self.draw_gate(shell, paint, size);
            return;
        }
        let foot = if self.secret { FOOT } else { 0.0 };
        self.area = [SIDE, HEAD + 12.0, w - 2.0 * SIDE, h - HEAD - 24.0 - foot];
        if self.secret {
            paint.label("The first line is seen in the list, the rest only here", Font::mono(13.0), SIDE, h - FOOT - 2.0, theme.dull());
        }
        if !written {
            paint.label("Write a note", font, SIDE + 6.0, self.area[1], theme.dull());
        }
        self.editor.draw(paint, theme, self.area, font, self.focused);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(texts: &[&str]) -> Memos {
        Memos { list: texts.iter().map(|t| Memo { text: (*t).to_owned(), at: 1, ..Memo::default() }).collect(), ..Memos::default() }
    }

    fn texts(memos: &Memos) -> Vec<&str> {
        memos.list.iter().map(|m| m.text.as_str()).collect()
    }

    #[test]
    fn a_note_that_was_thrown_away_comes_back_to_its_place() {
        let mut memos = notes(&["three", "two", "one"]);
        memos.show(Some(2));
        memos.remove(1);
        assert_eq!((texts(&memos), memos.written()), (vec!["three", "one"], "one"));
        memos.bring_back();
        memos.bring_back();
        assert_eq!((texts(&memos), memos.written()), (vec!["three", "two", "one"], "two"));
        memos.remove(1);
        assert_eq!(memos.written(), "");
    }

    /// A computer with these notes, as it is after some time.
    fn computer(me: &str, texts: &[&str]) -> Memos {
        let mut memos = Memos { me: me.into(), ..notes(texts) };
        for index in 0..memos.list.len() {
            memos.stamp(index, 1);
        }
        memos
    }

    /// Everything goes to and fro until nobody has news. The disk is left out of it.
    fn talk(a: &mut Memos, b: &mut Memos) {
        b.receive(a.all());
        a.receive(b.all());
        b.receive(a.all());
        a.receive(b.all());
    }

    #[test]
    fn notes_are_the_same_on_two_computers() {
        let (mut a, mut b) = (computer("a", &["one"]), computer("b", &["two"]));
        talk(&mut a, &mut b);
        assert_eq!((texts(&a).len(), a.all().len()), (2, 2));
        assert_eq!({ let mut t = texts(&a); t.sort(); t }, { let mut t = texts(&b); t.sort(); t });

        // An open one follows, and the place of the open one is kept.
        let index = b.list.iter().position(|m| m.text == "one").unwrap();
        b.show(Some(index));
        a.show(a.list.iter().position(|m| m.text == "one"));
        a.write("one more", 5);
        a.write("one more", 6);
        talk(&mut a, &mut b);
        assert_eq!((b.written(), b.theirs == Some(b.turn)), ("one more", true));
        a.show(None);
        a.write("newest", now() + 5);
        talk(&mut a, &mut b);
        assert_eq!((b.written(), texts(&b)[0]), ("one more", "newest"));

        // Thrown away on one, and brought back on the other one's side of it.
        a.remove(0);
        talk(&mut a, &mut b);
        assert_eq!((texts(&b).len(), b.written()), (2, "one more"));
        a.bring_back();
        talk(&mut a, &mut b);
        assert_eq!((texts(&a).len(), texts(&b).len()), (3, 3));
    }

    #[test]
    fn who_brings_no_notes_hears_all() {
        let mut memos = computer("a", &["one", "two"]);
        memos.save();
        assert_eq!((memos.news().len(), memos.news().len()), (2, 0));
        memos.receive(Vec::new());
        assert_eq!((memos.news().len(), memos.news().len()), (2, 0));
    }

    #[test]
    fn both_versions_stay_when_two_have_written() {
        let mut a = computer("a", &["base"]);
        let mut b = computer("b", &[]);
        talk(&mut a, &mut b);
        a.show(Some(0));
        b.show(Some(0));
        a.write("here", 5);
        b.write("there", 6);
        talk(&mut a, &mut b);
        assert_eq!(a.all().len(), 2);
        let sorted = |m: &Memos| {
            let mut all = m.all();
            all.sort_by(|a, b| a.id.cmp(&b.id));
            all
        };
        assert_eq!(sorted(&a), sorted(&b));
        assert_eq!(a.list.iter().filter(|m| m.twin).count(), 1);
    }

    #[test]
    fn a_secret_note_is_told_to_nobody() {
        let mut a = Memos { me: "a".into(), ..unlocked(&["bank\nhunter2", "old"]) };
        a.stamp(0, 1);
        a.stamp(1, 1);
        let mut b = computer("b", &[]);
        talk(&mut a, &mut b);
        assert_eq!(texts(&b).len(), 2);
        a.show(Some(0));
        a.hide(2);
        a.write("bank\nhunter3", 3);
        let told = serde_json::to_string(&a.all()).unwrap();
        assert!(!told.contains("hunter") && !told.contains("bank"), "{told}");
        // It goes from the other one, and stays here.
        talk(&mut a, &mut b);
        assert_eq!((texts(&b), texts(&a)), (vec!["old"], vec!["bank", "old"]));
        assert_eq!(a.written(), "bank\nhunter3");
        // Thrown away and back it is still nobody's.
        a.remove(0);
        a.bring_back();
        talk(&mut a, &mut b);
        assert_eq!((texts(&b), texts(&a).len()), (vec!["old"], 2));
    }

    #[test]
    fn the_first_words_begin_a_note_and_an_empty_one_goes() {
        let mut memos = notes(&["old"]);
        memos.write("", 2);
        assert_eq!(texts(&memos), ["old"]);
        memos.write("n", 2);
        memos.write("new", 2);
        assert_eq!(texts(&memos), ["new", "old"]);
        memos.write(" ", 2);
        memos.show(Some(1));
        assert_eq!((texts(&memos), memos.written()), (vec!["old"], "old"));
        memos.write("older", 2);
        memos.show(None);
        assert_eq!((texts(&memos), memos.written()), (vec!["older"], ""));
    }

    /// Notes with a key, as after the password.
    fn unlocked(texts: &[&str]) -> Memos {
        let (vault, key) = Vault::new("a long password").unwrap();
        Memos { vault: Some(vault), key: Some(key), used: Some(Instant::now()), ..notes(texts) }
    }

    #[test]
    fn a_secret_note_is_not_on_the_disk() {
        let mut memos = unlocked(&["bank\nhunter2", "old"]);
        memos.show(Some(0));
        memos.hide(2);
        assert_eq!((texts(&memos), memos.written()), (vec!["bank", "old"], "bank\nhunter2"));
        memos.write("bank\nhunter3", 2);
        let disk = serde_json::to_string(&memos).unwrap();
        assert!(!disk.contains("hunter") && disk.contains("bank"));

        let mut memos: Memos = serde_json::from_str(&disk).unwrap();
        memos.show(Some(0));
        assert!(memos.shut() && !memos.fresh());
        assert_eq!(memos.written(), "");
        // What is typed at a locked note does not touch it.
        memos.write("lost", 3);
        let key = memos.vault.as_ref().unwrap().unlock("a long password").unwrap();
        memos.checking = true;
        memos.unlocked(Unlocked { count: 0, result: Ok(key.map(|key| (None, key))) });
        assert_eq!((memos.shut(), memos.written()), (false, "bank\nhunter3"));
    }

    #[test]
    fn the_only_line_does_not_become_the_name() {
        let mut memos = unlocked(&["hunter2"]);
        memos.show(Some(0));
        memos.hide(2);
        assert_eq!((texts(&memos), memos.written()), (vec![NAME], "Secret note\nhunter2"));
        memos.write("\nhunter2", 2);
        assert_eq!(texts(&memos), [NAME]);
        memos.show(None);
        memos.hide(2);
        assert_eq!((memos.list.len(), memos.written()), (2, "Secret note\n"));
    }

    #[test]
    fn a_locked_vault_forgets() {
        let mut memos = unlocked(&["bank\nhunter2"]);
        memos.show(Some(0));
        memos.hide(2);
        memos.lock();
        assert!(memos.shut() && memos.key.is_none() && memos.bare.is_none() && memos.forgets());
        // An answer that comes after that is not wanted.
        let (_, key) = Vault::new("a long password").unwrap();
        memos.unlocked(Unlocked { count: memos.checks, result: Ok(Some((None, key))) });
        assert!(memos.key.is_none());
        memos.leave();
        assert_eq!((memos.open, memos.shut()), (None, false));
        // Thrown away, it still belongs to its vault.
        memos.remove(0);
        assert!(!memos.fresh());
        memos.bring_back();
        assert!(memos.shut());
    }

    #[test]
    fn it_is_locked_when_nobody_is_there() {
        let mut memos = unlocked(&["a"]);
        memos.tire();
        assert!(memos.key.is_some());
        memos.show(Some(0));
        memos.hide(2);
        memos.seen = true;
        memos.used = Instant::now().checked_sub(RESTS);
        memos.tire();
        assert!(memos.key.is_none() && memos.shut());

        // Behind a closed dashboard the note is closed too.
        let mut memos = unlocked(&["a"]);
        memos.show(Some(0));
        memos.hide(2);
        memos.used = Instant::now().checked_sub(RESTS);
        memos.tire();
        assert_eq!((memos.key.is_none(), memos.open), (true, None));
    }

    #[test]
    fn the_clipboard_is_late() {
        let mut memos = Memos { waits: true, ..Memos::default() };
        memos.arrived("a".into());
        assert_eq!(memos.pasted.take().as_deref(), Some("a"));
        memos.arrived("b".into());
        assert_eq!(memos.pasted, None);
    }
}
