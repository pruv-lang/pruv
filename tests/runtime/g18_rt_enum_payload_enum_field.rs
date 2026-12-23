fn main() {
    use sol::{By, WOutcome as O};
    let ap = |b: By| O::Applied("t".to_string(), "a".to_string(), "op".to_string(), b);
    let w1 = sol::Write { n: 1, outcome: ap(By::User) };
    let w2 = sol::Write { n: 2, outcome: O::Discarded("xyz".to_string()) };
    let l1 = sol::Log { n: 3, outcome: Some(ap(By::Bot)) };
    let l2 = sol::Log { n: 4, outcome: None };
    println!("{} {} {} {}", sol::write_code(&w1), sol::write_code(&w2), sol::log_code(&l1), sol::log_code(&l2));
    let m: Vec<i64> = (0..4).map(|k| sol::write_code(&sol::make(k))).collect();
    println!("{:?}", m);
    let mw = sol::MWrite { n: 1, outcome: Some(sol::MOutcome::Applied("x".to_string(), Some(By::Main))) };
    let mn = sol::MWrite { n: 2, outcome: Some(sol::MOutcome::Applied("x".to_string(), None)) };
    let k = match sol::mmake(2) { sol::MOutcome::Applied(_, Some(By::Bot)) => 1, _ => 0 };
    println!("{} {} {} {} {} {}", sol::mwrite_code(&mw), sol::mwrite_code(&mn), sol::mround(0), sol::mround(1), sol::mround(2), k);
}
