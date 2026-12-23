use sol::Choice;
fn main() {
    let p = sol::make("L");
    println!("{} {} {:?}", p.label, sol::asks(&p), sol::flip(&vec![Choice::Keep, Choice::Drop, Choice::Ask]));
}
