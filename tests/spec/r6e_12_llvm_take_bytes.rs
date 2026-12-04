fn main() {
    let v: Vec<u8> = vec![1, 2, 3];
    let g = sol::grow(v, 2);
    println!("{:?}", g);
    let mut w: Vec<u8> = Vec::with_capacity(64);
    w.extend_from_slice(&[9, 8]);
    println!("{:?}", sol::grow(w, 0));
    println!("{:?}", sol::grow(Vec::new(), 3));
    println!("{:?}", sol::grow(Vec::with_capacity(5), 0));
    println!("{}", sol::total(vec![1, 200, 3, 50], 3));
    println!("{}", sol::total(Vec::new(), 0));
}
