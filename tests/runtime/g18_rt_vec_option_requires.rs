// GAPFIX-18 audit (piece A #3): an internal requires reads a Vec<Option<bool>> element (`is_some(v[i])`); under
// --no-verify the LLVM back end emits that check too.
fn main() {
    println!("{}", sol::f());
}
