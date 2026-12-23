#[allow(dead_code)]
mod sol;
use sol::{Gate, Mode, Req};

fn main() {
    let r = Req {
        mode: Some(Mode::Slow),
        who: Some("who".to_string()),
        n: 23,
    };
    let r = sol::req_keep(r);
    assert_eq!(sol::req_read(&r), 23);
    assert!(matches!(r.mode, Some(Mode::Slow)));
    assert!(matches!(r.who, Some(ref who) if who == "who"));

    let g = Gate { at: 5, hits: 7, spoken: vec![255, 0] };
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
    assert_eq!(c.target.name, "abc");
    assert_eq!(sol::change_read(&c), 3);
    assert_eq!(sol::change_take(c), 17);
}
