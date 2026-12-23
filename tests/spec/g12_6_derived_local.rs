use sol::R;
fn main() {
    println!("{}", sol::f(&R { a: "xy".to_string(), b: "z".to_string() }, &vec![1]));
}
