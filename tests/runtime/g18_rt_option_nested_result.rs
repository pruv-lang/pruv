fn main() {
    let show = |o: Option<sol::Outer>| match o {
        None => String::from("none"),
        Some(p) => format!("{}/{}/{}", p.name, p.inner.id, p.n),
    };
    let x = Some(sol::Outer { name: "ab".to_string(), inner: sol::Inner { id: "c".to_string() }, n: 1 });
    println!("{} {} {} {}", show(sol::read(0)), show(sol::read(5)), sol::width(&None), sol::width(&x));
}
