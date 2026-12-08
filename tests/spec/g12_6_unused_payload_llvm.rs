use sol::pruv_elements::{JRow, JVal};
use sol::pruv_owned::PruvOwned;
fn main() {
    let mut rows = PruvOwned::<JRow>::with_capacity(3);
    rows.push(JRow { v: JVal::Text(PruvOwned::<u8>::from_slice(b"x")) });
    rows.push(JRow { v: JVal::Int(1) });
    rows.push(JRow { v: JVal::Text(PruvOwned::<u8>::from_slice(b"")) });
    println!("{:?}", sol::kept(&rows).as_slice());
}
