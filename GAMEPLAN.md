# Car booking app

A small public website for booking one rental car. More cars can be added later by adding a row in Google Sheets. The site runs on Render. The program is Rust. Google Sheets is the only database.

This folder is separate from Meralco Tracker. Nothing here is built yet. This document is the spec and the order we will build in.

## What the customer can do

1. Open the site and see the car that is available.
2. Choose where the car will be used: Metro Manila, or outside Metro Manila (province).
3. Choose a 12-hour rental or a daily rental. A daily rental can be more than one day.
4. Choose the start date and time.
5. See the price before sending the booking.
6. Enter a name and a mobile number, then confirm.
7. Get a clear result: booked, or the car is already taken for that time.

The owner runs the shop from the spreadsheet: mark a booking as out or returned, type the actual return time if they were late, and add another car when there is one.

## Price

All amounts are Philippine pesos.

| Plan | Metro Manila | Outside Metro Manila |
| --- | ---: | ---: |
| 12 hours | 1,500 | 2,000 |
| Each day (24 hours) | 2,500 | 3,000 |
| Each hour past the agreed return | 150 | 150 |

Rules:

- A 12-hour booking is one block. It is not “per day”.
- A daily booking is 2,500 or 3,000 multiplied by the number of days. Two days in Metro Manila is 5,000.
- The customer picks one plan. A quote does not mix 12-hour and daily rates.
- The 150 is only for coming back later than the agreed time. It is the same in Metro Manila and in the province.
- Each started hour past the agreed return costs 150. One minute late is one hour. Three hours and ten minutes late is four hours, 600.
- Overtime is computed when the owner records the actual return. It is not part of the price shown at booking.

Examples:

- 12 hours, Metro Manila: 1,500. Agreed end is 12 hours after the start.
- 12 hours, province: 2,000.
- 1 day, Metro Manila: 2,500. Agreed end is 24 hours after the start.
- 3 days, province: 9,000.
- 1 day, Metro Manila, returned 2 hours 5 minutes late: 2,500 + (3 × 150) = 2,950.

## One car now, more later

The site does not hard-code the car. It lists every row on the Cars tab that is marked available. Today that tab has one row. Adding a car later is a new row. No new deploy is required for a new car.

A car can have only one booking at a time. A new request is refused when its start-to-end window overlaps a booking that is still reserved or out.

## Sheet layout

One spreadsheet. Two tabs. The first row of each tab is the header, spelled exactly like this.

**Cars**

| Column | Meaning |
| --- | --- |
| id | Short id, such as `car-1`. Never reused. |
| name | What the customer sees, such as the model. |
| plate | Plate number. Shown to the owner, not required on the public card. |
| available | `yes` or `no`. `no` hides the car from new bookings. |
| notes | Optional. |

**Bookings**

| Column | Meaning |
| --- | --- |
| id | Created by the site, such as `bk-20261129-001`. |
| car_id | Matches `Cars.id`. |
| customer_name | |
| mobile | |
| zone | `metro_manila` or `outside_metro` |
| plan | `twelve_hour` or `daily` |
| days | `1` for a 12-hour plan. `1` or more for a daily plan. |
| start_at | `YYYY-MM-DD HH:MM` in Philippine time. |
| end_at | Computed. 12 hours, or 24 hours times `days`. |
| quoted_php | Price at booking. Does not include overtime. |
| status | `reserved`, `out`, `returned`, or `cancelled`. |
| returned_at | Filled by the owner when the car is back. Blank until then. |
| overtime_hours | Whole started hours after `end_at`. Blank until return. |
| overtime_php | `overtime_hours` times 150. |
| total_php | `quoted_php` plus `overtime_php`. |
| created_at | When the site saved the row. |

A booking blocks the car while its status is `reserved` or `out`. `returned` and `cancelled` do not block the car.

## How a booking is saved

Render runs one instance. The Rust program keeps a lock around the save so two confirms cannot pass the check together.

1. Read Cars and Bookings.
2. Reject the request if the car is missing, marked `no`, or the dates are in the past.
3. Compute `end_at` and `quoted_php` from the zone, the plan, and the days.
4. Refuse the booking if any `reserved` or `out` row for that `car_id` overlaps `[start_at, end_at)`.
5. Append one Bookings row with status `reserved`.

Touching the back or sending the form twice must not create two rows. The second request sees the first row and is refused.

## Pages

- **Home.** The available car, the zone, the plan, the number of days, the start date and time, the name, the mobile number, and the price updating as those choices change.
- **Result.** Booked, with the agreed end and the quoted price, or a plain reason it was not booked.
- **No owner login in the first version.** The owner edits status, return time, and cars in Google Sheets.

## Stack

- Rust, Axum, server-rendered pages.
- Google Sheets API, with a service account. The sheet is shared with that account as an Editor.
- Render web service. The free instance sleeps when idle, so the first visit after a quiet period can take a little while. Bookings stay in the sheet.

Secrets live in Render’s environment settings, not in git:

- `SPREADSHEET_ID`
- `GOOGLE_SERVICE_ACCOUNT_JSON` (the whole key file as one value)
- `PORT` (Render sets this)

## Setup, once, before the first deploy

### Google Sheet

1. Create a spreadsheet named `Car booking`.
2. Rename the first tab to `Cars`. Add the Cars header row, then one car row with `available` set to `yes`.
3. Add a tab named `Bookings` and add the Bookings header row. Leave it otherwise empty.

### Google Cloud

1. Open [Google Cloud Console](https://console.cloud.google.com/) and create a project, for example `car-booking`.
2. Enable the **Google Sheets API** for that project.
3. Create a service account. Create a JSON key and download it. This file is the password. Do not commit it and do not send it in chat.
4. Copy the service account email (it ends in `.gserviceaccount.com`).
5. In the spreadsheet, click Share and add that email as **Editor**.

### This machine

1. Install Rust from [https://rustup.rs](https://rustup.rs) if `cargo` is not already available.
2. Keep this folder as the app. The key file stays outside git, or in a local file that git ignores.

### Render

1. Put the app in a git repository and push it to GitHub.
2. In Render, create a **Web Service** from that repository.
3. Environment: the Rust build Render offers, or a small Dockerfile that runs `cargo build --release`.
4. Start command: the release binary.
5. Add the three environment variables above. Paste the JSON key into `GOOGLE_SERVICE_ACCOUNT_JSON`.
6. Deploy. Open the service URL and make one test booking. The new row should appear on the Bookings tab.

A later update is a new deploy of the same service. The sheet and the service account stay as they are.

## Build order

We do these in order. Each one is done when the check at the end is true.

1. **Sheet and key.** The spreadsheet exists, the service account can read it, and one car row is present. Check: a tiny Rust program prints the car name.
2. **Price.** The site can show 1,500, 2,000, 2,500, and 3,000, and a multi-day total, with no sheet write yet. Check: the examples in this document match the program.
3. **Booking.** A confirm appends one row and a second confirm for the same window is refused. Check: two overlapping tries produce one Bookings row.
4. **Return and overtime.** The owner types `returned_at` in the sheet. The next read shows overtime hours, overtime pesos, and the total. Check: 2 hours 5 minutes late becomes 3 hours and 450 pesos.
5. **Render.** The same flow works on the public URL. Check: a booking made on the phone shows up in the sheet.

Adding a second car is a new Cars row after step 5. It is not a code change.
