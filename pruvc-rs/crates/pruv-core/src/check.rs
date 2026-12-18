//! Type, effect and structure checker (counterpart of check.py). Fills in `ty` for every expression.
//! Function structure, check order, code, stage, message and fix match Python character for character.
//!
//! G3 A1: types are `GType` inside the checker; the AST carries them as key strings (gtype.rs `to_key`/`from_key`),
//! which are the plain legacy names for every non-generic program. Type parameters and written type arguments are
//! real AST fields (ast.rs); the checker records the instantiation (`inst`) and `enum_ty` on the nodes (Python check.py).

use crate::ast::*;
use crate::diagnostic::PruvError;
use crate::foreign::{
    catalog_fn, check_foreign_decl, check_ownership, is_async_observer, is_async_op, is_catalog,
    is_catalog_contract_only, is_file_observer, is_net_observer, is_proc_observer, CatFn, Takes,
};
use crate::gtype::{
    bind_args, check_arity, collection_arity, decl_owner, dependencies, fn_owner, format_type,
    is_element, is_value, key_is_collection_owner, key_is_vec_slice_arg, mk_array, mk_nominal,
    mk_option, mk_result_with_error, substitute, GType, Mapping, ParamId,
};
use crate::intwidth::{self, IntWidth};
use crate::typeinfo::{program_uses_inout, TypeTable};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

type Res<T> = Result<T, PruvError>;

fn i64t() -> GType {
    GType::i64()
}
fn boolt() -> GType {
    GType::bool()
}
fn f64t() -> GType {
    GType::new("f64", Vec::new())
}
fn unitt() -> GType {
    GType::unit()
}
fn strt() -> GType {
    GType::str()
}

/// What a contract-only built-in returns.
pub(crate) enum CRes {
    Bool,
    I64,
    /// The Option/Result payload type.
    Payload,
    ErrorPayload,
}

/// P2: pure (i64, i64) -> i64 bit builtins (check.py BIT_BUILTINS); later batches add names here.
pub(crate) const BIT_BUILTINS: [&str; 7] = [
    "band",
    "bor",
    "bxor",
    "wrapping_shl",
    "ushr",
    "wrapping_add",
    "wrapping_mul",
];

pub(crate) fn is_bit_builtin(n: &str) -> bool {
    BIT_BUILTINS.contains(&n)
}

/// P2 batch 4: byte-word access on [u8] (check.py WORD_BUILTINS).
pub(crate) const WORD_BUILTINS: [&str; 4] = ["load_be", "store_be", "load_le", "store_le"];

pub(crate) fn is_word_builtin(n: &str) -> bool {
    WORD_BUILTINS.contains(&n)
}

/// P2 batch 4: the value of an integer literal width argument n of load_be / store_be, 1..=8 (None otherwise).
pub(crate) fn word_width(e: &Expr) -> Option<i64> {
    match e {
        Expr::IntLit(l) if l.kind == crate::ast::LitKind::Int => {
            l.value.parse::<i64>().ok().filter(|v| (1..=8).contains(v))
        }
        _ => None,
    }
}

pub(crate) use crate::ast::is_array_lit;

/// P7: an integer literal without a type of its own (char/byte literals and constant uses carry theirs).
/// P18a: the IEEE binary64 scalar
pub(crate) fn is_f64(t: &GType) -> bool {
    t.owner.is_none() && t.name == "f64" && t.args.is_empty()
}

fn bare_lit(e: &Expr) -> bool {
    matches!(e, Expr::IntLit(l) if l.kind == crate::ast::LitKind::Int)
}

// Only bare integer arithmetic has no fixed width of its own. A typed
// literal, constant or place still determines its expression's type.
fn literal_arithmetic(e: &Expr) -> bool {
    match e {
        Expr::Binary(x)
            if matches!(x.op.as_str(), "+" | "-" | "*" | "/" | "%" | "@div" | "@rem") =>
        {
            literal_arithmetic(&x.left) && literal_arithmetic(&x.right)
        }
        _ => bare_lit(e),
    }
}

// Annotate every intermediate result to keep overflow checks at its
// operation. As in expr_inner, only signed expansions need truncation.
fn type_literals(e: &mut Expr, ty: &GType, width: &IntWidth) -> Res<()> {
    match e {
        Expr::Binary(x) => {
            type_literals(&mut x.left, ty, width)?;
            type_literals(&mut x.right, ty, width)?;
            if !width.signed {
                match x.op.as_str() {
                    "@div" => x.op = "/".into(),
                    "@rem" => x.op = "%".into(),
                    _ => {}
                }
            }
        }
        Expr::IntLit(lit) => {
            check_int_literal(lit, width)?;
        }
        _ => unreachable!(),
    }
    set_ty(e, ty);
    Ok(())
}

/// Built-ins used only in contracts: name -> (argument kind, result).
pub(crate) fn contract_only(n: &str) -> Option<(&'static str, CRes)> {
    match n {
        "is_some" => Some(("option", CRes::Bool)),
        "some_val" => Some(("option", CRes::Payload)),
        "is_ok" => Some(("result", CRes::Bool)),
        "ok_val" => Some(("result", CRes::Payload)),
        "err_val" => Some(("result", CRes::ErrorPayload)),
        "size" => Some(("size", CRes::I64)), // G9 A0: structural size of a non-generic nominal value
        "sorted" => Some(("sorted", CRes::Bool)), // P19 (R-6z2-1): a[i] <= a[j] for all i <= j
        _ => None,
    }
}

/// G9 A0: strongly connected components of the graph on nodes 0..n-1 (adj[i]: successors of i), iterative Tarjan.
/// -> member lists (each ascending), ordered by their smallest member.
fn sccs(n: usize, adj: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut index_of: Vec<i64> = vec![-1; n];
    let mut low: Vec<i64> = vec![0; n];
    let mut on_stack: Vec<bool> = vec![false; n];
    let mut stack: Vec<usize> = Vec::new();
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut counter: i64 = 0;
    for root in 0..n {
        if index_of[root] != -1 {
            continue;
        }
        index_of[root] = counter;
        low[root] = counter;
        counter += 1;
        stack.push(root);
        on_stack[root] = true;
        let mut work: Vec<(usize, usize)> = vec![(root, 0)];
        while let Some(&(v, i)) = work.last() {
            if i < adj[v].len() {
                let last = work.len() - 1;
                work[last] = (v, i + 1);
                let w = adj[v][i];
                if index_of[w] == -1 {
                    index_of[w] = counter;
                    low[w] = counter;
                    counter += 1;
                    stack.push(w);
                    on_stack[w] = true;
                    work.push((w, 0));
                } else if on_stack[w] {
                    low[v] = low[v].min(index_of[w]);
                }
            } else {
                work.pop();
                if let Some(&(p, _)) = work.last() {
                    low[p] = low[p].min(low[v]);
                }
                if low[v] == index_of[v] {
                    let mut comp: Vec<usize> = Vec::new();
                    loop {
                        let w = stack.pop().unwrap_or(v);
                        on_stack[w] = false;
                        comp.push(w);
                        if w == v {
                            break;
                        }
                    }
                    comp.sort();
                    out.push(comp);
                }
            }
        }
    }
    out.sort_by_key(|c| c[0]);
    out
}

/// G9 A0: shortest cycle start -> ... -> start inside `members` (breadth first, successors in adjacency order);
/// -> nodes beginning and ending with start.
fn cycle_through(start: usize, adj: &[Vec<usize>], members: &[usize]) -> Vec<usize> {
    let members: HashSet<usize> = members.iter().cloned().collect();
    let mut prev: HashMap<usize, Option<usize>> = HashMap::new();
    prev.insert(start, None);
    let mut queue: Vec<usize> = vec![start];
    let mut qi = 0usize;
    while qi < queue.len() {
        let v = queue[qi];
        qi += 1;
        for &w in &adj[v] {
            if !members.contains(&w) {
                continue;
            }
            if w == start {
                let mut chain: Vec<usize> = Vec::new();
                let mut x: Option<usize> = Some(v);
                while let Some(xv) = x {
                    chain.push(xv);
                    x = prev.get(&xv).cloned().unwrap_or(None);
                }
                chain.reverse(); // start ... v
                chain.push(start);
                return chain;
            }
            if !prev.contains_key(&w) {
                prev.insert(w, Some(v));
                queue.push(w);
            }
        }
    }
    vec![start, start]
}

/// G9 A0: [(variant name or None, field)] of a declaration in variant/field source order.
fn decl_fields(d: &TypeDecl) -> Vec<(Option<&str>, &FieldDecl)> {
    match d {
        TypeDecl::Struct(s) => s.fields.iter().map(|f| (None, f)).collect(),
        TypeDecl::Enum(e) => e
            .variants
            .iter()
            .flat_map(|v| v.fields.iter().map(move |f| (Some(v.name.as_str()), f)))
            .collect(),
    }
}

fn field_label(d: &str, vname: Option<&str>, field: &str) -> String {
    match vname {
        None => format!("{}.{}", d, field),
        Some(v) => format!("{}::{}.{}", d, v, field),
    }
}

/// The checked type key of an expression (None before the checker has seen it).
pub(crate) fn expr_ty(e: &Expr) -> &Ty {
    match e {
        Expr::InoutArg(x) => &x.ty,
        Expr::Move(x) => &x.ty,
        Expr::Spent(x) => &x.ty,
        Expr::IntLit(x) => &x.ty,
        Expr::BoolLit(x) => &x.ty,
        Expr::StrLit(x) => &x.ty,
        Expr::Var(x) => &x.ty,
        Expr::Unary(x) => &x.ty,
        Expr::Binary(x) => &x.ty,
        Expr::Call(x) => &x.ty,
        Expr::Index(x) => &x.ty,
        Expr::Ctor(x) => &x.ty,
        Expr::Quant(x) => &x.ty,
        Expr::StructLit(x) => &x.ty,
        Expr::EnumCtor(x) => &x.ty,
        Expr::FieldAccess(x) => &x.ty,
        Expr::IsVariant(x) => &x.ty,
        Expr::VariantField(x) => &x.ty,
    }
}

pub(crate) const RESERVED_TYPE_NAMES: [&str; 6] = ["Option", "Result", "Some", "None", "Ok", "Err"];

fn is_tail(s: &str) -> bool {
    s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// ^[A-Z][A-Za-z0-9_]*$ (ASCII)
pub(crate) fn type_name_ok(s: &str) -> bool {
    match s.chars().next() {
        Some(c) if c.is_ascii_uppercase() => is_tail(&s[1..]),
        _ => false,
    }
}

/// ^[a-z][A-Za-z0-9_]*$ (ASCII)
fn field_name_ok(s: &str) -> bool {
    match s.chars().next() {
        Some(c) if c.is_ascii_lowercase() => is_tail(&s[1..]),
        _ => false,
    }
}

/// Converts only the first character to ASCII case (names are ASCII identifiers, never empty).
pub(crate) fn cap_first(s: &str, upper: bool) -> String {
    let mut it = s.chars();
    match it.next() {
        Some(c) => {
            let c = if upper {
                c.to_ascii_uppercase()
            } else {
                c.to_ascii_lowercase()
            };
            format!("{}{}", c, it.as_str())
        }
        None => String::new(),
    }
}

fn terr(
    line: i64,
    col: i64,
    code: &str,
    msg: impl Into<String>,
    fix: impl Into<String>,
) -> PruvError {
    PruvError::new("type", line, col, code, msg, fix)
}

/// The type name as source spelling (Python `type_name`).
fn tn(t: &GType) -> String {
    format_type(t)
}

/// Whether the integer literal (sign plus decimal string) fits the given scalar type.
fn int_in_range(v: &str, width: &IntWidth) -> bool {
    v.parse::<i128>().is_ok_and(|n| width.contains(n))
}

fn check_int_literal(lit: &IntLit, width: &IntWidth) -> Res<GType> {
    if !int_in_range(&lit.value, width) {
        return Err(terr(
            lit.line,
            lit.col,
            "int_range",
            format!("integer literal out of {} range", width.name),
            "",
        ));
    }
    Ok(GType::new(width.name, Vec::new()))
}

fn is_narrow(ty: &GType) -> bool {
    ty.int_width()
        .is_some_and(|width| intwidth::is_narrow(width.name))
}

fn unsupported_small_int_arg(ty: &GType) -> bool {
    is_narrow(ty) || ty.name == "array_u16"
}

/// SD-LANG-2 R-6p-5d: `Option<u16>` is a narrow type argument (Rust `Option<u16>`); LG7-10 R-6p-5e: so is `Option<u8>`.
fn u16_option(ty: &GType) -> bool {
    ty.owner.is_none()
        && ty.name == "option"
        && ty.args.len() == 1
        && ty.args[0].owner.is_none()
        && matches!(ty.args[0].name.as_str(), "u16" | "u8" | "array_u16") // SD-LANG-7 R-6e-31d: `Option<[u16]>`
}

/// SD-LANG-3 R-6e-30b (was R-6e-29b / R-6p-5d): an untyped Some / None / Ok / Err where a typed `Option<X>` /
/// `Result<X, E>` is expected takes the expected type arguments (Rust infers them); other untyped constructors keep
/// the legacy i64 meaning.
fn fill_ctor_targs(e: &mut Expr, ty: &GType) {
    if let Expr::Ctor(ctor) = e {
        if ctor.targs.is_none() && ty.owner.is_none() && !ty.args.is_empty() {
            let fits = match ctor.name.as_str() {
                "Some" | "None" => ty.name == "option",
                _ => ty.name == "result",
            };
            if fits {
                let mut targs = vec![ty.args[0].clone()];
                if let Some(err) = ty.result_error().filter(|err| **err != i64t()) {
                    targs.push(err.clone());
                }
                ctor.targs = Some(targs);
            }
        }
    }
}

/// LG16-F2: a `String` or `Option<String>` map value
pub(crate) fn text_value(v: &GType) -> bool {
    v.owner.is_none() && (v.to_key() == "string" || v.name == "option" && v.has_string_value())
}

/// SD-LANG-31 R-6e-5a: `HashMap<[u16], V>` with an `i64` or `bool` value (Rust `HashMap<Vec<u16>, V>`); `[u16]` is
/// allowed only in this key slot of a top-level type (not nested in another type argument)
pub(crate) fn u16_key_map(ty: &GType) -> bool {
    ty.owner.is_none()
        && ty.name == "hashmap"
        && (ty.args.len() == 2 || ty.is_fx_map())
        && ty.args[0].owner.is_none()
        && ty.args[0].name == "array_u16"
        && matches!(ty.args[1].to_key().as_str(), "i64" | "bool")
}

/// GAPFIX-7 R-6p-23: `Option<w>` / `Vec<w>` for a wide integer width w (u64 usize u32 i32).
fn wide_int_wrapper(ty: &GType) -> bool {
    ty.owner.is_none()
        && matches!(ty.name.as_str(), "option" | "vec")
        && ty.args.len() == 1
        && ty.args[0].owner.is_none()
        && ty.args[0].args.is_empty()
        && crate::intwidth::is_wide_arg(&ty.args[0].name)
}

/// R-6f-23 (GAPFIX-11): `Option<Vec<w>>`, the one two-level wide shape (hand Rust `Option<Vec<usize>>`).
fn option_wide_vec(ty: &GType) -> bool {
    ty.owner.is_none()
        && ty.name == "option"
        && ty.args.len() == 1
        && ty.args[0].name == "vec"
        && wide_int_wrapper(&ty.args[0])
}

/// GAPFIX-18 (LMAPWC-G1): `Vec<Option<w>>`, a vector of wide optional integers (hand Rust `Vec<Option<usize>>`).
/// LG7-5 (R-6e-22b): a row of `Vec<Vec<T>>`, a `Vec<T>` of an i64, bool or String element (two levels only)
pub(crate) fn nested_row(ty: &GType) -> bool {
    ty.owner.is_none()
        && ty.name == "vec"
        && matches!(ty.args.as_slice(), [e] if e.owner.is_none() && matches!(e.to_key().as_str(), "i64" | "bool" | "string"))
}

fn vec_wide_option(ty: &GType) -> bool {
    ty.owner.is_none()
        && ty.name == "vec"
        && ty.args.len() == 1
        && ty.args[0].name == "option"
        && wide_int_wrapper(&ty.args[0])
}

fn contains_unsupported_small_int_arg(ty: &GType) -> bool {
    if u16_option(ty) {
        return false;
    }
    // L-gaps 20: `[T; N]` reaches a type argument only as `Option<[T; N]>` (the parser
    // gates the position), and its element is a value, not a type argument
    if ty.is_fixed() {
        return false;
    }
    unsupported_small_int_arg(ty)
        || ty.args.iter().any(contains_unsupported_small_int_arg)
        || crate::gtype::tuple_components(&ty.name).is_some_and(|fields| {
            fields
                .iter()
                .any(|field| contains_unsupported_small_int_arg(&GType::from_key(field)))
        })
}

fn small_int_unsupported(line: i64, col: i64, msg: impl Into<String>, fix: &str) -> PruvError {
    terr(line, col, "small_int_unsupported", msg, fix)
}

fn small_int_op(line: i64, col: i64, op: &str) -> PruvError {
    terr(
        line,
        col,
        "small_int_op",
        format!(
            "operator `{}` is unsupported on integer types other than i64",
            op
        ),
        "use i64(x) to widen the operand",
    )
}

#[derive(Clone)]
struct Entry {
    ty: GType,
    mutable: bool,
    kind: &'static str, // "param" | "inout" (G5) | "result" | "local" | "bound"
}
impl Entry {
    fn scalar_mut_binder(&self) -> bool {
        self.kind == "map_inout"
            && (self.ty == i64t() || self.ty == boolt() || crate::intwidth::is_wide_arg(&self.ty.name)
            // LMAPWC-G1: a `vec_at_mut` binder over `Vec<Option<bool|wide>>` is a Copy scalar slot too (`Option<i64>` is the
            // legacy g6 element, outside this rule)
            || crate::llvmgen::scalar_option_elem(&self.ty.to_key()))
    }
}

type Scope = HashMap<String, Entry>;

fn ghost_error(line: i64, col: i64, code: &str, message: impl Into<String>) -> PruvError {
    PruvError::new("ghost", line, col, code, message, "")
}

#[derive(Clone)]
struct FuncInfo {
    has_cost: bool,
    src_name: String,
    line: i64,
    col: i64,
    params: Vec<GType>,
    /// G5 A0: parameter names (position of `old(a)`, messages)
    pnames: Vec<String>,
    /// G5 A0: parameter is `inout`
    inout: Vec<bool>,
    ret: GType,
    effects: Vec<String>,
    tparams: Vec<TParam>,
    /// G6: a `trusted rust fn` (cannot be called in a contract)
    foreign: bool,
    /// P13o: an `opaque fn` (a contract call stays an uninterpreted application until `reveal`)
    opaque: bool,
    pred: bool,
    /// SD-LANG-9 (R-6o-7): a proof-only `lemma fn`
    lemma: bool,
    /// P7-1 B: the result may borrow from the arguments (`from`), so no argument is a call-duration `[T; N]` borrow
    holds_args: bool,
    view_output: Option<usize>,
}

enum ViewUse {
    Argument,
    Slice,
    Key,
    Comparison,
}

struct Checker {
    funcs: HashMap<String, Rc<FuncInfo>>,
    decls: HashMap<String, TypeDecl>, // first declaration
    handles: HashSet<String>,
    tt: TypeTable,
    cur_name: String,
    cur_ret: GType,
    entry_owned_sum: bool,
    borrowed_result: bool,
    has_host_views: bool,
    deferred_view_alias: Option<PruvError>,
    place_functions: crate::borrowed::PlaceFunctions,
    try_count: usize,
    used_effects: BTreeSet<String>,
    /// SD-LANG-15: the first bare name an owning position cloned (`return o` of an owned `Option<P>`), named in a
    /// missing `alloc` so the fix offers `move`
    clone_name: Option<String>,
    /// Expected array type, turned on only when the right-hand expression of a let/reassignment/return is itself an alloc call (alloc takes it right away).
    alloc_want: Option<GType>,
    // G3: type-parameter context of the declaration being checked
    ctx_names: HashSet<String>,
    ctx_generic: bool,
    elem_params: Vec<ParamId>,
    /// P14: the trait table and the trait-bounded parameters of the current declaration
    traits: crate::traits::Traits,
    trait_params: Vec<(ParamId, String)>,
    /// type name -> number of type parameters (for gtype::check_arity / is_value)
    arg_decls: HashMap<String, usize>,
    /// G6: crate names given with --rust-extern
    externs: Vec<String>,
    callback_functions: HashSet<String>,
    /// P13: closure value stub -> the function it runs
    closure_targets: HashMap<String, String>,
    sort_callbacks_with_contract: HashSet<String>,
    excluded_sort_callbacks: HashSet<String>,
    /// G6: function name -> `take` flags of its parameters (for the ownership checker)
    takes: Takes,
    /// Location of the field move allowed in the current field assignment.
    field_move: Option<(i64, i64)>,
    array_replace: Option<String>,
    /// The source move of a builtin vector push or map insert assigned back to its inout parameter.
    inout_collection_move: Option<(i64, i64)>,
    /// G-DB16-1: array binders of the enclosing match arms that may be moved (consuming match on an owned local)
    match_movable: HashSet<String>,
    /// G-DB16-1: every binder of an enclosing match arm (a view, never an owner)
    arm_binders: HashSet<String>,
    /// L-gaps 16 (LG15-MB): struct and enum binders of the enclosing user-enum match arms; moving one whole needs
    /// match_movable (a consuming match on an owned local)
    record_binders: HashSet<String>,
    /// L-gaps 16 review: the variable scrutinees of every enclosing user-enum match arm (also of types that are not
    /// extended, which active_roots leaves out); a match on one of them is not consuming
    open_scruts: Vec<String>,
    /// L-gaps 16 review: binders of a boxed (recursive SCC) payload field; never moved whole
    boxed_binders: HashSet<String>,
    /// P9a-5: per open value `match`: the arm type (fixed by `want` or the first arm that is not a bare literal),
    /// the arms whose bare literal waits for it, and the number of arms checked so far.
    value_arms: Vec<(Option<GType>, Vec<usize>, usize)>,
    /// LG7-4 (R-6g9-24): the `value_arms` depth whose arms are `ref str` views (a value match returned as a view)
    view_arms: Option<usize>,
    /// P9a-6: counter for the fresh field names of a lowered pattern match
    pat_tmp: usize,
    products: Vec<ProductShape>,
    collection_records: std::cell::RefCell<HashSet<String>>,
    nested_records: HashSet<String>,
    holder_records: HashSet<String>,
    native_holders: HashSet<String>,
    read_context: Option<usize>,
    statement_call: Option<usize>,
    borrowed_text: Option<usize>,
    /// R-6g9-3: the R-6g8-3 static text locals of the function being checked (they need no `alloc`)
    static_lets: HashSet<String>,
    /// R-6g9-3: positions of the `[]` literals a view position accepted; any other `[]` is rejected
    empty_views: HashSet<(i64, i64)>,
    /// R-6g9-3: the string literal checked next is a static text local's value
    static_lit: bool,
    /// R-6g8-3 (LG7-12): the value `if` / `match` checked next is a static text local's value: its result arms (only)
    /// are static text, so a literal arm charges no alloc
    static_arms: bool,
    /// LG7-12: per value `match` frame (as `value_arms`), whether its arms are static text
    static_arm_frames: Vec<bool>,
    /// R-6g9-19: the function being checked is a static text fn (codegen::static_str_fn)
    static_fn: bool,
    /// SD-LANG-2 R-6t-4d: (callee, parameter index, line, col) of each fixed `[T; N]` place lent to an inout `[T]`
    fixed_inout_lends: Vec<(String, usize, i64, i64)>,
    map_roots: Vec<(String, Vec<String>, Vec<String>)>,
    map_iterations: Vec<(String, Vec<String>)>,
    /// P4: collections iterated by an enclosing `for x in v` (read-only while the loop runs).
    for_holds: Vec<(String, Vec<String>)>,
    /// P4: enclosing range `for` loops: (position of the synthesized step, loop variable).
    for_steps: Vec<(i64, i64, String)>,
    /// P5: enclosing while/for loops: (label, map_roots depth, map_iterations depth) at loop entry.
    loop_frames: Vec<(Option<String>, usize, usize, Option<(i64, i64, ForHead)>)>,
    // ---- G9 A0 metadata ----
    /// recursive type SCCs (names in declaration order), SCC-number order
    type_sccs: Vec<Vec<String>>,
    nominal_slices: HashMap<String, HashSet<String>>,
    recursive_vec_elements: HashSet<String>,
    /// "Decl.field" / "Enum::Variant.field" of every intra-SCC (boxed) field
    boxed: Vec<String>,
    /// (declaration name, variant name or None) holding at least one boxed field
    boxed_decls: HashSet<(String, Option<String>)>,
    /// names of extended declarations
    extended: HashSet<String>,
    /// declarations transitively containing a buffer (array/str) field
    buffered: HashSet<String>,
    /// P18a-2 (RUST_PARITY §16.2): declarations holding an f64 directly or through nested declarations
    floated: HashSet<String>,
    /// recursive function SCCs (names in function order)
    fn_sccs: Vec<Vec<String>>,
    /// (caller name, call line, call col, call targs, callee name) of every checked user call
    call_log: Vec<(String, i64, i64, Option<Vec<GType>>, String)>,
    /// P7-1 R1: type parameters (owner, index) compared with `==` in a contract
    eq_tparams: HashSet<(String, usize)>,
    /// P7-1 R1: (call line, call col, call targs, callee name) of every user call with type arguments, contracts included
    targ_log: Vec<(i64, i64, Vec<GType>, String)>,
    /// Roots of enclosing extended matches, with a flag for map_get scrutinees.
    active_roots: Vec<(String, bool)>,
    /// Places held by map_get Some arms, checked for overlap when taking an entry.
    map_read_paths: Vec<(String, Vec<String>)>,
    /// R-6e-8: (root, field path) of enclosing matches on extended places of inout roots
    match_paths: Vec<(String, Vec<String>)>,
    cur_cost: bool,
    /// SD-LANG-9 (R-6o-7): the function being checked is a `lemma fn`
    cur_lemma: bool,
    s5_errors: Vec<(String, PruvError)>,
    par_groups: Vec<Vec<Expr>>,
    /// G4 A0: explicit visibility mode (the declaration names are resolved identities)
    explicit: bool,
    /// G4 A0: per function (same index as Program.functions): a host entry
    host_entry: Vec<bool>,
    /// G5 A0: enables the contextual builtin `old`
    uses_inout: bool,
    /// G5: kind of the expression being checked: requires/ensures/decreases/invariant/assert/code/par
    ckind: &'static str,
    ghost_init: bool,
    // ---- P06: contract expansion of user functions (check.py x_*) ----
    /// function name -> why a contract cannot expand it, or a raw copy of its body
    x_raw: HashMap<String, Result<Vec<Stmt>, String>>,
    /// function name -> its checked template (an expression over its parameters)
    x_memo: HashMap<String, Expr>,
    /// templates being built (recursion)
    x_busy: HashSet<String>,
    /// set by `call` on a contract call: the expansion that replaces the Call node
    x_pending: Option<Expr>,
    x_guards: Vec<Expr>,
    /// R-6-2h (GAPFIX-14b S5): functions a contract applies as their ensures-symbol (loop or recursive bodies)
    x_sym: HashSet<String>,
    /// R-6-2h: (caller, F, line, col) of each ensures-symbol application
    x_sym_apps: Vec<(String, String, i64, i64, HashSet<String>)>,
    /// R-6-2h: off while x_auto builds code-call facts, so an ensures symbol never makes an unrelated caller's fact
    x_sym_off: bool,
    /// R-6-2h: one graph over code calls (trusted ones too), contract expansions and ensures-symbol applications
    x_edges: Vec<(String, String)>,
    contract_vec_slice: Option<(i64, i64)>,
    /// G5: identity of the call allowed at the statement boundary of the statement being checked
    boundary: Option<usize>,
    /// G5 A0: parameter names of the function being checked
    cur_params: Vec<String>,
    /// LG6: checking the operands of a subview(...) argument
    in_view: bool,
    /// GAPFIX-14a S1 (R-6d-3d): a String place may stand for a `str` view here (a `let` view, a view `if` arm,
    /// a `vec_push::<ref str>` value, a `vec_join` separator); other view positions keep asking for a `str`
    string_place_view: bool,
    /// P7-1 B: the next user_arg_slices is a direct internal call argument, which may borrow a [T; N] as [T]
    fixed_borrow: bool,
}

/// Check R-6f-20 after catalog types and nominal identities have been resolved.
fn check_sealed(prog: &Program, host: impl Fn(usize) -> bool) -> Res<()> {
    let mut sealed = HashSet::new();
    for d in &prog.types {
        let TypeDecl::Struct(s) = d else { continue };
        if !s.sealed || s.is_handle() {
            continue;
        }
        sealed.insert(s.name.clone());
        if !s.tparams.is_empty() {
            return Err(terr(
                s.line,
                s.col,
                "sealed_field",
                "sealed structs cannot be generic",
                "",
            ));
        }
        for f in &s.fields {
            if f.borrowed
                || !(GType::from_key(&f.ty).int_width().is_some()
                    || matches!(
                        f.ty.as_str(),
                        "bool"
                            | "f64"
                            | "string"
                            | "option<string>"
                            | "array"
                            | "array_bool"
                            | "array_u8"
                            | "vec<i64>"
                            | "vec<bool>"
                            | "vec<string>"
                    ))
            {
                return Err(terr(
                    f.line,
                    f.col,
                    "sealed_field",
                    format!("unsupported sealed field {}", f.name),
                    "",
                ));
            }
        }
    }
    if sealed.is_empty() {
        return Ok(());
    }
    let mut nested = sealed.clone();
    loop {
        let size = nested.len();
        for d in &prog.types {
            if d.all_fields().iter().any(|f| {
                dependencies(&GType::from_key(&f.ty))
                    .iter()
                    .any(|n| nested.contains(n))
            }) {
                nested.insert(d.name().to_string());
            }
        }
        if nested.len() == size {
            break;
        }
    }
    let contains = |t: &GType| dependencies(t).iter().any(|n| nested.contains(n));
    for (_, f) in prog.functions.iter().enumerate().filter(|(i, _)| host(*i)) {
        let ret = GType::from_key(&f.ret);
        if f.params.iter().any(|p| {
            contains(&GType::from_key(&p.ty)) && (p.mode_pos.is_some() || !sealed.contains(&p.ty))
        }) || contains(&ret)
            && !sealed.contains(&f.ret)
            && !(ret.name == "option"
                && ret
                    .args
                    .first()
                    .is_some_and(|v| sealed.contains(&v.to_key())))
        {
            return Err(terr(
                f.line,
                f.col,
                "entry_signature",
                format!("unsupported sealed type in host entry {}", f.name),
                "",
            ));
        }
    }
    Ok(())
}

/// Reject foreign u16 buffers and host or foreign fixed-length arrays, including in nested types.
fn check_u16_boundary(prog: &Program, host: impl Fn(usize) -> bool) -> Res<()> {
    fn contains(
        ty: &GType,
        decls: &HashMap<&str, &TypeDecl>,
        seen: &mut HashSet<String>,
        hit: fn(&GType) -> bool,
    ) -> bool {
        hit(ty)
            || ty.args.iter().any(|arg| contains(arg, decls, seen, hit))
            || (ty.is_user_type()
                && seen.insert(ty.name.clone())
                && decls.get(ty.name.as_str()).is_some_and(|decl| {
                    decl_fields(decl)
                        .iter()
                        .any(|(_, field)| contains(&GType::from_key(&field.ty), decls, seen, hit))
                }))
    }

    let decls = prog.types.iter().map(|d| (d.name(), d)).collect();
    for (i, f) in prog.functions.iter().enumerate() {
        // closure / trait stubs carry a foreign marker but are not trusted fns (P13 FnOnce(inout Vec<Field>))
        if !f.trusted() && !host(i) {
            continue;
        }
        let sig = || std::iter::once(&f.ret).chain(f.params.iter().map(|p| &p.ty));
        let mut seen = HashSet::new();
        if f.trusted()
            && sig().any(|ty| {
                ty != "array_u16"
                    && !crate::gtype::is_tuple_name(ty)
                    && contains(&GType::from_key(ty), &decls, &mut seen, |t| {
                        t.name == "array_u16"
                    })
            })
        {
            return Err(small_int_unsupported(
                f.line, f.col,
                "a trusted rust fn takes [u16] only as a direct `[u16]` parameter (already a borrowed read); `ref [u16]` and [u16] inside another type are not allowed",
                "write the parameter as `xs: [u16]`; convert other [u16] uses in a Rust adapter",
            ));
        }
        let mut seen = HashSet::new();
        if sig().any(|ty| contains(&GType::from_key(ty), &decls, &mut seen, GType::is_fixed)) {
            // P7-1: no host or foreign ABI carries [T; N] (directly or inside a struct field)
            return Err(terr(f.line, f.col, "fixed_array_position",
                format!("{} has a fixed-length array in its signature, which a host entry or trusted rust fn cannot have", f.name),
                "keep the fixed-length array inside the Pruv code: pass a buffer ([T]) or its elements at the boundary"));
        }
    }
    Ok(())
}

/// G4 A0: `check_with_externs` for an explicit-mode program: resolves the names of the whole program to identities first
/// (modules::resolve), then runs the same checker plus the host-entry signature rules.
pub fn check_explicit(
    prog: &mut Program,
    g4: &mut crate::modules::G4,
    externs: &[String],
) -> Result<TypeTable, PruvError> {
    check_explicit_target(prog, g4, externs, None)
}

pub fn check_explicit_target(
    prog: &mut Program,
    g4: &mut crate::modules::G4,
    externs: &[String],
    napi_states: Option<&[String]>,
) -> Result<TypeTable, PruvError> {
    crate::modules::resolve(prog, g4)?;
    crate::methods::resolve(prog)?; // P9b: method calls become calls of the impl functions
    crate::modules::contract_methods(prog, g4)?;
    expand_match_forms(prog)?;
    // P9b-2: a method is never a host entry (R-6x-5), so its signature is not a host boundary
    let methods: HashSet<&str> = prog.methods.iter().map(|m| m.func.as_str()).collect();
    let not_method = |i: usize| !methods.contains(prog.functions[i].name.as_str());
    check_u16_boundary(prog, |i| {
        g4.fn_meta.get(i).is_some_and(|m| m.host_entry) && not_method(i)
    })?;
    let src_names: Vec<String> = g4.fn_meta.iter().map(|m| m.src_name.clone()).collect();
    let hosts: Vec<bool> = g4.fn_meta.iter().map(|m| m.host_entry).collect();
    crate::borrowed::prepare(prog, &hosts)?;
    let mut c = Checker::new(prog, externs, &src_names)?;
    prog.uses_inout = Some(c.uses_inout); // G5 A0: lets the staging guard skip its walk for inout-free programs
    c.explicit = true;
    c.host_entry = hosts.clone();
    c.excluded_sort_callbacks.extend(
        prog.functions
            .iter()
            .zip(&hosts)
            .filter(|(_, host)| **host)
            .map(|(f, _)| f.name.clone()),
    );
    c.run(prog, napi_states)?;
    for (i, decl) in prog.types.iter().enumerate().skip(g4.ty_meta.len()) {
        g4.register_tuple(i, decl.name().to_owned());
    }
    crate::borrowed::check(prog, &c.place_functions, &c.extended)?;
    if let Some(e) = c.deferred_view_alias {
        return Err(e);
    }
    prog.contract_vec_slice = c.contract_vec_slice;
    // R-6o-5: an opaque pred stays for the verifier (its symbol, reveal and totality); opaque_inline removes it
    g4.remove_preds(&prog.functions, false);
    prog.functions.retain(|f| !f.pred || f.opaque);
    Ok(c.tt)
}

/// Checks the program, fills in ty for every expression, and returns the type table.
pub fn check(prog: &mut Program) -> Result<TypeTable, PruvError> {
    check_with_externs(prog, &[])
}

/// `check` with the crate names given with --rust-extern (G6: crates a trusted rust fn path may start with besides std).
pub fn check_with_externs(prog: &mut Program, externs: &[String]) -> Result<TypeTable, PruvError> {
    crate::methods::resolve(prog)?; // P9b: method calls become calls of the impl functions
    crate::closures::lower(prog)?;
    let methods: HashSet<&str> = prog.methods.iter().map(|m| m.func.as_str()).collect();
    let public = |i: usize| {
        prog.explicit
            .as_ref()
            .and_then(|e| e.fns.get(i))
            .is_some_and(|m| m.is_pub || m.host_entry)
            && !methods.contains(prog.functions[i].name.as_str())
    };
    check_u16_boundary(prog, public)?;
    expand_match_forms(prog)?;
    crate::borrowed::prepare(prog, &[])?;
    let mut c = Checker::new(prog, externs, &[])?;
    prog.uses_inout = Some(c.uses_inout); // G5 A0: lets the staging guard skip its walk for inout-free programs
    c.run(prog, None)?;
    crate::borrowed::check(prog, &c.place_functions, &c.extended)?;
    if let Some(e) = c.deferred_view_alias {
        return Err(e);
    }
    prog.contract_vec_slice = c.contract_vec_slice;
    prog.functions.retain(|f| !f.pred || f.opaque); // R-6o-5: opaque_inline removes an opaque pred
    Ok(c.tt)
}

/// P8: completes every `if let` and `let ... else` into a full match before any pass reads the program: arm 0 is the
/// written pattern, and every other variant of the scrutinee type gets an arm whose body is a copy of `els` (the
/// else block) and whose binders are fresh unused names. `els` is emptied, so later passes see an ordinary match and
/// the form only steers how the Rust backend prints it. A `let ... else` block must diverge
/// (type/let_else_fallthrough). The binder count of a synthesized `Ok` arm is fixed by `match_arms` once the payload
/// type is known (`Ok(())` binds nothing).
pub(crate) fn expand_match_forms(prog: &mut Program) -> Result<(), PruvError> {
    let variants: HashMap<String, Vec<(String, usize)>> = prog
        .types
        .iter()
        .filter_map(|d| match d {
            TypeDecl::Enum(e) => Some((
                e.name.clone(),
                e.variants
                    .iter()
                    .map(|v| (v.name.clone(), v.fields.len()))
                    .collect(),
            )),
            TypeDecl::Struct(_) => None,
        })
        .collect();
    let mut n = 0usize;
    for f in prog.functions.iter_mut() {
        expand_forms_block(&mut f.body, &variants, &mut n)?;
    }
    Ok(())
}

/// P8: the lets that destructure the arm temporary `tmp` of tuple type `g` by the patterns `ps`, in source order.
/// Components are scalars (integers, `bool`, `char`) or tuples of them: an owned or struct component would need a
/// move out of the matched value (type/tuple_pattern_owned).
fn lower_arm_pat(
    tmp: &str,
    ps: &[TuplePat],
    g: &GType,
    line: i64,
    col: i64,
    out: &mut Vec<Stmt>,
) -> Result<(), PruvError> {
    let comps = if g.args.is_empty() {
        crate::gtype::tuple_components(&g.name)
    } else {
        None
    };
    let Some(comps) = comps else {
        return Err(terr(
            line,
            col,
            "tuple_pattern_type",
            format!("a tuple pattern needs a tuple payload, found {}", tn(g)),
            "bind the payload with a name",
        ));
    };
    if comps.len() != ps.len() {
        return Err(terr(
            line,
            col,
            "tuple_pattern_type",
            format!(
                "the pattern has {} components but {} has {}",
                ps.len(),
                tn(g),
                comps.len()
            ),
            "write one binder or `_` per component",
        ));
    }
    for (i, (p, k)) in ps.iter().zip(comps.iter()).enumerate() {
        let read = |l: i64, c: i64| {
            Expr::FieldAccess(FieldAccess {
                line: l,
                col: c,
                ty: None,
                field: i.to_string(),
                base: Box::new(Expr::Var(Var {
                    line: l,
                    col: c,
                    name: tmp.to_string(),
                    ty: None,
                })),
            })
        };
        let kg = GType::from_key(k);
        let scalar =
            kg.args.is_empty() && (crate::intwidth::of(&kg.name).is_some() || kg.name == "bool");
        match p {
            TuplePat::Wild => {}
            TuplePat::Bind(l, c, name, mutable) => {
                if !scalar {
                    return Err(terr(*l, *c, "tuple_pattern_owned",
                        format!("the tuple pattern component {} has type {}; a match pattern binds only integer, bool \
                                 and char components", name, tn(&kg)),
                        "bind the whole tuple and destructure it with a let"));
                }
                out.push(Stmt::Let(Let {
                    ghost: false,
                    borrowed: false,
                    line: *l,
                    col: *c,
                    name: name.clone(),
                    mutable: *mutable,
                    ty: k.clone(),
                    value: read(*l, *c),
                    refine: None,
                }));
            }
            TuplePat::Tuple(l, c, inner) => {
                let t = format!("{}_{}", tmp, i);
                out.push(Stmt::Let(Let {
                    ghost: false,
                    borrowed: false,
                    line: *l,
                    col: *c,
                    name: t.clone(),
                    mutable: false,
                    ty: k.clone(),
                    value: read(*l, *c),
                    refine: None,
                }));
                lower_arm_pat(&t, inner, &kg, *l, *c, out)?;
            }
        }
    }
    Ok(())
}

/// P8b: the shape of a slice pattern arm (parser `slice_arm`): `None` for a constructor arm, `Some(None)` for an
/// exact length `[a, b]`, `Some(Some(""))` for an unnamed rest `[a, ..]` and `Some(Some(name))` for `[a, name @ ..]`.
pub(crate) fn slice_arm_shape(ctor: &str) -> Option<Option<&str>> {
    match ctor {
        "[]" => Some(None),
        _ => ctor
            .strip_prefix("[..")
            .and_then(|r| r.strip_suffix(']'))
            .map(Some),
    }
}

/// P9a-7: whether `a` is the else arm `expand_forms_block` added to an `if let`, `let else` or `while let` of extended
/// patterns: a `_` or `[..]` arm at the statement's position (a written arm starts after the keyword).
fn is_else_arm(m: &Match, a: &MatchArm) -> bool {
    m.form != MatchForm::Match
        && (a.ctor == "_" || a.ctor == "[..]")
        && a.binders.is_empty()
        && (a.line, a.col) == (m.line, m.col)
}

/// Whether control never leaves the end of the block (P8 `let ... else`).
fn diverges(stmts: &[Stmt]) -> bool {
    // R-6o-8 (SD-LANG-11): a reveal block's end marker runs no code, so a block ending in a jump diverges
    match stmts.iter().rev().find(|s| !is_reveal_end(s)) {
        Some(Stmt::Return(_) | Stmt::Break(_) | Stmt::Continue(_)) => true,
        Some(Stmt::If(i)) => diverges(&i.then) && diverges(&i.els),
        // an expanded `if let`/`let else` holds its else block in the complement arms and has an empty els
        Some(Stmt::Match(m)) => {
            m.arms.iter().all(|a| diverges(&a.body))
                && (m.form == MatchForm::Match
                    || diverges(&m.els)
                    || (m.els.is_empty() && m.arms.len() > 1))
        }
        _ => false,
    }
}

fn expand_forms_block(
    stmts: &mut [Stmt],
    variants: &HashMap<String, Vec<(String, usize)>>,
    n: &mut usize,
) -> Result<(), PruvError> {
    for st in stmts.iter_mut() {
        match st {
            Stmt::If(s) => {
                expand_forms_block(&mut s.then, variants, n)?;
                expand_forms_block(&mut s.els, variants, n)?;
            }
            Stmt::While(s) => expand_forms_block(&mut s.body, variants, n)?,
            Stmt::ForMap(s) => expand_forms_block(&mut s.body, variants, n)?,
            Stmt::Match(m) => {
                for a in m.arms.iter_mut() {
                    expand_forms_block(&mut a.body, variants, n)?;
                }
                expand_forms_block(&mut m.els, variants, n)?;
                if m.form == MatchForm::Match || m.arms.last().is_some_and(|a| is_else_arm(m, a)) {
                    continue;
                }
                if m.form == MatchForm::LetElse && !diverges(&m.els) {
                    let (l, c) = m.els.last().map(Stmt::position).unwrap_or((m.line, m.col));
                    return Err(terr(
                        l,
                        c,
                        "let_else_fallthrough",
                        "the else block of `let ... else` must not reach its end",
                        "end the else block with return, break or continue",
                    ));
                }
                let ext = m.arms.len() != 1
                    || Checker::has_ext_pattern(
                        m.arms
                            .iter()
                            .map(|a| (a.ctor.as_str(), a.binders.as_slice())),
                    )
                    || m.arms.iter().any(|a| {
                        slice_arm_shape(&a.ctor).is_some()
                            || matches!(a.ctor.as_str(), "()" | "@product")
                    });
                if m.arms.len() == 1
                    && m.arms[0].ctor == "()"
                    && m.arms[0]
                        .binders
                        .iter()
                        .all(|b| crate::ast::SubPat::is_plain(b))
                {
                    // a tuple of names matches every value: the else block never runs (as for a one-variant enum)
                    if !m.els.is_empty() {
                        let (l, c) = m.els[0].position();
                        return Err(terr(
                            l,
                            c,
                            "irrefutable_pattern",
                            "the pattern matches every value, so the else block never runs",
                            "bind the tuple with `let` or drop the else block",
                        ));
                    }
                    continue;
                }
                if ext {
                    // P9a-7 (R-6u-9): an or-pattern, a `_`/literal/nested pattern or a slice pattern takes the else block
                    // as one last `_` arm (`[..]` for slice patterns) at the statement's own position (`is_else_arm`);
                    // the checker lowers the match like any `match` of such patterns
                    let slice = m.arms.iter().any(|a| slice_arm_shape(&a.ctor).is_some());
                    let els = std::mem::take(&mut m.els);
                    m.arms.push(MatchArm {
                        line: m.line,
                        col: m.col,
                        enum_name: None,
                        ctor: if slice { "[..]".into() } else { "_".into() },
                        binders: Vec::new(),
                        body: els,
                        pats: Vec::new(),
                        pat_lets: 0,
                    });
                    continue;
                }
                let a0 = &m.arms[0];
                let others: Vec<(String, usize)> = match (&a0.enum_name, a0.ctor.as_str()) {
                    (None, "Some") => vec![("None".into(), 0)],
                    (None, "None") => vec![("Some".into(), 1)],
                    (None, "Ok") => vec![("Err".into(), 1)],
                    (None, "Err") => vec![("Ok".into(), 1)],
                    (Some(en), ctor) => match variants.get(en) {
                        Some(vs) if vs.iter().any(|(v, _)| v == ctor) => {
                            vs.iter().filter(|(v, _)| v != ctor).cloned().collect()
                        }
                        _ => continue, // match_arms reports the unknown enum or variant
                    },
                    _ => continue,
                };
                if others.is_empty() && !m.els.is_empty() {
                    let (l, c) = m.els[0].position();
                    if m.form == MatchForm::WhileLet {
                        return Err(terr(l, c, "irrefutable_pattern",
                            "the `while let` pattern matches every value, so the loop never ends by a failed match",
                            "use a `while` loop and bind the payload with `match` or a `let`"));
                    }
                    return Err(terr(
                        l,
                        c,
                        "irrefutable_pattern",
                        "the pattern matches every value, so the else block never runs",
                        "bind the payload with `match` or drop the else block",
                    ));
                }
                let els = std::mem::take(&mut m.els);
                let (line, col, enum_name) = (a0.line, a0.col, a0.enum_name.clone());
                for (ctor, k) in others {
                    *n += 1;
                    let binders = (0..k).map(|i| format!("pruv_else_{}_{}", n, i)).collect();
                    m.arms.push(MatchArm {
                        line,
                        col,
                        enum_name: enum_name.clone(),
                        ctor,
                        binders,
                        body: els.clone(),
                        pats: Vec::new(),
                        pat_lets: 0,
                    });
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// R-6o-8: the end marker of a `reveal .. in { }` block (proof-only, no code).
pub(crate) fn is_reveal_end(s: &Stmt) -> bool {
    matches!(s, Stmt::Assert(a) if a.reveal.is_none() && a.reveal_scope.is_some())
}

fn ends_in_return(stmts: &[Stmt]) -> bool {
    // R-6o-8: a `return` at the end of a reveal block ends the block's enclosing statements too
    match stmts.iter().rev().find(|s| !is_reveal_end(s)) {
        None => false,
        Some(Stmt::Return(_)) => true,
        Some(Stmt::If(i)) => ends_in_return(&i.then) && ends_in_return(&i.els),
        Some(Stmt::Match(m)) => m.arms.iter().all(|a| ends_in_return(&a.body)),
        Some(Stmt::While(w)) => w.bare && !leaves_loop(&w.body, w.label.as_deref(), 0),
        Some(_) => false,
    }
}

/// SD-LANG-4 (R-6r-4): stmts (the body of a loop labeled `label`, `depth` loops deep inside it) hold a `break` that
/// leaves that loop: an unlabeled `break` at depth 0 or `break 'label`.
pub(crate) fn leaves_loop(stmts: &[Stmt], label: Option<&str>, depth: usize) -> bool {
    stmts.iter().any(|s| match s {
        Stmt::Break(j) => match &j.label {
            None => depth == 0,
            Some(l) => Some(l.as_str()) == label,
        },
        Stmt::If(i) => leaves_loop(&i.then, label, depth) || leaves_loop(&i.els, label, depth),
        Stmt::Match(m) => {
            m.arms.iter().any(|a| leaves_loop(&a.body, label, depth))
                || leaves_loop(&m.els, label, depth)
        }
        Stmt::While(w) => leaves_loop(&w.body, label, depth + 1),
        Stmt::ForMap(f) => leaves_loop(&f.body, label, depth + 1),
        _ => false,
    })
}

/// LG13/LG14: the kid-index path (crate::refine::kids order) of the first `?` of e in evaluation order (operands left
/// to right, then the node itself) with the paths of the operands to bind to fresh temporaries first, or None when e has
/// no `?` that can be lowered. An operand evaluated before the `?` that is not pure (a call, a constructor, a move, an
/// index, arithmetic) is bound to a temporary when the whole operand holds no `inout` argument and no quantifier and
/// moves no binding mentioned elsewhere in e (LG14, G-LG13-1); its type is checked by Checker::try_temps. A `?` only
/// in the right operand of && / || gives the path of that operator node instead (LG15, G-LG13-2; lowered by
/// Checker::try_short) unless the statement passes `inout` or the node holds a quantifier or a subview or moves a name
/// mentioned outside it (or mentions one moved outside it). A `?` inside a quantifier, after an operand that cannot be
/// bound, or whose operand passes `inout` while the statement reads a binding outside that operand stays for
/// check_try_position. Python `find_try`.
fn find_try(e: &Expr) -> Option<(Vec<usize>, Vec<Vec<usize>>)> {
    fn is_try(e: &Expr) -> bool {
        matches!(e, Expr::Unary(u) if u.op == "?")
    }
    fn any(e: &Expr, f: &dyn Fn(&Expr) -> bool) -> bool {
        f(e) || crate::refine::kids(e).into_iter().any(|k| any(k, f))
    }
    fn reads(e: &Expr) -> usize {
        usize::from(matches!(e, Expr::Var(_) | Expr::Move(_)))
            + crate::refine::kids(e).into_iter().map(reads).sum::<usize>()
    }
    fn mentions(e: &Expr, name: &str) -> usize {
        let own = match e {
            Expr::Var(v) => v.name == name,
            Expr::Move(m) => m.name == name,
            _ => false,
        };
        usize::from(own)
            + crate::refine::kids(e)
                .into_iter()
                .map(|k| mentions(k, name))
                .sum::<usize>()
    }
    fn moves_of(e: &Expr, name: &str) -> usize {
        usize::from(matches!(e, Expr::Move(m) if m.name == name))
            + crate::refine::kids(e)
                .into_iter()
                .map(|k| moves_of(k, name))
                .sum::<usize>()
    }
    // A node that may run after a later `?` without changing what happens (Python `_try_pure`).
    fn pure(e: &Expr) -> bool {
        match e {
            Expr::Var(_) | Expr::IntLit(_) | Expr::BoolLit(_) | Expr::FieldAccess(_) => true,
            Expr::Unary(u) => u.op == "!",
            Expr::Binary(b) => matches!(
                b.op.as_str(),
                "==" | "!=" | "<" | "<=" | ">" | ">=" | "&&" | "||" | "==>"
            ),
            _ => false,
        }
    }
    fn note(e: &Expr, seen: &mut bool) {
        if !pure(e) {
            *seen = true;
        }
    }
    // Err(()) = no lowerable `?`; Ok(false) = none here, keep going; Ok(true) = found.
    fn visit(e: &Expr, root: &Expr, seen: &mut bool, path: &mut Vec<usize>) -> Result<bool, ()> {
        if let Expr::Quant(_) = e {
            if any(e, &is_try) {
                return Err(());
            }
            *seen = true; // G-LG13-7: a quantifier is not code that may move after a `?`
            return Ok(false);
        }
        if let Expr::Binary(b) = e {
            if matches!(b.op.as_str(), "&&" | "||" | "==>") {
                let before = *seen;
                path.push(0);
                if visit(&b.left, root, seen, path)? {
                    return Ok(true);
                }
                path.pop();
                if any(&b.right, &is_try) {
                    if b.op == "==>" {
                        // ==> is contract-only; lowering it would hide type/contract_only
                        return Err(());
                    }
                    // LG15 (G-LG13-2): the whole operator is lowered to a nested if (Checker::try_short), so it runs
                    // before the rest of the statement; it must not pass inout, hold a quantifier or a subview, or
                    // move a name the rest of the statement mentions (or mention one it moves)
                    if any(root, &|x| matches!(x, Expr::InoutArg(_)))
                        || any(e, &|x| {
                            matches!(x, Expr::Quant(_))
                                || matches!(x, Expr::Call(c) if c.name == "subview")
                        })
                    {
                        return Err(());
                    }
                    fn bad(m: &Expr, e: &Expr, root: &Expr) -> bool {
                        let hit = match m {
                            Expr::Move(x) => {
                                mentions(root, &x.name) > mentions(e, &x.name)
                                    || moves_of(root, &x.name) > moves_of(e, &x.name)
                            }
                            Expr::Var(x) => moves_of(root, &x.name) > moves_of(e, &x.name),
                            _ => false,
                        };
                        hit || crate::refine::kids(m).into_iter().any(|k| bad(k, e, root))
                    }
                    if bad(e, e, root) {
                        return Err(());
                    }
                    *seen = before;
                    return Ok(true);
                }
                fn all(e: &Expr, seen: &mut bool) {
                    note(e, seen);
                    for k in crate::refine::kids(e) {
                        all(k, seen);
                    }
                }
                all(&b.right, seen);
                note(e, seen);
                return Ok(false);
            }
        }
        if let Expr::Unary(u) = e {
            if u.op == "?" {
                let before = *seen;
                path.push(0);
                if visit(&u.operand, root, seen, path)? {
                    return Ok(true);
                }
                path.pop();
                if any(&u.operand, &|x| matches!(x, Expr::InoutArg(_)))
                    && reads(root) > reads(&u.operand)
                {
                    return Err(());
                }
                *seen = before;
                return Ok(true);
            }
        }
        for (i, k) in crate::refine::kids(e).into_iter().enumerate() {
            path.push(i);
            if visit(k, root, seen, path)? {
                return Ok(true);
            }
            path.pop();
        }
        note(e, seen);
        Ok(false)
    }
    // The operands evaluated before the `?` at path that are not wholly pure, in evaluation order.
    fn temps(root: &Expr, path: &[usize]) -> Result<Vec<Vec<usize>>, ()> {
        fn walk<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
            out.push(e);
            for k in crate::refine::kids(e) {
                walk(k, out);
            }
        }
        // LG18: some call of root holds both nodes a and b (by identity): their arguments share one borrow track
        fn shared_call(root: &Expr, a: &Expr, b: &Expr) -> bool {
            let mut all = Vec::new();
            walk(root, &mut all);
            all.into_iter().any(|x| {
                if !matches!(x, Expr::Call(_)) {
                    return false;
                }
                let mut inner = Vec::new();
                walk(x, &mut inner);
                inner.iter().any(|y| std::ptr::eq(*y, a))
                    && inner.iter().any(|y| std::ptr::eq(*y, b))
            })
        }
        let mut out = Vec::new();
        let mut all = Vec::new();
        walk(root, &mut all);
        let mut inout: Vec<String> = Vec::new();
        for x in &all {
            if let Expr::InoutArg(a) = x {
                match field_place(&a.expr).0 {
                    Expr::Var(v) => inout.push(v.name.clone()),
                    _ => return Err(()),
                }
            }
        }
        let touches = |e: &Expr| inout.iter().any(|n| mentions(e, n) > 0);
        // LG18 (G-LG14-2 a): with inout in the statement, neither the temporaries nor any `?` operand may hold an
        // inout argument or mention an inout root (that would be inout_context unlowered); Checker::try_temps rejects
        // a temporary or `?` operand with an effect call (effect_before)
        if !inout.is_empty()
            && all
                .iter()
                .any(|x| matches!(x, Expr::Unary(u) if u.op == "?" && touches(&u.operand)))
        {
            return Err(());
        }
        let mut node = root;
        for (depth, &i) in path.iter().enumerate() {
            let kids = crate::refine::kids(node);
            for (j, k) in kids.iter().enumerate().take(i) {
                fn all_pure(e: &Expr) -> bool {
                    pure(e) && crate::refine::kids(e).into_iter().all(all_pure)
                }
                if all_pure(k) || matches!(k, Expr::Move(m) if m.name.starts_with(TRY_TEMP)) {
                    continue; // LG18: `move __pruv_try_tN` is an already bound temporary passed to take
                }
                if any(k, &|x| {
                    matches!(x, Expr::Quant(_)) || matches!(x, Expr::Call(c) if c.name == "subview")
                }) {
                    return Err(());
                }
                if !inout.is_empty() && (any(k, &|x| matches!(x, Expr::InoutArg(_))) || touches(k))
                {
                    return Err(());
                }
                fn names<'a>(e: &'a Expr, out: &mut Vec<(&'a str, bool)>) {
                    match e {
                        Expr::Move(m) => out.push((&m.name, true)),
                        Expr::Var(v) => out.push((&v.name, false)),
                        _ => {}
                    }
                    for k in crate::refine::kids(e) {
                        names(k, out);
                    }
                }
                let mut named = Vec::new();
                names(k, &mut named);
                for &(m, moved) in &named {
                    if moved
                        && (mentions(root, m) > mentions(k, m)
                            || moves_of(root, m) > moves_of(k, m))
                    {
                        return Err(()); // a moved name used again
                    }
                    // LG18 (G-LG14-2 b): a borrow bound early keeps its order before the later move; only a move in
                    // the same call (one borrow track, foreign_borrow unlowered) must stay rejected
                    if !moved
                        && moves_of(root, m) > moves_of(k, m)
                        && all.iter().any(|x| {
                            matches!(x, Expr::Move(y) if y.name == m) && shared_call(root, k, x)
                        })
                    {
                        return Err(());
                    }
                }
                let mut p = path[..depth].to_vec();
                p.push(j);
                out.push(p);
            }
            node = kids[i];
        }
        Ok(out)
    }
    let mut path = Vec::new();
    let mut seen = false;
    match visit(e, e, &mut seen, &mut path) {
        Ok(true) => {
            // seen now holds whether a node evaluated before the `?` is not pure (restored in the `?` branch)
            if seen {
                return Some((path.clone(), temps(e, &path).ok()?));
            }
            // LG21 (G-LG18-1): with nothing evaluated before the `?` nothing is bound, but a `?` operand still may not
            // mention the root of an inout argument outside it (inout_context unlowered); an inout argument inside the
            // operand itself (`set(inout x)?`) stays as before. Python `find_try`.
            fn walk<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
                out.push(e);
                for k in crate::refine::kids(e) {
                    walk(k, out);
                }
            }
            let mut all = Vec::new();
            walk(e, &mut all);
            for t in &all {
                let Expr::Unary(u) = t else { continue };
                if u.op != "?" {
                    continue;
                }
                let mut inner = Vec::new();
                walk(&u.operand, &mut inner);
                let mut outs: Vec<&str> = Vec::new();
                for x in &all {
                    if let Expr::InoutArg(a) = x {
                        if inner.iter().any(|y| std::ptr::eq(*y, *x)) {
                            continue;
                        }
                        match field_place(&a.expr).0 {
                            Expr::Var(v) => outs.push(v.name.as_str()),
                            _ => return None,
                        }
                    }
                }
                if outs.iter().any(|n| mentions(&u.operand, n) > 0) {
                    return None;
                }
            }
            Some((path, Vec::new()))
        }
        _ => None,
    }
}

const TRY_TEMP: &str = "__pruv_try_t";

fn has_try(e: &Expr) -> bool {
    matches!(e, Expr::Unary(u) if u.op == "?") || crate::refine::kids(e).into_iter().any(has_try)
}

/// LG13: kid i of e, in crate::refine::kids order (no quantifier: find_try never enters one).
fn kid_mut(e: &mut Expr, i: usize) -> &mut Expr {
    match e {
        Expr::InoutArg(x) => &mut x.expr,
        Expr::Unary(x) => &mut x.operand,
        Expr::Binary(x) => {
            if i == 0 {
                &mut x.left
            } else {
                &mut x.right
            }
        }
        Expr::Index(x) => {
            if i == 0 {
                &mut x.array
            } else {
                &mut x.index
            }
        }
        Expr::Ctor(x) => x.arg.as_mut().unwrap(),
        Expr::Call(x) => &mut x.args[i],
        Expr::StructLit(x) => &mut x.fields[i].value,
        Expr::EnumCtor(x) => &mut x.args[i],
        Expr::FieldAccess(x) => &mut x.base,
        Expr::IsVariant(x) => &mut x.value,
        Expr::VariantField(x) => &mut x.value,
        _ => unreachable!(),
    }
}

fn set_ty(e: &mut Expr, t: &GType) {
    let v = Some(t.to_key());
    match e {
        Expr::Spent(x) => x.ty = v,
        Expr::IntLit(x) => x.ty = v,
        Expr::BoolLit(x) => x.ty = v,
        Expr::StrLit(x) => x.ty = v,
        Expr::Var(x) => x.ty = v,
        Expr::Unary(x) => x.ty = v,
        Expr::Binary(x) => x.ty = v,
        Expr::Call(x) => x.ty = v,
        Expr::Index(x) => x.ty = v,
        Expr::Ctor(x) => x.ty = v,
        Expr::Quant(x) => x.ty = v,
        Expr::StructLit(x) => x.ty = v,
        Expr::EnumCtor(x) => x.ty = v,
        Expr::FieldAccess(x) => x.ty = v,
        Expr::IsVariant(x) => x.ty = v,
        Expr::VariantField(x) => x.ty = v,
        Expr::Move(x) => x.ty = v,
        Expr::InoutArg(x) => x.ty = v,
    }
}

/// G5: does the full syntax of e (every operand, reachable or not) mention the binding `name`?
fn collection_catalog(name: &str) -> bool {
    matches!(
        name,
        "map_with_capacity"
            | "set_with_capacity"
            | "set_new"
            | "set_contains"
            | "map_contains"
            | "vec_new"
            | "vec_with_capacity"
            | "vec_push"
            | "vec_get"
            | "map_new"
            | "map_insert"
            | "map_get"
            | "map_get_mut"
            | "set_insert"
            | "set_remove"
            | "map_remove"
            | "map_take"
            | "vec_pop_front"
            | "vec_from_deque"
            | "vec_at_mut"
            | "vec_clear"
            | "vec_reverse"
            | "vec_truncate"
            | "vec_sort_by"
            | "vec_sort_by_key"
            | "vec_sort_unstable_by"
            | "vec_sort_unstable_by_key"
            | "vec_drain"
            | "vec_remove"
            | "vec_insert"
            | "vec_pop_owned"
            | "vec_reserve"
            | "vec_extend_from_slice"
    )
}

pub(crate) fn place_root(e: &Expr) -> Option<&str> {
    match e {
        Expr::Var(v) => Some(&v.name),
        Expr::FieldAccess(f) => place_root(&f.base),
        _ => None,
    }
}

/// GAPFIX-14a S1 (R-6d-3d): a String place, read in place as a `str` view: a local or parameter, a field path of
/// one, or a field path of `vec_get::<S>(v, i)` with `v` a place. A moved value or a call result is not a place.
pub(crate) fn string_place(e: &Expr) -> bool {
    match e {
        Expr::Var(_) => true,
        Expr::FieldAccess(_) => place_root(e).is_some() || vec_elem_field(e),
        _ => false,
    }
}

/// SD-LANG 1: `vec_get::<S>(v, i).f...`, a field path of a borrowed Vec element
pub(crate) fn vec_elem_field(e: &Expr) -> bool {
    match e {
        Expr::FieldAccess(f) => match &*f.base {
            Expr::Call(c) => {
                c.name == "vec_get" && c.args.first().is_some_and(|v| place_root(v).is_some())
            }
            b => vec_elem_field(b),
        },
        _ => false,
    }
}

pub(crate) fn field_place(mut e: &Expr) -> (&Expr, Vec<String>) {
    let mut path = Vec::new();
    while let Expr::FieldAccess(f) = e {
        path.push(f.field.clone());
        e = &f.base;
    }
    path.reverse();
    (e, path)
}

/// Exact place identity, independent of source positions and type annotations.
pub(crate) fn same_place(a: &Expr, b: &Expr) -> bool {
    let (ar, ap) = field_place(a);
    let (br, bp) = field_place(b);
    matches!((ar, br), (Expr::Var(a), Expr::Var(b)) if a.name == b.name) && ap == bp
}

pub fn mutable_variant_vector(m: &Match, arm: &MatchArm, key: &str) -> bool {
    m.borrow && arm.enum_name.is_some() && crate::gtype::key_is_scalar_vec(key)
}

pub fn walk_assignments(stmts: &[Stmt], visit: &mut impl FnMut(&str, &[String])) {
    for stmt in stmts {
        match stmt {
            Stmt::Assign(a) => visit(&a.name, &[]),
            Stmt::FieldAssign(a) => visit(&a.name, &a.fields),
            Stmt::If(s) => {
                walk_assignments(&s.then, visit);
                walk_assignments(&s.els, visit);
            }
            Stmt::While(s) => walk_assignments(&s.body, visit),
            Stmt::ForMap(s) => walk_assignments(&s.body, visit),
            Stmt::Match(s) => {
                if s.mutable_option || s.borrow && s.arms.iter().any(|a| a.enum_name.is_some()) {
                    if let Expr::Var(v) = &s.scrutinee {
                        visit(&v.name, &[]);
                    }
                }
                for arm in &s.arms {
                    walk_assignments(&arm.body, visit);
                }
            }
            _ => {}
        }
    }
}

pub fn vec_resize_builtin(name: &str) -> bool {
    matches!(
        name,
        "vec_push"
            | "vec_pop"
            | "vec_pop_front"
            | "vec_clear"
            | "vec_reverse"
            | "vec_truncate"
            | "vec_sort_by"
            | "vec_sort_by_key"
            | "vec_sort_unstable_by"
            | "vec_sort_unstable_by_key"
            | "vec_drain"
            | "vec_remove"
            | "vec_insert"
            | "vec_pop_owned"
            | "vec_extend_from_slice"
    )
}

pub fn array_grow_builtin(name: &str) -> bool {
    matches!(
        name,
        "arr_reserve" | "arr_push" | "arr_append" | "arr_truncate"
    )
}

/// LB6 SX (R-6g5-5): the most values one arr_push appends.
pub const ARR_PUSH_MAX: usize = 16;

/// Array and vector inout parameters whose storage may change, including through forwarding.
pub fn resize_params(prog: &Program) -> HashSet<(String, usize)> {
    resizing_params(prog, false)
}

/// Capacity-only changes do not affect length framing.
pub fn length_changing_params(prog: &Program) -> HashSet<(String, usize)> {
    let mut out = resizing_params(prog, true);
    // GAPFIX-25: an inout String may change length through any builder op or whole assignment; the caller learns its
    // length only from the callee's `ensures`, also across loops
    for f in &prog.functions {
        out.extend(
            f.params
                .iter()
                .enumerate()
                .filter(|(_, p)| p.mode_pos.is_some() && p.ty == "string")
                .map(|(i, _)| (f.name.clone(), i)),
        );
    }
    out
}

// Resizing through a whole-place binding changes the storage of its root.
fn walk_resize_uses<'a>(
    body: &'a [Stmt],
    aliases: &HashMap<&'a str, Option<&'a str>>,
    visit: &mut impl FnMut(&str, Option<&str>, Option<(&Call, usize)>),
) {
    fn root(e: &Expr) -> Option<&str> {
        match e {
            Expr::Var(v) => Some(&v.name),
            Expr::Call(c) if PlaceIf::matches(c) => {
                let left = root(&c.args[1])?;
                (root(&c.args[2]) == Some(left)).then_some(left)
            }
            _ => None,
        }
    }
    let mut aliases = aliases.clone();
    for st in body {
        let canonical = |name: &'a str| aliases.get(name).copied().unwrap_or(Some(name));
        if let Stmt::Assign(a) = st {
            visit(&a.name, canonical(&a.name), None);
        }
        let mut expressions = Vec::new();
        let mut blocks = Vec::new();
        crate::borrowed::walk_statement(
            st,
            &mut |e| expressions.push(e),
            &mut |_, _, _, _| {},
            &mut |block| blocks.push(block),
        );
        for e in expressions {
            crate::foreign_shim::walk_expr(e, &mut |node| {
                let crate::foreign_shim::Node::Expr(Expr::Call(call)) = node else {
                    return;
                };
                for (i, arg) in call.args.iter().enumerate() {
                    let Expr::InoutArg(arg) = arg else {
                        continue;
                    };
                    let Expr::Var(v) = &*arg.expr else {
                        continue;
                    };
                    visit(
                        &v.name,
                        aliases
                            .get(v.name.as_str())
                            .copied()
                            .unwrap_or(Some(&v.name)),
                        Some((call, i)),
                    );
                }
            });
        }
        for block in blocks {
            walk_resize_uses(block, &aliases, visit);
        }
        if let Stmt::Let(l) = st {
            if let Expr::InoutArg(arg) = &l.value {
                aliases.insert(&l.name, root(&arg.expr).and_then(canonical));
            }
        }
    }
}

fn resizing_params(prog: &Program, length_only: bool) -> HashSet<(String, usize)> {
    let mut resizes = HashSet::new();
    let mut forwarded = HashMap::<_, Vec<_>>::new();
    for f in &prog.functions {
        let params: HashMap<_, _> = f
            .params
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.mode_pos.is_some()
                    && (GType::from_key(&p.ty).is_array() || GType::from_key(&p.ty).is_vector())
            })
            .map(|(i, p)| (p.name.as_str(), i))
            .collect();
        if params.is_empty() {
            continue;
        }
        // Bodyless calls, including trusted Rust calls, may resize their mutable vectors.
        if f.foreign.is_some() {
            // A trusted byte output is always an &mut [u8], never an &mut Vec<u8>.
            resizes.extend(
                params
                    .values()
                    .filter(|&&i| !(f.trusted() && f.params[i].ty == "array_u8"))
                    .map(|i| (f.name.clone(), *i)),
            );
        }
        walk_resize_uses(&f.body, &HashMap::new(), &mut |_, root, call| {
            let Some(index) = root.and_then(|name| params.get(name)) else {
                return;
            };
            let source = (f.name.clone(), *index);
            match call {
                None => {
                    resizes.insert(source);
                }
                Some((call, i)) => {
                    let vector_mutation = vec_resize_builtin(&call.name)
                        && !(length_only
                            && (call.name == "vec_reverse"
                                || crate::foreign::is_vec_sort(&call.name)))
                        && !(crate::foreign::shadowable_catalog(&call.name)
                            && prog.functions.iter().any(|f| f.name == call.name));
                    if vector_mutation
                        || (array_grow_builtin(&call.name)
                            && (call.name != "arr_reserve" || !length_only))
                        || mem_builtin(prog, &call.name)
                    {
                        resizes.insert(source);
                    } else {
                        forwarded
                            .entry((call.name.clone(), i))
                            .or_default()
                            .push(source);
                    }
                }
            }
        });
    }
    let mut pending: Vec<_> = resizes.iter().cloned().collect();
    while let Some(target) = pending.pop() {
        for source in forwarded.get(&target).into_iter().flatten() {
            if resizes.insert(source.clone()) {
                pending.push(source.clone());
            }
        }
    }
    resizes
}

/// R-6g9-12: `swap` / `replace` with no user function of that name replace a whole place (`std::mem`), so an
/// array place behind them is a resizable `&mut Vec<T>`.
pub(crate) fn mem_builtin(prog: &Program, name: &str) -> bool {
    matches!(name, "swap" | "replace") && !prog.functions.iter().any(|f| f.name == name)
}

/// Bare array arguments to resizing functions need owned, addressable storage.
/// A `swap` / `replace` place (`mem`) is a resizing use as well.
pub(crate) fn resize_slot_names(
    f: &Function,
    resizes: &HashSet<(String, usize)>,
) -> HashSet<String> {
    resize_slot_names_mem(f, resizes, &|_| false)
}

/// `mem(name)`: `name` is the `swap` / `replace` builtin (no user function of that name).
pub(crate) fn resize_slot_names_mem(
    f: &Function,
    resizes: &HashSet<(String, usize)>,
    mem: &dyn Fn(&str) -> bool,
) -> HashSet<String> {
    let mut resize_slots = HashSet::new();
    walk_resize_uses(&f.body, &HashMap::new(), &mut |name, root, call| {
        let Some((call, i)) = call else {
            return;
        };
        let Expr::InoutArg(arg) = &call.args[i] else {
            unreachable!()
        };
        if arg
            .ty
            .as_deref()
            .is_some_and(crate::typeinfo::is_array_name)
            && (array_grow_builtin(&call.name)
                || resizes.contains(&(call.name.clone(), i))
                || matches!(call.name.as_str(), "swap" | "replace") && mem(&call.name))
        {
            resize_slots.insert(name.to_owned());
            resize_slots.extend(root.map(str::to_owned));
        }
    });
    resize_slots
}

pub(crate) fn mentions(e: &Expr, name: &str) -> bool {
    match e {
        Expr::Var(x) if x.name == name => return true,
        Expr::Move(x) if x.name == name => return true,
        _ => {}
    }
    crate::refine::kids(e)
        .into_iter()
        .any(|k| mentions(k, name))
}

pub(crate) fn paths_overlap(a: &[String], b: &[String]) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

/// Collect each mentioned place once, using the full field path for a field read.
fn place_mentions<'a>(e: &'a Expr, out: &mut Vec<(&'a str, Vec<String>)>) {
    if let Expr::Move(m) = e {
        out.push((&m.name, m.fields.clone()));
        return;
    }
    let (root, path) = field_place(e);
    if let Expr::Var(v) = root {
        out.push((&v.name, path));
        return;
    }
    for child in crate::refine::kids(e) {
        place_mentions(child, out);
    }
}

fn first_field_move(e: &Expr) -> Option<&Move> {
    if let Expr::Move(m) = e {
        if !m.fields.is_empty() {
            return Some(m);
        }
    }
    crate::refine::kids(e)
        .into_iter()
        .find_map(first_field_move)
}

fn field_move_error(m: &Move) -> PruvError {
    terr(
        m.line,
        m.col,
        "foreign_move",
        "a field moved out must be reassigned by the next statement",
        "restore the field immediately, or pass the move to a take call assigned back to the same field",
    )
}

/// G5: the identity of a call node, for "the call allowed at the statement boundary" (Python `e is s.boundary`).
fn boundary_of(e: &Expr) -> Option<usize> {
    match e {
        Expr::Call(c) => Some(c as *const Call as usize),
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum InoutContext<'a> {
    Value,
    Assign(&'a str),
    WhileCondition,
    PlaceAssignment(&'a str, &'a [String]),
}

/// P9a-7 (R-6u-11): as in Rust a match guard cannot change a place, so the arms below a failed guard test the
/// value that was matched; an `inout` argument in a guard is `type/inout_context`.
fn guards_without_inout(guards: &[Option<Expr>]) -> Res<()> {
    for g in guards.iter().flatten() {
        let mut calls = Vec::new();
        inout_statement_calls(g, false, &mut calls);
        if let Some((c, _)) = calls
            .iter()
            .find(|(c, _)| c.args.iter().any(|a| matches!(a, Expr::InoutArg(_))))
        {
            return Err(terr(
                c.line,
                c.col,
                "inout_context",
                "a match guard cannot pass an argument inout",
                "make the inout call before the match",
            ));
        }
    }
    Ok(())
}

/// Visit calls in evaluation order (arguments first).
fn inout_statement_calls<'a>(e: &'a Expr, conditional: bool, calls: &mut Vec<(&'a Call, bool)>) {
    if let Expr::Binary(b) = e {
        if b.op == "&&" || b.op == "||" {
            inout_statement_calls(&b.left, conditional, calls);
            inout_statement_calls(&b.right, true, calls);
            return;
        }
    }
    if let Expr::Call(c) = e {
        if crate::ast::ValueIf::matches(c) {
            // P9a-3: only one arm runs
            inout_statement_calls(&c.args[0], conditional, calls);
            inout_statement_calls(&c.args[1], true, calls);
            inout_statement_calls(&c.args[2], true, calls);
            return;
        }
        if crate::ast::ValueMatch::matches(c) {
            // Source arms are conditional; an internal product binding always runs its body.
            let arm_conditional = conditional || ValueMatch::product_binding(c).is_none();
            inout_statement_calls(&c.args[0], conditional, calls);
            for arm in &c.args[1..] {
                inout_statement_calls(arm, arm_conditional, calls);
            }
            return;
        }
    }
    for child in crate::refine::kids(e) {
        inout_statement_calls(child, conditional, calls);
    }
    if let Expr::Call(c) = e {
        calls.push((c, conditional));
    }
}

/// The instantiation recorded on a node: declaration identity, type arguments, and the substitution ordered by index.
fn inst_of(decl: String, targs: &[GType], m: &Mapping) -> Inst {
    let mut subst: Vec<(String, usize, GType)> = m
        .iter()
        .map(|((o, i), t)| (o.clone(), *i, t.clone()))
        .collect();
    subst.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    Inst {
        decl,
        args: targs.to_vec(),
        subst,
        src_args: None,
    }
}

/// P19 (R-6z2-1..3): the operand of sorted, arr_sort or arr_binary_search is not an integer array.
fn sort_elem_err(line: i64, col: i64, builtin: &str, t: &GType) -> PruvError {
    terr(
        line,
        col,
        "sort_elem",
        format!("{builtin} takes [i64], [u8] or [u16], found {}", tn(t)),
        "search and sort need integer array elements (f64 has no total order)",
    )
}

fn is_concrete_int_buffer(ty: &GType) -> bool {
    ty.args.is_empty()
        && crate::typeinfo::array_elem_name(&ty.name)
            .and_then(intwidth::of)
            .is_some()
}

/// Type of an element read from / stored into the array type `at`: T for [T]; bool for [bool]; else i64.
/// P4: the lowered `for` loop inside a parser `if true { ... }` wrapper (parser `for_loop`).
pub(crate) fn for_loop_of(s: &If) -> Option<&While> {
    match (s.then.last(), &s.cond, s.els.is_empty()) {
        (Some(Stmt::While(w)), Expr::BoolLit(b), true) if b.value && w.for_head.is_some() => {
            Some(w)
        }
        _ => None,
    }
}

/// P4: the iterated place of a lowered slice `for`: its first body statement reads `v[K]` or `vec_get(v, K)`.
pub(crate) fn for_element_read(body: &[Stmt]) -> (&Expr, &Expr) {
    for_element_read_at(body, 0)
}

/// P15: the place read by the `k`-th leading element let of a lowered slice `for` (`k = 1` is the `zip` partner).
pub(crate) fn for_element_read_at(body: &[Stmt], k: usize) -> (&Expr, &Expr) {
    match body.get(k) {
        Some(Stmt::Let(l)) => match &l.value {
            Expr::Index(i) => (&i.array, &i.index),
            Expr::Call(c)
                if c.args.len() == 2
                    || c.name == "pruv_str_utf16"
                    || c.name.starts_with("pruv_split_hi") =>
            {
                (&c.args[0], &c.args[1])
            }
            _ => unreachable!("lowered for element read"),
        },
        _ => unreachable!("lowered for element binder"),
    }
}

fn for_collection(body: &[Stmt], k: usize) -> (String, Vec<String>) {
    let (place, _) = for_element_read_at(body, k);
    let (root, path) = field_place(place);
    let Expr::Var(v) = root else {
        unreachable!("parser checks the for place")
    };
    (v.name.clone(), path)
}

/// An untyped integer literal (optionally negated). Char, byte and constant uses carry their own type (P7).
fn is_int_literal(e: &Expr) -> bool {
    match e {
        Expr::IntLit(_) => bare_lit(e),
        Expr::Unary(u) => u.op == "-" && bare_lit(&u.operand),
        _ => false,
    }
}

/// P18a-2 (RUST_PARITY §16.1): f64 has no `Eq`/`Hash`, so it is never a map key or a set element.
pub(crate) fn f64_key(line: i64, col: i64) -> PruvError {
    terr(
        line,
        col,
        "f64_key",
        "f64 is not a map key or a set element (no Eq or Hash: NaN != NaN)",
        "key the map by an integer, for example i64(f) after a cast_range check",
    )
}

fn fixed_str_position(line: i64, col: i64) -> PruvError {
    terr(
        line,
        col,
        "fixed_array_position",
        "a fixed str array is a by-value parameter or immutable local",
        "",
    )
}

/// Gather length restrictions from checked types and propagate them through symbolic forwarding.
fn check_const_lengths(prog: &mut Program) -> Res<()> {
    use crate::foreign_shim::{walk_expr, walk_stmts, Node};
    let mut limits = HashMap::new();
    let mut calls = Vec::new();
    fn record(ty: &GType, limits: &mut HashMap<(String, usize), u64>) {
        if let Some((elem, len)) = ty.fixed_shape() {
            if let Some(id) = crate::gtype::param_id(&len) {
                let cap = crate::gtype::FIXED_MAX_BYTES / GType::fixed_elem_bytes(elem);
                limits
                    .entry(id)
                    .and_modify(|limit| *limit = (*limit).min(cap))
                    .or_insert(cap);
            }
        } else {
            for arg in &ty.args {
                record(arg, limits);
            }
        }
    }
    if !prog
        .functions
        .iter()
        .any(|f| f.tparams.iter().any(|p| p.const_limit.is_some()))
    {
        return Ok(());
    }
    for f in &prog.functions {
        for key in f
            .params
            .iter()
            .map(|p| &p.ty)
            .chain(std::iter::once(&f.ret))
        {
            record(&GType::from_key(key), &mut limits);
        }
        let mut visit = |node: Node<'_>| {
            let key = match node {
                Node::Let(l) => Some(&l.ty),
                Node::Expr(e) => {
                    if let Expr::Call(call) = e {
                        if let Some(inst) = &call.inst {
                            for (owner, index, arg) in &inst.subst {
                                if arg.is_const_arg() {
                                    calls.push((
                                        call.line,
                                        call.col,
                                        (owner.clone(), *index),
                                        arg.clone(),
                                    ));
                                }
                            }
                        }
                    }
                    expr_ty(e).as_ref()
                }
                _ => None,
            };
            if let Some(key) = key {
                record(&GType::from_key(key), &mut limits);
            }
        };
        for e in f
            .requires
            .iter()
            .chain(&f.ensures)
            .chain(&f.cost)
            .chain(&f.decreases)
        {
            walk_expr(e, &mut visit);
        }
        walk_stmts(&f.body, &mut visit);
    }
    loop {
        let mut changed = false;
        for (_, _, callee, actual) in &calls {
            if let (Some(&cap), Some(caller)) = (limits.get(callee), crate::gtype::param_id(actual))
            {
                let limit = limits.entry(caller).or_insert(i64::MAX as u64);
                if cap < *limit {
                    *limit = cap;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    for (line, col, callee, actual) in calls {
        if let (Some(&cap), Some(n)) = (limits.get(&callee), actual.const_value()) {
            if n > cap {
                return Err(terr(
                    line,
                    col,
                    "fixed_array_length",
                    format!("const length {} exceeds the array size limit of {}", n, cap),
                    "",
                ));
            }
        }
    }
    for f in &mut prog.functions {
        let owner = fn_owner(&f.name);
        for (index, p) in f.tparams.iter_mut().enumerate() {
            if let Some(cap) = p.const_limit.as_mut() {
                if let Some(limit) = limits.get(&(owner.clone(), index)) {
                    *cap = *limit;
                }
            }
        }
    }
    Ok(())
}

fn array_lit_length(call: &Call) -> GType {
    if call.name == crate::ast::SYMBOLIC_REPEAT {
        return call.targs.as_ref().unwrap()[0].clone();
    }
    GType::const_arg(crate::ast::array_repeat_len(&call.name).unwrap_or(call.args.len() as u64))
}

// Ordinary [u8] reads retain their i64 type outside byte comparisons.
fn specialize_byte_comparison(x: &mut Binary) {
    fn byte_read(e: &Expr) -> bool {
        matches!(e, Expr::Index(i) if expr_ty(&i.array).as_deref() == Some("array_u8"))
    }
    fn byte_literal(e: &Expr) -> bool {
        matches!(e, Expr::IntLit(l) if bare_lit(e) && l.value.parse::<u8>().is_ok())
    }
    if (byte_read(&x.left) && (byte_read(&x.right) || byte_literal(&x.right)))
        || (byte_literal(&x.left) && byte_read(&x.right))
    {
        let ty = GType::from_key("u8");
        set_ty(&mut x.left, &ty);
        set_ty(&mut x.right, &ty);
    }
}

fn elem_type(at: &GType) -> GType {
    if let Some((e, _)) = at.fixed_shape() {
        return e.clone(); // P7-1: [T; N] reads exactly T
    }
    if at.name == "array" && !at.args.is_empty() {
        return at.args[0].clone();
    }
    if *at == GType::array_bool() {
        boolt()
    } else {
        i64t()
    }
}

impl Checker {
    fn vec_store_type(s: &IndexAssign, ty: &GType) -> Res<Option<GType>> {
        if ty.name != "vec" || ty.owner.is_some() {
            return Ok(None);
        }
        let [elem] = ty.args.as_slice() else {
            return Ok(None);
        };
        if elem.view_base().is_some() {
            return Err(terr(
                s.line,
                s.col,
                "inout_argument",
                "vector element assignment requires owned elements",
                "",
            ));
        }
        for operand in [&s.index, &s.value] {
            if mentions(operand, &s.name) {
                return Err(terr(
                    operand.line(),
                    operand.col(),
                    "inout_alias",
                    format!(
                        "an operand of a vector element assignment may not mention {}",
                        s.name
                    ),
                    "compute the operand in a local first",
                ));
            }
        }
        Ok(Some(elem.clone()))
    }

    /// R-6t-4c: a `[u8]` / `[u16]` element read is i64-typed; stored into a u8 / u16 place it is
    /// rewritten to the cast `u8(a[i])` / `u16(a[i])`, whose range the element facts prove.
    fn narrow_elem_read(value: &mut Expr, want: &GType, scope: &Scope) {
        let arr = match want.to_key().as_str() {
            "u8" => "array_u8",
            "u16" => "array_u16",
            _ => return,
        };
        let Expr::Index(ix) = &*value else { return };
        let Expr::Var(base) = &*ix.array else { return };
        let Some(v) = scope.get(&base.name) else {
            return;
        };
        if v.ty.name != arr || !v.ty.args.is_empty() {
            return;
        }
        let (line, col) = (ix.line, ix.col);
        let inner = value.clone();
        *value = Expr::Call(Call {
            line,
            col,
            name: want.to_key(),
            args: vec![inner],
            ty: None,
            targs: None,
            inst: None,
            old: None,
            opaque_c: false,
            ens_c: false,
        });
    }
}

impl Checker {
    /// src_names: explicit mode only, the name of each function as written (Python `Function.src_name`); empty otherwise.
    fn new(prog: &Program, externs: &[String], src_names: &[String]) -> Res<Checker> {
        let mut funcs: HashMap<String, Rc<FuncInfo>> = HashMap::new();
        let mut takes: Takes = HashMap::new();
        let uses_inout = program_uses_inout(prog); // G5 A0: enables the contextual builtin `old`
        for (fi, f) in prog.functions.iter().enumerate() {
            let name = f.name.clone();
            if funcs.contains_key(&name) {
                return Err(terr(
                    f.line,
                    f.col,
                    "dup_fn",
                    format!("function {} defined twice", name),
                    "",
                ));
            }
            let written = src_names.get(fi).map_or(name.as_str(), String::as_str);
            if matches!(name.as_str(), "len" | "alloc" | "copy" | "print" | "is_char_boundary" | "substr" | "utf8_valid" | "utf8_valid_span" | "sha256" | "str_from_utf8_view" | "str_from_utf8" | "truncate" | "eq_range" | "find_byte" | "floor_char_boundary" | "resize" | "copy_range" | "copy_within" | "arr_reserve" | "arr_push" | "arr_append" | "arr_truncate" | "arr_sort" | "arr_binary_search" | "subview" | "str_into_bytes" | "str_bytes" | "div_euclid" | "rem_euclid" | "trailing_zeros")
                || intwidth::of(written).is_some()
                || is_bit_builtin(&name)
                || is_word_builtin(&name)
                // P18a (R-6z1): the f64 builtins are picked by name in the proof and both printers
                || matches!(written, "f64" | "f64_is_nan" | "f64_is_finite" | "f64_is_infinite" | "f64_ln" | "f64_sqrt" | "f64_abs" | "f64_fract" | "f64_floor" | "f64_ceil" | "f64_round" | "f64_pow" | "f64_min" | "f64_max" | "f64_clamp" | "f64_from_bits" | "f64_to_bits" | "f64_sat")
                || written == "str_cmp"
                || contract_only(&name).is_some()
                || (is_catalog(&name) && !is_async_op(&name) && !crate::foreign::shadowable_catalog(&name))
            {
                return Err(terr(
                    f.line,
                    f.col,
                    "reserved",
                    format!("{written} is a builtin name"),
                    "rename the function",
                ));
            }
            if uses_inout && written == "old" {
                return Err(terr(
                    f.line,
                    f.col,
                    "reserved",
                    "old is a builtin name in a program that uses inout",
                    "rename the function",
                ));
            }
            takes.insert(name.clone(), f.params.iter().map(|p| p.take).collect());
            funcs.insert(
                name.clone(),
                Rc::new(FuncInfo {
                    has_cost: f.cost.is_some(),
                    src_name: written.to_string(),
                    line: f.line,
                    col: f.col,
                    params: f.params.iter().map(|p| GType::from_key(&p.ty)).collect(),
                    pnames: f.params.iter().map(|p| p.name.clone()).collect(),
                    inout: f.params.iter().map(|p| p.mode_pos.is_some()).collect(),
                    ret: GType::from_key(&f.ret),
                    effects: f.effects.clone(),
                    tparams: f.tparams.clone(),
                    foreign: f.foreign.is_some(),
                    opaque: f.opaque,
                    pred: f.pred,
                    lemma: f.lemma,
                    holds_args: f.borrow_from.is_some()
                        || f.borrowed_result
                        || f.params.iter().any(|p| p.view_source.is_some()),
                    view_output: f.params.iter().position(|p| p.view_source.is_some()),
                }),
            );
        }
        Ok(Checker {
            funcs,
            decls: HashMap::new(),
            handles: prog
                .types
                .iter()
                .filter_map(|d| match d {
                    TypeDecl::Struct(s) if s.is_handle() => Some(s.name.clone()),
                    _ => None,
                })
                .collect(),
            tt: TypeTable::default(),
            cur_name: String::new(),
            cur_ret: unitt(),
            entry_owned_sum: false,
            borrowed_result: false,
            has_host_views: prog.functions.iter().any(crate::foreign::host_view),
            deferred_view_alias: None,
            place_functions: HashMap::new(),
            try_count: 0,
            used_effects: BTreeSet::new(),
            clone_name: None,
            alloc_want: None,
            ctx_names: HashSet::new(),
            ctx_generic: false,
            elem_params: Vec::new(),
            traits: prog.traits.clone(),
            trait_params: Vec::new(),
            arg_decls: HashMap::new(),
            externs: externs.to_vec(),
            callback_functions: prog
                .closures
                .parameters
                .keys()
                .map(|(name, _)| name.clone())
                .collect(),
            closure_targets: prog
                .closures
                .values
                .iter()
                .map(|(v, a)| (v.clone(), a.target.clone()))
                .collect(),
            sort_callbacks_with_contract: prog
                .functions
                .iter()
                .filter(|f| {
                    f.requires
                        .iter()
                        .any(|e| !matches!(e, Expr::BoolLit(b) if b.value))
                        || f.params.iter().any(|p| p.refine.is_some())
                })
                .map(|f| f.name.clone())
                .collect(),
            // The sort passes owned element slots. A slice of views cannot
            // stand in for a Vec<String> despite its identical logical type.
            excluded_sort_callbacks: prog
                .functions
                .iter()
                .enumerate()
                .filter(|(i, f)| {
                    f.params.iter().any(crate::borrowed::read_text_list)
                        || prog
                            .explicit
                            .as_ref()
                            .and_then(|e| e.fns.get(*i))
                            .is_some_and(|m| m.host_entry)
                })
                .map(|(_, f)| f.name.clone())
                .collect(),
            takes,
            field_move: None,
            array_replace: None,
            inout_collection_move: None,
            match_movable: HashSet::new(),
            arm_binders: HashSet::new(),
            record_binders: HashSet::new(),
            open_scruts: Vec::new(),
            boxed_binders: HashSet::new(),
            value_arms: Vec::new(),
            view_arms: None,
            pat_tmp: 0,
            products: Vec::new(),
            collection_records: Default::default(),
            nested_records: HashSet::new(),
            holder_records: HashSet::new(),
            native_holders: HashSet::new(),
            read_context: None,
            statement_call: None,
            borrowed_text: None,
            static_lets: HashSet::new(),
            empty_views: HashSet::new(),
            static_lit: false,
            static_arms: false,
            static_arm_frames: Vec::new(),
            static_fn: false,
            fixed_inout_lends: Vec::new(),
            map_roots: Vec::new(),
            map_iterations: Vec::new(),
            for_holds: Vec::new(),
            for_steps: Vec::new(),
            loop_frames: Vec::new(),
            type_sccs: Vec::new(),
            nominal_slices: HashMap::new(),
            recursive_vec_elements: HashSet::new(),
            boxed: Vec::new(),
            boxed_decls: HashSet::new(),
            extended: HashSet::new(),
            buffered: HashSet::new(),
            floated: HashSet::new(),
            fn_sccs: Vec::new(),
            call_log: Vec::new(),
            eq_tparams: HashSet::new(),
            targ_log: Vec::new(),
            active_roots: Vec::new(),
            map_read_paths: Vec::new(),
            match_paths: Vec::new(),
            cur_cost: false,
            cur_lemma: false,
            s5_errors: Vec::new(),
            par_groups: Vec::new(),
            in_view: false,
            string_place_view: false,
            fixed_borrow: false,
            explicit: false,
            host_entry: Vec::new(),
            uses_inout,
            ckind: "code",
            ghost_init: false,
            boundary: None,
            cur_params: Vec::new(),
            x_raw: HashMap::new(),
            x_memo: HashMap::new(),
            x_busy: HashSet::new(),
            x_pending: None,
            x_guards: Vec::new(),
            x_sym: HashSet::new(),
            x_sym_apps: Vec::new(),
            x_sym_off: false,
            x_edges: Vec::new(),
            contract_vec_slice: None,
        })
    }

    /// If the value is itself an alloc call and the expected type is an array, sets alloc's result type to that array type.
    fn want_alloc(&mut self, value: &Expr, ty: &GType) {
        if let Expr::Call(c) = value {
            if c.name == "alloc" && ty.is_array() {
                self.alloc_want = Some(ty.clone());
            }
        }
    }

    fn run(&mut self, prog: &mut Program, napi_states: Option<&[String]>) -> Res<()> {
        for f in &prog.functions {
            for e in f
                .requires
                .iter()
                .chain(&f.ensures)
                .chain(&f.decreases)
                .chain(&f.cost)
            {
                Self::check_try_position(e, e.line(), e.col())?;
            }
        }
        crate::refine::expand(prog)?; // STAGE1 A: validate refinement annotations, then expand them into contracts/asserts
        self.declare_types(&prog.types)?;
        self.normalize_types(prog); // G6: Vec/HashMap/String become catalog types unless the program declares them
        check_sealed(prog, |i| {
            if self.explicit {
                self.host_entry.get(i) == Some(&true)
            } else {
                !prog.functions[i].pred && prog.functions[i].foreign.is_none()
            }
        })?;
        // `decls` holds clones taken before normalization (Python shares the nodes): refresh them
        for d in &prog.types {
            // R-6d-4: only normalized catalog keys denote host collection fields.
            if let TypeDecl::Struct(sd) = d {
                if sd.host.is_some() {
                    crate::foreign::check_host_struct(sd, &self.externs)?;
                }
            }
            self.decls.insert(d.name().to_string(), d.clone());
        }
        // LANG-49: use the read Vec entry ABI for borrowed nominal elements. Normalize
        // before refreshing signatures so calls, proof and ABI use the same element type.
        for (i, f) in prog.functions.iter_mut().enumerate() {
            if f.foreign.is_some() {
                continue;
            }
            for p in &mut f.params {
                if p.take || p.by_ref || !p.ty.starts_with("array<") {
                    continue;
                }
                let Some(el) = GType::from_key(&p.ty).array_elem() else {
                    continue;
                };
                // Mutable record slices borrow a vector header internally. No
                // host ABI, ownership transfer or resizing is implied.
                if p.mode_pos.is_some()
                    && (self.host_entry.get(i) == Some(&true)
                        || !matches!(self.decls.get(&el.name), Some(TypeDecl::Struct(s))
                        if s.tparams.is_empty() && s.fields.iter().all(|fd| fd.ty == "i64")))
                {
                    continue;
                }
                match self.decls.get(&el.name) {
                    None if el.is_owned_text() || el.name == "usize" => {}
                    Some(TypeDecl::Struct(s))
                        if !s.fields.is_empty()
                            && !s.sealed
                            && s.host.is_none()
                            && s.invariants.is_empty()
                            && el.owner.is_none()
                            && s.fields.iter().all(|fd| !fd.borrowed) => {}
                    Some(TypeDecl::Enum(e))
                        if !e.borrowing
                            && e.tparams.is_empty()
                            && self.host_entry.get(i) == Some(&true)
                            && e.variants.iter().all(|v| v.fields.is_empty()) =>
                    {
                        // A nonempty enum slice is an ordinary proof obligation at Pruv
                        // calls and a runtime precondition at the untrusted host boundary.
                        let (line, col) = (f.line, f.col);
                        let arg = Expr::Var(Var {
                            line,
                            col,
                            name: p.name.clone(),
                            ty: None,
                        });
                        let len = Expr::Call(Call {
                            line,
                            col,
                            name: "len".into(),
                            args: vec![arg],
                            ty: None,
                            targs: None,
                            inst: None,
                            old: None,
                            opaque_c: false,
                            ens_c: false,
                        });
                        let zero = Expr::IntLit(IntLit {
                            line,
                            col,
                            value: "0".into(),
                            ty: None,
                            kind: LitKind::Int,
                        });
                        f.requires.insert(
                            0,
                            Expr::Binary(Binary {
                                line,
                                col,
                                op: ">".into(),
                                left: Box::new(len),
                                right: Box::new(zero),
                                ty: None,
                            }),
                        );
                    }
                    Some(TypeDecl::Enum(e)) if !e.borrowing => {}
                    _ => continue,
                }
                p.nominal_slice = true;
                self.nominal_slices
                    .entry(f.name.clone())
                    .or_default()
                    .insert(p.name.clone());
                p.ty = GType::new("vec", vec![el]).to_key();
            }
        }
        self.resolve_places(prog)?;
        // likewise the signatures in `funcs` were taken before normalization (Python reads the shared nodes)
        for f in &prog.functions {
            if let Some(info) = self.funcs.get_mut(&f.name) {
                let mut ni = (**info).clone();
                ni.params = f.params.iter().map(|p| GType::from_key(&p.ty)).collect();
                ni.ret = GType::from_key(&f.ret);
                *info = Rc::new(ni);
            }
        }
        self.arg_decls = self
            .decls
            .iter()
            .map(|(n, d)| (n.clone(), d.tparams().len()))
            .collect();
        self.check_tparams(prog)?; // G3: type-parameter lists (type_parameter, generic_bound, generic_main)
        self.compute_holder_records();
        let graph = self.type_graph(&prog.types); // also identifies Vec edges for field validation
        if let Err(e) = &graph {
            if e.code == "recursive_generic_type" {
                return graph;
            }
        }
        self.tt = TypeTable::new(&prog.types);
        self.add_native_holders();
        self.resolve_types(prog, napi_states)?;
        graph?;
        self.inhabitance(&prog.types)?; // G9 A0: every declaration needs a finite value
        self.compute_extended(&prog.types);
        self.check_extended_uses(prog)?;
        self.check_modes(prog)?; // G5 A0: parameter modes, before host entries and bodies
        if self.explicit {
            self.check_entries(prog, napi_states)?; // G4 A0: host-entry signatures
        }
        self.x_prepare(prog)?; // P06: which functions a contract may expand, and their raw bodies
        self.check_invariants(prog)?; // LG16: struct invariant declarations
                                      // R-6g9-3: the R-6g8-3 locals Rust emits as `&'static str` need no alloc (check.py static_lets)
        let statics: Vec<HashSet<String>> = {
            let mut fmap: HashMap<String, &Function> = HashMap::new();
            for f in &prog.functions {
                fmap.entry(f.name.clone()).or_insert(f);
            }
            prog.functions
                .iter()
                .map(|f| crate::codegen::static_str_locals(f, &fmap))
                .collect()
        };
        // R-6g9-19: a call of a static text fn only binds a static text local
        {
            let mut fmap: HashMap<String, &Function> = HashMap::new();
            for f in &prog.functions {
                fmap.entry(f.name.clone()).or_insert(f);
            }
            for (i, (f, st)) in prog.functions.iter().zip(&statics).enumerate() {
                // a legacy (non-explicit) program has no host-entry list: its fns may be `pub`, so none is static
                // GAPFIX-2: in explicit mode a host entry that is a static text fn returns its literal's `&'static str`
                // (the host never frees it); only a legacy program, which has no entry list, keeps the rejection
                if !self.explicit && crate::codegen::static_str_fn(f) {
                    return Err(terr(
                        f.line,
                        f.col,
                        "static_text",
                        format!(
                            "host entry {} returns an owned String, so it needs `! alloc`",
                            f.name
                        ),
                        "add `! alloc` after the return type",
                    ));
                }
                if let Some((line, col, name)) = crate::codegen::static_str_misuse(f, &fmap, st) {
                    return Err(terr(line, col, "static_text",
                        format!("{name} returns a static text view; bind it with `let x: str = {name}(..);` and read x only by borrowing"),
                        format!("add `! alloc` to {name} to return an owned String")));
                }
            }
        }
        for (i, (f, statics)) in prog.functions.iter_mut().zip(statics).enumerate() {
            self.static_lets = statics;
            self.static_fn = crate::codegen::static_str_fn(f);
            self.fn_(f, self.host_entry.get(i) == Some(&true))?;
            self.reject_stray_empty_views(f)?;
        }
        if !self.fixed_inout_lends.is_empty() {
            // SD-LANG-2 R-6t-4d: a fixed place has no growable storage
            let resizes = resize_params(prog);
            let declared: HashSet<&str> = prog.functions.iter().map(|f| f.name.as_str()).collect();
            if let Some((callee, i, line, col)) =
                self.fixed_inout_lends.iter().find(|(f, i, _, _)| {
                    resizes.contains(&(f.clone(), *i)) || !declared.contains(f.as_str())
                })
            {
                return Err(terr(*line, *col, "inout_argument",
                    format!("a fixed-length array cannot be passed inout to parameter {} of {}: it may change the array length", i, callee),
                    "copy into a `let mut` local `[T]` (copy), or keep the callee from resizing the parameter"));
            }
        }
        // A fixed literal can infer a scalar tuple that has no written type declaration.
        prog.types
            .extend_from_slice(&self.tt.decls[prog.types.len()..]);
        self.check_fn_sccs(&prog.functions)?; // G9 A0: measures and stable type parameters of recursive call SCCs
        self.check_par_eligibility(&prog.functions)?; // G7 A0: effects, foreign calls, then nested groups
        self.check_costs(prog)?;
        check_const_lengths(prog)?;
        self.check_eq_targs()?; // P7-1 R1: after cost clauses, which may compare type parameters too
        self.record_g9(prog);
        self.x_auto(prog)?; // P07: code calls of an expandable function know its body (result == expansion)
        self.x_sym_check(prog)?; // R-6-2h: ensures-symbol applications close no cycle and reach no trusted fn
        Ok(())
    }

    /// R-6-2h (GAPFIX-14b S5, review B2/B5): an application of F by its ensures-symbol in the proof of G is refused
    /// when F reaches G through code calls, expansions or applications (F's meaning would rest on itself), and when F
    /// reaches a trusted function (its determinism is not stated). The applied functions are marked `ens_sym`.
    fn x_sym_check(&mut self, prog: &mut Program) -> Res<()> {
        if self.x_sym_apps.is_empty() {
            return Ok(());
        }
        // GAPFIX-14b3 audit: a generic trait call reaches its stub; the stub reaches every impl of that method
        let last = |n: &str| n.rsplit("::").next().unwrap_or(n).to_string();
        let mut stub_edges: Vec<(String, String)> = Vec::new();
        for st in prog.functions.iter() {
            let Some((tr, m)) = crate::traits::stub_parts(&st.name) else {
                continue;
            };
            for (itr, ty, _, _) in &prog.traits.impls {
                if last(itr) != last(tr) {
                    continue;
                }
                let ty = last(ty);
                let want = [
                    format!("{ty}__{m}"),
                    format!("{ty}__pruv_tc_{}__{m}", last(tr)),
                ];
                for f in prog.functions.iter() {
                    if want.contains(&last(&f.name)) {
                        stub_edges.push((st.name.clone(), f.name.clone()));
                    }
                }
            }
        }
        // Implicit parameter and result clauses belong to the proof of the function.
        // As in inv_type_clauses, unwrap a collection only at the contract root.
        if prog
            .types
            .iter()
            .any(|d| matches!(d, TypeDecl::Struct(st) if !st.invariants.is_empty()))
        {
            let mut invariant_edges = |caller: &str, ty: GType| {
                let root = match (ty.name.as_str(), ty.args.as_slice()) {
                    ("vec" | "vecdeque", [elem]) => elem,
                    _ => &ty,
                };
                for (owner, _) in effective_invariant_structs(root, &|n| self.decls.get(n)) {
                    stub_edges.push((caller.to_owned(), format!("\u{1}invariant:{}", owner.name)));
                }
            };
            for f in prog.functions.iter().filter(|f| !f.pred) {
                for ty in f
                    .params
                    .iter()
                    .map(|p| &p.ty)
                    .chain(std::iter::once(&f.ret))
                {
                    invariant_edges(&f.name, GType::from_key(ty));
                }
            }
            for (caller, _, _, args, callee) in &self.call_log {
                let Some(args) = args else { continue };
                let Some(f) = self.funcs.get(callee) else {
                    continue;
                };
                let Ok(mapping) = bind_args(&fn_owner(callee), f.tparams.len(), args) else {
                    continue;
                };
                for ty in f.params.iter().chain(std::iter::once(&f.ret)) {
                    invariant_edges(caller, substitute(ty, &mapping));
                }
            }
        }
        let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
        for (a, b) in self.x_edges.iter().chain(&stub_edges) {
            adj.entry(a.as_str()).or_default().push(b.as_str());
        }
        let trusted: HashSet<&str> = prog
            .functions
            .iter()
            .filter(|f| f.trusted())
            .map(|f| f.name.as_str())
            .collect();
        let reach = |from: &str| -> HashSet<String> {
            let mut seen: HashSet<String> = HashSet::new();
            let mut stack = vec![from.to_string()];
            while let Some(n) = stack.pop() {
                if seen.insert(n.clone()) {
                    for m in adj.get(n.as_str()).into_iter().flatten() {
                        stack.push(m.to_string());
                    }
                }
            }
            seen
        };
        let mut applied: HashSet<String> = HashSet::new();
        let reqs: HashMap<&str, &Vec<Expr>> = prog
            .functions
            .iter()
            .map(|f| (f.name.as_str(), &f.requires))
            .collect();
        for (caller, n, line, col, names) in &self.x_sym_apps {
            // GAPFIX-14b3 audit: the run-time requires copy F's requires with the arguments in place, so an argument
            // must not use a name that F's requires binds
            for req in reqs.get(n.as_str()).into_iter().flat_map(|v| v.iter()) {
                if let Some((var, kind)) = x_opq_captured(req, names, &self.x_memo) {
                    return Err(terr(*line, *col, "call_in_contract",
                        format!("function {} cannot be applied in a contract: an argument uses the name {} that its requires binds in {}", n, var, kind),
                        format!("rename {} in the argument or in the requires of {}", var, n)));
                }
            }
            let r = reach(n);
            if r.contains(caller) {
                return Err(terr(*line, *col, "call_in_contract",
                    format!("function {} cannot be applied in a contract of {}: its own proof reaches this application (a cycle)", n, caller),
                    "state the property without applying the function to itself, or split the function"));
            }
            let mut bad: Vec<&String> = r.iter().filter(|m| trusted.contains(m.as_str())).collect();
            bad.sort();
            if let Some(t) = bad.first() {
                return Err(terr(*line, *col, "call_in_contract",
                    format!("function {} cannot be applied in a contract: it calls the trusted function {}", n, t),
                    "state the property with ensures of a function that calls only verified functions"));
            }
            applied.insert(n.clone());
        }
        for f in prog.functions.iter_mut() {
            f.ens_sym = applied.contains(&f.name);
        }
        Ok(())
    }

    /// P07 (docs/L3_RESTRUCTURE_SPEC.md appendix P07, check.py `x_auto`): every function whose body expands as a
    /// contract keeps its template as `x_auto`, so the verifier can assume result == expansion at each code call. A
    /// function whose template cannot be built gets None (never an error); so does an i64 function whose template uses a
    /// bit builtin (its value would put a bit-vector term into every later query of the caller).
    fn x_auto(&mut self, prog: &mut Program) -> Res<()> {
        // check.py `allow_str`: read observers get a template only when the program uses borrow syntax
        let borrows = crate::borrowed::first_borrow(prog).is_some();
        for f in prog.functions.iter_mut() {
            f.x_auto = None;
            if matches!(self.x_raw.get(&f.name), Some(Ok(_))) {
                let fi = match self.funcs.get(&f.name) {
                    Some(fi) => fi.clone(),
                    None => continue,
                };
                self.cur_name = f.name.clone();
                self.enter(&fn_owner(&f.name), &f.tparams);
                self.ckind = "ensures";
                self.x_sym_off = !f.opaque;
                let built = self.x_template(f.line, f.col, &f.name, &fi);
                self.x_sym_off = false;
                match built {
                    Ok(xa) => {
                        // GAPFIX-14b audit A-04: a code call proves the callee's `requires` first, so its fact is the
                        // body without the x_guarded choice (a quantified `requires` no longer hides the body fact).
                        // Only the callee's own guard goes: an opaque body (its totality check, reveal) and a body
                        // without `requires` keep a guard that comes from an inner call's `requires`.
                        let own_guard = !f.requires.is_empty() && !f.opaque;
                        let xa = match xa {
                            Expr::Call(c)
                                if own_guard
                                    && ValueIf::matches(&c)
                                    && c.args.len() == 3
                                    && x_is_undef(&c.args[2]) =>
                            {
                                c.args.into_iter().nth(1).expect("value if arm")
                            }
                            xa => xa,
                        };
                        // a bit-vector body fact enters every later query of the caller; a `bool` callee gives it only
                        // without `requires` (as before R-6-2e): one with `requires` keeps its written `ensures`
                        // (GAPFIX-14b-FIX: lex::ascii_block's fact made validate_utf8's invariant query time out)
                        if (!f.pred || f.opaque)
                            && ((fi.ret == boolt() && f.requires.is_empty()) || !x_has_bit(&xa))
                            && (f.opaque
                                || !(x_has_quant(&xa)
                                    || fi.params.iter().any(|p| x_record(p, &self.decls))))
                        {
                            f.x_auto = Some(xa);
                        }
                    }
                    Err(err) => {
                        self.x_busy.clear();
                        if f.opaque {
                            // P13o: an opaque body is its definition, so it must build
                            return Err(err);
                        }
                    }
                }
                self.ckind = "code";
                // R-6-2e (GAPFIX-14b S1c): a function with `requires` expands now; when its template gives no code
                // fact, it keeps the read-observer fact it had before (below)
                if f.x_auto.is_some() || f.requires.is_empty() {
                    continue;
                }
            }
            // A read observer of a slice can supply its exact scalar result after the caller
            // has proved its requires. This template is for the verifier only.
            if borrows
                && f.ret == "i64"
                && f.tparams.is_empty()
                && f.effects.is_empty()
                && f.decreases.is_none()
                && f.params.iter().all(|p| p.mode_pos.is_none() && !p.take)
                && f.params.iter().any(|p| {
                    p.ty == "str"
                        || self
                            .decls
                            .get(&p.ty)
                            .is_some_and(crate::borrowed::borrowing_struct)
                })
            {
                if let [Stmt::Return(Return {
                    value: Some(value), ..
                })] = f.body.as_slice()
                {
                    let observed = match value {
                        Expr::Call(c) if c.name == "len" => c.args.first(),
                        Expr::Index(x) if matches!(&*x.index, Expr::IntLit(_) | Expr::Var(_)) => {
                            Some(&*x.array)
                        }
                        _ => None,
                    };
                    if observed
                        .and_then(place_root)
                        .is_some_and(|name| f.params.iter().any(|p| p.name == name))
                    {
                        f.x_auto = Some(value.clone());
                    }
                }
            }
        }
        Ok(())
    }

    /// LG16 (G-DB26-1): declaration checks of struct invariants. Each clause is checked once, in the environment of the
    /// struct's fields, as a contract expression (like a `requires`); the annotated clause stays on the declaration, and
    /// the verifier rewrites it per parameter (pruv-proof `inv_clauses`). Nothing else sees the clauses.
    fn check_invariants(&mut self, prog: &mut Program) -> Res<()> {
        fn uses_old_or_result(e: &Expr) -> bool {
            match e {
                Expr::Var(v) if v.name == "result" => true,
                Expr::Call(c) if c.name == "old" => true,
                _ => crate::refine::kids(e).into_iter().any(uses_old_or_result),
            }
        }
        for d in prog.types.iter_mut() {
            let TypeDecl::Struct(s) = d else { continue };
            if s.invariants.is_empty() {
                continue;
            }
            let sname = s.name.clone();
            if !s.tparams.is_empty() {
                return Err(terr(
                    s.line,
                    s.col,
                    "invariant_decl",
                    format!(
                        "struct {} with type parameters cannot have an invariant",
                        sname
                    ),
                    "",
                ));
            }
            let scope: Scope = s
                .fields
                .iter()
                .map(|fd| {
                    (
                        fd.name.clone(),
                        Entry {
                            ty: GType::from_key(&fd.ty),
                            mutable: false,
                            kind: "param",
                        },
                    )
                })
                .collect();
            self.cur_name = format!("\u{1}invariant:{}", sname);
            self.cur_ret = unitt();
            self.cur_cost = false;
            self.cur_params = s.fields.iter().map(|fd| fd.name.clone()).collect();
            self.enter(&decl_owner(&sname), &[]);
            for e in s.invariants.iter_mut() {
                if uses_old_or_result(e) {
                    return Err(terr(
                        e.line(),
                        e.col(),
                        "invariant_decl",
                        format!("invariant of struct {} cannot use old() or result", sname),
                        "",
                    ));
                }
                self.ckind = "requires";
                let ty = self.expr(e, &scope, true)?;
                self.ckind = "code";
                if ty != boolt() {
                    return Err(terr(
                        e.line(),
                        e.col(),
                        "invariant_decl",
                        format!("invariant of struct {} must be bool", sname),
                        "",
                    ));
                }
            }
        }
        for f in &prog.functions {
            if let Some(owner) = f
                .params
                .iter()
                .filter(|p| p.name == "result")
                .find_map(|p| {
                    self.invariant_owner(&p.ty).or_else(|| {
                        // LG27: a top-level Vec element reaching an invariant struct counts too (check.py vec_elem)
                        let g = GType::from_key(&p.ty);
                        match (g.owner.is_none(), g.name.as_str(), g.args.as_slice()) {
                            (true, "vec" | "vecdeque", [e]) => self.invariant_owner(&e.to_key()),
                            _ => None,
                        }
                    })
                })
            {
                return Err(terr(
                    f.line,
                    f.col,
                    "invariant_decl",
                    format!(
                        "parameter result of type {} cannot be used: {} has an invariant",
                        owner.name, owner.name
                    ),
                    "",
                ));
            }
        }
        // Legacy mode exposes all ordinary functions to host callers.
        if !self.explicit {
            for f in prog
                .functions
                .iter()
                .filter(|f| !f.pred && f.foreign.is_none())
            {
                if let Some((p, owner)) = f.params.iter().find_map(|p| {
                    self.invariant_owner(&p.ty)
                        .filter(|owner| !owner.sealed || p.ty != owner.name)
                        .map(|owner| (p, owner))
                }) {
                    return Err(terr(
                        f.line,
                        f.col,
                        "entry_signature",
                        format!(
                            "host entry {} cannot take parameter {} of struct {} with an invariant",
                            f.name, p.name, owner.name
                        ),
                        "",
                    ));
                }
            }
        }
        Ok(())
    }

    fn plain_struct(&self, ty: &GType) -> Option<&StructDecl> {
        plain_struct(ty, &|name| self.struct_decl(name))
    }

    fn check_handle_signatures(&self, prog: &Program, napi_states: Option<&[String]>) -> Res<()> {
        let scoped: HashSet<_> = prog
            .functions
            .iter()
            .filter(|f| f.trusted() && f.borrow_from.is_some() && !f.borrowed_result)
            .map(|f| f.scoped_option().unwrap_or(&f.ret))
            .collect();
        for (i, f) in prog.functions.iter().enumerate() {
            let entry = self.host_entry.get(i) == Some(&true) && !f.trusted();
            let optional =
                crate::llvmgen::host_option_payload(&f.ret).filter(|ty| self.handles.contains(*ty));
            if optional.is_some()
                && !f.trusted()
                && !(entry
                    && matches!(
                        f.body.as_slice(),
                        [Stmt::Return(Return {
                            value: Some(Expr::Call(_)),
                            ..
                        })]
                    ))
            {
                return Err(terr(
                    f.line,
                    f.col,
                    "entry_signature",
                    "only an entry may forward a fallible handle constructor",
                    "",
                ));
            }
            let ret = GType::from_key(optional.unwrap_or(&f.ret));
            self.reject_handle_args(f.line, f.col, &ret.args)?;
            let result = self.handle(&ret);
            if result
                && scoped.contains(ret.name.as_str())
                && !(f.trusted() && f.borrow_from.is_some())
            {
                return Err(terr(
                    f.line,
                    f.col,
                    "borrow_escape",
                    "a scoped handle needs a trusted from-list",
                    "",
                ));
            }
            let mut resource = result;
            for (j, p) in f.params.iter().enumerate() {
                let t = GType::from_key(&p.ty);
                self.reject_handle_args(f.line, f.col, &t.args)?;
                if !self.handle(&t) {
                    continue;
                }
                resource = true;
                // R-7-9e: a native state occupies the first slot of a proc call.
                let after_state = entry
                    && j == 1
                    && !p.take
                    && self.napi_state(&f.params[0].ty, napi_states)
                    && self.struct_decl(&p.ty).is_some_and(crate::napi::is_cancel);
                if p.by_ref
                    || entry
                        && (j != 0 && !after_state
                            || result
                            || p.mode_pos.is_some()
                            || scoped.contains(p.ty.as_str()))
                {
                    return Err(terr(
                        f.line,
                        f.col,
                        "entry_signature",
                        "unsupported handle parameter",
                        "",
                    ));
                }
            }
            if resource
                && (f.pred
                    || f.opaque
                    || f.lemma
                    || !f.tparams.is_empty()
                    || f.foreign.is_some() && !f.trusted()
                    || result && !f.trusted() && (f.borrowed_result || f.borrow_from.is_some()))
            {
                return Err(terr(
                    f.line,
                    f.col,
                    "foreign_signature",
                    "unsupported handle signature",
                    "",
                ));
            }
        }
        Ok(())
    }

    fn handle(&self, t: &GType) -> bool {
        t.owner.is_none() && self.handles.contains(&t.name)
    }

    fn contains_handle(&self, t: &GType) -> bool {
        self.handle(t) || t.args.iter().any(|a| self.contains_handle(a))
    }

    fn reject_handle_args(&self, line: i64, col: i64, args: &[GType]) -> Res<()> {
        if !self.handles.is_empty() && args.iter().any(|t| self.contains_handle(t)) {
            return Err(terr(
                line,
                col,
                "type_argument",
                "a handle cannot be a type argument",
                "",
            ));
        }
        Ok(())
    }

    fn struct_decl(&self, name: &str) -> Option<&StructDecl> {
        match self.decls.get(name) {
            Some(TypeDecl::Struct(s)) => Some(s),
            _ => None,
        }
    }

    fn invariant_owner(&self, ty: &str) -> Option<&StructDecl> {
        reaches(
            &GType::from_key(ty),
            &|name| self.decls.get(name),
            &mut HashMap::new(),
        )
    }

    fn check_costs(&mut self, prog: &mut Program) -> Res<()> {
        for f in &mut prog.functions {
            if let Some(cost) = &mut f.cost {
                self.cur_name = f.name.clone();
                self.cur_ret = GType::from_key(&f.ret);
                self.cur_cost = true;
                self.cur_params = f.params.iter().map(|p| p.name.clone()).collect();
                self.enter(&fn_owner(&f.name), &f.tparams);
                self.ckind = "cost";
                let scope: Scope = f
                    .params
                    .iter()
                    .map(|p| {
                        (
                            p.name.clone(),
                            Entry {
                                ty: GType::from_key(&p.ty),
                                mutable: false,
                                kind: if p.mode_pos.is_some() {
                                    "inout"
                                } else {
                                    "param"
                                },
                            },
                        )
                    })
                    .collect();
                let before = self.s5_errors.len();
                let ty = self.expr(cost, &scope, true)?;
                if ty != i64t() && self.s5_errors.len() == before {
                    self.s5_errors.push((
                        f.name.clone(),
                        terr(
                            cost.line(),
                            cost.col(),
                            "cost_type",
                            "cost expression must have type i64",
                            "",
                        ),
                    ));
                }
            }
        }
        if !self.s5_errors.is_empty() {
            let order: HashMap<_, _> = prog
                .functions
                .iter()
                .enumerate()
                .map(|(i, f)| (&f.name, i))
                .collect();
            let (_, e) = self
                .s5_errors
                .iter()
                .min_by_key(|(name, e)| (order[name], e.line, e.col))
                .unwrap();
            return Err(e.clone());
        }
        for f in &prog.functions {
            if f.cost.is_none() {
                continue;
            }
            let mut calls = Vec::new();
            cost_calls(&f.body, &mut calls);
            calls.sort_by_key(|c| (c.line, c.col));
            for c in calls {
                let callee = self.funcs.get(&c.name);
                if callee.map_or_else(|| is_catalog(&c.name), |f| f.foreign) {
                    return Err(PruvError::new(
                        "effect",
                        c.line,
                        c.col,
                        "cost_unsupported",
                        "cost functions cannot call foreign, catalog or file operations",
                        "",
                    ));
                }
                if let Some(f) = callee.filter(|f| !f.has_cost) {
                    let name = if f.src_name.is_empty() {
                        &c.name
                    } else {
                        &f.src_name
                    };
                    return Err(PruvError::new(
                        "effect",
                        c.line,
                        c.col,
                        "cost_callee",
                        format!(
                            "`{}` has no cost clause, so its work is unbounded here",
                            name
                        ),
                        "",
                    ));
                }
            }
        }
        Ok(())
    }

    // ---- user type declarations ----
    fn declare_types(&mut self, types: &[TypeDecl]) -> Res<()> {
        for d in types {
            let (name, line, col) = (d.name(), d.line(), d.col());
            // G4: explicit mode checked the names as written (modules::resolve); the identities are not type-name shaped
            if !self.explicit && name != "subview" && !type_name_ok(name) {
                return Err(terr(
                    line,
                    col,
                    "type_name",
                    format!("type name {} must start with an upper-case letter", name),
                    format!("rename it, e.g. {}", cap_first(name, true)),
                ));
            }
            if !self.explicit && (name == "subview" || RESERVED_TYPE_NAMES.contains(&name)) {
                return Err(terr(
                    line,
                    col,
                    "reserved",
                    format!("{} is a builtin name", name),
                    "rename the type",
                ));
            }
            if self.decls.contains_key(name) {
                return Err(terr(
                    line,
                    col,
                    "dup_type",
                    format!("type {} defined twice", name),
                    "",
                ));
            }
            if self.funcs.contains_key(name) {
                return Err(terr(
                    line,
                    col,
                    "name_collision",
                    format!("{} is both a type and a function", name),
                    "rename the type or the function",
                ));
            }
            self.decls.insert(name.to_string(), d.clone());
            match d {
                TypeDecl::Struct(s) => {
                    self.check_field_names(&s.fields, &format!("struct {}", name))?
                }
                TypeDecl::Enum(e) => {
                    if e.variants.is_empty() {
                        return Err(terr(
                            line,
                            col,
                            "empty_enum",
                            format!("enum {} has no variants", name),
                            "add at least one variant",
                        ));
                    }
                    // Duplicate checking uses a set like a Python set (audit: a Vec is O(n^2)).
                    let mut seen: HashSet<&str> = HashSet::new();
                    for v in &e.variants {
                        if !type_name_ok(&v.name) {
                            return Err(terr(
                                v.line,
                                v.col,
                                "variant_name",
                                format!(
                                    "variant name {} must start with an upper-case letter",
                                    v.name
                                ),
                                format!("rename it, e.g. {}", cap_first(&v.name, true)),
                            ));
                        }
                        if seen.contains(v.name.as_str()) {
                            return Err(terr(
                                v.line,
                                v.col,
                                "dup_variant",
                                format!("variant {} defined twice in enum {}", v.name, name),
                                "",
                            ));
                        }
                        seen.insert(&v.name);
                        self.check_field_names(
                            &v.fields,
                            &format!("variant {}::{}", name, v.name),
                        )?;
                    }
                }
            }
        }
        Ok(())
    }

    // ---- G6 A0: collection spellings ----
    /// The parser yields nominal Vec/HashMap/String; map them to the catalog types unless a user type of that name
    /// is declared (an existing user type keeps its meaning).
    fn norm_type(&self, ty: &GType) -> GType {
        if ty.owner.is_some() {
            return ty.clone();
        }
        if let Some(cs) = crate::gtype::tuple_components(&ty.name) {
            // P6: a tuple name spells its component keys; normalize them so `(Vec<i64>, i64)` names the catalog vec
            let cs: Vec<GType> = cs
                .iter()
                .map(|k| self.norm_type(&GType::from_key(k)))
                .collect();
            return GType::new(&crate::gtype::tuple_name(&cs), Vec::new());
        }
        let args: Vec<GType> = ty.args.iter().map(|a| self.norm_type(a)).collect();
        let mut name = ty.name.clone();
        if !self.decls.contains_key(&name) {
            name = match name.as_str() {
                "Vec" => "vec".to_string(),
                "VecDeque" => "vecdeque".to_string(),
                "HashSet" => "hashset".to_string(),
                "HashMap" => "hashmap".to_string(),
                "String" => "string".to_string(),
                "Box" if args == [strt()] => return GType::from_key("boxed_str"),
                "File" => "file".to_string(),       // G10 A0
                "Process" => "process".to_string(), // G10 proc A0
                "ProcessArgs" => "process_args".to_string(),
                "Socket" => "socket".to_string(), // G10 net A0
                "Listener" => "listener".to_string(),
                "Loop" => "loop".to_string(),
                _ => name.clone(),
            };
        }
        if matches!(name.as_str(), "vec" | "vecdeque" | "hashmap") {
            if let Some(payload) = args
                .get(usize::from(name == "hashmap"))
                .filter(|t| t.owner.is_none() && t.args.is_empty())
            {
                self.collection_records
                    .borrow_mut()
                    .insert(payload.name.clone());
            }
        }
        if name == "result" {
            match args.as_slice() {
                [x] => return mk_result_with_error(x.clone(), i64t()),
                [x, e] => return mk_result_with_error(x.clone(), e.clone()),
                _ => {}
            }
        }
        if name == ty.name && args == ty.args {
            return ty.clone();
        }
        if args.len() == 1 {
            if name == "array" {
                return mk_array(args[0].clone());
            }
            if name == "option" {
                return mk_option(args[0].clone());
            }
        }
        GType::new(&name, args)
    }

    /// `norm_type` on an AST type key that may need normalization.
    fn norm_key(&self, key: &str) -> String {
        if !(key.contains("Vec")
            || key.contains("HashSet")
            || key.contains("HashMap")
            || key.contains("String")
            || key.contains("Box<")
            || key.contains("File")
            || key.contains("Process")
            || key.contains("Socket")
            || key.contains("Listener")
            || key.contains("Loop")
            || key.contains("result<")
            || key.contains(crate::gtype::TUPLE_PREFIX))
        {
            return key.to_string();
        }
        self.norm_type(&GType::from_key(key)).to_key()
    }

    fn normalize_types(&self, prog: &mut Program) {
        for d in prog.types.iter_mut() {
            match d {
                TypeDecl::Struct(s) => {
                    if crate::gtype::is_tuple_name(&s.name) {
                        s.name = self.norm_key(&s.name);
                    }
                    for fd in s.fields.iter_mut() {
                        fd.ty = self.norm_key(&fd.ty);
                    }
                    for e in s.invariants.iter_mut() {
                        self.norm_expr(e); // LG16
                    }
                }
                TypeDecl::Enum(e) => {
                    for v in e.variants.iter_mut() {
                        for fd in v.fields.iter_mut() {
                            fd.ty = self.norm_key(&fd.ty);
                        }
                    }
                }
            }
        }
        for f in prog.functions.iter_mut() {
            for p in f.params.iter_mut() {
                p.ty = self.norm_key(&p.ty);
            }
            f.ret = self.norm_key(&f.ret);
            for e in f.requires.iter_mut() {
                self.norm_expr(e);
            }
            for e in f.ensures.iter_mut() {
                self.norm_expr(e);
            }
            if let Some(d) = f.cost.as_mut() {
                self.norm_expr(d);
            }
            if let Some(d) = f.decreases.as_mut() {
                self.norm_expr(d); // G9 A0
            }
            self.norm_stmts(&mut f.body);
        }
    }

    fn norm_targs(&self, targs: &mut Option<Vec<GType>>) {
        if let Some(v) = targs {
            *v = v.iter().map(|t| self.norm_type(t)).collect();
        }
    }

    fn resolve_places(&mut self, prog: &mut Program) -> Res<()> {
        for f in &mut prog.functions {
            if !f.has_places() {
                continue;
            }
            let mut roots = f
                .params
                .iter()
                .filter(|p| p.mode_pos.is_some())
                .map(|p| (p.name.clone(), p.ty.clone()))
                .collect();
            let mut bindings = HashMap::new();
            self.resolve_place_block(&mut f.body, &mut roots, &mut bindings)?;
            self.place_functions.insert(f.name.clone(), bindings);
        }
        Ok(())
    }

    fn resolve_place_block(
        &self,
        body: &mut [Stmt],
        roots: &mut HashMap<String, String>,
        bindings: &mut crate::borrowed::PlaceRoots,
    ) -> Res<()> {
        for st in body {
            match st {
                Stmt::Let(s) if s.is_place() => {
                    if s.mutable {
                        return Err(terr(
                            s.line,
                            s.col,
                            "borrow_signature",
                            "a place binding cannot be `let mut`",
                            format!(
                                "write `let {} = inout ...;`; the binding itself is writable",
                                s.name
                            ),
                        ));
                    }
                    let Expr::InoutArg(arg) = &mut s.value else {
                        unreachable!()
                    };
                    let (root, path, ty) = self.resolve_place(&mut arg.expr, roots)?;
                    arg.ty = Some(ty.clone());
                    if !s.ty.is_empty() && s.ty != ty {
                        return Err(terr(
                            s.line,
                            s.col,
                            "type_mismatch",
                            format!(
                                "{} is declared {} but the place has type {}",
                                s.name,
                                tn(&GType::from_key(&s.ty)),
                                tn(&GType::from_key(&ty))
                            ),
                            "",
                        ));
                    }
                    s.ty = ty;
                    bindings.insert((s.line, s.col), (root, path));
                }
                Stmt::Let(s) if s.mutable => {
                    roots.insert(s.name.clone(), s.ty.clone());
                }
                Stmt::If(s) => {
                    self.resolve_place_block(&mut s.then, roots, bindings)?;
                    self.resolve_place_block(&mut s.els, roots, bindings)?;
                }
                Stmt::While(s) => self.resolve_place_block(&mut s.body, roots, bindings)?,
                Stmt::ForMap(s) => self.resolve_place_block(&mut s.body, roots, bindings)?,
                Stmt::Match(s) => {
                    for arm in &mut s.arms {
                        self.resolve_place_block(&mut arm.body, roots, bindings)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn bad_place(line: i64, col: i64, why: impl std::fmt::Display) -> PruvError {
        terr(line, col, "place_binding", format!("a place binding needs a place: {why}"),
            "bind `x`, `x.f`, `x[i]` or `if c { x.a } else { x.b }` of a `let mut` local or an inout parameter")
    }

    fn resolve_place(
        &self,
        e: &mut Expr,
        roots: &HashMap<String, String>,
    ) -> Res<(String, Vec<String>, String)> {
        match e {
            Expr::Var(v) => {
                let ty = roots.get(&v.name).ok_or_else(|| {
                    Self::bad_place(
                        v.line,
                        v.col,
                        format!("{} is not a `let mut` local or an inout parameter", v.name),
                    )
                })?;
                Ok((v.name.clone(), Vec::new(), ty.clone()))
            }
            Expr::FieldAccess(f) => {
                let (root, mut path, ty) = self.resolve_place(&mut f.base, roots)?;
                let ty = GType::from_key(&ty);
                let field = self.field_type(f.line, f.col, &ty, &f.field).map_err(|_| {
                    Self::bad_place(
                        f.line,
                        f.col,
                        format!("{} has no field {}", tn(&ty), f.field),
                    )
                })?;
                path.push(f.field.clone());
                Ok((root, path, field.to_key()))
            }
            Expr::Index(i) => {
                let (root, path, ty) = self.resolve_place(&mut i.array, roots)?;
                let elem = match ty.as_str() {
                    "array" => "i64",
                    "array_bool" => "bool",
                    _ => {
                        return Err(Self::bad_place(
                            i.line,
                            i.col,
                            format!(
                                "an element of {} (only [i64] and [bool] elements are places)",
                                tn(&GType::from_key(&ty))
                            ),
                        ))
                    }
                };
                Ok((root, path, elem.into()))
            }
            Expr::Call(c) if PlaceIf::matches(c) => {
                let [_, then, els] = c.args.as_mut_slice() else {
                    unreachable!()
                };
                let (root, mut path, ty) = self.resolve_place(then, roots)?;
                let (other, other_path, other_ty) = self.resolve_place(els, roots)?;
                if root != other {
                    return Err(Self::bad_place(
                        c.line,
                        c.col,
                        format!("the arms name different roots {root} and {other}"),
                    ));
                }
                if ty != other_ty {
                    return Err(Self::bad_place(
                        c.line,
                        c.col,
                        format!(
                            "the arms have different types {} and {}",
                            tn(&GType::from_key(&ty)),
                            tn(&GType::from_key(&other_ty))
                        ),
                    ));
                }
                path.truncate(
                    path.iter()
                        .zip(&other_path)
                        .take_while(|(a, b)| a == b)
                        .count(),
                );
                c.ty = Some(ty.clone());
                Ok((root, path, ty))
            }
            _ => Err(Self::bad_place(
                e.line(),
                e.col(),
                "this expression is not a place",
            )),
        }
    }

    fn check_place(&mut self, e: &mut Expr, scope: &Scope) -> Res<bool> {
        if let Expr::Call(c) = e {
            if PlaceIf::matches(c) {
                let [cond, then, els] = c.args.as_mut_slice() else {
                    unreachable!()
                };
                self.expect(cond, &boolt(), scope, false, None)?;
                let then_ref = self.check_place(then, scope)?;
                let else_ref = self.check_place(els, scope)?;
                return Ok(then_ref || else_ref);
            }
        }
        let (mut root, mut path) = field_place(e);
        while let Expr::Index(i) = root {
            (root, path) = field_place(&i.array);
        }
        let Expr::Var(v) = root else {
            unreachable!("resolved place root")
        };
        // A nominal slice is normalized to a vector for element operations.
        // A new place binding would expose that vector's header to the alias.
        if self
            .nominal_slices
            .get(&self.cur_name)
            .is_some_and(|names| names.contains(&v.name))
        {
            return Err(terr(
                v.line,
                v.col,
                "place_binding",
                "a slice cannot be bound as a vector place",
                "pass the slice directly or edit an element with vec_at_mut",
            ));
        }
        let entry = self.lookup(v.line, v.col, &v.name, scope, &[])?;
        if !(entry.kind == "inout" || entry.kind == "local" && entry.mutable) {
            return Err(Self::bad_place(
                v.line,
                v.col,
                format!("{} is not a `let mut` local or an inout parameter", v.name),
            ));
        }
        // R-6q-2: a place binding (`let d = inout P[..]`) writes P through `d`, so it is held like a direct write
        // (GAPFIX-20 audit: also against an active match that reads P in place, as `check_borrow` does for a write)
        self.check_borrow(v.line, v.col, &v.name, &path)?;
        self.expr(e, scope, false)?;
        Ok(matches!(e, Expr::FieldAccess(f) if self.is_borrowed_field(&f.base, &f.field)))
    }

    fn norm_stmts(&self, stmts: &mut [Stmt]) {
        for st in stmts.iter_mut() {
            match st {
                Stmt::Let(s) => {
                    if !s.ty.is_empty() {
                        s.ty = self.norm_key(&s.ty);
                    }
                    self.norm_expr(&mut s.value);
                }
                Stmt::Assign(s) => self.norm_expr(&mut s.value),
                Stmt::FieldAssign(s) => self.norm_expr(&mut s.value),
                Stmt::Break(_) | Stmt::Continue(_) => {}
                Stmt::Return(s) => {
                    if let Some(v) = s.value.as_mut() {
                        self.norm_expr(v);
                    }
                }
                Stmt::IndexAssign(s) => {
                    self.norm_expr(&mut s.index);
                    self.norm_expr(&mut s.value);
                }
                Stmt::If(s) => {
                    self.norm_expr(&mut s.cond);
                    self.norm_stmts(&mut s.then);
                    self.norm_stmts(&mut s.els);
                }
                Stmt::While(s) => {
                    self.norm_expr(&mut s.cond);
                    for i in s.invariants.iter_mut() {
                        self.norm_expr(i);
                    }
                    self.norm_expr(&mut s.decreases);
                    self.norm_stmts(&mut s.body);
                }
                Stmt::ForMap(s) => {
                    self.norm_expr(&mut s.place);
                    for inv in &mut s.invariants {
                        self.norm_expr(inv);
                    }
                    self.norm_stmts(&mut s.body);
                }
                Stmt::Assert(s) => self.norm_expr(&mut s.cond),
                Stmt::Par(s) => {
                    for c in &mut s.calls {
                        self.norm_expr(c);
                    }
                }
                Stmt::ExprStmt(s) => self.norm_expr(&mut s.expr),
                Stmt::Match(s) => {
                    self.norm_expr(&mut s.scrutinee);
                    for a in s.arms.iter_mut() {
                        self.norm_stmts(&mut a.body);
                    }
                }
            }
        }
    }

    /// Explicit type arguments (`f::<..>`, `S::<..> {..}`, `E::<..>::V(..)`, `Some::<..>(..)`) of an expression tree.
    fn norm_expr(&self, e: &mut Expr) {
        match e {
            Expr::Call(x) => {
                self.norm_targs(&mut x.targs);
                if (x.name.starts_with("vec_") || x.name.starts_with("map_"))
                    && is_catalog(&x.name)
                    && !self.funcs.contains_key(&x.name)
                {
                    if let Some(payload) = x
                        .targs
                        .as_ref()
                        .and_then(|args| args.get(usize::from(x.name.starts_with("map_"))))
                        .filter(|t| t.owner.is_none() && t.args.is_empty())
                    {
                        self.collection_records
                            .borrow_mut()
                            .insert(payload.name.clone());
                    }
                }
                for a in x.args.iter_mut() {
                    self.norm_expr(a);
                }
            }
            Expr::Ctor(x) => {
                self.norm_targs(&mut x.targs);
                if let Some(a) = x.arg.as_mut() {
                    self.norm_expr(a);
                }
            }
            Expr::StructLit(x) => {
                self.norm_targs(&mut x.targs);
                for f in x.fields.iter_mut() {
                    self.norm_expr(&mut f.value);
                }
            }
            Expr::EnumCtor(x) => {
                self.norm_targs(&mut x.targs);
                for a in x.args.iter_mut() {
                    self.norm_expr(a);
                }
            }
            Expr::Unary(x) => self.norm_expr(&mut x.operand),
            Expr::Binary(x) => {
                self.norm_expr(&mut x.left);
                self.norm_expr(&mut x.right);
            }
            Expr::Index(x) => {
                self.norm_expr(&mut x.array);
                self.norm_expr(&mut x.index);
            }
            Expr::Quant(x) => {
                self.norm_expr(&mut x.lo);
                self.norm_expr(&mut x.hi);
                self.norm_expr(&mut x.body);
                for t in x.triggers.iter_mut() {
                    self.norm_expr(t);
                }
            }
            Expr::FieldAccess(x) => self.norm_expr(&mut x.base),
            Expr::IsVariant(x) => self.norm_expr(&mut x.value),
            Expr::VariantField(x) => self.norm_expr(&mut x.value),
            Expr::InoutArg(x) => self.norm_expr(&mut x.expr),
            Expr::Spent(_)
            | Expr::IntLit(_)
            | Expr::BoolLit(_)
            | Expr::StrLit(_)
            | Expr::Var(_)
            | Expr::Move(_) => {}
        }
    }

    fn check_field_names(&self, fields: &[FieldDecl], wher: &str) -> Res<()> {
        let mut seen: HashSet<&str> = HashSet::new();
        for f in fields {
            // P6: tuple fields are the indexes 0, 1, ..
            if !field_name_ok(&f.name)
                && !(f.name.bytes().all(|b| b.is_ascii_digit()) && !f.name.is_empty())
            {
                return Err(terr(
                    f.line,
                    f.col,
                    "field_name",
                    format!("field name {} must start with a lower-case letter", f.name),
                    format!("rename it, e.g. {}", cap_first(&f.name, false)),
                ));
            }
            if seen.contains(f.name.as_str()) {
                return Err(terr(
                    f.line,
                    f.col,
                    "dup_field",
                    format!("field {} defined twice in {}", f.name, wher),
                    "",
                ));
            }
            seen.insert(&f.name);
        }
        Ok(())
    }

    // ---- G3: type parameters and type applications ----
    /// Makes the type-parameter list of the declaration being checked the current context.
    fn enter(&mut self, owner: &str, tparams: &[TParam]) {
        self.ctx_names = tparams.iter().map(|t| t.name.clone()).collect();
        self.ctx_generic = !tparams.is_empty();
        self.elem_params = tparams
            .iter()
            .enumerate()
            .filter(|(_, t)| t.bound.as_deref() == Some("Element"))
            .map(|(i, _)| (owner.to_string(), i))
            .collect();
        self.trait_params = tparams
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                t.bound
                    .clone()
                    .filter(|b| self.traits.is_trait(b))
                    .map(|b| ((owner.to_string(), i), b))
            })
            .collect();
    }

    fn check_tparams(&self, prog: &Program) -> Res<()> {
        for d in &prog.types {
            self.tparam_list(&d.tparams())?;
            if let Some(tp) = d
                .tparams()
                .iter()
                .find(|t| t.bound.as_deref().is_some_and(|b| self.traits.is_trait(b)))
            {
                return Err(terr(tp.line, tp.col, "generic_bound",
                    format!("a trait bound on type parameter {} of a struct or enum is not available (P14: function type parameters only)", tp.name),
                    "put the bound on the type parameter of the function that calls the trait's methods"));
            }
        }
        for f in &prog.functions {
            let tps = &f.tparams;
            if f.name == "main" && !tps.is_empty() {
                return Err(terr(
                    f.line,
                    f.col,
                    "generic_main",
                    "main cannot declare type parameters",
                    "make main a plain function; call generic functions from it with explicit type arguments",
                ));
            }
            self.tparam_list(tps)?;
        }
        Ok(())
    }

    fn tparam_list(&self, tparams: &[TParam]) -> Res<()> {
        let mut seen: HashSet<&str> = HashSet::new();
        for tp in tparams {
            if !type_name_ok(&tp.name) {
                return Err(terr(
                    tp.line,
                    tp.col,
                    "type_parameter",
                    format!(
                        "type parameter {} must start with an upper-case letter",
                        tp.name
                    ),
                    format!("rename it, e.g. {}", cap_first(&tp.name, true)),
                ));
            }
            if RESERVED_TYPE_NAMES.contains(&tp.name.as_str()) || self.decls.contains_key(&tp.name)
            {
                return Err(terr(
                    tp.line,
                    tp.col,
                    "type_parameter",
                    format!(
                        "type parameter {} shadows a declared or built-in type",
                        tp.name
                    ),
                    "choose a name that is not a type, e.g. T",
                ));
            }
            if seen.contains(tp.name.as_str()) {
                return Err(terr(
                    tp.line,
                    tp.col,
                    "type_parameter",
                    format!("type parameter {} is declared twice", tp.name),
                    "give every parameter of a declaration its own name",
                ));
            }
            seen.insert(&tp.name);
            if let Some(b) = &tp.bound {
                if b != "Element" && !self.traits.is_trait(b) {
                    return Err(terr(
                        tp.line,
                        tp.col,
                        "generic_bound",
                        format!("unknown bound {} on type parameter {}", b, tp.name),
                        format!("use Element or a declared trait: <{}: Element> or <{}: Name> with `trait Name {{ .. }}`", tp.name, tp.name),
                    ));
                }
            }
        }
        Ok(())
    }

    // A fieldless error and a u64 both copy without introducing a drop before '?'.
    fn try_value(&self, ty: &GType) -> bool {
        self.u64_result(ty) || is_value(ty, &|n| self.value_decl(n))
    }

    fn u64_result(&self, ty: &GType) -> bool {
        ty.name == "result"
            && matches!(ty.args.as_slice(), [ok, err]
            if ok.to_key() == "u64" && crate::llvmgen::fieldless_enum(&self.tt, &err.to_key()))
    }

    /// Every type reference: arity, known names, type-argument and bound rules (G3_SPEC 3.1, 3.2, 3.4).
    fn check_type(&self, line: i64, col: i64, ty: &GType) -> Res<()> {
        if let Some((elem, len)) = ty.fixed_shape() {
            if elem.is_user_type() && !elem.is_scalar_tuple() {
                return Err(terr(
                    line,
                    col,
                    "fixed_array_element",
                    "a unit-enum table is a local array",
                    "",
                ));
            }
            if elem.owner.is_some() && !is_element(elem, &self.elem_params) {
                return Err(terr(
                    line,
                    col,
                    "generic_bound",
                    "a fixed-array type parameter requires Element",
                    "",
                ));
            }
            if let Some(n) = len.const_value() {
                crate::parser::fixed_size(line, col, elem, n)?;
            }
            return Ok(());
        }
        if ty.contains_fixed_str() {
            return Err(fixed_str_position(line, col));
        }
        if ty.f64_key() {
            return Err(f64_key(line, col));
        }
        let key_skip = usize::from(u16_key_map(ty)); // R-6e-5a: the key slot is checked by u16_key_map
        if ty.view_base().is_none()
            && !u16_option(ty)
            && !wide_int_wrapper(ty)
            && !option_wide_vec(ty)
            && !vec_wide_option(ty)
            && ty.args[key_skip.min(ty.args.len())..]
                .iter()
                .any(contains_unsupported_small_int_arg)
            && !self.u64_result(ty)
            && !(ty.name == "hashmap"
                && matches!(ty.args.as_slice(), [k, v, ..] if k.is_owned_text() && matches!(v.name.as_str(), "usize" | "u32")))
        {
            return Err(small_int_unsupported(
                line,
                col,
                "non-i64 integer and [u16] type arguments require P11",
                "use i64",
            ));
        }
        if ty.view_payload().is_some() {
            return Ok(());
        }
        if ty.name == "@ref"
            || (!self.doc_list_type(ty) && ty.args.iter().any(|t| self.borrowed_type_argument(t)))
        {
            return Err(terr(
                line,
                col,
                "borrow_signature",
                "borrowed types cannot be generic arguments",
                "",
            ));
        }
        let ad = &self.arg_decls;
        let look = |n: &str| ad.get(n).map(|k| (*k, Vec::<GType>::new()));
        if let Err(ex) = check_arity(ty, &look) {
            return Err(terr(
                line,
                col,
                "type_arity",
                ex.to_string(),
                "give the exact number of type arguments, e.g. Option<i64>, Pair<i64, bool>",
            ));
        }
        self.check_type_rec(line, col, ty)
    }

    fn check_type_rec(&self, line: i64, col: i64, ty: &GType) -> Res<()> {
        if ty.owner.is_some() {
            return Ok(());
        }
        if ty.name == "option" || ty.name == "result" {
            if let Some(a) = ty.args.first() {
                // LB8 R-6g7-1: Result<(), E>
                // GAPFIX-29 (LMAPPLAN177-G1): `Option<Vec<E>>` of a value enum is an owned buffer like `Option<Vec<R>>`
                let owned = ty.has_owned_value()
                    && (crate::llvmgen::option_record_vec_element(&ty.to_key()).is_none()
                        || crate::llvmgen::host_vec_struct(&self.tt, &a.to_key()).is_some()
                        || crate::llvmgen::host_vec_enum(&self.tt, &a.to_key()).is_some());
                if owned || self.entry_owned_sum && ty == &self.cur_ret {
                    // R-6e-29: an owned String (or, for Result, Option<String>) in the Some / Ok position;
                    // R-6e-31: an owned `[T]` / `Vec<T>` in the Some position
                    self.check_type(line, col, a)?;
                } else if u16_option(ty) || wide_int_wrapper(ty) || self.u64_result(ty) {
                } else if !(ty.name == "result" && *a == unitt()) {
                    self.check_arg(line, col, a, None)?;
                }
            }
            if let Some(e) = ty.result_error() {
                self.check_result_error(line, col, e)?;
            }
            return Ok(());
        }
        if collection_arity(&ty.name).is_some() {
            // Fx is a marker in the third slot, not a payload type.
            for a in ty.args.iter().take(2) {
                self.check_type_rec(line, col, a)?;
            }
            if ty.name == "vec" && ty.args.len() == 1 {
                // LG7-5 (R-6e-22b): one more Vec level, a row `Vec<T>` of a scalar or String element T
                if nested_row(&ty.args[0]) {
                    return Ok(());
                }
                if !ty.args[0].is_owned_text()
                    && !ty.args[0].is_text_option()
                    && !vec_wide_option(ty)
                {
                    self.collection_payload(line, col, &ty.args[0], "a Vec element")?;
                }
            } else if ty.name == "vecdeque" && ty.args.len() == 1 {
                self.check_deque_element(line, col, &ty.args[0])?;
            } else if ty.name == "hashset" && ty.args.len() == 1 {
                if !matches!(ty.args[0].to_key().as_str(), "i64" | "string") {
                    return Err(terr(
                        line,
                        col,
                        "foreign_owned_type",
                        "HashSet requires i64 or String keys",
                        "",
                    ));
                }
            } else if ty.name == "hashmap" && (ty.args.len() == 2 || ty.is_fx_map()) {
                let k = &ty.args[0];
                let text_key = k.is_owned_text();
                if k.owner.is_none() && k.name == "array_u16" {
                    // SD-LANG-31 R-6e-5a: a [u16] key holds an i64 or bool value
                    if !u16_key_map(ty) {
                        return Err(terr(
                            line,
                            col,
                            "foreign_owned_type",
                            "[u16]-keyed maps require i64 or bool values",
                            "",
                        ));
                    }
                    return Ok(());
                }
                if !text_key && !is_element(k, &self.elem_params) {
                    return Err(terr(
                        line,
                        col,
                        "foreign_owned_type",
                        format!("{} cannot be a HashMap key: only i64, bool, String and Element type parameters can", tn(k)),
                        "use i64, bool or String keys, or declare the parameter `: Element`",
                    ));
                }
                let v = &ty.args[1];
                // LG16-F2: an owned `String` or `Option<String>` value, Rust `HashMap<K, String>` (i64 or String keys)
                if text_key && matches!(v.to_key().as_str(), "usize" | "u32") {
                    return Ok(());
                }
                if text_value(v) {
                    if !text_key && *k != i64t() {
                        return Err(terr(
                            line,
                            col,
                            "foreign_owned_type",
                            "String map values require i64 or String keys",
                            "",
                        ));
                    }
                    return Ok(());
                }
                self.collection_payload(line, col, v, "a HashMap value")?;
                if text_key && *v != i64t() && *v != boolt() && !self.collection_aggregate(v) {
                    return Err(terr(
                        line,
                        col,
                        "foreign_owned_type",
                        "String-keyed maps require i64, bool or owned aggregate values",
                        "",
                    ));
                }
                if !text_key
                    && *k != i64t()
                    && v.owner.is_none()
                    && v.args.is_empty()
                    && (self.holder_records.contains(&v.name) || self.owned_element_enum(v))
                {
                    return Err(terr(
                        line,
                        col,
                        "foreign_owned_type",
                        "aggregate HashMap values with owned fields require i64 or String keys",
                        "",
                    )); // D90
                }
                if !text_key && *k != i64t() && v.owner.is_none() {
                    if let Some(TypeDecl::Struct(d)) = self.decls.get(&v.name) {
                        if d.tparams.is_empty()
                            && d.fields.iter().any(|f| {
                                crate::gtype::key_is_collection(&f.ty)
                                    || matches!(f.ty.as_str(), "array" | "array_u8" | "array_u16")
                            })
                            && d.fields.iter().all(|f| {
                                let ft = GType::from_key(&f.ty);
                                crate::gtype::key_is_owned_field(&f.ty, &self.tt)
                                    || matches!(f.ty.as_str(), "array" | "array_u8" | "array_u16")
                                    || self.record_map_field(&ft)
                                    || is_value(&ft, &|n| self.value_decl(n))
                            })
                        {
                            return Err(terr(line, col, "foreign_owned_type", "aggregate HashMap values with owned fields require i64 or String keys", ""));
                        }
                    }
                }
            }
            return Ok(());
        }
        if ty.name == "array" {
            if !ty.args.is_empty() {
                // [X] for X other than i64/u8/bool
                let el = &ty.args[0];
                self.check_type_rec(line, col, el)?;
                if el.contains_collection() {
                    return Err(terr(
                        line,
                        col,
                        "foreign_owned_type",
                        format!("an array cannot hold the collection type {}", tn(el)),
                        "arrays hold i64, u8, u16, bool, f64 or an Element type parameter",
                    ));
                }
                if let Some(o) = &el.owner {
                    if !self.elem_params.contains(&(o.clone(), el.index)) {
                        return Err(terr(
                            line,
                            col,
                            "generic_bound",
                            format!("[{}] requires {}: Element", el.name, el.name),
                            format!("declare the parameter as <{}: Element>", el.name),
                        ));
                    }
                } else if *el != GType::f64() {
                    return Err(terr(
                        line,
                        col,
                        "type_argument",
                        format!("{} cannot be an array element", tn(el)),
                        "arrays hold i64, u8, u16, bool, f64 or an Element type parameter",
                    ));
                }
            }
            return Ok(());
        }
        if ty.int_width().is_some() || crate::typeinfo::is_builtin_type_name(&ty.name) {
            return Ok(());
        }
        if self.ctx_names.contains(&ty.name) {
            return Err(terr(
                line,
                col,
                "type_parameter",
                format!("type parameter {} is not a type constructor", ty.name),
                format!("write {} without type arguments", ty.name),
            ));
        }
        let d = match self.decls.get(&ty.name) {
            Some(d) => d,
            None => {
                if self.ctx_generic {
                    return Err(terr(
                        line,
                        col,
                        "type_parameter",
                        format!("unknown type {}: it is neither declared nor a type parameter of this declaration", ty.name),
                        format!("declare it in the type-parameter list, e.g. <{}>, or declare the type", ty.name),
                    ));
                }
                return Err(terr(
                    line,
                    col,
                    "unknown_type",
                    format!("unknown type {}", ty.name),
                    format!(
                        "declare it with `struct {} {{ ... }}` or `enum {} {{ ... }}`",
                        ty.name, ty.name
                    ),
                ));
            }
        };
        let tps = d.tparams();
        for (a, tp) in ty.args.iter().zip(tps.iter()) {
            self.check_arg(line, col, a, Some(tp))?;
        }
        Ok(())
    }

    /// G6: a collection payload is a plain G3 value (never another collection).
    fn value_decl(&self, name: &str) -> Option<(usize, Vec<GType>)> {
        self.decls.get(name).map(|decl| {
            (
                decl.tparams().len(),
                decl_fields(decl)
                    .into_iter()
                    .map(|(_, f)| GType::from_key(&f.ty))
                    .collect(),
            )
        })
    }

    fn collection_payload(&self, line: i64, col: i64, a: &GType, what: &str) -> Res<()> {
        if a.contains_collection() {
            return Err(terr(
                line,
                col,
                "foreign_owned_type",
                format!("{} cannot be the collection type {}", what, tn(a)),
                "collection payloads are plain values; keep every collection in its own binding",
            ));
        }
        let ad = &self.arg_decls;
        let look = |n: &str| ad.get(n).map(|k| (*k, Vec::<GType>::new()));
        if !is_value(a, &look) {
            return Err(terr(
                line,
                col,
                "foreign_owned_type",
                format!(
                    "{} cannot have type {}: only i64, bool, Option, Result, structs, enums and type parameters can",
                    what,
                    tn(a)
                ),
                "arrays, str and () cannot be collection payloads",
            ));
        }
        Ok(())
    }

    fn check_result_error(&self, line: i64, col: i64, e: &GType) -> Res<()> {
        if unsupported_small_int_arg(e) {
            return Err(small_int_unsupported(
                line,
                col,
                "non-i64 integer and [u16] Result error types require P11",
                "use i64",
            ));
        }
        if self.borrowed_type_argument(e) {
            return Err(terr(
                line,
                col,
                "borrow_signature",
                "borrowed types cannot be generic arguments",
                "",
            ));
        }
        if e.owner.is_none() && e.name == "string" {
            return self.check_type(line, col, e);
        }
        if e.owner.is_some()
            || matches!(e.name.as_str(), "option" | "result")
            || !is_value(e, &|n| self.value_decl(n))
        {
            return Err(terr(
                line,
                col,
                "result_error_type",
                format!("{} is not supported as a Result error type", tn(e)),
                "use i64, bool, String or a value struct or enum",
            ));
        }
        self.check_type(line, col, e)
    }

    /// R-6g9-18: `Vec<B>` of a borrowing struct B (one level); borrowed.rs restricts where it appears.
    fn doc_list_type(&self, ty: &GType) -> bool {
        ty.owner.is_none()
            && ty.name == "vec"
            && ty.args.len() == 1
            && ty.args[0].args.is_empty()
            && ty.args[0].owner.is_none()
            && self
                .decls
                .get(&ty.args[0].name)
                .is_some_and(crate::borrowed::borrowing_struct)
    }

    fn borrowed_type_argument(&self, ty: &GType) -> bool {
        ty.name == "@ref"
            || self
                .decls
                .get(&ty.name)
                .is_some_and(crate::borrowed::borrowing_decl)
            || ty.args.iter().any(|t| self.borrowed_type_argument(t))
    }

    /// a: a type argument; tp: the TypeParam it instantiates (None for Option/Result).
    fn check_arg(&self, line: i64, col: i64, a: &GType, tp: Option<&TParam>) -> Res<()> {
        if unsupported_small_int_arg(a) {
            return Err(small_int_unsupported(
                line,
                col,
                "non-i64 integer and [u16] type arguments require P11",
                "use i64",
            ));
        }
        if self.borrowed_type_argument(a) {
            return Err(terr(
                line,
                col,
                "borrow_signature",
                "borrowed types cannot be generic arguments",
                "",
            ));
        }
        if a.is_fixed() && tp.is_none() {
            // L-gaps 20: `Option<[T; N]>`, the parser admitted only this position; the element bound and size
            // rules are the same as for a direct `[T; N]` (L-gaps 25)
            return self.check_type(line, col, a);
        }
        self.check_type_rec(line, col, a)?;
        // GAPFIX-29 (LMAPPLAN177-G1): an Option / Result payload record whose own fields are owned (a nested collection
        // field such as `Vec<String>` included) passes here; check_extended_uses (after the extended set is known)
        // keeps it to the R-6e-31g Option payload position of a plain collection struct
        // (only String, `Vec<String>`, scalar / value-enum vectors and their Option forms; maps and nested rows stay out)
        let nested_plain = || {
            tp.is_none()
                && a.owner.is_none()
                && a.args.is_empty()
                && !self.holder_records.contains(&a.name)
                && matches!(self.decls.get(&a.name), Some(TypeDecl::Struct(d)) if d.tparams.is_empty() && d.host.is_none()
                && d.fields.iter().all(|f| {
                    let t = GType::from_key(&f.ty);
                    matches!(f.ty.as_str(), "string" | "option<string>" | "vec<string>") || crate::gtype::key_is_field_vec(&f.ty)
                        || crate::llvmgen::host_vec_enum(&self.tt, &f.ty).is_some()
                        || t.has_buffer_value() && !crate::gtype::key_is_nested_collection_field(&f.ty)
                        || !t.contains_collection() && !self.depends_on_nested_record(&t)
                }))
        };
        if a.contains_collection()
            || self.depends_on_nested_record(a)
                && !nested_plain()
                && !(tp.is_none()
                    && crate::llvmgen::host_record_any(&self.tt, &a.name).is_some()
                    && matches!(self.decls.get(&a.name), Some(TypeDecl::Struct(d)) if d.fields.iter().any(|f| f.ty.starts_with("option<vec<"))))
        {
            // G6: collections are never type arguments of Option/Result/user declarations
            return Err(terr(
                line,
                col,
                "foreign_owned_type",
                format!("{} cannot be a type argument", tn(a)),
                "keep collections in their own bindings; Vec<T> and HashMap<K, V> are the only places they appear",
            ));
        }
        let ad = &self.arg_decls;
        let look = |n: &str| ad.get(n).map(|k| (*k, Vec::<GType>::new()));
        if !is_value(a, &look) {
            return Err(terr(
                line,
                col,
                "type_argument",
                format!(
                    "{} is not a valid type argument: only i64, bool, Option, Result, structs, enums and type parameters are",
                    tn(a)
                ),
                "arrays, str and () cannot be type arguments",
            ));
        }
        if let Some(tp) = tp {
            if let Some(b) = tp.bound.as_deref().filter(|b| self.traits.is_trait(b)) {
                let ok = match &a.owner {
                    Some(o) => self
                        .trait_params
                        .iter()
                        .any(|((po, pi), pb)| po == o && *pi == a.index && pb == b),
                    None => a.args.is_empty() && self.traits.has_impl(b, &a.name),
                };
                if !ok {
                    return Err(terr(
                        line,
                        col,
                        "trait_bound",
                        format!("{} does not satisfy the bound {} of {}", tn(a), b, tp.name),
                        format!("write `impl {} for {}` if {} is a struct or enum of this program (built-in types cannot implement a trait), or declare the type parameter `: {}`", b, tn(a), tn(a), b),
                    ));
                }
            }
            if tp.bound.as_deref() == Some("Element") && !is_element(a, &self.elem_params) {
                return Err(terr(
                    line,
                    col,
                    "generic_bound",
                    format!(
                        "{} does not satisfy the bound Element of {}",
                        tn(a),
                        tp.name
                    ),
                    "only i64, bool and type parameters declared `: Element` satisfy Element",
                ));
            }
        }
        Ok(())
    }

    /// Steps 1-4 of G3_SPEC 3.4 for a call / literal / constructor written with `targs` (None = no type application)
    /// -> substitution, or None for a non-generic declaration.
    #[allow(clippy::too_many_arguments)]
    fn instantiate(
        &self,
        line: i64,
        col: i64,
        what: &str,
        owner: &str,
        tparams: &[TParam],
        targs: &Option<Vec<GType>>,
    ) -> Res<Option<Mapping>> {
        let targs = match targs {
            None => {
                if !tparams.is_empty() {
                    let last = what.split_whitespace().last().unwrap_or("");
                    return Err(terr(
                        line,
                        col,
                        "type_arity",
                        format!("{} expects {} type argument(s)", what, tparams.len()),
                        // P9b-3: a method's leading type arguments belong to its impl block and are written
                        // after the type (`Box2::<T>::f`, R-6x-1); `Box2::f::<T>` is a parse error there
                        match crate::diagnostic::method_text(last).rsplit_once("::").filter(|_| crate::diagnostic::method_text(last) != last) {
                            Some((ty, f)) => format!(
                                "write the type arguments explicitly where Rust takes them: the impl block's after the type ({}::<T>::{}), the method's own after its name; they are never inferred",
                                ty, f
                            ),
                            _ => format!("write the type arguments explicitly, e.g. {}::<T>; they are never inferred", last),
                        },
                    ));
                }
                return Ok(None);
            }
            Some(t) => t,
        };
        if tparams.is_empty() {
            return Err(terr(
                line,
                col,
                "type_arity",
                format!("{} takes no type arguments", what),
                "remove the `::<...>`",
            ));
        }
        if targs.len() != tparams.len() {
            return Err(terr(
                line,
                col,
                "type_arity",
                format!(
                    "{} expects {} type argument(s), got {}",
                    what,
                    tparams.len(),
                    targs.len()
                ),
                "give exactly one type argument per type parameter",
            ));
        }
        self.reject_handle_args(line, col, targs)?;
        let catalog_collection = what.strip_prefix("function ").filter(|n| {
            !self.funcs.contains_key(*n)
                && (collection_catalog(n) || *n == "map_lookup" && targs[0].is_owned_text())
        });
        if let Some(name) = catalog_collection {
            // R-6e-5 (LG-16): map_contains keys are String or i64 only
            if name == "map_contains" && targs[0] != i64t() && !targs[0].is_owned_text() {
                return Err(terr(
                    line,
                    col,
                    "type_mismatch",
                    "map_contains requires String or i64 keys",
                    "",
                ));
            }
            if name == "vec_extend_from_slice"
                && targs[0] != i64t()
                && targs[0] != boolt()
                && !self.is_struct(&targs[0])
            {
                return Err(terr(
                    line,
                    col,
                    "foreign_owned_type",
                    "vec_extend_from_slice requires i64, bool or record elements",
                    "",
                ));
            }
            let ty = match name {
                "vec_pop_front" | "vec_from_deque" => "vecdeque",
                n if n.starts_with("vec_") => "vec",
                n if n.starts_with("set_") => "hashset",
                _ => "hashmap",
            };
            self.check_type(line, col, &GType::new(ty, targs.clone()))?;
        }
        for (a, tp) in targs.iter().zip(tparams.iter()) {
            if tp.const_limit.is_some() {
                if !a.is_const_arg() {
                    return Err(terr(
                        line,
                        col,
                        "const_type",
                        "expected a const length argument",
                        "",
                    ));
                }
                continue;
            }
            if a.is_const_arg() {
                return Err(terr(
                    line,
                    col,
                    "type_argument",
                    "expected a type argument, found a const length",
                    "",
                ));
            }
            self.check_type(line, col, a)?;
            if catalog_collection.is_none() {
                self.check_arg(line, col, a, Some(tp))?;
            }
            if !catalog_collection.is_some_and(|n| n.starts_with("vec_"))
                || !(self.recursive_vec_element(a)
                    || crate::llvmgen::text_enum(&self.tt, &a.to_key()).is_some())
            {
                let inside = if catalog_collection.is_some() {
                    "coll"
                } else {
                    "arg"
                };
                self.ext_misuse(line, col, a, Some(inside))?;
            }
        }
        match bind_args(owner, tparams.len(), targs) {
            Ok(m) => Ok(Some(m)),
            Err(e) => Err(terr(line, col, "internal", e.to_string(), "")),
        }
    }

    fn resolve_types(&mut self, prog: &Program, napi_states: Option<&[String]>) -> Res<()> {
        for d in &prog.types {
            self.enter(&decl_owner(d.name()), &d.tparams());
            let groups: Vec<&Vec<FieldDecl>> = match d {
                TypeDecl::Struct(s) => vec![&s.fields],
                TypeDecl::Enum(e) => e.variants.iter().map(|v| &v.fields).collect(),
            };
            for fields in groups {
                for f in fields {
                    let ft = GType::from_key(&f.ty);
                    if self.contains_handle(&ft) {
                        return Err(terr(
                            f.line,
                            f.col,
                            "field_type",
                            "a field cannot contain a handle",
                            "",
                        ));
                    }
                    if ft.contains_fixed_str() {
                        return Err(fixed_str_position(f.line, f.col));
                    }
                    if ft.f64_key() {
                        return Err(f64_key(f.line, f.col));
                    }
                    if matches!(d, TypeDecl::Enum(_))
                        && is_narrow(&ft)
                        && !matches!(ft.name.as_str(), "u64" | "usize" | "u32")
                    {
                        // R-6e-33a: each admitted integer payload fits the existing word codec.
                        return Err(small_int_unsupported(f.line, f.col, "non-i64 integer enum payloads other than u32, u64 and usize require P11", "use i64, u32, u64 or usize"));
                    }
                    if !d.tparams().is_empty()
                        && (ft.is_array() || ft == strt() || ft.has_buffer_value())
                    {
                        // G9 A0; R-6e-31: an owned array / Vec payload field stays in non-generic declarations
                        return Err(terr(
                            f.line,
                            f.col,
                            "field_type",
                            format!(
                                "generic type {} cannot have the array/str field {}",
                                d.name(),
                                f.name
                            ),
                            "use a dedicated non-generic declaration",
                        ));
                    }
                    if ft == unitt()
                        || (ft.is_array() && !ft.args.is_empty())
                        || (ft.owner.is_none()
                            && ft.name == "result"
                            && ft.args.len() <= 2
                            && ft.args.first() == Some(&unitt()))
                    {
                        return Err(terr(
                            f.line,
                            f.col,
                            "field_type",
                            format!("field {} cannot have type {}", f.name, tn(&ft)),
                            "fields are i64, bool, Option<i64>, Result<i64> or a user struct/enum",
                        ));
                    }
                    // A native optional child can itself expose an optional record.
                    // This field layout does not make a holder a legal result payload.
                    let nested_option = ft.name == "option"
                        && ft.args.len() == 1
                        && crate::llvmgen::host_record_any(&self.tt, d.name()).is_some()
                        && crate::llvmgen::host_record_any(&self.tt, &ft.args[0].name).is_some_and(
                            |child| {
                                child.fields.iter().any(|field| {
                                    crate::llvmgen::owning_record_option(&self.tt, &field.ty)
                                })
                            },
                        );
                    self.check_type(f.line, f.col, if nested_option { &ft.args[0] } else { &ft })?;
                    let holder_field = self.holder_records.contains(d.name())
                        && !self.holder_records.contains(&ft.name)
                        && self.nested_child_type(&ft);
                    // GAPFIX-19 (LMAPPLAN117-G1): a record the entry classifier lays out natively (direct record
                    // fields, GAPFIX-7b / 16) may hold a nested-collection record as a direct field beside any entry
                    // field form (`Option<usize>`, `Vec<R>`), not only beside the holder-record field set. Still one
                    // level, as for a holder: the child is not itself a holder.
                    let native_holder_field =
                        self.native_holders.contains(d.name()) && self.native_holder_child(&ft);
                    if crate::llvmgen::host_record(&self.tt, d.name()).is_none()
                        && crate::llvmgen::host_field_enum(&self.tt, d.name()).is_none()
                        && !self.state_collection(&ft)
                        && !holder_field
                        && !native_holder_field
                        && !(ft.name == "option"
                            && crate::llvmgen::host_record_any(&self.tt, d.name()).is_some())
                        && self.depends_on_nested_record(&ft)
                    {
                        return Err(terr(
                            f.line,
                            f.col,
                            "foreign_owned_type",
                            "a record with nested collection fields cannot be a direct field",
                            "",
                        ));
                    }
                    let nested_field = matches!(d, TypeDecl::Struct(_))
                        && crate::gtype::key_is_nested_collection_field(&f.ty);
                    if matches!(d, TypeDecl::Enum(_))
                        && f.ty != "option<string>"
                        && (ft.has_owned_value()
                        // R-6e-31g: nor an Option over a plain collection struct
                        // (SD-LANG-11: at any depth, e.g. `Option<W>` with `struct W { p: P }`)
                        || matches!((ft.name.as_str(), ft.args.as_slice()), ("option", [x]) if x.owner.is_none()
                            && (self.plain_collection_struct(x) || self.owned_aggregate(x) && self.struct_holds_owned(x, 0)
                                || matches!(self.decls.get(&x.name), Some(TypeDecl::Struct(sd)) if sd.fields.iter().any(|sf| {
                                    let st = GType::from_key(&sf.ty);
                                    st.is_array() || st == strt() || st.contains_collection() || st.owns_string()
                                })))))
                    {
                        // R-6e-29: other owned sums stay rejected
                        return Err(terr(
                            f.line,
                            f.col,
                            "foreign_owned_type",
                            format!(
                                "field {} cannot have the type {} in an enum payload",
                                f.name,
                                tn(&ft)
                            ),
                            "use a struct field or a String payload",
                        ));
                    }
                    if ft.contains_collection()
                        // GAPFIX-29 (LMAPPLAN177-G1): an enum payload may be a `Vec<E>` of a value enum too
                        && !(d.tparams().is_empty() && ((crate::gtype::key_is_owned_field(&f.ty, &self.tt)
                            && !crate::gtype::key_is_nested_collection_field(&f.ty) || nested_field || f.ty == "vec<string>")
                            || (crate::llvmgen::host_enum(&self.tt, d.name()).is_some() || crate::llvmgen::host_tuple(&self.tt, d.name()).is_some()) && crate::llvmgen::host_vec_struct(&self.tt, &f.ty).is_some()
                            || crate::llvmgen::host_record(&self.tt, d.name()).is_some()
                            || matches!(d, TypeDecl::Struct(_)) && self.state_collection(&ft)
                            || matches!(d, TypeDecl::Enum(_)) && ft.name == "vec" && !self.vec_scc_edge(d.name(), &ft)
                                && ft.args.first().is_some_and(|e| self.collection_aggregate(e))
                            || self.vec_scc_edge(d.name(), &ft)))
                    {
                        if matches!(ft.name.as_str(), "vec" | "vecdeque" | "hashmap") {
                            if let Some(payload) = ft
                                .args
                                .last()
                                .filter(|ty| is_value(ty, &|n| self.value_decl(n)))
                            {
                                self.ext_misuse(f.line, f.col, payload, Some("coll"))?;
                            }
                        }
                        return Err(terr(
                            f.line,
                            f.col,
                            "foreign_owned_type",
                            format!("field {} cannot have the collection type {}{}", f.name, tn(&ft), self.collection_cause(&ft)),
                            "only non-generic declarations may have Vec<i64>, Vec<bool> or String fields",
                        ));
                    }
                }
            }
        }
        if !self.handles.is_empty() {
            self.check_handle_signatures(prog, napi_states)?;
        }
        for (i, f) in prog.functions.iter().enumerate() {
            self.enter(&fn_owner(&f.name), &f.tparams);
            for p in &f.params {
                if p.ty == "vec<option<string>>"
                    && (p.take || p.mode_pos.is_some())
                    && self.host_entry.get(i) == Some(&true)
                {
                    self.collection_payload(
                        f.line,
                        f.col,
                        &GType::from_key("option<string>"),
                        "a Vec element",
                    )?;
                }
                if !p.borrowed_keys {
                    self.check_type(f.line, f.col, &GType::from_key(&p.ty))?;
                }
            }
            if !(f.borrowed_result && crate::borrowed::table_type(&f.ret)) {
                let ret = GType::from_key(&f.ret);
                self.entry_owned_sum = self.host_entry.get(i) == Some(&true)
                    && (ret.is_entry_vec_result() || self.entry_record_payload(&ret).is_some());
                self.cur_ret = ret.clone();
                self.check_type(f.line, f.col, &ret)?;
                self.entry_owned_sum = false;
            }
        }
        Ok(())
    }

    // ---- G9 A0: type graph, inhabitance, extended types ----
    /// A declared user type written without type arguments.
    fn is_plain_nominal(&self, ty: &GType) -> bool {
        ty.owner.is_none()
            && ty.args.is_empty()
            && self.decls.contains_key(&ty.name)
            && !crate::typeinfo::is_builtin_type_name(&ty.name)
    }

    /// R-6e-3/20: a matched enum or recursive element stays borrowed from its vector.
    fn rec_vec_get<'e>(&self, e: &'e Expr) -> Option<&'e Call> {
        match e {
            Expr::Call(call)
                if call.name == "vec_get"
                    && !self.funcs.contains_key(&call.name)
                    && call.ty.as_deref().is_some_and(|ty| {
                        let t = GType::from_key(ty);
                        self.recursive_vec_element(&t) || self.owned_element_enum(&t)
                    }) =>
            {
                Some(call)
            }
            _ => None,
        }
    }

    fn recursive_vec_element(&self, ty: &GType) -> bool {
        self.is_plain_nominal(ty) && self.recursive_vec_elements.contains(&ty.name)
    }

    fn vec_scc_edge(&self, owner: &str, ty: &GType) -> bool {
        ty.name == "vec"
            && ty.args.first().is_some_and(|elem| {
                self.is_plain_nominal(elem)
                    && self
                        .type_sccs
                        .iter()
                        .any(|scc| scc.iter().any(|n| n == owner) && scc.contains(&elem.name))
            })
    }

    fn type_graph(&mut self, types: &[TypeDecl]) -> Res<()> {
        let mut index: HashMap<&str, usize> = HashMap::new();
        for (i, d) in types.iter().enumerate() {
            index.entry(d.name()).or_insert(i);
        }
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); types.len()];
        for (i, d) in types.iter().enumerate() {
            for (_, fd) in decl_fields(d) {
                // G3: nested type arguments count
                for n in dependencies(&GType::from_key(&fd.ty)) {
                    if let Some(&j) = index.get(n.as_str()) {
                        if !adj[i].contains(&j) {
                            adj[i].push(j);
                        }
                    }
                }
            }
        }
        for comp in sccs(types.len(), &adj) {
            if !(comp.len() > 1 || adj[comp[0]].contains(&comp[0])) {
                continue;
            }
            let names: Vec<String> = comp.iter().map(|&i| types[i].name().to_string()).collect();
            let members: HashSet<&str> = names.iter().map(|n| n.as_str()).collect();
            self.type_sccs.push(names.clone());
            // (a) generic declarations cannot be recursive
            for &i in &comp {
                let d = &types[i];
                if !d.tparams().is_empty() {
                    let cyc: Vec<&str> = cycle_through(i, &adj, &comp)
                        .iter()
                        .map(|&k| types[k].name())
                        .collect();
                    return Err(terr(
                        d.line(),
                        d.col(),
                        "recursive_generic_type",
                        format!("generic type {} cannot be recursive (cycle: {})", d.name(), cyc.join(" -> ")),
                        "recursive types must be non-generic; write a dedicated enum for the element type",
                    ));
                }
            }
            // (b) intra-SCC fields are direct boxed fields or unboxed Vec edges
            for &i in &comp {
                let d = &types[i];
                for (vname, fd) in decl_fields(d) {
                    let ft = GType::from_key(&fd.ty);
                    if !dependencies(&ft)
                        .iter()
                        .any(|n| members.contains(n.as_str()))
                    {
                        continue;
                    }
                    if self.vec_scc_edge(d.name(), &ft) {
                        self.recursive_vec_elements.insert(ft.args[0].name.clone());
                        continue;
                    }
                    if !(self.is_plain_nominal(&ft) && members.contains(ft.name.as_str())) {
                        return Err(terr(
                            fd.line,
                            fd.col,
                            "recursive_type",
                            format!("recursive field {} must have the type itself, not hide it inside {}", fd.name, tn(&ft)),
                            "use a direct field of a dedicated non-generic type",
                        ));
                    }
                    self.boxed.push(field_label(d.name(), vname, &fd.name));
                    self.boxed_decls
                        .insert((d.name().to_string(), vname.map(|v| v.to_string())));
                }
            }
        }
        Ok(())
    }

    fn inhabitance(&self, types: &[TypeDecl]) -> Res<()> {
        let mut marked: HashSet<String> = HashSet::new();
        // worklist: per struct / per variant count of fields whose type is not yet inhabited
        let mut counts: Vec<Vec<usize>> = Vec::with_capacity(types.len());
        let mut rev: HashMap<String, Vec<(usize, usize)>> = HashMap::new(); // type name -> (decl, unit), one per dependent field
        let mut queue: Vec<usize> = Vec::new();
        for (i, d) in types.iter().enumerate() {
            let units: Vec<&Vec<FieldDecl>> = match d {
                TypeDecl::Struct(s) => vec![&s.fields],
                TypeDecl::Enum(e) => e.variants.iter().map(|v| &v.fields).collect(),
            };
            let mut cs: Vec<usize> = Vec::with_capacity(units.len());
            for (u, fields) in units.iter().enumerate() {
                let mut c = 0usize;
                for fd in fields.iter() {
                    let t = GType::from_key(&fd.ty);
                    if self.is_plain_nominal(&t) {
                        c += 1;
                        rev.entry(t.name.clone()).or_default().push((i, u));
                    }
                }
                cs.push(c);
            }
            if cs.iter().any(|&c| c == 0) {
                queue.push(i);
            }
            counts.push(cs);
        }
        while let Some(i) = queue.pop() {
            let name = types[i].name();
            if marked.contains(name) {
                continue;
            }
            marked.insert(name.to_string());
            if let Some(deps) = rev.get(name) {
                for &(j, u) in deps {
                    counts[j][u] -= 1;
                    if counts[j][u] == 0 && !marked.contains(types[j].name()) {
                        queue.push(j);
                    }
                }
            }
        }
        for d in types {
            if marked.contains(d.name()) {
                continue;
            }
            let mut path: Vec<String> = vec![d.name().to_string()];
            let mut cur: &TypeDecl = d;
            loop {
                let mut nxt: Option<String> = None;
                for (_, fd) in decl_fields(cur) {
                    let t = GType::from_key(&fd.ty);
                    if self.is_plain_nominal(&t) && !marked.contains(&t.name) {
                        nxt = Some(t.name.clone());
                        break;
                    }
                }
                let nxt = match nxt {
                    Some(n) => n,
                    None => break,
                };
                path.push(nxt.clone());
                if path.iter().position(|p| *p == nxt) != Some(path.len() - 1) {
                    break;
                }
                cur = match self.decls.get(&nxt) {
                    Some(c) => c,
                    None => break,
                };
            }
            return Err(terr(
                d.line(),
                d.col(),
                "recursive_type",
                format!("recursive type has no finite value: {}", path.join(" -> ")),
                "add a variant without recursive fields (a base case such as `Empty`)",
            ));
        }
        Ok(())
    }

    /// extended = recursive, or with a buffer field, or with a field mentioning an extended declaration;
    /// buffered = with a buffer field directly or through nested declarations.
    fn compute_extended(&mut self, types: &[TypeDecl]) {
        let rec: HashSet<String> = self
            .type_sccs
            .iter()
            .flat_map(|names| names.iter().cloned())
            .collect();
        let mut direct: HashSet<String> = HashSet::new();
        for d in types {
            if decl_fields(d).iter().any(|(_, fd)| {
                let t = GType::from_key(&fd.ty);
                // R-6e-29: an Option<String> field owns its String, so the record is not Copy
                t.is_array() || t == strt() || t.is_collection() || t.has_owned_value()
            }) {
                direct.insert(d.name().to_string());
            }
        }
        let mut ext: HashSet<String> = rec.union(&direct).cloned().collect();
        // R-6d-4: a host record is not `Copy`/`Eq` (only Clone, Debug, PartialEq are required) and is lent as `&T`
        for d in types {
            if let TypeDecl::Struct(sd) = d {
                if sd.host.is_some() || sd.sealed {
                    ext.insert(sd.name.clone());
                }
            }
        }
        // P7-1 B: an inline `[T; N]` field makes `==` unsound in proofs (Buf compares the whole SMT array), so a
        // struct holding one is buffered for `==` without becoming extended
        let mut buf: HashSet<String> = direct.clone();
        for d in types {
            if decl_fields(d).iter().any(|(_, fd)| {
                let t = GType::from_key(&fd.ty);
                t.is_fixed() || t.args.iter().any(|a| a.is_fixed())
            }) {
                buf.insert(d.name().to_string());
            }
        }
        // reverse dependency edges built once: mentioned name -> declaration names mentioning it
        let mut rev: HashMap<String, Vec<String>> = HashMap::new();
        for d in types {
            let mut mentioned: HashSet<String> = HashSet::new();
            for (_, fd) in decl_fields(d) {
                mentioned.extend(dependencies(&GType::from_key(&fd.ty)));
            }
            for n in mentioned {
                rev.entry(n).or_default().push(d.name().to_string());
            }
        }
        let mut fl: HashSet<String> = HashSet::new();
        for d in types {
            if decl_fields(d)
                .iter()
                .any(|(_, fd)| GType::from_key(&fd.ty).mentions_f64())
            {
                fl.insert(d.name().to_string());
            }
        }
        for marked in [&mut ext, &mut buf, &mut fl] {
            let mut queue: Vec<String> = marked.iter().cloned().collect();
            while let Some(n) = queue.pop() {
                if let Some(ms) = rev.get(&n) {
                    for m in ms {
                        if marked.insert(m.clone()) {
                            queue.push(m.clone());
                        }
                    }
                }
            }
        }
        self.extended = ext;
        self.buffered = buf;
        self.floated = fl;
    }

    /// P18a-2: `t` holds an f64 somewhere (itself, a type argument or a declaration's field)
    fn holds_f64(&self, t: &GType) -> bool {
        is_f64(t)
            || (t.owner.is_none() && self.floated.contains(&t.name))
            || t.args.iter().any(|a| self.holds_f64(a))
    }

    fn is_extended(&self, ty: &GType) -> bool {
        ty.owner.is_none() && ty.args.is_empty() && self.extended.contains(&ty.name)
    }

    /// An extended type may not be a type argument (type_argument) or a G6 collection payload (foreign_owned_type).
    /// SD-LANG-11: the struct ty holds, at any depth of struct / Option fields, a String, an array or a collection.
    /// A chain of distinct structs is at most the number of declarations long, so that bound only cuts a cycle.
    fn struct_holds_owned(&self, ty: &GType, depth: usize) -> bool {
        depth <= self.decls.len()
            && matches!(self.decls.get(&ty.name), Some(TypeDecl::Struct(d)) if d.fields.iter().any(|f| {
                let t = GType::from_key(&f.ty);
                t.is_array() || t == strt() || t.contains_collection() || t.owns_string() || t.has_owned_value()
                    || self.struct_holds_owned(&t, depth + 1)
                    || matches!((t.name.as_str(), t.args.as_slice()), ("option", [p]) if self.struct_holds_owned(p, depth + 1))
            }))
    }

    // R-6e-3: expand internal Vec elements and map values, not entry layouts or deque types.
    fn collection_aggregate(&self, ty: &GType) -> bool {
        self.owned_aggregate(ty) || self.owned_element_enum(ty)
    }

    fn owned_element_enum(&self, ty: &GType) -> bool {
        if ty.owner.is_some()
            || !ty.args.is_empty()
            || !matches!(self.decls.get(&ty.name), Some(TypeDecl::Enum(_)))
        {
            return false;
        }
        self.element_enum_memo(ty, &mut HashMap::new())
    }

    // Field validation runs before compute_extended. Require an actual owned payload even on this first pass.
    fn element_enum_memo(&self, ty: &GType, memo: &mut HashMap<String, bool>) -> bool {
        if ty.owner.is_some() || !ty.args.is_empty() {
            return false;
        }
        if let Some(&ok) = memo.get(&ty.name) {
            return ok;
        }
        let ok = matches!(self.decls.get(&ty.name), Some(TypeDecl::Enum(d))
        if d.tparams.is_empty() && !d.borrowing && !self.type_sccs.iter().any(|s| s.contains(&ty.name))
        && d.variants.iter().flat_map(|v| &v.fields).any(|f| {
            let t = GType::from_key(&f.ty);
            t.contains_collection() || t.is_array() || t.has_buffer_value()
        })
        && d.variants.iter().flat_map(|v| &v.fields).all(|f| {
            let t = GType::from_key(&f.ty);
            !f.borrowed && (crate::gtype::key_is_owned_field(&f.ty, &self.tt)
                || matches!(f.ty.as_str(), "array" | "array_u8" | "array_u16")
                || matches!((t.name.as_str(), t.args.as_slice()), ("vec", [e]) if self.owned_aggregate(e) || self.element_enum_memo(e, memo))
                || !t.contains_collection() && !t.is_array() && t != strt() && !t.has_owned_value()
                    && dependencies(&t).iter().all(|n| !self.extended.contains(n)))
        }));
        memo.insert(ty.name.clone(), ok);
        ok
    }

    fn owned_aggregate(&self, ty: &GType) -> bool {
        ty.owner.is_none()
            && ty.args.is_empty()
            && (self.struct_decl(&ty.name).is_some_and(|s| s.sealed)
                || self.holder_records.contains(&ty.name)
                || crate::llvmgen::host_record_result(&self.tt, &ty.name).is_some()
                    && (!crate::llvmgen::nested_owning_record(&self.tt, &ty.name)
                        || crate::llvmgen::host_vec_struct(&self.tt, &format!("vec<{}>", ty.name))
                            .is_some())
                || matches!(self.decls.get(&ty.name), Some(TypeDecl::Struct(d))
                if d.tparams.is_empty() && !self.type_sccs.iter().any(|s| s.contains(&ty.name))
                    && d.fields.iter().all(|f| {
                        let t = GType::from_key(&f.ty);
                        crate::gtype::key_is_owned_field(&f.ty, &self.tt)
                            || matches!(f.ty.as_str(), "array" | "array_u8" | "array_u16")
                            || self.collection_records.borrow().contains(&ty.name) && self.record_map_field(&t)
                            || (!t.contains_collection() && !t.is_array() && t != strt()
                                && dependencies(&t).iter().all(|n| !self.extended.contains(n)))
                            // GAPFIX-29 (LMAPPLAN169-G2): a plain owned enum field (`Project(id: String)`)
                            || self.plain_owned_enum(&t)
                    })))
    }

    /// SD-LANG 5 (R-6e-12c): a plain non-generic, non-recursive, non-host struct that holds collections (extended)
    /// Each field is an owned-aggregate field, a plain value, a `Vec<E>` / `VecDeque<E>` of an i64, bool or owned
    /// aggregate element, or another such struct; `[bool]` / `str` fields stay out (R-6e-12, R-6e-6).
    fn plain_collection_struct(&self, ty: &GType) -> bool {
        self.is_extended(ty)
            && !self.type_sccs.iter().any(|s| s.contains(&ty.name))
            && matches!(self.decls.get(&ty.name), Some(TypeDecl::Struct(d)) if d.tparams.is_empty() && d.host.is_none()
            && d.fields.iter().all(|f| {
                let t = GType::from_key(&f.ty);
                crate::gtype::key_is_owned_field(&f.ty, &self.tt)
                    || matches!(f.ty.as_str(), "array" | "array_u8" | "array_u16")
                    || (!t.contains_collection() && !t.is_array() && t != strt()
                        && dependencies(&t).iter().all(|n| !self.extended.contains(n)))
                    || matches!((t.name.as_str(), t.args.as_slice()), ("vec" | "vecdeque", [e])
                        if *e == i64t() || *e == boolt() || self.owned_aggregate(e))
                    || t.string_record_map_value().is_some_and(|v| self.owned_aggregate(v))
                    || self.owned_aggregate(&t) || self.plain_collection_struct(&t)
                    // GAPFIX-29 (LMAPPLAN181-G2): a field of a plain owned enum (`Text(value: String)`)
                    || self.plain_owned_enum(&t)
                    // An optional owned record or enum is itself an owned field.
                    || matches!((t.name.as_str(), t.args.as_slice()), ("option", [p])
                        if self.plain_collection_struct(p) || self.plain_owned_enum(p))
            }))
    }

    /// GAPFIX-16 (LMAPPLAN108-G1 `Option<E>` half): a plain non-generic, non-recursive enum whose payload fields are
    /// owned-aggregate fields (`String`, ..) or plain values; like R-6e-31g it is an Option payload only directly.
    fn plain_owned_enum(&self, ty: &GType) -> bool {
        self.plain_owned_enum_memo(ty, &mut HashMap::new())
    }

    /// GAPFIX-34 audit #5: `plain_owned_enum` with one verdict per enum name, so shared nested payload enums are
    /// judged once (linear, not exponential, in the nesting depth)
    fn plain_owned_enum_memo(&self, ty: &GType, memo: &mut HashMap<String, bool>) -> bool {
        if let Some(&v) = memo.get(&ty.to_key()) {
            return v;
        }
        let v = ty.owner.is_none()
            && ty.args.is_empty()
            && !self.type_sccs.iter().any(|s| s.contains(&ty.name))
            && matches!(self.decls.get(&ty.name), Some(TypeDecl::Enum(d)) if d.tparams.is_empty()
            && d.variants.iter().flat_map(|v| &v.fields).all(|f| {
                let t = GType::from_key(&f.ty);
                !f.borrowed && (crate::gtype::key_is_owned_field(&f.ty, &self.tt)
                    || !t.contains_collection() && !t.is_array() && t != strt() && !t.has_owned_value()
                        && dependencies(&t).iter().all(|n| !self.extended.contains(n))
                    // GAPFIX-34 (LMAPPLAN198-G1): a payload field that is itself such an enum (`Ai(s: String,
                    // root: Root)` with `Root { Remote(id: String) }`); type_sccs above rules out recursion
                    || t.is_user_type() && t.name != ty.name && self.plain_owned_enum_memo(&t, memo))
            }));
        memo.insert(ty.to_key(), v);
        v
    }

    fn record_map_field(&self, ty: &GType) -> bool {
        let Some(value) = ty.string_record_map_value() else {
            return false;
        };
        matches!(self.decls.get(&value.name), Some(TypeDecl::Struct(d))
        if d.tparams.is_empty() && d.fields.iter().all(|f| {
            f.ty == "string" || is_value(&GType::from_key(&f.ty), &|n| self.value_decl(n))
        }))
    }

    fn compute_holder_records(&mut self) {
        self.nested_records = self
            .decls
            .iter()
            .filter_map(|(name, decl)| {
                let TypeDecl::Struct(d) = decl else {
                    return None;
                };
                d.fields
                    .iter()
                    .any(|f| {
                        crate::gtype::key_is_nested_collection_field(&f.ty)
                            || self.collection_records.borrow().contains(name)
                                && self.record_map_field(&GType::from_key(&f.ty))
                    })
                    .then(|| name.clone())
            })
            .collect();
        self.holder_records = self
            .decls
            .iter()
            .filter_map(|(name, decl)| {
                let TypeDecl::Struct(d) = decl else {
                    return None;
                };
                (d.tparams.is_empty()
                    && !self.nested_records.contains(name)
                    && d.fields
                        .iter()
                        .any(|f| self.nested_child_type(&GType::from_key(&f.ty)))
                    && d.fields.iter().all(|f| {
                        let ty = GType::from_key(&f.ty);
                        self.nested_child_type(&ty)
                            || crate::gtype::key_is_owned_field(&f.ty, &self.tt)
                            || matches!(f.ty.as_str(), "array" | "array_u8" | "array_u16")
                            || is_value(&ty, &|n| self.value_decl(n))
                    }))
                .then(|| name.clone())
            })
            .collect();
        self.nested_records
            .extend(self.holder_records.iter().cloned());
    }

    /// GAPFIX-19 (LMAPPLAN117-G1): a non-generic record that holds a
    /// nested-collection record (not a holder) as a direct field, and that the entry classifier lays out natively
    /// (`host_record_any`: `Option<usize>`, `Vec<R>`, .. beside it), is a holder record like the R-6e-6 ones, so every
    /// holder rule (no deeper nesting, no `Option` / `Result` payload, map keys) applies to it. Needs the type table.
    fn add_native_holders(&mut self) {
        self.native_holders = self
            .decls
            .iter()
            .filter_map(|(name, decl)| {
                let TypeDecl::Struct(d) = decl else {
                    return None;
                };
                (d.tparams.is_empty()
                    && !self.holder_records.contains(name)
                    && d.fields
                        .iter()
                        .any(|f| self.native_holder_child(&GType::from_key(&f.ty)))
                    && crate::llvmgen::host_record_any(&self.tt, name).is_some())
                .then(|| name.clone())
            })
            .collect();
        self.holder_records
            .extend(self.native_holders.iter().cloned());
        self.nested_records
            .extend(self.native_holders.iter().cloned());
    }

    fn native_holder_child(&self, ty: &GType) -> bool {
        let child = match (ty.name.as_str(), ty.args.as_slice()) {
            ("option", [payload]) if ty.owner.is_none() => payload,
            _ => ty,
        };
        child.owner.is_none()
            && child.args.is_empty()
            && self.nested_records.contains(&child.name)
            && !self.holder_records.contains(&child.name)
    }

    fn nested_child_type(&self, ty: &GType) -> bool {
        ty.owner.is_none()
            && ty.args.is_empty()
            && self.nested_records.contains(&ty.name)
            && matches!(self.decls.get(&ty.name), Some(TypeDecl::Struct(d))
            if d.tparams.is_empty() && d.fields.iter().all(|f| {
                let ft = GType::from_key(&f.ty);
                crate::gtype::key_is_owned_field(&f.ty, &self.tt)
                    || matches!(f.ty.as_str(), "array" | "array_u8" | "array_u16")
                    || self.collection_records.borrow().contains(&ty.name) && self.record_map_field(&ft)
                    || is_value(&ft, &|n| self.value_decl(n))
            }))
    }

    fn depends_on_nested_record(&self, ty: &GType) -> bool {
        dependencies(ty)
            .iter()
            .any(|name| self.nested_records.contains(name))
    }

    fn check_deque_element(&self, line: i64, col: i64, elem: &GType) -> Res<()> {
        if !self.owned_aggregate(elem) || self.is_zero_sized_struct(elem) {
            return Err(terr(
                line,
                col,
                "foreign_owned_type",
                "VecDeque requires an owned aggregate element with data",
                "",
            ));
        }
        Ok(())
    }

    fn state_collection(&self, ty: &GType) -> bool {
        match (ty.name.as_str(), ty.args.as_slice()) {
            ("hashset", [k]) => *k == i64t() || k.to_key() == "string",
            ("vecdeque", [v]) => self.owned_aggregate(v),
            ("vec", [v]) => self.collection_aggregate(v) || self.recursive_vec_element(v),
            ("hashmap", [k, v, ..]) => {
                (*k == i64t() || k.is_owned_text())
                    && (self.collection_aggregate(v) || text_value(v))
            }
            _ => false,
        }
    }

    fn is_zero_sized_struct(&self, ty: &GType) -> bool {
        ty.owner.is_none()
            && matches!(self.decls.get(&ty.name), Some(TypeDecl::Struct(d))
            if !self.type_sccs.iter().any(|s| s.contains(&ty.name))
                && self.bind_decl_args(ty).is_ok_and(|m| d.fields.iter().all(|f| {
                    self.is_zero_sized_struct(&substitute(&GType::from_key(&f.ty), &m))
                })))
    }

    fn ext_misuse(&self, line: i64, col: i64, ty: &GType, inside: Option<&str>) -> Res<()> {
        if ty.owner.is_some() {
            return Ok(());
        }
        if ty.is_collection() {
            for a in &ty.args {
                if ty.name != "vec"
                    || !(self.recursive_vec_element(a)
                        || crate::llvmgen::text_enum(&self.tt, &a.to_key()).is_some())
                {
                    self.ext_misuse(line, col, a, Some("coll"))?;
                }
            }
            return Ok(());
        }
        if inside == Some("coll") {
            if self.is_zero_sized_struct(ty) {
                let name = tn(ty);
                return Err(terr(
                    line,
                    col,
                    "foreign_owned_type",
                    format!("{name} has no data and cannot be a Vec or HashMap element"),
                    format!("give {name} a field"),
                ));
            }
            if self.collection_aggregate(ty) {
                return Ok(());
            }
        }
        if self.extended.contains(&ty.name)
            && ty.args.is_empty()
            && self.decls.contains_key(&ty.name)
        {
            if matches!(inside, Some("coll" | "coll_nested")) {
                return Err(terr(
                    line,
                    col,
                    "foreign_owned_type",
                    format!(
                        "{} cannot be a Vec or HashMap element: {}",
                        tn(ty),
                        self.element_refusal(ty)
                    ),
                    "keep extended values in their own bindings",
                ));
            }
            if inside == Some("arg") && self.plain_collection_struct(ty) {
                // SD-LANG-11 (19.21 O4): an owned record is an Option payload only directly (R-6e-31g)
                let name = tn(ty);
                return Err(terr(
                    line,
                    col,
                    "type_argument",
                    format!(
                        "{name} holds an owned value: it is a type argument only as the payload of an Option<{name}> local, field, parameter or return type (R-6e-31g), not inside another type argument or payload"
                    ),
                    format!("keep the Option<{name}> in its own binding or field, or use a dedicated non-generic enum"),
                ));
            }
            if inside == Some("arg") {
                return Err(terr(
                    line,
                    col,
                    "type_argument",
                    format!(
                        "{} cannot be a type argument or an Option/Result payload: {}",
                        tn(ty),
                        self.element_refusal(ty)
                    ),
                    "use a dedicated non-generic enum instead",
                ));
            }
            return Ok(());
        }
        let next = if matches!(inside, Some("coll" | "coll_nested")) {
            "coll_nested"
        } else {
            "arg"
        };
        for a in &ty.args {
            // R-6e-31g: an Option payload may be a plain collection struct (owned fields only, no views)
            if ty.name == "option"
                && inside.is_none()
                && (self.struct_decl(&a.name).is_some_and(|s| s.host.is_some())
                    || self.plain_collection_struct(a)
                    || self.plain_owned_enum(a))
            {
                continue;
            }
            self.ext_misuse(line, col, a, Some(next))?;
        }
        Ok(())
    }

    fn check_extended_uses(&self, prog: &Program) -> Res<()> {
        for d in &prog.types {
            for (_, fd) in decl_fields(d) {
                let ft = GType::from_key(&fd.ty);
                if !d.tparams().is_empty() {
                    let hit: Vec<String> = dependencies(&ft)
                        .into_iter()
                        .filter(|n| self.extended.contains(n))
                        .collect();
                    if let Some(first) = hit.first() {
                        return Err(terr(
                            fd.line,
                            fd.col,
                            "field_type",
                            format!(
                                "generic type {} cannot have the field {} of the extended type {}",
                                d.name(),
                                fd.name,
                                first
                            ),
                            "use a dedicated non-generic declaration",
                        ));
                    }
                }
                if matches!(d, TypeDecl::Struct(_))
                    && ft.is_collection()
                    && crate::llvmgen::host_record(&self.tt, d.name()).is_none()
                    && !crate::gtype::key_is_owned_field(&fd.ty, &self.tt)
                    && !self.state_collection(&ft)
                {
                    return Err(terr(
                        fd.line,
                        fd.col,
                        "foreign_owned_type",
                        format!(
                            "field {} cannot have the collection type {}{}",
                            fd.name,
                            tn(&ft),
                            self.collection_cause(&ft)
                        ),
                        "",
                    ));
                }
                let entry_enum_option = crate::llvmgen::host_option_payload(&fd.ty)
                    .is_some_and(|t| crate::llvmgen::host_enum(&self.tt, t).is_some())
                    && crate::llvmgen::host_record_any(&self.tt, d.name()).is_some();
                if !entry_enum_option && crate::llvmgen::host_record(&self.tt, d.name()).is_none() {
                    self.ext_misuse(fd.line, fd.col, &ft, None)?;
                }
            }
        }
        for (i, f) in prog.functions.iter().enumerate() {
            for p in &f.params {
                self.ext_misuse(f.line, f.col, &GType::from_key(&p.ty), None)?;
            }
            let ret = GType::from_key(&f.ret);
            if !(self.host_entry.get(i) == Some(&true) && self.entry_record_payload(&ret).is_some())
            {
                self.ext_misuse(f.line, f.col, &ret, None)?;
            }
        }
        Ok(())
    }

    /// Inout parameters are scalars, arrays, non-generic structs or supported collections.
    fn check_modes(&self, prog: &Program) -> Res<()> {
        for f in prog.functions.iter() {
            if GType::from_key(&f.ret).contains_fixed_str() {
                return Err(fixed_str_position(f.line, f.col));
            }
            for p in &f.params {
                let ty = GType::from_key(&p.ty);
                if ty.contains_fixed_str()
                    && (!ty.is_fixed_str() || p.take || p.mode_pos.is_some() || f.foreign.is_some())
                {
                    return Err(fixed_str_position(f.line, f.col));
                }
                if let Some((ml, mc)) = p.mode_pos {
                    let pt = GType::from_key(&p.ty);
                    let map = pt.owner.is_none() && pt.name == "hashmap" && !u16_key_map(&pt);
                    let trait_parameter = pt.owner.as_deref()
                        == Some(format!("fn:{}", f.name).as_str())
                        && f.tparams
                            .get(pt.index)
                            .and_then(|t| t.bound.as_deref())
                            .is_some_and(|bound| {
                                self.traits.traits.iter().any(|tr| {
                                    tr.name == bound
                                        && tr.methods.iter().any(|m| m.recv == Receiver::Inout)
                                })
                            });
                    if !trait_parameter
                        && pt.int_width().is_none()
                        && pt != boolt()
                        && !pt.is_array()
                        && !pt.is_fixed()
                        && !pt.is_vector()
                        && pt.name != "hashset"
                        && !map
                        && !crate::llvmgen::option_state(&self.tt, p)
                        && !(pt.owner.is_none() && pt.to_key() == "string")
                        && !(pt.args.is_empty()
                            && matches!(self.decls.get(&pt.name), Some(TypeDecl::Struct(_))))
                    {
                        return Err(terr(
                            ml,
                            mc,
                            "inout_type",
                            format!(
                                "inout parameter {} cannot have the type {}",
                                p.name,
                                tn(&pt)
                            ),
                            "use a scalar, an array, a String, a non-generic struct, or a vector or an owned map with scalar or String keys, or remove inout",
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    fn entry_record_payload<'a>(&self, ty: &'a GType) -> Option<&'a GType> {
        let payload = ty.args.first()?;
        // GAPFIX-13 (LMAPPLAN104-G1): the error of an entry `Result<R, E>` may also be a fieldless enum (one tag
        // word, like the `i64` error)
        let fieldless_error = |e: &GType| {
            e.owner.is_none()
                && e.args.is_empty()
                && matches!(self.decls.get(&e.name), Some(TypeDecl::Enum(d)) if d.tparams.is_empty()
                && d.variants.iter().all(|v| v.fields.is_empty()))
        };
        ((ty.name == "option"
            || ty.name == "result" && ty.result_error().is_none_or(fieldless_error))
            && !self.holder_records.contains(&payload.name)
            && !crate::gtype::is_tuple_name(&payload.name)
            && self.is_result_record(payload)
            && !crate::llvmgen::nested_owning_record(&self.tt, &payload.name))
        .then_some(payload)
    }

    fn is_result_record(&self, ty: &GType) -> bool {
        self.result_record(ty, true)
    }

    /// R-6f-3 record result; `strings` also admits the R-6f-16 `String` / `Option<String>` fields (entry results only,
    /// not R-6f-3 enum payloads).
    fn result_record(&self, ty: &GType, strings: bool) -> bool {
        let Some(TypeDecl::Struct(d)) = self.decls.get(&ty.name) else {
            return false;
        };
        if ty.owner.is_some() || !ty.args.is_empty() || !d.tparams.is_empty() {
            return false;
        }
        if d.sealed {
            return strings;
        }
        if strings && crate::llvmgen::host_record_result(&self.tt, &ty.name).is_some() {
            return true;
        }
        // R-6f-16 (LMAPAH-G1): an owned `String` or `Option<String>` field also makes a result record
        // tuples are synthetic structs too; R-6f-16 widens declared struct fields only
        let strings = strings && crate::gtype::tuple_components(&ty.name).is_none();
        let string_field =
            |key: &str| strings && matches!(key, "string" | "option<string>" | "array_u8");
        d.fields.iter().any(|f| GType::from_key(&f.ty).is_collection() || string_field(&f.ty))
            && d.fields.iter().all(|f| {
                if crate::gtype::key_is_field_vec(&f.ty) || f.ty == "vec<string>" || string_field(&f.ty) {
                    return true;
                }
                let ft = GType::from_key(&f.ty);
                if let ("vec" | "vecdeque", [element]) = (ft.name.as_str(), ft.args.as_slice()) {
                    if ft.owner.is_none() {
                        return self.owned_aggregate(element)
                            && matches!(self.decls.get(&element.name), Some(TypeDecl::Struct(d))
                                if d.fields.iter().all(|f| {
                                    !crate::gtype::key_is_nested_collection_field(&f.ty)
                                        && (crate::gtype::key_is_owned_field(&f.ty, &self.tt)
                                            || is_value(&GType::from_key(&f.ty), &|n| self.value_decl(n)))
                                }));
                    }
                }
                !ft.contains_collection() && !ft.is_array() && ft != strt()
                    && dependencies(&ft).iter().all(|n| !self.extended.contains(n))
            })
    }

    fn is_result_enum(&self, ty: &GType) -> bool {
        let Some(TypeDecl::Enum(d)) = self.decls.get(&ty.name) else {
            return false;
        };
        if ty.owner.is_some() || !ty.args.is_empty() || !d.tparams.is_empty() {
            return false;
        }
        let fields = d.variants.iter().flat_map(|v| &v.fields);
        let owned = |key: &str, ft: &GType| {
            crate::gtype::key_is_scalar_vec(key)
                || key == "vec<string>"
                || self.result_record(ft, false)
        };
        fields
            .clone()
            .any(|f| owned(&f.ty, &GType::from_key(&f.ty)))
            && fields.into_iter().all(|f| {
                let ft = GType::from_key(&f.ty);
                owned(&f.ty, &ft)
                    || (!ft.contains_collection()
                        && !ft.is_array()
                        && ft != strt()
                        && dependencies(&ft).iter().all(|n| !self.extended.contains(n)))
            })
    }

    /// R-6e-31a (SD-LANG-8): `ty` is, or holds as a type argument, tuple component or declaration field, an
    /// Option / Result with an owned String, array or Vec payload.
    fn holds_owned_option(&self, ty: &GType, seen: &mut HashSet<String>) -> bool {
        ty.has_owned_value()
            || ty.args.iter().any(|a| self.holds_owned_option(a, seen))
            || crate::gtype::tuple_components(&ty.name).is_some_and(|cs| {
                cs.iter()
                    .any(|c| self.holds_owned_option(&GType::from_key(c), seen))
            })
            || ty.is_user_type()
                && seen.insert(ty.name.clone())
                && self.decls.get(&ty.name).is_some_and(|d| {
                    decl_fields(d)
                        .iter()
                        .any(|(_, fd)| self.holds_owned_option(&GType::from_key(&fd.ty), seen))
                })
    }

    /// LG7-5 (R-6e-22b): `ty` is, or holds as a type argument, tuple component or declaration field, a `Vec<Vec<T>>`.
    fn holds_nested_vec(&self, ty: &GType, seen: &mut HashSet<String>) -> bool {
        ty.owner.is_none() && ty.name == "vec" && ty.args.first().is_some_and(nested_row)
            || ty.args.iter().any(|a| self.holds_nested_vec(a, seen))
            || crate::gtype::tuple_components(&ty.name).is_some_and(|cs| {
                cs.iter()
                    .any(|c| self.holds_nested_vec(&GType::from_key(c), seen))
            })
            || ty.is_user_type()
                && seen.insert(ty.name.clone())
                && self.decls.get(&ty.name).is_some_and(|d| {
                    decl_fields(d)
                        .iter()
                        .any(|(_, fd)| self.holds_nested_vec(&GType::from_key(&fd.ty), seen))
                })
    }

    /// GAPFIX15-2 (LMAPPLAN110-G1 / G3 b, LMAPPLAN109-G1): the first declaration field, at any depth of record, enum
    /// payload, Option or Vec fields, whose type mentions f64, as `Decl.field: T` (`Decl::Variant.field: T`).
    fn f64_field_path(&self, ty: &GType, seen: &mut HashSet<String>) -> Option<String> {
        // builtin containers hold their arguments; a user generic's arguments are not storage by themselves
        if !ty.is_user_type() {
            return ty.args.iter().find_map(|a| self.f64_field_path(a, seen));
        }
        if !seen.insert(ty.name.clone()) {
            return None;
        }
        let d = self.decls.get(&ty.name)?;
        decl_fields(d).into_iter().find_map(|(v, fd)| {
            let ft = GType::from_key(&fd.ty);
            if is_f64(&ft) || !ft.is_user_type() && ft.args.iter().any(is_f64) {
                Some(format!(
                    "{}: {}",
                    field_label(&tn(ty), v, &fd.name),
                    tn(&ft)
                ))
            } else {
                self.f64_field_path(&ft, seen)
            }
        })
    }

    /// GAPFIX15-2: why the record or enum `ty` is no Vec / HashMap element: the recursion, a field holding a view
    /// an element record cannot own (`str`, `[bool]`, ..), then the f64 field.
    fn element_refusal(&self, ty: &GType) -> String {
        if self.type_sccs.iter().any(|s| s.contains(&ty.name)) {
            return "it is recursive".to_string();
        }
        // GAPFIX-16: f64 fields are element fields now (native layout); the view field may sit in a nested record
        if let Some(v) = self.view_field_path(ty, &mut HashSet::new()) {
            return v;
        }
        // GAPFIX-17 (GAPFIX16-S6): an enum with owned payloads is an Option payload only directly (`Option<E>`)
        // (GAPFIX-17 audit: only when a payload field really owns storage; an f64-only enum keeps the general cause)
        if self.plain_owned_enum(ty)
            && matches!(self.decls.get(&ty.name), Some(TypeDecl::Enum(d))
            if d.variants.iter().flat_map(|v| &v.fields).any(|f| crate::gtype::key_is_owned_field(&f.ty, &self.tt)))
        {
            return "it is an enum with an owned payload, which needs a supported direct container"
                .to_string();
        }
        "it is recursive or holds an array/str".to_string()
    }

    /// GAPFIX-16: the first field, at any depth of record or enum payload fields, whose type is a view an element
    /// record cannot own (`str`, `[bool]`, ..), as `field Decl.field is the view type T`.
    fn view_field_path(&self, ty: &GType, seen: &mut HashSet<String>) -> Option<String> {
        if !ty.is_user_type() || !seen.insert(ty.name.clone()) {
            return None;
        }
        decl_fields(self.decls.get(&ty.name)?)
            .into_iter()
            .find_map(|(v, fd)| {
                let ft = GType::from_key(&fd.ty);
                if (ft.is_array() || ft == strt())
                    && !matches!(fd.ty.as_str(), "array" | "array_u8" | "array_u16")
                {
                    Some(format!(
                        "field {} is the view type {}",
                        field_label(&tn(ty), v, &fd.name),
                        tn(&ft)
                    ))
                } else {
                    self.view_field_path(&ft, seen)
                }
            })
    }

    /// GAPFIX15-S2 (GAPFIX-16): the cause a `Vec<R>` / `VecDeque<R>` field is refused, when its element record has one
    /// that `element_refusal` names (recursion, a view field, f64), as `: element R: <cause>`; empty otherwise.
    fn collection_cause(&self, ft: &GType) -> String {
        match (ft.name.as_str(), ft.args.as_slice()) {
            ("vec" | "vecdeque", [e]) if e.is_user_type() && e.args.is_empty() => {
                let cause = self.element_refusal(e);
                if cause == "it is recursive or holds an array/str" {
                    String::new()
                } else {
                    format!(": element {}: {cause}", tn(e))
                }
            }
            _ => String::new(),
        }
    }

    /// GAPFIX15-2: every owned-payload Option key reachable from `ty` is an `Option<String>` (the shape a native host
    /// record field allows), so the owned-Option refusal is not the cause of its own.
    fn only_string_options(&self, ty: &GType, seen: &mut HashSet<String>) -> bool {
        (!ty.has_owned_value() || ty.to_key() == "option<string>")
            && ty.args.iter().all(|a| self.only_string_options(a, seen))
            && (!ty.is_user_type()
                || !seen.insert(ty.name.clone())
                || self.decls.get(&ty.name).is_none_or(|d| {
                    decl_fields(d)
                        .iter()
                        .all(|(_, fd)| self.only_string_options(&GType::from_key(&fd.ty), seen))
                }))
    }

    fn napi_state(&self, key: &str, napi_states: Option<&[String]>) -> bool {
        napi_states.is_some_and(|names| {
            if names.is_empty() {
                return false;
            }
            let path = crate::napi::source_path(key);
            names.iter().any(|name| {
                name == path.as_ref() || Some(name.as_str()) == path.strip_prefix("crate::")
            }) && self.struct_decl(key).is_some_and(|d| {
                !d.sealed
                    && d.host.is_none()
                    && !d.is_handle()
                    && d.tparams.is_empty()
                    && d.fields.iter().all(|f| !f.borrowed)
            })
        })
    }

    /// Host entries allow plain signatures, scalar vectors and eligible record and enum results.
    fn check_entries(&self, prog: &Program, napi_states: Option<&[String]>) -> Res<()> {
        let napi = napi_states.is_some();
        // R-7-9d: only selected top-level state values stay in native storage.
        // Their collections never cross the JS record conversion boundary.
        let state = |key: &str| self.napi_state(key, napi_states);
        fn new_collection(ty: &GType) -> bool {
            matches!(
                ty.to_key().as_str(),
                "vec<string>" | "hashmap<i64,bool>" | "hashmap<i64,i64>"
            ) || ty.name == "hashmap" && ty.args.first().is_some_and(|k| k.to_key() == "string")
                || ty.args.iter().any(new_collection)
        }
        let mut rust_records = HashSet::new();
        loop {
            let mut changed = false;
            for d in &prog.types {
                if decl_fields(d).iter().any(|(_, f)| {
                    let ty = GType::from_key(&f.ty);
                    new_collection(&ty)
                        || dependencies(&ty)
                            .iter()
                            .any(|name| rust_records.contains(name))
                }) {
                    changed |= rust_records.insert(d.name().to_string());
                }
            }
            if !changed {
                break;
            }
        }
        let resizes = resize_params(prog);
        let read_option_param = |key: &str| {
            let ty = GType::from_key(key);
            ty == GType::new("option", vec![GType::array_u16()])
                || matches!(key, "option<string>" | "vec<option<string>>")
                || crate::llvmgen::host_opt_vec_ret(key)
                || crate::llvmgen::owning_record_option(&self.tt, key)
        };
        for (i, f) in prog.functions.iter().enumerate() {
            if !self.host_entry.get(i).copied().unwrap_or(false) {
                continue;
            }
            if napi
                && !self.handles.is_empty()
                && f.foreign.is_none()
                && (self.handles.contains(&f.ret)
                    || crate::llvmgen::host_option_payload(&f.ret)
                        .is_some_and(|ty| self.handles.contains(ty))
                    || f.params.iter().any(|p| self.handles.contains(&p.ty)))
                && !f.effects.iter().any(|e| e != "alloc")
            {
                return Err(terr(
                    f.line,
                    f.col,
                    "entry_signature",
                    "a Node handle requires an asynchronous entry",
                    "",
                ));
            }
            // LG16: a host entry cannot take a struct with an invariant (its callers are not proved)
            if let Some((p, owner)) = f.params.iter().find_map(|p| {
                self.invariant_owner(&p.ty)
                    .filter(|owner| !owner.sealed || p.ty != owner.name)
                    .map(|owner| (p, owner))
            }) {
                return Err(terr(
                    f.line,
                    f.col,
                    "entry_signature",
                    format!(
                        "host entry {} cannot take parameter {} of struct {} with an invariant",
                        f.name, p.name, owner.name
                    ),
                    "",
                ));
            }
            if let Some(p) = f.params.iter().find(|p| {
                p.mode_pos.is_some()
                    && (p.ty == "bool" || GType::from_key(&p.ty).int_width().is_some())
            }) {
                return Err(terr(
                    f.line,
                    f.col,
                    "entry_signature",
                    format!(
                        "host entry {} cannot take scalar inout parameter {}",
                        f.name, p.name
                    ),
                    "",
                ));
            }
            for (j, p) in f.params.iter().enumerate() {
                if GType::from_key(&p.ty).is_array() && resizes.contains(&(f.name.clone(), j)) {
                    let (line, col) = p.mode_pos.unwrap_or((f.line, f.col));
                    return Err(terr(
                        line,
                        col,
                        "entry_signature",
                        format!(
                            "host entry {} cannot reassign inout array parameter {}",
                            f.name, p.name
                        ),
                        "",
                    ));
                }
            }
            let host_vector = |key: &str| {
                let ty = GType::from_key(key);
                matches!((ty.name.as_str(), ty.args.as_slice()), ("vec", [elem])
                    if (crate::gtype::key_is_scalar_vec(key) || is_f64(elem) || crate::llvmgen::host_vec_enum(&self.tt, key).is_some()
                        || crate::llvmgen::host_vec_struct(&self.tt, key).is_some()
                        || !crate::gtype::is_tuple_name(&elem.name) && self.owned_aggregate(elem)
                            // GAPFIX-29: a record with a String-payload enum field crosses only with a host layout
                            && !matches!(self.decls.get(&elem.name), Some(TypeDecl::Struct(d))
                                if d.fields.iter().any(|f| self.plain_owned_enum(&GType::from_key(&f.ty)))))
                        && self.invariant_owner(&elem.to_key()).is_none())
            };
            // R-6f-17 (LG-16): a `HashMap<String, V>` read parameter (Rust `&HashMap<String, V>`) or owned result, with V
            // i64, bool, String, Option<String> or a plain struct that is a host value or an entry result record
            // (R-6f-3 / R-6f-16).
            let host_map = |key: &str| {
                let ty = GType::from_key(key);
                let ("hashmap", [k, v]) = (ty.name.as_str(), ty.args.as_slice()) else {
                    return false;
                };
                if k.to_key() != "string" || ty.owner.is_some() {
                    return false;
                }
                let vk = v.to_key();
                // LG16-F2: String / Option<String> values (Rust `HashMap<String, String>`)
                if matches!(vk.as_str(), "i64" | "bool") || text_value(v) {
                    return true;
                }
                let plain_struct = matches!(self.decls.get(&v.name), Some(TypeDecl::Struct(d)) if d.tparams.is_empty())
                    && v.owner.is_none()
                    && v.args.is_empty()
                    && crate::gtype::tuple_components(&v.name).is_none();
                plain_struct
                    && self.invariant_owner(&vk).is_none()
                    && (self.is_result_record(v)
                            // R-6f-16: only the record's own `Option<String>` fields are exempt
                            && self.decls.get(&v.name).into_iter().flat_map(|d| decl_fields(d))
                                .all(|(_, fd)| fd.ty == "option<string>"
                                    || !self.holds_owned_option(&GType::from_key(&fd.ty), &mut HashSet::new()))
                        || !dependencies(v).iter().any(|n| self.extended.contains(n))
                            && !v.contains_collection()
                            && !v.has_buffer_value()
                            && !self.holds_owned_option(v, &mut HashSet::new()))
            };
            // LG7-5 (R-6e-22b): `Vec<Vec<T>>` is internal only, also inside a record or enum of an entry (LG7-8).
            // LG7-7 (R-6f-12a): a bare `Vec<Vec<T>>` result moves to the host by value (Rust `-> Vec<Vec<T>>`).
            let nested_result = crate::llvmgen::host_nested_vec_ret(f).is_some();
            // LG7-8 (R-6f-12b): a bare read `Vec<Vec<T>>` parameter is lent as is (Rust `&Vec<Vec<T>>`).
            for (what, ty) in f
                .params
                .iter()
                .filter(|p| crate::llvmgen::host_nested_vec_param(p).is_none())
                .map(|p| (format!("parameter {}", p.name), p.ty.as_str()))
                .chain(
                    std::iter::once(("result".to_string(), f.ret.as_str()))
                        .filter(|_| !nested_result),
                )
            {
                if self.holds_nested_vec(&GType::from_key(ty), &mut HashSet::new()) {
                    return Err(terr(f.line, f.col, "entry_signature",
                        format!("host entry {} cannot have the type Vec<Vec<T>> in the {what}", f.name),
                        "keep it Pruv-callable (child `pub` or private) and expose a scalar/value wrapper at the root"));
                }
            }
            // A borrowed enum can carry vectors of owned records with optional
            // text. Only simple record trees cross here. The Rust wrapper walks
            // the active variant and validates nested lengths before any use.
            let text_event = |p: &Param| {
                if napi || p.take || p.mode_pos.is_some() || p.by_ref {
                    return false;
                }
                let Some(TypeDecl::Enum(d)) = self.decls.get(&p.ty) else {
                    return false;
                };
                if d.borrowing || !d.tparams.is_empty() {
                    return false;
                }
                let mut work = d
                    .variants
                    .iter()
                    .flat_map(|v| &v.fields)
                    .collect::<Vec<_>>();
                let mut records = HashSet::new();
                let (mut vector, mut optional) = (false, false);
                while let Some(field) = work.pop() {
                    if field.borrowed {
                        return false;
                    }
                    match field.ty.as_str() {
                        "bool" | "i64" | "string" | "vec<string>" => continue,
                        "option<string>" => {
                            optional = true;
                            continue;
                        }
                        _ => {}
                    }
                    let key = if let Some(elem) = field
                        .ty
                        .strip_prefix("vec<")
                        .and_then(|t| t.strip_suffix('>'))
                    {
                        vector = true;
                        elem
                    } else {
                        &field.ty
                    };
                    if !records.insert(key) {
                        continue;
                    }
                    let Some(TypeDecl::Struct(s)) = self.decls.get(key) else {
                        return false;
                    };
                    if s.host.is_some()
                        || s.sealed
                        || !s.tparams.is_empty()
                        || self
                            .type_sccs
                            .iter()
                            .any(|c| c.iter().any(|name| name == key))
                    {
                        return false;
                    }
                    work.extend(&s.fields);
                }
                vector && optional
            };
            let mut sig: Vec<(String, &str)> = f.params.iter().enumerate().filter(|(i, p)| {
                !(*i == 0 && state(&p.ty) || self.struct_decl(&p.ty).is_some_and(|s| s.sealed || s.host.is_some() && p.mode_pos.is_none() && !p.take) || *i == 0 && self.explicit && p.mode_pos.is_some()
                    && (matches!(self.decls.get(&p.ty), Some(TypeDecl::Struct(_))) || crate::llvmgen::option_state(&self.tt, p))
                    || p.mode_pos.is_none() && (p.ty == "string" || host_vector(&p.ty))
                    // R-6g-14a (LG7-9): an `inout String` parameter (Rust `&mut String`)
                    || crate::llvmgen::host_inout_buffer(p) || p.view_source.is_some()
                    // R-6f-9 (LG-13): a read or `take` `Vec<String>` parameter (Rust `&Vec<String>` / `Vec<String>`).
                    || p.mode_pos.is_none() && p.ty == "vec<string>"
                    || crate::llvmgen::host_nested_vec_param(p).is_some()
                    // R-6f-11 (LG-10): a read `Option<[u16]>` parameter; R-6f-15 (LMAPAS-G1): a read `Option<String>`.
                    || p.mode_pos.is_none() && !p.take && read_option_param(&p.ty)
                    || p.mode_pos.is_none() && !p.take && host_map(&p.ty)
                    || p.mode_pos.is_none() && (crate::llvmgen::host_enum(&self.tt, &p.ty).is_some() || crate::llvmgen::host_tuple(&self.tt, &p.ty).is_some())
                    || p.mode_pos.is_none() && (crate::llvmgen::host_record_param(&self.tt, p).is_some()
                        || !p.take && rust_records.contains(&p.ty))
                    || p.mode_pos.is_none() && self.owned_aggregate(&GType::from_key(&p.ty)) || text_event(p))
            }).map(|(_, p)| (format!("parameter {}", p.name), p.ty.as_str())).collect();
            if let Some(p) = f
                .params
                .iter()
                .skip(if self.explicit { 1 } else { 0 })
                .find(|p| {
                    p.mode_pos.is_some()
                        && (matches!(self.decls.get(&p.ty), Some(TypeDecl::Struct(_)))
                            || crate::llvmgen::option_state(&self.tt, p))
                })
            {
                return Err(terr(
                    f.line,
                    f.col,
                    "entry_signature",
                    format!(
                        "host entry {} must take inout state {} first",
                        f.name, p.name
                    ),
                    "",
                ));
            }
            // R-6e-31a (SD-LANG-8): an owned-payload option (R-6e-29 / R-6e-31) has no host form, also when it is
            // a tuple component or a (nested) struct / enum field of a parameter or of the result.
            let state_first = |j: usize, p: &crate::ast::Param| {
                j == 0
                    && self.explicit
                    && p.mode_pos.is_some()
                    && (matches!(self.decls.get(&p.ty), Some(TypeDecl::Struct(_)))
                        || crate::llvmgen::option_state(&self.tt, p))
            };
            // R-6f-8 (LG-11): an owned `Option<String>`, `Result<String, E>` or `Result<Option<String>, E>` result
            // moves to the host by value (Rust `-> Option<String>`); E must be a plain host value.
            let ret = GType::from_key(&f.ret);
            let record = self.entry_record_payload(&ret).unwrap_or(&ret);
            let string_result = ret.has_string_value() && !ret.has_string_error()
                // R-6f-23 (GAPFIX-11): an owned `Option<Vec<String|i64|bool|wide>>` result (Rust `-> Option<Vec<T>>`)
                || crate::llvmgen::host_opt_vec_ret(&f.ret)
                || crate::llvmgen::host_option_payload(&f.ret).is_some_and(|v| crate::llvmgen::host_vec_struct(&self.tt, v).is_some()
                    // GAPFIX-30 (LMAPPLAN177-G1): `Option<Vec<E>>` of a value enum, the same tagged descriptor result
                    || crate::llvmgen::host_vec_enum(&self.tt, v).is_some())
                // GAPFIX-30 (LMAPPLAN181-G1): an owned `Result<Vec<R|E>, F>` result (F a plain error word)
                || crate::llvmgen::result_vec_ok_elem(&self.tt, &f.ret).is_some();
            let mut seen = HashSet::new();
            // R-6f-11 (LG-10): a read `Option<[u16]>` parameter is lent as is (Rust `&Option<Vec<u16>>`, R-6e-31d).
            // R-6f-15 (LMAPAS-G1): a read `Option<String>` parameter is lent the same way (Rust `&Option<String>`).
            let read_option =
                |p: &crate::ast::Param| p.mode_pos.is_none() && !p.take && read_option_param(&p.ty);
            // R-6f-17: a host map's value was vetted by host_map (record fields included)
            let native_record = |ty: &str| {
                crate::llvmgen::host_record_result(&self.tt, ty).is_some()
                || crate::llvmgen::host_vec_enum(&self.tt, ty).is_some()
                || crate::llvmgen::host_vec_struct(&self.tt, ty).is_some_and(crate::llvmgen::expanded_host_record)
                // GAPFIX-17 (LMAPPLAN108-G1 jt): a native enum lays out its payload records' Option fields natively
                || crate::llvmgen::host_enum(&self.tt, ty).is_some()
            };
            // GAPFIX-16 (LMAPPLAN109-G2): an `Option<R>` result of a native owning record (GAPFIX-7b out form), with the
            // record's own nested Option fields laid out natively like `-> R`
            let native_option_result = f.ret == "option<array_u8>"
                || crate::llvmgen::owning_record_option(&self.tt, &f.ret)
                || crate::llvmgen::native_option_result(&self.tt, &f.ret)
                || crate::llvmgen::host_option_payload(&f.ret)
                    .is_some_and(|p| self.struct_decl(p).is_some_and(|s| s.host.is_some()));
            let owned_option = f
                .params
                .iter()
                .enumerate()
                .filter(|(j, p)| {
                    !self.struct_decl(&p.ty).is_some_and(|s| s.sealed)
                        && !state_first(*j, p)
                        && !native_record(&p.ty)
                        && !text_event(p)
                        && crate::llvmgen::host_record_param(&self.tt, p)
                            .is_none_or(|s| !crate::llvmgen::expanded_host_record(s))
                        && !read_option(p)
                        && !(p.mode_pos.is_none() && !p.take && host_map(&p.ty))
                })
                .map(|(_, p)| (format!("parameter {}", p.name), p.ty.as_str()))
                .chain(
                    std::iter::once(("the result".to_string(), f.ret.as_str())).filter(|_| {
                        !string_result
                            && !native_record(&f.ret)
                            && !native_option_result
                            && !self.is_result_record(record)
                            && !host_map(&f.ret)
                    }),
                )
                // R-6f-16: a result record's own `Option<String>` fields are allowed; its other fields are still checked
                .chain(
                    self.decls
                        .get(&record.name)
                        .filter(|_| {
                            !string_result
                                && !native_record(&f.ret)
                                && !native_option_result
                                && self.is_result_record(record)
                        })
                        .into_iter()
                        .flat_map(|d| decl_fields(d))
                        .map(|(_, fd)| fd.ty.as_str())
                        .filter(|k| *k != "option<string>")
                        .map(|k| ("the result".to_string(), k)),
                )
                .find(|(_, key)| self.holds_owned_option(&GType::from_key(key), &mut seen));
            if let Some((what, key)) = owned_option {
                // GAPFIX15-2 (LMAPPLAN110-G3 b): a record that is off the native host path only for an f64 field names
                // that field, not the `Option<String>` siblings the legacy check then trips on
                let kty = GType::from_key(key);
                let vec_record = kty.name == "vec"
                    && kty.args.first().is_some_and(|e| e.is_user_type())
                    && f.params
                        .iter()
                        .any(|p| p.ty == key && p.mode_pos.is_none() && !p.take);
                let f64_cause = if vec_record && self.only_string_options(&kty, &mut HashSet::new())
                {
                    self.f64_field_path(&kty, &mut HashSet::new())
                } else {
                    None
                };
                let cause = match f64_cause {
                    Some(p) => format!("field {p} holds an f64, which a host entry record field cannot hold yet (LMAPPLAN103-G1)"),
                    None => "it holds an Option with an owned String, array or Vec payload".to_string(),
                };
                return Err(terr(f.line, f.col, "entry_signature",
                    format!("host entry {} cannot have the type {} in {}: {}", f.name, tn(&GType::from_key(key)), what, cause),
                    "keep it Pruv-callable (child `pub` or private) and expose a scalar/value wrapper at the root"));
            }
            if let Some(e) = ret.result_error().filter(|_| string_result) {
                let mut seen = HashSet::new();
                if e.contains_collection()
                    || e.is_array()
                    || e.to_key() == "string"
                    || e.has_owned_value()
                    || self.holds_owned_option(e, &mut seen)
                    || dependencies(e)
                        .iter()
                        .any(|n| self.extended.contains(n) || rust_records.contains(n))
                {
                    return Err(terr(f.line, f.col, "entry_signature",
                        format!("host entry {} cannot have the type {} in the result: the error {} is not a plain value", f.name, tn(&ret), tn(e)),
                        "use an i64 or a plain enum error"));
                }
            }
            // A direct Rust result moves the index as a whole. Integer-keyed
            // posting lists own their Vec<usize> and need no host conversion.
            let postings = |key: &str| {
                let Some(name) = key
                    .strip_prefix("hashmap<i64,")
                    .and_then(|t| t.strip_suffix('>'))
                else {
                    return false;
                };
                self.struct_decl(name).is_some_and(|s| {
                    s.tparams.is_empty()
                        && s.host.is_none()
                        && !s.sealed
                        && s.invariants.is_empty()
                        && s.fields.len() == 1
                        && !s.fields[0].borrowed
                        && s.fields[0].ty == "vec<usize>"
                })
            };
            let index_record = !napi
                && ret.is_user_type()
                && ret.args.is_empty()
                && !crate::gtype::is_tuple_name(&ret.name)
                && self.struct_decl(&f.ret).is_some_and(|d| {
                    d.tparams.is_empty()
                        && d.host.is_none()
                        && if d.fields.iter().any(|a| postings(&a.ty)) {
                            !d.sealed
                                && d.invariants.is_empty()
                                && d.fields.iter().all(|a| {
                                    !a.borrowed
                                        && (postings(&a.ty)
                                            || a.ty.starts_with("vec<") && host_vector(&a.ty))
                                })
                        } else {
                            d.fields.iter().any(|a| a.ty == "hashmap<string,i64>")
                                && d.fields.iter().all(|a| {
                                    matches!(a.ty.as_str(), "hashmap<string,i64>" | "i64" | "f64")
                                        || a.ty.starts_with("vec<")
                                            && (host_vector(&a.ty)
                                                || GType::from_key(&a.ty).args.first().is_some_and(
                                                    |t| self.plain_collection_struct(t),
                                                ))
                                })
                        }
                });
            // R-6f-12 (LG-27): a bare owned `Vec<String>` result moves to the Rust host by value.
            if !index_record
                && !state(&f.ret)
                && !(napi && f.ret == "process")
                && !self.handle(&ret)
                && f.ret != "result<vec<i64>>"
                && f.ret != "string"
                && f.ret != "vec<string>"
                && !nested_result
                && !string_result
                && !host_vector(&f.ret)
                && !host_map(&f.ret)
                && !self.is_result_record(record)
                && !self.is_result_enum(&ret)
                && !native_option_result
                && (crate::llvmgen::host_enum(&self.tt, &f.ret).is_none()
                    && crate::llvmgen::host_tuple(&self.tt, &f.ret).is_none())
            {
                sig.push(("the result".to_string(), f.ret.as_str()));
            }
            for (what, key) in sig {
                let ty = GType::from_key(key);
                if ty.contains_collection()
                    || ty.has_buffer_value()
                    || dependencies(&ty).iter().any(|n| self.extended.contains(n))
                {
                    return Err(terr(
                        f.line,
                        f.col,
                        "entry_signature",
                        match self.f64_field_path(&ty, &mut HashSet::new()).filter(|_| ty.is_user_type()) {
                            // GAPFIX15-2 (LMAPPLAN110-G3 a): name the f64 field that keeps the type off the host path
                            Some(p) => format!("host entry {} cannot have the type {} in {}: field {p} holds an f64, which a host entry record or enum cannot hold yet (LMAPPLAN103-G1)", f.name, tn(&ty), what),
                            None => format!("host entry {} cannot have the type {} in {}", f.name, tn(&ty), what),
                        },
                        "keep it Pruv-callable (child `pub` or private) and expose a scalar/value wrapper at the root",
                    ));
                }
            }
        }
        Ok(())
    }

    /// P7-1 R1: `==` on a type parameter in a contract compares whole SMT values, and a `[T; N]` (alone or inside a
    /// struct) is an SMT array whose cells past N are free, so the proof could tell equal values apart. A call that
    /// binds such a parameter, directly or through the caller's own parameters, to a type holding a fixed array is
    /// `type/eq_type`.
    fn check_eq_targs(&mut self) -> Res<()> {
        let mut changed = true;
        while changed {
            changed = false;
            for (_, _, targs, callee) in &self.targ_log {
                let owner = fn_owner(callee);
                for (k, t) in targs.iter().enumerate() {
                    if self.eq_tparams.contains(&(owner.clone(), k)) {
                        let mut found = HashSet::new();
                        collect_tparams(t, &mut found);
                        for tp in found {
                            changed |= self.eq_tparams.insert(tp);
                        }
                    }
                }
            }
        }
        for (line, col, targs, callee) in &self.targ_log {
            let owner = fn_owner(callee);
            for (k, t) in targs.iter().enumerate() {
                if self.eq_tparams.contains(&(owner.clone(), k)) && self.holds_f64(t) {
                    // P18a-2: a contract == on a type parameter is identity, not IEEE equality (NaN, -0.0)
                    return Err(terr(*line, *col, "eq_type",
                        format!("{} compares its type parameter with == in a contract (directly or through a call), and {} {}",
                            callee, tn(t), if is_f64(t) { "is f64" } else { "holds an f64" }),
                        "compare the f64 values with == in a dedicated non-generic function"));
                }
                if self.eq_tparams.contains(&(owner.clone(), k)) && self.holds_fixed(t) {
                    return Err(terr(*line, *col, "eq_type",
                        format!("{} compares its type parameter with == in a contract (directly or through a call), and {} holds a fixed-length array",
                            callee, tn(t)),
                        "compare the elements in a dedicated non-generic function"));
                }
            }
        }
        Ok(())
    }

    /// a `[T; N]` itself, or a declaration that holds one (buffered), anywhere in `t`
    fn holds_fixed(&self, t: &GType) -> bool {
        t.is_fixed()
            || (t.owner.is_none() && self.buffered.contains(&t.name))
            || t.args.iter().any(|a| self.holds_fixed(a))
    }

    fn check_fn_sccs(&mut self, functions: &[Function]) -> Res<()> {
        let mut found: Vec<Vec<String>> = Vec::new();
        let names: Vec<&str> = functions.iter().map(|f| f.name.as_str()).collect();
        let mut index: HashMap<&str, usize> = HashMap::new();
        for (i, n) in names.iter().enumerate() {
            index.insert(*n, i);
        }
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); names.len()];
        for (caller, _, _, _, callee) in &self.call_log {
            if let (Some(&i), Some(&j)) = (index.get(caller.as_str()), index.get(callee.as_str())) {
                if !adj[i].contains(&j) {
                    adj[i].push(j);
                }
            }
        }
        // P13: passing a closure or callback (a `pruv_clv_N()` argument) may run its function from inside the callee
        let mut via_closure = Vec::new();
        let unq = |n: &str| n.strip_prefix("crate::").unwrap_or(n).to_string();
        for (i, f) in functions.iter().enumerate() {
            let mut found = Vec::new();
            crate::foreign_shim::walk_stmts(&f.body, &mut |node| {
                if let crate::foreign_shim::Node::Expr(Expr::Call(c)) = node {
                    if let Some(t) = self.closure_targets.get(&unq(&c.name)) {
                        found.push((c.line, c.col, t.clone()));
                    } else if crate::foreign::is_vec_sort(&c.name)
                        || crate::closures::iter_consumer(&c.name)
                    {
                        match c.args.get(1) {
                            Some(Expr::Var(callback)) => {
                                found.push((c.line, c.col, unq(&callback.name)))
                            }
                            Some(Expr::Call(lit)) => found.push((c.line, c.col, unq(&lit.name))),
                            _ => {}
                        }
                    }
                }
            });
            for (line, col, t) in found {
                if let Some(j) = names.iter().position(|n| unq(n) == t) {
                    if !adj[i].contains(&j) {
                        adj[i].push(j);
                    }
                    self.x_edges.push((f.name.clone(), names[j].to_string()));
                    via_closure.push((i, line, col, j));
                }
            }
        }
        let comps: Vec<Vec<usize>> = sccs(names.len(), &adj)
            .into_iter()
            .filter(|comp| comp.len() > 1 || adj[comp[0]].contains(&comp[0]))
            .collect();
        // P13: a cycle through a closure or callback has no measured call, so it is rejected (P13-2)
        for (i, line, col, j) in &via_closure {
            if comps
                .iter()
                .any(|comp| comp.contains(i) && comp.contains(j))
            {
                return Err(terr(*line, *col, "recursive_decreases",
                    format!("recursion through a closure or callback ({} -> {}) is not supported yet (P13-2)", names[*i], names[*j]),
                    "break the cycle; a closure body or callback cannot call back into its caller"));
            }
        }
        // bucket the call log once per recursive SCC, keeping the original relative order
        let mut scc_of: HashMap<usize, usize> = HashMap::new();
        for (k, comp) in comps.iter().enumerate() {
            for &i in comp {
                scc_of.insert(i, k);
            }
        }
        type Edge<'a> = (usize, i64, i64, &'a Option<Vec<GType>>, usize);
        let mut buckets: Vec<Vec<Edge>> = vec![Vec::new(); comps.len()];
        for (caller, line, col, targs, callee) in &self.call_log {
            if let (Some(&ci), Some(&ce)) = (index.get(caller.as_str()), index.get(callee.as_str()))
            {
                if let (Some(&a), Some(&b)) = (scc_of.get(&ci), scc_of.get(&ce)) {
                    if a == b {
                        buckets[a].push((ci, *line, *col, targs, ce));
                    }
                }
            }
        }
        for (comp, bucket) in comps.into_iter().zip(buckets.into_iter()) {
            found.push(comp.iter().map(|&i| names[i].to_string()).collect());
            for &i in &comp {
                let f = &functions[i];
                if f.decreases.is_none() {
                    let cyc: Vec<&str> = cycle_through(i, &adj, &comp)
                        .iter()
                        .map(|&k| names[k])
                        .collect();
                    return Err(terr(
                        f.line,
                        f.col,
                        "recursive_decreases",
                        format!(
                            "recursive function {} needs a decreases clause (cycle: {})",
                            f.name,
                            cyc.join(" -> ")
                        ),
                        "add `decreases <expr>` after requires/ensures, e.g. `decreases n`",
                    ));
                }
            }
            // (caller index, call line, call col, call targs, callee index), stable-sorted by (caller, line, col)
            let mut edges = bucket;
            edges.sort_by(|a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)));
            for (ci, line, col, targs, ce) in edges {
                let caller = &functions[ci];
                let callee = &functions[ce];
                let mut ok = caller.tparams.len() == callee.tparams.len()
                    && caller
                        .tparams
                        .iter()
                        .zip(callee.tparams.iter())
                        .all(|(a, b)| {
                            a.bound == b.bound && a.const_limit.is_some() == b.const_limit.is_some()
                        });
                if ok {
                    let empty: Vec<GType> = Vec::new();
                    let ta: &Vec<GType> = targs.as_ref().unwrap_or(&empty);
                    let owner = fn_owner(&caller.name);
                    ok = ta.len() == caller.tparams.len()
                        && ta.iter().enumerate().all(|(k, t)| {
                            t.owner.as_deref() == Some(owner.as_str())
                                && t.index == k
                                && t.args.is_empty()
                        });
                }
                if !ok {
                    let tp_names: Vec<&str> =
                        caller.tparams.iter().map(|tp| tp.name.as_str()).collect();
                    return Err(terr(
                        line,
                        col,
                        "recursive_polymorphism",
                        format!(
                            "recursive call to {} must pass the type parameters <{}> unchanged",
                            callee.name,
                            tp_names.join(", ")
                        ),
                        "call with ::<T, ...> in the same order",
                    ));
                }
            }
        }
        self.fn_sccs = found;
        Ok(())
    }

    /// G9 A0: the metadata on the program and the type table, only when a G9 feature is present.
    fn record_g9(&mut self, prog: &mut Program) {
        if self.type_sccs.is_empty()
            && self.extended.is_empty()
            && self.fn_sccs.is_empty()
            && !prog.functions.iter().any(|f| f.decreases.is_some())
        {
            return;
        }
        let meta = G9Meta {
            type_sccs: self.type_sccs.clone(),
            boxed: self.boxed.clone(),
            extended: prog
                .types
                .iter()
                .filter(|d| self.extended.contains(d.name()))
                .map(|d| d.name().to_string())
                .collect(),
            fn_sccs: self.fn_sccs.clone(),
        };
        prog.g9 = Some(meta.clone());
        self.tt.g9 = Some(meta);
    }

    // ---- functions ----
    fn fn_(&mut self, f: &mut Function, host: bool) -> Res<()> {
        let fname = f.name.clone();
        let ret = GType::from_key(&f.ret);
        self.enter(&fn_owner(&fname), &f.tparams);
        self.cur_name = fname.clone();
        self.entry_owned_sum =
            host && (self.entry_record_payload(&ret).is_some() || f.ret == "result<vec<i64>>");
        self.cur_ret = ret.clone();
        self.borrowed_result = f.borrowed_result;
        self.try_count = 0;
        self.cur_cost = f.cost.is_some();
        self.cur_params = f.params.iter().map(|p| p.name.clone()).collect();
        if f.foreign.is_some() {
            check_foreign_decl(
                f,
                &self.externs,
                &self.tt,
                self.callback_functions
                    .contains(&self.funcs[&f.name].src_name),
            )?;
            if let Some(d) = &f.decreases {
                // G9 A0: foreign termination is trusted
                return Err(terr(
                    d.line(),
                    d.col(),
                    "recursive_decreases",
                    "a trusted rust fn cannot have a decreases clause",
                    "remove it; foreign termination is trusted",
                ));
            }
        } else if fname == "main"
            && (ret.is_collection_owner()
                || f.params.iter().any(|p| key_is_collection_owner(&p.ty)))
        {
            return Err(terr(
                f.line,
                f.col,
                "foreign_export",
                "main cannot have a collection parameter or result",
                "give main plain value parameters and result; use collections inside it",
            ));
        }
        let mut scope: Scope = HashMap::new();
        for p in &f.params {
            if scope.contains_key(&p.name) {
                return Err(terr(
                    f.line,
                    f.col,
                    "dup_param",
                    format!("duplicate parameter {}", p.name),
                    "",
                ));
            }
            let pt = GType::from_key(&p.ty);
            if pt == unitt() {
                return Err(terr(
                    f.line,
                    f.col,
                    "unit_param",
                    format!("parameter {} cannot have type ()", p.name),
                    "",
                ));
            }
            // SD-LANG-13: `take o: Option<P>` of an R-6e-31g plain collection struct `P` is an owned option
            let opt_struct = pt.owner.is_none()
                && pt.name == "option"
                && pt.args.len() == 1
                && self.is_extended(&pt.args[0])
                && (self.owned_aggregate(&pt.args[0]) || self.plain_collection_struct(&pt.args[0]));
            if p.take
                && !pt.is_array()
                && !pt.is_collection_owner()
                && !self.collection_aggregate(&pt)
                && !self.plain_collection_struct(&pt)
                && !opt_struct
                && !(host && crate::llvmgen::host_record_param(&self.tt, p).is_some())
                && !(host
                    && (crate::llvmgen::host_enum(&self.tt, &p.ty).is_some()
                        || crate::llvmgen::host_tuple(&self.tt, &p.ty).is_some()))
            {
                return Err(terr(
                    f.line,
                    f.col,
                    "foreign_move",
                    "take is only for array, collection or aggregate parameters",
                    format!(
                        "remove `take` from {}; scalars and str are passed by value or borrowed",
                        p.name
                    ),
                ));
            }
            // G5 A0: an inout parameter allows element stores but, like every parameter, never whole reassignment
            let kind = if p.view_source.is_some() || crate::borrowed::read_text_list(p) {
                "view_list"
            } else if p.mode_pos.is_some() {
                "inout"
            } else if p.take {
                "take"
            } else {
                "param"
            };
            scope.insert(
                p.name.clone(),
                Entry {
                    ty: pt,
                    mutable: p.view_source.is_some(),
                    kind,
                },
            );
        }
        if f.pred {
            for st in &f.body {
                if let Stmt::Return(r) = st {
                    if let Some(v) = &r.value {
                        Self::check_try_position(v, r.line, r.col)?;
                    }
                }
            }
            if ret == boolt()
                && f.effects.is_empty()
                && f.requires.is_empty()
                && f.ensures.is_empty()
                && f.decreases.is_none()
                && f.tparams.is_empty()
                && f.cost.is_none()
            {
                if let [Stmt::Return(r)] = f.body.as_mut_slice() {
                    if let Some(value) = &mut r.value {
                        self.ckind = "ensures";
                        self.expect(value, &boolt(), &scope, true, None)?;
                        self.ckind = "code";
                        return Ok(());
                    }
                }
            }
            return Err(terr(f.line, f.col, "pred_signature",
                format!("pred {} must return bool with no effects, contracts or type parameters and a body of one `return <expr>;`", f.name),
                format!("write `pred fn {}(..) -> bool {{ return <contract expression>; }}`", f.name)));
        }
        self.cur_lemma = f.lemma;
        if f.lemma {
            // SD-LANG-9 (R-6o-7): a lemma returns nothing, has no effects and changes nothing its caller sees, so
            // removing it and its call statements leaves the run unchanged; loops already carry `decreases`
            let bad = if ret != unitt() {
                Some("return ()")
            } else if !f.effects.is_empty() {
                Some("have no effects")
            } else if f.params.iter().any(|p| p.mode_pos.is_some() || p.take) {
                Some("take no inout or take parameters")
            } else if !f.tparams.is_empty() || f.cost.is_some() || f.opaque {
                Some("have no type parameters, cost clause or opaque marker")
            } else if host || f.name == "main" {
                Some("not be a host entry or main")
            } else {
                None
            };
            if let Some(why) = bad {
                let short = f.name.rsplit("::").next().unwrap_or(&f.name);
                // SD-LANG-10: a lemma cannot be the entry point or a host entry, so the hint names a new lemma
                // instead of repeating the entry's name
                let fix = if host || f.name == "main" {
                    format!("rename the lemma (for example `lemma fn {}_lemma(..) -> ()`) and keep `{}` an ordinary fn that calls it", short, short)
                } else {
                    format!(
                        "write `lemma fn {}(..) -> () requires .. ensures .. {{ .. }}`",
                        short
                    )
                };
                return Err(terr(
                    f.line,
                    f.col,
                    "lemma_signature",
                    format!("lemma {} must {}", f.name, why),
                    fix,
                ));
            }
        }
        self.used_effects = BTreeSet::new();
        self.clone_name = None;
        self.ckind = "requires";
        for r in f.requires.iter_mut() {
            self.expect(r, &boolt(), &scope, true, None)?;
        }
        let mut escope = scope.clone();
        if ret != unitt() {
            escope.insert(
                "result".to_string(),
                Entry {
                    ty: ret.clone(),
                    mutable: false,
                    kind: "result",
                },
            );
        }
        self.ckind = "ensures";
        for e in f.ensures.iter_mut() {
            self.expect(e, &boolt(), &escope, true, None)?;
        }
        self.ckind = "decreases";
        if let Some(d) = f.decreases.as_mut() {
            // G9 A0: scalar measure over the parameters only (no result)
            self.expect_measure(d, &scope, true)?;
        }
        self.ckind = "code";
        if f.foreign.is_some() {
            if ret.is_collection() && !f.effects.iter().any(|e| e == "alloc") {
                // G6b: an owned result allocates
                let mut all: BTreeSet<String> = f.effects.iter().cloned().collect();
                all.insert("alloc".to_string());
                let joined = all.into_iter().collect::<Vec<_>>().join(", ");
                return Err(PruvError::new(
                    "effect",
                    f.line,
                    f.col,
                    "missing_effect",
                    format!(
                        "trusted rust fn {} returns {} and must declare `alloc`",
                        fname,
                        format_type(&ret)
                    ),
                    format!("add `! {}` after the return type", joined),
                ));
            }
            return Ok(()); // a trusted rust fn has no body to check
        }
        let mut body_scope = scope.clone();
        self.block(&mut f.body, &mut body_scope)?;
        f.products.extend(std::mem::take(&mut self.products));
        if ret != unitt() && !ends_in_return(&f.body) {
            return Err(terr(
                f.line,
                f.col,
                "missing_return",
                format!("function {} may reach its end without returning", fname),
                "end every path with `return ...;`",
            ));
        }
        // SD-LANG-13 (A10): a missing effect is reported after the ownership check, so a program that is wrong
        // for both reasons names the ownership reason first (`Some(p)` of a read parameter is `type/foreign_move`,
        // whether or not the copy it implies would allocate)
        let mut missing_effect: Option<PruvError> = None;
        for e in &self.used_effects {
            if !f.effects.contains(e) {
                let mut all: BTreeSet<String> = f.effects.iter().cloned().collect();
                all.extend(self.used_effects.iter().cloned());
                let joined = all.into_iter().collect::<Vec<_>>().join(", ");
                missing_effect = Some(PruvError::new(
                    "effect",
                    f.line,
                    f.col,
                    "missing_effect",
                    format!("function {} uses effect `{}` but does not declare it", fname, e),
                    match (&self.clone_name, e.as_str()) {
                        (Some(n), "alloc") if !n.is_empty() => format!("add `! {}` after the return type, or write `move {}` to hand it over without a copy", joined, n),
                        _ => format!("add `! {}` after the return type", joined),
                    },
                ));
                break;
            }
        }
        let aggregates = self.decls.keys().filter(|n| {
            let ty = GType::from_key(n);
            self.collection_aggregate(&ty) || self.recursive_vec_element(&ty) || self.plain_collection_struct(&ty)
                // GAPFIX-16: `Some(e)` of a plain owned enum moves it (a later use is a use after move)
                || self.is_extended(&ty) && self.plain_owned_enum(&ty)
                || host && f.params.iter().any(|p| p.ty == **n) && (crate::llvmgen::host_enum(&self.tt,n).is_some() || crate::llvmgen::host_tuple(&self.tt,n).is_some())
        }).cloned().collect();
        // R-6e-31g: an Option over an owned aggregate or plain collection struct is an owned local too (an alias
        // without `move` would copy a non-Copy Rust value)
        let mut aggregates: HashSet<String> = aggregates;
        let opts: Vec<String> = aggregates
            .iter()
            .filter(|n| {
                let t = GType::from_key(n);
                // a Copy record (no extended field, e.g. only `[i64; 2]`) stays a plain value inside the option
                self.is_extended(&t)
                    && (self.owned_aggregate(&t)
                        || self.plain_collection_struct(&t)
                        || self.plain_owned_enum(&t))
            })
            .map(|n| mk_option(GType::from_key(n)).to_key())
            .collect();
        aggregates.extend(opts);
        if self.entry_owned_sum {
            aggregates.insert(f.ret.clone());
        }
        // G-DB16-1 / G-R09-4: non-generic user enums and structs, tracked as owned locals so a binder move or a
        // consuming field move can consume them
        let enums: HashSet<String> = self
            .decls
            .iter()
            .filter(|(_, d)| match d {
                TypeDecl::Enum(e) => e.tparams.is_empty(),
                TypeDecl::Struct(s) => s.tparams.is_empty(),
            })
            .map(|(n, _)| n.clone())
            .collect();
        let variants: HashMap<(String, String), Vec<String>> = self
            .decls
            .iter()
            .filter_map(|(n, d)| match d {
                TypeDecl::Enum(e) if e.tparams.is_empty() => Some((n, e)),
                _ => None,
            })
            .flat_map(|(n, e)| {
                e.variants.iter().map(move |v| {
                    (
                        (n.clone(), v.name.clone()),
                        v.fields.iter().map(|f| f.ty.clone()).collect(),
                    )
                })
            })
            .collect();
        // For ownership analysis a replaced array starts live, like a take
        // parameter. Only the RHS that restores it may consume it.
        let mut moved = HashSet::new();
        if f.params
            .iter()
            .any(|p| p.mode_pos.is_some() && GType::from_key(&p.ty).is_array())
        {
            crate::foreign_shim::walk_stmts(&f.body, &mut |node| {
                if let crate::foreign_shim::Node::Expr(Expr::Move(m)) = node {
                    if m.fields.is_empty() {
                        moved.insert(m.name.clone());
                    }
                }
            });
        }
        if f.params.iter().any(|p| {
            p.mode_pos.is_some() && GType::from_key(&p.ty).is_array() && moved.contains(&p.name)
        }) {
            let mut owned = f.clone();
            for p in &mut owned.params {
                p.take |= p.mode_pos.is_some()
                    && GType::from_key(&p.ty).is_array()
                    && moved.contains(&p.name);
            }
            check_ownership(
                &owned,
                &self.handles,
                &self.takes,
                &aggregates,
                &enums,
                &variants,
            )?;
        } else {
            check_ownership(
                f,
                &self.handles,
                &self.takes,
                &aggregates,
                &enums,
                &variants,
            )?;
        }
        match missing_effect {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    // ---- statements ----
    fn block(&mut self, stmts: &mut Vec<Stmt>, scope: &mut Scope) -> Res<()> {
        let mut i = 0;
        while i < stmts.len() {
            if let Stmt::Match(m) = &stmts[i] {
                if m.form != MatchForm::Match
                    && matches!(&m.scrutinee, Expr::Call(c) if c.name == "vec_pop_front" && !self.funcs.contains_key(&c.name))
                {
                    return Err(terr(
                        m.line,
                        m.col,
                        "foreign_contract",
                        "vec_pop_front is only allowed as a direct match scrutinee",
                        "",
                    ));
                }
                if m.arms.iter().any(|a| arm_guard_of(&a.body).is_some()) {
                    // P9a-7: a guard is a test of the decision tree; slice and tuple arms have no tree
                    if let Some(a) = m.arms.iter().find(|a| {
                        slice_arm_shape(&a.ctor).is_some()
                            || matches!(a.ctor.as_str(), "()" | "@product")
                    }) {
                        return Err(terr(a.line, a.col, "match_guard",
                            "a match guard follows a variant, literal or `_` pattern; a slice or tuple pattern has none",
                            "test the condition with an if inside the arm"));
                    }
                    let sts = self.pattern_match(m, scope)?;
                    stmts.splice(i..i + 1, sts);
                    continue;
                }
                if m.arms.iter().any(|a| slice_arm_shape(&a.ctor).is_some()) {
                    let one = m.arms.len() == 1;
                    let st = self.slice_match(m, scope)?;
                    if one && i + 1 == stmts.len() {
                        // a lone `[..]`/`[rest @ ..]` arm as the last statement is spliced in place, as tuple_match is
                        let Stmt::If(w) = st else {
                            unreachable!("slice_match builds an if")
                        };
                        stmts.pop();
                        stmts.extend(w.then);
                    } else {
                        stmts[i] = st;
                    }
                    continue;
                }
                if m.arms.iter().any(|a| a.ctor == "@product") {
                    let (mut prefix, tree) = self.product_tree(m, scope, true)?;
                    let bodies = m.arms.iter().map(|a| a.body.clone()).collect::<Vec<_>>();
                    let count = bodies.len();
                    prefix.extend(pat_stmts(
                        &tree,
                        &m.scrutinee,
                        &bodies,
                        &vec![Vec::new(); count],
                        &vec![None; count],
                        m.line,
                        m.col,
                    )?);
                    stmts.splice(i..i + 1, prefix);
                    continue;
                }
                if Self::has_ext_pattern(
                    m.arms
                        .iter()
                        .map(|a| (a.ctor.as_str(), a.binders.as_slice())),
                ) {
                    let sts = self.pattern_match(m, scope)?;
                    stmts.splice(i..i + 1, sts);
                    continue;
                }
                if m.arms.iter().any(|a| a.ctor == "()") {
                    let st = self.tuple_match(m, scope)?;
                    if i + 1 == stmts.len() {
                        // the last statement: its lets end with the block anyway, so they are spliced in place
                        let Stmt::If(w) = st else {
                            unreachable!("tuple_match builds an if")
                        };
                        stmts.pop();
                        stmts.extend(w.then);
                    } else {
                        stmts[i] = st;
                    }
                    continue;
                }
            }
            if let Stmt::Assign(s) = &stmts[i] {
                if !s.deref && has_try(&s.value) {
                    // G-LG13-6: the target passed inout inside a statement with a `?`
                    fn inout_of(e: &Expr, name: &str) -> Option<(i64, i64)> {
                        if let Expr::InoutArg(a) = e {
                            if matches!(field_place(&a.expr).0, Expr::Var(v) if v.name == name) {
                                return Some((a.line, a.col));
                            }
                        }
                        crate::refine::kids(e)
                            .into_iter()
                            .find_map(|k| inout_of(k, name))
                    }
                    if let Some((line, col)) = inout_of(&s.value, &s.name) {
                        return Err(terr(
                            line,
                            col,
                            "inout_context",
                            format!(
                                "{} is passed inout and also mentioned elsewhere in this statement",
                                s.name
                            ),
                            "use a separate statement for the inout call",
                        ));
                    }
                }
            }
            let site = match &stmts[i] {
                Stmt::Let(s) if !s.ghost => Some(&s.value),
                Stmt::Assign(s)
                    if !s.deref && scope.get(&s.name).is_none_or(|entry| entry.kind == "local") =>
                {
                    Some(&s.value)
                }
                Stmt::ExprStmt(s) => Some(&s.expr),
                Stmt::Return(s) => s.value.as_ref(),
                Stmt::If(s) => Some(&s.cond),
                _ => None,
            };
            if let Some((path, temps)) = site.and_then(find_try) {
                let short = {
                    let (_, _, mut node) = Self::try_site_mut(&mut stmts[i]);
                    for &k in &path {
                        node = kid_mut(node, k);
                    }
                    matches!(node, Expr::Binary(_))
                };
                if short {
                    // LG15: checked on the statement before its temporaries
                    self.try_short_check(&mut stmts[i], &path, scope)?;
                }
                // LG14 (G-LG13-1): bind the earlier operands first; LG21 (G-LG20-3): try_temps also runs its split
                // and effect checks on a statement with nothing to bind
                let lets = self.try_temps(&mut stmts[i], temps, scope)?;
                if !lets.is_empty() {
                    stmts.splice(i..i, lets);
                    continue;
                }
                if short {
                    // LG15 (G-LG13-2): the operator becomes a nested if
                    let lowered = self.try_short(&mut stmts[i], &path, scope)?;
                    stmts.splice(i..i, lowered);
                    continue;
                }
                let rest = stmts.split_off(i + 1);
                let stmt = stmts.pop().unwrap();
                stmts.push(Stmt::Match(self.lower_try(stmt, rest, path, scope)?));
                break;
            }
            let (prefix, tail) = stmts.split_at_mut(i + 1);
            // R-6o-8: a reveal block's end marker runs no code, so the statement after a jump is the one past it
            self.stmt(
                &mut prefix[i],
                scope,
                tail.iter().find(|s| !is_reveal_end(s)),
            )?;
            i += 1;
        }
        Ok(())
    }

    fn try_position_error(line: i64, col: i64) -> PruvError {
        terr(line, col, "try_position",
            "`?` is only allowed in the value of a let, a local assignment or a return, an expression statement or an if \
             condition, and not in a quantifier, in the right operand of ==>, in the right operand of && / || when \
             the statement passes inout or the operator holds a quantifier or a subview or moves a name used outside it \
             (or uses one moved outside it, or a binding of a type that is not a value used again), or after an operand evaluated before it that cannot be bound to a temporary (one with inout, \
             a quantifier, a move of a name used again or a type that is not a value)",
            "bind the value with `let x: T = e?;` first (for a Result<(), E>, write `e?;` as a statement)")
    }

    fn check_try_position(e: &Expr, line: i64, col: i64) -> Res<()> {
        if matches!(e, Expr::Unary(u) if u.op == "?") {
            return Err(Self::try_position_error(line, col));
        }
        for child in crate::refine::kids(e) {
            Self::check_try_position(child, line, col)?;
        }
        Ok(())
    }

    /// The line, column and lowered expression of a statement find_try looks at.
    fn try_site_mut(stmt: &mut Stmt) -> (i64, i64, &mut Expr) {
        match stmt {
            Stmt::Let(s) => (s.line, s.col, &mut s.value),
            Stmt::Assign(s) => (s.line, s.col, &mut s.value),
            Stmt::ExprStmt(s) => (s.line, s.col, &mut s.expr),
            Stmt::Return(s) => (s.line, s.col, s.value.as_mut().unwrap()),
            Stmt::If(s) => (s.line, s.col, &mut s.cond),
            _ => unreachable!(),
        }
    }

    /// LG14 (G-LG13-1): `let __pruv_try_tN: T = k;` for each operand k evaluated before the statement's first `?`, in
    /// evaluation order, with k replaced by the fresh local in stmt; T is a value type or, per LG18 (G-LG14-1), an owned call result or move
    /// that find_try admitted as a direct user-call argument. Python `try_temps`.
    fn try_temps(
        &mut self,
        stmt: &mut Stmt,
        temps: Vec<Vec<usize>>,
        scope: &Scope,
    ) -> Res<Vec<Stmt>> {
        fn has_inout(e: &Expr) -> bool {
            matches!(e, Expr::InoutArg(_)) || crate::refine::kids(e).into_iter().any(has_inout)
        }
        let inout = has_inout(Self::try_site_mut(stmt).2);
        let (line0, col0, _) = Self::try_site_mut(stmt);
        let effect = |me: &Self, e: &Expr| -> bool {
            let mut cs = Vec::new();
            expr_calls(e, &mut cs);
            cs.into_iter().any(|c| {
                c.name == "print"
                    || match me.funcs.get(&c.name) {
                        Some(f) => f.effects.iter().any(|x| x != "alloc"),
                        None => catalog_fn(&c.name)
                            .is_some_and(|f| f.effects.iter().any(|x| x != "alloc")),
                    }
            })
        };
        {
            let root: &Expr = Self::try_site_mut(stmt).2;
            fn walk<'a>(
                e: &'a Expr,
                parent: Option<(&'a Expr, usize)>,
                out: &mut Vec<(&'a Expr, Option<(&'a Expr, usize)>)>,
            ) {
                out.push((e, parent));
                for (i, k) in crate::refine::kids(e).into_iter().enumerate() {
                    walk(k, Some((e, i)), out);
                }
            }
            let mut all = Vec::new();
            walk(root, None, &mut all);
            let mut parts: Vec<&Expr> = temps
                .iter()
                .map(|path| path.iter().fold(root, |n, &i| crate::refine::kids(n)[i]))
                .collect();
            let tries: Vec<&Expr> = all
                .iter()
                .filter_map(|(x, _)| match x {
                    Expr::Unary(u) if u.op == "?" => Some(&*u.operand),
                    _ => None,
                })
                .collect();
            if inout && tries.iter().any(|q| effect(self, q)) {
                return Err(Self::try_position_error(line0, col0));
            }
            parts.extend(tries);
            // LG18 (G-LG14-2 b): a part (temporary or `?` operand) mentioning a binding of a type that is not a value
            // type, mentioned again outside the part in a call holding the part, is type/try_position unless that
            // mention is a direct argument of a borrowed parameter of a user function: nested calls share the
            // outermost call's borrow track and lowering moves the part out of it. Python `try_split_check`.
            for part in parts {
                let mut inside = Vec::new();
                walk(part, None, &mut inside);
                let has = |x: &Expr| inside.iter().any(|(y, _)| std::ptr::eq(*y, x));
                fn named(x: &Expr) -> Option<&str> {
                    match x {
                        Expr::Var(v) => Some(v.name.as_str()),
                        Expr::Move(m) => Some(m.name.as_str()),
                        _ => None,
                    }
                }
                let names: Vec<&str> = inside
                    .iter()
                    .filter_map(|(x, _)| named(x))
                    .filter(|n| scope.get(*n).is_some_and(|e| !self.try_value(&e.ty)))
                    .collect();
                for (c, _) in &all {
                    if !matches!(c, Expr::Call(_)) {
                        continue;
                    }
                    let mut sub = Vec::new();
                    walk(c, None, &mut sub);
                    if !sub.iter().any(|(y, _)| std::ptr::eq(*y, part)) {
                        continue;
                    }
                    for (x, _) in &sub {
                        let Some(n) = named(x) else { continue };
                        if has(x) || !names.contains(&n) {
                            continue;
                        }
                        let parent = all
                            .iter()
                            .find(|(y, _)| std::ptr::eq(*y, *x))
                            .and_then(|(_, p)| *p);
                        let ok = match (x, parent) {
                            (Expr::Var(_), Some((Expr::Call(p), i))) => {
                                match (self.funcs.get(&p.name), self.takes.get(&p.name)) {
                                    (Some(f), Some(takes)) => {
                                        !f.foreign
                                            && i < f.params.len()
                                            && i < takes.len()
                                            && !takes[i]
                                    }
                                    // LG21 (G-LG20-3): with nothing bound, a builtin's borrowed argument (`len(s)`) also
                                    // only reads the name after the `?` operand ran; string_to_str consumes a String
                                    // error binder and is not a read
                                    (None, _) if temps.is_empty() => {
                                        p.name != "string_to_str"
                                            && catalog_fn(&p.name).is_none_or(|f| {
                                                i < f.params.len() && !f.params[i].take
                                            })
                                    }
                                    _ => false,
                                }
                            }
                            _ => false,
                        };
                        if !ok {
                            return Err(Self::try_position_error(line0, col0));
                        }
                    }
                }
            }
        }
        let mut lets = Vec::new();
        for path in temps {
            let parent_name = {
                let (_, _, mut p) = Self::try_site_mut(stmt);
                for &i in &path[..path.len() - 1] {
                    p = kid_mut(p, i);
                }
                match p {
                    Expr::Call(c) => Some(c.name.clone()),
                    _ => None,
                }
            };
            let j = *path.last().unwrap();
            let (line, col, mut rhs) = Self::try_site_mut(stmt);
            for i in path {
                rhs = kid_mut(rhs, i);
            }
            let mut probe = rhs.clone();
            self.ckind = "code";
            self.boundary = None;
            let t = self.expr(&mut probe, scope, false)?;
            if t == unitt() {
                return Err(Self::try_position_error(line, col));
            }
            // LG18 (G-LG14-2 a): a call with effects before the inout call is inout_context unlowered
            if inout && effect(self, rhs) {
                return Err(Self::try_position_error(line, col));
            }
            let mut take = false;
            if !self.try_value(&t) {
                // LG18 (G-LG14-1): an operand of an owned type (Vec, HashMap, String) may be bound only when it is a
                // call result (not subview) or a plain move passed directly as an argument of a non-foreign user
                // function to a take parameter of exactly its type: the temporary is moved into the same call, so it
                // is consumed where the value was (a borrowed parameter would drop it at the end of the block, and a
                // coercion such as Vec to [T] applies to places only). Python `try_owned_temp`.
                let f = parent_name.as_ref().and_then(|n| {
                    self.funcs
                        .get(n)
                        .map(|f| (f.clone(), self.takes.get(n).cloned()))
                });
                let ok = match &f {
                    Some((f, Some(takes)))
                        if !f.foreign
                            && j < f.params.len()
                            && j < takes.len()
                            && takes[j]
                            && f.params[j] == t
                            && t.owner.is_none()
                            && matches!(
                                t.name.as_str(),
                                "vec" | "vecdeque" | "hashmap" | "string"
                            ) =>
                    {
                        take = true;
                        match &*rhs {
                            Expr::Call(c) => c.name != "subview",
                            Expr::Move(m) => m.fields.is_empty(),
                            _ => false,
                        }
                    }
                    _ => false,
                };
                // LG19 (G-LG18-4): a lifted call result is bound only when its own arguments create no owned
                // temporary: the `let` would drop a value the call borrowed at its end, before the `?` operand runs,
                // instead of at the end of the statement. Python `try_owned_temp`.
                let plain = !ok
                    || match &probe {
                        Expr::Call(c) => c.args.iter().all(|a| self.try_plain_arg(a)),
                        _ => true,
                    };
                if !ok || !plain {
                    return Err(Self::try_position_error(line, col));
                }
            } else if !crate::refine::kids(&probe)
                .into_iter()
                .all(|a| self.try_plain_arg(a))
            {
                // LG20 (G-LG19-1): a value temporary follows the same rule: `lend(mk(2), 0)` is an i64, but the
                // String `mk(2)` that `lend` borrows would be dropped at the end of the temporary's `let`, before
                // the `?` operand runs. Python `try_temps`.
                return Err(Self::try_position_error(line, col));
            }
            let name = format!("{TRY_TEMP}{}", self.try_count);
            self.try_count += 1;
            let new = if take {
                Expr::Move(Move {
                    line,
                    col,
                    name: name.clone(),
                    fields: Vec::new(),
                    ty: None,
                })
            } else {
                Expr::Var(Var {
                    line,
                    col,
                    name: name.clone(),
                    ty: None,
                })
            };
            let k = std::mem::replace(rhs, new);
            lets.push(Stmt::Let(Let {
                ghost: false,
                borrowed: false,
                line,
                col,
                name,
                mutable: false,
                ty: t.to_key(),
                value: k,
                refine: None,
            }));
        }
        Ok(lets)
    }

    /// LG19 (G-LG18-4): a is a move, an int / bool literal, a place (a binding or a field of one), or an operator or
    /// index whose operands are all plain in this sense, so evaluating it creates no temporary that needs a drop.
    /// Syntactic, without a standalone type check (an argument may need its parameter's borrow context); a string
    /// literal is not plain (the generated code may build a String from it). LG20 (G-LG19-3): any other node (a call)
    /// whose type, as the typed copy of the temporary already recorded it, is a value type and whose operands are all
    /// plain is plain too: its result needs no drop and it creates no other value. Python `try_plain_arg`.
    fn try_plain_arg(&self, a: &Expr) -> bool {
        if matches!(a, Expr::Move(_) | Expr::IntLit(_) | Expr::BoolLit(_))
            || matches!(field_place(a).0, Expr::Var(_))
        {
            return true;
        }
        let kids_plain = || {
            crate::refine::kids(a)
                .into_iter()
                .all(|k| self.try_plain_arg(k))
        };
        match a {
            Expr::Unary(u) if u.op == "?" => false,
            Expr::Unary(_) | Expr::Binary(_) | Expr::Index(_) => kids_plain(),
            _ => match expr_ty(a) {
                Some(k) => GType::try_from_key(k).is_ok_and(|t| self.try_value(&t)) && kids_plain(),
                None => false,
            },
        }
    }

    /// LG15 (G-LG13-2): `let mut __pruv_try_tN: bool = D; if C { __pruv_try_tN = R; }` for the operator node `L op R`
    /// at path whose right operand R holds the statement's first `?`, with the node replaced by the fresh local in
    /// stmt: D, C = false, L for &&; true, !L for ||. The assignment is a lowered position, so the `?` in R is lowered
    /// there and runs only when R runs, as in the hand-written nested if. A binding of a type that is not a value type
    /// mentioned in the operator and mentioned again in the statement is type/try_position: splitting the statement
    /// would hide a borrow or an implicit move between the two mentions. Python `try_short`.
    /// LG15: type/try_position when the operator at path mentions a binding whose declared type is not a value type
    /// and the statement mentions it again. Called on the statement before its LG14 temporaries are bound (a
    /// temporary would hide a borrow in an earlier operand) and again before the lowering.
    fn try_short_check(&mut self, stmt: &mut Stmt, path: &[usize], scope: &Scope) -> Res<()> {
        let (line, col, mut node) = Self::try_site_mut(stmt);
        let root = node.clone();
        for &k in path {
            node = kid_mut(node, k);
        }
        fn names(e: &Expr, out: &mut Vec<String>) {
            match e {
                Expr::Var(x) => out.push(x.name.clone()),
                Expr::Move(x) => out.push(x.name.clone()),
                _ => {}
            }
            for k in crate::refine::kids(e) {
                names(k, out);
            }
        }
        let mut used = Vec::new();
        names(node, &mut used);
        let mut all = Vec::new();
        names(&root, &mut all);
        for n in used {
            if let Some(entry) = scope.get(&n) {
                if all.iter().filter(|x| **x == n).count() > 1 && !self.try_value(&entry.ty) {
                    return Err(Self::try_position_error(line, col));
                }
            }
        }
        Ok(())
    }

    fn try_short(&mut self, stmt: &mut Stmt, path: &[usize], scope: &Scope) -> Res<Vec<Stmt>> {
        self.try_short_check(stmt, path, scope)?;
        let (line, col, mut node) = Self::try_site_mut(stmt);
        for &k in path {
            node = kid_mut(node, k);
        }
        let name = format!("{TRY_TEMP}{}", self.try_count);
        self.try_count += 1;
        let Expr::Binary(b) = std::mem::replace(
            node,
            Expr::Var(Var {
                line,
                col,
                name: name.clone(),
                ty: None,
            }),
        ) else {
            unreachable!()
        };
        let cond = if b.op == "||" {
            Expr::Unary(Unary {
                line,
                col,
                op: "!".into(),
                operand: b.left,
                ty: None,
            })
        } else {
            *b.left
        };
        let init = Expr::BoolLit(BoolLit {
            line,
            col,
            value: b.op != "&&",
            ty: None,
        });
        Ok(vec![
            Stmt::Let(Let {
                ghost: false,
                borrowed: false,
                line,
                col,
                name: name.clone(),
                mutable: true,
                ty: boolt().to_key(),
                value: init,
                refine: None,
            }),
            Stmt::If(If {
                capacity_guard: false,
                line,
                col,
                cond,
                then: vec![Stmt::Assign(Assign {
                    line,
                    col,
                    name,
                    value: *b.right,
                    deref: false,
                })],
                els: Vec::new(),
            }),
        ])
    }

    fn lower_try(
        &mut self,
        mut stmt: Stmt,
        mut rest: Vec<Stmt>,
        path: Vec<usize>,
        scope: &mut Scope,
    ) -> Res<Match> {
        let whole = path.is_empty();
        let (line, col, mut rhs) = Self::try_site_mut(&mut stmt);
        for i in path {
            rhs = kid_mut(rhs, i);
        }
        let n = self.try_count;
        self.try_count += 1;
        let ok = format!("__pruv_try_v{n}");
        let err = format!("__pruv_try_e{n}");
        let var = |name: &str| {
            Expr::Var(Var {
                line,
                col,
                name: name.into(),
                ty: None,
            })
        };
        let Expr::Unary(u) = std::mem::replace(rhs, var(&ok)) else {
            unreachable!()
        };
        let mut scrutinee = *u.operand;
        Self::check_try_position(&scrutinee, line, col)?;
        self.ckind = "code";
        self.boundary = None;
        let ty = self.match_scrutinee(&mut scrutinee, scope)?;
        if ty.owner.is_some() || ty.name != "result" {
            return Err(terr(
                line,
                col,
                "try_operand",
                format!("`?` needs a Result operand, got {}", tn(&ty)),
                "use `?` only on a Result value",
            ));
        }
        if self.cur_ret.owner.is_some() || self.cur_ret.name != "result" {
            return Err(terr(
                line,
                col,
                "try_return",
                "`?` needs the enclosing function to return a Result",
                "return a Result or use an explicit match",
            ));
        }
        if ty.result_error() != self.cur_ret.result_error() {
            let actual = ty.result_error().cloned().unwrap_or_else(i64t);
            let expected = self.cur_ret.result_error().cloned().unwrap_or_else(i64t);
            return Err(terr(
                line,
                col,
                "try_error_type",
                format!(
                    "`?` error type {} does not match the function error type {}",
                    tn(&actual),
                    tn(&expected)
                ),
                "use an explicit match and convert the error",
            ));
        }
        let bare = whole && matches!(stmt, Stmt::ExprStmt(_));
        let unit = ty.args.first() == Some(&unitt());
        if unit && !bare {
            // LB8 R-6g7-1: the unit value of `e?` is only discarded
            return Err(Self::try_position_error(line, col));
        }
        if !bare {
            rest.insert(0, stmt);
        }
        let mut targs = self.cur_ret.args.clone();
        if targs.is_empty() {
            targs.push(i64t());
        }
        let ret = Expr::Ctor(Ctor {
            line,
            col,
            name: "Err".into(),
            arg: Some(Box::new(var(&err))),
            ty: None,
            targs: Some(targs),
            inst: None,
        });
        let mut lowered = Match {
            line,
            col,
            scrutinee,
            form: MatchForm::Match,
            els: Vec::new(),
            borrow: false,
            mutable_option: false,
            arms: vec![
                MatchArm {
                    line,
                    col,
                    enum_name: None,
                    ctor: "Ok".into(),
                    binders: if unit { vec![] } else { vec![ok] },
                    body: rest,
                    pats: Vec::new(),
                    pat_lets: 0,
                },
                MatchArm {
                    line,
                    col,
                    enum_name: None,
                    ctor: "Err".into(),
                    binders: vec![err],
                    body: vec![Stmt::Return(Return {
                        line,
                        col,
                        value: Some(ret),
                    })],
                    pats: Vec::new(),
                    pat_lets: 0,
                },
            ],
        };
        // The operand was already checked in match context.
        self.match_arms(&mut lowered, scope, ty)?;
        Ok(lowered)
    }

    /// A record field moves by a Rust partial move, never by mem::take through a borrowed place.
    /// Use the existing owned aggregate layouts: their emptied LLVM slots can be dropped in place.
    fn movable_record_field(&self, source: &Entry, m: &Move, ty: &GType) -> bool {
        self.is_extended(ty)
            && !crate::gtype::is_tuple_name(&ty.name)
            && matches!(source.kind, "local" | "take")
            && !self.arm_binders.contains(&m.name)
            && self.plain_move_record(&source.ty)
            && (self.plain_move_record(ty)
                && (self.owned_aggregate(ty) || self.plain_collection_struct(ty))
                || crate::llvmgen::host_enum(&self.tt, &ty.name).is_some())
    }

    fn plain_move_record(&self, ty: &GType) -> bool {
        self.struct_decl(&ty.name).is_some_and(|d| {
            d.tparams.is_empty()
                && d.host.is_none()
                && !d.sealed
                && !d.fields.iter().any(|f| f.borrowed)
        }) && !self.type_sccs.iter().any(|s| s.contains(&ty.name))
    }

    /// LG9 (G-LG8-1): `f(move d.a)` as a let initializer, call statement or return value, the field move a direct
    /// argument of a take parameter, consumes d like `let t = move d.a;` (no restore follows; no other argument
    /// mentions d). Python `field_move_arg`.
    fn field_move_arg(
        &self,
        call: &Call,
        scope: &Scope,
        next: Option<&Stmt>,
    ) -> Res<Option<(i64, i64)>> {
        fn count(e: &Expr, n: &mut usize) {
            if let Expr::Move(m) = e {
                if !m.fields.is_empty() {
                    *n += 1;
                }
            }
            for k in crate::refine::kids(e) {
                count(k, n);
            }
        }
        if !call
            .args
            .iter()
            .any(|arg| matches!(arg, Expr::Move(m) if !m.fields.is_empty()))
        {
            return Ok(None);
        }
        let mut n = 0;
        for arg in &call.args {
            count(arg, &mut n);
        }
        if n != 1 {
            return Ok(None);
        }
        let found = call.args.iter().enumerate().find_map(|(i, arg)| match arg {
            Expr::Move(m) if !m.fields.is_empty() => Some((i, m)),
            _ => None,
        });
        let Some((i, m)) = found else { return Ok(None) };
        let take = if let Some(takes) = self.takes.get(&call.name) {
            takes.get(i).copied().unwrap_or(false)
        } else {
            catalog_fn(&call.name)
                .and_then(|f| f.params.get(i).map(|p| p.take))
                .unwrap_or(false)
        };
        if !take
            || call
                .args
                .iter()
                .enumerate()
                .any(|(j, arg)| j != i && mentions(arg, &m.name))
        {
            return Ok(None);
        }
        self.check_borrow(m.line, m.col, &m.name, &m.fields)?;
        let source = self.lookup(m.line, m.col, &m.name, scope, &m.fields)?;
        // L-gaps M (R-6g8-5): an immutable local is a move source too (a Rust partial move)
        if !(source.kind == "local" || source.kind == "take") || self.arm_binders.contains(&m.name)
        {
            return Ok(None);
        }
        let mut ty = source.ty.clone();
        for field in &m.fields {
            if !self.is_struct(&ty) {
                return Ok(None);
            }
            ty = self.field_type(m.line, m.col, &ty, field)?;
        }
        if self.movable_record_field(&source, m, &ty) {
            return Ok(Some((m.line, m.col)));
        }
        if matches!(next, Some(Stmt::FieldAssign(r)) if r.name == m.name && r.fields == m.fields) {
            return Ok(None);
        }
        let typed = matches!(ty.to_key().as_str(), "string" | "str" | "vec<i64>" | "vec<bool>")
            || (ty.args.is_empty() && crate::typeinfo::is_array_name(&ty.name))
            || crate::gtype::is_tuple_name(&ty.name) // P6: a tuple component moves like a buffer field
            || ty.has_owned_value() // R-6e-31e (SD-LANG-8): an owned-payload option field moves like a String field
            // R-6g8-5b (SD-LANG-34): a Vec / VecDeque / HashMap / HashSet field moves out like a String field
            || ty.is_collection();
        Ok(typed.then_some((m.line, m.col)))
    }

    /// GAPFIX-33 (LMAPPLAN202-G1): one `move d.f` anywhere in a `return` value (`return Some(move h.name);`) whose root
    /// is named nowhere else in the value is a consuming partial move under the field_move_out root rules: nothing
    /// runs after the return, so the rest of `d` only drops (hand Rust `Some(h) => Some(h.name)`).
    fn return_field_move(&self, value: &Expr, scope: &Scope) -> Res<Option<(i64, i64)>> {
        // only a move the result owns qualifies: the value itself or a constructor argument (`Some(..)`, a struct or
        // enum literal) down from it. A move under a call argument (a take argument is field_move_arg's; a read one
        // stays refused), an index or an operator would leave the moved buffer unowned (GAPFIX-33 audit: a leak)
        fn collect<'a>(e: &'a Expr, out: &mut Vec<(&'a Move, bool)>, owned: bool) {
            if let Expr::Move(m) = e {
                if !m.fields.is_empty() {
                    out.push((m, !owned));
                }
            }
            let owned =
                owned && matches!(e, Expr::Ctor(_) | Expr::StructLit(_) | Expr::EnumCtor(_));
            for k in crate::refine::kids(e) {
                collect(k, out, owned);
            }
        }
        fn count(e: &Expr, name: &str) -> usize {
            let here = matches!(e, Expr::Var(x) if x.name == name)
                || matches!(e, Expr::Move(x) if x.name == name);
            usize::from(here)
                + crate::refine::kids(e)
                    .into_iter()
                    .map(|k| count(k, name))
                    .sum::<usize>()
        }
        let mut moves = Vec::new();
        collect(value, &mut moves, true);
        let [(m, false)] = moves[..] else {
            return Ok(None);
        };
        if count(value, &m.name) != 1 {
            return Ok(None);
        }
        let Some(source) = scope.get(&m.name) else {
            return Ok(None);
        };
        let mut ty = source.ty.clone();
        for field in &m.fields {
            if !self.is_struct(&ty) {
                return Ok(None);
            }
            ty = self.field_type(m.line, m.col, &ty, field)?;
        }
        self.field_move_out(&Expr::Move(m.clone()), &ty, None, scope, None)
    }

    fn field_move_out(
        &self,
        value: &Expr,
        ty: &GType,
        target: Option<(&str, &[String])>,
        scope: &Scope,
        next: Option<&Stmt>,
    ) -> Res<Option<(i64, i64)>> {
        let Expr::Move(m) = value else {
            return Ok(None);
        };
        if m.fields.is_empty() {
            return Ok(None);
        }
        self.check_borrow(m.line, m.col, &m.name, &m.fields)?;
        let source = self.lookup(m.line, m.col, &m.name, scope, &m.fields)?;
        // R-6g9-17: a borrowing payload binder moves only whole, before the view / read-parameter rules below
        if self.record_binders.contains(&m.name)
            && self
                .decls
                .get(&source.ty.name)
                .is_some_and(crate::borrowed::borrowing_struct)
        {
            return Err(terr(
                m.line,
                m.col,
                "borrow_signature",
                "a borrowing payload must move whole",
                "",
            ));
        }
        if self.ref_path(&source.ty, &m.fields) {
            return Err(terr(
                m.line,
                m.col,
                "array_alias",
                "a borrowed view cannot be moved",
                "",
            ));
        }
        // The ownership pass checks the RHS of a reinitialization with this path still moved,
        // even for a record literal immediately following the move.
        if target.is_none() && self.movable_record_field(&source, m, ty) {
            return Ok(Some((m.line, m.col)));
        }
        let typed = matches!(ty.to_key().as_str(), "string" | "str" | "vec<i64>" | "vec<bool>")
            || (ty.args.is_empty() && crate::typeinfo::is_array_name(&ty.name))
            || crate::gtype::is_tuple_name(&ty.name) // P6: a tuple component moves like a buffer field
            || ty.has_owned_value() // R-6e-31e (SD-LANG-8): an owned-payload option field moves like a String field
            // R-6g8-5b (SD-LANG-34): a Vec / VecDeque / HashMap / HashSet field moves out like a String field
            || ty.is_collection();
        let restored =
            matches!(next, Some(Stmt::FieldAssign(r)) if r.name == m.name && r.fields == m.fields);
        if typed
            && !restored
            && target.is_none()
            && (((source.kind == "local" || source.kind == "take") // L-gaps M (R-6g8-5): immutable local too
                && !self.arm_binders.contains(&m.name))
                // LB9 (R-6g8-4): or a struct binder of a consuming match (the arm owns the payload; see Match)
                || (source.kind == "local" && self.match_movable.contains(&m.name)))
        {
            // G-R09-4: `let t = move d.a;` of a `let mut` local record (LG9: or a take record parameter, which the
            // callee owns; LG9 G-LG8-1: any owned buffer field type, any field path) consumes d; foreign.rs marks d
            // moved
            return Ok(Some((m.line, m.col)));
        }
        if restored && typed && target.is_none() && !source.mutable && source.kind == "local" {
            // L-gaps M (R-6g8-5): restoring a field of an immutable local is an assignment to it (Rust E0594)
            let Some(Stmt::FieldAssign(r)) = next else {
                unreachable!()
            };
            return Err(terr(
                r.line,
                r.col,
                "immutable",
                format!("{} is not mutable", m.name),
                Self::immutable_fix(source.kind),
            ));
        }
        if !(source.mutable || matches!(source.kind, "inout" | "map_inout"))
            || !typed
            || target
                .is_some_and(|(name, fields)| name != m.name || paths_overlap(fields, &m.fields))
        {
            return Err(field_move_error(m));
        }
        let Some(Stmt::FieldAssign(restore)) = next else {
            return Err(field_move_error(m));
        };
        if restore.name != m.name || restore.fields != m.fields {
            return Err(field_move_error(m));
        }
        let chained = matches!(&restore.value, Expr::Move(other)
            if other.name == m.name && !other.fields.is_empty());
        let empty_option =
            ty.name == "option" && matches!(&restore.value, Expr::Ctor(c) if c.name == "None");
        if !(empty_option || matches!(&restore.value, Expr::Call(_) | Expr::Move(_)))
            || (!chained && mentions(&restore.value, &m.name))
        {
            return Err(field_move_error(m));
        }
        Ok(Some((m.line, m.col)))
    }

    fn lookup(
        &self,
        line: i64,
        col: i64,
        name: &str,
        scope: &Scope,
        path: &[String],
    ) -> Res<Entry> {
        if self
            .map_roots
            .iter()
            .any(|(root, held, _)| root == name && paths_overlap(path, held))
        {
            return Err(terr(
                line,
                col,
                "recursive_borrow",
                format!("cannot use {name} inside a mutable collection Some arm"),
                "",
            ));
        }
        match scope.get(name) {
            Some(v)
                if v.kind == "ghost"
                    && (!self.x_busy.is_empty()
                        || !self.ghost_init
                            && !matches!(
                                self.ckind,
                                "assert" | "invariant" | "decreases" | "lemma argument"
                            )) =>
            {
                Err(ghost_error(
                    line,
                    col,
                    "runtime_use",
                    format!("ghost local {name} is only available in proof expressions"),
                ))
            }
            Some(v) => Ok(v.clone()),
            None => Err(terr(
                line,
                col,
                "unknown_name",
                format!("unknown variable {}", name),
                "",
            )),
        }
    }

    fn immutable_fix(kind: &str) -> &'static str {
        if kind == "local" {
            "declare it with `let mut`"
        } else {
            "parameters are immutable; copy into a `let mut` local"
        }
    }

    /// Whether `t` names a declared struct (a type parameter never does).
    fn is_struct(&self, t: &GType) -> bool {
        t.owner.is_none() && self.tt.is_struct(&t.name)
    }

    fn is_enum(&self, t: &GType) -> bool {
        t.owner.is_none() && self.tt.is_enum(&t.name)
    }

    /// SD-LANG-3 R-6e-30: a non-generic, non-recursive, non-borrowing enum whose payload fields are integers, bool
    /// or such enums compares with `==` / `!=` in code, like hand Rust `#[derive(PartialEq)]` (tag, then the active
    /// variant's fields).
    fn code_eq_enum(&self, t: &GType) -> bool {
        self.is_enum(t)
            && t.args.is_empty()
            && !self.type_sccs.iter().any(|s| s.contains(&t.name))
            && !self.is_extended(t)
            && matches!(self.decls.get(&t.name), Some(TypeDecl::Enum(d)) if d.tparams.is_empty() && !d.borrowing
            && d.variants.iter().all(|v| v.fields.iter().all(|f| {
                let ft = GType::from_key(&f.ty);
                ft.int_width().is_some() || ft == boolt() || self.code_eq_enum(&ft)
            })))
    }

    /// SD-LANG-5 (R-6e-30c): `Option` / `Result` whose payloads are integers, `bool`, `()` or code-comparable enums
    /// (or such `Option` / `Result` again) compare with `==` in code: equal tags and equal payloads, Rust's derived
    /// `PartialEq`.
    fn code_eq_option(&self, t: &GType) -> bool {
        t.owner.is_none()
            // a bare `option` is the built-in `Option<i64>`
            && (t.name == "option" && t.args.len() <= 1 || t.name == "result" && t.args.len() == 2)
            && t.args.iter().all(|a| a.int_width().is_some() || *a == boolt() || *a == unitt()
                || self.code_eq_enum(a) || self.code_eq_option(a))
    }

    /// R-6g-1: the ordinary argument checks have already handled aliases within each call.
    fn check_inout_context(&self, exprs: &[&Expr], context: InoutContext<'_>) -> Res<()> {
        if !self.uses_inout {
            return Ok(());
        }
        let mut mentions = Vec::new();
        let mut calls = Vec::new();
        match context {
            InoutContext::Assign(name) => mentions.push((name, Vec::new())),
            InoutContext::PlaceAssignment(name, path) => mentions.push((name, path.to_vec())),
            _ => {}
        }
        for expr in exprs {
            place_mentions(expr, &mut mentions);
            inout_statement_calls(
                expr,
                matches!(context, InoutContext::WhileCondition),
                &mut calls,
            );
        }
        let mut effect_before = false;
        for (call, conditional) in calls {
            let f = self.funcs.get(&call.name);
            if f.is_some()
                || array_grow_builtin(&call.name)
                || matches!(
                    call.name.as_str(),
                    "set_insert"
                        | "set_remove"
                        | "map_remove"
                        | "map_take"
                        | "vec_clear"
                        | "vec_reverse"
                        | "vec_truncate"
                        | "vec_sort_by"
                        | "vec_sort_by_key"
                        | "vec_sort_unstable_by"
                        | "vec_sort_unstable_by_key"
                        | "vec_drain"
                        | "vec_remove"
                        | "vec_insert"
                        | "vec_pop_owned"
                        | "vec_reserve"
                        | "vec_extend_from_slice"
                        | "ev_read_into"
                        | "ev_proc_read_into"
                        | "swap"
                        | "replace"
                )
            {
                let marked: Vec<&crate::ast::InoutArg> = call
                    .args
                    .iter()
                    .filter_map(|arg| {
                        if let Expr::InoutArg(a) = arg {
                            Some(a)
                        } else {
                            None
                        }
                    })
                    .collect();
                if !marked.is_empty() {
                    for arg in &marked {
                        // L-gaps 8 (P10-M1): an element place `v[i]` of swap/replace writes v; the element places of
                        // this call are its only allowed mentions of v (their indexes cannot read v, see mem_index_call)
                        if let Expr::Index(ix) = &*arg.expr {
                            let Some(root) = place_root(&ix.array) else {
                                continue;
                            };
                            let own = marked
                                .iter()
                                .filter(|m| {
                                    matches!(&*m.expr,
                                Expr::Index(j) if place_root(&j.array) == Some(root))
                                })
                                .count();
                            if mentions.iter().filter(|(other, _)| *other == root).count() > own {
                                return Err(terr(arg.line, arg.col, "inout_context",
                                    format!("{} is passed inout and also mentioned elsewhere in this statement", root),
                                    "use a separate statement for the inout call"));
                            }
                            continue;
                        }
                        let (root, path) = field_place(&arg.expr);
                        let Expr::Var(root) = root else { continue };
                        let name = &root.name;
                        if mentions
                            .iter()
                            .filter(|(other, p)| *other == name && paths_overlap(&path, p))
                            .count()
                            > 1
                        {
                            return Err(terr(
                                arg.line,
                                arg.col,
                                "inout_context",
                                format!("{} is passed inout and also mentioned elsewhere in this statement", name),
                                "use a separate statement for the inout call",
                            ));
                        }
                    }
                    if conditional {
                        return Err(terr(
                            call.line,
                            call.col,
                            "inout_context",
                            "the inout call may be skipped or repeated",
                            "use a separate statement where the call must run once",
                        ));
                    }
                    if matches!(context, InoutContext::PlaceAssignment(..)) {
                        return Err(terr(
                            call.line,
                            call.col,
                            "inout_context",
                            "an inout call is not allowed in an element or field assignment",
                            "compute the call's result before the assignment",
                        ));
                    }
                    if effect_before {
                        return Err(terr(
                            call.line,
                            call.col,
                            "inout_context",
                            "an inout call is not allowed here because a call with effects runs before it",
                            "evaluate the earlier call in a separate statement",
                        ));
                    }
                }
                effect_before |=
                    f.is_some_and(|f| f.effects.iter().any(|effect| effect != "alloc"));
            } else if !effect_before {
                effect_before = call.name == "print"
                    || catalog_fn(&call.name)
                        .is_some_and(|f| f.effects.iter().any(|effect| effect != "alloc"));
            }
        }
        Ok(())
    }

    /// P4/P5: checks a loop body (a `for` loop keeps its binder read-only and its collection held).
    fn loop_body(&mut self, s: &mut While, scope: &mut Scope) -> Res<()> {
        let mut sc = scope.clone();
        match s.for_head.clone() {
            None => self.block(&mut s.body, &mut sc)?,
            Some(head) if head.slice => {
                // P15: a `zip` holds both collections read-only
                // P16: `iter_mut` does not hold its own collection (the parser already rejected other mentions of
                // it); the body writes it through the rewritten `P[K] = e`
                let first = usize::from(head.mutable);
                let n = head.kind.element_lets();
                if head.mutable {
                    // P16: the head borrows P mutably for the whole body, with or without a store in it, so it is
                    // checked as the element store `P[K] = P[K]` (a mutable place, no live view of P)
                    let (place, index) = for_element_read_at(&s.body, 0);
                    let Stmt::Let(read) = &s.body[0] else {
                        unreachable!("lowered for element binder")
                    };
                    let (root, path) = field_place(place);
                    let Expr::Var(root) = root else {
                        unreachable!("parser checks the for place")
                    };
                    let mut store = Stmt::IndexAssign(IndexAssign {
                        line: place.line(),
                        col: place.col(),
                        name: root.name.clone(),
                        index: index.clone(),
                        value: read.value.clone(),
                        elem_refine: None,
                        fields: path,
                    });
                    self.stmt(&mut store, &mut sc.clone(), None)?;
                }
                let held = self.for_holds.len();
                if head.kind == ForKind::Split {
                    let Stmt::Let(hi) = &s.body[0] else {
                        unreachable!("split offset")
                    };
                    if let Expr::Call(c) = &hi.value {
                        if c.name.ends_with("_ref") {
                            let (base, path) = field_place(&c.args[2]);
                            let Expr::Var(v) = base else {
                                unreachable!("split pattern place")
                            };
                            self.for_holds.push((v.name.clone(), path));
                        }
                    }
                }
                for k in first..n {
                    let (root, path) = for_collection(&s.body, k);
                    self.for_holds.push((root, path));
                }
                let r = self.block(&mut s.body, &mut sc);
                self.for_holds.truncate(held);
                r?;
            }
            Some(head) => {
                if let Some(e) = sc.get_mut(&head.var) {
                    e.mutable = false;
                }
                self.for_steps.push((s.line, s.col, head.counter));
                let r = self.block(&mut s.body, &mut sc);
                self.for_steps.pop();
                r?;
            }
        }
        Ok(())
    }

    /// P5: a `break`/`continue` needs a target loop it may leave, and ends its block.
    fn loop_jump(&self, j: &Jump, what: &str, next: Option<&Stmt>) -> Res<()> {
        let frame = match &j.label {
            None => self.loop_frames.last(),
            Some(l) => self
                .loop_frames
                .iter()
                .rev()
                .find(|(n, _, _, _)| n.as_ref() == Some(l)),
        };
        let Some(&(_, roots, iters, _)) = frame else {
            return Err(match &j.label {
                None => terr(
                    j.line,
                    j.col,
                    "loop_jump_outside",
                    format!("`{}` outside a while or for loop", what),
                    "use `break`/`continue` only inside a while or for loop body",
                ),
                Some(l) => terr(
                    j.line,
                    j.col,
                    "loop_label_unknown",
                    format!("no enclosing loop has the label '{}", l),
                    "label an enclosing loop with `'name: while` or `'name: for`",
                ),
            });
        };
        if self.map_iterations.len() > iters {
            return Err(terr(
                j.line,
                j.col,
                "loop_jump_map",
                format!("`{}` cannot leave a map iteration `for (k, v) in m`", what),
                "map iterations always visit every entry; use a flag in the invariant instead",
            ));
        }
        if self.map_roots.len() > roots {
            return Err(terr(
                j.line,
                j.col,
                "loop_jump_map",
                format!("`{}` cannot leave a mutable collection Some arm", what),
                "end the arm first, then break or continue after the match",
            ));
        }
        // the synthesized step of the innermost `for` follows a jump at the end of its body
        let step_next = match (next, self.loop_frames.last()) {
            (Some(Stmt::Assign(a)), Some((_, _, _, Some((l, c, head))))) => {
                a.line == *l && a.col == *c && a.name == head.counter
            }
            // R-6q-6c: the UTF-16 step is an `if` at the loop's position
            (Some(Stmt::If(i)), Some((_, _, _, Some((l, c, _))))) => i.line == *l && i.col == *c,
            _ => false,
        };
        if next.is_some() && !step_next {
            return Err(terr(
                j.line,
                j.col,
                "loop_jump_unreachable",
                format!("statements after `{}` in the same block never run", what),
                "remove them or move them before the jump",
            ));
        }
        Ok(())
    }

    fn stmt(&mut self, st: &mut Stmt, scope: &mut Scope, next: Option<&Stmt>) -> Res<()> {
        self.ckind = "code";
        self.boundary = None; // G5: only the statements below that allow a mutating call set it
        let target = match &*st {
            Stmt::Assign(s) => Some(s.name.as_str()),
            Stmt::IndexAssign(s) => Some(s.name.as_str()),
            Stmt::FieldAssign(s) => Some(s.name.as_str()),
            _ => None,
        };
        if let Some(name) = target.filter(|n| scope.get(*n).is_some_and(|p| p.kind == "ghost")) {
            let (line, col) = st.position();
            return Err(ghost_error(
                line,
                col,
                "mut",
                format!("cannot assign to ghost local {name}"),
            ));
        }
        let position = Self::check_try_position;
        match &*st {
            Stmt::Let(s) if !s.ghost => position(&s.value, s.line, s.col)?,
            Stmt::Let(_) => {}
            Stmt::Assign(s) => position(&s.value, s.line, s.col)?,
            Stmt::IndexAssign(s) => {
                position(&s.index, s.line, s.col)?;
                position(&s.value, s.line, s.col)?;
            }
            Stmt::FieldAssign(s) => position(&s.value, s.line, s.col)?,
            Stmt::If(s) => position(&s.cond, s.line, s.col)?,
            Stmt::While(s) => {
                for e in std::iter::once(&s.cond)
                    .chain(&s.invariants)
                    .chain([&s.decreases])
                {
                    position(e, s.line, s.col)?;
                }
            }
            Stmt::ForMap(s) => {
                for e in std::iter::once(&s.place).chain(&s.invariants) {
                    position(e, s.line, s.col)?;
                }
            }
            Stmt::Break(_) | Stmt::Continue(_) => {}
            Stmt::Return(s) => {
                if let Some(v) = &s.value {
                    position(v, s.line, s.col)?;
                }
            }
            Stmt::Assert(s) => position(&s.cond, s.line, s.col)?,
            Stmt::ExprStmt(s) => position(&s.expr, s.line, s.col)?,
            Stmt::Par(s) => {
                for call in &s.calls {
                    position(call, call.line(), call.col())?;
                }
            }
            Stmt::Match(s) => position(&s.scrutinee, s.line, s.col)?,
        }
        match st {
            Stmt::Let(s) => {
                if scope.contains_key(&s.name) {
                    return Err(terr(
                        s.line,
                        s.col,
                        "shadow",
                        format!("{} is already defined; shadowing is not allowed", s.name),
                        "use a new name",
                    ));
                }
                let sty = GType::from_key(&s.ty);
                self.reject_handle_args(s.line, s.col, &sty.args)?;
                if self.handle(&sty) && (s.ghost || s.borrowed || s.is_place()) {
                    return Err(terr(
                        s.line,
                        s.col,
                        "foreign_move",
                        "a handle needs an owning local",
                        "",
                    ));
                }
                if s.ghost {
                    return self.ghost_let(s, sty, scope);
                }
                if sty.contains_fixed_str()
                    && (!sty.is_fixed_str() || s.mutable || s.borrowed || s.is_place())
                {
                    return Err(fixed_str_position(s.line, s.col));
                }
                if s.is_place() {
                    let Expr::InoutArg(arg) = &mut s.value else {
                        unreachable!()
                    };
                    // R-6g9-6: a place alias would bypass the target's provenance check.
                    if self.check_place(&mut arg.expr, scope)? || self.borrowed_type_argument(&sty)
                    {
                        return Err(terr(
                            s.line,
                            s.col,
                            "place_binding",
                            "a place binding cannot hold a borrowed view or a borrowing struct",
                            "bind an owned field of it, or write the struct directly",
                        ));
                    }
                    scope.insert(
                        s.name.clone(),
                        Entry {
                            ty: sty,
                            mutable: true,
                            kind: "inout",
                        },
                    );
                    return Ok(());
                }
                if sty == unitt() {
                    return Err(terr(
                        s.line,
                        s.col,
                        "unit_let",
                        "cannot bind a () value",
                        "",
                    ));
                }
                if let Some((el, n)) = sty
                    .fixed_parts()
                    .filter(|(el, _)| crate::llvmgen::fieldless_enum(&self.tt, &el.name))
                {
                    crate::parser::fixed_size(s.line, s.col, el, n)?;
                } else if !crate::borrowed::key_table(s) {
                    self.check_type(s.line, s.col, &sty)?;
                }
                if !(self.entry_owned_sum && sty == self.cur_ret) {
                    self.ext_misuse(s.line, s.col, &sty, None)?;
                }
                self.boundary = boundary_of(&s.value);
                if !s.borrowed {
                    self.want_alloc(&s.value, &sty);
                }
                self.field_move = match &s.value {
                    Expr::Call(call) => self.field_move_arg(call, scope, next)?, // LG9 (G-LG8-1)
                    v => self.field_move_out(v, &sty, None, scope, next)?,
                };
                let record = crate::borrowed::is_record_view_list(s);
                let list = crate::borrowed::is_view_list(s) || record;
                let bytes = crate::borrowed::is_byte_view_list(s);
                let checked = if crate::borrowed::key_table(s) {
                    self.expect(&mut s.value, &sty, scope, false, None)
                        .map(|_| ())
                } else if list {
                    // R-6g9-10: a view list starts empty.
                    match &mut s.value {
                        Expr::Call(x)
                            if x.name == "vec_new"
                                && x.args.is_empty()
                                && !self.funcs.contains_key("vec_new")
                                && (record || crate::borrowed::is_view_list_targ(&x.targs)) =>
                        {
                            let written = x.targs.replace(sty.args.clone());
                            let r = self
                                .expect(&mut s.value, &sty, scope, false, None)
                                .map(|_| ());
                            if bytes || record {
                                // L3-VB: the code generators read the element kind back from `vec_new::<ref [u8]>`
                                if let Expr::Call(x) = &mut s.value {
                                    x.targs = written;
                                }
                            }
                            r
                        }
                        v => Err(terr(
                            v.line(),
                            v.col(),
                            "borrow_signature",
                            "a Vec<ref str> local starts as vec_new::<ref str>()",
                            "",
                        )),
                    }
                } else if s.borrowed
                    && sty.view_payload().is_none()
                    && (sty == strt() || sty.is_array())
                    && matches!(&s.value, Expr::Call(x) if ValueIf::matches(x))
                {
                    self.view_if(&mut s.value, &sty, scope)
                } else if s.borrowed && sty.view_payload().is_none() {
                    self.string_place_view_value(&mut s.value, &sty, scope, false)
                } else if s.borrowed
                    && crate::borrowed::is_option_str_view(&s.ty)
                    && place_root(&s.value).is_some()
                    && self.option_string_place(&s.value, scope)
                {
                    // SD-LANG-30 (R-6e-31l): `let o: Option<ref str> = P` views an `Option<String>` place (Rust
                    // `P.as_deref()`); the place is read, not moved, and stays frozen while `o` lives (R-6g9-8)
                    let r = self
                        .expect(
                            &mut s.value,
                            &GType::from_key("option<string>"),
                            scope,
                            false,
                            None,
                        )
                        .map(|_| ());
                    self.field_move = None;
                    r
                } else {
                    // R-6g9-3: a static text local is the literal's read-only global
                    self.static_lit =
                        matches!(s.value, Expr::StrLit(_)) && self.static_lets.contains(&s.name);
                    // LG7-12: so is each result arm of a static text local's value `if` / `match`
                    self.static_arms = crate::codegen::static_select(&s.value)
                        && self.static_lets.contains(&s.name);
                    Self::narrow_elem_read(&mut s.value, &sty, scope);
                    let r = self
                        .expect(&mut s.value, &sty, scope, false, None)
                        .map(|_| ());
                    self.static_lit = false;
                    self.static_arms = false;
                    r
                };
                self.field_move = None;
                checked?;
                self.check_inout_context(&[&s.value], InoutContext::Value)?;
                if !s.borrowed && (sty.is_array() || sty == strt()) {
                    self.array_source(s.line, s.col, &s.value, scope, false, &sty)?;
                }
                if !s.borrowed {
                    self.own(&s.value, scope)?;
                }
                let kind = if crate::borrowed::key_table(s) {
                    "local"
                } else if record {
                    "record_list"
                } else if bytes {
                    "view_list_u8"
                } else if list {
                    "view_list"
                } else if s.borrowed {
                    "ref_local"
                } else {
                    "local"
                };
                scope.insert(
                    s.name.clone(),
                    Entry {
                        ty: sty,
                        mutable: s.mutable,
                        kind,
                    },
                );
            }
            Stmt::Assign(s) => {
                let v = self.lookup(s.line, s.col, &s.name, scope, &[])?;
                if self.handle(&v.ty) {
                    return Err(terr(
                        s.line,
                        s.col,
                        "foreign_move",
                        "cannot reassign a handle",
                        "",
                    ));
                }
                self.check_borrow(s.line, s.col, &s.name, &[])?; // G9 A0
                let scalar_binder = v.scalar_mut_binder();
                let record_binder = v.kind == "map_inout"
                    && (self.collection_aggregate(&v.ty)
                        || self.recursive_vec_element(&v.ty)
                        || v.ty.is_text_option());
                let scalar_inout =
                    v.kind == "inout" && (v.ty.int_width().is_some() || v.ty == boolt());
                if s.deref && !(scalar_binder || record_binder) {
                    return Err(terr(
                        s.line,
                        s.col,
                        "type_mismatch",
                        "dereference requires a mutable scalar or record collection binder",
                        "",
                    ));
                }
                let array_inout = v.kind == "inout" && v.ty.is_array();
                let vec_inout = v.kind == "inout"
                    && v.ty.name == "vec"
                    && !self.borrowed_type_argument(&v.ty)
                    && !self
                        .nominal_slices
                        .get(&self.cur_name)
                        .is_some_and(|names| names.contains(&s.name));
                let map_inout = v.kind == "inout" && v.ty.name == "hashmap";
                if let Expr::Call(call) = &s.value {
                    if (vec_inout && call.name == "vec_push"
                        || map_inout && call.name == "map_insert")
                        && !self.funcs.contains_key(&call.name)
                        && matches!(call.args.first(), Some(Expr::Move(m)) if m.name == s.name && m.fields.is_empty())
                    {
                        if call.args.iter().skip(1).any(|arg| mentions(arg, &s.name)) {
                            return Err(terr(
                                s.line,
                                s.col,
                                "inout_alias",
                                if map_inout {
                                    "the key and value may not read the inout map"
                                } else {
                                    "the pushed element may not read the inout vector"
                                },
                                "",
                            ));
                        }
                        self.inout_collection_move =
                            Some((call.args[0].line(), call.args[0].col()));
                    }
                }
                // IW: a struct inout parameter is the caller's storage, so `x = e` replaces it whole (Rust `*x = e`)
                let struct_inout = v.kind == "inout" && !s.deref && self.is_struct(&v.ty);
                // GAPFIX-25: an inout String is the caller's buffer; `s = e` stores into it (Rust `*s = e`), and the
                // builder form `s = string_push_str(move s, t)` grows it in place
                let string_inout = v.kind == "inout"
                    && !s.deref
                    && v.ty.owner.is_none()
                    && v.ty.to_key() == "string";
                let for_step = self
                    .for_steps
                    .iter()
                    .any(|(l, c, n)| (*l, *c) == (s.line, s.col) && *n == s.name);
                if !(v.mutable
                    || scalar_binder
                    || record_binder
                    || scalar_inout
                    || array_inout
                    || vec_inout
                    || self.inout_collection_move.is_some()
                    || struct_inout
                    || string_inout
                    || for_step)
                {
                    if self.for_steps.iter().any(|(_, _, n)| *n == s.name) {
                        return Err(terr(
                            s.line,
                            s.col,
                            "immutable",
                            format!(
                                "the for loop variable {} cannot be assigned in the loop body",
                                s.name
                            ),
                            "copy it into a `let mut` local, or use a while loop",
                        ));
                    }
                    if matches!(v.kind, "inout" | "map_inout") {
                        // G5 A0: element stores are allowed, replacing the binding is not
                        return Err(terr(
                            s.line,
                            s.col,
                            "immutable",
                            format!("inout parameter {} cannot be reassigned as a whole", s.name),
                            format!(
                                "store elements with {}[i] = v, or copy into a `let mut` local",
                                s.name
                            ),
                        ));
                    }
                    return Err(terr(
                        s.line,
                        s.col,
                        "immutable",
                        format!("{} is not mutable", s.name),
                        Self::immutable_fix(v.kind),
                    ));
                }
                if record_binder
                    && (mentions(&s.value, &s.name)
                        || self.map_roots.iter().any(|(root, _, binders)| {
                            binders.contains(&s.name) && mentions(&s.value, root)
                        }))
                {
                    return Err(terr(
                        s.value.line(),
                        s.value.col(),
                        "recursive_borrow",
                        "a record replacement cannot mention its binder or a borrowed root",
                        "",
                    ));
                }
                self.boundary = boundary_of(&s.value);
                self.want_alloc(&s.value, &v.ty);
                self.array_replace = array_inout.then(|| s.name.clone());
                let checked = self.expect(&mut s.value, &v.ty, scope, false, None);
                self.array_replace = None;
                self.inout_collection_move = None;
                checked?;
                if record_binder
                    && !(v.ty.is_text_option() && matches!(&s.value, Expr::Ctor(_)))
                    && !matches!(
                        &s.value,
                        Expr::StructLit(_) | Expr::EnumCtor(_) | Expr::Call(_)
                    )
                    && !matches!(&s.value, Expr::Move(m) if m.fields.is_empty()
                        && scope.get(&m.name).is_some_and(|entry| matches!(entry.kind, "local" | "take")))
                {
                    return Err(terr(
                        s.value.line(),
                        s.value.col(),
                        "foreign_move",
                        "a record replacement needs a constructor, call result or move",
                        "",
                    ));
                }
                self.check_inout_context(&[&s.value], InoutContext::Assign(&s.name))?;
                if v.ty.is_array() || v.ty == strt() {
                    self.array_source(s.line, s.col, &s.value, scope, false, &v.ty)?;
                }
                self.own(&s.value, scope)?;
            }
            Stmt::IndexAssign(s) if !s.fields.is_empty() => {
                // LG4: `p.a.b[i] = e` -- the place is the field path of a mutable local / inout parameter
                let v = self.lookup(s.line, s.col, &s.name, scope, &s.fields)?;
                self.check_borrow(s.line, s.col, &s.name, &s.fields)?;
                let mut cur = v.ty.clone();
                for fname in &s.fields {
                    if cur.owner.is_some() {
                        return Err(terr(
                            s.line,
                            s.col,
                            "generic_operation",
                            format!(
                                "cannot assign field {}: {} is an abstract type parameter",
                                fname,
                                tn(&cur)
                            ),
                            "a type parameter has no fields",
                        ));
                    }
                    if !self.is_struct(&cur) {
                        return Err(terr(
                            s.line,
                            s.col,
                            "not_struct",
                            format!("cannot assign field {}: {} is not a struct", fname, tn(&cur)),
                            "field assignment paths run through structs only; assign the whole enum value instead",
                        ));
                    }
                    // R-6g9-6: a mutable struct can replace its views, but cannot write their elements.
                    if self.ref_field(&cur.name, fname) {
                        return Err(terr(
                            s.line,
                            s.col,
                            "immutable",
                            "a borrowed view is read-only",
                            "",
                        ));
                    }
                    cur = self.field_type(s.line, s.col, &cur, fname)?;
                }
                let place = format!("{}.{}", s.name, s.fields.join("."));
                if cur == strt() {
                    return Err(terr(
                        s.line,
                        s.col,
                        "immutable_string",
                        format!("{} is a str; its bytes cannot be changed", place),
                        "build a new str with substr() or copy() instead",
                    ));
                }
                let vec_elem = Self::vec_store_type(s, &cur)?;
                if vec_elem.is_none()
                    && !(cur.args.is_empty() && crate::typeinfo::is_array_name(&cur.name)
                        || cur.is_fixed())
                {
                    return Err(terr(
                        s.line,
                        s.col,
                        "not_array",
                        format!("{} is not an array", place),
                        "",
                    ));
                }
                if !v.mutable && !matches!(v.kind, "inout" | "map_inout") {
                    return Err(terr(
                        s.line,
                        s.col,
                        "immutable",
                        format!("{} is not mutable", s.name),
                        Self::immutable_fix(v.kind),
                    ));
                }
                self.expect_index(&mut s.index, scope, false)?;
                let owned_vec = vec_elem.is_some();
                let want_val = vec_elem.unwrap_or_else(|| elem_type(&cur));
                self.expect(&mut s.value, &want_val, scope, false, None)?;
                if owned_vec || Self::is_iteration_binder(&s.value, scope) {
                    self.own(&s.value, scope)?;
                }
                self.check_inout_context(
                    &[&s.index, &s.value],
                    InoutContext::PlaceAssignment(&s.name, &s.fields),
                )?;
            }
            Stmt::IndexAssign(s) => {
                self.check_iteration_borrow(s.line, s.col, &s.name, &[])?;
                let v = self.lookup(s.line, s.col, &s.name, scope, &[])?;
                if v.ty == strt() {
                    return Err(terr(
                        s.line,
                        s.col,
                        "immutable_string",
                        format!("{} is a str; its bytes cannot be changed", s.name),
                        "build a new str with substr() or copy() instead",
                    ));
                }
                let vec_elem = Self::vec_store_type(s, &v.ty)?;
                if vec_elem.is_some() {
                    self.check_borrow(s.line, s.col, &s.name, &[])?;
                }
                if vec_elem.is_none() && !v.ty.is_array() && !v.ty.is_fixed() {
                    return Err(terr(
                        s.line,
                        s.col,
                        "not_array",
                        format!("{} is not an array", s.name),
                        "",
                    ));
                }
                if !v.mutable && v.kind != "inout" {
                    // G5 A0: an inout parameter permits element stores
                    return Err(terr(
                        s.line,
                        s.col,
                        "immutable",
                        format!("array {} is read-only", s.name),
                        format!(
                            "use `let mut b: {} = copy({});` (needs alloc)",
                            tn(&v.ty),
                            s.name
                        ),
                    ));
                }
                self.expect_index(&mut s.index, scope, false)?;
                // G2 A5: stored value is bool for a bool array; G3: exactly T for a [T]
                let owned_vec = vec_elem.is_some();
                let want_val = vec_elem.unwrap_or_else(|| elem_type(&v.ty));
                Self::narrow_elem_read(&mut s.value, &want_val, scope);
                self.expect(&mut s.value, &want_val, scope, false, None)?;
                if owned_vec || Self::is_iteration_binder(&s.value, scope) {
                    self.own(&s.value, scope)?;
                }
                self.check_inout_context(
                    &[&s.index, &s.value],
                    InoutContext::PlaceAssignment(&s.name, &[]),
                )?;
            }
            Stmt::FieldAssign(s) => {
                let v = self.lookup(s.line, s.col, &s.name, scope, &s.fields)?;
                self.check_borrow(s.line, s.col, &s.name, &s.fields)?; // G9 A0
                let mut cur = v.ty.clone();
                let mut ref_target = false;
                for fname in &s.fields {
                    if cur.owner.is_some() {
                        return Err(terr(
                            s.line,
                            s.col,
                            "generic_operation",
                            format!(
                                "cannot assign field {}: {} is an abstract type parameter",
                                fname,
                                tn(&cur)
                            ),
                            "a type parameter has no fields",
                        ));
                    }
                    if !self.is_struct(&cur) {
                        return Err(terr(
                            s.line,
                            s.col,
                            "not_struct",
                            format!("cannot assign field {}: {} is not a struct", fname, tn(&cur)),
                            "field assignment paths run through structs only; assign the whole enum value instead",
                        ));
                    }
                    ref_target = self.ref_field(&cur.name, fname);
                    cur = self.field_type(s.line, s.col, &cur, fname)?;
                }
                // R-6g9-6: a ref field takes a view and the borrow pass checks its provenance.
                s.ref_store = ref_target
                    || self
                        .decls
                        .get(&cur.name)
                        .is_some_and(crate::borrowed::borrowing_struct);
                let moved = if ref_target {
                    None
                } else {
                    self.field_move_out(&s.value, &cur, Some((&s.name, &s.fields)), scope, next)?
                };
                if !v.mutable && !matches!(v.kind, "inout" | "map_inout") {
                    if let Some(m) = first_field_move(&s.value).filter(|m| m.name != s.name) {
                        self.check_borrow(m.line, m.col, &m.name, &m.fields)?;
                        self.lookup(m.line, m.col, &m.name, scope, &m.fields)?;
                        return Err(field_move_error(m));
                    }
                    return Err(terr(
                        s.line,
                        s.col,
                        "immutable",
                        format!("{} is not mutable", s.name),
                        Self::immutable_fix(v.kind),
                    ));
                }
                if ref_target {
                    self.view_value(&mut s.value, &cur, scope, false)?;
                    return self.check_inout_context(
                        &[&s.value],
                        InoutContext::PlaceAssignment(&s.name, &s.fields),
                    );
                }
                let saved = std::mem::replace(&mut self.field_move, moved);
                if matches!(v.kind, "local" | "inout" | "map_inout")
                    && (crate::gtype::key_is_owned_field(&cur.to_key(), &self.tt)
                        || self.state_collection(&cur))
                {
                    if let Expr::Call(call) = &s.value {
                        self.field_move = call.args.iter().enumerate().find_map(|(i, arg)| {
                            let Expr::Move(m) = arg else { return None };
                            if m.name != s.name || m.fields != s.fields {
                                return None;
                            }
                            let take = if let Some(takes) = self.takes.get(&call.name) {
                                takes.get(i).copied().unwrap_or(false)
                            } else {
                                catalog_fn(&call.name)
                                    .and_then(|f| f.params.get(i).map(|p| p.take))
                                    .unwrap_or(false)
                            };
                            (take
                                && !call
                                    .args
                                    .iter()
                                    .enumerate()
                                    .any(|(j, arg)| j != i && mentions(arg, &s.name)))
                            .then_some((m.line, m.col))
                        });
                    }
                }
                self.want_alloc(&s.value, &cur);
                let checked = self.expect(&mut s.value, &cur, scope, false, None);
                self.field_move = saved;
                checked?;
                self.check_inout_context(
                    &[&s.value],
                    InoutContext::PlaceAssignment(&s.name, &s.fields),
                )?;
                if cur.is_array() || cur == strt() {
                    // G9 A0: G2 explicit ownership for a buffer field
                    self.array_source(s.line, s.col, &s.value, scope, false, &cur)?;
                }
                self.own(&s.value, scope)?;
            }
            Stmt::If(s) => {
                if for_loop_of(s).is_some() {
                    self.for_types(s, scope)?;
                }
                self.expect(&mut s.cond, &boolt(), scope, false, Some("a condition"))?;
                self.check_inout_context(&[&s.cond], InoutContext::Value)?;
                let mut sc = scope.clone();
                self.block(&mut s.then, &mut sc)?;
                let mut sc = scope.clone();
                self.block(&mut s.els, &mut sc)?;
            }
            Stmt::While(s) => {
                self.expect(&mut s.cond, &boolt(), scope, false, Some("a condition"))?;
                self.check_inout_context(&[&s.cond], InoutContext::WhileCondition)?;
                self.ckind = "invariant";
                for i in s.invariants.iter_mut() {
                    // A nested loop may refer to the current position of an enclosing
                    // slice loop. Keep ordinary calls to a user-defined index intact.
                    if !self.funcs.contains_key("index") {
                        for (_, _, _, step) in &self.loop_frames {
                            if let Some((_, _, head)) = step {
                                if head.slice && head.kind == ForKind::Plain && !head.mutable {
                                    crate::parser::for_index_rewrite(i, &head.var, &head.counter);
                                }
                            }
                        }
                    }
                    self.expect(i, &boolt(), scope, true, None)?;
                }
                self.ckind = "decreases";
                self.expect_measure(&mut s.decreases, scope, true)?;
                self.ckind = "code";
                if let Some(l) = &s.label {
                    if self
                        .loop_frames
                        .iter()
                        .any(|(n, _, _, _)| n.as_ref() == Some(l))
                    {
                        return Err(terr(
                            s.line,
                            s.col,
                            "loop_label_duplicate",
                            format!("loop label '{} is already used by an enclosing loop", l),
                            "give the inner loop a different label",
                        ));
                    }
                }
                let step = s.for_head.clone().map(|h| (s.line, s.col, h));
                self.loop_frames.push((
                    s.label.clone(),
                    self.map_roots.len(),
                    self.map_iterations.len(),
                    step,
                ));
                let r = self.loop_body(s, scope);
                self.loop_frames.pop();
                r?;
            }
            Stmt::Break(j) => self.loop_jump(j, "break", next)?,
            Stmt::Continue(j) => self.loop_jump(j, "continue", next)?,
            Stmt::ForMap(s) => self.for_map(s, scope)?,
            Stmt::Return(s) => {
                // LG9 (G-LG8-1): `return f(move d.a);` with a take parameter
                let ret = self.cur_ret.clone();
                self.field_move = match &s.value {
                    Some(Expr::Call(call)) => self.field_move_arg(call, scope, None)?,
                    // P10 (G-B2-L1): `return move d.f;` of an owned local or take parameter moves the field out
                    // (the rest of d drops at the return, as a Rust partial move); a consuming match binder keeps
                    // R-6g8-4's refusal (lifted by GAPFIX-33 below: nothing runs after the return)
                    Some(v @ Expr::Move(m)) if !m.fields.is_empty() => {
                        self.field_move_out(v, &ret, None, scope, None)?
                    }
                    _ => None,
                };
                if self.field_move.is_none() {
                    if let Some(v) = &s.value {
                        self.field_move = self.return_field_move(v, scope)?;
                    }
                }
                if let Some(m) = s
                    .value
                    .as_ref()
                    .and_then(first_field_move)
                    .filter(|_| self.field_move.is_none())
                {
                    self.check_borrow(m.line, m.col, &m.name, &m.fields)?;
                    self.lookup(m.line, m.col, &m.name, scope, &m.fields)?;
                    return Err(field_move_error(m));
                }
                if !self.map_iterations.is_empty() {
                    return Err(terr(
                        s.line,
                        s.col,
                        "foreign_contract",
                        "cannot return inside a map iteration",
                        "",
                    ));
                }
                // LG15 (LG-4zb-RA): a `return` inside a mutable collection `Some` arm ends the borrow (Rust `return`
                // inside `if let Some(d) = v.get_mut(i)`); the verifier writes the binders back before the ensures
                match &mut s.value {
                    None => {
                        if ret != unitt() {
                            return Err(terr(
                                s.line,
                                s.col,
                                "return_type",
                                format!("function returns {}; `return;` is not enough", tn(&ret)),
                                "",
                            ));
                        }
                    }
                    Some(v) => {
                        if ret == unitt() {
                            return Err(terr(
                                s.line,
                                s.col,
                                "return_type",
                                "function returns (); use `return;`",
                                "",
                            ));
                        }
                        self.boundary = boundary_of(v);
                        let checked = if self.borrowed_result
                            && ret.name == "option"
                            && ret.view_payload().is_none()
                        {
                            fill_ctor_targs(v, &ret);
                            let Expr::Ctor(c) = v else {
                                return Err(terr(
                                    s.line,
                                    s.col,
                                    "borrow_escape",
                                    "return Some(record place) or None",
                                    "",
                                ));
                            };
                            let got = self.ctor(c, scope, false, true)?;
                            set_ty(v, &got);
                            self.check_expected_type(v, &ret, None, got).map(|_| ())
                        } else if self.borrowed_result && ret.name == "vec" {
                            let kind = if ret.to_key() == "vec<string>" {
                                "view_list"
                            } else {
                                "record_list"
                            };
                            if !matches!(&*v, Expr::Move(m) if m.fields.is_empty()
                                && scope.get(&m.name).is_some_and(|e| e.kind == kind))
                            {
                                return Err(terr(
                                    s.line,
                                    s.col,
                                    "borrow_escape",
                                    "return move of a local view list",
                                    "",
                                ));
                            }
                            self.expect(v, &ret, scope, false, None).map(|_| ())
                        } else if self.borrowed_result
                            && ret == strt()
                            && matches!(&*v, Expr::Call(x) if ValueMatch::matches(x))
                        {
                            // LG7-4 (R-6g9-24): a value match returns the chosen arm's view
                            self.view_match(v, &ret, scope)
                        } else if self.borrowed_result && ret == strt() {
                            // LG7-4 (R-6g9-24): a `ref str` result may view a String place (hand `a.title.as_str()`)
                            self.string_place_view_value(v, &ret, scope, false)
                        } else if self.borrowed_result
                            && !crate::borrowed::table_type(&ret.to_key())
                            && ret.view_payload().is_none()
                        {
                            self.view_value(v, &ret, scope, false)
                        } else {
                            self.want_alloc(v, &ret);
                            // R-6g9-19: the literal result of a static text fn is its read-only global
                            self.static_lit = self.static_fn && matches!(&*v, Expr::StrLit(_));
                            let r = self.expect(v, &ret, scope, false, None).map(|_| ());
                            self.static_lit = false;
                            r
                        };
                        self.field_move = None;
                        checked?;
                        self.check_inout_context(&[&*v], InoutContext::Value)?;
                        // LG9 (G-DB15-2): a str binder of a consuming match is returned like an owned local
                        let binder_ret = ret == strt()
                            && matches!(&*v, Expr::Var(x)
                            if self.match_movable.contains(&x.name)
                                && scope.get(&x.name).is_some_and(|entry| entry.ty == strt()));
                        if !self.borrowed_result
                            && (ret.is_array() || ret == strt())
                            && !binder_ret
                            && !(self.static_fn
                                && matches!(&*v, Expr::Index(i) if expr_ty(&i.array).as_deref().is_some_and(|t| GType::from_key(t).is_fixed_str())))
                        {
                            self.array_source(s.line, s.col, v, scope, true, &ret)?;
                        }
                        if binder_ret {
                            self.used_effects.insert("alloc".to_string());
                        }
                        self.own(v, scope)?;
                        if binder_ret {
                            // it means `return copy(x)`: rewrite it so both backends and the cost proof see the copy
                            let (line, col) = match &*v {
                                Expr::Var(x) => (x.line, x.col),
                                _ => unreachable!(),
                            };
                            *v = Expr::Call(Call {
                                line,
                                col,
                                name: "copy".to_string(),
                                args: vec![v.clone()],
                                ty: Some("str".to_string()),
                                targs: None,
                                inst: None,
                                old: None,
                                opaque_c: false,
                                ens_c: false,
                            });
                        }
                    }
                }
            }
            Stmt::Assert(s) if s.reveal.is_some() => {
                // P13o: `reveal F;` names an opaque function
                let (rn, rl, rc) = s.reveal.clone().unwrap();
                let why = match self.funcs.get(&rn) {
                    Some(rf) if rf.opaque => None,
                    Some(_) => Some("the function is not opaque"),
                    None => Some("unknown function"),
                };
                if let Some(why) = why {
                    return Err(terr(
                        rl,
                        rc,
                        "reveal_target",
                        format!("reveal {}: {}", rn, why),
                        "reveal names an `opaque fn`; a function without `opaque` is always transparent",
                    ));
                }
            }
            Stmt::Assert(s) => {
                self.ckind = "assert";
                self.expect(&mut s.cond, &boolt(), scope, true, None)?;
                self.ckind = "code";
            }
            Stmt::ExprStmt(s) if matches!(&s.expr, Expr::Call(c) if crate::ast::ValueMatch::is_yield(c)) =>
            {
                // P9a-5: an arm of a value `match`, checked in the arm's scope (binders in place)
                let Expr::Call(c) = &mut s.expr else {
                    unreachable!()
                };
                self.value_match_arm(&mut c.args[0], scope)?;
            }
            Stmt::ExprStmt(s) => {
                if !matches!(s.expr, Expr::Call(_)) {
                    if let Some(m) = first_field_move(&s.expr) {
                        return Err(field_move_error(m));
                    }
                    return Err(terr(
                        s.line,
                        s.col,
                        "useless_expr",
                        "expression statement must be a call",
                        "bind it with let or remove it",
                    ));
                }
                self.boundary = boundary_of(&s.expr);
                if let Expr::Call(call) = &s.expr {
                    self.statement_call = Some(call as *const Call as usize);
                }
                self.field_move = match &s.expr {
                    Expr::Call(call) => self.field_move_arg(call, scope, next)?, // LG9 (G-LG8-1): `f(move d.a);`
                    _ => None,
                };
                if matches!(&s.expr, Expr::Call(c) if self.funcs.get(&c.name).is_some_and(|f| f.lemma))
                {
                    self.ckind = "lemma argument";
                }
                let result = self.expr(&mut s.expr, scope, false);
                self.ckind = "code";
                self.field_move = None;
                self.statement_call = None;
                let t = result?;
                self.check_inout_context(&[&s.expr], InoutContext::Value)?;
                if t.owner.is_none() && t.name == "process" {
                    // G10 proc: a discarded Process result keeps its duty
                    return Err(terr(
                        s.line,
                        s.col,
                        "proc_unconsumed",
                        "temporary Process is not consumed",
                        "consume it with proc_wait(move p) or proc_kill(move p), or return / transfer ownership",
                    ));
                }
                if t.owner.is_none() && t.name == "loop" {
                    return Err(terr(
                        s.line,
                        s.col,
                        "async_unconsumed",
                        "temporary Loop is not consumed",
                        "consume it with ev_close(move l), or return / transfer ownership",
                    ));
                }
                if t.owner.is_none() && (t.name == "socket" || t.name == "listener") {
                    // G10 net A0: a discarded Socket / Listener keeps its duty
                    let what = if t.name == "socket" {
                        "Socket"
                    } else {
                        "Listener"
                    };
                    return Err(terr(
                        s.line,
                        s.col,
                        "net_unconsumed",
                        format!("temporary {} is not consumed", what),
                        "consume it with net_close(move s) or net_listener_close(move l), or return / transfer ownership",
                    ));
                }
                let vec_element_replace = matches!(&s.expr, Expr::Call(call)
                    if call.name == "replace" && !self.funcs.contains_key(&call.name)
                        && matches!(call.args.first(), Some(Expr::InoutArg(arg))
                            if matches!(&*arg.expr, Expr::Index(ix)
                                if expr_ty(&ix.array).as_deref().is_some_and(|ty| ty.starts_with("vec<")))));
                if t != unitt() && !vec_element_replace {
                    return Err(terr(
                        s.line,
                        s.col,
                        "unused_value",
                        format!("value of type {} is dropped", tn(&t)),
                        "bind it with `let` or `match` it",
                    ));
                }
            }
            Stmt::Par(p) => self.par(p, scope)?,
            Stmt::Match(m) => self.match_stmt(m, scope)?,
        }
        Ok(())
    }

    fn ghost_let(&mut self, s: &mut Let, ty: GType, scope: &mut Scope) -> Res<()> {
        if s.mutable {
            return Err(ghost_error(
                s.line,
                s.col,
                "mut",
                "ghost locals are immutable",
            ));
        }
        if ty != boolt() && !ty.int_width().is_some_and(|w| !w.is_char()) {
            return Err(ghost_error(
                s.line,
                s.col,
                "type",
                "ghost locals must have an integer or bool type",
            ));
        }
        self.ghost_effects(&s.value)?;
        // Keep ordinary let typing and proof obligations, including call preconditions and index checks.
        let effects = std::mem::take(&mut self.used_effects);
        self.ghost_init = true;
        Self::narrow_elem_read(&mut s.value, &ty, scope);
        let result = self.expect(&mut s.value, &ty, scope, false, None);
        self.ghost_init = false;
        let used = std::mem::replace(&mut self.used_effects, effects);
        if !used.is_empty() {
            return Err(ghost_error(
                s.value.line(),
                s.value.col(),
                "effect",
                "a ghost initializer must be effect free",
            ));
        }
        result?;
        scope.insert(
            s.name.clone(),
            Entry {
                ty,
                mutable: false,
                kind: "ghost",
            },
        );
        Ok(())
    }

    fn ghost_effects(&self, e: &Expr) -> Res<()> {
        let forbidden = match e {
            Expr::InoutArg(_) | Expr::Move(_) => true,
            Expr::Unary(u) => u.op == "?",
            Expr::Call(c) => {
                if let Some(f) = self.funcs.get(&c.name) {
                    // a trusted rust fn or a closure parameter call may run code that erasing would skip, and a
                    // closure literal may write its captures (its havoc stub `pruv_clh_n` takes them inout); a
                    // trait method stub has only the trait's signature effects
                    let (path, base) = c
                        .name
                        .rsplit_once("::")
                        .map_or(("", c.name.as_str()), |(p, b)| (p, b));
                    let runs_unseen = match base.strip_prefix("pruv_clv_") {
                        Some(n) => {
                            let h = if path.is_empty() {
                                format!("pruv_clh_{n}")
                            } else {
                                format!("{path}::pruv_clh_{n}")
                            };
                            self.funcs.get(&h).is_some_and(|h| h.inout.contains(&true))
                                || self.takes.get(&h).is_some_and(|t| t.contains(&true))
                        }
                        None => f.foreign && crate::traits::stub_parts(&c.name).is_none(),
                    };
                    f.lemma
                        || runs_unseen
                        || !f.effects.is_empty()
                        || f.inout.contains(&true)
                        || self
                            .takes
                            .get(&c.name)
                            .is_some_and(|takes| takes.contains(&true))
                } else {
                    matches!(
                        c.name.as_str(),
                        "alloc"
                            | "copy"
                            | "resize"
                            | "truncate"
                            | "str_from_utf8"
                            | "substr"
                            | "print"
                    ) || catalog_fn(&c.name).is_some_and(|f| {
                        !f.effects.is_empty() || f.params.iter().any(|p| p.inout || p.take)
                    })
                }
            }
            _ => false,
        };
        if forbidden {
            return Err(ghost_error(e.line(), e.col(), "effect",
                "a ghost initializer cannot use effects, inout, take, move, lemma calls or early return"));
        }
        crate::refine::kids(e)
            .into_iter()
            .try_for_each(|child| self.ghost_effects(child))
    }

    // G7: preserve Python's validation order and source-order alias witnesses.
    fn par(&mut self, p: &mut Par, scope: &Scope) -> Res<()> {
        if p.calls.len() < 2 {
            return Err(terr(
                p.line,
                p.col,
                "parallel_arity",
                format!(
                    "a par group needs at least two branch calls, found {}",
                    p.calls.len()
                ),
                "write a single ordinary call instead of a par group",
            ));
        }
        for e in &p.calls {
            self.par_target(e)?;
        }
        for e in &mut p.calls {
            self.ckind = "par";
            self.boundary = boundary_of(e);
            self.expr(e, scope, false)?;
        }
        self.ckind = "code";
        self.boundary = None;
        for e in &p.calls {
            if let Expr::Call(c) = e {
                for a in &c.args {
                    let value = match a {
                        Expr::InoutArg(arg) => &*arg.expr,
                        _ => a,
                    };
                    let place_binding = place_root(value)
                        .and_then(|name| scope.get(name))
                        .is_some_and(|entry| entry.kind == "inout" && entry.mutable);
                    if place_binding
                        || matches!(a, Expr::Var(x) if scope.get(&x.name).is_some_and(|e| e.kind == "ref_local"))
                        || matches!(a, Expr::FieldAccess(x) if self.is_borrowed_field(&x.base, &x.field))
                    {
                        return Err(terr(
                            a.line(),
                            a.col(),
                            "borrow_signature",
                            "borrowed values cannot cross a par branch boundary",
                            "",
                        ));
                    }
                }
            }
            self.par_args(e)?;
        }
        Self::par_overlap(&p.calls)?;
        self.par_groups.push(p.calls.clone());
        Ok(())
    }

    fn par_target(&self, e: &Expr) -> Res<()> {
        let c = match e {
            Expr::Call(c) => c,
            _ => {
                return Err(terr(
                    e.line(),
                    e.col(),
                    "parallel_call",
                    "a par branch must be a call to a Pruv function",
                    "call a unit Pruv helper that takes the arrays as inout parameters",
                ))
            }
        };
        let n = &c.name;
        if let Some(f) = self.funcs.get(n) {
            if f.foreign {
                return Err(terr(
                    c.line,
                    c.col,
                    "parallel_call",
                    format!("{} is a trusted rust fn: it cannot be a par branch", n),
                    "call a unit Pruv helper, and keep trusted rust fns outside the par group",
                ));
            }
            if f.ret != unitt() {
                return Err(terr(
                    c.line,
                    c.col,
                    "parallel_call",
                    format!("{} returns {}: a par branch must return ()", n, tn(&f.ret)),
                    "call a unit Pruv helper and pass results back through whole inout arrays",
                ));
            }
        } else if [
            "len",
            "alloc",
            "copy",
            "print",
            "is_char_boundary",
            "substr",
            "utf8_valid",
            "utf8_valid_span",
            "sha256",
            "str_from_utf8_view",
            "str_from_utf8",
            "truncate",
            "eq_range",
            "find_byte",
            "floor_char_boundary",
            "resize",
            "copy_range",
            "copy_within",
            "arr_reserve",
            "arr_push",
            "arr_append",
            "arr_truncate",
            "arr_sort",
            "arr_binary_search",
            "subview",
            "str_into_bytes",
            "str_bytes",
            "div_euclid",
            "rem_euclid",
            "trailing_zeros",
        ]
        .contains(&n.as_str())
            || is_bit_builtin(n)
            || is_word_builtin(n)
            || crate::intwidth::of(n).is_some()
            || contract_only(n).is_some()
            || is_catalog(n)
            || (n == "old" && self.uses_inout)
        {
            return Err(terr(
                c.line,
                c.col,
                "parallel_call",
                format!(
                    "{} is a builtin or catalog operation: it cannot be a par branch",
                    n
                ),
                "call a unit Pruv helper that performs the operation",
            ));
        }
        Ok(())
    }

    fn par_type_ok(&self, t: &GType) -> bool {
        is_element(t, &self.elem_params)
            || (t.args.is_empty() && t.is_array())
            || (t.name == "array"
                && t.args.len() == 1
                && t.args[0].owner.is_some()
                && is_element(&t.args[0], &self.elem_params))
    }

    fn is_borrowed_field(&self, base: &Expr, field: &str) -> bool {
        expr_ty(base)
            .as_deref()
            .is_some_and(|ty| self.ref_field(ty, field))
    }

    /// R-6g9-6: whether a field path runs through a ref field, a shared view its record does not own.
    fn ref_path(&self, ty: &GType, fields: &[String]) -> bool {
        let Some((first, rest)) = fields.split_first() else {
            return false;
        };
        self.ref_field(&ty.name, first)
            || self
                .field_type(0, 0, ty, first)
                .is_ok_and(|next| self.ref_path(&next, rest))
    }

    fn ref_field(&self, ty: &str, field: &str) -> bool {
        matches!(self.decls.get(ty),
            Some(TypeDecl::Struct(s)) if s.fields.iter().any(|f| f.name == field && f.borrowed))
    }

    fn check_inout_view(&self, arg: &InoutArg) -> Res<()> {
        // R-6g9-6: a mutable record still holds shared views into their sources.
        if matches!(&*arg.expr, Expr::FieldAccess(f) if self.is_borrowed_field(&f.base, &f.field)) {
            return Err(terr(
                arg.line,
                arg.col,
                "inout_argument",
                "a borrowed view cannot be passed inout",
                "",
            ));
        }
        Ok(())
    }

    fn par_args(&self, e: &Expr) -> Res<()> {
        if let Expr::Call(c) = e {
            for arg in &c.args {
                if !matches!(
                    arg,
                    Expr::InoutArg(_) | Expr::Var(_) | Expr::IntLit(_) | Expr::BoolLit(_)
                ) || matches!(arg, Expr::InoutArg(a) if !matches!(&*a.expr, Expr::Var(_)))
                {
                    return Err(terr(arg.line(), arg.col(), "parallel_argument",
                        "a par branch argument must be a binding name, an integer or bool literal, or `inout name`",
                        "bind the value before the group, e.g. `let n: i64 = len(a);`, and pass n"));
                }
                let t = expr_ty(arg).as_ref().map(|k| GType::from_key(k));
                if t.as_ref()
                    .and_then(|t| self.decls.get(&t.name))
                    .is_some_and(crate::borrowed::borrowing_decl)
                {
                    return Err(terr(
                        arg.line(),
                        arg.col(),
                        "borrow_signature",
                        "borrowed values cannot cross a par branch boundary",
                        "",
                    ));
                }
                if !t.as_ref().map_or(false, |t| self.par_type_ok(t)) {
                    return Err(terr(
                        arg.line(),
                        arg.col(),
                        "parallel_argument",
                        format!(
                            "an argument of type {} cannot cross a par branch boundary",
                            t.as_ref().map(tn).unwrap_or("?".into())
                        ),
                        "bind a scalar first, or pass whole [i64], [u8], [u16] or [bool] arrays",
                    ));
                }
            }
        }
        Ok(())
    }

    fn par_overlap(calls: &[Expr]) -> Res<()> {
        // Vectors preserve Python dict insertion order and the first operand at each binding.
        let sets: Vec<_> = calls
            .iter()
            .map(|e| {
                let mut w: Vec<(&str, &Expr)> = Vec::new();
                let mut r: Vec<(&str, &Expr)> = Vec::new();
                if let Expr::Call(c) = e {
                    for a in &c.args {
                        match a {
                            Expr::InoutArg(x) => {
                                if let Expr::Var(v) = x.expr.as_ref() {
                                    if !w.iter().any(|(n, _)| *n == v.name) {
                                        w.push((&v.name, a));
                                    }
                                }
                            }
                            Expr::Var(v) => {
                                if !r.iter().any(|(n, _)| *n == v.name) {
                                    r.push((&v.name, a));
                                }
                            }
                            _ => {}
                        }
                    }
                }
                (w, r)
            })
            .collect();
        for j in 1..sets.len() {
            for i in 0..j {
                for (name, node) in &sets[j].0 {
                    for (set, theirs) in [(&sets[i].0, "also writes"), (&sets[i].1, "reads")] {
                        if set.iter().any(|(n, _)| n == name) {
                            return Err(Self::par_alias(node, name, j, i, "writes", theirs));
                        }
                    }
                }
                for (name, node) in &sets[j].1 {
                    if sets[i].0.iter().any(|(n, _)| n == name) {
                        return Err(Self::par_alias(node, name, j, i, "reads", "writes"));
                    }
                }
            }
        }
        Ok(())
    }

    fn par_alias(
        node: &Expr,
        name: &str,
        j: usize,
        i: usize,
        mine: &str,
        theirs: &str,
    ) -> PruvError {
        terr(
            node.line(),
            node.col(),
            "parallel_alias",
            format!(
                "branch {} {} `{}`, which branch {} {}",
                j + 1,
                mine,
                name,
                i + 1,
                theirs
            ),
            "use separate bindings for the two branches, or call the helpers one after another",
        )
    }

    fn check_par_eligibility(&self, functions: &[Function]) -> Res<()> {
        if self.par_groups.is_empty() {
            return Ok(());
        }
        let infos: HashMap<_, _> = functions
            .iter()
            .map(|f| (f.name.clone(), par_info(f, &self.funcs)))
            .collect();
        for calls in &self.par_groups {
            for e in calls {
                if let Expr::Call(c) = e {
                    // At each branch, effect witnesses take precedence over foreign and nesting witnesses.
                    for kind in 0..3 {
                        if let Some(path) = par_witness(&c.name, kind, &infos) {
                            let last = path.last().unwrap();
                            let info = &infos[last];
                            let (stage, code, msg, fix) = match kind {
                                0 => {
                                    let eff = info.effects[0].as_str();
                                    ("effect", "parallel_effect",
                                        format!("par branch {} reaches {}, which declares the `{}` effect ({})",
                                            c.name, last, eff, path.join(" -> ")),
                                        format!("move the {} work outside the par group", if eff == "io" { "I/O" } else if eff == "fs" { "file" } else if eff == "async" { "async" } else if eff == "net" { "network" } else { "process" }))
                                }
                                1 => {
                                    let leaf = info.foreign.as_ref().unwrap();
                                    let mut chain = path.clone();
                                    if leaf != last { chain.push(leaf.clone()); }
                                    ("type", "parallel_foreign",
                                        format!("par branch {} reaches the trusted rust fn or catalog operation {} ({})",
                                            c.name, leaf, chain.join(" -> ")),
                                        "use Pruv computation below the par group, and keep foreign calls outside it".into())
                                }
                                _ => ("type", "parallel_nested",
                                    format!("par branch {} reaches {}, which contains a par group ({})",
                                        c.name, last, path.join(" -> ")),
                                    "keep only the outer par group; call the inner helpers one after another".into()),
                            };
                            return Err(PruvError::new(stage, c.line, c.col, code, msg, fix));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// P9a-6: whether a match needs `lower_patterns` (a `_` arm, or a `_`, literal or nested sub-pattern).
    fn has_ext_pattern<'a>(mut arms: impl Iterator<Item = (&'a str, &'a [String])>) -> bool {
        arms.any(|(ctor, bs)| {
            !crate::ast::SubPat::is_plain(ctor)
                || !bs.iter().all(|b| crate::ast::SubPat::is_plain(b))
        })
    }

    /// P9a-6: the constructors of a matched type with their payload types: `Some`/`None`, `Ok`/`Err` (a unit `Ok`
    /// binds nothing) or the variants of a user enum. Anything else is type/match_type.
    fn pat_ctors(
        &self,
        t: &GType,
        line: i64,
        col: i64,
    ) -> Res<Vec<(Option<String>, String, Vec<GType>)>> {
        if t.owner.is_some() {
            return Err(terr(line, col, "generic_operation", format!("cannot match a value of the abstract type {}", t.name),
                "a type parameter has no variants; match on an Option, Result or enum that contains it"));
        }
        if t.name == "option" {
            let p = t
                .view_payload()
                .or_else(|| t.args.first())
                .cloned()
                .unwrap_or_else(i64t);
            return Ok(vec![
                (None, "Some".into(), vec![p]),
                (None, "None".into(), Vec::new()),
            ]);
        }
        if t.name == "result" {
            let p = t
                .view_payload()
                .or_else(|| t.args.first())
                .cloned()
                .unwrap_or_else(i64t);
            let e = t.result_error().cloned().unwrap_or_else(i64t);
            let ok = if p == unitt() { Vec::new() } else { vec![p] };
            return Ok(vec![(None, "Ok".into(), ok), (None, "Err".into(), vec![e])]);
        }
        if self.is_enum(t) {
            if let Some(TypeDecl::Enum(e)) = self.tt.decl(&t.name) {
                let names: Vec<String> = e.variants.iter().map(|v| v.name.clone()).collect();
                let mut out = Vec::new();
                for v in names {
                    let fs = self
                        .fields_of(t, Some(v.as_str()))?
                        .into_iter()
                        .map(|(_, ft)| ft)
                        .collect();
                    out.push((Some(t.name.clone()), v, fs));
                }
                return Ok(out);
            }
        }
        Err(terr(
            line,
            col,
            "match_type",
            format!("a variant pattern cannot match a value of type {}", tn(t)),
            "",
        ))
    }

    /// P9a-6: lowers a match whose arms use `_`, literal or nested patterns to a decision tree of plain matches and
    /// `if`s, tried in arm order (the first arm that matches wins, as in Rust). Every value must reach an arm
    /// (type/match_arms names a missing case) and every arm must be reachable (type/unreachable_arm). `arms` are the
    /// arm patterns (ctor `_` for a wildcard arm), `tuple` the P8 tuple patterns of plain binders; `scrut` the
    /// scrutinee and `t` its type. Returns the tree; leaves name their arm and the lets that bind its names.
    fn lower_patterns(
        &mut self,
        arms: &[(i64, i64, Option<String>, String, Vec<String>)],
        uses: &[HashSet<String>],
        guarded: &[bool],
        split_lone: bool,
        t: &GType,
        line: i64,
        col: i64,
    ) -> Res<PNode> {
        use crate::ast::SubPat;
        // an arm's own pattern names count as mentioned (two fields of one case never share a kept name)
        let uses: Vec<HashSet<String>> = uses
            .iter()
            .zip(arms)
            .map(|(u, a)| {
                let mut u = u.clone();
                a.4.iter().for_each(|b| pat_slot_names(b, &mut u));
                u
            })
            .collect();
        let uses = &uses[..];
        let mut rows = Vec::new();
        for (k, (_, _, en, ctor, bs)) in arms.iter().enumerate() {
            // `_` and (row VP) a literal arm `#0` over an integer or `bool` scrutinee are top-level sub-patterns
            let top = if !SubPat::is_plain(ctor) {
                SubPat::decode(ctor)
            } else {
                SubPat::Variant(
                    en.clone(),
                    ctor.clone(),
                    bs.iter().map(|b| SubPat::decode(b)).collect(),
                )
            };
            let mut row = PRow {
                tests: Vec::new(),
                binds: Vec::new(),
                arm: k,
            };
            row.add(String::new(), t.clone(), top);
            rows.push(row);
        }
        // Literal decision trees split by equality of keys. Keep range keys
        // disjoint from one another and from individual integer keys.
        if rows
            .iter()
            .any(|r| matches!(r.tests.first(), Some((_, _, SubPat::Range(..)))))
        {
            let width = t.int_width().filter(|w| !w.is_char()).ok_or_else(|| {
                terr(
                    line,
                    col,
                    "type_mismatch",
                    "a range pattern needs an integer",
                    "",
                )
            })?;
            let mut intervals = Vec::new();
            for row in &rows {
                let Some((_, _, pat)) = row.tests.first() else {
                    continue;
                };
                let (lo, hi) = match pat {
                    SubPat::Range(a, b) => (a, b),
                    SubPat::Int(n) => (n, n),
                    _ => continue,
                };
                let (l, c) = (arms[row.arm].0, arms[row.arm].1);
                let bound = |s: &String| {
                    s.parse::<i128>()
                        .ok()
                        .filter(|n| width.contains(*n))
                        .ok_or_else(|| {
                            terr(
                                l,
                                c,
                                "int_range",
                                format!("integer literal out of {} range", width.name),
                                "",
                            )
                        })
                };
                let (lo, hi) = (bound(lo)?, bound(hi)?);
                if lo > hi || intervals.iter().any(|&(a, b)| a <= hi && lo <= b) {
                    return Err(terr(
                        l,
                        c,
                        "match_arms",
                        "integer patterns must be nonempty and disjoint",
                        "",
                    ));
                }
                intervals.push((lo, hi));
            }
        }
        let mut used = vec![false; arms.len()];
        let mut budget = 4096usize;
        let mut node = self.pat_compile(
            rows,
            &mut used,
            &mut budget,
            &mut Vec::new(),
            arms,
            uses,
            guarded,
            line,
            col,
        )?;
        if let Some(k) = used.iter().position(|u| !u) {
            let (l, c) = (arms[k].0, arms[k].1);
            return Err(terr(
                l,
                c,
                "unreachable_arm",
                "this arm can never match: the arms above take every value it matches",
                "remove the arm or move it above the arm that covers it",
            ));
        }
        if let (true, PNode::Leaf(k, binds)) = (split_lone, &node) {
            // a lone `_` arm on an Option/Result/enum still matches the scrutinee (evaluated once, as in Rust): one
            // case per constructor, payloads bound to fresh names (a place scrutinee has nothing to evaluate, so the
            // statement form keeps the bare arm and the place stays assignable)
            if let Ok(ctors) = self.pat_ctors(t, line, col) {
                let mut out = Vec::new();
                for (cen, ctor, fs) in ctors {
                    let names = fs
                        .iter()
                        .map(|_| {
                            self.pat_tmp += 1;
                            format!("pruv_pat{}", self.pat_tmp)
                        })
                        .collect();
                    out.push((cen, ctor, names, PNode::Leaf(*k, binds.clone())));
                }
                node = PNode::Match(String::new(), out);
            }
        }
        Ok(node)
    }

    #[allow(clippy::too_many_arguments)]
    fn pat_compile(
        &mut self,
        mut rows: Vec<PRow>,
        used: &mut [bool],
        budget: &mut usize,
        path: &mut Vec<String>,
        arms: &[(i64, i64, Option<String>, String, Vec<String>)],
        uses: &[HashSet<String>],
        guarded: &[bool],
        line: i64,
        col: i64,
    ) -> Res<PNode> {
        use crate::ast::SubPat;
        if *budget == 0 {
            return Err(terr(
                line,
                col,
                "match_arms",
                "the patterns of this match need too many cases",
                "split the match into nested matches",
            ));
        }
        *budget -= 1;
        let Some(r0) = rows.first() else {
            let at = if path.is_empty() {
                String::new()
            } else {
                format!(" ({})", path.join(", "))
            };
            return Err(terr(
                line,
                col,
                "match_arms",
                format!("match does not cover every value{}", at),
                "add the missing case or a `_` arm",
            ));
        };
        let Some((v, ty, pat)) = r0.tests.first().cloned() else {
            used[r0.arm] = true;
            if guarded[r0.arm] {
                // P9a-7: a guarded arm runs when its guard holds; otherwise the rows below it decide
                let (k, binds) = (r0.arm, r0.binds.clone());
                let rest = self.pat_compile(
                    rows[1..].to_vec(),
                    used,
                    budget,
                    path,
                    arms,
                    uses,
                    guarded,
                    line,
                    col,
                )?;
                return Ok(PNode::Guard(k, binds, Box::new(rest)));
            }
            return Ok(PNode::Leaf(r0.arm, r0.binds.clone()));
        };
        let test_of = |r: &PRow| r.tests.iter().position(|(x, _, _)| *x == v);
        let (al, ac) = (arms[r0.arm].0, arms[r0.arm].1);
        let label = |v: &str| {
            if v.is_empty() {
                "the value".to_string()
            } else {
                "a payload".to_string()
            }
        };
        match pat {
            SubPat::Variant(..) => {
                let ctors = self.pat_ctors(&ty, al, ac)?;
                // P9a-7: `Ok(_)` on a `Result<(), E>` is `Ok(())` (the unit payload has no field to bind)
                for r in rows.iter_mut() {
                    let Some(i) = r.tests.iter().position(|(x, _, _)| *x == v) else {
                        continue;
                    };
                    if let SubPat::Variant(None, ctor, subs) = &mut r.tests[i].2 {
                        if ctor == "Ok"
                            && subs.len() == 1
                            && subs[0] == SubPat::Wild
                            && ctors
                                .iter()
                                .any(|(e, n, fs)| e.is_none() && n == "Ok" && fs.is_empty())
                        {
                            subs.clear();
                        }
                    }
                }
                // every pattern on `v` names one of these constructors with its arity
                for r in &rows {
                    let Some(i) = test_of(r) else { continue };
                    let (l, c) = (arms[r.arm].0, arms[r.arm].1);
                    match &r.tests[i].2 {
                        SubPat::Variant(en, ctor, subs) => {
                            if !v.is_empty() && *en != ctors[0].0 {
                                // P9a-7: a nested constructor of another type (a foreign enum, or `Ok` on an `Option`
                                // payload) is one code, as a literal of another type is one code
                                let what = match en {
                                    Some(e) => format!("{}::{}", e, ctor),
                                    None => ctor.clone(),
                                };
                                return Err(terr(
                                    l,
                                    c,
                                    "match_type",
                                    format!(
                                        "the pattern {} cannot match a payload of type {}",
                                        what,
                                        tn(&ty)
                                    ),
                                    "",
                                ));
                            }
                            let Some((cen, _, fs)) = ctors.iter().find(|(_, n, _)| n == ctor)
                            else {
                                let code = if ctors[0].0.is_some() {
                                    "unknown_variant"
                                } else if v.is_empty() {
                                    "match_arms"
                                } else {
                                    "match_type"
                                };
                                return Err(terr(
                                    l,
                                    c,
                                    code,
                                    format!("{} has no variant {}", tn(&ty), ctor),
                                    "",
                                ));
                            };
                            if en != cen {
                                let what = match en {
                                    Some(e) => format!("{}::{}", e, ctor),
                                    None => ctor.clone(),
                                };
                                return Err(terr(
                                    l,
                                    c,
                                    "match_arms",
                                    format!("arm {} does not belong to {}", what, tn(&ty)),
                                    match cen {
                                        Some(e) => format!("write {}::Variant", e),
                                        None => String::new(),
                                    },
                                ));
                            }
                            if subs.len() != fs.len() {
                                return Err(terr(l, c, "match_arity",
                                    format!("{} has {} field(s), the pattern binds {}", ctor, fs.len(), subs.len()),
                                    "bind every field, in declaration order (`Ok(())` for a unit result)"));
                            }
                        }
                        _ => {
                            return Err(terr(
                                l,
                                c,
                                "type_mismatch",
                                format!(
                                    "a literal pattern cannot match {} of type {}",
                                    label(&v),
                                    tn(&ty)
                                ),
                                "",
                            ))
                        }
                    }
                }
                let mut out = Vec::new();
                for (cen, ctor, fs) in ctors {
                    // a field keeps its source name when the rows that reach this case and bind it all use that
                    // name and no row that reaches it without binding the field refers to the name (so no other
                    // arm body sees it); otherwise it gets a fresh name and the arms bind their own names with lets
                    let mut names = Vec::new();
                    for j in 0..fs.len() {
                        let mut named: Option<String> = None;
                        let mut ok = true;
                        let mut others = Vec::new();
                        for r in &rows {
                            match test_of(r).map(|i| &r.tests[i].2) {
                                Some(SubPat::Variant(_, c, _)) if *c != ctor => {}
                                Some(SubPat::Variant(_, _, subs)) => match (&subs[j], &named) {
                                    // (P9a-7: a `name @ p` binder names the field too, so it is not a copy)
                                    (SubPat::Bind(n) | SubPat::At(n, _), None) => {
                                        named = Some(n.clone())
                                    }
                                    (SubPat::Bind(n) | SubPat::At(n, _), Some(m)) if n == m => {}
                                    (SubPat::Bind(_) | SubPat::At(..), Some(_)) => ok = false,
                                    _ => others.push(r.arm),
                                },
                                _ => others.push(r.arm),
                            }
                        }
                        if let Some(n) = &named {
                            ok &= others.iter().all(|k| !uses[*k].contains(n));
                        }
                        names.push(match named {
                            Some(n) if ok => n,
                            _ => {
                                self.pat_tmp += 1;
                                format!("pruv_pat{}", self.pat_tmp)
                            }
                        });
                    }
                    let mut spec = Vec::new();
                    for r in &rows {
                        match test_of(r) {
                            None => spec.push(r.clone()),
                            Some(i) => {
                                let SubPat::Variant(_, c, subs) = &r.tests[i].2 else {
                                    unreachable!("checked above")
                                };
                                if *c != ctor {
                                    continue;
                                }
                                let mut r2 = r.clone();
                                r2.tests.remove(i);
                                for (j, s) in subs.iter().enumerate() {
                                    r2.add(names[j].clone(), fs[j].clone(), s.clone());
                                }
                                spec.push(r2);
                            }
                        }
                    }
                    path.push(match &cen {
                        Some(e) => format!("{}::{}", e, ctor),
                        None => ctor.clone(),
                    });
                    let child =
                        self.pat_compile(spec, used, budget, path, arms, uses, guarded, line, col)?;
                    path.pop();
                    out.push((cen, ctor, names, child));
                }
                Ok(PNode::Match(v, out))
            }
            SubPat::Bool(_) | SubPat::Int(_) | SubPat::Range(..) | SubPat::Str(_) => {
                let is_bool = ty == boolt();
                let int = ty.int_width().is_some();
                let text = ty == strt();
                if !is_bool && !int && !text {
                    return Err(terr(
                        al,
                        ac,
                        "type_mismatch",
                        format!(
                            "a literal pattern cannot match {} of type {}",
                            label(&v),
                            tn(&ty)
                        ),
                        "",
                    ));
                }
                // the literal of the first row decides the split; a pattern of the other kind is a type error
                let key = pat.clone();
                let (mut yes, mut no) = (Vec::new(), Vec::new());
                for r in &rows {
                    let Some(i) = test_of(r) else {
                        yes.push(r.clone());
                        no.push(r.clone());
                        continue;
                    };
                    let p = &r.tests[i].2;
                    let ok_kind = if is_bool {
                        matches!(p, SubPat::Bool(_))
                    } else if text {
                        matches!(p, SubPat::Str(_))
                    } else {
                        matches!(p, SubPat::Int(_) | SubPat::Range(..))
                    };
                    if !ok_kind {
                        let (l, c) = (arms[r.arm].0, arms[r.arm].1);
                        // a constructor on a scalar is a match on a non-enum (as for the first arm); a literal of the
                        // other kind is a type mismatch
                        let code = if matches!(p, SubPat::Variant(..)) {
                            "match_type"
                        } else {
                            "type_mismatch"
                        };
                        return Err(terr(
                            l,
                            c,
                            code,
                            format!(
                                "this pattern cannot match {} of type {}",
                                label(&v),
                                tn(&ty)
                            ),
                            "",
                        ));
                    }
                    let same = match (p, &key) {
                        (SubPat::Int(a), SubPat::Int(b)) => {
                            match (a.parse::<i128>(), b.parse::<i128>()) {
                                (Ok(x), Ok(y)) => x == y,
                                _ => a == b, // out of every integer range: the range check names it
                            }
                        }
                        _ => *p == key,
                    };
                    let mut r2 = r.clone();
                    r2.tests.remove(i);
                    if same {
                        yes.push(r2);
                    } else if is_bool {
                        no.push(r2); // the other bool literal
                    } else {
                        no.push(r.clone());
                    }
                }
                let lit = match &key {
                    SubPat::Range(lo, hi) => format!("{lo}..={hi}"),
                    SubPat::Int(x) => x.clone(),
                    SubPat::Bool(b) => b.to_string(),
                    SubPat::Str(bytes) => format!("{:?}", String::from_utf8_lossy(bytes)),
                    _ => unreachable!(),
                };
                path.push(format!("{} == {}", label(&v), lit));
                let a =
                    self.pat_compile(yes, used, budget, path, arms, uses, guarded, line, col)?;
                path.pop();
                path.push(format!("{} != {}", label(&v), lit));
                let b = self.pat_compile(no, used, budget, path, arms, uses, guarded, line, col)?;
                path.pop();
                Ok(PNode::Test(v, key, Box::new(a), Box::new(b)))
            }
            SubPat::Bind(_) | SubPat::Wild | SubPat::At(..) => {
                unreachable!("PRow::add keeps no binder tests")
            }
        }
    }

    /// P9a-6: a `match` statement with `_`, literal or nested patterns, lowered by `lower_patterns`. A tree that is a
    /// single leaf (a lone `_` arm) is wrapped in `if true { .. }` so its lets stay in the arm.
    fn pattern_match(&mut self, m: &Match, scope: &Scope) -> Res<Vec<Stmt>> {
        let mut probe = m.scrutinee.clone();
        let t = self.match_scrutinee(&mut probe, scope)?;
        // P9a-7: a guarded arm's body starts with its guard marker; the guard becomes an `if` of the tree
        let guards: Vec<Option<Expr>> = m
            .arms
            .iter()
            .map(|a| arm_guard_of(&a.body).cloned())
            .collect();
        let guarded: Vec<bool> = guards.iter().map(Option::is_some).collect();
        guards_without_inout(&guards)?;
        let groups = or_groups(&m.arms.iter().map(|a| a.body.as_slice()).collect::<Vec<_>>());
        let mut m = std::borrow::Cow::Borrowed(m);
        if guarded.iter().any(|g| *g) {
            let mm = m.to_mut();
            for (a, g) in mm.arms.iter_mut().zip(&guarded) {
                if *g {
                    a.body.remove(0);
                }
            }
        }
        let m: &Match = &m;
        let arms: Vec<_> = m
            .arms
            .iter()
            .map(|a| {
                (
                    a.line,
                    a.col,
                    a.enum_name.clone(),
                    a.ctor.clone(),
                    a.binders.clone(),
                )
            })
            .collect();
        let uses: Vec<HashSet<String>> = m
            .arms
            .iter()
            .map(|a| {
                let mut u = HashSet::new();
                pat_names_stmts(&a.body, &mut u);
                a.pats
                    .iter()
                    .flatten()
                    .for_each(|p| pat_tuple_names(p, &mut u));
                u
            })
            .collect();
        let uses: Vec<HashSet<String>> = uses
            .into_iter()
            .zip(&guards)
            .map(|(mut u, g)| {
                if let Some(g) = g {
                    pat_names_expr(g, &mut u);
                }
                u
            })
            .collect();
        let node = match self.lower_patterns(
            &arms,
            &uses,
            &guarded,
            place_root(&m.scrutinee).is_none(),
            &t,
            m.line,
            m.col,
        ) {
            Err(e)
                if e.code == "unreachable_arm"
                    && (e.line, e.col) == (m.line, m.col)
                    && m.arms.last().is_some_and(|a| is_else_arm(m, a)) =>
            {
                // P9a-7: the pattern of an `if let`/`let else`/`while let` matches every value
                let a = m.arms.last().expect("the else arm");
                if !a.body.is_empty() {
                    let (l, c) = a
                        .body
                        .first()
                        .map(Stmt::position)
                        .unwrap_or((m.line, m.col));
                    let msg = if m.form == MatchForm::WhileLet {
                        "the `while let` pattern matches every value, so the loop never ends by a failed match"
                    } else {
                        "the pattern matches every value, so the else block never runs"
                    };
                    return Err(terr(
                        l,
                        c,
                        "irrefutable_pattern",
                        msg,
                        "bind the value with `match` or a `let`",
                    ));
                }
                let mut m2 = m.clone();
                m2.arms.pop();
                m2.form = MatchForm::Match;
                return self.pattern_match(&m2, scope);
            }
            r => r?,
        };
        let bodies: Vec<Vec<Stmt>> = m.arms.iter().map(|a| a.body.clone()).collect();
        let tuples: Vec<Vec<(String, TuplePat)>> = m
            .arms
            .iter()
            .map(|a| {
                a.binders
                    .iter()
                    .zip(a.pats.iter())
                    .filter_map(|(b, p)| p.clone().map(|p| (b.clone(), p)))
                    .collect()
            })
            .collect();
        tree_or_types(
            &node,
            &groups,
            &tuples,
            &m.arms.iter().map(|a| (a.line, a.col)).collect::<Vec<_>>(),
        )?;
        if (matches!(&node, PNode::Test(v, ..) if v.is_empty())
            || matches!(&node, PNode::Guard(..)))
            && !is_plain_place(&m.scrutinee)
            && !matches!(m.scrutinee, Expr::StrLit(_))
        {
            // row VP: literal arms over a computed integer or `bool` test one local, so the scrutinee is evaluated once
            self.pat_tmp += 1;
            let tmp = format!("pruv_pat{}", self.pat_tmp);
            // (the fresh local is spliced before the chain, so a chain that returns on every path still ends the block)
            let mut out = vec![Stmt::Let(Let {
                ghost: false,
                borrowed: false,
                line: m.line,
                col: m.col,
                name: tmp.clone(),
                mutable: false,
                ty: t.to_key(),
                value: m.scrutinee.clone(),
                refine: None,
            })];
            out.extend(pat_stmts(
                &node,
                &pat_var(m.line, m.col, &tmp),
                &bodies,
                &tuples,
                &guards,
                m.line,
                m.col,
            )?);
            return Ok(out);
        }
        let mut out = pat_stmts(
            &node,
            &m.scrutinee,
            &bodies,
            &tuples,
            &guards,
            m.line,
            m.col,
        )?;
        if let PNode::Leaf(..) = node {
            if place_root(&m.scrutinee).is_none() {
                // the scrutinee is still evaluated, as in Rust
                self.pat_tmp += 1;
                out.insert(
                    0,
                    Stmt::Let(Let {
                        ghost: false,
                        borrowed: false,
                        line: m.line,
                        col: m.col,
                        name: format!("pruv_pat{}", self.pat_tmp),
                        mutable: false,
                        ty: t.to_key(),
                        value: m.scrutinee.clone(),
                        refine: None,
                    }),
                );
            }
            return Ok(vec![Stmt::If(If {
                capacity_guard: false,
                line: m.line,
                col: m.col,
                cond: Expr::BoolLit(BoolLit {
                    line: m.line,
                    col: m.col,
                    value: true,
                    ty: None,
                }),
                then: out,
                els: Vec::new(),
            })]);
        }
        let Some(st) = out.pop() else {
            unreachable!("a lowered match")
        };
        Ok(vec![st])
    }

    fn match_scrutinee(&mut self, e: &mut Expr, scope: &Scope) -> Res<GType> {
        if matches!(e, Expr::StrLit(l) if !l.empty) {
            return Ok(strt());
        }
        let ty = self.read_expr(
            e,
            scope,
            false,
            &[
                "map_get",
                "map_get_mut",
                "map_take",
                "vec_pop_front",
                "vec_at_mut",
                "vec_get",
            ],
        )?;
        if self.handle(&ty) {
            return Err(terr(
                e.line(),
                e.col(),
                "match_type",
                "cannot match a handle",
                "",
            ));
        }
        if ty.is_fixed_str() {
            return Err(fixed_str_position(e.line(), e.col()));
        }
        Ok(ty)
    }

    /// Product rows enter the same coverage matrix as the fields of an enum variant.
    /// Every column has its own temporary, including columns skipped by every arm.
    fn product_tree(
        &mut self,
        m: &Match,
        scope: &Scope,
        allow_views: bool,
    ) -> Res<(Vec<Stmt>, PNode)> {
        self.check_inout_context(&[&m.scrutinee], InoutContext::Value)?;
        let (line, col) = (m.line, m.col);
        let mut prefix = Vec::new();
        let mut components = Vec::new();
        let mut add = |me: &mut Self, ty: GType, value: Expr| {
            me.pat_tmp += 1;
            let name = format!("pruv_pat{}", me.pat_tmp);
            // A statement match on an Option<String> place reads its Some payload by
            // reference. Materialize the existing Option<ref str> view for the decision tree.
            let borrowed = allow_views
                && ty.to_key() == "option<string>"
                && me.option_string_place(&value, scope);
            let ty = if borrowed {
                GType::from_key("option<@ref<str>>")
            } else {
                ty
            };
            prefix.push(Stmt::Let(Let {
                ghost: false,
                borrowed,
                line,
                col,
                name: name.clone(),
                mutable: false,
                ty: ty.to_key(),
                value,
                refine: None,
            }));
            components.push((name, ty));
        };
        match &m.scrutinee {
            Expr::StructLit(lit) if lit.name == crate::gtype::TUPLE_PENDING => {
                for f in &lit.fields {
                    let mut probe = f.value.clone();
                    let ty = self.match_scrutinee(&mut probe, scope)?;
                    add(self, ty, f.value.clone());
                }
            }
            s => {
                let mut probe = s.clone();
                let ty = self.match_scrutinee(&mut probe, scope)?;
                let fields = crate::gtype::tuple_components(&ty.name).ok_or_else(|| {
                    terr(
                        line,
                        col,
                        "tuple_pattern_type",
                        format!("a tuple pattern needs a tuple, found {}", tn(&ty)),
                        "",
                    )
                })?;
                for (i, k) in fields.iter().enumerate() {
                    let read = Expr::FieldAccess(FieldAccess {
                        line,
                        col,
                        base: Box::new(s.clone()),
                        field: i.to_string(),
                        ty: None,
                    });
                    add(self, GType::from_key(k), read);
                }
                if !is_plain_place(s) {
                    self.pat_tmp += 1;
                    let name = format!("pruv_pat{}", self.pat_tmp);
                    for st in &mut prefix {
                        if let Stmt::Let(l) = st {
                            if let Expr::FieldAccess(f) = &mut l.value {
                                f.base = Box::new(pat_var(line, col, &name));
                            }
                        }
                    }
                    prefix.insert(
                        0,
                        Stmt::Let(Let {
                            ghost: false,
                            borrowed: false,
                            line,
                            col,
                            name,
                            mutable: false,
                            ty: ty.to_key(),
                            value: s.clone(),
                            refine: None,
                        }),
                    );
                }
            }
        }
        let mut rows = Vec::new();
        let mut patterns = Vec::new();
        let mut arms = Vec::new();
        let mut uses = Vec::new();
        for (k, a) in m.arms.iter().enumerate() {
            let (l, c) = (a.line, a.col);
            let slots = match a.ctor.as_str() {
                "@product" if a.pats.is_empty() => a
                    .binders
                    .iter()
                    .map(|b| SubPat::decode(b))
                    .collect::<Vec<_>>(),
                "_" => vec![SubPat::Wild; components.len()],
                "()" => {
                    let Some(Some(TuplePat::Tuple(_, _, ps))) = a.pats.first() else {
                        return Err(terr(
                            l,
                            c,
                            "tuple_pattern_type",
                            "expected a tuple pattern",
                            "",
                        ));
                    };
                    ps.iter()
                        .map(|p| match p {
                            TuplePat::Bind(_, _, n, false) => Ok(SubPat::Bind(n.clone())),
                            TuplePat::Wild => Ok(SubPat::Wild),
                            _ => Err(terr(
                                l,
                                c,
                                "tuple_pattern_type",
                                "a refutable tuple match takes flat component patterns",
                                "",
                            )),
                        })
                        .collect::<Res<Vec<_>>>()?
                }
                _ => {
                    return Err(terr(
                        l,
                        c,
                        "tuple_pattern_type",
                        "expected a tuple pattern or wildcard",
                        "",
                    ))
                }
            };
            if slots.len() != components.len() {
                return Err(terr(
                    l,
                    c,
                    "tuple_pattern_type",
                    format!(
                        "the pattern has {} components but the tuple has {}",
                        slots.len(),
                        components.len()
                    ),
                    "",
                ));
            }
            let mut row = PRow {
                tests: Vec::new(),
                binds: Vec::new(),
                arm: k,
            };
            let mut names = Vec::new();
            let mut used = HashSet::new();
            pat_names_stmts(&a.body, &mut used);
            let declared = body_decls(&a.body);
            for (pat, (name, ty)) in slots.iter().zip(&components) {
                if matches!(pat, SubPat::At(..)) {
                    return Err(terr(
                        l,
                        c,
                        "tuple_pattern_type",
                        "a tuple component takes a binder, wildcard, literal or constructor",
                        "",
                    ));
                }
                product_names(pat, &mut names);
                if matches!(pat, SubPat::Bind(_)) && ty.int_width().is_none() && *ty != boolt() {
                    return Err(terr(
                        l,
                        c,
                        "tuple_pattern_owned",
                        format!("a tuple binder cannot bind {}", tn(ty)),
                        "",
                    ));
                }
                row.add(name.clone(), ty.clone(), pat.clone());
            }
            let mut unique = HashSet::new();
            for name in names {
                if !unique.insert(name.clone())
                    || scope.contains_key(&name)
                    || declared.contains(&name)
                {
                    return Err(terr(
                        l,
                        c,
                        "shadow",
                        format!("{} is already defined", name),
                        "use a new name",
                    ));
                }
                used.insert(name);
            }
            rows.push(row);
            patterns.push(slots);
            uses.push(used);
            arms.push((l, c, None, a.ctor.clone(), Vec::new()));
        }
        let mut reached = vec![false; rows.len()];
        let node = self.pat_compile(
            rows,
            &mut reached,
            &mut 4096,
            &mut Vec::new(),
            &arms,
            &uses,
            &vec![false; arms.len()],
            line,
            col,
        )?;
        if let Some(k) = reached.iter().position(|b| !b) {
            let arm = &m.arms[k];
            if k + 1 != reached.len() || !is_else_arm(m, arm) {
                return Err(terr(
                    arm.line,
                    arm.col,
                    "unreachable_arm",
                    "this arm can never match",
                    "",
                ));
            }
            if let Some(st) = arm.body.first() {
                let (l, c) = st.position();
                return Err(terr(
                    l,
                    c,
                    "irrefutable_pattern",
                    "the pattern matches every value",
                    "bind the value with a match or a let",
                ));
            }
            patterns.pop(); // the implicit fallthrough of an exhaustive if let has no decision-tree leaf
        }
        let groups = or_groups(&m.arms.iter().map(|a| a.body.as_slice()).collect::<Vec<_>>());
        if groups.iter().enumerate().any(|(i, &g)| i != g) {
            let positions = m.arms.iter().map(|a| (a.line, a.col)).collect::<Vec<_>>();
            tree_or_types(&node, &groups, &vec![Vec::new(); m.arms.len()], &positions)?;
        }
        // Stable Rust patterns cannot destructure through Box. The checked decision
        // tree uses ordinary single-enum matches, whose payload lowering handles Box.
        fn boxed_pattern(p: &SubPat, boxed: &HashSet<(String, Option<String>)>) -> bool {
            match p {
                SubPat::Variant(en, ctor, subs) => {
                    en.as_ref()
                        .is_some_and(|name| boxed.contains(&(name.clone(), Some(ctor.clone()))))
                        || subs.iter().any(|sub| boxed_pattern(sub, boxed))
                }
                SubPat::At(_, sub) => boxed_pattern(sub, boxed),
                _ => false,
            }
        }
        if allow_views
            && !self.boxed_decls.is_empty()
            && patterns
                .iter()
                .flatten()
                .any(|p| boxed_pattern(p, &self.boxed_decls))
        {
            return Ok((prefix, node));
        }
        let mut leaves = vec![None; patterns.len()];
        product_leaves(&node, &mut Vec::new(), &mut leaves);
        let arms = patterns
            .into_iter()
            .zip(leaves)
            .map(|(patterns, leaf)| {
                let (path, renames) = leaf.expect("every product arm is reachable");
                ProductArm {
                    path,
                    patterns,
                    renames,
                }
            })
            .collect();
        let Stmt::Let(first) = &prefix[0] else {
            unreachable!("product input")
        };
        self.products.push(ProductShape { first: first.name.clone(), columns: components.len(),
            whole: prefix.len() != components.len(), literal: matches!(&m.scrutinee, Expr::StructLit(l) if l.name == crate::gtype::TUPLE_PENDING),
            arms });
        Ok((prefix, node))
    }

    /// P8: `match t { (a, b) => { B } }` is the destructuring `if true { let tmp: T = t; let a = tmp.0; ..; B }`
    /// (one shape, one arm; the components follow the match-pattern rule of `lower_arm_pat`).
    fn tuple_match(&mut self, m: &Match, scope: &Scope) -> Res<Stmt> {
        if m.arms.len() != 1 {
            return Err(terr(
                m.line,
                m.col,
                "match_arms",
                "a tuple has one shape, so its match has exactly one arm",
                "write one `(a, b) =>` arm",
            ));
        }
        let a = &m.arms[0];
        let mut probe = m.scrutinee.clone();
        let t = self.match_scrutinee(&mut probe, scope)?;
        let tmp = a.binders[0].clone();
        let Some(Some(TuplePat::Tuple(l, c, ps))) = a.pats.first() else {
            return Err(terr(
                a.line,
                a.col,
                "match_arms",
                "a tuple arm is written (a, b) =>",
                "",
            ));
        };
        let mut then = vec![Stmt::Let(Let {
            ghost: false,
            borrowed: false,
            line: a.line,
            col: a.col,
            name: tmp.clone(),
            mutable: false,
            ty: t.to_key(),
            value: m.scrutinee.clone(),
            refine: None,
        })];
        lower_arm_pat(&tmp, ps, &t, *l, *c, &mut then)?;
        then.extend(a.body.iter().cloned());
        Ok(Stmt::If(If {
            capacity_guard: false,
            line: m.line,
            col: m.col,
            cond: Expr::BoolLit(BoolLit {
                line: m.line,
                col: m.col,
                value: true,
                ty: None,
            }),
            then,
            els: Vec::new(),
        }))
    }

    /// P8b: a match of slice patterns over an array place `s` is the length test chain
    /// `if len(s) == k { let a: T = s[0]; .. A } else if len(s) >= k { .. let tail: ref [T] = subview(s, k, len(s)); B }
    /// else { .. }`, tested in source order; the last arm takes what the earlier arms leave and has no test. Lengths
    /// must be covered and every arm must match some length (type/match_arms).
    fn slice_match(&mut self, m: &Match, scope: &Scope) -> Res<Stmt> {
        let (line, col) = (m.line, m.col);
        if let Some(a) = m.arms.iter().find(|a| slice_arm_shape(&a.ctor).is_none()) {
            return Err(terr(
                a.line,
                a.col,
                "match_type",
                "a match mixes slice patterns with other patterns",
                "write every arm as a slice pattern",
            ));
        }
        if !matches!(m.scrutinee, Expr::Var(_) | Expr::FieldAccess(_))
            || place_root(&m.scrutinee).is_none()
        {
            return Err(terr(
                line,
                col,
                "match_type",
                "a slice pattern matches a local, a parameter or a field path rooted at one",
                "bind the value with a let first",
            ));
        }
        let mut probe = m.scrutinee.clone();
        let t = self.match_scrutinee(&mut probe, scope)?;
        if let Some((el, n)) = t.fixed_parts() {
            return self.fixed_slice_match(m, el.clone(), n);
        }
        let elem = t.array_elem().filter(|_| t.args.is_empty() && t.is_array());
        let Some(elem) = elem else {
            return Err(terr(
                line,
                col,
                "match_type",
                format!(
                    "a slice pattern matches an array ([i64], [u8], [u16] or [bool]), found {}",
                    tn(&t)
                ),
                "match a slice place, or use an if on len(..)",
            ));
        };
        let (mut exact, mut min_rest): (BTreeSet<usize>, Option<usize>) = (BTreeSet::new(), None);
        for a in &m.arms {
            let k = a.binders.len();
            let rest = slice_arm_shape(&a.ctor).is_some_and(|r| r.is_some());
            let shadowed = if rest {
                min_rest.is_some_and(|r| r <= k || (k..r).all(|n| exact.contains(&n)))
            } else {
                exact.contains(&k) || min_rest.is_some_and(|r| r <= k)
            };
            if shadowed && is_else_arm(m, a) {
                // P9a-8 (R-6u-9): the slice pattern of an `if let`/`let else`/`while let` matches every array
                if let Some(first) = a.body.first() {
                    let (l, c) = first.position();
                    let msg = if m.form == MatchForm::WhileLet {
                        "the `while let` pattern matches every value, so the loop never ends by a failed match"
                    } else {
                        "the pattern matches every value, so the else block never runs"
                    };
                    return Err(terr(
                        l,
                        c,
                        "irrefutable_pattern",
                        msg,
                        "bind the value with `match` or a `let`",
                    ));
                }
                let mut m2 = m.clone();
                m2.arms.pop();
                m2.form = MatchForm::Match;
                return self.slice_match(&m2, scope);
            }
            if shadowed {
                return Err(terr(
                    a.line,
                    a.col,
                    "match_arms",
                    "this slice pattern only matches lengths an earlier arm takes",
                    "remove the arm or move it before the arm that covers it",
                ));
            }
            if rest {
                min_rest = Some(min_rest.map_or(k, |r| r.min(k)));
            } else {
                exact.insert(k);
            }
        }
        let missing = match min_rest {
            None => (0..).find(|n| !exact.contains(n)),
            Some(r) => (0..r).find(|n| !exact.contains(n)),
        };
        if let Some(n) = missing {
            return Err(terr(
                line,
                col,
                "match_arms",
                format!("no arm matches a slice of length {}", n),
                "add an arm such as `[..]` or `[a, rest @ ..]` for the remaining lengths",
            ));
        }
        // An element read widens integer elements to i64 (as `s[i]` does), so prefix binders are i64 or bool.
        let elem = if elem.name == "bool" {
            elem
        } else {
            GType::i64()
        };
        let s = &m.scrutinee;
        let int = |v: usize| {
            Expr::IntLit(IntLit {
                line,
                col,
                value: v.to_string(),
                ty: None,
                kind: LitKind::Int,
            })
        };
        let call = |name: &str, args: Vec<Expr>| {
            Expr::Call(Call {
                line,
                col,
                name: name.into(),
                args,
                ty: None,
                targs: None,
                inst: None,
                old: None,
                opaque_c: false,
                ens_c: false,
            })
        };
        let len = || call("len", vec![s.clone()]);
        let arm_block = |a: &MatchArm| {
            let mut out = Vec::new();
            for (i, b) in a.binders.iter().enumerate() {
                if b != "_" {
                    out.push(Stmt::Let(Let {
                        ghost: false,
                        borrowed: false,
                        line: a.line,
                        col: a.col,
                        name: b.clone(),
                        mutable: false,
                        ty: elem.to_key(),
                        refine: None,
                        value: Expr::Index(Index {
                            line: a.line,
                            col: a.col,
                            array: Box::new(s.clone()),
                            index: Box::new(int(i)),
                            ty: None,
                        }),
                    }));
                }
            }
            if let Some(Some(r)) =
                slice_arm_shape(&a.ctor).filter(|r| r.is_some_and(|n| !n.is_empty()))
            {
                out.push(Stmt::Let(Let {
                    ghost: false,
                    borrowed: true,
                    line: a.line,
                    col: a.col,
                    name: r.to_string(),
                    mutable: false,
                    ty: t.to_key(),
                    refine: None,
                    value: call("subview", vec![s.clone(), int(a.binders.len()), len()]),
                }));
            }
            out.extend(a.body.iter().cloned());
            out
        };
        let last = m.arms.last().expect("a match has an arm");
        let mut els = arm_block(last);
        for a in m.arms[..m.arms.len() - 1].iter().rev() {
            let k = a.binders.len();
            let op = if slice_arm_shape(&a.ctor).is_some_and(|r| r.is_some()) {
                ">="
            } else {
                "=="
            };
            let cond = Expr::Binary(Binary {
                line: a.line,
                col: a.col,
                op: op.into(),
                left: Box::new(len()),
                right: Box::new(int(k)),
                ty: None,
            });
            els = vec![Stmt::If(If {
                capacity_guard: false,
                line: a.line,
                col: a.col,
                cond,
                then: arm_block(a),
                els,
            })];
        }
        if m.arms.len() == 1 {
            return Ok(Stmt::If(If {
                capacity_guard: false,
                line,
                col,
                cond: Expr::BoolLit(BoolLit {
                    line,
                    col,
                    value: true,
                    ty: None,
                }),
                then: els,
                els: Vec::new(),
            }));
        }
        Ok(els.pop().expect("the chain is one if"))
    }

    /// P7-1 B: a slice pattern on a `[T; N]` place. Every arm must match length `N` (Rust rejects the others), so
    /// the first arm is the only reachable one; it binds element reads `a[i]` of the element type. A named rest
    /// (`rest @ ..`) would view the array beyond a call-duration lend and stays `type/fixed_array_operation`.
    fn fixed_slice_match(&mut self, m: &Match, el: GType, n: u64) -> Res<Stmt> {
        let (line, col) = (m.line, m.col);
        for (k, a) in m.arms.iter().enumerate() {
            let rest = slice_arm_shape(&a.ctor).flatten();
            let width = a.binders.len() as u64;
            if rest.is_some_and(|r| !r.is_empty()) {
                return Err(terr(
                    a.line,
                    a.col,
                    "fixed_array_operation",
                    format!(
                        "a rest binding would view the fixed-length array [{}; {}] as a slice",
                        tn(&el),
                        n
                    ),
                    "use `..` without a name, or index the array directly",
                ));
            }
            let fits = if rest.is_some() {
                width <= n
            } else {
                width == n
            };
            if !fits {
                return Err(terr(
                    a.line,
                    a.col,
                    "match_arms",
                    format!(
                        "this slice pattern never matches a fixed-length array of length {}",
                        n
                    ),
                    format!("write {} element patterns, or fewer with `..`", n),
                ));
            }
            if k > 0 {
                return Err(terr(
                    a.line,
                    a.col,
                    "match_arms",
                    "this slice pattern only matches lengths an earlier arm takes",
                    "remove the arm or move it before the arm that covers it",
                ));
            }
        }
        let s = &m.scrutinee;
        let a = m.arms.first().expect("a match has an arm");
        let mut out = Vec::new();
        for (i, b) in a.binders.iter().enumerate() {
            if b != "_" {
                let index = Expr::IntLit(IntLit {
                    line,
                    col,
                    value: i.to_string(),
                    ty: None,
                    kind: LitKind::Int,
                });
                out.push(Stmt::Let(Let {
                    ghost: false,
                    borrowed: false,
                    line: a.line,
                    col: a.col,
                    name: b.clone(),
                    mutable: false,
                    ty: el.to_key(),
                    refine: None,
                    value: Expr::Index(Index {
                        line: a.line,
                        col: a.col,
                        array: Box::new(s.clone()),
                        index: Box::new(index),
                        ty: None,
                    }),
                }));
            }
        }
        out.extend(a.body.iter().cloned());
        Ok(Stmt::If(If {
            capacity_guard: false,
            line,
            col,
            cond: Expr::BoolLit(BoolLit {
                line,
                col,
                value: true,
                ty: None,
            }),
            then: out,
            els: Vec::new(),
        }))
    }

    fn match_stmt(&mut self, m: &mut Match, scope: &mut Scope) -> Res<()> {
        let t = self.match_scrutinee(&mut m.scrutinee, scope)?;
        self.match_arms(m, scope, t)
    }

    fn match_arms(&mut self, m: &mut Match, scope: &mut Scope, t: GType) -> Res<()> {
        let (line, col) = (m.line, m.col);
        let map_call = match &m.scrutinee {
            Expr::Call(call) if !self.funcs.contains_key(&call.name) => Some(call),
            _ => None,
        };
        let map_mut =
            map_call.is_some_and(|call| matches!(call.name.as_str(), "map_get_mut" | "vec_at_mut"));
        let map_take =
            map_call.is_some_and(|call| matches!(call.name.as_str(), "map_take" | "vec_pop_front"));
        let map_read = map_call.filter(|call| call.name == "map_get");
        let map_read_path = map_read.and_then(|call| {
            let (root, path) = field_place(&call.args[0]);
            let Expr::Var(v) = root else { return None };
            Some((v.name.clone(), path))
        });
        let nested_map_path = map_read.and_then(|call| {
            GType::from_key(expr_ty(&call.args[0]).as_deref()?).string_record_map_value()?;
            let (root, path) = field_place(&call.args[0]);
            let Expr::Var(v) = root else { return None };
            (!path.is_empty()
                && scope
                    .get(&v.name)
                    .is_some_and(|entry| entry.kind == "map_inout"))
            .then(|| (v.name.clone(), path))
        });
        // LG16-F2: a String / Option<String> map value is borrowed too (Rust `m.get(k)`; a String one viewed as `&str`)
        let text_read = map_read.is_some_and(|call| {
            crate::foreign_shim::inst_types(call)
                .0
                .get(1)
                .is_some_and(text_value)
        });
        let map_borrow = map_read.is_some()
            && (t.args.first().is_some_and(|ty| self.is_extended(ty))
                || nested_map_path.is_some()
                || text_read);
        self.check_inout_context(&[&m.scrutinee], InoutContext::Value)?;
        let user = self.is_enum(&t);
        let mutable_place = map_call.filter(|_| map_mut).and_then(|call| {
            let Expr::InoutArg(arg) = &call.args[0] else {
                return None;
            };
            let (root, path) = field_place(&arg.expr);
            let Expr::Var(v) = root else { return None };
            Some((v.name.clone(), path))
        });
        let mpath = self.match_inout_path(&m.scrutinee, &t, scope);
        // A mutable collection slot lends the active variant's vector. Other enum matches stay shared.
        let slot = match &m.scrutinee {
            Expr::Var(v)
                if user
                    && self.owned_element_enum(&t)
                    && self.value_arms.is_empty()
                    && scope.get(&v.name).is_some_and(|e| e.kind == "map_inout") =>
            {
                Some(v.name.clone())
            }
            _ => None,
        };
        if let Some(name) = &slot {
            self.check_borrow(line, col, name, &[])?;
        }
        let vec_read = self.rec_vec_get(field_place(&m.scrutinee).0);
        // R-6e-31h (SD-LANG-12): an owned String / array payload read through a borrowed place (a read parameter,
        // a field of a borrowed record or of a `vec_get` element) is viewed, not moved: Rust `match x.as_deref()`
        let elem_read = match field_place(&m.scrutinee) {
            (Expr::Call(c), path)
                if c.name == "vec_get"
                    && (!path.is_empty() || t.is_text_option())
                    && !self.funcs.contains_key(&c.name)
                    && !c.args.is_empty() =>
            {
                place_root(&c.args[0]).map(str::to_string)
            }
            _ => None,
        };
        // SD-LANG-14: an `Option<Vec<T>>` place is viewed too; its Some binder is the borrowed `Vec<T>` (Rust `as_ref()`)
        let view_payload_ok = t.owner.is_none()
            && t.name == "option"
            && (t.has_string_value()
                || t.args
                    .first()
                    .is_some_and(|a| a.owner.is_none() && (a.is_array() || a.name == "vec")));
        m.borrow = m.borrow
            || view_payload_ok
                && (elem_read.is_some()
                    || place_root(&m.scrutinee)
                        .and_then(|r| scope.get(r))
                        .is_some_and(|e| {
                            matches!(
                                e.kind,
                                "param" | "ref_local" | "map_iter" | "map_view" | "map_inout"
                            )
                        }));
        // GAPFIX-18 (LMAPVZ-G1): an `Option<R>` / `Option<E>` field (R, E own storage) of a read parameter or a `ref`
        // local is matched in place too; the Some binder borrows the payload (Rust `a.f.as_ref()`)
        let record_payload_ok = t.owner.is_none()
            && t.name == "option"
            && t.args
                .first()
                .is_some_and(|a| a.owner.is_none() && self.is_extended(a));
        // GAPFIX-20 (LMAPWM-G1b): the same field of a `vec_get` element is borrowed too (Rust `v[i].f.as_ref()`);
        // the element stays in the vector, so the binder may not move out of it
        m.borrow = m.borrow
            || record_payload_ok
                && matches!(m.scrutinee, Expr::FieldAccess(_) | Expr::Var(_))
                && !field_place(&m.scrutinee)
                    .1
                    .iter()
                    .any(|f| f.starts_with(|c: char| c.is_ascii_digit()))
                && (elem_read.is_some()
                    || matches!(field_place(&m.scrutinee).0, Expr::Var(_))
                        && place_root(&m.scrutinee)
                            .and_then(|r| scope.get(r))
                            .is_some_and(|e| matches!(e.kind, "param" | "ref_local" | "map_iter")));
        let option_place = match &m.scrutinee {
            Expr::Var(v)
                if record_payload_ok
                    && self.value_arms.is_empty()
                    && scope.get(&v.name).is_some_and(|e| e.kind == "inout") =>
            {
                Some((v.name.clone(), Vec::new()))
            }
            _ => None,
        };
        m.mutable_option = option_place.is_some();
        m.borrow |= m.mutable_option;
        let root = if m.mutable_option {
            None
        } else if m.borrow && !user {
            elem_read.or_else(|| place_root(&m.scrutinee).map(str::to_string))
        } else if let Some(mut call) = vec_read {
            // a nested borrowed element read borrows the outermost vector
            while let Some(inner) = self.rec_vec_get(field_place(&call.args[0]).0) {
                call = inner;
            }
            place_root(&call.args[0]).map(str::to_string)
        } else if let Some(call) = map_call.filter(|_| map_borrow && nested_map_path.is_none()) {
            place_root(&call.args[0]).map(str::to_string)
        } else if mpath.is_none() {
            self.match_root(&m.scrutinee, &t, scope)
        } else {
            None
        }; // G9 A0: root variable of an extended scrutinee path
        if t.owner.is_some() {
            return Err(terr(
                line,
                col,
                "generic_operation",
                format!("cannot match a value of the abstract type {}", t.name),
                "a type parameter has no variants; match on an Option, Result or enum that contains it",
            ));
        }
        let need: Vec<String> = if t.name == "option" {
            vec!["Some".to_string(), "None".to_string()]
        } else if t.name == "result" {
            vec!["Ok".to_string(), "Err".to_string()]
        } else if user {
            match self.tt.decl(&t.name) {
                Some(TypeDecl::Enum(e)) => e.variants.iter().map(|v| v.name.clone()).collect(),
                _ => Vec::new(),
            }
        } else {
            return Err(terr(
                line,
                col,
                "match_type",
                "can only match Option<i64>, Result<i64> or a user enum",
                "",
            ));
        };
        if !user {
            let got: Vec<&String> = m.arms.iter().map(|a| &a.ctor).collect();
            let got_set: BTreeSet<&String> = got.iter().cloned().collect();
            let need_set: BTreeSet<&String> = need.iter().collect();
            if got_set != need_set || got.len() != 2 || m.arms.iter().any(|a| a.enum_name.is_some())
            {
                let sorted: Vec<&String> = need_set.into_iter().collect();
                let joined = sorted
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(" and ");
                return Err(terr(
                    line,
                    col,
                    if map_mut {
                        "foreign_contract"
                    } else {
                        "match_arms"
                    },
                    format!("match needs exactly arms {}", joined),
                    "",
                ));
            }
        } else {
            let mut seen: Vec<&str> = Vec::new();
            for a in &m.arms {
                if a.enum_name.as_deref() != Some(t.name.as_str()) {
                    let what = match &a.enum_name {
                        Some(en) if !en.is_empty() => format!("{}::{}", en, a.ctor),
                        _ => a.ctor.clone(),
                    };
                    return Err(terr(
                        a.line,
                        a.col,
                        "match_arms",
                        format!("arm {} does not belong to enum {}", what, t.name),
                        format!("match arms are written {}::Variant", t.name),
                    ));
                }
                if !need.contains(&a.ctor) {
                    return Err(terr(
                        a.line,
                        a.col,
                        "unknown_variant",
                        format!("enum {} has no variant {}", t.name, a.ctor),
                        "",
                    ));
                }
                if seen.contains(&a.ctor.as_str()) {
                    return Err(terr(
                        a.line,
                        a.col,
                        "match_arms",
                        format!("arm {}::{} appears twice", t.name, a.ctor),
                        "",
                    ));
                }
                seen.push(&a.ctor);
            }
            let missing: Vec<String> = need
                .iter()
                .filter(|n| !seen.contains(&n.as_str()))
                .map(|n| format!("{}::{}", t.name, n))
                .collect();
            if !missing.is_empty() {
                return Err(terr(
                    line,
                    col,
                    "match_arms",
                    format!("match is missing arm(s): {}", missing.join(", ")),
                    "",
                ));
            }
        }
        // G-DB16-1: an array binder may be moved when the scrutinee is a plain owned local enum value that
        // no arm names again; the move then consumes the scrutinee (foreign.rs marks it moved)
        // LG36 (G-LG35-1): not while an enclosing match arm still views the same owner (active_roots): the outer
        // binder reads the payload the move would hand over
        let mut movable_scrut = false;
        if user && t.args.is_empty() {
            if let Expr::Var(v) = &m.scrutinee {
                if !self.arm_binders.contains(&v.name)
                    && !self.active_roots.iter().any(|(r, _)| *r == v.name)
                    && !self.open_scruts.contains(&v.name)
                    && scope.get(&v.name).is_some_and(|e| e.kind == "local")
                {
                    let mut named: HashSet<String> = HashSet::new();
                    for a in &m.arms {
                        crate::refine::stmt_names(&a.body, &mut named);
                    }
                    movable_scrut = !named.contains(&v.name);
                }
            }
        }
        // GAPFIX-33: an owned option scrutinee (a user call result, or an owned local no arm names; see the Some arm)
        let owned_opt_scrut = !user
            && !m.borrow
            && t.name == "option"
            && match &m.scrutinee {
                Expr::Call(c) => self.funcs.contains_key(&c.name),
                Expr::Var(v) => {
                    !self.arm_binders.contains(&v.name)
                        && !self.open_scruts.contains(&v.name)
                        && !self.active_roots.iter().any(|(r, _)| *r == v.name)
                        && scope.get(&v.name).is_some_and(|e| e.kind == "local")
                        && {
                            let mut named = HashSet::new();
                            for a in &m.arms {
                                crate::refine::stmt_names(&a.body, &mut named);
                            }
                            !named.contains(&v.name)
                        }
                }
                _ => false,
            };
        let groups = or_groups(&m.arms.iter().map(|a| a.body.as_slice()).collect::<Vec<_>>());
        let mut alt_names: Vec<Option<Vec<(String, GType)>>> = vec![None; m.arms.len()];
        let view = m.borrow && !user;
        for (ai, a) in m.arms.iter_mut().enumerate() {
            let mut sc = scope.clone();
            let (nl, nc) = if user { (a.line, a.col) } else { (line, col) };
            let saved_movable = self.match_movable.clone();
            let saved_binders = self.arm_binders.clone();
            let saved_records = self.record_binders.clone();
            let saved_boxed = self.boxed_binders.clone();
            self.arm_binders.extend(a.binders.iter().cloned());
            let ftypes: Vec<GType> = if user {
                let v: Vec<GType> = self
                    .fields_of(&t, Some(a.ctor.as_str()))?
                    .into_iter()
                    .map(|(_, ft)| ft)
                    .collect();
                if a.binders.len() != v.len() {
                    return Err(terr(
                        a.line,
                        a.col,
                        "match_arity",
                        format!(
                            "{}::{} has {} field(s), the pattern binds {}",
                            t.name,
                            a.ctor,
                            v.len(),
                            a.binders.len()
                        ),
                        "bind every field, in declaration order",
                    ));
                }
                v
            } else {
                let payload = if a.ctor == "Err" {
                    t.result_error()
                } else {
                    t.view_payload().or_else(|| t.args.first())
                };
                let payload = payload.cloned().unwrap_or_else(i64t);
                // R-6e-31h: the Some binder of a borrowed read views the String payload as `str`
                let payload = if (view || text_read) && a.ctor == "Some" && payload.is_owned_text()
                {
                    strt()
                } else {
                    payload
                };
                if a.ctor == "Ok"
                    && payload == unitt()
                    && a.binders.len() == 1
                    && a.binders[0].starts_with("pruv_else_")
                {
                    a.binders.clear(); // P8: the synthesized complement of `Err(e)` for Result<(), E>
                }
                if a.ctor == "Ok" && (payload == unitt()) != a.binders.is_empty() {
                    // LB8 R-6g7-1
                    let what = if payload == unitt() {
                        "binds no value, write `Ok(())`"
                    } else {
                        "carries a value, the pattern must bind it"
                    };
                    return Err(terr(
                        a.line,
                        a.col,
                        "match_arity",
                        format!("Ok of {} {}", tn(&t), what),
                        "write `Ok(())` for Result<(), E> and `Ok(v)` otherwise",
                    ));
                }
                vec![payload; a.binders.len()]
            };
            let lent = |t: &GType| slot.is_some() && crate::gtype::key_is_scalar_vec(&t.to_key());
            let vector_arm = ftypes.iter().any(lent);
            // Scalar binders are copies, so replacing One while using its old fields is safe.
            let copied_arm = slot.is_some()
                && ftypes
                    .iter()
                    .all(|t| t.int_width().is_some() || *t == boolt());
            if a.pat_lets == 0 && !a.pats.is_empty() {
                // P8: `Some((a, b))` binds the temporary a.binders[k]; its components become leading lets
                let mut lets = Vec::new();
                for (k, pat) in a.pats.iter().enumerate() {
                    if let (Some(TuplePat::Tuple(l, c, ps)), Some(bt)) = (pat, ftypes.get(k)) {
                        lower_arm_pat(&a.binders[k], ps, bt, *l, *c, &mut lets)?;
                    }
                }
                a.pat_lets = lets.len();
                lets.append(&mut a.body);
                a.body = lets;
            }
            // P9a-8 (R-6u-10): the alternatives of one or-pattern arm give each shared name one type
            let mut names: Vec<(String, GType)> = a
                .binders
                .iter()
                .zip(ftypes.iter())
                .enumerate()
                .filter(|(k, _)| !matches!(a.pats.get(*k), Some(Some(TuplePat::Tuple(..)))))
                .map(|(_, (b, bt))| (b.clone(), bt.clone()))
                .collect();
            names.extend(
                a.body[..a.pat_lets.min(a.body.len())]
                    .iter()
                    .filter_map(|s| match s {
                        Stmt::Let(l) => Some((l.name.clone(), GType::from_key(&l.ty))),
                        _ => None,
                    }),
            );
            or_alt_types(&groups, ai, &alt_names, &names, a.line, a.col)?;
            alt_names[ai] = Some(names);
            for (b, bt) in a.binders.iter().zip(ftypes.iter()) {
                if sc.contains_key(b) {
                    return Err(terr(
                        nl,
                        nc,
                        "shadow",
                        format!("{} is already defined", b),
                        "use a new name",
                    ));
                }
                // G9 A0: a buffer payload is a read view (like a parameter): returning it needs copy()
                let kind = if m.mutable_option {
                    "map_inout"
                } else if a.ctor != "Err" && t.view_payload().is_some() || view {
                    "ref_local"
                } else if lent(bt) {
                    "inout"
                } else if map_mut {
                    "map_inout"
                } else if map_borrow {
                    "map_view"
                } else if bt.is_array()
                    || *bt == strt()
                    || (user && bt.name == "option" && bt.has_string_value())
                {
                    "param"
                } else {
                    "local"
                };
                sc.insert(
                    b.clone(),
                    Entry {
                        ty: bt.clone(),
                        mutable: map_take || self.handle(bt),
                        kind,
                    },
                );
            }
            let open_scrut = match &m.scrutinee {
                Expr::Var(v) if user => Some(v.name.clone()),
                _ => None,
            };
            if user {
                let fnames: Vec<String> = self
                    .fields_of(&t, Some(a.ctor.as_str()))?
                    .into_iter()
                    .map(|(n, _)| n)
                    .collect();
                for ((b, bt), fname) in a.binders.iter().zip(ftypes.iter()).zip(fnames.iter()) {
                    // GAPFIX-33 audit: a `Vec<T>` binder too, so it moves only out of a movable scrutinee (an outer
                    // arm on the same owner would keep reading the moved buffer)
                    if self.is_struct(bt)
                        || self.is_enum(bt)
                        || bt.name == "string"
                        || bt.name == "vec" && !lent(bt)
                    {
                        self.record_binders.insert(b.clone());
                        if self
                            .boxed
                            .contains(&field_label(&t.name, Some(a.ctor.as_str()), fname))
                        {
                            self.boxed_binders.insert(b.clone());
                        }
                    }
                }
            }
            if let Some(r) = &open_scrut {
                self.open_scruts.push(r.clone());
            }
            if movable_scrut {
                for (b, bt) in a.binders.iter().zip(ftypes.iter()) {
                    // LG9 (G-DB15-2): a str binder too, for `return x` (see Return)
                    // LB9 (R-6g8-4): a struct binder too, for `let t = move b.f;` (see field_move_out)
                    if bt.is_array()
                        || *bt == strt()
                        || self.is_struct(bt)
                        || matches!(bt.name.as_str(), "vec" | "string")
                    {
                        self.match_movable.insert(b.clone());
                    }
                }
            }
            // GAPFIX-33 (LMAPPLAN202-G1): the struct Some binder of an owned option (a call result, or an owned local
            // no arm names) owns its record (SD-LANG-11), so `return Some(move h.name);` may move a field out of it
            if owned_opt_scrut && a.ctor == "Some" {
                for (b, bt) in a.binders.iter().zip(ftypes.iter()) {
                    if self.is_struct(bt) {
                        self.match_movable.insert(b.clone());
                    }
                }
            }
            if !user && !view && a.ctor == "Some" && t.has_buffer_value() {
                // R-6e-31b (SD-LANG-7): the match consumed the owned option, so the Some binder owns the payload;
                // an array binder moves on like a `Vec` binder (Rust `Some(t) => keep(t)`), it stays read-only
                for (b, bt) in a.binders.iter().zip(ftypes.iter()) {
                    if bt.is_array() {
                        self.match_movable.insert(b.clone());
                    }
                }
            }
            let active = root.as_ref().filter(|_| !map_borrow || a.ctor == "Some");
            let borrowed = mutable_place
                .as_ref()
                .or(option_place.as_ref())
                .filter(|_| a.ctor == "Some");
            let arm_path = mpath
                .as_ref()
                .filter(|_| !copied_arm)
                .or(nested_map_path.as_ref().filter(|_| a.ctor == "Some"));
            if let Some(r) = active {
                self.active_roots.push((r.clone(), map_read_path.is_some()));
            }
            if let Some((root, path)) = borrowed {
                self.map_roots
                    .push((root.clone(), path.clone(), a.binders.clone()));
            }
            if let Some(mp) = arm_path {
                self.match_paths.push(mp.clone());
            }
            let read_path = map_read_path.as_ref().filter(|_| a.ctor == "Some");
            if let Some(place) = read_path {
                self.map_read_paths.push(place.clone());
            }
            if vector_arm {
                self.map_roots
                    .push((slot.clone().unwrap(), Vec::new(), a.binders.clone()));
            }
            self.block(&mut a.body, &mut sc)?;
            if vector_arm {
                self.map_roots.pop();
            }
            if read_path.is_some() {
                self.map_read_paths.pop();
            }
            if arm_path.is_some() {
                self.match_paths.pop();
            }
            if borrowed.is_some() {
                self.map_roots.pop();
            }
            if active.is_some() {
                self.active_roots.pop();
            }
            if open_scrut.is_some() {
                self.open_scruts.pop();
            }
            self.match_movable = saved_movable;
            self.arm_binders = saved_binders;
            self.record_binders = saved_records;
            self.boxed_binders = saved_boxed;
        }
        // On a user enum this marks a reborrow of the mutable element, never an owned match.
        m.borrow |= slot.is_some();
        Ok(())
    }

    // ---- G9 A0: ownership of extended values, active-match borrows ----
    fn place_escape(&self, name: &str, line: i64, col: i64, scope: &Scope) -> Res<()> {
        // Place bindings are mutable inout entries; inout parameters are not rebindable.
        if let Some(entry) = scope.get(name).filter(|e| e.kind == "inout" && e.mutable) {
            let ty = &entry.ty;
            if self.is_extended(ty)
                || ty.is_collection()
                || ty.is_array()
                || *ty == strt()
                || crate::llvmgen::is_owned_result(&ty.to_key())
            {
                return Err(terr(line, col, "borrow_escape",
                    format!("place binding {name} cannot be returned, stored or moved"),
                    "copy(...) the value, or return / store it from the place's root after the binding's last use"));
            }
        }
        Ok(())
    }

    /// SD-LANG-15: remember the owned local or `take` parameter a bare name clones (a `move` would not); a second
    /// clone, or a clone of anything else, leaves an empty name so the `move` hint is only given for a single clone
    fn note_clone(&mut self, value: &Expr, scope: &Scope) {
        let name = match value {
            Expr::Var(v)
                if self.clone_name.is_none()
                    && scope
                        .get(&v.name)
                        .is_some_and(|e| e.kind == "local" || e.kind == "take") =>
            {
                v.name.clone()
            }
            _ => String::new(),
        };
        self.clone_name = Some(name);
    }

    /// `value` (already typed) is moved into an owning position (let, assignment, constructor field, return):
    /// a non-fresh extended value is cloned, which needs `alloc`; constructors, literals and calls are fresh.
    fn own(&mut self, value: &Expr, scope: &Scope) -> Res<()> {
        if let Expr::Var(v) = value {
            self.place_escape(&v.name, v.line, v.col, scope)?;
        }
        if Self::is_iteration_binder(value, scope) {
            return Err(terr(
                value.line(),
                value.col(),
                "foreign_move",
                "a map iteration binder cannot be used as an owned value",
                "",
            ));
        }
        if matches!(value, Expr::Var(v) if scope.get(&v.name).is_some_and(|e| e.kind == "map_inout" && !e.scalar_mut_binder()))
        {
            return Err(terr(
                value.line(),
                value.col(),
                "foreign_move",
                "a mutable collection binder cannot be used as an owned value",
                "",
            ));
        }
        if let Some(k) = expr_ty(value) {
            let t = GType::from_key(k);
            if self.handle(&t) && !matches!(value, Expr::Move(_) | Expr::Call(_)) {
                return Err(terr(
                    value.line(),
                    value.col(),
                    "foreign_move",
                    "a handle requires move or a call",
                    "",
                ));
            }
            // R-6e-20: a field read through a borrowed vector element is never owned
            if matches!(value, Expr::FieldAccess(_))
                && self.rec_vec_get(field_place(value).0).is_some()
                && (self.is_extended(&t)
                    || t.is_collection()
                    || crate::llvmgen::is_owned_result(k)
                    || t.is_array()
                    || t == strt())
            {
                return Err(terr(
                    value.line(),
                    value.col(),
                    "foreign_owned_type",
                    format!("vec_get cannot copy {}", tn(&t)),
                    "",
                ));
            }
            if self.is_extended(&t)
                && !matches!(
                    value,
                    Expr::EnumCtor(_) | Expr::StructLit(_) | Expr::Call(_) | Expr::Move(_)
                )
            {
                let copies_only_refs = self.decls.get(&t.name).is_some_and(|decl| {
                    crate::borrowed::borrowing_struct(decl) && decl.all_fields().iter().all(|field| {
                        let ty = GType::from_key(&field.ty);
                        field.borrowed || !(ty.is_array() || ty == strt() || ty.is_collection()
                            || ty.owns_string() || self.is_extended(&ty)
                            // SD-LANG-11: an owned `Option<P>` field (R-6e-31g) is cloned too
                            || ty.has_owned_value()
                            || matches!((ty.name.as_str(), ty.args.as_slice()), ("option", [x]) if self.is_extended(x)))
                    })
                });
                if !copies_only_refs {
                    self.used_effects.insert("alloc".to_string());
                    self.note_clone(value, scope);
                }
            }
            // R-6e-31g: copying an Option over an extended struct clones the payload
            if (matches!((t.name.as_str(), t.args.as_slice()), ("option", [x]) if t.owner.is_none() && self.is_extended(x))
                || matches!(value, Expr::FieldAccess(_))
                    && crate::llvmgen::option_record_vec_element(k).is_some())
                && !matches!(value, Expr::Ctor(_) | Expr::Call(_) | Expr::Move(_))
            {
                self.used_effects.insert("alloc".to_string());
                self.note_clone(value, scope);
            }
        }
        Ok(())
    }

    /// A constructor / struct-literal field argument: owning position, G2 explicit ownership for buffers.
    fn own_field(&mut self, value: &Expr, ftype: &GType, scope: &Scope, c: bool) -> Res<()> {
        if c {
            return Ok(());
        }
        if ftype.is_array() || *ftype == strt() {
            self.array_source(value.line(), value.col(), value, scope, false, ftype)?;
        }
        self.own(value, scope)
    }

    /// A constructor that initializes a boxed field allocates.
    fn ctor_allocs(&mut self, decl_name: &str, variant: Option<&str>, c: bool) {
        if !c
            && self
                .boxed_decls
                .contains(&(decl_name.to_string(), variant.map(|v| v.to_string())))
        {
            self.used_effects.insert("alloc".to_string());
        }
    }

    /// Root variable of a match scrutinee that is a variable / field path over an extended type, else None.
    fn match_root(&self, scrut: &Expr, t: &GType, scope: &Scope) -> Option<String> {
        if !self.is_extended(t) {
            return None;
        }
        let mut e: &Expr = scrut;
        while let Expr::FieldAccess(x) = e {
            e = &x.base;
        }
        if let Expr::Var(v) = e {
            if scope
                .get(&v.name)
                .map(|x| x.kind == "local" || x.kind == "param")
                .unwrap_or(false)
            {
                return Some(v.name.clone());
            }
        }
        None
    }

    /// R-6e-8: the held path of an extended match on an inout, element binding or mutable local field.
    fn match_inout_path(
        &self,
        scrut: &Expr,
        t: &GType,
        scope: &Scope,
    ) -> Option<(String, Vec<String>)> {
        if !self.is_extended(t) {
            return None;
        }
        let (e, fields) = field_place(scrut);
        if let Expr::Var(v) = e {
            if scope.get(&v.name).is_some_and(|x| {
                matches!(x.kind, "inout" | "map_inout")
                    || !fields.is_empty() && x.kind == "local" && x.mutable
            }) {
                return Some((v.name.clone(), fields));
            }
        }
        None
    }

    fn for_map(&mut self, st: &mut ForMap, scope: &Scope) -> Res<()> {
        if self.cur_cost {
            return Err(terr(
                st.line,
                st.col,
                "foreign_contract",
                "map iteration is not allowed in a function with a cost clause",
                "",
            ));
        }
        let consuming = matches!(st.place, Expr::Move(_));
        let (root, path) = if let Expr::Move(m) = &st.place {
            (m.name.clone(), m.fields.clone())
        } else {
            let (root, path) = field_place(&st.place);
            let Expr::Var(root) = root else {
                return Err(terr(
                    st.place.line(),
                    st.place.col(),
                    "foreign_contract",
                    "map iteration requires a binding or field path",
                    "",
                ));
            };
            (root.name.clone(), path)
        };
        let saved = self.field_move;
        if consuming {
            self.field_move = Some((st.place.line(), st.place.col()));
        }
        let ty = self.expr(&mut st.place, scope, false)?;
        self.field_move = saved;
        let val = match (ty.owner.is_none(), ty.name.as_str(), ty.args.as_slice()) {
            (true, "hashmap", [k, v, ..]) if k.is_owned_text()
                && (*v == i64t() || *v == boolt() || v.name == "u32" || self.collection_aggregate(v)
                    || consuming && (v.name == "usize" || text_value(v))) => v.clone(),
            _ if ty.is_array() || ty.view_base().is_some() || ty.is_vector() =>
                return Err(terr(st.line, st.col, "for_enumerate",
                    format!("`for (i, x) in` over {} takes an iterator: `for (i, x) in v.iter().enumerate()`", tn(&ty)),
                    "enumerate with `.iter().enumerate()` or pair two collections with `.iter().zip(w.iter())` (R-6q-4)")),
            _ => return Err(terr(st.place.line(), st.place.col(), "foreign_owned_type",
                "map iteration requires HashMap<String, V> with scalar or owned aggregate values", "")),
        };
        self.ckind = "invariant";
        for inv in &mut st.invariants {
            self.expect(inv, &boolt(), scope, true, None)?;
        }
        self.ckind = "code";
        let mut inner = scope.clone();
        for (name, ty) in [(&st.key, ty.args[0].clone()), (&st.val, val)] {
            if inner.contains_key(name) {
                return Err(terr(
                    st.line,
                    st.col,
                    "shadow",
                    format!("{} is already defined", name),
                    "use a new name",
                ));
            }
            inner.insert(
                name.clone(),
                Entry {
                    ty,
                    mutable: false,
                    kind: if consuming { "local" } else { "map_iter" },
                },
            );
        }
        self.map_iterations.push((root, path));
        let result = self.block(&mut st.body, &mut inner);
        self.map_iterations.pop();
        result
    }

    /// P4: resolves the types the parser left as `i64` in a lowered `for` (see parser `for_loop`). A range takes the
    /// width of its non-literal bound (the end bound first); a slice binder takes the element type, and a `Vec<T>`
    /// element read becomes `vec_get::<T>(v, K)`.
    fn for_types(&mut self, s: &mut If, scope: &Scope) -> Res<()> {
        let slice = for_loop_of(s).is_some_and(|w| w.for_head.as_ref().is_some_and(|h| h.slice));
        if !slice {
            let mut ty = None;
            for k in [1, 0] {
                let Stmt::Let(l) = &s.then[k] else {
                    unreachable!()
                };
                if ty.is_none() && !is_int_literal(&l.value) {
                    ty = Some(self.expr(&mut l.value.clone(), scope, false)?);
                }
            }
            let ty = ty.unwrap_or_else(i64t);
            if ty.int_width().is_none() {
                let Stmt::Let(l) = &s.then[1] else {
                    unreachable!()
                };
                return Err(terr(
                    l.value.line(),
                    l.value.col(),
                    "for_iterable",
                    format!("a for range needs integer bounds, found {}", tn(&ty)),
                    "",
                ));
            }
            for k in 0..3 {
                let Stmt::Let(l) = &mut s.then[k] else {
                    unreachable!()
                };
                l.ty = ty.to_key();
            }
            if let Some(Stmt::While(w)) = s.then.last_mut() {
                if w.for_head.as_ref().is_some_and(|h| h.rev) {
                    // L-gaps 14 (4.4t-RV): the body binder `i = K - 1` has the bound type too
                    let Some(Stmt::Let(l)) = w.body.first_mut() else {
                        unreachable!()
                    };
                    l.ty = ty.to_key();
                }
            }
            return Ok(());
        }
        if for_loop_of(s).is_some_and(|w| {
            w.for_head
                .as_ref()
                .is_some_and(|h| h.kind == ForKind::Split)
        }) {
            // Evaluate each delimiter once. A string place or literal stays borrowed, while
            // a char (including each member of an inline set) is copied into the loop.
            for stmt in &mut s.then {
                let Stmt::Let(p) = stmt else { break };
                if !p.name.starts_with("__pruv_split_pat_") {
                    break;
                }
                if matches!(p.ty.as_str(), "char" | "u8") {
                    continue;
                }
                let ty = if matches!(p.value, Expr::StrLit(_)) {
                    strt()
                } else {
                    self.text_expr(&mut p.value.clone(), scope, false)?
                };
                if ty.fixed_parts().is_some_and(|(e, _)| e.name == "char") {
                    p.ty = ty.to_key();
                    continue;
                }
                match ty.to_key().as_str() {
                    "char" => p.ty = "char".into(),
                    "str" | "string" => {
                        p.ty = "str".into();
                        p.borrowed = true;
                    }
                    _ => {
                        return Err(terr(
                            p.line,
                            p.col,
                            "type_mismatch",
                            "split expects a str or char pattern",
                            "",
                        ))
                    }
                }
            }
            return Ok(());
        }
        let Some(Stmt::While(w)) = s.then.last_mut() else {
            unreachable!()
        };
        let n = w.for_head.as_ref().map_or(1, |h| h.kind.element_lets());
        for k in 0..n {
            self.for_element_type(w, k, scope)?;
        }
        Ok(())
    }

    /// P4/P15: types the `k`-th element let of a lowered slice `for` (see `for_types`).
    fn for_element_type(&mut self, w: &mut While, k: usize, scope: &Scope) -> Res<()> {
        let (place, _) = for_element_read_at(&w.body, k);
        let (line, col) = (place.line(), place.col());
        let text_kind = w
            .for_head
            .as_ref()
            .map(|h| h.kind)
            .filter(|k| matches!(k, ForKind::Chars | ForKind::CharIndices | ForKind::Utf16));
        if let Some(kind) = text_kind {
            // R-6q-6: `for c in P.chars()` reads the characters of a str / String place; R-6q-6c: `P.encode_utf16()`
            // its UTF-16 units
            let utf16 = kind == crate::ast::ForKind::Utf16;
            let ct = self.text_expr(&mut place.clone(), scope, false)?;
            let base = ct.view_base().cloned().unwrap_or_else(|| ct.clone());
            if base != strt() && !base.is_owned_text() {
                return Err(terr(
                    line,
                    col,
                    "for_iterable",
                    format!(
                        "`{}` iterates a str or String, found {}",
                        if utf16 {
                            "encode_utf16()"
                        } else if kind == ForKind::CharIndices {
                            "char_indices()"
                        } else {
                            "chars()"
                        },
                        tn(&ct)
                    ),
                    "iterate an array with `v.iter()`",
                ));
            }
            let Some(Stmt::Let(l)) = w.body.get_mut(k) else {
                unreachable!()
            };
            l.ty = if utf16 { "u16" } else { "char" }.to_string();
            return Ok(());
        }
        let ct = self.expr(&mut place.clone(), scope, false)?;
        let base = ct.view_base().cloned().unwrap_or_else(|| ct.clone());
        let shared_record = w
            .for_head
            .as_ref()
            .is_some_and(|h| h.kind == ForKind::Shared)
            && base.name == "vec"
            && base.args.first().is_some_and(|e| {
                self.is_extended(e)
                    && self.is_struct(e)
                    && self
                        .struct_decl(&e.name)
                        .is_some_and(|d| !d.sealed && d.host.is_none() && d.tparams.is_empty())
            });
        let elem = if base.is_fixed_str() {
            return Err(fixed_str_position(line, col));
        } else if base.is_array() {
            elem_type(&base)
        } else if let Some((el, _)) = base.fixed_shape() {
            // P7-1 B: a fixed array iterates its N elements like a slice
            el.clone()
        } else if base.owner.is_none()
            && base.name == "vec"
            && k == 0
            && w.for_head.as_ref().is_some_and(|h| h.mutable)
        {
            return Err(terr(
                line,
                col,
                "for_iterable",
                format!(
                    "`iter_mut` over {} is not available yet (P16-2): only slices and fixed arrays",
                    tn(&ct)
                ),
                "iterate a slice or fixed array, or rebuild the Vec in an indexed loop",
            ));
        } else if base.owner.is_none()
            && base.name == "vec"
            && base.args.len() == 1
            && (base.args[0].int_width().is_some() || base.args[0] == boolt() || is_f64(&base.args[0])
                || base.args[0].to_key() == "string" && w.for_head.as_ref().is_some_and(|h| h.kind == ForKind::Shared)
                // R-6q-7 (gap 50): a plain (Copy) struct or enum element is read like `vec_get::<T>`
                || shared_record || self.is_plain_nominal(&base.args[0]) && !self.is_extended(&base.args[0]))
        {
            let elem = base.args[0].clone();
            let Some(Stmt::Let(l)) = w.body.get_mut(k) else {
                unreachable!()
            };
            let Expr::Index(i) = std::mem::replace(
                &mut l.value,
                Expr::BoolLit(BoolLit {
                    line,
                    col,
                    value: true,
                    ty: None,
                }),
            ) else {
                unreachable!()
            };
            l.value = Expr::Call(Call {
                line: i.line,
                col: i.col,
                name: "vec_get".into(),
                args: vec![*i.array, *i.index],
                ty: None,
                targs: Some(vec![elem.clone()]),
                inst: None,
                old: None,
                opaque_c: false,
                ens_c: false,
            });
            l.borrowed = shared_record || elem.to_key() == "string";
            if elem.to_key() == "string" {
                strt()
            } else {
                elem
            }
        } else if base.is_vector() {
            return Err(terr(line, col, "for_iterable",
                format!("a for loop over {} is not available: only Vec elements of integer, bool, f64 or plain struct / enum type", tn(&ct)),
                "iterate the indexes with `for i in 0..len(v)` and read with vec_get (owned elements: P15-2/P16)"));
        } else {
            return Err(terr(
                line,
                col,
                "for_iterable",
                format!(
                    "a for loop iterates a half-open range or a slice/Vec, found {}",
                    tn(&ct)
                ),
                "write `for i in a..b`; map iteration is `for (k, v) in m`",
            ));
        };
        let Some(Stmt::Let(l)) = w.body.get_mut(k) else {
            unreachable!()
        };
        l.ty = elem.to_key();
        Ok(())
    }

    fn is_iteration_binder(e: &Expr, scope: &Scope) -> bool {
        matches!(e, Expr::Var(v) if scope.get(&v.name).is_some_and(|entry| entry.kind == "map_iter"))
    }

    fn expect_str_arg(
        &mut self,
        e: &mut Expr,
        scope: &Scope,
        contract: bool,
        view: bool,
    ) -> Res<()> {
        let got = self.text_expr(e, scope, contract)?;
        if got.is_owned_text() && (Self::is_iteration_binder(e, scope) || contract && view) {
            return Ok(());
        }
        // GAPFIX-14a S1 (R-6d-3d): a String place is a `str` view in a view position (hand `&r.name` / `v[i].f.as_str()`)
        if view && self.string_place_view && !contract && got.is_owned_text() && string_place(e) {
            return Ok(());
        }
        self.check_expected_type(e, &strt(), None, got)?;
        Ok(())
    }

    fn view_context(e: &Call) -> PruvError {
        terr(e.line, e.col, "view_context",
            "subview(...) is only allowed as a direct argument to a non-inout array parameter of a function call",
            "pass it straight to a function, or use copy_range to make an owned array")
    }

    /// LG8: subview(a, lo, hi) as the only direct argument of the builtin copy; the array type is the source's
    fn copy_subview_arg(&mut self, x: &mut Call, scope: &Scope, c: bool) -> Res<GType> {
        if x.targs.is_some() {
            return Err(terr(
                x.line,
                x.col,
                "type_arity",
                "builtin subview takes no type arguments",
                "remove the `::<...>`",
            ));
        }
        if x.args.len() != 3 {
            return Err(terr(
                x.line,
                x.col,
                "arity",
                format!("subview takes 3 argument(s), got {}", x.args.len()),
                "",
            ));
        }
        let rooted = place_root(&x.args[0]).is_some();
        self.in_view = true;
        let r = (|| -> Res<GType> {
            let at = self.expect_array(&mut x.args[0], scope, c, false)?; // a view nested in the source is reported where it is
            if !rooted {
                self.in_view = false;
                return Err(Self::view_context(x));
            }
            if !at.is_array() {
                return Err(terr(
                    x.args[0].line(),
                    x.args[0].col(),
                    "type_mismatch",
                    format!("expected {}, found {}", tn(&GType::array()), tn(&at)),
                    "",
                ));
            }
            self.expect(&mut x.args[1], &i64t(), scope, c, None)?;
            self.expect(&mut x.args[2], &i64t(), scope, c, None)?;
            Ok(at)
        })();
        self.in_view = false;
        let at = r?;
        x.ty = Some(at.to_key());
        Ok(at)
    }

    /// `fixed`: the call's result cannot hold a borrow of its arguments, so a `[T; N]` may be lent as `[T]` (P7-1 B).
    fn expect_call_arg(
        &mut self,
        e: &mut Expr,
        ty: &GType,
        scope: &Scope,
        c: bool,
        f: &FuncInfo,
        n: &str,
        i: usize,
    ) -> Res<()> {
        if ty.is_vector()
            && self
                .nominal_slices
                .get(n)
                .is_some_and(|names| names.contains(&f.pnames[i]))
        {
            return self
                .user_arg_slices_inner(e, ty, scope, c, true, ViewUse::Slice)
                .map(|_| ());
        }
        let borrow = !f.foreign && !self.takes[n][i];
        let fixed = !f.holds_args;
        fill_ctor_targs(e, ty);
        if borrow && *ty == GType::array_u8() {
            if let Expr::StrLit(lit) = e {
                lit.ty = Some(ty.to_key());
                return Ok(());
            }
        }
        // P7-1 B: set right before user_arg_slices, which takes it on entry (a set flag must never outlive this call)
        self.fixed_borrow = borrow && fixed && !c;
        self.expect_user_arg(e, ty, scope, c, borrow)
    }

    /// a value in a view position: a `ref` let, the result of a `from` function or a `ref` field (check.py view_value)
    fn view_value(&mut self, e: &mut Expr, ty: &GType, scope: &Scope, c: bool) -> Res<()> {
        if let Expr::StrLit(lit) = e {
            if lit.empty {
                // R-6g9-3: `[]` is the static empty view of an array, never a str
                if !ty.is_array() {
                    return Err(empty_view_err(lit.line, lit.col));
                }
                lit.ty = Some(ty.to_key());
                self.empty_views.insert((lit.line, lit.col));
                return Ok(());
            }
        }
        // A view position holds a borrow of a place, not an owned `Vec` (check.py `view_value`).
        if self.user_arg_slices(e, ty, scope, c, true)? {
            return Err(terr(
                e.line(),
                e.col(),
                "borrow_signature",
                "a borrowed view needs a place, subview, borrowed result or string literal",
                "",
            ));
        }
        Ok(())
    }

    /// LG7-4 (R-6g9-24): a value `match` returned as a `ref str` view: every arm is a view of a place (a String
    /// place, a read-matched Some binder or a borrowed result), as the arms of a view `if` are
    fn view_match(&mut self, e: &mut Expr, ty: &GType, scope: &Scope) -> Res<()> {
        let old = self.view_arms.replace(self.value_arms.len() + 1);
        let r = self.value_match(e, Some(ty), scope, false);
        self.view_arms = old;
        r?;
        // LG7-4 (R-6g9-24): only a match over a borrowed place (R-6e-31h) prints its arms as views; a match over
        // an owned scrutinee (`match k { .. }` of an `Option<i64>`) would hand out its String arms by value
        match e {
            Expr::Call(c) if crate::ast::ValueMatch::is_view(c) => Ok(()),
            _ => Err(PruvError::new("type", e.line(), e.col(), "type_mismatch",
                "a value match returned as a view must match a borrowed place (a read parameter or its field)", "")),
        }
    }

    fn string_place_view_value(
        &mut self,
        e: &mut Expr,
        ty: &GType,
        scope: &Scope,
        c: bool,
    ) -> Res<()> {
        let old = std::mem::replace(&mut self.string_place_view, true);
        let r = self.view_value(e, ty, scope, c);
        self.string_place_view = old;
        r
    }

    /// GAPFIX-14a S3 (R-6w-9): `let s: ref str = if c { a } else { b }` (hand `let s: &str = if c { a } else { b };`):
    /// every arm is a view value (a nested value `if` too); a temporary arm has no place to borrow
    fn view_if(&mut self, e: &mut Expr, ty: &GType, scope: &Scope) -> Res<()> {
        let Expr::Call(call) = e else {
            unreachable!("view if")
        };
        self.static_lit = false;
        let [cond, then, els] = call.args.as_mut_slice() else {
            unreachable!("value if arity")
        };
        self.expect(cond, &boolt(), scope, false, None)?;
        for arm in [&mut *then, &mut *els] {
            let r = if matches!(arm, Expr::Call(x) if ValueIf::matches(x)) {
                self.view_if(arm, ty, scope)
            } else {
                self.string_place_view_value(arm, ty, scope, false)
            };
            // only a well-typed temporary is reported as one (an unknown function, a bad argument keeps its own code)
            if r.as_ref()
                .is_err_and(|err| matches!(err.code.as_str(), "borrow_signature" | "type_mismatch"))
                && matches!(arm, Expr::Call(x) if x.name != "subview" && !ValueIf::matches(x))
                && self.fresh_arm(arm)
            {
                // a call whose own arguments do not type-check (`string_from(false)`) keeps that error
                let mut alone = arm.clone();
                let found = self.expr(&mut alone, scope, false)?;
                // only an owned value of the view's own kind is a temporary to borrow (`len(a)` keeps type_mismatch)
                let owned = if *ty == strt() {
                    GType::from_key("string")
                } else {
                    ty.clone()
                };
                if found != owned {
                    return r;
                }
                return Err(terr(
                    arm.line(),
                    arm.col(),
                    "borrow_signature",
                    "an arm of a view value `if` is a temporary with no place to borrow",
                    "bind the value to a local first and borrow the local",
                ));
            }
            r?;
        }
        call.ty = Some(ty.to_key());
        Ok(())
    }

    /// R-6g9-3: a `[]` that no view position accepted (a call argument, an operand) is an error
    /// (several string-literal branches accept a StrLit without typing it)
    fn reject_stray_empty_views(&mut self, f: &Function) -> Res<()> {
        let mut stray: Option<(i64, i64)> = None;
        let seen = std::mem::take(&mut self.empty_views);
        let mut visit = |n: crate::foreign_shim::Node<'_>| {
            if let crate::foreign_shim::Node::Expr(Expr::StrLit(lit)) = n {
                if lit.empty
                    && !seen.contains(&(lit.line, lit.col))
                    && stray.is_none_or(|p| (lit.line, lit.col) < p)
                {
                    stray = Some((lit.line, lit.col)); // the first in source order (check.py)
                }
            }
        };
        for e in f
            .requires
            .iter()
            .chain(f.ensures.iter())
            .chain(f.decreases.iter())
        {
            crate::foreign_shim::walk_expr(e, &mut visit);
        }
        crate::foreign_shim::walk_stmts(&f.body, &mut visit);
        match stray {
            Some((line, col)) => Err(empty_view_err(line, col)),
            None => Ok(()),
        }
    }

    fn expect_user_arg(
        &mut self,
        e: &mut Expr,
        ty: &GType,
        scope: &Scope,
        c: bool,
        borrow_vector: bool,
    ) -> Res<()> {
        self.user_arg_slices(e, ty, scope, c, borrow_vector)
            .map(|_| ())
    }

    /// `expect_user_arg`, answering whether a `Vec` place was taken as an array slice argument.
    fn user_arg_slices(
        &mut self,
        e: &mut Expr,
        ty: &GType,
        scope: &Scope,
        c: bool,
        borrow_vector: bool,
    ) -> Res<bool> {
        self.user_arg_slices_inner(e, ty, scope, c, borrow_vector, ViewUse::Argument)
    }

    fn user_arg_slices_inner(
        &mut self,
        e: &mut Expr,
        ty: &GType,
        scope: &Scope,
        c: bool,
        borrow_vector: bool,
        usage: ViewUse,
    ) -> Res<bool> {
        let fixed_borrow = std::mem::take(&mut self.fixed_borrow);
        if let Expr::Call(x) = e {
            if matches!(x.name.as_str(), "string_trim_char" | "string_trim") {
                if !borrow_vector || *ty != strt() || c || self.in_view {
                    return Err(Self::view_context(x));
                }
                if x.targs.is_some() {
                    return Err(terr(
                        x.line,
                        x.col,
                        "type_arity",
                        format!("{} takes no type arguments", x.name),
                        "remove the `::<...>`",
                    ));
                }
                match (x.name.as_str(), &mut x.args[..]) {
                    ("string_trim", [text]) => {
                        self.string_place_view_value(text, &strt(), scope, false)?
                    }
                    ("string_trim_char", [text, pat]) => {
                        self.string_place_view_value(text, &strt(), scope, false)?;
                        self.expect(pat, &GType::from_key("char"), scope, false, None)?;
                    }
                    ("string_trim", _) => {
                        return Err(terr(x.line, x.col, "arity", "trim takes no arguments", ""))
                    }
                    _ => {
                        return Err(terr(
                            x.line,
                            x.col,
                            "arity",
                            "trim_matches takes one character",
                            "",
                        ))
                    }
                }
                x.ty = Some("str".into());
                return Ok(false);
            }
        }
        if let Expr::Call(x) = e {
            if x.name == "subview" {
                let string_view = *ty == strt();
                if (c && !matches!(usage, ViewUse::Comparison))
                    || !borrow_vector
                    || !(ty.is_array() || string_view || matches!(usage, ViewUse::Slice))
                    || self.in_view
                {
                    return Err(Self::view_context(x));
                }
                if x.targs.is_some() {
                    return Err(terr(
                        x.line,
                        x.col,
                        "type_arity",
                        "builtin subview takes no type arguments",
                        "remove the `::<...>`",
                    ));
                }
                if x.args.len() != 3 {
                    return Err(terr(
                        x.line,
                        x.col,
                        "arity",
                        format!("subview takes 3 argument(s), got {}", x.args.len()),
                        "",
                    ));
                }
                if string_view && !c {
                    self.slice_index(&mut x.args[0], scope);
                }
                if let Expr::FieldAccess(field) = &mut x.args[0] {
                    self.slice_index(&mut field.base, scope);
                }
                // GAPFIX-14a S1: a String field of `vec_get::<S>(v, i)` is a place source too
                let source_is_place = place_root(&x.args[0]).is_some()
                    || string_view && self.string_place_view && vec_elem_field(&x.args[0]);
                let string_element = string_view
                    && matches!(&x.args[0], Expr::Call(call)
                    if call.name == "vec_get" && !self.funcs.contains_key("vec_get")
                        && call.targs.as_ref().is_some_and(|args| args.len() == 1 && args[0].is_owned_text()));
                self.in_view = true;
                let r = (|| -> Res<()> {
                    // Check the source first so a nested view is reported where it is.
                    if string_view {
                        let got = if string_element {
                            self.text_expr(&mut x.args[0], scope, c)?
                        } else {
                            self.expr(&mut x.args[0], scope, c)?
                        };
                        if !source_is_place && !string_element {
                            return Err(Self::view_context(x));
                        }
                        if got != GType::array_u8()
                            && !((matches!(usage, ViewUse::Key)
                                || !c && self.string_place_view && string_place(&x.args[0]))
                                && got.is_owned_text())
                        {
                            self.check_expected_type(&x.args[0], ty, None, got)?;
                        }
                    } else {
                        self.expect(&mut x.args[0], ty, scope, c, None)?;
                    }
                    if !source_is_place && !string_element {
                        return Err(Self::view_context(x));
                    }
                    if string_view {
                        self.expect_index(&mut x.args[1], scope, c)?;
                        self.expect_index(&mut x.args[2], scope, c)?;
                    } else {
                        self.expect(&mut x.args[1], &i64t(), scope, c, None)?;
                        self.expect(&mut x.args[2], &i64t(), scope, c, None)?;
                    }
                    Ok(())
                })();
                self.in_view = false;
                r?;
                x.ty = Some(ty.to_key());
                return Ok(false);
            }
        }
        if *ty == strt() {
            if borrow_vector {
                if let Expr::StrLit(lit) = e {
                    lit.ty = Some(ty.to_key());
                    return Ok(false);
                }
            }
            return self
                .expect_str_arg(e, scope, c, borrow_vector)
                .map(|_| false);
        }
        if ty.name == "vecdeque"
            && matches!(e, Expr::Call(x) if matches!(x.name.as_str(), "vec_new" | "vec_push"))
        {
            return self.expect(e, ty, scope, c, None).map(|_| false);
        }
        if is_narrow(ty)
            && (matches!(e, Expr::IntLit(_))
                || literal_arithmetic(e)
                || (ty.to_key() == "usize" && self.builtin_len(e)))
        {
            return self.expect(e, ty, scope, c, None).map(|_| false);
        }
        // R-6w-2: the parameter type is the expected type of each value `if` arm (a narrow literal, a tuple literal)
        if (is_narrow(ty) || ty.name == "vecdeque" || crate::gtype::is_tuple_name(&ty.name))
            && matches!(e, Expr::Call(x) if ValueIf::matches(x) || crate::ast::ValueMatch::matches(x))
        {
            return self.expect(e, ty, scope, c, None).map(|_| false);
        }
        let got = if borrow_vector
            && (self.recursive_vec_element(ty) || self.collection_aggregate(ty) || nested_row(ty))
        {
            self.read_expr(e, scope, c, &["vec_get"])?
        } else {
            self.expr(e, scope, c)?
        };
        // A direct byte argument can use the stored byte, just like a byte comparison.
        // Never narrow an i64 place, arithmetic result or non-byte element.
        if ty.name == "u8"
            && ty.owner.is_none()
            && got == i64t()
            && matches!(e, Expr::Index(i) if matches!(expr_ty(&i.array).as_deref(), Some("array_u8" | "str" | "string" | "boxed_str")))
        {
            set_ty(e, ty);
            return Ok(false);
        }
        if borrow_vector
            && place_root(e).is_some()
            && key_is_vec_slice_arg(&got.to_key(), &ty.to_key())
        {
            return Ok(true);
        }
        if fixed_borrow && crate::gtype::key_is_fixed_borrow(&got.to_key(), &ty.to_key()) {
            // P7-1 B: a [T; N] argument is borrowed as a read-only [T] for this internal call only
            return Ok(false);
        }
        self.check_expected_type(e, ty, None, got)?;
        Ok(false)
    }

    fn match_path_held(&self, name: &str, path: &[String]) -> bool {
        self.match_paths
            .iter()
            .any(|(root, held)| root == name && paths_overlap(path, held))
    }

    fn check_iteration_borrow(&self, line: i64, col: i64, name: &str, path: &[String]) -> Res<()> {
        if self
            .for_holds
            .iter()
            .any(|(root, held)| root == name && (path.starts_with(held) || held.starts_with(path)))
        {
            let place = std::iter::once(name)
                .chain(path.iter().map(String::as_str))
                .collect::<Vec<_>>()
                .join(".");
            return Err(terr(line, col, "recursive_borrow",
                format!("cannot mutate or move {} while a for loop iterates it", place),
                "collect the changes and apply them after the loop, or use a while loop over indexes"));
        }
        if self
            .map_iterations
            .iter()
            .any(|(root, held)| root == name && (path.starts_with(held) || held.starts_with(path)))
        {
            let place = std::iter::once(name)
                .chain(path.iter().map(String::as_str))
                .collect::<Vec<_>>()
                .join(".");
            return Err(terr(
                line,
                col,
                "recursive_borrow",
                format!("cannot mutate or move {} during map iteration", place),
                "",
            ));
        }
        Ok(())
    }

    fn check_borrow(&self, line: i64, col: i64, name: &str, fields: &[String]) -> Res<()> {
        self.check_iteration_borrow(line, col, name, fields)?;
        if self.active_roots.iter().any(|(root, _)| root == name)
            || self.match_path_held(name, fields)
        {
            let mut parts: Vec<&str> = vec![name];
            parts.extend(fields.iter().map(|f| f.as_str()));
            return Err(terr(
                line,
                col,
                "recursive_borrow",
                format!(
                    "cannot assign to {} while a match on it is active",
                    parts.join(".")
                ),
                "copy the needed payload into a local, finish the match, then assign",
            ));
        }
        Ok(())
    }

    /// Arrays are moved or borrowed explicitly: a new array comes only from alloc/copy/a call.
    fn array_source(
        &mut self,
        line: i64,
        col: i64,
        value: &Expr,
        scope: &Scope,
        allow_local_var: bool,
        ty: &GType,
    ) -> Res<()> {
        if let Expr::Var(v) = value {
            self.place_escape(&v.name, v.line, v.col, scope)?;
        }
        if matches!(value, Expr::Call(_) | Expr::StrLit(_))
            || matches!(value, Expr::Move(_)) && (ty.is_array() || *ty == strt())
        {
            return Ok(()); // LG17 (G-DB28-2): `move t` of an owned str binding also hands over its bytes
        }
        if let Expr::Var(v) = value {
            if scope
                .get(&v.name)
                .map(|x| x.kind == "inout")
                .unwrap_or(false)
            {
                // G5 A0
                return Err(terr(
                    line,
                    col,
                    "array_alias",
                    format!(
                        "inout parameter {} is a borrowed array: it cannot be stored or returned",
                        v.name
                    ),
                    format!(
                        "write copy({}) to make an independent array (needs `! alloc`)",
                        v.name
                    ),
                ));
            }
        }
        if allow_local_var {
            if let Expr::Var(v) = value {
                if scope
                    .get(&v.name)
                    .map(|x| x.kind == "local")
                    .unwrap_or(false)
                {
                    return Ok(());
                }
            }
        }
        let alias = terr(
            line,
            col,
            "array_alias",
            if *ty == strt() {
                "a str value here must come from a string literal, copy(), substr() or a function call"
            } else {
                "an array value here must come from move, alloc(), copy() or a function call"
            },
            "write copy(x) to make an explicit copy (needs `! alloc`)",
        );
        // Provenance distinguishes a host view escaping into owned storage from an ordinary alias.
        if self.has_host_views
            && matches!(value, Expr::Var(v) if scope.get(&v.name).is_some_and(|x| x.kind == "ref_local"))
        {
            self.deferred_view_alias.get_or_insert(alias);
            Ok(())
        } else {
            Err(alias)
        }
    }

    /// The argument must be an array of any element type (G2 B0: or a str). coll (G6): a Vec/HashMap/String is accepted too.
    fn expect_array(&mut self, e: &mut Expr, scope: &Scope, c: bool, coll: bool) -> Res<GType> {
        let t = self.expr(e, scope, c)?;
        self.check_array_type(e, coll, t)
    }

    fn check_array_type(&self, e: &Expr, coll: bool, t: GType) -> Res<GType> {
        if t.owner.is_some() {
            return Err(terr(
                e.line(),
                e.col(),
                "generic_operation",
                format!("{} is an abstract type parameter, not an array", tn(&t)),
                "only [T] with T: Element can be indexed, measured or copied",
            ));
        }
        if !t.is_array() && t != strt() && !(coll && t.is_collection()) {
            return Err(terr(
                e.line(),
                e.col(),
                "type_mismatch",
                format!("expected {}, found {}", tn(&GType::array()), tn(&t)),
                "",
            ));
        }
        Ok(t)
    }

    // ---- expressions ----
    /// op: what the operand is used for (arithmetic, comparison, ...) when the operation needs a concrete type:
    /// an abstract type parameter there is a generic_operation error rather than a plain mismatch.
    fn expect(
        &mut self,
        e: &mut Expr,
        ty: &GType,
        scope: &Scope,
        contract: bool,
        op: Option<&str>,
    ) -> Res<GType> {
        if matches!(e, Expr::Call(call) if crate::ast::ValueIf::matches(call)) {
            // P9a-3: the expected type types every arm (a narrow literal arm takes it, not the first arm's i64)
            let t = self.value_if(e, Some(ty), scope, contract)?;
            return self.check_expected_type(e, ty, op, t);
        }
        if matches!(e, Expr::Call(call) if crate::ast::ValueMatch::matches(call)) {
            // P9a-5: the expected type types every arm
            let t = self.value_match(e, Some(ty), scope, contract)?;
            return self.check_expected_type(e, ty, op, t);
        }
        if let Expr::Call(call) = e {
            if ty.name == "vecdeque"
                && ty.owner.is_none()
                && matches!(call.name.as_str(), "vec_new" | "vec_push")
                && !self.funcs.contains_key(&call.name)
            {
                let t = self.call(call, scope, contract, true)?;
                set_ty(e, &t);
                return self.check_expected_type(e, ty, op, t);
            }
        }
        // R-6g9-3a (LMAPCB-G1): `[]` against a `[T; 0]` is the empty array literal (hand `let a: [&str; 0] = [];`)
        // Not in contracts: there a fixed array field of a literal must stay a place (`type/fixed_array_operation`).
        if let (Expr::StrLit(lit), Some((_, 0)), false) = (&*e, ty.fixed_parts(), contract) {
            if lit.empty {
                let (line, col) = (lit.line, lit.col);
                *e = Expr::Call(Call {
                    line,
                    col,
                    name: crate::ast::ARRAY_LIST.to_string(),
                    args: Vec::new(),
                    ty: None,
                    targs: None,
                    inst: None,
                    old: None,
                    opaque_c: false,
                    ens_c: false,
                });
            }
        }
        if let (Expr::Call(call), Some((el, _))) = (&mut *e, ty.fixed_shape()) {
            if is_array_lit(&call.name) {
                // P7-1: the expected [T; N] types the literal's elements
                let t = self.array_lit(call, Some(el), scope, contract)?;
                set_ty(e, &t);
                return self.check_expected_type(e, ty, op, t);
            }
        }
        if let (Expr::Binary(_), Some(width)) = (&*e, ty.int_width()) {
            if width.name != "i64" && !width.is_char() && literal_arithmetic(e) {
                type_literals(e, ty, width)?;
                return Ok(ty.clone());
            }
        }
        if let (Expr::IntLit(lit), Some(width)) = (&*e, ty.int_width()) {
            // P7: char/byte literals and constant uses have a fixed type and are compared below
            if lit.kind == crate::ast::LitKind::Int {
                if width.is_char() {
                    return Err(terr(
                        lit.line,
                        lit.col,
                        "type_mismatch",
                        "expected char, found an integer literal",
                        "write a char literal such as 'a', or char(x) with x: u32",
                    ));
                }
                let t = check_int_literal(lit, width)?;
                set_ty(e, &t);
                return Ok(t);
            }
        }
        if ty.to_key() == "usize" && self.builtin_len(e) {
            self.expr(e, scope, contract)?;
            set_ty(e, ty);
            return Ok(ty.clone());
        }
        fill_ctor_targs(e, ty);
        resolve_tuple_lit(e, ty);
        let t = self.expr(e, scope, contract)?;
        self.check_expected_type(e, ty, op, t)
    }

    /// P7-1: `[a, b, c]` / `[x; N]`. With `want` every element is checked against it; without it the first
    /// element that is not a bare integer literal fixes T (all bare literals: i64).
    fn array_lit(
        &mut self,
        call: &mut Call,
        want: Option<&GType>,
        scope: &Scope,
        c: bool,
    ) -> Res<GType> {
        let n = array_lit_length(call);
        let el = match want {
            Some(w) => w.clone(),
            None => match call.args.iter_mut().find(|a| !bare_lit(a)) {
                Some(Expr::StrLit(lit)) if !lit.empty => strt(),
                Some(Expr::StructLit(lit))
                    if lit.name == crate::gtype::TUPLE_PENDING && !self.ctx_generic =>
                {
                    let comps = lit
                        .fields
                        .iter_mut()
                        .map(|f| self.expr(&mut f.value, scope, c))
                        .collect::<Res<Vec<_>>>()?;
                    let name = crate::gtype::tuple_name(&comps);
                    let ty = GType::new(&name, Vec::new());
                    if ty.is_scalar_tuple() && !self.decls.contains_key(&name) {
                        let fields = lit
                            .fields
                            .iter()
                            .zip(comps)
                            .map(|(f, t)| FieldDecl {
                                borrowed: false,
                                line: f.line,
                                col: f.col,
                                name: f.name.clone(),
                                ty: t.to_key(),
                            })
                            .collect();
                        let decl = TypeDecl::Struct(StructDecl {
                            sealed: false,
                            line: lit.line,
                            col: lit.col,
                            name: name.clone(),
                            fields,
                            tparams: Vec::new(),
                            invariants: Vec::new(),
                            invariant_lines: Vec::new(),
                            host: None,
                        });
                        self.arg_decls.insert(name.clone(), 0);
                        self.decls.insert(name, decl.clone());
                        self.tt.insert_scalar_tuple(decl);
                    }
                    ty
                }
                Some(a) => self.expr(a, scope, c)?,
                None => i64t(),
            },
        };
        if el == strt() {
            for a in &mut call.args {
                let Expr::StrLit(lit) = a else {
                    return Err(terr(
                        a.line(),
                        a.col(),
                        "fixed_array_element",
                        "a str array element must be a static string literal",
                        "",
                    ));
                };
                if lit.empty {
                    return Err(empty_view_err(lit.line, lit.col));
                }
                lit.ty = Some("str".into());
            }
        } else if !el.is_scalar_tuple()
            && !crate::llvmgen::fieldless_enum(&self.tt, &el.name)
            && el != boolt()
            && el != GType::f64()
            && el.int_width().is_none()
            && !(n.owner.is_some() && is_element(&el, &self.elem_params))
        {
            return Err(terr(
                call.line,
                call.col,
                "fixed_array_element",
                format!(
                    "a fixed-length array holds scalar integers, char, bool, str or f64, found {}",
                    tn(&el)
                ),
                "use a buffer ([T]) or a Vec for other elements",
            ));
        }
        if el != strt() {
            for a in &mut call.args {
                self.expect(a, &el, scope, c, None)?;
            }
        }
        if let Some(k) = n.const_value() {
            crate::parser::fixed_size(call.line, call.col, &el, k)?;
        }
        Ok(GType::fixed_with_len(el, n))
    }

    fn text_position(&mut self, arg: &mut Expr, scope: &Scope, contract: bool) -> Res<()> {
        let ty = self.expr(arg, scope, contract)?;
        if ty.to_key() != "usize" {
            self.check_expected_type(arg, &i64t(), None, ty)?;
        }
        Ok(())
    }

    /// P3: an index is i64 or any unsigned scalar integer (`u8`..`usize`); a literal index stays i64.
    fn expect_index(&mut self, e: &mut Expr, scope: &Scope, contract: bool) -> Res<GType> {
        if bare_lit(e) {
            return self.expect(e, &i64t(), scope, contract, Some("index"));
        }
        let t = self.expr(e, scope, contract)?;
        if t.int_width().is_some_and(|w| !w.signed && !w.is_char()) {
            return Ok(t);
        }
        self.check_expected_type(e, &i64t(), Some("index"), t)
    }

    /// P3: a `decreases` measure is any scalar integer type (proved >= 0 and decreasing as an Int).
    fn expect_measure(&mut self, e: &mut Expr, scope: &Scope, contract: bool) -> Res<GType> {
        if bare_lit(e) {
            return self.expect(e, &i64t(), scope, contract, Some("decreases measure"));
        }
        let t = self.expr(e, scope, contract)?;
        // P7: `char` is an integer width in the table but has no arithmetic, so it is not a measure (R-6p-5)
        if t.int_width().is_some_and(|w| !w.is_char()) {
            return Ok(t);
        }
        self.check_expected_type(e, &i64t(), Some("decreases measure"), t)
    }

    fn check_expected_type(&self, e: &Expr, ty: &GType, op: Option<&str>, t: GType) -> Res<GType> {
        if t != *ty {
            if let Some(op) = op {
                if is_narrow(&t) {
                    match op {
                        "unary minus" | "~" | "!" | "&" | "|" | "^" | "<<" | ">>" => {
                            return Err(small_int_op(e.line(), e.col(), op));
                        }
                        "index" => {
                            return Err(small_int_unsupported(
                                e.line(),
                                e.col(),
                                format!(
                                    "index must be i64 or an unsigned integer type, found {}",
                                    t.name
                                ),
                                "write i64(x) or usize(x)",
                            ));
                        }
                        "range bound" => {
                            return Err(small_int_unsupported(
                                e.line(),
                                e.col(),
                                format!("{} must be i64; {} here requires P4", op, t.name),
                                "write i64(x)",
                            ));
                        }
                        _ => {}
                    }
                }
                if t.owner.is_some()
                    && !matches!(
                        op,
                        "~" | "&"
                            | "|"
                            | "^"
                            | "<<"
                            | ">>"
                            | "index"
                            | "decreases measure"
                            | "range bound"
                    )
                {
                    return Err(terr(
                        e.line(),
                        e.col(),
                        "generic_operation",
                        format!("{} is not allowed on the abstract type {}", if op == "!" { "a boolean operation" } else { op }, t.name),
                        "a type parameter can be copied, passed, returned and stored; == works on it in contracts only",
                    ));
                }
            }
            if crate::gtype::key_is_fixed_borrow(&t.to_key(), &ty.to_key()) {
                // P7-1 B: the only [T; N] -> [T] conversion is a read argument of an internal call (user_arg_slices)
                return Err(terr(e.line(), e.col(), "fixed_array_operation",
                    format!("a fixed-length array {} is lent as {} only as a read argument of a Pruv function call", tn(&t), tn(ty)),
                    "pass it directly to a function with a plain [T] parameter (not take, inout, extern, or one whose result borrows it), or copy the elements into a buffer"));
            }
            return Err(terr(
                e.line(),
                e.col(),
                "type_mismatch",
                format!("expected {}, found {}", tn(ty), tn(&t)),
                "",
            ));
        }
        Ok(t)
    }

    // The right operand supplies a literal on the left with its width.
    // Return its type as well when it has already been checked.
    /// P18a (RUST_PARITY §15.4, §15.6): `f64(i)` and the f64 builtins. None when `e` is not one of them.
    fn f64_builtin(&mut self, e: &mut Call, scope: &Scope, c: bool) -> Res<Option<GType>> {
        let n = e.name.clone();
        let (args, ret): (usize, GType) = match n.as_str() {
            "f64" => (1, f64t()),
            "f64_sat" => match e.targs.as_deref() {
                Some([t]) if t.int_width().is_some_and(|w| !w.is_char()) => (1, t.clone()),
                _ => {
                    return Err(terr(
                        e.line,
                        e.col,
                        "type_arity",
                        "f64_sat requires one integer type argument",
                        "write f64_sat::<u8>(x)",
                    ))
                }
            },
            "f64_is_nan" | "f64_is_finite" | "f64_is_infinite" => (1, boolt()),
            "f64_ln" | "f64_sqrt" | "f64_abs" | "f64_fract" | "f64_floor" | "f64_ceil"
            | "f64_round" | "pruv_round_away" => (1, f64t()),
            "f64_pow" | "f64_min" | "f64_max" => (2, f64t()),
            "f64_clamp" => (3, f64t()),
            // SD-LANG-3 R-6z1-11: Rust f64::from_bits over a u64 (total; NaN payloads are not observable)
            "f64_from_bits" => (1, f64t()),
            // SD-LANG-4 R-6z1-12: Rust f64::to_bits (a NaN gives some NaN pattern)
            "f64_to_bits" => (1, GType::new("u64", Vec::new())),
            _ => return Ok(None),
        };
        // the proof and both printers pick the f64 builtin by name, so a user fn of the same name never shadows it
        if e.args.len() != args {
            return Err(terr(
                e.line,
                e.col,
                "arity",
                format!("{} takes {} argument(s), got {}", n, args, e.args.len()),
                "",
            ));
        }
        if n != "f64_sat" && e.targs.is_some() {
            return Err(terr(
                e.line,
                e.col,
                "type_arity",
                format!("{} takes no type arguments", n),
                "",
            ));
        }
        if n == "f64_from_bits" {
            self.expect(
                &mut e.args[0],
                &GType::new("u64", Vec::new()),
                scope,
                c,
                None,
            )?;
            return Ok(Some(ret));
        }
        for a in e.args.iter_mut() {
            let t = self.expr(a, scope, c)?;
            if n == "f64" {
                if !t.int_width().is_some_and(|w| !w.is_char()) {
                    return Err(terr(
                        a.line(),
                        a.col(),
                        "type_mismatch",
                        format!("f64 expects an integer, found {}", tn(&t)),
                        "",
                    ));
                }
            } else if t != f64t() {
                return Err(terr(
                    a.line(),
                    a.col(),
                    "type_mismatch",
                    format!("{} expects f64, found {}", n, tn(&t)),
                    "write f64 literals with a dot: 1.0",
                ));
            }
        }
        Ok(Some(ret))
    }

    /// SD-LANG 6 (R-6p-5a): in a contract, a comparison may mix `usize` and `i64` operands (both are mathematical
    /// integers in the proof). Only a non-literal right operand is typed on its own here; a literal keeps the left
    /// operand's type. Returns true when the comparison was typed as such a mixed comparison.
    fn contract_mixed_usize(
        &mut self,
        c: bool,
        lt: &GType,
        rt: Option<&GType>,
        right: &mut Expr,
        scope: &Scope,
    ) -> Res<bool> {
        let usz = GType::new("usize", Vec::new());
        let mixed =
            |a: &GType, b: &GType| (*a == usz && *b == i64t()) || (*a == i64t() && *b == usz);
        if !c || (*lt != usz && *lt != i64t()) {
            return Ok(false);
        }
        if let Some(rt) = rt {
            return Ok(mixed(lt, rt));
        }
        if bare_lit(right) || self.builtin_len(right) {
            return Ok(false);
        }
        let saved = right.clone();
        let rt = self.expr(right, scope, c)?;
        if mixed(lt, &rt) {
            return Ok(true);
        }
        *right = saved;
        Ok(false)
    }

    fn builtin_len(&self, e: &Expr) -> bool {
        matches!(e, Expr::Call(call) if matches!(call.name.as_str(), "len" | "pruv_chars_count") && !self.funcs.contains_key(&call.name))
    }

    fn scalar_left(
        &mut self,
        x: &mut Binary,
        scope: &Scope,
        c: bool,
    ) -> Res<(GType, Option<GType>)> {
        let (left, right) = (&mut x.left, &mut x.right);
        if matches!(
            x.op.as_str(),
            "+" | "-" | "==" | "!=" | "<" | "<=" | ">" | ">="
        ) && self.builtin_len(left)
            && !bare_lit(right)
            && !self.builtin_len(right)
        {
            let rt = self.expr(right, scope, c)?;
            let lt = if rt.to_key() == "usize" {
                self.expect(left, &rt, scope, c, None)?
            } else {
                self.expr(left, scope, c)?
            };
            return Ok((lt, Some(rt)));
        }
        if bare_lit(left) && !bare_lit(right) {
            let rt = self.expr(right, scope, c)?;
            let lt = if is_narrow(&rt) {
                self.expect(left, &rt, scope, c, None)?
            } else {
                self.expr(left, scope, c)?
            };
            return Ok((lt, Some(rt)));
        }
        Ok((self.expr(left, scope, c)?, None))
    }

    // Lower before classifying reads: a field access borrows its vector
    // element. Contract indices stay Index for the vector proof model.
    fn slice_index(&self, e: &mut Expr, scope: &Scope) {
        let Expr::Index(i) = e else { return };
        let Expr::Var(v) = &*i.array else { return };
        if !self
            .nominal_slices
            .get(&self.cur_name)
            .is_some_and(|names| names.contains(&v.name))
        {
            return;
        }
        let Some(entry) = scope
            .get(&v.name)
            .filter(|x| matches!(x.kind, "param" | "inout") && x.ty.is_vector())
        else {
            return;
        };
        let (line, col) = (i.line, i.col);
        let Expr::Index(i) = std::mem::replace(
            e,
            Expr::BoolLit(BoolLit {
                line,
                col,
                value: false,
                ty: None,
            }),
        ) else {
            unreachable!()
        };
        *e = Expr::Call(Call {
            line,
            col,
            name: "vec_get".into(),
            args: vec![*i.array, *i.index],
            ty: None,
            targs: Some(entry.ty.args.clone()),
            inst: None,
            old: None,
            opaque_c: false,
            ens_c: false,
        });
    }

    fn read_expr(&mut self, e: &mut Expr, scope: &Scope, c: bool, allowed: &[&str]) -> Res<GType> {
        if !c {
            self.slice_index(e, scope);
        }
        let saved = self.read_context.take();
        if let Expr::Call(call) = e {
            if allowed.contains(&call.name.as_str()) {
                self.read_context = Some(call as *const Call as usize);
            }
        }
        let result = self.expr(e, scope, c);
        self.read_context = saved;
        result
    }

    fn text_comparison_arg(
        &mut self,
        arg: &mut Expr,
        scope: &Scope,
        c: bool,
        n: &str,
    ) -> Res<GType> {
        // R-6g6-3a (LMAPCA-G1): a borrowed `subview` str range is compared in place (hand
        // `s.as_bytes()[a..b] == *b"lit"`), no copy
        if matches!(arg, Expr::Call(x) if x.name == "subview") {
            self.user_arg_slices_inner(arg, &strt(), scope, c, true, ViewUse::Comparison)?;
            // only a `str` source; a `[u8]` subview has no str range to compare
            if let Expr::Call(x) = &*arg {
                if expr_ty(&x.args[0]).as_deref() != Some("str") {
                    let found = expr_ty(&x.args[0]).clone().unwrap_or_default();
                    return Err(terr(
                        x.line,
                        x.col,
                        "type_mismatch",
                        format!(
                            "{n} over a subview needs a str source, found {}",
                            tn(&GType::from_key(&found))
                        ),
                        "compare a str range, or copy the bytes first",
                    ));
                }
            }
            return Ok(strt());
        }
        self.scalar_text_arg(arg, scope, c)
    }

    // Only immediate scalar consumers may read a temporary text view in expression position.
    fn scalar_text_arg(&mut self, arg: &mut Expr, scope: &Scope, c: bool) -> Res<GType> {
        if let Expr::Call(x) = arg {
            if matches!(
                x.name.as_str(),
                "subview" | "string_trim_char" | "string_trim"
            ) {
                if x.name == "subview"
                    && x.args
                        .first()
                        .and_then(|a| self.place_type(a, scope))
                        .is_some_and(|t| t.view_base().unwrap_or(&t).is_array())
                {
                    return Err(Self::view_context(x));
                }
                self.string_place_view_value(arg, &strt(), scope, c)?;
                return Ok(strt());
            }
        }
        self.text_expr(arg, scope, c)
    }

    fn text_expr(&mut self, e: &mut Expr, scope: &Scope, contract: bool) -> Res<GType> {
        if !contract {
            self.slice_index(e, scope);
        }
        let saved = self.borrowed_text.take();
        if let Expr::Call(call) = e {
            self.borrowed_text = Some(call as *const Call as usize);
        }
        let result = self.expr(e, scope, contract);
        self.borrowed_text = saved;
        result
    }

    fn expr(&mut self, e: &mut Expr, scope: &Scope, contract: bool) -> Res<GType> {
        self.expr_with_path(e, scope, contract, &[])
    }

    fn expr_with_path(
        &mut self,
        e: &mut Expr,
        scope: &Scope,
        contract: bool,
        path: &[String],
    ) -> Res<GType> {
        if !contract {
            self.slice_index(e, scope);
        }
        let t = self.expr_inner(e, scope, contract, path)?;
        if contract && self.handle(&t) {
            return Err(terr(
                e.line(),
                e.col(),
                "foreign_contract",
                "observe the handle before the proof",
                "",
            ));
        }
        set_ty(e, &t);
        Ok(t)
    }

    fn expr_inner(&mut self, e: &mut Expr, scope: &Scope, c: bool, path: &[String]) -> Res<GType> {
        if self.ckind == "cost"
            && (matches!(e, Expr::Spent(_))
                || matches!(e, Expr::Var(v) if v.name == "result")
                || matches!(e, Expr::Call(v) if v.name == "old"))
        {
            self.s5_errors.push((
                self.cur_name.clone(),
                terr(
                    e.line(),
                    e.col(),
                    "cost_expr",
                    "cost cannot contain spent, result or old",
                    "",
                ),
            ));
            if let Expr::Call(call) = e {
                let mut types = Vec::new();
                for a in &mut call.args {
                    types.push(self.expr(a, scope, c)?);
                }
                return Ok(types.into_iter().next().unwrap_or_else(i64t));
            }
            return Ok(if matches!(e, Expr::Var(_)) && self.cur_ret != unitt() {
                self.cur_ret.clone()
            } else {
                i64t()
            });
        }
        if let Expr::Spent(_) = e {
            if !self.cur_cost || !matches!(self.ckind, "invariant" | "assert") {
                self.s5_errors.push((
                    self.cur_name.clone(),
                    terr(
                        e.line(),
                        e.col(),
                        "spent_context",
                        "spent is only allowed in invariant/assert of a cost function",
                        "",
                    ),
                ));
            }
            return Ok(i64t());
        }
        match e {
            Expr::Spent(_) => unreachable!("spent handled above"),
            Expr::IntLit(x) if x.kind != crate::ast::LitKind::Int => {
                Ok(GType::from_key(x.ty.as_deref().unwrap_or("i64")))
            }
            Expr::IntLit(x) => check_int_literal(x, &intwidth::I64),
            Expr::BoolLit(_) => Ok(boolt()),
            Expr::StrLit(x) => {
                if x.empty {
                    return Err(empty_view_err(x.line, x.col));
                }
                if !c && !std::mem::take(&mut self.static_lit) {
                    self.used_effects.insert("alloc".to_string());
                }
                Ok(strt())
            }
            Expr::Var(x) => {
                if x.name == "result" && !scope.contains_key("result") {
                    return Err(terr(
                        x.line,
                        x.col,
                        "result_scope",
                        "`result` is only allowed in ensures",
                        "",
                    ));
                }
                Ok(self.lookup(x.line, x.col, &x.name, scope, path)?.ty)
            }
            Expr::Unary(x) => {
                if x.op == "*" {
                    let error = || {
                        terr(
                            x.line,
                            x.col,
                            "type_mismatch",
                            "dereference requires a mutable scalar collection binder",
                            "",
                        )
                    };
                    let Expr::Var(var) = x.operand.as_ref() else {
                        return Err(error());
                    };
                    let binding = self.lookup(x.line, x.col, &var.name, scope, &[])?;
                    if !binding.scalar_mut_binder() {
                        return Err(error());
                    }
                    *e = Expr::Var(var.clone());
                    return Ok(binding.ty);
                }
                if x.op == "-" {
                    if !bare_lit(&x.operand) {
                        let t = self.expr(&mut x.operand, scope, c)?;
                        if t.name == "f64" && t.owner.is_none() {
                            return Ok(t); // P18a: IEEE negation (sign flip, exact)
                        }
                        if t.int_width().is_some_and(|w| w.is_char()) {
                            return Err(terr(
                                x.line,
                                x.col,
                                "char_op",
                                "operator `unary minus` is unsupported on char",
                                "convert first: u32(c)",
                            ));
                        }
                        self.check_expected_type(&x.operand, &i64t(), Some("unary minus"), t)?;
                        return Ok(i64t());
                    }
                    self.expect(&mut x.operand, &i64t(), scope, c, Some("unary minus"))?;
                    Ok(i64t())
                } else if x.op == "~" {
                    self.expect(&mut x.operand, &i64t(), scope, c, Some("~"))?;
                    Ok(i64t())
                } else {
                    self.expect(&mut x.operand, &boolt(), scope, c, Some("!"))?;
                    Ok(boolt())
                }
            }
            Expr::Binary(x) => {
                let op = match x.op.as_str() {
                    "@div" => "/".into(),
                    "@rem" => "%".into(),
                    _ => x.op.clone(),
                };
                match op.as_str() {
                    "+" | "-" | "*" | "/" | "%" | "<" | "<=" | ">" | ">=" => {
                        let ordering = matches!(op.as_str(), "<" | "<=" | ">" | ">=");
                        let operation = Some(if ordering { "ordering" } else { "arithmetic" });
                        let (lt, rt) = self.scalar_left(x, scope, c)?;
                        let lt = if lt.int_width().is_some() {
                            lt
                        } else if is_f64(&lt) {
                            if op == "%" {
                                return Err(terr(
                                    x.line,
                                    x.col,
                                    "type_mismatch",
                                    "operator `%` is not defined on f64 (P18a)",
                                    "use f64_fract for the fractional part",
                                ));
                            }
                            lt
                        } else {
                            self.check_expected_type(&x.left, &i64t(), operation, lt)?
                        };
                        if !ordering && lt.int_width().is_some_and(|w| w.is_char()) {
                            // P7 (R-6t-1): a char is not a number
                            return Err(terr(
                                x.line,
                                x.col,
                                "char_op",
                                format!("operator `{}` is not defined on char", op),
                                "convert to a number first: u32(c), and back with char(x)",
                            ));
                        }
                        if ordering
                            && self.contract_mixed_usize(
                                c,
                                &lt,
                                rt.as_ref(),
                                &mut x.right,
                                scope,
                            )?
                        {
                            return Ok(boolt());
                        }
                        if let Some(rt) = rt {
                            self.check_expected_type(&x.right, &lt, operation, rt)?;
                        } else if !ordering
                            && !matches!(op.as_str(), "+" | "-")
                            && self.builtin_len(&x.right)
                        {
                            let rt = self.expr(&mut x.right, scope, c)?;
                            self.check_expected_type(&x.right, &lt, operation, rt)?;
                        } else {
                            self.expect(&mut x.right, &lt, scope, c, operation)?;
                        }
                        if ordering && !c {
                            specialize_byte_comparison(x);
                        }
                        if !lt.int_width().is_some_and(|w| w.signed) {
                            x.op = op;
                        }
                        Ok(if ordering { boolt() } else { lt })
                    }
                    "&" | "|" | "^" | "<<" | ">>" => {
                        let shift = matches!(op.as_str(), "<<" | ">>");
                        let (left, right) = if shift {
                            (self.expr(&mut x.left, scope, c)?, None)
                        } else {
                            self.scalar_left(x, scope, c)?
                        };
                        if !left.int_width().is_some_and(|w| !w.is_char()) {
                            self.check_expected_type(&x.left, &i64t(), Some(&op), left.clone())?;
                        }
                        if shift {
                            let count = self.expr(&mut x.right, scope, c)?;
                            if !count.int_width().is_some_and(|w| !w.is_char()) {
                                return Err(terr(
                                    x.right.line(),
                                    x.right.col(),
                                    "type_mismatch",
                                    format!(
                                        "expected an integer shift count, found {}",
                                        tn(&count)
                                    ),
                                    "",
                                ));
                            }
                        } else if let Some(right) = right {
                            self.check_expected_type(&x.right, &left, Some(&op), right)?;
                        } else {
                            self.expect(&mut x.right, &left, scope, c, Some(&op))?;
                        }
                        Ok(left)
                    }
                    "==" | "!=" => {
                        if !c {
                            self.slice_index(&mut x.left, scope);
                        }
                        // Literal operands are static borrows. Lower before ownership, contract
                        // expansion and verification so all paths use the same text model.
                        let (lt, rt) = if matches!(&*x.left, Expr::StrLit(l) if !l.empty) {
                            set_ty(&mut x.left, &strt());
                            (strt(), None)
                        } else if matches!(&*x.left, Expr::Call(call) if matches!(call.name.as_str(), "vec_get" | "subview" | "string_trim" | "string_trim_char"))
                        {
                            (self.text_comparison_arg(&mut x.left, scope, c, &op)?, None)
                        } else {
                            self.scalar_left(x, scope, c)?
                        };
                        let text = |t: &GType| {
                            t.owner.is_none()
                                && matches!(t.name.as_str(), "str" | "string" | "boxed_str")
                        };
                        if text(&lt) {
                            let right = if matches!(&*x.right, Expr::StrLit(l) if !l.empty) {
                                set_ty(&mut x.right, &strt());
                                strt()
                            } else {
                                self.text_comparison_arg(&mut x.right, scope, c, &op)?
                            };
                            if !text(&right)
                                || matches!(*x.left, Expr::Move(_))
                                || matches!(*x.right, Expr::Move(_))
                            {
                                return Err(terr(
                                    x.line,
                                    x.col,
                                    "eq_type",
                                    "text equality borrows two str or String operands",
                                    "",
                                ));
                            }
                            let (line, col) = (x.line, x.col);
                            let Expr::Binary(b) = std::mem::replace(
                                e,
                                Expr::BoolLit(BoolLit {
                                    line,
                                    col,
                                    value: false,
                                    ty: None,
                                }),
                            ) else {
                                unreachable!()
                            };
                            let eq = Expr::Call(Call {
                                line,
                                col,
                                name: "string_eq".into(),
                                args: vec![*b.left, *b.right],
                                ty: Some("bool".into()),
                                targs: None,
                                inst: None,
                                old: None,
                                opaque_c: false,
                                ens_c: false,
                            });
                            *e = if op == "==" {
                                eq
                            } else {
                                Expr::Unary(Unary {
                                    line,
                                    col,
                                    op: "!".into(),
                                    operand: Box::new(eq),
                                    ty: None,
                                })
                            };
                            return Ok(boolt());
                        }
                        if lt.is_collection_owner() {
                            // G6
                            return Err(terr(
                                x.line,
                                x.col,
                                "eq_type",
                                "collections cannot be compared with ==",
                                "compare lengths and elements: len(a) == len(b) && forall k in 0..len(a): a[k] == b[k]",
                            ));
                        }
                        if lt.is_fixed() || rt.as_ref().is_some_and(|t| t.is_fixed()) {
                            // P7-1: z3 array equality would also compare the elements past N
                            return Err(terr(
                                x.line,
                                x.col,
                                "fixed_array_operation",
                                "fixed-length arrays cannot be compared with == yet",
                                "compare the elements: forall k in 0..N: a[k] == b[k]",
                            ));
                        }
                        if lt.is_array() {
                            return Err(terr(
                                x.line,
                                x.col,
                                "eq_type",
                                "arrays cannot be compared with ==",
                                "compare lengths and elements: len(a) == len(b) && forall k in 0..len(a): a[k] == b[k]",
                            ));
                        }
                        if lt.view_payload().is_some()
                            || (lt.owner.is_none() && dependencies(&lt).iter().any(|n| self.buffered.contains(n)))
                            // L-gaps 20: `Option<[T; N]>`, the payload's cells past N are free too
                            || self.holds_fixed(&lt)
                        {
                            // G9 A0
                            return Err(terr(
                                x.line,
                                x.col,
                                "eq_type",
                                format!("values of {} contain arrays or str and cannot be compared with ==", tn(&lt)),
                                "compare tags, lengths and indexed contents instead",
                            ));
                        }
                        if !is_f64(&lt) && self.holds_f64(&lt) {
                            // P18a-2 (RUST_PARITY §16.2): a contract == on a compound value is identity, Rust's
                            // PartialEq is IEEE per field (NaN != NaN, 0.0 == -0.0)
                            return Err(terr(
                                x.line,
                                x.col,
                                "eq_type",
                                format!(
                                    "values of {} contain f64 and cannot be compared with ==",
                                    tn(&lt)
                                ),
                                "match the value and compare the f64 fields with ==",
                            ));
                        }
                        if c {
                            // P7-1 R1: an instantiation holding a [T; N] makes this == unsound (check_eq_targs)
                            collect_tparams(&lt, &mut self.eq_tparams);
                        }
                        if lt.owner.is_some() && !c {
                            return Err(terr(
                                x.line,
                                x.col,
                                "generic_operation",
                                format!("== is not allowed on the abstract type {} in code", lt.name),
                                "runtime equality only compares i64 or bool; == on a type parameter works in contracts",
                            ));
                        }
                        if lt.int_width().is_none()
                            && lt != boolt()
                            && !is_f64(&lt)
                            && !c
                            && !self.code_eq_enum(&lt)
                            && !self.code_eq_option(&lt)
                        {
                            return Err(terr(x.line, x.col, "eq_type",
                                "== in code compares integers, bool, plain enums and Option/Result of those (R-6e-30, R-6e-30c)",
                                "use match"));
                        }
                        if self.contract_mixed_usize(c, &lt, rt.as_ref(), &mut x.right, scope)? {
                            return Ok(boolt());
                        }
                        if let Some(rt) = rt {
                            self.check_expected_type(&x.right, &lt, None, rt)?;
                        } else {
                            self.expect(&mut x.right, &lt, scope, c, None)?;
                        }
                        if !c {
                            specialize_byte_comparison(x);
                        }
                        Ok(boolt())
                    }
                    "&&" | "||" | "==>" => {
                        if op == "==>" && !c {
                            return Err(terr(
                                x.line,
                                x.col,
                                "contract_only",
                                "==> is only allowed in contracts",
                                "",
                            ));
                        }
                        self.expect(&mut x.left, &boolt(), scope, c, Some("a boolean operation"))?;
                        self.with_x_guard(&x.left, op != "||", c, |ck| {
                            ck.expect(
                                &mut x.right,
                                &boolt(),
                                scope,
                                c,
                                Some("a boolean operation"),
                            )
                        })?;
                        Ok(boolt())
                    }
                    _ => Err(terr(x.line, x.col, "internal", "unknown expression", "")),
                }
            }
            Expr::Move(x) => {
                self.place_escape(&x.name, x.line, x.col, scope)?;
                self.check_borrow(x.line, x.col, &x.name, &x.fields)?;
                if scope
                    .get(&x.name)
                    .is_some_and(|entry| entry.kind == "map_iter")
                {
                    return Err(terr(
                        x.line,
                        x.col,
                        "foreign_move",
                        "a map iteration binder cannot be moved",
                        "",
                    ));
                }
                if !x.fields.is_empty() {
                    let mut ty = self.lookup(x.line, x.col, &x.name, scope, &x.fields)?.ty;
                    if self.record_binders.contains(&x.name)
                        && self
                            .decls
                            .get(&ty.name)
                            .is_some_and(crate::borrowed::borrowing_struct)
                    {
                        return Err(terr(
                            x.line,
                            x.col,
                            "borrow_signature",
                            "a borrowing payload must move whole",
                            "",
                        ));
                    }
                    for field in &x.fields {
                        if !self.is_struct(&ty) {
                            return Err(field_move_error(x));
                        }
                        // R-6g9-6: ref fields never own the value they store.
                        if self.ref_field(&ty.name, field) {
                            return Err(terr(
                                x.line,
                                x.col,
                                "array_alias",
                                "a borrowed view cannot be moved",
                                "",
                            ));
                        }
                        ty = self.field_type(x.line, x.col, &ty, field)?;
                    }
                    if ty.is_array() && self.field_move != Some((x.line, x.col)) {
                        return Err(terr(
                            x.line,
                            x.col,
                            "array_alias",
                            "an array field cannot be moved",
                            "use copy() to make an independent array",
                        ));
                    }
                    if self.field_move != Some((x.line, x.col)) {
                        return Err(field_move_error(x));
                    }
                    return Ok(ty);
                }
                // G6: liveness and position rules for binding moves are checked by foreign::check_ownership.
                if c {
                    return Err(terr(
                        x.line,
                        x.col,
                        "foreign_move",
                        "move only where ownership is consumed",
                        "contracts read parameters and locals directly; remove `move`",
                    ));
                }
                let entry = self.lookup(x.line, x.col, &x.name, scope, &[])?;
                if self.handle(&entry.ty) && !matches!(entry.kind, "local" | "take") {
                    return Err(terr(
                        x.line,
                        x.col,
                        "foreign_move",
                        "cannot move a borrowed handle",
                        "",
                    ));
                }
                if self.record_binders.contains(&x.name)
                    && (!self.match_movable.contains(&x.name)
                        || self.boxed_binders.contains(&x.name))
                {
                    // L-gaps 16 (LG15-MB): a struct or enum binder is moved whole only out of a consuming match on an
                    // owned local that no arm and no enclosing arm names (the payload is then handed over)
                    return Err(terr(x.line, x.col, "array_alias",
                        format!("binder {} views the scrutinee's payload and cannot be moved", x.name),
                        "match on an owned local that no arm and no enclosing arm names, or copy the fields you need"));
                }
                if entry.kind == "inout"
                    && entry.ty.name == "hashmap"
                    && self.inout_collection_move != Some((x.line, x.col))
                {
                    return Err(terr(
                        x.line,
                        x.col,
                        "foreign_move",
                        "cannot move an inout map",
                        "use m = map_insert(move m, k, v) to insert in place",
                    ));
                }
                if entry.kind == "inout"
                    && entry.ty.name == "vec"
                    && self.inout_collection_move != Some((x.line, x.col))
                {
                    return Err(terr(
                        x.line,
                        x.col,
                        "foreign_move",
                        "cannot move an inout vector",
                        "use v = vec_push(move v, x) to append in place",
                    ));
                }
                if (entry.ty.is_array() || entry.ty == strt())
                    && !matches!(entry.kind, "local" | "take")
                    && self.array_replace.as_deref() != Some(x.name.as_str())
                    && !self.match_movable.contains(&x.name)
                // G-DB16-1: array binder of a consuming match
                {
                    if matches!(entry.kind, "param" | "inout") && entry.ty == strt() {
                        // LG9-SB1: `take s: str` is not an owned str for a move (it ends in type/foreign_move);
                        // the owned str is a local copy
                        return Err(terr(x.line, x.col, "array_alias",
                            format!("parameter {} is a borrowed str and cannot be moved", x.name),
                            format!("copy it into an owned local: `let t: str = copy({});` then pass `move t`", x.name)));
                    }
                    if matches!(entry.kind, "param" | "inout") {
                        return Err(terr(
                            x.line,
                            x.col,
                            "array_alias",
                            format!(
                                "parameter {} is a borrowed array and cannot be moved",
                                x.name
                            ),
                            format!(
                                "declare `take {}: {}` or use copy({})",
                                x.name,
                                tn(&entry.ty),
                                x.name
                            ),
                        ));
                    }
                    if entry.kind == "ref_local" && entry.ty == strt() {
                        // L-gaps 10 A3: a `ref str` local is a view; the owned str is a copy of it
                        return Err(terr(x.line, x.col, "array_alias",
                            format!("{} is a ref str view and cannot be moved", x.name),
                            format!("copy it into an owned local: `let t: str = copy({});` then pass `move t`", x.name)));
                    }
                    return Err(terr(
                        x.line,
                        x.col,
                        "array_alias",
                        "only an owned array binding can be moved",
                        "use copy() to make an independent array",
                    ));
                }
                Ok(entry.ty)
            }
            Expr::Index(x) => {
                let at = self.expr(&mut x.array, scope, c)?;
                if let Some((el, _)) = at.fixed_shape() {
                    // P7-1: a[i] on [T; N] is a T; the proof asks 0 <= i < N
                    let el = el.clone();
                    self.expect_index(&mut x.index, scope, c)?;
                    return Ok(el);
                }
                let at = self.check_array_type(&x.array, true, at)?;
                if matches!(&*x.array, Expr::Move(_)) && at.is_array() {
                    return Err(terr(
                        x.array.line(),
                        x.array.col(),
                        "array_alias",
                        "an array element cannot be moved",
                        "read the element without move",
                    ));
                }
                if matches!(at.name.as_str(), "hashmap" | "hashset") && at.owner.is_none() {
                    return Err(terr(
                        x.array.line(),
                        x.array.col(),
                        "type_mismatch",
                        format!("expected {}, found {}", tn(&GType::array()), tn(&at)),
                        "",
                    ));
                }
                let it = self.expect_index(&mut x.index, scope, c)?;
                if at == strt() || at.is_owned_text() {
                    // A code index inside a contract template keeps the code width, even
                    // under shifts, masks and casts. A written contract index is i64.
                    let code = !c || matches!(x.ty.as_deref(), Some("@code" | "u8"));
                    return Ok(if code && it != i64t() {
                        GType::from_key("u8")
                    } else {
                        i64t()
                    });
                }
                if at.is_collection() {
                    // G6: contract-only observation of a Vec / String
                    if !c {
                        return Err(terr(
                            x.line,
                            x.col,
                            "contract_only",
                            format!("indexing a {} is only allowed in contracts", tn(&at)),
                            if at.is_vector() {
                                "use vec_get in code"
                            } else {
                                "use string_byte in code"
                            },
                        ));
                    }
                    if at.name == "vec" && at.args.first().is_some_and(|a| a.has_string_value()) {
                        return Err(terr(
                            x.line,
                            x.col,
                            "foreign_owned_type",
                            "optional text elements cannot be indexed in contracts",
                            "",
                        ));
                    }
                    // LMAPCF-G2: a contract reads a Vec<String> element as text (`str`), e.g. a set / map key walk
                    // Only trusted `result[i]` stays unread (R-6d-1: a trusted Vec<String> result states its length only)
                    if at.name == "vec" && at.args.first().is_some_and(|a| a.to_key() == "string") {
                        if matches!(&*x.array, Expr::Var(v) if v.name == "result")
                            && self.funcs.get(&self.cur_name).is_some_and(|f| f.foreign)
                        {
                            return Err(terr(
                                x.line,
                                x.col,
                                "foreign_owned_type",
                                "Vec<String> elements of a result cannot be read",
                                "",
                            ));
                        }
                        return Ok(strt());
                    }
                    return Ok(if at.is_vector() {
                        at.args.first().cloned().unwrap_or_else(i64t)
                    } else {
                        i64t()
                    });
                }
                // G2 A5: a bool array reads bool; G3: [T] reads T
                Ok(elem_type(&at))
            }
            Expr::Ctor(x) => self.ctor(x, scope, c, false),
            Expr::Quant(x) => {
                let agg = matches!(x.kind.as_str(), "sum" | "count" | "max" | "min");
                if !c {
                    if agg {
                        return Err(terr(
                            x.line,
                            x.col,
                            "contract_only",
                            format!("{} is only allowed in contracts", x.kind),
                            "compute it with a while loop and state it in ensures, e.g. ensures result == sum(k in 0..len(a): a[k])",
                        ));
                    }
                    return Err(terr(
                        x.line,
                        x.col,
                        "contract_only",
                        format!("{} is only allowed in contracts", x.kind),
                        "",
                    ));
                }
                self.expect(&mut x.lo, &i64t(), scope, c, Some("range bound"))?;
                self.expect(&mut x.hi, &i64t(), scope, c, Some("range bound"))?;
                if scope.contains_key(&x.var) {
                    return Err(terr(
                        x.line,
                        x.col,
                        "shadow",
                        format!("{} is already defined", x.var),
                        "use a new name",
                    ));
                }
                let mut sc = scope.clone();
                sc.insert(
                    x.var.clone(),
                    Entry {
                        ty: i64t(),
                        mutable: false,
                        kind: "bound",
                    },
                );
                let boolean_body = matches!(x.kind.as_str(), "forall" | "exists" | "count");
                let body_ty = if boolean_body { boolt() } else { i64t() };
                let what = if boolean_body {
                    "a quantifier body".to_string()
                } else {
                    format!("an aggregate ({})", x.kind)
                };
                // R-6-3: trigger shape, then each trigger type checks like the body (binder in scope);
                // triggers are checked before the body, as in pruvc/check.py
                for (ti, tg) in x.triggers.iter_mut().enumerate() {
                    let why = if agg {
                        Some(format!("{} takes no trigger", x.kind))
                    } else if !matches!(tg, Expr::Index(_)) {
                        Some("a trigger must be an array read a[e]".to_string())
                    } else if !mentions(tg, &x.var) {
                        Some(format!("a trigger must mention {}", x.var))
                    } else {
                        None
                    };
                    if let Some(why) = why {
                        return Err(terr(
                            x.line,
                            x.col,
                            "bad_trigger",
                            format!("trigger {} of quantifier over {}: {}", ti + 1, x.var, why),
                            format!(
                                "write trigger a[...] with an array read that uses {}",
                                x.var
                            ),
                        ));
                    }
                    self.expr(tg, &sc, c)?;
                    // a contract call inside the trigger is expanded in place; it must still use the binder
                    if !mentions(tg, &x.var) {
                        return Err(terr(
                            x.line,
                            x.col,
                            "bad_trigger",
                            format!("trigger {} of quantifier over {}: after expanding calls it does not mention {}", ti + 1, x.var, x.var),
                            format!("write trigger a[...] with an array read that uses {}", x.var),
                        ));
                    }
                }
                self.expect(&mut x.body, &body_ty, &sc, c, Some(what.as_str()))?;
                Ok(if agg { i64t() } else { boolt() })
            }
            Expr::StructLit(x) => self.struct_lit(x, scope, c),
            Expr::EnumCtor(x) => {
                let name = x.enum_name.clone();
                let targs = x.targs.clone();
                let mut ety = self.enum_type(x.line, x.col, &name)?;
                let tps = self
                    .decls
                    .get(&name)
                    .map(|d| d.tparams())
                    .unwrap_or_default();
                let m = self.instantiate(
                    x.line,
                    x.col,
                    &format!("enum {}", name),
                    &decl_owner(&name),
                    tps,
                    &targs,
                )?;
                if let Some(m) = &m {
                    let targs = targs.clone().unwrap_or_default();
                    x.inst = Some(inst_of(decl_owner(&name), &targs, m));
                    ety = mk_nominal(&name, targs);
                }
                self.variant_decl(x.line, x.col, &ety, &x.variant)?;
                let fields = self.fields_of(&ety, Some(x.variant.as_str()))?;
                if x.args.len() != fields.len() {
                    return Err(terr(
                        x.line,
                        x.col,
                        "arity",
                        format!(
                            "{}::{} takes {} argument(s), got {}",
                            name,
                            x.variant,
                            fields.len(),
                            x.args.len()
                        ),
                        "",
                    ));
                }
                for (arg, fd) in x.args.iter_mut().zip(fields.iter()) {
                    fixed_contract_field(arg, &fd.1, c)?;
                    self.expect(arg, &fd.1, scope, c, None)?;
                    self.own_field(arg, &fd.1, scope, c)?; // G9 A0
                }
                self.ctor_allocs(&name, Some(x.variant.as_str()), c); // G9 A0
                Ok(ety)
            }
            Expr::FieldAccess(x) => {
                let bt = if !path.is_empty() {
                    self.expr_with_path(&mut x.base, scope, c, path)?
                } else {
                    let (root, mut fields) = field_place(&x.base);
                    if matches!(root, Expr::Var(_)) {
                        fields.push(x.field.clone());
                        self.expr_with_path(&mut x.base, scope, c, &fields)?
                    } else {
                        self.read_expr(&mut x.base, scope, c, &["vec_get"])?
                    }
                };
                if bt.owner.is_some() {
                    return Err(terr(
                        x.line,
                        x.col,
                        "generic_operation",
                        format!(
                            "cannot read field {}: {} is an abstract type parameter",
                            x.field,
                            tn(&bt)
                        ),
                        "a type parameter has no fields",
                    ));
                }
                if !self.is_struct(&bt) {
                    return Err(terr(
                        x.line,
                        x.col,
                        "not_struct",
                        format!("cannot read field {}: {} is not a struct", x.field, tn(&bt)),
                        if self.is_enum(&bt) {
                            "enum payloads are read with match"
                        } else {
                            ""
                        },
                    ));
                }
                self.field_type(x.line, x.col, &bt, &x.field)
            }
            Expr::IsVariant(x) => {
                if !c {
                    return Err(terr(
                        x.line,
                        x.col,
                        "contract_only",
                        "is_variant is only allowed in contracts",
                        "use match in code",
                    ));
                }
                x.enum_ty = Some(self.variant_target(
                    x.line,
                    x.col,
                    &mut x.value,
                    &x.enum_name,
                    &x.variant,
                    scope,
                    c,
                )?);
                Ok(boolt())
            }
            Expr::VariantField(x) => {
                if !c {
                    return Err(terr(
                        x.line,
                        x.col,
                        "contract_only",
                        "variant_field is only allowed in contracts",
                        "use match in code",
                    ));
                }
                let ety = self.variant_target(
                    x.line,
                    x.col,
                    &mut x.value,
                    &x.enum_name,
                    &x.variant,
                    scope,
                    c,
                )?;
                x.enum_ty = Some(ety.clone());
                for (fname, ft) in self.fields_of(&ety, Some(x.variant.as_str()))? {
                    if fname == x.field {
                        return Ok(ft);
                    }
                }
                Err(terr(
                    x.line,
                    x.col,
                    "unknown_field",
                    format!(
                        "variant {}::{} has no field {}",
                        x.enum_name, x.variant, x.field
                    ),
                    "",
                ))
            }
            Expr::InoutArg(x) => {
                // G5 A0: valid only as a direct argument of a call (see inout_args)
                Err(terr(
                    x.line,
                    x.col,
                    "inout_argument",
                    "the `inout` marker is only valid on an argument of a function whose parameter is inout",
                    "remove `inout`",
                ))
            }
            Expr::Call(x) if crate::ast::ValueIf::matches(x) => self.value_if(e, None, scope, c),
            Expr::Call(x) if crate::ast::ValueMatch::matches(x) => {
                self.value_match(e, None, scope, c)
            }
            Expr::Call(x) if crate::ast::ValueMatch::is_yield(x) => Err(terr(
                x.line,
                x.col,
                "syntax",
                "an arm value outside a value `match`",
                "",
            )),
            Expr::Call(x) => {
                let t = self.call(x, scope, c, false)?;
                if let Some(xe) = self.x_pending.take() {
                    *e = xe; // P06: a contract call to a user function becomes its expansion, in place
                }
                Ok(t)
            }
        }
    }

    fn with_x_guard<T>(
        &mut self,
        cond: &Expr,
        truth: bool,
        contract: bool,
        check: impl FnOnce(&mut Self) -> Res<T>,
    ) -> Res<T> {
        let saved = self.x_guards.len();
        if contract {
            x_tag_guards(cond, truth, &mut self.x_guards);
        }
        let result = check(self);
        self.x_guards.truncate(saved);
        result
    }

    /// P9a-3: a value `if`. The condition is bool; with `want` every arm is checked against it, otherwise the first
    /// arm that is not a bare literal fixes the type. A result type that owns storage takes only fresh arms (a call,
    /// a literal, a `move` or a constructor), so the value is new on either path, like a call result.
    fn value_if(
        &mut self,
        e: &mut Expr,
        want: Option<&GType>,
        scope: &Scope,
        c: bool,
    ) -> Res<GType> {
        let Expr::Call(call) = e else {
            unreachable!("value if")
        };
        let (line, col) = (call.line, call.col);
        self.static_lit = false;
        let st = std::mem::take(&mut self.static_arms);
        let [cond, then, els] = call.args.as_mut_slice() else {
            unreachable!("value if arity")
        };
        self.expect(cond, &boolt(), scope, c, None)?;
        let infer_else = bare_lit(then) && !bare_lit(els);
        let t = match want {
            Some(w) => w.clone(),
            None if infer_else => self.with_x_guard(cond, false, c, |ck| ck.expr(els, scope, c))?,
            None => self.with_x_guard(cond, true, c, |ck| ck.expr(then, scope, c))?,
        };
        for (arm, truth) in [(&mut *then, true), (&mut *els, false)] {
            // Inference already checked this contract arm and may have replaced a
            // narrow call with its guarded expansion. Do not retype generated code.
            if c && want.is_none() && truth != infer_else && is_narrow(&t) {
                continue;
            }
            // LG7-12 (R-6g8-3): a result arm of a static text local's value is static text too
            self.static_lit = st && matches!(arm, Expr::StrLit(_));
            self.static_arms = st && crate::codegen::static_select(arm);
            self.want_alloc(arm, &t); // `alloc` takes the arm type, as in a `let`
            let r = self.with_x_guard(cond, truth, c, |ck| ck.expect(arm, &t, scope, c, None));
            self.static_lit = false;
            self.static_arms = false;
            r?;
        }
        // R-6w-3 (GAPFIX-14b S2): in a contract a value `if` is a z3 `ite` of an integer, bool or f64 value (the
        // types both run-time `requires` back ends join)
        if c && !(t.int_width().is_some() || t == boolt() || t.name == "f64") {
            return Err(terr(
                line,
                col,
                "value_branch_context",
                format!(
                    "a value `if` of type {} is not allowed in a contract",
                    tn(&t)
                ),
                "write the cases with `==>`, or `&&` and `||`",
            ));
        }
        // A fresh optional scalar vector uses the existing owned arm join.
        let owned = if matches!(
            t.to_key().as_str(),
            "option<vec<bool>>" | "option<vec<i64>>"
        ) {
            true
        } else {
            self.value_branch_kind(&t).ok_or_else(|| {
                terr(
                    line,
                    col,
                    "value_branch_type",
                    format!("a value `if` of type {} is not supported yet", tn(&t)),
                    "use an `if` statement that assigns a `let mut` local",
                )
            })?
        };
        if owned {
            for arm in [&*then, &*els] {
                if !self.fresh_arm(arm) {
                    return Err(terr(
                        arm.line(),
                        arm.col(),
                        "value_branch_owned",
                        format!(
                            "an arm of a value `if` of type {} must be a new value",
                            tn(&t)
                        ),
                        "write `move x` or `copy(x)`, or call a function",
                    ));
                }
            }
        }
        call.ty = Some(t.to_key());
        Ok(t)
    }

    /// P9a-5: a value `match`. The scrutinee is a copied enum, `Option` or `Result` (no owned payload); the arms are
    /// checked through the statement `match` (exhaustiveness, duplicates, binders scoped to the arm), each arm body
    /// being the marker `@arm_value(e)`. With `want` every arm is checked against it, otherwise the first arm that is
    /// not a bare literal fixes the type and the bare literal arms are checked against it afterwards.
    fn value_match(
        &mut self,
        e: &mut Expr,
        want: Option<&GType>,
        scope: &Scope,
        c: bool,
    ) -> Res<GType> {
        let stat = std::mem::take(&mut self.static_arms); // LG7-12: only the result arms keep it
        let Expr::Call(call) = e else {
            unreachable!("value match")
        };
        let (line, col) = (call.line, call.col);
        if c {
            return Err(terr(
                line,
                col,
                "value_branch_context",
                "a value `match` is not allowed in a contract",
                "write the cases with `is` tests and `==>`",
            ));
        }
        // Type inference may revisit a checked arm. Its internal binding already holds
        // the type of the checked body and is never a source-level variant pattern.
        if ValueMatch::product_binding(call).is_some() {
            if let Some(ty) = &call.ty {
                return Ok(GType::from_key(ty));
            }
        }
        if matches!(call.args.first(), Some(Expr::Call(x)) if x.name == "vec_pop_front" && !self.funcs.contains_key(&x.name))
        {
            return Err(terr(
                line,
                col,
                "foreign_contract",
                "vec_pop_front is only allowed as a direct match scrutinee",
                "",
            ));
        }
        let varms = crate::ast::ValueMatch::arms(call);
        if varms.is_empty() {
            // P9a-6: a value match needs an arm to produce its value
            return Err(terr(
                line,
                col,
                "match_arms",
                "a value `match` has no arms",
                "write one arm for every case",
            ));
        }
        // P9a-7: a guarded arm value is `@arm_guard(g, e)`
        let vguards: Vec<Option<Expr>> = call.args[1..]
            .iter()
            .map(|v| value_guard_of(v).0.cloned())
            .collect();
        let vals: Vec<Expr> = call.args[1..]
            .iter()
            .map(|v| value_guard_of(v).1.clone())
            .collect();
        let guarded: Vec<bool> = vguards.iter().map(Option::is_some).collect();
        guards_without_inout(&vguards)?;
        let any_guard = guarded.iter().any(|g| *g);
        if any_guard {
            if let Some(k) = varms.iter().position(|a| {
                slice_arm_shape(&a.ctor).is_some() || matches!(a.ctor.as_str(), "()" | "@product")
            }) {
                return Err(terr(vals[k].line(), vals[k].col(), "match_guard",
                    "a match guard follows a variant, literal or `_` pattern; a slice or tuple pattern has none",
                    "test the condition with a value `if` in the arm"));
            }
        }
        if varms.iter().any(|a| a.ctor == "@product") {
            let mut m = ValueMatch::as_match(call);
            for (arm, source) in m.arms.iter_mut().zip(&varms) {
                arm.pats = source.pats.clone();
            }
            let (prefix, node) = self.product_tree(&m, scope, false)?;
            let count = vals.len();
            let mut scoped = scope.clone();
            let mut inputs = Vec::new();
            for st in prefix {
                let Stmt::Let(mut l) = st else {
                    unreachable!("product input")
                };
                let ty = GType::from_key(&l.ty);
                if self.value_branch_kind(&ty) != Some(false) {
                    return Err(terr(
                        line,
                        col,
                        "tuple_pattern_owned",
                        "a value tuple pattern reads copied components",
                        "",
                    ));
                }
                self.expect(&mut l.value, &ty, &scoped, false, None)?;
                scoped.insert(
                    l.name.clone(),
                    Entry {
                        ty,
                        mutable: false,
                        kind: "local",
                    },
                );
                inputs.push(l);
            }
            let mut body = pat_value(
                &node,
                &m.scrutinee,
                &vals,
                &vec![Vec::new(); count],
                &vguards,
                line,
                col,
            )?;
            let ty = self.value_relowered(&mut body, want, &scoped, c, stat)?;
            for input in inputs.into_iter().rev() {
                body = ValueMatch::expr(
                    line,
                    col,
                    input.value,
                    vec![(
                        ValueArm {
                            enum_name: None,
                            ctor: "@bind".into(),
                            binders: vec![input.name],
                            pats: Vec::new(),
                        },
                        body,
                    )],
                );
                set_ty(&mut body, &ty);
            }
            *e = body;
            return Ok(ty);
        }
        if varms.iter().any(|a| {
            slice_arm_shape(&a.ctor).is_some() || matches!(a.ctor.as_str(), "()" | "@product")
        }) {
            // P9a-6c: slice arms and a top-level tuple arm read the scrutinee place in the arm value
            return self.value_place_match(e, want, scope, c, stat);
        }
        let tuples: Vec<Vec<(String, TuplePat)>> = varms
            .iter()
            .map(|a| {
                a.binders
                    .iter()
                    .zip(a.pats.iter())
                    .filter_map(|(b, p)| p.clone().map(|p| (b.clone(), p)))
                    .collect()
            })
            .collect();
        if any_guard
            || Self::has_ext_pattern(
                varms
                    .iter()
                    .map(|a| (a.ctor.as_str(), a.binders.as_slice())),
            )
            || tuples.iter().any(|t| !t.is_empty())
        {
            // P9a-6: lowered to nested value matches and value ifs, which are then checked as usual (P9a-6c: a tuple
            // pattern becomes component reads of its payload binder in the arm value)
            let mut probe = call.args[0].clone();
            let t = self.match_scrutinee(&mut probe, scope)?;
            let arms: Vec<_> = varms
                .iter()
                .zip(vals.iter())
                .map(|(a, v)| {
                    (
                        v.line(),
                        v.col(),
                        a.enum_name.clone(),
                        a.ctor.clone(),
                        a.binders.clone(),
                    )
                })
                .collect();
            let uses: Vec<HashSet<String>> = vals
                .iter()
                .zip(&tuples)
                .zip(&vguards)
                .map(|((v, tp), g)| {
                    let mut u = HashSet::new();
                    pat_names_expr(v, &mut u);
                    if let Some(g) = g {
                        pat_names_expr(g, &mut u);
                    }
                    tp.iter().for_each(|(_, p)| pat_tuple_names(p, &mut u));
                    u
                })
                .collect();
            // binders are renamed into the arm values below, so check them against the scope here, as a plain match does
            for (((l, c, _, _, bs), tp), v) in arms.iter().zip(&tuples).zip(&vals) {
                let mut names = Vec::new();
                for b in bs {
                    match tp.iter().find(|(n, _)| n == b) {
                        Some((_, p)) => tuple_pat_names(p, &mut names),
                        None => {
                            let mut h = HashSet::new();
                            pat_slot_names(b, &mut h);
                            let mut h: Vec<String> = h.into_iter().collect();
                            h.sort();
                            names.extend(h);
                        }
                    }
                }
                Self::fresh_binders(&names, scope, v, *l, *c)?;
            }
            let node = self.lower_patterns(&arms, &uses, &guarded, true, &t, line, col)?;
            // P9a-8 (R-6u-10): the alternatives of one arm share one clone of the arm value (same source positions)
            let vargs = &call.args[1..];
            let groups: Vec<usize> = (0..vargs.len())
                .map(|j| (0..j).find(|&i| vargs[i] == vargs[j]).unwrap_or(j))
                .collect();
            tree_or_types(
                &node,
                &groups,
                &tuples,
                &arms.iter().map(|a| (a.0, a.1)).collect::<Vec<_>>(),
            )?;
            if matches!(node, PNode::Guard(..))
                && !is_plain_place(&call.args[0])
                && !matches!(call.args[0], Expr::StrLit(_))
            {
                // a value position has no `let`: a guard on a computed scrutinee would evaluate it twice
                return Err(terr(line, col, "match_type",
                    "a value `match` whose first arm is a guarded `_` tests a local, a parameter or a field path rooted at one",
                    "bind the value with a let first, or use a `match` statement"));
            }
            if let PNode::Leaf(..) = node {
                // a lone `_` arm over a scalar: there is no case to test, and the scrutinee must still be evaluated
                return Err(terr(
                    line,
                    col,
                    "match_type",
                    format!(
                        "a value `match` needs an Option, Result or enum, got {}",
                        tn(&t)
                    ),
                    "use the value directly",
                ));
            }
            if matches!(&node, PNode::Test(v, ..) if v.is_empty())
                && !is_plain_place(&call.args[0])
                && !matches!(call.args[0], Expr::StrLit(_))
            {
                if t != i64t() && t != boolt() {
                    // an `Option` of a narrow integer needs P11, so these still need a place
                    return Err(terr(line, col, "match_type",
                        format!("literal arms of a value `match` on {} test a local, a parameter or a field path rooted at one", tn(&t)),
                        "bind the value with a let first, or use a `match` statement"));
                }
                // P9a-6c: the chain tests the scrutinee once per arm and a value position has no `let`, so the scalar
                // is evaluated once into the binder of `match Some::<T>(e) { Some(k) => chain, None => last }`; the
                // `None` arm is unreachable and reuses the last arm value (literal arms have no binders)
                self.pat_tmp += 1;
                let k = format!("pruv_pat{}", self.pat_tmp);
                let chain = pat_value(
                    &node,
                    &pat_var(line, col, &k),
                    &vals,
                    &tuples,
                    &vguards,
                    line,
                    col,
                )?;
                let none = vals.last().expect("value match arm").clone();
                let some = Expr::Ctor(Ctor {
                    line,
                    col,
                    name: "Some".to_string(),
                    arg: Some(Box::new(call.args[0].clone())),
                    ty: None,
                    targs: Some(vec![t.clone()]),
                    inst: None,
                });
                let arm = |c: &str, bs: Vec<String>| crate::ast::ValueArm {
                    enum_name: None,
                    ctor: c.to_string(),
                    binders: bs,
                    pats: Vec::new(),
                };
                *e = crate::ast::ValueMatch::expr(
                    line,
                    col,
                    some,
                    vec![
                        (arm("Some", vec![k]), chain),
                        (arm("None", Vec::new()), none),
                    ],
                );
                return self.value_relowered(e, want, scope, c, stat);
            }
            *e = pat_value(&node, &call.args[0], &vals, &tuples, &vguards, line, col)?;
            return self.value_relowered(e, want, scope, c, stat);
        }
        self.static_lit = false;
        let mut m = crate::ast::ValueMatch::as_match(call);
        // P9a-6 remaining: an owned or borrowed scrutinee is matched with the statement form's ownership (the
        // ownership pass consumes a `Result<_, String>` as the statement form does; other payloads are borrowed)
        let st = self.match_scrutinee(&mut m.scrutinee, scope)?;
        self.value_arms.push((want.cloned(), Vec::new(), 0));
        self.static_arm_frames.push(stat);
        let mut sc = scope.clone();
        let r = self.match_arms(&mut m, &mut sc, st);
        let (t, mut deferred, _) = self.value_arms.pop().expect("value arm frame");
        self.static_arm_frames.pop();
        r?;
        let Expr::Call(call) = e else {
            unreachable!("value match")
        };
        if m.borrow {
            // R-6e-31h (SD-LANG-14): a value match on a borrowed place views the payload as the statement form does
            crate::ast::ValueMatch::set_view(call);
        }
        call.args[0] = m.scrutinee;
        for (k, a) in m.arms.into_iter().enumerate() {
            let Some(Stmt::ExprStmt(ExprStmt {
                expr: Expr::Call(mut y),
                ..
            })) = a.body.into_iter().last()
            else {
                unreachable!("value match arm body")
            };
            call.args[k + 1] = y.args.pop().expect("arm value");
        }
        let t = match t {
            Some(t) => t,
            None => {
                // every arm is a bare literal: the first fixes the type
                deferred.retain(|&k| k != 0);
                self.expr(&mut call.args[1], scope, c)?
            }
        };
        for k in deferred {
            self.static_lit = false;
            self.expect(&mut call.args[k + 1], &t, scope, c, None)?;
        }
        let owned = self.value_branch_kind(&t).ok_or_else(|| {
            terr(
                line,
                col,
                "value_branch_type",
                format!("a value `match` of type {} is not supported yet", tn(&t)),
                "use a `match` statement that assigns a `let mut` local",
            )
        })?;
        if owned && self.view_arms != Some(self.value_arms.len() + 1) {
            for arm in &call.args[1..] {
                if !self.fresh_arm(arm) {
                    return Err(terr(
                        arm.line(),
                        arm.col(),
                        "value_branch_owned",
                        format!(
                            "an arm of a value `match` of type {} must be a new value",
                            tn(&t)
                        ),
                        "write `move x` or `copy(x)`, or call a function",
                    ));
                }
            }
        }
        call.ty = Some(t.to_key());
        Ok(t)
    }

    /// P9a-6: the value a lowered value `match` became (a value `match`, a value `if` or an arm value), checked
    /// as written there.
    fn value_relowered(
        &mut self,
        e: &mut Expr,
        want: Option<&GType>,
        scope: &Scope,
        c: bool,
        st: bool,
    ) -> Res<GType> {
        self.static_arms = st && crate::codegen::static_select(e);
        match e {
            Expr::Call(x) if crate::ast::ValueMatch::matches(x) => {
                self.value_match(e, want, scope, c)
            }
            Expr::Call(x) if ValueIf::matches(x) => self.value_if(e, want, scope, c),
            _ => match want {
                Some(w) => {
                    let w = w.clone();
                    self.static_lit = st && matches!(e, Expr::StrLit(_));
                    self.want_alloc(e, &w);
                    let r = self.expect(e, &w, scope, c, None);
                    self.static_lit = false;
                    r?;
                    Ok(w)
                }
                None => self.expr(e, scope, c),
            },
        }
    }

    /// P9a-6c: the names one arm of a value `match` binds are new (type/shadow on an outer name or a name bound
    /// twice in the arm, as the lets of a statement arm would be).
    fn fresh_binders(
        names: &[String],
        scope: &Scope,
        value: &Expr,
        line: i64,
        col: i64,
    ) -> Res<()> {
        let mut seen = HashSet::new();
        // the binders are substituted into the arm value before it is checked, so a nested value `match` that binds
        // the same name would otherwise read the outer binder: it is a shadow, as in the statement form
        let inner = nested_binders(value);
        for b in names {
            if scope.contains_key(b) || !seen.insert(b.as_str()) || inner.contains(b) {
                return Err(terr(
                    line,
                    col,
                    "shadow",
                    format!("{} is already defined", b),
                    "use a new name",
                ));
            }
        }
        Ok(())
    }

    /// P9a-6c: a value `match` of slice arms (R-6u-4) or of one top-level tuple arm (R-6u-1) over a place. A slice
    /// match is the value `if` chain on `len(s)` of the statement form, each arm value reading its binders as
    /// `s[i]` and its rest as `subview(s, k, len(s))`; a tuple arm reads its binders as component paths `t.0.1`.
    fn value_place_match(
        &mut self,
        e: &mut Expr,
        want: Option<&GType>,
        scope: &Scope,
        c: bool,
        st: bool,
    ) -> Res<GType> {
        let Expr::Call(call) = e else {
            unreachable!("value match")
        };
        let (line, col) = (call.line, call.col);
        let varms = crate::ast::ValueMatch::arms(call);
        let vals: Vec<Expr> = call.args[1..].to_vec();
        let s = call.args[0].clone();
        let tuple = varms.iter().any(|a| a.ctor == "()");
        if tuple && varms.len() != 1 {
            return Err(terr(
                line,
                col,
                "match_arms",
                "a tuple has one shape, so its match has exactly one arm",
                "write one `(a, b) =>` arm",
            ));
        }
        if let Some(k) = varms
            .iter()
            .position(|a| slice_arm_shape(&a.ctor).is_none() && !tuple)
        {
            return Err(terr(
                vals[k].line(),
                vals[k].col(),
                "match_type",
                "a match mixes slice patterns with other patterns",
                "write every arm as a slice pattern",
            ));
        }
        if !is_plain_place(&s) {
            return Err(terr(line, col, "match_type",
                format!("a {} pattern in a value `match` matches a local, a parameter or a field path rooted at one",
                    if tuple { "tuple" } else { "slice" }),
                "bind the value with a let first, or use a `match` statement"));
        }
        let mut probe = s.clone();
        let t = self.match_scrutinee(&mut probe, scope)?;
        let int = |v: usize| {
            Expr::IntLit(IntLit {
                line,
                col,
                value: v.to_string(),
                ty: None,
                kind: LitKind::Int,
            })
        };
        let call_of = |name: &str, args: Vec<Expr>| {
            Expr::Call(Call {
                line,
                col,
                name: name.into(),
                args,
                ty: None,
                targs: None,
                inst: None,
                old: None,
                opaque_c: false,
                ens_c: false,
            })
        };
        if tuple {
            let a = &varms[0];
            let Some(Some(TuplePat::Tuple(_, _, ps))) = a.pats.first() else {
                return Err(terr(
                    line,
                    col,
                    "match_arms",
                    "a tuple arm is written (a, b) =>",
                    "",
                ));
            };
            let mut names = Vec::new();
            ps.iter().for_each(|p| tuple_pat_names(p, &mut names));
            Self::fresh_binders(&names, scope, &vals[0], vals[0].line(), vals[0].col())?;
            let mut reads = Vec::new();
            tuple_reads(&s, ps, &t, vals[0].line(), vals[0].col(), &mut reads)?;
            let mut v = vals[0].clone();
            reads.iter().for_each(|(n, r)| subst_var(&mut v, n, r));
            *e = v;
            return self.value_relowered(e, want, scope, c, st);
        }
        let fixed = t.fixed_parts().map(|(el, n)| (el.clone(), n));
        // the coverage rules are those of the statement form: check them on the equivalent statement match
        let m = Match {
            line,
            col,
            scrutinee: s.clone(),
            form: MatchForm::Match,
            els: Vec::new(),
            borrow: false,
            mutable_option: false,
            arms: varms
                .iter()
                .zip(&vals)
                .map(|(a, v)| MatchArm {
                    line: v.line(),
                    col: v.col(),
                    enum_name: None,
                    ctor: a.ctor.clone(),
                    binders: a.binders.clone(),
                    body: Vec::new(),
                    pats: Vec::new(),
                    pat_lets: 0,
                })
                .collect(),
        };
        match &fixed {
            Some((el, n)) => {
                self.fixed_slice_match(&m, el.clone(), *n)?;
            }
            None => {
                self.slice_match(&m, scope)?;
            }
        }
        let len = || call_of("len", vec![s.clone()]);
        let arm_value = |a: &crate::ast::ValueArm, v: &Expr| -> Res<Expr> {
            let mut names: Vec<String> = a.binders.iter().filter(|b| *b != "_").cloned().collect();
            if let Some(Some(r)) =
                slice_arm_shape(&a.ctor).filter(|r| r.is_some_and(|n| !n.is_empty()))
            {
                names.push(r.to_string());
            }
            Self::fresh_binders(&names, scope, v, v.line(), v.col())?;
            let mut out = v.clone();
            for (i, b) in a.binders.iter().enumerate() {
                if b != "_" {
                    let read = Expr::Index(Index {
                        line: v.line(),
                        col: v.col(),
                        array: Box::new(s.clone()),
                        index: Box::new(int(i)),
                        ty: None,
                    });
                    subst_var(&mut out, b, &read);
                }
            }
            if let Some(Some(r)) =
                slice_arm_shape(&a.ctor).filter(|r| r.is_some_and(|n| !n.is_empty()))
            {
                if let Some((l, c)) = rest_index_effect(&out, r) {
                    return Err(terr(l, c, "match_type",
                        format!("an index of the rest binder {} in a value `match` is read twice (bounds test and read), so it calls no function", r),
                        "bind the index with a let first, or use a `match` statement"));
                }
                // the rest view: `len(rest)` and `rest[i]` read the place (as the statement form's `ref` local
                // does), any other use is the view itself, a call argument (R-6g-11)
                subst_rest(&mut out, r, &s, a.binders.len());
                subst_var(
                    &mut out,
                    r,
                    &call_of("subview", vec![s.clone(), int(a.binders.len()), len()]),
                );
            }
            Ok(out)
        };
        if fixed.is_some() || varms.len() == 1 {
            *e = arm_value(&varms[0], &vals[0])?;
            return self.value_relowered(e, want, scope, c, st);
        }
        let last = varms.len() - 1;
        let mut out = arm_value(&varms[last], &vals[last])?;
        for (a, v) in varms[..last].iter().zip(&vals[..last]).rev() {
            let op = if slice_arm_shape(&a.ctor).is_some_and(|r| r.is_some()) {
                ">="
            } else {
                "=="
            };
            let cond = Expr::Binary(Binary {
                line: v.line(),
                col: v.col(),
                op: op.into(),
                left: Box::new(len()),
                right: Box::new(int(a.binders.len())),
                ty: None,
            });
            out = ValueIf::expr(line, col, cond, arm_value(a, v)?, out);
        }
        *e = out;
        self.value_relowered(e, want, scope, c, st)
    }

    /// P9a-5: one arm value of the innermost value `match`, in the arm's scope.
    fn value_match_arm(&mut self, e: &mut Expr, scope: &Scope) -> Res<()> {
        let frame = self.value_arms.last_mut().expect("value arm frame");
        let k = frame.2;
        frame.2 += 1;
        let want = frame.0.clone();
        self.static_lit = false;
        let st = self.static_arm_frames.last() == Some(&true);
        match want {
            // LG7-4 (R-6g9-24): a nested value match in a view arm must be a view match too
            Some(t)
                if self.view_arms == Some(self.value_arms.len())
                    && matches!(e, Expr::Call(c) if crate::ast::ValueMatch::matches(c)) =>
            {
                self.view_match(e, &t, scope)?
            }
            Some(t) if self.view_arms == Some(self.value_arms.len()) => {
                self.string_place_view_value(e, &t, scope, false)?
            }
            Some(t) => {
                // LG7-12 (R-6g8-3): a result arm of a static text local's value match is static text too
                self.static_lit = st && matches!(e, Expr::StrLit(_));
                self.static_arms = st && crate::codegen::static_select(e);
                self.want_alloc(e, &t);
                let r = self.expect(e, &t, scope, false, None);
                self.static_lit = false;
                self.static_arms = false;
                r?;
            }
            None if bare_lit(e) => {
                self.value_arms
                    .last_mut()
                    .expect("value arm frame")
                    .1
                    .push(k);
            }
            None => {
                let t = self.expr(e, scope, false)?;
                self.value_arms.last_mut().expect("value arm frame").0 = Some(t);
            }
        }
        Ok(())
    }

    /// P9a-3/P9a-5: an arm of an owned value branch must be a new value: a call (not one whose result borrows an
    /// argument through `from` or a `ref` result), a literal, a constructor or a bare `move x`.
    fn fresh_arm(&self, arm: &Expr) -> bool {
        match arm {
            Expr::Call(x) => {
                x.name != "str_bytes"
                    && !PlaceIf::matches(x)
                    && !self.funcs.get(&x.name).is_some_and(|f| f.holds_args)
            }
            Expr::Move(m) => m.fields.is_empty(),
            Expr::StrLit(_) | Expr::StructLit(_) | Expr::EnumCtor(_) | Expr::Ctor(_) => true,
            _ => false,
        }
    }

    /// P9a-3: Some(true) when a value of `t` owns storage, Some(false) when it is copied, None when a value branch of
    /// this type is not supported (views, borrowing structs, fixed arrays, handles). A type parameter is copied (P9a-8:
    /// type arguments are value types). A tuple is owned when a component is.
    fn value_branch_kind(&self, t: &GType) -> Option<bool> {
        if self.handle(t) {
            return None;
        }
        if t.owner.is_some() {
            // P9a-8: a type parameter: every type argument is a value (check_arg), so the result is copied
            return Some(false);
        }
        if crate::llvmgen::is_owned_result(&t.to_key())
            || t.is_fixed()
            || t.view_base().is_some()
            || t.view_payload().is_some()
        {
            return None;
        }
        // SD-LANG-5 (R-6r-5): `()` is a value, so `Result<(), E>` of a value `E` is a value too
        if t.int_width().is_some() || *t == boolt() || is_f64(t) || *t == unitt() {
            return Some(false);
        }
        if t.is_array() || *t == strt() || t.is_collection() || self.is_extended(t) {
            return Some(true);
        }
        if matches!(t.name.as_str(), "option" | "result") {
            return t
                .args
                .iter()
                .all(|a| self.value_branch_kind(a) == Some(false))
                .then_some(false);
        }
        match self.decls.get(&t.name) {
            Some(d)
                if !crate::borrowed::borrowing_decl(d)
                    && t.args
                        .iter()
                        .all(|a| self.value_branch_kind(a) == Some(false)) =>
            {
                Some(false)
            }
            _ => None,
        }
    }

    // ---- user type helpers ----
    /// [(field name, field type)] of the struct / enum variant `ty` names, with the type arguments of `ty` substituted
    /// into the declared field types (G3_SPEC 3.4).
    fn fields_of(&self, ty: &GType, variant: Option<&str>) -> Res<Vec<(String, GType)>> {
        let m = self.bind_decl_args(ty)?;
        let fs = self.tt.fields(&ty.name, variant).unwrap_or(&[]);
        Ok(fs
            .iter()
            .map(|fd| (fd.name.clone(), substitute(&GType::from_key(&fd.ty), &m)))
            .collect())
    }

    /// The substitution of a nominal application's type arguments for its declaration's parameters.
    fn bind_decl_args(&self, ty: &GType) -> Res<Mapping> {
        let n = self
            .decls
            .get(&ty.name)
            .map(|d| d.tparams().len())
            .unwrap_or(0);
        match bind_args(&decl_owner(&ty.name), n, &ty.args) {
            Ok(m) => Ok(m),
            Err(e) => Err(terr(0, 0, "internal", e.to_string(), "")),
        }
    }

    /// The type of a struct field: find the field first, then substitute only its type (substituting every field made
    /// `x.f` O(fields)); a struct type without type arguments yields the declared type as is.
    /// SD-LANG-30 (R-6e-31l): the type of a name or field path, when every step is known
    fn place_type(&self, e: &Expr, scope: &Scope) -> Option<GType> {
        match e {
            Expr::Var(v) => scope.get(&v.name).map(|x| x.ty.clone()),
            Expr::FieldAccess(f) => {
                let base = self.place_type(&f.base, scope)?;
                self.field_type(f.line, f.col, &base, &f.field).ok()
            }
            _ => None,
        }
    }

    /// SD-LANG-30 (R-6e-31l): a name or field path of type `Option<String>` rooted at a local or a parameter
    fn option_string_place(&self, e: &Expr, scope: &Scope) -> bool {
        self.place_type(e, scope)
            .is_some_and(|t| t.to_key() == "option<string>")
    }

    fn field_type(&self, line: i64, col: i64, sty: &GType, name: &str) -> Res<GType> {
        let fields = match self.decls.get(&sty.name) {
            Some(TypeDecl::Struct(s)) if sty.owner.is_none() => s.fields.as_slice(),
            _ => &[],
        };
        for fd in fields {
            if fd.name == name {
                let ft = GType::from_key(&fd.ty);
                if sty.args.is_empty() {
                    return Ok(ft);
                }
                return Ok(substitute(&ft, &self.bind_decl_args(sty)?));
            }
        }
        Err(terr(
            line,
            col,
            "unknown_field",
            format!("struct {} has no field {}", sty.name, name),
            "",
        ))
    }

    /// The type of a named enum; unknown_type if missing, not_enum if it is not an enum.
    fn enum_type(&self, line: i64, col: i64, name: &str) -> Res<GType> {
        if !self.decls.contains_key(name) {
            return Err(terr(
                line,
                col,
                "unknown_type",
                format!("unknown type {}", name),
                "",
            ));
        }
        if !self.tt.is_enum(name) {
            return Err(terr(
                line,
                col,
                "not_enum",
                format!("{} is not an enum", name),
                "",
            ));
        }
        Ok(GType::new(name, Vec::new()))
    }

    fn variant_decl(&self, line: i64, col: i64, ety: &GType, variant: &str) -> Res<()> {
        match self.tt.variant(&ety.name, variant) {
            Some(_) => Ok(()),
            None => Err(terr(
                line,
                col,
                "unknown_variant",
                format!("enum {} has no variant {}", ety.name, variant),
                "",
            )),
        }
    }

    /// Shared by is_variant / variant_field: checks the value, enum and variant.
    #[allow(clippy::too_many_arguments)]
    fn variant_target(
        &mut self,
        line: i64,
        col: i64,
        value: &mut Expr,
        enum_name: &str,
        variant: &str,
        scope: &Scope,
        c: bool,
    ) -> Res<GType> {
        let vt = self.expr(value, scope, c)?;
        let ety = self.enum_type(line, col, enum_name)?;
        self.variant_decl(line, col, &ety, variant)?;
        // G3: no explicit type arguments here; they come from the checked scrutinee, which keeps its full type
        if vt.owner.is_some() || vt.name != ety.name {
            return Err(terr(
                value.line(),
                value.col(),
                "type_mismatch",
                format!("expected {}, found {}", tn(&ety), tn(&vt)),
                "",
            ));
        }
        Ok(vt)
    }

    fn struct_lit(&mut self, e: &mut StructLit, scope: &Scope, c: bool) -> Res<GType> {
        if self.struct_decl(&e.name).is_some_and(StructDecl::is_handle) {
            return Err(terr(
                e.line,
                e.col,
                "foreign_owned_type",
                "cannot construct a handle",
                "",
            ));
        }
        if e.name == crate::gtype::TUPLE_PENDING {
            return Err(terr(
                e.line,
                e.col,
                "tuple_needs_type",
                "the type of this tuple literal is not known here",
                "bind it first with a typed let: `let t: (A, B) = (a, b);`",
            ));
        }
        let name = e.name.clone();
        let targs = e.targs.clone();
        if !self.decls.contains_key(&name) {
            return Err(terr(
                e.line,
                e.col,
                "unknown_type",
                format!("unknown type {}", name),
                "",
            ));
        }
        if !self.tt.is_struct(&name) {
            return Err(terr(
                e.line,
                e.col,
                "not_struct",
                format!("{} is not a struct", name),
                format!("enum values are written {}::Variant", name),
            ));
        }
        let mut sty = GType::new(&name, Vec::new());
        let tps = self
            .decls
            .get(&name)
            .map(|d| d.tparams())
            .unwrap_or_default();
        let m = self.instantiate(
            e.line,
            e.col,
            &format!("struct {}", name),
            &decl_owner(&name),
            tps,
            &targs,
        )?;
        if let Some(m) = &m {
            let targs = targs.clone().unwrap_or_default();
            e.inst = Some(inst_of(decl_owner(&name), &targs, m));
            sty = mk_nominal(&name, targs);
        }
        let fields: Vec<(String, GType)> = self.fields_of(&sty, None)?;
        let declared: Vec<&str> = fields.iter().map(|f| f.0.as_str()).collect();
        for fi in &e.fields {
            if !declared.contains(&fi.name.as_str()) {
                return Err(terr(
                    fi.line,
                    fi.col,
                    "unknown_field",
                    format!("struct {} has no field {}", name, fi.name),
                    "",
                ));
            }
        }
        let given: Vec<&str> = e.fields.iter().map(|f| f.name.as_str()).collect();
        if given != declared {
            let uniq: BTreeSet<&str> = given.iter().cloned().collect();
            let why = if uniq.len() != given.len() {
                let dup = given
                    .iter()
                    .find(|n| given.iter().filter(|m| m == n).count() > 1)
                    .cloned()
                    .unwrap_or("");
                format!("field {} is given twice", dup)
            } else if uniq != declared.iter().cloned().collect::<BTreeSet<&str>>() {
                let miss: Vec<&str> = declared
                    .iter()
                    .filter(|n| !given.contains(*n))
                    .cloned()
                    .collect();
                format!("missing field(s): {}", miss.join(", "))
            } else {
                format!(
                    "fields must be written in declaration order: {}",
                    declared.join(", ")
                )
            };
            return Err(terr(
                e.line,
                e.col,
                "struct_fields",
                format!("{} literal: {}", name, why),
                "write every field exactly once, in declaration order",
            ));
        }
        let borrowed_fields = match self.decls.get(&name) {
            Some(TypeDecl::Struct(s)) => s.fields.iter().map(|f| f.borrowed).collect::<Vec<_>>(),
            _ => unreachable!(),
        };
        for ((fi, fd), borrowed) in e.fields.iter_mut().zip(&fields).zip(borrowed_fields) {
            if borrowed {
                self.view_value(&mut fi.value, &fd.1, scope, c)?;
            } else {
                fixed_contract_field(&fi.value, &fd.1, c)?;
                self.expect(&mut fi.value, &fd.1, scope, c, None)?;
                self.own_field(&fi.value, &fd.1, scope, c)?;
            }
        }
        self.ctor_allocs(&name, None, c); // G9 A0
        Ok(sty)
    }

    /// Some / None / Ok / Err. Without type arguments they keep the legacy i64 meaning (G3_SPEC 0.0 item 8);
    /// `Some::<X>(x)`, `None::<X>`, `Ok::<X>(x)`, `Err::<X>(code)` build Option<X> / Result<X> (3.5).
    fn ctor(&mut self, e: &mut Ctor, scope: &Scope, c: bool, lend_record: bool) -> Res<GType> {
        let name = e.name.clone();
        let mut targs = match e.targs.clone() {
            None => {
                if name == "None" {
                    return Ok(GType::option());
                }
                if e.arg.is_none() {
                    // LB8 R-6g7-1: unqualified Ok keeps Result<i64>
                    return Err(Self::unit_payload(e, &i64t()));
                }
                if let Some(a) = e.arg.as_mut() {
                    self.expect(a, &i64t(), scope, c, None)?;
                    if !c {
                        self.own(a, scope)?;
                    }
                }
                return Ok(if name == "Some" {
                    GType::option()
                } else {
                    GType::result()
                });
            }
            Some(t) => t,
        };
        let result = matches!(name.as_str(), "Ok" | "Err");
        if targs.len() != 1 && !(result && targs.len() == 2) {
            let (arity, fix) = if result {
                (
                    "1 or 2 type arguments",
                    format!("write {name}::<T> or {name}::<T, E>"),
                )
            } else {
                ("exactly 1 type argument", format!("write {name}::<T>"))
            };
            return Err(terr(
                e.line,
                e.col,
                "type_arity",
                format!("{name}::<..> takes {arity}, got {}", targs.len()),
                fix,
            ));
        }
        self.reject_handle_args(e.line, e.col, &targs)?;
        let x = targs[0].clone();
        if targs.iter().any(GType::contains_fixed_str) {
            return Err(fixed_str_position(e.line, e.col));
        }
        if targs.iter().any(GType::f64_key) {
            return Err(f64_key(e.line, e.col));
        }
        if targs.iter().any(GType::is_const_arg) {
            return Err(terr(
                e.line,
                e.col,
                "type_argument",
                "expected a type argument, found a const length",
                "",
            ));
        }
        let view = x.view_base();
        if view.is_some() && targs.get(1).is_some_and(|err| *err != i64t()) {
            return Err(terr(
                e.line,
                e.col,
                "borrow_signature",
                "view payloads require an i64 error type",
                "",
            ));
        }
        if view.is_none() {
            self.check_type(e.line, e.col, &x)?;
        }
        // R-6e-29: Some::<String>, Ok::<String, E> and Ok::<Option<String>, E> carry an owned String
        let u16_value = !result
            && (u16_option(&mk_option(x.clone())) || wide_int_wrapper(&mk_option(x.clone()))); // SD-LANG-2 R-6p-5d, R-6p-23
        let ctor_ty = if result {
            mk_result_with_error(x.clone(), targs.get(1).cloned().unwrap_or_else(i64t))
        } else {
            mk_option(x.clone())
        };
        // GAPFIX-29: Ok::<Vec<T>, E> carries an owned vector (the error is part of the decision)
        let string_value = if result {
            mk_result_with_error(x.clone(), i64t())
        } else {
            mk_option(x.clone())
        }
        .has_owned_value()
            || ctor_ty.has_vec_ok_value();
        if ctor_ty.has_vec_ok_value() {
            // the completed `Result<Vec<T>, E>` is checked like a declared one (a String-payload element stays refused)
            self.check_type(e.line, e.col, &ctor_ty)?;
            self.ext_misuse(e.line, e.col, &ctor_ty, None)?;
        }
        if view.is_none()
            && !(result && x == unitt())
            && !string_value
            && !u16_value
            && !self.u64_result(&ctor_ty)
            && !(self.entry_owned_sum && self.cur_ret == ctor_ty)
        {
            // LB8 R-6g7-1: Ok::<(), E>(()), Err::<(), E>(e)
            self.check_arg(e.line, e.col, &x, None)?;
            if result
                || !self.struct_decl(&x.name).is_some_and(|s| s.host.is_some())
                    && !self.plain_collection_struct(&x)
                    && !self.plain_owned_enum(&x)
                    && crate::llvmgen::host_enum(&self.tt, &x.name).is_none()
            {
                // R-6e-31g: Some(p) of a plain collection struct is an owned payload
                self.ext_misuse(e.line, e.col, &x, Some("arg"))?; // G9 A0
            }
        }
        let err = targs.get(1).cloned().unwrap_or_else(i64t);
        if targs.len() == 2 {
            let ad = &self.arg_decls;
            let look = |n: &str| ad.get(n).map(|k| (*k, Vec::<GType>::new()));
            if let Err(ex) = check_arity(&err, &look) {
                return Err(terr(
                    e.line,
                    e.col,
                    "type_arity",
                    ex.to_string(),
                    "give the exact number of type arguments, e.g. Option<i64>, Pair<i64, bool>",
                ));
            }
            self.check_result_error(e.line, e.col, &err)?;
            if err == i64t() {
                targs.pop();
                e.targs = Some(targs.clone());
            }
        }
        let owner = format!("builtin:{}", name);
        let mut m = Mapping::new();
        m.insert((owner.clone(), 0), x.clone());
        if targs.len() == 2 {
            m.insert((owner.clone(), 1), err.clone());
        }
        e.inst = Some(inst_of(owner, &targs, &m));
        if name == "None" {
            return Ok(mk_option(x));
        }
        if name == "Ok" && (x == unitt()) != e.arg.is_none() {
            return Err(Self::unit_payload(e, &x));
        }
        if e.arg.is_none() {
            return Ok(mk_result_with_error(x, err));
        }
        let want = if name == "Err" {
            err.clone()
        } else {
            x.clone()
        };
        if let Some(a) = e.arg.as_mut() {
            if lend_record {
                self.expect_user_arg(a, &want, scope, false, true)?;
            } else if let Some(base) = view.filter(|_| name != "Err") {
                self.view_value(a, base, scope, c)?;
            } else {
                if name == "Some" && want == GType::array_u8() {
                    self.want_alloc(a, &want);
                }
                self.expect(a, &want, scope, c, None)?;
                if !c {
                    // R-6e-31: an owned array payload follows the G2 buffer source rule of a struct field
                    if want.is_array() {
                        self.array_source(a.line(), a.col(), a, scope, false, &want)?;
                    }
                    // SD-LANG-14: `Some(p)` of an owned record binding (a local or `take` parameter) moves it, as Rust
                    // `Some(p)` does (the ownership pass reports a later use); it is not a clone, so no `alloc`
                    let moved = matches!(name.as_str(), "Some" | "Ok")
                        && self.is_extended(&want)
                        && matches!(&**a, Expr::Var(v)
                        if scope.get(&v.name).is_some_and(|e| matches!(e.kind, "local" | "take"))
                            && !self.arm_binders.contains(&v.name));
                    if !moved {
                        self.own(a, scope)?;
                    }
                }
            }
        }
        Ok(if name == "Some" {
            mk_option(x)
        } else {
            mk_result_with_error(x, err)
        })
    }

    /// LB8 R-6g7-1: the unit value `()` is written only as `Ok::<(), E>(())`, and that Ok takes nothing else
    fn unit_payload(e: &Ctor, x: &GType) -> PruvError {
        match e.arg.as_ref() {
            None => terr(
                e.line,
                e.col,
                "type_mismatch",
                format!("expected {}, found ()", tn(x)),
                "`Ok(())` builds a Result<(), E>: write Ok::<(), E>(())",
            ),
            Some(a) => terr(
                a.line(),
                a.col(),
                "type_mismatch",
                "expected (), found a value",
                "the Ok payload of a Result<(), E> is written Ok::<(), E>(())",
            ),
        }
    }

    fn borrowed_insert_key(
        &mut self,
        arg: &mut Expr,
        want: &GType,
        scope: &Scope,
        c: bool,
    ) -> Res<()> {
        if *want == GType::array_u8() {
            if matches!(arg, Expr::Call(x) if x.name == "subview") {
                return self.expect_user_arg(arg, want, scope, c, true);
            }
            return self.expect(arg, want, scope, c, None).map(|_| ());
        }
        if matches!(arg, Expr::Call(x) if x.name == "subview") {
            return self
                .user_arg_slices_inner(arg, &strt(), scope, c, true, ViewUse::Key)
                .map(|_| ());
        }
        self.check_text_key(arg, scope, c, None).map_err(|_| {
            terr(
                arg.line(),
                arg.col(),
                "borrow_signature",
                "a borrowed table key must be a text view",
                "",
            )
        })
    }

    /// map_lookup / map_updated arguments: a key whose type differs from a map argument's key type is a
    /// foreign_contract error; any other mismatch is the ordinary type_mismatch.
    fn check_text_key(
        &mut self,
        arg: &mut Expr,
        scope: &Scope,
        c: bool,
        actual: Option<GType>,
    ) -> Res<()> {
        if let Expr::StrLit(lit) = arg {
            lit.ty = Some("str".into());
            return Ok(());
        }
        let actual = match actual {
            Some(ty) => ty,
            None => self.text_expr(arg, scope, c)?,
        };
        if actual == strt()
            || actual.is_owned_text()
                && matches!(
                    arg,
                    Expr::Var(_) | Expr::FieldAccess(_) | Expr::VariantField(_)
                )
        {
            return Ok(());
        }
        Err(terr(
            arg.line(),
            arg.col(),
            "type_mismatch",
            format!(
                "expected str or a borrowed String read, found {}",
                tn(&actual)
            ),
            "",
        ))
    }

    fn observer_args(
        &mut self,
        e: &mut Call,
        cf: &CatFn,
        m: &Mapping,
        scope: &Scope,
        c: bool,
    ) -> Res<()> {
        let mut got: Vec<GType> = Vec::new();
        for arg in e.args.iter_mut() {
            got.push(self.expr(arg, scope, c)?);
        }
        let kidx = cf.params.iter().position(|p| p.name == "k").unwrap_or(0);
        if e.name == "map_updated" {
            // P18a-3 (RUST_PARITY §16.9): map_updated compares the stored value with ==; the proof uses identity and
            // the --no-verify check Rust PartialEq, which differ on NaN and the zeros (as a contract == on V)
            if let Some(v) = got
                .iter()
                .find(|g| g.name == "hashmap" && g.owner.is_none())
                .and_then(|g| g.args.get(1))
                .cloned()
            {
                if self.holds_f64(&v) {
                    return Err(terr(
                        e.line,
                        e.col,
                        "eq_type",
                        format!(
                            "map_updated compares map values with ==, and {} {}",
                            tn(&v),
                            if is_f64(&v) { "is f64" } else { "holds an f64" }
                        ),
                        "state the update with map_get and compare the f64 values with ==",
                    ));
                }
                collect_tparams(&v, &mut self.eq_tparams);
            }
        }
        for g in &got {
            if g.name == "hashmap" && g.owner.is_none() {
                if let (Some(k0), Some(kt)) = (g.args.first(), got.get(kidx)) {
                    if k0 != kt && !(e.name == "map_lookup" && k0.is_owned_text()) {
                        return Err(terr(
                            e.args[kidx].line(),
                            e.args[kidx].col(),
                            "foreign_contract",
                            format!(
                                "key of type {} does not match the map key type {}",
                                tn(kt),
                                tn(k0)
                            ),
                            "pass a key of the map's key type",
                        ));
                    }
                }
            }
        }
        for ((arg, g), prm) in e.args.iter_mut().zip(got.iter()).zip(cf.params.iter()) {
            let want = substitute(&prm.ty, m);
            if e.name == "map_lookup" && prm.name == "k" && want.is_owned_text() {
                self.check_text_key(arg, scope, c, Some(g.clone()))?;
            } else if *g != want {
                return Err(terr(
                    arg.line(),
                    arg.col(),
                    "type_mismatch",
                    format!("expected {}, found {}", tn(&want), tn(g)),
                    "",
                ));
            }
        }
        Ok(())
    }

    fn check_sort_callback(
        &mut self,
        arg: &mut Expr,
        elem: &GType,
        keyed: bool,
        scope: &Scope,
    ) -> Res<()> {
        let (line, col) = (arg.line(), arg.col());
        let count = if keyed { 1 } else { 2 };
        let signature = || {
            terr(line, col, "closure_kind",
            format!("expected a non-generic function name or a closure literal with {count} read {} parameter(s) and an i64 result", tn(elem)), "")
        };
        if let Expr::Call(lit) = arg {
            // GAPFIX-32: a lifted comparator closure `pruv_cls<n>_<caller>(captures..)` (closures.rs sort_literal);
            // the captures are its first parameters (so the partial call maps onto them by position in every
            // analysis) and the sort passes the elements after them
            let f = self
                .funcs
                .get(&lit.name)
                .filter(|_| is_sort_literal(&lit.name))
                .ok_or_else(signature)?
                .clone();
            let caps = lit.args.len();
            if f.params.len() != count + caps
                || f.params[caps..].iter().any(|ty| ty != elem)
                || f.ret != i64t()
                || f.inout.iter().any(|mode| *mode)
                || self.takes[&lit.name].iter().any(|take| *take)
            {
                return Err(signature());
            }
            if self.invariant_owner(&elem.to_key()).is_some() {
                return Err(terr(line, col, "callback_contract",
                    "a comparator sort callback cannot take an element type with a struct invariant: the sort does not prove it per element", ""));
            }
            for (k, capture) in lit.args.iter_mut().enumerate() {
                let want = f.params[k].clone();
                // the lifted body assumes the invariants of its read parameters, which the sort call does not
                // prove (an invariant may be broken between field writes)
                if self.invariant_owner(&want.to_key()).is_some() {
                    return Err(terr(capture.line(), capture.col(), "callback_contract",
                        "a comparator sort closure cannot capture a value whose type has a struct invariant", ""));
                }
                self.expect(capture, &want, scope, false, None)?;
            }
            return Ok(());
        }
        let Expr::Var(callback) = arg else {
            return Err(signature());
        };
        if scope.get(&callback.name).is_some() {
            return Err(signature());
        }
        let name = match self.cur_name.rsplit_once("::") {
            Some((module, _)) => format!("{module}::{}", callback.name),
            None => callback.name.clone(),
        };
        let f = self.funcs.get(&name).ok_or_else(signature)?;
        if f.foreign
            || f.pred
            || f.lemma
            || !f.tparams.is_empty()
            || self.excluded_sort_callbacks.contains(&name)
            || f.params.len() != count
            || f.params.iter().any(|ty| ty != elem)
            || f.ret != i64t()
            || f.inout.iter().any(|mode| *mode)
            || self.takes[&name].iter().any(|take| *take)
        {
            return Err(signature());
        }
        if !f.effects.is_empty() {
            return Err(PruvError::new(
                "effect",
                line,
                col,
                "missing_effect",
                "a comparator sort callback must have an empty effect set",
                "",
            ));
        }
        if self.invariant_owner(&elem.to_key()).is_some() {
            return Err(terr(line, col, "callback_contract",
                "a comparator sort callback cannot take an element type with a struct invariant: the sort does not prove it per element", ""));
        }
        if self.sort_callbacks_with_contract.contains(&name) {
            return Err(terr(
                line,
                col,
                "callback_contract",
                "a comparator sort callback must accept every element without a precondition",
                "",
            ));
        }
        callback.name = name;
        Ok(())
    }

    // ---- G5 A0: inout call arguments and old(..) ----
    /// Arguments of a resolved call to a user function whose signature has an inout parameter (or that carries a marker):
    /// per argument marker/place validity and the instantiated type, then exclusive use of every marked binding across the
    /// whole argument list.
    fn inout_args(
        &mut self,
        e: &mut Call,
        f: &FuncInfo,
        m: &Mapping,
        scope: &Scope,
        c: bool,
    ) -> Res<()> {
        let n = e.name.clone();
        let user_call = self.funcs.contains_key(&n) || f.src_name == "pruv::mem";
        let collection_place = !user_call
            && matches!(
                n.as_str(),
                "map_get_mut"
                    | "vec_at_mut"
                    | "set_insert"
                    | "set_remove"
                    | "map_remove"
                    | "map_take"
                    | "vec_pop_front"
                    | "vec_clear"
                    | "vec_reverse"
                    | "vec_truncate"
                    | "vec_sort_by"
                    | "vec_sort_by_key"
                    | "vec_sort_unstable_by"
                    | "vec_sort_unstable_by_key"
                    | "vec_drain"
                    | "vec_remove"
                    | "vec_insert"
                    | "vec_pop_owned"
                    | "vec_reserve"
                    | "vec_extend_from_slice"
            );
        let mut marked = Vec::new();
        for i in 0..e.args.len().min(f.params.len()) {
            let want = substitute(&f.params[i], m);
            let pname = f.pnames[i].clone();
            if !f.inout[i] {
                if i == 1 && crate::foreign::is_vec_sort(&n) {
                    let vector = substitute(&f.params[0], m);
                    self.check_sort_callback(
                        &mut e.args[i],
                        &vector.args[0],
                        n.ends_with("_by_key"),
                        scope,
                    )?;
                    continue;
                }
                if let Expr::InoutArg(a) = &e.args[i] {
                    return Err(terr(
                        a.line,
                        a.col,
                        "inout_argument",
                        format!("parameter {} of {} is not inout: the `inout` marker is not allowed here", pname, n),
                        format!("remove `inout`, or declare the parameter `inout {}: ...`", pname),
                    ));
                }
                if crate::borrowed::key_call(e) && n == "set_insert" && i == 1 {
                    self.borrowed_insert_key(&mut e.args[i], &want, scope, c)?;
                } else if n == "set_insert"
                    && want.is_owned_text()
                    && matches!(&e.args[i], Expr::Move(_) | Expr::Call(_))
                {
                    self.expect(&mut e.args[i], &want, scope, c, None)?;
                } else if collection_place && n != "vec_insert" && want.is_owned_text() {
                    self.check_text_key(&mut e.args[i], scope, c, None)?;
                } else if !user_call
                    && n == "vec_extend_from_slice"
                    && i == 1
                    && want
                        .args
                        .first()
                        .is_some_and(|element| self.is_struct(element))
                {
                    // Record slices are read through the source Vec's borrowed storage.
                    let vector = substitute(&f.params[0], m);
                    self.expect(&mut e.args[i], &vector, scope, c, None)?;
                } else if user_call
                    && !c
                    && want == strt()
                    && self.funcs.contains_key(&n)
                    && (place_root(&e.args[i]).is_some()
                        || !f.foreign && vec_elem_field(&e.args[i]))
                {
                    // SD-LANG-5 (R-6d-3c): a String place lent to a `str` parameter next to inout arguments, like
                    // Rust `f(&mut c, &t.prompt)`; the inout_alias check below rejects a lent place that overlaps
                    // an inout place
                    let got = self.text_expr(&mut e.args[i], scope, c)?;
                    if !got.is_owned_text() {
                        self.check_expected_type(&e.args[i], &want, None, got)?;
                    }
                } else if user_call {
                    self.expect_call_arg(&mut e.args[i], &want, scope, c, &f, &n, i)?;
                } else {
                    self.expect(&mut e.args[i], &want, scope, c, None)?;
                }
                continue;
            }
            if let Expr::Call(x) = &e.args[i] {
                if x.name == "subview" {
                    return Err(Self::view_context(x));
                }
            }
            let (aline, acol) = (e.args[i].line(), e.args[i].col());
            let arg: &mut InoutArg = match &mut e.args[i] {
                Expr::InoutArg(a) => a,
                _ => {
                    return Err(terr(
                        aline,
                        acol,
                        "inout_argument",
                        format!(
                            "parameter {} of {} is inout: the argument needs the `inout` marker",
                            pname, n
                        ),
                        "write `inout name` with a `let mut` local array or an inout parameter",
                    ))
                }
            };
            let (place, path) = field_place(&arg.expr);
            if let Expr::Var(op) = place {
                self.check_iteration_borrow(aline, acol, &op.name, &path)?;
            }
            let what: Option<&str> = match &*arg.expr {
                Expr::Var(_) => None,
                Expr::FieldAccess(_)
                    if (user_call || collection_place) && place_root(&arg.expr).is_some() =>
                {
                    None
                }
                Expr::FieldAccess(_) => Some("a field"),
                Expr::Index(_) => Some("an element"),
                Expr::Call(_) => Some("a call"),
                _ => Some("an expression"),
            };
            if let Some(what) = what {
                return Err(terr(
                    aline,
                    acol,
                    "inout_argument",
                    format!("an inout argument must be the whole name of a local array or an inout parameter, not {}", what),
                    "name a `let mut` local array or an inout parameter of this function",
                ));
            }
            let Expr::Var(op) = place else {
                return Err(terr(aline, acol, "internal", "unknown expression", ""));
            };
            let name = op.name.clone();
            let v = self.lookup(op.line, op.col, &name, scope, &path)?;
            let view = f.view_output == Some(i);
            if view && (v.kind != "view_list" || !path.is_empty()) {
                return Err(terr(
                    aline,
                    acol,
                    "borrow_signature",
                    "expected an inout Vec<ref str>",
                    "",
                ));
            }
            if (v.kind == "local" || view) && !v.mutable {
                return Err(terr(
                    aline,
                    acol,
                    "inout_argument",
                    format!("{} is not mutable: it cannot be passed inout", op.name),
                    "declare it with `let mut`",
                ));
            }
            if !view && !matches!(v.kind, "inout" | "local" | "map_inout") {
                return Err(terr(
                    aline,
                    acol,
                    "inout_argument",
                    format!(
                        "{} is a read-only {}: it cannot be passed inout",
                        op.name,
                        if v.kind == "param" {
                            "parameter"
                        } else {
                            "binding"
                        }
                    ),
                    format!(
                        "declare the parameter `inout {}: ...`, or copy into a `let mut` local",
                        op.name
                    ),
                ));
            }
            let actual = if matches!(&*arg.expr, Expr::Var(_)) {
                v.ty
            } else {
                self.expr(&mut arg.expr, scope, c)?
            };
            self.check_inout_view(arg)?;
            let deque_arg = i == 0
                && !user_call
                && matches!(n.as_str(), "vec_at_mut" | "vec_clear" | "vec_drain")
                && actual.owner.is_none()
                && actual.name == "vecdeque"
                && actual.args == want.args;
            // SD-LANG-2 R-6t-4d: a whole fixed `[T; N]` place lent to an inout `[T]` of a user function whose storage
            // the callee never resizes (checked after all bodies against resize_params)
            let fixed_lend = user_call
                && path.is_empty()
                && matches!(&*arg.expr, Expr::Var(_))
                && crate::gtype::key_is_fixed_borrow(&actual.to_key(), &want.to_key());
            if fixed_lend {
                self.fixed_inout_lends.push((n.clone(), i, aline, acol));
            }
            if actual != want && !deque_arg && !fixed_lend {
                return Err(terr(
                    aline,
                    acol,
                    "inout_argument",
                    format!(
                        "inout argument {} has type {} but parameter {} of {} expects {}",
                        name,
                        tn(&actual),
                        pname,
                        n,
                        tn(&want)
                    ),
                    "pass an array of exactly the parameter's element type",
                ));
            }
            let take = !user_call && matches!(n.as_str(), "map_take" | "vec_pop_front");
            let root_held = self
                .active_roots
                .iter()
                .any(|(root, map_read)| *root == name && (!take || !map_read));
            let read_held = take
                && self
                    .map_read_paths
                    .iter()
                    .any(|(root, held)| *root == name && paths_overlap(&path, held));
            if root_held || read_held || self.match_path_held(&name, &path) {
                // G9: mutable access while a match view of the root is active
                return Err(terr(
                    aline,
                    acol,
                    "recursive_borrow",
                    format!("cannot pass {} inout while a match on it is active", name),
                    "finish the match before the call",
                ));
            }
            if let Expr::Var(op) = &mut *arg.expr {
                op.ty = Some(actual.to_key());
            }
            arg.ty = Some(actual.to_key());
            marked.push((i, name, if user_call { path } else { Vec::new() }));
        }
        for (i, name, path) in &marked {
            let mut others = Vec::new();
            for (j, arg) in e.args.iter().enumerate() {
                if j != *i {
                    place_mentions(arg, &mut others);
                }
            }
            if others
                .iter()
                .any(|(other, p)| *other == name && paths_overlap(path, p))
            {
                return Err(terr(
                    e.args[*i].line(),
                    e.args[*i].col(),
                    "inout_alias",
                    format!(
                        "{} is passed inout and also used elsewhere in the arguments of this call",
                        name
                    ),
                    format!(
                        "compute the other value first, e.g. `let n: i64 = len({});`, then pass n",
                        name
                    ),
                ));
            }
        }
        if !c && self.ckind == "par" && self.boundary != Some(&*e as *const Call as usize) {
            return Err(terr(
                e.line,
                e.col,
                "inout_context",
                "a par branch cannot contain a nested inout call",
                "evaluate the call in a separate statement before the par group",
            ));
        }
        Ok(())
    }

    /// R-6g9-12 (P10): `swap(inout P, inout Q)` and `replace(inout P, e) -> T` (Rust `std::mem::swap` /
    /// `std::mem::replace`). Contextual: a user function of the same name wins (see `call`).
    fn mem_call(&mut self, e: &mut Call, scope: &Scope, c: bool) -> Res<GType> {
        let n = e.name.clone();
        let (line, col) = (e.line, e.col);
        if c {
            return Err(terr(
                line,
                col,
                "effect_in_contract",
                format!("{n} is not allowed in contracts"),
                "",
            ));
        }
        if e.targs.is_some() {
            return Err(terr(
                line,
                col,
                "type_arity",
                format!("{n} takes no type arguments"),
                "",
            ));
        }
        if e.args.len() != 2 {
            return Err(terr(
                line,
                col,
                "arity",
                format!("{} takes 2 argument(s), got {}", n, e.args.len()),
                "",
            ));
        }
        for arg in e.args.iter().take(if n == "swap" { 2 } else { 1 }) {
            if let Expr::InoutArg(arg) = arg {
                let (base, path) = field_place(&arg.expr);
                if !path.is_empty() && matches!(base, Expr::Index(_)) {
                    return Err(terr(
                        arg.line,
                        arg.col,
                        "inout_argument",
                        "fields of indexed elements are not inout places",
                        "",
                    ));
                }
            }
        }
        let element =
            |a: &Expr| matches!(a, Expr::InoutArg(x) if matches!(&*x.expr, Expr::Index(_)));
        if element(&e.args[0]) || (n == "swap" && element(&e.args[1])) {
            return self.mem_index_call(e, scope);
        }
        let Expr::InoutArg(a) = &mut e.args[0] else {
            unreachable!()
        };
        let ty = match &*a.expr {
            Expr::Var(v) => self.lookup(v.line, v.col, &v.name, scope, &[])?.ty,
            Expr::FieldAccess(_) => self.expr(&mut a.expr, scope, c)?,
            other => {
                return Err(terr(
                    other.line(),
                    other.col(),
                    "inout_argument",
                    format!(
                    "the first argument of {n} must be a local, a field path or an inout parameter"
                ),
                    "",
                ))
            }
        };
        if self.handle(&ty) {
            return Err(terr(
                line,
                col,
                "foreign_move",
                "cannot swap or replace handles",
                "",
            ));
        }
        if self.borrowed_type_argument(&ty) {
            return Err(terr(
                line,
                col,
                "borrow_signature",
                format!("{n} takes owned values, not {}", tn(&ty)),
                "",
            ));
        }
        if ty.is_fixed() {
            return Err(terr(
                line,
                col,
                "inout_argument",
                format!("{n} does not take a fixed-length array place"),
                "swap or replace the elements, or use a resizable array",
            ));
        }
        // Whole-place mem operations follow the assignment rules for inout parameters.
        let swap = n == "swap";
        for i in 0..(if swap { 2 } else { 1 }) {
            if let Expr::InoutArg(a) = &e.args[i] {
                if let Expr::Var(v) = &*a.expr {
                    let entry = self.lookup(v.line, v.col, &v.name, scope, &[])?;
                    let whole = entry.ty.int_width().is_some()
                        || entry.ty == boolt()
                        || entry.ty.is_array()
                        || self.is_struct(&entry.ty)
                        || entry.ty.name == "vec";
                    if entry.kind == "map_inout" || (entry.kind == "inout" && !whole) {
                        return Err(terr(v.line, v.col, "immutable",
                            format!("inout parameter {} cannot be replaced as a whole by {n}", v.name),
                            "copy it into a `let mut` local, or change it through its own operations"));
                    }
                }
            }
        }
        let f = FuncInfo {
            has_cost: false,
            src_name: "pruv::mem".into(),
            line: 0,
            col: 0,
            params: if swap {
                vec![ty.clone(), ty.clone()]
            } else {
                vec![ty.clone()]
            },
            pnames: if swap {
                vec!["a".into(), "b".into()]
            } else {
                vec!["dest".into()]
            },
            inout: if swap { vec![true, true] } else { vec![true] },
            ret: if swap { unitt() } else { ty.clone() },
            effects: Vec::new(),
            tparams: Vec::new(),
            foreign: false,
            opaque: false,
            pred: false,
            lemma: false,
            holds_args: true,
            view_output: None,
        };
        self.inout_args(e, &f, &Mapping::default(), scope, c)?;
        if !swap {
            let value = &mut e.args[1];
            if matches!(value, Expr::InoutArg(_)) {
                return Err(terr(
                    value.line(),
                    value.col(),
                    "inout_argument",
                    "the value argument of replace is not inout",
                    "remove `inout`",
                ));
            }
            self.want_alloc(value, &ty);
            self.expect(value, &ty, scope, false, None)?;
            if ty.is_array() || ty == strt() {
                self.array_source(value.line(), value.col(), value, scope, false, &ty)?;
            }
            self.own(value, scope)?;
        }
        e.ty = Some(f.ret.to_key());
        Ok(f.ret)
    }

    /// L-gaps 8 (P10-M1, R-6g9-12): `swap(inout v[i], inout v[j])` and `replace(inout v[i], x)` on an element of a
    /// resizable scalar array or owned Vec place. Rust `v.swap(i, j)` /
    /// `std::mem::replace(&mut v[i], x)`. Both indexes carry the index range obligation in the verifier; the two
    /// places of a swap must be on the same array and the verifier must prove `i != j` (`inout_alias`). The indexes
    /// and the replace value may not mention `v`, and an index is a name, a literal or arithmetic of them (no call),
    /// so each backend may evaluate it once in any order.
    fn mem_index_call(&mut self, e: &mut Call, scope: &Scope) -> Res<GType> {
        fn plain(e: &Expr) -> bool {
            match e {
                Expr::Var(_) | Expr::IntLit(_) => true,
                Expr::Unary(u) => plain(&u.operand),
                Expr::Binary(b) => plain(&b.left) && plain(&b.right),
                _ => false,
            }
        }
        let n = e.name.clone();
        let swap = n == "swap";
        let mut array = None;
        let mut elem = i64t();
        for k in 0..(if swap { 2 } else { 1 }) {
            let (aline, acol) = (e.args[k].line(), e.args[k].col());
            let Expr::InoutArg(a) = &mut e.args[k] else {
                return Err(terr(
                    aline,
                    acol,
                    "inout_argument",
                    "an element place needs the inout marker",
                    "",
                ));
            };
            let Expr::Index(ix) = &mut *a.expr else {
                return Err(terr(
                    aline,
                    acol,
                    "inout_argument",
                    "swap requires two elements of the same collection",
                    "",
                ));
            };
            let (root, path) = field_place(&ix.array);
            let Expr::Var(v) = root else {
                return Err(terr(
                    aline,
                    acol,
                    "inout_argument",
                    "the element receiver must be a mutable place",
                    "",
                ));
            };
            let v = v.clone();
            let entry = self.lookup(v.line, v.col, &v.name, scope, &path)?;
            if !matches!(entry.kind, "local" | "inout") {
                return Err(terr(
                    aline,
                    acol,
                    "inout_argument",
                    format!("{} is not a local or an inout parameter", v.name),
                    "",
                ));
            }
            if entry.kind == "local" && !entry.mutable {
                return Err(terr(
                    aline,
                    acol,
                    "immutable",
                    format!("{} is read-only", v.name),
                    "declare it with `let mut`",
                ));
            }
            let ty = self.expr(&mut ix.array, scope, false)?;
            let vec_elem = (ty.name == "vec"
                && ty.owner.is_none()
                && ty.args.len() == 1
                && !self.borrowed_type_argument(&ty))
            .then(|| ty.args[0].clone());
            if vec_elem.is_none() && (!path.is_empty() || !ty.is_array() || !ty.args.is_empty()) {
                return Err(terr(
                    aline,
                    acol,
                    "inout_argument",
                    "element places require an owned Vec or a scalar array",
                    "",
                ));
            }
            let receiver = (v.name.clone(), path);
            if array.as_ref().is_some_and(|prev| prev != &receiver) {
                return Err(terr(
                    aline,
                    acol,
                    "inout_argument",
                    "swap requires two elements of the same collection",
                    "",
                ));
            }
            self.check_borrow(aline, acol, &v.name, &receiver.1)?;
            if mentions(&ix.index, &v.name) {
                return Err(terr(
                    ix.index.line(),
                    ix.index.col(),
                    "inout_alias",
                    format!(
                        "the index of an element of {} may not read {}",
                        v.name, v.name
                    ),
                    "compute the index in a local first",
                ));
            }
            if !plain(&ix.index) {
                return Err(terr(
                    ix.index.line(),
                    ix.index.col(),
                    "inout_argument",
                    "the index of an element place is a name, a literal or arithmetic of them",
                    "compute the index in a local first",
                ));
            }
            elem = match vec_elem {
                // a Vec element is otherwise a contract-only read (`v[i]`); here it is the place itself
                Some(t) => {
                    self.expect_index(&mut ix.index, scope, false)?;
                    ix.ty = Some(t.to_key());
                    t
                }
                None => self.expr(&mut a.expr, scope, false)?,
            };
            a.ty = Some(elem.to_key());
            array = Some(receiver);
        }
        let (name, _) = array.unwrap();
        if !swap {
            let value = &mut e.args[1];
            if matches!(value, Expr::InoutArg(_)) {
                return Err(terr(
                    value.line(),
                    value.col(),
                    "inout_argument",
                    "the value argument of replace is not inout",
                    "remove `inout`",
                ));
            }
            if mentions(value, &name) {
                return Err(terr(
                    value.line(),
                    value.col(),
                    "inout_alias",
                    format!("the value replacing an element of {name} may not read {name}"),
                    "compute the value in a local first",
                ));
            }
            self.expect(value, &elem, scope, false, None)?;
            self.own(value, scope)?;
        }
        let ret = if swap { unitt() } else { elem };
        e.ty = Some(ret.to_key());
        Ok(ret)
    }

    /// P2 batch 4: load_be(a: [u8], i, n) -> i64 (code and contracts) and the statement-only store_be(inout a, i, w, n);
    /// n is an integer literal 1..=8 (check.py word_call).
    fn word_call(&mut self, e: &mut Call, scope: &Scope, c: bool) -> Res<GType> {
        let n = e.name.clone();
        let (line, col) = (e.line, e.col);
        let store = matches!(n.as_str(), "store_be" | "store_le");
        let k = if store { 4 } else { 3 };
        if e.args.len() != k {
            return Err(terr(
                line,
                col,
                "arity",
                format!("{} takes {} argument(s), got {}", n, k, e.args.len()),
                "",
            ));
        }
        if store {
            if c {
                return Err(terr(
                    line,
                    col,
                    "effect_in_contract",
                    format!("{} not allowed in contracts", n),
                    "",
                ));
            }
            let (aline, acol) = (e.args[0].line(), e.args[0].col());
            let name: String;
            let path: Vec<String>;
            {
                let arg: &mut InoutArg = match &mut e.args[0] {
                    Expr::InoutArg(a) => a,
                    _ => {
                        return Err(terr(
                            aline,
                            acol,
                            "inout_argument",
                            format!("the array of {} needs the `inout` marker", n),
                            format!("write `{}(inout name, i, w, n)` with a `let mut` local array or an inout parameter", n),
                        ))
                    }
                };
                let (root, fields) = field_place(&arg.expr);
                let op = match root {
                    Expr::Var(v) => v,
                    _ => {
                        return Err(terr(
                            aline,
                            acol,
                            "inout_argument",
                            "an inout argument must be the whole name of a local array or an inout parameter",
                            "name a `let mut` local array or an inout parameter of this function",
                        ))
                    }
                };
                name = op.name.clone();
                path = fields;
                if !path.is_empty() || self.for_holds.iter().any(|(root, _)| *root == name) {
                    self.check_iteration_borrow(aline, acol, &name, &path)?;
                }
                let v = self.lookup(op.line, op.col, &name, scope, &path)?;
                if v.kind == "local" && !v.mutable {
                    return Err(terr(
                        aline,
                        acol,
                        "inout_argument",
                        format!("{} is not mutable: it cannot be passed inout", op.name),
                        "declare it with `let mut`",
                    ));
                }
                if !(matches!(v.kind, "inout" | "local")
                    || v.kind == "map_inout" && !path.is_empty())
                {
                    return Err(terr(
                        aline,
                        acol,
                        "inout_argument",
                        format!(
                            "{} is a read-only {}: it cannot be passed inout",
                            op.name,
                            if v.kind == "param" {
                                "parameter"
                            } else {
                                "binding"
                            }
                        ),
                        format!(
                            "declare the parameter `inout {}: ...`, or copy into a `let mut` local",
                            op.name
                        ),
                    ));
                }
                let ty = if path.is_empty() {
                    v.ty
                } else {
                    self.expr(&mut arg.expr, scope, c)?
                };
                self.check_inout_view(arg)?;
                let fixed = n == "store_le"
                    && path.is_empty()
                    && ty.fixed_shape().is_some_and(|(el, _)| *el == GType::u8());
                if ty != GType::array_u8() && !fixed {
                    return Err(terr(
                        aline,
                        acol,
                        "type_mismatch",
                        format!("expected {}, found {}", tn(&GType::array_u8()), tn(&ty)),
                        "",
                    ));
                }
                if self.active_roots.iter().any(|(root, _)| *root == name)
                    || self.match_path_held(&name, &path)
                {
                    return Err(terr(
                        aline,
                        acol,
                        "recursive_borrow",
                        format!("cannot pass {} inout while a match on it is active", name),
                        "finish the match before the call",
                    ));
                }
                set_ty(&mut arg.expr, &ty);
                arg.ty = Some(ty.to_key());
            }
            self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
            self.expect(&mut e.args[2], &i64t(), scope, c, None)?;
            let alias_args = if path.is_empty() {
                &e.args[1..]
            } else {
                &e.args[1..3]
            };
            if alias_args.iter().any(|x| {
                if path.is_empty() {
                    return mentions(x, &name);
                }
                let mut places = Vec::new();
                place_mentions(x, &mut places);
                places
                    .iter()
                    .any(|(root, other)| *root == name && paths_overlap(&path, other))
            }) {
                return Err(terr(
                    aline,
                    acol,
                    "inout_alias",
                    format!(
                        "{} is passed inout and also used elsewhere in the arguments of this call",
                        name
                    ),
                    format!(
                        "compute the other value first, e.g. `let n: i64 = len({});`, then pass n",
                        name
                    ),
                ));
            }
            if self.boundary != Some(&*e as *const Call as usize) {
                return Err(terr(
                    line,
                    col,
                    "inout_context",
                    format!("{} must be a whole expression statement", n),
                    format!("write `{}(inout a, i, w, n);` as a statement", n),
                ));
            }
        } else {
            let fixed = n == "load_le"
                && matches!(&e.args[0], Expr::Var(v)
                if scope.get(&v.name).is_some_and(|b| b.ty.fixed_shape().is_some_and(|(el, _)| *el == GType::u8())));
            if fixed {
                self.expr(&mut e.args[0], scope, c)?;
            } else {
                self.expect(&mut e.args[0], &GType::array_u8(), scope, c, None)?;
            }
            self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
        }
        let wi = e.args.len() - 1;
        if word_width(&e.args[wi]).is_none() {
            let (wl, wc) = (e.args[wi].line(), e.args[wi].col());
            return Err(terr(
                wl,
                wc,
                "type_mismatch",
                format!(
                    "the width argument of {} must be an integer literal 1..=8",
                    n
                ),
                "write the byte count as a literal such as 8",
            ));
        }
        if let Expr::IntLit(l) = &mut e.args[wi] {
            l.ty = Some(i64t().to_key());
        }
        if let Some(args) = &e.targs {
            let [ty] = args.as_slice() else {
                return Err(terr(
                    line,
                    col,
                    "type_arity",
                    "load_le takes one unsigned word type",
                    "",
                ));
            };
            let width = ty
                .int_width()
                .filter(|w| matches!(w.name, "u8" | "u16" | "u32" | "u64"));
            if width.is_none_or(|w| Some(i64::from(w.bits / 8)) != word_width(&e.args[wi])) {
                return Err(terr(
                    line,
                    col,
                    "type_mismatch",
                    "load_le requires an unsigned word type matching the byte count",
                    "",
                ));
            }
            return Ok(ty.clone());
        }
        Ok(if store { unitt() } else { i64t() })
    }

    /// Array statements with an exclusive destination place.
    fn array_stmt_call(&mut self, e: &mut Call, scope: &Scope, c: bool) -> Res<GType> {
        let (line, col) = (e.line, e.col);
        let within = e.name == "copy_within";
        let builtin = e.name.as_str();
        let grow = array_grow_builtin(builtin);
        let append = builtin == "arr_append";
        // P19 (R-6z2-3): arr_sort(inout a) sorts in place, a statement like copy_within
        let sort = builtin == "arr_sort";
        let fill = builtin == "pruv_slice_fill";
        // LB6 SX (R-6g5-5): arr_push(inout a, v1, .., vk) appends k values in one step
        let pair = builtin == "pruv_copy_slices";
        let arity = if pair {
            6
        } else if sort {
            1
        } else if fill {
            2
        } else if within || append {
            4
        } else if builtin == "arr_push" && (3..=ARR_PUSH_MAX + 1).contains(&e.args.len()) {
            e.args.len()
        } else if grow {
            2
        } else {
            5
        };
        if c {
            return Err(terr(
                line,
                col,
                "effect_in_contract",
                format!("{builtin} is not allowed in contracts"),
                "",
            ));
        }
        if (grow || fill) && self.statement_call != Some(&*e as *const Call as usize) {
            return Err(terr(
                line,
                col,
                "inout_context",
                format!("{builtin} must be a whole expression statement"),
                "",
            ));
        }
        if e.args.len() != arity {
            let want = if builtin == "arr_push" {
                format!("2 to {}", ARR_PUSH_MAX + 1)
            } else {
                arity.to_string()
            };
            return Err(terr(
                line,
                col,
                "arity",
                format!("{builtin} takes {want} argument(s), got {}", e.args.len()),
                "",
            ));
        }
        let (aline, acol) = (e.args[0].line(), e.args[0].col());
        let name: String;
        let path: Vec<String>;
        let dty: GType;
        let fixed_buf: Option<GType>;
        {
            let arg: &mut InoutArg = match &mut e.args[0] {
                Expr::InoutArg(a) => a,
                _ => {
                    return Err(terr(
                        aline,
                        acol,
                        "inout_argument",
                        format!("the destination array of {builtin} needs the `inout` marker"),
                        if grow {
                            "name a `let mut` local array or an inout parameter"
                        } else if sort {
                            "write `arr_sort(inout name);` with a `let mut` local array or an inout parameter"
                        } else if within {
                            "write `copy_within(inout name, dst, src, n)` with a `let mut` local array or an inout parameter"
                        } else {
                            "write `copy_range(inout name, i, src, j, n)` with a `let mut` local array or an inout parameter"
                        },
                    ))
                }
            };
            let (root, fields) = field_place(&arg.expr);
            let op = match root {
                // LB6 IF (R-6g5-2): arr_reserve / arr_push take a field place like arr_append
                Expr::Var(v) if !within || fields.is_empty() => v,
                _ => {
                    return Err(terr(
                        aline,
                        acol,
                        "inout_argument",
                        "an inout argument must be the whole name of a local array or an inout parameter",
                        "name a `let mut` local array or an inout parameter of this function",
                    ))
                }
            };
            name = op.name.clone();
            path = fields;
            let v = self.lookup(op.line, op.col, &name, scope, &path)?;
            if v.kind == "local" && !v.mutable {
                return Err(terr(
                    aline,
                    acol,
                    "inout_argument",
                    format!("{} is not mutable: it cannot be passed inout", op.name),
                    "declare it with `let mut`",
                ));
            }
            if !(matches!(v.kind, "inout" | "local") || v.kind == "map_inout" && !path.is_empty()) {
                return Err(terr(
                    aline,
                    acol,
                    "inout_argument",
                    format!(
                        "{} is a read-only {}: it cannot be passed inout",
                        op.name,
                        if v.kind == "param" {
                            "parameter"
                        } else {
                            "binding"
                        }
                    ),
                    format!(
                        "declare the parameter `inout {}: ...`, or copy into a `let mut` local",
                        op.name
                    ),
                ));
            }
            dty = if path.is_empty() {
                v.ty
            } else {
                self.expr(&mut arg.expr, scope, c)?
            };
            // SD-LANG 4 (R-6t-4a): copy_range writes into a fixed `[T; N]` place like into a `[T]` buffer
            fixed_buf = if builtin == "copy_range" {
                dty.fixed_parts()
                    .and_then(|(el, _)| GType::array_of(el))
                    .filter(is_concrete_int_buffer)
            } else {
                None
            };
            self.check_inout_view(arg)?;
            let place = dty.clone();
            let dty = fixed_buf.clone().unwrap_or_else(|| dty.clone());
            if sort && !is_concrete_int_buffer(&dty) {
                return Err(sort_elem_err(aline, acol, builtin, &dty));
            }
            if !(is_concrete_int_buffer(&dty)
                || grow && !append && dty == GType::array_bool()
                || fill && dty.is_array())
            {
                return Err(terr(
                    aline,
                    acol,
                    "type_mismatch",
                    if grow && !append {
                        format!(
                            "{builtin} takes [i64], [u8], [u16] or [bool], found {}",
                            tn(&dty)
                        )
                    } else {
                        format!("expected [i64], [u8] or [u16], found {}", tn(&dty))
                    },
                    "",
                ));
            }
            if self.active_roots.iter().any(|(root, _)| *root == name)
                || self.match_path_held(&name, &path)
            {
                return Err(terr(
                    aline,
                    acol,
                    "recursive_borrow",
                    format!("cannot pass {} inout while a match on it is active", name),
                    "finish the match before the call",
                ));
            }
            if !path.is_empty() || self.for_holds.iter().any(|(root, _)| *root == name) {
                // after the type and match checks, in the order of check.py
                self.check_iteration_borrow(aline, acol, &name, &path)?;
            }
            set_ty(&mut arg.expr, &place);
            arg.ty = Some(place.to_key());
        }
        let place_ty = dty.clone();
        let dty = fixed_buf.clone().unwrap_or_else(|| place_ty.clone());
        // LB6 SB (R-6g5-1): a str (a literal lent statically) is the byte source of a [u8] copy
        let byte_src = |this: &mut Self, x: &mut Expr| -> Res<GType> {
            if dty == GType::array_u8() {
                if let Expr::StrLit(lit) = x {
                    lit.ty = Some(GType::array_u8().to_key());
                    return Ok(GType::array_u8());
                }
            }
            let got = this.expr(x, scope, c)?;
            Ok(if dty == GType::array_u8() && got == strt() {
                GType::array_u8()
            } else {
                got
            })
        };
        if pair {
            let src = self.expr(&mut e.args[3], scope, c)?;
            if src != dty {
                return Err(terr(
                    line,
                    col,
                    "type_mismatch",
                    "copy_from_slice needs matching slice types",
                    "",
                ));
            }
            for index in [1, 2, 4, 5] {
                self.expect(
                    &mut e.args[index],
                    &GType::from_key("usize"),
                    scope,
                    false,
                    None,
                )?;
            }
        } else if sort {
        } else if append {
            let src = byte_src(self, &mut e.args[1])?;
            // SD-LANG-16 (R-6g4-6a, gap 61): a fixed `[T; N]` is a source like the `[T]` buffer of its element
            let shown = src.clone();
            // SD-LANG-17 (A8): a const-generic `[T; N]` parameter too
            let src = src
                .fixed_shape()
                .and_then(|(el, _)| GType::array_of(el))
                .unwrap_or(src);
            if src != dty && !(dty == GType::array() && src == GType::array_u8()) {
                return Err(terr(
                    e.args[1].line(),
                    e.args[1].col(),
                    "type_mismatch",
                    format!("arr_append cannot append {} to {}", tn(&shown), tn(&dty)),
                    "",
                ));
            }
            self.expect(&mut e.args[2], &i64t(), scope, c, None)?;
            self.expect(&mut e.args[3], &i64t(), scope, c, None)?;
        } else {
            let value_ty = if builtin == "arr_push" || fill {
                elem_type(&dty)
            } else {
                i64t()
            };
            for i in 1..if builtin == "arr_push" {
                e.args.len()
            } else {
                2
            } {
                self.expect(&mut e.args[i], &value_ty, scope, c, None)?;
            }
        }
        if !grow && !sort && !fill && !pair {
            if within {
                self.expect(&mut e.args[2], &i64t(), scope, c, None)?;
            } else {
                let got = byte_src(self, &mut e.args[2])?;
                // SD-LANG 4: the same fixed place is its own source (a copy_within shape)
                let same_fixed = fixed_buf.is_some()
                    && got == place_ty
                    && matches!(&e.args[0], Expr::InoutArg(d) if same_place(&d.expr, &e.args[2]));
                if got != dty && !same_fixed {
                    return Err(terr(
                        e.args[2].line(),
                        e.args[2].col(),
                        "type_mismatch",
                        format!("expected {}, found {}", tn(&dty), tn(&got)),
                        "",
                    ));
                }
            }
            self.expect(&mut e.args[3], &i64t(), scope, c, None)?;
            if !within {
                self.expect(&mut e.args[4], &i64t(), scope, c, None)?;
            }
        }
        let Expr::InoutArg(dst) = &e.args[0] else {
            unreachable!()
        };
        if e.args.iter().enumerate().skip(1).any(|(i, arg)| {
            if !grow && !within && !pair && i == 2 && same_place(&dst.expr, arg) {
                return false;
            }
            if path.is_empty() {
                return mentions(arg, &name);
            }
            let mut places = Vec::new();
            place_mentions(arg, &mut places);
            places
                .iter()
                .any(|(root, other)| *root == name && paths_overlap(&path, other))
        }) {
            return Err(terr(
                aline,
                acol,
                "inout_alias",
                format!(
                    "{} is passed inout and also used elsewhere in the arguments of this call",
                    name
                ),
                if grow {
                    "compute the value before the call".to_string()
                } else if within {
                    "compute the index arguments before the call".to_string()
                } else {
                    format!("copy the source first with `let mut t: [..] = copy({});` (needs alloc), then pass t", name)
                },
            ));
        }
        if !grow && self.boundary != Some(&*e as *const Call as usize) {
            return Err(terr(
                line,
                col,
                "inout_context",
                format!("{builtin} must be a whole expression statement"),
                if sort {
                    "write `arr_sort(inout a);` as a statement"
                } else if within {
                    "write `copy_within(inout a, dst, src, n);` as a statement"
                } else {
                    "write `copy_range(inout dst, i, src, j, n);` as a statement"
                },
            ));
        }
        // SD-LANG-37 (R-6g4-7): arr_truncate never allocates
        if grow && builtin != "arr_truncate" {
            self.used_effects.insert("alloc".to_string());
        }
        Ok(unitt())
    }

    /// The contextual builtin old(a): context first, then arity and operand.
    fn old_call(&mut self, e: &mut Call, scope: &Scope) -> Res<GType> {
        let (line, col) = (e.line, e.col);
        if !self.ghost_init && !matches!(self.ckind, "ensures" | "invariant" | "assert") {
            return Err(terr(
                line,
                col,
                "old_context",
                "old(..) is only allowed in ensures, loop invariants and asserts",
                "state the property in a contract clause; in code use copy(a) (needs alloc) if the entry value is needed",
            ));
        }
        if e.args.len() != 1 {
            return Err(terr(
                line,
                col,
                "old_argument",
                format!("old takes exactly 1 argument, got {}", e.args.len()),
                "write old(a) with the name of an inout parameter of this function",
            ));
        }
        fn reads_inout_or_old(e: &Expr, scope: &Scope) -> bool {
            match e {
                Expr::Var(v) if scope.get(&v.name).is_some_and(|p| p.kind == "inout") => true,
                Expr::Move(m) if scope.get(&m.name).is_some_and(|p| p.kind == "inout") => true,
                Expr::Call(c) if c.name == "old" => true,
                _ => crate::refine::kids(e)
                    .into_iter()
                    .any(|child| reads_inout_or_old(child, scope)),
            }
        }
        let bad_operand = || {
            terr(
                line,
                col,
                "old_argument",
                "the operand of old must be the name of an inout parameter of this function",
                "write old(a) where `inout a: [..]` is a parameter of the enclosing function",
            )
        };
        let mut lowered = e.args[0].clone();
        let len = matches!(&lowered, Expr::Call(c) if c.name == "len" && c.args.len() == 1 && c.targs.is_none());
        let mut base = match &mut lowered {
            Expr::Call(c) if len => &mut c.args[0],
            _ => &mut lowered,
        };
        let mut whole = !len;
        let mut bad_index = false;
        let mut root_field = false;
        loop {
            match base {
                Expr::FieldAccess(field) => {
                    root_field = true;
                    base = &mut field.base;
                }
                Expr::Index(index) => {
                    root_field = false;
                    bad_index |= reads_inout_or_old(&index.index, scope);
                    base = &mut index.array;
                }
                _ => break,
            }
            whole = false;
        }
        let Expr::Var(root) = base else {
            return Err(bad_operand());
        };
        let entry = scope
            .get(&root.name)
            .filter(|x| {
                // LB6 OS (R-6g5-4): a whole scalar inout also has an entry value
                let vector_param = x.ty.name == "vecdeque"
                    || x.ty.is_vector() && self.cur_params.contains(&root.name);
                // GAPFIX-25: an inout String has an entry value too (its text, `len(old(s))`, `old(s)[i]`)
                let string_param = x.ty.owner.is_none()
                    && x.ty.to_key() == "string"
                    && self.cur_params.contains(&root.name);
                matches!(x.kind, "inout" | "view_list")
                    && (!root_field
                        && (x.ty.is_array() || x.ty.is_fixed() || vector_param || string_param)
                        || self.plain_struct(&x.ty).is_some()
                            && self.cur_params.contains(&root.name)
                        || whole
                            && (x.ty.int_width().is_some()
                                || x.ty == boolt()
                                || x.ty.name == "hashmap" && self.cur_params.contains(&root.name)))
            })
            .ok_or_else(bad_operand)?;
        if bad_index {
            return Err(terr(line, col, "old_argument",
                "the index of an old operand cannot read an inout parameter; write old(a)[old(b)[0]] explicitly", ""));
        }
        let ty = entry.ty.clone();
        root.ty = Some(ty.to_key());
        let index = self
            .cur_params
            .iter()
            .position(|p| *p == root.name)
            .unwrap_or(0);
        e.old = Some((root.name.clone(), index));
        if whole {
            e.args[0] = Expr::Var(root.clone());
            return Ok(ty);
        }
        let mut call = e.clone();
        call.args[0] = Expr::Var(root.clone());
        call.ty = Some(ty.to_key());
        *base = Expr::Call(call);
        let checked = self.expr(&mut lowered, scope, true);
        // Ordinary len also accepts strings and collections, which are excluded here.
        if let Expr::Call(c) = &lowered {
            if len
                && expr_ty(&c.args[0]).as_deref().is_some_and(|ty| {
                    let t = GType::from_key(ty);
                    !t.is_array() && !t.is_fixed() && !t.is_vector() && ty != "string"
                })
            {
                return Err(bad_operand());
            }
        }
        let ty = checked?;
        self.x_pending = Some(lowered);
        Ok(ty)
    }

    // ---- P06: expanding user functions in contracts (docs/L3_RESTRUCTURE_SPEC.md appendix P06) ----
    /// R-6-2h: a contract use of n by the function being checked, and by every template being built (a memoized
    /// template is not walked again, so its applications are edges of its own function)
    fn x_edge(&mut self, n: &str) {
        self.x_edges.push((self.cur_name.clone(), n.to_string()));
        for b in &self.x_busy {
            self.x_edges.push((b.clone(), n.to_string()));
        }
    }

    /// The reason each function cannot be expanded in a contract, or a raw copy of its body when its signature and
    /// statements allow it (checked before any body is typed, so every template starts from source).
    fn x_prepare(&mut self, prog: &Program) -> Res<()> {
        for f in &prog.functions {
            let r = x_sig_reason(f, &self.decls)
                .or_else(|| x_scan_block(f, &f.body, self))
                .or_else(|| f.requires.iter().find_map(|q| x_scan_expr(q, self)));
            if f.pred {
                // G-LG13-5: a `?` in a pred return is try_position, as in Python (checked before pred_signature)
                for st in &f.body {
                    if let Stmt::Return(ret) = st {
                        if let Some(v) = &ret.value {
                            Self::check_try_position(v, ret.line, ret.col)?;
                        }
                    }
                }
                if let Some(reason) = &r {
                    return Err(terr(
                        f.line,
                        f.col,
                        "pred_signature",
                        format!("pred {} must expand in a contract: {}", f.name, reason),
                        X_FIX,
                    ));
                }
            }
            let not_bool = GType::from_key(&f.ret) != boolt();
            // an opaque application is an uninterpreted symbol, so its requires would not be checked
            let r = if f.opaque && r.is_none() && !f.requires.is_empty() {
                Some("it has requires".to_string())
            } else {
                r
            };
            if f.opaque && (r.is_some() || not_bool) {
                // P13o: an opaque function is an expandable predicate
                let why = match &r {
                    None => "must return bool".to_string(),
                    Some(r) => format!("must expand in a contract: {}", r),
                };
                return Err(terr(
                    f.line,
                    f.col,
                    "opaque_signature",
                    format!("opaque function {} {}", f.name, why),
                    format!(
                        "keep `opaque` for a bool predicate that a contract may expand ({})",
                        X_FIX
                    ),
                ));
            }
            if r.is_some()
                && !f.opaque
                && !f.pred
                && !f.lemma
                && f.foreign.is_none()
                && !f.body.is_empty()
                && x_sym_sig(f, &self.tt)
            {
                self.x_sym.insert(f.name.clone());
            }
            self.x_raw.insert(
                f.name.clone(),
                match r {
                    Some(r) => Err(r),
                    None => Ok(x_guarded(f)),
                },
            );
        }
        Ok(())
    }

    fn x_template(&mut self, line: i64, col: i64, n: &str, f: &FuncInfo) -> Res<Expr> {
        if let Some(t) = self.x_memo.get(n) {
            return Ok(t.clone());
        }
        let mut raw = match self.x_raw.get(n) {
            Some(Ok(b)) => b.clone(),
            Some(Err(r)) => {
                return Err(terr(
                    line,
                    col,
                    "call_in_contract",
                    format!("function {} cannot be expanded in a contract: {}", n, r),
                    X_FIX,
                ))
            }
            None => {
                return Err(terr(
                    line,
                    col,
                    "call_in_contract",
                    format!(
                        "function {} cannot be expanded in a contract: it has no body",
                        n
                    ),
                    X_FIX,
                ))
            }
        };
        if self.x_busy.contains(n) {
            return Err(terr(
                line,
                col,
                "call_in_contract",
                format!(
                    "function {} cannot be expanded in a contract: it is recursive",
                    n
                ),
                X_FIX,
            ));
        }
        self.x_busy.insert(n.to_string());
        let scope: Scope = f
            .pnames
            .iter()
            .zip(f.params.iter())
            .map(|(p, t)| {
                (
                    p.clone(),
                    Entry {
                        ty: t.clone(),
                        mutable: false,
                        kind: "param",
                    },
                )
            })
            .collect();
        // A memoized template has its own parameter bindings and evaluation context.
        let guards = std::mem::take(&mut self.x_guards);
        let t = self.x_walk(line, col, n, f, &mut raw, scope, HashMap::new());
        self.x_guards = guards;
        let t = t?;
        self.x_busy.remove(n);
        self.x_memo.insert(n.to_string(), t.clone());
        Ok(t)
    }

    /// Type the statements in contract mode and fold them into one expression over the parameters.
    #[allow(clippy::too_many_arguments)]
    fn x_walk(
        &mut self,
        sl: i64,
        sc: i64,
        n: &str,
        f: &FuncInfo,
        stmts: &mut [Stmt],
        scope: Scope,
        env: HashMap<String, Expr>,
    ) -> Res<Expr> {
        let (mut scope, mut env) = (scope, env);
        let mut i = 0;
        loop {
            let (head, rest) = stmts.split_at_mut(i + 1);
            match &mut head[i] {
                Stmt::Let(st) => {
                    if scope.contains_key(&st.name) {
                        return Err(terr(
                            st.line,
                            st.col,
                            "shadow",
                            format!("{} is already defined; shadowing is not allowed", st.name),
                            "use a new name",
                        ));
                    }
                    let ty = GType::from_key(&st.ty);
                    // The expansion describes runtime code. Track the binding for scope
                    // checks, but never evaluate or substitute its proof-only initializer.
                    if st.ghost {
                        scope.insert(
                            st.name.clone(),
                            Entry {
                                ty,
                                mutable: false,
                                kind: "ghost",
                            },
                        );
                        i += 1;
                        continue;
                    }
                    self.expect(&mut st.value, &ty, &scope, true, None)?;
                    let v = x_subst(&st.value, &env);
                    x_sized(sl, sc, n, &v)?;
                    env.insert(st.name.clone(), v);
                    scope.insert(
                        st.name.clone(),
                        Entry {
                            ty,
                            mutable: false,
                            kind: "local",
                        },
                    );
                }
                Stmt::Return(st) => {
                    let v = st
                        .value
                        .as_mut()
                        .expect("x_scan_block: a return has a value");
                    if let Expr::Call(c) = v {
                        if ValueMatch::matches(c) {
                            return self.x_match(sl, sc, n, f, &mut x_return_match(c), scope, env);
                        }
                    }
                    // The synthetic undefined arm of a requires guard is always 1 / 0.
                    let ty = if is_narrow(&f.ret) && x_is_undef(v) {
                        i64t()
                    } else {
                        f.ret.clone()
                    };
                    self.expect(v, &ty, &scope, true, None)?;
                    let r = x_subst(v, &env);
                    x_sized(sl, sc, n, &r)?;
                    return Ok(r);
                }
                Stmt::If(st) => {
                    self.expect(&mut st.cond, &boolt(), &scope, true, Some("a condition"))?;
                    let cond = x_subst(&st.cond, &env);
                    x_sized(sl, sc, n, &cond)?;
                    let t = self.x_walk(sl, sc, n, f, &mut st.then, scope.clone(), env.clone())?;
                    let el = if !st.els.is_empty() {
                        self.x_walk(sl, sc, n, f, &mut st.els, scope.clone(), env.clone())?
                    } else {
                        self.x_walk(sl, sc, n, f, rest, scope.clone(), env.clone())?
                    };
                    // GAPFIX-14b audit A-05: the requires guard of x_guarded (an else that only returns U) is a
                    // choice for bool too, so the run-time check evaluates R once
                    let guard_if = matches!(st.els.as_slice(), [Stmt::Return(r)] if r.value.as_ref().is_some_and(x_is_undef));
                    let j = if f.ret == boolt() && !guard_if {
                        x_join(st.line, st.col, cond, t, el)
                    } else {
                        // LMAPEI-C1: the i64 result of a branching body is the guarded choice of the two arms
                        let mut v = crate::ast::ValueIf::expr(st.line, st.col, cond, t, el);
                        if let Expr::Call(c) = &mut v {
                            c.ty = Some(f.ret.to_key());
                        }
                        v
                    };
                    x_sized(sl, sc, n, &j)?;
                    return Ok(j);
                }
                Stmt::Match(st) => return self.x_match(sl, sc, n, f, st, scope, env),
                _ => unreachable!("x_scan_block admits only let, if, match and return"),
            }
            i += 1;
        }
    }

    /// R-6-2g (GAPFIX-14b S1d): `match e { E::A(x) => { .. return a; } E::B => { .. } }` folds into
    /// `if is_variant(e, E::A) { a[x := variant_field(e, E::A, f0)] } else { .. }`, the last arm the final else;
    /// a payload read sits under its own tag (the value-if arm domain of R-6w-3).
    #[allow(clippy::too_many_arguments)]
    fn x_match(
        &mut self,
        sl: i64,
        sc: i64,
        n: &str,
        f: &FuncInfo,
        st: &mut Match,
        scope: Scope,
        env: HashMap<String, Expr>,
    ) -> Res<Expr> {
        let (line, col) = (st.line, st.col);
        let refuse = |why: &str| {
            terr(
                line,
                col,
                "call_in_contract",
                format!("function {} cannot be expanded in a contract: {}", n, why),
                X_FIX,
            )
        };
        let t = self.expr(&mut st.scrutinee, &scope, true)?;
        if t == GType::option() && f.ret == boolt() {
            let [first, second] = st.arms.as_mut_slice() else {
                return Err(refuse("expected Some and None"));
            };
            let (some, none) = if first.ctor == "Some" {
                (first, second)
            } else {
                (second, first)
            };
            if some.ctor != "Some"
                || some.binders.len() != 1
                || none.ctor != "None"
                || !none.binders.is_empty()
            {
                return Err(refuse("expected Some(value) and None"));
            }
            let observe = |name: &str, ty: &str| {
                Expr::Call(Call {
                    line,
                    col,
                    name: name.into(),
                    args: vec![x_subst(&st.scrutinee, &env)],
                    ty: Some(ty.into()),
                    targs: None,
                    inst: None,
                    old: None,
                    opaque_c: false,
                    ens_c: false,
                })
            };
            let (mut asc, mut aenv) = (scope.clone(), env.clone());
            let b = &some.binders[0];
            if b != "_" {
                if asc.contains_key(b) {
                    return Err(refuse("its payload binder shadows a name"));
                }
                asc.insert(
                    b.clone(),
                    Entry {
                        ty: i64t(),
                        mutable: false,
                        kind: "local",
                    },
                );
                aenv.insert(b.clone(), observe("some_val", "i64"));
            }
            let tag = observe("is_some", "bool");
            let present = self.x_walk(sl, sc, n, f, &mut some.body, asc, aenv)?;
            let absent = self.x_walk(sl, sc, n, f, &mut none.body, scope, env)?;
            let choice = x_join(line, col, tag, present, absent);
            x_sized(sl, sc, n, &choice)?;
            return Ok(choice);
        }
        let Some(TypeDecl::Enum(decl)) = self
            .decls
            .get(&t.name)
            .filter(|_| x_enum(&t, &self.decls))
            .cloned()
        else {
            return Err(refuse("it matches a value that is not a user enum"));
        };
        let scrut = x_subst(&st.scrutinee, &env);
        let mut seen: Vec<String> = Vec::new();
        let mut arms: Vec<(Expr, Expr)> = Vec::new();
        for a in st.arms.iter_mut() {
            let Some(vd) = decl.variants.iter().find(|v| v.name == a.ctor) else {
                return Err(terr(
                    a.line,
                    a.col,
                    "unknown_variant",
                    format!("enum {} has no variant {}", t.name, a.ctor),
                    "",
                ));
            };
            if a.enum_name.as_deref() != Some(t.name.as_str())
                || seen.contains(&a.ctor)
                || a.binders.len() != vd.fields.len()
            {
                return Err(refuse(
                    "its match arms do not name each variant of the enum once with all its fields",
                ));
            }
            seen.push(a.ctor.clone());
            let (mut asc, mut aenv) = (scope.clone(), env.clone());
            for (b, fd) in a.binders.iter().zip(&vd.fields) {
                if b == "_" {
                    continue;
                }
                if asc.contains_key(b) {
                    return Err(terr(
                        a.line,
                        a.col,
                        "shadow",
                        format!("{} is already defined; shadowing is not allowed", b),
                        "use a new name",
                    ));
                }
                let mut vf = Expr::VariantField(VariantField {
                    line: a.line,
                    col: a.col,
                    value: Box::new(scrut.clone()),
                    enum_name: t.name.clone(),
                    variant: a.ctor.clone(),
                    field: fd.name.clone(),
                    ty: None,
                    enum_ty: None,
                });
                let fty = self.expr(&mut vf, &scope, true)?;
                asc.insert(
                    b.clone(),
                    Entry {
                        ty: fty,
                        mutable: false,
                        kind: "local",
                    },
                );
                aenv.insert(b.clone(), vf);
            }
            let mut tag = Expr::IsVariant(IsVariant {
                line: a.line,
                col: a.col,
                value: Box::new(scrut.clone()),
                enum_name: t.name.clone(),
                variant: a.ctor.clone(),
                ty: None,
                enum_ty: None,
            });
            self.expr(&mut tag, &scope, true)?;
            let v = self.x_walk(sl, sc, n, f, &mut a.body, asc, aenv)?;
            arms.push((tag, v));
        }
        if seen.len() != decl.variants.len() {
            return Err(refuse(
                "its match arms do not name each variant of the enum once with all its fields",
            ));
        }
        let (_, mut acc) = arms.pop().expect("a match has an arm");
        while let Some((tag, v)) = arms.pop() {
            acc = if f.ret == boolt() {
                x_join(line, col, tag, v, acc)
            } else {
                let mut j = crate::ast::ValueIf::expr(line, col, tag, v, acc);
                if let Expr::Call(c) = &mut j {
                    c.ty = Some(f.ret.to_key());
                }
                j
            };
            x_sized(sl, sc, n, &acc)?;
        }
        Ok(acc)
    }

    /// R-6g9-10: `vec_push::<ref str>(inout l, v)`, `vec_get::<ref str>(l, i)`, `vec_clear::<ref str>(inout l)` and
    /// `vec_reserve::<ref str>(inout l, n)` on a view list `l`. A pushed element is a read-only view (a `str` place, a
    /// `subview`, a borrowed result or a literal); an element read is a `str` view of the list's provenance.
    fn view_list_call(&mut self, e: &mut Call, scope: &Scope, c: bool) -> Res<GType> {
        let (line, col, n) = (
            e.line,
            e.col,
            if e.name == "pruv_vec_join" {
                "vec_join".to_string()
            } else {
                e.name.clone()
            },
        );
        let bad = |line, col, msg: &str| terr(line, col, "borrow_signature", msg.to_string(), "");
        let sort = crate::foreign::is_vec_sort(&n);
        let record = e.targs.as_deref().and_then(|args| match args {
            [t] if t.name == "@ref" && t.view_base().is_none() && t.args.len() == 1 => {
                Some(t.args[0].clone())
            }
            _ => None,
        });
        if record.is_some()
            && !sort
            && !matches!(n.as_str(), "vec_push" | "vec_get" | "vec_reserve")
        {
            return Err(bad(line, col, "unsupported record view list operation"));
        }
        if !sort
            && !matches!(
                n.as_str(),
                "vec_push"
                    | "vec_get"
                    | "vec_clear"
                    | "vec_reserve"
                    | "vec_pop"
                    | "vec_views_len"
                    | "vec_join"
            )
        {
            return Err(bad(line, col, "a Vec<ref str> supports vec_new, vec_push, vec_get, vec_pop, vec_clear, vec_reserve, vec_join, vec_views_len and len"));
        }
        // L3-VB: the element is a `str` or a `[u8]` view; the type argument names the list's own element
        let bytes = crate::borrowed::view_list_targ(&e.targs) == Some("array_u8");
        let (elem, kind) = if let Some(t) = &record {
            (t.clone(), "record_list")
        } else if bytes {
            (GType::from_key("array_u8"), "view_list_u8")
        } else {
            (strt(), "view_list")
        };
        let want = if sort
            || matches!(
                n.as_str(),
                "vec_reserve" | "vec_push" | "vec_get" | "vec_views_len" | "vec_join"
            ) {
            2
        } else {
            1
        };
        if e.args.len() != want {
            return Err(terr(
                line,
                col,
                "arity",
                format!("{} takes {} argument(s), got {}", n, want, e.args.len()),
                "",
            ));
        }
        let list = GType::new(
            "vec",
            vec![record.clone().unwrap_or_else(|| GType::from_key("string"))],
        );
        e.targs = Some(list.args.clone());
        if n == "vec_views_len" && !c {
            // 4.4k-VS (R-6g9-13): a proof measure, never run
            return Err(terr(
                line,
                col,
                "contract_only",
                "vec_views_len is only allowed in contracts",
                "use a counter in code",
            ));
        }
        if n != "vec_get" && n != "vec_views_len" {
            if c {
                return Err(terr(
                    line,
                    col,
                    "foreign_contract",
                    format!("{} cannot be called in a contract", n),
                    "",
                ));
            }
        }
        let target = match (&mut e.args[0], n.as_str()) {
            (
                Expr::InoutArg(a),
                "vec_sort_by"
                | "vec_sort_by_key"
                | "vec_sort_unstable_by"
                | "vec_sort_unstable_by_key"
                | "vec_push"
                | "vec_clear"
                | "vec_reserve"
                | "vec_pop",
            ) => &mut *a.expr,
            (v @ Expr::Var(_), "vec_get" | "vec_views_len" | "vec_join") => v,
            (v, _) => {
                return Err(bad(
                    v.line(),
                    v.col(),
                    "a view list operation needs the list local itself",
                ))
            }
        };
        let Expr::Var(var) = &*target else {
            return Err(bad(
                target.line(),
                target.col(),
                "a view list operation needs the list local itself",
            ));
        };
        let Some(entry) = scope
            .get(&var.name)
            .filter(|entry| entry.kind == kind && entry.ty == list)
        else {
            return Err(bad(
                var.line,
                var.col,
                "vec_*::<ref T> needs a local declared Vec<ref T> of the same T",
            ));
        };
        if (sort
            || matches!(
                n.as_str(),
                "vec_push" | "vec_pop" | "vec_clear" | "vec_reserve"
            ))
            && !entry.mutable
        {
            return Err(terr(
                var.line,
                var.col,
                "immutable",
                format!("cannot pass immutable {} as inout", var.name),
                "",
            ));
        }
        set_ty(target, &list);
        if let Expr::InoutArg(a) = &mut e.args[0] {
            a.ty = Some(list.to_key());
        }
        if c && n == "vec_get" {
            return Err(terr(
                line,
                col,
                "foreign_contract",
                "vec_get cannot be called in a contract",
                "",
            ));
        }
        if n == "vec_views_len" {
            // 4.4k-VS (R-6g9-13): the sum of the lengths of the first k views
            self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
            e.ty = Some(i64t().to_key());
            return Ok(i64t());
        }
        if n == "vec_join" {
            // LG6-VJ (R-6g9-16): `vec_join::<ref T>(parts, sep)` copies the views with `sep` between them into one
            // new owned value (hand `parts.join(sep)`): a `String` for `str` views, a `[u8]` for `[u8]` views
            self.string_place_view_value(&mut e.args[1], &elem, scope, c)?;
            self.used_effects.insert("alloc".to_string());
            let r = if bytes {
                GType::from_key("array_u8")
            } else {
                GType::from_key("string")
            };
            e.ty = Some(r.to_key());
            return Ok(r);
        }
        if n == "vec_pop" {
            // L3-VP: `vec_pop::<ref T>(inout parts)` drops the last view (hand `parts.pop();`); `len(parts) >= 1`
            // is the obligation, checked by the verifier
            e.ty = Some(unitt().to_key());
            return Ok(unitt());
        }
        let cf = catalog_fn(&n).ok_or_else(|| bad(line, col, "unknown view list operation"))?;
        if let Some(m) = self.instantiate(
            line,
            col,
            &format!("function {}", n),
            &fn_owner(&n),
            &cf.tparams,
            &e.targs.clone(),
        )? {
            e.inst = Some(inst_of(fn_owner(&n), e.targs.as_deref().unwrap_or(&[]), &m));
        }
        if sort {
            if self.statement_call != Some(e as *const Call as usize)
                || !matches!(e.args[1], Expr::Var(_))
            {
                return Err(bad(
                    line,
                    col,
                    "sort a view list in a statement with a named read callback",
                ));
            }
            self.check_sort_callback(&mut e.args[1], &elem, n.ends_with("_by_key"), scope)?;
            e.ty = Some(unitt().to_key());
            return Ok(unitt());
        }
        if record.is_some() && n == "vec_push" {
            if !matches!(&e.args[1], Expr::Call(get) if get.name == "vec_get" && !self.funcs.contains_key("vec_get")
                && get.args.first().and_then(place_root).is_some_and(|r| scope.get(r).is_some_and(|b| b.kind == "param"
                    || self.borrowed_result && b.kind == "ref_local" && self.arm_binders.contains(r) && b.ty.name == "vec")))
            {
                return Err(bad(
                    line,
                    col,
                    "a record view must borrow a vector element of a read parameter",
                ));
            }
        }
        if n == "vec_clear" || n == "vec_reserve" {
            if n == "vec_reserve" {
                self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
                self.used_effects.insert("alloc".to_string());
            }
            e.ty = Some(unitt().to_key());
            return Ok(unitt());
        }
        if n == "vec_push" {
            self.string_place_view_value(&mut e.args[1], &elem, scope, c)?;
            self.used_effects.insert("alloc".to_string());
            e.ty = Some(unitt().to_key());
            return Ok(unitt());
        }
        self.expect_index(&mut e.args[1], scope, c)?;
        e.ty = Some(elem.to_key());
        Ok(elem)
    }

    fn const_call_args(
        &mut self,
        call: &Call,
        f: &FuncInfo,
        scope: &Scope,
        contract: bool,
    ) -> Res<Vec<GType>> {
        let written = call.targs.as_deref().unwrap_or(&[]);
        let error = |code, message| terr(call.line, call.col, code, message, "");
        // L-gaps 25: with every argument written, the explicit const arguments still seed the slots, so a
        // fixed-array argument of another length is a fixed_array_length conflict (R-6t-5)
        let full = written.len() == f.tparams.len();
        if !full {
            let type_count = f.tparams.iter().filter(|p| p.const_limit.is_none()).count();
            if written.len() != type_count || written.iter().any(GType::is_const_arg) {
                return Err(error("type_arity", "write all type arguments explicitly and either supply or infer the const arguments"));
            }
        }
        let owner = fn_owner(&call.name);
        let mut inferred: Vec<Option<GType>> = if full {
            // only a literal length seeds a slot; any other written argument is left to the const_type check
            written
                .iter()
                .zip(&f.tparams)
                .map(|(w, p)| (p.const_limit.is_some() && w.is_const_arg()).then(|| w.clone()))
                .collect()
        } else {
            vec![None; f.tparams.len()]
        };
        for (arg, param) in call.args.iter().zip(&f.params) {
            let Some((_, len)) = param.fixed_shape() else {
                continue;
            };
            if len.owner.as_deref() != Some(&owner) {
                continue;
            }
            let arg = match arg {
                Expr::InoutArg(arg) => arg.expr.as_ref(),
                other => other,
            };
            let actual = match arg {
                Expr::Call(lit) if is_array_lit(&lit.name) => Some(array_lit_length(lit)),
                Expr::Var(v) => scope
                    .get(&v.name)
                    .and_then(|t| t.ty.fixed_shape().map(|(_, n)| n)),
                _ => self
                    .expr(&mut arg.clone(), scope, contract)?
                    .fixed_shape()
                    .map(|(_, n)| n),
            };
            if let Some(actual) = actual {
                let slot = &mut inferred[len.index];
                if slot.as_ref().is_some_and(|previous| *previous != actual) {
                    return Err(error(
                        "fixed_array_length",
                        "fixed-array arguments infer conflicting lengths",
                    ));
                }
                *slot = Some(actual);
            }
        }
        if full {
            return Ok(written.to_vec());
        }
        let mut types = written.iter().cloned();
        f.tparams.iter().zip(inferred).map(|(p, n)| {
            if p.const_limit.is_some() {
                n.ok_or_else(|| error("type_arity", "a const length missing from the fixed-array arguments must be explicit"))
            } else {
                Ok(types.next().unwrap())
            }
        }).collect()
    }

    fn call(&mut self, e: &mut Call, scope: &Scope, c: bool, want_deque: bool) -> Res<GType> {
        if let Some(args) = &e.targs {
            self.reject_handle_args(e.line, e.col, args)?;
        }
        if e.name == CONST_VALUE {
            return Ok(i64t());
        }
        if is_array_lit(&e.name) {
            return self.array_lit(e, None, scope, c);
        }
        let n = e.name.clone();
        if let Some(names) = self.nominal_slices.get(&self.cur_name) {
            // A slice lends elements, never the right to replace the vector
            // header. This also covers method calls after desugaring.
            for (i, arg) in e.args.iter().enumerate() {
                if let Expr::InoutArg(a) = arg {
                    if matches!(&*a.expr, Expr::Var(v) if names.contains(&v.name))
                        && !(i == 0 && n == "vec_at_mut" && !self.funcs.contains_key(&n))
                        && !self
                            .funcs
                            .get(&n)
                            .and_then(|f| f.pnames.get(i))
                            .is_some_and(|p| {
                                self.nominal_slices.get(&n).is_some_and(|xs| xs.contains(p))
                            })
                    {
                        return Err(terr(
                            a.line,
                            a.col,
                            "inout_argument",
                            "a borrowed slice cannot supply a mutable Vec",
                            "use vec_at_mut to edit an element",
                        ));
                    }
                }
            }
            // Text arguments are classified as places before their types are checked.
            if !c {
                for arg in &mut e.args {
                    if let Expr::FieldAccess(field) = arg {
                        self.slice_index(&mut field.base, scope);
                    }
                }
            }
            if let Some(callee) = self.funcs.get(&n) {
                for (arg, param) in e.args.iter().zip(&callee.pnames) {
                    if matches!(arg, Expr::Var(v) if names.contains(&v.name))
                        && !self
                            .nominal_slices
                            .get(&n)
                            .is_some_and(|xs| xs.contains(param))
                    {
                        return Err(terr(
                            arg.line(),
                            arg.col(),
                            "type_mismatch",
                            "a borrowed slice cannot supply a Vec parameter",
                            "declare the parameter as a slice",
                        ));
                    }
                }
            }
        }
        let mut targs = e.targs.clone();
        let key_table = crate::borrowed::key_call(e) && !self.funcs.contains_key(&n);
        if key_table {
            let key = &mut targs.as_mut().unwrap()[0];
            *key = GType::from_key(crate::borrowed::table_key(key).unwrap());
        }
        let (line, col) = (e.line, e.col);
        let alen = e.args.len();
        let arity = |k: usize| -> Res<()> {
            if alen != k {
                return Err(terr(
                    line,
                    col,
                    "arity",
                    format!("{} takes {} argument(s), got {}", n, k, alen),
                    "",
                ));
            }
            Ok(())
        };
        if crate::closures::iter_consumer(&n) {
            if c {
                return Err(terr(
                    line,
                    col,
                    "contract_call",
                    "iterator consumers are code expressions",
                    "",
                ));
            }
            if place_root(&e.args[0]).is_none() {
                return Err(terr(
                    line,
                    col,
                    "for_iterable",
                    "an iterator receiver must be a slice or Vec place",
                    "",
                ));
            }
            if matches!(&e.args[0], Expr::Var(v) if scope.get(&v.name).is_some_and(|b| matches!(b.kind, "view_list" | "view_list_u8")))
            {
                return Err(terr(
                    line,
                    col,
                    "for_iterable",
                    "expected an ordinary slice or Vec",
                    "",
                ));
            }
            let container = self.expr(&mut e.args[0], scope, false)?;
            let elem = container
                .array_elem()
                .or_else(|| (container.name == "vec").then(|| container.args[0].clone()))
                .ok_or_else(|| terr(line, col, "for_iterable", "expected a slice or Vec", ""))?;
            let literal_error = || {
                terr(
                    line,
                    col,
                    "closure_kind",
                    "expected a read predicate over the iterator element",
                    "",
                )
            };
            let Expr::Call(lit) = &mut e.args[1] else {
                return Err(literal_error());
            };
            let f = self
                .funcs
                .get(&lit.name)
                .filter(|_| is_sort_literal(&lit.name))
                .ok_or_else(literal_error)?
                .clone();
            let Some((param, captures)) = f.params.split_last() else {
                return Err(literal_error());
            };
            let supported = crate::intwidth::of(&elem.name).is_some()
                || matches!(elem.name.as_str(), "string" | "bool" | "f64");
            let compatible = param == &elem && elem.name != "string"
                || elem.name == "string" && param == &strt()
                || matches!(elem.name.as_str(), "u8" | "u16") && param == &i64t();
            if !supported || !compatible || f.ret != boolt() || captures.len() != lit.args.len() {
                return Err(literal_error());
            }
            for (arg, ty) in lit.args.iter_mut().zip(captures) {
                if self.invariant_owner(&ty.to_key()).is_some() {
                    return Err(terr(
                        line,
                        col,
                        "callback_contract",
                        "the iterator predicate cannot capture an invariant-bearing value",
                        "",
                    ));
                }
                self.expect(arg, ty, scope, false, None)?;
            }
            return Ok(if n == "pruv_iter_position" {
                mk_option(GType::from_key("usize"))
            } else {
                boolt()
            });
        }
        if n != "f64_sat" && !self.funcs.contains_key(&n) && (crate::borrowed::is_view_list_targ(&targs)
            || n.starts_with("vec_") && matches!(targs.as_deref(), Some([arg]) if arg.name == "@ref")
                && e.args.first().is_some_and(|a| {
                    let first = if let Expr::InoutArg(p) = a { &*p.expr } else { a };
                    matches!(first, Expr::Var(v) if scope.get(&v.name).is_some_and(|b| b.kind == "record_list"))
                })) {
            return self.view_list_call(e, scope, c);
        }
        if matches!(n.as_str(), "swap" | "replace")
            && !self.funcs.contains_key(&n)
            && matches!(e.args.first(), Some(Expr::InoutArg(_)))
        {
            return self.mem_call(e, scope, c);
        }
        if matches!(n.as_str(), "vec_join" | "pruv_vec_join" | "vec_views_len")
            && !self.funcs.contains_key(&n)
        {
            arity(2)?;
            if targs.as_ref().is_some_and(|ts| !matches!(ts.as_slice(), [t] if matches!(t.name.as_str(), "string" | "String"))) {
                return Err(terr(line, col, "type_mismatch", "expected a String element type", ""));
            }
            self.expect(
                &mut e.args[0],
                &GType::from_key("vec<string>"),
                scope,
                c,
                None,
            )?;
            if !matches!(&e.args[0], Expr::Var(v) if scope.get(&v.name).is_some_and(|b| b.kind != "view_list" && b.kind != "view_list_u8"))
            {
                return Err(terr(
                    line,
                    col,
                    "borrow_signature",
                    "the string list must be a Vec<String> binding",
                    "",
                ));
            }
            if n == "vec_views_len" {
                if !c {
                    return Err(terr(
                        line,
                        col,
                        "contract_only",
                        "vec_views_len is only allowed in contracts",
                        "",
                    ));
                }
                self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
                return Ok(i64t());
            }
            if c {
                return Err(terr(
                    line,
                    col,
                    "foreign_contract",
                    "vec_join cannot be called in a contract",
                    "",
                ));
            }
            self.string_place_view_value(&mut e.args[1], &strt(), scope, c)?;
            self.used_effects.insert("alloc".into());
            return Ok(GType::from_key("string"));
        }
        if n.starts_with("vec_") && !self.funcs.contains_key(&n) {
            // R-6g9-10: a local view list cannot use an owned operation. Passing it to a program's own
            // `vec_*` function is an argument escape (R-6g9-16), handled with other arguments.
            let list = e.args.first().map(|a| match a {
                Expr::InoutArg(x) => &*x.expr,
                a => a,
            });
            if let Some(Expr::Var(v)) = list {
                if let Some(entry) = scope.get(&v.name).filter(|entry| {
                    matches!(entry.kind, "view_list" | "view_list_u8" | "record_list")
                }) {
                    if entry.kind == "record_list" {
                        return Err(terr(
                            v.line,
                            v.col,
                            "borrow_signature",
                            "use the matching borrowed vector operation",
                            "",
                        ));
                    }
                    let t = if entry.kind == "view_list_u8" {
                        "ref [u8]"
                    } else {
                        "ref str"
                    };
                    return Err(terr(
                        v.line,
                        v.col,
                        "borrow_signature",
                        format!("{} is a Vec<{}>: use {}::<{}>", v.name, t, n, t),
                        "",
                    ));
                }
            }
        }
        if intwidth::PENDING_INTS.contains(&n.as_str()) && !self.funcs.contains_key(&n) {
            return Err(small_int_unsupported(
                line,
                col,
                format!("{} casts are not available yet", n),
                "use a scalar integer type",
            ));
        }
        if let Some(target) = intwidth::of(&n) {
            arity(1)?;
            if targs.is_some() {
                return Err(terr(
                    line,
                    col,
                    "type_arity",
                    "integer casts take no type arguments",
                    "",
                ));
            }
            let arg = &mut e.args[0];
            let source = if target.name == "usize" && self.builtin_len(arg) {
                self.expect(arg, &GType::from_key("usize"), scope, c, None)?
            } else {
                self.expr(arg, scope, c)?
            };
            if is_f64(&source) {
                if target.is_char() {
                    return Err(terr(
                        line,
                        col,
                        "type_mismatch",
                        "no conversion from f64 to char",
                        "",
                    ));
                }
                if c {
                    return Err(terr(
                        line,
                        col,
                        "cast_range",
                        format!("{}(f) of an f64 is unsupported in contracts", target.name),
                        "compare the f64 itself, or convert before the contract expression",
                    ));
                }
                return Ok(GType::new(target.name, Vec::new()));
            }
            let width = source.int_width().ok_or_else(|| {
                terr(
                    arg.line(),
                    arg.col(),
                    if target.is_char() {
                        "char_cast"
                    } else {
                        "type_mismatch"
                    },
                    format!("expected a scalar integer, found {}", tn(&source)),
                    "",
                )
            })?;
            // P7 (R-6t-2): `char` converts to the widths that hold every char and from `u8`/`u32` only
            if (target.is_char() && !width.is_char() && !matches!(width.name, "u8" | "u32"))
                || (width.is_char() && !target.is_char() && !width.fits_in(target))
            {
                return Err(terr(
                    line,
                    col,
                    "char_cast",
                    format!("no conversion from {} to {}", width.name, target.name),
                    "convert a char through u32: u32(c) and char(x) with x: u32 (or u8)",
                ));
            }
            // P3: 64-bit pairs (i64/isize/u64/usize) have no common wider type, so a contract may convert between them;
            // contracts compute on unbounded integers, so the cast keeps the value (SPEC R-6p-5).
            // R-6p-5f (GAPFIX-14b S1f): a narrowing cast in a contract keeps the value too; its domain is the target
            // range (verify/contract_domain), so `sep(u8(s[k]))` reaches a u8 helper without an i64 twin. A `char`
            // target has a hole (the surrogates), not a range, so it stays refused.
            if c && target.is_char() && !width.fits_in(target) {
                return Err(terr(
                    line,
                    col,
                    "cast_range",
                    format!(
                        "narrowing from {} to {} is unsupported in contracts",
                        width.name, target.name
                    ),
                    "widen the other value or do the conversion before the contract expression",
                ));
            }
            return Ok(GType::new(target.name, Vec::new()));
        }
        if let Some(t) = self.f64_builtin(e, scope, c)? {
            return Ok(t);
        }
        if matches!(n.as_str(), "subview" | "string_trim_char" | "string_trim") {
            return Err(Self::view_context(e));
        }
        for arg in &e.args {
            let arg = match arg {
                Expr::InoutArg(a) => a.expr.as_ref(),
                _ if self.funcs.contains_key(&n) => continue,
                _ => arg,
            };
            if let Expr::Call(x) = arg {
                if x.name == "subview" {
                    if key_table
                        && e.args.get(1).is_some_and(|k| std::ptr::eq(k, arg))
                        && (matches!(n.as_str(), "map_insert" | "set_insert")
                            || matches!(n.as_str(), "map_get" | "map_contains" | "set_contains")
                                && targs.as_ref().unwrap()[0] == GType::array_u8())
                    {
                        continue;
                    }
                    if matches!(
                        n.as_str(),
                        "string_lowercase"
                            | "string_nfc"
                            | "string_replace"
                            | "string_contains_text"
                            | "string_contains_char"
                    ) && !c
                        && !self.in_view
                    {
                        continue;
                    }
                    if !c
                        && !self.in_view
                        && (matches!(
                            n.as_str(),
                            "pruv_find" | "pruv_starts_with" | "pruv_ends_with"
                        ) || std::ptr::eq(arg, &e.args[0])
                            && matches!(
                                n.as_str(),
                                "len"
                                    | "is_char_boundary"
                                    | "floor_char_boundary"
                                    | "find_byte"
                                    | "pruv_lines_count"
                                    | "pruv_utf16_count"
                                    | "pruv_chars_count"
                                    | "pruv_matches_count"
                                    | "pruv_rfind_char"
                            ))
                    {
                        continue;
                    }
                    // LG8: copy(subview(a, lo, hi))
                    if n == "copy"
                        && alen == 1
                        && !c
                        && !self.in_view
                        && !self.funcs.contains_key(&n)
                    {
                        continue;
                    }
                    if matches!(n.as_str(), "str_bytes" | "str_from_utf8_view") && alen == 1 {
                        continue; // The str source is checked in a view position.
                    }
                    // LB7 (R-6g6-3): string_push_str(move s, subview(t, lo, hi)), string_from(subview(t, lo, hi))
                    if is_text_view_op(&n)
                        && std::ptr::eq(arg, e.args.last().unwrap())
                        && !c
                        && !self.in_view
                        && !self.funcs.contains_key(&n)
                    {
                        continue;
                    }
                    // R-6g6-3a (LMAPCA-G1): string_eq(subview(s, lo, hi), t), either side
                    if matches!(n.as_str(), "string_eq" | "str_cmp")
                        && !self.in_view
                        && !self.funcs.contains_key(&n)
                    {
                        continue;
                    }
                    return Err(Self::view_context(x));
                }
            }
        }
        let is_builtin = matches!(
            n.as_str(),
            "len"
                | "alloc"
                | "copy"
                | "print"
                | "is_char_boundary"
                | "substr"
                | "utf8_valid"
                | "utf8_valid_span"
                | "sha256"
                | "str_from_utf8_view"
                | "str_from_utf8"
                | "truncate"
                | "eq_range"
                | "find_byte"
                | "floor_char_boundary"
                | "resize"
                | "copy_range"
                | "copy_within"
                | "arr_reserve"
                | "arr_push"
                | "arr_append"
                | "arr_truncate"
                | "arr_sort"
                | "arr_binary_search"
                | "subview"
                | "str_into_bytes"
                | "str_bytes"
                | "div_euclid"
                | "rem_euclid"
                | "trailing_zeros"
        ) || is_bit_builtin(&n)
            || is_word_builtin(&n);
        // Diagnose old(v) on a read vector even in a program without inout. An ordinary
        // function named old in such a program still takes precedence (G5 A0).
        let is_old = n == "old"
            && !self.funcs.contains_key(&n)
            && (self.uses_inout
                || matches!(e.args.first(), Some(Expr::Var(v))
                if scope.get(&v.name).is_some_and(|entry| entry.ty.is_vector())));
        if targs.is_some()
            && n != "load_le"
            && !self.funcs.contains_key(&n)
            && (is_builtin || contract_only(&n).is_some() || is_old)
        {
            return Err(terr(
                line,
                col,
                "type_arity",
                format!("builtin {} takes no type arguments", n),
                "remove the `::<...>`",
            ));
        }
        if is_old {
            return self.old_call(e, scope);
        }
        match n.as_str() {
            "len" => {
                arity(1)?;
                // GAPFIX15-1 (LMAPVO-G4): `len("lit")` is a compile-time constant; the literal is read in place
                if !c && matches!(e.args[0], Expr::StrLit(_)) {
                    self.static_lit = true;
                }
                // LG7-5 (R-6e-22b): `len(vec_get::<Vec<T>>(v, i))` reads the row in place (hand `rows[i].len()`)
                let row = matches!(&e.args[0], Expr::Call(x) if x.name == "vec_get" && !self.funcs.contains_key("vec_get")
                    && x.targs.as_deref().is_some_and(|t| matches!(t, [r] if nested_row(r))));
                let ty = if row {
                    self.read_expr(&mut e.args[0], scope, c, &["vec_get"])?
                } else {
                    self.scalar_text_arg(&mut e.args[0], scope, c)?
                };
                if ty.is_fixed() {
                    return Ok(i64t()); // P7-1: len(a) is N
                }
                self.check_array_type(&e.args[0], true, ty)?;
                return Ok(i64t());
            }
            "str_into_bytes" => {
                arity(1)?;
                let arg = &mut e.args[0];
                if !matches!(arg, Expr::Move(_)) {
                    return Err(terr(
                        arg.line(),
                        arg.col(),
                        "foreign_move",
                        "str_into_bytes needs an owned str passed with move",
                        "write move before the owned str binding",
                    ));
                }
                self.expect(arg, &strt(), scope, c, None)?;
                return Ok(GType::array_u8());
            }
            "str_bytes" => {
                arity(1)?;
                let arg = &mut e.args[0];
                if matches!(arg, Expr::StrLit(_))
                    || matches!(arg, Expr::Call(x) if x.name == "subview")
                {
                    self.view_value(arg, &strt(), scope, c)?;
                } else {
                    let source = self.text_expr(arg, scope, c)?;
                    self.check_expected_type(arg, &strt(), None, source)?;
                }
                return Ok(GType::array_u8());
            }
            "alloc" => {
                let want = self.alloc_want.take();
                if c {
                    return Err(terr(
                        line,
                        col,
                        "effect_in_contract",
                        "alloc not allowed in contracts",
                        "",
                    ));
                }
                arity(2)?;
                let count = self.expect_index(&mut e.args[0], scope, false)?;
                if count != i64t() && count.name != "usize" {
                    return Err(terr(
                        line,
                        col,
                        "type_mismatch",
                        "alloc length requires i64 or usize",
                        "",
                    ));
                }
                // G2 A5: the fill value is bool when the hinted type is [bool]; G3: T when it is [T]
                let vwant = match &want {
                    Some(h) => elem_type(h),
                    None => i64t(),
                };
                self.expect(&mut e.args[1], &vwant, scope, c, None)?;
                self.used_effects.insert("alloc".to_string());
                return Ok(want.unwrap_or_else(GType::array));
            }
            "copy" => {
                if c {
                    return Err(terr(
                        line,
                        col,
                        "effect_in_contract",
                        "copy not allowed in contracts",
                        "",
                    ));
                }
                arity(1)?;
                let at = match &mut e.args[0] {
                    Expr::Call(x) if x.name == "subview" => self.copy_subview_arg(x, scope, c)?, // LG8
                    _ => {
                        let t = self.expr(&mut e.args[0], scope, c)?;
                        match t.fixed_parts().and_then(|(el, _)| GType::array_of(el)) {
                            // SD-LANG-3 (R-6t-4e): copy of a fixed array is an owned [T]; SD-LANG-4: the
                            // argument may also be a call with a fixed result (`copy(fmt(x))`)
                            Some(a) => a,
                            None => self.check_array_type(&e.args[0], false, t)?,
                        }
                    }
                };
                self.used_effects.insert("alloc".to_string());
                return Ok(at);
            }
            // the first m elements of an array as a new array (moves the array at its last use)
            "truncate" => {
                if c {
                    return Err(terr(
                        line,
                        col,
                        "effect_in_contract",
                        "truncate not allowed in contracts",
                        "",
                    ));
                }
                arity(2)?;
                let at = self.expect_array(&mut e.args[0], scope, c, false)?;
                if at == strt() {
                    let (l0, c0) = (e.args[0].line(), e.args[0].col());
                    return Err(terr(
                        l0,
                        c0,
                        "type_mismatch",
                        "truncate takes an array, found str",
                        "use substr(s, 0, m) for a str",
                    ));
                }
                self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
                self.used_effects.insert("alloc".to_string());
                return Ok(at);
            }
            // P05G: a copy of a grown to length n, the new tail set to v (no prefix loop, one allocation)
            "resize" => {
                if c {
                    return Err(terr(
                        line,
                        col,
                        "effect_in_contract",
                        "resize not allowed in contracts",
                        "",
                    ));
                }
                arity(3)?;
                let at = self.expect_array(&mut e.args[0], scope, c, false)?;
                let (l0, c0) = (e.args[0].line(), e.args[0].col());
                if at == strt() {
                    return Err(terr(
                        l0,
                        c0,
                        "type_mismatch",
                        "resize takes an array, found str",
                        "build a String with push for a str",
                    ));
                }
                if !at.args.is_empty() {
                    return Err(terr(
                        l0,
                        c0,
                        "type_mismatch",
                        format!(
                            "resize takes [i64], [u8], [u16] or [bool], found {}",
                            tn(&at)
                        ),
                        "use alloc and a copy loop for other element types",
                    ));
                }
                self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
                self.expect(&mut e.args[2], &elem_type(&at), scope, c, None)?;
                self.used_effects.insert("alloc".to_string());
                return Ok(at);
            }
            // R-6q-6 (SD-LANG-6): the hidden reads of a lowered `for c in s.chars()` (a user name cannot start with
            // `pruv_`): the character at byte offset i and its UTF-8 width
            name if name.starts_with("pruv_unicode_") => {
                let at = name == "pruv_unicode_lower_at";
                arity(if at { 2 } else { 1 })?;
                if c {
                    return Err(terr(
                        line,
                        col,
                        "contract_call",
                        "Unicode methods are code expressions",
                        "",
                    ));
                }
                let scalar = GType::from_key("char");
                self.expect(&mut e.args[0], &scalar, scope, false, None)?;
                if at {
                    self.expect(&mut e.args[1], &i64t(), scope, false, None)?;
                    return Ok(scalar);
                }
                if matches!(name, "pruv_unicode_len_utf8" | "pruv_unicode_len_utf16") {
                    return Ok(GType::from_key("usize"));
                }
                return Ok(if name == "pruv_unicode_lower_count" {
                    i64t()
                } else {
                    boolt()
                });
            }
            "min" | "max" | "pruv_int_min" | "pruv_int_max" if !self.funcs.contains_key(&n) => {
                arity(2)?;
                let op = if n.ends_with("max") { "max" } else { "min" };
                if c {
                    return Err(terr(
                        line,
                        col,
                        "contract_call",
                        format!("integer {op} is a code expression"),
                        "",
                    ));
                }
                if targs.is_some() {
                    return Err(terr(
                        line,
                        col,
                        "type_arity",
                        format!("{op} takes no type arguments"),
                        "",
                    ));
                }
                let first = usize::from(bare_lit(&e.args[0]) && !bare_lit(&e.args[1]));
                let ty = self.expr(&mut e.args[first], scope, false)?;
                if !ty.int_width().is_some_and(|w| !w.is_char()) {
                    return Err(terr(
                        line,
                        col,
                        "type_mismatch",
                        format!("{op} takes two integers of the same type"),
                        "",
                    ));
                }
                self.expect(&mut e.args[1 - first], &ty, scope, false, None)?;
                e.name = format!("pruv_int_{op}");
                return Ok(ty);
            }
            "pruv_div_ceil" => {
                arity(2)?;
                if c {
                    return Err(terr(
                        line,
                        col,
                        "contract_call",
                        "div_ceil is a code expression",
                        "",
                    ));
                }
                let ty = self.expr(&mut e.args[0], scope, false)?;
                if !ty.int_width().is_some_and(|w| !w.signed && !w.is_char()) {
                    return Err(terr(
                        line,
                        col,
                        "type_mismatch",
                        "div_ceil requires unsigned integers",
                        "",
                    ));
                }
                self.expect(&mut e.args[1], &ty, scope, false, None)?;
                return Ok(ty);
            }
            "pruv_slice_sum" | "pruv_slice_count" => {
                arity(1)?;
                if c {
                    return Err(terr(
                        line,
                        col,
                        "contract_call",
                        "iterator reductions are code expressions",
                        "",
                    ));
                }
                let recv = self.expr(&mut e.args[0], scope, false)?;
                let ty = recv.view_base().unwrap_or(&recv);
                if n == "pruv_slice_count"
                    && ty.name == "vec"
                    && matches!(ty.args.as_slice(), [el] if el.name == "usize")
                    && matches!(&e.args[0], Expr::Var(v) if self.nominal_slices.get(&self.cur_name).is_some_and(|xs| xs.contains(&v.name)))
                {
                    // Use the vector descriptor's length for normalized [usize] slices.
                    e.name = "len".into();
                    return Ok(GType::from_key("usize"));
                }
                if ty.array_elem().is_none()
                    || ty.fixed_parts().is_some()
                    || (n == "pruv_slice_sum" && *ty != GType::array())
                {
                    return Err(terr(
                        line,
                        col,
                        "for_iterable",
                        "expected a slice (an i64 slice for sum)",
                        "",
                    ));
                }
                return Ok(if n == "pruv_slice_sum" {
                    i64t()
                } else {
                    GType::from_key("usize")
                });
            }
            "pruv_find" | "pruv_starts_with" | "pruv_ends_with" => {
                arity(2)?;
                if c && n == "pruv_find" {
                    return Err(terr(
                        line,
                        col,
                        "contract_call",
                        "find is a code expression",
                        "",
                    ));
                }
                for operand in &mut e.args {
                    if !c && matches!(operand, Expr::StrLit(_)) {
                        self.static_lit = true;
                    }
                    let ty = self.scalar_text_arg(operand, scope, c)?;
                    let base = ty.view_base().unwrap_or(&ty);
                    if *base != strt() && !base.is_owned_text() {
                        return Err(terr(
                            line,
                            col,
                            "type_mismatch",
                            "expected a text operand",
                            "",
                        ));
                    }
                }
                return Ok(if n == "pruv_find" {
                    GType::from_key("option<usize>")
                } else {
                    boolt()
                });
            }
            "pruv_lines_count" | "pruv_utf16_count" | "pruv_chars_count" | "pruv_matches_count"
            | "pruv_rfind_char" => {
                let pattern = matches!(n.as_str(), "pruv_matches_count" | "pruv_rfind_char");
                arity(if pattern { 2 } else { 1 })?;
                if c {
                    return Err(terr(
                        line,
                        col,
                        "contract_call",
                        "text iterator consumers are code expressions",
                        "",
                    ));
                }
                if matches!(&e.args[0], Expr::StrLit(_)) {
                    self.static_lit = true;
                }
                let ty = self.scalar_text_arg(&mut e.args[0], scope, c)?;
                let base = ty.view_base().unwrap_or(&ty);
                if *base != strt() && !base.is_owned_text() {
                    return Err(terr(
                        line,
                        col,
                        "type_mismatch",
                        "expected a text receiver",
                        "",
                    ));
                }
                if pattern {
                    self.expect(&mut e.args[1], &GType::from_key("char"), scope, c, None)?;
                }
                if n == "pruv_chars_count" {
                    return Ok(i64t());
                }
                return Ok(GType::from_key(if n == "pruv_rfind_char" {
                    "option<usize>"
                } else {
                    "usize"
                }));
            }
            name if name.starts_with("pruv_split_") => {
                let text = self.text_expr(&mut e.args[0], scope, c)?;
                if name.ends_with("_byte") {
                    if text != GType::array_u8() {
                        return Err(terr(
                            line,
                            col,
                            "for_iterable",
                            "split_byte iterates a [u8] place",
                            "",
                        ));
                    }
                } else if text != strt() && !text.is_owned_text() {
                    return Err(terr(
                        line,
                        col,
                        "for_iterable",
                        "split iterates a str or String place",
                        "",
                    ));
                }
                for (index, operand) in e.args[1..].iter_mut().enumerate() {
                    let ty = self.expr(operand, scope, c)?;
                    if index == 1
                        && name.ends_with("_ref")
                        && !ty.fixed_parts().is_some_and(|(e, _)| e.name == "char")
                    {
                        return Err(terr(
                            line,
                            col,
                            "type_mismatch",
                            "a borrowed split pattern must be a char array",
                            "",
                        ));
                    }
                }
                return Ok(i64t());
            }
            "pruv_str_char" | "pruv_str_char_width" => {
                arity(2)?;
                let t = self.text_expr(&mut e.args[0], scope, c)?;
                let base = t.view_base().cloned().unwrap_or(t);
                if base != strt() && !base.is_owned_text() {
                    return Err(terr(
                        line,
                        col,
                        "type_mismatch",
                        format!("expected str, found {}", tn(&base)),
                        "",
                    ));
                }
                self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
                return Ok(if n == "pruv_str_char" {
                    GType::new("char", Vec::new())
                } else {
                    i64t()
                });
            }
            // R-6q-6c (SD-LANG-30): the hidden reads of a lowered `for u in s.encode_utf16()`: the next unit
            // (`pruv_str_utf16(s, k, h, l)`, the pending low surrogate `l` when `h == 1`) and the low surrogate of
            // the character at `k` (0 for a BMP character)
            "pruv_str_utf16" | "pruv_str_utf16_low" => {
                arity(if n == "pruv_str_utf16" { 4 } else { 2 })?;
                let t = self.text_expr(&mut e.args[0], scope, c)?;
                let base = t.view_base().cloned().unwrap_or(t);
                if base != strt() && !base.is_owned_text() {
                    return Err(terr(
                        line,
                        col,
                        "type_mismatch",
                        format!("expected str, found {}", tn(&base)),
                        "",
                    ));
                }
                for a in e.args.iter_mut().skip(1) {
                    self.expect(a, &i64t(), scope, c, None)?;
                }
                return Ok(if n == "pruv_str_utf16" {
                    GType::new("u16", Vec::new())
                } else {
                    i64t()
                });
            }
            "is_char_boundary" => {
                arity(2)?;
                // SD-LANG-16 (R-6g8-2d): a String is read like its str (the boundary `string_truncate` needs)
                let sty = self.scalar_text_arg(&mut e.args[0], scope, c)?;
                if sty != strt() && !sty.is_owned_text() {
                    return Err(terr(
                        e.args[0].line(),
                        e.args[0].col(),
                        "type_mismatch",
                        format!("expected str, found {}", tn(&sty)),
                        "",
                    ));
                }
                self.text_position(&mut e.args[1], scope, c)?;
                return Ok(boolt());
            }
            // P2: pure i64 bit operation, allowed in code and contracts
            _ if is_bit_builtin(&n) => {
                arity(2)?;
                self.expect(&mut e.args[0], &i64t(), scope, c, None)?;
                self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
                return Ok(i64t());
            }
            // R-6p-5c (SD-LANG-1): Euclidean division of i64 values, code only, needs divisor != 0 and not i64::MIN / -1
            // R-6-2e (GAPFIX-14b S1c): in a contract they are exact Euclidean integer operations, domain divisor != 0
            "div_euclid" | "rem_euclid" => {
                arity(2)?;
                self.expect(&mut e.args[0], &i64t(), scope, c, None)?;
                self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
                return Ok(i64t());
            }
            // R-6p-20b (SD-LANG-32): count trailing zero bits at the argument's integer width.
            "trailing_zeros" => {
                if c {
                    return Err(terr(
                        line,
                        col,
                        "effect_in_contract",
                        "trailing_zeros is not allowed in contracts",
                        "",
                    ));
                }
                arity(1)?;
                let arg = &mut e.args[0];
                let ty = self.expr(arg, scope, c)?;
                if !ty.int_width().is_some_and(|w| !w.is_char()) {
                    return Err(terr(
                        arg.line(),
                        arg.col(),
                        "type_mismatch",
                        format!("expected a fixed-width integer, found {}", tn(&ty)),
                        "",
                    ));
                }
                return Ok(i64t());
            }
            // P2 batch 4: load_be / store_be
            _ if is_word_builtin(&n) => return self.word_call(e, scope, c),
            // L-copy-range: copy_range(inout dst: [T], i, src: [T], j, n), a statement, T an integer element type
            "copy_range" | "copy_within" | "arr_reserve" | "arr_push" | "arr_append"
            | "arr_truncate" | "arr_sort" | "pruv_slice_fill" | "pruv_copy_slices" => {
                return self.array_stmt_call(e, scope, c)
            }
            // P19 (R-6z2-2): arr_binary_search(a: [T], x) -> Result<i64, i64>, code only, requires sorted(a)
            "arr_binary_search" => {
                if c {
                    return Err(terr(
                        line,
                        col,
                        "effect_in_contract",
                        "arr_binary_search is not allowed in contracts",
                        "",
                    ));
                }
                arity(2)?;
                let at = self.expr(&mut e.args[0], scope, c)?;
                if !is_concrete_int_buffer(&at) {
                    return Err(sort_elem_err(
                        e.args[0].line(),
                        e.args[0].col(),
                        "arr_binary_search",
                        &at,
                    ));
                }
                self.expect(&mut e.args[1], &elem_type(&at), scope, c, None)?;
                return Ok(GType::result());
            }
            // L3-10: eq_range(a: [T], i, b: [T], j, n) -> bool, code only, T an integer element type
            "eq_range" => {
                // R-6-2f (GAPFIX-14b S3): in a contract it means forall k in 0..n: a[i+k] == b[j+k]
                arity(5)?;
                // 4.3f-S (R-6b-4): byte operands, each `[u8]` or `str` (UTF-8 bytes, hand Rust `as_bytes()`),
                // may mix; a string literal is borrowed as its static bytes (no alloc), as in find_byte.
                let is_bytes_op = |t: &GType| *t == GType::array_u8() || *t == strt();
                let lit0 = matches!(e.args[0], Expr::StrLit(_));
                let lit2 = matches!(e.args[2], Expr::StrLit(_));
                if lit0 || lit2 {
                    for k in [0usize, 2] {
                        let t = if let Expr::StrLit(lit) = &mut e.args[k] {
                            lit.ty = Some(GType::array_u8().to_key());
                            GType::array_u8()
                        } else {
                            self.expr(&mut e.args[k], scope, c)?
                        };
                        if !is_bytes_op(&t) {
                            let (l0, c0) = (e.args[k].line(), e.args[k].col());
                            return Err(terr(
                                l0,
                                c0,
                                "type_mismatch",
                                format!("expected [u8] or str, found {}", tn(&t)),
                                "",
                            ));
                        }
                        if k == 0 {
                            self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
                        }
                    }
                    self.expect(&mut e.args[3], &i64t(), scope, c, None)?;
                    self.expect(&mut e.args[4], &i64t(), scope, c, None)?;
                    return Ok(boolt());
                }
                let at = self.expect_array(&mut e.args[0], scope, c, false)?;
                if is_bytes_op(&at) {
                    self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
                    let bt = self.expr(&mut e.args[2], scope, c)?;
                    if !is_bytes_op(&bt) {
                        let (l0, c0) = (e.args[2].line(), e.args[2].col());
                        return Err(terr(
                            l0,
                            c0,
                            "type_mismatch",
                            format!("expected [u8] or str, found {}", tn(&bt)),
                            "",
                        ));
                    }
                    self.expect(&mut e.args[3], &i64t(), scope, c, None)?;
                    self.expect(&mut e.args[4], &i64t(), scope, c, None)?;
                    return Ok(boolt());
                }
                // Both operands must have the same concrete integer buffer type.
                if !is_concrete_int_buffer(&at) {
                    let (l0, c0) = (e.args[0].line(), e.args[0].col());
                    return Err(terr(
                        l0,
                        c0,
                        "type_mismatch",
                        format!("expected [i64], [u8] or [u16], found {}", tn(&at)),
                        "",
                    ));
                }
                self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
                self.expect(&mut e.args[2], &at, scope, c, None)?;
                self.expect(&mut e.args[3], &i64t(), scope, c, None)?;
                self.expect(&mut e.args[4], &i64t(), scope, c, None)?;
                return Ok(boolt());
            }
            // LB6 MC (R-6g5-3): find_byte(a: [u8] or str, b, lo, hi) -> i64, code only
            "find_byte" => {
                if c {
                    return Err(terr(
                        line,
                        col,
                        "effect_in_contract",
                        "find_byte is not allowed in contracts",
                        "",
                    ));
                }
                arity(4)?;
                // a literal is borrowed as its static bytes, no alloc (check.py)
                let at = if let Expr::StrLit(lit) = &mut e.args[0] {
                    lit.ty = Some(GType::array_u8().to_key());
                    GType::array_u8()
                } else {
                    self.scalar_text_arg(&mut e.args[0], scope, c)?
                };
                if at != GType::array_u8() && at != strt() {
                    let (l0, c0) = (e.args[0].line(), e.args[0].col());
                    return Err(terr(
                        l0,
                        c0,
                        "type_mismatch",
                        format!("expected [u8] or str, found {}", tn(&at)),
                        "",
                    ));
                }
                self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
                self.expect(&mut e.args[2], &i64t(), scope, c, None)?;
                self.expect(&mut e.args[3], &i64t(), scope, c, None)?;
                return Ok(i64t());
            }
            // SD-LANG-20 (R-6b-5b): `str::floor_char_boundary`, code only like find_byte
            "floor_char_boundary" => {
                if c {
                    return Err(terr(
                        line,
                        col,
                        "effect_in_contract",
                        "floor_char_boundary is not allowed in contracts",
                        "",
                    ));
                }
                arity(2)?;
                let sty = self.scalar_text_arg(&mut e.args[0], scope, c)?;
                if sty != strt() && !sty.is_owned_text() {
                    return Err(terr(
                        e.args[0].line(),
                        e.args[0].col(),
                        "type_mismatch",
                        format!("expected str, found {}", tn(&sty)),
                        "",
                    ));
                }
                self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
                return Ok(i64t());
            }
            // LG26 (R-6b-3, G-LG25-1): this predicate is evaluated only by the verifier.
            "utf8_valid_span" => {
                if !c || self.ckind == "cost" {
                    return Err(terr(
                        line,
                        col,
                        "contract_only",
                        "utf8_valid_span is only allowed in contracts",
                        "",
                    ));
                }
                arity(3)?;
                self.expect(&mut e.args[0], &GType::array_u8(), scope, c, None)?;
                self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
                self.expect(&mut e.args[2], &i64t(), scope, c, None)?;
                return Ok(boolt());
            }
            "sha256" => {
                if c {
                    return Err(terr(
                        line,
                        col,
                        "effect_in_contract",
                        "sha256 not allowed in contracts",
                        "",
                    ));
                }
                arity(1)?;
                self.expect(&mut e.args[0], &GType::array_u8(), scope, false, None)?;
                self.used_effects.insert("alloc".to_string());
                return Ok(GType::array_u8());
            }
            "str_from_utf8_view" => {
                arity(1)?;
                if c {
                    return Err(terr(
                        line,
                        col,
                        "contract_call",
                        "str_from_utf8_view is a code expression",
                        "use utf8_valid in contracts",
                    ));
                }
                self.view_value(&mut e.args[0], &GType::array_u8(), scope, false)?;
                return Ok(GType::from_key("option<@ref<str>>"));
            }
            "utf8_valid" | "str_from_utf8" => {
                if c && n == "str_from_utf8" {
                    return Err(terr(
                        line,
                        col,
                        "effect_in_contract",
                        "str_from_utf8 not allowed in contracts",
                        "",
                    ));
                }
                arity(1)?;
                self.expect(&mut e.args[0], &GType::array_u8(), scope, c, None)?;
                if n == "utf8_valid" {
                    return Ok(boolt());
                }
                self.used_effects.insert("alloc".to_string());
                return Ok(strt());
            }
            "substr" => {
                if c {
                    return Err(terr(
                        line,
                        col,
                        "effect_in_contract",
                        "substr not allowed in contracts",
                        "",
                    ));
                }
                arity(3)?;
                self.expect(&mut e.args[0], &strt(), scope, c, None)?;
                self.expect(&mut e.args[1], &i64t(), scope, c, None)?;
                self.expect(&mut e.args[2], &i64t(), scope, c, None)?;
                self.used_effects.insert("alloc".to_string());
                return Ok(strt());
            }
            "print" => {
                if c {
                    return Err(terr(
                        line,
                        col,
                        "effect_in_contract",
                        "print not allowed in contracts",
                        "",
                    ));
                }
                arity(1)?;
                let t = self.expr(&mut e.args[0], scope, c)?;
                if t.owner.is_some() {
                    return Err(terr(
                        line,
                        col,
                        "generic_operation",
                        format!("print cannot take the abstract type {}", t.name),
                        "print takes a concrete i64 or bool",
                    ));
                }
                if t.int_width().is_none() && t != boolt() {
                    return Err(terr(line, col, "print_type", "print takes i64 or bool", ""));
                }
                self.used_effects.insert("io".to_string());
                return Ok(unitt());
            }
            _ => {}
        }
        if let Some((kind, rt)) = contract_only(&n) {
            if !c {
                return Err(terr(
                    line,
                    col,
                    "contract_only",
                    format!("{} is only allowed in contracts", n),
                    if n == "size" {
                        "size is a contract measure; use len or a counter in code"
                    } else if n == "sorted" {
                        "compare neighbouring elements in a loop in code"
                    } else {
                        "use match in code"
                    },
                ));
            }
            arity(1)?;
            let t = self.expr(&mut e.args[0], scope, c)?;
            if n == "sorted" {
                if !is_concrete_int_buffer(&t) {
                    return Err(sort_elem_err(
                        e.args[0].line(),
                        e.args[0].col(),
                        "sorted",
                        &t,
                    ));
                }
                return Ok(boolt());
            }
            if n == "size" {
                // G9 A0: a non-generic user struct/enum value
                let generic = self
                    .decls
                    .get(&t.name)
                    .map(|d| !d.tparams().is_empty())
                    .unwrap_or(false);
                if !(self.is_plain_nominal(&t) && !generic) {
                    return Err(terr(
                        line,
                        col,
                        "size_type",
                        format!(
                            "size needs a non-generic struct or enum value, got {}",
                            tn(&t)
                        ),
                        "size counts constructors; use len for arrays and strings",
                    ));
                }
                return Ok(i64t());
            }
            if t.owner.is_some() || t.name != kind {
                let want = if kind == "option" {
                    GType::option()
                } else {
                    GType::result()
                };
                return Err(terr(
                    e.args[0].line(),
                    e.args[0].col(),
                    "type_mismatch",
                    format!("expected {}, found {}", tn(&want), tn(&t)),
                    "",
                ));
            }
            return Ok(match rt {
                CRes::Bool => boolt(),
                CRes::I64 => i64t(),
                CRes::ErrorPayload => t.result_error().cloned().unwrap_or_else(i64t),
                // G3: the payload type of Option<X> / Result<X>
                CRes::Payload => {
                    if t.args.first() == Some(&unitt()) {
                        // LB8 R-6g7-1: the unit payload carries nothing to read
                        return Err(terr(
                            e.line,
                            e.col,
                            "type_mismatch",
                            format!("ok_val of {} has no value", tn(&t)),
                            "use is_ok",
                        ));
                    }
                    if t.args.is_empty() {
                        i64t()
                    } else {
                        t.view_payload().unwrap_or(&t.args[0]).clone()
                    }
                }
            });
        }
        // G6: fixed standard catalog (G6_SPEC 10.3)
        if n == "vec_pop_owned" && e.inst.is_none() {
            return Err(terr(
                line,
                col,
                "unknown_fn",
                "unknown function vec_pop_owned",
                "use vec_pop",
            ));
        }
        let n = if n == "vec_pop" && !self.funcs.contains_key(&n) {
            e.name = "vec_pop_owned".to_string();
            e.name.clone()
        } else {
            n.clone()
        };
        let mut cat = if self.funcs.contains_key(&n) {
            None
        } else {
            catalog_fn(&n)
        };
        // The hasher is a type marker, not a generic payload. Specialize the catalog
        // signature before ordinary two-parameter instantiation and argument checks.
        let mut fx = None;
        if let (Some(cf), Some(ts)) = (&mut cat, &mut targs) {
            if n.starts_with("map_") && ts.len() == 3 && ts[2] == GType::from_key("Fx") {
                fx = ts.pop();
                for ty in cf
                    .params
                    .iter_mut()
                    .map(|p| &mut p.ty)
                    .chain(std::iter::once(&mut cf.ret))
                {
                    if ty.name == "hashmap" {
                        ty.args.extend(fx.clone());
                    }
                }
            }
        }
        if cat.is_some() && n == "vec_push" && matches!(e.args.first(), Some(Expr::InoutArg(_))) {
            return Err(terr(
                line,
                col,
                "inout_argument",
                "vec_push takes an owned vector",
                "write v = vec_push(move v, x) to append in place",
            ));
        }
        let call_site = Some(e as *const Call as usize);
        if cat.is_some()
            && matches!(n.as_str(), "map_take" | "vec_pop_front")
            && self.read_context != call_site
        {
            return Err(terr(
                line,
                col,
                "foreign_contract",
                format!("{n} is only allowed as a direct match scrutinee"),
                "",
            ));
        }
        if cat.is_some()
            && n == "string_push_int_pad"
            && e.args.len() == 3
            && !matches!(e.args[2], Expr::BoolLit(_) | Expr::StrLit(_))
        {
            // P17 (R-6e-28): the pad width is an integer literal in 1..=19 (arity and literal kind are checked
            // by the ordinary argument rules, so those keep type/arity and type/type_mismatch)
            let ok = matches!(e.args.get(2), Some(Expr::IntLit(l)) if l.value.parse::<i64>().is_ok_and(|w| (1..=19).contains(&w)));
            if !ok {
                let (wl, wc) = e
                    .args
                    .get(2)
                    .map(|a| (a.line(), a.col()))
                    .unwrap_or((line, col));
                return Err(terr(
                    wl,
                    wc,
                    "int_text_width",
                    "the width of string_push_int_pad must be an integer literal from 1 to 19",
                    "write the width as a literal, for example string_push_int_pad(move s, x, 2)",
                ));
            }
        }
        if cat.is_some()
            && matches!(
                n.as_str(),
                "vec_clear"
                    | "vec_reverse"
                    | "vec_truncate"
                    | "vec_sort_by"
                    | "vec_sort_by_key"
                    | "vec_sort_unstable_by"
                    | "vec_sort_unstable_by_key"
                    | "vec_drain"
                    | "vec_reserve"
                    | "vec_extend_from_slice"
            )
            && !c
            && self.statement_call != call_site
        {
            return Err(terr(
                line,
                col,
                "inout_context",
                format!("{n} must be a whole expression statement"),
                "",
            ));
        }
        let f: Rc<FuncInfo> = if let Some(cf) = &cat {
            if is_catalog_contract_only(&n) {
                if !c {
                    return Err(terr(
                        line,
                        col,
                        "foreign_contract",
                        format!("{} is only allowed in contracts", n),
                        if n == "map_lookup" {
                            "use map_get in code"
                        } else {
                            "state the update in ensures"
                        },
                    ));
                }
            } else if c
                && n != "set_contains"
                && n != "map_contains"
                && !matches!(n.as_str(), "string_eq" | "str_cmp")
                && !is_file_observer(&n)
                && !is_proc_observer(&n)
                && !is_net_observer(&n)
                && !is_async_observer(&n)
            {
                return Err(terr(
                    line,
                    col,
                    "foreign_contract",
                    format!("{} cannot be called in a contract", n),
                    "contracts observe collections with len(x), x[i], map_lookup and map_updated",
                ));
            }
            Rc::new(FuncInfo {
                has_cost: false,
                src_name: n.clone(),
                line: 0,
                col: 0,
                params: cf.params.iter().map(|p| p.ty.clone()).collect(),
                pnames: cf.params.iter().map(|p| p.name.to_string()).collect(),
                inout: cf
                    .params
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        p.inout
                            || i == 0
                                && matches!(
                                    n.as_str(),
                                    "map_get_mut"
                                        | "vec_at_mut"
                                        | "map_remove"
                                        | "map_take"
                                        | "vec_clear"
                                        | "vec_reverse"
                                        | "vec_truncate"
                                        | "vec_sort_by"
                                        | "vec_sort_by_key"
                                        | "vec_sort_unstable_by"
                                        | "vec_sort_unstable_by_key"
                                        | "vec_drain"
                                        | "vec_reserve"
                                        | "vec_extend_from_slice"
                                )
                    })
                    .collect(),
                ret: cf.ret.clone(),
                effects: cf.effects.clone(),
                tparams: cf.tparams.clone(),
                foreign: false,
                opaque: false,
                pred: false,
                lemma: false,
                holds_args: true,
                view_output: None,
            })
        } else {
            match self.funcs.get(&n) {
                Some(f) => {
                    if c && f.foreign {
                        return Err(terr(
                            line,
                            col,
                            "foreign_contract",
                            format!("trusted rust fn {} cannot be called in a contract", n),
                            "state the property with the arguments' own contents instead",
                        ));
                    }
                    Rc::clone(f)
                }
                None => {
                    let fix = if matches!(n.as_str(), "sum" | "count" | "max" | "min") {
                        "aggregates use the form sum(k in 0..len(a): a[k])"
                    } else {
                        ""
                    };
                    return Err(terr(
                        line,
                        col,
                        "unknown_fn",
                        format!("unknown function {}", n),
                        fix,
                    ));
                }
            }
        };
        // G3_SPEC 3.4: resolve + arity + admissibility + bounds, substitute the signature, check the arguments
        if cat.is_some() && n == "map_take" {
            if let Some([key, value]) = targs.as_deref() {
                if *key != i64t() && !key.is_owned_text() {
                    return Err(terr(
                        line,
                        col,
                        "foreign_owned_type",
                        "map_take requires i64 or String keys",
                        "",
                    ));
                }
                if *value != i64t()
                    && *value != boolt()
                    && value.name != "u32"
                    && !text_value(value)
                    && !self.collection_aggregate(value)
                {
                    return Err(terr(
                        line,
                        col,
                        "foreign_owned_type",
                        "map_take requires scalar, owned text or owned aggregate values",
                        "",
                    ));
                }
            }
        }
        let const_generic = f.tparams.iter().any(|p| p.const_limit.is_some());
        let targs = if const_generic {
            arity(f.params.len())?;
            Some(self.const_call_args(e, &f, scope, c)?)
        } else {
            targs
        };
        // R-6g9-22 already checked the exact table signature. Owned-key validation
        // would reject borrowed slices and narrow scalar map payloads.
        let m = if key_table {
            let ts = targs.as_deref().unwrap();
            Some(bind_args(&fn_owner(&n), f.tparams.len(), ts).map_err(|_| {
                terr(
                    line,
                    col,
                    "borrow_signature",
                    "incorrect borrowed table type arguments",
                    "",
                )
            })?)
        } else {
            self.instantiate(
                line,
                col,
                &format!("function {}", n),
                &fn_owner(&n),
                &f.tparams,
                &targs,
            )?
        };
        if let Some(m) = &m {
            let mut inst = inst_of(fn_owner(&n), targs.as_deref().unwrap_or(&[]), m);
            inst.args.extend(fx);
            e.inst = Some(inst);
        }
        if cat.is_none() {
            if let Some(ta) = &targs {
                self.targ_log.push((line, col, ta.clone(), n.clone()));
            }
        }
        let m = m.unwrap_or_default();
        arity(f.params.len())?;
        // Remember direct calls before expansion erases them. A checked narrow
        // result already fits the same parameter type. Duplicating its entire
        // template for both bounds would triple it at each nesting level.
        let checked_args = if c && cat.is_none() && is_narrow(&f.ret) {
            e.args
                .iter()
                .zip(&f.params)
                .map(|(arg, p)| {
                    is_narrow(p)
                        && matches!(arg, Expr::Call(inner)
                    if self.funcs.get(&inner.name).is_some_and(|callee| callee.ret == *p))
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        for (arg, p) in e.args.iter_mut().zip(f.params.iter()) {
            resolve_tuple_lit(arg, &substitute(p, &m)); // P6
        }
        let direct = self.read_context == call_site;
        let string_element =
            cat.is_some() && n == "vec_get" && targs.as_ref().unwrap()[0].is_owned_text();
        if cat.is_some()
            && n == "vec_get"
            && targs.as_ref().unwrap()[0].is_text_option()
            && direct
            && place_root(&e.args[0]).is_none()
        {
            return Err(terr(
                line,
                col,
                "foreign_borrow",
                "a borrowed optional text element needs a vector place",
                "",
            ));
        }
        if cat.is_some() && matches!(n.as_str(), "map_get_mut" | "vec_at_mut") && !direct {
            return Err(terr(
                line,
                col,
                "foreign_contract",
                format!("{n} is only allowed as a direct match scrutinee"),
                "",
            ));
        }
        if cat.is_some()
            && !direct
            && (matches!(n.as_str(), "vec_get" | "map_get")
                || n == "map_lookup" && !targs.as_ref().unwrap()[0].is_owned_text())
        {
            let payload = targs.as_ref().and_then(|a| a.last()).unwrap();
            // LG7-5 (R-6e-22b): a row of `Vec<Vec<T>>` is read in place too (`ref Vec<T>` local or read argument)
            if !string_element
                && (self.is_extended(payload)
                    || nested_row(payload)
                    || n == "vec_get" && payload.is_text_option())
            {
                return Err(terr(
                    line,
                    col,
                    "foreign_owned_type",
                    format!("{} cannot copy {}", n, tn(payload)),
                    "",
                ));
            }
        }
        if cat.is_some()
            && matches!(
                n.as_str(),
                "str_parse_i64" | "str_parse_f64" | "str_char_span" | "str_rfind_byte"
            )
            && matches!(e.args.first(), Some(Expr::StrLit(l)) if !l.empty)
        {
            // P17 (R-6e-28): a literal is passed as a static &str, so parsing it allocates nothing
            self.static_lit = true;
        }
        if cat.is_some() && n == "str_into_string" {
            if let Some(Expr::Call(x)) = e.args.first() {
                // R-6e-23b: a value branch (its arms may be literals or views) or a call whose result borrows an
                // argument is not an owned str
                if ValueIf::matches(x)
                    || ValueMatch::matches(x)
                    || PlaceIf::matches(x)
                    || self.funcs.get(&x.name).is_some_and(|f| f.holds_args)
                {
                    return Err(terr(
                        x.line,
                        x.col,
                        "foreign_move",
                        "str_into_string needs an owned str",
                        "copy it with string_from (needs `! alloc`)",
                    ));
                }
            }
        }
        match &cat {
            Some(_) if matches!(n.as_str(), "string_eq" | "str_cmp") => {
                for arg in &mut e.args {
                    if let Expr::StrLit(lit) = arg {
                        lit.ty = Some("str".into());
                        continue;
                    }
                    let got = self.text_comparison_arg(arg, scope, c, &n)?;
                    if !matches!(
                        got.to_key().as_str(),
                        "string" | "boxed_str" | "str" | "array_u8"
                    ) || matches!(arg, Expr::Move(_))
                    {
                        return Err(terr(
                            arg.line(),
                            arg.col(),
                            "type_mismatch",
                            format!("expected String, str or [u8], found {}", tn(&got)),
                            "",
                        ));
                    }
                }
            }
            Some(cf) if is_catalog_contract_only(&n) => self.observer_args(e, cf, &m, scope, c)?,
            // G5 A0: marker, place, type and same-call exclusivity
            _ if f.inout.iter().any(|b| *b)
                || cat.is_none() && e.args.iter().any(|x| matches!(x, Expr::InoutArg(_))) =>
            {
                self.inout_args(e, &f, &m, scope, c)?
            }
            _ => {
                for (i, (arg, p)) in e.args.iter_mut().zip(f.params.iter()).enumerate() {
                    let want = substitute(p, &m);
                    if n == "string_byte" && i == 0 && cat.is_some() {
                        let got = self.expr(arg, scope, c)?;
                        if !got.is_owned_text() {
                            self.check_expected_type(arg, &want, None, got)?;
                        }
                    } else if n == "string_with_capacity" && cat.is_some() {
                        self.text_position(arg, scope, c)?;
                    } else if i == 1
                        && matches!(n.as_str(), "string_contains_text" | "string_replace")
                        && cat.is_some()
                    {
                        // Choose Pattern from the checked expression, including casts and value branches.
                        if matches!(arg, Expr::StrLit(_))
                            || matches!(arg, Expr::Call(x) if matches!(x.name.as_str(), "subview" | "string_trim_char" | "string_trim"))
                        {
                            self.string_place_view_value(arg, &want, scope, c)?;
                        } else {
                            let actual = self.text_expr(arg, scope, c)?;
                            if actual.to_key() == "char" {
                                if n == "string_contains_text" {
                                    e.name = "string_contains_char".into();
                                }
                            } else if !(actual.is_owned_text() && string_place(arg)) {
                                self.check_expected_type(arg, &want, None, actual)?;
                            }
                        }
                    } else if cat.is_some()
                        && matches!(
                            n.as_str(),
                            "string_lowercase"
                                | "string_nfc"
                                | "string_replace"
                                | "string_contains_char"
                                | "string_contains_text"
                        )
                        && want == strt()
                    {
                        self.string_place_view_value(arg, &want, scope, c)?;
                    } else if key_table
                        && i == 1
                        && (n == "map_insert"
                            || matches!(arg, Expr::Call(x) if x.name == "subview"))
                    {
                        self.borrowed_insert_key(arg, &want, scope, c)?;
                    } else if cat.is_some()
                        && matches!(n.as_str(), "map_get" | "set_contains" | "map_contains")
                        && want.is_owned_text()
                    {
                        self.check_text_key(arg, scope, c, None)?;
                    } else if cat.is_some()
                        && matches!(n.as_str(), "str_parse_i64" | "str_parse_f64")
                        && want == strt()
                        && matches!(arg, Expr::Call(x) if matches!(x.name.as_str(), "string_trim" | "string_trim_char"))
                    {
                        self.string_place_view_value(arg, &want, scope, c)?;
                    } else if cat.is_some()
                        && is_text_view_op(&n)
                        && want == strt()
                        && matches!(arg, Expr::Call(x) if x.name == "subview")
                    {
                        self.expect_user_arg(arg, &want, scope, c, true)?; // LB7 (R-6g6-3): a borrowed str range, no copy
                    } else if cat.is_none()
                        && want == strt()
                        && !c
                        && (place_root(arg).is_some() || !f.foreign && vec_elem_field(arg))
                    {
                        // LG1 G2 (R-6d-3): a String local, parameter or field is lent to a trusted `str` parameter
                        // as `&str` (Rust `s.as_str()` / `&p.f`), with no copy
                        let got = self.text_expr(arg, scope, c)?;
                        if !got.is_owned_text() {
                            self.check_expected_type(arg, &want, None, got)?;
                        }
                    } else if cat.is_none() {
                        if const_generic
                            && want.is_fixed()
                            && matches!(arg, Expr::Call(x) if is_array_lit(&x.name))
                        {
                            self.expect(arg, &want, scope, c, None)?;
                        } else {
                            self.expect_call_arg(arg, &want, scope, c, &f, &n, i)?;
                        }
                    } else if i == 0 && want_deque && n == "vec_push" {
                        self.expect(arg, &GType::new("vecdeque", want.args), scope, c, None)?;
                    } else if !c
                        && want == strt()
                        && (n == "string_from" && i == 0 || n == "string_push_str" && i == 1)
                        && (string_place(arg)
                            || matches!(arg, Expr::Call(read) if read.name == "vec_get"
                            && read.targs.as_deref().is_some_and(|ts| ts.len() == 1 && ts[0].is_owned_text())))
                    {
                        // GAPFIX-14a S1 (R-6d-3d): a String place is read in place as the copied / appended text
                        // (hand `String::from(&r.name)` / `s.push_str(&r.name)`), no extra copy
                        let got = self.text_expr(arg, scope, c)?;
                        if !got.is_owned_text() {
                            self.check_expected_type(arg, &want, None, got)?;
                        }
                    } else if i == 1 && n == "vec_get" {
                        self.expect_index(arg, scope, c)?;
                    } else if i == 1
                        && matches!(n.as_str(), "string_push_char" | "string_prepend_char")
                        && !matches!(arg, Expr::IntLit(l) if l.kind == crate::ast::LitKind::Int)
                    {
                        let got = self.expr(arg, scope, c)?;
                        if !got
                            .int_width()
                            .is_some_and(|w| w.is_char() || w.name == "u8")
                        {
                            self.check_expected_type(arg, &want, None, got)?;
                        }
                    } else if i == 0 && matches!(n.as_str(), "vec_push" | "vec_get") {
                        let got = self.expr(arg, scope, c)?;
                        if !(got.owner.is_none() && got.name == "vecdeque" && got.args == want.args)
                        {
                            self.check_expected_type(arg, &want, None, got)?;
                        }
                    } else {
                        self.expect(arg, &want, scope, c, None)?;
                        // SD-LANG-17 (R-6e-32b, gap 57): only hand over an owned deque.
                        if n == "vec_from_deque"
                            && !matches!(arg, Expr::Move(_) | Expr::Var(_))
                            && !matches!(arg, Expr::Call(x) if !PlaceIf::matches(x)
                                && !self.funcs.get(&x.name).is_some_and(|f| f.holds_args))
                        {
                            return Err(terr(
                                arg.line(),
                                arg.col(),
                                "foreign_move",
                                "vec_from_deque needs an owned VecDeque",
                                "move an owned deque or pass a call returning one",
                            ));
                        }
                    }
                }
            }
        }
        let deque = cat.is_some()
            && (want_deque
                || matches!(
                    n.as_str(),
                    "vec_push" | "vec_get" | "vec_at_mut" | "vec_clear" | "vec_drain"
                ) && e
                    .args
                    .first()
                    .and_then(|arg| expr_ty(arg).as_deref())
                    .is_some_and(|ty| ty.starts_with("vecdeque<")));
        if deque {
            self.check_deque_element(line, col, &targs.as_ref().unwrap()[0])?;
        }
        if cat.is_some() && n == "vec_at_mut" {
            let elem = &targs.as_ref().unwrap()[0];
            // GAPFIX-18 (LMAPWC-G1): a `Vec<Option<s>>` element of a scalar `s` is written in place as well
            if !crate::intwidth::is_wide_arg(&elem.name)
                && !self.collection_aggregate(elem)
                && !self.recursive_vec_element(elem)
                && !elem.is_text_option()
                && !crate::llvmgen::scalar_option_elem(&elem.to_key())
            {
                return Err(terr(
                    line,
                    col,
                    "foreign_owned_type",
                    "vec_at_mut requires an owned aggregate element",
                    "",
                ));
            }
        }
        if cat.is_some() && n == "map_remove" {
            let key = &targs.as_ref().unwrap()[0];
            if *key != i64t()
                && !matches!(key.to_key().as_str(), "string" | "boxed_str" | "array_u16")
            {
                return Err(terr(
                    line,
                    col,
                    "foreign_owned_type",
                    "map_remove requires i64, String or [u16] keys",
                    "",
                ));
            }
        }
        if string_element {
            if self.borrowed_text != call_site {
                return Err(terr(
                    line,
                    col,
                    "foreign_owned_type",
                    "a Vec<String> element must be a direct borrowed text argument",
                    "",
                ));
            }
            let vector = &e.args[0];
            if place_root(vector).is_none() {
                return Err(terr(
                    vector.line(),
                    vector.col(),
                    "foreign_borrow",
                    "a borrowed Vec<String> element needs a vector place",
                    "",
                ));
            }
            return Ok(strt());
        }
        if cat.is_some() && matches!(n.as_str(), "vec_push" | "map_insert") {
            if !key_table && targs.as_ref().unwrap()[0].is_owned_text() {
                let arg = &e.args[1];
                if !matches!(arg, Expr::Call(_))
                    && !matches!(arg, Expr::Move(v) if v.fields.is_empty())
                {
                    return Err(terr(
                        arg.line(),
                        arg.col(),
                        "foreign_move",
                        "an owned String argument needs a call result or move",
                        "",
                    ));
                }
            }
            if n == "map_insert" && targs.as_ref().unwrap()[0].to_key() == "array_u16" {
                // SD-LANG-31 R-6e-5a: the stored key is an owned [u16] (Rust Vec<u16>) moved from a binding
                let arg = &e.args[1];
                if !matches!(arg, Expr::Move(v) if v.fields.is_empty()) {
                    return Err(terr(
                        arg.line(),
                        arg.col(),
                        "foreign_move",
                        "an owned [u16] key needs `move` of a binding",
                        "",
                    ));
                }
            }
            let arg = e.args.last().unwrap();
            if Self::is_iteration_binder(arg, scope) {
                self.own(arg, scope)?;
            }
            if matches!(arg, Expr::Var(v) if scope.get(&v.name).is_some_and(|entry| entry.kind == "map_inout" && !entry.scalar_mut_binder()))
            {
                return Err(terr(
                    arg.line(),
                    arg.col(),
                    "foreign_move",
                    "an aggregate collection payload needs a constructor, call result or move",
                    "",
                ));
            }
            let payload = targs.as_ref().and_then(|a| a.last()).unwrap();
            if (self.collection_aggregate(payload)
                || n == "vec_push"
                    && (self.recursive_vec_element(payload)
                        || crate::llvmgen::text_enum(&self.tt, &payload.to_key()).is_some()))
                && !matches!(
                    arg,
                    Expr::StructLit(_) | Expr::EnumCtor(_) | Expr::Call(_) | Expr::Move(_)
                )
            {
                return Err(terr(
                    arg.line(),
                    arg.col(),
                    "foreign_move",
                    "an aggregate collection payload needs a constructor, call result or move",
                    "",
                ));
            }
        }
        if cat.is_some() {
            if n == "vec_insert" {
                self.own(&e.args[2], scope)?;
            }
            self.used_effects.extend(f.effects.iter().cloned());
            let mut ret = substitute(&f.ret, &m);
            // An inferred span may be the first occurrence of (i64, i64).
            if n == "str_char_span" && !self.decls.contains_key(&ret.name) {
                let fields = ["0", "1"]
                    .into_iter()
                    .map(|name| FieldDecl {
                        borrowed: false,
                        line,
                        col,
                        name: name.into(),
                        ty: "i64".into(),
                    })
                    .collect();
                let decl = TypeDecl::Struct(StructDecl {
                    sealed: false,
                    line,
                    col,
                    name: ret.name.clone(),
                    fields,
                    tparams: Vec::new(),
                    invariants: Vec::new(),
                    invariant_lines: Vec::new(),
                    host: None,
                });
                self.arg_decls.insert(ret.name.clone(), 0);
                self.decls.insert(ret.name.clone(), decl.clone());
                self.tt.insert_scalar_tuple(decl);
            }
            if deque && ret.name == "vec" {
                ret.name = "vecdeque".into();
            }
            return Ok(ret);
        }
        if let Some(takes) = self.takes.get(&n) {
            for ((arg, param), take) in e.args.iter().zip(&f.params).zip(takes) {
                let pt = substitute(param, &m);
                if *take && Self::is_iteration_binder(arg, scope) {
                    return Err(terr(
                        arg.line(),
                        arg.col(),
                        "foreign_move",
                        "a map iteration binder cannot be used as an owned value",
                        "",
                    ));
                }
                if *take && pt.is_array() && !matches!(arg, Expr::Move(_)) {
                    let fix = match arg {
                        Expr::Var(v) => format!("write move {}", v.name),
                        _ => "bind the array to a local, then move it".into(),
                    };
                    return Err(terr(
                        arg.line(),
                        arg.col(),
                        "foreign_move",
                        "missing move in a consuming argument",
                        fix,
                    ));
                }
                // SD-LANG-13: a `take o: Option<P>` argument is a move, a call result or a constructor, as for a
                // take struct; a plain read would be a hidden clone (Rust `o.clone()`)
                if *take
                    && pt.owner.is_none()
                    && pt.name == "option"
                    && pt.args.first().is_some_and(|a| self.is_struct(a))
                    && matches!(arg, Expr::Var(_) | Expr::FieldAccess(_))
                {
                    return Err(terr(
                        arg.line(),
                        arg.col(),
                        "foreign_move",
                        "a take Option<P> argument needs Some(..), None, a call result or move",
                        "",
                    ));
                }
                if *take
                    && self.owned_element_enum(&pt)
                    && !matches!(arg, Expr::Move(_) | Expr::EnumCtor(_) | Expr::Call(_))
                {
                    return Err(terr(
                        arg.line(),
                        arg.col(),
                        "foreign_move",
                        "a take enum argument needs a constructor, call result or move",
                        "",
                    ));
                }
                if !*take || !self.is_struct(&pt) {
                    continue;
                }
                let valid = match arg {
                    Expr::StructLit(_) | Expr::Call(_) => true,
                    // field_move_arg already checked the sole move and excluded other uses of its root.
                    Expr::Move(v) if !v.fields.is_empty() => {
                        self.field_move == Some((v.line, v.col))
                            && scope
                                .get(&v.name)
                                .is_some_and(|source| self.movable_record_field(source, v, &pt))
                    }
                    Expr::Move(v) if v.fields.is_empty() => {
                        scope
                            .get(&v.name)
                            .is_some_and(|entry| entry.kind == "local")
                            || self
                                .funcs
                                .get(&self.cur_name)
                                .zip(self.takes.get(&self.cur_name))
                                .is_some_and(|(sig, flags)| {
                                    sig.pnames
                                        .iter()
                                        .zip(flags)
                                        .any(|(name, take)| name == &v.name && *take)
                                })
                    }
                    _ => false,
                };
                if !valid {
                    return Err(terr(
                        arg.line(),
                        arg.col(),
                        "foreign_move",
                        "a take struct argument needs a constructor, call result or move",
                        "",
                    ));
                }
            }
        }
        if !c && f.pred {
            return Err(terr(
                line,
                col,
                "pred_in_code",
                format!("pred {} is only allowed in contracts", n),
                "use it in requires, ensures, invariant or assert, or write a fn for code",
            ));
        }
        // SD-LANG-9 (R-6o-7): a lemma call is a whole statement in code, removed before code generation, so its
        // arguments must have nothing to run (places, literals, operators and `len`)
        if cat.is_none() && f.lemma {
            if c {
                return Err(terr(
                    line,
                    col,
                    "lemma_call",
                    format!("lemma {} is not a contract value", n),
                    format!(
                        "call it as a statement `{}(..);` before the code that needs its ensures",
                        n
                    ),
                ));
            }
            if self.statement_call != call_site {
                return Err(terr(
                    line,
                    col,
                    "lemma_call",
                    format!("lemma {} must be a whole expression statement", n),
                    format!("write `{}(..);` on its own", n),
                ));
            }
            if let Some(a) = e.args.iter().find(|a| !lemma_arg(a)) {
                return Err(terr(a.line(), a.col(), "lemma_argument",
                    format!("an argument of lemma {} must be a place, literal, operator or len(..) expression", n),
                    "bind the value with let first; a lemma call is removed from the emitted code"));
            }
        }
        if cat.is_none() && !c && !self.ghost_init && self.cur_lemma && !f.lemma {
            return Err(terr(
                line,
                col,
                "lemma_call",
                format!("lemma {} calls the function {}", self.cur_name, n),
                "a lemma body calls only lemmas and catalog builtins without effects",
            ));
        }
        if c && !f.effects.is_empty() {
            return Err(terr(
                line,
                col,
                "effect_in_contract",
                format!("function {} has effects; not allowed in contracts", n),
                "",
            ));
        }
        if c {
            // Contract expansion can erase the call before backend validation.
            if self.contract_vec_slice.is_none()
                && e.args.iter().zip(&f.params).any(|(arg, p)| {
                    expr_ty(arg)
                        .as_deref()
                        .is_some_and(|ty| key_is_vec_slice_arg(ty, &substitute(p, &m).to_key()))
                })
            {
                self.contract_vec_slice = Some((line, col));
            }
            if self.ckind == "cost" {
                return Err(terr(
                    line,
                    col,
                    "call_in_contract",
                    "calling functions in contracts is not supported in v0.1",
                    "inline the property",
                ));
            }
            if f.opaque {
                // R-6o-5: an opaque pred is inlined after verification (opaque_inline), so its body must build here:
                // a direct or mutual recursion is rejected (x_busy) and an argument must not be captured by a
                // binder of the body (R-6-2), as for an expanded pred; opaque calls inside the body are inlined
                // too, so their binders count (x_opq_captured)
                if f.pred {
                    let tpl = self.x_template(line, col, &n, &f)?;
                    let mut names = HashSet::new();
                    for arg in &e.args {
                        x_names(arg, &mut names);
                    }
                    if let Some((var, kind)) = x_opq_captured(&tpl, &names, &self.x_memo) {
                        return Err(terr(line, col, "call_in_contract",
                            format!("function {} cannot be expanded in a contract: an argument uses the name {} that its body binds in {}", n, var, kind),
                            format!("rename {} in the argument or in the body of {}", var, n)));
                    }
                }
                // P13o: an opaque call stays a call; the verifier applies its uninterpreted symbol (code generation
                // inlines it: opaque_inline)
                self.x_edge(&n);
                e.opaque_c = true;
                if f.pred && e.args.iter().any(|arg| !x_total_value(arg, &self.x_guards)) {
                    let tpl = &self.x_memo[&n];
                    let mut body = Expr::Call(e.clone());
                    set_ty(&mut body, &f.ret);
                    self.x_pending = Some(x_eager_actuals(tpl, &f, e, body, &self.x_guards)?);
                }
                return Ok(substitute(&f.ret, &m));
            }
            if self.x_sym.contains(&n) && !self.x_sym_off {
                // GAPFIX-14b3 audit: the argument names go to x_sym_check (run-time requires copy F's requires
                // with the arguments in place)
                let mut names = HashSet::new();
                for arg in &e.args {
                    x_names(arg, &mut names);
                }
                // R-6-2h (GAPFIX-14b S5): a loop or recursive function without effects is applied as its
                // ensures-symbol; its requires and parameter ranges are the application's contract domain
                self.x_edge(&n);
                // GAPFIX-14b3 audit: a template being built (x_busy) is memoized and reused by later callers, so the
                // application is also recorded against each function whose body is being expanded
                let mut busy: Vec<String> = self.x_busy.iter().cloned().collect();
                busy.sort();
                for b in busy {
                    self.x_sym_apps
                        .push((b, n.clone(), line, col, names.clone()));
                }
                self.x_sym_apps
                    .push((self.cur_name.clone(), n.clone(), line, col, names));
                e.opaque_c = true;
                e.ens_c = true;
                return Ok(substitute(&f.ret, &m));
            }
            // P06: expand the call (docs/L3_RESTRUCTURE_SPEC.md appendix P06)
            self.x_edge(&n);
            let tpl = self.x_template(line, col, &n, &f)?;
            if x_has_quant(&tpl) {
                let mut names = HashSet::new();
                for arg in &e.args {
                    x_names(arg, &mut names);
                }
                if let Some(q) = x_captured_quant(&tpl, &names) {
                    return Err(terr(line, col, "call_in_contract",
                        format!("function {} cannot be expanded in a contract: an argument uses the name {} that its body binds in {}", n, q.var, q.kind),
                        format!("rename {} in the argument or in the body of {}", q.var, n)));
                }
            }
            let x = x_instantiate(&tpl, &f.pnames, &e.args, line, col);
            let x = x_eager_actuals(&tpl, &f, e, x, &self.x_guards)?;
            let x = if is_narrow(&f.ret) {
                let args = f
                    .params
                    .iter()
                    .map(|p| p.name.as_str())
                    .zip(&e.args)
                    .zip(&checked_args)
                    .filter_map(|(pair, checked)| (!checked).then_some(pair));
                let guarded =
                    x_checked_call(line, col, args, std::iter::empty(), x, &f.ret.to_key());
                x_sized(line, col, &n, &guarded)?;
                guarded
            } else {
                x
            };
            self.x_pending = Some(x);
            return Ok(substitute(&f.ret, &m));
        }
        self.used_effects.extend(f.effects.iter().cloned());
        self.x_edges.push((self.cur_name.clone(), n.clone()));
        if !f.foreign {
            // G9 A0: foreign calls are leaves of the call graph
            self.call_log
                .push((self.cur_name.clone(), line, col, targs.clone(), n.clone()));
        }
        Ok(substitute(&f.ret, &m))
    }
}

// ---- P06: contract expansion of user functions (check.py X_* / x_*) ----
/// P07: does the expression call a bit builtin anywhere (check.py `x_has_bit`)
fn x_has_bit(e: &Expr) -> bool {
    if let Expr::Call(c) = e {
        if BIT_BUILTINS.contains(&c.name.as_str()) {
            return true;
        }
    }
    crate::refine::kids(e).into_iter().any(x_has_bit)
}
const X_FIX: &str = "keep it loop-free with no requires (immutable lets, if/return over i64, bool and array parameters), or inline the property";
/// nodes in one template or one expansion
const X_MAX: usize = 4096;
const X_R_STMT: &str =
    "its body has a statement other than an immutable i64 or bool let, if and return";
const X_R_EXPR: &str = "its body has an expression other than literals, names, operators, indexing, field reads, quantifiers, aggregates and calls";

fn x_has_quant(e: &Expr) -> bool {
    matches!(e, Expr::Quant(_)) || crate::refine::kids(e).into_iter().any(x_has_quant)
}

fn x_names(e: &Expr, names: &mut HashSet<String>) {
    if let Expr::Var(v) = e {
        names.insert(v.name.clone());
    }
    for child in crate::refine::kids(e) {
        x_names(child, names);
    }
}

fn x_tag_guards(cond: &Expr, truth: bool, out: &mut Vec<Expr>) {
    match cond {
        Expr::Unary(u) if u.op == "!" => x_tag_guards(&u.operand, !truth, out),
        Expr::Binary(b) if (truth && b.op == "&&") || (!truth && b.op == "||") => {
            x_tag_guards(&b.left, truth, out);
            x_tag_guards(&b.right, truth, out);
        }
        Expr::IsVariant(_) if truth => out.push(cond.clone()),
        Expr::Call(c) if truth && c.name == "is_some" => out.push(cond.clone()),
        _ => {}
    }
}

fn x_total_value(e: &Expr, guards: &[Expr]) -> bool {
    match e {
        Expr::Var(_) | Expr::IntLit(_) | Expr::BoolLit(_) | Expr::StrLit(_) => true,
        Expr::Call(c) if c.name == "len" => matches!(c.args.as_slice(), [arg] if x_total_value(arg, guards)),
        Expr::VariantField(f) => guards.iter().any(|g| matches!(g, Expr::IsVariant(v)
            if v.enum_name == f.enum_name && v.variant == f.variant && same_place(&v.value, &f.value))),
        Expr::Call(c) if c.name == "some_val" => guards.iter().any(|g| matches!(g, Expr::Call(v)
            if v.name == "is_some" && same_place(&v.args[0], &c.args[0]))),
        Expr::Ctor(_) | Expr::EnumCtor(_) | Expr::StructLit(_) | Expr::FieldAccess(_) =>
            crate::refine::kids(e).into_iter().all(|e| x_total_value(e, guards)),
        _ => false,
    }
}

// A reflexive scalar comparison forces the actual's domain check. Its false arm
// is unreachable, so a typed constant suffices without duplicating the body.
fn x_eager_actuals(
    tpl: &Expr,
    f: &FuncInfo,
    call: &Call,
    mut body: Expr,
    guards: &[Expr],
) -> Res<Expr> {
    let (line, col) = (call.line, call.col);
    let mut used = HashSet::new();
    x_eager_names(tpl, &mut used);
    for (name, arg) in f.pnames.iter().zip(&call.args).rev() {
        if used.contains(name) || x_total_value(arg, guards) {
            continue;
        }
        let ty = expr_ty(arg).as_deref().map(GType::from_key);
        if !ty.is_some_and(|t| {
            t == boolt() || t.args.is_empty() && crate::intwidth::of(&t.name).is_some()
        }) {
            return Err(terr(
                line,
                col,
                "call_in_contract",
                format!(
                    "function {} cannot expand a potentially undefined argument for {}",
                    call.name, name
                ),
                "guard the partial operation or pass a plain value",
            ));
        }
        let cond = Expr::Binary(Binary {
            line,
            col,
            op: "==".into(),
            left: Box::new(arg.clone()),
            right: Box::new(arg.clone()),
            ty: Some("bool".into()),
        });
        let fallback = if f.ret == boolt() {
            Expr::BoolLit(BoolLit {
                line,
                col,
                value: false,
                ty: Some("bool".into()),
            })
        } else {
            Expr::IntLit(IntLit {
                line,
                col,
                value: "0".into(),
                ty: Some(f.ret.to_key()),
                kind: Default::default(),
            })
        };
        body = ValueIf::expr(line, col, cond, body, fallback);
        set_ty(&mut body, &f.ret);
    }
    x_sized(line, col, &call.name, &body)?;
    Ok(body)
}

// Only an unconditional read can discharge eager argument evaluation.
fn x_eager_names(e: &Expr, names: &mut HashSet<String>) {
    match e {
        Expr::Var(v) => {
            names.insert(v.name.clone());
        }
        Expr::Binary(b) if matches!(b.op.as_str(), "&&" | "||" | "==>") => {
            x_eager_names(&b.left, names)
        }
        // An opaque body is substituted again at runtime and may discard its formals.
        Expr::Call(c) if c.opaque_c && !c.ens_c => {}
        Expr::Call(c) if ValueIf::matches(c) && c.args.len() == 3 => {
            x_eager_names(&c.args[0], names);
            let mut yes = HashSet::new();
            let mut no = HashSet::new();
            x_eager_names(&c.args[1], &mut yes);
            x_eager_names(&c.args[2], &mut no);
            names.extend(yes.intersection(&no).cloned());
        }
        Expr::Quant(q) => {
            x_eager_names(&q.lo, names);
            x_eager_names(&q.hi, names);
        }
        _ => {
            for child in crate::refine::kids(e) {
                x_eager_names(child, names);
            }
        }
    }
}

/// R-6o-5: the binder a call argument would be captured by once the call is inlined (opaque_inline): a binder of
/// the template or, transitively, of an opaque call inside it, whose own template is inlined with it.
fn x_opq_captured(
    e: &Expr,
    names: &HashSet<String>,
    memo: &HashMap<String, Expr>,
) -> Option<(String, String)> {
    if let Some(q) = x_captured_quant(e, names) {
        return Some((q.var.clone(), q.kind.clone()));
    }
    let mut found = None;
    x_opq_calls(e, &mut |c| {
        if found.is_none() {
            if let Some(t) = memo.get(&c.name) {
                found = x_opq_captured(t, names, memo);
            }
        }
    });
    found
}

fn x_opq_calls(e: &Expr, f: &mut impl FnMut(&Call)) {
    if let Expr::Call(c) = e {
        if c.opaque_c {
            f(c);
        }
    }
    for child in crate::refine::kids(e) {
        x_opq_calls(child, f);
    }
}

fn x_captured_quant<'a>(e: &'a Expr, names: &HashSet<String>) -> Option<&'a Quant> {
    if let Expr::Quant(q) = e {
        if names.contains(&q.var) {
            return Some(q);
        }
    }
    crate::refine::kids(e)
        .into_iter()
        .find_map(|child| x_captured_quant(child, names))
}

fn plain_struct<'a>(
    ty: &GType,
    lookup: &impl Fn(&str) -> Option<&'a StructDecl>,
) -> Option<&'a StructDecl> {
    if ty.owner.is_some() || !ty.args.is_empty() {
        return None;
    }
    lookup(&ty.name).filter(|s| s.tparams.is_empty())
}

#[derive(Clone)]
pub enum InvariantStep {
    Field(String, GType),
    Some(GType),
    Ok(GType),
    Err(GType),
    VariantField(GType, String, String, GType),
}

impl InvariantStep {
    fn ty(&self) -> &GType {
        match self {
            Self::Field(_, ty)
            | Self::Some(ty)
            | Self::Ok(ty)
            | Self::Err(ty)
            | Self::VariantField(_, _, _, ty) => ty,
        }
    }
}

fn invariant_positions<'a>(
    ty: &GType,
    lookup: &impl Fn(&str) -> Option<&'a TypeDecl>,
) -> (Option<&'a StructDecl>, Vec<InvariantStep>) {
    if ty.owner.is_some() {
        return (None, Vec::new());
    }
    match (ty.name.as_str(), ty.args.as_slice()) {
        ("option", [payload]) => return (None, vec![InvariantStep::Some(payload.clone())]),
        ("result", [ok, err]) => {
            return (
                None,
                vec![
                    InvariantStep::Ok(ok.clone()),
                    InvariantStep::Err(err.clone()),
                ],
            )
        }
        _ => {}
    }
    match lookup(&ty.name) {
        Some(TypeDecl::Struct(s)) => {
            let Ok(mapping) = bind_args(&decl_owner(&s.name), s.tparams.len(), &ty.args) else {
                return (None, Vec::new());
            };
            let fields = s
                .fields
                .iter()
                .map(|f| {
                    InvariantStep::Field(
                        f.name.clone(),
                        substitute(&GType::from_key(&f.ty), &mapping),
                    )
                })
                .collect();
            (
                Some(s).filter(|s| !s.invariants.is_empty() && s.tparams.is_empty()),
                fields,
            )
        }
        Some(TypeDecl::Enum(e)) => {
            let Ok(mapping) = bind_args(&decl_owner(&e.name), e.tparams.len(), &ty.args) else {
                return (None, Vec::new());
            };
            let mapping = &mapping;
            let fields = e
                .variants
                .iter()
                .flat_map(|v| {
                    v.fields.iter().map(|f| {
                        InvariantStep::VariantField(
                            ty.clone(),
                            v.name.clone(),
                            f.name.clone(),
                            substitute(&GType::from_key(&f.ty), mapping),
                        )
                    })
                })
                .collect();
            (None, fields)
        }
        _ => (None, Vec::new()),
    }
}

fn reaches<'a>(
    ty: &GType,
    lookup: &impl Fn(&str) -> Option<&'a TypeDecl>,
    memo: &mut HashMap<GType, Option<&'a StructDecl>>,
) -> Option<&'a StructDecl> {
    if let Some(&found) = memo.get(ty) {
        return found;
    }
    let mut seen = HashSet::new();
    let mut todo = vec![ty.clone()];
    let mut found = None;
    while let Some(cur) = todo.pop() {
        if !seen.insert(cur.clone()) {
            continue;
        }
        if let Some(&cached) = memo.get(&cur) {
            if cached.is_some() {
                found = cached;
                break;
            }
            continue;
        }
        let (owner, steps) = invariant_positions(&cur, lookup);
        if owner.is_some() {
            found = owner;
            break;
        }
        todo.extend(steps.iter().rev().map(|step| step.ty().clone()));
    }
    memo.insert(ty.clone(), found);
    found
}

/// Structs owning effective clauses, in preorder, with their paths from the root.
pub fn effective_invariant_structs<'a>(
    ty: &GType,
    lookup: &impl Fn(&str) -> Option<&'a TypeDecl>,
) -> Vec<(&'a StructDecl, Vec<InvariantStep>)> {
    fn visit<'a>(
        ty: &GType,
        lookup: &impl Fn(&str) -> Option<&'a TypeDecl>,
        seen: &mut HashSet<GType>,
        memo: &mut HashMap<GType, Option<&'a StructDecl>>,
        path: &mut Vec<InvariantStep>,
        out: &mut Vec<(&'a StructDecl, Vec<InvariantStep>)>,
    ) {
        if seen.contains(ty) || reaches(ty, lookup, memo).is_none() {
            return;
        }
        seen.insert(ty.clone());
        let (owner, steps) = invariant_positions(ty, lookup);
        if let Some(s) = owner {
            out.push((s, path.clone()));
        }
        for step in steps {
            let next = step.ty().clone();
            path.push(step);
            visit(&next, lookup, seen, memo, path, out);
            path.pop();
        }
        seen.remove(ty);
    }
    let mut out = Vec::new();
    visit(
        ty,
        lookup,
        &mut HashSet::new(),
        &mut HashMap::new(),
        &mut Vec::new(),
        &mut out,
    );
    out
}

fn x_record(ty: &GType, decls: &HashMap<String, TypeDecl>) -> bool {
    ty.owner.is_none()
        && ty.args.is_empty()
        && matches!(decls.get(&ty.name), Some(TypeDecl::Struct(s)) if !s.is_handle())
}

fn x_enum(ty: &GType, decls: &HashMap<String, TypeDecl>) -> bool {
    ty.owner.is_none()
        && ty.args.is_empty()
        && matches!(decls.get(&ty.name), Some(TypeDecl::Enum(e)) if e.tparams.is_empty())
}

fn x_sig_reason(f: &Function, decls: &HashMap<String, TypeDecl>) -> Option<String> {
    if !f.tparams.is_empty() {
        return Some("it is generic".into());
    }
    if f.params.iter().any(|p| p.mode_pos.is_some() || p.take) {
        return Some("it has an inout or take parameter".into());
    }
    // R-6p-5b (SD-LANG-1): a `usize` parameter expands like an `i64` one (R-6p-5a compares mix the two in contracts)
    // LMAPEI-C2: a `str` parameter expands like a `[u8]` one (its length and bytes; R-6-5)
    // R-6-2g (GAPFIX-14b S1e): a `Vec<String>` parameter reads as in a `requires` (len, v[i], bytes, string_eq)
    let ok = [
        i64t(),
        boolt(),
        GType::from_key("usize"),
        GType::array(),
        GType::array_u8(),
        GType::array_u16(),
        GType::array_bool(),
        strt(),
        GType::from_key("vec<string>"),
    ];
    if f.params.iter().any(|p| {
        let ty = GType::from_key(&p.ty);
        // R-6p-5f (GAPFIX-14b S1f): a scalar integer parameter of any width expands too (`fn sep(b: u8)`)
        // R-6-2g (GAPFIX-14b S1d): a non-generic user enum parameter expands; a `match` on it folds into
        // `is_variant` choices
        // Predicates are substituted before verification and runtime lowering.
        // A collection parameter permits the same reads as the inline formula.
        if f.pred && !f.opaque && ty.name == "vec" && ty.owner.is_none()
            && (crate::gtype::key_is_scalar_vec(&p.ty)
                || matches!(ty.args.as_slice(), [elem] if x_record(elem, decls) || x_enum(elem, decls))) {
            return false;
        }
        if ty.name == "option" && ty.owner.is_none() && !f.opaque && GType::from_key(&f.ret) == boolt() {
            if ty == GType::option() { return false; }
            if let [payload] = ty.args.as_slice() {
                if x_enum(payload, decls) && matches!(decls.get(&payload.name),
                    Some(TypeDecl::Enum(e)) if e.variants.iter().all(|v| v.fields.is_empty())) {
                    return false;
                }
            }
        }
        !ok.contains(&ty) && !x_record(&ty, decls) && !x_enum(&ty, decls) && !ty.int_width().is_some_and(|w| !w.is_char())
    }) {
        return Some("its parameters are not all i64, usize, bool, arrays of i64, u8 or bool, Vec<String>, structs or enums".into());
    }
    let ret = GType::from_key(&f.ret);
    if ret != boolt() && !ret.int_width().is_some_and(|w| !w.is_char()) {
        return Some("it does not return bool or an integer".into());
    }
    // R-6-2e (GAPFIX-14b S1c): a function with `requires` expands; x_guarded keeps each requires as a domain
    if f.decreases.is_some() {
        return Some("it has decreases".into());
    }
    if f.cost.is_some() {
        return Some("it has a cost clause".into());
    }
    None
}

/// R-6-2h (GAPFIX-14b S5): the signature of a function a contract may apply as its ensures-symbol: not generic, values
/// in (no inout or take), scalar, array, str or Vec<String> parameters, a bool or integer result, no cost clause.
fn x_sym_sig(f: &Function, tt: &TypeTable) -> bool {
    let ok = [
        i64t(),
        boolt(),
        GType::from_key("usize"),
        GType::array(),
        GType::array_u8(),
        GType::array_u16(),
        GType::array_bool(),
        strt(),
        GType::from_key("vec<string>"),
    ];
    let ret = GType::from_key(&f.ret);
    f.tparams.is_empty()
        && f.cost.is_none()
        && f.params.iter().all(|p| {
            p.mode_pos.is_none() && !p.take && {
                let ty = GType::from_key(&p.ty);
                ok.contains(&ty)
                    || ty.int_width().is_some_and(|w| !w.is_char())
                    || crate::llvmgen::fieldless_enum(tt, &p.ty)
            }
        })
        && (ret == i64t()
            || ret == boolt()
            || ret
                .int_width()
                .is_some_and(|w| !w.is_char() && w.bits <= 64))
}

/// R-6-2e (GAPFIX-14b S1c): the body of a function with `requires` R expands as `if R { body } else { return U; }`,
/// U an expression whose domain is false (`1 / 0`), so every application proves R on its own path
/// (`verify/contract_domain`) and a run-time `requires` that reaches it with R false stops as undefined. A
/// callee's `requires` stays an obligation even when the folded body no longer names the parameter it constrains.
/// the undefined value U of x_guarded: `1 / 0`, or `1 / 0 == 0` for a bool result
fn x_is_undef(e: &Expr) -> bool {
    let lit = |e: &Expr, v: &str| matches!(e, Expr::IntLit(x) if x.value == v);
    match e {
        Expr::Binary(b) if b.op == "/" => lit(&b.left, "1") && lit(&b.right, "0"),
        Expr::Binary(b) if b.op == "==" => x_is_undef(&b.left) && lit(&b.right, "0"),
        _ => false,
    }
}

fn x_guarded(f: &Function) -> Vec<Stmt> {
    // Code-body divisions keep truncating semantics when embedded in a contract.
    // Written requires, predicates and the synthetic undefined branch use contract arithmetic.
    fn mark(e: &mut Expr) {
        match e {
            Expr::Binary(b) => {
                if b.op == "/" {
                    b.op = "@div".into();
                }
                if b.op == "%" {
                    b.op = "@rem".into();
                }
                mark(&mut b.left);
                mark(&mut b.right);
            }
            Expr::Unary(u) => mark(&mut u.operand),
            Expr::Call(c) => c.args.iter_mut().for_each(mark),
            Expr::FieldAccess(f) => mark(&mut f.base),
            Expr::Index(i) => {
                i.ty = Some("@code".into());
                mark(&mut i.array);
                mark(&mut i.index);
            }
            _ => {}
        }
    }
    fn mark_body(stmts: &mut [Stmt]) {
        for stmt in stmts {
            match stmt {
                Stmt::Let(l) if !l.ghost => mark(&mut l.value),
                Stmt::Return(r) => {
                    if let Some(v) = &mut r.value {
                        mark(v);
                    }
                }
                Stmt::If(i) => {
                    mark(&mut i.cond);
                    mark_body(&mut i.then);
                    mark_body(&mut i.els);
                }
                Stmt::Match(m) => {
                    mark(&mut m.scrutinee);
                    for arm in &mut m.arms {
                        mark_body(&mut arm.body);
                    }
                }
                _ => {}
            }
        }
    }
    let mut body = f.body.clone();
    if !f.pred && !f.lemma {
        mark_body(&mut body);
    }
    let Some(first) = f.requires.first() else {
        return body;
    };
    let (line, col) = (first.line(), first.col());
    let cond = f.requires[1..].iter().fold(first.clone(), |a, b| {
        Expr::Binary(Binary {
            line,
            col,
            op: "&&".into(),
            left: Box::new(a),
            right: Box::new(b.clone()),
            ty: None,
        })
    });
    let int = |v: &str| {
        Expr::IntLit(crate::ast::IntLit {
            line,
            col,
            value: v.into(),
            ty: None,
            kind: Default::default(),
        })
    };
    let mut undef = Expr::Binary(Binary {
        line,
        col,
        op: "/".into(),
        left: Box::new(int("1")),
        right: Box::new(int("0")),
        ty: None,
    });
    if GType::from_key(&f.ret) == boolt() {
        undef = Expr::Binary(Binary {
            line,
            col,
            op: "==".into(),
            left: Box::new(undef),
            right: Box::new(int("0")),
            ty: None,
        });
    }
    vec![Stmt::If(If {
        capacity_guard: false,
        line,
        col,
        cond,
        then: body,
        els: vec![Stmt::Return(Return {
            line,
            col,
            value: Some(undef),
        })],
    })]
}

// Share the statement match checks and binder substitution for a returned Option match.
fn x_return_match(c: &Call) -> Match {
    let mut m = ValueMatch::as_match(c);
    for (a, value) in m.arms.iter_mut().zip(&c.args[1..]) {
        a.body = vec![Stmt::Return(Return {
            line: a.line,
            col: a.col,
            value: Some(value.clone()),
        })];
    }
    m
}

fn x_scan_block(f: &Function, stmts: &[Stmt], checker: &Checker) -> Option<String> {
    for (i, st) in stmts.iter().enumerate() {
        match st {
            Stmt::Let(l) if l.ghost => {}
            Stmt::Let(l) => {
                let t = GType::from_key(&l.ty);
                if l.is_place() || l.mutable || l.refine.is_some() || (t != i64t() && t != boolt())
                {
                    return Some(X_R_STMT.into());
                }
                if let Some(r) = x_scan_expr(&l.value, checker) {
                    return Some(r);
                }
            }
            Stmt::Return(r) => {
                return match &r.value {
                    None => Some(X_R_STMT.into()),
                    Some(Expr::Call(c))
                        if ValueMatch::matches(c)
                            && ValueMatch::arms(c).iter().all(|a| {
                                a.enum_name.is_none()
                                    && matches!(a.ctor.as_str(), "Some" | "None")
                                    && a.pats.iter().all(Option::is_none)
                            }) =>
                    {
                        x_scan_block(f, &[Stmt::Match(x_return_match(c))], checker)
                    }
                    Some(v) => x_scan_expr(v, checker),
                };
            }
            Stmt::If(x) => {
                // LMAPEI-C1: an `i64` function may branch too; its branches fold into a contract-only choice
                // (`@value_if`, encoded as a z3 `ite`), a `bool` function's into `&&`/`||`
                if let Some(r) =
                    x_scan_expr(&x.cond, checker).or_else(|| x_scan_block(f, &x.then, checker))
                {
                    return Some(r);
                }
                return if !x.els.is_empty() {
                    x_scan_block(f, &x.els, checker)
                } else {
                    x_scan_block(f, &stmts[i + 1..], checker)
                };
            }
            // R-6-2g (GAPFIX-14b S1d): a plain `match` on a user enum whose every arm ends in return folds into a
            // chain of `is_variant` choices; its binders read the payload with `variant_field` under the arm's tag
            Stmt::Match(m)
                if m.form == MatchForm::Match
                    && !m.arms.is_empty()
                    && m.arms.iter().all(|a| {
                        (a.enum_name.as_deref().is_some_and(|e| !e.is_empty())
                    // Only admit matches the Option folder can type. Otherwise keep the
                    // ensures-symbol fallback, including for matches on Some(E::Unit).
                    || a.enum_name.is_none() && matches!(a.ctor.as_str(), "Some" | "None")
                        && f.ret == "bool" && matches!(&m.scrutinee, Expr::Var(v)
                            if f.params.iter().any(|p| p.name == v.name && p.ty == "option")))
                            && a.pats.iter().all(Option::is_none)
                            && arm_guard_of(&a.body).is_none()
                    })
                    && !Checker::has_ext_pattern(
                        m.arms
                            .iter()
                            .map(|a| (a.ctor.as_str(), a.binders.as_slice())),
                    ) =>
            {
                return x_scan_expr(&m.scrutinee, checker).or_else(|| {
                    m.arms
                        .iter()
                        .find_map(|a| x_scan_block(f, &a.body, checker))
                });
            }
            _ => return Some(X_R_STMT.into()),
        }
    }
    Some("an if branch does not end in return".into())
}

fn x_scan_expr(e: &Expr, checker: &Checker) -> Option<String> {
    match e {
        Expr::IntLit(_) | Expr::BoolLit(_) | Expr::Var(_) => None,
        // R-6-2e (GAPFIX-14b S1a): a string literal is the constant byte term a contract literal already is
        Expr::StrLit(_) => None,
        Expr::Unary(u) if u.op != "?" => x_scan_expr(&u.operand, checker),
        Expr::Binary(b) => x_scan_expr(&b.left, checker).or_else(|| x_scan_expr(&b.right, checker)),
        Expr::Index(x) => x_scan_expr(&x.array, checker).or_else(|| x_scan_expr(&x.index, checker)),
        Expr::FieldAccess(_) | Expr::Quant(_) => crate::refine::kids(e)
            .into_iter()
            .find_map(|child| x_scan_expr(child, checker)),
        // A constant Some(E::Unit) contains no names to substitute.
        Expr::Ctor(x)
            if x.name == "Some"
                && matches!(x.arg.as_deref(), Some(Expr::EnumCtor(v)) if v.args.is_empty()) =>
        {
            None
        }
        // R-6w-3 (GAPFIX-14b S2): a value `if` expands like the contract `ite` it is
        Expr::Call(c) if ValueIf::matches(c) => c.args.iter().find_map(|a| x_scan_expr(a, checker)),
        Expr::Call(c) if crate::ast::ValueMatch::matches(c) => {
            Some("it uses a value `match`".into())
        }
        Expr::Call(c) => {
            // R-6-2a (SD-LANG-16, gap 56): the contract-only option observers expand like the contract that holds them
            // A costed helper cannot expand. Classify its caller before
            // building templates so eligible wrappers use their ensures.
            if checker.funcs.get(&c.name).is_some_and(|f| f.has_cost) {
                return Some(format!("it calls {} with a cost clause", c.name));
            }
            if checker
                .funcs
                .get(&c.name)
                .is_some_and(|f| !f.tparams.is_empty())
            {
                return Some(format!("it calls the generic function {}", c.name));
            }
            if checker
                .funcs
                .get(&c.name)
                .is_some_and(|f| f.ret.int_width().is_none() && f.ret != boolt() && !f.foreign)
            {
                return Some(format!(
                    "it calls {} returning an aggregate or other non-expandable type",
                    c.name
                ));
            }
            if checker.funcs.contains_key(&c.name)
                || c.name == "len"
                || is_bit_builtin(&c.name)
                || matches!(
                    c.name.as_str(),
                    "load_be"
                        | "load_le"
                        | "utf8_valid"
                        | "utf8_valid_span"
                        | "is_some"
                        | "some_val"
                        | "string_eq"
                        | "str_cmp"
                        | "div_euclid"
                        | "rem_euclid"
                        | "eq_range"
                )
                || crate::intwidth::of(&c.name).is_some_and(|w| !w.is_char())
            {
                c.args.iter().enumerate().find_map(|(i, a)| {
                    let literal_bytes = matches!(a, Expr::StrLit(_))
                        && checker.funcs.get(&c.name).is_some_and(|f| {
                            !f.foreign
                                && f.params
                                    .get(i)
                                    .is_some_and(|p| *p == GType::array_u8() || *p == strt())
                                && !f.inout[i]
                                && !checker.takes[&c.name][i]
                        });
                    if literal_bytes {
                        None
                    } else {
                        x_scan_expr(a, checker)
                    }
                })
            } else {
                Some(format!("it calls {}", c.name))
            }
        }
        _ => Some(X_R_EXPR.into()),
    }
}

fn x_size(e: &Expr) -> usize {
    match e {
        Expr::Unary(u) => 1 + x_size(&u.operand),
        Expr::Binary(b) => 1 + x_size(&b.left) + x_size(&b.right),
        Expr::Index(x) => 1 + x_size(&x.array) + x_size(&x.index),
        Expr::Call(c) => 1 + c.args.iter().map(x_size).sum::<usize>(),
        Expr::FieldAccess(x) => 1 + x_size(&x.base),
        Expr::IsVariant(x) => 1 + x_size(&x.value),
        Expr::VariantField(x) => 1 + x_size(&x.value),
        // GAPFIX-14b2 audit A1: a constructor argument is copied into every arm's tag test and field read
        Expr::Ctor(x) => 1 + x.arg.as_deref().map_or(0, x_size),
        Expr::EnumCtor(x) => 1 + x.args.iter().map(x_size).sum::<usize>(),
        Expr::StructLit(x) => 1 + x.fields.iter().map(|f| x_size(&f.value)).sum::<usize>(),
        Expr::Quant(x) => {
            1 + x_size(&x.lo)
                + x_size(&x.hi)
                + x_size(&x.body)
                + x.triggers.iter().map(x_size).sum::<usize>()
        }
        _ => 1,
    }
}

fn x_sized(line: i64, col: i64, n: &str, e: &Expr) -> Res<()> {
    if x_size(e) > X_MAX {
        return Err(terr(
            line,
            col,
            "call_in_contract",
            format!(
                "function {} cannot be expanded in a contract: its expansion is too large",
                n
            ),
            X_FIX,
        ));
    }
    Ok(())
}

/// e with every let name replaced by its folded value
fn x_subst(e: &Expr, env: &HashMap<String, Expr>) -> Expr {
    match e {
        Expr::Var(v) if env.contains_key(&v.name) => env[&v.name].clone(),
        Expr::Unary(u) => Expr::Unary(Unary {
            line: u.line,
            col: u.col,
            op: u.op.clone(),
            operand: Box::new(x_subst(&u.operand, env)),
            ty: u.ty.clone(),
        }),
        Expr::Binary(b) => Expr::Binary(Binary {
            line: b.line,
            col: b.col,
            op: b.op.clone(),
            left: Box::new(x_subst(&b.left, env)),
            right: Box::new(x_subst(&b.right, env)),
            ty: b.ty.clone(),
        }),
        Expr::Index(x) => Expr::Index(Index {
            line: x.line,
            col: x.col,
            array: Box::new(x_subst(&x.array, env)),
            index: Box::new(x_subst(&x.index, env)),
            ty: x.ty.clone(),
        }),
        Expr::FieldAccess(x) => Expr::FieldAccess(FieldAccess {
            base: Box::new(x_subst(&x.base, env)),
            ..x.clone()
        }),
        Expr::Ctor(x) => Expr::Ctor(Ctor {
            arg: x.arg.as_ref().map(|a| Box::new(x_subst(a, env))),
            ..x.clone()
        }),
        Expr::StructLit(x) => Expr::StructLit(StructLit {
            fields: x
                .fields
                .iter()
                .map(|f| FieldInit {
                    value: x_subst(&f.value, env),
                    ..f.clone()
                })
                .collect(),
            ..x.clone()
        }),
        Expr::EnumCtor(x) => Expr::EnumCtor(EnumCtor {
            args: x.args.iter().map(|a| x_subst(a, env)).collect(),
            ..x.clone()
        }),
        Expr::Quant(x) => Expr::Quant(Quant {
            lo: Box::new(x_subst(&x.lo, env)),
            hi: Box::new(x_subst(&x.hi, env)),
            // R03L: a name bound by the quantifier is never replaced inside its body
            body: Box::new(if env.contains_key(&x.var) {
                let mut inner = env.clone();
                inner.remove(&x.var);
                x_subst(&x.body, &inner)
            } else {
                x_subst(&x.body, env)
            }),
            // R-6-3: the triggers are substituted like the body
            triggers: x
                .triggers
                .iter()
                .map(|t| {
                    if env.contains_key(&x.var) {
                        let mut inner = env.clone();
                        inner.remove(&x.var);
                        x_subst(t, &inner)
                    } else {
                        x_subst(t, env)
                    }
                })
                .collect(),
            ..x.clone()
        }),
        Expr::Call(c) => Expr::Call(Call {
            line: c.line,
            col: c.col,
            name: c.name.clone(),
            args: c.args.iter().map(|a| x_subst(a, env)).collect(),
            ty: c.ty.clone(),
            targs: c.targs.clone(),
            inst: c.inst.clone(),
            old: c.old.clone(),
            opaque_c: c.opaque_c,
            ens_c: c.ens_c,
        }),
        Expr::IsVariant(x) => Expr::IsVariant(IsVariant {
            value: Box::new(x_subst(&x.value, env)),
            ..x.clone()
        }),
        Expr::VariantField(x) => Expr::VariantField(VariantField {
            value: Box::new(x_subst(&x.value, env)),
            ..x.clone()
        }),
        _ => e.clone(),
    }
}

/// if c { t } else { el } over bool values, short-circuit form (nodes at the if's position)
fn x_join(line: i64, col: i64, c: Expr, t: Expr, el: Expr) -> Expr {
    let b = Some(boolt().to_key());
    let un = |x: Expr| {
        Expr::Unary(Unary {
            line,
            col,
            op: "!".into(),
            operand: Box::new(x),
            ty: b.clone(),
        })
    };
    let bin = |op: &str, l: Expr, r: Expr| {
        Expr::Binary(Binary {
            line,
            col,
            op: op.into(),
            left: Box::new(l),
            right: Box::new(r),
            ty: b.clone(),
        })
    };
    match (&t, &el) {
        (Expr::BoolLit(x), _) if !x.value => bin("&&", un(c), el),
        (Expr::BoolLit(x), _) if x.value => bin("||", c, el),
        (_, Expr::BoolLit(x)) if !x.value => bin("&&", c, t),
        (_, Expr::BoolLit(x)) if x.value => bin("||", un(c), t),
        _ => {
            let mut choice = ValueIf::expr(line, col, c, t, el);
            set_ty(&mut choice, &boolt());
            choice
        }
    }
}

/// The template with each parameter replaced by a copy of the checked argument; every template node takes the call
/// site's position (the arguments keep theirs).
fn x_instantiate(tpl: &Expr, pnames: &[String], args: &[Expr], line: i64, col: i64) -> Expr {
    match tpl {
        Expr::Var(v) => match pnames.iter().position(|p| *p == v.name) {
            Some(k) => args[k].clone(),
            None => Expr::Var(Var {
                line,
                col,
                name: v.name.clone(),
                ty: v.ty.clone(),
            }),
        },
        Expr::IntLit(x) => Expr::IntLit(IntLit {
            line,
            col,
            value: x.value.clone(),
            ty: x.ty.clone(),
            kind: x.kind.clone(),
        }),
        Expr::BoolLit(x) => Expr::BoolLit(BoolLit {
            line,
            col,
            value: x.value,
            ty: x.ty.clone(),
        }),
        Expr::Unary(u) => Expr::Unary(Unary {
            line,
            col,
            op: u.op.clone(),
            operand: Box::new(x_instantiate(&u.operand, pnames, args, line, col)),
            ty: u.ty.clone(),
        }),
        Expr::Binary(b) => Expr::Binary(Binary {
            line,
            col,
            op: b.op.clone(),
            left: Box::new(x_instantiate(&b.left, pnames, args, line, col)),
            right: Box::new(x_instantiate(&b.right, pnames, args, line, col)),
            ty: b.ty.clone(),
        }),
        Expr::Index(x) => Expr::Index(Index {
            line,
            col,
            array: Box::new(x_instantiate(&x.array, pnames, args, line, col)),
            index: Box::new(x_instantiate(&x.index, pnames, args, line, col)),
            ty: x.ty.clone(),
        }),
        Expr::FieldAccess(x) => Expr::FieldAccess(FieldAccess {
            line,
            col,
            base: Box::new(x_instantiate(&x.base, pnames, args, line, col)),
            ..x.clone()
        }),
        Expr::Quant(x) => Expr::Quant(Quant {
            line,
            col,
            lo: Box::new(x_instantiate(&x.lo, pnames, args, line, col)),
            hi: Box::new(x_instantiate(&x.hi, pnames, args, line, col)),
            // R03L: a name bound by the quantifier is never replaced inside its body
            body: Box::new(if pnames.contains(&x.var) {
                let inner: Vec<String> = pnames
                    .iter()
                    .map(|p| {
                        if *p == x.var {
                            String::new()
                        } else {
                            p.clone()
                        }
                    })
                    .collect();
                x_instantiate(&x.body, &inner, args, line, col)
            } else {
                x_instantiate(&x.body, pnames, args, line, col)
            }),
            // R-6-3: the triggers are substituted like the body (the binder is never replaced)
            triggers: x
                .triggers
                .iter()
                .map(|t| {
                    if pnames.contains(&x.var) {
                        let inner: Vec<String> = pnames
                            .iter()
                            .map(|p| {
                                if *p == x.var {
                                    String::new()
                                } else {
                                    p.clone()
                                }
                            })
                            .collect();
                        x_instantiate(t, &inner, args, line, col)
                    } else {
                        x_instantiate(t, pnames, args, line, col)
                    }
                })
                .collect(),
            ..x.clone()
        }),
        Expr::Call(c) => Expr::Call(Call {
            line,
            col,
            name: c.name.clone(),
            args: c
                .args
                .iter()
                .map(|a| x_instantiate(a, pnames, args, line, col))
                .collect(),
            ty: c.ty.clone(),
            targs: c.targs.clone(),
            inst: c.inst.clone(),
            old: c.old.clone(),
            opaque_c: c.opaque_c,
            ens_c: c.ens_c,
        }),
        // R-6-2g (GAPFIX-14b S1d): the tag tests and payload reads of a folded `match` name the scrutinee too
        Expr::IsVariant(x) => Expr::IsVariant(IsVariant {
            line,
            col,
            value: Box::new(x_instantiate(&x.value, pnames, args, line, col)),
            ..x.clone()
        }),
        Expr::VariantField(x) => Expr::VariantField(VariantField {
            line,
            col,
            value: Box::new(x_instantiate(&x.value, pnames, args, line, col)),
            ..x.clone()
        }),
        _ => tpl.clone(),
    }
}

/// P13o (docs/L3_RESTRUCTURE_SPEC.md appendix P13o.1, check.py `opaque_inline`): after verification, every contract
/// application of an opaque function becomes its expansion, so the code generators see what P06 would have produced
/// (a run-time contract check evaluates the body). Idempotent: an inlined program has no opaque contract call left.
/// `verified` is false under `--no-verify`: no lemma was proved, so lemmas stay ordinary checked calls (R-6o-7).
pub fn opaque_inline(prog: &mut Program, mut g4: Option<&mut crate::modules::G4>, verified: bool) {
    crate::elem_touch::mark_proof_reads(prog); // GAPFIX-12 R-6f-9b: before ghost / lemma erasure and mono
    crate::traits::strip(prog, g4.as_deref_mut()); // P14 (SPEC 6z): conformance functions and trait stubs are proof-only
    if verified {
        strip_lemmas(prog, g4.as_deref_mut());
    }
    strip_ghosts(prog);
    if !prog.functions.iter().any(|f| f.opaque || f.ens_sym) {
        return;
    }
    opaque_inline_bodies(prog);
    // R-6o-5: an opaque pred is contract-only; with every contract application inlined, no code generator sees it
    if prog.functions.iter().any(|f| f.pred) {
        if let Some(g) = g4 {
            g.remove_preds(&prog.functions, true);
        }
        prog.functions.retain(|f| !f.pred);
    }
}

/// SD-LANG-9 (R-6o-7): after verification a `lemma fn` and every call statement of one are proof-only, so no code
/// generator sees them (the checker made each call a whole statement whose arguments run nothing).
fn strip_lemmas(prog: &mut Program, g4: Option<&mut crate::modules::G4>) {
    if !prog.functions.iter().any(|f| f.lemma) {
        return;
    }
    let names: HashSet<String> = prog
        .functions
        .iter()
        .filter(|f| f.lemma)
        .map(|f| f.name.clone())
        .collect();
    if let Some(g) = g4 {
        g.remove_fns(&prog.functions, |f| f.lemma);
    }
    prog.functions.retain(|f| !f.lemma);
    fn block(b: &mut Vec<Stmt>, names: &HashSet<String>) {
        b.retain(|st| !matches!(st, Stmt::ExprStmt(x) if matches!(&x.expr, Expr::Call(c) if names.contains(&c.name))));
        for st in b.iter_mut() {
            match st {
                Stmt::If(s) => {
                    block(&mut s.then, names);
                    block(&mut s.els, names);
                }
                Stmt::While(s) => block(&mut s.body, names),
                Stmt::ForMap(s) => block(&mut s.body, names),
                Stmt::Match(s) => s
                    .arms
                    .iter_mut()
                    .for_each(|arm| block(&mut arm.body, names)),
                _ => {}
            }
        }
    }
    for f in prog.functions.iter_mut() {
        block(&mut f.body, &names);
    }
}

/// R-6-5: erase ghost locals even under --no-verify. In that mode a lemma call
/// that needs an erased argument is also proof-only; other lemma calls stay.
fn strip_ghosts(prog: &mut Program) {
    fn block(stmts: &mut Vec<Stmt>, ghosts: &mut Vec<String>, lemmas: &HashSet<String>) {
        let outer = ghosts.len();
        stmts.retain_mut(|st| {
            match st {
                Stmt::Let(s) if s.ghost => {
                    ghosts.push(s.name.clone());
                    return false;
                }
                Stmt::ExprStmt(s) => {
                    if let Expr::Call(c) = &s.expr {
                        if lemmas.contains(&c.name)
                            && c.args.iter().any(|a| ghosts.iter().any(|n| mentions(a, n)))
                        {
                            return false;
                        }
                    }
                }
                Stmt::If(s) => {
                    block(&mut s.then, ghosts, lemmas);
                    block(&mut s.els, ghosts, lemmas);
                }
                Stmt::While(s) => block(&mut s.body, ghosts, lemmas),
                Stmt::ForMap(s) => block(&mut s.body, ghosts, lemmas),
                Stmt::Match(s) => {
                    for arm in &mut s.arms {
                        block(&mut arm.body, ghosts, lemmas);
                    }
                    block(&mut s.els, ghosts, lemmas);
                }
                _ => {}
            }
            true
        });
        ghosts.truncate(outer);
    }
    let lemmas = prog
        .functions
        .iter()
        .filter(|f| f.lemma)
        .map(|f| f.name.clone())
        .collect();
    for f in &mut prog.functions {
        block(&mut f.body, &mut Vec::new(), &lemmas);
    }
}

/// R-6-2h (GAPFIX-14b S5): the run-time form of an ensures-symbol application `F(args)`: `if G { F(args) } else { U }`,
/// G the argument ranges and F's requires over the arguments (the contract domain the proof discharged), U the
/// undefined value of x_guarded; the call is then a plain call of F's verified body (`opaque_c` cleared, idempotent).
fn x_sym_runtime(c: &Call, f: &Function, args: &[Expr]) -> Expr {
    let (line, col) = (c.line, c.col);
    let env: HashMap<String, Expr> = f
        .params
        .iter()
        .map(|p| p.name.clone())
        .zip(args.iter().cloned())
        .collect();
    let requires = f.requires.iter().map(|r| x_subst(r, &env));
    let mut call = c.clone();
    call.args = args.to_vec();
    call.opaque_c = false;
    call.ens_c = false;
    let call = Expr::Call(call);
    x_checked_call(
        line,
        col,
        f.params.iter().map(|p| p.ty.as_str()).zip(args),
        requires,
        call,
        &f.ret,
    )
}

// A mathematical contract argument may exceed its declared machine width.
// Preserve the R-6-2h domain when an integer call is expanded instead.
fn x_checked_call<'a>(
    line: i64,
    col: i64,
    args: impl Iterator<Item = (&'a str, &'a Expr)>,
    requires: impl Iterator<Item = Expr>,
    call: Expr,
    ret: &str,
) -> Expr {
    let int = |v: String| {
        Expr::IntLit(crate::ast::IntLit {
            line,
            col,
            value: v,
            ty: Some("i64".into()),
            kind: Default::default(),
        })
    };
    let bin = |op: &str, l: Expr, r: Expr, ty: &str| {
        Expr::Binary(Binary {
            line,
            col,
            op: op.into(),
            left: Box::new(l),
            right: Box::new(r),
            ty: Some(ty.into()),
        })
    };
    let mut guard: Vec<Expr> = Vec::new();
    for (p, a) in args {
        // GAPFIX-14b3 audit: every integer argument is range-checked (a quantifier binder of the parameter's type
        // ranges over i128 at run time)
        let Some(w) = crate::intwidth::of(p) else {
            continue;
        };
        guard.push(bin("<=", int(w.min.to_string()), a.clone(), "bool"));
        guard.push(bin("<=", a.clone(), int(w.max.to_string()), "bool"));
    }
    guard.extend(requires);
    let Some(first) = guard.first().cloned() else {
        return call;
    };
    let cond = guard[1..]
        .iter()
        .fold(first, |a, b| bin("&&", a, b.clone(), "bool"));
    let mut undef = bin("/", int("1".into()), int("0".into()), "i64");
    if ret == "bool" {
        undef = bin("==", undef, int("0".into()), "bool");
    }
    let mut v = crate::ast::ValueIf::expr(line, col, cond, call, undef);
    if let Expr::Call(vc) = &mut v {
        vc.ty = Some(ret.into());
    }
    v
}

type InlineDefs = HashMap<String, (Vec<String>, Option<Expr>, Option<Function>)>;

/// GAPFIX-14b3 audit: an opaque call left in a run-time guard (an opaque pred has no template) calls the function
fn x_plain_calls(e: &mut Expr) {
    match e {
        Expr::Call(x) => {
            x.opaque_c = false;
            x.args.iter_mut().for_each(x_plain_calls);
        }
        Expr::InoutArg(x) => x_plain_calls(&mut x.expr),
        Expr::Unary(x) => x_plain_calls(&mut x.operand),
        Expr::Binary(x) => {
            x_plain_calls(&mut x.left);
            x_plain_calls(&mut x.right);
        }
        Expr::Index(x) => {
            x_plain_calls(&mut x.array);
            x_plain_calls(&mut x.index);
        }
        Expr::Ctor(x) => {
            if let Some(a) = x.arg.as_mut() {
                x_plain_calls(a);
            }
        }
        Expr::Quant(x) => {
            x_plain_calls(&mut x.lo);
            x_plain_calls(&mut x.hi);
            x_plain_calls(&mut x.body);
        }
        Expr::StructLit(x) => x
            .fields
            .iter_mut()
            .for_each(|f| x_plain_calls(&mut f.value)),
        Expr::EnumCtor(x) => x.args.iter_mut().for_each(x_plain_calls),
        Expr::FieldAccess(x) => x_plain_calls(&mut x.base),
        Expr::IsVariant(x) => x_plain_calls(&mut x.value),
        Expr::VariantField(x) => x_plain_calls(&mut x.value),
        Expr::Spent(_)
        | Expr::Move(_)
        | Expr::IntLit(_)
        | Expr::BoolLit(_)
        | Expr::StrLit(_)
        | Expr::Var(_) => {}
    }
}

fn opaque_inline_bodies(prog: &mut Program) {
    let defs: InlineDefs = prog
        .functions
        .iter()
        .filter(|f| f.opaque || f.ens_sym)
        .map(|f| {
            (
                f.name.clone(),
                (
                    f.params.iter().map(|p| p.name.clone()).collect(),
                    f.x_auto.clone(),
                    f.ens_sym.then(|| Function {
                        body: Vec::new(),
                        ..f.clone()
                    }),
                ),
            )
        })
        .collect();
    fn ex(e: &mut Expr, d: &InlineDefs) {
        if let Expr::Call(c) = e {
            if c.opaque_c {
                if let Some((_, _, Some(f))) = d.get(&c.name) {
                    let mut args = c.args.clone();
                    for a in args.iter_mut() {
                        ex(a, d);
                    }
                    *e = x_sym_runtime(c, f, &args);
                    // GAPFIX-14b3 audit: F's copied requires may apply opaque preds or other ensures symbols; they
                    // need the same rewrite (their own guards, inlined bodies)
                    if let Expr::Call(vc) = e {
                        if vc.args.len() == 3 {
                            ex(&mut vc.args[0], d);
                            // an opaque pred without a template stays a plain call of the function
                            x_plain_calls(&mut vc.args[0]);
                        }
                    }
                    return;
                }
                if let Some((pn, Some(tpl), _)) = d.get(&c.name) {
                    for a in c.args.iter_mut() {
                        ex(a, d);
                    }
                    let env: HashMap<String, Expr> =
                        pn.iter().cloned().zip(c.args.iter().cloned()).collect();
                    let mut n = x_subst(tpl, &env);
                    ex(&mut n, d);
                    *e = n;
                    return;
                }
            }
        }
        match e {
            Expr::InoutArg(x) => {
                ex(&mut x.expr, d);
                for a in x.post_refine.iter_mut() {
                    ex(&mut a.cond, d);
                }
            }
            Expr::Unary(x) => ex(&mut x.operand, d),
            Expr::Binary(x) => {
                ex(&mut x.left, d);
                ex(&mut x.right, d);
            }
            Expr::Call(x) => x.args.iter_mut().for_each(|a| ex(a, d)),
            Expr::Index(x) => {
                ex(&mut x.array, d);
                ex(&mut x.index, d);
            }
            Expr::Ctor(x) => {
                if let Some(a) = x.arg.as_mut() {
                    ex(a, d);
                }
            }
            Expr::Quant(x) => {
                ex(&mut x.lo, d);
                ex(&mut x.hi, d);
                ex(&mut x.body, d);
                x.triggers.iter_mut().for_each(|t| ex(t, d));
            }
            Expr::StructLit(x) => x.fields.iter_mut().for_each(|f| ex(&mut f.value, d)),
            Expr::EnumCtor(x) => x.args.iter_mut().for_each(|a| ex(a, d)),
            Expr::FieldAccess(x) => ex(&mut x.base, d),
            Expr::IsVariant(x) => ex(&mut x.value, d),
            Expr::VariantField(x) => ex(&mut x.value, d),
            Expr::Spent(_)
            | Expr::Move(_)
            | Expr::IntLit(_)
            | Expr::BoolLit(_)
            | Expr::StrLit(_)
            | Expr::Var(_) => {}
        }
    }
    fn st(ss: &mut [Stmt], d: &InlineDefs) {
        for s in ss.iter_mut() {
            match s {
                Stmt::Par(x) => x.calls.iter_mut().for_each(|a| ex(a, d)),
                Stmt::Let(x) => ex(&mut x.value, d),
                Stmt::Assign(x) => ex(&mut x.value, d),
                Stmt::IndexAssign(x) => {
                    ex(&mut x.index, d);
                    ex(&mut x.value, d);
                }
                Stmt::If(x) => {
                    ex(&mut x.cond, d);
                    st(&mut x.then, d);
                    st(&mut x.els, d);
                }
                Stmt::While(x) => {
                    ex(&mut x.cond, d);
                    x.invariants.iter_mut().for_each(|a| ex(a, d));
                    ex(&mut x.decreases, d);
                    st(&mut x.body, d);
                }
                Stmt::ForMap(x) => {
                    ex(&mut x.place, d);
                    x.invariants.iter_mut().for_each(|a| ex(a, d));
                    st(&mut x.body, d);
                }
                Stmt::Break(_) | Stmt::Continue(_) => {}
                Stmt::Return(x) => {
                    if let Some(v) = x.value.as_mut() {
                        ex(v, d);
                    }
                }
                Stmt::Assert(x) => ex(&mut x.cond, d),
                Stmt::ExprStmt(x) => ex(&mut x.expr, d),
                Stmt::FieldAssign(x) => ex(&mut x.value, d),
                Stmt::Match(x) => {
                    ex(&mut x.scrutinee, d);
                    for a in x.arms.iter_mut() {
                        st(&mut a.body, d);
                    }
                }
            }
        }
    }
    for f in prog.functions.iter_mut() {
        f.requires.iter_mut().for_each(|e| ex(e, &defs));
        f.ensures.iter_mut().for_each(|e| ex(e, &defs));
        if let Some(e) = f.decreases.as_mut() {
            ex(e, &defs);
        }
        if let Some(e) = f.cost.as_mut() {
            ex(e, &defs);
        }
        st(&mut f.body, &defs);
    }
}

/// P6: a tuple literal takes its tuple type from the expected type (same arity); nested literals too.
fn resolve_tuple_lit(e: &mut Expr, ty: &GType) {
    let Expr::StructLit(lit) = e else { return };
    if lit.name != crate::gtype::TUPLE_PENDING || !ty.args.is_empty() {
        return;
    }
    let Some(comps) = crate::gtype::tuple_components(&ty.name) else {
        return;
    };
    if comps.len() != lit.fields.len() {
        return;
    }
    lit.name = ty.name.clone();
    for (f, k) in lit.fields.iter_mut().zip(comps.iter()) {
        resolve_tuple_lit(&mut f.value, &GType::from_key(k));
    }
}

/// P9a-6: one arm while a pattern match is lowered: the tests still open on named values (`""` is the scrutinee)
/// and the names it binds (`(name, value, type)`).
#[derive(Clone)]
struct PRow {
    tests: Vec<(String, GType, crate::ast::SubPat)>,
    binds: Vec<(String, String, GType)>,
    arm: usize,
}

impl PRow {
    fn add(&mut self, var: String, ty: GType, p: crate::ast::SubPat) {
        use crate::ast::SubPat;
        match p {
            SubPat::Wild => {}
            SubPat::Bind(n) => self.binds.push((n, var, ty)),
            SubPat::At(n, p) => {
                // P9a-7: `n @ p` binds the value and tests it
                self.binds.push((n, var.clone(), ty.clone()));
                self.add(var, ty, *p);
            }
            p => self.tests.push((var, ty, p)),
        }
    }
}

/// P9a-6: the decision tree of a lowered pattern match.
enum PNode {
    /// arm index and its bindings `(name, value, type)`
    Leaf(usize, Vec<(String, String, GType)>),
    /// a plain match on a named value (`""`: the scrutinee) with every constructor once: (enum, ctor, binders, tree)
    Match(String, Vec<(Option<String>, String, Vec<String>, PNode)>),
    /// `if v == lit { a } else { b }` (`if v { a } else { b }` for `bool`; `#false` swaps the branches)
    Test(String, crate::ast::SubPat, Box<PNode>, Box<PNode>),
    /// P9a-7: a guarded leaf: `if guard { arm } else { rest }` (the guard reads the arm's bindings)
    Guard(usize, Vec<(String, String, GType)>, Box<PNode>),
}

/// A local, a parameter or a field path rooted at one: reading it again has no effect and gives the same value.
/// SD-LANG-9 (R-6o-7): an argument a removed lemma call may drop: nothing in it runs code, moves or lends `inout`.
fn lemma_arg(e: &Expr) -> bool {
    match e {
        Expr::Var(_) | Expr::IntLit(_) | Expr::BoolLit(_) => true,
        Expr::FieldAccess(x) => lemma_arg(&x.base),
        Expr::Index(x) => lemma_arg(&x.array) && lemma_arg(&x.index),
        Expr::Unary(x) => lemma_arg(&x.operand),
        Expr::Binary(x) => lemma_arg(&x.left) && lemma_arg(&x.right),
        Expr::Call(x) => x.name == "len" && x.args.len() == 1 && lemma_arg(&x.args[0]),
        _ => false,
    }
}

fn is_plain_place(e: &Expr) -> bool {
    matches!(e, Expr::Var(_) | Expr::FieldAccess(_)) && place_root(e).is_some()
}

fn pat_var(line: i64, col: i64, name: &str) -> Expr {
    Expr::Var(Var {
        line,
        col,
        name: name.to_string(),
        ty: None,
    })
}

/// P9a-6: every name an arm body reads, moves, assigns or declares (a field keeps its source name in a decision-tree
/// case only when no arm that reaches the case without binding the field mentions that name). Over-approximating is
/// safe: a mentioned name only makes the field fresh.
fn pat_names_stmts(stmts: &[Stmt], out: &mut HashSet<String>) {
    crate::foreign_shim::walk_stmts(stmts, &mut |n| pat_names_node(n, out));
    pat_targets(stmts, out);
}

fn pat_names_expr(e: &Expr, out: &mut HashSet<String>) {
    crate::foreign_shim::walk_expr(e, &mut |n| pat_names_node(n, out));
}

fn pat_names_node(n: crate::foreign_shim::Node<'_>, out: &mut HashSet<String>) {
    use crate::foreign_shim::Node;
    match n {
        Node::Expr(Expr::Var(x)) => {
            out.insert(x.name.clone());
        }
        Node::Expr(Expr::Move(x)) => {
            out.insert(x.name.clone());
        }
        Node::Expr(Expr::Quant(x)) => {
            out.insert(x.var.clone());
        }
        // a value match spells its arm patterns (binder names) in the call name
        Node::Expr(Expr::Call(c)) if ValueMatch::matches(c) => {
            out.extend(
                c.name
                    .split(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
                    .filter(|s| !s.is_empty())
                    .map(String::from),
            );
        }
        Node::Let(l) => {
            out.insert(l.name.clone());
        }
        Node::ForMap(f) => {
            out.insert(f.key.clone());
            out.insert(f.val.clone());
        }
        _ => {}
    }
}

/// The names a match sub-pattern slot binds (nested variants included).
/// Record one path per source arm. Branch indices follow the emitted if/match,
/// including the branch swap used for a negative boolean test.
fn product_leaves(
    node: &PNode,
    path: &mut Vec<usize>,
    leaves: &mut [Option<(Vec<usize>, Vec<(String, String)>)>],
) {
    let mut descend = |index, child: &PNode| {
        path.push(index);
        product_leaves(child, path, leaves);
        path.pop();
    };
    match node {
        PNode::Leaf(k, binds) => {
            if leaves[*k].is_none() {
                leaves[*k] = Some((
                    path.clone(),
                    binds
                        .iter()
                        .filter(|(n, v, _)| n != v)
                        .map(|(n, v, _)| (v.clone(), n.clone()))
                        .collect(),
                ));
            }
        }
        PNode::Test(_, lit, yes, no) => {
            let a = usize::from(*lit == SubPat::Bool(false));
            descend(a, yes);
            descend(1 - a, no);
        }
        PNode::Match(_, arms) => {
            for (i, (_, _, _, child)) in arms.iter().enumerate() {
                descend(i, child);
            }
        }
        PNode::Guard(..) => unreachable!("tuple guards are rejected"),
    }
}

fn product_names(p: &SubPat, out: &mut Vec<String>) {
    match p {
        SubPat::Bind(n) => out.push(n.clone()),
        SubPat::At(n, q) => {
            out.push(n.clone());
            product_names(q, out);
        }
        SubPat::Variant(_, _, ps) => ps.iter().for_each(|p| product_names(p, out)),
        _ => {}
    }
}

pub(crate) fn pat_slot_names(slot: &str, out: &mut HashSet<String>) {
    fn go(p: &crate::ast::SubPat, out: &mut HashSet<String>) {
        match p {
            crate::ast::SubPat::Bind(n) => {
                out.insert(n.clone());
            }
            crate::ast::SubPat::At(n, q) => {
                out.insert(n.clone());
                go(q, out);
            }
            crate::ast::SubPat::Variant(_, _, subs) => subs.iter().for_each(|s| go(s, out)),
            _ => {}
        }
    }
    go(&crate::ast::SubPat::decode(slot), out);
}

pub(crate) fn pat_tuple_names(p: &TuplePat, out: &mut HashSet<String>) {
    match p {
        TuplePat::Bind(_, _, n, _) => {
            out.insert(n.clone());
        }
        TuplePat::Tuple(_, _, ps) => ps.iter().for_each(|q| pat_tuple_names(q, out)),
        TuplePat::Wild => {}
    }
}

/// Assignment targets and the names nested matches declare (binders, tuple patterns) or use in an `else` block,
/// which the shared walker does not report.
fn pat_targets(stmts: &[Stmt], out: &mut HashSet<String>) {
    for s in stmts {
        match s {
            Stmt::Assign(a) => {
                out.insert(a.name.clone());
            }
            Stmt::FieldAssign(a) => {
                out.insert(a.name.clone());
            }
            Stmt::IndexAssign(a) => {
                out.insert(a.name.clone());
            }
            Stmt::If(x) => {
                pat_targets(&x.then, out);
                pat_targets(&x.els, out);
            }
            Stmt::While(x) => pat_targets(&x.body, out),
            Stmt::ForMap(x) => pat_targets(&x.body, out),
            Stmt::Match(m) => {
                for a in &m.arms {
                    a.binders.iter().for_each(|b| pat_slot_names(b, out));
                    a.pats
                        .iter()
                        .flatten()
                        .for_each(|p| pat_tuple_names(p, out));
                    pat_targets(&a.body, out);
                }
                pat_names_stmts(&m.els, out);
            }
            _ => {}
        }
    }
}

fn pat_cond(line: i64, col: i64, v: Expr, lit: &crate::ast::SubPat) -> (Expr, bool) {
    use crate::ast::SubPat;
    match lit {
        SubPat::Bool(b) => (v, !*b),
        SubPat::Str(bytes) => {
            let lit = Expr::StrLit(StrLit {
                line,
                col,
                value: bytes.clone(),
                ty: None,
                empty: false,
            });
            (
                Expr::Binary(Binary {
                    line,
                    col,
                    op: "==".into(),
                    left: Box::new(v),
                    right: Box::new(lit),
                    ty: None,
                }),
                false,
            )
        }
        SubPat::Range(lo, hi) => {
            let lit = |s: &String| {
                Expr::IntLit(IntLit {
                    line,
                    col,
                    value: s.clone(),
                    ty: None,
                    kind: Default::default(),
                })
            };
            let bin = |op: &str, l, r| {
                Expr::Binary(Binary {
                    line,
                    col,
                    op: op.into(),
                    left: Box::new(l),
                    right: Box::new(r),
                    ty: None,
                })
            };
            (
                bin("&&", bin(">=", v.clone(), lit(lo)), bin("<=", v, lit(hi))),
                false,
            )
        }
        SubPat::Int(x) => {
            // a signed literal, as the parser folds `-N` (so `-9223372036854775808` stays in range)
            let lit = Expr::IntLit(IntLit {
                line,
                col,
                value: x.clone(),
                ty: None,
                kind: Default::default(),
            });
            (
                Expr::Binary(Binary {
                    line,
                    col,
                    op: "==".into(),
                    left: Box::new(v),
                    right: Box::new(lit),
                    ty: None,
                }),
                false,
            )
        }
        _ => unreachable!("a literal test"),
    }
}

/// P9a-6: the statements of a lowered pattern match; `bodies[k]` is arm k's body (its P8 tuple lets come from
/// `tuples[k]`).
fn pat_stmts(
    node: &PNode,
    scrut: &Expr,
    bodies: &[Vec<Stmt>],
    tuples: &[Vec<(String, TuplePat)>],
    guards: &[Option<Expr>],
    line: i64,
    col: i64,
) -> Result<Vec<Stmt>, PruvError> {
    Ok(match node {
        PNode::Leaf(k, binds) => {
            // P9a-8: a binder the tree names differently (another arm on the same payload bound it first) is
            // renamed in the arm body, as `pat_value` does, so the payload is never copied into a second local
            let mut out = Vec::new();
            let mut body = bodies[*k].clone();
            let mut renames = Vec::new();
            for (n, v, ty) in binds {
                match tuples[*k].iter().find(|(t, _)| t == n) {
                    Some((_, TuplePat::Tuple(l, c, ps))) => {
                        lower_arm_pat(v, ps, ty, *l, *c, &mut out)?
                    }
                    _ if n != v => renames.push((n.clone(), v.clone())),
                    _ => {}
                }
            }
            if !renames.is_empty() {
                // renaming only rewrites uses, so a body that declares the binder again would read the payload where
                // the source reads its own name: the shadow the copy `let n = v` used to report
                let decls = body_decls(&body);
                if let Some((n, _)) = renames.iter().find(|(n, _)| decls.contains(n)) {
                    return Err(terr(
                        line,
                        col,
                        "shadow",
                        format!("{} is already defined", n),
                        "use a new name",
                    ));
                }
            }
            rename_stmts_all(&mut body, &renames);
            out.extend(body);
            out
        }
        PNode::Match(v, arms) => {
            let mut ms = Vec::new();
            for (en, ctor, names, child) in arms {
                ms.push(MatchArm {
                    line,
                    col,
                    enum_name: en.clone(),
                    ctor: ctor.clone(),
                    binders: names.clone(),
                    body: pat_stmts(child, scrut, bodies, tuples, guards, line, col)?,
                    pats: Vec::new(),
                    pat_lets: 0,
                });
            }
            let scrutinee = if v.is_empty() {
                scrut.clone()
            } else {
                pat_var(line, col, v)
            };
            vec![Stmt::Match(Match {
                line,
                col,
                scrutinee,
                arms: ms,
                form: MatchForm::Match,
                els: Vec::new(),
                borrow: false,
                mutable_option: false,
            })]
        }
        PNode::Test(v, lit, a, b) => {
            // `""` is the scrutinee itself (row VP: a literal arm over an integer or `bool`)
            let tested = if v.is_empty() {
                scrut.clone()
            } else {
                pat_var(line, col, v)
            };
            let (cond, swap) = pat_cond(line, col, tested, lit);
            let (a, b) = (
                pat_stmts(a, scrut, bodies, tuples, guards, line, col)?,
                pat_stmts(b, scrut, bodies, tuples, guards, line, col)?,
            );
            let (then, els) = if swap { (b, a) } else { (a, b) };
            vec![Stmt::If(If {
                capacity_guard: false,
                line,
                col,
                cond,
                then,
                els,
            })]
        }
        PNode::Guard(k, binds, rest) => {
            let mut cond = guards[*k].clone().expect("a guarded arm");
            subst_binds(&mut cond, binds, &tuples[*k])?;
            let then = pat_stmts(
                &PNode::Leaf(*k, binds.clone()),
                scrut,
                bodies,
                tuples,
                guards,
                line,
                col,
            )?;
            let els = pat_stmts(rest, scrut, bodies, tuples, guards, line, col)?;
            vec![Stmt::If(If {
                capacity_guard: false,
                line: cond.line(),
                col: cond.col(),
                cond,
                then,
                els,
            })]
        }
    })
}

/// P9a-6: the value of a lowered value `match`: nested value matches and value `if`s; a leaf is its arm value
/// with each renamed binder replaced by the value it names.
fn pat_value(
    node: &PNode,
    scrut: &Expr,
    vals: &[Expr],
    tuples: &[Vec<(String, TuplePat)>],
    guards: &[Option<Expr>],
    line: i64,
    col: i64,
) -> Result<Expr, PruvError> {
    Ok(match node {
        PNode::Leaf(k, binds) => {
            let mut e = vals[*k].clone();
            subst_binds(&mut e, binds, &tuples[*k])?;
            e
        }
        PNode::Guard(k, binds, rest) => {
            let mut cond = guards[*k].clone().expect("a guarded arm");
            subst_binds(&mut cond, binds, &tuples[*k])?;
            let then = pat_value(
                &PNode::Leaf(*k, binds.clone()),
                scrut,
                vals,
                tuples,
                guards,
                line,
                col,
            )?;
            let els = pat_value(rest, scrut, vals, tuples, guards, line, col)?;
            ValueIf::expr(cond.line(), cond.col(), cond, then, els)
        }
        PNode::Match(v, arms) => {
            let scrutinee = if v.is_empty() {
                scrut.clone()
            } else {
                pat_var(line, col, v)
            };
            let mut out = Vec::new();
            for (en, ctor, names, child) in arms {
                out.push((
                    crate::ast::ValueArm {
                        enum_name: en.clone(),
                        ctor: ctor.clone(),
                        binders: names.clone(),
                        pats: Vec::new(),
                    },
                    pat_value(child, scrut, vals, tuples, guards, line, col)?,
                ));
            }
            crate::ast::ValueMatch::expr(line, col, scrutinee, out)
        }
        PNode::Test(v, lit, a, b) => {
            let tested = if v.is_empty() {
                scrut.clone()
            } else {
                pat_var(line, col, v)
            };
            let (cond, swap) = pat_cond(line, col, tested, lit);
            let (a, b) = (
                pat_value(a, scrut, vals, tuples, guards, line, col)?,
                pat_value(b, scrut, vals, tuples, guards, line, col)?,
            );
            let (then, els) = if swap { (b, a) } else { (a, b) };
            ValueIf::expr(line, col, cond, then, els)
        }
    })
}

/// P9a-6/P9a-7: replaces an arm's bound names in `e` (its value or guard) by the values they name: a renamed binder
/// by its field, a tuple pattern by component reads of its payload binder (scalars only, P9a-6c).
fn subst_binds(
    e: &mut Expr,
    binds: &[(String, String, GType)],
    tuples: &[(String, TuplePat)],
) -> Result<(), PruvError> {
    // P9a-8: substitution rewrites uses only, so a value match in the guard that binds an arm binder again would read
    // the payload: the shadow the unrenamed form reports
    let inner = nested_binders(e);
    if !inner.is_empty() {
        for (n, _, _) in binds {
            let mut names = HashSet::new();
            match tuples.iter().find(|(t, _)| t == n) {
                Some((_, p)) => pat_tuple_names(p, &mut names),
                None => {
                    names.insert(n.clone());
                }
            }
            if let Some(b) = names.iter().find(|b| inner.contains(*b)) {
                return Err(terr(
                    e.line(),
                    e.col(),
                    "shadow",
                    format!("{} is already defined", b),
                    "use a new name",
                ));
            }
        }
    }
    for (n, v, ty) in binds {
        if let Some((_, TuplePat::Tuple(_, _, ps))) = tuples.iter().find(|(t, _)| t == n) {
            let mut reads = Vec::new();
            tuple_reads(
                &pat_var(e.line(), e.col(), v),
                ps,
                ty,
                e.line(),
                e.col(),
                &mut reads,
            )?;
            reads.iter().for_each(|(n, r)| subst_var(e, n, r));
        } else if n != v {
            rename_var(e, n, v);
        }
    }
    Ok(())
}

/// P9a-7: the guard of a match arm (the marker `@arm_guard(g);` the parser puts in front of the body).
fn arm_guard_of(body: &[Stmt]) -> Option<&Expr> {
    match body.first() {
        Some(Stmt::ExprStmt(x)) => match &x.expr {
            Expr::Call(c) if c.name == crate::ast::ARM_GUARD => c.args.first(),
            _ => None,
        },
        _ => None,
    }
}

/// P9a-7: a guarded value-match arm `@arm_guard(g, e)` as `(Some(g), e)`.
fn value_guard_of(v: &Expr) -> (Option<&Expr>, &Expr) {
    match v {
        Expr::Call(c) if c.name == crate::ast::ARM_GUARD && c.args.len() == 2 => {
            (Some(&c.args[0]), &c.args[1])
        }
        _ => (None, v),
    }
}

/// P9a-8: the names statements declare (lets, nested match binders and tuple patterns, value-match binders, `for`
/// and map-loop variables, quantifier variables).
fn body_decls(stmts: &[Stmt]) -> HashSet<String> {
    use crate::foreign_shim::Node;
    fn arms(stmts: &[Stmt], out: &mut HashSet<String>) {
        for s in stmts {
            match s {
                Stmt::If(x) => {
                    arms(&x.then, out);
                    arms(&x.els, out);
                }
                Stmt::While(x) => {
                    if let Some(h) = &x.for_head {
                        out.insert(h.var.clone());
                    }
                    arms(&x.body, out);
                }
                Stmt::ForMap(x) => arms(&x.body, out),
                Stmt::Match(m) => {
                    for a in &m.arms {
                        a.binders.iter().for_each(|b| pat_slot_names(b, out));
                        a.pats
                            .iter()
                            .flatten()
                            .for_each(|p| pat_tuple_names(p, out));
                        arms(&a.body, out);
                    }
                    arms(&m.els, out);
                }
                _ => {}
            }
        }
    }
    let mut out = HashSet::new();
    crate::foreign_shim::walk_stmts(stmts, &mut |n| match n {
        Node::Let(l) => {
            out.insert(l.name.clone());
        }
        Node::ForMap(f) => {
            out.insert(f.key.clone());
            out.insert(f.val.clone());
        }
        Node::Expr(Expr::Quant(q)) => {
            out.insert(q.var.clone());
        }
        Node::Expr(e @ Expr::Call(c)) if ValueMatch::matches(c) => out.extend(nested_binders(e)),
        _ => {}
    });
    arms(stmts, &mut out);
    out
}

/// P9a-6c: the names the nested value matches of an arm value bind (variant slots, tuple patterns, slice binders).
fn nested_binders(e: &Expr) -> HashSet<String> {
    let mut out = HashSet::new();
    crate::foreign_shim::walk_expr(e, &mut |n| {
        if let crate::foreign_shim::Node::Expr(Expr::Call(c)) = n {
            if ValueMatch::matches(c) {
                for a in ValueMatch::arms(c) {
                    for (k, b) in a.binders.iter().enumerate() {
                        match a.pats.get(k).and_then(|p| p.as_ref()) {
                            Some(p) => pat_tuple_names(p, &mut out),
                            None => pat_slot_names(b, &mut out),
                        }
                    }
                    if let Some(Some(r)) = slice_arm_shape(&a.ctor) {
                        if !r.is_empty() {
                            out.insert(r.to_string());
                        }
                    }
                }
            }
        }
    });
    out
}

/// P9a-6c: the position of an index of `rest` that calls a function (it would run twice once guarded).
fn rest_index_effect(e: &Expr, rest: &str) -> Option<(i64, i64)> {
    let mut found = None;
    crate::foreign_shim::walk_expr(e, &mut |n| {
        if let crate::foreign_shim::Node::Expr(Expr::Index(x)) = n {
            if found.is_none() && matches!(&*x.array, Expr::Var(v) if v.name == rest) {
                crate::foreign_shim::walk_expr(&x.index, &mut |m| {
                    if let crate::foreign_shim::Node::Expr(Expr::Call(c)) = m {
                        // value `if`/`match` nodes are calls named `@..`; their own calls are visited as well
                        if found.is_none() && c.name != "len" && !c.name.starts_with('@') {
                            found = Some((c.line, c.col));
                        }
                    }
                });
            }
        }
    });
    found
}

/// P9a-6c: the names a tuple pattern binds, in source order (repeats kept, so a caller can report them).
fn tuple_pat_names(p: &TuplePat, out: &mut Vec<String>) {
    match p {
        TuplePat::Bind(_, _, n, _) => out.push(n.clone()),
        TuplePat::Tuple(_, _, ps) => ps.iter().for_each(|q| tuple_pat_names(q, out)),
        TuplePat::Wild => {}
    }
}

/// P9a-6c: the component reads `base.i.j` a tuple pattern of a value `match` arm binds, with the checks of the
/// statement form's `lower_arm_pat` (a tuple payload with as many components; scalar binders only).
fn tuple_reads(
    base: &Expr,
    ps: &[TuplePat],
    g: &GType,
    line: i64,
    col: i64,
    out: &mut Vec<(String, Expr)>,
) -> Result<(), PruvError> {
    let comps = if g.args.is_empty() {
        crate::gtype::tuple_components(&g.name)
    } else {
        None
    };
    let Some(comps) = comps else {
        return Err(terr(
            line,
            col,
            "tuple_pattern_type",
            format!("a tuple pattern needs a tuple payload, found {}", tn(g)),
            "bind the payload with a name",
        ));
    };
    if comps.len() != ps.len() {
        return Err(terr(
            line,
            col,
            "tuple_pattern_type",
            format!(
                "the pattern has {} components but {} has {}",
                ps.len(),
                tn(g),
                comps.len()
            ),
            "write one binder or `_` per component",
        ));
    }
    for (i, (p, k)) in ps.iter().zip(comps.iter()).enumerate() {
        let read = Expr::FieldAccess(FieldAccess {
            line,
            col,
            ty: None,
            field: i.to_string(),
            base: Box::new(base.clone()),
        });
        let kg = GType::from_key(k);
        let scalar =
            kg.args.is_empty() && (crate::intwidth::of(&kg.name).is_some() || kg.name == "bool");
        match p {
            TuplePat::Wild => {}
            TuplePat::Bind(_, _, name, _) => {
                if !scalar {
                    return Err(terr(line, col, "tuple_pattern_owned",
                        format!("the tuple pattern component {} has type {}; a match pattern binds only integer, bool \
                                 and char components", name, tn(&kg)),
                        "bind the whole tuple and destructure it with a let"));
                }
                out.push((name.clone(), read));
            }
            TuplePat::Tuple(_, _, inner) => tuple_reads(&read, inner, &kg, line, col, out)?,
        }
    }
    Ok(())
}

/// P9a-6c: in a value slice arm, `len(rest)` is `len(s) - k` and `rest[i]` is `s[k + i]` for the rest view
/// `rest @ ..` after `k` prefix elements of the place `s`.
fn subst_rest(e: &mut Expr, rest: &str, s: &Expr, k: usize) {
    let is_rest = |x: &Expr| matches!(x, Expr::Var(v) if v.name == rest);
    let (line, col) = (e.line(), e.col());
    let int = || {
        Expr::IntLit(IntLit {
            line,
            col,
            value: k.to_string(),
            ty: None,
            kind: LitKind::Int,
        })
    };
    match e {
        Expr::Call(c) if c.name == "len" && c.args.len() == 1 && is_rest(&c.args[0]) => {
            c.args[0] = s.clone();
            let l = std::mem::replace(e, int());
            *e = Expr::Binary(Binary {
                line,
                col,
                op: "-".into(),
                left: Box::new(l),
                right: Box::new(int()),
                ty: None,
            });
            return;
        }
        Expr::Index(x) if is_rest(&x.array) => {
            // `rest[i]` is `if 0 <= i && i < len(s) - k { s[k + i] } else { s[len(s)] }`: the read is proved against
            // the view's bounds (the else read is out of bounds, so it is proved unreachable or reported, and it
            // stops at run time with --no-verify)
            subst_rest(&mut x.index, rest, s, k);
            let i = (*x.index).clone();
            let bin = |op: &str, l: Expr, r: Expr| {
                Expr::Binary(Binary {
                    line,
                    col,
                    op: op.into(),
                    left: Box::new(l),
                    right: Box::new(r),
                    ty: None,
                })
            };
            let len = || {
                Expr::Call(Call {
                    line,
                    col,
                    name: "len".into(),
                    args: vec![s.clone()],
                    ty: None,
                    targs: None,
                    inst: None,
                    old: None,
                    opaque_c: false,
                    ens_c: false,
                })
            };
            let zero = Expr::IntLit(IntLit {
                line,
                col,
                value: "0".into(),
                ty: None,
                kind: LitKind::Int,
            });
            let cond = bin(
                "&&",
                bin("<=", zero, i.clone()),
                bin("<", i.clone(), bin("-", len(), int())),
            );
            let read = Expr::Index(Index {
                line,
                col,
                array: Box::new(s.clone()),
                index: Box::new(bin("+", int(), i)),
                ty: None,
            });
            let oob = Expr::Index(Index {
                line,
                col,
                array: Box::new(s.clone()),
                index: Box::new(len()),
                ty: None,
            });
            *e = ValueIf::expr(line, col, cond, read, oob);
            return;
        }
        _ => {}
    }
    match e {
        Expr::InoutArg(x) => subst_rest(&mut x.expr, rest, s, k),
        Expr::Unary(x) => subst_rest(&mut x.operand, rest, s, k),
        Expr::Binary(x) => {
            subst_rest(&mut x.left, rest, s, k);
            subst_rest(&mut x.right, rest, s, k);
        }
        Expr::Index(x) => {
            subst_rest(&mut x.array, rest, s, k);
            subst_rest(&mut x.index, rest, s, k);
        }
        Expr::Ctor(x) => x.arg.iter_mut().for_each(|a| subst_rest(a, rest, s, k)),
        Expr::Quant(x) => {
            for q in [&mut x.lo, &mut x.hi, &mut x.body] {
                subst_rest(q, rest, s, k);
            }
            x.triggers
                .iter_mut()
                .for_each(|a| subst_rest(a, rest, s, k));
        }
        Expr::Call(x) => x.args.iter_mut().for_each(|a| subst_rest(a, rest, s, k)),
        Expr::StructLit(x) => x
            .fields
            .iter_mut()
            .for_each(|f| subst_rest(&mut f.value, rest, s, k)),
        Expr::EnumCtor(x) => x.args.iter_mut().for_each(|a| subst_rest(a, rest, s, k)),
        Expr::FieldAccess(x) => subst_rest(&mut x.base, rest, s, k),
        Expr::IsVariant(x) => subst_rest(&mut x.value, rest, s, k),
        Expr::VariantField(x) => subst_rest(&mut x.value, rest, s, k),
        _ => {}
    }
}

/// P9a-6c: replaces the variable `from` (a read or a bare `move`) by the expression `to` (binder names are never
/// shadowed: type/shadow).
fn subst_var(e: &mut Expr, from: &str, to: &Expr) {
    match e {
        Expr::Var(x) if x.name == from => {
            *e = to.clone();
            return;
        }
        Expr::Move(x) if x.name == from && x.fields.is_empty() => {
            *e = to.clone();
            return;
        }
        _ => {}
    }
    match e {
        Expr::InoutArg(x) => subst_var(&mut x.expr, from, to),
        Expr::Unary(x) => subst_var(&mut x.operand, from, to),
        Expr::Binary(x) => {
            subst_var(&mut x.left, from, to);
            subst_var(&mut x.right, from, to);
        }
        Expr::Index(x) => {
            subst_var(&mut x.array, from, to);
            subst_var(&mut x.index, from, to);
        }
        Expr::Ctor(x) => x.arg.iter_mut().for_each(|a| subst_var(a, from, to)),
        Expr::Quant(x) => {
            for k in [&mut x.lo, &mut x.hi, &mut x.body] {
                subst_var(k, from, to);
            }
            x.triggers.iter_mut().for_each(|a| subst_var(a, from, to));
        }
        Expr::Call(x) => x.args.iter_mut().for_each(|a| subst_var(a, from, to)),
        Expr::StructLit(x) => x
            .fields
            .iter_mut()
            .for_each(|f| subst_var(&mut f.value, from, to)),
        Expr::EnumCtor(x) => x.args.iter_mut().for_each(|a| subst_var(a, from, to)),
        Expr::FieldAccess(x) => subst_var(&mut x.base, from, to),
        Expr::IsVariant(x) => subst_var(&mut x.value, from, to),
        Expr::VariantField(x) => subst_var(&mut x.value, from, to),
        _ => {}
    }
}

/// P9a-6: replaces the variable `from` by `to` in an expression (binder names are never shadowed: type/shadow).
fn rename_var(e: &mut Expr, from: &str, to: &str) {
    match e {
        Expr::Var(x) if x.name == from => x.name = to.to_string(),
        Expr::Move(x) if x.name == from => x.name = to.to_string(),
        _ => {}
    }
    match e {
        Expr::InoutArg(x) => rename_var(&mut x.expr, from, to),
        Expr::Unary(x) => rename_var(&mut x.operand, from, to),
        Expr::Binary(x) => {
            rename_var(&mut x.left, from, to);
            rename_var(&mut x.right, from, to);
        }
        Expr::Index(x) => {
            rename_var(&mut x.array, from, to);
            rename_var(&mut x.index, from, to);
        }
        Expr::Ctor(x) => x.arg.iter_mut().for_each(|a| rename_var(a, from, to)),
        Expr::Quant(x) => {
            for k in [&mut x.lo, &mut x.hi, &mut x.body] {
                rename_var(k, from, to);
            }
            x.triggers.iter_mut().for_each(|a| rename_var(a, from, to));
        }
        Expr::Call(x) => x.args.iter_mut().for_each(|a| rename_var(a, from, to)),
        Expr::StructLit(x) => x
            .fields
            .iter_mut()
            .for_each(|f| rename_var(&mut f.value, from, to)),
        Expr::EnumCtor(x) => x.args.iter_mut().for_each(|a| rename_var(a, from, to)),
        Expr::FieldAccess(x) => rename_var(&mut x.base, from, to),
        Expr::IsVariant(x) => rename_var(&mut x.value, from, to),
        Expr::VariantField(x) => rename_var(&mut x.value, from, to),
        _ => {}
    }
}

/// P9a-8 (R-6u-10): the or-pattern group of each arm, the index of its first alternative. The parser gives the
/// alternatives of one source arm one clone of the body (statements at the same source positions, the guard
/// marker included), and two source arms never share positions, so equal non-empty bodies mark one group.
fn or_groups(bodies: &[&[Stmt]]) -> Vec<usize> {
    (0..bodies.len())
        .map(|j| {
            if bodies[j].is_empty() {
                return j;
            }
            (0..j).find(|&i| bodies[i] == bodies[j]).unwrap_or(j)
        })
        .collect()
}

/// P9a-8 (R-6u-10): arm `j`'s names against those of the first alternative of its group: a shared name has one
/// type in every alternative, as in Rust (`type/or_pattern_type`).
fn or_alt_types(
    groups: &[usize],
    j: usize,
    seen: &[Option<Vec<(String, GType)>>],
    names: &[(String, GType)],
    line: i64,
    col: i64,
) -> Result<(), PruvError> {
    let g = groups.get(j).copied().unwrap_or(j);
    if g == j {
        return Ok(());
    }
    let Some(Some(first)) = seen.get(g) else {
        return Ok(());
    };
    for (n, ty) in names {
        if let Some((_, t0)) = first.iter().find(|(m, _)| m == n) {
            if t0.to_key() != ty.to_key() {
                return Err(terr(
                    line,
                    col,
                    "or_pattern_type",
                    format!(
                        "{} is {} in the first alternative of the or-pattern and {} in this one",
                        n,
                        tn(t0),
                        tn(ty)
                    ),
                    "give the name one type in every alternative, or write separate arms",
                ));
            }
        }
    }
    Ok(())
}

/// P9a-8: the names a decision-tree leaf binds for arm `k`, with their types (tuple binders by component).
fn leaf_names(
    binds: &[(String, String, GType)],
    tuples: &[(String, TuplePat)],
) -> Vec<(String, GType)> {
    let mut out = Vec::new();
    for (n, v, ty) in binds {
        match tuples.iter().find(|(t, _)| t == n) {
            Some((_, TuplePat::Tuple(l, c, ps))) => {
                let mut lets = Vec::new();
                if lower_arm_pat(v, ps, ty, *l, *c, &mut lets).is_ok() {
                    out.extend(lets.iter().filter_map(|s| match s {
                        Stmt::Let(l) => Some((l.name.clone(), GType::from_key(&l.ty))),
                        _ => None,
                    }));
                }
            }
            _ => out.push((n.clone(), ty.clone())),
        }
    }
    out
}

/// P9a-8: per arm, the names its first leaf in the tree binds.
fn tree_names(
    node: &PNode,
    tuples: &[Vec<(String, TuplePat)>],
    out: &mut Vec<Option<Vec<(String, GType)>>>,
) {
    match node {
        PNode::Leaf(k, binds) | PNode::Guard(k, binds, _) => {
            if out.get(*k).is_some_and(Option::is_none) {
                out[*k] = Some(leaf_names(
                    binds,
                    tuples.get(*k).map(Vec::as_slice).unwrap_or(&[]),
                ));
            }
            if let PNode::Guard(_, _, rest) = node {
                tree_names(rest, tuples, out);
            }
        }
        PNode::Match(_, arms) => arms
            .iter()
            .for_each(|(_, _, _, n)| tree_names(n, tuples, out)),
        PNode::Test(_, _, a, b) => {
            tree_names(a, tuples, out);
            tree_names(b, tuples, out);
        }
    }
}

/// P9a-8 (R-6u-10): the or-pattern check of a lowered tree.
fn tree_or_types(
    node: &PNode,
    groups: &[usize],
    tuples: &[Vec<(String, TuplePat)>],
    pos: &[(i64, i64)],
) -> Result<(), PruvError> {
    let mut names = vec![None; groups.len()];
    tree_names(node, tuples, &mut names);
    for j in 0..groups.len() {
        if let Some(n) = &names[j] {
            let (l, c) = pos.get(j).copied().unwrap_or((0, 0));
            or_alt_types(groups, j, &names, n, l, c)?;
        }
    }
    Ok(())
}

/// P9a-8: renames every `(from, to)` pair at once in statements (through a fresh intermediate name, so a pair whose
/// `to` is another pair's `from` is not renamed twice). Only uses are renamed: the caller rejects a body that declares
/// `from` again (`body_decls`, type/shadow).
pub(crate) fn rename_stmts_all(stmts: &mut [Stmt], pairs: &[(String, String)]) {
    let mids: Vec<String> = (0..pairs.len())
        .map(|i| format!("pruv\u{1}ren{}", i))
        .collect();
    for ((from, _), mid) in pairs.iter().zip(&mids) {
        rename_stmts(stmts, from, mid);
    }
    for ((_, to), mid) in pairs.iter().zip(&mids) {
        rename_stmts(stmts, mid, to);
    }
}

fn rename_stmts(stmts: &mut [Stmt], from: &str, to: &str) {
    let name = |n: &mut String| {
        if n == from {
            *n = to.to_string()
        }
    };
    for s in stmts {
        match s {
            Stmt::Let(l) => rename_var(&mut l.value, from, to),
            Stmt::Assign(a) => {
                name(&mut a.name);
                rename_var(&mut a.value, from, to);
            }
            Stmt::IndexAssign(a) => {
                name(&mut a.name);
                rename_var(&mut a.index, from, to);
                rename_var(&mut a.value, from, to);
            }
            Stmt::FieldAssign(a) => {
                name(&mut a.name);
                rename_var(&mut a.value, from, to);
            }
            Stmt::If(x) => {
                rename_var(&mut x.cond, from, to);
                rename_stmts(&mut x.then, from, to);
                rename_stmts(&mut x.els, from, to);
            }
            Stmt::While(w) => {
                rename_var(&mut w.cond, from, to);
                w.invariants
                    .iter_mut()
                    .for_each(|e| rename_var(e, from, to));
                rename_var(&mut w.decreases, from, to);
                rename_stmts(&mut w.body, from, to);
            }
            Stmt::ForMap(w) => {
                rename_var(&mut w.place, from, to);
                w.invariants
                    .iter_mut()
                    .for_each(|e| rename_var(e, from, to));
                rename_stmts(&mut w.body, from, to);
            }
            Stmt::Return(r) => r.value.iter_mut().for_each(|e| rename_var(e, from, to)),
            Stmt::Assert(a) => rename_var(&mut a.cond, from, to),
            Stmt::Par(x) => x.calls.iter_mut().for_each(|e| rename_var(e, from, to)),
            Stmt::ExprStmt(x) => rename_var(&mut x.expr, from, to),
            Stmt::Match(m) => {
                rename_var(&mut m.scrutinee, from, to);
                m.arms
                    .iter_mut()
                    .for_each(|a| rename_stmts(&mut a.body, from, to));
                rename_stmts(&mut m.els, from, to);
            }
            Stmt::Break(_) | Stmt::Continue(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str) -> Result<TypeTable, PruvError> {
        let mut p = crate::parse(src).expect("parse");
        check(&mut p)
    }

    #[test]
    fn lang57_owned_record_field_moves() {
        let prelude = "
            struct Pick { name: String }
            struct Avail { pick: Pick, n: i64 }
            fn read(a: Avail) -> i64 { return a.n; }
            fn use_pick(take p: Pick, n: i64) -> i64 { return n; }
        ";
        let check_fn = |f: &str| run(&format!("{prelude}{f}"));
        check_fn("fn f(take a: Avail) -> Pick { return move a.pick; }").unwrap();
        check_fn("fn f(take a: Avail) -> i64 { return use_pick(move a.pick, 0); }").unwrap();
        for f in [
            "fn f(a: Avail) -> Pick { return move a.pick; }",
            "fn f(inout a: Avail) -> Pick { return move a.pick; }",
            "fn f(take a: Avail) -> i64 { return use_pick(move a.pick, a.n); }",
            "fn f(take a: Avail) -> i64 { let p: Pick = move a.pick; return read(a); }",
            "fn f(take a: Avail) -> Pick { let p: Pick = move a.pick; return move a.pick; }",
            "fn f(take a: Avail, c: bool) -> i64 {
                if c { let p: Pick = move a.pick; } return len(a.pick.name);
            }",
            "fn f(take x: Avail) -> () ! alloc {
                let mut a: Avail = move x; let p: Pick = move a.pick;
                a.pick.name = string_new();
            }",
            "fn f(take x: Avail) -> () ! alloc {
                let mut a: Avail = move x; let p: Pick = move a.pick;
                a.pick = Pick { name: string_from(a.pick.name) };
            }",
        ] {
            assert_eq!(check_fn(f).unwrap_err().code, "foreign_move", "{f}");
        }
        assert_eq!(
            check_fn(
                "fn f(take a: Avail) -> i64 {
            let text: ref str = a.pick.name; let p: Pick = move a.pick; return len(text);
        }"
            )
            .unwrap_err()
            .code,
            "borrow_conflict"
        );
        assert_eq!(
            check_fn(
                "fn f(take x: Avail) -> () {
            let a: Avail = move x; let p: Pick = move a.pick; a.pick = move p;
        }"
            )
            .unwrap_err()
            .code,
            "immutable"
        );
        assert_eq!(
            check_fn(
                "fn f(take a: Avail) -> () {
            for i in 0..2 { let p: Pick = move a.pick; }
        }"
            )
            .unwrap_err()
            .code,
            "foreign_loop_move"
        );
        assert_eq!(
            check_fn(
                "fn f(take a: Avail) -> () {
            for i in 0..2 { let p: Pick = move a.pick; continue; }
        }"
            )
            .unwrap_err()
            .code,
            "foreign_loop_move"
        );
    }

    #[test]
    fn lang48_borrowed_text_tests() {
        run(r#"
            fn eq(s: str) -> bool {
                let tag: str = "x";
                return tag == s && "y" != tag;
            }
            fn test(s: str) -> bool {
                let "x" = s else { return false; };
                let tag: str = "x";
                return match tag { "x" => true, _ => false };
            }
            fn view(s: str) -> bool {
                return subview(s, 0, len(s)) == "ab" && "c" != subview(s, 0, len(s));
            }
            fn mixed(s: str) -> bool ! alloc {
                let owned: String = string_from(s);
                return owned != s || s != owned;
            }
        "#)
        .unwrap();
        assert!(run(r#"fn f(b: [u8]) -> bool { return subview(b, 0, len(b)) == "x"; }"#).is_err());
    }

    #[test]
    fn lang48_lifted_closure_captures_each_specialization() {
        let mut p = crate::parse(
            "
            fn apply(f: Fn(i64) -> i64) -> i64 { return f(0); }
            fn g<const N: i64>() -> i64 { return apply(|x: i64| -> i64 { return N; }); }
            fn run() -> i64 { return g::<7>() + g::<3>(); }
        ",
        )
        .unwrap();
        check(&mut p).unwrap();
        let plan = crate::mono::specialize(&p).unwrap();
        let mut values = Vec::new();
        for f in &plan.program.functions {
            if let Some(Stmt::Let(binding)) = f.body.first() {
                if let Expr::IntLit(lit) = &binding.value {
                    values.push(lit.value.as_str());
                }
            }
        }
        values.sort_unstable();
        assert_eq!(values, ["3", "7"]);
    }

    #[test]
    fn int_range_edges() {
        assert!(int_in_range("9223372036854775807", &intwidth::I64));
        assert!(!int_in_range("9223372036854775808", &intwidth::I64));
        assert!(int_in_range("-9223372036854775808", &intwidth::I64));
        assert!(!int_in_range("-9223372036854775809", &intwidth::I64));
        assert!(int_in_range("0", &intwidth::I64));
        assert!(!int_in_range(
            "100000000000000000000000000000000000000000",
            &intwidth::I64
        ));
    }

    #[test]
    fn recursive_type_message() {
        let e = run("struct A { b: B }\nstruct B { a: A }\n").unwrap_err();
        assert_eq!(e.code, "recursive_type");
        // G9 A0: a cycle without a base case has no finite value
        assert_eq!(e.message, "recursive type has no finite value: A -> B -> A");
        assert_eq!(
            e.fix,
            "add a variant without recursive fields (a base case such as `Empty`)"
        );
    }

    #[test]
    fn missing_effect_fix() {
        let e = run("fn f(x: i64) -> () { print(x); return; }").unwrap_err();
        assert_eq!(e.stage, "effect");
        assert_eq!(e.code, "missing_effect");
        assert_eq!(
            e.message,
            "function f uses effect `io` but does not declare it"
        );
        assert_eq!(e.fix, "add `! io` after the return type");
    }

    // L3-10: eq_range
    #[test]
    fn eq_range_checks_in_code() {
        assert!(run("fn f(a: [u8], b: [u8]) -> bool { return eq_range(a, 0, b, 1, 2); }").is_ok());
        assert!(
            run("fn f(a: [u16], b: [u16]) -> bool { return eq_range(a, 0, b, 1, 2); }").is_ok()
        );
        assert!(
            run("fn f(a: [i64], b: [i64]) -> bool { return eq_range(a, 0, b, 1, 2); }").is_ok()
        );
    }

    // L3-10: eq_range
    #[test]
    fn eq_range_typed_in_contracts() {
        // R-6-2f (GAPFIX-14b S3): eq_range types in contracts; its bounds are verify/contract_domain
        assert!(run(
            "fn f(a: [u8], b: [u8]) -> bool requires eq_range(a, 0, b, 0, 1) { return true; }"
        )
        .is_ok());
        assert!(run(
            "fn f(a: [u8], b: [u8]) -> bool ensures eq_range(a, 0, b, 0, 1) { return true; }"
        )
        .is_ok());
        let e = run(
            "fn f(a: [u8], b: [i64]) -> bool requires eq_range(a, 0, b, 0, 1) { return true; }",
        )
        .unwrap_err();
        assert_eq!(e.code, "type_mismatch");
    }

    // L3-10: eq_range
    #[test]
    fn eq_range_element_type_and_arity_errors() {
        let e =
            run("fn f(a: [u8], b: [i64]) -> bool { return eq_range(a, 0, b, 0, 1); }").unwrap_err();
        assert_eq!(e.code, "type_mismatch");
        let e = run("fn f(a: [u8], b: [u8]) -> bool { return eq_range(a, 0, b, 0); }").unwrap_err();
        assert_eq!(e.code, "arity");
        let e = run("fn f(a: [bool], b: [bool]) -> bool { return eq_range(a, 0, b, 0, 1); }")
            .unwrap_err();
        assert_eq!(e.code, "type_mismatch");
    }

    // L-copy-range: accepted forms
    #[test]
    fn copy_within_checks() {
        assert!(run("fn f(inout a: [u8]) -> () { copy_within(inout a, 1, 0, 2); }").is_ok());
        assert!(run("fn f(inout a: [u16]) -> () { copy_within(inout a, 1, 0, 2); }").is_ok());
        assert!(run("fn f(inout a: [i64]) -> () { copy_within(inout a, 1, 0, 2); }").is_ok());
        let cases = [
            (
                "fn f(inout a: [u8]) -> () { copy_within(inout a, 1, 0); }",
                "arity",
            ),
            (
                "fn f(a: [u8]) -> () { copy_within(a, 1, 0, 2); }",
                "inout_argument",
            ),
            (
                "fn f(inout a: [bool]) -> () { copy_within(inout a, 1, 0, 2); }",
                "type_mismatch",
            ),
            (
                "fn f(inout a: [u8]) -> () { copy_within(inout a, 1, len(a), 2); }",
                "inout_alias",
            ),
            (
                "fn f(inout a: [u8]) -> i64 { return 1 + copy_within(inout a, 1, 0, 2); }",
                "inout_context",
            ),
            (
                "fn f(inout a: [u8]) -> () requires copy_within(a, 1, 0, 2) == 0 { return; }",
                "effect_in_contract",
            ),
        ];
        for (src, code) in cases {
            assert_eq!(run(src).unwrap_err().code, code, "{src}");
        }
    }

    #[test]
    fn copy_range_checks_as_a_statement() {
        assert!(
            run("fn f(inout d: [u8], s: [u8]) -> () { copy_range(inout d, 0, s, 1, 2); }").is_ok()
        );
        assert!(
            run("fn f(inout d: [u16], s: [u16]) -> () { copy_range(inout d, 0, s, 1, 2); }")
                .is_ok()
        );
        assert!(
            run("fn f(inout d: [i64], s: [i64]) -> () { copy_range(inout d, 0, s, 1, 2); }")
                .is_ok()
        );
    }

    // L-copy-range: every rejection of the statement
    #[test]
    fn copy_range_rejections() {
        let e = run("fn f(inout d: [u8], s: [i64]) -> () { copy_range(inout d, 0, s, 0, 1); }")
            .unwrap_err();
        assert_eq!(e.code, "type_mismatch");
        let e = run("fn f(inout d: [bool], s: [bool]) -> () { copy_range(inout d, 0, s, 0, 1); }")
            .unwrap_err();
        assert_eq!(e.code, "type_mismatch");
        let e = run("fn f(inout d: [u8], s: [u8]) -> () { copy_range(inout d, 0, s, 0); }")
            .unwrap_err();
        assert_eq!(e.code, "arity");
        let e = run("fn f(d: [u8], s: [u8]) -> () { copy_range(d, 0, s, 0, 1); }").unwrap_err();
        assert_eq!(e.code, "inout_argument");
        assert!(run("fn f(inout a: [u8]) -> () { copy_range(inout a, 0, a, 4, 2); }").is_ok());
        let e = run("fn f(inout a: [u8]) -> () ! alloc { copy_range(inout a, 0, copy(a), 4, 2); }")
            .unwrap_err();
        assert_eq!(e.code, "inout_alias");
        let e = run(
            "fn f(inout a: [i64], s: [i64]) -> () { copy_range(inout a, len(a) - 2, s, 0, 2); }",
        )
        .unwrap_err();
        assert_eq!(e.code, "inout_alias");
        let e = run("fn f(inout d: [u8], s: [u8]) -> i64 { let x: i64 = 1 + copy_range(inout d, 0, s, 0, 1); return x; }")
            .unwrap_err();
        assert_eq!(e.code, "inout_context");
        let e = run("fn f(inout d: [u8], s: [u8]) -> () requires copy_range(d, 0, s, 0, 1) == 0 { return; }").unwrap_err();
        assert_eq!(e.code, "effect_in_contract");
        assert_eq!(e.message, "copy_range is not allowed in contracts");
        let e = run("fn copy_range(a: i64) -> i64 { return a; }").unwrap_err();
        assert_eq!(e.code, "reserved");
    }

    #[test]
    fn type_name_fix_capitalizes() {
        let e = run("struct point { x: i64 }").unwrap_err();
        assert_eq!(e.code, "type_name");
        assert_eq!(e.fix, "rename it, e.g. Point");
    }

    #[test]
    fn int_literal_out_of_range() {
        let e = run("fn f() -> i64 { return 9223372036854775808; }").unwrap_err();
        assert_eq!(e.code, "int_range");
    }
}

fn expr_calls<'a>(e: &'a Expr, out: &mut Vec<&'a Call>) {
    if let Expr::Call(c) = e {
        out.push(c);
    }
    for k in crate::refine::kids(e) {
        expr_calls(k, out);
    }
}

/// Executable calls only: contracts do not contribute to branch eligibility.
struct ParInfo {
    effects: Vec<String>,
    foreign: Option<String>,
    par: bool,
    callees: Vec<String>,
}

fn par_info(f: &Function, funcs: &HashMap<String, Rc<FuncInfo>>) -> ParInfo {
    let mut info = ParInfo {
        effects: ["io", "fs", "proc", "net", "async"]
            .iter()
            .filter(|e| f.effects.iter().any(|x| x == **e))
            .map(|e| e.to_string())
            .collect(),
        foreign: f.trusted().then(|| f.name.clone()),
        par: false,
        callees: Vec::new(),
    };
    fn ex(e: &Expr, info: &mut ParInfo, funcs: &HashMap<String, Rc<FuncInfo>>) {
        if let Expr::Call(c) = e {
            if funcs.contains_key(&c.name) {
                if !info.callees.contains(&c.name) {
                    info.callees.push(c.name.clone());
                }
            } else if is_catalog(&c.name) && info.foreign.is_none() {
                info.foreign = Some(c.name.clone());
            }
        }
        for k in crate::refine::kids(e) {
            ex(k, info, funcs);
        }
    }
    fn walk(stmts: &[Stmt], info: &mut ParInfo, funcs: &HashMap<String, Rc<FuncInfo>>) {
        for st in stmts {
            match st {
                Stmt::Let(x) if x.ghost => {} // R-6-5: erased, never runs
                Stmt::Let(x) => ex(&x.value, info, funcs),
                Stmt::Assign(x) => ex(&x.value, info, funcs),
                Stmt::FieldAssign(x) => ex(&x.value, info, funcs),
                Stmt::IndexAssign(x) => {
                    ex(&x.index, info, funcs);
                    ex(&x.value, info, funcs);
                }
                Stmt::If(x) => {
                    ex(&x.cond, info, funcs);
                    walk(&x.then, info, funcs);
                    walk(&x.els, info, funcs);
                }
                Stmt::While(x) => {
                    ex(&x.cond, info, funcs);
                    walk(&x.body, info, funcs);
                }
                Stmt::ForMap(x) => {
                    ex(&x.place, info, funcs);
                    walk(&x.body, info, funcs);
                }
                Stmt::Break(_) | Stmt::Continue(_) => {}
                Stmt::Return(x) => {
                    if let Some(v) = &x.value {
                        ex(v, info, funcs);
                    }
                }
                Stmt::ExprStmt(x) => ex(&x.expr, info, funcs),
                Stmt::Par(x) => {
                    info.par = true;
                    for c in &x.calls {
                        ex(c, info, funcs);
                    }
                }
                Stmt::Match(x) => {
                    ex(&x.scrutinee, info, funcs);
                    for a in &x.arms {
                        walk(&a.body, info, funcs);
                    }
                }
                Stmt::Assert(_) => {}
            }
        }
    }
    walk(&f.body, &mut info, funcs);
    info
}

/// Source-order DFS, including the starting function, with cycles visited only once.
fn par_witness(start: &str, kind: usize, infos: &HashMap<String, ParInfo>) -> Option<Vec<String>> {
    let mut seen = HashSet::new();
    let mut stack = vec![(start.to_string(), vec![start.to_string()])];
    while let Some((n, path)) = stack.pop() {
        if !seen.insert(n.clone()) {
            continue;
        }
        let info = &infos[&n];
        let found = match kind {
            0 => !info.effects.is_empty(),
            1 => info.foreign.is_some(),
            _ => info.par,
        };
        if found {
            return Some(path);
        }
        for c in info.callees.iter().rev() {
            if !seen.contains(c) {
                let mut p = path.clone();
                p.push(c.clone());
                stack.push((c.clone(), p));
            }
        }
    }
    None
}

// Executable calls only, like Python par_items: assertions and loop contracts do not spend work.
fn cost_calls<'a>(stmts: &'a [Stmt], out: &mut Vec<&'a Call>) {
    for st in stmts {
        match st {
            Stmt::Let(x) if x.ghost => {} // R-6-5: erased, never runs
            Stmt::Let(x) => expr_calls(&x.value, out),
            Stmt::Assign(x) => expr_calls(&x.value, out),
            Stmt::FieldAssign(x) => expr_calls(&x.value, out),
            Stmt::IndexAssign(x) => {
                expr_calls(&x.index, out);
                expr_calls(&x.value, out);
            }
            Stmt::If(x) => {
                expr_calls(&x.cond, out);
                cost_calls(&x.then, out);
                cost_calls(&x.els, out);
            }
            Stmt::While(x) => {
                expr_calls(&x.cond, out);
                cost_calls(&x.body, out);
            }
            Stmt::ForMap(x) => cost_calls(&x.body, out),
            Stmt::Break(_) | Stmt::Continue(_) => {}
            Stmt::Return(x) => {
                if let Some(v) = &x.value {
                    expr_calls(v, out);
                }
            }
            Stmt::ExprStmt(x) => expr_calls(&x.expr, out),
            Stmt::Par(x) => {
                for c in &x.calls {
                    expr_calls(c, out);
                }
            }
            Stmt::Match(x) => {
                expr_calls(&x.scrutinee, out);
                for a in &x.arms {
                    cost_calls(&a.body, out);
                }
            }
            Stmt::Assert(_) => {}
        }
    }
}

/// LB7 (R-6g6-3), LB9 (R-6g8-1): catalog text operations whose text argument may be a str subview.
fn is_text_view_op(n: &str) -> bool {
    matches!(
        n,
        "string_push_str" | "string_from" | "proc_args_push" | "str_parse_i64" | "str_parse_f64"
    )
}

/// R-6g9-3: `[]` outside a `ref [T]` view position
fn empty_view_err(line: i64, col: i64) -> PruvError {
    terr(line, col, "type_mismatch", "`[]` is the static empty view; it is only allowed in a `ref [T]` position",
        "use it as a `ref [T]` let, a `ref` field or the result of a `from` function, or alloc(0, v) for an owned array")
}

/// P7-1 R1: the type parameters (owner, index) mentioned anywhere in `t`
fn collect_tparams(t: &GType, out: &mut HashSet<(String, usize)>) {
    if let Some(o) = &t.owner {
        out.insert((o.clone(), t.index));
    }
    for a in &t.args {
        collect_tparams(a, out);
    }
}

/// P7-1 B: inside a contract a `[T; N]` struct or variant field takes a place (a variable or field path); a literal
/// or call there has no contract storage yet (parity row P7-8).
fn fixed_contract_field(arg: &Expr, fty: &GType, c: bool) -> Res<()> {
    if c && fty.is_fixed() && matches!(arg, Expr::Call(_)) {
        return Err(terr(arg.line(), arg.col(), "fixed_array_operation",
            "inside a contract a fixed-length array field of a struct literal or enum constructor must be a variable or field path, not a literal or call",
            "bind the array with a let before the function, or compare its elements directly"));
    }
    Ok(())
}

/// GAPFIX-32: the name of a comparator sort closure lifted by closures.rs (`pruv_cls<n>_<caller>`, maybe qualified).
pub fn is_sort_literal(name: &str) -> bool {
    name.rsplit("::")
        .next()
        .is_some_and(|base| base.starts_with("pruv_cls"))
}
