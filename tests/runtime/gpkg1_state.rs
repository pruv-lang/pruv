fn names(items: &[sol::Item]) -> Vec<&str> {
    items.iter().map(|item| item.name.as_str()).collect()
}

fn main() {
    let mut plain = sol::Plain { flags: sol::Flags { seen: false, count: 42 } };
    assert!(!sol::mark(&mut plain));
    assert!(sol::mark(&mut plain));
    assert_eq!(plain.flags.count, 42);

    let item = |name: &str| sol::Item { name: name.into() };
    let mut state = sol::State {
        page: sol::Page {
            plan: sol::Plan { title: "before".into(), items: vec![item("α")] },
            note: Some("discard".into()),
        },
        rows: vec![item("original")],
        flags: sol::Flags { seen: false, count: 9 },
        status: None,
    };
    assert_eq!(sol::apply_page(&mut state, vec![item("unused")], true), Err(-3));
    assert_eq!(state.page.plan.title, "changed");
    assert_eq!(names(&state.page.plan.items), ["α", "added"]);
    assert_eq!(state.page.note, None);
    assert_eq!(state.status, Some(7));
    assert_eq!(names(&state.rows), ["original"]);
    assert!(!state.flags.seen);

    assert_eq!(sol::apply_page(&mut state, vec![item("one"), item("two")], false), Ok(2));
    assert_eq!(names(&state.page.plan.items), ["α", "added", "added"]);
    assert_eq!(state.page.note.as_deref(), Some("done"));
    assert_eq!(state.status, None);
    assert_eq!(names(&state.rows), ["one", "two"]);
    assert!(state.flags.seen);
    assert_eq!(state.flags.count, 9);
    println!("{} {}", state.page.plan.items.len(), state.rows.len());

    assert!(!sol::retitle(&mut state.page, true));
    assert_eq!(state.page.plan.title, "replaced");
    assert_eq!(names(&state.page.plan.items), ["α", "added", "added"]);
    assert!(sol::retitle(&mut state.page, false));
    assert!(state.page.plan.items.is_empty());
    assert_eq!(state.page.note.as_deref(), Some("done"));
}
