fn main() {
    let long = vec![sol::Extra { name: "y".repeat(100001), value: String::new() }];
    println!("{}", sol::all_short(&long));
}
