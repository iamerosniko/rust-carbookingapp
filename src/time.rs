use chrono::{
    DateTime, Datelike, Duration, FixedOffset, NaiveDate, NaiveDateTime, TimeZone, Timelike, Utc,
};

pub fn manila_offset() -> FixedOffset {
    FixedOffset::east_opt(8 * 3600).expect("Philippine offset is valid")
}

pub fn manila_now() -> DateTime<FixedOffset> {
    Utc::now().with_timezone(&manila_offset())
}

pub fn manila_at(year: i32, month: u32, day: u32, hour: u32, min: u32) -> DateTime<FixedOffset> {
    manila_offset()
        .with_ymd_and_hms(year, month, day, hour, min, 0)
        .single()
        .expect("valid Manila civil time")
}

pub fn is_whole_hour(dt: DateTime<FixedOffset>) -> bool {
    dt.minute() == 0
}

/// `YYYY-MM-DD` and an hour `0`–`23`, stored on the hour.
pub fn whole_hour_start(date: &str, hour: &str) -> Option<String> {
    let date = date.trim();
    let mut parts = date.split('-');
    let year = parts.next()?.parse::<i32>().ok()?;
    let month = parts.next()?.parse::<u32>().ok()?;
    let day = parts.next()?.parse::<u32>().ok()?;
    if parts.next().is_some() || NaiveDate::from_ymd_opt(year, month, day).is_none() {
        return None;
    }
    let hour = hour.trim().parse::<u32>().ok()?;
    if hour > 23 {
        return None;
    }
    Some(format!("{year:04}-{month:02}-{day:02}T{hour:02}:00"))
}

pub fn floor_minute(dt: DateTime<FixedOffset>) -> DateTime<FixedOffset> {
    dt.with_second(0)
        .and_then(|d| d.with_nanosecond(0))
        .unwrap_or(dt)
}

pub fn format_when(dt: DateTime<FixedOffset>) -> String {
    dt.format("%Y-%m-%d %H:%M").to_string()
}

pub fn format_when_seconds(dt: DateTime<FixedOffset>) -> String {
    dt.format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn parse_when(text: &str) -> Option<DateTime<FixedOffset>> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let formats = [
        "%Y-%m-%d %H:%M",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%dT%H:%M:%S",
    ];
    let manila = manila_offset();
    for format in formats {
        if let Ok(naive) = NaiveDateTime::parse_from_str(text, format) {
            return naive.and_local_timezone(manila).single();
        }
    }
    None
}

/// Google Sheets stores a date as days since 1899-12-30. The serial's calendar
/// fields are the wall clock we asked the owner to type, which is Philippine time.
pub fn serial_to_manila(serial: f64) -> Option<DateTime<FixedOffset>> {
    if !serial.is_finite() {
        return None;
    }
    let seconds = ((serial - 25569.0) * 86400.0).round();
    if !seconds.is_finite() {
        return None;
    }
    let utc = DateTime::from_timestamp(seconds as i64, 0)?;
    manila_offset()
        .with_ymd_and_hms(
            utc.year(),
            utc.month(),
            utc.day(),
            utc.hour(),
            utc.minute(),
            utc.second(),
        )
        .single()
}

pub fn add_hours(start: DateTime<FixedOffset>, hours: i64) -> DateTime<FixedOffset> {
    start + Duration::hours(hours)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_serial_is_1970() {
        let parsed = serial_to_manila(25569.0).unwrap();
        assert_eq!(format_when(parsed), "1970-01-01 00:00");
        let afternoon = serial_to_manila(25569.0 + (15.0 * 60.0 + 30.0) / 1440.0).unwrap();
        assert_eq!(format_when(afternoon), "1970-01-01 15:30");
    }

    #[test]
    fn parses_sheet_and_form_times() {
        let wall = manila_at(2026, 11, 29, 18, 0);
        assert_eq!(parse_when("2026-11-29 18:00"), Some(wall));
        assert_eq!(parse_when("2026-11-29T18:00"), Some(wall));
        assert_eq!(
            parse_when("2026-11-29 18:00:45"),
            Some(wall + Duration::seconds(45))
        );
        assert_eq!(parse_when(""), None);
        assert_eq!(parse_when("yesterday"), None);
        assert!(is_whole_hour(wall));
        assert!(!is_whole_hour(manila_at(2026, 11, 29, 18, 30)));
        assert_eq!(
            whole_hour_start("2026-11-29", "18"),
            Some("2026-11-29T18:00".to_string())
        );
        assert_eq!(whole_hour_start("2026-11-29", "24"), None);
    }
}
