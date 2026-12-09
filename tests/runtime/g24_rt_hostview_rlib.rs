fn q(id: &str, state: &str, tags: &[&str], inner: Option<i64>) -> sol::Q {
    sol::Q {
        id: id.to_string(),
        state: state.to_string(),
        tags: tags.iter().enumerate().map(|(i, n)| sol::Tag { name: n.to_string(), w: i as i64 }).collect(),
        inner: inner.map(|w| sol::Tag { name: format!("in-{w}"), w }),
    }
}
fn main() {
    let mut a = vec![q("a1", "x", &["t", "tt"], Some(5)), q("a2", "y", &[], None), q("a3", "x", &["abc"], Some(-3))];
    let b = vec![q("b1", "x", &[], None)];
    println!("{} {} {}", sol::count_state(&a, "x"), sol::count_state(&b, "y"), sol::both(&a, &b));
    println!("{} {} {} {}", sol::look(&a, "a1"), sol::look(&a, "a2"), sol::look(&a, "a3"), sol::look(&a, "zz"));
    // the host changes the vector between calls: every call sees the current elements
    a[1].inner = Some(sol::Tag { name: "n".to_string(), w: 9 });
    a[1].tags.push(sol::Tag { name: "four".to_string(), w: 1 });
    a.push(q("a4", "x", &["q"], None));
    println!("{} {} {} {}", sol::look(&a, "a2"), sol::count_state(&a, "x"), sol::both(&b, &a), sol::look(&vec![], "a"));
    println!("{} {} {} {}", sol::checked_first(&a), sol::checked_first(&b), sol::tags_total(&a), sol::tags_total(&vec![]));
}
