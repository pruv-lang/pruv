// Fixture transport only. One line per operation, never used by a product module.
#[cfg(hand)]
include!("hand.rs");
#[cfg(generated)]
include!("work/gen.rs");
#[cfg(native)]
include!("work/llvm.rs");

use std::io::{self, BufRead};
fn hex(s: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(2 * s.len());
    for b in s.bytes() {
        write!(out, "{b:02x}").unwrap()
    }
    out
}
fn opt<T: std::fmt::Debug>(o: Option<T>) -> String {
    o.map_or_else(|| "-".to_owned(), |v| format!("{v:?}"))
}
struct Input<'a>(std::str::Split<'a, char>);
impl<'a> Input<'a> {
    fn next(&mut self) -> &'a str {
        self.0.next().unwrap()
    }
    fn num(&mut self) -> i64 {
        self.next().parse().unwrap()
    }
    fn flag(&mut self) -> bool {
        self.next().parse().unwrap()
    }
    fn maybe(&mut self) -> Option<i64> {
        match self.next() {
            "-" => None,
            s => Some(s.parse().unwrap()),
        }
    }
    fn string(&mut self) -> String {
        let h = self.next();
        String::from_utf8(
            (0..h.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap())
                .collect(),
        )
        .unwrap()
    }
    fn strings(&mut self) -> Vec<String> {
        (0..self.num()).map(|_| self.string()).collect()
    }
}
macro_rules! variants {
    ($fun:ident,$ty:ident,$($v:ident),+) => {
        fn $fun(s:&str)->$ty{match s{$(stringify!($v)=>$ty::$v,)+_=>panic!("{s}")}}
    }
}
variants!(
    operation, Op, Attach, Replace, Reopen, Charge, Failure, Tool, Halt, Close, Raise, Extend,
    Finish, Refresh, Fire, Boot, Forget, Dispose, ClearAuto, RecordAuto, StopAuto, SetCard
);
variants!(origin, Origin, User, Schedule, Direct, Release);
variants!(state_of, State, Missing, Open, Halted, Closed);
variants!(
    counter,
    Counter,
    Time,
    Delegations,
    Commands,
    Reviews,
    Checks
);
variants!(lang, Lang, Ko, En);
variants!(field, Field, Absent, Invalid, Present);
variants!(change, Change, Start, Wait, End);
fn setting(i: i64) -> Option<Limits> {
    let [time_minutes, delegations, commands, reviews, checks] = match i {
        0 => return None,
        1 => [60, 12, 2, 2, 1],
        2 => [120, 24, 3, 2, 1],
        3 => [480, 96, 12, 10, 6],
        4 => [10, 1, 1, 1, 1],
        5 => [1440, 999, 99, 99, 99],
        6 => [27, 10, 9, 8, 7],
        _ => panic!(),
    };
    Some(Limits {
        time_minutes,
        delegations,
        commands,
        reviews,
        checks,
    })
}
fn limits(l: Limits) -> String {
    format!(
        "{}\t{}\t{}\t{}\t{}",
        l.time_minutes, l.delegations, l.commands, l.reviews, l.checks
    )
}
fn size(s: &str) -> Option<Size> {
    Some(match s {
        "-" => return None,
        "1" => Size::One,
        "2" => Size::Two,
        "4" => Size::Four,
        "8" => Size::Eight,
        "unlimited" => Size::Unlimited,
        _ => panic!(),
    })
}
fn size_text(s: Size) -> &'static str {
    match s {
        Size::One => "1",
        Size::Two => "2",
        Size::Four => "4",
        Size::Eight => "8",
        Size::Unlimited => "unlimited",
    }
}
fn initial(state: State, id: i64) -> Session {
    Session {
        id,
        opened: 4,
        origin: Origin::User,
        state,
        meter: Meter {
            used: Usage {
                active_ms: 61000,
                delegations: 1,
                commands: 1,
                reviews: 1,
                checks: 1,
                retries: 4,
                tools: 2,
                failures: 3,
            },
            limits: setting(2).unwrap(),
            unlimited: false,
        },
        since: None,
        active_since: None,
        timer: None,
        reason: None,
        halted_at: None,
        ended: None,
        ended_at: None,
        follows: None,
        card: false,
        working_by: None,
        continuation: None,
    }
}
fn calls(f: &Effects) -> String {
    actions(f, &[71, 72])
        .iter()
        .map(|c| {
            let mut s = format!("{:?}", c.kind);
            if c.id != 0 {
                s.push_str(&c.id.to_string())
            }
            if c.reason.is_some() {
                s.push_str(&opt(c.reason))
            }
            s
        })
        .collect::<Vec<_>>()
        .join(",")
}
fn snapshot(b: &Session, e: &Event, r: Reply) -> String {
    let mut status = format!("{:?}", r.status);
    if r.refusal.is_some() {
        status += &opt(r.refusal)
    }
    let mut words = vec![
        status,
        calls(&r.effects),
        stopped_ids(&r.effects, &[71, 72])
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(","),
        is_halted(b, e).to_string(),
        has_card(b, e).to_string(),
        format!("{:?}", b.state),
    ];
    if b.state != State::Missing {
        let u = b.meter.used;
        words.extend([
            b.id.to_string(),
            b.opened.to_string(),
            format!("{:?}", b.origin),
            b.meter.unlimited.to_string(),
            limits(b.meter.limits),
        ]);
        words.extend(
            [
                u.active_ms,
                u.delegations,
                u.commands,
                u.reviews,
                u.checks,
                u.tools,
                u.failures,
                u.retries,
            ]
            .map(|x| x.to_string()),
        );
        words.extend([
            opt(b.active_since),
            opt(b.since),
            opt(b.timer),
            opt(b.reason),
            opt(b.halted_at),
            opt(b.ended),
            opt(b.ended_at),
            opt(b.follows),
            b.card.to_string(),
            opt(b.working_by),
        ]);
        if let Some(a) = b.continuation {
            words.extend([
                a.session.to_string(),
                a.turn.to_string(),
                a.count.to_string(),
                opt(a.last),
                a.stopped.to_string(),
            ])
        } else {
            words.push("-".into())
        }
        for full in [false, true] {
            let d = display(&b.meter, b.active_since, full, e.now);
            for parts in [d.parts, d.hints] {
                words.push(
                    parts
                        .iter()
                        .map(|p| format!("{:?}:{}:{}", p.kind, p.used, opt(p.limit)))
                        .collect::<Vec<_>>()
                        .join(","),
                );
            }
        }
    }
    words.join("\t")
}
struct Fixture {
    b: Session,
    #[cfg(hand)]
    runs: HashMap<String, bool>,
    #[cfg(not(hand))]
    runs: Vec<RunInput>,
    #[cfg(hand)]
    turns: HashMap<String, HashSet<String>>,
}
impl Fixture {
    fn new() -> Self {
        Self {
            b: initial(State::Missing, 0),
            #[cfg(hand)]
            runs: HashMap::new(),
            #[cfg(not(hand))]
            runs: Vec::new(),
            #[cfg(hand)]
            turns: HashMap::new(),
        }
    }
    fn session(&mut self, i: &mut Input) -> String {
        let reset = i.flag();
        let legacy = state_of(i.next());
        if reset {
            *self = Self::new();
            if legacy != State::Missing {
                self.b = initial(legacy, 9);
                self.b.active_since = Some(5);
            }
        }
        let op = operation(i.next());
        let unit = budget_unit_of(setting(i.num()));
        let now = i.num();
        let uuid = i.num();
        let target = i.num();
        let budget = i.num();
        let origin = origin(i.next());
        let size = size(i.next());
        let charge = Charge {
            delegations: i.num(),
            commands: i.num(),
            reviews: i.num(),
            checks: i.num(),
            retries: i.num(),
        };
        let reason = counter(i.next());
        let quiet = i.flag();
        let released = i.flag();
        let actor = i.num();
        let record = i.maybe().map(|session| Auto {
            session,
            turn: i.num(),
            count: i.num(),
            last: i.maybe(),
            stopped: i.flag(),
        });
        let changed = i.flag();
        let trace: Vec<_> = (0..i.num())
            .map(|_| RunInput {
                key: i.string(),
                waiting: i.flag(),
                kind: Change::Start,
            })
            .collect();
        let history = i.strings();
        let key = i.string();
        let kind = i.next();
        let waiting = i.flag();
        let turn = i.next();
        let forget = i.flag();
        let event = (kind != "-").then(|| RunInput {
            key: key.clone(),
            kind: change(kind),
            waiting,
        });
        #[cfg(hand)]
        let (runs, fresh) = {
            let delta = event.is_some_and(|e| update_run(&mut self.runs, &e));
            assert_eq!(
                self.runs,
                trace.iter().map(|v| (v.key.clone(), v.waiting)).collect()
            );
            if forget {
                forget_turn(&mut self.turns, turn)
            }
            let fresh = op == Op::Tool && note_tool(&mut self.turns, turn, &key);
            (run_state(&self.runs, delta), fresh)
        };
        #[cfg(not(hand))]
        let (runs, fresh) = {
            self.runs.extend(event);
            let runs = inspect_runs(&self.runs, kind != "-", &trace).expect("run map differs");
            (runs, tool_trace(&history, &key))
        };
        assert_eq!(runs.changed, changed);
        let e = Event {
            op,
            owner: 1,
            target,
            budget,
            now,
            uuid,
            origin,
            size,
            charge,
            reason,
            unit,
            quiet,
            released,
            runs,
            fresh,
            actor,
            record,
            working_by: Some(actor),
        };
        let s = step(self.b, &e);
        if s.reply.effects.drop_clock {
            self.runs.clear()
        }
        #[cfg(hand)]
        if op == Op::Dispose {
            self.turns.clear()
        }
        self.b = s.session;
        snapshot(&self.b, &e, s.reply)
    }
}
fn card_case(i: &mut Input) -> String {
    let lang = lang(i.next());
    let b = initial(state_of(i.next()), 1);
    let by = i.flag().then_some(Author {
        session: 2,
        turn: 7,
    });
    let title = i.string();
    let done = i.strings();
    let targets = field(i.next());
    let count = |s: &str| {
        if s == "-" {
            None
        } else {
            target_number(s.parse().unwrap())
        }
    };
    let confirmed = count(i.next());
    let candidate = count(i.next());
    let unknown = count(i.next());
    let note_field = field(i.next());
    let note = i.string();
    let verify = field(i.next());
    let items: Vec<_> = (0..i.num())
        .map(|_| Check {
            label: i.string(),
            status: i.string(),
        })
        .collect();
    let conflict_field = field(i.next());
    let conflicts = i.strings();
    let state_field = field(i.next());
    let state = i.string();
    let c = CardInput {
        targets,
        confirmed,
        candidate,
        unknown,
        note: note_field,
        verify,
        conflicts: conflict_field,
        state: state_field,
        by,
    };
    let now = 1770000000012;
    let e = Event {
        op: Op::SetCard,
        owner: 1,
        target: 1,
        budget: 1,
        now,
        uuid: 1,
        origin: Origin::User,
        size: None,
        charge: Charge {
            delegations: 0,
            commands: 0,
            reviews: 0,
            checks: 0,
            retries: 0,
        },
        reason: Counter::Time,
        unit: budget_unit_of(None),
        quiet: false,
        released: false,
        runs: Runs {
            changed: false,
            any: false,
            consuming: false,
        },
        fresh: false,
        actor: 2,
        record: None,
        working_by: working_author(&c, &state),
    };
    let err = check_card(&b, &e, &c, &title, &done, &note, &items, &conflicts, &state);
    if err != Problem::Fine {
        return format!("\tError\t{}", hex(error_text(err, lang)));
    }
    let s = step(b, &e);
    #[cfg(hand)]
    let card = make_card(&c, &title, &done, &note, &items, &conflicts, &state, now);
    #[cfg(hand)]
    let values = (
        card.deliverable,
        card.done,
        card.targets,
        card.verify,
        card.conflicts,
        card.state,
        card.by,
        card.updated,
    );
    #[cfg(not(hand))]
    let card = saved(&c, &title, &done, &note, &items, &conflicts, &state, now);
    #[cfg(not(hand))]
    let values = (
        card.title,
        card.done,
        card.targets,
        card.has_verify.then_some(card.verify),
        card.has_conflicts.then_some(card.conflicts),
        card.state,
        card.by,
        card.updated,
    );
    let (title, done, targets, verify, conflicts, state, by, updated) = values;
    let mut fields = vec![
        calls(&s.reply.effects),
        "Ok".into(),
        hex(&title),
        done.len().to_string(),
    ];
    fields.extend(done.iter().map(|s| hex(s)));
    if let Some(t) = targets {
        fields.extend([
            t.confirmed.to_string(),
            t.candidate.to_string(),
            t.unknown.to_string(),
            t.note.as_deref().map(hex).unwrap_or("-".into()),
        ])
    } else {
        fields.push("-".into())
    }
    fields.push(opt(verify.as_ref().map(Vec::len)));
    for v in verify.unwrap_or_default() {
        fields.extend([hex(&v.label), hex(&v.status)])
    }
    fields.push(opt(conflicts.as_ref().map(Vec::len)));
    for x in conflicts.unwrap_or_default() {
        fields.push(hex(&x))
    }
    fields.extend([
        state.unwrap_or("-".into()),
        opt(by.map(|x| x.session)),
        opt(by.map(|x| x.turn)),
        updated.to_string(),
        opt(s.session.working_by),
    ]);
    fields.join("\t")
}
fn text_case(i: &mut Input) -> String {
    let l = lang(i.next());
    let c = counter(i.next());
    let unlimited = i.flag();
    let n = i.num();
    let m = Meter {
        used: Usage {
            active_ms: n,
            delegations: 7,
            commands: 8,
            reviews: 9,
            checks: 10,
            tools: 0,
            failures: 0,
            retries: 0,
        },
        limits: setting(3).unwrap(),
        unlimited,
    };
    let w = refusal_wire(c, &m);
    [
        w.key,
        w.used.to_string(),
        w.limit.to_string(),
        hex(&limit_text(unlimited, n, l)),
        hex(&budget_refusal(c, &m, l)),
        hex(&budget_continue_text(c, &m, l)),
        hex(&budget_card_missing(l)),
    ]
    .join("\t")
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--time") {
        return timing();
    }
    let mut fixture = Fixture::new();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut i = Input(line.split('\t'));
        let out = match i.next() {
            "S" => fixture.session(&mut i),
            "C" => card_case(&mut i),
            "T" => text_case(&mut i),
            "U" => {
                let u = budget_unit_of(setting(i.num()));
                format!(
                    "{}\t{}\t{}\t{}",
                    limits(u.limits),
                    u.default_unlimited,
                    size_text(default_size(Some(u))),
                    size_text(default_size(None))
                )
            }
            "P" => {
                let mut fields = vec![];
                for id in [Preset::Light, Preset::Standard, Preset::Long] {
                    fields.extend([format!("{id:?}").to_lowercase(), limits(preset(id))])
                }
                fields.extend([
                    limits(minimum()),
                    limits(maximum()),
                    auto_continue_max().to_string(),
                ]);
                fields.join("\t")
            }
            _ => panic!(),
        };
        assert!(i.0.next().is_none());
        println!("{out}");
    }
}

// Measure just the shape-matched bilingual refusal path. No I/O inside the loop.
fn timing() {
    use std::hint::black_box;
    let mut b = initial(State::Open, 1).meter;
    let counters = [
        Counter::Time,
        Counter::Delegations,
        Counter::Commands,
        Counter::Reviews,
        Counter::Checks,
    ];
    let mut samples = Vec::new();
    for _ in 0..6 {
        let start = std::time::Instant::now();
        for j in 0..100000 {
            b.unlimited = j % 3 == 0;
            b.used.active_ms = j as i64 * 60000;
            let lang = if j % 2 == 0 { Lang::En } else { Lang::Ko };
            black_box(budget_refusal(
                black_box(counters[j % 5]),
                black_box(&b),
                black_box(lang),
            ));
        }
        samples.push(start.elapsed().as_nanos());
    }
    samples[1..].sort_unstable();
    println!("{}", samples[3] as f64 / 100000.0);
}
