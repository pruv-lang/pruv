fn show(s: Option<sol::Since>) -> String {
    match s {
        None => "none".to_string(),
        Some(sol::Since::LastTurn) => "last".to_string(),
        Some(sol::Since::Compaction(j)) => format!("comp {}", j),
        Some(sol::Since::Delegation(j)) => format!("deleg {}", j),
    }
}
fn main() {
    println!("{}", show(sol::working_since(None, 0)));
    println!("{}", show(sol::working_since(Some(sol::TurnStatus::Running), 5)));
    println!("{}", show(sol::working_since(Some(sol::TurnStatus::Failed), 5)));
    println!("{}", show(sol::working_since(None, 1usize << 63)));
    println!("{}", show(sol::working_since(Some(sol::TurnStatus::Completed), usize::MAX)));
    println!("{}", sol::since_index(None));
    println!("{}", sol::since_index(Some(sol::Since::LastTurn)));
    println!("{}", sol::since_index(Some(sol::Since::Compaction(1usize << 63))));
    println!("{}", sol::since_index(Some(sol::Since::Delegation(usize::MAX))));
    println!("{}", sol::since_index(sol::working_since(None, usize::MAX)));
    match sol::span(u64::MAX - 1, u64::MAX) { Some(sol::Span::Range(f, t)) => println!("{} {}", f, t), Some(sol::Span::Empty) => println!("empty"), None => println!("none") }
    match sol::span(2, 1) { Some(sol::Span::Range(f, t)) => println!("{} {}", f, t), Some(sol::Span::Empty) => println!("empty"), None => println!("none") }
    println!("{}", sol::span_to(None));
    println!("{}", sol::span_to(Some(sol::Span::Range(1, u64::MAX))));
    println!("{}", sol::span_to(Some(sol::Span::Empty)));
}
