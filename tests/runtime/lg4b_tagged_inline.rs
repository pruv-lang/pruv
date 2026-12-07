fn main() {
    let (mut s, mut n) = (0i64, 0i64);
    for i in -1000..1000i64 {
        match sol::half(std::hint::black_box(i + 1000)) { Some(v) => s += v, None => n += 1 }
        match sol::sign(std::hint::black_box(i)) { Ok(v) => s += v, Err(e) => s -= 3 * e }
    }
    println!("{} {}", s, n);
    println!("{:?} {:?} {:?} {:?}", sol::half(7), sol::half(8), sol::sign(5), sol::sign(-5));
}
