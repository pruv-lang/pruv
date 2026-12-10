fn show(s: Option<sol::Since>) -> String {
    match s {
        None => "none".to_string(),
        Some(sol::Since::LastTurn) => "last".to_string(),
        Some(sol::Since::Compaction(j)) => format!("comp {}", j),
        Some(sol::Since::Delegation(j)) => format!("deleg {}", j),
    }
}
fn main() {
    let comp = sol::Comp { status: sol::CompStatus::Running, summary: false, created_at: "t".to_string() };
    let deleg = sol::Deleg { status: sol::DelegStatus::Running, mode: sol::DelegMode::Check, created_at: "t".to_string() };
    println!("{}", show(sol::working_since(None, "", &vec![], &vec![])));
    println!("{}", show(sol::working_since(Some(sol::TurnStatus::Running), "t", &vec![], &vec![])));
    println!("{}", show(sol::working_since(Some(sol::TurnStatus::Failed), "t", &vec![comp], &vec![])));
    println!("{}", show(sol::working_since(None, "", &vec![], &vec![deleg])));
}
