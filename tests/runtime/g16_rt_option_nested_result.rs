fn main() {
    let show = |o: Option<sol::Pk>| match o {
        None => String::from("none"),
        Some(p) => format!("{:?}/{}", p.account, match p.switched { None => String::from("-"), Some(s) => format!("{:?}:{}", s.from, s.credit) }),
    };
    println!("{} {} {} {}", show(sol::pick(0)), show(sol::pick(1)), show(sol::pick(2)), show(sol::pick(3)));
}
