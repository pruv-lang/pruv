fn main() {
    use sol::Mode as M;
    println!("{} {} {} {} {} {}", sol::tag_len(true), sol::tag_len(false), sol::word_len(M::Plain, true), sol::word_len(M::Plain, false), sol::word_len(M::Bold, true), sol::word_len(M::Off, false));
}
