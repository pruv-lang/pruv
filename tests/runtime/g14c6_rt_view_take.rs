fn row(i: usize) -> sol::Row {
    let note = match i % 3 { 0 => None, 1 => Some(String::new()), _ => Some(format!("n{i}")) };
    sol::Row { name: "x".repeat(i % 4), ids: (0..(i % 5) as i64).collect(), note }
}
fn rows(n: usize) -> Vec<sol::Row> { (0..n).map(row).collect() }
fn main() {
    let w: Vec<i64> = [0, 1, 31, 32, 33].iter().map(|&n| sol::weigh(&rows(n))).collect();
    println!("{:?}", w);
    // take with cap > len: the real capacity moves in and the result keeps every element
    let mut v = Vec::with_capacity(10);
    v.extend(rows(3));
    let back = sol::keep(v);
    println!("{} {} {:?} {:?}", back.len(), back[2].name, back[2].ids, back[1].note);
    // empty with reserved cap
    let e: Vec<sol::Row> = Vec::with_capacity(5);
    println!("{}", sol::keep(e).len());
    let mut name = String::with_capacity(16);
    name.push('q');
    let mut ids = Vec::with_capacity(8);
    ids.push(4);
    let one = sol::keep_one(sol::Row { name, ids, note: Some(String::new()) });
    println!("{} {:?} {:?}", one.name, one.ids, one.note);
    let two = sol::keep_one(sol::Row { name: String::new(), ids: Vec::new(), note: None });
    println!("{:?} {} {:?}", two.name, two.ids.len(), two.note);
}
