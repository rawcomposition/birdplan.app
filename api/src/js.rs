use std::sync::LazyLock;

use chrono::NaiveDate;
use regex::Regex;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::error::{AppError, AppResult};
use crate::json::js_number_string;
use crate::time;

const MAX_DATE_MS: f64 = 8.64e15;

static DECIMAL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[+-]?([0-9]+\.?[0-9]*|\.[0-9]+)([eE][+-]?[0-9]+)?$").unwrap());

pub fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(_) | Value::Object(_)) => true,
    }
}

pub fn to_string(value: Option<&Value>) -> String {
    match value {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => js_number_string(n.as_f64().unwrap_or(f64::NAN)),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                item => to_string(Some(item)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}

pub fn primitive_to_string(value: Option<&Value>) -> Option<String> {
    match value? {
        value @ (Value::String(_) | Value::Number(_) | Value::Bool(_)) => {
            Some(to_string(Some(value)))
        }
        _ => None,
    }
}

pub fn is_whitespace(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

pub fn trim(value: &str) -> &str {
    value.trim_matches(is_whitespace)
}

pub fn string_to_number(raw: &str) -> f64 {
    let value = trim(raw);
    if value.is_empty() {
        return 0.0;
    }
    let radix = match value.get(..2) {
        Some("0x" | "0X") => Some(16),
        Some("0o" | "0O") => Some(8),
        Some("0b" | "0B") => Some(2),
        _ => None,
    };
    if let Some(radix) = radix {
        let digits = &value[2..];
        if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
            return f64::NAN;
        }
        return digits.chars().fold(0.0, |acc, c| {
            acc * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
        });
    }
    match value {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    if !DECIMAL_RE.is_match(value) {
        return f64::NAN;
    }
    value.parse().unwrap_or(f64::NAN)
}

pub fn to_number(value: Option<&Value>) -> f64 {
    match value {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => string_to_number(s),
        Some(value @ (Value::Array(_) | Value::Object(_))) => {
            string_to_number(&to_string(Some(value)))
        }
    }
}

pub fn null_property_error() -> AppError {
    AppError::internal("TypeError: Cannot read properties of null")
}

pub fn field<'a>(data: &'a Value, key: &str) -> AppResult<Option<&'a Value>> {
    match data {
        Value::Null => Err(AppError::internal(format!(
            "TypeError: Cannot read properties of null (reading '{key}')"
        ))),
        Value::Object(map) => Ok(map.get(key)),
        _ => Ok(None),
    }
}

pub fn parse_object<T: DeserializeOwned + Default>(body: Value) -> AppResult<Option<T>> {
    match body {
        Value::Null => Ok(None),
        Value::Object(_) => serde_json::from_value(body)
            .map(Some)
            .map_err(AppError::internal),
        _ => Ok(Some(T::default())),
    }
}

pub fn parse_body<T: DeserializeOwned + Default>(body: Value) -> AppResult<T> {
    parse_object(body)?.ok_or_else(null_property_error)
}

pub fn as_object<'a>(data: &'a Value, what: &str) -> AppResult<&'a Map<String, Value>> {
    data.as_object().ok_or_else(|| {
        AppError::internal(format!(
            "ObjectParameterError: {what} must be an object, got {data}"
        ))
    })
}

fn cast_error(kind: &str, value: &Value) -> AppError {
    AppError::internal(format!(
        "CastError: Cast to {kind} failed for value {value}"
    ))
}

pub fn cast_string(value: Option<&Value>) -> AppResult<Option<String>> {
    let Some(value) = value else {
        return Ok(None);
    };
    match value {
        Value::Null => Ok(None),
        Value::String(_) | Value::Number(_) | Value::Bool(_) => Ok(Some(to_string(Some(value)))),
        Value::Object(map) => match map.get("_id") {
            Some(Value::String(id)) if !id.is_empty() => Ok(Some(id.clone())),
            _ => Err(cast_error("string", value)),
        },
        Value::Array(_) => Err(cast_error("string", value)),
    }
}

pub fn cast_string_array(value: &Value) -> AppResult<Vec<String>> {
    let items = match value {
        Value::Array(items) => items.iter().collect(),
        single => vec![single],
    };
    items
        .into_iter()
        .map(|item| cast_string(Some(item))?.ok_or_else(|| cast_error("string", item)))
        .collect()
}

pub fn cast_number(value: Option<&Value>) -> AppResult<Option<f64>> {
    let Some(value) = value else {
        return Ok(None);
    };
    let number = match value {
        Value::Null => return Ok(None),
        Value::String(s) if s.is_empty() => return Ok(None),
        Value::String(s) => string_to_number(s),
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::Array(_) | Value::Object(_) => f64::NAN,
    };
    if number.is_nan() {
        return Err(cast_error("Number", value));
    }
    Ok(Some(number))
}

pub fn cast_integer(value: Option<&Value>) -> AppResult<Option<i64>> {
    Ok(cast_number(value)?.map(|n| n as i64))
}

fn date_from_ms(ms: f64, value: &Value) -> AppResult<String> {
    if !ms.is_finite() || ms.abs() > MAX_DATE_MS {
        return Err(cast_error("date", value));
    }
    Ok(time::from_ms(ms.trunc() as i64))
}

pub fn cast_date(value: Option<&Value>) -> AppResult<Option<String>> {
    let Some(value) = value else {
        return Ok(None);
    };
    match value {
        Value::Null => Ok(None),
        Value::String(s) if s.is_empty() => Ok(None),
        Value::Number(n) => date_from_ms(n.as_f64().unwrap_or(f64::NAN), value).map(Some),
        Value::String(s) => {
            let numeric = string_to_number(s);
            if !numeric.is_nan() && !(-271_820.0..275_761.0).contains(&numeric) {
                return date_from_ms(numeric, value).map(Some);
            }
            let at = time::parse(s)
                .or_else(|| {
                    NaiveDate::parse_from_str(s, "%Y-%m-%d")
                        .ok()
                        .and_then(|date| date.and_hms_opt(0, 0, 0))
                        .map(|at| at.and_utc())
                })
                .ok_or_else(|| cast_error("date", value))?;
            Ok(Some(time::format(at)))
        }
        _ => Err(cast_error("date", value)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn truthiness_matches_js() {
        assert!(!truthy(None));
        assert!(!truthy(Some(&json!(null))));
        assert!(!truthy(Some(&json!(0))));
        assert!(!truthy(Some(&json!(""))));
        assert!(!truthy(Some(&json!(false))));
        assert!(truthy(Some(&json!("0"))));
        assert!(truthy(Some(&json!([]))));
        assert!(truthy(Some(&json!({}))));
    }

    #[test]
    fn to_string_matches_string_coercion() {
        assert_eq!(to_string(None), "undefined");
        assert_eq!(to_string(Some(&json!(null))), "null");
        assert_eq!(to_string(Some(&json!(1920.0))), "1920");
        assert_eq!(
            to_string(Some(&json!(9007199254740993_i64))),
            "9007199254740992"
        );
        assert_eq!(to_string(Some(&json!([1, null, "a"]))), "1,,a");
        assert_eq!(to_string(Some(&json!({"a": 1}))), "[object Object]");
        assert_eq!(primitive_to_string(Some(&json!(2.5))), Some("2.5".into()));
        assert_eq!(primitive_to_string(Some(&json!(null))), None);
        assert_eq!(primitive_to_string(Some(&json!(["a"]))), None);
    }

    #[test]
    fn trims_like_js() {
        assert_eq!(trim("\u{feff} a b\u{a0}\n"), "a b");
        assert_eq!(trim("\u{85}a"), "\u{85}a");
    }

    #[test]
    fn parses_numbers_like_js() {
        assert_eq!(string_to_number(" 12 "), 12.0);
        assert_eq!(string_to_number(""), 0.0);
        assert_eq!(string_to_number("0x1A"), 26.0);
        assert_eq!(string_to_number("1e1"), 10.0);
        assert_eq!(string_to_number("-Infinity"), f64::NEG_INFINITY);
        assert!(string_to_number("inf").is_nan());
        assert!(string_to_number("12abc").is_nan());
        assert!(string_to_number("-0x10").is_nan());
        assert!(string_to_number("\u{85}1").is_nan());
        assert_eq!(to_number(Some(&json!([" 2 "]))), 2.0);
        assert_eq!(to_number(Some(&json!([]))), 0.0);
        assert!(to_number(Some(&json!({}))).is_nan());
        assert!(to_number(None).is_nan());
    }

    #[test]
    fn reads_fields_like_js_property_access() {
        assert!(field(&json!(null), "a").is_err());
        assert_eq!(field(&json!(5), "a").unwrap(), None);
        assert_eq!(field(&json!({"a": 1}), "a").unwrap(), Some(&json!(1)));
        let parsed: Option<Map<String, Value>> = parse_object(json!(null)).unwrap();
        assert!(parsed.is_none());
        let parsed: Map<String, Value> = parse_body(json!("x")).unwrap();
        assert!(parsed.is_empty());
        assert!(parse_body::<Map<String, Value>>(json!(null)).is_err());
    }

    #[test]
    fn casts_like_mongoose() {
        assert_eq!(cast_string(Some(&json!(5))).unwrap(), Some("5".into()));
        assert_eq!(cast_string(Some(&json!(null))).unwrap(), None);
        assert_eq!(
            cast_string(Some(&json!({ "_id": "abc" }))).unwrap(),
            Some("abc".into())
        );
        assert!(cast_string(Some(&json!({ "_id": "" }))).is_err());
        assert!(cast_string(Some(&json!([1]))).is_err());
        assert_eq!(
            cast_string_array(&json!("a")).unwrap(),
            vec!["a".to_string()]
        );
        assert!(cast_string_array(&json!(["a", null])).is_err());
        assert_eq!(cast_number(Some(&json!(""))).unwrap(), None);
        assert_eq!(cast_number(Some(&json!("  "))).unwrap(), Some(0.0));
        assert_eq!(cast_number(Some(&json!("0x10"))).unwrap(), Some(16.0));
        assert_eq!(cast_number(Some(&json!(true))).unwrap(), Some(1.0));
        assert!(cast_number(Some(&json!("inf"))).is_err());
        assert!(cast_number(Some(&json!([1]))).is_err());
        assert_eq!(cast_integer(Some(&json!(3.9))).unwrap(), Some(3));
        assert_eq!(
            cast_date(Some(&json!("2020-01-01T00:00:00Z"))).unwrap(),
            Some("2020-01-01T00:00:00.000Z".into())
        );
        assert_eq!(
            cast_date(Some(&json!("2020-01-01"))).unwrap(),
            Some("2020-01-01T00:00:00.000Z".into())
        );
        assert_eq!(
            cast_date(Some(&json!(1.5))).unwrap(),
            Some("1970-01-01T00:00:00.001Z".into())
        );
        assert_eq!(cast_date(Some(&json!(""))).unwrap(), None);
        assert!(cast_date(Some(&json!(true))).is_err());
        assert!(cast_date(Some(&json!("garbage"))).is_err());
    }
}
