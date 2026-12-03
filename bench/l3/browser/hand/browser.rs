// LMAP-L hand Rust (written first): the browser rules of desktop/browser/read-diff.ts (`baselineProblem`,
// `mostlyChanged`), desktop/browser/takeover.ts (`takeoverBlocks`), desktop/browser/totp.ts (`secondsLeft`) and
// desktop/svg-raster.ts (`rasterSide`), Lair 657ef63e. No Electron, no IO. root.pruv has the same structure
// (README.md has the structure table); `raster_side` has no Pruv port (LG-20 gap row).
#![allow(dead_code)]

// ---------------------------------------------------------------- byte helpers
fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut k = 0;
    while k < a.len() {
        if a[k] != b[k] {
            return false;
        }
        k += 1;
    }
    true
}

// ---------------------------------------------------------------- desktop/browser/read-diff.ts
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DiffFallback { NoBase, Session, Doc, Restore, Share, Half, Limit }

/// `DiffMeta`: the fields a baseline and a new read must share.
pub struct DiffMeta { pub session_id: String, pub doc: i64, pub restore_gen: i64, pub share_gen: i64 }

/// `Baseline | 'over' | null`. Only the `DiffMeta` part of a baseline is read here.
pub enum BaseIn { Missing, Over, Has(DiffMeta) }

/// `baselineProblem(base, meta)`: why the baseline cannot be used, `None` when it can. Order: none, limit, session,
/// doc, restore, share.
pub fn baseline_problem(base: &BaseIn, meta: &DiffMeta) -> Option<DiffFallback> {
    match base {
        BaseIn::Missing => Some(DiffFallback::NoBase),
        BaseIn::Over => Some(DiffFallback::Limit),
        BaseIn::Has(b) => {
            if !same(&b.session_id, &meta.session_id) {
                return Some(DiffFallback::Session);
            }
            if b.doc != meta.doc {
                return Some(DiffFallback::Doc);
            }
            if b.restore_gen != meta.restore_gen {
                return Some(DiffFallback::Restore);
            }
            if b.share_gen != meta.share_gen {
                return Some(DiffFallback::Share);
            }
            None
        }
    }
}

/// `mostlyChanged(plan, baseLines, nextLines)`: only `plan.added.length` and `plan.removed.length` are read.
pub fn mostly_changed(added: i64, removed: i64, base_lines: i64, next_lines: i64) -> bool {
    let mut changed = removed;
    if added > removed {
        changed = added;
    }
    let mut lines = next_lines;
    if base_lines > next_lines {
        lines = base_lines;
    }
    changed * 2 > lines
}

// ---------------------------------------------------------------- desktop/browser/takeover.ts
/// `takeoverBlocks(op)`: every op outside the local table `OPEN_OPS` is blocked while a person holds the tab.
pub fn takeover_blocks(op: &str) -> bool {
    !(same(op, "list") || same(op, "open") || same(op, "downloads") || same(op, "handoff-start") || same(op, "handoff-end"))
}

// ---------------------------------------------------------------- desktop/browser/totp.ts
/// `secondsLeft(config, nowMs)`: only `config.period` (15..120) is read; `now_ms >= 0` whole ms, so `/` is floor.
pub fn seconds_left(period: i64, now_ms: i64) -> i64 {
    let seconds = now_ms / 1000;
    period - seconds % period
}

// ---------------------------------------------------------------- desktop/svg-raster.ts (no Pruv port: LG-20)
/// `rasterSide(value)`: at least 2, the nearest even number. `value` is finite (a box side times a scale).
/// `f64::round` takes halves away from zero where JS `Math.round` takes them up; the two differ only below zero, where
/// the result is 2 either way.
pub fn raster_side(value: f64) -> f64 {
    let even = (value / 2.0).round() * 2.0;
    if even > 2.0 { even } else { 2.0 }
}

// ---------------------------------------------------------------- harness drivers
/// `kind` 0 null, 1 'over', 2 a baseline; returns -1 for no problem, else the `DiffFallback` index.
pub fn problem_test(kind: i64, b_session: &str, b_doc: i64, b_restore: i64, b_share: i64,
                    m_session: &str, m_doc: i64, m_restore: i64, m_share: i64) -> i64 {
    let mut base = BaseIn::Missing;
    if kind == 1 {
        base = BaseIn::Over;
    } else if kind >= 2 {
        base = BaseIn::Has(DiffMeta { session_id: b_session.to_string(), doc: b_doc, restore_gen: b_restore, share_gen: b_share });
    }
    let meta = DiffMeta { session_id: m_session.to_string(), doc: m_doc, restore_gen: m_restore, share_gen: m_share };
    match baseline_problem(&base, &meta) {
        Some(f) => match f {
            DiffFallback::NoBase => 0,
            DiffFallback::Session => 1,
            DiffFallback::Doc => 2,
            DiffFallback::Restore => 3,
            DiffFallback::Share => 4,
            DiffFallback::Half => 5,
            DiffFallback::Limit => 6,
        },
        None => -1,
    }
}
