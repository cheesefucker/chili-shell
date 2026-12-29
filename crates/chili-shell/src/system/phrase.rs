//! A plan in one line, as a person writes it: `врач 14 января 15:00`, `Работа 2/2 05.01 09:00-21:00`,
//! `bday Masha 3.05.1995`, `buy a cable`. And back, so that the same line changes it.

use jiff::{ToSpan, civil::Date};

use super::{
    plans::{Kind, Plan, Repeat},
    time::{MONTHS, WEEKDAYS},
};

const DAY: i32 = 24 * 60;
/// The beginnings of the names, long enough to be no other words.
const RUSSIAN_MONTHS: [&str; 12] = ["январ", "феврал", "март", "апрел", "ма", "июн", "июл", "август", "сентябр", "октябр", "ноябр", "декабр"];
const RUSSIAN_DAYS: [(&str, &str); 7] =
    [("пн", "понедельник"), ("вт", "вторник"), ("ср", "сред"), ("чт", "четверг"), ("пт", "пятниц"), ("сб", "суббот"), ("вс", "воскресень")];
/// They stand before a day or an hour, and say nothing without it.
const SMALL: [&str; 12] = ["в", "во", "на", "с", "со", "к", "at", "on", "from", "for", "the", "of"];

/// Whether a word is a form of this one: only its ending differs.
fn form(word: &str, stem: &str, most: usize) -> bool {
    word.strip_prefix(stem).is_some_and(|end| end.chars().count() <= most)
}

fn month(word: &str) -> Option<i8> {
    let english = |name: &str| {
        let name = name.to_lowercase();
        word == name || word == &name[..3] || word == "sept" && name == "september"
    };
    let russian = |i: usize| {
        if i == 4 { matches!(word, "май" | "мая" | "мае") } else { form(word, RUSSIAN_MONTHS[i], 2) || word.chars().count() == 3 && RUSSIAN_MONTHS[i].starts_with(word) }
    };
    (0..12).find(|i| english(MONTHS[*i]) || russian(*i)).map(|i| i as i8 + 1)
}

fn weekday(word: &str) -> Option<i32> {
    let english = |name: &str| {
        let name = name.to_lowercase();
        word == name || word == &name[..3]
    };
    (0..7).find(|i| english(WEEKDAYS[*i]) || word == RUSSIAN_DAYS[*i].0 || form(word, RUSSIAN_DAYS[*i].1, 2)).map(|i| i as i32)
}

fn number(word: &str) -> Option<i32> {
    (!word.is_empty() && word.len() <= 4 && word.bytes().all(|b| b.is_ascii_digit())).then(|| word.parse().ok()).flatten()
}

fn clock(word: &str) -> Option<i32> {
    let (hour, minute) = word.split_once(':')?;
    let (hour, minute) = (number(hour)?, number(minute).filter(|_| minute.len() == 2)?);
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

/// Minutes in one of these.
fn unit(word: &str) -> Option<i32> {
    match word {
        "m" | "min" | "mins" | "minute" | "minutes" | "м" | "мин" => Some(1),
        "h" | "hr" | "hour" | "hours" | "ч" | "час" | "часа" | "часов" => Some(60),
        "d" | "day" | "days" | "д" | "дн" | "день" | "дня" | "дней" => Some(DAY),
        "w" | "week" | "weeks" | "н" | "нед" | "неделю" | "недели" | "недель" => Some(7 * DAY),
        _ if form(word, "минут", 1) => Some(1),
        _ => None,
    }
}

/// `2h`, `30мин`.
fn length(word: &str) -> Option<i32> {
    let end = word.find(|c: char| !c.is_ascii_digit())?;
    number(&word[..end])?.checked_mul(unit(&word[end..])?)
}

/// A day, and whether its year was written.
fn date(word: &str, today: Date) -> Option<(Date, bool)> {
    if let Some(date) = (word.len() == 10 && word.contains('-')).then(|| word.parse().ok()).flatten() {
        return Some((date, true));
    }
    let parts: Vec<&str> = word.trim_end_matches('.').split('.').collect();
    let [day, month, rest @ ..] = parts.as_slice() else { return None };
    // With one digit it may be a version or a price.
    if rest.is_empty() && (month.len() != 2 || day.len() != 2 && !month.starts_with('0')) {
        return None;
    }
    let year = match rest {
        [] => None,
        [year] if year.len() == 4 => Some(number(year)?),
        [year] if year.len() == 2 => Some(2000 + number(year)?),
        _ => return None,
    };
    let date = Date::new(year.unwrap_or(i32::from(today.year())) as i16, number(month)?.try_into().ok()?, number(day)?.try_into().ok()?).ok()?;
    Some((date, year.is_some()))
}

/// What a line says so far.
struct Reader {
    plan: Plan,
    today: Date,
    /// The year of the day was written.
    year: bool,
    /// And that of the last one.
    last: bool,
    minded: bool,
    todo: bool,
}

impl Reader {
    fn day(&mut self, day: Date, year: bool) {
        self.plan.day = Some(day);
        self.year = year;
    }

    /// Reads what begins with the first word, and tells of how many words it was.
    fn take(&mut self, words: &[&str]) -> usize {
        let low: Vec<String> = words.iter().take(4).map(|w| w.trim_end_matches(',').to_lowercase()).collect();
        let word = |i: usize| low.get(i).map_or("", String::as_str);
        let first = word(0);
        let today = self.today;
        if SMALL.contains(&first) {
            // `в 15`, and else whatever comes after it.
            if let ("в" | "at", Some(hour)) = (first, number(word(1)).filter(|h| *h < 24 && month(word(2)).is_none() && unit(word(2)).is_none())) {
                self.plan.minute = Some(hour * 60);
                return 2;
            }
            let next = if words.len() > 1 && !SMALL.contains(&word(1)) { self.take(&words[1..]) } else { 0 };
            return if next > 0 { next + 1 } else { 0 };
        }
        let near = match first {
            "сегодня" | "today" => Some(0),
            "завтра" | "tomorrow" => Some(1),
            "послезавтра" => Some(2),
            _ => None,
        };
        if let Some(near) = near {
            self.day(today.saturating_add(near.days()), true);
            return 1;
        }
        let ahead = |of: i32| {
            let away = (of - i32::from(today.weekday().to_monday_zero_offset())).rem_euclid(7);
            today.saturating_add((if away == 0 { 7 } else { away }).days())
        };
        // What comes every week may begin today.
        let weekly = |of: i32| if of == i32::from(today.weekday().to_monday_zero_offset()) { today } else { ahead(of) };
        if matches!(first, "every" | "each") || form(first, "кажд", 3) {
            let repeat = match word(1) {
                "day" | "день" => Repeat::Daily,
                "week" | "неделю" => Repeat::Weekly,
                "month" | "месяц" => Repeat::Monthly,
                "year" | "год" => Repeat::Yearly,
                name => match weekday(name) {
                    Some(of) => {
                        self.day(weekly(of), true);
                        Repeat::Weekly
                    }
                    None => return 0,
                },
            };
            self.plan.repeat = repeat;
            return 2;
        }
        let repeat = match first {
            "daily" | "ежедневно" => Some(Repeat::Daily),
            "weekly" | "еженедельно" => Some(Repeat::Weekly),
            "monthly" | "ежемесячно" => Some(Repeat::Monthly),
            "yearly" | "ежегодно" => Some(Repeat::Yearly),
            _ => None,
        };
        if let Some(repeat) = repeat {
            self.plan.repeat = repeat;
            return 1;
        }
        if matches!(first, "до" | "until" | "till" | "по") {
            if let Some((day, year)) = date(word(1), today) {
                self.plan.last = Some(day);
                self.last = year;
                return 2;
            }
            if let Some(minute) = clock(word(1)).filter(|_| self.plan.minute.is_some()) {
                self.until(minute);
                return 2;
            }
            return 0;
        }
        if matches!(first, "через" | "in") {
            let (count, of, taken) = match (number(word(1)), unit(word(2)), unit(word(1))) {
                (Some(count), Some(of), _) => (count, of, 3),
                (None, _, Some(of)) => (1, of, 2),
                _ => return 0,
            };
            let Some(away) = count.checked_mul(of) else { return 0 };
            if of >= DAY {
                self.day(today.saturating_add((away / DAY).days()), true);
            } else {
                let now = super::time::now();
                let at = (now.hour * 60 + now.minute) as i32 + away;
                self.day(today.saturating_add((at / DAY).days()), true);
                self.plan.minute = Some(at % DAY);
            }
            return taken;
        }
        match first {
            "др" | "д.р." | "bday" | "birthday" => {
                self.plan.kind = Kind::Birthday;
                return 1;
            }
            "день" | "днюха" if first == "днюха" || form(word(1), "рождени", 1) => {
                self.plan.kind = Kind::Birthday;
                return if first == "днюха" { 1 } else { 2 };
            }
            _ => {}
        }
        if let Some(bell) = words[0].strip_prefix('!') {
            self.minded = true;
            if let Some(before) = length(&bell.to_lowercase()).or_else(|| number(bell)) {
                self.plan.remind.push(before);
                return 1;
            }
            return usize::from(bell == "-");
        }
        if let Some((on, off)) = first.split_once('/')
            && let (Some(on @ 1..=30), Some(off @ 1..=30)) = (number(on), number(off))
        {
            self.plan.kind = Kind::Shifts;
            (self.plan.on, self.plan.off) = (on, off);
            return 1;
        }
        if let Some(minute) = clock(first) {
            self.plan.minute = Some(minute);
            if word(1) == "-"
                && let Some(end) = clock(word(2))
            {
                self.until(end);
                return 3;
            }
            return 1;
        }
        if let Some((from, to)) = first.split_once(['-', '–']) {
            if let (Some(from), Some(to)) = (clock(from), clock(to)) {
                self.plan.minute = Some(from);
                self.until(to);
                return 1;
            }
            if let (Some((from, year)), Some((to, _))) = (date(from, today), date(to, today)) {
                self.day(from, year);
                self.plan.days = ((to.duration_since(from).as_hours() / 24) as i32).rem_euclid(365) + 1;
                return 1;
            }
        }
        if let Some((day, year)) = date(first, today) {
            self.day(day, year);
            return 1;
        }
        // `14 января 2027`, `Jan 14`.
        let named = match (number(first), month(word(1)), month(first), number(word(1))) {
            (Some(day), Some(month), ..) => Some((day, month)),
            (_, _, Some(month), Some(day)) if day <= 31 => Some((day, month)),
            _ => None,
        };
        if let Some((day, month)) = named {
            let year = number(word(2)).filter(|y| (1900..2200).contains(y));
            if let Ok(day) = Date::new(year.unwrap_or(i32::from(today.year())) as i16, month, day.clamp(0, 99) as i8) {
                self.day(day, year.is_some());
                let more = usize::from(year.is_some());
                return 2 + more + usize::from(more == 1 && matches!(word(3), "г" | "г." | "года"));
            }
        }
        if let Some(of) = weekday(first) {
            self.day(if self.plan.repeat == Repeat::Weekly { weekly(of) } else { ahead(of) }, true);
            return 1;
        }
        // `2 часа` is how long it is.
        let joined = length(first).map(|l| (l, 1));
        let apart = || Some((number(first)?.checked_mul(unit(word(1))?)?, 2));
        if let Some((long, taken)) = joined.or_else(apart).filter(|(l, _)| *l < DAY) {
            self.plan.long = long;
            return taken;
        }
        0
    }

    fn until(&mut self, end: i32) {
        self.plan.long = (end - self.plan.minute.unwrap_or(0)).rem_euclid(DAY);
    }
}

/// Reads a line. Without a day of its own it is of `of`, if there is one.
pub fn read(line: &str, today: Date, of: Option<Date>) -> Plan {
    let (line, place) = line.split_once(" @").map_or((line, ""), |(l, p)| (l, p));
    let line = line.trim();
    let box_ = ["[]", "[ ]"].into_iter().find_map(|b| line.strip_prefix(b));
    let words: Vec<&str> = box_.unwrap_or(line).split_whitespace().collect();
    let mut reader = Reader { plan: Plan { place: place.trim().to_owned(), ..Plan::default() }, today, year: false, last: true, minded: false, todo: box_.is_some() };
    let mut title: Vec<&str> = Vec::new();
    let mut at = 0;
    while at < words.len() {
        match reader.take(&words[at..]) {
            0 => {
                title.push(words[at]);
                at += 1;
            }
            taken => at += taken,
        }
    }
    let Reader { mut plan, year, last, minded, todo, .. } = reader;
    plan.title = title.join(" ");
    match plan.kind {
        Kind::Birthday => {
            plan.yearless = !year;
            // The hour of a birth is nobody's business.
            (plan.minute, plan.long, plan.repeat, plan.last, plan.days) = (None, 0, Repeat::Never, None, 1);
            plan.day = plan.day.or(of).or(Some(today));
        }
        Kind::Shifts => {
            // A schedule may go already, so without a year the nearest day is meant.
            let near = |day: Date| {
                let away = day.duration_since(today).as_hours() / 24;
                let years: i64 = if away > 182 { -1 } else { i64::from(away < -182) };
                if year { day } else { day.saturating_add(years.years()) }
            };
            plan.day = plan.day.map(near).or(of).or(Some(today));
        }
        _ => {
            let timed = plan.minute.is_some() || plan.repeat != Repeat::Never;
            if plan.day.is_none() {
                plan.day = of.filter(|_| !todo).or(timed.then_some(today));
            }
            if todo || plan.day.is_none() {
                plan.kind = Kind::Todo;
                (plan.repeat, plan.last, plan.long, plan.days) = (Repeat::Never, None, 0, 1);
            }
            // Without a year the next one is meant.
            if let Some(day) = plan.day.filter(|d| !year && *d < today && plan.repeat == Repeat::Never && of != Some(*d)) {
                plan.day = day.checked_add(1.year()).ok();
            }
        }
    }
    if let (Some(first), Some(end)) = (plan.day, plan.last)
        && !last
        && end < first
    {
        plan.last = end.checked_add(1.year()).ok();
    }
    if !minded {
        plan.remind = plan.usual();
    }
    plan.remind.sort_unstable_by(|a, b| b.cmp(a));
    plan.remind.dedup();
    plan
}

/// `1w`, `2h`.
pub fn before(minutes: i32) -> String {
    match minutes {
        m if m > 0 && m % (7 * DAY) == 0 => format!("{}w", m / (7 * DAY)),
        m if m > 0 && m % DAY == 0 => format!("{}d", m / DAY),
        m if m > 0 && m % 60 == 0 => format!("{}h", m / 60),
        m => {
            let part = |n: i32, unit: &str| if n > 0 { format!("{n}{unit}") } else { String::new() };
            let told = [part(m / DAY, "d"), part(m % DAY / 60, "h"), part(m % 60, "m")].concat();
            if told.is_empty() { "0m".into() } else { told }
        }
    }
}

pub fn hour(minute: i32) -> String {
    format!("{:02}:{:02}", minute.rem_euclid(DAY) / 60, minute.rem_euclid(60))
}

fn short(day: Date) -> String {
    format!("{:02}.{:02}.{:04}", day.day(), day.month(), day.year())
}

/// The line that is read back as this plan.
#[cfg(test)]
pub fn write(plan: &Plan) -> String {
    let mut parts = Vec::new();
    match plan.kind {
        Kind::Todo => parts.push("[]".to_owned()),
        Kind::Birthday => parts.push("bday".to_owned()),
        _ => {}
    }
    parts.push(plan.title.clone());
    if plan.kind == Kind::Shifts {
        parts.push(format!("{}/{}", plan.on, plan.off));
    }
    if let Some(day) = plan.day {
        parts.push(match plan.kind {
            Kind::Birthday if plan.yearless => short(day)[..5].to_owned(),
            _ if plan.days > 1 => format!("{}-{}", short(day), short(day.saturating_add((plan.days - 1).days()))),
            _ => short(day),
        });
    }
    if let Some(minute) = plan.minute {
        parts.push(if plan.long > 0 { format!("{}-{}", hour(minute), hour(minute + plan.long)) } else { hour(minute) });
    }
    let repeat = match plan.repeat {
        Repeat::Never => "",
        Repeat::Daily => "daily",
        Repeat::Weekly => "weekly",
        Repeat::Monthly => "monthly",
        Repeat::Yearly => "yearly",
    };
    parts.push(repeat.to_owned());
    if let Some(last) = plan.last {
        parts.push(format!("until {}", short(last)));
    }
    if plan.remind != plan.usual() {
        parts.extend(plan.remind.iter().map(|m| format!("!{}", before(*m))));
        if plan.remind.is_empty() {
            parts.push("!-".to_owned());
        }
    }
    if !plan.place.is_empty() {
        parts.push(format!("@{}", plan.place));
    }
    parts.retain(|p| !p.is_empty());
    parts.join(" ")
}

/// What was understood, in words: when it is, and when it reminds.
pub fn tell(plan: &Plan) -> [String; 2] {
    let name = |day: Date| format!("{}, {} {} {}", &WEEKDAYS[day.weekday().to_monday_zero_offset() as usize][..3], day.day(), MONTHS[day.month() as usize - 1], day.year());
    let hours = plan.minute.map(|m| if plan.long > 0 { format!(", {} - {}", hour(m), hour(m + plan.long)) } else { format!(", {}", hour(m)) }).unwrap_or_default();
    let last = plan.last.map(|d| format!(" until {}", short(d))).unwrap_or_default();
    let when = match (plan.kind, plan.day) {
        (_, None) => "To do, some day".to_owned(),
        (Kind::Todo, Some(day)) => format!("To do: {}{hours}", name(day)),
        (Kind::Birthday, Some(day)) if plan.yearless => format!("Birthday: {} {}", day.day(), MONTHS[day.month() as usize - 1]),
        (Kind::Birthday, Some(day)) => format!("Birthday: {} {} {}", day.day(), MONTHS[day.month() as usize - 1], day.year()),
        (Kind::Shifts, Some(day)) => format!("{} on, {} off from {}{hours}{last}", plan.on, plan.off, short(day)),
        (Kind::Event, Some(day)) if plan.days > 1 => format!("{} days from {}", plan.days, name(day)),
        (Kind::Event, Some(day)) => {
            let again = match plan.repeat {
                Repeat::Never => "",
                Repeat::Daily => "Every day from ",
                Repeat::Weekly => "Every week from ",
                Repeat::Monthly => "Every month from ",
                Repeat::Yearly => "Every year from ",
            };
            format!("{again}{}{hours}{last}", name(day))
        }
    };
    let bells: Vec<String> = plan.remind.iter().map(|m| if *m == 0 { "at once".to_owned() } else { before(*m) }).collect();
    let bells = match (bells.is_empty(), plan.minute) {
        (true, _) => "No reminders".to_owned(),
        (false, Some(_)) => format!("Reminds {} before", bells.join(", ")).replace("at once before", "at once"),
        (false, None) => format!("Reminds at 9:00, {} before", bells.join(", ")).replace("at once before", "on the day").replace("at once", "on the day"),
    };
    [when, bells]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    /// Monday.
    fn plan(line: &str) -> Plan {
        read(line, day("2026-12-28"), None)
    }

    fn seen(line: &str) -> (String, String, Option<i32>, i32) {
        let plan = plan(line);
        (plan.title, plan.day.map(|d| d.to_string()).unwrap_or_default(), plan.minute, plan.long)
    }

    fn is(title: &str, day: &str, minute: Option<i32>, long: i32) -> (String, String, Option<i32>, i32) {
        (title.into(), day.into(), minute, long)
    }

    #[test]
    fn days_and_hours_are_understood() {
        assert_eq!(seen("врач 14 января 15:00"), is("врач", "2027-01-14", Some(900), 0));
        assert_eq!(seen("завтра в 18:30 зубной"), is("зубной", "2026-12-29", Some(1110), 0));
        assert_eq!(seen("Ужин с мамой в пятницу в 19"), is("Ужин с мамой", "2027-01-01", Some(1140), 0));
        assert_eq!(seen("Dentist Jan 14 at 15:00 for 2 hours"), is("Dentist", "2027-01-14", Some(900), 120));
        assert_eq!(seen("Созвон 30.12 10:00-11:30"), is("Созвон", "2026-12-30", Some(600), 90));
        assert_eq!(seen("Встреча в понедельник"), is("Встреча", "2027-01-04", None, 0));
        assert_eq!(seen("оплатить налог через 2 недели"), is("оплатить налог", "2027-01-11", None, 0));
        assert_eq!(plan("Отпуск 01.07-14.07").days, 14);
        assert_eq!(plan("врач 14 января 15:00 @Клиника на Мира 5").place, "Клиника на Мира 5");
    }

    #[test]
    fn words_that_only_look_like_days_stay_words() {
        assert_eq!(seen("поставить Python 3.12"), is("поставить Python 3.12", "", None, 0));
        assert_eq!(seen("купить 2 кабеля на стол"), is("купить 2 кабеля на стол", "", None, 0));
        assert_eq!(seen("мама просила позвонить"), is("мама просила позвонить", "", None, 0));
        assert_eq!(plan("купить кабель").kind, Kind::Todo);
    }

    #[test]
    fn the_kinds_are_understood() {
        let born = plan("др Маша 3 мая 1995");
        assert_eq!((born.kind, born.title.as_str(), born.day, born.yearless), (Kind::Birthday, "Маша", Some(day("1995-05-03")), false));
        assert!(plan("день рождения Пети 03.05").yearless);
        let work = plan("Работа 2/2 с 5 января 2027 09:00-21:00");
        assert_eq!((work.kind, work.on, work.off, work.day, work.minute, work.long), (Kind::Shifts, 2, 2, Some(day("2027-01-05")), Some(540), 720));
        let night = plan("Смена 1/3 21:00-09:00");
        assert_eq!((night.long, night.day), (720, Some(day("2026-12-28"))));
        let sport = plan("Зал каждую среду 19:00 !30m");
        assert_eq!((sport.repeat, sport.day, sport.remind), (Repeat::Weekly, Some(day("2026-12-30")), vec![30]));
        let todo = plan("[] отчёт завтра");
        assert_eq!((todo.kind, todo.day), (Kind::Todo, Some(day("2026-12-29"))));
        assert_eq!(read("стрижка 15:00", day("2026-12-28"), Some(day("2027-02-02"))).day, Some(day("2027-02-02")));
    }

    #[test]
    fn a_line_comes_back_as_the_same_plan() {
        for line in [
            "врач 14 января 15:00 @Клиника", "др Маша 3 мая 1995", "др Петя 03.05", "Работа 2/2 с 5 января 2027 09:00-21:00", "Смена 1/3 21:00-09:00 !1d",
            "Зал каждую среду 19:00 !30m до 01.06.2027", "[] отчёт завтра !-", "купить кабель", "Отпуск 01.07.2027-14.07.2027", "Аренда 05.01.2027 monthly !1w !0",
        ] {
            let first = plan(line);
            assert_eq!(plan(&write(&first)), first, "{line}: {}", write(&first));
        }
    }

    /// What the README shows.
    #[test]
    fn the_examples_are_read() {
        let of = |line: &str| {
            let p = read(line, day("2026-12-28"), None);
            (p.kind, p.title, p.day.map(|d| d.to_string()).unwrap_or_default(), p.minute, p.long, p.place)
        };
        let is = |kind, title: &str, day: &str, minute, long, place: &str| (kind, title.to_owned(), day.to_owned(), minute, long, place.to_owned());
        assert_eq!(of("doctor 14 january 15:00 @ Main street 5"), is(Kind::Event, "doctor", "2027-01-14", Some(900), 0, "Main street 5"));
        assert_eq!(of("врач 14 января 15:00"), is(Kind::Event, "врач", "2027-01-14", Some(900), 0, ""));
        assert_eq!(of("gym every week monday 19:00-20:30 until 01.06"), is(Kind::Event, "gym", "2026-12-28", Some(1140), 90, ""));
        assert_eq!(of("bday Masha 03.05.1995"), is(Kind::Birthday, "Masha", "1995-05-03", None, 0, ""));
        assert_eq!(of("Work 2/2 05.01 09:00-21:00"), is(Kind::Shifts, "Work", "2027-01-05", Some(540), 720, ""));
        assert_eq!(of("[] pay the rent friday"), is(Kind::Todo, "pay the rent", "2027-01-01", None, 0, ""));
        assert_eq!(of("buy a cable"), is(Kind::Todo, "buy a cable", "", None, 0, ""));
        let gym = read("gym every week monday 19:00-20:30 until 01.06", day("2026-12-28"), None);
        assert_eq!((gym.repeat, gym.last), (Repeat::Weekly, Some(day("2027-06-01"))));
        assert_eq!(read("Work 2/2 27.12", day("2027-01-03"), None).day, Some(day("2026-12-27")));
    }
}
