use car_booking::db::Store;

fn main() {
    let path = car_booking::config::database_path();
    let store = match Store::open(&path) {
        Ok(store) => store,
        Err(err) => {
            eprintln!("car-booking: {err}");
            std::process::exit(1);
        }
    };
    let snapshot = match store.load() {
        Ok(snapshot) => snapshot,
        Err(err) => {
            eprintln!("car-booking: {err}");
            std::process::exit(1);
        }
    };
    let mut found = false;
    for car in snapshot.cars.into_iter().filter(|car| car.available) {
        println!("{}", car.name);
        found = true;
    }
    if !found {
        eprintln!("car-booking: no available car.");
        std::process::exit(1);
    }
}
