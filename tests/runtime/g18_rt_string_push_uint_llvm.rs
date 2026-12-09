// LLVM host driver (PruvText results); g18_rt_string_push_uint.rs is hand Rust.
fn main() {
    println!("{} {} {} {}", &*sol::f(0), &*sol::f(9223372036854775807), &*sol::f(9223372036854775808), &*sol::f(18446744073709551615));
    println!("{} {} {} {}", &*sol::g(10, 18446744073709551610), sol::width(0), sol::width(9999999999999999999), sol::width(10000000000000000000));
}
