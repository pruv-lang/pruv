fn main() {
    for n in [0, 1, 17, 21, 32, 33, 48, 64, 100, 128, 255, 256, 257, 300, 512, 1000, 1024, 1025, 4097] {
        for which in 0..2 {
            assert!(sol::cyclic(n, which), "cyclic {n} {which}");
        }
    }
    println!("true");
}
