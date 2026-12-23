use sol::Move;
fn main() {
    let m = |d: bool, c: bool| Move { from_dir: "a".to_string(), to_dir: "b".to_string(), on_disk: d, conflict: c };
    println!("{:?} {:?}", sol::first(&vec![m(true, false), m(false, false), m(true, false)]), sol::first(&vec![m(true, true)]));
}
