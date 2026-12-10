fn main() {
    for x in [-1i64, 0, 255, 256] {
        println!("{}", sol::run(x));
    }
    // LG7-11: Option<u8> in and out of the host entries
    for o in [Some(255u8), Some(0u8), None] {
        let r: Option<u8> = sol::same(o);
        println!("{:?} {} {:?} {:?}", r, sol::unit(o), sol::channel(o.map_or(-1, i64::from)), sol::channel(300));
    }
    let c = sol::swap(sol::Rgb { r: Some(255), g: None });
    println!("{:?} {:?} {} {}", c.r, c.g, sol::pick_unit(sol::Chan::Got(Some(0))), sol::pick_unit(sol::Chan::Got(None)));
    println!("{} {}", sol::tagged_unit(sol::Tagged { k: sol::Kind::A(3), o: Some(200) }), sol::tagged_unit(sol::Tagged { k: sol::Kind::B, o: None }));
}
