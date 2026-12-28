//! Events out of iCalendar files, RFC 5545, as far as calendars use it: with their repetitions, the
//! days left out and the single ones that were moved.

use std::collections::{HashMap, HashSet};

use jiff::{
    ToSpan,
    civil::{Date, DateTime},
    tz::TimeZone,
};

/// One time of something, as it is seen.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub title: String,
    pub place: String,
    /// A call to join.
    pub call: Option<String>,
    /// Seconds since 1970. One of whole days begins at the local midnight.
    pub start: i64,
    pub end: i64,
    pub whole: bool,
    /// Which calendar it is of.
    pub of: usize,
    /// It is one of the user's own, and can be changed here.
    pub plan: Option<super::plans::Planned>,
}

/// More times than this are not looked for in one repetition.
const MOST: usize = 50_000;
/// Where people meet. A link to another place is no call.
const CALLS: [&str; 10] = [
    "meet.google.com/", "zoom.us/", "teams.microsoft.com/", "teams.live.com/", "telemost.yandex.", "meet.jit.si/", "webex.com/", "whereby.com/", "discord.gg/",
    "discord.com/channels/",
];
/// The names Outlook gives to the zones.
const ZONES: [(&str, &str); 22] = [
    ("Russian Standard Time", "Europe/Moscow"),
    ("GMT Standard Time", "Europe/London"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("W. Europe Standard Time", "Europe/Berlin"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("Romance Standard Time", "Europe/Paris"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("FLE Standard Time", "Europe/Kiev"),
    ("GTB Standard Time", "Europe/Bucharest"),
    ("Turkey Standard Time", "Europe/Istanbul"),
    ("Israel Standard Time", "Asia/Jerusalem"),
    ("Georgian Standard Time", "Asia/Tbilisi"),
    ("Arabian Standard Time", "Asia/Dubai"),
    ("India Standard Time", "Asia/Kolkata"),
    ("China Standard Time", "Asia/Shanghai"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("Eastern Standard Time", "America/New_York"),
    ("Central Standard Time", "America/Chicago"),
    ("Mountain Standard Time", "America/Denver"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("E. South America Standard Time", "America/Sao_Paulo"),
];

struct Line {
    name: String,
    params: Vec<(String, String)>,
    text: String,
}

impl Line {
    fn read(line: &str) -> Option<Self> {
        let mut quoted = false;
        let colon = line.char_indices().find(|(_, c)| {
            quoted ^= *c == '"';
            *c == ':' && !quoted
        })?;
        let (head, text) = (&line[..colon.0], &line[colon.0 + 1..]);
        let mut parts = Vec::new();
        let (mut from, mut quoted) = (0, false);
        for (i, c) in head.char_indices() {
            quoted ^= c == '"';
            if c == ';' && !quoted {
                parts.push(&head[from..i]);
                from = i + 1;
            }
        }
        parts.push(&head[from..]);
        let mut parts = parts.into_iter();
        let name = parts.next()?.to_uppercase();
        let params = parts.filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_uppercase(), v.trim_matches('"').to_owned())).collect();
        Some(Self { name, params, text: text.to_owned() })
    }

    fn param(&self, name: &str) -> Option<&str> {
        self.params.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    /// The words without the signs that hide in them.
    fn plain(&self) -> String {
        let mut out = String::new();
        let mut signs = self.text.chars();
        while let Some(c) = signs.next() {
            match c {
                '\\' => match signs.next() {
                    Some('n' | 'N') => out.push('\n'),
                    Some(other) => out.push(other),
                    None => {}
                },
                _ => out.push(c),
            }
        }
        out.trim().to_owned()
    }

    fn stamps(&self) -> Vec<Stamp> {
        self.text.split(',').filter_map(|text| Stamp::read(text.trim(), self.param("TZID"))).collect()
    }
}

/// A moment as it is written: on the clock of a zone, or a whole day.
#[derive(Debug, Clone)]
struct Stamp {
    at: DateTime,
    zone: TimeZone,
    whole: bool,
}

fn zone(name: &str) -> TimeZone {
    let name = name.trim_start_matches('/');
    let known = ZONES.iter().find(|(theirs, _)| *theirs == name).map_or(name, |(_, ours)| ours);
    TimeZone::get(known).unwrap_or_else(|_| TimeZone::system())
}

fn seconds(at: DateTime, zone: &TimeZone) -> Option<i64> {
    at.to_zoned_datetime(zone.clone()).ok().map(|z| z.timestamp().as_second())
}

impl Stamp {
    fn read(text: &str, of: Option<&str>) -> Option<Self> {
        let (day, time) = text.split_once('T').map_or((text, None), |(d, t)| (d, Some(t)));
        if day.len() != 8 || !day.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let date = Date::new(day[..4].parse().ok()?, day[4..6].parse().ok()?, day[6..].parse().ok()?).ok()?;
        let Some(time) = time else {
            return Some(Self { at: date.at(0, 0, 0, 0), zone: TimeZone::system(), whole: true });
        };
        let utc = time.ends_with('Z');
        let time = time.trim_end_matches('Z');
        if time.len() < 4 || !time.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let two = |from: usize| time.get(from..from + 2).and_then(|t| t.parse::<i8>().ok()).unwrap_or(0);
        let (hour, minute, second) = (two(0), two(2), two(4).min(59));
        if hour > 23 || minute > 59 {
            return None;
        }
        let zone = if utc { TimeZone::UTC } else { of.map_or_else(TimeZone::system, zone) };
        Some(Self { at: date.at(hour, minute, second, 0), zone, whole: false })
    }

    fn seconds(&self) -> Option<i64> {
        seconds(self.at, &self.zone)
    }
}

/// `P1DT2H30M` in seconds.
fn length(text: &str) -> Option<i64> {
    let (mut sum, mut number) = (0i64, 0i64);
    for c in text.trim_start_matches(['+', 'P']).chars() {
        let unit = match c {
            '0'..='9' => {
                number = number.checked_mul(10)?.checked_add(i64::from(c as u8 - b'0'))?;
                continue;
            }
            'T' => continue,
            'W' => 7 * 86400,
            'D' => 86400,
            'H' => 3600,
            'M' => 60,
            'S' => 1,
            _ => return None,
        };
        sum = sum.checked_add(number.checked_mul(unit)?)?;
        number = 0;
    }
    Some(sum)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Often {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Debug, Clone)]
struct Rule {
    often: Often,
    every: i64,
    count: Option<usize>,
    until: Option<Stamp>,
    /// Which one of the month, or 0 for all, and the day from Monday.
    days: Vec<(i8, i8)>,
    dates: Vec<i8>,
    months: Vec<i8>,
    places: Vec<i32>,
    /// The first day of a week, from Monday.
    week: i8,
}

fn weekday(name: &str) -> Option<i8> {
    ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].iter().position(|d| *d == name).map(|i| i as i8)
}

fn numbers<T: std::str::FromStr>(text: &str) -> Vec<T> {
    text.split(',').filter_map(|n| n.trim().parse().ok()).collect()
}

impl Rule {
    fn read(text: &str) -> Option<Self> {
        let parts: HashMap<String, &str> = text.split(';').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_uppercase(), v)).collect();
        let get = |name: &str| parts.get(name).copied();
        let often = match get("FREQ")? {
            "DAILY" => Often::Daily,
            "WEEKLY" => Often::Weekly,
            "MONTHLY" => Often::Monthly,
            "YEARLY" => Often::Yearly,
            _ => return None,
        };
        let day = |text: &str| {
            let (number, name) = text.split_at_checked(text.len().checked_sub(2)?)?;
            Some((if number.is_empty() { 0 } else { number.parse().ok()? }, weekday(name)?))
        };
        Some(Self {
            often,
            every: get("INTERVAL").and_then(|t| t.parse().ok()).unwrap_or(1).clamp(1, 10_000),
            count: get("COUNT").and_then(|t| t.parse().ok()),
            until: get("UNTIL").and_then(|t| Stamp::read(t, None)),
            days: get("BYDAY").map(|t| t.split(',').filter_map(|d| day(d.trim())).collect()).unwrap_or_default(),
            dates: get("BYMONTHDAY").map(numbers).unwrap_or_default(),
            months: get("BYMONTH").map(numbers).unwrap_or_default(),
            places: get("BYSETPOS").map(numbers).unwrap_or_default(),
            week: get("WKST").and_then(weekday).unwrap_or(0),
        })
    }

    /// The days of a month it falls on.
    fn of_month(&self, first: Date, usual: i8) -> Vec<Date> {
        let long = first.days_in_month();
        let fits = |date: Date| {
            let back = date.day() - long - 1;
            let dated = self.dates.is_empty() || self.dates.contains(&date.day()) || self.dates.contains(&back);
            let (nth, last) = ((date.day() - 1) / 7 + 1, -((long - date.day()) / 7 + 1));
            let of = date.weekday().to_monday_zero_offset();
            let named = self.days.is_empty() || self.days.iter().any(|(n, d)| *d == of && (*n == 0 || *n == nth || *n == last));
            dated && named && (!self.dates.is_empty() || !self.days.is_empty() || date.day() == usual)
        };
        (1..=long).filter_map(|day| Date::new(first.year(), first.month(), day).ok()).filter(|date| fits(*date)).collect()
    }

    /// The days of the turn with this number, in their order.
    fn turn(&self, start: Date, number: i64) -> Option<Vec<Date>> {
        let step = number.checked_mul(self.every)?;
        let in_month = |date: &Date| self.months.is_empty() || self.months.contains(&date.month());
        let mut all = match self.often {
            Often::Daily => {
                let date = start.checked_add(step.days()).ok()?;
                let of = date.weekday().to_monday_zero_offset();
                let back = date.day() - date.days_in_month() - 1;
                let fits = (self.days.is_empty() || self.days.iter().any(|(_, d)| *d == of))
                    && (self.dates.is_empty() || self.dates.contains(&date.day()) || self.dates.contains(&back));
                if fits { vec![date] } else { Vec::new() }
            }
            Often::Weekly => {
                let of = start.weekday().to_monday_zero_offset();
                let from_week = |day: i8| i64::from((day - self.week).rem_euclid(7));
                let monday = start.checked_sub(from_week(of).days()).ok()?.checked_add(step.checked_mul(7)?.days()).ok()?;
                let days: Vec<i8> = if self.days.is_empty() { vec![of] } else { self.days.iter().map(|(_, d)| *d).collect() };
                days.into_iter().filter_map(|day| monday.checked_add(from_week(day).days()).ok()).collect()
            }
            Often::Monthly => self.of_month(start.first_of_month().checked_add(step.months()).ok()?, start.day()),
            Often::Yearly => {
                let year = i16::try_from(i64::from(start.year()) + step).ok()?;
                // Days of the week without a month would be those of the whole year; nobody has such.
                let months = if self.months.is_empty() { vec![start.month()] } else { self.months.clone() };
                Date::new(year, 1, 1).ok()?;
                months.into_iter().filter_map(|month| Date::new(year, month, 1).ok()).flat_map(|first| self.of_month(first, start.day())).collect()
            }
        };
        all.retain(in_month);
        all.sort();
        all.dedup();
        if !self.places.is_empty() {
            let count = all.len() as i32;
            let kept = |i: usize| self.places.iter().any(|p| *p == i as i32 + 1 || *p == i as i32 - count);
            all = all.into_iter().enumerate().filter(|(i, _)| kept(*i)).map(|(_, date)| date).collect();
        }
        Some(all)
    }

    /// All its times up to the end, the first one too.
    fn times(&self, start: &Stamp, end: i64) -> Vec<i64> {
        let mut all: Vec<i64> = start.seconds().into_iter().collect();
        let until = self.until.as_ref().and_then(|u| {
            // A day counts to its end.
            let last = if u.whole { u.at.date().at(23, 59, 59, 0) } else { u.at };
            seconds(last, if u.whole { &start.zone } else { &u.zone })
        });
        let most = self.count.unwrap_or(MOST).min(MOST);
        for number in 0..MOST as i64 {
            let Some(days) = self.turn(start.at.date(), number) else { break };
            for day in days.into_iter().filter(|day| *day > start.at.date()) {
                let Some(at) = seconds(day.to_datetime(start.at.time()), &start.zone) else { continue };
                if at > end || until.is_some_and(|until| at > until) || all.len() >= most {
                    return all;
                }
                all.push(at);
            }
        }
        all
    }
}

#[derive(Default)]
struct Entry {
    uid: String,
    title: String,
    place: String,
    call: Option<String>,
    start: Option<Stamp>,
    end: Option<Stamp>,
    long: Option<i64>,
    rule: Option<Rule>,
    more: Vec<Stamp>,
    without: Vec<Stamp>,
    /// It stands for this time of a repetition.
    instead: Option<Stamp>,
    gone: bool,
}

/// The first link to a call in a text.
fn call(text: &str) -> Option<String> {
    let ends = |c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | ')' | ']' | ',' | ';');
    text.match_indices("https://").find_map(|(at, _)| {
        let link = text[at..].split(ends).next()?;
        let host = &link["https://".len()..];
        CALLS.iter().any(|c| host.find(c).is_some_and(|i| i <= host.find('/').unwrap_or(host.len()))).then(|| link.to_owned())
    })
}

impl Entry {
    fn take(&mut self, line: &Line) {
        match line.name.as_str() {
            "UID" => self.uid.clone_from(&line.text),
            "SUMMARY" => self.title = line.plain(),
            "LOCATION" => {
                let place = line.plain();
                if self.call.is_none() {
                    self.call = call(&place);
                }
                self.place = place;
            }
            "DESCRIPTION" | "URL" => {
                if self.call.is_none() {
                    self.call = call(&line.plain());
                }
            }
            "X-GOOGLE-CONFERENCE" | "X-MICROSOFT-SKYPETEAMSMEETINGURL" => {
                if line.text.starts_with("https://") {
                    self.call = Some(line.text.trim().to_owned());
                }
            }
            "DTSTART" => self.start = line.stamps().into_iter().next(),
            "DTEND" => self.end = line.stamps().into_iter().next(),
            "DURATION" => self.long = length(&line.text),
            "RRULE" => self.rule = Rule::read(&line.text),
            "RDATE" => self.more.extend(line.stamps()),
            "EXDATE" => self.without.extend(line.stamps()),
            "RECURRENCE-ID" => self.instead = line.stamps().into_iter().next(),
            "STATUS" => self.gone = line.text.eq_ignore_ascii_case("CANCELLED"),
            _ => {}
        }
    }

    fn times(&self, end: i64) -> Vec<i64> {
        let Some(start) = &self.start else { return Vec::new() };
        let mut all = match &self.rule {
            Some(rule) => rule.times(start, end),
            None => start.seconds().into_iter().collect(),
        };
        all.extend(self.more.iter().filter_map(Stamp::seconds));
        let without: HashSet<i64> = self.without.iter().filter_map(Stamp::seconds).collect();
        all.retain(|at| !without.contains(at));
        all.sort_unstable();
        all.dedup();
        all
    }

    /// When the one that begins then ends. Days are counted as days: some have 23 hours.
    fn ends(&self, at: i64) -> i64 {
        let Some(start) = &self.start else { return at };
        if start.whole {
            let days = match (&self.end, self.long) {
                (Some(end), _) => end.at.date().duration_since(start.at.date()).as_hours() / 24,
                (None, Some(long)) => long / 86400,
                (None, None) => 1,
            };
            let from = jiff::Timestamp::from_second(at).map(|t| t.to_zoned_datetime(start.zone.clone()).date());
            let until = from.ok().and_then(|d| d.checked_add(days.max(1).days()).ok());
            return until.and_then(|d| seconds(d.at(0, 0, 0, 0), &start.zone)).unwrap_or(at + 86400);
        }
        let first = start.seconds().unwrap_or(at);
        let long = self.end.as_ref().and_then(Stamp::seconds).map(|end| end - first).or(self.long).unwrap_or(0);
        at + long.max(0)
    }
}

/// All that touches this time. Which calendar it is of is only passed on.
pub fn read(text: &str, of: usize, [from, to]: [i64; 2]) -> Result<Vec<Event>, String> {
    if !text.contains("BEGIN:VCALENDAR") {
        return Err("it is not a calendar".into());
    }
    // A long line goes on in the next one, after a space.
    let text = text.replace("\r\n", "\n").replace("\n ", "").replace("\n\t", "");
    let mut entries = Vec::new();
    let mut entry: Option<Entry> = None;
    // An alarm has a title and a length of its own.
    let mut inner = 0;
    for line in text.lines().filter_map(Line::read) {
        match (line.name.as_str(), line.text.trim()) {
            ("BEGIN", "VEVENT") => entry = Some(Entry::default()),
            ("END", "VEVENT") => {
                entries.extend(entry.take());
                inner = 0;
            }
            ("BEGIN", _) if entry.is_some() => inner += 1,
            ("END", _) if entry.is_some() => inner -= 1,
            _ => {
                if let Some(entry) = entry.as_mut().filter(|_| inner == 0) {
                    entry.take(&line);
                }
            }
        }
    }
    let moved: HashSet<(&str, i64)> = entries.iter().filter_map(|e| Some((e.uid.as_str(), e.instead.as_ref()?.seconds()?))).collect();
    let mut events = Vec::new();
    for entry in entries.iter().filter(|e| !e.gone) {
        for start in entry.times(to) {
            let end = entry.ends(start);
            let replaced = entry.instead.is_none() && moved.contains(&(entry.uid.as_str(), start));
            if replaced || start >= to || end < from {
                continue;
            }
            events.push(Event {
                title: if entry.title.is_empty() { "Busy".into() } else { entry.title.clone() },
                place: entry.place.clone(),
                call: entry.call.clone(),
                start,
                end,
                whole: entry.start.as_ref().is_some_and(|s| s.whole),
                of,
                plan: None,
            });
        }
    }
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [i64; 2] = [0, 4_000_000_000];

    fn at(text: &str) -> i64 {
        Stamp::read(text, None).unwrap().seconds().unwrap()
    }

    fn events(lines: &str) -> Vec<Event> {
        read(&format!("BEGIN:VCALENDAR\r\n{}\r\nEND:VCALENDAR", lines.replace('\n', "\r\n")), 0, ALL).unwrap()
    }

    fn times(start: &str, rule: &str) -> Vec<String> {
        let of = Stamp::read(start, None).unwrap();
        let all = Rule::read(rule).unwrap().times(&of, 4_000_000_000);
        all.into_iter().map(|at| jiff::Timestamp::from_second(at).unwrap().to_zoned_datetime(of.zone.clone()).date().to_string()).collect()
    }

    #[test]
    fn an_event_is_read_with_its_call() {
        let all = events(
            "BEGIN:VEVENT\nUID:a\nSUMMARY:Plan\\, and a very lo\n ng talk\nLOCATION:Room 4\nDESCRIPTION:Join: https://us02web.zoom.us/j/1?pwd=x\\nBye\nDTSTART;TZID=\"Europe/Moscow\":20261228T120000\nDURATION:PT1H30M\nBEGIN:VALARM\nDESCRIPTION:Bell\nDURATION:PT5M\nEND:VALARM\nEND:VEVENT",
        );
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].title.as_str(), all[0].place.as_str()), ("Plan, and a very long talk", "Room 4"));
        assert_eq!(all[0].call.as_deref(), Some("https://us02web.zoom.us/j/1?pwd=x"));
        assert_eq!((all[0].start, all[0].end), (at("20261228T090000Z"), at("20261228T103000Z")));
        assert_eq!(call("https://example.com/?to=https:zoom.us/ and more"), None);
    }

    #[test]
    fn a_repetition_has_holes_and_moved_ones() {
        let all = events(
            "BEGIN:VEVENT\nUID:a\nSUMMARY:Daily\nDTSTART:20261221T100000Z\nDTEND:20261221T103000Z\nRRULE:FREQ=DAILY;COUNT=5\nEXDATE:20261222T100000Z\nEND:VEVENT\nBEGIN:VEVENT\nUID:a\nSUMMARY:Later\nRECURRENCE-ID:20261223T100000Z\nDTSTART:20261223T150000Z\nDTEND:20261223T153000Z\nEND:VEVENT\nBEGIN:VEVENT\nUID:a\nSTATUS:CANCELLED\nRECURRENCE-ID:20261224T100000Z\nDTSTART:20261224T100000Z\nEND:VEVENT",
        );
        let seen: Vec<(&str, i64)> = all.iter().map(|e| (e.title.as_str(), e.start)).collect();
        assert_eq!(seen, [("Daily", at("20261221T100000Z")), ("Daily", at("20261225T100000Z")), ("Later", at("20261223T150000Z"))]);
    }

    #[test]
    fn rules_give_their_days() {
        assert_eq!(times("20261221T100000Z", "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE;COUNT=4"), ["2026-12-21", "2026-12-23", "2027-01-04", "2027-01-06"]);
        assert_eq!(times("20261231T100000Z", "FREQ=MONTHLY;COUNT=3"), ["2026-12-31", "2027-01-31", "2027-03-31"]);
        assert_eq!(times("20261225T100000Z", "FREQ=MONTHLY;BYDAY=-1FR;COUNT=3"), ["2026-12-25", "2027-01-29", "2027-02-26"]);
        assert_eq!(times("20261231T100000Z", "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1;COUNT=3"), ["2026-12-31", "2027-01-29", "2027-02-26"]);
        assert_eq!(times("20280229T100000Z", "FREQ=YEARLY;COUNT=2"), ["2028-02-29", "2032-02-29"]);
        assert_eq!(times("20261221T100000Z", "FREQ=DAILY;UNTIL=20261223T095959Z"), ["2026-12-21", "2026-12-22"]);
        assert_eq!(times("20261221T100000Z", "FREQ=DAILY;UNTIL=20261223"), ["2026-12-21", "2026-12-22", "2026-12-23"]);
    }

    #[test]
    fn the_clock_of_the_zone_stays_over_the_summer_time() {
        let all = events("BEGIN:VEVENT\nUID:a\nDTSTART;TZID=W. Europe Standard Time:20270327T100000\nRRULE:FREQ=DAILY;COUNT=2\nEND:VEVENT");
        assert_eq!([all[0].start, all[1].start], [at("20270327T090000Z"), at("20270328T080000Z")]);
        assert_eq!((all[0].title.as_str(), all[0].end), ("Busy", all[0].start));
    }

    #[test]
    fn whole_days_are_days() {
        let all = events("BEGIN:VEVENT\nUID:a\nSUMMARY:Trip\nDTSTART;VALUE=DATE:20261230\nDTEND;VALUE=DATE:20270102\nEND:VEVENT");
        assert!(all[0].whole);
        assert_eq!((all[0].start, all[0].end), (at("20261230"), at("20270102")));
        assert_eq!(length("P1DT2H30M"), Some(95400));
        assert!(read("<html>", 0, ALL).is_err());
    }
}
