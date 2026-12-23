fn main() {
    for yes in [true, false] {
        match sol::maybe(yes) {
            Some(r) => println!("Some {} {:?} {:?} {:?}", r.name, r.label, r.values, r.names),
            None => println!("None"),
        }
        match sol::checked(yes) {
            Ok(r) => println!("Ok {} {:?} {:?} {:?}", r.name, r.label, r.values, r.names),
            Err(e) => println!("Err {}", e),
        }
    }
}
