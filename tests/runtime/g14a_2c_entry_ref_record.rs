fn main() {
    let f = sol::SlotFacts { open: true, kind: sol::Kind::Key, notes: 5 };
    let g = sol::SlotFacts { open: false, kind: sol::Kind::Plain, notes: 7 };
    println!("{} {} {}", sol::plan(&f, 10), sol::plan(&g, 10), f.notes + g.notes);
    let r = sol::Rec { name: String::from("abc"), tags: vec![String::from("x"), String::from("y")], n: 4 };
    println!("{} {}", sol::score(&r), r.name);
}
