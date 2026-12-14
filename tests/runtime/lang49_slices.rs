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
    let events = vec![
        sol::Event { name: "first".into(), n: 10, note: None, used: None },
        sol::Event { name: "second".into(), n: -4, note: Some("note".into()), used: Some(0.5) },
    ];
    assert_eq!(sol::second_event(&events), -4);
    assert_eq!(sol::event_count(&events[1..]), 1);
    assert_eq!(sol::empty_tail(&events), 0);
    assert_eq!(sol::empty_tail(&[]), 0);
    assert_eq!(events[1].note.as_deref(), Some("note"));
    let words = vec!["a".into(), "한글".into(), "".into()];
    assert_eq!(sol::first_text(&words), 1);
    assert_eq!(sol::second_len(&words), 6);
    assert_eq!(sol::second_len(&words[1..]), 0);
    assert_eq!(sol::mixed(Peer { name: "p".into(), n: 1 }, &words[1..]), 6);
    assert_eq!(words[1], "한글");
    assert!(sol::matches_first(&words));
    assert!(!sol::matches_first(&words[1..]));
    let many = vec!["many".to_owned(); 33];
    assert_eq!(sol::mixed(Peer { name: "heap".into(), n: 2 }, &many), 4);
    assert_eq!(many[32], "many");
    assert_eq!(sol::known_count(&words[1..]), 2);
    let runs = [sol::Run { start: 1, end: 7 }, sol::Run { start: 9, end: 12 }];
    assert_eq!(sol::run_count(&runs[1..]), 1);
    assert_eq!(sol::run_count(&[]), 0);
    let activity = [sol::Activity { title: "end".into(), suggestions: words.clone() }];
    assert_eq!(sol::count(&activity), 1);
    assert_eq!(activity[0].suggestions[1], "한글");
    let sessions = [sol::Session { turns: vec![] }, sol::Session { turns: words }];
    assert_eq!(sol::turn_count(&sessions[1..]), 3);
    assert_eq!(sessions[1].turns[0], "a");
}
