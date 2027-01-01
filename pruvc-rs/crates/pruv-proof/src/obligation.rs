//! verify.py `prove`/`cex`/`fmt_val` (lines 254-338) and the obligation trace.
//!
//! This ports the flow of `prove` as is:
//! 1. If the `seen` key `(line, col, code[, key_extra])` is present, finish without a query (the adapter trace leaves a `skipped` entry).
//! 2. `run(false)`: in a new Solver (rlimit symbolic::RLIMIT, wall-clock safety net symbolic::TIMEOUT_MS), assert pc → guard → `Not(ob)` in that order and check.
//! 3. If unsat, done (not added to `seen`).
//! 4. Otherwise, if `lemmas` is non-empty: if the first attempt was sat, extract the counterexample (relaxed), then `run(true)`
//!    (pc → guard → lemmas → `Not(ob)`). If unsat, done (not added to seen).
//! 5. Otherwise, add the key to `seen` and build the error: if sat (or relaxed is present), `cannot prove` + counterexample,
//!    else classify the solver stop.
//!
//! Each attempt's SMT-LIB is `(set-option :timeout T)\n` + (if rlimit is set, `(set-option :rlimit R)\n`) +
//! (if seed is set, `(set-option :random_seed S)\n`) + `Solver::to_smt2()`, extracted **before check** (T defaults to symbolic::TIMEOUT_MS; the head also carries `(set-option :rlimit R)`).
//!
//! trace v2 (adapter format): an obligation records `phase` ("verification"|"inference"), `round`, `cand` (null if absent), and (only when skipped) `skipped`;
//! an attempt records `status` (proved|not_proved|timeout|resource_unknown), `timeout_ms`, `rlimit`, `seed`, and `reason_unknown` (only when Unknown).
//! The prototype format (`trace_json`) is unchanged. Configuration lives in `FnVerifier.qcfg` (`QueryConfig`).

use pruv_core::diagnostic::PruvError;
use pruv_core::intwidth;
use pruv_core::pyjson::Json;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::symbolic::{in_int_range, Env, FnVerifier, Pos, State, Val};
use crate::sys::{memory_exhausted, resource_exhausted, wall_timeout, Ast, Sat, Solver, ZModel};

/// The `run_attempt` stage of the abstract attempt over registered FP terms and its rlimit.
const FP_ABSTRACT: u8 = 9;
const FP_ABSTRACT_RLIMIT: u32 = 4_000_000;
/// Limit the extra work before a content proof falls back to the exact query.
pub(crate) const WITHOUT_COPIES: u8 = 10;
/// A speculative stage-0 question whose failure never supplies the final diagnostic.
const SPECULATIVE: u8 = 3;
pub(crate) const WITHOUT_COPIES_RLIMIT: u32 = 1_000_000;
/// One conjunct of one case of the witness step (`witness_proves`).
pub(crate) const WITNESS: u8 = 12;
const WITNESS_RLIMIT: u32 = 20_000_000;
/// The attempt that reads each `f64(i)` conversion as an uninterpreted function (`cast_abstract_proves`).
const CAST_ABSTRACT: u8 = 11;

/// With `PRUV_SMT_DUMP=DIR` set, the queries the solver checks (cache hits are not checked) are written as
/// standalone SMT-LIB files for a second solver to re-check (tests/cvc5_check.py). `PRUV_SMT_DUMP_SAMPLE=K` (default 1)
/// keeps one obligation in K, chosen by the SHA-256 of the obligation's text and the attempt stage, so the choice does
/// not depend on scheduling and the full query is rendered only for the kept ones.
fn smt_dump_dir() -> Option<(&'static std::path::Path, u64)> {
    static DIR: std::sync::OnceLock<Option<(std::path::PathBuf, u64)>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::var_os("PRUV_SMT_DUMP").filter(|v| !v.is_empty())?;
        let k = std::env::var("PRUV_SMT_DUMP_SAMPLE")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|&k| k > 0)
            .unwrap_or(1);
        Some((std::path::PathBuf::from(dir), k))
    })
    .as_ref()
    .map(|(d, k)| (d.as_path(), *k))
}

/// Whether the attempt on `ob` at `stage` is one of the `PRUV_SMT_DUMP_SAMPLE` obligations kept.
fn dump_kept(ob: &Ast, stage: u8, k: u64) -> bool {
    use sha2::{Digest, Sha256};
    if k == 1 {
        return true;
    }
    let d = Sha256::digest(format!("{stage}\n{}", ob.sexpr()).as_bytes());
    u64::from_le_bytes(d[..8].try_into().expect("8 bytes")) % k == 0
}

/// `DIR/<first 32 hex digits of the SHA-256 of the solver text>.<verdict>.smt2`: `; pruv-verdict: V` and (unknown only)
/// `; pruv-reason: R` comment lines, the set-option head, the solver text (declarations and assertions) and
/// `(check-sat)`. The name leaves out the head, so the same query checked with another seed or in another run keeps its
/// name and a verdict that differs gets a second file. An existing file is left as it is (create_new), so concurrent
/// workers and processes writing the same query do not interleave.
fn dump_query(dir: &std::path::Path, head: &str, body: &str, result: Sat, reason: Option<&str>) {
    use sha2::{Digest, Sha256};
    use std::io::Write;
    let digest = crate::proof_cache::hex(&Sha256::digest(body.as_bytes()));
    let path = dir.join(format!("{}.{}.smt2", &digest[..32], result.as_str()));
    let Ok(mut f) = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    else {
        return;
    };
    let mut text = format!("; pruv-verdict: {}\n", result.as_str());
    if let Some(r) = reason {
        text.push_str(&format!("; pruv-reason: {}\n", r.replace('\n', " ")));
    }
    text.push_str(head);
    text.push_str(body);
    text.push_str("(check-sat)\n");
    let _ = f.write_all(text.as_bytes());
}

/// Codes that say the solver stopped without an answer (`unknown_diagnostic`, and invariant inference's time limit).
pub const GAVE_UP_CODES: [&str; 4] = [
    "inference_timeout",
    "verify_resource_limit",
    "verify_timeout",
    "verify_unknown",
];

/// The counterexample key of a failure whose full query ended `unknown`: the model is of a weaker query.
pub const GAVE_UP_NOTE: &str = "_note";

fn unknown_diagnostic(reason: &str) -> (&'static str, &str) {
    if wall_timeout(reason) {
        ("verify_timeout", "wall-clock safety timeout")
    } else if memory_exhausted(reason) {
        ("verify_resource_limit", reason)
    } else if resource_exhausted(reason) {
        ("verify_resource_limit", "solver resource limit exhausted")
    } else {
        ("verify_unknown", reason)
    }
}

/// Verdict and stop reason for the trace.
pub fn query_status(result: Sat, reason: Option<&str>) -> &'static str {
    match result {
        Sat::Unsat => "proved",
        Sat::Sat => "not_proved",
        Sat::Unknown => match reason {
            Some(why) if wall_timeout(why) => "timeout",
            _ => "resource_unknown",
        },
    }
}

#[derive(Clone, Debug)]
pub struct Attempt {
    pub lemmas: bool,
    pub smt2: String,
    pub result: Sat,
    /// `query_status(result, reason_unknown)`
    pub status: String,
    pub timeout_ms: u32,
    pub rlimit: Option<u32>,
    pub seed: Option<u32>,
    /// `Some(sol.reason_unknown())` only when Unknown.
    pub reason_unknown: Option<String>,
    /// G4b-3: answered from the proof cache (no solver call).
    pub cached: bool,
}

#[derive(Clone, Debug)]
pub struct Obligation {
    /// Prototype format: from 1 across the whole sample. Adapter format: from 0 (`len(rec.obligations)`).
    pub seq: u32,
    pub fn_name: String,
    pub line: u32,
    pub col: u32,
    pub code: String,
    pub attempts: Vec<Attempt>,
    /// In the adapter format, an obligation that passed without a query because `key in fv.seen`.
    pub skipped: bool,
    /// "verification" | "inference"
    pub phase: String,
    pub round: Option<u32>,
    pub cand: Option<String>,
    /// G4: the file of the obligation's node (explicit visibility mode only; None keeps the legacy key set).
    pub file: Option<String>,
}

/// Function-local state, independent of other workers' cache statistics.
#[derive(Debug, Default, PartialEq)]
pub(crate) enum QueryMode {
    #[default]
    Lookup,
    Hit,
    Replay,
}

#[derive(Debug)]
pub struct Trace {
    pub reruns: u64,
    pub(crate) wall_clock: bool,
    pub(crate) memory_limit: bool,
    pub(crate) resource_limit: bool,
    pub(crate) query_mode: QueryMode,
    pub obligations: Vec<Obligation>,
    /// true: adapter `pruv-trace-v1` rules (seq from 0, skipped entries recorded, entry created on entry).
    pub adapter: bool,
    /// false: record nothing (SMT text is not produced either).
    pub record: bool,
    /// G4b-3: proof cache (set by `verify_program_opts` from `VerifyOptions`).
    pub(crate) cache: Option<crate::proof_cache::QueryView>,
}

impl Default for Trace {
    /// Prototype format (from 1, skipped is not recorded).
    fn default() -> Self {
        Trace {
            obligations: Vec::new(),
            adapter: false,
            record: true,
            reruns: 0,
            wall_clock: false,
            memory_limit: false,
            resource_limit: false,
            query_mode: QueryMode::Lookup,
            cache: None,
        }
    }
}

impl Trace {
    pub(crate) fn note_limit(&mut self, reason: Option<&str>) {
        if let Some(why) = reason {
            self.wall_clock |= wall_timeout(why);
            self.memory_limit |= memory_exhausted(why);
            self.resource_limit |= resource_exhausted(why);
        }
    }

    /// The same recording as `diff_py_adapter.trace_result`.
    pub fn adapter() -> Trace {
        Trace {
            adapter: true,
            ..Trace::default()
        }
    }
    /// No recording (when no trace is given to verify_program).
    pub fn off() -> Trace {
        Trace {
            record: false,
            ..Trace::adapter()
        }
    }

    /// `prove` entry: creates the entry and returns its position (None if not recording).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn begin(
        &mut self,
        fname: &str,
        node: Pos,
        code: &str,
        skipped: bool,
        phase: &str,
        round: Option<u32>,
        cand: Option<String>,
        file: Option<String>,
    ) -> Option<usize> {
        if !self.record || (skipped && !self.adapter) {
            return None;
        }
        let base = if self.adapter { 0 } else { 1 };
        let seq = self.obligations.len() as u32 + base;
        self.obligations.push(Obligation {
            seq,
            fn_name: fname.to_string(),
            line: crate::symbolic::pos_line(node),
            col: node.1,
            code: code.to_string(),
            attempts: Vec::new(),
            skipped,
            phase: phase.to_string(),
            round,
            cand,
            file,
        });
        Some(self.obligations.len() - 1)
    }

    pub(crate) fn attempt(&mut self, idx: Option<usize>, a: Attempt) {
        if let Some(i) = idx {
            if let Some(o) = self.obligations.get_mut(i) {
                o.attempts.push(a);
            }
        }
    }
}

/// The `FIX` table of verify.py (line 172).
fn fix_for(code: &str) -> &'static str {
    match code {
        "index_oob" => "add a requires/invariant/if that bounds the index, e.g. `invariant 0 <= i && i <= len(a)`",
        "cast_range" => "bound the value before casting with requires, a branch condition or a loop invariant",
        "overflow" => "bound the operands with requires (element ranges, len(a) <= N) and loop invariants on accumulators",
        "div" => "prove the divisor is nonzero and signed MIN / -1 is excluded (add an if or requires)",
        "shift_range" => "prove 0 <= shift count < 64 (add an if or requires)",
        "alloc_negative" => "prove 0 <= length <= 2^40",
        "call_requires" => "make the callee's requires hold before the call",
        "ensures" => "fix the code, or strengthen loop invariants so the postcondition follows",
        "assert" => "strengthen invariants or fix the code",
        "refinement_init" => "make the initial value satisfy the declared range/length, or widen the refinement; it is a proof obligation, not a run-time check",
        "refinement_assign" => "make the stored value satisfy the declared range, or widen the refinement; a loop that updates it needs invariants that imply the range",
        "invariant_entry" => "the invariant must hold before the first iteration; check initial values",
        "invariant_preserved" => "the invariant must hold again after one body iteration; add facts it depends on as more invariants",
        "decreases_nonneg" => "the decreases expression must be >= 0 whenever the loop condition holds; add an invariant",
        "decreases_decrease" => "the decreases expression must strictly decrease each iteration",
        "recursive_nonneg" => "the decreases measure must be >= 0 at function entry and at every recursive call; add a requires, or guard the call with an if/match",
        "recursive_decrease" => "the callee's measure must be strictly smaller than the caller's entry measure: recurse on a smaller argument (a child of a match binder, an index one closer to the end), or fix the measure",
        "opaque_total" => "an opaque body must be defined for every argument: guard each partial operation inside the body (for example i < len(a) && a[i] > 0)",
        "variant_domain" => "guard the lookup so it is only reached for that variant, e.g. `is_variant(e, E::V) && variant_field(e, E::V, f) > 0` or `!is_variant(e, E::V) || ...`",
        "contract_domain" => "guard the partial operation earlier in the same contract or in an earlier clause: index range, divisor != 0, is_some/is_ok before some_val/ok_val/err_val, lo < hi before max/min, u64 bit-operation operands in 0..2^64 and shift counts in 0..64 with no lost bit for <<",
        "elem_range" => "bound the value to the indicated range with requires, an if, or a loop invariant",
        "utf8_invalid" => "guard str_from_utf8(b) with utf8_valid(b) in a requires clause or an if",
        "string_slice_range" => "keep 0 <= lo <= hi <= len(s) for substr(s, lo, hi): bound lo and hi with requires, an if, or a loop invariant (a counterexample str may not be valid UTF-8)",
        "utf8_boundary" => "cut a str only at character boundaries: require or check is_char_boundary(s, lo) and is_char_boundary(s, hi) (a counterexample str may not be valid UTF-8)",
        _ => "",
    }
}

/// The form z3py prints for a model value via `str(v)` (numeric literal, True/False, prefix application `f(a, b)`).
fn py_str(v: &Ast) -> String {
    if let Some(n) = v.numeral_string() {
        return n;
    }
    if v.sort().is_bool() {
        if v.is_true() {
            return "True".to_string();
        }
        if v.is_false() {
            return "False".to_string();
        }
    }
    match v.decl_name() {
        Some(name) => {
            let kids = v.children();
            if kids.is_empty() {
                name
            } else {
                format!(
                    "{}({})",
                    name,
                    kids.iter().map(py_str).collect::<Vec<_>>().join(", ")
                )
            }
        }
        None => v.sexpr(),
    }
}

/// `min(max(n, 0), 8)` (n is a decimal string of arbitrary length).
fn clamp8(n: &str) -> usize {
    if n.starts_with('-') {
        return 0;
    }
    match n.parse::<u64>() {
        Ok(v) => v.min(8) as usize,
        Err(_) => 8,
    }
}

/// One byte of a `str` field element in a counterexample (verify.py `_fmt_buf`): `chr(b)` for a printable ASCII byte other than
/// `"` and `\`, else `\x%02x` of `b & 255` (Python's unbounded two's complement for a negative or huge element). `s` is the
/// decimal text of the element.
fn byte_text(s: &str) -> String {
    if let Ok(b) = s.parse::<i64>() {
        if (32..127).contains(&b) {
            let c = b as u8 as char;
            if c != '"' && c != '\\' {
                return c.to_string();
            }
        }
    }
    let (neg, digits) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let mut r: u32 = 0;
    for ch in digits.chars() {
        if let Some(d) = ch.to_digit(10) {
            r = (r * 10 + d) % 256;
        }
    }
    let low = if neg { (256 - r) % 256 } else { r };
    format!("\\x{:02x}", low)
}

/// `dict(relaxed, _note=...)`: if present, replace only the value, keeping its position; otherwise append at the end.
fn set_key(kv: &mut Vec<(String, Json)>, key: &str, v: Json) {
    if let Some(e) = kv.iter_mut().find(|(k, _)| k == key) {
        e.1 = v;
    } else {
        kv.push((key.to_string(), v));
    }
}

impl<'a> FnVerifier<'a> {
    // Universals about ordering and membership can share arrays but need
    // very different instantiations. Only UNSAT from a weaker query transfers.
    fn prove_mixed(&mut self, pc: &[Ast], g: &[Ast], ob: &Ast, idx: Option<usize>) -> bool {
        let Some(latest) = pc.iter().rev().find(|p| self.witnessed.contains(&p.id())) else {
            return false;
        };
        if !pc
            .iter()
            .any(|p| p.is_quantifier() && !self.witnessed.contains(&p.id()))
        {
            return false;
        }
        // A repeated assertion can have a fresh binder name. Ask the
        // solver about the complete formulas, never just their bodies.
        if ob.is_quantifier() {
            if let Some(p) = pc.iter().rev().find(|p| p.same_quantifier_body(ob)) {
                if self
                    .run_attempt(std::slice::from_ref(p), &[], ob, WITHOUT_COPIES, idx)
                    .1
                    == Sat::Unsat
                {
                    return true;
                }
            }
        }
        let witness = self.witnessed.contains(&ob.id());
        let instances =
            if !witness && ob.is_quantifier() && ob.applies_any(&HashSet::from(["store"]), 3) {
                ob.range_instances(pc.iter().rev(), true)
            } else {
                None
            };
        if witness || instances.is_some() {
            // Keep scalar bounds and the innermost membership invariant.
            // For an array update, use a same-range premise at the fresh
            // arbitrary index of the universal goal instead.
            let ops = HashSet::from(["select", "mod", "div"]);
            let mut local: Vec<_> = pc
                .iter()
                .filter(|p| {
                    (witness && p.same(latest)) || (!p.is_quantifier() && !p.applies_any(&ops, 2))
                })
                .cloned()
                .collect();
            let goal = if let Some((premises, goal)) = instances {
                local.extend(premises);
                goal
            } else {
                ob.clone()
            };
            if self.run_attempt(&local, g, &goal, WITHOUT_COPIES, idx).1 == Sat::Unsat {
                return true;
            }
        }
        let keep = |p: &&Ast| !p.is_quantifier() || self.witnessed.contains(&p.id()) == witness;
        let reduced: Vec<_> = pc.iter().filter(keep).cloned().collect();
        let guards: Vec<_> = g.iter().filter(keep).cloned().collect();
        if !witness && ob.is_quantifier() {
            // Several runs may jointly cover the goal. Keep scalar boundary
            // facts (including modular equalities) and let Z3 check coverage.
            if let Some((mut local, goal)) = ob.range_instances(reduced.iter(), false) {
                local.extend(reduced.iter().filter(|p| !p.is_quantifier()).cloned());
                if self
                    .run_attempt(&local, &guards, &goal, WITHOUT_COPIES, idx)
                    .1
                    == Sat::Unsat
                {
                    return true;
                }
            }
        }
        self.run_attempt(&reduced, &guards, ob, WITHOUT_COPIES, idx)
            .1
            == Sat::Unsat
    }

    /// Prototype path: the error wording (`what`) is left empty.
    pub fn prove(
        &mut self,
        st: &State,
        g: &[Ast],
        ob: &Ast,
        node: Pos,
        code: &str,
        key_extra: Option<&str>,
    ) {
        self.prove_core(st, g, ob, node, code, "", key_extra);
    }

    /// verify.py `prove(st, g, ob, node, code, what, key_extra)` (line 254). The state is taken as (env, pc).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prove_core(
        &mut self,
        st: &State,
        g: &[Ast],
        ob: &Ast,
        node: Pos,
        code: &str,
        what: &str,
        key_extra: Option<&str>,
    ) {
        self.prove_core_cand(st, g, ob, node, code, what, key_extra, None);
    }

    /// `prove_core` + `cand` for recording.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prove_core_cand(
        &mut self,
        st: &State,
        g: &[Ast],
        ob: &Ast,
        node: Pos,
        code: &str,
        what: &str,
        key_extra: Option<&str>,
        cand: Option<&str>,
    ) {
        // During search, only obligations of candidates that have not yet failed are examined (once the abort flag is set, nothing is examined).
        let probing = self.probe.is_some();
        if let Some(p) = &self.probe {
            if p.abort.is_some()
                || cand.is_none()
                || cand.map_or(false, |c| p.failed.contains_key(c))
            {
                return;
            }
            // A loop frame clause is never searched (no trace entry, no query); it is only assumed
            if cand.map_or(false, |c| c.starts_with('F')) {
                return;
            }
        }
        // The key uses the plain per-file line (Python's key has no file).
        let key = (
            crate::symbolic::pos_line(node),
            node.1,
            code.to_string(),
            key_extra.map(|s| s.to_string()),
        );
        let skipped = if probing {
            false
        } else {
            self.seen.contains(&key)
        };
        let idx = self.trace.begin(
            &self.fname,
            node,
            code,
            skipped,
            &self.qcfg.phase,
            self.qcfg.round,
            cand.map(|s| s.to_string()),
            self.file_of(node),
        );
        if skipped {
            return;
        }
        let _progress =
            crate::progress::condition(crate::symbolic::pos_line(node), node.1, code, || {
                self.file_of(node)
            });
        if probing {
            self.probe_attempts(&st.pc, g, ob, code, cand.unwrap_or(""), idx);
            return;
        }
        if self.witness_proves(&st.pc, g, ob, idx) {
            return;
        }
        if self.cast_abstract_proves(&st.pc, g, ob, idx) {
            return;
        }
        // the abstract attempt over the registered FP terms; only its unsat counts, anything
        // else runs the exact stages unchanged
        if !self.fp_terms.is_empty()
            && self.run_attempt(&st.pc, g, ob, FP_ABSTRACT, idx).1 == Sat::Unsat
        {
            return;
        }
        if !self.witnessed.is_empty() && self.prove_mixed(&st.pc, g, ob, idx) {
            return;
        }
        // Long builders accumulate two quantified byte-copy facts per append.
        // First try the length proof without these expensive assumptions. Only
        // UNSAT transfers to the full query; keep the normal stages for models,
        // content proofs and resource exhaustion.
        if self.copy_facts.len() >= 8 && matches!(code, "call_requires" | "ensures") {
            let reduced: Vec<_> = st
                .pc
                .iter()
                .filter(|p| !self.copy_facts.contains(&p.id()))
                .cloned()
                .collect();
            if st.pc.len() - reduced.len() >= 8
                && self.run_attempt(&reduced, g, ob, WITHOUT_COPIES, idx).1 == Sat::Unsat
            {
                return;
            }
        }
        // Quantified UTF-8 windows can trigger each other even on an
        // unrelated index proof. Only UNSAT transfers to the full query.
        let aggregate = self.agg_goal(ob, code, st);
        if !aggregate && !self.utf8_reads.is_empty() {
            let reduced: Vec<_> = st
                .pc
                .iter()
                .filter(|p| !self.utf8_reads.contains(&p.id()))
                .cloned()
                .collect();
            if reduced.len() < st.pc.len()
                && self.run_attempt(&reduced, g, ob, WITHOUT_COPIES, idx).1 == Sat::Unsat
            {
                return;
            }
        }
        let mut relaxed: Option<Vec<(String, Json)>> = None;
        let (mut sol, mut r);
        if aggregate {
            // A goal that reads an aggregate starts with the lemmas (stage 1, then 2), so it does not spend
            // the stage-0 limit failing first. Stage 0 then runs last, only when the last lemma stage found no model:
            // its unsat is still a proof and its model is the relaxed counterexample, so the verdict, the error and
            // the reported reason (from the last lemma stage) are those of the 0, 1, 2 order. After a lemma stage
            // model stage 0 is not run: it asserts a subset, so it has that model too and is not unsat.
            (sol, r) = self.run_attempt(&st.pc, g, ob, 1, idx);
            if r == Sat::Unsat {
                return;
            }
            if !self.split_lemmas.is_empty() {
                (sol, r) = self.run_attempt(&st.pc, g, ob, 2, idx);
                if r == Sat::Unsat {
                    return;
                }
            }
            if r != Sat::Sat {
                let (s0, r0) = self.run_attempt(&st.pc, g, ob, SPECULATIVE, idx);
                if r0 == Sat::Unsat {
                    return;
                }
                if r0 == Sat::Sat {
                    relaxed = Some(self.cex(&s0.model(), &st.env));
                }
            }
        } else {
            // First without the aggregate lemmas: assumptions are few, so unsat here is a sound proof,
            // and it drops the quantified lemmas for the many obligations that do not need them
            (sol, r) = self.run_attempt(&st.pc, g, ob, 0, idx);
            if r == Sat::Unsat {
                return;
            }
            if !self.lemmas.is_empty() {
                if r == Sat::Sat {
                    relaxed = Some(self.cex(&sol.model(), &st.env));
                }
                (sol, r) = self.run_attempt(&st.pc, g, ob, 1, idx);
                if r == Sat::Unsat {
                    return;
                }
                if !self.split_lemmas.is_empty() {
                    // The count range split only when the other lemmas are not enough (verify.py)
                    (sol, r) = self.run_attempt(&st.pc, g, ob, 2, idx);
                    if r == Sat::Unsat {
                        return;
                    }
                }
            }
        }
        // R-8-3: the solver gave up and found no model: ask once more with each arithmetic `let`
        // term replaced by its named constant and the defining equations added (the same formula), so a quantifier
        // whose trigger is `a[6 * t + 3]` is instantiated at `t = v` for `let v = j + 1;` (the solver normalizes
        // `6 * (j + 1) + 3`, which no such trigger matches). Only its unsat counts; otherwise the first verdict stands.
        // Only the lets whose term occurs in the goal itself (the obligation or the goal facts) are named; a
        // let that reaches the goal only through a path fact (a loop havoc's invariant, a call summary, a branch) stays
        // expanded. Naming is an equivalence either way, so this only narrows which retries change the query.
        let named: Vec<&(Ast, Ast)> = if r == Sat::Unknown && relaxed.is_none() {
            st.lets
                .iter()
                .filter(|(t, _)| ob.has_subterm(t) || g.iter().any(|e| e.has_subterm(t)))
                .collect()
        } else {
            Vec::new()
        };
        if !named.is_empty() {
            let from: Vec<Ast> = named.iter().map(|(t, _)| t.clone()).collect();
            let to: Vec<Ast> = named.iter().map(|(_, c)| c.clone()).collect();
            let ob2 = ob.substitute(&from, &to);
            let g2: Vec<Ast> = g.iter().map(|e| e.substitute(&from, &to)).collect();
            let mut pc2: Vec<Ast> = st.pc.iter().map(|e| e.substitute(&from, &to)).collect();
            let changed = ob2.id() != ob.id()
                || g2.iter().zip(g).any(|(a, b)| a.id() != b.id())
                || pc2.iter().zip(&st.pc).any(|(a, b)| a.id() != b.id());
            if changed {
                pc2.extend(named.iter().map(|(t, c)| c.eq(t)));
                if self.run_attempt(&pc2, &g2, &ob2, SPECULATIVE, idx).1 == Sat::Unsat {
                    return;
                }
            }
        }
        // A failing loop frame clause obligation reports no error: remember the candidate (first failure wins; the
        // status is that of the last attempt for other goals, as the trace records it; for an aggregate goal it is that of
        // the last lemma stage, while the trace may end with the stage-0 attempt), and leave `seen` untouched.
        if let Some(c) = cand.filter(|c| c.starts_with('F')) {
            if !self.frame_failed.iter().any(|(id, _)| id == c) {
                let reason = if r == Sat::Unknown {
                    Some(sol.reason_unknown())
                } else {
                    None
                };
                let status = query_status(r, reason.as_deref()).to_string();
                self.frame_failed
                    .push((c.to_string(), (code.to_string(), status)));
            }
            return;
        }
        self.seen.insert(key);
        // R-6p-5c: the Euclidean division obligation has its own domain (divisor != 0, not i64::MIN / -1)
        let fix = if code == "div" && what.starts_with("divisor != 0") {
            "prove divisor != 0 and not (dividend == i64::MIN && divisor == -1) (add an if or requires)".to_string()
        } else {
            fix_for(code).to_string()
        };
        let (code2, msg, cex) = if r == Sat::Sat || relaxed.is_some() {
            let cex = if r == Sat::Sat {
                self.cex(&sol.model(), &st.env)
            } else {
                let mut m = relaxed.unwrap_or_default();
                let note = format!(
                    "counterexample ignores aggregate (sum/count/max/min) definitions; retry with them: {}",
                    sol.reason_unknown()
                );
                set_key(&mut m, GAVE_UP_NOTE, Json::Str(note));
                m
            };
            let mut cex = cex;
            let mut msg = format!("cannot prove {} in {}", what, self.fname);
            let hid = self.hidden(st);
            if !hid.is_empty() {
                // Name the opaque functions whose bodies the proof did not see
                for h in &hid {
                    msg.push_str(&format!(
                        " (opaque {h} is not revealed here; add reveal {h}; before this point if the proof needs its body)"
                    ));
                }
                set_key(
                    &mut cex,
                    "_opaque",
                    Json::Arr(hid.into_iter().map(Json::Str).collect()),
                );
            }
            (code.to_string(), msg, Some(Json::Obj(cex)))
        } else {
            let reason = sol.reason_unknown();
            let (kind, detail) = unknown_diagnostic(&reason);
            let mut msg = format!(
                "solver gave up proving {} in {} ({detail})",
                what, self.fname
            );
            if self.fp_var_arith {
                // Never a reals model or a silent NaN exclusion
                msg.push_str("; a contract over f64 arithmetic of two variables was not proved by the rounding facts or the exact query: require f64_is_finite and ranges of the operands, clamp the result or branch on f64_is_finite");
            }
            (kind.to_string(), msg, None)
        };
        // A broken struct invariant reports its own text (verify.py prove)
        let (code2, msg, cex) = if code == "struct_invariant" && cex.is_some() {
            (code.to_string(), what.to_string(), cex)
        } else {
            (code2, msg, cex)
        };
        // SPEC R-6z-3: a failure in a conformance function is the impl's, named by its trait method or law
        let p14 = ["pruv_tc_", "pruv_tl_"]
            .iter()
            .find_map(|k| self.fname.find(k).map(|i| (k, i)));
        let (code2, msg) = match p14 {
            Some((k, i)) if cex.is_some() => {
                let ty = self.fname[..i].trim_end_matches(':').trim_end_matches('_');
                let (c, kind) = if *k == "pruv_tc_" {
                    ("trait_contract", "method")
                } else {
                    ("trait_law", "law")
                };
                (
                    c.to_string(),
                    format!(
                        "{msg} (impl for {ty} does not meet the trait's {kind} {})",
                        self.fname[i + 8..].replace("__", "::")
                    ),
                )
            }
            _ => (code2, msg),
        };
        self.errors.push(PruvError {
            stage: "verify".to_string(),
            line: self.err_line(node), // G4: carries the file tag; the JSON prints it untagged with `file`
            col: node.1 as i64,
            code: code2,
            message: msg,
            fix,
            counterexample: cex,
        });
    }

    /// verify.py `_probe_attempts`: search of a single candidate obligation. Same stages as `prove` (without lemmas → if the first attempt is not unsat
    /// and lemmas exist, with them too). Before each attempt, the budget and wall clock are checked first (`Probe::tick`; if exceeded, mark abort and finish).
    /// If an attempt's result is unknown and the z3 reason is exactly "timeout" (the per-query wall-clock safety net, infer::TIMEOUT_MS), the whole function ends with a timeout (abort Timeout).
    /// Otherwise, if the last attempt is not proved (including other unknown wordings such as rlimit-exhausted canceled), only that candidate is left failed for this round (status as in query_status).
    /// The wall clock (`Probe::tick`) also stops the whole function.
    /// Python's z3.Z3Exception → status "error" branch is not ported: Rust's `Solver::check` does not throw exceptions.
    fn probe_attempts(
        &mut self,
        pc: &[Ast],
        g: &[Ast],
        ob: &Ast,
        code: &str,
        cand: &str,
        idx: Option<usize>,
    ) {
        let mut status = String::new();
        // The abstract attempts first (their unsat is a proof), as in `prove_core_cand`
        if self.cast_abstract_proves(pc, g, ob, idx) {
            return;
        }
        if !self.fp_terms.is_empty() {
            let ok = match self.probe.as_mut() {
                Some(p) => p.tick(),
                None => return,
            };
            if !ok {
                return;
            }
            if self.run_attempt(pc, g, ob, FP_ABSTRACT, idx).1 == Sat::Unsat {
                return;
            }
        }
        // kept in the 0, 1, 2 order of `prove_core_cand`. In a search the order is not
        // neutral: a stage that hits the per-query timeout aborts the whole function, and each attempt spends the
        // shared budget (`Probe::tick`), so a lemma stage first could end a search the old order finishes.
        for stage in [0u8, 1, 2] {
            if (stage >= 1 && self.lemmas.is_empty())
                || (stage == 2 && self.split_lemmas.is_empty())
            {
                break;
            }
            let ok = match self.probe.as_mut() {
                Some(p) => p.tick(),
                None => return,
            };
            if !ok {
                return;
            }
            let (sol, r) = self.run_attempt(pc, g, ob, stage, idx);
            let reason = if r == Sat::Unknown {
                Some(sol.reason_unknown())
            } else {
                None
            };
            status = query_status(r, reason.as_deref()).to_string();
            if reason.as_deref().is_some_and(wall_timeout) {
                if let Some(p) = self.probe.as_mut() {
                    p.abort = Some(crate::symbolic::ProbeAbort::Timeout);
                }
                return;
            }
            if r == Sat::Unsat {
                return;
            }
        }
        if let Some(p) = self.probe.as_mut() {
            p.failed
                .insert(cand.to_string(), (code.to_string(), status));
        }
    }

    /// does the goal read an aggregate (`sum`/`count`/`max`/`min` function) while aggregate lemmas exist?
    /// Such a goal starts at the lemma stage (`prove_core_cand`; the invariant search keeps the old order). Definedness
    /// goals (`contract_domain`, `variant_domain`) keep the old order too: they are many and mostly prove at stage 0,
    /// even when one reads an aggregate (a divisor that is a `sum`).
    /// so does a goal applying a revealed opaque function whose body reads one (`opq_agg`).
    fn agg_goal(&self, ob: &Ast, code: &str, st: &State) -> bool {
        if self.lemmas.is_empty()
            || self.aggs.is_empty()
            || code == "contract_domain"
            || code == "variant_domain"
        {
            return false;
        }
        let names: HashSet<&str> = self.aggs.iter().map(|(_, f)| f.name()).collect();
        if ob.applies_any(&names, 1) {
            return true;
        }
        // an opaque symbol may take no argument (a constant `opq!F`)
        let opq: Vec<String> = self
            .opq_agg
            .iter()
            .filter(|n| st.rev.contains(*n))
            .map(|n| format!("opq!{}", n))
            .collect();
        !opq.is_empty() && ob.applies_any(&opq.iter().map(|s| s.as_str()).collect(), 0)
    }

    /// verify.py inner `run(with_lemmas)` (lines 258-269): (solver, verdict).
    /// proof_cache.py `key_text`: the set-option head, then one line per solver assertion in order: the digest of its
    /// canonical text, then for each of its fresh names in local order a space and that name's number in the query
    /// (first appearance over the whole query). Each distinct assertion (by AST id; the context is non-rc, so ids are
    /// never reused) is rendered once per function verifier.
    fn key_text(
        kmemo: &mut std::collections::HashMap<u32, (String, Vec<String>)>,
        head: &str,
        sol: &Solver,
    ) -> String {
        let mut out = head.to_string();
        let mut num: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for e in sol.assertions() {
            let (digest, names) = kmemo
                .entry(e.id())
                .or_insert_with(|| crate::proof_cache::piece(&e.benchmark()));
            out.push_str(digest);
            for n in names.iter() {
                let next = num.len() + 1;
                let k = *num.entry(n.clone()).or_insert(next);
                out.push(' ');
                out.push_str(&k.to_string());
            }
            out.push('\n');
        }
        out
    }

    /// Bit-blasting `f64(i)` under a quantifier (`i` over a bound variable) makes z3 run out of memory, even when the
    /// proof only needs the pushed value and the promised value to be the same conversion of the same integer. So, when
    /// a query has such a conversion, first ask it with every `to_fp(int2bv(x))` replaced by `i2f(x)`. The facts added
    /// about `i2f` hold for the conversion itself (it is never NaN or infinite; the two widths agree on i64), so the
    /// abstract query admits every model of the exact one: its unsat is a proof. Any other answer is ignored.
    fn cast_abstract_proves(
        &mut self,
        pc: &[Ast],
        g: &[Ast],
        ob: &Ast,
        idx: Option<usize>,
    ) -> bool {
        let Some((pc2, g2, ob2, bound)) = self.cast_abstraction(pc, g, ob) else {
            return false;
        };
        // a query without such a conversion under a quantifier keeps the stages as they are
        if !bound {
            return false;
        }
        // in an invariant search this attempt counts against the budget like every other one
        if self.probe.as_mut().is_some_and(|p| !p.tick()) {
            return false;
        }
        self.run_attempt(&pc2, &g2, &ob2, CAST_ABSTRACT, idx).1 == Sat::Unsat
    }

    /// The query with every `f64(i)` conversion read as `i2f!(i)` plus the facts about it, and whether such a
    /// conversion stands under a quantifier. None when there is no conversion at all.
    pub(crate) fn cast_abstraction(
        &self,
        pc: &[Ast],
        g: &[Ast],
        ob: &Ast,
    ) -> Option<(Vec<Ast>, Vec<Ast>, Ast, bool)> {
        if self.fp_casts.is_empty() {
            return None;
        }
        let z = &self.z;
        let rne = z.fp_rne();
        let abstraction =
            |bits: u32| z.func_decl(&format!("i2f!{bits}"), &[z.int_sort()], &z.fp_sort());
        let cast = |x: &Ast, bits: u32| abstraction(bits).apply1(x);
        let (mut memo, mut seen) = (HashMap::new(), Vec::new());
        let mut tr = |a: &Ast| a.replace_int_to_fp(&rne, &cast, &mut memo, &mut seen);
        let mut pc2: Vec<Ast> = pc.iter().chain(&self.fp_facts).map(&mut tr).collect();
        let g2: Vec<Ast> = g.iter().map(&mut tr).collect();
        let ob2 = tr(ob);
        if seen.is_empty() {
            return None;
        }
        let widths: BTreeSet<u32> = seen.iter().map(|c| c.0).collect();
        let x = z.int_const("i2f!x");
        let apps: Vec<Ast> = widths.iter().map(|w| cast(&x, *w)).collect();
        for a in &apps {
            let finite = z.and(&[a.fp_is_nan().not(), a.fp_is_infinite().not()]);
            pc2.push(z.forall(std::slice::from_ref(&x), &finite, std::slice::from_ref(a)));
        }
        if let [a, b] = apps.as_slice() {
            let same = in_int_range(z, &x, &intwidth::I64).implies(&a.eq(b));
            pc2.push(z.forall(std::slice::from_ref(&x), &same, &apps));
        }
        Some((pc2, g2, ob2, seen.iter().any(|c| c.1)))
    }

    /// `stage`: 0 without lemmas, 1 with the aggregate lemmas, 2 with those and the count range split (verify.py
    /// `run(2)`). The abstract stages use no lemmas.
    /// `FP_ABSTRACT` (abstract attempt): no lemmas, the FP facts added, every registered FP term replaced by its
    /// fresh constant, rlimit at most `FP_ABSTRACT_RLIMIT`.
    pub(crate) fn run_attempt(
        &mut self,
        pc: &[Ast],
        g: &[Ast],
        ob: &Ast,
        stage: u8,
        idx: Option<usize>,
    ) -> (Solver, Sat) {
        let abs = stage == FP_ABSTRACT;
        let with_lemmas = matches!(stage, 1 | 2);
        let capped = |cap| Some(self.qcfg.rlimit.map_or(cap, |r| r.min(cap)));
        let rlimit = match stage {
            FP_ABSTRACT => capped(FP_ABSTRACT_RLIMIT),
            WITHOUT_COPIES => capped(WITHOUT_COPIES_RLIMIT),
            WITNESS => capped(WITNESS_RLIMIT),
            _ => self.qcfg.rlimit,
        };
        let q = &self.qcfg;
        let mut sol = Solver::with_options(&self.z, q.timeout_ms, rlimit, q.seed);
        let (from, to): (Vec<Ast>, Vec<Ast>) = if abs {
            self.fp_terms.iter().rev().cloned().unzip()
        } else {
            (Vec::new(), Vec::new())
        };
        let tr = |a: &Ast| {
            if abs {
                a.substitute(&from, &to)
            } else {
                a.clone()
            }
        };
        for p in pc {
            sol.add(&tr(p));
        }
        for p in g {
            sol.add(&tr(p));
        }
        if abs {
            for p in &self.fp_facts {
                sol.add(&tr(p));
            }
        }
        if with_lemmas {
            for p in &self.lemmas {
                sol.add(p);
            }
        }
        if stage == 2 {
            for p in &self.split_lemmas {
                sol.add(p);
            }
        }
        sol.add(&tr(&ob.not()));
        let portfolio = q.phase == "verification"
            && match stage {
                0 => self.lemmas.is_empty(),
                1 => self.split_lemmas.is_empty(),
                2 => true,
                _ => false,
            };
        let cache = &mut self.trace.cache;
        let dump = smt_dump_dir()
            .filter(|&(_, k)| dump_kept(ob, stage, k))
            .map(|(d, _)| d);
        let head = if self.trace.record || cache.is_some() || dump.is_some() {
            let mut head = format!("(set-option :timeout {})\n", q.timeout_ms);
            if let Some(r) = rlimit {
                head.push_str(&format!("(set-option :rlimit {})\n", r));
            }
            if let Some(s) = q.seed {
                head.push_str(&format!("(set-option :random_seed {})\n", s));
            }
            head
        } else {
            String::new()
        };
        // the trace text (sexpr) and the cache key text (per-assertion benchmark pieces, docs/G4B_SPEC.md 7 rule 9) are rendered
        // only when needed
        let body = if self.trace.record || dump.is_some() {
            sol.to_smt2()
        } else {
            String::new()
        };
        let smt2 = if self.trace.record {
            format!("{}{}", head, body)
        } else {
            String::new()
        };
        let key_text = if cache.is_some() {
            let mut key = Self::key_text(&mut self.kmemo, &head, &sol);
            if portfolio {
                key.push_str("; retries 1 2\n");
            }
            key
        } else {
            String::new()
        };
        if let Some(c) = cache {
            if self.trace.query_mode != QueryMode::Replay && c.lookup(&key_text) {
                self.trace.query_mode = QueryMode::Hit;
                let attempt = Attempt {
                    lemmas: with_lemmas,
                    smt2,
                    result: Sat::Unsat,
                    status: "proved".to_string(),
                    timeout_ms: q.timeout_ms,
                    rlimit,
                    seed: q.seed,
                    reason_unknown: None,
                    cached: true,
                };
                self.trace.attempt(idx, attempt);
                return (sol, Sat::Unsat);
            }
            c.count_miss();
        }
        let (result, seed) = if portfolio {
            sol.check_with_retries()
        } else {
            (sol.check(), q.seed)
        };
        let smt2 = match seed {
            Some(n) if self.trace.record && seed != q.seed => {
                let mut text = smt2;
                text.insert_str(head.len(), &format!("(set-option :random_seed {n})\n"));
                text
            }
            _ => smt2,
        };
        let reason = if result == Sat::Unknown {
            Some(sol.reason_unknown())
        } else {
            None
        };
        self.trace.wall_clock |= sol.shared_timeout;
        if let Some(dir) = dump {
            // the seed a portfolio retry decided with, as the trace text records it
            let head = match seed {
                Some(n) if seed != q.seed => format!("{head}(set-option :random_seed {n})\n"),
                _ => head.clone(),
            };
            dump_query(dir, &head, &body, result, reason.as_deref());
        }
        let status = query_status(result, reason.as_deref()).to_string();
        if result == Sat::Unsat {
            if let Some(c) = cache {
                c.store(&key_text);
            }
        } else {
            self.trace.note_limit(reason.as_deref());
        }
        let attempt = Attempt {
            lemmas: with_lemmas,
            smt2,
            result,
            status,
            timeout_ms: q.timeout_ms,
            rlimit,
            seed,
            reason_unknown: reason,
            cached: false,
        };
        self.trace.attempt(idx, attempt);
        (sol, result)
    }

    /// verify.py `cex` (line 292): the model value for each variable of the state. Variables that fail to evaluate are skipped (Python `except: pass`).
    fn cex(&self, m: &ZModel, senv: &Env) -> Vec<(String, Json)> {
        // G3 (4.7): the opaque ordinals are per counterexample
        self.opq.borrow_mut().clear();
        let mut out: Vec<(String, Json)> = Vec::new();
        // The hidden locals of a lowered `for` (bounds and slice position) are not user names
        for (name, v) in senv.0.iter().filter(|(n, _)| !n.starts_with("__pruv_for_")) {
            if let Some(j) = self.cex_one(m, v) {
                set_key(&mut out, name, j);
            }
        }
        if let Some(cost) = &self.cost0 {
            if let Some(j) = self.cex_one(m, &Val::Int(cost.clone())) {
                set_key(&mut out, "C", j);
            }
        }
        out
    }

    fn cex_one(&self, m: &ZModel, v: &Val) -> Option<Json> {
        match v {
            Val::File(f) => Some(Json::Obj(vec![
                ("ok".into(), Json::Bool(m.eval(&f.ok)?.is_true())),
                (
                    "readable".into(),
                    Json::Bool(m.eval(&f.readable)?.is_true()),
                ),
                (
                    "writable".into(),
                    Json::Bool(m.eval(&f.writable)?.is_true()),
                ),
                (
                    "size".into(),
                    Json::Num(m.eval(&f.buf.n)?.numeral_string()?),
                ),
            ])),
            // G10 proc (verify.py cex): the public state; ok is error == 0
            Val::Proc(p) => {
                let err = m.eval(&p.error)?.numeral_string()?;
                Some(Json::Obj(vec![
                    ("ok".into(), Json::Bool(err == "0")),
                    ("error".into(), Json::Num(err)),
                    (
                        "stdin_open".into(),
                        Json::Bool(m.eval(&p.stdin_open)?.is_true()),
                    ),
                    (
                        "stdout_eof".into(),
                        Json::Bool(m.eval(&p.stdout_eof)?.is_true()),
                    ),
                    (
                        "stderr_eof".into(),
                        Json::Bool(m.eval(&p.stderr_eof)?.is_true()),
                    ),
                    (
                        "stdout_size".into(),
                        Json::Num(m.eval(&p.out.n)?.numeral_string()?),
                    ),
                    (
                        "stderr_size".into(),
                        Json::Num(m.eval(&p.err.n)?.numeral_string()?),
                    ),
                ]))
            }
            // G10 net (verify.py cex): the public state; ok is error == 0
            Val::Sock(s) => {
                let err = m.eval(&s.error)?.numeral_string()?;
                Some(Json::Obj(vec![
                    ("ok".into(), Json::Bool(err == "0")),
                    ("error".into(), Json::Num(err)),
                    (
                        "write_open".into(),
                        Json::Bool(m.eval(&s.write_open)?.is_true()),
                    ),
                    ("eof".into(), Json::Bool(m.eval(&s.eof)?.is_true())),
                    (
                        "size".into(),
                        Json::Num(m.eval(&s.buf.n)?.numeral_string()?),
                    ),
                ]))
            }
            Val::Loop(p) => {
                let mut fields = Vec::new();
                for (k, a) in [
                    ("error", &p.error),
                    ("cap", &p.cap),
                    ("count", &p.count),
                    ("last", &p.last),
                    ("ev_slot", &p.ev_slot),
                    ("ev_kind_", &p.ev_kind_),
                    ("exit", &p.exit),
                    ("size", &p.buf.n),
                ] {
                    fields.push((k.into(), Json::Num(m.eval(a)?.numeral_string()?)));
                }
                fields.push((
                    "ok".into(),
                    Json::Bool(m.eval(&p.error)?.numeral_string()? == "0"),
                ));
                Some(Json::Obj(fields))
            }
            Val::Lis(l) => {
                let err = m.eval(&l.error)?.numeral_string()?;
                Some(Json::Obj(vec![
                    ("ok".into(), Json::Bool(err == "0")),
                    ("error".into(), Json::Num(err)),
                    ("port".into(), Json::Num(m.eval(&l.port)?.numeral_string()?)),
                ]))
            }
            Val::PArgs(a) => Some(Json::Obj(vec![(
                "argc".into(),
                Json::Num(m.eval(a)?.numeral_string()?),
            )])),
            Val::Arr(a) => {
                let n = m.eval(&a.n)?.numeral_string()?;
                let cnt = clamp8(&n);
                let mut els: Vec<Json> = Vec::new();
                for i in 0..cnt {
                    let sel = a.a.select(&self.z.int(i as i64));
                    // G2: bool elements are JSON true/false; G3: abstract elements are opaque tokens
                    if a.elem == crate::model::Elem::Bool {
                        els.push(Json::Bool(m.eval(&sel)?.is_true()));
                    } else if a.elem == crate::model::Elem::Abs {
                        // G6: only an element of a type-parameter type is an opaque token; any other datatype element
                        // (a Vec<Option<i64>>, ...) makes Python's `.as_long()` raise, so the variable is skipped
                        if a.ety.as_ref().map_or(true, |g| g.owner.is_none()) {
                            return None;
                        }
                        els.push(self.opaque_json(&m.eval(&sel)?));
                    } else {
                        els.push(Json::Num(m.eval(&sel)?.numeral_string()?));
                    }
                }
                Some(Json::Obj(vec![
                    ("len".to_string(), Json::Num(n)),
                    ("first".to_string(), Json::Arr(els)),
                ]))
            }
            Val::Int(a) => Some(Json::Num(m.eval(a)?.numeral_string()?)),
            Val::Bool(a) => Some(Json::Bool(m.eval(a)?.is_true())),
            // The z3 Float64 numeral as written by z3 (fp triple, NaN, +oo, -zero)
            Val::Fp(a) => Some(Json::Str(m.eval(a)?.sexpr())),
            // G3: an abstract value is the opaque dict at the top (a string `T:opaque#N` only inside a datatype)
            Val::Dt(a, _) => {
                let mv = m.eval(a)?;
                if self.model.is_g9() {
                    // G9: a program with a G9 feature takes the bounded printer; any other program the original one
                    let mut lim = 0usize;
                    Some(self.fmt_g9(m, &mv, false, &mut lim, 1, None))
                } else {
                    Some(self.fmt_val_j(&mv, false))
                }
            }
            // G6: Python evaluates the Map object in the model and the exception skips the variable
            Val::Map(_) => None,
            Val::Unit => None,
        }
    }

    /// verify.py `opaque` (4.7): the token of an abstract model value `v`; ordinals are per abstract sort, in first-seen order
    /// of this counterexample, and equal model values share one. (type parameter spelling, "opaque#N")
    fn opaque(&self, v: &Ast) -> (String, String) {
        let sname = v.sort().name();
        let key = v.sexpr();
        let mut tab = self.opq.borrow_mut();
        let list = tab.entry(sname.clone()).or_default();
        let idx = match list.iter().position(|k| *k == key) {
            Some(i) => i,
            None => {
                list.push(key);
                list.len() - 1
            }
        };
        (
            self.model.abs_name_of(&sname).unwrap_or_default(),
            format!("opaque#{}", idx),
        )
    }

    fn opaque_json(&self, v: &Ast) -> Json {
        let (tp, val) = self.opaque(v);
        Json::Obj(vec![
            ("type_parameter".to_string(), Json::Str(tp)),
            ("value".to_string(), Json::Str(val)),
        ])
    }

    /// verify.py `fmt_val` (line 310): z3 model value → one-line Pruv syntax (user struct/enum); unknown shapes use z3py's `str()`.
    /// G3: an abstract value is its opaque token (a dict at the top, `T:opaque#N` inside a datatype).
    pub(crate) fn fmt_val_j(&self, v: &Ast, nested: bool) -> Json {
        let model = self.model;
        if v.sort().is_int() && v.is_numeral() {
            if let Some(n) = v.numeral_string() {
                return Json::Str(n);
            }
        }
        if v.sort().is_bool() {
            return Json::Str(if v.is_true() { "true" } else { "false" }.to_string());
        }
        if model.abs_name_of(&v.sort().name()).is_some() {
            if nested {
                let (tp, val) = self.opaque(v);
                return Json::Str(format!("{}:{}", tp, val));
            }
            return self.opaque_json(v);
        }
        let ty = match model.type_of(v) {
            Some(t) => t,
            None => return Json::Str(py_str(v)),
        };
        let kid_str = |c: &Ast| -> String {
            match self.fmt_val_j(c, true) {
                Json::Str(s) => s,
                _ => py_str(c),
            }
        };
        if let crate::model::Ty::Inst(g) = &ty {
            if (g.name == "option" || g.name == "result") && v.is_app() {
                let dn = v.decl_name().unwrap_or_default();
                let nm = model.short_of(&dn).map(|s| s.to_string()).unwrap_or(dn);
                let ks: Vec<String> = v.children().iter().map(|c| kid_str(c)).collect();
                return Json::Str(if ks.is_empty() {
                    nm
                } else {
                    format!("{}({})", nm, ks.join(", "))
                });
            }
        }
        if !model.is_user(&ty) || !v.is_app() {
            return Json::Str(py_str(v));
        }
        let dn = v.decl_name().unwrap_or_default();
        let kids: Vec<String> = v.children().iter().map(|c| kid_str(c)).collect();
        let tyname = ty.name().to_string();
        match model.nominal_kind(&ty) {
            Some(crate::model::NomKind::Struct) => {
                if let (Ok(sf), Some(decl)) = (model.struct_info(&ty), model.decl_opt(&tyname)) {
                    if let crate::model::TypeKind::Struct(fields) = &decl.kind {
                        if sf.ctor.name() == dn && fields.len() == kids.len() {
                            if kids.is_empty() {
                                return Json::Str(tyname);
                            }
                            let parts: Vec<String> = fields
                                .iter()
                                .zip(kids.iter())
                                .map(|(fd, k)| format!("{}: {}", fd.name, k))
                                .collect();
                            return Json::Str(format!("{} {{ {} }}", tyname, parts.join(", ")));
                        }
                    }
                }
            }
            Some(crate::model::NomKind::Enum) => {
                if let Ok(vars) = model.enum_info(&ty) {
                    for (vn, vf) in vars {
                        if vf.ctor.name() == dn {
                            if kids.is_empty() {
                                return Json::Str(format!("{}::{}", tyname, vn));
                            }
                            return Json::Str(format!("{}::{}({})", tyname, vn, kids.join(", ")));
                        }
                    }
                }
            }
            None => {}
        }
        Json::Str(py_str(v))
    }

    /// verify.py `_fmt_buf`: a buffer field value Buf(len, arr): `[e0, e1, ...]` (first 8 elements) or `"bytes"` for a str field.
    /// Any failure (Python exception) is the caller's `str(v)`.
    fn fmt_buf(&self, m: &ZModel, v: &Ast, fty: Option<&crate::model::Ty>) -> Json {
        use crate::model::Ty;
        let fallback = || Json::Str(py_str(v));
        let kids = v.children();
        let (Some(n_ast), Some(arr)) = (kids.first(), kids.get(1)) else {
            return fallback();
        };
        let Some(n) = n_ast.numeral_string() else {
            return fallback();
        };
        let Some(fty) = fty else { return fallback() };
        let is_bool = matches!(fty, Ty::Array(crate::model::Elem::Bool));
        let is_str = matches!(fty, Ty::Str);
        // elements as (bool, decimal text)
        let mut els: Vec<(bool, String)> = Vec::new();
        for i in 0..clamp8(&n) {
            let sel = arr.select(&self.z.int(i as i64));
            let Some(x) = m.eval(&sel) else {
                return fallback();
            };
            if is_bool {
                els.push((x.is_true(), String::new()));
            } else {
                let Some(t) = x.numeral_string() else {
                    return fallback();
                };
                els.push((false, t));
            }
        }
        let more = !n.starts_with('-') && n.parse::<u64>().map_or(true, |c| c > 8);
        if is_str {
            let body: String = els.iter().map(|(_, t)| byte_text(t)).collect();
            return Json::Str(format!("\"{}{}\"", body, if more { "..." } else { "" }));
        }
        let txt = els
            .iter()
            .map(|(b, t)| {
                if is_bool {
                    (if *b { "true" } else { "false" }).to_string()
                } else {
                    t.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let tail = if more {
            if txt.is_empty() {
                "..."
            } else {
                ", ..."
            }
        } else {
            ""
        };
        Json::Str(format!("[{}{}]", txt, tail))
    }

    /// `fmt_g9` of a nested value (always a string).
    fn fmt_g9_s(
        &self,
        m: &ZModel,
        v: &Ast,
        lim: &mut usize,
        depth: usize,
        fty: Option<&crate::model::Ty>,
    ) -> String {
        match self.fmt_g9(m, v, true, lim, depth, fty) {
            Json::Str(s) => s,
            _ => py_str(v),
        }
    }

    /// verify.py `_fmt_g9`: the bounded counterexample printer of a program with a G9 feature (at most `CEX_MAX_NODES` nominal
    /// constructor nodes per value in preorder, nesting depth at most `CEX_MAX_DEPTH`; the cut parts print as `<truncated>`).
    /// `lim` is the node counter shared by one top-level value, `depth` starts at 1, `fty` is the declared type of a field value
    /// (needed to print a buffer field). A Python exception anywhere inside is `str(v)` of that level.
    pub(crate) fn fmt_g9(
        &self,
        m: &ZModel,
        v: &Ast,
        nested: bool,
        lim: &mut usize,
        depth: usize,
        fty: Option<&crate::model::Ty>,
    ) -> Json {
        use crate::model::{Ty, TypeKind};
        const CEX_MAX_NODES: usize = 64;
        const CEX_MAX_DEPTH: usize = 16;
        const CEX_TRUNCATED: &str = "<truncated>";
        let model = self.model;
        if v.sort().is_int() && v.is_numeral() {
            if let Some(n) = v.numeral_string() {
                return Json::Str(n);
            }
        }
        if v.sort().is_bool() {
            return Json::Str(if v.is_true() { "true" } else { "false" }.to_string());
        }
        let sname = v.sort().name();
        if model.is_buf_sort_name(&sname) {
            return self.fmt_buf(m, v, fty);
        }
        if model.abs_name_of(&sname).is_some() {
            if nested {
                let (tp, val) = self.opaque(v);
                return Json::Str(format!("{}:{}", tp, val));
            }
            return self.opaque_json(v);
        }
        let ty = match model.type_of(v) {
            Some(t) => t,
            None => return Json::Str(py_str(v)),
        };
        if let Ty::Inst(g) = &ty {
            if (g.name == "option" || g.name == "result") && v.is_app() {
                let dn = v.decl_name().unwrap_or_default();
                let nm = model.short_of(&dn).map(|s| s.to_string()).unwrap_or(dn);
                let ks: Vec<String> = v
                    .children()
                    .iter()
                    .map(|c| self.fmt_g9_s(m, c, lim, depth, None))
                    .collect();
                return Json::Str(if ks.is_empty() {
                    nm
                } else {
                    format!("{}({})", nm, ks.join(", "))
                });
            }
        }
        if !model.is_user(&ty) || !v.is_app() {
            return Json::Str(py_str(v));
        }
        if *lim >= CEX_MAX_NODES || depth > CEX_MAX_DEPTH {
            return Json::Str(CEX_TRUNCATED.to_string());
        }
        *lim += 1;
        let dn = v.decl_name().unwrap_or_default();
        let tyname = ty.name().to_string();
        let Some(decl) = model.decl_opt(&tyname) else {
            return Json::Str(py_str(v));
        };
        let kids = v.children();
        match &decl.kind {
            TypeKind::Struct(fields) => {
                let Ok(sf) = model.struct_info(&ty) else {
                    return Json::Str(py_str(v));
                };
                if sf.ctor.name() == dn && fields.len() == kids.len() {
                    if fields.is_empty() {
                        return Json::Str(tyname);
                    }
                    let mut parts: Vec<String> = Vec::new();
                    for (fd, c) in fields.iter().zip(kids.iter()) {
                        let k = self.fmt_g9_s(m, c, lim, depth + 1, Some(&fd.ty));
                        parts.push(format!("{}: {}", fd.name, k));
                    }
                    return Json::Str(format!("{} {{ {} }}", tyname, parts.join(", ")));
                }
            }
            TypeKind::Enum(variants) => {
                let Ok(infos) = model.enum_info(&ty) else {
                    return Json::Str(py_str(v));
                };
                for vd in variants {
                    let Some((_, vf)) = infos.iter().find(|(n, _)| *n == vd.name) else {
                        return Json::Str(py_str(v));
                    };
                    if vf.ctor.name() == dn {
                        if vd.fields.is_empty() {
                            return Json::Str(format!("{}::{}", tyname, vd.name));
                        }
                        let mut ks: Vec<String> = Vec::new();
                        for (fd, c) in vd.fields.iter().zip(kids.iter()) {
                            ks.push(self.fmt_g9_s(m, c, lim, depth + 1, Some(&fd.ty)));
                        }
                        return Json::Str(format!("{}::{}({})", tyname, vd.name, ks.join(", ")));
                    }
                }
            }
        }
        Json::Str(py_str(v))
    }

    /// `fmt_val` of a value that is never an abstract top-level one (kept for callers that need the string form).
    #[allow(dead_code)]
    pub(crate) fn fmt_val(&self, v: &Ast) -> String {
        match self.fmt_val_j(v, true) {
            Json::Str(s) => s,
            _ => py_str(v),
        }
    }
}

/// Prototype output JSON:`{"sample","obligations":[{"seq","fn","line","col","code","attempts":[{"lemmas","smt2","result"}]}],"z3_version"}`.
pub fn trace_json(sample: &str, trace: &Trace, z3_version: &str) -> Value {
    let obligations: Vec<Value> = trace
        .obligations
        .iter()
        .map(|o| {
            let attempts: Vec<Value> = o
                .attempts
                .iter()
                .map(|a| json!({ "lemmas": a.lemmas, "smt2": a.smt2, "result": a.result.as_str() }))
                .collect();
            json!({
                "seq": o.seq,
                "fn": o.fn_name,
                "line": o.line,
                "col": o.col,
                "code": o.code,
                "attempts": attempts,
            })
        })
        .collect();
    json!({ "sample": sample, "obligations": obligations, "z3_version": z3_version })
}

fn opt_u32(v: Option<u32>) -> Json {
    match v {
        Some(n) => Json::int(n as i64),
        None => Json::Null,
    }
}

fn opt_str(v: &Option<String>) -> Json {
    match v {
        Some(s) => Json::Str(s.clone()),
        None => Json::Null,
    }
}

/// The `obligations` array of adapter `pruv-trace-v2` (key sorting is done by `dumps_sorted`).
pub fn adapter_obligations_json(trace: &Trace) -> Json {
    let items: Vec<Json> = trace
        .obligations
        .iter()
        .map(|o| {
            let attempts: Vec<Json> = o
                .attempts
                .iter()
                .map(|a| {
                    let mut akv = vec![
                        ("lemmas".to_string(), Json::Bool(a.lemmas)),
                        ("smt2".to_string(), Json::Str(a.smt2.clone())),
                        ("result".to_string(), Json::str(a.result.as_str())),
                        ("status".to_string(), Json::str(&a.status)),
                        ("timeout_ms".to_string(), Json::int(a.timeout_ms as i64)),
                        ("rlimit".to_string(), opt_u32(a.rlimit)),
                        ("seed".to_string(), opt_u32(a.seed)),
                        ("reason_unknown".to_string(), opt_str(&a.reason_unknown)),
                    ];
                    if a.cached {
                        akv.push(("cached".to_string(), Json::Bool(true)));
                    }
                    Json::Obj(akv)
                })
                .collect();
            let mut kv = vec![
                ("seq".to_string(), Json::int(o.seq as i64)),
                ("fn".to_string(), Json::Str(o.fn_name.clone())),
                ("line".to_string(), Json::int(o.line as i64)),
                ("col".to_string(), Json::int(o.col as i64)),
                ("code".to_string(), Json::Str(o.code.clone())),
                ("attempts".to_string(), Json::Arr(attempts)),
                ("phase".to_string(), Json::Str(o.phase.clone())),
                ("round".to_string(), opt_u32(o.round)),
                ("cand".to_string(), opt_str(&o.cand)),
            ];
            if o.skipped {
                kv.push(("skipped".to_string(), Json::Bool(true)));
            }
            // G4: only in explicit mode (the output keys are sorted by dumps_sorted, like Python's sort_keys)
            if let Some(f) = &o.file {
                kv.push(("file".to_string(), Json::Str(f.clone())));
            }
            Json::Obj(kv)
        })
        .collect();
    Json::Arr(items)
}

#[cfg(test)]
mod diagnostic_tests {
    use super::{query_status, unknown_diagnostic, Sat};

    #[test]
    fn distinct_solver_stops() {
        let memory = crate::sys::MEMORY_LIMIT_REASON;
        assert_eq!(
            unknown_diagnostic(memory),
            ("verify_resource_limit", memory)
        );
        for why in [
            "canceled",
            "max. resource limit exceeded",
            "Resource limits hit in push",
        ] {
            assert_eq!(unknown_diagnostic(why).0, "verify_resource_limit");
            assert_eq!(query_status(Sat::Unknown, Some(why)), "resource_unknown");
        }
        assert_eq!(unknown_diagnostic("timeout").0, "verify_timeout");
        assert_eq!(query_status(Sat::Unknown, Some("timeout")), "timeout");
        assert_eq!(unknown_diagnostic("incomplete").0, "verify_unknown");
    }
}
