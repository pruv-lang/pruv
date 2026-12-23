fn main() {
    let show = |o: Option<sol::Pk>| match o {
        None => String::from("none"),
        Some(p) => format!("{}/{}", p.n, match p.sw { None => String::from("-"), Some(s) => format!("{:?}", s.text) }),
    };
    println!("{} {} {} {}", show(sol::pick(0)), show(sol::pick(1)), show(sol::pick(2)), show(sol::pick(3)));
}
