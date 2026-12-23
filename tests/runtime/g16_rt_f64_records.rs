fn main() {
    let s = sol::Summary {
        cpu: Some(0.25),
        mem: sol::Mem { used: 1.0, total: 4.0 },
        label: String::from("box"),
        gpus: vec![
            sol::Gpu { name: String::from("a"), busy: Some(0.5) },
            sol::Gpu { name: String::from("b"), busy: None },
            sol::Gpu { name: String::from("c"), busy: Some(0.75) },
        ],
    };
    let p = sol::summarize(&s);
    let c = |k: i64| match sol::coerce(k) {
        sol::Coerced::Num(n) => format!("num {}", n),
        sol::Coerced::Text(t) => format!("text {}", t),
        sol::Coerced::Keep => String::from("keep"),
    };
    let ws = vec![sol::W { id: 7, used: 3.0 }, sol::W { id: 9, used: -0.5 }];
    let h = sol::halve(&ws);
    println!("{} {} {:?} {} | {} | {} | {} | {} {} {} {}", p.label, p.cpu, p.gpu, p.n, c(0), c(1), c(2),
        h[0].id, h[0].used, h[1].id, h[1].used);
    let t = sol::tagged(1.25);
    println!("{:?} {:?} {} {} {} {} {:?}", sol::ratio(1, 4), sol::ratio(1, 0), sol::or_zero(Some(1.5)), sol::or_zero(None),
        sol::mem_ratio(&s), t.label, (t.cpu, t.gpu, t.n));
}
