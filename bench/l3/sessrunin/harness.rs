#![allow(dead_code)]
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

struct Words<'a>(std::str::SplitWhitespace<'a>);

impl Words<'_> {
    fn number<T: std::str::FromStr>(&mut self) -> T {
        self.0.next().unwrap().parse().ok().unwrap()
    }
    fn flag(&mut self) -> bool {
        self.number::<u8>() != 0
    }
    fn text(&mut self) -> String {
        fn nibble(b: u8) -> u8 {
            match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'f' => b - b'a' + 10,
                _ => panic!("bad hex"),
            }
        }
        let token = self.0.next().unwrap().as_bytes();
        if token == b"-" { return String::new(); }
        assert_eq!(token.len() % 2, 0);
        String::from_utf8(token.chunks_exact(2)
            .map(|pair| (nibble(pair[0]) << 4) | nibble(pair[1])).collect()).unwrap()
    }
    fn numbers(&mut self) -> Vec<i64> {
        (0..self.number::<usize>()).map(|_| self.number()).collect()
    }
    fn list(&mut self) -> Vec<String> {
        (0..self.number::<usize>()).map(|_| self.text()).collect()
    }
}

#[derive(Debug, PartialEq)]
enum Reply {
    Verdict(i64),
    Indices(Vec<i64>),
}
use Reply::{Indices, Verdict};

// The indices are Vec<i64> on rs/rust and PruvOwned<i64> on rs/llvm; both are read through `ints()`.
trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

fn dedupe<V: Ints>(result: Result<V, i64>) -> Reply {
    match result {
        Ok(indices) => Indices(indices.ints().to_vec()),
        Err(code) => Verdict(code),
    }
}

fn main() -> io::Result<()> {
    #[cfg(pruv)]
    if std::env::args().nth(1).as_deref() == Some("perf") {
        perf();
        return Ok(());
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut words = Words(line.split_whitespace());
        let result = match words.0.next().unwrap() {
            "request_ids_verdict" => {
                let session = words.text();
                let is_array = words.flag();
                let ids = words.list();
                dedupe(selected::request_ids_verdict(
                    &session, is_array, &ids
                ))
            }
            "session_verdict" => {
                let session = words.text();
                Verdict(selected::session_verdict(
                    &session
                ))
            }
            "session_pair_verdict" => {
                let session = words.text();
                let id = words.text();
                Verdict(selected::session_pair_verdict(
                    &session, &id
                ))
            }
            "repeat_turn_verdict" => {
                let session = words.text();
                let turn = words.text();
                let request = words.text();
                Verdict(selected::repeat_turn_verdict(
                    &session, &turn, &request
                ))
            }
            "compact_verdict" => {
                let session = words.text();
                let request = words.text();
                let rev_p = words.flag();
                let rev_i = words.flag();
                let rev = words.number();
                Verdict(selected::compact_verdict(
                    &session, &request, rev_p, rev_i, rev
                ))
            }
            "request_receipt_verdict" => {
                let session = words.text();
                let request = words.text();
                let hash_t = words.number();
                let hash = words.text();
                Verdict(selected::request_receipt_verdict(
                    &session, &request, hash_t, &hash
                ))
            }
            "prepare_send_verdict" => {
                let session = words.text();
                let request = words.text();
                let rev_p = words.flag();
                let rev_i = words.flag();
                let rev = words.number();
                let att_t = words.number();
                let ids = words.list();
                let text_t = words.flag();
                let text = words.text();
                Verdict(selected::prepare_send_verdict(
                    &session, &request, rev_p, rev_i, rev, att_t, &ids, text_t, &text
                ))
            }
            "send_verdict" => {
                let session = words.text();
                let request = words.text();
                let mode = words.number();
                let plan_t = words.number();
                let plan = words.text();
                let rev_p = words.flag();
                let rev_i = words.flag();
                let rev = words.number();
                let prepared_t = words.number();
                let prepared = words.text();
                let att_t = words.number();
                let ids = words.list();
                let budget = words.number();
                let omit = words.number();
                let text_t = words.flag();
                let text = words.text();
                Verdict(selected::send_verdict(
                    &session, &request, mode, plan_t, &plan, rev_p, rev_i, rev, prepared_t, &prepared, att_t,
                    &ids, budget, omit, text_t, &text
                ))
            }
            "respond_approval_verdict" => {
                let session = words.text();
                let turn = words.text();
                let attempt = words.text();
                let approval = words.text();
                let decision = words.number();
                let scope = words.number();
                let content_t = words.number();
                let keys = words.number();
                let json_len = words.number();
                let answers_t = words.number();
                let key_lens = words.numbers();
                let value_lens = words.numbers();
                let remember = words.number();
                let allow_for = words.number();
                let handoff = words.number();
                let raise = words.number();
                let by_t = words.number();
                let by = words.text();
                let device_t = words.number();
                let device = words.text();
                let from = words.number();
                Verdict(selected::respond_approval_verdict(
                    &session, &turn, &attempt, &approval, decision, scope, content_t, keys, json_len,
                    answers_t, &key_lens, &value_lens, remember, allow_for, handoff, raise, by_t, &by,
                    device_t, &device, from
                ))
            }
            "continue_with_account_verdict" => {
                let session = words.text();
                let turn = words.text();
                let account_t = words.number();
                let account = words.text();
                Verdict(selected::continue_with_account_verdict(
                    &session, &turn, account_t, &account
                ))
            }
            "restart_session_verdict" => {
                let session = words.text();
                let request = words.text();
                let is_array = words.flag();
                let documents = words.list();
                let flags = words.numbers();
                let after_t = words.number();
                let after = words.text();
                let ask_t = words.number();
                let ask = words.text();
                let send_next = words.number();
                Verdict(selected::restart_session_verdict(
                    &session, &request, is_array, &documents, &flags, after_t, &after, ask_t, &ask, send_next
                ))
            }
            "terminal_signal_verdict" => {
                let session = words.text();
                let signal = words.number();
                Verdict(selected::terminal_signal_verdict(
                    &session, signal
                ))
            }
            "send_cancel_verdict" => {
                let session = words.text();
                let turn = words.text();
                let steer_t = words.number();
                let steer = words.text();
                Verdict(selected::send_cancel_verdict(
                    &session, &turn, steer_t, &steer
                ))
            }
            "settings_topic_start_verdict" => {
                let session = words.text();
                let request = words.text();
                let topic = words.text();
                let text_t = words.flag();
                let text = words.text();
                Verdict(selected::settings_topic_start_verdict(
                    &session, &request, &topic, text_t, &text
                ))
            }
            cmd => panic!("unknown command {cmd}"),
        };
        assert!(words.0.next().is_none());
        match result {
            Verdict(code) => writeln!(out, "{code}")?,
            Indices(indices) => {
                write!(out, "1")?;
                for index in indices { write!(out, " {index}")?; }
                writeln!(out)?;
            }
        }
    }
    out.flush()
}

#[cfg(pruv)]
mod allocation {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    pub struct Counter;
    pub static CALLS: AtomicUsize = AtomicUsize::new(0);

    unsafe impl GlobalAlloc for Counter {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            unsafe { System.alloc(layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            unsafe { System.realloc(ptr, layout, size) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
    }
}

#[cfg(pruv)]
#[global_allocator]
static ALLOCATOR: allocation::Counter = allocation::Counter;

#[cfg(pruv)]
fn perf() {
    use std::hint::black_box;
    use std::sync::atomic::Ordering::Relaxed;
    use std::time::Instant;

    fn measure<T: PartialEq + std::fmt::Debug>(
        label: &str, repeats: usize, hand: impl Fn() -> T, pruv: impl Fn() -> T,
    ) {
        fn batch<T>(n: usize, f: &impl Fn() -> T) -> (f64, usize) {
            let before = allocation::CALLS.load(Relaxed);
            let start = Instant::now();
            for _ in 0..n { black_box(f()); }
            let elapsed = start.elapsed().as_secs_f64() * 1e9 / n as f64;
            (elapsed, allocation::CALLS.load(Relaxed) - before)
        }
        assert_eq!(hand(), pruv());
        let (mut h, mut p) = (Vec::with_capacity(6), Vec::with_capacity(6));
        let (mut ha, mut pa) = (0, 0);
        for round in 0..6 {
            let (a, b) = if round % 2 == 0 {
                (batch(repeats, &hand), batch(repeats, &pruv))
            } else {
                let b = batch(repeats, &pruv);
                (batch(repeats, &hand), b)
            };
            h.push(a.0);
            p.push(b.0);
            ha += a.1;
            pa += b.1;
        }
        h.sort_by(f64::total_cmp);
        p.sort_by(f64::total_cmp);
        println!("{label}: {:.1}/{:.1} ns per call, {:.2}x Pruv/hand, allocs hand={ha} Pruv={pa} over {} calls each",
            h[3], p[3], p[3] / h[3], repeats * 6);
    }

    let text = format!("{}x", "\u{2000}".repeat(49_999));
    measure("text_fits L", 200,
        || hand::text_fits(black_box(&text), true, 0),
        || compiled::text_fits(black_box(&text), true, 0));
    for (label, n) in [("attachment_ids_ok M", 8), ("attachment_ids_ok L", 16)] {
        let ids: Vec<_> = (0..n).map(|i| format!("abcdef00-0000-0000-0000-{i:012x}")).collect();
        measure(label, 5000,
            || hand::attachment_ids_ok(black_box(&ids)),
            || compiled::attachment_ids_ok(black_box(&ids)));
    }
    let session = "abcdef00-0000-0000-0000-000000000000";
    let ids: Vec<_> = (0..100).map(|i| format!("abcdef00-0000-0000-0000-{:012x}", i % 75)).collect();
    measure("request_ids_verdict L", 1000,
        || dedupe(hand::request_ids_verdict(black_box(session), true, black_box(&ids))),
        || dedupe(compiled::request_ids_verdict(black_box(session), true, black_box(&ids))));
    measure("terminal_signal_verdict tiny", 100000,
        || hand::terminal_signal_verdict(black_box(session), black_box(3)),
        || compiled::terminal_signal_verdict(black_box(session), black_box(3)));
}
