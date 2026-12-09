// LMAP-WW: Lair dc75b4738 src/backend/app-actions.ts claim trail (1574-1581, 1585), stepTitle (2339-2351), engineTitle (2380-2382,
// SAID.registerProject 287) and the blocked-plan reason lines (2415-2417). Same types, fns and loops as root.pruv.
// Callees copied unchanged from bench/l3/actionpick (LMAP-UW): clip (298: UTF-16 cut, KD-clip) and the JS trim set (space_width..trim_end).

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang { Ko, En }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MergeAct { Merge, SyncBase, Clean, Recheck }
#[derive(Clone, Debug)]
pub struct EngTitle { pub same_lang: bool, pub title: String, pub title_ko: String, pub title_en: String, pub add_project_evidence: bool }
#[derive(Clone, Debug)]
pub struct Prob { pub n: usize, pub card_title_ko: String, pub card_title_en: String, pub merge: Option<MergeAct>, pub text_ko: String, pub text_en: String, pub has_i18n: bool }
#[derive(Clone, Debug)]
pub struct Reasons { pub ko: String, pub en: String }


fn space_width(text: &str, i: usize, wide: bool) -> usize {
    let b: &[u8] = text.as_bytes();
    let a: u8 = b[i];
    if wide {
        if a < 32 || a == 127 { return 1; }
        if a == 194 && b.len() - i >= 2 && 128 <= b[i + 1] && b[i + 1] <= 159 { return 2; }
    }
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle: u8 = b[i + 1];
        let c: u8 = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    0
}

fn space_before(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    if space_width(text, hi - 1, wide) == 1 { return 1; }
    if hi - lo >= 2 && space_width(text, hi - 2, wide) == 2 { return 2; }
    if hi - lo >= 3 && space_width(text, hi - 3, wide) == 3 { return 3; }
    0
}

fn trim_start(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    let mut start: usize = lo;
    while start < hi {
        let width: usize = space_width(text, start, wide);
        if width == 0 || width > hi - start { break; }
        start += width;
    }
    start
}

fn trim_end(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    let mut end: usize = hi;
    while end > lo {
        let width: usize = space_before(text, lo, end, wide);
        if width == 0 { break; }
        end -= width;
    }
    end
}


// ---- clip (:298), copied from bench/l3/actionpick
fn push_clipped(mut out: String, value: &str, max: usize) -> String {
    let n: usize = value.len();
    if units_over(value, 0, n, max) {
        let cut: usize = if max > 0 { max - 1 } else { 0 };
        let p: usize = units_prefix(value, cut);
        out.push_str(&value[..p]);
        out.push('\u{2026}');
        return out;
    }
    out.push_str(value);
    out
}

pub fn clip(value: &str, max: usize) -> String { push_clipped(String::new(), value, max) }

// UTF-16 length of text[lo..hi] from UTF-8 bytes (4-byte sequences are two units), stopping once past `cap`.
fn units_over(text: &str, lo: usize, hi: usize, cap: usize) -> bool {
    let b: &[u8] = text.as_bytes();
    let mut units: usize = 0;
    for &c in &b[lo..hi] {
        if c < 128 || c >= 192 {
            units += if c >= 240 { 2 } else { 1 };
            if units > cap { return true; }
        }
    }
    false
}

fn units_prefix(text: &str, cap: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut cut: usize = 0;
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c: u8 = b[i];
        if c < 128 || c >= 192 {
            if text.is_char_boundary(i) { cut = i; }
            let w: usize = if c >= 240 { 2 } else { 1 };
            if units + w > cap { return cut; }
            units += w;
        }
        i += 1;
    }
    n
}


// ---- chain trail (claim 1574-1581, 1585). CHAIN_PATH_MAX = 8.
fn last_differs(trail: &Vec<String>, s: &str) -> bool {
    match trail.last() {
        None => true,
        Some(last) => last != s,
    }
}

pub fn chain_trail(prev: &Option<Vec<String>>, from_ai_title: &Option<String>, session_title: &str, session_id: &str, target_title: &str) -> Vec<String> {
    let mut trail: Vec<String> = Vec::new();
    match prev {
        Some(v) => {
            let m: usize = v.len();
            let mut j: usize = 0;
            while j < m {
                trail.push(v[j].clone());
                j += 1;
            }
        }
        None => {
            if let Some(t) = from_ai_title { trail.push(clip(t, 60)); }
        }
    }
    let n: usize = session_title.len();
    let start: usize = trim_start(session_title, 0, n, false);
    let end: usize = trim_end(session_title, start, n, false);
    let mut here: String = clip(session_id, 60);
    if start < end { here = clip(&session_title[start..end], 60); }
    if last_differs(&trail, &here) { trail.push(here); }
    let there: String = clip(target_title, 60);
    if last_differs(&trail, &there) { trail.push(there); }
    let count: usize = trail.len();
    if count > 8 { trail.drain(0..count - 8); }
    trail
}

pub fn sent_title(title: &str) -> String { clip(title, 120) }

// ---- stepTitle (2339-2351)
fn push_step_title(mut out: String, card_title: &str, merge: Option<MergeAct>, lang: Lang) -> String {
    match merge {
        Some(act) => {
            match act {
                MergeAct::Merge => { out.push_str(match lang { Lang::Ko => "작업트리 합치기", Lang::En => "Merge worktree" }); return out; }
                MergeAct::SyncBase => { out.push_str(match lang { Lang::Ko => "기준 받기", Lang::En => "Pull base" }); return out; }
                MergeAct::Clean => { out.push_str(match lang { Lang::Ko => "작업트리 정리", Lang::En => "Clean up worktree" }); return out; }
                MergeAct::Recheck => { out.push_str(match lang { Lang::Ko => "합치기 복구 다시 확인", Lang::En => "Recheck merge recovery" }); return out; }
            }
        }
        None => {}
    }
    push_clipped(out, card_title, 60)
}

pub fn step_title(card_title: &str, merge: Option<MergeAct>, lang: Lang) -> String { push_step_title(String::new(), card_title, merge, lang) }

// ---- engineTitle (2380-2382)
pub fn engine_title(t: &EngTitle, lang: Lang) -> String {
    if t.same_lang { return t.title.clone(); }
    if t.add_project_evidence {
        match lang {
            Lang::Ko => { return String::from("프로젝트 등록"); }
            Lang::En => { return String::from("Register project"); }
        }
    }
    match lang {
        Lang::Ko => t.title_ko.clone(),
        Lang::En => t.title_en.clone(),
    }
}

// ---- blocked-plan reasons (2415-2417)
fn reasons_line(out: String, ps: &Vec<Prob>, lang: Lang) -> String {
    let mut o: String = out;
    let count: usize = ps.len();
    let mut k: usize = 0;
    while k < count {
        let p: &Prob = &ps[k];
        if k > 0 { o.push_str(" / "); }
        o.push_str(&p.n.to_string());
        o.push_str(". ");
        match lang {
            Lang::Ko => {
                o = push_step_title(o, &p.card_title_ko, p.merge, lang);
                o.push_str(": ");
                o = push_clipped(o, &p.text_ko, 160);
            }
            Lang::En => {
                o = push_step_title(o, &p.card_title_en, p.merge, lang);
                o.push_str(": ");
                o = push_clipped(o, &p.text_en, 160);
            }
        }
        k += 1;
    }
    o
}

fn all_i18n(ps: &Vec<Prob>) -> bool {
    let count: usize = ps.len();
    let mut k: usize = 0;
    while k < count {
        let p: &Prob = &ps[k];
        if !p.has_i18n { return false; }
        k += 1;
    }
    true
}

pub fn blocked_reasons(ps: &Vec<Prob>) -> Option<Reasons> {
    if ps.len() == 0 || !all_i18n(ps) { return None; }
    let ko_all: String = reasons_line(String::new(), ps, Lang::Ko);
    let en_all: String = reasons_line(String::new(), ps, Lang::En);
    let ko: String = clip(&ko_all, 300);
    let en: String = clip(&en_all, 300);
    Some(Reasons { ko, en })
}
