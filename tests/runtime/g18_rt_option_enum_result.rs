fn main() {
    let l = |o: Option<sol::Line>| match o {
        None => String::from("none"),
        Some(sol::Line::EveryNew) => String::from("every"),
        Some(sol::Line::Off) => String::from("off"),
        Some(sol::Line::Same(t)) => format!("same:{}", t),
    };
    let m = |o: Option<sol::Mark>| match o {
        None => String::from("none"),
        Some(sol::Mark::Plain) => String::from("plain"),
        Some(sol::Mark::At(c, p)) => format!("at:{}:{}:{}", c.x, c.k, p),
        Some(sol::Mark::Num(k)) => format!("num:{}", k),
    };
    println!("{} {} {} {}", l(sol::line(0)), l(sol::line(1)), l(sol::line(2)), l(sol::line(3)));
    println!("{} {} {} {} {}", m(sol::mark(0)), m(sol::mark(1)), m(sol::mark(2)), m(sol::mark(3)), m(sol::mark(7)));
}
