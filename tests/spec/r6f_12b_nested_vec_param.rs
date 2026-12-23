fn main() {
    let rows: Vec<Vec<i64>> = vec![vec![1, 2], vec![], vec![30]];
    println!("{}", sol::total(&rows));
}
