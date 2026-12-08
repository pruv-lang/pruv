// Hand Rust twin of Lair src/backend/file-restore.ts (f332d96f1) `judgeApply`: chain check, others, base pick,
// path union / sort / limit and the per-path apply decision. Callees below the marker are copied unchanged from
// bench/l3/gitrestore (excluded_at, safe_parts_ok, protect_note ...); chain_unknown / peers / hits come from bench/l3/restorejudge.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Owner { Request, Outside, Op }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage { Before, After, Op, Judge }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group { Restore, Trash, Protect }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason { OtherSession, Shared, Later, Mixed, Unconfirmed, Outside, Changed, Overlap, Broken, BranchExcluded, Unknown }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status { Added, Modified, Deleted }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act { Write, Trash }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source { Branch, Origin }

pub struct Change { pub path: String, pub deleted: bool }
pub struct Rec {
    pub id: String, pub prev: Option<String>, pub owner: Owner, pub stage: Stage,
    pub session_id: String, pub turn_id: String, pub op_id: Option<String>, pub made_session: Option<String>,
    pub broken: bool, pub overflow: bool, pub mixed: bool, pub unconfirmed: bool, pub interleaved: bool, pub peers_overflow: bool,
    pub slot_overflow: bool, pub changes: Vec<Change>, pub peers: Vec<String>, pub concurrent: Vec<String>,
}
pub struct Link { pub id: String, pub prev: Option<String>, pub overflow: bool, pub broken: bool }
pub struct Sess { pub id: String, pub title: String, pub temporary: bool }
// One path of the sorted union with the host facts (lstat, vault reads, matchesSnapshot, overlap set, originPaths).
pub struct Fact {
    pub path: String, pub host_abs: bool, pub status: Option<Status>, pub present: bool, pub wanted: bool,
    pub matches: bool, pub overlap: bool, pub origin_path: bool,
}
pub struct ApplyCtx {
    pub origin_id: String, pub branch_id: String, pub origin_turn: String, pub unknown_all: bool, pub overlap_all: bool,
    pub judge_changed: Vec<String>, pub target_excluded: Vec<String>, pub branch_excluded: Vec<String>, pub branch_truncated: bool,
    pub sessions: Vec<Sess>,
}
pub struct Item {
    pub path: String, pub group: Group, pub would: Option<Act>, pub reason: Option<Reason>, pub title: Option<String>,
    pub temporary: bool, pub source: Option<Source>, pub status: Option<Status>, pub note: String,
}

// chain continuity: first body record follows the target, each follows the one before, the judge follows the last.
pub fn chain_unknown(body: &[Link], target: &str, judge: &Link) -> bool {
    let mut unknown = judge.broken || (judge.prev.is_none() && !body.is_empty());
    let mut previous: &str = target;
    for item in body {
        if item.prev.as_deref() != Some(previous) || item.overflow || item.broken { unknown = true; }
        previous = item.id.as_str();
    }
    let last_ok = match body.last() {
        Some(l) => judge.prev.as_deref() == Some(l.id.as_str()),
        None => judge.prev.as_deref() == Some(target),
    };
    if judge.overflow || !last_ok { unknown = true; }
    unknown
}
fn peer_ids(r: &Rec) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in r.peers.iter().chain(r.concurrent.iter()) {
        if !out.iter().any(|x| x == id) { out.push(id.clone()); }
    }
    out
}

pub fn shared_peer(r: &Rec) -> Option<String> {
    let ids = peer_ids(r);
    if !ids.is_empty() { return Some(ids[0].clone()); }
    if r.peers_overflow || r.slot_overflow || r.interleaved { Some(String::new()) } else { None }
}

pub fn shared_with_me(r: &Rec, mine: &[String]) -> bool {
    !mine.iter().any(|m| *m == r.session_id) && peer_ids(r).iter().any(|p| mine.iter().any(|m| m == p))
}


fn reason_code(r: Reason) -> i64 {
    match r { Reason::OtherSession => 0, Reason::Shared => 1, Reason::Later => 2, Reason::Mixed => 3, Reason::Unconfirmed => 4, Reason::Outside => 5,
        Reason::Changed => 6, Reason::Overlap => 7, Reason::Broken => 8, Reason::BranchExcluded => 9, Reason::Unknown => 10 }
}
fn reason_of(code: i64) -> Reason {
    match code { 0 => Reason::OtherSession, 1 => Reason::Shared, 2 => Reason::Later, 3 => Reason::Mixed, 4 => Reason::Unconfirmed, 5 => Reason::Outside,
        6 => Reason::Changed, 7 => Reason::Overlap, 8 => Reason::Broken, 9 => Reason::BranchExcluded, _ => Reason::Unknown }
}

struct Hits { present: [bool; 11], title: [Option<String>; 11], untitled: [bool; 11], temp: bool }

impl Hits {
    fn new() -> Hits { Hits { present: [false; 11], title: Default::default(), untitled: [false; 11], temp: false } }
    fn add(&mut self, code: usize) { self.present[code] = true; }
    fn note(&self) -> String {
        let mut codes: Vec<i64> = Vec::new();
        let mut titles: Vec<String> = Vec::new();
        let mut has: Vec<i64> = Vec::new();
        let mut un: Vec<i64> = Vec::new();
        let mut c = 0usize;
        while c < 11 {
            if self.present[c] {
                codes.push(c as i64);
                titles.push(self.title[c].clone().unwrap_or_default());
                has.push(if self.title[c].is_some() { 1 } else { 0 });
                un.push(if self.untitled[c] { 1 } else { 0 });
            }
            c += 1;
        }
        protect_note(&codes, &titles, &has, &un)
    }
}

fn title_of(sessions: &[Sess], id: &str) -> (String, bool) {
    for s in sessions { if s.id == id && !s.title.is_empty() { return (s.title.clone(), false); } }
    ("제목 없는 대화".to_string(), true)
}
fn is_temp(sessions: &[Sess], id: &str) -> bool { sessions.iter().any(|s| s.id == id && s.temporary) }


// first-seen union of peers then concurrent: the first id and whether the record says shared at all (once per record).
struct Pk { yes: bool, has_id: bool, id: String }

fn peer_pick(r: &Rec) -> Pk {
    let ids = peer_ids(r);
    let yes = shared_peer(r).is_some();
    if ids.is_empty() { return Pk { yes, has_id: false, id: String::new() }; }
    Pk { yes, has_id: true, id: ids[0].clone() }
}

// chain continuity of the apply plan (same rule as judge's chain check).
pub fn chain_broken(chain: &[Rec], target: &str, judge: &Rec) -> bool {
    let mut links: Vec<Link> = Vec::with_capacity(chain.len());
    for r in chain { links.push(Link { id: r.id.clone(), prev: r.prev.clone(), overflow: r.overflow, broken: r.broken }); }
    let jl = Link { id: judge.id.clone(), prev: judge.prev.clone(), overflow: judge.overflow, broken: judge.broken };
    chain_unknown(&links, target, &jl)
}

// the other sessions that wrote to the chain, first-seen ids (the host adds titles).
pub fn apply_others(chain: &[Rec], origin: &str, branch: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in chain {
        if item.owner != Owner::Outside && item.session_id != origin && item.session_id != branch && !out.iter().any(|x| *x == item.session_id) {
            out.push(item.session_id.clone());
        }
    }
    out
}

// The newest record that is not an outside-owner op snapshot.
pub fn apply_base(chain: &[Rec]) -> Option<usize> {
    let mut i = chain.len();
    while i > 0 {
        i -= 1;
        if !(chain[i].stage == Stage::Op && chain[i].owner == Owner::Outside) { return Some(i); }
    }
    None
}

// target paths: the union of both change lists, sorted by byte order (KD-2: Lair sorts by UTF-16 units).
pub fn apply_paths(origin: &[String], branch: &[String]) -> Vec<String> {
    let mut all: Vec<String> = Vec::with_capacity(origin.len() + branch.len());
    for p in origin { all.push(p.clone()); }
    for p in branch { all.push(p.clone()); }
    all.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    let mut out: Vec<String> = Vec::with_capacity(all.len());
    for p in all {
        let same = match out.last() { Some(last) => *last == p, None => false };
        if !same { out.push(p); }
    }
    out
}

// Some(count) when the union is over the limit (the host throws the wire error and prints the grouped numbers).
pub fn over_limit(count: usize, limit: usize) -> Option<usize> {
    if count > limit { Some(count) } else { None }
}

fn apply_rec(h: &mut Hits, item: &Rec, ctx: &ApplyCtx, mine: &[String]) {
    let add_from = |h: &mut Hits, code: usize, sid: Option<&str>| {
        if h.present[code] { return; }
        h.present[code] = true;
        if let Some(id) = sid {
            let (t, un) = title_of(&ctx.sessions, id);
            h.title[code] = Some(t);
            if un { h.untitled[code] = true; }
            if is_temp(&ctx.sessions, id) { h.temp = true; }
        }
    };
    if shared_with_me(item, mine) { add_from(h, 1, Some(&item.session_id)); return; }
    if item.owner == Owner::Outside { h.add(5); return; }
    if item.owner == Owner::Op {
        match &item.made_session {
            None => h.add(5),
            Some(ms) if *ms == ctx.branch_id => {}
            Some(ms) if *ms == ctx.origin_id => h.add(2),
            Some(ms) => add_from(h, 0, Some(ms)),
        }
        return;
    }
    if item.session_id != ctx.origin_id { add_from(h, 0, Some(&item.session_id)); return; }
    if item.turn_id != ctx.origin_turn { h.add(2); return; }
    if let Some(peer) = shared_peer(item) {
        add_from(h, 1, if peer.is_empty() { None } else { Some(peer.as_str()) });
    }
    if item.mixed { h.add(3); }
    if item.unconfirmed { h.add(4); }
    if item.broken { h.add(8); }
}

fn apply_one(mut out: Vec<Item>, f: &Fact, chain: &[Rec], ctx: &ApplyCtx, mine: &[String], o: &Pk, b: &Pk, d: &Pk) -> Vec<Item> {
    let path = f.path.as_str();
    if excluded_at(&ctx.target_excluded, path) >= 0 || !safe_parts_ok(path, f.host_abs) { return out; }
    let from_branch = f.status.is_some();
    let deleted = f.status == Some(Status::Deleted);
    if deleted && (excluded_at(&ctx.branch_excluded, path) >= 0 || ctx.branch_truncated) {
        if !f.present { return out; }
        let mut h = Hits::new();
        h.add(9);
        out.push(Item { path: path.to_string(), group: Group::Protect, would: None, reason: Some(Reason::BranchExcluded), title: None, temporary: false,
            source: Some(Source::Branch), status: Some(Status::Deleted), note: h.note() });
        return out;
    }
    let wanted = if from_branch { if deleted { false } else { if !f.wanted { return out; } true } } else { f.wanted };
    if f.matches { return out; }
    let action = if wanted { Act::Write } else { Act::Trash };
    let mut h = Hits::new();
    if ctx.unknown_all { h.add(8); }
    if ctx.overlap_all || f.overlap { h.add(7); }
    for item in chain {
        for ch in &item.changes {
            if ch.path == path { apply_rec(&mut h, item, ctx, mine); }
        }
    }
    let pick = if f.origin_path && o.yes { Some(o) } else if from_branch { if b.yes { Some(b) } else if d.yes { Some(d) } else { None } } else { None };
    if let Some(p) = pick {
        if !h.present[1] {
            h.present[1] = true;
            if p.has_id {
                let (t, un) = title_of(&ctx.sessions, &p.id);
                h.title[1] = Some(t);
                if un { h.untitled[1] = true; }
                if is_temp(&ctx.sessions, &p.id) { h.temp = true; }
            }
        }
    }
    if ctx.judge_changed.iter().any(|j| j == path) { h.add(6); }
    let source = if from_branch { Source::Branch } else { Source::Origin };
    if !h.present.iter().any(|p| *p) {
        out.push(Item { path: path.to_string(), group: if action == Act::Trash { Group::Trash } else { Group::Restore }, would: None, reason: None, title: None,
            temporary: false, source: Some(source), status: f.status, note: String::new() });
        return out;
    }
    let mut primary = 0usize;
    while !h.present[primary] { primary += 1; }
    let key = if primary == 1 { 1 } else { 0 };
    out.push(Item { path: path.to_string(), group: Group::Protect, would: Some(action), reason: Some(reason_of(primary as i64)), title: h.title[key].clone(),
        temporary: h.temp, source: Some(source), status: f.status, note: h.note() });
    out
}

// the decision core of judgeApply: one item per path (the facts arrive sorted, so the items are sorted too).
pub fn apply_items(chain: &[Rec], facts: &[Fact], ctx: &ApplyCtx, origin_after: &Rec, branch_after: &Rec, diff_base: &Rec) -> Vec<Item> {
    let mut mine: Vec<String> = Vec::with_capacity(2);
    mine.push(ctx.origin_id.clone());
    mine.push(ctx.branch_id.clone());
    let o = peer_pick(origin_after);
    let b = peer_pick(branch_after);
    let d = peer_pick(diff_base);
    let mut out: Vec<Item> = Vec::with_capacity(facts.len());
    for f in facts { out = apply_one(out, f, chain, ctx, &mine, &o, &b, &d); }
    out
}

// ---- copied unchanged from bench/l3/gitrestore/hand/gitrestore.rs (table_note .. safe_parts_ok) ----
fn table_note(code: i64) -> &'static str {
    if code == 0 { return "다른 대화의 요청이 바꿨어"; }
    if code == 1 { return "같은 폴더에서 다른 대화가 함께 돌아 어느 쪽 변경인지 가려내지 못했어"; }
    if code == 2 { return "원래 요청 뒤의 요청이나 되돌리기가 바꿨어"; }
    if code == 3 { return "명령 위임·터미널이 함께 바꿔 이 요청의 변경만 가려내지 못했어"; }
    if code == 4 { return "결과를 알 수 없는 요청이 바꿨어"; }
    if code == 5 { return "그 뒤 사용자나 다른 도구가 바꿨어"; }
    if code == 6 { return "지금 내용이 마지막 기록과 달라(그 뒤 바뀜)"; }
    if code == 7 { return "겹치는 다른 폴더 범위의 기록에서도 바뀌었어"; }
    if code == 8 { return "변경 기록이 끊겨 확인하지 못했어"; }
    if code == 9 { return "갈래 쪽에서 체크포인트 밖이 됐어"; }
    "기록에 없는 변경이라 확인하지 못했어"
}

fn append_note(mut out: String, code: i64, title: &str, has_title: bool) -> String {
    if code == 0 {
        out.push_str("다른 대화(");
        if has_title { out.push_str(title); }
        out.push_str(")의 요청이 바꿨어");
    } else if code == 1 && has_title && !title.is_empty() {
        out.push_str("같은 폴더에서 다른 대화(");
        out.push_str(title);
        out.push_str(")가 함께 돌아 어느 쪽 변경인지 가려내지 못했어");
    } else {
        let note = table_note(code);
        out.push_str(note);
    }
    out
}

pub fn reason_note(code: i64, title: &str, has_title: bool) -> String {
    let out = String::new();
    append_note(out, code, title, has_title)
}

pub fn reason_wire_code(code: i64, has_title: bool, untitled: bool) -> i64 {
    if code <= 1 && has_title && !untitled { return 11 + code; }
    code
}

fn reason_at(codes: &[i64], code: i64) -> i64 {
    let mut i = 0;
    while i < codes.len() {
        if codes[i] == code { return i as i64; }
        i += 1;
    }
    -1
}

pub fn protect_order(codes: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut code = 0;
    while code < 11 {
        if reason_at(codes, code) >= 0 { out.push(code); }
        code += 1;
    }
    out
}

pub fn protect_note(codes: &[i64], titles: &[String], has_title: &[i64], _untitled: &[i64]) -> String {
    let mut out = String::new();
    let mut code = 0;
    while code < 11 {
        let at = reason_at(codes, code);
        if at >= 0 {
            let title = titles[at as usize].as_str();
            if !out.is_empty() { out.push_str(" · "); }
            out = append_note(out, code, title, has_title[at as usize] == 1);
        }
        code += 1;
    }
    out
}

fn prefix(item: &str, path: &str) -> bool {
    let item = item.as_bytes();
    let path = path.as_bytes();
    let mut i = 0;
    while i < item.len() {
        if item[i] != path[i] { return false; }
        i += 1;
    }
    true
}

fn excluded_match(item: &str, path: &str) -> bool {
    let n = item.len();
    (n == path.len() || (n < path.len() && n > 0 && item.as_bytes()[n - 1] == b'/'))
        && prefix(item, path)
}

pub fn excluded_at(paths: &[String], path: &str) -> i64 {
    let mut i = 0;
    while i < paths.len() {
        if excluded_match(paths[i].as_str(), path) { return i as i64; }
        i += 1;
    }
    -1
}

fn part_ok(path: &str, start: usize, end: usize) -> bool {
    let b = path.as_bytes();
    let width = end - start;
    if width == 0 { return false; }
    if width == 1 { return b[start] != b'.'; }
    if width == 2 { return b[start] != b'.' || b[start + 1] != b'.'; }
    !(width == 4 && b[start] == b'.'
        && (b[start + 1] == b'g' || b[start + 1] == b'G')
        && (b[start + 2] == b'i' || b[start + 2] == b'I')
        && (b[start + 3] == b't' || b[start + 3] == b'T'))
}

pub fn safe_parts_ok(path: &str, host_absolute: bool) -> bool {
    let b = path.as_bytes();
    if b.is_empty() || host_absolute || b[0] == b'/' { return false; }
    let mut units = 0;
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == 0 || c == b'\\' { return false; }
        // A UTF-8 leading byte contributes one unit, or two for a non-BMP scalar.
        if c >= 240 { units += 2; }
        else if c < 128 || c >= 192 { units += 1; }
        if units > 4096 { return false; }
        if c == b'/' {
            if !part_ok(path, start, i) { return false; }
            start = i + 1;
        }
        i += 1;
    }
    part_ok(path, start, i)
}

