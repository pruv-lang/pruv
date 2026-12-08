use sol::R;
fn main() {
    println!("{}", sol::f(&R { b: "x".to_string(), k: false }, &vec![1]));
}
