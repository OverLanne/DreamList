//! Date entry preserves the original seconds/offset until the user changes it.
use chrono::{DateTime, FixedOffset};
pub const DATE_FORMAT: &str = "%d.%m.%Y %H:%M %:z";
pub fn display_date(value: DateTime<FixedOffset>) -> String {
    value.format(DATE_FORMAT).to_string()
}
pub fn parse_date(
    value: &str,
    original: DateTime<FixedOffset>,
) -> Result<DateTime<FixedOffset>, String> {
    if value == display_date(original) {
        return Ok(original);
    }
    DateTime::parse_from_str(value, DATE_FORMAT)
        .map_err(|_| "Дата: ДД.ММ.ГГГГ ЧЧ:ММ +03:00; проверьте день, время и смещение".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn display_round_trip_keeps_seconds_and_fixed_offset() {
        let original = DateTime::parse_from_rfc3339("2026-11-17T23:30:47+03:00").unwrap();
        assert_eq!(
            parse_date(&display_date(original), original).unwrap(),
            original
        );
        let changed = parse_date("17.11.2026 18:30 -02:00", original).unwrap();
        assert_eq!(changed.timestamp(), original.timestamp() - 47);
        assert_eq!(changed.offset().local_minus_utc(), -7200);
        assert!(parse_date("30.02.2026 18:30 +03:00", original).is_err());
        assert!(parse_date("17.11.2026 18:30", original).is_err());
    }
}
