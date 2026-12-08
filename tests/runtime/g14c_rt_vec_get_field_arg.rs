fn main() {
    let people = vec![sol::Person { name: String::from("p"), access: vec![String::from("lair")] }];
    let holds = vec![sol::Hold { session: String::from("s"), runs: vec![7, 8] }];
    println!("{} {} {} {}", sol::person_has(&people, "lair"), sol::person_has(&people, "x"), sol::held(&holds, 7), sol::held(&holds, 8));
}
