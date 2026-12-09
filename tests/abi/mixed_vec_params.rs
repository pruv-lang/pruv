#[allow(dead_code)]
mod sol;
use sol::{pruv_owned::PruvOwned, Gate, Row};

fn main() {
    let mut ids = PruvOwned::with_capacity(3);
    ids.push(PruvOwned::from_str("blue"));
    let id_slots = ids.as_slice().as_ptr().cast::<u8>();
    let blue = ids.as_slice()[0].as_slice().as_ptr();
    let rows = vec![Row { id: "red".to_string(), n: 17 }];
    let red = rows[0].id.as_ptr();

    let rows = sol::keep(rows, &ids);
    let rows = sol::reverse(&ids, rows);
    let row = &rows[0];
    assert_eq!(row.id.as_bytes().as_ptr(), red);
    assert_eq!((row.id.as_bytes(), row.n), (&b"red"[..], 17));

    let strings = [String::from("first"), String::from("last")];
    assert_eq!(sol::read_rows(&rows, &strings), 3);
    let selected = sol::select_rows(&rows, &strings);
    assert_eq!(selected[0].id, "selected");
    assert_eq!(selected[0].n, 17);
    drop(selected);
    let gate = Gate { at: 9, spoken: b"ok".to_vec() };
    assert_eq!(sol::gate_read(&gate, &strings), 4);
    assert_eq!(sol::gate_take(gate, &ids), 3);
    assert_eq!(sol::scalar(PruvOwned::from_slice(&[7, 8]), &ids), 3);

    assert!(sol::with_view(Vec::new(), &ids, "blue"));
    assert_eq!(sol::with_inout(Vec::new(), &ids, &mut [0, 1]), 3);
    let out = sol::keep_ids(rows, ids, true);
    assert_eq!(out, ["blue"]);
    assert_eq!(out[0].as_ptr(), blue);
    if std::mem::size_of::<String>() == 24 && std::mem::align_of::<String>() == 8 {
        assert_eq!(out.as_ptr().cast::<u8>(), id_slots);
    }
}
