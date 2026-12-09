#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// Neutral case data; each lane's `ty` module turns it into that lane's records before any timed run.
#[derive(Clone)]
pub enum ActorD {
    Owner { key: String, place: String, read_only: bool },
    Participant { key: String, person_id: String, name: String, hash0: u8 },
}
#[derive(Clone)]
pub struct PeerD { pub client_id: String, pub actor: ActorD, pub role: &'static str, pub anchor: Option<usize>, pub head: Option<usize>, pub version: Option<usize> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum St { NotShared, Lookup, Hit, Fetch, Stale, Retry, Store }

fn opt(v: Option<usize>) -> String { v.map_or("~".to_string(), |n| n.to_string()) }
fn hash0_of(a: &ActorD) -> u8 { match a { ActorD::Owner { .. } => 0, ActorD::Participant { hash0, .. } => *hash0 } }

macro_rules! names_of {
    ($sol:ident) => {
        pub fn role_name(r: $sol::Role) -> &'static str { match r { $sol::Role::Owner => "owner", $sol::Role::Editor => "editor", $sol::Role::Viewer => "viewer" } }
        pub fn role_in(r: &str) -> $sol::Role { match r { "owner" => $sol::Role::Owner, "editor" => $sol::Role::Editor, _ => $sol::Role::Viewer } }
        pub fn access_in(r: &str) -> Option<$sol::Access> { match r { "editor" => Some($sol::Access::Editor), "viewer" => Some($sol::Access::Viewer), _ => None } }
        pub fn refuse_name(r: $sol::Refuse) -> &'static str {
            match r { $sol::Refuse::SharedProjectOnly => "shared-only", $sol::Refuse::ViewOnlyDevice => "view-only",
                $sol::Refuse::NoEditPermission => "no-edit", $sol::Refuse::MixedLineEndings => "mixed" }
        }
        pub fn st(s: $sol::ScopeStep) -> St {
            match s { $sol::ScopeStep::NotShared => St::NotShared, $sol::ScopeStep::Lookup => St::Lookup, $sol::ScopeStep::Hit => St::Hit,
                $sol::ScopeStep::Fetch => St::Fetch, $sol::ScopeStep::Stale => St::Stale, $sol::ScopeStep::Retry => St::Retry,
                $sol::ScopeStep::Store => St::Store }
        }
        pub fn kind_in(a: &ActorD) -> $sol::Kind { match a { ActorD::Owner { .. } => $sol::Kind::Owner, ActorD::Participant { .. } => $sol::Kind::Participant } }
        pub fn color(a: &ActorD) -> u8 { sol::color_of(kind_in(a), hash0_of(a)) }
        pub fn same(p: &A, a: &A) -> bool { sol::same_peer(p, a) }
        pub fn begin(registered: bool) -> St { st(sol::scope_begin(registered)) }
        pub fn lookup(attempt: usize, at: Option<i64>, now: i64) -> St { st(sol::scope_lookup(attempt, at, now)) }
        pub fn fetched(ok: bool, before: u64, now: u64, registered: bool) -> St { st(sol::scope_fetched(ok, before, now, registered)) }
    };
}

// hand: struct-variant Actor, &[Peer], Option<Wire> with OwnerAt { place }; rs/rust: the crate's tuple-variant Actor,
// Peer behind &Vec, Wire as a struct {key, place} (LMAPPLAN108-G1); rs/llvm: pruv_elements records in PruvOwned.
#[cfg(lane_hand)]
mod ty {
    use super::{hash0_of, opt, sol, ActorD, PeerD, St};
    names_of!(sol);
    pub type A = sol::Actor;
    pub type Peers = Vec<sol::Peer>;
    fn scope(owner: bool, role: &str) -> sol::Scope { sol::Scope { owner, role: access_in(role) } }
    pub fn role_of_lane(registered: bool, a: &A, owner: bool, role: &str) -> String {
        match sol::role_of(registered, a, &scope(owner, role)) { Ok(r) => format!("{},{}", role_name(r.role), r.can_edit as u8), Err(e) => refuse_name(e).to_string() }
    }
    pub fn actor(a: &ActorD) -> A {
        match a {
            ActorD::Owner { key, place, read_only } => sol::Actor::Owner { key: key.clone(), place: place.clone(), read_only: *read_only },
            ActorD::Participant { key, person_id, name, .. } => sol::Actor::Participant { key: key.clone(), person_id: person_id.clone(), name: name.clone() },
        }
    }
    fn wire(w: Option<sol::Wire>) -> String {
        match w { None => "~".into(), Some(sol::Wire::Owner) => "owner".into(), Some(sol::Wire::OwnerWindow) => "window".into(),
            Some(sol::Wire::OwnerAt { place }) => format!("at:{}", super::hex(&place)) }
    }
    pub fn names(a: &ActorD, fp: bool) -> String {
        let x = actor(a);
        format!("{}|{}", super::hex(&sol::name_of(&x, fp)), wire(sol::name_wire(&x, fp)))
    }
    pub fn peers(list: &[PeerD]) -> Peers {
        list.iter().map(|p| sol::Peer { client_id: p.client_id.clone(), actor: actor(&p.actor), hash0: hash0_of(&p.actor), role: role_in(p.role),
            anchor: p.anchor, head: p.head, version: p.version }).collect()
    }
    pub fn peers_len(p: &Peers, fp: bool) -> usize {
        let out = sol::peers_of(p, fp);
        out.len() + out.last().map_or(0, |o| o.name.len() + o.color as usize)
    }
    pub fn peers_out(p: &Peers, fp: bool) -> Vec<String> {
        sol::peers_of(p, fp).into_iter().map(|o| format!("{},{},{},{},{},{},{},{}", super::hex(&o.client_id), super::hex(&o.name), wire(o.name_i18n),
            role_name(o.role), o.color, opt(o.anchor), opt(o.head), opt(o.version))).collect()
    }
    pub fn need_edit_lane(registered: bool, a: &A, owner: bool, role: &str, mixed: bool) -> String {
        match sol::need_edit(registered, a, &scope(owner, role), mixed) { Ok(r) => role_name(r).to_string(), Err(e) => refuse_name(e).to_string() }
    }
    pub fn behind(v: usize, bv: usize, hb: usize) -> (u8, usize) {
        match sol::behind(v, bv, hb) { sol::Behind::Updates { from } => (0, from), sol::Behind::Same => (1, 0), sol::Behind::Reset => (2, 0) }
    }
    pub fn prune(ats: &[i64], now: i64) -> Vec<usize> { sol::scope_prune(ats, now) }
    pub fn prune_len(ats: &[i64], now: i64) -> usize { sol::scope_prune(ats, now).len() }
}

#[cfg(all(not(lane_hand), not(lane_llvm)))]
mod ty {
    use super::{hash0_of, opt, sol, ActorD, PeerD, St};
    names_of!(sol);
    pub type A = sol::Actor;
    pub type Peers = Vec<sol::Peer>;
    fn scope(owner: bool, role: &str) -> sol::Scope { sol::Scope { owner, role: access_in(role) } }
    pub fn actor(a: &ActorD) -> A {
        match a {
            ActorD::Owner { key, place, read_only } => sol::Actor::Owner(key.clone(), place.clone(), *read_only),
            ActorD::Participant { key, person_id, name, .. } => sol::Actor::Participant(key.clone(), person_id.clone(), name.clone()),
        }
    }
    fn wire(key: Option<sol::WireKey>, place: &str) -> String {
        match key { None => "~".into(), Some(sol::WireKey::Owner) => "owner".into(), Some(sol::WireKey::OwnerWindow) => "window".into(),
            Some(sol::WireKey::OwnerAt) => format!("at:{}", super::hex(place)) }
    }
    pub fn names(a: &ActorD, fp: bool) -> String {
        let x = actor(a);
        let w = sol::name_wire(&x, fp);
        format!("{}|{}", super::hex(&sol::name_of(&x, fp)), match w { Some(w) => wire(Some(w.key), &w.place), None => wire(None, "") })
    }
    pub fn peers(list: &[PeerD]) -> Peers {
        list.iter().map(|p| sol::Peer { client_id: p.client_id.clone(), actor: actor(&p.actor), hash0: hash0_of(&p.actor), role: role_in(p.role),
            anchor: p.anchor, head: p.head, version: p.version }).collect()
    }
    pub fn peers_len(p: &Peers, fp: bool) -> usize {
        let out = sol::peers_of(p, fp);
        out.len() + out.last().map_or(0, |o| o.name.len() + o.color as usize)
    }
    pub fn peers_out(p: &Peers, fp: bool) -> Vec<String> {
        sol::peers_of(p, fp).into_iter().map(|o| format!("{},{},{},{},{},{},{},{}", super::hex(&o.client_id), super::hex(&o.name), match o.name_i18n { Some(w) => wire(Some(w.key), &w.place), None => wire(None, "") },
            role_name(o.role), o.color, opt(o.anchor), opt(o.head), opt(o.version))).collect()
    }
    pub fn behind(v: usize, bv: usize, hb: usize) -> (u8, usize) {
        match sol::behind(v, bv, hb) { sol::Behind::Updates(from) => (0, from), sol::Behind::Same => (1, 0), sol::Behind::Reset => (2, 0) }
    }
    pub fn prune(ats: &[i64], now: i64) -> Vec<usize> { sol::scope_prune(ats, now) }
    pub fn prune_len(ats: &[i64], now: i64) -> usize { sol::scope_prune(ats, now).len() }
    pub fn role_of_lane(registered: bool, a: &A, owner: bool, role: &str) -> String {
        match sol::role_of(registered, a, scope(owner, role)) { Ok(r) => format!("{},{}", role_name(r.role), r.can_edit as u8), Err(e) => refuse_name(e).to_string() }
    }
    pub fn need_edit_lane(registered: bool, a: &A, owner: bool, role: &str, mixed: bool) -> String {
        match sol::need_edit(registered, a, scope(owner, role), mixed) { Ok(r) => role_name(r).to_string(), Err(e) => refuse_name(e).to_string() }
    }
}

#[cfg(lane_llvm)]
mod ty {
    use super::{hash0_of, opt, sol, ActorD, PeerD, St};
    use sol::pruv_elements::{self as e, PruvOption};
    use sol::pruv_owned::{PruvOwned, PruvText};
    names_of!(sol);
    fn erole_in(r: &str) -> e::Role { match r { "owner" => e::Role::Owner, "editor" => e::Role::Editor, _ => e::Role::Viewer } }
    fn erole_name(r: e::Role) -> &'static str { match r { e::Role::Owner => "owner", e::Role::Editor => "editor", e::Role::Viewer => "viewer" } }
    pub type A = e::Actor;
    pub type Peers = PruvOwned<e::Peer>;
    fn text(s: &str) -> PruvText { PruvOwned::from_str(s) }
    fn po(v: Option<usize>) -> PruvOption<usize> { match v { Some(n) => PruvOption::Some(n), None => PruvOption::None } }
    fn back(v: &PruvOption<usize>) -> Option<usize> { match v { PruvOption::Some(n) => Some(*n), PruvOption::None => None } }
    fn scope(owner: bool, role: &str) -> sol::Scope { sol::Scope { owner, role: access_in(role) } }
    pub fn actor(a: &ActorD) -> A {
        match a {
            ActorD::Owner { key, place, read_only } => e::Actor::Owner(text(key), text(place), *read_only),
            ActorD::Participant { key, person_id, name, .. } => e::Actor::Participant(text(key), text(person_id), text(name)),
        }
    }
    fn wire(key: Option<e::WireKey>, place: &str) -> String {
        match key { None => "~".into(), Some(e::WireKey::Owner) => "owner".into(), Some(e::WireKey::OwnerWindow) => "window".into(),
            Some(e::WireKey::OwnerAt) => format!("at:{}", super::hex(place)) }
    }
    fn wire_key(k: sol::WireKey) -> e::WireKey {
        match k { sol::WireKey::Owner => e::WireKey::Owner, sol::WireKey::OwnerWindow => e::WireKey::OwnerWindow, sol::WireKey::OwnerAt => e::WireKey::OwnerAt }
    }
    pub fn names(a: &ActorD, fp: bool) -> String {
        let x = actor(a);
        let w = sol::name_wire(&x, fp);
        format!("{}|{}", super::hex(sol::name_of(&x, fp).as_str()), match w { Some(w) => wire(Some(wire_key(w.key)), &w.place), None => wire(None, "") })
    }
    pub fn peers(list: &[PeerD]) -> Peers {
        let mut out = PruvOwned::with_capacity(list.len());
        for p in list {
            out.push(e::Peer { client_id: text(&p.client_id), actor: actor(&p.actor), hash0: hash0_of(&p.actor), role: erole_in(p.role),
                anchor: po(p.anchor), head: po(p.head), version: po(p.version) });
        }
        out
    }
    pub fn peers_len(p: &Peers, fp: bool) -> usize {
        let out = sol::peers_of(p, fp);
        let s = out.as_slice();
        s.len() + s.last().map_or(0, |o| o.name.len() + o.color as usize)
    }
    pub fn peers_out(p: &Peers, fp: bool) -> Vec<String> {
        let out = sol::peers_of(p, fp);
        out.as_slice().iter().map(|o| format!("{},{},{},{},{},{},{},{}", super::hex(o.client_id.as_str()), super::hex(o.name.as_str()),
            match &o.name_i18n { PruvOption::Some(w) => wire(Some(w.key), w.place.as_str()), PruvOption::None => wire(None, "") },
            erole_name(o.role), o.color, opt(back(&o.anchor)), opt(back(&o.head)), opt(back(&o.version)))).collect()
    }
    pub fn behind(v: usize, bv: usize, hb: usize) -> (u8, usize) {
        match sol::behind(v, bv, hb) { sol::Behind::Updates(from) => (0, from), sol::Behind::Same => (1, 0), sol::Behind::Reset => (2, 0) }
    }
    pub fn prune(ats: &[i64], now: i64) -> Vec<usize> { sol::scope_prune(ats, now).as_slice().to_vec() }
    pub fn prune_len(ats: &[i64], now: i64) -> usize { sol::scope_prune(ats, now).len() }
    pub fn role_of_lane(registered: bool, a: &A, owner: bool, role: &str) -> String {
        match sol::role_of(registered, a, scope(owner, role)) { Ok(r) => format!("{},{}", role_name(r.role), r.can_edit as u8), Err(e) => refuse_name(e).to_string() }
    }
    pub fn need_edit_lane(registered: bool, a: &A, owner: bool, role: &str, mixed: bool) -> String {
        match sol::need_edit(registered, a, scope(owner, role), mixed) { Ok(r) => role_name(r).to_string(), Err(e) => refuse_name(e).to_string() }
    }
}
use ty::*;

pub fn hex(s: &str) -> String {
    if s.is_empty() { return "-".to_string(); }
    s.bytes().map(|b| format!("{b:02x}")).collect()
}
fn unhex(s: &str) -> String {
    if s == "-" { return String::new(); }
    let bytes: Vec<u8> = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn flag(s: &str) -> bool { match s { "0" => false, "1" => true, other => panic!("invalid flag {other}") } }
fn num(s: &str) -> Option<usize> { if s == "~" { None } else { Some(s.parse().unwrap()) } }
fn actor_d(token: &str) -> ActorD {
    let f: Vec<&str> = token.split(',').collect();
    match f[0] {
        "O" => ActorD::Owner { key: unhex(f[1]), place: unhex(f[2]), read_only: flag(f[3]) },
        "P" => ActorD::Participant { key: unhex(f[1]), person_id: unhex(f[2]), name: unhex(f[3]), hash0: f[4].parse().unwrap() },
        other => panic!("bad actor {other}"),
    }
}
fn peer_d(token: &str) -> PeerD {
    // client,actor(4 or 5 fields),role,anchor,head,version
    let f: Vec<&str> = token.split(',').collect();
    let width = if f[1] == "O" { 4 } else { 5 };
    let role = match f[1 + width] { "owner" => "owner", "editor" => "editor", _ => "viewer" };
    PeerD { client_id: unhex(f[0]), actor: actor_d(&f[1..1 + width].join(",")), role,
        anchor: num(f[2 + width]), head: num(f[3 + width]), version: num(f[4 + width]) }
}

// Host side of scopeRole (:737-755): the cache Map in insertion order, the generation counter, scripted
// projectRegistered / Date.now / deps.scope answers. The port decides every branch.
struct Entry { key: String, at: i64, roles: Vec<(String, String)> }
fn roles_d(token: &str) -> Vec<(String, String)> {
    if token == "-" || token.is_empty() { return Vec::new(); }
    token.split('+').map(|pr| { let (p, r) = pr.split_once(':').unwrap(); (p.to_string(), if r == "e" { "editor" } else { "viewer" }.to_string()) }).collect()
}
fn roles_out(roles: &[(String, String)]) -> String {
    roles.iter().map(|(p, r)| format!("{p}:{}", &r[..1])).collect::<Vec<_>>().join("+")
}
fn scope_case(f: &[&str]) -> String {
    let project = f[1];
    let cache_key = format!("{}\0{}", unhex(f[2]), unhex(f[3]));
    let mut registered: Vec<bool> = if f[4] == "-" { Vec::new() } else { f[4].bytes().map(|b| b == b'1').collect() };
    registered.reverse();
    let mut clock: Vec<i64> = f[5].split(',').map(|v| v.parse().unwrap()).collect();
    clock.reverse();
    let mut fetches: Vec<&str> = if f[6] == "-" { Vec::new() } else { f[6].split(',').collect() };
    fetches.reverse();
    let n: usize = f[7].parse().unwrap();
    let mut cache: Vec<Entry> = f[8..8 + n].iter().map(|t| {
        let (key, rest) = t.split_once('@').unwrap();
        let (at, roles) = rest.split_once('=').unwrap();
        Entry { key: unhex(key), at: at.parse().unwrap(), roles: roles_d(roles) }
    }).collect();
    // JS Map.set keeps the first position of a repeated key.
    let mut dedup: Vec<Entry> = Vec::new();
    for e in cache.drain(..) {
        match dedup.iter_mut().find(|d| d.key == e.key) { Some(d) => { d.at = e.at; d.roles = e.roles; } None => dedup.push(e) }
    }
    let mut cache = dedup;
    let mut gen: u64 = 0;
    let mut reg = || registered.pop().unwrap_or(true);
    let mut now_of = || if clock.len() > 1 { clock.pop().unwrap() } else { clock[0] };
    let role_in = |roles: &[(String, String)]| roles.iter().find(|(p, _)| p == project).map_or("~".to_string(), |(_, r)| r.clone());
    let mut result = String::new();
    if begin(reg()) == St::NotShared {
        result.push('~');
    } else {
        let mut attempt = 0usize;
        loop {
            let found = cache.iter().position(|e| e.key == cache_key);
            // :741 reads the clock only inside an attempt; the port answers Stale for attempt 2 without it.
            let now = if attempt >= 2 { 0 } else { now_of() };
            let step = lookup(attempt, found.map(|i| cache[i].at), now);
            match step {
                St::Stale => { result.push_str("stale"); break; }
                St::Hit => { result.push_str(&role_in(&cache[found.unwrap()].roles)); break; }
                St::Fetch => {}
                other => panic!("lookup gave {other:?}"),
            }
            let before = gen;
            let fetch = fetches.pop().unwrap_or("R-");
            let ok = !fetch.starts_with('T');
            if fetch.starts_with('B') { gen += 1; }
            let roles = if ok { roles_d(&fetch[1..]) } else { Vec::new() };
            match fetched(ok, before, gen, if ok && before == gen { reg() } else { true }) {
                St::NotShared => { result.push('~'); break; }
                St::Retry => { attempt += 1; continue; }
                St::Store => {
                    match cache.iter_mut().find(|e| e.key == cache_key) {
                        Some(e) => { e.at = now; e.roles = roles.clone(); }
                        None => cache.push(Entry { key: cache_key.clone(), at: now, roles: roles.clone() }),
                    }
                    let ats: Vec<i64> = cache.iter().map(|e| e.at).collect();
                    let drop = prune(&ats, now);
                    let mut k = 0usize;
                    cache.retain(|_| { let keep = !drop.contains(&k); k += 1; keep });
                    result.push_str(&role_in(&roles));
                    break;
                }
                other => panic!("fetched gave {other:?}"),
            }
        }
    }
    let dump: Vec<String> = cache.iter().map(|e| format!("{}@{}={}", hex(&e.key), e.at, roles_out(&e.roles))).collect();
    format!("{result}|{}", dump.join(";"))
}

fn case(line: &str) -> String {
    let f: Vec<&str> = line.split('\t').collect();
    match f[0] {
        "C" => color(&actor_d(f[1])).to_string(),
        "N" => names(&actor_d(f[1]), flag(f[2])),
        "L" => {
            let n: usize = f[2].parse().unwrap();
            let list: Vec<PeerD> = f[3..3 + n].iter().map(|t| peer_d(t)).collect();
            let rows = peers_out(&peers(&list), flag(f[1]));
            if rows.is_empty() { "-".to_string() } else { rows.join(";") }
        }
        "S" => {
            let a = actor(&actor_d(f[2]));
            if f[1] == "~" { return "disconnected".to_string(); }
            if same(&actor(&actor_d(f[1])), &a) { "ok".to_string() } else { "disconnected".to_string() }
        }
        "E" => {
            let a = actor(&actor_d(f[4]));
            let (owner, role) = if f[2] == "owner" { (true, "~") } else { (false, f[2]) };
            format!("{}|{}", role_of_lane(flag(f[1]), &a, owner, role), need_edit_lane(flag(f[1]), &a, owner, role, flag(f[3])))
        }
        "B" => {
            let (v, bv, hb): (usize, usize, usize) = (f[1].parse().unwrap(), f[2].parse().unwrap(), f[3].parse().unwrap());
            match behind(v, bv, hb) { (0, from) => format!("U:{from}:{}", bv - hb - from), (1, _) => "S".to_string(), _ => "R".to_string() }
        }
        "Q" => scope_case(&f),
        other => panic!("unknown op {other}"),
    }
}

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
struct Counting;
fn add_bytes(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() { ALLOCS.fetch_add(1, Relaxed); add_bytes(layout.size()); }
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
            if size >= old.size() { add_bytes(size - old.size()); } else { LIVE.fetch_sub(old.size() - size, Relaxed); }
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

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    // peers M: 1000000 calls over 16 peers (4 owners, 12 participants), alternating receivers.
    let list: Vec<PeerD> = (0..16usize).map(|i| PeerD {
        client_id: format!("0b6d2f1c-7a4e-4f3b-9c1d-{:012x}", i * 7919),
        actor: if i % 4 == 0 {
            ActorD::Owner { key: if i == 0 { "window".into() } else { format!("device-{i}") }, place: format!("서울 사무실 {i}"), read_only: i == 8 }
        } else {
            ActorD::Participant { key: format!("device-{i}"), person_id: format!("person-{i}"), name: format!("참여자 {i}"), hash0: (i * 37) as u8 }
        },
        role: ["owner", "editor", "viewer"][i % 3], anchor: Some(i * 11), head: if i % 2 == 0 { Some(i * 13) } else { None },
        version: Some(1000 + i) }).collect();
    let ps = peers(&list);
    cell("peers M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize { sum += black_box(peers_len(black_box(&ps), i % 2 == 0)); }
        sum
    });
    // behind M: 10000000 calls over versions in, at and outside the history window.
    cell("behind M", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000_000usize {
            let (code, from) = behind(black_box(i % 1003), black_box(1000), black_box(200 + i % 7));
            sum += code as usize + from;
        }
        sum
    });
    // scope role M: 1000000 cache decisions, 3 in 4 hits; a miss stores and prunes a 501-entry cache.
    let ats: Vec<i64> = (0..501i64).map(|i| 1_700_000_000_000 + (i % 9) * 1000).collect();
    cell("scope role M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            let now = 1_700_000_005_000 + (i % 4) as i64;
            let at = if i % 4 == 0 { 1_700_000_000_000 } else { 1_700_000_004_000 };
            let step = lookup(black_box(0), black_box(Some(at)), black_box(now));
            if step == St::Fetch {
                if fetched(black_box(true), black_box(7), black_box(7), black_box(true)) == St::Store {
                    sum += prune_len(black_box(&ats), now);
                }
            } else {
                sum += 1;
            }
        }
        sum
    });
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() { println!("{}", case(&line.unwrap())); }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
