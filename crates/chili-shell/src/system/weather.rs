//! The weather of a city, from Open-Meteo: it asks for no key. It is read only while a widget shows it.

use std::time::Duration;

use anyhow::{Context, Result};
use jiff::{Timestamp, tz::TimeZone};
use serde::Deserialize;

use super::{
    cities::{self, City},
    web::curl,
};

/// The weather is good for so long.
pub const FRESH: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Clone, PartialEq)]
pub struct Now {
    pub heat: f32,
    pub feels: f32,
    pub damp: f32,
    /// In kilometres an hour.
    pub wind: f32,
    pub code: u32,
    pub light: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hour {
    /// Seconds since 1970, as in all of these.
    pub at: i64,
    pub heat: f32,
    pub code: u32,
    pub light: bool,
    /// How likely it rains or snows, in percent.
    pub rain: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Day {
    /// Its midnight there.
    pub at: i64,
    pub low: f32,
    pub high: f32,
    pub code: u32,
    pub rain: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub now: Now,
    /// How far the clocks there are from UTC, in seconds.
    pub offset: i64,
    pub hours: Vec<Hour>,
    pub days: Vec<Day>,
}

/// By what the weather of a city is kept.
pub fn key(city: &City) -> String {
    format!("{}|{}", city.name, city.zone)
}

/// The icon and the name of a weather code of the WMO.
pub fn sky(code: u32, light: bool) -> (&'static str, &'static str) {
    match code {
        0 => (if light { "sunny" } else { "bedtime" }, "Clear"),
        1 | 2 => (if light { "partly_cloudy_day" } else { "partly_cloudy_night" }, "Some clouds"),
        3 => ("cloud", "Clouds"),
        45..=48 => ("foggy", "Fog"),
        51..=57 => ("rainy", "Drizzle"),
        61..=67 => ("rainy", "Rain"),
        71..=77 | 85 | 86 => ("weather_snowy", "Snow"),
        80..=82 => ("rainy", "Showers"),
        95..=99 => ("thunderstorm", "Storm"),
        _ => ("cloud", ""),
    }
}

#[derive(Deserialize)]
struct Places {
    #[serde(default)]
    results: Vec<Place>,
}

#[derive(Deserialize)]
struct Place {
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    timezone: String,
}

/// Of the cities with one name, the one in the wanted zone. The net may call the zone by another
/// name, so the same time will do.
fn choose(places: Vec<Place>, zone: &str) -> Option<Place> {
    let now = Timestamp::now();
    let offset = |name: &str| TimeZone::get(name).ok().map(|z| z.to_offset(now));
    let wanted = offset(zone);
    let at = places.iter().position(|p| p.timezone == zone).or_else(|| places.iter().position(|p| wanted.is_some() && offset(&p.timezone) == wanted))?;
    places.into_iter().nth(at)
}

#[derive(Deserialize)]
struct Told {
    utc_offset_seconds: i64,
    current: ToldNow,
    hourly: ToldHours,
    daily: ToldDays,
}

#[derive(Deserialize)]
struct ToldNow {
    temperature_2m: f32,
    apparent_temperature: f32,
    relative_humidity_2m: f32,
    wind_speed_10m: f32,
    weather_code: u32,
    is_day: u32,
}

#[derive(Deserialize)]
struct ToldHours {
    time: Vec<i64>,
    temperature_2m: Vec<Option<f32>>,
    weather_code: Vec<Option<u32>>,
    precipitation_probability: Vec<Option<f32>>,
    is_day: Vec<Option<u32>>,
}

#[derive(Deserialize)]
struct ToldDays {
    time: Vec<i64>,
    weather_code: Vec<Option<u32>>,
    temperature_2m_max: Vec<Option<f32>>,
    temperature_2m_min: Vec<Option<f32>>,
    precipitation_probability_max: Vec<Option<f32>>,
}

fn parse(text: &[u8]) -> Result<Report> {
    /// What is not told of an hour or a day is nothing.
    fn at<T: Copy>(row: &[Option<T>], i: usize) -> Option<T> {
        row.get(i).copied().flatten()
    }
    let told: Told = serde_json::from_slice(text).context("the answer is not a forecast")?;
    let (now, hours, days) = (told.current, told.hourly, told.daily);
    Ok(Report {
        now: Now {
            heat: now.temperature_2m,
            feels: now.apparent_temperature,
            damp: now.relative_humidity_2m,
            wind: now.wind_speed_10m,
            code: now.weather_code,
            light: now.is_day != 0,
        },
        offset: told.utc_offset_seconds,
        hours: (0..hours.time.len())
            .filter_map(|i| {
                Some(Hour {
                    at: hours.time[i],
                    heat: at(&hours.temperature_2m, i)?,
                    code: at(&hours.weather_code, i)?,
                    light: at(&hours.is_day, i) != Some(0),
                    rain: at(&hours.precipitation_probability, i).unwrap_or(0.0),
                })
            })
            .collect(),
        days: (0..days.time.len())
            .filter_map(|i| {
                Some(Day {
                    at: days.time[i],
                    low: at(&days.temperature_2m_min, i)?,
                    high: at(&days.temperature_2m_max, i)?,
                    code: at(&days.weather_code, i)?,
                    rain: at(&days.precipitation_probability_max, i).unwrap_or(0.0),
                })
            })
            .collect(),
    })
}

/// Asks where a city is that is not known here.
fn find(city: &City) -> Result<[f64; 2]> {
    let name = format!("name={}", city.name);
    let places = curl(&["--max-time", "20", "-G", "--data-urlencode", &name, "https://geocoding-api.open-meteo.com/v1/search?count=20&language=en"])?;
    let places: Places = serde_json::from_slice(&places)?;
    let place = choose(places.results, &city.zone).context("the weather service does not know this city")?;
    Ok([place.latitude, place.longitude])
}

/// Reads the weather of a city. It takes a while, so not on the thread of the screen.
pub fn read(city: &City) -> Result<Report> {
    let [latitude, longitude] = match cities::place(city) {
        Some(place) => place.map(f64::from),
        None => find(city)?,
    };
    let address = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&timezone=auto&timeformat=unixtime&forecast_days=8&forecast_hours=26\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day\
         &hourly=temperature_2m,weather_code,precipitation_probability,is_day\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max",
        latitude, longitude
    );
    parse(&curl(&["--max-time", "20", &address])?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &str = r#"{"utc_offset_seconds":3600,
        "current":{"time":1798128000,"temperature_2m":-0.3,"apparent_temperature":-5.0,"weather_code":3,"wind_speed_10m":5.2,"relative_humidity_2m":79,"is_day":0},
        "hourly":{"time":[1798128000,1798131600],"temperature_2m":[8.8,null],"weather_code":[3,null],"precipitation_probability":[null,8],"is_day":[0,0]},
        "daily":{"time":[1798066800],"weather_code":[80],"temperature_2m_max":[9.4],"temperature_2m_min":[5.5],"precipitation_probability_max":[100]}}"#;

    #[test]
    fn a_forecast_is_read_with_its_holes() {
        let report = parse(ANSWER.as_bytes()).unwrap();
        assert_eq!((report.now.code, report.now.light, report.offset), (3, false, 3600));
        assert_eq!(report.hours, [Hour { at: 1_798_128_000, heat: 8.8, code: 3, light: false, rain: 0.0 }]);
        assert_eq!((report.days.len(), report.days[0].rain), (1, 100.0));
        assert!(parse(br#"{"error":true}"#).is_err());
    }

    #[test]
    fn the_city_is_the_one_in_the_zone() {
        let place = |latitude, zone: &str| Place { latitude, longitude: 0.0, timezone: zone.into() };
        let of = |zone: &str| choose(vec![place(1.0, "Europe/Madrid"), place(2.0, "America/Argentina/Cordoba"), place(3.0, "Europe/Kyiv")], zone).map(|p| p.latitude);
        assert_eq!(of("America/Argentina/Cordoba"), Some(2.0));
        assert_eq!(of("Europe/Kiev"), Some(3.0));
        assert_eq!(of("Asia/Tokyo"), None);
    }

    #[test]
    #[ignore = "asks the net"]
    fn the_net_answers() {
        for (name, zone) in [("Токио", "Asia/Tokyo"), ("Бразилиа", "America/Sao_Paulo"), ("Bangalore", "Asia/Kolkata"), ("Гоа", "Asia/Kolkata"), ("Buenos Aires", "America/Argentina/Buenos_Aires")] {
            let report = read(&City { name: name.into(), zone: zone.into() }).unwrap();
            assert!(report.hours.len() == 26 && report.days.len() == 8, "{name}");
        }
    }
}
