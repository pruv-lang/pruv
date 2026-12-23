fn main() {
    use sol::{Entry, Node, Label};
    assert_eq!(sol::count(&vec![]), 0);
    let v = sol::build().values;
    assert_eq!(sol::count(&v), v.len() as i64);
    assert!(matches!(v[0], Entry::Empty));
    assert!(matches!(&v[1], Entry::Text(s) if s == "abc"));
    let v = sol::pass(v);
    assert_eq!(sol::read(&v), 0);
    assert_eq!(sol::read(&vec![Entry::Text("abc".into())]), 3);
    assert_eq!(sol::discard(v), 2);
    assert_eq!(sol::discard(vec![]), 0);
    assert_eq!(sol::discard(vec![Entry::Empty, Entry::Text("long text".repeat(30)), Entry::Count(4)]), 3);
    let nodes = vec![Node::Zero, Node::One(Label { text: Some("abc".into()), k: 2 })];
    assert_eq!(sol::nodes(&nodes), nodes.len() as i64);
    assert_eq!(sol::transfer(Entry::Empty), 1);
    assert_eq!(sol::transfer(Entry::Text("owned".into())), 1);
}
