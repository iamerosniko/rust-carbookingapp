use lettre::message::{Mailbox, Message, header::ContentType};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

use crate::config::SmtpConfig;

#[derive(Clone)]
pub struct Mailer {
    transport: Option<AsyncSmtpTransport<Tokio1Executor>>,
    from: String,
    owner: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    Sent,
    Unconfigured,
    Failed,
}

pub struct Letter {
    pub to: String,
    pub subject: String,
    pub body: String,
}

pub struct BookingNotice {
    pub customer_name: String,
    pub email: String,
    pub mobile: String,
    pub facebook_url: String,
    pub car_name: String,
    pub when: String,
    pub price: String,
    pub id: String,
}

impl Mailer {
    pub fn from_config(config: Option<SmtpConfig>) -> Self {
        let Some(config) = config else {
            return Self {
                transport: None,
                from: String::new(),
                owner: String::new(),
            };
        };
        let transport = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)
            .ok()
            .map(|builder| {
                builder
                    .port(config.port)
                    .credentials(Credentials::new(config.username, config.password))
                    .build()
            });
        Self {
            transport,
            from: config.from,
            owner: config.owner,
        }
    }

    pub fn ready(&self) -> bool {
        self.transport.is_some() && !self.from.is_empty()
    }

    pub async fn deliver_to_owner(&self, letter: &Letter) -> Delivery {
        if self.owner.is_empty() {
            return Delivery::Unconfigured;
        }
        let letter = Letter {
            to: self.owner.clone(),
            subject: letter.subject.clone(),
            body: letter.body.clone(),
        };
        self.deliver(&letter).await
    }

    pub async fn deliver(&self, letter: &Letter) -> Delivery {
        let Some(transport) = &self.transport else {
            return Delivery::Unconfigured;
        };
        if self.from.is_empty() {
            return Delivery::Unconfigured;
        }
        let Ok(from) = mailbox(&self.from) else {
            eprintln!("car-booking: MAIL_FROM is not an email address.");
            return Delivery::Failed;
        };
        let Ok(to) = mailbox(&letter.to) else {
            eprintln!("car-booking: the email address could not be used.");
            return Delivery::Failed;
        };
        let message = Message::builder()
            .from(from)
            .to(to)
            .subject(letter.subject.clone())
            .header(ContentType::TEXT_PLAIN)
            .body(letter.body.clone());
        let Ok(message) = message else {
            eprintln!("car-booking: the email could not be built.");
            return Delivery::Failed;
        };
        match transport.send(message).await {
            Ok(_) => Delivery::Sent,
            Err(err) => {
                eprintln!("car-booking: the email could not be sent: {err}");
                Delivery::Failed
            }
        }
    }
}

pub fn clean_reason(raw: &str) -> Option<String> {
    let text = raw.trim().replace("\r\n", "\n").replace('\r', "\n");
    let count = text.chars().count();
    if count == 0 || count > 500 {
        return None;
    }
    if text
        .chars()
        .any(|ch| ch.is_control() && ch != '\n' && ch != '\t')
    {
        return None;
    }
    Some(text)
}

pub fn approved_letter(site: &str, notice: &BookingNotice) -> Letter {
    Letter {
        to: notice.email.clone(),
        subject: format!("Your booking is confirmed · {site}"),
        body: format!(
            "Hello {name},\n\nYour booking is confirmed.\n\nCar: {car}\nWhen: {when}\nPrice: {price}\nReference: {id}\n\nPlease bring the car back by the agreed time. A late return is ₱150 for each started hour.\n\n{site}\n",
            name = notice.customer_name,
            car = notice.car_name,
            when = notice.when,
            price = notice.price,
            id = notice.id,
        ),
    }
}

pub fn cancelled_letter(site: &str, notice: &BookingNotice, reason: &str) -> Letter {
    Letter {
        to: notice.email.clone(),
        subject: format!("Your booking was cancelled · {site}"),
        body: format!(
            "Hello {name},\n\nYour booking was cancelled.\n\nReason:\n{reason}\n\nCar: {car}\nWhen: {when}\nReference: {id}\n\n{site}\n",
            name = notice.customer_name,
            car = notice.car_name,
            when = notice.when,
            id = notice.id,
        ),
    }
}

pub fn owner_letter(site: &str, notice: &BookingNotice) -> Letter {
    Letter {
        to: String::new(),
        subject: format!(
            "New car rental request · {name}",
            name = notice.customer_name
        ),
        body: format!(
            "Someone requested a car rental.\n\nName: {name}\nMobile: {mobile}\nEmail: {email}\nFacebook: {facebook}\nCar: {car}\nWhen: {when}\nPrice: {price}\nReference: {id}\n\nOpen the site and review the request before it is confirmed.\n\n{site}\n",
            name = notice.customer_name,
            mobile = notice.mobile,
            email = notice.email,
            facebook = notice.facebook_url,
            car = notice.car_name,
            when = notice.when,
            price = notice.price,
            id = notice.id,
        ),
    }
}

fn mailbox(value: &str) -> Result<Mailbox, ()> {
    value.trim().parse().map_err(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice() -> BookingNotice {
        BookingNotice {
            customer_name: "Ana Reyes".to_string(),
            email: "ana@example.com".to_string(),
            mobile: "09171234567".to_string(),
            facebook_url: "https://www.facebook.com/ana.reyes".to_string(),
            car_name: "Vios".to_string(),
            when: "2026-11-29 22:00 – 2026-12-01 22:00".to_string(),
            price: "₱1,500".to_string(),
            id: "bk-20261129-001".to_string(),
        }
    }

    #[test]
    fn letters_say_what_happened() {
        let site = "Just Drive Booking Service";
        let approved = approved_letter(site, &notice());
        assert_eq!(approved.to, "ana@example.com");
        assert!(approved.subject.contains("confirmed"));
        assert!(approved.body.contains("₱1,500"));
        assert!(approved.body.contains("bk-20261129-001"));
        assert!(!approved.body.contains("Reason:"));

        let cancelled = cancelled_letter(site, &notice(), "The car is in the shop that day.");
        assert!(cancelled.subject.contains("cancelled"));
        assert!(cancelled.body.contains("The car is in the shop that day."));
        assert!(cancelled.body.contains("Ana Reyes"));

        let owner = owner_letter(site, &notice());
        assert!(owner.body.contains("09171234567"));
        assert!(owner.body.contains("ana@example.com"));
        assert!(owner.subject.contains("Ana Reyes"));
    }

    #[test]
    fn a_reason_is_required_and_bounded() {
        assert_eq!(
            clean_reason("  The car is reserved.  ").as_deref(),
            Some("The car is reserved.")
        );
        assert_eq!(clean_reason("   "), None);
        assert_eq!(clean_reason(&"x".repeat(501)), None);
        assert_eq!(clean_reason("line\nbreak").as_deref(), Some("line\nbreak"));
        assert_eq!(clean_reason("bad\u{0001}char"), None);
    }
}
