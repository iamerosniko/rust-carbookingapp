use std::collections::HashMap;
use std::io::Read;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use car_booking::identity::{VerifiedUser, verified_user};

const SESSION_SECONDS: u64 = 12 * 60 * 60;

#[derive(Clone)]
pub struct Session {
    pub email: String,
    pub admin: bool,
    pub expires_at: u64,
}

pub struct Sessions {
    inner: Mutex<HashMap<String, Session>>,
}

impl Sessions {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
        }
    }

    pub fn insert(&self, session: Session) -> Option<String> {
        let id = random_id()?;
        let mut map = self.inner.lock().ok()?;
        let now = now_secs();
        map.retain(|_, item| item.expires_at > now);
        map.insert(id.clone(), session);
        Some(id)
    }

    pub fn get(&self, id: &str) -> Option<Session> {
        if id.len() != 32 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let mut map = self.inner.lock().ok()?;
        let now = now_secs();
        match map.get(id) {
            Some(session) if session.expires_at > now => Some(session.clone()),
            Some(_) => {
                map.remove(id);
                None
            }
            None => None,
        }
    }

    pub fn remove(&self, id: &str) {
        if let Ok(mut map) = self.inner.lock() {
            map.remove(id);
        }
    }
}

pub fn fresh_session(email: String, admin: bool) -> Session {
    Session {
        email,
        admin,
        expires_at: now_secs().saturating_add(SESSION_SECONDS),
    }
}

pub fn cookie_value(raw: &str, name: &str) -> Option<String> {
    raw.split(';').find_map(|part| {
        let (key, value) = part.trim().split_once('=')?;
        (key == name).then(|| value.trim().to_string())
    })
}

pub fn session_cookie(id: &str, max_age: u32) -> String {
    format!("session={id}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age}")
}

pub async fn verify_firebase(
    http: &reqwest::Client,
    api_key: &str,
    id_token: &str,
) -> Result<VerifiedUser, &'static str> {
    if id_token.len() < 20
        || id_token.len() > 4096
        || id_token
            .bytes()
            .any(|byte| !byte.is_ascii() || byte.is_ascii_whitespace())
    {
        return Err("signin");
    }
    let url = format!("https://identitytoolkit.googleapis.com/v1/accounts:lookup?key={api_key}");
    let response = http
        .post(url)
        .json(&serde_json::json!({ "idToken": id_token }))
        .send()
        .await
        .map_err(|_| "signin")?;
    if !response.status().is_success() {
        return Err("signin");
    }
    let body: Value = response.json().await.map_err(|_| "signin")?;
    verified_user(&body)
}

fn random_id() -> Option<String> {
    let mut bytes = [0_u8; 16];
    let mut file = std::fs::File::open("/dev/urandom").ok()?;
    file.read_exact(&mut bytes).ok()?;
    Some(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}
