// Hand Rust twin of Lair src/backend/file-restore.ts (b5bfc4fc3): firstLine, ownerSlot/peerIds/sharedPeer/sharedWithMe,
// compareDiffBase and the decision core of `judge`. The callees below the marker are copied unchanged from bench/l3/gitrestore.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Owner { Request, Outside, Op }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage { Before, After, Op, Judge }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group { Restore, Trash, Protect }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason { OtherSession, Shared, Later, Mixed, Unconfirmed, Outside, Changed, Overlap, Broken, BranchExcluded, Unknown }

pub struct Change { pub path: String, pub deleted: bool }
pub struct Rec {
    pub id: String, pub prev: Option<String>, pub owner: Owner, pub stage: Stage,
    pub session_id: String, pub turn_id: String, pub op_id: Option<String>, pub made_session: Option<String>,
    pub broken: bool, pub overflow: bool, pub mixed: bool, pub unconfirmed: bool, pub interleaved: bool, pub peers_overflow: bool,
    pub slot_overflow: bool, pub changes: Vec<Change>, pub peers: Vec<String>, pub concurrent: Vec<String>,
}
pub struct Link { pub id: String, pub prev: Option<String>, pub overflow: bool, pub broken: bool }
pub struct Cand { pub path: String, pub abs: String, pub status: i64, pub on_disk: bool, pub same: bool }
pub struct Utrash { pub path: String, pub abs: String, pub host_abs: bool, pub present: bool, pub readable: bool, pub same: bool }
pub struct Sess { pub id: String, pub title: String, pub temporary: bool }
pub struct Ctx {
    pub target_id: String, pub session_id: String, pub rewind: bool, pub turn_ids: Vec<String>,
    pub target_turn: Option<String>, pub last_canceled: Option<String>,
    pub has_op: bool, pub op_id: String, pub no_after: bool, pub late_snapshot: Option<String>, pub late_paths: Vec<String>,
    pub written: Vec<String>, pub cands: Vec<Cand>, pub unknown_trash: Vec<Utrash>, pub sessions: Vec<Sess>,
    pub excluded: Vec<String>, pub excluded_truncated: bool, pub overlap_all: bool, pub overlap_abs: Vec<String>,
}
pub struct Item { pub path: String, pub group: Group, pub would_trash: bool, pub reason: Option<Reason>, pub title_session: Option<String>, pub temporary: bool, pub note: String }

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

fn js_ws(c: char) -> bool {
    matches!(c as u32, 9..=13 | 32 | 0xA0 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000 | 0xFEFF)
}

// firstLine: the host passes asyncReplyDisplay(prompt) (empty for no turn).
pub fn first_line(display: &str) -> String {
    let mut found: Option<&str> = None;
    for line in display.split('\n') {
        let t = line.trim_matches(js_ws);
        if !t.is_empty() { found = Some(t); break; }
    }
    let line = match found { Some(t) => t, None => return "(첨부만)".to_string() };
    let mut units = 0usize;
    for c in line.chars() { units += c.len_utf16(); }
    if units <= 80 { return line.to_string(); }
    let mut out = String::new();
    let mut used = 0usize;
    for c in line.chars() {
        if used + c.len_utf16() > 80 { break; }
        used += c.len_utf16();
        out.push(c);
    }
    out.push('…');
    out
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

// compareDiffBase: 0 the first real turn's before record, 1 the baseline (prepMixed), 2 none (prepMixed).
pub fn diff_base(baseline_has: bool, baseline_key: &str, copied: &[i64], before_has: &[i64], before_key: &[String], before_unconfirmed: &[i64]) -> i64 {
    let mut first = -1i64;
    let mut i = 0usize;
    while i < copied.len() {
        if copied[i] == 0 { first = i as i64; break; }
        i += 1;
    }
    if first >= 0 {
        let f = first as usize;
        if before_has[f] == 1 && before_unconfirmed[f] == 0 && baseline_has && before_key[f] == baseline_key { return 0; }
    }
    if baseline_has { 1 } else { 2 }
}

// others: first-seen ids of other sessions' (non-outside) records.
pub fn others_ids(recs: &[Rec], session_id: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in recs {
        if item.owner != Owner::Outside && item.session_id != session_id && !out.iter().any(|x| *x == item.session_id) { out.push(item.session_id.clone()); }
    }
    out
}

// The newest record that is not an outside-owner op snapshot (index, -1 none).
pub fn base_pick(recs: &[Rec]) -> i64 {
    let mut i = recs.len();
    while i > 0 {
        i -= 1;
        if !(recs[i].stage == Stage::Op && recs[i].owner == Owner::Outside) { return i as i64; }
    }
    -1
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

pub fn judge_items(recs: &[Rec], judge: &Rec, ctx: &Ctx) -> Vec<Item> {
    let mut links: Vec<Link> = Vec::new();
    for r in recs { links.push(Link { id: r.id.clone(), prev: r.prev.clone(), overflow: r.overflow, broken: r.broken }); }
    let jl = Link { id: judge.id.clone(), prev: judge.prev.clone(), overflow: judge.overflow, broken: judge.broken };
    let unknown_all = chain_unknown(&links, &ctx.target_id, &jl);

    let mut rewind_turns: Vec<&str> = Vec::new();
    if ctx.rewind {
        let at: i64 = match &ctx.target_turn { Some(t) => ctx.turn_ids.iter().position(|x| x == t).map(|p| p as i64).unwrap_or(-1), None => -1 };
        if at < 0 && ctx.target_turn.is_some() && ctx.last_canceled == ctx.target_turn {
            rewind_turns.push(ctx.target_turn.as_deref().unwrap());
        } else {
            let from = if at < 0 { 0 } else { at as usize };
            for t in &ctx.turn_ids[from..] { rewind_turns.push(t.as_str()); }
        }
    }

    let mut cands: Vec<(&str, &str, i64, bool, bool)> = Vec::new();
    for c in &ctx.cands {
        if ctx.has_op && !ctx.written.iter().any(|w| *w == c.path) { continue; }
        cands.push((&c.path, &c.abs, c.status, c.on_disk, c.same));
    }
    let mut unknown_present: Vec<&Utrash> = Vec::new();
    if !ctx.unknown_trash.is_empty() {
        cands.retain(|c| !ctx.unknown_trash.iter().any(|u| u.path == c.0));
        for u in &ctx.unknown_trash {
            if !safe_parts_ok(&u.path, u.host_abs) { continue; }
            if u.present { unknown_present.push(u); }
            else if u.readable { cands.push((&u.path, &u.abs, 0, false, u.same)); }
        }
    }

    let mut items: Vec<Item> = Vec::new();
    for (path, abs, status, exists, same) in cands {
        let action_trash;
        if status == 0 {
            if exists { continue; }
            action_trash = false;
        } else if status == 1 {
            if excluded_at(&ctx.excluded, path) >= 0 { continue; }
            action_trash = true;
        } else { action_trash = false; }
        let mut h = Hits::new();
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
        if status == 1 && ctx.excluded_truncated { h.add(10); }
        if unknown_all { h.add(8); }
        if ctx.overlap_all || ctx.overlap_abs.iter().any(|o| o == abs) { h.add(7); }
        let mut explained: Vec<&Rec> = Vec::new();
        for r in recs { for ch in &r.changes { if ch.path == path { explained.push(r); } } }
        if explained.is_empty() && !ctx.no_after { h.add(10); }
        for item in explained {
            if shared_with_me(item, std::slice::from_ref(&ctx.session_id)) { add_from(&mut h, 1, Some(&item.session_id)); continue; }
            if item.owner == Owner::Outside {
                let late = ctx.has_op && ctx.late_snapshot.as_deref() == Some(item.id.as_str()) && ctx.late_paths.iter().any(|p| p == path)
                    && item.changes.iter().find(|c| c.path == path).map(|c| c.deleted) == Some(true);
                if late { continue; }
                h.add(5); continue;
            }
            if item.owner == Owner::Op {
                let mine = if ctx.has_op { item.op_id.as_deref() == Some(ctx.op_id.as_str()) } else { item.made_session.as_deref() == Some(ctx.session_id.as_str()) };
                if !mine {
                    match &item.made_session {
                        Some(ms) if *ms != ctx.session_id => add_from(&mut h, 0, Some(ms)),
                        _ => h.add(5),
                    }
                }
                continue;
            }
            if item.session_id != ctx.session_id { add_from(&mut h, 0, Some(&item.session_id)); continue; }
            if let Some(peer) = shared_peer(item) {
                add_from(&mut h, 1, if peer.is_empty() { None } else { Some(peer.as_str()) });
            }
            if ctx.has_op || !rewind_turns.iter().any(|t| *t == item.turn_id) { h.add(5); continue; }
            if item.mixed { h.add(3); }
            if item.unconfirmed { h.add(4); }
            if item.broken { h.add(8); }
        }
        if ctx.no_after { if !same { h.add(6); } }
        else if judge.changes.iter().any(|c| c.path == path) { h.add(6); }
        if !h.present.iter().any(|p| *p) {
            items.push(Item { path: path.to_string(), group: if action_trash { Group::Trash } else { Group::Restore }, would_trash: false, reason: None, title_session: None, temporary: false, note: String::new() });
            continue;
        }
        let mut primary = 0usize;
        while !h.present[primary] { primary += 1; }
        let key = if primary == 1 { 1 } else { 0 };
        items.push(Item { path: path.to_string(), group: Group::Protect, would_trash: action_trash, reason: Some(reason_of(primary as i64)),
            title_session: h.title[key].clone(), temporary: h.temp, note: h.note() });
    }
    for u in unknown_present {
        if !u.readable { continue; }
        if u.same { continue; }
        let mut h = Hits::new();
        h.add(6);
        items.push(Item { path: u.path.clone(), group: Group::Protect, would_trash: false, reason: Some(Reason::Changed), title_session: None, temporary: false, note: h.note() });
    }
    items.sort_by(|a, b| a.path.as_bytes().cmp(b.path.as_bytes()));
    items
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

