use serde_json::Value;

pub const ID_TYPES: &[(&str, &str)] = &[
    ("drivers_license", "Driver's license"),
    ("philsys", "Philippine National ID (PhilSys)"),
    ("passport", "Passport"),
    ("umid", "UMID"),
    ("sss", "SSS"),
    ("philhealth", "PhilHealth"),
    ("postal", "Postal ID"),
    ("voters", "Voter's ID"),
    ("prc", "PRC ID"),
    ("tin", "TIN ID"),
    ("senior", "Senior Citizen ID"),
    ("owwa", "OWWA ID"),
    ("pwd", "PWD ID"),
];

const MAX_ID_BYTES: usize = 8_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedUser {
    pub uid: String,
    pub email: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub email: String,
    pub facebook_url: String,
    pub id_type: String,
}

pub fn id_type_label(code: &str) -> Option<&'static str> {
    ID_TYPES
        .iter()
        .find(|(stored, _)| *stored == code)
        .map(|(_, label)| *label)
}

pub fn check_identity(
    email: &str,
    facebook: &str,
    id_type: &str,
) -> Result<Identity, &'static str> {
    let email = email.trim().to_lowercase();
    if !email_looks_usable(&email) {
        return Err("email");
    }
    let facebook_url = normalize_facebook(facebook).ok_or("facebook")?;
    let id_type = id_type.trim();
    if id_type_label(id_type).is_none() {
        return Err("id");
    }
    Ok(Identity {
        email,
        facebook_url,
        id_type: id_type.to_string(),
    })
}

pub fn sniff_id(bytes: &[u8]) -> Option<&'static str> {
    if bytes.is_empty() || bytes.len() > MAX_ID_BYTES {
        return None;
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n']) {
        Some("png")
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else if bytes.starts_with(b"%PDF-") {
        Some("pdf")
    } else {
        None
    }
}

pub fn content_type_for(file_name: &str) -> Option<&'static str> {
    if !safe_id_file_name(file_name) {
        return None;
    }
    match file_name.rsplit('.').next()? {
        "jpg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "webp" => Some("image/webp"),
        "pdf" => Some("application/pdf"),
        _ => None,
    }
}

pub fn safe_id_file_name(file_name: &str) -> bool {
    let Some((stem, ext)) = file_name.rsplit_once('.') else {
        return false;
    };
    matches!(ext, "jpg" | "png" | "webp" | "pdf")
        && stem.starts_with("bk-")
        && stem.len() <= 48
        && stem
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

pub fn verified_user(body: &Value) -> Result<VerifiedUser, &'static str> {
    let user = body
        .get("users")
        .and_then(|users| users.get(0))
        .ok_or("signin")?;
    if user.get("emailVerified").and_then(Value::as_bool) != Some(true) {
        return Err("email");
    }
    let email = user
        .get("email")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_lowercase();
    if !email_looks_usable(&email) {
        return Err("email");
    }
    let uid = user
        .get("localId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if uid.is_empty() || uid.len() > 128 {
        return Err("signin");
    }
    Ok(VerifiedUser { uid, email })
}

pub fn normalize_facebook(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty()
        || trimmed.len() > 300
        || trimmed
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return None;
    }
    let with_scheme = if let Some(rest) = trimmed.strip_prefix("https://") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        rest
    } else if trimmed.starts_with("facebook.com")
        || trimmed.starts_with("www.facebook.com")
        || trimmed.starts_with("m.facebook.com")
        || trimmed.starts_with("fb.com")
        || trimmed.starts_with("www.fb.com")
        || trimmed.starts_with("m.fb.com")
    {
        trimmed
    } else {
        return None;
    };
    let (host_and_port, rest) = with_scheme.split_once('/').unwrap_or((with_scheme, ""));
    let host = host_and_port
        .split('@')
        .next_back()?
        .split(':')
        .next()?
        .to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    if !matches!(
        host,
        "facebook.com" | "m.facebook.com" | "fb.com" | "m.fb.com"
    ) {
        return None;
    }
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let path = path.trim_matches('/');
    if path.is_empty()
        || path.contains("..")
        || path.contains('\\')
        || path.eq_ignore_ascii_case("login")
        || path.eq_ignore_ascii_case("home.php")
    {
        return None;
    }
    if path.eq_ignore_ascii_case("profile.php") {
        let id = query_param(query, "id")?;
        if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) || id.len() > 30 {
            return None;
        }
        return Some(format!("https://www.facebook.com/profile.php?id={id}"));
    }
    if path.contains('?') || path.contains('#') {
        return None;
    }
    Some(format!("https://www.facebook.com/{path}"))
}

fn query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key).then_some(value)
    })
}

fn email_looks_usable(email: &str) -> bool {
    let mut parts = email.split('@');
    let local = parts.next().unwrap_or("");
    let host = parts.next().unwrap_or("");
    parts.next().is_none()
        && !local.is_empty()
        && host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && email.len() <= 200
        && email
            .bytes()
            .all(|byte| byte.is_ascii() && !byte.is_ascii_whitespace())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn facebook_profile_links() {
        assert_eq!(
            normalize_facebook("https://www.facebook.com/juan.delacruz").as_deref(),
            Some("https://www.facebook.com/juan.delacruz")
        );
        assert_eq!(
            normalize_facebook("facebook.com/juan").as_deref(),
            Some("https://www.facebook.com/juan")
        );
        assert_eq!(
            normalize_facebook("https://facebook.com/profile.php?id=1000123").as_deref(),
            Some("https://www.facebook.com/profile.php?id=1000123")
        );
        assert_eq!(normalize_facebook("https://facebook.com/"), None);
        assert_eq!(
            normalize_facebook("https://evil.com/facebook.com/juan"),
            None
        );
        assert_eq!(normalize_facebook("javascript:alert(1)"), None);
    }

    #[test]
    fn identity_requires_a_known_id_and_a_profile() {
        let ok = check_identity(
            "Ana@Example.com",
            "https://facebook.com/ana.reyes",
            "drivers_license",
        )
        .unwrap();
        assert_eq!(ok.email, "ana@example.com");
        assert_eq!(ok.id_type, "drivers_license");
        assert!(check_identity("ana@example.com", "https://facebook.com/ana", "selfie").is_err());
        assert!(check_identity("not-an-email", "https://facebook.com/ana", "passport").is_err());
    }

    #[test]
    fn sniff_accepts_photos_and_pdfs_only() {
        assert_eq!(sniff_id(&[0xFF, 0xD8, 0xFF, 0x00]), Some("jpg"));
        assert_eq!(
            sniff_id(&[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n']),
            Some("png")
        );
        assert_eq!(sniff_id(b"%PDF-1.7"), Some("pdf"));
        assert_eq!(sniff_id(b"<html>"), None);
        assert_eq!(sniff_id(&[]), None);
        assert!(safe_id_file_name("bk-20261129-001.jpg"));
        assert!(!safe_id_file_name("../secret.jpg"));
        assert!(!safe_id_file_name("notes.jpg"));
    }

    #[test]
    fn lookup_requires_a_verified_email() {
        let body = json!({
            "users": [{
                "localId": "abc",
                "email": "Ana@Example.com",
                "emailVerified": true
            }]
        });
        let user = verified_user(&body).unwrap();
        assert_eq!(user.email, "ana@example.com");
        let unverified = json!({
            "users": [{ "localId": "abc", "email": "ana@example.com", "emailVerified": false }]
        });
        assert_eq!(verified_user(&unverified), Err("email"));
    }
}
