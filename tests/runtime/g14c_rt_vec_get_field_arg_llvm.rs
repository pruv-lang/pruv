use sol::pruv_elements as pe;
use sol::pruv_owned::{PruvOwned, PruvText};

// LLVM host driver: until GAPFIX-14c stage A the --rust-bindings wrapper takes record Vec parameters in the element
// layout (`&PruvOwned<pruv_elements::Person>`); the Rust backend driver g14c_rt_vec_get_field_arg.rs is hand Rust.
fn main() {
    let mut access = PruvOwned::with_capacity(1);
    access.push(PruvText::from("lair"));
    let mut people = PruvOwned::with_capacity(1);
    people.push(pe::Person { name: PruvText::from("p"), access });
    let mut runs = PruvOwned::with_capacity(2);
    runs.push(7u64);
    runs.push(8u64);
    let mut holds = PruvOwned::with_capacity(1);
    holds.push(pe::Hold { session: PruvText::from("s"), runs });
    println!("{} {} {} {}", sol::person_has(&people, "lair"), sol::person_has(&people, "x"), sol::held(&holds, 7), sol::held(&holds, 8));
}
