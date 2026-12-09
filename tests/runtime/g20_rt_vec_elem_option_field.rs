fn w(s: &str, n: i64) -> Option<sol::W> { Some(sol::W { s: s.to_string(), n }) }
fn main() {
    let slots = vec![
        sol::Slot { kind: 0, text: w("hello", 7), tag: Some(sol::Tag::Named("ab".to_string())), inner: sol::Inner { w: w("i", 42), k: 1 } },
        sol::Slot { kind: 1, text: None, tag: Some(sol::Tag::Plain), inner: sol::Inner { w: None, k: 2 } },
        sol::Slot { kind: 2, text: w("", 3), tag: None, inner: sol::Inner { w: w("jj", 9), k: 3 } },
    ];
    for i in 0..3i64 {
        println!("{} {} {} {} {}", sol::let_else_n(&slots, i), sol::match_n(&slots, i), sol::if_let_n(&slots, i),
            sol::tag_n(&slots, i), sol::nested_n(&slots, i));
    }
    println!("{} {}", sol::let_else_n(&slots, 0), slots[0].text.as_ref().map_or(0, |x| x.s.len()));
    println!("{}", sol::local_vec(5));
}
