fn code(e: &sol::ExitCode) -> String { match e { sol::ExitCode::Code(n) => format!("code{}", n), sol::ExitCode::Absent => "absent".to_string() } }
fn main() {
    let d = sol::make_d("abc", 3, 17);
    let e = sol::make_d("", -1, 150);
    println!("{} {} {} {}", d.id, code(&d.e), d.k, d.b);
    println!("{:?} {} {} {}", e.id, code(&e.e), e.k, e.b);
    println!("{} {}", sol::score_d(&d), sol::score_d(&e));
    let mine = sol::D { id: "hello".to_string(), e: sol::ExitCode::Code(9), k: 999, b: 255 };
    println!("{} {}", sol::score_d(&mine), sol::take_k(mine));
    println!("{} {}", sol::take_k(d), sol::take_k(e));
    let v = sol::make_v(42);
    println!("{} {} {}", code(&v.e), v.a, v.b);
}
