use sol::{JRow, JVal};
fn main() {
    let rows = vec![JRow { v: JVal::Text("x".to_string()) }, JRow { v: JVal::Int(1) }, JRow { v: JVal::Text(String::new()) }];
    println!("{:?}", sol::kept(&rows).as_slice());
}
