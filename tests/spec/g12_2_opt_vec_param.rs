fn main() {
    assert_eq!(sol::mixed(&None, String::from("abc")), 3);
    println!("{} {} {}", sol::total(&Some(vec![1, 2, 3]), &Some(vec!["abcd".to_string()])), sol::total(&None, &None), sol::total(&Some(vec![]), &Some(vec![])));
}
