#![allow(dead_code, unused_imports)]
#[path = "@HAND@"] mod hand;
#[path = "@SOL@"] mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
#[global_allocator]
static ALLOCATOR: Counting = Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc_zeroed(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, new_size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) { System.dealloc(ptr, layout) }
}

trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
#[cfg(llvm)]
impl Bytes for sol::pruv_owned::PruvText {
    fn bytes(&self) -> &[u8] { self.as_slice() }
}
fn text(s: &impl Bytes) -> String {
    let mut out = String::from("s");
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn option(value: Option<String>) -> String {
    value.as_ref().map_or_else(|| "N".into(), text)
}
fn list(strings: &[String]) -> String {
    let mut out = strings.len().to_string();
    for s in strings { write!(out, " {}", text(s)).unwrap(); }
    out
}

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Tokens<'a> {
    fn next(&mut self) -> &'a str { self.0.next().unwrap() }
    fn number<T: std::str::FromStr>(&mut self) -> T { self.next().parse().ok().unwrap() }
    fn flag(&mut self) -> bool {
        match self.next() { "0" => false, "1" => true, _ => panic!("invalid flag") }
    }
    fn decode(word: &str) -> String {
        let hex = word.strip_prefix('s').unwrap();
        assert_eq!(hex.len() % 2, 0);
        String::from_utf8((0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()).unwrap()
    }
    fn text(&mut self) -> String { Self::decode(self.next()) }
    fn option(&mut self) -> Option<String> {
        let word = self.next();
        (word != "N").then(|| Self::decode(word))
    }
    fn list<T>(&mut self, mut read: impl FnMut(&mut Self) -> T) -> Vec<T> {
        let n = self.number();
        (0..n).map(|_| read(self)).collect()
    }
}

mod standard {
    pub type Vector<T> = Vec<T>;
    pub type Text = String;
    pub type OptionalField = Option<String>;
    pub fn vector<T>(values: Vec<T>) -> Vector<T> { values }
    pub fn text(value: String) -> Text { value }
    pub fn optional_field(value: Option<String>) -> OptionalField { value }
}
#[cfg(llvm)]
mod native {
    use super::sol::{pruv_elements::PruvOption, pruv_owned::{PruvOwned, PruvText}};
    pub type Vector<T> = PruvOwned<T>;
    pub type Text = PruvText;
    pub type OptionalField = PruvOption<Text>;
    pub fn vector<T: super::sol::pruv_owned::PruvElement>(values: Vec<T>) -> Vector<T> {
        let mut out = PruvOwned::with_capacity(values.len().max(1));
        for value in values { out.push(value); }
        out
    }
    pub fn text(value: String) -> Text { PruvOwned::from_str(&value) }
    pub fn optional_field(value: Option<String>) -> OptionalField {
        match value {
            Some(value) => PruvOption::Some(text(value)),
            None => PruvOption::None,
        }
    }
}

macro_rules! lane {
    ($module:ident, $api:ident, $records:path, $storage:ident) => {
        mod $module {
            use super::*;
            use super::$storage as storage;
            use $records as records;
            use records::{Access, Invite, InviteState, Person, Role};
            // The LLVM bindings keep value-only results in sol and use ABI
            // record types (including their field enums) in pruv_elements.
            use super::$api::{Devices, DrawKind, ReachKind, Remain};

            fn role(p: &mut Tokens) -> Role {
                match p.number::<u8>() { 0 => Role::Editor, 1 => Role::Viewer, _ => panic!("role") }
            }
            fn access(p: &mut Tokens) -> Access {
                Access { project_id: storage::text(p.text()), role: role(p) }
            }
            fn people(p: &mut Tokens) -> storage::Vector<Person> {
                storage::vector(p.list(|p| Person {
                    id: storage::text(p.text()), name: storage::text(p.text()), removed: p.flag(),
                    here: p.flag(), access: storage::vector(p.list(access)),
                    device_ids: storage::vector(p.list(|p| storage::text(p.text()))),
                }))
            }
            fn invites(p: &mut Tokens) -> storage::Vector<Invite> {
                storage::vector(p.list(|p| Invite {
                    id: storage::text(p.text()), person_id: storage::text(p.text()), has_role: p.flag(),
                    role: role(p), name: storage::text(p.text()),
                    project_id: storage::optional_field(p.option()),
                    state: match p.number::<u8>() {
                        0 => InviteState::Open, 1 => InviteState::Used, 2 => InviteState::Expired,
                        3 => InviteState::Revoked, _ => panic!("state"),
                    },
                }))
            }
            fn remaining(value: Remain) -> (&'static str, i64) {
                use Remain::*;
                match value {
                    Expired => ("expired", 0),
                    Days(n) => ("days", n),
                    Hours(n) => ("hours", n),
                    Minutes(n) => ("minutes", n),
                }
            }
            fn reach(value: ReachKind) -> &'static str {
                use ReachKind::*;
                match value {
                    Off => "off", NoWebOrigin => "noWebOrigin", Failed => "failed",
                    Partial => "partial", Reachable => "reachable",
                }
            }
            // Top-level Vec<String> and Option<String> use ordinary Rust
            // types in both bindings. Their record fields use lane storage.
            pub fn evaluate(line: &str) -> String {
                let mut p = Tokens(line.split_whitespace());
                let output = match p.next() {
                    "remaining" => {
                        let (kind, n) = remaining($api::remaining(p.number()));
                        if kind == "expired" { kind.into() } else { format!("{kind}:{n}") }
                    }
                    "identity_text" => text(&$api::identity_text(&p.option(), &p.text())),
                    "device_count" => {
                        use Devices::*;
                        let has = p.flag();
                        let access = storage::vector(p.list(access));
                        match $api::device_count(has, &access, p.number(), p.number(), p.number()) {
                            Plain(n) => format!("plain:{n}"),
                            Limited(n, limit) => format!("limited:{n}:{limit}"),
                        }
                    }
                    "visible_people" => list(&$api::visible_people(&people(&mut p))),
                    "here_people" => list(&$api::here_people(&people(&mut p), &p.text())),
                    "project_invites" => list(&$api::project_invites(&invites(&mut p), &p.text())),
                    "reach" => reach($api::reach(p.flag(), p.flag(), &p.list(Tokens::text),
                        &p.list(Tokens::text), &p.list(Tokens::text))).into(),
                    "listen_failures" => list(&$api::listen_failures(p.flag(), p.flag(), p.flag(),
                        &p.option(), p.flag(), p.flag(), &p.option())),
                    "enable_notice" => {
                        let parts = $api::enable_notice(&p.list(Tokens::text), &p.text());
                        option(if parts.is_empty() { None } else { Some(parts.join(" · ")) })
                    }
                    "problem_text" => option($api::problem_text(p.flag(), &p.text(), &p.option())),
                    "candidates" => list(&$api::candidates(&people(&mut p), &p.text())),
                    "who_reset" => text(&$api::who_reset(&p.text(), &p.list(Tokens::text), &p.text())),
                    "create_disabled" => $api::create_disabled(p.flag(), p.flag(), &p.text()).to_string(),
                    "device_names" => list(&$api::device_names(&p.list(Tokens::text),
                        &p.list(Tokens::text), &p.list(Tokens::text))),
                    "open_device_invites" => list(&$api::open_device_invites(&invites(&mut p), &p.text())),
                    "device_draw" => {
                        use DrawKind::*;
                        match $api::device_draw(p.flag(), p.flag(), p.flag(), p.flag()) {
                            Checking => "checking", Created => "created", CreatedBlocked => "createdBlocked",
                            Blocked => "blocked", FormWarn => "formWarn", Form => "form",
                        }.into()
                    }
                    _ => panic!("unknown operation"),
                };
                assert!(p.0.next().is_none(), "unused packet fields");
                output
            }

            pub fn perf(rounds: usize, calls: usize, cell: &str) {
                match cell {
                    "remaining-tiny" => {
                        let times = [-1, 0, 1, 60_000, 3_600_000, 172_800_000, 30 * 86_400_000];
                        measure(rounds, calls, |i| {
                            let (kind, n) = remaining($api::remaining(black_box(times[i % times.len()])));
                            n as u64 + kind.len() as u64
                        });
                    }
                    "reach-S" => {
                        let origins: Vec<_> = (0..33).map(|n| (0..n)
                            .map(|i| format!("https://host{i}.example")).collect::<Vec<_>>()).collect();
                        let failures = vec![String::from("listen failure")];
                        let empty = Vec::new();
                        measure(rounds, calls, |i| {
                            let n = i % origins.len();
                            let errors = if i % 3 == 0 { &failures } else { &empty };
                            let kind = $api::reach(black_box(i % 7 != 0), i % 11 == 0,
                                black_box(&origins[n]), black_box(&origins[n / 2]), black_box(errors));
                            reach(kind).len() as u64
                        });
                    }
                    "here_people-S" | "here_people-M" => {
                        let max = if cell == "here_people-S" { 32 } else { 256 };
                        let grid: Vec<_> = [0, max / 4, max / 2, max].into_iter().map(|size| {
                            storage::vector((0..size).map(|i| Person {
                                id: storage::text(format!("id{i}")), name: storage::text(format!("이름{i}")),
                                removed: i % 5 == 0, here: false,
                                access: storage::vector((0..i % 9).map(|j| Access {
                                    project_id: storage::text(format!("project{j}")), role: Role::Viewer,
                                }).collect()),
                                device_ids: storage::vector(Vec::new()),
                            }).collect())
                        }).collect();
                        measure(rounds, calls, |i| {
                            let ids = $api::here_people(black_box(&grid[i % grid.len()]), black_box("project3"));
                            black_box(&ids);
                            ids.len() as u64
                        });
                    }
                    _ => panic!("unknown cell"),
                }
            }
        }
    };
}

lane!(manual, hand, crate::hand, standard);
#[cfg(not(llvm))]
lane!(compiled, sol, crate::sol, standard);
#[cfg(llvm)]
lane!(compiled, sol, crate::sol::pruv_elements, native);

fn measure(rounds: usize, calls: usize, mut call: impl FnMut(usize) -> u64) {
    assert!(rounds > 0 && calls > 0);
    let mut samples = Vec::with_capacity(rounds);
    let mut allocations = 0;
    let mut check = 0_u64;
    for _ in 0..rounds {
        let before = ALLOCS.load(Ordering::Relaxed);
        let start = Instant::now();
        for i in 0..calls { check = check.wrapping_add(black_box(call(i))); }
        let elapsed = start.elapsed().as_nanos();
        allocations += ALLOCS.load(Ordering::Relaxed) - before;
        samples.push(elapsed);
    }
    samples.sort_unstable();
    println!(r#"{{"median_ns":{},"allocs_per_round":{},"check":{check}}}"#,
        samples[rounds / 2], allocations as f64 / rounds as f64);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let file = std::fs::File::open(&args[2]).unwrap();
            for line in BufReader::new(file).lines() {
                let line = line.unwrap();
                println!("{}|{}", manual::evaluate(&line), compiled::evaluate(&line));
            }
        }
        "perf" => {
            let rounds = args[2].parse().unwrap();
            let calls = args[3].parse().unwrap();
            match args[5].as_str() {
                "hand" => manual::perf(rounds, calls, &args[4]),
                "pruv" => compiled::perf(rounds, calls, &args[4]),
                _ => panic!("unknown lane"),
            }
        }
        _ => panic!("expected cases or perf"),
    }
}
