use sol::pruv_elements as pe;
use sol::pruv_owned::{PruvOwned, PruvText};

// LLVM host driver: until GAPFIX-14c stage A the --rust-bindings wrapper takes record Vec parameters in the element
// layout (`&PruvOwned<pruv_elements::Peer>`, the nested `Actor` inline); g15_rt_vec_nested_record.rs is hand Rust.
fn main() {
    let a = |k: pe::Kind, key: &str, name: &str| pe::Actor { kind: k, key: PruvText::from(key), name: PruvText::from(name) };
    let mut peers = PruvOwned::with_capacity(2);
    peers.push(pe::Peer { client_id: PruvText::from("c1"), actor: a(pe::Kind::Owner, "k1", "ann") });
    peers.push(pe::Peer { client_id: PruvText::from("c22"), actor: a(pe::Kind::Participant, "k2", "bo") });
    let o = sol::owners(&peers);
    let f = &o.as_slice()[0];
    println!("{} {} {} {} {}", sol::score(&peers), o.len(), f.client_id.as_str(), f.actor.key.as_str(), f.actor.name.as_str());
}
