//! G6 (docs/G6_SPEC.md section 13; counterpart of pruvc/foreign_shim.py): the Rust shim of the LLVM bridge.
//!
//! `build_shim` returns the text of `mod pruv_g6_shim { .. }`, which `bindings::gen_bindings_with` appends to the generated
//! Rust host bindings of a G6 program. The module contains the contract/G6 preludes the helpers need, the bridge runtime,
//! exactly the boundary helpers the program uses (texts produced by `codegen::shim_helpers`, i.e. a Gen created for the
//! same program and check mode), one `#[unsafe(no_mangle)] pub extern "C"` adapter per helper named `pruv_g6_v1_<helper name>`,
//! one `pruv_g6_v1_drop__<C>` and `pruv_g6_v1_len__<C>` per opaque collection type <C>, and `#[unsafe(no_mangle)] pub static pruv_g6_bridge_v1: u8 = 1;`.
//! <C> is the G3 structural encoding of the collection type: vec__i, vec__b, hashmap__i__b, string.
//! Output must be byte-identical to Python's.

use crate::ast::*;
use crate::codegen::{
    contract_prelude_g6, shim_helpers, CONTRACT_PRELUDE_BOOL, CONTRACT_PRELUDE_STR,
    CONTRACT_PRELUDE_U8, FILE_PRELUDE, G6_PRELUDE,
};
use crate::emit_common::{f64_map_record, rty_g};
use crate::foreign::{
    is_catalog, is_catalog_contract_only, ASYNC_OBSERVERS, FILE_OBSERVERS, NET_OBSERVERS,
    PROC_OBSERVERS,
};
use crate::gtype::{encode, GType};
use crate::llvmgen::{expr_ty, is_collection, native_vec_call_elem};
use crate::typeinfo::{uses_array_type, uses_str};
use std::collections::{BTreeMap, HashMap};

type R<T> = Result<T, String>;

pub const PREFIX: &str = "pruv_g6_v1_";
pub const BRIDGE_SYM: &str = "pruv_g6_bridge_v1";
/// the helper name of a catalog instance (ForeignGen.catalog_helper)
pub fn helper_name(op: &str, src: &[GType]) -> R<String> {
    let mut s = format!("pruv_g6_{}", op);
    for t in src {
        s.push_str("__");
        s.push_str(&encode(&crate::modules::safe_type_cow(t))?);
    }
    Ok(s)
}

pub fn adapter_sym(helper: &str) -> String {
    format!("{}{}", PREFIX, helper)
}

/// The unboxed-String adapter of the trusted function `name` (fills a str array, no String box)
pub fn unbox_adapter_sym(name: &str) -> String {
    format!("{}{}__str", PREFIX, name)
}

/// <C>: G3 encoding of a collection type
pub fn cname(t: &GType) -> R<String> {
    match t.name.as_str() {
        "vec" => {
            let a = t
                .args
                .first()
                .ok_or_else(|| "list index out of range".to_string())?;
            Ok(format!("vec__{}", encode(a)?))
        }
        "hashmap" => {
            if t.args.len() < 2 {
                return Err("list index out of range".to_string());
            }
            Ok(format!(
                "hashmap__{}__{}",
                encode(&t.args[0])?,
                encode(&t.args[1])?
            ))
        }
        "hashset" => {
            let a = t
                .args
                .first()
                .ok_or_else(|| "list index out of range".to_string())?;
            Ok(format!("hashset__{}", encode(a)?))
        }
        "file" => Ok("File".to_string()),
        "process" => Ok("Process".to_string()),
        "process_args" => Ok("ProcessArgs".to_string()),
        "socket" => Ok("Socket".to_string()),
        "listener" => Ok("Listener".to_string()),
        "loop" => Ok("Loop".to_string()),
        _ => Ok("string".to_string()),
    }
}

fn parse_key(key: &str) -> R<GType> {
    GType::try_from_key(key)
}

pub fn clone_sym(key: &str) -> R<String> {
    Ok(format!("{}{}_clone", PREFIX, cname(&parse_key(key)?)?))
}

/// `pruv_g6_v1_drop__<C>` of the collection type key `key`
pub fn drop_sym(key: &str) -> R<String> {
    Ok(format!("{}drop__{}", PREFIX, cname(&parse_key(key)?)?))
}

/// `pruv_g6_v1_len__<C>` of the collection type key `key`
pub fn len_sym(key: &str) -> R<String> {
    Ok(format!("{}len__{}", PREFIX, cname(&parse_key(key)?)?))
}

/// (low, src) type arguments of a catalog call as codegen.catalog_call computes them
pub fn inst_types(e: &Call) -> (Vec<GType>, Vec<GType>) {
    match &e.inst {
        None => (Vec::new(), Vec::new()),
        Some(inst) => {
            let low = inst.args.clone();
            let mut src = inst.src_args.clone().unwrap_or_else(|| low.clone());
            if src.is_empty() && !low.is_empty() {
                src = low.clone();
            }
            (low, src)
        }
    }
}

// ---------------------------------------------------------------------------
// program scan
// ---------------------------------------------------------------------------

/// Statements of interest and expressions visited by the foreign-feature scan.
pub enum Node<'a> {
    Let(&'a Let),
    ForMap(&'a ForMap),
    Expr(&'a Expr),
}

pub fn walk_stmts(stmts: &[Stmt], f: &mut dyn FnMut(Node<'_>)) {
    for s in stmts {
        walk_stmt(s, f);
    }
}

fn walk_stmt(s: &Stmt, f: &mut dyn FnMut(Node<'_>)) {
    match s {
        Stmt::Let(l) => {
            f(Node::Let(l));
            walk_expr(&l.value, f);
        }
        Stmt::Assign(a) => walk_expr(&a.value, f),
        Stmt::IndexAssign(a) => {
            walk_expr(&a.index, f);
            walk_expr(&a.value, f);
        }
        Stmt::If(i) => {
            walk_expr(&i.cond, f);
            walk_stmts(&i.then, f);
            walk_stmts(&i.els, f);
        }
        Stmt::While(w) => {
            walk_expr(&w.cond, f);
            for inv in &w.invariants {
                walk_expr(inv, f);
            }
            walk_expr(&w.decreases, f);
            walk_stmts(&w.body, f);
        }
        Stmt::ForMap(w) => {
            f(Node::ForMap(w));
            walk_expr(&w.place, f);
            for inv in &w.invariants {
                walk_expr(inv, f);
            }
            walk_stmts(&w.body, f);
        }
        Stmt::Break(_) | Stmt::Continue(_) => {}
        Stmt::Return(r) => {
            if let Some(v) = &r.value {
                walk_expr(v, f);
            }
        }
        Stmt::Assert(a) => walk_expr(&a.cond, f),
        Stmt::ParFor(x) => {
            for c in x.exprs() {
                walk_expr(c, f);
            }
        }
        Stmt::Par(x) => {
            for c in &x.calls {
                walk_expr(c, f);
            }
        }
        Stmt::ExprStmt(x) => walk_expr(&x.expr, f),
        Stmt::FieldAssign(x) => walk_expr(&x.value, f),
        Stmt::Match(m) => {
            walk_expr(&m.scrutinee, f);
            for arm in &m.arms {
                walk_stmts(&arm.body, f);
            }
        }
    }
}

pub(crate) fn walk_expr(e: &Expr, f: &mut dyn FnMut(Node<'_>)) {
    e.walk(&mut |node| f(Node::Expr(node)));
}

type Cats = HashMap<String, (String, Vec<GType>)>;
type Colls = BTreeMap<String, GType>;

fn add_coll(colls: &mut Colls, key: &str, err: &mut Option<String>) {
    if !is_collection(key) {
        return;
    }
    match parse_key(key).and_then(|g| cname(&g).map(|c| (c, g))) {
        Ok((c, g)) => {
            colls.entry(c).or_insert(g);
        }
        Err(e) => {
            if err.is_none() {
                *err = Some(e);
            }
        }
    }
}

/// Native scalar vector operations need no Rust host for an object or executable.
pub fn native_collection_only(prog: &Program, g4: Option<&crate::modules::G4>) -> bool {
    let tt = crate::emit_common::make_type_table(prog);
    let record_entry = prog.functions.iter().enumerate().any(|(i, f)| {
        g4.and_then(|g| g.fn_meta.get(i))
            .is_some_and(|mark| mark.host_entry)
            && std::iter::once(&f.ret)
                .chain(f.params.iter().map(|p| &p.ty))
                .any(|t| {
                    crate::llvmgen::host_vec_struct(&tt, t).is_some()
                        || crate::llvmgen::host_enum(&tt, t).is_some()
                        || crate::llvmgen::host_tuple(&tt, t).is_some()
                })
    });

    !prog.functions.iter().any(|f| f.trusted())
        && !prog
            .types
            .iter()
            .any(|d| d.all_fields().iter().any(|field| is_collection(&field.ty)))
        && (record_entry
            || crate::llvmgen::recursive_vec_elements(prog)
                .iter()
                .any(|e| matches!(e.as_str(), "i64" | "bool" | "u8" | "f64")))
        && collect(prog).is_ok_and(|(ops, handles, trusted, _)| {
            ops.is_empty() && handles.is_empty() && trusted.is_empty()
        })
}

/// (cats, colls, trusted, observers): cats: helper name -> (op, low types); colls: <C> -> collection type (sorted by <C>);
/// trusted: name -> Function of the trusted declarations called from a body;
/// observers: File helpers in Python catalog insertion order (including implicit file_size).
fn collect<'a>(
    prog: &'a Program,
) -> R<(
    Cats,
    Colls,
    HashMap<String, &'a Function>,
    Vec<(String, Vec<GType>, Vec<GType>)>,
)> {
    let mut cats: Cats = HashMap::new();
    let mut observers = Vec::new();
    let mut colls: Colls = BTreeMap::new();
    let mut trusted: HashMap<String, &'a Function> = HashMap::new();
    let mut fmap: HashMap<&str, &'a Function> = HashMap::new();
    for f in &prog.functions {
        fmap.entry(f.name.as_str()).or_insert(f);
    }
    let mut err: Option<String> = None;
    let records = crate::emit_common::f64_map_records(prog);
    for field in prog.types.iter().flat_map(TypeDecl::all_fields) {
        if crate::llvmgen::compound_map_type(&field.ty, &records) {
            add_coll(&mut colls, &field.ty, &mut err);
        }
    }
    for f in &prog.functions {
        if f.foreign.is_some() {
            continue;
        }
        for p in &f.params {
            add_coll(&mut colls, &p.ty, &mut err);
        }
        add_coll(&mut colls, &f.ret, &mut err);
        let mut visit = |n: Node<'_>| match n {
            Node::Let(l) => add_coll(&mut colls, &l.ty, &mut err),
            Node::ForMap(_) => {}
            Node::Expr(e) => {
                if let Some(t) = expr_ty(e) {
                    add_coll(&mut colls, t, &mut err);
                }
                if let Expr::Call(c) = e {
                    if is_catalog(&c.name) && !is_catalog_contract_only(&c.name) {
                        if (native_vec_call_elem(c).is_some()
                            || c.name.starts_with("string_")
                            || matches!(
                                c.name.as_str(),
                                "str_parse_i64" | "str_into_string" | "str_cmp"
                            ))
                            && !fmap.contains_key(c.name.as_str())
                        {
                            return;
                        }
                        let (low, src) = inst_types(c);
                        match helper_name(&c.name, &src) {
                            Ok(h) => {
                                if !cats.contains_key(&h)
                                    && (FILE_OBSERVERS.contains(&c.name.as_str())
                                        || PROC_OBSERVERS.contains(&c.name.as_str())
                                        || ASYNC_OBSERVERS.contains(&c.name.as_str()) || NET_OBSERVERS.contains(&c.name.as_str())
                                        // vec_get: a verified Rust body inlines a proved read (R-6d-2), but the
                                        // LLVM entries still call the helper; vec_new/vec_push: the same for
                                        // `vec_push(vec_new(), x)` inlined as `vec![x]`; map_insert: the
                                        // in-place `P.insert(k, v)` (R-6e-26)
                                        || matches!(c.name.as_str(), "vec_get" | "vec_new" | "vec_push" | "map_insert"))
                                {
                                    observers.push((c.name.clone(), low.clone(), src));
                                }
                                cats.entry(h).or_insert((c.name.clone(), low));
                                // helper edges (incl. G10 proc/net bounds guards): pruvc/data/shim_edges.json
                                for (caller, bound) in crate::shared_tables::shim_edges::SHIM_EDGES
                                {
                                    if c.name == *caller {
                                        let bh = format!("pruv_g6_{}", bound);
                                        if !cats.contains_key(&bh) {
                                            observers.push((bound.to_string(), vec![], vec![]));
                                        }
                                        cats.entry(bh).or_insert((bound.to_string(), vec![]));
                                    }
                                }
                            }
                            Err(e2) => {
                                if err.is_none() {
                                    err = Some(e2);
                                }
                            }
                        }
                    } else if let Some(tf) = fmap.get(c.name.as_str()) {
                        if tf.trusted() {
                            trusted.entry(c.name.clone()).or_insert(*tf);
                        }
                    }
                }
            }
        };
        walk_stmts(&f.body, &mut visit);
        for e in f
            .requires
            .iter()
            .chain(f.ensures.iter())
            .chain(f.cost.iter())
        {
            walk_expr(e, &mut |n| {
                if let Node::Expr(Expr::Call(c)) = &n {
                    if FILE_OBSERVERS.contains(&c.name.as_str())
                        || PROC_OBSERVERS.contains(&c.name.as_str())
                        || ASYNC_OBSERVERS.contains(&c.name.as_str()) || NET_OBSERVERS.contains(&c.name.as_str())
                        // `--no-verify` checks a map_contains / set_contains contract at run time
                        || c.name == "map_contains" || c.name == "set_contains"
                    {
                        visit(n);
                    }
                }
            });
        }
        if let Some(e) = err.take() {
            return Err(e);
        }
    }
    Ok((cats, colls, trusted, observers))
}

// ---------------------------------------------------------------------------
// bridge runtime text
// ---------------------------------------------------------------------------
const BRIDGE_RUNTIME: &str = r##"mod pruv_g6_c {
    unsafe extern "C" {
        pub fn fflush(stream: *mut ::std::ffi::c_void) -> i32;
        pub fn atexit(cb: extern "C" fn()) -> i32;
    }
}
type PruvH = *mut ::std::ffi::c_void;
#[unsafe(no_mangle)]
pub static pruv_g6_bridge_v1: u8 = 1;
static PRUV_G6_LIVE: ::std::sync::atomic::AtomicI64 = ::std::sync::atomic::AtomicI64::new(0);
static PRUV_G6_ONCE: ::std::sync::Once = ::std::sync::Once::new();
extern "C" fn pruv_g6_report() {
    let n: i64 = PRUV_G6_LIVE.load(::std::sync::atomic::Ordering::SeqCst);
    let _ = ::std::io::Write::write_fmt(&mut ::std::io::stderr(), format_args!("pruv-g6-live: {}\n", n));
}
fn pruv_g6_register() {
    PRUV_G6_ONCE.call_once(|| {
        if ::std::env::var("PRUV_G6_COUNT").map(|v| v == "1").unwrap_or(false) {
            unsafe { pruv_g6_c::atexit(pruv_g6_report); }
        }
    });
}
fn pruv_g6_guard<R, F: FnOnce() -> R>(f: F) -> R {
    match ::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(_) => {
            unsafe { pruv_g6_c::fflush(::std::ptr::null_mut()); }
            ::std::process::exit(101)
        }
    }
}
fn pruv_g6_b(x: i64) -> bool { match x { 0 => false, 1 => true, _ => pruv_g6_repr("bool") } }
fn pruv_g6_new<T>(v: T) -> PruvH {
    pruv_g6_register();
    PRUV_G6_LIVE.fetch_add(1, ::std::sync::atomic::Ordering::SeqCst);
    ::std::boxed::Box::into_raw(::std::boxed::Box::new(v)) as PruvH
}
fn pruv_g6_ref<'a, T>(h: PruvH) -> &'a T {
    if h.is_null() { pruv_g6_repr("null handle") }
    unsafe { &*(h as *const T) }
}
fn pruv_g6_upd<T: Default, F: FnOnce(T) -> T>(h: PruvH, f: F) -> PruvH {
    if h.is_null() { pruv_g6_repr("null handle") }
    unsafe {
        let p: *mut T = h as *mut T;
        let old: T = ::std::mem::take(&mut *p);
        let new: T = f(old);
        *p = new;
    }
    h
}
fn pruv_g6_free<T>(h: PruvH) {
    if h.is_null() { return; }
    unsafe { drop(::std::boxed::Box::from_raw(h as *mut T)); }
    PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst);
}
fn pruv_g6_nlen(n: i64) -> usize { if n < 0 || n > (1i64 << 40) { pruv_g6_repr("length") } n as usize }
fn pruv_g6_slice<'a, T>(p: *const T, n: i64) -> &'a [T] {
    let n: usize = pruv_g6_nlen(n);
    if n == 0 { return &[]; }
    if p.is_null() { pruv_g6_repr("NULL data") }
    if (p as usize) % ::std::mem::align_of::<T>() != 0 { pruv_g6_repr("alignment") }
    unsafe { ::std::slice::from_raw_parts(p, n) }
}
fn pruv_g6_bools<'a>(p: *const u8, n: i64) -> &'a [bool] {
    let s: &[u8] = pruv_g6_slice::<u8>(p, n);
    for b in s.iter() { if *b > 1 { pruv_g6_repr("bool") } }
    unsafe { ::std::slice::from_raw_parts(s.as_ptr() as *const bool, s.len()) }
}
fn pruv_g6_str<'a>(p: *const u8, n: i64) -> &'a str {
    match ::std::str::from_utf8(pruv_g6_slice::<u8>(p, n)) { Ok(s) => s, Err(_) => pruv_g6_repr("utf-8") }
}
fn pruv_g6_out(p: *mut i64) -> *mut i64 { if p.is_null() { pruv_g6_repr("null output") } p }
"##;

// A taken String buffer is freed by pruv_free_v2, which is the Rust allocator only under
// -DPRUV_RUST_ALLOCATOR; the take adapter references the runtime marker so a malloc runtime fails to link.
const TAKE_RUNTIME: &str = r##"mod pruv_g6_alloc {
    unsafe extern "C" {
        pub fn pruv_runtime_rust_allocator_v2();
    }
}
"##;

const MOD_ALLOW: &str = "#[allow(dead_code, unused_imports, unused_variables, unused_mut, unused_parens, unused_unsafe, non_snake_case, non_camel_case_types, non_upper_case_globals, improper_ctypes_definitions, unreachable_code, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]";

// ---------------------------------------------------------------------------
// adapters
// ---------------------------------------------------------------------------
fn cin(t: &GType, x: &str) -> String {
    if *t == GType::i64() {
        x.to_string()
    } else if t.owner.is_none() && t.name == "f64" && t.args.is_empty() {
        // R-6z1-9: an f64 crosses the i64 adapter slot as its bit pattern
        format!("f64::from_bits({} as u64)", x)
    } else {
        format!("pruv_g6_b({})", x)
    }
}

fn cout(t: &GType, x: &str) -> String {
    if *t == GType::i64() {
        x.to_string()
    } else if t.owner.is_none() && t.name == "f64" && t.args.is_empty() {
        format!("({}).to_bits() as i64", x)
    } else {
        format!("({}) as i64", x)
    }
}

fn rty_t(t: &GType) -> String {
    rty_g(t, false)
}

pub(crate) fn fn_text(sym: &str, params: &str, ret: Option<&str>, body: &str) -> String {
    let r = match ret {
        None => String::new(),
        Some(r) => format!(" -> {}", r),
    };
    format!(
        "#[unsafe(no_mangle)]\npub extern \"C\" fn {}({}){} {{\n    {}\n}}\n",
        sym, params, r, body
    )
}

fn low_at(low: &[GType], i: usize) -> R<&GType> {
    low.get(i)
        .ok_or_else(|| "tuple index out of range".to_string())
}

fn vec_clear_adapter(helper: &str, elem: &GType) -> String {
    let vec = rty_t(&GType::new("vec", vec![elem.clone()]));
    fn_text(
        &adapter_sym(helper),
        "v: PruvH",
        None,
        &format!("pruv_g6_guard(|| {{ if v.is_null() {{ pruv_g6_repr(\"null handle\") }} unsafe {{ (&mut *(v as *mut {vec})).clear() }} }})"),
    )
}

fn vec_reserve_adapter(helper: &str, elem: &GType, checked: bool) -> String {
    let vec = rty_t(&GType::new("vec", vec![elem.clone()]));
    let check = if checked {
        "if n < 0 || n > (1i64 << 40) { pruv_g6_req(\"vec_reserve\", \"0 <= n && n <= 2^40\"); } "
    } else {
        ""
    };
    fn_text(
        &adapter_sym(helper),
        "v: PruvH, n: i64",
        None,
        &format!("pruv_g6_guard(|| {{ {check}if v.is_null() {{ pruv_g6_repr(\"null handle\") }} unsafe {{ (&mut *(v as *mut {vec})).reserve(n as usize) }} }})"),
    )
}

fn capacity_adapter(sym: &str, table: &str) -> String {
    fn_text(
        sym,
        "n: i64",
        Some("PruvH"),
        &format!("pruv_g6_guard(|| pruv_g6_new::<{table}>(<{table}>::with_capacity(n as usize)))"),
    )
}

/// An i64 `HashSet` is the host's `std::collections::HashSet` (hand Rust's table); one adapter per op.
fn set_adapter(helper: &str, op: &str, k: &GType, checked: bool) -> R<String> {
    if k.to_key() != "i64" {
        return Err(format!(
            "foreign_shim: no set adapter for key {}",
            k.to_key()
        ));
    }
    let set = rty_t(&GType::new("hashset", vec![k.clone()]));
    let sym = adapter_sym(helper);
    Ok(match op {
        "set_with_capacity" => capacity_adapter(&sym, &set),
        "set_new" => fn_text(
            &sym,
            "",
            Some("PruvH"),
            &format!("pruv_g6_guard(|| pruv_g6_new::<{set}>(<{set}>::new()))"),
        ),
        "set_contains" => fn_text(
            &sym,
            "s: PruvH, k: i64",
            Some("i64"),
            &format!("pruv_g6_guard(|| pruv_g6_ref::<{set}>(s).contains(&k) as i64)"),
        ),
        "set_insert" | "set_remove" => {
            let check = if checked && op == "set_insert" {
                "if !(o.len() < (1usize << 40) || o.contains(&k)) { return -1; } "
            } else {
                ""
            };
            let call = if op == "set_insert" {
                "o.insert(k)"
            } else {
                "o.remove(&k)"
            };
            fn_text(&sym, "s: PruvH, k: i64", Some("i64"),
                &format!("pruv_g6_guard(|| {{ if s.is_null() {{ pruv_g6_repr(\"null handle\") }} let o = unsafe {{ &mut *(s as *mut {set}) }}; {check}{call} as i64 }})"))
        }
        _ => {
            return Err(format!(
                "foreign_shim: no adapter for catalog operation {op}"
            ))
        }
    })
}

/// `map_contains` on a boxed map with an i64 key (a `String` key map is native in LLVM).
fn map_contains_adapter(helper: &str, low: &[GType]) -> R<String> {
    let k = low_at(low, 0)?;
    if k.to_key() != "i64" {
        return Err(format!(
            "foreign_shim: no map_contains adapter for key {}",
            k.to_key()
        ));
    }
    let map = rty_t(&GType::new(
        "hashmap",
        vec![k.clone(), low_at(low, 1)?.clone()],
    ));
    Ok(fn_text(
        &adapter_sym(helper),
        "m: PruvH, k: i64",
        Some("i64"),
        &format!("pruv_g6_guard(|| pruv_g6_ref::<{map}>(m).contains_key(&k) as i64)"),
    ))
}

fn compound_map_adapter(
    sym: &str,
    helper: &str,
    op: &str,
    map: &str,
    k: &GType,
    v: &GType,
) -> String {
    let optional = v.to_key() == "option<f64>";
    let wire = if optional {
        "pruv_g6_opt_f64".into()
    } else {
        rty_t(v)
    };
    let key = cin(k, "k");
    if op == "map_insert" {
        let read = if optional {
            "raw.present.then_some(raw.value)"
        } else {
            "raw"
        };
        fn_text(sym, &format!("m: PruvH, k: i64, v: *const {wire}"), Some("PruvH"),
            &format!("pruv_g6_guard(|| {{ let raw = unsafe {{ *v }}; pruv_g6_upd::<{map}, _>(m, |o| {helper}(o, {key}, {read})) }})"))
    } else {
        let write = if optional {
            "pruv_g6_opt_f64 { present: x.is_some(), value: x.unwrap_or(0.0) }"
        } else {
            "x"
        };
        fn_text(sym, &format!("m: PruvH, k: i64, tag: *mut i64, val: *mut {wire}"), None,
            &format!("pruv_g6_guard(|| {{ let value = {helper}(pruv_g6_ref::<{map}>(m), {key}); unsafe {{ *tag = value.is_some() as i64; if let ::std::option::Option::Some(x) = value {{ val.write({write}); }} }} }})"))
    }
}

fn cat_adapter(helper: &str, op: &str, low: &[GType]) -> R<String> {
    let s = adapter_sym(helper);
    if op.starts_with("file_") {
        return Ok(file_adapter(&s, helper, op));
    }
    if op.starts_with("proc_") {
        return proc_adapter(&s, helper, op);
    }
    if op.starts_with("ev_") {
        return async_adapter(&s, helper, op);
    }
    if op.starts_with("net_") {
        return crate::foreign_codegen::unix_adapter(&s, helper, op)
            .map_or_else(|| net_adapter(&s, helper, op), Ok);
    }
    let mut t: Option<&GType> = None;
    let mut k: Option<&GType> = None;
    let mut v: Option<&GType> = None;
    let c: String;
    if matches!(op, "vec_new" | "vec_push" | "vec_get") {
        let tt = low_at(low, 0)?;
        t = Some(tt);
        c = rty_t(&GType::new("vec", vec![tt.clone()]));
    } else if matches!(op, "map_new" | "map_get" | "map_insert") {
        let kk = low_at(low, 0)?;
        let vv = low_at(low, 1)?;
        k = Some(kk);
        v = Some(vv);
        c = rty_t(&GType::new("hashmap", vec![kk.clone(), vv.clone()]));
    } else {
        return Err(format!("foreign_shim: unsupported catalog operation {op}"));
    }
    if let (Some(k), Some(v)) = (k, v) {
        if matches!(op, "map_insert" | "map_get")
            && !matches!(v.name.as_str(), "f64" | "bool" | "i64")
        {
            return Ok(compound_map_adapter(&s, helper, op, &c, k, v));
        }
    }
    match op {
        "vec_new" | "map_new" => Ok(fn_text(
            &s,
            "",
            Some("PruvH"),
            &format!("pruv_g6_guard(|| pruv_g6_new::<{}>({}()))", c, helper),
        )),
        "vec_push" => {
            let t = t.ok_or_else(|| "unreachable".to_string())?;
            Ok(fn_text(
                &s,
                "v: PruvH, x: i64",
                Some("PruvH"),
                &format!(
                    "pruv_g6_guard(|| {{ let pruv_x: {} = {}; pruv_g6_upd::<{}, _>(v, |pruv_o| {}(pruv_o, pruv_x)) }})",
                    rty_t(t),
                    cin(t, "x"),
                    c,
                    helper
                ),
            ))
        }
        "vec_get" => {
            let t = t.ok_or_else(|| "unreachable".to_string())?;
            Ok(fn_text(
                &s,
                "v: PruvH, i: i64",
                Some("i64"),
                &format!(
                    "pruv_g6_guard(|| {{ let pruv_r: {} = {}(pruv_g6_ref::<{}>(v), i); {} }})",
                    rty_t(t),
                    helper,
                    c,
                    cout(t, "pruv_r")
                ),
            ))
        }
        "map_get" => {
            let k = k.ok_or_else(|| "unreachable".to_string())?;
            let v = v.ok_or_else(|| "unreachable".to_string())?;
            Ok(fn_text(
                &s,
                "m: PruvH, k: i64, tag: *mut i64, val: *mut i64",
                None,
                &format!(
                    "pruv_g6_guard(|| {{ let pruv_k: {} = {}; let pruv_r: ::std::option::Option<{}> = {}(pruv_g6_ref::<{}>(m), pruv_k); \
                     let pruv_t: *mut i64 = pruv_g6_out(tag); let pruv_v: *mut i64 = pruv_g6_out(val); \
                     unsafe {{ match pruv_r {{ ::std::option::Option::Some(pruv_x) => {{ *pruv_t = 1; *pruv_v = {}; }} \
                     ::std::option::Option::None => {{ *pruv_t = 0; *pruv_v = 0; }} }} }} }})",
                    rty_t(k),
                    cin(k, "k"),
                    rty_t(v),
                    helper,
                    c,
                    cout(v, "pruv_x")
                ),
            ))
        }
        "map_insert" => {
            let k = k.ok_or_else(|| "unreachable".to_string())?;
            let v = v.ok_or_else(|| "unreachable".to_string())?;
            Ok(fn_text(
                &s,
                "m: PruvH, k: i64, v: i64",
                Some("PruvH"),
                &format!(
                    "pruv_g6_guard(|| {{ let pruv_k: {} = {}; let pruv_v: {} = {}; \
                     pruv_g6_upd::<{}, _>(m, |pruv_o| {}(pruv_o, pruv_k, pruv_v)) }})",
                    rty_t(k),
                    cin(k, "k"),
                    rty_t(v),
                    cin(v, "v"),
                    c,
                    helper
                ),
            ))
        }
        _ => Err(format!(
            "foreign_shim: no adapter for catalog operation {}",
            op
        )),
    }
}

fn file_adapter(sym: &str, helper: &str, op: &str) -> String {
    if matches!(op, "file_open_read" | "file_create") {
        return fn_text(
            sym,
            "p: *const u8, n: i64",
            Some("PruvH"),
            &format!(
                "pruv_g6_guard(|| pruv_g6_new({}(pruv_g6_str(p, n))))",
                helper
            ),
        );
    }
    let mut params = "h: PruvH".to_string();
    let mut arg = "";
    if op == "file_byte" {
        params.push_str(", i: i64");
        arg = ", i";
    }
    if FILE_OBSERVERS.contains(&op) {
        return fn_text(
            sym,
            &params,
            Some("i64"),
            &format!(
                "pruv_g6_guard(|| {}(pruv_g6_ref::<pruv_File>(h){}) as i64)",
                helper, arg
            ),
        );
    }
    let mut body = String::new();
    if matches!(op, "file_write_str" | "file_write_bytes") {
        params.push_str(", p: *const u8, n: i64");
        arg = ", pruv_data";
        let conv = if op == "file_write_str" {
            "pruv_g6_str(p, n)"
        } else {
            "pruv_g6_slice::<u8>(p, n)"
        };
        body.push_str(&format!("let pruv_data = {}; ", conv));
    }
    // Consume the box before the helper; File has no Default placeholder.
    body.push_str(r#"if h.is_null() { pruv_g6_repr("null handle") } let f: pruv_File = unsafe { *::std::boxed::Box::from_raw(h as *mut pruv_File) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); "#);
    let call = format!("{}(f{})", helper, arg);
    body.push_str(&if op == "file_close" {
        format!("{} as i64", call)
    } else {
        format!("pruv_g6_new({})", call)
    });
    fn_text(
        sym,
        &params,
        Some(if op == "file_close" { "i64" } else { "PruvH" }),
        &format!("pruv_g6_guard(|| {{ {} }})", body),
    )
}

/// G10 proc: take a Process / ProcessArgs box out of its handle (no Default placeholder; the handle is dead)
fn proc_consume(var: &str, ty: &str) -> String {
    format!(
        "if {v}.is_null() {{ pruv_g6_repr(\"null handle\") }} \
         let pruv_o: {t} = unsafe {{ *::std::boxed::Box::from_raw({v} as *mut {t}) }}; \
         PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); ",
        v = var,
        t = ty
    )
}

/// G10 proc (G10_PROC_SPEC 6): adapters of the helpers (_proc_adapter of foreign_shim.py).
fn proc_adapter(sym: &str, helper: &str, op: &str) -> R<String> {
    let (p_ty, a_ty) = ("pruv_Process", "pruv_ProcessArgs");
    match op {
        "proc_alive" | "proc_group_gone" => {
            return Ok(fn_text(
                sym,
                "pid: i64",
                Some("i64"),
                &format!("pruv_g6_guard(|| {helper}(pid) as i64)"),
            ));
        }
        "proc_pause" => {
            return Ok(fn_text(
                sym,
                "ms: i64",
                None,
                &format!("pruv_g6_guard(|| {helper}(ms))"),
            ));
        }
        "proc_signal_raw" => {
            return Ok(fn_text(
                sym,
                "pid: i64, group: i64, sig: i64",
                Some("i64"),
                &format!("pruv_g6_guard(|| {helper}(pid, group != 0, sig))"),
            ));
        }
        "proc_signal" => {
            return Ok(fn_text(
                sym,
                "pid: i64, group: i64, force: i64, tag: *mut i64, val: *mut i64",
                None,
                &format!(
                    r#"pruv_g6_guard(|| {{
        let (tag, val) = (pruv_g6_out(tag), pruv_g6_out(val));
        let result = {helper}(pid, group != 0, force != 0);
        unsafe {{ *tag = result.is_some() as i64; *val = result.unwrap_or(false) as i64; }}
    }})"#
                ),
            ));
        }
        "proc_run" | "proc_start_id" | "proc_start_marker" => {
            // All Result<String> producers copy the output into runtime-owned storage.
            let (params, call) = if op != "proc_run" {
                ("pid: i64", "let result = HELPER(pid);")
            } else {
                ("p: *const u8, n: i64, argv: *const u8, argc: i64, q: *const u8, m: i64, en: PruvH, ev: PruvH, ms: i64, cap: i64, keep: i64, bare: i64",
                 r#"// STRINGS_VIEW may start one word into a host String allocation.
        // Only the first two words of each 24-byte stride are accessible.
        let count = pruv_g6_nlen(argc);
        if count != 0 && argv.is_null() { pruv_g6_repr("NULL argv") }
        let args = (0..count).map(|i| unsafe {
            let slot = argv.add(i * 24);
            pruv_g6_str(slot.cast::<*const u8>().read_unaligned(), slot.add(8).cast::<i64>().read_unaligned())
        });
        let result = HELPER(pruv_g6_str(p, n), args, pruv_g6_str(q, m), pruv_g6_ref(en), pruv_g6_ref(ev), ms, cap, keep != 0, bare != 0);"#)
            };
            return Ok(fn_text(sym, &format!("{params}, data: *mut *mut u8, len: *mut i64"), Some("i64"),
                &r#"pruv_g6_guard(|| {
        unsafe extern "C" { fn pruv_copy_v2(src: *const u8, len: i64, size: i64, align: i64) -> *mut u8; }
        if data.is_null() || len.is_null() { pruv_g6_repr("null output") }
        CALL
        match result {
            Ok(s) => unsafe { *len = s.len() as i64; *data = pruv_copy_v2(s.as_ptr(), *len, 1, 1); 0 },
            Err(e) => unsafe { *len = 0; *data = ::std::ptr::null_mut(); e },
        }
    })"#.replace("CALL", call).replace("HELPER", helper)));
        }
        "proc_args_new" => {
            return Ok(fn_text(
                sym,
                "",
                Some("PruvH"),
                &format!("pruv_g6_guard(|| pruv_g6_new({}()))", helper),
            ));
        }
        "proc_args_push" => {
            return Ok(fn_text(sym, "a: PruvH, p: *const u8, n: i64", Some("PruvH"), &format!(
                "pruv_g6_guard(|| {{ let pruv_t: &str = pruv_g6_str(p, n); {}pruv_g6_new({}(pruv_o, pruv_t)) }})",
                proc_consume("a", a_ty), helper)));
        }
        "proc_args_len" => {
            return Ok(fn_text(
                sym,
                "a: PruvH",
                Some("i64"),
                &format!("pruv_g6_guard(|| {}(pruv_g6_ref::<{}>(a)))", helper, a_ty),
            ));
        }
        "proc_spawn" | "proc_spawn_quiet" | "proc_spawn_detached" | "proc_spawn_direct" => {
            return Ok(fn_text(sym, "p: *const u8, n: i64, a: PruvH, q: *const u8, m: i64", Some("PruvH"), &format!(
                "pruv_g6_guard(|| {{ let pruv_prog: &str = pruv_g6_str(p, n); let pruv_cwd: &str = pruv_g6_str(q, m); \
                 pruv_g6_new({}(pruv_prog, pruv_g6_ref::<{}>(a), pruv_cwd)) }})", helper, a_ty)));
        }
        "proc_launch_unattached" => {
            return Ok(fn_text(sym, "p: *const u8, n: i64, a: PruvH, q: *const u8, m: i64", Some("i64"), &format!(
                "pruv_g6_guard(|| {helper}(pruv_g6_str(p, n), pruv_g6_ref::<{a_ty}>(a), pruv_g6_str(q, m)) as i64)")));
        }
        "proc_spawn_pty" => {
            return Ok(fn_text(sym, "p: *const u8, n: i64, a: PruvH, q: *const u8, m: i64, en: PruvH, ev: PruvH, cols: i64, rows: i64", Some("PruvH"), &format!(
                "pruv_g6_guard(|| pruv_g6_new({helper}(pruv_g6_str(p, n), pruv_g6_ref::<{a_ty}>(a), pruv_g6_str(q, m), pruv_g6_ref::<{a_ty}>(en), pruv_g6_ref::<{a_ty}>(ev), cols, rows)))")));
        }
        "proc_spawn_direct_env"
        | "proc_spawn_stream"
        | "proc_spawn_env"
        | "proc_spawn_env_quiet" => {
            return Ok(fn_text(sym, "p: *const u8, n: i64, a: PruvH, q: *const u8, m: i64, en: PruvH, ev: PruvH", Some("PruvH"), &format!(
                "pruv_g6_guard(|| {{ let pruv_prog: &str = pruv_g6_str(p, n); let pruv_cwd: &str = pruv_g6_str(q, m); \
                 pruv_g6_new({}(pruv_prog, pruv_g6_ref::<{}>(a), pruv_cwd, pruv_g6_ref::<{}>(en), pruv_g6_ref::<{}>(ev))) }})",
                helper, a_ty, a_ty, a_ty)));
        }
        "proc_write_str" | "proc_write_bytes" | "proc_close_stdin" | "proc_read"
        | "proc_read_all" => {
            let (params, pre, arg) = match op {
                "proc_write_str" => (
                    "h: PruvH, p: *const u8, n: i64",
                    "let pruv_d: &str = pruv_g6_str(p, n); ",
                    ", pruv_d",
                ),
                "proc_write_bytes" => (
                    "h: PruvH, p: *const u8, n: i64",
                    "let pruv_d: &[u8] = pruv_g6_slice::<u8>(p, n); ",
                    ", pruv_d",
                ),
                "proc_read" => ("h: PruvH, stream: i64, max: i64", "", ", stream, max"),
                _ => ("h: PruvH", "", ""),
            };
            return Ok(fn_text(
                sym,
                params,
                Some("PruvH"),
                &format!(
                    "pruv_g6_guard(|| {{ {}{}pruv_g6_new({}(pruv_o{})) }})",
                    pre,
                    proc_consume("h", p_ty),
                    helper,
                    arg
                ),
            ));
        }
        "proc_wait" | "proc_kill" => {
            return Ok(fn_text(sym, "h: PruvH, tag: *mut i64, val: *mut i64", None, &format!(
                "pruv_g6_guard(|| {{ let pruv_t: *mut i64 = pruv_g6_out(tag); let pruv_v: *mut i64 = pruv_g6_out(val); \
                 {}let pruv_r: ::std::result::Result<i64, i64> = {}(pruv_o); \
                 unsafe {{ match pruv_r {{ ::std::result::Result::Ok(pruv_x) => {{ *pruv_t = 1; *pruv_v = pruv_x; }} \
                 ::std::result::Result::Err(pruv_e) => {{ *pruv_t = 0; *pruv_v = pruv_e; }} }} }} }})",
                proc_consume("h", p_ty), helper)));
        }
        "proc_bytes" => {
            return Ok(fn_text(sym, "h: PruvH, stream: i64, data: *mut *const u8, len: *mut i64", None, &format!(
                "pruv_g6_guard(|| {{ if data.is_null() || len.is_null() {{ pruv_g6_repr(\"null output\") }} \
                 let pruv_p: &{p} = pruv_g6_ref::<{p}>(h); let _ = {h}(pruv_p, stream); \
                 let pruv_b: &::std::vec::Vec<u8> = pruv_proc_buf(pruv_p, stream); \
                 unsafe {{ *data = pruv_b.as_ptr(); *len = pruv_b.len() as i64; }} }})", p = p_ty, h = helper)));
        }
        _ => {}
    }
    let (params, arg) = match op {
        "proc_resize" => ("h: PruvH, cols: i64, rows: i64", ", cols, rows"),
        "proc_eof" | "proc_size" => ("h: PruvH, stream: i64", ", stream"),
        "proc_byte" => ("h: PruvH, stream: i64, i: i64", ", stream, i"),
        _ => ("h: PruvH", ""),
    };
    if matches!(
        op,
        "proc_resize"
            | "proc_pid"
            | "proc_ok"
            | "proc_error"
            | "proc_stdin_open"
            | "proc_eof"
            | "proc_size"
            | "proc_byte"
    ) {
        return Ok(fn_text(
            sym,
            params,
            Some("i64"),
            &format!(
                "pruv_g6_guard(|| {}(pruv_g6_ref::<{}>(h){}) as i64)",
                helper, p_ty, arg
            ),
        ));
    }
    Err(format!(
        "foreign_shim: no adapter for catalog operation {}",
        op
    ))
}

/// G10 net (G10_NET_SPEC 6): adapters of the helpers, parallel to proc_adapter (_net_adapter of foreign_shim.py).
/// connect / listen build a new box; accept borrows the Listener and builds a Socket box; updates and reads consume the
/// Socket box and return a new one; close / listener_close consume it and write (tag 1 = Ok, value 0); net_bytes hands
/// out a borrowed (data, len) view of the ORIGINAL s.buf, which the LLVM caller copies at once; the observers borrow the
/// handle and return i64 (bool as 0/1).
fn net_adapter(sym: &str, helper: &str, op: &str) -> R<String> {
    let (s_ty, l_ty) = ("pruv_Socket", "pruv_Listener");
    match op {
        "net_connect" | "net_listen" => {
            return Ok(fn_text(sym, "p: *const u8, n: i64, port: i64", Some("PruvH"), &format!(
                "pruv_g6_guard(|| {{ let pruv_h: &str = pruv_g6_str(p, n); pruv_g6_new({}(pruv_h, port)) }})", helper)));
        }
        "net_accept" => {
            return Ok(fn_text(
                sym,
                "l: PruvH",
                Some("PruvH"),
                &format!(
                    "pruv_g6_guard(|| pruv_g6_new({}(pruv_g6_ref::<{}>(l))))",
                    helper, l_ty
                ),
            ));
        }
        "net_write_str" | "net_write_bytes" | "net_write_some" | "net_shutdown_write"
        | "net_set_timeout" | "net_read" | "net_read_into" | "net_read_all" => {
            let (params, pre, arg) = match op {
                "net_write_str" => (
                    "h: PruvH, p: *const u8, n: i64",
                    "let pruv_d: &str = pruv_g6_str(p, n); ",
                    ", pruv_d",
                ),
                "net_write_bytes" => (
                    "h: PruvH, p: *const u8, n: i64",
                    "let pruv_d: &[u8] = pruv_g6_slice::<u8>(p, n); ",
                    ", pruv_d",
                ),
                "net_write_some" => (
                    "h: PruvH, p: *const u8, n: i64, done: *mut i64",
                    "let pruv_d: &[u8] = pruv_g6_slice::<u8>(p, n); let pruv_done: &mut i64 = unsafe { &mut *pruv_g6_out(done) }; ",
                    ", pruv_d, pruv_done",
                ),
                "net_read_into" => (
                    "h: PruvH, data: *mut u8, len: i64, done: *mut i64",
                    "let pruv_len = pruv_g6_nlen(len); let pruv_dst: &mut [u8] = if pruv_len == 0 { &mut [] } else { if data.is_null() { pruv_g6_repr(\"NULL data\") } unsafe { ::std::slice::from_raw_parts_mut(data, pruv_len) } }; let pruv_done: &mut i64 = unsafe { &mut *pruv_g6_out(done) }; ",
                    ", pruv_dst, pruv_done",
                ),
                "net_set_timeout" => ("h: PruvH, ms: i64", "", ", ms"),
                "net_read" => ("h: PruvH, max: i64", "", ", max"),
                _ => ("h: PruvH", "", ""),
            };
            return Ok(fn_text(
                sym,
                params,
                Some("PruvH"),
                &format!(
                    "pruv_g6_guard(|| {{ {}{}pruv_g6_new({}(pruv_o{})) }})",
                    pre,
                    proc_consume("h", s_ty),
                    helper,
                    arg
                ),
            ));
        }
        "net_close" | "net_listener_close" => {
            let t = if op == "net_listener_close" {
                l_ty
            } else {
                s_ty
            };
            return Ok(fn_text(sym, "h: PruvH, tag: *mut i64, val: *mut i64", None, &format!(
                "pruv_g6_guard(|| {{ let pruv_t: *mut i64 = pruv_g6_out(tag); let pruv_v: *mut i64 = pruv_g6_out(val); \
                 {}let pruv_r: ::std::result::Result<i64, i64> = {}(pruv_o); \
                 unsafe {{ match pruv_r {{ ::std::result::Result::Ok(pruv_x) => {{ *pruv_t = 1; *pruv_v = pruv_x; }} \
                 ::std::result::Result::Err(pruv_e) => {{ *pruv_t = 0; *pruv_v = pruv_e; }} }} }} }})",
                proc_consume("h", t), helper)));
        }
        "net_bytes" => {
            // the view is s.buf on the borrowed handle; the LLVM caller copies it once (no helper call, which would
            // copy the buffer again only to drop it)
            return Ok(fn_text(sym, "h: PruvH, data: *mut *const u8, len: *mut i64", None, &format!(
                "pruv_g6_guard(|| {{ if data.is_null() || len.is_null() {{ pruv_g6_repr(\"null output\") }} \
                 let pruv_s: &{s} = pruv_g6_ref::<{s}>(h); \
                 unsafe {{ *data = pruv_s.buf.as_ptr(); *len = pruv_s.buf.len() as i64; }} }})", s = s_ty)));
        }
        _ => {}
    }
    let (params, arg) = match op {
        "net_byte" => ("h: PruvH, i: i64", ", i"),
        _ => ("h: PruvH", ""),
    };
    if matches!(
        op,
        "net_ok"
            | "net_error"
            | "net_write_open"
            | "net_eof"
            | "net_size"
            | "net_byte"
            | "net_readable"
    ) {
        return Ok(fn_text(
            sym,
            params,
            Some("i64"),
            &format!(
                "pruv_g6_guard(|| {}(pruv_g6_ref::<{}>(h){}) as i64)",
                helper, s_ty, arg
            ),
        ));
    }
    if matches!(
        op,
        "net_listener_ok" | "net_listener_error" | "net_listener_port"
    ) {
        return Ok(fn_text(
            sym,
            params,
            Some("i64"),
            &format!(
                "pruv_g6_guard(|| {}(pruv_g6_ref::<{}>(h)) as i64)",
                helper, l_ty
            ),
        ));
    }
    Err(format!(
        "foreign_shim: no adapter for catalog operation {}",
        op
    ))
}

fn trusted_params(f: &Function, tt: &crate::typeinfo::TypeTable) -> R<(Vec<String>, Vec<String>)> {
    let mut params: Vec<String> = Vec::new();
    let mut args: Vec<String> = Vec::new();
    for (i, p) in f.params.iter().enumerate() {
        if p.mode_pos.is_some() && crate::intwidth::of(&p.ty).is_some() {
            params.push(format!("a{i}: *mut {}", p.ty));
            args.push(format!("unsafe {{ &mut *a{i} }}"));
            continue;
        }
        match p.ty.as_str() {
            ty if ty == "f64" || crate::intwidth::of(ty).is_some() => {
                params.push(format!("a{i}: {ty}"));
                args.push(format!("a{}", i));
            }
            "bool" => {
                params.push(format!("a{}: i64", i));
                args.push(format!("pruv_g6_b(a{})", i));
            }
            "str" => {
                params.push(format!("a{}: *const u8", i));
                params.push(format!("n{}: i64", i));
                args.push(format!("pruv_g6_str(a{}, n{})", i, i));
            }
            "array" => {
                params.push(format!("a{}: *const i64", i));
                params.push(format!("n{}: i64", i));
                args.push(format!("pruv_g6_slice::<i64>(a{}, n{})", i, i));
            }
            ty @ ("array_u8" | "array_u16") => {
                let elem = &ty[6..];
                params.push(format!("a{i}: *const {elem}"));
                params.push(format!("n{i}: i64"));
                args.push(format!("pruv_g6_slice::<{elem}>(a{i}, n{i})"));
            }
            "array_bool" => {
                params.push(format!("a{}: *const u8", i));
                params.push(format!("n{}: i64", i));
                args.push(format!("pruv_g6_bools(a{}, n{})", i, i));
            }
            ty if crate::gtype::is_tuple_name(ty) => {
                let n = crate::llvmgen::words(tt, ty)?;
                params.push(format!("a{i}: *const i64"));
                let expr = crate::bindings::rs_de(tt, ty, "words", 0)?;
                args.push(format!(
                    "{{ let words = pruv_g6_slice(a{i}, {n}); {expr} }}"
                ));
            }
            other => {
                return Err(format!(
                    "foreign_shim: unsupported trusted parameter type {}",
                    other
                ))
            }
        }
    }
    Ok((params, args))
}

/// `let x: String = f(args)` kept as a plain owned str array: the String result is written as (data, len)
/// with no box and no PRUV_G6_LIVE change; an empty String gives (NULL, 0). into_boxed_str makes the block layout
/// exactly (len, 1), as in the take adapter.
fn unbox_adapter(f: &Function, tt: &crate::typeinfo::TypeTable) -> R<String> {
    let (mut params, args) = trusted_params(f, tt)?;
    params.push("data: *mut *mut u8".to_string());
    params.push("len: *mut i64".to_string());
    Ok(fn_text(
        &unbox_adapter_sym(&f.name),
        &params.join(", "),
        None,
        &format!(
            "pruv_g6_guard(|| {{ \
             let _ = ::std::hint::black_box(pruv_g6_alloc::pruv_runtime_rust_allocator_v2 as unsafe extern \"C\" fn()); \
             if data.is_null() || len.is_null() {{ pruv_g6_repr(\"null output\") }} \
             let pruv_b: ::std::boxed::Box<str> = {}({}).into_boxed_str(); \
             let pruv_n: usize = pruv_b.len(); \
             if pruv_n == 0 {{ drop(pruv_b); unsafe {{ *data = ::std::ptr::null_mut(); *len = 0; }} }} \
             else {{ unsafe {{ *data = ::std::boxed::Box::into_raw(pruv_b) as *mut u8; *len = pruv_n as i64; }} }} }})",
            f.name,
            args.join(", ")
        ),
    ))
}

fn trusted_adapter(f: &Function, tt: &crate::typeinfo::TypeTable) -> R<String> {
    let (params, args) = trusted_params(f, tt)?;
    let call = format!("{}({})", f.name, args.join(", "));
    let s = adapter_sym(&f.name);
    let ps = params.join(", ");
    if crate::foreign::host_view(f) {
        // R-6p-19: a host view is written as (data, len) into host-owned bytes: no copy, no ownership
        // transfer; the helper already checked len <= 2^40. An empty view is written as (NULL, 0).
        let mut params = params;
        params.push("data: *mut *const u8".into());
        params.push("len: *mut i64".into());
        return Ok(fn_text(&s, &params.join(", "), None, &format!(
            "pruv_g6_guard(|| {{ if data.is_null() || len.is_null() {{ pruv_g6_repr(\"null output\") }} \
             let pruv_v: &'static str = {call}; \
             let pruv_p: *const u8 = if pruv_v.is_empty() {{ ::std::ptr::null() }} else {{ pruv_v.as_ptr() }}; \
             unsafe {{ *data = pruv_p; *len = pruv_v.len() as i64; }} }})")));
    }
    if crate::gtype::key_is_owned_descriptor(&f.ret) {
        let into_vec = if f.ret == "string" {
            ".into_bytes()"
        } else {
            ""
        };
        let mut params = params;
        params.push("out: *mut super::pruv_owned::PruvOwnedRaw".into());
        return Ok(fn_text(&s, &params.join(", "), None, &format!(
            "pruv_g6_guard(|| {{ pruv_g6_register(); let mut v = {call}{into_vec}; \
             ::std::hint::black_box(pruv_g6_alloc::pruv_runtime_rust_allocator_v2 as unsafe extern \"C\" fn()); \
             if v.capacity() > 1usize << 40 {{ v = v.into_boxed_slice().into_vec(); }} \
             let mut v = ::std::mem::ManuallyDrop::new(v); \
             let data = if v.capacity() == 0 {{ ::std::ptr::null_mut() }} else {{ v.as_mut_ptr().cast() }}; \
             unsafe {{ out.write(super::pruv_owned::PruvOwnedRaw {{ data, len: v.len() as i64, cap: v.capacity() as i64 }}); }} }})")));
    }
    // R-6z1-7e: an Option / Result of scalars is written as words like a tuple
    if crate::gtype::is_tuple_name(&f.ret)
        || crate::foreign::scalar_opt_result(&GType::from_key(&f.ret))
    {
        let mut params = params;
        params.push("out: *mut i64".into());
        let n = crate::llvmgen::words(tt, &f.ret)?;
        let writes = crate::bindings::rs_ser(tt, &f.ret, "result", "words", 0, &mut 0)?.join(" ");
        return Ok(fn_text(&s, &params.join(", "), None, &format!(
            "pruv_g6_guard(|| {{ let result = {call}; let mut words = [0i64; {n}]; {writes} unsafe {{ out.cast::<[i64; {n}]>().write(words); }} }})")));
    }
    if is_collection(&f.ret) {
        // G6b: the helper checked the result; box it once, even when empty
        return Ok(fn_text(
            &s,
            &ps,
            Some("PruvH"),
            &format!("pruv_g6_guard(|| pruv_g6_new({}))", call),
        ));
    }
    if f.ret == "unit" {
        return Ok(fn_text(
            &s,
            &ps,
            None,
            &format!("pruv_g6_guard(|| {{ {}; }})", call),
        ));
    }
    if f.ret == "bool" {
        return Ok(fn_text(
            &s,
            &ps,
            Some("i64"),
            &format!(
                "pruv_g6_guard(|| {{ let pruv_r: bool = {}; pruv_r as i64 }})",
                call
            ),
        ));
    }
    Ok(fn_text(
        &s,
        &ps,
        Some(&f.ret),
        &format!("pruv_g6_guard(|| {})", call),
    ))
}

fn coll_adapters(t: &GType) -> R<String> {
    let c = rty_t(t);
    if matches!(
        t.name.as_str(),
        "file" | "process" | "process_args" | "socket" | "listener" | "loop"
    ) {
        // G10: a handle has no len adapter
        return Ok(fn_text(
            &format!("{}drop__{}", PREFIX, cname(t)?),
            "h: PruvH",
            None,
            &format!("pruv_g6_guard(|| pruv_g6_free::<pruv_{}>(h))", cname(t)?),
        ));
    }
    let mut out = fn_text(
        &format!("{}len__{}", PREFIX, cname(t)?),
        "h: PruvH",
        Some("i64"),
        &format!("pruv_g6_guard(|| pruv_g6_ref::<{}>(h).len() as i64)", c),
    );
    out.push_str(&fn_text(
        &format!("{}drop__{}", PREFIX, cname(t)?),
        "h: PruvH",
        None,
        &format!("pruv_g6_guard(|| pruv_g6_free::<{}>(h))", c),
    ));
    Ok(out)
}

// ---------------------------------------------------------------------------
// the module
// ---------------------------------------------------------------------------

/// put the program prefix `pre` (`<pkg>__` or "") in front of the name of every adapter `fn_text` defined in
/// `text` (they all read `pub extern "C" fn pruv_g6_v1_...`); the helper texts are never touched
/// (`prefix_adapter` of foreign_shim.py)
fn prefix_adapter(text: &str, pre: &str) -> String {
    if pre.is_empty() {
        return text.to_string();
    }
    let key = format!("pub extern \"C\" fn {}", PREFIX);
    let to = format!("pub extern \"C\" fn {}{}", pre, PREFIX);
    text.replace(&key, &to)
}

/// text of `mod pruv_g6_shim` for the (concrete) program prog; deterministic.
/// unbox: sorted names of the trusted String functions lowered unboxed, one `<f>__str` adapter each;
/// pre: symbol prefix (`<pkg>__`, or "" for a program without a package name) of every `pruv_g6_v1_*` adapter
/// and of the `pruv_g6_bridge_v1` marker, as the .ll side references them
pub fn build_shim(
    prog: &Program,
    verified: bool,
    _trust_callers: bool,
    budget: u64,
    foreign_checks: &str,
    unbox: &[String],
    pre: &str,
) -> R<String> {
    let (cats, colls, trusted, observers) = collect(prog)?;
    // helper discovery: exactly the helpers (same texts, same mode and budget). The entry checks of the Rust
    // source backend are not emitted here (trust=True): the LLVM entries evaluate requires themselves.
    let items = shim_helpers(prog, verified, budget, foreign_checks, &observers)?;
    let mut out: Vec<String> = Vec::new();
    out.push(MOD_ALLOW.to_string());
    out.push("mod pruv_g6_shim {".to_string());
    let g10 = crate::foreign::uses_files(prog);
    if g10 {
        out.push(FILE_PRELUDE.to_string());
    }
    if crate::foreign::first_async_use(prog).is_some() {
        out.push(crate::codegen::async_proc_prelude(
            &std::env::var("PRUV_PROC_TEST_HOOK").unwrap_or_default(),
            &std::env::var("PRUV_ASYNC_TEST_HOOK").unwrap_or_default(),
        ));
    } else if crate::foreign::first_proc_use(prog).is_some() {
        out.push(crate::codegen::proc_prelude(
            &std::env::var("PRUV_PROC_TEST_HOOK").unwrap_or_default(),
        ));
    }
    if crate::foreign::first_net_use(prog).is_some()
        || crate::foreign::first_async_use(prog).is_some()
    {
        out.push(crate::codegen::net_prelude(
            &std::env::var("PRUV_NET_TEST_HOOK").unwrap_or_default(),
        ));
    }
    crate::foreign_codegen::add_net_write(
        &mut out,
        prog,
        &std::env::var("PRUV_NET_TEST_HOOK").unwrap_or_default(),
    );
    crate::foreign_codegen::add_net_readable(&mut out, prog);
    if crate::foreign::first_async_use(prog).is_some() {
        out.push(crate::codegen::async_prelude(
            &std::env::var("PRUV_ASYNC_TEST_HOOK").unwrap_or_default(),
        ));
    }
    crate::foreign_codegen::push_loop_runtime(
        &mut out,
        prog,
        &std::env::var("PRUV_ASYNC_TEST_HOOK").unwrap_or_default(),
    );
    out.push(contract_prelude_g6());
    if uses_array_type(prog, "array_u8") || g10 {
        out.push(CONTRACT_PRELUDE_U8.to_string());
    }
    if uses_array_type(prog, "array_bool") {
        out.push(CONTRACT_PRELUDE_BOOL.to_string());
    }
    if uses_str(prog, true) || uses_array_type(prog, "string") {
        // G6b: a String result indexed in an ensures
        out.push(CONTRACT_PRELUDE_STR.to_string());
    }
    out.push(G6_PRELUDE.to_string());
    if pre.is_empty() {
        out.push(BRIDGE_RUNTIME.to_string());
    } else {
        out.push(BRIDGE_RUNTIME.replace(
            &format!("pub static {}", BRIDGE_SYM),
            &format!("pub static {}{}", pre, BRIDGE_SYM),
        ));
    }
    if !unbox.is_empty()
        || trusted
            .values()
            .any(|f| crate::gtype::key_is_owned_descriptor(&f.ret))
    {
        out.push(TAKE_RUNTIME.to_string());
    }
    let map_values: std::collections::HashSet<_> = colls
        .values()
        .filter(|t| t.name == "hashmap")
        .filter_map(|t| t.args.get(1))
        .map(GType::to_key)
        .collect();
    if map_values.contains("option<f64>") {
        out.push("#[repr(C)] #[derive(Clone, Copy)] struct pruv_g6_opt_f64 { present: bool, value: f64 }".into());
    }
    let mut mirrors: Vec<&str> = Vec::new();
    for d in prog
        .types
        .iter()
        .filter(|d| map_values.contains(d.name()) && f64_map_record(d, &prog.types))
    {
        crate::emit_common::flat_record_closure(d, &prog.types, &mut mirrors);
    }
    for d in mirrors
        .iter()
        .filter_map(|n| prog.types.iter().find(|d| d.name() == *n))
    {
        let fields: Vec<_> = d
            .all_fields()
            .iter()
            .map(|f| format!("{}: {}", f.name, f.ty))
            .collect();
        out.push(format!(
            "#[repr(C)] #[derive(Clone, Copy, PartialEq)] struct {} {{ {} }}",
            d.name(),
            fields.join(", ")
        ));
    }
    let tt = crate::emit_common::make_type_table(prog);
    if trusted.values().any(|f| {
        std::iter::once(&f.ret)
            .chain(f.params.iter().map(|p| &p.ty))
            .any(|ty| crate::gtype::is_tuple_name(ty))
    }) {
        for decl in &prog.types {
            if let TypeDecl::Struct(s) = decl {
                if crate::gtype::is_tuple_name(&s.name) && crate::foreign::trusted_value(&s.name) {
                    out.push(crate::codegen::tuple_contract_converter(s)?);
                }
            }
        }
    }
    let mut adapters: Vec<String> = Vec::new();
    for (name, text) in &items {
        if !cats.contains_key(name) && !trusted.contains_key(name) {
            continue; // contract scans (map_updated) are not used by the LLVM entries
        }
        out.push(text.clone());
        if let Some((op, low)) = cats.get(name) {
            adapters.push(cat_adapter(name, op, low)?);
        } else if let Some(f) = trusted.get(name) {
            adapters.push(trusted_adapter(f, &tt)?);
        }
    }
    // The Rust backend emits reserve inline, so shim_helpers has no item for it.
    let checked = !verified || foreign_checks == "all" || prog.has_trusted_assumptions();
    for (name, (_, low)) in cats
        .iter()
        .filter(|(_, (op, _))| op == "vec_reserve")
        .collect::<BTreeMap<_, _>>()
    {
        adapters.push(vec_reserve_adapter(name, low_at(low, 0)?, checked));
    }
    for (name, (_, low)) in cats
        .iter()
        .filter(|(_, (op, _))| op == "vec_clear")
        .collect::<BTreeMap<_, _>>()
    {
        adapters.push(vec_clear_adapter(name, low_at(low, 0)?));
    }
    // The Rust backend emits set operations inline, so the i64 set adapters are written here.
    for (name, (op, low)) in cats
        .iter()
        .filter(|(_, (op, _))| op.starts_with("set_"))
        .collect::<BTreeMap<_, _>>()
    {
        // the LLVM call site checks the -1 status under the same flag (foreign_requires)
        adapters.push(set_adapter(
            name,
            op,
            low_at(low, 0)?,
            foreign_checks != "off",
        )?);
    }
    for (name, (_, low)) in cats
        .iter()
        .filter(|(_, (op, _))| op == "map_with_capacity")
        .collect::<BTreeMap<_, _>>()
    {
        let map = rty_t(&GType::new(
            "hashmap",
            vec![low_at(low, 0)?.clone(), low_at(low, 1)?.clone()],
        ));
        adapters.push(capacity_adapter(&adapter_sym(name), &map));
    }
    // the Rust backend emits `m.contains_key(&k)` inline, so the i64-key adapter is written here.
    for (name, (_, low)) in cats
        .iter()
        .filter(|(_, (op, _))| op == "map_contains")
        .collect::<BTreeMap<_, _>>()
    {
        adapters.push(map_contains_adapter(name, low)?);
    }
    for name in unbox {
        if let Some(f) = trusted.get(name) {
            adapters.push(unbox_adapter(f, &tt)?);
        }
    }
    for t in colls.values() {
        if t.name == "hashmap"
            && prog
                .types
                .iter()
                .flat_map(TypeDecl::all_fields)
                .any(|f| f.ty == t.to_key())
        {
            let ty = rty_t(t);
            adapters.push(fn_text(
                &clone_sym(&t.to_key())?,
                "h: PruvH",
                Some("PruvH"),
                &format!("pruv_g6_guard(|| pruv_g6_new(pruv_g6_ref::<{ty}>(h).clone()))"),
            ));
        }
        adapters.push(coll_adapters(t)?);
    }
    out.extend(adapters.iter().map(|a| prefix_adapter(a, pre)));
    crate::emit_common::insert_f64_libm(&mut out, 2); // R-6z1-15: contracts checked here call them too
    out.push("}".to_string());
    if crate::foreign::first_async_use(prog).is_some() {
        out.push("pub use self::pruv_g6_shim::PRUV_ASYNC_THREADS;".to_string());
    }
    // the test-only `queue_len` hook's counter is in the shim only under that hook (PRUV_ASYNC_TEST_HOOK, as the prelude)
    if crate::foreign::first_async_use(prog).is_some()
        && std::env::var("PRUV_ASYNC_TEST_HOOK").map_or(false, |h| h == "queue_len")
    {
        out.push("pub use self::pruv_g6_shim::PRUV_HOOK_QUEUED;".to_string());
    }
    let mut s = out.join("\n");
    s.push('\n');
    Ok(crate::foreign_codegen::rewrite_loop_runtime(s, prog))
}

fn async_adapter(sym: &str, helper: &str, op: &str) -> R<String> {
    let (params, ret, body) = match op {
        "ev_new" => (
            r#"a0: i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { pruv_g6_new({helper}(a0)) })"#,
        ),
        "ev_close" => (
            r#"a0: PruvH, tag: *mut i64, val: *mut i64"#,
            None,
            r#"pruv_g6_guard(|| { let pruv_t = pruv_g6_out(tag); let pruv_v = pruv_g6_out(val); if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); let pruv_r = {helper}(pruv_o0); unsafe { match pruv_r { ::std::result::Result::Ok(x) => { *pruv_t = 1; *pruv_v = x; } ::std::result::Result::Err(e) => { *pruv_t = 0; *pruv_v = e; } } } })"#,
        ),
        "ev_add_socket" => (
            r#"a0: PruvH, a1: PruvH"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); if a1.is_null() { pruv_g6_repr("null handle") } let pruv_o1: pruv_Socket = unsafe { *::std::boxed::Box::from_raw(a1 as *mut pruv_Socket) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, pruv_o1)) })"#,
        ),
        "ev_add_listener" => (
            r#"a0: PruvH, a1: PruvH"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); if a1.is_null() { pruv_g6_repr("null handle") } let pruv_o1: pruv_Listener = unsafe { *::std::boxed::Box::from_raw(a1 as *mut pruv_Listener) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, pruv_o1)) })"#,
        ),
        "ev_add_process" => (
            r#"a0: PruvH, a1: PruvH"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); if a1.is_null() { pruv_g6_repr("null handle") } let pruv_o1: pruv_Process = unsafe { *::std::boxed::Box::from_raw(a1 as *mut pruv_Process) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, pruv_o1)) })"#,
        ),
        "ev_add_timer" => (
            r#"a0: PruvH, a1: i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, a1)) })"#,
        ),
        "ev_wait" => (
            r#"a0: PruvH, a1: i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, a1)) })"#,
        ),
        "ev_wait_until" => (
            r#"a0: PruvH, a1: i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, a1)) })"#,
        ),
        "ev_refresh" => (
            r#"a0: PruvH"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0)) })"#,
        ),
        "ev_read" => (
            r#"a0: PruvH, a1: i64, a2: i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, a1, a2)) })"#,
        ),
        "ev_read_into" => (
            r#"a0: PruvH, a1: i64, data: *mut u8, len: i64, n: *mut i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); let len = pruv_g6_nlen(len); let dst = if len == 0 { &mut [] } else { if data.is_null() { pruv_g6_repr("NULL data") } unsafe { ::std::slice::from_raw_parts_mut(data, len) } }; pruv_g6_new({helper}(pruv_o0, a1, dst, unsafe { &mut *pruv_g6_out(n) })) })"#,
        ),
        "ev_write" => (
            r#"a0: PruvH, a1: i64, a2: *const u8, n2: i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, a1, pruv_g6_slice::<u8>(a2, n2))) })"#,
        ),
        "ev_shutdown_write" => (
            r#"a0: PruvH, a1: i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, a1)) })"#,
        ),
        "ev_accept" => (
            r#"a0: PruvH, a1: i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, a1)) })"#,
        ),
        "ev_proc_read" => (
            r#"a0: PruvH, a1: i64, a2: i64, a3: i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, a1, a2, a3)) })"#,
        ),
        "ev_proc_read_into" => (
            r#"a0: PruvH, a1: i64, stream: i64, data: *mut u8, len: i64, n: *mut i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); let len = pruv_g6_nlen(len); let dst = if len == 0 { &mut [] } else { if data.is_null() { pruv_g6_repr("NULL data") } unsafe { ::std::slice::from_raw_parts_mut(data, len) } }; pruv_g6_new({helper}(pruv_o0, a1, stream, dst, unsafe { &mut *pruv_g6_out(n) })) })"#,
        ),
        "ev_proc_write" => (
            r#"a0: PruvH, a1: i64, a2: *const u8, n2: i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, a1, pruv_g6_slice::<u8>(a2, n2))) })"#,
        ),
        "ev_proc_close_stdin" => (
            r#"a0: PruvH, a1: i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, a1)) })"#,
        ),
        "ev_proc_wait" => (
            r#"a0: PruvH, a1: i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, a1)) })"#,
        ),
        "ev_proc_wait_for" => (
            r#"a0: PruvH, a1: i64, a2: i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, a1, a2)) })"#,
        ),
        "ev_proc_write_for" => (
            r#"a0: PruvH, a1: i64, a2: *const u8, n2: i64, a3: i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, a1, pruv_g6_slice::<u8>(a2, n2), a3)) })"#,
        ),
        "ev_remove" => (
            r#"a0: PruvH, a1: i64"#,
            Some("PruvH"),
            r#"pruv_g6_guard(|| { if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); pruv_g6_new({helper}(pruv_o0, a1)) })"#,
        ),
        "ev_bytes" => (
            r#"a0: PruvH, data: *mut *const u8, len: *mut i64"#,
            None,
            r#"pruv_g6_guard(|| { if data.is_null() || len.is_null() { pruv_g6_repr("null output") } let pruv_l: &pruv_Loop = pruv_g6_ref::<pruv_Loop>(a0); unsafe { *data = pruv_l.buf.as_ptr(); *len = pruv_l.buf.len() as i64; } })"#,
        ),
        "ev_ok" => (
            r#"a0: PruvH"#,
            Some("i64"),
            r#"pruv_g6_guard(|| { {helper}(pruv_g6_ref::<pruv_Loop>(a0)) as i64 })"#,
        ),
        "ev_error" => (
            r#"a0: PruvH"#,
            Some("i64"),
            r#"pruv_g6_guard(|| { {helper}(pruv_g6_ref::<pruv_Loop>(a0)) as i64 })"#,
        ),
        "ev_cap" => (
            r#"a0: PruvH"#,
            Some("i64"),
            r#"pruv_g6_guard(|| { {helper}(pruv_g6_ref::<pruv_Loop>(a0)) as i64 })"#,
        ),
        "ev_count" => (
            r#"a0: PruvH"#,
            Some("i64"),
            r#"pruv_g6_guard(|| { {helper}(pruv_g6_ref::<pruv_Loop>(a0)) as i64 })"#,
        ),
        "ev_last" => (
            r#"a0: PruvH"#,
            Some("i64"),
            r#"pruv_g6_guard(|| { {helper}(pruv_g6_ref::<pruv_Loop>(a0)) as i64 })"#,
        ),
        "ev_kind" => (
            r#"a0: PruvH, a1: i64"#,
            Some("i64"),
            r#"pruv_g6_guard(|| { {helper}(pruv_g6_ref::<pruv_Loop>(a0), a1) as i64 })"#,
        ),
        "ev_eof" => (
            r#"a0: PruvH, a1: i64"#,
            Some("i64"),
            r#"pruv_g6_guard(|| { {helper}(pruv_g6_ref::<pruv_Loop>(a0), a1) as i64 })"#,
        ),
        "ev_write_open" => (
            r#"a0: PruvH, a1: i64"#,
            Some("i64"),
            r#"pruv_g6_guard(|| { {helper}(pruv_g6_ref::<pruv_Loop>(a0), a1) as i64 })"#,
        ),
        "ev_event_slot" => (
            r#"a0: PruvH"#,
            Some("i64"),
            r#"pruv_g6_guard(|| { {helper}(pruv_g6_ref::<pruv_Loop>(a0)) as i64 })"#,
        ),
        "ev_event_kind" => (
            r#"a0: PruvH"#,
            Some("i64"),
            r#"pruv_g6_guard(|| { {helper}(pruv_g6_ref::<pruv_Loop>(a0)) as i64 })"#,
        ),
        "ev_size" => (
            r#"a0: PruvH"#,
            Some("i64"),
            r#"pruv_g6_guard(|| { {helper}(pruv_g6_ref::<pruv_Loop>(a0)) as i64 })"#,
        ),
        "ev_byte" => (
            r#"a0: PruvH, a1: i64"#,
            Some("i64"),
            r#"pruv_g6_guard(|| { {helper}(pruv_g6_ref::<pruv_Loop>(a0), a1) as i64 })"#,
        ),
        "ev_exit" => (
            r#"a0: PruvH"#,
            Some("i64"),
            r#"pruv_g6_guard(|| { {helper}(pruv_g6_ref::<pruv_Loop>(a0)) as i64 })"#,
        ),
        "ev_now_ms" => (
            r#"a0: PruvH"#,
            Some("i64"),
            r#"pruv_g6_guard(|| { {helper}(pruv_g6_ref::<pruv_Loop>(a0)) as i64 })"#,
        ),
        _ => return crate::foreign_codegen::loop_adapter(sym, helper, op),
    };
    Ok(fn_text(sym, params, ret, &body.replace("{helper}", helper)))
}
