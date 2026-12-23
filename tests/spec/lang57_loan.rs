fn main() {
    let make = |upload: Option<&str>| sol::Attachment {
        id: String::new(), upload_id: upload.map(String::from), scene: sol::Scene { ms: 7 },
    };
    let session = sol::Session {
        file: make(None),
        pending: vec![make(None), make(Some("")), make(Some("abc")), make(Some("abc"))],
        queue: vec![sol::Batch { attachments: vec![] }, sol::Batch {
            attachments: vec![make(Some("abc")), make(Some("other"))],
        }],
        archived: Some(sol::Batch { attachments: vec![make(Some("saved"))] }),
        turns: vec![sol::Batch { attachments: vec![make(Some("turn"))] }],
    };
    assert!(std::ptr::eq(sol::borrowed(&session).unwrap(), &session.file));
    for (key, file) in [("", &session.pending[1]), ("abc", &session.pending[2]), ("other", &session.queue[1].attachments[1]), ("turn", &session.turns[0].attachments[0]), ("saved", &session.archived.as_ref().unwrap().attachments[0])] {
        assert!(std::ptr::eq(sol::uploaded(&session, key).unwrap(), file));
    }
    assert!(sol::uploaded(&session, "missing").is_none());
    assert_eq!(sol::owned("abc", true).unwrap().id, "abc");
    assert!(sol::owned("", false).is_none());
    assert!(sol::first(&session.queue[0]).is_none());
    let batch = &session.queue[1];
    assert!(std::ptr::eq(sol::first(batch).unwrap(), &batch.attachments[0]));
    assert!(sol::second(&session.turns[0]).is_none());
    assert!(std::ptr::eq(sol::second(batch).unwrap(), &batch.attachments[1]));
    let holder = sol::Holder { item: sol::Tagged { name: "tag".into(), n: u32::MAX } };
    assert!(std::ptr::eq(sol::tagged(&holder).unwrap(), &holder.item));
    println!("ok");
}
