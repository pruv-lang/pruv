fn main() {
    let a: Option<String> = sol::first("abc");
    let b = sol::first("");
    let c: Result<String, sol::Why> = sol::checked("hi");
    let d = sol::checked("");
    let e = sol::checked("too long text");
    let f: Result<Option<String>, i64> = sol::maybe(2);
    println!("{:?} {:?}", a, b);
    println!("{:?} {} {}", c.as_deref().ok(), matches!(d, Err(sol::Why::Empty)), matches!(e, Err(sol::Why::Long)));
    println!("{:?} {:?} {:?}", f, sol::maybe(0), sol::maybe(-3));
}
