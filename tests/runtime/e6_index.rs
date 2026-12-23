fn main() {
    let mut index = sol::make_index(123);
    index.grams.get_mut(&7).unwrap().ids.push(456);
    assert_eq!(index.grams[&7].ids, [123, 456]);
    assert!(index.defaults.is_empty());
}
