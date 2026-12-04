// LMAP-BZ hand Rust: Lair 653ace14 src/backend/skill-catalog.ts `isOfficialSkillSource` (l31-39) and the name pick of
// `catalogTranslation` (l22-23), written first. The path is UTF-8 and walked as bytes: every needle is ASCII and the
// `\` -> `/` replace is per byte, so the byte walk finds what the UTF-16 test finds. The replace is read through `key`
// instead of building a new text. Engine and kind are codes; the host maps every other string to the "other" code.
// The fns are in the same order as root.pruv.
#![allow(dead_code)]

const CLAUDE: i64 = 0;
const CODEX: i64 = 1;
const GROK: i64 = 2;
const AGY: i64 = 3;
const PLUGIN: i64 = 0;
const SYSTEM: i64 = 1;

// ---------------------------------------------------------------- codes (the host's string -> code map)
pub fn engine_claude() -> i64 {
    return CLAUDE;
}

pub fn engine_codex() -> i64 {
    return CODEX;
}

pub fn engine_grok() -> i64 {
    return GROK;
}

pub fn engine_agy() -> i64 {
    return AGY;
}

pub fn engine_other() -> i64 {
    return 4;
}

pub fn kind_plugin() -> i64 {
    return PLUGIN;
}

pub fn kind_system() -> i64 {
    return SYSTEM;
}

pub fn kind_other() -> i64 {
    return 2;
}

// ---------------------------------------------------------------- isOfficialSkillSource (l31-39)
// the byte of `path.replace(/\\/g, '/')`
fn key(b: u8) -> u8 {
    if b == 92 {
        return 47;
    }
    return b;
}

// p[at..] starts with w, p seen through `key` (w has no `\`); p is t[..hi]
fn word_at(t: &[u8], hi: usize, at: usize, w: &[u8]) -> bool {
    if at + w.len() > hi {
        return false;
    }
    let mut q: usize = 0;
    while q < w.len() {
        if key(t[at + q]) != w[q] {
            return false;
        }
        q = q + 1;
    }
    return true;
}

// `p.includes(w)` / `/w/.test(p)`
fn has(t: &[u8], hi: usize, w: &[u8]) -> bool {
    let mut at: usize = 0;
    while at + w.len() <= hi {
        if word_at(t, hi, at, w) {
            return true;
        }
        at = at + 1;
    }
    return false;
}

// `/\/plugins\/(cache|marketplaces)\/claude-plugins-official\//.test(p)` in one pass
fn official_plugin(t: &[u8], hi: usize) -> bool {
    let mut at: usize = 0;
    while at + 9 <= hi {
        if word_at(t, hi, at, b"/plugins/")
            && (word_at(t, hi, at + 9, b"cache/claude-plugins-official/")
                || word_at(t, hi, at + 9, b"marketplaces/claude-plugins-official/"))
        {
            return true;
        }
        at = at + 1;
    }
    return false;
}

// `path` counts only when `has_path` (`path ?? ''`)
pub fn is_official_skill_source(engine: i64, kind: i64, has_path: bool, path: &str) -> bool {
    let t = path.as_bytes();
    let mut hi: usize = 0;
    if has_path {
        hi = t.len();
    }
    if engine == CLAUDE {
        return kind == PLUGIN && official_plugin(t, hi);
    }
    if engine == CODEX {
        return kind == SYSTEM || has(t, hi, b"/skills/.system/");
    }
    if engine == GROK {
        return has(t, hi, b"/bundled/skills/") && (has(t, hi, b"/.grok/") || has(t, hi, b"/engine-homes/grok/"));
    }
    if engine == AGY {
        return has(t, hi, b"/.gemini/antigravity-cli/builtin/skills/");
    }
    return false;
}

// ---------------------------------------------------------------- catalogTranslation's pick (l22-23)
// `names.includes(name)`
fn listed(names: &[String], name: &str) -> bool {
    let mut i: usize = 0;
    while i < names.len() {
        if names[i] == name {
            return true;
        }
        i = i + 1;
    }
    return false;
}

// `list.find(item => names.includes(item.name)) ?? list[0]` as an index into the entry names; -1 for an empty list
// (`if (!list?.length) return undefined`)
pub fn pick_catalog_entry(names: &[String], entry_names: &[String]) -> i64 {
    if entry_names.len() == 0 {
        return -1;
    }
    let mut k: usize = 0;
    while k < entry_names.len() {
        if listed(names, &entry_names[k]) {
            return k as i64;
        }
        k = k + 1;
    }
    return 0;
}
