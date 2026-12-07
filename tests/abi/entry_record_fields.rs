#[allow(dead_code)]
mod sol;
use sol::{pruv_elements::{Gate, Mode, PruvOption, Req}, pruv_owned::PruvOwned};

fn main() {
    let r = Req {
        mode: PruvOption::Some(Mode::Slow),
        who: PruvOption::Some(PruvOwned::from_slice(b"who")),
        n: 23,
    };
    let r = sol::req_keep(r);
    assert_eq!(sol::req_read(&r), 23);
    assert!(matches!(r.mode, PruvOption::Some(Mode::Slow)));
    assert!(matches!(r.who, PruvOption::Some(ref who) if who.as_slice() == b"who"));

    let g = Gate { at: 5, hits: 7, spoken: PruvOwned::from_slice(&[255, 0]) };
    let ptr = g.spoken.as_slice().as_ptr();
    assert_eq!(sol::gate_read(&g), 2);
    let g = sol::gate_keep(g);
    assert_eq!((g.at, g.hits), (5, 7));
    let bytes: Vec<u8> = g.spoken;
    assert_eq!(bytes, [255, 0]);
    assert_eq!(bytes.as_ptr(), ptr);
    assert_eq!(sol::gate_make().spoken, [255; 3]);

    let c = sol::change(17);
    assert!(c.ok);
    assert_eq!(c.target.name.as_slice(), b"abc");
    assert_eq!(sol::change_read(&c), 3);
    assert_eq!(sol::change_take(c), 17);
}
