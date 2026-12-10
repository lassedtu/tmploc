//! Unit conversion: `10 km to mi`, `72f in c`, `5 kg`.
//!
//! Without a target unit, a common partner unit is used (km to mi, kg to
//! lb, C to F, and so on).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dimension {
    Length,
    Mass,
    Volume,
    Time,
    Data,
    Speed,
    Area,
    Temperature,
}

#[derive(Clone, Copy, Debug)]
struct Unit {
    /// The short name in results.
    symbol: &'static str,
    /// Names that the user can type, in lower case.
    names: &'static [&'static str],
    dimension: Dimension,
    /// Size in the base unit of the dimension (temperature: unused).
    factor: f64,
    /// The unit to use when the query has no target.
    partner: &'static str,
}

macro_rules! unit {
    ($symbol:literal, $dim:ident, $factor:expr, $partner:literal, [$($name:literal),* $(,)?]) => {
        Unit {
            symbol: $symbol,
            names: &[$($name),*],
            dimension: Dimension::$dim,
            factor: $factor,
            partner: $partner,
        }
    };
}

const UNITS: &[Unit] = &[
    // Length (meter)
    unit!(
        "mm",
        Length,
        0.001,
        "in",
        [
            "mm",
            "millimeter",
            "millimeters",
            "millimetre",
            "millimetres"
        ]
    ),
    unit!(
        "cm",
        Length,
        0.01,
        "in",
        [
            "cm",
            "centimeter",
            "centimeters",
            "centimetre",
            "centimetres"
        ]
    ),
    unit!(
        "m",
        Length,
        1.0,
        "ft",
        ["m", "meter", "meters", "metre", "metres"]
    ),
    unit!(
        "km",
        Length,
        1000.0,
        "mi",
        ["km", "kilometer", "kilometers", "kilometre", "kilometres"]
    ),
    unit!("in", Length, 0.0254, "cm", ["in", "inch", "inches", "\""]),
    unit!("ft", Length, 0.3048, "m", ["ft", "foot", "feet", "'"]),
    unit!("yd", Length, 0.9144, "m", ["yd", "yard", "yards"]),
    unit!("mi", Length, 1609.344, "km", ["mi", "mile", "miles"]),
    unit!(
        "nmi",
        Length,
        1852.0,
        "km",
        ["nmi", "nautical mile", "nautical miles"]
    ),
    // Mass (kilogram)
    unit!("mg", Mass, 1e-6, "g", ["mg", "milligram", "milligrams"]),
    unit!(
        "g",
        Mass,
        0.001,
        "oz",
        ["g", "gram", "grams", "gramme", "grammes"]
    ),
    unit!(
        "kg",
        Mass,
        1.0,
        "lb",
        ["kg", "kilo", "kilos", "kilogram", "kilograms"]
    ),
    unit!(
        "t",
        Mass,
        1000.0,
        "lb",
        ["t", "tonne", "tonnes", "metric ton"]
    ),
    unit!(
        "oz",
        Mass,
        0.028_349_523_125,
        "g",
        ["oz", "ounce", "ounces"]
    ),
    unit!(
        "lb",
        Mass,
        0.453_592_37,
        "kg",
        ["lb", "lbs", "pound", "pounds"]
    ),
    unit!("st", Mass, 6.350_293_18, "kg", ["st", "stone", "stones"]),
    // Volume (liter)
    unit!(
        "ml",
        Volume,
        0.001,
        "fl oz",
        [
            "ml",
            "milliliter",
            "milliliters",
            "millilitre",
            "millilitres"
        ]
    ),
    unit!(
        "cl",
        Volume,
        0.01,
        "fl oz",
        ["cl", "centiliter", "centiliters"]
    ),
    unit!("dl", Volume, 0.1, "cup", ["dl", "deciliter", "deciliters"]),
    unit!(
        "l",
        Volume,
        1.0,
        "gal",
        ["l", "liter", "liters", "litre", "litres"]
    ),
    unit!(
        "tsp",
        Volume,
        0.004_928_921_593_75,
        "ml",
        ["tsp", "teaspoon", "teaspoons"]
    ),
    unit!(
        "tbsp",
        Volume,
        0.014_786_764_781_25,
        "ml",
        ["tbsp", "tablespoon", "tablespoons"]
    ),
    unit!(
        "fl oz",
        Volume,
        0.029_573_529_562_5,
        "ml",
        ["floz", "fl oz", "fluid ounce", "fluid ounces"]
    ),
    unit!("cup", Volume, 0.236_588_236_5, "dl", ["cup", "cups"]),
    unit!("pt", Volume, 0.473_176_473, "l", ["pt", "pint", "pints"]),
    unit!("qt", Volume, 0.946_352_946, "l", ["qt", "quart", "quarts"]),
    unit!(
        "gal",
        Volume,
        3.785_411_784,
        "l",
        ["gal", "gallon", "gallons"]
    ),
    // Time (second)
    unit!(
        "ms",
        Time,
        0.001,
        "s",
        ["ms", "millisecond", "milliseconds"]
    ),
    unit!(
        "s",
        Time,
        1.0,
        "min",
        ["s", "sec", "secs", "second", "seconds"]
    ),
    unit!("min", Time, 60.0, "h", ["min", "mins", "minute", "minutes"]),
    unit!(
        "h",
        Time,
        3600.0,
        "min",
        ["h", "hr", "hrs", "hour", "hours"]
    ),
    unit!("d", Time, 86_400.0, "h", ["d", "day", "days"]),
    unit!("wk", Time, 604_800.0, "d", ["wk", "week", "weeks"]),
    unit!("yr", Time, 31_557_600.0, "d", ["yr", "year", "years"]),
    // Data (byte)
    unit!("B", Data, 1.0, "KB", ["b", "byte", "bytes"]),
    unit!("KB", Data, 1e3, "KiB", ["kb", "kilobyte", "kilobytes"]),
    unit!("MB", Data, 1e6, "MiB", ["mb", "megabyte", "megabytes"]),
    unit!("GB", Data, 1e9, "GiB", ["gb", "gigabyte", "gigabytes"]),
    unit!("TB", Data, 1e12, "TiB", ["tb", "terabyte", "terabytes"]),
    unit!("KiB", Data, 1024.0, "KB", ["kib", "kibibyte", "kibibytes"]),
    unit!(
        "MiB",
        Data,
        1_048_576.0,
        "MB",
        ["mib", "mebibyte", "mebibytes"]
    ),
    unit!(
        "GiB",
        Data,
        1_073_741_824.0,
        "GB",
        ["gib", "gibibyte", "gibibytes"]
    ),
    unit!(
        "TiB",
        Data,
        1_099_511_627_776.0,
        "TB",
        ["tib", "tebibyte", "tebibytes"]
    ),
    // Speed (meter per second)
    unit!("m/s", Speed, 1.0, "km/h", ["m/s", "mps"]),
    unit!("km/h", Speed, 1.0 / 3.6, "mph", ["km/h", "kmh", "kph"]),
    unit!("mph", Speed, 0.447_04, "km/h", ["mph"]),
    unit!("kn", Speed, 0.514_444_444, "km/h", ["kn", "knot", "knots"]),
    // Area (square meter)
    unit!("cm²", Area, 1e-4, "in²", ["cm2", "cm²", "sqcm"]),
    unit!("m²", Area, 1.0, "ft²", ["m2", "m²", "sqm"]),
    unit!("km²", Area, 1e6, "mi²", ["km2", "km²", "sqkm"]),
    unit!("in²", Area, 0.000_645_16, "cm²", ["in2", "in²", "sqin"]),
    unit!("ft²", Area, 0.092_903_04, "m²", ["ft2", "ft²", "sqft"]),
    unit!(
        "mi²",
        Area,
        2_589_988.110_336,
        "km²",
        ["mi2", "mi²", "sqmi"]
    ),
    unit!("ha", Area, 1e4, "acre", ["ha", "hectare", "hectares"]),
    unit!("acre", Area, 4_046.856_422_4, "ha", ["acre", "acres", "ac"]),
    // Temperature (special)
    unit!("°C", Temperature, 0.0, "°F", ["c", "°c", "celsius", "degc"]),
    unit!(
        "°F",
        Temperature,
        0.0,
        "°C",
        ["f", "°f", "fahrenheit", "degf"]
    ),
    unit!("K", Temperature, 0.0, "°C", ["k", "kelvin"]),
];

fn find(name: &str) -> Option<&'static Unit> {
    let name = name.trim().to_lowercase();
    UNITS.iter().find(|u| u.names.contains(&name.as_str()))
}

fn find_symbol(symbol: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|u| u.symbol == symbol)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Conversion {
    pub value: f64,
    pub from: &'static str,
    pub result: f64,
    pub to: &'static str,
}

impl Conversion {
    /// The result with its unit, for example `6.21371 mi`.
    pub fn result_text(&self) -> String {
        format!("{} {}", format_number(self.result), self.to)
    }

    pub fn input_text(&self) -> String {
        format!("{} {}", format_number(self.value), self.from)
    }
}

/// Six significant digits, no float noise, no trailing zeros.
pub fn format_number(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return "0".into();
    }
    let digits = 6 - (value.abs().log10().floor() as i32 + 1);
    let rounded = if digits > 0 {
        let p = 10f64.powi(digits.min(12));
        (value * p).round() / p
    } else {
        value.round()
    };
    super::calculator::format(rounded)
}

fn to_celsius(value: f64, unit: &str) -> f64 {
    match unit {
        "°F" => (value - 32.0) * 5.0 / 9.0,
        "K" => value - 273.15,
        _ => value,
    }
}

fn from_celsius(value: f64, unit: &str) -> f64 {
    match unit {
        "°F" => value * 9.0 / 5.0 + 32.0,
        "K" => value + 273.15,
        _ => value,
    }
}

/// Splits `"10.5km"` into `(10.5, "km")`.
fn split_number(text: &str) -> Option<(f64, &str)> {
    let text = text.trim_start();
    let end = text
        .char_indices()
        .find(|(i, c)| !(c.is_ascii_digit() || *c == '.' || (*i == 0 && (*c == '-' || *c == '+'))))
        .map_or(text.len(), |(i, _)| i);
    let number: f64 = text[..end].parse().ok()?;
    Some((number, text[end..].trim()))
}

pub fn parse(query: &str) -> Option<Conversion> {
    let (value, rest) = split_number(query)?;
    if rest.is_empty() {
        return None;
    }
    let rest = rest.to_lowercase();

    // Find the target after a connector word, if there is one.
    let (from_text, to_text) = [" to ", " in ", " as ", " -> ", " = ", "->", "="]
        .iter()
        .find_map(|sep| rest.split_once(sep))
        .map_or((rest.as_str(), None), |(a, b)| (a, Some(b)));

    let from = find(from_text)?;
    let to = match to_text {
        Some(t) => find(t)?,
        None => find_symbol(from.partner)?,
    };
    if from.dimension != to.dimension {
        return None;
    }
    let result = if from.dimension == Dimension::Temperature {
        from_celsius(to_celsius(value, from.symbol), to.symbol)
    } else {
        value * from.factor / to.factor
    };
    Some(Conversion {
        value,
        from: from.symbol,
        result,
        to: to.symbol,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(q: &str) -> String {
        parse(q).unwrap().result_text()
    }

    #[test]
    fn explicit_targets() {
        assert_eq!(text("10 km to mi"), "6.21371 mi");
        assert_eq!(text("1 mile in meters"), "1609.34 m");
        assert_eq!(text("100 C to F"), "212 °F");
        assert_eq!(text("32f in c"), "0 °C");
        assert_eq!(text("0 c to k"), "273.15 K");
        assert_eq!(text("1 gib to mb"), "1073.74 MB");
        assert_eq!(text("2 h to min"), "120 min");
        assert_eq!(text("100 km/h to mph"), "62.1371 mph");
        assert_eq!(text("1 ha to m2"), "10000 m²");
        assert_eq!(text("1 cup -> ml"), "236.588 ml");
        assert_eq!(text("12 fl oz to ml"), "354.882 ml");
    }

    #[test]
    fn default_partners() {
        assert_eq!(text("5 kg"), "11.0231 lb");
        assert_eq!(text("20c"), "68 °F");
        assert_eq!(text("-40 f"), "-40 °C");
    }

    #[test]
    fn non_conversions() {
        assert!(parse("firefox").is_none());
        assert!(parse("42").is_none());
        assert!(parse("10 km to kg").is_none());
        assert!(parse("10 apples").is_none());
        assert!(parse("2+2").is_none());
    }

    #[test]
    fn number_formatting() {
        assert_eq!(format_number(0.000_123_456_7), "0.000123457");
        assert_eq!(format_number(1_234_567.0), "1234567");
        assert_eq!(format_number(2.5), "2.5");
    }
}
