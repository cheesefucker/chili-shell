//! Cities and their time zones: the names of the zones themselves, and large cities that have
//! none of their own, also in Russian.

use std::sync::OnceLock;

use jiff::tz::TimeZone;

use super::places::PLACES;

#[derive(Debug, Clone, PartialEq)]
pub struct City {
    pub name: String,
    pub zone: String,
}

/// The names of a city, and its zone.
const KNOWN: &[(&str, &str, &str)] = &[
    ("Amsterdam", "Амстердам", "Europe/Amsterdam"),
    ("Athens", "Афины", "Europe/Athens"),
    ("Barcelona", "Барселона", "Europe/Madrid"),
    ("Belgrade", "Белград", "Europe/Belgrade"),
    ("Berlin", "Берлин", "Europe/Berlin"),
    ("Bern", "Берн", "Europe/Zurich"),
    ("Birmingham", "Бирмингем", "Europe/London"),
    ("Bratislava", "Братислава", "Europe/Bratislava"),
    ("Brussels", "Брюссель", "Europe/Brussels"),
    ("Bucharest", "Бухарест", "Europe/Bucharest"),
    ("Budapest", "Будапешт", "Europe/Budapest"),
    ("Chisinau", "Кишинёв", "Europe/Chisinau"),
    ("Cologne", "Кёльн", "Europe/Berlin"),
    ("Copenhagen", "Копенгаген", "Europe/Copenhagen"),
    ("Dublin", "Дублин", "Europe/Dublin"),
    ("Edinburgh", "Эдинбург", "Europe/London"),
    ("Florence", "Флоренция", "Europe/Rome"),
    ("Frankfurt", "Франкфурт", "Europe/Berlin"),
    ("Geneva", "Женева", "Europe/Zurich"),
    ("Hamburg", "Гамбург", "Europe/Berlin"),
    ("Helsinki", "Хельсинки", "Europe/Helsinki"),
    ("Istanbul", "Стамбул", "Europe/Istanbul"),
    ("Krakow", "Краков", "Europe/Warsaw"),
    ("Kyiv", "Киев", "Europe/Kiev"),
    ("Kharkiv", "Харьков", "Europe/Kiev"),
    ("Lisbon", "Лиссабон", "Europe/Lisbon"),
    ("Ljubljana", "Любляна", "Europe/Ljubljana"),
    ("London", "Лондон", "Europe/London"),
    ("Luxembourg", "Люксембург", "Europe/Luxembourg"),
    ("Lviv", "Львов", "Europe/Kiev"),
    ("Lyon", "Лион", "Europe/Paris"),
    ("Madrid", "Мадрид", "Europe/Madrid"),
    ("Manchester", "Манчестер", "Europe/London"),
    ("Milan", "Милан", "Europe/Rome"),
    ("Minsk", "Минск", "Europe/Minsk"),
    ("Monaco", "Монако", "Europe/Monaco"),
    ("Munich", "Мюнхен", "Europe/Berlin"),
    ("Naples", "Неаполь", "Europe/Rome"),
    ("Nicosia", "Никосия", "Asia/Nicosia"),
    ("Odesa", "Одесса", "Europe/Kiev"),
    ("Oslo", "Осло", "Europe/Oslo"),
    ("Paris", "Париж", "Europe/Paris"),
    ("Podgorica", "Подгорица", "Europe/Podgorica"),
    ("Porto", "Порту", "Europe/Lisbon"),
    ("Prague", "Прага", "Europe/Prague"),
    ("Reykjavik", "Рейкьявик", "Atlantic/Reykjavik"),
    ("Riga", "Рига", "Europe/Riga"),
    ("Rome", "Рим", "Europe/Rome"),
    ("Sarajevo", "Сараево", "Europe/Sarajevo"),
    ("Sofia", "София", "Europe/Sofia"),
    ("Stockholm", "Стокгольм", "Europe/Stockholm"),
    ("Tallinn", "Таллин", "Europe/Tallinn"),
    ("Valencia", "Валенсия", "Europe/Madrid"),
    ("Vienna", "Вена", "Europe/Vienna"),
    ("Vilnius", "Вильнюс", "Europe/Vilnius"),
    ("Warsaw", "Варшава", "Europe/Warsaw"),
    ("Zagreb", "Загреб", "Europe/Zagreb"),
    ("Zurich", "Цюрих", "Europe/Zurich"),
    ("Moscow", "Москва", "Europe/Moscow"),
    ("Saint Petersburg", "Санкт-Петербург", "Europe/Moscow"),
    ("Kaliningrad", "Калининград", "Europe/Kaliningrad"),
    ("Kazan", "Казань", "Europe/Moscow"),
    ("Nizhny Novgorod", "Нижний Новгород", "Europe/Moscow"),
    ("Rostov-on-Don", "Ростов-на-Дону", "Europe/Moscow"),
    ("Krasnodar", "Краснодар", "Europe/Moscow"),
    ("Sochi", "Сочи", "Europe/Moscow"),
    ("Voronezh", "Воронеж", "Europe/Moscow"),
    ("Volgograd", "Волгоград", "Europe/Volgograd"),
    ("Samara", "Самара", "Europe/Samara"),
    ("Saratov", "Саратов", "Europe/Saratov"),
    ("Yekaterinburg", "Екатеринбург", "Asia/Yekaterinburg"),
    ("Chelyabinsk", "Челябинск", "Asia/Yekaterinburg"),
    ("Ufa", "Уфа", "Asia/Yekaterinburg"),
    ("Perm", "Пермь", "Asia/Yekaterinburg"),
    ("Tyumen", "Тюмень", "Asia/Yekaterinburg"),
    ("Omsk", "Омск", "Asia/Omsk"),
    ("Novosibirsk", "Новосибирск", "Asia/Novosibirsk"),
    ("Tomsk", "Томск", "Asia/Tomsk"),
    ("Barnaul", "Барнаул", "Asia/Barnaul"),
    ("Krasnoyarsk", "Красноярск", "Asia/Krasnoyarsk"),
    ("Irkutsk", "Иркутск", "Asia/Irkutsk"),
    ("Yakutsk", "Якутск", "Asia/Yakutsk"),
    ("Khabarovsk", "Хабаровск", "Asia/Vladivostok"),
    ("Vladivostok", "Владивосток", "Asia/Vladivostok"),
    ("Magadan", "Магадан", "Asia/Magadan"),
    ("Petropavlovsk-Kamchatsky", "Петропавловск-Камчатский", "Asia/Kamchatka"),
    ("Almaty", "Алматы", "Asia/Almaty"),
    ("Astana", "Астана", "Asia/Almaty"),
    ("Ashgabat", "Ашхабад", "Asia/Ashgabat"),
    ("Baku", "Баку", "Asia/Baku"),
    ("Bishkek", "Бишкек", "Asia/Bishkek"),
    ("Dushanbe", "Душанбе", "Asia/Dushanbe"),
    ("Samarkand", "Самарканд", "Asia/Samarkand"),
    ("Tashkent", "Ташкент", "Asia/Tashkent"),
    ("Tbilisi", "Тбилиси", "Asia/Tbilisi"),
    ("Batumi", "Батуми", "Asia/Tbilisi"),
    ("Yerevan", "Ереван", "Asia/Yerevan"),
    ("Abu Dhabi", "Абу-Даби", "Asia/Dubai"),
    ("Dubai", "Дубай", "Asia/Dubai"),
    ("Doha", "Доха", "Asia/Qatar"),
    ("Riyadh", "Эр-Рияд", "Asia/Riyadh"),
    ("Jerusalem", "Иерусалим", "Asia/Jerusalem"),
    ("Tel Aviv", "Тель-Авив", "Asia/Tel_Aviv"),
    ("Beirut", "Бейрут", "Asia/Beirut"),
    ("Baghdad", "Багдад", "Asia/Baghdad"),
    ("Tehran", "Тегеран", "Asia/Tehran"),
    ("Kabul", "Кабул", "Asia/Kabul"),
    ("Karachi", "Карачи", "Asia/Karachi"),
    ("Islamabad", "Исламабад", "Asia/Karachi"),
    ("Delhi", "Дели", "Asia/Kolkata"),
    ("Mumbai", "Мумбаи", "Asia/Kolkata"),
    ("Bangalore", "Бангалор", "Asia/Kolkata"),
    ("Goa", "Гоа", "Asia/Kolkata"),
    ("Kolkata", "Калькутта", "Asia/Kolkata"),
    ("Chennai", "Ченнаи", "Asia/Kolkata"),
    ("Colombo", "Коломбо", "Asia/Colombo"),
    ("Kathmandu", "Катманду", "Asia/Kathmandu"),
    ("Dhaka", "Дакка", "Asia/Dhaka"),
    ("Bangkok", "Бангкок", "Asia/Bangkok"),
    ("Phuket", "Пхукет", "Asia/Bangkok"),
    ("Hanoi", "Ханой", "Asia/Bangkok"),
    ("Ho Chi Minh City", "Хошимин", "Asia/Ho_Chi_Minh"),
    ("Phnom Penh", "Пномпень", "Asia/Phnom_Penh"),
    ("Kuala Lumpur", "Куала-Лумпур", "Asia/Kuala_Lumpur"),
    ("Singapore", "Сингапур", "Asia/Singapore"),
    ("Jakarta", "Джакарта", "Asia/Jakarta"),
    ("Bali", "Бали", "Asia/Makassar"),
    ("Manila", "Манила", "Asia/Manila"),
    ("Hong Kong", "Гонконг", "Asia/Hong_Kong"),
    ("Beijing", "Пекин", "Asia/Shanghai"),
    ("Shanghai", "Шанхай", "Asia/Shanghai"),
    ("Shenzhen", "Шэньчжэнь", "Asia/Shanghai"),
    ("Guangzhou", "Гуанчжоу", "Asia/Shanghai"),
    ("Taipei", "Тайбэй", "Asia/Taipei"),
    ("Seoul", "Сеул", "Asia/Seoul"),
    ("Pyongyang", "Пхеньян", "Asia/Pyongyang"),
    ("Tokyo", "Токио", "Asia/Tokyo"),
    ("Osaka", "Осака", "Asia/Tokyo"),
    ("Kyoto", "Киото", "Asia/Tokyo"),
    ("Ulaanbaatar", "Улан-Батор", "Asia/Ulaanbaatar"),
    ("Sydney", "Сидней", "Australia/Sydney"),
    ("Canberra", "Канберра", "Australia/Sydney"),
    ("Melbourne", "Мельбурн", "Australia/Melbourne"),
    ("Brisbane", "Брисбен", "Australia/Brisbane"),
    ("Perth", "Перт", "Australia/Perth"),
    ("Adelaide", "Аделаида", "Australia/Adelaide"),
    ("Auckland", "Окленд", "Pacific/Auckland"),
    ("Wellington", "Веллингтон", "Pacific/Auckland"),
    ("Honolulu", "Гонолулу", "Pacific/Honolulu"),
    ("Cairo", "Каир", "Africa/Cairo"),
    ("Casablanca", "Касабланка", "Africa/Casablanca"),
    ("Tunis", "Тунис", "Africa/Tunis"),
    ("Algiers", "Алжир", "Africa/Algiers"),
    ("Lagos", "Лагос", "Africa/Lagos"),
    ("Accra", "Аккра", "Africa/Accra"),
    ("Dakar", "Дакар", "Africa/Dakar"),
    ("Nairobi", "Найроби", "Africa/Nairobi"),
    ("Addis Ababa", "Аддис-Абеба", "Africa/Addis_Ababa"),
    ("Cape Town", "Кейптаун", "Africa/Johannesburg"),
    ("Johannesburg", "Йоханнесбург", "Africa/Johannesburg"),
    ("New York", "Нью-Йорк", "America/New_York"),
    ("Washington", "Вашингтон", "America/New_York"),
    ("Boston", "Бостон", "America/New_York"),
    ("Philadelphia", "Филадельфия", "America/New_York"),
    ("Miami", "Майами", "America/New_York"),
    ("Atlanta", "Атланта", "America/New_York"),
    ("Detroit", "Детройт", "America/Detroit"),
    ("Chicago", "Чикаго", "America/Chicago"),
    ("Houston", "Хьюстон", "America/Chicago"),
    ("Dallas", "Даллас", "America/Chicago"),
    ("Austin", "Остин", "America/Chicago"),
    ("Denver", "Денвер", "America/Denver"),
    ("Phoenix", "Финикс", "America/Phoenix"),
    ("Los Angeles", "Лос-Анджелес", "America/Los_Angeles"),
    ("San Francisco", "Сан-Франциско", "America/Los_Angeles"),
    ("San Diego", "Сан-Диего", "America/Los_Angeles"),
    ("Las Vegas", "Лас-Вегас", "America/Los_Angeles"),
    ("Seattle", "Сиэтл", "America/Los_Angeles"),
    ("Anchorage", "Анкоридж", "America/Anchorage"),
    ("Toronto", "Торонто", "America/Toronto"),
    ("Ottawa", "Оттава", "America/Toronto"),
    ("Montreal", "Монреаль", "America/Toronto"),
    ("Vancouver", "Ванкувер", "America/Vancouver"),
    ("Calgary", "Калгари", "America/Edmonton"),
    ("Mexico City", "Мехико", "America/Mexico_City"),
    ("Cancun", "Канкун", "America/Cancun"),
    ("Havana", "Гавана", "America/Havana"),
    ("Panama", "Панама", "America/Panama"),
    ("Bogota", "Богота", "America/Bogota"),
    ("Caracas", "Каракас", "America/Caracas"),
    ("Lima", "Лима", "America/Lima"),
    ("Santiago", "Сантьяго", "America/Santiago"),
    ("Asuncion", "Асунсьон", "America/Asuncion"),
    ("Montevideo", "Монтевидео", "America/Montevideo"),
    ("Buenos Aires", "Буэнос-Айрес", "America/Argentina/Buenos_Aires"),
    ("Cordoba", "Кордова", "America/Argentina/Cordoba"),
    ("Mendoza", "Мендоса", "America/Argentina/Mendoza"),
    ("Sao Paulo", "Сан-Паулу", "America/Sao_Paulo"),
    ("Rio de Janeiro", "Рио-де-Жанейро", "America/Sao_Paulo"),
    ("Brasilia", "Бразилиа", "America/Sao_Paulo"),
];

struct Entry {
    name: String,
    /// What it is looked for by, small and plain.
    keys: Vec<String>,
    zone: String,
    /// It is in the list above, so it is likely the one that is meant.
    known: bool,
}

/// Small letters without marks that one may leave out.
fn plain(text: &str) -> String {
    text.trim().to_lowercase().replace('ё', "е").replace(['-', '_'], " ")
}

fn all() -> &'static [Entry] {
    static ALL: OnceLock<Vec<Entry>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = Vec::new();
        for (name, russian, zone) in KNOWN {
            for shown in [name, russian] {
                all.push(Entry { name: (*shown).to_owned(), keys: vec![plain(shown)], zone: (*zone).to_owned(), known: true });
            }
        }
        for zone in jiff::tz::db().available() {
            let zone = zone.to_string();
            // The others are no cities.
            let Some((area, city)) = zone.split_once('/') else { continue };
            if !matches!(area, "Africa" | "America" | "Antarctica" | "Arctic" | "Asia" | "Atlantic" | "Australia" | "Europe" | "Indian" | "Pacific") {
                continue;
            }
            let name = city.rsplit('/').next().unwrap_or(city).replace('_', " ");
            let key = plain(&name);
            if !all.iter().any(|e: &Entry| e.keys[0] == key) {
                all.push(Entry { name, keys: vec![key, plain(&zone)], zone, known: false });
            }
        }
        all
    })
}

/// Cities by the beginning of their name, and then by the beginning of its other words.
pub fn find(text: &str, most: usize) -> Vec<City> {
    let wanted = plain(text);
    if wanted.is_empty() {
        return Vec::new();
    }
    let rank = |entry: &Entry| {
        entry
            .keys
            .iter()
            .filter_map(|key| match key {
                key if *key == wanted => Some(0),
                key if key.starts_with(&wanted) => Some(1),
                key if key.contains(&format!(" {wanted}")) => Some(2),
                _ => None,
            })
            .min()
    };
    let mut found: Vec<(i32, &Entry)> = all().iter().filter_map(|e| Some((rank(e)?, e))).collect();
    found.sort_by_key(|(rank, entry)| (!entry.known, *rank));
    found.into_iter().take(most).map(|(_, e)| City { name: e.name.clone(), zone: e.zone.clone() }).collect()
}

/// Cities in one line, as `Moscow|Europe/Moscow;Tokyo|Asia/Tokyo`.
pub fn listed(text: &str) -> Vec<City> {
    text.split(';').filter_map(|one| one.split_once('|')).map(|(name, zone)| City { name: name.into(), zone: zone.into() }).collect()
}

pub fn line(cities: &[City]) -> String {
    cities.iter().map(|c| format!("{}|{}", c.name, c.zone)).collect::<Vec<_>>().join(";")
}

/// Where a city is, in degrees to the north and to the east.
pub fn place(city: &City) -> Option<[f32; 2]> {
    let name = KNOWN.iter().find(|(_, russian, _)| *russian == city.name).map_or(city.name.as_str(), |(english, ..)| *english);
    let known = PLACES.iter().find(|(place, ..)| *place == name).map(|(_, north, east)| [*north, *east]);
    // The others are here for their zones, and the base of the zones knows where they are.
    known.or_else(|| std::fs::read_to_string("/usr/share/zoneinfo/zone.tab").ok().and_then(|table| zone_place(&table, &city.zone)))
}

fn zone_place(table: &str, zone: &str) -> Option<[f32; 2]> {
    let line = table.lines().find(|line| !line.starts_with('#') && line.split('\t').nth(2) == Some(zone))?;
    let text = line.split('\t').nth(1)?;
    // As +4230+00131 or +404251-0740023: degrees, minutes and maybe seconds.
    let (north, east) = text.split_at(text.rfind(['+', '-'])?);
    let read = |text: &str, degrees: usize| {
        let (sign, digits) = (if text.starts_with('-') { -1.0 } else { 1.0 }, text.get(1..)?);
        let whole: f32 = digits.get(..degrees)?.parse().ok()?;
        let minutes: f32 = digits.get(degrees..degrees + 2)?.parse().ok()?;
        Some(sign * (whole + minutes / 60.0))
    };
    Some([read(north, 2)?, read(east, 3)?])
}

/// The country by whose clock the computer is set, in two small letters.
pub fn country() -> Option<String> {
    let system = TimeZone::system();
    let table = std::fs::read_to_string("/usr/share/zoneinfo/zone.tab").ok()?;
    let line = table.lines().find(|line| !line.starts_with('#') && line.split('\t').nth(2) == system.iana_name())?;
    Some(line.split('\t').next()?.to_lowercase())
}

/// The city by which the clock of the computer is set, if it names one.
pub fn home() -> Option<&'static City> {
    static HOME: OnceLock<Option<City>> = OnceLock::new();
    HOME.get_or_init(|| {
        let system = TimeZone::system();
        let zone = system.iana_name()?;
        all().iter().find(|e| e.zone == zone && plain(zone).ends_with(&format!("/{}", e.keys[0]))).map(|e| City { name: e.name.clone(), zone: e.zone.clone() })
    })
    .as_ref()
}

pub fn zone(name: &str) -> Option<TimeZone> {
    if name.is_empty() { None } else { TimeZone::get(name).ok() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cities_are_found_in_two_languages() {
        for (text, name, zone) in [
            ("токио", "Токио", "Asia/Tokyo"),
            ("Tok", "Tokyo", "Asia/Tokyo"),
            ("нью йорк", "Нью-Йорк", "America/New_York"),
            ("кишинев", "Кишинёв", "Europe/Chisinau"),
            ("petersburg", "Saint Petersburg", "Europe/Moscow"),
            ("ushuaia", "Ushuaia", "America/Argentina/Ushuaia"),
        ] {
            assert_eq!(find(text, 5).first(), Some(&City { name: name.into(), zone: zone.into() }), "{text}");
        }
        assert!(find(" ", 5).is_empty() && find("qwerty", 5).is_empty());
    }

    #[test]
    fn a_list_of_cities_is_a_line() {
        let text = "Гоа|Asia/Kolkata;New York|America/New_York";
        assert_eq!(listed(text).len(), 2);
        assert_eq!(line(&listed(text)), text);
        assert!(listed("").is_empty() && listed("Tokyo").is_empty());
    }

    #[test]
    fn cities_have_their_places() {
        assert!(KNOWN.iter().all(|(name, ..)| PLACES.iter().any(|(place, ..)| place == name)));
        assert_eq!(place(&City { name: "Гоа".into(), zone: "Asia/Kolkata".into() }), Some([15.50, 73.83]));
        let table = "#c\nAD\t+4230+00131\tEurope/Andorra\nUS\t+404251-0740023\tAmerica/New_York\tEastern";
        assert_eq!(zone_place(table, "Europe/Andorra"), Some([42.5, 1.0 + 31.0 / 60.0]));
        assert_eq!(zone_place(table, "America/New_York"), Some([40.7, -74.0]));
        assert_eq!(zone_place(table, "Asia/Tokyo"), None);
    }

    #[test]
    fn every_city_has_a_zone() {
        for (name, _, zone) in KNOWN {
            assert!(super::zone(zone).is_some(), "{name}: {zone}");
        }
    }
}
