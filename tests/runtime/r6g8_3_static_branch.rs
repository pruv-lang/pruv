fn main() {
    use sol::Status as S;
    println!("{} {} {} {} {} {}", sol::tag_len(true), sol::tag_len(false), sol::empty_len(true), sol::empty_len(false), sol::multi_len(true), sol::multi_len(false));
    println!("{} {} {} {} {} {}", sol::call_len(true, 1), sol::call_len(true, 0), sol::call_len(false, 1), sol::nested_len(true, true), sol::nested_len(true, false), sol::nested_len(false, true));
    println!("{} {} {} {} {} {}", sol::status_len(S::Ok), sol::status_len(S::Warn), sol::status_len(S::Fail), sol::chain_len(true, false), sol::chain_len(false, true), sol::chain_len(false, false));
    println!("{} {} {} {}", sol::view_len(&Some("x".to_string())), sol::view_len(&None), sol::shadow_len(Some(5)), sol::shadow_len(Some(-1)));
    println!("{} {} {}", sol::rest_len(&[1, 2]), sol::rest_len(&[1]), sol::rest_len(&[]));
}
