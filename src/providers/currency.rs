//! Currency conversion, for example `100 usd to eur` or `€50 in dkk`.
//!
//! The rates are the reference rates of the European Central Bank, from
//! the Frankfurter service (<https://frankfurter.dev>). tmploc downloads
//! them only when you type a currency conversion, at most one time in
//! `REFRESH_AFTER`. The request does not contain your query.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::paths;
use crate::providers::units::format_number;
use crate::search::{Action, ActionKind, Category, Icon, Item};

pub const RATES_URL: &str = "https://api.frankfurter.dev/v1/latest?base=EUR";
/// The ECB publishes new rates one time each working day.
pub const REFRESH_AFTER: i64 = 12 * 3600;

/// The currencies that the ECB publishes rates for, and the euro.
const CODES: &[&str] = &[
    "AUD", "BRL", "CAD", "CHF", "CNY", "CZK", "DKK", "EUR", "GBP", "HKD", "HUF", "IDR", "ILS",
    "INR", "ISK", "JPY", "KRW", "MXN", "MYR", "NOK", "NZD", "PHP", "PLN", "RON", "SEK", "SGD",
    "THB", "TRY", "USD", "ZAR",
];

/// Symbols and names that are not ambiguous. "kr" is not here: it is
/// the Danish, the Swedish and the Norwegian crown.
const ALIASES: &[(&str, &str)] = &[
    ("$", "USD"),
    ("€", "EUR"),
    ("£", "GBP"),
    ("¥", "JPY"),
    ("₹", "INR"),
    ("₩", "KRW"),
    ("₺", "TRY"),
    ("zł", "PLN"),
    ("dollar", "USD"),
    ("dollars", "USD"),
    ("euro", "EUR"),
    ("euros", "EUR"),
    ("pound", "GBP"),
    ("pounds", "GBP"),
    ("yen", "JPY"),
    ("franc", "CHF"),
    ("francs", "CHF"),
    ("yuan", "CNY"),
    ("rupee", "INR"),
    ("rupees", "INR"),
];

/// The currency of the country in a locale such as `da_DK.UTF-8`.
const COUNTRIES: &[(&str, &str)] = &[
    ("US", "USD"),
    ("GB", "GBP"),
    ("DK", "DKK"),
    ("SE", "SEK"),
    ("NO", "NOK"),
    ("IS", "ISK"),
    ("CH", "CHF"),
    ("PL", "PLN"),
    ("CZ", "CZK"),
    ("HU", "HUF"),
    ("RO", "RON"),
    ("TR", "TRY"),
    ("JP", "JPY"),
    ("CN", "CNY"),
    ("HK", "HKD"),
    ("KR", "KRW"),
    ("IN", "INR"),
    ("ID", "IDR"),
    ("IL", "ILS"),
    ("MY", "MYR"),
    ("PH", "PHP"),
    ("SG", "SGD"),
    ("TH", "THB"),
    ("AU", "AUD"),
    ("NZ", "NZD"),
    ("CA", "CAD"),
    ("MX", "MXN"),
    ("BR", "BRL"),
    ("ZA", "ZAR"),
    ("AT", "EUR"),
    ("BE", "EUR"),
    ("CY", "EUR"),
    ("DE", "EUR"),
    ("EE", "EUR"),
    ("ES", "EUR"),
    ("FI", "EUR"),
    ("FR", "EUR"),
    ("GR", "EUR"),
    ("HR", "EUR"),
    ("IE", "EUR"),
    ("IT", "EUR"),
    ("LT", "EUR"),
    ("LU", "EUR"),
    ("LV", "EUR"),
    ("MT", "EUR"),
    ("NL", "EUR"),
    ("PT", "EUR"),
    ("SI", "EUR"),
    ("SK", "EUR"),
];

/// The ISO code of a currency code, symbol or name.
pub fn code(word: &str) -> Option<&'static str> {
    let upper = word.to_uppercase();
    if let Some(code) = CODES.iter().find(|c| **c == upper) {
        return Some(code);
    }
    let lower = word.to_lowercase();
    ALIASES
        .iter()
        .find(|(alias, _)| *alias == lower)
        .map(|(_, code)| *code)
}

/// The default target currency: the setting, or else the currency of
/// the locale, or else the euro.
pub fn default_currency(setting: &str) -> &'static str {
    if let Some(code) = code(setting.trim()) {
        return code;
    }
    let locale = ["LC_ALL", "LC_MONETARY", "LANG"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|v| !v.is_empty())
        .unwrap_or_default();
    let country = locale
        .split(['.', '@'])
        .next()
        .and_then(|l| l.split_once('_'))
        .map(|(_, country)| country.to_uppercase());
    country
        .and_then(|c| COUNTRIES.iter().find(|(cc, _)| *cc == c))
        .map_or("EUR", |(_, code)| *code)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub amount: f64,
    pub from: &'static str,
    /// `None`: convert to the default currency.
    pub to: Option<&'static str>,
}

fn parse_amount(text: &str) -> Option<f64> {
    let text = text.replace(['_', ','], "");
    let value: f64 = text.parse().ok()?;
    value.is_finite().then_some(value)
}

/// Splits `$100`, `100$`, `100usd` or `€5.5` into amount and currency.
fn split_glued(word: &str) -> Option<(f64, &'static str)> {
    let first_digit = word.find(|c: char| c.is_ascii_digit())?;
    let last_digit = word.rfind(|c: char| c.is_ascii_digit())?;
    let (prefix, rest) = word.split_at(first_digit);
    let number_end = last_digit + 1 - first_digit;
    let (number, suffix) = rest.split_at(number_end);
    let currency = match (prefix.is_empty(), suffix.is_empty()) {
        (false, true) => prefix,
        (true, false) => suffix,
        _ => return None,
    };
    Some((parse_amount(number)?, code(currency)?))
}

pub fn parse(query: &str) -> Option<Request> {
    let words: Vec<&str> = query.split_whitespace().collect();
    let (amount, from, rest) = match words.as_slice() {
        [first, rest @ ..] if split_glued(first).is_some() => {
            let (amount, from) = split_glued(first)?;
            (amount, from, rest)
        }
        [number, currency, rest @ ..] => (parse_amount(number)?, code(currency)?, rest),
        _ => return None,
    };
    let to = match rest {
        [] => None,
        [connector, target] if matches!(*connector, "to" | "in" | "as" | "=" | "->") => {
            Some(code(target)?)
        }
        [target] => Some(code(target)?),
        _ => return None,
    };
    Some(Request { amount, from, to })
}

/// Exchange rates against the euro, as Frankfurter gives them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExchangeRates {
    /// The ECB date of the rates.
    pub date: String,
    pub rates: BTreeMap<String, f64>,
    /// Unix time of the download.
    #[serde(default)]
    pub fetched: i64,
}

impl ExchangeRates {
    fn rate(&self, code: &str) -> Option<f64> {
        if code == "EUR" {
            return Some(1.0);
        }
        self.rates.get(code).copied().filter(|r| *r > 0.0)
    }

    pub fn convert(&self, amount: f64, from: &str, to: &str) -> Option<f64> {
        Some(amount / self.rate(from)? * self.rate(to)?)
    }

    pub fn is_stale(&self, now: i64) -> bool {
        now - self.fetched >= REFRESH_AFTER
    }
}

fn cache_file() -> PathBuf {
    paths::cache_dir().join("rates.json")
}

pub fn load_cached() -> Option<ExchangeRates> {
    let data = std::fs::read(cache_file()).ok()?;
    serde_json::from_slice(&data).ok()
}

/// Downloads new rates and keeps them in the cache.
pub fn fetch(now: i64) -> Result<ExchangeRates, String> {
    let dir = paths::cache_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let partial = dir.join(format!("rates.json.{}", std::process::id()));
    let result = (|| {
        crate::net::download(RATES_URL, &partial, Duration::from_secs(15), 64 * 1024)?;
        let data = std::fs::read(&partial).map_err(|e| e.to_string())?;
        let mut rates: ExchangeRates = serde_json::from_slice(&data)
            .map_err(|e| format!("The exchange rates are not valid: {e}"))?;
        if rates.rates.is_empty() {
            return Err("The exchange rates are empty".to_owned());
        }
        rates.fetched = now;
        std::fs::write(
            cache_file(),
            serde_json::to_vec(&rates).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        Ok(rates)
    })();
    let _ = std::fs::remove_file(&partial);
    result
}

fn format_money(value: f64) -> String {
    // Two decimals, but more for small values such as 0.0042.
    if value != 0.0 && value.abs() < 0.01 {
        format_number(value)
    } else {
        format!("{value:.2}")
    }
}

/// The result item. `rates` is `None` while the first download runs.
pub fn item(
    request: &Request,
    default: &'static str,
    rates: Option<&ExchangeRates>,
) -> Option<Item> {
    let to = request.to.unwrap_or(if request.from == default {
        if default == "EUR" { "USD" } else { "EUR" }
    } else {
        default
    });
    let input = format!("{} {}", format_number(request.amount), request.from);
    let base = Item {
        id: "currency".into(),
        title: String::new(),
        subtitle: String::new(),
        icon: Icon::Named("accessories-calculator"),
        category: Category::Conversion,
        keywords: Vec::new(),
        actions: Vec::new(),
        track_usage: false,
        confirm: None,
        sensitive: false,
        section: "Conversion",
    };
    let Some(rates) = rates else {
        return Some(Item {
            title: format!("{input} to {to}"),
            subtitle: "Downloading the exchange rates…".into(),
            category: Category::Command,
            ..base
        });
    };
    let value = rates.convert(request.amount, request.from, to)?;
    let number = format_money(value);
    let result = format!("{number} {to}");
    Some(Item {
        title: result.clone(),
        subtitle: format!("{input} · ECB rate of {}", rates.date),
        actions: vec![
            Action::new("Copy Result", ActionKind::Copy(result)),
            Action::new("Copy Number", ActionKind::Copy(number)),
        ],
        ..base
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rates() -> ExchangeRates {
        ExchangeRates {
            date: "2026-12-09".into(),
            rates: [("USD".into(), 1.088), ("DKK".into(), 7.4742)].into(),
            fetched: 1000,
        }
    }

    #[test]
    fn parses_queries() {
        let r = parse("100 usd to eur").unwrap();
        assert_eq!((r.amount, r.from, r.to), (100.0, "USD", Some("EUR")));
        let r = parse("$1,250.50 in dkk").unwrap();
        assert_eq!((r.amount, r.from, r.to), (1250.5, "USD", Some("DKK")));
        let r = parse("50€").unwrap();
        assert_eq!((r.amount, r.from, r.to), (50.0, "EUR", None));
        let r = parse("20 euros dollars").unwrap();
        assert_eq!((r.from, r.to), ("EUR", Some("USD")));
        let r = parse("7 GBP").unwrap();
        assert_eq!((r.from, r.to), ("GBP", None));
        for not_currency in [
            "100 km to mi",
            "usd",
            "100",
            "10 kr",
            "5 usd to",
            "hello world",
        ] {
            assert!(parse(not_currency).is_none(), "{not_currency}");
        }
    }

    #[test]
    fn converts_through_the_euro() {
        let r = rates();
        assert!((r.convert(100.0, "EUR", "USD").unwrap() - 108.8).abs() < 1e-9);
        let usd_to_dkk = r.convert(1.088, "USD", "DKK").unwrap();
        assert!((usd_to_dkk - 7.4742).abs() < 1e-9);
        assert!(r.convert(1.0, "USD", "JPY").is_none());
        assert!(r.is_stale(1000 + REFRESH_AFTER));
        assert!(!r.is_stale(1000 + 60));
    }

    #[test]
    fn items_show_the_result_or_the_download() {
        let r = rates();
        let item = item(&parse("100 eur to usd").unwrap(), "USD", Some(&r)).unwrap();
        assert_eq!(item.title, "108.80 USD");
        assert!(item.subtitle.contains("2026-12-09"));
        // No target: the default currency, or the euro if the source
        // is the default.
        let item2 = super::item(&parse("10 dkk").unwrap(), "USD", Some(&r)).unwrap();
        assert!(item2.title.ends_with(" USD"));
        let item3 = super::item(&parse("10 usd").unwrap(), "USD", Some(&r)).unwrap();
        assert!(item3.title.ends_with(" EUR"));
        let loading = super::item(&parse("10 usd").unwrap(), "USD", None).unwrap();
        assert!(loading.subtitle.contains("Downloading"));
    }

    #[test]
    fn default_currency_comes_from_the_setting() {
        assert_eq!(default_currency("dkk"), "DKK");
        assert_eq!(default_currency("pounds"), "GBP");
    }
}
