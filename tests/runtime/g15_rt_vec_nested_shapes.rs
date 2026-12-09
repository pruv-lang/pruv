fn main() {
    let p = |id: &str, key: &str, note: Option<&str>| sol::Peer { id: String::from(id), actor: sol::Actor { key: String::from(key), note: note.map(String::from) } };
    let a = vec![p("a", "k0", None)];
    let b = vec![p("b1", "k1", Some("\u{e9}")), p("b2", "k2", None), p("b3", "k3", Some("xyz"))];
    let n = sol::notes(&a, &b);
    let k = sol::keep(b);
    println!("{} {} {} {} {:?}", n, k.len(), k[1].id, k[2].actor.key, k[0].actor.note);
}
