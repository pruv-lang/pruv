use sol::pruv_elements as pe;

// LLVM host driver (element layout); g18_rt_option_enum_result.rs is hand Rust.
fn main() {
    let l = |o: Option<pe::Line>| match o {
        None => String::from("none"),
        Some(pe::Line::EveryNew) => String::from("every"),
        Some(pe::Line::Off) => String::from("off"),
        Some(pe::Line::Same(t)) => format!("same:{}", &*t),
    };
    let m = |o: Option<pe::Mark>| match o {
        None => String::from("none"),
        Some(pe::Mark::Plain) => String::from("plain"),
        Some(pe::Mark::At(c, p)) => format!("at:{}:{}:{}", c.x, c.k, &*p),
        Some(pe::Mark::Num(k)) => format!("num:{}", k),
    };
    println!("{} {} {} {}", l(sol::line(0)), l(sol::line(1)), l(sol::line(2)), l(sol::line(3)));
    println!("{} {} {} {} {}", m(sol::mark(0)), m(sol::mark(1)), m(sol::mark(2)), m(sol::mark(3)), m(sol::mark(7)));
}
