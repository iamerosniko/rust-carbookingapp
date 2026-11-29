use chrono::{DateTime, FixedOffset, Utc};
use serde::Serialize;
use serde_json::Value;

use crate::booking::{BookingRow, Car, NewBooking, OvertimeFill, Status, overtime_fill};
use crate::time::{parse_when, serial_to_manila};

const CAR_HEADERS: [&str; 5] = ["id", "name", "plate", "available", "notes"];
const BOOKING_HEADERS: [&str; 20] = [
    "id",
    "car_id",
    "customer_name",
    "mobile",
    "zone",
    "plan",
    "days",
    "start_at",
    "end_at",
    "quoted_php",
    "status",
    "returned_at",
    "overtime_hours",
    "overtime_php",
    "total_php",
    "created_at",
    "email",
    "facebook_url",
    "id_type",
    "id_file",
];

#[derive(Debug)]
pub enum SheetError {
    Config(&'static str),
    Auth(&'static str),
    Api(String),
}

impl std::fmt::Display for SheetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Config(message) => f.write_str(message),
            Self::Auth(message) => f.write_str(message),
            Self::Api(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for SheetError {}

pub struct SheetSnapshot {
    pub cars: Vec<Car>,
    pub bookings: Vec<BookingRow>,
}

struct Account {
    client_email: String,
    private_key: String,
    token_uri: String,
}

#[derive(Clone)]
struct CachedToken {
    access_token: String,
    expires_at: i64,
}

pub struct SheetClient {
    spreadsheet_id: String,
    account: Account,
    http: reqwest::Client,
    token: tokio::sync::Mutex<Option<CachedToken>>,
}

impl SheetClient {
    pub fn from_env() -> Result<Self, SheetError> {
        let config = crate::config::sheet().map_err(SheetError::Config)?;
        Self::new(config.spreadsheet_id, &config.service_account_json)
    }

    pub fn new(spreadsheet_id: String, json_text: &str) -> Result<Self, SheetError> {
        let value: Value = serde_json::from_str(json_text.trim())
            .map_err(|_| SheetError::Config("The service account key is not JSON."))?;
        let client_email = value["client_email"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_string();
        let private_key = normalize_pem(value["private_key"].as_str().unwrap_or(""));
        if !client_email.contains('@') || !private_key.contains("BEGIN PRIVATE KEY") {
            return Err(SheetError::Config(
                "The service account key is missing its email or private key.",
            ));
        }
        let token_uri = value["token_uri"]
            .as_str()
            .map(str::trim)
            .filter(|uri| uri.starts_with("https://"))
            .unwrap_or("https://oauth2.googleapis.com/token")
            .to_string();
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .map_err(|_| SheetError::Api("Could not start the HTTP client.".into()))?;
        Ok(Self {
            spreadsheet_id,
            account: Account {
                client_email,
                private_key,
                token_uri,
            },
            http,
            token: tokio::sync::Mutex::new(None),
        })
    }

    pub async fn list_cars(&self) -> Result<Vec<Car>, SheetError> {
        let values = self.get_values("Cars!A:E").await?;
        parse_cars(&values)
    }

    pub async fn load(&self) -> Result<SheetSnapshot, SheetError> {
        let cars = self.list_cars().await?;
        let values = self.get_values("Bookings!A:T").await?;
        let bookings = parse_bookings(&values)?;
        let fills: Vec<_> = bookings.iter().filter_map(overtime_fill).collect();
        if !fills.is_empty()
            && let Err(err) = self.write_overtime(&fills).await
        {
            eprintln!("car-booking: overtime update: {err}");
        }
        Ok(SheetSnapshot { cars, bookings })
    }

    pub async fn append(&self, booking: &NewBooking) -> Result<(), SheetError> {
        let url = format!(
            "https://sheets.googleapis.com/v4/spreadsheets/{}/values/{}:append?valueInputOption=RAW&insertDataOption=INSERT_ROWS",
            self.spreadsheet_id,
            encode("Bookings!A:T"),
        );
        let body = serde_json::json!({ "values": [booking.values()] });
        let (status, text) = self.request(Method::Post(body), &url).await?;
        if !status.is_success() {
            return Err(SheetError::Api(api_message(status, &text)));
        }
        Ok(())
    }

    pub async fn set_status(&self, row_number: usize, status: Status) -> Result<(), SheetError> {
        if row_number < 2 {
            return Err(SheetError::Api("Refusing to write the header row.".into()));
        }
        let range = format!("Bookings!K{row_number}");
        let url = format!(
            "https://sheets.googleapis.com/v4/spreadsheets/{}/values/{}?valueInputOption=RAW",
            self.spreadsheet_id,
            encode(&range),
        );
        let body = serde_json::json!({ "values": [[status.as_str()]] });
        let (http_status, text) = self.request(Method::Put(body), &url).await?;
        if !http_status.is_success() {
            return Err(SheetError::Api(api_message(http_status, &text)));
        }
        Ok(())
    }

    async fn write_overtime(&self, fills: &[OvertimeFill]) -> Result<(), SheetError> {
        if fills.iter().any(|fill| fill.row_number < 2) {
            return Err(SheetError::Api("Refusing to write the header row.".into()));
        }
        let data: Vec<_> = fills
            .iter()
            .map(|fill| {
                serde_json::json!({
                    "range": format!("Bookings!M{}:O{}", fill.row_number, fill.row_number),
                    "values": [[
                        fill.hours.to_string(),
                        fill.php.to_string(),
                        fill.total.to_string(),
                    ]],
                })
            })
            .collect();
        let url = format!(
            "https://sheets.googleapis.com/v4/spreadsheets/{}/values:batchUpdate",
            self.spreadsheet_id
        );
        let body = serde_json::json!({
            "valueInputOption": "RAW",
            "data": data,
        });
        let (status, text) = self.request(Method::Post(body), &url).await?;
        if !status.is_success() {
            return Err(SheetError::Api(api_message(status, &text)));
        }
        Ok(())
    }

    async fn get_values(&self, range: &str) -> Result<Vec<Vec<Value>>, SheetError> {
        let url = format!(
            "https://sheets.googleapis.com/v4/spreadsheets/{}/values/{}?valueRenderOption=UNFORMATTED_VALUE",
            self.spreadsheet_id,
            encode(range),
        );
        let (status, text) = self.request(Method::Get, &url).await?;
        if !status.is_success() {
            return Err(SheetError::Api(api_message(status, &text)));
        }
        let parsed: Value = serde_json::from_str(&text)
            .map_err(|_| SheetError::Api("Sheets returned an unreadable response.".into()))?;
        let Some(rows) = parsed.get("values") else {
            return Ok(Vec::new());
        };
        serde_json::from_value(rows.clone())
            .map_err(|_| SheetError::Api("Sheets returned an unreadable table.".into()))
    }

    async fn request(
        &self,
        method: Method,
        url: &str,
    ) -> Result<(reqwest::StatusCode, String), SheetError> {
        let mut refreshed = false;
        loop {
            let token = self.token().await?;
            let builder = match &method {
                Method::Get => self.http.get(url),
                Method::Post(body) => self.http.post(url).json(body),
                Method::Put(body) => self.http.put(url).json(body),
            };
            let response = builder
                .bearer_auth(&token)
                .send()
                .await
                .map_err(|err| SheetError::Api(brief(&err.to_string())))?;
            let status = response.status();
            if status == reqwest::StatusCode::UNAUTHORIZED && !refreshed {
                refreshed = true;
                *self.token.lock().await = None;
                continue;
            }
            let text = response
                .text()
                .await
                .map_err(|err| SheetError::Api(brief(&err.to_string())))?;
            return Ok((status, text));
        }
    }

    async fn token(&self) -> Result<String, SheetError> {
        let mut guard = self.token.lock().await;
        let now = Utc::now().timestamp();
        if let Some(cached) = guard.as_ref()
            && cached.expires_at > now + 30
        {
            return Ok(cached.access_token.clone());
        }
        let fresh = self.fetch_token().await?;
        let access_token = fresh.access_token.clone();
        *guard = Some(fresh);
        Ok(access_token)
    }

    async fn fetch_token(&self) -> Result<CachedToken, SheetError> {
        let assertion = self.assertion()?;
        let body = format!(
            "grant_type={}&assertion={}",
            encode("urn:ietf:params:oauth:grant-type:jwt-bearer"),
            encode(&assertion),
        );
        let response = self
            .http
            .post(&self.account.token_uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await
            .map_err(|err| SheetError::Api(brief(&err.to_string())))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|err| SheetError::Api(brief(&err.to_string())))?;
        if !status.is_success() {
            return Err(SheetError::Api(api_message(status, &text)));
        }
        let parsed: Value = serde_json::from_str(&text)
            .map_err(|_| SheetError::Api("Google auth returned an unreadable response.".into()))?;
        let access_token = parsed["access_token"]
            .as_str()
            .filter(|token| !token.is_empty())
            .ok_or(SheetError::Api(
                "Google auth did not return a token.".into(),
            ))?
            .to_string();
        let expires_in = parsed["expires_in"]
            .as_i64()
            .unwrap_or(3600)
            .clamp(60, 3600);
        Ok(CachedToken {
            access_token,
            expires_at: Utc::now().timestamp() + expires_in,
        })
    }

    fn assertion(&self) -> Result<String, SheetError> {
        let now = Utc::now().timestamp();
        let claims = Claims {
            iss: &self.account.client_email,
            scope: "https://www.googleapis.com/auth/spreadsheets",
            aud: &self.account.token_uri,
            iat: now - 60,
            exp: now + 3600,
        };
        let key = jsonwebtoken::EncodingKey::from_rsa_pem(self.account.private_key.as_bytes())
            .map_err(|_| SheetError::Auth("The service account key could not be used."))?;
        let header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256);
        jsonwebtoken::encode(&header, &claims, &key)
            .map_err(|_| SheetError::Auth("The service account key could not be used."))
    }
}

enum Method {
    Get,
    Post(Value),
    Put(Value),
}

#[derive(Serialize)]
struct Claims<'a> {
    iss: &'a str,
    scope: &'a str,
    aud: &'a str,
    iat: i64,
    exp: i64,
}

pub fn parse_cars(values: &[Vec<Value>]) -> Result<Vec<Car>, SheetError> {
    let header = values
        .first()
        .ok_or_else(|| header_error("Cars", &CAR_HEADERS))?;
    if !header_matches(header, &CAR_HEADERS) {
        return Err(header_error("Cars", &CAR_HEADERS));
    }
    let mut cars = Vec::new();
    for row in values.iter().skip(1) {
        let id = cell_str(row, 0);
        if id.is_empty() {
            continue;
        }
        cars.push(Car {
            id,
            name: cell_str(row, 1),
            plate: cell_str(row, 2),
            available: cell_str(row, 3).eq_ignore_ascii_case("yes"),
            notes: cell_str(row, 4),
            kind: String::new(),
            color: String::new(),
        });
    }
    Ok(cars)
}

pub fn parse_bookings(values: &[Vec<Value>]) -> Result<Vec<BookingRow>, SheetError> {
    let header = values
        .first()
        .ok_or_else(|| header_error("Bookings", &BOOKING_HEADERS))?;
    if !header_matches(header, &BOOKING_HEADERS) {
        return Err(header_error("Bookings", &BOOKING_HEADERS));
    }
    let mut bookings = Vec::new();
    for (index, row) in values.iter().enumerate().skip(1) {
        let car_id = cell_str(row, 1);
        if car_id.is_empty() && cell_str(row, 0).is_empty() {
            continue;
        }
        if car_id.is_empty() {
            continue;
        }
        bookings.push(BookingRow {
            row_number: index + 1,
            id: cell_str(row, 0),
            car_id,
            customer_name: cell_str(row, 2),
            mobile: cell_str(row, 3),
            start_at: cell_datetime(row, 7),
            end_at: cell_datetime(row, 8),
            quoted_php: cell_u32(row, 9),
            status: Status::parse(&cell_str(row, 10)),
            returned_at: cell_datetime(row, 11),
            overtime_hours: cell_u32(row, 12),
            overtime_php: cell_u32(row, 13),
            total_php: cell_u32(row, 14),
            email: cell_str(row, 16),
            facebook_url: cell_str(row, 17),
            id_type: cell_str(row, 18),
            id_file: cell_str(row, 19),
        });
    }
    Ok(bookings)
}

fn header_matches(row: &[Value], expected: &[&str]) -> bool {
    expected
        .iter()
        .enumerate()
        .all(|(index, name)| cell_str(row, index) == *name)
}

fn header_error(tab: &str, expected: &[&str]) -> SheetError {
    SheetError::Api(format!(
        "The {tab} tab header must be: {}.",
        expected.join(", ")
    ))
}

fn cell_str(row: &[Value], index: usize) -> String {
    match row.get(index) {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Number(number)) => match number.as_i64() {
            Some(value) => value.to_string(),
            None => number.to_string(),
        },
        Some(Value::Bool(value)) => value.to_string(),
        _ => String::new(),
    }
}

fn cell_u32(row: &[Value], index: usize) -> Option<u32> {
    match row.get(index)? {
        Value::Number(number) => whole_u32(number.as_f64()?),
        Value::String(text) => {
            let text = text.trim();
            if text.is_empty() {
                None
            } else if let Ok(value) = text.parse::<u32>() {
                Some(value)
            } else {
                whole_u32(text.parse().ok()?)
            }
        }
        _ => None,
    }
}

fn whole_u32(value: f64) -> Option<u32> {
    if !value.is_finite() || value < 0.0 || value > f64::from(u32::MAX) {
        return None;
    }
    let rounded = value.round();
    if (value - rounded).abs() > 0.001 {
        return None;
    }
    Some(rounded as u32)
}

fn cell_datetime(row: &[Value], index: usize) -> Option<DateTime<FixedOffset>> {
    match row.get(index)? {
        Value::Number(number) => serial_to_manila(number.as_f64()?),
        Value::String(text) => {
            let text = text.trim();
            if text.is_empty() {
                None
            } else {
                parse_when(text).or_else(|| text.parse::<f64>().ok().and_then(serial_to_manila))
            }
        }
        _ => None,
    }
}

fn normalize_pem(key: &str) -> String {
    let mut pem = if key.contains('\n') {
        key.to_string()
    } else {
        key.replace("\\n", "\n")
    };
    if !pem.ends_with('\n') {
        pem.push('\n');
    }
    pem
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

fn brief(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= 240 {
        flat
    } else {
        let mut short: String = flat.chars().take(240).collect();
        short.push('…');
        short
    }
}

fn api_message(status: reqwest::StatusCode, body: &str) -> String {
    if let Ok(value) = serde_json::from_str::<Value>(body) {
        if let Some(message) = value["error"]["message"].as_str() {
            return format!("{status}: {message}");
        }
        if let Some(message) = value["error_description"].as_str() {
            return format!("{status}: {message}");
        }
    }
    format!("{status}: {}", brief(body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::manila_at;
    use serde_json::Number;

    fn strings(cells: &[&str]) -> Vec<Value> {
        cells
            .iter()
            .map(|cell| Value::String((*cell).to_string()))
            .collect()
    }

    #[test]
    fn reads_an_available_car_and_hides_a_no() {
        let grid = vec![
            strings(&CAR_HEADERS),
            strings(&["car-1", "Vios", "NAZ 1234", "YES", "aircon"]),
            strings(&["car-2", "Innova", "ABC 111", "no", ""]),
        ];
        let cars = parse_cars(&grid).unwrap();
        assert_eq!(cars.len(), 2);
        assert!(cars[0].available);
        assert_eq!(cars[0].name, "Vios");
        assert!(!cars[1].available);
    }

    #[test]
    fn rejects_a_wrong_header() {
        let grid = vec![strings(&["id", "title"])];
        assert!(parse_cars(&grid).is_err());
    }

    #[test]
    fn reads_a_return_and_computes_overtime() {
        let mut row = strings(&[
            "bk-20261129-001",
            "car-1",
            "Ana",
            "09171234567",
            "metro_manila",
            "daily",
            "1",
            "2026-11-29 15:00",
            "2026-11-30 15:00",
            "",
            "returned",
            "",
            "",
            "",
            "2500",
            "2026-11-29 12:00:00",
        ]);
        row[9] = Value::Number(Number::from(2500));
        let utc = chrono::NaiveDate::from_ymd_opt(2026, 11, 30)
            .unwrap()
            .and_hms_opt(17, 5, 0)
            .unwrap()
            .and_utc();
        let serial = 25569.0 + (utc.timestamp() as f64) / 86400.0;
        row[11] = Value::Number(Number::from_f64(serial).unwrap());
        let grid = vec![strings(&BOOKING_HEADERS), row];
        let bookings = parse_bookings(&grid).unwrap();
        assert_eq!(bookings[0].row_number, 2);
        assert_eq!(bookings[0].status, Some(Status::Returned));
        assert_eq!(
            bookings[0].returned_at,
            Some(manila_at(2026, 11, 30, 17, 5))
        );
        let fill = overtime_fill(&bookings[0]).unwrap();
        assert_eq!((fill.hours, fill.php, fill.total), (3, 450, 2_950));
    }
}
