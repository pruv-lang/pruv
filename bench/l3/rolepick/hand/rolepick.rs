// LMAP-AP hand Rust: Lair 6b68cbdf src/shared/role-policy.ts — tierOf, pickEffort, fillSlot, fillPreset (roles part),
// mergeRoleSlots, appUse, roleDefaultMode, with ROLE_IDS / OPTIONAL_ROLES / PRESETS and ENGINE_IDS
// (src/shared/contracts.ts:470) as fixed tables by code. This is the shape reference for root.pruv.
//
// Codes (fixed tables, the TS order):
//   RoleId      research 0, design 1, implement 2, verify 3, review 4, chores 5, debate 6, docs 7, translate 8
//   RoleUse     delegate 0, main 1, off 2
//   WorkerMode  research 0, generate 1, write 2, check 3 (a model's modes are a bit set: bit m for mode m)
//   EngineId    codex 0, claude 1, agy 2, grok 3, opencode 4, kiro 5, qwen 6, gemini 7, copilot 8, cursor 9
//   ModelTier   cheap 0, mid 1, strong 2
//   effort level  none -1 (undefined), low 0, medium 1, high 2
//   PresetId    save 0, balanced 1, best 2, lair-dev 3
//   frequency   low 0, normal 1, high 2
//   three-state slot field  undefined 0, null 1, value 2
// `toLowerCase()` is ASCII A..Z (KD-2).
#![allow(dead_code)]

const DELEGATE: i64 = 0;
const MAIN: i64 = 1;
const OFF: i64 = 2;
const M_RESEARCH: i64 = 0;
const M_GENERATE: i64 = 1;
const M_WRITE: i64 = 2;
const CHEAP: i64 = 0;
const MID: i64 = 1;
const STRONG: i64 = 2;
const UNDEF: i64 = 0;
const VALUE: i64 = 2;
const ROLES: i64 = 9;

// one PresetSlot: tier, effort level (-1 none), otherEngine (no preset sets `example`)
pub struct Slot { present: bool, tier: i64, effort: i64, other: bool }

// one role of a filled preset: use, the target count (0: targets null) and the targets in order
pub struct RoleFill { use_code: i64, n: i64, i0: i64, e0: Option<String>, i1: i64, e1: Option<String> }

// ---------------------------------------------------------------- tables
// ROLE_IDS[role]
pub fn role_id(role: i64) -> String {
    let names: [&str; 9] = ["research", "design", "implement", "verify", "review", "chores", "debate", "docs", "translate"];
    String::from(names[role as usize])
}

// OPTIONAL_ROLES.has(role)
pub fn is_optional_role(role: i64) -> bool {
    role >= 6
}

// ENGINE_IDS[engine]
pub fn engine_id(engine: i64) -> String {
    let names: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
    String::from(names[engine as usize])
}

// ---------------------------------------------------------------- mergeRoleSlots
// Layer k: targets state tstate[k] with items titems[tends[k-1]..tends[k]] (ends are cumulative, a null or undefined
// layer adds no items), first fstate[k] / fval[k], second sstate[k] / sval[k]. The slots are a source range (base or
// one layer's targets) plus the layer that last wrote slot 0 / slot 1 (-1: not written); a slot past the source end
// that only slot 1 fills is a hole (`slots[1] = x` on an empty array), dropped like null.
fn merge_slots<T: Copy>(base: &[T], tstate: &[i64], titems: &[T], tends: &[i64], fstate: &[i64], fval: &[T],
                        sstate: &[i64], sval: &[T]) -> Vec<T> {
    let mut from_base = true;
    let mut lo: usize = 0;
    let mut hi: usize = base.len();
    let mut first: i64 = -1;
    let mut second: i64 = -1;
    let mut k: usize = 0;
    while k < tstate.len() {
        if tstate[k] != UNDEF {
            from_base = false;
            lo = if k == 0 { 0 } else { tends[k - 1] as usize };
            hi = tends[k] as usize;
            first = -1;
            second = -1;
        } else {
            if fstate[k] != UNDEF {
                first = k as i64;
            }
            if sstate[k] != UNDEF {
                second = k as i64;
            }
        }
        k += 1;
    }
    let n = hi - lo;
    let mut size = n;
    if first >= 0 && size < 1 {
        size = 1;
    }
    if second >= 0 && size < 2 {
        size = 2;
    }
    let mut out: Vec<T> = Vec::with_capacity(size);
    let mut i: usize = 0;
    while i < size {
        if i == 0 && first >= 0 {
            if fstate[first as usize] == VALUE {
                out.push(fval[first as usize]);
            }
        } else if i == 1 && second >= 0 {
            if sstate[second as usize] == VALUE {
                out.push(sval[second as usize]);
            }
        } else if i < n {
            if from_base {
                out.push(base[i]);
            } else {
                out.push(titems[lo + i]);
            }
        }
        i += 1;
    }
    out
}

pub fn merge_role_slots(base: &Vec<i64>, tstate: &Vec<i64>, titems: &Vec<i64>, tends: &Vec<i64>, fstate: &Vec<i64>,
                        fval: &Vec<i64>, sstate: &Vec<i64>, sval: &Vec<i64>) -> Vec<i64> {
    merge_slots::<i64>(base, tstate, titems, tends, fstate, fval, sstate, sval)
}

// ---------------------------------------------------------------- appUse / roleDefaultMode
pub fn app_use(role: i64) -> i64 {
    if is_optional_role(role) {
        return OFF;
    }
    if role == 1 || role == 3 { MAIN } else { DELEGATE }
}

pub fn role_default_mode(role: i64) -> i64 {
    if role == 2 {
        return M_WRITE;
    }
    if role == 5 || role == 7 || role == 8 {
        return M_GENERATE;
    }
    M_RESEARCH
}

// ---------------------------------------------------------------- tierOf
fn lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 { b + 32 } else { b }
}

// t.toLowerCase().includes(pat), byte-wise on UTF-8 (a code point match is a byte match)
fn contains_fold(t: &str, pat: &str) -> bool {
    let (t, p) = (t.as_bytes(), pat.as_bytes());
    if p.len() > t.len() {
        return false;
    }
    let mut i: usize = 0;
    while i <= t.len() - p.len() {
        let mut j: usize = 0;
        while j < p.len() && lower(t[i + j]) == p[j] {
            j += 1;
        }
        if j == p.len() {
            return true;
        }
        i += 1;
    }
    false
}

pub fn tier_of(model: &str) -> i64 {
    let cheap: [&str; 8] = ["haiku", "luna", "mini", "flash", "fast", "terra", "small", "lite"];
    let strong: [&str; 5] = ["opus", "fable", "astra", "ultra", "max"];
    let mut k: usize = 0;
    while k < 8 {
        if contains_fold(model, cheap[k]) {
            return CHEAP;
        }
        k += 1;
    }
    k = 0;
    while k < 5 {
        if contains_fold(model, strong[k]) {
            return STRONG;
        }
        k += 1;
    }
    MID
}

// ---------------------------------------------------------------- pickEffort
// w is the word of the level (low / medium / high)
fn is_level(w: &str, level: i64) -> bool {
    if level == 0 { w == "low" } else if level == 1 { w == "medium" } else { w == "high" }
}

// an owned copy of an effort word
fn own(w: &str) -> String {
    String::from(w)
}

// pickEffort over efforts = words[lo..hi]
fn pick_effort_in(level: i64, words: &Vec<String>, lo: usize, hi: usize) -> Option<String> {
    if level < 0 || lo == hi {
        return None;
    }
    let mut i = lo;
    while i < hi {
        if is_level(&words[i], level) {
            return Some(own(&words[i]));
        }
        i += 1;
    }
    if level == 0 {
        return Some(own(&words[lo]));
    }
    if level == 2 {
        return Some(own(&words[hi - 1]));
    }
    Some(own(&words[lo + (hi - lo) / 2]))
}

pub fn pick_effort(level: i64, efforts: &Vec<String>) -> Option<String> {
    pick_effort_in(level, efforts, 0, efforts.len())
}

// ---------------------------------------------------------------- fillSlot
// item i is in `usable`: it has the mode and, for otherEngine, another engine than avoid
fn usable(i: usize, mode: i64, other: bool, avoid: i64, engines: &Vec<i64>, modes: &Vec<i64>) -> bool {
    (modes[i] >> mode) & 1 == 1 && (!other || engines[i] != avoid)
}

// usable.find(item => tierOf(item.model) === tier), or -1
fn find_tier(tier: i64, mode: i64, other: bool, avoid: i64, engines: &Vec<i64>, models: &Vec<String>, modes: &Vec<i64>) -> i64 {
    let mut i: usize = 0;
    while i < models.len() {
        if usable(i, mode, other, avoid, engines, modes) && tier_of(&models[i]) == tier {
            return i as i64;
        }
        i += 1;
    }
    -1
}

// fillSlot: slot = (tier, effort, other, example engine (-1: no example), example pattern); the chosen model index
// (-1: undefined result)
fn fill_slot(tier: i64, other: bool, ex_engine: i64, ex_pattern: &str, mode: i64, avoid: i64,
             engines: &Vec<i64>, models: &Vec<String>, modes: &Vec<i64>) -> i64 {
    let mut chosen: i64 = -1;
    if ex_engine >= 0 {
        let mut i: usize = 0;
        while i < models.len() && chosen < 0 {
            if usable(i, mode, other, avoid, engines, modes) && engines[i] == ex_engine && contains_fold(&models[i], ex_pattern) {
                chosen = i as i64;
            }
            i += 1;
        }
    }
    if chosen < 0 {
        chosen = find_tier(tier, mode, other, avoid, engines, models, modes);
    }
    if chosen < 0 && (tier == CHEAP || tier == STRONG) {
        chosen = find_tier(MID, mode, other, avoid, engines, models, modes);
    }
    chosen
}

// the effort key of the target fillSlot built for model `chosen`: pickEffort over its efforts, dropped when empty
fn slot_effort(chosen: i64, effort: i64, words: &Vec<String>, ends: &Vec<i64>) -> Option<String> {
    if chosen < 0 {
        return None;
    }
    let c = chosen as usize;
    let lo = if c == 0 { 0 } else { ends[c - 1] };
    let hi = ends[c];
    // only the chosen model's range is checked; a broken range has no effort words
    if lo < 0 || hi < lo || hi as usize > words.len() {
        return None;
    }
    match pick_effort_in(effort, words, lo as usize, hi as usize) {
        Some(e) if !e.is_empty() => Some(e),
        _ => None,
    }
}

pub fn fill_slot_index(tier: i64, _effort: i64, other: bool, ex_engine: i64, ex_pattern: &str, mode: i64, avoid: i64,
                       engines: &Vec<i64>, models: &Vec<String>, modes: &Vec<i64>, _words: &Vec<String>, _ends: &Vec<i64>) -> i64 {
    fill_slot(tier, other, ex_engine, ex_pattern, mode, avoid, engines, models, modes)
}

pub fn fill_slot_effort(tier: i64, effort: i64, other: bool, ex_engine: i64, ex_pattern: &str, mode: i64, avoid: i64,
                        engines: &Vec<i64>, models: &Vec<String>, modes: &Vec<i64>, words: &Vec<String>, ends: &Vec<i64>) -> Option<String> {
    let chosen = fill_slot(tier, other, ex_engine, ex_pattern, mode, avoid, engines, models, modes);
    slot_effort(chosen, effort, words, ends)
}

// ---------------------------------------------------------------- PRESETS
// PRESETS[id].roles[role].use
fn preset_use(id: i64, role: i64) -> i64 {
    let uses: [i64; 36] = [
        0, 1, 0, 0, 1, 0, 2, 2, 2,
        0, 1, 0, 0, 0, 0, 2, 2, 2,
        0, 1, 0, 0, 0, 0, 0, 2, 2,
        0, 1, 0, 0, 0, 0, 0, 2, 2];
    uses[(id * 9 + role) as usize]
}

// PRESETS[id].roles[role].first (k 0) / second (k 1); code -1 absent, else tier * 8 + (effort + 1) * 2 + otherEngine
fn preset_slot(id: i64, role: i64, k: i64) -> Slot {
    let codes: [i64; 72] = [
        2, 3, -1, -1, 12, -1, 2, -1, -1, -1, 2, -1, -1, -1, -1, -1, -1, -1,
        2, 13, -1, -1, 12, -1, 12, -1, 22, -1, 2, -1, -1, -1, -1, -1, -1, -1,
        12, -1, -1, -1, 22, -1, 14, -1, 22, 23, 2, -1, 22, 23, -1, -1, -1, -1,
        0, -1, -1, -1, 12, -1, 12, -1, 22, -1, 2, -1, 22, -1, -1, -1, -1, -1];
    let c = codes[((id * 9 + role) * 2 + k) as usize];
    if c < 0 {
        return Slot { present: false, tier: 0, effort: -1, other: false };
    }
    Slot { present: true, tier: c / 8, effort: (c / 2) % 4 - 1, other: c % 2 == 1 }
}

// PRESETS[id].rules: frequency, reviewRounds, allowWrite, mainApplies
pub fn preset_rules(id: i64) -> Vec<i64> {
    let rules: [i64; 16] = [2, 0, 1, 0, 1, 1, 1, 0, 1, 2, 1, 0, 1, 2, 1, 0];
    let mut out: Vec<i64> = Vec::with_capacity(4);
    let mut k: i64 = 0;
    while k < 4 {
        out.push(rules[(id * 4 + k) as usize]);
        k += 1;
    }
    out
}

// PRESETS[id].rules.notes (DEV_RULES_MARKER for lair-dev)
pub fn preset_notes(id: i64) -> String {
    if id == 3 { String::from("dev-rules") } else { String::new() }
}

// ---------------------------------------------------------------- fillPreset (roles part)
fn fill_preset(id: i64, engines: &Vec<i64>, models: &Vec<String>, modes: &Vec<i64>, words: &Vec<String>, ends: &Vec<i64>) -> Vec<RoleFill> {
    let mut roles: Vec<RoleFill> = Vec::with_capacity(ROLES as usize);
    let mut role: i64 = 0;
    while role < ROLES {
        let use_code = preset_use(id, role);
        let mode = role_default_mode(role);
        let s1 = preset_slot(id, role, 0);
        let s2 = preset_slot(id, role, 1);
        let mut first: i64 = -1;
        if s1.present {
            first = fill_slot(s1.tier, s1.other, -1, "", mode, -1, engines, models, modes);
        }
        let mut avoid: i64 = -1;
        if first >= 0 {
            avoid = engines[first as usize];
        }
        let mut second: i64 = -1;
        if s2.present {
            second = fill_slot(s2.tier, s2.other, -1, "", mode, avoid, engines, models, modes);
        }
        let mut n: i64 = 0;
        if first >= 0 {
            n += 1;
        }
        if second >= 0 {
            n += 1;
        }
        if use_code != DELEGATE {
            n = 0;
        }
        let e1 = slot_effort(second, s2.effort, words, ends);
        if first < 0 {
            roles.push(RoleFill { use_code, n, i0: second, e0: e1, i1: -1, e1: None });
        } else {
            let e0 = slot_effort(first, s1.effort, words, ends);
            roles.push(RoleFill { use_code, n, i0: first, e0, i1: second, e1 });
        }
        role += 1;
    }
    roles
}

// per role: use, target count (0: targets null), first target index, second target index (-1 past the count)
pub fn fill_preset_roles(id: i64, engines: &Vec<i64>, models: &Vec<String>, modes: &Vec<i64>, words: &Vec<String>, ends: &Vec<i64>) -> Vec<i64> {
    let roles = fill_preset(id, engines, models, modes, words, ends);
    let mut out: Vec<i64> = Vec::with_capacity(36);
    let mut role: usize = 0;
    while role < roles.len() {
        let r = &roles[role];
        out.push(r.use_code);
        out.push(r.n);
        out.push(if r.n >= 1 { r.i0 } else { -1 });
        out.push(if r.n >= 2 { r.i1 } else { -1 });
        role += 1;
    }
    out
}

// the effort of target k of a role (None: no effort key, or no such target)
pub fn fill_preset_effort(id: i64, role: i64, k: i64, engines: &Vec<i64>, models: &Vec<String>, modes: &Vec<i64>,
                          words: &Vec<String>, ends: &Vec<i64>) -> Option<String> {
    let roles = fill_preset(id, engines, models, modes, words, ends);
    let r = &roles[role as usize];
    if k >= r.n {
        return None;
    }
    let e = if k == 0 { &r.e0 } else { &r.e1 };
    e.as_deref().map(own)
}
