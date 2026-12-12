fn main() {
    use sol::{Column, Peer, Row, State};
    assert_eq!(sol::width(&[]), -1);
    for hidden in [false, true] {
        let xs = [Column { width: 11, hidden }, Column { width: 2, hidden: false }];
        assert_eq!(sol::width(&xs), if xs[0].hidden { 0 } else { xs[0].width });
    }
    let peers = [Peer { name: "peer".into(), n: 7 }];
    assert_eq!(sol::peers(&peers), peers.len() as i64);
    assert_eq!(sol::number(&peers), 7);
    assert_eq!(sol::borrowed_number(&peers), peers[0].n);
    assert_eq!(sol::empty_name_view(&peers), 0);
    assert_eq!(sol::copied_len(&peers), peers[0].name.len() as i64);
    assert_eq!(peers[0].name, "peer");
    assert!(sol::first(&[State::A, State::B]));
    assert!(!sol::first(&[State::B]));
    assert!(sol::marked(&[Row { state: State::B }]));
    assert!(!sol::marked(&[]));
}
