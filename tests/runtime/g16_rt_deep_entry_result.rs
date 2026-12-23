fn main() {
    let o = sol::make();
    println!("{} {} {} {} {}", o.child.child.name, o.child.child.n, o.child.flag, o.tail, sol::total(&o));
}
