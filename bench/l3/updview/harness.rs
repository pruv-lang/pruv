#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(ptr: *mut u8, old: usize, new: usize) {
    if !ptr.is_null() {
        ALLOCS.fetch_add(1, Relaxed);
        LIVE.fetch_sub(old, Relaxed);
        let previous = LIVE.fetch_add(new, Relaxed);
        PEAK.fetch_max(previous + new, Relaxed);
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = unsafe { System.realloc(ptr, layout, size) };
        allocated(ptr, layout.size(), size);
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

// ---------------------------------------------------------------- packet (neutral, lane independent)
fn decode(field: &str) -> String {
    let hex = field.strip_prefix('x').expect("hex text");
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(s: &str) -> String {
    let mut out = String::with_capacity(1 + 2 * s.len());
    out.push('x');
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

// The packet is read into the hand record types (the neutral host model); the Pruv lanes convert them outside the timed loop.
use hand as h;
type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn text(f: &mut It) -> String { decode(take(f)) }
fn otext(f: &mut It) -> Option<String> { match take(f) { "-" => None, x => Some(decode(x)) } }
fn flag(f: &mut It) -> bool { match take(f) { "1" => true, "0" => false, x => panic!("bad flag {x}") } }
fn num(f: &mut It) -> usize { take(f).parse().unwrap() }
fn wire(f: &mut It) -> Option<h::WireText> {
    match take(f) {
        "-" => None,
        "W" => {
            let key = text(f);
            let has_args = flag(f);
            let args = (0..num(f)).map(|_| {
                let name = text(f);
                let value = match take(f) { "S" => h::ArgVal::Str(text(f)), "N" => h::ArgVal::Num(text(f)), "O" => h::ArgVal::Other, x => panic!("bad arg {x}") };
                h::WireArg { name, value }
            }).collect();
            Some(h::WireText { key, has_args, args })
        }
        x => panic!("bad wire {x}"),
    }
}
fn list<T>(f: &mut It, mut one: impl FnMut(&mut It) -> T) -> Vec<T> { let n = num(f); (0..n).map(|_| one(f)).collect() }
fn phase(x: &str) -> h::Phase {
    match x {
        "off" => h::Phase::Off, "idle" => h::Phase::Idle, "checking" => h::Phase::Checking, "available" => h::Phase::Available, "downloading" => h::Phase::Downloading,
        "verifying" => h::Phase::Verifying, "ready" => h::Phase::Ready, "applying" => h::Phase::Applying, "error" => h::Phase::Error, _ => panic!("bad phase {x}"),
    }
}
fn failed(x: &str) -> Option<h::Failed> { Some(match x { "-" => return None, "check" => h::Failed::Check, "download" => h::Failed::Download, _ => panic!("bad failed {x}") }) }
fn startup(x: &str) -> Option<h::Startup> { Some(match x { "-" => return None, "observing" => h::Startup::Observing, "confirmed" => h::Startup::Confirmed, _ => panic!("bad startup {x}") }) }
fn waiting(x: &str) -> Option<h::Waiting> { Some(match x { "-" => return None, "install" => h::Waiting::Install, "other" => h::Waiting::Other, _ => panic!("bad waiting {x}") }) }
fn link(x: &str) -> Option<h::LinkReason> { Some(match x { "-" => return None, "deb" => h::LinkReason::Deb, "sandbox" => h::LinkReason::Sandbox, _ => panic!("bad link {x}") }) }
fn note_kind(x: &str) -> h::NoteKind {
    match x { "notice" => h::NoteKind::Notice, "new" => h::NoteKind::New, "improved" => h::NoteKind::Improved, "fixed" => h::NoteKind::Fixed, _ => panic!("bad kind {x}") }
}
fn outcome(x: &str) -> h::ROutcome {
    match x { "updated" => h::ROutcome::Updated, "rolled-back" => h::ROutcome::RolledBack, "held" => h::ROutcome::Held, "unknown" => h::ROutcome::Unknown, _ => panic!("bad outcome {x}") }
}
fn sstate(x: &str) -> h::SState {
    match x { "off" => h::SState::Off, "on" => h::SState::On, "paused" => h::SState::Paused, "needs-rejoin" => h::SState::NeedsRejoin, "locked" => h::SState::Locked, _ => panic!("bad sync state {x}") }
}
fn dkind(x: &str) -> h::DKind { match x { "desktop" => h::DKind::Desktop, "server" => h::DKind::Server, _ => panic!("bad device kind {x}") } }
fn key_storage(x: &str) -> h::KeyStorage {
    match x { "secure" => h::KeyStorage::Secure, "file" => h::KeyStorage::File, "none" => h::KeyStorage::NoStore, _ => panic!("bad key storage {x}") }
}
fn update(f: &mut It) -> h::Update {
    let (ph, auto_check, can_apply, build) = (phase(take(f)), flag(f), flag(f), text(f));
    let release = match take(f) { "-" => None, x => Some(x.parse::<i64>().unwrap()) };
    let (disabled_reason, disabled_reason_i18n, last_checked_at, last_error) = (otext(f), wire(f), otext(f), otext(f));
    let (failed, startup_update, waiting) = (failed(take(f)), startup(take(f)), waiting(take(f)));
    let available = match take(f) {
        "-" => None,
        "A" => {
            let (release, build, version, published_at, notes) = (take(f).parse().unwrap(), text(f), text(f), text(f), text(f));
            let (size, store_changes) = (num(f), flag(f));
            let changes = match take(f) {
                "-" => None,
                "C" => Some(h::Changes { version: text(f), items: list(f, |f| h::Note { kind: note_kind(take(f)), ko: text(f), en: text(f) }) }),
                x => panic!("bad changes {x}"),
            };
            Some(h::Available { release, build, version, published_at, notes, size, store_changes, changes, link_reason: link(take(f)) })
        }
        x => panic!("bad available {x}"),
    };
    let progress = match take(f) { "-" => None, "P" => Some(h::Progress { received: num(f), total: num(f) }), x => panic!("bad progress {x}") };
    let last_result = match take(f) {
        "-" => None,
        "L" => Some(h::LastResult { job_id: text(f), outcome: outcome(take(f)), from_build: text(f), to_build: text(f), at: text(f), reason: otext(f) }),
        x => panic!("bad result {x}"),
    };
    h::Update { phase: ph, auto_check, can_apply, current: h::Current { build, release }, disabled_reason, disabled_reason_i18n, last_checked_at, last_error, failed,
        startup_update, waiting, available, progress, last_result }
}
fn sync(f: &mut It) -> Option<h::Sync> {
    match take(f) {
        "-" => None,
        "S" => {
            let state = sstate(take(f));
            let (folder, vault_id, device_id, device_name) = (otext(f), otext(f), otext(f), otext(f));
            let items = h::Items { records: flag(f), attachments: flag(f), settings: flag(f) };
            let (last_push_at, last_pull_at, pending, missing_blobs, running) = (otext(f), otext(f), num(f), num(f), flag(f));
            let (error, error_i18n, failures) = (otext(f), wire(f), num(f));
            let devices = list(f, |f| h::Device { id: text(f), name: text(f), kind: dkind(take(f)), written_at: otext(f), self_: flag(f), excluded: flag(f) });
            let key_storage = key_storage(take(f));
            Some(h::Sync { state, folder, vault_id, device_id, device_name, items, last_push_at, last_pull_at, pending, missing_blobs, running, error, error_i18n, failures,
                devices, key_storage, vault_too_new: flag(f) })
        }
        x => panic!("bad sync {x}"),
    }
}

enum Case {
    Update(h::Update),
    Meta(h::Meta),
}

impl Case {
    fn read(line_text: &str) -> Case {
        let mut f = line_text.split_ascii_whitespace();
        let case = match take(&mut f) {
            "u" => Case::Update(update(&mut f)),
            "m" => {
                let f = &mut f;
                let logins = list(f, |f| h::Login { engine: text(f), name: otext(f), removed: flag(f), credit_use: flag(f) });
                let sync = sync(f);
                let about_has_update = flag(f);
                let update = match take(f) { "-" => None, "U" => Some(update(f)), x => panic!("bad update {x}") };
                Case::Meta(h::Meta { logins, sync, about_has_update, update })
            }
            x => panic!("bad case {x}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

// Record conversion from the host model; `t`, `opt` and `list` are the lane's text, option and list builders.
macro_rules! convert {
    ($e:path) => {
        use $e as e;
        fn wire(x: &h::WireText) -> e::WireText {
            e::WireText { key: t(&x.key), has_args: x.has_args, args: list(&x.args, |a| e::WireArg { name: t(&a.name), value: match &a.value {
                h::ArgVal::Str(s) => e::ArgVal::Str(t(s)), h::ArgVal::Num(s) => e::ArgVal::Num(t(s)), h::ArgVal::Other => e::ArgVal::Other } }) }
        }
        fn note(n: &h::Note) -> e::Note {
            e::Note { kind: match n.kind { h::NoteKind::Notice => e::NoteKind::Notice, h::NoteKind::New => e::NoteKind::New, h::NoteKind::Improved => e::NoteKind::Improved,
                h::NoteKind::Fixed => e::NoteKind::Fixed }, ko: t(&n.ko), en: t(&n.en) }
        }
        fn available(a: &h::Available) -> e::Available {
            e::Available { release: a.release, build: t(&a.build), version: t(&a.version), published_at: t(&a.published_at), notes: t(&a.notes), size: a.size,
                store_changes: a.store_changes, changes: opt(&a.changes, |c| e::Changes { version: t(&c.version), items: list(&c.items, note) }),
                link_reason: a.link_reason.as_ref().map(|r| match r { h::LinkReason::Deb => e::LinkReason::Deb, h::LinkReason::Sandbox => e::LinkReason::Sandbox }) }
        }
        fn update(u: &h::Update) -> e::Update {
            e::Update {
                phase: match u.phase {
                    h::Phase::Off => e::Phase::Off, h::Phase::Idle => e::Phase::Idle, h::Phase::Checking => e::Phase::Checking, h::Phase::Available => e::Phase::Available,
                    h::Phase::Downloading => e::Phase::Downloading, h::Phase::Verifying => e::Phase::Verifying, h::Phase::Ready => e::Phase::Ready,
                    h::Phase::Applying => e::Phase::Applying, h::Phase::Error => e::Phase::Error },
                auto_check: u.auto_check, can_apply: u.can_apply, current: e::Current { build: t(&u.current.build), release: u.current.release },
                disabled_reason: opt(&u.disabled_reason, |s| t(s)), disabled_reason_i18n: opt(&u.disabled_reason_i18n, wire),
                last_checked_at: opt(&u.last_checked_at, |s| t(s)), last_error: opt(&u.last_error, |s| t(s)),
                failed: u.failed.as_ref().map(|v| match v { h::Failed::Check => e::Failed::Check, h::Failed::Download => e::Failed::Download }),
                startup_update: u.startup_update.as_ref().map(|v| match v { h::Startup::Observing => e::Startup::Observing, h::Startup::Confirmed => e::Startup::Confirmed }),
                waiting: u.waiting.as_ref().map(|v| match v { h::Waiting::Install => e::Waiting::Install, h::Waiting::Other => e::Waiting::Other }),
                available: opt(&u.available, available), progress: opt(&u.progress, |p| e::Progress { received: p.received, total: p.total }),
                last_result: opt(&u.last_result, |r| e::LastResult { job_id: t(&r.job_id), outcome: match r.outcome {
                    h::ROutcome::Updated => e::ROutcome::Updated, h::ROutcome::RolledBack => e::ROutcome::RolledBack, h::ROutcome::Held => e::ROutcome::Held,
                    h::ROutcome::Unknown => e::ROutcome::Unknown }, from_build: t(&r.from_build), to_build: t(&r.to_build), at: t(&r.at), reason: opt(&r.reason, |s| t(s)) }),
            }
        }
        fn sync(s: &h::Sync) -> e::Sync {
            e::Sync {
                state: match s.state { h::SState::Off => e::SState::Off, h::SState::On => e::SState::On, h::SState::Paused => e::SState::Paused,
                    h::SState::NeedsRejoin => e::SState::NeedsRejoin, h::SState::Locked => e::SState::Locked },
                folder: opt(&s.folder, |v| t(v)), vault_id: opt(&s.vault_id, |v| t(v)), device_id: opt(&s.device_id, |v| t(v)), device_name: opt(&s.device_name, |v| t(v)),
                items: e::Items { records: s.items.records, attachments: s.items.attachments, settings: s.items.settings },
                last_push_at: opt(&s.last_push_at, |v| t(v)), last_pull_at: opt(&s.last_pull_at, |v| t(v)), pending: s.pending, missing_blobs: s.missing_blobs, running: s.running,
                error: opt(&s.error, |v| t(v)), error_i18n: opt(&s.error_i18n, wire), failures: s.failures,
                devices: list(&s.devices, |d| e::Device { id: t(&d.id), name: t(&d.name), kind: match d.kind { h::DKind::Desktop => e::DKind::Desktop, h::DKind::Server => e::DKind::Server },
                    written_at: opt(&d.written_at, |v| t(v)), self_: d.self_, excluded: d.excluded }),
                key_storage: match s.key_storage { h::KeyStorage::Secure => e::KeyStorage::Secure, h::KeyStorage::File => e::KeyStorage::File, h::KeyStorage::NoStore => e::KeyStorage::NoStore },
                vault_too_new: s.vault_too_new,
            }
        }
        fn meta(m: &h::Meta) -> e::Meta {
            e::Meta { logins: list(&m.logins, |l| e::Login { engine: t(&l.engine), name: opt(&l.name, |v| t(v)), removed: l.removed, credit_use: l.credit_use }),
                sync: opt(&m.sync, sync), about_has_update: m.about_has_update, update: opt(&m.update, update) }
        }
        pub enum Rec { Update(e::Update), Meta(e::Meta) }
        pub fn rec(c: &Case) -> Rec {
            match c { Case::Update(u) => Rec::Update(update(u)), Case::Meta(m) => Rec::Meta(meta(m)) }
        }
        pub fn exec(r: &Rec) -> String {
            match r {
                Rec::Update(u) => sol::update_view_of(u).as_str().to_string(),
                Rec::Meta(m) => sol::settings_meta_parts(m).as_str().to_string(),
            }
        }
        // timed: the shaped text is dropped as returned (no copy).
        pub fn shape(r: &Rec) {
            match r {
                Rec::Update(u) => { black_box(sol::update_view_of(black_box(u))); }
                Rec::Meta(m) => { black_box(sol::settings_meta_parts(black_box(m))); }
            }
        }
    };
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    pub fn exec(r: &Rec) -> String {
        match r.0 { Case::Update(u) => h::update_view_of(u), Case::Meta(m) => h::settings_meta_parts(m) }
    }
    pub fn shape(r: &Rec) {
        match r.0 {
            Case::Update(u) => { black_box(h::update_view_of(black_box(u))); }
            Case::Meta(m) => { black_box(h::settings_meta_parts(black_box(m))); }
        }
    }
}

mod ad_sol {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    convert!(super::sol);
}

// ---------------------------------------------------------------- perf cells (smoke)
// update_view_of_S: idle, no available, 1e6 calls. _M: available with 200 change notes, a 4 KiB disabledReason and lastError holding paths, i18n args to
// scrub, a lastResult, 1e4 calls. _L: 2000 change notes with 64 KiB notes text, 100 calls. settings_meta_parts_M: 20 logins with 1 KiB names holding paths,
// a sync view with 200 devices and an error, an update as in update_view_of_M, 1e4 calls.
fn some(s: &str) -> Option<String> { Some(s.to_string()) }
fn clip(s: &str, n: usize) -> String { let mut n = n.min(s.len()); while !s.is_char_boundary(n) { n -= 1; } s[..n].to_string() }
fn update_case(kind: char) -> h::Update {
    let mut u = h::Update { phase: h::Phase::Idle, auto_check: true, can_apply: false, current: h::Current { build: "2026.12.10-b0042".into(), release: Some(42) },
        disabled_reason: None, disabled_reason_i18n: None, last_checked_at: some("2026-12-10T03:04:05.000Z"), last_error: None, failed: None, startup_update: None,
        waiting: None, available: None, progress: None, last_result: None };
    if kind == 'S' { return u; }
    let notes = if kind == 'L' { 2000 } else { 200 };
    let path_text = "설치 중 /Users/me/Library/Application Support/Lair/updates/job-0042/result.json 를 못 읽음 (\"~/x\") ";
    u.phase = h::Phase::Error;
    u.disabled_reason = some(&clip(&path_text.repeat(4096 / path_text.len() + 1), 4096));
    u.disabled_reason_i18n = Some(h::WireText { key: "settingsPanels.update.disabled".into(), has_args: true, args: vec![
        h::WireArg { name: "path".into(), value: h::ArgVal::Str("/Users/me/Applications/Lair.app".into()) },
        h::WireArg { name: "count".into(), value: h::ArgVal::Num("3".into()) },
        h::WireArg { name: "why".into(), value: h::ArgVal::Str("open (/a/b) 실패".into()) }] });
    u.last_error = some(&clip(&path_text.repeat(4096 / path_text.len() + 1), 4096));
    u.failed = Some(h::Failed::Download);
    u.available = Some(h::Available { release: 43, build: "2026.12.11-b0043".into(), version: "1.9.0".into(), published_at: "2026-12-11T00:00:00.000Z".into(),
        notes: if kind == 'L' { clip(&"새 기능과 고친 점 \"요약\" 글\n".repeat(64 * 1024 / 20 + 1), 64 * 1024) } else { "새 기능과 고친 점".into() }, size: 123_456_789, store_changes: true,
        changes: Some(h::Changes { version: "1.9.0".into(), items: (0..notes).map(|i| h::Note { kind: match i % 4 { 0 => h::NoteKind::Notice, 1 => h::NoteKind::New, 2 => h::NoteKind::Improved, _ => h::NoteKind::Fixed },
            ko: format!("변경 {i}: 화면이 빨라졌어요 \"quote\""), en: format!("Change {i}: the view is faster") }).collect() }),
        link_reason: Some(h::LinkReason::Deb) });
    u.progress = Some(h::Progress { received: 1_000_000, total: 123_456_789 });
    u.last_result = Some(h::LastResult { job_id: "job-0042".into(), outcome: h::ROutcome::RolledBack, from_build: "b0041".into(), to_build: "b0042".into(), at: "2026-12-10T03:04:05.000Z".into(),
        reason: some("새 판이 못 떠서 /Users/me/previous 로 돌아감") });
    u
}
fn meta_case() -> h::Meta {
    let path_name = "내 계정 /Users/me/.lair/accounts/acc_1/auth.json ";
    h::Meta {
        logins: (0..20).map(|i| h::Login { engine: format!("engine{i}"), name: if i % 5 == 4 { None } else { some(&clip(&path_name.repeat(1024 / path_name.len() + 1), 1024)) },
            removed: i % 7 == 0, credit_use: i % 3 == 0 }).collect(),
        sync: Some(h::Sync { state: h::SState::On, folder: some("/Users/me/Sync"), vault_id: some("vault-1"), device_id: some("dev-1"), device_name: some("내 맥"),
            items: h::Items { records: true, attachments: true, settings: false }, last_push_at: some("2026-12-10T03:04:05.000Z"), last_pull_at: some("2026-12-10T03:04:00.000Z"),
            pending: 4, missing_blobs: 1, running: false, error: some("폴더 /Users/me/Sync 에 쓸 수 없음 (EACCES)"),
            error_i18n: Some(h::WireText { key: "sync.error.write".into(), has_args: true, args: vec![h::WireArg { name: "folder".into(), value: h::ArgVal::Str("/Users/me/Sync".into()) }] }),
            failures: 2, devices: (0..200).map(|i| h::Device { id: format!("dev-{i:04}"), name: format!("기기 {i}"), kind: if i % 2 == 0 { h::DKind::Desktop } else { h::DKind::Server },
                written_at: some("2026-12-10T03:04:05.000Z"), self_: i == 0, excluded: i % 9 == 0 }).collect(),
            key_storage: h::KeyStorage::Secure, vault_too_new: false }),
        about_has_update: true, update: Some(update_case('M')),
    }
}
fn cell_case(name: &str) -> Case {
    match name {
        "update_view_of_S" => Case::Update(update_case('S')),
        "update_view_of_M" => Case::Update(update_case('M')),
        "update_view_of_L" => Case::Update(update_case('L')),
        "settings_meta_parts_M" => Case::Meta(meta_case()),
        other => panic!("unknown cell {other}"),
    }
}
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let case = cell_case(name);
            let r = $a::rec(&case);
            bench(lane, name, rounds, calls, || $a::shape(&r));
        }
    }};
}
fn bench(lane: &str, cell_name: &str, rounds: usize, calls: usize, mut run: impl FnMut()) {
    let mut times = Vec::with_capacity(rounds);
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        for _ in 0..calls { run(); }
        times.push(start.elapsed().as_nanos());
    }
    let allocs = ALLOCS.load(Relaxed) - allocs;
    let peak = PEAK.load(Relaxed).saturating_sub(baseline);
    times.sort_unstable();
    println!(r#"{{"lane":"{lane}","cell":"{cell_name}","median_ns":{},"allocs_per_round":{},"peak_heap_bytes":{peak}}}"#,
             times[rounds / 2], allocs as f64 / rounds as f64);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => {
            let packet = std::fs::read_to_string(&args[2]).unwrap();
            for line in packet.lines() {
                let case = Case::read(line);
                println!("{}|{}", hex(&ad_hand::exec(&ad_hand::rec(&case))), hex(&ad_sol::exec(&ad_sol::rec(&case))));
            }
        }
        Some("perf") => {
            let cell_name = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            assert!(rounds > 0 && calls > 0);
            let selected = args.get(5).map(String::as_str);
            if selected.is_none() || selected == Some("hand") { (perf_cells!(ad_hand))(cell_name, "hand", rounds, calls); }
            if selected.is_none() || selected == Some("pruv") { (perf_cells!(ad_sol))(cell_name, "pruv", rounds, calls); }
        }
        _ => panic!("usage: runner cases <file> | perf <cell> <rounds> <calls> [hand|pruv]"),
    }
}
