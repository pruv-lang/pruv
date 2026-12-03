use std::io::Write;

fn main() {
    let n: i64 = std::env::args().count() as i64 - 2;
    // no newline: Rust's line-buffered stdout keeps this until a flush
    print!("before-stop");
    let _ = std::io::stderr().flush();
    println!("{}", sol::cut(n));
}
