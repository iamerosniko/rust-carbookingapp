use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

pub struct SheetConfig {
    pub spreadsheet_id: String,
    pub service_account_json: String,
}

#[derive(Clone)]
pub struct FirebaseConfig {
    pub project_id: String,
    pub api_key: String,
    pub auth_domain: String,
}

pub fn firebase() -> Option<FirebaseConfig> {
    let project_id = lookup("FIREBASE_PROJECT_ID")?;
    let api_key = lookup("FIREBASE_API_KEY")?;
    if !valid_project_id(&project_id) || !valid_api_key(&api_key) {
        return None;
    }
    let auth_domain =
        lookup("FIREBASE_AUTH_DOMAIN").unwrap_or_else(|| format!("{project_id}.firebaseapp.com"));
    if !valid_auth_domain(&auth_domain) {
        return None;
    }
    Some(FirebaseConfig {
        project_id,
        api_key,
        auth_domain,
    })
}

pub fn admin_emails() -> Vec<String> {
    lookup("ADMIN_EMAILS")
        .map(|value| {
            value
                .split(',')
                .map(|email| email.trim().to_lowercase())
                .filter(|email| !email.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

pub fn site_title() -> String {
    const DEFAULT: &str = "Just Drive Booking Service";
    let Some(value) = lookup("SITE_TITLE") else {
        return DEFAULT.to_string();
    };
    if value.chars().count() > 80 || value.chars().any(|ch| ch.is_control()) {
        DEFAULT.to_string()
    } else {
        value
    }
}

pub fn database_path() -> PathBuf {
    lookup("DATABASE_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data/booking.sqlite"))
}

pub fn car_name() -> String {
    let Some(value) = lookup("CAR_NAME") else {
        return "Car".to_string();
    };
    if value.chars().count() > 80 || value.chars().any(|ch| ch.is_control()) {
        "Car".to_string()
    } else {
        value
    }
}

pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub from: String,
    pub owner: String,
}

pub fn smtp(owner_fallback: &str) -> Option<SmtpConfig> {
    let host = lookup("SMTP_HOST")?;
    let username = lookup("SMTP_USERNAME")?;
    let password = lookup("SMTP_PASSWORD")?;
    if !plausible_host(&host) || !plausible_mailbox(&username) || password.chars().count() > 200 {
        return None;
    }
    let from = lookup("MAIL_FROM").unwrap_or_else(|| username.clone());
    if !plausible_from(&from) {
        return None;
    }
    let owner = lookup("MAIL_TO").unwrap_or_else(|| owner_fallback.trim().to_string());
    if !plausible_mailbox(&owner) {
        return None;
    }
    let port = lookup("SMTP_PORT")
        .and_then(|value| value.parse().ok())
        .filter(|port| *port > 0)
        .unwrap_or(587);
    Some(SmtpConfig {
        host,
        port,
        username,
        password,
        from,
        owner,
    })
}

pub fn port() -> u16 {
    lookup("PORT")
        .and_then(|value| value.parse().ok())
        .filter(|port| *port > 0)
        .unwrap_or(3000)
}

pub fn sheet() -> Result<SheetConfig, &'static str> {
    let Some(spreadsheet_id) = lookup("SPREADSHEET_ID") else {
        return Err("SPREADSHEET_ID is not set.");
    };
    if !valid_spreadsheet_id(&spreadsheet_id) {
        return Err("SPREADSHEET_ID is not a spreadsheet id.");
    }
    let Some(service_account_json) = service_account_json() else {
        return Err(
            "Set the service account key in secrets/service-account.json or GOOGLE_SERVICE_ACCOUNT_JSON.",
        );
    };
    Ok(SheetConfig {
        spreadsheet_id,
        service_account_json,
    })
}

fn service_account_json() -> Option<String> {
    if let Some(json) = lookup("GOOGLE_SERVICE_ACCOUNT_JSON") {
        return Some(json);
    }
    let path = lookup("GOOGLE_SERVICE_ACCOUNT_FILE")
        .unwrap_or_else(|| "secrets/service-account.json".to_string());
    match fs::read_to_string(&path) {
        Ok(json) if !json.trim().is_empty() => Some(json),
        Ok(_) => None,
        Err(_) => None,
    }
}

fn valid_project_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
}

fn valid_api_key(key: &str) -> bool {
    key.len() >= 20
        && key.len() <= 200
        && key
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

fn valid_auth_domain(domain: &str) -> bool {
    domain.len() <= 200
        && domain.contains('.')
        && domain
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '-')
}

fn plausible_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 200
        && !host.contains(' ')
        && host
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '-')
}

fn plausible_mailbox(value: &str) -> bool {
    let mut parts = value.split('@');
    let local = parts.next().unwrap_or("");
    let host = parts.next().unwrap_or("");
    parts.next().is_none()
        && !local.is_empty()
        && host.contains('.')
        && value.len() <= 200
        && value
            .chars()
            .all(|ch| ch.is_ascii() && !ch.is_whitespace() && !ch.is_control())
}

fn plausible_from(value: &str) -> bool {
    if let Some((name, rest)) = value.rsplit_once('<') {
        let email = rest.trim().trim_end_matches('>').trim();
        return name.len() <= 80
            && !name.chars().any(|ch| ch.is_control())
            && plausible_mailbox(email);
    }
    plausible_mailbox(value)
}

fn valid_spreadsheet_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

fn lookup(key: &str) -> Option<String> {
    if let Ok(value) = std::env::var(key) {
        let value = value.trim().to_string();
        if !value.is_empty() {
            return Some(value);
        }
    }
    dotenv().get(key).cloned()
}

fn dotenv() -> HashMap<String, String> {
    let Ok(text) = fs::read_to_string(".env") else {
        return HashMap::new();
    };
    let mut map = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim().trim_matches('"').trim().to_string();
        if !value.is_empty() {
            map.insert(key.trim().to_string(), value);
        }
    }
    map
}
