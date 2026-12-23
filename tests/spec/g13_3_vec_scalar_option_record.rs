fn main() {
    let rows = vec![
        sol::K { id: 1, last_ms: Some(5), seen: Some(false) },
        sol::K { id: 2, last_ms: None, seen: Some(true) },
        sol::K { id: 3, last_ms: Some(-9), seen: None },
        sol::K { id: 4, last_ms: Some(i64::MAX), seen: Some(true) },
    ];
    let made = sol::make(7);
    let shown: Vec<String> = made.iter().map(|k| format!("{}:{:?}:{:?}", k.id, k.last_ms, k.seen)).collect();
    println!("{} {} {} {}", sol::newest(&rows), sol::seen_count(&rows), sol::newest(&vec![]), shown.join(","));
}
