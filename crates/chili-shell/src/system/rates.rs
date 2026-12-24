//! What money is worth: that of states once a day from currency-api, coins at once from Binance.
//! None of them asks for a key.

use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

use anyhow::{Context, Result, bail};
use jiff::{Timestamp, ToSpan, tz::TimeZone};
use serde_json::Value;

use super::web::curl;

/// The most lines a widget has.
pub const MOST: usize = 6;
const DAYS: i64 = 7;
/// Coins are told every four hours.
const CANDLES: usize = 42;
/// A coin that is not traded any more keeps its last price for ever: older than this it is none.
const DEAD: i64 = 24 * 3600;

/// The money of states, so that it is not looked for among the coins.
const STATES: &str = "AED AFN ALL AMD ANG AOA ARS AUD AWG AZN BAM BBD BDT BGN BHD BIF BMD BND BOB BRL BSD BTN BWP BYN BZD CAD CDF CHF CLP CNH CNY COP CRC CUP CVE CZK DJF DKK DOP DZD EGP ERN ETB EUR FJD FKP GBP GEL GHS GIP GMD GNF GTQ GYD HKD HNL HRK HTG HUF IDR ILS INR IQD IRR ISK JMD JOD JPY KES KGS KHR KMF KPW KRW KWD KYD KZT LAK LBP LKR LRD LSL LYD MAD MDL MGA MKD MMK MNT MOP MRU MUR MVR MWK MXN MYR MZN NAD NGN NIO NOK NPR NZD OMR PAB PEN PGK PHP PKR PLN PYG QAR RON RSD RUB RWF SAR SBD SCR SDG SEK SGD SHP SLE SOS SRD SSP STN SVC SYP SZL THB TJS TMT TND TOP TRY TTD TWD TZS UAH UGX USD UYU UZS VES VND VUV WST XAF XAG XAU XCD XOF XPF YER ZAR ZMW ZWL";

#[derive(Debug, Clone, PartialEq)]
pub struct Quote {
    pub from: String,
    pub to: String,
    /// The last week, the oldest first and the present last. Nothing, if nobody knows this money.
    pub past: Vec<f64>,
}

impl Quote {
    pub fn now(&self) -> Option<f64> {
        self.past.last().copied()
    }

    /// In percent of what it was a week ago.
    pub fn change(&self) -> f64 {
        match (self.past.first(), self.past.last()) {
            (Some(first), Some(last)) if *first > 0.0 => (last / first - 1.0) * 100.0,
            _ => 0.0,
        }
    }
}

/// `btc/usd, eur` is BTC to USD and EUR to USD.
pub fn pairs(text: &str) -> Vec<(String, String)> {
    let mut all = Vec::new();
    for word in text.split([',', ';', ' ', '\n']).filter(|w| !w.is_empty()) {
        let (from, to) = word.split_once(['/', '-']).unwrap_or((word, "USD"));
        let (from, to) = (from.trim().to_uppercase(), to.trim().to_uppercase());
        let good = |name: &str| (2..=10).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric());
        if good(&from) && good(&to) && from != to && !all.contains(&(from.clone(), to.clone())) {
            all.push((from, to));
        }
    }
    all.truncate(MOST);
    all
}

/// How much of each money is a dollar, by small names.
type Table = HashMap<String, f64>;

fn table(text: &[u8]) -> Result<Table> {
    let value: Value = serde_json::from_slice(text)?;
    let all = value["usd"].as_object().context("the answer has no rates")?;
    Ok(all.iter().filter_map(|(name, much)| Some((name.clone(), much.as_f64().filter(|m| *m > 0.0)?))).collect())
}

fn daily(date: &str) -> Result<Table> {
    static PAST: OnceLock<Mutex<HashMap<String, Table>>> = OnceLock::new();
    let past = PAST.get_or_init(Default::default);
    if let Some(table) = past.lock().ok().and_then(|p| p.get(date).cloned()) {
        return Ok(table);
    }
    let first = format!("https://cdn.jsdelivr.net/npm/@fawazahmed0/currency-api@{date}/v1/currencies/usd.min.json");
    let second = format!("https://{date}.currency-api.pages.dev/v1/currencies/usd.min.json");
    let read = |address: &str| curl(&["--max-time", "15", address]).and_then(|text| table(&text));
    let table = read(&first).or_else(|_| read(&second))?;
    // A day that is over does not change.
    if date != "latest"
        && let Ok(mut past) = past.lock()
    {
        if past.len() > 30 {
            past.clear();
        }
        past.insert(date.to_owned(), table.clone());
    }
    Ok(table)
}

/// The prices of a coin in dollars. Nothing, if it is not traded.
fn candles(text: &[u8], now: i64) -> Option<Vec<f64>> {
    let rows: Vec<Vec<Value>> = serde_json::from_slice(text).ok()?;
    let last = rows.last()?.first()?.as_i64()? / 1000;
    if now - last > DEAD {
        return None;
    }
    let price = |cell: Option<&Value>| cell?.as_str()?.parse::<f64>().ok().filter(|p| *p > 0.0);
    // It begins with where the first one opened.
    let first = price(rows.first()?.get(1));
    Some(first.into_iter().chain(rows.iter().filter_map(|row| price(row.get(4)))).collect())
}

fn coin(name: &str) -> Option<Vec<f64>> {
    if STATES.split(' ').any(|state| state == name) || matches!(name, "USDT") {
        return None;
    }
    let address = format!("https://data-api.binance.vision/api/v3/klines?symbol={name}USDT&interval=4h&limit={CANDLES}");
    candles(&curl(&["--max-time", "15", &address]).ok()?, Timestamp::now().as_second())
}

/// Dollars for one of this money, over the week.
fn dollars(name: &str, days: &[Table], coins: &HashMap<String, Vec<f64>>) -> Vec<f64> {
    if name == "USD" {
        return vec![1.0];
    }
    if let Some(past) = coins.get(name) {
        return past.clone();
    }
    let small = name.to_lowercase();
    days.iter().filter_map(|day| Some(1.0 / day.get(&small)?)).collect()
}

/// The price of one in the other. The rows may be of different lengths over the same week.
fn divide(from: &[f64], to: &[f64]) -> Vec<f64> {
    if from.is_empty() || to.is_empty() {
        return Vec::new();
    }
    let long = from.len().max(to.len());
    let at = |row: &[f64], i: usize| row[if long == 1 { 0 } else { (i * (row.len() - 1) + (long - 1) / 2) / (long - 1) }];
    (0..long).map(|i| at(from, i) / at(to, i)).collect()
}

/// Reads them all. It takes a while, so not on the thread of the screen.
pub fn read(pairs: &[(String, String)]) -> Result<Vec<Quote>> {
    let today = Timestamp::now().to_zoned_datetime(TimeZone::UTC).date();
    let mut dates: Vec<String> = (1..=DAYS).rev().map(|back| today.saturating_sub(back.days()).to_string()).collect();
    dates.push("latest".into());
    let mut names: Vec<&String> = pairs.iter().flat_map(|(from, to)| [from, to]).collect();
    names.sort();
    names.dedup();
    let (days, coins) = std::thread::scope(|scope| {
        let days: Vec<_> = dates.iter().map(|date| scope.spawn(|| daily(date))).collect();
        let coins: Vec<_> = names.iter().map(|name| scope.spawn(|| Some(((*name).clone(), coin(name)?)))).collect();
        let days: Vec<Result<Table>> = days.into_iter().filter_map(|day| day.join().ok()).collect();
        (days, coins.into_iter().filter_map(|coin| coin.join().ok().flatten()).collect::<HashMap<_, _>>())
    });
    // A day may be missing, but without the present there is nothing to tell.
    let latest = days.last().is_some_and(|day| day.is_ok());
    let error = days.iter().rev().find_map(|day| day.as_ref().err().map(|e| format!("{e:#}")));
    let days: Vec<Table> = if latest { days.into_iter().flatten().collect() } else { Vec::new() };
    let quotes: Vec<Quote> = pairs
        .iter()
        .map(|(from, to)| Quote { from: from.clone(), to: to.clone(), past: divide(&dollars(from, &days, &coins), &dollars(to, &days, &coins)) })
        .collect();
    if let Some(error) = error.filter(|_| !latest && quotes.iter().any(|q| q.past.is_empty())) {
        bail!(error);
    }
    Ok(quotes)
}

/// A price with as many digits as say something: `49 819`, `83.45`, `0.0212`.
pub fn price(much: f64) -> String {
    let digits = match much.abs() {
        m if m >= 10_000.0 => 0,
        m if m >= 1_000.0 => 1,
        m if m >= 10.0 => 2,
        m if m >= 0.1 => 4,
        m if m > 0.0 => (3 - m.log10().floor() as i32 - 1).clamp(4, 12) as usize,
        _ => 0,
    };
    let text = format!("{much:.digits$}");
    let (whole, rest) = text.split_at(text.find('.').unwrap_or(text.len()));
    let mut grouped = String::new();
    for (i, sign) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            grouped.push(' ');
        }
        grouped.push(sign);
    }
    grouped + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_are_read_as_they_are_typed() {
        let own = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(pairs("btc/usd, eur; usd-rub btc/usd usd/usd ../x"), [own("BTC", "USD"), own("EUR", "USD"), own("USD", "RUB")]);
        assert_eq!(pairs("aa bb cc dd ee ff gg").len(), MOST);
        assert!(pairs(" , ").is_empty());
    }

    #[test]
    fn prices_have_the_digits_that_matter() {
        for (much, text) in [(49819.09, "49 819"), (1234567.0, "1 234 567"), (3310.24, "3 310.2"), (83.4542, "83.45"), (1.0683, "1.0683"), (0.0212345, "0.0212"), (0.0000123456, "0.0000123")] {
            assert_eq!(price(much), text);
        }
    }

    #[test]
    fn a_dead_coin_is_none() {
        let text = br#"[[1000000,"1.5","3","1","2.0","0"],[2000000,"2.0","3","1","3.0","0"]]"#;
        assert_eq!(candles(text, 2000 + 3600), Some(vec![1.5, 2.0, 3.0]));
        assert_eq!(candles(text, 2000 + 2 * DEAD), None);
        assert_eq!(candles(br#"{"code":-1121}"#, 0), None);
    }

    #[test]
    fn rows_of_two_lengths_are_divided() {
        assert_eq!(divide(&[10.0, 20.0, 30.0, 40.0], &[1.0, 2.0]), [10.0, 20.0, 15.0, 20.0]);
        assert_eq!(divide(&[1.0], &[4.0]), [0.25]);
        assert!(divide(&[], &[1.0]).is_empty());
        let quote = Quote { from: "A".into(), to: "B".into(), past: vec![4.0, 5.0] };
        assert_eq!((quote.now(), quote.change()), (Some(5.0), 25.0));
    }

    #[test]
    #[ignore = "asks the net"]
    fn the_net_answers() {
        let quotes = read(&pairs("EUR/USD USD/RUB BTC/USD ETH/RUB USD/UYU QQQQ/USD")).unwrap();
        for quote in &quotes {
            println!("{}/{} {:?} {:+.2}% {}", quote.from, quote.to, quote.now().map(price), quote.change(), quote.past.len());
        }
        assert!(quotes[..5].iter().all(|q| q.past.len() >= 5) && quotes[5].past.is_empty());
    }
}
