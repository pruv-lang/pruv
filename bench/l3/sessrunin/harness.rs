// Harness for the session-run input readers. `hand|pruv <wire file>` prints one reply line per case (`0` / `1`,
// `2` for the restart document limit, `1 <indices>` for request ids); `perf <rounds>` times both lanes with
// allocation count and peak heap per call; `rss <cell> <hand|pruv>` runs one cell of one lane (run.py reads its
// max RSS). Packets exist only here.
#![allow(dead_code)]
#[path = "hand/sessrunin.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn word(&mut self) -> &str {
        self.0.next().unwrap()
    }

    fn number<T: std::str::FromStr>(&mut self) -> T {
        self.word().parse().ok().unwrap()
    }

    fn string(&mut self) -> String {
        let word = self.word();
        if word == "-" {
            return String::new();
        }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    // `<tag> <hex>`.
    fn tagged(&mut self) -> (u8, String) {
        let tag = self.number();
        (tag, self.string())
    }

    // `0 -` is not a string, `1 <hex>` is.
    fn optional(&mut self) -> Option<String> {
        let (tag, text) = self.tagged();
        (tag == 1).then_some(text)
    }

    fn list(&mut self) -> Vec<String> {
        (0..self.number::<usize>()).map(|_| self.string()).collect()
    }
}

macro_rules! lane {
    ($name:ident, $lane:ident) => {
        fn $name(op: &str, wire: &mut Wire) -> String {
            use $lane::*;
            let field = |wire: &mut Wire| match wire.tagged() {
                (0, _) => TextField::Absent,
                (1, text) => TextField::Text(text),
                _ => TextField::Other,
            };
            let id_field = |wire: &mut Wire| match wire.tagged() {
                (0, _) => IdField::Absent,
                (1, text) => IdField::Id(text),
                _ => IdField::Other,
            };
            let revision = |wire: &mut Wire| {
                let (tag, n) = (wire.number::<u8>(), wire.number::<u64>());
                match tag {
                    0 => RevisionField::Absent,
                    2 => RevisionField::Value(n),
                    _ => RevisionField::Wrong,
                }
            };
            let shape = |wire: &mut Wire| match wire.number::<u8>() {
                0 => ListShape::Absent,
                2 => ListShape::Items,
                _ => ListShape::Wrong,
            };
            let flag = |wire: &mut Wire| match wire.number::<u8>() {
                0 => Flag::Absent,
                1 => Flag::Set,
                _ => Flag::Wrong,
            };
            let yes = |b: bool| String::from(if b { "1" } else { "0" });
            match op {
                "session" => yes(session_ok(&wire.string())),
                "session-pair" => {
                    let (session, id) = (wire.string(), wire.string());
                    yes(session_pair_ok(&session, &id))
                }
                "repeat-turn" => {
                    let (session, turn, request) = (wire.string(), wire.string(), wire.string());
                    yes(repeat_turn_ok(&session, &turn, &request))
                }
                "compact" => {
                    let (session, request) = (wire.string(), wire.string());
                    yes(compact_ok(&session, &request, revision(wire)))
                }
                "request-receipt" => {
                    let (session, request) = (wire.string(), wire.string());
                    let hash = field(wire);
                    yes(request_receipt_ok(&session, &request, &hash))
                }
                "request-ids" => {
                    let session = wire.string();
                    let present = wire.number::<u8>() == 1;
                    let list = wire.list();
                    let ids = present.then_some(list);
                    match request_ids(&session, &ids) {
                        None => "0".to_string(),
                        Some(kept) => kept.iter().fold("1".to_string(), |out, i| out + " " + &i.to_string()),
                    }
                }
                "prepare-send" => {
                    let (session, request) = (wire.string(), wire.string());
                    let revision = revision(wire);
                    let shape = shape(wire);
                    let ids = wire.list();
                    let text = wire.optional();
                    yes(prepare_send_ok(&session, &request, revision, shape, &ids, &text))
                }
                "send" => {
                    let (session, request) = (wire.string(), wire.string());
                    let mode = field(wire);
                    let plan = id_field(wire);
                    let revision = revision(wire);
                    let prepared = id_field(wire);
                    let shape = shape(wire);
                    let ids = wire.list();
                    let (tag, n) = (wire.number::<u8>(), wire.number::<i64>());
                    let word = wire.string();
                    let budget = match tag {
                        0 => BudgetField::Absent,
                        1 => BudgetField::Number(n),
                        2 => BudgetField::Text(word),
                        _ => BudgetField::Other,
                    };
                    let omit = flag(wire);
                    let text = wire.optional();
                    yes(send_ok(&session, &request, &mode, &plan, revision, &prepared, shape, &ids, &budget, omit,
                                &text))
                }
                "respond-approval" => {
                    let (session, turn, attempt, approval) =
                        (wire.string(), wire.string(), wire.string(), wire.string());
                    let decision = field(wire);
                    let scope = field(wire);
                    let (tag, keys, json_len) = (wire.number::<u8>(), wire.number(), wire.number());
                    let content = match tag {
                        0 => ContentField::Absent,
                        2 => ContentField::Object(keys, json_len),
                        _ => ContentField::Wrong,
                    };
                    let answers_shape = match wire.number::<u8>() {
                        0 => AnswersShape::Absent,
                        2 => AnswersShape::Items,
                        _ => AnswersShape::Wrong,
                    };
                    let answers: Vec<AnswerLen> = (0..wire.number::<usize>())
                        .map(|_| AnswerLen { key: wire.number(), value: wire.number() }).collect();
                    let (remember, allow_for, handoff, raise) = (flag(wire), flag(wire), flag(wire), flag(wire));
                    let by = field(wire);
                    let device = id_field(wire);
                    let from = field(wire);
                    yes(respond_approval_ok(&session, &turn, &attempt, &approval, &decision, &scope, content,
                                            answers_shape, &answers, remember, allow_for, handoff, raise, &by,
                                            &device, &from))
                }
                "continue-with-account" => {
                    let (session, turn) = (wire.string(), wire.string());
                    let account = match wire.tagged() {
                        (3, _) => AccountField::Null,
                        (1, text) => AccountField::Id(text),
                        _ => AccountField::Other,
                    };
                    yes(continue_with_account_ok(&session, &turn, &account))
                }
                "restart-session" => {
                    let (session, request) = (wire.string(), wire.string());
                    let shape = shape(wire);
                    let documents: Vec<Document> = (0..wire.number::<usize>())
                        .map(|_| {
                            let path = wire.string();
                            Document { path, absolute: wire.number::<u8>() == 1 }
                        })
                        .collect();
                    let after = id_field(wire);
                    let ask = id_field(wire);
                    let send_next = match wire.number::<u8>() {
                        0 => BoolField::Absent,
                        1 => BoolField::Value(false),
                        2 => BoolField::Value(true),
                        _ => BoolField::Wrong,
                    };
                    match restart_session(&session, &request, shape, &documents, &after, &ask, send_next) {
                        RestartRead::Accept => "1".to_string(),
                        RestartRead::Reject => "0".to_string(),
                        RestartRead::TooMany => "2".to_string(),
                    }
                }
                "terminal-signal" => {
                    let session = wire.string();
                    let signal = field(wire);
                    yes(terminal_signal_ok(&session, &signal))
                }
                "send-cancel" => {
                    let (session, turn) = (wire.string(), wire.string());
                    let steer = id_field(wire);
                    yes(send_cancel_ok(&session, &turn, &steer))
                }
                "settings-topic-start" => {
                    let (session, request, topic) = (wire.string(), wire.string(), wire.string());
                    let text = wire.optional();
                    yes(settings_topic_start_ok(&session, &request, &topic, &text))
                }
                _ => panic!("unknown reader: {op}"),
            }
        }
    };
}
lane!(hand_lane, hand);
#[cfg(not(hand_only))]
lane!(pruv_lane, pruv);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    {
        if args[1] == "perf" {
            perf::run(args[2].parse().unwrap(), None);
            return;
        }
        if args[1] == "rss" {
            perf::run(1, Some((&args[2], &args[3])));
            return;
        }
    }
    let content = std::fs::read_to_string(&args[2]).unwrap();
    for line in content.lines() {
        let mut wire = Wire(line.split_whitespace());
        let op = wire.0.next().unwrap();
        let answer = if args[1] == "hand" {
            hand_lane(op, &mut wire)
        } else {
            #[cfg(not(hand_only))]
            {
                pruv_lane(op, &mut wire)
            }
            #[cfg(hand_only)]
            panic!("Pruv backend unavailable");
        };
        assert!(wire.0.next().is_none());
        println!("{answer}");
    }
}

#[cfg(not(hand_only))]
mod perf {
    use super::{hand, pruv, ALLOCS, LIVE, PEAK};
    use std::sync::atomic::Ordering;
    use std::{hint::black_box, time::Instant};

    const ID: &str = "abcdef00-0000-0000-0000-000000000000";

    fn timed<F: FnMut(usize) -> i64>(count: usize, f: &mut F) -> (f64, u64, u64) {
        let (allocs, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
        PEAK.store(live, Ordering::Relaxed);
        let start = Instant::now();
        let mut sum = 0;
        for i in 0..count {
            sum += black_box(f(black_box(i)));
        }
        black_box(sum);
        let seconds = start.elapsed().as_secs_f64();
        (seconds, ALLOCS.load(Ordering::Relaxed) - allocs, PEAK.load(Ordering::Relaxed) - live)
    }

    pub fn run(rounds: usize, only: Option<(&str, &str)>) {
        let text = Some(format!("{}x", "\u{2000}".repeat(49_999)));
        let uuid = |i: usize| format!("abcdef00-0000-0000-0000-{i:012x}");
        let eight: Vec<String> = (0..8).map(uuid).collect();
        let sixteen: Vec<String> = (0..16).map(uuid).collect();
        let hundred = Some((0..100).map(|i| uuid(i % 75)).collect::<Vec<_>>());
        let path = format!("/Users/someone/Projects/app/docs/notes/{}.md", "x".repeat(60));
        let hand_documents: Vec<hand::Document> =
            (0..120).map(|_| hand::Document { path: path.clone(), absolute: true }).collect();
        let pruv_documents: Vec<pruv::Document> =
            (0..120).map(|_| pruv::Document { path: path.clone(), absolute: true }).collect();
        let hand_accept = hand::TextField::Text("accept".to_string());
        let pruv_accept = pruv::TextField::Text("accept".to_string());
        let hand_done = hand::TextField::Text("done".to_string());
        let pruv_done = pruv::TextField::Text("done".to_string());

        macro_rules! cell {
            ($label:expr, $count:expr, |$lane:ident, $i:ident| $body:expr) => {{
                let mut hand_f = |$i: usize| {
                    use hand as $lane;
                    $body
                };
                let mut pruv_f = |$i: usize| {
                    use pruv as $lane;
                    $body
                };
                match only {
                    Some((cell, lane)) if cell == $label => {
                        if lane == "hand" { timed($count, &mut hand_f); } else { timed($count, &mut pruv_f); }
                    }
                    Some(_) => {}
                    None => {
                        for round in 0..rounds {
                            let (h, p) = if round % 2 == 0 {
                                let h = timed($count, &mut hand_f);
                                (h, timed($count, &mut pruv_f))
                            } else {
                                let p = timed($count, &mut pruv_f);
                                (timed($count, &mut hand_f), p)
                            };
                            println!("{} round {}: hand {:.6}s Pruv {:.6}s {:.3}x allocs {}/{} peak {}/{}", $label,
                                     round + 1, h.0, p.0, p.0 / h.0, p.1, h.1, p.2, h.2);
                        }
                    }
                }
            }};
        }

        cell!("text_fits L", 200, |lane, _i| i64::from(lane::text_fits(black_box(&text), 0)));
        cell!("attachment_ids_ok M", 20_000, |lane, _i| i64::from(lane::attachment_ids_ok(black_box(&eight))));
        cell!("attachment_ids_ok L", 10_000, |lane, _i| i64::from(lane::attachment_ids_ok(black_box(&sixteen))));
        cell!("request_ids L", 3_000, |lane, _i| {
            lane::request_ids(black_box(ID), black_box(&hundred)).map_or(0, |kept| kept.len() as i64)
        });
        macro_rules! pair {
            ($label:expr, $count:expr, $hand:expr, $pruv:expr) => {{
                let mut hand_f = |_i: usize| $hand;
                let mut pruv_f = |_i: usize| $pruv;
                match only {
                    Some((cell, lane)) if cell == $label => {
                        if lane == "hand" { timed($count, &mut hand_f); } else { timed($count, &mut pruv_f); }
                    }
                    Some(_) => {}
                    None => {
                        for round in 0..rounds {
                            let (h, p) = if round % 2 == 0 {
                                let h = timed($count, &mut hand_f);
                                (h, timed($count, &mut pruv_f))
                            } else {
                                let p = timed($count, &mut pruv_f);
                                (timed($count, &mut hand_f), p)
                            };
                            println!("{} round {}: hand {:.6}s Pruv {:.6}s {:.3}x allocs {}/{} peak {}/{}", $label,
                                     round + 1, h.0, p.0, p.0 / h.0, p.1, h.1, p.2, h.2);
                        }
                    }
                }
            }};
        }
        pair!("terminal_signal tiny", 1_000_000,
              i64::from(hand::terminal_signal_ok(black_box(ID), black_box(&hand_done))),
              i64::from(pruv::terminal_signal_ok(black_box(ID), black_box(&pruv_done))));
        pair!("restart M", 5_000,
              hand::restart_session(black_box(ID), ID, hand::ListShape::Items, black_box(&hand_documents),
                                    &hand::IdField::Absent, &hand::IdField::Absent, hand::BoolField::Absent) as i64,
              pruv::restart_session(black_box(ID), ID, pruv::ListShape::Items, black_box(&pruv_documents),
                                    &pruv::IdField::Absent, &pruv::IdField::Absent, pruv::BoolField::Absent) as i64);
        pair!("respond_approval tiny", 500_000,
              i64::from(hand::respond_approval_ok(black_box(ID), ID, ID, ID, black_box(&hand_accept),
                  &hand::TextField::Absent, hand::ContentField::Absent, hand::AnswersShape::Absent, &Vec::new(),
                  hand::Flag::Absent, hand::Flag::Absent, hand::Flag::Absent, hand::Flag::Absent,
                  &hand::TextField::Absent, &hand::IdField::Absent, &hand::TextField::Absent)),
              i64::from(pruv::respond_approval_ok(black_box(ID), ID, ID, ID, black_box(&pruv_accept),
                  &pruv::TextField::Absent, pruv::ContentField::Absent, pruv::AnswersShape::Absent, &Vec::new(),
                  pruv::Flag::Absent, pruv::Flag::Absent, pruv::Flag::Absent, pruv::Flag::Absent,
                  &pruv::TextField::Absent, &pruv::IdField::Absent, &pruv::TextField::Absent)));
    }
}
