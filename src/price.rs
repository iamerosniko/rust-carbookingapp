use chrono::{DateTime, Duration, FixedOffset};

use crate::time::{add_hours, floor_minute};

pub const OVERTIME_PHP_PER_HOUR: u32 = 150;
const MAX_DAYS: u32 = 366;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    MetroManila,
    OutsideMetro,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    TwelveHour,
    Daily,
}

impl Zone {
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim() {
            "metro_manila" => Some(Self::MetroManila),
            "outside_metro" => Some(Self::OutsideMetro),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::MetroManila => "metro_manila",
            Self::OutsideMetro => "outside_metro",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::MetroManila => "Metro Manila",
            Self::OutsideMetro => "Outside Metro Manila",
        }
    }
}

impl Plan {
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim() {
            "twelve_hour" => Some(Self::TwelveHour),
            "daily" => Some(Self::Daily),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::TwelveHour => "twelve_hour",
            Self::Daily => "daily",
        }
    }
}

pub fn quoted_php(zone: Zone, plan: Plan, days: u32) -> Option<u32> {
    let rate = match (zone, plan) {
        (Zone::MetroManila, Plan::TwelveHour) => 1_500,
        (Zone::OutsideMetro, Plan::TwelveHour) => 2_000,
        (Zone::MetroManila, Plan::Daily) => 2_500,
        (Zone::OutsideMetro, Plan::Daily) => 3_000,
    };
    match plan {
        Plan::TwelveHour => Some(rate),
        Plan::Daily if (1..=MAX_DAYS).contains(&days) => rate.checked_mul(days),
        Plan::Daily => None,
    }
}

pub fn describe(zone: Zone, plan: Plan, days: u32) -> String {
    let place = zone.label();
    match plan {
        Plan::TwelveHour => format!("12 hours · {place}"),
        Plan::Daily if days == 1 => format!("1 day · {place}"),
        Plan::Daily => format!("{days} days · {place}"),
    }
}

pub fn agreed_end(start: DateTime<FixedOffset>, plan: Plan, days: u32) -> DateTime<FixedOffset> {
    let hours = match plan {
        Plan::TwelveHour => 12,
        Plan::Daily => i64::from(days.max(1)) * 24,
    };
    add_hours(floor_minute(start), hours)
}

/// Each started hour after the agreed return. Early and on-time returns are zero.
pub fn overtime_hours(end: DateTime<FixedOffset>, returned: DateTime<FixedOffset>) -> u32 {
    let late = returned.signed_duration_since(end);
    if late <= Duration::zero() {
        return 0;
    }
    let mut seconds = late.num_seconds();
    if late.subsec_nanos() > 0 {
        seconds = seconds.saturating_add(1);
    }
    let hours = seconds.saturating_add(3599) / 3600;
    u32::try_from(hours).unwrap_or(u32::MAX)
}

pub fn overtime_php(hours: u32) -> u32 {
    hours.saturating_mul(OVERTIME_PHP_PER_HOUR)
}

pub fn format_php(amount: u32) -> String {
    let digits = amount.to_string();
    let mut grouped = String::new();
    for (index, ch) in digits.chars().rev().enumerate() {
        if index > 0 && index % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let body: String = grouped.chars().rev().collect();
    format!("₱{body}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::manila_at;

    #[test]
    fn gameplan_quotes() {
        assert_eq!(
            quoted_php(Zone::MetroManila, Plan::TwelveHour, 1),
            Some(1_500)
        );
        assert_eq!(
            quoted_php(Zone::OutsideMetro, Plan::TwelveHour, 1),
            Some(2_000)
        );
        assert_eq!(quoted_php(Zone::MetroManila, Plan::Daily, 1), Some(2_500));
        assert_eq!(quoted_php(Zone::OutsideMetro, Plan::Daily, 1), Some(3_000));
        assert_eq!(quoted_php(Zone::MetroManila, Plan::Daily, 2), Some(5_000));
        assert_eq!(quoted_php(Zone::OutsideMetro, Plan::Daily, 3), Some(9_000));
        assert_eq!(
            quoted_php(Zone::MetroManila, Plan::TwelveHour, 5),
            Some(1_500)
        );
        assert_eq!(quoted_php(Zone::MetroManila, Plan::Daily, 0), None);
    }

    #[test]
    fn agreed_end_follows_the_plan() {
        let start = manila_at(2026, 11, 29, 18, 0);
        assert_eq!(
            agreed_end(start, Plan::TwelveHour, 1),
            manila_at(2026, 11, 30, 6, 0)
        );
        assert_eq!(
            agreed_end(start, Plan::Daily, 1),
            manila_at(2026, 11, 30, 18, 0)
        );
        assert_eq!(
            agreed_end(start, Plan::Daily, 3),
            manila_at(2026, 12, 2, 18, 0)
        );
    }

    #[test]
    fn overtime_rounds_up_started_hours() {
        let end = manila_at(2026, 11, 30, 15, 0);
        assert_eq!(overtime_hours(end, manila_at(2026, 11, 30, 15, 0)), 0);
        assert_eq!(overtime_hours(end, manila_at(2026, 11, 30, 14, 50)), 0);
        assert_eq!(overtime_hours(end, manila_at(2026, 11, 30, 15, 1)), 1);
        assert_eq!(overtime_hours(end, manila_at(2026, 11, 30, 17, 0)), 2);
        assert_eq!(overtime_hours(end, manila_at(2026, 11, 30, 17, 5)), 3);
        assert_eq!(overtime_hours(end, manila_at(2026, 11, 30, 18, 10)), 4);
        assert_eq!(overtime_php(3), 450);
        assert_eq!(overtime_php(4), 600);
        let quoted = quoted_php(Zone::MetroManila, Plan::Daily, 1).unwrap();
        assert_eq!(quoted + overtime_php(3), 2_950);
    }

    #[test]
    fn peso_labels() {
        assert_eq!(format_php(1_500), "₱1,500");
        assert_eq!(format_php(2_000), "₱2,000");
        assert_eq!(format_php(2_500), "₱2,500");
        assert_eq!(format_php(3_000), "₱3,000");
        assert_eq!(format_php(9_000), "₱9,000");
        assert_eq!(format_php(2_950), "₱2,950");
        assert_eq!(format_php(150), "₱150");
        assert_eq!(format_php(1_000_000), "₱1,000,000");
    }
}
