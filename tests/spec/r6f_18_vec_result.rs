fn main() {
    for yes in [true, false] {
        match sol::numbers(yes) {
            Ok(v) => println!("Ok {:?}", v.as_slice()),
            Err(e) => println!("Err {}", e),
        }
    }
}
