fn main() {
    let some = sol::total(Some(sol::CopyCounts { included: 3, excluded: 4 }));
    let big = sol::total(Some(sol::CopyCounts { included: usize::MAX, excluded: 1 }));
    let none = sol::total(None);
    let t = sol::top(Some(sol::AB { ahead: u64::MAX, behind: 2 }));
    println!("{} {} {} {} {}", some, big, none, t, sol::top(None));
}
