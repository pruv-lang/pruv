fn main() {
    // static text: the same static bytes every call, no String
    let a: &'static str = sol::name(0);
    let b: &'static str = sol::name(0);
    println!("{} {} {}", a, sol::name(1), sol::name(2).len());
    println!("{}", a.as_ptr() == b.as_ptr());
    // borrowed: the result is a view into the caller's argument
    let s = String::from("héllo wörld");
    let t = String::from("other");
    let p = sol::pick(&s, &t, true);
    println!("{} {}", p, p.as_ptr() == s.as_ptr());
    let q = sol::pick(&s, &t, false);
    println!("{} {}", q, q.as_ptr() == t.as_ptr());
    let c = sol::clip(&s, 6);
    println!("{} {} {}", c, c.len(), c.as_ptr() == s.as_ptr());
    println!("{} {} {}", sol::clip(&s, 0).len(), sol::lit_or(&s, true).len(), sol::lit_or(&s, false));
    let v: Vec<u8> = vec![1, 2, 3, 4];
    let h = sol::head(&v, 3);
    println!("{:?} {} {}", h, h.as_ptr() == v.as_ptr(), sol::head(&v, 0).len());
}
