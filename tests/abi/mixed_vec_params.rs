#[allow(dead_code)]
mod sol;
use sol::{pruv_elements::{Gate, Row}, pruv_owned::PruvOwned};

fn main() {
    let mut ids = PruvOwned::with_capacity(3);
    ids.push(PruvOwned::from_slice(b"blue"));
    let id_slots = ids.as_slice().as_ptr().cast::<u8>();
    let blue = ids.as_slice()[0].as_slice().as_ptr();
    let mut rows = PruvOwned::with_capacity(2);
    rows.push(Row { id: PruvOwned::from_slice(b"red"), n: 17 });
    let row_slots = rows.as_slice().as_ptr();
    let red = rows.as_slice()[0].id.as_slice().as_ptr();

    let rows = sol::keep(rows, &ids);
    let rows = sol::reverse(&ids, rows);
    assert_eq!(rows.as_slice().as_ptr(), row_slots);
    let row = &rows.as_slice()[0];
    assert_eq!(row.id.as_slice().as_ptr(), red);
    assert_eq!((row.id.as_slice(), row.n), (&b"red"[..], 17));

    let strings = [String::from("first"), String::from("last")];
    assert_eq!(sol::read_rows(&rows, &strings), 3);
    let selected = sol::select_rows(&rows, &strings);
    assert_eq!(selected.as_slice()[0].id.as_slice(), b"selected");
    assert_eq!(selected.as_slice()[0].n, 17);
    drop(selected);
    let gate = Gate { at: 9, spoken: PruvOwned::from_slice(b"ok") };
    assert_eq!(sol::gate_read(&gate, &strings), 4);
    assert_eq!(sol::gate_take(gate, &ids), 3);
    assert_eq!(sol::scalar(PruvOwned::from_slice(&[7, 8]), &ids), 3);

    assert!(sol::with_view(PruvOwned::with_capacity(0), &ids, "blue"));
    assert_eq!(sol::with_inout(PruvOwned::with_capacity(0), &ids, &mut [0, 1]), 3);
    let out = sol::keep_ids(rows, ids, true);
    assert_eq!(out, ["blue"]);
    assert_eq!(out[0].as_ptr(), blue);
    if std::mem::size_of::<String>() == 24 && std::mem::align_of::<String>() == 8 {
        assert_eq!(out.as_ptr().cast::<u8>(), id_slots);
    }
}
