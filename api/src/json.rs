use serde::{Deserialize, Deserializer, Serializer};
use serde_json::Value;

pub const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

fn integral(value: f64) -> Option<i64> {
    (value.is_finite() && value.fract() == 0.0 && value.abs() <= MAX_SAFE_INTEGER)
        .then_some(value as i64)
}

pub fn js_number_string(value: f64) -> String {
    match integral(value) {
        Some(int) => int.to_string(),
        None if value.is_nan() => "NaN".into(),
        None if value.is_infinite() => if value > 0.0 { "Infinity" } else { "-Infinity" }.into(),
        None => value.to_string(),
    }
}

fn serialize_f64<S: Serializer>(value: f64, serializer: S) -> Result<S::Ok, S::Error> {
    match integral(value) {
        Some(int) => serializer.serialize_i64(int),
        None => serializer.serialize_f64(value),
    }
}

pub mod num {
    use super::*;

    pub fn serialize<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
        serialize_f64(*value, serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
        f64::deserialize(deserializer)
    }
}

pub mod opt_num {
    use super::*;

    pub fn serialize<S: Serializer>(value: &Option<f64>, serializer: S) -> Result<S::Ok, S::Error> {
        match value {
            Some(value) => serialize_f64(*value, serializer),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<f64>, D::Error> {
        Option::<f64>::deserialize(deserializer)
    }
}

pub fn js_numbers(value: Value) -> Value {
    match value {
        Value::Number(n) if n.is_f64() => match n.as_f64().and_then(integral) {
            Some(int) => Value::from(int),
            None => Value::Number(n),
        },
        Value::Array(items) => Value::Array(items.into_iter().map(js_numbers).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, value)| (key, js_numbers(value)))
                .collect(),
        ),
        other => other,
    }
}

pub fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

struct JsPoint<'a>(&'a [f64; 2]);

impl serde::Serialize for JsPoint<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeTuple;
        let mut tuple = serializer.serialize_tuple(2)?;
        tuple.serialize_element(&JsF64(self.0[0]))?;
        tuple.serialize_element(&JsF64(self.0[1]))?;
        tuple.end()
    }
}

struct JsF64(f64);

impl serde::Serialize for JsF64 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serialize_f64(self.0, serializer)
    }
}

pub mod opt_points {
    use super::*;

    pub fn serialize<S: Serializer>(
        value: &Option<Vec<[f64; 2]>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(points) => serializer.collect_seq(points.iter().map(JsPoint)),
            None => serializer.serialize_none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Serialize;

    #[derive(Serialize)]
    struct Sample {
        #[serde(with = "num")]
        a: f64,
        #[serde(with = "opt_num")]
        b: Option<f64>,
        #[serde(with = "opt_points")]
        c: Option<Vec<[f64; 2]>>,
    }

    #[derive(serde::Deserialize)]
    struct Patch {
        #[serde(default, deserialize_with = "present")]
        area: Option<Value>,
    }

    #[test]
    fn present_distinguishes_missing_from_null() {
        let missing: Patch = serde_json::from_str("{}").unwrap();
        assert_eq!(missing.area, None);
        let null: Patch = serde_json::from_str(r#"{"area":null}"#).unwrap();
        assert_eq!(null.area, Some(Value::Null));
    }

    #[test]
    fn integral_floats_serialize_like_js() {
        let json = serde_json::to_string(&Sample {
            a: -180.0,
            b: Some(12.5),
            c: Some(vec![[1.0, -2.25]]),
        })
        .unwrap();
        assert_eq!(json, r#"{"a":-180,"b":12.5,"c":[[1,-2.25]]}"#);
        assert_eq!(js_number_string(-0.0), "0");
        assert_eq!(js_number_string(0.1 + 0.2), "0.30000000000000004");
    }

    #[test]
    fn whole_floats_become_integers_like_js() {
        let value: Value = serde_json::from_str(r#"{"lat":40.0,"lng":-73.5,"n":[1.0,2]}"#).unwrap();
        assert_eq!(
            serde_json::to_string(&js_numbers(value)).unwrap(),
            r#"{"lat":40,"lng":-73.5,"n":[1,2]}"#
        );
    }
}
