fn main() {
    for k in [0u32, 1, 7, 100] {
        let w = sol::join(std::hint::black_box(k), 1072693248);
        println!("{} {} {} {} {}", w, sol::hi(w), sol::lo(w), sol::mix(w, 3), sol::down(w, std::hint::black_box(33u64)));
    }
}
