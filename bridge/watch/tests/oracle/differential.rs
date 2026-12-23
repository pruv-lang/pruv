use super::*;
fn normalized(mut b: Batch) -> Batch {
    if let Some(names) = &mut b.names {
        let mut parts: Vec<_> = names.split(|c| *c == 0).collect();
        parts.sort_unstable();
        *names = parts.join(&0);
    }
    b
}

#[test]
fn matrix() {
    let paths: &[&[u8]] = &[
        b"a",
        b"a",
        b"b",
        b"c",
        b".git",
        b".git/a",
        b"tmp",
        b"tmp/x",
        b"tmp\\x",
        b"a/.b/c",
        b"x\\.b\\c",
        b"tmp/.x.lock",
        b"file.lock",
        b"x/",
        b"/",
        b"a//b",
        b"x\\",
        "한글/🍐".as_bytes(),
        "숨김/文".as_bytes(),
        b"",
        b"\xff",
        b"\xc0\x80",
        b"z\xed\xa0\x80",
    ];
    let now = Instant::now();
    for bits in 0..256 {
        let on = |flag| bits & flag != 0;
        let r = Rules {
            hide_dot: on(1),
            hide_components: if on(2) {
                [
                    Box::from(&b"tmp"[..]),
                    Box::from("숨김".as_bytes()),
                    Box::from(&b""[..]),
                ]
                .into()
            } else {
                Default::default()
            },
            ignore_suffixes: if on(4) {
                vec![Box::from(&b".lock"[..]), Box::from(&b"\x90"[..])]
            } else {
                vec![]
            },
            names: on(8).then(|| paths.iter().step_by(2).map(|s| Box::from(*s)).collect()),
        };
        for max_names in [0, 1, 2, 3, 10000, u32::MAX] {
            let o = Options {
                recursive: on(16),
                count_only: on(32),
                window: if on(64) {
                    Duration::MAX
                } else {
                    Duration::from_millis(31)
                },
                trailing: on(128),
                max_names,
            };
            let mut old = oracle::Batcher::new(o.clone(), r.clone());
            let mut new = batch::Batcher::new(o.clone(), r.clone());
            for (i, p) in paths.iter().enumerate() {
                for win in [false, true] {
                    assert_eq!(
                        oracle::code(p, &o, &r, win),
                        policy::decide(
                            &r,
                            p,
                            win,
                            o.recursive,
                            r.names.is_some(),
                            r.hide_dot,
                            !r.hide_components.is_empty(),
                            false,
                            &[],
                            r.ignore_suffixes.len() as i64
                        ),
                        "{bits} {p:?}"
                    );
                }
                let t = now + Duration::from_millis(i as u64);
                old.ingest(Event::Name(p.to_vec()), t);
                new.ingest(Event::Name(p.to_vec()), t);
                assert_eq!(old.deadline(), new.deadline());
                if i == 3 || i == 18 {
                    assert_eq!(normalized(old.take()), normalized(new.take()));
                }
                if i == 6 {
                    old.inflight = false;
                    new.inflight = false;
                    assert_eq!(old.deadline(), new.deadline());
                }
            }
            old.ingest(Event::Overflow, now);
            new.ingest(Event::Overflow, now);
            assert_eq!(old.take(), new.take());
            for reason in [Reason::Deleted, Reason::Error, Reason::Limit] {
                old.ingest(Event::Nameless, now);
                new.ingest(Event::Nameless, now);
                old.stop(reason, now);
                new.stop(reason, now);
                assert_eq!(old.deadline(), new.deadline());
                assert_eq!(old.take(), new.take());
            }
        }
    }
}

#[test]
fn limits() {
    assert_eq!(policy::bump(u32::MAX), u32::MAX);
    assert_eq!(policy::bump(u32::MAX - 1), u32::MAX);
    assert_eq!(policy::next_id(u64::MAX), 0);
    for seconds in [0, 1, 4294967, 4294968, u64::MAX] {
        for nanos in [0, 1, 999999, 1000000, 999999999] {
            let d = Duration::new(seconds, nanos);
            assert_eq!(
                policy::wait_ms(seconds, nanos),
                d.as_nanos().div_ceil(1000000).min(4294967294) as u32
            );
        }
    }
}

#[test]
#[ignore = "release-only alternating ingest measurement"]
fn speed() {
    use std::hint::black_box;
    let now = Instant::now();
    for mode in 0..3 {
        let o = Options {
            recursive: true,
            count_only: mode == 1,
            ..Default::default()
        };
        let r = if mode == 2 {
            Rules {
                hide_dot: true,
                hide_components: [Box::from(&b"tmp"[..])].into(),
                ignore_suffixes: vec![Box::from(&b".lock"[..])],
                ..Default::default()
            }
        } else {
            Rules::default()
        };
        let paths = [
            "src/one.rs",
            "tmp/x",
            "lib/二/three.rs",
            "a.lock",
            "a/.hidden",
            "doc/readme.md",
            "file",
        ];
        macro_rules! run {
            ($module:ident) => {{
                let mut b = $module::Batcher::new(o.clone(), r.clone());
                let events: Vec<_> = paths
                    .iter()
                    .cycle()
                    .take(200000)
                    .map(|p| Event::Name(p.as_bytes().to_vec()))
                    .collect();
                let start = Instant::now();
                for e in events {
                    b.ingest(black_box(e), now);
                }
                black_box(&b);
                start.elapsed().as_nanos() / 200
            }};
        }
        for i in 0..23 {
            let (a, b) = if i % 2 == 0 {
                (run!(oracle), run!(batch))
            } else {
                let b = run!(batch);
                (run!(oracle), b)
            };
            if i > 1 {
                println!("ingest {mode} {a} {b}");
            }
        }
    }
}

#[test]
fn platform_rules() {
    for flags in 0..=255 {
        let has = |bit| flags & bit != 0;
        let head = if has(0x10) {
            0
        } else if has(0x20) {
            1
        } else if has(15) && !has(128) {
            2
        } else {
            3
        };
        assert_eq!(policy::mac_record(flags as u32), head);
        let expected = if has(1) {
            if has(4) {
                1
            } else if !has(2) {
                2
            } else {
                0
            }
        } else if has(8) {
            5
        } else if has(4) {
            3
        } else {
            4
        };
        assert_eq!(
            policy::linux_record(has(1), has(2), has(4), has(8)),
            expected
        );
        let due = if has(1) {
            0
        } else if has(2) {
            1
        } else if !has(4) {
            0
        } else if has(8) {
            1
        } else {
            2
        };
        assert_eq!(policy::due(has(1), has(2), has(4), has(8)), due);
    }
    for remaining in 0..35 {
        for size in 0..35 {
            assert_eq!(
                policy::windows_payload(remaining, size),
                size % 2 == 0 && size + 12 <= remaining
            );
            for next in 0..35 {
                assert_eq!(
                    policy::windows_step(remaining, size, next),
                    if next == 0 {
                        0
                    } else if next < 12 + size || next > remaining {
                        2
                    } else {
                        1
                    }
                );
            }
        }
    }
    for path in ["a\\文\\b", "a/b", "", "x\\\\y"] {
        let mut name = path.as_bytes().to_vec();
        policy::windows_name(&mut name);
        assert_eq!(name, path.replace('\\', "/").as_bytes());
    }
    assert_eq!(policy::linux_join(b"/", b"tmp"), b"/tmp");
    assert_eq!(policy::linux_join(b"tmp", b"\xff"), b"tmp/\xff");
    assert_eq!(policy::linux_join(b"", b"x"), b"x");
}

#[test]
fn service_and_backend_oracles() {
    let now = Instant::now();
    let mut slots = Vec::new();
    for closed in [true, false] {
        for ready in [true, false] {
            for at in [
                None,
                Some(now),
                Some(now + Duration::from_secs(3)),
                Some(now + Duration::from_secs(1)),
            ] {
                slots.push((closed, ready, at));
            }
            for inflight in [true, false] {
                for accepted in [Ok(true), Ok(false), Err(())] {
                    for terminal in [true, false] {
                        let action = policy::dispatch(closed, ready);
                        let result = (action != 0).then(|| {
                            (
                                action == 1,
                                policy::after_send(
                                    if action == 2 {
                                        policy::in_flight(true, false)
                                    } else {
                                        inflight
                                    },
                                    matches!(accepted, Ok(true)),
                                ),
                                policy::close_after(terminal, accepted.is_err()),
                            )
                        });
                        assert_eq!(
                            oracle::send(closed, ready, inflight, accepted, terminal),
                            result
                        );
                    }
                }
            }
        }
        for event in [
            Event::Ready,
            Event::Stop(Reason::Deleted),
            Event::Nameless,
            Event::Overflow,
            Event::Name(vec![]),
        ] {
            let action = policy::route(
                closed,
                matches!(event, Event::Ready),
                matches!(event, Event::Stop(_)),
            );
            assert_eq!(
                oracle::service_event(closed, event),
                [None, Some("ready"), Some("release"), Some("ingest")][action as usize]
            );
        }
    }
    let mut due = Vec::new();
    let mut deadline = None;
    for (id, &(closed, ready, at)) in slots.iter().enumerate() {
        match policy::due(closed, ready, at.is_some(), at.is_some_and(|d| d <= now)) {
            1 => due.push(id),
            2 if policy::earlier(
                deadline.is_some(),
                deadline.is_some_and(|d| at.unwrap() < d),
            ) =>
            {
                deadline = at
            }
            _ => (),
        }
    }
    assert_eq!(oracle::schedule(&slots, now), (due, deadline));
    for path in ["/", "/a", "/a/b", "/a/b/c", "/a/bb", "/c"] {
        let root = Path::new("/a/b");
        let path = Path::new(path);
        for flag in [128, 129, 143] {
            let action = policy::mac_mount(root.starts_with(path), path.starts_with(root), flag);
            assert_eq!(
                oracle::mount(root, path, flag),
                [None, Some(Kind::Stopped), Some(Kind::Rescan)][action as usize]
            );
        }
    }
    for stage in 0..=2 {
        for code in 1..=5 {
            let old = match oracle::walk_error(stage, code) {
                None => 0,
                Some(Event::Stop(Reason::Limit)) => 1,
                Some(Event::Stop(Reason::Error)) => 2,
                Some(Event::Nameless) => 3,
                _ => unreachable!(),
            };
            assert_eq!(old, policy::linux_failure(stage, code));
        }
    }
}

#[cfg(unix)]
#[test]
fn native_paths() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    for base in ["", "/", "/a", "a", "a/", "a/b", "a/bc", "한글"] {
        for child in ["", "/tmp", "/", "tmp", "한글", "a", "a/b"] {
            assert_eq!(
                policy::linux_join(base.as_bytes(), child.as_bytes()),
                Path::new(base).join(child).as_os_str().as_bytes()
            );
        }
    }
    for path in ["", "a", "a/b", "a/b/c", "a/bc", "é/a"] {
        for prefix in ["", "a", "a/b", "a/b/c", "é"] {
            assert_eq!(
                policy::subtree(path.as_bytes(), prefix.as_bytes()),
                Path::new(path).starts_with(prefix)
            );
        }
    }
    assert_eq!(
        policy::linux_join(b"/a", b"\xff"),
        Path::new("/a")
            .join(OsStr::from_bytes(b"\xff"))
            .as_os_str()
            .as_bytes()
    );
}

#[test]
fn platform_flags() {
    for bits in 0..4096u32 {
        for below in [true, false] {
            for root in [true, false] {
                let old = if !below {
                    0
                } else if root {
                    if bits & 0xa00 != 0 {
                        2
                    } else {
                        0
                    }
                } else {
                    1
                };
                assert_eq!(policy::mac_path(below, root, bits), old);
            }
        }
        let flags = (bits << 6) | ((bits & 1) << 30);
        let moved = flags & 0x800 != 0;
        let removed = flags & (0x400 | 0x800 | 0x2000 | 0x8000) != 0;
        for root in [true, false] {
            for file in [true, false] {
                assert_eq!(
                    policy::linux_event(flags, root, file),
                    policy::linux_record(removed, moved, root, file)
                );
            }
        }
        for recursive in [true, false] {
            let dir = recursive && flags & 0x40000000 != 0;
            assert_eq!(
                policy::linux_enqueue(recursive, flags),
                dir && flags & (0x80 | 0x100) != 0
            );
            assert_eq!(
                policy::linux_detach(recursive, flags),
                dir && flags & (0x40 | 0x200) != 0
            );
            assert_eq!(
                policy::linux_scan(recursive, false, policy::linux_loss(flags)),
                recursive && flags & 0x4000 != 0
            );
        }
    }
    for err in [0, 258, 1022, u32::MAX] {
        for ok in [false, true] {
            assert_eq!(policy::windows_timeout(!ok, err, 258), !ok && err == 258);
        }
        assert_eq!(policy::windows_retry(err, 1022), err == 1022);
    }
}

#[test]
fn registration_and_read_failures() {
    for code in 1..=5 {
        assert_eq!(policy::linux_register(code), i64::from(code == 4));
    }
    for draining in [false, true] {
        assert_eq!(policy::linux_collect(draining, false), 0);
        assert_eq!(
            policy::linux_collect(draining, true),
            if draining { 1 } else { 2 }
        );
    }
}

#[test]
fn one_component() {
    for key in ["", "tmp", "제외"] {
        let rules = Rules {
            hide_components: [Box::from(key.as_bytes())].into(),
            ..Rules::default()
        };
        let options = Options {
            recursive: true,
            ..Options::default()
        };
        let mut a = oracle::Batcher::new(options.clone(), rules.clone());
        let mut b = batch::Batcher::new(options, rules);
        let now = Instant::now();
        for path in ["/f", "tmp/f", "제외/f", "x/tmp/f", "tmp", "xtmp/f", "a//b"] {
            a.ingest(Event::Name(path.as_bytes().to_vec()), now);
            b.ingest(Event::Name(path.as_bytes().to_vec()), now);
        }
        assert_eq!(normalized(a.take()), normalized(b.take()));
    }
}
