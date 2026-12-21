use chrono::{DateTime, Duration, SecondsFormat, TimeZone, Utc};

pub fn format(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn now() -> String {
    format(Utc::now())
}

pub fn from_now(offset: Duration) -> String {
    format(Utc::now() + offset)
}

pub fn parse(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|at| at.with_timezone(&Utc))
}

pub fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

pub fn from_ms(ms: i64) -> String {
    Utc.timestamp_millis_opt(ms)
        .single()
        .map(format)
        .unwrap_or_default()
}

pub fn to_ms(value: &str) -> Option<i64> {
    parse(value).map(|at| at.timestamp_millis())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_like_to_iso_string() {
        let at = Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap();
        assert_eq!(format(at), "2026-01-02T03:04:05.000Z");
        assert_eq!(from_ms(1_700_000_000_123), "2023-11-14T22:13:20.123Z");
        assert_eq!(now().len(), 24);
    }

    #[test]
    fn round_trips() {
        let value = "2025-06-30T23:59:59.999Z";
        assert_eq!(format(parse(value).unwrap()), value);
        assert_eq!(to_ms("2023-11-14T22:13:20.123Z"), Some(1_700_000_000_123));
    }
}
