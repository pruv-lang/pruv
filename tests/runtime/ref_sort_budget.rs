fn main() {
    assert_eq!(sol::first(&vec![sol::Row { id: 7 }, sol::Row { id: 3 }]), 3);
    assert_eq!(sol::words(), 2);
    println!("true");
}
