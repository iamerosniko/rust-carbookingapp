use chrono::{DateTime, Duration, FixedOffset, NaiveDate};

use crate::price::{
    Plan, Zone, agreed_end, describe, format_php, overtime_hours, overtime_php, quoted_php,
};
use crate::time::{floor_minute, format_when, format_when_seconds, is_whole_hour, parse_when};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pending,
    Reserved,
    Out,
    Returned,
    Cancelled,
    Denied,
    Overlapped,
}

impl Status {
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "pending" => Some(Self::Pending),
            "reserved" => Some(Self::Reserved),
            "out" => Some(Self::Out),
            "returned" => Some(Self::Returned),
            "cancelled" => Some(Self::Cancelled),
            "denied" => Some(Self::Denied),
            "overlapped" => Some(Self::Overlapped),
            _ => None,
        }
    }

    pub fn blocks(self) -> bool {
        matches!(self, Self::Pending | Self::Reserved | Self::Out)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Reserved => "reserved",
            Self::Out => "out",
            Self::Returned => "returned",
            Self::Cancelled => "cancelled",
            Self::Denied => "denied",
            Self::Overlapped => "overlapped",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookingError {
    CarMissing,
    CarUnavailable,
    StartInPast,
    Invalid(&'static str),
    Taken,
    Unreadable,
}

impl BookingError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::CarMissing => "missing",
            Self::CarUnavailable => "unavailable",
            Self::StartInPast => "past",
            Self::Invalid(code) => code,
            Self::Taken => "taken",
            Self::Unreadable => "unreadable",
        }
    }

    pub fn message(&self) -> &'static str {
        error_message(self.code())
    }
}

pub fn error_message(code: &str) -> &'static str {
    match code {
        "missing" => "That car is not on the list.",
        "unavailable" => "That car is not available.",
        "past" => "The start time is already past.",
        "name" => "Enter a name.",
        "mobile" => "Enter a mobile number.",
        "choice" => "Check the place, the plan, and the number of days.",
        "start" => "Choose a date and a whole hour, such as 6 PM.",
        "taken" => "The car is already taken for that time.",
        "unreadable" => "A booking on the sheet could not be read. Ask the owner to check it.",
        "sheet" => "The booking list could not be reached. Try again in a moment.",
        "setup" => "Booking is not open yet. The spreadsheet is not connected.",
        "signin" => "Sign in with Google before you book.",
        "authsetup" => "Sign-in is not set up yet, so booking stays closed.",
        "facebook" => "Enter a Facebook profile link.",
        "id" => {
            "Upload a photo or PDF of a Philippine ID. A driver's license or another government ID is fine."
        }
        "email" => "The Google account has no verified email address.",
        _ => "That booking could not be completed.",
    }
}

pub fn booking_error(code: &str) -> Option<&'static str> {
    match code {
        "missing" | "unavailable" | "past" | "name" | "mobile" | "choice" | "start" | "taken"
        | "unreadable" | "sheet" | "setup" | "signin" | "authsetup" | "facebook" | "id"
        | "email" => Some(error_message(code)),
        _ => None,
    }
}

/// The booking step that can fix this error. Other answers stay filled in.
pub fn error_step(code: &str) -> u8 {
    match code {
        "signin" | "authsetup" => 1,
        "choice" | "missing" | "unavailable" => 2,
        "start" | "past" | "taken" => 3,
        "name" | "mobile" => 4,
        _ => 5,
    }
}

pub const CAR_KINDS: &[(&str, &str)] = &[
    ("sedan", "Sedan"),
    ("mpv", "MPV"),
    ("suv", "SUV"),
    ("pickup", "Pickup"),
];

pub fn car_kind_label(kind: &str) -> Option<&'static str> {
    CAR_KINDS
        .iter()
        .find(|(id, _)| *id == kind)
        .map(|(_, label)| *label)
}

/// Model and color, the way a customer chooses a car.
pub fn offer_label(car: &Car) -> String {
    let model = car.name.trim();
    let color = car.color.trim();
    match (model.is_empty(), color.is_empty()) {
        (true, true) => car.id.clone(),
        (false, true) => model.to_string(),
        (true, false) => color.to_string(),
        (false, false) => format!("{model} · {color}"),
    }
}

pub fn clean_fleet_car(name: &str, kind: &str, color: &str) -> Option<(String, String, String)> {
    let name = name.trim();
    let color = color.trim();
    if name.is_empty()
        || color.is_empty()
        || name.chars().count() > 80
        || color.chars().count() > 40
        || name.chars().any(char::is_control)
        || color.chars().any(char::is_control)
    {
        return None;
    }
    let kind = CAR_KINDS
        .iter()
        .find(|(id, _)| *id == kind.trim())
        .map(|(id, _)| (*id).to_string())?;
    Some((name.to_string(), kind, color.to_string()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Car {
    pub id: String,
    pub name: String,
    pub plate: String,
    pub available: bool,
    pub notes: String,
    pub kind: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookingRow {
    pub row_number: usize,
    pub id: String,
    pub car_id: String,
    pub customer_name: String,
    pub mobile: String,
    pub start_at: Option<DateTime<FixedOffset>>,
    pub end_at: Option<DateTime<FixedOffset>>,
    pub quoted_php: Option<u32>,
    pub status: Option<Status>,
    pub returned_at: Option<DateTime<FixedOffset>>,
    pub overtime_hours: Option<u32>,
    pub overtime_php: Option<u32>,
    pub total_php: Option<u32>,
    pub email: String,
    pub facebook_url: String,
    pub id_type: String,
    pub id_file: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OvertimeFill {
    pub row_number: usize,
    pub hours: u32,
    pub php: u32,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBooking {
    pub id: String,
    pub car_id: String,
    pub car_name: String,
    pub customer_name: String,
    pub mobile: String,
    pub zone: Zone,
    pub plan: Plan,
    pub days: u32,
    pub start_at: DateTime<FixedOffset>,
    pub end_at: DateTime<FixedOffset>,
    pub quoted_php: u32,
    pub created_at: DateTime<FixedOffset>,
    pub email: String,
    pub facebook_url: String,
    pub id_type: String,
    pub id_file: String,
}

impl NewBooking {
    pub fn values(&self) -> Vec<String> {
        vec![
            self.id.clone(),
            self.car_id.clone(),
            self.customer_name.clone(),
            self.mobile.clone(),
            self.zone.as_str().to_string(),
            self.plan.as_str().to_string(),
            self.days.to_string(),
            format_when(self.start_at),
            format_when(self.end_at),
            self.quoted_php.to_string(),
            Status::Pending.as_str().to_string(),
            String::new(),
            String::new(),
            String::new(),
            self.quoted_php.to_string(),
            format_when_seconds(self.created_at),
            self.email.clone(),
            self.facebook_url.clone(),
            self.id_type.clone(),
            self.id_file.clone(),
        ]
    }
}

#[derive(Debug, Clone)]
pub struct BookingInput {
    pub car_id: String,
    pub customer_name: String,
    pub mobile: String,
    pub zone: String,
    pub plan: String,
    pub days: String,
    pub start_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub label: String,
    pub detail: String,
    pub end_label: String,
    pub warning: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownBooking {
    pub id: String,
    pub car: String,
    pub start: String,
    pub end: String,
    pub label: String,
    pub detail: String,
}

pub fn preview(
    zone: &str,
    plan: &str,
    days: &str,
    start: &str,
    now: DateTime<FixedOffset>,
) -> Result<Preview, BookingError> {
    let (zone, plan, days) = selection(zone, plan, days)?;
    let price = quoted_php(zone, plan, days).ok_or(BookingError::Invalid("choice"))?;
    let mut preview = Preview {
        label: format_php(price),
        detail: describe(zone, plan, days),
        end_label: String::new(),
        warning: None,
    };
    let start = start.trim();
    if start.is_empty() {
        return Ok(preview);
    }
    let Some(parsed) = parse_when(start) else {
        preview.warning = Some(error_message("start"));
        return Ok(preview);
    };
    if !is_whole_hour(parsed) {
        preview.warning = Some(error_message("start"));
        return Ok(preview);
    }
    let start = floor_minute(parsed);
    preview.end_label = format!(
        "Agreed return: {}",
        format_when(agreed_end(start, plan, days))
    );
    if start < floor_minute(now) {
        preview.warning = Some(error_message("past"));
    }
    Ok(preview)
}

pub fn decide(
    cars: &[Car],
    bookings: &[BookingRow],
    input: &BookingInput,
    now: DateTime<FixedOffset>,
) -> Result<NewBooking, BookingError> {
    let (zone, plan, days) = selection(&input.zone, &input.plan, &input.days)?;
    let customer_name = normalize_name(&input.customer_name)?;
    let mobile = normalize_mobile(&input.mobile).ok_or(BookingError::Invalid("mobile"))?;
    let start = parse_when(&input.start_at).ok_or(BookingError::Invalid("start"))?;
    if !is_whole_hour(start) {
        return Err(BookingError::Invalid("start"));
    }
    let start = floor_minute(start);
    if start < floor_minute(now) {
        return Err(BookingError::StartInPast);
    }
    let car = cars
        .iter()
        .find(|car| car.id == input.car_id.trim())
        .ok_or(BookingError::CarMissing)?;
    if !car.available || car_kind_label(&car.kind).is_none() {
        return Err(BookingError::CarUnavailable);
    }
    let end = agreed_end(start, plan, days);
    let quoted = quoted_php(zone, plan, days).ok_or(BookingError::Invalid("choice"))?;
    for row in bookings {
        if row.car_id != car.id {
            continue;
        }
        match row.conflict(start, end) {
            Ok(true) => return Err(BookingError::Taken),
            Ok(false) => {}
            Err(()) => return Err(BookingError::Unreadable),
        }
    }
    Ok(NewBooking {
        id: next_booking_id(bookings, now),
        car_id: car.id.clone(),
        car_name: offer_label(car),
        customer_name,
        mobile,
        zone,
        plan,
        days,
        start_at: start,
        end_at: end,
        quoted_php: quoted,
        created_at: now,
        email: String::new(),
        facebook_url: String::new(),
        id_type: String::new(),
        id_file: String::new(),
    })
}

/// Hours kept after the agreed return for washing and checks. A new rental can start at this instant.
pub const TURNAROUND_HOURS: i64 = 3;

/// When the car can be booked again. The agreed return itself stays unchanged.
pub fn ready_at(end: DateTime<FixedOffset>) -> DateTime<FixedOffset> {
    end + Duration::hours(TURNAROUND_HOURS)
}

/// The customer can take the car once the booked start has arrived.
pub fn departure_is_due(
    start: Option<DateTime<FixedOffset>>,
    now: DateTime<FixedOffset>,
) -> bool {
    start.is_some_and(|start| start <= now)
}

/// Half-open windows: a return at 22:00 does not block a start at 22:00.
pub fn windows_overlap(
    a_start: DateTime<FixedOffset>,
    a_end: DateTime<FixedOffset>,
    b_start: DateTime<FixedOffset>,
    b_end: DateTime<FixedOffset>,
) -> bool {
    a_start < b_end && b_start < a_end
}

/// Both rentals keep the turnaround after their return. A start at the ready time does not overlap.
fn busy_overlap(
    a_start: DateTime<FixedOffset>,
    a_end: DateTime<FixedOffset>,
    b_start: DateTime<FixedOffset>,
    b_end: DateTime<FixedOffset>,
) -> bool {
    windows_overlap(a_start, ready_at(a_end), b_start, ready_at(b_end))
}

impl BookingRow {
    fn conflict(
        &self,
        start: DateTime<FixedOffset>,
        end: DateTime<FixedOffset>,
    ) -> Result<bool, ()> {
        match self.status {
            Some(status) if status.blocks() => {
                let (existing_start, existing_end) = match (self.start_at, self.end_at) {
                    (Some(existing_start), Some(existing_end)) if existing_start < existing_end => {
                        (existing_start, existing_end)
                    }
                    _ => return Err(()),
                };
                Ok(busy_overlap(existing_start, existing_end, start, end))
            }
            Some(_) => Ok(false),
            None => Err(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicBlock {
    pub car_id: String,
    pub car_name: String,
    pub start: DateTime<FixedOffset>,
    pub end: DateTime<FixedOffset>,
    pub pending: bool,
    /// The car has left and has not been marked back, past the agreed return.
    pub open_ended: bool,
}

/// Whole hours on `date` that can start a booking without landing in the past or on a held window.
/// Each held window keeps `TURNAROUND_HOURS` after its return, and the new trip does too.
pub fn open_hours(
    date: NaiveDate,
    plan: Plan,
    days: u32,
    car_id: &str,
    blocks: &[PublicBlock],
    now: DateTime<FixedOffset>,
) -> Vec<u32> {
    let now = floor_minute(now);
    let mut hours = Vec::new();
    for hour in 0..24 {
        let Some(naive) = date.and_hms_opt(hour, 0, 0) else {
            continue;
        };
        let Some(start) = naive.and_local_timezone(*now.offset()).single() else {
            continue;
        };
        if start < now {
            continue;
        }
        let end = agreed_end(start, plan, days);
        let taken = blocks.iter().any(|block| {
            block.car_id == car_id
                && (block.open_ended && start >= block.start
                    || busy_overlap(block.start, block.end, start, end))
        });
        if !taken {
            hours.push(hour);
        }
    }
    hours
}

/// Windows a customer should treat as already taken. Names and mobile numbers stay off this list.
/// The bool is true when a blocking row for one of these cars could not be read.
pub fn public_blocks(
    cars: &[Car],
    bookings: &[BookingRow],
    now: DateTime<FixedOffset>,
) -> (Vec<PublicBlock>, bool) {
    let mut incomplete = false;
    let mut blocks = Vec::new();
    for row in bookings {
        let Some(car) = cars
            .iter()
            .find(|car| car.available && car.id == row.car_id)
        else {
            continue;
        };
        let car_name = if car.name.trim().is_empty() {
            car.id.clone()
        } else {
            car.name.clone()
        };
        match row.status {
            Some(status) if status.blocks() => match (row.start_at, row.end_at) {
                (Some(start), Some(end)) if start < end => {
                    let open_ended = status == Status::Out && ready_at(end) <= now;
                    if open_ended || ready_at(end) > now {
                        blocks.push(PublicBlock {
                            car_id: car.id.clone(),
                            car_name,
                            start,
                            end,
                            pending: status == Status::Pending,
                            open_ended,
                        });
                    }
                }
                _ => incomplete = true,
            },
            Some(Status::Returned) => {
                if let (Some(start), Some(back)) = (row.start_at, row.returned_at)
                    && start < back
                    && ready_at(back) > now
                {
                    blocks.push(PublicBlock {
                        car_id: car.id.clone(),
                        car_name,
                        start: back,
                        end: back,
                        pending: false,
                        open_ended: false,
                    });
                }
            }
            Some(_) => {}
            None => incomplete = true,
        }
    }
    blocks.sort_by_key(|block| block.start);
    (blocks, incomplete)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayGuest {
    pub id: String,
    pub car_name: String,
    pub customer_name: String,
    pub mobile: String,
    pub email: String,
    pub facebook_url: String,
    pub status_label: &'static str,
    pub pending: bool,
    pub can_approve: bool,
    pub overlaps: bool,
    pub start: DateTime<FixedOffset>,
    pub end: DateTime<FixedOffset>,
}

/// People whose booking covers this calendar day. Only for an admin view.
pub fn guests_on_day(cars: &[Car], bookings: &[BookingRow], day: NaiveDate) -> Vec<DayGuest> {
    let manila = crate::time::manila_offset();
    let Some(start) = day
        .and_hms_opt(0, 0, 0)
        .and_then(|naive| naive.and_local_timezone(manila).single())
    else {
        return Vec::new();
    };
    let end = start + Duration::days(1);
    let mut people = Vec::new();
    for row in bookings {
        let Some(status) = row
            .status
            .filter(|status| status.blocks() || *status == Status::Overlapped)
        else {
            continue;
        };
        let overlaps = status == Status::Overlapped || overlaps_confirmed(row, bookings);
        let (row_start, row_end) = match (row.start_at, row.end_at) {
            (Some(row_start), Some(row_end))
                if row_start < row_end && row_start < end && start < row_end =>
            {
                (row_start, row_end)
            }
            _ => continue,
        };
        let car_name = cars
            .iter()
            .find(|car| car.id == row.car_id)
            .map(|car| {
                if car.name.trim().is_empty() {
                    car.id.clone()
                } else {
                    car.name.clone()
                }
            })
            .unwrap_or_else(|| row.car_id.clone());
        people.push(DayGuest {
            id: row.id.clone(),
            car_name,
            customer_name: row.customer_name.clone(),
            mobile: row.mobile.clone(),
            email: row.email.clone(),
            facebook_url: row.facebook_url.clone(),
            status_label: if overlaps {
                "Overlaps a booked time"
            } else {
                status_label(status)
            },
            pending: status == Status::Pending,
            can_approve: status == Status::Pending && !overlaps,
            overlaps,
            start: row_start,
            end: row_end,
        });
    }
    people.sort_by(|left, right| {
        left.start
            .cmp(&right.start)
            .then(left.customer_name.cmp(&right.customer_name))
    });
    people
}

pub fn overlaps_confirmed(row: &BookingRow, bookings: &[BookingRow]) -> bool {
    let Some((start, end)) = booking_window(row) else {
        return false;
    };
    bookings.iter().any(|other| {
        other.id != row.id
            && other.car_id == row.car_id
            && matches!(other.status, Some(Status::Reserved | Status::Out))
            && booking_window(other).is_some_and(|(other_start, other_end)| {
                busy_overlap(start, end, other_start, other_end)
            })
    })
}

pub fn pending_overlaps(approved: &BookingRow, bookings: &[BookingRow]) -> Vec<usize> {
    let Some((start, end)) = booking_window(approved) else {
        return Vec::new();
    };
    bookings
        .iter()
        .filter(|other| {
            other.id != approved.id
                && other.car_id == approved.car_id
                && other.status == Some(Status::Pending)
                && booking_window(other).is_some_and(|(other_start, other_end)| {
                    busy_overlap(start, end, other_start, other_end)
                })
        })
        .map(|other| other.row_number)
        .collect()
}

fn booking_window(row: &BookingRow) -> Option<(DateTime<FixedOffset>, DateTime<FixedOffset>)> {
    match (row.start_at, row.end_at) {
        (Some(start), Some(end)) if start < end => Some((start, end)),
        _ => None,
    }
}

fn status_label(status: Status) -> &'static str {
    match status {
        Status::Pending => "Waiting for a check",
        Status::Reserved => "Booked",
        Status::Out => "Out",
        Status::Returned => "Returned",
        Status::Cancelled => "Cancelled",
        Status::Denied => "Denied",
        Status::Overlapped => "Overlaps a booked time",
    }
}

pub fn overtime_fill(row: &BookingRow) -> Option<OvertimeFill> {
    let returned = row.returned_at?;
    let end = row.end_at?;
    let quoted = row.quoted_php?;
    if row.row_number < 2 {
        return None;
    }
    let hours = overtime_hours(end, returned);
    let php = overtime_php(hours);
    let total = quoted.saturating_add(php);
    if row.overtime_hours == Some(hours)
        && row.overtime_php == Some(php)
        && row.total_php == Some(total)
    {
        return None;
    }
    Some(OvertimeFill {
        row_number: row.row_number,
        hours,
        php,
        total,
    })
}

pub fn show_success(
    id: &str,
    car: &str,
    zone: &str,
    plan: &str,
    days: &str,
    start: &str,
) -> Option<ShownBooking> {
    if !valid_booking_id(id) || car.chars().count() > 200 {
        return None;
    }
    let (zone, plan, days) = selection(zone, plan, days).ok()?;
    let start = floor_minute(parse_when(start)?);
    let price = quoted_php(zone, plan, days)?;
    let end = agreed_end(start, plan, days);
    let car = if car.trim().is_empty() {
        "the car".to_string()
    } else {
        car.trim().to_string()
    };
    Some(ShownBooking {
        id: id.to_string(),
        car,
        start: format_when(start),
        end: format_when(end),
        label: format_php(price),
        detail: describe(zone, plan, days),
    })
}

pub fn success_query(booking: &NewBooking) -> String {
    format!(
        "ok=1&id={}&car={}&zone={}&plan={}&days={}&start={}",
        encode(&booking.id),
        encode(&booking.car_name),
        encode(booking.zone.as_str()),
        encode(booking.plan.as_str()),
        booking.days,
        encode(&format_when(booking.start_at)),
    )
}

pub fn normalize_mobile(input: &str) -> Option<String> {
    let trimmed = input.trim();
    let digits: String = trimmed.chars().filter(|ch| ch.is_ascii_digit()).collect();
    if !(10..=13).contains(&digits.len()) {
        return None;
    }
    if trimmed.starts_with('+') {
        Some(format!("+{digits}"))
    } else {
        Some(digits)
    }
}

fn normalize_name(input: &str) -> Result<String, BookingError> {
    let name = input.trim();
    if name.is_empty() || name.chars().count() > 200 || name.chars().any(|ch| ch.is_control()) {
        return Err(BookingError::Invalid("name"));
    }
    Ok(name.to_string())
}

fn selection(zone: &str, plan: &str, days: &str) -> Result<(Zone, Plan, u32), BookingError> {
    let zone = Zone::parse(zone).ok_or(BookingError::Invalid("choice"))?;
    let plan = Plan::parse(plan).ok_or(BookingError::Invalid("choice"))?;
    let days = match plan {
        Plan::TwelveHour => 1,
        Plan::Daily => {
            let days = days
                .trim()
                .parse::<u32>()
                .map_err(|_| BookingError::Invalid("choice"))?;
            if !(1..=366).contains(&days) {
                return Err(BookingError::Invalid("choice"));
            }
            days
        }
    };
    Ok((zone, plan, days))
}

fn next_booking_id(bookings: &[BookingRow], now: DateTime<FixedOffset>) -> String {
    let day = now.format("%Y%m%d");
    let prefix = format!("bk-{day}-");
    let mut max = 0u32;
    for row in bookings {
        let Some(suffix) = row.id.strip_prefix(&prefix) else {
            continue;
        };
        if let Ok(number) = suffix.parse::<u32>() {
            max = max.max(number);
        }
    }
    format!("{prefix}{next:03}", next = max + 1)
}

fn valid_booking_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("bk-") else {
        return false;
    };
    let Some((date, number)) = rest.split_once('-') else {
        return false;
    };
    date.len() == 8
        && date.chars().all(|ch| ch.is_ascii_digit())
        && (1..=6).contains(&number.len())
        && number.chars().all(|ch| ch.is_ascii_digit())
}

fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::manila_at;
    use chrono::NaiveDate;

    fn car() -> Car {
        Car {
            id: "car-1".to_string(),
            name: "Vios".to_string(),
            plate: "NAZ 1234".to_string(),
            available: true,
            notes: String::new(),
            kind: "sedan".to_string(),
            color: "White".to_string(),
        }
    }

    fn input(start: &str) -> BookingInput {
        BookingInput {
            car_id: "car-1".to_string(),
            customer_name: "Ana Reyes".to_string(),
            mobile: "0917 123 4567".to_string(),
            zone: "metro_manila".to_string(),
            plan: "twelve_hour".to_string(),
            days: "1".to_string(),
            start_at: start.to_string(),
        }
    }

    fn row_from(booking: &NewBooking, status: Status) -> BookingRow {
        BookingRow {
            row_number: 2,
            id: booking.id.clone(),
            car_id: booking.car_id.clone(),
            customer_name: booking.customer_name.clone(),
            mobile: booking.mobile.clone(),
            start_at: Some(booking.start_at),
            end_at: Some(booking.end_at),
            quoted_php: Some(booking.quoted_php),
            status: Some(status),
            returned_at: None,
            overtime_hours: None,
            overtime_php: None,
            total_php: Some(booking.quoted_php),
            email: String::new(),
            facebook_url: String::new(),
            id_type: String::new(),
            id_file: String::new(),
        }
    }

    #[test]
    fn second_overlapping_request_is_refused() {
        let now = manila_at(2026, 11, 29, 12, 0);
        let cars = [car()];
        let first = decide(&cars, &[], &input("2026-11-29 18:00"), now).unwrap();
        assert_eq!(first.quoted_php, 1_500);
        assert_eq!(first.end_at, manila_at(2026, 11, 30, 6, 0));
        assert_eq!(first.mobile, "09171234567");
        assert_eq!(first.values().len(), 20);
        assert_eq!(first.values()[10], "pending");

        let stored = row_from(&first, Status::Reserved);
        let second = decide(&cars, &[stored], &input("2026-11-29 20:00"), now);
        assert_eq!(second, Err(BookingError::Taken));
    }

    #[test]
    fn touching_windows_and_closed_bookings_do_not_block() {
        let now = manila_at(2026, 11, 29, 12, 0);
        let cars = [car()];
        let first = decide(&cars, &[], &input("2026-11-29 18:00"), now).unwrap();
        let mut stored = row_from(&first, Status::Reserved);
        assert_eq!(
            decide(&cars, &[stored.clone()], &input("2026-11-30 06:00"), now),
            Err(BookingError::Taken)
        );
        assert_eq!(
            decide(&cars, &[stored.clone()], &input("2026-11-30 08:00"), now),
            Err(BookingError::Taken)
        );
        assert!(decide(&cars, &[stored.clone()], &input("2026-11-30 09:00"), now).is_ok());

        stored.status = Some(Status::Returned);
        assert!(decide(&cars, &[stored.clone()], &input("2026-11-29 18:00"), now).is_ok());
        stored.status = Some(Status::Cancelled);
        assert!(decide(&cars, &[stored.clone()], &input("2026-11-29 18:00"), now).is_ok());
        stored.status = Some(Status::Out);
        assert_eq!(
            decide(&cars, &[stored], &input("2026-11-29 18:00"), now),
            Err(BookingError::Taken)
        );
    }

    #[test]
    fn another_car_is_independent() {
        let now = manila_at(2026, 11, 29, 12, 0);
        let mut other = car();
        other.id = "car-2".to_string();
        let cars = [car(), other];
        let first = decide(&cars, &[], &input("2026-11-29 18:00"), now).unwrap();
        let mut second_input = input("2026-11-29 18:00");
        second_input.car_id = "car-2".to_string();
        let second = decide(
            &cars,
            &[row_from(&first, Status::Reserved)],
            &second_input,
            now,
        )
        .unwrap();
        assert_eq!(second.car_id, "car-2");
        assert_eq!(second.id, "bk-20261129-002");
    }

    #[test]
    fn refuses_past_unavailable_and_bad_contact() {
        let now = manila_at(2026, 11, 29, 12, 0);
        let mut hidden = car();
        hidden.available = false;
        assert_eq!(
            decide(&[hidden], &[], &input("2026-11-29 18:00"), now),
            Err(BookingError::CarUnavailable)
        );
        let mut unclassified = car();
        unclassified.kind.clear();
        assert_eq!(
            decide(&[unclassified], &[], &input("2026-11-29 18:00"), now),
            Err(BookingError::CarUnavailable)
        );
        assert_eq!(
            decide(&[], &[], &input("2026-11-29 18:00"), now),
            Err(BookingError::CarMissing)
        );
        assert_eq!(
            decide(&[car()], &[], &input("2026-11-29 11:00"), now),
            Err(BookingError::StartInPast)
        );
        let mut nameless = input("2026-11-29 18:00");
        nameless.customer_name.clear();
        assert_eq!(
            decide(&[car()], &[], &nameless, now),
            Err(BookingError::Invalid("name"))
        );
        let mut bad_mobile = input("2026-11-29 18:00");
        bad_mobile.mobile = "123".to_string();
        assert_eq!(
            decide(&[car()], &[], &bad_mobile, now),
            Err(BookingError::Invalid("mobile"))
        );
        assert_eq!(
            decide(&[car()], &[], &input("2026-11-29 18:15"), now),
            Err(BookingError::Invalid("start"))
        );
        assert_eq!(
            decide(&[car()], &[], &input("2026-11-29 18:30"), now),
            Err(BookingError::Invalid("start"))
        );
        assert_eq!(error_step("taken"), 3);
        assert_eq!(error_step("signin"), 1);
        assert_eq!(
            booking_error("taken"),
            Some("The car is already taken for that time.")
        );
    }

    #[test]
    fn daily_price_and_unreadable_row() {
        let now = manila_at(2026, 11, 29, 12, 0);
        let mut daily = input("2026-11-29 18:00");
        daily.zone = "outside_metro".to_string();
        daily.plan = "daily".to_string();
        daily.days = "3".to_string();
        let booked = decide(&[car()], &[], &daily, now).unwrap();
        assert_eq!(booked.quoted_php, 9_000);
        assert_eq!(booked.end_at, manila_at(2026, 12, 2, 18, 0));

        let mut broken = row_from(&booked, Status::Reserved);
        broken.start_at = None;
        assert_eq!(
            decide(&[car()], &[broken], &input("2026-12-03 18:00"), now),
            Err(BookingError::Unreadable)
        );
    }

    #[test]
    fn pending_holds_the_time_and_denied_releases_it() {
        let now = manila_at(2026, 11, 29, 12, 0);
        let booked = decide(&[car()], &[], &input("2026-11-29 18:00"), now).unwrap();
        let pending = row_from(&booked, Status::Pending);
        let mut denied = pending.clone();
        denied.status = Some(Status::Denied);
        assert!(Status::Pending.blocks());
        assert!(!Status::Denied.blocks());
        assert_eq!(
            decide(&[car()], &[pending], &input("2026-11-29 20:00"), now)
                .unwrap_err()
                .code(),
            "taken"
        );
        assert!(decide(&[car()], &[denied], &input("2026-11-29 20:00"), now).is_ok());
    }

    #[test]
    fn twelve_hour_ignores_extra_days() {
        let now = manila_at(2026, 11, 29, 12, 0);
        let mut extra = input("2026-11-29 18:00");
        extra.days = "9".to_string();
        let booked = decide(&[car()], &[], &extra, now).unwrap();
        assert_eq!(booked.days, 1);
        assert_eq!(booked.quoted_php, 1_500);
    }

    #[test]
    fn late_return_fills_three_hours_and_450() {
        let end = manila_at(2026, 11, 30, 15, 0);
        let row = BookingRow {
            row_number: 4,
            id: "bk-20261129-001".to_string(),
            car_id: "car-1".to_string(),
            customer_name: "Ana".to_string(),
            mobile: "09171234567".to_string(),
            start_at: Some(manila_at(2026, 11, 29, 15, 0)),
            end_at: Some(end),
            quoted_php: Some(2_500),
            status: Some(Status::Returned),
            returned_at: Some(manila_at(2026, 11, 30, 17, 5)),
            overtime_hours: None,
            overtime_php: None,
            total_php: Some(2_500),
            email: String::new(),
            facebook_url: String::new(),
            id_type: String::new(),
            id_file: String::new(),
        };
        let fill = overtime_fill(&row).unwrap();
        assert_eq!(fill.hours, 3);
        assert_eq!(fill.php, 450);
        assert_eq!(fill.total, 2_950);
        let mut done = row.clone();
        done.overtime_hours = Some(3);
        done.overtime_php = Some(450);
        done.total_php = Some(2_950);
        assert_eq!(overtime_fill(&done), None);
    }

    #[test]
    fn preview_matches_quotes_and_success_round_trip() {
        let now = manila_at(2026, 11, 29, 12, 0);
        let manila = preview("metro_manila", "twelve_hour", "1", "", now).unwrap();
        assert_eq!(manila.label, "₱1,500");
        let province = preview("outside_metro", "twelve_hour", "4", "", now).unwrap();
        assert_eq!(province.label, "₱2,000");
        let day = preview("metro_manila", "daily", "1", "2026-11-29 18:00", now).unwrap();
        assert_eq!(day.label, "₱2,500");
        assert_eq!(day.end_label, "Agreed return: 2026-11-30 18:00");
        let three = preview("outside_metro", "daily", "3", "", now).unwrap();
        assert_eq!(three.label, "₱9,000");

        let booked = decide(&[car()], &[], &input("2026-11-29 18:00"), now).unwrap();
        let query = success_query(&booked);
        assert!(query.contains("id=bk-20261129-001"));
        assert!(query.contains("zone=metro_manila"));
        let shown = show_success(
            &booked.id,
            &booked.car_name,
            booked.zone.as_str(),
            booked.plan.as_str(),
            &booked.days.to_string(),
            &format_when(booked.start_at),
        )
        .unwrap();
        assert_eq!(shown.label, "₱1,500");
        assert_eq!(shown.end, "2026-11-30 06:00");
        assert_eq!(encode("a&b <"), "a%26b%20%3C");
    }

    #[test]
    fn public_list_shows_open_blocks_only() {
        let now = manila_at(2026, 11, 29, 12, 0);
        let cars = [car()];
        let mut open = row_from(
            &decide(&cars, &[], &input("2026-11-29 18:00"), now).unwrap(),
            Status::Reserved,
        );
        open.customer_name = "Secret Person".to_string();
        open.mobile = "09179998888".to_string();
        let mut finished = open.clone();
        finished.end_at = Some(manila_at(2026, 11, 29, 8, 0));
        finished.start_at = Some(manila_at(2026, 11, 28, 8, 0));
        finished.id = "bk-old".to_string();
        let mut returned = open.clone();
        returned.status = Some(Status::Returned);
        returned.id = "bk-back".to_string();
        let (blocks, incomplete) = public_blocks(&cars, &[open, finished, returned], now);
        assert!(!incomplete);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].car_name, "Vios");
        assert_eq!(blocks[0].car_id, "car-1");
        assert_eq!(blocks[0].start, manila_at(2026, 11, 29, 18, 0));
        assert_eq!(blocks[0].end, manila_at(2026, 11, 30, 6, 0));
        assert_eq!(ready_at(blocks[0].end), manila_at(2026, 11, 30, 9, 0));
    }

    #[test]
    fn open_hours_leave_out_a_held_window() {
        let now = manila_at(2026, 11, 29, 5, 14);
        let blocks = [PublicBlock {
            car_id: "car-1".to_string(),
            car_name: "Car".to_string(),
            start: manila_at(2026, 11, 29, 22, 0),
            end: manila_at(2026, 12, 1, 22, 0),
            pending: false,
            open_ended: false,
        }];
        let hours = |day: u32, month: u32| {
            open_hours(
                NaiveDate::from_ymd_opt(2026, month, day).unwrap(),
                crate::price::Plan::TwelveHour,
                1,
                "car-1",
                &blocks,
                now,
            )
        };
        let december = hours(1, 12);
        assert!(december.is_empty());
        let next_morning = open_hours(
            NaiveDate::from_ymd_opt(2026, 12, 2).unwrap(),
            crate::price::Plan::TwelveHour,
            1,
            "car-1",
            &blocks,
            now,
        );
        assert!(next_morning.contains(&1));
        assert!(!next_morning.contains(&0));
        let november = hours(29, 11);
        assert!(!november.contains(&5));
        assert!(november.contains(&6));
        assert!(november.contains(&7));
        assert!(!november.contains(&8));
        assert!(!november.contains(&10));
        assert!(!november.contains(&4));
        assert!(!november.contains(&11));
        assert!(!november.contains(&22));
        let other_car = open_hours(
            NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            crate::price::Plan::TwelveHour,
            1,
            "car-2",
            &blocks,
            now,
        );
        assert!(other_car.contains(&10));
    }

    #[test]
    fn three_hours_after_a_morning_return_stay_closed() {
        let now = manila_at(2026, 11, 29, 6, 0);
        let blocks = [PublicBlock {
            car_id: "car-2".to_string(),
            car_name: "Stargazer".to_string(),
            start: manila_at(2026, 11, 29, 10, 0),
            end: manila_at(2026, 12, 1, 10, 0),
            pending: false,
            open_ended: false,
        }];
        let hours = open_hours(
            NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            crate::price::Plan::TwelveHour,
            1,
            "car-2",
            &blocks,
            now,
        );
        assert_eq!(hours, (13..24).collect::<Vec<_>>());
    }

    #[test]
    fn a_car_cannot_leave_before_its_start() {
        let now = manila_at(2026, 11, 29, 10, 0);
        assert!(departure_is_due(Some(now), now));
        assert!(departure_is_due(Some(manila_at(2026, 11, 29, 9, 0)), now));
        assert!(!departure_is_due(Some(manila_at(2026, 12, 1, 10, 0)), now));
        assert!(!departure_is_due(None, now));
    }

    #[test]
    fn admin_day_lists_who_covers_that_date() {
        let now = manila_at(2026, 11, 29, 12, 0);
        let cars = [car()];
        let mut held = row_from(
            &decide(&cars, &[], &input("2026-11-29 22:00"), now).unwrap(),
            Status::Reserved,
        );
        held.customer_name = "Ana Reyes".to_string();
        held.email = "ana@example.com".to_string();
        let mut denied = held.clone();
        denied.status = Some(Status::Denied);
        denied.id = "bk-no".to_string();
        denied.customer_name = "Not Shown".to_string();
        let rows = [held, denied];
        let day = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        let people = guests_on_day(&cars, &rows, day);
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].customer_name, "Ana Reyes");
        assert_eq!(people[0].status_label, "Booked");
        let before = NaiveDate::from_ymd_opt(2026, 11, 28).unwrap();
        assert!(guests_on_day(&cars, &rows, before).is_empty());
    }

    #[test]
    fn an_approved_booking_blocks_overlapping_requests() {
        let now = manila_at(2026, 11, 29, 12, 0);
        let cars = [car()];
        let kept = row_from(
            &decide(&cars, &[], &input("2026-11-29 18:00"), now).unwrap(),
            Status::Reserved,
        );
        let mut other = kept.clone();
        other.id = "bk-other".to_string();
        other.row_number = 3;
        other.status = Some(Status::Pending);
        other.customer_name = "Ben Cruz".to_string();
        let mut later = other.clone();
        later.id = "bk-later".to_string();
        later.row_number = 4;
        later.customer_name = "Cara Diaz".to_string();
        later.start_at = Some(manila_at(2026, 12, 2, 10, 0));
        later.end_at = Some(manila_at(2026, 12, 2, 22, 0));
        let rows = [kept.clone(), other.clone(), later];
        assert_eq!(pending_overlaps(&kept, &rows), vec![3]);
        assert!(overlaps_confirmed(&other, &rows));
        let people = guests_on_day(&cars, &rows, NaiveDate::from_ymd_opt(2026, 11, 29).unwrap());
        let ben = people
            .iter()
            .find(|person| person.customer_name == "Ben Cruz")
            .unwrap();
        assert!(!ben.can_approve);
        assert!(ben.overlaps);
        assert_eq!(ben.status_label, "Overlaps a booked time");
        assert!(
            people
                .iter()
                .all(|person| person.customer_name != "Cara Diaz")
        );
        let mut touches = other;
        touches.id = "bk-touch".to_string();
        touches.start_at = kept.end_at;
        touches.end_at = Some(manila_at(2026, 11, 30, 18, 0));
        assert_eq!(pending_overlaps(&kept, &[touches.clone()]), vec![3]);
        let free = ready_at(kept.end_at.unwrap());
        touches.start_at = Some(free);
        touches.end_at = Some(free + Duration::hours(12));
        assert!(pending_overlaps(&kept, &[touches]).is_empty());
    }

    #[test]
    fn mobile_keeps_a_leading_plus() {
        assert_eq!(
            normalize_mobile("+63 917 123 4567").as_deref(),
            Some("+639171234567")
        );
    }
}
