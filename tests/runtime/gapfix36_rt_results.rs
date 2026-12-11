fn main() {
    let fold = sol::fold(27);
    assert_eq!(fold.summary.total, 1);
    assert_eq!(fold.summary.last, Some(27));
    assert!(matches!(fold.seen.as_slice(), [sol::Seen::Kept(27)]));
    let scores = sol::scores(9, -3.25);
    assert_eq!(scores.len(), 1);
    assert_eq!((scores[0].cell, scores[0].score), (9, -3.25));
    println!("ok");
}
