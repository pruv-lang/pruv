fn main() {
    for n in [0usize, 1, 2, 31, 32, 33, 1000] {
        let v: Vec<String> = (0..n).map(|i| if i % 3 == 0 { String::new() } else { "x".repeat(i % 7) }).collect();
        let tail = if n > 1 { sol::total(&v[1..].to_vec()) } else { 0 };
        println!("{} {} {} {} {} {}", n, sol::total(&v), sol::last_len(&v), sol::reversed_ok(&v), tail, sol::same_lens(&v, &v[..n / 2].to_vec()));
    }
    // a Vec with spare capacity and one whose last String is the only non-empty one
    let mut w: Vec<String> = Vec::with_capacity(64);
    w.push(String::new());
    w.push("last word".to_string());
    println!("{} {}", sol::total(&w), sol::last_len(&w));
}
