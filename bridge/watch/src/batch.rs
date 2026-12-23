use super::*;

pub(super) struct Batcher {
    o: Options,
    r: Rules,
    single: Option<Box<[u8]>>,
    at: Option<Instant>,
    names: HashSet<Vec<u8>>,
    pending: policy::Pending,
    pub(super) inflight: bool,
}

pub(crate) fn suffix(r: &Rules, i: i64, p: &[u8]) -> bool {
    p.ends_with(&r.ignore_suffixes[i as usize])
}
pub(crate) fn listed(r: &Rules, p: &[u8]) -> bool {
    r.names.as_ref().unwrap().contains(p)
}
pub(crate) fn hidden(r: &Rules, p: &[u8]) -> bool {
    r.hide_components.contains(p)
}

fn batch(b: policy::Pending, names: Option<Vec<u8>>) -> Batch {
    Batch {
        kind: [Kind::Names, Kind::Changed, Kind::Rescan, Kind::Stopped][b.kind as usize],
        names,
        count: b.count,
        hidden: b.hidden,
        overflow: b.overflow,
        reason: [
            None,
            Some(Reason::Nameless),
            Some(Reason::OsOverflow),
            Some(Reason::NameCap),
            Some(Reason::Deleted),
            Some(Reason::Limit),
            Some(Reason::Error),
        ][b.reason as usize],
    }
}

impl Batcher {
    pub(super) fn new(o: Options, mut r: Rules) -> Self {
        let single = policy::singleton(r.hide_components.len() as i64).then(|| {
            std::mem::take(&mut r.hide_components)
                .into_iter()
                .next()
                .unwrap()
        });
        Self {
            pending: policy::empty(o.count_only),
            single,
            o,
            r,
            at: None,
            names: HashSet::new(),
            inflight: false,
        }
    }
    pub(super) fn ingest(&mut self, e: Event, now: Instant) {
        let action = match &e {
            Event::Name(p) => policy::decide(
                &self.r,
                p,
                cfg!(windows),
                self.o.recursive,
                self.r.names.is_some(),
                self.r.hide_dot,
                !self.r.hide_components.is_empty(),
                self.single.is_some(),
                self.single.as_deref().unwrap_or_default(),
                self.r.ignore_suffixes.len() as i64,
            ),
            Event::Nameless => 3,
            Event::Overflow => 4,
            _ => unreachable!(),
        };
        match policy::apply(&mut self.pending, action, self.o.count_only) {
            0 => return,
            2 => {
                let Event::Name(p) = e else { unreachable!() };
                self.names.insert(p);
                if policy::insert_done(&mut self.pending, self.names.len() as i64, self.o.max_names)
                {
                    self.names.clear();
                }
            }
            3 => self.names.clear(),
            _ => (),
        }
        if policy::schedule(self.at.is_some(), self.o.trailing) {
            let at = now.checked_add(self.o.window);
            self.at = if policy::window_fallback(at.is_some()) {
                Some(now)
            } else {
                at
            };
        }
    }
    pub(super) fn stop(&mut self, why: Reason, now: Instant) {
        self.names.clear();
        self.pending = policy::stopped(why as i64 + 1);
        self.at = Some(now);
    }
    pub(super) fn deadline(&self) -> Option<Instant> {
        policy::visible(self.inflight).then_some(self.at).flatten()
    }
    pub(super) fn take(&mut self) -> Batch {
        self.at = None;
        self.inflight = policy::in_flight(true, false);
        let b = policy::take_batch(&mut self.pending, self.o.count_only);
        let names = policy::join_names(b.kind).then(|| {
            let capacity = self
                .names
                .iter()
                .fold(0, |total, n| policy::reserve_size(total, n.len() as i64));
            let mut bytes = Vec::with_capacity(capacity as usize);
            for name in self.names.drain() {
                bytes = policy::append_name(bytes, &name);
            }
            bytes
        });
        batch(b, names)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn name(s: &str) -> Event {
        Event::Name(s.as_bytes().to_vec())
    }
    #[test]
    fn hidden_directories_and_dot_entries() {
        let now = Instant::now();
        let mut b = Batcher::new(
            Options {
                recursive: true,
                ..Default::default()
            },
            Rules {
                hide_components: [Box::from(&b"node_modules"[..])].into(),
                hide_dot: true,
                ..Default::default()
            },
        );
        for path in ["node_modules", "node_modules/x", ".git"] {
            b.ingest(name(path), now);
        }
        let out = b.take();
        assert_eq!(out.names.unwrap(), b"node_modules");
        assert_eq!(out.hidden, 2);
        b.inflight = false;
        b.ingest(name(r"node_modules\x"), now);
        b.ingest(name("src/.git"), now);
        b.ingest(name("src/node_modules/x"), now);
        b.ingest(Event::Nameless, now);
        let out = b.take();
        assert_eq!(out.hidden, if cfg!(windows) { 3 } else { 2 });
        assert_eq!(
            (out.kind, out.names, out.reason),
            (Kind::Rescan, None, Some(Reason::Nameless))
        );
    }
    #[test]
    fn fixed() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut b = Batcher::new(
            Options {
                window: Duration::from_millis(300),
                ..Default::default()
            },
            Rules::default(),
        );
        for ms in [0, 250, 290] {
            b.ingest(name("x"), at(ms));
            assert_eq!(b.deadline(), Some(at(300)))
        }
        assert_eq!(b.take().names.unwrap(), b"x");
        b.ingest(name("y"), at(310));
        assert_eq!(b.deadline(), None);
        b.inflight = false;
        assert_eq!(b.deadline(), Some(at(610)));
        b.stop(Reason::Deleted, at(320));
        assert_eq!(b.deadline(), Some(at(320)));
        assert_eq!(b.take().kind, Kind::Stopped);
    }
    #[test]
    fn filters() {
        let now = Instant::now();
        let mut b = Batcher::new(
            Options {
                count_only: true,
                ..Default::default()
            },
            Rules {
                names: Some([Box::from(&b"HEAD"[..])].into()),
                ..Default::default()
            },
        );
        for n in ["HEAD.lock", "HEADX", "refs/heads/x"] {
            b.ingest(name(n), now)
        }
        assert!(b.deadline().is_none());
        b.ingest(name("HEAD"), now);
        assert_eq!(b.deadline(), Some(now));
        let out = b.take();
        assert_eq!((out.kind, out.count, out.names), (Kind::Changed, 1, None));
        let mut b = Batcher::new(
            Options {
                recursive: true,
                max_names: 1,
                ..Default::default()
            },
            Rules {
                ignore_suffixes: vec![Box::from(&b".lock"[..])],
                hide_dot: true,
                ..Default::default()
            },
        );
        b.ingest(name("refs/main.lock"), now);
        assert!(b.deadline().is_none());
        for n in ["a/.b/c", "a", "b"] {
            b.ingest(name(n), now)
        }
        let out = b.take();
        assert_eq!(
            (out.hidden, out.overflow, out.reason, out.names),
            (1, true, Some(Reason::NameCap), None)
        );
        b.ingest(Event::Name(vec![255]), now);
        assert_eq!(b.take().reason, Some(Reason::Nameless));
    }
}
