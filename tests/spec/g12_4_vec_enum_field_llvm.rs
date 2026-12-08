use sol::pruv_elements::Choice;
use sol::pruv_owned::PruvOwned;

fn main() {
    let p = sol::make("L");
    let mut choices = PruvOwned::with_capacity(3);
    for c in [Choice::Keep, Choice::Drop, Choice::Ask] { choices.push(c); }
    let flipped = sol::flip(&choices);
    let names: Vec<_> = flipped.as_slice().iter().map(|c| match c {
        Choice::Drop => "Drop", Choice::Keep => "Keep", Choice::Ask => "Ask",
    }).collect();
    println!("{} {} [{}]", std::str::from_utf8(p.label.as_slice()).unwrap(), sol::asks(&p), names.join(", "));
}
