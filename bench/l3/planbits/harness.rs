#[path = "@SOL@"]
mod sol;

use sol::{PlanCounts, PlanState};
#[cfg(lane_llvm)]
use sol::{
    pruv_elements::{Drafts, Form, FormMode, PartKind, PasswordForm, PruvOption, SessionRow, StatusPart, Step, StepStatus},
    pruv_owned::PruvOwned,
};
#[cfg(not(lane_llvm))]
use sol::{Drafts, Form, FormMode, PartKind, PasswordForm, SessionRow, StatusPart, Step, StepStatus};

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

#[cfg(lane_llvm)]
type Rows<T> = PruvOwned<T>;
#[cfg(not(lane_llvm))]
type Rows<T> = Vec<T>;

#[cfg(lane_llvm)]
type Text = PruvOwned<u8>;
#[cfg(not(lane_llvm))]
type Text = String;

#[cfg(lane_llvm)]
fn text_arg(s: String) -> Text { PruvOwned::from_slice(s.as_bytes()) }
#[cfg(not(lane_llvm))]
fn text_arg(s: String) -> Text { s }

#[cfg(lane_llvm)]
fn text_bytes(s: &Text) -> &[u8] { s.as_slice() }
#[cfg(not(lane_llvm))]
fn text_bytes(s: &Text) -> &[u8] { s.as_bytes() }

#[cfg(lane_llvm)]
fn option_arg<T>(o: Option<T>) -> PruvOption<T> {
    match o {
        Some(x) => PruvOption::Some(x),
        None => PruvOption::None,
    }
}
#[cfg(not(lane_llvm))]
fn option_arg<T>(o: Option<T>) -> Option<T> { o }

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".to_owned(); }
    let mut out = String::with_capacity(2 * bytes.len());
    for byte in bytes {
        write!(&mut out, "{byte:02x}").unwrap();
    }
    out
}

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.token().parse().unwrap() }
    fn flag(&mut self) -> bool {
        match self.token() {
            "0" => false,
            "1" => true,
            other => panic!("invalid flag {other}"),
        }
    }
    fn text(&mut self) -> String {
        let word = self.token();
        if word == "-" { return String::new(); }
        assert_eq!(word.len() % 2, 0);
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn optional_text(&mut self) -> Option<String> {
        self.flag().then(|| self.text())
    }
    fn form(&mut self) -> Form {
        Form {
            mode: if self.flag() { FormMode::Create } else { FormMode::Join },
            passphrase: text_arg(self.text()),
            again: text_arg(self.text()),
            device_name: text_arg(self.text()),
            ack: self.flag(),
            records: self.flag(),
            attachments: self.flag(),
            settings: self.flag(),
        }
    }
    fn steps(&mut self) -> Rows<Step> {
        let n = self.number();
        let mut out = Rows::with_capacity(n);
        for _ in 0..n {
            let status = match self.token() {
                "pending" => StepStatus::Pending,
                "running" => StepStatus::Running,
                "done" => StepStatus::Done,
                "failed" => StepStatus::Failed,
                "skipped" => StepStatus::Skipped,
                "not-run" => StepStatus::NotRun,
                status => panic!("invalid status {status}"),
            };
            out.push(Step { status, action: text_arg(self.text()),
                            target: option_arg(self.optional_text().map(text_arg)) });
        }
        out
    }
    fn sessions(&mut self) -> Rows<SessionRow> {
        let n = self.number();
        let mut out = Rows::with_capacity(n);
        for _ in 0..n {
            out.push(SessionRow { id: text_arg(self.text()), title: text_arg(self.text()) });
        }
        out
    }
    fn drafts(&mut self) -> Drafts {
        Drafts {
            form: option_arg(self.flag().then(|| self.form())),
            path_input: option_arg(self.optional_text().map(text_arg)),
            password: option_arg(self.flag().then(|| PasswordForm {
                current: text_arg(self.text()), next: text_arg(self.text()), again: text_arg(self.text()),
            })),
            name_draft: option_arg(self.optional_text().map(text_arg)),
            saved_name: text_arg(self.text()),
            unlock: text_arg(self.text()),
            rejoin: text_arg(self.text()),
        }
    }
}

enum Input {
    Counts(bool, Rows<Step>),
    Target(Rows<Step>, Rows<SessionRow>),
    Label(String, String, Option<String>),
    Form(Form),
    Status(i64, i64, bool),
    Draft(Drafts),
}

enum Output {
    Counts(PlanCounts),
    Target(Option<String>),
    Label(Text),
    Boolean(bool),
    Status(Rows<StatusPart>),
}

fn part(part: &StatusPart) -> (&'static str, Option<i64>) {
    let kind = match part.kind {
        PartKind::LastPush => "lastPush",
        PartKind::LastPull => "lastPull",
        PartKind::Pending => "pending",
        PartKind::MissingBlobs => "missingBlobs",
        PartKind::Running => "running",
    };
    #[cfg(lane_llvm)]
    let n = match &part.n {
        PruvOption::None => None,
        PruvOption::Some(n) => Some(*n),
    };
    #[cfg(not(lane_llvm))]
    let n = part.n;
    (kind, n)
}

impl Input {
    fn parse(line: &str) -> Self {
        let mut t = Tokens(line.split_whitespace());
        let input = match t.token() {
            "C" => Self::Counts(t.flag(), t.steps()),
            "T" => Self::Target(t.steps(), t.sessions()),
            "L" => Self::Label(t.text(), t.text(), t.optional_text()),
            "F" => Self::Form(t.form()),
            "S" => Self::Status(t.token().parse().unwrap(), t.token().parse().unwrap(), t.flag()),
            "D" => Self::Draft(t.drafts()),
            op => panic!("invalid operation {op}"),
        };
        assert!(t.0.next().is_none());
        input
    }

    fn run(&self) -> Output {
        match self {
            Self::Counts(running, steps) => Output::Counts(sol::plan_counts(
                steps, if *running { PlanState::Running } else { PlanState::Finished },
            )),
            Self::Target(steps, sessions) => Output::Target(sol::plan_target(steps, sessions)),
            Self::Label(action, title, label) => Output::Label(sol::action_label(action, title, label)),
            Self::Form(form) => Output::Boolean(sol::form_ready(form)),
            Self::Status(pending, missing, running) => Output::Status(sol::status_parts(*pending, *missing, *running)),
            Self::Draft(draft) => Output::Boolean(sol::draft_dirty(draft)),
        }
    }
}

impl Output {
    fn wire(&self) -> String {
        match self {
            Self::Counts(PlanCounts::Progress(done, total)) => format!("progress {done} {total}"),
            Self::Counts(PlanCounts::Counts(done, failed, left)) => format!("counts {done} {failed} {left}"),
            Self::Target(Some(id)) => format!("some {}", hex(id.as_bytes())),
            Self::Target(None) => "none".to_owned(),
            Self::Label(text) => hex(text_bytes(text)),
            Self::Boolean(value) => value.to_string(),
            Self::Status(parts) => parts.as_slice().iter().map(|item| {
                let (kind, n) = part(item);
                n.map_or_else(|| kind.to_owned(), |n| format!("{kind} {n}"))
            }).collect::<Vec<_>>().join("|"),
        }
    }

    fn check(&self) -> usize {
        match self {
            Self::Counts(PlanCounts::Progress(done, total)) => (done + 2 * total) as usize,
            Self::Counts(PlanCounts::Counts(done, failed, left)) => (done + 2 * failed + 3 * left) as usize,
            Self::Target(id) => id.as_ref().map_or(0, |id| id.len() + 1),
            Self::Label(text) => text_bytes(text).len(),
            Self::Boolean(value) => usize::from(*value),
            Self::Status(parts) => parts.as_slice().len(),
        }
    }
}

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn add_bytes(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            add_bytes(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, old, size);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            if size >= old.size() {
                add_bytes(size - old.size());
            } else {
                LIVE.fetch_sub(old.size() - size, Relaxed);
            }
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn cell(name: &str, rounds: usize, mut run: impl FnMut() -> usize) {
    let expected = run();
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        let allocations = ALLOCS.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        let check = run();
        let ns = start.elapsed().as_nanos();
        assert_eq!(check, expected);
        assert_eq!(LIVE.load(Relaxed), base, "{name}: outstanding Rust allocator bytes");
        samples.push((ns, ALLOCS.load(Relaxed) - allocations, PEAK.load(Relaxed) - base));
    }
    samples.sort_unstable();
    let (ns, allocs, heap) = samples[rounds / 2];
    println!("{{\"cell\":\"{name}\",\"ns\":{ns},\"allocs\":{allocs},\"heap\":{heap},\"check\":{expected}}}");
}


fn main() {
    let inputs: Vec<_> = io::stdin().lock().lines().map(|line| Input::parse(&line.unwrap())).collect();
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for input in &inputs {
                println!("{}", input.run().wire());
            }
        }
        Some("smoke") => {
            let rounds = std::env::args().nth(2).unwrap().parse().unwrap();
            cell("batch", rounds, || {
                (0..128).fold(0usize, |sum, _| inputs.iter().fold(sum, |sum, input| {
                    sum.wrapping_add(black_box(black_box(input).run()).check())
                }))
            });
        }
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
