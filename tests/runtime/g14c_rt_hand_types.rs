fn main() {
    let infos = vec![sol::Info { code: sol::Code::Warn, name: String::from("a") }];
    let c = sol::first_code(&infos);
    println!("{:?} {}", c, c == sol::Code::Warn);
    let o = sol::ArgOpts { mode: Some(sol::Mode::Plan), effort: Some(String::from("high")), ephemeral: true };
    let mems = vec![sol::MemIn { path: String::from("x"), size: 1 }, sol::MemIn { path: String::from("y"), size: 2 }];
    println!("{} {}", sol::count_args(&o, &mems), sol::total(&mems, &mems));
    let mut cap = sol::Capture { name: String::from("cap"), n: 41 };
    sol::bump(&mut cap);
    println!("{} {}", cap.name, cap.n);
    let back = sol::names(mems);
    println!("{} {}", back.len(), back[1].path);
}
