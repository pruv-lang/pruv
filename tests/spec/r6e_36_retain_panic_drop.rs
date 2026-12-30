fn main() {
    let v: Vec<sol::L> = (0..8)
        .map(|id| sol::L {
            id,
            name: format!("name{id}"),
        })
        .collect();
    let t = [1i64, 1, 0, 1, 1];
    println!("{}", sol::work(v, &t));
}
