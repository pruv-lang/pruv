fn main() {
    println!("int {}", sol::int_case());
    println!("flag {}", sol::flag_case());
    println!("float {}", sol::float_case());
    println!("text {}", sol::text_case());
    println!("opt_text {}", sol::opt_text_case());
    println!("opt_int {}", sol::opt_int_case());
    println!("plain {}", sol::plain_case());
    println!("record {}", sol::record_case());
    println!("list {}", sol::list_case());
    println!("tagged {}", sol::tagged_case());
    println!("pair {}", sol::pair_case());
    println!("ints {}", sol::ints_case());
    println!("texts {}", sol::texts_case());
    println!("handle {}", sol::handle_case());
    println!("owner {}", sol::owner_case());
    println!("lookup {}", sol::lookup_case());
}
