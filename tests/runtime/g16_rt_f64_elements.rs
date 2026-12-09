fn main() {
    let s = |x: &str| String::from(x);
    let patch = vec![
        sol::Entry { key: s("a"), text: Some(s("t")), num: Some(1.5), fonts: vec![s("f")] },
        sol::Entry { key: s("b"), text: None, num: None, fonts: vec![] },
        sol::Entry { key: s("c"), text: None, num: Some(-0.25), fonts: vec![] },
    ];
    let args = vec![
        sol::Arg { key: s("x"), value: sol::Val::Num(2.0) },
        sol::Arg { key: s("y"), value: sol::Val::Text(s("q")) },
        sol::Arg { key: s("z"), value: sol::Val::Num(-3.5) },
        sol::Arg { key: s("w"), value: sol::Val::Flag(true) },
    ];
    let o = sol::arg_nums(&args);
    let n = |v: &sol::Val| match v { sol::Val::Num(x) => *x, _ => f64::NAN };
    let cs = vec![
        sol::C { name: s("p"), ws: vec![sol::W { used: 0.5 }, sol::W { used: 7.25 }] },
        sol::C { name: s("q"), ws: vec![] },
        sol::C { name: s("r"), ws: vec![sol::W { used: 3.0 }] },
    ];
    println!("{} {} {} {} {} {} {}", sol::num_sum(&patch), o.len(), o[0].key, n(&o[0].value), o[1].key, n(&o[1].value), sol::max_used(&cs));
}
