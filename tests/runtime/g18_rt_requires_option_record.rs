fn main() {
    let i = Some(sol::Icons { file: "abc".to_string() });
    println!("{} {} {} {}", sol::f(4, &i), sol::f(5, &None), sol::g(2, &i, Some(sol::D { y: 1 })), sol::g(3, &None, Some(sol::D { y: 0 })));
}
