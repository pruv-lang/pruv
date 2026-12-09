mod sol;
use sol::{Choice, Entry, Indices, Totals};
use sol::pruv_owned::PruvOwned;

fn main() {
    assert!(matches!(sol::selected(i32::MIN), Choice::Count(Some(i32::MIN))));
    let entry = Entry { total: Some(u64::MAX) };
    assert_eq!(sol::total(entry), u64::MAX);
    assert_eq!(sol::choice(Choice::Count(Some(i32::MIN))), i32::MIN);
    assert!(matches!(sol::next(Some(usize::MAX)), Some(usize::MAX)));
    assert!(matches!(sol::next(None), None));
    assert_eq!(sol::second(&PruvOwned::from_slice(&[0, u32::MAX])), u32::MAX);
    assert!(matches!(sol::count(Some(u32::MAX)), Some(u32::MAX)));
    let values = vec![u64::MAX];
    let data = values.as_slice().as_ptr();
    let totals = sol::totals(Totals { values });
    assert_eq!(totals.values.as_slice().as_ptr(), data);
    assert_eq!(totals.values.as_slice(), &[u64::MAX]);
    let indices = sol::indices(Indices::List(vec![usize::MAX]));
    assert!(matches!(indices, Indices::List(v) if v.as_slice() == [usize::MAX]));
    let keys = sol::keys();
    let data = keys.as_slice().as_ptr();
    let moved = sol::keep(keys);
    assert_eq!(moved.as_slice(), &[usize::MAX]);
    assert_eq!(moved.as_slice().as_ptr(), data);
}
