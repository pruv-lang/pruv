fn show(s: Option<sol::Mark>) -> String {
    match s {
        None => "none".to_string(),
        Some(sol::Mark::LastStep) => "last".to_string(),
        Some(sol::Mark::Reset(j)) => format!("reset {}", j),
        Some(sol::Mark::Job(j)) => format!("job {}", j),
    }
}
fn main() {
    println!("{}", show(sol::running_mark(None, 0)));
    println!("{}", show(sol::running_mark(Some(sol::RunStatus::Running), 5)));
    println!("{}", show(sol::running_mark(Some(sol::RunStatus::Failed), 5)));
    println!("{}", show(sol::running_mark(None, 1usize << 63)));
    println!("{}", show(sol::running_mark(Some(sol::RunStatus::Completed), usize::MAX)));
    println!("{}", sol::mark_index(None));
    println!("{}", sol::mark_index(Some(sol::Mark::LastStep)));
    println!("{}", sol::mark_index(Some(sol::Mark::Reset(1usize << 63))));
    println!("{}", sol::mark_index(Some(sol::Mark::Job(usize::MAX))));
    println!("{}", sol::mark_index(sol::running_mark(None, usize::MAX)));
    match sol::span(u64::MAX - 1, u64::MAX) { Some(sol::Span::Range(f, t)) => println!("{} {}", f, t), Some(sol::Span::Empty) => println!("empty"), None => println!("none") }
    match sol::span(2, 1) { Some(sol::Span::Range(f, t)) => println!("{} {}", f, t), Some(sol::Span::Empty) => println!("empty"), None => println!("none") }
    println!("{}", sol::span_to(None));
    println!("{}", sol::span_to(Some(sol::Span::Range(1, u64::MAX))));
    println!("{}", sol::span_to(Some(sol::Span::Empty)));
}
