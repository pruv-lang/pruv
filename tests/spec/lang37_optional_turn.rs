use sol::{Root, SentFrom, Turn};

fn hand(turn: &Option<Turn>) -> i64 {
    match turn.as_ref().map(|t| &t.sent_from) {
        None => 0,
        Some(None) => 1,
        Some(Some(SentFrom::Local)) => 2,
        Some(Some(SentFrom::Ai(Root::Local))) => 3,
        Some(Some(SentFrom::Ai(Root::Remote(id)))) => 4 + id.len() as i64,
    }
}

fn main() {
    for turn in [
        None,
        Some(Turn { sent_from: None }),
        Some(Turn { sent_from: Some(SentFrom::Local) }),
        Some(Turn { sent_from: Some(SentFrom::Ai(Root::Local)) }),
        Some(Turn { sent_from: Some(SentFrom::Ai(Root::Remote("dev".to_owned()))) }),
    ] {
        assert_eq!(sol::turn_score(&turn), hand(&turn));
    }
    assert!(sol::retained_text());
    println!("ok");
}
