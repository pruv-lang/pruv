fn main() {
    let a: Vec<String> = sol::words("abc");
    println!("{:?}", a);
    let b = sol::again(a);
    println!("{:?} {}", b, sol::none().len());
}
