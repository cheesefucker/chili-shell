//! Plans out of a picture: a poster, a ticket, a chat. A model that sees pictures reads them, on this
//! computer or on a paired one that has it, and what it finds goes into the calendar at once.

use std::{io::Cursor, path::Path, process::Command, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use chili_ipc::{
    Request, Source,
    link::{Found, LinkAsk},
};
use chili_services::config::Calendar;
use image::{DynamicImage, ImageDecoder, ImageReader, codecs::jpeg::JpegEncoder, imageops::FilterType, metadata::Orientation};
use jiff::civil::Date;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    phrase,
    plans::{Kind, Plan, Repeat, is_page},
    time, web,
};
use crate::{
    parts::{agenda::today, memo::new_number},
    shell::{Message, Shell},
};

/// The longest side of what the model sees.
const SIDE: u32 = 1800;
/// The largest file, and the most letters of a picture from another device.
const LARGEST: u64 = 60 * 1024 * 1024;
const LETTERS: usize = 16 * 1024 * 1024;
/// A model may have to be loaded first.
const PATIENCE: &str = "300";
/// Another computer has this time, with what waits there before it.
const LATE: Duration = Duration::from_secs(330);
const MOST: usize = 12;
const NOTES: usize = 4000;

/// Why nothing was read.
#[derive(Debug, Clone, PartialEq)]
pub enum Trouble {
    /// There is no model here that sees pictures.
    Blind,
    Other(String),
}

pub enum Told {
    /// The picture in letters, or nothing if the hand has changed its mind.
    Taken(Result<Option<String>, String>),
    /// What was read, and which device has asked for it, with its number.
    Read { of: Option<(String, String)>, data: String, plans: Result<Vec<Plan>, Trouble> },
    /// Another computer had time enough for this one.
    Late(String),
}

/// A picture that another computer reads.
struct Wait {
    number: String,
    data: String,
    /// Those that were asked, the last one now.
    asked: Vec<String>,
}

#[derive(Default)]
pub struct Vision {
    /// A picture of this computer is taken or read now.
    own: bool,
    /// So is one of another device.
    others: bool,
    waits: Option<Wait>,
}

impl Vision {
    pub fn busy(&self) -> bool {
        self.own || self.waits.is_some()
    }
}

/// Takes a picture and reads it. The answer comes as messages.
pub fn take(shell: &Shell, from: Source) {
    if shell.vision.borrow().busy() {
        shell.briefs.borrow_mut().plan(shell, "One picture after the other", "The last one is still read", true);
        return;
    }
    shell.vision.borrow_mut().own = true;
    if matches!(from, Source::Region | Source::Choose) {
        shell.panels.borrow_mut().close();
    }
    let post = shell.post();
    let runtime = shell.runtime.clone();
    std::thread::spawn(move || {
        let bytes = match from {
            Source::Clipboard => pasted().map(Some),
            Source::Region => region(),
            Source::File(path) => file(Path::new(&path)).map(Some),
            Source::Choose => runtime
                .block_on(chili_services::link::pick("A picture with an event", false))
                .and_then(|path| path.map(|path| file(&path)).transpose()),
        };
        let letters = bytes.and_then(|bytes| bytes.map(|bytes| small(&bytes)).transpose());
        post(Message::Vision(Told::Taken(letters.map_err(|error| format!("{error:#}")))));
    });
}

fn file(path: &Path) -> Result<Vec<u8>> {
    let size = std::fs::metadata(path).with_context(|| path.display().to_string())?.len();
    ensure!(size <= LARGEST, "the file is too large");
    Ok(std::fs::read(path)?)
}

/// The picture of the clipboard, or the file that was copied.
fn pasted() -> Result<Vec<u8>> {
    let paste = |args: &[&str]| -> Result<Vec<u8>> {
        let done = Command::new("wl-paste").args(args).output().context("wl-paste is not installed")?;
        ensure!(done.status.success(), "there is no picture in the clipboard");
        Ok(done.stdout)
    };
    let types = String::from_utf8_lossy(&paste(&["--list-types"])?).into_owned();
    if let Some(kind) = ["image/png", "image/jpeg", "image/webp"].into_iter().find(|kind| types.lines().any(|t| t == *kind)) {
        return paste(&["--no-newline", "--type", kind]);
    }
    if types.lines().any(|t| t == "text/uri-list") {
        let list = String::from_utf8_lossy(&paste(&["--no-newline", "--type", "text/uri-list"])?).into_owned();
        if let Some(path) = list.lines().find_map(|line| line.trim().strip_prefix("file://")) {
            return file(&chili_services::link::decode(path));
        }
    }
    bail!("there is no picture in the clipboard")
}

/// A part of the screen, once the panels have left. Nothing if none was chosen.
fn region() -> Result<Option<Vec<u8>>> {
    std::thread::sleep(Duration::from_millis(220));
    let area = Command::new("slurp").output().context("slurp is not installed")?;
    if !area.status.success() {
        return Ok(None);
    }
    let area = String::from_utf8_lossy(&area.stdout).trim().to_owned();
    let shot = Command::new("grim").args(["-g", &area, "-"]).output().context("grim is not installed")?;
    ensure!(shot.status.success(), "{}", String::from_utf8_lossy(&shot.stderr).trim());
    Ok(Some(shot.stdout))
}

/// The picture upright and not larger than the model can use, in letters.
fn small(bytes: &[u8]) -> Result<String> {
    let mut decoder = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?.into_decoder().context("this is not a picture that can be read")?;
    let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).context("the picture is broken")?;
    image.apply_orientation(turn);
    if image.width().max(image.height()) > SIDE {
        image = image.resize(SIDE, SIDE, FilterType::Triangle);
    }
    // What is clear is white, as on paper.
    let clear = image.to_rgba8();
    let mut plain = image::RgbImage::new(clear.width(), clear.height());
    for (to, from) in plain.pixels_mut().zip(clear.pixels()) {
        let [r, g, b, a] = from.0.map(u32::from);
        to.0 = [r, g, b].map(|c| ((c * a + 255 * (255 - a)) / 255) as u8);
    }
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 90).encode_image(&plain)?;
    Ok(STANDARD.encode(jpeg))
}

/// Reads a picture away from the screen.
fn read(shell: &Shell, of: Option<(String, String)>, data: String) {
    let (config, post) = (shell.config.calendar.clone(), shell.post());
    std::thread::spawn(move || {
        let plans = ask(&config, &data);
        if let Err(Trouble::Other(trouble)) = &plans {
            log::warn!("the picture was not read: {trouble}");
        }
        post(Message::Vision(Told::Read { of, data, plans }));
    });
}

fn ask(config: &Calendar, data: &str) -> Result<Vec<Plan>, Trouble> {
    let server = config.reader.trim().trim_end_matches('/').trim_end_matches("/v1");
    if server.is_empty() {
        return Err(Trouble::Blind);
    }
    let Ok(models) = web::near(&["--max-time", "10", &format!("{server}/v1/models")], b"") else { return Err(Trouble::Blind) };
    let models: Value = serde_json::from_slice(&models).map_err(|_| Trouble::Blind)?;
    let model = match config.model.trim() {
        "" => seeing(&models).ok_or(Trouble::Blind)?,
        model => model.to_owned(),
    };
    let body = question(&model, config.language.trim(), data, today()).to_string();
    let answer = web::near(&["--max-time", PATIENCE, &format!("{server}/v1/chat/completions")], body.as_bytes()).map_err(|error| Trouble::Other(format!("{error:#}")))?;
    answered(&answer, today()).map_err(|error| Trouble::Other(format!("{error:#}")))
}

/// The first model that takes pictures.
fn seeing(models: &Value) -> Option<String> {
    let sees = |model: &&Value| model["architecture"]["input_modalities"].as_array().is_some_and(|all| all.iter().any(|m| m == "image"));
    models["data"].as_array()?.iter().find(sees)?["id"].as_str().map(str::to_owned)
}

fn question(model: &str, language: &str, data: &str, today: Date) -> Value {
    let text = json!({ "type": "string" });
    let one = json!({
        "type": "object",
        "properties": {
            "kind": { "type": "string", "enum": ["event", "birthday", "todo"] },
            "title": text, "day": text, "dated": { "type": "boolean" }, "time": text, "end": text,
            "days": { "type": "integer" },
            "repeat": { "type": "string", "enum": ["never", "daily", "weekly", "monthly", "yearly"] },
            "venue": text, "address": text,
            "link": text,
            "notes": { "type": "array", "maxItems": 12, "items": { "type": "object", "properties": { "name": text, "text": text }, "required": ["name", "text"] } },
        },
        "required": ["kind", "title", "day", "dated", "time", "end", "days", "repeat", "venue", "address", "link", "notes"],
    });
    let schema = json!({ "type": "object", "properties": { "events": { "type": "array", "items": one, "maxItems": MOST } }, "required": ["events"] });
    let tongue = if language.is_empty() {
        "Keep the language of the picture.".to_owned()
    } else {
        format!("Write title and notes in this language: {language}. Translate them if the picture is in another one, with everyday words instead of terms, but leave names of people, codes and numbers as they are. The labels are in that language as well. Do not translate venue and address.")
    };
    let words = format!(
        "Today is {}, {today}. Find every event, appointment, ticket or thing to do in this picture. {tongue} day is YYYY-MM-DD, time and end are HH:MM; an empty string for what is not there. time is when this person has to be there: if there is both a range of hours in which a doctor or an office receives and an own, exact or estimated time, take the own time, and the range belongs in notes and not in end. In all other cases end is when it is over, such as the arrival of a flight. title is short and in plain words, as a person would write it into an own calendar: what it is, without the names that have a field of their own. Without a year take the next such day from today on. dated is true only if the year itself is written in the picture. days is how many days it lasts. venue is only the name of the building or the organisation where it is, as it is written there; of a journey it is the airport or the station where it begins. A person is neither venue nor address. address is only its street and house, then the city, with commas, in the basic form of the words; empty if there is none. notes are what else is useful, one fact in each, the most important first: name is a label of one or two words, such as Doctor, Room, Number, Gate or Doors open, and text is only the fact, short and without the label. If the picture names a doctor, a teacher or another person whom it is with, the first note is always that full name, with a label such as Doctor. An advice or a request has an empty name and is a whole sentence. Leave out what the other fields already say, and what is of no use to the visitor, such as buttons and states of the app. If there is nothing, return no events.",
        time::WEEKDAYS[today.weekday().to_monday_zero_offset() as usize],
    );
    json!({
        "model": model,
        "temperature": 0,
        "max_tokens": 4000,
        "chat_template_kwargs": { "enable_thinking": false },
        "response_format": { "type": "json_schema", "json_schema": { "name": "events", "schema": schema } },
        "messages": [{ "role": "user", "content": [
            { "type": "text", "text": words },
            { "type": "image_url", "image_url": { "url": format!("data:image/jpeg;base64,{data}") } },
        ] }],
    })
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct One {
    kind: String,
    title: String,
    day: String,
    /// The year is written there, and not guessed.
    dated: bool,
    time: String,
    end: String,
    days: i32,
    repeat: String,
    venue: String,
    address: String,
    link: String,
    notes: Vec<Fact>,
}

/// A line of the notes: `Room: 12`, or a sentence without a name.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Fact {
    name: String,
    text: String,
}

#[derive(Deserialize)]
struct All {
    events: Vec<One>,
}

fn answered(answer: &[u8], today: Date) -> Result<Vec<Plan>> {
    let answer: Value = serde_json::from_slice(answer).context("the model gave no answer")?;
    if let Some(trouble) = answer["error"]["message"].as_str() {
        bail!("{trouble}");
    }
    let text = answer["choices"][0]["message"]["content"].as_str().context("the model gave no answer")?;
    let all: All = serde_json::from_str(text).context("the model did not say it in order")?;
    Ok(all.events.into_iter().take(MOST).filter_map(|one| one.plan(today)).collect())
}

/// One line of words, not too long.
fn line(text: &str, most: usize) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(most).collect()
}

fn minute(text: &str) -> Option<i32> {
    let (hour, minute) = text.trim().split_once(':')?;
    let (hour, minute): (i32, i32) = (hour.parse().ok()?, minute.get(..2)?.parse().ok()?);
    ((0..24).contains(&hour) && (0..60).contains(&minute)).then_some(hour * 60 + minute)
}

/// The same day in the first year in which it is not over yet.
fn ahead(day: Date, last: i64, today: Date) -> Date {
    let over = |day: Date| day.checked_add(jiff::Span::new().days(last)).is_ok_and(|end| end < today);
    if !over(day) {
        return day;
    }
    (today.year() - 1..=today.year() + 8).filter_map(|year| Date::new(year, day.month(), day.day()).ok()).find(|day| !over(*day)).unwrap_or(day)
}

impl One {
    /// Every fact has a line of its own.
    fn notes(&self) -> String {
        let told = |fact: &Fact| {
            let [name, text] = [line(&fact.name, 60), line(&fact.text, 1000)];
            let name = name.trim_end_matches(':').trim_end();
            (!text.is_empty()).then(|| if name.is_empty() { text.clone() } else { format!("{name}: {text}") })
        };
        self.notes.iter().filter_map(told).collect::<Vec<_>>().join("\n")
    }

    /// The house first, so that the map can be asked for it alone.
    fn place(&self) -> String {
        let [venue, address] = [line(&self.venue, 150), line(&self.address, 150)];
        if venue.is_empty() || address.to_lowercase().contains(&venue.to_lowercase()) {
            return address;
        }
        if address.is_empty() { venue } else { format!("{venue}, {address}") }
    }

    /// What a model says is only a guess, so every word is looked at.
    fn plan(self, today: Date) -> Option<Plan> {
        let title = line(&self.title, 200);
        if title.is_empty() {
            return None;
        }
        let day = self.day.trim().parse::<Date>().ok();
        // Without a day it waits among the things to do.
        let kind = match self.kind.as_str() {
            "birthday" if day.is_some() => Kind::Birthday,
            "event" if day.is_some() => Kind::Event,
            _ => Kind::Todo,
        };
        let mut plan = Plan { kind, title, day, place: self.place(), ..Plan::default() };
        // A year that nobody wrote is not one that has passed.
        if kind != Kind::Birthday && !self.dated {
            let last = i64::from(self.days.clamp(1, 60)) - 1;
            plan.day = day.map(|day| ahead(day, last, today));
        }
        let mut notes = self.notes();
        let begin = minute(&self.time).filter(|_| day.is_some() && kind != Kind::Birthday);
        if kind == Kind::Event {
            plan.days = self.days.clamp(1, 60);
            plan.repeat = match self.repeat.as_str() {
                "daily" => Repeat::Daily,
                "weekly" => Repeat::Weekly,
                "monthly" => Repeat::Monthly,
                "yearly" => Repeat::Yearly,
                _ => Repeat::Never,
            };
            if plan.repeat != Repeat::Never {
                plan.days = 1;
            }
        }
        match begin {
            // Whole days have no hour, but it is not to be lost.
            Some(begin) if plan.days > 1 => notes = format!("{}\n{notes}", phrase::hour(begin)).trim().to_owned(),
            Some(begin) => {
                plan.minute = Some(begin);
                if kind == Kind::Event {
                    plan.long = minute(&self.end).map_or(60, |end| (end - begin).rem_euclid(24 * 60));
                }
            }
            None => {}
        }
        // The year on a card is that of the feast.
        plan.yearless = kind == Kind::Birthday && day.is_some_and(|d| d.year() >= today.year());
        let link = self.link.trim();
        let link = if link.contains("://") || !link.contains('.') { link.to_owned() } else { format!("https://{link}") };
        if is_page(&link) && link.len() <= 2000 {
            plan.link = link;
        }
        plan.notes = notes.chars().filter(|c| *c == '\n' || !c.is_control()).take(NOTES).collect();
        plan.remind = plan.usual();
        Some(plan)
    }
}

// What the messages do, on the thread of the screen.

/// Writes the plans down, and returns their numbers.
fn keep(shell: &mut Shell, plans: Vec<Plan>) -> Vec<String> {
    let mut ids = Vec::new();
    shell.agenda.get_mut().plan(|all| ids = plans.into_iter().map(|plan| all.add(plan)).collect());
    shell.tell_plans();
    ids
}

/// Tells what has come of the picture. One plan is opened if the calendar is still there.
fn show(shell: &Shell, ids: &[String], title: &str) {
    let first = ids.first().and_then(|id| shell.agenda.borrow().plans.get(id).cloned());
    match (ids, first) {
        ([], _) => shell.briefs.borrow_mut().plan(shell, "Nothing to plan", "No event was found in the picture", true),
        ([id], Some(plan)) => {
            shell.briefs.borrow_mut().plan(shell, &plan.title, &phrase::tell(&plan)[0], false);
            let mut panels = shell.panels.borrow_mut();
            if panels.open == "board" || panels.parts.iter().any(|p| p == "topics") && !panels.editing {
                panels.show_sheet(crate::panels::Sheet::Plan(id.clone(), plan.day.unwrap_or_else(today)));
            }
        }
        ([_], None) => shell.briefs.borrow_mut().plan(shell, title, "Added to the calendar", false),
        (many, _) => shell.briefs.borrow_mut().plan(shell, &format!("{} plans are added", many.len()), title, false),
    }
}

/// Another computer may have a model.
fn pass_on(shell: &Shell, data: String, mut asked: Vec<String>) {
    let machines = &shell.links.machines;
    let next = machines.iter().find(|m| m.paired && m.online && !m.phone && m.rights.plans && !asked.contains(&m.id));
    let Some(next) = next else {
        let told = if asked.is_empty() { "Set a server in the settings of the calendar, or pair a computer that has a model" } else { "Neither do the other computers" };
        shell.briefs.borrow_mut().plan(shell, "No model sees pictures here", told, true);
        return;
    };
    let number = new_number();
    asked.push(next.id.clone());
    shell.ask(Request::Link { link: LinkAsk::Read { id: next.id.clone(), number: number.clone(), data: data.clone() } });
    shell.vision.borrow_mut().waits = Some(Wait { number: number.clone(), data, asked });
    let post = shell.post();
    std::thread::spawn(move || {
        std::thread::sleep(LATE);
        post(Message::Vision(Told::Late(number)));
    });
}

pub fn told(shell: &mut Shell, told: Told) {
    match told {
        Told::Taken(Ok(Some(data))) => {
            shell.briefs.borrow_mut().plan(shell, "Reading the picture", "What is found comes into the calendar", false);
            read(shell, None, data);
        }
        Told::Taken(result) => {
            shell.vision.get_mut().own = false;
            if let Err(trouble) = result {
                shell.briefs.borrow_mut().plan(shell, "The picture is not read", &trouble, true);
            }
        }
        Told::Read { of: None, data, plans } => {
            shell.vision.get_mut().own = false;
            match plans {
                Ok(plans) => {
                    let title = plans.iter().map(|p| p.title.as_str()).collect::<Vec<_>>().join(", ");
                    let ids = keep(shell, plans);
                    show(shell, &ids, &title);
                }
                Err(Trouble::Blind) => pass_on(shell, data, Vec::new()),
                Err(Trouble::Other(trouble)) => shell.briefs.borrow_mut().plan(shell, "The picture is not read", &trouble, true),
            }
        }
        Told::Read { of: Some((id, number)), plans, .. } => {
            shell.vision.get_mut().others = false;
            let found = match plans {
                Ok(plans) => {
                    let title = plans.first().map(|p| p.title.clone()).unwrap_or_default();
                    Found { number, plans: keep(shell, plans), title, ..Found::default() }
                }
                Err(Trouble::Blind) => Found { number, blind: true, trouble: Some("There is no model there that sees pictures".into()), ..Found::default() },
                Err(Trouble::Other(trouble)) => Found { number, trouble: Some(trouble), ..Found::default() },
            };
            shell.ask(Request::Link { link: LinkAsk::Found { id, found } });
        }
        Told::Late(number) => {
            let vision = shell.vision.get_mut();
            if vision.waits.as_ref().is_some_and(|w| w.number == number) {
                vision.waits = None;
                shell.briefs.borrow_mut().plan(shell, "The picture is not read", "The other computer does not answer", true);
            }
        }
    }
}

/// Another device wants a picture to be read here.
pub fn asked(shell: &mut Shell, id: String, number: String, data: String) {
    let trouble = if shell.vision.get_mut().others {
        Some("It still reads another picture")
    } else if data.len() > LETTERS {
        Some("The picture is too large")
    } else {
        None
    };
    if let Some(trouble) = trouble {
        let found = Found { number, trouble: Some(trouble.into()), ..Found::default() };
        shell.ask(Request::Link { link: LinkAsk::Found { id, found } });
        return;
    }
    shell.vision.get_mut().others = true;
    let (config, post) = (shell.config.calendar.clone(), shell.post());
    std::thread::spawn(move || {
        // Whatever came there, the model is given a picture.
        let bytes = STANDARD.decode(&data).context("this is not a picture").and_then(|bytes| small(&bytes));
        let plans = bytes.map_err(|error| Trouble::Other(format!("{error:#}"))).and_then(|data| ask(&config, &data));
        post(Message::Vision(Told::Read { of: Some((id, number)), data: String::new(), plans }));
    });
}

/// Another computer has read the picture. Its plans came before.
pub fn found(shell: &mut Shell, id: &str, found: Found) {
    let waits = &mut shell.vision.get_mut().waits;
    let Some(wait) = waits.take_if(|w| w.number == found.number && w.asked.last().is_some_and(|a| a == id)) else { return };
    match found.trouble {
        _ if found.blind => pass_on(shell, wait.data, wait.asked),
        Some(trouble) => shell.briefs.borrow_mut().plan(shell, "The picture is not read", &line(&trouble, 200), true),
        None => show(shell, &found.plans, &line(&found.title, 200)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(events: Value) -> Vec<u8> {
        json!({ "choices": [{ "message": { "content": json!({ "events": events }).to_string() } }] }).to_string().into_bytes()
    }

    fn date(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn an_answer_becomes_plans() {
        let events = json!([
            { "kind": "event", "title": " A \n concert ", "day": "2027-01-16", "time": "19:30", "end": "", "days": 1, "repeat": "never", "venue": "Club", "address": "Main street, 24", "link": "example.com/wind", "notes": [{ "name": "Singer", "text": "Ann Lee" }, { "name": "Doors:", "text": "18:30" }, { "name": "", "text": "Take a\ncoat" }, { "name": "Row", "text": " " }] },
            { "kind": "event", "title": "Night", "day": "2027-01-16", "time": "23:00", "end": "02:00", "days": 0, "repeat": "weekly", "link": "file:///etc/passwd" },
            { "kind": "event", "title": "Fair", "day": "2027-02-01", "time": "10:00", "end": "", "days": 3, "repeat": "never", "link": "", "notes": [{ "name": "", "text": "Free" }] },
            { "kind": "event", "title": "No day", "day": "2027-02-31", "time": "10:00" },
            { "kind": "birthday", "title": "Ann", "day": "2027-03-04", "time": "18:00" },
            { "kind": "event", "title": "  ", "day": "2027-03-04" },
        ]);
        let plans = answered(&answer(events), date("2026-12-29")).unwrap();
        assert_eq!(plans.len(), 5);
        assert_eq!((plans[0].title.as_str(), plans[0].minute, plans[0].long, plans[0].link.as_str()), ("A concert", Some(1170), 60, "https://example.com/wind"));
        assert_eq!((plans[0].place.as_str(), plans[0].notes.as_str()), ("Club, Main street, 24", "Singer: Ann Lee\nDoors: 18:30\nTake a coat"));
        assert_eq!((plans[1].long, plans[1].days, plans[1].repeat, plans[1].link.as_str()), (180, 1, Repeat::Weekly, ""));
        assert_eq!((plans[2].minute, plans[2].days, plans[2].notes.as_str()), (None, 3, "10:00\nFree"));
        assert_eq!((plans[3].kind, plans[3].day, plans[3].minute), (Kind::Todo, None, None));
        assert!(plans[4].kind == Kind::Birthday && plans[4].yearless && plans[4].minute.is_none());
        assert_eq!(plans[0].remind, plans[0].usual());
    }

    #[test]
    fn a_year_that_is_not_written_is_not_over() {
        let day = |day: &str, days: i32, dated: bool| {
            let one = json!([{ "kind": "event", "title": "A", "day": day, "days": days, "dated": dated }]);
            answered(&answer(one), date("2026-12-29")).unwrap()[0].day.unwrap()
        };
        assert_eq!(day("2026-01-14", 1, false), date("2027-01-14"));
        assert_eq!(day("2026-01-14", 1, true), date("2026-01-14"));
        assert_eq!(day("2024-02-29", 1, false), date("2028-02-29"));
        // It is on now.
        assert_eq!(day("2026-12-27", 4, false), date("2026-12-27"));
        assert_eq!(day("2026-12-29", 1, false), date("2026-12-29"));
        assert_eq!(day("2027-05-01", 1, false), date("2027-05-01"));
    }

    #[test]
    fn a_trouble_of_the_server_is_told() {
        let error = answered(br#"{"error":{"message":"no room"}}"#, date("2026-12-29")).unwrap_err();
        assert_eq!(error.to_string(), "no room");
        assert!(answered(b"<html>", date("2026-12-29")).is_err());
    }

    #[test]
    fn the_model_that_sees_is_found() {
        let models = json!({ "data": [
            { "id": "words", "architecture": { "input_modalities": ["text"] } },
            { "id": "eyes", "architecture": { "input_modalities": ["text", "image"] } },
        ] });
        assert_eq!(seeing(&models).as_deref(), Some("eyes"));
        assert_eq!(seeing(&json!({ "data": [{ "id": "a" }] })), None);
    }

    #[test]
    fn a_large_picture_becomes_small() {
        let mut png = Vec::new();
        DynamicImage::new_rgba8(3600, 100).write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let jpeg = STANDARD.decode(small(&png).unwrap()).unwrap();
        let image = image::load_from_memory(&jpeg).unwrap().to_rgb8();
        assert_eq!(image.dimensions(), (1800, 50));
        assert!(image.get_pixel(5, 5).0[0] > 250);
        assert!(small(b"not a picture").is_err());
    }
}
