fn main() {
    let words: Vec<String> = vec!["한".into(), "ab".into(), "".into()];
    let mut counts = vec![9i64, 9, 9];
    sol::tally(&words, &mut counts);
    println!("{} {} {}", counts[0], counts[1], counts[2]);
}
