use sol::{Item, Items};
fn check(item: Item) -> bool {
    sol::first(&Items { values: sol::pass(vec![item]) })
}
fn main() {
    let echoed = sol::echo(sol::Plain { item: Item::Pair(true, u64::MAX), k: -13 });
    assert!(matches!(echoed.item, Item::Pair(true, u64::MAX)) && echoed.k == -13);
    println!("{} {} {} {}", check(Item::Pair(true, u64::MAX)), check(Item::Count(usize::MAX)), check(Item::Signed(-9)), check(Item::Empty));
}
