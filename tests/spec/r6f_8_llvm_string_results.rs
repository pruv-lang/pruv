// spec: R-6f-8 accept
fn main() {
    let a: Option<String> = sol::first("abc");
    let b = sol::first("");
    let c: Result<String, i64> = sol::checked("hi");
    let d = sol::checked("");
    let f: Result<Option<String>, i64> = sol::maybe(2);
    println!("{:?} {:?}", a, b);
    println!("{:?} {:?}", c, d);
    println!("{:?} {:?} {:?}", f, sol::maybe(0), sol::maybe(-3));
}
