#![allow(dead_code)]
#[path = "@HAND@"] mod hand;
#[path = "@SOL@"] mod sol;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

struct Wire<'a>(std::str::SplitWhitespace<'a>);
impl Wire<'_> {
    fn word(&mut self) -> &str { self.0.next().unwrap() }
    fn num(&mut self) -> i64 { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.num() != 0 }
    fn text(&mut self) -> String {
        let s = self.word();
        if s == "-" { return String::new(); }
        String::from_utf8((0..s.len()).step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i+2], 16).unwrap()).collect()).unwrap()
    }
    fn list<T>(&mut self, f: fn(&mut Self) -> T) -> Vec<T> {
        (0..self.num()).map(|_| f(self)).collect()
    }
}
fn hex(s: &[u8]) -> String {
    if s.is_empty() { return "-".into(); }
    s.iter().map(|b| format!("{b:02x}")).collect()
}
fn nums(items: impl IntoIterator<Item = i64>) -> String {
    items.into_iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ")
}
#[derive(Default)]
struct Migrate {
    start: Vec<i64>, loaded: Vec<bool>, bound: Vec<bool>, n: i64,
    mode: Vec<i64>, order: Vec<i64>, count: Vec<i64>, checked: Vec<bool>, list: Vec<i64>,
}

macro_rules! lane {
    ($name:ident, $module:ident, $answer:expr, $skip_choose:expr) => {
        fn $name(m: &mut Migrate, line: &str) -> String {
            let mut w = Wire(line.split_whitespace());
            let op = w.word().to_owned();
            let mut changed = false;
            match op.as_str() {
                "init" => {
                    let start = w.list(Wire::num);
                    let loaded = w.list(Wire::flag);
                    let bound = w.list(Wire::flag);
                    let (r, t) = (loaded.len(), bound.len());
                    *m = Migrate { start, loaded, bound, n: 0, mode: vec![0;r],
                        order: vec![0;r], count: vec![0;r], checked: vec![false;t], list: vec![0;t] };
                    return "init".into();
                }
                "row" => m.n = $module::set_row_picked(w.num(), w.flag(), m.n, &m.start,
                    &mut m.mode, &mut m.order, &mut m.count, &mut m.checked),
                "thread" => m.n = $module::pick_thread(w.num(), w.num(), w.flag(), m.n, &m.start,
                    &m.loaded, &m.bound, &mut m.mode, &mut m.order, &mut m.count, &mut m.checked, &mut m.list),
                "prune" => (m.n, changed) = $module::prune_picked(&w.list(Wire::flag), m.n, &m.start,
                    &mut m.mode, &mut m.order, &mut m.count, &mut m.checked),
                "clear" => m.n = $module::clear_picked(&m.start, &mut m.mode, &mut m.count, &mut m.checked),
                "dedup" => return nums($module::dedup(&w.list(Wire::text), &w.list(Wire::text)).as_slice().iter().copied()),
                "shown" => return $module::shown_len(&w.text()).to_string(),
                "same" => return i64::from($module::same(&w.text(), &w.text())).to_string(),
                "disabled" => return i64::from($module::thread_disabled(w.flag(), w.flag())).to_string(),
                "question" | "choose" => {
                    let labels = w.list(Wire::text);
                    let start = w.list(Wire::num);
                    let multi = w.list(Wire::flag);
                    let other = w.list(Wire::text);
                    let mut other_on = w.list(Wire::flag);
                    let mut picked = w.list(Wire::flag);
                    let mut mockup = w.list(Wire::flag);
                    if op == "choose" {
                        if $skip_choose { return "off".into(); }
                        call_choose!($module, &labels, &start, &multi, &mut picked, &mut other_on, &mut mockup,
                            w.num(), w.num(), w.flag(), w.flag());
                        return nums(picked.into_iter().chain(other_on).chain(mockup).map(i64::from));
                    }
                    let headers = w.list(Wire::text);
                    let label = w.text();
                    let has_header = w.flag();
                    let header = w.text();
                    let ok = $module::answers_ok(&labels, &start, &picked, &multi, &other, &other_on);
                    let (q, o) = $module::find_option(&labels, &start, &headers, &label, has_header, &header);
                    let mut result = format!("{ok} {q} {o}");
                    for i in 0..multi.len() {
                        let answer = $module::answer_of(&labels, &picked, start[i], start[i+1], multi[i], &other[i], other_on[i]);
                        result.push(' ');
                        result.push_str(&$answer(answer));
                    }
                    return result;
                }
                _ => panic!("unknown operation {op}"),
            }
            let (folders, threads) = $module::picked_counts(m.n, &m.order, &m.mode, &m.count);
            let over = $module::picked_over(m.n, &m.order, &m.mode, &m.count);
            let rows = $module::picked_rows(m.n, &m.order, &m.mode, &m.count, &m.start, &m.list);
            let mut result = vec![i64::from(changed), folders, threads, over, rows.len() as i64];
            result.extend(rows.as_slice().iter().copied());
            for (r, span) in m.start.windows(2).enumerate() {
                let (lo, hi) = (span[0], span[1]);
                result.push($module::default_of(&m.bound, lo, hi));
                for i in 0..hi-lo {
                    result.push(i64::from($module::is_checked(m.mode[r], &m.bound, &m.checked, lo, hi, i)));
                }
            }
            nums(result)
        }
    };
}

macro_rules! call_choose {
    (sol, $($arg:expr),*) => {{ #[cfg(not(llvm))] sol::choose($($arg),*); }};
    ($module:ident, $($arg:expr),*) => { $module::choose($($arg),*); };
}
lane!(run_hand, hand, (|s: String| hex(s.as_bytes())), false);
#[cfg(not(llvm))]
lane!(run_sol, sol, (|s: String| hex(s.as_bytes())), false);
#[cfg(llvm)]
lane!(run_sol, sol, (|s: sol::pruv_owned::PruvOwned<u8>| hex(s.as_slice())), true);

macro_rules! bench_lane {
    ($name:ident, $m:ident) => {
        fn $name(cell: &str) -> f64 {
            const R: usize = 200;
            const T: usize = 100;
            let start: Vec<i64> = (0..=R).map(|r| (r * T) as i64).collect();
            let loaded = vec![true; R];
            let bound = vec![false; R * T];
            let mut mode = vec![2i64; R];
            let mut order: Vec<i64> = (0..R as i64).collect();
            let mut count = vec![T as i64; R];
            let mut checked = vec![true; R * T];
            let mut list: Vec<i64> = (0..R * T).map(|i| (i % T) as i64).collect();
            let n = R as i64;
            match cell {
                "picked_counts" => timed(200_000, || { black_box($m::picked_counts(black_box(n), &order, &mode, &count)); }),
                "picked_over" => timed(200_000, || { black_box($m::picked_over(black_box(n), &order, &mode, &count)); }),
                "pick_thread" => {
                    let mut k = 0u64;
                    timed(200_000, || {
                        let on = k % 2 == 1;
                        k += 1;
                        black_box($m::pick_thread(black_box(7), black_box(0), on, n, &start, &loaded, &bound,
                            &mut mode, &mut order, &mut count, &mut checked, &mut list));
                    })
                }
                "answer_of" => {
                    let labels: Vec<String> = (0..1000).map(|i| format!("option label {i}")).collect();
                    let picked = vec![true; 1000];
                    timed(5_000, || { drop(black_box($m::answer_of(&labels, &picked, 0, black_box(1000), true, " other text ", true))); })
                }
                "find_option" => {
                    let labels: Vec<String> = (0..4000).map(|i| format!(" Option Label {i} ")).collect();
                    let qstart: Vec<i64> = (0..=200).map(|q| q * 20).collect();
                    let headers: Vec<String> = (0..200).map(|q| format!("Header {q}")).collect();
                    timed(200, || { black_box($m::find_option(&labels, &qstart, &headers, black_box("option label 3999"), false, "")); })
                }
                "dedup" => {
                    let sources: Vec<String> = (0..R * T).map(|i| format!("source-{}", i % 3)).collect();
                    let threads: Vec<String> = (0..R * T).map(|i| format!("thread-{}", i / 2)).collect();
                    timed(100, || { drop(black_box($m::dedup(&sources, &threads))); })
                }
                _ => panic!("unknown cell {cell}"),
            }
        }
    };
}
bench_lane!(bench_hand, hand);
bench_lane!(bench_sol, sol);

fn timed(reps: u32, mut f: impl FnMut()) -> f64 {
    for _ in 0..reps / 10 + 1 { f(); }
    let at = Instant::now();
    for _ in 0..reps { f(); }
    at.elapsed().as_nanos() as f64 / reps as f64
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 4 && args[1] == "bench" {
        let run = if args[2] == "hand" { bench_hand } else { bench_sol };
        println!("{}", run(&args[3]));
        return;
    }
    let (mut hand, mut sol) = (Migrate::default(), Migrate::default());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", run_hand(&mut hand, &line), run_sol(&mut sol, &line));
    }
}
