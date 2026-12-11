fn main() {
    #[derive(Clone)]
    struct Step { model: String }
    let mut hand = vec![Step { model: "first".into() }];
    let mut tail = vec![Step { model: "second".into() }];
    hand.extend_from_slice(&tail);
    tail.truncate(0);
    let mut counts = Vec::new();
    counts.extend_from_slice(&[17]);
    let expected = hand[0].model == "first" && hand[1].model == "second" && counts[0] == 17;
    let models = |value: &str| sol::Step { model: value.to_string() };
    let tail = vec![models("second")];
    let actual_order = sol::append_records(vec![models("first")], &tail);
    drop(tail);
    assert_eq!(actual_order[0].model, hand[0].model);
    assert_eq!(actual_order[1].model, hand[1].model);
    let actual = sol::check();
    assert_eq!(actual, expected);
    println!("{}", actual);
}
