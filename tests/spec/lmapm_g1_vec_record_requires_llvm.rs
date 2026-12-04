fn owned(pts: &[(i64, i64)]) -> sol::pruv_owned::PruvOwned<sol::pruv_elements::Pt> {
    let mut v = sol::pruv_owned::PruvOwned::with_capacity(pts.len());
    for &(x, y) in pts { v.push(sol::pruv_elements::Pt { x, y }); }
    v
}
fn main() {
    let v = owned(&[(0, 0), (3, -1), (6, -2), (9, -3)]);
    println!("{} {}", sol::total(&v), sol::total(&owned(&[])));
    // The LLVM runtime stops the process on a failed `requires` (no unwind): the x 11 call is the last line.
    println!("{}", sol::total(&owned(&[(1, 0), (11, 0)])));
}
