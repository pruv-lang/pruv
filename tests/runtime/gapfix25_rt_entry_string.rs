fn main() {
    // empty buffer (no block): the body allocates the first block, the host adopts it
    let mut a = String::new();
    sol::write_to("héllo", &mut a);
    println!("{} {}", a, a.len());
    // spare capacity: the host block is kept (same pointer, same capacity)
    let mut b = String::with_capacity(64);
    b.push_str("ab");
    let (p, c) = (b.as_ptr(), b.capacity());
    sol::write_to("cd", &mut b);
    sol::tag("한", &mut b);
    println!("{} {} {}", b, b.as_ptr() == p, b.capacity() == c);
    // growth past the capacity: the block is reallocated in place of the host's
    let mut g = String::with_capacity(4);
    g.push_str("xyz");
    for _ in 0..100 { sol::write_to("0123456789", &mut g); }
    println!("{} {} {}", g.len(), &g[..5], g.capacity() >= g.len());
    // whole replacement: the old block is dropped once, the new one adopted
    let mut r = String::from("old text");
    let n = sol::reset(&mut r);
    println!("{} {}", r, n);
    let mut e = String::new();
    println!("{}", sol::reset(&mut e));
    sol::tag("", &mut e);
    println!("{}", e);
}
