use sol::FeedV;
fn main() {
    let f = Some(FeedV { release: 9, version: "1.2".to_string() });
    println!("{} {} {}", sol::newer(&f, 3), sol::newer(&f, 9), sol::newer(&None, 0));
}
