fn main() {
    let a = sol::Att { id: "z".to_string(), scene: Some(sol::Scene { clip_id: "abc".to_string(), ms: 4 }), tag: None };
    println!("{} {} {} {}", sol::total(5), sol::att_ms(&a), sol::att_ms(&a), sol::copy_len(0));
}
