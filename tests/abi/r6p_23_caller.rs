mod sol;
use sol::pruv_elements::{Choice, Entry, Indices, PruvOption, Totals};
use sol::pruv_owned::PruvOwned;

fn main() {
    assert!(matches!(sol::selected(i32::MIN), Choice::Count(PruvOption::Some(i32::MIN))));
    let entry = Entry { total: PruvOption::Some(u64::MAX) };
    assert_eq!(sol::total(&entry), u64::MAX);
    assert_eq!(sol::choice(&Choice::Count(PruvOption::Some(i32::MIN))), i32::MIN);
    assert!(matches!(sol::next(&PruvOption::Some(usize::MAX)), PruvOption::Some(usize::MAX)));
    assert!(matches!(sol::next(&PruvOption::None), PruvOption::None));
    assert_eq!(sol::second(&PruvOwned::from_slice(&[0, u32::MAX])), u32::MAX);
    assert!(matches!(sol::count(&PruvOption::Some(u32::MAX)), PruvOption::Some(u32::MAX)));
    let values = PruvOwned::from_slice(&[u64::MAX]);
    let data = values.as_slice().as_ptr();
    let totals = sol::totals(Totals { values });
    assert_eq!(totals.values.as_slice().as_ptr(), data);
    assert_eq!(totals.values.as_slice(), &[u64::MAX]);
    let indices = sol::indices(Indices::List(PruvOwned::from_slice(&[usize::MAX])));
    assert!(matches!(indices, Indices::List(v) if v.as_slice() == [usize::MAX]));
    let keys = sol::keys();
    let data = keys.as_slice().as_ptr();
    let moved = sol::keep(keys);
    assert_eq!(moved.as_slice(), &[usize::MAX]);
    assert_eq!(moved.as_slice().as_ptr(), data);
}
