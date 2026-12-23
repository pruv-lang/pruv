fn main() {
    let one = sol::keep_one(sol::Row { name: "ab".to_string(), ids: vec![1, 2] });
    println!("{} {:?}", one.name, one.ids);
    println!("{}", sol::keep_all(vec![sol::Row { name: String::new(), ids: Vec::new() }, sol::Row { name: "x".to_string(), ids: vec![3] }]));
    println!("{}", sol::count_words(&vec!["a".to_string(), "b".to_string(), "c".to_string()]));
}
