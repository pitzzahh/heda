//! Number rules the engine's results share: how a value is rounded for the schedules,
//! which inputs count as given, and how a stored number is read.

use serde_json::Value;

/// `value` to `digits` decimals: the decimal nearest the stored `f64`, as `{:.N}` prints
/// it (an exact tie rounds to even), and 0 for a value that rounds to -0. Non-finite
/// values pass through.
pub fn round(value: f64, digits: usize) -> f64 {
    if !value.is_finite() {
        return value;
    }
    // + 0.0 turns -0.0 into 0.0 and leaves every other value as it is.
    format!("{value:.digits$}").parse().unwrap_or(value) + 0.0
}

/// `value` to 1e-9, so float noise does not cross a limit: 20 A × 115 % is 23 A and a
/// ceiling summed through phase totals is 90 A, not 22.999… or 89.999….
pub fn snap(value: f64) -> f64 {
    (value * 1e9).round() / 1e9
}

/// A number in its shortest form (30, 2.5, 0.0245), never "-0".
pub fn display(value: f64) -> String {
    if value == 0.0 {
        "0".into()
    } else {
        value.to_string()
    }
}

/// A positive quantity, else none: an override or input left at 0, blank, or invalid.
pub fn positive(value: Option<f64>) -> Option<f64> {
    value.filter(|value| *value > 0.0)
}

/// A finite value, else 0 (a load with no VA yet).
pub fn finite_or_zero(value: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

/// Non-empty text, else none.
pub fn text(value: Option<&str>) -> Option<&str> {
    value.filter(|text| !text.is_empty())
}

/// A number as a document stores it: a JSON number or numeric text ("400", " 2.5 "); none
/// for text that parses to an infinity or NaN ("inf", "1e400").
pub fn stored(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
    .filter(|number: &f64| number.is_finite())
}

/// Whether a stored flag is set: true, a nonzero number, non-empty text, a list or object.
pub fn is_set(value: &Value) -> bool {
    match value {
        Value::Bool(flag) => *flag,
        Value::Null => false,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rounds_to_the_nearest_decimal_of_the_stored_value() {
        assert_eq!(round(1.428_0, 3), 1.428);
        assert_eq!(round(4.162_525, 4), 4.1625);
        // 1.005 is stored as 1.00499999999999989…, so it rounds down.
        assert_eq!(round(1.005, 2), 1.0);
        assert_eq!(round(-2.345_67, 2), -2.35);
        assert!(round(f64::NAN, 2).is_nan());
    }

    #[test]
    fn snaps_float_noise_to_the_nearest_billionth() {
        assert_eq!(snap(20.0 * 115.0 / 100.0), 23.0);
        assert_eq!(snap(89.999_999_999_999_99), 90.0);
        assert_eq!(snap(1.25), 1.25);
    }

    #[test]
    fn displays_the_shortest_form() {
        assert_eq!(display(30.0), "30");
        assert_eq!(display(2.5), "2.5");
        assert_eq!(display(-0.0), "0");
    }

    #[test]
    fn only_positive_quantities_count_as_given() {
        assert_eq!(positive(Some(30.0)), Some(30.0));
        assert_eq!(positive(Some(0.0)), None);
        assert_eq!(positive(Some(-1.0)), None);
        assert_eq!(positive(Some(f64::NAN)), None);
        assert_eq!(positive(None), None);
    }

    #[test]
    fn a_stored_flag_is_set_when_truthy() {
        assert!(
            is_set(&json!(true)) && is_set(&json!(1)) && is_set(&json!("y")) && is_set(&json!({}))
        );
        assert!(
            !is_set(&json!(false))
                && !is_set(&json!(0))
                && !is_set(&json!(""))
                && !is_set(&json!(null))
        );
    }

    #[test]
    fn reads_stored_numbers_and_numeric_text() {
        assert_eq!(stored(Some(&json!(400))), Some(400.0));
        assert_eq!(stored(Some(&json!(" 2.5 "))), Some(2.5));
        assert_eq!(stored(Some(&json!(""))), None);
        assert_eq!(stored(Some(&json!("abc"))), None);
        assert_eq!(stored(Some(&json!(null))), None);
        assert_eq!(stored(None), None);
        // Text parses past JSON's numbers: no infinity or NaN gets in that way (a crafted
        // kaic of "inf" would pass every 1.10.1.9 interrupting check).
        assert_eq!(stored(Some(&json!("inf"))), None);
        assert_eq!(stored(Some(&json!("NaN"))), None);
        assert_eq!(stored(Some(&json!("1e400"))), None);
    }

    #[test]
    fn rounds_to_zero_not_negative_zero() {
        assert!(round(-0.000_01, 2).is_sign_positive());
        assert!(round(-0.0, 2).is_sign_positive());
    }
}
