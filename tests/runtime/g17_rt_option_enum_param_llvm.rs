use sol::pruv_elements as pe;
use sol::pruv_owned::PruvText;

// LLVM host driver (element layout); g17_rt_option_enum_param.rs is hand Rust.
fn main() {
    println!("{} {} {} {}", sol::chat_len(&pe::PruvRecordOption::None), sol::chat_len(&pe::PruvRecordOption::Some(pe::Chat::Off)), sol::chat_len(&pe::PruvRecordOption::Some(pe::Chat::SameId(PruvText::from("abc")))), sol::chat_len(&pe::PruvRecordOption::Some(pe::Chat::Same)));
}
