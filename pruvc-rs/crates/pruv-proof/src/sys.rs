//! A small wrapper over z3-sys. All of this project's unsafe code lives here.
//!
//! Call order and arguments follow exactly the C API calls z3py (`z3.py`) makes, so that the SMT text
//! matches Python character for character. Points matched to z3py:
//! - `Z3_set_ast_print_mode(ctx, SMTLIB2_COMPLIANT)` (z3py `Context.__init__`)
//! - Quantifiers: always `Z3_mk_quantifier_const_ex(weight=1, qid="", skid="")` (z3py `_mk_quantifier`)
//! - Patterns: a single-term `Z3_mk_pattern` (z3py `_to_pattern` → `MultiPattern`)
//! - Datatype: `Z3_mk_constructor(name, "is-"+name, ...)` + `Z3_mk_datatypes` (z3py `CreateDatatypes`)
//! - Arithmetic: `+ - *` are two-argument `Z3_mk_add/sub/mul`, `!=` is `Z3_mk_distinct` (Python `__ne__`)
//! - Bit-vectors: `Int2BV` → `Z3_mk_int2bv(ctx, bits, a)`, `BV2Int` → `Z3_mk_bv2int(ctx, a, is_signed)`, `& | ^` → `Z3_mk_bvand/bvor/bvxor`, `<<` / `LShR` → `Z3_mk_bvshl/bvlshr`, `+` / `*` → `Z3_mk_bvadd/bvmul`
//! - Solver: `Z3_mk_solver`; the timeout is `Z3_params_set_uint("timeout", ms)` followed by `Z3_solver_set_params`
//!
//! # Common safety rationale (cited by number from each unsafe block's `SAFETY:`)
//! - **S1 context ownership**: `Z3` (= `Rc<Ctx>`) is held as a clone by every handle (`Ast`/`Sort`/`FuncDecl`/`Solver`),
//!   so `Z3_del_context` is not called while raw pointers are in use. Handles are `!Send` because of `Rc`, so they are single-thread only.
//! - **S2 non-rc context**: created with `Z3_mk_context` (not rc). In this context Ast/Sort/FuncDecl/Symbol/Pattern stay
//!   valid until the context is deleted, unless scopes are popped with `Z3_solver_pop`. We do not use push/pop.
//!   Hence we do not inc_ref/dec_ref Asts (only solver/params/constructor need it, S5).
//! - **S3 array arguments**: lengths and pointers come from slices/Vecs borrowed only for the duration of the call, and z3 copies within the call.
//! - **S4 strings**: the `CString` we pass lives until the call ends. A returned `*const c_char` is valid only until the next
//!   API call on the same context, so it is copied into a `String` immediately.
//! - **S5 ref-counted objects**: solver/params get `inc_ref` right after creation and `dec_ref` in `Drop` (or right after use).
//!   constructor/constructor_list are released with `del_*` right after `Z3_mk_datatypes`.
//! - **S6 returned pointers**: whether z3-sys returns `Option<NonNull>` or a raw pointer, `nn()` turns null into a panic
//!   and returns a non-null type of the same shape (confining version differences to one place).
//! - **S7 solver interrupts**: only the thread-safe `Z3_solver_interrupt` uses a registered pair off its owner
//!   thread. The owner keeps both handles live until it unregisters under the same lock held during interrupts.
//!
//! Wherever the real build disagrees with the z3-sys 0.22-series signatures, only this file needs fixing.

use std::collections::{HashMap, HashSet};
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_uint};
use std::ptr::{self, NonNull};
use std::rc::Rc;
use std::sync::{Mutex, Once};
use std::time::Duration;

use z3_sys as z;

// ---------------------------------------------------------------------------------------------
// Absorbing z3-sys version differences: normalizing returned pointers (S6)
// ---------------------------------------------------------------------------------------------

/// `Option<NonNull<T>>`/`NonNull<T>`/`*mut T`/`Option<*mut T>` are normalized to the same non-null shape.
pub trait MaybePtr {
    type Inner;
    #[track_caller]
    fn nn(self) -> Self::Inner;
}
impl<T> MaybePtr for *mut T {
    type Inner = *mut T;
    #[track_caller]
    fn nn(self) -> *mut T {
        assert!(!self.is_null(), "z3 returned a null pointer");
        self
    }
}
impl<T> MaybePtr for NonNull<T> {
    type Inner = NonNull<T>;
    #[track_caller]
    fn nn(self) -> NonNull<T> {
        self
    }
}
impl<T> MaybePtr for Option<NonNull<T>> {
    type Inner = NonNull<T>;
    #[track_caller]
    fn nn(self) -> NonNull<T> {
        self.expect("z3 returned a null pointer")
    }
}
impl<T> MaybePtr for Option<*mut T> {
    type Inner = *mut T;
    #[track_caller]
    fn nn(self) -> *mut T {
        let p = self.expect("z3 returned a null pointer");
        assert!(!p.is_null(), "z3 returned a null pointer");
        p
    }
}
#[inline]
#[track_caller]
fn nn<T: MaybePtr>(t: T) -> T::Inner {
    t.nn()
}

type RawCtx = z::Z3_context;
type RawAst = z::Z3_ast;
type RawSort = z::Z3_sort;
type RawFuncDecl = z::Z3_func_decl;
type RawSymbol = z::Z3_symbol;
type RawPattern = z::Z3_pattern;
type RawApp = z::Z3_app;
type RawSolver = z::Z3_solver;
type RawConstructor = z::Z3_constructor;

// Read via `as u32/i32`, so it behaves the same whether z3-sys exposes an enum or an integer alias.
const K_APP: u32 = 1; // Z3_APP_AST
const K_VAR: u32 = 2; // Z3_VAR_AST
const K_QUANTIFIER: u32 = 3; // Z3_QUANTIFIER_AST
const LBOOL_TRUE: i32 = 1;
const LBOOL_FALSE: i32 = -1;

unsafe fn take_string(p: *const c_char) -> String {
    // SAFETY: S4 — a z3 string pointer the caller has just received; it is copied immediately.
    unsafe { CStr::from_ptr(p).to_string_lossy().into_owned() }
}

// ---------------------------------------------------------------------------------------------
// Context
// ---------------------------------------------------------------------------------------------

struct Ctx {
    raw: RawCtx,
}
impl Drop for Ctx {
    fn drop(&mut self) {
        // SAFETY: S1 — called only when the last `Z3` clone disappears, so no handle using this context remains.
        unsafe { z::Z3_del_context(self.raw) }
    }
}

/// Context handle. Cloning is an `Rc` clone. Corresponds to Python's `main_ctx()` (need not be one per process; a new one is made per sample).
#[derive(Clone)]
pub struct Z3(Rc<Ctx>);

/// Solver verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sat {
    Sat,
    Unsat,
    Unknown,
}
impl Sat {
    pub fn as_str(self) -> &'static str {
        match self {
            Sat::Sat => "sat",
            Sat::Unsat => "unsat",
            Sat::Unknown => "unknown",
        }
    }
}

/// z3 error handler: writes the error code and message to stderr and aborts (does not masquerade as exit code 1).
extern "C" fn on_z3_error(c: RawCtx, e: z::ErrorCode) {
    use std::io::Write;
    // SAFETY: S4 — copies immediately the error message z3 has just returned for this context.
    let msg = unsafe { take_string(z::Z3_get_error_msg(c, e)) };
    let _ = writeln!(std::io::stderr(), "pruv: z3 error {:?}: {}", e as i32, msg);
    std::process::abort();
}

/// z3 error handler used while reading text back: the caller reads the error code (see `Solver::check`).
extern "C" fn on_z3_error_quiet(_c: RawCtx, _e: z::ErrorCode) {}

/// Reads SMT-LIB text into the live solver `ts` of `tz`; false on a parse error (reported through the error code while
/// parsing instead of aborting).
fn read_back(tz: &Z3, ts: RawSolver, text: &CString) -> bool {
    // SAFETY: S1 — `ts` is a live solver of `tz`; the text is NUL-terminated.
    unsafe {
        z::Z3_set_error_handler(tz.raw(), Some(on_z3_error_quiet));
        z::Z3_solver_from_string(tz.raw(), ts, text.as_ptr());
        let ok = z::Z3_get_error_code(tz.raw()) == z::ErrorCode::Ok;
        z::Z3_set_error_handler(tz.raw(), Some(on_z3_error));
        ok
    }
}

/// Whether a printed query reads back in a fresh context, as the capped retry reads it (R-8-2); for tests.
pub fn smt2_reads_back(smt: &str) -> bool {
    let text = CString::new(smt).expect("smt2 text has no NUL");
    let tz = Z3::new();
    let ts = mk_solver_raw(&tz, 0, None, None);
    let ok = read_back(&tz, ts, &text);
    // SAFETY: S1 S5 — pairs with the inc_ref in `mk_solver_raw`.
    unsafe { z::Z3_solver_dec_ref(tz.raw(), ts) };
    ok
}

/// Whether the printed query declares a name of the form `a!N`, the form z3's SMT-LIB printer gives its `let` aliases.
fn declares_printer_alias(smt: &str) -> bool {
    smt.lines().any(|l| {
        let l = l.trim_start();
        let rest = l
            .strip_prefix("(declare-fun ")
            .or_else(|| l.strip_prefix("(declare-const "));
        rest.is_some_and(|r| {
            let r = r.strip_prefix('|').unwrap_or(r);
            r.strip_prefix("a!")
                .is_some_and(|d| d.chars().next().is_some_and(|c| c.is_ascii_digit()))
        })
    })
}

/// Full libz3 version string (`Z3_get_full_version`).
pub fn full_version() -> String {
    // SAFETY: S4 — a static string getter with no arguments; copied immediately.
    unsafe { take_string(z::Z3_get_full_version()) }
}

#[derive(Clone)]
pub struct Sort {
    z: Z3,
    raw: RawSort,
}

/// The binder name `name!sH` for a binder constant `name!qN`, `name!dkN`, `name!djN` or an earlier `name!sH`; None
/// for any other symbol. H is the quantifier's height (1 with no quantifier inside), so nested binders never share a
/// name: the printer behind the proof cache key (`benchmark`) does not set equal names apart. The `!s` tag keeps the
/// name apart from a printed `let` alias, which is `a!N`.
fn source_name(name: &str, height: u32) -> Option<String> {
    let (base, tag) = name.rsplit_once('!')?;
    let n = ["q", "dk", "dj", "s"]
        .iter()
        .find_map(|p| tag.strip_prefix(p))?;
    (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .then(|| format!("{}!s{}", base, height))
}

#[derive(Clone)]
pub struct Ast {
    z: Z3,
    raw: RawAst,
}

#[derive(Clone)]
pub struct FuncDecl {
    z: Z3,
    raw: RawFuncDecl,
    name: String,
}

macro_rules! bin_ast {
    ($name:ident, $f:ident) => {
        pub fn $name(&self, o: &Ast) -> Ast {
            debug_assert!(
                Rc::ptr_eq(&self.z.0, &o.z.0),
                "ASTs belong to different contexts"
            );
            // SAFETY: S1 S2 — both ASTs were made in the same context (debug_assert above) and stay valid until the context is deleted.
            unsafe { self.z.wrap(nn(z::$f(self.z.raw(), self.raw, o.raw))) }
        }
    };
}
macro_rules! nary_ast {
    ($name:ident, $f:ident) => {
        pub fn $name(&self, args: &[Ast]) -> Ast {
            let raw: Vec<RawAst> = args.iter().map(|a| a.raw).collect();
            // SAFETY: S1 S2 S3 — raw is a Vec borrowed only for this call; the element ASTs belong to this context.
            unsafe { self.wrap(nn(z::$f(self.raw(), raw.len() as c_uint, raw.as_ptr()))) }
        }
    };
}

/// `Ast::benchmark`'s scratch context: reference counted (z3py `Context()`), same print mode and error handler, one per thread.
struct Scratch(RawCtx);

impl Drop for Scratch {
    fn drop(&mut self) {
        // SAFETY: S1 — the context is deleted once, with the thread; no copy in it is referenced any more.
        unsafe { z::Z3_del_context(self.0) }
    }
}

thread_local! {
    static SCRATCH: std::cell::RefCell<Option<Scratch>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn reset_scratch() {
    SCRATCH.with(|slot| slot.borrow_mut().take());
}

fn new_scratch() -> Scratch {
    // SAFETY: S2 — as `Z3::new`, but with `Z3_mk_context_rc`.
    unsafe {
        let cfg = nn(z::Z3_mk_config());
        let raw = nn(z::Z3_mk_context_rc(cfg));
        z::Z3_del_config(cfg);
        z::Z3_set_error_handler(raw, Some(on_z3_error));
        z::Z3_set_ast_print_mode(raw, z::AstPrintMode::Smtlib2Compliant);
        Scratch(raw)
    }
}

impl Z3 {
    /// Counterpart of z3py `Context()`: non-rc context + SMT-LIB2 output mode.
    pub fn new() -> Z3 {
        // SAFETY: S2 — the config is deleted right after the context is created. The output mode passes the z3-sys enum value as is.
        unsafe {
            let cfg = nn(z::Z3_mk_config());
            let raw = nn(z::Z3_mk_context(cfg));
            z::Z3_del_config(cfg);
            // z3's default error handler writes to stdout and calls exit(1), which is indistinguishable from a 'language rejection' (exit code 1).
            // Assumption: z3-sys 0.14.1's `Z3_error_handler` = `Option<unsafe extern "C" fn(Z3_context, ErrorCode)>`
            // (the error code enum is z3-sys's `ErrorCode`; if that does not match, only fix the on_z3_error signature).
            z::Z3_set_error_handler(raw, Some(on_z3_error));
            // z3py Context(): Z3_set_ast_print_mode(ctx, Z3_PRINT_SMTLIB2_COMPLIANT) (value 2).
            z::Z3_set_ast_print_mode(raw, z::AstPrintMode::Smtlib2Compliant);
            Z3(Rc::new(Ctx { raw }))
        }
    }

    fn raw(&self) -> RawCtx {
        self.0.raw
    }
    fn wrap(&self, raw: RawAst) -> Ast {
        Ast {
            z: self.clone(),
            raw,
        }
    }

    fn sym(&self, name: &str) -> RawSymbol {
        let cs = CString::new(name).expect("symbol name has no NUL");
        // SAFETY: S1 S4 — cs lives until the end of this statement; z3 copies the string into the symbol table.
        unsafe { nn(z::Z3_mk_string_symbol(self.raw(), cs.as_ptr())) }
    }

    // ---- sorts ----
    pub fn int_sort(&self) -> Sort {
        // SAFETY: S1 S2.
        Sort {
            z: self.clone(),
            raw: unsafe { nn(z::Z3_mk_int_sort(self.raw())) },
        }
    }
    pub fn bool_sort(&self) -> Sort {
        // SAFETY: S1 S2.
        Sort {
            z: self.clone(),
            raw: unsafe { nn(z::Z3_mk_bool_sort(self.raw())) },
        }
    }
    /// z3py `z3.DeclareSort(name)`: an uninterpreted sort (the same name gives the same sort).
    pub fn declare_sort(&self, name: &str) -> Sort {
        let s = self.sym(name);
        // SAFETY: S1 S2 — the symbol was made in this context.
        Sort {
            z: self.clone(),
            raw: unsafe { nn(z::Z3_mk_uninterpreted_sort(self.raw(), s)) },
        }
    }
    /// z3py `BitVecSort(bits)`.
    pub fn bv_sort(&self, bits: u32) -> Sort {
        // SAFETY: S1 S2.
        Sort {
            z: self.clone(),
            raw: unsafe { nn(z::Z3_mk_bv_sort(self.raw(), bits as c_uint)) },
        }
    }
    pub fn array_sort(&self, dom: &Sort, range: &Sort) -> Sort {
        // SAFETY: S1 S2 — dom/range are sorts of the same context.
        Sort {
            z: self.clone(),
            raw: unsafe { nn(z::Z3_mk_array_sort(self.raw(), dom.raw, range.raw)) },
        }
    }

    /// z3py `Float64()`, IEEE binary64 (FloatingPoint 11 53).
    pub fn fp_sort(&self) -> Sort {
        // SAFETY: S1 S2.
        Sort {
            z: self.clone(),
            raw: unsafe { nn(z::Z3_mk_fpa_sort_64(self.raw())) },
        }
    }
    /// z3py `RNE()`, round to nearest, ties to even (the rounding of every f64 operation).
    pub fn fp_rne(&self) -> Ast {
        // SAFETY: S1 S2.
        unsafe { self.wrap(nn(z::Z3_mk_fpa_rne(self.raw()))) }
    }
    /// Round to nearest with ties away from zero (Rust f64::round).
    pub fn fp_rna(&self) -> Ast {
        // SAFETY: S1 S2.
        unsafe { self.wrap(nn(z::Z3_mk_fpa_rna(self.raw()))) }
    }
    /// z3py `RTZ()`, round toward zero (`as i64`, `fract`).
    pub fn fp_rtz(&self) -> Ast {
        // SAFETY: S1 S2.
        unsafe { self.wrap(nn(z::Z3_mk_fpa_rtz(self.raw()))) }
    }
    /// Round toward positive infinity (f64::ceil).
    pub fn fp_rtp(&self) -> Ast {
        // SAFETY: S1 S2.
        unsafe { self.wrap(nn(z::Z3_mk_fpa_rtp(self.raw()))) }
    }
    /// z3py `RTN()`, round toward negative (`f64::floor`).
    pub fn fp_rtn(&self) -> Ast {
        // SAFETY: S1 S2.
        unsafe { self.wrap(nn(z::Z3_mk_fpa_rtn(self.raw()))) }
    }
    /// z3py `FPVal(v, Float64())`, the exact binary64 value `v` (finite; a literal never rounds to infinity).
    pub fn fp_val(&self, v: f64) -> Ast {
        let s = self.fp_sort();
        // SAFETY: S1 S2 — the sort belongs to this context.
        unsafe { self.wrap(nn(z::Z3_mk_fpa_numeral_double(self.raw(), v, s.raw))) }
    }

    // ---- constants ----
    /// z3py `z3.Const(name, sort)`.
    pub fn constant(&self, name: &str, sort: &Sort) -> Ast {
        let s = self.sym(name);
        // SAFETY: S1 S2.
        unsafe { self.wrap(nn(z::Z3_mk_const(self.raw(), s, sort.raw))) }
    }
    /// z3py `z3.FreshInt(prefix)`, with `~` before the prefix. z3 names a fresh constant `prefix!N` and the verifier
    /// names a local's constants `base!k`, so a local called `parse_value` could print like a fresh constant; the
    /// printed query (read back by the capped retry, R-8-2) would then merge two constants into one and mean a
    /// stronger query. No declared name starts with `~`.
    pub fn fresh_int_const(&self, prefix: &str) -> Ast {
        let prefix = CString::new(format!("~{}", prefix)).expect("fresh constant prefix");
        let sort = self.int_sort();
        // SAFETY: S1 S2 S4.
        unsafe {
            self.wrap(nn(z::Z3_mk_fresh_const(
                self.raw(),
                prefix.as_ptr(),
                sort.raw,
            )))
        }
    }
    pub fn int_const(&self, name: &str) -> Ast {
        self.constant(name, &self.int_sort())
    }
    pub fn bool_const(&self, name: &str) -> Ast {
        self.constant(name, &self.bool_sort())
    }
    /// z3py `z3.IntVal(v)`: decimal-string numeral.
    pub fn int(&self, v: i64) -> Ast {
        let cs = CString::new(v.to_string()).expect("digits only");
        let s = self.int_sort();
        // SAFETY: S1 S2 S4.
        unsafe { self.wrap(nn(z::Z3_mk_numeral(self.raw(), cs.as_ptr(), s.raw))) }
    }
    /// z3py `z3.IntVal(str)`: decimal-string numeral (arbitrary length). The caller supplies a normalized digit string.
    pub fn int_str(&self, v: &str) -> Ast {
        let cs = CString::new(v).unwrap_or_default();
        let s = self.int_sort();
        // SAFETY: S1 S2 S4 — a digit string (no NUL); for an empty string the z3 error handler aborts.
        unsafe { self.wrap(nn(z::Z3_mk_numeral(self.raw(), cs.as_ptr(), s.raw))) }
    }
    pub fn bool_val(&self, v: bool) -> Ast {
        // SAFETY: S1 S2.
        unsafe {
            if v {
                self.wrap(nn(z::Z3_mk_true(self.raw())))
            } else {
                self.wrap(nn(z::Z3_mk_false(self.raw())))
            }
        }
    }
    /// z3py `z3.K(dom, v)`.
    pub fn const_array(&self, dom: &Sort, v: &Ast) -> Ast {
        // SAFETY: S1 S2.
        unsafe { self.wrap(nn(z::Z3_mk_const_array(self.raw(), dom.raw, v.raw))) }
    }

    // ---- connectives / arithmetic (n-ary) ----
    nary_ast!(and, Z3_mk_and);
    nary_ast!(or, Z3_mk_or);
    nary_ast!(add_n, Z3_mk_add);
    nary_ast!(sub_n, Z3_mk_sub);
    nary_ast!(mul_n, Z3_mk_mul);
    nary_ast!(distinct, Z3_mk_distinct);

    /// z3py `z3.If(c, a, b)`.
    pub fn ite(&self, c: &Ast, a: &Ast, b: &Ast) -> Ast {
        // SAFETY: S1 S2.
        unsafe { self.wrap(nn(z::Z3_mk_ite(self.raw(), c.raw, a.raw, b.raw))) }
    }

    // ---- quantifiers ----
    /// z3py `ForAll(vs, body, patterns=...)`. With 0 variables, body as is (same as z3py).
    pub fn forall(&self, bound: &[Ast], body: &Ast, patterns: &[Ast]) -> Ast {
        self.quantifier(true, bound, body, patterns)
    }
    /// z3py `Exists(vs, body, patterns=...)`.
    pub fn exists(&self, bound: &[Ast], body: &Ast, patterns: &[Ast]) -> Ast {
        self.quantifier(false, bound, body, patterns)
    }
    /// z3py `ForAll(vs, body, patterns=[MultiPattern(*terms)])`: ONE pattern made of all `terms` (R-6-3 user triggers).
    pub fn forall_multi(&self, bound: &[Ast], body: &Ast, terms: &[Ast]) -> Ast {
        let g: Vec<&Ast> = terms.iter().collect();
        self.quantifier_groups(true, bound, body, &[g])
    }
    /// z3py `ForAll(vs, body, patterns=[MultiPattern(*g) for g in groups])`: one pattern per group.
    pub fn forall_groups(&self, bound: &[Ast], body: &Ast, groups: &[Vec<&Ast>]) -> Ast {
        self.quantifier_groups(true, bound, body, groups)
    }
    /// z3py `Exists(vs, body, patterns=[MultiPattern(*terms)])`.
    pub fn exists_multi(&self, bound: &[Ast], body: &Ast, terms: &[Ast]) -> Ast {
        let g: Vec<&Ast> = terms.iter().collect();
        self.quantifier_groups(false, bound, body, &[g])
    }
    fn quantifier(&self, is_forall: bool, bound: &[Ast], body: &Ast, patterns: &[Ast]) -> Ast {
        // one single-term pattern per passed term (unchanged behavior)
        let groups: Vec<Vec<&Ast>> = patterns.iter().map(|p| vec![p]).collect();
        self.quantifier_groups(is_forall, bound, body, &groups)
    }
    /// each group of terms becomes one pattern (`Z3_mk_pattern(c, n, terms)`)
    fn quantifier_groups(
        &self,
        is_forall: bool,
        bound: &[Ast],
        body: &Ast,
        groups: &[Vec<&Ast>],
    ) -> Ast {
        if bound.is_empty() {
            return body.clone();
        }
        // A pattern only steers instantiation, never meaning: drop a group z3 would refuse (e.g. native signed
        // division encoded with `ite` inside an index term). With no group left, z3 picks its own triggers.
        let safe: Vec<&Vec<&Ast>> = groups
            .iter()
            .filter(|g| g.iter().all(|t| t.pattern_safe()))
            .collect();
        let c = self.raw();
        // SAFETY: S1 S2 S3 — variables are constant ASTs (`Z3_to_app` is an app view of the same pointer); patterns/arrays are borrowed only for the call.
        unsafe {
            let apps: Vec<RawApp> = bound.iter().map(|b| nn(z::Z3_to_app(c, b.raw))).collect();
            let pats: Vec<RawPattern> = safe
                .iter()
                .map(|g| {
                    let terms: Vec<RawAst> = g.iter().map(|p| p.raw).collect();
                    nn(z::Z3_mk_pattern(c, terms.len() as c_uint, terms.as_ptr()))
                })
                .collect();
            // z3py: qid=skid="" → `Z3_mk_string_symbol("")` returns a null symbol, which is passed through as is.
            // z3-sys 0.14.1 wraps these two arguments in NonNull and cannot pass null, so the same C function is
            // declared separately with a null-permitting signature and called (`raw_quant` below). The other argument types are the same as z3-sys.
            self.wrap(nn(raw_quant::Z3_mk_quantifier_const_ex(
                c,
                is_forall,
                1,
                ptr::null_mut(),
                ptr::null_mut(),
                apps.len() as c_uint,
                apps.as_ptr(),
                pats.len() as c_uint,
                pats.as_ptr(),
                0,
                ptr::null(),
                body.raw,
            )))
        }
    }
    /// z3py `Lambda(vs, body)` (resize). The bound variables are constant ASTs, as in `quantifier`.
    pub fn lambda(&self, bound: &[Ast], body: &Ast) -> Ast {
        let c = self.raw();
        // SAFETY: S1 S2 S3 — variables are constant ASTs of this context (`Z3_to_app` is an app view of the same
        // pointer); the app array is borrowed only for the call.
        unsafe {
            let apps: Vec<RawApp> = bound.iter().map(|b| nn(z::Z3_to_app(c, b.raw))).collect();
            self.wrap(nn(z::Z3_mk_lambda_const(
                c,
                apps.len() as c_uint,
                apps.as_ptr(),
                body.raw,
            )))
        }
    }

    // ---- datatypes ----
    /// z3py `CreateDatatypes(d1, d2, ...)`: creates several sorts together with a single `Z3_mk_datatypes`.
    pub fn create_datatypes(&self, specs: &[DtSpec]) -> Vec<DtSort> {
        self.create_datatypes_refs(specs, &[])
    }

    /// z3py `CreateDatatypes(d1, d2, ...)` with datatype references (G9, simultaneous recursive declaration).
    /// `refs[i][j][k] = Some(m)`: field k of constructor j of datatype i has the datatype number m of this very call as its
    /// sort (z3py: a field whose type is a `Datatype` object of the list gives `sorts[k] = None, refs[k] = list index`);
    /// the sort stored in `fields` is then ignored. A missing (or shorter) `refs` means "no references" everywhere.
    pub fn create_datatypes_refs(
        &self,
        specs: &[DtSpec],
        refs_spec: &[Vec<Vec<Option<usize>>>],
    ) -> Vec<DtSort> {
        let c = self.raw();
        let mut all_cons: Vec<RawConstructor> = Vec::new();
        let mut lists = Vec::new();
        for (si, spec) in specs.iter().enumerate() {
            let mut cons: Vec<RawConstructor> = Vec::new();
            for (ci, ct) in spec.ctors.iter().enumerate() {
                let name = self.sym(&ct.name);
                let rec = self.sym(&format!("is-{}", ct.name)); // z3py: declare(name) → recognizer "is-name"
                let fnames: Vec<RawSymbol> = ct.fields.iter().map(|(n, _)| self.sym(n)).collect();
                let field_ref = |k: usize| -> Option<usize> {
                    refs_spec
                        .get(si)
                        .and_then(|a| a.get(ci))
                        .and_then(|b| b.get(k))
                        .copied()
                        .flatten()
                };
                let sorts: Vec<Option<RawSort>> = ct
                    .fields
                    .iter()
                    .enumerate()
                    .map(|(k, (_, s))| {
                        if field_ref(k).is_some() {
                            None
                        } else {
                            Some(s.raw)
                        }
                    })
                    .collect();
                let mut refs: Vec<c_uint> = (0..ct.fields.len())
                    .map(|k| field_ref(k).unwrap_or(0) as c_uint)
                    .collect();
                // SAFETY: S1 S2 S3 S5 — field sorts are already-created sorts (refs 0) or null with a datatype index
                // of this call (z3 resolves it inside Z3_mk_datatypes); every constructor made is del'd below.
                let con = unsafe {
                    nn(z::Z3_mk_constructor(
                        c,
                        name,
                        rec,
                        ct.fields.len() as c_uint,
                        fnames.as_ptr(),
                        sorts.as_ptr(),
                        refs.as_mut_ptr(),
                    ))
                };
                cons.push(con);
            }
            // SAFETY: S1 S3 S5 — cons is valid for this call; the list is del'd below.
            let list = unsafe {
                nn(z::Z3_mk_constructor_list(
                    c,
                    cons.len() as c_uint,
                    cons.as_ptr(),
                ))
            };
            lists.push(list);
            all_cons.extend(cons);
        }
        let names: Vec<RawSymbol> = specs.iter().map(|s| self.sym(&s.name)).collect();
        // The output array is initialized to None (so uninitialized memory is never read), and each element is checked with nn() after the call.
        // The cast below is valid only if `Option<RawSort>` and `RawSort` have the same layout (NonNull-style niche).
        const _: () =
            assert!(core::mem::size_of::<Option<RawSort>>() == core::mem::size_of::<RawSort>());
        let mut out: Vec<Option<RawSort>> = vec![None; specs.len()];
        // SAFETY: S1 S3 S5 — names/lists have specs.len() entries, and `Z3_mk_datatypes` fills the sorts output array of specs.len()
        // entries (on failure the z3 error handler aborts). del happens only after the call. Unfilled elements are caught by nn() as a panic.
        // Z3_mk_constructor_list/Z3_mk_constructor have no output array and their return values are already checked with nn().
        let sorts: Vec<Sort> = unsafe {
            z::Z3_mk_datatypes(
                c,
                specs.len() as c_uint,
                names.as_ptr(),
                out.as_mut_ptr() as *mut RawSort,
                lists.as_mut_ptr(),
            );
            for l in lists {
                z::Z3_del_constructor_list(c, l);
            }
            for con in all_cons {
                z::Z3_del_constructor(c, con);
            }
            out.iter()
                .map(|m| Sort {
                    z: self.clone(),
                    raw: nn(*m),
                })
                .collect()
        };
        // The same lookups z3py does after CreateDatatypes:constructor(j), recognizer(j), accessor(j, k).
        let mut result = Vec::new();
        for (spec, sort) in specs.iter().zip(sorts) {
            let mut ctors = Vec::new();
            for (j, ct) in spec.ctors.iter().enumerate() {
                // SAFETY: S1 S2 — sort is the datatype sort just created; the index is within the spec range.
                let (con, rec, accs) = unsafe {
                    let con = nn(z::Z3_get_datatype_sort_constructor(
                        c,
                        sort.raw,
                        j as c_uint,
                    ));
                    let rec = nn(z::Z3_get_datatype_sort_recognizer(c, sort.raw, j as c_uint));
                    let accs: Vec<RawFuncDecl> = (0..ct.fields.len())
                        .map(|k| {
                            nn(z::Z3_get_datatype_sort_constructor_accessor(
                                c,
                                sort.raw,
                                j as c_uint,
                                k as c_uint,
                            ))
                        })
                        .collect();
                    (con, rec, accs)
                };
                ctors.push(DtCtor {
                    ctor: FuncDecl {
                        z: self.clone(),
                        raw: con,
                        name: ct.name.clone(),
                    },
                    rec: FuncDecl {
                        z: self.clone(),
                        raw: rec,
                        name: format!("is-{}", ct.name),
                    },
                    accs: accs
                        .into_iter()
                        .zip(ct.fields.iter())
                        .map(|(raw, (fname, _))| FuncDecl {
                            z: self.clone(),
                            raw,
                            name: fname.clone(),
                        })
                        .collect(),
                });
            }
            result.push(DtSort { sort, ctors });
        }
        result
    }

    /// z3py `z3.Function(name, *sorts)` (the last is the range).
    pub fn func_decl(&self, name: &str, domain: &[Sort], range: &Sort) -> FuncDecl {
        let s = self.sym(name);
        let dom: Vec<RawSort> = domain.iter().map(|d| d.raw).collect();
        // SAFETY: S1 S2 S3.
        let raw = unsafe {
            nn(z::Z3_mk_func_decl(
                self.raw(),
                s,
                dom.len() as c_uint,
                dom.as_ptr(),
                range.raw,
            ))
        };
        FuncDecl {
            z: self.clone(),
            raw,
            name: name.to_string(),
        }
    }
}

impl Default for Z3 {
    fn default() -> Self {
        Z3::new()
    }
}

impl Sort {
    pub fn sexpr(&self) -> String {
        // SAFETY: S1 S4.
        unsafe { take_string(z::Z3_sort_to_string(self.z.raw(), self.raw)) }
    }
    /// Value of `Z3_get_sort_kind` (BOOL=1, INT=2, ARRAY=5, DATATYPE=6).
    pub fn kind_id(&self) -> u32 {
        // SAFETY: S1.
        unsafe { z::Z3_get_sort_kind(self.z.raw(), self.raw) as u32 }
    }
    pub fn is_int(&self) -> bool {
        self.kind_id() == 2
    }
    pub fn is_bool(&self) -> bool {
        self.kind_id() == 1
    }
    /// z3py `sort.name()`: the symbol string.
    pub fn name(&self) -> String {
        let c = self.z.raw();
        // SAFETY: S1 S2 S4 — the sort's name symbol is valid for the context lifetime and the string is copied immediately.
        unsafe {
            let sym = nn(z::Z3_get_sort_name(c, self.raw));
            take_string(z::Z3_get_symbol_string(c, sym))
        }
    }
}

impl FuncDecl {
    pub fn new(z: &Z3, name: &str, domain: &[Sort], range: &Sort) -> FuncDecl {
        z.func_decl(name, domain, range)
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    /// Application `f(args...)` (`Z3_mk_app`). A constant if there are 0 arguments.
    pub fn apply(&self, args: &[Ast]) -> Ast {
        let raw: Vec<RawAst> = args.iter().map(|a| a.raw).collect();
        // SAFETY: S1 S2 S3.
        unsafe {
            self.z.wrap(nn(z::Z3_mk_app(
                self.z.raw(),
                self.raw,
                raw.len() as c_uint,
                raw.as_ptr(),
            )))
        }
    }
    pub fn apply1(&self, a: &Ast) -> Ast {
        self.apply(std::slice::from_ref(a))
    }
}

impl Ast {
    bin_ast!(raw_eq, Z3_mk_eq);
    bin_ast!(raw_lt, Z3_mk_lt);
    bin_ast!(raw_le, Z3_mk_le);
    bin_ast!(raw_gt, Z3_mk_gt);
    bin_ast!(raw_ge, Z3_mk_ge);

    /// z3py comparison `l OP r` (both sides are z3 expressions). Python rule: if the right operand's type is a subclass of the left's,
    /// the reflected method is called first. In z3py IntNumRef (a numeric literal) is a subclass of ArithRef, so
    /// `x >= IntVal(0)` becomes `IntVal(0).__le__(x)` = `(<= 0 x)`. Numeric literals are detected by AST kind
    /// NUMERAL (the criterion by which z3py `_to_expr_ref` picks IntNumRef). Comparison with a Python int is `*_i`.
    // Generalization: a Python comparison operator calls the right operand's reflected method first when the right operand's type is a proper subclass of the left's.
    // The pairs used here are two: ArithRef⊃IntNumRef (numeric literal) and BoolRef⊃QuantifierRef (quantified expression).
    // Example: `BoolVal(False) == ForAll(..)` is `(= forall false)`.
    fn reflect(&self, o: &Ast) -> bool {
        (o.is_numeral() && !self.is_numeral())
            || (o.is_quantifier() && !self.is_quantifier() && self.sort().is_bool())
    }
    pub fn is_quantifier(&self) -> bool {
        self.kind() == 3 // Z3_QUANTIFIER_AST
    }
    pub fn eq(&self, o: &Ast) -> Ast {
        if self.reflect(o) {
            o.raw_eq(self)
        } else {
            self.raw_eq(o)
        }
    }
    pub fn lt(&self, o: &Ast) -> Ast {
        if self.reflect(o) {
            o.raw_gt(self)
        } else {
            self.raw_lt(o)
        }
    }
    pub fn le(&self, o: &Ast) -> Ast {
        if self.reflect(o) {
            o.raw_ge(self)
        } else {
            self.raw_le(o)
        }
    }
    pub fn gt(&self, o: &Ast) -> Ast {
        if self.reflect(o) {
            o.raw_lt(self)
        } else {
            self.raw_gt(o)
        }
    }
    pub fn ge(&self, o: &Ast) -> Ast {
        if self.reflect(o) {
            o.raw_le(self)
        } else {
            self.raw_ge(o)
        }
    }
    pub fn is_numeral(&self) -> bool {
        self.kind() == 0 // Z3_NUMERAL_AST
    }
    bin_ast!(implies, Z3_mk_implies);
    bin_ast!(div, Z3_mk_div);
    bin_ast!(modulo, Z3_mk_mod);
    bin_ast!(select, Z3_mk_select);
    // z3py `a & b`, `a | b`, `a ^ b` on bit-vectors (`BitVecRef.__and__` etc.: one two-argument call each).
    bin_ast!(bvand, Z3_mk_bvand);
    bin_ast!(bvor, Z3_mk_bvor);
    bin_ast!(bvxor, Z3_mk_bvxor);
    // z3py `a << b` (`BitVecRef.__lshift__` → bvshl) and `LShR(a, b)` (logical right shift → bvlshr).
    // Each expands through `bin_ast!`, whose unsafe block carries the SAFETY comment (S1 S2, same-context debug_assert).
    bin_ast!(bvshl, Z3_mk_bvshl);
    bin_ast!(bvlshr, Z3_mk_bvlshr);
    bin_ast!(bvashr, Z3_mk_bvashr);
    // z3py `a + b` and `a * b` on bit-vectors (`BitVecRef.__add__` / `__mul__` → bvadd / bvmul).
    // Each expands through `bin_ast!`, whose unsafe block carries the SAFETY comment (S1 S2, same-context debug_assert).
    bin_ast!(bvadd, Z3_mk_bvadd);
    bin_ast!(bvmul, Z3_mk_bvmul);
    // z3py `Concat(a, b)` on two bit-vectors (`Z3_mk_concat`); z3py folds more arguments from the left.
    // Expands through `bin_ast!`, whose unsafe block carries the SAFETY comment (S1 S2, same-context debug_assert).
    bin_ast!(concat, Z3_mk_concat);

    // IEEE comparisons (false when either side is NaN) and `fp.eq` (IEEE ==, so -0.0 == 0.0 and NaN != NaN).
    bin_ast!(fp_lt, Z3_mk_fpa_lt);
    bin_ast!(fp_le, Z3_mk_fpa_leq);
    bin_ast!(fp_gt, Z3_mk_fpa_gt);
    bin_ast!(fp_ge, Z3_mk_fpa_geq);
    bin_ast!(fp_eq, Z3_mk_fpa_eq);
    /// `fp.add` / `fp.sub` / `fp.mul` / `fp.div` under the rounding mode `rm` (one rounding per operation).
    pub fn fp_arith(&self, op: &str, rm: &Ast, o: &Ast) -> Ast {
        let f = match op {
            "+" => z::Z3_mk_fpa_add,
            "-" => z::Z3_mk_fpa_sub,
            "*" => z::Z3_mk_fpa_mul,
            _ => z::Z3_mk_fpa_div,
        };
        // SAFETY: S1 S2 — rm, self and o are ASTs of this context (rounding mode and two Float64 terms).
        unsafe { self.z.wrap(nn(f(self.z.raw(), rm.raw, self.raw, o.raw))) }
    }
    /// `fp.neg` (sign flip, exact).
    pub fn fp_neg(&self) -> Ast {
        // SAFETY: S1 S2.
        unsafe { self.z.wrap(nn(z::Z3_mk_fpa_neg(self.z.raw(), self.raw))) }
    }
    /// `fp.abs` (clears the sign, exact).
    pub fn fp_abs(&self) -> Ast {
        // SAFETY: S1 S2.
        unsafe { self.z.wrap(nn(z::Z3_mk_fpa_abs(self.z.raw(), self.raw))) }
    }
    pub fn fp_is_nan(&self) -> Ast {
        // SAFETY: S1 S2.
        unsafe { self.z.wrap(nn(z::Z3_mk_fpa_is_nan(self.z.raw(), self.raw))) }
    }
    pub fn fp_is_infinite(&self) -> Ast {
        // SAFETY: S1 S2.
        unsafe {
            self.z
                .wrap(nn(z::Z3_mk_fpa_is_infinite(self.z.raw(), self.raw)))
        }
    }
    pub fn fp_is_zero(&self) -> Ast {
        // SAFETY: S1 S2.
        unsafe {
            self.z
                .wrap(nn(z::Z3_mk_fpa_is_zero(self.z.raw(), self.raw)))
        }
    }
    pub fn fp_sqrt(&self, rm: &Ast) -> Ast {
        // SAFETY: S1 S2 — rm is a rounding mode and self is an FP value in this context.
        unsafe {
            self.z
                .wrap(nn(z::Z3_mk_fpa_sqrt(self.z.raw(), rm.raw, self.raw)))
        }
    }
    /// `fp.roundToIntegral rm self`.
    pub fn fp_round_integral(&self, rm: &Ast) -> Ast {
        // SAFETY: S1 S2 — rm is a rounding-mode AST of this context.
        unsafe {
            self.z.wrap(nn(z::Z3_mk_fpa_round_to_integral(
                self.z.raw(),
                rm.raw,
                self.raw,
            )))
        }
    }
    /// `(_ to_fp 11 53) rm self` for a signed bit-vector `self` (Rust `i as f64`, RNE).
    pub fn fp_from_sbv(&self, rm: &Ast) -> Ast {
        let s = self.z.fp_sort();
        // SAFETY: S1 S2 — rm and the sort belong to this context; self is a bit-vector.
        unsafe {
            self.z.wrap(nn(z::Z3_mk_fpa_to_fp_signed(
                self.z.raw(),
                rm.raw,
                self.raw,
                s.raw,
            )))
        }
    }
    /// `(_ to_fp 11 53) self` for a 64-bit vector `self` (Rust `f64::from_bits`).
    pub fn fp_from_bv(&self) -> Ast {
        let s = self.z.fp_sort();
        // SAFETY: S1 S2 — the sort belongs to this context; self is a 64-bit bit-vector.
        unsafe {
            self.z
                .wrap(nn(z::Z3_mk_fpa_to_fp_bv(self.z.raw(), self.raw, s.raw)))
        }
    }
    /// `fp.to_ieee_bv self`, the 64-bit pattern of a Float64 term (unspecified for NaN; callers guard it).
    pub fn fp_to_ieee_bv(&self) -> Ast {
        // SAFETY: S1 S2 — self is a Float64 term of this context.
        unsafe {
            self.z
                .wrap(nn(z::Z3_mk_fpa_to_ieee_bv(self.z.raw(), self.raw)))
        }
    }
    /// `(_ fp.to_sbv bits) rm self` (defined only where the obligation holds: finite and in range).
    pub fn fp_to_sbv(&self, rm: &Ast, bits: u32) -> Ast {
        // SAFETY: S1 S2 — rm belongs to this context; self is a Float64 term.
        unsafe {
            self.z.wrap(nn(z::Z3_mk_fpa_to_sbv(
                self.z.raw(),
                rm.raw,
                self.raw,
                bits as c_uint,
            )))
        }
    }

    /// z3py `Int2BV(self, bits)`: `Z3_mk_int2bv(ctx, bits, a)`.
    pub fn int2bv(&self, bits: u32) -> Ast {
        // SAFETY: S1 S2 — self is an Int expression of this context.
        unsafe {
            self.z
                .wrap(nn(z::Z3_mk_int2bv(self.z.raw(), bits as c_uint, self.raw)))
        }
    }
    /// z3py `Extract(high, low, self)`: `Z3_mk_extract(ctx, high, low, a)`.
    pub fn extract(&self, high: u32, low: u32) -> Ast {
        // SAFETY: S1 S2 — self is a bit-vector expression of this context.
        unsafe {
            self.z.wrap(nn(z::Z3_mk_extract(
                self.z.raw(),
                high as c_uint,
                low as c_uint,
                self.raw,
            )))
        }
    }
    /// z3py `BV2Int(self, is_signed)`: `Z3_mk_bv2int(ctx, a, is_signed)` (z3py default is unsigned).
    pub fn bv2int(&self, is_signed: bool) -> Ast {
        // SAFETY: S1 S2 — self is a bit-vector expression of this context.
        unsafe {
            self.z
                .wrap(nn(z::Z3_mk_bv2int(self.z.raw(), self.raw, is_signed)))
        }
    }

    /// Python `a != b` → `Z3_mk_distinct(a, b)`.
    pub fn ne(&self, o: &Ast) -> Ast {
        if self.reflect(o) {
            return self.z.distinct(&[o.clone(), self.clone()]);
        }
        self.z.distinct(&[self.clone(), o.clone()])
    }
    pub fn add(&self, o: &Ast) -> Ast {
        self.z.add_n(&[self.clone(), o.clone()])
    }
    pub fn sub(&self, o: &Ast) -> Ast {
        self.z.sub_n(&[self.clone(), o.clone()])
    }
    pub fn mul(&self, o: &Ast) -> Ast {
        self.z.mul_n(&[self.clone(), o.clone()])
    }
    pub fn neg(&self) -> Ast {
        // SAFETY: S1 S2.
        unsafe {
            self.z
                .wrap(nn(z::Z3_mk_unary_minus(self.z.raw(), self.raw)))
        }
    }
    pub fn not(&self) -> Ast {
        // SAFETY: S1 S2.
        unsafe { self.z.wrap(nn(z::Z3_mk_not(self.z.raw(), self.raw))) }
    }
    pub fn store(&self, i: &Ast, v: &Ast) -> Ast {
        // SAFETY: S1 S2.
        unsafe {
            self.z
                .wrap(nn(z::Z3_mk_store(self.z.raw(), self.raw, i.raw, v.raw)))
        }
    }

    // Cases like Python's `x + 1`, `x >= 0` where an integer literal is on the right (promoted to IntVal).
    pub fn add_i(&self, v: i64) -> Ast {
        self.add(&self.z.int(v))
    }
    pub fn sub_i(&self, v: i64) -> Ast {
        self.sub(&self.z.int(v))
    }
    pub fn lt_i(&self, v: i64) -> Ast {
        self.raw_lt(&self.z.int(v))
    }
    pub fn le_i(&self, v: i64) -> Ast {
        self.raw_le(&self.z.int(v))
    }
    /// Python `x != 0` (integer literal, no reflection):`Z3_mk_distinct(x, IntVal(v))`.
    pub fn ne_i(&self, v: i64) -> Ast {
        self.z.distinct(&[self.clone(), self.z.int(v)])
    }
    pub fn gt_i(&self, v: i64) -> Ast {
        self.raw_gt(&self.z.int(v))
    }
    pub fn ge_i(&self, v: i64) -> Ast {
        self.raw_ge(&self.z.int(v))
    }

    // Comparison with a source integer literal (IntVal in verify.py ev): follows the reflection rule.
    pub fn eq_l(&self, v: i64) -> Ast {
        self.eq(&self.z.int(v))
    }
    pub fn lt_l(&self, v: i64) -> Ast {
        self.lt(&self.z.int(v))
    }
    pub fn le_l(&self, v: i64) -> Ast {
        self.le(&self.z.int(v))
    }
    pub fn gt_l(&self, v: i64) -> Ast {
        self.gt(&self.z.int(v))
    }
    pub fn ge_l(&self, v: i64) -> Ast {
        self.ge(&self.z.int(v))
    }

    /// z3py `ast.sexpr()` (`Z3_ast_to_string`).
    pub fn sexpr(&self) -> String {
        // SAFETY: S1 S4.
        unsafe { take_string(z::Z3_ast_to_string(self.z.raw(), self.raw)) }
    }
    pub fn id(&self) -> u32 {
        // SAFETY: S1.
        unsafe { z::Z3_get_ast_id(self.z.raw(), self.raw) as u32 }
    }
    /// The benchmark text of this one formula with no assumptions, printed from a copy in a scratch context (proof_cache.py
    /// `key_text`): `Z3_benchmark_to_smtlib_string(scratch, "benchmark generated from python API", "", "unknown", "", 0, [], f)`.
    /// The printer names a subterm with `let` when its reference count is above one, and in this context other live terms
    /// (and the solver's) add references, so the text would depend on what else was built. The scratch context is
    /// reference counted and holds nothing else; the copy is released right after printing.
    pub fn benchmark(&self) -> String {
        let name = CString::new("benchmark generated from python API").unwrap();
        let empty = CString::new("").unwrap();
        let status = CString::new("unknown").unwrap();
        SCRATCH.with(|slot| {
            let mut slot = slot.borrow_mut();
            let sc = slot.get_or_insert_with(new_scratch);
            // SAFETY: S1 S4 — the strings outlive the call; no assumption array is read (count 0). `sc.0` is a live rc context
            // owned by this thread; the copy is referenced (inc_ref) while it is printed, the text is copied out before
            // dec_ref, and nothing else keeps a pointer to the copy.
            unsafe {
                let c = nn(z::Z3_translate(self.z.raw(), self.raw, sc.0));
                z::Z3_inc_ref(sc.0, c);
                let t = take_string(z::Z3_benchmark_to_smtlib_string(
                    sc.0,
                    name.as_ptr(),
                    empty.as_ptr(),
                    status.as_ptr(),
                    empty.as_ptr(),
                    0,
                    std::ptr::null(),
                    c,
                ));
                z::Z3_dec_ref(sc.0, c);
                t
            }
        })
    }
    fn kind(&self) -> u32 {
        // SAFETY: S1.
        unsafe { z::Z3_get_ast_kind(self.z.raw(), self.raw) as u32 }
    }
    /// z3py `a.eq(b)` (structural identity).
    pub fn same(&self, o: &Ast) -> bool {
        // SAFETY: S1.
        unsafe { z::Z3_is_eq_ast(self.z.raw(), self.raw, o.raw) }
    }
    pub fn sort(&self) -> Sort {
        // SAFETY: S1 S2.
        Sort {
            z: self.z.clone(),
            raw: unsafe { nn(z::Z3_get_sort(self.z.raw(), self.raw)) },
        }
    }
    pub fn simplify(&self) -> Ast {
        // SAFETY: S1 S2.
        unsafe { self.z.wrap(nn(z::Z3_simplify(self.z.raw(), self.raw))) }
    }
    /// Is this the literal `true` (`z3.is_true`)?
    pub fn is_true(&self) -> bool {
        // SAFETY: S1 — for an AST that is not a bool value, L_UNDEF is returned.
        (unsafe { z::Z3_get_bool_value(self.z.raw(), self.raw) }) as i32 == LBOOL_TRUE
    }
    /// Is this the literal `false`?
    pub fn is_false(&self) -> bool {
        // SAFETY: S1.
        (unsafe { z::Z3_get_bool_value(self.z.raw(), self.raw) }) as i32 == LBOOL_FALSE
    }
    fn num_args(&self) -> u32 {
        // SAFETY: S1 S2 — called only after the caller has confirmed kind()==APP.
        unsafe {
            let app = nn(z::Z3_to_app(self.z.raw(), self.raw));
            z::Z3_get_app_num_args(self.z.raw(), app) as u32
        }
    }
    fn arg(&self, i: u32) -> Ast {
        // SAFETY: S1 S2 — kind()==APP and i < num_args().
        unsafe {
            let app = nn(z::Z3_to_app(self.z.raw(), self.raw));
            self.z
                .wrap(nn(z::Z3_get_app_arg(self.z.raw(), app, i as c_uint)))
        }
    }
    /// Structural equality modulo names of single integer binders.
    /// Z3 represents bound occurrences by de Bruijn index, so distinct
    /// free constants and different nesting depths remain distinct.
    pub(crate) fn alpha_eq(&self, other: &Ast) -> bool {
        let c = self.z.raw();
        if c != other.z.raw() {
            return false;
        }
        let mut seen = HashSet::new();
        let mut work = vec![(self.clone(), other.clone())];
        while let Some((a, b)) = work.pop() {
            if a.same(&b) || !seen.insert((a.id(), b.id())) {
                continue;
            }
            if a.is_quantifier() && b.is_quantifier() {
                // SAFETY: S1 S2. Inspect the sort only for a single binder.
                let binder = |q: &Ast| unsafe {
                    if z::Z3_is_lambda(c, q.raw) || z::Z3_get_quantifier_num_bound(c, q.raw) != 1 {
                        return None;
                    }
                    let sort = Sort {
                        z: q.z.clone(),
                        raw: nn(z::Z3_get_quantifier_bound_sort(c, q.raw, 0)),
                    };
                    sort.is_int().then(|| z::Z3_is_quantifier_forall(c, q.raw))
                };
                if !binder(&a).is_some_and(|kind| binder(&b) == Some(kind)) {
                    return false;
                }
                work.push((a.body(), b.body()));
                continue;
            }
            if a.kind() != K_APP || b.kind() != K_APP || a.num_args() != b.num_args() {
                return false;
            }
            // SAFETY: S1 S2. Both terms are applications in the same context.
            let decl = |q: &Ast| unsafe { nn(z::Z3_get_app_decl(c, nn(z::Z3_to_app(c, q.raw)))) };
            if decl(&a) != decl(&b) {
                return false;
            }
            work.extend((0..a.num_args()).map(|i| (a.arg(i), b.arg(i))));
        }
        true
    }
    /// A premise selection hint only. Equal bodies do not imply equal
    /// quantifiers (the quantifier kinds or sorts may differ).
    pub(crate) fn same_quantifier_body(&self, other: &Ast) -> bool {
        self.is_quantifier() && other.is_quantifier() && self.body().same(&other.body())
    }
    /// Instantiate guarded universals at one arbitrary index. Keep the
    /// guards intact, including at gaps between adjacent intervals.
    pub(crate) fn range_instances<'a>(
        &self,
        pc: impl Iterator<Item = &'a Ast>,
        same_range: bool,
    ) -> Option<(Vec<Ast>, Ast)> {
        fn ranged(q: &Ast) -> Option<Ast> {
            if !q.is_quantifier() {
                return None;
            }
            let c = q.z.raw();
            // SAFETY: S1 S2. Check the binder count before reading its sort.
            let sort = unsafe {
                if !z::Z3_is_quantifier_forall(c, q.raw)
                    || z::Z3_get_quantifier_num_bound(c, q.raw) != 1
                {
                    return None;
                }
                Sort {
                    z: q.z.clone(),
                    raw: nn(z::Z3_get_quantifier_bound_sort(c, q.raw, 0)),
                }
            };
            if !sort.is_int() {
                return None;
            }
            let body = q.body();
            (body.decl_name().as_deref() == Some("=>") && body.num_args() == 2).then_some(body)
        }
        let goal = ranged(self)?;
        let range = goal.arg(0);
        let mut premises = pc
            .filter_map(ranged)
            .filter(|p| !same_range || p.arg(0).same(&range));
        let first = premises.next()?;
        let index = self.z.fresh_int_const("index");
        let at = |body: Ast| body.bind(std::slice::from_ref(&index));
        let mut local = vec![at(first)];
        if !same_range {
            local.extend(premises.map(at));
        }
        Some((local, at(goal)))
    }
    /// This term with its free de Bruijn variables replaced by `terms`, given in binder order. The terms must be
    /// closed (no free variable of their own) and of the binders' sorts.
    fn bind(&self, terms: &[Ast]) -> Ast {
        // Z3 numbers the last binder 0.
        let to: Vec<RawAst> = terms.iter().rev().map(|a| a.raw).collect();
        // SAFETY: S1 S2 S3. Z3 shifts the closed terms through nested binders.
        unsafe {
            self.z.wrap(nn(z::Z3_substitute_vars(
                self.z.raw(),
                self.raw,
                to.len() as c_uint,
                to.as_ptr(),
            )))
        }
    }

    /// The body of a `forall` (true) or `exists` (false) whose binders are all integers, and the binder names.
    pub(crate) fn int_quantifier(&self) -> Option<(bool, Vec<String>)> {
        if !self.is_quantifier() {
            return None;
        }
        let c = self.z.raw();
        // SAFETY: S1 S2 S4 — kind()==QUANTIFIER; i < num_bound; the string is copied immediately.
        unsafe {
            if z::Z3_is_lambda(c, self.raw) {
                return None;
            }
            let mut names = Vec::new();
            for i in 0..z::Z3_get_quantifier_num_bound(c, self.raw) {
                let sort = Sort {
                    z: self.z.clone(),
                    raw: nn(z::Z3_get_quantifier_bound_sort(c, self.raw, i)),
                };
                if !sort.is_int() {
                    return None;
                }
                let sym = nn(z::Z3_get_quantifier_bound_name(c, self.raw, i));
                names.push(take_string(z::Z3_get_symbol_string(c, sym)));
            }
            Some((z::Z3_is_quantifier_forall(c, self.raw), names))
        }
    }

    /// The body of a quantifier with its binders replaced by `terms` (see `bind`).
    pub(crate) fn instance(&self, terms: &[Ast]) -> Ast {
        self.body().bind(terms)
    }

    /// The operands of a conjunction.
    pub(crate) fn and_args(&self) -> Option<Vec<Ast>> {
        self.decl_is(z::DeclKind::And).then(|| self.children())
    }

    /// Append the conjuncts of this formula to `out` in order, nested conjunctions flattened.
    pub(crate) fn conjuncts(&self, out: &mut Vec<Ast>) {
        match self.and_args() {
            Some(args) => args.iter().for_each(|a| a.conjuncts(out)),
            None => out.push(self.clone()),
        }
    }

    /// The two sides of an implication.
    pub(crate) fn implies_args(&self) -> Option<(Ast, Ast)> {
        (self.decl_is(z::DeclKind::Implies) && self.num_args() == 2)
            .then(|| (self.arg(0), self.arg(1)))
    }

    /// Bind the variables `holes` of the pattern `self` so that it becomes the closed term `fact`. A numeral or a
    /// quantifier matches only itself.
    pub(crate) fn matches(&self, fact: &Ast, holes: &[Ast], bound: &mut [Option<Ast>]) -> bool {
        if let Some(i) = holes.iter().position(|h| h.same(self)) {
            return match &bound[i] {
                Some(t) => t.same(fact),
                None => {
                    bound[i] = Some(fact.clone());
                    fact.sort().is_int()
                }
            };
        }
        if self.kind() != K_APP || fact.kind() != K_APP || self.num_args() == 0 {
            return self.same(fact);
        }
        let c = self.z.raw();
        // SAFETY: S1 S2 — both are applications of the same context.
        let decl = |q: &Ast| unsafe { nn(z::Z3_get_app_decl(c, nn(z::Z3_to_app(c, q.raw)))) };
        decl(self) == decl(fact)
            && self.num_args() == fact.num_args()
            && (0..self.num_args()).all(|i| self.arg(i).matches(&fact.arg(i), holes, bound))
    }

    fn body(&self) -> Ast {
        // SAFETY: S1 S2 — kind()==QUANTIFIER.
        unsafe {
            self.z
                .wrap(nn(z::Z3_get_quantifier_body(self.z.raw(), self.raw)))
        }
    }
    /// every term of every pattern of a quantifier (R-6-3 triggers)
    fn pattern_terms(&self) -> Vec<Ast> {
        let c = self.z.raw();
        let mut out = Vec::new();
        // SAFETY: S1 S2 — kind()==QUANTIFIER; i < num_patterns, j < num_terms.
        unsafe {
            for i in 0..z::Z3_get_quantifier_num_patterns(c, self.raw) {
                let p = nn(z::Z3_get_quantifier_pattern_ast(c, self.raw, i));
                for j in 0..z::Z3_get_pattern_num_terms(c, p) {
                    out.push(self.z.wrap(nn(z::Z3_get_pattern(c, p, j))));
                }
            }
        }
        out
    }

    /// Can this term appear in a z3 pattern? z3 refuses boolean connectives, equality, `distinct` and `ite`
    /// (basic-family kinds Eq..Oeq) anywhere inside a pattern term and then fails the whole quantifier.
    fn pattern_safe(&self) -> bool {
        let c = self.z.raw();
        let mut seen: HashSet<u32> = HashSet::new();
        let mut stack = vec![self.clone()];
        while let Some(t) = stack.pop() {
            if t.kind() != K_APP || !seen.insert(t.id()) {
                continue;
            }
            // SAFETY: S1 S2 — kind()==APP.
            let k = unsafe {
                z::Z3_get_decl_kind(c, nn(z::Z3_get_app_decl(c, nn(z::Z3_to_app(c, t.raw)))))
            } as u32;
            if (z::DeclKind::Eq as u32..=z::DeclKind::Oeq as u32).contains(&k) {
                return false;
            }
            stack.extend(t.children());
        }
        true
    }

    /// z3py `z3.is_app`: kind APP or NUMERAL.
    pub fn is_app(&self) -> bool {
        let k = self.kind();
        k == 0 || k == K_APP
    }
    /// z3py `children()` (APP only; numeric literals and quantifiers give an empty list).
    pub fn children(&self) -> Vec<Ast> {
        if self.kind() != K_APP {
            return Vec::new();
        }
        (0..self.num_args()).map(|i| self.arg(i)).collect()
    }
    /// z3py `v.decl().name()` (APP only).
    pub fn decl_name(&self) -> Option<String> {
        if self.kind() != K_APP {
            return None;
        }
        let c = self.z.raw();
        // SAFETY: S1 S2 S4 — after confirming kind()==APP; the string is copied immediately.
        unsafe {
            let app = nn(z::Z3_to_app(c, self.raw));
            let d = nn(z::Z3_get_app_decl(c, app));
            let sym = nn(z::Z3_get_decl_name(c, d));
            Some(take_string(z::Z3_get_symbol_string(c, sym)))
        }
    }
    /// Decimal string of a numeric literal (the value z3py `as_long()` reads, arbitrary length). None if not a numeric literal.
    pub fn numeral_string(&self) -> Option<String> {
        if self.kind() != 0 {
            return None;
        }
        // SAFETY: S1 S4 — after confirming kind NUMERAL; the string is copied immediately.
        Some(unsafe { take_string(z::Z3_get_numeral_string(self.z.raw(), self.raw)) })
    }

    /// z3py `z3.substitute(t, (from_i, to_i)...)`.
    pub fn substitute(&self, from: &[Ast], to: &[Ast]) -> Ast {
        assert_eq!(from.len(), to.len());
        let f: Vec<RawAst> = from.iter().map(|a| a.raw).collect();
        let t: Vec<RawAst> = to.iter().map(|a| a.raw).collect();
        // SAFETY: S1 S2 S3.
        unsafe {
            self.z.wrap(nn(z::Z3_substitute(
                self.z.raw(),
                self.raw,
                f.len() as c_uint,
                f.as_ptr(),
                t.as_ptr(),
            )))
        }
    }

    /// `self` with every conversion `to_fp(rm, int2bv(x))` replaced by `cast(x', width)`, also under quantifiers, where
    /// `x'` is `x` rewritten the same way (`Z3_substitute` leaves a term with a quantifier's variable unchanged, so the
    /// term is rebuilt). `memo` maps a term id to its image; `seen` records each replaced width and whether its
    /// operand mentions a quantifier's variable. Quantifier patterns keep their terms: they only steer instantiation.
    pub fn replace_int_to_fp(
        &self,
        rm: &Ast,
        cast: &dyn Fn(&Ast, u32) -> Ast,
        memo: &mut HashMap<u32, Ast>,
        seen: &mut Vec<(u32, bool)>,
    ) -> Ast {
        if let Some(done) = memo.get(&self.id()) {
            return done.clone();
        }
        let out = match self.kind() {
            K_APP => {
                let args = self.children();
                if let Some((x, width)) = self.int_to_fp_operand(rm) {
                    seen.push((width, x.has_var()));
                    cast(&x.replace_int_to_fp(rm, cast, memo, seen), width)
                } else {
                    let new: Vec<Ast> = args
                        .iter()
                        .map(|a| a.replace_int_to_fp(rm, cast, memo, seen))
                        .collect();
                    if args.iter().zip(&new).all(|(a, b)| a.id() == b.id()) {
                        self.clone()
                    } else {
                        self.update(&new)
                    }
                }
            }
            K_QUANTIFIER => {
                let body = self.body();
                let new = body.replace_int_to_fp(rm, cast, memo, seen);
                if new.id() == body.id() {
                    self.clone()
                } else {
                    self.update(std::slice::from_ref(&new))
                }
            }
            _ => self.clone(),
        };
        memo.insert(self.id(), out.clone());
        out
    }

    /// The same formula with every binder `name!qN` / `name!dkN` / `name!djN` renamed by `source_name`. z3 keeps bound
    /// occurrences as de Bruijn indices, so only the names change and the meaning cannot. Two copies of one source
    /// formula (an invariant assumed and the same one to prove) then are one term; with different names z3 sees two
    /// and has to find every existential witness again.
    pub fn source_named(&self) -> Ast {
        self.source_named_in(&mut HashMap::new()).0
    }

    /// The renamed term and the number of quantifiers on its deepest path.
    fn source_named_in(&self, memo: &mut HashMap<u32, (Ast, u32)>) -> (Ast, u32) {
        if let Some(done) = memo.get(&self.id()) {
            return done.clone();
        }
        let out = if self.is_quantifier() {
            let (body, inner) = self.body().source_named_in(memo);
            (self.renamed_quantifier(&body, inner + 1), inner + 1)
        } else if self.kind() == K_APP {
            let args = self.children();
            let mut height = 0;
            let new: Vec<Ast> = args
                .iter()
                .map(|a| {
                    let (x, h) = a.source_named_in(memo);
                    height = height.max(h);
                    x
                })
                .collect();
            if args.iter().zip(&new).all(|(a, b)| a.same(b)) {
                (self.clone(), height)
            } else {
                (self.update(&new), height)
            }
        } else {
            (self.clone(), 0)
        };
        memo.insert(self.id(), out.clone());
        out
    }

    /// This quantifier over `body`, its binders under their source names (patterns and weight kept).
    fn renamed_quantifier(&self, body: &Ast, height: u32) -> Ast {
        let c = self.z.raw();
        // SAFETY: S1 S2 S3 — kind()==QUANTIFIER; the indices are below the counts z3 reports, the arrays are
        // borrowed only for the call, and the body keeps the sort and the de Bruijn indices of the old one.
        unsafe {
            if z::Z3_is_lambda(c, self.raw) {
                return self.update(std::slice::from_ref(body));
            }
            let n = z::Z3_get_quantifier_num_bound(c, self.raw);
            let sorts: Vec<_> = (0..n)
                .map(|i| nn(z::Z3_get_quantifier_bound_sort(c, self.raw, i)))
                .collect();
            let names: Vec<RawSymbol> = (0..n)
                .map(|i| {
                    let sym = nn(z::Z3_get_quantifier_bound_name(c, self.raw, i));
                    let name = take_string(z::Z3_get_symbol_string(c, sym));
                    source_name(&name, height).map_or(sym, |n| self.z.sym(&n))
                })
                .collect();
            let pats: Vec<RawPattern> = (0..z::Z3_get_quantifier_num_patterns(c, self.raw))
                .map(|i| nn(z::Z3_get_quantifier_pattern_ast(c, self.raw, i)))
                .collect();
            self.z.wrap(nn(z::Z3_mk_quantifier(
                c,
                z::Z3_is_quantifier_forall(c, self.raw),
                z::Z3_get_quantifier_weight(c, self.raw),
                pats.len() as c_uint,
                pats.as_ptr(),
                n,
                sorts.as_ptr(),
                names.as_ptr(),
                body.raw,
            )))
        }
    }

    /// The operand and width if `self` is `to_fp(rm, int2bv(x))`.
    fn int_to_fp_operand(&self, rm: &Ast) -> Option<(Ast, u32)> {
        let args = self.children();
        let [mode, bv] = args.as_slice() else {
            return None;
        };
        if mode.id() != rm.id() || !self.decl_is(z::DeclKind::FpaToFp) || bv.kind() != K_APP {
            return None;
        }
        match bv.children().as_slice() {
            // SAFETY: S1 S2 — bv is a bit-vector, so its sort has a width.
            [x] if bv.decl_is(z::DeclKind::Int2bv) => Some((x.clone(), unsafe {
                z::Z3_get_bv_sort_size(self.z.raw(), bv.sort().raw)
            })),
            _ => None,
        }
    }

    /// The application with new arguments, or the quantifier with a new body (`Z3_update_term`).
    fn update(&self, args: &[Ast]) -> Ast {
        let raw: Vec<RawAst> = args.iter().map(|a| a.raw).collect();
        // SAFETY: S1 S2 S3 — as many arguments as the term has (one for a quantifier), of the same sorts.
        unsafe {
            self.z.wrap(nn(z::Z3_update_term(
                self.z.raw(),
                self.raw,
                raw.len() as c_uint,
                raw.as_ptr(),
            )))
        }
    }

    /// kind()==APP and the declaration is the built-in `kind`.
    fn decl_is(&self, kind: z::DeclKind) -> bool {
        let c = self.z.raw();
        // SAFETY: S1 S2 — kind()==APP is checked first.
        self.kind() == K_APP
            && unsafe {
                z::Z3_get_decl_kind(c, nn(z::Z3_get_app_decl(c, nn(z::Z3_to_app(c, self.raw)))))
            } == kind
    }

    /// Does a quantifier's variable occur in this quantifier-free term?
    fn has_var(&self) -> bool {
        let mut seen: HashSet<u32> = HashSet::new();
        let mut todo: Vec<Ast> = vec![self.clone()];
        while let Some(n) = todo.pop() {
            if n.kind() == K_VAR {
                return true;
            }
            if seen.insert(n.id()) {
                todo.extend(n.children());
            }
        }
        false
    }

    /// R-8-3: does the term `t` (hash-consed, so the same term has the same id) occur within `self`
    /// (descending into quantifier bodies)?
    pub fn has_subterm(&self, t: &Ast) -> bool {
        let want = t.id();
        let mut seen: HashSet<u32> = HashSet::new();
        let mut todo: Vec<Ast> = vec![self.clone()];
        while let Some(n) = todo.pop() {
            if n.id() == want {
                return true;
            }
            if !seen.insert(n.id()) {
                continue;
            }
            match n.kind() {
                K_APP => {
                    for i in 0..n.num_args() {
                        todo.push(n.arg(i));
                    }
                }
                K_QUANTIFIER => todo.push(n.body()),
                _ => {}
            }
        }
        false
    }

    /// The possible values of a field projection `self` with datatype accessors over constructors
    /// resolved: `acc_k(C(x0, .., xn))` is `xk`, `acc(ite(c, x, y))` is the values of `acc(x)` and `acc(y)` (each `c` is
    /// pushed to `conds`), recursively through nested accessors. A term that does not resolve is its own value. None
    /// when more than `cap` values arise.
    pub fn proj_alts(&self, conds: &mut Vec<Ast>, cap: usize) -> Option<Vec<Ast>> {
        let c = self.z.raw();
        if self.kind() != K_APP || self.num_args() != 1 {
            return Some(vec![self.clone()]);
        }
        // SAFETY: S1 S2 — kind()==APP checked above.
        let acc = unsafe { nn(z::Z3_get_app_decl(c, nn(z::Z3_to_app(c, self.raw)))) };
        // SAFETY: S1 S2.
        if unsafe { z::Z3_get_decl_kind(c, acc) } != z::DeclKind::DtAccessor {
            return Some(vec![self.clone()]);
        }
        let mut out = Vec::new();
        let mut todo: Vec<Ast> = self.arg(0).proj_alts(conds, cap)?;
        while let Some(inner) = todo.pop() {
            if out.len() + todo.len() > cap {
                return None;
            }
            if inner.kind() == K_APP
                && inner.decl_name().as_deref() == Some("if")
                && inner.num_args() == 3
            {
                conds.push(inner.arg(0));
                todo.push(inner.arg(1));
                todo.push(inner.arg(2));
                continue;
            }
            let mut hit = None;
            if inner.kind() == K_APP {
                // SAFETY: S1 S2 — kind()==APP; the sort is a datatype when the decl kind is DtConstructor, and the
                // indices stay within the counts Z3 reports.
                unsafe {
                    let ctor = nn(z::Z3_get_app_decl(c, nn(z::Z3_to_app(c, inner.raw))));
                    if z::Z3_get_decl_kind(c, ctor) == z::DeclKind::DtConstructor {
                        let sort = nn(z::Z3_get_sort(c, inner.raw));
                        for j in 0..z::Z3_get_datatype_sort_num_constructors(c, sort) {
                            let cj = nn(z::Z3_get_datatype_sort_constructor(c, sort, j));
                            if !z::Z3_is_eq_func_decl(c, cj, ctor) {
                                continue;
                            }
                            for k in 0..inner.num_args() {
                                let ak = nn(z::Z3_get_datatype_sort_constructor_accessor(
                                    c,
                                    sort,
                                    j,
                                    k as c_uint,
                                ));
                                if z::Z3_is_eq_func_decl(c, ak, acc) {
                                    hit = Some(inner.arg(k));
                                }
                            }
                        }
                    }
                }
            }
            match hit {
                Some(x) => out.extend(x.proj_alts(conds, cap)?),
                // SAFETY: S1 S2 — `acc` is a unary decl of this context and `inner` has its domain sort.
                None => out.push(unsafe { self.z.wrap(nn(z::Z3_mk_app(c, acc, 1, &inner.raw))) }),
            }
        }
        Some(out)
    }

    /// Whether `self` is a constructor, `ite` or datatype accessor application, so a projection of it
    /// may resolve through `proj_alts`.
    fn resolvable(&self) -> bool {
        if self.kind() != K_APP {
            return false;
        }
        if self.decl_name().as_deref() == Some("if") {
            return true;
        }
        let c = self.z.raw();
        // SAFETY: S1 S2 — kind()==APP checked above.
        unsafe {
            let d = nn(z::Z3_get_app_decl(c, nn(z::Z3_to_app(c, self.raw))));
            matches!(
                z::Z3_get_decl_kind(c, d),
                z::DeclKind::DtConstructor | z::DeclKind::DtAccessor
            )
        }
    }

    fn user_projection(&self) -> bool {
        debug_assert_eq!(self.kind(), K_APP);
        let c = self.z.raw();
        // SAFETY: S1 S2 — callers check kind()==APP.
        unsafe {
            let d = nn(z::Z3_get_app_decl(c, nn(z::Z3_to_app(c, self.raw))));
            matches!(
                z::Z3_get_decl_kind(c, d),
                z::DeclKind::Uninterpreted | z::DeclKind::DtAccessor
            )
        }
    }

    /// Visit free constants once, including those under quantified contracts.
    /// Sharing the visited set across roots excludes all symbols in the entry state.
    pub(crate) fn free_constants(&self, seen: &mut HashSet<u32>, out: &mut Vec<Ast>) {
        let mut todo = vec![self.clone()];
        while let Some(n) = todo.pop() {
            if !seen.insert(n.id()) {
                continue;
            }
            match n.kind() {
                K_APP if n.num_args() == 0 && n.user_projection() => out.push(n),
                K_APP => todo.extend((0..n.num_args()).map(|i| n.arg(i))),
                K_QUANTIFIER => {
                    todo.push(n.body());
                    todo.extend(n.pattern_terms());
                }
                _ => {}
            }
        }
    }

    /// The atoms of `self`, added to `out`, descending into quantifier bodies and patterns. An atom is an
    /// uninterpreted constant or an uninterpreted unary function or datatype accessor (a field or buffer projection)
    /// applied to an atom,
    /// taken maximal; it is stored as the ids of its chain from the constant outwards. Returns whether a quantifier
    /// occurs.
    pub fn user_atoms(&self, out: &mut HashSet<Vec<u32>>) -> bool {
        let chain = |n: &Ast| -> Option<Vec<u32>> {
            let mut ids = Vec::new();
            let mut cur = n.clone();
            loop {
                if cur.kind() != K_APP || !cur.user_projection() {
                    return None;
                }
                ids.push(cur.id());
                match cur.num_args() {
                    0 => break,
                    1 => cur = cur.arg(0),
                    _ => return None,
                }
            }
            ids.reverse();
            Some(ids)
        };
        let mut seen: HashSet<u32> = HashSet::new();
        let mut todo: Vec<Ast> = vec![self.clone()];
        let mut quant = false;
        while let Some(n) = todo.pop() {
            if !seen.insert(n.id()) {
                continue;
            }
            match n.kind() {
                K_APP => {
                    if let Some(ids) = chain(&n) {
                        out.insert(ids);
                        continue;
                    }
                    // A field read of a field update (`Held.turns(Held(t', Held.pl h, ..))`) has the
                    // atoms of the selected field only, not of its siblings
                    if n.num_args() == 1 && Self::resolvable(&n.arg(0)) {
                        let mut conds = Vec::new();
                        if let Some(alts) = n.proj_alts(&mut conds, 64) {
                            if !(alts.len() == 1 && alts[0].same(&n)) {
                                todo.extend(alts);
                                todo.extend(conds);
                                continue;
                            }
                        }
                    }
                    for i in 0..n.num_args() {
                        todo.push(n.arg(i));
                    }
                }
                K_QUANTIFIER => {
                    quant = true;
                    todo.push(n.body());
                    todo.extend(n.pattern_terms());
                }
                _ => {}
            }
        }
        quant
    }

    /// verify.py `_occurs(t, c)`: does constant `c` occur within `self` (descending into quantifier bodies)?
    pub fn occurs(&self, c: &Ast) -> bool {
        let mut seen: HashSet<u32> = HashSet::new();
        let mut todo: Vec<Ast> = vec![self.clone()];
        while let Some(n) = todo.pop() {
            if !seen.insert(n.id()) {
                continue;
            }
            match n.kind() {
                K_APP => {
                    let na = n.num_args();
                    if na == 0 && n.same(c) {
                        return true;
                    }
                    for i in 0..na {
                        todo.push(n.arg(i));
                    }
                }
                K_QUANTIFIER => {
                    todo.push(n.body());
                    todo.extend(n.pattern_terms()); // R-6-3: a trigger may use an outer constant the body does not
                }
                _ => {}
            }
        }
        false
    }

    /// does an application of a function named in `names` with at least `min_args` arguments occur within
    /// `self` (descending into quantifier bodies and triggers, as `occurs`)?
    pub fn applies_any(&self, names: &HashSet<&str>, min_args: usize) -> bool {
        let mut seen: HashSet<u32> = HashSet::new();
        let mut todo: Vec<Ast> = vec![self.clone()];
        while let Some(n) = todo.pop() {
            if !seen.insert(n.id()) {
                continue;
            }
            match n.kind() {
                K_APP => {
                    let na = n.num_args();
                    if na as usize >= min_args
                        && n.decl_name().map_or(false, |d| names.contains(d.as_str()))
                    {
                        return true;
                    }
                    for i in 0..na {
                        todo.push(n.arg(i));
                    }
                }
                K_QUANTIFIER => {
                    todo.push(n.body());
                    todo.extend(n.pattern_terms());
                }
                _ => {}
            }
        }
        false
    }
}

// ---------------------------------------------------------------------------------------------
// Datatype spec/result
// ---------------------------------------------------------------------------------------------

pub struct DtCtorSpec {
    pub name: String,
    /// (field (accessor) name, field sort)
    pub fields: Vec<(String, Sort)>,
}
pub struct DtSpec {
    pub name: String,
    pub ctors: Vec<DtCtorSpec>,
}
pub struct DtCtor {
    pub ctor: FuncDecl,
    pub rec: FuncDecl,
    pub accs: Vec<FuncDecl>,
}
pub struct DtSort {
    pub sort: Sort,
    pub ctors: Vec<DtCtor>,
}

// ---------------------------------------------------------------------------------------------
// Solver
// ---------------------------------------------------------------------------------------------

/// Z3 accounts for heap allocations across all proof workers in the process.
const MEMORY_CAP_BYTES: u64 = 2048 * 1024 * 1024;

struct InFlight {
    ctx: RawCtx,
    solver: RawSolver,
    cap: u64,
    /// The watcher has passed over this check once.
    seen: bool,
    stopped: bool,
}

// SAFETY: S7 — the watcher may only interrupt the solver while holding CHECKS.
// Ownership and all other uses of both handles stay on the checking thread.
unsafe impl Send for InFlight {}

static CHECKS: Mutex<Vec<InFlight>> = Mutex::new(Vec::new());

fn watch_memory() {
    loop {
        std::thread::sleep(Duration::from_millis(20));
        crate::progress::report_due();
        let mut checks = CHECKS.lock().unwrap();
        if checks.is_empty() {
            continue;
        }
        // SAFETY: the process-wide allocation counter can be read during parallel checks.
        let bytes = unsafe { z::Z3_get_estimated_alloc_size() };
        for check in checks.iter_mut() {
            // Not in a check's first period: `Z3_solver_check` clears a cancel that arrives before it has pushed
            // its resource limit, and then ignores later interrupts and its own timer.
            if std::mem::replace(&mut check.seen, true) && bytes > check.cap {
                // SAFETY: S7 — interrupt only this check. Repeat while over budget because
                // an interrupt just before the solver enters check has no effect.
                unsafe { z::Z3_solver_interrupt(check.ctx, check.solver) };
                check.stopped = true;
            }
        }
    }
}

pub struct Solver {
    z: Z3,
    raw: RawSolver,
    /// (timeout, rlimit, seed) as set on `raw`, for the query copy made by `check`
    opts: (u32, Option<u32>, Option<u32>),
    /// The context and solver of the last `check` when the shared check was unknown. The query
    /// is copied into a fresh context that holds only the sorts and declarations its terms reach, so the datatypes,
    /// terms and ids built for the rest of the crate do not change how the solver searches.
    iso: Option<(Z3, RawSolver)>,
    /// The rlimit cap of the shared-context first check of a query with an rlimit (`SHARED_FIRST_RL`; a test
    /// lowers it with `set_shared_first_rlimit` to reach the capped-retry path with a small query).
    first_cap: u32,
    memory_cap: u64,
    memory_stopped: bool,
    pub(crate) shared_timeout: bool,
}

/// A solver of `z` with these options (inc_ref'd; the caller dec_refs it).
fn mk_solver_raw(z: &Z3, timeout_ms: u32, rlimit: Option<u32>, seed: Option<u32>) -> RawSolver {
    let key = z.sym("timeout");
    let rkey = rlimit.map(|_| z.sym("rlimit"));
    let skey = seed.map(|_| z.sym("random_seed"));
    let c = z.raw();
    // SAFETY: S1 S5 — the solver gets inc_ref right after creation (its owner dec_refs it), params get dec_ref right after set.
    // The symbols (key/rkey/skey) were made in the same context (S1).
    unsafe {
        let s = nn(z::Z3_mk_solver(c));
        z::Z3_solver_inc_ref(c, s);
        let p = nn(z::Z3_mk_params(c));
        z::Z3_params_inc_ref(c, p);
        z::Z3_params_set_uint(c, p, key, timeout_ms as c_uint);
        if let (Some(k), Some(r)) = (rkey, rlimit) {
            z::Z3_params_set_uint(c, p, k, r as c_uint);
        }
        if let (Some(k), Some(sd)) = (skey, seed) {
            z::Z3_params_set_uint(c, p, k, sd as c_uint);
        }
        z::Z3_solver_set_params(c, s, p);
        z::Z3_params_dec_ref(c, p);
        s
    }
}

impl Solver {
    /// z3py `s = Solver(); s.set("timeout", ms)`.
    pub fn new(z: &Z3, timeout_ms: u32) -> Solver {
        Solver::with_options(z, timeout_ms, None, None)
    }

    /// z3py `s.set("timeout", t)`, (if present) `s.set("rlimit", r)`, (if present) `s.set("random_seed", s)`, in this order.
    pub fn with_options(z: &Z3, timeout_ms: u32, rlimit: Option<u32>, seed: Option<u32>) -> Solver {
        let raw = mk_solver_raw(z, timeout_ms, rlimit, seed);
        Solver {
            z: z.clone(),
            raw,
            opts: (timeout_ms, rlimit, seed),
            iso: None,
            first_cap: SHARED_FIRST_RL,
            memory_cap: MEMORY_CAP_BYTES,
            memory_stopped: false,
            shared_timeout: false,
        }
    }
    /// The rlimit cap of the shared-context first check (default `SHARED_FIRST_RL`). Tests only: the compiler
    /// keeps the default so its verdicts match the measured budget.
    pub fn set_shared_first_rlimit(&mut self, cap: u32) {
        self.first_cap = cap;
    }
    #[cfg(test)]
    fn set_memory_cap(&mut self, bytes: u64) {
        self.memory_cap = bytes;
    }
    pub fn add(&mut self, a: &Ast) {
        // SAFETY: S1 S2 — a is a Bool expression of the same context.
        unsafe { z::Z3_solver_assert(self.z.raw(), self.raw, a.raw) }
    }
    /// z3py `Solver.sexpr()` (`Z3_solver_to_string`).
    pub fn to_smt2(&self) -> String {
        // SAFETY: S1 S4.
        unsafe { take_string(z::Z3_solver_to_string(self.z.raw(), self.raw)) }
    }
    /// z3py `Solver.assertions()`: the asserted formulas in order (the context is non-rc, so the handles stay valid).
    pub fn assertions(&self) -> Vec<Ast> {
        let c = self.z.raw();
        // SAFETY: S1 S4 S5 — the vector gets inc_ref right after creation and dec_ref after its elements are read; the
        // elements are ASTs of this non-rc context and stay valid until it is deleted.
        unsafe {
            let v = nn(z::Z3_solver_get_assertions(c, self.raw));
            z::Z3_ast_vector_inc_ref(c, v);
            let n = z::Z3_ast_vector_size(c, v);
            let out = (0..n)
                .map(|i| self.z.wrap(nn(z::Z3_ast_vector_get(c, v, i))))
                .collect();
            z::Z3_ast_vector_dec_ref(c, v);
            out
        }
    }
    /// z3py `Solver.model()`: call only when the preceding check was sat (otherwise the z3 error handler aborts).
    pub fn model(&self) -> ZModel {
        let c = self.z.raw();
        // SAFETY: S1 S5 — the model gets inc_ref right after creation and dec_ref in `ZModel`'s Drop.
        unsafe {
            let m = match &self.iso {
                Some((iz, is)) => {
                    // the model of the copy, translated back so it evaluates terms of this context
                    let ic = iz.raw();
                    let im = nn(z::Z3_solver_get_model(ic, *is));
                    z::Z3_model_inc_ref(ic, im);
                    let m = nn(z::Z3_model_translate(ic, im, c));
                    z::Z3_model_dec_ref(ic, im);
                    m
                }
                None => nn(z::Z3_solver_get_model(c, self.raw)),
            };
            z::Z3_model_inc_ref(c, m);
            ZModel {
                z: self.z.clone(),
                raw: m,
            }
        }
    }
    /// z3py `Solver.reason_unknown()`.
    pub fn reason_unknown(&self) -> String {
        if self.memory_stopped {
            return MEMORY_LIMIT_REASON.to_string();
        }
        // SAFETY: S1 S4.
        unsafe {
            match &self.iso {
                Some((iz, is)) => take_string(z::Z3_solver_get_reason_unknown(iz.raw(), *is)),
                None => take_string(z::Z3_solver_get_reason_unknown(self.z.raw(), self.raw)),
            }
        }
    }
    fn check_raw(&mut self, ctx: RawCtx, solver: RawSolver) -> Sat {
        static WATCHER: Once = Once::new();
        WATCHER.call_once(|| {
            std::thread::spawn(watch_memory);
        });
        CHECKS.lock().unwrap().push(InFlight {
            ctx,
            solver,
            cap: self.memory_cap,
            seen: false,
            stopped: false,
        });
        // SAFETY: S1 S5 S7 — the caller owns this live pair until we unregister it.
        let result = match unsafe { z::Z3_solver_check(ctx, solver) } as i32 {
            LBOOL_TRUE => Sat::Sat,
            LBOOL_FALSE => Sat::Unsat,
            _ => Sat::Unknown,
        };
        let mut checks = CHECKS.lock().unwrap();
        let index = checks.iter().position(|c| c.solver == solver).unwrap();
        let check = checks.swap_remove(index);
        self.memory_stopped = check.stopped && result == Sat::Unknown;
        result
    }

    pub fn check(&mut self) -> Sat {
        self.drop_iso();
        // check in the shared context first and copy the query into a fresh one only when that check
        // is not decided. A sat or unsat answer does not depend on the context, so only an unknown one can be the
        // perturbation that copy caused; the decided queries (almost all) no longer pay the copy.
        // The shared check gets at most SHARED_FIRST_MS. A query it cannot decide in that time is
        // one the isolated check (full timeout) decides as well as the shared one would; giving the shared check the
        // full timeout doubled the cost of every query that ends unknown (8 s + 8 s).
        // With an rlimit the first check is capped by SHARED_FIRST_RL instead of the wall clock, so which
        // context answers (and so which model a counterexample prints) does not depend on machine load. Without an
        // rlimit the wall-clock cap stays.
        let (full, rl) = (self.opts.0, self.opts.1);
        let (first, first_rl) = match rl {
            Some(r) => (full, Some(r.min(self.first_cap))),
            None => (full.min(SHARED_FIRST_MS), None),
        };
        let capped = first < full || first_rl != rl;
        if capped {
            set_limits(&self.z, self.raw, first, first_rl);
        }
        let r = self.check_raw(self.z.raw(), self.raw);
        if capped {
            set_limits(&self.z, self.raw, full, rl);
        }
        if r != Sat::Unknown {
            return r;
        }
        // An attempt reports one result, as verify.py's single check does. Only a timeout or a cancel (rlimit)
        // in the shared context can be the perturbation, so only those are retried; an unknown the shared check
        // gives with another reason (incomplete quantifiers) is the attempt's result, with that reason; the copy
        // would answer differently from verify.py, which checks once. A retried
        // query reports the copy's result and reason. The reason text of an unknown can still differ from verify.py
        // (its context has another history: inf_budget reads `canceled` there and `max. resource limit exceeded`
        // here); tests/diff_trace.py treats that as same_unknown when the query text is identical.
        // A stop at the first-check rlimit cap is retried like a timeout. z3 reports an rlimit stop as `canceled`
        // (the `canceled` test below) or as "max. resource limit exceeded" / "Resource limits hit in push", so match case-insensitively.
        let why = self.reason_unknown();
        let capped_stop = first_rl != rl && resource_exhausted(&why);
        self.shared_timeout = wall_timeout(&why);
        if !(self.shared_timeout || why.contains("canceled") || capped_stop) {
            return Sat::Unknown;
        }
        self.check_isolated(self.opts.2)
    }

    fn check_isolated(&mut self, sd: Option<u32>) -> Sat {
        self.drop_iso();
        let (t, r, _) = self.opts;
        // The retry checks the query's SMT-LIB text (the text the trace records) parsed into a
        // fresh context, so its verdict is that of the text alone, as `z3` on the trace text gives it: neither the
        // shared context's other terms nor the order a translated copy builds its terms in can change it. A sat
        // answer is taken from the translated copy below, whose model evaluates the terms of this context.
        // The text is read back only when it means what it says: z3's printer names shared subterms `a!N` without
        // looking at the declared names, so a declared `a!N` (a variable `a`) would be shadowed by a `let` and the text
        // would read another query; such a query keeps the translated copy. A parse error (not
        // expected) also falls back to the copy instead of aborting.
        let smt = self.to_smt2();
        if !declares_printer_alias(&smt) {
            let text = CString::new(smt).expect("smt2 text has no NUL");
            let tz = Z3::new();
            let ts = mk_solver_raw(&tz, t, r, sd);
            if read_back(&tz, ts, &text) {
                let tr = self.check_raw(tz.raw(), ts);
                if tr != Sat::Sat {
                    self.iso = Some((tz, ts));
                    return tr;
                }
            }
            // SAFETY: S1 S5 — pairs with the inc_ref in `mk_solver_raw`; `tz` is dropped after this.
            unsafe { z::Z3_solver_dec_ref(tz.raw(), ts) };
            drop(tz);
        }
        self.check_translated(sd)
    }

    /// Only exact verification queries use the portfolio. Inference and speculative
    /// stages keep their own caps. Each retry has a fresh, bounded context, even
    /// when an SMT-LIB let alias would shadow an input declaration.
    pub(crate) fn check_with_retries(&mut self) -> (Sat, Option<u32>) {
        let result = self.check();
        if self.opts.1.is_none() || self.opts.2.is_some() || result != Sat::Unknown {
            return (result, self.opts.2);
        }
        self.retry_unknown(&self.reason_unknown())
    }

    fn retry_unknown(&mut self, reason: &str) -> (Sat, Option<u32>) {
        if !resource_exhausted(reason) {
            return (Sat::Unknown, None);
        }
        let first = self.check_isolated(Some(1));
        if first == Sat::Unknown && resource_exhausted(&self.reason_unknown()) {
            (self.check_isolated(Some(2)), Some(2))
        } else {
            (first, Some(1))
        }
    }

    fn check_translated(&mut self, seed: Option<u32>) -> Sat {
        let iz = Z3::new();
        let is = mk_solver_raw(&iz, self.opts.0, self.opts.1, seed);
        let ic = iz.raw();
        for a in self.assertions() {
            // SAFETY: S1 S2 — a is an expression of this context; the copy belongs to `iz`, which outlives `is`.
            unsafe { z::Z3_solver_assert(ic, is, nn(z::Z3_translate(self.z.raw(), a.raw, ic))) }
        }
        self.iso = Some((iz, is));
        self.check_raw(ic, is)
    }
}

pub(crate) const MEMORY_LIMIT_REASON: &str = "solver memory limit reached";

pub(crate) fn memory_exhausted(reason: &str) -> bool {
    reason == MEMORY_LIMIT_REASON
}

pub(crate) fn wall_timeout(reason: &str) -> bool {
    reason.contains("timeout")
}

/// The pinned solver reports a spent rlimit using either spelling.
pub(crate) fn resource_exhausted(reason: &str) -> bool {
    reason.contains("canceled") || reason.to_ascii_lowercase().contains("resource limit")
}

/// The timeout of the first check in the shared context of a query without an rlimit (see `Solver::check`).
const SHARED_FIRST_MS: u32 = 2000;
/// The rlimit of the first check in the shared context of a query with an rlimit (see `Solver::check`). The
/// largest decided verification query of the test suite uses about 7.8M (symbolic::RLIMIT); a query above 10M is
/// still decided, in the isolated context, under the same full rlimit.
/// Inference queries (infer::RLIMIT 100000) are below it, so they keep one rlimit for both checks.
const SHARED_FIRST_RL: u32 = 10_000_000;
/// z3py `s.set("timeout", ms)` (and, if present, `s.set("rlimit", r)`) on an existing solver.
fn set_limits(z: &Z3, s: RawSolver, ms: u32, rlimit: Option<u32>) {
    let key = z.sym("timeout");
    let rkey = rlimit.map(|_| z.sym("rlimit"));
    let c = z.raw();
    // SAFETY: S1 — `s` is a live solver of `z`; the params object is inc_ref'd for its use here and dec_ref'd after.
    // The symbols were made in the same context.
    unsafe {
        let p = nn(z::Z3_mk_params(c));
        z::Z3_params_inc_ref(c, p);
        z::Z3_params_set_uint(c, p, key, ms as c_uint);
        if let (Some(k), Some(r)) = (rkey, rlimit) {
            z::Z3_params_set_uint(c, p, k, r as c_uint);
        }
        z::Z3_solver_set_params(c, s, p);
        z::Z3_params_dec_ref(c, p);
    }
}
impl Solver {
    fn drop_iso(&mut self) {
        if let Some((iz, is)) = self.iso.take() {
            // SAFETY: S1 S5 — pairs with the inc_ref in `mk_solver_raw`; `iz` is dropped (and its context deleted) after this.
            unsafe { z::Z3_solver_dec_ref(iz.raw(), is) }
        }
    }
}
impl Drop for Solver {
    fn drop(&mut self) {
        self.drop_iso();
        // SAFETY: S1 S5 — pairs with the inc_ref in new().
        unsafe { z::Z3_solver_dec_ref(self.z.raw(), self.raw) }
    }
}

type RawModel = z::Z3_model;

/// z3 model (z3py `ModelRef`).
pub struct ZModel {
    z: Z3,
    raw: RawModel,
}

impl ZModel {
    /// z3py `m.eval(a, model_completion=True)`. None if evaluation fails (z3py raises an exception).
    pub fn eval(&self, a: &Ast) -> Option<Ast> {
        let c = self.z.raw();
        // The output slot is initialized to None (NonNull niche: `Option<RawAst>` and `RawAst` have the same size — see the const assertion below).
        let mut out: Option<RawAst> = None;
        // SAFETY: S1 S2 — the model and expression belong to this context; the output slot is a local valid for this call and z3 fills it.
        let ok = unsafe {
            z::Z3_model_eval(
                c,
                self.raw,
                a.raw,
                true,
                &mut out as *mut Option<RawAst> as *mut RawAst,
            )
        };
        if !ok {
            return None;
        }
        out.map(|raw| Ast {
            z: self.z.clone(),
            raw,
        })
    }
}
impl Drop for ZModel {
    fn drop(&mut self) {
        // SAFETY: S1 S5 — pairs with the inc_ref in `Solver::model`.
        unsafe { z::Z3_model_dec_ref(self.z.raw(), self.raw) }
    }
}
const _: () = assert!(core::mem::size_of::<Option<RawAst>>() == core::mem::size_of::<RawAst>());

/// Declaration of `Z3_mk_quantifier_const_ex` that permits null symbols (the z3 C API allows null for qid/skid).
#[allow(clashing_extern_declarations, non_snake_case)]
mod raw_quant {
    use z3_sys as z;
    extern "C" {
        pub fn Z3_mk_quantifier_const_ex(
            c: z::Z3_context,
            is_forall: bool,
            weight: ::core::ffi::c_uint,
            quantifier_id: *mut z::_Z3_symbol,
            skolem_id: *mut z::_Z3_symbol,
            num_bound: ::core::ffi::c_uint,
            bound: *const z::Z3_app,
            num_patterns: ::core::ffi::c_uint,
            patterns: *const z::Z3_pattern,
            num_no_patterns: ::core::ffi::c_uint,
            no_patterns: *const z::Z3_ast,
            body: z::Z3_ast,
        ) -> Option<z::Z3_ast>;
    }
}

// Verify at compile time that the return type `Option<Z3_ast>` of the separate extern above is pointer-sized (niche).
const _: () =
    assert!(core::mem::size_of::<Option<z3_sys::Z3_ast>>() == core::mem::size_of::<usize>());

#[cfg(test)]
mod tests {
    use super::{declares_printer_alias, resource_exhausted, wall_timeout, Sat, Solver, Z3};

    #[test]
    fn memory_limit_interrupt_leaves_context_usable() {
        let ctx = Z3::new();
        let [x3, y3, z3] = ["x", "y", "z"].map(|name| {
            let x = ctx.int_const(name);
            x.mul(&x).mul(&x)
        });
        // The rlimit only bounds the test if the interrupt does not arrive.
        let mut solver = Solver::with_options(&ctx, 20_000, Some(10_000_000), None);
        solver.set_memory_cap(0);
        solver.add(&x3.add(&y3).add(&z3).eq_l(42));
        assert_eq!(solver.check(), Sat::Unknown);
        let reason = solver.reason_unknown();
        assert_eq!(reason, "solver memory limit reached");
        assert!(!wall_timeout(&reason) && !resource_exhausted(&reason));
        assert!(solver.iso.is_none());

        let mut next = Solver::new(&ctx, 20_000);
        next.add(&ctx.bool_val(false));
        assert_eq!(next.check(), Sat::Unsat);
        assert!(next.iso.is_none());
    }

    #[test]
    fn printer_alias_names_are_detected_only_in_declarations() {
        assert!(declares_printer_alias(
            "(declare-fun a!1 () (Array Int Int))\n(assert true)"
        ));
        assert!(declares_printer_alias("(declare-const |a!12| Int)"));
        assert!(!declares_printer_alias(
            "(declare-fun ab!1 () Int)\n(declare-fun a!x () Int)"
        ));
        assert!(!declares_printer_alias(
            "(declare-fun i!2 () Int)\n(assert (let ((a!1 (> i!2 0))) a!1))"
        ));
    }
}

#[cfg(test)]
mod portfolio_tests {
    use super::{Sat, Solver, Z3};

    #[test]
    fn alternate_seed_proves_prime_factor_obligation() {
        // Keep both real searches well away from the resource boundary.
        let z = Z3::new();
        let x = z.int_const("x");
        let y = z.int_const("y");
        let mut s = Solver::with_options(&z, 600_000, Some(1_000_000), None);
        s.add(&x.gt_i(1));
        s.add(&y.gt_i(1));
        s.add(&x.mul(&y).eq(&z.int(41)));
        assert_eq!(s.check_with_retries(), (Sat::Unsat, None));

        // Supply a controlled initial Unknown and run the real alternate seed
        // with enough headroom to avoid depending on the resource boundary.
        let mut retry = Solver::with_options(&z, 600_000, Some(1_000_000), None);
        for assertion in s.assertions() {
            retry.add(&assertion);
        }
        assert_eq!(retry.retry_unknown("timeout"), (Sat::Unknown, None));
        assert_eq!(retry.retry_unknown("resource limit"), (Sat::Unsat, Some(1)));
    }
}

#[test]
fn scratch_history_is_local() {
    let render = || {
        reset_scratch();
        let z = Z3::new();
        z.int_const("target").eq_l(1).benchmark()
    };
    let expected = std::thread::spawn(render).join().unwrap();
    let z = Z3::new();
    let _ = z.int_const("history").eq_l(42).benchmark();
    assert_eq!(render(), expected);
}
