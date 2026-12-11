use sol::{RemoteAi, Root, SentFrom};
fn main() {
    let a = sol::remote_origin("dev".to_string().into(), false);
    let b = sol::remote_origin("dev".to_string().into(), true);
    assert!(matches!(&b, Some(SentFrom::Ai(s, Root::Remote(d, RemoteAi::AiTitled(t)))) if s == "s" && d == "dev" && t == "t"));
    let c = Some(SentFrom::Ai("ab".to_string(), Root::Local(true)));
    let d = Some(SentFrom::User);
    let mut t = 0i64;
    for _ in 0..100 {
        t += sol::origin_score(&a) + sol::origin_score(&b) + sol::origin_score(&c) + sol::origin_score(&d) + sol::origin_score(&None);
    }
    println!("{} {} {} {} {}", sol::origin_score(&a), sol::origin_score(&b), sol::origin_score(&c), sol::origin_score(&d), t);
}
