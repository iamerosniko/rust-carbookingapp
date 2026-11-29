mod session;
mod web;

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Form, Multipart, Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use car_booking::booking::{
    BookingInput, Status, booking_error, car_kind_label, clean_fleet_car, decide, error_message,
    departure_is_due, error_step, guests_on_day, offer_label, overlaps_confirmed,
    pending_overlaps, preview,
    public_blocks, show_success, success_query, CAR_KINDS,
};
use car_booking::config::FirebaseConfig;
use car_booking::db::Store;
use car_booking::identity::{
    check_identity, content_type_for, id_type_label, safe_id_file_name, sniff_id,
};
use car_booking::mail::{
    BookingNotice, Delivery, Mailer, approved_letter, cancelled_letter, clean_reason, owner_letter,
};
use car_booking::price::format_php;
use car_booking::time::{format_when, is_whole_hour, manila_now, parse_when, whole_hour_start};
use session::Sessions;
use web::{
    AdminPage, AdminRow, BookedPage, BookedRow, BookedView, FleetPage, HomeForm, HomePage,
    ResultPage,
};

#[derive(Clone)]
struct AppState {
    store: Arc<Store>,
    book_lock: Arc<Mutex<()>>,
    sessions: Arc<Sessions>,
    firebase: Option<FirebaseConfig>,
    admins: Vec<String>,
    http: reqwest::Client,
    mail: Mailer,
}

#[derive(Deserialize, Default)]
struct HomeQuery {
    car_id: Option<String>,
    car_type: Option<String>,
    zone: Option<String>,
    plan: Option<String>,
    days: Option<String>,
    start_at: Option<String>,
    start_date: Option<String>,
    start_hour: Option<String>,
    step: Option<String>,
    customer_name: Option<String>,
    mobile: Option<String>,
    facebook_url: Option<String>,
    id_type: Option<String>,
    month: Option<String>,
    day: Option<String>,
    error: Option<String>,
    note: Option<String>,
}

#[derive(Deserialize)]
struct TokenForm {
    id_token: String,
}

#[derive(Deserialize)]
struct ReviewForm {
    id: String,
    decision: String,
    return_to: Option<String>,
    #[serde(default)]
    reason: String,
}

#[derive(Deserialize, Default)]
struct AdminQuery {
    note: Option<String>,
}

#[derive(Deserialize, Default)]
struct ResultQuery {
    ok: Option<String>,
    error: Option<String>,
    id: Option<String>,
    car: Option<String>,
    zone: Option<String>,
    plan: Option<String>,
    days: Option<String>,
    start: Option<String>,
}

#[derive(Serialize)]
struct QuoteBody {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    warning: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[tokio::main]
async fn main() {
    let database_path = car_booking::config::database_path();
    let store = match Store::open(&database_path) {
        Ok(store) => Arc::new(store),
        Err(err) => {
            eprintln!("car-booking: {err}");
            std::process::exit(1);
        }
    };
    eprintln!(
        "car-booking: bookings are stored in {}",
        database_path.display()
    );
    let firebase = car_booking::config::firebase();
    if firebase.is_none() {
        eprintln!(
            "car-booking: Firebase sign-in is not set. Booking stays closed until FIREBASE_PROJECT_ID and FIREBASE_API_KEY are set."
        );
    }
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .expect("HTTP client");
    let admins = car_booking::config::admin_emails();
    let mail = Mailer::from_config(car_booking::config::smtp(
        admins.first().map(String::as_str).unwrap_or(""),
    ));
    if mail.ready() {
        eprintln!("car-booking: email is ready.");
    } else {
        eprintln!(
            "car-booking: email is not set. Set SMTP_HOST, SMTP_USERNAME, and SMTP_PASSWORD to mail the customer and yourself."
        );
    }
    let state = AppState {
        store,
        book_lock: Arc::new(Mutex::new(())),
        sessions: Arc::new(Sessions::new()),
        firebase,
        admins,
        http,
        mail,
    };
    let app = Router::new()
        .route("/", get(home))
        .route("/quote", get(quote))
        .route("/book", post(book))
        .route("/result", get(result))
        .route("/session", post(sign_in).delete(sign_out))
        .route("/admin", get(admin))
        .route("/admin/booked", get(booked_page).post(update_rental))
        .route("/admin/cars", get(cars_page).post(save_car))
        .route("/admin/review", post(review))
        .route("/admin/id/{file}", get(admin_id))
        .route("/favicon.ico", get(|| async { StatusCode::NO_CONTENT }))
        .layer(axum::extract::DefaultBodyLimit::max(9_000_000))
        .with_state(state);
    let port = car_booking::config::port();
    let address = format!("0.0.0.0:{port}");
    let listener = match tokio::net::TcpListener::bind(&address).await {
        Ok(listener) => listener,
        Err(err) => {
            eprintln!("car-booking: could not listen on {address}: {err}");
            std::process::exit(1);
        }
    };
    eprintln!("car-booking: listening on {address}");
    axum::serve(listener, app).await.unwrap();
}

async fn home(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<HomeQuery>,
) -> impl IntoResponse {
    let mut form = home_form(&query);
    let now = manila_now();
    let today = now.date_naive();
    let start = query_start(&query);
    let quoted = preview(&form.zone, &form.plan, &form.days, &start, now);
    let signed = current_session(&state, &headers);
    let admin = signed.as_ref().is_some_and(|session| session.admin);
    let selected_day = if admin {
        web::shown_day(query.day.as_deref(), today)
    } else {
        None
    };
    let loaded = load_home(&state, now, selected_day).await;
    if form.car_type.is_empty()
        && let Some(car) = loaded.cars.iter().find(|car| car.id == form.car_id)
    {
        form.car_type = car.kind.clone();
    }
    if !loaded
        .cars
        .iter()
        .any(|car| car.id == form.car_id && car.kind == form.car_type)
    {
        form.car_id.clear();
    }
    let (price_label, detail, end_label, warning) = match quoted {
        Ok(quoted) => (
            quoted.label,
            quoted.detail,
            quoted.end_label,
            quoted.warning.map(str::to_string),
        ),
        Err(err) => (
            "—".to_string(),
            String::new(),
            String::new(),
            Some(err.message().to_string()),
        ),
    };
    no_store(web::render_home(&HomePage {
        cars: loaded.cars,
        form,
        can_book: loaded.can_book,
        note: if admin {
            query
                .note
                .as_deref()
                .and_then(|code| admin_note(Some(code)))
                .or(loaded.note)
        } else {
            loaded.note
        },
        price_label,
        detail,
        end_label,
        warning,
        blocks: loaded.blocks,
        schedule_ready: loaded.schedule_ready,
        schedule_note: loaded.schedule_note,
        month: web::shown_month(query.month.as_deref(), today),
        today,
        now,
        signed_in: signed.as_ref().map(|session| session.email.clone()),
        auth_ready: state.firebase.is_some(),
        firebase_project: state
            .firebase
            .as_ref()
            .map(|config| config.project_id.clone())
            .unwrap_or_default(),
        firebase_api_key: state
            .firebase
            .as_ref()
            .map(|config| config.api_key.clone())
            .unwrap_or_default(),
        firebase_domain: state
            .firebase
            .as_ref()
            .map(|config| config.auth_domain.clone())
            .unwrap_or_default(),
        show_admin: admin,
        site_title: car_booking::config::site_title(),
        selected_day,
        day_people: loaded.day_people,
        step: query
            .error
            .as_deref()
            .filter(|code| booking_error(code).is_some())
            .map(error_step)
            .unwrap_or_else(|| {
                if query.step.is_none() && signed.is_some() {
                    2
                } else {
                    web::shown_step(query.step.as_deref())
                }
            }),
        form_error: query
            .error
            .as_deref()
            .and_then(booking_error)
            .map(str::to_string),
    }))
}

async fn quote(Query(query): Query<HomeQuery>) -> Json<QuoteBody> {
    match preview(
        query.zone.as_deref().unwrap_or(""),
        query.plan.as_deref().unwrap_or(""),
        query.days.as_deref().unwrap_or(""),
        query.start_at.as_deref().unwrap_or(""),
        manila_now(),
    ) {
        Ok(quoted) => Json(QuoteBody {
            ok: true,
            label: Some(quoted.label),
            detail: Some(quoted.detail),
            end_label: Some(quoted.end_label),
            warning: quoted.warning.map(str::to_string),
            error: None,
        }),
        Err(err) => Json(QuoteBody {
            ok: false,
            label: None,
            detail: None,
            end_label: None,
            warning: None,
            error: Some(err.message().to_string()),
        }),
    }
}

async fn book(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> axum::response::Response {
    if state.firebase.is_none() {
        return book_failure(&headers, "authsetup", None);
    }
    let Some(signed) = current_session(&state, &headers) else {
        return book_failure(&headers, "signin", None);
    };
    let posted = match read_booking(&mut multipart).await {
        Ok(posted) => posted,
        Err(code) => return book_failure(&headers, code, None),
    };
    let identity = match check_identity(&signed.email, &posted.facebook_url, &posted.id_type) {
        Ok(identity) => identity,
        Err(code) => return book_failure(&headers, code, Some(&posted)),
    };
    // One Render instance. This lock keeps two confirms from passing the overlap check together.
    let _guard = state.book_lock.lock().await;
    let snapshot = match state.store.load() {
        Ok(snapshot) => snapshot,
        Err(err) => {
            eprintln!("car-booking: {err}");
            return book_failure(&headers, "sheet", Some(&posted));
        }
    };
    let input = BookingInput {
        car_id: posted.car_id.clone(),
        customer_name: posted.customer_name.clone(),
        mobile: posted.mobile.clone(),
        zone: posted.zone.clone(),
        plan: posted.plan.clone(),
        days: posted.days.clone(),
        start_at: posted.start_at.clone(),
    };
    let mut booking = match decide(&snapshot.cars, &snapshot.bookings, &input, manila_now()) {
        Ok(booking) => booking,
        Err(err) => return book_failure(&headers, err.code(), Some(&posted)),
    };
    let file_name = match store_id(&booking.id, &posted.id_bytes) {
        Ok(file_name) => file_name,
        Err(code) => return book_failure(&headers, code, Some(&posted)),
    };
    booking.email = identity.email;
    booking.facebook_url = identity.facebook_url;
    booking.id_type = identity.id_type;
    booking.id_file = file_name.clone();
    match state.store.append(&booking) {
        Ok(()) => {
            drop(_guard);
            let notice = notice_from_new(&booking);
            let letter = owner_letter(&car_booking::config::site_title(), &notice);
            state.mail.deliver_to_owner(&letter).await;
            book_success(&headers, format!("/result?{}", success_query(&booking)))
        }
        Err(err) => {
            eprintln!("car-booking: {err}");
            remove_upload(&file_name);
            book_failure(&headers, "sheet", Some(&posted))
        }
    }
}

fn wants_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::ACCEPT)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("application/json"))
}

fn book_success(headers: &HeaderMap, location: String) -> axum::response::Response {
    if wants_json(headers) {
        Json(serde_json::json!({ "ok": true, "location": location })).into_response()
    } else {
        Redirect::to(&location).into_response()
    }
}

fn book_failure(
    headers: &HeaderMap,
    code: &str,
    posted: Option<&PostedBooking>,
) -> axum::response::Response {
    if wants_json(headers) {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(serde_json::json!({
                "ok": false,
                "error": error_message(code),
                "step": error_step(code),
            })),
        )
            .into_response();
    }
    let target = match posted {
        Some(posted) => resume_form(posted, code),
        None => format!("/?error={code}&step={}", error_step(code)),
    };
    Redirect::to(&target).into_response()
}

fn resume_form(posted: &PostedBooking, code: &str) -> String {
    format!(
        "/?error={code}&step={}&car_id={}&car_type={}&zone={}&plan={}&days={}&start_at={}&customer_name={}&mobile={}&facebook_url={}&id_type={}",
        error_step(code),
        web::q(&posted.car_id),
        web::q(&posted.car_type),
        web::q(&posted.zone),
        web::q(&posted.plan),
        web::q(&posted.days),
        web::q(&posted.start_at),
        web::q(&posted.customer_name),
        web::q(&posted.mobile),
        web::q(&posted.facebook_url),
        web::q(&posted.id_type),
    )
}

async fn sign_in(
    State(state): State<AppState>,
    Form(form): Form<TokenForm>,
) -> axum::response::Response {
    let Some(firebase) = &state.firebase else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let user = match session::verify_firebase(&state.http, &firebase.api_key, &form.id_token).await
    {
        Ok(user) => user,
        Err(_) => return StatusCode::UNAUTHORIZED.into_response(),
    };
    let admin = state.admins.iter().any(|email| email == &user.email);
    let Some(id) = state
        .sessions
        .insert(session::fresh_session(user.email.clone(), admin))
    else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    (
        [(header::SET_COOKIE, session::session_cookie(&id, 43_200))],
        Json(serde_json::json!({ "email": user.email, "admin": admin })),
    )
        .into_response()
}

async fn sign_out(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Some(raw) = headers
        .get(header::COOKIE)
        .and_then(|value| value.to_str().ok())
        && let Some(id) = session::cookie_value(raw, "session")
    {
        state.sessions.remove(&id);
    }
    (
        [(header::SET_COOKIE, session::session_cookie("", 0))],
        StatusCode::NO_CONTENT,
    )
}

fn fleet_note(code: Option<&str>) -> Option<String> {
    match code? {
        "added" => Some("Added. Customers can choose that car.".to_string()),
        "offered" => Some("Saved. Customers can choose that car.".to_string()),
        "hidden" => Some("Saved. That car is hidden from the booking form.".to_string()),
        "invalid" => Some("Enter a type, a model name, and a color.".to_string()),
        "failed" => Some("That car could not be saved.".to_string()),
        "deleted" => Some("Removed.".to_string()),
        "deleted-booked" => Some(
            "Removed from the list. Bookings that used it stay on record.".to_string(),
        ),
        _ => None,
    }
}

fn fleet_page(
    email: String,
    cars: Vec<car_booking::booking::Car>,
    note: Option<String>,
    editable: bool,
) -> impl IntoResponse {
    no_store(web::render_fleet(&FleetPage {
        email,
        cars,
        note,
        site_title: car_booking::config::site_title(),
        editable,
    }))
}

async fn cars_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminQuery>,
) -> impl IntoResponse {
    let Some(signed) = current_session(&state, &headers) else {
        return fleet_page(
            String::new(),
            Vec::new(),
            Some("Sign in with Google on the booking page before opening this page.".to_string()),
            false,
        );
    };
    if !signed.admin {
        return fleet_page(
            signed.email,
            Vec::new(),
            Some("This account cannot review bookings.".to_string()),
            false,
        );
    }
    let note = fleet_note(query.note.as_deref());
    let _guard = state.book_lock.lock().await;
    match state.store.load() {
        Ok(snapshot) => fleet_page(signed.email, snapshot.cars, note, true),
        Err(err) => {
            eprintln!("car-booking: {err}");
            fleet_page(
                signed.email,
                Vec::new(),
                Some(error_message("sheet").to_string()),
                false,
            )
        }
    }
}

async fn save_car(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<CarForm>,
) -> axum::response::Response {
    let Some(signed) = current_session(&state, &headers) else {
        return Redirect::to("/admin/cars").into_response();
    };
    if !signed.admin {
        return Redirect::to("/admin/cars").into_response();
    }
    if form.action.trim() == "delete" {
        let _guard = state.book_lock.lock().await;
        let note = match state.store.delete_car(form.id.trim()) {
            Ok(true) => "deleted-booked",
            Ok(false) => "deleted",
            Err(err) => {
                eprintln!("car-booking: {err}");
                "failed"
            }
        };
        return Redirect::to(&format!("/admin/cars?note={note}")).into_response();
    }
    let Some((name, kind, color)) = clean_fleet_car(&form.name, &form.kind, &form.color) else {
        return Redirect::to("/admin/cars?note=invalid").into_response();
    };
    let available = form.available == "yes";
    let _guard = state.book_lock.lock().await;
    let note = if form.id.trim().is_empty() {
        match state.store.insert_car(&name, &kind, &color, available) {
            Ok(_) => "added",
            Err(err) => {
                eprintln!("car-booking: {err}");
                "failed"
            }
        }
    } else {
        match state
            .store
            .update_car(form.id.trim(), &name, &kind, &color, available)
        {
            Ok(()) => {
                if available {
                    "offered"
                } else {
                    "hidden"
                }
            }
            Err(err) => {
                eprintln!("car-booking: {err}");
                "failed"
            }
        }
    };
    Redirect::to(&format!("/admin/cars?note={note}")).into_response()
}

#[derive(Deserialize, Default)]
struct CarForm {
    #[serde(default)]
    action: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    color: String,
    #[serde(default)]
    available: String,
}

async fn admin(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminQuery>,
) -> impl IntoResponse {
    let Some(signed) = current_session(&state, &headers) else {
        return no_store(web::render_admin(&AdminPage {
            email: String::new(),
            rows: Vec::new(),
            note: Some(
                "Sign in with Google on the booking page before opening this page.".to_string(),
            ),
            site_title: car_booking::config::site_title(),
        }));
    };
    if !signed.admin {
        return no_store(web::render_admin(&AdminPage {
            email: signed.email,
            rows: Vec::new(),
            note: Some("This account cannot review bookings.".to_string()),
            site_title: car_booking::config::site_title(),
        }));
    }
    let note = admin_note(query.note.as_deref());
    let _guard = state.book_lock.lock().await;
    let snapshot = match state.store.load() {
        Ok(snapshot) => snapshot,
        Err(err) => {
            eprintln!("car-booking: {err}");
            return no_store(web::render_admin(&AdminPage {
                email: signed.email,
                rows: Vec::new(),
                note: Some(error_message("sheet").to_string()),
                site_title: car_booking::config::site_title(),
            }));
        }
    };
    let rows = snapshot
        .bookings
        .iter()
        .filter(|row| row.status == Some(Status::Pending))
        .map(|row| {
            let car = snapshot
                .cars
                .iter()
                .find(|car| car.id == row.car_id)
                .map(|car| car.name.clone())
                .unwrap_or_else(|| "Car".to_string());
            let when = match (row.start_at, row.end_at) {
                (Some(start), Some(end)) => {
                    format!("{} to {}", format_when(start), format_when(end))
                }
                _ => "Time could not be read".to_string(),
            };
            AdminRow {
                id: row.id.clone(),
                car,
                customer: row.customer_name.clone(),
                mobile: row.mobile.clone(),
                email: row.email.clone(),
                facebook_url: row.facebook_url.clone(),
                id_label: id_type_label(&row.id_type).unwrap_or("ID").to_string(),
                id_href: safe_id_file_name(&row.id_file)
                    .then(|| format!("/admin/id/{}", row.id_file)),
                when,
                price: row
                    .quoted_php
                    .map(format_php)
                    .unwrap_or_else(|| "—".to_string()),
            }
        })
        .collect();
    no_store(web::render_admin(&AdminPage {
        email: signed.email,
        rows,
        note,
        site_title: car_booking::config::site_title(),
    }))
}

async fn booked_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminQuery>,
) -> impl IntoResponse {
    let Some(signed) = current_session(&state, &headers) else {
        return no_store(web::render_booked(&BookedPage {
            email: String::new(),
            rows: Vec::new(),
            note: Some(
                "Sign in with Google on the booking page before opening this page.".to_string(),
            ),
            site_title: car_booking::config::site_title(),
            earnings: None,
        }));
    };
    if !signed.admin {
        return no_store(web::render_booked(&BookedPage {
            email: signed.email,
            rows: Vec::new(),
            note: Some("This account cannot review bookings.".to_string()),
            site_title: car_booking::config::site_title(),
            earnings: None,
        }));
    }
    let _guard = state.book_lock.lock().await;
    let snapshot = match state.store.load() {
        Ok(snapshot) => snapshot,
        Err(err) => {
            eprintln!("car-booking: {err}");
            return no_store(web::render_booked(&BookedPage {
                email: signed.email,
                rows: Vec::new(),
                note: Some(error_message("sheet").to_string()),
                site_title: car_booking::config::site_title(),
                earnings: None,
            }));
        }
    };
    let mut picked: Vec<_> = snapshot
        .bookings
        .iter()
        .filter(|row| {
            matches!(
                row.status,
                Some(Status::Reserved | Status::Out | Status::Returned)
            )
        })
        .collect();
    picked.sort_by(|left, right| {
        let group = |status: Option<Status>| match status {
            Some(Status::Out) => 0,
            Some(Status::Reserved) => 1,
            _ => 2,
        };
        let order = group(left.status).cmp(&group(right.status));
        if order != std::cmp::Ordering::Equal {
            return order;
        }
        if matches!(left.status, Some(Status::Returned)) {
            right.start_at.cmp(&left.start_at)
        } else {
            left.start_at.cmp(&right.start_at)
        }
    });
    let (earned, coming) = picked.iter().fold((0u32, 0u32), |(earned, coming), row| {
        match row.status {
            Some(Status::Returned) => (
                earned.saturating_add(row.total_php.or(row.quoted_php).unwrap_or(0)),
                coming,
            ),
            Some(Status::Reserved | Status::Out) => (
                earned,
                coming.saturating_add(row.quoted_php.unwrap_or(0)),
            ),
            _ => (earned, coming),
        }
    });
    let earnings = web::Earnings {
        total: format_php(earned.saturating_add(coming)),
        collected: format_php(earned),
        coming: format_php(coming),
    };
    let rows = picked
        .into_iter()
        .map(|row| {
            let now = manila_now();
            let leave_ready = departure_is_due(row.start_at, now);
            let (status, status_class, action, action_label, action_ready) = match row.status {
                Some(Status::Out) => ("Out", "out", "returned", "Car returned", true),
                Some(Status::Returned) => ("Returned", "returned", "", "", true),
                _ => ("Booked", "booked", "out", "They left", leave_ready),
            };
            let extra = if status == "Booked" && !leave_ready {
                match row.start_at {
                    Some(start) => format!("They can leave at {}.", format_when(start)),
                    None => "The leave time could not be read.".to_string(),
                }
            } else if status == "Returned" {
                match row.returned_at {
                    Some(back) => {
                        let late = row.overtime_php.unwrap_or(0);
                        if late > 0 {
                            format!(
                                "Back at {} · Late return {} · Total {}",
                                format_when(back),
                                format_php(late),
                                format_php(row.total_php.unwrap_or(late))
                            )
                        } else {
                            format!("Back at {}", format_when(back))
                        }
                    }
                    None => String::new(),
                }
            } else {
                String::new()
            };
            let car = snapshot
                .cars
                .iter()
                .find(|car| car.id == row.car_id)
                .map(offer_label)
                .unwrap_or_else(|| "Removed car".to_string());
            let when = match (row.start_at, row.end_at) {
                (Some(start), Some(end)) => {
                    format!("{} to {}", format_when(start), format_when(end))
                }
                _ => "Time could not be read".to_string(),
            };
            BookedRow {
                id: row.id.clone(),
                car,
                customer: row.customer_name.clone(),
                mobile: row.mobile.clone(),
                email: row.email.clone(),
                facebook_url: row.facebook_url.clone(),
                id_label: id_type_label(&row.id_type).unwrap_or("ID").to_string(),
                id_href: safe_id_file_name(&row.id_file)
                    .then(|| format!("/admin/id/{}", row.id_file)),
                when,
                price: row
                    .quoted_php
                    .map(format_php)
                    .unwrap_or_else(|| "—".to_string()),
                status: status.to_string(),
                status_class: status_class.to_string(),
                action: action.to_string(),
                action_label: action_label.to_string(),
                action_ready,
                extra,
            }
        })
        .collect();
    no_store(web::render_booked(&BookedPage {
        email: signed.email,
        rows,
        note: booked_note(query.note.as_deref()),
        site_title: car_booking::config::site_title(),
        earnings: Some(earnings),
    }))
}

#[derive(Deserialize)]
struct RentalForm {
    id: String,
    step: String,
}

async fn update_rental(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<RentalForm>,
) -> axum::response::Response {
    let Some(signed) = current_session(&state, &headers) else {
        return Redirect::to("/admin/booked").into_response();
    };
    if !signed.admin {
        return Redirect::to("/admin/booked").into_response();
    }
    if !booking_id_ok(&form.id) {
        return Redirect::to("/admin/booked?note=missing").into_response();
    }
    let _guard = state.book_lock.lock().await;
    let snapshot = match state.store.load() {
        Ok(snapshot) => snapshot,
        Err(err) => {
            eprintln!("car-booking: {err}");
            return Redirect::to("/admin/booked?note=sheet").into_response();
        }
    };
    let Some(row) = snapshot.bookings.iter().find(|row| row.id == form.id) else {
        return Redirect::to("/admin/booked?note=missing").into_response();
    };
    let saved = match form.step.as_str() {
        "out" if row.status == Some(Status::Reserved) => {
            if departure_is_due(row.start_at, manila_now()) {
                state.store.mark_left(row.row_number)
            } else {
                return Redirect::to("/admin/booked?note=early").into_response();
            }
        }
        "returned" if row.status == Some(Status::Out) => {
            state
                .store
                .mark_returned(row.row_number, &format_when(manila_now()))
        }
        _ => return Redirect::to("/admin/booked?note=missing").into_response(),
    };
    if let Err(err) = saved {
        eprintln!("car-booking: {err}");
        return Redirect::to("/admin/booked?note=sheet").into_response();
    }
    let note = if form.step == "out" { "left" } else { "returned" };
    Redirect::to(&format!("/admin/booked?note={note}")).into_response()
}

async fn review(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ReviewForm>,
) -> axum::response::Response {
    let Some(signed) = current_session(&state, &headers) else {
        return Redirect::to("/admin").into_response();
    };
    if !signed.admin {
        return Redirect::to("/admin").into_response();
    }
    let decision = match form.decision.as_str() {
        "approve" => Status::Reserved,
        "deny" => Status::Denied,
        _ => return Redirect::to("/admin").into_response(),
    };
    let reason = if decision == Status::Denied {
        match clean_reason(&form.reason) {
            Some(reason) => reason,
            None => return review_redirect(&form, "reason"),
        }
    } else {
        String::new()
    };
    if !booking_id_ok(&form.id) {
        return Redirect::to("/admin?note=missing").into_response();
    }
    let _guard = state.book_lock.lock().await;
    let snapshot = match state.store.load() {
        Ok(snapshot) => snapshot,
        Err(err) => {
            eprintln!("car-booking: {err}");
            return Redirect::to("/admin?note=sheet").into_response();
        }
    };
    let Some(row) = snapshot
        .bookings
        .iter()
        .find(|row| row.id == form.id && row.status == Some(Status::Pending))
    else {
        return Redirect::to("/admin?note=missing").into_response();
    };
    let chosen = row.clone();
    let file_name = chosen.id_file.clone();
    if decision == Status::Reserved && overlaps_confirmed(&chosen, &snapshot.bookings) {
        if let Err(err) = state
            .store
            .set_status(chosen.row_number, Status::Overlapped)
        {
            eprintln!("car-booking: {err}");
            return Redirect::to("/admin?note=sheet").into_response();
        }
        return review_redirect(&form, "missing");
    }
    if let Err(err) = state.store.set_status(chosen.row_number, decision) {
        eprintln!("car-booking: {err}");
        return Redirect::to("/admin?note=sheet").into_response();
    }
    if decision == Status::Denied {
        remove_upload(&file_name);
    }
    if decision == Status::Reserved {
        for row_number in pending_overlaps(&chosen, &snapshot.bookings) {
            if let Err(err) = state.store.set_status(row_number, Status::Overlapped) {
                eprintln!("car-booking: {err}");
                return Redirect::to("/admin?note=sheet").into_response();
            }
        }
    }
    let notice = notice_from_row(&chosen, &snapshot.cars);
    drop(_guard);
    let site = car_booking::config::site_title();
    let letter = if decision == Status::Reserved {
        approved_letter(&site, &notice)
    } else {
        cancelled_letter(&site, &notice, &reason)
    };
    let delivery = state.mail.deliver(&letter).await;
    let note = match (decision, delivery) {
        (Status::Reserved, Delivery::Sent) => "approved",
        (Status::Reserved, Delivery::Unconfigured) => "approved-nomail",
        (Status::Reserved, Delivery::Failed) => "approved-unsent",
        (_, Delivery::Sent) => "cancelled",
        (_, Delivery::Unconfigured) => "cancelled-nomail",
        (_, Delivery::Failed) => "cancelled-unsent",
    };
    review_redirect(&form, note)
}

fn review_redirect(form: &ReviewForm, note: &str) -> axum::response::Response {
    if let Some(back) = form.return_to.as_deref().and_then(safe_return) {
        let joiner = if back.contains('?') { '&' } else { '?' };
        return Redirect::to(&format!("{back}{joiner}note={note}")).into_response();
    }
    Redirect::to(&format!("/admin?note={note}")).into_response()
}

async fn admin_id(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(file): Path<String>,
) -> axum::response::Response {
    let Some(signed) = current_session(&state, &headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if !signed.admin || !safe_id_file_name(&file) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Some(content_type) = content_type_for(&file) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let _guard = state.book_lock.lock().await;
    let known = match state.store.load() {
        Ok(snapshot) => snapshot.bookings.iter().any(|row| row.id_file == file),
        Err(err) => {
            eprintln!("car-booking: {err}");
            false
        }
    };
    if !known {
        return StatusCode::NOT_FOUND.into_response();
    }
    let path = std::path::Path::new("uploads").join(&file);
    let Ok(bytes) = std::fs::read(&path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    (
        [
            (header::CONTENT_TYPE, content_type.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("inline; filename=\"{file}\""),
            ),
            (header::CACHE_CONTROL, "no-store".to_string()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        ],
        bytes,
    )
        .into_response()
}

async fn result(Query(query): Query<ResultQuery>) -> impl IntoResponse {
    if let Some(code) = query.error.as_deref() {
        return no_store(web::render_result(&ResultPage {
            booked: None,
            error: Some(error_message(code).to_string()),
            site_title: car_booking::config::site_title(),
        }));
    }
    if query.ok.as_deref() == Some("1")
        && let Some(shown) = show_success(
            query.id.as_deref().unwrap_or(""),
            query.car.as_deref().unwrap_or(""),
            query.zone.as_deref().unwrap_or(""),
            query.plan.as_deref().unwrap_or(""),
            query.days.as_deref().unwrap_or(""),
            query.start.as_deref().unwrap_or(""),
        )
    {
        return no_store(web::render_result(&ResultPage {
            booked: Some(BookedView {
                id: shown.id,
                car: shown.car,
                detail: shown.detail,
                start: shown.start,
                end: shown.end,
                label: shown.label,
            }),
            error: None,
            site_title: car_booking::config::site_title(),
        }));
    }
    no_store(web::render_result(&ResultPage {
        booked: None,
        error: None,
        site_title: car_booking::config::site_title(),
    }))
}

struct HomeLoad {
    cars: Vec<car_booking::booking::Car>,
    blocks: Vec<car_booking::booking::PublicBlock>,
    can_book: bool,
    note: Option<String>,
    schedule_ready: bool,
    schedule_note: Option<String>,
    day_people: Vec<car_booking::booking::DayGuest>,
}

async fn load_home(
    state: &AppState,
    now: chrono::DateTime<chrono::FixedOffset>,
    day: Option<chrono::NaiveDate>,
) -> HomeLoad {
    let _guard = state.book_lock.lock().await;
    match state.store.load() {
        Ok(snapshot) => {
            let day_people = day
                .map(|day| guests_on_day(&snapshot.cars, &snapshot.bookings, day))
                .unwrap_or_default();
            let offered: Vec<_> = snapshot
                .cars
                .iter()
                .filter(|car| car.available)
                .cloned()
                .collect();
            let (blocks, incomplete) = public_blocks(&offered, &snapshot.bookings, now);
            let cars: Vec<_> = offered
                .into_iter()
                .filter(|car| car_kind_label(&car.kind).is_some())
                .collect();
            let note = if cars.is_empty() {
                Some("No car is available right now.".to_string())
            } else {
                None
            };
            HomeLoad {
                can_book: !cars.is_empty(),
                cars,
                blocks,
                note,
                schedule_ready: true,
                schedule_note: if incomplete {
                    Some(
                        "Some bookings could not be read. A time missing here can still be refused."
                            .to_string(),
                    )
                } else {
                    None
                },
                day_people,
            }
        }
        Err(err) => {
            eprintln!("car-booking: {err}");
            HomeLoad {
                cars: Vec::new(),
                blocks: Vec::new(),
                can_book: false,
                note: Some(error_message("sheet").to_string()),
                schedule_ready: false,
                schedule_note: Some(
                    "Taken dates could not be loaded. This calendar does not show which times are free."
                        .to_string(),
                ),
                day_people: Vec::new(),
            }
        }
    }
}

fn home_form(query: &HomeQuery) -> HomeForm {
    let start_raw = query_start(query);
    let start_local = parse_when(&start_raw)
        .filter(|time| is_whole_hour(*time))
        .map(|time| time.format("%Y-%m-%dT%H:%M").to_string())
        .unwrap_or_default();
    let kinds: Vec<&str> = CAR_KINDS.iter().map(|(id, _)| *id).collect();
    HomeForm {
        car_id: bounded(query.car_id.as_deref().unwrap_or(""), 64),
        car_type: known(query.car_type.as_deref(), &kinds, ""),
        zone: known(
            query.zone.as_deref(),
            &["metro_manila", "outside_metro"],
            "metro_manila",
        ),
        plan: known(
            query.plan.as_deref(),
            &["twelve_hour", "daily"],
            "twelve_hour",
        ),
        days: days_value(query.days.as_deref()),
        start_local,
        name: bounded(query.customer_name.as_deref().unwrap_or(""), 200),
        mobile: bounded(query.mobile.as_deref().unwrap_or(""), 20),
        facebook_url: bounded(query.facebook_url.as_deref().unwrap_or(""), 300),
        id_type: query
            .id_type
            .as_deref()
            .filter(|value| id_type_label(value).is_some())
            .unwrap_or("drivers_license")
            .to_string(),
    }
}

fn query_start(query: &HomeQuery) -> String {
    whole_hour_start(
        query.start_date.as_deref().unwrap_or(""),
        query.start_hour.as_deref().unwrap_or(""),
    )
    .unwrap_or_else(|| bounded(query.start_at.as_deref().unwrap_or(""), 40))
}

fn days_value(value: Option<&str>) -> String {
    match value.map(str::trim) {
        Some(value)
            if (1..=4).contains(&value.len()) && value.chars().all(|ch| ch.is_ascii_digit()) =>
        {
            value.to_string()
        }
        _ => "1".to_string(),
    }
}

fn known(value: Option<&str>, allowed: &[&str], default: &str) -> String {
    value
        .filter(|value| allowed.contains(value))
        .unwrap_or(default)
        .to_string()
}

fn bounded(value: &str, max: usize) -> String {
    let value = value.trim();
    if value.chars().count() > max || value.chars().any(|ch| ch.is_control()) {
        String::new()
    } else {
        value.to_string()
    }
}

struct PostedBooking {
    car_id: String,
    car_type: String,
    customer_name: String,
    mobile: String,
    zone: String,
    plan: String,
    days: String,
    start_at: String,
    facebook_url: String,
    id_type: String,
    id_bytes: Vec<u8>,
}

async fn read_booking(multipart: &mut Multipart) -> Result<PostedBooking, &'static str> {
    let mut fields = HashMap::<String, String>::new();
    let mut id_bytes = None;
    while let Some(field) = multipart.next_field().await.map_err(|_| "id")? {
        let name = field.name().unwrap_or("").to_string();
        if name == "id_file" {
            let bytes = field.bytes().await.map_err(|_| "id")?;
            if bytes.len() > 8_000_000 {
                return Err("id");
            }
            id_bytes = Some(bytes.to_vec());
        } else if matches!(
            name.as_str(),
            "car_id"
                | "car_type"
                | "zone"
                | "plan"
                | "days"
                | "start_at"
                | "start_date"
                | "start_hour"
                | "customer_name"
                | "mobile"
                | "facebook_url"
                | "id_type"
        ) {
            let text = field.text().await.map_err(|_| "choice")?;
            if text.len() > 2_000 {
                return Err("choice");
            }
            fields.insert(name, text);
        }
    }
    let kinds: Vec<&str> = CAR_KINDS.iter().map(|(id, _)| *id).collect();
    Ok(PostedBooking {
        car_id: fields.remove("car_id").unwrap_or_default(),
        car_type: known(fields.get("car_type").map(String::as_str), &kinds, ""),
        customer_name: fields.remove("customer_name").unwrap_or_default(),
        mobile: fields.remove("mobile").unwrap_or_default(),
        zone: fields.remove("zone").unwrap_or_default(),
        plan: fields.remove("plan").unwrap_or_default(),
        days: fields.remove("days").unwrap_or_default(),
        start_at: whole_hour_start(
            fields.get("start_date").map(String::as_str).unwrap_or(""),
            fields.get("start_hour").map(String::as_str).unwrap_or(""),
        )
        .unwrap_or_else(|| fields.remove("start_at").unwrap_or_default()),
        facebook_url: fields.remove("facebook_url").unwrap_or_default(),
        id_type: fields.remove("id_type").unwrap_or_default(),
        id_bytes: id_bytes.ok_or("id")?,
    })
}

fn store_id(booking_id: &str, bytes: &[u8]) -> Result<String, &'static str> {
    let extension = sniff_id(bytes).ok_or("id")?;
    let file_name = format!("{booking_id}.{extension}");
    if !safe_id_file_name(&file_name) {
        return Err("id");
    }
    std::fs::create_dir_all("uploads").map_err(|_| "id")?;
    std::fs::write(std::path::Path::new("uploads").join(&file_name), bytes).map_err(|_| "id")?;
    Ok(file_name)
}

fn remove_upload(file_name: &str) {
    if safe_id_file_name(file_name) {
        let _ = std::fs::remove_file(std::path::Path::new("uploads").join(file_name));
    }
}

fn current_session(state: &AppState, headers: &HeaderMap) -> Option<session::Session> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    let id = session::cookie_value(raw, "session")?;
    state.sessions.get(&id)
}

fn safe_return(value: &str) -> Option<&str> {
    let local = value == "/"
        || (value.starts_with("/?")
            && value.len() <= 500
            && !value.contains("//")
            && value
                .chars()
                .all(|ch| ch.is_ascii() && !ch.is_ascii_control() && ch != '\\'));
    local.then_some(value)
}

fn notice_from_new(booking: &car_booking::booking::NewBooking) -> BookingNotice {
    BookingNotice {
        customer_name: booking.customer_name.clone(),
        email: booking.email.clone(),
        mobile: booking.mobile.clone(),
        facebook_url: booking.facebook_url.clone(),
        car_name: booking.car_name.clone(),
        when: format!(
            "{} – {}",
            format_when(booking.start_at),
            format_when(booking.end_at)
        ),
        price: format_php(booking.quoted_php),
        id: booking.id.clone(),
    }
}

fn notice_from_row(
    row: &car_booking::booking::BookingRow,
    cars: &[car_booking::booking::Car],
) -> BookingNotice {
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
    let when = match (row.start_at, row.end_at) {
        (Some(start), Some(end)) => format!("{} – {}", format_when(start), format_when(end)),
        _ => String::new(),
    };
    BookingNotice {
        customer_name: row.customer_name.clone(),
        email: row.email.clone(),
        mobile: row.mobile.clone(),
        facebook_url: row.facebook_url.clone(),
        car_name,
        when,
        price: row
            .quoted_php
            .map(format_php)
            .unwrap_or_else(|| "—".to_string()),
        id: row.id.clone(),
    }
}

fn booking_id_ok(id: &str) -> bool {
    id.starts_with("bk-")
        && id.len() <= 40
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn booked_note(code: Option<&str>) -> Option<String> {
    match code {
        Some("left") => Some("Saved. That car is marked as out.".to_string()),
        Some("early") => Some("That car cannot leave before the booked time.".to_string()),
        Some("returned") => Some("Saved. That rental is complete.".to_string()),
        Some("missing") => Some("That booking could not be updated.".to_string()),
        Some("sheet") => Some(error_message("sheet").to_string()),
        _ => None,
    }
}

fn admin_note(code: Option<&str>) -> Option<String> {
    match code {
        Some("approved") => {
            Some("Approved. The customer was emailed, and the time stays booked.".to_string())
        }
        Some("approved-nomail") => Some(
            "Approved. The time stays booked. Email is not set up, so the customer was not emailed."
                .to_string(),
        ),
        Some("approved-unsent") => Some(
            "Approved. The time stays booked. The email to the customer could not be sent."
                .to_string(),
        ),
        Some("cancelled") => Some(
            "Cancelled. The customer was emailed the reason, and that time is open again."
                .to_string(),
        ),
        Some("cancelled-nomail") => Some(
            "Cancelled. That time is open again. Email is not set up, so the customer was not emailed."
                .to_string(),
        ),
        Some("cancelled-unsent") => Some(
            "Cancelled. That time is open again. The email to the customer could not be sent."
                .to_string(),
        ),
        Some("reason") => {
            Some("Write a reason before cancelling. That reason is emailed to the customer.".to_string())
        }
        Some("missing") => Some("That request is no longer waiting.".to_string()),
        Some("sheet") => Some(error_message("sheet").to_string()),
        Some("setup") => Some(error_message("setup").to_string()),
        _ => None,
    }
}

fn no_store(body: String) -> impl IntoResponse {
    ([(header::CACHE_CONTROL, "no-store")], Html(body))
}
