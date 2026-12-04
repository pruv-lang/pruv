fn main() {
    let s = String::from("abc");
    let v: &str = unsafe { sol::pruv_raw::clip(&s) };
    println!("{}", v);
}
