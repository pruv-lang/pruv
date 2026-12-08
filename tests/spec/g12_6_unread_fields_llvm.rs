use sol::pruv_elements::Move;
use sol::pruv_owned::PruvOwned;
fn moves(xs: &[(bool, bool)]) -> PruvOwned<Move> {
    let mut v = PruvOwned::<Move>::with_capacity(xs.len());
    for &(d, c) in xs { v.push(Move { from_dir: PruvOwned::<u8>::from_slice(b"a"), to_dir: PruvOwned::<u8>::from_slice(b"b"), on_disk: d, conflict: c }); }
    v
}
fn main() {
    println!("{:?} {:?}", sol::first(&moves(&[(true, false), (false, false), (true, false)])), sol::first(&moves(&[(true, true)])));
}
