//! What comes next in the calendars of the user, and the list of events that a day of the calendar
//! shows too.

use std::time::{Duration, Instant};

use chili_gfx::Pass;
use jiff::{
    Timestamp, ToSpan,
    civil::Date,
    tz::TimeZone,
};

use super::{Part, memo::Hits, rule, words, words_right};
use crate::{
    shell::Shell,
    system::{
        agenda::{self, Event},
        apps, time,
    },
    ui::{
        button::Button,
        input::{Input, inside, scrolled},
        paint::Paint,
        text::Font,
        theme::{Color, LETTERS, RADIUS, Theme},
    },
};

const HEAD: f32 = 46.0;
const SIDE: f32 = 18.0;
const SMALL: f32 = 13.0;
const ROW: f32 = 48.0;
const GROUP: f32 = 28.0;
const JOIN: f32 = 62.0;
pub const SIZE: [f32; 2] = [375.0, 322.0];
/// More than these are far away.
const MOST: usize = 60;

/// Every calendar has a colour, and they come again after some.
pub fn tone(theme: &Theme, of: usize) -> Color {
    [theme.accent, theme.text, theme.pick_color(), theme.text_dim][of % 4]
}

pub fn midnight(date: Date) -> i64 {
    date.at(0, 0, 0, 0).to_zoned_datetime(TimeZone::system()).map_or(0, |z| z.timestamp().as_second())
}

pub fn tomorrow(date: Date) -> Date {
    date.saturating_add(1.day())
}

pub fn today() -> Date {
    Timestamp::now().to_zoned_datetime(TimeZone::system()).date()
}

/// The page of the settings where calendars are added.
fn settings(shell: &Shell) {
    let screen = shell.focused_screen();
    let mut panels = shell.panels.borrow_mut();
    panels.close();
    panels.page = "calendar".into();
    panels.show("settings", &screen, shell.tablet());
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Join(usize),
    Settings,
}

/// Events under each other, by their days if these have names.
#[derive(Default)]
pub struct Listing {
    hits: Hits<Hit>,
    calls: Vec<String>,
    scroll: f32,
    more: f32,
}

impl Listing {
    pub fn scrolls(&self) -> bool {
        self.more > 1.0
    }

    pub fn top(&mut self) {
        self.scroll = 0.0;
    }

    pub fn input(&mut self, shell: &Shell, input: Input) {
        if let Input::Scroll { dy, fingers } = input {
            self.scroll = (self.scroll + scrolled(dy, fingers, 40.0)).clamp(0.0, self.more.max(0.0));
        }
        match self.hits.feed(input) {
            Some(Hit::Join(at)) => {
                if let Some(link) = self.calls.get(at) {
                    apps::start(&["xdg-open".into(), link.clone()], None);
                    shell.panels.borrow_mut().close();
                }
            }
            Some(Hit::Settings) => settings(shell),
            None => {}
        }
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, area: [f32; 4], days: &[(String, Vec<Event>)]) {
        let theme = &shell.theme;
        self.hits.rects.clear();
        self.calls.clear();
        let [x, y, w, h] = area;
        if days.iter().all(|(_, events)| events.is_empty()) {
            self.more = 0.0;
            self.empty(shell, paint, area);
            return;
        }
        let now = Timestamp::now().as_second();
        let height = |(name, events): &(String, Vec<Event>)| events.len() as f32 * ROW + if name.is_empty() { 0.0 } else { GROUP };
        self.more = days.iter().map(height).sum::<f32>() - h;
        self.scroll = self.scroll.clamp(0.0, self.more.max(0.0));
        let small = Font::mono(SMALL);
        paint.with_clip(area, |paint| {
            let mut at = y - self.scroll.round();
            for (name, events) in days {
                if !name.is_empty() {
                    paint.label(name, small, x + SIDE, at + 8.0, theme.accent);
                    at += GROUP;
                }
                for event in events {
                    if at + ROW > y && at < y + h {
                        self.row(shell, paint, event, [x + SIDE, at, w - 2.0 * SIDE, ROW], area, now);
                    }
                    at += ROW;
                }
            }
        });
    }

    fn row(&mut self, shell: &Shell, paint: &mut Paint, event: &Event, [x, y, w, h]: [f32; 4], area: [f32; 4], now: i64) {
        let theme = &shell.theme;
        let (over, on) = (event.end <= now && event.start < now, !event.whole && event.start <= now && event.end > now);
        paint.rect([x, y + 5.0, 3.0, h - 12.0], if over { theme.low } else { tone(theme, event.of) }, 0.0);
        let room = w - 14.0 - if event.call.is_some() { JOIN + 10.0 } else { 0.0 };
        let title = paint.elided(&event.title.replace('\n', " "), Font::mono(LETTERS), room);
        paint.label(&title, Font::mono(LETTERS), x + 14.0, y + 2.0, if over { theme.dull() } else if on { theme.accent } else { theme.text });
        let place = event.place.lines().next().unwrap_or_default();
        // A link is on the button already.
        let place = if place.is_empty() || place.contains("://") { String::new() } else { format!("  {place}") };
        let detail = paint.elided(&format!("{}{place}", agenda::hours(event)), Font::mono(SMALL), room);
        paint.label(&detail, Font::mono(SMALL), x + 14.0, y + 24.0, theme.dull());
        if let Some(link) = &event.call {
            let rect = [x + w - JOIN, y + 6.0, JOIN, 32.0];
            let seen = inside(area, [rect[0], rect[1]]) && inside(area, [rect[0], rect[1] + rect[3]]);
            let mut button = Button::words("Join");
            button.active = on;
            self.hits.button(shell, paint, button, Hit::Join(self.calls.len()), rect, seen);
            self.calls.push(link.clone());
        }
    }

    /// Nothing is there: because nothing happens, or because nobody told where to look.
    fn empty(&mut self, shell: &Shell, paint: &mut Paint, [x, y, w, h]: [f32; 4]) {
        let theme = &shell.theme;
        let agenda = shell.agenda.borrow();
        let font = Font::mono(LETTERS);
        if agenda.calendars().is_empty() {
            let middle = y + h / 2.0;
            paint.centered("No calendars yet", font, [x, middle - 44.0, w, 30.0], theme.dull());
            self.hits.button(shell, paint, Button::words("Add a calendar"), Hit::Settings, [x + w / 2.0 - 90.0, middle, 180.0, 34.0], true);
        } else if let Some((name, trouble)) = agenda.troubles.first() {
            words(paint, "Not read", LETTERS, x + SIDE, y + 14.0, theme.error);
            let text = format!("{name}: {trouble}");
            paint.with_clip([x, y, w, h], |paint| paint.paragraph(&text, Font::mono(SMALL), x + SIDE, y + 44.0, w - 2.0 * SIDE, theme.dull()));
        } else {
            paint.centered(if agenda.ready { "Nothing" } else { "..." }, font, [x, y, w, h], theme.dull());
        }
    }
}

/// What is on now and what comes, by days.
#[derive(Default)]
pub struct Ahead {
    list: Listing,
}

fn name(day: Date, today: Date) -> String {
    let week = time::WEEKDAYS[day.weekday().to_monday_zero_offset() as usize];
    let date = format!("{week}, {} {}", day.day(), time::MONTHS[day.month() as usize - 1]);
    match day {
        day if day == today => "Today".into(),
        day if day == tomorrow(today) => "Tomorrow".into(),
        _ => date,
    }
}

/// Puts the events under the days they are seen on. What began earlier is on now, so it is of today.
fn by_days(events: impl Iterator<Item = Event>, today: Date, day_of: impl Fn(i64) -> Date) -> Vec<(String, Vec<Event>)> {
    let mut days: Vec<(Date, Vec<Event>)> = Vec::new();
    for event in events.take(MOST) {
        let day = day_of(event.start).max(today);
        match days.last_mut().filter(|(last, _)| *last == day) {
            Some((_, events)) => events.push(event),
            None => days.push((day, vec![event])),
        }
    }
    days.into_iter().map(|(day, events)| (name(day, today), events)).collect()
}

impl Part for Ahead {
    fn deadline(&self) -> Option<Instant> {
        let past = Timestamp::now().as_millisecond().rem_euclid(60_000) as u64;
        Some(Instant::now() + Duration::from_millis(60_010 - past))
    }

    fn scrolls(&self) -> bool {
        self.list.scrolls()
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.list.input(shell, input);
        true
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        let now = Timestamp::now().as_second();
        let zone = TimeZone::system();
        let day_of = |at: i64| Timestamp::from_second(at).map_or_else(|_| today(), |t| t.to_zoned_datetime(zone.clone()).date());
        let (days, next, trouble) = {
            let agenda = shell.agenda.borrow();
            let next = agenda.ahead(now).find(|e| !e.whole && e.start > now).map(|e| e.start - now);
            (by_days(agenda.ahead(now).cloned(), today(), day_of), next, !agenda.troubles.is_empty())
        };
        words(paint, "Events", LETTERS, SIDE, 13.0, theme.text);
        let told = match next {
            _ if trouble => Some(("Not all are read".to_owned(), theme.error)),
            Some(left) if left < 3600 => Some((format!("in {} min", (left + 59) / 60), theme.accent)),
            Some(left) if left < 86400 => Some((format!("in {} h", (left + 1800) / 3600), theme.dull())),
            _ => None,
        };
        if let Some((text, tone)) = told {
            words_right(paint, &text, LETTERS, w - SIDE, 13.0, 190.0, tone);
        }
        rule(paint, theme, 0.0, HEAD, w, false);
        self.list.draw(shell, paint, [0.0, HEAD + 4.0, w, h - HEAD - 12.0], &days);
    }
}

/// Up to three marks at the foot of a day.
pub fn marks(paint: &mut Paint, tones: &[Color], [x, y, w, h]: [f32; 4]) {
    let count = tones.len().min(3) as f32;
    let left = x + ((w - count * 7.0 + 3.0) / 2.0).round();
    for (i, tone) in tones.iter().take(3).enumerate() {
        paint.rect([left + i as f32 * 7.0, y + h - 6.0, 4.0, 3.0], *tone, 0.0);
    }
}

/// The ground of a day under the hand.
pub fn lit(paint: &mut Paint, theme: &Theme, rect: [f32; 4]) {
    paint.rect(rect, crate::ui::theme::alpha(theme.text_dim, 0.25), RADIUS - 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_stand_under_their_days() {
        let day = |at: i64| Timestamp::from_second(at).unwrap().to_zoned_datetime(TimeZone::UTC).date();
        let event = |start: i64| Event { title: String::new(), place: String::new(), call: None, start, end: start + 60, whole: false, of: 0 };
        let today = Date::new(1970, 1, 3).unwrap();
        let days = by_days([0, 2 * 86400, 3 * 86400, 5 * 86400].into_iter().map(event), today, day);
        let seen: Vec<(&str, usize)> = days.iter().map(|(name, events)| (name.as_str(), events.len())).collect();
        assert_eq!(seen, [("Today", 2), ("Tomorrow", 1), ("Tuesday, 6 January", 1)]);
    }
}
