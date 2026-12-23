fn main() {
    let infos = vec![sol::Info { code: sol::Code::Fail, name: String::from("a") }, sol::Info { code: sol::Code::Good, name: String::new() }];
    println!("{}", sol::first_code(&infos) == sol::Code::Fail);
    let o = sol::ArgOpts { mode: Some(sol::Mode::Research), effort: None, ephemeral: false };
    let mems = vec![sol::MemIn { path: String::from("p"), size: 3 }];
    println!("{} {}", sol::count_args(&o, &mems), sol::total(&mems, &Vec::new()));
    let h = sol::GhHost { host: String::from("gh"), accounts: vec![sol::GhAccount { login: String::from("me"), active: true }, sol::GhAccount { login: String::new(), active: false }] };
    let a = sol::accounts_of(h);
    println!("{} {} {} {}", a.len(), a[0].login, a[0].active, a[1].login.is_empty());
}
