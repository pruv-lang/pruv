use sol::pruv_elements::{Item, Items};
use sol::pruv_owned::PruvOwned;
fn check(item: Item) -> bool {
    let mut v = PruvOwned::with_capacity(1);
    v.push(item);
    sol::first(&Items { values: sol::pass(v) })
}
extern "C" {
    fn pruv_abi_first(record: *const [usize; 3]) -> i64;
}

fn main() {
    if let Some(mode) = std::env::args().nth(1) {
        // Item is an eight-byte tag followed by sixteen bytes of payload.
        let element = [if mode == "tag" { 4u64 } else { 1 }, 2, u64::MAX];
        let record = [element.as_ptr() as usize, 1, 1];
        unsafe { pruv_abi_first(&record); }
        panic!("accepted an invalid enum element");
    }
    for (mode, expected) in [("tag", "4 (record tag or pointer)"), ("bool", "2 (bool 0..=1)")] {
        let bad = std::process::Command::new(std::env::current_exe().unwrap()).arg(mode).output().unwrap();
        assert_eq!(bad.status.code(), Some(101));
        assert!(String::from_utf8_lossy(&bad.stderr).contains(expected));
    }
    // The same enum also crosses the legacy word ABI in a plain record.
    let echoed = sol::echo(sol::Plain { item: sol::Item::Pair(true, u64::MAX), k: -13 });
    assert!(matches!(echoed.item, sol::Item::Pair(true, u64::MAX)) && echoed.k == -13);
    println!("{} {} {} {}", check(Item::Pair(true, u64::MAX)), check(Item::Count(usize::MAX)), check(Item::Signed(-9)), check(Item::Empty));
}
