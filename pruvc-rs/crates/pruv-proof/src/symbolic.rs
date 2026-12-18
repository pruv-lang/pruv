//! Symbolic execution of verify.py: `Arr`, `State`, `FnVerifier` (fresh, wf, rebuild, havoc, aggregates, expression `ev`, domain `dom`,
//! statement `exec`, loops, `run`).
//!
//! Function structure, call order, `s.k` increment order, z3 expression construction order and lemma accumulation order are kept the same as verify.py.
//! Line numbers in comments refer to verify.py. Obligations (`prove`), counterexamples and trace are in obligation.rs.
//!
//! In Python, `ev(e, st, g, code, env=None)` reads the same dict via `env = st.env` while appending to `st.pc`.
//! In Rust, `ev` takes `env: &Env` (a snapshot cloned on entry) separately from `st: &mut State`. Since `ev` does not modify env,
//! the semantics are the same. The counterexample (`cex`) reads `st.env`.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::time::Instant;

use pruv_core::ast::{self as ast, Expr, Stmt};
use pruv_core::check::InvariantStep;
use pruv_core::diagnostic::PruvError;
use pruv_core::gtype::{self, GType, Mapping};
use pruv_core::intwidth::{self, IntWidth};

use crate::model::{Coll, Elem, Model, NomKind, Prelude, Ty};
use crate::obligation::Trace;
use crate::sys::{Ast, FuncDecl, Sort, Z3};

/// (line, col), 1-based. The line is the AST line number as is, i.e. with the G4 file tag in bits 32.. (tag 0 in legacy mode
/// and for the prototype literals). Use `pos_line` for the plain per-file line; the `seen` key uses the plain line (Python's
/// key has no file either).
pub type Pos = (u64, u32);

/// A `Pos` from a (possibly file-tagged) AST line number.
fn mk_pos(line: i64, col: i64) -> Pos {
    (line.max(0) as u64, col as u32)
}

/// The plain per-file line of a `Pos` (the value printed everywhere).
pub fn pos_line(p: Pos) -> u32 {
    pruv_core::diagnostic::plain_line(p.0 as i64) as u32
}

/// Internal failures (Python exceptions) are propagated as strings.
pub type R<T> = Result<T, String>;

/// verify.py line 7.
pub const MAX_LEN: i64 = 1 << 40;
/// CI-1a: in verification the z3 resource limit decides each query, so a verdict does not depend on machine load.
/// The largest count a decided (sat or unsat) verification query of the test suite uses is about 7.8M
/// (tests/runtime/g10a_r21_backpressure.pruv --infer); 20M leaves 2.5x headroom. The shared-context check of `sys::Solver::check`
/// gets `SHARED_FIRST_RL` of it first. The wall clock is a safety net only, far above any test (an rlimit-bounded
/// query that ends unknown stops in under 10 s): a test that hits it is a bug. verify.py (frozen) keeps 8000 ms.
pub const RLIMIT: u32 = 20_000_000;
/// per-query wall clock (safety net)
pub const TIMEOUT_MS: u32 = 60000;

/// verify.py `QueryConfig`: recording boundary of one solver query (phase, round, resource limits).
#[derive(Clone, Debug)]
pub struct QueryConfig {
    /// "verification" | "inference"
    pub phase: String,
    pub round: Option<u32>,
    pub timeout_ms: u32,
    pub rlimit: Option<u32>,
    pub seed: Option<u32>,
}

impl Default for QueryConfig {
    fn default() -> Self {
        QueryConfig {
            phase: "verification".to_string(),
            round: None,
            timeout_ms: TIMEOUT_MS,
            rlimit: Some(RLIMIT),
            seed: None,
        }
    }
}

/// STAGE1 B2: one candidate that inference adds to a loop = (candidate ID, expr, string). An item of verify.py `extra`.
pub type ExtraInv = (String, Expr, String);
/// STAGE1 B2: loop number → that loop's candidates (sorted order). If empty, the existing path.
pub type Extra = HashMap<usize, std::rc::Rc<Vec<ExtraInv>>>;

/// verify.py `BudgetExhausted` / `InferenceTimeout`. Python escapes from deep inside `prove` via an exception, but Rust's
/// `prove` returns no value, so it is flagged in `Probe.abort`, later obligations pass without query or recording, and `exec_block` stops.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProbeAbort {
    Budget,
    Timeout,
}

/// verify.py `Probe`: search state of one function (shared by all rounds).
pub struct Probe {
    pub max_queries: usize,
    pub deadline: Instant,
    /// Number of attempts so far (budget counter)
    pub queries: usize,
    /// Candidates that failed this round {ID: (obligation code, attempt status)}
    pub failed: HashMap<String, (String, String)>,
    pub abort: Option<ProbeAbort>,
}

impl Probe {
    pub fn new(max_queries: usize, deadline: Instant) -> Probe {
        Probe {
            max_queries,
            deadline,
            queries: 0,
            failed: HashMap::new(),
            abort: None,
        }
    }
    pub fn begin_round(&mut self) {
        self.failed.clear();
    }
    /// verify.py `Probe.tick`: before an attempt, budget → wall clock → count. If exceeded, sets abort and returns false.
    pub fn tick(&mut self) -> bool {
        if self.queries >= self.max_queries {
            self.abort = Some(ProbeAbort::Budget);
            return false;
        }
        if Instant::now() > self.deadline {
            self.abort = Some(ProbeAbort::Timeout);
            return false;
        }
        self.queries += 1;
        true
    }
}

/// verify.py `walk_loops`: (While, the block containing it, index within the block), in pre-order (statement order, a While before its body,
/// If then → els, Match arm order). Loop number = position in this sequence.
pub fn walk_loops(stmts: &[Stmt]) -> Vec<(&ast::While, &[Stmt], usize)> {
    fn go<'s>(stmts: &'s [Stmt], out: &mut Vec<(&'s ast::While, &'s [Stmt], usize)>) {
        for (i, st) in stmts.iter().enumerate() {
            match st {
                Stmt::ForMap(w) => go(&w.body, out),
                Stmt::While(w) => {
                    out.push((w, stmts, i));
                    go(&w.body, out);
                }
                Stmt::If(x) => {
                    go(&x.then, out);
                    go(&x.els, out);
                }
                Stmt::Match(m) => {
                    for a in &m.arms {
                        go(&a.body, out);
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    go(stmts, &mut out);
    out
}

/// One invariant item of `loop_`: (candidate ID or None, expr, candidate string or None).
type InvRef<'x> = (Option<&'x str>, &'x Expr, Option<&'x str>);

/// Wording inside verify.py `loop`: (domain what, obligation what).
fn inv_what(cid: Option<&str>, text: Option<&str>, phase: &str) -> (String, String) {
    match cid {
        None => (
            format!(
                "variant_field lookups in loop invariant ({}) are defined",
                phase
            ),
            if phase == "entry" {
                "loop invariant on entry".to_string()
            } else {
                "loop invariant preserved".to_string()
            },
        ),
        // LG31: a loop frame clause candidate (id `F{n}#{k}`)
        Some(c) if c.starts_with('F') => {
            let t = text.unwrap_or("");
            (
                format!(
                    "partial operations in loop frame clause `{}` ({}) are defined",
                    t, phase
                ),
                if phase == "entry" {
                    format!("loop frame clause `{}` on entry", t)
                } else {
                    format!("loop frame clause `{}` preserved", t)
                },
            )
        }
        Some(_) => {
            let t = text.unwrap_or("");
            (
                format!(
                    "partial operations in inferred loop invariant `{}` ({}) are defined",
                    t, phase
                ),
                if phase == "entry" {
                    format!("inferred loop invariant `{}` on entry", t)
                } else {
                    format!("inferred loop invariant `{}` preserved", t)
                },
            )
        }
    }
}

/// G6b: the catalog type Vec<i64> (no nominal owner).
fn is_vec_i64(t: &Ty) -> bool {
    let g = t.to_gtype();
    g.owner.is_none() && g == GType::new("vec", vec![GType::i64()])
}

/// verify.py `in_range` (line 168). `x >= I64_MIN` is a comparison with a Python int, so it is not flipped (raw).
pub fn in_range(z: &Z3, x: &Ast) -> Ast {
    in_int_range(z, x, &intwidth::I64)
}

fn in_int_range(z: &Z3, x: &Ast, width: &IntWidth) -> Ast {
    if width.is_char() {
        // P7 (R-6t-4): a Unicode scalar value, the surrogate range excluded
        return z.and(&[
            x.raw_ge(&int_const(z, width.min)),
            x.raw_le(&int_const(z, width.max)),
            z.or(&[
                x.raw_lt(&int_const(z, intwidth::SURROGATE_LO)),
                x.raw_gt(&int_const(z, intwidth::SURROGATE_HI)),
            ]),
        ]);
    }
    z.and(&[
        x.raw_ge(&int_const(z, width.min)),
        x.raw_le(&int_const(z, width.max)),
    ])
}

/// An Int constant for a width bound; `u64`/`usize` max does not fit in i64, so it goes in as a decimal string.
fn int_const(z: &Z3, v: i128) -> Ast {
    match i64::try_from(v) {
        Ok(v) => z.int(v),
        Err(_) => z.int_str(&v.to_string()),
    }
}

fn expr_int_width(ty: Option<&str>) -> &'static IntWidth {
    ty.and_then(intwidth::of).unwrap_or(&intwidth::I64)
}

/// verify.py `_conj` (line 72): None is skipped, one item is returned as is, two or more become And.
pub fn conj(z: &Z3, xs: Vec<Option<Ast>>) -> Option<Ast> {
    let xs: Vec<Ast> = xs.into_iter().flatten().collect();
    match xs.len() {
        0 => None,
        1 => Some(xs[0].clone()),
        _ => Some(z.and(&xs)),
    }
}

/// verify.py `_imp` (line 79).
pub fn imp(c: &Ast, d: Option<Ast>) -> Option<Ast> {
    d.map(|d| c.implies(&d))
}

/// Render an integer literal (sign + decimal string) in Python `str(int)` form: strip a leading `+` and zeros; `-0` becomes `0`.
pub fn norm_int(s: &str) -> String {
    let (neg, rest) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let d = rest.trim_start_matches('0');
    if d.is_empty() {
        "0".to_string()
    } else if neg {
        format!("-{}", d)
    } else {
        d.to_string()
    }
}

// ---------------------------------------------------------------------------------------------
// Expression-shape helpers (verify.py lines 83-132)
// ---------------------------------------------------------------------------------------------

/// The kind of `_partial_here`: None=all, "variant", "other".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PKind {
    All,
    Variant,
    Other,
}

fn is_tag_fn(n: &str) -> bool {
    matches!(n, "some_val" | "ok_val" | "err_val")
}

/// P2: bit builtins evaluated as 64-bit bit-vector operations (verify.py BIT_Z3); later batches add names here.
fn is_bit_z3(n: &str) -> bool {
    matches!(
        n,
        "band" | "bor" | "bxor" | "wrapping_shl" | "ushr" | "wrapping_add" | "wrapping_mul"
    )
}

/// G10 proc A1 (verify.py `_PROC_DOM`): the Process observers with a stream (and index) domain.
fn is_proc_dom(n: &str) -> bool {
    matches!(n, "proc_eof" | "proc_size" | "proc_byte")
}

/// G10 net A1 (verify.py `_NET_DOM`): the Socket observer with an index domain.
fn is_async_dom(n: &str) -> bool {
    matches!(n, "ev_kind" | "ev_eof" | "ev_write_open" | "ev_byte")
}

fn is_net_dom(n: &str) -> bool {
    n == "net_byte"
}

/// verify.py `_partial_here` (line 86).
/// P2 batch 4: the integer literal width argument of load_be / store_be (the checker guarantees 1..=8).
fn lit_width(e: &Expr) -> i64 {
    match e {
        Expr::IntLit(l) => l.value.parse::<i64>().unwrap_or(0),
        _ => 0,
    }
}

/// P18a: an f64 literal or its negation (constant-coefficient arithmetic stays in P18a).
/// P18b: pairwise mono and cast facts per function (RUST_PARITY 18.4); later pairs are dropped (sound).
const FP_PAIR_CAP: usize = 64;

fn fp_constant(e: &Expr) -> bool {
    match e {
        Expr::IntLit(l) => l.ty.as_deref() == Some("f64"),
        Expr::Unary(u) => u.op == "-" && fp_constant(&u.operand),
        _ => false,
    }
}

fn bit_operator(op: &str) -> bool {
    matches!(op, "&" | "|" | "^" | "<<" | ">>")
}

fn shift_factor(e: &Expr) -> Option<i128> {
    let Expr::IntLit(lit) = e else {
        return None;
    };
    let k = lit.value.parse::<u32>().ok()?;
    (k < 64).then(|| 1i128 << k)
}

fn low_mask_modulus(e: &Expr) -> Option<i64> {
    let Expr::IntLit(lit) = e else {
        return None;
    };
    let m = lit.value.parse::<i64>().ok()?.checked_add(1)?;
    ((2..=1i64 << 62).contains(&m) && m & (m - 1) == 0).then_some(m)
}

fn partial_here(e: &Expr, kind: PKind) -> bool {
    match e {
        Expr::Spent(_) => false,
        Expr::VariantField(_) => kind != PKind::Other,
        _ if kind == PKind::Variant => false,
        Expr::Index(_) => true,
        Expr::Binary(b) => {
            matches!(b.op.as_str(), "/" | "%" | "@div" | "@rem") || bit_operator(&b.op)
        }
        Expr::Call(c) => {
            is_tag_fn(&c.name)
                || c.name == "file_byte"
                || is_bit_z3(&c.name)
                || matches!(c.name.as_str(), "load_be" | "load_le")
                || is_proc_dom(&c.name)
                || is_net_dom(&c.name)
                || is_async_dom(&c.name)
                || matches!(
                    c.name.as_str(),
                    "f64" | "f64_clamp" | "div_euclid" | "rem_euclid" | "eq_range" | "subview"
                )
                || contract_narrowing(c).is_some()
                || c.ens_c
        }
        Expr::Quant(q) => q.kind == "max" || q.kind == "min",
        _ => false,
    }
}

/// R-6p-5f (GAPFIX-14b S1f): the target of a narrowing integer cast in a contract (the 64-bit pairs keep the value,
/// R-6p-5), whose domain is the target range.
fn contract_narrowing(c: &pruv_core::ast::Call) -> Option<&'static IntWidth> {
    let target = intwidth::of(&c.name)?;
    // A text index yields a byte widened to i64. Its own domain (including
    // the payload tag and bounds) is checked recursively, even under forall.
    if target.name == "u8" && matches!(c.args.first(), Some(Expr::Index(x)) if text_index(x)) {
        return None;
    }
    let source = expr_int_width(crate::infer::expr_ty(c.args.first()?).map(String::as_str));
    (!source.fits_in(target) && !(source.bits == 64 && target.bits == 64)).then_some(target)
}

fn text_index(x: &ast::Index) -> bool {
    matches!(
        crate::infer::expr_ty(&x.array).map(String::as_str),
        Some("str" | "string" | "boxed_str")
    )
}

/// verify.py `_kids` (line 103).
fn kids(e: &Expr) -> Vec<&Expr> {
    match e {
        Expr::Spent(_) => Vec::new(),
        Expr::Unary(x) => vec![&*x.operand],
        Expr::Binary(x) => vec![&*x.left, &*x.right],
        Expr::Index(x) => vec![&*x.array, &*x.index],
        Expr::Ctor(x) => x.arg.iter().map(|a| &**a).collect(),
        Expr::Quant(x) => vec![&*x.lo, &*x.hi, &*x.body],
        Expr::Call(x) => x.args.iter().collect(),
        Expr::StructLit(x) => x.fields.iter().map(|f| &f.value).collect(),
        Expr::EnumCtor(x) => x.args.iter().collect(),
        Expr::FieldAccess(x) => vec![&*x.base],
        Expr::IsVariant(x) => vec![&*x.value],
        Expr::VariantField(x) => vec![&*x.value],
        _ => Vec::new(),
    }
}

// LG26 (R-6b-3, G-LG25-1): keep UTF-8 quantified facts local to functions that use them.
fn uses_utf8(f: &ast::Function, funcs: &HashMap<String, &ast::Function>) -> bool {
    fn contains(e: &Expr, matches: &impl Fn(&ast::Call) -> bool) -> bool {
        if let Expr::Call(c) = e {
            if matches(c) {
                return true;
            }
        }
        match e {
            Expr::Quant(q) if q.triggers.iter().any(|t| contains(t, matches)) => true,
            Expr::InoutArg(a) => contains(&a.expr, matches),
            _ => kids(e).into_iter().any(|child| contains(child, matches)),
        }
    }

    fn block(stmts: &[Stmt], uses: &impl Fn(&Expr) -> bool) -> bool {
        stmts.iter().any(|stmt| match stmt {
            Stmt::Let(s) => uses(&s.value),
            Stmt::Assign(s) => uses(&s.value),
            Stmt::IndexAssign(s) => uses(&s.index) || uses(&s.value),
            Stmt::FieldAssign(s) => uses(&s.value),
            Stmt::If(s) => uses(&s.cond) || block(&s.then, uses) || block(&s.els, uses),
            Stmt::While(s) => {
                uses(&s.cond)
                    || s.invariants.iter().any(uses)
                    || uses(&s.decreases)
                    || block(&s.body, uses)
            }
            Stmt::ForMap(s) => {
                uses(&s.place) || s.invariants.iter().any(uses) || block(&s.body, uses)
            }
            Stmt::Return(s) => s.value.as_ref().is_some_and(uses),
            Stmt::Assert(s) => uses(&s.cond),
            Stmt::ExprStmt(s) => uses(&s.expr),
            Stmt::Match(s) => uses(&s.scrutinee) || s.arms.iter().any(|a| block(&a.body, uses)),
            Stmt::Par(s) => s.calls.iter().any(uses),
            Stmt::Break(_) | Stmt::Continue(_) => false,
        })
    }

    let predicate = |c: &ast::Call| matches!(c.name.as_str(), "utf8_valid" | "utf8_valid_span");
    let uses = |e: &Expr| {
        contains(e, &|c| {
            predicate(c)
                || matches!(c.name.as_str(), "str_from_utf8" | "str_from_utf8_view")
                || (c.name == "subview"
                    && c.ty.as_deref() == Some("str")
                    && match c.args.first() {
                        Some(Expr::Var(v)) => v.ty.as_deref() == Some("array_u8"),
                        Some(Expr::FieldAccess(v)) => v.ty.as_deref() == Some("array_u8"),
                        _ => false,
                    })
                || funcs.get(&c.name).is_some_and(|callee| {
                    callee
                        .requires
                        .iter()
                        .chain(&callee.ensures)
                        .any(|e| contains(e, &predicate))
                })
        })
    };
    f.requires
        .iter()
        .chain(&f.ensures)
        .chain(&f.decreases)
        .chain(&f.cost)
        .any(&uses)
        || block(&f.body, &uses)
}

/// verify.py `_has_vf` (line 127).
pub fn has_vf(e: &Expr, kind: PKind) -> bool {
    if partial_here(e, kind) {
        return true;
    }
    kids(e).into_iter().any(|c| has_vf(c, kind))
}

fn pos(e: &Expr) -> Pos {
    mk_pos(e.line(), e.col())
}

/// verify.py `_enum_ty`: the instantiated enum type of an is_variant / variant_field scrutinee: the type of the value
/// (already substituted), else the plain enum name.
fn enum_ty(enum_name: &str, v: &Val) -> Ty {
    if let Val::Dt(_, t) = v {
        if t.name() == enum_name {
            return t.clone();
        }
    }
    Ty::User(enum_name.to_string())
}

/// The datatype value of an argument of is_some / some_val / ... and its type (None for any other value).
fn dt_arg(v: &Val) -> R<(&Ast, &Ty)> {
    match v {
        Val::Dt(a, t) => Ok((a, t)),
        _ => Err("expected an Option/Result value".to_string()),
    }
}

/// The active constructor payload type, with an implicit i64 for legacy types.
fn payload_ty(ty: Option<&Ty>, error: bool) -> Ty {
    match ty {
        Some(Ty::Inst(g)) if error => g.result_error().map(Ty::from_gtype).unwrap_or(Ty::I64),
        Some(Ty::Inst(g)) => g.args.first().map(Ty::from_gtype).unwrap_or(Ty::I64),
        _ => Ty::I64,
    }
}

#[derive(Clone, Copy)]
enum Loop<'a> {
    While(&'a ast::While),
    Map(&'a ast::ForMap),
}

fn stmt_pos(s: &Stmt) -> Pos {
    let (l, c) = match s {
        Stmt::Let(x) => (x.line, x.col),
        Stmt::Assign(x) => (x.line, x.col),
        Stmt::IndexAssign(x) => (x.line, x.col),
        Stmt::If(x) => (x.line, x.col),
        Stmt::While(x) => (x.line, x.col),
        Stmt::ForMap(x) => (x.line, x.col),
        Stmt::Return(x) => (x.line, x.col),
        Stmt::Assert(x) => (x.line, x.col),
        Stmt::Par(x) => (x.line, x.col),
        Stmt::ExprStmt(x) => (x.line, x.col),
        Stmt::FieldAssign(x) => (x.line, x.col),
        Stmt::Match(x) => (x.line, x.col),
        Stmt::Break(x) | Stmt::Continue(x) => (x.line, x.col),
    };
    mk_pos(l, c)
}

/// verify.py `assigned` (line 671): assigned names (Let excluded). A name-ordered set, so havoc iteration is in sorted order.
pub fn assigned(stmts: &[Stmt], out: &mut BTreeSet<String>) {
    for st in stmts {
        match st {
            Stmt::Assign(a) => {
                out.insert(a.name.clone());
            }
            Stmt::IndexAssign(a) => {
                out.insert(a.name.clone());
            }
            Stmt::FieldAssign(a) => {
                out.insert(a.name.clone());
            }
            Stmt::If(i) => {
                assigned(&i.then, out);
                assigned(&i.els, out);
            }
            Stmt::While(w) => assigned(&w.body, out),
            Stmt::ForMap(w) => assigned(&w.body, out),
            Stmt::Match(m) => {
                if m.mutable_option || m.borrow && m.arms.iter().any(|a| a.enum_name.is_some()) {
                    if let Expr::Var(v) = &m.scrutinee {
                        out.insert(v.name.clone());
                    }
                }
                for a in &m.arms {
                    assigned(&a.body, out);
                }
            }
            _ => {}
        }
    }
}

/// SD47-R27-4: the places an expression reads, as (variable, field path). A read through field selections only
/// (`h.pl`, `h.pl[i]`, `h.a.b`) names that path; any other use of a variable (bare, call argument, `old(x)`) names it
/// with the empty path, meaning the whole value.
fn expr_names(e: &Expr, out: &mut BTreeSet<(String, Vec<String>)>) {
    match e {
        Expr::Var(v) => {
            out.insert((v.name.clone(), Vec::new()));
        }
        Expr::Move(m) => {
            out.insert((m.name.clone(), m.fields.clone()));
        }
        Expr::Spent(_) => {
            out.insert(("spent".to_string(), Vec::new()));
        }
        Expr::FieldAccess(f) => {
            let mut path = vec![f.field.clone()];
            let mut base = f.base.as_ref();
            while let Expr::FieldAccess(g) = base {
                path.push(g.field.clone());
                base = &g.base;
            }
            if let Expr::Var(v) = base {
                path.reverse();
                out.insert((v.name.clone(), path));
            } else {
                expr_names(base, out);
            }
        }
        // a borrowed place (`inout h.pl`) counts its whole root, like a place binding
        Expr::InoutArg(a) => {
            let mut inner = BTreeSet::new();
            expr_names(&a.expr, &mut inner);
            out.extend(inner.into_iter().map(|(n, _)| (n, Vec::new())));
        }
        Expr::Call(c) => {
            if let Some((param, _)) = &c.old {
                out.insert((old_key(param), Vec::new()));
                out.insert((param.clone(), Vec::new()));
            }
            for a in &c.args {
                expr_names(a, out);
            }
        }
        Expr::Quant(q) => {
            expr_names(&q.lo, out);
            expr_names(&q.hi, out);
            expr_names(&q.body, out);
            for t in &q.triggers {
                expr_names(t, out);
            }
        }
        _ => {
            for k in kids(e) {
                expr_names(k, out);
            }
        }
    }
}

/// SD47-R27-2: every place a block reads or writes (`expr_names`); a written variable is named whole.
fn block_names(stmts: &[Stmt], out: &mut BTreeSet<(String, Vec<String>)>) {
    for s in stmts {
        match s {
            Stmt::Par(p) => p.calls.iter().for_each(|e| expr_names(e, out)),
            Stmt::Let(l) => {
                out.insert((l.name.clone(), Vec::new()));
                expr_names(&l.value, out);
            }
            Stmt::Assign(a) => {
                out.insert((a.name.clone(), Vec::new()));
                expr_names(&a.value, out);
            }
            Stmt::IndexAssign(a) => {
                out.insert((a.name.clone(), Vec::new()));
                expr_names(&a.index, out);
                expr_names(&a.value, out);
            }
            Stmt::FieldAssign(a) => {
                out.insert((a.name.clone(), Vec::new()));
                expr_names(&a.value, out);
            }
            Stmt::If(i) => {
                expr_names(&i.cond, out);
                block_names(&i.then, out);
                block_names(&i.els, out);
            }
            Stmt::While(w) => {
                expr_names(&w.cond, out);
                w.invariants.iter().for_each(|e| expr_names(e, out));
                expr_names(&w.decreases, out);
                block_names(&w.body, out);
            }
            Stmt::ForMap(w) => {
                expr_names(&w.place, out);
                w.invariants.iter().for_each(|e| expr_names(e, out));
                block_names(&w.body, out);
            }
            Stmt::Return(r) => r.value.iter().for_each(|e| expr_names(e, out)),
            Stmt::Assert(a) => expr_names(&a.cond, out),
            Stmt::ExprStmt(x) => expr_names(&x.expr, out),
            Stmt::Match(m) => {
                expr_names(&m.scrutinee, out);
                for a in &m.arms {
                    block_names(&a.body, out);
                }
                block_names(&m.els, out);
            }
            Stmt::Break(_) | Stmt::Continue(_) => {}
        }
    }
}

/// Names of the whole-array inout operands throughout an expression.
fn inout_ops(e: &Expr, out: &mut BTreeSet<String>, select: &impl Fn(&ast::Call, usize) -> bool) {
    if let Expr::Call(c) = e {
        for (i, a) in c.args.iter().enumerate() {
            if !select(c, i) {
                continue;
            }
            if let Expr::InoutArg(ia) = a {
                let mut place = ia.expr.as_ref();
                // L-gaps 8 (P10-M1): `inout v[i]` of swap/replace writes the array v
                if let Expr::Index(ix) = place {
                    place = &ix.array;
                }
                while let Expr::FieldAccess(f) = place {
                    place = &f.base;
                }
                if let Expr::Var(v) = place {
                    out.insert(v.name.clone());
                }
            }
        }
    }
    for child in kids(e) {
        inout_ops(child, out, select);
    }
}

fn place_expr_root(place: &Expr) -> Option<&str> {
    match place {
        Expr::Var(v) => Some(&v.name),
        Expr::FieldAccess(f) => place_expr_root(&f.base),
        Expr::Index(i) => place_expr_root(&i.array),
        Expr::Call(c) if ast::PlaceIf::matches(c) => place_expr_root(&c.args[1]),
        _ => None,
    }
}

fn stmt_blocks(stmt: &Stmt) -> Vec<&[Stmt]> {
    match stmt {
        Stmt::If(s) => vec![&s.then, &s.els],
        Stmt::While(s) => vec![&s.body],
        Stmt::ForMap(s) => vec![&s.body],
        Stmt::Match(s) => s.arms.iter().map(|arm| arm.body.as_slice()).collect(),
        _ => Vec::new(),
    }
}

fn store_paths<'a>(stmts: &'a [Stmt], out: &mut HashMap<&'a str, Vec<&'a [String]>>) {
    for stmt in stmts {
        let place = match stmt {
            Stmt::Assign(s) => Some((s.name.as_str(), &[][..])),
            Stmt::FieldAssign(s) => Some((s.name.as_str(), s.fields.as_slice())),
            Stmt::IndexAssign(s) => Some((s.name.as_str(), s.fields.as_slice())),
            _ => None,
        };
        if let Some((root, path)) = place {
            out.entry(root).or_default().push(path);
        }
        for block in stmt_blocks(stmt) {
            store_paths(block, out);
        }
    }
}

fn place_aliases(stmts: &[Stmt], out: &mut HashMap<String, BTreeSet<(String, bool)>>) {
    for stmt in stmts {
        if let Stmt::Let(l) = stmt {
            if let Expr::InoutArg(arg) = &l.value {
                if let Some(root) = place_expr_root(&arg.expr) {
                    out.entry(l.name.clone())
                        .or_default()
                        .insert((root.to_string(), whole_place_expr(&arg.expr)));
                }
            }
        }
        for block in stmt_blocks(stmt) {
            place_aliases(block, out);
        }
    }
}

fn whole_place_expr(place: &Expr) -> bool {
    match place {
        Expr::Var(_) => true,
        Expr::Call(c) if ast::PlaceIf::matches(c) => c.args[1..].iter().all(whole_place_expr),
        _ => false,
    }
}

fn call_writes(
    stmts: &[Stmt],
    out: &mut BTreeSet<String>,
    select: &impl Fn(&ast::Call, usize) -> bool,
) {
    for st in stmts {
        match st {
            Stmt::Let(x) => inout_ops(&x.value, out, select),
            Stmt::Assign(x) => inout_ops(&x.value, out, select),
            Stmt::Return(x) => {
                if let Some(v) = &x.value {
                    inout_ops(v, out, select);
                }
            }
            Stmt::Par(x) => {
                for c in &x.calls {
                    inout_ops(c, out, select);
                }
            }
            Stmt::ExprStmt(x) => inout_ops(&x.expr, out, select),
            Stmt::If(x) => {
                inout_ops(&x.cond, out, select);
                call_writes(&x.then, out, select);
                call_writes(&x.els, out, select);
            }
            Stmt::While(x) => call_writes(&x.body, out, select),
            Stmt::ForMap(x) => call_writes(&x.body, out, select),
            Stmt::Match(m) => {
                inout_ops(&m.scrutinee, out, select);
                for a in &m.arms {
                    call_writes(&a.body, out, select);
                }
            }
            Stmt::FieldAssign(x) => inout_ops(&x.value, out, select),
            Stmt::IndexAssign(x) => {
                inout_ops(&x.index, out, select);
                inout_ops(&x.value, out, select);
            }
            Stmt::Assert(_) | Stmt::Break(_) | Stmt::Continue(_) => {}
        }
    }
}

/// verify.py `whole_assigned` (G5 A1): names that a whole-variable assignment in stmts can replace (nested blocks included).
fn whole_assigned(stmts: &[Stmt], out: &mut BTreeSet<String>) {
    pruv_core::check::walk_assignments(stmts, &mut |name, path| {
        if path.is_empty() {
            out.insert(name.to_string());
        }
    });
}

// ---------------------------------------------------------------------------------------------
// Values, environment, state
// ---------------------------------------------------------------------------------------------

#[derive(Clone)]
pub struct Arr {
    pub a: Ast,
    pub n: Ast,
    pub name: String,
    pub elem: Elem,
    /// G3: the element type of an array of abstract elements (`elem == Elem::Abs`), None otherwise.
    pub ety: Option<GType>,
    /// The fixed-array type of this value, including its concrete or symbolic length.
    pub fix: Option<GType>,
}

impl Arr {
    /// Pure assembly (does not touch the fresh counter).
    pub fn new(a: Ast, n: Ast, name: String, elem: Elem) -> Arr {
        Arr {
            a,
            n,
            name,
            elem,
            ety: None,
            fix: None,
        }
    }
    /// An array whose elements have the abstract type `ety` (a type parameter).
    pub fn abs(a: Ast, n: Ast, name: String, ety: GType) -> Arr {
        Arr {
            a,
            n,
            name,
            elem: Elem::Abs,
            ety: Some(ety),
            fix: None,
        }
    }
    /// A new array value of the same element type (mk_arr(.., arr.elem)).
    pub fn like(&self, a: Ast, n: Ast, name: &str) -> Arr {
        Arr {
            a,
            n,
            name: name.to_string(),
            elem: self.elem,
            ety: self.ety.clone(),
            fix: self.fix.clone(),
        }
    }
    /// The Pruv type of an element read from an abstract array.
    pub fn elem_ty(&self) -> Ty {
        match &self.ety {
            Some(g) => Ty::from_gtype(g),
            None => Ty::I64,
        }
    }
    /// The array type of this value (to make a fresh one of the same shape).
    pub fn array_ty(&self) -> Ty {
        if let Some(f) = &self.fix {
            return Ty::Inst(f.clone());
        }
        match &self.ety {
            Some(g) => Ty::GArray(g.clone()),
            None => Ty::Array(self.elem),
        }
    }
}

/// G6 A1 (verify.py `Map`, G6_SPEC 11.2): a HashMap<K, V> value: membership `d: Array(Sort(K), Bool)`, payload
/// `a: Array(Sort(K), Sort(V))`, size `n`. `kty`/`vty` are the Pruv key/value types.
#[derive(Clone)]
pub struct MapV {
    pub d: Ast,
    pub a: Ast,
    pub n: Ast,
    pub name: String,
    pub kty: GType,
    pub vty: GType,
}

/// G6 A1: the array value of a `Vec<e>` (verify.py `mk_arr(.., elem)`): i64 / bool elements use the legacy kinds, every other
/// element type (an abstract parameter, an Option, a struct, ...) is `Elem::Abs` with the element type kept in `ety`.
fn coll_arr(a: Ast, n: Ast, base: &str, e: &GType) -> Arr {
    if *e == GType::i64() {
        Arr::new(a, n, base.to_string(), Elem::I64)
    } else if *e == GType::bool() {
        Arr::new(a, n, base.to_string(), Elem::Bool)
    } else {
        Arr::abs(a, n, base.to_string(), e.clone())
    }
}

/// G10: independent status fields and a String-shaped byte buffer.
#[derive(Clone)]
pub struct FileV {
    pub ok: Ast,
    pub readable: Ast,
    pub writable: Ast,
    pub buf: Arr,
}

/// G10 proc A1 (verify.py `Process`, G10_PROC_SPEC 4.1): the public state of a Process only. `out` / `err` are the public
/// stdout / stderr buffers as U8 arrays (size, byte map). The child, PID, descriptors, queues and reader timing are not modeled.
#[derive(Clone)]
pub struct ProcV {
    pub error: Ast,
    pub stdin_open: Ast,
    pub stdout_eof: Ast,
    pub stderr_eof: Ast,
    pub out: Arr,
    pub err: Arr,
}

/// G10 net A1 (verify.py `Socket`, G10_NET_SPEC 4.1): the public state of a Socket only. `buf` is the public buffer as a
/// U8 array (length, byte map). The descriptor, peer, address and kernel buffers are not modeled.
#[derive(Clone)]
pub struct SockV {
    pub error: Ast,
    pub write_open: Ast,
    pub eof: Ast,
    pub buf: Arr,
}

/// G10 net A1 (verify.py `Listener`, G10_NET_SPEC 4.1): `{error: Int, port: Int}`.
#[derive(Clone)]
pub struct LisV {
    pub error: Ast,
    pub port: Ast,
}

#[derive(Clone)]
pub struct LoopV {
    pub error: Ast,
    pub cap: Ast,
    pub count: Ast,
    pub last: Ast,
    pub ev_slot: Ast,
    pub ev_kind_: Ast,
    pub exit: Ast,
    pub kind: Ast,
    pub eof: Ast,
    pub write_open: Ast,
    pub buf: Arr,
    /// R-6r-4a: the monotonic millisecond reading stored by the last update (`ev_now_ms`)
    pub now: Ast,
}

/// Environment value. verify.py distinguishes Int/Bool/Datatype by the z3 expression's sort, but here they are carried as tags.
#[derive(Clone)]
pub enum Val {
    File(FileV),
    /// G10 proc A1: a Process record.
    Proc(ProcV),
    /// G10 net A1: a Socket record.
    Sock(SockV),
    /// G10 net A1: a Listener record.
    Lis(LisV),
    Loop(LoopV),
    /// G10 proc A1: a ProcessArgs value is its argument count only.
    PArgs(Ast),
    Int(Ast),
    Bool(Ast),
    /// P18a: an f64 value, a z3 Float64 term (NaN, infinities and both zeros included; never a real).
    Fp(Ast),
    /// An Opt/Res/user struct/enum value and its Pruv type (= `Model.type_of`).
    Dt(Ast, Ty),
    Arr(Arr),
    /// G6 A1: a HashMap value.
    Map(MapV),
    /// Python `None` (print, unit function call).
    Unit,
}

impl Val {
    pub fn ast(&self) -> &Ast {
        match self {
            Val::Int(a) | Val::Bool(a) | Val::Fp(a) | Val::Dt(a, _) => a,
            Val::Arr(_)
            | Val::Map(_)
            | Val::File(_)
            | Val::Proc(_)
            | Val::Sock(_)
            | Val::Lis(_)
            | Val::Loop(_)
            | Val::PArgs(_)
            | Val::Unit => {
                panic!("value has no single ast")
            }
        }
    }
    pub fn arr(&self) -> &Arr {
        match self {
            Val::Arr(a) => a,
            _ => panic!("not an array"),
        }
    }
    pub fn try_ast(&self) -> R<&Ast> {
        match self {
            Val::Int(a) | Val::Bool(a) | Val::Fp(a) | Val::Dt(a, _) => Ok(a),
            Val::Arr(_) => Err("expected a z3 value, got an array".to_string()),
            Val::File(_) => Err("expected a z3 value, got a file".to_string()),
            Val::Proc(_) => Err("expected a z3 value, got a process".to_string()),
            Val::Sock(_) => Err("expected a z3 value, got a socket".to_string()),
            Val::Loop(_) => Err("expected a z3 value, got a loop".into()),
            Val::Lis(_) => Err("expected a z3 value, got a listener".to_string()),
            Val::PArgs(_) => Err("expected a z3 value, got process args".to_string()),
            Val::Map(_) => Err("expected a z3 value, got a map".to_string()),
            Val::Unit => Err("expected a z3 value, got None".to_string()),
        }
    }
    pub fn try_proc(&self) -> R<&ProcV> {
        match self {
            Val::Proc(p) => Ok(p),
            _ => Err("expected a process".into()),
        }
    }
    pub fn try_sock(&self) -> R<&SockV> {
        match self {
            Val::Sock(p) => Ok(p),
            _ => Err("expected a socket".into()),
        }
    }
    pub fn try_loop(&self) -> R<&LoopV> {
        match self {
            Val::Loop(p) => Ok(p),
            _ => Err("expected a loop".into()),
        }
    }
    pub fn try_lis(&self) -> R<&LisV> {
        match self {
            Val::Lis(p) => Ok(p),
            _ => Err("expected a listener".into()),
        }
    }
    pub fn try_pargs(&self) -> R<&Ast> {
        match self {
            Val::PArgs(a) => Ok(a),
            _ => Err("expected process args".into()),
        }
    }
    pub fn try_file(&self) -> R<&FileV> {
        match self {
            Val::File(f) => Ok(f),
            _ => Err("expected a file".into()),
        }
    }
    pub fn try_map(&self) -> R<&MapV> {
        match self {
            Val::Map(m) => Ok(m),
            _ => Err("expected a map".to_string()),
        }
    }
    pub fn try_arr(&self) -> R<&Arr> {
        match self {
            Val::Arr(a) => Ok(a),
            _ => Err("expected an array".to_string()),
        }
    }
    /// P18a-2 (RUST_PARITY §16.2): an element read from an abstract-element array; an f64 element is an FP value.
    pub fn abs_elem(a: Ast, ty: Ty) -> Val {
        // GAPFIX-7 R-6p-23: a wide integer element (`Vec<usize>`) is an integer value
        if matches!(ty, Ty::Narrow(_)) {
            return Val::Int(a);
        }
        if ty == Ty::F64 {
            Val::Fp(a)
        } else {
            Val::Dt(a, ty)
        }
    }
    /// The value tag of accessor result `a` whose field type is `ty` (the same classification as Python, which distinguishes by z3 sort).
    pub fn from_field(ty: &Ty, a: Ast) -> R<Val> {
        match ty {
            Ty::I64 | Ty::Narrow(_) => Ok(Val::Int(a)),
            Ty::Bool => Ok(Val::Bool(a)),
            Ty::F64 => Ok(Val::Fp(a)),
            Ty::Opt | Ty::Res | Ty::User(_) | Ty::Param(_) | Ty::Inst(_) => {
                Ok(Val::Dt(a, ty.clone()))
            }
            Ty::Array(_) | Ty::GArray(_) | Ty::Str | Ty::Unit => Err(format!("'{}'", ty.name())),
        }
    }
}

/// An environment that preserves insertion order (Python dict).
#[derive(Clone, Default)]
pub struct Env(pub Vec<(String, Val)>);

impl Env {
    pub fn get(&self, name: &str) -> &Val {
        self.try_get(name)
            .unwrap_or_else(|| panic!("unbound variable {name}"))
    }
    pub fn try_get(&self, name: &str) -> Option<&Val> {
        self.0.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }
    /// dict assignment: if already present, replace only the value, keeping its position.
    pub fn set(&mut self, name: &str, v: Val) {
        if let Some(e) = self.0.iter_mut().find(|(k, _)| k == name) {
            e.1 = v;
        } else {
            self.0.push((name.to_string(), v));
        }
    }
    /// `del env[name]`.
    pub fn remove(&mut self, name: &str) {
        self.0.retain(|(k, _)| k != name);
    }
    pub fn contains(&self, name: &str) -> bool {
        self.0.iter().any(|(k, _)| k == name)
    }
}

// A place with its index and condition operands frozen at binding time.
enum Place {
    Root(String),
    Field(Box<Place>, String),
    Index(Box<Place>, Ast),
    If(Ast, Box<Place>, Box<Place>),
}

impl Place {
    fn footprint(&self) -> Vec<&str> {
        match self {
            Self::Root(_) => Vec::new(),
            Self::Field(base, field) => {
                let mut path = base.footprint();
                path.push(field);
                path
            }
            Self::Index(base, _) => base.footprint(),
            Self::If(_, a, b) => a
                .footprint()
                .into_iter()
                .zip(b.footprint())
                .take_while(|(x, y)| x == y)
                .map(|(x, _)| x)
                .collect(),
        }
    }

    fn is_whole(&self) -> bool {
        match self {
            Self::Root(_) => true,
            Self::If(_, a, b) => a.is_whole() && b.is_whole(),
            _ => false,
        }
    }

    fn root(&self) -> &str {
        match self {
            Self::Root(name) => name,
            Self::Field(base, _) | Self::Index(base, _) | Self::If(_, base, _) => base.root(),
        }
    }
}

struct LivePlace {
    name: String,
    place: Place,
    order: usize,
    ty: Ty,
}

type LivePlaces = std::rc::Rc<HashMap<String, std::rc::Rc<LivePlace>>>;

#[derive(Clone)]
pub struct State {
    pub env: Env,
    pub pc: Vec<Ast>,
    places: LivePlaces,
    // Int values share a Z3 sort. Only narrow bindings need a separate width for havoc.
    narrow_bindings: Option<std::rc::Rc<HashMap<String, Ty>>>,
    /// G9 A1 (verify.py `State.obs`): ids of the recursive-value facts already in `pc` (immutable, shared by forks).
    pub obs: std::rc::Rc<HashSet<u32>>,
    /// P13o (verify.py `State.rev`): names of the opaque functions revealed on this path.
    pub rev: std::rc::Rc<BTreeSet<String>>,
    // A plain reveal on only some surviving exits still applies to
    // occurrences first seen after the join, under the exit selector.
    rev_when: std::rc::Rc<BTreeMap<String, Ast>>,
    /// P13o (verify.py `State.apps`): (function, application term, argument values, guard, enclosing quantifier
    /// constants) met on this path, in order.
    pub apps: std::rc::Rc<Vec<(String, Ast, Vec<Val>, Vec<Ast>, Vec<Ast>)>>,
    /// LG30 (G-LG29-1): (application id, guard ids) of every occurrence in `apps`.
    pub app_ids: std::rc::Rc<HashSet<(u32, Vec<u32>)>>,
    /// R-6o-8: the functions revealed by a `reveal .. in { }` block still open on this path: name -> (the block's
    /// position, ids of the pc facts its equations pushed). The block's end drops those facts and the reveal.
    pub rev_scoped: std::rc::Rc<BTreeMap<String, ((i64, i64), Vec<u32>)>>,
    /// R-6o-8 (SD-LANG-11): ids of the facts this path pushed for functions revealed outside any open block; a
    /// block's end keeps them (per path, so a plain `reveal` on another branch does not keep a block's fact)
    pub unscoped: std::rc::Rc<HashSet<u32>>,
    /// SD-LANG-21 (SD25-G2, R-8-3): (arithmetic term, named constant) of each immutable integer `let` on this path. A
    /// query the solver gives up on is asked once more with each term replaced by its constant (plus the defining
    /// equation), so a trigger such as `a[6 * t + 3]` matches `a[6 * v + 3]` for `let v = j + 1;`.
    pub lets: std::rc::Rc<Vec<(Ast, Ast)>>,
}

impl State {
    /// A fresh state (empty `obs`).
    pub fn new(env: Env, pc: Vec<Ast>) -> State {
        State {
            env,
            pc,
            places: LivePlaces::default(),
            narrow_bindings: None,
            obs: std::rc::Rc::new(HashSet::new()),
            rev: std::rc::Rc::new(BTreeSet::new()),
            rev_when: Default::default(),
            apps: std::rc::Rc::new(Vec::new()),
            app_ids: std::rc::Rc::new(HashSet::new()),
            rev_scoped: std::rc::Rc::new(BTreeMap::new()),
            unscoped: std::rc::Rc::new(HashSet::new()),
            lets: std::rc::Rc::new(Vec::new()),
        }
    }

    fn record_binding_type(&mut self, name: &str, ty: &str) {
        if intwidth::is_narrow(ty) {
            let widths = self.narrow_bindings.get_or_insert_with(Default::default);
            std::rc::Rc::make_mut(widths).insert(name.to_string(), Ty::from_name(ty));
        } else if let Some(widths) = &mut self.narrow_bindings {
            if widths.contains_key(name) {
                std::rc::Rc::make_mut(widths).remove(name);
            }
        }
    }

    fn ordered_places(&self) -> Vec<std::rc::Rc<LivePlace>> {
        // Loop framing emits facts in binding order.
        let mut bindings: Vec<_> = self.places.values().cloned().collect();
        bindings.sort_unstable_by_key(|binding| binding.order);
        bindings
    }

    /// verify.py `State.fork` (line 146).
    pub fn fork(&self, extra: Option<Ast>) -> State {
        let mut pc = self.pc.clone();
        if let Some(e) = extra {
            pc.push(e);
        }
        State {
            env: self.env.clone(),
            pc,
            places: self.places.clone(),
            narrow_bindings: self.narrow_bindings.clone(),
            obs: std::rc::Rc::clone(&self.obs),
            rev: std::rc::Rc::clone(&self.rev),
            rev_when: self.rev_when.clone(),
            apps: std::rc::Rc::clone(&self.apps),
            app_ids: std::rc::Rc::clone(&self.app_ids),
            rev_scoped: std::rc::Rc::clone(&self.rev_scoped),
            unscoped: std::rc::Rc::clone(&self.unscoped),
            lets: std::rc::Rc::clone(&self.lets),
        }
    }
}

/// P13o (verify.py `_opq_parts`): the argument encodings of an opaque application: an array is its contents and its length.
fn opq_parts(args: &[Val]) -> R<Vec<Ast>> {
    let mut out = Vec::new();
    for a in args {
        match a {
            Val::Arr(x) => {
                out.push(x.a.clone());
                out.push(x.n.clone());
            }
            Val::Map(m) => {
                out.push(m.d.clone());
                out.push(m.a.clone());
                out.push(m.n.clone());
            }
            v => out.push(v.try_ast()?.clone()),
        }
    }
    Ok(out)
}

/// P13o: the argument values of a call, read back from the callee environment in parameter order.
fn args_of(cenv: &Env, f: &ast::Function) -> Vec<Val> {
    f.params.iter().map(|p| cenv.get(&p.name).clone()).collect()
}

/// verify.py `_expr_text`: source-like text of a contract expression (used to name measures in messages).
pub(crate) fn expr_text(e: &Expr) -> String {
    match e {
        Expr::Spent(_) => "spent".to_string(),
        Expr::IntLit(x) => norm_int(&x.value),
        Expr::BoolLit(x) => (if x.value { "true" } else { "false" }).to_string(),
        Expr::Var(x) => x.name.clone(),
        Expr::Unary(x) => format!("{}{}", x.op, expr_text(&x.operand)),
        Expr::Binary(x) => {
            let side = |y: &Expr| -> String {
                if matches!(y, Expr::Binary(_)) {
                    format!("({})", expr_text(y))
                } else {
                    expr_text(y)
                }
            };
            format!("{} {} {}", side(&x.left), x.op, side(&x.right))
        }
        Expr::Call(x) => format!(
            "{}({})",
            x.name,
            x.args.iter().map(expr_text).collect::<Vec<_>>().join(", ")
        ),
        Expr::Index(x) => format!("{}[{}]", expr_text(&x.array), expr_text(&x.index)),
        Expr::FieldAccess(x) => format!("{}.{}", expr_text(&x.base), x.field),
        Expr::Ctor(x) => match &x.arg {
            None => x.name.clone(),
            Some(a) => format!("{}({})", x.name, expr_text(a)),
        },
        Expr::Quant(x) => format!(
            "{}({} in {}..{}: {})",
            x.kind,
            x.var,
            expr_text(&x.lo),
            expr_text(&x.hi),
            expr_text(&x.body)
        ),
        Expr::IsVariant(x) => format!(
            "is_variant({}, {}::{})",
            expr_text(&x.value),
            x.enum_name,
            x.variant
        ),
        Expr::VariantField(x) => format!(
            "variant_field({}, {}::{}, {})",
            expr_text(&x.value),
            x.enum_name,
            x.variant,
            x.field
        ),
        _ => "...".to_string(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arith {
    Add,
    Sub,
    Mul,
}

// ---------------------------------------------------------------------------------------------
// FnVerifier
// ---------------------------------------------------------------------------------------------

struct SkipLinks {
    binder: Ast,
    reads: Vec<Ast>,
    range: Ast,
}

/// Only a top-level conjunct supplies a lower bound throughout the range.
fn collect_skip_links(body: &Ast, binder: &Ast, reads: &mut Vec<Ast>) {
    match body.decl_name().as_deref() {
        Some("and") => {
            for conjunct in body.children() {
                collect_skip_links(&conjunct, binder, reads);
            }
        }
        Some("<") => {
            if let [left, read] = body.children().as_slice() {
                if left.id() == binder.id()
                    && read.decl_name().as_deref() == Some("select")
                    && strided_index_point(&read.children()[1])
                        .is_some_and(|p| p.id() == binder.id())
                {
                    reads.push(read.clone());
                }
            }
        }
        _ => {}
    }
}

/// Recognize k * v + c before solver normalization distributes the product.
fn strided_index_point(index: &Ast) -> Option<Ast> {
    let terms = index.children();
    let [product, offset] = terms.as_slice() else {
        return None;
    };
    if index.decl_name().as_deref() != Some("+")
        || !offset.is_numeral()
        || product.decl_name().as_deref() != Some("*")
    {
        return None;
    }
    match product.children().as_slice() {
        [stride, point] if stride.is_numeral() => Some(point.clone()),
        _ => None,
    }
}

#[derive(Clone)]
enum WriteBack {
    SomeRecord(String, Ty, String),
    Collection(Expr, Val, Ast, String),
    Variant(String, Ty, String, Vec<Ast>, Vec<(usize, String, Ty)>),
}

/// Immutable program facts. Solver declarations and path state stay local to each attempt.
#[derive(Default)]
struct ProgramAnalysis<'p> {
    funcs: HashMap<String, &'p ast::Function>,
    sort_keys: HashSet<String>,
    resize_params: HashSet<(String, usize)>,
    struct_len_changes: LenChanges,
    inv_decls: Rc<HashMap<String, &'p ast::TypeDecl>>,
    scc_id: HashMap<String, usize>,
}

/// Frame selection needs only the type table. Build the remaining facts at the
/// first verifier construction, inside the inference deadline when applicable.
pub(crate) struct ProgramInput<'p> {
    prog: &'p ast::Program,
    inv_decls: OnceCell<Rc<HashMap<String, &'p ast::TypeDecl>>>,
    analysis: OnceCell<Rc<ProgramAnalysis<'p>>>,
}

impl<'p> ProgramInput<'p> {
    pub(crate) fn new(prog: &'p ast::Program) -> Self {
        Self {
            prog,
            inv_decls: OnceCell::new(),
            analysis: OnceCell::new(),
        }
    }

    pub(crate) fn inv_decls(&self) -> &Rc<HashMap<String, &'p ast::TypeDecl>> {
        self.inv_decls
            .get_or_init(|| Rc::new(inv_decl_table(self.prog)))
    }

    fn collect(&self) -> Rc<ProgramAnalysis<'p>> {
        let prog = self.prog;
        let mut v = ProgramAnalysis {
            inv_decls: self.inv_decls().clone(),
            ..Default::default()
        };
        for g in &prog.functions {
            v.funcs.insert(g.name.clone(), g);
            use pruv_core::foreign_shim::{walk_stmts, Node};
            walk_stmts(&g.body, &mut |node| {
                if let Node::Expr(Expr::Call(c)) = node {
                    if matches!(
                        c.name.as_str(),
                        "vec_sort_by_key" | "vec_sort_unstable_by_key"
                    ) {
                        if let Some(Expr::Var(key)) = c.args.get(1) {
                            v.sort_keys.insert(key.name.clone());
                        }
                    }
                }
            });
        }
        v.resize_params = pruv_core::check::length_changing_params(prog);
        v.struct_len_changes = struct_len_changes(prog, &v.resize_params);
        // G9 A1: function SCCs (Program.g9)
        if let Some(meta) = &prog.g9 {
            for (i, names) in meta.fn_sccs.iter().enumerate() {
                for n in names {
                    v.scc_id.insert(n.clone(), i);
                }
            }
        }
        Rc::new(v)
    }
}

/// Reused by inference, frame retries and final verification of the same function.
pub(crate) struct FnInput<'a, 'p> {
    pub(crate) f: &'p ast::Function,
    program: &'a ProgramInput<'p>,
    utf8_aware: OnceCell<bool>,
}

impl<'a, 'p> FnInput<'a, 'p> {
    pub(crate) fn new(f: &'p ast::Function, program: &'a ProgramInput<'p>) -> Self {
        Self {
            f,
            program,
            utf8_aware: OnceCell::new(),
        }
    }
}

/// verify.py `FnVerifier` (line 189). One per function; `k`/`seen`/`aggs`/`lemmas` are per function.
pub struct FnVerifier<'a> {
    program: Rc<ProgramAnalysis<'a>>,
    utf8_aware: bool,
    pub z: Z3,
    pub prelude: &'a Prelude,
    pub model: &'a Model,
    pub trace: &'a mut Trace,
    pub fname: String,
    /// The position of the value of `buf = resize(buf, ..)` on an inout lent buffer (Python `Call.resize_scratch`).
    scratch_resize: Option<Pos>,
    /// R-6-5: inside a ghost initializer, which both backends erase: calls spend no cost.
    in_ghost: bool,
    /// `s.k`
    pub k: u32,
    pub(crate) seen: HashSet<(u32, u32, String, Option<String>)>,
    pub qstack: Vec<Ast>,
    /// P13o: opaque function name -> its uninterpreted symbol `opq!F`.
    pub(crate) opq_fns: HashMap<String, FuncDecl>,
    /// R-6-2h (GAPFIX-14b S5): loop or recursive function name -> its ensures-symbol `ens!F`.
    ens_fns: HashMap<String, FuncDecl>,
    sort_key_fns: HashMap<String, FuncDecl>,
    /// L-gaps 24 (R-6o-5): the opaque functions whose revealed body (an equation pushed by `opq_occ`) reads an
    /// aggregate; a goal applying one of them while it is revealed starts at the lemma stage, as an aggregate goal
    pub(crate) opq_agg: HashSet<String>,
    /// 4.4k-VS (R-6g9-13): array sort -> `S(a, k)`, the length sum of the first `k` views of a view list (used only
    /// for a list term under a quantifier)
    view_sums: HashMap<String, FuncDecl>,
    /// LG7-SR: list term id -> (the term, kept alive so its id is not reused; `S_t(k)`), an `Int -> Int` view sum
    /// per closed list term. An uninterpreted function over the list array would need z3 to build a model of a
    /// function on arrays whose elements hold `subview` lambdas over a parameter, which ends in `incomplete (theory
    /// array)` or the timeout instead of a counterexample.
    view_term_sums: HashMap<u32, (Ast, FuncDecl)>,
    /// L-gaps 18 (4.4zc-WL): Int term id of a `load_le`/`load_be` or bit builtin result in code -> (the term, kept
    /// alive so its id is not reused; its 64-bit pattern as a bit-vector; the facts that tie fresh byte bit-vectors to
    /// the loaded array elements). A bit builtin takes the pattern of such an operand directly, so a mask test over
    /// loaded words stays in bit-vectors instead of an Int2BV of a BV2Int (which the solver gives up on).
    bv_shadow: HashMap<u32, (Ast, Ast, Vec<Ast>)>,
    /// R-6-3a: templates keyed by the exact quantified formula. Membership here does not assert the formula.
    skip_links: HashMap<u32, SkipLinks>,
    /// Hints for a weaker first query only. A recycled id can at worst omit
    /// an unrelated premise in that attempt, never add one.
    pub(crate) copy_facts: HashSet<u32>,
    // A conditional builder can use a finite store for short constant copies.
    joining: bool,
    // Hint only: universal formulas with existential witnesses.
    pub(crate) witnessed: HashSet<u32>,
    /// Instances of W at text reads, optional for the first proof attempt.
    pub(crate) utf8_reads: HashSet<u32>,
    /// P18a: an f64 `+ - * /` of two non-constant operands was encoded (an unknown result then names P18b).
    pub(crate) fp_var_arith: bool,
    /// P18b (RUST_PARITY 18): registered FP terms (bit-level term, fresh FP64 constant) in registration order; the
    /// abstract attempt replaces each term by its constant.
    pub(crate) fp_terms: Vec<(Ast, Ast)>,
    /// P18b: facts over registered terms and their operands; each holds for every IEEE input (RUST_PARITY 18.2).
    pub(crate) fp_facts: Vec<Ast>,
    /// P18b: (op, left, right, term) of each registered variable-by-variable `+ - * /`, for the mono and midpoint rules.
    fp_shapes: Vec<(String, Ast, Ast, Ast)>,
    /// P18b: (FP term, Int term) of each `f64(i)` cast, for the cast mono rule and the `i64(f64(e))` round trip.
    fp_casts: Vec<(Ast, Ast)>,
    /// Candidate endpoints from comparisons, keyed by (term id, upper).
    /// These are hints, never premises. Every use checks the operand bounds.
    fp_endpoints: HashMap<(u32, bool), f64>,
    /// Repeated assertions and contracts can give the same guarded bound.
    fp_bounds: HashSet<u32>,
    /// P18b: pairwise mono facts generated so far in this function (at most `FP_PAIR_CAP`).
    fp_pairs: usize,
    /// `s.aggs`: (kind, Tc.sexpr(), len(outer)) → F. Insertion order preserved (`len(aggs)` goes into the F name).
    pub(crate) aggs: Vec<((String, String, usize), FuncDecl)>,
    /// LG4 `s.agg_shapes`: (kind, F, body, shape, arity) for the aggregate frame lemma.
    pub(crate) agg_shapes: Vec<(String, FuncDecl, Ast, String, usize)>,
    pub lemmas: Vec<Ast>,
    /// LG20 (G-LG19-4): the count range split lemmas, asserted only in a third attempt (verify.py `split_lemmas`)
    pub split_lemmas: Vec<Ast>,
    /// The `(kind, F)` item of `lemma_keys`
    pub(crate) lemma_fn_keys: HashSet<(String, String)>,
    /// The `L.sexpr()` item of `lemma_keys`
    pub(crate) lemma_text_keys: HashSet<String>,
    /// LB7 (R-6g6-2): array lambda -> its named stand-in in aggregate triggers (verify.py `lam_names`)
    pub(crate) lam_names: HashMap<String, Ast>,
    /// `s.params`
    pub params: Env,
    /// `s.errors`(collected by verify_program in function order).
    pub errors: Vec<PruvError>,
    /// `s.f`: the function being proved (None on the prototype path).
    pub(crate) f: Option<&'a ast::Function>,
    /// Solver query configuration (default: verification, TIMEOUT_MS, RLIMIT, no seed).
    pub qcfg: QueryConfig,
    /// STAGE1 B2 `extra`: loop number → candidates. If empty, the existing path (fresh numbers, SMT and errors unchanged).
    pub extra: Extra,
    /// Loop (While node address) → loop number. Filled only when `extra` is non-empty (`set_extra`).
    pub(crate) loop_no: HashMap<usize, usize>,
    /// P8b: per `while let` head match being verified (by address), the loop measure at the head and its position:
    /// `decreases >= 0` and the iteration cost are checked on the success arm only (see `loop_`).
    while_heads: HashMap<usize, (Ast, (u64, u32))>,
    /// LG31: loop number -> automatic frame clause candidates (ids `F{n}#{k}`); separate from `extra`. Empty = the old path.
    pub frame: Extra,
    /// LG31: frame candidates whose obligation failed in this run, in first-failure order: (id, (code, status)).
    /// A failing frame obligation reports no error (see `prove_core_cand`).
    pub frame_failed: Vec<(String, (String, String))>,
    /// STAGE1 B2 search state. If Some, only candidate obligations are queried and no errors are produced.
    pub probe: Option<&'a mut Probe>,
    /// G3 A2: callee type-parameter substitution while a callee contract is re-interpreted (verify.py `theta`).
    pub(crate) theta: Mapping,
    /// G3 A2 (4.7): per abstract sort, the model values seen so far in this counterexample (their order gives `opaque#N`).
    pub(crate) opq: RefCell<HashMap<String, Vec<String>>>,
    /// G9 A1: the frozen entry value of this function's decreases measure (`s.m0`).
    pub(crate) m0: Option<Ast>,
    /// Stage 5: frozen entry cost bound.
    pub(crate) cost0: Option<Ast>,
    /// G4 A1: the file tag of the function being proved (0 in legacy mode). A function of an explicit-mode program has a
    /// nonzero tag, so `fn_tag != 0` is the explicit visibility mode (Python `s.explicit`); legacy programs keep tag 0.
    pub(crate) fn_tag: u32,
    /// G5 A1 (`s.snap`): immutable entry snapshots of inout parameters; separate from the current
    /// environment. Empty for a function without inout parameters.
    pub(crate) snap: Env,
    iter_places: Vec<Expr>,
    /// LG15 (LG-4zb-RA): the enclosing `map_get_mut` / `vec_at_mut` `Some` arms (place, collection before the arm,
    /// key, binder), outermost first; a `return` inside them writes the binders back, innermost first, before the
    /// postcondition is proved (the Rust `&mut` borrow ends at the return).
    mut_arms: Vec<WriteBack>,
    /// P5: one frame per enclosing while loop: (label, break states, continue states).
    jumps: Vec<(Option<String>, Vec<State>, Vec<State>)>,
    /// R-6o-8: per frame of `jumps`, the `reveal .. in { }` scopes already open when its loop body began; a jump closes
    /// every scope opened after that (the jump leaves those blocks).
    jump_scopes: Vec<BTreeSet<(i64, i64)>>,
    /// R-6o-8: ids of the facts pushed by the equations of functions revealed outside a `reveal .. in { }` block
    /// G4b-3 (verify.py `s._kmemo`): AST id -> key piece of that assertion (digest, fresh names; obligation.rs
    /// `key_text`).
    pub(crate) kmemo: HashMap<u32, (String, Vec<String>)>,
}

/// LG16: one synthesized struct-invariant clause of a function contract (verifier only).
pub(crate) struct InvClause {
    /// the clause with every bare field `f` rewritten to `p.f` (source positions of the clause kept)
    pub expr: Expr,
    pub sname: String,
    /// the clause line (as in `postcondition (line N)`)
    pub line: i64,
    /// the parameter name, or "result"
    pub who: String,
    /// an inout parameter (the clause is an exit obligation on its final value)
    pub inout: bool,
}

// LG27: The outer quantifier binds the index used by each element place.
const INV_ELEM: &str = "$inv_e";

fn inv_place(
    base: &str,
    base_ty: &str,
    elem_ty: Option<&str>,
    path: &[InvariantStep],
    line: i64,
    col: i64,
    mut guards: Option<&mut Vec<Expr>>,
) -> Expr {
    let mut place = Expr::Var(ast::Var {
        line,
        col,
        name: base.to_string(),
        ty: Some(base_ty.to_string()),
    });
    if let Some(elem_ty) = elem_ty {
        place = Expr::Index(ast::Index {
            line,
            col,
            array: Box::new(place),
            index: Box::new(Expr::Var(ast::Var {
                line,
                col,
                name: INV_ELEM.into(),
                ty: Some("i64".into()),
            })),
            ty: Some(elem_ty.into()),
        });
    }
    let call = |name: &str, value, ty: String| {
        Expr::Call(ast::Call {
            line,
            col,
            name: name.to_string(),
            args: vec![value],
            ty: Some(ty),
            targs: None,
            inst: None,
            old: None,
            opaque_c: false,
            ens_c: false,
        })
    };
    for step in path {
        place = match step {
            InvariantStep::Field(field, ty) => Expr::FieldAccess(ast::FieldAccess {
                line,
                col,
                base: Box::new(place),
                field: field.clone(),
                ty: Some(ty.to_key()),
            }),
            InvariantStep::Some(ty) | InvariantStep::Ok(ty) => {
                let (test, get) = if matches!(step, InvariantStep::Some(_)) {
                    ("is_some", "some_val")
                } else {
                    ("is_ok", "ok_val")
                };
                if let Some(guards) = &mut guards {
                    guards.push(call(test, place.clone(), "bool".into()));
                }
                call(get, place, ty.to_key())
            }
            InvariantStep::Err(ty) => {
                if let Some(guards) = &mut guards {
                    guards.push(Expr::Unary(ast::Unary {
                        line,
                        col,
                        op: "!".into(),
                        operand: Box::new(call("is_ok", place.clone(), "bool".into())),
                        ty: Some("bool".into()),
                    }));
                }
                call("err_val", place, ty.to_key())
            }
            InvariantStep::VariantField(instance, variant, field, ty) => {
                let enum_ty = Some(instance.clone());
                if let Some(guards) = &mut guards {
                    guards.push(Expr::IsVariant(ast::IsVariant {
                        line,
                        col,
                        value: Box::new(place.clone()),
                        enum_name: instance.name.clone(),
                        variant: variant.clone(),
                        ty: Some("bool".into()),
                        enum_ty: enum_ty.clone(),
                    }));
                }
                Expr::VariantField(ast::VariantField {
                    line,
                    col,
                    value: Box::new(place),
                    enum_name: instance.name.clone(),
                    variant: variant.clone(),
                    field: field.clone(),
                    ty: Some(ty.to_key()),
                    enum_ty,
                })
            }
        };
    }
    place
}

/// LG16: rewrite the bare field names of a struct invariant clause to `base.field` (a quantifier variable of the same
/// name shadows the field inside its body and triggers).
fn inv_rewrite(
    e: &mut Expr,
    fields: &[String],
    base: &str,
    base_ty: &str,
    elem_ty: Option<&str>,
    path: &[InvariantStep],
    bound: &mut Vec<(String, String)>,
) {
    if let Expr::Var(v) = &mut *e {
        if let Some((_, to)) = bound.iter().rev().find(|(b, _)| *b == v.name) {
            v.name = to.clone();
            return;
        }
        if fields.iter().any(|f| *f == v.name) {
            let place = inv_place(base, base_ty, elem_ty, path, v.line, v.col, None);
            let fa = Expr::FieldAccess(ast::FieldAccess {
                line: v.line,
                col: v.col,
                base: Box::new(place),
                field: v.name.clone(),
                ty: v.ty.clone(),
            });
            *e = fa;
        }
        return;
    }
    match e {
        Expr::InoutArg(x) => inv_rewrite(&mut x.expr, fields, base, base_ty, elem_ty, path, bound),
        Expr::Unary(x) => inv_rewrite(&mut x.operand, fields, base, base_ty, elem_ty, path, bound),
        Expr::Binary(x) => {
            inv_rewrite(&mut x.left, fields, base, base_ty, elem_ty, path, bound);
            inv_rewrite(&mut x.right, fields, base, base_ty, elem_ty, path, bound);
        }
        Expr::Call(x) => x
            .args
            .iter_mut()
            .for_each(|a| inv_rewrite(a, fields, base, base_ty, elem_ty, path, bound)),
        Expr::Index(x) => {
            inv_rewrite(&mut x.array, fields, base, base_ty, elem_ty, path, bound);
            inv_rewrite(&mut x.index, fields, base, base_ty, elem_ty, path, bound);
        }
        Expr::Ctor(x) => {
            if let Some(a) = x.arg.as_mut() {
                inv_rewrite(a, fields, base, base_ty, elem_ty, path, bound);
            }
        }
        Expr::Quant(x) => {
            inv_rewrite(&mut x.lo, fields, base, base_ty, elem_ty, path, bound);
            inv_rewrite(&mut x.hi, fields, base, base_ty, elem_ty, path, bound);
            // a quantifier variable named like the parameter would capture `base.f`: rename it (check.py invariant_clause)
            let orig = x.var.clone();
            if x.var == base {
                x.var = format!("$inv_{}", x.var);
                // LG27: Keep the renamed binder distinct from the element index.
                if elem_ty.is_some() && x.var == INV_ELEM {
                    x.var.push_str("_bound");
                }
            }
            bound.push((orig, x.var.clone()));
            inv_rewrite(&mut x.body, fields, base, base_ty, elem_ty, path, bound);
            x.triggers
                .iter_mut()
                .for_each(|t| inv_rewrite(t, fields, base, base_ty, elem_ty, path, bound));
            bound.pop();
        }
        Expr::StructLit(x) => x
            .fields
            .iter_mut()
            .for_each(|fi| inv_rewrite(&mut fi.value, fields, base, base_ty, elem_ty, path, bound)),
        Expr::EnumCtor(x) => x
            .args
            .iter_mut()
            .for_each(|a| inv_rewrite(a, fields, base, base_ty, elem_ty, path, bound)),
        Expr::FieldAccess(x) => {
            inv_rewrite(&mut x.base, fields, base, base_ty, elem_ty, path, bound)
        }
        Expr::IsVariant(x) => {
            inv_rewrite(&mut x.value, fields, base, base_ty, elem_ty, path, bound)
        }
        Expr::VariantField(x) => {
            inv_rewrite(&mut x.value, fields, base, base_ty, elem_ty, path, bound)
        }
        _ => {}
    }
}

/// LG16/LG27: the synthesized invariant clauses of one value `who` of type key `ty` (appended to `out`). Factored out of
/// `inv_clauses_with` (its `add`) so the LG31 loop frame clauses are built by the same code.
pub(crate) fn inv_type_clauses(
    inv_decls: &HashMap<String, &ast::TypeDecl>,
    theta: &Mapping,
    ty: &str,
    who: &str,
    inout: bool,
    out: &mut Vec<InvClause>,
) {
    let lookup = |name: &str| inv_decls.get(name).copied();
    let ty_g = if theta.is_empty() {
        GType::from_key(ty)
    } else {
        gtype::substitute(&GType::from_key(ty), theta)
    };
    let base_ty = ty_g.to_key();
    // LG27: Unwrap a Vec only at the contract root.
    let elem = match (
        ty_g.owner.is_none(),
        ty_g.name.as_str(),
        ty_g.args.as_slice(),
    ) {
        (true, "vec" | "vecdeque", [elem]) => Some(elem),
        _ => None,
    };
    let elem_ty = elem.map(GType::to_key);
    for (s, path) in pruv_core::check::effective_invariant_structs(elem.unwrap_or(&ty_g), &lookup) {
        let fields: Vec<_> = s.fields.iter().map(|fd| fd.name.clone()).collect();
        let mut label = who.to_string();
        if elem.is_some() {
            label.push_str("[]");
        }
        for step in &path {
            label.push('.');
            match step {
                InvariantStep::Field(field, _) => label.push_str(field),
                InvariantStep::Some(_) => label.push_str("some"),
                InvariantStep::Ok(_) => label.push_str("ok"),
                InvariantStep::Err(_) => label.push_str("err"),
                InvariantStep::VariantField(_, variant, field, _) => {
                    label.push_str(variant);
                    label.push('.');
                    label.push_str(field);
                }
            }
        }
        for (c, &line) in s.invariants.iter().zip(&s.invariant_lines) {
            let mut expr = c.clone();
            inv_rewrite(
                &mut expr,
                &fields,
                who,
                &base_ty,
                elem_ty.as_deref(),
                &path,
                &mut Vec::new(),
            );
            if path
                .iter()
                .any(|step| !matches!(step, InvariantStep::Field(..)))
            {
                let (line, col) = (c.line(), c.col());
                let mut guards = Vec::new();
                inv_place(
                    who,
                    &base_ty,
                    elem_ty.as_deref(),
                    &path,
                    line,
                    col,
                    Some(&mut guards),
                );
                for guard in guards.into_iter().rev() {
                    let negated = Expr::Unary(ast::Unary {
                        line,
                        col,
                        op: "!".into(),
                        operand: Box::new(guard),
                        ty: Some("bool".into()),
                    });
                    expr = Expr::Binary(ast::Binary {
                        line,
                        col,
                        op: "||".into(),
                        left: Box::new(negated),
                        right: Box::new(expr),
                        ty: Some("bool".into()),
                    });
                }
            }
            if elem.is_some() {
                let (line, col) = (c.line(), c.col());
                let arg = Expr::Var(ast::Var {
                    line,
                    col,
                    name: who.into(),
                    ty: Some(base_ty.clone()),
                });
                expr = Expr::Quant(ast::Quant {
                    line,
                    col,
                    kind: "forall".into(),
                    var: INV_ELEM.into(),
                    lo: Box::new(Expr::IntLit(ast::IntLit {
                        line,
                        col,
                        value: "0".into(),
                        ty: Some("i64".into()),
                        kind: Default::default(),
                    })),
                    hi: Box::new(Expr::Call(ast::Call {
                        line,
                        col,
                        name: "len".into(),
                        args: vec![arg],
                        ty: Some("i64".into()),
                        targs: None,
                        inst: None,
                        old: None,
                        opaque_c: false,
                        ens_c: false,
                    })),
                    body: Box::new(expr),
                    ty: Some("bool".into()),
                    triggers: Vec::new(),
                });
            }
            out.push(InvClause {
                expr,
                sname: s.name.clone(),
                line,
                who: label.clone(),
                inout,
            });
        }
    }
}

/// LG31: the plain declaration table of a program (struct/enum name -> declaration), as `ProgramAnalysis` fills `inv_decls`.
pub(crate) fn inv_decl_table(prog: &ast::Program) -> HashMap<String, &ast::TypeDecl> {
    prog.types
        .iter()
        .map(|d| (d.name().to_string(), d))
        .collect()
}

type LenChanges = HashMap<(String, usize), BTreeSet<Vec<String>>>;

type PlacePaths<'a> = Vec<(&'a str, Vec<String>)>;
type PlacePathsByName<'a> = HashMap<&'a str, PlacePaths<'a>>;

fn named_place_paths<'a>(name: &'a str, aliases: &PlacePathsByName<'a>) -> PlacePaths<'a> {
    aliases
        .get(name)
        .cloned()
        .unwrap_or_else(|| vec![(name, Vec::new())])
}

fn parameter_place_paths<'a>(place: &'a Expr, aliases: &PlacePathsByName<'a>) -> PlacePaths<'a> {
    match place {
        Expr::Var(v) => named_place_paths(&v.name, aliases),
        Expr::FieldAccess(f) => parameter_place_paths(&f.base, aliases)
            .into_iter()
            .map(|(root, mut path)| {
                path.push(f.field.clone());
                (root, path)
            })
            .collect(),
        Expr::Call(c) if ast::PlaceIf::matches(c) => {
            let mut paths = parameter_place_paths(&c.args[1], aliases);
            for path in parameter_place_paths(&c.args[2], aliases) {
                if !paths.contains(&path) {
                    paths.push(path);
                }
            }
            paths
        }
        _ => Vec::new(),
    }
}

fn walk_len_uses<'a>(
    body: &'a [Stmt],
    aliases: &PlacePathsByName<'a>,
    visit: &mut impl FnMut(&str, Vec<String>, Option<(&ast::Call, usize)>),
) {
    fn visit_expr(
        expr: &Expr,
        aliases: &PlacePathsByName<'_>,
        visit: &mut impl FnMut(&str, Vec<String>, Option<(&ast::Call, usize)>),
    ) {
        match expr {
            Expr::Move(m) => {
                for (root, mut path) in named_place_paths(&m.name, aliases) {
                    path.extend_from_slice(&m.fields);
                    visit(root, path, None);
                }
            }
            Expr::Call(c) => {
                for (i, arg) in c.args.iter().enumerate() {
                    if let Expr::InoutArg(arg) = arg {
                        for (root, path) in parameter_place_paths(&arg.expr, aliases) {
                            visit(root, path, Some((c, i)));
                        }
                    }
                }
            }
            Expr::Quant(q) => {
                for trigger in &q.triggers {
                    visit_expr(trigger, aliases, visit);
                }
            }
            Expr::InoutArg(arg) => visit_expr(&arg.expr, aliases, visit),
            _ => {}
        }
        for child in kids(expr) {
            visit_expr(child, aliases, visit);
        }
    }

    let mut aliases = aliases.clone();
    for stmt in body {
        let target = match stmt {
            Stmt::Assign(a) => Some((a.name.as_str(), &[][..])),
            Stmt::FieldAssign(a) => Some((a.name.as_str(), a.fields.as_slice())),
            _ => None,
        };
        if let Some((name, fields)) = target {
            for (root, mut path) in named_place_paths(name, &aliases) {
                path.extend_from_slice(fields);
                visit(root, path, None);
            }
        }
        let mut expr = |expr: &Expr| visit_expr(expr, &aliases, visit);
        match stmt {
            Stmt::Let(s) => expr(&s.value),
            Stmt::Assign(s) => expr(&s.value),
            Stmt::FieldAssign(s) => expr(&s.value),
            Stmt::IndexAssign(s) => {
                expr(&s.index);
                expr(&s.value);
            }
            Stmt::If(s) => expr(&s.cond),
            Stmt::While(s) => {
                expr(&s.cond);
                s.invariants.iter().for_each(&mut expr);
                expr(&s.decreases);
            }
            Stmt::ForMap(s) => {
                expr(&s.place);
                s.invariants.iter().for_each(&mut expr);
            }
            Stmt::Return(s) => s.value.iter().for_each(&mut expr),
            Stmt::Assert(s) => expr(&s.cond),
            Stmt::Par(s) => s.calls.iter().for_each(&mut expr),
            Stmt::ExprStmt(s) => expr(&s.expr),
            Stmt::Match(s) => expr(&s.scrutinee),
            Stmt::Break(_) | Stmt::Continue(_) => {}
        }
        for block in stmt_blocks(stmt) {
            walk_len_uses(block, &aliases, visit);
        }
        if let Stmt::Let(l) = stmt {
            if let Expr::InoutArg(arg) = &l.value {
                let paths = parameter_place_paths(&arg.expr, &aliases);
                aliases.insert(&l.name, paths);
            }
        }
    }
}

/// Each path marks all array fields below it. The empty path marks the entire argument.
fn struct_len_changes(prog: &ast::Program, resizes: &HashSet<(String, usize)>) -> LenChanges {
    let structs: HashSet<_> = prog
        .types
        .iter()
        .filter_map(|d| {
            if let ast::TypeDecl::Struct(d) = d {
                Some(d.name.as_str())
            } else {
                None
            }
        })
        .collect();
    let is_struct = |ty: &str| structs.contains(Ty::from_name(ty).name());
    let funcs: HashMap<_, _> = prog
        .functions
        .iter()
        .map(|f| (f.name.as_str(), f))
        .collect();
    let mut changes = LenChanges::new();
    let mut forwarded = Vec::new();
    for f in &prog.functions {
        let params: HashMap<_, _> = f
            .params
            .iter()
            .enumerate()
            .filter(|(_, p)| p.mode_pos.is_some() && is_struct(&p.ty))
            .map(|(i, p)| (p.name.as_str(), (f.name.clone(), i)))
            .collect();
        if params.is_empty() {
            continue;
        }
        if f.foreign.is_some() {
            for key in params.values() {
                changes.entry(key.clone()).or_default().insert(Vec::new());
            }
        }
        walk_len_uses(&f.body, &HashMap::new(), &mut |name, path, use_call| {
            let Some(key) = params.get(name) else { return };
            let Some((call, i)) = use_call else {
                changes.entry(key.clone()).or_default().insert(path);
                return;
            };
            let target = (call.name.clone(), i);
            // A trusted byte output is a fixed-size slice, even when the
            // caller lends a field. Use the same resize facts as for locals.
            if let Some(callee) = funcs.get(call.name.as_str()).filter(|f| {
                f.foreign.is_none()
                    || f.trusted() && f.params.get(i).is_some_and(|p| p.ty == "array_u8")
            }) {
                if callee.params.get(i).is_some_and(|p| is_struct(&p.ty)) {
                    forwarded.push((key.clone(), path, target));
                } else if resizes.contains(&target) {
                    changes.entry(key.clone()).or_default().insert(path);
                }
            } else if !matches!(
                call.name.as_str(),
                "copy_range"
                    | "copy_within"
                    | "pruv_copy_slices"
                    | "arr_sort"
                    | "pruv_slice_fill"
                    | "store_be"
                    | "store_le"
                    | "vec_reserve"
                    | "arr_reserve"
            ) {
                changes.entry(key.clone()).or_default().insert(path);
            }
        });
    }
    loop {
        let mut changed = false;
        for (source, prefix, target) in &forwarded {
            let paths: Vec<_> = changes
                .get(target)
                .into_iter()
                .flatten()
                .map(|suffix| [prefix.as_slice(), suffix.as_slice()].concat())
                .collect();
            let source = changes.entry(source.clone()).or_default();
            for path in paths {
                if !source.iter().any(|p| path.starts_with(p)) {
                    source.insert(path);
                    changed = true;
                }
            }
        }
        if !changed {
            return changes;
        }
    }
}

/// G5 A1: the environment key of a frozen pre-call value.
fn old_key(name: &str) -> String {
    format!("\u{1}old:{}", name)
}

fn parametric_safe(f: &ast::Function) -> bool {
    fn mentions(ty: &GType, is_param: &impl Fn(&GType) -> bool) -> bool {
        is_param(ty) || ty.args.iter().any(|arg| mentions(arg, is_param))
    }

    fn walked(ty: &GType, is_param: &impl Fn(&GType) -> bool) -> bool {
        match (ty.name.as_str(), ty.args.as_slice()) {
            ("option", [payload]) => walked(payload, is_param),
            ("result", [ok, err]) if *err != GType::i64() => {
                walked(ok, is_param) && walked(err, is_param)
            }
            _ => is_param(ty) || !mentions(ty, is_param),
        }
    }

    let owner = gtype::fn_owner(&f.name);
    let is_param =
        |ty: &GType| ty.owner.as_deref() == Some(owner.as_str()) && ty.index < f.tparams.len();
    let params: Vec<_> = f.params.iter().map(|p| GType::from_key(&p.ty)).collect();
    if f.params
        .iter()
        .zip(&params)
        .any(|(p, ty)| !walked(ty, &is_param) || (p.name == "result" && mentions(ty, &is_param)))
    {
        return false;
    }
    let ret = GType::from_key(&f.ret);
    (0..f.tparams.len()).all(|index| {
        let is_current = |ty: &GType| is_param(ty) && ty.index == index;
        !mentions(&ret, &is_current) || params.iter().any(|ty| mentions(ty, &is_current))
    })
}

impl<'a> FnVerifier<'a> {
    /// G4 A1 (verify.py `s.explicit`): explicit visibility mode.
    pub(crate) fn explicit(&self) -> bool {
        self.fn_tag != 0
    }

    /// G4 A1 (verify.py `file_of`): the file name of an obligation's node (the function's file for a synthesized node);
    /// None for every legacy program, so legacy output is unchanged.
    pub(crate) fn file_of(&self, node: Pos) -> Option<String> {
        let tag = pruv_core::diagnostic::line_tag(node.0 as i64) as u32;
        let tag = if tag != 0 { tag } else { self.fn_tag };
        pruv_core::diagnostic::file_of_tag(tag as usize)
    }

    /// The line number of a verify error for `node`: the plain line carrying the node's file tag (its function's tag for a
    /// synthesized node); `PruvError::to_json_value` prints it untagged and adds `file`.
    pub(crate) fn err_line(&self, node: Pos) -> i64 {
        let tag = pruv_core::diagnostic::line_tag(node.0 as i64) as u32;
        let tag = if tag != 0 { tag } else { self.fn_tag };
        pruv_core::diagnostic::tagged_line(pos_line(node) as i64, tag as usize)
    }

    /// Prototype (hand-builder) path: uses only the pieces, without a program or function.
    pub fn new(
        z: &Z3,
        prelude: &'a Prelude,
        model: &'a Model,
        trace: &'a mut Trace,
        fname: &str,
    ) -> Self {
        Self::with_program(z, prelude, model, trace, fname, Rc::default())
    }

    fn with_program(
        z: &Z3,
        prelude: &'a Prelude,
        model: &'a Model,
        trace: &'a mut Trace,
        fname: &str,
        program: Rc<ProgramAnalysis<'a>>,
    ) -> Self {
        FnVerifier {
            program,
            utf8_aware: false,
            z: z.clone(),
            prelude,
            model,
            trace,
            fname: fname.to_string(),
            scratch_resize: None,
            in_ghost: false,
            k: 0,
            seen: HashSet::new(),
            qstack: Vec::new(),
            opq_fns: HashMap::new(),
            ens_fns: HashMap::new(),
            sort_key_fns: HashMap::new(),
            opq_agg: HashSet::new(),
            view_sums: HashMap::new(),
            view_term_sums: HashMap::new(),
            bv_shadow: HashMap::new(),
            skip_links: HashMap::new(),
            copy_facts: HashSet::new(),
            joining: false,
            witnessed: HashSet::new(),
            utf8_reads: HashSet::new(),
            fp_var_arith: false,
            fp_terms: Vec::new(),
            fp_facts: Vec::new(),
            fp_shapes: Vec::new(),
            fp_casts: Vec::new(),
            fp_endpoints: HashMap::new(),
            fp_bounds: HashSet::new(),
            fp_pairs: 0,
            aggs: Vec::new(),
            agg_shapes: Vec::new(),
            lemmas: Vec::new(),
            split_lemmas: Vec::new(),
            lemma_fn_keys: HashSet::new(),
            lemma_text_keys: HashSet::new(),
            lam_names: HashMap::new(),
            params: Env::default(),
            errors: Vec::new(),
            f: None,
            qcfg: QueryConfig::default(),
            extra: HashMap::new(),
            loop_no: HashMap::new(),
            while_heads: HashMap::new(),
            frame: HashMap::new(),
            frame_failed: Vec::new(),
            probe: None,
            theta: Mapping::new(),
            opq: RefCell::new(HashMap::new()),
            m0: None,
            cost0: None,
            fn_tag: 0,
            snap: Env::default(),
            iter_places: Vec::new(),
            mut_arms: Vec::new(),
            jumps: Vec::new(),
            jump_scopes: Vec::new(),
            kmemo: HashMap::new(),
        }
    }

    /// LG16: the synthesized invariant clauses of `f`: `ensures == false` the requires (every parameter of type exactly S,
    /// by value, take or inout), `ensures == true` the ensures (every inout parameter of type S on its final value, then the
    /// result when the return type is exactly S). Parameters in order. Empty when no struct has an invariant.
    pub(crate) fn inv_clauses(&self, f: &ast::Function, ensures: bool) -> Vec<InvClause> {
        self.inv_clauses_with(f, ensures, &self.theta)
    }

    fn call_inv_ensures(&self, f: &ast::Function) -> Vec<InvClause> {
        if !self.theta.is_empty() && !parametric_safe(f) {
            self.inv_clauses_with(f, true, &Mapping::new())
        } else {
            self.inv_clauses(f, true)
        }
    }

    fn inv_clauses_with(
        &self,
        f: &ast::Function,
        ensures: bool,
        theta: &Mapping,
    ) -> Vec<InvClause> {
        let mut out = Vec::new();
        let add = |ty: &str, who: &str, inout: bool, out: &mut Vec<InvClause>| {
            inv_type_clauses(&self.program.inv_decls, theta, ty, who, inout, out);
        };
        for p in &f.params {
            if (ensures && p.mode_pos.is_none()) || (!theta.is_empty() && p.name == "result") {
                continue;
            }
            add(
                p.ty.as_str(),
                p.name.as_str(),
                p.mode_pos.is_some(),
                &mut out,
            );
        }
        if ensures {
            add(f.ret.as_str(), "result", false, &mut out);
        }
        out
    }

    /// verify.py `T(ty)`: a checked node type (a type key) under the current contract-instantiation substitution.
    /// None when the node has no type (or an unparsable one).
    pub(crate) fn t(&self, key: Option<&str>) -> Option<Ty> {
        let k = key?;
        let g = GType::try_from_key(k).ok()?;
        let g = if self.theta.is_empty() {
            g
        } else {
            gtype::substitute(&g, &self.theta)
        };
        Some(Ty::from_gtype(&g))
    }

    /// verify.py `FnVerifier(.., extra=..)`: fixes the candidates and, if non-empty, builds the loop number table.
    pub fn set_extra(&mut self, extra: Extra) {
        self.extra = extra;
        self.rebuild_loop_no();
    }

    /// LG31: fixes the loop frame clause candidates (loop number -> candidates; empty = none).
    pub fn set_frame(&mut self, frame: Extra) {
        self.frame = frame;
        self.rebuild_loop_no();
    }

    /// The loop number table is built when `extra` or `frame` is non-empty.
    fn rebuild_loop_no(&mut self) {
        self.loop_no.clear();
        if !self.extra.is_empty() || !self.frame.is_empty() {
            if let Some(f) = self.f {
                for (n, (w, _, _)) in walk_loops(&f.body).into_iter().enumerate() {
                    self.loop_no.insert(w as *const ast::While as usize, n);
                }
            }
        }
    }

    pub(crate) fn probe_aborted(&self) -> bool {
        matches!(&self.probe, Some(p) if p.abort.is_some())
    }

    /// `FnVerifier(prog, f, errors, model)`.
    pub fn for_function(
        z: &Z3,
        prelude: &'a Prelude,
        model: &'a Model,
        trace: &'a mut Trace,
        prog: &'a ast::Program,
        f: &'a ast::Function,
    ) -> Self {
        Self::for_input(
            z,
            prelude,
            model,
            trace,
            &FnInput::new(f, &ProgramInput::new(prog)),
        )
    }

    pub(crate) fn for_input<'p: 'a>(
        z: &Z3,
        prelude: &'a Prelude,
        model: &'a Model,
        trace: &'a mut Trace,
        input: &FnInput<'_, 'p>,
    ) -> Self {
        let f = input.f;
        let program = input.program;
        let analysis = program.analysis.get_or_init(|| program.collect());
        let mut v = Self::with_program(z, prelude, model, trace, &f.name, analysis.clone());
        v.utf8_aware = *input
            .utf8_aware
            .get_or_init(|| uses_utf8(f, &analysis.funcs));
        v.f = Some(f);
        v.fn_tag = pruv_core::diagnostic::line_tag(f.line) as u32;
        v
    }

    // ---------- fresh (line 201) ----------
    /// `fresh(base, ty)`: bump k first, then the name is `base!k`; an array length is `base!k.len`.
    fn length_term(&self, len: &GType) -> Ast {
        if let Some(n) = len.const_value() {
            return int_const(&self.z, n as i128);
        }
        self.z.int_const(&format!(
            "const-length!{}!{}",
            len.owner.as_deref().unwrap(),
            len.index
        ))
    }

    pub fn try_fresh(&mut self, base: &str, ty: &Ty) -> R<Val> {
        self.k += 1;
        let n = format!("{}!{}", base, self.k);
        let z = &self.z;
        if *ty == Ty::User("file".into()) {
            let buf = Arr::new(
                z.constant(&n, &z.array_sort(&z.int_sort(), &z.int_sort())),
                z.int_const(&format!("{}.size", n)),
                base.into(),
                Elem::U8,
            );
            return Ok(Val::File(FileV {
                ok: z.bool_const(&format!("{}.ok", n)),
                readable: z.bool_const(&format!("{}.readable", n)),
                writable: z.bool_const(&format!("{}.writable", n)),
                buf,
            }));
        }
        // G10 proc A1 (4.1): the public state record, same constant names as verify.py fresh
        if *ty == Ty::User("process".into()) {
            let arr_sort = z.array_sort(&z.int_sort(), &z.int_sort());
            let out = Arr::new(
                z.constant(&format!("{}.stdout", n), &arr_sort),
                z.int_const(&format!("{}.stdout.size", n)),
                base.into(),
                Elem::U8,
            );
            let err = Arr::new(
                z.constant(&format!("{}.stderr", n), &arr_sort),
                z.int_const(&format!("{}.stderr.size", n)),
                base.into(),
                Elem::U8,
            );
            return Ok(Val::Proc(ProcV {
                error: z.int_const(&format!("{}.error", n)),
                stdin_open: z.bool_const(&format!("{}.stdin_open", n)),
                stdout_eof: z.bool_const(&format!("{}.stdout_eof", n)),
                stderr_eof: z.bool_const(&format!("{}.stderr_eof", n)),
                out,
                err,
            }));
        }
        if *ty == Ty::User("process_args".into()) {
            return Ok(Val::PArgs(z.int_const(&format!("{}.argc", n))));
        }
        // G10 net A1 (4.1): the public state records, same constant names as verify.py fresh
        if *ty == Ty::User("socket".into()) {
            let buf = Arr::new(
                z.constant(
                    &format!("{}.buf", n),
                    &z.array_sort(&z.int_sort(), &z.int_sort()),
                ),
                z.int_const(&format!("{}.buf.len", n)),
                base.into(),
                Elem::U8,
            );
            return Ok(Val::Sock(SockV {
                error: z.int_const(&format!("{}.error", n)),
                write_open: z.bool_const(&format!("{}.write_open", n)),
                eof: z.bool_const(&format!("{}.eof", n)),
                buf,
            }));
        }
        if *ty == Ty::User("loop".into()) {
            return Ok(Val::Loop(LoopV {
                error: z.int_const(&format!("{}.error", n)),
                cap: z.int_const(&format!("{}.cap", n)),
                count: z.int_const(&format!("{}.count", n)),
                last: z.int_const(&format!("{}.last", n)),
                ev_slot: z.int_const(&format!("{}.ev_slot", n)),
                ev_kind_: z.int_const(&format!("{}.ev_kind_", n)),
                exit: z.int_const(&format!("{}.exit", n)),
                kind: z.constant(
                    &format!("{}.kind", n),
                    &z.array_sort(&z.int_sort(), &z.int_sort()),
                ),
                eof: z.constant(
                    &format!("{}.eof", n),
                    &z.array_sort(&z.int_sort(), &z.bool_sort()),
                ),
                write_open: z.constant(
                    &format!("{}.write_open", n),
                    &z.array_sort(&z.int_sort(), &z.bool_sort()),
                ),
                buf: Arr::new(
                    z.constant(
                        &format!("{}.buf", n),
                        &z.array_sort(&z.int_sort(), &z.int_sort()),
                    ),
                    z.int_const(&format!("{}.buf.len", n)),
                    base.into(),
                    Elem::U8,
                ),
                now: z.int_const(&format!("{}.now", n)),
            }));
        }
        if *ty == Ty::User("listener".into()) {
            return Ok(Val::Lis(LisV {
                error: z.int_const(&format!("{}.error", n)),
                port: z.int_const(&format!("{}.port", n)),
            }));
        }
        // G6 A1: Vec = [T] array, String = u8 array, HashMap = (d, a, n). Python checks this after the legacy array
        // cases, but a collection type is never one of them, so the order is not observable.
        if let Some(c) = ty.coll() {
            let int = z.int_sort();
            return match c {
                Coll::Str => {
                    let arr_sort = z.array_sort(&int, &int);
                    Ok(Val::Arr(Arr::new(
                        z.constant(&n, &arr_sort),
                        z.int_const(&format!("{}.len", n)),
                        base.to_string(),
                        Elem::U8,
                    )))
                }
                Coll::Vec(e) => {
                    let esort = self.model.try_sort_of(&Ty::from_gtype(&e))?;
                    let arr_sort = z.array_sort(&int, &esort);
                    Ok(Val::Arr(coll_arr(
                        z.constant(&n, &arr_sort),
                        z.int_const(&format!("{}.len", n)),
                        base,
                        &e,
                    )))
                }
                Coll::Map(k, v) => {
                    // ks, vs = sort_of(K), sort_of(V) in this order (instance numbering of generic datatypes)
                    let ks = self.model.map_key_sort(&k)?;
                    let vs = self.model.try_sort_of(&Ty::from_gtype(&v))?;
                    let d_sort = z.array_sort(&ks, &z.bool_sort());
                    let a_sort = z.array_sort(&ks, &vs);
                    Ok(Val::Map(MapV {
                        d: z.constant(&format!("{}.d", n), &d_sort),
                        a: z.constant(&format!("{}.a", n), &a_sort),
                        n: z.int_const(&format!("{}.len", n)),
                        name: base.to_string(),
                        kty: k,
                        vty: v,
                    }))
                }
            };
        }
        match ty {
            Ty::I64 | Ty::Narrow(_) => Ok(Val::Int(z.int_const(&n))),
            Ty::Bool => Ok(Val::Bool(z.bool_const(&n))),
            Ty::F64 => Ok(Val::Fp(z.constant(&n, &z.fp_sort()))),
            Ty::Opt => Ok(Val::Dt(z.constant(&n, &self.prelude.opt.sort), ty.clone())),
            Ty::Res => Ok(Val::Dt(z.constant(&n, &self.prelude.res.sort), ty.clone())),
            Ty::Array(e) => {
                let int = z.int_sort();
                let esort = if *e == Elem::Bool {
                    z.bool_sort()
                } else {
                    z.int_sort()
                };
                let arr_sort = z.array_sort(&int, &esort);
                Ok(Val::Arr(Arr::new(
                    z.constant(&n, &arr_sort),
                    z.int_const(&format!("{}.len", n)),
                    base.to_string(),
                    *e,
                )))
            }
            Ty::Str => {
                let int = z.int_sort();
                let arr_sort = z.array_sort(&int, &int);
                Ok(Val::Arr(Arr::new(
                    z.constant(&n, &arr_sort),
                    z.int_const(&format!("{}.len", n)),
                    base.to_string(),
                    Elem::U8,
                )))
            }
            Ty::User(name) => match self.model.sort_opt(name) {
                Some(s) => Ok(Val::Dt(z.constant(&n, s), ty.clone())),
                None => Err(format!("fresh: {}", name)),
            },
            // P7-1: [T; N] = (Array Int Int|Bool, N); the length is the constant N, the element domain is assumed on reads
            Ty::Inst(f) if f.is_fixed() => {
                let (e, len) = f.fixed_shape().unwrap();
                let elem = Model::buf_elem(ty);
                let esort = match elem {
                    Elem::Bool => z.bool_sort(),
                    Elem::Abs => self.model.try_sort_of(&Ty::from_gtype(e))?,
                    _ => z.int_sort(),
                };
                let arr_sort = z.array_sort(&z.int_sort(), &esort);
                let mut a = Arr::new(
                    z.constant(&n, &arr_sort),
                    self.length_term(&len),
                    base.to_string(),
                    elem,
                );
                if elem == Elem::Abs {
                    a.ety = Some(e.clone());
                }
                a.fix = Some(f.clone());
                Ok(Val::Arr(a))
            }
            // G3: an abstract value, or an instance Option<X> / Result<X> / D<..>
            Ty::Param(_) | Ty::Inst(_) => {
                let s = self.model.try_sort_of(ty)?;
                Ok(Val::Dt(z.constant(&n, &s), ty.clone()))
            }
            // G3: [T] = (Array Int sort(T), length)
            Ty::GArray(e) => {
                let int = z.int_sort();
                let len = z.int_const(&format!("{}.len", n));
                if e.owner.is_some() || *e == GType::f64() {
                    let esort = self.model.try_sort_of(&Ty::from_gtype(e))?;
                    let arr_sort = z.array_sort(&int, &esort);
                    Ok(Val::Arr(Arr::abs(
                        z.constant(&n, &arr_sort),
                        len,
                        base.to_string(),
                        e.clone(),
                    )))
                } else {
                    let (esort, elem) = match Ty::from_gtype(e) {
                        Ty::Bool => (z.bool_sort(), Elem::Bool),
                        Ty::Narrow(w) if w.name == "u8" => (z.int_sort(), Elem::U8),
                        Ty::Narrow(w) if w.name == "u16" => (z.int_sort(), Elem::U16),
                        // P3-1: arrays of the other widths are rejected by the parser; never model them as [i64]
                        Ty::Narrow(w) => {
                            return Err(format!(
                                "array of {} has no element model (parity row P3-1)",
                                w.name
                            ))
                        }
                        _ => (z.int_sort(), Elem::I64),
                    };
                    let arr_sort = z.array_sort(&int, &esort);
                    Ok(Val::Arr(Arr::new(
                        z.constant(&n, &arr_sort),
                        len,
                        base.to_string(),
                        elem,
                    )))
                }
            }
            Ty::Unit => Err("fresh: unit".to_string()),
        }
    }
    /// For the prototype: `Val::Unit` on failure.
    pub fn fresh(&mut self, base: &str, ty: &Ty) -> Val {
        self.try_fresh(base, ty).unwrap_or(Val::Unit)
    }
    pub fn fresh_int(&mut self, base: &str) -> Ast {
        self.fresh(base, &Ty::I64).ast().clone()
    }

    /// Even if the `!dk` constant made by dom()'s Quant branch is unused, `s.k += 1` still happens (line 499).
    pub fn bump_k(&mut self) {
        self.k += 1;
    }

    // ---------- value domain (line 219) ----------
    fn wf_file(&self, f: &FileV) -> Ast {
        self.z.and(&[f.buf.n.ge_i(0), self.u8_dom(&f.buf)])
    }

    /// G10 proc A1 (verify.py `_wf_proc`, 4.2): 0 <= error <= 6; buffer sizes in 0..M with bytes in 0..255; an open stdin
    /// implies no error; an error means stdin closed, both buffers empty, both EOFs false.
    fn wf_proc(&self, p: &ProcV) -> Ast {
        let z = &self.z;
        z.and(&[
            p.error.ge_i(0),
            p.error.le_i(6),
            p.out.n.ge_i(0),
            p.out.n.le_i(MAX_LEN),
            p.err.n.ge_i(0),
            p.err.n.le_i(MAX_LEN),
            self.u8_dom(&p.out),
            self.u8_dom(&p.err),
            p.stdin_open.implies(&p.error.raw_eq(&z.int(0))),
            p.error.ne_i(0).implies(&z.and(&[
                p.stdin_open.not(),
                p.out.n.raw_eq(&z.int(0)),
                p.err.n.raw_eq(&z.int(0)),
                p.stdout_eof.not(),
                p.stderr_eof.not(),
            ])),
        ])
    }

    /// G10 net A1 (verify.py `_wf_socket`, 4.2): 0 <= error <= 6; buffer length in 0..M with bytes in 0..255; an open write
    /// side implies no error; an error means write side closed, empty buffer, EOF false.
    fn wf_sock(&self, p: &SockV) -> Ast {
        let z = &self.z;
        z.and(&[
            p.error.ge_i(0),
            p.error.le_i(6),
            p.buf.n.ge_i(0),
            p.buf.n.le_i(MAX_LEN),
            self.u8_dom(&p.buf),
            p.write_open.implies(&p.error.raw_eq(&z.int(0))),
            p.error.ne_i(0).implies(&z.and(&[
                p.write_open.not(),
                p.buf.n.raw_eq(&z.int(0)),
                p.eof.not(),
            ])),
        ])
    }

    /// G10 net A1 (verify.py `_wf_listener`, 4.2): 0 <= error <= 2; ok implies 1 <= port <= 65535; failed implies port == 0.
    fn wf_lis(&self, l: &LisV) -> Ast {
        let z = &self.z;
        z.and(&[
            l.error.ge_i(0),
            l.error.le_i(2),
            l.error
                .raw_eq(&z.int(0))
                .implies(&z.and(&[l.port.ge_i(1), l.port.le_i(65535)])),
            l.error.ne_i(0).implies(&l.port.raw_eq(&z.int(0))),
        ])
    }

    /// verify.py `_net_keep_buf`: the public buffer snapshot (length, byte map) and EOF of r equal those of p
    fn net_keep_buf(&self, r: &SockV, p: &SockV) -> Ast {
        self.z
            .and(&[r.buf.n.eq(&p.buf.n), r.buf.a.eq(&p.buf.a), r.eof.eq(&p.eof)])
    }

    /// G10 proc A1 (4.3): 0 <= argc <= M
    fn wf_pargs(&self, argc: &Ast) -> Ast {
        self.z.and(&[argc.ge_i(0), argc.le_i(MAX_LEN)])
    }

    /// proc_size(p, sm): stream 1 is stdout, any other (domain-checked) stream is stderr
    fn proc_size_t(&self, p: &ProcV, sm: &Ast) -> Ast {
        self.z.ite(&sm.raw_eq(&self.z.int(1)), &p.out.n, &p.err.n)
    }
    fn proc_eof_t(&self, p: &ProcV, sm: &Ast) -> Ast {
        self.z
            .ite(&sm.raw_eq(&self.z.int(1)), &p.stdout_eof, &p.stderr_eof)
    }
    fn proc_stream_ok(&self, sm: &Ast) -> Ast {
        self.z
            .or(&[sm.raw_eq(&self.z.int(1)), sm.raw_eq(&self.z.int(2))])
    }
    /// the stdout snapshot (size, byte map, EOF) of r equals that of p
    fn proc_keep_out(&self, r: &ProcV, p: &ProcV) -> Ast {
        self.z.and(&[
            r.out.n.eq(&p.out.n),
            r.out.a.eq(&p.out.a),
            r.stdout_eof.eq(&p.stdout_eof),
        ])
    }
    fn proc_keep_err(&self, r: &ProcV, p: &ProcV) -> Ast {
        self.z.and(&[
            r.err.n.eq(&p.err.n),
            r.err.a.eq(&p.err.a),
            r.stderr_eof.eq(&p.stderr_eof),
        ])
    }

    /// `wf(ty, v)`: all active leaves are i64. None if trivial.
    pub fn wf(&self, ty: &Ty, v: &Ast) -> Option<Ast> {
        self.try_wf(ty, v).ok().flatten()
    }

    /// `wf` that reports an internal failure (Python raises) instead of hiding it.
    pub fn try_wf(&self, ty: &Ty, v: &Ast) -> R<Option<Ast>> {
        let z = &self.z;
        let p = self.prelude;
        let m = self.model;
        if matches!(ty, Ty::Inst(_)) && m.wf_trivial(ty)? {
            // G3: no constrained leaf anywhere inside (e.g. Dup<Dup<T>>); create the datatype as the full walk
            // would, but skip the field recursion, which is exponential in the nesting depth (verify.py `wf`)
            match ty {
                Ty::Inst(g) if g.name == "option" => {
                    m.opt(Some(ty))?;
                }
                Ty::Inst(g) if g.name == "result" => {
                    m.res(Some(ty))?;
                }
                _ => match m.nominal_kind(ty) {
                    Some(NomKind::Struct) => {
                        m.struct_info(ty)?;
                    }
                    Some(NomKind::Enum) => {
                        for vn in m.variant_names(ty) {
                            m.variant_fns(ty, &vn)?;
                        }
                    }
                    None => {}
                },
            }
            return Ok(None);
        }
        Ok(match ty {
            Ty::I64 | Ty::Narrow(_) => Some(in_int_range(z, v, expr_int_width(Some(ty.name())))),
            Ty::Opt => Some(p.is_some(v).implies(&in_range(z, &p.sval(v)))),
            Ty::Res => Some(z.and(&[
                p.is_ok(v).implies(&in_range(z, &p.oval(v))),
                p.is_err(v).implies(&in_range(z, &p.eval(v))),
            ])),
            // G3: an abstract value has no well-formedness predicate
            Ty::Param(_) => None,
            // G3: Option<X>, X other than i64
            Ty::Inst(g) if g.name == "option" => {
                let o = m.opt(Some(ty))?;
                let w = self.wf_payload(g, &o.sval.apply1(v))?;
                w.map(|w| o.is_some.apply1(v).implies(&w))
            }
            Ty::Inst(g) if g.name == "result" => {
                let o = m.res(Some(ty))?;
                let w = match &o.oval {
                    Some(ov) => self.wf_payload(g, &ov.apply1(v))?,
                    None => None,
                };
                let mut parts: Vec<Option<Ast>> = Vec::new();
                if let Some(w) = w {
                    parts.push(Some(o.is_ok.apply1(v).implies(&w)));
                }
                if let Some(w) = self.wf_field(&payload_ty(Some(ty), true), &o.eval.apply1(v))? {
                    parts.push(Some(o.is_err.apply1(v).implies(&w)));
                }
                conj(z, parts)
            }
            // G9 A1: a recursive type is the application of its wf_D definition, never a Python expansion
            Ty::User(n) if m.in_scc(n) => Some(m.wf_fn(n)?.apply1(v)),
            Ty::User(_) | Ty::Inst(_) => self.wf_step(ty, v)?,
            Ty::Bool | Ty::F64 | Ty::Unit | Ty::Array(_) | Ty::GArray(_) | Ty::Str => None,
        })
    }

    /// verify.py `_wf_step`: one structural step of well_formed for a struct/enum type (the fields are checked with `wf_field`).
    pub(crate) fn wf_step(&self, ty: &Ty, v: &Ast) -> R<Option<Ast>> {
        let z = &self.z;
        let m = self.model;
        Ok(match m.nominal_kind(ty) {
            Some(NomKind::Struct) => {
                let accs = m.struct_info(ty)?.accs;
                let mut parts: Vec<Option<Ast>> = Vec::new();
                for ((_, ft), acc) in m.fields_of(ty, None)?.iter().zip(accs.iter()) {
                    parts.push(self.wf_field(ft, &acc.apply1(v))?);
                }
                conj(z, parts)
            }
            Some(NomKind::Enum) => {
                let mut parts: Vec<Option<Ast>> = Vec::new();
                for vn in m.variant_names(ty) {
                    let vf = m.variant_fns(ty, &vn)?;
                    let mut ws: Vec<Option<Ast>> = Vec::new();
                    for ((_, ft), acc) in m.fields_of(ty, Some(&vn))?.iter().zip(vf.accs.iter()) {
                        ws.push(self.wf_field(ft, &acc.apply1(v))?);
                    }
                    if let Some(w) = conj(z, ws) {
                        parts.push(Some(vf.rec.apply1(v).implies(&w)));
                    }
                }
                conj(z, parts)
            }
            None => None,
        })
    }

    /// `_wf_of(m, ft, m.field_get(ft, acc(v), name))`: a stored buffer field is viewed as an Arr (`Model::buf_parts`),
    /// every other field is checked as is.
    fn wf_field(&self, ft: &Ty, term: &Ast) -> R<Option<Ast>> {
        if Model::is_buf(ft) {
            let (a, n) = self.model.buf_parts(ft, term)?;
            return Ok(Some(self.wf_buf(ft, &n, &a)?));
        }
        if matches!(ft.coll(), Some(Coll::Map(..))) {
            let value = self.field_val(ft, term.clone(), "")?;
            return self.wf_map(value.try_map()?).map(Some);
        }
        self.try_wf(ft, term)
    }

    /// The active view payload keeps the same length, byte and UTF-8 facts as a view result.
    fn wf_payload(&self, wrapper: &GType, term: &Ast) -> R<Option<Ast>> {
        let payload = Ty::from_gtype(&wrapper.args[0]);
        if wrapper.view_payload().is_some() && self.utf8_aware && payload == Ty::Str {
            let (a, n) = self.model.buf_parts(&payload, term)?;
            return Ok(Some(self.z.and(&[
                self.wf_buf(&payload, &n, &a)?,
                self.model.utf8_valid(&n, &a),
            ])));
        }
        self.wf_field(&payload, term)
    }

    /// The Arr branch of verify.py `_wf_of` for a buffer field: `0 <= len <= 2^40` and, for narrow integers, the element domain.
    fn wf_buf(&self, ty: &Ty, n: &Ast, a: &Ast) -> R<Ast> {
        if let Ty::Inst(g) = ty {
            if let Some((e, len)) = g.fixed_shape() {
                // A stored fixed array has the declared length and element range.
                let ln = n.eq(&self.length_term(&len));
                return Ok(match self.fixed_cell_domain(e, a, n)? {
                    Some(domain) => self.z.and(&[ln, domain]),
                    None => ln,
                });
            }
        }
        let ln = self.z.and(&[n.ge_i(0), n.le_i(MAX_LEN)]);
        // GAPFIX-7 R-6p-23: a `Vec<u64|usize|u32|i32>` keeps its elements in the width range (inputs, fields, results)
        if let Some(Coll::Vec(e)) = ty.coll() {
            if e.owner.is_none() && e.args.is_empty() && intwidth::is_wide_arg(&e.name) {
                if let Some(width) = intwidth::of(&e.name) {
                    return Ok(self.z.and(&[ln, self.narrow_elem_domain(a, n, width)]));
                }
            }
        }
        Ok(if let Some(width) = Model::buf_elem(ty).narrow_width() {
            self.z.and(&[ln, self.narrow_elem_domain(a, n, width)])
        } else {
            ln
        })
    }

    // A fresh map or set (including after loop havoc) has independent
    // membership and length symbols. At length zero no key can be present.
    fn wf_map(&self, m: &MapV) -> R<Ast> {
        let keys = self.model.map_key_sort(&m.kty)?;
        let empty = self.z.const_array(&keys, &self.z.bool_val(false));
        Ok(self.z.and(&[
            m.n.ge_i(0),
            m.n.le_i(MAX_LEN),
            m.n.eq(&self.z.int(0)).implies(&m.d.eq(&empty)),
        ]))
    }

    /// `wf(ty, v)` of an environment value: an Arr view of a buffer field (G9) uses the buffer branch, anything else `try_wf`.
    fn wf_of_val(&self, ty: &Ty, v: &Val) -> R<Option<Ast>> {
        if let Val::Map(m) = v {
            return self.wf_map(m).map(Some);
        }
        if let Val::File(f) = v {
            return Ok(Some(self.wf_file(f)));
        }
        if let Val::Proc(p) = v {
            return Ok(Some(self.wf_proc(p)));
        }
        if let Val::Sock(p) = v {
            return Ok(Some(self.wf_sock(p)));
        }
        if let Val::Loop(p) = v {
            return Ok(Some(self.wf_loop(p)));
        }
        if let Val::Lis(l) = v {
            return Ok(Some(self.wf_lis(l)));
        }
        if let Val::PArgs(a) = v {
            return Ok(Some(self.wf_pargs(a)));
        }
        if let Val::Arr(a) = v {
            if Model::is_buf(ty) {
                return Ok(Some(self.wf_buf(ty, &a.n, &a.a)?));
            }
        }
        self.try_wf(ty, v.try_ast()?)
    }

    /// verify.py `Model.field_get` for the verifier's values: a buffer field becomes an Arr view named `name`, any other field
    /// is classified by its type (`Val::from_field`).
    fn field_val(&self, fty: &Ty, term: Ast, name: &str) -> R<Val> {
        if Model::is_buf(fty) {
            let (a, n) = self.model.buf_parts(fty, &term)?;
            let arr = if let Some(Coll::Vec(elem)) = fty.coll() {
                coll_arr(a, n, name, &elem)
            } else if let Ty::GArray(e) = fty {
                Arr::abs(a, n, name.to_string(), e.clone())
            } else if let Some(g) = match fty {
                Ty::Inst(g) if g.is_fixed() => Some(g.clone()),
                _ => None,
            } {
                // P7-1 B: a `[T; N]` field read back keeps its type and the constant length N
                let (elem, len) = g.fixed_shape().unwrap();
                let mut arr = Arr::new(
                    a,
                    self.length_term(&len),
                    name.to_string(),
                    Model::buf_elem(fty),
                );
                if arr.elem == Elem::Abs {
                    arr.ety = Some(elem.clone());
                }
                arr.fix = Some(g);
                arr
            } else {
                Arr::new(a, n, name.to_string(), Model::buf_elem(fty))
            };
            return Ok(Val::Arr(arr));
        }
        if let Some(Coll::Map(kty, vty)) = fty.coll() {
            let (_, f) = self.model.map_field(fty)?;
            return Ok(Val::Map(MapV {
                d: f.accs[0].apply1(&term),
                a: f.accs[1].apply1(&term),
                n: f.accs[2].apply1(&term),
                name: name.to_string(),
                kty,
                vty,
            }));
        }
        Val::from_field(fty, term)
    }

    /// verify.py `Model.field_put`: an Arr stored into a buffer field becomes a Buf value, any other value is stored as is.
    fn field_put(&self, fty: &Ty, v: &Val, facts: &mut Vec<Ast>) -> R<Ast> {
        if let Val::Arr(a) = v {
            if Model::is_buf(fty) {
                return Ok(self.model.buf_put(fty, &a.n, &a.a, facts)?);
            }
        }
        if let Val::Map(m) = v {
            let (_, f) = self.model.map_field(fty)?;
            return Ok(f.ctor.apply(&[m.d.clone(), m.a.clone(), m.n.clone()]));
        }
        Ok(v.try_ast()?.clone())
    }

    /// verify.py `FnVerifier.observe`: add the valid one-step size/wf facts of the observed nominal term `t` (`facts`) to the
    /// path condition of `st`, once per fact. Only for recursive-related types, or any non-generic nominal when `force`d (an
    /// explicit `size` call). A no-op for programs without recursive types. (The Python early return for an Arr/Map term is
    /// the caller's: only datatype values are passed.)
    pub(crate) fn observe(&self, st: &mut State, t: &Ast, ty: Option<&Ty>, force: bool) -> R<()> {
        let m = self.model;
        let Some(ty) = ty else { return Ok(()) };
        if !(m.rel(ty) || (force && m.rel_nominal(ty))) {
            return Ok(());
        }
        // z3 AST ids: a term (datatype sort) never shares an id with a fact (Bool)
        let tid = t.id();
        if st.obs.contains(&tid) {
            return Ok(());
        }
        let mut new: Vec<u32> = vec![tid];
        for fct in self.facts(ty, t)? {
            let i = fct.id();
            if !st.obs.contains(&i) {
                new.push(i);
                st.pc.push(fct);
            }
        }
        let obs = std::rc::Rc::make_mut(&mut st.obs);
        for i in new {
            obs.insert(i);
        }
        Ok(())
    }

    /// verify.py `Model.facts`: valid facts about one observed term `t` of the non-generic nominal type `ty` (see
    /// tests/g9/model_notes.md): size positivity, the one-step size equation, for a recursive type the one-step wf equation, and
    /// positivity of the size of every direct nominal child (so child-smaller follows from the equation). It lives here
    /// because the wf step needs `in_range` / element domains / `conj`.
    pub(crate) fn facts(&self, ty: &Ty, t: &Ast) -> R<Vec<Ast>> {
        let m = self.model;
        let n = ty.name().to_string();
        let sf = m.size_fn(&n)?;
        let mut out: Vec<Ast> = Vec::new();
        out.push(sf.apply1(t).ge_i(1));
        let sv = m.size_value(ty, t)?;
        out.push(sf.apply1(t).eq(&sv));
        if m.in_scc(&n) {
            let body = self.wf_step(ty, t)?;
            let rhs = match body {
                Some(b) => b,
                None => self.z.bool_val(true),
            };
            out.push(m.wf_fn(&n)?.apply1(t).eq(&rhs));
        }
        let groups: Vec<(Option<String>, Vec<FuncDecl>)> = match m.nominal_kind(ty) {
            Some(NomKind::Struct) => vec![(None, m.struct_info(ty)?.accs)],
            _ => {
                let mut gs: Vec<(Option<String>, Vec<FuncDecl>)> = Vec::new();
                for vn in m.variant_names(ty) {
                    let accs = m.variant_fns(ty, &vn)?.accs;
                    gs.push((Some(vn), accs));
                }
                gs
            }
        };
        for (vname, accs) in &groups {
            for ((_fd, fty), acc) in m.fields_of(ty, vname.as_deref())?.iter().zip(accs.iter()) {
                if let Some((sum, len)) = m.vec_field_sum(fty, acc, t)? {
                    out.push(sum.ge_i(0));
                    let zero = self.z.int(0);
                    out.push(len.eq(&zero).implies(&sum.eq(&zero)));
                } else if m.rel_nominal(fty) {
                    out.push(m.size_fn(fty.name())?.apply1(&acc.apply1(t)).ge_i(1));
                } else if matches!(fty, Ty::Inst(_))
                    && m.is_user(fty)
                    && m.fixed_size(fty)?.is_none()
                {
                    out.push(m.size_inst(fty)?.apply1(&acc.apply1(t)).ge_i(1));
                } else if let Ty::Inst(g) = fty {
                    // E1: the Err payload of a Result<T, E> field counts in the weight, so its size is positive too
                    if g.name == "result" {
                        if let Some(e) = g.result_error() {
                            let ety = Ty::from_gtype(e);
                            let ev = m.res(Some(fty))?.eval.apply1(&acc.apply1(t));
                            if m.rel_nominal(&ety) {
                                out.push(m.size_fn(ety.name())?.apply1(&ev).ge_i(1));
                            } else if matches!(ety, Ty::Inst(_))
                                && m.is_user(&ety)
                                && m.fixed_size(&ety)?.is_none()
                            {
                                out.push(m.size_inst(&ety)?.apply1(&ev).ge_i(1));
                            }
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    /// `rebuild(ty, cur, path, new)` (line 242): the struct value `cur` with the field path replaced by `new`.
    pub fn try_rebuild(&self, ty: &Ty, cur: &Ast, path: &[&str], new: &Ast) -> R<Ast> {
        self.try_rebuild_v(ty, cur, path, &Val::Int(new.clone()), &mut Vec::new())
    }

    /// `rebuild` with an environment value as the new field value (G9 A1: a buffer field stores a Buf datatype value built from
    /// an Arr, `Model.field_put`).
    fn try_rebuild_v(
        &self,
        ty: &Ty,
        cur: &Ast,
        path: &[&str],
        new: &Val,
        facts: &mut Vec<Ast>,
    ) -> R<Ast> {
        if path.is_empty() {
            return Ok(new.try_ast()?.clone());
        }
        let m = self.model;
        let i = m.field_index_of(ty, path[0], None)?;
        let sf = m.struct_info(ty)?;
        let mut vals: Vec<Ast> = sf.accs.iter().map(|a| a.apply1(cur)).collect();
        let fty = m.fields_of(ty, None)?[i].1.clone();
        if path.len() == 1 {
            // G9 A1: a buffer field stores a Buf datatype value
            vals[i] = self.field_put(&fty, new, facts)?;
        } else {
            let sub = self.try_rebuild_v(&fty, &vals[i], &path[1..], new, facts)?;
            vals[i] = sub;
        }
        Ok(sf.ctor.apply(&vals))
    }

    // ---------- first part of run() (line 835): for the prototype ----------
    /// `fresh` for each parameter; arrays put `0 <= len <= MAX_LEN` into pc, everything else puts `wf`. Also fills `self.params`.
    pub fn init_params(&mut self, params: &[(&str, Ty)]) -> State {
        let mut env = Env::default();
        let mut pc: Vec<Ast> = Vec::new();
        for (name, ty) in params {
            let v = self.fresh(name, ty);
            match &v {
                Val::Arr(a) => pc.push(self.z.and(&[a.n.ge_i(0), a.n.le_i(MAX_LEN)])),
                Val::File(f) => pc.push(self.wf_file(f)),
                Val::Proc(p) => pc.push(self.wf_proc(p)),
                Val::Sock(p) => pc.push(self.wf_sock(p)),
                Val::Loop(p) => pc.push(self.wf_loop(p)),
                Val::Lis(l) => pc.push(self.wf_lis(l)),
                Val::PArgs(a) => pc.push(self.wf_pargs(a)),
                Val::Map(m) => pc.push(self.z.and(&[m.n.ge_i(0), m.n.le_i(MAX_LEN)])),
                Val::Unit => {}
                other => {
                    if let Some(w) = self.wf(ty, other.ast()) {
                        pc.push(w);
                    }
                }
            }
            if let Some(valid) = self.str_utf8(ty, &v) {
                pc.push(valid);
            }
            env.set(name, v);
        }
        self.params = env.clone();
        let mut st = State::new(env, pc);
        for (name, ty) in params {
            st.record_binding_type(name, ty.name());
        }
        st
    }

    /// First part of `ensures_ok` (line 647): overlays the parameters' original values on the current env and inserts `result`.
    pub fn ensures_env(&self, st: &State, result: Option<Val>) -> Env {
        let mut env = st.env.clone();
        for (n, v) in &self.params.0 {
            env.set(n, v.clone());
        }
        if let Some(r) = result {
            env.set("result", r);
        }
        env
    }

    // ---------- ev pieces (for the prototype) ----------
    /// `assume(st, g, fact)` (line 340).
    /// L-gaps 18 (4.4zc-WL): the 64-bit pattern of a bit builtin operand: its recorded pattern (a loaded word or a bit
    /// builtin result, assuming the byte facts of a loaded word) in code, else `Int2BV(v, 64)`.
    /// The flag says whether the operand had a recorded pattern; only then is the result recorded, so bit builtins
    /// over plain values keep the `Int2BV` encoding that contracts (evaluated outside code) also use.
    fn bit_operand(&self, v: &Ast, st: &mut State, g: &[Ast], code: bool) -> (Ast, bool) {
        match self.bv_shadow.get(&v.id()) {
            Some((_, pat, links)) if code => {
                for l in links {
                    self.assume(st, g, l.clone());
                }
                (pat.clone(), true)
            }
            _ => (v.int2bv(64), false),
        }
    }

    pub fn assume(&self, st: &mut State, g: &[Ast], fact: Ast) {
        if g.is_empty() {
            st.pc.push(fact);
        } else {
            st.pc.push(self.z.and(g).implies(&fact));
        }
    }

    fn instantiate_skip_links(&self, st: &mut State, index: &Ast, read: &Ast) {
        if self.skip_links.is_empty() {
            return;
        }
        let Some(point) = strided_index_point(index) else {
            return;
        };
        if point.children().is_empty() {
            return; // A literal or named constant already has the solver's matching index shape.
        }
        let mut instances = Vec::new();
        for fact in &st.pc {
            let Some(links) = self.skip_links.get(&fact.id()) else {
                continue;
            };
            let from = std::slice::from_ref(&links.binder);
            let to = std::slice::from_ref(&point);
            if links
                .reads
                .iter()
                .any(|r| r.substitute(from, to).id() == read.id())
            {
                // The premise keeps even a scoped fact scoped. The half-open range still has to hold at the read.
                let range = links.range.substitute(from, to);
                instances.push(fact.implies(&range.implies(&point.lt(read))));
            }
        }
        st.pc.extend(instances);
    }

    fn str_utf8(&self, ty: &Ty, value: &Val) -> Option<Ast> {
        if self.utf8_aware && *ty == Ty::Str {
            if let Val::Arr(a) = value {
                return Some(self.model.utf8_valid(&a.n, &a.a));
            }
        }
        None
    }

    fn assume_str_utf8(&self, st: &mut State, g: &[Ast], ty: &Ty, value: &Val) {
        if let Some(valid) = self.str_utf8(ty, value) {
            self.assume_utf8_valid(st, g, valid);
        }
    }

    /// The W fact of one str value on the path under `g` (LG27 guard, LG28 dedup).
    fn assume_utf8_valid(&self, st: &mut State, g: &[Ast], valid: Ast) {
        {
            if st.obs.contains(&valid.id()) {
                return; // LG28 (G-LG27-5): the unguarded W is already on this path
            }
            // LG27: Keep the guard: a str read under a short-circuit guard is only valid on that path.
            let fact = if !self.qstack.is_empty() {
                // A field or call result can depend on an enclosing quantifier's indices.
                let guarded = self.z.and(g).implies(&valid);
                self.z.forall(&self.qstack, &guarded, &[])
            } else if g.is_empty() {
                valid
            } else {
                self.z.and(g).implies(&valid)
            };
            let i = fact.id();
            if !st.obs.contains(&i) {
                st.pc.push(fact);
                std::rc::Rc::make_mut(&mut st.obs).insert(i);
            }
        }
    }

    /// Binary `+ - *` (lines 361-385): builds the result and the `in_range(res)` obligation (code "overflow").
    pub fn ev_arith(
        &mut self,
        st: &State,
        g: &[Ast],
        op: Arith,
        l: &Ast,
        r: &Ast,
        node: Pos,
    ) -> Ast {
        let res = match op {
            Arith::Add => l.add(r),
            Arith::Sub => l.sub(r),
            Arith::Mul => l.mul(r),
        };
        let ob = in_range(&self.z, &res);
        self.prove(st, g, &ob, node, "overflow", None);
        res
    }

    /// Signed division and remainder require a nonzero divisor and exclude MIN/-1.
    pub fn ev_div(
        &mut self,
        st: &State,
        g: &[Ast],
        is_mod: bool,
        l: &Ast,
        r: &Ast,
        node: Pos,
    ) -> Ast {
        let representable = self.z.or(&[l.ne(&self.z.int(i64::MIN)), r.ne_i(-1)]);
        let ob = self.z.and(&[r.ne_i(0), representable]);
        self.prove(st, g, &ob, node, "div", None);
        let lhs = self.z.ite(&l.lt_i(0), &l.neg(), l);
        let rhs = self.z.ite(&r.lt_i(0), &r.neg(), r);
        let (magnitude, negative) = if is_mod {
            (lhs.modulo(&rhs), l.lt_i(0))
        } else {
            (lhs.div(&rhs), l.lt_i(0).ne(&r.lt_i(0)))
        };
        self.z.ite(&negative, &magnitude.neg(), &magnitude)
    }

    /// Unary `-` (lines 358-360).
    pub fn ev_neg(&mut self, st: &State, g: &[Ast], v: &Ast, node: Pos) -> Ast {
        let ob = in_range(&self.z, &v.neg());
        self.prove(st, g, &ob, node, "overflow", None);
        v.neg()
    }

    /// Index (lines 386-395): obligation `0 <= i < n` (code "index_oob"); assumes `in_range` of the value read into pc.
    pub fn ev_index(&mut self, st: &mut State, g: &[Ast], arr: &Arr, i: &Ast, node: Pos) -> Ast {
        let ob = self.z.and(&[i.ge_i(0), i.lt(&arr.n)]);
        self.prove(st, g, &ob, node, "index_oob", None);
        let v = arr.a.select(i);
        let w = in_range(&self.z, &v);
        self.assume(st, g, w);
        v
    }

    /// Call `alloc(n, init)` (lines 609-613). `args` = [n, init]. After the "alloc_negative" obligation, `s.k += 1`.
    pub fn ev_alloc(&mut self, st: &State, g: &[Ast], n: &Ast, init: &Ast, node: Pos) -> Arr {
        let ob = self.z.and(&[n.ge_i(0), n.le_i(MAX_LEN)]);
        self.prove(st, g, &ob, node, "alloc_negative", None);
        self.k += 1;
        Arr::new(
            self.z.const_array(&self.z.int_sort(), init),
            n.clone(),
            "alloc".to_string(),
            Elem::I64,
        )
    }

    // ---------- exec pieces (for the prototype; st is a state the caller has already forked) ----------
    /// IndexAssign (lines 718-725): after the obligation `0 <= i < arr.n` ("index_oob", node = statement), `Store`.
    pub fn index_assign(&mut self, st: &mut State, name: &str, i: &Ast, v: &Ast, node: Pos) {
        let arr = st.env.get(name).arr().clone();
        let ob = self.z.and(&[i.ge_i(0), i.lt(&arr.n)]);
        self.prove(st, &[], &ob, node, "index_oob", None);
        st.env.set(
            name,
            Val::Arr(Arr::new(
                arr.a.store(i, v),
                arr.n.clone(),
                name.to_string(),
                arr.elem,
            )),
        );
    }

    /// FieldAssign (lines 761-766): the right-hand value `v` is computed first by the caller.
    pub fn field_assign(&mut self, st: &mut State, name: &str, path: &[&str], v: &Ast) {
        let Val::Dt(root, ty) = st.env.get(name).clone() else {
            panic!("field assign on non-struct")
        };
        let new = self
            .try_rebuild(&ty, &root, path, v)
            .unwrap_or_else(|_| v.clone());
        st.env.set(name, Val::Dt(new, ty));
    }

    /// One check_dom case (lines 524-543): no query if the domain `d` is None or `simplify(d)` is true,
    /// otherwise `prove(.., code)` and return d (what is returned goes to the caller's `prev`).
    pub fn check_dom_one(
        &mut self,
        st: &State,
        g: &[Ast],
        d: Option<Ast>,
        node: Pos,
        code: &str,
    ) -> Option<Ast> {
        let d = d?;
        if d.simplify().is_true() {
            return None;
        }
        self.prove(st, g, &d, node, code, None);
        Some(d)
    }

    // ---------- havoc (line 684) ----------
    /// Iterates in name order (byte order = code point order, Python `sorted`) (the 0A sorting of SPEC §6).
    /// `keep` (G5 A1): array names whose havoc retains the length term (inout parameters, and locals changed only by inout
    /// calls); every other array gets an arbitrary well-formed length exactly as before.
    pub fn havoc_set(
        &mut self,
        st: &State,
        names: &BTreeSet<String>,
        keep: &BTreeSet<String>,
    ) -> R<State> {
        self.havoc_with_places(st, names, keep, &[])
    }

    fn havoc_with_places(
        &mut self,
        st: &State,
        names: &BTreeSet<String>,
        keep: &BTreeSet<String>,
        place_frames: &[std::rc::Rc<LivePlace>],
    ) -> R<State> {
        let mut h = st.fork(None);
        for n in names {
            if st.places.contains_key(n) {
                continue;
            }
            let Some(old) = h.env.try_get(n).cloned() else {
                continue;
            };
            match old {
                Val::File(_) => {
                    let nv = self.try_fresh(n, &Ty::User("file".into()))?;
                    h.pc.push(self.wf_file(nv.try_file()?));
                    h.env.set(n, nv);
                }
                // G10 proc A1 (4.8): only well-formedness survives a havoc
                Val::Proc(_) => {
                    let nv = self.try_fresh(n, &Ty::User("process".into()))?;
                    h.pc.push(self.wf_proc(nv.try_proc()?));
                    h.env.set(n, nv);
                }
                // G10 net A1 (4.8): only well-formedness survives a havoc
                Val::Sock(_) => {
                    let nv = self.try_fresh(n, &Ty::User("socket".into()))?;
                    h.pc.push(self.wf_sock(nv.try_sock()?));
                    h.env.set(n, nv);
                }
                Val::Loop(_) => {
                    let nv = self.try_fresh(n, &Ty::User("loop".into()))?;
                    h.pc.push(self.wf_loop(nv.try_loop()?));
                    h.env.set(n, nv);
                }
                Val::Lis(_) => {
                    let nv = self.try_fresh(n, &Ty::User("listener".into()))?;
                    h.pc.push(self.wf_lis(nv.try_lis()?));
                    h.env.set(n, nv);
                }
                Val::PArgs(_) => {
                    let nv = self.try_fresh(n, &Ty::User("process_args".into()))?;
                    h.pc.push(self.wf_pargs(nv.try_pargs()?));
                    h.env.set(n, nv);
                }
                Val::Arr(old_arr) => {
                    // G6 A1: an element type without a legacy array type (a Vec<X>, X not a parameter) is re-created as a Vec
                    let fty = match (&old_arr.elem, &old_arr.ety) {
                        (Elem::Abs, Some(e))
                            if old_arr.fix.is_none() && e.owner.is_none() && *e != GType::f64() =>
                        {
                            Ty::Inst(GType::new("vec", vec![e.clone()]))
                        }
                        _ => old_arr.array_ty(),
                    };
                    let nv = self.try_fresh(n, &fty)?;
                    let mut a = nv.try_arr()?.clone();
                    if a.fix.is_some() {
                        // P7-1: the length of a fixed array is the constant N (set by try_fresh); its elements keep
                        // the range of the element type, which contract reads do not assume
                        if let Some(domain) = self.fixed_array_domain(&a)? {
                            h.pc.push(domain);
                        }
                    } else if keep.contains(n) {
                        a.n = old_arr.n.clone();
                    } else {
                        h.pc.push(self.z.and(&[a.n.ge_i(0), a.n.le_i(MAX_LEN)]));
                    }
                    if let Some(width) = a.elem.narrow_width() {
                        h.pc.push(self.narrow_elem_domain(&a.a, &a.n, width));
                    }
                    h.env.set(n, Val::Arr(a));
                }
                Val::Map(old_map) => {
                    let nv = self.try_fresh(
                        n,
                        &Ty::Inst(GType::new(
                            "hashmap",
                            vec![old_map.kty.clone(), old_map.vty.clone()],
                        )),
                    )?;
                    let m = nv.try_map()?.clone();
                    h.pc.push(self.wf_map(&m)?);
                    h.env.set(n, Val::Map(m));
                }
                Val::Int(_) => {
                    let ty = h
                        .narrow_bindings
                        .as_ref()
                        .and_then(|widths| widths.get(n))
                        .unwrap_or(&Ty::I64);
                    let nv = self.try_fresh(n, ty)?;
                    if n != "spent" || !self.has_cost() {
                        if let Some(w) = self.try_wf(ty, nv.try_ast()?)? {
                            h.pc.push(w);
                        }
                    }
                    h.env.set(n, nv);
                }
                Val::Bool(_) => {
                    let nv = self.try_fresh(n, &Ty::Bool)?;
                    h.env.set(n, nv);
                }
                // P18a: any Float64 value, NaN included
                Val::Fp(_) => {
                    let nv = self.try_fresh(n, &Ty::F64)?;
                    h.env.set(n, nv);
                }
                Val::Dt(old_ast, ty) => {
                    // Set value: in `name!h{k}`, k uses the value before incrementing and is bumped afterwards (lines 701-702).
                    let nv = self
                        .z
                        .constant(&format!("{}!h{}", n, self.k), &old_ast.sort());
                    self.k += 1;
                    h.env.set(n, Val::Dt(nv.clone(), ty.clone()));
                    if let Some(w) = self.try_wf(&ty, &nv)? {
                        h.pc.push(w);
                    }
                }
                Val::Unit => return Err("havoc: None".to_string()),
            }
        }
        // A disjoint sibling write can havoc the root of a read-only iteration place.
        for i in 0..self.iter_places.len() {
            let place = self.iter_places[i].clone();
            let mut root = &place;
            while let Expr::FieldAccess(f) = root {
                root = &f.base;
            }
            if matches!(root, Expr::Var(v) if names.contains(&v.name)) {
                let saved = self.ev0(&place, &mut st.fork(None), &[], false)?;
                self.store_collection_place(&place, &mut h, saved, &[])?;
            }
        }
        for binding in place_frames {
            let saved = self.place_read(&binding.place, &mut st.fork(None))?;
            self.place_write(&binding.place, &mut h, saved)?;
        }
        // A live alias that the loop never writes can still be read after a sibling field changes.
        for binding in h.ordered_places() {
            if names.contains(&binding.name) {
                let value = match self.place_read(&binding.place, &mut h)? {
                    Val::Arr(arr) => {
                        Val::Arr(arr.like(arr.a.clone(), arr.n.clone(), &binding.name))
                    }
                    value => value,
                };
                if let Val::Int(term) = &value {
                    if !binding.place.is_whole() {
                        if let Some(w) = self.try_wf(&binding.ty, term)? {
                            h.pc.push(w);
                        }
                    }
                }
                h.env.set(&binding.name, value);
            }
        }
        Ok(h)
    }

    /// For the prototype: accepts any order and sorts internally. On failure, returns only forks.
    pub fn havoc(&mut self, st: &State, names: &[&str]) -> State {
        let set: BTreeSet<String> = names.iter().map(|s| s.to_string()).collect();
        self.havoc_set(st, &set, &BTreeSet::new())
            .unwrap_or_else(|_| st.fork(None))
    }

    // ---------- quantifier pieces (lines 401-417; for the prototype) ----------
    /// Mid-Quant evaluation: evaluate lo/hi first, then `s.k += 1`, constant `var!q{k}`, qstack push. After evaluating the body, `quant_exit`.
    pub fn quant_enter(&mut self, var: &str) -> Ast {
        self.k += 1;
        let k = self.z.int_const(&format!("{}!q{}", var, self.k));
        self.qstack.push(k.clone());
        k
    }
    pub fn quant_exit(&mut self) {
        self.qstack.pop();
    }
    /// `ForAll([k], Implies(And(k >= lo, k < hi), body))` — no patterns.
    pub fn forall_q(&self, k: &Ast, lo: &Ast, hi: &Ast, body: &Ast) -> Ast {
        let rng = self.z.and(&[k.ge(lo), k.lt(hi)]);
        self.z
            .forall(std::slice::from_ref(k), &rng.implies(body), &[])
    }
    /// `Exists([k], And(And(k >= lo, k < hi), body))`.
    pub fn exists_q(&self, k: &Ast, lo: &Ast, hi: &Ast, body: &Ast) -> Ast {
        let rng = self.z.and(&[k.ge(lo), k.lt(hi)]);
        self.z.exists(
            std::slice::from_ref(k),
            &self.z.and(&[rng, body.clone()]),
            &[],
        )
    }

    /// For a direct search over store(a,n,v)[k], split off the last
    /// witness. Only the left read changes under k < n. The RHS may itself
    /// mention k or the updated array. The lower bound can be above n.
    fn appended_search(&self, k: &Ast, lo: &Ast, hi: &Ast, body: &Ast) -> Option<Ast> {
        let sides = body.children();
        let [read, rhs] = sides.as_slice() else {
            return None;
        };
        let args = read.children();
        let [array, idx] = args.as_slice() else {
            return None;
        };
        if idx.id() != k.id() || array.decl_name().as_deref() != Some("store") {
            return None;
        }
        let update = array.children();
        let [base, n, value] = update.as_slice() else {
            return None;
        };
        if !n.sort().is_int()
            || hi.id() != n.add_i(1).id()
            || array.id() != base.store(n, value).id()
            || body.id() != array.select(k).eq(rhs).id()
        {
            return None;
        }
        let old = self.exists_q(k, lo, n, &base.select(k).eq(rhs));
        let last = body.substitute(std::slice::from_ref(k), std::slice::from_ref(n));
        Some(self.z.or(&[old, self.z.and(&[lo.le(n), last])]))
    }

    /// Every element at a valid index falls within the range of its storage type.
    /// P19 (R-6z2-1): `forall i, j {a[i], a[j]}. 0 <= i <= j < n ==> a[i] <= a[j]`. The bound names are fixed so every
    /// `sorted(a)` of the same array (a contract, the arr_binary_search precondition, the arr_sort fact) is one term.
    fn sorted_fact(&self, a: &Ast, n: &Ast) -> Ast {
        let i = self.z.int_const("sorted!i");
        let j = self.z.int_const("sorted!j");
        let rng = self.z.and(&[i.ge_i(0), i.le(&j), j.lt(n)]);
        let body = a.select(&i).le(&a.select(&j));
        let f = rng.implies(&body);
        if invalid_trigger_term(a) {
            return self.z.forall(&[i.clone(), j.clone()], &f, &[]);
        }
        self.z
            .forall_multi(&[i.clone(), j.clone()], &f, &[a.select(&i), a.select(&j)])
    }

    fn narrow_elem_domain(&self, a: &Ast, n: &Ast, width: &IntWidth) -> Ast {
        let k = self.z.int_const("elem!k");
        let rng = self.z.and(&[k.ge_i(0), k.lt(n)]);
        let body = in_int_range(&self.z, &a.select(&k), width);
        self.z
            .forall(std::slice::from_ref(&k), &rng.implies(&body), &[])
    }

    // Attach width facts to typed storage. Contract literals instead retain the
    // mathematical values of their expressions, including out-of-range integers.
    fn fixed_cell_domain(&self, elem: &GType, a: &Ast, n: &Ast) -> R<Option<Ast>> {
        if let Some(w) = intwidth::of(&elem.name) {
            return Ok(Some(self.narrow_elem_domain(a, n, w)));
        }
        if !elem.is_scalar_tuple() {
            return Ok(None);
        }
        let k = self.z.int_const("elem!k");
        let wf = self.try_wf(&Ty::from_gtype(elem), &a.select(&k))?;
        Ok(wf.map(|body| {
            let bounds = self.z.and(&[k.ge_i(0), k.lt(n)]);
            self.z
                .forall(std::slice::from_ref(&k), &bounds.implies(&body), &[])
        }))
    }

    fn fixed_array_domain(&self, arr: &Arr) -> R<Option<Ast>> {
        match arr.fix.as_ref().and_then(GType::fixed_shape) {
            Some((elem, _)) => self.fixed_cell_domain(elem, &arr.a, &arr.n),
            None => Ok(None),
        }
    }

    fn u8_dom(&self, arr: &Arr) -> Ast {
        self.narrow_elem_domain(&arr.a, &arr.n, &intwidth::U8)
    }

    fn prove_elem_range(
        &mut self,
        st: &State,
        g: &[Ast],
        pos: Pos,
        elem: Elem,
        value: &Ast,
        context: &str,
    ) {
        if let Some(width) = elem.narrow_width() {
            let ob = in_int_range(&self.z, value, width);
            let what = format!(
                "[{}] element range {}..={} {}",
                width.name, width.min, width.max, context
            );
            self.prove_core(st, g, &ob, pos, "elem_range", &what, None);
        }
    }

    /// G6b: verify.py `i64_dom`: every element of a Vec<i64> returned by a trusted rust fn is an i64
    /// (`elem!k` bound variable, no patterns).
    pub fn i64_dom(&self, arr: &Arr) -> Ast {
        let k = self.z.int_const("elem!k");
        let rng = self.z.and(&[k.ge_i(0), k.lt(&arr.n)]);
        let body = in_range(&self.z, &arr.a.select(&k));
        self.z
            .forall(std::slice::from_ref(&k), &rng.implies(&body), &[])
    }

    /// G2 B1: is `i` a UTF-8 character boundary of the byte array `arr` (total function, no domain)?
    /// `Or(i == 0, i == n, And(i > 0, i < n, Or(b < 128, b >= 192)))`, `b = Select(arr.a, i)`.
    /// R-6b-5 (4.4d-CB): every caller passes a `str` (valid UTF-8 at run time) or conjoins `utf8_valid` of the
    /// base, so the position after an ASCII byte is also a boundary: in valid UTF-8 a continuation byte follows only
    /// a byte `>= 128`. On valid bytes the extra disjunct implies the byte formula, so the meaning is unchanged.
    pub fn str_boundary(&self, arr: &Arr, i: &Ast) -> Ast {
        let z = &self.z;
        let b = arr.a.select(i);
        let prev = arr.a.select(&i.sub(&z.int(1)));
        z.or(&[
            i.raw_eq(&z.int(0)),
            i.eq(&arr.n),
            z.and(&[
                i.gt_i(0),
                i.lt(&arr.n),
                z.or(&[b.lt_i(128), b.ge_i(192), prev.lt_i(128)]),
            ]),
        ])
    }

    /// At a scalar boundary reached by a validated string iterator the
    /// lead selects one width. Each following byte contributes six bits.
    /// Keep the array reads guarded, including at the pending UTF-16 step.
    fn scalar_read(&self, st: &mut State, g: &[Ast], text: &Arr, k: &Ast, ch: &Ast) {
        let z = &self.z;
        let lead = text.a.select(k);
        let mut cases = Vec::new();
        for (width, min, max, base, first) in [
            (1, 0, 127, 0, 0),
            (2, 194, 223, 192, 128),
            (3, 224, 239, 224, 2048),
            (4, 240, 244, 240, 65536),
        ] {
            let mut scalar = lead.sub_i(base);
            let mut facts = vec![lead.ge_i(min), lead.le_i(max), k.add_i(width).le(&text.n)];
            for i in 1..width {
                let byte = text.a.select(&k.add_i(i));
                facts.extend([byte.ge_i(128), byte.le_i(191)]);
                scalar = scalar.mul(&z.int(64)).add(&byte.sub_i(128));
            }
            facts.extend([ch.ge_i(first), ch.eq(&scalar)]);
            cases.push(z.and(&facts));
        }
        self.assume(st, g, in_int_range(z, ch, &intwidth::CHAR));
        self.assume(st, g, z.or(&cases));
    }

    // ---------- aggregates + lemmas (lines 545-602) ----------
    /// LG4 G-R03D-1 aggregate frame lemma (verify.py `agg_frame`). For each earlier aggregate of the same kind, arity
    /// and body shape: over the same range the two agree, or some index in the range has different bodies.
    /// True of any two aggregates; the witness `W` names that index.
    fn agg_frame(&mut self, kind: &str, f: &FuncDecl, tc: &Ast, k0: &Ast, ps: &[Ast]) {
        let z = self.z.clone();
        let shape = arr_shape(tc);
        let arity = 2 + ps.len();
        let mut new_lemmas = Vec::new();
        // A histogram after slots[i] = v differs from the old histogram
        // only at i. Look for the direct indexed read once per new body.
        let update = if kind == "count" && !ps.is_empty() {
            count_update(tc, k0, ps)
        } else {
            None
        };
        let inserted = if kind == "count" && ps.is_empty() {
            counted_insert(tc, k0)
        } else {
            None
        };
        for (kind2, f2, tc2, shape2, arity2) in self.agg_shapes.iter() {
            if kind2 != kind {
                continue;
            }
            if *arity2 != arity {
                // L-gaps 22 (4.4l-CT): a plain aggregate (no outer variable, `count(k in a..b: t[k] == id)`) whose
                // body is the body of one over enclosing quantifier variables (`forall q: count(k in a..b: t[k] ==
                // q)`) at ground values `c` of those variables is that aggregate at `c`: `G(x, y) == F(x, y, c)`.
                // So an instance `q == id` of a quantified fact meets the plain aggregate.
                let (plain, pf, general, gf, n) = if *arity2 == 2 {
                    (tc2, f2, tc, f, arity - 2)
                } else if arity == 2 {
                    (tc, f, tc2, f2, *arity2 - 2)
                } else {
                    continue;
                };
                let gps: Vec<Ast> = (0..n)
                    .map(|i| z.int_const(&format!("agg!p{}", i)))
                    .collect();
                let mut cs: Vec<Option<Ast>> = vec![None; n];
                if !bind_params(general, plain, &gps, k0, &mut cs) || cs.iter().any(|c| c.is_none())
                {
                    continue;
                }
                let x = z.int_const("aggf!x");
                let y = z.int_const("aggf!y");
                let mut gargs = vec![x.clone(), y.clone()];
                gargs.extend(cs.into_iter().flatten());
                let a1 = pf.apply(&[x.clone(), y.clone()]);
                let a2 = gf.apply(&gargs);
                let bound = vec![x.clone(), y.clone()];
                new_lemmas.push(z.forall_groups(&bound, &a1.eq(&a2), &[vec![&a1], vec![&a2]]));
                continue;
            }
            if *shape2 != shape {
                continue;
            }
            let x = z.int_const("aggf!x");
            let y = z.int_const("aggf!y");
            let os: Vec<Ast> = (0..ps.len())
                .map(|i| z.int_const(&format!("aggf!o{}", i)))
                .collect();
            let int = z.int_sort();
            let dom: Vec<Sort> = (0..arity).map(|_| int.clone()).collect();
            let wf = FuncDecl::new(
                &z,
                &format!("aggf!w{}_{}", self.agg_shapes.len(), f2.name()),
                &dom,
                &int,
            );
            let mut args = vec![x.clone(), y.clone()];
            args.extend(os.iter().cloned());
            let w = wf.apply(&args);
            let mut from = vec![k0.clone()];
            let mut to = vec![w.clone()];
            from.extend(ps.iter().cloned());
            to.extend(os.iter().cloned());
            let a1 = f2.apply(&args);
            let a2 = f.apply(&args);
            if let Some((old, i, present)) = &inserted {
                if old.same(tc2) {
                    // A new key adds at least its source slot. Other slots may have the same key.
                    let fresh = z.and(&[x.le(i), i.lt(&y), present.not()]);
                    let lower = a2.ge(&a1.add(&z.ite(&fresh, &z.int(1), &z.int(0))));
                    new_lemmas.push(z.forall_multi(&args, &lower, &[a1.clone(), a2.clone()]));
                }
            }
            if let Some((old, i)) = &update {
                if old.same(tc2) {
                    to[0] = i.clone();
                    let at = |b: &Ast| z.ite(&b.substitute(&from, &to), &z.int(1), &z.int(0));
                    let delta = at(tc).sub(&at(tc2));
                    let inside = z.and(&[x.le(i), i.lt(&y)]);
                    let exact = a2.eq(&a1.add(&z.ite(&inside, &delta, &z.int(0))));
                    new_lemmas.push(z.forall(&args, &exact, &[a2]));
                    continue;
                }
            }
            let b1 = tc2.substitute(&from, &to);
            let b2 = tc.substitute(&from, &to);
            let body = x
                .lt(&y)
                .implies(&z.or(&[a1.eq(&a2), z.and(&[x.le(&w), w.lt(&y), b1.ne(&b2)])]));
            new_lemmas.push(z.forall_multi(&args, &body, &[a1, a2]));
        }
        self.lemmas.extend(new_lemmas);
        self.agg_shapes
            .push((kind.to_string(), f.clone(), tc.clone(), shape, arity));
    }

    /// Translates sum/count/max/min over lo<=k<hi into an uninterpreted function `F(lo, hi, *outer)` and unrolling lemmas.
    /// At call time, this aggregate's own variable `k` must already be gone from `qstack` (after `quant_exit`).
    /// LB7 (R-6g6-2): z3 rejects a pattern that contains a lambda, so each maximal lambda subterm of an
    /// aggregate bound is replaced by a fresh symbol defined equal to it (verify.py `name_lambdas`).
    /// A lambda over enclosing quantifier variables becomes a function of them.
    fn name_lambdas(&mut self, t: &Ast) -> Ast {
        let mut lams: Vec<Ast> = Vec::new();
        let mut seen: HashSet<u32> = HashSet::new();
        let mut todo = vec![t.clone()];
        while let Some(n) = todo.pop() {
            if !seen.insert(n.id()) {
                continue;
            }
            if n.is_quantifier() {
                // A lambda is the quantifier whose sort is not Bool.
                if !n.sort().is_bool() {
                    lams.push(n);
                }
                continue;
            }
            todo.extend(n.children());
        }
        if lams.is_empty() {
            return t.clone();
        }
        let mut to = Vec::with_capacity(lams.len());
        for lam in &lams {
            let key = lam.sexpr();
            if !self.lam_names.contains_key(&key) {
                let free: Vec<Ast> = self
                    .qstack
                    .iter()
                    .filter(|c| lam.occurs(c))
                    .cloned()
                    .collect();
                let name = format!("!lam!{}", self.lam_names.len()); // leading "!": no user name or fresh() symbol can match
                let app = if free.is_empty() {
                    let c = self.z.constant(&name, &lam.sort());
                    self.lemmas.push(c.eq(lam));
                    c
                } else {
                    let dom: Vec<Sort> = free.iter().map(|c| c.sort()).collect();
                    let app = FuncDecl::new(&self.z, &name, &dom, &lam.sort()).apply(&free);
                    self.lemmas.push(self.z.forall(
                        &free,
                        &app.eq(lam),
                        std::slice::from_ref(&app),
                    ));
                    app
                };
                self.lam_names.insert(key.clone(), app);
            }
            to.push(self.lam_names[&key].clone());
        }
        t.substitute(&lams, &to)
    }

    /// A byte predicate already counting the accumulator (e.g. in a
    /// loop invariant) counts an appended slice independently of its
    /// destination offset. Only transport predicates where every use of
    /// the index is the direct read. An index test like k % 2 would change.
    fn append_counts(&mut self, st: &mut State, g: &[Ast], acc: &Arr, src: &Arr, dst: &Arr) {
        if self.agg_shapes.is_empty() || !self.qstack.is_empty() {
            return;
        }
        let z = self.z.clone();
        let k = z.int_const("agg!k");
        let byte = acc.a.select(&k);
        let zero = z.int(0);
        // A subview's length is hi - lo. Translate its read at k - lo
        // back to the base array at k. No assumption about the lambda's
        // body is needed: shifting both endpoints preserves the count.
        let (lo, hi) = if src.a.is_quantifier() && src.n.decl_name().as_deref() == Some("-") {
            match src.n.children().as_slice() {
                [hi, lo] => (lo.clone(), hi.clone()),
                _ => (zero.clone(), src.n.clone()),
            }
        } else {
            (zero.clone(), src.n.clone())
        };
        let n = self.agg_shapes.len();
        for i in 0..n {
            let (op, f, body, _, arity) = &self.agg_shapes[i];
            if op != "count" || *arity != 2 || !body.has_subterm(&byte) {
                continue;
            }
            let from = std::slice::from_ref(&byte);
            if body.substitute(from, &[zero.clone()]).occurs(&k) {
                continue;
            }
            let before = f.apply(&[zero.clone(), acc.n.clone()]);
            let after = body.substitute(from, &[dst.a.select(&k)]);
            let piece = body.substitute(from, &[src.a.select(&k.sub(&lo)).simplify()]);
            let added = self.aggregate("count", &k, &lo, &hi, &piece);
            let total = self.aggregate("count", &k, &zero, &dst.n, &after);
            self.assume(st, g, total.eq(&before.add(&added)));
        }
    }

    pub fn aggregate(&mut self, kind: &str, k: &Ast, lo: &Ast, hi: &Ast, t: &Ast) -> Ast {
        self.aggregate_range(kind, k, lo, hi, t, false)
    }

    fn aggregate_range(
        &mut self,
        kind: &str,
        k: &Ast,
        lo: &Ast,
        hi: &Ast,
        t: &Ast,
        length_sum: bool,
    ) -> Ast {
        let z = self.z.clone();
        let outer: Vec<Ast> = self
            .qstack
            .iter()
            .filter(|c| t.occurs(c))
            .cloned()
            .collect();
        let k0 = z.int_const("agg!k");
        let ps: Vec<Ast> = (0..outer.len())
            .map(|i| z.int_const(&format!("agg!p{}", i)))
            .collect();

        let mut from = vec![k.clone()];
        let mut to = vec![k0.clone()];
        for (o, p) in outer.iter().zip(ps.iter()) {
            from.push(o.clone());
            to.push(p.clone());
        }
        let tc = t.substitute(&from, &to);
        let key = (kind.to_string(), tc.sexpr(), outer.len());

        // Nested quantifiers get fresh printed names on every visit.
        // A count at the loop head and its next prefix must still use
        // the same function when only those binder names differ.
        let existing = self
            .aggs
            .iter()
            .find(|(kk, _)| *kk == key)
            .map(|(_, f)| f.clone())
            .or_else(|| {
                if !key.1.contains("(exists ") && !key.1.contains("(forall ") {
                    return None;
                }
                self.agg_shapes
                    .iter()
                    .find(|(op, _, body, _, arity)| {
                        op == kind && *arity == outer.len() + 2 && tc.alpha_eq(body)
                    })
                    .map(|(_, f, ..)| f.clone())
            });
        let f = match existing {
            Some(f) => f,
            None => {
                let int = z.int_sort();
                let dom: Vec<Sort> = (0..2 + outer.len()).map(|_| int.clone()).collect();
                let f = FuncDecl::new(&z, &format!("agg!{}{}", kind, self.aggs.len()), &dom, &int);
                self.aggs.push((key.clone(), f.clone()));
                self.agg_frame(kind, &f, &tc, &k0, &ps);
                f
            }
        };

        let body_at = |x: &Ast| -> Ast {
            let mut from = vec![k0.clone()];
            let mut to = vec![x.clone()];
            for (p, o) in ps.iter().zip(outer.iter()) {
                from.push(p.clone());
                to.push(o.clone());
            }
            tc.substitute(&from, &to)
        };
        let val = |x: &Ast| -> Ast {
            let b = body_at(x);
            if kind == "count" {
                z.ite(&b, &z.int(1), &z.int(0))
            } else {
                b
            }
        };
        // The aggregate of the smaller range with element x attached. `empty`: the smaller range is empty.
        let comb = |smaller: &Ast, x: &Ast, empty: &Ast| -> Ast {
            if kind == "sum" || kind == "count" {
                z.ite(empty, &z.int(0), smaller).add(&val(x))
            } else {
                let better = if kind == "max" {
                    smaller.ge(&val(x))
                } else {
                    smaller.le(&val(x))
                };
                z.ite(empty, &val(x), &z.ite(&better, smaller, &val(x)))
            }
        };
        let fa = |a: &Ast, b: &Ast| -> Ast {
            let mut args = vec![a.clone(), b.clone()];
            args.extend(outer.iter().cloned());
            f.apply(&args)
        };

        let fk = (kind.to_string(), f.name().to_string());
        if !self.lemma_fn_keys.contains(&fk) {
            // Empty range: sum/count is 0 (no new terms are created, so no matching loop)
            self.lemma_fn_keys.insert(fk);
            if kind == "sum" || kind == "count" {
                let x = z.int_const("agg!x");
                let y = z.int_const("agg!y");
                let os: Vec<Ast> = (0..outer.len())
                    .map(|i| z.int_const(&format!("agg!o{}", i)))
                    .collect();
                let mut args = vec![x.clone(), y.clone()];
                args.extend(os.iter().cloned());
                let fapp = f.apply(&args);
                let mut bound = vec![x.clone(), y.clone()];
                bound.extend(os.iter().cloned());
                let mut body = y.le(&x).implies(&fapp.raw_eq(&z.int(0)));
                // Give derived subranges a lower bound for prefix proofs.
                // On strided record fields this extra fact for every range
                // exhausts the solver on parent links. Explicit counts keep
                // their bounds and the range split is unchanged.
                if kind == "count"
                    && !tc.children().iter().any(|term| {
                        term.decl_name().as_deref() == Some("select")
                            && term
                                .children()
                                .get(1)
                                .and_then(strided_index_point)
                                .is_some_and(|i| i.same(&k0))
                    })
                {
                    body = z.and(&[body, fapp.ge_i(0)]);
                }
                self.lemmas.push(z.forall(&bound, &body, &[fapp.clone()]));
            }
            if kind == "count" {
                // LG19 (R03L-G2): range split, count(lo, hi) == count(lo, m) + count(m, hi) for lo <= m <= hi. Every
                // trigger pairs two existing terms, and the instance only adds a term over their endpoints, so the
                // endpoint set never grows and there is no matching loop.
                let x = z.int_const("agg!x");
                let m = z.int_const("agg!m");
                let y = z.int_const("agg!y");
                let os: Vec<Ast> = (0..outer.len())
                    .map(|i| z.int_const(&format!("agg!o{}", i)))
                    .collect();
                let ap = |a: &Ast, b: &Ast| -> Ast {
                    let mut args = vec![a.clone(), b.clone()];
                    args.extend(os.iter().cloned());
                    f.apply(&args)
                };
                let (fxy, fxm, fmy) = (ap(&x, &y), ap(&x, &m), ap(&m, &y));
                let mut bound = vec![x.clone(), m.clone(), y.clone()];
                bound.extend(os.iter().cloned());
                let body = z
                    .and(&[x.le(&m), m.le(&y)])
                    .implies(&fxy.eq(&fxm.add(&fmy)));
                self.split_lemmas.push(z.forall_groups(
                    &bound,
                    &body,
                    &[vec![&fxm, &fmy], vec![&fxy, &fxm], vec![&fxy, &fmy]],
                ));
            }
        }

        let (lo_n, hi_n) = (self.name_lambdas(lo), self.name_lambdas(hi));
        let (lo, hi) = (&lo_n, &hi_n);
        let app = fa(lo, hi);
        let mut facts: Vec<Ast> = Vec::new();
        if kind == "count" {
            facts.push(
                lo.lt(hi)
                    .implies(&z.and(&[app.ge_i(0), app.le(&hi.sub(lo))])),
            );
            // A matching slot witnesses a positive category count. On shifted
            // reads the extra quantifier can keep generating new indices.
            if outer.len() == 1
                && t.decl_name().as_deref() == Some("=")
                && t.children().iter().any(|side| side.same(&outer[0]))
                && direct_slot_reads(t, k)
            {
                let inside = z.and(&[lo.le(k), k.lt(hi)]);
                let absent = z.forall(std::slice::from_ref(k), &inside.implies(&t.not()), &[]);
                facts.push(app.eq(&z.int(0)).implies(&absent));
            }
        }
        if length_sum && self.qstack.is_empty() {
            // A loop may spend the current item's budget as well as the earlier prefix.
            // Lengths outside an array are unconstrained. Require nonnegativity over
            // this exact interval, even for a sum that looks like a length calculation.
            let m = z.int_const("agg!prefix");
            let in_range = z.and(&[lo.le(&m), m.lt(hi)]);
            let item = val(&m);
            let prefix = fa(lo, &m);
            let nonnegative = z.forall(
                std::slice::from_ref(&m),
                &in_range.implies(&item.ge_i(0)),
                &[],
            );
            // When several budgets share one limit, no other group
            // can cancel this one, even at an arbitrary starting row.
            let fits = in_range.implies(&z.and(&[prefix.ge_i(0), prefix.add(&item).le(&app)]));
            facts.push(
                nonnegative.implies(&z.and(&[app.ge_i(0), z.forall(&[m], &fits, &[prefix])])),
            );
        }
        let bound_lo = self.qstack.iter().any(|c| lo.occurs(c));
        let bound_hi = self.qstack.iter().any(|c| hi.occurs(c));
        // Unroll by moving only one end: so the quantified lemma does not match its own output again.
        if !bound_hi {
            // A chars() step consumes up to four bytes. Relate the
            // two prefixes directly for each possible step, without
            // recursive triggers. The equality guard is required even
            // when the expression looks like an iterator advance.
            if kind == "count" && hi.decl_name().as_deref() == Some("+") {
                let args = hi.children();
                if let [start, step] = args.as_slice() {
                    // Include a user helper's returned step. Its name
                    // only selects the optimization, never the width.
                    if step
                        .decl_name()
                        .is_some_and(|n| n.starts_with("~str_char_width!") || n.starts_with("ret_"))
                    {
                        let mut total = fa(lo, start);
                        for i in 0..4 {
                            total = total.add(&val(&start.add_i(i)));
                            let guard = z.and(&[lo.le(start), hi.eq(&start.add_i(i + 1))]);
                            facts.push(guard.implies(&app.eq(&total)));
                        }
                    }
                }
            }
            let hm1 = hi.sub_i(1);
            facts.push(
                lo.lt(hi)
                    .implies(&app.eq(&comb(&fa(lo, &hm1), &hm1, &hm1.le(lo)))),
            );
            facts.push(
                lo.le(hi)
                    .implies(&fa(lo, &hi.add_i(1)).eq(&comb(&app, hi, &hi.le(lo)))),
            );
        }
        if !bound_lo {
            let lp1 = lo.add_i(1);
            facts.push(
                lo.lt(hi)
                    .implies(&app.eq(&comb(&fa(&lp1, hi), lo, &hi.le(&lp1)))),
            );
            let lm1 = lo.sub_i(1);
            facts.push(
                lo.le(hi)
                    .implies(&fa(&lm1, hi).eq(&comb(&app, &lm1, &hi.le(lo)))),
            );
        }
        if !facts.is_empty() {
            let mut l = z.and(&facts);
            let bs: Vec<Ast> = self
                .qstack
                .iter()
                .filter(|c| outer.iter().any(|o| c.same(o)) || lo.occurs(c) || hi.occurs(c))
                .cloned()
                .collect();
            if !bs.is_empty() {
                l = z.forall(&bs, &l, std::slice::from_ref(&app));
            }
            let lk = l.sexpr();
            if self.lemma_text_keys.insert(lk) {
                self.lemmas.push(l);
            }
        }
        app
    }

    // =========================================================================================
    // Expressions (`ev` at line 345)
    // =========================================================================================

    /// `ev` with `st.env` as the snapshot (the env=None call).
    fn ev0(&mut self, e: &Expr, st: &mut State, g: &[Ast], code: bool) -> R<Val> {
        // R-6g-1: nested inout calls update st in place. Their arrays occur nowhere
        // else in the statement, so other operands can still read the entry snapshot.
        let env = st.env.clone();
        self.ev(e, st, g, code, &env)
    }

    fn ev0_ast(&mut self, e: &Expr, st: &mut State, g: &[Ast], code: bool) -> R<Ast> {
        let v = self.ev0(e, st, g, code)?;
        Ok(v.try_ast()?.clone())
    }

    /// P18a (RUST_PARITY §15.3, §15.5): IEEE binary64 operators. Arithmetic rounds once (RNE) and has no obligation;
    /// comparisons are IEEE (false on NaN, -0.0 == 0.0). A non-constant product, quotient or sum of two variables is
    /// recorded so that an unknown result names the P18b boundary.
    fn fp_binary(&mut self, op: &str, l: &Ast, r: &Ast, le: &Expr, re: &Expr) -> Val {
        let literal = |e: &Expr| match e {
            Expr::IntLit(x) if x.ty.as_deref() == Some("f64") => x
                .value
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v >= 0.0),
            _ => None,
        };
        if matches!(op, "<" | "<=" | ">" | ">=") {
            let asc = matches!(op, "<" | "<=");
            for (x, upper, endpoint) in [(l, asc, literal(re)), (r, !asc, literal(le))] {
                let Some(k) = endpoint else { continue };
                // A subsequent branch test can be tighter than the input
                // bound but false on the very path we need to prove.
                let slot = (x.id(), upper);
                if self.fp_endpoints.get(&slot) == Some(&k) {
                    continue;
                }
                self.fp_endpoints
                    .entry(slot)
                    .and_modify(|prev| {
                        if upper {
                            *prev = prev.max(k);
                        } else if *prev == 0.0 || (k > 0.0 && k < *prev) {
                            *prev = k;
                        }
                    })
                    .or_insert(k);
                // A cast to binary64 preserves a weak inequality against an
                // exactly representable integer. Check the source width first.
                if k.fract() == 0.0 && k <= (1u64 << 53) as f64 {
                    if let Some((_, i)) = self.fp_casts.iter().find(|(t, _)| t.id() == x.id()) {
                        let z = &self.z;
                        let (pre, post) = if upper {
                            (
                                z.and(&[i.ge_i(i64::MIN), i.le_i(k as i64)]),
                                x.fp_le(&z.fp_val(k)),
                            )
                        } else {
                            (
                                z.and(&[i.ge_i(k as i64), i.le_i(i64::MAX)]),
                                x.fp_ge(&z.fp_val(k)),
                            )
                        };
                        self.fp_bound(pre.implies(&post));
                    }
                }
            }
        }
        let rne = self.z.fp_rne();
        match op {
            "==" => Val::Bool(l.fp_eq(r)),
            "!=" => Val::Bool(l.fp_eq(r).not()),
            "<" => Val::Bool(l.fp_lt(r)),
            "<=" => Val::Bool(l.fp_le(r)),
            ">" => Val::Bool(l.fp_gt(r)),
            ">=" => Val::Bool(l.fp_ge(r)),
            _ => {
                let t = l.fp_arith(op, &rne, r);
                let (lc, rc) = (fp_constant(le), fp_constant(re));
                if !lc && !rc {
                    self.fp_var_arith = true;
                    self.fp_arith_facts(op, l, r, &t);
                } else {
                    self.fp_midpoint_facts(op, l, r, le, re, &t);
                }
                // Monotonicity on nonnegative intervals. Use the same IEEE
                // operation and rounding mode as the source at the endpoints.
                if !(lc && rc) && matches!(op, "+" | "*" | "/") {
                    let a = literal(le).or_else(|| self.fp_endpoints.get(&(l.id(), true)).copied());
                    let b = literal(re)
                        .or_else(|| self.fp_endpoints.get(&(r.id(), op != "/")).copied());
                    if let (Some(a), Some(b)) = (a, b.filter(|&v| op != "/" || v > 0.0)) {
                        if lc || rc {
                            self.fp_register(&t);
                        }
                        let z = &self.z;
                        let (lo, a, b) = (z.fp_val(0.0), z.fp_val(a), z.fp_val(b));
                        let end = a.fp_arith(op, &rne, &b).simplify();
                        let right = if op == "/" {
                            r.fp_ge(&b)
                        } else {
                            z.and(&[r.fp_ge(&lo), r.fp_le(&b)])
                        };
                        let pre = z.and(&[l.fp_ge(&lo), l.fp_le(&a), right]);
                        self.fp_bound(pre.implies(&z.and(&[t.fp_ge(&lo), t.fp_le(&end)])));
                    }
                }
                Val::Fp(t)
            }
        }
    }

    fn fp_bound(&mut self, fact: Ast) {
        if self.fp_bounds.insert(fact.id()) {
            self.fp_facts.push(fact);
        }
    }

    /// P18b: register `t` for the abstract attempt; false when it is already registered (its facts exist).
    fn fp_register(&mut self, t: &Ast) -> bool {
        if self.fp_terms.iter().any(|(u, _)| u.id() == t.id()) {
            return false;
        }
        let v = self.z.constant(
            &format!("fp_term!{}", self.fp_terms.len()),
            &self.z.fp_sort(),
        );
        self.fp_terms.push((t.clone(), v));
        true
    }

    /// P18b (RUST_PARITY 18.2): the nan, notnan, range, order, sign, unit and mono facts of `t = fl(l op r)`.
    fn fp_arith_facts(&mut self, op: &str, l: &Ast, r: &Ast, t: &Ast) {
        if !matches!(op, "+" | "-" | "*" | "/") || !self.fp_register(t) {
            return;
        }
        let z = &self.z;
        let zero = z.fp_val(0.0);
        let one = z.fp_val(1.0);
        let nn = |x: &Ast| x.fp_is_nan().not();
        let fin = |x: &Ast| z.and(&[x.fp_is_nan().not(), x.fp_is_infinite().not()]);
        let mut f: Vec<Ast> = Vec::new();
        // nan: NaN propagates through + - * /
        f.push(
            z.or(&[l.fp_is_nan(), r.fp_is_nan()])
                .implies(&t.fp_is_nan()),
        );
        // notnan: finite operands (and a divisor of neither zero) give no NaN
        let mut pre = vec![fin(l), fin(r)];
        if op == "/" {
            pre.push(r.fp_is_zero().not());
        }
        f.push(z.and(&pre).implies(&nn(t)));
        if matches!(op, "+" | "-") {
            // Adding or subtracting a finite value cannot make an infinity NaN.
            for (x, y) in [(l, r), (r, l)] {
                f.push(z.and(&[fin(x), nn(y)]).implies(&nn(t)));
            }
        }
        // range: bounded finite operands give a finite result
        if op != "/" {
            let k = z.fp_val(if op == "*" {
                2f64.powi(511)
            } else {
                2f64.powi(1022)
            });
            f.push(
                z.and(&[fin(l), fin(r), l.fp_abs().fp_le(&k), r.fp_abs().fp_le(&k)])
                    .implies(&fin(t)),
            );
        }
        match op {
            "+" => {
                for (x, y) in [(l, r), (r, l)] {
                    f.push(z.and(&[y.fp_ge(&zero), nn(t)]).implies(&t.fp_ge(x)));
                    f.push(z.and(&[y.fp_le(&zero), nn(t)]).implies(&t.fp_le(x)));
                }
            }
            "-" => {
                f.push(
                    z.and(&[fin(l), fin(r), l.fp_ge(&zero), r.fp_ge(&zero)])
                        .implies(&t.fp_abs().fp_le(&z.ite(&l.fp_ge(r), l, r))),
                );
                f.push(z.and(&[r.fp_ge(&zero), nn(t)]).implies(&t.fp_le(l)));
                f.push(z.and(&[r.fp_le(&zero), nn(t)]).implies(&t.fp_ge(l)));
                f.push(z.and(&[l.fp_ge(r), nn(t)]).implies(&t.fp_ge(&zero)));
            }
            "*" => {
                f.push(
                    z.and(&[l.fp_ge(&zero), r.fp_ge(&zero), nn(t)])
                        .implies(&t.fp_ge(&zero)),
                );
                for (x, y) in [(l, r), (r, l)] {
                    f.push(
                        z.and(&[x.fp_ge(&zero), x.fp_le(&one), y.fp_ge(&zero), nn(t)])
                            .implies(&t.fp_le(y)),
                    );
                }
            }
            _ => {
                let source = |v: &Ast| {
                    self.fp_casts
                        .iter()
                        .find(|(term, _)| term.id() == v.id())
                        .map(|(_, i)| i)
                };
                let divisor = source(r);
                // Reserve extra range facts for bounded magnitudes and integer
                // scales. A zero lower bound alone admits both signed zeros.
                // Keep the base P18b search intact for unbounded comparisons.
                if divisor.is_some()
                    || self
                        .fp_endpoints
                        .get(&(l.id(), true))
                        .is_some_and(|&x| x > 0.0)
                    || self
                        .fp_endpoints
                        .get(&(r.id(), false))
                        .is_some_and(|&x| x > 0.0)
                {
                    f.push(
                        z.and(&[l.fp_ge(&zero), l.fp_le(r), r.fp_gt(&zero), fin(r)])
                            .implies(&z.and(&[t.fp_ge(&zero), t.fp_le(&one)])),
                    );
                    f.push(
                        z.and(&[fin(l), l.fp_ge(&zero), r.fp_ge(&one)])
                            .implies(&t.fp_le(l)),
                    );
                    f.push(z.and(&[fin(l), r.fp_eq(&one)]).implies(&t.eq(l)));
                }
                f.push(
                    z.and(&[l.fp_ge(&zero), r.fp_gt(&zero), nn(t)])
                        .implies(&t.fp_ge(&zero)),
                );
                if let (Some(n), Some(d)) = (source(l), divisor) {
                    // Both conversions are exact here. RNE preserves the weak order of n/d
                    // against the representable boundaries 0 and 1, including equality.
                    let exact = z.and(&[n.ge_i(0), n.le_i(1 << 53), d.gt_i(0), d.le_i(1 << 53)]);
                    f.push(exact.implies(&t.fp_ge(&zero)));
                    f.push(z.and(&[exact.clone(), n.ge(d)]).implies(&t.fp_ge(&one)));
                    f.push(z.and(&[exact, n.le(d)]).implies(&t.fp_le(&one)));
                }
            }
        }
        // mono: an earlier term of the same op over a shared operand term (AST identity, never fp.eq)
        for (op2, l2, r2, t2) in &self.fp_shapes {
            if self.fp_pairs >= FP_PAIR_CAP {
                break;
            }
            if op2 != op {
                continue;
            }
            // (a, b, c, increasing): t = fl(a op c), t2 = fl(b op c), or c - a / c - b (decreasing)
            let pair = match op {
                "+" | "*" => [(l, r), (r, l)]
                    .into_iter()
                    .flat_map(|(a, c)| {
                        [(l2, r2), (r2, l2)]
                            .into_iter()
                            .map(move |(b, c2)| (a, b, c, c2))
                    })
                    .find(|(_, _, c, c2)| c.id() == c2.id())
                    .map(|(a, b, c, _)| (a, b, c, true)),
                "-" if r.id() == r2.id() => Some((l, l2, r, true)),
                "-" if l.id() == l2.id() => Some((r, r2, l, false)),
                "/" if r.id() == r2.id() => Some((l, l2, r, true)),
                _ => None,
            };
            let Some((a, b, c, inc)) = pair else { continue };
            let mut base = vec![nn(t), nn(t2)];
            match op {
                "*" => base.push(c.fp_ge(&zero)),
                "/" => base.push(c.fp_gt(&zero)),
                _ => {}
            }
            let (lo_hi, hi_lo) = if inc {
                (t.fp_le(t2), t2.fp_le(t))
            } else {
                (t.fp_ge(t2), t2.fp_ge(t))
            };
            let mut p1 = base.clone();
            p1.push(a.fp_le(b));
            let mut p2 = base;
            p2.push(b.fp_le(a));
            f.push(z.and(&p1).implies(&lo_hi));
            f.push(z.and(&p2).implies(&hi_lo));
            self.fp_pairs += 1;
        }
        self.fp_shapes
            .push((op.to_string(), l.clone(), r.clone(), t.clone()));
        self.fp_facts.extend(f);
    }

    /// P18b midpoint (RUST_PARITY 18.2): `m = fl(s / 2.0)` or `fl(s * 0.5)` (either side) of a registered `s = fl(a + b)`
    /// lies between `a` and `b` when `a`, `b` and `s` are finite.
    fn fp_midpoint_facts(&mut self, op: &str, l: &Ast, r: &Ast, le: &Expr, re: &Expr, t: &Ast) {
        let lit = |e: &Expr| match e {
            Expr::IntLit(x) if x.ty.as_deref() == Some("f64") => x.value.parse::<f64>().ok(),
            _ => None,
        };
        let s = match op {
            "/" if lit(re) == Some(2.0) => l,
            "*" if lit(re) == Some(0.5) => l,
            "*" if lit(le) == Some(0.5) => r,
            _ => return,
        };
        let Some((a, b)) = self
            .fp_shapes
            .iter()
            .find(|(o, _, _, u)| o == "+" && u.id() == s.id())
            .map(|(_, a, b, _)| (a.clone(), b.clone()))
        else {
            return;
        };
        if !self.fp_register(t) {
            return;
        }
        let z = &self.z;
        let fin = |x: &Ast| z.and(&[x.fp_is_nan().not(), x.fp_is_infinite().not()]);
        let pre = [fin(&a), fin(&b), fin(s)];
        let mut p1 = pre.to_vec();
        p1.push(a.fp_le(&b));
        let mut p2 = pre.to_vec();
        p2.push(b.fp_le(&a));
        let f1 = z.and(&p1).implies(&z.and(&[a.fp_le(t), t.fp_le(&b)]));
        let f2 = z.and(&p2).implies(&z.and(&[b.fp_le(t), t.fp_le(&a)]));
        self.fp_facts.push(f1);
        self.fp_facts.push(f2);
    }

    /// P18b cast (RUST_PARITY 18.2): `t = f64(i)` for an i64-range `i` is finite, has the sign of `i`, and two casts
    /// keep the order of their (both in range) integers.
    fn fp_cast_facts(&mut self, i: &Ast, t: &Ast) {
        if self.fp_casts.iter().any(|(u, _)| u.id() == t.id()) {
            return;
        }
        if !i.is_numeral() && self.fp_register(t) {
            let z = &self.z;
            let zero = z.fp_val(0.0);
            let inr = |x: &Ast| {
                z.and(&[
                    x.ge(&z.int_str("-9223372036854775808")),
                    x.le(&z.int_str("9223372036854775807")),
                ])
            };
            let mut f = vec![
                inr(i).implies(&z.and(&[t.fp_is_nan().not(), t.fp_is_infinite().not()])),
                inr(i).implies(&z.and(&[
                    t.fp_ge(&z.fp_val(-9223372036854775808.0)),
                    t.fp_le(&z.fp_val(9223372036854775808.0)),
                ])),
                z.and(&[inr(i), i.ge(&z.int(0))]).implies(&t.fp_ge(&zero)),
                z.and(&[inr(i), i.le(&z.int(0))]).implies(&t.fp_le(&zero)),
                z.and(&[inr(i), i.ge_i(1)])
                    .implies(&t.fp_ge(&z.fp_val(1.0))),
                i.eq(&z.int(1)).implies(&t.eq(&z.fp_val(1.0))),
            ];
            // Half-up rounding followed by an i64 conversion and a cast back to f64.
            // Below 2^52 both adjacent integers are exact. The fraction is exact by
            // Sterbenz for x >= 1 (otherwise subtracting zero), and the selected
            // integer and x are within a factor of two unless the integer is zero.
            // Thus both signed errors are exact, with the half tie on the upper side.
            for (op, x, floor, frac) in self.fp_shapes.iter().rev().take(FP_PAIR_CAP) {
                if op != "-" || !floor.same(&x.fp_round_integral(&z.fp_rtn())) {
                    continue;
                }
                let half = z.fp_val(0.5);
                let up = frac.fp_ge(&half);
                let next = floor.fp_arith("+", &z.fp_rne(), &z.fp_val(1.0));
                let cast = |v: &Ast| v.fp_to_sbv(&z.fp_rtz(), 64).bv2int(true);
                let branch = if i.same(&cast(&z.ite(&up, &next, floor))) {
                    z.bool_val(true)
                } else if i.same(&cast(floor)) {
                    up.not()
                } else if i.same(&cast(&next)) {
                    up
                } else {
                    continue;
                };
                let pre = z.and(&[
                    x.fp_ge(&zero),
                    x.fp_lt(&z.fp_val((1u64 << 52) as f64)),
                    branch,
                ]);
                let error = z.and(&[
                    t.fp_arith("-", &z.fp_rne(), x).fp_le(&half),
                    x.fp_arith("-", &z.fp_rne(), t).fp_lt(&half),
                ]);
                f.push(pre.implies(&error));
            }
            for (t2, j) in &self.fp_casts {
                if self.fp_pairs >= FP_PAIR_CAP {
                    break;
                }
                if j.is_numeral() {
                    continue;
                }
                f.push(z.and(&[inr(i), inr(j), i.le(j)]).implies(&t.fp_le(t2)));
                f.push(z.and(&[inr(i), inr(j), j.le(i)]).implies(&t2.fp_le(t)));
                f.push(z.and(&[inr(i), i.eq(j)]).implies(&t.eq(t2)));
                self.fp_pairs += 1;
            }
            self.fp_facts.extend(f);
        }
        self.fp_casts.push((t.clone(), i.clone()));
    }

    fn ev_ast(&mut self, e: &Expr, st: &mut State, g: &[Ast], code: bool, env: &Env) -> R<Ast> {
        let v = self.ev(e, st, g, code, env)?;
        Ok(v.try_ast()?.clone())
    }

    /// verify.py `ev(e, st, g, code, env)`. code=True: checks executable arithmetic and cast ranges.
    pub(crate) fn ev(
        &mut self,
        e: &Expr,
        st: &mut State,
        g: &[Ast],
        code: bool,
        env: &Env,
    ) -> R<Val> {
        self.ev_with_index(e, st, g, code, env, None)
    }

    // A direct projection can reuse its record index guard without walking the index
    // again. Nested expressions use ev, so they never overwrite the outer guard.
    fn ev_with_index(
        &mut self,
        e: &Expr,
        st: &mut State,
        g: &[Ast],
        code: bool,
        env: &Env,
        index_guard: Option<&mut Option<Ast>>,
    ) -> R<Val> {
        let model: &'a Model = self.model;
        let value: R<Val> = match e {
            Expr::Spent(_) => Ok(st.env.get("spent").clone()),
            // P18a: the exact binary64 value the lexer rounded to (RNE)
            Expr::IntLit(x) if x.ty.as_deref() == Some("f64") => {
                let v = x
                    .value
                    .parse::<f64>()
                    .map_err(|_| format!("f64 literal {}", x.value))?;
                let fp = if v.is_finite() && v.to_bits() != (-0.0f64).to_bits() {
                    self.z.fp_val(v)
                } else {
                    int_const(&self.z, i128::from(v.to_bits()))
                        .int2bv(64)
                        .fp_from_bv()
                };
                Ok(Val::Fp(fp))
            }
            Expr::IntLit(x) => Ok(Val::Int(self.z.int_str(&norm_int(&x.value)))),
            Expr::BoolLit(x) => Ok(Val::Bool(self.z.bool_val(x.value))),
            Expr::StrLit(x) => {
                // The parser represents a static empty view as a literal with no bytes.
                let empty_elem = if x.empty {
                    x.ty.as_deref()
                        .and_then(pruv_core::typeinfo::array_elem_name)
                        .and_then(Elem::from_name)
                } else {
                    None
                };
                if let Some(elem) = empty_elem {
                    let zero = if elem == Elem::Bool {
                        self.z.bool_val(false)
                    } else {
                        self.z.int(0)
                    };
                    let a = self.z.const_array(&self.z.int_sort(), &zero);
                    return Ok(Val::Arr(Arr::new(
                        a,
                        self.z.int(0),
                        "literal".to_string(),
                        elem,
                    )));
                }
                // G2 B1: constant byte array.
                let mut a = self.z.const_array(&self.z.int_sort(), &self.z.int(0));
                for (i, b) in x.value.iter().enumerate() {
                    a = a.store(&self.z.int(i as i64), &self.z.int(*b as i64));
                }
                let value = Val::Arr(Arr::new(
                    a,
                    self.z.int(x.value.len() as i64),
                    "literal".to_string(),
                    Elem::U8,
                ));
                self.assume_str_utf8(st, g, &Ty::Str, &value);
                Ok(value)
            }
            Expr::Var(x) => {
                let value = env
                    .try_get(&x.name)
                    .cloned()
                    .ok_or_else(|| format!("'{}'", x.name))?;
                // Loop havoc represents a mutable str as a fresh byte array.
                if self.utf8_aware && self.t(x.ty.as_deref()) == Some(Ty::Str) {
                    self.assume_str_utf8(st, g, &Ty::Str, &value);
                }
                Ok(value)
            }
            Expr::Unary(x) => {
                let v = self.ev(&x.operand, st, g, code, env)?;
                if let Val::Fp(f) = &v {
                    return Ok(Val::Fp(f.fp_neg())); // P18a: IEEE negation, exact, no obligation
                }
                let v = v.try_ast()?.clone();
                if x.op == "!" {
                    return Ok(Val::Bool(v.not()));
                }
                if x.op == "~" {
                    return Ok(Val::Int(v.neg().sub(&self.z.int(1))));
                }
                if code {
                    let width = expr_int_width(x.ty.as_deref());
                    let ob = in_int_range(&self.z, &v.neg(), width);
                    self.prove_core(
                        st,
                        g,
                        &ob,
                        pos(e),
                        "overflow",
                        "no overflow in unary -",
                        None,
                    );
                }
                Ok(Val::Int(v.neg()))
            }
            Expr::Binary(x) => {
                let op = x.op.as_str();
                if op == "&&" || op == "||" || op == "==>" {
                    let l = self.ev_ast(&x.left, st, g, code, env)?;
                    let mut g2: Vec<Ast> = g.to_vec();
                    g2.push(if op != "||" { l.clone() } else { l.not() });
                    let r = self.ev_ast(&x.right, st, &g2, code, env)?;
                    let res = if op == "&&" {
                        self.z.and(&[l, r])
                    } else if op == "||" {
                        self.z.or(&[l, r])
                    } else {
                        l.implies(&r)
                    };
                    return Ok(Val::Bool(res));
                }
                let lv = self.ev(&x.left, st, g, code, env)?;
                let r = self.ev_ast(&x.right, st, g, code, env)?;
                if let Val::Fp(l) = &lv {
                    return Ok(self.fp_binary(op, l, &r, &x.left, &x.right));
                }
                let l = lv.try_ast()?.clone();
                if let Some(w) =
                    x.ty.as_deref()
                        .and_then(intwidth::native_bit_width)
                        .filter(|_| bit_operator(op))
                {
                    let shift = matches!(op, "<<" | ">>");
                    if code && shift {
                        let ok = self.z.and(&[r.ge_i(0), r.lt_i(i64::from(w.bits))]);
                        self.prove_core(
                            st,
                            g,
                            &ok,
                            pos(e),
                            "shift_range",
                            &format!("shift count in 0..{} in `{}`", w.bits, op),
                            None,
                        );
                    }
                    if let Some(factor) = shift_factor(&x.right).filter(|_| shift) {
                        let scale = int_const(&self.z, factor);
                        if op == ">>" {
                            return Ok(Val::Int(l.div(&scale)));
                        }
                        let min = int_const(&self.z, w.min);
                        let modulus = int_const(&self.z, 1i128 << w.bits);
                        return Ok(Val::Int(l.mul(&scale).sub(&min).modulo(&modulus).add(&min)));
                    }
                    let a = l.int2bv(w.bits);
                    let b = r.int2bv(w.bits);
                    let word = match op {
                        "&" => a.bvand(&b),
                        "|" => a.bvor(&b),
                        "^" => a.bvxor(&b),
                        "<<" => a.bvshl(&b),
                        _ if w.signed => a.bvashr(&b),
                        _ => a.bvlshr(&b),
                    };
                    return Ok(Val::Int(word.bv2int(w.signed)));
                }
                if bit_operator(op) && x.ty.as_deref() == Some("u64") {
                    // SD-LANG-4 (R-6p-20): u64 bit operations on the unsigned 64-bit pattern; a shift count is in
                    // 0..64 and `<<` keeps every bit (the result is the product by 2^k inside u64)
                    let shift = matches!(op, "<<" | ">>");
                    if code && shift {
                        let ob = self.z.and(&[r.ge_i(0), r.lt_i(64)]);
                        self.prove_core(
                            st,
                            g,
                            &ob,
                            pos(e),
                            "shift_range",
                            &format!("shift count in 0..64 in `{}`", op),
                            None,
                        );
                    }
                    let top = self.z.int_str("18446744073709551616");
                    // a literal count is a product/quotient: in code the operand is a proven u64, in a contract the
                    // u64 domain (dom) proves 0 <= operand < 2^64 and that `<<` keeps every bit
                    if let Some(factor) = shift_factor(&x.right).filter(|_| shift) {
                        let factor = self.z.int_str(&factor.to_string());
                        let value = if op == "<<" {
                            l.mul(&factor)
                        } else {
                            l.div(&factor)
                        };
                        if code && op == "<<" {
                            self.prove_core(
                                st,
                                g,
                                &value.lt(&top),
                                pos(e),
                                "overflow",
                                "no u64 overflow in `<<`",
                                None,
                            );
                        }
                        return Ok(Val::Int(value));
                    }
                    let (a, k) = (l.int2bv(64), r.int2bv(64));
                    let word = match op {
                        "&" => a.bvand(&k),
                        "|" => a.bvor(&k),
                        "^" => a.bvxor(&k),
                        "<<" => a.bvshl(&k),
                        _ => a.bvlshr(&k),
                    };
                    if code && op == "<<" {
                        self.prove_core(
                            st,
                            g,
                            &word.bvlshr(&k).raw_eq(&a),
                            pos(e),
                            "overflow",
                            "no u64 overflow in `<<`",
                            None,
                        );
                    }
                    let value = word.bv2int(false);
                    if code {
                        let z0 = self.z.int(0);
                        self.assume(st, g, self.z.and(&[value.ge(&z0), value.lt(&top)]));
                        match op {
                            "&" => self.assume(st, g, self.z.and(&[value.le(&l), value.le(&r)])),
                            "|" => self.assume(
                                st,
                                g,
                                self.z
                                    .and(&[value.le(&l.add(&r)), value.ge(&l), value.ge(&r)]),
                            ),
                            "^" => self.assume(st, g, value.le(&l.add(&r))),
                            ">>" => self.assume(st, g, value.le(&l)),
                            _ => {}
                        }
                    }
                    return Ok(Val::Int(value));
                }
                if bit_operator(op) {
                    let shift = matches!(op, "<<" | ">>");
                    if code && shift {
                        let ob = self.z.and(&[r.ge_i(0), r.lt_i(64)]);
                        self.prove_core(
                            st,
                            g,
                            &ob,
                            pos(e),
                            "shift_range",
                            &format!("shift count in 0..64 in `{}`", op),
                            None,
                        );
                    }
                    if let Some(factor) = shift_factor(&x.right).filter(|_| shift) {
                        let factor = self.z.int_str(&factor.to_string());
                        let value = if op == "<<" {
                            l.mul(&factor)
                        } else {
                            l.div(&factor)
                        };
                        if code && op == "<<" {
                            self.prove_core(
                                st,
                                g,
                                &in_range(&self.z, &value),
                                pos(e),
                                "overflow",
                                "no i64 overflow in `<<`",
                                None,
                            );
                        }
                        return Ok(Val::Int(value));
                    }
                    // L-gaps 18 (4.4zc-WL): an operand that is a loaded word or a bit result keeps its pattern.
                    let (a, sa) = self.bit_operand(&l, st, g, code);
                    let (k, sk) = self.bit_operand(&r, st, g, code);
                    let word = match op {
                        "&" => a.bvand(&k),
                        "|" => a.bvor(&k),
                        "^" => a.bvxor(&k),
                        "<<" => a.bvshl(&k),
                        _ => a.bvashr(&k),
                    };
                    if code && op == "<<" {
                        self.prove_core(
                            st,
                            g,
                            &word.bvashr(&k).raw_eq(&a),
                            pos(e),
                            "overflow",
                            "no i64 overflow in `<<`",
                            None,
                        );
                    }
                    let u = word.bv2int(false);
                    let value = self.z.ite(
                        &u.raw_lt(&self.z.int_str("9223372036854775808")),
                        &u,
                        &u.sub(&self.z.int_str("18446744073709551616")),
                    );
                    if code && (sa || sk) && !self.bv_shadow.contains_key(&value.id()) {
                        self.bv_shadow
                            .insert(value.id(), (value.clone(), word.clone(), Vec::new()));
                    }
                    if code {
                        self.assume(st, g, in_range(&self.z, &value));
                        let nonnegative = self.z.and(&[value.ge_i(0), value.le(&l)]);
                        match op {
                            "&" => {
                                self.assume(
                                    st,
                                    g,
                                    r.ge_i(0)
                                        .implies(&self.z.and(&[value.ge_i(0), value.le(&r)])),
                                );
                                self.assume(st, g, l.ge_i(0).implies(&nonnegative));
                                let mask = low_mask_modulus(&x.right)
                                    .map(|m| (&l, m))
                                    .or_else(|| low_mask_modulus(&x.left).map(|m| (&r, m)));
                                if let Some((arg, m)) = mask {
                                    self.assume(
                                        st,
                                        g,
                                        arg.ge_i(0).implies(&value.eq(&arg.modulo(&self.z.int(m)))),
                                    );
                                }
                            }
                            "|" | "^" => {
                                let fact = self
                                    .z
                                    .and(&[l.ge_i(0), r.ge_i(0)])
                                    .implies(&self.z.and(&[value.ge_i(0), value.le(&l.add(&r))]));
                                self.assume(st, g, fact);
                            }
                            ">>" => {
                                self.assume(st, g, l.ge_i(0).implies(&nonnegative));
                                self.assume(
                                    st,
                                    g,
                                    l.lt_i(0)
                                        .implies(&self.z.and(&[value.ge(&l), value.lt_i(0)])),
                                );
                            }
                            _ => {}
                        }
                        if shift {
                            self.assume(st, g, r.raw_eq(&self.z.int(0)).implies(&value.eq(&l)));
                        }
                    }
                    return Ok(Val::Int(value));
                }
                let res = match op {
                    "+" => l.add(&r),
                    "-" => l.sub(&r),
                    "*" => l.mul(&r),
                    "/" | "%" | "@div" | "@rem" => {
                        let width = expr_int_width(x.ty.as_deref());
                        if code {
                            let (ob, what) = if width.signed {
                                let min = self.z.int_str(&width.min.to_string());
                                let safe = self.z.or(&[l.ne(&min), r.ne_i(-1)]);
                                (
                                    self.z.and(&[r.ne_i(0), safe]),
                                    "nonzero divisor and representable quotient",
                                )
                            } else {
                                (r.gt_i(0), "divisor > 0")
                            };
                            self.prove_core(st, g, &ob, pos(e), "div", what, None);
                        }
                        if width.signed && (code || matches!(op, "@div" | "@rem")) {
                            let divisor = self.z.ite(&r.lt_i(0), &r.neg(), &r);
                            let magnitude = self.z.ite(&l.lt_i(0), &l.neg(), &l);
                            let (unsigned, negative) = if matches!(op, "/" | "@div") {
                                (magnitude.div(&divisor), l.lt_i(0).ne(&r.lt_i(0)))
                            } else {
                                (magnitude.modulo(&divisor), l.lt_i(0))
                            };
                            return Ok(Val::Int(self.z.ite(&negative, &unsigned.neg(), &unsigned)));
                        }
                        return Ok(Val::Int(if op == "/" { l.div(&r) } else { l.modulo(&r) }));
                    }
                    // Both sides are z3 expressions, so eq/ne/lt/.. follow the z3py reflection rule (flipped if the right side is a numeric literal)
                    "==" => return Ok(Val::Bool(l.eq(&r))),
                    "!=" => return Ok(Val::Bool(l.ne(&r))),
                    "<" => return Ok(Val::Bool(l.lt(&r))),
                    "<=" => return Ok(Val::Bool(l.le(&r))),
                    ">" => return Ok(Val::Bool(l.gt(&r))),
                    ">=" => return Ok(Val::Bool(l.ge(&r))),
                    other => {
                        return Err(format!(
                            "local variable 'res' referenced before assignment ({})",
                            other
                        ))
                    }
                };
                if code {
                    let width = expr_int_width(x.ty.as_deref());
                    let ob = in_int_range(&self.z, &res, width);
                    self.prove_core(
                        st,
                        g,
                        &ob,
                        pos(e),
                        "overflow",
                        &format!("no {} overflow in `{}`", width.name, op),
                        None,
                    );
                    if intwidth::is_narrow(width.name) {
                        self.assume(st, g, ob);
                    }
                }
                Ok(Val::Int(res))
            }
            Expr::Index(x) => {
                let arr = self.ev(&x.array, st, g, code, env)?;
                let arr = arr.try_arr()?.clone();
                let i = self.ev_ast(&x.index, st, g, code, env)?;
                if code {
                    // `i >= 0` is with a Python int, `i < arr.n` is between z3 expressions (reflection rule)
                    let ob = self.z.and(&[i.ge_i(0), i.lt(&arr.n)]);
                    self.prove_core(
                        &st,
                        g,
                        &ob,
                        pos(e),
                        "index_oob",
                        &format!("index in bounds for {}[...]", arr.name),
                        None,
                    );
                }
                let v = arr.a.select(&i);
                if code {
                    self.instantiate_skip_links(st, &i, &v);
                }
                if text_index(x) {
                    let at = model.utf8_at(None, &arr.n, &i, |j| arr.a.select(j));
                    let before = st.pc.len();
                    self.assume_utf8_valid(st, g, at);
                    if let Some(fact) = st.pc.get(before) {
                        self.utf8_reads.insert(fact.id());
                    }
                }
                // G2 A5: a bool array yields a Bool value without an in_range assumption
                if arr.elem == Elem::Bool {
                    return Ok(Val::Bool(v));
                }
                // G3: an abstract element has no numeric domain: no in_range assumption
                if arr.fix.as_ref().is_some_and(GType::is_fixed_str) {
                    let (bytes, len) = model.buf_parts(&Ty::Str, &v)?;
                    let mut valid_index = g.to_vec();
                    valid_index.push(self.z.and(&[i.ge_i(0), i.lt(&arr.n)]));
                    let wf = self.wf_buf(&Ty::Str, &len, &bytes)?;
                    if self.qstack.is_empty() {
                        self.assume(st, &valid_index, wf);
                    } else {
                        // L-gaps 25: an index under a forall depends on its bound variables, so the cell facts are
                        // quantified like the UTF-8 fact (assume_str_utf8)
                        let guarded = self.z.and(&valid_index).implies(&wf);
                        st.pc.push(self.z.forall(&self.qstack, &guarded, &[]));
                    }
                    let value = Val::Arr(Arr::new(bytes, len, arr.name, Elem::U8));
                    self.assume_str_utf8(st, &valid_index, &Ty::Str, &value);
                    return Ok(value);
                }
                // Both String and nested vector cells carry buffer facts under the index guard.
                if Model::is_buf(&arr.elem_ty()) {
                    let ty = arr.elem_ty();
                    let row = self.field_val(&ty, v, &arr.name)?;
                    if let Some(wf) = self.wf_of_val(&ty, &row)? {
                        let mut valid_index = g.to_vec();
                        valid_index.push(self.z.and(&[i.ge_i(0), i.lt(&arr.n)]));
                        if self.qstack.is_empty() {
                            self.assume(st, &valid_index, wf);
                        } else {
                            let guarded = self.z.and(&valid_index).implies(&wf);
                            st.pc.push(self.z.forall(&self.qstack, &guarded, &[]));
                        }
                    }
                    return Ok(row);
                }
                if arr.elem == Elem::Abs {
                    if let Some(guard) = index_guard {
                        *guard = Some(self.z.and(&[i.ge_i(0), i.lt(&arr.n)]));
                    }
                    if !code && (model.has_vec_sums() || matches!(arr.elem_ty(), Ty::Narrow(_))) {
                        self.observe_vec_element(st, g, &arr, &i)?;
                    }
                    // GAPFIX-7 R-6p-23: every element of a `Vec<u64|usize|u32|i32>` is in its width range (true of
                    // every value of the type, so assumed in code and contracts; quantified under a forall)
                    if let Ty::Narrow(width) = arr.elem_ty() {
                        let w = in_int_range(&self.z, &v, width);
                        if self.qstack.is_empty() {
                            self.assume(st, g, w);
                        } else {
                            let guarded = self.z.and(g).implies(&w);
                            st.pc.push(self.z.forall(&self.qstack, &guarded, &[]));
                        }
                        return Ok(Val::Int(v));
                    }
                    return Ok(Val::abs_elem(v, arr.elem_ty()));
                }
                if code {
                    // P7-1: a fixed array holds only values of its element type
                    let width = expr_int_width(x.ty.as_deref());
                    let w = in_int_range(&self.z, &v, width);
                    self.assume(st, g, w);
                }
                Ok(Val::Int(v))
            }
            Expr::Ctor(x) => {
                // G3: the datatype of the (substituted) type of the constructor application; legacy = Opt / Res
                let cty = self.t(x.ty.as_deref());
                if x.name == "None" {
                    let o = model.opt(cty.as_ref())?;
                    return Ok(Val::Dt(o.none.clone(), cty.unwrap_or(Ty::Opt)));
                }
                if x.arg.is_none() && x.name == "Ok" {
                    // LB8 R-6g7-1: Ok::<(), E>(())
                    let o = model.res(cty.as_ref())?;
                    return Ok(Val::Dt(o.ok.apply(&[]), cty.unwrap_or(Ty::Res)));
                }
                let arg = x.arg.as_ref().ok_or_else(|| "None".to_string())?;
                let v = self.ev(arg, st, g, code, env)?;
                let v =
                    self.field_put(&payload_ty(cty.as_ref(), x.name == "Err"), &v, &mut st.pc)?;
                match x.name.as_str() {
                    "Some" => {
                        let o = model.opt(cty.as_ref())?;
                        Ok(Val::Dt(o.some.apply1(&v), cty.unwrap_or(Ty::Opt)))
                    }
                    "Ok" | "Err" => {
                        let o = model.res(cty.as_ref())?;
                        let r = if x.name == "Ok" {
                            o.ok.apply1(&v)
                        } else {
                            o.err.apply1(&v)
                        };
                        Ok(Val::Dt(r, cty.unwrap_or(Ty::Res)))
                    }
                    other => Err(format!("'{}'", other)),
                }
            }
            Expr::Quant(x) => {
                let lo = self.ev_ast(&x.lo, st, g, false, env)?;
                let hi = self.ev_ast(&x.hi, st, g, false, env)?;
                self.k += 1;
                let binder_id = self.k;
                let k = self.z.int_const(&format!("{}!q{}", x.var, binder_id));
                let mut env2 = env.clone();
                env2.set(&x.var, Val::Int(k.clone()));
                self.qstack.push(k.clone());
                let body = self.ev_ast(&x.body, st, g, false, &env2);
                // R-6-3: trigger terms, evaluated like the body (a term, no domain obligation)
                let mut trig: Vec<Ast> = Vec::new();
                let mut trig_err: Option<String> = None;
                if body.is_ok() {
                    for t in &x.triggers {
                        match self.ev_ast(t, st, g, false, &env2) {
                            Ok(a) => trig.push(a),
                            Err(er) => {
                                trig_err = Some(er);
                                break;
                            }
                        }
                    }
                }
                self.qstack.pop();
                let body = body?;
                if let Some(er) = trig_err {
                    return Err(er);
                }
                if matches!(x.kind.as_str(), "sum" | "count" | "max" | "min") {
                    let length = |e: &Expr| matches!(e, Expr::Call(c) if c.name == "len");
                    let length_sum = x.kind == "sum"
                        && length(&x.hi)
                        && (length(&x.body)
                            || matches!(&*x.body, Expr::Binary(b) if b.op == "+" && (length(&b.left) || length(&b.right))));
                    return Ok(Val::Int(
                        self.aggregate_range(&x.kind, &k, &lo, &hi, &body, length_sum),
                    ));
                }
                let rng = self.z.and(&[k.ge(&lo), k.lt(&hi)]);
                if x.kind == "forall" {
                    let f = rng.implies(&body);
                    if trig.is_empty() {
                        let fact = self.z.forall(std::slice::from_ref(&k), &f, &[]);
                        if self.qstack.is_empty() {
                            fn has_witness(e: &Expr) -> bool {
                                matches!(e, Expr::Quant(q) if q.kind == "exists")
                                    || kids(e).into_iter().any(has_witness)
                            }
                            if self.k != binder_id && has_witness(&x.body) {
                                self.witnessed.insert(fact.id());
                            }
                            let mut reads = Vec::new();
                            collect_skip_links(&body, &k, &mut reads);
                            if !reads.is_empty() {
                                self.skip_links.insert(
                                    fact.id(),
                                    SkipLinks {
                                        binder: k,
                                        reads,
                                        range: rng,
                                    },
                                );
                            }
                        }
                        Ok(Val::Bool(fact))
                    } else {
                        Ok(Val::Bool(self.z.forall_multi(
                            std::slice::from_ref(&k),
                            &f,
                            &trig,
                        )))
                    }
                } else {
                    if trig.is_empty()
                        && matches!(&*x.body, Expr::Binary(b) if b.op == "==" && matches!(&*b.left, Expr::Index(_)))
                    {
                        if let Some(search) = self.appended_search(&k, &lo, &hi, &body) {
                            return Ok(Val::Bool(search));
                        }
                    }
                    let f = self.z.and(&[rng, body]);
                    if trig.is_empty() {
                        Ok(Val::Bool(self.z.exists(std::slice::from_ref(&k), &f, &[])))
                    } else {
                        Ok(Val::Bool(self.z.exists_multi(
                            std::slice::from_ref(&k),
                            &f,
                            &trig,
                        )))
                    }
                }
            }
            Expr::Call(x) if ast::ValueIf::matches(x) => {
                // P9a-3: each arm is evaluated under its own path guard, so an obligation or an effect of the arm that
                // does not run is vacuous; the result is the guarded choice of the two arm values
                let [cond, then, els] = x.args.as_slice() else {
                    unreachable!("value if")
                };
                let c = self.ev_ast(cond, st, g, code, env)?;
                let mut g1: Vec<Ast> = g.to_vec();
                g1.push(c.clone());
                let a = self.ev(then, st, &g1, code, env)?;
                let mut g2: Vec<Ast> = g.to_vec();
                g2.push(c.not());
                let b = self.ev(els, st, &g2, code, env)?;
                self.place_ite(&c, &a, &b)
            }
            Expr::Call(x) if x.name == ast::CONST_VALUE => {
                let len = gtype::substitute(&x.targs.as_ref().unwrap()[0], &self.theta);
                Ok(Val::Int(self.length_term(&len)))
            }
            Expr::Call(x) if ast::ValueMatch::matches(x) => self.value_match(x, st, g, code, env),
            Expr::Call(x) => self.call(e, x, st, g, code, env),
            Expr::StructLit(x) => {
                if model.is_g9() {
                    // G9 A1: buffer fields store Buf values; recursive results expose their facts
                    let mut vals: Vec<Val> = Vec::new();
                    for fi in &x.fields {
                        vals.push(self.ev(&fi.value, st, g, code, env)?);
                    }
                    let sty = match self.t(x.ty.as_deref()) {
                        Some(t) => t,
                        None => Ty::User(x.name.clone()),
                    };
                    let mut asts: Vec<Ast> = Vec::new();
                    for ((_, ft), xv) in model.fields_of(&sty, None)?.iter().zip(vals.iter()) {
                        asts.push(self.field_put(ft, xv, &mut st.pc)?);
                    }
                    let res = model.struct_info(&sty)?.ctor.apply(&asts);
                    self.observe(st, &res, Some(&sty), false)?;
                    return Ok(Val::Dt(res, sty));
                }
                let mut vals: Vec<Ast> = Vec::new();
                for fi in &x.fields {
                    vals.push(self.ev_ast(&fi.value, st, g, code, env)?);
                }
                let sty = match self.t(x.ty.as_deref()) {
                    Some(t) => t,
                    None => Ty::User(x.name.clone()),
                };
                let sf = model.struct_info(&sty)?;
                Ok(Val::Dt(sf.ctor.apply(&vals), sty))
            }
            Expr::EnumCtor(x) => {
                if model.is_g9() {
                    let mut vals: Vec<Val> = Vec::new();
                    for a in &x.args {
                        vals.push(self.ev(a, st, g, code, env)?);
                    }
                    let ety = match self.t(x.ty.as_deref()) {
                        Some(t) => t,
                        None => Ty::User(x.enum_name.clone()),
                    };
                    let mut asts: Vec<Ast> = Vec::new();
                    for ((_, ft), xv) in model
                        .fields_of(&ety, Some(&x.variant))?
                        .iter()
                        .zip(vals.iter())
                    {
                        asts.push(self.field_put(ft, xv, &mut st.pc)?);
                    }
                    let res = model.variant_fns(&ety, &x.variant)?.ctor.apply(&asts);
                    self.observe(st, &res, Some(&ety), false)?;
                    return Ok(Val::Dt(res, ety));
                }
                let mut vals: Vec<Ast> = Vec::new();
                for a in &x.args {
                    vals.push(self.ev_ast(a, st, g, code, env)?);
                }
                let ety = match self.t(x.ty.as_deref()) {
                    Some(t) => t,
                    None => Ty::User(x.enum_name.clone()),
                };
                let vf = model.variant_fns(&ety, &x.variant)?;
                Ok(Val::Dt(vf.ctor.apply(&vals), ety))
            }
            Expr::FieldAccess(x) => {
                let mut bounds = None;
                let projected = !code
                    && !self.qstack.is_empty()
                    && matches!(&*x.base, Expr::Index(ix) if matches!(&*ix.array, Expr::Var(_)))
                    && x.ty.as_deref().is_some_and(|ty| ty.starts_with("vec<"));
                let v = self.ev_with_index(
                    &x.base,
                    st,
                    g,
                    code,
                    env,
                    projected.then_some(&mut bounds),
                )?;
                let Val::Dt(va, sty) = &v else {
                    return Err("field access on a non-struct value".to_string());
                };
                let sf = model.struct_info(sty)?;
                let idx = model.field_index_of(sty, &x.field, None)?;
                let fty = model.fields_of(sty, None)?[idx].1.clone();
                if model.is_g9() {
                    // G9 A1: adapt a buffer field to an Arr; parent and nominal child are observed terms
                    let r = sf.accs[idx].apply1(va);
                    self.observe(st, va, Some(sty), false)?; // the parent's one-step wf/size equations give the field's own facts
                    let rv = self.field_val(&fty, r, &x.field)?;
                    // The vector header in a selected record has a nonnegative length.
                    // Keep both the path and the index domain under the same binders.
                    if let Some(domain) = bounds {
                        let mut valid = g.to_vec();
                        valid.push(domain);
                        let fact = self.z.and(&valid).implies(&rv.try_arr()?.n.ge_i(0));
                        st.pc.push(self.z.forall(&self.qstack, &fact, &[]));
                    }
                    self.assume_str_utf8(st, g, &fty, &rv);
                    if let Val::Dt(a, t) = &rv {
                        self.observe(st, a, Some(t), false)?;
                    }
                    Ok(rv)
                } else {
                    Val::from_field(&fty, sf.accs[idx].apply1(va))
                }
            }
            Expr::IsVariant(x) => {
                let v = self.ev(&x.value, st, g, code, env)?;
                let ety = enum_ty(&x.enum_name, &v);
                let vf = model.variant_fns(&ety, &x.variant)?;
                Ok(Val::Bool(vf.rec.apply1(v.try_ast()?)))
            }
            // A move reads the old value. Field assignment replaces it after evaluating the call.
            Expr::Move(x) => {
                let mut v = env
                    .try_get(&x.name)
                    .ok_or_else(|| format!("'{}'", x.name))?
                    .clone();
                for field in &x.fields {
                    let Val::Dt(va, sty) = v else {
                        return Err("field move on a non-struct value".to_string());
                    };
                    let sf = model.struct_info(&sty)?;
                    let idx = model.field_index_of(&sty, field, None)?;
                    let fty = &model.fields_of(&sty, None)?[idx].1;
                    self.observe(st, &va, Some(&sty), false)?;
                    v = self.field_val(fty, sf.accs[idx].apply1(&va), field)?;
                }
                Ok(v)
            }
            // G5 A0: never reaches the proof layer (the driver's A0 guard stops the program earlier)
            Expr::InoutArg(x) => self.ev(&x.expr, st, g, code, env),
            Expr::VariantField(x) => {
                let v = self.ev(&x.value, st, g, code, env)?;
                let ety = enum_ty(&x.enum_name, &v);
                let vf = model.variant_fns(&ety, &x.variant)?;
                let idx = model.field_index_of(&ety, &x.field, Some(&x.variant))?;
                let fty = model.fields_of(&ety, Some(&x.variant))?[idx].1.clone();
                if model.is_g9() {
                    let r = vf.accs[idx].apply1(v.try_ast()?);
                    self.observe(st, v.try_ast()?, Some(&ety), false)?;
                    let rv = self.field_val(&fty, r, &x.field)?;
                    if self.utf8_aware && fty == Ty::Str {
                        let mut guards = g.to_vec();
                        guards.push(vf.rec.apply1(v.try_ast()?));
                        self.assume_str_utf8(st, &guards, &fty, &rv);
                    }
                    if let Val::Dt(a, t) = &rv {
                        self.observe(st, a, Some(t), false)?;
                    }
                    Ok(rv)
                } else {
                    Val::from_field(&fty, vf.accs[idx].apply1(v.try_ast()?))
                }
            }
        };
        let value = value?;
        if model.has_vec_sums() {
            if let Val::Arr(v) = &value {
                if let Some(sum) = model.vec_sum(&v.elem_ty(), &v.a, &v.n) {
                    let zero = self.z.int(0);
                    self.assume(st, g, v.n.eq(&zero).implies(&sum.eq(&zero)));
                }
            }
        }
        Ok(value)
    }

    /// verify.py `call` (line 604).
    /// P7-1: `[a, b, ..]` stores each element over a constant array; `[x; N]` is the constant array of x.
    fn array_lit(&mut self, x: &ast::Call, args: Vec<Val>) -> R<Val> {
        let f =
            x.ty.as_deref()
                .and_then(|k| GType::try_from_key(k).ok())
                .filter(GType::is_fixed)
                .ok_or_else(|| format!("array literal without a fixed type: {:?}", x.ty))?;
        let f = gtype::substitute(&f, &self.theta);
        let (e, len) = f.fixed_shape().unwrap();
        let is_bool = *e == GType::bool();
        let pack = |v: &Val| {
            if *e == GType::str() {
                let arr = v.try_arr()?;
                self.model
                    .buf_put(&Ty::Str, &arr.n, &arr.a, &mut Vec::new())
            } else {
                Ok(v.try_ast()?.clone())
            }
        };
        let int = self.z.int_sort();
        let fill = match args.first() {
            Some(v) => pack(v)?,
            None if is_bool => self.z.bool_val(false),
            None if *e == GType::f64() => self.z.fp_val(0.0),
            None if e.is_user_type() => {
                let sort = self.model.try_sort_of(&Ty::from_gtype(e))?;
                self.z.constant("empty_fixed_nominal_cell", &sort)
            }
            // R-6g9-3a (LMAPCB-G1): `[str; 0]` still needs a str buf cell as its fill (never read)
            None if *e == GType::str() => {
                let zero = self.z.int(0);
                let bytes = self.z.const_array(&int, &zero);
                self.model
                    .buf_put(&Ty::Str, &zero, &bytes, &mut Vec::new())?
            }
            None => self.z.int(0),
        };
        let mut a = self.z.const_array(&int, &fill);
        if x.name == ast::ARRAY_LIST {
            for (k, v) in args.iter().enumerate().skip(1) {
                a = a.store(&self.z.int(k as i64), &pack(v)?);
            }
        }
        let mut arr = Arr::new(
            a,
            self.length_term(&len),
            "array".to_string(),
            Model::buf_elem(&Ty::Inst(f.clone())),
        );
        if arr.elem == Elem::Abs {
            arr.ety = Some(e.clone());
        }
        arr.fix = Some(f.clone());
        Ok(Val::Arr(arr))
    }

    /// P18a (R-6z1): the f64 builtins. `None` when `n` is not one of them.
    fn f64_call(
        &mut self,
        n: &str,
        args: &[Val],
        e: &Expr,
        st: &mut State,
        g: &[Ast],
        code: bool,
    ) -> R<Option<Val>> {
        let fp = |i: usize| -> R<Ast> {
            match args.get(i) {
                Some(Val::Fp(a)) => Ok(a.clone()),
                _ => Err(format!("{} expects an f64 argument", n)),
            }
        };
        // Rust f64::min / f64::max: a NaN on one side yields the other side; both NaN yield NaN; on a == b (only
        // +0.0 / -0.0 differ) either side, a fresh choice (RUST_PARITY 15.3)
        let tie = if matches!(n, "f64_min" | "f64_max") {
            Some(self.fresh("f64_tie", &Ty::Bool).ast().clone())
        } else {
            None
        };
        let nan_bits = (n == "f64_to_bits").then(|| self.fresh_int("f64_nan_bits"));
        let z = &self.z;
        let rne = z.fp_rne();
        let pick = |a: &Ast, b: &Ast, a_wins: Ast, b_wins: Ast| -> Ast {
            let tie = tie.clone().unwrap_or_else(|| z.bool_val(true));
            // A tie can affect the bits only at opposite signed zeros. With a
            // nonzero literal the choice disappears even before abstraction.
            let tied =
                if a.fp_is_zero().simplify().is_false() || b.fp_is_zero().simplify().is_false() {
                    a.clone()
                } else {
                    z.ite(&tie, a, b)
                };
            let order = z.ite(&a_wins, a, &z.ite(&b_wins, b, &tied));
            z.ite(&a.fp_is_nan(), b, &z.ite(&b.fp_is_nan(), a, &order))
        };
        let v = match n {
            "f64" => match args.first() {
                Some(Val::Int(i)) => {
                    let Expr::Call(call) = e else {
                        return Err("f64 expects a call".into());
                    };
                    let source =
                        expr_int_width(crate::infer::expr_ty(&call.args[0]).map(String::as_str));
                    // One additional signed bit retains u64::MAX and the signed range used by
                    // the cast-order facts even before a contract operand's domain is proved.
                    let bits = if source.signed { 64 } else { 65 };
                    let (i, t) = (i.clone(), i.int2bv(bits).fp_from_sbv(&rne));
                    self.fp_cast_facts(&i, &t);
                    Val::Fp(t)
                }
                _ => return Err("f64 expects an integer argument".to_string()),
            },
            // SD-LANG-3 R-6z1-11: the IEEE 754 binary64 reading of the 64 bits; every NaN pattern is the one NaN of
            // the sort, which is sound because no builtin observes a NaN payload
            "f64_from_bits" => match args.first() {
                Some(Val::Int(i)) => Val::Fp(i.int2bv(64).fp_from_bv()),
                _ => return Err("f64_from_bits expects a u64 argument".to_string()),
            },
            // SD-LANG-4 R-6z1-12: Rust f64::to_bits. A non-NaN value has its one IEEE 754 pattern; a NaN gives some u64
            // that reads back as NaN (the payload is not fixed: hardware and constant folding may pick any quiet NaN)
            "f64_to_bits" => {
                let a = fp(0)?;
                let nb = nan_bits.clone().ok_or("f64_to_bits fresh")?;
                // Exactly the two open intervals above each infinity bit
                // pattern, with a nonzero fraction. Keep the payload fresh.
                self.assume(
                    st,
                    g,
                    z.or(&[
                        z.and(&[
                            nb.gt(&z.int_str("9218868437227405312")),
                            nb.lt(&z.int_str("9223372036854775808")),
                        ]),
                        z.and(&[
                            nb.gt(&z.int_str("18442240474082181120")),
                            nb.lt(&z.int_str("18446744073709551616")),
                        ]),
                    ]),
                );
                Val::Int(z.ite(&a.fp_is_nan(), &nb, &a.fp_to_ieee_bv().bv2int(false)))
            }
            "f64_is_nan" => Val::Bool(fp(0)?.fp_is_nan()),
            "f64_is_infinite" => Val::Bool(fp(0)?.fp_is_infinite()),
            "f64_is_finite" => {
                let a = fp(0)?;
                Val::Bool(z.and(&[a.fp_is_nan().not(), a.fp_is_infinite().not()]))
            }
            "f64_pow" => {
                let sort = z.fp_sort();
                let pow = z.func_decl("builtin!f64_pow", &[sort.clone(), sort.clone()], &sort);
                Val::Fp(pow.apply(&[fp(0)?, fp(1)?]))
            }
            "f64_ln" => {
                let sort = z.fp_sort();
                let ln = z.func_decl("builtin!f64_ln", std::slice::from_ref(&sort), &sort);
                Val::Fp(ln.apply1(&fp(0)?))
            }
            "f64_sqrt" => Val::Fp(fp(0)?.fp_sqrt(&rne)),
            "f64_abs" => Val::Fp(fp(0)?.fp_abs()),
            "f64_fract" => {
                let a = fp(0)?;
                Val::Fp(a.fp_arith("-", &rne, &a.fp_round_integral(&z.fp_rtz())))
            }
            // LG-20: Rust f64::floor
            "pruv_round_away" => Val::Fp(fp(0)?.fp_round_integral(&z.fp_rna())),
            "f64_ceil" => Val::Fp(fp(0)?.fp_round_integral(&z.fp_rtp())),
            "f64_floor" => {
                let x = fp(0)?;
                let t = x.fp_round_integral(&z.fp_rtn());
                if self.fp_endpoints.contains_key(&(x.id(), true)) && self.fp_register(&t) {
                    let zero = self.z.fp_val(0.0);
                    self.fp_facts.push(
                        x.fp_ge(&zero)
                            .implies(&self.z.and(&[t.fp_ge(&zero), t.fp_le(&x)])),
                    );
                }
                Val::Fp(t)
            }
            // LG-20: JS Math.round (ties toward +inf): r = floor(x); r + 1 when x - r >= 0.5 (both exact below 2^52,
            // and x - r is 0 above it); a zero result takes the sign of x (Math.round(-0.4) is -0)
            "f64_round" => {
                let a = fp(0)?;
                let r = a.fp_round_integral(&z.fp_rtn());
                let up = a.fp_arith("-", &rne, &r).fp_ge(&z.fp_val(0.5));
                let v = z.ite(&up, &r.fp_arith("+", &rne, &z.fp_val(1.0)), &r);
                let neg_zero = z.fp_val(0.0).fp_neg();
                Val::Fp(z.ite(
                    &z.and(&[v.fp_is_zero(), a.fp_lt(&z.fp_val(0.0))]),
                    &neg_zero,
                    &v,
                ))
            }
            "f64_min" => {
                let (a, b) = (fp(0)?, fp(1)?);
                Val::Fp(pick(&a, &b, a.fp_lt(&b), b.fp_lt(&a)))
            }
            "f64_max" => {
                let (a, b) = (fp(0)?, fp(1)?);
                Val::Fp(pick(&a, &b, a.fp_gt(&b), b.fp_gt(&a)))
            }
            "f64_clamp" => {
                let (x, lo, hi) = (fp(0)?, fp(1)?, fp(2)?);
                if code {
                    // Rust f64::clamp panics unless lo <= hi; a NaN bound fails fp.leq
                    let ob = lo.fp_le(&hi);
                    self.prove_core(
                        st,
                        g,
                        &ob,
                        pos(e),
                        "call_requires",
                        "f64_clamp bounds lo <= hi, neither NaN",
                        None,
                    );
                    self.assume(st, g, ob);
                }
                let z = &self.z;
                Val::Fp(z.ite(&x.fp_lt(&lo), &lo, &z.ite(&x.fp_gt(&hi), &hi, &x)))
            }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    // Only total scalar tests can be evaluated under a new binder without
    // adding path assumptions or discharging code obligations at that binder.
    fn iter_test(
        &mut self,
        cb: &ast::Call,
        seq: &Arr,
        all: bool,
        st: &mut State,
        env: &Env,
    ) -> R<Option<Ast>> {
        fn total(e: &Expr) -> bool {
            match e {
                Expr::Var(_) | Expr::BoolLit(_) | Expr::IntLit(_) => true,
                Expr::Unary(u) => u.op == "!" && total(&u.operand),
                Expr::Binary(b) => {
                    matches!(
                        b.op.as_str(),
                        "==" | "!=" | "<" | "<=" | ">" | ">=" | "&&" | "||"
                    ) && total(&b.left)
                        && total(&b.right)
                }
                _ => false,
            }
        }
        let Some(&f) = self.program.funcs.get(&cb.name) else {
            return Ok(None);
        };
        let [Stmt::Return(ret)] = f.body.as_slice() else {
            return Ok(None);
        };
        let Some(body) = ret.value.as_ref().filter(|e| total(e)) else {
            return Ok(None);
        };
        let Some((param, captures)) = f.params.split_last() else {
            return Ok(None);
        };
        if captures.len() != cb.args.len()
            || f.params
                .iter()
                .any(|p| p.ty != "bool" && intwidth::of(&p.ty).is_none())
        {
            return Ok(None);
        }
        let mut local = Env::default();
        for (p, arg) in captures.iter().zip(&cb.args) {
            let Expr::Var(v) = arg else { return Ok(None) };
            let Some(value @ (Val::Int(_) | Val::Bool(_))) = env.try_get(&v.name) else {
                return Ok(None);
            };
            local.set(&p.name, value.clone());
        }
        let k = self.z.fresh_int_const("item");
        let item = seq.a.select(&k);
        local.set(
            &param.name,
            if param.ty == "bool" {
                Val::Bool(item)
            } else {
                Val::Int(item)
            },
        );
        let test = self.ev_ast(body, st, &[], false, &local)?;
        let zero = self.z.int(0);
        Ok(Some(if all {
            self.forall_q(&k, &zero, &seq.n, &test)
        } else {
            self.exists_q(&k, &zero, &seq.n, &test)
        }))
    }

    fn call(
        &mut self,
        e: &Expr,
        x: &ast::Call,
        st: &mut State,
        g: &[Ast],
        code: bool,
        env: &Env,
    ) -> R<Val> {
        let n = x.name.as_str();
        if let Some((param, _)) = &x.old {
            // G5 A1: old(a) is the frozen entry array. A callee contract being instantiated at a call site supplies its
            // own pre-call values under ("old", name) in its environment; otherwise it is this function's snapshot.
            let key = old_key(param);
            return match env.try_get(&key) {
                Some(v) => Ok(v.clone()),
                None => self
                    .snap
                    .try_get(param)
                    .cloned()
                    .ok_or_else(|| format!("'{}'", param)),
            };
        }
        if pruv_core::closures::iter_consumer(n) {
            let seq = self.ev(&x.args[0], st, g, code, env)?;
            let len = &seq.try_arr()?.n;
            let constant = match &x.args[1] {
                Expr::Call(cb) => {
                    self.program
                        .funcs
                        .get(cb.name.as_str())
                        .and_then(|f| match f.body.as_slice() {
                            [ast::Stmt::Return(r)] => match r.value.as_ref() {
                                Some(Expr::BoolLit(b)) => Some(b.value),
                                _ => None,
                            },
                            _ => None,
                        })
                }
                _ => None,
            };
            if n == "pruv_iter_position" {
                let ty = self
                    .t(x.ty.as_deref())
                    .ok_or("missing position result type")?;
                let o = self.model.opt(Some(&ty))?;
                let i = if constant.is_some() {
                    self.z.int(0)
                } else {
                    self.z.fresh_int_const("position")
                };
                let present = if constant == Some(false) {
                    self.z.bool_val(false)
                } else {
                    self.z.and(&[i.ge_i(0), i.lt(len)])
                };
                let result = self.z.ite(&present, &o.some.apply1(&i), &o.none);
                return Ok(Val::Dt(result, ty));
            }
            if let (None, Expr::Call(cb)) = (constant, &x.args[1]) {
                if let Some(test) =
                    self.iter_test(cb, seq.try_arr()?, n == "pruv_iter_all", st, env)?
                {
                    return Ok(Val::Bool(test));
                }
            }
            let choice = constant
                .map(|b| self.z.bool_val(b))
                .unwrap_or_else(|| self.z.fresh_int_const("predicate").eq(&self.z.int(0)));
            return Ok(Val::Bool(if n == "pruv_iter_all" {
                self.z.or(&[len.eq(&self.z.int(0)), choice])
            } else {
                self.z.and(&[len.gt_i(0), choice])
            }));
        }
        let mut args: Vec<Val> = Vec::new();
        // The callback name is metadata, so only the vector is evaluated.
        let operands = if pruv_core::foreign::is_vec_sort(n) {
            &x.args[..1]
        } else {
            &x.args
        };
        for a in operands {
            args.push(self.ev(a, st, g, code, env)?);
        }
        let arg = |i: usize| -> R<&Val> {
            args.get(i)
                .ok_or_else(|| "tuple index out of range".to_string())
        };
        // P18a (R-6z1): f64 builtins over FloatingPoint(11,53), RNE; NaN is a real value of the sort, never excluded
        let cast = if n == "f64_sat" {
            x.ty.as_deref().and_then(intwidth::of)
        } else {
            intwidth::of(n)
        };
        if let (Some(target), Some(Val::Fp(f))) = (cast, args.first()) {
            let lo = self.z.fp_val(target.min as f64);
            let hi = self.z.fp_val((target.max + 1) as f64);
            // A signed result one bit wider covers all unsigned values as mathematical integers.
            let bits = target.bits + u32::from(!target.signed);
            let rounded = f.fp_to_sbv(&self.z.fp_rtz(), bits).bv2int(true);
            if n == "f64_sat" {
                // max + 1 is exact even for 64-bit targets. Truncation in [max, max + 1) already yields max.
                let z = &self.z;
                let result = z.ite(
                    &f.fp_is_nan(),
                    &z.int(0),
                    &z.ite(
                        &f.fp_le(&lo),
                        &int_const(z, target.min),
                        &z.ite(&f.fp_ge(&hi), &int_const(z, target.max), &rounded),
                    ),
                );
                self.assume(st, g, in_int_range(z, &result, target));
                return Ok(Val::Int(result));
            }
            let range = self.z.and(&[
                f.fp_is_nan().not(),
                f.fp_is_infinite().not(),
                f.fp_ge(&lo),
                f.fp_lt(&hi),
            ]);
            let exact = self
                .fp_casts
                .iter()
                .find(|(t, _)| t.id() == f.id())
                .map(|(_, m)| m.clone());
            let (ob, result) = if let Some(m) = exact {
                let small = self.z.and(&[
                    m.ge(&int_const(&self.z, target.min.max(-(1i128 << 53)))),
                    m.le(&int_const(&self.z, target.max.min(1i128 << 53))),
                ]);
                let r = self.z.fresh_int_const(&format!("{n}_of_f64"));
                self.assume(st, g, small.implies(&r.eq(&m)));
                self.assume(st, g, small.not().implies(&r.eq(&rounded)));
                (self.z.or(&[small, range]), r)
            } else {
                if self.fp_endpoints.contains_key(&(f.id(), true)) {
                    let pre = self.z.and(&[range.clone(), f.fp_ge(&self.z.fp_val(0.0))]);
                    self.fp_bound(pre.implies(&rounded.ge_i(0)));
                }
                (range, rounded)
            };
            if code {
                let exp = target.bits - u32::from(target.signed);
                let lower = if target.signed {
                    format!("-2^{exp}")
                } else {
                    "0".into()
                };
                self.prove_core(
                    st,
                    g,
                    &ob,
                    pos(e),
                    "cast_range",
                    &format!("f64 value finite and within {n} range {lower} <= x < 2^{exp}"),
                    None,
                );
                self.assume(st, g, ob);
            }
            return Ok(Val::Int(result));
        }
        if let Some(fv) = self.f64_call(n, &args, e, st, g, code)? {
            return Ok(fv);
        }
        if let Some(target) = intwidth::of(n) {
            let value = arg(0)?;
            let source = expr_int_width(crate::infer::expr_ty(&x.args[0]).map(String::as_str));
            if code && !source.fits_in(target) {
                let ob = in_int_range(&self.z, value.try_ast()?, target);
                self.prove_core(
                    st,
                    g,
                    &ob,
                    pos(e),
                    "cast_range",
                    &if target.is_char() {
                        format!(
                            "value within {} range {}..={} outside the surrogates {}..={}",
                            target.name,
                            target.min,
                            target.max,
                            intwidth::SURROGATE_LO,
                            intwidth::SURROGATE_HI
                        )
                    } else {
                        format!(
                            "value within {} range {}..={}",
                            target.name, target.min, target.max
                        )
                    },
                    None,
                );
                self.assume(st, g, ob);
            }
            return Ok(value.clone());
        }
        if pruv_core::ast::is_array_lit(n) {
            return self.array_lit(x, args);
        }
        match n {
            "len" => {
                // G6 A1: `len(c)` is `c.n` for an array, a Vec, a String and a HashMap alike
                return Ok(Val::Int(match arg(0)? {
                    Val::Map(m) => m.n.clone(),
                    other => other.try_arr()?.n.clone(),
                }));
            }
            "sorted" => {
                // P19 (R-6z2-1): contract-only
                let av = arg(0)?.try_arr()?;
                return Ok(Val::Bool(self.sorted_fact(&av.a, &av.n)));
            }
            "arr_binary_search" => {
                // P19 (R-6z2-2): obligations (element range, then sorted(a)), then a fresh Result r with
                // Ok(i): a[i] == x; Err(i): the insertion point between a[i-1] < x and x < a[i]
                let av = arg(0)?.try_arr()?.clone();
                let xv = arg(1)?.try_ast()?.clone();
                if code {
                    self.prove_elem_range(st, g, pos(e), av.elem, &xv, "for the searched value");
                    let ob = self.sorted_fact(&av.a, &av.n);
                    self.prove_core(
                        st,
                        g,
                        &ob,
                        pos(e),
                        "call_requires",
                        "precondition of arr_binary_search: sorted(a)",
                        None,
                    );
                }
                let r = self.fresh("arr_binary_search", &Ty::Res);
                let (ra, _) = dt_arg(&r)?;
                let ra = ra.clone();
                let o = self.model.res(None)?;
                let okv = o
                    .oval
                    .as_ref()
                    .ok_or("arr_binary_search result")?
                    .apply1(&ra);
                let errv = o.eval.apply1(&ra);
                let is_ok = o.is_ok.apply1(&ra);
                let hit = self
                    .z
                    .and(&[okv.ge_i(0), okv.lt(&av.n), av.a.select(&okv).eq(&xv)]);
                let below = errv.gt_i(0).implies(&av.a.select(&errv.sub_i(1)).lt(&xv));
                let above = errv.lt(&av.n).implies(&xv.lt(&av.a.select(&errv)));
                let miss = self.z.and(&[errv.ge_i(0), errv.le(&av.n), below, above]);
                let facts = self
                    .z
                    .and(&[is_ok.implies(&hit), is_ok.not().implies(&miss)]);
                self.assume(st, g, facts);
                return Ok(r);
            }
            "size" => {
                // G9 A1: contract-only structural size of a non-generic nominal value
                let (a, sty) = match arg(0)? {
                    Val::Dt(a, t) => (a.clone(), t.clone()),
                    _ => return Err("'NoneType' object has no attribute 'name'".to_string()),
                };
                self.observe(st, &a, Some(&sty), true)?;
                return Ok(Val::Int(self.model.size_fn(sty.name())?.apply1(&a)));
            }
            "alloc" => {
                let a0 = arg(0)?.try_ast()?.clone();
                let a1 = arg(1)?.try_ast()?.clone();
                let ob = self.z.and(&[a0.ge_i(0), a0.le_i(MAX_LEN)]);
                self.prove_core(
                    &st,
                    g,
                    &ob,
                    pos(e),
                    "alloc_negative",
                    "alloc length in 0..2^40",
                    None,
                );
                // the element kind comes from the unsubstituted type name (verify.py `tname`), then a structured [T] overrides it
                let tname: Option<String> =
                    x.ty.as_deref()
                        .and_then(|k| GType::try_from_key(k).ok())
                        .map(|g| g.name);
                let mut aelem = tname
                    .as_deref()
                    .and_then(pruv_core::typeinfo::array_elem_name)
                    .and_then(Elem::from_name)
                    .unwrap_or(Elem::I64);
                let mut aety: Option<GType> = None;
                if let Some(Ty::GArray(el)) = self.t(x.ty.as_deref()) {
                    // G3: alloc of a [T]
                    if el.owner.is_some() || el == GType::f64() {
                        aelem = Elem::Abs;
                        aety = Some(el);
                    } else {
                        aelem = Elem::from_name(&el.name).unwrap_or(Elem::I64);
                    }
                }
                self.prove_elem_range(&st, g, pos(e), aelem, &a1, "for the alloc fill value");
                self.spend(st, g, self.z.int(1).add(&a0));
                self.k += 1;
                let ka = self.z.const_array(&self.z.int_sort(), &a1);
                return Ok(Val::Arr(match aety {
                    Some(ety) => Arr::abs(ka, a0, "alloc".to_string(), ety),
                    None => Arr::new(ka, a0, "alloc".to_string(), aelem),
                }));
            }
            "copy" => {
                let a = arg(0)?.try_arr()?;
                self.spend(st, g, self.z.int(1).add(&a.n));
                let value = Val::Arr(a.like(a.a.clone(), a.n.clone(), "copy"));
                if self.utf8_aware && self.t(x.ty.as_deref()) == Some(Ty::Str) {
                    self.assume_str_utf8(st, g, &Ty::Str, &value);
                }
                return Ok(value);
            }
            "truncate" => {
                // the first m elements of a, as a fresh array of length m
                let av = arg(0)?.try_arr()?.clone();
                let m = arg(1)?.try_ast()?.clone();
                let ob = self.z.and(&[m.ge_i(0), m.le(&av.n)]);
                self.prove_core(
                    &st,
                    g,
                    &ob,
                    pos(e),
                    "index_oob",
                    &format!("truncate length 0 <= m <= len({})", av.name),
                    None,
                );
                self.spend(st, g, self.z.int(1).add(&m));
                return Ok(Val::Arr(av.like(av.a.clone(), m, "truncate")));
            }
            "resize" => {
                // P05G: a grown to length m; k < len(a) keeps a[k], len(a) <= k < m is v
                let av = arg(0)?.try_arr()?.clone();
                let m = arg(1)?.try_ast()?.clone();
                let v = arg(2)?.try_ast()?.clone();
                let scratch = self.scratch_resize == Some(pos(e))
                    && self
                        .program
                        .funcs
                        .get(self.fname.as_str())
                        .is_some_and(|f| f.borrows_inout_buffer(&x.args[0]));
                let lower = if scratch { m.ge_i(0) } else { av.n.le(&m) };
                let ob = self.z.and(&[lower, m.le_i(MAX_LEN)]);
                let bound = if scratch {
                    "0".to_string()
                } else {
                    format!("len({})", av.name)
                };
                self.prove_core(
                    &st,
                    g,
                    &ob,
                    pos(e),
                    "index_oob",
                    &format!("resize length {} <= n <= 2^40", bound),
                    None,
                );
                self.prove_elem_range(&st, g, pos(e), av.elem, &v, "for the resize fill value");
                self.spend(st, g, self.z.int(1).add(&m));
                let k = self.z.int_const("resize_k");
                let body = self.z.ite(&k.lt(&av.n), &av.a.select(&k), &v);
                let lam = self.z.lambda(&[k], &body);
                return Ok(Val::Arr(av.like(lam, m, "resize")));
            }
            name if name.starts_with("pruv_unicode_") => {
                let z = self.z.clone();
                let c = arg(0)?.try_ast()?.clone();
                if name == "pruv_unicode_len_utf16" {
                    return Ok(Val::Int(z.ite(&c.lt_i(65536), &z.int(1), &z.int(2))));
                }
                if name == "pruv_unicode_len_utf8" {
                    return Ok(Val::Int(z.ite(
                        &c.lt_i(128),
                        &z.int(1),
                        &z.ite(
                            &c.lt_i(2048),
                            &z.int(2),
                            &z.ite(&c.lt_i(65536), &z.int(3), &z.int(4)),
                        ),
                    )));
                }
                if name == "pruv_unicode_lower_count" {
                    let count = z
                        .func_decl(name, &[z.int_sort()], &z.int_sort())
                        .apply(&[c]);
                    self.assume(st, g, z.and(&[count.ge_i(1), count.le_i(3)]));
                    return Ok(Val::Int(count));
                }
                if name == "pruv_unicode_lower_at" {
                    let i = arg(1)?.try_ast()?.clone();
                    let ch = z
                        .func_decl(name, &[z.int_sort(), z.int_sort()], &z.int_sort())
                        .apply(&[c, i]);
                    self.assume(st, g, in_int_range(&z, &ch, &intwidth::CHAR));
                    return Ok(Val::Int(ch));
                }
                return Ok(Val::Bool(
                    z.func_decl(name, &[z.int_sort()], &z.bool_sort())
                        .apply(&[c]),
                ));
            }
            "sha256" => {
                self.spend(st, g, self.z.int(33));
                let digest = self.try_fresh("sha256", &Ty::Array(Elem::U8))?;
                let bytes = digest.try_arr()?;
                self.assume(st, g, bytes.n.eq(&self.z.int(32)));
                self.assume(st, g, self.u8_dom(bytes));
                return Ok(digest);
            }
            "pruv_int_max" => {
                let (a, b) = (arg(0)?.try_ast()?, arg(1)?.try_ast()?);
                return Ok(Val::Int(self.z.ite(&a.ge(b), a, b)));
            }
            "pruv_int_min" => {
                let (a, b) = (arg(0)?.try_ast()?, arg(1)?.try_ast()?);
                return Ok(Val::Int(self.z.ite(&a.le(b), a, b)));
            }
            "pruv_div_ceil" => {
                let (a, b) = (arg(0)?.try_ast()?, arg(1)?.try_ast()?);
                self.prove_core(st, g, &b.gt_i(0), pos(e), "div", "divisor > 0", None);
                return Ok(Val::Int(a.add(b).sub_i(1).div(b)));
            }
            "pruv_slice_count" => return Ok(Val::Int(arg(0)?.try_arr()?.n.clone())),
            "pruv_slice_sum" => {
                let arr = arg(0)?.try_arr()?;
                let z = self.z.clone();
                let k = z.fresh_int_const("sum_index");
                let item = arr.a.select(&k);
                let total = self.aggregate("sum", &k, &z.int(0), &arr.n, &item);
                // For nonnegative elements every prefix is between zero and the total.
                let valid_index = z.and(&[k.ge_i(0), k.lt(&arr.n)]);
                let nonnegative = z.forall(&[k], &valid_index.implies(&item.ge_i(0)), &[]);
                self.prove_core(
                    st,
                    g,
                    &nonnegative,
                    pos(e),
                    "overflow",
                    "sum elements are nonnegative",
                    None,
                );
                self.prove_core(
                    st,
                    g,
                    &total.le(&z.int(i64::MAX)),
                    pos(e),
                    "overflow",
                    "sum fits i64",
                    None,
                );
                self.assume(st, g, total.ge_i(0));
                return Ok(Val::Int(total));
            }
            "pruv_find" => {
                let text = arg(0)?.try_arr()?;
                let pat = arg(1)?.try_arr()?;
                let z = &self.z;
                let matches_at = |at: &Ast| {
                    let k = z.fresh_int_const("find_byte");
                    let same = text.a.select(&at.add(&k)).eq(&pat.a.select(&k));
                    let part = z.and(&[k.ge_i(0), k.lt(&pat.n)]).implies(&same);
                    z.and(&[
                        at.ge_i(0),
                        at.add(&pat.n).le(&text.n),
                        z.forall(&[k], &part, &[]),
                    ])
                };
                let first = z.fresh_int_const("first_match");
                let k = z.fresh_int_const("candidate");
                let found = first.ge_i(0);
                self.assume(
                    st,
                    g,
                    z.and(&[
                        found.implies(&matches_at(&first)),
                        found.implies(&self.str_boundary(text, &first)),
                        z.forall(
                            std::slice::from_ref(&k),
                            &matches_at(&k).implies(&z.and(&[found.clone(), first.le(&k)])),
                            &[],
                        ),
                    ]),
                );
                let ty = self.t(x.ty.as_deref()).ok_or("missing find result type")?;
                let opt = self.model.opt(Some(&ty))?;
                return Ok(Val::Dt(
                    z.ite(&found, &opt.some.apply1(&first), &opt.none),
                    ty,
                ));
            }
            "pruv_starts_with" | "pruv_ends_with" => {
                let text = arg(0)?.try_arr()?;
                let pat = arg(1)?.try_arr()?;
                let z = &self.z;
                let k = z.fresh_int_const("affix_byte");
                let offset = if n == "pruv_ends_with" {
                    text.n.sub(&pat.n)
                } else {
                    z.int(0)
                };
                let same = text.a.select(&offset.add(&k)).eq(&pat.a.select(&k));
                let part = z.and(&[k.ge_i(0), k.lt(&pat.n)]).implies(&same);
                return Ok(Val::Bool(
                    z.and(&[pat.n.le(&text.n), z.forall(&[k], &part, &[])]),
                ));
            }
            "pruv_rfind_char" | "pruv_matches_count" => {
                let text = arg(0)?.try_arr()?;
                let scalar = arg(1)?.try_ast()?;
                let z = &self.z;
                let width = z.ite(
                    &scalar.lt_i(128),
                    &z.int(1),
                    &z.ite(
                        &scalar.lt_i(2048),
                        &z.int(2),
                        &z.ite(&scalar.lt_i(65536), &z.int(3), &z.int(4)),
                    ),
                );
                let matches_at = |at: &Ast| {
                    let digit = |shift: i64| scalar.div(&z.int(1 << shift)).modulo(&z.int(64));
                    let lead = z.ite(
                        &width.eq(&z.int(1)),
                        scalar,
                        &z.ite(
                            &width.eq(&z.int(2)),
                            &digit(6).add_i(192),
                            &z.ite(
                                &width.eq(&z.int(3)),
                                &digit(12).add_i(224),
                                &digit(18).add_i(240),
                            ),
                        ),
                    );
                    let mut facts = vec![
                        at.ge_i(0),
                        at.add(&width).le(&text.n),
                        text.a.select(at).eq(&lead),
                    ];
                    for offset in 1..4 {
                        let byte = z
                            .ite(
                                &width.eq(&z.int(offset + 1)),
                                &digit(0),
                                &z.ite(&width.eq(&z.int(offset + 2)), &digit(6), &digit(12)),
                            )
                            .add_i(128);
                        facts.push(
                            width
                                .gt_i(offset)
                                .implies(&text.a.select(&at.add_i(offset)).eq(&byte)),
                        );
                    }
                    z.and(&facts)
                };
                if n == "pruv_matches_count" {
                    let count = z.fresh_int_const("matches_count");
                    self.assume(
                        st,
                        g,
                        z.and(&[
                            count.ge_i(0),
                            count.le(&text.n.div(&width)),
                            matches_at(&z.int(0)).implies(&count.gt_i(0)),
                        ]),
                    );
                    return Ok(Val::Int(count));
                }
                let last = z.fresh_int_const("last_match");
                let k = z.fresh_int_const("candidate");
                let found = last.ge_i(0);
                self.assume(
                    st,
                    g,
                    z.and(&[
                        last.ge_i(-1),
                        found.implies(&matches_at(&last)),
                        found.implies(&self.str_boundary(text, &last)),
                        z.forall(
                            std::slice::from_ref(&k),
                            &matches_at(&k).implies(&k.le(&last)),
                            &[],
                        ),
                    ]),
                );
                let ty = self.t(x.ty.as_deref()).ok_or("missing rfind result type")?;
                let opt = self.model.opt(Some(&ty))?;
                return Ok(Val::Dt(
                    z.ite(&found, &opt.some.apply1(&last), &opt.none),
                    ty,
                ));
            }
            "pruv_lines_count" | "pruv_utf16_count" | "pruv_chars_count" => {
                let text = arg(0)?.try_arr()?;
                let z = &self.z;
                let op = z.func_decl(
                    if n == "pruv_lines_count" {
                        "str_lines_count!"
                    } else if n == "pruv_chars_count" {
                        "str_chars_count!"
                    } else {
                        "str_utf16_count!"
                    },
                    &[text.a.sort(), z.int_sort()],
                    &z.int_sort(),
                );
                let count = op.apply(&[text.a.clone(), text.n.clone()]);
                self.assume(
                    st,
                    g,
                    z.and(&[
                        count.ge_i(0),
                        count.le(&text.n),
                        count.eq(&z.int(0)).eq(&text.n.eq(&z.int(0))),
                    ]),
                );
                return Ok(Val::Int(count));
            }
            name if name.starts_with("pruv_split_") => {
                let text = arg(0)?.try_arr()?;
                let cursor = arg(1)?.try_ast()?;
                let z = &self.z;
                let lo = if !name.ends_with("_lines")
                    && !name.ends_with("_set")
                    && crate::infer::expr_ty(&x.args[2]).map(String::as_str) == Some("str")
                {
                    if let Val::Arr(pat) = arg(2)? {
                        let adjust = z.and(&[pat.n.eq(&z.int(0)), cursor.gt_i(0)]);
                        z.ite(&adjust, &cursor.sub_i(1), cursor)
                    } else {
                        cursor.clone()
                    }
                } else {
                    cursor.clone()
                };
                if name.starts_with("pruv_split_next") {
                    let next = z.fresh_int_const("split_next");
                    let limit = if name.ends_with("_lines") {
                        text.n.clone()
                    } else {
                        text.n.add_i(2)
                    };
                    // The lowering passes the scanned end after all pattern operands.
                    // The next read skips the delimiter or reaches the end sentinel.
                    // An unterminated final line can end exactly at the next cursor.
                    let hi = arg(args.len() - 1)?.try_ast()?;
                    self.assume(
                        st,
                        g,
                        z.and(&[next.gt(cursor), next.ge(hi), next.le(&limit)]),
                    );
                    return Ok(Val::Int(next));
                }
                let bytes = name.ends_with("_byte");
                let start = if bytes {
                    z.bool_val(true)
                } else {
                    self.str_boundary(text, &lo)
                };
                self.assume(st, g, z.and(&[lo.ge_i(0), lo.le(&text.n), start]));
                if name.starts_with("pruv_split_lo") {
                    return Ok(Val::Int(lo));
                }
                let hi = z.fresh_int_const("split_hi");
                let end = if bytes {
                    z.bool_val(true)
                } else {
                    self.str_boundary(text, &hi)
                };
                self.assume(st, g, z.and(&[lo.le(&hi), hi.le(&text.n), end]));
                return Ok(Val::Int(hi));
            }
            "pruv_str_utf16" | "pruv_str_utf16_low" => {
                // R-6q-6c (SD-LANG-30): the hidden reads of a lowered `for u in s.encode_utf16()`. The character at
                // byte offset k is the same function `str_char_at!` as `pruv_str_char` (so the width step agrees);
                // a BMP character gives itself, a supplementary one the high unit now and keeps the low unit.
                let sv = arg(0)?.try_arr()?.clone();
                let k = arg(1)?.try_ast()?.clone();
                let at = self.z.func_decl(
                    "str_char_at!",
                    &[sv.a.sort(), self.z.int_sort()],
                    &self.z.int_sort(),
                );
                let ch = at.apply(&[sv.a.clone(), k.clone()]);
                let z = &self.z;
                let supp = ch.ge_i(0x10000);
                let off = ch.sub_i(0x10000);
                let low = z.ite(
                    &supp,
                    &z.int(0xDC00).add(&off.modulo(&z.int(1024))),
                    &z.int(0),
                );
                if n == "pruv_str_utf16_low" {
                    // read at a character (h == 0, so k < len(s))
                    self.scalar_read(st, g, &sv, &k, &ch);
                    return Ok(Val::Int(low));
                }
                let h = arg(2)?.try_ast()?.clone();
                let l = arg(3)?.try_ast()?.clone();
                let first = z.ite(&supp, &z.int(0xD800).add(&off.div(&z.int(1024))), &ch);
                let pending = h.eq(&z.int(1));
                // Only a four-byte scalar can leave a pending unit. Its low ten
                // bits are the low four bits of the penultimate byte followed
                // by the final six payload bits (0x10000 is divisible by 1024).
                // The cursor has already advanced, possibly to the end.
                let tail =
                    sv.a.select(&k.sub_i(2))
                        .modulo(&z.int(16))
                        .mul(&z.int(64))
                        .add(&sv.a.select(&k.sub_i(1)).sub_i(128));
                self.assume(
                    st,
                    g,
                    pending.implies(&z.and(&[k.ge_i(4), l.eq(&tail.add_i(0xDC00))])),
                );
                let u = z.ite(&pending, &l, &first);
                // the character is read only when no low surrogate waits (then k < len(s)); its facts hold under
                // that guard
                let mut g2 = g.to_vec();
                g2.push(pending.not());
                self.scalar_read(st, &g2, &sv, &k, &ch);
                return Ok(Val::Int(u));
            }
            "pruv_str_char" | "pruv_str_char_width" => {
                // R-6q-6 (SD-LANG-6): the hidden reads of a lowered `for c in s.chars()`, called only at a byte offset
                // 0 <= K < len(s) reached from 0 by these widths (a char boundary of valid UTF-8). A fresh value with
                // the facts that hold there: the lead byte is ASCII exactly when the character is (and then equals it), else k + 2 <= len(s);
                // the width is 1..=4, 1 exactly for ASCII, and stays inside the text.
                let sv = arg(0)?.try_arr()?.clone();
                let k = arg(1)?.try_ast()?.clone();
                let b0 = sv.a.select(&k);
                let ascii = b0.lt_i(0x80);
                // R-6q-6b (SD-LANG-15, gap 54): the character is one function of the bytes and the offset, so the
                // width read at the step is the UTF-8 width of the same `c` (the bytes `string_push_char` adds for it)
                let at = self.z.func_decl(
                    "str_char_at!",
                    &[sv.a.sort(), self.z.int_sort()],
                    &self.z.int_sort(),
                );
                let c = at.apply(&[sv.a.clone(), k.clone()]);
                if n == "pruv_str_char" {
                    // The hidden loop read starts at zero and advances by a complete UTF-8 scalar.
                    self.assume(st, g, self.str_boundary(&sv, &k));
                    self.scalar_read(st, g, &sv, &k, &c);
                    return Ok(Val::Int(c));
                }
                let w = self.z.fresh_int_const("str_char_width");
                self.assume(
                    st,
                    g,
                    self.z.and(&[w.ge_i(1), w.le_i(4), k.add(&w).le(&sv.n)]),
                );
                self.assume(st, g, ascii.eq(&w.eq(&self.z.int(1))));
                let z = &self.z;
                let cw = z.ite(
                    &c.lt_i(0x80),
                    &z.int(1),
                    &z.ite(
                        &c.lt_i(0x800),
                        &z.int(2),
                        &z.ite(&c.lt_i(0x10000), &z.int(3), &z.int(4)),
                    ),
                );
                self.assume(st, g, w.eq(&cw));
                return Ok(Val::Int(w));
            }
            "is_char_boundary" => {
                // G2 B1: no obligations. R-6b-5a (SD-LANG-19, gap U8c / grok H11): on a `str` argument the call also
                // assumes that value's exact UTF-8 validity W (every str is valid UTF-8 at run time), even outside a
                // utf8-aware function, so lead-byte masks and "at most 3 non-boundaries in a row" follow. A `[u8]`
                // argument learns nothing.
                let sv = arg(0)?.try_arr()?.clone();
                let i = arg(1)?.try_ast()?.clone();
                // SD-LANG-28: a `String` argument too (hand Rust `&String` derefs to `&str`; every String is valid UTF-8)
                if matches!(
                    crate::infer::expr_ty(&x.args[0]).map(String::as_str),
                    Some("str" | "string" | "boxed_str")
                ) {
                    let valid = self.model.utf8_valid(&sv.n, &sv.a);
                    self.assume_utf8_valid(st, g, valid);
                }
                return Ok(Val::Bool(self.str_boundary(&sv, &i)));
            }
            "floor_char_boundary" => {
                // R-6b-5b (SD-LANG-20): hand Rust `str::floor_char_boundary`. Obligation 0 <= i (a negative index has no
                // usize), then a fresh r with m = min(i, len(s)): 0 <= r <= m, is_char_boundary(s, r) and no boundary in
                // r+1..m+1. On a `str` argument the call assumes W (R-6b-5a) and states r + 3 >= m, which W implies.
                let sv = arg(0)?.try_arr()?.clone();
                let i = arg(1)?.try_ast()?.clone();
                if code {
                    self.prove_core(
                        &st,
                        g,
                        &i.ge_i(0),
                        pos(e),
                        "index_oob",
                        &format!("floor_char_boundary 0 <= i for {}", sv.name),
                        None,
                    );
                }
                // SD-LANG-28: a `String` argument assumes W too, as `is_char_boundary` (R-6b-5a)
                let utf8 = matches!(
                    crate::infer::expr_ty(&x.args[0]).map(String::as_str),
                    Some("str" | "string" | "boxed_str")
                );
                if utf8 {
                    let valid = self.model.utf8_valid(&sv.n, &sv.a);
                    self.assume_utf8_valid(st, g, valid);
                }
                let m = self.z.ite(&i.le(&sv.n), &i, &sv.n);
                let r = self.fresh("floor_cb", &Ty::I64);
                let r_ast = r.ast().clone();
                self.k += 1;
                let k = self.z.int_const(&format!("floor_cb!q{}", self.k));
                let rng = self.z.and(&[r_ast.lt(&k), k.le(&m)]);
                let fa = self.z.forall(
                    std::slice::from_ref(&k),
                    &rng.implies(&self.str_boundary(&sv, &k).not()),
                    &[],
                );
                let mut facts = vec![
                    r_ast.ge_i(0),
                    r_ast.le(&m),
                    self.str_boundary(&sv, &r_ast),
                    fa,
                ];
                if utf8 {
                    facts.push(r_ast.add(&self.z.int(3)).ge(&m));
                }
                let facts = self.z.and(&facts);
                self.assume(st, g, facts);
                return Ok(r);
            }
            "eq_range" => {
                // P16: five bounds obligations in order, then a fresh bool r with r == forall k in 0..n: a[i+k] == b[j+k] assumed on the call's path (the arrays as they are at the call)
                let av = arg(0)?.try_arr()?.clone();
                let i = arg(1)?.try_ast()?.clone();
                let bv = arg(2)?.try_arr()?.clone();
                let j = arg(3)?.try_ast()?.clone();
                let cnt = arg(4)?.try_ast()?.clone();
                if code {
                    let obs: Vec<(Ast, String)> = vec![
                        (i.ge_i(0), format!("eq_range start 0 <= i for {}", av.name)),
                        (j.ge_i(0), format!("eq_range start 0 <= j for {}", bv.name)),
                        (cnt.ge_i(0), "eq_range length 0 <= n".to_string()),
                        (
                            i.add(&cnt).le(&av.n),
                            format!("eq_range i + n <= len({})", av.name),
                        ),
                        (
                            j.add(&cnt).le(&bv.n),
                            format!("eq_range j + n <= len({})", bv.name),
                        ),
                    ];
                    for (ob, msg) in obs {
                        self.prove_core(&st, g, &ob, pos(e), "index_oob", &msg, None);
                    }
                }
                self.k += 1;
                // `!b`: a user binder named `eq_range` becomes `eq_range!qN` and must not be captured (R-6-2f)
                let k = self.z.int_const(&format!("eq_range!b{}", self.k));
                let rng = self.z.and(&[k.ge_i(0), k.lt(&cnt)]);
                let body = av.a.select(&i.add(&k)).eq(&bv.a.select(&j.add(&k)));
                let fa = self
                    .z
                    .forall(std::slice::from_ref(&k), &rng.implies(&body), &[]);
                if !code {
                    // R-6-2f (GAPFIX-14b S3): in a contract the call is its meaning (no fresh symbol, so it may sit
                    // under a quantifier or a negation); its bounds are the contract domain (dom)
                    return Ok(Val::Bool(fa));
                }
                let r = self.fresh("eq_range", &Ty::Bool);
                let r_ast = r.ast().clone();
                self.assume(st, g, r_ast.eq(&fa));
                return Ok(r);
            }
            "div_euclid" | "rem_euclid" => {
                // R-6p-5c (SD-LANG-1): z3 integer div / mod are Euclidean (0 <= r < |b|), as Rust div_euclid / rem_euclid
                let l = arg(0)?.try_ast()?.clone();
                let r = arg(1)?.try_ast()?.clone();
                if code {
                    let min_neg = self.z.and(&[
                        l.raw_eq(&self.z.int_str("-9223372036854775808")),
                        r.raw_eq(&self.z.int(-1)),
                    ]);
                    let ob = self.z.and(&[r.raw_eq(&self.z.int(0)).not(), min_neg.not()]);
                    self.prove_core(
                        &st,
                        g,
                        &ob,
                        pos(e),
                        "div",
                        "divisor != 0 and not i64::MIN / -1",
                        None,
                    );
                }
                return Ok(Val::Int(if n == "div_euclid" {
                    l.div(&r)
                } else {
                    l.modulo(&r)
                }));
            }
            "trailing_zeros" => {
                let value = arg(0)?.try_ast()?;
                let width = expr_int_width(crate::infer::expr_ty(&x.args[0]).map(String::as_str));
                let bits = i64::from(width.bits);
                let r = self.fresh("trailing_zeros", &Ty::I64);
                let result = r.ast();
                let zero = value.raw_eq(&self.z.int(0));
                let full_width = result.raw_eq(&self.z.int(bits));
                let facts =
                    self.z
                        .and(&[result.ge_i(0), result.le_i(bits), zero.raw_eq(&full_width)]);
                self.assume(st, g, facts);
                if code {
                    // R-6p-20c (SD-LANG-34): for x != 0, bit r is the lowest set bit: x & -x == 1 << r on the
                    // 64-bit pattern (a nonzero value of a narrower type has the same low bits sign- or zero-extended).
                    // A loaded word or bit builtin result keeps its recorded pattern so the byte facts stay linked.
                    let (xb, _) = self.bit_operand(&value.clone(), st, g, code);
                    let neg = xb.bvmul(&self.z.int(-1).int2bv(64));
                    let low = self.z.int(1).int2bv(64).bvshl(&result.int2bv(64));
                    let f = zero.not().implies(&xb.bvand(&neg).raw_eq(&low));
                    self.assume(st, g, f);
                }
                return Ok(r);
            }
            "find_byte" => {
                // LB6 MC (R-6g5-3): bounds and byte obligations in order, then a fresh r with lo <= r <= hi,
                // no b in a[lo..r], and r < hi ==> a[r] == b (verify.py)
                let av = arg(0)?.try_arr()?.clone();
                let b = arg(1)?.try_ast()?.clone();
                let lo = arg(2)?.try_ast()?.clone();
                let hi = arg(3)?.try_ast()?.clone();
                if code {
                    let obs: Vec<(Ast, String)> = vec![
                        (
                            lo.ge_i(0),
                            format!("find_byte start 0 <= lo for {}", av.name),
                        ),
                        (lo.le(&hi), "find_byte lo <= hi".to_string()),
                        (hi.le(&av.n), format!("find_byte hi <= len({})", av.name)),
                    ];
                    for (ob, msg) in obs {
                        self.prove_core(&st, g, &ob, pos(e), "index_oob", &msg, None);
                    }
                    let ok = in_int_range(&self.z, &b, &intwidth::U8);
                    self.prove_core(
                        &st,
                        g,
                        &ok,
                        pos(e),
                        "elem_range",
                        "find_byte byte range 0..=255",
                        None,
                    );
                }
                let r = self.fresh("find_byte", &Ty::I64);
                let r_ast = r.ast().clone();
                self.k += 1;
                let k = self.z.int_const(&format!("find_byte!q{}", self.k));
                let rng = self.z.and(&[lo.le(&k), k.lt(&r_ast)]);
                let body = av.a.select(&k).eq(&b).not();
                let fa = self
                    .z
                    .forall(std::slice::from_ref(&k), &rng.implies(&body), &[]);
                let hit = r_ast.lt(&hi).implies(&av.a.select(&r_ast).eq(&b));
                let facts = self.z.and(&[lo.le(&r_ast), r_ast.le(&hi), fa, hit]);
                self.assume(st, g, facts);
                return Ok(r);
            }
            "pruv_slice_fill" => {
                let av = arg(0)?.try_arr()?;
                let value = arg(1)?.try_ast()?;
                self.prove_elem_range(st, g, pos(e), av.elem, value, "for the fill value");
                let cells = self.z.const_array(&self.z.int_sort(), value);
                let Expr::InoutArg(dst) = &x.args[0] else {
                    return Err("missing fill destination".into());
                };
                if let Some((lo, hi)) = dst.fill_range {
                    let ok = self.z.and(&[value.ge_i(lo), value.le_i(hi)]);
                    self.prove_core(
                        st,
                        g,
                        &ok,
                        pos(e),
                        "refinement_assign",
                        "fill value in the refined element range",
                        None,
                    );
                }
                let filled = av.like(cells, av.n.clone(), &av.name);
                self.store_collection_place(&dst.expr, st, Val::Arr(filled), g)?;
                self.post_refine(e, &[0], st, g)?;
                return Ok(Val::Unit);
            }
            "arr_reserve" => {
                let cnt = arg(1)?.try_ast()?;
                let ok = self.z.and(&[cnt.ge_i(0), cnt.le_i(MAX_LEN)]);
                self.prove_core(
                    st,
                    g,
                    &ok,
                    pos(e),
                    "call_requires",
                    "precondition of arr_reserve",
                    None,
                );
                return Ok(Val::Unit);
            }
            "arr_truncate" => {
                // SD-LANG-37 (R-6g4-7): Vec::truncate on an array place; the element map is kept, only the length
                let av = arg(0)?.try_arr()?;
                let cnt = arg(1)?.try_ast()?;
                self.prove_core(
                    st,
                    g,
                    &cnt.ge_i(0),
                    pos(e),
                    "call_requires",
                    "precondition of arr_truncate: n >= 0",
                    None,
                );
                let n = self.z.ite(&cnt.lt(&av.n), cnt, &av.n);
                let Expr::InoutArg(place) = &x.args[0] else {
                    return Err("missing inout place".into());
                };
                let name = match place.expr.as_ref() {
                    Expr::Var(v) => &v.name,
                    _ => &av.name,
                };
                let nv = av.like(av.a.clone(), n, name);
                if let Some(width) = nv.elem.narrow_width() {
                    self.assume(st, g, self.narrow_elem_domain(&nv.a, &nv.n, width));
                }
                self.store_collection_place(&place.expr, st, Val::Arr(nv), g)?;
                self.post_refine(e, &[0], st, g)?;
                return Ok(Val::Unit);
            }
            "arr_push" => {
                // LB6 SX (R-6g5-5): k values land at len(a)..len(a)+k, in order
                let av = arg(0)?.try_arr()?;
                let k = args.len() as i64 - 1;
                // R-6g4-2a (SD-LANG-35): no length precondition, as hand `Vec::push`; both back ends stop the
                // program before a push past 2^40 (the hand capacity overflow stop), so the bound is a fact here
                let room = av.n.add(&self.z.int(k)).le_i(MAX_LEN);
                self.assume(st, g, room);
                let mut arr = av.a.clone();
                for i in 1..args.len() {
                    let v = arg(i)?.try_ast()?;
                    self.prove_elem_range(st, g, pos(e), av.elem, v, "for the pushed value");
                    arr = arr.store(&av.n.add(&self.z.int(i as i64 - 1)), v);
                }
                let Expr::InoutArg(place) = &x.args[0] else {
                    return Err("missing inout place".into());
                };
                // LB6 IF (R-6g5-2): the place may be a struct field; store_collection_place rebuilds the owner
                let name = match place.expr.as_ref() {
                    Expr::Var(var) => &var.name,
                    _ => &av.name,
                };
                let nv = av.like(arr, av.n.add(&self.z.int(k)), name);
                if let Some(width) = nv.elem.narrow_width() {
                    self.assume(st, g, self.narrow_elem_domain(&nv.a, &nv.n, width));
                }
                self.store_collection_place(&place.expr, st, Val::Arr(nv), g)?;
                self.post_refine(e, &[0], st, g)?;
                return Ok(Val::Unit);
            }
            "arr_append" => {
                let dv = arg(0)?.try_arr()?;
                let sv = arg(1)?.try_arr()?;
                let start = arg(2)?.try_ast()?;
                let cnt = arg(3)?.try_ast()?;
                let need = dv.n.add(cnt);
                let ok = self.z.and(&[
                    start.ge_i(0),
                    cnt.ge_i(0),
                    start.add(cnt).le(&sv.n),
                    need.le_i(MAX_LEN),
                ]);
                self.prove_core(
                    st,
                    g,
                    &ok,
                    pos(e),
                    "call_requires",
                    "precondition of arr_append",
                    None,
                );
                let p = self.z.int_const("arr_append!p");
                let inr = self.z.and(&[p.ge(&dv.n), p.lt(&need)]);
                let body = self.z.ite(
                    &inr,
                    &sv.a.select(&start.add(&p).sub(&dv.n)),
                    &dv.a.select(&p),
                );
                let lam = self.z.lambda(&[p], &body);
                let Expr::InoutArg(place) = &x.args[0] else {
                    return Err("missing inout place".into());
                };
                let name = match place.expr.as_ref() {
                    Expr::Var(v) => &v.name,
                    _ => &dv.name,
                };
                let nv = dv.like(lam, need, name);
                if let Some(width) = nv.elem.narrow_width() {
                    self.assume(st, g, self.narrow_elem_domain(&nv.a, &nv.n, width));
                }
                self.store_collection_place(&place.expr, st, Val::Arr(nv), g)?;
                self.post_refine(e, &[0], st, g)?;
                return Ok(Val::Unit);
            }
            "arr_sort" => {
                // P19 (R-6z2-3): a fresh a' with len(a') == len(a), sorted(a') and a permutation of a through two
                // fresh inverse witnesses p, q of 0..n (one pair per call)
                let av = arg(0)?.try_arr()?.clone();
                self.k += 1;
                let id = self.k;
                let nv0 = self.fresh(&format!("arr_sort!{id}"), &Ty::Array(av.elem));
                let na = nv0.try_arr()?.a.clone();
                let int = self.z.int_sort();
                let p = self
                    .z
                    .func_decl(&format!("arr_sort!p{id}"), &[int.clone()], &int);
                let q = self
                    .z
                    .func_decl(&format!("arr_sort!q{id}"), &[int.clone()], &int);
                let n = av.n.clone();
                let k = self.z.int_const("arr_sort!k");
                let inr = |x: &Ast| self.z.and(&[x.ge_i(0), x.lt(&n)]);
                let pk = p.apply1(&k);
                let qk = q.apply1(&k);
                let fwd = self.z.and(&[
                    inr(&pk),
                    na.select(&k).eq(&av.a.select(&pk)),
                    q.apply1(&pk).eq(&k),
                ]);
                let bwd = self.z.and(&[
                    inr(&qk),
                    av.a.select(&k).eq(&na.select(&qk)),
                    p.apply1(&qk).eq(&k),
                ]);
                let f1 = self.z.forall_multi(
                    std::slice::from_ref(&k),
                    &inr(&k).implies(&fwd),
                    &[na.select(&k)],
                );
                let f2 = if invalid_trigger_term(&av.a) {
                    self.z
                        .forall(std::slice::from_ref(&k), &inr(&k).implies(&bwd), &[])
                } else {
                    self.z.forall_multi(
                        std::slice::from_ref(&k),
                        &inr(&k).implies(&bwd),
                        &[av.a.select(&k)],
                    )
                };
                let sorted = self.sorted_fact(&na, &n);
                let Expr::InoutArg(place) = &x.args[0] else {
                    return Err("arr_sort destination is not an inout place".into());
                };
                let name = match place.expr.as_ref() {
                    Expr::Var(v) => &v.name,
                    _ => &av.name,
                };
                let nv = av.like(na, n, name);
                let mut facts = vec![f1, f2, sorted];
                if let Some(width) = nv.elem.narrow_width() {
                    facts.push(self.narrow_elem_domain(&nv.a, &nv.n, width));
                }
                let all = self.z.and(&facts);
                self.assume(st, g, all);
                self.store_collection_place(&place.expr, st, Val::Arr(nv), g)?;
                self.post_refine(e, &[0], st, g)?;
                return Ok(Val::Unit);
            }
            "copy_range" | "copy_within" | "pruv_copy_slices" => {
                let dv = arg(0)?.try_arr()?.clone();
                let i = arg(1)?.try_ast()?.clone();
                let (sv, j, cnt, dst, src) = if n == "pruv_copy_slices" {
                    let count = arg(2)?.try_ast()?.sub(&i);
                    let j = arg(4)?.try_ast()?.clone();
                    let same = count.eq(&arg(5)?.try_ast()?.sub(&j));
                    self.prove_core(
                        st,
                        g,
                        &same,
                        pos(e),
                        "index_oob",
                        "copy ranges have equal lengths",
                        None,
                    );
                    (arg(3)?.try_arr()?.clone(), j, count, "dst", "src")
                } else if n == "copy_within" {
                    (
                        dv.clone(),
                        arg(2)?.try_ast()?.clone(),
                        arg(3)?.try_ast()?.clone(),
                        "dst",
                        "src",
                    )
                } else {
                    (
                        arg(2)?.try_arr()?.clone(),
                        arg(3)?.try_ast()?.clone(),
                        arg(4)?.try_ast()?.clone(),
                        "i",
                        "j",
                    )
                };
                let obs = [
                    (i.ge_i(0), format!("{n} start 0 <= {dst} for {}", dv.name)),
                    (j.ge_i(0), format!("{n} start 0 <= {src} for {}", sv.name)),
                    (cnt.ge_i(0), format!("{n} length 0 <= n")),
                    (
                        i.add(&cnt).le(&dv.n),
                        format!("{n} {dst} + n <= len({})", dv.name),
                    ),
                    (
                        j.add(&cnt).le(&sv.n),
                        format!("{n} {src} + n <= len({})", sv.name),
                    ),
                ];
                for (ob, msg) in obs {
                    self.prove_core(&st, g, &ob, pos(e), "index_oob", &msg, None);
                }
                // a definitional (array-theory) update, no quantified assumption: the content fact, the frame fact and
                // len(dst') == len(dst) hold by construction
                let p = self.z.int_const(&format!("{n}!p"));
                let inr = self.z.and(&[i.le(&p), p.lt(&i.add(&cnt))]);
                let body = self
                    .z
                    .ite(&inr, &sv.a.select(&j.add(&p).sub(&i)), &dv.a.select(&p));
                let lam = self.z.lambda(&[p], &body);
                let Expr::InoutArg(dst_place) = &x.args[0] else {
                    return Err("copy destination is not an inout place".into());
                };
                let name = match dst_place.expr.as_ref() {
                    Expr::Var(v) => &v.name,
                    _ => &dv.name,
                };
                let nv = dv.like(lam, dv.n.clone(), name);
                if let Some(width) = nv.elem.narrow_width() {
                    // Both operands have the same narrow element domain.
                    let dom = self.narrow_elem_domain(&nv.a, &nv.n, width);
                    self.assume(st, g, dom);
                }
                self.store_collection_place(&dst_place.expr, st, Val::Arr(nv), g)?;
                self.post_refine(e, &[0], st, g)?;
                return Ok(Val::Unit);
            }
            "load_be" | "load_le" => {
                let av = arg(0)?.try_arr()?.clone();
                let i = arg(1)?.try_ast()?.clone();
                let nb = lit_width(&x.args[2]);
                if code {
                    let ob = self.z.and(&[i.ge_i(0), i.add_i(nb).le(&av.n)]);
                    self.prove_core(
                        &st,
                        g,
                        &ob,
                        pos(e),
                        "index_oob",
                        &format!("word in bounds for {}[i..i+{}]", av.name, nb),
                        None,
                    );
                }
                let offset = |k| if n == "load_le" { nb - 1 - k } else { k };
                let mut cat = av.a.select(&i.add_i(offset(0))).int2bv(8);
                for k in 1..nb {
                    let b = av.a.select(&i.add_i(offset(k))).int2bv(8);
                    cat = cat.concat(&b);
                }
                let u = cat.bv2int(false);
                let r = if nb == 8 && x.ty.as_deref() != Some("u64") {
                    self.z.ite(
                        &u.raw_lt(&self.z.int_str("9223372036854775808")),
                        &u,
                        &u.sub(&self.z.int_str("18446744073709551616")),
                    )
                } else {
                    u
                };
                if code && !self.bv_shadow.contains_key(&r.id()) {
                    // L-gaps 18 (4.4zc-WL): the word as fresh byte bit-vectors b_k with a[i+k] == BV2Int(b_k) (the
                    // elements are bytes); the facts are assumed only where a bit builtin uses this word.
                    let bv8 = self.z.bv_sort(8);
                    let id = self.bv_shadow.len();
                    let bytes: Vec<Ast> = (0..nb)
                        .map(|k| self.z.constant(&format!("wb!{}!{}", id, k), &bv8))
                        .collect();
                    let links: Vec<Ast> = (0..nb)
                        .map(|k| {
                            av.a.select(&i.add_i(k))
                                .raw_eq(&bytes[k as usize].bv2int(false))
                        })
                        .collect();
                    let mut pat = bytes[offset(0) as usize].clone();
                    for k in 1..nb {
                        pat = pat.concat(&bytes[offset(k) as usize]);
                    }
                    if nb < 8 {
                        let zero = self.z.int(0).int2bv((64 - 8 * nb) as u32);
                        pat = zero.concat(&pat);
                    }
                    self.bv_shadow.insert(r.id(), (r.clone(), pat, links));
                }
                return Ok(Val::Int(r));
            }
            "store_be" | "store_le" => {
                let av = arg(0)?.try_arr()?.clone();
                let i = arg(1)?.try_ast()?.clone();
                let w = arg(2)?.try_ast()?.clone();
                let nb = lit_width(&x.args[3]);
                let ob = self.z.and(&[i.ge_i(0), i.add_i(nb).le(&av.n)]);
                self.prove_core(
                    &st,
                    g,
                    &ob,
                    pos(e),
                    "index_oob",
                    &format!("word in bounds for {}[i..i+{}]", av.name, nb),
                    None,
                );
                let wb = w.int2bv(64);
                let mut arr = av.a.clone();
                for k in 0..nb {
                    let sh = (8 * if n == "store_le" { k } else { nb - 1 - k }) as u32;
                    let byte = wb.extract(sh + 7, sh).bv2int(false);
                    arr = arr.store(&i.add_i(k), &byte);
                }
                let Expr::InoutArg(dst) = &x.args[0] else {
                    return Err("store destination is not an inout place".into());
                };
                let name = match dst.expr.as_ref() {
                    Expr::Var(v) => &v.name,
                    _ => &av.name,
                };
                let value = Val::Arr(av.like(arr, av.n.clone(), name));
                self.store_collection_place(&dst.expr, st, value, g)?;
                self.post_refine(e, &[0], st, g)?;
                return Ok(Val::Unit);
            }
            _ if is_bit_z3(n) => {
                // P2: exact 64-bit two's-complement result as a signed Int (Python BIT_Z3)
                let x0 = arg(0)?.try_ast()?.clone();
                let y0 = arg(1)?.try_ast()?.clone();
                // L-gaps 18 (4.4zc-WL): an operand that is a loaded word or a bit builtin result keeps its pattern.
                let (bx, sx) = self.bit_operand(&x0, st, g, code);
                let (by, sy) = self.bit_operand(&y0, st, g, code);
                let u = match n {
                    "band" => bx.bvand(&by),
                    "bor" => bx.bvor(&by),
                    "wrapping_shl" => bx.bvshl(&by),
                    "ushr" => bx.bvlshr(&by),
                    "wrapping_add" => bx.bvadd(&by),
                    "wrapping_mul" => bx.bvmul(&by),
                    _ => bx.bvxor(&by),
                };
                let ubv = u.clone();
                let u = u.bv2int(false);
                let r = self.z.ite(
                    &u.raw_lt(&self.z.int_str("9223372036854775808")),
                    &u,
                    &u.sub(&self.z.int_str("18446744073709551616")),
                );
                if code && (sx || sy) && !self.bv_shadow.contains_key(&r.id()) {
                    self.bv_shadow.insert(r.id(), (r.clone(), ubv, Vec::new()));
                }
                if code && (n == "wrapping_shl" || n == "ushr") {
                    // shift count must be in 0..64
                    let ob = self.z.and(&[y0.ge_i(0), y0.lt_i(64)]);
                    self.prove_core(
                        &st,
                        g,
                        &ob,
                        pos(e),
                        "shift_range",
                        "shift count in 0..64",
                        None,
                    );
                }
                if code {
                    let f = self.z.and(&[r.ge_i(i64::MIN), r.le_i(i64::MAX)]);
                    self.assume(st, g, f);
                    if n == "band" {
                        let f = y0.ge_i(0).implies(&self.z.and(&[r.ge_i(0), r.le(&y0)]));
                        self.assume(st, g, f);
                        let f = x0.ge_i(0).implies(&self.z.and(&[r.ge_i(0), r.le(&x0)]));
                        self.assume(st, g, f);
                    } else if n == "wrapping_shl" {
                        let f = y0.raw_eq(&self.z.int(0)).implies(&r.eq(&x0));
                        self.assume(st, g, f);
                    } else if n == "ushr" {
                        let f = y0.raw_eq(&self.z.int(0)).implies(&r.eq(&x0));
                        self.assume(st, g, f);
                        let f = x0.ge_i(0).implies(&self.z.and(&[r.ge_i(0), r.le(&x0)]));
                        self.assume(st, g, f);
                        let f = y0.gt_i(0).implies(&r.ge_i(0));
                        self.assume(st, g, f);
                        // literal shift count c with 0 < c < 64 (syntactically an int literal in the source)
                        let c: Option<i128> = match &x.args[1] {
                            Expr::IntLit(l) => l.value.parse::<i128>().ok(),
                            _ => None,
                        };
                        if let Some(c) = c.filter(|c| *c > 0 && *c < 64) {
                            let f =
                                r.raw_le(&self.z.int_str(&((1i128 << (64 - c)) - 1).to_string()));
                            self.assume(st, g, f);
                            let wide = self.z.ite(
                                &x0.lt_i(0),
                                &x0.add(&self.z.int_str("18446744073709551616")),
                                &x0,
                            );
                            let f = r.eq(&wide.div(&self.z.int_str(&(1i128 << c).to_string())));
                            self.assume(st, g, f);
                        }
                    } else if n == "bor" || n == "bxor" {
                        // P2 batch 3: wrapping_add / wrapping_mul get no extra facts
                        let f = self
                            .z
                            .and(&[x0.ge_i(0), y0.ge_i(0)])
                            .implies(&self.z.and(&[r.ge_i(0), r.le(&x0.add(&y0))]));
                        self.assume(st, g, f);
                    }
                }
                return Ok(Val::Int(r));
            }
            "utf8_valid" => {
                let b = arg(0)?.try_arr()?;
                return Ok(Val::Bool(self.model.utf8_valid(&b.n, &b.a)));
            }
            "utf8_valid_span" => {
                let b = arg(0)?.try_arr()?;
                let lo = arg(1)?.try_ast()?;
                let hi = arg(2)?.try_ast()?;
                let valid = self.model.utf8_window(Some(lo), hi, |t| b.a.select(t));
                return Ok(Val::Bool(self.z.and(&[
                    lo.ge_i(0),
                    lo.le(hi),
                    hi.le(&b.n),
                    valid,
                ])));
            }
            "str_from_utf8_view" => {
                let b = arg(0)?.try_arr()?;
                let valid = self.model.utf8_valid(&b.n, &b.a);
                let ty = self.t(x.ty.as_deref()).ok_or("missing UTF-8 view type")?;
                let payload = self.field_put(&payload_ty(Some(&ty), false), arg(0)?, &mut st.pc)?;
                let opt = self.model.opt(Some(&ty))?;
                return Ok(Val::Dt(
                    self.z.ite(&valid, &opt.some.apply1(&payload), &opt.none),
                    ty,
                ));
            }
            "str_from_utf8" => {
                let b = arg(0)?.try_arr()?;
                let ob = self.model.utf8_valid(&b.n, &b.a);
                self.prove_core(
                    &st,
                    g,
                    &ob,
                    pos(e),
                    "utf8_invalid",
                    &format!("valid UTF-8 bytes in {}", b.name),
                    None,
                );
                let res_v = self.try_fresh("str_from_utf8", &Ty::Str)?;
                let res = res_v.try_arr()?;
                self.assume(st, g, res.n.eq(&b.n));
                let k = self.z.int_const("str!k");
                let rng = self.z.and(&[k.ge_i(0), k.lt(&res.n)]);
                let body = res.a.select(&k).eq(&b.a.select(&k));
                let fa = self
                    .z
                    .forall(std::slice::from_ref(&k), &rng.implies(&body), &[]);
                self.assume(st, g, fa);
                self.assume_str_utf8(st, g, &Ty::Str, &res_v);
                return Ok(res_v);
            }
            "str_into_bytes" | "str_bytes" => {
                let bytes = arg(0)?.try_arr()?;
                return Ok(Val::Arr(Arr::new(
                    bytes.a.clone(),
                    bytes.n.clone(),
                    n.to_string(),
                    Elem::U8,
                )));
            }
            "subview" => {
                let base = arg(0)?.try_arr()?;
                let lo = arg(1)?.try_ast()?;
                let hi = arg(2)?.try_ast()?;
                let ob = self.z.and(&[lo.ge_i(0), lo.le(hi), hi.le(&base.n)]);
                let string_view = x.ty.as_deref() == Some("str");
                let string_source = string_view
                    && match &x.args[0] {
                        Expr::Var(v) => {
                            matches!(v.ty.as_deref(), Some("str" | "string" | "boxed_str"))
                        }
                        Expr::FieldAccess(f) => {
                            matches!(f.ty.as_deref(), Some("str" | "string" | "boxed_str"))
                        }
                        Expr::Call(c) => c.name == "vec_get" && c.ty.as_deref() == Some("str"),
                        _ => false,
                    };
                let range_code = if string_source {
                    "string_slice_range"
                } else {
                    "index_oob"
                };
                let p = self.z.int_const("subview!p");
                let body = base.a.select(&lo.add(&p));
                let slice = self.z.lambda(&[p], &body);
                // A contract slice is a pure term, including under a quantifier. dom checks its cuts
                // only where the enclosing short-circuit expression evaluates the comparison.
                if !code {
                    return Ok(Val::Arr(base.like(slice, hi.sub(lo), "subview")));
                }
                self.prove_core(
                    st,
                    g,
                    &ob,
                    pos(e),
                    range_code,
                    &format!("subview range 0 <= lo <= hi <= len({})", base.name),
                    None,
                );
                if string_view {
                    let boundaries = self
                        .z
                        .and(&[self.str_boundary(base, lo), self.str_boundary(base, hi)]);
                    if string_source {
                        self.prove_core(
                            st,
                            g,
                            &boundaries,
                            pos(e),
                            "utf8_boundary",
                            &format!(
                                "subview cuts of {} at UTF-8 character boundaries",
                                base.name
                            ),
                            None,
                        );
                    } else {
                        let valid_span = self.model.utf8_valid(&hi.sub(lo), &slice);
                        let valid_base = self.model.utf8_valid(&base.n, &base.a);
                        let valid = self
                            .z
                            .or(&[valid_span, self.z.and(&[valid_base, boundaries])]);
                        self.prove_core(
                            st,
                            g,
                            &valid,
                            pos(e),
                            "utf8_invalid",
                            &format!("valid UTF-8 bytes in subview of {}", base.name),
                            None,
                        );
                    }
                }
                let value = Val::Arr(base.like(slice, hi.sub(lo), "subview"));
                if string_view {
                    self.assume_str_utf8(st, g, &Ty::Str, &value);
                }
                return Ok(value);
            }
            "substr" => {
                // G2 B1: range → bounds → new result → length assumption → byte-relation assumption.
                let sv = arg(0)?.try_arr()?.clone();
                let lo = arg(1)?.try_ast()?.clone();
                let hi = arg(2)?.try_ast()?.clone();
                let ob = self.z.and(&[lo.ge_i(0), lo.le(&hi), hi.le(&sv.n)]);
                self.prove_core(
                    &st,
                    g,
                    &ob,
                    pos(e),
                    "string_slice_range",
                    &format!("substr range 0 <= lo <= hi <= len({})", sv.name),
                    None,
                );
                let ob = self
                    .z
                    .and(&[self.str_boundary(&sv, &lo), self.str_boundary(&sv, &hi)]);
                self.prove_core(
                    &st,
                    g,
                    &ob,
                    pos(e),
                    "utf8_boundary",
                    &format!("substr cuts of {} at UTF-8 character boundaries", sv.name),
                    None,
                );
                let res_v = self.try_fresh("substr", &Ty::Str)?;
                let res = res_v.try_arr()?.clone();
                let len_fact = res.n.eq(&hi.sub(&lo));
                self.assume(st, g, len_fact);
                let k = self.z.int_const("str!k");
                let rng = self.z.and(&[k.ge_i(0), k.lt(&res.n)]);
                let body = res.a.select(&k).eq(&sv.a.select(&lo.add(&k)));
                let fa = self
                    .z
                    .forall(std::slice::from_ref(&k), &rng.implies(&body), &[]);
                self.assume(st, g, fa);
                self.assume_str_utf8(st, g, &Ty::Str, &res_v);
                return Ok(res_v);
            }
            // G6 A1 (G6_SPEC 11.3): the standard catalog (unless the program declares a function of that name)
            _ if pruv_core::foreign::is_catalog(n) && !self.program.funcs.contains_key(n) => {
                return self.catalog_call(e, x, &args, st, g, code);
            }
            // 4.4k-VS (R-6g9-13): `vec_views_len::<ref T>(parts, k)` (contracts only)
            "vec_views_len" if !self.program.funcs.contains_key(n) => {
                let v = arg(0)?.try_arr()?.clone();
                let k = arg(1)?.try_ast()?.clone();
                let r = self.view_sum_at(&v, &k, st, g)?;
                return Ok(Val::Int(r));
            }
            // LG6-VJ (R-6g9-16): `vec_join::<ref T>(parts, sep)` (the checker admits it only on a view list)
            "vec_join" | "pruv_vec_join"
                if !self.program.funcs.contains_key(n)
                    && matches!(x.args.first(), Some(Expr::Var(_))) =>
            {
                let v = arg(0)?.try_arr()?.clone();
                let sep = arg(1)?.try_arr()?.clone();
                let bytes = x.ty.as_deref() == Some("array_u8");
                return self.view_join(e, &v, &sep, bytes, st, g, code);
            }
            // L3-VP: `vec_pop` exists only on a view list (the checker admits no other use)
            "vec_pop"
                if !self.program.funcs.contains_key(n)
                    && matches!(x.args.first(), Some(Expr::InoutArg(_))) =>
            {
                return self.catalog_call(e, x, &args, st, g, code);
            }
            // R-6g9-12 (P10): `swap(inout P, inout Q)` / `replace(inout P, e)` write the places in order
            // (the checker rejects overlapping places), `replace` returns `old(P)`
            "swap" | "replace"
                if !self.program.funcs.contains_key(n)
                    && matches!(x.args.first(), Some(Expr::InoutArg(_))) =>
            {
                let fresh = |v: &Val| match v {
                    Val::Arr(a) => Val::Arr(a.like(a.a.clone(), a.n.clone(), n)),
                    v => v.clone(),
                };
                // L-gaps 8 (P10-M1): element places `v[i]` (the checker keeps both on one array, their indexes pure
                // and free of v). Reading each place proves its index range; a swap proves the two indexes differ.
                if let Expr::InoutArg(p) = &x.args[0] {
                    if let Expr::Index(pi) = p.expr.as_ref() {
                        let i = self.ev_ast(&pi.index, st, g, code, env)?;
                        let arr = self.ev(&pi.array, st, g, code, env)?.try_arr()?.clone();
                        let old = arr.a.select(&i);
                        if n == "replace" {
                            let new = self.field_put(&arr.elem_ty(), arg(1)?, &mut st.pc)?;
                            if code && arr.elem.narrow_width().is_some() {
                                self.prove_elem_range(
                                    st,
                                    g,
                                    pos(e),
                                    arr.elem,
                                    &new,
                                    "for replace of an element",
                                );
                            }
                            let updated =
                                Val::Arr(arr.like(arr.a.store(&i, &new), arr.n.clone(), &arr.name));
                            self.store_collection_place(&pi.array, st, updated, g)?;
                            self.post_refine(e, &[0], st, g)?;
                            return self.field_val(&arr.elem_ty(), old, n);
                        }
                        let Expr::InoutArg(q) = &x.args[1] else {
                            return Err("swap: second argument is not inout".into());
                        };
                        let Expr::Index(qi) = q.expr.as_ref() else {
                            return Err("swap: element and whole place".into());
                        };
                        let j = self.ev_ast(&qi.index, st, g, code, env)?;
                        if code {
                            self.prove_core(
                                st,
                                g,
                                &i.eq(&j).not(),
                                pos(e),
                                "inout_alias",
                                "the two indices of swap must differ",
                                None,
                            );
                        }
                        let a = arr.a.store(&i, &arr.a.select(&j)).store(&j, &old);
                        let updated = Val::Arr(arr.like(a, arr.n.clone(), &arr.name));
                        self.store_collection_place(&pi.array, st, updated, g)?;
                        return Ok(Val::Unit);
                    }
                }
                let (old, new) = (fresh(arg(0)?), fresh(arg(1)?));
                let Expr::InoutArg(p) = &x.args[0] else {
                    unreachable!()
                };
                self.store_collection_place(&p.expr, st, new, g)?;
                if n == "replace" {
                    self.post_refine(e, &[0], st, g)?;
                    return Ok(old);
                }
                let Expr::InoutArg(q) = &x.args[1] else {
                    return Err("swap: second argument is not inout".into());
                };
                self.store_collection_place(&q.expr, st, old, g)?;
                self.post_refine(e, &[0, 1], st, g)?;
                return Ok(Val::Unit);
            }
            "print" => return Ok(Val::Unit),
            // G3: the datatype of the argument's own type (the legacy one for Option<i64> / Result<i64>)
            "is_some" | "some_val" => {
                let (a, ty) = dt_arg(arg(0)?)?;
                let o = self.model.opt(Some(ty))?;
                return if n == "is_some" {
                    Ok(Val::Bool(o.is_some.apply1(a)))
                } else {
                    self.field_val(&payload_ty(Some(ty), false), o.sval.apply1(a), n)
                };
            }
            "is_ok" | "ok_val" | "err_val" => {
                let (a, ty) = dt_arg(arg(0)?)?;
                let o = self.model.res(Some(ty))?;
                return match n {
                    "is_ok" => Ok(Val::Bool(o.is_ok.apply1(a))),
                    "ok_val" => self.field_val(
                        &payload_ty(Some(ty), false),
                        o.oval.as_ref().ok_or("ok_val of Result<(), E>")?.apply1(a),
                        n,
                    ),
                    _ => self.field_val(&payload_ty(Some(ty), true), o.eval.apply1(a), n),
                };
            }
            _ => {}
        }
        let f: &'a ast::Function = match self.program.funcs.get(n) {
            Some(f) => f,
            None => return Err(format!("'{}'", n)),
        };
        if f.opaque && !code {
            // P13o: a contract application of an opaque function is its symbol
            return Ok(Val::Bool(self.opq(f, &args, st, g)?));
        }
        if x.opaque_c && !code {
            // R-6-2h (GAPFIX-14b S5): a contract application of a loop or recursive function is its ensures-symbol
            return self.ens_app(f, &args, st, g, true);
        }
        let mut cenv = Env::default();
        for (p, a) in f.params.iter().zip(args.iter()) {
            cenv.set(&p.name, a.clone());
        }
        // G5 A1 (5.2 step 2): the pre-call values freeze as the callee's old bindings (scoped to this contract evaluation:
        // the caller's own snapshot map is never touched)
        for (p, a) in f.params.iter().zip(args.iter()) {
            if p.mode_pos.is_some() {
                cenv.set(&old_key(&p.name), a.clone());
            }
        }
        // G3 A2 (4.4): typed re-interpretation of the callee contract under the checker's recorded substitution
        let theta: Mapping = match &x.inst {
            Some(i) => i
                .subst
                .iter()
                .map(|(o, idx, t)| {
                    let actual = if t.is_const_arg() {
                        gtype::substitute(t, &self.theta)
                    } else {
                        t.clone()
                    };
                    ((o.clone(), *idx), actual)
                })
                .collect(),
            None => Mapping::new(),
        };
        let saved = std::mem::replace(&mut self.theta, theta);
        let r = self.call_contract(e, f, st, g, code, cenv);
        self.theta = saved;
        r
    }

    /// P13o (appendix P13o.1, verify.py `opq`): the application of the opaque function f to the argument values: the
    /// uninterpreted `opq!F` over the argument encodings (an array is its contents and its length). Under a quantifier
    /// whose bound variable reaches an argument the application is expanded in place instead (a reveal equation cannot
    /// mention a bound variable). A new application is recorded on the path; if F is revealed on the path its equation
    /// is appended to pc at once.
    /// LG30 (G-LG29-1): every occurrence is recorded with its path guard g (one entry per application and guard);
    /// the body is evaluated under that guard, so the facts it pushes (W of a str read) hold only where the call is
    /// reached, while the definition equation app == body is pushed once per application, unguarded.
    fn opq(&mut self, f: &'a ast::Function, args: &[Val], st: &mut State, g: &[Ast]) -> R<Ast> {
        let parts = opq_parts(args)?;
        if !self.qstack.is_empty()
            && parts
                .iter()
                .any(|t| self.qstack.iter().any(|c| t.occurs(c)))
        {
            return self.opq_body(f, args, st, g);
        }
        if !self.opq_fns.contains_key(&f.name) {
            let dom: Vec<Sort> = parts.iter().map(|t| t.sort()).collect();
            let fd = self
                .z
                .func_decl(&format!("opq!{}", f.name), &dom, &self.z.bool_sort());
            self.opq_fns.insert(f.name.clone(), fd);
        }
        let app = self.opq_fns[&f.name].apply(&parts);
        let i = app.id();
        let key = (i, g.iter().map(|c| c.id()).collect::<Vec<u32>>());
        if !st.app_ids.contains(&key) {
            // A guarded occurrence from one exit does not supply an
            // equation on all paths after a join.
            let scoped = st.rev_scoped.contains_key(&f.name);
            let first = !st
                .apps
                .iter()
                .any(|(_, a, _, path, _)| a.id() == i && (!scoped || path.is_empty()));
            let qs = self.qstack.clone();
            std::rc::Rc::make_mut(&mut st.apps).push((
                f.name.clone(),
                app.clone(),
                args.to_vec(),
                g.to_vec(),
                qs,
            ));
            std::rc::Rc::make_mut(&mut st.app_ids).insert(key);
            if st.rev.contains(&f.name) {
                let qs = self.qstack.clone();
                self.opq_occ(f, &app, args, st, g, &qs, first)?;
            } else if let Some(when) = st.rev_when.get(&f.name).cloned() {
                let mut guard = g.to_vec();
                guard.push(when.clone());
                let body = self.opq_body(f, args, st, &guard)?;
                st.pc.push(when.implies(&app.eq(&body)));
            }
        }
        Ok(app)
    }

    /// LG30 (G-LG29-1, verify.py `opq_occ`): the body of one recorded occurrence, evaluated under its guard g (its
    /// facts go to pc under g); the first occurrence of an application also pushes the unguarded equation app == body.
    /// The quantifier constants qs enclosing the occurrence are bound again while the body is evaluated, so a guard
    /// over a bound variable stays quantified on a later `reveal` (the arguments never mention them).
    #[allow(clippy::too_many_arguments)]
    fn opq_occ(
        &mut self,
        f: &'a ast::Function,
        app: &Ast,
        args: &[Val],
        st: &mut State,
        g: &[Ast],
        qs: &[Ast],
        first: bool,
    ) -> R<()> {
        let n0 = st.pc.len();
        let outer = std::mem::replace(&mut self.qstack, qs.to_vec());
        let b = self.opq_body(f, args, st, g);
        self.qstack = outer;
        let b = b?;
        if first {
            if !self.opq_agg.contains(&f.name) && !self.aggs.is_empty() {
                let names: HashSet<&str> = self.aggs.iter().map(|(_, d)| d.name()).collect();
                if b.applies_any(&names, 1) {
                    self.opq_agg.insert(f.name.clone());
                }
            }
            st.pc.push(app.eq(&b));
        }
        if !st.rev_scoped.contains_key(&f.name) {
            // R-6o-8: the facts of a function revealed outside any open block (they may be pushed while a scoped
            // function's body is evaluated) stay at that block's end
            if st.pc.len() > n0 {
                // SD-LANG-19 audit: an equation of a scoped function met in this body stays recorded under its block
                let scoped: HashSet<u32> = st
                    .rev_scoped
                    .values()
                    .flat_map(|(_, v)| v.iter().copied())
                    .collect();
                let ids: Vec<u32> = st.pc[n0..]
                    .iter()
                    .map(|a| a.id())
                    .filter(|i| !scoped.contains(i))
                    .collect();
                std::rc::Rc::make_mut(&mut st.unscoped).extend(ids);
            }
        } else if st.pc.len() > n0 {
            // R-6o-8 (SD-LANG-19, SD-LANG-11 A2): an equation of another scoped function met while this body was
            // evaluated is already recorded under that function's block; this block's end does not drop it
            let other: HashSet<u32> = st
                .rev_scoped
                .iter()
                .filter(|(n, _)| **n != f.name)
                .flat_map(|(_, (_, v))| v.iter().copied())
                .collect();
            let ids: Vec<u32> = st.pc[n0..]
                .iter()
                .map(|a| a.id())
                .filter(|i| !st.unscoped.contains(i) && !other.contains(i))
                .collect();
            if let Some((_, v)) = std::rc::Rc::make_mut(&mut st.rev_scoped).get_mut(&f.name) {
                v.extend(ids);
            }
        }
        Ok(())
    }

    /// R-6-2h (GAPFIX-14b S5): the application `ens!F(args)` of a function a contract may not expand (loops, mutable
    /// lets, recursion). With `fact`, the ground fact `ranges(args) && requires_F(args) ==> range(app) && ensures_F(args,
    /// app)` is pushed once per application on the path (quantified over the open binders when an argument names one).
    /// F's verified, terminating, effect-free body is the witness that the fact holds for every such argument.
    fn ens_app(
        &mut self,
        f: &'a ast::Function,
        args: &[Val],
        st: &mut State,
        g: &[Ast],
        fact: bool,
    ) -> R<Val> {
        let parts = opq_parts(args)?;
        let boolr = f.ret == "bool";
        if !self.ens_fns.contains_key(&f.name) {
            let dom: Vec<Sort> = parts.iter().map(|t| t.sort()).collect();
            let rs = if boolr {
                self.z.bool_sort()
            } else {
                self.z.int_sort()
            };
            let fd = self.z.func_decl(&format!("ens!{}", f.name), &dom, &rs);
            self.ens_fns.insert(f.name.clone(), fd);
        }
        let app = self.ens_fns[&f.name].apply(&parts);
        let res = if boolr {
            Val::Bool(app.clone())
        } else {
            Val::Int(app.clone())
        };
        let key = (app.id(), vec![u32::MAX]);
        if !fact || st.app_ids.contains(&key) {
            return Ok(res);
        }
        std::rc::Rc::make_mut(&mut st.app_ids).insert(key);
        let mut cenv = Env::default();
        for (p, a) in f.params.iter().zip(args.iter()) {
            cenv.set(&p.name, a.clone());
        }
        let mut ant = self.ens_ranges(f, args);
        for r in &f.requires {
            ant.push(self.ev_ast(r, st, g, false, &cenv)?);
        }
        cenv.set("result", res.clone());
        let mut cons = Vec::new();
        if !boolr {
            cons.push(in_int_range(&self.z, &app, expr_int_width(Some(&f.ret))));
        }
        for en in &f.ensures {
            cons.push(self.ev_ast(en, st, g, false, &cenv)?);
        }
        if cons.is_empty() {
            return Ok(res);
        }
        let c = self.z.and(&cons);
        let fact = if ant.is_empty() {
            c
        } else {
            self.z.and(&ant).implies(&c)
        };
        if parts
            .iter()
            .any(|t| self.qstack.iter().any(|q| t.occurs(q)))
        {
            st.pc.push(self.z.forall(&self.qstack, &fact, &[]));
        } else {
            st.pc.push(fact);
        }
        Ok(res)
    }

    /// R-6-2h (review B1): every integer argument of an ensures-symbol application lies in its parameter's range.
    fn ens_ranges(&self, f: &ast::Function, args: &[Val]) -> Vec<Ast> {
        let mut out = Vec::new();
        for (p, a) in f.params.iter().zip(args.iter()) {
            if let (Some(w), Val::Int(v)) = (intwidth::of(&p.ty), a) {
                out.push(in_int_range(&self.z, v, w));
            }
        }
        out
    }

    /// P13o: the body of the opaque f over the argument values (its contract template; opaque calls in it stay
    /// symbols, so a reveal does not cascade). LG30 (G-LG29-1): evaluated under the guard g of the occurrence.
    fn opq_body(
        &mut self,
        f: &'a ast::Function,
        args: &[Val],
        st: &mut State,
        g: &[Ast],
    ) -> R<Ast> {
        let xa = f
            .x_auto
            .as_ref()
            .ok_or_else(|| format!("opaque {} has no contract expansion", f.name))?;
        let mut cenv = Env::default();
        for (p, a) in f.params.iter().zip(args.iter()) {
            cenv.set(&p.name, a.clone());
        }
        self.ev_ast(xa, st, g, false, &cenv)
    }

    /// P13o: `reveal F;` makes F transparent on the rest of this path: the equation of every application already
    /// met, in the order met; later applications add theirs when met (`opq`).
    /// R-6o-8: with a block scope, a function not yet revealed on the path is revealed up to the block's end
    /// (`unreveal`); one already revealed stays revealed.
    fn reveal(&mut self, name: &str, st: &State, scope: Option<(i64, i64)>) -> R<State> {
        let mut st = st.fork(None);
        if st.rev.contains(name) {
            return Ok(st);
        }
        std::rc::Rc::make_mut(&mut st.rev).insert(name.to_string());
        if let Some(sc) = scope {
            std::rc::Rc::make_mut(&mut st.rev_scoped).insert(name.to_string(), (sc, Vec::new()));
        }
        let apps = std::rc::Rc::clone(&st.apps);
        let mut seen: HashSet<u32> = HashSet::new();
        for (fname, app, args, g, qs) in apps.iter() {
            if fname == name {
                let f: &'a ast::Function = self.program.funcs[fname.as_str()];
                let first = !seen.contains(&app.id());
                self.opq_occ(f, app, args, &mut st, g, qs, first)?;
                seen.insert(app.id());
            }
        }
        Ok(st)
    }

    /// R-6o-8: the end of the `reveal .. in { }` block at `scope`: the functions it revealed are hidden again and the
    /// facts their equations pushed leave pc (dropping hypotheses only weakens the path); facts proved inside the block
    /// (`assert`) stay.
    fn unreveal(&self, scope: (i64, i64), st: &State) -> State {
        let mut st = st.fork(None);
        let names: Vec<String> = st
            .rev_scoped
            .iter()
            .filter(|(_, (sc, _))| *sc == scope)
            .map(|(n, _)| n.clone())
            .collect();
        if names.is_empty() {
            return st;
        }
        let mut drop: HashMap<u32, (usize, Option<&Ast>)> = HashMap::new();
        for n in &names {
            if let Some((_, ids)) = std::rc::Rc::make_mut(&mut st.rev_scoped).remove(n) {
                for i in ids {
                    drop.entry(i).or_insert_with(|| (0, st.rev_when.get(n))).0 += 1;
                }
            }
            std::rc::Rc::make_mut(&mut st.rev).remove(n);
        }
        // one pc occurrence per recorded push, the latest first: an equal fact pushed outside the block (before it, or
        // proved inside it) keeps its own occurrence
        // one backward pass marks the removed positions, one retain removes them: O(P + D) per block end
        let mut drop = drop;
        let mut dropped: HashSet<u32> = HashSet::new();
        let mut gone = vec![false; st.pc.len()];
        let mut i = st.pc.len();
        while i > 0 && !drop.is_empty() {
            i -= 1;
            let id = st.pc[i].id();
            if let Some((c, when)) = drop.get_mut(&id) {
                // Where the function had already been revealed on entry,
                // the block's equation remains available on that path.
                if let Some(guard) = when {
                    st.pc[i] = guard.implies(&st.pc[i]);
                } else {
                    gone[i] = true;
                }
                *c -= 1;
                if *c == 0 {
                    drop.remove(&id);
                }
                dropped.insert(id);
            }
        }
        if !dropped.is_empty() {
            let mut k = 0;
            st.pc.retain(|_| {
                k += 1;
                !gone[k - 1]
            });
        }
        // SD-LANG-20 (R-6o-8): a fact that left pc is no longer deduplicated (`obs`), so a later read adds it again
        // (the W of a str field first read in the block's opaque body)
        if !dropped.is_empty() {
            for a in st.pc.iter() {
                dropped.remove(&a.id());
            }
        }
        if !dropped.is_empty() {
            std::rc::Rc::make_mut(&mut st.obs).retain(|i| !dropped.contains(i));
        }
        st
    }

    /// P13o: the opaque functions applied on this path and not revealed, sorted.
    pub(crate) fn hidden(&self, st: &State) -> Vec<String> {
        let s: BTreeSet<&String> = st
            .apps
            .iter()
            .map(|(n, _, _, _, _)| n)
            .filter(|n| !st.rev.contains(*n))
            .collect();
        s.into_iter().cloned().collect()
    }

    fn prove_call_inv_requires(
        &mut self,
        e: &Expr,
        f: &ast::Function,
        st: &mut State,
        g: &[Ast],
        env: &Env,
    ) -> R<()> {
        let mut prev = g.to_vec();
        for (i, ic) in self.inv_clauses(f, false).into_iter().enumerate() {
            let what = format!(
                "invariant of {} (line {}) for parameter {} of {}",
                ic.sname,
                pruv_core::diagnostic::plain_line(ic.line),
                ic.who,
                f.name
            );
            for (dom, code) in self.dom_obligations(&ic.expr, st, &prev, env)? {
                self.prove_core(
                    st,
                    &prev,
                    &dom,
                    pos(e),
                    "struct_invariant",
                    &what,
                    Some(&format!("({}, '{}')", i, code)),
                );
                prev.push(dom);
            }
            let ob = self.ev_ast(&ic.expr, st, g, false, env)?;
            self.prove_core(
                st,
                g,
                &ob,
                pos(e),
                "struct_invariant",
                &what,
                Some(&i.to_string()),
            );
            prev.push(ob);
        }
        Ok(())
    }

    /// The part of `call` that runs under the callee's substitution (verify.py `try:` body): requires, fresh result, ensures.
    fn call_contract(
        &mut self,
        e: &Expr,
        f: &'a ast::Function,
        st: &mut State,
        g: &[Ast],
        code: bool,
        mut cenv: Env,
    ) -> R<Val> {
        let n = f.name.as_str();
        if code {
            // LG16: the synthesized struct-invariant requires come before the user's
            self.prove_call_inv_requires(e, f, st, g, &cenv)?;
            // The call site does not prove the callee's requires domain (the callee's own run() already proves it).
            for r in &f.requires {
                let ob = self.ev_ast(r, st, g, false, &cenv)?;
                self.prove_core(
                    &st,
                    g,
                    &ob,
                    pos(e),
                    "call_requires",
                    &format!(
                        "precondition of {} (line {})",
                        n,
                        pruv_core::diagnostic::plain_line(r.line())
                    ),
                    None,
                );
            }
            // G9 A1: only a call inside the caller's own recursive SCC
            self.termination(e, f, st, g, &cenv)?;
            self.call_cost(e, f, st, g, &cenv)?;
        }
        let ios: Vec<usize> = f
            .params
            .iter()
            .enumerate()
            .filter(|(_, p)| p.mode_pos.is_some())
            .map(|(i, _)| i)
            .collect();
        if !ios.is_empty() {
            self.inout_finals(e, f, &ios, &mut cenv, st, g)?; // G5 A1 (5.2 step 5): fresh same-length contents
        }
        let ret = Ty::from_name(&f.ret);
        if ret == Ty::Unit {
            // G6 A1 (11.4): a trusted unit result still assumes its ensures; G9 A1: so does a member of a recursive SCC, after
            // the termination obligations above (also when called from outside the SCC).
            // G4 A1 (G4_SPEC 5): in explicit visibility mode every ordinary unit call assumes its ensures too.
            // G5 A1: every inout call applies its ensures, in legacy single-file mode too
            if !ios.is_empty()
                || f.foreign.is_some()
                || self.program.scc_id.contains_key(n)
                || self.explicit()
            {
                // (legacy ordinary unit functions keep the legacy behaviour)
                for ic in self.call_inv_ensures(f) {
                    let v = self.ev_ast(&ic.expr, st, g, false, &cenv)?; // LG16
                    self.assume(st, g, v);
                }
                for en in &f.ensures {
                    let v = self.ev_ast(en, st, g, false, &cenv)?;
                    self.assume(st, g, v);
                }
            }
            if !ios.is_empty() {
                self.post_refine(e, &ios, st, g)?;
            }
            return Ok(Val::Unit);
        }
        let rty = if self.theta.is_empty() {
            ret
        } else {
            Ty::from_gtype(&gtype::substitute(&ret.to_gtype(), &self.theta))
        };
        let res = if self.program.sort_keys.contains(n) {
            Val::Int(self.sort_key_app(n, cenv.get(&f.params[0].name))?)
        } else {
            self.try_fresh(&format!("ret_{}", n), &rty)?
        };
        self.assume_str_utf8(st, g, &rty, &res);
        if let Val::Arr(ra) = &res {
            let w = self.z.and(&[ra.n.ge_i(0), ra.n.le_i(MAX_LEN)]);
            self.assume(st, g, w);
            if let Some(width) = ra.elem.narrow_width() {
                // P7-1 B: a fixed-array result holds values of its element type
                let d = self.narrow_elem_domain(&ra.a, &ra.n, width);
                self.assume(st, g, d);
            } else if let Some(domain) = self.fixed_array_domain(ra)? {
                self.assume(st, g, domain);
            } else if f.foreign.is_some() && is_vec_i64(&rty) {
                // G6b: a fresh foreign Vec<i64>
                let d = self.i64_dom(ra);
                self.assume(st, g, d);
            }
        } else if let Val::File(f) = &res {
            self.assume(st, g, self.wf_file(f));
        } else if let Val::Proc(p) = &res {
            self.assume(st, g, self.wf_proc(p));
        } else if let Val::Sock(p) = &res {
            self.assume(st, g, self.wf_sock(p));
        } else if let Val::Loop(p) = &res {
            self.assume(st, g, self.wf_loop(p));
        } else if let Val::Lis(l) = &res {
            self.assume(st, g, self.wf_lis(l));
        } else if let Val::PArgs(a) = &res {
            self.assume(st, g, self.wf_pargs(a));
        } else if let Val::Map(rm) = &res {
            // G6 A1
            let w = self.wf_map(rm)?;
            self.assume(st, g, w);
        } else if let Some(w) = self.try_wf(&rty, res.try_ast()?)? {
            self.assume(st, g, w);
        }
        // P07: the callee's body is its contract expansion (no requires, so its code proof covers every argument):
        // the result equals the template over the arguments. Evaluated before "result" is bound, so a parameter
        // named result keeps its argument value.
        let xv = match (code, &f.x_auto) {
            // P13o: the result is the symbol; its body is known only where F is revealed
            (true, _) if f.opaque => Some(self.opq(f, &args_of(&cenv, f), st, g)?),
            (true, Some(xa)) => Some(self.ev_ast(xa, st, g, false, &cenv)?),
            _ => None,
        };
        if code && f.ens_sym {
            // R-6-2h (GAPFIX-14b S5): F is deterministic (no effects, values in), so a code call is the symbol a
            // contract application of F denotes
            let app = self.ens_app(f, &args_of(&cenv, f), st, g, false)?;
            let eq = res.try_ast()?.eq(app.try_ast()?);
            self.assume(st, g, eq);
        }
        cenv.set("result", res.clone());
        for ic in self.call_inv_ensures(f) {
            let v = self.ev_ast(&ic.expr, st, g, false, &cenv)?; // LG16
            self.assume(st, g, v);
        }
        for en in &f.ensures {
            let v = self.ev_ast(en, st, g, false, &cenv)?;
            self.assume(st, g, v);
        }
        if let Some(v) = xv {
            let eq = res.try_ast()?.eq(&v);
            self.assume(st, g, eq);
        }
        if !ios.is_empty() {
            self.post_refine(e, &ios, st, g)?;
        }
        Ok(res)
    }

    /// verify.py `par` (G7 A1): entry actuals and requires, all finals, joined ensures,
    /// then refinements checked using only the corresponding branch's ensures.
    fn par(&mut self, p: &ast::Par, st: &State) -> R<State> {
        let mut st = st.fork(None);
        let mut branches = Vec::new();
        for e in &p.calls {
            let c = match e {
                Expr::Call(c) => c,
                _ => return Err("par: not a call".into()),
            };
            let f: &'a ast::Function = self
                .program
                .funcs
                .get(&c.name)
                .copied()
                .ok_or_else(|| format!("'{}'", c.name))?;
            let mut args = Vec::new();
            for a in &c.args {
                args.push(self.ev0(a, &mut st, &[], true)?);
            }
            let mut cenv = Env::default();
            for (pm, a) in f.params.iter().zip(&args) {
                cenv.set(&pm.name, a.clone());
            }
            let ios: Vec<usize> = f
                .params
                .iter()
                .enumerate()
                .filter(|(_, pm)| pm.mode_pos.is_some())
                .map(|(i, _)| i)
                .collect();
            for &i in &ios {
                cenv.set(&old_key(&f.params[i].name), args[i].clone());
            }
            let theta: Mapping = match &c.inst {
                Some(i) => i
                    .subst
                    .iter()
                    .map(|(o, idx, t)| ((o.clone(), *idx), t.clone()))
                    .collect(),
                None => Mapping::new(),
            };
            branches.push((e, f, cenv, ios, theta));
        }
        for (e, f, cenv, _, theta) in &branches {
            let saved = std::mem::replace(&mut self.theta, theta.clone());
            let r = (|| -> R<()> {
                self.prove_call_inv_requires(e, f, &mut st, &[], cenv)?;
                for req in &f.requires {
                    let ob = self.ev_ast(req, &mut st, &[], false, cenv)?;
                    self.prove_core(
                        &st,
                        &[],
                        &ob,
                        pos(e),
                        "call_requires",
                        &format!(
                            "precondition of {} (line {})",
                            f.name,
                            pruv_core::diagnostic::plain_line(req.line())
                        ),
                        None,
                    );
                }
                self.termination(e, f, &mut st, &[], cenv)?;
                self.call_cost(e, f, &mut st, &[], cenv)
            })();
            self.theta = saved;
            r?;
        }
        for (e, f, cenv, ios, theta) in &mut branches {
            if !ios.is_empty() {
                // LG5: a generic resizable final takes the branch's element type
                let saved = std::mem::replace(&mut self.theta, theta.clone());
                let r = self.inout_finals(e, f, ios, cenv, &mut st, &[]);
                self.theta = saved;
                r?;
            }
        }
        let base = st.fork(None);
        for (_, f, cenv, _, theta) in &branches {
            let saved = std::mem::replace(&mut self.theta, theta.clone());
            let r = (|| -> R<()> {
                for ic in self.call_inv_ensures(f) {
                    let ob = self.ev_ast(&ic.expr, &mut st, &[], false, cenv)?; // LG16
                    self.assume(&mut st, &[], ob);
                }
                for en in &f.ensures {
                    let ob = self.ev_ast(en, &mut st, &[], false, cenv)?;
                    self.assume(&mut st, &[], ob);
                }
                Ok(())
            })();
            self.theta = saved;
            r?;
        }
        for (e, f, cenv, ios, theta) in &branches {
            let c = match e {
                Expr::Call(c) => c,
                _ => unreachable!(),
            };
            if !ios
                .iter()
                .any(|&i| matches!(&c.args[i], Expr::InoutArg(ia) if !ia.post_refine.is_empty()))
            {
                continue;
            }
            let mut b = base.fork(None);
            let saved = std::mem::replace(&mut self.theta, theta.clone());
            let r = (|| -> R<()> {
                for ic in self.call_inv_ensures(f) {
                    let ob = self.ev_ast(&ic.expr, &mut b, &[], false, cenv)?; // LG16
                    self.assume(&mut b, &[], ob);
                }
                for en in &f.ensures {
                    let ob = self.ev_ast(en, &mut b, &[], false, cenv)?;
                    self.assume(&mut b, &[], ob);
                }
                Ok(())
            })();
            self.theta = saved;
            r?;
            for &i in ios {
                if let Expr::InoutArg(ia) = &c.args[i] {
                    for a in &ia.post_refine {
                        st.pc.push(self.check_assert(a, &mut b)?);
                    }
                }
            }
        }
        Ok(st)
    }

    /// verify.py `inout_finals` (G5 A1, G5_SPEC 5.2 step 5): for every inout argument in parameter order, fresh contents of
    /// exactly the pre-call length (same length term, same element type, the element domain for narrow integers). The final array is what the
    /// callee's ensures denote by the parameter name, and it rebinds the caller's marked place. All finals exist before any
    /// ensures clause is assumed, so relational ensures may connect several of them.
    fn inout_finals(
        &mut self,
        e: &Expr,
        f: &'a ast::Function,
        ios: &[usize],
        cenv: &mut Env,
        st: &mut State,
        g: &[Ast],
    ) -> R<()> {
        let call = match e {
            Expr::Call(c) => c,
            _ => return Err("inout_finals: not a call".to_string()),
        };
        for &i in ios {
            let pname = f.params[i].name.as_str();
            let place = match call.args.get(i) {
                Some(Expr::InoutArg(ia)) => ia.expr.as_ref(),
                _ => return Err("inout_finals: missing inout argument".to_string()),
            };
            let mut root = place;
            while let Expr::FieldAccess(field) = root {
                root = &field.base;
            }
            let Expr::Var(root) = root else {
                return Err("inout_finals: operand is not a place".into());
            };
            let name = &root.name;
            let pre = cenv.get(&old_key(pname));
            let ty = Ty::from_name(&f.params[i].ty);
            let ty = Ty::from_gtype(&gtype::substitute(&ty.to_gtype(), &self.theta));
            let nv = match pre {
                Val::Arr(pre) if !self.program.resize_params.contains(&(f.name.clone(), i)) => {
                    let fresh_ty = if matches!(ty.coll(), Some(Coll::Vec(_))) {
                        ty.clone()
                    } else {
                        pre.array_ty()
                    };
                    let fv = self.try_fresh(name, &fresh_ty)?;
                    let fa = fv.try_arr()?;
                    let nv = pre.like(fa.a.clone(), pre.n.clone(), name);
                    if let Some(width) = nv.elem.narrow_width() {
                        let d = self.narrow_elem_domain(&nv.a, &nv.n, width);
                        self.assume(st, g, d);
                    }
                    // P7-1 B: a fixed inout keeps the range of its element type across the call
                    if let Some(d) = self.fixed_array_domain(&nv)? {
                        self.assume(st, g, d);
                    }
                    Val::Arr(nv)
                }
                _ => {
                    let nv = self.try_fresh(name, &ty)?;
                    if let Some(wf) = self.wf_of_val(&ty, &nv)? {
                        self.assume(st, g, wf);
                    }
                    if let Val::Arr(a) = &nv {
                        // LG5: a generic [T] has no wf, so its new length gets the entry bounds
                        let b = self.z.and(&[a.n.ge_i(0), a.n.le_i(MAX_LEN)]);
                        self.assume(st, g, b);
                    }
                    nv
                }
            };
            if let (Val::Dt(before, _), Val::Dt(after, _)) = (pre, &nv) {
                let changed = self.program.struct_len_changes.get(&(f.name.clone(), i));
                for frame in self
                    .model
                    .array_field_len_frame(&ty, before, after, changed)?
                {
                    self.assume(st, g, frame);
                }
            }
            cenv.set(pname, nv.clone());
            self.store_collection_place(place, st, nv, g)?;
        }
        Ok(())
    }

    /// verify.py `post_refine` (G5 A1, G5_SPEC 5.2 step 8): the refinement of every marked refined local must hold right after
    /// the call (refinement_assign, proved from the callee ensures and the remaining facts; never assumed beforehand). The
    /// assertions were attached to the inout argument by refine.rs.
    fn post_refine(&mut self, e: &Expr, ios: &[usize], st: &mut State, g: &[Ast]) -> R<()> {
        let call = match e {
            Expr::Call(c) => c,
            _ => return Ok(()),
        };
        for &i in ios {
            if let Some(Expr::InoutArg(ia)) = call.args.get(i) {
                for a in &ia.post_refine {
                    let ob = self.check_assert_guarded(a, st, g)?;
                    self.assume(st, g, ob);
                }
            }
        }
        Ok(())
    }

    /// verify.py `check_assert` (G5 A1): prove one assertion (user or synthesized by refine.rs) on st; returns its value term.
    fn check_assert(&mut self, s: &ast::Assert, st: &mut State) -> R<Ast> {
        self.check_assert_guarded(s, st, &[])
    }

    fn check_assert_guarded(&mut self, s: &ast::Assert, st: &mut State, guard: &[Ast]) -> R<Ast> {
        let spos = mk_pos(s.line, s.col);
        self.check_dom_e(
            st,
            guard,
            &s.cond,
            spos,
            "variant_field lookups in assertion are defined",
            None,
        )?;
        let ob = self.ev0_ast(&s.cond, st, guard, false)?;
        match &s.origin_code {
            None => self.prove_core(&st, guard, &ob, spos, "assert", "assertion", None),
            Some(code) => {
                // An assert synthesized by refine.rs: its own code and the source description. The description also goes into the duplicate-suppression key,
                // so multiple points of one annotation are all reported.
                let what = s.origin_what.as_deref().unwrap_or("");
                self.prove_core(&st, guard, &ob, spos, code, what, Some(what));
            }
        }
        Ok(ob)
    }

    fn has_cost(&self) -> bool {
        self.f.is_some_and(|f| f.cost.is_some())
    }

    fn spend(&self, st: &mut State, g: &[Ast], units: Ast) {
        if self.has_cost() {
            let units = if g.is_empty() {
                units
            } else {
                self.z.ite(&self.z.and(g), &units, &self.z.int(0))
            };
            st.env
                .set("spent", Val::Int(st.env.get("spent").ast().add(&units)));
        }
    }

    fn cost_value(
        &mut self,
        expr: &Expr,
        st: &mut State,
        g: &[Ast],
        node: Pos,
        env: &Env,
    ) -> R<Ast> {
        if let Some(domain) = self.dom(expr, st, g, env, PKind::All)? {
            self.prove_core(
                &st,
                g,
                &domain,
                node,
                "contract_domain",
                &format!("cost `{}` is defined", expr_text(expr)),
                None,
            );
        }
        self.ev_ast(expr, st, g, false, env)
    }

    fn call_cost(
        &mut self,
        e: &Expr,
        f: &'a ast::Function,
        st: &mut State,
        g: &[Ast],
        cenv: &Env,
    ) -> R<()> {
        if self.has_cost() && !self.in_ghost {
            let expr = f
                .cost
                .as_ref()
                .ok_or_else(|| "callee has no cost".to_string())?;
            let bound = self.cost_value(expr, st, g, pos(e), cenv)?;
            self.spend(st, g, self.z.int(1).add(&bound));
        }
        Ok(())
    }

    /// verify.py `termination` (G9_SPEC 5): the obligations of a call s.f -> f inside one recursive SCC, after the callee requires:
    /// definedness of the instantiated callee measure (existing domain codes), M_f(actuals) >= 0 (`recursive_nonneg`),
    /// M_f(actuals) < M_s.f(frozen entry value) (`recursive_decrease`). Only after these the caller introduces the fresh result
    /// and assumes the callee ensures (so the call's own ensures never justify its own decrease or precondition).
    /// `cenv`: the callee parameters bound to the actual argument values.
    fn termination(
        &mut self,
        e: &Expr,
        f: &'a ast::Function,
        st: &mut State,
        g: &[Ast],
        cenv: &Env,
    ) -> R<()> {
        let Some(sf) = self.f else { return Ok(()) };
        let a = self.program.scc_id.get(&f.name).copied();
        let b = self.program.scc_id.get(&sf.name).copied();
        let (Some(fd), Some(m0)) = (&f.decreases, self.m0.clone()) else {
            return Ok(());
        };
        if a.is_none() || a != b {
            return Ok(());
        }
        self.check_dom_e(
            st,
            g,
            fd,
            pos(e),
            &format!(
                "variant_field lookups in the decreases clause of {} are defined",
                f.name
            ),
            Some(cenv),
        )?;
        let mg = self.ev_ast(fd, st, g, false, cenv)?;
        let tg = expr_text(fd);
        let tf = match &sf.decreases {
            Some(d) => expr_text(d),
            None => return Err("'NoneType' object has no attribute 'decreases'".to_string()),
        };
        let ob = mg.ge_i(0);
        self.prove_core(
            &st,
            g,
            &ob,
            pos(e),
            "recursive_nonneg",
            &format!(
                "decreases measure of {} (`{}`) >= 0 at this call",
                f.name, tg
            ),
            None,
        );
        let ob = mg.lt(&m0);
        self.prove_core(
            &st,
            g,
            &ob,
            pos(e),
            "recursive_decrease",
            &format!(
                "decreases measure of {} (`{}`) < decreases measure of {} at its entry (`{}`)",
                f.name, tg, sf.name, tf
            ),
            None,
        );
        Ok(())
    }

    /// One `call_requires` obligation of a catalog operation (verify.py proc_call `need`): in code only.
    fn proc_need(&mut self, st: &State, g: &[Ast], e: &Expr, code: bool, what: &str, ob: Ast) {
        if code {
            self.prove_core(&st, g, &ob, pos(e), "call_requires", what, None);
        }
    }

    /// verify.py `FnVerifier.proc_call` (G10_PROC_SPEC 2.3, 2.4, 4): the catalog contracts of the proc operations. The requires
    /// of an operation are call_requires obligations in order (code only); an effect operation then gets a fresh result with its
    /// well-formedness and the ensures facts. The argument builder and the observers are exact terms. Parameter observers in the
    /// ensures denote the values at call entry (the actuals in args). Every effect result is a fresh symbol: two identical calls
    /// are never equated.
    #[allow(clippy::too_many_arguments)]
    fn proc_call(
        &mut self,
        e: &Expr,
        n: &str,
        args: &[Val],
        st: &mut State,
        g: &[Ast],
        code: bool,
        rty: Option<Ty>,
    ) -> R<Val> {
        let z = self.z.clone();
        let what = format!("precondition of {} (catalog)", n);
        let arg = |i: usize| -> R<&Val> {
            args.get(i)
                .ok_or_else(|| "not enough values to unpack".to_string())
        };
        match n {
            "proc_pause" => return Ok(Val::Unit),
            "proc_resize"
            | "proc_launch_unattached"
            | "proc_alive"
            | "proc_group_gone"
            | "proc_signal"
            | "proc_signal_raw"
            | "proc_pid" => {
                let rt = rty.ok_or("missing process query type")?;
                let res = self.try_fresh(n, &rt)?;
                if matches!(n, "proc_pid" | "proc_signal_raw") {
                    let value = res.try_ast()?;
                    let max = if n == "proc_pid" { 4294967295 } else { 3 };
                    self.assume(st, g, z.and(&[value.ge_i(0), value.le_i(max)]));
                }
                return Ok(res);
            }
            "proc_run" | "proc_start_id" | "proc_start_marker" => {
                let rt = rty.ok_or("missing process result type")?;
                let res = self.try_fresh(n, &rt)?;
                if let Some(w) = self.wf_of_val(&rt, &res)? {
                    self.assume(st, g, w);
                }
                let (a, ty) = dt_arg(&res)?;
                let o = self.model.res(Some(ty))?;
                let err = o.eval.apply1(a);
                let valid_error = if n != "proc_run" {
                    err.raw_eq(&z.int(1))
                } else {
                    z.and(&[err.ge_i(1), err.ne_i(4), err.le_i(9)])
                };
                self.assume(st, g, o.is_ok.apply1(a).not().implies(&valid_error));
                return Ok(res);
            }
            "proc_args_new" => return Ok(Val::PArgs(z.int(0))),
            "proc_args_push" => {
                let a = arg(0)?.try_pargs()?.clone();
                self.proc_need(st, g, e, code, &what, a.lt_i(MAX_LEN));
                return Ok(Val::PArgs(a.add_i(1)));
            }
            "proc_args_len" => return Ok(Val::Int(arg(0)?.try_pargs()?.clone())),
            // observers: field reads and array selects
            "proc_ok" => return Ok(Val::Bool(arg(0)?.try_proc()?.error.raw_eq(&z.int(0)))),
            "proc_error" => return Ok(Val::Int(arg(0)?.try_proc()?.error.clone())),
            "proc_stdin_open" => return Ok(Val::Bool(arg(0)?.try_proc()?.stdin_open.clone())),
            "proc_eof" | "proc_size" | "proc_byte" => {
                let p = arg(0)?.try_proc()?.clone();
                let sm = arg(1)?.try_ast()?.clone();
                let sok = self.proc_stream_ok(&sm);
                self.proc_need(st, g, e, code, &what, sok);
                if n == "proc_eof" {
                    return Ok(Val::Bool(self.proc_eof_t(&p, &sm)));
                }
                if n == "proc_size" {
                    return Ok(Val::Int(self.proc_size_t(&p, &sm)));
                }
                let i = arg(2)?.try_ast()?.clone();
                let size = self.proc_size_t(&p, &sm);
                self.proc_need(st, g, e, code, &what, z.and(&[i.ge_i(0), i.lt(&size)]));
                let r = z.ite(
                    &sm.raw_eq(&z.int(1)),
                    &p.out.a.select(&i),
                    &p.err.a.select(&i),
                );
                if code {
                    self.assume(st, g, z.and(&[r.ge_i(0), r.le_i(255)]));
                }
                return Ok(Val::Int(r));
            }
            "proc_bytes" => {
                // 4.6: a new array with the snapshot's size and byte map
                let p = arg(0)?.try_proc()?.clone();
                let sm = arg(1)?.try_ast()?.clone();
                let sok = self.proc_stream_ok(&sm);
                self.proc_need(st, g, e, code, &what, sok);
                let a = z.ite(&sm.raw_eq(&z.int(1)), &p.out.a, &p.err.a);
                let size = self.proc_size_t(&p, &sm);
                return Ok(Val::Arr(Arr::new(a, size, n.to_string(), Elem::U8)));
            }
            _ => {}
        }
        // effect operations: requires -> fresh result -> well-formedness -> ensures
        let pr: Option<ProcV> = if n.starts_with("proc_spawn") {
            None
        } else {
            Some(arg(0)?.try_proc()?.clone())
        };
        let no_p = || "not enough values to unpack".to_string();
        match n {
            "proc_spawn_stream"
            | "proc_spawn_pty"
            | "proc_spawn"
            | "proc_spawn_env"
            | "proc_spawn_quiet"
            | "proc_spawn_env_quiet"
            | "proc_spawn_detached"
            | "proc_spawn_direct"
            | "proc_spawn_direct_env" => {}
            "proc_write_str" | "proc_write_bytes" | "proc_close_stdin" => {
                let p = pr.as_ref().ok_or_else(no_p)?;
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[p.error.raw_eq(&z.int(0)), p.stdin_open.clone()]),
                );
            }
            "proc_read" => {
                let p = pr.as_ref().ok_or_else(no_p)?;
                self.proc_need(st, g, e, code, &what, p.error.raw_eq(&z.int(0)));
                let sok = self.proc_stream_ok(arg(1)?.try_ast()?);
                self.proc_need(st, g, e, code, &what, sok);
                let mx = arg(2)?.try_ast()?.clone();
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[mx.gt_i(0), mx.le_i(MAX_LEN)]),
                );
            }
            "proc_read_all" => {
                let p = pr.as_ref().ok_or_else(no_p)?;
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[p.error.raw_eq(&z.int(0)), p.stdin_open.not()]),
                );
            }
            _ => {}
        }
        let rt = rty.ok_or_else(|| "fresh: None".to_string())?;
        let res = self.try_fresh(n, &rt)?;
        if let Some(w) = self.wf_of_val(&rt, &res)? {
            self.assume(st, g, w);
        }
        if n == "proc_wait" || n == "proc_kill" {
            // 4.7: the existing Result<i64> encoding; Ok(0) is never assumed
            let p = pr.as_ref().ok_or_else(no_p)?;
            let r = res.try_ast()?.clone();
            let f1 = p.error.ne_i(0).implies(&r.eq(&self.prelude.err(&p.error)));
            let f2 = self
                .prelude
                .is_err(&r)
                .implies(&z.and(&[self.prelude.eval(&r).ge_i(1), self.prelude.eval(&r).le_i(6)]));
            self.assume(st, g, f1);
            self.assume(st, g, f2);
            return Ok(res);
        }
        let rp = res.try_proc()?.clone();
        let ok = rp.error.raw_eq(&z.int(0));
        let mut facts: Vec<Ast> = Vec::new();
        match n {
            "proc_spawn_stream"
            | "proc_spawn_pty"
            | "proc_spawn"
            | "proc_spawn_env"
            | "proc_spawn_quiet"
            | "proc_spawn_env_quiet"
            | "proc_spawn_detached"
            | "proc_spawn_direct"
            | "proc_spawn_direct_env" => {
                facts.push(
                    if matches!(
                        n,
                        "proc_spawn_detached" | "proc_spawn_direct" | "proc_spawn_direct_env"
                    ) {
                        rp.stdin_open.not()
                    } else {
                        ok.implies(&rp.stdin_open)
                    },
                );
                facts.push(ok.not().implies(&z.and(&[
                    rp.stdin_open.not(),
                    z.or(&[rp.error.raw_eq(&z.int(1)), rp.error.raw_eq(&z.int(2))]),
                ])));
                facts.push(z.and(&[
                    rp.out.n.raw_eq(&z.int(0)),
                    rp.err.n.raw_eq(&z.int(0)),
                    rp.stdout_eof.not(),
                    rp.stderr_eof.not(),
                ]));
            }
            "proc_write_str" | "proc_write_bytes" => {
                let p = pr.as_ref().ok_or_else(no_p)?;
                facts.push(ok.implies(&z.and(&[
                    rp.stdin_open.eq(&p.stdin_open),
                    self.proc_keep_out(&rp, p),
                    self.proc_keep_err(&rp, p),
                ])));
            }
            "proc_close_stdin" => {
                let p = pr.as_ref().ok_or_else(no_p)?;
                facts.push(rp.stdin_open.not());
                facts.push(
                    ok.implies(&z.and(&[self.proc_keep_out(&rp, p), self.proc_keep_err(&rp, p)])),
                );
            }
            "proc_read" => {
                let p = pr.as_ref().ok_or_else(no_p)?;
                let sm = arg(1)?.try_ast()?.clone();
                let mx = arg(2)?.try_ast()?.clone();
                let sz = self.proc_size_t(&rp, &sm);
                facts.push(ok.implies(&z.and(&[sz.ge_i(0), sz.le(&mx)])));
                facts.push(ok.implies(&self.proc_eof_t(&rp, &sm).eq(&sz.raw_eq(&z.int(0)))));
                facts.push(
                    z.and(&[ok.clone(), self.proc_eof_t(p, &sm)])
                        .implies(&sz.raw_eq(&z.int(0))),
                );
                facts.push(
                    z.and(&[ok.clone(), sm.raw_eq(&z.int(1))])
                        .implies(&self.proc_keep_err(&rp, p)),
                );
                facts.push(
                    z.and(&[ok.clone(), sm.raw_eq(&z.int(2))])
                        .implies(&self.proc_keep_out(&rp, p)),
                );
                facts.push(ok.implies(&rp.stdin_open.eq(&p.stdin_open)));
            }
            "proc_read_all" => {
                facts.push(rp.stdin_open.not());
                facts.push(ok.implies(&z.and(&[rp.stdout_eof.clone(), rp.stderr_eof.clone()])));
            }
            _ => return Err(format!("catalog: {}", n)),
        }
        for f in facts {
            self.assume(st, g, f);
        }
        Ok(res)
    }

    /// G10 async section 4: only public snapshots are constrained.
    fn wf_loop(&self, p: &LoopV) -> Ast {
        let z = &self.z;
        let i = z.int_const("ev.wf.slot");
        // Built in the order of Python `_wf_loop` (term creation order steers the solver on quantified goals).
        let head = [
            p.error.ge_i(0),
            p.error.le_i(2),
            p.cap.ge_i(1),
            p.cap.le_i(4096),
            p.count.ge_i(0),
            p.count.le(&p.cap),
            p.last.ge_i(-1),
            p.last.lt(&p.cap),
            p.ev_slot.ge_i(-1),
            p.ev_slot.lt(&p.cap),
            p.ev_kind_.ge_i(0),
            p.ev_kind_.le_i(5),
            p.ev_slot
                .raw_eq(&z.int(-1))
                .raw_eq(&p.ev_kind_.raw_eq(&z.int(0))),
            p.buf.n.ge_i(0),
            p.buf.n.le_i(MAX_LEN),
            p.last.ne_i(-1).implies(&p.kind.select(&p.last).ne_i(0)),
            p.error.ne_i(0).implies(&z.and(&[
                p.last.raw_eq(&z.int(-1)),
                p.ev_slot.raw_eq(&z.int(-1)),
                p.buf.n.raw_eq(&z.int(0)),
            ])),
            self.u8_dom(&p.buf),
            p.now.ge_i(0),
            p.now.le_i(1i64 << 62),
        ];
        let guard = z.and(&[i.ge_i(0), i.lt(&p.cap)]);
        let k0 = p.kind.select(&i).ge_i(0);
        let k4 = p.kind.select(&i).le_i(4);
        let open = z.or(&[p.eof.select(&i), p.write_open.select(&i)]);
        let k13 = z.or(&[
            p.kind.select(&i).raw_eq(&z.int(1)),
            p.kind.select(&i).raw_eq(&z.int(3)),
        ]);
        let slot = z.and(&[k0, k4, open.implies(&k13)]);
        let all = z.forall(std::slice::from_ref(&i), &guard.implies(&slot), &[]);
        let mut v: Vec<Ast> = head.to_vec();
        v.push(all);
        z.and(&v)
    }

    fn async_call(
        &mut self,
        e: &Expr,
        n: &str,
        args: &[Val],
        st: &mut State,
        g: &[Ast],
        code: bool,
        rty: Option<Ty>,
    ) -> R<Val> {
        let z = self.z.clone();
        let into = matches!(n, "ev_read_into" | "ev_proc_read_into");
        let what = format!("precondition of {} (catalog)", n);
        let p = if n != "ev_new" {
            Some(args[0].try_loop()?.clone())
        } else {
            None
        };
        if matches!(n, "ev_ok") {
            return Ok(Val::Bool(p.as_ref().unwrap().error.raw_eq(&z.int(0))));
        }
        if matches!(n, "ev_error") {
            return Ok(Val::Int(p.as_ref().unwrap().error.clone()));
        }
        if matches!(n, "ev_cap") {
            return Ok(Val::Int(p.as_ref().unwrap().cap.clone()));
        }
        if matches!(n, "ev_count") {
            return Ok(Val::Int(p.as_ref().unwrap().count.clone()));
        }
        if matches!(n, "ev_last") {
            return Ok(Val::Int(p.as_ref().unwrap().last.clone()));
        }
        if matches!(n, "ev_event_slot") {
            return Ok(Val::Int(p.as_ref().unwrap().ev_slot.clone()));
        }
        if matches!(n, "ev_event_kind") {
            return Ok(Val::Int(p.as_ref().unwrap().ev_kind_.clone()));
        }
        if matches!(n, "ev_exit") {
            return Ok(Val::Int(p.as_ref().unwrap().exit.clone()));
        }
        if matches!(n, "ev_now_ms") {
            return Ok(Val::Int(p.as_ref().unwrap().now.clone()));
        }
        if matches!(n, "ev_size") {
            return Ok(Val::Int(p.as_ref().unwrap().buf.n.clone()));
        }
        if matches!(n, "ev_kind" | "ev_eof" | "ev_write_open" | "ev_byte") {
            let p = p.as_ref().unwrap();
            let i = args[1].try_ast()?.clone();
            self.proc_need(
                st,
                g,
                e,
                code,
                &what,
                z.and(&[
                    i.ge_i(0),
                    i.lt(if n == "ev_byte" { &p.buf.n } else { &p.cap }),
                ]),
            );
            let a = match n {
                "ev_kind" => &p.kind,
                "ev_eof" => &p.eof,
                "ev_write_open" => &p.write_open,
                _ => &p.buf.a,
            };
            return Ok(if n == "ev_eof" || n == "ev_write_open" {
                Val::Bool(a.select(&i))
            } else {
                Val::Int(a.select(&i))
            });
        }
        if matches!(n, "ev_bytes") {
            let p = p.as_ref().unwrap();
            return Ok(Val::Arr(Arr::new(
                p.buf.a.clone(),
                p.buf.n.clone(),
                n.into(),
                Elem::U8,
            )));
        }
        if n == "ev_new" {
            let cap = args[0].try_ast()?.clone();
            self.proc_need(
                st,
                g,
                e,
                code,
                &what,
                z.and(&[(cap.clone()).ge_i(1), (cap.clone()).le_i(4096)]),
            );
            let res = self.try_fresh(n, &rty.unwrap())?;
            let r = res.try_loop()?.clone();
            self.assume(st, g, self.wf_loop(&r));
            self.assume(st, g, (r.error.clone()).raw_eq(&z.int(0)));
            self.assume(st, g, (r.cap.clone()).eq(&cap.clone()));
            self.assume(st, g, (r.count.clone()).raw_eq(&z.int(0)));
            self.assume(st, g, (r.last.clone()).raw_eq(&z.int(-1)));
            self.assume(st, g, (r.ev_slot.clone()).raw_eq(&z.int(-1)));
            self.assume(st, g, (r.ev_kind_.clone()).raw_eq(&z.int(0)));
            self.assume(st, g, (r.exit.clone()).raw_eq(&z.int(0)));
            self.assume(st, g, (r.buf.n.clone()).raw_eq(&z.int(0)));
            self.assume(st, g, r.kind.eq(&z.const_array(&z.int_sort(), &z.int(0))));
            self.assume(
                st,
                g,
                r.eof.eq(&z.const_array(&z.int_sort(), &z.bool_val(false))),
            );
            self.assume(
                st,
                g,
                r.write_open
                    .eq(&z.const_array(&z.int_sort(), &z.bool_val(false))),
            );
            return Ok(res);
        }
        let p = p.unwrap();
        if n == "ev_refresh" {
            // R-6r-4c: only the stored clock changes, even on a loop with an error.
            let now = self.fresh_int("ev_refresh.now");
            self.assume(
                st,
                g,
                z.and(&[now.ge(&p.now), now.ge_i(0), now.le_i(1i64 << 62)]),
            );
            return Ok(Val::Loop(LoopV { now, ..p }));
        }
        if matches!(n, "ev_close") {
            let res = self.try_fresh(n, &rty.unwrap())?;
            let rv = res.try_ast()?.clone();

            self.assume(st, g, p.error.ne_i(0).implies(&self.prelude.is_err(&rv)));
            self.assume(
                st,
                g,
                self.prelude.is_ok(&rv).implies(&z.and(&[
                    p.error.raw_eq(&z.int(0)),
                    self.prelude.oval(&rv).eq(&p.count),
                ])),
            );
            self.assume(
                st,
                g,
                self.prelude.is_err(&rv).implies(&z.and(&[
                    self.prelude.eval(&rv).ge(&z.ite(
                        &p.error.raw_eq(&z.int(0)),
                        &z.int(3),
                        &z.int(1),
                    )),
                    self.prelude.eval(&rv).le_i(8),
                ])),
            );
            return Ok(res);
        }
        self.proc_need(st, g, e, code, &what, (p.error.clone()).raw_eq(&z.int(0)));
        if matches!(
            n,
            "ev_add_socket" | "ev_add_listener" | "ev_add_process" | "ev_add_timer" | "ev_accept"
        ) {
            self.proc_need(st, g, e, code, &what, (p.count.clone()).lt(&p.cap.clone()));
        }
        if matches!(n, "ev_add_socket") {
            let h = args[1].try_sock()?;
            self.proc_need(st, g, e, code, &what, (h.error.clone()).raw_eq(&z.int(0)));
        }
        if matches!(n, "ev_add_listener") {
            let h = args[1].try_lis()?;
            self.proc_need(st, g, e, code, &what, (h.error.clone()).raw_eq(&z.int(0)));
        }
        if matches!(n, "ev_add_process") {
            let h = args[1].try_proc()?;
            self.proc_need(st, g, e, code, &what, (h.error.clone()).raw_eq(&z.int(0)));
        }
        if matches!(n, "ev_add_timer" | "ev_wait") {
            let ms = args[1].try_ast()?.clone();
            self.proc_need(
                st,
                g,
                e,
                code,
                &what,
                z.and(&[
                    ms.ge_i(if n == "ev_wait" { -1 } else { 0 }),
                    ms.le_i(86400000),
                ]),
            );
        }
        if n == "ev_wait_until" {
            // R-6r-4a: the deadline is at most one day after the stored reading (as ev_wait's range)
            let d = args[1].try_ast()?.clone();
            self.proc_need(st, g, e, code, &what, d.le(&p.now.add(&z.int(86400000))));
        }
        if matches!(n, "ev_proc_wait_for" | "ev_proc_write_for") {
            let ms = args.last().unwrap().try_ast()?.clone();
            self.proc_need(
                st,
                g,
                e,
                code,
                &what,
                z.and(&[ms.ge_i(0), ms.le_i(86400000)]),
            );
        }
        if into
            || matches!(
                n,
                "ev_read"
                    | "ev_write"
                    | "ev_shutdown_write"
                    | "ev_accept"
                    | "ev_proc_read"
                    | "ev_proc_write"
                    | "ev_proc_close_stdin"
                    | "ev_proc_wait"
                    | "ev_remove"
                    | "ev_proc_wait_for"
                    | "ev_proc_write_for"
            )
        {
            let i = args[1].try_ast()?.clone();
            self.proc_need(
                st,
                g,
                e,
                code,
                &what,
                z.and(&[(i.clone()).ge_i(0), (i.clone()).lt(&p.cap.clone())]),
            );
            let k = p.kind.select(&i);
            let expected = if n == "ev_accept" {
                2
            } else if n.starts_with("ev_proc_") {
                3
            } else {
                1
            };
            self.proc_need(
                st,
                g,
                e,
                code,
                &what,
                if n == "ev_remove" {
                    k.ne_i(0)
                } else {
                    k.raw_eq(&z.int(expected))
                },
            );
        }
        if matches!(
            n,
            "ev_write"
                | "ev_shutdown_write"
                | "ev_proc_write"
                | "ev_proc_close_stdin"
                | "ev_proc_write_for"
        ) {
            let i = args[1].try_ast()?.clone();
            self.proc_need(
                st,
                g,
                e,
                code,
                &what,
                (p.write_open.clone()).select(&i.clone()),
            );
        }
        if matches!(n, "ev_read" | "ev_proc_read") {
            let mx = args.last().unwrap().try_ast()?.clone();
            self.proc_need(
                st,
                g,
                e,
                code,
                &what,
                z.and(&[(mx.clone()).gt_i(0), (mx.clone()).le_i(MAX_LEN)]),
            );
        }
        if matches!(n, "ev_proc_read" | "ev_proc_read_into") {
            let stream = args[2].try_ast()?.clone();
            self.proc_need(
                st,
                g,
                e,
                code,
                &what,
                z.or(&[
                    (stream.clone()).raw_eq(&z.int(1)),
                    (stream.clone()).raw_eq(&z.int(2)),
                ]),
            );
        }
        let ios = [args.len().saturating_sub(2), args.len().saturating_sub(1)];
        let read_count = if into {
            let Expr::Call(call) = e else {
                return Err("read into: not a call".into());
            };
            let [Expr::InoutArg(dst), Expr::InoutArg(count)] = &call.args[ios[0]..] else {
                return Err("read into: missing inout argument".into());
            };
            let pre = args[ios[0]].try_arr()?;
            let Expr::Var(dst_var) = dst.expr.as_ref() else {
                return Err("read into: invalid destination".into());
            };
            let Expr::Var(count_var) = count.expr.as_ref() else {
                return Err("read into: invalid count".into());
            };
            let fresh = self.try_fresh(&dst_var.name, &pre.array_ty())?;
            let after = pre.like(fresh.try_arr()?.a.clone(), pre.n.clone(), &dst_var.name);
            self.assume(st, g, self.u8_dom(&after));
            let count_val = self.try_fresh(&count_var.name, &Ty::I64)?;
            let count_after = count_val.try_ast()?.clone();
            if let Some(w) = self.try_wf(&Ty::I64, &count_after)? {
                self.assume(st, g, w);
            }
            self.assume(
                st,
                g,
                z.and(&[count_after.ge_i(0), count_after.le(&after.n)]),
            );
            self.store(st, &dst_var.name, Val::Arr(after), g)?;
            self.store(st, &count_var.name, count_val, g)?;
            Some(count_after)
        } else {
            None
        };
        let res = self.try_fresh(n, &rty.unwrap())?;
        let r = res.try_loop()?.clone();
        self.assume(st, g, self.wf_loop(&r));
        self.assume(st, g, (r.cap.clone()).eq(&p.cap.clone()));
        if matches!(
            n,
            "ev_add_socket" | "ev_add_listener" | "ev_add_process" | "ev_add_timer" | "ev_accept"
        ) {
            let a = r.last.clone();
            let ok = r.error.raw_eq(&z.int(0));
            let added = z.and(&[ok.clone(), a.ne_i(-1)]);
            let k = z.int(if n == "ev_add_timer" {
                4
            } else if n == "ev_add_process" {
                3
            } else if n == "ev_add_listener" {
                2
            } else {
                1
            });
            self.assume(
                st,
                g,
                (added.clone()).implies(&z.and(&[
                    (a.clone()).ge_i(0),
                    (a.clone()).lt(&p.cap.clone()),
                    ((p.kind.clone()).select(&a.clone())).raw_eq(&z.int(0)),
                    (r.count.clone()).eq(&(p.count.clone()).add(&z.int(1))),
                    (r.kind.clone()).eq(&(p.kind.clone()).store(&a.clone(), &k.clone())),
                    (r.eof.clone()).eq(&(p.eof.clone()).store(&a.clone(), &z.bool_val(false))),
                ])),
            );
            self.assume(
                st,
                g,
                ((added.clone()).not()).implies(&z.and(&[
                    (r.last.clone()).raw_eq(&z.int(-1)),
                    (r.count.clone()).eq(&p.count.clone()),
                    (r.kind.clone()).eq(&p.kind.clone()),
                    (r.eof.clone()).eq(&p.eof.clone()),
                    (r.write_open.clone()).eq(&p.write_open.clone()),
                ])),
            );
            let opened = if n == "ev_add_socket" {
                args[1].try_sock()?.write_open.clone()
            } else if n == "ev_add_process" {
                args[1].try_proc()?.stdin_open.clone()
            } else {
                z.bool_val(n == "ev_accept")
            };
            self.assume(
                st,
                g,
                (added.clone()).implies(
                    &(r.write_open.clone())
                        .eq(&(p.write_open.clone()).store(&a.clone(), &opened.clone())),
                ),
            );
            if n != "ev_accept" {
                self.assume(st, g, ok.implies(&a.ne_i(-1)));
            }
            if n == "ev_add_timer" {
                self.assume(st, g, ok);
            }
        } else if n == "ev_remove" {
            // G10 §5.6: removing a listener whose wake-up connect fails records loop error 2 (pruv_ev_end)
            let listener = p.kind.select(args[1].try_ast()?).raw_eq(&z.int(2));
            self.assume(st, g, listener.not().implies(&r.error.raw_eq(&z.int(0))));
            self.assume(
                st,
                g,
                listener.implies(&z.or(&[r.error.raw_eq(&z.int(0)), r.error.raw_eq(&z.int(2))])),
            );
            self.assume(st, g, (r.last.clone()).raw_eq(&z.int(-1)));
        } else {
            self.assume(st, g, (r.error.clone()).raw_eq(&z.int(0)));
            self.assume(st, g, (r.last.clone()).raw_eq(&z.int(-1)));
        }
        if n == "ev_wait_until" {
            // R-6r-4a: the reading never goes back, and a wait that reports no event has a later reading or reached d
            let d = args[1].try_ast()?.clone();
            self.assume(st, g, r.now.ge(&p.now));
            self.assume(
                st,
                g,
                r.ev_kind_
                    .raw_eq(&z.int(0))
                    .implies(&z.or(&[r.now.gt(&p.now), r.now.ge(&d)])),
            );
        } else if n != "ev_new" {
            self.assume(st, g, r.now.eq(&p.now));
        }
        if matches!(n, "ev_wait" | "ev_wait_until") {
            let i = r.ev_slot.clone();
            let k = r.ev_kind_.clone();
            if n == "ev_wait" {
                let ms = args[1].try_ast()?.clone();
                self.assume(
                    st,
                    g,
                    ((ms.clone()).raw_eq(&z.int(-1))).implies(&(k.clone()).ne_i(0)),
                );
            }
            self.assume(
                st,
                g,
                (z.or(&[(k.clone()).raw_eq(&z.int(1)), (k.clone()).raw_eq(&z.int(3))])).implies(
                    &z.or(&[
                        ((p.kind.clone()).select(&i.clone())).raw_eq(&z.int(1)),
                        ((p.kind.clone()).select(&i.clone())).raw_eq(&z.int(3)),
                    ]),
                ),
            );
            self.assume(
                st,
                g,
                ((k.clone()).raw_eq(&z.int(2)))
                    .implies(&((p.kind.clone()).select(&i.clone())).raw_eq(&z.int(2))),
            );
            self.assume(
                st,
                g,
                ((k.clone()).raw_eq(&z.int(4)))
                    .implies(&((p.kind.clone()).select(&i.clone())).raw_eq(&z.int(4))),
            );
            self.assume(
                st,
                g,
                ((k.clone()).raw_eq(&z.int(5))).implies(&z.and(&[
                    ((p.kind.clone()).select(&i.clone())).ge_i(1),
                    ((p.kind.clone()).select(&i.clone())).le_i(3),
                ])),
            );
            self.assume(
                st,
                g,
                ((k.clone()).raw_eq(&z.int(4))).implies(
                    &z.and(&[
                        (r.kind.clone()).eq(&(p.kind.clone()).store(&i.clone(), &z.int(0))),
                        (r.eof.clone()).eq(&(p.eof.clone()).store(&i.clone(), &z.bool_val(false))),
                        (r.write_open.clone())
                            .eq(&(p.write_open.clone()).store(&i.clone(), &z.bool_val(false))),
                        (r.count.clone()).eq(&(p.count.clone()).sub(&z.int(1))),
                    ]),
                ),
            );
            self.assume(
                st,
                g,
                ((k.clone()).ne_i(4)).implies(&z.and(&[
                    (r.kind.clone()).eq(&p.kind.clone()),
                    (r.count.clone()).eq(&p.count.clone()),
                ])),
            );
            self.assume(
                st,
                g,
                ((k.clone()).raw_eq(&z.int(5))).implies(
                    &z.and(&[
                        (r.eof.clone()).eq(&(p.eof.clone()).store(&i.clone(), &z.bool_val(false))),
                        (r.write_open.clone())
                            .eq(&(p.write_open.clone()).store(&i.clone(), &z.bool_val(false))),
                    ]),
                ),
            );
            self.assume(
                st,
                g,
                (z.and(&[(k.clone()).ne_i(4), (k.clone()).ne_i(5)])).implies(&z.and(&[
                    (r.eof.clone()).eq(&p.eof.clone()),
                    (r.write_open.clone()).eq(&p.write_open.clone()),
                ])),
            );
        }
        if into
            || matches!(
                n,
                "ev_read"
                    | "ev_write"
                    | "ev_shutdown_write"
                    | "ev_proc_read"
                    | "ev_proc_write"
                    | "ev_proc_close_stdin"
                    | "ev_proc_wait"
                    | "ev_remove"
                    | "ev_proc_wait_for"
                    | "ev_proc_write_for"
            )
        {
            let i = args[1].try_ast()?.clone();
            let freed = matches!(n, "ev_remove" | "ev_proc_wait");
            let k = if freed {
                z.int(0)
            } else if n == "ev_proc_wait_for" {
                r.kind.select(&i)
            } else {
                p.kind.select(&i)
            };
            self.assume(
                st,
                g,
                (r.kind.clone()).eq(&(p.kind.clone()).store(&i.clone(), &k.clone())),
            );
            self.assume(
                st,
                g,
                (r.eof.clone())
                    .eq(&(p.eof.clone()).store(&i.clone(), &(r.eof.clone()).select(&i.clone()))),
            );
            self.assume(
                st,
                g,
                (r.write_open.clone()).eq(&(p.write_open.clone())
                    .store(&i.clone(), &(r.write_open.clone()).select(&i.clone()))),
            );
            if n == "ev_proc_wait_for" {
                // G10-ASYNC-DEADLINE: either the slot was freed (as ev_proc_wait) or it was kept with stdin as it was
                // (SD21-G1: the wait does not close stdin)
                self.assume(
                    st,
                    g,
                    z.or(&[
                        z.and(&[
                            r.kind.select(&i).raw_eq(&z.int(0)),
                            r.eof.select(&i).not(),
                            r.write_open.select(&i).not(),
                            r.count.eq(&p.count.sub(&z.int(1))),
                        ]),
                        z.and(&[
                            r.kind.select(&i).raw_eq(&z.int(3)),
                            r.eof.select(&i).eq(&p.eof.select(&i)),
                            r.write_open.select(&i).eq(&p.write_open.select(&i)),
                            r.count.eq(&p.count),
                            r.exit.eq(&p.exit),
                        ]),
                    ]),
                );
            } else {
                self.assume(
                    st,
                    g,
                    r.count.eq(&if freed {
                        p.count.sub(&z.int(1))
                    } else {
                        p.count.clone()
                    }),
                );
            }
            if n == "ev_proc_wait_for" {
            } else if freed {
                self.assume(st, g, ((r.eof.clone()).select(&i.clone())).not());
                self.assume(st, g, ((r.write_open.clone()).select(&i.clone())).not());
            } else if let Some(count) = &read_count {
                self.assume(st, g, p.eof.select(&i).implies(&r.eof.select(&i)));
                self.assume(st, g, r.eof.select(&i).implies(&count.raw_eq(&z.int(0))));
            } else if matches!(n, "ev_read" | "ev_proc_read") {
                let mx = args.last().unwrap().try_ast()?.clone();
                self.assume(st, g, (r.buf.n.clone()).le(&mx.clone()));
                self.assume(
                    st,
                    g,
                    ((p.eof.clone()).select(&i.clone()))
                        .implies(&(r.eof.clone()).select(&i.clone())),
                );
                self.assume(
                    st,
                    g,
                    ((r.eof.clone()).select(&i.clone()))
                        .implies(&(r.buf.n.clone()).raw_eq(&z.int(0))),
                );
                self.assume(
                    st,
                    g,
                    ((r.write_open.clone()).select(&i.clone()))
                        .implies(&(p.write_open.clone()).select(&i.clone())),
                );
            } else {
                self.assume(
                    st,
                    g,
                    ((r.eof.clone()).select(&i.clone())).eq(&(p.eof.clone()).select(&i.clone())),
                );
            }
            if matches!(n, "ev_shutdown_write" | "ev_proc_close_stdin") {
                self.assume(st, g, r.write_open.select(&i).not());
            }
        }
        if !matches!(n, "ev_wait" | "ev_wait_until") {
            self.assume(
                st,
                g,
                r.error
                    .raw_eq(&z.int(0))
                    .implies(&(r.ev_slot.clone()).eq(&p.ev_slot.clone())),
            );
            self.assume(
                st,
                g,
                r.error
                    .raw_eq(&z.int(0))
                    .implies(&(r.ev_kind_.clone()).eq(&p.ev_kind_.clone())),
            );
        }
        if !matches!(n, "ev_proc_wait" | "ev_proc_wait_for") {
            self.assume(st, g, (r.exit.clone()).eq(&p.exit.clone()));
        }
        if !matches!(n, "ev_read" | "ev_proc_read") {
            self.assume(
                st,
                g,
                r.error
                    .raw_eq(&z.int(0))
                    .implies(&(r.buf.n.clone()).eq(&p.buf.n.clone())),
            );
            self.assume(
                st,
                g,
                r.error
                    .raw_eq(&z.int(0))
                    .implies(&(r.buf.a.clone()).eq(&p.buf.a.clone())),
            );
        }
        if into {
            self.post_refine(e, &ios, st, g)?;
        }
        Ok(res)
    }

    /// G10 net catalog contracts, using call-entry snapshots.
    #[allow(clippy::too_many_arguments)]
    fn net_call(
        &mut self,
        e: &Expr,
        n: &str,
        args: &[Val],
        st: &mut State,
        g: &[Ast],
        code: bool,
        rty: Option<Ty>,
    ) -> R<Val> {
        let z = self.z.clone();
        let what = format!("precondition of {} (catalog)", n);
        let arg = |i: usize| -> R<&Val> {
            args.get(i)
                .ok_or_else(|| "not enough values to unpack".to_string())
        };
        // observers: field reads and array selects
        match n {
            "net_ok" => return Ok(Val::Bool(arg(0)?.try_sock()?.error.raw_eq(&z.int(0)))),
            "net_error" => return Ok(Val::Int(arg(0)?.try_sock()?.error.clone())),
            "net_write_open" => return Ok(Val::Bool(arg(0)?.try_sock()?.write_open.clone())),
            "net_eof" => return Ok(Val::Bool(arg(0)?.try_sock()?.eof.clone())),
            "net_size" => return Ok(Val::Int(arg(0)?.try_sock()?.buf.n.clone())),
            "net_byte" => {
                let sv = arg(0)?.try_sock()?.clone();
                let i = arg(1)?.try_ast()?.clone();
                self.proc_need(st, g, e, code, &what, z.and(&[i.ge_i(0), i.lt(&sv.buf.n)]));
                let r = sv.buf.a.select(&i);
                if code {
                    self.assume(st, g, z.and(&[r.ge_i(0), r.le_i(255)]));
                }
                return Ok(Val::Int(r));
            }
            "net_listener_ok" => return Ok(Val::Bool(arg(0)?.try_lis()?.error.raw_eq(&z.int(0)))),
            "net_listener_error" => return Ok(Val::Int(arg(0)?.try_lis()?.error.clone())),
            "net_listener_port" => return Ok(Val::Int(arg(0)?.try_lis()?.port.clone())),
            "net_bytes" => {
                // 4.6: a new array with the snapshot's length and byte map
                let sv = arg(0)?.try_sock()?.clone();
                return Ok(Val::Arr(Arr::new(
                    sv.buf.a.clone(),
                    sv.buf.n.clone(),
                    n.to_string(),
                    Elem::U8,
                )));
            }
            _ => {}
        }
        // effect operations: requires -> fresh result -> well-formedness -> ensures
        match n {
            "net_listen" => {
                let port = arg(1)?.try_ast()?.clone();
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[port.ge_i(0), port.le_i(65535)]),
                );
            }
            "net_accept" => {
                let l = arg(0)?.try_lis()?.clone();
                self.proc_need(st, g, e, code, &what, l.error.raw_eq(&z.int(0)));
            }
            "net_connect" => {
                let port = arg(1)?.try_ast()?.clone();
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[port.ge_i(1), port.le_i(65535)]),
                );
            }
            "net_write_str" | "net_write_bytes" | "net_shutdown_write" => {
                let p = arg(0)?.try_sock()?.clone();
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[p.error.raw_eq(&z.int(0)), p.write_open.clone()]),
                );
            }
            "net_set_timeout" => {
                let p = arg(0)?.try_sock()?.clone();
                self.proc_need(st, g, e, code, &what, p.error.raw_eq(&z.int(0)));
                let ms = arg(1)?.try_ast()?.clone();
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[ms.ge_i(0), ms.le_i(86400000)]),
                );
            }
            "net_read" => {
                let p = arg(0)?.try_sock()?.clone();
                self.proc_need(st, g, e, code, &what, p.error.raw_eq(&z.int(0)));
                let mx = arg(1)?.try_ast()?.clone();
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[mx.gt_i(0), mx.le_i(MAX_LEN)]),
                );
            }
            "net_read_all" => {
                let p = arg(0)?.try_sock()?.clone();
                self.proc_need(st, g, e, code, &what, p.error.raw_eq(&z.int(0)));
            }
            _ => {}
        }
        let rt = rty.ok_or_else(|| "fresh: None".to_string())?;
        let res = self.try_fresh(n, &rt)?;
        if let Some(w) = self.wf_of_val(&rt, &res)? {
            self.assume(st, g, w);
        }
        if n == "net_close" || n == "net_listener_close" {
            // 4.7: the existing Result<i64> encoding; Ok(0) exactly when there is no entry error
            let perr = if n == "net_close" {
                arg(0)?.try_sock()?.error.clone()
            } else {
                arg(0)?.try_lis()?.error.clone()
            };
            let top = if n == "net_close" { 6 } else { 2 };
            let r = res.try_ast()?.clone();
            let f1 = perr.ne_i(0).implies(&r.eq(&self.prelude.err(&perr)));
            let f2 = perr
                .raw_eq(&z.int(0))
                .implies(&r.eq(&self.prelude.ok(&z.int(0))));
            let f3 = self.prelude.is_err(&r).implies(&z.and(&[
                self.prelude.eval(&r).ge_i(1),
                self.prelude.eval(&r).le_i(top),
            ]));
            self.assume(st, g, f1);
            self.assume(st, g, f2);
            self.assume(st, g, f3);
            return Ok(res);
        }
        let mut facts: Vec<Ast> = Vec::new();
        if n == "net_listen" {
            let rl = res.try_lis()?.clone();
            let ok = rl.error.raw_eq(&z.int(0));
            facts.push(
                ok.not()
                    .implies(&z.or(&[rl.error.raw_eq(&z.int(1)), rl.error.raw_eq(&z.int(2))])),
            );
        } else {
            let rp = res.try_sock()?.clone();
            let ok = rp.error.raw_eq(&z.int(0));
            let fail = ok.not();
            let empty_fresh = || {
                z.and(&[
                    rp.write_open.clone(),
                    rp.buf.n.raw_eq(&z.int(0)),
                    rp.eof.not(),
                ])
            };
            match n {
                "net_accept" => {
                    facts.push(ok.implies(&empty_fresh()));
                    facts.push(fail.implies(&z.and(&[
                        rp.error.raw_eq(&z.int(5)),
                        rp.buf.n.raw_eq(&z.int(0)),
                        rp.eof.not(),
                    ])));
                }
                "net_connect" => {
                    facts.push(ok.implies(&empty_fresh()));
                    facts.push(fail.implies(&z.and(&[
                        z.or(&[rp.error.raw_eq(&z.int(1)), rp.error.raw_eq(&z.int(2))]),
                        rp.buf.n.raw_eq(&z.int(0)),
                        rp.eof.not(),
                    ])));
                }
                "net_write_str" | "net_write_bytes" => {
                    let p = arg(0)?.try_sock()?.clone();
                    facts.push(ok.implies(
                        &z.and(&[rp.write_open.eq(&p.write_open), self.net_keep_buf(&rp, &p)]),
                    ));
                    facts.push(
                        fail.implies(
                            &z.or(&[rp.error.raw_eq(&z.int(4)), rp.error.raw_eq(&z.int(6))]),
                        ),
                    );
                }
                "net_shutdown_write" => {
                    let p = arg(0)?.try_sock()?.clone();
                    facts.push(rp.write_open.not());
                    facts.push(ok.implies(&self.net_keep_buf(&rp, &p)));
                    facts.push(fail.implies(&rp.error.raw_eq(&z.int(4))));
                }
                "net_set_timeout" => {
                    let p = arg(0)?.try_sock()?.clone();
                    facts.push(ok.implies(
                        &z.and(&[rp.write_open.eq(&p.write_open), self.net_keep_buf(&rp, &p)]),
                    ));
                    facts.push(fail.implies(&rp.error.raw_eq(&z.int(4)))); // the OS refused the timeout (A2 audit)
                }
                "net_read" => {
                    let p = arg(0)?.try_sock()?.clone();
                    let mx = arg(1)?.try_ast()?.clone();
                    let sz = rp.buf.n.clone();
                    facts.push(ok.implies(&z.and(&[sz.ge_i(0), sz.le(&mx)])));
                    facts.push(ok.implies(&rp.eof.eq(&sz.raw_eq(&z.int(0)))));
                    facts.push(
                        z.and(&[ok.clone(), p.eof.clone()])
                            .implies(&sz.raw_eq(&z.int(0))),
                    );
                    facts.push(ok.implies(&rp.write_open.eq(&p.write_open)));
                    facts.push(
                        fail.implies(
                            &z.or(&[rp.error.raw_eq(&z.int(3)), rp.error.raw_eq(&z.int(6))]),
                        ),
                    );
                }
                "net_read_all" => {
                    let p = arg(0)?.try_sock()?.clone();
                    facts.push(
                        ok.implies(&z.and(&[rp.eof.clone(), rp.write_open.eq(&p.write_open)])),
                    );
                    facts.push(
                        fail.implies(
                            &z.or(&[rp.error.raw_eq(&z.int(3)), rp.error.raw_eq(&z.int(6))]),
                        ),
                    );
                }
                _ => return Err(format!("catalog: {}", n)),
            }
        }
        for f in facts {
            self.assume(st, g, f);
        }
        Ok(res)
    }

    /// verify.py `catalog_call` (G6_SPEC 11.3): the standard catalog; every requires is a `call_requires` obligation
    /// (only in code), then an exact term or a fresh symbol with catalog facts is the result.
    fn sort_key_app(&mut self, name: &str, value: &Val) -> R<Ast> {
        let parts = opq_parts(std::slice::from_ref(value))?;
        let decl = self
            .sort_key_fns
            .entry(name.to_string())
            .or_insert_with(|| {
                let sorts: Vec<_> = parts.iter().map(Ast::sort).collect();
                self.z
                    .func_decl(&format!("sort_key!{name}"), &sorts, &self.z.int_sort())
            });
        Ok(decl.apply(&parts))
    }

    fn catalog_call(
        &mut self,
        e: &Expr,
        x: &ast::Call,
        args: &[Val],
        st: &mut State,
        g: &[Ast],
        code: bool,
    ) -> R<Val> {
        let n = x.name.as_str();
        let rty = self.t(x.ty.as_deref());
        let z = self.z.clone();
        fn av<'v>(args: &'v [Val], i: usize) -> R<&'v Val> {
            args.get(i)
                .ok_or_else(|| "not enough values to unpack".to_string())
        }
        let argv = move |i: usize| av(args, i);
        // need(ob): `precondition of NAME (catalog)`, in code only
        let what = format!("precondition of {} (catalog)", n);
        if n.starts_with("proc_") {
            return self.proc_call(e, n, args, st, g, code, rty);
        }
        if n.starts_with("ev_") {
            return self.async_call(e, n, args, st, g, code, rty);
        }
        if n.starts_with("net_") {
            return self.net_call(e, n, args, st, g, code, rty);
        }
        if pruv_core::foreign::is_file_observer(n) {
            let f = argv(0)?.try_file()?;
            return Ok(match n {
                "file_size" => Val::Int(f.buf.n.clone()),
                "file_byte" => {
                    let i = argv(1)?.try_ast()?;
                    if code {
                        self.prove_core(
                            &st,
                            g,
                            &z.and(&[i.ge_i(0), i.lt(&f.buf.n)]),
                            pos(e),
                            "call_requires",
                            &what,
                            None,
                        );
                    }
                    let r = f.buf.a.select(i);
                    if code {
                        self.assume(st, g, z.and(&[r.ge_i(0), r.le_i(255)]));
                    }
                    Val::Int(r)
                }
                "file_ok" => Val::Bool(f.ok.clone()),
                "file_readable" => Val::Bool(f.readable.clone()),
                _ => Val::Bool(f.writable.clone()),
            });
        }
        if n.starts_with("file_") {
            let f = pruv_core::foreign::catalog_fn(n)
                .ok_or_else(|| "unknown file operation".to_string())?;

            let mut cenv = Env::default();
            for (p, a) in f.params.iter().zip(args) {
                cenv.set(p.name, a.clone());
            }
            for req in &f.requires {
                let ob = self.ev_ast(req, st, g, false, &cenv)?;
                if code {
                    self.prove_core(&st, g, &ob, pos(e), "call_requires", &what, None);
                }
            }
            let rt = rty.ok_or_else(|| "fresh: None".to_string())?;
            let res = self.try_fresh(n, &rt)?;
            if let Some(w) = self.wf_of_val(&rt, &res)? {
                self.assume(st, g, w);
            }
            cenv.set("result", res.clone());
            for en in &f.ensures {
                let v = self.ev_ast(en, st, g, false, &cenv)?;
                self.assume(st, g, v);
            }
            return Ok(res);
        }
        match n {
            "vec_new" | "vec_with_capacity" | "string_new" | "map_new" | "set_new"
            | "map_with_capacity" | "set_with_capacity" => {
                if matches!(
                    n,
                    "vec_with_capacity" | "map_with_capacity" | "set_with_capacity"
                ) && code
                {
                    let cap = argv(0)?.try_ast()?;
                    self.prove_core(
                        st,
                        g,
                        &z.and(&[cap.ge_i(0), cap.le_i(MAX_LEN)]),
                        pos(e),
                        "call_requires",
                        &what,
                        None,
                    );
                }
                let rt = rty.clone().ok_or_else(|| "fresh: None".to_string())?;
                let r = self.try_fresh(n, &rt)?;
                if matches!(
                    n,
                    "map_new" | "set_new" | "map_with_capacity" | "set_with_capacity"
                ) {
                    let r = r.try_map()?.clone();
                    let ksort = self.model.map_key_sort(&r.kty)?;
                    let kt = z.const_array(&ksort, &z.bool_val(false));
                    return Ok(Val::Map(MapV {
                        d: kt,
                        a: r.a.clone(),
                        n: z.int(0),
                        name: n.to_string(),
                        kty: r.kty.clone(),
                        vty: r.vty.clone(),
                    }));
                }
                let r = r.try_arr()?;
                let empty = r.like(r.a.clone(), z.int(0), n);
                if !self.model.has_vec_sums() {
                    return Ok(Val::Arr(empty));
                }
                if let Some(sum) = self.model.vec_sum(&empty.elem_ty(), &empty.a, &empty.n) {
                    self.assume(st, g, sum.eq(&z.int(0)));
                }
                Ok(Val::Arr(empty))
            }
            "vec_pop" if matches!(x.args.first(), Some(Expr::InoutArg(_))) => {
                // L3-VP: `vec_pop::<ref T>(inout parts)` on a view list drops the last element in place
                let v = argv(0)?.try_arr()?.clone();
                if code {
                    let ob = v.n.ge_i(1);
                    self.prove_core(
                        &st,
                        g,
                        &ob,
                        pos(e),
                        "call_requires",
                        "vec_pop: len(v) >= 1",
                        None,
                    );
                }
                let popped = v.like(v.a.clone(), v.n.sub(&z.int(1)), n);
                // 4.4k-VS: S(a, n) == S(a, n - 1) + len(a[n - 1])
                let last = v.n.sub(&z.int(1));
                let (s_n, s_m, w) = (
                    self.view_sum(&v, &v.n)?,
                    self.view_sum(&v, &last)?,
                    self.view_elem_len(&v, &last)?,
                );
                self.assume(st, g, v.n.ge_i(1).implies(&s_n.eq(&s_m.add(&w))));
                let Expr::InoutArg(place) = &x.args[0] else {
                    unreachable!()
                };
                self.store_collection_place(&place.expr, st, Val::Arr(popped), g)?;
                return Ok(Val::Unit);
            }
            "vec_push" => {
                let v = argv(0)?.try_arr()?.clone();
                let xv = self.field_put(&v.elem_ty(), argv(1)?, &mut st.pc)?;
                if code {
                    let ob = v.n.lt_i(MAX_LEN);
                    self.prove_core(&st, g, &ob, pos(e), "call_requires", &what, None);
                }
                let pushed = v.like(v.a.store(&v.n, &xv), v.n.add_i(1), n);
                if let Expr::InoutArg(place) = &x.args[0] {
                    // Record views store whole logical elements. The byte-length measure applies only to text.
                    if !Model::is_buf(&v.elem_ty()) {
                        self.store_collection_place(&place.expr, st, Val::Arr(pushed), g)?;
                        return Ok(Val::Unit);
                    }
                    // R-6g9-10: `vec_push::<ref str>(inout parts, v)` on a view list writes the list in place
                    // (view lists carry no element sums: their elements are borrowed strings)
                    // 4.4k-VS: S(a', n + 1) == S(a, n) + len(x) for a' = a[n := x]
                    let (s_old, s_new) =
                        (self.view_sum(&v, &v.n)?, self.view_sum(&pushed, &pushed.n)?);
                    let w = self.view_elem_len(&pushed, &v.n)?;
                    let s_zero = self.view_sum(&v, &z.int(0))?;
                    self.assume(
                        st,
                        g,
                        z.and(&[s_zero.eq(&z.int(0)), w.ge_i(0), s_new.eq(&s_old.add(&w))]),
                    );
                    self.store_collection_place(&place.expr, st, Val::Arr(pushed), g)?;
                    return Ok(Val::Unit);
                }
                if !self.model.has_vec_sums() {
                    return Ok(Val::Arr(pushed));
                }
                let elem = v.elem_ty();
                if let (Some(old_sum), Some(sum)) = (
                    self.model.vec_sum(&elem, &v.a, &v.n),
                    self.model.vec_sum(&elem, &pushed.a, &pushed.n),
                ) {
                    self.observe(st, &xv, Some(&elem), false)?;
                    let size = self.model.size_fn(elem.name())?.apply1(&xv);
                    self.assume(st, g, old_sum.ge_i(0));
                    self.assume(st, g, sum.ge_i(0));
                    self.assume(st, g, sum.eq(&old_sum.add(&size)));
                }
                Ok(Val::Arr(pushed))
            }
            "vec_pop_front" => {
                let v = argv(0)?.try_arr()?.clone();
                let has = v.n.gt_i(0);
                let o = self.model.opt(rty.as_ref())?;
                let first = v.a.select(&z.int(0));
                let result = z.ite(&has, &o.some.apply1(&first), &o.none);
                let i = z.fresh_int_const("deque_index");
                let shifted = z.lambda(std::slice::from_ref(&i), &v.a.select(&i.add_i(1)));
                let rest = v.like(
                    z.ite(&has, &shifted, &v.a),
                    v.n.sub(&z.ite(&has, &z.int(1), &z.int(0))),
                    n,
                );
                let Expr::InoutArg(place) = &x.args[0] else {
                    return Err("missing inout place".into());
                };
                self.store_collection_place(&place.expr, st, Val::Arr(rest), g)?;
                Ok(Val::Dt(result, rty.clone().unwrap_or(Ty::Opt)))
            }
            "vec_from_deque" => {
                // SD-LANG-17 (R-6e-32b, gap 57): the deque's array is already indexed from the front.
                let v = argv(0)?.try_arr()?;
                Ok(Val::Arr(v.like(v.a.clone(), v.n.clone(), n)))
            }
            "vec_sort_by"
            | "vec_sort_by_key"
            | "vec_sort_unstable_by"
            | "vec_sort_unstable_by_key" => {
                let v = argv(0)?.try_arr()?;
                let Expr::InoutArg(place) = &x.args[0] else {
                    return Err("missing inout place".into());
                };
                let ty = self
                    .t(place.ty.as_deref())
                    .ok_or("missing collection place type")?;
                let fresh = self.try_fresh(n, &ty)?;
                let after = &fresh.try_arr()?.a;
                let int = z.int_sort();
                let p = z.func_decl(&format!("vec_sort!p{}", self.k), &[int.clone()], &int);
                let q = z.func_decl(&format!("vec_sort!q{}", self.k), &[int.clone()], &int);
                self.k += 1;
                let i = z.fresh_int_const("vec_sort_i");
                let j = z.fresh_int_const("vec_sort_j");
                let in_bounds = |index: &Ast| z.and(&[index.ge_i(0), index.lt(&v.n)]);
                let indices = std::slice::from_ref(&i);
                let pi = p.apply1(&i);
                let qi = q.apply1(&i);
                let before_i = v.a.select(&i);
                let after_i = after.select(&i);
                let forward = z.and(&[
                    in_bounds(&pi),
                    q.apply1(&pi).eq(&i),
                    after_i.raw_eq(&v.a.select(&pi)),
                ]);
                let backward = z.and(&[
                    in_bounds(&qi),
                    p.apply1(&qi).eq(&i),
                    before_i.raw_eq(&after.select(&qi)),
                ]);
                self.assume(
                    st,
                    g,
                    z.forall_multi(
                        indices,
                        &in_bounds(&i).implies(&forward),
                        std::slice::from_ref(&after_i),
                    ),
                );
                self.assume(
                    st,
                    g,
                    if invalid_trigger_term(&v.a) {
                        z.forall(indices, &in_bounds(&i).implies(&backward), &[])
                    } else {
                        z.forall_multi(indices, &in_bounds(&i).implies(&backward), &[before_i])
                    },
                );
                // GAPFIX-32: a capturing key closure (a partial call) depends on its captures: length and
                // permutation only, as for a comparator
                if n.ends_with("_by_key") && matches!(&x.args[1], Expr::Var(_)) {
                    let Expr::Var(key) = &x.args[1] else {
                        return Err("missing sort key name".into());
                    };
                    let f = self.program.funcs[&key.name];
                    let elem = if matches!(f.params[0].ty.as_str(), "str" | "array_u8") {
                        v.elem_ty()
                    } else {
                        Ty::from_name(&f.params[0].ty)
                    };
                    let value = self.field_val(&elem, after_i, &v.name)?;
                    let ki = self.sort_key_app(&key.name, &value)?;
                    let other = self.field_val(&elem, after.select(&j), &v.name)?;
                    let kj = self.sort_key_app(&key.name, &other)?;
                    let ordered = if n == "vec_sort_by_key" {
                        z.and(&[ki.le(&kj), ki.eq(&kj).implies(&pi.lt(&p.apply1(&j)))])
                    } else {
                        ki.le(&kj)
                    };
                    let bounds = z.and(&[in_bounds(&i), in_bounds(&j), i.lt(&j)]);
                    self.assume(
                        st,
                        g,
                        z.forall_multi(
                            &[i.clone(), j],
                            &bounds.implies(&ordered),
                            &[ki.clone(), kj],
                        ),
                    );

                    let mut env = Env::default();
                    env.set(&f.params[0].name, value);
                    let mut scratch = st.fork(None);
                    self.qstack.push(i.clone());
                    let semantics = (|| -> R<Ast> {
                        let mut facts = vec![in_range(&z, &ki)];
                        if let Some(template) = &f.x_auto {
                            facts.push(ki.eq(&self.ev_ast(
                                template,
                                &mut scratch,
                                &[],
                                false,
                                &env,
                            )?));
                        }
                        env.set("result", Val::Int(ki.clone()));
                        for ensures in &f.ensures {
                            facts.push(self.ev_ast(ensures, &mut scratch, &[], false, &env)?);
                        }
                        Ok(z.and(&facts))
                    })();
                    self.qstack.pop();
                    self.assume(
                        st,
                        g,
                        z.forall_multi(
                            indices,
                            &in_bounds(&i).implies(&semantics?),
                            std::slice::from_ref(&ki),
                        ),
                    );
                }
                let out = v.like(after.clone(), v.n.clone(), &v.name);
                if Model::is_buf(&v.elem_ty()) {
                    // A permutation preserves total byte length, but not the length of a prefix.
                    let total = self.view_sum(v, &v.n)?;
                    let sorted = self.view_sum(&out, &out.n)?;
                    self.assume(st, g, sorted.eq(&total));
                }
                self.store_collection_place(&place.expr, st, Val::Arr(out), g)?;
                self.post_refine(e, &[0], st, g)?;
                Ok(Val::Unit)
            }
            "vec_truncate" | "vec_reverse" => {
                let v = argv(0)?.try_arr()?;
                let out = if n == "vec_truncate" {
                    let count = argv(1)?.try_ast()?;
                    if code {
                        self.prove_core(
                            st,
                            g,
                            &count.ge_i(0),
                            pos(e),
                            "call_requires",
                            "precondition of vec_truncate: n >= 0",
                            None,
                        );
                    }
                    v.like(v.a.clone(), z.ite(&count.lt(&v.n), count, &v.n), &v.name)
                } else {
                    let i = z.fresh_int_const("reverse_index");
                    let element = v.a.select(&v.n.sub_i(1).sub(&i));
                    v.like(z.lambda(&[i], &element), v.n.clone(), &v.name)
                };
                let Expr::InoutArg(place) = &x.args[0] else {
                    return Err("missing inout place".into());
                };
                self.store_collection_place(&place.expr, st, Val::Arr(out), g)?;
                Ok(Val::Unit)
            }
            "vec_clear" => {
                let v = argv(0)?.try_arr()?;
                let Expr::InoutArg(place) = &x.args[0] else {
                    return Err("missing inout place".into());
                };
                let empty = v.like(v.a.clone(), z.int(0), &v.name);
                if let Some(sum) = self.model.vec_sum(&empty.elem_ty(), &empty.a, &empty.n) {
                    self.assume(st, g, sum.eq(&z.int(0)));
                }
                self.store_collection_place(&place.expr, st, Val::Arr(empty), g)?;
                Ok(Val::Unit)
            }
            "vec_remove" | "vec_insert" | "vec_pop_owned" => {
                let v = argv(0)?.try_arr()?.clone();
                let Expr::InoutArg(place) = &x.args[0] else {
                    return Err("missing inout place".into());
                };
                if n == "vec_pop_owned" {
                    let has = v.n.gt_i(0);
                    let last = v.n.sub(&z.int(1));
                    let opt = self.model.opt(rty.as_ref())?;
                    let result = z.ite(&has, &opt.some.apply1(&v.a.select(&last)), &opt.none);
                    let out = v.like(v.a.clone(), z.ite(&has, &last, &v.n), n);
                    self.store_collection_place(&place.expr, st, Val::Arr(out), g)?;
                    return Ok(Val::Dt(result, rty.unwrap_or(Ty::Opt)));
                }
                let i = argv(1)?.try_ast()?;
                let insert = n == "vec_insert";
                if code {
                    let ob = if insert {
                        z.and(&[i.ge_i(0), i.le(&v.n), v.n.lt_i(MAX_LEN)])
                    } else {
                        z.and(&[i.ge_i(0), i.lt(&v.n)])
                    };
                    self.prove_core(st, g, &ob, pos(e), "call_requires", &what, None);
                }
                let k = z.fresh_int_const("vec_edit_index");
                let prior = v.a.select(&k);
                let (len, value, result) = if insert {
                    let x = self.field_put(&v.elem_ty(), argv(2)?, &mut st.pc)?;
                    let shifted = v.a.select(&k.sub(&z.int(1)));
                    (
                        v.n.add_i(1),
                        z.ite(&k.lt(i), &prior, &z.ite(&k.eq(i), &x, &shifted)),
                        Val::Unit,
                    )
                } else {
                    let shifted = v.a.select(&k.add_i(1));
                    (
                        v.n.sub(&z.int(1)),
                        z.ite(&k.lt(i), &prior, &shifted),
                        self.field_val(&v.elem_ty(), v.a.select(i), n)?,
                    )
                };
                let a = z.lambda(std::slice::from_ref(&k), &value);
                let out = v.like(a, len, n);
                self.store_collection_place(&place.expr, st, Val::Arr(out), g)?;
                Ok(result)
            }
            "vec_drain" => {
                // SD-LANG-13 (qwen gap 32): removes `[a, b)`; requires `0 <= a <= b <= len(v)`; the prefix stays,
                // the tail moves down by `b - a`
                let v = argv(0)?.try_arr()?.clone();
                let lo = argv(1)?.try_ast()?.clone();
                let hi = argv(2)?.try_ast()?.clone();
                if code {
                    let ob = z.and(&[lo.ge_i(0), lo.le(&hi), hi.le(&v.n)]);
                    self.prove_core(
                        &st,
                        g,
                        &ob,
                        pos(e),
                        "call_requires",
                        "vec_drain: 0 <= a && a <= b && b <= len(v)",
                        None,
                    );
                }
                let Expr::InoutArg(place) = &x.args[0] else {
                    return Err("missing inout place".into());
                };
                let ty = self
                    .t(place.ty.as_deref())
                    .ok_or("missing collection place type")?;
                let fresh = self.try_fresh(n, &ty)?;
                let a = &fresh.try_arr()?.a;
                let gap = hi.sub(&lo);
                let len = v.n.sub(&gap);
                let k = z.int_const(&format!("vec_drain!q{}", self.k));
                self.k += 1;
                let prefix = z
                    .and(&[k.ge_i(0), k.lt(&lo)])
                    .implies(&a.select(&k).eq(&v.a.select(&k)));
                let suffix = z
                    .and(&[k.ge(&lo), k.lt(&len)])
                    .implies(&a.select(&k).eq(&v.a.select(&k.add(&gap))));
                self.assume(st, g, z.forall(&[k.clone()], &prefix, &[]));
                self.assume(st, g, z.forall(&[k], &suffix, &[]));
                let out = v.like(a.clone(), len, &v.name);
                self.store_collection_place(&place.expr, st, Val::Arr(out), g)?;
                Ok(Val::Unit)
            }
            "vec_reserve" => {
                let cnt = argv(1)?.try_ast()?;
                if code {
                    self.prove_core(
                        &st,
                        g,
                        &z.and(&[cnt.ge_i(0), cnt.le_i(MAX_LEN)]),
                        pos(e),
                        "call_requires",
                        &what,
                        None,
                    );
                }
                Ok(Val::Unit)
            }
            "vec_extend_from_slice" => {
                let v = argv(0)?.try_arr()?;
                let src = argv(1)?.try_arr()?;
                let len = v.n.add(&src.n);
                if code {
                    self.prove_core(
                        &st,
                        g,
                        &len.le_i(MAX_LEN),
                        pos(e),
                        "call_requires",
                        &what,
                        None,
                    );
                }
                let Expr::InoutArg(place) = &x.args[0] else {
                    return Err("missing inout place".into());
                };
                let ty = self
                    .t(place.ty.as_deref())
                    .ok_or("missing collection place type")?;
                let fresh = self.try_fresh(n, &ty)?;
                let a = &fresh.try_arr()?.a;
                let k = z.int_const(&format!("vec_extend!q{}", self.k));
                self.k += 1;
                let prefix = z
                    .and(&[k.ge_i(0), k.lt(&v.n)])
                    .implies(&a.select(&k).eq(&v.a.select(&k)));
                let suffix = z
                    .and(&[k.ge_i(0), k.lt(&src.n)])
                    .implies(&a.select(&v.n.add(&k)).eq(&src.a.select(&k)));
                self.assume(st, g, z.forall(&[k.clone()], &prefix, &[]));
                self.assume(st, g, z.forall(&[k], &suffix, &[]));
                let out = v.like(a.clone(), len, &v.name);
                self.store_collection_place(&place.expr, st, Val::Arr(out), g)?;
                Ok(Val::Unit)
            }
            "string_eq" => {
                let a = argv(0)?.try_arr()?;
                let b = argv(1)?.try_arr()?;
                // `!b`, not `!q`: a user quantifier variable named `string_eq` becomes `string_eq!qN`, and sharing
                // that constant would capture the user's binder (LG-CONTRACT-F audit)
                let k = z.int_const(&format!("string_eq!b{}", self.k));
                self.k += 1;
                let range = z.and(&[k.ge_i(0), k.lt(&a.n)]);
                let body = range.implies(&a.a.select(&k).eq(&b.a.select(&k)));
                let equal = z.forall(&[k], &body, &[]);
                if !code {
                    // LMAPEI-C2 (R-6-5): in a contract the call is its meaning (no fresh symbol, so it may sit under
                    // a quantifier or a negation)
                    return Ok(Val::Bool(z.and(&[a.n.eq(&b.n), equal])));
                }
                let result = self.try_fresh(n, &Ty::Bool)?;
                self.assume(st, g, result.try_ast()?.eq(&z.and(&[a.n.eq(&b.n), equal])));
                Ok(result)
            }
            "str_cmp" => {
                let a = argv(0)?.try_arr()?;
                let b = argv(1)?.try_arr()?;
                let k = z.int_const(&format!("str_cmp!b{}", self.k));
                let j = z.int_const(&format!("str_cmp!b{}", self.k + 1));
                self.k += 2;
                let prefix_equal = |len: &Ast| {
                    let in_prefix = z.and(&[j.ge_i(0), j.lt(len)]);
                    let same = a.a.select(&j).eq(&b.a.select(&j));
                    z.forall(std::slice::from_ref(&j), &in_prefix.implies(&same), &[])
                };
                let same_prefix = prefix_equal(&a.n);
                let eq = z.and(&[a.n.eq(&b.n), same_prefix.clone()]);
                let first_difference = z.and(&[
                    k.ge_i(0),
                    k.lt(&a.n),
                    k.lt(&b.n),
                    a.a.select(&k).lt(&b.a.select(&k)),
                    prefix_equal(&k),
                ]);
                let lt = z.or(&[
                    z.exists(std::slice::from_ref(&k), &first_difference, &[]),
                    z.and(&[a.n.lt(&b.n), same_prefix]),
                ]);
                let term = z.ite(&eq, &z.int(0), &z.ite(&lt, &z.int(-1), &z.int(1)));
                if !code {
                    return Ok(Val::Int(term));
                }
                let result = self.try_fresh(n, &Ty::I64)?;
                self.assume(st, g, result.try_ast()?.eq(&term));
                Ok(result)
            }
            "vec_get" | "string_byte" => {
                let v = argv(0)?.try_arr()?.clone();
                let i = argv(1)?.try_ast()?.clone();
                if code {
                    let ob = z.and(&[i.ge_i(0), i.lt(&v.n)]);
                    self.prove_core(&st, g, &ob, pos(e), "call_requires", &what, None);
                }
                let r = v.a.select(&i);
                // LG7-5 (R-6e-22b): a row of `Vec<Vec<T>>` is rebuilt as a length-carrying buffer like a String element
                if v.elem_ty() == Ty::User("string".into()) || Model::is_buf(&v.elem_ty()) {
                    let ty = v.elem_ty();
                    let text = self.field_val(&ty, r, n)?;
                    if code {
                        if let Some(wf) = self.wf_of_val(&ty, &text)? {
                            self.assume(st, g, wf);
                        }
                    }
                    return Ok(text);
                }
                match v.elem {
                    Elem::Bool => Ok(Val::Bool(r)),
                    Elem::Abs => {
                        let ty = v.elem_ty();
                        if !self.observe_vec_element(st, g, &v, &i)?
                            && code
                            && self.model.nominal_kind(&ty) == Some(NomKind::Struct)
                        {
                            if let Some(wf) = self.try_wf(&ty, &r)? {
                                self.assume(st, g, wf);
                            }
                        }
                        Ok(Val::abs_elem(r, ty))
                    }
                    Elem::I64 | Elem::U8 | Elem::U16 => {
                        // as an array read: an integer element is read as i64
                        if code {
                            let w = in_range(&z, &r);
                            self.assume(st, g, w);
                        }
                        Ok(Val::Int(r))
                    }
                }
            }
            "map_get" | "map_lookup" => {
                let m = argv(0)?.try_map()?.clone();
                let k = self.map_key(&m.kty, argv(1)?)?;
                if matches!(m.vty.name.as_str(), "usize" | "u32") {
                    // An absent key has no value. Preserve the path and any enclosing quantifiers.
                    let width = if m.vty.name == "u32" {
                        &intwidth::U32
                    } else {
                        &intwidth::USIZE
                    };
                    let range = in_int_range(&z, &m.a.select(&k), width);
                    let fact = m.d.select(&k).implies(&range);
                    if self.qstack.is_empty() {
                        self.assume(st, g, fact);
                    } else {
                        let guarded = z.and(g).implies(&fact);
                        st.pc.push(z.forall(&self.qstack, &guarded, &[]));
                    }
                }
                self.map_lookup(&m, &k, rty.as_ref())
            }
            "map_contains" => {
                // LGSET1-F1: the key's presence bit, the same bit that makes map_get / map_lookup Some
                let m = argv(0)?.try_map()?.clone();
                let k = self.map_key(&m.kty, argv(1)?)?;
                Ok(Val::Bool(m.d.select(&k)))
            }
            "map_insert" => {
                let m = argv(0)?.try_map()?.clone();
                let k = self.map_key(&m.kty, argv(1)?)?;
                let xv = self.field_put(&Ty::from_gtype(&m.vty), argv(2)?, &mut st.pc)?;
                let has = m.d.select(&k);
                if code {
                    let ob = z.or(&[has.clone(), m.n.lt_i(MAX_LEN)]);
                    self.prove_core(&st, g, &ob, pos(e), "call_requires", &what, None);
                }
                let nn = m.n.add(&z.ite(&has, &z.int(0), &z.int(1)));
                Ok(Val::Map(MapV {
                    d: m.d.store(&k, &z.bool_val(true)),
                    a: m.a.store(&k, &xv),
                    n: nn,
                    name: n.to_string(),
                    kty: m.kty.clone(),
                    vty: m.vty.clone(),
                }))
            }
            "set_insert" | "set_contains" => {
                let mut m = argv(0)?.try_map()?.clone();
                let k = self.map_key(&m.kty, argv(1)?)?;
                let has = m.d.select(&k);
                if n == "set_contains" {
                    return Ok(Val::Bool(has));
                }
                if code {
                    let ob = z.or(&[has.clone(), m.n.lt_i(MAX_LEN)]);
                    self.prove_core(&st, g, &ob, pos(e), "call_requires", &what, None);
                }
                m.d = m.d.store(&k, &z.bool_val(true));
                m.n = m.n.add(&z.ite(&has, &z.int(0), &z.int(1)));
                let Expr::InoutArg(place) = &x.args[0] else {
                    return Err("missing inout place".into());
                };
                self.store_collection_place(&place.expr, st, Val::Map(m), g)?;
                Ok(Val::Bool(has.not()))
            }
            "set_remove" | "map_remove" | "map_take" => {
                let mut m = argv(0)?.try_map()?.clone();
                let k = self.map_key(&m.kty, argv(1)?)?;
                let has = m.d.select(&k);
                self.assume(st, g, has.implies(&m.n.gt_i(0)));
                let result = if n == "map_take" {
                    self.map_lookup(&m, &k, rty.as_ref())?
                } else {
                    Val::Bool(has.clone())
                };
                m.d = m.d.store(&k, &z.bool_val(false));
                m.n = m.n.sub(&z.ite(&has, &z.int(1), &z.int(0)));
                // A last removal also rules out every other key.
                self.assume(st, g, self.wf_map(&m)?);
                let Expr::InoutArg(place) = &x.args[0] else {
                    return Err("missing inout place".into());
                };
                self.store_collection_place(&place.expr, st, Val::Map(m), g)?;
                Ok(result)
            }
            "map_updated" => {
                let aft = argv(0)?.try_map()?.clone();
                let bef = argv(1)?.try_map()?.clone();
                let k = self.map_key(&aft.kty, argv(2)?)?;
                let xv = self.field_put(&Ty::from_gtype(&aft.vty), argv(3)?, &mut st.pc)?;
                let jsort = self.model.map_key_sort(&aft.kty)?;
                let j = z.constant("map!j", &jsort);
                let c1 = aft.d.eq(&bef.d.store(&k, &z.bool_val(true)));
                let c2 = aft
                    .n
                    .eq(&bef.n.add(&z.ite(&bef.d.select(&k), &z.int(0), &z.int(1))));
                let body = aft
                    .d
                    .select(&j)
                    .implies(&aft.a.select(&j).eq(&bef.a.store(&k, &xv).select(&j)));
                let c3 = z.forall(std::slice::from_ref(&j), &body, &[]);
                Ok(Val::Bool(z.and(&[c1, c2, c3])))
            }
            "string_lowercase" | "string_nfc" | "string_from_utf8_lossy" => {
                let text = argv(0)?.try_arr()?;
                let result = self.try_fresh(n, &Ty::User("string".into()))?;
                let bytes = result.try_arr()?;
                // Both targets check the representation limit on the expanded output.
                self.assume(
                    st,
                    g,
                    z.and(&[
                        bytes.n.ge_i(0),
                        bytes.n.le_i(MAX_LEN),
                        bytes.n.eq(&z.int(0)).eq(&text.n.eq(&z.int(0))),
                    ]),
                );
                self.assume_str_utf8(st, g, &Ty::Str, &result);
                Ok(result)
            }
            "string_replace" => {
                let text = argv(0)?.try_arr()?;
                let width = if crate::infer::expr_ty(&x.args[1]).map(String::as_str) == Some("char")
                {
                    let c = argv(1)?.try_ast()?;
                    z.ite(
                        &c.lt_i(128),
                        &z.int(1),
                        &z.ite(
                            &c.lt_i(2048),
                            &z.int(2),
                            &z.ite(&c.lt_i(65536), &z.int(3), &z.int(4)),
                        ),
                    )
                } else {
                    argv(1)?.try_arr()?.n.clone()
                };
                let to = argv(2)?.try_arr()?;
                // A nonempty pattern consumes its own width per match. An empty pattern matches
                // on scalar boundaries, of which there are at most byte length plus one.
                let count = self.fresh_int("replace_count");
                let limit = z.ite(&width.eq(&z.int(0)), &text.n.add_i(1), &text.n.div(&width));
                self.assume(st, g, z.and(&[count.ge_i(0), count.le(&limit)]));
                let total = text.n.add(&count.mul(&to.n.sub(&width)));
                if code {
                    self.prove_core(
                        st,
                        g,
                        &total.le_i(MAX_LEN),
                        pos(e),
                        "call_requires",
                        &what,
                        None,
                    );
                }
                let result = self.try_fresh(n, &Ty::User("string".into()))?;
                let bytes = result.try_arr()?;
                self.assume(st, g, z.and(&[bytes.n.ge_i(0), bytes.n.eq(&total)]));
                self.assume_str_utf8(st, g, &Ty::Str, &result);
                Ok(result)
            }
            "string_contains_text" => {
                let text = argv(0)?.try_arr()?;
                let pat = argv(1)?.try_arr()?;
                let at = z.int_const("contains!at");
                let k = z.int_const("contains!byte");
                let same = text.a.select(&at.add(&k)).eq(&pat.a.select(&k));
                let matched = z.forall(
                    std::slice::from_ref(&k),
                    &z.and(&[k.ge_i(0), k.lt(&pat.n)]).implies(&same),
                    &[],
                );
                let found = z.and(&[at.ge_i(0), at.add(&pat.n).le(&text.n), matched]);
                Ok(Val::Bool(z.exists(&[at], &found, &[])))
            }
            "string_contains_char" => {
                let text = argv(0)?.try_arr()?;
                let c = argv(1)?.try_ast()?;
                let at = z.int_const("contains!at");
                let decoded = z.func_decl(
                    "str_char_at!",
                    &[text.a.sort(), z.int_sort()],
                    &z.int_sort(),
                );
                let lead = text.a.select(&at);
                let scalar = z.ite(
                    &lead.lt_i(128),
                    &lead,
                    &decoded.apply(&[text.a.clone(), at.clone()]),
                );
                Ok(Val::Bool(z.exists(
                    std::slice::from_ref(&at),
                    &z.and(&[
                        at.ge_i(0),
                        at.lt(&text.n),
                        self.str_boundary(text, &at),
                        scalar.eq(c),
                    ]),
                    &[],
                )))
            }
            "string_trim_char" | "string_trim" => {
                let text = argv(0)?.try_arr()?;
                let lo = self.fresh_int("trim_start");
                let hi = self.fresh_int("trim_end");
                self.assume(
                    st,
                    g,
                    z.and(&[
                        lo.ge_i(0),
                        lo.le(&hi),
                        hi.le(&text.n),
                        self.str_boundary(text, &lo),
                        self.str_boundary(text, &hi),
                    ]),
                );
                let i = z.int_const("trim!i");
                let data = z.lambda(std::slice::from_ref(&i), &text.a.select(&lo.add(&i)));
                let value = Val::Arr(text.like(data, hi.sub(&lo), n));
                self.assume_str_utf8(st, g, &Ty::Str, &value);
                Ok(value)
            }
            "string_into_boxed_str" | "boxed_str_into_string" => Ok(argv(0)?.clone()),
            "string_from" | "str_into_string" => {
                // R-6e-23b: str_into_string has the string_from facts without the copy
                let t = argv(0)?.try_arr()?;
                if code {
                    let ob = t.n.le_i(MAX_LEN);
                    self.prove_core(&st, g, &ob, pos(e), "call_requires", &what, None);
                }
                let res_v = self.try_fresh(n, &Ty::User("string".to_string()))?;
                let res = res_v.try_arr()?.clone();
                self.assume(st, g, res.n.eq(&t.n));
                let k = z.int_const("str!k");
                let range = z.and(&[k.ge_i(0), k.lt(&t.n)]);
                let bytes_equal = res.a.select(&k).eq(&t.a.select(&k));
                self.assume(
                    st,
                    g,
                    z.forall(std::slice::from_ref(&k), &range.implies(&bytes_equal), &[]),
                );
                // LMAPCF-G2 / LG16-F3: the copy is the same text term, so a map / set key made from it is the source's
                // key (`strkey(n, a)`): an ordered walk can insert one copy and push the other
                if res.a.sort().sexpr() == t.a.sort().sexpr() {
                    self.assume(st, g, res.a.eq(&t.a));
                }
                Ok(Val::Arr(res))
            }
            "string_push_str" => {
                let sv = argv(0)?.try_arr()?.clone();
                let t = argv(1)?.try_arr()?.clone();
                if code {
                    let ob = sv.n.add(&t.n).le_i(MAX_LEN);
                    self.prove_core(&st, g, &ob, pos(e), "call_requires", &what, None);
                }
                let res_v = self.try_fresh(n, &Ty::User("string".to_string()))?;
                let res = res_v.try_arr()?.clone();
                let len_fact = res.n.eq(&sv.n.add(&t.n));
                self.assume(st, g, len_fact);
                self.append_counts(st, g, &sv, &t, &res);
                // A finite write keeps both prefix and appended bytes exact
                // without requiring a quantified model for each optional copy.
                if self.joining {
                    if let Some(count) =
                        t.n.numeral_string()
                            .and_then(|n| n.parse::<u32>().ok())
                            .filter(|n| *n <= 8)
                    {
                        let mut data = sv.a.clone();
                        for j in 0..count {
                            data = data.store(&sv.n.add_i(j.into()), &t.a.select(&z.int(j.into())));
                        }
                        self.assume(st, g, res.a.eq(&data));
                        return Ok(Val::Arr(res));
                    }
                }
                let k = z.int_const("str!k");
                let rng1 = z.and(&[k.ge_i(0), k.lt(&sv.n)]);
                let body1 = res.a.select(&k).eq(&sv.a.select(&k));
                let f1 = z.forall(std::slice::from_ref(&k), &rng1.implies(&body1), &[]);
                self.assume(st, g, f1);
                self.copy_facts.insert(st.pc.last().unwrap().id());
                // For a lambda-backed slice, index the copy by destination.
                // A read of res[k] can instantiate it even with a symbolic
                // prefix. Substituting k = sv.n + j gives the same byte law.
                let (rng2, body2) = if t.a.is_quantifier() {
                    (
                        z.and(&[k.ge(&sv.n), k.lt(&res.n)]),
                        res.a.select(&k).eq(&t.a.select(&k.sub(&sv.n))),
                    )
                } else {
                    (
                        z.and(&[k.ge_i(0), k.lt(&t.n)]),
                        res.a.select(&sv.n.add(&k)).eq(&t.a.select(&k)),
                    )
                };
                let f2 = z.forall(std::slice::from_ref(&k), &rng2.implies(&body2), &[]);
                self.assume(st, g, f2);
                self.copy_facts.insert(st.pc.last().unwrap().id());
                Ok(Val::Arr(res))
            }
            "str_char_span" => {
                let text = argv(0)?.try_arr()?;
                let start = argv(1)?.try_ast()?;
                let end = argv(2)?.try_ast()?;
                if code {
                    self.prove_core(
                        st,
                        g,
                        &z.and(&[start.ge_i(0), start.le(end)]),
                        pos(e),
                        "call_requires",
                        &what,
                        None,
                    );
                }
                let ty = rty.ok_or("missing span type")?;
                let lo = z.fresh_int_const("span_start");
                let hi = z.fresh_int_const("span_end");
                self.assume(
                    st,
                    g,
                    z.and(&[
                        lo.ge_i(0),
                        lo.le(&hi),
                        hi.le(&text.n),
                        self.str_boundary(text, &lo),
                        self.str_boundary(text, &hi),
                        start.eq(end).implies(&lo.eq(&hi)),
                    ]),
                );
                Ok(Val::Dt(
                    self.model.struct_info(&ty)?.ctor.apply(&[lo, hi]),
                    ty,
                ))
            }
            "str_rfind_byte" => {
                let text = argv(0)?.try_arr()?;
                let byte = argv(1)?.try_ast()?;
                let lo = argv(2)?.try_ast()?;
                let hi = argv(3)?.try_ast()?;
                if code {
                    let ok = z.and(&[
                        lo.ge_i(0),
                        lo.le(hi),
                        hi.le(&text.n),
                        byte.ge_i(0),
                        byte.le_i(255),
                    ]);
                    self.prove_core(st, g, &ok, pos(e), "call_requires", &what, None);
                }
                let at = self.fresh(n, &Ty::I64);
                let i = at.ast();
                self.assume(
                    st,
                    g,
                    z.and(&[
                        lo.le(i),
                        i.le(hi),
                        i.lt(hi).implies(&text.a.select(i).eq(byte)),
                    ]),
                );
                Ok(at)
            }
            "str_parse_i64" => {
                // P17 (R-6e-28): `t.parse::<i64>().ok()`; exact for up to 19 digits, range only beyond
                let t = argv(0)?.try_arr()?.clone();
                let o = self.model.opt(rty.as_ref())?;
                let b0 = t.a.select(&z.int(0));
                let signed = z.and(&[t.n.ge_i(1), z.or(&[b0.eq(&z.int(43)), b0.eq(&z.int(45))])]);
                let neg = z.and(&[t.n.ge_i(1), b0.eq(&z.int(45))]);
                let st0 = z.ite(&signed, &z.int(1), &z.int(0));
                let m = t.n.sub(&st0);
                let k = z.int_const(&format!("parse!k{}", self.k));
                self.k += 1;
                let tk = t.a.select(&k);
                let digit = z
                    .and(&[k.ge(&st0), k.lt(&t.n)])
                    .implies(&z.and(&[tk.ge_i(48), tk.le_i(57)]));
                let syn = z.and(&[m.ge_i(1), z.forall(std::slice::from_ref(&k), &digit, &[])]);
                let mut p = z.int(0);
                let mut mag = z.int(0);
                for j in 1..=19i64 {
                    let d = t.a.select(&st0.add_i(j - 1)).sub_i(48);
                    p = p.mul(&z.int(10)).add(&d);
                    mag = z.ite(&m.eq(&z.int(j)), &p, &mag);
                }
                let fits = z.ite(&neg, &mag.sub_i(1).le_i(i64::MAX), &mag.le_i(i64::MAX));
                let exact = z.ite(
                    &z.and(&[syn.clone(), fits]),
                    &o.some.apply1(&z.ite(&neg, &mag.neg(), &mag)),
                    &o.none,
                );
                let v = z.fresh_int_const("parse_value");
                let hit = z.fresh_int_const("parse_hit");
                let long = z.ite(
                    &z.and(&[syn, hit.eq(&z.int(1))]),
                    &o.some.apply1(&v),
                    &o.none,
                );
                self.assume(st, g, z.and(&[v.ge_i(i64::MIN), v.le_i(i64::MAX)]));
                let result = z.ite(&m.le_i(19), &exact, &long);
                Ok(Val::Dt(result, rty.clone().unwrap_or(Ty::Opt)))
            }
            "str_parse_f64" => {
                // P18a-2 (RUST_PARITY §16.5): `t.parse::<f64>().ok()`. The grammar is modelled only where it decides:
                // empty, a lone sign, a non-ASCII byte give None; optional sign + decimal digits give Some. The
                // value is opaque (a long digit string is inf, rounding is not modelled).
                let t = argv(0)?.try_arr()?.clone();
                let o = self.model.opt(rty.as_ref())?;
                let b0 = t.a.select(&z.int(0));
                let sign = z.or(&[b0.eq(&z.int(43)), b0.eq(&z.int(45))]);
                let st0 = z.ite(&z.and(&[t.n.ge_i(1), sign.clone()]), &z.int(1), &z.int(0));
                let k = z.int_const(&format!("parsef!k{}", self.k));
                let v = z.constant(&format!("parsef!v{}", self.k), &z.fp_sort());
                let r = self.try_fresh(n, rty.as_ref().unwrap_or(&Ty::Opt))?;
                let r = r.try_ast()?.clone();
                self.k += 1;
                let tk = t.a.select(&k);
                let digit = z
                    .and(&[k.ge(&st0), k.lt(&t.n)])
                    .implies(&z.and(&[tk.ge_i(48), tk.le_i(57)]));
                let plain = z.and(&[
                    t.n.sub(&st0).ge_i(1),
                    z.forall(std::slice::from_ref(&k), &digit, &[]),
                ]);
                let wide = z.exists(
                    std::slice::from_ref(&k),
                    &z.and(&[k.ge_i(0), k.lt(&t.n), tk.ge_i(128)]),
                    &[],
                );
                let bad = z.or(&[t.n.eq(&z.int(0)), z.and(&[t.n.eq(&z.int(1)), sign]), wide]);
                self.assume(st, g, bad.implies(&r.eq(&o.none)));
                self.assume(st, g, plain.implies(&r.eq(&o.some.apply1(&v))));
                Ok(Val::Dt(r, rty.clone().unwrap_or(Ty::Opt)))
            }
            "string_push_f64" => {
                // P18a-2 (RUST_PARITY §16.5): append Rust Display of x; the prefix is kept, 1..=400 bytes are added,
                // NaN and inf add 3 bytes and -inf 4; the bytes themselves are unmodelled
                let sv = argv(0)?.try_arr()?.clone();
                let x = argv(1)?.try_ast()?.clone();
                if code {
                    let room = sv.n.add_i(400).le_i(MAX_LEN);
                    self.prove_core(&st, g, &room, pos(e), "call_requires", &what, None);
                }
                let res_v = self.try_fresh(n, &Ty::User("string".to_string()))?;
                let res = res_v.try_arr()?.clone();
                let add = res.n.sub(&sv.n);
                self.assume(st, g, z.and(&[add.ge_i(1), add.le_i(400)]));
                let neg_inf = z.and(&[x.fp_is_infinite(), x.fp_lt(&z.fp_val(0.0))]);
                self.assume(st, g, x.fp_is_nan().implies(&add.eq(&z.int(3))));
                self.assume(
                    st,
                    g,
                    z.and(&[x.fp_is_infinite(), neg_inf.not()])
                        .implies(&add.eq(&z.int(3))),
                );
                self.assume(st, g, neg_inf.implies(&add.eq(&z.int(4))));
                let k = z.int_const("str!k");
                let rng = z.and(&[k.ge_i(0), k.lt(&sv.n)]);
                let keep = res.a.select(&k).eq(&sv.a.select(&k));
                self.assume(
                    st,
                    g,
                    z.forall(std::slice::from_ref(&k), &rng.implies(&keep), &[]),
                );
                Ok(Val::Arr(res))
            }
            "string_push_int" | "string_push_int_pad" | "string_push_uint" => {
                // P17 (R-6e-28): append the decimal text of x; length and byte classes, digit values unmodelled
                let pad = n == "string_push_int_pad";
                let sv = argv(0)?.try_arr()?.clone();
                let x = argv(1)?.try_ast()?.clone();
                if code {
                    if pad {
                        self.prove_core(&st, g, &x.ge_i(0), pos(e), "call_requires", &what, None);
                    }
                    let room = sv.n.add_i(20).le_i(MAX_LEN);
                    self.prove_core(&st, g, &room, pos(e), "call_requires", &what, None);
                }
                let mag = z.ite(&x.lt_i(0), &x.neg(), &x);
                // GAPFIX-18: a usize (string_push_uint) reaches 20 digits from 10^19
                let mut digits = z.ite(
                    &mag.lt(&z.int_str("10000000000000000000")),
                    &z.int(19),
                    &z.int(20),
                );
                let mut bound: i64 = 1_000_000_000_000_000_000;
                for d in (1..=18i64).rev() {
                    digits = z.ite(&mag.lt(&z.int(bound)), &z.int(d), &digits);
                    bound /= 10;
                }
                let mut ext = z.ite(&x.lt_i(0), &digits.add_i(1), &digits);
                if pad {
                    let w = argv(2)?.try_ast()?.clone();
                    ext = z.ite(&w.gt(&digits), &w, &digits);
                }
                let res_v = self.try_fresh(n, &Ty::User("string".to_string()))?;
                let res = res_v.try_arr()?.clone();
                self.assume(st, g, res.n.eq(&sv.n.add(&ext)));
                let k = z.int_const("str!k");
                let rng = z.and(&[k.ge_i(0), k.lt(&sv.n)]);
                let keep = res.a.select(&k).eq(&sv.a.select(&k));
                self.assume(
                    st,
                    g,
                    z.forall(std::slice::from_ref(&k), &rng.implies(&keep), &[]),
                );
                let rk = res.a.select(&sv.n.add(&k));
                let minus = z.and(&[k.eq(&z.int(0)), x.lt_i(0)]);
                let class = z.ite(
                    &minus,
                    &rk.eq(&z.int(45)),
                    &z.and(&[rk.ge_i(48), rk.le_i(57)]),
                );
                let rng2 = z.and(&[k.ge_i(0), k.lt(&ext)]);
                self.assume(
                    st,
                    g,
                    z.forall(std::slice::from_ref(&k), &rng2.implies(&class), &[]),
                );
                Ok(Val::Arr(res))
            }
            "string_with_capacity" => {
                // 4.4k-SR (R-6g9-14): an empty String with room reserved; capacity is not modelled
                let nv = argv(0)?.try_ast()?.clone();
                if code {
                    let ob = z.and(&[nv.ge_i(0), nv.le_i(MAX_LEN)]);
                    self.prove_core(&st, g, &ob, pos(e), "call_requires", &what, None);
                }
                let res_v = self.try_fresh(n, &Ty::User("string".to_string()))?;
                let res = res_v.try_arr()?.clone();
                self.assume(st, g, res.n.eq(&z.int(0)));
                Ok(Val::Arr(res))
            }
            "string_reserve" => {
                // 4.4k-SR (R-6g9-14): reserving room keeps the bytes
                let sv = argv(0)?.try_arr()?.clone();
                let nv = argv(1)?.try_ast()?.clone();
                if code {
                    let ob = z.and(&[nv.ge_i(0), nv.le_i(MAX_LEN)]);
                    self.prove_core(&st, g, &ob, pos(e), "call_requires", &what, None);
                }
                Ok(Val::Arr(sv.like(sv.a.clone(), sv.n.clone(), n)))
            }
            "string_truncate" => {
                // SD-LANG-16 (R-6g8-2d, gap 59): the prefix of s up to a char boundary m
                let sv = argv(0)?.try_arr()?.clone();
                let m = argv(1)?.try_ast()?.clone();
                if code {
                    let range = z.and(&[m.ge_i(0), m.le(&sv.n)]);
                    self.prove_core(&st, g, &range, pos(e), "call_requires", &what, None);
                    let at = self.str_boundary(&sv, &m);
                    self.prove_core(&st, g, &at, pos(e), "call_requires", &what, None);
                }
                Ok(Val::Arr(sv.like(sv.a.clone(), m, n)))
            }
            "string_push_char" | "string_prepend_char" => {
                // LB9 (R-6g8-2): append the UTF-8 encoding of one Unicode scalar value
                let sv = argv(0)?.try_arr()?.clone();
                let c = argv(1)?.try_ast()?.clone();
                if code {
                    let (scalar, rule) =
                        if crate::infer::expr_ty(&x.args[1]).is_some_and(|ty| ty == "u8") {
                            (c.lt_i(128), "a u8 pushed as a char must be ASCII (< 128)")
                        } else {
                            (
                                z.and(&[
                                    c.ge_i(0),
                                    c.le_i(0x10FFFF),
                                    z.or(&[c.lt_i(0xD800), c.gt_i(0xDFFF)]),
                                ]),
                                what.as_str(),
                            )
                        };
                    self.prove_core(&st, g, &scalar, pos(e), "call_requires", rule, None);
                    let room = sv.n.add_i(4).le_i(MAX_LEN);
                    self.prove_core(&st, g, &room, pos(e), "call_requires", &what, None);
                }
                let res_v = self.try_fresh(n, &Ty::User("string".to_string()))?;
                let res = res_v.try_arr()?.clone();
                let w = z.ite(
                    &c.lt_i(0x80),
                    &z.int(1),
                    &z.ite(
                        &c.lt_i(0x800),
                        &z.int(2),
                        &z.ite(&c.lt_i(0x10000), &z.int(3), &z.int(4)),
                    ),
                );
                self.assume(st, g, res.n.eq(&sv.n.add(&w)));
                let k = z.int_const("str!k");
                let rng = z.and(&[k.ge_i(0), k.lt(&sv.n)]);
                // 4.4k-SR (R-6g9-14): string_prepend_char puts the encoding at 0 and shifts s by w
                let front = n == "string_prepend_char";
                let (kept, base) = if front {
                    (res.a.select(&w.add(&k)), z.int(0))
                } else {
                    (res.a.select(&k), sv.n.clone())
                };
                let keep = kept.eq(&sv.a.select(&k));
                self.assume(
                    st,
                    g,
                    z.forall(std::slice::from_ref(&k), &rng.implies(&keep), &[]),
                );
                let b: Vec<Ast> = (0..4).map(|i| res.a.select(&base.add_i(i))).collect();
                let dv = |d: i64| c.div(&z.int(d));
                let lead = |base: i64, d: i64| z.int(base).add(&dv(d));
                let cont = |d: i64| z.int(128).add(&dv(d).modulo(&z.int(64)));
                let low = z.int(128).add(&c.modulo(&z.int(64)));
                self.assume(st, g, w.eq(&z.int(1)).implies(&b[0].eq(&c)));
                self.assume(
                    st,
                    g,
                    w.eq(&z.int(2))
                        .implies(&z.and(&[b[0].eq(&lead(192, 64)), b[1].eq(&low)])),
                );
                self.assume(
                    st,
                    g,
                    w.eq(&z.int(3)).implies(&z.and(&[
                        b[0].eq(&lead(224, 4096)),
                        b[1].eq(&cont(64)),
                        b[2].eq(&low),
                    ])),
                );
                self.assume(
                    st,
                    g,
                    w.eq(&z.int(4)).implies(&z.and(&[
                        b[0].eq(&lead(240, 262144)),
                        b[1].eq(&cont(4096)),
                        b[2].eq(&cont(64)),
                        b[3].eq(&low),
                    ])),
                );
                Ok(Val::Arr(res))
            }
            "string_to_str" | "string_into_str" => {
                let a = argv(0)?.try_arr()?;
                let value = Val::Arr(Arr::new(a.a.clone(), a.n.clone(), n.to_string(), Elem::U8));
                // LG27: Record UTF-8 validity for the converted str.
                self.assume_str_utf8(st, g, &Ty::Str, &value);
                Ok(value)
            }
            other => Err(format!("catalog: {}", other)),
        }
    }

    /// 4.4k-VS (R-6g9-13): `S(a, k)` of a view list (an uninterpreted sum, one per array sort)
    fn view_sum(&mut self, v: &Arr, k: &Ast) -> R<Ast> {
        self.view_sum_of(&v.a, k)
    }

    /// `S(list, k)`: an `Int -> Int` function per closed list term (LG7-SR), also inside a quantifier when the list
    /// term mentions no bound variable (LG11-QS: the same function as outside, so the push facts reach it and z3
    /// finds a counterexample); a list term that mentions a bound variable keeps the array-keyed `S(a, k)`
    fn view_sum_of(&mut self, list: &Ast, k: &Ast) -> R<Ast> {
        if !self.qstack.iter().any(|c| list.occurs(c)) {
            let id = list.id();
            if !self.view_term_sums.contains_key(&id) {
                let name = format!("vsum!{}", self.view_term_sums.len());
                let d = self
                    .z
                    .func_decl(&name, &[self.z.int_sort()], &self.z.int_sort());
                self.view_term_sums.insert(id, (list.clone(), d));
            }
            return Ok(self.view_term_sums[&id].1.apply(&[k.clone()]));
        }
        let sort = list.sort();
        let key = sort.name();
        if !self.view_sums.contains_key(&key) {
            let name = format!("vviews!{}", self.view_sums.len());
            let d = self
                .z
                .func_decl(&name, &[sort, self.z.int_sort()], &self.z.int_sort());
            self.view_sums.insert(key.clone(), d);
        }
        Ok(self.view_sums[&key].apply(&[list.clone(), k.clone()]))
    }

    /// the length of the view `a[j]` of a view list
    fn view_elem_len(&self, v: &Arr, j: &Ast) -> R<Ast> {
        let text = self.field_val(&v.elem_ty(), v.a.select(j), "vec_views_len")?;
        Ok(text.try_arr()?.n.clone())
    }

    /// 4.4k-VS (R-6g9-13): `vec_views_len(parts, k)` with the definition instances around `k` (all sound: a sum of
    /// non-negative lengths): S(a, 0) == 0, 0 <= S(a, k) <= S(a, n) for 0 <= k <= n, and the steps
    /// S(a, k + 1) == S(a, k) + len(a[k]) (k < n) and S(a, k) == S(a, k - 1) + len(a[k - 1]) (1 <= k <= n)
    fn view_sum_at(&mut self, v: &Arr, k: &Ast, st: &mut State, g: &[Ast]) -> R<Ast> {
        let z = self.z.clone();
        let zero = z.int(0);
        let one = z.int(1);
        let (s0, sk, sn) = (
            self.view_sum(v, &zero)?,
            self.view_sum(v, k)?,
            self.view_sum(v, &v.n)?,
        );
        let (k1, km) = (k.add(&one), k.sub(&one));
        let (sk1, skm) = (self.view_sum(v, &k1)?, self.view_sum(v, &km)?);
        // LG11-QS: inside a quantifier, a closed list of constant length (0..=64) gets the ground steps and its view
        // lengths as an `ite` over the ground lengths, so no `a[k]` select (`subview` lambdas) sits under the forall;
        // z3 answered `unknown` (incomplete array theory) or ran past the timeout on false claims
        let closed = !self.qstack.is_empty() && !self.qstack.iter().any(|c| v.a.occurs(c));
        let const_n = if closed {
            v.n.simplify()
                .numeral_string()
                .and_then(|t| t.parse::<i64>().ok())
                .filter(|cn| (0..=Self::JOIN_GROUND_MAX).contains(cn))
        } else {
            None
        };
        let (wk, wkm) = if let Some(cn) = const_n {
            let mut ws = Vec::new();
            for j in 0..cn {
                let (kj, kj1) = (z.int(j), z.int(j + 1));
                let (sj, sj1, wj) = (
                    self.view_sum(v, &kj)?,
                    self.view_sum(v, &kj1)?,
                    self.view_elem_len(v, &kj)?,
                );
                self.assume(st, g, z.and(&[wj.ge_i(0), sj1.eq(&sj.add(&wj))]));
                ws.push(wj);
            }
            let pick = |x: &Ast| {
                ws.iter()
                    .enumerate()
                    .rev()
                    .fold(zero.clone(), |acc, (j, w)| {
                        z.ite(&x.eq(&z.int(j as i64)), w, &acc)
                    })
            };
            (pick(k), pick(&km))
        } else {
            (self.view_elem_len(v, k)?, self.view_elem_len(v, &km)?)
        };
        let in_range = z.and(&[k.ge_i(0), k.le(&v.n)]);
        let facts = vec![
            s0.eq(&zero),
            sn.ge_i(0),
            in_range.implies(&z.and(&[sk.ge_i(0), sk.le(&sn)])),
            z.and(&[k.ge_i(0), k.lt(&v.n)]).implies(&z.and(&[
                wk.ge_i(0),
                sk1.eq(&sk.add(&wk)),
                sk1.le(&sn),
            ])),
            z.and(&[k.ge_i(1), k.le(&v.n)])
                .implies(&z.and(&[wkm.ge_i(0), sk.eq(&skm.add(&wkm))])),
        ];
        for fact in facts {
            if self.qstack.is_empty() {
                self.assume(st, g, fact);
            } else {
                let guarded = z.and(g).implies(&fact);
                st.pc.push(z.forall(&self.qstack, &guarded, &[]));
            }
        }
        Ok(sk)
    }

    /// LG7-SR / LG9-SR2: the longest constant-length view list whose join gets the ground view-sum steps and the
    /// per-view byte facts; a longer list (or one of unknown length) gets only the quantified step and `q(i)` forall
    const JOIN_GROUND_MAX: i64 = 64;

    /// LG6-VJ (R-6g9-16): `vec_join(parts, sep)` with `n = len(parts)`, `L = len(sep)`, `S` the view sum and the
    /// offset `P(k) = S(parts, k) + k * L` of view `k`. Facts (all true of the concatenation): `S(parts, 0) == 0`
    /// and `S(parts, k + 1) == S(parts, k) + len(parts[k])` for `0 <= k < n`; the result has length
    /// `n == 0 ? 0 : S(parts, n) + (n - 1) * L`; every result position `i` lies in the block of one view
    /// `k = q(i)` (a fresh function per call): `P(k) <= i < P(k) + len(parts[k]) + (k < n - 1 ? L : 0)`, and its
    /// byte is `parts[k][i - P(k)]` inside the view and `sep[i - P(k) - len(parts[k])]` after it. In code the
    /// length must be at most `2^40` (`verify/call_requires`). A `str` result is a `String` (no UTF-8 scan).
    #[allow(clippy::too_many_arguments)]
    fn view_join(
        &mut self,
        e: &Expr,
        v: &Arr,
        sep: &Arr,
        bytes: bool,
        st: &mut State,
        g: &[Ast],
        code: bool,
    ) -> R<Val> {
        let z = self.z.clone();
        let (zero, one) = (z.int(0), z.int(1));
        // the list array under a fresh name, so `parts[k]` is a valid trigger (a `store` term is not)
        self.k += 1;
        // LG7-SR: the view sum stays the one of the list term (`S_t`), so the push facts reach it
        let list = v.a.clone();
        let named = z.constant(&format!("vjoin!a{}", self.k), &v.a.sort());
        self.assume(st, g, named.eq(&v.a));
        let mut w = v.clone();
        w.a = named;
        let v = &w;
        let n = v.n.clone();
        let l = sep.n.clone();
        let text = |this: &Self, k: &Ast| -> R<Arr> {
            Ok(this
                .field_val(&v.elem_ty(), v.a.select(k), "vec_join")?
                .try_arr()?
                .clone())
        };
        // the definition of S on this list, as a quantified step
        let s0 = self.view_sum_of(&list, &zero)?;
        self.assume(st, g, s0.eq(&zero));
        let kq = z.int_const("vjoin!k");
        let (sk, sk1, wk) = (
            self.view_sum_of(&list, &kq)?,
            self.view_sum_of(&list, &kq.add(&one))?,
            text(self, &kq)?.n,
        );
        let step = z
            .and(&[kq.ge_i(0), kq.lt(&n)])
            .implies(&z.and(&[wk.ge_i(0), sk1.eq(&sk.add(&wk))]));
        // triggered by `parts[k]` only: a trigger on `S(parts, k)` would make `S(parts, k + 1)` and loop
        self.assume(
            st,
            g,
            z.forall(std::slice::from_ref(&kq), &step, &[v.a.select(&kq)]),
        );
        // LG7-SR: with a constant list length the step also holds at every index as a ground fact. The quantified
        // step fires only on a `parts[k]` term already present, so which view block holds a result position was found
        // only for some z3 seeds (lgaps7_join_bytes: 0.1 s or past the timeout)
        let const_n = n
            .simplify()
            .numeral_string()
            .and_then(|t| t.parse::<i64>().ok())
            .filter(|cn| (0..=Self::JOIN_GROUND_MAX).contains(cn));
        if let Some(cn) = const_n {
            for j in 0..cn {
                let kj = z.int(j);
                let (sj, sj1, wj) = (
                    self.view_sum_of(&list, &kj)?,
                    self.view_sum_of(&list, &z.int(j + 1))?,
                    text(self, &kj)?.n,
                );
                self.assume(st, g, z.and(&[wj.ge_i(0), sj1.eq(&sj.add(&wj))]));
            }
        }
        let sn = self.view_sum_of(&list, &n)?;
        self.assume(st, g, sn.ge_i(0));
        let total = z.ite(&n.le_i(0), &zero, &sn.add(&n.sub(&one).mul(&l)));
        if code {
            let ob = total.le_i(MAX_LEN);
            self.prove_core(
                st,
                g,
                &ob,
                pos(e),
                "call_requires",
                "vec_join: total length <= 2^40",
                None,
            );
        }
        let ty = if bytes {
            Ty::Array(Elem::U8)
        } else {
            Ty::User("string".to_string())
        };
        let res_v = self.try_fresh("vec_join", &ty)?;
        if !bytes {
            self.assume_str_utf8(st, g, &Ty::Str, &res_v);
        }
        let res = res_v.try_arr()?.clone();
        self.assume(st, g, res.n.eq(&total));
        let i = z.int_const("vjoin!i");
        // LG9-SR2: with a constant list length, one byte forall per view block (the view `parts[j]` and the separator
        // after it) keyed on `res[i]`. The `q(i)` forall below reads `parts[q(i)]` whose elements are `subview`
        // lambdas, and z3 gave `unknown` (incomplete array theory) on false claims about such a join
        if let Some(cn) = const_n {
            for j in 0..cn {
                let kj = z.int(j);
                let pj = self.view_sum_of(&list, &kj)?.add(&kj.mul(&l));
                let piece = text(self, &kj)?;
                let off = i.sub(&pj);
                let in_view = z.and(&[pj.le(&i), i.lt(&pj.add(&piece.n))]);
                let fact = in_view.implies(&res.a.select(&i).eq(&piece.a.select(&off)));
                self.assume(
                    st,
                    g,
                    z.forall(std::slice::from_ref(&i), &fact, &[res.a.select(&i)]),
                );
                if j + 1 < cn {
                    let in_sep = z.and(&[pj.add(&piece.n).le(&i), i.lt(&pj.add(&piece.n).add(&l))]);
                    let fact =
                        in_sep.implies(&res.a.select(&i).eq(&sep.a.select(&off.sub(&piece.n))));
                    self.assume(
                        st,
                        g,
                        z.forall(std::slice::from_ref(&i), &fact, &[res.a.select(&i)]),
                    );
                }
            }
            return Ok(res_v);
        }
        let q = z.func_decl(
            &format!("vjoin!q{}", self.k),
            &[z.int_sort()],
            &z.int_sort(),
        );
        let k = q.apply(&[i.clone()]);
        let pk = self.view_sum_of(&list, &k)?.add(&k.mul(&l));
        let piece = text(self, &k)?;
        let tail = z.ite(&k.lt(&n.sub(&one)), &l, &zero);
        let off = i.sub(&pk);
        let body = z.and(&[
            k.ge_i(0),
            k.lt(&n),
            pk.le(&i),
            i.lt(&pk.add(&piece.n).add(&tail)),
            z.ite(
                &off.lt(&piece.n),
                &res.a.select(&i).eq(&piece.a.select(&off)),
                &res.a.select(&i).eq(&sep.a.select(&off.sub(&piece.n))),
            ),
        ]);
        let rng = z.and(&[i.ge_i(0), i.lt(&res.n)]);
        self.assume(
            st,
            g,
            z.forall(
                std::slice::from_ref(&i),
                &rng.implies(&body),
                &[res.a.select(&i)],
            ),
        );
        Ok(res_v)
    }

    fn observe_vec_element(&self, st: &mut State, g: &[Ast], v: &Arr, i: &Ast) -> R<bool> {
        let elem = v.elem_ty();
        let sum = self.model.vec_sum(&elem, &v.a, &v.n);
        if sum.is_none() && !matches!(elem, Ty::Narrow(_)) {
            return Ok(false);
        }
        let element = v.a.select(i);
        let in_bounds = self.z.and(&[i.ge_i(0), i.lt(&v.n)]);
        let mut facts = Vec::new();
        if let Some(sum) = sum {
            let size = self.model.size_fn(elem.name())?.apply1(&element);
            facts.extend([
                sum.ge_i(0),
                in_bounds.implies(&self.z.and(&[size.ge_i(1), size.le(&sum)])),
            ]);
        }
        if let Some(wf) = self.try_wf(&elem, &element)? {
            facts.push(in_bounds.implies(&wf));
        }
        for fact in facts {
            if self.qstack.is_empty() {
                self.assume(st, g, fact);
            } else {
                // inside a quantified contract the index can be a bound variable: the fact holds for every index
                let guarded = self.z.and(g).implies(&fact);
                st.pc.push(self.z.forall(&self.qstack, &guarded, &[]));
            }
        }
        Ok(true)
    }

    /// R-6e-4/R-6e-7: the write-back of a mutable collection `Some` arm's binder `name` into `place` (whose value
    /// before the arm is `before`) at `key`, at the end of the arm or (LG15) at a `return` inside it.
    fn write_back(&mut self, end: &mut State, update: &WriteBack) -> R<()> {
        let (place, before, key, name) = match update {
            WriteBack::SomeRecord(root, ty, binder) => {
                let value = self
                    .model
                    .opt(Some(ty))?
                    .some
                    .apply1(end.env.get(binder).try_ast()?);
                self.observe(end, &value, Some(ty), false)?;
                return self.store(end, root, Val::Dt(value, ty.clone()), &[]);
            }
            WriteBack::Variant(root, ty, ctor, original, lent) => {
                let mut args = original.clone();
                for (i, binder, field) in lent {
                    args[*i] = self.field_put(field, end.env.get(binder), &mut end.pc)?;
                }
                let value = self.model.variant_fns(ty, ctor)?.ctor.apply(&args);
                self.observe(end, &value, Some(ty), false)?;
                return self.store(end, root, Val::Dt(value, ty.clone()), &[]);
            }
            WriteBack::Collection(p, v, k, n) => (p, v, k, n),
        };
        let model: &'a Model = self.model;
        let value = end.env.get(name).try_ast()?.clone();
        let after = match before {
            Val::Map(m) => {
                let mut m = m.clone();
                m.a = m.a.store(key, &value);
                Val::Map(m)
            }
            Val::Arr(v) => {
                let updated = v.like(v.a.store(key, &value), v.n.clone(), &v.name);
                let elem = v.elem_ty();
                if let (Some(old_sum), Some(sum)) = (
                    model.vec_sum(&elem, &v.a, &v.n),
                    model.vec_sum(&elem, &updated.a, &updated.n),
                ) {
                    self.observe(end, &value, Some(&elem), false)?;
                    let size = model.size_fn(elem.name())?;
                    let old_size = size.apply1(&v.a.select(key));
                    let new_size = size.apply1(&value);
                    end.pc.push(sum.ge_i(0));
                    end.pc.push(sum.eq(&old_sum.sub(&old_size).add(&new_size)));
                }
                Val::Arr(updated)
            }
            _ => return Err("invalid mutable collection".into()),
        };
        self.store_collection_place(place, end, after, &[])
    }

    fn store_collection_place(
        &mut self,
        mut place: &Expr,
        st: &mut State,
        value: Val,
        guard: &[Ast],
    ) -> R<()> {
        let mut path = Vec::new();
        while let Expr::FieldAccess(f) = place {
            path.push(f.field.as_str());
            place = &f.base;
        }
        let Expr::Var(root) = place else {
            return Err("invalid collection place".into());
        };
        let value = if path.is_empty() {
            value
        } else {
            path.reverse();
            // LG15: a place alias's own binding can be stale after a write through its target inside the
            // arm, so rebuild from the target's current value and keep the sibling fields written there.
            let current = match st.places.get(&root.name).cloned() {
                Some(binding) => self.place_read(&binding.place, st)?,
                None => st.env.get(&root.name).clone(),
            };
            let Val::Dt(term, ty) = &current else {
                return Err("invalid collection root".into());
            };
            let rebuilt = self.try_rebuild_v(ty, term, &path, &value, &mut st.pc)?;
            Val::Dt(rebuilt, ty.clone())
        };
        self.store(st, &root.name, value, guard)
    }

    fn map_key(&self, ty: &GType, value: &Val) -> R<Ast> {
        if matches!(ty.to_key().as_str(), "string" | "boxed_str") {
            let key = value.try_arr()?;
            Ok(self.model.text_map_key(&key.n, &key.a))
        } else if matches!(ty.to_key().as_str(), "array_u8" | "array_u16") {
            let key = value.try_arr()?;
            Ok(self.model.slice_map_key(&key.n, &key.a))
        } else {
            Ok(value.try_ast()?.clone())
        }
    }

    /// verify.py `map_lookup`: `If(m.d[k], Some(m.a[k]), None)` as an Option<V> of the call's own result type.
    fn map_lookup(&mut self, m: &MapV, k: &Ast, rty: Option<&Ty>) -> R<Val> {
        let o = self.model.opt(rty)?;
        let r = self
            .z
            .ite(&m.d.select(k), &o.some.apply1(&m.a.select(k)), &o.none);
        Ok(Val::Dt(r, rty.cloned().unwrap_or(Ty::Opt)))
    }

    // =========================================================================================
    // Domain of a contract (lines 440-543)
    // =========================================================================================

    /// verify.py `dom(e, st, g, env, kind)`: the condition under which all partial operations of contract e are defined (short-circuit order). None=trivial.
    pub(crate) fn dom(
        &mut self,
        e: &Expr,
        st: &mut State,
        g: &[Ast],
        env: &Env,
        kind: PKind,
    ) -> R<Option<Ast>> {
        if !has_vf(e, kind) {
            return Ok(None);
        }
        let wo = kind != PKind::Variant; // None / "other"
        let wv = kind != PKind::Other; // None / "variant"
        let model: &'a Model = self.model;
        match e {
            Expr::Unary(x) => self.dom(&x.operand, st, g, env, kind),
            Expr::Binary(x) => {
                let dl = self.dom(&x.left, st, g, env, kind)?;
                if matches!(x.op.as_str(), "&&" | "||" | "==>") {
                    let l = self.ev_ast(&x.left, st, g, false, env)?;
                    let guard = if x.op == "||" { l.not() } else { l };
                    // G-LG27-7: the right side is read under the short-circuit guard
                    let mut gr = g.to_vec();
                    gr.push(guard.clone());
                    let dr = self.dom(&x.right, st, &gr, env, kind)?;
                    return Ok(conj(&self.z, vec![dl, imp(&guard, dr)]));
                }
                let dr = self.dom(&x.right, st, g, env, kind)?;
                let mut parts = vec![dl, dr];
                if wo && matches!(x.op.as_str(), "/" | "%" | "@div" | "@rem") {
                    let r = self.ev_ast(&x.right, st, g, false, env)?;
                    // P18a: f64 division by zero is an IEEE value (inf or NaN), not a domain error
                    if r.sort().is_int() {
                        parts.push(Some(r.ne_i(0)));
                        if matches!(x.op.as_str(), "@div" | "@rem") {
                            let l = self.ev_ast(&x.left, st, g, false, env)?;
                            let width = expr_int_width(x.ty.as_deref());
                            parts.push(Some(in_int_range(&self.z, &l, width)));
                            parts.push(Some(in_int_range(&self.z, &r, width)));
                            let min = self.z.int_str(&width.min.to_string());
                            parts.push(Some(self.z.or(&[l.ne(&min), r.ne_i(-1)])));
                        }
                    }
                }
                if wo && bit_operator(&x.op) {
                    let l = self.ev_ast(&x.left, st, g, false, env)?;
                    let r = self.ev_ast(&x.right, st, g, false, env)?;
                    if let Some(w) = x.ty.as_deref().and_then(intwidth::native_bit_width) {
                        parts.push(Some(in_int_range(&self.z, &l, w)));
                        parts.push(Some(if matches!(x.op.as_str(), "<<" | ">>") {
                            self.z.and(&[r.ge_i(0), r.lt_i(i64::from(w.bits))])
                        } else {
                            in_int_range(&self.z, &r, w)
                        }));
                        return Ok(conj(&self.z, parts));
                    }
                    // SD-LANG-4 (R-6p-20): a u64 bit operation has the u64 domain, `<<` keeps every bit inside u64
                    let wide = x.ty.as_deref() == Some("u64");
                    let u64_range = |v: &Ast| {
                        let z0 = self.z.int(0);
                        self.z
                            .and(&[v.ge(&z0), v.lt(&self.z.int_str("18446744073709551616"))])
                    };
                    // Real integer buffer elements fit i64 even where the
                    // abstract array does not constrain their range. Int2BV
                    // is total. Keep index checks in dl/dr and check any
                    // arithmetic on the element separately.
                    let operand = |e: &Expr, v: &Ast| {
                        if wide {
                            return Some(u64_range(v));
                        }
                        if matches!(e, Expr::Index(i) if matches!(&*i.array, Expr::Var(a)
                            if matches!(a.ty.as_deref(), Some("array" | "array_u8" | "array_u16" | "vec<i64>"))))
                        {
                            return None;
                        }
                        Some(in_range(&self.z, v))
                    };
                    parts.push(operand(&x.left, &l));
                    if matches!(x.op.as_str(), "<<" | ">>") {
                        parts.push(Some(self.z.and(&[r.ge_i(0), r.lt_i(64)])));
                        if x.op == "<<" && wide {
                            let a = l.int2bv(64);
                            let k = r.int2bv(64);
                            parts.push(Some(a.bvshl(&k).bvlshr(&k).raw_eq(&a)));
                        } else if x.op == "<<" {
                            let fits = if let Some(factor) = shift_factor(&x.right) {
                                in_range(&self.z, &l.mul(&self.z.int_str(&factor.to_string())))
                            } else {
                                let a = l.int2bv(64);
                                let k = r.int2bv(64);
                                a.bvshl(&k).bvashr(&k).raw_eq(&a)
                            };
                            parts.push(Some(fits));
                        }
                    } else {
                        parts.push(operand(&x.right, &r));
                    }
                }
                Ok(conj(&self.z, parts))
            }
            Expr::Index(x) => {
                let p0 = self.dom(&x.array, st, g, env, kind)?;
                let p1 = self.dom(&x.index, st, g, env, kind)?;
                let mut parts = vec![p0, p1];
                if wo {
                    let arr = self.ev(&x.array, st, g, false, env)?;
                    let arr = arr.try_arr()?.clone();
                    let i = self.ev_ast(&x.index, st, g, false, env)?;
                    parts.push(Some(self.z.and(&[i.ge_i(0), i.lt(&arr.n)])));
                }
                Ok(conj(&self.z, parts))
            }
            Expr::Ctor(x) => match &x.arg {
                Some(a) => self.dom(a, st, g, env, kind),
                None => Ok(None),
            },
            Expr::Call(x) if ast::ValueIf::matches(x) => {
                // R-6w-3 (GAPFIX-14b S1b): an arm's domain is needed only on its own path, like `&&`/`||`/`==>`
                let [cond, then, els] = x.args.as_slice() else {
                    unreachable!("value if")
                };
                let dc = self.dom(cond, st, g, env, kind)?;
                let c = self.ev_ast(cond, st, g, false, env)?;
                let mut g1 = g.to_vec();
                g1.push(c.clone());
                let dt = self.dom(then, st, &g1, env, kind)?;
                let mut g2 = g.to_vec();
                g2.push(c.not());
                let de = self.dom(els, st, &g2, env, kind)?;
                Ok(conj(&self.z, vec![dc, imp(&c, dt), imp(&c.not(), de)]))
            }
            Expr::Call(x) => {
                let mut parts: Vec<Option<Ast>> = Vec::new();
                for a in &x.args {
                    parts.push(self.dom(a, st, g, env, kind)?);
                }
                if let (true, Some(target)) = (wo, contract_narrowing(x)) {
                    let v = self.ev_ast(&x.args[0], st, g, false, env)?;
                    parts.push(Some(in_int_range(&self.z, &v, target)));
                }
                if wo && x.opaque_c {
                    // R-6-2h (GAPFIX-14b S5, review B1): an ensures-symbol application needs its arguments in their
                    // parameter ranges and the function's requires, left to right
                    if let Some(f) = self
                        .program
                        .funcs
                        .get(x.name.as_str())
                        .copied()
                        .filter(|f| !f.opaque)
                    {
                        let mut args = Vec::new();
                        for a in &x.args {
                            args.push(self.ev(a, st, g, false, env)?);
                        }
                        parts.extend(self.ens_ranges(f, &args).into_iter().map(Some));
                        let mut cenv = Env::default();
                        for (p, a) in f.params.iter().zip(args.iter()) {
                            cenv.set(&p.name, a.clone());
                        }
                        for r in &f.requires {
                            parts.push(Some(self.ev_ast(r, st, g, false, &cenv)?));
                        }
                    }
                }
                if wo && matches!(x.name.as_str(), "div_euclid" | "rem_euclid") && x.args.len() == 2
                {
                    // R-6-2e (GAPFIX-14b S1c): a contract Euclidean operation is exact, its one domain is divisor != 0
                    let r = self.ev_ast(&x.args[1], st, g, false, env)?;
                    parts.push(Some(r.ne_i(0)));
                }
                if wo && x.name == "subview" {
                    let source = self.ev(&x.args[0], st, g, false, env)?;
                    let base = source.try_arr()?;
                    let lo = self.ev_ast(&x.args[1], st, g, false, env)?;
                    let hi = self.ev_ast(&x.args[2], st, g, false, env)?;
                    parts.push(Some(self.z.and(&[
                        lo.ge_i(0),
                        lo.le(&hi),
                        hi.le(&base.n),
                        self.str_boundary(base, &lo),
                        self.str_boundary(base, &hi),
                    ])));
                }
                if wo && x.name == "eq_range" && x.args.len() == 5 {
                    // R-6-2f (GAPFIX-14b S3): the code obligations of eq_range, as contract domain, left to right
                    let av = self.ev(&x.args[0], st, g, false, env)?;
                    let i = self.ev_ast(&x.args[1], st, g, false, env)?;
                    let bv = self.ev(&x.args[2], st, g, false, env)?;
                    let j = self.ev_ast(&x.args[3], st, g, false, env)?;
                    let n = self.ev_ast(&x.args[4], st, g, false, env)?;
                    let (an, bn) = (av.try_arr()?.n.clone(), bv.try_arr()?.n.clone());
                    parts.push(Some(self.z.and(&[
                        i.ge_i(0),
                        j.ge_i(0),
                        n.ge_i(0),
                        i.add(&n).le(&an),
                        j.add(&n).le(&bn),
                    ])));
                }
                if wo && x.name == "file_byte" {
                    let f = self.ev(&x.args[0], st, g, false, env)?;
                    let i = self.ev_ast(&x.args[1], st, g, false, env)?;
                    parts.push(Some(self.z.and(&[i.ge_i(0), i.lt(&f.try_file()?.buf.n)])));
                }
                if wo && matches!(x.name.as_str(), "f64" | "f64_clamp") && !x.args.is_empty() {
                    // P18a (R-6z1-4): a contract cast or clamp has the code form's domain (i64 operand of f64(i), lo <= hi for
                    // clamp; i64(f) is type/cast_range in a contract), so the proof and the printed Rust agree
                    let a0 = self.ev(&x.args[0], st, g, false, env)?;
                    match (x.name.as_str(), &a0) {
                        ("f64", Val::Int(i)) => {
                            let source = expr_int_width(
                                crate::infer::expr_ty(&x.args[0]).map(String::as_str),
                            );
                            parts.push(Some(in_int_range(&self.z, i, source)));
                        }
                        ("f64_clamp", Val::Fp(_)) if x.args.len() == 3 => {
                            let lo = self.ev(&x.args[1], st, g, false, env)?;
                            let hi = self.ev(&x.args[2], st, g, false, env)?;
                            if let (Val::Fp(lo), Val::Fp(hi)) = (&lo, &hi) {
                                parts.push(Some(lo.fp_le(hi)));
                            }
                        }
                        _ => {}
                    }
                }
                if wo && is_proc_dom(&x.name) {
                    // G10 proc A1 (4.9): a valid stream, and for proc_byte a valid index
                    let pv = self.ev(&x.args[0], st, g, false, env)?;
                    let sm = self.ev_ast(&x.args[1], st, g, false, env)?;
                    parts.push(Some(self.proc_stream_ok(&sm)));
                    if x.name == "proc_byte" {
                        let i = self.ev_ast(&x.args[2], st, g, false, env)?;
                        let size = self.proc_size_t(pv.try_proc()?, &sm);
                        parts.push(Some(self.z.and(&[i.ge_i(0), i.lt(&size)])));
                    }
                }
                if wo && is_async_dom(&x.name) {
                    let lv = self.ev(&x.args[0], st, g, false, env)?;
                    let i = self.ev_ast(&x.args[1], st, g, false, env)?;
                    let p = lv.try_loop()?;
                    parts.push(Some(self.z.and(&[
                        i.ge_i(0),
                        i.lt(if x.name == "ev_byte" {
                            &p.buf.n
                        } else {
                            &p.cap
                        }),
                    ])));
                }
                if wo && is_net_dom(&x.name) {
                    // G10 net A1 (4.9): net_byte needs a valid index
                    let sv = self.ev(&x.args[0], st, g, false, env)?;
                    let i = self.ev_ast(&x.args[1], st, g, false, env)?;
                    parts.push(Some(self.z.and(&[i.ge_i(0), i.lt(&sv.try_sock()?.buf.n)])));
                }
                if wo && matches!(x.name.as_str(), "load_be" | "load_le") {
                    // P2 batch 4: the word lies inside the array
                    let arr = self.ev(&x.args[0], st, g, false, env)?;
                    let arr = arr.try_arr()?.clone();
                    let i = self.ev_ast(&x.args[1], st, g, false, env)?;
                    parts.push(Some(
                        self.z
                            .and(&[i.ge_i(0), i.add_i(lit_width(&x.args[2])).le(&arr.n)]),
                    ));
                }
                if wo && is_bit_z3(&x.name) {
                    // P2: both arguments inside i64
                    let a0 = self.ev_ast(&x.args[0], st, g, false, env)?;
                    let a1 = self.ev_ast(&x.args[1], st, g, false, env)?;
                    parts.push(Some(self.z.and(&[
                        a0.ge_i(i64::MIN),
                        a0.le_i(i64::MAX),
                        a1.ge_i(i64::MIN),
                        a1.le_i(i64::MAX),
                    ])));
                    if x.name == "wrapping_shl" || x.name == "ushr" {
                        // shift count in 0..64
                        parts.push(Some(self.z.and(&[a1.ge_i(0), a1.lt_i(64)])));
                    }
                }
                if wo && is_tag_fn(&x.name) {
                    let a0 = x
                        .args
                        .first()
                        .ok_or_else(|| "tuple index out of range".to_string())?;
                    let vv = self.ev(a0, st, g, false, env)?;
                    // G3: the Option/Result instance of the argument
                    let (v, vty) = dt_arg(&vv)?;
                    if x.name == "some_val" {
                        parts.push(Some(model.opt(Some(vty))?.is_some.apply1(v)));
                    } else {
                        let ro = model.res(Some(vty))?;
                        let ok = ro.is_ok.apply1(v);
                        parts.push(Some(if x.name == "ok_val" { ok } else { ok.not() }));
                    }
                }
                Ok(conj(&self.z, parts))
            }
            Expr::StructLit(x) => {
                let mut parts: Vec<Option<Ast>> = Vec::new();
                for fi in &x.fields {
                    parts.push(self.dom(&fi.value, st, g, env, kind)?);
                }
                Ok(conj(&self.z, parts))
            }
            Expr::EnumCtor(x) => {
                let mut parts: Vec<Option<Ast>> = Vec::new();
                for a in &x.args {
                    parts.push(self.dom(a, st, g, env, kind)?);
                }
                Ok(conj(&self.z, parts))
            }
            Expr::FieldAccess(x) => self.dom(&x.base, st, g, env, kind),
            Expr::IsVariant(x) => self.dom(&x.value, st, g, env, kind),
            Expr::VariantField(x) => {
                let inner = self.dom(&x.value, st, g, env, kind)?;
                if !wv {
                    return Ok(inner);
                }
                let vv = self.ev(&x.value, st, g, false, env)?;
                let ety = enum_ty(&x.enum_name, &vv);
                let vf = model.variant_fns(&ety, &x.variant)?;
                Ok(conj(
                    &self.z,
                    vec![inner, Some(vf.rec.apply1(vv.try_ast()?))],
                ))
            }
            Expr::Quant(x) => {
                let lo = self.ev_ast(&x.lo, st, g, false, env)?;
                let hi = self.ev_ast(&x.hi, st, g, false, env)?;
                let dlo = self.dom(&x.lo, st, g, env, kind)?;
                let dhi = self.dom(&x.hi, st, g, env, kind)?;
                let mut outer = vec![dlo, dhi];
                if wo && (x.kind == "max" || x.kind == "min") {
                    outer.push(Some(lo.lt(&hi)));
                }
                let outer = conj(&self.z, outer);
                self.k += 1;
                let k = self.z.int_const(&format!("{}!dk{}", x.var, self.k));
                let mut envk = env.clone();
                envk.set(&x.var, Val::Int(k.clone()));
                self.qstack.push(k.clone());
                let dbody = self.dom(&x.body, st, g, &envk, kind);
                self.qstack.pop();
                let Some(dbody) = dbody? else {
                    return Ok(outer);
                };
                let mut rng = self.z.and(&[k.ge(&lo), k.lt(&hi)]);
                if x.kind == "forall" || x.kind == "exists" {
                    // The body at k is evaluated only when all earlier bodies are true (forall) / false (exists).
                    // The number in the name is the current s.k after computing dbody (line 512).
                    let j = self.z.int_const(&format!("{}!dj{}", x.var, self.k));
                    let mut envj = env.clone();
                    envj.set(&x.var, Val::Int(j.clone()));
                    self.qstack.push(j.clone());
                    let bj = self.ev_ast(&x.body, st, g, false, &envj);
                    self.qstack.pop();
                    let bj = bj?;
                    let cond = self.z.and(&[j.ge(&lo), j.lt(&k)]);
                    let inner = if x.kind == "forall" { bj } else { bj.not() };
                    let prior = self
                        .z
                        .forall(std::slice::from_ref(&j), &cond.implies(&inner), &[]);
                    rng = self.z.and(&[rng, prior]);
                }
                let fa = self
                    .z
                    .forall(std::slice::from_ref(&k), &rng.implies(&dbody), &[]);
                Ok(conj(&self.z, vec![outer, Some(fa)]))
            }
            _ => Ok(None),
        }
    }

    /// verify.py `dom_obligations` (line 524): variant_field → variant_domain, other partial operations → contract_domain.
    fn dom_obligations(
        &mut self,
        e: &Expr,
        st: &mut State,
        g: &[Ast],
        env: &Env,
    ) -> R<Vec<(Ast, &'static str)>> {
        let mut out: Vec<(Ast, &'static str)> = Vec::new();
        for (kind, code) in [
            (PKind::Variant, "variant_domain"),
            (PKind::Other, "contract_domain"),
        ] {
            if !has_vf(e, kind) {
                continue;
            }
            let Some(d) = self.dom(e, st, g, env, kind)? else {
                continue;
            };
            if d.simplify().is_true() {
                continue;
            }
            out.push((d, code));
        }
        Ok(out)
    }

    /// verify.py `check_dom` (line 537): proves D(e) separately per code and returns the domains proved.
    pub(crate) fn check_dom_e(
        &mut self,
        st: &mut State,
        g: &[Ast],
        e: &Expr,
        node: Pos,
        what: &str,
        env: Option<&Env>,
    ) -> R<Vec<Ast>> {
        self.check_dom_cand(st, g, e, node, what, env, None)
    }

    /// `check_dom_e` + STAGE1 B2 candidate ID (`cand`: both the duplicate-suppression key and the recording tag).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn check_dom_cand(
        &mut self,
        st: &mut State,
        g: &[Ast],
        e: &Expr,
        node: Pos,
        what: &str,
        env: Option<&Env>,
        cand: Option<&str>,
    ) -> R<Vec<Ast>> {
        let envc: Env = match env {
            Some(x) => x.clone(),
            None => st.env.clone(),
        };
        let obs = self.dom_obligations(e, st, g, &envc)?;
        for (d, code) in &obs {
            let w = if *code == "variant_domain" {
                what.to_string()
            } else {
                what.replace(
                    "variant_field lookups",
                    "partial operations (index, /, %, some_val/ok_val/err_val, max/min)",
                )
            };
            self.prove_core_cand(&st, g, d, node, code, &w, cand, cand);
        }
        Ok(obs.into_iter().map(|(d, _)| d).collect())
    }

    // =========================================================================================
    // Statements (lines 647-833)
    // =========================================================================================

    /// verify.py `ensures_ok` (line 647).
    fn ensures_ok(&mut self, st: &mut State, val: Option<Val>, node: Pos) -> R<()> {
        let f = self.f.ok_or_else(|| "no function".to_string())?;
        if let Some(cost) = &f.cost {
            let ob = st.env.get("spent").ast().le(self
                .cost0
                .as_ref()
                .ok_or_else(|| "no entry cost".to_string())?);
            self.prove_core(
                &st,
                &[],
                &ob,
                node,
                "cost_bound",
                &format!("spent <= cost `{}` (C at entry)", expr_text(cost)),
                None,
            );
        }
        let mut env = st.env.clone();
        for p in &f.params {
            // G5 A1: ordinary parameters denote their entry values; an inout parameter keeps its current (final) value,
            // and old(a) resolves through s.snap
            if p.mode_pos.is_none() {
                let v = self
                    .params
                    .try_get(&p.name)
                    .cloned()
                    .ok_or_else(|| format!("'{}'", p.name))?;
                env.set(&p.name, v);
            }
        }
        if let Some(v) = val {
            if !matches!(v, Val::Unit) {
                env.set("result", v);
            }
        }
        let mut prev: Vec<Ast> = Vec::new(); // earlier clauses (domain + value) were proved above and can justify lookups in later clauses
                                             // LG16: the synthesized struct-invariant ensures come before the user's (inout parameters on their final values)
        for (i, ic) in self.inv_clauses(f, true).into_iter().enumerate() {
            let what = if ic.inout {
                format!(
                    "invariant of {} (line {}) for inout {} at exit",
                    ic.sname,
                    pruv_core::diagnostic::plain_line(ic.line),
                    ic.who
                )
            } else {
                format!(
                    "invariant of {} (line {}) for {}",
                    ic.sname,
                    pruv_core::diagnostic::plain_line(ic.line),
                    ic.who
                )
            };
            for (d, code) in self.dom_obligations(&ic.expr, st, &prev, &env)? {
                self.prove_core(
                    &st,
                    &prev,
                    &d,
                    node,
                    "struct_invariant",
                    &what,
                    Some(&format!("({}, '{}')", i, code)),
                );
                prev.push(d);
            }
            let ob = self.ev_ast(&ic.expr, st, &[], false, &env)?;
            self.prove_core(
                &st,
                &[],
                &ob,
                node,
                "struct_invariant",
                &what,
                Some(&i.to_string()),
            );
            prev.push(ob);
        }
        for en in &f.ensures {
            let what = format!(
                "variant_field lookups in postcondition (line {}) are defined",
                pruv_core::diagnostic::plain_line(en.line())
            );
            let ds = self.check_dom_e(st, &prev, en, node, &what, Some(&env))?;
            prev.extend(ds);
            let ob = self.ev_ast(en, st, &[], false, &env)?;
            self.prove_core(
                &st,
                &[],
                &ob,
                node,
                "ensures",
                &format!(
                    "postcondition (line {})",
                    pruv_core::diagnostic::plain_line(en.line())
                ),
                None,
            );
            prev.push(ob);
        }
        Ok(())
    }

    /// The test of a match arm on the scrutinee term `v` of type `sty`, with the payload terms and their types.
    /// R-6u-5a (GAPFIX-14b S4): "the `while let` head matches" in state `st`, when the head expression is pure (a name
    /// or a field path of one, so it can be read again on the back-edge state); None for any other head (`vec_pop`),
    /// which keeps the unguarded measure rule.
    fn while_head_match(&mut self, m: &ast::Match, st: &mut State) -> R<Option<Ast>> {
        fn pure(e: &Expr) -> bool {
            match e {
                Expr::Var(_) => true,
                Expr::FieldAccess(f) => pure(&f.base),
                _ => false,
            }
        }
        let Some(a) = m.arms.first() else {
            return Ok(None);
        };
        if !pure(&m.scrutinee) {
            return Ok(None);
        }
        let sv = self.ev0(&m.scrutinee, st, &[], false)?;
        let sty: Option<Ty> = match &sv {
            Val::Dt(_, t) => Some(t.clone()),
            _ => None,
        };
        let v = sv.try_ast()?.clone();
        let (cond, _, _) = self.arm_test(a.enum_name.as_deref(), &a.ctor, &v, sty.as_ref())?;
        Ok(Some(cond))
    }

    /// R-6u-5a (GAPFIX-14b S4, audit B-03): the head-match guard of a `while` loop's measure. A `while let` head is
    /// its arm 0 (`while_head_match`). A `while let` with a nested or literal pattern is lowered to `while true`
    /// whose first statement is a `match` on the pure scrutinee: its failed heads are `break`-only arms, and a
    /// nested test is an `if c { .. } else { break; }` chain at the start of the arm. An iteration that fails the
    /// head leaves the loop without a back edge, so the guard is the disjunction over the other arms of the tag and
    /// the chain's tests on the arm's payload. Any other loop has no guard.
    fn while_guard(&mut self, w: &ast::While, st: &mut State) -> R<Option<Ast>> {
        if let Some(m) = w.let_head() {
            return self.while_head_match(m, st);
        }
        let (Expr::BoolLit(t), Some(Stmt::Match(m))) = (&w.cond, w.body.first()) else {
            return Ok(None);
        };
        let only_break = |b: &[Stmt]| matches!(b, [Stmt::Break(j)] if j.label.is_none());
        let pure = |e: &Expr| {
            let mut e = e;
            while let Expr::FieldAccess(f) = e {
                e = &f.base;
            }
            matches!(e, Expr::Var(_))
        };
        if !t.value
            || m.form != ast::MatchForm::Match
            || !m.els.is_empty()
            || !pure(&m.scrutinee)
            || !m.arms.iter().any(|a| only_break(&a.body))
            || m.arms.iter().all(|a| only_break(&a.body))
            || m.arms.iter().any(|a| {
                !ast::SubPat::is_plain(&a.ctor) || a.ctor == "()" || a.ctor.starts_with('[')
            })
        {
            return Ok(None);
        }
        let sv = self.ev0(&m.scrutinee, st, &[], false)?;
        let sty: Option<Ty> = match &sv {
            Val::Dt(_, t) => Some(t.clone()),
            _ => None,
        };
        let v = sv.try_ast()?.clone();
        let mut tags = Vec::new();
        for a in m.arms.iter().filter(|a| !only_break(&a.body)) {
            let (cond, vals, ftys) =
                self.arm_test(a.enum_name.as_deref(), &a.ctor, &v, sty.as_ref())?;
            let mut parts = vec![cond];
            let mut saved: Vec<(String, Option<Val>)> = Vec::new();
            for ((name, val), fty) in a.binders.iter().zip(vals.iter()).zip(ftys.iter()) {
                let vv = self.field_val(fty, val.clone(), name)?;
                saved.push((name.clone(), st.env.try_get(name).cloned()));
                st.env.set(name, vv);
            }
            let mut body: &[Stmt] = &a.body;
            let mut r = Ok(());
            fn calls(e: &Expr) -> bool {
                match e {
                    Expr::Var(_) | Expr::IntLit(_) | Expr::BoolLit(_) => false,
                    Expr::Unary(u) => calls(&u.operand),
                    Expr::Binary(b) => calls(&b.left) || calls(&b.right),
                    Expr::FieldAccess(f) => calls(&f.base),
                    _ => true,
                }
            }
            while let [Stmt::If(x)] = body {
                // only a test over names, literals and operators joins the guard (no call, index or partial read)
                if !only_break(&x.els) || calls(&x.cond) {
                    break;
                }
                match self.ev0_ast(&x.cond, st, &[], false) {
                    Ok(c) => parts.push(c),
                    Err(e) => {
                        r = Err(e);
                        break;
                    }
                }
                body = &x.then;
            }
            for (name, old) in saved.into_iter().rev() {
                match old {
                    Some(v) => st.env.set(&name, v),
                    None => st.env.remove(&name),
                }
            }
            r?;
            tags.push(if parts.len() == 1 {
                parts.pop().expect("one part")
            } else {
                self.z.and(&parts)
            });
        }
        Ok(Some(if tags.len() == 1 {
            tags.pop().expect("one tag")
        } else {
            self.z.or(&tags)
        }))
    }

    fn arm_test(
        &self,
        enum_name: Option<&str>,
        ctor: &str,
        v: &Ast,
        sty: Option<&Ty>,
    ) -> R<(Ast, Vec<Ast>, Vec<Ty>)> {
        let model: &'a Model = self.model;
        if let Some(en) = enum_name {
            let ety = match sty {
                Some(t) if t.name() == en => t.clone(),
                _ => Ty::User(en.to_string()),
            };
            let vf = model.variant_fns(&ety, ctor)?;
            let vals = vf.accs.iter().map(|acc| acc.apply1(v)).collect();
            let ftys = model
                .fields_of(&ety, Some(ctor))?
                .into_iter()
                .map(|(_, ft)| ft)
                .collect();
            return Ok((vf.rec.apply1(v), vals, ftys));
        }
        let (c, val) = if ctor == "Some" || ctor == "None" {
            let o = model.opt(sty)?;
            if ctor == "Some" {
                (o.is_some.apply1(v), Some(o.sval.apply1(v)))
            } else {
                (o.is_none.apply1(v), None)
            }
        } else {
            let o = model.res(sty)?;
            if ctor == "Ok" {
                (o.is_ok.apply1(v), o.oval.as_ref().map(|ov| ov.apply1(v)))
            } else {
                (o.is_err.apply1(v), Some(o.eval.apply1(v)))
            }
        };
        let vals: Vec<Ast> = val.into_iter().collect();
        let ft = payload_ty(sty, ctor == "Err");
        let ftys = vals.iter().map(|_| ft.clone()).collect();
        Ok((c, vals, ftys))
    }

    /// R-6e-4/R-6e-7 (P9a-8: shared by the statement and the value `match`): the collection, the key and the
    /// `Option` value of `map_get_mut::<K, V>(inout P, k)` or `vec_at_mut::<T>(inout P, i)`.
    fn mut_accessor(
        &mut self,
        call: &ast::Call,
        st: &mut State,
        g: &[Ast],
        code: bool,
        env: &Env,
    ) -> R<(Val, Ast, Val)> {
        let Expr::InoutArg(arg) = &call.args[0] else {
            return Err("missing inout place".into());
        };
        let collection = self.ev(&arg.expr, st, g, code, env)?;
        let index = self.ev(&call.args[1], st, g, code, env)?;
        let ty = Ty::from_name(call.ty.as_deref().ok_or("missing match result type")?);
        let (key, value) = if call.name == "vec_at_mut" {
            let v = collection.try_arr()?;
            let i = index.try_ast()?;
            self.observe_vec_element(st, g, v, i)?;
            let opt = self.model.opt(Some(&ty))?;
            let has = self.z.and(&[i.ge_i(0), i.lt(&v.n)]);
            (
                i.clone(),
                Val::Dt(
                    self.z
                        .ite(&has, &opt.some.apply1(&v.a.select(i)), &opt.none),
                    ty,
                ),
            )
        } else {
            let m = collection.try_map()?;
            let k = self.map_key(&m.kty, &index)?;
            let value = self.map_lookup(m, &k, Some(&ty))?;
            (k, value)
        };
        Ok((collection, key, value))
    }

    /// P9a-5: a value `match`. Each arm is evaluated under the guard of its pattern with its binders in place, so an
    /// obligation of an arm that does not run is vacuous; the result is the guarded choice of the arm values.
    fn value_match(
        &mut self,
        x: &ast::Call,
        st: &mut State,
        g: &[Ast],
        code: bool,
        env: &Env,
    ) -> R<Val> {
        let model: &'a Model = self.model;
        let sv = match &x.args[0] {
            // P9a-8: a value arm cannot change the element, so the accessor is only read (no write-back)
            Expr::Call(call)
                if matches!(call.name.as_str(), "map_get_mut" | "vec_at_mut")
                    && !self.program.funcs.contains_key(&call.name) =>
            {
                self.mut_accessor(call, st, g, code, env)?.2
            }
            e => self.ev(e, st, g, code, env)?,
        };
        if let Some(name) = ast::ValueMatch::product_binding(x) {
            let saved = st.env.try_get(name).cloned();
            let mut body_env = env.clone();
            body_env.set(name, sv.clone());
            st.env.set(name, sv);
            let result = self.ev(&x.args[1], st, g, code, &body_env);
            match saved {
                Some(value) => st.env.set(name, value),
                None => st.env.remove(name),
            }
            return result;
        }
        let v = sv.try_ast()?.clone();
        let sty: Option<Ty> = match &sv {
            Val::Dt(_, t) => Some(t.clone()),
            _ => None,
        };
        if model.is_g9() {
            self.observe(st, &v, sty.as_ref(), false)?;
        }
        let mut arms: Vec<(Ast, Val)> = Vec::new();
        for (a, e) in ast::ValueMatch::arms(x).iter().zip(x.args[1..].iter()) {
            let (cond, vals, ftys) =
                self.arm_test(a.enum_name.as_deref(), &a.ctor, &v, sty.as_ref())?;
            let mut ga: Vec<Ast> = g.to_vec();
            ga.push(cond.clone());
            let mut aenv = env.clone();
            let mut saved: Vec<(String, Option<Val>)> = Vec::new();
            for ((name, val), fty) in a.binders.iter().zip(vals.iter()).zip(ftys.iter()) {
                let vv = self.field_val(fty, val.clone(), name)?;
                if model.is_g9() {
                    if let Val::Dt(da, dt) = &vv {
                        self.observe(st, da, Some(dt), false)?;
                    }
                }
                let w = if model.is_g9() {
                    self.wf_of_val(fty, &vv)?
                } else {
                    self.wf_field(fty, val)?
                };
                if let Some(w) = w {
                    st.pc.push(cond.implies(&w)); // the payload facts hold where the arm is chosen
                }
                saved.push((name.clone(), st.env.try_get(name).cloned()));
                aenv.set(name, vv.clone());
                st.env.set(name, vv);
            }
            let r = self.ev(e, st, &ga, code, &aenv);
            for (name, old) in saved.into_iter().rev() {
                match old {
                    Some(v) => st.env.set(&name, v),
                    None => st.env.remove(&name),
                }
            }
            arms.push((cond, r?));
        }
        let (_, mut out) = arms.pop().ok_or("value match without arms")?;
        while let Some((c, a)) = arms.pop() {
            out = self.place_ite(&c, &a, &out)?;
        }
        Ok(out)
    }

    fn place_ite(&self, cond: &Ast, a: &Val, b: &Val) -> R<Val> {
        let ite = |a: &Ast, b: &Ast| {
            if a.same(b) {
                a.clone()
            } else {
                self.z.ite(cond, a, b)
            }
        };
        let arr = |a: &Arr, b: &Arr| a.like(ite(&a.a, &b.a), ite(&a.n, &b.n), &a.name);
        Ok(match (a, b) {
            (Val::Arr(a), Val::Arr(b)) => Val::Arr(arr(a, b)),
            (Val::Map(a), Val::Map(b)) => Val::Map(MapV {
                d: ite(&a.d, &b.d),
                a: ite(&a.a, &b.a),
                n: ite(&a.n, &b.n),
                ..a.clone()
            }),
            (Val::Int(a), Val::Int(b)) => Val::Int(ite(a, b)),
            (Val::Bool(a), Val::Bool(b)) => Val::Bool(ite(a, b)),
            (Val::Fp(a), Val::Fp(b)) => Val::Fp(ite(a, b)),
            (Val::Dt(a, ty), Val::Dt(b, _)) => Val::Dt(ite(a, b), ty.clone()),
            (Val::File(a), Val::File(b)) => Val::File(FileV {
                ok: ite(&a.ok, &b.ok),
                readable: ite(&a.readable, &b.readable),
                writable: ite(&a.writable, &b.writable),
                buf: arr(&a.buf, &b.buf),
            }),
            (Val::Proc(a), Val::Proc(b)) => Val::Proc(ProcV {
                error: ite(&a.error, &b.error),
                stdin_open: ite(&a.stdin_open, &b.stdin_open),
                stdout_eof: ite(&a.stdout_eof, &b.stdout_eof),
                stderr_eof: ite(&a.stderr_eof, &b.stderr_eof),
                out: arr(&a.out, &b.out),
                err: arr(&a.err, &b.err),
            }),
            (Val::Sock(a), Val::Sock(b)) => Val::Sock(SockV {
                error: ite(&a.error, &b.error),
                write_open: ite(&a.write_open, &b.write_open),
                eof: ite(&a.eof, &b.eof),
                buf: arr(&a.buf, &b.buf),
            }),
            (Val::Lis(a), Val::Lis(b)) => Val::Lis(LisV {
                error: ite(&a.error, &b.error),
                port: ite(&a.port, &b.port),
            }),
            (Val::Loop(a), Val::Loop(b)) => Val::Loop(LoopV {
                error: ite(&a.error, &b.error),
                cap: ite(&a.cap, &b.cap),
                count: ite(&a.count, &b.count),
                last: ite(&a.last, &b.last),
                ev_slot: ite(&a.ev_slot, &b.ev_slot),
                ev_kind_: ite(&a.ev_kind_, &b.ev_kind_),
                exit: ite(&a.exit, &b.exit),
                kind: ite(&a.kind, &b.kind),
                eof: ite(&a.eof, &b.eof),
                write_open: ite(&a.write_open, &b.write_open),
                buf: arr(&a.buf, &b.buf),
                now: ite(&a.now, &b.now),
            }),
            (Val::PArgs(a), Val::PArgs(b)) => Val::PArgs(ite(a, b)),
            (Val::Unit, Val::Unit) => Val::Unit,
            _ => return Err("invalid conditional place value".into()),
        })
    }

    fn place_read(&mut self, place: &Place, st: &mut State) -> R<Val> {
        match place {
            Place::Root(name) => st
                .env
                .try_get(name)
                .cloned()
                .ok_or_else(|| format!("'{name}'")),
            Place::Field(base, field) => {
                let Val::Dt(value, ty) = self.place_read(base, st)? else {
                    return Err("field access on a non-struct place".into());
                };
                let idx = self.model.field_index_of(&ty, field, None)?;
                let accessor = &self.model.struct_info(&ty)?.accs[idx];
                let fty = &self.model.fields_of(&ty, None)?[idx].1;
                self.observe(st, &value, Some(&ty), false)?;
                let result = self.field_val(fty, accessor.apply1(&value), field)?;
                self.assume_str_utf8(st, &[], fty, &result);
                if let Val::Dt(value, ty) = &result {
                    self.observe(st, value, Some(ty), false)?;
                }
                Ok(result)
            }
            Place::Index(base, index) => {
                let base = self.place_read(base, st)?;
                let arr = base.try_arr()?;
                let ty = if arr.elem == Elem::Bool {
                    Ty::Bool
                } else {
                    arr.elem_ty()
                };
                Val::from_field(&ty, arr.a.select(index))
            }
            Place::If(cond, then, els) => {
                let a = self.place_read(then, st)?;
                let b = self.place_read(els, st)?;
                self.place_ite(cond, &a, &b)
            }
        }
    }

    fn place_write(&mut self, place: &Place, st: &mut State, value: Val) -> R<()> {
        match place {
            Place::Root(name) => st.env.set(
                name,
                match value {
                    Val::Arr(arr) => Val::Arr(arr.like(arr.a.clone(), arr.n.clone(), name)),
                    value => value,
                },
            ),
            Place::Field(base, field) => {
                let Val::Dt(current, ty) = self.place_read(base, st)? else {
                    return Err("field store on a non-struct place".into());
                };
                let rebuilt = self.try_rebuild_v(&ty, &current, &[field], &value, &mut st.pc)?;
                self.place_write(base, st, Val::Dt(rebuilt, ty))?;
            }
            Place::Index(base, index) => {
                let current = self.place_read(base, st)?;
                let arr = current.try_arr()?;
                let updated = arr.like(
                    arr.a.store(index, value.try_ast()?),
                    arr.n.clone(),
                    &arr.name,
                );
                self.place_write(base, st, Val::Arr(updated))?;
            }
            Place::If(cond, then, els) => {
                let root = then.root();
                let mut a = st.fork(None);
                let mut b = st.fork(None);
                self.place_write(then, &mut a, value.clone())?;
                self.place_write(els, &mut b, value)?;
                let base = st.pc.len();
                for (branch, guard) in [(a.pc, cond.clone()), (b.pc, cond.not())] {
                    for fact in &branch[base..] {
                        self.assume(st, std::slice::from_ref(&guard), fact.clone());
                    }
                }
                st.env.set(
                    root,
                    self.place_ite(cond, a.env.get(root), b.env.get(root))?,
                );
            }
        }
        Ok(())
    }

    fn place_bind(
        &mut self,
        expr: &Expr,
        st: &mut State,
        guard: &[Ast],
        binding: &ast::Let,
    ) -> R<Place> {
        Ok(match expr {
            Expr::Var(v) => Place::Root(v.name.clone()),
            Expr::FieldAccess(f) => Place::Field(
                Box::new(self.place_bind(&f.base, st, guard, binding)?),
                f.field.clone(),
            ),
            Expr::Index(i) => {
                let base = self.place_bind(&i.array, st, guard, binding)?;
                let index = self.ev0_ast(&i.index, st, guard, true)?;
                let array = self.place_read(&base, st)?;
                let bounds = self.z.and(&[index.ge_i(0), index.lt(&array.try_arr()?.n)]);
                self.prove_core(
                    st,
                    guard,
                    &bounds,
                    mk_pos(binding.line, binding.col),
                    "index_oob",
                    &format!("index in bounds for place binding {}", binding.name),
                    None,
                );
                Place::Index(Box::new(base), index)
            }
            Expr::Call(c) if ast::PlaceIf::matches(c) => {
                let cond = self.ev0_ast(&c.args[0], st, guard, true)?;
                let mut then_guard = guard.to_vec();
                then_guard.push(cond.clone());
                let mut else_guard = guard.to_vec();
                else_guard.push(cond.not());
                let then = self.place_bind(&c.args[1], st, &then_guard, binding)?;
                let els = self.place_bind(&c.args[2], st, &else_guard, binding)?;
                Place::If(cond, Box::new(then), Box::new(els))
            }
            _ => return Err("invalid place binding".into()),
        })
    }

    fn store(&mut self, st: &mut State, name: &str, mut value: Val, guard: &[Ast]) -> R<()> {
        // Keep the alias's local view in sync with its captured location. The checker
        // excludes overlapping stores while the view can still be read.
        let cond = (!guard.is_empty()).then(|| self.z.and(guard));
        if let Some(binding) = st.places.get(name).cloned() {
            if let Some(cond) = &cond {
                let mut branch = st.fork(None);
                self.place_write(&binding.place, &mut branch, value.clone())?;
                let root = binding.place.root();
                let updated = self.place_ite(cond, branch.env.get(root), st.env.get(root))?;
                for fact in &branch.pc[st.pc.len()..] {
                    self.assume(st, guard, fact.clone());
                }
                st.env.set(root, updated);
            } else {
                self.place_write(&binding.place, st, value.clone())?;
            }
        }
        if let Some(cond) = &cond {
            value = self.place_ite(cond, &value, st.env.get(name))?;
        }
        st.env.set(name, value);
        Ok(())
    }

    /// Recognize either a direct Vec length or a String length defined by
    /// an unconditional equality. Check the entire term by structural identity.
    fn literal_growth(old: &Ast, new: &Ast, facts: &[Ast]) -> Option<i64> {
        if old.same(new) {
            return Some(0);
        }
        let delta = |sum: &Ast| {
            let k = sum
                .children()
                .last()?
                .numeral_string()?
                .parse::<i64>()
                .ok()?;
            (k >= 0 && sum.same(&old.add_i(k))).then_some(k)
        };
        delta(new).or_else(|| {
            facts.iter().find_map(|p| {
                let args = p.children();
                let rhs = args.get(1)?;
                if !args[0].same(new) {
                    return None;
                }
                let k = delta(rhs)?;
                p.same(&new.eq(rhs)).then_some(k)
            })
        })
    }

    /// Share the continuation of a sequence of buffer updates. A fresh selector
    /// chooses one *surviving* exit, including its entire path suffix. Tests need
    /// not be disjoint or exhaustive (an arm may return, break or branch again).
    /// The same selector chooses all the live values, including array contents.
    fn join_buffers(&mut self, mut base: State, exits: &[State]) -> Option<State> {
        let prefix = base.pc.len();
        if exits.len() < 2
            || exits.iter().any(|s| {
                s.pc.len() < prefix
                    || !base.pc.iter().zip(&s.pc).all(|(a, b)| a.same(b))
                    || s.rev_scoped.keys().ne(base.rev_scoped.keys())
                    || base.rev_scoped.iter().any(|(name, (scope, ids))| {
                        let (other, suffix) = &s.rev_scoped[name];
                        scope != other || !suffix.starts_with(ids)
                    })
            })
        {
            return None;
        }
        // Keep only the incoming observation and let caches. Facts first seen
        // on one exit are guarded, so they cannot suppress later observations.
        let mut changed = false;
        // Bindings are ordered. Check the shared prefix once instead of
        // searching each exit's environment for every live variable.
        for (i, (name, v)) in base.env.0.iter().enumerate() {
            for s in exits {
                let (key, value) = s.env.0.get(i)?;
                if key != name {
                    return None;
                }
                match (v, value) {
                    (Val::Arr(a), Val::Arr(b))
                        if a.elem == b.elem && a.ety == b.ety && a.fix == b.fix =>
                    {
                        changed |= !a.a.same(&b.a) || !a.n.same(&b.n);
                    }
                    (Val::Map(a), Val::Map(b)) if a.kty == b.kty && a.vty == b.vty => {
                        changed |= !a.a.same(&b.a) || !a.d.same(&b.d) || !a.n.same(&b.n);
                    }
                    (Val::Int(_), Val::Int(_))
                    | (Val::Bool(_), Val::Bool(_))
                    | (Val::Unit, Val::Unit)
                    | (Val::Fp(_), Val::Fp(_))
                    | (Val::File(_), Val::File(_))
                    | (Val::Proc(_), Val::Proc(_))
                    | (Val::Sock(_), Val::Sock(_))
                    | (Val::Lis(_), Val::Lis(_))
                    | (Val::Loop(_), Val::Loop(_))
                    | (Val::PArgs(_), Val::PArgs(_)) => {}
                    (Val::Dt(_, a), Val::Dt(_, b)) if a == b => {}
                    _ => return None,
                }
            }
        }
        if !changed {
            return None;
        }
        let choice = self.z.fresh_int_const("exit");
        let guards: Vec<_> = (0..exits.len())
            .map(|i| choice.eq(&self.z.int(i as i64)))
            .collect();
        base.pc.push(self.z.or(&guards));
        // Preserve conditional reveals for future calls, and branch-local
        // occurrences for later reveals, under the same exit selectors.
        let incoming_apps = base.apps.len();
        let incoming_scopes = base.rev_scoped.clone();
        let mut names = BTreeSet::new();
        for s in exits {
            if !Rc::ptr_eq(&s.rev, &base.rev) || !Rc::ptr_eq(&s.rev_when, &base.rev_when) {
                names.extend(
                    s.rev
                        .iter()
                        .chain(s.rev_when.keys())
                        .filter(|name| !base.rev.contains(*name)),
                );
            }
        }
        for name in names {
            if exits.iter().all(|s| s.rev.contains(name)) {
                Rc::make_mut(&mut base.rev).insert(name.clone());
                Rc::make_mut(&mut base.rev_when).remove(name);
            } else {
                let active: Vec<_> = exits
                    .iter()
                    .zip(&guards)
                    .filter_map(|(s, guard)| {
                        if s.rev.contains(name) {
                            Some(guard.clone())
                        } else {
                            s.rev_when
                                .get(name)
                                .map(|p| self.z.and(&[guard.clone(), p.clone()]))
                        }
                    })
                    .collect();
                Rc::make_mut(&mut base.rev_when).insert(name.clone(), self.z.or(&active));
            }
        }
        for (s, guard) in exits.iter().zip(&guards) {
            for (name, app, args, path, qs) in &s.apps[incoming_apps..] {
                if base.rev.contains(name) && !base.rev_scoped.contains_key(name) {
                    continue;
                }
                let mut path = path.clone();
                path.push(guard.clone());
                let key = (app.id(), path.iter().map(Ast::id).collect());
                if Rc::make_mut(&mut base.app_ids).insert(key) {
                    Rc::make_mut(&mut base.apps).push((
                        name.clone(),
                        app.clone(),
                        args.clone(),
                        path,
                        qs.clone(),
                    ));
                }
            }
            let mut guarded = HashMap::new();
            for p in &s.pc[prefix..] {
                let fact = guard.implies(p);
                if self.utf8_reads.contains(&p.id()) {
                    self.utf8_reads.insert(fact.id());
                }
                if self.copy_facts.contains(&p.id()) {
                    self.copy_facts.insert(fact.id());
                }
                if !incoming_scopes.is_empty() {
                    guarded.insert(p.id(), fact.id());
                }
                if s.unscoped.contains(&p.id()) {
                    Rc::make_mut(&mut base.unscoped).insert(fact.id());
                }
                base.pc.push(fact);
            }
            // Preserve multiplicity. An assertion identical to a scoped
            // definition has its own occurrence and survives the block.
            for (name, (_, ids)) in s.rev_scoped.iter() {
                let extra = &ids[incoming_scopes[name].1.len()..];
                if !extra.is_empty() {
                    let dst = &mut Rc::make_mut(&mut base.rev_scoped).get_mut(name)?.1;
                    dst.extend(extra.iter().filter_map(|id| guarded.get(id).copied()));
                }
            }
        }
        for (i, (_, v)) in base.env.0.iter_mut().enumerate() {
            let mut merged = exits.last()?.env.0[i].1.clone();
            for (s, guard) in exits.iter().zip(&guards).rev().skip(1) {
                merged = self.place_ite(guard, &s.env.0[i].1, &merged).ok()?;
            }
            if let (Val::Arr(old), Val::Arr(new)) = (&*v, &mut merged) {
                if !old.n.same(&new.n) {
                    let len = self.z.fresh_int_const("joined_len");
                    base.pc.push(len.eq(&new.n));
                    // Give linear arithmetic a bound without forcing a case
                    // split on every preceding optional literal append.
                    let growth = exits.iter().try_fold(0, |max, s| {
                        let n = &s.env.0[i].1.try_arr().ok()?.n;
                        let delta = Self::literal_growth(&old.n, n, &s.pc[prefix..])?;
                        Some(max.max(delta))
                    });
                    if let Some(max) = growth {
                        base.pc.push(len.le(&old.n.add_i(max)));
                    }
                    new.n = len;
                }
                // Closed view lists use one prefix-sum function per array
                // term. Relate the joined function to the selected arm at
                // every index, including subsequent reads of older prefixes.
                if !old.a.same(&new.a) && exits.iter().any(|s| {
                    matches!(&s.env.0[i].1, Val::Arr(a) if self.view_term_sums.contains_key(&a.a.id()))
                }) {
                    let k = self.z.fresh_int_const("prefix");
                    let sum = self.view_sum(new, &k).ok()?;
                    for (s, guard) in exits.iter().zip(&guards) {
                        let arm = s.env.0[i].1.try_arr().ok()?;
                        let eq = sum.eq(&self.view_sum(arm, &k).ok()?);
                        base.pc.push(guard.implies(&self.z.forall(std::slice::from_ref(&k), &eq, std::slice::from_ref(&sum))));
                    }
                }
            }
            *v = merged;
        }
        Some(base)
    }

    /// Execute a block and discard its local place bindings and width metadata on scope exit.
    pub(crate) fn exec_block(&mut self, stmts: &[Stmt], st: State) -> R<Vec<State>> {
        // Keep small forks separate. Four binary branches already duplicate
        // the tail sixteen times, outweighing the cost of conditional terms.
        let branch = |s: &Stmt| matches!(s, Stmt::If(_) | Stmt::Match(_));
        let join = stmts.iter().filter(|s| branch(s)).nth(3).is_some();
        let outer_places = st.places.clone();
        let outer_widths = st.narrow_bindings.clone();
        let mut states = vec![st];
        for stmt in stmts {
            // STAGE1 B2: on budget exhaustion or timeout, Python escapes from here via an exception.
            if self.probe_aborted() {
                return Ok(Vec::new());
            }
            let mut nxt: Vec<State> = Vec::new();
            for cur in states {
                if join && branch(stmt) {
                    let outer = std::mem::replace(&mut self.joining, true);
                    let exits = self.exec(stmt, cur.clone());
                    self.joining = outer;
                    let exits = exits?;
                    if let Some(merged) = self.join_buffers(cur, &exits) {
                        nxt.push(merged);
                    } else {
                        nxt.extend(exits);
                    }
                } else {
                    nxt.extend(self.exec(stmt, cur)?);
                }
            }
            states = nxt;
            if states.is_empty() {
                break;
            }
        }
        for state in &mut states {
            state.places = outer_places.clone();
            state.narrow_bindings = outer_widths.clone();
        }
        Ok(states)
    }

    /// Let / Assign (lines 711-717).
    fn exec_bind(&mut self, name: &str, value: &Expr, mut st: State) -> R<Vec<State>> {
        let v = self.ev0(value, &mut st, &[], true)?;
        let v = match v {
            Val::Arr(a) => Val::Arr(a.like(a.a.clone(), a.n.clone(), name)),
            other => other,
        };
        self.store(&mut st, name, v, &[])?;
        Ok(vec![st])
    }

    /// verify.py `exec` (line 710).
    fn exec(&mut self, stmt: &Stmt, mut st: State) -> R<Vec<State>> {
        if self.probe_aborted() {
            return Ok(Vec::new());
        }
        let model: &'a Model = self.model;
        let spos = stmt_pos(stmt);
        match stmt {
            Stmt::Let(s) if s.is_place() => {
                let Expr::InoutArg(arg) = &s.value else {
                    unreachable!()
                };
                let place = self.place_bind(&arg.expr, &mut st, &[], s)?;
                let value = match self.place_read(&place, &mut st)? {
                    Val::Arr(arr) => Val::Arr(arr.like(arr.a.clone(), arr.n.clone(), &s.name)),
                    value => value,
                };
                let ty = Ty::from_name(&s.ty);
                if intwidth::of(ty.name()).is_some() {
                    if let Some(w) = self.try_wf(&ty, value.try_ast()?)? {
                        st.pc.push(w);
                    }
                }
                st.env.set(&s.name, value);
                let order = st.places.len();
                std::rc::Rc::make_mut(&mut st.places).insert(
                    s.name.clone(),
                    std::rc::Rc::new(LivePlace {
                        name: s.name.clone(),
                        place,
                        order,
                        ty,
                    }),
                );
                Ok(vec![st])
            }
            Stmt::Let(s) if !s.mutable && intwidth::of(&s.ty).is_some() => {
                // SD-LANG-21 (SD25-G2, R-8-3): the local stays the expanded term (every query is unchanged); an
                // arithmetic value is also remembered with a named constant for the retry of a query the solver gives
                // up on (`State.lets`). The name carries its place in that list, never a context-wide id (R-8-2).
                st.record_binding_type(&s.name, &s.ty);
                self.in_ghost = s.ghost;
                let out = self.exec_bind(&s.name, &s.value, st);
                self.in_ghost = false;
                let mut out = out?;
                for st in out.iter_mut() {
                    if let Some(Val::Int(a)) = st.env.try_get(&s.name) {
                        if a.decl_name()
                            .is_some_and(|d| matches!(d.as_str(), "+" | "-" | "*" | "div" | "mod"))
                        {
                            let c = self
                                .z
                                .int_const(&format!("{}!let{}", s.name, st.lets.len()));
                            let a = a.clone();
                            std::rc::Rc::make_mut(&mut st.lets).push((a, c));
                        }
                    }
                }
                Ok(out)
            }
            Stmt::Let(s) => {
                st.record_binding_type(&s.name, &s.ty);
                self.in_ghost = s.ghost;
                let out = self.exec_bind(&s.name, &s.value, st);
                self.in_ghost = false;
                out
            }
            Stmt::Assign(s) => {
                let scratch = matches!(&s.value, Expr::Call(c) if c.name == "resize"
                    && self.program.funcs.get(self.fname.as_str()).is_some_and(|f| f.resize_scratch(&s.name, &c.args)));
                self.scratch_resize = scratch.then(|| pos(&s.value));
                let out = self.exec_bind(&s.name, &s.value, st);
                self.scratch_resize = None;
                out
            }
            Stmt::IndexAssign(s) if !s.fields.is_empty() => {
                // LG4: `p.a.b[i] = e`: the field array is read with the ordinary field read (an Arr from the Buf field);
                // index, then value, in the state before the write; same obligations as `x[i] = v`
                let root = st
                    .env
                    .try_get(&s.name)
                    .ok_or_else(|| format!("'{}'", s.name))?
                    .clone();
                let Val::Dt(root_ast, root_ty) = root.clone() else {
                    return Err(format!(
                        "element store through '{}' which is not a struct value",
                        s.name
                    ));
                };
                let mut cur = root;
                for field in &s.fields {
                    let Val::Dt(va, sty) = cur else {
                        return Err("element store through a non-struct value".to_string());
                    };
                    let sf = model.struct_info(&sty)?;
                    let idx = model.field_index_of(&sty, field, None)?;
                    let fty = &model.fields_of(&sty, None)?[idx].1;
                    self.observe(&mut st, &va, Some(&sty), false)?;
                    cur = self.field_val(fty, sf.accs[idx].apply1(&va), field)?;
                }
                let arr = cur.try_arr()?.clone();
                let place = format!("{}.{}", s.name, s.fields.join("."));
                let i = self.ev0_ast(&s.index, &mut st, &[], true)?;
                let value = self.ev0(&s.value, &mut st, &[], true)?;
                let v = self.field_put(&arr.elem_ty(), &value, &mut st.pc)?;
                let ob = self.z.and(&[i.ge_i(0), i.lt(&arr.n)]);
                self.prove_core(
                    &st,
                    &[],
                    &ob,
                    spos,
                    "index_oob",
                    &format!("index in bounds for {}[...] =", place),
                    None,
                );
                if arr.elem.narrow_width().is_some() {
                    self.prove_elem_range(
                        &st,
                        &[],
                        spos,
                        arr.elem,
                        &v,
                        &format!("for {}[...] =", place),
                    );
                }
                if let Some((lo, hi, what)) = &s.elem_refine {
                    let lo: i64 = lo
                        .parse()
                        .map_err(|_| format!("refinement bound '{}'", lo))?;
                    let hi: i64 = hi
                        .parse()
                        .map_err(|_| format!("refinement bound '{}'", hi))?;
                    let ob = self.z.and(&[v.ge_i(lo), v.le_i(hi)]);
                    self.prove_core(
                        &st,
                        &[],
                        &ob,
                        spos,
                        "refinement_assign",
                        what.as_str(),
                        Some(what.as_str()),
                    );
                }
                let last = s.fields.last().map(|f| f.as_str()).unwrap_or("");
                let new = Val::Arr(arr.like(arr.a.store(&i, &v), arr.n.clone(), last));
                let path: Vec<&str> = s.fields.iter().map(|f| f.as_str()).collect();
                let rebuilt = self.try_rebuild_v(&root_ty, &root_ast, &path, &new, &mut st.pc)?;
                self.store(&mut st, &s.name, Val::Dt(rebuilt, root_ty), &[])?;
                Ok(vec![st])
            }
            Stmt::IndexAssign(s) => {
                let arr = st
                    .env
                    .try_get(&s.name)
                    .ok_or_else(|| format!("'{}'", s.name))?
                    .try_arr()?
                    .clone();
                let i = self.ev0_ast(&s.index, &mut st, &[], true)?;
                let value = self.ev0(&s.value, &mut st, &[], true)?;
                let v = self.field_put(&arr.elem_ty(), &value, &mut st.pc)?;
                let ob = self.z.and(&[i.ge_i(0), i.lt(&arr.n)]);
                self.prove_core(
                    &st,
                    &[],
                    &ob,
                    spos,
                    "index_oob",
                    &format!("index in bounds for {}[...] =", s.name),
                    None,
                );
                if arr.elem.narrow_width().is_some() {
                    self.prove_elem_range(
                        &st,
                        &[],
                        spos,
                        arr.elem,
                        &v,
                        &format!("for {}[...] =", s.name),
                    );
                }
                if let Some((lo, hi, what)) = &s.elem_refine {
                    // refine.rs: one range obligation on the stored value (already computed). No domain check, re-evaluation or forall, and it is not assumed afterwards.
                    let lo: i64 = lo
                        .parse()
                        .map_err(|_| format!("refinement bound '{}'", lo))?;
                    let hi: i64 = hi
                        .parse()
                        .map_err(|_| format!("refinement bound '{}'", hi))?;
                    let ob = self.z.and(&[v.ge_i(lo), v.le_i(hi)]);
                    self.prove_core(
                        &st,
                        &[],
                        &ob,
                        spos,
                        "refinement_assign",
                        what.as_str(),
                        Some(what.as_str()),
                    );
                }
                self.store(
                    &mut st,
                    &s.name,
                    Val::Arr(arr.like(arr.a.store(&i, &v), arr.n.clone(), &s.name)),
                    &[],
                )?;
                Ok(vec![st])
            }
            Stmt::If(s) => {
                let c = self.ev0_ast(&s.cond, &mut st, &[], true)?;
                let mut out = self.exec_block(&s.then, st.fork(Some(c.clone())))?;
                out.extend(self.exec_block(&s.els, st.fork(Some(c.not())))?);
                Ok(out)
            }
            Stmt::Match(s) => {
                let mut collection_update = None;
                let sv = if let Expr::Call(call) = &s.scrutinee {
                    if matches!(call.name.as_str(), "map_get_mut" | "vec_at_mut")
                        && !self.program.funcs.contains_key(&call.name)
                    {
                        let Expr::InoutArg(arg) = &call.args[0] else {
                            return Err("missing inout place".into());
                        };
                        let env = st.env.clone();
                        let (collection, key, value) =
                            self.mut_accessor(call, &mut st, &[], true, &env)?;
                        collection_update = Some((arg.expr.as_ref(), collection, key));
                        value
                    } else {
                        self.ev0(&s.scrutinee, &mut st, &[], true)?
                    }
                } else {
                    self.ev0(&s.scrutinee, &mut st, &[], true)?
                };
                let v = sv.try_ast()?.clone();
                let outer: HashSet<String> = st.env.0.iter().map(|(k, _)| k.clone()).collect();
                let mut out: Vec<State> = Vec::new();
                // G3: the scrutinee's complete (possibly generic) type
                let sty: Option<Ty> = match &sv {
                    Val::Dt(_, t) => Some(t.clone()),
                    _ => None,
                };
                if model.is_g9() {
                    self.observe(&mut st, &v, sty.as_ref(), false)?; // G9 A1: one-step facts of the matched value
                }
                let while_head = self
                    .while_heads
                    .get(&(s as *const ast::Match as usize))
                    .cloned();
                for (arm_no, a) in s.arms.iter().enumerate() {
                    let (cond, vals, ftys) =
                        self.arm_test(a.enum_name.as_deref(), &a.ctor, &v, sty.as_ref())?;
                    let mut b = st.fork(Some(cond));
                    for ((name, val), fty) in a.binders.iter().zip(vals.iter()).zip(ftys.iter()) {
                        // R-6p-23: a narrow binder (`Some(n)` of Option<u64>, vec_at_mut::<u32>) keeps its width when a
                        // loop havocs it; any other binder shadows an outer narrow name
                        b.record_binding_type(name, fty.name());
                        if model.is_g9() {
                            // G9 A1: buffer payloads become Arr views; nominal payloads are observed
                            let vv = self.field_val(fty, val.clone(), name)?;
                            if let Val::Dt(da, dt) = &vv {
                                self.observe(&mut b, da, Some(dt), false)?;
                            }
                            b.env.set(name, vv.clone());
                            if let Some(w) = self.wf_of_val(fty, &vv)? {
                                b.pc.push(w);
                            }
                            continue;
                        }
                        b.env.set(name, self.field_val(fty, val.clone(), name)?);
                        if let Some(w) = self.wf_field(fty, val)? {
                            b.pc.push(w);
                        }
                    }
                    if let (0, Some((d0, dpos))) = (arm_no, &while_head) {
                        // P8b: the `while let` head matched, so this iteration runs (see `loop_`)
                        self.prove_core(
                            &b,
                            &[],
                            &d0.ge_i(0),
                            *dpos,
                            "decreases_nonneg",
                            "decreases >= 0",
                            None,
                        );
                        self.spend(&mut b, &[], self.z.int(1));
                    }
                    let arm_update = match (&collection_update, a.binders.first()) {
                        (Some((place, before, key)), Some(name)) => Some(WriteBack::Collection(
                            (*place).clone(),
                            before.clone(),
                            key.clone(),
                            name.clone(),
                        )),
                        (None, Some(name)) if s.mutable_option => {
                            let Expr::Var(root) = &s.scrutinee else {
                                return Err("missing option place".into());
                            };
                            Some(WriteBack::SomeRecord(
                                root.name.clone(),
                                sty.clone().unwrap(),
                                name.clone(),
                            ))
                        }
                        (None, Some(_)) if s.borrow && a.enum_name.is_some() => {
                            // Preserve the original projections of all unborrowed siblings.
                            let lent: Vec<_> = a
                                .binders
                                .iter()
                                .zip(&ftys)
                                .enumerate()
                                .filter(|(_, (_, t))| {
                                    pruv_core::check::mutable_variant_vector(
                                        s,
                                        a,
                                        &t.to_gtype().to_key(),
                                    )
                                })
                                .map(|(i, (name, t))| (i, name.clone(), t.clone()))
                                .collect();
                            if lent.is_empty() {
                                None
                            } else {
                                let Expr::Var(root) = &s.scrutinee else {
                                    return Err("missing element place".into());
                                };
                                Some(WriteBack::Variant(
                                    root.name.clone(),
                                    sty.clone().unwrap(),
                                    a.ctor.clone(),
                                    vals,
                                    lent,
                                ))
                            }
                        }
                        _ => None,
                    };
                    let pushed = arm_update.is_some();
                    if let Some(u) = arm_update {
                        self.mut_arms.push(u);
                    }
                    let ends = self.exec_block(&a.body, b);
                    let arm_update = if pushed { self.mut_arms.pop() } else { None };
                    for mut end in ends? {
                        if let Some(update) = &arm_update {
                            self.write_back(&mut end, update)?;
                        }
                        // The binder and the arm's local variables end with the arm; only updates to outer variables remain
                        let drop_keys: Vec<String> = end
                            .env
                            .0
                            .iter()
                            .filter(|(k, _)| !outer.contains(k))
                            .map(|(k, _)| k.clone())
                            .collect();
                        for k in drop_keys {
                            end.env.remove(&k);
                        }
                        out.push(end);
                    }
                }
                Ok(out)
            }
            Stmt::FieldAssign(s) => {
                // right-hand side first, in the state before storing (G9 A1: an environment value, an Arr for a buffer field)
                let v = self.ev0(&s.value, &mut st, &[], true)?;
                let (root, ty) = match st.env.try_get(&s.name) {
                    Some(Val::Dt(r, t)) => (r.clone(), t.clone()),
                    _ => {
                        return Err(format!(
                            "field assignment on '{}' which is not a struct value",
                            s.name
                        ))
                    }
                };
                let path: Vec<&str> = s.fields.iter().map(|f| f.as_str()).collect();
                let new = self.try_rebuild_v(&ty, &root, &path, &v, &mut st.pc)?;
                self.store(&mut st, &s.name, Val::Dt(new, ty), &[])?;
                Ok(vec![st])
            }
            Stmt::Return(s) => {
                let v = match &s.value {
                    Some(e) => Some(self.ev0(e, &mut st, &[], true)?),
                    None => None,
                };
                // LG15 (LG-4zb-RA): the borrowed elements go back into their collections before the caller sees them
                let arms = self.mut_arms.clone();
                for update in arms.iter().rev() {
                    self.write_back(&mut st, update)?;
                }
                self.ensures_ok(&mut st, v, spos)?;
                Ok(Vec::new())
            }
            Stmt::Assert(s) if s.reveal.is_some() => {
                // P13o: proof-only, no query
                Ok(vec![self.reveal(
                    &s.reveal.as_ref().unwrap().0,
                    &st,
                    s.reveal_scope,
                )?])
            }
            Stmt::Assert(s) if s.reveal_scope.is_some() => {
                // R-6o-8: the end of a `reveal .. in { }` block
                Ok(vec![self.unreveal(s.reveal_scope.unwrap(), &st)])
            }
            Stmt::Assert(s) => {
                let ob = self.check_assert(s, &mut st)?;
                Ok(vec![st.fork(Some(ob))])
            }
            Stmt::Par(p) => Ok(vec![self.par(p, &st)?]),
            Stmt::ExprStmt(s) => {
                self.ev0(&s.expr, &mut st, &[], true)?;
                Ok(vec![st])
            }
            Stmt::While(w) => self.loop_(Loop::While(w), &mut st),
            Stmt::Break(j) | Stmt::Continue(j) => {
                // P5: the state at the jump flows to its loop (the checker resolved the target, so it exists).
                let k = self
                    .jumps
                    .iter()
                    .rposition(|f| j.label.is_none() || f.0 == j.label)
                    .ok_or_else(|| "break/continue outside a loop".to_string())?;
                // R-6o-8: the jump leaves every `reveal .. in { }` block opened inside the target loop's body
                let open: BTreeSet<(i64, i64)> =
                    st.rev_scoped.values().map(|(sc, _)| *sc).collect();
                for sc in open.difference(&self.jump_scopes[k]) {
                    st = self.unreveal(*sc, &st);
                }
                let frame = &mut self.jumps[k];
                if matches!(stmt, Stmt::Break(_)) {
                    frame.1.push(st)
                } else {
                    frame.2.push(st)
                }
                Ok(Vec::new())
            }
            Stmt::ForMap(w) => {
                // A consumed map has no live place to frame across sibling writes.
                if matches!(w.place, Expr::Move(_)) {
                    return self.loop_(Loop::Map(w), &mut st);
                }
                self.iter_places.push(w.place.clone());
                let result = self.loop_(Loop::Map(w), &mut st);
                self.iter_places.pop();
                result
            }
        }
    }

    /// Loop start state: havoc the assigned variables and assume each invariant's domain (variant) and value.
    fn loop_assume_invariants(&mut self, invs: &[InvRef<'_>], h: &mut State) -> R<()> {
        for &(_cid, inv, _text) in invs {
            let envh = h.env.clone();
            if let Some(d) = self.dom(inv, h, &[], &envh, PKind::Variant)? {
                h.pc.push(d);
            }
            let v = self.ev0_ast(inv, h, &[], false)?;
            h.pc.push(v);
        }
        Ok(())
    }

    /// SD47-R27-4 (SPEC R-7-8): adds to `out` the atoms of field path `path` of a struct value (`h.pl` ->
    /// `(Held.pl h)`). A value built by field updates (`Held(turns', (Held.pl h), ...)`, possibly under `ite`) gives the
    /// atoms of the selected constructor arguments and of the `ite` conditions, not of the sibling fields
    /// (`Ast::proj_alts`). Returns false for the empty path or when the value is not a struct along the path or
    /// resolves to too many alternatives (the caller then takes the whole value).
    fn path_atoms(&self, v: &Val, path: &[String], out: &mut HashSet<Vec<u32>>) -> bool {
        let (Val::Dt(a, ty), false) = (v, path.is_empty()) else {
            return false;
        };
        let (mut terms, mut ty, mut conds) = (vec![a.clone()], ty.clone(), Vec::new());
        for field in path {
            let Ok(sf) = self.model.struct_info(&ty) else {
                return false;
            };
            let Ok(idx) = self.model.field_index_of(&ty, field, None) else {
                return false;
            };
            let Some(fty) = self
                .model
                .fields_of(&ty, None)
                .ok()
                .and_then(|fs| fs.get(idx).map(|f| f.1.clone()))
            else {
                return false;
            };
            let Some(acc) = sf.accs.get(idx) else {
                return false;
            };
            let mut next = Vec::new();
            for t in &terms {
                let Some(alts) = acc.apply1(t).proj_alts(&mut conds, 64) else {
                    return false;
                };
                next.extend(alts);
            }
            terms = next;
            ty = fty;
        }
        for t in terms.iter().chain(&conds) {
            t.user_atoms(out);
        }
        true
    }

    /// SD47-R27-2 (SPEC R-7-8): a while loop's iteration state keeps out the inherited quantified path facts that
    /// share no atom (constant or field projection chain, `Ast::user_atoms`; shared = one is a prefix of the other)
    /// with any variable the loop reads or writes (condition, invariants with frame and inferred
    /// clauses, decreases, body; a place binding counts its root). SD47-R27-4: a variable the loop names only through
    /// field selections (`h.pl`) relates through the atoms of those fields (`path_atoms`), any other use through the
    /// whole value, and a related conjunction keeps only its related conjuncts. Dropping an assumption only weakens the iteration
    /// VCs, so it is sound; the state after the loop is rebuilt from `st` and break states get the facts back.
    /// Returns the dropped facts. Nothing is dropped when a named value has a shape whose constants are not listed.
    fn prune_unrelated(
        &self,
        w: &ast::While,
        invs: &[InvRef<'_>],
        st: &State,
        b: &mut State,
    ) -> Vec<Ast> {
        fn val_consts(v: &Val, out: &mut HashSet<Vec<u32>>) -> bool {
            match v {
                Val::Int(a) | Val::Bool(a) | Val::Fp(a) | Val::Dt(a, _) | Val::PArgs(a) => {
                    a.user_atoms(out);
                }
                Val::Arr(a) => {
                    a.a.user_atoms(out);
                    a.n.user_atoms(out);
                }
                Val::Map(m) => {
                    m.d.user_atoms(out);
                    m.a.user_atoms(out);
                    m.n.user_atoms(out);
                }
                Val::Unit => {}
                _ => return false,
            }
            true
        }
        fn place_consts(p: &Place, out: &mut HashSet<Vec<u32>>) {
            match p {
                Place::Root(_) => {}
                Place::Field(base, _) => place_consts(base, out),
                Place::Index(base, i) => {
                    i.user_atoms(out);
                    place_consts(base, out);
                }
                Place::If(c, x, y) => {
                    c.user_atoms(out);
                    place_consts(x, out);
                    place_consts(y, out);
                }
            }
        }
        let mut used = BTreeSet::new();
        expr_names(&w.cond, &mut used);
        for &(_, inv, _) in invs {
            expr_names(inv, &mut used);
        }
        expr_names(&w.decreases, &mut used);
        block_names(&w.body, &mut used);
        if self.has_cost() {
            used.insert(("spent".to_string(), Vec::new()));
        }
        let mut rel: HashSet<Vec<u32>> = HashSet::new();
        let mut roots = BTreeSet::new();
        for (n, path) in std::mem::take(&mut used) {
            let mut bound = false;
            for places in [&st.places, &b.places] {
                if let Some(p) = places.get(&n) {
                    place_consts(&p.place, &mut rel);
                    roots.insert(p.place.root().to_string());
                    bound = true;
                }
            }
            // a place binding is related whole, like its root
            used.insert(if bound { (n, Vec::new()) } else { (n, path) });
        }
        used.extend(roots.into_iter().map(|r| (r, Vec::new())));
        for (n, path) in &used {
            for v in [b.env.try_get(n), st.env.try_get(n), self.snap.try_get(n)]
                .into_iter()
                .flatten()
            {
                // a field path relates through the projection term of that field (`h.pl` -> `(Held.pl h)`), so facts
                // about sibling fields (`h.turns`) stay unrelated; a whole use relates through every atom of the value
                if !self.path_atoms(v, path, &mut rel) && !val_consts(v, &mut rel) {
                    return Vec::new();
                }
            }
        }
        // An atom of a fact relates to an atom of the loop when one is a prefix of the other (`h` relates to `h.pl`,
        // `h.turns` does not relate to `h.pl`).
        let pref: HashSet<&[u32]> = rel
            .iter()
            .flat_map(|a| (1..=a.len()).map(move |k| &a[..k]))
            .collect();
        let related = |f: &Ast| {
            let mut cs = HashSet::new();
            !f.user_atoms(&mut cs)
                || cs.is_empty()
                || cs.iter().any(|a| {
                    pref.contains(a.as_slice()) || (1..a.len()).any(|k| rel.contains(&a[..k]))
                })
        };
        // A conjunction is judged per conjunct (a struct predicate `ok(h)` unfolds to facts over each field), so the
        // `h.turns` conjuncts drop while the `h.pl` conjuncts stay.
        fn conjuncts(f: &Ast, out: &mut Vec<Ast>) {
            if f.is_app() && f.decl_name().as_deref() == Some("and") {
                for c in f.children() {
                    conjuncts(&c, out);
                }
            } else {
                out.push(f.clone());
            }
        }
        let mut dropped = Vec::new();
        let mut kept = Vec::new();
        for f in std::mem::take(&mut b.pc) {
            if related(&f) {
                let mut cs = Vec::new();
                conjuncts(&f, &mut cs);
                if cs.len() < 2 || cs.iter().all(|c| related(c)) {
                    kept.push(f);
                    continue;
                }
                for c in cs {
                    if related(&c) {
                        kept.push(c)
                    } else {
                        dropped.push(c)
                    }
                }
            } else {
                dropped.push(f);
            }
        }
        b.pc = kept;
        dropped
    }

    /// verify.py `loop` (line 786).
    fn loop_(&mut self, head: Loop<'_>, st: &mut State) -> R<Vec<State>> {
        if self.probe_aborted() {
            return Ok(Vec::new());
        }
        let (invariants, body) = match head {
            Loop::While(w) => (&w.invariants, &w.body),
            Loop::Map(w) => (&w.invariants, &w.body),
        };
        // Append inferred candidates after the written invariants of a while loop.
        let (frame_here, extra_here) = match head {
            Loop::While(w) if !self.extra.is_empty() || !self.frame.is_empty() => {
                let n = self
                    .loop_no
                    .get(&(w as *const ast::While as usize))
                    .ok_or_else(|| "loop number not found".to_string())?;
                (self.frame.get(n).cloned(), self.extra.get(n).cloned())
            }
            _ => (None, None),
        };
        let frame_here = frame_here.unwrap_or_default();
        let extra_here = extra_here.unwrap_or_default();
        let mut invs: Vec<InvRef<'_>> = invariants.iter().map(|i| (None, i, None)).collect();
        // LG31: the automatic frame clauses come after the written invariants and before the inferred candidates
        for (id, e, t) in frame_here.iter() {
            invs.push((Some(id.as_str()), e, Some(t.as_str())));
        }
        for (id, e, t) in extra_here.iter() {
            invs.push((Some(id.as_str()), e, Some(t.as_str())));
        }
        let mut prev: Vec<Ast> = Vec::new(); // invariants in order: an earlier one (proved here) can justify lookups in a later one
        for &(cid, inv, text) in &invs {
            let (w_dom, w_ob) = inv_what(cid, text, "entry");
            let ds = self.check_dom_cand(st, &prev, inv, pos(inv), &w_dom, None, cid)?;
            prev.extend(ds);
            let ob = self.ev0_ast(inv, st, &[], false)?;
            self.prove_core_cand(&st, &[], &ob, pos(inv), "invariant_entry", &w_ob, cid, cid);
            prev.push(ob);
        }
        let mut names: BTreeSet<String> = BTreeSet::new();
        assigned(body, &mut names);
        if self.has_cost() {
            names.insert("spent".to_string());
        }
        // G5 A1 (5.3): inout writes keep the loop-head length unless the
        // body can replace the whole array or call a resizing helper.
        // Without inout, calls = {} and snap = {}: names/keep (and the SMT) are exactly the old ones.
        let mut calls: BTreeSet<String> = BTreeSet::new();
        call_writes(body, &mut calls, &|call, _| {
            !matches!(call.name.as_str(), "vec_reserve" | "arr_reserve")
        });
        // Translate writes through aliases, including bindings declared during the loop.
        let mut aliases = HashMap::<String, BTreeSet<(String, bool)>>::new();
        for binding in st.places.values() {
            aliases
                .entry(binding.name.clone())
                .or_default()
                .insert((binding.place.root().to_string(), binding.place.is_whole()));
        }
        place_aliases(body, &mut aliases);
        let alias_writes: Vec<_> = names
            .union(&calls)
            .filter_map(|name| aliases.get(name))
            .flatten()
            .map(|(root, _)| root.clone())
            .collect();
        calls.extend(alias_writes);
        names.extend(calls.iter().cloned());
        let mut keep: BTreeSet<String> = BTreeSet::new();
        if !calls.is_empty() || !self.snap.0.is_empty() {
            let mut whole = BTreeSet::new();
            whole_assigned(body, &mut whole);
            call_writes(body, &mut whole, &|call, i| {
                pruv_core::check::vec_resize_builtin(&call.name)
                    && call.name != "vec_reverse"
                    && !pruv_core::foreign::is_vec_sort(&call.name)
                    && !self.program.funcs.contains_key(&call.name)
                    || (matches!(call.name.as_str(), "swap" | "replace")
                        && !self.program.funcs.contains_key(&call.name)
                        && matches!(&call.args[i], Expr::InoutArg(a) if !matches!(&*a.expr, Expr::Index(_))))
                    || matches!(
                        call.name.as_str(),
                        "arr_push" | "arr_append" | "arr_truncate"
                    )
                    || self.program.resize_params.contains(&(call.name.clone(), i))
            });
            let mut loses_length = BTreeSet::new();
            for name in whole {
                if let Some(places) = aliases.get(&name) {
                    loses_length.extend(
                        places
                            .iter()
                            .filter(|(_, whole)| *whole)
                            .map(|(root, _)| root.clone()),
                    );
                } else {
                    loses_length.insert(name);
                }
            }
            for n in &names {
                if (self.snap.contains(n) || calls.contains(n)) && !loses_length.contains(n) {
                    keep.insert(n.clone());
                }
            }
        }
        // Preserve captured places when the root is modified only by disjoint field stores.
        let mut place_frames = Vec::new();
        if !st.places.is_empty() {
            let mut stores = HashMap::new();
            store_paths(body, &mut stores);
            for binding in st.ordered_places() {
                let root = binding.place.root();
                if let Some(paths) = stores.get(root).filter(|_| !calls.contains(root)) {
                    let path = binding.place.footprint();
                    if paths
                        .iter()
                        .all(|written| path.iter().zip(*written).any(|(a, b)| *a != b.as_str()))
                    {
                        place_frames.push(binding);
                    }
                }
            }
        }
        // An arbitrary single iteration: at the start the invariants held (and were defined)
        let mut b = self.havoc_with_places(st, &names, &keep, &place_frames)?;
        let pruned = match head {
            Loop::While(w) => self.prune_unrelated(w, &invs, st, &mut b),
            Loop::Map(_) => Vec::new(),
        };
        self.loop_assume_invariants(&invs, &mut b)?;
        let measure = match head {
            Loop::While(w) => {
                let c = self.ev0_ast(&w.cond, &mut b, &[], true)?;
                b.pc.push(c);
                let dpos = pos(&w.decreases);
                // R-6u-5a (GAPFIX-14b S4): with a pure head, the measure's domain is needed only when the head matches
                let hm: Vec<Ast> = self.while_guard(w, &mut b)?.into_iter().collect();
                self.check_dom_e(
                    &mut b,
                    &hm,
                    &w.decreases,
                    dpos,
                    "variant_field lookups in decreases are defined",
                    None,
                )?;
                let d0 = self.ev0_ast(&w.decreases, &mut b, &[], false)?;
                if let Some(m) = w.let_head() {
                    // P8b: a failed `while let` head leaves the loop like a false condition, so the measure need
                    // not be >= 0 there and the iteration is not charged; the head match checks both on arm 0
                    self.while_heads
                        .insert(m as *const ast::Match as usize, (d0.clone(), dpos));
                } else {
                    // GAPFIX-14b audit B-03: a lowered nested `while let` needs D >= 0 only when its head matches
                    let ob = match hm.first() {
                        Some(h) => h.implies(&d0.ge_i(0)),
                        None => d0.ge_i(0),
                    };
                    self.prove_core(
                        &b,
                        &[],
                        &ob,
                        dpos,
                        "decreases_nonneg",
                        "decreases >= 0",
                        None,
                    );
                }
                Some((&w.decreases, d0))
            }
            Loop::Map(w) => {
                // Select an arbitrary entry of the pre-loop map, even if a sibling
                // write caused the record to be forgotten at the loop head.
                let map = self.ev0(
                    &w.place,
                    if matches!(w.place, Expr::Move(_)) {
                        st
                    } else {
                        &mut b
                    },
                    &[],
                    true,
                )?;
                self.map_iteration(w, &mut b, map)?;
                None
            }
        };
        if !matches!(head, Loop::While(w) if w.let_head().is_some()) {
            self.spend(&mut b, &[], self.z.int(1));
        }
        let (body_places, body_widths) = (b.places.clone(), b.narrow_bindings.clone());
        let label = match head {
            Loop::While(w) => {
                self.jumps.push((w.label.clone(), Vec::new(), Vec::new()));
                self.jump_scopes
                    .push(b.rev_scoped.values().map(|(sc, _)| *sc).collect());
                Some(w)
            }
            Loop::Map(_) => None,
        };
        let ran = self.exec_block(body, b);
        if let Some(m) = label.and_then(ast::While::let_head) {
            self.while_heads.remove(&(m as *const ast::Match as usize));
        }
        let (breaks, continues) = match label {
            Some(_) => {
                self.jump_scopes.pop();
                let f = self.jumps.pop().unwrap();
                (f.1, f.2)
            }
            None => (Vec::new(), Vec::new()),
        };
        let mut ends = ran?;
        // P5: a continue edge is a back edge. In a `for` loop it runs the synthesized step (the last body statement) first.
        for mut c in continues {
            c.places = body_places.clone();
            c.narrow_bindings = body_widths.clone();
            match label
                .filter(|w| w.for_head.is_some())
                .and_then(|_| body.last())
            {
                Some(step) => ends.extend(self.exec(step, c)?),
                None => ends.push(c),
            }
        }
        for mut end in ends {
            let mut prev: Vec<Ast> = Vec::new();
            for &(cid, inv, text) in &invs {
                let (w_dom, w_ob) = inv_what(cid, text, "preserved");
                let ds = self.check_dom_cand(&mut end, &prev, inv, pos(inv), &w_dom, None, cid)?;
                prev.extend(ds);
                let ob = self.ev0_ast(inv, &mut end, &[], false)?;
                self.prove_core_cand(
                    &end,
                    &[],
                    &ob,
                    pos(inv),
                    "invariant_preserved",
                    &w_ob,
                    cid,
                    cid,
                );
                prev.push(ob);
            }
            let Some((decreases, d0)) = &measure else {
                continue;
            };
            let dpos = pos(decreases);
            // R-6u-5a (GAPFIX-14b S4): a back edge whose next head fails ends the loop, so the measure (its domain
            // and its decrease) is needed only when the head matches on the back-edge state
            let hm_end: Option<Ast> = match label {
                Some(w) => self.while_guard(w, &mut end)?,
                None => None,
            };
            if has_vf(decreases, PKind::All) {
                // decreases is read at the end of the body: the invariants just proved can justify that lookup
                let mut extra: Vec<Ast> = hm_end.iter().cloned().collect();
                for &(_cid, inv, _text) in &invs {
                    let envp = end.env.clone();
                    if let Some(d) = self.dom(inv, &mut end, &[], &envp, PKind::All)? {
                        extra.push(d);
                    }
                    let v = self.ev0_ast(inv, &mut end, &[], false)?;
                    extra.push(v);
                }
                self.check_dom_e(
                    &mut end,
                    &extra,
                    decreases,
                    dpos,
                    "variant_field lookups in decreases are defined",
                    None,
                )?;
            }
            let dv = self.ev0_ast(decreases, &mut end, &[], false)?;
            let ob = match &hm_end {
                Some(h) => h.implies(&dv.lt(d0)),
                None => dv.lt(d0),
            };
            self.prove_core(
                &end,
                &[],
                &ob,
                dpos,
                "decreases_decrease",
                "decreases strictly decreases",
                None,
            );
        }
        // After the loop
        let mut a = self.havoc_with_places(st, &names, &keep, &place_frames)?;
        self.loop_assume_invariants(&invs, &mut a)?;
        if let Loop::While(w) = head {
            let c = self.ev0_ast(&w.cond, &mut a, &[], true)?;
            a.pc.push(c.not());
        }
        // P5: the state after the loop is the normal exit joined with every break state (the facts known at the break).
        let mut out = vec![a];
        for mut br in breaks {
            br.places = st.places.clone();
            br.narrow_bindings = st.narrow_bindings.clone();
            // SD47-R27-2: the loop wrote none of the dropped facts' constants, so they hold again after a break
            br.pc.extend(pruned.iter().cloned());
            out.push(br);
        }
        Ok(out)
    }

    fn map_iteration(&mut self, w: &ast::ForMap, st: &mut State, map: Val) -> R<()> {
        let map = map.try_map()?;
        let key_ty = Ty::from_gtype(&map.kty);
        let val_ty = Ty::from_gtype(&map.vty);
        let key = self.try_fresh(&w.key, &key_ty)?;
        let index = self.map_key(&map.kty, &key)?;
        let value = self.field_val(&val_ty, map.a.select(&index), &w.val)?;
        st.pc.push(map.d.select(&index));
        for (name, ty, term) in [(&w.key, key_ty, key), (&w.val, val_ty, value)] {
            if let Val::Dt(ast, _) = &term {
                self.observe(st, ast, Some(&ty), false)?;
            }
            if let Some(wf) = self.wf_of_val(&ty, &term)? {
                st.pc.push(wf);
            }
            st.env.set(name, term);
        }
        Ok(())
    }

    /// verify.py `run_foreign`: domain-only check of the ensures of a trusted rust fn: fresh result `result!k` with its
    /// well-formedness, then each ensures is domain-checked under the requires, the result facts and the earlier ensures.
    fn run_foreign(&mut self, st: &mut State) -> R<()> {
        let f = self.f.ok_or_else(|| "no function".to_string())?;
        let mut env = st.env.clone();
        for p in f.params.iter().filter(|p| p.mode_pos.is_some()) {
            let ty = Ty::from_name(&p.ty);
            let final_value = self.try_fresh(&p.name, &ty)?;
            if let Some(wf) = self.wf_of_val(&ty, &final_value)? {
                st.pc.push(wf);
            }
            env.set(&old_key(&p.name), st.env.get(&p.name).clone());
            env.set(&p.name, final_value);
        }
        let rty = Ty::from_name(&f.ret);
        if rty != Ty::Unit {
            let res = self.try_fresh("result", &rty)?;
            self.assume_str_utf8(st, &[], &rty, &res);
            match &res {
                Val::Arr(a) => {
                    st.pc.push(self.z.and(&[a.n.ge_i(0), a.n.le_i(MAX_LEN)]));
                    if let Some(width) = a.elem.narrow_width() {
                        let d = self.narrow_elem_domain(&a.a, &a.n, width);
                        st.pc.push(d);
                    } else if is_vec_i64(&rty) {
                        // G6b: a foreign Vec<i64> result has i64 elements
                        let d = self.i64_dom(a);
                        st.pc.push(d);
                    }
                }
                Val::File(f) => st.pc.push(self.wf_file(f)),
                Val::Proc(p) => st.pc.push(self.wf_proc(p)),
                Val::Sock(p) => st.pc.push(self.wf_sock(p)),
                Val::Loop(p) => st.pc.push(self.wf_loop(p)),
                Val::Lis(l) => st.pc.push(self.wf_lis(l)),
                Val::PArgs(a) => st.pc.push(self.wf_pargs(a)),
                Val::Map(m) => st.pc.push(self.wf_map(m)?),
                other => {
                    if let Some(w) = self.try_wf(&rty, other.try_ast()?)? {
                        st.pc.push(w);
                    }
                }
            }
            env.set("result", res);
        }
        let mut prev: Vec<Ast> = Vec::new();
        for en in &f.ensures {
            let what = format!(
                "variant_field lookups in postcondition (line {}) are defined",
                pruv_core::diagnostic::plain_line(en.line())
            );
            let ds = self.check_dom_e(st, &prev, en, pos(en), &what, Some(&env))?;
            prev.extend(ds);
            let v = self.ev_ast(en, st, &[], false, &env)?;
            prev.push(v);
        }
        Ok(())
    }

    /// verify.py `run` (line 835).
    pub fn run(&mut self) -> R<()> {
        let f = self.f.ok_or_else(|| "no function".to_string())?;
        let mut env = Env::default();
        let mut pc: Vec<Ast> = Vec::new();
        // P13o: the facts every value of the parameter types meets in a contract too
        let mut shape: Vec<Ast> = Vec::new();
        let mut w_ids: Vec<u32> = Vec::new();
        for (index, param) in f.tparams.iter().enumerate() {
            if let Some(max) = param.const_limit {
                let key = gtype::mk_param(&gtype::fn_owner(&f.name), index, &param.name);
                let n = self.length_term(&key);
                pc.push(self.z.and(&[n.ge_i(0), n.le_i(max as i64)]));
            }
        }
        for p in &f.params {
            let pty = Ty::from_name(&p.ty);
            let v = self.try_fresh(&p.name, &pty)?;
            match &v {
                Val::Arr(a) => {
                    pc.push(self.z.and(&[a.n.ge_i(0), a.n.le_i(MAX_LEN)]));
                    shape.push(pc[pc.len() - 1].clone());
                    if let Some(width) = a.elem.narrow_width() {
                        pc.push(self.narrow_elem_domain(&a.a, &a.n, width));
                        shape.push(pc[pc.len() - 1].clone());
                    }
                    // LANG-49: every initialized record in a borrowed slice
                    // has the same field domains as a record argument.
                    if p.nominal_slice {
                        // The checker normalizes [Record] to a read Vec<Record>.
                        let ty = a.elem_ty();
                        if matches!(self.model.nominal_kind(&ty), Some(NomKind::Struct)) {
                            let k = self.z.fresh_int_const("record_index");
                            if let Some(wf) = self.try_wf(&ty, &a.a.select(&k))? {
                                let domain = self.forall_q(&k, &self.z.int(0), &a.n, &wf);
                                shape.push(domain.clone());
                                pc.push(domain);
                            }
                        }
                    }
                    // P7-1 B: a fixed-array parameter holds values of its element type
                    if let Some(domain) = self.fixed_array_domain(a)? {
                        pc.push(domain);
                        shape.push(pc[pc.len() - 1].clone());
                    }
                }
                Val::File(f) => pc.push(self.wf_file(f)),
                Val::Proc(p) => pc.push(self.wf_proc(p)),
                Val::Sock(p) => pc.push(self.wf_sock(p)),
                Val::Loop(p) => pc.push(self.wf_loop(p)),
                Val::Lis(l) => pc.push(self.wf_lis(l)),
                Val::PArgs(a) => pc.push(self.wf_pargs(a)),
                Val::Map(m) => {
                    // G6 A1
                    pc.push(self.wf_map(m)?);
                    shape.push(pc[pc.len() - 1].clone());
                }
                other => {
                    if let Some(w) = self.try_wf(&pty, other.try_ast()?)? {
                        pc.push(w);
                    }
                }
            }
            if let Some(valid) = self.str_utf8(&pty, &v) {
                // LG28 (G-LG27-5): the entry W is in obs, so no read adds it again
                w_ids.push(valid.id());
                shape.push(valid.clone());
                pc.push(valid);
            }
            env.set(&p.name, v);
        }
        self.params = env.clone();
        // G5 A1 (5.1): the immutable entry snapshots of the inout parameters; the executable name starts as the same value
        // and is rebound by element stores, calls and loop havoc, never the snapshot
        self.snap = Env(f
            .params
            .iter()
            .filter(|p| {
                let ty = GType::from_key(&p.ty);
                p.mode_pos.is_some() && (ty.is_array() || ty.is_fixed() || ty.is_vector() || ty.name == "hashmap"
                    || intwidth::of(&p.ty).is_some() || p.ty == "bool" || p.ty == "string" // GAPFIX-25
                    || matches!(self.program.inv_decls.get(&p.ty), Some(ast::TypeDecl::Struct(s)) if s.tparams.is_empty()))
            })
            .map(|p| (p.name.clone(), env.get(&p.name).clone()))
            .collect());
        let mut st = State::new(env.clone(), pc);
        for p in &f.params {
            st.record_binding_type(&p.name, &p.ty);
        }
        std::rc::Rc::make_mut(&mut st.obs).extend(w_ids);
        if let (true, Some(xa)) = (f.opaque, &f.x_auto) {
            // P13o (P13o.1 totality): the body is defined for every argument, proven once here, so a reveal equation
            // never stands on an undefined body. Contract arithmetic is unbounded, so a contract may apply F to a
            // scalar outside i64 (or to an array element, which has no i64 fact): the proof assumes only the array and
            // map shape facts, never the i64 range of a scalar parameter (audit P13o.9)
            let mut st0 = State::new(env, shape);
            let envo = st0.env.clone();
            let what = format!(
                "the body of opaque {} is defined for every argument",
                f.name
            );
            for (d, _) in self.dom_obligations(xa, &mut st0, &[], &envo)? {
                self.prove_core(
                    &st0,
                    &[],
                    &d,
                    mk_pos(f.line, f.col),
                    "opaque_total",
                    &what,
                    None,
                );
            }
        }
        if f.pred {
            // R-6o-5: an opaque pred is a contract-only definition: its totality is all there is to prove
            return Ok(());
        }
        // LG16: the synthesized struct-invariant requires come first and are handled like the user's
        let invs: Vec<Expr> = self
            .inv_clauses(f, false)
            .into_iter()
            .map(|ic| ic.expr)
            .collect();
        for r in invs.iter().chain(f.requires.iter()) {
            // D(r) is proved from the preceding requires only, then D(r) && r is assumed in declaration order
            let what = format!(
                "variant_field lookups in requires (line {}) are defined",
                pruv_core::diagnostic::plain_line(r.line())
            );
            self.check_dom_e(&mut st, &[], r, pos(r), &what, None)?;
            // Only the variant_field part is assumed: the remaining domains were proved above but are not assumed
            let envc = st.env.clone();
            if let Some(d) = self.dom(r, &mut st, &[], &envc, PKind::Variant)? {
                st.pc.push(d);
            }
            let v = self.ev0_ast(r, &mut st, &[], false)?;
            st.pc.push(v);
        }
        if let Some(cost) = &f.cost {
            let env = st.env.clone();
            self.cost0 = Some(self.cost_value(cost, &mut st, &[], pos(cost), &env)?);
            st.env.set("spent", Val::Int(self.z.int(0)));
        }
        if let (Some(d), None) = (&f.decreases, &f.foreign) {
            // G9 A1 (G9_SPEC 5): the measure is defined and >= 0 under the requires at every entry (errors point to the
            // clause); its value is frozen here and is the caller measure of every recursive call in the body
            self.check_dom_e(
                &mut st,
                &[],
                d,
                pos(d),
                "variant_field lookups in the decreases clause are defined",
                None,
            )?;
            let m0 = self.ev0_ast(d, &mut st, &[], false)?;
            let ob = m0.ge_i(0);
            self.m0 = Some(m0);
            let what = format!(
                "decreases measure `{}` >= 0 at function entry",
                expr_text(d)
            );
            self.prove_core(&st, &[], &ob, pos(d), "recursive_nonneg", &what, None);
        }
        if f.foreign.is_some() {
            // G6 A1 (11.4): a trusted declaration has no body and no ensures proof
            return self.run_foreign(&mut st);
        }
        let ret_unit = Ty::from_name(&f.ret) == Ty::Unit;
        let node: Pos = mk_pos(f.line, f.col);
        for mut end in self.exec_block(&f.body, st)? {
            if ret_unit {
                self.ensures_ok(&mut end, None, node)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counted_string_set_insertion() {
        // Repeated keys can make the count grow by more than one.
        let source = r#"
            struct Slot { uuid: String }
            fn add(slots: Vec<Slot>, cursor: i64, inout seen: HashSet<String>) -> bool ! alloc
              requires 0 <= cursor && cursor < len(slots) && len(slots) <= 8388608
              requires len(seen) <= count(j in 0..len(slots): set_contains::<String>(seen, slots[j].uuid))
              ensures len(seen) <= count(j in 0..len(slots): set_contains::<String>(seen, slots[j].uuid))
            {
              return set_insert::<String>(inout seen, vec_get::<Slot>(slots, cursor).uuid);
            }
        "#;
        let mut program = pruv_core::parse(source).unwrap();
        let tt = pruv_core::check::check(&mut program).unwrap();
        let errors = crate::verify_program(&program, &tt, None).unwrap();
        assert!(errors.is_empty(), "{errors:?}");

        // Equality would require unique keys and no other entries in the set.
        let stronger = source.replace("ensures len(seen) <=", "ensures len(seen) ==");
        let mut program = pruv_core::parse(&stronger).unwrap();
        let tt = pruv_core::check::check(&mut program).unwrap();
        assert!(!crate::verify_program(&program, &tt, None)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn lang50_option_expansion_and_symbol_fallback() {
        let mut program = pruv_core::parse(
            r#"
            enum Route { X, Y }
            pred fn routed(r: Option<Route>) -> bool { return r == Some(Route::X); }
            fn route(i: i64) -> Option<Route> ensures routed(result) == (i == 0) {
                if i == 0 { return Some(Route::X); }
                if i == 1 { return Some(Route::Y); }
                return None;
            }
            fn id(x: i64) -> i64 ensures result == x {
                match Some::<Route>(Route::X) {
                    Some(v) => { return x; }
                    None => { return x; }
                }
            }
            fn use_id(x: i64) -> i64 ensures result == id(x) { return x; }
        "#,
        )
        .unwrap();
        let tt = pruv_core::check::check(&mut program).unwrap();
        let errors = crate::verify_program(&program, &tt, None).unwrap();
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn lang50_byte_call_requires() {
        let mut program = pruv_core::parse(
            r#"
            fn next(c: u8) -> u8 requires c < 255 { return c + 1; }
            fn text(s: str) -> u8 ! alloc requires len(s) > 0 && s[0] < 255 {
                let t: String = string_from(s);
                return next(t[0]);
            }
            fn bad(b: [u8]) -> u8 requires len(b) > 0 && b[0] == 255 {
                return next(b[0]);
            }
        "#,
        )
        .unwrap();
        let tt = pruv_core::check::check(&mut program).unwrap();
        let errors = crate::verify_program(&program, &tt, None).unwrap();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(
            (errors[0].code.as_str(), errors[0].line),
            ("call_requires", 8)
        );
    }

    #[test]
    fn reflected_and_literal_comparisons() {
        let z = Z3::new();
        let x = z.int_const("x");
        // If a z3 numeric literal is on the right, reflect (`IntVal(0).__le__(x)`); if it is a Python int, leave as is
        assert_eq!(x.ge(&z.int(0)).sexpr(), "(<= 0 x)");
        assert_eq!(x.ge_i(0).sexpr(), "(>= x 0)");
        assert_eq!(x.ne_i(0).sexpr(), "(distinct x 0)");
    }

    #[test]
    fn int_literals_normalize() {
        assert_eq!(norm_int("+007"), "7");
        assert_eq!(norm_int("-0"), "0");
        assert_eq!(norm_int("-12"), "-12");
        assert_eq!(norm_int("9223372036854775808"), "9223372036854775808");
    }
}

/// Allow projections and classification of slots[k], but require every
/// use of k to be a direct array index. Visit shared subexpressions once.
fn direct_slot_reads(body: &Ast, k: &Ast) -> bool {
    let mut todo = vec![body.clone()];
    let mut seen = HashSet::new();
    let mut found = false;
    while let Some(term) = todo.pop() {
        if !seen.insert(term.id()) {
            continue;
        }
        if term.same(k) || term.is_quantifier() {
            return false;
        }
        let args = term.children();
        if let [array, index] = args.as_slice() {
            if index.same(k) && term.decl_name().as_deref() == Some("select") {
                found = true;
                todo.push(array.clone());
                continue;
            }
        }
        todo.extend(args);
    }
    found
}

/// Recognize count(j: contains(set + key(slots[i]), key(slots[j]))).
/// Match the length projection to find i even when the bytes use a lambda.
/// The full key must agree after substitution. Never infer key injectivity.
fn counted_insert(body: &Ast, k: &Ast) -> Option<(Ast, Ast, Ast)> {
    if body.decl_name().as_deref() != Some("select") {
        return None;
    }
    let read = body.children();
    let [array, key] = read.as_slice() else {
        return None;
    };
    if array.decl_name().as_deref() != Some("store") || key.decl_name().as_deref() != Some("strkey")
    {
        return None;
    }
    let write = array.children();
    let [base, added, value] = write.as_slice() else {
        return None;
    };
    if !value.is_true()
        || base.occurs(k)
        || added.occurs(k)
        || !array.same(&base.store(added, value))
        || !body.same(&array.select(key))
    {
        return None;
    }
    let mut index = [None];
    if !bind_params(
        key.children().first()?,
        added.children().first()?,
        std::slice::from_ref(k),
        k,
        &mut index,
    ) {
        return None;
    }
    let i = index[0].take()?;
    if !i.sort().is_int()
        || !key
            .substitute(std::slice::from_ref(k), std::slice::from_ref(&i))
            .same(added)
    {
        return None;
    }
    Some((base.select(key), i, base.select(added)))
}

/// Undo one store only at reads indexed by the counted variable. The
/// full resulting predicate must match a previous aggregate body. In
/// particular a shifted read cannot use the same point correction.
fn count_update(body: &Ast, k: &Ast, params: &[Ast]) -> Option<(Ast, Ast)> {
    let mut todo = vec![body.clone()];
    let mut seen = HashSet::new();
    while let Some(term) = todo.pop() {
        if !seen.insert(term.id()) {
            continue;
        }
        let args = term.children();
        if let [array, index] = args.as_slice() {
            if index.same(k)
                && term.decl_name().as_deref() == Some("select")
                && array.decl_name().as_deref() == Some("store")
            {
                let update = array.children();
                let [base, i, value] = update.as_slice() else {
                    return None;
                };
                if !i.sort().is_int()
                    || i.occurs(k)
                    || params.iter().any(|p| i.occurs(p))
                    || !array.same(&base.store(i, value))
                    || !term.same(&array.select(k))
                {
                    return None;
                }
                return Some((body.substitute(&[term], &[base.select(k)]), i.clone()));
            }
        }
        todo.extend(args);
    }
    None
}

/// LG4 (verify.py `_arr_shape`): an aggregate body with every array-sorted subterm replaced by `A`.
/// A quantifier or other non-application keeps its full text, so it pairs only with an identical body.
fn arr_shape(t: &Ast) -> String {
    if t.sort().kind_id() == 5 {
        return "A".to_string();
    }
    let ch = t.children();
    if t.is_app() && !ch.is_empty() {
        let parts: Vec<String> = ch.iter().map(arr_shape).collect();
        return format!(
            "({} {})",
            t.decl_name().unwrap_or_default(),
            parts.join(" ")
        );
    }
    t.sexpr()
}

/// L-gaps 22: does `plain` equal `general` with each outer parameter `ps[i]` replaced by one ground term `out[i]`
/// (free of the aggregate index `k0`)? Fills `out`.
fn bind_params(general: &Ast, plain: &Ast, ps: &[Ast], k0: &Ast, out: &mut [Option<Ast>]) -> bool {
    if let Some(i) = ps.iter().position(|p| p.id() == general.id()) {
        if plain.occurs(k0) {
            return false;
        }
        return match &out[i] {
            Some(c) => c.id() == plain.id(),
            None => {
                out[i] = Some(plain.clone());
                true
            }
        };
    }
    if general.id() == plain.id() {
        return true;
    }
    let (gc, pc) = (general.children(), plain.children());
    if !general.is_app() || !plain.is_app() || gc.is_empty() || gc.len() != pc.len() {
        return false;
    }
    if general.decl_name() != plain.decl_name() || general.sort().sexpr() != plain.sort().sexpr() {
        return false;
    }
    gc.iter()
        .zip(pc.iter())
        .all(|(g, p)| bind_params(g, p, ps, k0, out))
}

/// P19: an `ite` array term (a Vec element place from vec_at_mut) is not a valid z3 pattern; such a quantifier gets
/// no explicit trigger and z3 picks its own.
fn invalid_trigger_term(a: &Ast) -> bool {
    // A subview is an array lambda. Z3 forbids binders and conditionals in explicit patterns.
    a.is_quantifier()
        || a.decl_name().as_deref() == Some("if")
        || a.children().iter().any(invalid_trigger_term)
}
