fn names(items: &[sol::Item]) -> Vec<&str> {
    items.iter().map(|item| item.name.as_str()).collect()
}

// Net transfers counted by the LLVM harness:
// Taken: old route, item and mode strings, page title, note, item vector and name,
// and the original and unused row vectors with one name each (11).
// Adopted: new route, document title, log, item and mode strings, unit, page title and note (8).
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
    if std::env::args().nth(1).as_deref() == Some("requires") {
        state.page.plan.items.resize_with(1000, || item(""));
        let _ = sol::apply_page(&mut state, vec![item("taken")], false);
        panic!("invalid page returned");
    }
    // The LLVM inout String binding adds a public PruvOwned::into_string helper.
    // Check the entry signatures on both backends without comparing helper methods.
    let _: fn(&mut sol::Plain) -> bool = sol::mark;
    let _: fn(&mut sol::Page, bool) -> bool = sol::retitle;
    let _: fn(&mut sol::State, Vec<sol::Item>, bool) -> Result<i64, i64> = sol::apply_page;
    let _: fn(&mut sol::Router, bool) -> i64 = sol::visit;
    let _: fn(&mut sol::Document, &mut String, bool) -> bool = sol::save;
    let _: fn(&mut sol::Selection, bool) = sol::select;
    let _: fn(&mut sol::Batch, i64) = sol::refill;
    let _: fn(&mut sol::Sample, f64) -> f64 = sol::measure;
    check_children();
    let failed = std::process::Command::new(std::env::current_exe().unwrap())
        .arg("requires").output().unwrap();
    let diagnostic = String::from_utf8_lossy(&failed.stderr);
    assert_eq!(failed.status.code(), Some(101), "{}", diagnostic);
    assert!(diagnostic.contains("requires violated: crate::apply_page"), "{}", diagnostic);
    assert!(failed.stdout.is_empty(), "the first body statement printed a length");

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

    assert!(!sol::retitle(&mut state.page, true));
    assert_eq!(state.page.plan.title, "replaced");
    assert_eq!(names(&state.page.plan.items), ["α", "added", "added"]);
    assert!(sol::retitle(&mut state.page, false));
    assert!(state.page.plan.items.is_empty());
    assert_eq!(state.page.note.as_deref(), Some("done"));
}

fn check_children() {
    let mut router = sol::Router {
        flags: sol::Seen { seen: false },
        route: Some(sol::Route { user: "first".into(), port: 49152 }),
    };
    assert_eq!(sol::visit(&mut router, false), 49152);
    assert!(router.flags.seen);
    assert_eq!(router.route.as_ref().unwrap().user, "first");
    assert_eq!(sol::visit(&mut router, true), -1);
    assert!(router.route.is_none());
    assert_eq!(sol::visit(&mut router, false), 0);
    assert_eq!(sol::visit(&mut router, false), 65535);
    assert_eq!(router.route.unwrap().user, "next");

    let mut doc = sol::Document { text: sol::Text { title: String::new(), data: vec![0, 7] } };
    let mut log = String::new();
    assert!(!sol::save(&mut doc, &mut log, true));
    assert_eq!(doc.text.title, "edited");
    assert_eq!(doc.text.data, [0, 7]);
    assert_eq!(log, "saved");
    log.pop();
    assert!(sol::save(&mut doc, &mut log, false));
    assert_eq!(doc.text.data, [255, 7]);
    assert_eq!(log, "saved");

    let mut s = sol::Selection { choice: sol::Choice {
        item: Some(sol::Item { name: "old".into() }),
        tag: sol::Tag::Hot, mode: sol::Mode::Text("old".into()),
    }};
    sol::select(&mut s, false);
    assert!(s.choice.item.is_none());
    assert!(matches!(s.choice.tag, sol::Tag::Cold));
    assert!(matches!(s.choice.mode, sol::Mode::Idle));
    for keep in [false, true] {
        sol::select(&mut s, keep);
        assert_eq!(s.choice.item.as_ref().unwrap().name, "new");
        assert!(matches!(s.choice.tag, sol::Tag::Hot));
        assert!(matches!(&s.choice.mode, sol::Mode::Text(t) if t == "text"));
    }

    let mut batch = sol::Batch { lists: sol::Lists {
        ids: vec![], labels: vec![], bits: None, numbers: vec![],
    }};
    for step in [1, 2, 3] {
        sol::refill(&mut batch, step);
        sol::refill(&mut batch, 0);
        let l = &batch.lists;
        if step == 2 {
            assert_eq!(l.ids, [-9]);
            assert_eq!(l.labels, ["β"]);
            assert_eq!(l.bits, Some(vec![true]));
            assert_eq!(l.numbers.len(), 1);
            assert_eq!(l.numbers[0].n, 71);
        } else {
            assert!(l.ids.is_empty() && l.labels.is_empty() && l.numbers.is_empty());
            assert_eq!(l.bits, if step == 1 { Some(vec![]) } else { None });
        }
    }

    let mut sample = sol::Sample {
        reading: sol::Reading { value: -0.0, unit: String::new() },
        widths: sol::Widths { byte: 0, port: 1, offset: 2 },
    };
    assert_eq!(sol::measure(&mut sample, 1.25).to_bits(), (-0.0f64).to_bits());
    assert_eq!(sample.reading.value, 1.25);
    assert_eq!(sample.reading.unit, "ms");
    assert_eq!((sample.widths.byte, sample.widths.port, sample.widths.offset), (255, 65535, -123));
}
