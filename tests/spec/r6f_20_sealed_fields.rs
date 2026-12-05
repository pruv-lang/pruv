fn main() {
    let row = sol::make(&[true, false], &[42], 1.25);
    let row = sol::forward(row);
    println!("{} {}", sol::weight(&row), sol::number(&row));
}
