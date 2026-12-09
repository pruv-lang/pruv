fn main() {
    let mut c = sol::Capture { name: String::with_capacity(64), n: 0 };
    c.name.push_str("ab");
    sol::grow(&mut c, 3);
    println!("{} {} {}", c.name, c.n, c.name.capacity() >= 64);
    let mut d = sol::Capture { name: String::from("abc"), n: 7 };
    sol::grow(&mut d, 50);
    println!("{} {} {}", d.name.len(), d.n, d.name.ends_with("!!!"));
    sol::replace(&mut d);
    println!("{} {}", d.name, d.n);
    let mut e = sol::Capture { name: String::new(), n: 0 };
    sol::grow(&mut e, 0);
    sol::replace(&mut e);
    println!("{:?} {}", e.name, e.n);
}
