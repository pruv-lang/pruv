fn main() {
    let w: Vec<u16> = vec![104, 105, 106, 107];
    let c = sol::clip16(&w, 1, 3);
    println!("{:?} {} {}", c, c.as_ptr() == w[1..].as_ptr(), sol::clip16(&w, 4, 4).len());
    let e: Vec<u16> = Vec::new();
    println!("{} {}", sol::clip16(&e, 0, 0).len(), sol::clip16(&w, 0, 0).len());
    let z: Vec<u16> = vec![7];
    let p = sol::pick16(&w, &z, false);
    println!("{:?} {}", p, p.as_ptr() == z.as_ptr());
}
