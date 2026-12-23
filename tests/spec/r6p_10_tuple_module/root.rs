// spec: R-6p-10 accept
fn main() {
    let (pair, n) = sol::make(-42);
    assert_eq!((pair.value, n), (-42, 19));
}
