fn main() {
    for t in ["  ab   cd é  ", "", "x"] {
        println!("{}", sol::digest(t));
    }
    let big: String = (0..300).map(|i| if i % 7 == 0 { ' ' } else { 'ü' }).collect();
    println!("{}", sol::digest(&big));
}
