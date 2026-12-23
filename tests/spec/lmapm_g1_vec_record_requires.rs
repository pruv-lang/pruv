fn main() {
    let v: Vec<sol::Pt> = (0..4).map(|i| sol::Pt { x: i * 3, y: -i }).collect();
    println!("{} {}", sol::total(&v), sol::total(&Vec::new()));
    // `total` requires every element's x in 0..=10: an element with x 11 stops the call before the body.
    std::panic::set_hook(Box::new(|_| {}));
    let bad: Vec<sol::Pt> = vec![sol::Pt { x: 1, y: 0 }, sol::Pt { x: 11, y: 0 }];
    let r = std::panic::catch_unwind(|| sol::total(&bad));
    println!("{}", if r.is_err() { "requires" } else { "accepted" });
}
