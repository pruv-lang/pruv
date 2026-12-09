fn team(lead: &str, names: &[&str]) -> sol::Team {
    sol::Team { lead: lead.to_string(), names: names.iter().map(|s| s.to_string()).collect() }
}
fn main() {
    let t = team("a", &["x", "", "yz"]);
    println!("{}", sol::count(&t));
    let mut names = Vec::with_capacity(8);
    names.push(String::from("p"));
    names.push(String::new());
    let b = sol::back(sol::Team { lead: String::new(), names });
    println!("{:?} {:?}", b.lead, b.names);
    let e = sol::back(team("solo", &[]));
    println!("{} {}", e.lead, e.names.len());
    let all = sol::back_all(vec![t, team("", &["q"]), team("c", &[])]);
    for x in &all { print!("{}:{:?} ", x.lead, x.names); }
    println!();
}
