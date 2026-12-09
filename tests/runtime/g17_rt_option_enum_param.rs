fn main() {
    println!("{} {} {} {}", sol::chat_len(&None), sol::chat_len(&Some(sol::Chat::Off)), sol::chat_len(&Some(sol::Chat::SameId("abc".to_string()))), sol::chat_len(&Some(sol::Chat::Same)));
}
