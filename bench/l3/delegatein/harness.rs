#![allow(dead_code)]
// delegatein harness: reads one case per line, prints one result code per line; `perf` / `mem` time and measure.
// The only place where wire packets exist; run.py fills @HAND@ and @SOL@.
#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod compiled;
#[cfg(pruv)]
use compiled as selected;
#[cfg(not(pruv))]
use hand as selected;

use std::io::{self, BufRead, Write};

// Wire (judge.mjs writes it): text is hex, `-` empty. An optional text field is `tag hex` (0 absent, 1 not a string,
// 2 text); `task` is `flag hex`; skipConflicts is 0 absent, 1 true, 2 false, 3 other; timeoutMinutes is 0 absent,
// 1 not a number, 2 number; the target outcome is 0 absent, 1 kept, 2 plain error, 3 wire error.
struct Words<'a>(std::str::SplitWhitespace<'a>);

impl Words<'_> {
    fn number<T: std::str::FromStr>(&mut self) -> T {
        self.0.next().unwrap().parse().ok().unwrap()
    }
    fn text(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
}

// The hand and the Pruv module have their own copies of the same types; these build or read either one.
macro_rules! text_field {
    ($m:ident, $w:expr) => {{
        let tag: u8 = $w.number();
        let value = $w.text();
        match tag {
            0 => $m::TextField::Absent,
            1 => $m::TextField::Wrong,
            _ => $m::TextField::Text(value),
        }
    }};
}
macro_rules! skip {
    ($m:ident, $w:expr) => {
        match $w.number::<u8>() {
            0 => $m::SkipConflicts::Absent,
            1 => $m::SkipConflicts::Yes,
            2 => $m::SkipConflicts::No,
            _ => $m::SkipConflicts::Wrong,
        }
    };
}
macro_rules! decision_code {
    ($m:ident, $r:expr) => {
        match $r { None => 0, Some($m::Decision::Accept) => 1, Some($m::Decision::Decline) => 2 }
    };
}
macro_rules! role_code {
    ($m:ident, $r:expr) => {{
        use $m::RoleId::*;
        match $r {
            None => 0,
            Some(Research) => 1, Some(Design) => 2, Some(Implement) => 3, Some(Verify) => 4, Some(Review) => 5,
            Some(Chores) => 6, Some(Debate) => 7, Some(Docs) => 8, Some(Translate) => 9,
        }
    }};
}
macro_rules! action_code {
    ($m:ident, $r:expr) => {{
        use $m::ChangeAction::*;
        match $r { None => 0, Some(Apply) => 1, Some(Undo) => 2, Some(Discard) => 3, Some(CancelSchedule) => 4, Some(ScheduleApply) => 5 }
    }};
}
macro_rules! change_code {
    ($m:ident, $r:expr) => {{
        use $m::ChangeRead::*;
        match $r {
            None => 0,
            Some(Apply(false)) => 1, Some(Apply(true)) => 2,
            Some(Undo) => 3, Some(Discard) => 4, Some(CancelSchedule) => 5, Some(ScheduleApply) => 6,
        }
    }};
}
// 1 shape error, 2 / 3 target error, else 10 plus one bit per kept field.
macro_rules! direct_code {
    ($m:ident, $r:expr) => {
        match $r {
            $m::DirectVerdict::Shape => 1,
            $m::DirectVerdict::TargetError => 2,
            $m::DirectVerdict::TargetWireError => 3,
            $m::DirectVerdict::Read(k) => 10 + i64::from(k.role) + 2 * i64::from(k.mode) + 4 * i64::from(k.folder)
                + 8 * i64::from(k.continuation) + 16 * i64::from(k.timeout) + 32 * i64::from(k.target),
        }
    };
}

fn answer(w: &mut Words<'_>) -> String {
    match w.0.next().unwrap() {
        "digit" => selected::digit(w.number()).to_string(),
        "lower-hex" => selected::lower_hex(w.number()).to_string(),
        "id-byte" => {
            let i = w.number();
            selected::id_byte(i, w.number()).to_string()
        }
        "id" => selected::id_ok(&w.text()).to_string(),
        // a negative cap fits nothing; the port takes usize, so the host answers it
        "utf16" => {
            let s = w.text();
            let max: i64 = w.number();
            usize::try_from(max).is_ok_and(|m| selected::utf16_fits(&s, m)).to_string()
        }
        "task" => selected::task_ok(&w.text()).to_string(),
        "folder" => selected::folder_ok(&w.text()).to_string(),
        "version" => selected::version_ok(&w.text()).to_string(),
        "decision" => decision_code!(selected, selected::decision(&w.text())).to_string(),
        "role" => role_code!(selected, selected::role(&w.text())).to_string(),
        "action" => action_code!(selected, selected::change_action(&w.text())).to_string(),
        "1" => {
            let s = w.text();
            i64::from(selected::stop(&s, &w.text())).to_string()
        }
        "2" => {
            let (s, d, a) = (w.text(), w.text(), w.text());
            let decision = selected::decision(&w.text());
            decision_code!(selected, selected::approval(&s, &d, &a, decision)).to_string()
        }
        "3" => {
            let s = w.text();
            i64::from(selected::retry(&s, &w.text())).to_string()
        }
        "4" => {
            let s = w.text();
            i64::from(selected::release(&s, &w.text())).to_string()
        }
        "5" => {
            let input = selected::DirectInput {
                session: w.text(),
                client: w.text(),
                task: { let present = w.number::<u8>() == 1; let value = w.text(); present.then_some(value) },
                role: text_field!(selected, w),
                mode: text_field!(selected, w),
                folder: text_field!(selected, w),
                continuation: text_field!(selected, w),
                timeout: match w.number::<u8>() {
                    0 => selected::ValueField::Absent,
                    1 => selected::ValueField::Wrong,
                    _ => selected::ValueField::Present,
                },
                target: match w.number::<u8>() {
                    0 => selected::TargetOutcome::Absent,
                    1 => selected::TargetOutcome::Kept,
                    2 => selected::TargetOutcome::PlainError,
                    _ => selected::TargetOutcome::WireError,
                },
            };
            direct_code!(selected, selected::direct(&input)).to_string()
        }
        "6" => {
            let (s, d) = (w.text(), w.text());
            let action = selected::change_action(&w.text());
            let attempt = w.text();
            match selected::view(action, &s, &d, &attempt, skip!(selected, w)) {
                None => 0,
                Some(false) => 1,
                Some(true) => 2,
            }.to_string()
        }
        "7" => {
            let (s, d) = (w.text(), w.text());
            let action = selected::change_action(&w.text());
            let (attempt, version) = (w.text(), w.text());
            change_code!(selected, selected::change(&s, &d, action, &attempt, &version, skip!(selected, w))).to_string()
        }
        "8" => {
            let (s, t) = (w.text(), w.text());
            i64::from(selected::steer(&s, &t, &w.text())).to_string()
        }
        // an unknown request kind has no reader
        "0" => "0".to_owned(),
        op => panic!("unknown operation {op}"),
    }
}

fn main() -> io::Result<()> {
    #[cfg(pruv)]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        match args.first().map(String::as_str) {
            Some("perf") => { perf(); return Ok(()); }
            Some("mem") => { memory(&args[1], &args[2]); return Ok(()); }
            _ => {}
        }
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut words = Words(line.split_whitespace());
        let result = answer(&mut words);
        assert!(words.0.next().is_none());
        writeln!(out, "{result}")?;
    }
    out.flush()
}

#[cfg(pruv)]
mod allocation {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    pub struct Counter;
    pub static CALLS: AtomicUsize = AtomicUsize::new(0);
    pub static LIVE: AtomicUsize = AtomicUsize::new(0);
    pub static PEAK: AtomicUsize = AtomicUsize::new(0);

    unsafe impl GlobalAlloc for Counter {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            LIVE.fetch_sub(layout.size(), Relaxed);
            unsafe { System.dealloc(ptr, layout) }
        }
    }
}

#[cfg(pruv)]
#[global_allocator]
static ALLOCATOR: allocation::Counter = allocation::Counter;

const ROUNDS: usize = 9;

#[cfg(pruv)]
struct Side { ns: f64, allocs: usize, peak: usize }

#[cfg(pruv)]
fn batch(n: usize, f: &dyn Fn() -> i64) -> Side {
    use std::sync::atomic::Ordering::Relaxed;
    let calls = allocation::CALLS.load(Relaxed);
    let live = allocation::LIVE.load(Relaxed);
    allocation::PEAK.store(live, Relaxed);
    let start = std::time::Instant::now();
    for _ in 0..n { std::hint::black_box(f()); }
    let ns = start.elapsed().as_secs_f64() * 1e9 / n as f64;
    Side { ns, allocs: allocation::CALLS.load(Relaxed) - calls, peak: allocation::PEAK.load(Relaxed) - live }
}

macro_rules! full_input {
    ($m:ident, $id:expr) => {
        $m::DirectInput {
            session: $id.to_string(),
            client: $id.to_string(),
            task: Some("check the result".to_string()),
            role: $m::TextField::Text("translate".to_string()),
            mode: $m::TextField::Text("write".to_string()),
            folder: $m::TextField::Text("src/backend".to_string()),
            continuation: $m::TextField::Text($id.to_string()),
            timeout: $m::ValueField::Present,
            target: $m::TargetOutcome::Kept,
        }
    };
}

// The four smoke cells. `run` gets the label, the repeat count and the two closures (hand, Pruv).
#[cfg(pruv)]
fn cells(run: &mut dyn FnMut(&str, usize, &dyn Fn() -> i64, &dyn Fn() -> i64)) {
    use std::hint::black_box;
    const ID: &str = "abcdef00-1234-abcd-5678-0123456789ab";

    let task = "한".repeat(20_000);
    run("task_ok_L", 500,
        &|| i64::from(hand::task_ok(black_box(task.as_str()))),
        &|| i64::from(compiled::task_ok(black_box(task.as_str()))));
    run("role", 200_000,
        &|| role_code!(hand, hand::role(black_box("translate"))),
        &|| role_code!(compiled, compiled::role(black_box("translate"))));
    // LMAPJE-P1 tiny-call shape: undo takes only the two reference checks.
    run("tiny_change", 200_000,
        &|| change_code!(hand, hand::change(black_box(ID), black_box(ID), black_box(Some(hand::ChangeAction::Undo)), "", "", hand::SkipConflicts::Absent)),
        &|| change_code!(compiled, compiled::change(black_box(ID), black_box(ID), black_box(Some(compiled::ChangeAction::Undo)), "", "", compiled::SkipConflicts::Absent)));
    let h = full_input!(hand, ID);
    let p = full_input!(compiled, ID);
    run("direct", 100_000,
        &|| direct_code!(hand, hand::direct(black_box(&h))),
        &|| direct_code!(compiled, compiled::direct(black_box(&p))));
}

#[cfg(pruv)]
fn perf() {
    cells(&mut |label, repeats, hand, pruv| {
        assert_eq!(hand(), pruv());
        assert!(hand() != 0);
        let (mut h, mut p) = (Vec::with_capacity(ROUNDS), Vec::with_capacity(ROUNDS));
        for round in 0..ROUNDS {
            if round % 2 == 0 {
                h.push(batch(repeats, hand));
                p.push(batch(repeats, pruv));
            } else {
                p.push(batch(repeats, pruv));
                h.push(batch(repeats, hand));
            }
        }
        let median = |v: &Vec<Side>| { let mut t: Vec<f64> = v.iter().map(|s| s.ns).collect(); t.sort_by(f64::total_cmp); t[ROUNDS / 2] };
        let (hn, pn) = (median(&h), median(&p));
        println!("{label}: hand {hn:.1} ns, Pruv {pn:.1} ns, {:.3}x; allocs per call hand {:.2} Pruv {:.2}; peak heap bytes hand {} Pruv {}",
            pn / hn, h[0].allocs as f64 / repeats as f64, p[0].allocs as f64 / repeats as f64, h[0].peak, p[0].peak);
    });
}

// One side of one cell alone in a process, so run.py can read its max RSS.
#[cfg(pruv)]
fn memory(cell: &str, side: &str) {
    cells(&mut |label, repeats, hand, pruv| {
        if label == cell { batch(repeats, if side == "hand" { hand } else { pruv }); }
    });
}
