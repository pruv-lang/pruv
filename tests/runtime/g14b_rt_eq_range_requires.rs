fn main() {
    println!("{}", sol::tail_len(b"abcd", b"ab"));
    println!("{}", sol::tail_len(b"abcd", b""));
    println!("{}", sol::tail_len(b"abcd", b"ax"));
}
