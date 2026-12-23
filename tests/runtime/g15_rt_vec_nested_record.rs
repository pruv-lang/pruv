fn main() {
    let a = |k: sol::Kind, key: &str, name: &str| sol::Actor { kind: k, key: String::from(key), name: String::from(name) };
    let peers = vec![
        sol::Peer { client_id: String::from("c1"), actor: a(sol::Kind::Owner, "k1", "ann") },
        sol::Peer { client_id: String::from("c22"), actor: a(sol::Kind::Participant, "k2", "bo") },
    ];
    let o = sol::owners(&peers);
    println!("{} {} {} {} {}", sol::score(&peers), o.len(), o[0].client_id, o[0].actor.key, o[0].actor.name);
}
