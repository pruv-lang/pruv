fn main() {
    use sol::AttMode as M;
    println!("{} {} {} {} {}", sol::mode_len(M::Reference), sol::mode_len(M::Copy), sol::mode_len(M::Off), sol::mode_c(M::Copy), sol::mode_c(M::Reference));
}
