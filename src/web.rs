use chrono::{DateTime, Datelike, Duration, FixedOffset, NaiveDate, Timelike};

use car_booking::booking::{
    Car, DayGuest, PublicBlock, car_kind_label, offer_label, open_hours, ready_at, CAR_KINDS,
};
use car_booking::identity::ID_TYPES;
use car_booking::price::Plan;
use car_booking::time::manila_offset;

pub struct HomeForm {
    pub car_id: String,
    pub car_type: String,
    pub zone: String,
    pub plan: String,
    pub days: String,
    pub start_local: String,
    pub name: String,
    pub mobile: String,
    pub facebook_url: String,
    pub id_type: String,
}

pub struct HomePage {
    pub cars: Vec<Car>,
    pub form: HomeForm,
    pub can_book: bool,
    pub note: Option<String>,
    pub price_label: String,
    pub detail: String,
    pub end_label: String,
    pub warning: Option<String>,
    pub blocks: Vec<PublicBlock>,
    pub schedule_ready: bool,
    pub schedule_note: Option<String>,
    pub month: NaiveDate,
    pub today: NaiveDate,
    pub now: DateTime<FixedOffset>,
    pub signed_in: Option<String>,
    pub auth_ready: bool,
    pub firebase_project: String,
    pub firebase_api_key: String,
    pub firebase_domain: String,
    pub show_admin: bool,
    pub site_title: String,
    pub selected_day: Option<NaiveDate>,
    pub day_people: Vec<DayGuest>,
    pub step: u8,
    pub form_error: Option<String>,
}

pub struct AdminPage {
    pub email: String,
    pub rows: Vec<AdminRow>,
    pub note: Option<String>,
    pub site_title: String,
}

pub struct FleetPage {
    pub email: String,
    pub cars: Vec<Car>,
    pub note: Option<String>,
    pub site_title: String,
    pub editable: bool,
}

pub struct BookedPage {
    pub email: String,
    pub rows: Vec<BookedRow>,
    pub note: Option<String>,
    pub site_title: String,
    pub earnings: Option<Earnings>,
}

pub struct Earnings {
    pub total: String,
    pub collected: String,
    pub coming: String,
}

pub struct BookedRow {
    pub id: String,
    pub car: String,
    pub customer: String,
    pub mobile: String,
    pub email: String,
    pub facebook_url: String,
    pub id_label: String,
    pub id_href: Option<String>,
    pub when: String,
    pub price: String,
    pub status: String,
    pub status_class: String,
    pub action: String,
    pub action_label: String,
    pub action_ready: bool,
    pub extra: String,
}

pub struct AdminRow {
    pub id: String,
    pub car: String,
    pub customer: String,
    pub mobile: String,
    pub email: String,
    pub facebook_url: String,
    pub id_label: String,
    pub id_href: Option<String>,
    pub when: String,
    pub price: String,
}

pub struct ResultPage {
    pub booked: Option<BookedView>,
    pub error: Option<String>,
    pub site_title: String,
}

pub struct BookedView {
    pub id: String,
    pub car: String,
    pub detail: String,
    pub start: String,
    pub end: String,
    pub label: String,
}

fn admin_menu(site: &str, current: &str, email: &str, branded: bool) -> String {
    let brand = if branded {
        format!(
            r#"<a class="menu-brand" href="/">{site}</a>"#,
            site = esc(site)
        )
    } else {
        String::new()
    };
    let who = if email.is_empty() {
        String::new()
    } else {
        format!(r#"<p class="menu-who">{}</p>"#, esc(email))
    };
    let link = |href: &str, label: &str, key: &str| {
        if current == key {
            format!(r#"<a href="{href}" aria-current="page">{label}</a>"#)
        } else {
            format!(r#"<a href="{href}">{label}</a>"#)
        }
    };
    format!(
        r#"<nav class="menu" aria-label="Admin">{brand}<div class="menu-links">{bookings}{requests}{booked}{cars}</div>{who}</nav>"#,
        bookings = link("/", "Bookings", "bookings"),
        requests = link("/admin", "Requests", "requests"),
        booked = link("/admin/booked", "Booked", "booked"),
        cars = link("/admin/cars", "Cars", "cars"),
    )
}

const FACEBOOK_PAGE: &str = "https://www.facebook.com/justdrivecarrentalservicesqc";

fn facebook_page_link() -> String {
    format!(
        r#"<p class="social"><a href="{FACEBOOK_PAGE}" target="_blank" rel="noopener noreferrer">See us on Facebook</a></p>"#
    )
}

fn site_bar(site: &str) -> String {
    format!(
        r#"<header class="menu"><a class="menu-brand" href="/">{}</a></header>"#,
        esc(site)
    )
}

pub fn render_home(page: &HomePage) -> String {
    let note = match &page.note {
        Some(note) => format!("<p class=\"warn\">{note}</p>", note = esc(note)),
        None => String::new(),
    };
    let warning = match &page.warning {
        Some(warning) => esc(warning),
        None => String::new(),
    };
    let days_hidden = if page.form.plan == "twelve_hour" {
        " hidden"
    } else {
        ""
    };
    let signed_in = page.signed_in.as_deref().unwrap_or("");
    let auth_status = if signed_in.is_empty() {
        "Sign in with Google before you book. The email on that account is the one we keep."
            .to_string()
    } else {
        format!("Signed in as {}", esc(signed_in))
    };
    let sign_in_hidden = if signed_in.is_empty() { "" } else { " hidden" };
    let sign_out_hidden = if signed_in.is_empty() { " hidden" } else { "" };
    let can_confirm = page.can_book && !page.cars.is_empty();
    let hold = |number: u8| {
        if step_ready(page, number) {
            ""
        } else {
            " disabled"
        }
    };
    let step = match page.step {
        2 => 2,
        3 => 3,
        4 => 4,
        5 => 5,
        _ => 1,
    };
    let step_title = ["Sign in", "Trip", "When", "About you", "ID"][usize::from(step - 1)];
    let step_label = format!("Step {step} of 5 · {step_title}");
    let hide = |number: u8| if step == number { "" } else { " hidden" };
    let (start_date, start_hour) = start_parts(&page.form.start_local);
    let today_value = format!(
        "{:04}-{:02}-{:02}",
        page.today.year(),
        page.today.month(),
        page.today.day()
    );
    let latest = add_months(month_start(page.today), 12)
        .pred_opt()
        .unwrap_or(page.today);
    let latest_value = format!(
        "{:04}-{:02}-{:02}",
        latest.year(),
        latest.month(),
        latest.day()
    );
    let can_book_attr = if can_confirm { "yes" } else { "no" };
    let admin_attr = if page.show_admin { "yes" } else { "no" };
    let menu = if page.show_admin {
        admin_menu(&page.site_title, "bookings", signed_in, false)
    } else {
        String::new()
    };
    let form_error = page.form_error.as_deref().unwrap_or("");
    let month_value = format!("{:04}-{:02}", page.month.year(), page.month.month());
    let schedule = schedule_html(page);
    let body = format!(
        r#"{menu}<header class="top">
<h1>{title}</h1>
<p>See which dates are already taken, then choose a time that is still open. Times are Philippine time.</p>
{facebook_page}
</header>
<div class="layout">
<section class="book" aria-labelledby="book-heading">
<h2 id="book-heading">Your booking</h2>
{note}
<dialog class="notice" data-error-dialog data-message="{form_error}">
<h2>Could not book</h2>
<p data-error-text></p>
<button type="button" data-error-close>OK</button>
</dialog>
<form method="post" action="/book" enctype="multipart/form-data" data-can-book="{can_book}" data-admin="{admin_attr}" data-now="{now}" data-schedule="{schedule_flag}">
<input type="hidden" name="month" value="{month}">
<input type="hidden" name="step" value="{step}" data-step-field>
<input type="hidden" name="start_at" value="{start}" data-start>
<p class="step-label" data-step-label>{step_label}</p>
<p class="warn" data-step-warn hidden></p>
<div class="step" data-step="1"{step1}>
<section class="auth">
<p data-auth-status data-email="{email}">{auth_status}</p>
<button type="button" data-sign-in{sign_in_hidden}>Sign in with Google</button>
<button type="button" class="secondary" data-sign-out{sign_out_hidden}>Sign out</button>
</section>
<div class="step-nav"><button type="button" data-next="1"{hold1}>Next</button></div>
</div>
<div class="step" data-step="2"{step2}>
{cars}
<fieldset>
<legend>Where</legend>
<div class="choices">
<label class="choice"><input type="radio" name="zone" value="metro_manila"{metro}> Metro Manila</label>
<label class="choice"><input type="radio" name="zone" value="outside_metro"{outside}> Outside Metro Manila</label>
</div>
</fieldset>
<fieldset>
<legend>How long</legend>
<div class="choices">
<label class="choice"><input type="radio" name="plan" value="twelve_hour"{twelve}> 12 hours</label>
<label class="choice"><input type="radio" name="plan" value="daily"{daily}> Daily</label>
</div>
</fieldset>
<div class="field" data-days{days_hidden}>
<label>Days <input type="number" name="days" min="1" max="366" step="1" inputmode="numeric" value="{days}"></label>
</div>
<div class="step-nav">
<button type="button" class="secondary" data-back>Back</button>
<button type="button" data-next="2"{hold2}>Next</button>
</div>
</div>
<div class="step" data-step="3"{step3}>
<label class="field">Date
<input type="date" name="start_date" min="{today}" max="{latest}" value="{start_date}">
</label>
<label class="field">Time
<select name="start_hour">{hours}</select>
<span class="muted">Philippine time. Only open hours are listed, and the next rental starts 3 hours after a return.</span>
</label>
<div class="step-nav">
<button type="button" class="secondary" data-back>Back</button>
<button type="button" data-next="3"{hold3}>Next</button>
</div>
</div>
<div class="step" data-step="4"{step4}>
<label class="field">Name
<input type="text" name="customer_name" autocomplete="name" maxlength="200" value="{name}">
</label>
<label class="field">Mobile number
<input type="tel" name="mobile" autocomplete="tel" inputmode="tel" maxlength="20" value="{mobile}">
</label>
<div class="step-nav">
<button type="button" class="secondary" data-back>Back</button>
<button type="button" data-next="4"{hold4}>Next</button>
</div>
</div>
<div class="step" data-step="5"{step5}>
<label class="field">Facebook profile
<input type="text" name="facebook_url" inputmode="url" maxlength="300" placeholder="https://www.facebook.com/your.name" value="{facebook}">
</label>
<label class="field">ID
<select name="id_type">
{id_options}
</select>
</label>
<label class="field">Photo or PDF of the ID
<input type="file" name="id_file" accept="image/jpeg,image/png,image/webp,application/pdf">
<span class="muted">A driver's license or another Philippine government ID. If you update the price, choose the file again.</span>
</label>
<section class="price" aria-live="polite">
<strong data-price>{price}</strong>
<p class="muted" data-detail>{detail}</p>
<p data-end>{end}</p>
<p class="warn" data-warning>{warning}</p>
<p class="muted">Late return is ₱150 for each started hour. It is not included in this price.</p>
</section>
<div class="step-nav">
<button type="button" class="secondary" data-back>Back</button>
<button type="submit" data-confirm disabled>Confirm booking</button>
</div>
<button type="submit" class="secondary" formmethod="get" formaction="/">Update price</button>
</div>
</form>
<script type="application/json" id="held-times">{held}</script>
<script type="application/json" id="fleet">{fleet}</script>
<script>{script}</script>
{auth_script}
</section>
{schedule}
{reason_script}
</div>"#,
        title = esc(&page.site_title),
        menu = menu,
        facebook_page = facebook_page_link(),
        can_book = can_book_attr,
        admin_attr = admin_attr,
        month = month_value,
        note = note,
        form_error = esc(form_error),
        schedule = schedule,
        cars = cars_html(page),
        metro = checked(&page.form.zone, "metro_manila"),
        outside = checked(&page.form.zone, "outside_metro"),
        twelve = checked(&page.form.plan, "twelve_hour"),
        daily = checked(&page.form.plan, "daily"),
        days_hidden = days_hidden,
        days = esc(&page.form.days),
        start = esc(&page.form.start_local),
        step = step,
        step_label = esc(&step_label),
        step1 = hide(1),
        step2 = hide(2),
        step3 = hide(3),
        step4 = hide(4),
        step5 = hide(5),
        start_date = esc(&start_date),
        today = today_value,
        latest = latest_value,
        hours = hour_options(page, &start_hour),
        now = page.now.format("%Y-%m-%dT%H:%M"),
        schedule_flag = if page.schedule_ready { "yes" } else { "no" },
        held = held_json(page),
        fleet = fleet_json(page),
        reason_script = REASON_SCRIPT,
        name = esc(&page.form.name),
        mobile = esc(&page.form.mobile),
        email = esc(signed_in),
        auth_status = auth_status,
        sign_in_hidden = sign_in_hidden,
        sign_out_hidden = sign_out_hidden,
        facebook = esc(&page.form.facebook_url),
        id_options = id_options(&page.form.id_type),
        price = esc(&page.price_label),
        detail = esc(&page.detail),
        end = esc(&page.end_label),
        warning = warning,
        hold1 = hold(1),
        hold2 = hold(2),
        hold3 = hold(3),
        hold4 = hold(4),
        script = SCRIPT,
        auth_script = auth_script(page),
    );
    document(&page.site_title, &body)
}

pub fn render_result(page: &ResultPage) -> String {
    let body = if let Some(booked) = &page.booked {
        format!(
            r#"<h1>Request received</h1>
<p class="lede">{car}</p>
<section class="price">
<strong>{price}</strong>
<p class="muted">{detail}</p>
<p>{start} to {end}</p>
<p class="muted">This price does not include a late return. Late hours are ₱150 each, added when the car is back.</p>
</section>
<p>The owner will check your ID, email, and Facebook profile before this is confirmed. The time stays held until they approve or deny it.</p>
<p>Reference <strong>{id}</strong></p>
<a class="button" href="/">Back to the form</a>"#,
            car = esc(&booked.car),
            price = esc(&booked.label),
            detail = esc(&booked.detail),
            start = esc(&booked.start),
            end = esc(&booked.end),
            id = esc(&booked.id),
        )
    } else if let Some(error) = &page.error {
        format!(
            r#"<h1>Not booked</h1>
<p class="warn">{error}</p>
<a class="button" href="/">Try another time</a>"#,
            error = esc(error),
        )
    } else {
        r#"<h1>Not booked</h1>
<p>There is no booking to show.</p>
<a class="button" href="/">Back to the form</a>"#
            .to_string()
    };
    let title = if page.booked.is_some() {
        "Request received"
    } else {
        "Not booked"
    };
    document(
        &format!("{title} · {}", page.site_title),
        &format!(
            r#"<main class="narrow"><p class="brand"><a href="/">{site}</a></p>{facebook}{body}</main>"#,
            site = esc(&page.site_title),
            facebook = facebook_page_link(),
        ),
    )
}

fn schedule_html(page: &HomePage) -> String {
    let note = match &page.schedule_note {
        Some(note) => format!(r#"<p class="warn">{note}</p>"#, note = esc(note)),
        None => String::new(),
    };
    let max_month = add_months(month_start(page.today), 11);
    let next_month = add_months(page.month, 1);
    let two = if next_month <= max_month { " two" } else { "" };
    let second = if two.is_empty() {
        String::new()
    } else {
        month_table(page, next_month)
    };
    let legend = if page.schedule_ready {
        r#"<ul class="legend">
<li><span class="swatch open"></span> Open</li>
<li><span class="swatch pending"></span> Pending</li>
<li><span class="swatch partial"></span> Partly booked</li>
<li><span class="swatch taken"></span> Booked</li>
</ul>"#
    } else {
        ""
    };
    let list = if page.schedule_ready {
        blocked_list(page)
    } else {
        String::new()
    };
    let agenda = day_agenda(page);
    format!(
        r#"<section class="schedule" aria-labelledby="taken-heading">
<h2 id="taken-heading">Already booked</h2>
<p>Each marked day shows the hours that are held, including 3 hours after the return for washing and checks. Pending is still waiting to be chosen. Booked was approved. A held time is not open.</p>
{note}
<div class="month-nav">
{prev}
{next}
</div>
{legend}
<div class="months{two}">
{first}
{second}
</div>
{agenda}
{list}
</section>"#,
        prev = month_nav("Previous", add_months(page.month, -1), page, max_month),
        next = month_nav("Next", next_month, page, max_month),
        first = month_table(page, page.month),
        agenda = agenda,
    )
}

fn blocked_list(page: &HomePage) -> String {
    if page.blocks.is_empty() {
        return r#"<h3>Blocked times</h3>
<p>Nothing is booked from now on. Someone can still take an open time before you confirm.</p>"#
            .to_string();
    }
    let show_name = page.cars.len() > 1
        || page
            .blocks
            .iter()
            .map(|block| block.car_name.as_str())
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            > 1;
    let mut items = String::new();
    for block in &page.blocks {
        let when = format!("{} – {}", clock(block.start), clock(ready_at(block.end)));
        let state = if block.pending { " · Pending" } else { "" };
        if show_name {
            items.push_str(&format!(
                "<li><strong>{}</strong> {}{}</li>",
                esc(&block.car_name),
                esc(&when),
                state
            ));
        } else {
            items.push_str(&format!("<li>{}{}</li>", esc(&when), state));
        }
    }
    format!(r#"<h3>Blocked times</h3><ul class="taken-list">{items}</ul>"#)
}

fn month_nav(label: &str, target: NaiveDate, page: &HomePage, max_month: NaiveDate) -> String {
    let earliest = month_start(page.today);
    if target < earliest || target > max_month {
        return format!(r#"<span class="nav off">{label}</span>"#);
    }
    format!(
        r#"<a class="nav" href="{href}">{label}</a>"#,
        href = esc(&keep_href(&page.form, target, page.selected_day, page.step))
    )
}

fn month_table(page: &HomePage, month: NaiveDate) -> String {
    let caption = month.format("%B %Y");
    let mut rows = String::new();
    let cells = month_cells(month);
    for week in cells.chunks(7) {
        rows.push_str("<tr>");
        for day in week {
            rows.push_str(&match day {
                None => "<td class=\"pad\"></td>".to_string(),
                Some(day) => day_cell(page, *day),
            });
        }
        rows.push_str("</tr>");
    }
    format!(
        r#"<table class="month">
<caption>{caption}</caption>
<thead><tr>
<th scope="col">Sun</th><th scope="col">Mon</th><th scope="col">Tue</th><th scope="col">Wed</th><th scope="col">Thu</th><th scope="col">Fri</th><th scope="col">Sat</th>
</tr></thead>
<tbody>{rows}</tbody>
</table>"#
    )
}

fn day_cell(page: &HomePage, day: NaiveDate) -> String {
    let today = if day == page.today { " today" } else { "" };
    if !page.schedule_ready {
        return format!(
            r#"<td class="plain{today}"><span class="num">{day}</span></td>"#,
            day = day.day()
        );
    }
    let (class, tag, label) = match day_kind(day, &page.blocks) {
        DayKind::Taken => ("taken", r#"<span class="tag">Booked</span>"#, "Booked"),
        DayKind::Partial => (
            "partial",
            r#"<span class="tag">Partly</span>"#,
            "Partly booked",
        ),
        DayKind::Pending => ("pending", r#"<span class="tag">Pending</span>"#, "Pending"),
        DayKind::Open if day < page.today => ("past", "", "Past"),
        DayKind::Open => ("open", "", "Open"),
    };
    let times = day_times(day, &page.blocks);
    let when = times
        .iter()
        .map(|line| format!(r#"<span class="when">{}</span>"#, esc(line)))
        .collect::<String>();
    let detail = if times.is_empty() {
        String::new()
    } else {
        format!(", {}", times.join(", "))
    };
    let selected = if page.selected_day == Some(day) {
        " selected"
    } else {
        ""
    };
    let body = format!(
        r#"<span class="num">{day}</span>{when}{tag}"#,
        day = day.day()
    );
    if page.show_admin {
        let current = if selected.is_empty() {
            ""
        } else {
            r#" aria-current="date""#
        };
        format!(
            r#"<td class="{class}{today}{selected}"><a class="daylink" href="{href}" aria-label="{day} {label}{detail}"{current}>{body}</a></td>"#,
            day = day.day(),
            href = esc(&keep_href(&page.form, page.month, Some(day), page.step)),
            detail = esc(&detail),
        )
    } else {
        format!(
            r#"<td class="{class}{today}" aria-label="{day} {label}{detail}">{body}</td>"#,
            day = day.day(),
            detail = esc(&detail),
        )
    }
}

fn day_agenda(page: &HomePage) -> String {
    if !page.show_admin {
        return String::new();
    }
    let Some(day) = page.selected_day else {
        return r#"<h3>Who is booked</h3>
<p>Select a date to see who is booked.</p>"#
            .to_string();
    };
    let heading = format!("{}, {} {}", day.format("%A"), day.format("%B"), day.day());
    if page.day_people.is_empty() {
        return format!(
            r#"<h3>{heading}</h3>
<p>Nobody is booked on this day.</p>"#,
            heading = esc(&heading)
        );
    }
    let mut items = String::new();
    for person in &page.day_people {
        let facebook = if person.facebook_url.starts_with("https://www.facebook.com/") {
            format!(
                r#"<p><a href="{url}">Facebook profile</a></p>"#,
                url = esc(&person.facebook_url)
            )
        } else {
            String::new()
        };
        let car = if page.cars.len() > 1 {
            format!(" · {}", esc(&person.car_name))
        } else {
            String::new()
        };
        let choice = if person.can_approve {
            decision_form(
                &person.id,
                Some(&keep_href(
                    &page.form,
                    page.month,
                    page.selected_day,
                    page.step,
                )),
            )
        } else if person.overlaps {
            r#"<p class="warn">Overlaps a booked time, so this cannot be accepted.</p>"#.to_string()
        } else {
            String::new()
        };
        items.push_str(&format!(
            r#"<li><strong>{name}</strong> <span class="muted">{status}</span>
<p>{when}{car}</p>
<p>{mobile} · {email}</p>
{facebook}
{choice}</li>"#,
            name = esc(&person.customer_name),
            status = esc(person.status_label),
            when = esc(&format!("{} – {}", clock(person.start), clock(person.end))),
            mobile = esc(&person.mobile),
            email = esc(&person.email),
        ));
    }
    format!(
        r#"<h3>{heading}</h3><ul class="taken-list">{items}</ul>"#,
        heading = esc(&heading)
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DayKind {
    Open,
    Pending,
    Partial,
    Taken,
}

fn day_times(day: NaiveDate, blocks: &[PublicBlock]) -> Vec<String> {
    let manila = manila_offset();
    let Some(start) = day
        .and_hms_opt(0, 0, 0)
        .and_then(|naive| naive.and_local_timezone(manila).single())
    else {
        return Vec::new();
    };
    let end = start + Duration::days(1);
    let hits: Vec<&PublicBlock> = blocks
        .iter()
        .filter(|block| {
            block.start < end && (block.open_ended || start < ready_at(block.end))
        })
        .collect();
    let show_car = hits
        .iter()
        .map(|block| block.car_name.as_str())
        .collect::<std::collections::BTreeSet<_>>()
        .len()
        > 1;
    hits.into_iter()
        .map(|block| {
            let held_end = ready_at(block.end);
            if block.open_ended {
                let span = if block.start < start {
                    "All day".to_string()
                } else {
                    format!("from {}", hour_label(block.start))
                };
                return if show_car {
                    format!("{} · {span}", block.car_name)
                } else {
                    span
                };
            }
            let continues = held_end > end;
            let begins_earlier = block.start < start;
            let span = if begins_earlier && continues {
                "All day".to_string()
            } else if begins_earlier {
                format!("until {}", hour_label(held_end))
            } else if held_end == end {
                format!("{} – midnight", hour_label(block.start))
            } else if continues {
                format!("from {}", hour_label(block.start))
            } else {
                format!("{} – {}", hour_label(block.start), hour_label(held_end))
            };
            if show_car {
                format!("{} · {span}", block.car_name)
            } else {
                span
            }
        })
        .collect()
}

fn hour_label(time: chrono::DateTime<chrono::FixedOffset>) -> String {
    let hour = match time.hour() % 12 {
        0 => 12,
        hour => hour,
    };
    let suffix = if time.hour() < 12 { "AM" } else { "PM" };
    if time.minute() == 0 {
        format!("{hour}\u{00a0}{suffix}")
    } else {
        format!("{hour}:{:02}\u{00a0}{suffix}", time.minute())
    }
}

fn day_kind(day: NaiveDate, blocks: &[PublicBlock]) -> DayKind {
    let manila = manila_offset();
    let Some(start) = day
        .and_hms_opt(0, 0, 0)
        .and_then(|naive| naive.and_local_timezone(manila).single())
    else {
        return DayKind::Open;
    };
    let end = start + Duration::days(1);
    let mut confirmed_full = false;
    let mut confirmed_part = false;
    let mut pending = false;
    for block in blocks {
        if block.start < end && (block.open_ended || start < ready_at(block.end)) {
            if block.pending {
                pending = true;
            } else if (block.open_ended && block.start <= start)
                || (block.start <= start && ready_at(block.end) >= end)
            {
                confirmed_full = true;
            } else {
                confirmed_part = true;
            }
        }
    }
    if confirmed_full {
        DayKind::Taken
    } else if confirmed_part {
        DayKind::Partial
    } else if pending {
        DayKind::Pending
    } else {
        DayKind::Open
    }
}

fn month_cells(month: NaiveDate) -> Vec<Option<NaiveDate>> {
    let mut cells = Vec::new();
    for _ in 0..month.weekday().num_days_from_sunday() {
        cells.push(None);
    }
    let mut day = month;
    while day.month() == month.month() {
        cells.push(Some(day));
        day = day.succ_opt().unwrap_or(day);
        if cells.len() > 42 {
            break;
        }
    }
    while cells.len() % 7 != 0 {
        cells.push(None);
    }
    cells
}

pub fn shown_month(value: Option<&str>, today: NaiveDate) -> NaiveDate {
    let current = month_start(today);
    let max = add_months(current, 11);
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return current;
    };
    let Some((year, month)) = value.split_once('-') else {
        return current;
    };
    let Ok(year) = year.parse::<i32>() else {
        return current;
    };
    let Ok(month) = month.parse::<u32>() else {
        return current;
    };
    let Some(picked) = NaiveDate::from_ymd_opt(year, month, 1) else {
        return current;
    };
    if picked < current {
        current
    } else if picked > max {
        max
    } else {
        picked
    }
}

fn month_start(day: NaiveDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(day.year(), day.month(), 1).unwrap_or(day)
}

fn add_months(month: NaiveDate, delta: i32) -> NaiveDate {
    let mut year = month.year();
    let mut next = month.month() as i32 + delta;
    while next < 1 {
        next += 12;
        year -= 1;
    }
    while next > 12 {
        next -= 12;
        year += 1;
    }
    NaiveDate::from_ymd_opt(year, next as u32, 1).unwrap_or(month)
}

pub fn shown_step(value: Option<&str>) -> u8 {
    match value.map(str::trim) {
        Some("2") => 2,
        Some("3") => 3,
        Some("4") => 4,
        Some("5") => 5,
        _ => 1,
    }
}

fn step_ready(page: &HomePage, step: u8) -> bool {
    match step {
        1 => page
            .signed_in
            .as_deref()
            .is_some_and(|email| !email.trim().is_empty()),
        2 => trip_ready(page),
        3 => hour_is_open(page),
        4 => {
            let name = page.form.name.trim();
            !name.is_empty()
                && name.chars().count() <= 200
                && !name.chars().any(char::is_control)
                && mobile_ready(&page.form.mobile)
        }
        _ => false,
    }
}

fn selected_car(page: &HomePage) -> Option<&Car> {
    page.cars.iter().find(|car| {
        car.available
            && car.id == page.form.car_id
            && car.kind == page.form.car_type
            && car_kind_label(&car.kind).is_some()
    })
}

fn trip_ready(page: &HomePage) -> bool {
    if selected_car(page).is_none() {
        return false;
    }
    match page.form.plan.as_str() {
        "twelve_hour" => true,
        "daily" => page
            .form
            .days
            .trim()
            .parse::<u32>()
            .is_ok_and(|days| (1..=366).contains(&days)),
        _ => false,
    }
}

fn mobile_ready(mobile: &str) -> bool {
    let digits = mobile.chars().filter(|ch| ch.is_ascii_digit()).count();
    (10..=13).contains(&digits)
}

fn start_parts(start_local: &str) -> (String, String) {
    let Some((date, time)) = start_local.split_once('T') else {
        return (String::new(), String::new());
    };
    let Some((hour, minute)) = time.split_once(':') else {
        return (date.to_string(), String::new());
    };
    if minute != "00" {
        return (date.to_string(), String::new());
    }
    let Ok(hour) = hour.parse::<u32>() else {
        return (date.to_string(), String::new());
    };
    if hour > 23 {
        return (date.to_string(), String::new());
    }
    (date.to_string(), hour.to_string())
}

fn chosen_car_id(page: &HomePage) -> &str {
    selected_car(page).map(|car| car.id.as_str()).unwrap_or("")
}

fn trip_span(page: &HomePage) -> Option<(Plan, u32)> {
    match page.form.plan.as_str() {
        "twelve_hour" => Some((Plan::TwelveHour, 1)),
        "daily" => {
            let days = page.form.days.trim().parse::<u32>().ok()?;
            (1..=366).contains(&days).then_some((Plan::Daily, days))
        }
        _ => None,
    }
}

fn hour_is_open(page: &HomePage) -> bool {
    let Some(hours) = listed_hours(page) else {
        return false;
    };
    let (_, hour) = start_parts(&page.form.start_local);
    hour.parse::<u32>().is_ok_and(|hour| hours.contains(&hour))
}

fn listed_hours(page: &HomePage) -> Option<Vec<u32>> {
    if !page.schedule_ready {
        return Some(Vec::new());
    }
    let (date, _) = start_parts(&page.form.start_local);
    if date.is_empty() {
        return None;
    }
    let mut parts = date.split('-');
    let year = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse().ok()?;
    let day = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    let (plan, days) = trip_span(page)?;
    Some(open_hours(
        date,
        plan,
        days,
        chosen_car_id(page),
        &page.blocks,
        page.now,
    ))
}

fn hour_choice(hour: u32) -> String {
    let suffix = if hour < 12 { "AM" } else { "PM" };
    let shown = match hour % 12 {
        0 => 12,
        shown => shown,
    };
    format!("{shown} {suffix}")
}

fn hour_options(page: &HomePage, selected: &str) -> String {
    let Some(hours) = listed_hours(page) else {
        return String::from(r#"<option value="">Choose a time</option>"#);
    };
    if hours.is_empty() {
        let label = if page.schedule_ready {
            "No open hour that day"
        } else {
            "Times could not be loaded"
        };
        return format!(r#"<option value="">{label}</option>"#);
    }
    let mut out = String::from(r#"<option value="">Choose a time</option>"#);
    for hour in hours {
        let picked = if selected == hour.to_string() {
            " selected"
        } else {
            ""
        };
        out.push_str(&format!(
            r#"<option value="{hour}"{picked}>{}</option>"#,
            hour_choice(hour),
        ));
    }
    out
}

fn held_json(page: &HomePage) -> String {
    if !page.schedule_ready {
        return "[]".to_string();
    }
    let rows: Vec<String> = page
        .blocks
        .iter()
        .map(|block| {
            format!(
                r#"{{"car":"{}","start":"{}","end":"{}","open":{}}}"#,
                json_escape(&block.car_id),
                block.start.format("%Y-%m-%dT%H:%M"),
                ready_at(block.end).format("%Y-%m-%dT%H:%M"),
                if block.open_ended { "true" } else { "false" },
            )
        })
        .collect();
    format!("[{}]", rows.join(","))
}

fn json_escape(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '<' => out.push_str("\\u003c"),
            ch if ch.is_control() => out.push_str(&format!("\\u{:04x}", u32::from(ch))),
            ch => out.push(ch),
        }
    }
    out
}

fn keep_href(form: &HomeForm, month: NaiveDate, day: Option<NaiveDate>, step: u8) -> String {
    let day = match day {
        Some(day) => format!("&day={:04}-{:02}-{:02}", day.year(), day.month(), day.day()),
        None => String::new(),
    };
    format!(
        "/?month={:04}-{:02}&car_id={}&car_type={}&zone={}&plan={}&days={}&start_at={}&customer_name={}&mobile={}&step={step}{day}",
        month.year(),
        month.month(),
        q(&form.car_id),
        q(&form.car_type),
        q(&form.zone),
        q(&form.plan),
        q(&form.days),
        q(&form.start_local),
        q(&form.name),
        q(&form.mobile),
    )
}

pub fn shown_day(value: Option<&str>, today: NaiveDate) -> Option<NaiveDate> {
    let value = value.map(str::trim).filter(|value| !value.is_empty())?;
    let mut parts = value.split('-');
    let year = parts.next()?.parse::<i32>().ok()?;
    let month = parts.next()?.parse::<u32>().ok()?;
    let day = parts.next()?.parse::<u32>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    let earliest = month_start(today);
    let latest = add_months(earliest, 12);
    if date < earliest || date >= latest {
        None
    } else {
        Some(date)
    }
}

fn clock(time: chrono::DateTime<chrono::FixedOffset>) -> String {
    time.format("%a, %b %d, %I:%M %p").to_string()
}

pub fn q(text: &str) -> String {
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

fn kind_phrase(kind: &str) -> &'static str {
    match kind {
        "sedan" => "sedan",
        "mpv" => "MPV",
        "suv" => "SUV",
        "pickup" => "pickup",
        _ => "car",
    }
}

fn kind_options(selected: &str) -> String {
    let mut out = String::from(r#"<option value="">Choose a type</option>"#);
    for (id, label) in CAR_KINDS {
        let picked = if selected == *id { " selected" } else { "" };
        out.push_str(&format!(
            r#"<option value="{id}"{picked}>{label}</option>"#
        ));
    }
    out
}

fn cars_html(page: &HomePage) -> String {
    let kind = page.form.car_type.as_str();
    let known = car_kind_label(kind).is_some();
    let matches: Vec<&Car> = page
        .cars
        .iter()
        .filter(|car| known && car.kind == kind)
        .collect();
    let placeholder = if !known {
        "Choose a type first".to_string()
    } else if matches.is_empty() {
        format!("No {} is available", kind_phrase(kind))
    } else {
        "Choose a car".to_string()
    };
    let disabled = if known && !matches.is_empty() {
        ""
    } else {
        " disabled"
    };
    let mut options = format!(r#"<option value="">{placeholder}</option>"#);
    for car in matches {
        let picked = if page.form.car_id == car.id {
            " selected"
        } else {
            ""
        };
        options.push_str(&format!(
            r#"<option value="{id}"{picked}>{label}</option>"#,
            id = esc(&car.id),
            label = esc(&offer_label(car)),
        ));
    }
    format!(
        r#"<label class="field">Type
<select name="car_type">{types}</select>
</label>
<label class="field">Car
<select name="car_id"{disabled}>{options}</select>
</label>"#,
        types = kind_options(kind),
    )
}

fn fleet_json(page: &HomePage) -> String {
    let rows: Vec<String> = page
        .cars
        .iter()
        .filter(|car| car_kind_label(&car.kind).is_some())
        .map(|car| {
            format!(
                r#"{{"id":"{}","kind":"{}","label":"{}"}}"#,
                json_escape(&car.id),
                json_escape(&car.kind),
                json_escape(&offer_label(car)),
            )
        })
        .collect();
    format!("[{}]", rows.join(","))
}

fn checked(current: &str, value: &str) -> &'static str {
    if current == value { " checked" } else { "" }
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const REASON_SCRIPT: &str = r#"<script>
document.querySelectorAll("form.actions").forEach((form) => {
  const reason = form.querySelector("[name=reason]");
  const cancel = form.querySelector("[data-cancel]");
  if (!reason || !cancel) return;
  const gate = () => { cancel.disabled = !reason.value.trim(); };
  reason.addEventListener("input", gate);
  gate();
});
</script>"#;

fn decision_form(id: &str, return_to: Option<&str>) -> String {
    let back = match return_to {
        Some(back) => format!(
            r#"<input type="hidden" name="return_to" value="{back}">"#,
            back = esc(back)
        ),
        None => String::new(),
    };
    format!(
        r#"<form class="actions" method="post" action="/admin/review">
<input type="hidden" name="id" value="{id}">
{back}
<label class="field">Reason for cancelling
<textarea name="reason" maxlength="500" rows="3" placeholder="The customer receives this with the cancellation."></textarea>
</label>
<div class="step-nav">
<button type="submit" name="decision" value="approve">Approve</button>
<button type="submit" class="secondary" name="decision" value="deny" data-cancel disabled>Cancel</button>
</div>
</form>"#,
        id = esc(id),
    )
}

pub fn render_admin(page: &AdminPage) -> String {
    let note = match &page.note {
        Some(note) => format!(r#"<p class="warn">{note}</p>"#, note = esc(note)),
        None => String::new(),
    };
    let rows = if page.rows.is_empty() && page.note.is_none() {
        r#"<p>No requests are waiting.</p>"#.to_string()
    } else {
        page.rows
            .iter()
            .map(|row| {
                let facebook = if row.facebook_url.starts_with("https://www.facebook.com/") {
                    format!(
                        r#"<p><a href="{url}">Facebook profile</a></p>"#,
                        url = esc(&row.facebook_url)
                    )
                } else {
                    String::new()
                };
                let id_link = match &row.id_href {
                    Some(href) => format!(r#" · <a href="{href}">View ID</a>"#, href = esc(href)),
                    None => String::new(),
                };
                format!(
                    r#"<article class="car">
<h2>{customer}</h2>
<p>{id} · {car}</p>
<p>{when} · {price}</p>
<p>{mobile} · {email}</p>
{facebook}
<p>{id_label}{id_link}</p>
{actions}
</article>"#,
                    customer = esc(&row.customer),
                    id = esc(&row.id),
                    car = esc(&row.car),
                    when = esc(&row.when),
                    price = esc(&row.price),
                    mobile = esc(&row.mobile),
                    email = esc(&row.email),
                    facebook = facebook,
                    id_label = esc(&row.id_label),
                    id_link = id_link,
                    actions = decision_form(&row.id, None),
                )
            })
            .collect()
    };
    let menu = if page.email.is_empty() {
        site_bar(&page.site_title)
    } else {
        admin_menu(&page.site_title, "requests", &page.email, true)
    };
    let body = format!(
        r#"{menu}<main class="board">
<h1>Requests waiting for a check</h1>
{note}
<div class="cards">
{rows}
</div>
<a class="button" href="/">Back to bookings</a>
{reason_script}
</main>"#,
        reason_script = REASON_SCRIPT,
        note = note,
        rows = rows,
    );
    document(&format!("Review requests · {}", page.site_title), &body)
}

pub fn render_booked(page: &BookedPage) -> String {
    let note = match &page.note {
        Some(note) => format!(r#"<p class="warn">{note}</p>"#, note = esc(note)),
        None => String::new(),
    };
    let rows = if page.rows.is_empty() && page.note.is_none() {
        r#"<p>No bookings yet.</p>"#.to_string()
    } else {
        page.rows
            .iter()
            .map(|row| {
                let facebook = if row.facebook_url.starts_with("https://www.facebook.com/") {
                    format!(
                        r#"<p><a href="{url}">Facebook profile</a></p>"#,
                        url = esc(&row.facebook_url)
                    )
                } else {
                    String::new()
                };
                let id_link = match &row.id_href {
                    Some(href) => format!(r#" · <a href="{href}">View ID</a>"#, href = esc(href)),
                    None => String::new(),
                };
                let extra = if row.extra.is_empty() {
                    String::new()
                } else {
                    format!(r#"<p>{}</p>"#, esc(&row.extra))
                };
                let action = if row.action.is_empty() {
                    String::new()
                } else {
                    let hold = if row.action_ready { "" } else { " disabled" };
                    format!(
                        r#"<form method="post" action="/admin/booked">
<input type="hidden" name="id" value="{id}">
<button type="submit" name="step" value="{step}"{hold}>{label}</button>
</form>"#,
                        id = esc(&row.id),
                        step = esc(&row.action),
                        hold = hold,
                        label = esc(&row.action_label),
                    )
                };
                format!(
                    r#"<article class="car">
<p class="badge {status_class}">{status}</p>
<h2>{customer}</h2>
<p>{id} · {car}</p>
<p>{when} · {price}</p>
<p>{mobile} · {email}</p>
{facebook}
<p>{id_label}{id_link}</p>
{extra}
{action}
</article>"#,
                    status_class = esc(&row.status_class),
                    status = esc(&row.status),
                    customer = esc(&row.customer),
                    id = esc(&row.id),
                    car = esc(&row.car),
                    when = esc(&row.when),
                    price = esc(&row.price),
                    mobile = esc(&row.mobile),
                    email = esc(&row.email),
                    facebook = facebook,
                    id_label = esc(&row.id_label),
                    id_link = id_link,
                    extra = extra,
                    action = action,
                )
            })
            .collect()
    };
    let menu = if page.email.is_empty() {
        site_bar(&page.site_title)
    } else {
        admin_menu(&page.site_title, "booked", &page.email, true)
    };
    let earnings = match &page.earnings {
        Some(earnings) => format!(
            r#"<section class="earnings" aria-label="Earnings">
<p class="muted">Earnings</p>
<strong>{total}</strong>
<p class="split">{collected} collected · {coming} still to come</p>
</section>"#,
            total = esc(&earnings.total),
            collected = esc(&earnings.collected),
            coming = esc(&earnings.coming),
        ),
        None => String::new(),
    };
    let body = format!(
        r#"{menu}<main class="board">
<h1>Booked</h1>
<p class="muted">Booked means they committed. Mark it when they leave, and again when the car is surrendered.</p>
{earnings}
{note}
<div class="cards">
{rows}
</div>
</main>"#,
        earnings = earnings,
        note = note,
        rows = rows,
    );
    document(&format!("Booked · {}", page.site_title), &body)
}

pub fn render_fleet(page: &FleetPage) -> String {
    let note = match &page.note {
        Some(note) => format!(r#"<p class="warn">{note}</p>"#, note = esc(note)),
        None => String::new(),
    };
    let editors = if page.editable {
        format!(
            r#"<div class="fleet">
{form}
{lists}
</div>
{script}"#,
            form = fleet_form(),
            lists = fleet_lists(&page.cars),
            script = FLEET_SCRIPT,
        )
    } else {
        String::new()
    };
    let menu = if page.email.is_empty() {
        site_bar(&page.site_title)
    } else {
        admin_menu(&page.site_title, "cars", &page.email, true)
    };
    let body = format!(
        r#"{menu}<main class="wide">
<h1>Cars</h1>
{note}
{editors}
</main>"#,
        note = note,
        editors = editors,
    );
    document(&format!("Cars · {}", page.site_title), &body)
}

fn fleet_form() -> String {
    format!(
        r#"<form class="car" method="post" action="/admin/cars" data-car-form>
<h2 data-form-title>Add a car</h2>
<input type="hidden" name="id" value="">
<label class="field">Type
<select name="kind">{kinds}</select>
</label>
<label class="field">Model
<input type="text" name="name" maxlength="80" autocomplete="off" required>
</label>
<label class="field">Color
<input type="text" name="color" maxlength="40" autocomplete="off" required>
</label>
<label class="check"><input type="checkbox" name="available" value="yes" checked> Offered for booking</label>
<div class="step-nav">
<button type="submit" data-save>Add car</button>
<button type="button" class="secondary" data-clear>Clear</button>
<button type="submit" name="action" value="delete" class="secondary" data-delete formnovalidate hidden>Delete</button>
</div>
</form>"#,
        kinds = kind_options(""),
    )
}

fn fleet_lists(cars: &[Car]) -> String {
    let mut out = String::from(r#"<div class="fleet-lists">"#);
    for (id, label) in CAR_KINDS {
        let group: Vec<&Car> = cars.iter().filter(|car| car.kind == *id).collect();
        out.push_str(&fleet_group(label, &group));
    }
    let unset: Vec<&Car> = cars
        .iter()
        .filter(|car| car_kind_label(&car.kind).is_none())
        .collect();
    if !unset.is_empty() {
        out.push_str(&fleet_group("Not set", &unset));
    }
    out.push_str("</div>");
    out
}

fn fleet_group(title: &str, cars: &[&Car]) -> String {
    let mut ordered = cars.to_vec();
    ordered.sort_by_key(|car| (car.name.to_lowercase(), car.color.to_lowercase()));
    let body = if ordered.is_empty() {
        r#"<p class="muted">None yet.</p>"#.to_string()
    } else {
        let mut rows = String::new();
        for car in ordered {
            let offered = if car.available { "yes" } else { "no" };
            let offered_label = if car.available { "Yes" } else { "Hidden" };
            let offered_class = if car.available { "" } else { r#" class="muted""# };
            rows.push_str(&format!(
                r#"<tr class="pick" tabindex="0" role="button" data-pick data-id="{id}" data-kind="{kind}" data-name="{name}" data-color="{color}" data-offered="{offered}"><td>{model}</td><td>{paint}</td><td{offered_class}>{offered_label}</td></tr>"#,
                id = esc(&car.id),
                kind = esc(&car.kind),
                name = esc(&car.name),
                color = esc(&car.color),
                offered = offered,
                model = cell_text(&car.name),
                paint = cell_text(&car.color),
                offered_class = offered_class,
                offered_label = offered_label,
            ));
        }
        format!(
            r#"<div class="table-wrap"><table class="fleet-table"><thead><tr><th scope="col">Model</th><th scope="col">Color</th><th scope="col">Offered</th></tr></thead><tbody>{rows}</tbody></table></div>"#,
            rows = rows,
        )
    };
    format!(
        r#"<section class="fleet-group"><h2>{title}</h2>{body}</section>"#,
        title = esc(title),
        body = body,
    )
}

fn cell_text(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        "—".to_string()
    } else {
        esc(value)
    }
}

const FLEET_SCRIPT: &str = r#"<script>
const form = document.querySelector("[data-car-form]");
const title = form.querySelector("[data-form-title]");
const save = form.querySelector("[data-save]");
const clear = form.querySelector("[data-clear]");
const remove = form.querySelector("[data-delete]");
const id = form.querySelector("[name=id]");
const kind = form.querySelector("[name=kind]");
const model = form.querySelector("[name=name]");
const color = form.querySelector("[name=color]");
const offered = form.querySelector("[name=available]");
function picks() { return [...document.querySelectorAll("[data-pick]")]; }
function blank() {
  id.value = "";
  kind.value = "";
  model.value = "";
  color.value = "";
  offered.checked = true;
  title.textContent = "Add a car";
  save.textContent = "Add car";
  remove.hidden = true;
  picks().forEach((row) => row.removeAttribute("aria-current"));
}
function choose(row) {
  id.value = row.dataset.id || "";
  kind.value = row.dataset.kind || "";
  model.value = row.dataset.name || "";
  color.value = row.dataset.color || "";
  offered.checked = row.dataset.offered === "yes";
  title.textContent = "Edit this car";
  save.textContent = "Save";
  remove.hidden = false;
  picks().forEach((other) => other.removeAttribute("aria-current"));
  row.setAttribute("aria-current", "true");
  model.focus();
}
picks().forEach((row) => {
  row.addEventListener("click", () => choose(row));
  row.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    choose(row);
  });
});
clear.addEventListener("click", blank);
</script>"#;

fn id_options(selected: &str) -> String {
    ID_TYPES
        .iter()
        .map(|(code, label)| {
            let selected = if *code == selected { " selected" } else { "" };
            format!(
                r#"<option value="{code}"{selected}>{label}</option>"#,
                code = esc(code),
                label = esc(label),
            )
        })
        .collect()
}

fn auth_script(page: &HomePage) -> String {
    let ready = page.auth_ready
        && js_safe(&page.firebase_api_key)
        && js_safe(&page.firebase_project)
        && js_safe(&page.firebase_domain);
    if !ready {
        return r#"<script type="module">
const status = document.querySelector("[data-auth-status]");
const confirmButton = document.querySelector("[data-confirm]");
if (status) status.textContent = "Sign-in is not set up yet, so booking stays closed.";
if (confirmButton) confirmButton.disabled = true;
</script>"#
            .to_string();
    }
    format!(
        r#"<script type="module">
import {{ initializeApp }} from "https://www.gstatic.com/firebasejs/10.14.1/firebase-app.js";
import {{ getAuth, GoogleAuthProvider, signInWithPopup, signOut }} from "https://www.gstatic.com/firebasejs/10.14.1/firebase-auth.js";
const form = document.querySelector("form");
const status = document.querySelector("[data-auth-status]");
const signIn = document.querySelector("[data-sign-in]");
const signOutButton = document.querySelector("[data-sign-out]");
function paint(email) {{
  status.dataset.email = email || "";
  status.textContent = email
    ? "Signed in as " + email
    : "Sign in with Google before you book. The email on that account is the one we keep.";
  signIn.hidden = Boolean(email);
  signOutButton.hidden = !email;
  if (window.gateStep) window.gateStep();
}}
const auth = getAuth(initializeApp({{
  apiKey: "{api_key}",
  authDomain: "{domain}",
  projectId: "{project}",
}}));
paint(status.dataset.email || "");
signIn.addEventListener("click", async () => {{
  try {{
    const result = await signInWithPopup(auth, new GoogleAuthProvider());
    const idToken = await result.user.getIdToken();
    const response = await fetch("/session", {{
      method: "POST",
      headers: {{ "content-type": "application/x-www-form-urlencoded" }},
      body: new URLSearchParams({{ id_token: idToken }}),
    }});
    if (!response.ok) {{
      status.textContent = "Google sign-in did not finish. Try again.";
      return;
    }}
    await response.json();
    const next = new URL(location.href);
    next.searchParams.delete("error");
    next.searchParams.set("step", "2");
    location.assign(next.pathname + next.search);
  }} catch (_) {{
    status.textContent = "Google sign-in did not finish. Try again.";
  }}
}});
signOutButton.addEventListener("click", async () => {{
  await fetch("/session", {{ method: "DELETE" }});
  await signOut(auth).catch(() => {{}});
  location.assign("/");
}});
</script>"#,
        api_key = page.firebase_api_key,
        domain = page.firebase_domain,
        project = page.firebase_project,
    )
}

fn js_safe(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == '.')
}

fn document(title: &str, body: &str) -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<style>
{css}
</style>
</head>
<body>
{body}
</body>
</html>
"#,
        title = esc(title),
        css = CSS,
    )
}

const CSS: &str = r#"
:root {
  --paper: #f3efe6;
  --card: #fffdf8;
  --ink: #1d1914;
  --muted: #5f584e;
  --line: #e0d6c8;
  --accent: #0c6b4d;
  --accent-ink: #ffffff;
  --warn: #8d3428;
}
* { box-sizing: border-box; }
[hidden] { display: none !important; }
body {
  margin: 0;
  min-height: 100vh;
  background: var(--paper);
  color: var(--ink);
  font: 1rem/1.45 ui-sans-serif, system-ui, sans-serif;
}
@media (min-width: 48rem) {
  body { font-size: 1.05rem; }
}
:focus-visible { outline: 3px solid var(--accent); outline-offset: 2px; }
.menu {
  position: sticky;
  top: 0;
  z-index: 3;
  display: grid;
  gap: 0.5rem;
  align-items: stretch;
  padding: max(0.7rem, env(safe-area-inset-top)) max(0.85rem, env(safe-area-inset-right)) 0.75rem max(0.85rem, env(safe-area-inset-left));
  background: var(--ink);
  color: #f6f1e8;
}
.menu-brand {
  color: inherit;
  font-weight: 700;
  letter-spacing: -0.02em;
  text-decoration: none;
}
.menu-links {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 0.2rem;
  padding: 0.2rem;
  border-radius: 14px;
  background: rgba(246, 241, 232, 0.08);
}
.menu-links a {
  display: block;
  min-width: 0;
  margin: 0;
  padding: 0.42rem 0.2rem;
  border-radius: 11px;
  color: #f6f1e8;
  font-size: 0.82rem;
  line-height: 1.2;
  text-align: center;
  text-decoration: none;
}
.menu-links a:hover { background: rgba(246, 241, 232, 0.12); }
.menu-links a[aria-current="page"] {
  background: var(--accent);
  color: var(--accent-ink);
}
.menu-links a[aria-current="page"]:hover { background: var(--accent); }
.menu-who {
  margin: 0;
  color: #d9d0c3;
  font-size: 0.82rem;
  overflow-wrap: anywhere;
}
@media (min-width: 48rem) {
  .menu {
    grid-template-columns: minmax(0, 1fr) auto;
    grid-template-areas: "brand who" "links links";
    align-items: center;
    column-gap: 1rem;
    row-gap: 0.55rem;
    padding: 0.75rem 1.25rem 0.85rem;
  }
  .menu-brand { grid-area: brand; }
  .menu-who {
    grid-area: who;
    justify-self: end;
    max-width: 16rem;
    overflow: hidden;
    text-align: right;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.88rem;
  }
  .menu-links {
    grid-area: links;
    display: flex;
    width: 100%;
    gap: 0.15rem;
    padding: 0.2rem;
    border-radius: 999px;
  }
  .menu-links a {
    flex: 1 1 0;
    width: auto;
    padding: 0.48rem 0.55rem;
    border-radius: 999px;
    font-size: 0.95rem;
  }
}
@media (min-width: 64rem) {
  .menu {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.65rem 1rem;
    padding: 0.55rem max(1.25rem, calc((100% - 90rem) / 2 + 1.25rem));
  }
  .menu-brand, .menu-who, .menu-links { grid-area: auto; }
  .menu-links {
    display: flex;
    flex-wrap: wrap;
    gap: 0.15rem;
    width: auto;
    padding: 0.18rem;
    border-radius: 999px;
  }
  .menu-links a {
    flex: 0 0 auto;
    width: auto;
    padding: 0.32rem 0.85rem;
    border-radius: 999px;
    font-size: 0.95rem;
    line-height: 1.3;
  }
  .menu-who {
    margin-left: auto;
    justify-self: auto;
    text-align: left;
    font-size: 0.88rem;
  }
}
.top {
  padding: 1.1rem max(0.9rem, env(safe-area-inset-right)) 0.9rem max(0.9rem, env(safe-area-inset-left));
  border-bottom: 1px solid var(--line);
  background: var(--card);
}
@media (min-width: 48rem) {
  .top { padding: 1.35rem 1.5rem 1.1rem; }
}
@media (min-width: 64rem) {
  .top {
    padding-top: 1.5rem;
    padding-bottom: 1.15rem;
    padding-left: max(1.75rem, calc((100% - 90rem) / 2 + 1.75rem));
    padding-right: max(1.75rem, calc((100% - 90rem) / 2 + 1.75rem));
  }
}
.top h1 { font-size: clamp(1.7rem, 2.4vw, 2.3rem); line-height: 1.1; margin: 0 0 0.25rem; }
.brand { margin: 0 0 0.8rem; font-weight: 650; }
.brand a { color: inherit; text-decoration: none; }
.top p { margin: 0; color: var(--muted); max-width: 46rem; }
.social, .top .social { margin: 0.75rem 0 0; }
.social a {
  display: inline-block;
  width: auto;
  margin: 0;
  padding: 0.35rem 0.9rem;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: white;
  color: var(--ink);
  font-size: 0.95rem;
  text-decoration: none;
}
.social a:hover { border-color: var(--accent); }
.layout {
  display: flex;
  flex-direction: column;
  gap: 1.25rem;
  width: 100%;
  min-width: 0;
  padding: 1rem max(0.75rem, env(safe-area-inset-right)) 2.5rem max(0.75rem, env(safe-area-inset-left));
}
@media (min-width: 48rem) {
  .layout { gap: 1.5rem; padding: 1.35rem 1.35rem 3rem; }
}
.schedule { order: -1; container-type: inline-size; }
.book, .schedule {
  background: transparent;
  min-width: 0;
}
.book h2, .schedule h2 { margin: 0 0 0.35rem; font-size: 1.35rem; }
.narrow, .board, .wide {
  margin: 0 auto;
  min-width: 0;
  padding: 1.15rem max(0.85rem, env(safe-area-inset-right)) 2.5rem max(0.85rem, env(safe-area-inset-left));
}
.narrow, .board { max-width: 40rem; }
.wide { max-width: 72rem; }
.cards { display: grid; gap: 1rem; min-width: 0; }
.cards > .car { margin: 0; }
.cards > p { grid-column: 1 / -1; }
.board > a.button { max-width: 24rem; }
@media (min-width: 48rem) {
  .narrow, .board, .wide { padding: 1.6rem 1.35rem 3rem; }
  .board { max-width: 54rem; }
  .cards { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
@media (min-width: 64rem) {
  .narrow, .board, .wide { padding: 2rem 1.5rem 3.5rem; }
  .board, .wide { max-width: 76rem; }
}
.fleet { display: grid; gap: 1.25rem; align-items: start; }
.fleet-lists { display: grid; gap: 1.25rem; align-items: start; }
@media (min-width: 64rem) {
  .fleet { grid-template-columns: minmax(18rem, 24rem) minmax(0, 1fr); }
  .fleet > .car { position: sticky; top: 4.75rem; margin-bottom: 0; }
}
.fleet-group h2 { margin: 0 0 0.45rem; font-size: 1.05rem; }
.table-wrap {
  overflow-x: auto;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--card);
}
.fleet-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 0.98rem;
}
.fleet-table th, .fleet-table td {
  padding: 0.7rem 0.85rem;
  text-align: left;
  vertical-align: middle;
}
.fleet-table th {
  font-size: 0.78rem;
  font-weight: 650;
  color: var(--muted);
  background: #f7f4ee;
  border-bottom: 1px solid var(--line);
}
.fleet-table td { border-bottom: 1px solid var(--line); }
.fleet-table tbody tr:last-child td { border-bottom: 0; }
.fleet-table tr.pick { cursor: pointer; }
.fleet-table tr.pick:hover td { background: #f7f4ee; }
.fleet-table tr.pick[aria-current="true"] td { background: #e7f2ec; }
.fleet-table tr.pick:focus-visible td { outline: 3px solid var(--accent); outline-offset: -3px; }
h1 { font-size: clamp(1.55rem, 1.2rem + 1.4vw, 2.15rem); line-height: 1.15; margin: 0 0 0.4rem; }
.months.two .month + .month { display: none; }
@container (min-width: 42rem) {
  .months.two { grid-template-columns: 1fr 1fr; }
  .months.two .month + .month { display: table; }
}
@media (min-width: 64rem) {
  .months.two { grid-template-columns: 1fr; }
  .months.two .month + .month { display: table; }
}
@container (min-width: 50rem) {
  .months.two { grid-template-columns: 1fr 1fr; }
}
@media (min-width: 64rem) {
  .layout {
    display: grid;
    grid-template-columns: minmax(22rem, 34rem) minmax(0, 1fr);
    align-items: start;
    gap: 1.75rem;
    width: min(90rem, 100%);
    margin: 0 auto;
    min-height: calc(100vh - 6.5rem);
    padding: 1.5rem 1.75rem 3rem;
  }
  .schedule { order: 0; position: sticky; top: 4.75rem; }
  .taken-list { max-height: 18rem; overflow: auto; }
}
.lede, p { margin: 0 0 0.8rem; }
.muted { color: var(--muted); }
.warn { color: var(--warn); }
.car, .price {
  background: var(--card);
  border: 1px solid var(--line);
  border-radius: 16px;
  padding: 1rem 1.1rem;
  margin: 0 0 1rem;
  min-width: 0;
  overflow-wrap: anywhere;
}
.badge {
  display: inline-block;
  margin: 0 0 0.45rem;
  padding: 0.12rem 0.6rem;
  border-radius: 999px;
  background: #e7f2ec;
  color: var(--accent);
  font-size: 0.82rem;
  font-weight: 650;
}
.badge.out { background: #f3d7a1; color: var(--ink); }
.badge.returned { background: #f3efe6; color: var(--muted); }
.earnings {
  background: var(--card);
  border: 1px solid var(--line);
  border-radius: 16px;
  padding: 1rem 1.1rem 1.05rem;
  margin: 0 0 1rem;
  min-width: 0;
  overflow-wrap: anywhere;
}
.earnings p { margin: 0; }
.earnings .muted { margin-bottom: 0.15rem; }
.earnings strong {
  display: block;
  font-size: clamp(1.8rem, 1.2rem + 2vw, 2.4rem);
  letter-spacing: -0.03em;
  font-variant-numeric: tabular-nums;
}
.earnings .split { margin-top: 0.3rem; color: var(--muted); }
@media (min-width: 48rem) {
  .earnings {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    column-gap: 1.5rem;
    align-items: end;
  }
  .earnings .muted { grid-column: 1 / -1; }
  .earnings strong { margin-bottom: 0.15rem; }
  .earnings .split { margin: 0 0 0.35rem; text-align: right; }
}
label.check {
  display: flex;
  align-items: center;
  gap: 0.55rem;
  margin: 0 0 0.9rem;
  font-weight: 450;
}
label.check input { width: 1.1rem; height: 1.1rem; margin: 0; }
.price strong {
  display: block;
  font-size: clamp(2rem, 1.4rem + 2vw, 2.6rem);
  letter-spacing: -0.03em;
  font-variant-numeric: tabular-nums;
}
fieldset { border: 0; margin: 0 0 1rem; padding: 0; }
legend, .field { font-weight: 650; }
.field { display: block; margin: 0 0 1rem; }
.field .muted { display: block; margin-top: 0.35rem; font-weight: 450; }
.auth { margin: 0 0 1rem; }
.actions { display: flex; flex-direction: column; gap: 0.85rem; }
.actions .field { margin: 0; }
dialog.notice {
  border: 0;
  border-radius: 16px;
  padding: 1.3rem 1.35rem 1.2rem;
  max-width: min(28rem, calc(100vw - 2rem));
  background: var(--card);
  color: var(--ink);
  box-shadow: 0 18px 50px rgba(29, 25, 20, 0.28);
}
dialog.notice::backdrop { background: rgba(29, 25, 20, 0.45); }
dialog.notice h2 { margin: 0 0 0.45rem; font-size: 1.35rem; }
dialog.notice p { margin: 0 0 1rem; }
dialog.notice button { margin-top: 0; }
.step-label { margin: 0 0 0.9rem; font-weight: 650; }
.step-nav { display: flex; flex-wrap: wrap; gap: 0.6rem; align-items: center; }
.step-nav button { flex: 1 1 0; width: auto; min-width: 6.5rem; margin-top: 0; min-height: 2.8rem; }
.choices { display: grid; gap: 0.5rem; }
@media (min-width: 40rem) { .choices { grid-template-columns: 1fr 1fr; } }
.choice {
  display: block;
  border: 1px solid var(--line);
  border-radius: 12px;
  padding: 0.85rem 1rem;
  background: var(--card);
  cursor: pointer;
}
.choice:has(input:checked) {
  border-color: var(--accent);
  box-shadow: inset 0 0 0 1px var(--accent);
}
input[type="text"], input[type="tel"], input[type="number"], input[type="date"], input[type="url"], input[type="email"], input[type="file"], select, textarea {
  display: block;
  width: 100%;
  max-width: 100%;
  margin-top: 0.35rem;
  padding: 0.7rem 0.75rem;
  font: inherit;
  font-size: 1rem;
  color: inherit;
  background: white;
  border: 1px solid var(--line);
  border-radius: 10px;
}
button, a.button {
  display: block;
  width: 100%;
  margin-top: 0.55rem;
  padding: 0.85rem 1.2rem;
  border-radius: 999px;
  font: inherit;
  text-align: center;
  text-decoration: none;
  cursor: pointer;
}
button {
  border: 0;
  background: var(--accent);
  color: var(--accent-ink);
}
button.secondary, a.button {
  background: transparent;
  color: var(--ink);
  border: 1px solid var(--line);
}
button[disabled] { opacity: 0.45; cursor: not-allowed; }
.month-nav { display: flex; flex-wrap: wrap; gap: 0.5rem; margin: 0.4rem 0 0.8rem; }
.nav {
  display: inline-block;
  padding: 0.45rem 0.8rem;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--card);
  color: var(--ink);
  text-decoration: none;
}
.nav.off { color: var(--muted); }
.legend { display: flex; flex-wrap: wrap; gap: 0.75rem 1rem; list-style: none; padding: 0; margin: 0 0 0.8rem; }
.legend li { display: flex; align-items: center; gap: 0.4rem; }
.swatch { width: 0.9rem; height: 0.9rem; border-radius: 0.25rem; border: 1px solid var(--line); }
.swatch.open { background: white; }
.swatch.pending { background: #d7e4f3; }
.swatch.partial { background: #f3d7a1; }
.swatch.taken { background: var(--warn); }
.months { display: grid; gap: 1rem; }
table.month {
  width: 100%;
  max-width: 100%;
  table-layout: fixed;
  border-collapse: separate;
  border-spacing: 0.18rem;
  background: var(--card);
  border: 1px solid var(--line);
  border-radius: 16px;
  padding: 0.4rem;
}
table.month caption { text-align: left; font-weight: 700; padding: 0.2rem 0.35rem 0.55rem; }
table.month th { font-size: 0.68rem; font-weight: 650; color: var(--muted); padding-bottom: 0.2rem; }
table.month td {
  height: auto;
  min-height: 3.05rem;
  border-radius: 8px;
  padding: 0.18rem 0.04rem 0.22rem;
  text-align: center;
  vertical-align: top;
  background: white;
}
table.month .num { display: block; font-size: 0.92rem; font-variant-numeric: tabular-nums; font-weight: 650; }
table.month .when {
  display: block;
  margin-top: 0.08rem;
  font-size: 0.55rem;
  line-height: 1.15;
  font-weight: 650;
  overflow-wrap: anywhere;
}
table.month .tag { display: block; font-size: 0.58rem; letter-spacing: 0.01em; }
@media (min-width: 48rem) {
  table.month { border-spacing: 0.28rem; padding: 0.55rem; }
  table.month th { font-size: 0.78rem; }
  table.month td { min-height: 4rem; border-radius: 10px; padding: 0.28rem 0.1rem 0.32rem; }
  table.month .num { font-size: 1rem; }
  table.month .when { font-size: 0.66rem; }
  table.month .tag { font-size: 0.7rem; }
}
@media (min-width: 64rem) {
  table.month td { min-height: 4.6rem; }
  table.month .when { font-size: 0.72rem; }
}
table.month td.pad { background: transparent; }
table.month td.plain { background: #f7f4ee; color: var(--muted); }
table.month td.open { background: white; }
table.month td.past { background: #f7f4ee; color: #9a9286; }
table.month td.pending { background: #d7e4f3; }
table.month td.partial { background: #f3d7a1; }
table.month td.taken { background: var(--warn); color: white; }
table.month td.today { box-shadow: inset 0 0 0 2px var(--ink); }
table.month td.selected { box-shadow: inset 0 0 0 3px var(--accent); }
table.month a.daylink {
  display: block;
  min-height: 3rem;
  color: inherit;
  text-decoration: none;
  border-radius: 10px;
}
.taken-list { list-style: none; padding: 0; margin: 0; display: grid; gap: 0.45rem; }
.taken-list li {
  background: var(--card);
  border: 1px solid var(--line);
  border-left: 4px solid var(--warn);
  border-radius: 12px;
  padding: 0.75rem 0.9rem;
  min-width: 0;
  overflow-wrap: anywhere;
}
.schedule h3 { margin: 1rem 0 0.45rem; font-size: 1.05rem; }
"#;

const SCRIPT: &str = r#"
const form = document.querySelector("form");
const heldNode = document.getElementById("held-times");
let held = [];
let heldOk = false;
try {
  held = JSON.parse(heldNode ? heldNode.textContent : "[]");
  heldOk = Array.isArray(held);
} catch (_) {}
const fleetNode = document.getElementById("fleet");
let fleet = [];
try {
  fleet = JSON.parse(fleetNode ? fleetNode.textContent : "[]");
} catch (_) {}
if (!Array.isArray(fleet)) fleet = [];
const bookingNow = String(form && form.dataset.now || "").slice(0, 16);
const scheduleReady = Boolean(form && form.dataset.schedule === "yes" && heldOk);
const price = document.querySelector("[data-price]");
const detail = document.querySelector("[data-detail]");
const end = document.querySelector("[data-end]");
const warning = document.querySelector("[data-warning]");
let ticket = 0;
function syncDays() {
  const plan = new FormData(form).get("plan");
  const wrap = document.querySelector("[data-days]");
  const input = wrap.querySelector("input");
  const twelve = plan === "twelve_hour";
  wrap.hidden = twelve;
  if (twelve) input.value = "1";
}
function syncStart() {
  const date = form.querySelector("[name=start_date]");
  const hour = form.querySelector("[name=start_hour]");
  const hidden = form.querySelector("[data-start]");
  if (!hidden) return;
  const dateValue = date ? date.value : "";
  const hourValue = hour ? hour.value : "";
  if (dateValue && hourValue !== "") {
    hidden.value = dateValue + "T" + String(hourValue).padStart(2, "0") + ":00";
  } else {
    hidden.value = "";
  }
}
function facebookOk(value) {
  const text = String(value || "").trim();
  if (!text || text.length > 300 || /\s/.test(text)) return false;
  let href = text;
  if (!/^https?:\/\//i.test(href)) {
    if (/^(www\.)?(m\.)?(facebook\.com|fb\.com)\//i.test(href)) href = "https://" + href;
    else return false;
  }
  let url;
  try { url = new URL(href); } catch (_) { return false; }
  const host = url.hostname.replace(/^www\./i, "").toLowerCase();
  if (!["facebook.com", "m.facebook.com", "fb.com", "m.fb.com"].includes(host)) return false;
  const path = url.pathname.replace(/^\/+|\/+$/g, "");
  if (!path || path.includes("..") || /^login$/i.test(path) || /^home\.php$/i.test(path)) return false;
  if (/^profile\.php$/i.test(path)) return /^\d{1,30}$/.test(url.searchParams.get("id") || "");
  return true;
}
function stepProblem(number) {
  const data = new FormData(form);
  const status = document.querySelector("[data-auth-status]");
  const signedIn = Boolean(status && status.dataset.email);
  if (number === 1 && !signedIn) return "Sign in with Google before you continue.";
  if (number === 2) {
    const kind = data.get("car_type");
    const car = data.get("car_id");
    if (!kind) return "Choose a type of car.";
    if (!car || !fleet.some((item) => item.id === car && item.kind === kind)) return "Choose a car.";
    if (data.get("plan") === "daily") {
      const days = Number(data.get("days"));
      if (!Number.isInteger(days) || days < 1 || days > 366) return "Enter how many days.";
    }
  }
  if (number === 3) {
    syncStart();
    const date = (form.querySelector("[name=start_date]") || {}).value || "";
    if (!date) return "Choose a date and a whole hour.";
    const hours = openHours();
    if (!hours.length) return scheduleReady ? "No open hour that day." : "Times could not be loaded.";
    const hour = Number((form.querySelector("[name=start_hour]") || {}).value);
    if (!hours.includes(hour)) return "Choose an open hour.";
  }
  if (number === 4) {
    const name = String(data.get("customer_name") || "").trim();
    const digits = String(data.get("mobile") || "").replace(/\D/g, "");
    if (!name || digits.length < 10 || digits.length > 13) return "Enter your name and mobile number.";
  }
  if (number === 5) {
    if (!signedIn) return "Sign in with Google before you continue.";
    if (form.dataset.canBook !== "yes") return "Booking is closed right now.";
    if (!facebookOk(data.get("facebook_url"))) return "Enter a Facebook profile link.";
    const file = form.querySelector("[name=id_file]");
    if (!file || !file.files || file.files.length === 0) return "Choose a photo or PDF of the ID.";
  }
  return "";
}
function gateStep() {
  const field = form.querySelector("[data-step-field]");
  const step = Number(field && field.value) || 1;
  const problem = stepProblem(step);
  const panel = form.querySelector('[data-step="' + step + '"]');
  if (!panel) return;
  panel.querySelectorAll("[data-next], [data-confirm]").forEach((button) => {
    button.disabled = Boolean(problem);
  });
}
window.gateStep = gateStep;
function paintStep(next, scroll) {
  const panels = [...form.querySelectorAll("[data-step]")];
  const label = form.querySelector("[data-step-label]");
  const field = form.querySelector("[data-step-field]");
  const titles = ["Sign in", "Trip", "When", "About you", "ID"];
  const step = Math.min(5, Math.max(1, next));
  if (field) field.value = String(step);
  panels.forEach((panel) => {
    panel.hidden = Number(panel.dataset.step) !== step;
  });
  if (label) label.textContent = "Step " + step + " of 5 · " + titles[step - 1];
  gateStep();
  if (scroll) {
    const heading = document.getElementById("book-heading");
    if (heading) heading.scrollIntoView({ block: "start" });
  }
}
function complain(message) {
  const warn = form.querySelector("[data-step-warn]");
  if (!warn) return;
  warn.hidden = !message;
  warn.textContent = message || "";
}
async function refresh() {
  syncStart();
  const mine = ++ticket;
  const data = new FormData(form);
  const params = new URLSearchParams();
  for (const key of ["zone", "plan", "days", "start_at"]) {
    params.set(key, data.get(key) || "");
  }
  try {
    const response = await fetch("/quote?" + params.toString());
    if (!response.ok || mine !== ticket) return;
    const body = await response.json();
    if (mine !== ticket) return;
    if (!body.ok) {
      price.textContent = "—";
      detail.textContent = "";
      end.textContent = "";
      warning.textContent = body.error || "";
      return;
    }
    price.textContent = body.label || "";
    detail.textContent = body.detail || "";
    end.textContent = body.end_label || "";
    warning.textContent = body.warning || "";
  } catch (_) {}
}
function pad(number) {
  return String(number).padStart(2, "0");
}
function stamp(date, hour) {
  return date + "T" + pad(hour) + ":00";
}
function addHours(value, hours) {
  const [date, time] = value.split("T");
  const [year, month, day] = date.split("-").map(Number);
  const [hour, minute] = time.split(":").map(Number);
  const utc = Date.UTC(year, month - 1, day, hour, minute) + hours * 3600000;
  const shifted = new Date(utc);
  return shifted.getUTCFullYear() + "-" + pad(shifted.getUTCMonth() + 1) + "-" + pad(shifted.getUTCDate()) + "T" + pad(shifted.getUTCHours()) + ":" + pad(shifted.getUTCMinutes());
}
function spanHours() {
  const data = new FormData(form);
  if (data.get("plan") === "twelve_hour") return 12;
  if (data.get("plan") !== "daily") return 0;
  const days = Number(data.get("days"));
  if (!Number.isInteger(days) || days < 1 || days > 366) return 0;
  return days * 24;
}
function openHours() {
  if (!scheduleReady) return [];
  const date = (form.querySelector("[name=start_date]") || {}).value || "";
  if (!/^\d{4}-\d{2}-\d{2}$/.test(date)) return [];
  const span = spanHours();
  if (!span) return [];
  const car = new FormData(form).get("car_id") || "";
  const hours = [];
  for (let hour = 0; hour < 24; hour++) {
    const start = stamp(date, hour);
    if (bookingNow && start < bookingNow) continue;
    const end = addHours(start, span);
    const taken = held.some((block) => {
      if (block.car !== car) return false;
      if (block.open && start >= block.start) return true;
      return block.start < addHours(end, 3) && start < block.end;
    });
    if (!taken) hours.push(hour);
  }
  return hours;
}
function hourLabel(hour) {
  const suffix = hour < 12 ? "AM" : "PM";
  const shown = hour % 12 === 0 ? 12 : hour % 12;
  return shown + " " + suffix;
}
function paintHours() {
  const select = form.querySelector("[name=start_hour]");
  const dateInput = form.querySelector("[name=start_date]");
  if (!select || !dateInput) return;
  const previous = select.value;
  const date = dateInput.value;
  const hours = date ? openHours() : [];
  select.replaceChildren();
  const empty = document.createElement("option");
  empty.value = "";
  if (!date) empty.textContent = "Choose a time";
  else if (!scheduleReady) empty.textContent = "Times could not be loaded";
  else if (!hours.length) empty.textContent = "No open hour that day";
  else empty.textContent = "Choose a time";
  select.appendChild(empty);
  hours.forEach((hour) => {
    const option = document.createElement("option");
    option.value = String(hour);
    option.textContent = hourLabel(hour);
    select.appendChild(option);
  });
  select.value = hours.map(String).includes(previous) ? previous : "";
  syncStart();
  gateStep();
}
function typePhrase(kind) {
  if (kind === "mpv") return "MPV";
  if (kind === "suv") return "SUV";
  if (kind === "pickup") return "pickup";
  if (kind === "sedan") return "sedan";
  return "car";
}
function paintCars() {
  const type = form.querySelector("[name=car_type]");
  const select = form.querySelector("[name=car_id]");
  if (!type || !select) return;
  const previous = select.value;
  const kind = type.value;
  const matches = fleet.filter((car) => car.kind === kind);
  select.replaceChildren();
  const empty = document.createElement("option");
  empty.value = "";
  if (!kind) empty.textContent = "Choose a type first";
  else if (!matches.length) empty.textContent = "No " + typePhrase(kind) + " is available";
  else empty.textContent = "Choose a car";
  select.appendChild(empty);
  matches.forEach((car) => {
    const option = document.createElement("option");
    option.value = car.id;
    option.textContent = car.label;
    select.appendChild(option);
  });
  select.disabled = !kind || matches.length === 0;
  select.value = matches.some((car) => car.id === previous) ? previous : "";
}
function watchesHours(event) {
  const name = event.target && event.target.name;
  return name === "start_date" || name === "days" || name === "plan" || name === "car_id" || name === "car_type";
}
form.addEventListener("change", (event) => {
  syncDays();
  const name = event.target && event.target.name;
  if (name === "car_type") paintCars();
  if (watchesHours(event)) paintHours();
  else gateStep();
  refresh();
});
form.addEventListener("input", (event) => {
  syncDays();
  const name = event.target && event.target.name;
  if (name === "car_type") paintCars();
  if (watchesHours(event)) paintHours();
  else gateStep();
  refresh();
});
form.addEventListener("click", (event) => {
  const next = event.target.closest("[data-next]");
  const back = event.target.closest("[data-back]");
  if (!next && !back) return;
  const field = form.querySelector("[data-step-field]");
  const step = Number(field && field.value) || 1;
  if (back) {
    complain("");
    paintStep(step - 1, true);
    return;
  }
  const problem = stepProblem(step);
  if (problem) {
    complain(problem);
    return;
  }
  complain("");
  paintStep(step + 1, true);
});
const errorDialog = document.querySelector("[data-error-dialog]");
function showError(message) {
  if (!errorDialog) return;
  const text = errorDialog.querySelector("[data-error-text]");
  if (text) text.textContent = message;
  if (!errorDialog.open) errorDialog.showModal();
}
const closeError = errorDialog && errorDialog.querySelector("[data-error-close]");
if (closeError) closeError.addEventListener("click", () => errorDialog.close());
if (errorDialog && errorDialog.dataset.message) showError(errorDialog.dataset.message);
form.addEventListener("submit", async (event) => {
  if (event.submitter && event.submitter.getAttribute("formmethod") === "get") return;
  event.preventDefault();
  syncStart();
  for (const number of [1, 2, 3, 4, 5]) {
    const problem = stepProblem(number);
    if (problem) {
      paintStep(number, true);
      complain(problem);
      return;
    }
  }
  const button = event.submitter;
  if (button) button.disabled = true;
  try {
    const response = await fetch("/book", {
      method: "POST",
      body: new FormData(form),
      headers: { accept: "application/json" },
    });
    const body = await response.json();
    if (body.ok && body.location) {
      location.assign(body.location);
      return;
    }
    if (body.step) paintStep(Number(body.step), true);
    showError(body.error || "That booking could not be completed.");
  } catch (_) {
    showError("The booking could not be sent. Try again.");
  }
  gateStep();
});
syncDays();
paintCars();
paintHours();
paintStep(Number((form.querySelector("[data-step-field]") || {}).value) || 1, false);
refresh();
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn page(name: &str, plate: &str) -> HomePage {
        HomePage {
            cars: vec![Car {
                id: "car-1".to_string(),
                name: name.to_string(),
                plate: plate.to_string(),
                available: true,
                notes: String::new(),
                kind: "sedan".to_string(),
                color: "White".to_string(),
            }],
            form: HomeForm {
                car_id: "car-1".to_string(),
                car_type: "sedan".to_string(),
                zone: "metro_manila".to_string(),
                plan: "twelve_hour".to_string(),
                days: "1".to_string(),
                start_local: String::new(),
                name: String::new(),
                mobile: String::new(),
                facebook_url: String::new(),
                id_type: "drivers_license".to_string(),
            },
            can_book: true,
            note: None,
            price_label: "₱1,500".to_string(),
            detail: "12 hours · Metro Manila".to_string(),
            end_label: String::new(),
            warning: None,
            blocks: Vec::new(),
            schedule_ready: true,
            schedule_note: None,
            month: NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
            today: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
            now: car_booking::time::manila_at(2026, 11, 29, 0, 0),
            signed_in: None,
            auth_ready: false,
            firebase_project: String::new(),
            firebase_api_key: String::new(),
            firebase_domain: String::new(),
            show_admin: false,
            site_title: "Just Drive Booking Service".to_string(),
            selected_day: None,
            day_people: Vec::new(),
            step: 1,
            form_error: None,
        }
    }

    #[test]
    fn admin_sign_in_reloads_so_the_admin_view_appears() {
        let mut view = page("Vios", "NAZ 1234");
        view.auth_ready = true;
        view.firebase_api_key = "AIzaSyExampleKey123456".to_string();
        view.firebase_project = "carbooking-2d951".to_string();
        view.firebase_domain = "carbooking-2d951.firebaseapp.com".to_string();
        view.show_admin = true;
        view.signed_in = Some("iamerosniko@gmail.com".to_string());
        let html = render_home(&view);
        assert!(html.contains(r#"data-admin="yes""#));
        assert!(html.contains(r#"<nav class="menu" aria-label="Admin">"#));
        assert!(html.contains(r#"href="/" aria-current="page">Bookings</a>"#));
        assert!(html.contains(r#"href="/admin">Requests</a>"#));
        assert!(html.contains(r#"href="/admin/booked">Booked</a>"#));
        assert!(html.contains(r#"href="/admin/cars">Cars</a>"#));
        assert!(html.contains(r#"class="menu-who">iamerosniko@gmail.com</p>"#));
        assert!(html.contains("searchParams.set(\"step\", \"2\")"));
        assert!(html.contains("location.assign"));
    }

    #[test]
    fn signed_in_address_is_shown_once() {
        let mut view = page("Vios", "NAZ 1234");
        view.signed_in = Some("iamerosniko@gmail.com".to_string());
        let html = render_home(&view);
        assert!(html.contains("Signed in as iamerosniko@gmail.com"));
        assert!(!html.contains("name=\"email\""));
        assert!(!html.contains(">Email<"));
        assert!(html.contains("data-sign-out"));
        assert!(html.contains("data-sign-in hidden"));
        assert!(html.contains("Step 1 of 5 · Sign in"));
        assert!(html.contains("data-next=\"1\">"));
        assert!(!html.contains("data-next=\"1\" disabled"));
    }

    #[test]
    fn booking_error_stays_on_the_form() {
        let mut view = page("Vios", "NAZ 1234");
        view.step = 2;
        view.form_error = Some("The car is already taken for that time.".to_string());
        view.form.name = "Ana Reyes".to_string();
        view.form.start_local = "2026-12-05T18:00".to_string();
        let html = render_home(&view);
        assert!(html.contains("data-error-dialog"));
        assert!(html.contains("The car is already taken for that time."));
        assert!(html.contains("showModal"));
        assert!(html.contains("Ana Reyes"));
        assert!(html.contains("value=\"18\" selected>6 PM"));
        assert!(!html.contains("Try another time"));
    }

    #[test]
    fn booking_form_steps_through_whole_hours() {
        let mut view = page("Vios", "NAZ 1234");
        view.step = 3;
        view.form.start_local = "2026-11-29T18:00".to_string();
        let html = render_home(&view);
        assert!(html.contains("Step 3 of 5 · When"));
        assert!(html.contains("type=\"date\""));
        assert!(html.contains("value=\"18\" selected>6 PM"));
        assert!(html.contains("12 AM"));
        assert!(html.contains("11 PM"));
        assert!(html.contains("value=\"2026-11-29\""));
        assert!(html.contains("data-step=\"1\" hidden"));
        assert!(!html.contains("start_minute"));
        assert!(!html.contains("datetime-local"));
        assert!(html.contains("data-next=\"3\">"));
        assert!(!html.contains("data-next=\"3\" disabled"));
        assert!(html.contains("function gateStep()"));
    }

    #[test]
    fn public_card_hides_the_plate_and_escapes_the_name() {
        let html = render_home(&page("<script>alert(1)</script>", "NAZ 1234"));
        assert!(html.contains("Just Drive Booking Service"));
        assert!(html.contains("<title>Just Drive Booking Service</title>"));
        assert!(html.contains("₱1,500"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!html.contains("<script>alert"));
        assert!(!html.contains("NAZ 1234"));
        assert!(html.contains(
            r#"href="https://www.facebook.com/justdrivecarrentalservicesqc" target="_blank" rel="noopener noreferrer">See us on Facebook</a>"#
        ));
    }

    #[test]
    fn booked_window_is_shown_without_a_customer() {
        let mut view = page("Vios", "NAZ 1234");
        view.blocks.push(PublicBlock {
            car_id: "car-1".to_string(),
            car_name: "Vios".to_string(),
            start: car_booking::time::manila_at(2026, 11, 29, 18, 0),
            end: car_booking::time::manila_at(2026, 11, 30, 6, 0),
            pending: false,
            open_ended: false,
        });
        let html = render_home(&view);
        assert!(html.contains("Partly"));
        assert!(html.contains("from 6\u{00a0}PM"));
        assert!(html.contains("until 9\u{00a0}AM"));
        assert!(html.contains("table.month td.partial"));
        assert!(html.contains("Nov 29"));
        assert!(html.contains("Nov 30"));
        assert!(html.contains("Blocked times"));
        assert!(html.contains("Driver's license"));
        assert!(html.contains("facebook_url"));
        assert!(html.contains("data-next=\"1\" disabled"));
        assert!(html.contains("data-next=\"3\" disabled"));
        assert!(html.contains("data-next=\"4\" disabled"));
        assert!(html.contains("data-confirm disabled"));
        assert!(html.contains("Sign-in is not set up yet"));
        assert!(!html.contains("0917"));
        assert!(!html.contains("Secret"));
        assert!(!html.contains("Who is booked"));
        assert!(!html.contains("<a class=\"daylink\""));
    }

    #[test]
    fn a_customer_picks_a_type_then_a_car_of_that_type() {
        let mut view = page("Vios", "NAZ 1234");
        view.step = 2;
        view.cars.push(Car {
            id: "car-2".to_string(),
            name: "Fortuner".to_string(),
            plate: "ABC 999".to_string(),
            available: true,
            notes: String::new(),
            kind: "suv".to_string(),
            color: "Black".to_string(),
        });
        let html = render_home(&view);
        assert!(html.contains(r#"<select name="car_type">"#));
        assert!(html.contains(r#"<option value="sedan" selected>Sedan</option>"#));
        assert!(html.contains(r#"<option value="car-1" selected>Vios · White</option>"#));
        assert!(!html.contains(r#"value="car-2""#));
        assert!(!html.contains("ABC 999"));
        assert!(!html.contains("NAZ 1234"));
        assert!(html.contains(r#""kind":"suv""#));
        assert!(html.contains(r#"data-next="2">"#));
        assert!(!html.contains(r#"name="car_id" disabled"#));
        view.form.car_type.clear();
        view.form.car_id.clear();
        let empty = render_home(&view);
        assert!(empty.contains("Choose a type first"));
        assert!(empty.contains(r#"name="car_id" disabled"#));
        assert!(empty.contains(r#"data-next="2" disabled"#));
    }

    #[test]
    fn admin_can_maintain_the_cars() {
        let page = FleetPage {
            email: "owner@example.com".to_string(),
            cars: vec![
                Car {
                    id: "car-1".to_string(),
                    name: "Vios".to_string(),
                    plate: "NAZ 1234".to_string(),
                    available: true,
                    notes: String::new(),
                    kind: "sedan".to_string(),
                    color: "White".to_string(),
                },
                Car {
                    id: "car-2".to_string(),
                    name: "Fortuner".to_string(),
                    plate: "ABC 999".to_string(),
                    available: false,
                    notes: String::new(),
                    kind: "suv".to_string(),
                    color: "Black".to_string(),
                },
            ],
            note: None,
            site_title: "Just Drive Booking Service".to_string(),
            editable: true,
        };
        let html = render_fleet(&page);
        assert_eq!(html.matches("<form").count(), 1);
        assert!(html.contains("Add a car"));
        assert!(html.contains(r#"data-delete formnovalidate hidden"#));
        assert!(html.contains("Offered for booking"));
        assert!(html.contains(r#"data-name="Vios""#));
        assert!(html.contains(r#"data-color="White""#));
        assert!(html.contains(r#"data-kind="sedan""#));
        assert!(html.contains("<h2>Sedan</h2>"));
        assert!(html.contains("<h2>MPV</h2>"));
        assert!(html.contains("<h2>SUV</h2>"));
        assert!(html.contains("<h2>Pickup</h2>"));
        assert!(html.contains("None yet."));
        assert!(html.contains("Hidden"));
        assert!(html.contains(r#"data-offered="no""#));
        assert!(!html.contains("ABC 999"));
        assert!(!html.contains(r#"<option value="sedan" selected>"#));
        assert!(!html.contains("NAZ 1234"));
        assert!(html.contains(r#"href="/admin/cars" aria-current="page">Cars</a>"#));
        assert!(html.contains(r#"href="/admin">Requests</a>"#));
        assert!(html.contains(r#"href="/admin/booked">Booked</a>"#));
        assert!(html.contains(r#"href="/">Bookings</a>"#));
        assert!(html.contains("owner@example.com"));
        assert!(!html.contains("Signed in as"));
        let mut closed = page;
        closed.editable = false;
        closed.email.clear();
        closed.note = Some("Sign in with Google on the booking page before opening this page.".to_string());
        let closed_html = render_fleet(&closed);
        assert!(!closed_html.contains("Add a car"));
        assert!(!closed_html.contains("Requests"));
        assert!(closed_html.contains("Sign in with Google"));
    }

    #[test]
    fn admin_can_monitor_booked_trips() {
        let page = BookedPage {
            email: "owner@example.com".to_string(),
            rows: vec![
                BookedRow {
                    id: "bk-out".to_string(),
                    car: "Stargazer · White".to_string(),
                    customer: "Ana Reyes".to_string(),
                    mobile: "09171234567".to_string(),
                    email: "ana@example.com".to_string(),
                    facebook_url: "https://www.facebook.com/ana.reyes".to_string(),
                    id_label: "Driver's license".to_string(),
                    id_href: Some("/admin/id/bk-out.pdf".to_string()),
                    when: "2026-11-29 10:00 to 2026-12-01 10:00".to_string(),
                    price: "₱5,000".to_string(),
                    status: "Out".to_string(),
                    status_class: "out".to_string(),
                    action: "returned".to_string(),
                    action_label: "Car returned".to_string(),
                    action_ready: true,
                    extra: String::new(),
                },
                BookedRow {
                    id: "bk-back".to_string(),
                    car: "Removed car".to_string(),
                    customer: "Ben Cruz".to_string(),
                    mobile: "09170000000".to_string(),
                    email: "ben@example.com".to_string(),
                    facebook_url: String::new(),
                    id_label: "Passport".to_string(),
                    id_href: None,
                    when: "2026-11-20 08:00 to 2026-11-21 08:00".to_string(),
                    price: "₱2,500".to_string(),
                    status: "Returned".to_string(),
                    status_class: "returned".to_string(),
                    action: String::new(),
                    action_label: String::new(),
                    action_ready: true,
                    extra: "Back at 2026-11-21 08:00".to_string(),
                },
            ],
            note: None,
            site_title: "Just Drive Booking Service".to_string(),
            earnings: Some(Earnings {
                total: "₱7,500".to_string(),
                collected: "₱2,500".to_string(),
                coming: "₱5,000".to_string(),
            }),
        };
        let html = render_booked(&page);
        assert!(html.contains(r#"href="/admin/booked" aria-current="page">Booked</a>"#));
        assert!(html.contains("aria-label=\"Earnings\""));
        assert!(html.contains(">₱7,500</strong>"));
        assert!(html.contains("₱2,500 collected · ₱5,000 still to come"));
        assert!(html.contains("Ana Reyes"));
        assert!(html.contains("Stargazer · White"));
        assert!(html.contains("class=\"badge out\">Out</p>"));
        assert!(html.contains("class=\"badge returned\">Returned</p>"));
        assert!(html.contains("View ID"));
        assert!(html.contains("Facebook profile"));
        assert!(html.contains("Removed car"));
        assert!(html.contains("Back at 2026-11-21 08:00"));
        assert!(html.contains(r#"name="step" value="returned">Car returned</button>"#));
        assert!(!html.contains(">Approve<"));
        assert!(!html.contains("They left"));
        let waiting = render_booked(&BookedPage {
            email: "owner@example.com".to_string(),
            rows: vec![BookedRow {
                id: "bk-soon".to_string(),
                car: "Stargazer · White".to_string(),
                customer: "Cara Diaz".to_string(),
                mobile: "09170000000".to_string(),
                email: "cara@example.com".to_string(),
                facebook_url: String::new(),
                id_label: "Passport".to_string(),
                id_href: None,
                when: "2026-12-01 10:00 to 2026-12-02 10:00".to_string(),
                price: "₱2,500".to_string(),
                status: "Booked".to_string(),
                status_class: "booked".to_string(),
                action: "out".to_string(),
                action_label: "They left".to_string(),
                action_ready: false,
                extra: "They can leave at 2026-12-01 10:00.".to_string(),
            }],
            note: None,
            site_title: "Just Drive Booking Service".to_string(),
            earnings: Some(Earnings {
                total: "₱2,500".to_string(),
                collected: "₱0".to_string(),
                coming: "₱2,500".to_string(),
            }),
        });
        assert!(waiting.contains(r#"value="out" disabled>They left</button>"#));
        assert!(waiting.contains("They can leave at 2026-12-01 10:00."));
        assert!(html.find("Ana Reyes").unwrap() < html.find("Ben Cruz").unwrap());
        let empty = render_booked(&BookedPage {
            email: "owner@example.com".to_string(),
            rows: Vec::new(),
            note: None,
            site_title: "Just Drive Booking Service".to_string(),
            earnings: Some(Earnings {
                total: "₱0".to_string(),
                collected: "₱0".to_string(),
                coming: "₱0".to_string(),
            }),
        });
        assert!(empty.contains("No bookings yet."));
        assert!(empty.contains(">₱0</strong>"));
        let closed = render_booked(&BookedPage {
            email: String::new(),
            rows: Vec::new(),
            note: Some(
                "Sign in with Google on the booking page before opening this page.".to_string(),
            ),
            site_title: "Just Drive Booking Service".to_string(),
            earnings: None,
        });
        assert!(closed.contains("Sign in with Google"));
        assert!(!closed.contains("No bookings yet."));
        assert!(!closed.contains("Earnings"));
        assert!(!closed.contains("aria-current=\"page\">Booked"));
    }

    #[test]
    fn admin_can_open_a_day_and_see_who_booked_it() {
        let mut view = page("Vios", "NAZ 1234");
        view.show_admin = true;
        view.selected_day = Some(NaiveDate::from_ymd_opt(2026, 11, 29).unwrap());
        view.day_people.push(DayGuest {
            id: "bk-20261129-002".to_string(),
            car_name: "Vios".to_string(),
            customer_name: "Ana Reyes".to_string(),
            mobile: "09171234567".to_string(),
            email: "ana@example.com".to_string(),
            facebook_url: "https://www.facebook.com/ana.reyes".to_string(),
            status_label: "Waiting for a check",
            pending: true,
            can_approve: true,
            overlaps: false,
            start: car_booking::time::manila_at(2026, 11, 29, 22, 0),
            end: car_booking::time::manila_at(2026, 11, 30, 10, 0),
        });
        let html = render_home(&view);
        assert!(html.contains("Ana Reyes"));
        assert!(html.contains("09171234567"));
        assert!(html.contains("ana@example.com"));
        assert!(html.contains("Sunday, November 29"));
        assert!(html.contains("daylink"));
        assert!(html.contains("day=2026-11-29"));
        assert!(html.contains("aria-current=\"date\""));
        assert!(html.contains("Approve"));
        assert!(html.contains("name=\"reason\""));
        assert!(html.contains("data-cancel disabled"));
        assert!(html.contains(">Cancel</button>"));
        assert!(html.contains("value=\"bk-20261129-002\""));
        assert!(!html.contains("NAZ 1234"));
    }

    #[test]
    fn overlapping_request_cannot_be_approved() {
        let mut view = page("Vios", "NAZ 1234");
        view.show_admin = true;
        view.selected_day = Some(NaiveDate::from_ymd_opt(2026, 11, 29).unwrap());
        view.day_people.push(DayGuest {
            id: "bk-other".to_string(),
            car_name: "Vios".to_string(),
            customer_name: "Ben Cruz".to_string(),
            mobile: "09170000000".to_string(),
            email: "ben@example.com".to_string(),
            facebook_url: String::new(),
            status_label: "Overlaps a booked time",
            pending: false,
            can_approve: false,
            overlaps: true,
            start: car_booking::time::manila_at(2026, 11, 29, 18, 0),
            end: car_booking::time::manila_at(2026, 11, 30, 6, 0),
        });
        let html = render_home(&view);
        assert!(html.contains("Ben Cruz"));
        assert!(html.contains("cannot be accepted"));
        assert!(!html.contains(">Approve<"));
    }

    #[test]
    fn pending_request_is_not_labeled_booked() {
        let mut view = page("Vios", "NAZ 1234");
        view.blocks.push(PublicBlock {
            car_id: "car-1".to_string(),
            car_name: "Vios".to_string(),
            start: car_booking::time::manila_at(2026, 11, 29, 22, 0),
            end: car_booking::time::manila_at(2026, 12, 1, 22, 0),
            pending: true,
            open_ended: false,
        });
        let html = render_home(&view);
        assert!(html.contains("29 Pending"));
        assert!(html.contains("30 Pending"));
        assert!(html.contains("1 Pending"));
        assert!(html.contains("from 10\u{00a0}PM"));
        assert!(html.contains("All day"));
        assert!(html.contains("until 1\u{00a0}AM"));
        assert!(html.contains("2 Pending"));
        assert!(!html.contains("30 Booked"));
        assert!(!html.contains("29 Partly"));
    }

    #[test]
    fn a_held_window_removes_that_start_from_the_hours() {
        let mut view = page("Car", "");
        view.step = 3;
        view.form.start_local = "2026-12-01T10:00".to_string();
        view.now = car_booking::time::manila_at(2026, 11, 29, 5, 0);
        view.blocks.push(PublicBlock {
            car_id: "car-1".to_string(),
            car_name: "Car".to_string(),
            start: car_booking::time::manila_at(2026, 11, 29, 22, 0),
            end: car_booking::time::manila_at(2026, 12, 1, 22, 0),
            pending: false,
            open_ended: false,
        });
        let html = render_home(&view);
        assert!(html.contains("value=\"2026-12-01\""));
        assert!(!html.contains("value=\"10\">10 AM"));
        assert!(!html.contains("value=\"22\">10 PM"));
        assert!(html.contains("No open hour that day"));
        assert!(html.contains("data-next=\"3\" disabled"));
        assert!(html.contains("2026-11-29T22:00"));
        assert!(html.contains("2026-12-02T01:00"));
        assert!(!html.contains("2026-12-01T22:00"));
    }
}
