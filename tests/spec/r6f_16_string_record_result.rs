fn main() {
    let a = sol::info(700, "Inter");
    let b = sol::info(400, "");
    println!("{} {:?} {} {}", a.family, a.style, a.weight, a.italic);
    println!("{:?} {:?} {} {}", b.family, b.style, b.weight, b.italic);
}
