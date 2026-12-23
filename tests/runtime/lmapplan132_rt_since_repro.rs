fn show(s: Option<sol::Since>) -> String {
    match s {
        None => "none".to_string(),
        Some(sol::Since::LastStep) => "last".to_string(),
        Some(sol::Since::Checkpoint(j)) => format!("comp {}", j),
        Some(sol::Since::Work(j)) => format!("job {}", j),
    }
}
fn main() {
    let comp = sol::Comp { status: sol::CompStatus::Running, summary: false, created_at: "t".to_string() };
    let job = sol::Job { status: sol::JobStatus::Running, mode: sol::JobMode::Check, created_at: "t".to_string() };
    println!("{}", show(sol::working_since(None, "", &vec![], &vec![])));
    println!("{}", show(sol::working_since(Some(sol::TurnStatus::Running), "t", &vec![], &vec![])));
    println!("{}", show(sol::working_since(Some(sol::TurnStatus::Failed), "t", &vec![comp], &vec![])));
    println!("{}", show(sol::working_since(None, "", &vec![], &vec![job])));
}
