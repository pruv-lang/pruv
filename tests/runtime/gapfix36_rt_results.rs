fn main() {
    let fold = sol::fold(27);
    assert_eq!(fold.summary.total, 1);
    assert_eq!(fold.summary.last, Some(27));
    assert!(matches!(fold.seen.as_slice(), [sol::Seen::Kept(27)]));
    let scores = sol::scores(9, -3.25);
    assert_eq!(scores.len(), 1);
    assert_eq!((scores[0].cell, scores[0].score), (9, -3.25));
    assert!(sol::review(false, 7).is_none());
    let review = sol::review(true, 7).unwrap();
    assert_eq!((review.counts.pass, review.counts.fail, review.counts.pending), (7, 2, 3));
    assert_eq!(review.url, "url");
    assert_eq!(review.folder, None);
    assert_eq!(review.checks.len(), 1);
    assert_eq!(review.checks[0].name, "build");
    assert_eq!(review.checks[0].job_id.as_deref(), Some("job"));
    let direct = sol::review_data(11);
    assert_eq!((direct.counts.pass, direct.checks[0].job_id.as_deref()), (11, Some("job")));
    let tail = sol::log_tail("tail", 19);
    assert_eq!((tail.text.as_str(), tail.dropped), ("tail", 19));
    let view = sol::View {
        topics: sol::Topics { ids: vec!["one".into(), "two".into()], tail: 11 },
        extras: vec!["other".into()],
    };
    assert_eq!(sol::topic_count(&view), 2);
    let mut optional = sol::OptionalView { topics: None, extras: vec!["fallback".into()], counts: sol::Counts { pass: 1, fail: 0, pending: 0 } };
    assert_eq!(sol::optional_count(&optional), 1);
    optional.topics = Some(sol::Topics { ids: vec!["a".into(), "b".into()], tail: 5 });
    assert_eq!(sol::optional_count(&optional), 2);
    println!("ok");
}
