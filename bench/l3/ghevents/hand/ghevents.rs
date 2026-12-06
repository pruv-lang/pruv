// Hand Rust for the pure parts of Lair src/backend/github-events.ts (commit 5f14b25b).
// Same entries, columns and loop shapes as root.pruv. Bytes are u8 and positions usize (LMAPHE-S1).
use std::collections::HashSet;

const OLD_MS: i64 = 7 * 24 * 60 * 60_000;
const FORGET_MS: i64 = 90 * 24 * 60 * 60_000;
const SEEN_MAX: usize = 2000;
const PENDING_MAX: usize = 20;
const PR_WINDOW_CREATED: usize = 30;
const PR_WINDOW_UPDATED: usize = 50;
const ISSUE_WINDOW: i64 = 30;
const DATE_MAX: i64 = 8_640_000_000_000_000;

pub fn needs_code(event: i64, drafts: bool) -> i64 {
    if event == 0 { return if drafts { 1 } else { 3 }; }
    if event == 1 { return 2; }
    4
}

pub fn merge_needs(codes: &[i64]) -> i64 {
    let mut bits = 0;
    let mut i = 0;
    while i < codes.len() {
        bits |= codes[i] & 7;
        i += 1;
    }
    bits
}

const PR_FIELDS: &str = "number title url isDraft createdAt updatedAt author{login} baseRefName headRefName headRefOid commits(last:1){nodes{commit{oid statusCheckRollup{state}}}}";

pub fn poll_query(needs: i64) -> String {
    let mut out = String::with_capacity(1024);
    out.push_str("query($owner:String!,$name:String!){rateLimit{cost remaining resetAt} repository(owner:$owner,name:$name){");
    let mut first = true;
    if needs & 1 != 0 {
        out.push_str("opened:pullRequests(states:OPEN,first:30,orderBy:{field:CREATED_AT,direction:DESC}){nodes{");
        out.push_str(PR_FIELDS);
        out.push_str("}}");
        first = false;
    }
    if needs & 2 != 0 {
        if !first { out.push(' '); }
        out.push_str("updated:pullRequests(states:OPEN,first:50,orderBy:{field:UPDATED_AT,direction:DESC}){nodes{");
        out.push_str(PR_FIELDS);
        out.push_str("}}");
        first = false;
    }
    if needs & 4 != 0 {
        if !first { out.push(' '); }
        out.push_str("issues(first:30,orderBy:{field:UPDATED_AT,direction:DESC}){nodes{number title url updatedAt timelineItems(last:10,itemTypes:[LABELED_EVENT]){nodes{... on LabeledEvent{id createdAt label{name} actor{login}}}}}}");
    }
    out.push_str("}}");
    out
}

fn part_ok(bytes: &[u8], lo: usize, hi: usize, max: usize, underscore: bool) -> bool {
    if lo >= hi || hi - lo > max { return false; }
    let mut i = lo;
    while i < hi {
        let c = bytes[i];
        if !(c.is_ascii_alphanumeric() || c == b'.' || c == b'-' || (underscore && c == b'_')) { return false; }
        i += 1;
    }
    true
}

pub fn repo_parts(repo: &str) -> i64 {
    let bytes = repo.as_bytes();
    let mut first = usize::MAX;
    let mut second = usize::MAX;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' {
            if first == usize::MAX { first = i; }
            else if second == usize::MAX { second = i; }
            else { return -1; }
        }
        i += 1;
    }
    if second == usize::MAX { return -1; }
    if !part_ok(bytes, 0, first, 253, false) || !part_ok(bytes, first + 1, second, 100, true)
        || !part_ok(bytes, second + 1, bytes.len(), 100, true) { return -1; }
    (first + 1024 * (second - first - 1)) as i64
}

fn clamp_ms(x: i64) -> i64 { if x < -DATE_MAX { -DATE_MAX } else if x > DATE_MAX { DATE_MAX } else { x } }

fn span_hi(ends: &[i64], k: usize, n: usize) -> usize {
    let e = ends[k];
    if e < 0 { 0 } else if e as u64 > n as u64 { n } else { e as usize }
}

fn span_lo(ends: &[i64], k: usize, n: usize) -> usize {
    if k == 0 { return 0; }
    let lo = span_hi(ends, k - 1, n);
    let hi = span_hi(ends, k, n);
    if lo < hi { lo } else { hi }
}

fn cut<'a>(s: &'a str, lo: usize, hi: usize) -> &'a str {
    if s.is_char_boundary(lo) && s.is_char_boundary(hi) { &s[lo..hi] } else { &s[0..0] }
}

fn span_eq(a: &[u8], alo: usize, ahi: usize, b: &[u8], blo: usize, bhi: usize) -> bool {
    if ahi - alo != bhi - blo { return false; }
    let mut i = 0;
    while i < ahi - alo {
        if a[alo + i] != b[blo + i] { return false; }
        i += 1;
    }
    true
}

fn span_cmp(a: &[u8], alo: usize, ahi: usize, b: &[u8], blo: usize, bhi: usize) -> i64 {
    let mut i = 0;
    while alo + i < ahi && blo + i < bhi {
        if a[alo + i] != b[blo + i] { return if a[alo + i] < b[blo + i] { -1 } else { 1 }; }
        i += 1;
    }
    if ahi - alo < bhi - blo { -1 } else if ahi - alo > bhi - blo { 1 } else { 0 }
}

// Does the '\n' separated list hold a segment equal to bytes[lo..hi] with ASCII case folded.
fn list_has(list: &[u8], count: i64, bytes: &[u8], lo: usize, hi: usize) -> bool {
    if count <= 0 { return false; }
    let mut start = 0;
    let mut i = 0;
    while i <= list.len() {
        if i == list.len() || list[i] == 10 {
            if i - start == hi - lo {
                let mut k = 0;
                while k < i - start && list[start + k].eq_ignore_ascii_case(&bytes[lo + k]) { k += 1; }
                if k == i - start { return true; }
            }
            start = i + 1;
        }
        i += 1;
    }
    false
}

fn put_pr_key(out: &mut String, prefix: &str, repo: &str, num: i64) {
    out.push_str(prefix);
    out.push_str(repo);
    out.push('#');
    out.push_str(&num.to_string());
}

fn event_key(r: i64, event: i64, repo: &str, pr_num: &[i64], pr_txt: &str, pr_ends: &[i64], lb_txt: &str, lb_ends: &[i64]) -> String {
    let mut out = String::new();
    let row = (r >> 2) as usize;
    if event == 2 {
        out.push_str("label:");
        out.push_str(cut(lb_txt, span_lo(lb_ends, row * 3 + 2, lb_txt.len()), span_hi(lb_ends, row * 3 + 2, lb_txt.len())));
    } else if r & 3 == 2 {
        put_pr_key(&mut out, "checks:", repo, pr_num[row]);
        out.push('@');
        out.push_str(cut(pr_txt, span_lo(pr_ends, row * 5 + 3, pr_txt.len()), span_hi(pr_ends, row * 5 + 3, pr_txt.len())));
    } else {
        put_pr_key(&mut out, "pr:", repo, pr_num[row]);
    }
    out
}

// byTime(a, b): time, then number, then key (byte order stands in for localeCompare).
#[allow(clippy::too_many_arguments)]
fn by_time(a: &[i64], b: &[i64], event: i64, repo: &str, pr_num: &[i64], pr_txt: &str, pr_ends: &[i64],
           lb_txt: &str, lb_ends: &[i64], p_keys: &str, p_ends: &[i64]) -> i64 {
    if a[2] != 0 && b[2] != 0 && a[1] != b[1] { return if a[1] < b[1] { -1 } else { 1 }; }
    if a[3] != b[3] { return if a[3] < b[3] { -1 } else { 1 }; }
    let (ra, rb) = (a[0], b[0]);
    if ra < 0 && rb < 0 {
        let (ia, ib) = ((-ra - 1) as usize, (-rb - 1) as usize);
        let kb = p_keys.as_bytes();
        return span_cmp(kb, span_lo(p_ends, ia, kb.len()), span_hi(p_ends, ia, kb.len()),
            kb, span_lo(p_ends, ib, kb.len()), span_hi(p_ends, ib, kb.len()));
    }
    if ra >= 0 && rb >= 0 {
        let ka = event_key(ra, event, repo, pr_num, pr_txt, pr_ends, lb_txt, lb_ends);
        let kb = event_key(rb, event, repo, pr_num, pr_txt, pr_ends, lb_txt, lb_ends);
        return span_cmp(ka.as_bytes(), 0, ka.len(), kb.as_bytes(), 0, kb.len());
    }
    let pk = p_keys.as_bytes();
    if ra < 0 {
        let ia = (-ra - 1) as usize;
        let kb = event_key(rb, event, repo, pr_num, pr_txt, pr_ends, lb_txt, lb_ends);
        return span_cmp(pk, span_lo(p_ends, ia, pk.len()), span_hi(p_ends, ia, pk.len()), kb.as_bytes(), 0, kb.len());
    }
    let ib = (-rb - 1) as usize;
    let ka = event_key(ra, event, repo, pr_num, pr_txt, pr_ends, lb_txt, lb_ends);
    span_cmp(ka.as_bytes(), 0, ka.len(), pk, span_lo(p_ends, ib, pk.len()), span_hi(p_ends, ib, pk.len()))
}

// Event records are four i64: ref, at ms, at ok flag (1 when the time parsed and orders), number.
fn push_ev(list: &mut Vec<i64>, r: i64, at: i64, ok: i64, num: i64) {
    list.push(r);
    list.push(at);
    list.push(ok);
    list.push(num);
}

#[allow(clippy::too_many_arguments)]
fn sort_events(list: &mut Vec<i64>, desc: bool, event: i64, repo: &str, pr_num: &[i64], pr_txt: &str, pr_ends: &[i64],
               lb_txt: &str, lb_ends: &[i64], p_keys: &str, p_ends: &[i64]) {
    let n = list.len() / 4;
    let mut i = 1;
    while i < n {
        let mut j = i;
        while j > 0 {
            let (lo, hi) = (4 * (j - 1), 4 * j);
            let c = if desc {
                by_time(&list[hi..hi + 4], &list[lo..lo + 4], event, repo, pr_num, pr_txt, pr_ends, lb_txt, lb_ends, p_keys, p_ends)
            } else {
                by_time(&list[lo..lo + 4], &list[hi..hi + 4], event, repo, pr_num, pr_txt, pr_ends, lb_txt, lb_ends, p_keys, p_ends)
            };
            if c <= 0 { break; }
            for k in 0..4 { list.swap(lo + k, hi + k); }
            j -= 1;
        }
        i += 1;
    }
}

fn verdict_of(v_txt: &str, v_ends: &[i64], v_code: &[i64], bytes: &[u8], lo: usize, hi: usize) -> i64 {
    let vb = v_txt.as_bytes();
    let mut k = 0;
    while k < v_code.len() {
        if span_eq(vb, span_lo(v_ends, k, vb.len()), span_hi(v_ends, k, vb.len()), bytes, lo, hi) { return v_code[k]; }
        k += 1;
    }
    3
}

fn add_known<'a>(known: &mut HashSet<&'a str>, text: &'a str) {
    let bytes = text.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 10 {
            known.insert(cut(text, start, i));
            start = i + 1;
        }
        i += 1;
    }
}

// Output: [flags, best, n_seen, seen.., n_skip, (code, value).., n_add, add.., n_pending, pending.., n_need, need..]
// flags bit0 partial, bit1 write the partial skip line. -1 alone means the columns do not agree.
#[allow(clippy::too_many_arguments)]
pub fn match_events(
    sc: &[i64], repo: &str, branch: &str, authors: &str, labels: &str, known_text: &str,
    p_at: &[i64], p_flags: &[i64], p_num: &[i64], p_keys: &str, p_ends: &[i64],
    pr_num: &[i64], pr_flags: &[i64], pr_created: &[i64], pr_updated: &[i64], pr_txt: &str, pr_ends: &[i64],
    lb_num: &[i64], lb_flags: &[i64], lb_created: &[i64], lb_txt: &str, lb_ends: &[i64], lb_full: &[i64],
    v_txt: &str, v_ends: &[i64], v_code: &[i64],
) -> Vec<i64> {
    let rows = pr_num.len();
    let lrows = lb_num.len();
    if sc.len() != 10 || p_flags.len() != p_at.len() || p_num.len() != p_at.len() || p_ends.len() != p_at.len()
        || pr_flags.len() != rows || pr_created.len() != rows || pr_updated.len() != rows || pr_ends.len() != 5 * rows
        || lb_flags.len() != lrows || lb_created.len() != lrows || lb_ends.len() != 3 * lrows
        || v_ends.len() != v_code.len() || sc[9] < 0 || sc[9] as usize > rows {
        return vec![-1];
    }
    let event = sc[0];
    let opts = sc[1];
    let (drafts, anyone, primed, has_since) = (opts & 1 != 0, opts & 2 != 0, opts & 4 != 0, opts & 8 != 0);
    let (n_authors, n_labels) = (sc[2], sc[3]);
    let armed = clamp_ms(sc[4]);
    let now = clamp_ms(sc[5]);
    let since = clamp_ms(sc[6]);
    let n_opened = sc[9] as usize;
    let ab = authors.as_bytes();
    let lbb = labels.as_bytes();
    let bb = branch.as_bytes();
    let prb = pr_txt.as_bytes();
    let lbtb = lb_txt.as_bytes();

    let mut known: HashSet<&str> = HashSet::new();
    add_known(&mut known, known_text);

    let mut seen: Vec<i64> = Vec::new();
    let mut skips: Vec<i64> = Vec::new();
    let mut need: Vec<i64> = Vec::new();
    let mut old: Vec<i64> = Vec::new();
    let mut fresh: Vec<i64> = Vec::new();

    if event == 0 || event == 1 {
        let mut order: Vec<i64> = Vec::with_capacity(rows);
        let mut i = 0;
        while i < rows { order.push(i as i64); i += 1; }
        i = 1;
        while i < rows {
            let x = order[i];
            let mut j = i;
            while j > 0 && pr_num[order[j - 1] as usize] > pr_num[x as usize] {
                order[j] = order[j - 1];
                j -= 1;
            }
            order[j] = x;
            i += 1;
        }
        let mut at = 0;
        while at < rows {
            let row = order[at] as usize;
            at += 1;
            if at < rows && pr_num[order[at] as usize] == pr_num[row] { continue; }
            let base = (span_lo(pr_ends, row * 5, prb.len()), span_hi(pr_ends, row * 5, prb.len()));
            let author = (span_lo(pr_ends, row * 5 + 1, prb.len()), span_hi(pr_ends, row * 5 + 1, prb.len()));
            if !bb.is_empty() && !span_eq(prb, base.0, base.1, bb, 0, bb.len()) { continue; }
            if n_authors > 0 && !list_has(ab, n_authors, prb, author.0, author.1) { continue; }
            let num = pr_num[row];
            let is_draft = pr_flags[row] & 1 != 0;
            let r = (row as i64) << 2;
            if event == 0 {
                let mut dkey = String::with_capacity(32);
                put_pr_key(&mut dkey, "draft:", repo, num);
                if is_draft && !drafts {
                    if !known.contains(dkey.as_str()) { seen.push(r | 3); }
                    continue;
                }
                let mut key = String::with_capacity(32);
                put_pr_key(&mut key, "pr:", repo, num);
                if known.contains(key.as_str()) { push_ev(&mut old, r, pr_created[row], pr_flags[row] >> 1 & 1, num); continue; }
                let created_ok = pr_flags[row] & 2 != 0;
                let created = clamp_ms(pr_created[row]);
                if !drafts && known.contains(dkey.as_str()) {
                    if !primed && created_ok && created <= armed { seen.push(r); continue; }
                    push_ev(&mut fresh, r | 1, now, 0, num);
                    continue;
                }
                if created_ok && created > armed { push_ev(&mut fresh, r, created, 1, num); }
                else if !primed { seen.push(r); }
            } else {
                if is_draft { continue; }
                let rollup = (span_lo(pr_ends, row * 5 + 2, prb.len()), span_hi(pr_ends, row * 5 + 2, prb.len()));
                let head = (span_lo(pr_ends, row * 5 + 3, prb.len()), span_hi(pr_ends, row * 5 + 3, prb.len()));
                let roid = (span_lo(pr_ends, row * 5 + 4, prb.len()), span_hi(pr_ends, row * 5 + 4, prb.len()));
                let failed = span_eq(prb, rollup.0, rollup.1, b"FAILURE", 0, 7) || span_eq(prb, rollup.0, rollup.1, b"ERROR", 0, 5);
                if !failed || head.0 == head.1 || !span_eq(prb, roid.0, roid.1, prb, head.0, head.1) { continue; }
                let mut key = String::with_capacity(64);
                put_pr_key(&mut key, "checks:", repo, num);
                key.push('@');
                key.push_str(cut(pr_txt, head.0, head.1));
                if known.contains(key.as_str()) { push_ev(&mut old, r | 2, now, 0, num); }
                else if !primed { seen.push(r | 2); }
                else { push_ev(&mut fresh, r | 2, now, 0, num); }
            }
        }
    } else {
        let mut row = 0;
        while row < lrows {
            let label = (span_lo(lb_ends, row * 3, lbtb.len()), span_hi(lb_ends, row * 3, lbtb.len()));
            let actor = (span_lo(lb_ends, row * 3 + 1, lbtb.len()), span_hi(lb_ends, row * 3 + 1, lbtb.len()));
            let id = (span_lo(lb_ends, row * 3 + 2, lbtb.len()), span_hi(lb_ends, row * 3 + 2, lbtb.len()));
            row += 1;
            let row = row - 1;
            if !list_has(lbb, n_labels, lbtb, label.0, label.1) { continue; }
            if n_authors > 0 && !list_has(ab, n_authors, lbtb, actor.0, actor.1) { continue; }
            let mut key = String::with_capacity(48);
            key.push_str("label:");
            key.push_str(cut(lb_txt, id.0, id.1));
            let r = (row as i64) << 2;
            if known.contains(key.as_str()) { push_ev(&mut old, r, lb_created[row], lb_flags[row] & 1, lb_num[row]); continue; }
            let created = clamp_ms(lb_created[row]);
            if lb_flags[row] & 1 == 0 || created <= armed { continue; }
            push_ev(&mut fresh, r, created, 1, lb_num[row]);
        }
    }

    // Age of timed events: pr-opened and label events carry a real time; ready and checks events do not.
    let mut aged: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < fresh.len() / 4 {
        let e = 4 * i;
        i += 1;
        let timed = event == 2 || fresh[e] & 3 == 0;
        if timed && now - fresh[e + 1] > FORGET_MS { continue; }
        if timed && now - fresh[e + 1] > OLD_MS {
            skips.push(1);
            skips.push(fresh[e]);
            seen.push(fresh[e]);
            continue;
        }
        push_ev(&mut aged, fresh[e], fresh[e + 1], fresh[e + 2], fresh[e + 3]);
    }

    let mut add: Vec<i64> = Vec::new();
    i = 0;
    while i < aged.len() / 4 {
        let e = 4 * i;
        i += 1;
        let r = aged[e];
        let (bytes, alo, ahi) = if event == 2 {
            let row = (r >> 2) as usize;
            (lbtb, span_lo(lb_ends, row * 3 + 1, lbtb.len()), span_hi(lb_ends, row * 3 + 1, lbtb.len()))
        } else {
            let row = (r >> 2) as usize;
            (prb, span_lo(pr_ends, row * 5 + 1, prb.len()), span_hi(pr_ends, row * 5 + 1, prb.len()))
        };
        let mut verdict = 0;
        if !(anyone || n_authors > 0) {
            if alo == ahi { verdict = 1; }
            else {
                verdict = verdict_of(v_txt, v_ends, v_code, bytes, alo, ahi);
                if verdict == 3 {
                    let mut dup = false;
                    let mut k = 0;
                    while k < need.len() {
                        let nr = need[k];
                        let (nb, nlo, nhi) = if event == 2 {
                            let row = (nr >> 2) as usize;
                            (lbtb, span_lo(lb_ends, row * 3 + 1, lbtb.len()), span_hi(lb_ends, row * 3 + 1, lbtb.len()))
                        } else {
                            let row = (nr >> 2) as usize;
                            (prb, span_lo(pr_ends, row * 5 + 1, prb.len()), span_hi(pr_ends, row * 5 + 1, prb.len()))
                        };
                        if span_eq(nb, nlo, nhi, bytes, alo, ahi) { dup = true; }
                        k += 1;
                    }
                    if !dup { need.push(r); }
                }
            }
        }
        if verdict == 0 { push_ev(&mut add, r, aged[e + 1], aged[e + 2], aged[e + 3]); }
        else if verdict == 1 { skips.push(2); skips.push(r); seen.push(r); }
    }

    sort_events(&mut add, false, event, repo, pr_num, pr_txt, pr_ends, lb_txt, lb_ends, p_keys, p_ends);
    let mut pending: Vec<i64> = Vec::with_capacity(4 * (p_at.len() + add.len() / 4));
    i = 0;
    while i < p_at.len() {
        push_ev(&mut pending, -(i as i64) - 1, p_at[i], p_flags[i] & 1, p_num[i]);
        i += 1;
    }
    i = 0;
    while i < add.len() / 4 {
        push_ev(&mut pending, add[4 * i], add[4 * i + 1], add[4 * i + 2], add[4 * i + 3]);
        i += 1;
    }
    sort_events(&mut pending, false, event, repo, pr_num, pr_txt, pr_ends, lb_txt, lb_ends, p_keys, p_ends);
    let mut drop = 0;
    if pending.len() / 4 > PENDING_MAX {
        drop = pending.len() / 4 - PENDING_MAX;
        skips.push(3);
        skips.push(drop as i64);
        i = 0;
        while i < drop { seen.push(pending[4 * i]); i += 1; }
    }

    let mut cand: Vec<i64> = Vec::with_capacity(old.len() + add.len());
    cand.extend_from_slice(&old);
    cand.extend_from_slice(&add);
    sort_events(&mut cand, true, event, repo, pr_num, pr_txt, pr_ends, lb_txt, lb_ends, p_keys, p_ends);
    let mut best: i64 = -1;
    let mut found = false;
    i = 0;
    while i < cand.len() / 4 {
        let r = cand[4 * i];
        let row = (r >> 2) as usize;
        let (bytes, alo, ahi) = if event == 2 {
            (lbtb, span_lo(lb_ends, row * 3 + 1, lbtb.len()), span_hi(lb_ends, row * 3 + 1, lbtb.len()))
        } else {
            (prb, span_lo(pr_ends, row * 5 + 1, prb.len()), span_hi(pr_ends, row * 5 + 1, prb.len()))
        };
        let open = anyone || n_authors > 0;
        let verdict = if open || alo == ahi { 3 } else { verdict_of(v_txt, v_ends, v_code, bytes, alo, ahi) };
        if i == 0 && !open && alo != ahi && verdict == 3 {
            let mut dup = false;
            let mut k = 0;
            while k < need.len() {
                let nr = need[k];
                let nrow = (nr >> 2) as usize;
                let (nb, nlo, nhi) = if event == 2 {
                    (lbtb, span_lo(lb_ends, nrow * 3 + 1, lbtb.len()), span_hi(lb_ends, nrow * 3 + 1, lbtb.len()))
                } else {
                    (prb, span_lo(pr_ends, nrow * 5 + 1, prb.len()), span_hi(pr_ends, nrow * 5 + 1, prb.len()))
                };
                if span_eq(nb, nlo, nhi, bytes, alo, ahi) { dup = true; }
                k += 1;
            }
            if !dup { need.push(r); }
        }
        if !found && (open || (alo != ahi && verdict == 0)) { best = r; found = true; }
        i += 1;
    }

    let mut partial = false;
    if has_since {
        if n_opened >= PR_WINDOW_CREATED && n_opened <= rows && pr_flags[n_opened - 1] & 2 != 0 && clamp_ms(pr_created[n_opened - 1]) > since { partial = true; }
        if rows - n_opened >= PR_WINDOW_UPDATED && pr_flags[rows - 1] & 4 != 0 && clamp_ms(pr_updated[rows - 1]) > since { partial = true; }
        if sc[7] >= ISSUE_WINDOW && opts & 32 != 0 && clamp_ms(sc[8]) > since { partial = true; }
        i = 0;
        while i < lb_full.len() {
            if clamp_ms(lb_full[i]) > since { partial = true; }
            i += 1;
        }
    }
    let skip_partial = partial && opts & 16 == 0;
    if skip_partial { skips.push(4); skips.push(0); }

    let mut out: Vec<i64> = Vec::with_capacity(8 + seen.len() + skips.len() + add.len() / 4 + pending.len() / 4 - drop + need.len());
    out.push(i64::from(partial) + 2 * i64::from(skip_partial));
    out.push(best);
    out.push(seen.len() as i64);
    out.extend_from_slice(&seen);
    out.push((skips.len() / 2) as i64);
    out.extend_from_slice(&skips);
    out.push((add.len() / 4) as i64);
    i = 0;
    while i < add.len() / 4 { out.push(add[4 * i]); i += 1; }
    out.push((pending.len() / 4 - drop) as i64);
    i = drop;
    while i < pending.len() / 4 { out.push(pending[4 * i]); i += 1; }
    out.push(need.len() as i64);
    out.extend_from_slice(&need);
    out
}

// Output: [overflow, refs..]; a ref >= 0 keeps current[ref], a ref < 0 adds new key -ref-1 (stamped with now by the host).
pub fn merge_seen(cur_txt: &str, cur_ms: &[i64], cur_flags: &[i64], new_txt: &str, now: i64) -> Vec<i64> {
    if cur_flags.len() != cur_ms.len() { return vec![-1]; }
    let now = clamp_ms(now);
    let mut have: HashSet<&str> = HashSet::new();
    add_known(&mut have, cur_txt);
    let mut refs: Vec<i64> = Vec::with_capacity(cur_ms.len() + 8);
    let mut i = 0;
    while i < cur_ms.len() {
        if !(cur_flags[i] & 1 != 0 && now - clamp_ms(cur_ms[i]) > FORGET_MS) { refs.push(i as i64); }
        i += 1;
    }
    let nb = new_txt.as_bytes();
    let mut start = 0;
    let mut j: i64 = 0;
    i = 0;
    while i < nb.len() {
        if nb[i] == 10 {
            if have.insert(cut(new_txt, start, i)) { refs.push(-j - 1); }
            j += 1;
            start = i + 1;
        }
        i += 1;
    }
    let overflow = if refs.len() > SEEN_MAX { refs.len() - SEEN_MAX } else { 0 };
    let mut out: Vec<i64> = Vec::with_capacity(1 + refs.len() - overflow);
    out.push(overflow as i64);
    i = overflow;
    while i < refs.len() { out.push(refs[i]); i += 1; }
    out
}
