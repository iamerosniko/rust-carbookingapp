use std::path::Path;
use std::sync::Mutex;

use chrono::{DateTime, FixedOffset};
use rusqlite::{Connection, params};

use crate::booking::{BookingRow, Car, NewBooking, Status, overtime_fill};
use crate::sheet::SheetSnapshot;
use crate::time::{format_when, format_when_seconds, parse_when};

pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|err| brief(&err.to_string()))?;
        }
        let conn = Connection::open(path).map_err(|err| brief(&err.to_string()))?;
        conn.execute_batch(
            "            CREATE TABLE IF NOT EXISTS cars (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                plate TEXT NOT NULL,
                available INTEGER NOT NULL,
                notes TEXT NOT NULL,
                kind TEXT NOT NULL DEFAULT '',
                color TEXT NOT NULL DEFAULT ''
            );
            CREATE TABLE IF NOT EXISTS bookings (
                row_number INTEGER PRIMARY KEY,
                id TEXT NOT NULL UNIQUE,
                car_id TEXT NOT NULL,
                customer_name TEXT NOT NULL,
                mobile TEXT NOT NULL,
                zone TEXT NOT NULL,
                plan TEXT NOT NULL,
                days INTEGER NOT NULL,
                start_at TEXT NOT NULL,
                end_at TEXT NOT NULL,
                quoted_php INTEGER NOT NULL,
                status TEXT NOT NULL,
                returned_at TEXT,
                overtime_hours INTEGER,
                overtime_php INTEGER,
                total_php INTEGER,
                created_at TEXT NOT NULL,
                email TEXT NOT NULL,
                facebook_url TEXT NOT NULL,
                id_type TEXT NOT NULL,
                id_file TEXT NOT NULL
            );",
        )
        .map_err(|err| brief(&err.to_string()))?;
        ensure_car_columns(&conn)?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.seed_first_car()?;
        Ok(store)
    }

    pub fn load(&self) -> Result<SheetSnapshot, String> {
        let conn = self.lock()?;
        let mut cars = read_cars(&conn)?;
        let mut bookings = read_bookings(&conn)?;
        for fill in bookings.iter().filter_map(overtime_fill) {
            conn.execute(
                "UPDATE bookings
                 SET overtime_hours = ?1, overtime_php = ?2, total_php = ?3
                 WHERE row_number = ?4",
                params![fill.hours, fill.php, fill.total, fill.row_number as i64],
            )
            .map_err(|err| brief(&err.to_string()))?;
        }
        for row in &mut bookings {
            if let Some(fill) = overtime_fill(row) {
                row.overtime_hours = Some(fill.hours);
                row.overtime_php = Some(fill.php);
                row.total_php = Some(fill.total);
            }
        }
        cars.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(SheetSnapshot { cars, bookings })
    }

    pub fn append(&self, booking: &NewBooking) -> Result<(), String> {
        let conn = self.lock()?;
        let row_number: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(row_number), 1) + 1 FROM bookings",
                [],
                |row| row.get(0),
            )
            .map_err(|err| brief(&err.to_string()))?;
        conn.execute(
            "INSERT INTO bookings (
                row_number, id, car_id, customer_name, mobile, zone, plan, days,
                start_at, end_at, quoted_php, status, returned_at,
                overtime_hours, overtime_php, total_php, created_at,
                email, facebook_url, id_type, id_file
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                ?9, ?10, ?11, 'pending', NULL,
                NULL, NULL, ?12, ?13,
                ?14, ?15, ?16, ?17
            )",
            params![
                row_number,
                booking.id,
                booking.car_id,
                booking.customer_name,
                booking.mobile,
                booking.zone.as_str(),
                booking.plan.as_str(),
                booking.days,
                format_when(booking.start_at),
                format_when(booking.end_at),
                booking.quoted_php,
                booking.quoted_php,
                format_when_seconds(booking.created_at),
                booking.email,
                booking.facebook_url,
                booking.id_type,
                booking.id_file,
            ],
        )
        .map_err(|err| brief(&err.to_string()))?;
        Ok(())
    }

    pub fn set_status(&self, row_number: usize, status: Status) -> Result<(), String> {
        if row_number < 2 {
            return Err("Refusing to update a missing booking.".to_string());
        }
        let conn = self.lock()?;
        let changed = conn
            .execute(
                "UPDATE bookings SET status = ?1 WHERE row_number = ?2 AND status = 'pending'",
                params![status.as_str(), row_number as i64],
            )
            .map_err(|err| brief(&err.to_string()))?;
        if changed == 0 {
            return Err("That request is no longer waiting.".to_string());
        }
        Ok(())
    }

    /// Reserved becomes out. The car has left.
    pub fn mark_left(&self, row_number: usize) -> Result<(), String> {
        self.move_rental(row_number, "reserved", "out", None)
    }

    /// Out becomes returned, and the clock for a late return starts at `returned_at`.
    pub fn mark_returned(&self, row_number: usize, returned_at: &str) -> Result<(), String> {
        if parse_when(returned_at).is_none() {
            return Err("The return time could not be read.".to_string());
        }
        self.move_rental(row_number, "out", "returned", Some(returned_at))
    }

    fn move_rental(
        &self,
        row_number: usize,
        from: &str,
        to: &str,
        returned_at: Option<&str>,
    ) -> Result<(), String> {
        if row_number < 2 {
            return Err("Refusing to update a missing booking.".to_string());
        }
        let conn = self.lock()?;
        let changed = if let Some(when) = returned_at {
            conn.execute(
                "UPDATE bookings
                 SET status = ?1, returned_at = ?2
                 WHERE row_number = ?3 AND status = ?4",
                params![to, when, row_number as i64, from],
            )
        } else {
            conn.execute(
                "UPDATE bookings SET status = ?1 WHERE row_number = ?2 AND status = ?3",
                params![to, row_number as i64, from],
            )
        }
        .map_err(|err| brief(&err.to_string()))?;
        if changed == 0 {
            return Err("That booking is no longer at that stage.".to_string());
        }
        Ok(())
    }

    pub fn insert_car(
        &self,
        name: &str,
        kind: &str,
        color: &str,
        available: bool,
    ) -> Result<String, String> {
        let conn = self.lock()?;
        let id = next_car_id(&conn)?;
        conn.execute(
            "INSERT INTO cars (id, name, plate, available, notes, kind, color)
             VALUES (?1, ?2, '', ?3, '', ?4, ?5)",
            params![id, name, available as i64, kind, color],
        )
        .map_err(|err| brief(&err.to_string()))?;
        Ok(id)
    }

    pub fn update_car(
        &self,
        id: &str,
        name: &str,
        kind: &str,
        color: &str,
        available: bool,
    ) -> Result<(), String> {
        if !valid_car_id(id) {
            return Err("That car could not be saved.".to_string());
        }
        let conn = self.lock()?;
        let changed = conn
            .execute(
                "UPDATE cars SET name = ?1, kind = ?2, color = ?3, available = ?4 WHERE id = ?5",
                params![name, kind, color, available as i64, id],
            )
            .map_err(|err| brief(&err.to_string()))?;
        if changed == 0 {
            return Err("That car could not be saved.".to_string());
        }
        Ok(())
    }

    /// Removes the car from the list. Bookings that used it stay. The bool is true when any booking still names this car.
    pub fn delete_car(&self, id: &str) -> Result<bool, String> {
        if !valid_car_id(id) {
            return Err("That car could not be removed.".to_string());
        }
        let conn = self.lock()?;
        let bookings: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM bookings WHERE car_id = ?1",
                params![id],
                |row| row.get(0),
            )
            .map_err(|err| brief(&err.to_string()))?;
        let changed = conn
            .execute("DELETE FROM cars WHERE id = ?1", params![id])
            .map_err(|err| brief(&err.to_string()))?;
        if changed == 0 {
            return Err("That car could not be removed.".to_string());
        }
        Ok(bookings > 0)
    }

    fn seed_first_car(&self) -> Result<(), String> {
        let conn = self.lock()?;
        let cars: i64 = conn
            .query_row("SELECT COUNT(*) FROM cars", [], |row| row.get(0))
            .map_err(|err| brief(&err.to_string()))?;
        let bookings: i64 = conn
            .query_row("SELECT COUNT(*) FROM bookings", [], |row| row.get(0))
            .map_err(|err| brief(&err.to_string()))?;
        if cars == 0 && bookings == 0 {
            conn.execute(
                "INSERT INTO cars (id, name, plate, available, notes) VALUES ('car-1', ?1, '', 1, '')",
                params![crate::config::car_name()],
            )
            .map_err(|err| brief(&err.to_string()))?;
        }
        Ok(())
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, String> {
        self.conn
            .lock()
            .map_err(|_| "The booking list could not be read.".to_string())
    }
}

fn ensure_car_columns(conn: &Connection) -> Result<(), String> {
    let mut statement = conn
        .prepare("PRAGMA table_info(cars)")
        .map_err(|err| brief(&err.to_string()))?;
    let names = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|err| brief(&err.to_string()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| brief(&err.to_string()))?;
    if !names.iter().any(|name| name == "kind") {
        conn.execute(
            "ALTER TABLE cars ADD COLUMN kind TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|err| brief(&err.to_string()))?;
    }
    if !names.iter().any(|name| name == "color") {
        conn.execute(
            "ALTER TABLE cars ADD COLUMN color TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|err| brief(&err.to_string()))?;
    }
    Ok(())
}

fn valid_car_id(id: &str) -> bool {
    let Some(number) = id.strip_prefix("car-") else {
        return false;
    };
    !number.is_empty()
        && number.len() <= 6
        && !number.starts_with('0')
        && number.chars().all(|ch| ch.is_ascii_digit())
}

fn next_car_id(conn: &Connection) -> Result<String, String> {
    let mut statement = conn
        .prepare("SELECT id FROM cars")
        .map_err(|err| brief(&err.to_string()))?;
    let ids = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|err| brief(&err.to_string()))?;
    let mut max = 0u32;
    for id in ids {
        let id = id.map_err(|err| brief(&err.to_string()))?;
        if let Some(number) = id.strip_prefix("car-").and_then(|value| value.parse().ok()) {
            max = max.max(number);
        }
    }
    Ok(format!("car-{}", max + 1))
}

fn read_cars(conn: &Connection) -> Result<Vec<Car>, String> {
    let mut statement = conn
        .prepare("SELECT id, name, plate, available, notes, kind, color FROM cars ORDER BY id")
        .map_err(|err| brief(&err.to_string()))?;
    let rows = statement
        .query_map([], |row| {
            Ok(Car {
                id: row.get(0)?,
                name: row.get(1)?,
                plate: row.get(2)?,
                available: row.get::<_, i64>(3)? != 0,
                notes: row.get(4)?,
                kind: row.get(5)?,
                color: row.get(6)?,
            })
        })
        .map_err(|err| brief(&err.to_string()))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|err| brief(&err.to_string()))
}

fn read_bookings(conn: &Connection) -> Result<Vec<BookingRow>, String> {
    let mut statement = conn
        .prepare(
            "SELECT row_number, id, car_id, customer_name, mobile, start_at, end_at,
                    quoted_php, status, returned_at, overtime_hours, overtime_php, total_php,
                    email, facebook_url, id_type, id_file
             FROM bookings
             ORDER BY row_number",
        )
        .map_err(|err| brief(&err.to_string()))?;
    let rows = statement
        .query_map([], |row| {
            let row_number: i64 = row.get(0)?;
            Ok(BookingRow {
                row_number: row_number.max(0) as usize,
                id: row.get(1)?,
                car_id: row.get(2)?,
                customer_name: row.get(3)?,
                mobile: row.get(4)?,
                start_at: when(row.get(5)?),
                end_at: when(row.get(6)?),
                quoted_php: whole(row.get(7)?),
                status: Status::parse(&row.get::<_, String>(8)?),
                returned_at: when(row.get(9)?),
                overtime_hours: whole(row.get(10)?),
                overtime_php: whole(row.get(11)?),
                total_php: whole(row.get(12)?),
                email: row.get(13)?,
                facebook_url: row.get(14)?,
                id_type: row.get(15)?,
                id_file: row.get(16)?,
            })
        })
        .map_err(|err| brief(&err.to_string()))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|err| brief(&err.to_string()))
}

fn when(value: Option<String>) -> Option<DateTime<FixedOffset>> {
    value.and_then(|text| parse_when(text.trim()))
}

fn whole(value: Option<i64>) -> Option<u32> {
    u32::try_from(value?).ok()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::price::{Plan, Zone};
    use crate::time::manila_at;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP: AtomicU64 = AtomicU64::new(0);

    fn temp_store() -> (Store, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!(
            "car-booking-{}-{}",
            std::process::id(),
            TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_file(&path);
        let store = Store::open(&path).unwrap();
        (store, path)
    }

    fn booking(id: &str) -> NewBooking {
        NewBooking {
            id: id.to_string(),
            car_id: "car-1".to_string(),
            car_name: "Car".to_string(),
            customer_name: "Ana Reyes".to_string(),
            mobile: "09171234567".to_string(),
            zone: Zone::MetroManila,
            plan: Plan::Daily,
            days: 1,
            start_at: manila_at(2026, 11, 29, 15, 0),
            end_at: manila_at(2026, 11, 30, 15, 0),
            quoted_php: 2_500,
            created_at: manila_at(2026, 11, 29, 12, 0),
            email: "ana@example.com".to_string(),
            facebook_url: "https://www.facebook.com/ana.reyes".to_string(),
            id_type: "drivers_license".to_string(),
            id_file: format!("{id}.jpg"),
        }
    }

    #[test]
    fn empty_database_starts_with_one_available_car() {
        let (store, path) = temp_store();
        let snapshot = store.load().unwrap();
        assert_eq!(snapshot.cars.len(), 1);
        assert!(snapshot.cars[0].available);
        assert!(snapshot.bookings.is_empty());
        drop(store);
        let again = Store::open(&path).unwrap();
        assert_eq!(again.load().unwrap().cars.len(), 1);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_car_can_be_added_and_updated() {
        let (store, path) = temp_store();
        let id = store
            .insert_car("Innova", "mpv", "Silver", true)
            .unwrap();
        let added = store
            .load()
            .unwrap()
            .cars
            .into_iter()
            .find(|car| car.id == id)
            .unwrap();
        assert_eq!(added.name, "Innova");
        assert_eq!(added.kind, "mpv");
        assert_eq!(added.color, "Silver");
        assert!(added.available);
        store
            .update_car(&id, "Innova", "mpv", "Gray", false)
            .unwrap();
        let saved = store
            .load()
            .unwrap()
            .cars
            .into_iter()
            .find(|car| car.id == id)
            .unwrap();
        assert_eq!(saved.color, "Gray");
        assert!(!saved.available);
        assert!(store.update_car("car-0", "Innova", "mpv", "Gray", true).is_err());
        store.append(&booking("bk-kept")).unwrap();
        {
            let conn = store.lock().unwrap();
            conn.execute(
                "UPDATE bookings SET car_id = ?1 WHERE id = 'bk-kept'",
                params![id],
            )
            .unwrap();
        }
        assert_eq!(store.delete_car(&id), Ok(true));
        let left = store.load().unwrap();
        assert!(left.cars.iter().all(|car| car.id != id));
        assert!(left.bookings.iter().any(|row| row.id == "bk-kept"));
        assert!(store.delete_car(&id).is_err());
        assert!(store.delete_car("car-0").is_err());
        drop(store);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn pending_booking_can_be_approved_and_a_late_return_is_priced() {
        let (store, path) = temp_store();
        store.append(&booking("bk-20261129-001")).unwrap();
        let pending = store.load().unwrap();
        assert_eq!(pending.bookings[0].status, Some(Status::Pending));
        assert_eq!(pending.bookings[0].row_number, 2);
        assert_eq!(pending.bookings[0].email, "ana@example.com");
        store
            .set_status(pending.bookings[0].row_number, Status::Reserved)
            .unwrap();
        assert_eq!(
            store.load().unwrap().bookings[0].status,
            Some(Status::Reserved)
        );

        store.append(&booking("bk-20261129-002")).unwrap();
        {
            let conn = store.lock().unwrap();
            conn.execute(
                "UPDATE bookings
                 SET status = 'returned', returned_at = '2026-11-30 17:05'
                 WHERE id = 'bk-20261129-002'",
                [],
            )
            .unwrap();
        }
        let late = store
            .load()
            .unwrap()
            .bookings
            .into_iter()
            .find(|row| row.id == "bk-20261129-002")
            .unwrap();
        assert_eq!(late.overtime_hours, Some(3));
        assert_eq!(late.overtime_php, Some(450));
        assert_eq!(late.total_php, Some(2_950));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_rental_can_leave_and_come_back() {
        let (store, path) = temp_store();
        store.append(&booking("bk-20261129-010")).unwrap();
        let row_number = store.load().unwrap().bookings[0].row_number;
        store.set_status(row_number, Status::Reserved).unwrap();
        assert!(store.mark_returned(row_number, "2026-11-30 17:05").is_err());
        store.mark_left(row_number).unwrap();
        let left = store.load().unwrap().bookings[0].clone();
        assert_eq!(left.status, Some(Status::Out));
        assert!(left.returned_at.is_none());
        assert!(store.mark_left(row_number).is_err());
        store
            .mark_returned(row_number, "2026-11-30 17:05")
            .unwrap();
        let back = store.load().unwrap().bookings[0].clone();
        assert_eq!(back.status, Some(Status::Returned));
        assert_eq!(back.returned_at, Some(manila_at(2026, 11, 30, 17, 5)));
        assert_eq!(back.overtime_hours, Some(3));
        assert_eq!(back.overtime_php, Some(450));
        assert_eq!(back.total_php, Some(2_950));
        assert!(store.mark_returned(row_number, "2026-11-30 18:00").is_err());
        let _ = std::fs::remove_file(path);
    }
}
