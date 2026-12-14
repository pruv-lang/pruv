//! Pruv -> LLVM IR text generator (a port of llvmgen.py lines 1-1327 plus gen_llvm).
//! Goal: for the same program and mode, byte-identical to the first return value of Python's gen_llvm.
//! Rule: mutable state (temp numbers, label numbers, scopes, temp-free lists, contract environment) is changed in the same order as in Python.
//! Python's None is imitated by the string "None" (the default of V's a/b).

use crate::storage::{plan_storage, StoragePlan, elem_size, alignment};
use crate::abi::{abi_of, AbiTarget};
use crate::ast::*;
use crate::typeinfo::{is_array_name, is_user_type, uses_array_type, TypeTable};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub type R<T> = Result<T, String>;

// ---------- G6 A3 (docs/G6_SPEC.md section 13): collections and trusted calls through the shim ----------

pub const G6_UNSUPPORTED_MSG: &str = "G6 foreign calls and collections are not implemented by the llvm codegen layer yet";
pub const G6_UNSUPPORTED_FIX: &str = "avoid trusted rust fn, Vec, HashMap, String, take and move for now";
pub const G6_BRIDGE_DECL: &str = "@pruv_g6_bridge_v1 = external global i8\n";

/// P10H: the prefix of every program-specific non-internal global symbol of the LLVM build (`pruv_abi_*`,
/// `pruv_g6_v1_*`, `pruv_g6_bridge_v1`, the C adapter): `<pkg>__` for a program with a package name, so two programs
/// link into one binary. A program without a package name keeps the unprefixed names (it cannot be linked together
/// with another program that defines the same symbols). The program-independent runtime is never prefixed.
pub fn sym_prefix(pkg: Option<&str>) -> String {
    match pkg {
        Some(p) if !p.is_empty() => format!("{}__", p),
        _ => String::new(),
    }
}

/// P10H: puts `pre` in front of the name of every `define .. @pruv_abi_*` line of a wrapper text produced by
/// crate::abi (first `@pruv_abi_` of a `define` line only; the callee names of the bodies are internal).
fn prefix_abi_defs(text: &str, pre: &str) -> String {
    if pre.is_empty() {
        return text.to_string();
    }
    let to = format!(" @{}pruv_abi_", pre);
    text.split('\n')
        .map(|l| if l.starts_with("define ") { l.replacen(" @pruv_abi_", &to, 1) } else { l.to_string() })
        .collect::<Vec<String>>()
        .join("\n")
}
/// A PruvError (codegen/unsupported_type) raised in the middle of a function body travels through `R<T>` as a string
/// with this prefix and `line:col`; `gen_llvm_concrete_ex` turns it back into the diagnostic.
const G6_DIAG_TAG: &str = "\u{0}g6diag:";

fn g6_diag_err(line: i64, col: i64) -> String {
    format!("{}{}:{}", G6_DIAG_TAG, line, col)
}

/// G9 A3: a PruvError (codegen/unsupported_type, Python `FnGen.g9_unsupported`) raised in the middle of a function body
/// travels like the G6 one: this prefix, then `line:col:what`; `gen_llvm_concrete_ex` turns it back into the diagnostic.
const G9_DIAG_TAG: &str = "\u{0}g9diag:";
const G9_COST_DIAG_TAG: &str = "\u{0}g9cdiag:";

/// P17a: an eq_range the LLVM backend does not lower (Python FnGen ev_call raises codegen/unsupported_type):
/// this prefix, then `line:col:what` (the operand or layout that is not lowered).
const EQR_DIAG_TAG: &str = "\u{0}eqrdiag:";

/// L-copy-range: a copy_range the LLVM backend does not lower; same `line:col:what` payload as EQR_DIAG_TAG.
const CPR_DIAG_TAG: &str = "\u{0}cprdiag:";

/// P17a: a dynamic-length eq_range below this many elements uses the inline loop, else memcmp (Python EQR_LOOP_MAX).
const EQR_LOOP_MAX: i64 = 4;

fn g9_diag_err(line: i64, col: i64, what: &str) -> String {
    format!("{}{}:{}:{}", G9_DIAG_TAG, line, col, what)
}

const E2_DIAG_TAG: &str = "\u{0}e2diag:";

pub(crate) fn is_owned_result(t: &str) -> bool {
    t.starts_with("result<") && g_error(t) == "string"
}

/// Supported inline owners in the Some / Ok slot.
fn owns_positive(t: &str) -> bool {
    if !is_gopt(t) { return false; }
    let (value, error) = g_args(t);
    if t.starts_with("result<") {
        // GAPFIX-29: an owned `Vec<T>` Ok payload (scalar or user element) next to a value error
        return t == "result<vec<i64>>" || value_error_key(error) && (matches!(value, "string" | "option<string>")
            || crate::gtype::key_is_scalar_vec(value)
            || value.strip_prefix("vec<").and_then(|e| e.strip_suffix('>')).is_some_and(|e| crate::emit_common::is_user_key(e) && !e.contains('<')));
    }
    matches!(value, ARRAY_F64 | "vec<f64>" | "boxed_str" | "string" | "vec<string>" | "array" | "array_u8" | "array_u16")
        || crate::gtype::key_is_scalar_vec(value) || option_record_vec_element(t).is_some()
}

/// textout G3 (LG-LLVM-5): the error of an owned-Ok Result may be any integer, bool, or a plain (non-generic) user enum
/// or struct; it is stored by value next to the Ok slot and has no drop. `typed_result_llvm_error` refuses a user type
/// that owns a buffer (not `gtype::is_value`).
pub(crate) fn value_error_key(error: &str) -> bool {
    error == "bool" || crate::intwidth::of(error).is_some_and(|w| !w.is_char())
        || crate::emit_common::is_user_key(error) && !error.contains('<')
}

fn owned_sum(t: &str) -> bool {
    is_owned_result(t) || owns_positive(t)
}

pub(crate) fn e2_diag(line: i64, col: i64, message: &str) -> String {
    format!("{E2_DIAG_TAG}{line}:{col}:{message}")
}

/// LGCF-L1: `v[i]` of a `Vec<String>` (a text element read in place by a runtime requires).
fn is_vec_text_index(e: &Expr) -> bool {
    matches!(e, Expr::Index(x) if matches!(expr_ty(&x.array).as_deref(), Some("vec<string>" | "vec<boxed_str>")))
}

fn text_slot(elem: &str) -> bool {
    matches!(elem, "boxed_str" | "option<string>" | "option<boxed_str>")
}

/// Pruv's checked recursive vectors use an inline LLVM vector header.
pub(crate) fn native_vec_elem(t: &str) -> Option<&str> {
    if t == "vec<f64>" { return Some("f64"); }
    if t == "string" { return Some("u8"); }
    if t == "vec<string>" { return Some("string"); }
    if let Some(e) = t.strip_prefix("vec<").and_then(|s| s.strip_suffix('>')).filter(|s| text_slot(s)) { return Some(e); }
    let elem = t.strip_prefix("vec<").or_else(|| t.strip_prefix("vecdeque<"))?.strip_suffix('>')?;
    ((crate::emit_common::is_user_key(elem) && !elem.contains('<')) || matches!(elem, VIEW_ELEM | RECORD_REF) || crate::gtype::key_is_scalar_vec(t)
        || scalar_option_elem(elem) || t.starts_with("vec<") && nested_row_elem(elem).is_some()).then_some(elem)
}

/// LG7-6 (R-6e-22b): the row element of an outer `Vec<Vec<T>>` (`T` a native scalar or String): the row header is
/// stored inline in the outer slot (24 bytes, as hand Rust), so moving a row copies its header only and the outer
/// drop frees every initialised row once. Returns the row's own element key.
pub(crate) fn nested_row_elem(elem: &str) -> Option<&str> {
    let inner = elem.strip_prefix("vec<")?.strip_suffix('>')?;
    (inner == "string" || crate::gtype::key_is_scalar_vec(elem)).then_some(inner)
}

/// GAPFIX-18 (LMAPWC-G1): a `Vec<Option<s>>` element of a scalar `s` (i64, bool or a wide integer) has the native
/// Option layout `{ i1, s }` and no drop (hand Rust `Vec<Option<usize>>`).
pub(crate) fn scalar_option_elem(elem: &str) -> bool {
    host_option_payload(elem).is_some_and(|t| elem != "option" && (matches!(t, "i64" | "bool") || crate::intwidth::is_wide_arg(t)))
}

pub(crate) fn host_vec_struct<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a StructDecl> {
    let elem = ty.strip_prefix("vec<")?.strip_suffix('>')?;
    // GAPFIX-7b: a vector element may also hold `Option<E>` fields (no element had them before, so no ABI moves).
    // GAPFIX-13 (LMAPUI-G1): the legacy word ABI of a scalar-option record (`Option<i64|bool>` fields) exists only for
    // the record itself as an entry argument or result; as a vector element it had no ABI, so it takes the native
    // element layout (an `Option<i64>` field is the same tag + word slot as an `Option<u64>` one)
    record_on_path(tt, elem, &mut HashSet::new(), FieldForms::Elements)
}

/// `host_vec_struct` for a vector reached as a field of an entry record or enum payload (no legacy-ABI exception).
pub(crate) fn host_vec_struct_any<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a StructDecl> {
    let elem = ty.strip_prefix("vec<")?.strip_suffix('>')?;
    record_on_path(tt, elem, &mut HashSet::new(), FieldForms::Elements)
}

pub(crate) fn value_enum<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a EnumDecl> {
    let TypeDecl::Enum(e) = tt.decl(ty)? else { return None };
    (!e.borrowing && !ty.starts_with(G3_TYPE_PREFIX) && e.tparams.is_empty()
        && e.variants.iter().flat_map(|v| &v.fields).all(|f| !f.borrowed
            && (matches!(f.ty.as_str(), "i64" | "bool" | "u64" | "usize" | "u32") || fieldless_enum(tt, &f.ty)))).then_some(e)
}

/// GAPFIX-16 (LMAPPLAN111-G1): a fieldless enum is a one-word value payload (`Has(role: Role)`), its tag word as
/// in a record field
pub(crate) fn fieldless_enum(tt: &TypeTable, ty: &str) -> bool {
    matches!(tt.decl(ty), Some(TypeDecl::Enum(e)) if !e.borrowing && e.tparams.is_empty() && !ty.starts_with(G3_TYPE_PREFIX)
        && e.variants.iter().all(|v| v.fields.is_empty()))
}

pub(crate) fn host_vec_enum<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a EnumDecl> {
    let elem = ty.strip_prefix("vec<")?.strip_suffix('>')?;
    value_enum(tt, elem).or_else(|| text_enum(tt, elem))
}

/// LANG-49: native vector elements with a String payload, directly or in a
/// flat record. Do not recurse into vectors while classifying record fields.
pub(crate) fn text_enum<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a EnumDecl> {
    let TypeDecl::Enum(e) = tt.decl(ty)? else { return None };
    if e.borrowing || ty.starts_with(G3_TYPE_PREFIX) || !e.tparams.is_empty() { return None; }
    let mut text = false;
    let valid = e.variants.iter().flat_map(|v| &v.fields).all(|f| {
        if f.borrowed { return false; }
        match f.ty.as_str() {
            "i64" | "bool" | "u64" | "usize" => true,
            "string" => { text = true; true }
            t => matches!(tt.decl(t), Some(TypeDecl::Struct(s)) if !s.sealed && s.host.is_none()
                && s.tparams.is_empty() && s.invariants.is_empty() && !crate::gtype::is_tuple_name(t)
                && s.fields.iter().any(|fd| matches!(fd.ty.as_str(), "string" | "option<string>"))
                && s.fields.iter().all(|fd| !fd.borrowed && match fd.ty.as_str() {
                    "string" | "option<string>" => { text = true; true }
                    "i64" | "bool" => true,
                    _ => false,
                })),
        }
    });
    (valid && text).then_some(e)
}

pub(crate) fn host_descriptor_any(tt: &TypeTable, ty: &str) -> bool {
    crate::gtype::key_is_owned_descriptor(ty) || host_vec_enum(tt, ty).is_some() || host_vec_struct_any(tt, ty).is_some()
}

fn flat_record_field(t: &str) -> bool {
    matches!(t, "bool" | "array_u8" | "string") || crate::intwidth::of(t).is_some_and(|w| !w.is_char())
}

pub(crate) fn host_state<'a>(tt: &'a TypeTable, p: &Param) -> Option<&'a StructDecl> {
    // GAPFIX-34 (LMAPPLAN196-G1): a scalar `Option` field (`Option<usize>`, native tag + slot) is written back in place
    // like the other fields; the typed root scan checks its tag on entry
    p.mode_pos.and_then(|_| record_on_path(tt, &p.ty, &mut HashSet::new(), FieldForms::Declaration)).filter(|s| s.fields.iter().all(|f| flat_record_field(&f.ty)
        || host_option_payload(&f.ty).is_some_and(|t| t == "i64" || t == "bool" || t == "u8" || crate::intwidth::is_wide_arg(t))))
}

pub(crate) fn host_option_payload(ty: &str) -> Option<&str> {
    if ty == "option" { Some("i64") } else { ty.strip_prefix("option<")?.strip_suffix('>') }
}

pub(crate) fn owning_record_option(tt: &TypeTable, ty: &str) -> bool {
    host_option_payload(ty).is_some_and(|t| host_enum(tt, t).is_some()) ||
    // GAPFIX-30: `Option<Vec<R>>` / `Option<Vec<E>>` (R a native element record, E a value enum) takes the same
    // native `{ i1, { ptr, len, cap } }` Option layout and the `pruv_conv` view path as `Option<R>`
    opt_vec_elem_option(tt, ty).is_some() ||
    host_option_payload(ty).and_then(|t| host_record_any(tt, t))
        .is_some_and(|s| field_owns_storage(tt, &s.name) && !word_value_enum_record(tt, s)
            && !legacy_value_child_record(tt, s))
}

/// GAPFIX-30: the element key of an `Option<Vec<T>>` whose vector is a native element-record or value-enum vector
pub(crate) fn opt_vec_elem_option<'a>(tt: &TypeTable, ty: &'a str) -> Option<&'a str> {
    host_option_payload(ty).filter(|t| host_vec_struct_any(tt, t).is_some() || host_vec_enum(tt, t).is_some())
        .and_then(native_vec_elem)
}

/// GAPFIX-18 (LMAPPLAN115-G1, GAPFIX16-S1): an `Option<E>` (native enum) or `Option<R>` (R with a nested owning record
/// field) entry result keeps its internal `{ i1 tag, payload }` layout, which is `PruvOption<T>` (`repr(C, u8)`) on the
/// host; the binding converts it to `Option<T>`. A flat `Option<R>` keeps its word result ABI.
pub(crate) fn native_option_result(tt: &TypeTable, ty: &str) -> bool {
    host_option_payload(ty).is_some_and(|t| host_enum(tt, t).is_some() || nested_owning_record(tt, t) && owning_record_option(tt, ty))
        // GAPFIX-33 (LMAPPLAN204-G1): an owning R with no word result form (a Vec of element records or of value
        // enums) takes the native layout too; R with a word form keeps it
        // (only R with such a vector field directly and no `Option<record>` field: GAPFIX-17's audited refusal stays)
        // (GAPFIX-33 audit: a value-record sibling field (`legacy_value_child_record`) does not keep R off this path)
        || opt_vec_elem_option(tt, ty).is_none() && !host_owned_result_record(tt, ty)
            && host_option_payload(ty).and_then(|t| host_record_any(tt, t)).is_some_and(|s|
                field_owns_storage(tt, &s.name) && !word_value_enum_record(tt, s)
                && s.fields.iter().any(|f| host_vec_struct_any(tt, &f.ty).is_some() || host_vec_enum(tt, &f.ty).is_some()
                    || matches!(f.ty.as_str(), "option<vec<i64>>" | "option<vec<bool>>"))
                && s.fields.iter().all(|f| host_option_payload(&f.ty).is_none_or(|p| tt.decl(p).is_none())))
}

fn enum_tag_type(tt: &TypeTable, ty: &str, contract: bool) -> &'static str {
    if !contract && tt.byte_enums.contains(ty) { "i8" } else { "i64" }
}

/// A pointer to the C-layout copy replaces the typed word serializer. Only
/// optional enum fields need an explicit Rust mirror (Option has no C ABI).
pub(crate) fn typed_record<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a StructDecl> {
    let s = host_record_any(tt, ty)?;
    (s.fields.iter().all(|f| f.ty == "bool" || crate::intwidth::of(&f.ty).is_some_and(|w| !w.is_char())
        || tt.byte_enums.contains(host_option_payload(&f.ty).unwrap_or(&f.ty)))
        && (s.fields.iter().all(|f| f.ty == "bool")
            || s.fields.len() <= 4 && s.fields.iter().all(|f| matches!(f.ty.as_str(), "i32" | "u32"))
            || s.fields.iter().any(|f|
            tt.byte_enums.contains(host_option_payload(&f.ty).unwrap_or(&f.ty))))).then_some(s)
}

/// C aggregate returns larger than two words are indirect on all three ABIs.
pub(crate) fn typed_large_result(tt: &TypeTable, f: &Function) -> bool {
    if f.params.iter().any(|p| p.take || p.mode_pos.is_some() || host_map_params(f)(p).is_some())
        || is_ext_t(tt, &f.ret) { return false; }
    if let Some(s) = typed_record(tt, &f.ret) {
        return entry_record_result(tt, f).is_none() && crate::abi::record_layout(tt, s).0 > 16;
    }
    value_enum(tt, &f.ret).is_some_and(|e| e.variants.len() <= 256
        && e.variants.iter().any(|v| v.fields.len() >= 2)
        && e.variants.iter().flat_map(|v| &v.fields).all(|f| matches!(f.ty.as_str(), "i64" | "u64" | "usize")))
}

/// Private binding ABI for copy-only returns. Raw callers keep the original out pointer.
/// Restrict inputs to the ordinary read path without ownership, overlap or record walks.
pub(crate) fn direct_typed_words(tt: &TypeTable, f: &Function) -> Option<usize> {
    let n = if f.ret == "option<usize>" {
        2
    } else {
        let TypeDecl::Struct(s) = tt.decl(&f.ret)? else { return None };
        if s.sealed || s.host.is_some() || crate::gtype::is_tuple_name(&s.name)
            || !(2..=4).contains(&s.fields.len())
            || !s.fields.iter().all(|field| !field.borrowed && matches!(field.ty.as_str(), "i64" | "usize" | "u64" | "isize")) {
            return None;
        }
        s.fields.len()
    };
    f.params.iter().all(|p| !p.take && p.mode_pos.is_none() &&
        (matches!(p.ty.as_str(), "bool" | "str" | "option<usize>") || is_array_name(&p.ty)
            || crate::intwidth::of(&p.ty).is_some() || fieldless_enum(tt, &p.ty)
            || typed_record(tt, &p.ty).is_some_and(|r| r.fields.iter().all(|x| matches!(x.ty.as_str(), "i32" | "u32"))))).then_some(n)
}

/// Finish the typed twin after the common checks. The C ABI returns two words
/// in registers on SysV, and uses a hidden first result pointer for larger
/// records and on Win64. Never expose an inactive Option payload to Rust.
pub(crate) fn direct_typed_return(
    f: &Function, n: usize, target: AbiTarget, entry: &str, args: &str,
    mut ext: Vec<String>, mut body: Vec<String>,
) -> (&'static str, Vec<String>, Vec<String>) {
    ext.pop(); // raw output
    let mut slots = ext.iter_mut();
    for p in f.params.iter().filter(|p| p.ty == "option<usize>") {
        let q = mangle(&p.name);
        let ptr = format!("ptr %a.{q}");
        let slot = slots.find(|arg| **arg == ptr).expect("raw option parameter");
        *slot = format!("i64 %a.{q}.tag, i64 %a.{q}.value");
        body.push(format!("  %direct.{q}.t = icmp ne i64 %a.{q}.tag, 0"));
        body.push(format!("  %direct.{q}.o = insertvalue {{ i1, i64 }} poison, i1 %direct.{q}.t, 0"));
        body.push(format!("  %record.arg.{q} = insertvalue {{ i1, i64 }} %direct.{q}.o, i64 %a.{q}.value, 1"));
    }
    let ty = lty(&f.ret);
    body.push(format!("  %direct = call {ty} {entry}({args})"));
    // Match rustc's aggregate coercion exactly so LTO can inline the typed twin.
    let pair = if target == AbiTarget::AppleArm64 { "[2 x i64]" } else { "{ i64, i64 }" };
    let indirect = n > 2 || target == AbiTarget::WinX64;
    let (result_ty, value) = if f.ret == "option<usize>" {
        body.push(format!("  %present = extractvalue {ty} %direct, 0"));
        body.push("  %tag = zext i1 %present to i64".into());
        body.push(format!("  %payload = extractvalue {ty} %direct, 1"));
        body.push("  %value = select i1 %present, i64 %payload, i64 0".into());
        body.push(format!("  %first = insertvalue {pair} poison, i64 %tag, 0"));
        body.push(format!("  %pair = insertvalue {pair} %first, i64 %value, 1"));
        (pair, "%pair")
    } else if indirect {
        (ty.as_str(), "%direct")
    } else {
        body.push(format!("  %lo = extractvalue {ty} %direct, 0"));
        body.push(format!("  %hi = extractvalue {ty} %direct, 1"));
        body.push(format!("  %first = insertvalue {pair} poison, i64 %lo, 0"));
        body.push(format!("  %pair = insertvalue {pair} %first, i64 %hi, 1"));
        (pair, "%pair")
    };
    if indirect {
        ext.insert(0, format!("ptr sret({result_ty}) align 8 %sret"));
        body.push(format!("  store {result_ty} {value}, ptr %sret, align 8"));
        body.push("  ret void".into());
        ("void", ext, body)
    } else {
        body.push(format!("  ret {pair} {value}"));
        (pair, ext, body)
    }
}

pub(crate) fn wide_option(ty: &str) -> bool {
    // GAPFIX-16 (LMAPPLAN103-G1): `Option<f64>` takes the same native tag + slot form (`PruvOption<f64>`)
    // LG7-11 R-6p-5g: `Option<u8>` too (`PruvOption<u8>`: tag byte at 0, payload byte at 1, size 2, align 1)
    host_option_payload(ty).is_some_and(|t| crate::intwidth::is_wide_arg(t) || t == "f64" || t == "u8")
}

// Shared by declaration legality, vector elements and inout state. Entry-only field forms
// are considered separately, after declaration checking, for top-level record parameters and results.
pub(crate) fn host_record<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a StructDecl> {
    record_on_path(tt, ty, &mut HashSet::new(), FieldForms::Declaration).filter(|s| !scalar_option_record(s))
}

/// A record reached as a field or element of an entry record: the legacy-ABI exception above applies only to a
/// record that is itself an entry argument or result.
pub(crate) fn host_record_any<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a StructDecl> {
    record_on_path(tt, ty, &mut HashSet::new(), FieldForms::Entry)
}

/// A record of integers, bools and `Option<i64|bool>` fields keeps its word ABI (R-6p-3 typed entries and their Rust
/// binding); R-6p-21 covers records that own text, bytes, vectors, enums or nested records.
fn scalar_option_record(s: &StructDecl) -> bool {
    let opt = |t: &str| t == "option" || matches!(t, "option<i64>" | "option<bool>");
    s.fields.iter().any(|f| opt(&f.ty))
        && s.fields.iter().all(|f| opt(&f.ty) || f.ty == "bool" || crate::intwidth::of(&f.ty).is_some_and(|w| !w.is_char()))
}

/// Which field forms `record_on_path` admits beyond the shared R-6p-21 set: declarations (legality, inout state, the
/// legacy top-level exception) admit none; vector elements also admit `Option<E>`; entry records (top-level read /
/// take params, results, their Option payloads) also admit direct record fields (GAPFIX-7b), nested to any depth
/// along an acyclic path (GAPFIX-16, GAPFIX15-T1).
#[derive(Clone, Copy, PartialEq)]
enum FieldForms { Declaration, Elements, Entry }

fn record_on_path<'a>(tt: &'a TypeTable, ty: &str, path: &mut HashSet<String>, forms: FieldForms) -> Option<&'a StructDecl> {
    let entry_fields = forms == FieldForms::Entry;
    let enum_options = forms != FieldForms::Declaration;
    let TypeDecl::Struct(s) = tt.decl(ty)? else { return None };
    if s.sealed || s.host.is_some() || crate::gtype::is_tuple_name(ty) || ty.starts_with(G3_TYPE_PREFIX)
        || !s.tparams.is_empty() || s.fields.is_empty() || !s.invariants.is_empty() || !path.insert(ty.into()) {
        return None;
    }
    // a direct record field (GAPFIX-7b) takes the native layout; a top-level record whose record fields are all
    // value-only keeps its old word result ABI through `legacy_value_child_record` (GAPFIX-17, LMAPPLAN114-G1)
    let direct = |f: &crate::ast::FieldDecl, path: &mut HashSet<String>| (entry_fields || forms == FieldForms::Elements)
        && matches!(tt.decl(&f.ty), Some(TypeDecl::Struct(_)))
        && record_on_path(tt, &f.ty, path, FieldForms::Entry).is_some();
    // GAPFIX-16 (LMAPPLAN103-G1): an f64 field takes the native layout (8 bytes, alignment 8, as hand Rust
    // `#[repr(C)]`); a declaration-form record of plain scalars and f64 keeps its flat P18a word ABI
    let f64_ok = forms != FieldForms::Declaration || s.fields.iter().any(|f| f.ty != "f64" && !flat_record_field(&f.ty));
    let valid = s.fields.iter().all(|f| !f.borrowed && (flat_record_field(&f.ty) || f.ty == "f64" && f64_ok
        || host_vec_enum(tt, &f.ty).is_some() || record_vector_field(tt, &f.ty, path, forms)
        || host_option_payload(&f.ty).is_some_and(|t|
            matches!(t, "i64" | "bool" | "string") || t == "f64" && f64_ok || crate::intwidth::is_wide_arg(t) || t == "u8" || record_on_path(tt, t, path, forms).is_some()
                || enum_options && enum_on_path(tt, t, path).is_some()
                // GAPFIX-30: an `Option<Vec<R|E>>` field of an element or entry record (native `{ i1, { ptr, len, cap } }`)
                || entry_fields && matches!(t, "vec<i64>" | "vec<bool>")
                || enum_options && (host_vec_enum(tt, t).is_some() || t.strip_prefix("vec<").and_then(|e| e.strip_suffix('>'))
                    .is_some_and(|e| matches!(tt.decl(e), Some(TypeDecl::Struct(_)))) && record_vector_field(tt, t, path, forms)))
        || direct(f, path)
        || enum_on_path(tt, &f.ty, path).is_some()
        || value_enum(tt, &f.ty).is_some()));
    // GAPFIX-16 (LMAPPLAN111-G1): the word-ABI exception below binds the record itself as an entry argument, result
    // or Option payload (native_record_result, owning_record_option); a vector element or a nested field has the
    // native layout only, so the entry and element forms lay it out
    let valid = valid && (forms != FieldForms::Declaration || !word_value_enum_record(tt, s));
    path.remove(ty);
    valid.then_some(s)
}

/// A value enum beside a String already has a word result ABI. Only an owning enum
/// sibling (or a newly admitted enum vector) selects the native layout for this case.
fn word_value_enum_record(tt: &TypeTable, s: &StructDecl) -> bool {
    s.fields.iter().any(|f| value_enum(tt, &f.ty).is_some_and(|e| e.variants.iter().any(|v| !v.fields.is_empty())))
        // GAPFIX-20 (GAPFIX19-S1): a record that owns storage has no word form for a narrow field (`usize`, `u8`,
        // ...); it never compiled on rs/llvm as an entry and takes the native layout (C layout of its narrow fields).
        // A value-only record keeps its word ABI (one word per narrow field).
        && !(s.fields.iter().any(|f| crate::intwidth::is_narrow(&f.ty)) && s.fields.iter().any(|f| field_owns_storage(tt, &f.ty)))
        && !s.fields.iter().any(|f| host_vec_enum(tt, &f.ty).is_some()
            || matches!(tt.decl(&f.ty), Some(TypeDecl::Enum(_))) && (field_owns_storage(tt, &f.ty)
                // (GAPFIX-17 audit: an f64 enum sibling has the native layout as well)
                || value_enum(tt, &f.ty).is_none() && holds_f64(tt, &f.ty, &mut HashSet::new()))
            // GAPFIX-17 (GAPFIX16-S3): a record field that owns storage or holds an f64 never had the word ABI
            || matches!(tt.decl(&f.ty), Some(TypeDecl::Struct(_)))
                && (field_owns_storage(tt, &f.ty) || holds_f64(tt, &f.ty, &mut HashSet::new())))
}

fn record_vector_field(tt: &TypeTable, ty: &str, path: &mut HashSet<String>, forms: FieldForms) -> bool {
    let forms = if forms == FieldForms::Declaration { forms } else { FieldForms::Elements };
    crate::gtype::key_is_scalar_vec(ty) || ty == "vec<string>"
        || ty.strip_prefix("vec<").and_then(|t| t.strip_suffix('>'))
            .is_some_and(|t| record_on_path(tt, t, path, forms).is_some())
}

pub(crate) fn host_record_param<'a>(tt: &'a TypeTable, p: &Param) -> Option<&'a StructDecl> {
    if p.mode_pos.is_some() { return None; }
    host_record_any(tt, &p.ty).filter(|s| native_record_result(tt, s) || flat_owned_param_record(s) || owned_option_word_record(tt, s))
}

/// GAPFIX-19 (LMAPPLAN116-G1): a word-ABI value-enum record (`word_value_enum_record`) keeps that ABI as a result,
/// which carries its own owned `Option` fields (R-6f-16), but the word ABI has no parameter form for them, so such a
/// record takes the native layout as a parameter (as `flat_owned_param_record` does).
fn owned_option_word_record(tt: &TypeTable, s: &StructDecl) -> bool {
    word_value_enum_record(tt, s)
        && s.fields.iter().any(|f| host_option_payload(&f.ty).is_some_and(|t| f.ty != "option" && field_owns_storage(tt, t)))
}

// Flat text and byte records use native parameter storage and retain word results.
fn flat_owned_param_record(s: &StructDecl) -> bool {
    !expanded_host_record(s) && s.fields.iter().any(|f| matches!(f.ty.as_str(), "string" | "array_u8"))
}

// Called only after record_on_path established that the layout is acyclic.
fn field_owns_storage(tt: &TypeTable, ty: &str) -> bool {
    matches!(ty, "string" | "array_u8") || ty.starts_with("vec<")
        || host_option_payload(ty).is_some_and(|t| field_owns_storage(tt, t))
        || tt.decl(ty).is_some_and(|d| d.all_fields().iter().any(|f| field_owns_storage(tt, &f.ty)))
}

pub(crate) fn host_record_result<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a StructDecl> {
    host_record_any(tt, ty).filter(|s| {
        // Existing word callers can share native storage when every scalar occupies a full word.
        // A subword field must keep the original word serializer, including its extension bits.
        if !expanded_host_record(s) && s.fields.iter().any(|f| f.ty == "string")
            && s.fields.iter().any(|f| crate::intwidth::is_narrow(&f.ty))
            && s.fields.iter().all(|f| matches!(f.ty.as_str(), "string" | "array_u8")
                || crate::intwidth::of(&f.ty).is_some_and(|width| width.bits == 64)) {
            return true;
        }
        // A vector of non-plain records never had a word-result ABI, even beside a value enum.
        s.fields.iter().any(|f| host_vec_struct_any(tt, &f.ty).is_some_and(|element| !plain_vector_element(element)))
            || native_record_result(tt, s) && (!legacy_value_child_record(tt, s)
                || s.fields.iter().any(|f| host_vec_enum(tt, &f.ty).is_some()))
    })
}

/// Read text/u32 entries previously rejected subword text-record results. A collection
/// parameter can select the older word entry for the very same output record.
pub(crate) fn entry_record_result<'a>(tt: &'a TypeTable, f: &Function) -> Option<&'a StructDecl> {
    host_record_result(tt, &f.ret).or_else(|| {
        if tt.raw_c || f.params.is_empty() || !f.params.iter().all(|p|
            !p.take && p.mode_pos.is_none() && matches!(p.ty.as_str(), "str" | "u32")) {
            return None;
        }
        host_record_any(tt, &f.ret).filter(|s| s.fields.len() == 2
            && s.fields.iter().any(|field| field.ty == "string")
            && s.fields.iter().any(|field| field.ty == "u32"))
    })
}

/// GAPFIX-17 (LMAPPLAN114-G1): a record whose record fields all hold only plain values (no storage, no f64 at any
/// depth) already has the word ABI as an entry result or `Option` result payload, so those keep it; as a parameter,
/// a vector element or a nested field it had none and takes the native layout.
fn legacy_value_child_record(tt: &TypeTable, s: &StructDecl) -> bool {
    let child = |f: &crate::ast::FieldDecl| matches!(tt.decl(&f.ty), Some(TypeDecl::Struct(_)));
    s.fields.iter().any(child) && !holds_f64(tt, &s.name, &mut HashSet::new())
        && !s.fields.iter().any(|f| child(f) && field_owns_storage(tt, &f.ty))
}

/// an `f64` at any depth (through `Option`) of record and enum payload fields
fn holds_f64(tt: &TypeTable, ty: &str, seen: &mut HashSet<String>) -> bool {
    ty == "f64" || host_option_payload(ty).is_some_and(|t| holds_f64(tt, t, seen))
        || seen.insert(ty.to_string()) && tt.decl(ty).is_some_and(|d| d.all_fields().iter().any(|f| holds_f64(tt, &f.ty, seen)))
}

fn native_record_result(tt: &TypeTable, s: &StructDecl) -> bool {
    expanded_host_record(s) && !scalar_option_record(s) && !word_value_enum_record(tt, s)
        && (s.fields.iter().any(|f| field_owns_storage(tt, &f.ty)) || host_record(tt, &s.name).is_some())
}

/// GAPFIX-7b stage C: a record with a direct record field that owns storage. Such a record is native only as a
/// direct entry param or result, not as an `Option` / `Result` payload.
pub(crate) fn nested_owning_record(tt: &TypeTable, ty: &str) -> bool {
    host_record_any(tt, ty).is_some_and(|s| s.fields.iter().any(|f|
        matches!(tt.decl(&f.ty), Some(TypeDecl::Struct(_))) && field_owns_storage(tt, &f.ty)))
}

pub(crate) fn expanded_host_record(s: &StructDecl) -> bool {
    s.fields.iter().any(|f| !flat_record_field(&f.ty))
}

/// LG-LLVM-DEBT-2/-5: every entry abi.rs generates (not `f64` ones) has an alwaysinline `__typed` twin, so its checked `__pruv_entry` is
/// inlined too: an LTO-linked binding call runs the entry's requires and the body in the caller's frame instead of a
/// tail call that spills the arguments again. LG4b: a tagged-pair (`Option` / `Result` of a scalar) `__typed` twin
/// returns through a trailing `ptr %out`, so its type is the one rustc declares on every target (aarch64 included).
fn typed_entry_inline(entry: &mut String) {
    let Some(head) = entry.lines().next().filter(|l| l.starts_with("define internal ") && l.contains("__pruv_entry(") && l.ends_with(" {") && !l.contains("alwaysinline")) else {
        return;
    };
    let n = head.len() - 2;
    entry.insert_str(n, " alwaysinline");
}

pub(crate) fn host_descriptor(tt: &TypeTable, ty: &str) -> bool {
    crate::gtype::key_is_owned_descriptor(ty) || host_vec_enum(tt, ty).is_some() || host_vec_struct(tt, ty).is_some()
}

pub(crate) fn tuple_descriptor(tt: &TypeTable, ty: &str) -> bool {
    matches!(ty, "array_u8" | "array" | "array_u16") || crate::gtype::key_is_owned_descriptor(ty)
        || host_vec_struct(tt, ty).is_some_and(|s| !crate::gtype::is_tuple_name(&s.name))
}

pub(crate) fn host_tuple<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a StructDecl> {
    if !crate::gtype::is_tuple_name(ty) { return None; }
    let TypeDecl::Struct(s) = tt.decl(ty)? else { return None };
    fn value_field(tt: &TypeTable, ty: &str, seen: &mut HashSet<String>) -> bool {
        if ty == "bool" || crate::intwidth::of(ty).is_some_and(|w| !w.is_char()) { return true; }
        let Some(TypeDecl::Struct(s)) = tt.decl(ty) else { return false };
        if !seen.insert(ty.to_string()) { return false; }
        let valid = s.invariants.is_empty() && s.fields.iter().all(|f| !f.borrowed && value_field(tt,&f.ty,seen));
        seen.remove(ty);
        valid
    }
    (s.fields.iter().any(|f| tuple_descriptor(tt, &f.ty)) && s.fields.iter().all(|f|
        tuple_descriptor(tt, &f.ty) || value_field(tt,&f.ty,&mut HashSet::new())))
        .then_some(s)
}

/// Value-only enums retain their P11 word ABI.
pub(crate) fn host_enum<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a EnumDecl> {
    enum_on_path(tt, ty, &mut HashSet::new()).filter(|e| e.variants.iter().any(|v| !v.fields.is_empty()))
}

pub(crate) fn enum_with_expanded_records(tt: &TypeTable, ty: &str) -> bool {
    host_enum(tt, ty).is_some_and(|e| e.variants.iter().flat_map(|v| &v.fields).any(|f|
        matches!(f.ty.as_str(), "option<string>" | "vec<string>") || wide_option(&f.ty) || host_record_any(tt, &f.ty).or_else(|| host_vec_struct_any(tt, &f.ty)).is_some_and(expanded_host_record)
        // GAPFIX-30 audit: a nested native payload enum field (`Value(e: E)`, `E::Text(s: String)`) takes the
        // recursive raw-entry walk too, so the inner tag, descriptors and UTF-8 are checked before the body
        || value_enum(tt, &f.ty).is_none() && host_enum(tt, &f.ty).is_some_and(|n| n.variants.iter().any(|v| !v.fields.is_empty()))))
}

pub(crate) fn host_field_enum<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a EnumDecl> {
    value_enum(tt, ty).or_else(|| enum_on_path(tt, ty, &mut HashSet::new()))
}

fn enum_on_path<'a>(tt: &'a TypeTable, ty: &str, path: &mut HashSet<String>) -> Option<&'a EnumDecl> {
    let TypeDecl::Enum(e) = tt.decl(ty)? else { return None };
    if e.borrowing || ty.starts_with(G3_TYPE_PREFIX) || !e.tparams.is_empty() || !path.insert(ty.into()) {
        return None;
    }
    let mut owned = false;
    let mut payload = false;
    let valid = e.variants.iter().flat_map(|v| &v.fields).all(|f| {
        payload = true;
        if f.borrowed { return false; }
        if wide_option(&f.ty) || matches!(f.ty.as_str(), "string" | "array_u8" | "option<string>")
            || record_vector_field(tt, &f.ty, path, FieldForms::Declaration) {
            owned = true;
        } else if let Some(s) = record_on_path(tt, &f.ty, path, FieldForms::Declaration) {
            owned |= s.fields.iter().any(|f| f.ty != "bool" && crate::intwidth::of(&f.ty).is_none());
        } else if enum_on_path(tt, &f.ty, path).is_some_and(|n| n.variants.iter().any(|v| !v.fields.is_empty())) {
            // GAPFIX-30 (LMAPPLAN185-G1): a native payload enum field (`id: TextField`, `Text(value: String)`) nests
            // its own `{ i64 tag, payload }` layout, as in a record field
            owned = true;
        } else if f.ty == "f64" {
            // GAPFIX-17 (GAPFIX16-S4): an f64 payload never had the P11 word ABI, so it selects the native form too
            owned = true;
        // GAPFIX-17 (LMAPPLAN114-G2): any integer width is a value payload (`dropped: usize`), laid out as in a record
        } else if !(f.ty == "bool" || crate::intwidth::of(&f.ty).is_some_and(|w| !w.is_char())
            // GAPFIX-18 (LMAPWD-G1): a fieldless enum payload field (`by: By`) is a one-word value, as in a record
            || fieldless_enum(tt, &f.ty)
            // and an `Option` of one (`by: Option<By>`), laid out as the record field `Option<By>`
            || host_option_payload(&f.ty).is_some_and(|t| f.ty != "option" && fieldless_enum(tt, t))) {
            return false;
        }
        true
    });
    path.remove(ty);
    (valid && (!payload || owned)).then_some(e)
}

fn native_deque(t: &str) -> bool {
    t.starts_with("vecdeque<")
}

fn native_vec_header(deque: bool) -> &'static str {
    if deque { "{ ptr, i64, i64, i64 }" } else { ARR }
}

fn native_vec_tag(deque: bool) -> &'static str {
    if deque { "deque" } else { "v" }
}

/// R-6g9-10 on LLVM: the element key of a list of borrowed `str` views. The checker types a view list
/// `vec<string>` (borrowed.rs `is_view_list`); `llvm_program_copy` renames it to `vec<str>`, a type a program
/// cannot spell (an owned `Vec<str>` is rejected), so it is a native vector of `{ ptr, i64, i64 }` views.
const VIEW_ELEM: &str = "str";
const VIEW_LIST: &str = "vec<str>";
// Private to the LLVM copy. A slot points directly into an immutable record buffer.
const RECORD_REF: &str = "@record_ref";
const RECORD_LIST: &str = "vec<@record_ref>";

/// Rewrite borrowed view lists to `vec<str>` for LLVM, or hide native maps from bridge helper discovery.
/// Return None when lowering LLVM without any view lists.
fn llvm_program_copy(prog: &Program, shim: bool) -> Option<Program> {
    fn has(stmts: &[Stmt]) -> bool {
        let mut found = false;
        crate::foreign_shim::walk_stmts(stmts, &mut |n| {
            if let crate::foreign_shim::Node::Let(l) = n {
                found |= crate::borrowed::is_view_list(l) || crate::borrowed::is_record_view_list(l);
            }
        });
        found
    }
    if !shim && !prog.functions.iter().any(|f| f.params.iter().any(|p| p.view_source.is_some()) || has(&f.body)) {
        return None;
    }
    fn is_view(e: &Expr, names: &BTreeSet<String>) -> bool {
        match e {
            Expr::Var(v) => names.contains(&v.name) && v.ty.as_deref().is_some_and(|t| t.starts_with("vec<")),
            Expr::InoutArg(a) => is_view(&a.expr, names),
            _ => false,
        }
    }
    fn retype(t: &mut Ty) {
        if t.as_deref() == Some("vec<string>") {
            *t = Some(VIEW_LIST.to_string());
        } else if t.as_deref().is_some_and(|ty| ty.starts_with("vec<")) {
            *t = Some(RECORD_LIST.into());
        }
    }
    // The shim generator scans the Rust bodies for bridge helpers and discards
    // the bodies themselves. Mask native maps in its private copy so that scan
    // only discovers adapters needed by LLVM.
    fn shim_map_ty(ty: &mut String) {
        if native_map_value(ty).is_some() {
            *ty = "unit".to_string();
        }
    }
    fn shim_expr_ty(ty: &mut Ty) {
        if let Some(ty) = ty {
            shim_map_ty(ty);
        }
    }
    fn expr(e: &mut Expr, names: &BTreeSet<String>, shim: bool) {
        match e {
            Expr::Var(v) => {
                if shim { shim_expr_ty(&mut v.ty); }
                if names.contains(&v.name) {
                    retype(&mut v.ty);
                }
            }
            Expr::InoutArg(a) => {
                let view = is_view(&a.expr, names);
                expr(&mut a.expr, names, shim);
                if shim { shim_expr_ty(&mut a.ty); }
                if view {
                    retype(&mut a.ty);
                }
            }
            Expr::Unary(x) => expr(&mut x.operand, names, shim),
            Expr::Binary(x) => {
                expr(&mut x.left, names, shim);
                expr(&mut x.right, names, shim);
            }
            Expr::Call(c) => {
                if shim {
                    if matches!(c.name.as_str(), "str_parse_f64" | "string_push_f64") {
                        c.name = format!("pruv_native_{}", c.name);
                    } else if native_map_call(c).is_some() {
                        c.name = format!("pruv_native_{}_{}", native_map_unit(native_map_call_ty(c).unwrap_or("")), c.name);
                    }
                    shim_expr_ty(&mut c.ty);
                }
                let view = c.args.first().is_some_and(|a| is_view(a, names))
                    && matches!(c.name.as_str(), "vec_push");
                c.args.iter_mut().for_each(|a| expr(a, names, shim));
                if view {
                    retype(&mut c.ty);
                }
            }
            Expr::Index(x) => {
                expr(&mut x.array, names, shim);
                expr(&mut x.index, names, shim);
            }
            Expr::Ctor(x) => {
                if let Some(a) = x.arg.as_mut() {
                    expr(a, names, shim);
                }
            }
            Expr::Quant(q) => {
                expr(&mut q.lo, names, shim);
                expr(&mut q.hi, names, shim);
                expr(&mut q.body, names, shim);
                if shim { q.triggers.iter_mut().for_each(|t| expr(t, names, shim)); }
            }
            Expr::StructLit(x) => x.fields.iter_mut().for_each(|f| expr(&mut f.value, names, shim)),
            Expr::EnumCtor(x) => x.args.iter_mut().for_each(|a| expr(a, names, shim)),
            Expr::FieldAccess(x) => expr(&mut x.base, names, shim),
            Expr::IsVariant(x) => expr(&mut x.value, names, shim),
            Expr::VariantField(x) => expr(&mut x.value, names, shim),
            Expr::Move(m) => { if shim { shim_expr_ty(&mut m.ty); } }
            Expr::Spent(_) | Expr::IntLit(_) | Expr::BoolLit(_) | Expr::StrLit(_) => {}
        }
    }
    fn block(stmts: &mut [Stmt], names: &mut BTreeSet<String>, shim: bool) {
        for s in stmts {
            match s {
                Stmt::Par(p) => p.calls.iter_mut().for_each(|c| expr(c, names, shim)),
                Stmt::Let(l) => {
                    if shim { shim_map_ty(&mut l.ty); }
                    if !shim && (crate::borrowed::is_view_list(l) || crate::borrowed::is_record_view_list(l)) {
                        names.insert(l.name.clone());
                        l.ty = if crate::borrowed::is_record_view_list(l) { RECORD_LIST.into() } else { VIEW_LIST.into() };
                        if let Expr::Call(c) = &mut l.value {
                            if c.name == "vec_new" {
                                retype(&mut c.ty);
                            }
                        }
                    }
                    expr(&mut l.value, names, shim);
                }
                Stmt::Assign(a) => {
                    let view = names.contains(&a.name);
                    expr(&mut a.value, names, shim);
                    if view {
                        if let Expr::Call(c) = &mut a.value {
                            retype(&mut c.ty);
                        }
                    }
                }
                Stmt::IndexAssign(a) => {
                    expr(&mut a.index, names, shim);
                    expr(&mut a.value, names, shim);
                }
                Stmt::If(x) => {
                    expr(&mut x.cond, names, shim);
                    block(&mut x.then, names, shim);
                    block(&mut x.els, names, shim);
                }
                Stmt::While(w) => {
                    expr(&mut w.cond, names, shim);
                    w.invariants.iter_mut().for_each(|i| expr(i, names, shim));
                    expr(&mut w.decreases, names, shim);
                    block(&mut w.body, names, shim);
                }
                Stmt::ForMap(w) => {
                    expr(&mut w.place, names, shim);
                    w.invariants.iter_mut().for_each(|i| expr(i, names, shim));
                    block(&mut w.body, names, shim);
                }
                Stmt::Return(r) => {
                    if let Some(v) = r.value.as_mut() {
                        expr(v, names, shim);
                    }
                }
                Stmt::Assert(a) => expr(&mut a.cond, names, shim),
                Stmt::ExprStmt(x) => expr(&mut x.expr, names, shim),
                Stmt::FieldAssign(a) => expr(&mut a.value, names, shim),
                Stmt::Match(m) => {
                    expr(&mut m.scrutinee, names, shim);
                    m.arms.iter_mut().for_each(|arm| block(&mut arm.body, names, shim));
                    block(&mut m.els, names, shim);
                }
                Stmt::Break(_) | Stmt::Continue(_) => {}
            }
        }
    }
    // The shim only discovers adapters. Its discarded contract text must not try to
    // read a masked map. LLVM checks the original membership and lookup expressions.
    fn mask_membership(e: &mut Expr) {
        if let Expr::Call(c) = e {
            if c.name.starts_with("pruv_native_") && c.name.ends_with("_map_lookup") {
                *e = Expr::Ctor(Ctor { line: c.line, col: c.col, name: "None".into(),
                    arg: None, ty: c.ty.clone(), targs: None, inst: None });
                return;
            }
            if c.name.starts_with("pruv_native_") && (c.name.ends_with("_map_contains") || c.name.ends_with("_set_contains")) {
                *e = Expr::BoolLit(BoolLit { line: c.line, col: c.col, value: true, ty: Some("bool".into()) });
                return;
            }
        }
        match e {
            Expr::Unary(x) => mask_membership(&mut x.operand),
            Expr::Binary(x) => {
                mask_membership(&mut x.left);
                mask_membership(&mut x.right);
            }
            Expr::Call(c) => c.args.iter_mut().for_each(mask_membership),
            Expr::Quant(q) => {
                mask_membership(&mut q.lo);
                mask_membership(&mut q.hi);
                mask_membership(&mut q.body);
                q.triggers.iter_mut().for_each(mask_membership);
            }
            Expr::InoutArg(x) => mask_membership(&mut x.expr),
            Expr::Index(x) => {
                mask_membership(&mut x.array);
                mask_membership(&mut x.index);
            }
            Expr::Ctor(x) => x.arg.iter_mut().for_each(|a| mask_membership(a)),
            Expr::StructLit(x) => x.fields.iter_mut().for_each(|f| mask_membership(&mut f.value)),
            Expr::EnumCtor(x) => x.args.iter_mut().for_each(mask_membership),
            Expr::FieldAccess(x) => mask_membership(&mut x.base),
            Expr::IsVariant(x) => mask_membership(&mut x.value),
            Expr::VariantField(x) => mask_membership(&mut x.value),
            _ => {}
        }
    }
    let mut out = prog.clone();
    for f in &mut out.functions {
        if shim {
            shim_map_ty(&mut f.ret);
            for p in &mut f.params {
                shim_map_ty(&mut p.ty);
                if p.ty == "unit" { p.borrowed_keys = false; }
            }
            for e in f.requires.iter_mut().chain(&mut f.ensures).chain(&mut f.cost) {
                expr(e, &BTreeSet::new(), true);
                mask_membership(e);
            }
        }
        let mut names = BTreeSet::new();
        if !shim {
            for p in f.params.iter_mut().filter(|p| p.view_source.is_some()) {
                names.insert(p.name.clone());
                p.ty = VIEW_LIST.into();
            }
        }
        if shim || !names.is_empty() || has(&f.body) {
            block(&mut f.body, &mut names, shim);
        }
    }
    Some(out)
}

pub(crate) fn recursive_vec_elements(prog: &Program) -> BTreeSet<String> {
    let mut elems = BTreeSet::new();
    if let Some(meta) = &prog.g9 {
        for group in &meta.type_sccs {
            for decl in prog.types.iter().filter(|d| group.iter().any(|n| n == d.name())) {
                for field in decl.all_fields() {
                    if let Some(elem) = native_vec_elem(&field.ty) {
                        if group.iter().any(|n| n == elem) {
                            elems.insert(elem.to_string());
                        }
                    }
                }
            }
        }
    }
    // L-gaps VL: a Vec<S> of any declared (non-recursive) user type uses the same native vector header, wherever it
    // occurs: a type field, a signature, a let, or a vec_* call. The element keeps its own drop (owned fields).
    let declared: BTreeSet<&str> = prog.types.iter().map(|d| d.name()).collect();
    let add = |t: &str, elems: &mut BTreeSet<String>| {
        if is_owned_result(t) || owns_positive(t) && matches!(g_arg(t), "string" | "option<string>") {
            elems.insert("u8".into());
        }
        if owns_positive(t) {
            if let Some(elem) = native_vec_elem(g_arg(t)) { elems.insert(elem.into()); }
        }
        if let Some(elem) = native_vec_elem(t) {
            if text_slot(elem) || matches!(elem, "u8" | "string") || declared.contains(elem) || vec_scalar(elem) || scalar_option_elem(elem)
                || nested_row_elem(elem).is_some() {
                elems.insert(elem.to_string());
            }
        }
    };
    for decl in &prog.types {
        for field in decl.all_fields() {
            add(&field.ty, &mut elems);
        }
    }
    for f in prog.functions.iter().filter(|f| f.foreign.is_none()) {
        for p in &f.params {
            add(&p.ty, &mut elems);
        }
        add(&f.ret, &mut elems);
        crate::foreign_shim::walk_stmts(&f.body, &mut |n| match n {
            crate::foreign_shim::Node::Let(l) => add(&l.ty, &mut elems),
            crate::foreign_shim::Node::Expr(e) => {
                if let Some(t) = expr_ty(e) {
                    add(t, &mut elems);
                }
                if let Expr::Call(c) = e {
                    if matches!(c.name.as_str(), "string_eq" | "str_cmp") && !prog.functions.iter().any(|f| f.name == c.name) {
                        elems.insert("u8".into());
                    }
                    if let Some(elem) = native_vec_call_elem(c) {
                        add(&format!("vec<{elem}>"), &mut elems);
                    }
                }
            }
            _ => {}
        });
    }
    // LG7-6: an outer `Vec<Vec<T>>` drops / clones its rows through the row's own helpers
    for row in elems.clone() {
        if let Some(inner) = nested_row_elem(&row) { elems.insert(inner.to_string()); }
    }
    if elems.contains("string") || elems.contains("option<string>") { elems.insert("u8".into()); }
    elems
}

/// An opaque collection/File handle type key; never a bound parameter.
pub fn is_collection(t: &str) -> bool {
    if t.starts_with('\u{1}') || native_vec_elem(t).is_some() {
        return false;
    }
    matches!(crate::emit_common::key_name(t), "vec" | "hashmap" | "hashset" | "string" | "file" | "process" | "process_args" | "socket" | "listener" | "loop")
}

/// G6: a collection type or one anywhere inside its type arguments.
pub fn contains_collection(t: &str) -> bool {
    match crate::gtype::GType::try_from_key(t) {
        Ok(g) => g.contains_collection(),
        Err(_) => false,
    }
}

pub const SIGNED_MIN128: i128 = i128::MIN;
/// P2: bit builtin -> LLVM instruction (Python BIT_LLVM); later batches add entries.
const BIT_LLVM: [(&str, &str); 7] = [
    ("band", "and"),
    ("bor", "or"),
    ("bxor", "xor"),
    ("wrapping_shl", "shl"),
    ("ushr", "lshr"),
    ("wrapping_add", "add"),
    ("wrapping_mul", "mul"),
];

fn bit_operator_llvm(op: &str) -> Option<&'static str> {
    match op {
        "&" => Some("and"),
        "|" => Some("or"),
        "^" => Some("xor"),
        "<<" => Some("shl"),
        ">>" => Some("ashr"),
        _ => None,
    }
}

fn bit_llvm(n: &str) -> Option<&'static str> {
    BIT_LLVM.iter().find(|(k, _)| *k == n).map(|(_, ins)| *ins)
}
pub const OPT: &str = "{ i1, i64 }";
/// Option/Result stored inside a contract aggregate
pub const COPT: &str = "{ i1, i128 }";
const STR_CELL: &str = "{ ptr, i64 }";
pub const ARR: &str = "{ ptr, i64, i64 }"; // P3: owned buffer inside the module: { data, len, cap }; cap = allocated element count
/// R-6g9-1: a borrowed view result `{ data, len }`; it owns nothing and is never freed
pub const VIEW: &str = "{ ptr, i64 }";

/// The function returns a view of its `from` sources.
/// R-6g9-19: a static text result (codegen::static_str_fn) is the same view of a read-only literal global.
pub fn view_ret(f: &Function) -> bool {
    (f.borrowed_result && is_arr_name(&f.ret)) || crate::codegen::static_str_fn(f)
}

// P3: pruv_alloc / pruv_copy (and pruv_alloc_u8 / pruv_copy_v2 in DECLS_U8) are inline module copies of the
// runtime functions of the same name: len <= 0 gives NULL, a len above the runtime's bound panics with the same
// message, and the block comes from pruv_raw_alloc_v3 / pruv_raw_alloc_zeroed_v3 (runtime.c), so the constant
// layout and length checks fold away and only the allocator call is left.
// The allocator entry points (and pruv_free / pruv_free_v2) touch only allocator state the module cannot see, plus
// the freed block itself, so they carry memory(inaccessiblemem / argmem) and a call no longer clobbers the caller's
// loaded values. No willreturn: an allocation failure ends the process.
pub const DECLS: &str = concat!(
    "declare noalias nonnull ptr @pruv_raw_alloc_v3(i64, i64, i64) nounwind memory(inaccessiblemem: readwrite)\n",
    "declare noalias nonnull ptr @pruv_raw_alloc_zeroed_v3(i64, i64, i64) nounwind memory(inaccessiblemem: readwrite)\n",
    "@pruv_alloc_failed_msg = private unnamed_addr constant [18 x i8] c\"allocation failed\\00\"\n",
    "define internal noalias ptr @pruv_alloc(i64 %n, i64 %v) alwaysinline nounwind {\n",
    "entry:\n",
    "  %e = icmp sle i64 %n, 0\n",
    "  br i1 %e, label %none, label %chk\n",
    "none:\n",
    "  ret ptr null\n",
    "chk:\n",
    "  %big = icmp ugt i64 %n, 1152921504606846975\n",
    "  br i1 %big, label %fail, label %ok\n",
    "fail:\n",
    "  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)\n",
    "  unreachable\n",
    "ok:\n",
    "  %z = icmp eq i64 %v, 0\n",
    "  br i1 %z, label %zero, label %fill\n",
    "zero:\n",
    "  %p = call ptr @pruv_raw_alloc_zeroed_v3(i64 %n, i64 8, i64 8)\n",
    "  ret ptr %p\n",
    "fill:\n",
    "  %q = call ptr @pruv_raw_alloc_v3(i64 %n, i64 8, i64 8)\n",
    "  br label %loop\n",
    "loop:\n",
    "  %i = phi i64 [ 0, %fill ], [ %i1, %loop ]\n",
    "  %g = getelementptr inbounds i64, ptr %q, i64 %i\n",
    "  store i64 %v, ptr %g\n",
    "  %i1 = add nuw nsw i64 %i, 1\n",
    "  %d = icmp eq i64 %i1, %n\n",
    "  br i1 %d, label %done, label %loop\n",
    "done:\n",
    "  ret ptr %q\n",
    "}\n",
    "define internal noalias ptr @pruv_copy(ptr nocapture readonly %s, i64 %n) alwaysinline nounwind {\n",
    "entry:\n",
    "  %e = icmp sle i64 %n, 0\n",
    "  br i1 %e, label %none, label %chk\n",
    "none:\n",
    "  ret ptr null\n",
    "chk:\n",
    "  %big = icmp ugt i64 %n, 1152921504606846975\n",
    "  br i1 %big, label %fail, label %ok\n",
    "fail:\n",
    "  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)\n",
    "  unreachable\n",
    "ok:\n",
    "  %q = call ptr @pruv_raw_alloc_v3(i64 %n, i64 8, i64 8)\n",
    "  %b = shl nuw nsw i64 %n, 3\n",
    "  call void @llvm.memcpy.p0.p0.i64(ptr %q, ptr %s, i64 %b, i1 false)\n",
    "  ret ptr %q\n",
    "}\n",
    "declare void @llvm.memcpy.p0.p0.i64(ptr noalias nocapture writeonly, ptr noalias nocapture readonly, i64, i1 immarg)\n",
    "declare void @llvm.memset.p0.i64(ptr nocapture writeonly, i8, i64, i1)\n",
    "declare void @pruv_free(ptr nocapture, i64) nounwind memory(argmem: readwrite, inaccessiblemem: readwrite)\n",
    "declare void @pruv_print_i64(i64) nounwind\n",
    "declare void @pruv_print_bool(i64) nounwind\n",
    "declare void @pruv_panic_oob(i64, i64) noreturn cold nounwind\n",
    "declare void @pruv_panic_arith(ptr) noreturn cold nounwind\n",
    "declare void @pruv_panic_requires(ptr, ptr) noreturn cold nounwind\n",
    "declare void @pruv_panic_undefined(ptr) noreturn cold nounwind\n",
    "declare { i64, i1 } @llvm.sadd.with.overflow.i64(i64, i64)\n",
    "declare { i64, i1 } @llvm.ssub.with.overflow.i64(i64, i64)\n",
    "declare { i64, i1 } @llvm.smul.with.overflow.i64(i64, i64)\n",
    "declare { i128, i1 } @llvm.sadd.with.overflow.i128(i128, i128)\n",
    "declare { i128, i1 } @llvm.ssub.with.overflow.i128(i128, i128)\n",
    "declare { i128, i1 } @llvm.smul.with.overflow.i128(i128, i128)\n",
    "define internal void @pruv_free_nn(ptr %p, i64 %n) alwaysinline nounwind {\n",
    "entry:\n",
    "  %z = icmp eq ptr %p, null\n",
    "  br i1 %z, label %done, label %do\n",
    "do:\n",
    "  call void @pruv_free(ptr %p, i64 %n)\n",
    "  br label %done\n",
    "done:\n",
    "  ret void\n",
    "}\n",
);

/// Declarations appended right after DECLS only for `[u8]` programs (G2 A4 §2.9).
pub const DECLS_U8: &str = concat!(
    "define internal noalias ptr @pruv_alloc_u8(i64 %n, i64 %v) alwaysinline nounwind {\n",
    "entry:\n",
    "  %e = icmp sle i64 %n, 0\n",
    "  br i1 %e, label %none, label %chk\n",
    "none:\n",
    "  ret ptr null\n",
    "chk:\n",
    "  %big = icmp ugt i64 %n, 1099511627776\n",
    "  br i1 %big, label %fail, label %ok\n",
    "fail:\n",
    "  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)\n",
    "  unreachable\n",
    "ok:\n",
    "  %z = icmp eq i64 %v, 0\n",
    "  br i1 %z, label %zero, label %fill\n",
    "zero:\n",
    "  %p = call ptr @pruv_raw_alloc_zeroed_v3(i64 %n, i64 1, i64 1)\n",
    "  ret ptr %p\n",
    "fill:\n",
    "  %q = call ptr @pruv_raw_alloc_v3(i64 %n, i64 1, i64 1)\n",
    "  %b = trunc i64 %v to i8\n",
    "  call void @llvm.memset.p0.i64(ptr %q, i8 %b, i64 %n, i1 false)\n",
    "  ret ptr %q\n",
    "}\n",
    "define internal noalias ptr @pruv_copy_v2(ptr nocapture readonly %s, i64 %n, i64 %sz, i64 %al) alwaysinline nounwind {\n",
    "entry:\n",
    "  %e = icmp sle i64 %n, 0\n",
    "  br i1 %e, label %none, label %chk\n",
    "none:\n",
    "  ret ptr null\n",
    "chk:\n",
    "  %big = icmp ugt i64 %n, 1099511627776\n",
    "  br i1 %big, label %fail, label %ok\n",
    "fail:\n",
    "  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)\n",
    "  unreachable\n",
    "ok:\n",
    "  %q = call ptr @pruv_raw_alloc_v3(i64 %n, i64 %sz, i64 %al)\n",
    "  %b = mul nuw nsw i64 %n, %sz\n",
    "  call void @llvm.memcpy.p0.p0.i64(ptr %q, ptr %s, i64 %b, i1 false)\n",
    "  ret ptr %q\n",
    "}\n",
    "declare void @pruv_free_v2(ptr nocapture, i64, i64, i64) nounwind memory(argmem: readwrite, inaccessiblemem: readwrite)\n",
    "declare void @pruv_panic_elem(i64, ptr) noreturn cold nounwind\n",
    "define internal void @pruv_free_v2_nn(ptr %p, i64 %n, i64 %s, i64 %a) alwaysinline nounwind {\n",
    "entry:\n",
    "  %z = icmp eq ptr %p, null\n",
    "  br i1 %z, label %done, label %do\n",
    "do:\n",
    "  call void @pruv_free_v2(ptr %p, i64 %n, i64 %s, i64 %a)\n",
    "  br label %done\n",
    "done:\n",
    "  ret void\n",
    "}\n",
);

/// P3: only emitted when a tail-filled alloc is lowered (FnGen::tail_fill): `alloc(n, 0)` whose first k elements the
/// next loop overwrites zeroes only elements k..n (k clamped to 0..n); a large block still comes from the zeroed
/// allocator, whose fresh pages are already zero.
pub const DECLS_TAIL: &str = concat!(
    "define internal noalias ptr @pruv_alloc_tail(i64 %n, i64 %k) alwaysinline nounwind {\n",
    "entry:\n",
    "  %e = icmp sle i64 %n, 0\n",
    "  br i1 %e, label %none, label %chk\n",
    "none:\n",
    "  ret ptr null\n",
    "chk:\n",
    "  %big = icmp ugt i64 %n, 1152921504606846975\n",
    "  br i1 %big, label %fail, label %ok\n",
    "fail:\n",
    "  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)\n",
    "  unreachable\n",
    "ok:\n",
    "  %large = icmp ugt i64 %n, 16384\n",
    "  br i1 %large, label %zero, label %part\n",
    "zero:\n",
    "  %p = call ptr @pruv_raw_alloc_zeroed_v3(i64 %n, i64 8, i64 8)\n",
    "  ret ptr %p\n",
    "part:\n",
    "  %q = call ptr @pruv_raw_alloc_v3(i64 %n, i64 8, i64 8)\n",
    "  %k0 = call i64 @llvm.smax.i64(i64 %k, i64 0)\n",
    "  %k1 = call i64 @llvm.smin.i64(i64 %k0, i64 %n)\n",
    "  %g = getelementptr inbounds i64, ptr %q, i64 %k1\n",
    "  %r = sub nuw nsw i64 %n, %k1\n",
    "  %b = shl nuw nsw i64 %r, 3\n",
    "  call void @llvm.memset.p0.i64(ptr %g, i8 0, i64 %b, i1 false)\n",
    "  ret ptr %q\n",
    "}\n",
);
pub const DECLS_TAIL_U8: &str = concat!(
    "define internal noalias ptr @pruv_alloc_tail_u8(i64 %n, i64 %k) alwaysinline nounwind {\n",
    "entry:\n",
    "  %e = icmp sle i64 %n, 0\n",
    "  br i1 %e, label %none, label %chk\n",
    "none:\n",
    "  ret ptr null\n",
    "chk:\n",
    "  %big = icmp ugt i64 %n, 1099511627776\n",
    "  br i1 %big, label %fail, label %ok\n",
    "fail:\n",
    "  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)\n",
    "  unreachable\n",
    "ok:\n",
    "  %large = icmp ugt i64 %n, 131072\n",
    "  br i1 %large, label %zero, label %part\n",
    "zero:\n",
    "  %p = call ptr @pruv_raw_alloc_zeroed_v3(i64 %n, i64 1, i64 1)\n",
    "  ret ptr %p\n",
    "part:\n",
    "  %q = call ptr @pruv_raw_alloc_v3(i64 %n, i64 1, i64 1)\n",
    "  %k0 = call i64 @llvm.smax.i64(i64 %k, i64 0)\n",
    "  %k1 = call i64 @llvm.smin.i64(i64 %k0, i64 %n)\n",
    "  %g = getelementptr inbounds i8, ptr %q, i64 %k1\n",
    "  %r = sub nuw nsw i64 %n, %k1\n",
    "  call void @llvm.memset.p0.i64(ptr %g, i8 0, i64 %r, i1 false)\n",
    "  ret ptr %q\n",
    "}\n",
);
pub const DECLS_MINMAX: &str = "declare i64 @llvm.smax.i64(i64, i64)\ndeclare i64 @llvm.smin.i64(i64, i64)\n";
/// P05G: only emitted when resize is lowered.  resize(a, n, v) with m = len(a) <= n: one uninitialized block of n
/// elements, one memcpy of the m-element prefix, then the n - m tail is set to v (a memset when v is 0 or the
/// elements are bytes).  Every element is written before the block is returned.  n <= 0 gives NULL like pruv_alloc.
pub const DECLS_RESIZE: &str = concat!(
    "define internal noalias ptr @pruv_resize(ptr nocapture readonly %s, i64 %m, i64 %n, i64 %v) alwaysinline nounwind {\n",
    "entry:\n",
    "  %e = icmp sle i64 %n, 0\n",
    "  br i1 %e, label %none, label %chk\n",
    "none:\n",
    "  ret ptr null\n",
    "chk:\n",
    "  %big = icmp ugt i64 %n, 1152921504606846975\n",
    "  br i1 %big, label %fail, label %ok\n",
    "fail:\n",
    "  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)\n",
    "  unreachable\n",
    "ok:\n",
    "  %q = call ptr @pruv_raw_alloc_v3(i64 %n, i64 8, i64 8)\n",
    "  %b = shl nuw nsw i64 %m, 3\n",
    "  call void @llvm.memcpy.p0.p0.i64(ptr %q, ptr %s, i64 %b, i1 false)\n",
    "  %t = getelementptr inbounds i64, ptr %q, i64 %m\n",
    "  %r = sub nuw nsw i64 %n, %m\n",
    "  %z = icmp eq i64 %v, 0\n",
    "  br i1 %z, label %zero, label %fill\n",
    "zero:\n",
    "  %rb = shl nuw nsw i64 %r, 3\n",
    "  call void @llvm.memset.p0.i64(ptr %t, i8 0, i64 %rb, i1 false)\n",
    "  ret ptr %q\n",
    "fill:\n",
    "  %w = icmp eq i64 %r, 0\n",
    "  br i1 %w, label %done, label %loop\n",
    "loop:\n",
    "  %i = phi i64 [ 0, %fill ], [ %i1, %loop ]\n",
    "  %g = getelementptr inbounds i64, ptr %t, i64 %i\n",
    "  store i64 %v, ptr %g\n",
    "  %i1 = add nuw nsw i64 %i, 1\n",
    "  %d = icmp eq i64 %i1, %r\n",
    "  br i1 %d, label %done, label %loop\n",
    "done:\n",
    "  ret ptr %q\n",
    "}\n",
);
pub const DECLS_RESIZE_U8: &str = concat!(
    "define internal noalias ptr @pruv_resize_u8(ptr nocapture readonly %s, i64 %m, i64 %n, i64 %v) alwaysinline nounwind {\n",
    "entry:\n",
    "  %e = icmp sle i64 %n, 0\n",
    "  br i1 %e, label %none, label %chk\n",
    "none:\n",
    "  ret ptr null\n",
    "chk:\n",
    "  %big = icmp ugt i64 %n, 1099511627776\n",
    "  br i1 %big, label %fail, label %ok\n",
    "fail:\n",
    "  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)\n",
    "  unreachable\n",
    "ok:\n",
    "  %q = call ptr @pruv_raw_alloc_v3(i64 %n, i64 1, i64 1)\n",
    "  call void @llvm.memcpy.p0.p0.i64(ptr %q, ptr %s, i64 %m, i1 false)\n",
    "  %t = getelementptr inbounds i8, ptr %q, i64 %m\n",
    "  %r = sub nuw nsw i64 %n, %m\n",
    "  %b = trunc i64 %v to i8\n",
    "  call void @llvm.memset.p0.i64(ptr %t, i8 %b, i64 %r, i1 false)\n",
    "  ret ptr %q\n",
    "}\n",
);
/// LG32 (G-DB52-4): only emitted when `x = resize(x, n, v)` is lowered in place.  The block s (allocated count c, live
/// count m <= n) grows through pruv_regrow_v2 (realloc, so the old block is never live next to the new one) when n > c,
/// else it is kept; then the tail [m, n) is set to v exactly like pruv_resize / pruv_resize_u8.  n <= m (a shrink, which
/// R-6g9-1's scratch resize of an inout view source allows, or an empty array) returns s unchanged.
pub const DECLS_REGROW: &str = concat!(
    "define internal ptr @pruv_regrow(ptr %s, i64 %c, i64 %m, i64 %n, i64 %v) alwaysinline nounwind {\n",
    "entry:\n",
    "  %e = icmp sle i64 %n, %m\n",
    "  br i1 %e, label %none, label %chk\n",
    "none:\n",
    "  ret ptr %s\n",
    "chk:\n",
    "  %big = icmp ugt i64 %n, 1152921504606846975\n",
    "  br i1 %big, label %fail, label %ok\n",
    "fail:\n",
    "  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)\n",
    "  unreachable\n",
    "ok:\n",
    "  %gr = icmp sgt i64 %n, %c\n",
    "  br i1 %gr, label %grow, label %have\n",
    "grow:\n",
    "  %p = call ptr @pruv_regrow_v2(ptr %s, i64 %c, i64 %n, i64 8, i64 8)\n",
    "  br label %have\n",
    "have:\n",
    "  %q = phi ptr [ %s, %ok ], [ %p, %grow ]\n",
    "  %t = getelementptr inbounds i64, ptr %q, i64 %m\n",
    "  %r = sub nuw nsw i64 %n, %m\n",
    "  %z = icmp eq i64 %v, 0\n",
    "  br i1 %z, label %zero, label %fill\n",
    "zero:\n",
    "  %rb = shl nuw nsw i64 %r, 3\n",
    "  call void @llvm.memset.p0.i64(ptr %t, i8 0, i64 %rb, i1 false)\n",
    "  ret ptr %q\n",
    "fill:\n",
    "  %w = icmp eq i64 %r, 0\n",
    "  br i1 %w, label %done, label %loop\n",
    "loop:\n",
    "  %i = phi i64 [ 0, %fill ], [ %i1, %loop ]\n",
    "  %g = getelementptr inbounds i64, ptr %t, i64 %i\n",
    "  store i64 %v, ptr %g\n",
    "  %i1 = add nuw nsw i64 %i, 1\n",
    "  %d = icmp eq i64 %i1, %r\n",
    "  br i1 %d, label %done, label %loop\n",
    "done:\n",
    "  ret ptr %q\n",
    "}\n",
);
pub const DECLS_REGROW_U8: &str = concat!(
    "define internal ptr @pruv_regrow_u8(ptr %s, i64 %c, i64 %m, i64 %n, i64 %v) alwaysinline nounwind {\n",
    "entry:\n",
    "  %e = icmp sle i64 %n, %m\n",
    "  br i1 %e, label %none, label %chk\n",
    "none:\n",
    "  ret ptr %s\n",
    "chk:\n",
    "  %big = icmp ugt i64 %n, 1099511627776\n",
    "  br i1 %big, label %fail, label %ok\n",
    "fail:\n",
    "  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)\n",
    "  unreachable\n",
    "ok:\n",
    "  %gr = icmp sgt i64 %n, %c\n",
    "  br i1 %gr, label %grow, label %have\n",
    "grow:\n",
    "  %p = call ptr @pruv_regrow_v2(ptr %s, i64 %c, i64 %n, i64 1, i64 1)\n",
    "  br label %have\n",
    "have:\n",
    "  %q = phi ptr [ %s, %ok ], [ %p, %grow ]\n",
    "  %t = getelementptr inbounds i8, ptr %q, i64 %m\n",
    "  %r = sub nuw nsw i64 %n, %m\n",
    "  %b = trunc i64 %v to i8\n",
    "  call void @llvm.memset.p0.i64(ptr %t, i8 %b, i64 %r, i1 false)\n",
    "  ret ptr %q\n",
    "}\n",
);
// LG34 (G-LG32-3): the regrow of a narrow (u8/i8/u16/i16/u32/i32) storage layout; size/align are the element's
// constant byte width (1, 2 or 4) so the branches fold after inlining.  Same growth as pruv_regrow, same tail fill as
// pruv_resize_narrow (a memset for 0 or byte elements, else one store loop).
pub const DECLS_REGROW_NARROW: &str = concat!(
    "define internal ptr @pruv_regrow_narrow(ptr %s, i64 %c, i64 %m, i64 %n, i64 %v, i64 %size, i64 %align) alwaysinline nounwind {\n",
    "entry:\n",
    "  %e = icmp sle i64 %n, %m\n",
    "  br i1 %e, label %none, label %chk\n",
    "none:\n",
    "  ret ptr %s\n",
    "chk:\n",
    "  %big = icmp ugt i64 %n, 1099511627776\n",
    "  br i1 %big, label %fail, label %ok\n",
    "fail:\n",
    "  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)\n",
    "  unreachable\n",
    "ok:\n",
    "  %gr = icmp sgt i64 %n, %c\n",
    "  br i1 %gr, label %grow, label %have\n",
    "grow:\n",
    "  %p = call ptr @pruv_regrow_v2(ptr %s, i64 %c, i64 %n, i64 %size, i64 %align)\n",
    "  br label %have\n",
    "have:\n",
    "  %q = phi ptr [ %s, %ok ], [ %p, %grow ]\n",
    "  %b = mul nuw nsw i64 %m, %size\n",
    "  %t = getelementptr inbounds i8, ptr %q, i64 %b\n",
    "  %r = sub nuw nsw i64 %n, %m\n",
    "  %z = icmp eq i64 %v, 0\n",
    "  %one = icmp eq i64 %size, 1\n",
    "  %set = or i1 %z, %one\n",
    "  br i1 %set, label %bytes, label %wide\n",
    "bytes:\n",
    "  %rb = mul nuw nsw i64 %r, %size\n",
    "  %vb = trunc i64 %v to i8\n",
    "  call void @llvm.memset.p0.i64(ptr %t, i8 %vb, i64 %rb, i1 false)\n",
    "  ret ptr %q\n",
    "wide:\n",
    "  %w = icmp eq i64 %r, 0\n",
    "  br i1 %w, label %done, label %pick\n",
    "pick:\n",
    "  %two = icmp eq i64 %size, 2\n",
    "  %v16 = trunc i64 %v to i16\n",
    "  %v32 = trunc i64 %v to i32\n",
    "  br i1 %two, label %loop16, label %loop32\n",
    "loop16:\n",
    "  %i = phi i64 [ 0, %pick ], [ %i1, %loop16 ]\n",
    "  %g = getelementptr inbounds i16, ptr %t, i64 %i\n",
    "  store i16 %v16, ptr %g\n",
    "  %i1 = add nuw nsw i64 %i, 1\n",
    "  %d = icmp eq i64 %i1, %r\n",
    "  br i1 %d, label %done, label %loop16\n",
    "loop32:\n",
    "  %j = phi i64 [ 0, %pick ], [ %j1, %loop32 ]\n",
    "  %h = getelementptr inbounds i32, ptr %t, i64 %j\n",
    "  store i32 %v32, ptr %h\n",
    "  %j1 = add nuw nsw i64 %j, 1\n",
    "  %k = icmp eq i64 %j1, %r\n",
    "  br i1 %k, label %done, label %loop32\n",
    "done:\n",
    "  ret ptr %q\n",
    "}\n",
);
pub const DECL_REGROW_V2: &str = "declare ptr @pruv_regrow_v2(ptr, i64, i64, i64, i64) nounwind\n";
/// P05G: resize of a narrow (u8/i8/u16/i16/u32/i32) storage layout, size/align are the element's constant byte width
/// (1, 2 or 4) so the branches fold after inlining.  Same shape as pruv_resize: one uninitialized block, one memcpy
/// of the prefix, the tail set once (a memset for 0 or byte elements, else one store loop).  n <= 2^40 is proved
/// or checked by the caller before the helper runs.
pub const DECLS_RESIZE_NARROW: &str = concat!(
    "define internal noalias ptr @pruv_resize_narrow(ptr nocapture readonly %s, i64 %m, i64 %n, i64 %v, i64 %size, i64 %align) alwaysinline nounwind {\n",
    "entry:\n",
    "  %e = icmp sle i64 %n, 0\n",
    "  br i1 %e, label %none, label %chk\n",
    "none:\n",
    "  ret ptr null\n",
    "chk:\n",
    "  %big = icmp ugt i64 %n, 1099511627776\n",
    "  br i1 %big, label %fail, label %ok\n",
    "fail:\n",
    "  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)\n",
    "  unreachable\n",
    "ok:\n",
    "  %q = call ptr @pruv_raw_alloc_v3(i64 %n, i64 %size, i64 %align)\n",
    "  %b = mul nuw nsw i64 %m, %size\n",
    "  call void @llvm.memcpy.p0.p0.i64(ptr %q, ptr %s, i64 %b, i1 false)\n",
    "  %t = getelementptr inbounds i8, ptr %q, i64 %b\n",
    "  %r = sub nuw nsw i64 %n, %m\n",
    "  %z = icmp eq i64 %v, 0\n",
    "  %one = icmp eq i64 %size, 1\n",
    "  %set = or i1 %z, %one\n",
    "  br i1 %set, label %bytes, label %wide\n",
    "bytes:\n",
    "  %rb = mul nuw nsw i64 %r, %size\n",
    "  %vb = trunc i64 %v to i8\n",
    "  call void @llvm.memset.p0.i64(ptr %t, i8 %vb, i64 %rb, i1 false)\n",
    "  ret ptr %q\n",
    "wide:\n",
    "  %w = icmp eq i64 %r, 0\n",
    "  br i1 %w, label %done, label %pick\n",
    "pick:\n",
    "  %two = icmp eq i64 %size, 2\n",
    "  %v16 = trunc i64 %v to i16\n",
    "  %v32 = trunc i64 %v to i32\n",
    "  br i1 %two, label %loop16, label %loop32\n",
    "loop16:\n",
    "  %i = phi i64 [ 0, %pick ], [ %i1, %loop16 ]\n",
    "  %g = getelementptr inbounds i16, ptr %t, i64 %i\n",
    "  store i16 %v16, ptr %g\n",
    "  %i1 = add nuw nsw i64 %i, 1\n",
    "  %d = icmp eq i64 %i1, %r\n",
    "  br i1 %d, label %done, label %loop16\n",
    "loop32:\n",
    "  %j = phi i64 [ 0, %pick ], [ %j1, %loop32 ]\n",
    "  %h = getelementptr inbounds i32, ptr %t, i64 %j\n",
    "  store i32 %v32, ptr %h\n",
    "  %j1 = add nuw nsw i64 %j, 1\n",
    "  %c = icmp eq i64 %j1, %r\n",
    "  br i1 %c, label %done, label %loop32\n",
    "done:\n",
    "  ret ptr %q\n",
    "}\n",
);

/// G2 A5: declarations appended after DECLS_U8 only for programs that use `[bool]`.
pub const DECLS_BOOL: &str = "declare void @pruv_check_bool(ptr nocapture readonly, i64) nounwind\n";

/// G2 B2: declarations appended only for programs that use `str` (after DECLS_U8 and after DECLS_BOOL).
/// SD-LANG-5 (R-6e-28b): `str_parse_i64` on LLVM, the same text rule as Rust `str::parse::<i64>`: an optional
/// leading `+` or `-`, then one or more ASCII digits and nothing else; a value outside i64 is None. The magnitude is
/// accumulated in i128 and stops above 2^63, so no step leaves i128.
pub const DECLS_PARSE_I64: &str = concat!(
    "define internal { i1, i64 } @pruv_parse_i64(ptr nocapture readonly %s, i64 %n) nounwind willreturn memory(argmem: read) {\n",
    "entry:\n",
    "  %e = icmp sle i64 %n, 0\n",
    "  br i1 %e, label %bad, label %first\n",
    "first:\n",
    "  %c0 = load i8, ptr %s\n",
    "  %neg = icmp eq i8 %c0, 45\n",
    "  %pos = icmp eq i8 %c0, 43\n",
    "  %sg = or i1 %neg, %pos\n",
    "  %st = zext i1 %sg to i64\n",
    "  %only = icmp eq i64 %st, %n\n",
    "  br i1 %only, label %bad, label %loop\n",
    "loop:\n",
    "  %i = phi i64 [ %st, %first ], [ %i1, %next ]\n",
    "  %acc = phi i128 [ 0, %first ], [ %acc1, %next ]\n",
    "  %p = getelementptr inbounds i8, ptr %s, i64 %i\n",
    "  %c = load i8, ptr %p\n",
    "  %d8 = sub i8 %c, 48\n",
    "  %isd = icmp ult i8 %d8, 10\n",
    "  br i1 %isd, label %dig, label %bad\n",
    "dig:\n",
    "  %d = zext i8 %d8 to i128\n",
    "  %m = mul nuw nsw i128 %acc, 10\n",
    "  %acc1 = add nuw nsw i128 %m, %d\n",
    "  %big = icmp ugt i128 %acc1, 9223372036854775808\n",
    "  br i1 %big, label %bad, label %next\n",
    "next:\n",
    "  %i1 = add nuw nsw i64 %i, 1\n",
    "  %end = icmp eq i64 %i1, %n\n",
    "  br i1 %end, label %done, label %loop\n",
    "done:\n",
    "  %top = icmp eq i128 %acc1, 9223372036854775808\n",
    "  %posbig = and i1 %top, %pos\n",
    "  %plain = xor i1 %sg, true\n",
    "  %plainbig = and i1 %top, %plain\n",
    "  %over = or i1 %posbig, %plainbig\n",
    "  br i1 %over, label %bad, label %ok\n",
    "ok:\n",
    "  %mag = trunc i128 %acc1 to i64\n",
    "  %negv = sub i64 0, %mag\n",
    "  %v = select i1 %neg, i64 %negv, i64 %mag\n",
    "  %r0 = insertvalue { i1, i64 } { i1 true, i64 0 }, i64 %v, 1\n",
    "  ret { i1, i64 } %r0\n",
    "bad:\n",
    "  ret { i1, i64 } { i1 false, i64 0 }\n",
    "}\n",
);

/// LG-25 (P17, R-6e-28): `string_push_int` / `string_push_int_pad` on LLVM. Writes the decimal text of `x` (a `-`
/// for a negative value, then at least `w` digits padded with `0`; `w` is 0 for the plain form) into the 20-byte
/// `out` and returns its length, as Rust `write!(s, "{}", x)` / `write!(s, "{:0w$}", x)` does before its one
/// `push_str`. The magnitude is `0 - x` as unsigned, so i64::MIN gives 9223372036854775808.
pub const DECLS_INT_TEXT: &str = concat!(
    "define internal i64 @pruv_i64_text(i64 %x, i64 %w, ptr nocapture writeonly %out) nounwind willreturn memory(argmem: write) {\n",
    "entry:\n",
    "  %neg = icmp slt i64 %x, 0\n",
    "  %nx = sub i64 0, %x\n",
    "  %mag = select i1 %neg, i64 %nx, i64 %x\n",
    "  %sign = zext i1 %neg to i64\n",
    "  br label %count\n",
    "count:\n",
    "  %cv = phi i64 [ %mag, %entry ], [ %cq, %count ]\n",
    "  %cn = phi i64 [ 1, %entry ], [ %cn1, %count ]\n",
    "  %cq = udiv i64 %cv, 10\n",
    "  %cn1 = add nuw nsw i64 %cn, 1\n",
    "  %cm = icmp uge i64 %cv, 10\n",
    "  br i1 %cm, label %count, label %sized\n",
    "sized:\n",
    "  %wide = icmp ugt i64 %w, %cn\n",
    "  %digits = select i1 %wide, i64 %w, i64 %cn\n",
    "  %total = add nuw nsw i64 %sign, %digits\n",
    "  br i1 %neg, label %minus, label %fill\n",
    "minus:\n",
    "  store i8 45, ptr %out\n",
    "  br label %fill\n",
    "fill:\n",
    "  %padn = sub nuw nsw i64 %digits, %cn\n",
    "  %pp = getelementptr inbounds i8, ptr %out, i64 %sign\n",
    "  call void @llvm.memset.p0.i64(ptr %pp, i8 48, i64 %padn, i1 false)\n",
    "  br label %write\n",
    "write:\n",
    "  %v = phi i64 [ %mag, %fill ], [ %q, %write ]\n",
    "  %i = phi i64 [ %total, %fill ], [ %i1, %write ]\n",
    "  %q = udiv i64 %v, 10\n",
    "  %qm = mul i64 %q, 10\n",
    "  %r = sub i64 %v, %qm\n",
    "  %r8 = trunc i64 %r to i8\n",
    "  %d = add nuw i8 %r8, 48\n",
    "  %i1 = sub nuw nsw i64 %i, 1\n",
    "  %p = getelementptr inbounds i8, ptr %out, i64 %i1\n",
    "  store i8 %d, ptr %p\n",
    "  %more = icmp uge i64 %v, 10\n",
    "  br i1 %more, label %write, label %done\n",
    "done:\n",
    "  ret i64 %total\n",
    "}\n",
);

pub const DECLS_STR: &str = concat!(
    "declare i32 @pruv_str_boundary(ptr nocapture readonly, i64, i64) nounwind willreturn memory(argmem: read)\n",
    "declare noalias ptr @pruv_substr(ptr nocapture readonly, i64, i64, i64) nounwind\n",
    "declare void @pruv_panic_slice(ptr, i64, i64, i64) noreturn cold nounwind\n",
    "declare void @pruv_check_utf8(ptr nocapture readonly, i64) nounwind\n",
);

/// G3 A4: declaration of the representation-check panic, only emitted when some wrapper rejects an invalid enum ordinal.
pub const DECLS_REPR: &str = "declare void @pruv_panic_repr(i64, ptr) noreturn cold nounwind\n";

/// G9 A3: only emitted when the program has a recursive (boxed) edge. The marker global is kept alive through
/// @llvm.used, so linking a runtime without pruv_runtime_nodes_v1 fails even when no node helper survives inlining.
pub const DECLS_NODE: &str = concat!(
    "declare noalias ptr @pruv_node_alloc_v1(i64, i64) nounwind\n",
    "declare noalias ptr @pruv_node_realloc_v1(ptr, i64, i64, i64) nounwind\n",
    "declare void @pruv_node_free_v1(ptr nocapture, i64, i64) nounwind\n",
    "declare void @pruv_runtime_nodes_v1() nounwind\n",
    "@pruv_nodes_marker = internal global ptr @pruv_runtime_nodes_v1\n",
    "@llvm.used = appending global [1 x ptr] [ptr @pruv_nodes_marker], section \"llvm.metadata\"\n",
);

/// Name prefix of a generated generic nominal instance (`pruv_g3_t_...`).
pub const G3_TYPE_PREFIX: &str = "pruv_g3_t_";

/// G3 A4: true for a structured built-in application key `option<X>` / `result<X>` (X != i64); the legacy
/// `option` / `result` constants are not applications.
pub fn is_gopt(t: &str) -> bool {
    t.starts_with("option<") || t.starts_with("result<")
}

/// The argument key X of `option<X>` / `result<X>` (only for a key accepted by `is_gopt`).
pub fn g_arg(t: &str) -> &str {
    g_args(t).0
}

fn view_base(t: &str) -> Option<&str> {
    t.strip_prefix("@ref<")?.strip_suffix('>').filter(|base| *base == ARRAY_U16 || crate::borrowed::is_view_base(base))
}

pub fn g_error(t: &str) -> &str {
    g_args(t).1
}

fn g_args(t: &str) -> (&str, &str) {
    let args = &t[7..t.len() - 1];
    if t.starts_with("result<") {
        let mut depth = 0;
        for (i, byte) in args.bytes().enumerate() {
            match byte {
                b'<' => depth += 1,
                b'>' => depth -= 1,
                b',' if depth == 0 => return (&args[..i], &args[i + 1..]),
                _ => {}
            }
        }
    }
    (args, "i64")
}

/// A user struct/enum (including generated generic instances) or a new Option/Result application.
pub fn is_agg(t: &str) -> bool {
    t == "boxed_str" || native_vec_elem(t).is_some() || is_gopt(t) || crate::emit_common::is_user_key(t)
}

/// Types whose external word form follows the G3 rules (tag normalization, inactive words zero, enum check).
pub fn is_new_app(t: &str) -> bool {
    is_gopt(t) || (is_user_type(t) && t.starts_with(G3_TYPE_PREFIX))
}

const ARRAY_F64: &str = "array<f64>";
const ARRAY_U16: &str = "array_u16";
const ARRAY_U8: &str = "array_u8";
const ARRAY_BOOL: &str = "array_bool"; // G2 A5
const STR: &str = "str"; // G2 B2

fn is_u8_ty(t: &Option<String>) -> bool {
    t.as_deref() == Some(ARRAY_U8)
}

/// G2 B2: str value (code and contract reads use the same spelling as u8)
fn is_strv(t: &Option<String>) -> bool {
    t.as_deref() == Some(STR)
}

/// G2 B2: whether this is the internal type name of an array or str (`{ ptr, i64 }` representation)
fn is_arr_name(n: &str) -> bool {
    is_array_name(n) || n == STR
}

/// G2 A5: byte arrays (u8, bool, str) — GEP i8, copy/free v2 (1,1)
fn is_bytes_ty(t: &Option<String>) -> bool {
    matches!(t.as_deref(), Some(ARRAY_U8) | Some(ARRAY_BOOL) | Some(STR))
}

/// Declared buffer type carried through values and slots. Plain i64 arrays use the storage plan.
fn elem_ty(t: &str) -> Option<String> {
    match t {
        ARRAY_F64 => Some(t.to_string()),
        ARRAY_U16 => Some(ARRAY_U16.to_string()),
        ARRAY_U8 => Some(ARRAY_U8.to_string()),
        ARRAY_BOOL => Some(ARRAY_BOOL.to_string()),
        STR => Some(STR.to_string()),
        _ => None,
    }
}

/// The layout of declared u16 buffers is fixed independently of storage inference.
fn buffer_layout(v: &V) -> &'static str {
    if v.ty.as_deref() == Some(ARRAY_U16) { "u16" } else { v.layout }
}

fn declared_buffer_size(ty: &Option<String>) -> Option<usize> {
    if is_bytes_ty(ty) {
        Some(1)
    } else if ty.as_deref() == Some(ARRAY_U16) {
        Some(2)
    } else {
        None
    }
}

fn buffer_size(v: &V) -> usize {
    declared_buffer_size(&v.ty).unwrap_or_else(|| elem_size(v.layout))
}

fn same_range_layout(a: &V, b: &V) -> bool {
    (is_bytes_ty(&a.ty) && is_bytes_ty(&b.ty))
        || (a.ty.as_deref() == Some(ARRAY_U16) && a.ty == b.ty)
        || (elem_ir(a) == "i64" && elem_ir(b) == "i64")
}

/// Physical element type, independent of the logical array element type.
fn elem_ir(v: &V) -> &'static str {
    if v.ty.as_deref() == Some(ARRAY_F64) {
        "double"
    } else if is_bytes_ty(&v.ty) {
        "i8"
    } else {
        match buffer_layout(v) { "u8" | "i8" => "i8", "u16" | "i16" => "i16", "u32" | "i32" => "i32", _ => "i64" }
    }
}

const NONE_ATTR: &str = "'NoneType' object has no attribute 'name'";
const IDX_ERR: &str = "list index out of range";

// ---------- type helpers ----------

pub fn mangle(n: &str) -> String {
    let mut out = String::new();
    for c in n.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        } else {
            out.push_str(&format!("${:04x}", c as u32));
        }
    }
    out
}

/// P7-1: the fixed-array type of a type key.
fn fixed_key(t: &str) -> Option<crate::gtype::GType> {
    if !crate::gtype::is_g3_key(t) {
        return None;
    }
    crate::gtype::GType::try_from_key(t).ok().filter(crate::gtype::GType::is_fixed)
}

/// P7-1: the byte size of a fixed-array element in memory.
fn fixed_elem_bytes(e: &crate::gtype::GType) -> u64 {
    crate::gtype::GType::fixed_elem_bytes(e)
}

/// P7-1: the in-memory IR type of a fixed-array element.
fn fixed_elem_ir(e: &crate::gtype::GType) -> String {
    match e.name.as_str() {
        "bool" => "i8".into(),
        "str" => STR_CELL.into(),
        _ => lty(&e.name),
    }
}

/// The internal SSA type of a Pruv type
pub fn lty(t: &str) -> String {
    if t == "boxed_str" { return VIEW.into(); }
    if t == RECORD_REF { return "ptr".into(); }
    if let Some(f) = fixed_key(t) {
        // P7-1: `[T; N]` is `[N x E]` in memory (bool is i8, char i32)
        let (e, n) = f.fixed_parts().unwrap();
        return format!("[{} x {}]", n, fixed_elem_ir(e));
    }
    if native_vec_elem(t).is_some() {
        return native_vec_header(native_deque(t)).to_string();
    }
    if is_collection(t) {
        // G6 A3: opaque handle
        return "ptr".to_string();
    }
    if is_gopt(t) {
        return st(t, false);
    }
    match t {
        _ if crate::intwidth::of(t).is_some() => vkind(t).name().to_string(),
        "f64" => "double".to_string(),
        "bool" => "i1".to_string(),
        "unit" => "void".to_string(),
        ARRAY_F64 | "array" | "array_u8" | "array_u16" | "array_bool" | "str" => ARR.to_string(), // G2 A5, B2
        "option" | "result" => OPT.to_string(),
        _ => format!("%pruv_t_{}", t),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    F64,
    I64,
    Narrow(&'static crate::intwidth::IntWidth),
    I1,
    I128,
    Arr,
    Opt,
    Unit,
    Agg,
    /// G6 A3: opaque handle of a Vec/HashMap/String box (a = ptr, ty = the collection type)
    Coll,
    /// G9 contract evaluation: a = ptr to the REAL storage of an extended value, ty = its type
    Ref,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::F64 => "double",
            Kind::Coll => "coll",
            Kind::Ref => "ref",
            Kind::I64 => crate::intwidth::I64.llvm(),
            Kind::Narrow(width) => width.llvm(),
            Kind::I1 => "i1",
            Kind::I128 => "i128",
            Kind::Arr => "arr",
            Kind::Opt => "opt",
            Kind::Unit => "unit",
            Kind::Agg => "agg",
        }
    }

    fn int_width(self) -> Option<&'static crate::intwidth::IntWidth> {
        match self {
            Kind::I64 => Some(&crate::intwidth::I64),
            Kind::Narrow(width) => Some(width),
            _ => None,
        }
    }
}

/// P3: IR spelling of an integer literal; values above i64 max (u64/usize) become their two's-complement i64 form
fn ir_int(v: &str) -> String {
    match v.parse::<i128>() {
        Ok(n) if n > i64::MAX as i128 && n <= u64::MAX as i128 => (n as u64 as i64).to_string(),
        _ => v.to_string(),
    }
}

pub fn vkind(t: &str) -> Kind {
    if is_collection(t) {
        // G6 A3
        return Kind::Coll;
    }
    if is_gopt(t) {
        return Kind::Agg;
    }
    if let Some(width) = crate::intwidth::of(t) {
        return if width == &crate::intwidth::I64 { Kind::I64 } else { Kind::Narrow(width) };
    }
    match t {
        "f64" => Kind::F64,
        "bool" => Kind::I1,
        "unit" => Kind::Unit,
        ARRAY_F64 | "array" | "array_u8" | "array_u16" | "array_bool" | "str" => Kind::Arr, // G2 A5, B2
        "option" | "result" => Kind::Opt,
        _ => Kind::Agg,
    }
}

/// R-6g9-2: storage type of the field declaration f: a `ref` buffer field is the VIEW pair { ptr, i64 } inline
/// (Rust `&'a [u8]`), every other field is st(f.ty)
pub fn fst(f: &FieldDecl, c: bool) -> String {
    if f.borrowed { VIEW.to_string() } else { st(&f.ty, c) }
}

/// R-6g9-2: the { data, len } pair of the buffer field at gp. A `ref` field is the pair itself and an owned field
/// starts with it ({ data, len, cap }), so every reader that needs only data and len goes through here
fn g9_pair(g: &mut FnGen, gp: &str) -> R<(String, String)> {
    let d = g.op(format!("load ptr, ptr {gp}"))?;
    let lp = g.op(format!("getelementptr inbounds {VIEW}, ptr {gp}, i32 0, i32 1"))?;
    let n = g.op(format!("load i64, ptr {lp}"))?;
    Ok((d, n))
}

/// Storage type of a value inside an aggregate (c: contract/i128 form)
pub(crate) fn sum_tag_ty(ty: &str, contract: bool) -> &'static str {
    let _ = (ty, contract);
    "i1"
}

pub fn st(t: &str, c: bool) -> String {
    if t == "boxed_str" { return VIEW.into(); }
    if fixed_key(t).is_some() {
        // P7-1 B: an inline `[T; N]` field is its `[N x E]` memory in both forms (contracts read it in place)
        return lty(t);
    }
    if view_base(t).is_some() {
        return VIEW.to_string();
    }
    if native_vec_elem(t).is_some() {
        return native_vec_header(native_deque(t)).to_string();
    }
    if is_collection(t) {
        return "ptr".to_string();
    }
    if is_gopt(t) {
        let x = st(g_arg(t), c);
        if t.starts_with("option<") {
            return format!("{{ {}, {} }}", sum_tag_ty(t, c), x);
        }
        return format!("{{ i1, {}, {} }}", x, st(g_error(t), c));
    }
    match t {
        // LB8 R-6g7-1: the Ok slot of Result<(), E> is empty
        "unit" => "{}".to_string(),
        _ if crate::intwidth::of(t).is_some() => {
            if c { "i128" } else { vkind(t).name() }.to_string()
        }
        "f64" => "double".to_string(),
        "bool" => "i1".to_string(),
        "option" | "result" => {
            if c {
                COPT.to_string()
            } else {
                OPT.to_string()
            }
        }
        // G9 A3: buffer fields keep the { ptr, i64 } form
        ARRAY_F64 | "array" | "array_u8" | "array_u16" | "array_bool" | "str" => ARR.to_string(),
        _ => format!("%pruv_{}_{}", if c { "c" } else { "t" }, t),
    }
}

/// G9 field label as in prog.g9.boxed: "Struct.field" or "Enum::Variant.field"
pub fn fld_label(dname: &str, vname: Option<&str>, fname: &str) -> String {
    match vname {
        None => format!("{}.{}", dname, fname),
        Some(v) => format!("{}::{}.{}", dname, v, fname),
    }
}

/// Type table of a program (Python `new_tt`): SCC-condensed declaration order for G9 programs (identical to
/// TypeTable::new otherwise), plus the G9 metadata sets tt.g9_ext (extended declaration names) and tt.g9_boxed.
pub fn new_tt(prog: &Program) -> TypeTable {
    let mut tt = crate::emit_common::make_type_table(prog);
    if let Some(meta) = &prog.g9 {
        tt.g9_ext = meta.extended.iter().cloned().collect();
        tt.g9_boxed = meta.boxed.iter().cloned().collect();
    }
    let reachable = abi_layout_types(prog, &tt);
    // Preserve the published C layouts, foreign types, payload fields and error words.
    // Only the explicit Rust entry ABI opts into byte storage.
    if prog.explicit.is_some() && !tt.raw_c && prog.functions.iter().all(|f| f.foreign.is_none()) {
        for name in &reachable {
            if fieldless_enum(&tt, name) && matches!(tt.decl(name), Some(TypeDecl::Enum(e)) if e.variants.len() <= 256) {
                tt.byte_enums.insert(name.clone());
            }
        }
        for d in &tt.decls {
            if let TypeDecl::Enum(e) = d {
                for field in e.variants.iter().flat_map(|v| &v.fields) {
                    tt.byte_enums.remove(host_option_payload(&field.ty).unwrap_or(&field.ty));
                }
            }
        }
        for f in &prog.functions {
            if f.ret.starts_with("result<") { tt.byte_enums.remove(g_error(&f.ret)); }
            // Existing raw slice and read-vector callers supply an array of i64 tags.
            for elem in f.params.iter().filter_map(|p| native_vec_elem(&p.ty)) {
                tt.byte_enums.remove(elem);
            }
        }
    }
    tt.union_words = enum_union_words(&tt, &reachable);
    let mut native_values = HashSet::new();
    for (f, mark) in prog.functions.iter().zip(prog.explicit.iter().flat_map(|m| &m.fns)) {
        if !mark.host_entry { continue; }
        for ty in std::iter::once(&f.ret).chain(f.params.iter().map(|p| &p.ty)) {
            // GAPFIX-30: also the element enum of an `Option<Vec<E>>` entry param or result and of the Ok vector of
            // a `Result<Vec<E>, F>` entry result
            if let Some(e) = host_vec_enum(&tt, ty).or_else(|| host_option_payload(ty).and_then(|t| host_vec_enum(&tt, t)))
                .or_else(|| result_vec_ok_elem(&tt, ty).and_then(|_| host_vec_enum(&tt, g_arg(ty)))) {
                native_values.insert(e.name.clone());
            }
            if let Some(e) = host_enum(&tt, ty) {
                let size = crate::abi::enum_size(&tt, e);
                tt.union_words.insert(ty.clone(), size / 8 - 1);
            }
        }
    }
    for ty in &reachable {
        if let Some(s) = host_record_any(&tt, ty) {
            for f in &s.fields {
                // GAPFIX-30 audit: and the element enum of an `Option<Vec<E>>` field
                if let Some(e) = value_enum(&tt, &f.ty).or_else(|| host_vec_enum(&tt, &f.ty))
                    .or_else(|| host_option_payload(&f.ty).and_then(|t| host_vec_enum(&tt, t))) {
                    native_values.insert(e.name.clone());
                }
            }
        }
    }
    for ty in native_values {
        let e = host_field_enum(&tt, &ty).unwrap();
        if e.variants.iter().any(|v| !v.fields.is_empty()) {
            tt.union_words.insert(ty, crate::abi::enum_size(&tt, e) / 8 - 1);
        }
    }
    for ty in reachable {
        if let Some(e) = host_enum(&tt, &ty) {
            tt.union_words.insert(ty, crate::abi::enum_size(&tt, e) / 8 - 1);
        }
    }
    tt
}

/// Nominal types reachable from a foreign signature or a host ABI entry.
fn abi_layout_types(prog: &Program, tt: &TypeTable) -> HashSet<String> {
    use crate::gtype::{dependencies, GType};
    let explicit = prog.explicit.as_ref();
    let mut work = Vec::new();
    for (i, f) in prog.functions.iter().enumerate() {
        let host = explicit.and_then(|x| x.fns.get(i)).is_some_and(|mk| mk.host_entry);
        if f.foreign.is_some() || host || is_host_abi_fn(f, tt, explicit.is_some(), host) {
            for ty in f.params.iter().map(|p| &p.ty).chain(std::iter::once(&f.ret)) {
                work.extend(dependencies(&GType::from_key(ty)));
            }
        }
    }
    let mut seen = HashSet::new();
    while let Some(name) = work.pop() {
        if let Some(decl) = tt.decl(&name) {
            if seen.insert(name) {
                work.extend(tt.deps(decl));
            }
        }
    }
    seen
}

const UNION_LIMIT: usize = 1 << 40; // same limit as pruvc/llvmgen.py

fn limited(r: (usize, usize)) -> Option<(usize, usize)> {
    (r.0 <= UNION_LIMIT && r.1 <= UNION_LIMIT).then_some(r)
}

/// Word bounds of code-form enum payloads. Unknown or wider leaves rule out overlap.
/// Each bound is (words, low): words bounds the overlapped size in 8-byte words, low is a lower bound of the
/// flattened size in bytes. An enum overlaps only when 8 * (1 + W) is at most low rounded up to 8, so the union
/// form is never larger than the flattened one on 64-bit targets. Bounds above UNION_LIMIT rule out overlap; sums
/// saturate, so both compilers decide as with exact arithmetic.
fn enum_union_words(tt: &TypeTable, abi_types: &HashSet<String>) -> HashMap<String, usize> {
    fn bound(
        tt: &TypeTable,
        abi_types: &HashSet<String>,
        bounds: &mut HashMap<String, Option<(usize, usize)>>,
        unions: &mut HashMap<String, usize>,
        ty: &str,
    ) -> Option<(usize, usize)> {
        if native_vec_elem(ty).is_some() {
            return Some(if native_deque(ty) { (4, 32) } else { (3, 24) });
        }
        if is_collection(ty) {
            return Some((1, 8));
        }
        if is_gopt(ty) {
            let ok = bound(tt, abi_types, bounds, unions, g_arg(ty))?;
            let err = if ty.starts_with("result<") {
                bound(tt, abi_types, bounds, unions, g_error(ty))?
            } else {
                (0, 0)
            };
            return limited((1 + ok.0 + err.0, 1 + ok.1 + err.1));
        }
        if let Some(width) = crate::intwidth::of(ty) {
            // A field takes at most one word including alignment padding.
            return Some((1, width.bits.div_ceil(8) as usize));
        }
        match ty {
            "f64" => return Some((1, 8)),
            "bool" => return Some((1, 1)),
            "option" | "result" => return Some((2, 2)),
            ARRAY_F64 | "array" | "array_u8" | "array_u16" | "array_bool" | "str" => return Some((3, 24)),
            _ => {}
        }
        if let Some(&words) = bounds.get(ty) {
            return words;
        }
        let d = tt.decl(ty)?;
        // Recursive references in the emitted types go through boxes or vector descriptors.
        bounds.insert(ty.to_string(), None);
        let mut fields_bound = |fields: &[FieldDecl], variant| {
            let mut sum: (usize, usize) = (0, 0);
            for f in fields {
                let b = if f.borrowed {
                    (2, 16)
                } else if tt.g9_boxed.contains(&fld_label(d.name(), variant, &f.name)) {
                    (1, 8)
                } else {
                    bound(tt, abi_types, bounds, unions, &f.ty)?
                };
                sum = (sum.0.saturating_add(b.0), sum.1.saturating_add(b.1));
            }
            limited(sum)
        };
        let total = match d {
            TypeDecl::Struct(s) => fields_bound(&s.fields, None),
            TypeDecl::Enum(e) => {
                let mut count = 0;
                let mut sum: (usize, usize) = (0, 0);
                let mut max = 1;
                for v in e.variants.iter().filter(|v| !v.fields.is_empty()) {
                    let b = fields_bound(&v.fields, Some(&v.name))?;
                    count += 1;
                    sum = (sum.0.saturating_add(b.0), sum.1.saturating_add(b.1));
                    max = max.max(b.0);
                }
                let flat_low = sum.1.saturating_add(15) / 8 * 8;
                if count >= 2 && !abi_types.contains(ty) && 8 * (1 + max) <= flat_low {
                    unions.insert(ty.to_string(), max);
                    limited((1 + max, 8 * (1 + max)))
                } else {
                    limited((sum.0.saturating_add(1), sum.1.saturating_add(8)))
                }
            }
        };
        bounds.insert(ty.to_string(), total);
        total
    }

    let mut bounds = HashMap::new();
    let mut unions = HashMap::new();
    for d in tt.ordered() {
        bound(tt, abi_types, &mut bounds, &mut unions, d.name());
    }
    unions
}

/// t is an extended user type (G9): recursive, or holding a buffer or an extended type
pub fn is_ext_t(tt: &TypeTable, t: &str) -> bool {
    t == "boxed_str" || native_vec_elem(t).is_some() || owned_sum(t) || tt.g9_ext.contains(t)
}

/// G5 A3: some parameter has the inout mode (a mutable borrow of caller storage)
pub fn has_inout(f: &Function) -> bool {
    f.params.iter().any(|p| p.mode_pos.is_some())
}

pub fn has_take_array(f: &Function) -> bool {
    f.params.iter().any(|p| p.take && is_array_name(&p.ty))
}

/// LMAPAL-G3: a host entry whose take arrays are all `[u8]` (no inout, no tuple parameter) takes each one as an owned
/// `{ ptr, len, cap }` descriptor (the Rust binding's `Vec<u8>`) handed to the body's (a, n, c) parameter
pub(crate) fn host_take_bytes(f: &Function) -> bool {
    has_take_array(f) && !has_inout(f)
        && f.params.iter().all(|p| !(p.take && is_array_name(&p.ty)) || p.ty == "array_u8")
        && !f.params.iter().any(|p| crate::gtype::is_tuple_name(&p.ty))
}

fn has_option_str_view_param(f: &Function) -> bool {
    f.params.iter().any(|p| crate::borrowed::is_option_str_view(&p.ty))
}

/// Legacy functions with extended, inout, take-array or unsupported integer signatures use only internal entry points.
/// R-6g9-1: a borrowed result (a { ptr, i64 } view the host would read as an owned array) is internal too
pub fn is_internal_fn(f: &Function, tt: &TypeTable) -> bool {
    has_ext_sig(f, tt) || has_inout(f) || has_take_array(f) || f.borrowed_result || has_option_str_view_param(f)
        || crate::emit_common::has_llvm_unsupported_int_sig(f, tt)
}

/// A signature excluded from C ABI generation: extended aggregates.
pub fn has_ext_sig(f: &Function, tt: &TypeTable) -> bool {
    f.params.iter().any(|p| is_ext_t(tt, &p.ty)) || is_ext_t(tt, &f.ret)
}

/// L-LG11: an entry result with an owned String in the Some / Ok slot leaves through the out pointer as a tagged
/// descriptor; the value is the C size in bytes (tag words, the R-6p-13 String descriptor, the i64 error word).
pub(crate) fn host_string_sum(tt: &TypeTable, t: &str) -> Option<usize> {
    // R-6f-23 (GAPFIX-11): an `Option<Vec<T>>` result uses the same 32-byte tagged descriptor (tag word, descriptor)
    if t == "option<string>" || host_opt_vec_ret(t) || option_record_vec_element(t).is_some() { return Some(32); }
    if !t.starts_with("result<") { return None; }
    match (g_arg(t), sum_error_word(tt, g_error(t))) {
        ("string", Some(_)) => Some(40),
        // GAPFIX-30 (LMAPPLAN181-G1): `Result<Vec<R|E>, F>` (GAPFIX-29 inline owner layout) takes the same 40 bytes
        (v, Some(_)) if result_vec_ok_elem(tt, t).is_some() && v.starts_with("vec<") => Some(40),
        ("option<string>", Some(ErrWord::I64)) => Some(48),
        _ => None,
    }
}

/// GAPFIX-14c D: how the error of a tagged String result fills its i64 error word.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ErrWord {
    I64,
    /// a unit struct: the word is 0
    Unit,
    /// a fieldless enum: the word is the variant index in declaration order
    Tag,
}

/// GAPFIX-14c D (LMAPQS-G4, LMAPUL-G1): the error type of a 40-byte `Result<String, E>` entry result is i64, a unit
/// struct or a fieldless enum; anything else (payload enums, records with fields) has no error word.
pub(crate) fn sum_error_word(tt: &TypeTable, e: &str) -> Option<ErrWord> {
    if e == "i64" { return Some(ErrWord::I64); }
    match tt.decl(e)? {
        // a generic instance (G3 name) is refused like a generic enum, so `--emit ll` (after specialization) and
        // `--emit obj` (before) agree
        TypeDecl::Struct(s) if s.fields.is_empty() && s.tparams.is_empty() && s.host.is_none()
            && !e.starts_with(G3_TYPE_PREFIX) => Some(ErrWord::Unit),
        TypeDecl::Enum(en) if !en.borrowing && en.tparams.is_empty() && !e.starts_with(G3_TYPE_PREFIX)
            && en.variants.iter().all(|v| v.fields.is_empty()) => Some(ErrWord::Tag),
        _ => None,
    }
}

/// GAPFIX-30: the element key of a `Result<Vec<T>, F>` entry result whose Ok vector is a native element-record or
/// value-enum vector and whose error has an error word (`sum_error_word`).
pub(crate) fn result_vec_ok_elem<'a>(tt: &TypeTable, t: &'a str) -> Option<&'a str> {
    if !t.starts_with("result<") { return None; }
    let v = g_arg(t);
    (host_vec_enum(tt, v).is_some() || host_vec_struct(tt, v).is_some()).then_some(())?;
    sum_error_word(tt, g_error(t))?;
    native_vec_elem(v)
}

/// The checker validates the nominal element against the R-6p-21 record table.
pub(crate) fn option_record_vec_element(t: &str) -> Option<&str> {
    let elem = t.strip_prefix("option<vec<")?.strip_suffix(">>")?;
    (!elem.contains('<') && crate::emit_common::is_user_key(elem)).then_some(elem)
}

/// R-6f-23 (GAPFIX-11): an `Option<Vec<T>>` entry result, T = String, i64, bool or a wide integer (R-6p-23).
pub(crate) fn host_opt_vec_ret(t: &str) -> bool {
    host_option_payload(t).is_some_and(|v| t != "option" && (v == "vec<string>" || crate::gtype::key_is_scalar_vec(v)))
}

/// L-LG11: the result is `Result<Option<String>, i64>` (the Some flag word sits before the descriptor).
pub(crate) fn host_string_sum_nested(t: &str) -> bool {
    t.starts_with("result<") && g_error(t) == "i64" && g_arg(t) == "option<string>"
}

/// L-LG13: a read or `take` Vec<String> entry parameter crosses as an R-6p-13 descriptor of String descriptors. The
/// wrapper checks each descriptor and its UTF-8, not cross-argument overlap, so no argument may write memory another
/// one can see. Classic form: a `take` one is the only Vec<String> parameter and every other parameter is a plain
/// bool / integer; a read one (LG-LLVM-4) sits next to read parameters only. GAPFIX-1b relaxes both (take next to read
/// arrays or other takes, read next to `inout` arrays); `host_vec_string_c` tells the classic form from the relaxed
/// one, and a relaxed signature gets no raw C entry because that entry cannot check overlap of string buffers.
pub(crate) fn lg13_param(f: &Function, p: &Param) -> bool {
    p.ty == "vec<string>" && p.mode_pos.is_none() && f.params.iter().all(|o| o.name == p.name
        || o.mode_pos.is_none() && (o.ty == "bool" || crate::intwidth::of(&o.ty).is_some_and(|w| !w.is_char()))
        // LGC2-P1: a taken vector may sit next to read parameters and other taken Vec<String> (a move ends every
        // borrow of it, and two owned values are distinct); a read one (LMAPHM-G1) next to `inout` arrays too.
        || o.mode_pos.is_none() && !o.take || o.take && o.ty == "vec<string>" && o.mode_pos.is_none() && p.take
        || !p.take && o.mode_pos.is_some() && is_array_name(&o.ty))
}

/// LG-13 is a signature ABI. A read and a take may qualify differently in isolation.
pub(crate) fn host_vec_string(f: &Function, p: &Param) -> bool {
    lg13_param(f, p) && f.params.iter().filter(|o| o.ty == "vec<string>" && o.name != p.name)
        .all(|o| lg13_param(f, o))
}

/// Use native String descriptors only where the existing LG-13 ABI has no parameter form.
pub(crate) fn mixed_vec_string(tt: &TypeTable, f: &Function, p: &Param) -> bool {
    p.ty == "vec<string>" && p.mode_pos.is_none() && !host_vec_string(f, p)
        && f.params.iter().any(|other| host_descriptor(tt, &other.ty)
            || host_record_param(tt, other).is_some() || host_state(tt, other).is_some()
            || other.take && other.ty == "array_u8")
}

/// GAPFIX-1b: the pre-LGC2-P1 rule. The raw `pruv_abi_<f>` C symbol has no cross-argument check of string element
/// buffers, so it exists only for signatures that pass this rule (a `take` vector as the sole Vec<String> beside plain
/// bool / integer parameters; a read one beside read parameters only). `host_vec_string` is wider and needs the
/// `__typed` entry, whose only caller is the safe Rust binding (a tagged-pair result comes back through its
/// `ptr %out`, LG4b).
pub(crate) fn host_vec_string_c(f: &Function, p: &Param) -> bool {
    p.ty == "vec<string>" && p.mode_pos.is_none() && f.params.iter().all(|o| o.name == p.name
        || o.mode_pos.is_none() && (o.ty == "bool" || crate::intwidth::of(&o.ty).is_some_and(|w| !w.is_char()))
        || !p.take && o.mode_pos.is_none() && !o.take)
}

/// GAPFIX-1b: a Vec<String> parameter accepted only by the relaxed rule, so the entry has no raw C symbol.
pub(crate) fn vec_string_typed_only(f: &Function) -> bool {
    f.params.iter().any(|p| host_vec_string(f, p) && !host_vec_string_c(f, p)) || opt_string_typed_only(f)
        // LG7-7 (R-6f-12a): a `Vec<Vec<T>>` result has no C ABI (no C free walks three levels); only the Rust binding
        || host_nested_vec_ret(f).is_some()
        // LG7-8 (R-6f-12b): a nested parameter's row views come from the Rust binding only
        || f.params.iter().any(|p| host_nested_param(f, p))
        // LG7-9 (R-6g-14a): a growable inout buffer is for the Rust binding only
        || f.params.iter().any(host_inout_buffer)
}

/// LG7-9 (R-6g-14a): an `inout String` or `inout Vec<i64>` entry parameter. The `__typed` entry takes a pointer to the host's
/// `{ptr, len, cap}` slot and hands it to the body as the body's own inout slot.
pub(crate) fn host_inout_buffer(p: &Param) -> bool {
    p.mode_pos.is_some() && matches!(p.ty.as_str(), "string" | "vec<i64>")
}

/// LG-27 (LLVM half): a bare `Vec<String>` entry result leaves through the out pointer as an R-6p-13 descriptor of
/// String descriptors (outer layout 24 / 8, each element a { ptr, len, cap } byte buffer); the host adopts both levels.
/// LG7-7 (R-6f-12a): a bare `Vec<Vec<T>>` result leaves the same way (each outer slot a row's { ptr, len, cap }).
pub(crate) fn host_vec_string_ret(f: &Function) -> bool {
    f.ret == "vec<string>" || host_nested_vec_ret(f).is_some()
}

/// LG7-7 (R-6f-12a): the row element key (`i64` / `bool` / `string`) of a bare `Vec<Vec<T>>` entry result.
pub(crate) fn host_nested_vec_ret(f: &Function) -> Option<&str> {
    f.ret.strip_prefix("vec<vec<")?.strip_suffix(">>").filter(|e| matches!(*e, "i64" | "bool" | "string"))
}

/// LG7-8 (R-6f-12b): the row element key (`i64` / `bool` / `string`) of a bare read `Vec<Vec<T>>` entry parameter
/// (not `take`, `inout` or by reference).
pub(crate) fn host_nested_vec_param(p: &Param) -> Option<&str> {
    if p.take || p.mode_pos.is_some() || p.by_ref { return None; }
    p.ty.strip_prefix("vec<vec<")?.strip_suffix(">>").filter(|e| matches!(*e, "i64" | "bool" | "string"))
}

/// LG7-8 (R-6f-12b): the LLVM form of a read `Vec<Vec<T>>` entry parameter: an outer descriptor `{data,len,len}` of
/// row headers `{ptr,len,len}` that the Rust binding builds per call over the host's rows (a `String` row's slots are
/// the host Strings read from 8 bytes in, as LMAPAU-P1). Beside read parameters only (the binding's borrow of the rows
/// then cannot overlap any memory the entry writes); other signatures stay `codegen/unsupported_type`.
pub(crate) fn host_nested_param(f: &Function, p: &Param) -> bool {
    host_nested_vec_param(p).is_some() && f.params.iter().all(|o| o.mode_pos.is_none() && !o.take)
}

/// LG7-8 (R-6f-12b): the row locals through which the body of entry `f` reads the `String` cells of its read
/// `Vec<Vec<String>>` parameter `q`, when that is the only way it reads them: every contract mentions `q` only as
/// `len(q)`, and the body only as `len(q)`, `len(vec_get(q, i))` or the value of an immutable
/// `let r: ref Vec<String> = vec_get(q, i);` whose name is bound once and mentioned only as `len(r)` or a str
/// `vec_get(r, j)` (loop invariants and asserts included). Then each such cell read checks its 2^40 bound (the
/// LG-LLVM-9 / PERFRM4-E1 read check) and the entry checks only the outer and row lengths; `None` (any other
/// mention, such as passing `q` or a row on, also in ghost code or lemma calls erased after verification) keeps the
/// check of every String at entry. A program that never reads a
/// cell (`len` only, also `len(r)` of a row local) returns an empty list; only row locals with a cell read are listed.
pub(crate) fn nested_cell_reads(f: &Function, q: &str) -> Option<Vec<String>> {
    use crate::foreign_shim::{walk_expr, walk_stmts, Node};
    // proof code that `check::opaque_inline` erased read `q` some other way (elem_touch::mark_proof_reads)
    if f.params.iter().any(|p| p.name == q && p.proof_read) { return None; }
    let var = |e: &Expr, n: &str| matches!(e, Expr::Var(v) if v.name == n);
    let row_of_q = |e: &Expr| matches!(e, Expr::Call(c) if c.name == "vec_get" && c.args.len() == 2 && var(&c.args[0], q));
    let (mut total, mut ok, mut bad) = (0usize, 0usize, false);
    let mut rows: Vec<String> = Vec::new();
    let mut binds: HashMap<String, usize> = HashMap::new();
    let mut visit_q = |n: Node<'_>, contract: bool| match n {
        Node::Let(l) => {
            *binds.entry(l.name.clone()).or_default() += 1;
            if l.name == q { bad = true; }
            if !contract && row_of_q(&l.value) {
                if l.mutable || l.ghost { bad = true; } else { ok += 1; rows.push(l.name.clone()); }
            }
        }
        Node::Expr(Expr::Var(v)) if v.name == q => total += 1,
        Node::Expr(Expr::Move(v)) if v.name == q => bad = true,
        Node::Expr(Expr::Call(c)) if c.name == "len" && c.args.len() == 1 && (var(&c.args[0], q) || !contract && row_of_q(&c.args[0])) => ok += 1,
        _ => {}
    };
    for e in f.requires.iter().chain(f.ensures.iter()) {
        walk_expr(e, &mut |n| visit_q(n, true));
    }
    walk_stmts(&f.body, &mut |n| visit_q(n, false));
    if bad || ok != total || rows.iter().any(|r| binds.get(r) != Some(&1) || r == q) { return None; }
    let mut read = Vec::new();
    for r in &rows {
        let (mut total, mut ok, mut cells, mut bad) = (0usize, 0usize, 0usize, false);
        let mentions = |e: &Expr| { let mut m = false; walk_expr(e, &mut |n| if matches!(n, Node::Expr(Expr::Var(v)) if v.name == *r) { m = true; }); m };
        let mut visit = |n: Node<'_>| match n {
            // a ghost let is erased after verification, and its cell read with it (no read check would remain)
            Node::Let(l) if l.ghost && mentions(&l.value) => bad = true,
            Node::Expr(Expr::Var(v)) if v.name == *r => total += 1,
            Node::Expr(Expr::Move(v)) if v.name == *r => bad = true,
            Node::Expr(Expr::Call(c)) if c.args.len() == 1 && c.name == "len" && var(&c.args[0], r) => ok += 1,
            Node::Expr(Expr::Call(c)) if c.args.len() == 2 && c.name == "vec_get" && var(&c.args[0], r) && c.ty.as_deref() == Some("str") => {
                ok += 1;
                cells += 1;
            }
            _ => {}
        };
        for e in f.requires.iter().chain(f.ensures.iter()) {
            walk_expr(e, &mut visit);
        }
        walk_stmts(&f.body, &mut visit);
        if bad || ok != total { return None; }
        if cells > 0 { read.push(r.clone()); }
    }
    Some(read)
}

/// L-LG10: a read `Option<[u16]>` entry parameter (present flag + pointer + length), next to plain bool/int params only.
pub(crate) fn host_opt_u16(f: &Function, p: &Param) -> bool {
    p.ty == "option<array_u16>" && !p.take && p.mode_pos.is_none() && f.params.iter().all(|o| o.name == p.name
        || o.mode_pos.is_none() && (o.ty == "bool" || crate::intwidth::of(&o.ty).is_some_and(|w| !w.is_char())))
}

/// LGOPTSTR-L1: a read `Option<String>` entry parameter (R-6f-15) crosses as (present flag, ptr, len), the bytes of
/// the host's `Option<&str>` view; it may sit next to any parameters that are all read (no `inout`, no `take`), as a
/// read Vec<String> does (L-LG13), since reads of shared bytes cannot change one another. GAPFIX-12 item 1
/// (LMAPPLAN102-G1): `take` neighbours are allowed too, but then the entry is typed-only (`opt_string_typed_only`):
/// safe Rust cannot pass a view into a buffer it also moves, a raw C caller could.
pub(crate) fn host_opt_string(f: &Function, p: &Param) -> bool {
    (p.ty == "option<string>" || crate::borrowed::is_option_str_view(&p.ty)) && !p.take && p.mode_pos.is_none() && f.params.iter().all(|o| o.mode_pos.is_none())
}

/// A borrowed vector option has a presence word and a pointer to its view descriptor.
pub(crate) fn host_opt_vec_param(p: &Param) -> bool {
    !p.take && p.mode_pos.is_none() && host_opt_vec_ret(&p.ty)
}

/// GAPFIX-12 item 1: a read `Option<String>` next to a `take` parameter has no raw C symbol.
pub(crate) fn opt_string_typed_only(f: &Function) -> bool {
    f.params.iter().any(|p| host_opt_string(f, p)) && f.params.iter().any(|o| o.take)
        || f.params.iter().any(host_opt_vec_param) && f.params.iter().any(|p| p.take || p.mode_pos.is_some())
}

/// LG-MAP-L3 (LG16-L2): a read `HashMap<String, V>` entry parameter (V = i64 / bool / String) crosses as an R-6p-13
/// descriptor of entry views (key ptr, key len, value word(s)) over the host map's own bytes; the entry builds a
/// borrowed native table (keys and String values point into the host map, cap 0) and frees only its table after
/// the call. Like a read Vec<String> (LG-LLVM-4) it may sit next to read parameters only. Returns the value kind.
pub(crate) fn host_map_params(f: &Function) -> impl Fn(&Param) -> Option<&'static str> {
    let read_only = f.params.iter().all(|p| p.mode_pos.is_none() && !p.take);
    move |p| if read_only {
        match p.ty.as_str() {
            "hashmap<string,i64>" => Some("i64"),
            "hashmap<string,bool>" => Some("bool"),
            "hashmap<string,string>" => Some("string"),
            _ => None,
        }
    } else {
        None
    }
}

fn has_host_map_param(f: &Function) -> bool {
    let kind = host_map_params(f);
    f.params.iter().any(|p| kind(p).is_some())
}

/// LG-MAP-L3 (LG16-L2): a `HashMap<String, V>` entry result (V = i64 / bool / String) leaves through the out pointer as
/// an R-6p-13 descriptor of packed entries ([key ptr, len, cap, value] or [key ptr, len, cap, value ptr, len, cap]); the
/// keys and String values move to the host, which adopts them and frees the entry buffer. Returns the value kind.
pub(crate) fn host_map_ret(f: &Function) -> Option<&'static str> {
    let g = crate::gtype::GType::from_key(&f.ret);
    if g.name != "hashmap" || g.args.len() != 2 || g.args[0].to_key() != "string" {
        return None;
    }
    match g.args[1].to_key().as_str() { "i64" => Some("i64"), "bool" => Some("bool"), "string" => Some("string"), _ => None }
}

fn plain_vector_element(s: &StructDecl) -> bool {
    s.host.is_none() && s.fields.iter().all(|f| flat_record_field(&f.ty) && !matches!(f.ty.as_str(), "string" | "array_u8"))
}

/// A native vector whose elements also have the public Rust record layout.
pub(crate) fn host_plain_record_vector<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a StructDecl> {
    host_vec_struct(tt, ty).filter(|s| plain_vector_element(s))
}

pub(crate) fn sealed_record<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a StructDecl> {
    match tt.decl(ty) {
        Some(TypeDecl::Struct(s)) if s.sealed => Some(s),
        _ => None,
    }
}

pub(crate) fn sealed_signature(f: &Function, tt: &TypeTable) -> bool {
    let result = f.ret.strip_prefix("option<").and_then(|s| s.strip_suffix('>')).unwrap_or(&f.ret);
    sealed_record(tt, result).is_some() || f.params.iter().any(|p| sealed_record(tt, &p.ty).is_some())
}

/// The native success storage is followed by the declaration-order enum tag.
pub(crate) fn enum_error_record<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a StructDecl> {
    if !ty.starts_with("result<") || sum_error_word(tt, g_error(ty)) != Some(ErrWord::Tag) {
        return None;
    }
    // Buffer-only records were already eligible for word serialization. Only a
    // collection field makes this a previously unsupported result shape.
    host_record_any(tt, g_arg(ty)).filter(|r| !r.sealed && host_owned_result_record(tt, &r.name)
        && r.fields.iter().any(|f| contains_collection(&f.ty)))
}

pub(crate) fn host_owned_result_record(tt: &TypeTable, ty: &str) -> bool {
    if ty.starts_with("result<") && g_error(ty) != "i64" { return enum_error_record(tt, ty).is_some(); }
    let ty = if is_gopt(ty) && (ty.starts_with("option<") || g_error(ty) == "i64") { g_arg(ty) } else { ty };
    let Some(TypeDecl::Struct(s)) = tt.decl(ty) else { return false };
    if s.sealed { return true; }
    let owned = |t: &str| matches!(t, "array_u8" | "string" | "option<string>" | "vec<i64>" | "vec<bool>" | "vec<string>")
        || host_plain_record_vector(tt, t).is_some();
    // GAPFIX-17 (GAPFIX16-S5): an `Option<R>` field whose record owns storage (`sw: Option<Sw { text: Option<String> }>`)
    // also makes the record owning, as it does beside an `Option<String>` field
    // (GAPFIX-17 audit: only a flat payload record, whose fields the word bindings rebuild one by one)
    let flat = |t: &str| !is_collection(t) && tt.decl(t).is_none() && host_option_payload(t).is_none_or(|p| tt.decl(p).is_none());
    let owning_option = |t: &str| host_option_payload(t).and_then(|r| host_record_any(tt, r))
        .is_some_and(|r| r.fields.iter().any(|f| owned(&f.ty)) && r.fields.iter().all(|f| owned(&f.ty) || flat(&f.ty)));
    !crate::gtype::is_tuple_name(ty) && s.tparams.is_empty()
        && s.fields.iter().any(|f| owned(&f.ty) || owning_option(&f.ty))
        && s.fields.iter().all(|f| !f.borrowed && (owned(&f.ty) || !is_ext_t(tt, &f.ty)
            && !is_collection(&f.ty) && !is_array_name(&f.ty) && f.ty != "str"))
}

pub fn host_unsupported_ext(f: &Function, tt: &TypeTable) -> bool {
    let map_kind = host_map_params(f);
    (is_ext_t(tt, &f.ret) && f.ret != "result<vec<i64>>" && host_record_result(tt, &f.ret).is_none() && !host_owned_result_record(tt, &f.ret) && !host_descriptor(tt, &f.ret) && !host_vec_string_ret(f) && host_enum(tt, &f.ret).is_none() && host_tuple(tt, &f.ret).is_none() && host_string_sum(tt, &f.ret).is_none()) || f.params.iter().any(|p|
        (p.mode_pos.is_some() && host_record(tt, &p.ty).is_some() && host_state(tt, p).is_none()) ||
        is_ext_t(tt, &p.ty) && sealed_record(tt, &p.ty).is_none() && !host_descriptor(tt, &p.ty) && host_state(tt, p).is_none() && host_record_param(tt, p).is_none() && host_enum(tt, &p.ty).is_none() && host_tuple(tt, &p.ty).is_none() && !host_vec_string(f, p) && !mixed_vec_string(tt, f, p) && !host_opt_u16(f, p) && !host_opt_string(f, p) && !host_opt_vec_param(p) && map_kind(p).is_none() && !host_nested_param(f, p)
            && !(p.mode_pos.is_none() && !p.take && owning_record_option(tt, &p.ty)))
}

/// internal LLVM result type: an extended (G9) aggregate result goes through explicit output storage
pub fn ir_ret(tt: &TypeTable, f: &Function) -> String {
    if is_ext_t(tt, &f.ret) || fixed_key(&f.ret).is_some() {
        "void".to_string()
    } else if view_ret(f) {
        VIEW.to_string()
    } else {
        lty(&f.ret)
    }
}

/// G9: some struct field / enum payload has the internal type `name` (array_u8, array_bool, str)
pub fn type_has_field(prog: &Program, name: &str) -> bool {
    prog.types.iter().any(|d| d.all_fields().iter().any(|f| f.ty == name))
}

fn t_decl<'t>(tt: &'t TypeTable, ty: &str) -> R<&'t TypeDecl> {
    tt.decl(ty).ok_or_else(|| format!("'{}'", ty))
}

fn t_fields<'t>(tt: &'t TypeTable, ty: &str, variant: Option<&str>) -> R<&'t [FieldDecl]> {
    tt.fields(ty, variant).ok_or_else(|| format!("'{}'", variant.unwrap_or(ty)))
}

fn t_field_index(tt: &TypeTable, ty: &str, name: &str, variant: Option<&str>) -> R<usize> {
    tt.field_index(ty, name, variant).ok_or_else(|| format!("'{}' is not in list", name))
}

fn t_variant_index(tt: &TypeTable, ty: &str, variant: &str) -> R<usize> {
    tt.variant_index(ty, variant).ok_or_else(|| format!("'{}' is not in list", variant))
}

/// Storage index of the i-th field of `variant` in a flattened code or contract enum.
fn flattened_payload_index(tt: &TypeTable, ty: &str, variant: &str, i: usize) -> R<usize> {
    // The variant -> base offset map is computed once per (type table, type) and memoized: rescanning the variants on
    // every call made helper generation quadratic in the number of variants. The cache lives in `words_memo` (the
    // type table's existing per-type memo) under keys that cannot collide with a type key (they start with NUL).
    let key = |v: &str| format!("\u{0}payload\u{0}{}\u{0}{}", ty, v);
    if let Some(&b) = tt.words_memo.borrow().get(&key(variant)) {
        return Ok(b + i);
    }
    if let TypeDecl::Enum(e) = t_decl(tt, ty)? {
        let mut memo = tt.words_memo.borrow_mut();
        let mut base = 1usize;
        let mut found: Option<usize> = None;
        for v in &e.variants {
            memo.insert(key(&v.name), base);
            if v.name == variant && found.is_none() {
                found = Some(base);
            }
            base += v.fields.len();
        }
        if let Some(b) = found {
            return Ok(b + i);
        }
    } else {
        return Err("'StructDecl' object has no attribute 'variants'".to_string());
    }
    Err(format!("'{}'", variant))
}

fn variant_type(tt: &TypeTable, ty: &str, variant: Option<&str>, c: bool) -> String {
    if let Some(v) = variant.filter(|_| !c && tt.union_words.contains_key(ty)) {
        return format!("%pruv_v_{}__{}", ty, v);
    }
    st(ty, c)
}

fn field_index(tt: &TypeTable, ty: &str, variant: Option<&str>, i: usize, c: bool) -> R<usize> {
    match variant {
        None => Ok(i),
        Some(_) if !c && tt.union_words.contains_key(ty) => Ok(1 + i),
        Some(v) => flattened_payload_index(tt, ty, v, i),
    }
}

/// W(T): number of i64 words in the external (pruv_abi_*) form.  Memoized per type table (a nested generic value
/// would otherwise recompute every subtree: quadratic).
pub fn words(tt: &TypeTable, ty: &str) -> R<usize> {
    if tuple_descriptor(tt, ty) || matches!(ty, "vec<string>" | "array_bool") { return Ok(3); }
    if crate::intwidth::is_narrow(ty) {
        return Ok(1);
    }
    if let Some(&n) = tt.words_memo.borrow().get(ty) {
        return Ok(n);
    }
    let r = if is_gopt(ty) {
        // G3: 1 + W(X) (+ W(E) for Result)
        let x = words(tt, g_arg(ty))?;
        1 + x + if ty.starts_with("result<") { words(tt, g_error(ty))? } else { 0 }
    } else {
        match ty {
            "i64" | "bool" | "f64" => 1,
            // LB8 R-6g7-1: the Ok payload of Result<(), E> has no words
            "unit" => 0,
            "option" | "result" => 2,
            _ => match t_decl(tt, ty)? {
                TypeDecl::Struct(s) => {
                    let mut sum = 0usize;
                    for f in &s.fields {
                        sum += words(tt, &f.ty)?;
                    }
                    sum.max(1)
                }
                TypeDecl::Enum(e) => {
                    let mut sum = 1usize;
                    for v in &e.variants {
                        for f in &v.fields {
                            sum += words(tt, &f.ty)?;
                        }
                    }
                    sum
                }
            },
        }
    };
    tt.words_memo.borrow_mut().insert(ty.to_string(), r);
    Ok(r)
}

pub fn type_defs(tt: &TypeTable) -> String {
    let mut out: Vec<String> = Vec::new();
    for c in [false, true] {
        for d in tt.ordered() {
            if c && tt.g9_ext.contains(d.name()) {
                continue; // G9: an extended value has no i128 contract mirror
            }
            // a boxed (recursive SCC) field is an opaque ptr to an independently allocated node
            let fs_of = |fields: &[FieldDecl], vname: Option<&str>| -> Vec<String> {
                fields
                    .iter()
                    .map(|f| {
                        if !tt.g9_boxed.is_empty() && tt.g9_boxed.contains(&fld_label(d.name(), vname, &f.name)) {
                            "ptr".to_string()
                        } else {
                            fst(f, c)
                        }
                    })
                    .collect()
            };
            let fs: Vec<String> = match d {
                TypeDecl::Struct(s) => fs_of(&s.fields, None),
                TypeDecl::Enum(e) => {
                    let mut v = vec![enum_tag_type(tt, d.name(), c).to_string()];
                    if let Some(w) = tt.union_words.get(d.name()).filter(|_| !c) {
                        v.push(format!("[{} x i64]", w));
                        for var in e.variants.iter().filter(|var| !var.fields.is_empty()) {
                            let variant = Some(var.name.as_str());
                            let vt = variant_type(tt, d.name(), variant, c);
                            let fields = fs_of(&var.fields, variant);
                            out.push(format!("{} = type {{ i64, {} }}", vt, fields.join(", ")));
                        }
                    } else {
                        for var in &e.variants {
                            v.extend(fs_of(&var.fields, Some(var.name.as_str())));
                        }
                    }
                    v
                }
            };
            let body = if fs.is_empty() { "{}".to_string() } else { format!("{{ {} }}", fs.join(", ")) };
            out.push(format!("%pruv_{}_{} = type {}", if c { "c" } else { "t" }, d.name(), body));
        }
    }
    let mut s = out.join("\n");
    if !out.is_empty() {
        s.push('\n');
    }
    s
}

// ---------- values and slots ----------

/// SSA value. Meaning by k: i64|i1|i128, arr(a=ptr,b=len), opt(a=tag,b=payload), unit, agg(a=aggregate SSA, ty=type).
/// A Slot has the same shape (arr: a=ptr slot, b=len slot).
#[derive(Clone, Debug)]
pub struct V {
    pub layout: &'static str,
    /// P3 batch 2: declared value range of the array elements (None = unknown)
    pub rng: Option<(i128, i128)>,
    pub k: Kind,
    pub a: String,
    pub b: String,
    pub ty: Option<String>,
    /// G9 (agg only): address of storage that holds this value when known (a parameter, a local slot, a boxed node,
    /// a call-result slot); lets a read argument pass the pointer instead of spilling a copy.
    pub p: Option<String>,
    /// P3: (owner slot, variant, field index, owner dead) for a match payload binder
    pub mv: Option<Box<(Slot, String, usize, bool)>>,
    /// P3 (arr only): allocated element count (cap) SSA for a value, cap storage for a Slot; None means cap == len (b)
    pub c: Option<String>,
}

pub type Slot = V;

/// P3: the allocated element count of an owned array value (the size argument of every free)
pub fn capof(v: &V) -> String {
    v.c.clone().unwrap_or_else(|| v.b.clone())
}

impl V {
    pub fn new(k: Kind, a: impl Into<String>) -> V {
        V { layout: "i64", rng: None, k, a: a.into(), b: "None".to_string(), ty: None, p: None, mv: None, c: None }
    }
    pub fn with_b(k: Kind, a: impl Into<String>, b: impl Into<String>) -> V {
        V { layout: "i64", rng: None, k, a: a.into(), b: b.into(), ty: None, p: None, mv: None, c: None }
    }
    pub fn agg(a: impl Into<String>, ty: &str) -> V {
        V { layout: "i64", rng: None, k: Kind::Agg, a: a.into(), b: "None".to_string(), ty: Some(ty.to_string()), p: None, mv: None, c: None }
    }
    /// an aggregate value with a known storage address
    pub fn agg_p(a: impl Into<String>, ty: &str, p: impl Into<String>) -> V {
        V { layout: "i64", rng: None, k: Kind::Agg, a: a.into(), b: "None".to_string(), ty: Some(ty.to_string()), p: Some(p.into()), mv: None, c: None }
    }
    pub fn unit() -> V {
        V::new(Kind::Unit, "None")
    }
}

/// Name binding: ("ssa", V) or ("slot", Slot)
#[derive(Clone, Debug)]
pub enum Bind {
    Ssa(V),
    Slot(Slot),
}

impl Bind {
    fn val(&self) -> &V {
        match self {
            Bind::Ssa(v) | Bind::Slot(v) => v,
        }
    }
}

#[derive(Default)]
struct Scope {
    names: HashMap<String, Bind>,
    arrays: Vec<Slot>,
}

pub struct Mod {
    target: AbiTarget,
    owned_collection_fields: bool,
    pub(crate) vec_elems: BTreeSet<(String, bool)>,
    foreign_requires: bool,
    foreign_budget: Option<u64>,
    literal_tables: HashSet<String>,
    used_literal_tables: BTreeSet<String>,
    string_failure: bool,
    vec_get_checked: bool,
    proved_growth: bool,
    verified: bool,
    vec_get_used: bool,
    pub(crate) storage: StoragePlan, // pub(crate): abi.rs reads the return layout for the shrink size
    strs: HashMap<String, String>,
    order: Vec<String>,
    /// LG-LLVM-7: constant fixed-array literals (`[N x E] [..]` body -> global name), in first-use order
    const_arrays: Vec<(String, String)>,
    /// G3: a wrapper rejects an invalid enum ordinal through pruv_panic_repr
    pub uses_repr: bool,
    par_types: Vec<String>,
    par_trampolines: Vec<String>,
    /// P10H: `<pkg>__` (or "") in front of every program-specific global symbol (`sym_prefix`)
    pub sym_pre: String,
    /// G6 A3: shim symbol -> declare line (iterated sorted by symbol)
    pub g6_decls: BTreeMap<String, String>,
    /// G6 A3: string_to_str needs the v2 copy/free declarations
    pub g6_v2: bool,
    /// P3 M5: trusted String functions lowered through the unboxed adapter <f>__str (sorted by name)
    pub g6_unbox: BTreeSet<String>,
    /// G6 A3: some function references @pruv_g6_bridge_v1
    pub g6_bridge: bool,
    pub(crate) track_handoffs: bool,
    record_handoffs: BTreeSet<String>,
    enum_handoffs: bool,
    tuple_handoffs: bool,
    /// G9 A3: types whose runtime-contract size / equality helpers are needed
    pub need_size: BTreeSet<String>,
    pub need_eq: BTreeSet<String>,
    /// P2 batch 4: widths of the llvm.bswap declarations the byte-word accesses used
    pub bswap: BTreeSet<u32>,
    narrow_overflow_decls: BTreeSet<(&'static str, &'static str, &'static str)>,
    /// P3: some `print` of a u64/usize value calls @pruv_print_u64 (declared only then)
    print_u64: bool,
    /// SD-LANG-5 (R-6e-28b): some `str_parse_i64` calls @pruv_parse_i64 (DECLS_PARSE_I64, defined only then)
    parse_i64: bool,
    /// LG-25: some `string_push_int` / `_pad` calls @pruv_i64_text (DECLS_INT_TEXT, defined only then)
    int_text: bool,
    float_intrinsics: bool,
    float_minmax: bool,
    pow_used: bool,
    log_used: bool,
    unicode_ops: BTreeSet<String>,
    sqrt_used: bool,
    sat_casts: BTreeSet<(&'static str, &'static str)>,
    ceil_used: bool,
    floor_used: bool,
    round_used: bool,
    copysign_used: bool,
    f64_text: bool,
    pub uses_utf8_valid: bool,
    pub uses_utf8_panic: bool,
    /// P3: some external array-return wrapper normalizes cap to len with @pruv_shrink_v2
    pub shrink: bool,
    /// some host wrapper of an inout entry calls @pruv_overlap (module gets DECLS_OVERLAP)
    pub overlap: bool,
    pub record_checks: bool,
    /// A raw f64 entry checks individual bool bytes of flat records.
    pub bool_checks: bool,
    /// GAPFIX-3C: a tuple entry calls @pruv_nested_overlap_v1 (module declares it)
    pub nested_overlap: bool,
    /// GAPFIX-3C: a record entry calls @pruv_region_push_v1 / @pruv_region_check_v1
    pub region_check: bool,
    /// P3-S1: the stack plan (set by gen_llvm; empty = every array on the heap)
    pub stack: crate::emit_common::BufferStackPlan,
    /// P3-S1: some stack array calls @pruv_fill_v2
    pub fill: bool,
    alloc_narrow: bool,
    /// P3: tail-filled alloc helpers used (pruv_alloc_tail, pruv_alloc_tail_u8)
    pub tail_i64: bool,
    pub tail_u8: bool,
    /// P05G: resize helpers used (pruv_resize, pruv_resize_u8, pruv_resize_narrow)
    pub resize_i64: bool,
    pub resize_u8: bool,
    pub resize_narrow: bool,
    /// LG32 (G-DB52-4): in-place resize helpers used (pruv_regrow, pruv_regrow_u8)
    pub raw_regrow: bool,
    pub regrow_i64: bool,
    pub regrow_u8: bool,
    /// LG34 (G-LG32-3): the narrow-layout regrow helper (pruv_regrow_narrow)
    pub regrow_narrow: bool,
    /// P17a: some eq_range lowers to a memcmp call (declare i32 @memcmp)
    pub memcmp: bool,
    u16_map: bool,
    pub(crate) str_map: bool,
    /// LG-MAP-L3 (LG16-L1): String-keyed tables with owned text values (`strs`: String, `stro`: Option<String>)
    capacity_maps: BTreeSet<String>,
    record_maps: BTreeMap<String, String>,
    /// String-keyed tables with owned text values (strs: String, stro: Option<String>).
    pub(crate) text_maps: std::collections::BTreeSet<&'static str>,
    /// LB6 MC: some find_byte lowers to a memchr call (declare ptr @memchr)
    pub memchr: bool,
    /// R-6p-20b: llvm.cttz widths used by trailing_zeros, ascending
    pub cttz: BTreeSet<u32>,
    /// P3 batch 2: `!range` node bodies in first-use order (index = metadata number)
    pub range_nodes: Vec<String>,
    /// G4 A3: explicit visibility mode (Pruv calls use the Rust-backend routing)
    pub explicit: bool,
    /// G4 A3: function name (stem) -> source-qualified identity (Python `f.disp`), explicit mode only
    pub fn_disp: HashMap<String, String>,
    resize_params: HashSet<(String, usize)>,
    /// LG-LLVM-9: (function, parameter) pairs of read host Vec<String> parameters checked where read (lazy_elem_params)
    pub(crate) lazy_elems: HashSet<(String, String)>,
    /// R-6f-9a: lazy pairs whose equality-only reads need no length check.
    eq_elems: HashSet<(String, String)>,
    /// the host entry parameters among lazy_elems whose own walk succeeded: only their entry scan goes
    pub(crate) lazy_roots: HashSet<(String, String)>,
    /// GAPFIX-23 (design H): (entry, parameter) pairs of read host `Vec<record>` parameters passed as host views
    /// (host_view_params); only the `__hostview` clone of the entry body reads them through the binding's shim
    pub(crate) host_views: HashSet<(String, String)>,
    /// GAPFIX-31: the nested vectors of each host-view root that cross as host buffers (host_view_nested)
    pub(crate) host_nested: HashMap<(String, String), Vec<HvNested>>,
    /// GAPFIX-23: host-view clones called so far: clone symbol -> (function, parameter -> root)
    hv_clones: std::collections::BTreeMap<String, (String, HashMap<String, (String, String)>, HashMap<String, String>)>,
}

impl Mod {
    pub fn new() -> Mod {
        Mod {
            target: AbiTarget::SysV,
            owned_collection_fields: false,
            vec_elems: BTreeSet::new(),
            foreign_requires: false,
            foreign_budget: None,
            literal_tables: HashSet::new(),
            used_literal_tables: BTreeSet::new(),
            string_failure: false,
            vec_get_checked: false,
            proved_growth: false,
            verified: false,
            vec_get_used: false,
            storage: StoragePlan::default(),
            strs: HashMap::new(),
            order: Vec::new(),
            const_arrays: Vec::new(),
            uses_repr: false,
            par_types: Vec::new(),
            par_trampolines: Vec::new(),
            sym_pre: String::new(),
            g6_decls: BTreeMap::new(),
            g6_v2: false,
            g6_unbox: BTreeSet::new(),
            g6_bridge: false,
            track_handoffs: false,
            record_handoffs: BTreeSet::new(),
            enum_handoffs: false,
            tuple_handoffs: false,
            need_size: BTreeSet::new(),
            need_eq: BTreeSet::new(),
            bswap: BTreeSet::new(),
            narrow_overflow_decls: BTreeSet::new(),
            print_u64: false,
            parse_i64: false,
            int_text: false,
            float_intrinsics: false,
            float_minmax: false,
            pow_used: false,
            log_used: false,
            unicode_ops: BTreeSet::new(),
            sqrt_used: false,
            sat_casts: BTreeSet::new(),
            ceil_used: false,
            floor_used: false,
            round_used: false,
            copysign_used: false,
            f64_text: false,
            uses_utf8_valid: false,
            uses_utf8_panic: false,
            shrink: false,
            overlap: false,
            record_checks: false,
            bool_checks: false,
            nested_overlap: false,
            region_check: false,
            stack: crate::emit_common::BufferStackPlan::default(),
            fill: false,
            alloc_narrow: false,
            tail_i64: false,
            tail_u8: false,
            resize_i64: false,
            resize_u8: false,
            resize_narrow: false,
            raw_regrow: false,
            regrow_i64: false,
            regrow_u8: false,
            regrow_narrow: false,
            memcmp: false,
            u16_map: false,
            str_map: false,
            capacity_maps: Default::default(),
            record_maps: Default::default(),
            text_maps: Default::default(),
            memchr: false,
            cttz: BTreeSet::new(),
            range_nodes: Vec::new(),
            explicit: false,
            fn_disp: HashMap::new(),
            resize_params: HashSet::new(),
            lazy_elems: HashSet::new(),
            eq_elems: HashSet::new(),
            lazy_roots: HashSet::new(),
            host_views: HashSet::new(),
            host_nested: HashMap::new(),
            hv_clones: Default::default(),
        }
    }

    pub fn string(&mut self, text: &str) -> String {
        if let Some(n) = self.strs.get(text) {
            return n.clone();
        }
        let n = format!("@.str.{}", self.order.len());
        self.strs.insert(text.to_string(), n.clone());
        self.order.push(text.to_string());
        n
    }

    /// LG-LLVM-7: a private constant holding a fixed-array literal of constants (`body` is the full
    /// `[N x E] [E c0, ...]` initializer); equal bodies share one global.
    pub fn const_array(&mut self, body: String) -> String {
        if let Some((_, n)) = self.const_arrays.iter().find(|(b, _)| *b == body) {
            return n.clone();
        }
        let n = format!("@.arr.{}", self.const_arrays.len());
        self.const_arrays.push((body, n.clone()));
        n
    }

    pub fn render_strings(&self) -> String {
        let mut out: Vec<String> = Vec::new();
        for text in &self.order {
            let b = text.as_bytes();
            let mut body = String::new();
            for &c in b {
                if (32..127).contains(&c) && c != 34 && c != 92 {
                    body.push(c as char);
                } else {
                    body.push_str(&format!("\\{:02X}", c));
                }
            }
            out.push(format!("{} = private unnamed_addr constant [{} x i8] c\"{}\\00\"", self.strs[text], b.len() + 1, body));
        }
        for (body, n) in &self.const_arrays {
            out.push(format!("{n} = private unnamed_addr constant {body}"));
        }
        let mut s = out.join("\n");
        if !out.is_empty() {
            s.push('\n');
        }
        s
    }
}

impl Default for Mod {
    fn default() -> Self {
        Mod::new()
    }
}

/// These inout parameters borrow the mutable slot itself.
fn inout_slot_param(param: &Param, resize: bool) -> bool {
    param.mode_pos.is_some() && (crate::intwidth::of(&param.ty).is_some() || matches!(param.ty.as_str(), "bool" | "f64")
        || is_agg(&param.ty) || (is_array_name(&param.ty) && resize))
}

/// Internal parameter list [(type, name)]
/// G9: an extended result is the leading `ptr %out` (output storage); an extended parameter is `ptr %p.NAME` to valid
/// caller-owned storage (see sig_text for its attributes).
pub fn ir_params(f: &Function, tt: &TypeTable, resizes: &HashSet<(String, usize)>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if is_ext_t(tt, &f.ret) || fixed_key(&f.ret).is_some() {
        // P7-1: a fixed-array result is written into caller storage too
        out.push(("ptr".to_string(), "%out".to_string()));
    }
    for (i, p) in f.params.iter().enumerate() {
        // P7-1: a fixed-array parameter is a pointer to a copy (by value) or to the caller's array (inout)
        if is_ext_t(tt, &p.ty) || fixed_key(&p.ty).is_some() || inout_slot_param(p, resizes.contains(&(f.name.clone(), i))) {
            out.push(("ptr".to_string(), format!("%p.{}", mangle(&p.name))));
            continue;
        }
        let n = mangle(&p.name);
        if is_arr_name(&p.ty) {
            out.push(("ptr".to_string(), format!("%p.{}.a", n)));
            out.push(("i64".to_string(), format!("%p.{}.n", n)));
            if p.take && is_array_name(&p.ty) {
                out.push(("i64".to_string(), format!("%p.{}.c", n)));
            }
        } else if p.ty == "bool" {
            out.push(("i1".to_string(), format!("%p.{}", n)));
        } else if p.ty == "f64" {
            out.push(("double".into(), format!("%p.{n}")));
        } else if let Some(width) = crate::intwidth::of(&p.ty) {
            out.push((width.llvm().to_string(), format!("%p.{}", n)));
        } else if is_collection(&p.ty) {
            // G6 A3: plain opaque handle %p.NAME.h (no readonly/noalias attributes)
            out.push(("ptr".to_string(), format!("%p.{}.h", n)));
        } else if is_agg(&p.ty) {
            out.push((lty(&p.ty), format!("%p.{}", n)));
        } else {
            out.push((OPT.to_string(), format!("%p.{}", n)));
        }
    }
    out
}

/// Array and extended aggregate borrows are readonly unless marked inout.
/// Owned array pointers and collection handles can escape through the function result.
pub fn sig_text(params: &[(String, String)], f: Option<&Function>) -> String {
    sig_text_deref(params, f, &HashMap::new(), false)
}

/// sig_text plus GAPLLVM1-A1 `nonnull dereferenceable(n)` on the pointer parameters in `deref` (always-present
/// storage of a known size; see body_deref).
pub fn sig_text_deref(params: &[(String, String)], f: Option<&Function>, deref: &HashMap<String, u64>, bool_defined: bool) -> String {
    let mut_names: Vec<_> = f.into_iter().flat_map(|f| &f.params)
        .filter(|p| p.mode_pos.is_some())
        .flat_map(|p| {
            let base = format!("%p.{}", mangle(&p.name));
            [format!("{base}.a"), base]
        })
        .collect();
    let take_slots: Vec<_> = f.into_iter().flat_map(|f| &f.params)
        .filter(|p| p.take && is_agg(&p.ty))
        .map(|p| format!("%p.{}", mangle(&p.name)))
        .collect();
    let taken_buffers: Vec<_> = f.into_iter().flat_map(|f| &f.params)
        .filter(|p| p.take && is_array_name(&p.ty))
        .map(|p| format!("%p.{}.a", mangle(&p.name)))
        .collect();
    let read_vec_names: Vec<_> = f.into_iter().flat_map(|f| &f.params)
        .filter(|p| native_vec_elem(&p.ty).is_some())
        .map(|p| format!("%p.{}", mangle(&p.name)))
        .collect();
    // R-6g9-1/R-6g9-2: the data pointer of a read `from` source escapes through the borrowed result (a view, or a
    // borrowing struct's `ref` field written through %out), so it is not nocapture. A field path lends a data
    // pointer loaded from the struct, so the struct pointer itself stays nocapture.
    let escapes: Vec<_> = f.into_iter()
        .flat_map(|f| f.borrow_from.iter().flatten())
        .filter(|n| !n.contains('.'))
        .map(|n| format!("%p.{}.a", mangle(n)))
        .collect();
    // GAPLLVM1-A1: scalar and pointer parameters always carry a defined value (no caller passes undef / poison;
    // a null array pointer is a defined value), so they are `noundef`. Aggregates stay plain (inactive payloads).
    // GAPFIX-14c2 audit: i1 stays plain where a bool may come from an unchecked byte. GAPFIX-14c3: a verified body
    // (`bool_defined`) gets `i1 noundef`: every bool reaching it is a checked byte (raw C entries), a Rust bool
    // (typed twins) or a Pruv i1 (bool element places read the byte as i8, never as i1). No `zeroext`: Pruv call
    // sites do not carry it, and a parameter-only `zeroext` would let the callee assume an extension the caller skips.
    let scalar = |t: &str| t == "ptr" || t == "double" || (t.starts_with('i') && t != "i1" && t[1..].chars().all(|c| c.is_ascii_digit()));
    params
        .iter()
        .map(|(t, n)| {
            let attrs = if t == "ptr" && take_slots.contains(n) {
                    // Moves provide distinct storage; raw ABI wrappers copy each taken slot before calling.
                    "ptr noalias"
                } else if t == "ptr" && n != "%out" && !n.ends_with(".h") && !taken_buffers.contains(n) {
                    let esc = escapes.contains(n);
                    if mut_names.contains(n) {
                        if esc { "ptr noalias" } else { "ptr noalias nocapture" }
                    } else if read_vec_names.contains(n) {
                        "ptr nocapture readonly"
                    } else if esc {
                        "ptr noalias readonly"
                    } else {
                        "ptr noalias nocapture readonly"
                    }
                } else {
                    t.as_str()
                };
            let mut out = attrs.to_string();
            if scalar(t) {
                out.insert_str(t.len(), " noundef");
            } else if bool_defined && t == "i1" {
                out.insert_str(t.len(), " noundef");
            }
            if let Some(size) = deref.get(n) {
                out.push_str(&format!(" nonnull dereferenceable({size})"));
            }
            format!("{out} {n}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// A byte count that LLVM's default data layout and every target layout Pruv supports (64-bit pointers, target.rs)
/// give an object of this IR type at least (the sum of the scalar store sizes, no padding), so `dereferenceable(N)`
/// holds even when a `.ll` without `target datalayout` is read with the default layout (GAPFIX-14c2 audit: there
/// `i64` aligns to 4). Named types resolve through `defs`. None for any type
/// text it does not know (i128, packed or vector types) or a size past u64, so the caller adds no attribute.
fn ir_min_size(ty: &str, defs: &HashMap<String, String>, depth: usize) -> Option<u64> {
    let ty = ty.trim();
    if depth > 64 {
        return None;
    }
    match ty {
        "i1" | "i8" => return Some(1),
        "i16" => return Some(2),
        "i32" => return Some(4),
        "i64" | "double" | "ptr" => return Some(8),
        _ => {}
    }
    if let Some(name) = ty.strip_prefix('%') {
        return ir_min_size(defs.get(name)?, defs, depth + 1);
    }
    if let Some(inner) = ty.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
        let (n, e) = inner.split_once(" x ")?;
        return n.trim().parse::<u64>().ok()?.checked_mul(ir_min_size(e, defs, depth + 1)?);
    }
    let inner = ty.strip_prefix('{')?.strip_suffix('}')?.trim();
    if inner.is_empty() {
        return Some(0);
    }
    let mut level = 0i32;
    let mut start = 0usize;
    let mut parts: Vec<&str> = Vec::new();
    for (i, &c) in inner.as_bytes().iter().enumerate() {
        match c {
            b'{' | b'[' | b'<' => level += 1,
            b'}' | b']' | b'>' => level -= 1,
            b',' if level == 0 => {
                parts.push(&inner[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&inner[start..]);
    parts.iter().try_fold(0u64, |sum, part| sum.checked_add(ir_min_size(part, defs, depth + 1)?))
}

/// GAPFIX-14c3: whether a bool place is an array element (byte storage) on every branch: Some(true) for `a[i]`,
/// Some(false) for a variable / field path, None when `inout if` mixes the two.
/// GAPLLVM1-A1: the `__pruv_body` pointer parameters that always point to live storage of a known size: `%out` of a
/// record or fixed-array result, a by-pointer struct record, a fixed array, and an inout scalar or struct slot.
/// Option, enum, vector and string descriptors are left out (an `Option<Vec<T>>` None passes a null pointer).
fn body_deref(f: &Function, tt: &TypeTable, params: &[(String, String)], defs: &HashMap<String, String>) -> HashMap<String, u64> {
    let mut out = HashMap::new();
    let structural = |t: &str| -> bool {
        fixed_key(t).is_some()
            || matches!(tt.decl(t), Some(TypeDecl::Struct(_)))
    };
    let mut add = |name: String, t: &str| {
        if let Some(size) = ir_min_size(&lty(t), defs, 0).filter(|s| *s > 0) {
            if params.iter().any(|(pt, pn)| pt == "ptr" && *pn == name) {
                out.insert(name, size);
            }
        }
    };
    if structural(&f.ret) {
        add("%out".to_string(), &f.ret);
    }
    for p in &f.params {
        let slot_scalar = p.mode_pos.is_some()
            && (crate::intwidth::of(&p.ty).is_some() || matches!(p.ty.as_str(), "bool" | "f64"));
        if structural(&p.ty) || slot_scalar {
            add(format!("%p.{}", mangle(&p.name)), &p.ty);
        }
    }
    out
}

/// The named type bodies of `type_defs` (`pruv_t_X` -> `{ .. }`), for ir_min_size.
fn type_def_map(defs: &str) -> HashMap<String, String> {
    defs.lines()
        .filter_map(|l| l.strip_prefix('%')?.split_once(" = type "))
        .map(|(n, b)| (n.to_string(), b.to_string()))
        .collect()
}

/// SD-LANG-20 end audit: the register operands of a failure stop, with their LLVM types (stored at the site, loaded
/// in the stop after a shared cleanup pad).
fn fail_args(f: &Fail) -> Vec<(&'static str, String)> {
    match f {
        Fail::Oob(i, n) => vec![("i64", i.clone()), ("i64", n.clone())],
        Fail::Utf8(n) => vec![("i64", n.clone())],
        Fail::Slice(_, n, lo, hi) => vec![("i64", n.clone()), ("i64", lo.clone()), ("i64", hi.clone())],
        Fail::Requires(a, b) => vec![("ptr", a.clone()), ("ptr", b.clone())],
        Fail::Elem(v, _) | Fail::Repr(v, _) => vec![("i64", v.clone())],
        _ => vec![],
    }
}

fn fail_with(f: &Fail, a: &[String]) -> Fail {
    match f {
        Fail::Oob(..) => Fail::Oob(a[0].clone(), a[1].clone()),
        Fail::Utf8(_) => Fail::Utf8(a[0].clone()),
        Fail::Slice(r, ..) => Fail::Slice(r, a[0].clone(), a[1].clone(), a[2].clone()),
        Fail::Requires(..) => Fail::Requires(a[0].clone(), a[1].clone()),
        Fail::RequiresFreed(n, r) => Fail::RequiresFreed(n.clone(), r.clone()),
        Fail::Elem(_, r) => Fail::Elem(a[0].clone(), r),
        Fail::Repr(_, r) => Fail::Repr(a[0].clone(), r),
        Fail::Cost => Fail::Cost,
        Fail::Panic1(func, m) => Fail::Panic1(func, m.clone()),
        Fail::VecGet => Fail::VecGet,
        Fail::ForeignString(m) => Fail::ForeignString(m.clone()),
        Fail::VecPush { elem, deque, drop_element, panic } => {
            Fail::VecPush { elem: elem.clone(), deque: *deque, drop_element: *drop_element, panic }
        }
    }
}

/// The noreturn call made from a guard's failure block (counterpart of a Python lambda). String constants are registered at call time.
pub enum Fail {
    Cost,
    Panic1(&'static str, String),
    Oob(String, String),
    Utf8(String),
    Slice(&'static str, String, String, String),
    Requires(String, String),
    /// LG4-B2: like Requires, but frees live temps and scope owners first (as VecGet does). The native `Vec` ops
    /// (name, rule text); SD-LANG-35: the stop prints the Rust back end text `pruv: foreign requires violated: ..`
    RequiresFreed(String, String),
    /// u8 element range violation: (value SSA, range text). The string is registered when the fail block is emitted.
    Elem(String, &'static str),
    /// R-6p-8 representation stop `pruv: invalid representation` (value SSA, what) through pruv_panic_repr
    Repr(String, &'static str),
    VecGet,
    ForeignString(String),
    VecPush { elem: String, deque: bool, drop_element: bool, panic: &'static str },
}

pub(crate) fn expr_ty(e: &Expr) -> &Option<String> {
    match e {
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
        Expr::Move(x) => &x.ty,
        Expr::InoutArg(x) => &x.ty,
    }
}

fn arg(a: &[Expr], i: usize) -> R<&Expr> {
    a.get(i).ok_or_else(|| IDX_ERR.to_string())
}

fn need_ty(t: &Option<String>) -> R<&str> {
    t.as_deref().ok_or_else(|| NONE_ATTR.to_string())
}

/// P3: the cap storage of an array slot
fn need_c(c: &Option<String>) -> R<&str> {
    c.as_deref().ok_or_else(|| NONE_ATTR.to_string())
}

pub struct FnGen<'a> {
    m: &'a mut Mod,
    tt: &'a TypeTable,
    funcs: &'a HashMap<String, &'a Function>,
    f: &'a Function,
    verified: bool,
    /// GAPFIX-23: in a host-view clone (`<f>__hv..__pruv_body`), each host-view parameter -> its root entry parameter
    /// (whose binding shim its `vec_get` calls); empty in every other body
    hv: HashMap<String, (String, String)>,
    /// GAPFIX-26: the check mask each host-view `vec_get` site passes to its shim (hv_site_masks); a site not listed
    /// passes all ones (every viewed direct field checked)
    hv_mask: HashMap<*const Call, u64>,
    /// GAPFIX-31: in a host-view clone, the arm binders / element field reads that are nested host buffers -> the
    /// nested shim their `vec_get` calls (host_view_nested)
    hv_nested: HashMap<String, String>,
    hv_nested_f: HashMap<(String, String), String>,
    /// GAPFIX-14c3 audit: `!range` facts allowed (the build is verified). `entry_of` generates with `verified` true
    /// (its contract code reads the proof-free facts it checks itself) but its `!range` follows the build.
    facts: bool,
    /// LG35: the str_from_utf8 call whose bytes the enclosing `if` checked (codegen::utf8_checked)
    utf8_ok: usize,
    /// LG35: locals borrowed as the scrutinee of an enclosing match arm (codegen's pinned)
    pinned: HashSet<String>,
    /// LG7-3 (LMAPXI-G1 audit F1): payload slots of enclosing `Some(b)` binders that own their storage (the payload of
    /// an owned `Option<P>` local, a match temporary or an owned field path), so `match b.f` may move `b.f`'s payload
    payload_slots: HashSet<String>,
    /// R-6g9-3: the R-6g8-3 static text locals (codegen::static_str_locals): each binds the read-only global
    static_strs: HashSet<String>,
    literal_table_lets: HashSet<String>,
    cost: bool,
    cost_bound: String,
    lines: Vec<String>,
    allocas: Vec<String>,
    /// GAPFIX14C3-L1: (i1 temporary, byte slot) pairs of the user call being emitted, written back after the call
    byte_bool_out: Vec<(String, Slot)>,
    nt: usize,
    nl: usize,
    nslot: usize,
    /// R-6g9-1: a `ref` local exists, so no last-use copy or resize takes its source
    views: bool,
    nq: usize,
    cur: String,
    dead: bool,
    scopes: Vec<Scope>,
    /// P5: enclosing loops, innermost last: (label, continue block, exit block, scope depth outside the body).
    loops: Vec<(Option<String>, String, String, usize)>,
    /// P8b: the next `While` is a cost-mode `while let` whose iteration charge sits in arm 0
    let_tick: bool,
    // Bindings and cleanup lists clone slots; retain layout by unique slot address.
    resize_slots: HashSet<String>,
    slot_layouts: HashMap<String, &'static str>,
    slot_rngs: HashMap<String, Option<(i128, i128)>>,
    temps: Vec<Vec<V>>,
    cenv: HashMap<String, V>,
    budget: Option<String>,
    /// G6 A3: this function references @pruv_g6_bridge_v1
    bridge: bool,
    /// G9 A3: the parameter names of the function (Python `s.cparams`, set when the contract parameters are bound)
    cparams: HashSet<String>,
    /// G9: constructor temporaries (type, storage) of the contract expression being evaluated, per region
    cregions: Vec<Vec<(String, String)>>,
    /// P3: return-movable names (see ret_movable)
    ret_cand: HashSet<String>,
    /// P3: owner slot address -> None (whole value moved) or (variant, {indices of moved fields})
    ret_moved: HashMap<String, Option<(String, HashSet<usize>)>>,
    /// P3: enclosing blocks being lowered: (names declared so far, names named later, loop body)
    frames: Vec<(HashSet<String>, HashSet<String>, bool, bool)>,
    /// P3: names the copy of the let / assignment being lowered moves (move_src)
    moving: HashSet<String>,
    /// P9a-5: the result slots of the value `match`es being lowered, with the values their arms stored
    /// P9a-5: per open value `match`: its result slot, its arm values, and (LG7-4, R-6g9-24) whether the arms are views
    vmatch: Vec<(Slot, Vec<V>, bool)>,
    /// R-6g8-3 (LG7-12): the view `if` being lowered is a static text local's value, so a value `match` arm (as
    /// well as a literal or static text call) is a view of read-only globals too
    static_sel: bool,
    /// P3 M3: String locals whose string_to_str in the return result position takes the buffer (ret_takable)
    ret_take: HashSet<String>,
    /// P3 M3: the String local the let / assignment being lowered takes (take_src)
    take_let: HashSet<String>,
    /// P3 M5: the let being lowered binds an unboxed String local (unbox_let)
    unbox_next: bool,
    /// SD-LANG-17 confirm audit: the statement being lowered is `let x = name`, `x = name` or `return name`
    whole_var: Option<String>,
    // Exact bare payload reads that may take the slot on mutually exclusive paths.
    payload_moves: HashSet<*const Expr>,
    /// LG-MAP-L3: map_get calls on a text-value table lowered as a borrowed match scrutinee (owned_match)
    map_views: HashSet<*const Call>,
    /// P3: the let being lowered is a tail-filled alloc (tail_fill): the address of its alloc call and the bound k
    tail: Option<(usize, Expr)>,
    /// SD-LANG-20 end audit: shared failure pads (cleanup and stop), keyed by their canonical text
    fail_pads: HashMap<String, String>,
    fail_allocas: HashSet<String>,
}

impl<'a> FnGen<'a> {
    pub fn new(
        m: &'a mut Mod,
        tt: &'a TypeTable,
        funcs: &'a HashMap<String, &'a Function>,
        f: &'a Function,
        verified: bool,
    ) -> FnGen<'a> {
        let resize_slots = crate::check::resize_slot_names_mem(f, &m.resize_params, &|n| !funcs.contains_key(n));
        let empty = HashSet::new();
        let tables = if verified && f.cost.is_none() { &m.literal_tables } else { &empty };
        let (static_strs, literal_table_lets) = crate::codegen::static_str_locals_with(f, funcs, &empty, false, tables);
        FnGen {
            m,
            tt,
            funcs,
            f,
            verified,
            hv: HashMap::new(),
            hv_mask: HashMap::new(),
            hv_nested: HashMap::new(),
            hv_nested_f: HashMap::new(),
            facts: verified,
            utf8_ok: 0,
            pinned: HashSet::new(),
            payload_slots: HashSet::new(),
            static_strs,
            literal_table_lets,
            cost: !verified && f.cost.is_some(),
            cost_bound: String::new(),
            lines: Vec::new(),
            allocas: Vec::new(),
            byte_bool_out: Vec::new(),
            nt: 0,
            nl: 0,
            nslot: 0,
            views: crate::borrowed::uses_view_wrappers(f),
            nq: 0,
            cur: "None".to_string(),
            dead: false,
            scopes: Vec::new(),
            loops: Vec::new(),
            let_tick: false,
            resize_slots,
            slot_layouts: HashMap::new(),
            slot_rngs: HashMap::new(),
            temps: Vec::new(),
            cenv: HashMap::new(),
            budget: None,
            bridge: false,
            cparams: HashSet::new(),
            cregions: Vec::new(),
            ret_cand: HashSet::new(),
            ret_moved: HashMap::new(),
            frames: Vec::new(),
            moving: HashSet::new(),
            vmatch: Vec::new(),
            static_sel: false,
            ret_take: HashSet::new(),
            take_let: HashSet::new(),
            unbox_next: false,
            whole_var: None,
            payload_moves: HashSet::new(),
            map_views: HashSet::new(),
            tail: None,
            fail_pads: HashMap::new(),
            fail_allocas: HashSet::new(),
        }
    }

    // ---------- emission ----------
    pub fn ins(&mut self, text: String) -> R<()> {
        if self.dead {
            return Err(format!("llvmgen: internal error: instruction after terminator: {}", text));
        }
        self.lines.push(format!("  {}", text));
        Ok(())
    }

    pub fn term(&mut self, text: String) -> R<()> {
        self.ins(text)?;
        self.dead = true;
        Ok(())
    }

    fn cost_fail(&mut self) -> R<()> {
        self.ins("call void @pruv_panic_cost()".into())
    }

    fn cost_add(&mut self, units: &str) -> R<()> {
        let old = self.op("load i128, ptr %cost.spent".into())?;
        let pair = self.op(format!("call {{ i128, i1 }} @llvm.uadd.with.overflow.i128(i128 {}, i128 {})", old, units))?;
        let value = self.op(format!("extractvalue {{ i128, i1 }} {}, 0", pair))?;
        let overflow = self.op(format!("extractvalue {{ i128, i1 }} {}, 1", pair))?;
        self.guard(&overflow, Fail::Cost, true)?;
        self.ins(format!("store i128 {}, ptr %cost.spent", value))
    }

    fn cost_call(&mut self, name: &str, args: &[String]) -> R<()> {
        let bound = self.op(format!("call i128 @{}__pruv_cost({})", mangle(name), args.join(", ")))?;
        let negative = self.op(format!("icmp slt i128 {}, 0", bound))?;
        self.guard(&negative, Fail::Cost, true)?;
        // Nonnegative i128 bound plus one always fits u128.
        let units = self.op(format!("add i128 {}, 1", bound))?;
        self.cost_add(&units)
    }

    fn cost_check(&mut self, result: &V) -> R<()> {
        let negative = self.op(format!("icmp slt i128 {}, 0", self.cost_bound))?;
        let spent = self.op("load i128, ptr %cost.spent".into())?;
        let exceeded = self.op(format!("icmp ugt i128 {}, {}", spent, self.cost_bound))?;
        let bad = self.op(format!("or i1 {}, {}", negative, exceeded))?;
        // Check before releasing the scopes. The result is still ours on failure.
        self.begin_temps();
        if !view_ret(self.f) && self.owned_field(&self.f.ret) {
            self.temp_arr(V { p: None, ..result.clone() }, false)?;
        }
        self.guard(&bad, Fail::Cost, true)?;
        self.temps.pop();
        Ok(())
    }

    fn parallel(&mut self, st: &Par) -> R<()> {
        // Entry storage can be reused after the synchronous bridge joins.
        let jobs = self.tmp();
        let jt = format!("[{} x %pruv_g7_job]", st.calls.len());
        self.allocas.push(format!("{} = alloca {}", jobs, jt));
        for (i, call) in st.calls.iter().enumerate() {
            let Expr::Call(call) = call else { return Err("invalid par call".into()); };
            let f = self.funcs[&call.name];
            let mut fields = Vec::new();
            let mut cost_args = Vec::new();
            for (j, x) in call.args.iter().enumerate() {
                let x = if let Expr::InoutArg(x) = x {
                    if inout_slot_param(&f.params[j], self.m.resize_params.contains(&(f.name.clone(), j))) {
                        let ptr = self.inout_place_ptr(&x.expr)?;
                        if self.cost { cost_args.push(format!("ptr {ptr}")); }
                        fields.push(("ptr", ptr));
                        continue;
                    }
                    &*x.expr
                } else { x };
                let v = self.ev(x, false)?;
                if self.cost {
                    if v.k == Kind::Arr {
                        cost_args.extend([format!("ptr {}", v.a), format!("i64 {}", v.b)]);
                    } else {
                        cost_args.push(format!("{} {}", v.k.name(), v.a));
                    }
                }
                if v.k == Kind::Arr {
                    fields.push(("ptr", v.a));
                    fields.push(("i64", v.b));
                } else if v.k == Kind::I1 {
                    fields.push(("i8", self.op(format!("zext i1 {} to i8", v.a))?));
                } else {
                    fields.push((v.k.name(), v.a));
                }
            }
            if self.cost { self.cost_call(&call.name, &cost_args)?; }
            let n = self.m.par_types.len();
            let ct = format!("%pruv_g7_ctx_{}", n);
            let cb = format!("@pruv_g7_cb_{}", n);
            self.m.par_types.push(format!("{} = type {{ {} }}", ct, fields.iter().map(|(t, _)| *t).collect::<Vec<_>>().join(", ")));
            let ctx = self.tmp();
            self.allocas.push(format!("{} = alloca {}", ctx, ct));
            let mut tr = vec![format!("define private void {}(ptr %ctx) {{", cb), "entry:".into()];
            let mut args = Vec::new();
            for (j, (ty, value)) in fields.iter().enumerate() {
                let ptr = self.op(format!("getelementptr inbounds {}, ptr {}, i32 0, i32 {}", ct, ctx, j))?;
                self.ins(format!("store {} {}, ptr {}", ty, value, ptr))?;
                tr.push(format!("  %p{} = getelementptr inbounds {}, ptr %ctx, i32 0, i32 {}", j, ct, j));
                tr.push(format!("  %v{} = load {}, ptr %p{}", j, ty, j));
                if *ty == "i8" {
                    tr.push(format!("  %b{} = icmp ne i8 %v{}, 0", j, j));
                    args.push(format!("i1 %b{}", j));
                } else {
                    args.push(format!("{} %v{}", ty, j));
                }
            }
            let target = if !self.verified && !f.requires.is_empty() { "par_chk" } else { "body" };
            tr.push(format!("  call void @{}__pruv_{}({})", mangle(&f.name), target, args.join(", ")));
            tr.push("  ret void".into());
            tr.push("}".into());
            self.m.par_trampolines.push(tr.join("\n") + "\n");
            for (j, value) in [&cb, &ctx].iter().enumerate() {
                let ptr = self.op(format!("getelementptr inbounds {}, ptr {}, i32 0, i64 {}, i32 {}", jt, jobs, i, j))?;
                self.ins(format!("store ptr {}, ptr {}", value, ptr))?;
            }
        }
        self.ins(format!("call void @pruv_g7_v1_run(ptr {}, i64 {})", jobs, st.calls.len()))
    }

    pub fn tmp(&mut self) -> String {
        self.nt += 1;
        format!("%t{}", self.nt)
    }

    pub fn op(&mut self, text: String) -> R<String> {
        let r = self.tmp();
        self.ins(format!("{} = {}", r, text))?;
        Ok(r)
    }

    pub fn label(&mut self, hint: &str) -> String {
        self.nl += 1;
        format!("{}.{}", hint, self.nl)
    }

    pub fn place(&mut self, lbl: &str) {
        self.lines.push(format!("{}:", lbl));
        self.cur = lbl.to_string();
        self.dead = false;
    }

    pub fn br(&mut self, l: &str) -> R<()> {
        self.term(format!("br label %{}", l))
    }

    pub fn condbr(&mut self, c: &str, a: &str, b: &str) -> R<()> {
        self.term(format!("br i1 {}, label %{}, label %{}", c, a, b))
    }

    /// The pending temporaries of a failing check (a moved owner waiting as a call argument). Their registers differ
    /// per check, so they are released at the check site, before the shared pad.
    fn fail_temps(&mut self) -> R<()> {
        for region in self.temps.clone().iter().rev() {
            for value in region.iter().rev() { self.free_val(value)?; }
        }
        Ok(())
    }

    /// The owner releases of a failing check that a pad can share (the `take` parameters and the open scopes, read
    /// from their entry slots).
    fn fail_cleanup(&mut self) -> R<()> {
        let params = &self.f.params;
        let takes: Vec<_> = params.iter().filter(|p| p.take && (crate::gtype::key_is_owned_descriptor(&p.ty)
            || self.record_option(&p.ty)
            || (host_record_param(self.tt, p).is_some() || enum_with_expanded_records(self.tt, &p.ty)) && self.is_ext(&p.ty)
            || native_vec_elem(&p.ty).is_some_and(|e| self.m.record_handoffs.contains(e) || nested_row_elem(e).is_some()))).collect();
        for p in &takes {
            if self.cparams.contains(&p.name) {
                let param = format!("%p.{}", mangle(&p.name));
                if self.record_option(&p.ty) {
                    self.drop_agg(&V::agg(param, &p.ty))?;
                } else {
                    self.drop_agg_slot(&p.ty, &param)?;
                }
            }
        }
        // SD-LANG-20 (R-6e-31i): every failing check releases the open scopes, with or without `take` parameters
        // (the pending temporaries are released at the site, fail_temps)
        {
            // Body parameters live in these slots. A move empties its source slot.
            for i in (0..self.scopes.len()).rev() {
                self.free_scope(&self.scopes[i].arrays.clone())?;
            }
        }
        Ok(())
    }

    /// The stop of a failing check after its cleanup.
    fn fail_tail(&mut self, f: &Fail) -> R<()> {
        if let Fail::VecPush { elem, deque, drop_element, .. } = f {
            let tag = native_vec_tag(*deque);
            self.ins(format!("call void @pruv_{tag}drop__{esym}(ptr %v)", esym = mangle(elem)))?;
            if *drop_element {
                self.drop_agg_slot(elem, "%x")?;
            }
        }
        // A stop does not return through enclosing entries. Release their live ABI blocks too.
        if self.m.track_handoffs {
            self.ins("call void @pruv_handoff_cleanup()".into())?;
        }
        match f {
            Fail::Cost => self.cost_fail(),
            Fail::VecPush { panic, .. } => self.ins((*panic).to_string()),
            Fail::ForeignString(message) => {
                self.m.string_failure = true;
                let ptr = self.m.string(message);
                self.ins(format!("call void @pruv_string_stop(ptr {ptr}, i32 {})", message.len()))
            }
            Fail::VecGet => {
                let requires = if self.m.foreign_requires { "1" } else { "0" };
                self.m.vec_get_used = true;
                self.ins(format!("call void @pruv_panic_vec_get_v1(i64 {requires})"))
            }
            Fail::Panic1(func, msg) => {
                let s = self.m.string(msg);
                self.ins(format!("call void @{}(ptr {})", func, s))
            }
            Fail::Utf8(n) => self.ins(format!("call void @pruv_panic_utf8(i64 {})", n)),
            Fail::Slice(reason, n, lo, hi) => {
                let message = self.m.string(reason);
                self.ins(format!("call void @pruv_panic_slice(ptr {message}, i64 {lo}, i64 {hi}, i64 {n})"))
            }
            Fail::Oob(i, n) => self.ins(format!("call void @pruv_panic_oob(i64 {}, i64 {})", i, n)),
            Fail::Requires(a, b) => self.ins(format!("call void @pruv_panic_requires(ptr {}, ptr {})", a, b)),
            Fail::RequiresFreed(name, rule) => {
                // SD-LANG-35: the same text as the Rust back end `pruv_g6_req` for the native `Vec` ops
                let message = format!("pruv: foreign requires violated: {name}: {rule}\n");
                self.m.string_failure = true;
                let ptr = self.m.string(&message);
                self.ins(format!("call void @pruv_string_stop(ptr {ptr}, i32 {})", message.len()))
            }
            Fail::Elem(v, range) => {
                let s = self.m.string(range);
                self.ins(format!("call void @pruv_panic_elem(i64 {}, ptr {})", v, s))
            }
            Fail::Repr(v, what) => {
                let s = self.m.string(what);
                self.m.uses_repr = true;
                self.ins(format!("call void @pruv_panic_repr(i64 {v}, ptr {s})"))
            }
        }
    }

    /// Continue only when cond != fail_when; otherwise call fail in the failure block
    pub fn guard(&mut self, cond: &str, fail: Fail, fail_when: bool) -> R<()> {
        let ok = self.label("ok");
        let bad = self.label("fail");
        if fail_when {
            self.condbr(cond, &bad, &ok)?;
        } else {
            self.condbr(cond, &ok, &bad)?;
        }
        self.place(&bad);
        self.fail_block(&fail)?;
        self.place(&ok);
        Ok(())
    }

    /// SD-LANG-20 end audit: the failure block of a guard. Checks with the same cleanup and the same stop share one
    /// pad (the releases are emitted once per distinct live-owner state and stop, not once per check): the site
    /// stores its message operands to entry allocas and branches to the pad, which releases, reloads and stops.
    fn fail_block(&mut self, fail: &Fail) -> R<()> {
        let args = fail_args(fail);
        // canonical text of the pad: fresh names from a fixed base, then discarded
        let (nt, nl, nslot, nq, cur) = (self.nt, self.nl, self.nslot, self.nq, self.cur.clone());
        let (ll, la) = (self.lines.len(), self.allocas.len());
        // every fresh-name counter the cleanup may use (spill slots `%spN`, quantifier names) starts from the same base
        self.nt = 1 << 40;
        self.nl = 1 << 40;
        self.nslot = 1 << 40;
        self.nq = 1 << 40;
        self.fail_cleanup()?;
        let shared = self.lines.len() > ll;
        self.fail_pad_body(fail, &args)?;
        let key = self.lines[ll..].join("\n");
        self.lines.truncate(ll);
        self.allocas.truncate(la);
        (self.nt, self.nl, self.nslot, self.nq, self.cur, self.dead) = (nt, nl, nslot, nq, cur, false);
        self.fail_temps()?;
        if !shared {
            // nothing to share: the stop stays inline
            self.fail_tail(fail)?;
            return self.term("unreachable".to_string());
        }
        for (k, (ty, v)) in args.iter().enumerate() {
            let a = format!("%fail.a{k}.{ty}");
            if self.fail_allocas.insert(a.clone()) {
                self.allocas.push(format!("{a} = alloca {ty}"));
            }
            self.ins(format!("store {ty} {v}, ptr {a}"))?;
        }
        if let Some(pad) = self.fail_pads.get(&key) {
            let pad = pad.clone();
            return self.br(&pad);
        }
        let pad = self.label("failpad");
        self.br(&pad)?;
        self.place(&pad);
        self.fail_cleanup()?;
        self.fail_pad_body(fail, &args)?;
        self.fail_pads.insert(key, pad);
        Ok(())
    }

    /// The reloads and the stop of a shared failure pad.
    fn fail_pad_body(&mut self, fail: &Fail, args: &[(&'static str, String)]) -> R<()> {
        let mut loaded = Vec::new();
        for (k, (ty, _)) in args.iter().enumerate() {
            loaded.push(self.op(format!("load {ty}, ptr %fail.a{k}.{ty}"))?);
        }
        self.fail_tail(&fail_with(fail, &loaded))?;
        self.term("unreachable".to_string())
    }

    pub fn render(&mut self, header: &str) -> String {
        let mut out: Vec<String> = vec![format!("{} {{", header), "entry:".to_string()];
        for a in &self.allocas {
            out.push(format!("  {}", a));
        }
        out.push("  br label %start".to_string());
        if self.bridge {
            // G6 A3: a (volatile) read of the shim's bridge marker keeps the reference alive: linking without the shim
            // fails. lines[0] is the `start:` label.
            if let Some(first) = self.lines.first() {
                out.push(first.clone());
            }
            out.push(format!("  %g6.bridge = load volatile i8, ptr @{}pruv_g6_bridge_v1", self.m.sym_pre));
            out.extend(self.lines.iter().skip(1).cloned());
            self.m.g6_bridge = true;
        } else {
            out.extend(self.lines.iter().cloned());
        }
        out.push("}".to_string());
        let mut s = out.join("\n");
        s.push('\n');
        s
    }

    // ---------- slots / scopes ----------
    fn array_slot(&mut self, a: String, ty: &str) -> R<Slot> {
        let b = g9_gep(self, ARR, &a, 1)?;
        let c = g9_gep(self, ARR, &a, 2)?;
        let mut slot = V::with_b(Kind::Arr, a, b);
        slot.c = Some(c);
        slot.ty = elem_ty(ty);
        Ok(slot)
    }

    /// R-6g9-1: a `ref [u8]` / `ref str` local: data and length only (no cap), never in a scope's owner list
    fn view_slot(&mut self, name: &str, ty: &str) -> Slot {
        let base = format!("%l{}.{}", self.nslot, mangle(name));
        self.nslot += 1;
        self.views = true;
        let a = format!("{}.a", base);
        let b = format!("{}.b", base);
        self.allocas.push(format!("{} = alloca ptr", a));
        self.allocas.push(format!("{} = alloca i64", b));
        let mut sl = V::with_b(Kind::Arr, a, b);
        sl.ty = elem_ty(ty);
        sl
    }

    pub fn new_slot(&mut self, name: &str, ty: &str) -> R<Slot> {
        let kind = vkind(ty);
        if self.tt.decl(ty).is_some_and(crate::borrowed::borrowing_decl) {
            self.views = true; // R-6g9-2: a borrowing struct local reads its source array like a `ref` local
        }
        let base = format!("%l{}.{}", self.nslot, mangle(name));
        self.nslot += 1;
        let a = format!("{}.a", base);
        let b = format!("{}.b", base);
        Ok(match kind {
            Kind::F64 | Kind::I64 | Kind::Narrow(_) | Kind::I1 => {
                self.allocas.push(format!("{} = alloca {}", a, kind.name()));
                V::new(kind, a)
            }
            Kind::Coll => {
                // G6 A3: owner slot, null-initialized
                self.allocas.push(format!("{} = alloca ptr", a));
                self.allocas.push(format!("store ptr null, ptr {}", a));
                V { layout: "i64", rng: None, k: Kind::Coll, a, b: "None".to_string(), ty: Some(ty.to_string()), p: None, mv: None, c: None }
            }
            Kind::Arr if self.resize_slots.contains(name) => {
                self.allocas.push(format!("{a} = alloca {ARR}"));
                // The packed slot's len / cap addresses are taken where the slot is made (as the Python backend does).
                return self.array_slot(a, ty);
            }
            Kind::Arr => {
                self.allocas.push(format!("{} = alloca ptr", a));
                self.allocas.push(format!("{} = alloca i64", b));
                let mut sl = V::with_b(Kind::Arr, a, b);
                sl.ty = elem_ty(ty);
                let c = format!("{}.c", base); // P3: the cap lives next to the len
                self.allocas.push(format!("{} = alloca i64", c));
                sl.c = Some(c);
                sl
            }
            Kind::Agg => {
                self.allocas.push(format!("{} = alloca {}", a, lty(ty)));
                V::agg(a, ty)
            }
            _ => {
                self.allocas.push(format!("{} = alloca i1", a));
                self.allocas.push(format!("{} = alloca i64", b));
                V::with_b(Kind::Opt, a, b)
            }
        })
    }

    pub fn load(&mut self, sl: &Slot) -> R<V> {
        match sl.k {
            Kind::I1 if sl.layout == "i8" => Ok(V::new(Kind::I1, self.bool_byte_load(&sl.a)?)),
            Kind::I1 if sl.layout == "dyn" => {
                // GAPFIX14C3-L1: a byte or an i1, as the place `if` chose
                let (byte, bit, end) = (self.label("dynbyte"), self.label("dynbit"), self.label("dynend"));
                self.condbr(&sl.b, &byte, &bit)?;
                self.place(&byte);
                let x = self.bool_byte_load(&sl.a)?;
                let pa = self.cur.clone();
                self.br(&end)?;
                self.place(&bit);
                let y = self.op(format!("load i1, ptr {}", sl.a))?;
                let pb = self.cur.clone();
                self.br(&end)?;
                self.place(&end);
                Ok(V::new(Kind::I1, self.op(format!("phi i1 [ {x}, %{pa} ], [ {y}, %{pb} ]"))?))
            }
            Kind::F64 | Kind::I64 | Kind::Narrow(_) | Kind::I1 => {
                let r = self.op(format!("load {}, ptr {}", sl.k.name(), sl.a))?;
                Ok(V::new(sl.k, r))
            }
            Kind::Agg => {
                let ty = need_ty(&sl.ty)?.to_string();
                let r = self.op(format!("load {}, ptr {}", lty(&ty), sl.a))?;
                Ok(V::agg_p(r, &ty, sl.a.clone()))
            }
            Kind::Coll => {
                let r = self.op(format!("load ptr, ptr {}", sl.a))?;
                Ok(V { layout: "i64", rng: None, k: Kind::Coll, a: r, b: "None".to_string(), ty: sl.ty.clone(), p: None, mv: None, c: None })
            }
            Kind::Arr => {
                let p = self.op(format!("load ptr, ptr {}", sl.a))?;
                let n = self.op(format!("load i64, ptr {}", sl.b))?;
                let mut v = V::with_b(Kind::Arr, p, n);
                if let Some(cp) = &sl.c {
                    // a view slot (R-6g9-1) has no cap
                    v.c = Some(self.op(format!("load i64, ptr {}", cp))?);
                }
                v.ty = sl.ty.clone();
                v.layout = self.slot_layouts.get(&sl.a).copied().unwrap_or(sl.layout);
                v.rng = self.slot_rngs.get(&sl.a).copied().unwrap_or(sl.rng);
                Ok(v)
            }
            _ => {
                let t = self.op(format!("load i1, ptr {}", sl.a))?;
                let v = self.op(format!("load i64, ptr {}", sl.b))?;
                Ok(V::with_b(Kind::Opt, t, v))
            }
        }
    }

    pub fn store(&mut self, sl: &Slot, v: &V) -> R<()> {
        match sl.k {
            Kind::I1 if sl.layout == "i8" => {
                let z = self.op(format!("zext i1 {} to i8", v.a))?;
                self.ins(format!("store i8 {z}, ptr {}", sl.a))
            }
            Kind::I1 if sl.layout == "dyn" => {
                // GAPFIX14C3-L1: a byte or an i1, as the place `if` chose
                let (byte, bit, end) = (self.label("dynbyte"), self.label("dynbit"), self.label("dynend"));
                self.condbr(&sl.b, &byte, &bit)?;
                self.place(&byte);
                let z = self.op(format!("zext i1 {} to i8", v.a))?;
                self.ins(format!("store i8 {z}, ptr {}", sl.a))?;
                self.br(&end)?;
                self.place(&bit);
                self.ins(format!("store i1 {}, ptr {}", v.a, sl.a))?;
                self.br(&end)?;
                self.place(&end);
                Ok(())
            }
            Kind::F64 | Kind::I64 | Kind::Narrow(_) | Kind::I1 => self.ins(format!("store {} {}, ptr {}", sl.k.name(), v.a, sl.a)),
            Kind::Agg => {
                let ty = need_ty(&sl.ty)?.to_string();
                self.ins(format!("store {} {}, ptr {}", lty(&ty), v.a, sl.a))
            }
            Kind::Coll => self.ins(format!("store ptr {}, ptr {}", v.a, sl.a)),
            Kind::Arr => {
                self.slot_layouts.insert(sl.a.clone(), v.layout);
                self.slot_rngs.insert(sl.a.clone(), v.rng);
                self.ins(format!("store ptr {}, ptr {}", v.a, sl.a))?;
                self.ins(format!("store i64 {}, ptr {}", v.b, sl.b))?;
                match &sl.c {
                    Some(cp) => self.ins(format!("store i64 {}, ptr {}", capof(v), cp)),
                    None => Ok(()), // R-6g9-1: a view slot has no cap
                }
            }
            _ => {
                self.ins(format!("store i1 {}, ptr {}", v.a, sl.a))?;
                self.ins(format!("store i64 {}, ptr {}", v.b, sl.b))
            }
        }
    }

    pub fn lookup(&self, name: &str) -> R<Bind> {
        for sc in self.scopes.iter().rev() {
            if let Some(b) = sc.names.get(name) {
                return Ok(b.clone());
            }
        }
        Err(format!("llvmgen: unknown variable {}", name))
    }

    pub fn push_scope(&mut self) {
        self.scopes.push(Scope::default());
    }

    pub fn free_val(&mut self, v: &V) -> R<()> {
        // The *_nn wrappers let the optimizer drop the call when the moved-out slot is null.
        if v.k == Kind::Coll {
            // G6 A3: a fresh (non-null) collection temporary
            return self.g6_drop(v);
        }
        if v.k == Kind::Agg {
            // G9 A3: an extended temporary
            return self.drop_agg(v);
        }
        if self.m.track_handoffs && v.ty.as_deref() == Some(STR) || self.m.enum_handoffs && v.ty.as_deref() == Some(ARRAY_U8)
            || self.m.tuple_handoffs && (v.ty.is_none() || v.ty.as_deref() == Some(ARRAY_U16)) {
            self.ins(format!("call void @pruv_handoff_update(ptr {}, ptr null, i64 0)", v.a))?;
        }
        let size = buffer_size(v);
        if size != 8 {
            return self.ins(format!("call void @pruv_free_v2_nn(ptr {}, i64 {}, i64 {size}, i64 {size})", v.a, capof(v)));
        }
        self.ins(format!("call void @pruv_free_nn(ptr {}, i64 {})", v.a, capof(v))) // P3: the size is the cap, not the len
    }

    fn free_scope(&mut self, arrays: &[Slot]) -> R<()> {
        for sl in arrays.iter().rev() {
            if let Some(mv) = self.ret_moved.get(&sl.a).cloned() {
                self.drop_rest(sl, &mv)?;
            } else if sl.k == Kind::Coll {
                self.drop_slot(sl)?;
            } else if sl.k == Kind::Agg {
                // G9 A3: an owned extended local
                self.drop_agg_slot(need_ty(&sl.ty)?, &sl.a)?;
            } else {
                let v = self.load(sl)?;
                self.free_val(&v)?;
            }
        }
        Ok(())
    }

    /// P3: release an owned extended slot whose value (moved is None) or some unboxed payload fields of its
    /// current variant (moved = {field index}) a return moved out: only the parts that were not moved
    fn drop_rest(&mut self, sl: &Slot, moved: &Option<(String, HashSet<usize>)>) -> R<()> {
        let (vn, idxs) = match moved {
            None => return Ok(()),
            Some(m) => m,
        };
        let tt = self.tt;
        let ty = need_ty(&sl.ty)?.to_string();
        let fds = t_fields(tt, &ty, Some(vn))?;
        for (i, fd) in fds.iter().enumerate() {
            let ft = fd.ty.as_str();
            if idxs.contains(&i) || fd.borrowed || !self.owned_field(ft) {
                continue; // R-6g9-2: a `ref` field owns nothing
            }
            let gp = g9_field_gep(self, &ty, &sl.a, Some(vn), i)?;
            if self.fb(&ty, Some(vn), &fd.name) {
                let p = self.op(format!("load ptr, ptr {}", gp))?;
                self.ins(format!("call void @pruv_dropnode__{}(ptr {})", ft, p))?;
            } else if is_arr_name(ft) {
                let x = self.op(format!("load {}, ptr {}", ARR, gp))?;
                let v = self.unpack(&x, ft, false)?;
                self.free_val(&v)?;
            } else if is_collection(ft) {
                self.drop_slot(&V { ty: Some(ft.to_string()), ..V::new(Kind::Coll, gp) })?;
            } else {
                self.drop_agg_slot(ft, &gp)?;
            }
        }
        Ok(())
    }

    fn owned_slot(&self, sl: &Slot) -> bool {
        self.scopes.iter().any(|sc| sc.arrays.iter().any(|x| x.a == sl.a))
    }

    /// P3 M3: `name` is an owned local String (not a parameter, not borrowed): string_to_str of it may take the buffer
    fn takeable(&self, name: &str) -> bool {
        let Ok(Bind::Slot(x)) = self.lookup(name) else { return false };
        if !self.owned_slot(&x) {
            return false;
        }
        let is_string = x.k == Kind::Agg && matches!(&x.ty, Some(t) if crate::emit_common::key_name(t) == "string");
        // P3 M5: an unboxed String local is an owned str array slot
        let is_str = x.k == Kind::Arr && x.ty.as_deref() == Some(STR);
        if !(is_string || is_str) {
            return false;
        }
        // scope 0 holds the owned (take) parameters
        !self.scopes.first().is_some_and(|sc| sc.arrays.iter().any(|y| y.a == x.a))
    }

    /// P3 M3: the String locals whose `string_to_str(x)` is in a result position of the returned expression (the
    /// expression itself, or a field of a constructor / struct literal / enum constructor in it, the same place walk
    /// as ret_movable) and that the expression names exactly once; the return is their last use, so the call takes the
    /// buffer and the return's cleanup skips the slot
    fn ret_takable(&self, e: &Expr) -> HashSet<String> {
        let mut out = HashSet::new();
        if !self.may_take() {
            return out;
        }
        fn walk(x: &Expr, counts: &mut Vec<(String, usize)>) {
            let n = match x {
                Expr::Var(v) => Some(&v.name),
                Expr::Move(v) => Some(&v.name),
                _ => None,
            };
            if let Some(n) = n {
                match counts.iter_mut().find(|(m, _)| m == n) {
                    Some(c) => c.1 += 1,
                    None => counts.push((n.clone(), 1)),
                }
            }
            for k in crate::refine::kids(x) {
                walk(k, counts);
            }
        }
        let mut counts = Vec::new();
        walk(e, &mut counts);
        fn place(x: &Expr, res: &mut Vec<String>) {
            match x {
                Expr::Ctor(_) | Expr::StructLit(_) | Expr::EnumCtor(_) => {
                    for k in crate::refine::kids(x) {
                        place(k, res);
                    }
                }
                Expr::Call(c) if c.name == "string_to_str" && c.args.len() == 1 => {
                    if let Expr::Var(v) = &c.args[0] {
                        res.push(v.name.clone());
                    }
                }
                _ => {}
            }
        }
        let mut res = Vec::new();
        place(e, &mut res);
        for n in res {
            if counts.iter().any(|(m, k)| *m == n && *k == 1) && self.takeable(&n) {
                out.insert(n);
            }
        }
        out
    }

    /// P3 M3: a let / assignment `y = string_to_str(x)` whose whole right side is that call, at the last use of the
    /// owned local String x (dead_after), takes x's buffer; returns {x}, else an empty set
    fn take_src(&self, name: &str, e: &Expr) -> HashSet<String> {
        let mut out = HashSet::new();
        if !self.may_take() {
            return out;
        }
        let Expr::Call(c) = e else { return out };
        if c.name != "string_to_str" || c.args.len() != 1 {
            return out;
        }
        let Expr::Var(x) = &c.args[0] else { return out };
        if x.name == name || !self.dead_after(&x.name) || !self.takeable(&x.name) {
            return out;
        }
        out.insert(x.name.clone());
        out
    }

    /// P3 M5: every occurrence of `name` in the expression e is len(name) or string_to_str(name) (code only)
    fn unbox_uses(name: &str, e: &Expr, contract: bool) -> bool {
        match e {
            Expr::Var(v) => return v.name != name,
            Expr::Move(v) => return v.name != name,
            Expr::Quant(q) if q.var == name => return false,
            Expr::Call(c) => {
                if c.name == name {
                    return false;
                }
                if (c.name == "len" || c.name == "string_to_str") && c.args.len() == 1 {
                    if let Expr::Var(v) = &c.args[0] {
                        if v.name == name {
                            return !contract;
                        }
                    }
                }
            }
            _ => {}
        }
        crate::refine::kids(e).into_iter().all(|k| Self::unbox_uses(name, k, contract))
    }

    /// P3 M5: no statement of the block (nested blocks included) binds, assigns or uses `name` other than through
    /// len(name) / string_to_str(name); a contract expression (assert, loop invariant / decreases) never names it
    fn unbox_block(name: &str, stmts: &[Stmt]) -> bool {
        for st in stmts {
            let ok = match st {
                Stmt::Let(x) => x.name != name && Self::unbox_uses(name, &x.value, false),
                Stmt::Assign(x) => x.name != name && Self::unbox_uses(name, &x.value, false),
                Stmt::FieldAssign(x) => x.name != name && Self::unbox_uses(name, &x.value, false),
                Stmt::IndexAssign(x) => {
                    x.name != name && Self::unbox_uses(name, &x.index, false) && Self::unbox_uses(name, &x.value, false)
                }
                Stmt::If(x) => {
                    Self::unbox_uses(name, &x.cond, false) && Self::unbox_block(name, &x.then) && Self::unbox_block(name, &x.els)
                }
                Stmt::While(x) => {
                    Self::unbox_uses(name, &x.cond, false)
                        && x.invariants.iter().all(|i| Self::unbox_uses(name, i, true))
                        && Self::unbox_uses(name, &x.decreases, true)
                        && Self::unbox_block(name, &x.body)
                }
                Stmt::ForMap(_) => false,
                Stmt::Break(_) | Stmt::Continue(_) => true,
                Stmt::Return(x) => x.value.as_ref().map_or(true, |v| Self::unbox_uses(name, v, false)),
                Stmt::Assert(x) => Self::unbox_uses(name, &x.cond, true),
                Stmt::ExprStmt(x) => Self::unbox_uses(name, &x.expr, false),
                Stmt::Par(x) => x.calls.iter().all(|c| Self::unbox_uses(name, c, false)),
                Stmt::Match(x) => {
                    Self::unbox_uses(name, &x.scrutinee, false)
                        && x.arms.iter().all(|a| !a.binders.iter().any(|b| b == name) && Self::unbox_block(name, &a.body))
                }
            };
            if !ok {
                return false;
            }
        }
        true
    }

    /// P3: `let mut x: [i64 | u8] = alloc(n, 0); let mut i: i64 = 0; while i < k { x[i] = e; i = i + 1; }` in
    /// verified mode (not cost mode), with k a name other than x and i and e a call-free expression not naming x:
    /// the loop overwrites x[0..min(k, n)) before any read, so the alloc zeroes only the rest. Returns the alloc
    /// call's address and the k node
    fn tail_fill(&self, x: &Let, nxt: &[Stmt]) -> Option<(usize, Expr)> {
        let is0 = |e: &Expr, v: i128| matches!(e, Expr::IntLit(l) if l.value.parse::<i128>().ok() == Some(v));
        let is_var = |e: &Expr, n: &str| matches!(e, Expr::Var(v) if v.name == n);
        if !self.verified || self.cost || !x.mutable {
            return None;
        }
        let tn = crate::emit_common::key_name(&x.ty);
        if tn != "array" && tn != "array_u8" {
            return None;
        }
        let Expr::Call(c) = &x.value else { return None };
        if c.name != "alloc" || self.funcs.contains_key(&c.name) || c.args.len() != 2 || !is0(&c.args[1], 0) {
            return None;
        }
        // P3: statements x[0] = e0; x[1] = e1; ... (constant indices in order, each e call-free and not naming x)
        // overwrite x[0..j) before any read; the run's length is the bound
        let mut j = 0usize;
        while j < nxt.len() {
            match &nxt[j] {
                Stmt::IndexAssign(sa) if sa.name == x.name && is0(&sa.index, j as i128) && tail_pure(&sa.value, &x.name) => j += 1,
                _ => break,
            }
        }
        if j > 0 {
            let Expr::IntLit(z) = &c.args[1] else { return None };
            let mut kl = z.clone();
            kl.value = j.to_string();
            return Some((c as *const Call as usize, Expr::IntLit(kl)));
        }
        if nxt.len() < 2 {
            return None;
        }
        let Stmt::Let(li) = &nxt[0] else { return None };
        if crate::emit_common::key_name(&li.ty) != "i64" || !is0(&li.value, 0) || li.name == x.name {
            return None;
        }
        let (xn, i) = (x.name.as_str(), li.name.as_str());
        let Stmt::While(w) = &nxt[1] else { return None };
        let Expr::Binary(cb) = &w.cond else { return None };
        let k = match &*cb.right {
            Expr::Var(v) if v.name != xn && v.name != i && v.name != "result" => &*cb.right,
            _ => return None,
        };
        if cb.op != "<" || !is_var(&cb.left, i) || w.body.len() != 2 {
            return None;
        }
        let Stmt::IndexAssign(sa) = &w.body[0] else { return None };
        if sa.name != xn || !is_var(&sa.index, i) || !tail_pure(&sa.value, xn) {
            return None;
        }
        let Stmt::Assign(inc) = &w.body[1] else { return None };
        let Expr::Binary(ib) = &inc.value else { return None };
        if inc.name != i || ib.op != "+" || !is_var(&ib.left, i) || !is0(&ib.right, 1) {
            return None;
        }
        Some((c as *const Call as usize, k.clone()))
    }

    /// P3 M5: `let x: String = f(args)` with a trusted foreign f returning String (not a catalog op, not cost mode)
    /// whose name is, in the rest of the block, only measured (len) or converted (string_to_str): x is kept as an owned
    /// str array filled by the adapter pruv_g6_v1_<f>__str, with no String box
    fn unbox_let(&self, x: &Let, rest: &[Stmt]) -> bool {
        if self.cost || crate::emit_common::key_name(&x.ty) != "string" {
            return false;
        }
        let Expr::Call(c) = &x.value else { return false };
        let Some(f) = self.funcs.get(&c.name) else { return false };
        if f.foreign.is_none()
            || crate::foreign::is_catalog(&c.name)
            || f.ret != "string"
        {
            return false;
        }
        Self::unbox_block(&x.name, rest)
    }

    /// P3 (the LLVM form of the Rust backend's return_movable / consuming match): a return is the last use of every
    /// local, so an owned extended local, or an unboxed extended payload binder of a match on one, that the returned
    /// expression names exactly once (counting every name rooted at the same owner) moves out in an owning position
    /// instead of being cloned; the cleanup of that return then releases only what was not moved (drop_rest).
    fn ret_movable(&self, e: &Expr) -> HashSet<String> {
        let mut out = HashSet::new();
        if self.cost {
            return out;
        }
        fn walk(x: &Expr, counts: &mut Vec<(String, usize)>) {
            let n = match x {
                Expr::Var(v) => Some(&v.name),
                Expr::Move(v) => Some(&v.name),
                _ => None,
            };
            if let Some(n) = n {
                match counts.iter_mut().find(|(m, _)| m == n) {
                    Some(c) => c.1 += 1,
                    None => counts.push((n.clone(), 1)),
                }
            }
            for k in crate::refine::kids(x) {
                walk(k, counts);
            }
        }
        let mut counts = Vec::new();
        walk(e, &mut counts);
        // only a name in a result position (the returned expression itself, or a constructor / struct literal field
        // of one) moves: its value then lands in the returned value on every path, never in a temporary that a
        // nested short-circuit or call releases before the return ends
        fn place(x: &Expr, res: &mut HashSet<String>) {
            match x {
                Expr::Var(v) => {
                    res.insert(v.name.clone());
                }
                Expr::Move(v) => {
                    res.insert(v.name.clone());
                }
                Expr::Ctor(_) | Expr::StructLit(_) | Expr::EnumCtor(_) => {
                    for k in crate::refine::kids(x) {
                        place(k, res);
                    }
                }
                Expr::Call(c) if c.name == "copy" && c.args.len() == 1 => {
                    // copy(x) of an owned local array / array binder moves x instead
                    if let Expr::Var(v) = &c.args[0] {
                        res.insert(v.name.clone());
                    }
                }
                Expr::Call(c) if c.name == "truncate" && c.args.len() == 2 => {
                    // truncate(x, m) of an owned local array shrinks x in place instead
                    if let Expr::Var(v) = &c.args[0] {
                        res.insert(v.name.clone());
                    }
                }
                _ => {}
            }
        }
        let mut res = HashSet::new();
        place(e, &mut res);
        // root owner address -> [(name, candidate, the owner itself)]
        let mut roots: Vec<(String, Vec<(String, bool, bool)>)> = Vec::new();
        let mut add = |a: &str, n: &str, c: bool, whole: bool| match roots.iter_mut().find(|(r, _)| r == a) {
            Some(r) => r.1.push((n.to_string(), c, whole)),
            None => roots.push((a.to_string(), vec![(n.to_string(), c, whole)])),
        };
        for (n, _) in &counts {
            match self.lookup(n) {
                Ok(Bind::Slot(x)) => {
                    if (x.k == Kind::Agg && self.is_ext_opt(&x.ty) || x.k == Kind::Arr) && self.owned_slot(&x) {
                        add(&x.a, n, true, true);
                    } else if matches!(x.k, Kind::Agg | Kind::Coll | Kind::Arr) {
                        add(&x.a, n, false, true);
                    }
                }
                Ok(Bind::Ssa(x)) => {
                    if let Some(mv) = &x.mv {
                        add(&mv.0.a, n, true, false);
                    }
                }
                Err(_) => {}
            }
        }
        for (_a, ns) in &roots {
            // the owner named itself moves only alone; distinct payload binders of one owner are distinct fields
            if ns.len() > 1 && ns.iter().any(|x| x.2) {
                continue;
            }
            for (n, c, _) in ns {
                if *c && res.contains(n) && counts.iter().any(|(m, k)| m == n && *k == 1) {
                    out.insert(n.clone());
                }
            }
        }
        out
    }

    // ---------- G9 A3: extended values (ownership helpers) ----------
    fn is_ext(&self, t: &str) -> bool {
        is_ext_t(self.tt, t)
    }

    fn is_ext_opt(&self, t: &Option<String>) -> bool {
        match t {
            Some(t) => is_ext_t(self.tt, t),
            None => false,
        }
    }

    /// The field `fname` (of `variant` for an enum) of the user type ty is a boxed recursive edge.
    fn fb(&self, ty: &str, variant: Option<&str>, fname: &str) -> bool {
        if self.tt.g9_boxed.is_empty() || !crate::emit_common::is_user_key(ty) {
            return false;
        }
        match self.tt.decl(ty) {
            Some(d) => self.tt.g9_boxed.contains(&fld_label(d.name(), variant, fname)),
            None => false,
        }
    }

    /// Address of the storage that holds the aggregate v: its known address, else a fresh entry-block copy.
    fn spill(&mut self, v: &V) -> R<String> {
        if let Some(p) = &v.p {
            return Ok(p.clone());
        }
        let ty = need_ty(&v.ty)?.to_string();
        let base = format!("%sp{}", self.nslot);
        self.nslot += 1;
        self.allocas.push(format!("{} = alloca {}", base, lty(&ty)));
        self.ins(format!("store {} {}, ptr {}", lty(&ty), v.a, base))?;
        Ok(base)
    }

    /// Fresh entry-block output storage for an aggregate result.
    fn new_out(&mut self, ty: &str) -> String {
        let base = format!("%o{}", self.nslot);
        self.nslot += 1;
        self.allocas.push(format!("{} = alloca {}", base, lty(ty)));
        base
    }

    /// A fresh extended value: owned by the destination, or a temporary dropped at the end of the statement.
    fn fresh(&mut self, v: V, owned: bool) -> R<V> {
        if !owned {
            self.temps.last_mut().ok_or_else(|| IDX_ERR.to_string())?.push(v.clone());
        }
        Ok(v)
    }

    /// Deep copy of the extended value v (a view) into new owned storage.
    fn clone_val(&mut self, v: &V) -> R<V> {
        if v.ty.as_deref() == Some("boxed_str") {
            self.m.g6_v2 = true;
            let (data, len) = self.string_bytes(v.clone())?;
            let copy = self.op(format!("call ptr @pruv_copy_v2(ptr {data}, i64 {len}, i64 1, i64 1)"))?;
            return self.boxed_text(&copy, &len);
        }
        let src = self.spill(v)?;
        let ty = need_ty(&v.ty)?.to_string();
        let dst = self.new_out(&ty);
        // SD-LANG-17 end audit: an `Option<P>` (P an extended record) clones its active payload the same way
        if owns_positive(&ty) || self.ext_option(&ty) {
            let original = self.load(&V::agg(src, &ty))?;
            self.ins(format!("store {} {}, ptr {dst}", lty(&ty), original.a))?;
            let active = self.tag_of(&original, false)?;
            let copy = self.label("clonepayload");
            let done = self.label("cloned");
            self.condbr(&active, &copy, &done)?;
            self.place(&copy);
            let payload = g_arg(&ty);
            let value = self.get(&original, &ty, 1, payload, false)?;
            let owned = if is_arr_name(payload) {
                self.m.g6_v2 = true;
                let size = buffer_size(&value);
                let data = self.op(format!("call ptr @pruv_copy_v2(ptr {}, i64 {}, i64 {size}, i64 {size})", value.a, value.b))?;
                V { a: data, c: Some(value.b.clone()), ..value }
            } else {
                self.clone_val(&value)?
            };
            let field = g9_gep(self, &lty(&ty), &dst, 1)?;
            let packed = self.pack(&owned, payload, false)?;
            self.ins(format!("store {} {packed}, ptr {field}", lty(payload)))?;
            self.br(&done)?;
            self.place(&done);
            return self.load(&V::agg(dst, &ty));
        }
        let sym = if let Some(elem) = native_vec_elem(&ty) {
            let deque = native_deque(&ty);
            self.m.vec_elems.insert((elem.to_string(), deque));
            format!("pruv_{}clone__{esym}", native_vec_tag(deque), esym = mangle(elem))
        } else {
            format!("pruv_clone__{ty}")
        };
        self.ins(format!("call void @{sym}(ptr {src}, ptr {dst})"))?;
        let r = self.op(format!("load {}, ptr {}", lty(&ty), dst))?;
        Ok(V::agg_p(r, &ty, dst))
    }

    fn drop_agg(&mut self, v: &V) -> R<()> {
        let ty = need_ty(&v.ty)?.to_string();
        let p = self.spill(v)?;
        self.drop_agg_slot(&ty, &p)
    }

    /// SD-LANG-17 (19.31): `Option<P>` over an extended record P (R-6e-31g), an owner released by its scope
    fn ext_option(&self, t: &str) -> bool {
        is_gopt(t) && (t.starts_with("option<") || host_owned_result_record(self.tt, t)) && self.is_ext(g_arg(t))
    }

    fn record_option(&self, ty: &str) -> bool {
        self.ext_option(ty) && (matches!(self.tt.decl(g_arg(ty)), Some(TypeDecl::Struct(_)))
            || ty.starts_with("option<") && matches!(self.tt.decl(g_arg(ty)), Some(TypeDecl::Enum(_))))
    }

    fn owned_field(&self, ty: &str) -> bool {
        is_arr_name(ty) || is_collection(ty) || self.is_ext(ty) || self.record_option(ty)
    }

    fn drop_agg_slot(&mut self, ty: &str, p: &str) -> R<()> {
        if ty == "boxed_str" {
            self.m.g6_v2 = true;
            let (data, len) = g9_pair(self, p)?;
            return self.ins(format!("call void @pruv_free_v2(ptr {data}, i64 {len}, i64 1, i64 1)"));
        }
        if owns_positive(ty) || self.ext_option(ty) {
            let active = self.load_sum_tag(ty, p)?;
            let release = self.label("release");
            let done = self.label("released");
            self.condbr(&active, &release, &done)?;
            self.place(&release);
            let slot = g9_gep(self, &lty(ty), p, 1)?;
            let payload = g_arg(ty);
            if is_arr_name(payload) {
                if payload != "array" { self.m.g6_v2 = true; }
                let header = self.op(format!("load {ARR}, ptr {slot}"))?;
                let v = self.unpack(&header, payload, false)?;
                self.free_val(&v)?;
            } else {
                self.drop_agg_slot(payload, &slot)?;
            }
            self.br(&done)?;
            self.place(&done);
            return Ok(());
        }
        if is_owned_result(ty) {
            let slot = g9_gep(self, &lty(ty), p, 2)?;
            return self.drop_agg_slot("string", &slot);
        }
        if let Some(elem) = native_vec_elem(ty) {
            let deque = native_deque(ty);
            self.m.vec_elems.insert((elem.to_string(), deque));
            return self.ins(format!("call void @pruv_{}drop__{esym}(ptr {p})", native_vec_tag(deque), esym = mangle(elem)));
        }
        self.ins(format!("call void @pruv_drop__{ty}(ptr {p})"))
    }

    fn mk_octor(&mut self, e: &Ctor) -> R<V> {
        let ty = need_ty(&e.ty)?;
        let layout = st(ty, false);
        if e.name == "Ok" && e.arg.is_none() {
            // LB8 R-6g7-1: Ok(()) of Result<(), String> sets only the tag
            return Ok(V::agg(self.insert_sum_tag(ty, false, "zeroinitializer", "true")?, ty));
        }
        let arg = e.arg.as_deref().ok_or_else(|| IDX_ERR.to_string())?;
        if e.name == "Ok" {
            let value = self.ev(arg, false)?;
            let tag = self.insert_sum_tag(ty, false, "zeroinitializer", "true")?;
            return Ok(V::agg(self.put(&tag, ty, 1, &value, g_arg(ty), false)?, ty));
        }
        let slot = if let Expr::Var(var) = arg {
            match self.lookup(&var.name)? {
                Bind::Slot(slot) => Some(slot),
                Bind::Ssa(_) => return Err(e2_diag(e.line, e.col, &format!(
                    "Err of the borrowed String {} needs the Rust backend", var.name))),
            }
        } else {
            None
        };
        let value = self.ev(arg, slot.is_none())?;
        if let Some(slot) = slot {
            self.ins(format!("store {ARR} zeroinitializer, ptr {}", slot.a))?;
        }
        Ok(V::agg(self.op(format!("insertvalue {layout} zeroinitializer, {ARR} {}, 2", value.a))?, ty))
    }

    fn owned_match(&mut self, m: &Match) -> R<()> {
        let scrutinee = &m.scrutinee;
        let ty = need_ty(expr_ty(scrutinee))?;
        self.begin_temps();
        // R-6e-31h (SD-LANG-12): a borrowed scrutinee is read in place; the Some binder views the payload storage
        // and nothing moves or is freed. Otherwise consume just the selected place; the remaining record fields stay live.
        // LG-MAP-L3 (LG16-L1): map_get on a native text-value table is a view of the entry's value (Rust
        // `m.get(k).map(String::as_str)`): the binder reads the payload and the table keeps ownership
        // The view is only lowered with a named table (a variable or field) that outlives the arms; any other
        // map_get on a text-value table is rejected below (no owned copy of the entry's value).
        let view = matches!(scrutinee, Expr::Call(c) if c.name == "map_get"
            && native_map_call_ty(c).is_some_and(|t| matches!(native_map_unit(t), "strs" | "stro"))
            && c.args.first().is_some_and(crate::check::string_place));
        if let (true, Expr::Call(c)) = (view, scrutinee) {
            self.map_views.insert(c as *const Call);
        }
        let borrow = m.borrow || view;
        let value = if m.borrow {
            self.ev(scrutinee, false)?
        } else if matches!(scrutinee, Expr::Var(_) | Expr::FieldAccess(_)) {
            let slot = self.inout_place_ptr(scrutinee).map_err(|_| e2_diag(m.line, m.col,
                &format!("a match on the borrowed {ty} needs the Rust backend")))?;
            let v = self.op(format!("load {}, ptr {slot}", lty(ty)))?;
            self.ins(format!("store {} zeroinitializer, ptr {slot}", lty(ty)))?;
            V::agg(v, ty)
        } else {
            self.ev(scrutinee, true)?
        };
        self.end_temps()?;
        let tag = self.tag_of(&value, false)?;
        let yes = self.label("armT");
        let no = self.label("armF");
        let end = self.label("endmatch");
        self.condbr(&tag, &yes, &no)?;
        let mut reach = false;
        for arm in &m.arms {
            let positive = matches!(arm.ctor.as_str(), "Some" | "Ok");
            self.place(if positive { &yes } else { &no });
            let (idx, payload) = if positive { (1, g_arg(ty)) } else { (2, g_error(ty)) };
            let mut bind = Vec::new();
            let mut own = None;
            let owns = !borrow && if positive { owns_positive(ty) } else { is_owned_result(ty) };
            if arm.ctor != "None" && payload != "unit" && (owns || !arm.binders.is_empty()) {
                // R-6e-31h: the checker types a borrowed String payload binder `str`; read the { data, len, cap }
                // payload as that view so str operations find its data and length
                let v = if borrow && payload == "boxed_str" {
                    let x = self.op(format!("extractvalue {} {}, {idx}", st(ty, false), value.a))?;
                    let (data, len) = self.string_bytes(V::agg(x, payload))?;
                    let mut view = V::with_b(Kind::Arr, data, len);
                    view.ty = Some(STR.into());
                    view.layout = "i8";
                    view
                } else if borrow && payload == "string" {
                    let x = self.op(format!("extractvalue {} {}, {idx}", st(ty, false), value.a))?;
                    self.unpack(&x, STR, false)?
                } else {
                    self.get(&value, ty, idx, payload, false)?
                };
                if let Some(name) = arm.binders.first() {
                    let binding = if owns {
                        let slot = self.new_slot(name, payload)?;
                        self.store(&slot, &v)?;
                        own = Some(slot.clone());
                        Bind::Slot(slot)
                    } else {
                        Bind::Ssa(v)
                    };
                    bind.push((name.clone(), binding));
                } else {
                    self.free_val(&v)?;
                }
            }
            if self.run_block_with_owner(&arm.body, bind, false, own)? {
                self.br(&end)?;
                reach = true;
            }
        }
        if reach {
            self.place(&end);
        } else {
            self.dead = true;
        }
        Ok(())
    }

    /// Address of the storage of an extended expression in a READ position (argument): a local slot or a parameter is
    /// passed as is, a fresh temporary lives (registered in self.temps) until the end of the statement.
    /// One read argument of a user call (no `inout`, no `take`) for parameter `prm`, as `ev_call` passes it
    /// (GAPFIX-32: also the read captures of a comparator sort closure).
    fn read_call_arg(&mut self, prm: &Param, x: &Expr, args: &mut Vec<String>) -> R<()> {
        if fixed_key(&prm.ty).is_some() {
            // P7-1: a fixed-array read parameter is a pointer to a fresh copy (GAPFIX-32: also a sort capture)
            let tmp = self.new_out(&prm.ty);
            self.fixed_fill(&tmp, x)?;
            args.push(format!("ptr {}", tmp));
            return Ok(());
        }
        if self.is_ext(&prm.ty) {
            // G9 A3: a read argument is a pointer to valid caller-owned storage
            let vp = self.view_ptr(x)?;
            args.push(format!("ptr {}", vp));
            return Ok(());
        }
        if let Some(n) = expr_ty(x).as_deref().filter(|t| crate::gtype::key_is_fixed_borrow(t, &prm.ty)).and_then(fixed_key)
            .and_then(|f| f.fixed_parts().map(|(_, n)| n)) {
            // P7-1 B: a [T; N] borrowed as a read-only [T] for the call: its address and the constant length
            let p = self.fixed_ptr(x)?;
            args.push(format!("ptr {}", p));
            args.push(format!("i64 {}", n));
            return Ok(());
        }
        if prm.ty == STR && matches!(expr_ty(x).as_deref(), Some("string" | "boxed_str")) {
            // SD-LANG 1 (R-6d-3b): a String place lent to a Pruv `str` parameter passes its { data, len }, no copy
            let v = self.ev(x, false)?;
            let (data, len) = self.string_bytes(v)?;
            args.push(format!("ptr {}", data));
            args.push(format!("i64 {}", len));
            return Ok(());
        }
        let v = self.ev(x, false)?;
        // LG-28 (R-6e-17): a borrowed `Vec<i64>` / `Vec<bool>` passed to a `[i64]` / `[bool]` parameter lends its
        // data pointer and length (the `{ data, len, cap }` header's first two fields), the slice parameter's pair
        if v.k == Kind::Agg && v.ty.as_deref().is_some_and(|t| crate::gtype::key_is_vec_slice_arg(t, &prm.ty)) {
            let data = self.op(format!("extractvalue {} {}, 0", ARR, v.a))?;
            let len = self.op(format!("extractvalue {} {}, 1", ARR, v.a))?;
            args.push(format!("ptr {}", data));
            args.push(format!("i64 {}", len));
            return Ok(());
        }
        match v.k {
            Kind::Coll => args.push(format!("ptr {}", v.a)), // G6 A3: opaque handle
            Kind::Arr => {
                args.push(format!("ptr {}", v.a));
                args.push(format!("i64 {}", v.b));
            }
            Kind::Opt => {
                let g = self.agg(&v)?;
                args.push(format!("{} {}", OPT, g));
            }
            Kind::Agg => {
                let ty = need_ty(&v.ty)?;
                args.push(format!("{} {}", lty(ty), v.a));
            }
            k => args.push(format!("{} {}", k.name(), v.a)),
        }
        Ok(())
    }

    fn view_ptr(&mut self, e: &Expr) -> R<String> {
        if let Expr::Var(x) = e {
            return match self.lookup(&x.name)? {
                Bind::Slot(s) => Ok(s.a),
                Bind::Ssa(v) => self.spill(&v),
            };
        }
        let v = self.ev(e, false)?;
        self.spill(&v)
    }

    /// Address of a mutable place in caller storage.
    /// R-6g9-12: read the value at an inout place (a local / inout slot, or a field path in its storage form)
    fn mem_read(&mut self, place: &Expr) -> R<V> {
        if let Expr::Var(x) = place {
            if let Bind::Slot(s) = self.lookup(&x.name)? {
                return self.load(&s);
            }
        }
        let ty = need_ty(expr_ty(place))?.to_string();
        let p = self.inout_place_ptr(place)?;
        let raw = self.op(format!("load {}, ptr {}", st(&ty, false), p))?;
        self.unpack(&raw, &ty, false)
    }

    fn mem_write(&mut self, place: &Expr, v: &V) -> R<()> {
        if let Expr::Var(x) = place {
            if let Bind::Slot(s) = self.lookup(&x.name)? {
                return self.store(&s, v);
            }
        }
        let ty = need_ty(expr_ty(place))?.to_string();
        let p = self.inout_place_ptr(place)?;
        let raw = self.pack(v, &ty, false)?;
        self.ins(format!("store {} {}, ptr {}", st(&ty, false), raw, p))
    }

    /// `swap(inout P, inout Q)`: read both, write crossed; `replace(inout P, e)`: read P, evaluate e as an owned
    /// value, write it, and return the old value (an owned result, Rust `std::mem::replace`)
    /// L-gaps 14 (P10-M1): element places of one `Vec<i64>` / `Vec<bool>` shim handle: indexes, then the replace
    /// value, then (unverified) the bounds guards of the Rust `pruv_idx` order, then the shim's `swap` / `replace`.
    fn scalar_vec_view(&mut self, value: V) -> R<V> {
        if !value.ty.as_deref().is_some_and(|t| t == "vec<f64>" || crate::gtype::key_is_scalar_vec(t)) { return Ok(value); }
        let vec = NativeVec::unpack(self, &value.a, false)?;
        let mut view = V::with_b(Kind::Arr, vec.data, vec.len);
        if value.ty.as_deref() == Some("vec<f64>") { view.ty = Some(ARRAY_F64.into()); }
        if value.ty.as_deref() == Some("vec<bool>") { view.ty = Some(ARRAY_BOOL.into()); }
        Ok(view)
    }

    fn bounded_capacity(&mut self, capacity: &str) -> R<String> {
        let exceeds = self.op(format!("icmp ugt i64 {capacity}, {}", 1u64 << 40))?;
        self.op(format!("select i1 {exceeds}, i64 {}, i64 {capacity}", 1u64 << 40))
    }

    fn vec_grow(&mut self, vec: &NativeVec, ptr: &str, elem: &str, lt: &str, failure: Fail, deque: bool) -> R<NativeVec> {
        let header = native_vec_header(deque);
        let (data, len, cap) = (&vec.data, &vec.len, &vec.cap);
        let ready = self.cur.clone();
        let grow = self.label("vgrow");
        let push = self.label("vpush");
        let full = self.op(format!("icmp eq i64 {len}, {cap}"))?;
        self.condbr(&full, &grow, &push)?;
        self.place(&grow);
        let empty = self.op(format!("icmp eq i64 {cap}, 0"))?;
        let double = self.op(format!("mul i64 {cap}, 2"))?;
        let double = self.bounded_capacity(&double)?;
        let ncap = self.op(format!("select i1 {empty}, i64 4, i64 {double}"))?;
        let (size, align) = g9_node_layout(self, lt)?;
        let prod = self.op(format!("call {{ i64, i1 }} @llvm.umul.with.overflow.i64(i64 {ncap}, i64 {size})"))?;
        let bytes = self.op(format!("extractvalue {{ i64, i1 }} {prod}, 0"))?;
        let overflow = self.op(format!("extractvalue {{ i64, i1 }} {prod}, 1"))?;
        self.guard(&overflow, failure, true)?;
        let old = self.op(format!("mul i64 {cap}, {size}"))?;
        let dst = if deque {
            let dst = self.op(format!("call ptr @pruv_node_realloc_v1(ptr null, i64 0, i64 {bytes}, i64 {align})"))?;
            vec.move_into(self, lt, &dst)?;
            let free = self.label("vfreeold");
            let done = self.label("vready");
            self.condbr(&empty, &done, &free)?;
            self.place(&free);
            self.ins(format!("call void @pruv_node_free_v1(ptr {data}, i64 {old}, i64 {align})"))?;
            self.br(&done)?;
            self.place(&done);
            let hp = g9_gep(self, header, ptr, 3)?;
            self.ins(format!("store i64 0, ptr {hp}"))?;
            dst
        } else {
            self.op(format!("call ptr @pruv_node_realloc_v1(ptr {data}, i64 {old}, i64 {bytes}, i64 {align})"))?
        };
        if self.m.track_handoffs && (vec_scalar(elem) || elem == "u8" || self.m.record_handoffs.contains(elem)) {
            self.ins(format!("call void @pruv_handoff_update(ptr {data}, ptr {dst}, i64 {bytes})"))?;
        }
        let grown = self.cur.clone();
        self.ins(format!("store ptr {dst}, ptr {ptr}"))?;
        let cp = g9_gep(self, header, ptr, 2)?;
        self.ins(format!("store i64 {ncap}, ptr {cp}"))?;
        self.br(&push)?;
        self.place(&push);
        let data = self.op(format!("phi ptr [ {data}, %{ready} ], [ {dst}, %{grown} ]"))?;
        let (head, cap) = if let Some(head) = &vec.head {
            let head = self.op(format!("phi i64 [ {head}, %{ready} ], [ 0, %{grown} ]"))?;
            let cap = self.op(format!("phi i64 [ {cap}, %{ready} ], [ {ncap}, %{grown} ]"))?;
            (Some(head), cap)
        } else { (None, cap.clone()) };
        Ok(NativeVec { data, cap, len: len.clone(), head })
    }

    fn vec_slot_owner(&self, value: &V) -> bool {
        matches!(value.k, Kind::Coll | Kind::Arr)
            || value.k == Kind::Agg && value.ty.as_deref().is_some_and(|ty| self.owned_field(ty) || self.ext_option(ty))
    }

    fn vec_slot_result(&mut self, value: V, owned: bool) -> R<V> {
        let owned = owned || !self.vec_slot_owner(&value);
        self.fresh(value, owned)
    }

    fn vec_slot_guard(&mut self, vec: &NativeVec, index: &str) -> R<()> {
        if !self.verified {
            let ok = self.op(format!("icmp ult i64 {index}, {}", vec.len))?;
            self.guard(&ok, Fail::Oob(index.into(), vec.len.clone()), false)?;
        }
        Ok(())
    }

    fn vec_slot_load(&mut self, elem: &str, lt: &str, ptr: &str) -> R<V> {
        let raw = self.op(format!("load {lt}, ptr {ptr}"))?;
        if elem == "bool" {
            Ok(V::new(Kind::I1, self.op(format!("icmp ne i8 {raw}, 0"))?))
        } else {
            self.unpack(&raw, elem, false)
        }
    }

    fn vec_slot_value(&mut self, elem: &str, value: &V) -> R<String> {
        if elem == "bool" {
            self.op(format!("zext i1 {} to i8", value.a))
        } else {
            self.pack(value, elem, false)
        }
    }

    fn vec_set_len(&mut self, elem: &str, ptr: &str, data: &str, len: &str) -> R<()> {
        let lp = g9_gep(self, ARR, ptr, 1)?;
        self.ins(format!("store i64 {len}, ptr {lp}"))?;
        if self.m.record_handoffs.contains(elem) {
            self.ins(format!("call void @pruv_record_length(ptr {data}, i64 {len})"))?;
        }
        Ok(())
    }

    fn vec_shift(&mut self, lt: &str, dst: &str, src: &str, slots: &str) -> R<()> {
        let (size, _) = g9_node_layout(self, lt)?;
        let bytes = self.op(format!("mul i64 {slots}, {size}"))?;
        self.ins(format!("call void @llvm.memmove.p0.p0.i64(ptr {dst}, ptr {src}, i64 {bytes}, i1 false)"))
    }

    /// A consuming iterator predicate borrows the backing storage and stops at the first
    /// decisive callback. No iterator object or temporary sequence needs storage.
    fn iter_predicate(&mut self, e: &Call) -> R<V> {
        let [receiver, Expr::Call(closure)] = e.args.as_slice() else {
            return Err("invalid iterator predicate".into());
        };
        let callback = *self.funcs.get(closure.name.as_str()).ok_or("missing iterator predicate")?;
        let elem = callback.params.last().ok_or("missing iterator element")?.ty.as_str();
        let shape = expr_ty(receiver).as_deref().ok_or("missing receiver type")?;
        let (data, len, lt, signed) = if let Some(f) = fixed_key(shape) {
            let (item, len) = f.fixed_parts().ok_or("invalid fixed array")?;
            (self.fixed_ptr(receiver)?, len.to_string(), fixed_elem_ir(item), crate::intwidth::of(&item.name).is_some_and(|w| w.signed))
        } else {
            let value = self.ev(receiver, false)?;
            if let Some(item) = native_vec_elem(shape) {
                let vec = NativeVec::unpack(self, &value.a, false)?;
                let lt = if item == "bool" { "i8".into() } else { lty(item) };
                (vec.data, vec.len, lt, crate::intwidth::of(item).is_some_and(|w| w.signed))
            } else {
                let lt = elem_ir(&value).to_string();
                let signed = shape == "array" && buffer_layout(&value).starts_with('i');
                (value.a, value.b, lt, signed)
            }
        };
        let mut args = Vec::new();
        for (p, capture) in callback.params.iter().zip(&closure.args) {
            self.read_call_arg(p, capture, &mut args)?;
        }
        let entry = self.cur.clone();
        let check = self.label("itercheck");
        let body = self.label("iteritem");
        let advance = self.label("iternext");
        let done = self.label("iterdone");
        let next = self.tmp();
        self.br(&check)?;
        self.place(&check);
        let i = self.op(format!("phi i64 [0, %{entry}], [{next}, %{advance}]"))?;
        let more = self.op(format!("icmp ult i64 {i}, {len}"))?;
        self.condbr(&more, &body, &done)?;
        self.place(&body);
        let ptr = self.op(format!("getelementptr inbounds {lt}, ptr {data}, i64 {i}"))?;
        if elem == "str" {
            let header = self.op(format!("load {lt}, ptr {ptr}"))?;
            let text = self.op(format!("extractvalue {lt} {header}, 0"))?;
            let bytes = self.op(format!("extractvalue {lt} {header}, 1"))?;
            args.push(format!("ptr {text}"));
            args.push(format!("i64 {bytes}"));
        } else if elem == "bool" {
            let b = self.bool_byte_load(&ptr)?;
            args.push(format!("i1 {b}"));
        } else {
            let raw = self.op(format!("load {lt}, ptr {ptr}"))?;
            let target = lty(elem);
            let value = if lt == target { raw } else {
                self.op(format!("{} {lt} {raw} to {target}", if signed { "sext" } else { "zext" }))?
            };
            args.push(format!("{target} {value}"));
        }
        if self.cost { self.cost_call(&callback.name, &args)?; }
        let entry_needed = !self.verified && (!self.m.explicit || !callback.requires.is_empty());
        let symbol = format!("{}__pruv_{}", mangle(&callback.name), if entry_needed { "entry" } else { "body" });
        let matched = self.op(format!("call i1 @{symbol}({})", args.join(", ")))?;
        let tested = self.cur.clone();
        let all = e.name == "pruv_iter_all";
        if all { self.condbr(&matched, &advance, &done)?; } else { self.condbr(&matched, &done, &advance)?; }
        self.place(&advance);
        self.ins(format!("{next} = add i64 {i}, 1"))?;
        self.br(&check)?;
        self.place(&done);
        let hit = self.op(format!("phi i1 [false, %{check}], [true, %{tested}]"))?;
        if e.name == "pruv_iter_position" {
            let ty = need_ty(&e.ty)?;
            let tag = self.insert_sum_tag(ty, false, "zeroinitializer", &hit)?;
            let value = self.put(&tag, ty, 1, &V::new(vkind("usize"), i), "usize", false)?;
            return Ok(V::agg(value, ty));
        }
        let result = if all { self.op(format!("xor i1 {hit}, true"))? } else { hit };
        Ok(V::new(Kind::I1, result))
    }

    /// R-6z2-5: unstable sorts use insertion sort through 20 elements and in-place heapsort above.
    /// The stable forms `vec_sort_by` / `vec_sort_by_key` implement Rust's `sort_by` /
    /// `sort_by_key` monomorphised for this element layout. Up to 20 elements: insertion sort, no scratch (as Rust's
    /// driftsort). Longer: insertion sort of 16-element runs, then bottom-up merge passes that alternate between the
    /// Vec and one scratch buffer of `len` slots (a 4 KiB stack buffer when it fits, else one heap block freed at the
    /// end; Rust's driftsort also takes `len` scratch slots below 8 MB), copying a pair whose runs are already in order
    /// (PERFDEBT-2: the old in-place merge through `len / 2` slots ran one serial compare chain per element and pass;
    /// see sort_merge for the two-ended merge). Elements move bitwise (no clone, no per-element allocation);
    /// every compare is a direct call of the named callback with borrowed elements (`cmp(a, b) < 0`, or
    /// `key(a) < key(b)` with both keys computed per compare, as Rust's `sort_by_key`), and ties keep their order.
    fn vec_sort(&mut self, e: &Call, elem: &str) -> R<V> {
        let (place, callback, captures) = match e.args.as_slice() {
            [Expr::InoutArg(place), Expr::Var(callback)] => (place, &callback.name, &[][..]),
            // GAPFIX-32: a lifted comparator closure with its read captures
            [Expr::InoutArg(place), Expr::Call(lit)] => (place, &lit.name, lit.args.as_slice()),
            _ => return Err("invalid comparator sort arguments".into()),
        };
        let funcs = self.funcs;
        let f = *funcs.get(callback.as_str()).ok_or_else(|| format!("llvmgen: unknown sort callback {callback}"))?;
        // the captures are lowered once, as read arguments of the callback (its first parameters), and passed
        // in front of the elements to every compare
        let mut extra = Vec::new();
        for (prm, x) in f.params.iter().zip(captures) {
            self.read_call_arg(prm, x, &mut extra)?;
        }
        let lt = if elem == "bool" { "i8".to_string() } else { lty(elem) };
        let ptr = self.inout_place_ptr(&place.expr)?;
        let header = self.op(format!("load {ARR}, ptr {ptr}"))?;
        let vec = NativeVec::unpack(self, &header, false)?;
        let (data, n) = (vec.data, vec.len);
        let (size, align) = g9_node_layout(self, &lt)?;
        let hold = self.g6_out(&lt);
        // the heap scratch is released through pruv_free_v2, declared in DECLS_U8
        self.m.g6_v2 = true;
        let s = SortCb { f, keyed: e.name.ends_with("_by_key"), elem: elem.to_string(), lt, size: size.clone(), hold, extra, caps: captures.len() };
        let small = self.op(format!("icmp ule i64 {n}, 20"))?;
        let short = self.label("sortshort");
        let long = self.label("sortlong");
        let done = self.label("sortdone");
        self.condbr(&small, &short, &long)?;
        self.place(&short);
        self.sort_insertion(&s, &data, "0", &n)?;
        self.br(&done)?;
        self.place(&long);
        if e.name.starts_with("vec_sort_unstable_") {
            // Build a max heap from the last parent upwards. Then put each
            // maximum at the end and restore the heap on the shorter prefix.
            let half = self.op(format!("lshr i64 {n}, 1"))?;
            let limit = self.op(format!("add i64 {half}, 1"))?;
            g9_range_each(self, "1", &limit, &mut |g, i| {
                let root = g.op(format!("sub i64 {half}, {i}"))?;
                let slot = g.sort_at(&s, &data, &root)?;
                g.sort_move(&s, &s.hold, &slot)?;
                g.sort_sift(&s, &data, &root, &n)
            })?;
            g9_range_each(self, "1", &n, &mut |g, i| {
                let end = g.op(format!("sub i64 {n}, {i}"))?;
                let slot = g.sort_at(&s, &data, &end)?;
                g.sort_move(&s, &s.hold, &slot)?;
                g.sort_move(&s, &slot, &data)?;
                g.sort_sift(&s, &data, "0", &end)
            })?;
            self.br(&done)?;
            self.place(&done);
            return Ok(V::unit());
        }
        let bytes = self.op(format!("mul i64 {n}, {size}"))?;
        let heap = self.op(format!("icmp ugt i64 {bytes}, 4096"))?;
        let stack = self.tmp();
        self.allocas.push(format!("{stack} = alloca [4096 x i8], align 16"));
        let on_heap = self.label("sortheap");
        let scratch = self.label("sortscratch");
        let from = self.cur.clone();
        self.condbr(&heap, &on_heap, &scratch)?;
        self.place(&on_heap);
        let block = self.op(format!("call ptr @pruv_raw_alloc_v3(i64 {n}, i64 {size}, i64 {align})"))?;
        self.br(&scratch)?;
        self.place(&scratch);
        let buf = self.op(format!("phi ptr [ {block}, %{on_heap} ], [ {stack}, %{from} ]"))?;
        // 16-element runs
        let runs = self.op(format!("add i64 {n}, 15"))?;
        let runs = self.op(format!("lshr i64 {runs}, 4"))?;
        g9_range_each(self, "0", &runs, &mut |g, c| {
            let lo = g.op(format!("shl i64 {c}, 4"))?;
            let end = g.op(format!("add i64 {lo}, 16"))?;
            let cut = g.op(format!("icmp ult i64 {end}, {n}"))?;
            let hi = g.op(format!("select i1 {cut}, i64 {end}, i64 {n}"))?;
            g.sort_insertion(&s, &data, &lo, &hi)
        })?;
        // merge passes (width 16, 32, ... while width < n) from `src` into `dst`, then the two swap
        let (width, src, dst) = (self.g6_out("i64"), self.g6_out("ptr"), self.g6_out("ptr"));
        self.ins(format!("store i64 16, ptr {width}"))?;
        self.ins(format!("store ptr {data}, ptr {src}"))?;
        self.ins(format!("store ptr {buf}, ptr {dst}"))?;
        let pass = self.label("sortpass");
        let merges = self.label("sortmerges");
        let merged = self.label("sortmerged");
        self.br(&pass)?;
        self.place(&pass);
        let w = self.op(format!("load i64, ptr {width}"))?;
        let more = self.op(format!("icmp ult i64 {w}, {n}"))?;
        self.condbr(&more, &merges, &merged)?;
        self.place(&merges);
        let from_p = self.op(format!("load ptr, ptr {src}"))?;
        let to_p = self.op(format!("load ptr, ptr {dst}"))?;
        let two = self.op(format!("shl i64 {w}, 1"))?;
        // every run pair, the last one possibly short or alone: ceil(n / 2w)
        let pairs = self.op(format!("add i64 {n}, {two}"))?;
        let pairs = self.op(format!("sub i64 {pairs}, 1"))?;
        let pairs = self.op(format!("udiv i64 {pairs}, {two}"))?;
        g9_range_each(self, "0", &pairs, &mut |g, k| {
            let lo = g.op(format!("mul i64 {k}, {two}"))?;
            let mid = g.op(format!("add i64 {lo}, {w}"))?;
            let cut = g.op(format!("icmp ult i64 {mid}, {n}"))?;
            let mid = g.op(format!("select i1 {cut}, i64 {mid}, i64 {n}"))?;
            let end = g.op(format!("add i64 {lo}, {two}"))?;
            let cut = g.op(format!("icmp ult i64 {end}, {n}"))?;
            let hi = g.op(format!("select i1 {cut}, i64 {end}, i64 {n}"))?;
            g.sort_merge(&s, &from_p, &to_p, &lo, &mid, &hi)
        })?;
        self.ins(format!("store i64 {two}, ptr {width}"))?;
        self.ins(format!("store ptr {to_p}, ptr {src}"))?;
        self.ins(format!("store ptr {from_p}, ptr {dst}"))?;
        self.br(&pass)?;
        self.place(&merged);
        let last = self.op(format!("load ptr, ptr {src}"))?;
        let moved = self.op(format!("icmp ne ptr {last}, {data}"))?;
        let back = self.label("sortback");
        let release_test = self.label("sortrelease");
        self.condbr(&moved, &back, &release_test)?;
        self.place(&back);
        self.sort_copy(&s, &data, &last, &n)?;
        self.br(&release_test)?;
        self.place(&release_test);
        let release = self.label("sortfree");
        self.condbr(&heap, &release, &done)?;
        self.place(&release);
        self.ins(format!("call void @pruv_free_v2(ptr {buf}, i64 {n}, i64 {size}, i64 {align})"))?;
        self.br(&done)?;
        self.place(&done);
        Ok(V::unit())
    }

    /// The callback's result for borrowed elements at these slot addresses (the argument passing of a user call:
    /// an extended element by address, a scalar or plain aggregate by value).
    fn sort_callback(&mut self, s: &SortCb, slots: &[&str]) -> R<String> {
        let mut args = s.extra.clone();
        for (p, slot) in s.f.params[s.caps..].iter().zip(slots) {
            if s.elem == VIEW_ELEM {
                let view = self.op(format!("load {ARR}, ptr {slot}"))?;
                args.push(format!("ptr {}", self.op(format!("extractvalue {ARR} {view}, 0"))?));
                args.push(format!("i64 {}", self.op(format!("extractvalue {ARR} {view}, 1"))?));
                continue;
            }
            if s.elem == RECORD_REF {
                let ptr = self.op(format!("load ptr, ptr {slot}"))?;
                if self.is_ext(&p.ty) {
                    args.push(format!("ptr {ptr}"));
                } else {
                    let lt = lty(&p.ty);
                    args.push(format!("{lt} {}", self.op(format!("load {lt}, ptr {ptr}"))?));
                }
                continue;
            }
            if self.is_ext(&p.ty) {
                args.push(format!("ptr {slot}"));
                continue;
            }
            let raw = self.op(format!("load {}, ptr {slot}", s.lt))?;
            if s.elem == "bool" {
                let b = self.op(format!("icmp ne i8 {raw}, 0"))?;
                args.push(format!("i1 {b}"));
            } else if g6_scalar(&s.elem) || s.elem == "f64" || crate::intwidth::of(&s.elem).is_some() {
                args.push(format!("{} {raw}", vkind(&s.elem).name()));
            } else {
                args.push(format!("{} {raw}", s.lt));
            }
        }
        if self.cost { self.cost_call(&s.f.name, &args)?; }
        let callee = if self.m.explicit {
            format!("@{}__pruv_{}", mangle(&s.f.name), if !self.verified && !s.f.requires.is_empty() { "entry" } else { "body" })
        } else {
            format!("@{}__pruv_{}", mangle(&s.f.name), if self.verified { "body" } else { "entry" })
        };
        self.op(format!("call i64 {callee}({})", args.join(", ")))
    }

    /// `elem(a) < elem(b)` under the sort's strict order.
    fn sort_less(&mut self, s: &SortCb, a: &str, b: &str) -> R<String> {
        if s.keyed {
            let ka = self.sort_callback(s, &[a])?;
            let kb = self.sort_callback(s, &[b])?;
            return self.op(format!("icmp slt i64 {ka}, {kb}"));
        }
        let r = self.sort_callback(s, &[a, b])?;
        self.op(format!("icmp slt i64 {r}, 0"))
    }

    fn sort_at(&mut self, s: &SortCb, base: &str, i: &str) -> R<String> {
        self.op(format!("getelementptr inbounds {}, ptr {base}, i64 {i}", s.lt))
    }

    fn sort_move(&mut self, s: &SortCb, dst: &str, src: &str) -> R<()> {
        let x = self.op(format!("load {}, ptr {src}", s.lt))?;
        self.ins(format!("store {} {x}, ptr {dst}", s.lt))
    }

    fn sort_copy(&mut self, s: &SortCb, dst: &str, src: &str, count: &str) -> R<()> {
        let bytes = self.op(format!("mul i64 {count}, {}", s.size))?;
        self.ins(format!("call void @llvm.memcpy.p0.p0.i64(ptr {dst}, ptr {src}, i64 {bytes}, i1 false)"))
    }

    /// Fill the hole at root with the held element, promoting the larger
    /// child until the heap order holds. Only one slot lives outside the Vec.
    fn sort_sift(&mut self, s: &SortCb, data: &str, root: &str, end: &str) -> R<()> {
        let entry = self.cur.clone();
        let head = self.label("sift");
        let children = self.label("children");
        let both = self.label("both");
        let compare = self.label("compare");
        let promote = self.label("promote");
        let finish = self.label("finish");
        let next = self.tmp();
        self.br(&head)?;
        self.place(&head);
        let i = self.op(format!("phi i64 [{root}, %{entry}], [{next}, %{promote}]"))?;
        let hole = self.sort_at(s, data, &i)?;
        let twice = self.op(format!("shl i64 {i}, 1"))?;
        let left = self.op(format!("add i64 {twice}, 1"))?;
        let parent = self.op(format!("icmp ult i64 {left}, {end}"))?;
        self.condbr(&parent, &children, &finish)?;
        self.place(&children);
        let right = self.op(format!("add i64 {left}, 1"))?;
        let pair = self.op(format!("icmp ult i64 {right}, {end}"))?;
        self.condbr(&pair, &both, &compare)?;
        self.place(&both);
        let a = self.sort_at(s, data, &left)?;
        let b = self.sort_at(s, data, &right)?;
        let less = self.sort_less(s, &a, &b)?;
        let larger = self.op(format!("select i1 {less}, i64 {right}, i64 {left}"))?;
        let from = self.cur.clone();
        self.br(&compare)?;
        self.place(&compare);
        self.ins(format!("{next} = phi i64 [{left}, %{children}], [{larger}, %{from}]"))?;
        let child = self.sort_at(s, data, &next)?;
        let less = self.sort_less(s, &s.hold, &child)?;
        self.condbr(&less, &promote, &finish)?;
        self.place(&promote);
        self.sort_move(s, &hole, &child)?;
        self.br(&head)?;
        self.place(&finish);
        self.sort_move(s, &hole, &s.hold)
    }

    /// Stable insertion sort of `data[lo..hi]`: each element moves left past the strictly greater ones.
    fn sort_insertion(&mut self, s: &SortCb, data: &str, lo: &str, hi: &str) -> R<()> {
        let from = self.op(format!("add i64 {lo}, 1"))?;
        let j = self.g6_out("i64");
        g9_range_each(self, &from, hi, &mut |g, i| {
            let at = g.sort_at(s, data, i)?;
            let before = g.op(format!("sub i64 {i}, 1"))?;
            let prev = g.sort_at(s, data, &before)?;
            let out = g.sort_less(s, &at, &prev)?;
            let shift = g.label("isshift");
            let next = g.label("isnext");
            g.condbr(&out, &shift, &next)?;
            g.place(&shift);
            g.sort_move(s, &s.hold, &at)?;
            g.sort_move(s, &at, &prev)?;
            g.ins(format!("store i64 {before}, ptr {j}"))?;
            let head = g.label("ishead");
            let test = g.label("istest");
            let step = g.label("isstep");
            let put = g.label("isput");
            g.br(&head)?;
            g.place(&head);
            let k = g.op(format!("load i64, ptr {j}"))?;
            let room = g.op(format!("icmp ugt i64 {k}, {lo}"))?;
            g.condbr(&room, &test, &put)?;
            g.place(&test);
            let left = g.op(format!("sub i64 {k}, 1"))?;
            let lp = g.sort_at(s, data, &left)?;
            let less = g.sort_less(s, &s.hold, &lp)?;
            g.condbr(&less, &step, &put)?;
            g.place(&step);
            let kp = g.sort_at(s, data, &k)?;
            g.sort_move(s, &kp, &lp)?;
            g.ins(format!("store i64 {left}, ptr {j}"))?;
            g.br(&head)?;
            g.place(&put);
            let k = g.op(format!("load i64, ptr {j}"))?;
            let kp = g.sort_at(s, data, &k)?;
            g.sort_move(s, &kp, &s.hold)?;
            g.br(&next)?;
            g.place(&next);
            Ok(())
        })
    }

    /// Stable merge of the sorted runs `src[lo..mid]` and `src[mid..hi]` into `dst[lo..hi]` (`src` is not written).
    /// Runs already in order (or a lone run) are copied. Two runs of equal length merge from both ends at once, as
    /// Rust's `bidirectional_merge` (two independent compare chains per step): the front takes the left element on a
    /// tie, the back the right one. Equal lengths keep every read inside `src[lo..hi]` even when the callback is not a
    /// consistent order; if the two ends then do not meet exactly, the forward merge redoes the pair from `src`, so the
    /// result is always a permutation (Rust panics there instead, GAPFIX5-T1). Other pairs use the forward merge.
    fn sort_merge(&mut self, s: &SortCb, src: &str, dst: &str, lo: &str, mid: &str, hi: &str) -> R<()> {
        let copy = self.label("mcopy");
        let test = self.label("mtest");
        let work = self.label("mwork");
        let done = self.label("mdone");
        let alone = self.op(format!("icmp eq i64 {mid}, {hi}"))?;
        self.condbr(&alone, &copy, &test)?;
        self.place(&test);
        let pm = self.sort_at(s, src, mid)?;
        let before = self.op(format!("sub i64 {mid}, 1"))?;
        let pb = self.sort_at(s, src, &before)?;
        let need = self.sort_less(s, &pm, &pb)?;
        self.condbr(&need, &work, &copy)?;
        self.place(&copy);
        let len = self.op(format!("sub i64 {hi}, {lo}"))?;
        let from = self.sort_at(s, src, lo)?;
        let to = self.sort_at(s, dst, lo)?;
        self.sort_copy(s, &to, &from, &len)?;
        self.br(&done)?;
        self.place(&work);
        let ll = self.op(format!("sub i64 {mid}, {lo}"))?;
        let rl = self.op(format!("sub i64 {hi}, {mid}"))?;
        let even = self.op(format!("icmp eq i64 {ll}, {rl}"))?;
        let both = self.label("mboth");
        let forward = self.label("mfwd");
        self.condbr(&even, &both, &forward)?;
        // both ends: ll steps, each writes dst[df] (front) and dst[db] (back)
        self.place(&both);
        let (lf, rf, lb, rb) = (self.g6_out("i64"), self.g6_out("i64"), self.g6_out("i64"), self.g6_out("i64"));
        self.ins(format!("store i64 {lo}, ptr {lf}"))?;
        self.ins(format!("store i64 {mid}, ptr {rf}"))?;
        self.ins(format!("store i64 {before}, ptr {lb}"))?;
        let last = self.op(format!("sub i64 {hi}, 1"))?;
        self.ins(format!("store i64 {last}, ptr {rb}"))?;
        let met = self.label("mmet");
        g9_range_each(self, "0", &ll, &mut |g, t| {
            let i = g.op(format!("load i64, ptr {lf}"))?;
            let j = g.op(format!("load i64, ptr {rf}"))?;
            let pi = g.sort_at(s, src, &i)?;
            let pj = g.sort_at(s, src, &j)?;
            let right = g.sort_less(s, &pj, &pi)?;
            let df = g.op(format!("add i64 {lo}, {t}"))?;
            let pd = g.sort_at(s, dst, &df)?;
            let from = g.op(format!("select i1 {right}, ptr {pj}, ptr {pi}"))?;
            g.sort_move(s, &pd, &from)?;
            let r = g.op(format!("zext i1 {right} to i64"))?;
            let j2 = g.op(format!("add i64 {j}, {r}"))?;
            let l = g.op(format!("xor i64 {r}, 1"))?;
            let i2 = g.op(format!("add i64 {i}, {l}"))?;
            g.ins(format!("store i64 {i2}, ptr {lf}"))?;
            g.ins(format!("store i64 {j2}, ptr {rf}"))?;
            let i = g.op(format!("load i64, ptr {lb}"))?;
            let j = g.op(format!("load i64, ptr {rb}"))?;
            let pi = g.sort_at(s, src, &i)?;
            let pj = g.sort_at(s, src, &j)?;
            // the left element goes last only when the right one is strictly less
            let left_last = g.sort_less(s, &pj, &pi)?;
            let db = g.op(format!("sub i64 {last}, {t}"))?;
            let pd = g.sort_at(s, dst, &db)?;
            let from = g.op(format!("select i1 {left_last}, ptr {pi}, ptr {pj}"))?;
            g.sort_move(s, &pd, &from)?;
            let r = g.op(format!("zext i1 {left_last} to i64"))?;
            let i2 = g.op(format!("sub i64 {i}, {r}"))?;
            let l = g.op(format!("xor i64 {r}, 1"))?;
            let j2 = g.op(format!("sub i64 {j}, {l}"))?;
            g.ins(format!("store i64 {i2}, ptr {lb}"))?;
            g.ins(format!("store i64 {j2}, ptr {rb}"))
        })?;
        // a consistent order leaves lf == lb + 1 and rf == rb + 1
        let i = self.op(format!("load i64, ptr {lf}"))?;
        let j = self.op(format!("load i64, ptr {rf}"))?;
        let ib = self.op(format!("load i64, ptr {lb}"))?;
        let jb = self.op(format!("load i64, ptr {rb}"))?;
        let ib = self.op(format!("add i64 {ib}, 1"))?;
        let jb = self.op(format!("add i64 {jb}, 1"))?;
        let a = self.op(format!("icmp eq i64 {i}, {ib}"))?;
        let b = self.op(format!("icmp eq i64 {j}, {jb}"))?;
        let ok = self.op(format!("and i1 {a}, {b}"))?;
        self.condbr(&ok, &met, &forward)?;
        self.place(&met);
        self.br(&done)?;
        // forward: dst[k..] takes the smaller head of src[i..mid] / src[j..hi], the left one on a tie
        self.place(&forward);
        let (ic, jc, kc) = (self.g6_out("i64"), self.g6_out("i64"), self.g6_out("i64"));
        self.ins(format!("store i64 {lo}, ptr {ic}"))?;
        self.ins(format!("store i64 {mid}, ptr {jc}"))?;
        self.ins(format!("store i64 {lo}, ptr {kc}"))?;
        let head = self.label("mfhead");
        let body = self.label("mfbody");
        let tail = self.label("mftail");
        self.br(&head)?;
        self.place(&head);
        let i = self.op(format!("load i64, ptr {ic}"))?;
        let j = self.op(format!("load i64, ptr {jc}"))?;
        let a = self.op(format!("icmp ult i64 {i}, {mid}"))?;
        let b = self.op(format!("icmp ult i64 {j}, {hi}"))?;
        let go = self.op(format!("and i1 {a}, {b}"))?;
        self.condbr(&go, &body, &tail)?;
        self.place(&body);
        let pj = self.sort_at(s, src, &j)?;
        let pi = self.sort_at(s, src, &i)?;
        let right = self.sort_less(s, &pj, &pi)?;
        let k = self.op(format!("load i64, ptr {kc}"))?;
        let pk = self.sort_at(s, dst, &k)?;
        let from = self.op(format!("select i1 {right}, ptr {pj}, ptr {pi}"))?;
        self.sort_move(s, &pk, &from)?;
        let r = self.op(format!("zext i1 {right} to i64"))?;
        let j2 = self.op(format!("add i64 {j}, {r}"))?;
        let l = self.op(format!("xor i64 {r}, 1"))?;
        let i2 = self.op(format!("add i64 {i}, {l}"))?;
        let k2 = self.op(format!("add i64 {k}, 1"))?;
        self.ins(format!("store i64 {i2}, ptr {ic}"))?;
        self.ins(format!("store i64 {j2}, ptr {jc}"))?;
        self.ins(format!("store i64 {k2}, ptr {kc}"))?;
        self.br(&head)?;
        self.place(&tail);
        // one run is used up: copy the rest of the other (one of the two counts is 0)
        let i = self.op(format!("load i64, ptr {ic}"))?;
        let j = self.op(format!("load i64, ptr {jc}"))?;
        let k = self.op(format!("load i64, ptr {kc}"))?;
        let left = self.op(format!("sub i64 {mid}, {i}"))?;
        let pk = self.sort_at(s, dst, &k)?;
        let pi = self.sort_at(s, src, &i)?;
        self.sort_copy(s, &pk, &pi, &left)?;
        let k2 = self.op(format!("add i64 {k}, {left}"))?;
        let rest = self.op(format!("sub i64 {hi}, {j}"))?;
        let pk = self.sort_at(s, dst, &k2)?;
        let pj = self.sort_at(s, src, &j)?;
        self.sort_copy(s, &pk, &pj, &rest)?;
        self.br(&done)?;
        self.place(&done);
        Ok(())
    }

    fn mem_call(&mut self, e: &Call, owned: bool) -> R<V> {
        let place = |i: usize| -> R<&Expr> {
            match e.args.get(i) {
                Some(Expr::InoutArg(x)) => Ok(&*x.expr),
                _ => Err(format!("llvmgen: {} expects an inout place", e.name)),
            }
        };
        let p = place(0)?;
        if let Expr::Index(px) = p {
            // L-gaps 8 (P10-M1): element places of one array (the checker keeps the indexes pure and free of the
            // array). Indexes first, then the replace value, then the bounds guards (the Rust order of
            // `pruv_idx` / `pruv_get_*` / `pruv_set_*`), then the raw element moves.
            if let Some(elem) = expr_ty(&px.array).as_deref().and_then(native_vec_elem).map(str::to_owned) {
                let lt = if elem == "bool" { "i8".into() } else { lty(&elem) };
                let i = self.ev(&px.index, false)?;
                let i = self.index_word(i)?.a;
                let a = self.mem_read(&px.array)?;
                let vec = NativeVec::unpack(self, &a.a, false)?;
                if e.name == "swap" {
                    let Expr::Index(qx) = place(1)? else { return Err("expected a second element place".into()) };
                    let j = self.ev(&qx.index, false)?;
                    let j = self.index_word(j)?.a;
                    self.vec_slot_guard(&vec, &i)?;
                    self.vec_slot_guard(&vec, &j)?;
                    if !self.verified {
                        let distinct = self.op(format!("icmp ne i64 {i}, {j}"))?;
                        self.guard(&distinct, Fail::RequiresFreed("swap".into(), "i != j".into()), false)?;
                    }
                    let gi = vec.slot(self, &lt, &i)?;
                    let gj = vec.slot(self, &lt, &j)?;
                    let xi = self.op(format!("load {lt}, ptr {gi}"))?;
                    let xj = self.op(format!("load {lt}, ptr {gj}"))?;
                    self.ins(format!("store {lt} {xj}, ptr {gi}"))?;
                    self.ins(format!("store {lt} {xi}, ptr {gj}"))?;
                    return Ok(V::unit());
                }
                let new = self.ev(arg(&e.args, 1)?, true)?;
                let pending = self.temps.last().map_or(0, Vec::len);
                if self.vec_slot_owner(&new) {
                    self.temps.last_mut().unwrap().push(new.clone());
                }
                self.vec_slot_guard(&vec, &i)?;
                let slot = vec.slot(self, &lt, &i)?;
                let old = self.vec_slot_load(&elem, &lt, &slot)?;
                let raw = self.vec_slot_value(&elem, &new)?;
                self.ins(format!("store {lt} {raw}, ptr {slot}"))?;
                self.temps.last_mut().unwrap().truncate(pending);
                return self.vec_slot_result(old, owned);
            }
            let a = self.ev(&px.array, false)?;
            let i = self.ev(&px.index, false)?;
            let a = self.scalar_vec_view(a)?;
            if e.name == "swap" {
                let Expr::Index(qx) = place(1)? else { return Err("llvmgen: swap expects two element places".into()) };
                let j = self.ev(&qx.index, false)?;
                let gi = self.index_ptr(&a, &i)?;
                let gj = self.index_ptr(&a, &j)?;
                let t = if buffer_layout(&a) != "i64" {
                    elem_ir(&a).to_string()
                } else if a.ty.as_deref() == Some(ARRAY_BOOL) || is_u8_ty(&a.ty) {
                    "i8".to_string()
                } else {
                    "i64".to_string()
                };
                let xi = self.op(format!("load {t}, ptr {gi}"))?;
                let xj = self.op(format!("load {t}, ptr {gj}"))?;
                self.ins(format!("store {t} {xj}, ptr {gi}"))?;
                self.ins(format!("store {t} {xi}, ptr {gj}"))?;
                return Ok(V::unit());
            }
            let v = self.ev(arg(&e.args, 1)?, false)?;
            let g = self.index_ptr(&a, &i)?;
            let old = if a.ty.as_deref() == Some(ARRAY_F64) {
                V::new(Kind::F64, self.op(format!("load double, ptr {g}"))?)
            } else if a.ty.as_deref() == Some(ARRAY_BOOL) {
                V::new(Kind::I1, self.bool_byte_load(&g)?)
            } else if buffer_layout(&a) != "i64" {
                V::new(Kind::I64, self.narrow_load(&a, &g, "i64")?)
            } else if is_u8_ty(&a.ty) {
                let x8 = self.op(format!("load i8, ptr {}", g))?;
                V::new(Kind::I64, self.op(format!("zext i8 {} to i64", x8))?)
            } else {
                V::new(Kind::I64, self.op(format!("load i64, ptr {}", g))?)
            };
            if a.ty.as_deref() == Some(ARRAY_F64) {
                self.ins(format!("store double {}, ptr {g}", v.a))?;
            } else if buffer_layout(&a) != "i64" {
                self.guard_buffer_elem(a.ty.as_deref(), &v.a)?;
                let ty = elem_ir(&a);
                let z = self.op(format!("trunc i64 {} to {}", v.a, ty))?;
                self.ins(format!("store {} {}, ptr {}", ty, z, g))?;
            } else if a.ty.as_deref() == Some(ARRAY_BOOL) {
                let z = self.op(format!("zext i1 {} to i8", v.a))?;
                self.ins(format!("store i8 {}, ptr {}", z, g))?;
            } else if is_u8_ty(&a.ty) {
                self.guard_buffer_elem(a.ty.as_deref(), &v.a)?;
                let b = self.op(format!("trunc i64 {} to i8", v.a))?;
                self.ins(format!("store i8 {}, ptr {}", b, g))?;
            } else {
                self.ins(format!("store i64 {}, ptr {}", v.a, g))?;
            }
            return Ok(old);
        }
        let mut old = self.mem_read(p)?;
        old.p = None; // the value, not the place's storage (the place is overwritten below)
        if e.name == "swap" {
            let q = place(1)?;
            let other = self.mem_read(q)?;
            self.mem_write(p, &other)?;
            self.mem_write(q, &old)?;
            return Ok(V::unit());
        }
        let new = self.ev(arg(&e.args, 1)?, true)?;
        self.mem_write(p, &new)?;
        self.fresh(old, owned) // a borrowed use drops the old value with the statement's temporaries
    }

    /// GAPFIX14C3-L1: the slot of a variable bound to a bool place that is not an i1 slot (an array element byte, or
    /// a place `if` choosing between a byte and an i1 field), if `e` is one
    fn byte_bool_slot(&mut self, e: &Expr) -> R<Option<Slot>> {
        if let Expr::Var(x) = e {
            if let Bind::Slot(s) = self.lookup(&x.name)? {
                if s.k == Kind::I1 && matches!(s.layout, "i8" | "dyn") {
                    return Ok(Some(s));
                }
            }
        }
        Ok(None)
    }

    fn inout_place_ptr(&mut self, e: &Expr) -> R<String> {
        match e {
            Expr::Var(x) => match self.lookup(&x.name)? {
                // GAPFIX-14c3: an inout bool parameter is an i1 slot; a byte-backed bool element binding is not one
                Bind::Slot(s) if s.k == Kind::I1 && matches!(s.layout, "i8" | "dyn") => Err(e2_diag(x.line, x.col,
                    "forwarding a bool array element place to an inout bool parameter needs the Rust backend")),
                Bind::Slot(s) => Ok(s.a),
                Bind::Ssa(v) if v.k == Kind::Arr => Err(e2_diag(x.line, x.col,
                    "forwarding a fixed-length array place to a resizable inout parameter needs the Rust backend")),
                Bind::Ssa(_) => Err(format!("llvmgen: no mutable storage for {}", x.name)),
            },
            Expr::FieldAccess(x) => {
                let ty = need_ty(expr_ty(&x.base))?;
                let p = self.inout_place_ptr(&x.base)?;
                let i = t_field_index(self.tt, ty, &x.field, None)?;
                let g = g9_gep(self, &lty(ty), &p, i)?;
                if self.fb(ty, None, &x.field) {
                    return self.op(format!("load ptr, ptr {}", g));
                }
                Ok(g)
            }
            _ => Err("llvmgen: expected a mutable place".into()),
        }
    }

    /// The storage a `move d.a` empties: the slot of a record local, or (LB9 R-6g8-4) the payload storage of a struct
    /// binder of a consuming match, which the scrutinee's drop then finds emptied.
    fn field_move_root(&mut self, x: &Move) -> R<Slot> {
        let bound = self.lookup(&x.name)?;
        let Bind::Ssa(v) = &bound else {
            return Ok(bound.val().clone());
        };
        let v = v.clone();
        let base = if let Some(p) = &v.p {
            p.clone() // a boxed payload: the binder views the child node
        } else if let Some(mv) = &v.mv {
            // an inline payload of the owned scrutinee slot
            let (sl, vn, k, _dead) = (**mv).clone();
            g9_field_gep(self, need_ty(&sl.ty)?, &sl.a, Some(&vn), k)?
        } else {
            return Err(e2_diag(x.line, x.col, &format!(
                "moving a field of the match binder {} needs the Rust backend", x.name)));
        };
        Ok(V { k: Kind::Agg, a: base, p: None, mv: None, ..v })
    }

    /// LG4: (address of the field reached by `path` from the extended root slot `sl`, its declared type); a boxed
    /// intermediate edge is loaded (as `inout_place_ptr` does).
    fn field_ptr_ty(&mut self, sl: &Slot, path: &[String]) -> R<(String, String)> {
        let tt = self.tt;
        let mut cur = sl.a.clone();
        let mut cty = need_ty(&sl.ty)?.to_string();
        for fname in path {
            let i = t_field_index(tt, &cty, fname, None)?;
            let g = g9_gep(self, &lty(&cty), &cur, i)?;
            let boxed = self.fb(&cty, None, fname);
            let fds = t_fields(tt, &cty, None)?;
            let next = fds.get(i).ok_or_else(|| IDX_ERR.to_string())?.ty.clone();
            cur = if boxed { self.op(format!("load ptr, ptr {}", g))? } else { g };
            cty = next;
        }
        Ok((cur, cty))
    }

    /// Field value of the aggregate `base` (type ty); a boxed field is a VIEW of the child node
    /// (a shallow load, never dropped through this value).
    fn getf(&mut self, base: &V, ty: &str, i: usize, fd: &FieldDecl, variant: Option<&str>, c: bool) -> R<V> {
        let boxed = !c && self.fb(ty, variant, &fd.name);
        if !c && variant.is_some() && self.tt.union_words.contains_key(ty) {
            let p = self.spill(base)?;
            let field = g9_field_gep(self, ty, &p, variant, i)?;
            if native_vec_elem(&fd.ty).is_some() {
                return self.load(&V::agg(field, &fd.ty));
            }
            let ft = if boxed { "ptr".to_string() } else { fst(fd, false) };
            let x = self.op(format!("load {}, ptr {}", ft, field))?;
            if boxed {
                let r = self.op(format!("load {}, ptr {}", lty(&fd.ty), x))?;
                return Ok(V::agg_p(r, &fd.ty, x));
            }
            if fd.borrowed {
                return self.unpack_view(&x, &fd.ty);
            }
            return self.unpack(&x, &fd.ty, false);
        }
        let idx = field_index(self.tt, ty, variant, i, c)?;
        if boxed {
            let x = self.op(format!("extractvalue {} {}, {}", st(ty, c), base.a, idx))?;
            let r = self.op(format!("load {}, ptr {}", lty(&fd.ty), x))?;
            return Ok(V::agg_p(r, &fd.ty, x));
        }
        if !c && native_vec_elem(&fd.ty).is_some() {
            if let Some(p) = &base.p {
                let field = g9_gep(self, &lty(ty), p, idx)?;
                return self.load(&V::agg(field, &fd.ty));
            }
        }
        if fd.borrowed {
            let x = self.op(format!("extractvalue {} {}, {}", st(ty, c), base.a, idx))?;
            return self.unpack_view(&x, &fd.ty);
        }
        self.get(base, ty, idx, &fd.ty, c)
    }

    /// insertvalue of the owned field value v; a boxed field first moves into a new node.
    fn putf(&mut self, acc: &str, ty: &str, i: usize, v: &V, fd: &FieldDecl, variant: Option<&str>, c: bool) -> R<String> {
        let t = variant_type(self.tt, ty, variant, c);
        let idx = field_index(self.tt, ty, variant, i, c)?;
        if !c && self.fb(ty, variant, &fd.name) {
            let nd = self.op(format!("call ptr @pruv_box__{}({} {})", fd.ty, lty(&fd.ty), v.a))?;
            return self.op(format!("insertvalue {} {}, ptr {}, {}", t, acc, nd, idx));
        }
        let x = if fd.borrowed { self.pack_view(v)? } else { self.pack(v, &fd.ty, c)? };
        self.op(format!("insertvalue {} {}, {} {}, {}", t, acc, fst(fd, c), x, idx))
    }

    fn finish_enum(&mut self, mut acc: String, ty: &str, variant: Option<&str>, c: bool) -> R<V> {
        let t = st(ty, c);
        let vt = variant_type(self.tt, ty, variant, c);
        if vt != t {
            let p = self.new_out(ty);
            // A shorter variant leaves some of the union's storage untouched.
            self.ins(format!("store {} zeroinitializer, ptr {}", t, p))?;
            self.ins(format!("store {} {}, ptr {}", vt, acc, p))?;
            acc = self.op(format!("load {}, ptr {}", t, p))?;
        }
        Ok(V::agg(acc, ty))
    }

    /// Store the owned value v into the field path of the extended local slot sl (in place). The old value of the last
    /// field is released (nodes: drop then free; buffers: free) after v is complete.
    fn assign_path(&mut self, sl: &Slot, path: &[String], v: &V) -> R<()> {
        let tt = self.tt;
        let mut cur = sl.a.clone();
        let mut cty = need_ty(&sl.ty)?.to_string();
        for (k, fname) in path.iter().enumerate() {
            let i = t_field_index(tt, &cty, fname, None)?;
            let fds = t_fields(tt, &cty, None)?;
            let fd = fds.get(i).ok_or_else(|| IDX_ERR.to_string())?;
            let g = self.op(format!("getelementptr inbounds {}, ptr {}, i32 0, i32 {}", lty(&cty), cur, i))?;
            let boxed = self.fb(&cty, None, fname);
            if k + 1 < path.len() {
                cur = if boxed { self.op(format!("load ptr, ptr {}", g))? } else { g };
                cty = fd.ty.clone();
                continue;
            }
            let ft = fd.ty.as_str();
            if boxed {
                let old = self.op(format!("load ptr, ptr {}", g))?;
                self.ins(format!("call void @pruv_dropnode__{}(ptr {})", ft, old))?;
                let nd = self.op(format!("call ptr @pruv_box__{}({} {})", ft, lty(ft), v.a))?;
                self.ins(format!("store ptr {}, ptr {}", nd, g))?;
            } else if is_arr_name(ft) {
                let x = self.op(format!("load {}, ptr {}", ARR, g))?;
                let old = self.unpack(&x, ft, false)?; // the old buffer is freed with its cap
                self.free_val(&old)?;
                let a = self.agg(v)?;
                self.ins(format!("store {} {}, ptr {}", ARR, a, g))?;
            } else if is_collection(ft) {
                self.drop_slot(&V { ty: Some(ft.to_string()), ..V::new(Kind::Coll, g.clone()) })?;
                self.ins(format!("store ptr {}, ptr {}", v.a, g))?;
            } else if self.is_ext(ft) || self.record_option(ft) {
                self.drop_agg_slot(ft, &g)?;
                self.ins(format!("store {} {}, ptr {}", lty(ft), v.a, g))?;
            } else {
                let x = self.pack(v, ft, false)?;
                self.ins(format!("store {} {}, ptr {}", st(ft, false), x, g))?;
            }
        }
        Ok(())
    }

    /// Move a temporary into a fresh owner slot (returned); the caller registers it in a scope.
    fn hold(&mut self, v: &V) -> R<Slot> {
        let sl = if v.k == Kind::Agg || v.k == Kind::Coll {
            let ty = need_ty(&v.ty)?.to_string();
            self.new_slot("hold", &ty)?
        } else {
            let mut sl = self.new_slot("hold", "array")?;
            sl.ty = v.ty.clone();
            sl
        };
        self.store(&sl, v)?;
        Ok(sl)
    }

    // ---------- G6 A3: shim calls, owner slots ----------
    fn g6_decl(&mut self, sym: &str, ret: &str, argtys: &[&str]) {
        self.m.g6_decls.insert(sym.to_string(), format!("declare {} @{}({}) nounwind", ret, sym, argtys.join(", ")));
        self.bridge = true;
    }

    /// Calls a bridge symbol (sym is the unprefixed foreign_shim name; the program prefix is added here);
    /// args: (llvm type, value). Returns the SSA result ("" for void).
    fn g6_call(&mut self, sym: &str, ret: &str, args: &[(String, String)]) -> R<String> {
        let sym_owned = format!("{}{}", self.m.sym_pre, sym);
        let sym = sym_owned.as_str();
        let tys: Vec<&str> = args.iter().map(|(t, _)| t.as_str()).collect();
        self.g6_decl(sym, ret, &tys);
        let a: Vec<String> = args.iter().map(|(t, v)| format!("{} {}", t, v)).collect();
        let a = a.join(", ");
        if ret == "void" {
            self.ins(format!("call void @{}({})", sym, a))?;
            return Ok(String::new());
        }
        self.op(format!("call {} @{}({})", ret, sym, a))
    }

    fn g6_drop(&mut self, v: &V) -> R<()> {
        let ty = need_ty(&v.ty)?.to_string();
        if native_map_value(&ty).is_some() {
            let unit = self.use_map(&ty);
            return self.ins(format!("call void @pruv_{unit}_map_drop(ptr {})", v.a));
        }
        let sym = crate::foreign_shim::drop_sym(&ty)?;
        self.g6_call(&sym, "void", &[("ptr".to_string(), v.a.clone())])?;
        Ok(())
    }

    /// Drops the owner slot's collection if it is non-null (moved-out slots hold null).
    fn drop_slot(&mut self, sl: &Slot) -> R<()> {
        let p = self.op(format!("load ptr, ptr {}", sl.a))?;
        let nn = self.op(format!("icmp ne ptr {}, null", p))?;
        let dl = self.label("gdrop");
        let el = self.label("gdone");
        self.condbr(&nn, &dl, &el)?;
        self.place(&dl);
        let v = V { layout: "i64", rng: None, k: Kind::Coll, a: p, b: "None".to_string(), ty: sl.ty.clone(), p: None, mv: None, c: None };
        self.g6_drop(&v)?;
        self.br(&el)?;
        self.place(&el);
        Ok(())
    }

    pub fn pop_scope(&mut self) -> R<()> {
        let sc = self.scopes.pop().ok_or_else(|| "pop from empty list".to_string())?;
        if !self.dead {
            self.free_scope(&sc.arrays)?;
        }
        Ok(())
    }

    pub fn begin_temps(&mut self) {
        self.temps.push(Vec::new());
    }

    pub fn end_temps(&mut self) -> R<()> {
        let ts = self.temps.pop().ok_or_else(|| "pop from empty list".to_string())?;
        if !self.dead {
            for v in ts.iter().rev() {
                self.free_val(v)?;
            }
        }
        Ok(())
    }

    // ---------- user aggregates (G1) ----------
    /// SSA of the storage type st(ty, c) of value v
    pub fn pack(&mut self, v: &V, ty: &str, c: bool) -> R<String> {
        if view_base(ty).is_some() {
            return self.pack_view(v);
        }
        if ty == "option" || ty == "result" {
            let ot = st(ty, c);
            let pt = if c { "i128" } else { "i64" };
            let a = self.insert_sum_tag(ty, c, "undef", &v.a)?;
            return self.op(format!("insertvalue {} {}, {} {}, 1", ot, a, pt, v.b));
        }
        if is_arr_name(ty) {
            // G9 A3: a buffer field is stored as { ptr, i64, i64 } (data, len, cap)
            return self.agg(v);
        }
        if fixed_key(ty).is_some() {
            // P7-1 B: a fixed-array field is stored inline as `[N x E]`; the value is its storage pointer
            return self.op(format!("load {}, ptr {}", lty(ty), v.a));
        }
        Ok(v.a.clone())
    }

    /// R-6g9-2: a `ref` field stores only the borrowed { data, len } pair
    fn pack_view(&mut self, v: &V) -> R<String> {
        let a = self.op(format!("insertvalue {VIEW} undef, ptr {}, 0", v.a))?;
        self.op(format!("insertvalue {VIEW} {a}, i64 {}, 1", v.b))
    }

    /// R-6g9-2: a `ref` field is a view: no cap, never freed through this value
    fn unpack_view(&mut self, x: &str, ty: &str) -> R<V> {
        let p0 = self.op(format!("extractvalue {VIEW} {x}, 0"))?;
        let p1 = self.op(format!("extractvalue {VIEW} {x}, 1"))?;
        let mut v = V::with_b(Kind::Arr, p0, p1);
        v.ty = elem_ty(ty);
        Ok(v)
    }

    pub fn unpack(&mut self, x: &str, ty: &str, c: bool) -> R<V> {
        if let Some(base) = view_base(ty) {
            return self.unpack_view(x, base);
        }
        if is_collection(ty) {
            return Ok(V { ty: Some(ty.to_string()), ..V::new(Kind::Coll, x) });
        }
        if fixed_key(ty).is_some() {
            // P7-1 B: spill the inline `[N x E]` field into fresh storage
            let tmp = format!("%fx{}", self.nslot);
            self.nslot += 1;
            self.allocas.push(format!("{} = alloca {}", tmp, lty(ty)));
            self.ins(format!("store {} {}, ptr {}", lty(ty), x, tmp))?;
            return Ok(V::agg(tmp, ty));
        }
        if is_arr_name(ty) {
            // G9 A3
            let p0 = self.op(format!("extractvalue {} {}, 0", ARR, x))?;
            let p1 = self.op(format!("extractvalue {} {}, 1", ARR, x))?;
            let mut v = V::with_b(Kind::Arr, p0, p1);
            v.ty = elem_ty(ty);
            v.c = Some(self.op(format!("extractvalue {} {}, 2", ARR, x))?);
            return Ok(v);
        }
        match ty {
            _ if crate::intwidth::of(ty).is_some() => Ok(V::new(if c { Kind::I128 } else { vkind(ty) }, x)),
            "f64" => Ok(V::new(Kind::F64, x)),
            "bool" => Ok(V::new(Kind::I1, x)),
            "option" | "result" => {
                let ot = st(ty, c);
                let t = self.unpack_sum_tag(ty, c, x)?;
                let p = self.op(format!("extractvalue {} {}, 1", ot, x))?;
                Ok(V::with_b(Kind::Opt, t, p))
            }
            _ => Ok(V::agg(x, ty)),
        }
    }

    pub fn put(&mut self, base: &str, ty: &str, idx: usize, v: &V, fty: &str, c: bool) -> R<String> {
        let x = self.pack(v, fty, c)?;
        self.op(format!("insertvalue {} {}, {} {}, {}", st(ty, c), base, st(fty, c), x, idx))
    }

    pub fn get(&mut self, base: &V, ty: &str, idx: usize, fty: &str, c: bool) -> R<V> {
        let mut x = self.op(format!("extractvalue {} {}, {}", st(ty, c), base.a, idx))?;
        self.unpack(&x, fty, c)
    }

    fn insert_sum_tag(&mut self, ty: &str, c: bool, base: &str, tag: &str) -> R<String> {
        let width = sum_tag_ty(ty, c);
        let tag = if width == "i64" { self.op(format!("zext i1 {tag} to i64"))? } else { tag.into() };
        self.op(format!("insertvalue {} {base}, {width} {tag}, 0", st(ty, c)))
    }

    fn unpack_sum_tag(&mut self, ty: &str, c: bool, value: &str) -> R<String> {
        let tag = self.op(format!("extractvalue {} {value}, 0", st(ty, c)))?;
        if sum_tag_ty(ty, c) == "i64" { self.op(format!("icmp ne i64 {tag}, 0")) } else { Ok(tag) }
    }

    fn load_sum_tag(&mut self, ty: &str, ptr: &str) -> R<String> {
        let width = sum_tag_ty(ty, false);
        let tag = self.op(format!("load {width}, ptr {ptr}"))?;
        if width == "i64" { self.op(format!("icmp ne i64 {tag}, 0")) } else { Ok(tag) }
    }

    pub fn tag_of(&mut self, v: &V, c: bool) -> R<String> {
        let ty = need_ty(&v.ty)?.to_string();
        if is_gopt(&ty) || ty == "option" { return self.unpack_sum_tag(&ty, c, &v.a); }
        let tag = self.op(format!("extractvalue {} {}, 0", st(&ty, c), v.a))?;
        if !c && self.tt.byte_enums.contains(&ty) { self.op(format!("zext i8 {tag} to i64")) } else { Ok(tag) }
    }

    /// `own`: G9 A3, the operand is evaluated in an owning position (code form only).
    fn evf(&mut self, e: &Expr, c: bool, own: bool) -> R<V> {
        if c {
            self.cev(e)
        } else {
            self.ev(e, own)
        }
    }

    /// `own`: G9 A3, constructor fields of an extended type are owning positions.
    pub fn mk_struct(&mut self, e: &StructLit, c: bool, own: bool) -> R<V> {
        let tt = self.tt;
        let ty = e.name.as_str();
        // Look up by name like a Python dict (audit: a linear Vec search is quadratic in the field count). For the same name, the later value wins.
        let mut vals: std::collections::HashMap<&str, V> = std::collections::HashMap::new();
        let fds = t_fields(tt, ty, None)?;
        let refs: HashSet<&str> = fds.iter().filter(|fd| fd.borrowed).map(|fd| fd.name.as_str()).collect();
        for fi in &e.fields {
            // Evaluate in source order. R-6g9-2: ownership by type: a `ref` field borrows its value (a place, subview
            // or `from` result), never owns or copies it
            let by_ref = !c && refs.contains(fi.name.as_str());
            if let Some(t) = expr_ty(&fi.value).as_deref().filter(|t| fixed_key(t).is_some()) {
                // P7-1 B: a fixed-array field copies from the value's storage
                let p = if c { self.cfixed_ptr(&fi.value)? } else { self.fixed_ptr(&fi.value)? };
                vals.insert(fi.name.as_str(), V::agg(p, t));
                continue;
            }
            let v = self.evf(&fi.value, c, own && !by_ref)?;
            vals.insert(fi.name.as_str(), v);
        }
        let mut acc = "zeroinitializer".to_string();
        for (i, fd) in fds.iter().enumerate() {
            let v = vals
                .get(fd.name.as_str())
                .cloned()
                .ok_or_else(|| format!("'{}'", fd.name))?;
            // G9: a boxed field moves into a new node
            acc = self.putf(&acc, ty, i, &v, fd, None, c)?;
        }
        Ok(V::agg(acc, ty))
    }

    pub fn mk_enum(&mut self, e: &EnumCtor, c: bool, own: bool) -> R<V> {
        let tt = self.tt;
        let ty = e.enum_name.as_str();
        let mut vals: Vec<V> = Vec::new();
        for x in &e.args {
            if let Some(t) = expr_ty(x).as_deref().filter(|t| fixed_key(t).is_some()) {
                // P7-1 B: a fixed-array variant field copies from the value's storage (like a struct field)
                let p = if c { self.cfixed_ptr(x)? } else { self.fixed_ptr(x)? };
                vals.push(V::agg(p, t));
                continue;
            }
            vals.push(self.evf(x, c, own)?);
        }
        let tag = t_variant_index(tt, ty, &e.variant)?;
        let variant = (!e.args.is_empty()).then_some(e.variant.as_str());
        let t = variant_type(tt, ty, variant, c);
        let mut acc = self.op(format!("insertvalue {} zeroinitializer, {} {}, 0", t, enum_tag_type(tt, ty, c), tag))?;
        for (i, fd) in t_fields(tt, ty, Some(&e.variant))?.iter().enumerate() {
            let v = vals.get(i).ok_or_else(|| IDX_ERR.to_string())?;
            acc = self.putf(&acc, ty, i, v, fd, Some(&e.variant), c)?;
        }
        self.finish_enum(acc, ty, variant, c)
    }

    /// Some/None/Ok/Err of a new Option<X>/Result<X> application (e.ty): zeroinitializer-based, so the unused
    /// payload storage is always zero.
    pub fn mk_gctor(&mut self, e: &Ctor, c: bool) -> R<V> {
        let ty = need_ty(&e.ty)?.to_string();
        if e.name == "None" {
            return Ok(V::agg("zeroinitializer", &ty));
        }
        if e.arg.is_none() && e.name == "Ok" {
            // LB8 R-6g7-1: Ok(()) sets only the tag
            let r = self.insert_sum_tag(&ty, c, "zeroinitializer", "true")?;
            return Ok(V::agg(r, &ty));
        }
        let a = e.arg.as_ref().ok_or_else(|| "llvmgen: constructor without argument".to_string())?;
        let x = match expr_ty(a).as_deref().filter(|t| fixed_key(t).is_some()) {
            // L-gaps 20: an `Option<[T; N]>` payload copies from the array's storage (as a fixed variant field)
            Some(t) => V::agg(if c { self.cfixed_ptr(a)? } else { self.fixed_ptr(a)? }, t),
            None if !c && owns_positive(&ty) && e.name != "Err" => {
                // consume_payload also treats a bare local as a move in this position.
                if let Expr::Var(v) = a.as_ref() {
                    let moved = Expr::Move(Move { line: v.line, col: v.col, name: v.name.clone(),
                        fields: Vec::new(), ty: v.ty.clone() });
                    self.ev(&moved, true)?
                } else {
                    self.ev(a, true)?
                }
            }
            // SD-LANG-14 R-6e-31j: `Some(p)` of an owned extended-record local or `take` param moves it (the slot
            // becomes zero, so its drop frees nothing); any other named extended value is cloned (G9 A3)
            None if !c && matches!(e.name.as_str(), "Some" | "Ok") && matches!(a.as_ref(), Expr::Var(_)) && self.is_ext(g_arg(&ty)) => {
                let Expr::Var(v) = a.as_ref() else { unreachable!() };
                // SD-LANG-17 (b18): a binder of a match on a dead owned local is moved out (its field of the owner is
                // zeroed), as for `Some(move q)`; Rust moves it out of the by-value match
                let dead_binder = matches!(self.lookup(&v.name)?, Bind::Ssa(b) if b.k == Kind::Agg && b.mv.as_ref().is_some_and(|m| m.3));
                if dead_binder || matches!(self.lookup(&v.name)?, Bind::Slot(_)) {
                    let moved = Expr::Move(Move { line: v.line, col: v.col, name: v.name.clone(),
                        fields: Vec::new(), ty: v.ty.clone() });
                    self.ev(&moved, true)?
                } else {
                    self.ev(a, true)?
                }
            }
            // SD-LANG-15: an extended-record payload built in place (`Some(P { .. })`, a call) is an owning position;
            // a borrowed evaluation would drop the temporary right after the Option took its buffers
            None if !c && (e.name == "Some" || e.name == "Ok") && self.is_ext(g_arg(&ty)) => self.ev(a, true)?,
            None => self.evf(a, c, false)?,
        };
        if e.name == "Some" || e.name == "Ok" {
            let acc = self.insert_sum_tag(&ty, c, "zeroinitializer", "true")?;
            let r = self.put(&acc, &ty, 1, &x, g_arg(&ty), c)?;
            return Ok(V::agg(r, &ty));
        }
        // Err: tag false (zero), error payload in slot 2
        let r = self.put("zeroinitializer", &ty, 2, &x, g_error(&ty), c)?;
        Ok(V::agg(r, &ty))
    }

    /// SD-LANG-15: the owned slot of a `match o` scrutinee whose Some/Ok payload `x` is an extended record that an arm
    /// may move out of (`o` an owned local no arm names again); None keeps the payload a by-value view
    fn gmatch_owner(&self, st_: &Match, x: &str) -> R<Option<Slot>> {
        if !self.is_ext(x) {
            return Ok(None);
        }
        let Expr::Var(scv) = &st_.scrutinee else { return Ok(None) };
        let Bind::Slot(sl) = self.lookup(&scv.name)? else { return Ok(None) };
        // an `Option<P>` local is not in the scope drop list (only g9_ext types are), so its slot is a plain local
        // whose payload a move may empty; an owned (dropped) slot is fine too
        let local = self.owned_slot(&sl) || (!self.is_ext_opt(&sl.ty) && self.scopes.iter().skip(1).any(|sc| sc.names.get(&scv.name).is_some()));
        if sl.k != Kind::Agg || !local || self.pinned.contains(&scv.name) {
            return Ok(None);
        }
        let mut named = HashSet::new();
        for a in &st_.arms {
            named.extend(a.binders.iter().cloned());
            crate::refine::stmt_names(&a.body, &mut named);
        }
        if named.contains(&scv.name) {
            return Ok(None);
        }
        Ok(Some(sl))
    }

    /// match on a new Option<X>/Result<X>: branch on the tag, bind the active payload only inside its arm
    pub fn gmatch(&mut self, st_: &Match, sv: &V, temporary: Option<Slot>) -> R<()> {
        let ty = need_ty(&sv.ty)?.to_string();
        let x = g_arg(&ty).to_string();
        let pos = st_
            .arms
            .iter()
            .find(|a| a.ctor == "Some" || a.ctor == "Ok")
            .ok_or_else(|| IDX_ERR.to_string())?;
        let neg = st_
            .arms
            .iter()
            .find(|a| a.ctor == "None" || a.ctor == "Err")
            .ok_or_else(|| IDX_ERR.to_string())?;
        let tag = self.unpack_sum_tag(&ty, false, &sv.a)?;
        let pl = self.label("armT");
        let nl = self.label("armF");
        let end = self.label("endmatch");
        self.condbr(&tag, &pl, &nl)?;
        let mut reach = false;
        for (arm, lbl) in [(pos, &pl), (neg, &nl)] {
            self.place(lbl);
            let mut bind: Vec<(String, Bind)> = Vec::new();
            let mut owner = None;
            if let Some(b0) = arm.binders.first() {
                if arm.ctor == "Some" || arm.ctor == "Ok" {
                    if let Some(slot) = temporary.clone().or(self.gmatch_owner(st_, &x)?) {
                        // SD-LANG-15: the `Some(q)` binder of an owned `Option<P>` local (P an extended record) that no
                        // arm names again is the payload storage of that local, so `move q` takes the value and zeroes
                        // the payload (the local's drop then frees nothing twice)
                        let gp = self.op(format!("getelementptr inbounds {}, ptr {}, i32 0, i32 1", st(&ty, false), slot.a))?;
                        self.payload_slots.insert(gp.clone());
                        bind.push((b0.clone(), Bind::Slot(V::agg(gp, &x))));
                    } else if let Some(slot) = self.gmatch_reassigned(st_, &ty, &arm.body)? {
                        // SD-LANG-17 end audit (B): the arm reassigns the owned `Option<P>` scrutinee, whose
                        // assignment drops the old payload; as in Rust the payload moves into the binder first (the
                        // scrutinee keeps its tag with an empty payload) and the binder is dropped with its arm
                        let gp = self.op(format!("getelementptr inbounds {}, ptr {}, i32 0, i32 1", st(&ty, false), slot.a))?;
                        let payload = self.op(format!("load {}, ptr {gp}", lty(&x)))?;
                        self.ins(format!("store {} zeroinitializer, ptr {gp}", lty(&x)))?;
                        let dst = self.new_out(&x);
                        self.ins(format!("store {} {payload}, ptr {dst}", lty(&x)))?;
                        let own = V::agg(dst, &x);
                        bind.push((b0.clone(), Bind::Slot(own.clone())));
                        owner = Some(own);
                    } else if let Some(slot) = self.gmatch_field_owner(st_, &ty, &x)? {
                        // GAPFIX-3B: the `Some(q)` binder of an owned local's `Option<P>` field path (`match o.f`) that
                        // no arm names `o` in: `move q` takes the payload out of that field and zeroes it, so the
                        // drop of `o` frees nothing twice (before, q was a bare SSA aggregate and a move loaded it
                        // as if it were a pointer)
                        let gp = self.op(format!("getelementptr inbounds {}, ptr {}, i32 0, i32 1", st(&ty, false), slot.a))?;
                        self.payload_slots.insert(gp.clone());
                        bind.push((b0.clone(), Bind::Slot(V::agg(gp, &x))));
                    } else {
                    let v = self.get(sv, &ty, 1, &x, false)?;
                    // L-gaps 20: an `Option<[T; N]>` payload is unpacked into fresh storage the binder owns
                    bind.push((b0.clone(), if fixed_key(&x).is_some() { Bind::Slot(v) } else { Bind::Ssa(v) }));
                    }
                } else {
                    let v = self.get(sv, &ty, 2, g_error(&ty), false)?;
                    bind.push((b0.clone(), Bind::Ssa(v)));
                }
            }
            let slots: Vec<String> = bind.iter().filter_map(|(_, b)| match b { Bind::Slot(v) => Some(v.a.clone()), _ => None }).collect();
            let reached = self.run_block_with_owner(&arm.body, bind, false, owner)?;
            // a binder owns its payload slot only inside its own arm
            for a in &slots {
                self.payload_slots.remove(a);
            }
            if reached {
                self.br(&end)?;
                reach = true;
            }
        }
        if reach {
            self.place(&end);
        } else {
            self.dead = true;
        }
        Ok(())
    }

    /// GAPFIX-3B: the storage of the `Option<P>` field path `o.a.b` a match scrutinizes, when `o` is an owned local
    /// struct that no arm (binder or body) names again, so a `move` of the payload binder may empty that storage
    fn gmatch_field_owner(&mut self, st_: &Match, ty: &str, x: &str) -> R<Option<Slot>> {
        if !self.is_ext(x) || !self.record_option(ty) {
            return Ok(None);
        }
        let (root, path) = crate::check::field_place(&st_.scrutinee);
        let Expr::Var(rv) = root else { return Ok(None) };
        if path.is_empty() || self.pinned.contains(&rv.name) {
            return Ok(None);
        }
        let Bind::Slot(rs) = self.lookup(&rv.name)? else { return Ok(None) };
        // LG7-3 (audit F1): the root may be an owning `Some(b)` binder (its payload slot), not only an owned local
        if rs.k != Kind::Agg || !(self.owned_slot(&rs) || self.payload_slots.contains(&rs.a)) {
            return Ok(None);
        }
        let mut named = HashSet::new();
        for a in &st_.arms {
            named.extend(a.binders.iter().cloned());
            crate::refine::stmt_names(&a.body, &mut named);
        }
        if named.contains(&rv.name) {
            return Ok(None);
        }
        let mut cur = rs.a.clone();
        let mut cty = need_ty(&rs.ty)?.to_string();
        for fname in &path {
            if self.fb(&cty, None, fname) {
                return Ok(None);
            }
            let i = t_field_index(self.tt, &cty, fname, None)?;
            let fds = t_fields(self.tt, &cty, None)?;
            let next = fds.get(i).ok_or_else(|| IDX_ERR.to_string())?.ty.clone();
            cur = g9_gep(self, &lty(&cty), &cur, i)?;
            cty = next;
        }
        if cty != ty {
            return Ok(None);
        }
        Ok(Some(V::agg(cur, &cty)))
    }

    /// SD-LANG-17 end audit (B): the owned `Option<P>` local slot a match scrutinizes when the arm body assigns it
    fn gmatch_reassigned(&mut self, st_: &Match, ty: &str, body: &[Stmt]) -> R<Option<Slot>> {
        if !self.ext_option(ty) {
            return Ok(None);
        }
        if let Expr::Var(scv) = &st_.scrutinee {
            let Bind::Slot(sl) = self.lookup(&scv.name)? else { return Ok(None) };
            if sl.k != Kind::Agg || !self.owned_slot(&sl) || !crate::refine::assigned_names(body).contains(&scv.name) {
                return Ok(None);
            }
            return Ok(Some(sl));
        }
        // SD-LANG-18 end audit (B): a field path `w.a` (w an owned local struct) whose root the arm writes (`w.a = ..`,
        // `w = ..`): that write drops the old payload, so it moves into the binder first, as for a local scrutinee
        let (root, path) = crate::check::field_place(&st_.scrutinee);
        let Expr::Var(rv) = root else { return Ok(None) };
        if path.is_empty() {
            return Ok(None);
        }
        let Bind::Slot(rs) = self.lookup(&rv.name)? else { return Ok(None) };
        if rs.k != Kind::Agg || !self.owned_slot(&rs) {
            return Ok(None);
        }
        if !crate::refine::assigned_names(body).contains(&rv.name) && !writes_root(body, &rv.name) {
            return Ok(None);
        }
        let mut cur = rs.a.clone();
        let mut cty = need_ty(&rs.ty)?.to_string();
        for fname in &path {
            if self.fb(&cty, None, fname) {
                return Ok(None); // a boxed edge: keep the view (no such shape reaches an Option<P> field today)
            }
            let i = t_field_index(self.tt, &cty, fname, None)?;
            let fds = t_fields(self.tt, &cty, None)?;
            let next = fds.get(i).ok_or_else(|| IDX_ERR.to_string())?.ty.clone();
            cur = g9_gep(self, &lty(&cty), &cur, i)?;
            cty = next;
        }
        if cty != ty {
            return Ok(None);
        }
        Ok(Some(V::agg(cur, &cty)))
    }

    /// The aggregate `base` (code form) with the nested struct field `path` replaced by v
    pub fn set_path(&mut self, base: &V, ty: &str, path: &[String], v: &V) -> R<V> {
        let tt = self.tt;
        let fds = t_fields(tt, ty, None)?;
        let first = path.first().ok_or_else(|| IDX_ERR.to_string())?;
        let i = t_field_index(tt, ty, first, None)?;
        let fty = fds.get(i).ok_or_else(|| IDX_ERR.to_string())?.ty.as_str();
        let nv = if path.len() == 1 {
            v.clone()
        } else {
            let sub = self.get(base, ty, i, fty, false)?;
            self.set_path(&sub, fty, &path[1..], v)?
        };
        let r = self.put(&base.a, ty, i, &nv, fty, false)?;
        Ok(V::agg(r, ty))
    }

    /// Code value -> contract value (integer leaves are extended; for an enum only the active variant is converted)
    pub fn to_c(&mut self, x: &V, ty: &str) -> R<V> {
        // P7-1 B: a fixed array keeps its `[N x E]` storage in the contract form
        if view_base(ty).is_some() || fixed_key(ty).is_some() {
            return Ok(x.clone());
        }
        let tt = self.tt;
        if let Some(width) = crate::intwidth::of(ty) {
            let op = if width.signed { "sext" } else { "zext" };
            let r = self.op(format!("{op} {} {} to i128", width.llvm(), x.a))?;
            return Ok(V::new(Kind::I128, r));
        }
        match ty {
            "bool" | "f64" => return Ok(x.clone()),
            "option" | "result" => {
                let r = self.op(format!("sext i64 {} to i128", x.b))?;
                return Ok(V::with_b(Kind::Opt, x.a.clone(), r));
            }
            _ => {}
        }
        if is_gopt(ty) {
            // G3: widen the payload (and the Result error); the unused payload stays zero
            let xt = g_arg(ty).to_string();
            let t = self.unpack_sum_tag(ty, false, &x.a)?;
            let mut acc = self.op(format!("insertvalue {} zeroinitializer, i1 {}, 0", st(ty, true), t))?;
            if xt != "unit" {
                // LB8: the Ok slot of Result<(), E> is zero-sized
                let px = self.get(x, ty, 1, &xt, false)?;
                let pc = self.to_c(&px, &xt)?;
                acc = self.put(&acc, ty, 1, &pc, &xt, true)?;
            }
            if ty.starts_with("result<") {
                let et = g_error(ty);
                let er = self.get(x, ty, 2, et, false)?;
                let ec = self.to_c(&er, et)?;
                acc = self.put(&acc, ty, 2, &ec, et, true)?;
            }
            return Ok(V::agg(acc, ty));
        }
        let d = t_decl(tt, ty)?;
        match d {
            TypeDecl::Struct(sd) => {
                let mut acc = "zeroinitializer".to_string();
                for (i, f) in sd.fields.iter().enumerate() {
                    let fx = self.get(x, ty, i, &f.ty, false)?;
                    let cx = self.to_c(&fx, &f.ty)?;
                    acc = self.put(&acc, ty, i, &cx, &f.ty, true)?;
                }
                Ok(V::agg(acc, ty))
            }
            TypeDecl::Enum(ed) => {
                let tag = self.tag_of(x, false)?;
                let base = self.op(format!("insertvalue {} zeroinitializer, i64 {}, 0", st(ty, true), tag))?;
                let vs: Vec<&VariantDecl> = ed.variants.iter().filter(|v| !v.fields.is_empty()).collect();
                if vs.is_empty() {
                    return Ok(V::agg(base, ty));
                }
                let lcur = self.cur.clone();
                let join = self.label("cvend");
                let mut lbls: Vec<String> = Vec::new();
                for _ in &vs {
                    lbls.push(self.label("cvv"));
                }
                let mut cases: Vec<String> = Vec::new();
                for (v, l) in vs.iter().zip(&lbls) {
                    cases.push(format!("i64 {}, label %{}", t_variant_index(tt, ty, &v.name)?, l));
                }
                self.term(format!("switch i64 {}, label %{} [ {} ]", tag, join, cases.join(" ")))?;
                let mut entries: Vec<(String, String)> = vec![(base.clone(), lcur)];
                for (v, l) in vs.iter().zip(&lbls) {
                    self.place(l);
                    let mut acc = base.clone();
                    for (i, f) in v.fields.iter().enumerate() {
                        let pi = flattened_payload_index(tt, ty, &v.name, i)?;
                        let fx = if tt.union_words.contains_key(ty) {
                            self.getf(x, ty, i, f, Some(&v.name), false)?
                        } else {
                            self.get(x, ty, pi, &f.ty, false)?
                        };
                        let cx = self.to_c(&fx, &f.ty)?;
                        acc = self.put(&acc, ty, pi, &cx, &f.ty, true)?;
                    }
                    entries.push((acc, self.cur.clone()));
                    self.br(&join)?;
                }
                self.place(&join);
                let ents: Vec<String> = entries.iter().map(|(a, b)| format!("[ {}, %{} ]", a, b)).collect();
                let r = self.op(format!("phi {} {}", st(ty, true), ents.join(", ")))?;
                Ok(V::agg(r, ty))
            }
        }
    }

    fn fields_eq(&mut self, l: &V, r: &V, ty: &str, fds: &[FieldDecl], variant: Option<&str>, c: bool) -> R<String> {
        let tt = self.tt;
        let mut acc = "true".to_string();
        for (i, f) in fds.iter().enumerate() {
            let (lx, rx) = if c {
                let j = match variant {
                    None => i,
                    Some(v) => flattened_payload_index(tt, ty, v, i)?,
                };
                (self.get(l, ty, j, &f.ty, c)?, self.get(r, ty, j, &f.ty, c)?)
            } else {
                // SD-LANG-3 R-6e-30: code values may use the union layout; read the field as `match` does
                (self.getf(l, ty, i, f, variant, false)?, self.getf(r, ty, i, f, variant, false)?)
            };
            let e = self.ceq_at(&lx, &rx, &f.ty, c)?;
            acc = if acc == "true" { e } else { self.op(format!("and i1 {}, {}", acc, e))? };
        }
        Ok(acc)
    }

    /// Structural equality of two contract values -> i1 (SSA name or literal)
    pub fn ceq(&mut self, l: &V, r: &V, ty: &str) -> R<String> {
        self.ceq_at(l, r, ty, true)
    }

    /// SD-LANG-3 R-6e-30: `c == false` compares two code values of an enum the checker admits for `==` in code
    /// (integer, bool and such enum payloads): tag, then the active variant's fields (Rust `derive(PartialEq)`).
    fn ceq_at(&mut self, l: &V, r: &V, ty: &str, c: bool) -> R<String> {
        let tt = self.tt;
        if !c {
            if crate::intwidth::of(ty).is_some() {
                let w = l.k.int_width().unwrap_or(&crate::intwidth::I64).llvm();
                return self.op(format!("icmp eq {} {}, {}", w, l.a, r.a));
            }
        }
        match ty {
            _ if crate::intwidth::of(ty).is_some() => return self.op(format!("icmp eq i128 {}, {}", l.a, r.a)),
            "bool" => return self.op(format!("icmp eq i1 {}, {}", l.a, r.a)),
            "option" | "result" => {
                let te = self.op(format!("icmp eq i1 {}, {}", l.a, r.a))?;
                // the payload is i128 in contracts and i64 in code (SD-LANG-5, a nested `Option<i64>` payload)
                let pw = if c { "i128" } else { "i64" };
                let mut pe = self.op(format!("icmp eq {} {}, {}", pw, l.b, r.b))?;
                if ty == "option" {
                    // The payload of None is not compared
                    let nt = self.op(format!("xor i1 {}, true", l.a))?;
                    pe = self.op(format!("or i1 {}, {}", nt, pe))?;
                }
                return self.op(format!("and i1 {}, {}", te, pe));
            }
            _ => {}
        }
        if is_gopt(ty) {
            // G3: only the active payload is compared
            // SD-LANG-5 (R-6e-30c): `c == false` compares two code values (`Option` / `Result` `==` in code)
            let xt = g_arg(ty).to_string();
            let tl = self.unpack_sum_tag(ty, c, &l.a)?;
            let tr = self.unpack_sum_tag(ty, c, &r.a)?;
            let te = self.op(format!("icmp eq i1 {}, {}", tl, tr))?;
            let pe = if xt == "unit" {
                "true".to_string() // LB8
            } else {
                let lx = self.get(l, ty, 1, &xt, c)?;
                let rx = self.get(r, ty, 1, &xt, c)?;
                self.ceq_at(&lx, &rx, &xt, c)?
            };
            let nt = self.op(format!("xor i1 {}, true", tl))?;
            if ty.starts_with("option<") {
                let o = self.op(format!("or i1 {}, {}", nt, pe))?;
                return self.op(format!("and i1 {}, {}", te, o));
            }
            let et = g_error(ty);
            let el = self.get(l, ty, 2, et, c)?;
            let er = self.get(r, ty, 2, et, c)?;
            let ee = self.ceq_at(&el, &er, et, c)?;
            let a1 = self.op(format!("and i1 {}, {}", tl, pe))?;
            let a2 = self.op(format!("and i1 {}, {}", nt, ee))?;
            let act = self.op(format!("or i1 {}, {}", a1, a2))?;
            return self.op(format!("and i1 {}, {}", te, act));
        }
        let d = t_decl(tt, ty)?;
        match d {
            TypeDecl::Struct(sd) => self.fields_eq(l, r, ty, &sd.fields, None, c),
            TypeDecl::Enum(ed) => {
                let tl = self.tag_of(l, c)?;
                let tr = self.tag_of(r, c)?;
                let teq = self.op(format!("icmp eq i64 {}, {}", tl, tr))?;
                let vs: Vec<&VariantDecl> = ed.variants.iter().filter(|v| !v.fields.is_empty()).collect();
                if vs.is_empty() {
                    return Ok(teq);
                }
                let lcur = self.cur.clone();
                let same = self.label("ceqs");
                let dflt = self.label("ceqd");
                let end = self.label("ceqe");
                let mut lbls: Vec<String> = Vec::new();
                for _ in &vs {
                    lbls.push(self.label("ceqv"));
                }
                self.condbr(&teq, &same, &end)?;
                let mut entries: Vec<(String, String)> = vec![("false".to_string(), lcur)];
                self.place(&same);
                let mut cases: Vec<String> = Vec::new();
                for (v, lb) in vs.iter().zip(&lbls) {
                    cases.push(format!("i64 {}, label %{}", t_variant_index(tt, ty, &v.name)?, lb));
                }
                self.term(format!("switch i64 {}, label %{} [ {} ]", tl, dflt, cases.join(" ")))?;
                self.place(&dflt); // same tag, variant with no fields
                entries.push(("true".to_string(), dflt.clone()));
                self.br(&end)?;
                for (v, lb) in vs.iter().zip(&lbls) {
                    self.place(lb);
                    let e = self.fields_eq(l, r, ty, &v.fields, Some(&v.name), c)?;
                    entries.push((e, self.cur.clone()));
                    self.br(&end)?;
                }
                self.place(&end);
                let ents: Vec<String> = entries.iter().map(|(a, b)| format!("[ {}, %{} ]", a, b)).collect();
                self.op(format!("phi i1 {}", ents.join(", ")))
            }
        }
    }

    pub fn agg(&mut self, v: &V) -> R<String> {
        if v.k == Kind::Agg {
            return Ok(v.a.clone());
        }
        if v.k == Kind::Arr {
            let a = self.op(format!("insertvalue {} undef, ptr {}, 0", ARR, v.a))?;
            let a = self.op(format!("insertvalue {} {}, i64 {}, 1", ARR, a, v.b))?;
            return self.op(format!("insertvalue {} {}, i64 {}, 2", ARR, a, capof(v)));
        }
        let a = self.op(format!("insertvalue {} undef, i1 {}, 0", OPT, v.a))?;
        self.op(format!("insertvalue {} {}, i64 {}, 1", OPT, a, v.b))
    }

    // ---------- function skeleton ----------
    pub fn bind_params(&mut self) -> R<()> {
        self.place("start");
        let f = self.f;
        let mut names: HashMap<String, Bind> = HashMap::new();
        let mut owned: Vec<Slot> = Vec::new();
        for (i, p) in f.params.iter().enumerate() {
            let n = mangle(&p.name);
            if fixed_key(&p.ty).is_some() {
                // P7-1: the callee's own copy (by value) or the caller's array (inout)
                names.insert(p.name.clone(), Bind::Slot(V::agg(format!("%p.{n}"), &p.ty)));
            } else if p.mode_pos.is_some() && is_array_name(&p.ty) && self.m.resize_params.contains(&(f.name.clone(), i)) {
                let slot = self.array_slot(format!("%p.{n}"), &p.ty)?;
                names.insert(p.name.clone(), Bind::Slot(slot));
            } else if p.mode_pos.is_some() && (matches!(p.ty.as_str(), "bool" | "f64") || crate::intwidth::of(&p.ty).is_some()) {
                let slot = V::new(vkind(&p.ty), format!("%p.{n}"));
                names.insert(p.name.clone(), Bind::Slot(slot));
            } else if is_arr_name(&p.ty) {
                let mut av = V::with_b(Kind::Arr, format!("%p.{}.a", n), format!("%p.{}.n", n));
                av.layout = self.m.storage.layout_of(p);
                av.rng = self.m.storage.range_of(p);
                if let Some(t) = elem_ty(&p.ty) {
                    av.ty = Some(t); // G2 A5
                }
                if p.take && is_array_name(&p.ty) {
                    av.c = Some(format!("%p.{}.c", n));
                    let sl = self.new_slot(&p.name, &p.ty)?;
                    self.store(&sl, &av)?;
                    names.insert(p.name.clone(), Bind::Slot(sl.clone()));
                    owned.push(sl);
                } else {
                    names.insert(p.name.clone(), Bind::Ssa(av));
                }
            } else if p.ty == "bool" {
                names.insert(p.name.clone(), Bind::Ssa(V::new(Kind::I1, format!("%p.{}", n))));
            } else if p.ty == "f64" || crate::intwidth::of(&p.ty).is_some() {
                names.insert(p.name.clone(), Bind::Ssa(V::new(vkind(&p.ty), format!("%p.{}", n))));
            } else if is_collection(&p.ty) {
                // G6 A3
                self.bridge |= native_map_value(&p.ty).is_none();
                if p.take {
                    // consuming parameter: an owner slot (the callee drops it unless it is moved out)
                    let sl = self.new_slot(&p.name, &p.ty)?;
                    self.ins(format!("store ptr %p.{}.h, ptr {}", n, sl.a))?;
                    names.insert(p.name.clone(), Bind::Slot(sl.clone()));
                    owned.push(sl);
                } else {
                    // borrowed: never dropped here
                    names.insert(
                        p.name.clone(),
                        Bind::Ssa(V {
                            layout: "i64",
                            rng: None,
                            k: Kind::Coll,
                            a: format!("%p.{}.h", n),
                            b: "None".to_string(),
                            ty: Some(p.ty.clone()),
                            p: None,
                            mv: None,
                            c: None,
                        }),
                    );
                }
            } else if p.mode_pos.is_some() && is_agg(&p.ty) {
                names.insert(p.name.clone(), Bind::Slot(V::agg(format!("%p.{}", n), &p.ty)));
            } else if p.take && self.record_option(&p.ty) {
                // The ABI passes this Option by value. Give the callee a movable owner slot.
                let sl = self.new_slot(&p.name, &p.ty)?;
                self.store(&sl, &V::agg(format!("%p.{n}"), &p.ty))?;
                names.insert(p.name.clone(), Bind::Slot(sl.clone()));
                owned.push(sl);
            } else if self.is_ext(&p.ty) && p.take {
                // LG9: the callee owns the storage; dropped at exit unless moved out
                let sl = V::agg(format!("%p.{}", n), &p.ty);
                names.insert(p.name.clone(), Bind::Slot(sl.clone()));
                owned.push(sl);
            } else if self.is_ext(&p.ty) {
                // G9 A3: a read view of caller-owned storage; never dropped here
                let pv = self.op(format!("load {}, ptr %p.{}", lty(&p.ty), n))?;
                names.insert(p.name.clone(), Bind::Ssa(V::agg_p(pv, &p.ty, format!("%p.{}", n))));
            } else if is_agg(&p.ty) {
                names.insert(p.name.clone(), Bind::Ssa(V::agg(format!("%p.{}", n), &p.ty)));
            } else {
                let t = self.op(format!("extractvalue {} %p.{}, 0", OPT, n))?;
                let v = self.op(format!("extractvalue {} %p.{}, 1", OPT, n))?;
                names.insert(p.name.clone(), Bind::Ssa(V::with_b(Kind::Opt, t, v)));
            }
        }
        self.scopes.push(Scope { names, arrays: owned });
        Ok(())
    }

    pub fn emit_ret(&mut self, v: &V) -> R<()> {
        let f = self.f;
        let rt = f.ret.as_str();
        if view_ret(f) {
            // R-6g9-1: a borrowed view { data, len }
            let g0 = self.op(format!("insertvalue {VIEW} undef, ptr {}, 0", v.a))?;
            let g1 = self.op(format!("insertvalue {VIEW} {g0}, i64 {}, 1", v.b))?;
            self.term(format!("ret {VIEW} {g1}"))
        } else if fixed_key(rt).is_some() {
            self.term("ret void".to_string()) // P7-1: written to %out by the return statement
        } else if self.is_ext(rt) {
            // G9 A3: explicit output storage; v is an owned value
            self.ins(format!("store {} {}, ptr %out", lty(rt), v.a))?;
            self.term("ret void".to_string())
        } else if rt == "unit" {
            self.term("ret void".to_string())
        } else if crate::intwidth::of(rt).is_some() || matches!(rt, "bool" | "f64") || is_collection(rt) {
            self.term(format!("ret {} {}", lty(rt), v.a))
        } else {
            let g = self.agg(v)?;
            self.term(format!("ret {} {}", lty(rt), g))
        }
    }

    // ---------- statements ----------
    /// Lowers a block into its own scope; true if control can fall out of it
    pub fn run_block(&mut self, stmts: &[Stmt], bind: Vec<(String, Bind)>) -> R<bool> {
        self.run_block_in(stmts, bind, false)
    }

    pub fn run_block_in(&mut self, stmts: &[Stmt], bind: Vec<(String, Bind)>, lp: bool) -> R<bool> {
        self.run_block_with_owner(stmts, bind, lp, None)
    }

    fn run_block_with_owner(&mut self, stmts: &[Stmt], bind: Vec<(String, Bind)>, lp: bool, own: Option<Slot>) -> R<bool> {
        self.push_scope();
        let decls: HashSet<String> = bind.iter().map(|(k, _)| k.clone()).collect();
        if !bind.is_empty() || own.is_some() {
            let sc = self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?;
            for (k, v) in bind {
                sc.names.insert(k, v);
            }
            sc.arrays.extend(own);
        }
        // later[i]: names any statement from i on names
        let mut later: Vec<HashSet<String>> = vec![HashSet::new(); stmts.len() + 1];
        for i in (0..stmts.len()).rev() {
            let mut n = later[i + 1].clone();
            crate::refine::stmt_names(std::slice::from_ref(&stmts[i]), &mut n);
            later[i] = n;
        }
        self.frames.push((decls, HashSet::new(), lp, false));
        for (i, s) in stmts.iter().enumerate() {
            if let Some(fr) = self.frames.last_mut() {
                fr.1 = std::mem::take(&mut later[i + 1]);
                // LG34: the next statement is a return
                fr.3 = i + 1 < stmts.len() && matches!(stmts[i + 1], Stmt::Return(_));
            }
            self.unbox_next = matches!(s, Stmt::Let(l) if self.unbox_let(l, &stmts[i + 1..]));
            self.tail = match s {
                Stmt::Let(l) => self.tail_fill(l, &stmts[i + 1..]),
                _ => None,
            };
            self.whole_var = match s {
                Stmt::Let(l) => Some(&l.value),
                Stmt::Assign(a) => Some(&a.value),
                Stmt::Return(r) => r.value.as_ref(),
                _ => None,
            }
            .and_then(|e| if let Expr::Var(x) = e { Some(x.name.clone()) } else { None });
            if self.frames.len() == 1 {
                self.overwritten_payload(s, stmts.get(i + 1))?;
            }
            self.stmt(s)?;
            self.whole_var = None;
            if let Stmt::Let(l) = s {
                if let Some(fr) = self.frames.last_mut() {
                    fr.0.insert(l.name.clone());
                }
            }
            if self.dead {
                break;
            }
        }
        self.frames.pop();
        self.pop_scope()?;
        Ok(!self.dead)
    }

    /// The next assignment kills the old Option without reading it. At function-block
    /// level no enclosing arm can still borrow its payload. Mark only the binder's
    /// final, whole-value use on each path; the ordinary move lowering empties the payload slot.
    fn overwritten_payload(&mut self, stmt: &Stmt, next: Option<&Stmt>) -> R<()> {
        self.payload_moves.clear();
        let (Stmt::Match(m), Some(Stmt::Assign(a))) = (stmt, next) else { return Ok(()) };
        let Expr::Var(o) = &m.scrutinee else { return Ok(()) };
        if !self.may_take() || a.deref || a.name != o.name {
            return Ok(());
        }
        // SD-LANG-18 audit: `views` is set only while a `ref` local (or a borrowing struct local) is lowered, which may
        // come after this decision (inside the arm); a view of the binder must keep it borrowed, so any such local in
        // the function rules the move out (as may_take does once views is on)
        let mut viewing = false;
        crate::foreign_shim::walk_stmts(&self.f.body, &mut |node| {
            if let crate::foreign_shim::Node::Let(l) = node {
                viewing |= l.borrowed || self.tt.decl(&l.ty).is_some_and(crate::borrowed::borrowing_decl);
            }
        });
        if viewing {
            return Ok(());
        }
        let ty = need_ty(&o.ty)?;
        if !self.record_option(ty) || !self.gmatch_owner(m, g_arg(ty))?.is_some_and(|sl| self.owned_slot(&sl)) {
            return Ok(());
        }
        let mut names = HashSet::new();
        crate::refine::expr_names(&a.value, &mut names);
        if names.contains(&o.name) { return Ok(()); }
        let Some(arm) = m.arms.iter().find(|a| a.ctor == "Some") else { return Ok(()) };
        if let Some(q) = arm.binders.first() {
            self.mark_payload_moves(&arm.body, q);
        }
        Ok(())
    }

    fn mark_payload_moves(&mut self, body: &[Stmt], q: &str) {
        let mut names = HashSet::new();
        for (i, s) in body.iter().enumerate().rev() {
            crate::refine::stmt_names(std::slice::from_ref(s), &mut names);
            if !names.contains(q) { continue; }
            if body[..i].iter().any(|st| matches!(st, Stmt::Let(l) if l.name == q)) { return; }
            let value = match s {
                Stmt::Let(l) if !l.borrowed && l.name != q => &l.value,
                Stmt::Assign(a) if !a.deref && a.name != q => &a.value,
                Stmt::If(branch) => {
                    self.mark_payload_moves(&branch.then, q);
                    self.mark_payload_moves(&branch.els, q);
                    return;
                }
                _ => return, // In particular, a loop may use the payload again.
            };
            if matches!(value, Expr::Var(v) if v.name == q) {
                self.payload_moves.insert(value as *const Expr);
            }
            return;
        }
    }

    /// P3 (the Rust backend's dead_after): the statement being lowered is the last use of local `name`: no later
    /// statement of any enclosing block up to the one declaring it (or binding it, for a match arm) names it, and no
    /// loop body lies between; a parameter is never dead here
    pub fn dead_after(&self, name: &str) -> bool {
        for (decls, later, lp, _) in self.frames.iter().rev() {
            if later.contains(name) {
                return false;
            }
            if decls.contains(name) {
                return true;
            }
            if *lp {
                return false;
            }
        }
        false
    }

    /// LG34 (G-LG33-2, the Rust backend's return_next): the statement after the one being lowered is a return of the
    /// same block that does not name local `name`, so `name` is dead even inside a loop body (control leaves the
    /// function before any later iteration); an owned (take) parameter in scope 0 is never dead here
    pub fn return_next(&self, name: &str) -> bool {
        let Some(fr) = self.frames.last() else { return false };
        if !fr.3 || fr.1.contains(name) {
            return false;
        }
        let Ok(Bind::Slot(v)) = self.lookup(name) else { return false };
        !self.scopes.first().is_some_and(|sc| sc.arrays.iter().any(|y| y.a == v.a))
    }

    fn guard_buffer_elem(&mut self, ty: Option<&str>, value: &str) -> R<()> {
        if self.verified { return Ok(()); }
        let (max, range) = match ty {
            Some(ARRAY_U8) => (255, "u8 0..=255"),
            Some(ARRAY_U16) => (65535, "u16 0..=65535"),
            _ => return Ok(()),
        };
        let ok = self.op(format!("icmp ule i64 {value}, {max}"))?;
        self.guard(&ok, Fail::Elem(value.to_string(), range), false)
    }

    /// --no-verify guards of resize(src, cnt, v): len(src) <= cnt <= 2^40 (0 <= cnt for R-6g9-1's scratch resize of
    /// an inout view source, which may shrink), plus the element range for u8 and u16.
    fn resize_guards(&mut self, src: &V, cnt: &V, v: &V, scratch: bool) -> R<()> {
        if !self.verified {
            let lo = self.op(format!("icmp sle i64 {}, {}", if scratch { "0" } else { src.b.as_str() }, cnt.a))?;
            let hi = self.op(format!("icmp ule i64 {}, 1099511627776", cnt.a))?;
            let ok = self.op(format!("and i1 {}, {}", lo, hi))?;
            self.guard(&ok, Fail::Panic1("pruv_panic_arith", "resize length outside len..2^40".to_string()), false)?;
            self.guard_buffer_elem(src.ty.as_deref(), &v.a)?;
        }
        Ok(())
    }

    /// Apply a self-assigned resize or truncate to an owned local or inout array slot.
    fn regrow_assign(&mut self, name: &str, value: &Expr, sl: &Slot) -> R<bool> {
        let Expr::Call(c) = value else { return Ok(false) };
        if self.cost || sl.k != Kind::Arr || !matches!(c.name.as_str(), "resize" | "truncate") || self.funcs.contains_key(&c.name) {
            return Ok(false);
        }
        let Expr::Var(x) = &c.args[0] else { return Ok(false) };
        if x.name != name {
            return Ok(false);
        }
        if c.name == "truncate" {
            self.truncate_len(c, &sl.b)?;
            return Ok(true);
        }
        let layout = self.slot_layouts.get(&sl.a).copied().unwrap_or(sl.layout);
        let src = self.load(sl)?; // a = ptr, b = len, c = cap
        let (q, cnt, nc) = self.regrow_val(&src, c)?;
        let mut nv = V::with_b(Kind::Arr, q, cnt.a.clone());
        nv.ty = sl.ty.clone();
        nv.layout = layout;
        nv.rng = self.slot_rngs.get(&sl.a).copied().unwrap_or(sl.rng);
        nv.c = Some(nc);
        self.store(sl, &nv)?;
        Ok(true)
    }

    /// Apply a self-assigned resize or truncate to an owned buffer field.
    fn regrow_field(&mut self, st: &FieldAssign, sl: &Slot) -> R<bool> {
        let Expr::Call(c) = &st.value else { return Ok(false) };
        if self.cost || !matches!(c.name.as_str(), "resize" | "truncate") || self.funcs.contains_key(&c.name) {
            return Ok(false);
        }
        let Some(sty) = sl.ty.clone() else { return Ok(false) };
        if !self.is_ext(&sty) || !matches!(self.tt.decl(&sty), Some(TypeDecl::Struct(_))) {
            return Ok(false);
        }
        if !crate::codegen::same_field_path(&c.args[0], &st.name, &st.fields) {
            return Ok(false);
        }
        let mut cty = sty;
        for fname in &st.fields[..st.fields.len() - 1] {
            if !matches!(self.tt.decl(&cty), Some(TypeDecl::Struct(_))) {
                return Ok(false);
            }
            let i = t_field_index(self.tt, &cty, fname, None)?;
            let fds = t_fields(self.tt, &cty, None)?;
            cty = fds.get(i).ok_or_else(|| IDX_ERR.to_string())?.ty.clone();
        }
        let last = st.fields.last().ok_or_else(|| IDX_ERR.to_string())?;
        if !matches!(self.tt.decl(&cty), Some(TypeDecl::Struct(_))) || self.fb(&cty, None, last) {
            return Ok(false);
        }
        let (gp, fty) = self.field_ptr_ty(sl, &st.fields)?;
        if !is_arr_name(&fty) {
            return Ok(false);
        }
        if c.name == "truncate" {
            let length = self.op(format!("getelementptr inbounds {}, ptr {}, i32 0, i32 1", ARR, gp))?;
            self.truncate_len(c, &length)?;
            return Ok(true);
        }
        let ld = self.op(format!("load {}, ptr {}", ARR, gp))?;
        let src = self.unpack(&ld, &fty, false)?;
        let (q, cnt, nc) = self.regrow_val(&src, c)?;
        let mut nv = V::with_b(Kind::Arr, q, cnt.a.clone());
        nv.ty = src.ty.clone();
        nv.c = Some(nc);
        let g = self.agg(&nv)?;
        self.ins(format!("store {} {}, ptr {}", ARR, g, gp))?;
        Ok(true)
    }

    /// Return the block, length and capacity after an in-place resize.
    fn regrow_val(&mut self, src: &V, c: &Call) -> R<(String, V, String)> {
        let cnt = self.ev(&c.args[1], false)?;
        let v = self.ev(&c.args[2], false)?;
        let scratch = self.f.borrows_inout_buffer(&c.args[0]);
        self.resize_guards(src, &cnt, &v, scratch)?;
        let (q, nc) = self.regrow_block(src, &cnt, &v)?;
        Ok((q, cnt, nc))
    }

    /// the regrow helper call of src's element kind for the evaluated, guarded resize(src, cnt, v); returns (new
    /// block, new cap max(cnt, cap))
    // The allocation runtime fills eight-byte cells from an i64 argument.
    fn fill_word(&mut self, v: &V) -> R<String> {
        if v.k == Kind::F64 {
            self.op(format!("bitcast double {} to i64", v.a))
        } else {
            Ok(v.a.clone())
        }
    }

    fn regrow_block(&mut self, src: &V, cnt: &V, v: &V) -> R<(String, String)> {
        let cap = capof(src);
        let q = if src.ty.as_deref() == Some(ARRAY_BOOL) {
            let z = self.op(format!("zext i1 {} to i64", v.a))?;
            self.m.regrow_u8 = true;
            self.op(format!("call ptr @pruv_regrow_u8(ptr {}, i64 {}, i64 {}, i64 {}, i64 {})", src.a, cap, src.b, cnt.a, z))?
        } else if src.ty.as_deref() == Some(ARRAY_U8) {
            self.m.regrow_u8 = true;
            self.op(format!("call ptr @pruv_regrow_u8(ptr {}, i64 {}, i64 {}, i64 {}, i64 {})", src.a, cap, src.b, cnt.a, v.a))?
        } else if buffer_layout(src) != "i64" {
            let size = buffer_size(src);
            self.m.regrow_narrow = true;
            self.op(format!(
                "call ptr @pruv_regrow_narrow(ptr {}, i64 {}, i64 {}, i64 {}, i64 {}, i64 {}, i64 {})",
                src.a, cap, src.b, cnt.a, v.a, size, size
            ))?
        } else {
            self.m.regrow_i64 = true;
            let fill = self.fill_word(v)?;
            self.op(format!("call ptr @pruv_regrow(ptr {}, i64 {}, i64 {}, i64 {}, i64 {fill})", src.a, cap, src.b, cnt.a))?
        };
        let gt = self.op(format!("icmp sgt i64 {}, {}", cnt.a, cap))?;
        let nc = self.op(format!("select i1 {}, i64 {}, i64 {}", gt, cnt.a, cap))?;
        self.update_array_handoff(src, &q, &nc)?;
        Ok((q, nc))
    }

    fn update_array_handoff(&mut self, src: &V, data: &str, cap: &str) -> R<()> {
        if self.m.tuple_handoffs || self.m.enum_handoffs && src.ty.as_deref() == Some(ARRAY_U8) {
            let size = buffer_size(src);
            let bytes = if size == 1 { cap.to_owned() } else { self.op(format!("mul i64 {cap}, {size}"))? };
            self.ins(format!("call void @pruv_handoff_update(ptr {}, ptr {data}, i64 {bytes})", src.a))?;
        }
        Ok(())
    }

    fn truncate_guard(&mut self, old_len: &str, new_len: &str) -> R<()> {
        let ok = self.op(format!("icmp ule i64 {new_len}, {old_len}"))?;
        self.guard(&ok, Fail::Panic1("pruv_panic_arith", "truncate length outside 0..len".into()), false)
    }

    fn truncate_len(&mut self, c: &Call, length: &str) -> R<()> {
        let cnt = self.ev(&c.args[1], false)?;
        if !self.verified {
            let old_len = self.op(format!("load i64, ptr {length}"))?;
            self.truncate_guard(&old_len, &cnt.a)?;
        }
        self.ins(format!("store i64 {}, ptr {length}", cnt.a))
    }

    fn array_grow_stmt(&mut self, c: &Call) -> R<V> {
        let Expr::InoutArg(dest) = &c.args[0] else { return Err("missing inout place".into()); };
        let slot = if let Expr::Var(var) = dest.expr.as_ref() {
            let Bind::Slot(slot) = self.lookup(&var.name)? else { return Err("array needs owned storage".into()); };
            slot
        } else {
            let ptr = self.inout_place_ptr(&dest.expr)?;
            self.array_slot(ptr, need_ty(&dest.ty)?)?
        };
        let src = self.load(&slot)?;
        if c.name == "arr_truncate" {
            // SD-LANG-37 (R-6g4-7): `Vec::truncate` on the place: the block and capacity stay, the length is
            // min(n, len); scalar elements, nothing to drop
            let cnt = self.ev(&c.args[1], false)?;
            if !self.verified {
                let ok = self.op(format!("icmp sge i64 {}, 0", cnt.a))?;
                self.guard(&ok, Fail::RequiresFreed("arr_truncate".into(), "n >= 0".into()), false)?;
            }
            let less = self.op(format!("icmp slt i64 {}, {}", cnt.a, src.b))?;
            let len = self.op(format!("select i1 {less}, i64 {}, i64 {}", cnt.a, src.b))?;
            self.ins(format!("store i64 {len}, ptr {}", slot.b))?;
            return Ok(V::unit());
        }
        let fixed_src = if c.name == "arr_append" {
            expr_ty(&c.args[1]).as_ref().and_then(|t| {
                let t = crate::gtype::GType::from_key(t);
                t.fixed_parts().and_then(|(el, n)| crate::gtype::GType::array_of(el).map(|b| (b.to_key(), n, *el == crate::gtype::GType::i64())))
            })
        } else {
            None
        };
        // SD-LANG-16 (R-6g4-6a, gap 61): a fixed `[T; N]` source is read in place from its storage
        let value = if let Some((key, n, wide)) = fixed_src {
            // SD-LANG-17 (A9): a field of a record in a slot is read at its own address, not spilled whole
            let slot_field = match crate::check::field_place(&c.args[1]) {
                (Expr::Var(r), path) if !path.is_empty() => match self.lookup(&r.name)? {
                    Bind::Slot(sl) => Some(self.field_ptr_ty(&sl, &path)?.0),
                    Bind::Ssa(_) => None,
                },
                _ => None,
            };
            let ptr = match slot_field {
                Some(p) => p,
                None => self.fixed_ptr(&c.args[1])?,
            };
            let mut v = src.clone();
            v.a = ptr;
            v.b = n.to_string();
            v.ty = Some(key);
            v.rng = None;
            if wide {
                v.layout = "i64";
            }
            v
        } else {
            self.ev(&c.args[1], false)?
        };
        let push = c.name == "arr_push";
        // LB6 SX (R-6g5-5): arr_push stores k values in order
        let mut values = Vec::new();
        if push {
            values.push(value.a.clone());
            for x in &c.args[2..] {
                values.push(self.ev(x, false)?.a);
            }
        }
        let append = if c.name == "arr_append" {
            Some((self.ev(&c.args[2], false)?.a, self.ev(&c.args[3], false)?.a))
        } else {
            None
        };
        if push {
            // R-6g4-2a: the 2^40 length stop is emitted in verified code too (hand capacity overflow stop)
            let ok = self.op(format!("icmp ule i64 {}, {}", src.b, 1099511627776i64 - values.len() as i64))?;
            self.guard(&ok, Fail::Panic1("pruv_panic_arith", "arr_push length exceeds 2^40".into()), false)?;
        }
        if !self.verified {
            if let Some((start, count)) = &append {
                let remaining = self.op(format!("sub i64 {}, {count}", value.b))?;
                let start_ok = self.op(format!("icmp sge i64 {start}, 0"))?;
                let count_ok = self.op(format!("icmp sge i64 {count}, 0"))?;
                let end_ok = self.op(format!("icmp sle i64 {start}, {remaining}"))?;
                let ok = self.op(format!("and i1 {start_ok}, {count_ok}"))?;
                let ok = self.op(format!("and i1 {ok}, {end_ok}"))?;
                self.guard(&ok, Fail::Oob(start.clone(), value.b.clone()), false)?;
                let remaining = self.op(format!("sub i64 1099511627776, {}", src.b))?;
                let ok = self.op(format!("icmp sle i64 {count}, {remaining}"))?;
                self.guard(&ok, Fail::Panic1("pruv_panic_arith", "arr_append length exceeds 2^40".into()), false)?;
            } else if push {
                for v in &values {
                    self.guard_buffer_elem(src.ty.as_deref(), v)?;
                }
            } else {
                let ok = self.op(format!("icmp ule i64 {}, 1099511627776", value.a))?;
                self.guard(&ok, Fail::Panic1("pruv_panic_arith", "arr_reserve length outside 0..2^40".into()), false)?;
            }
        }
        let pushed = values.len().to_string();
        let added = if push { &pushed } else if let Some((_, count)) = &append { count } else { &value.a };
        let need = self.op(format!("add i64 {}, {added}", src.b))?;
        // Reserve permits len + n > 2^40. Reserving through the limit still leaves
        // room for every length reachable by a subsequent push or append.
        let need = if push || append.is_some() { need } else { self.bounded_capacity(&need)? };
        let cap = capof(&src);
        let grow = self.op(format!("icmp ult i64 {cap}, {need}"))?;
        let before = self.cur.clone();
        let regrow = self.label("regrow");
        let done = self.label("grown");
        self.condbr(&grow, &regrow, &done)?;
        self.place(&regrow);
        let newcap = if push || append.is_some() {
            let double = self.op(format!("mul i64 {cap}, 2"))?;
            let double = self.bounded_capacity(&double)?;
            let enough = self.op(format!("icmp uge i64 {double}, {need}"))?;
            let target = self.op(format!("select i1 {enough}, i64 {double}, i64 {need}"))?;
            let enough = self.op(format!("icmp uge i64 {target}, 4"))?;
            self.op(format!("select i1 {enough}, i64 {target}, i64 4"))?
        } else {
            need.clone()
        };
        let ty = elem_ir(&src);
        let size = buffer_size(&src);
        self.m.raw_regrow = true;
        let newptr = self.op(format!("call ptr @pruv_regrow_v2(ptr {}, i64 {cap}, i64 {newcap}, i64 {size}, i64 {size})", src.a))?;
        self.update_array_handoff(&src, &newptr, &newcap)?;
        self.ins(format!("store ptr {newptr}, ptr {}", slot.a))?;
        self.ins(format!("store i64 {newcap}, ptr {}", need_c(&slot.c)?))?;
        self.br(&done)?;
        self.place(&done);
        if push || append.is_some() {
            let ptr = self.op(format!("phi ptr [ {}, %{before} ], [ {newptr}, %{regrow} ]", src.a))?;
            let dst = self.op(format!("getelementptr inbounds {ty}, ptr {ptr}, i64 {}", src.b))?;
            if let Some((start, count)) = append {
                let src_ty = elem_ir(&value);
                let inp = self.op(format!("getelementptr inbounds {src_ty}, ptr {}, i64 {start}", value.a))?;
                if ty == src_ty {
                    let size_bytes = if size == 1 { count } else { self.op(format!("mul nuw nsw i64 {count}, {size}"))? };
                    self.ins(format!("call void @llvm.memcpy.p0.p0.i64(ptr {dst}, ptr {inp}, i64 {size_bytes}, i1 false)"))?;
                } else {
                    self.append_widen(&dst, &inp, &count)?;
                }
            } else {
                for (i, v) in values.into_iter().enumerate() {
                    let elem = if src.ty.as_deref() == Some(ARRAY_BOOL) {
                        self.op(format!("zext i1 {v} to i8"))?
                    } else if !matches!(ty, "i64" | "double") {
                        self.op(format!("trunc i64 {v} to {ty}"))?
                    } else {
                        v
                    };
                    let at = if i == 0 { dst.clone() } else { self.op(format!("getelementptr inbounds {ty}, ptr {dst}, i64 {i}"))? };
                    self.ins(format!("store {ty} {elem}, ptr {at}"))?;
                }
            }
            self.ins(format!("store i64 {need}, ptr {}", slot.b))?;
        }
        Ok(V::unit())
    }

    fn append_widen(&mut self, dst: &str, src: &str, count: &str) -> R<()> {
        let pre = self.cur.clone();
        let lp = self.label("append.loop");
        let done = self.label("append.end");
        let empty = self.op(format!("icmp eq i64 {count}, 0"))?;
        self.condbr(&empty, &done, &lp)?;
        self.place(&lp);
        let i = self.tmp();
        let next = self.tmp();
        self.ins(format!("{i} = phi i64 [ 0, %{pre} ], [ {next}, %{lp} ]"))?;
        let inp = self.op(format!("getelementptr inbounds i8, ptr {src}, i64 {i}"))?;
        let out = self.op(format!("getelementptr inbounds i64, ptr {dst}, i64 {i}"))?;
        let byte = self.op(format!("load i8, ptr {inp}"))?;
        let value = self.op(format!("zext i8 {byte} to i64"))?;
        self.ins(format!("store i64 {value}, ptr {out}"))?;
        self.ins(format!("{next} = add nuw nsw i64 {i}, 1"))?;
        let end = self.op(format!("icmp eq i64 {next}, {count}"))?;
        self.condbr(&end, &done, &lp)?;
        self.place(&done);
        Ok(())
    }

    /// LG37 (G-DB56-4, G-DB49-2): the owned local arrays a `str_from_utf8(x)` or `resize(x, n, v)` anywhere in the
    /// expression e of a let / assignment / expression statement / return takes at their last use: x is named once
    /// in the statement (so nothing reads it after the take), is not the assigned target, and is dead after the
    /// statement (dead_after, return_next, or the statement is a return).  x is an owned array slot (a local, or a take
    /// parameter the function owns at a return; not a borrowed or inout parameter, reference, pinned or stack local); for str_from_utf8 also an array payload binder of a consuming match (as
    /// move_src).  The str_from_utf8 lowering then hands x's block and cap to the str, the resize lowering grows x's
    /// block in place (realloc) instead of a fresh block plus a prefix copy.
    fn nested_moves(&self, e: &Expr, target: Option<&str>, ret: bool) -> HashSet<String> {
        self.nested_moves_all(&[e], target, ret)
    }

    /// LG37: nested_moves over several operands of one statement (an element store's index and value), the names
    /// counted across all of them
    fn nested_moves_all(&self, es: &[&Expr], target: Option<&str>, ret: bool) -> HashSet<String> {
        let mut out = HashSet::new();
        if !self.may_take() {
            return out;
        }
        fn walk<'a>(x: &'a Expr, counts: &mut HashMap<String, usize>, calls: &mut Vec<&'a Call>) {
            match x {
                Expr::Var(v) => *counts.entry(v.name.clone()).or_insert(0) += 1,
                Expr::Move(v) => *counts.entry(v.name.clone()).or_insert(0) += 1,
                Expr::Call(c) if matches!(c.args.first(), Some(Expr::Var(_)))
                    && ((c.name == "str_from_utf8" && c.args.len() == 1) || (c.name == "resize" && c.args.len() == 3)) => {
                    calls.push(c)
                }
                _ => {}
            }
            for k in crate::refine::kids(x) {
                walk(k, counts, calls);
            }
        }
        let mut counts: HashMap<String, usize> = HashMap::new();
        let mut calls: Vec<&Call> = Vec::new();
        for e in es {
            walk(e, &mut counts, &mut calls);
        }
        for c in calls {
            let Some(Expr::Var(x)) = c.args.first() else { continue };
            let n = &x.name;
            if Some(n.as_str()) == target || counts.get(n) != Some(&1) {
                continue;
            }
            match self.lookup(n) {
                Ok(Bind::Ssa(v)) => {
                    if c.name == "str_from_utf8" && v.k == Kind::Arr && v.mv.as_ref().is_some_and(|m| m.3) {
                        let nxt = self.frames.last().is_some_and(|fr| fr.3 && !fr.1.contains(n));
                        if ret || nxt || self.dead_after(n) {
                            out.insert(n.clone());
                        }
                    }
                }
                Ok(Bind::Slot(v)) => {
                    if (ret || self.dead_after(n) || self.return_next(n)) && v.k == Kind::Arr && self.owned_slot(&v) {
                        out.insert(n.clone());
                    }
                }
                Err(_) => {}
            }
        }
        out
    }

    /// Every last-use take (move_src, take_src, nested_moves, ret_takable) is on: not a cost build, and R-6g9-1 no
    /// `ref` local (nor R-6g9-2 borrowing struct local) in the function, since a live view may read the array (local or field) a take would move, shrink,
    /// regrow or free
    fn may_take(&self) -> bool {
        !self.cost && !self.views
    }

    /// P3 (the Rust backend's last_copy): a let / assignment `y = copy(x)` at the last use of x moves x when x is an
    /// owned local array, or an array payload binder of a match on an owned extended local that is dead after the
    /// match; returns {x} (the copy lowering then takes the value and empties its owner), else an empty set
    pub fn move_src(&self, name: &str, e: &Expr) -> HashSet<String> {
        let mut out = HashSet::new();
        if !self.may_take() {
            return out;
        }
        let Expr::Call(c) = e else { return out };
        if (c.name == "truncate" && c.args.len() == 2) || (c.name == "str_from_utf8" && c.args.len() == 1) {
            // LG33: truncate(x, m) / str_from_utf8(x) of an owned local array at its last use moves x
            let Expr::Var(x) = &c.args[0] else { return out };
            let mut m_names: HashSet<String> = HashSet::new();
            if c.name == "truncate" {
                crate::refine::expr_names(&c.args[1], &mut m_names);
            }
            if x.name == name || m_names.contains(&x.name) {
                return out;
            }
            if let Ok(Bind::Ssa(v)) = self.lookup(&x.name) {
                // LG35 (G-LG34-1): the array payload binder of a match arm on an owned extended local (the Rust
                // backend's consuming match binds the payload Vec by value): at its last use the binder takes the
                // payload block and the owner's field is emptied, so the enum cleanup frees null. The owner must be
                // dead after the match (own_dead: the Rust backend then matches by value, `match p`), and the binder
                // dead after the statement or the next statement a return that does not name it (its last_copy)
                if v.k == Kind::Arr && v.mv.as_ref().is_some_and(|m| m.3) {
                    let nxt = self.frames.last().is_some_and(|fr| fr.3 && !fr.1.contains(&x.name));
                    if nxt || self.dead_after(&x.name) {
                        out.insert(x.name.clone());
                    }
                }
                return out;
            }
            if !(self.dead_after(&x.name) || self.return_next(&x.name)) {
                return out;
            }
            if let Ok(Bind::Slot(v)) = self.lookup(&x.name) {
                if v.k == Kind::Arr && self.owned_slot(&v) {
                    out.insert(x.name.clone());
                }
            }
            return out;
        }
        if c.name != "copy" || c.args.len() != 1 {
            return out;
        }
        if let Expr::FieldAccess(fa) = &c.args[0] {
            // copy(v.f) of an unboxed array field of an owned extended struct local v at its last use moves the
            // field out of v (the Rust backend's last_copy); v's cleanup then frees the emptied field as null
            let Expr::Var(b) = &*fa.base else { return out };
            if b.name == name || !self.dead_after(&b.name) {
                return out;
            }
            if let Ok(Bind::Slot(v)) = self.lookup(&b.name) {
                let Some(ty) = v.ty.as_deref() else { return out };
                if v.k == Kind::Agg && self.is_ext(ty) && self.owned_slot(&v)
                    && matches!(t_decl(self.tt, ty), Ok(TypeDecl::Struct(_)))
                {
                    let fd = t_field_index(self.tt, ty, &fa.field, None)
                        .and_then(|i| t_fields(self.tt, ty, None).map(|fs| fs.get(i).cloned()));
                    if let Ok(Some(fd)) = fd {
                        if is_arr_name(&fd.ty) && !fd.borrowed && !self.fb(ty, None, &fd.name) {
                            out.insert(b.name.clone());
                        }
                    }
                }
            }
            return out;
        }
        let Expr::Var(x) = &c.args[0] else { return out };
        if x.name == name || !self.dead_after(&x.name) {
            return out;
        }
        match self.lookup(&x.name) {
            Ok(Bind::Slot(v)) if v.k == Kind::Arr && self.owned_slot(&v) => {
                out.insert(x.name.clone());
            }
            Ok(Bind::Ssa(v)) if v.k == Kind::Arr && v.mv.as_ref().is_some_and(|m| m.3) => {
                out.insert(x.name.clone());
            }
            _ => {}
        }
        out
    }

    /// P3: empty the owner of array local `name` that a move_src lowering takes: its slot, or for a match payload
    /// binder (V.mv) the owner enum's payload field, so the owner's cleanup frees null
    fn take_array(&mut self, name: &str) -> R<()> {
        match self.lookup(name)? {
            Bind::Slot(x) => self.empty_array_slot(&x),
            Bind::Ssa(x) => {
                let (sl, vn, k, _) = (*x.mv.clone().ok_or_else(|| IDX_ERR.to_string())?).clone();
                let g = g9_field_gep(self, need_ty(&sl.ty)?, &sl.a, Some(&vn), k)?;
                self.ins(format!("store {} zeroinitializer, ptr {}", ARR, g))
            }
        }
    }

    fn empty_array_slot(&mut self, x: &V) -> R<()> {
        self.ins(format!("store ptr null, ptr {}", x.a))?;
        self.ins(format!("store i64 0, ptr {}", x.b))?;
        self.ins(format!("store i64 0, ptr {}", need_c(&x.c)?))
    }

    /// P3: the value of copy(x) when x moves instead (a return candidate or a move_src name), else None
    pub fn copy_move(&mut self, e: &Expr) -> R<Option<V>> {
        if let Expr::FieldAccess(fa) = e {
            if let Expr::Var(b) = &*fa.base {
                if self.moving.contains(&b.name) {
                    // move_src: an owned struct slot; the field moves out and is emptied
                    let Bind::Slot(sl) = self.lookup(&b.name)? else { return Err(IDX_ERR.to_string()) };
                    let ty = need_ty(&sl.ty)?.to_string();
                    let tt = self.tt;
                    let i = t_field_index(tt, &ty, &fa.field, None)?;
                    let ft = t_fields(tt, &ty, None)?.get(i).ok_or_else(|| IDX_ERR.to_string())?.ty.clone();
                    let gp = g9_gep(self, &lty(&ty), &sl.a, i)?;
                    let x = self.op(format!("load {}, ptr {}", ARR, gp))?;
                    self.ins(format!("store {} zeroinitializer, ptr {}", ARR, gp))?;
                    return Ok(Some(self.unpack(&x, &ft, false)?));
                }
            }
        }
        let Expr::Var(n) = e else { return Ok(None) };
        let rc = self.ret_cand.contains(&n.name);
        if !rc && !self.moving.contains(&n.name) {
            return Ok(None);
        }
        match self.lookup(&n.name)? {
            Bind::Slot(x) => {
                let v = self.load(&x)?;
                if rc {
                    self.ret_moved.insert(x.a.clone(), None); // the return's cleanup skips the slot
                } else {
                    self.empty_array_slot(&x)?;
                }
                Ok(Some(v))
            }
            Bind::Ssa(x) => {
                let (sl, vn, k, _) = (*x.mv.clone().ok_or_else(|| IDX_ERR.to_string())?).clone();
                if rc {
                    let mut ks = match self.ret_moved.get(&sl.a) {
                        Some(Some((_, p))) => p.clone(),
                        _ => HashSet::new(),
                    };
                    ks.insert(k);
                    self.ret_moved.insert(sl.a.clone(), Some((vn, ks)));
                } else {
                    let g = g9_field_gep(self, need_ty(&sl.ty)?, &sl.a, Some(&vn), k)?;
                    self.ins(format!("store {} zeroinitializer, ptr {}", ARR, g))?;
                }
                Ok(Some(x))
            }
        }
    }

    pub fn body(&mut self) -> R<()> {
        self.bind_params()?;
        let f = self.f;
        if self.cost {
            let args = ir_params(f, self.tt, &self.m.resize_params).iter().filter(|(_, n)| n != "%out")
                .map(|(t, n)| format!("{} {}", t, n)).collect::<Vec<_>>().join(", ");
            self.cost_bound = self.op(format!("call i128 @{}__pruv_cost({})", mangle(&f.name), args))?;
            self.allocas.push("%cost.spent = alloca i128".into());
            self.ins("store i128 0, ptr %cost.spent".into())?;
        }
        let falls = self.run_block(&f.body, Vec::new())?;
        if falls {
            if f.ret == "unit" {
                if self.cost { self.cost_check(&V::unit())?; }
                // G6 A3: owned (take) parameters; empty for every other program
                let arrays = self.scopes.first().map(|s| s.arrays.clone()).ok_or_else(|| IDX_ERR.to_string())?;
                self.free_scope(&arrays)?;
                self.emit_ret(&V::unit())?;
            } else {
                self.term("unreachable".to_string())?;
            }
        }
        Ok(())
    }

    /// P3-S1: `let x: [E] = alloc(C, v)` on the stack: an entry-block alloca of C elements,
    /// filled every time the declaration runs: @llvm.memset for byte elements (size 1) and literal-zero fills,
    /// pruv_fill_v2 otherwise, and nothing for length 0; the slot is not owned, so nothing is ever freed.
    fn stack_let(&mut self, x: &Let) -> R<()> {
        let n = self.m.stack.length(x);
        self.begin_temps();
        // n is a literal (no code); the fill value is evaluated here, once
        let fill = match &x.value {
            Expr::Call(c) if c.name == "alloc" => &c.args[1],
            _ => return Err("llvmgen: stack array without alloc".to_string()),
        };
        self.moving = self.nested_moves(&x.value, Some(&x.name), false); // LG37: a last-use take inside the fill value
        let v = self.ev(fill, false);
        self.moving.clear();
        let v = v?;
        let val: String;
        let layout: &'static str;
        let mut rng: Option<(i128, i128)> = None;
        let size: usize;
        let ety: String;
        if x.ty == "array_bool" {
            val = v.a.clone(); // i1; widened to the fill byte below (no code at all when n == 0)
            layout = "i64"; size = 1; ety = "i8".to_string();
        } else if x.ty == ARRAY_U16 {
            self.guard_buffer_elem(Some(&x.ty), &v.a)?;
            val = v.a.clone();
            layout = "u16"; size = 2; ety = "i16".to_string();
        } else if x.ty == ARRAY_U8 {
            self.guard_buffer_elem(Some(&x.ty), &v.a)?;
            val = v.a.clone();
            layout = "i64"; size = 1; ety = "i8".to_string();
        } else {
            layout = self.m.storage.layout_of(x);
            rng = self.m.storage.range_of(x);
            size = elem_size(layout);
            val = v.a.clone();
            ety = format!("i{}", size * 8);
        }
        let sl = self.new_slot(&x.name, &x.ty)?;
        let buf = format!("{}.stk", &sl.a[..sl.a.len() - 2]);
        self.allocas.push(format!("{} = alloca [{} x {}], align {}", buf, n, ety, size));
        if n == 0 {
            // nothing to fill
        } else if size == 1 {
            let byte = if x.ty == "array_bool" {
                self.op(format!("zext i1 {} to i8", val))?
            } else {
                self.op(format!("trunc i64 {} to i8", val))?
            };
            self.ins(format!("call void @llvm.memset.p0.i64(ptr align 1 {}, i8 {}, i64 {}, i1 false)", buf, byte, n))?;
        } else if val == "0" {
            self.ins(format!("call void @llvm.memset.p0.i64(ptr align {} {}, i8 0, i64 {}, i1 false)", size, buf, n * size))?;
        } else {
            self.m.fill = true;
            self.ins(format!("call void @pruv_fill_v2(ptr {}, i64 {}, i64 {}, i64 {})", buf, n, val, size))?;
        }
        let mut av = V::with_b(Kind::Arr, buf, n.to_string());
        av.ty = elem_ty(&x.ty);
        av.layout = layout;
        av.rng = rng;
        self.store(&sl, &av)?;
        let sc = self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?;
        sc.names.insert(x.name.clone(), Bind::Slot(sl));
        self.end_temps()
    }

    fn place_ptr(&mut self, place: &Expr) -> R<String> {
        Ok(self.place_ptr_byte(place)?.0)
    }

    /// The address of a place and (GAPFIX14C3-L1) an i1 that is true when the storage there is a bool byte (an array
    /// element) rather than an i1 (a field or variable): the constant `true` / `false` when both arms agree
    fn place_ptr_byte(&mut self, place: &Expr) -> R<(String, String)> {
        if let Expr::Call(c) = place {
            if crate::ast::PlaceIf::matches(c) {
                let cond = self.ev(&c.args[0], false)?;
                let then = self.label("pthen");
                let els = self.label("pelse");
                let end = self.label("pend");
                self.condbr(&cond.a, &then, &els)?;
                self.place(&then);
                self.begin_temps();
                let (a, fa) = self.place_ptr_byte(&c.args[1])?;
                self.end_temps()?;
                let pa = self.cur.clone();
                self.br(&end)?;
                self.place(&els);
                self.begin_temps();
                let (b, fb) = self.place_ptr_byte(&c.args[2])?;
                self.end_temps()?;
                let pb = self.cur.clone();
                self.br(&end)?;
                self.place(&end);
                let p = self.op(format!("phi ptr [ {a}, %{pa} ], [ {b}, %{pb} ]"))?;
                let f = if fa == fb { fa } else { self.op(format!("phi i1 [ {fa}, %{pa} ], [ {fb}, %{pb} ]"))? };
                return Ok((p, f));
            }
        }
        let base = if let Expr::Index(i) = place { i.array.as_ref() } else { place };
        let (root, path) = crate::check::field_place(base);
        let Expr::Var(root) = root else { return Err("invalid place root".into()) };
        let binding = self.lookup(&root.name)?;
        if let Expr::Index(i) = place {
            let arr = match binding {
                Bind::Ssa(v) if path.is_empty() => v,
                Bind::Slot(slot) if path.is_empty() => self.load(&slot)?,
                Bind::Slot(slot) => {
                    let (ptr, ty) = self.field_ptr_ty(&slot, &path)?;
                    let (data, len) = g9_pair(self, &ptr)?;
                    let mut arr = V::with_b(Kind::Arr, data, len);
                    arr.ty = elem_ty(&ty);
                    arr
                }
                _ => return Err(format!("llvmgen: place binding of non-slot {}", root.name)),
            };
            if buffer_layout(&arr) != "i64" {
                return Err(format!("llvmgen: place binding into a narrowed array {}", root.name));
            }
            let index = self.ev(&i.index, false)?;
            return Ok((self.index_ptr(&arr, &index)?, "true".into()));
        }
        let Bind::Slot(slot) = binding else {
            return Err(format!("llvmgen: place binding of non-slot {}", root.name));
        };
        if !path.is_empty() {
            return Ok((self.field_ptr_ty(&slot, &path)?.0, "false".into()));
        }
        let byte = match slot.layout {
            "i8" if slot.k == Kind::I1 => "true".to_string(),
            "dyn" => slot.b.clone(),
            _ => "false".to_string(),
        };
        Ok((slot.a, byte))
    }

    pub fn stmt(&mut self, st: &Stmt) -> R<()> {
        match st {
            Stmt::Let(x) if fixed_key(&x.ty).is_some() && x.is_place() => {
                // `let d = inout a` names the same `[N x E]` slot: no copy
                let Expr::InoutArg(arg) = &x.value else { unreachable!() };
                let Expr::Var(place) = &*arg.expr else {
                    // P7-1 B: `inout if c { a } else { b }` or a field path: bind the chosen storage address
                    self.begin_temps();
                    let ptr = self.place_ptr(&arg.expr)?;
                    self.end_temps()?;
                    let sl = self.new_slot(&x.name, &x.ty)?;
                    let slot = Slot { a: ptr, ..sl };
                    self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?
                        .names.insert(x.name.clone(), Bind::Slot(slot));
                    return Ok(());
                };
                let binding = self.lookup(&place.name)?;
                self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?.names.insert(x.name.clone(), binding);
                Ok(())
            }
            Stmt::Let(x) if fixed_key(&x.ty).is_some() => {
                // P7-1: a fixed array lives in its own `[N x E]` slot; copies are memcpy
                self.begin_temps();
                let sl = if let Some(global) = self.fixed_str_table(x) {
                    V::agg(global, &x.ty)
                } else {
                    let sl = self.new_slot(&x.name, &x.ty)?;
                    self.fixed_fill(&sl.a, &x.value)?;
                    sl
                };
                let sc = self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?;
                sc.names.insert(x.name.clone(), Bind::Slot(sl));
                self.end_temps()
            }
            Stmt::Assign(x) if self.fixed_slot(&x.name).is_some() => {
                self.begin_temps();
                let (sl, _) = self.fixed_slot(&x.name).unwrap();
                self.fixed_fill(&sl.a, &x.value)?;
                self.end_temps()
            }
            Stmt::IndexAssign(x) if x.fields.is_empty() && self.fixed_slot(&x.name).is_some() => {
                // index first, then the value, then the store
                self.begin_temps();
                let (sl, f) = self.fixed_slot(&x.name).unwrap();
                let el = f.fixed_parts().unwrap().0.clone();
                let i = self.ev(&x.index, false)?;
                let v = self.ev(&x.value, false)?;
                let g = self.fixed_gep(&f, &sl.a, &i)?;
                let v = self.fixed_elem_value(&el, &v)?;
                self.ins(format!("store {} {}, ptr {}", fixed_elem_ir(&el), v, g))?;
                self.end_temps()
            }
            Stmt::Let(x) if x.borrowed && is_arr_name(&x.ty) => {
                // A ref local holds a view pair without owning the buffer.
                self.begin_temps();
                let v = self.ev_view_if(&x.value)?;
                let sl = self.view_slot(&x.name, &x.ty);
                self.store(&sl, &v)?;
                let sc = self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?;
                sc.names.insert(x.name.clone(), Bind::Slot(sl));
                self.end_temps()
            }
            Stmt::Let(x) if crate::borrowed::option_str_place_view(x) => {
                // SD-LANG-30 (R-6e-31l): `let o: Option<ref str> = P` reads the `Option<String>` slot in place and keeps
                // its tag and the payload's { data, len } (an empty payload on None; nothing is owned or freed)
                self.views = true;
                self.begin_temps();
                let v = self.ev(&x.value, false)?;
                let src = crate::llvmgen::st("option<string>", false);
                let tag = self.unpack_sum_tag("option<string>", false, &v.a)?;
                let data = self.op(format!("extractvalue {src} {}, 1, 0", v.a))?;
                let len = self.op(format!("extractvalue {src} {}, 1, 1", v.a))?;
                // on None the view keeps an empty payload, not the source's bytes
                let data = self.op(format!("select i1 {tag}, ptr {data}, ptr null"))?;
                let len = self.op(format!("select i1 {tag}, i64 {len}, i64 0"))?;
                let dst = format!("{{ i1, {VIEW} }}");
                let a = self.op(format!("insertvalue {dst} undef, i1 {tag}, 0"))?;
                let a = self.op(format!("insertvalue {dst} {a}, ptr {data}, 1, 0"))?;
                let a = self.op(format!("insertvalue {dst} {a}, i64 {len}, 1, 1"))?;
                let sl = self.new_slot(&x.name, &x.ty)?;
                self.store(&sl, &V { a, ..v })?;
                let sc = self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?;
                sc.names.insert(x.name.clone(), Bind::Slot(sl));
                self.end_temps()
            }
            Stmt::Let(x) if x.borrowed && (matches!(self.tt.decl(&x.ty), Some(TypeDecl::Struct(_)))
                || nested_row_elem(&x.ty).is_some()) => {
                // SD-LANG-16 (R-6g9-21): a `ref S` local reads the record in place: a shallow copy of the source's
                // fields that owns nothing (never in the scope's owner list), and no last-use take may move the source.
                // LG7-6 (R-6e-22b): a `ref Vec<T>` row local is the same: a copy of the row header, never dropped
                self.views = true;
                self.begin_temps();
                let v = self.ev(&x.value, false)?;
                let sl = self.new_slot(&x.name, &x.ty)?;
                self.store(&sl, &v)?;
                let sc = self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?;
                sc.names.insert(x.name.clone(), Bind::Slot(sl));
                self.end_temps()
            }
            Stmt::Let(x) if x.is_place() => {
                let Expr::InoutArg(arg) = &x.value else { unreachable!() };
                let kind = vkind(&x.ty);
                if kind == Kind::Arr {
                    if let Expr::Var(place) = &*arg.expr {
                        if self.f.params.iter().any(|p| p.name == place.name && p.mode_pos.is_some()) {
                            // Reuse the data/length pair or the caller-owned resizable slot.
                            let binding = self.lookup(&place.name)?;
                            self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?
                                .names.insert(x.name.clone(), binding);
                            return Ok(());
                        }
                        // P10 (G-B5-R10): a whole local array names the same data/length/cap slot (no copy)
                        if let Bind::Slot(slot) = self.lookup(&place.name)? {
                            // the alias owns nothing: no last-use move may take the slot through it (as a `ref` local)
                            self.views = true;
                            self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?
                                .names.insert(x.name.clone(), Bind::Slot(slot));
                            return Ok(());
                        }
                    } else if !self.is_ext(&x.ty) && !matches!(&*arg.expr, Expr::Index(_) | Expr::Call(_)) {
                        // P10 (G-B5-R10): an array field is its `{ data, len, cap }` storage inside the record
                        self.begin_temps();
                        let ptr = self.place_ptr(&arg.expr)?;
                        let slot = self.array_slot(ptr, &x.ty)?;
                        self.end_temps()?;
                        self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?
                            .names.insert(x.name.clone(), Bind::Slot(slot));
                        return Ok(());
                    }
                }
                if !matches!(kind, Kind::F64 | Kind::I64 | Kind::Narrow(_) | Kind::I1 | Kind::Agg) || self.is_ext(&x.ty) {
                    let ty = crate::gtype::GType::from_key(&x.ty);
                    return Err(e2_diag(x.line, x.col,
                        &format!("a place binding of type {} needs the Rust backend", ty.name)));
                }
                // GAPFIX-14c3 (GAPLLVM1-A1): a bool element of an array is a byte; its place binding reads and writes
                // the byte (load i8 / zext store), never an i1 load of storage written as i8. GAPFIX14C3-L1: a place
                // `if` choosing a byte on one branch and an i1 field on the other carries the choice ("dyn" layout)
                self.begin_temps();
                let (ptr, byte) = self.place_ptr_byte(&arg.expr)?;
                self.end_temps()?;
                let mut slot = Slot::new(kind, ptr);
                slot.ty = Some(x.ty.clone());
                if kind == Kind::I1 {
                    match byte.as_str() {
                        "true" => slot.layout = "i8",
                        "false" => {}
                        _ => {
                            slot.layout = "dyn";
                            slot.b = byte;
                        }
                    }
                }
                self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?
                    .names.insert(x.name.clone(), Bind::Slot(slot));
                Ok(())
            }
            Stmt::Let(x) if self.static_strs.contains(&x.name) && crate::codegen::static_select(&x.value) => {
                // LG7-12 (R-6g8-3): a value `if` / `match` choosing static text joins the chosen arm's read-only
                // `{ ptr, len }`: no copy, nothing registered to free
                self.begin_temps();
                let sel = std::mem::replace(&mut self.static_sel, true);
                let v = self.ev_view_if(&x.value);
                self.static_sel = sel;
                let mut v = v?;
                v.layout = "i8";
                v.ty = Some(STR.into());
                let sl = self.new_slot(&x.name, &x.ty)?;
                self.store(&sl, &v)?;
                let sc = self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?;
                sc.names.insert(x.name.clone(), Bind::Slot(sl));
                self.end_temps()
            }
            Stmt::Let(x) if self.m.stack.contains(x) && !self.resize_slots.contains(&x.name) => self.stack_let(x),
            Stmt::Let(x) if self.m.stack.base.lit(x) && !self.cost
                || matches!(x.value, Expr::StrLit(_)) && self.static_strs.contains(&x.name)
                || self.literal_table_lets.contains(&x.name)
                || matches!(&x.value, Expr::Call(c) if self.funcs.get(&c.name).is_some_and(|g| crate::codegen::static_str_fn(g))) => {
                // P3: a borrowed literal local binds the read-only global directly: no copy, never freed. R-6g9-3: so
                // does a static text local (the checker charged it no alloc), also in a recursive or metered function.
                // R-6g9-19 (L-1): so does the { ptr, len } view a static text fn returns (the checker only lets an
                // immutable `let x: str` bind it, and every read of x borrows)
                self.begin_temps();
                let v = if self.literal_table_lets.contains(&x.name) {
                    let Expr::Call(c) = &x.value else { return Err(IDX_ERR.into()) };
                    let f = self.funcs[&c.name];
                    let mut args = Vec::new();
                    for (param, arg) in f.params.iter().zip(&c.args) {
                        self.read_call_arg(param, arg, &mut args)?;
                    }
                    self.m.used_literal_tables.insert(f.name.clone());
                    let symbol = format!("@{}.literal_view", mangle(&f.name));
                    self.call_view(f, &symbol, &args.join(", "))?
                } else { self.ev(&x.value, false)? };
                let sl = self.new_slot(&x.name, &x.ty)?;
                self.store(&sl, &v)?;
                let sc = self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?;
                sc.names.insert(x.name.clone(), Bind::Slot(sl));
                self.end_temps()
            }
            Stmt::Let(x) if self.unbox_next => {
                // P3 M5: an unboxed String local: the adapter fills an owned str array (null, 0 when empty), no box
                self.unbox_next = false;
                self.begin_temps();
                let Expr::Call(c) = &x.value else { return Err(IDX_ERR.to_string()) };
                let f = self.funcs[&c.name];
                let mut args: Vec<(String, String)> = Vec::new();
                for (a, p) in c.args.iter().zip(&f.params) {
                    args.extend(self.trusted_call_arg(a, &p.ty)?);
                }
                let d = self.g6_out("ptr");
                let l = self.g6_out("i64");
                self.m.g6_unbox.insert(f.name.clone());
                self.m.g6_v2 = true;
                args.push(("ptr".to_string(), d.clone()));
                args.push(("ptr".to_string(), l.clone()));
                self.g6_call(&crate::foreign_shim::unbox_adapter_sym(&f.name), "void", &args)?;
                let dp = self.op(format!("load ptr, ptr {}", d))?;
                let ln = self.op(format!("load i64, ptr {}", l))?;
                let sl = self.new_slot(&x.name, STR)?;
                let mut rv = V::with_b(Kind::Arr, dp, ln);
                rv.ty = Some(STR.to_string());
                self.store(&sl, &rv)?;
                let sc = self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?;
                sc.names.insert(x.name.clone(), Bind::Slot(sl.clone()));
                sc.arrays.push(sl);
                self.end_temps()
            }
            Stmt::Let(x) => {
                // A borrowed table can retain an owner's data pointer across its last named use.
                self.views |= crate::borrowed::key_table(x);
                self.begin_temps();
                self.moving = self.move_src(&x.name, &x.value);
                self.moving.extend(self.nested_moves(&x.value, Some(&x.name), false));
                self.take_let = self.take_src(&x.name, &x.value);
                let v = self.ev(&x.value, true);
                self.moving.clear();
                self.take_let.clear();
                let v = v?;
                let sl = self.new_slot(&x.name, &x.ty)?;
                self.store(&sl, &v)?;
                // an owner released when the scope ends (G9 A3: also an extended local)
                let owner = sl.k == Kind::Arr || sl.k == Kind::Coll || (sl.k == Kind::Agg && self.is_ext_opt(&sl.ty))
                    // SD-LANG-17 (19.31): an `Option<P>` local frees its payload's buffers at scope end
                    || sl.k == Kind::Agg && sl.ty.as_deref().is_some_and(|t| self.ext_option(t));
                let sc = self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?;
                sc.names.insert(x.name.clone(), Bind::Slot(sl.clone()));
                if owner {
                    sc.arrays.push(sl);
                }
                self.end_temps()
            }
            Stmt::Assign(x) => {
                self.begin_temps();
                let binding = self.lookup(&x.name)?;
                if matches!(&binding, Bind::Ssa(v) if v.k == Kind::Arr) {
                    return Err(e2_diag(x.line, x.col,
                        "replacing a fixed-length array place needs a resizable inout parameter"));
                }
                let sl = binding.val().clone();
                let exact = sl.ty.as_deref() == Some("vec<bool>") && self.m.proved_growth
                    && crate::emit_common::exact_bool_map(self.f, self.tt, |n| self.funcs.contains_key(n)).is_some();
                let inout_push = match (&x.value, sl.ty.as_deref().and_then(native_vec_elem)) {
                    (Expr::Call(call), Some(elem)) if call.name == "vec_push" && !self.funcs.contains_key(&call.name)
                        && (exact || !self.owned_slot(&sl) && matches!(binding, Bind::Slot(_)))
                        && matches!(call.args.first(), Some(Expr::Move(m)) if m.name == x.name && m.fields.is_empty()) =>
                            Some((call, elem)),
                    _ => None,
                };
                if let Some((call, elem)) = inout_push {
                    // This path bypasses the ordinary push that registers the allocation helpers.
                    self.m.vec_elems.insert((elem.to_string(), false));
                    let new = self.ev(arg(&call.args, 1)?, true)?;
                    let pending = self.temps.last().map_or(0, Vec::len);
                    if self.vec_slot_owner(&new) {
                        self.temps.last_mut().unwrap().push(new.clone());
                    }
                    let header = self.load(&sl)?;
                    let vec = NativeVec::unpack(self, &header.a, false)?;
                    if self.m.vec_get_checked {
                        let fits = self.op(format!("icmp ult i64 {}, {}", vec.len, 1u64 << 40))?;
                        self.guard(&fits, Fail::RequiresFreed("vec_push".into(), "len(v) < 2^40".into()), false)?;
                    }
                    self.string_charge("vec_push", &vec.len)?;
                    let lt = if elem == "bool" { "i8".into() } else { lty(elem) };
                    let raw = self.vec_slot_value(elem, &new)?;
                    // The existing reserve checked the allocation. Publish each length only after its store.
                    let grown = if exact { vec } else {
                        self.vec_grow(&vec, &sl.a, elem, &lt,
                            Fail::Panic1("pruv_panic_arith", "allocation size overflow".into()), false)?
                    };
                    let slot = grown.slot(self, &lt, &grown.len)?;
                    self.ins(format!("store {lt} {raw}, ptr {slot}"))?;
                    let len = self.op(format!("add i64 {}, 1", grown.len))?;
                    self.vec_set_len(elem, &sl.a, &grown.data, &len)?;
                    self.temps.last_mut().unwrap().truncate(pending);
                    if self.m.foreign_budget.is_some() {
                        let lp = g9_gep(self, ARR, &sl.a, 1)?;
                        let actual = self.op(format!("load i64, ptr {lp}"))?;
                        let ok = self.op(format!("icmp eq i64 {actual}, {len}"))?;
                        self.guard(&ok, Fail::ForeignString(
                            "pruv: foreign ensures violated: vec_push: len(result) == len(v) + 1\n".into()), false)?;
                        let visits = self.op(format!("add i64 {}, {len}", grown.len))?;
                        self.string_charge("vec_push", &visits)?;
                    }
                    return self.end_temps();
                }
                if sl.k == Kind::Arr && sl.c.is_none() {
                    // R-6g9-1: rebinding a view slot: nothing to free
                    let v = self.ev(&x.value, false)?;
                    self.store(&sl, &v)?;
                    return self.end_temps();
                }
                // LG32 (G-DB52-4): x = resize(x, n, v) grows the slot's block in place (realloc), so the old and new blocks are never live together
                // LG37: a last-use take also inside the in-place regrow's operands
                self.moving = self.nested_moves(&x.value, Some(&x.name), false);
                let rg = self.regrow_assign(&x.name, &x.value, &sl);
                if rg.is_err() || rg == Ok(true) {
                    self.moving.clear();
                    rg?;
                    return self.end_temps();
                }
                // the right side is complete and owned before the old value is destroyed
                let ms = self.move_src(&x.name, &x.value);
                self.moving.extend(ms);
                self.take_let = self.take_src(&x.name, &x.value);
                let v = self.ev(&x.value, true);
                self.moving.clear();
                self.take_let.clear();
                let v = v?;
                if sl.k == Kind::Arr {
                    let old = self.load(&sl)?;
                    self.free_val(&old)?;
                } else if sl.k == Kind::Coll {
                    // G6 A3: drop the old value (null when moved out) after the right side
                    self.drop_slot(&sl)?;
                } else if sl.k == Kind::Agg && (self.is_ext_opt(&sl.ty) || sl.ty.as_deref().is_some_and(|t| self.ext_option(t))) {
                    // G9 A3; SD-LANG-17 (19.31): the old payload of an `Option<P>` local too
                    self.drop_agg_slot(need_ty(&sl.ty)?, &sl.a)?;
                }
                self.store(&sl, &v)?;
                self.end_temps()
            }
            Stmt::FieldAssign(x) => {
                self.begin_temps();
                let sl = match self.lookup(&x.name)? {
                    Bind::Slot(s) => s,
                    Bind::Ssa(_) => return Err(format!("llvmgen: field assignment to non-local {}", x.name)),
                };
                // R-6g9-6: replacing a ref field stores its view pair without dropping the old view.
                if x.ref_store && expr_ty(&x.value).as_deref().is_some_and(crate::borrowed::is_view_base) {
                    let v = self.ev(&x.value, false)?;
                    let (ptr, _) = self.field_ptr_ty(&sl, &x.fields)?;
                    let value = self.pack_view(&v)?;
                    self.ins(format!("store {VIEW} {value}, ptr {ptr}"))?;
                    return self.end_temps();
                }
                if expr_ty(&x.value).as_deref().and_then(fixed_key).is_some() {
                    // P7-1 B: an inline `[T; N]` field is filled in place (every element read before the first store)
                    let (gp, _) = self.field_ptr_ty(&sl, &x.fields)?;
                    self.fixed_fill(&gp, &x.value)?;
                    return self.end_temps();
                }
                // LG37: a last-use take anywhere in the right side
                self.moving = self.nested_moves(&x.value, Some(&x.name), false);
                let rg = self.regrow_field(x, &sl);
                if rg.is_err() || rg == Ok(true) {
                    // LG34 (G-LG32-3): x.f = resize(x.f, n, v) grows the field in place
                    self.moving.clear();
                    rg?;
                    return self.end_temps();
                }
                if self.is_ext_opt(&sl.ty) {
                    // G9 A3: owned right side first, then an in-place store along the path
                    let v = self.ev(&x.value, true);
                    self.moving.clear();
                    let v = v?;
                    self.assign_path(&sl, &x.fields, &v)?;
                    return self.end_temps();
                }
                let v = self.ev(&x.value, false);
                self.moving.clear();
                let v = v?;
                let ty = need_ty(&sl.ty)?.to_string();
                if matches!(self.tt.decl(&ty), Some(TypeDecl::Struct(_))) {
                    let (gp, fty) = self.field_ptr_ty(&sl, &x.fields)?;
                    let value = self.pack(&v, &fty, false)?;
                    self.ins(format!("store {} {}, ptr {}", self::st(&fty, false), value, gp))?;
                    return self.end_temps();
                }
                let root = self.load(&sl)?;
                let nv = self.set_path(&root, &ty, &x.fields, &v)?;
                self.store(&sl, &nv)?;
                self.end_temps()
            }
            Stmt::IndexAssign(x) => {
                self.begin_temps();
                let bind = self.lookup(&x.name)?;
                if let Bind::Slot(sl) = &bind {
                    let (ptr, ty) = if x.fields.is_empty() {
                        (sl.a.clone(), sl.ty.clone().unwrap_or_default())
                    } else {
                        self.field_ptr_ty(sl, &x.fields)?
                    };
                    if let Some(elem) = native_vec_elem(&ty) {
                        let lt = if elem == "bool" { "i8".into() } else { lty(elem) };
                        let i = self.ev(&x.index, false)?;
                        let i = self.index_word(i)?.a;
                        let new = self.ev(&x.value, true)?;
                        let pending = self.temps.last().map_or(0, Vec::len);
                        if self.vec_slot_owner(&new) {
                            self.temps.last_mut().unwrap().push(new.clone());
                        }
                        let header = self.op(format!("load {ARR}, ptr {ptr}"))?;
                        let vec = NativeVec::unpack(self, &header, false)?;
                        self.vec_slot_guard(&vec, &i)?;
                        let slot = vec.slot(self, &lt, &i)?;
                        let raw = self.vec_slot_value(elem, &new)?;
                        if self.is_ext(elem) {
                            self.drop_agg_slot(elem, &slot)?;
                        }
                        self.ins(format!("store {lt} {raw}, ptr {slot}"))?;
                        self.temps.last_mut().unwrap().truncate(pending);
                        return self.end_temps();
                    }
                }
                // LG37: a last-use take in either operand, the names counted across both
                self.moving = self.nested_moves_all(&[&x.index, &x.value], Some(&x.name), false);
                let i = self.ev(&x.index, false); // index first, then the value (all modes)
                let v = match &i {
                    Ok(_) => self.ev(&x.value, false),
                    Err(e) => Err(e.clone()),
                };
                self.moving.clear();
                let (i, v) = (i?, v?);
                // G5 A3: an inout parameter is a pointer view (ssa), stored through
                let a = if !x.fields.is_empty() {
                    // LG4: `p.a.b[i] = e`: address of the buffer field along the path from the root slot (a local slot or
                    // the pointer of an inout struct parameter); the data pointer and length are read from it
                    let Bind::Slot(sl) = bind else {
                        return Err(format!("llvmgen: element store through non-local {}", x.name));
                    };
                    let (gp, fty) = self.field_ptr_ty(&sl, &x.fields)?;
                    if let Some(f) = fixed_key(&fty) {
                        // P7-1 B: an inline `[T; N]` field is stored in place
                        let el = f.fixed_parts().unwrap().0.clone();
                        let g = self.fixed_gep(&f, &gp, &i)?;
                        let v = self.fixed_elem_value(&el, &v)?;
                        self.ins(format!("store {} {}, ptr {}", fixed_elem_ir(&el), v, g))?;
                        return self.end_temps();
                    }
                    if crate::gtype::key_is_scalar_vec(&fty) {
                        let header = self.op(format!("load {ARR}, ptr {gp}"))?;
                        V::agg(header, &fty)
                    } else {
                        let dp = self.op(format!("load ptr, ptr {}", gp))?;
                        let lp = self.op(format!("getelementptr inbounds {}, ptr {}, i32 0, i32 1", ARR, gp))?;
                        let ln = self.op(format!("load i64, ptr {}", lp))?;
                        let mut av = V::with_b(Kind::Arr, dp, ln);
                        av.ty = elem_ty(&fty);
                        av
                    }
                } else {
                    match bind {
                        Bind::Ssa(sv) => sv,
                        Bind::Slot(sl) => self.load(&sl)?,
                    }
                };
                let a = self.scalar_vec_view(a)?;
                let g = self.index_ptr(&a, &i)?;
                if a.ty.as_deref() == Some(ARRAY_F64) {
                    self.ins(format!("store double {}, ptr {g}", v.a))?;
                } else if buffer_layout(&a) != "i64" {
                    self.guard_buffer_elem(a.ty.as_deref(), &v.a)?;
                    let ty = elem_ir(&a);
                    let z = self.op(format!("trunc i64 {} to {}", v.a, ty))?;
                    self.ins(format!("store {} {}, ptr {}", ty, z, g))?;
                } else if a.ty.as_deref() == Some(ARRAY_BOOL) {
                    // G2 A5: no value range check
                    let z = self.op(format!("zext i1 {} to i8", v.a))?;
                    self.ins(format!("store i8 {}, ptr {}", z, g))?;
                } else if is_u8_ty(&a.ty) {
                    self.guard_buffer_elem(a.ty.as_deref(), &v.a)?;
                    let b = self.op(format!("trunc i64 {} to i8", v.a))?;
                    self.ins(format!("store i8 {}, ptr {}", b, g))?;
                } else {
                    self.ins(format!("store i64 {}, ptr {}", v.a, g))?;
                }
                self.end_temps()
            }
            Stmt::If(x) => {
                self.begin_temps();
                let c = self.ev(&x.cond, false)?;
                self.end_temps()?;
                let thn = self.label("then");
                let end = self.label("endif");
                let has_else = !x.els.is_empty();
                let els = if has_else { self.label("else") } else { end.clone() };
                self.condbr(&c.a, &thn, &els)?;
                self.place(&thn);
                let mut reach = false;
                let prev = std::mem::replace(&mut self.utf8_ok, crate::codegen::utf8_checked(x));
                if self.run_block(&x.then, Vec::new())? {
                    self.br(&end)?;
                    reach = true;
                }
                self.utf8_ok = prev;
                if has_else {
                    self.place(&els);
                    if self.run_block(&x.els, Vec::new())? {
                        self.br(&end)?;
                        reach = true;
                    }
                } else {
                    reach = true;
                }
                if reach {
                    self.place(&end);
                } else {
                    self.dead = true;
                }
                Ok(())
            }
            Stmt::While(x) if self.cost && x.let_head().is_some() && !self.let_tick => {
                // P8b: a failed `while let` head costs no iteration; arm 0 charges instead (While::cost_let_loop)
                let w = x.cost_let_loop().expect("let head");
                self.let_tick = true;
                let r = self.stmt(&Stmt::While(w));
                self.let_tick = false;
                r
            }
            Stmt::While(x) => {
                let tick = !std::mem::take(&mut self.let_tick);
                let cl = self.label("wcond");
                let bl = self.label("wbody");
                let el = self.label("wend");
                self.br(&cl)?;
                self.place(&cl);
                self.begin_temps();
                let c = self.ev(&x.cond, false)?;
                self.end_temps()?;
                self.condbr(&c.a, &bl, &el)?;
                self.place(&bl);
                if self.cost && tick { self.cost_add("1")?; }
                // P5: a `for` body whose `continue` must still run the synthesized step gets its own step block
                let step = (x.for_head.is_some() && continues_to(&x.body, &x.label, true)).then(|| self.label("wstep"));
                let depth = self.scopes.len();
                self.loops.push((x.label.clone(), step.clone().unwrap_or_else(|| cl.clone()), el.clone(), depth));
                let r = match &step {
                    None => self.run_block_in(&x.body, Vec::new(), true),
                    Some(sl) => {
                        let (last, body) = x.body.split_last().expect("for step");
                        let r = self.run_block_in(body, Vec::new(), true);
                        match r {
                            Ok(falls) => {
                                if falls {
                                    self.br(sl)?;
                                }
                                self.place(sl);
                                self.stmt(last).map(|()| !self.dead)
                            }
                            e => e,
                        }
                    }
                };
                self.loops.pop();
                if r? {
                    self.br(&cl)?;
                }
                self.place(&el);
                if x.bare && !crate::check::leaves_loop(&x.body, x.label.as_deref(), 0) {
                    // SD-LANG-4 (R-6r-4): a bare `loop` no `break` leaves ends the block like a `return`
                    self.term("unreachable".to_string())?;
                }
                Ok(())
            }
            Stmt::Break(j) | Stmt::Continue(j) => {
                let at = match &j.label {
                    None => self.loops.len().checked_sub(1),
                    Some(l) => self.loops.iter().rposition(|(n, _, _, _)| n.as_deref() == Some(l.as_str())),
                }
                .ok_or_else(|| "loop jump without a target loop".to_string())?;
                let (_, cont, end, depth) = self.loops[at].clone();
                // every scope the jump leaves frees its owned values, as a return does
                for i in (depth..self.scopes.len()).rev() {
                    let arrays = self.scopes[i].arrays.clone();
                    self.free_scope(&arrays)?;
                }
                self.br(if matches!(st, Stmt::Break(_)) { &end } else { &cont })
            }
            Stmt::ForMap(w) => self.native_for_map(w),
            Stmt::Return(x) => {
                self.begin_temps();
                let mut v = V::unit();
                let tm = match &x.value {
                    Some(val) => self.truncate_move(val)?,
                    None => None,
                };
                if let (true, Some(val)) = (view_ret(self.f), x.value.as_ref()) {
                    // R-6g9-1: a view result borrows its `from` sources; nothing moves out
                    v = match val {
                        // LG7-4 (R-6g9-24): a value match of views returns the chosen arm's view
                        Expr::Call(c) if crate::ast::ValueMatch::is_view(c) && c.ty.as_deref() == Some(STR) => self.value_match(c, false, true)?,
                        _ => self.ev_text_view(val)?,
                    };
                } else if let (Some(_), Some(val)) = (fixed_key(&self.f.ret), x.value.as_ref()) {
                    // P7-1: the result array is copied into the caller's %out storage
                    self.fixed_fill("%out", val)?;
                } else if let (Some(sl), Some(Expr::Call(c))) = (tm, x.value.as_ref()) {
                    // P2 batch 4: `return truncate(x, m)` of an owned local array: the same pointer with length m moves out
                    let src = self.load(&sl)?;
                    // LG37: a last-use take inside the length
                    self.moving = self.nested_moves(arg(&c.args, 1)?, None, true);
                    let m = self.ev(arg(&c.args, 1)?, false);
                    self.moving.clear();
                    let m = m?;
                    if !self.verified {
                        self.truncate_guard(&src.b, &m.a)?;
                    }
                    // P3: no runtime call: the same pointer with length m moves out and keeps the source cap, so the
                    // eventual free still gets the real allocation size
                    let mut rv = V::with_b(Kind::Arr, src.a.clone(), m.a.clone());
                    rv.ty = src.ty.clone();
                    rv.layout = src.layout;
                    rv.rng = src.rng;
                    rv.c = Some(capof(&src));
                    v = rv;
                    self.ins(format!("store ptr null, ptr {}", sl.a))?;
                    self.ins(format!("store i64 0, ptr {}", sl.b))?;
                    self.ins(format!("store i64 0, ptr {}", need_c(&sl.c)?))?;
                } else if let Some(val0) = &x.value {
                    // LG9 (G-DB15-2): `return x` of a str match binder (the checker admits it only for a consuming
                    // match) is `return copy(x)`, which moves the payload out of the owned scrutinee (ret_movable)
                    let copied;
                    let val = match val0 {
                        Expr::Var(var) if var.ty.as_deref() == Some(STR)
                            && matches!(self.lookup(&var.name), Ok(Bind::Ssa(_))) => {
                            copied = Expr::Call(Call {
                                line: var.line, col: var.col, name: "copy".to_string(), args: vec![val0.clone()],
                                ty: Some(STR.to_string()), targs: None, inst: None, old: None, opaque_c: false, ens_c: false,
                            });
                            &copied
                        }
                        _ => val0,
                    };
                    self.ret_cand = self.ret_movable(val);
                    self.ret_take = self.ret_takable(val);
                    let nm = self.nested_moves(val, None, true);
                    self.moving = nm.difference(&self.ret_cand).cloned().collect();
                    let r = self.ev(val, true);
                    self.moving.clear();
                    v = r?;
                    self.ret_cand.clear();
                    self.ret_take.clear();
                    if v.k == Kind::Arr {
                        if let Expr::Var(var) = val {
                            // When returning a local array out: empty the slot so the cleanup below does not free it
                            let sl = self.lookup(&var.name)?.val().clone();
                            self.ins(format!("store ptr null, ptr {}", sl.a))?;
                            self.ins(format!("store i64 0, ptr {}", sl.b))?;
                            self.ins(format!("store i64 0, ptr {}", need_c(&sl.c)?))?;
                        }
                    }
                }
                if self.cost { self.cost_check(&v)?; }
                self.end_temps()?;
                for i in (0..self.scopes.len()).rev() {
                    let arrays = self.scopes[i].arrays.clone();
                    self.free_scope(&arrays)?;
                }
                self.ret_moved.clear();
                self.emit_ret(&v)
            }
            Stmt::Assert(_) => Ok(()),
            Stmt::Par(p) => self.parallel(p),
            Stmt::ExprStmt(x) => {
                self.begin_temps();
                self.moving = self.nested_moves(&x.expr, None, false);
                let r = self.ev(&x.expr, false);
                self.moving.clear();
                r?;
                self.end_temps()
            }
            Stmt::Match(x) if matches!(&x.scrutinee, Expr::Call(c) if (matches!(c.name.as_str(), "map_get_mut" | "map_take")
                || c.name == "map_get" && native_map_call_ty(c).is_some_and(|ty| matches!(native_map_unit(ty), "record" | "stro")))
                && !self.funcs.contains_key(&c.name) && native_map_call(c).is_some()) => {
                self.native_map_match(x)
            }
            Stmt::Match(x) if matches!(&x.scrutinee, Expr::Call(c) if matches!(c.name.as_str(), "vec_at_mut" | "vec_pop_front")
                && !self.funcs.contains_key(&c.name) && native_vec_call_elem(c).is_some()) => {
                self.native_vec_match(x)
            }
            Stmt::Match(x) if expr_ty(&x.scrutinee).as_deref().is_some_and(owned_sum) => self.owned_match(x),
            // GAPFIX5B-A1 (b): any `Option<P>` over an extended P (also an enum P, e.g. the result of `v.pop()`), not
            // only a record P, holds its fresh scrutinee for the arms; end_temps before the arms freed the payload
            Stmt::Match(x) if expr_ty(&x.scrutinee).as_deref().is_some_and(|t| self.is_ext(t) || self.ext_option(t)) => {
                // G9 A3: the scrutinee is borrowed, never consumed; every temporary it created (a fresh scrutinee, a
                // fresh base of a field path, a fresh argument) is moved into owner slots of a scope that spans all
                // arms, so it lives until the selected arm exits (also through an early return) and is dropped once.
                self.begin_temps();
                let sv = self.ev(&x.scrutinee, false)?;
                let held = self.temps.pop().ok_or_else(|| "pop from empty list".to_string())?;
                self.push_scope();
                let mut scrutinee_owner = None;
                for tv in &held {
                    let sl = self.hold(tv)?;
                    if tv.a == sv.a && tv.ty == sv.ty {
                        scrutinee_owner = Some(sl.clone());
                    }
                    self.scopes.last_mut().ok_or_else(|| IDX_ERR.to_string())?.arrays.push(sl);
                }
                if sv.ty.as_deref().is_some_and(|ty| self.ext_option(ty)) {
                    self.gmatch(x, &sv, scrutinee_owner)?;
                } else {
                    self.user_match(x, &sv)?;
                }
                self.pop_scope()
            }
            Stmt::Match(x) => {
                self.begin_temps();
                let sv = self.ev(&x.scrutinee, false)?;
                self.end_temps()?;
                if sv.k == Kind::Agg && sv.ty.as_deref().map_or(false, is_gopt) {
                    // G3: Option<X>/Result<X>, X != i64
                    return self.gmatch(x, &sv, None);
                }
                if let Some(first) = x.arms.first() {
                    if first.enum_name.is_some() {
                        return self.user_match(x, &sv);
                    }
                }
                let pos = x
                    .arms
                    .iter()
                    .find(|a| a.ctor == "Some" || a.ctor == "Ok")
                    .ok_or_else(|| IDX_ERR.to_string())?;
                let neg = x
                    .arms
                    .iter()
                    .find(|a| a.ctor == "None" || a.ctor == "Err")
                    .ok_or_else(|| IDX_ERR.to_string())?;
                let pl = self.label("armT");
                let nl = self.label("armF");
                let end = self.label("endmatch");
                self.condbr(&sv.a, &pl, &nl)?;
                let mut reach = false;
                for (arm, lbl) in [(pos, &pl), (neg, &nl)] {
                    self.place(lbl);
                    let mut bind: Vec<(String, Bind)> = Vec::new();
                    if let Some(b0) = arm.binders.first() {
                        bind.push((b0.clone(), Bind::Ssa(V::new(Kind::I64, sv.b.clone()))));
                    }
                    if self.run_block(&arm.body, bind)? {
                        self.br(&end)?;
                        reach = true;
                    }
                }
                if reach {
                    self.place(&end);
                } else {
                    self.dead = true;
                }
                Ok(())
            }
        }
    }

    /// match on a user enum: tag switch; payload extraction only inside the arm block; default is unreachable
    pub fn user_match(&mut self, st: &Match, sv: &V) -> R<()> {
        let tt = self.tt;
        let ty = need_ty(&sv.ty)?.to_string();
        let tag = self.tag_of(sv, false)?;
        let mut arms: Vec<(&MatchArm, String)> = Vec::new();
        for a in &st.arms {
            let l = self.label(&format!("arm{}", a.ctor));
            arms.push((a, l));
        }
        let dflt = self.label("matchdef");
        let end = self.label("endmatch");
        // P3: payload binders of a match on an owned extended local that no arm names again may move out on a return
        let mut own: Option<Slot> = None;
        // G-DB16-1: a binder move also needs the owner under cost metering
        if let (Expr::Var(scv), true) = (&st.scrutinee, !self.cost || crate::codegen::match_moves_binder_with(st, &|t| self.is_ext(t))) {
            let bd = self.lookup(&scv.name)?;
            let mut named = HashSet::new();
            for a in &st.arms {
                named.extend(a.binders.iter().cloned());
                crate::refine::stmt_names(&a.body, &mut named);
            }
            if let Bind::Slot(x) = bd {
                if x.k == Kind::Agg && self.owned_slot(&x) && !named.contains(&scv.name) {
                    own = Some(x);
                }
            }
        }
        // an array binder moved by a let / assignment empties its field of the owner, so the owner must be dead too
        // LG35: an enclosing arm's binders still view the payload of a pinned owner, so its fields are never emptied
        let own_dead = match (&own, &st.scrutinee) {
            (Some(_), Expr::Var(scv)) => !self.pinned.contains(&scv.name) && self.dead_after(&scv.name),
            _ => false,
        };
        let saved_pinned = self.pinned.clone();
        // the local a field-path scrutinee (h.e) borrows from is pinned too
        let mut root = &st.scrutinee;
        while let Expr::FieldAccess(fa) = root {
            root = &fa.base;
        }
        if let Expr::Var(v) = root {
            self.pinned.insert(v.name.clone());
        }
        let mut cases: Vec<String> = Vec::new();
        for (a, l) in &arms {
            cases.push(format!("i64 {}, label %{}", t_variant_index(tt, &ty, &a.ctor)?, l));
        }
        self.term(format!("switch i64 {}, label %{} [ {} ]", tag, dflt, cases.join(" ")))?;
        self.place(&dflt);
        self.term("unreachable".to_string())?;
        let mut reach = false;
        for (a, l) in &arms {
            self.place(l);
            let mut bind: Vec<(String, Bind)> = Vec::new();
            let fds = t_fields(tt, &ty, Some(&a.ctor))?;
            for (i, (name, fd)) in a.binders.iter().zip(fds.iter()).enumerate() {
                if crate::check::mutable_variant_vector(st, a, &fd.ty) {
                    // Reallocation must update the header inside the active variant, not a spilled copy.
                    let Expr::Var(root) = &st.scrutinee else { return Err(IDX_ERR.into()) };
                    let base = self.lookup(&root.name)?.val().a.clone();
                    let p = g9_field_gep(self, &ty, &base, Some(&a.ctor), i)?;
                    bind.push((name.clone(), Bind::Slot(V::agg(p, &fd.ty))));
                    continue;
                }
                let mut v = self.getf(sv, &ty, i, fd, Some(&a.ctor), false)?;
                if let Some(o) = &own {
                    if (self.is_ext(&fd.ty) || is_arr_name(&fd.ty) || is_collection(&fd.ty)) && !self.fb(&ty, Some(&a.ctor), &fd.name) {
                        v.mv = Some(Box::new((o.clone(), a.ctor.clone(), i, own_dead)));
                    }
                }
                // P7-1 B: a fixed-array variant field unpacks into fresh storage, which the binder owns as its slot
                if fixed_key(&fd.ty).is_some() {
                    bind.push((name.clone(), Bind::Slot(v)));
                    continue;
                }
                bind.push((name.clone(), Bind::Ssa(v)));
            }
            if self.run_block(&a.body, bind)? {
                self.br(&end)?;
                reach = true;
            }
        }
        self.pinned = saved_pinned;
        if reach {
            self.place(&end);
        } else {
            self.dead = true;
        }
        Ok(())
    }

    // ---------- code expressions ----------
    /// P3 batch 2: ", !range !N" for a load of an element whose declared range is known ("" otherwise; verified builds only)
    fn range_md(&mut self, layout: &str, rng: Option<(i128, i128)>) -> String {
        if !self.verified || !self.facts {
            return String::new();
        }
        let (lo, hi) = match rng {
            Some(r) => r,
            None => return String::new(),
        };
        let w: u32 = match layout { "u8" | "i8" => 8, "u16" | "i16" => 16, "u32" | "i32" => 32, _ => 64 };
        let unsigned = layout.starts_with('u');
        let (min, max): (i128, i128) = if unsigned { (0, (1i128 << w) - 1) } else { (-(1i128 << (w - 1)), (1i128 << (w - 1)) - 1) };
        if lo < min || hi > max || lo > hi || hi - lo + 1 >= (1i128 << w) {
            return String::new();
        }
        let m = 1i128 << w;
        let red = |x: i128| -> i128 {
            let r = x.rem_euclid(m);
            if r >= m / 2 { r - m } else { r }
        };
        let body = format!("i{w} {}, i{w} {}", red(lo), red(hi + 1), w = w);
        let n = match self.m.range_nodes.iter().position(|s| *s == body) {
            Some(n) => n,
            None => {
                self.m.range_nodes.push(body);
                self.m.range_nodes.len() - 1
            }
        };
        format!(", !range !{}", n)
    }

    /// A bool byte of a `[bool]` / fixed bool array as i1 (any nonzero byte is true). GAPFIX-14c3 (GAPLLVM1-A1):
    /// every raw C entry checks its bool bytes (also the `f64` + `[bool]` ones), Pruv stores only `zext i1`, and a place
    /// binding of a bool element reads and writes the byte, so in a verified build the byte is 0 or 1: `!range [0, 2)`.
    /// Under `--no-verify` (also `entry_of` contract code there) the load stays plain.
    fn bool_byte_load(&mut self, g: &str) -> R<String> {
        let md = self.range_md("u8", Some((0, 1)));
        let x8 = self.op(format!("load i8, ptr {g}{md}"))?;
        self.op(format!("icmp ne i8 {}, 0", x8))
    }

    fn narrow_load(&mut self, a: &V, ptr: &str, target: &str) -> R<String> {
        let ty = elem_ir(a);
        let layout = buffer_layout(a);
        let md = self.range_md(layout, a.rng);
        let x = self.op(format!("load {}, ptr {}{}", ty, ptr, md))?;
        self.op(format!("{} {} {} to {}", if layout.starts_with('i') { "sext" } else { "zext" }, ty, x, target))
    }

    /// P7-1 B: `fixed_ptr` in contract form: a field path reads the contract value of its base
    fn cfixed_ptr(&mut self, e: &Expr) -> R<String> {
        match e {
            Expr::FieldAccess(_) | Expr::VariantField(_) => Ok(self.cev(e)?.a),
            // R-6t-4: the payload of an `Option<[T; N]>` is checked for Some and spilled into fresh storage
            Expr::Call(c) if c.name == "some_val" && expr_ty(e).as_deref().and_then(fixed_key).is_some() => {
                let o = self.cev(arg(&c.args, 0)?)?;
                if o.k != Kind::Agg {
                    return Err("llvmgen: some_val of a fixed array needs an Option value".to_string());
                }
                let oty = need_ty(&o.ty)?.to_string();
                let tc = st(&oty, true);
                let tag = self.op(format!("extractvalue {} {}, 0", tc, o.a))?;
                self.guard(&tag, Fail::Panic1("pruv_panic_undefined", "some_val of None".to_string()), false)?;
                let pv = self.op(format!("extractvalue {} {}, 1", tc, o.a))?;
                let ty = expr_ty(e).clone().unwrap_or_default();
                let tmp = format!("%fx{}", self.nslot);
                self.nslot += 1;
                self.allocas.push(format!("{} = alloca {}", tmp, lty(&ty)));
                self.ins(format!("store {} {}, ptr {}", lty(&ty), pv, tmp))?;
                Ok(tmp)
            }
            _ => self.fixed_ptr(e),
        }
    }

    /// P7-1: the storage of a fixed-array expression: a local's own slot, otherwise a fresh temporary filled from it.
    fn fixed_ptr(&mut self, e: &Expr) -> R<String> {
        match e {
            Expr::Var(v) => match self.lookup(&v.name) {
                Ok(Bind::Slot(sl)) => return Ok(sl.a),
                // P7-1 B: a parameter read in a requires check
                Err(_) if self.cenv.contains_key(&v.name) => return Ok(self.cenv[&v.name].a.clone()),
                _ => return Err(format!("llvmgen: fixed array `{}` is not in a slot", v.name)),
            },
            Expr::Call(c) if c.name == ARRAY_LIST || array_repeat_len(&c.name).is_some() => {}
            // P7-1 B: a call result already lives in fresh caller storage
            Expr::Call(_) => return Ok(self.ev(e, false)?.a),
            // P7-1 B: an inline struct field spills into fresh storage
            Expr::FieldAccess(_) => return Ok(self.ev(e, false)?.a),
            _ => return Err("llvmgen: unsupported fixed array expression".to_string()),
        }
        let ty = expr_ty(e).clone().ok_or_else(|| "llvmgen: untyped fixed array".to_string())?;
        let tmp = format!("%fx{}", self.nslot);
        self.nslot += 1;
        self.allocas.push(format!("{} = alloca {}", tmp, lty(&ty)));
        self.fixed_fill(&tmp, e)?;
        Ok(tmp)
    }

    /// P7-1 B: the elements of a fixed-array literal in contract form (`[x; N]` evaluates `x` once).
    fn fixed_lit_cev(&mut self, c: &Call) -> R<Vec<V>> {
        if let Some(n) = array_repeat_len(&c.name) {
            let v = self.cev(arg(&c.args, 0)?)?;
            return Ok((0..n).map(|_| v.clone()).collect());
        }
        let mut vs = Vec::new();
        for a in &c.args {
            vs.push(self.cev(a)?);
        }
        Ok(vs)
    }

    /// Only direct subscripts and lengths may see the table. In particular, keep
    /// private storage if the array itself is copied or passed to another function.
    fn fixed_str_table(&mut self, x: &Let) -> Option<String> {
        let Expr::Call(c) = &x.value else { return None };
        if x.mutable || c.name != ARRAY_LIST || c.args.is_empty()
            || !c.args.iter().all(|a| matches!(a, Expr::StrLit(_))) { return None; }
        let fixed = fixed_key(&x.ty)?;
        if fixed.fixed_parts()?.0.name != "str" { return None; }
        let mut uses = 0;
        let mut reads = 0;
        let local = |e: &Expr| matches!(e, Expr::Var(v) if v.name == x.name);
        crate::foreign_shim::walk_stmts(&self.f.body, &mut |n| {
            if let crate::foreign_shim::Node::Expr(e) = n {
                match e {
                    Expr::Index(i) if local(&i.array) => reads += 1,
                    Expr::Call(c) if c.name == "len" && c.args.len() == 1 && local(&c.args[0]) => reads += 1,
                    _ if local(e) => uses += 1,
                    _ => {}
                }
            }
        });
        if reads != uses { return None; }
        let mut items = Vec::new();
        for a in &c.args {
            let Expr::StrLit(l) = a else { return None };
            let p = self.str_global(&l.value);
            items.push(format!("{STR_CELL} {{ ptr {p}, i64 {} }}", l.value.len()));
        }
        Some(self.m.const_array(format!("{} [{}]", lty(&x.ty), items.join(", "))))
    }

    /// P7-1: write the value of fixed-array expression `e` into `dst`. Every element is computed before the first
    /// store, so `a = [a[1], a[0]]` reads the old `a`.
    fn fixed_fill(&mut self, dst: &str, e: &Expr) -> R<()> {
        let ty = expr_ty(e).clone().ok_or_else(|| "llvmgen: untyped fixed array".to_string())?;
        let f = fixed_key(&ty).ok_or_else(|| format!("llvmgen: not a fixed array: {}", ty))?;
        let (el, n) = f.fixed_parts().unwrap();
        let (el, aty, eir) = (el.clone(), lty(&ty), fixed_elem_ir(el));
        let bytes = n * fixed_elem_bytes(&el);
        match e {
            Expr::Call(c) if c.name == ARRAY_LIST => {
                let mut vs = Vec::new();
                for a in &c.args {
                    let v = self.ev(a, false)?;
                    vs.push(self.fixed_elem_value(&el, &v)?);
                }
                // LG-LLVM-7: a literal of 16 or more integer constants is copied from a private constant (as rustc
                // does), so LLVM can read the constant in place instead of storing every element on each entry.
                let int_elem = matches!(eir.as_str(), "i8" | "i16" | "i32" | "i64") && el.name != "bool";
                if int_elem && n >= 16 && vs.iter().all(|v| v.parse::<i128>().is_ok()) {
                    let items: Vec<String> = vs.iter().map(|v| format!("{eir} {v}")).collect();
                    let g = self.m.const_array(format!("{aty} [{}]", items.join(", ")));
                    self.ins(format!("call void @llvm.memcpy.p0.p0.i64(ptr {dst}, ptr {g}, i64 {bytes}, i1 false)"))?;
                    return Ok(());
                }
                for (k, v) in vs.iter().enumerate() {
                    let g = self.op(format!("getelementptr inbounds {aty}, ptr {dst}, i64 0, i64 {k}"))?;
                    self.ins(format!("store {eir} {v}, ptr {g}"))?;
                }
            }
            Expr::Call(c) if array_repeat_len(&c.name).is_some() => {
                let v = self.ev(arg(&c.args, 0)?, false)?;
                let v = self.fixed_elem_value(&el, &v)?;
                if n == 0 {
                    return Ok(());
                }
                if eir == "i8" {
                    self.ins(format!("call void @llvm.memset.p0.i64(ptr {dst}, i8 {v}, i64 {bytes}, i1 false)"))?;
                    return Ok(());
                }
                // a counted fill loop (LLVM turns it into memset or vector stores)
                let j = format!("%fj{}", self.nslot);
                self.nslot += 1;
                self.allocas.push(format!("{j} = alloca i64"));
                self.ins(format!("store i64 0, ptr {j}"))?;
                let (head, body, end) = (self.label("fxh"), self.label("fxb"), self.label("fxe"));
                self.br(&head)?;
                self.place(&head);
                let k = self.op(format!("load i64, ptr {j}"))?;
                let more = self.op(format!("icmp ult i64 {k}, {n}"))?;
                self.condbr(&more, &body, &end)?;
                self.place(&body);
                let g = self.op(format!("getelementptr inbounds {aty}, ptr {dst}, i64 0, i64 {k}"))?;
                self.ins(format!("store {eir} {v}, ptr {g}"))?;
                let k1 = self.op(format!("add nuw i64 {k}, 1"))?;
                self.ins(format!("store i64 {k1}, ptr {j}"))?;
                self.br(&head)?;
                self.place(&end);
            }
            _ => {
                let src = self.fixed_ptr(e)?;
                if src != dst && bytes > 0 {
                    self.ins(format!("call void @llvm.memcpy.p0.p0.i64(ptr {dst}, ptr {src}, i64 {bytes}, i1 false)"))?;
                }
            }
        }
        Ok(())
    }

    /// P7-1: an element value in its in-memory form (bool widened to i8).
    fn fixed_elem_value(&mut self, el: &crate::gtype::GType, v: &V) -> R<String> {
        if el.name == "bool" {
            return self.op(format!("zext i1 {} to i8", v.a));
        }
        if el.name == "str" {
            let pair = self.op(format!("insertvalue {STR_CELL} poison, ptr {}, 0", v.a))?;
            return self.op(format!("insertvalue {STR_CELL} {pair}, i64 {}, 1", v.b));
        }
        Ok(v.a.clone())
    }

    /// P7-1: the address of element `i` of the fixed array at `p` (`[N x E]`); unverified code checks `i < N`.
    fn fixed_gep(&mut self, f: &crate::gtype::GType, p: &str, i: &V) -> R<String> {
        let (_, n) = f.fixed_parts().unwrap();
        let i = self.fixed_index(i)?;
        if !self.verified {
            let ok = self.op(format!("icmp ult i64 {}, {}", i, n))?;
            self.guard(&ok, Fail::Oob(i.clone(), n.to_string()), false)?;
        }
        self.op(format!("getelementptr inbounds {}, ptr {}, i64 0, i64 {}", lty(&f.to_key()), p, i))
    }

    /// P7-1: an index as i64 (a narrow index is extended by its signedness; a contract index is i128).
    fn fixed_index(&mut self, i: &V) -> R<String> {
        match i.k {
            Kind::Narrow(w) if w.bits < 64 => {
                self.op(format!("{} {} {} to i64", if w.signed { "sext" } else { "zext" }, w.llvm(), i.a))
            }
            Kind::I128 => Err("llvmgen: fixed array index in a contract".to_string()),
            _ => Ok(i.a.clone()),
        }
    }

    /// P7-1: read the element at `g` as a value of the element type.
    fn fixed_load(&mut self, el: &crate::gtype::GType, g: &str) -> R<V> {
        if el.name == "bool" {
            return Ok(V::new(Kind::I1, self.bool_byte_load(g)?));
        }
        if el.name == "str" {
            let pair = self.op(format!("load {STR_CELL}, ptr {g}"))?;
            let ptr = self.op(format!("extractvalue {STR_CELL} {pair}, 0"))?;
            let len = self.op(format!("extractvalue {STR_CELL} {pair}, 1"))?;
            let mut value = V::with_b(Kind::Arr, ptr, len);
            value.ty = Some(STR.into());
            return Ok(value);
        }
        if el.is_scalar_tuple() || fieldless_enum(self.tt, &el.name) {
            return self.load(&V::agg(g, &el.name));
        }
        let k = vkind(&el.name);
        let r = self.op(format!("load {}, ptr {}", k.name(), g))?;
        Ok(V::new(k, r))
    }

    /// P7-1: the local fixed-array slot named `name`, if it is one.
    fn fixed_slot(&self, name: &str) -> Option<(Slot, crate::gtype::GType)> {
        match self.lookup(name).ok()? {
            Bind::Slot(sl) => {
                let f = sl.ty.as_deref().and_then(fixed_key)?;
                Some((sl, f))
            }
            Bind::Ssa(_) => None,
        }
    }

    fn index_word(&mut self, i: V) -> R<V> {
        match i.k {
            Kind::Narrow(w) if w.bits < 64 => {
                Ok(V::new(Kind::I64, self.op(format!("zext {} {} to i64", w.llvm(), i.a))?))
            }
            _ => Ok(V::new(Kind::I64, i.a)),
        }
    }

    pub fn index_ptr(&mut self, a: &V, i: &V) -> R<String> {
        let i = self.index_word(i.clone())?;
        if !self.verified {
            let ok = self.op(format!("icmp ult i64 {}, {}", i.a, a.b))?;
            self.guard(&ok, Fail::Oob(i.a.clone(), a.b.clone()), false)?;
        }
        self.op(format!("getelementptr inbounds {}, ptr {}, i64 {}", elem_ir(a), a.a, i.a))
    }

    /// P2 batch 4 (Python truncate_move): the slot of x when e is `truncate(x, m)` with x an owned local array (not a
    /// parameter or binder) and m does not name x
    fn truncate_move(&self, e: &Expr) -> R<Option<Slot>> {
        let c = match e {
            Expr::Call(c) if !self.cost && c.name == "truncate" && c.args.len() == 2 => c,
            _ => return Ok(None),
        };
        let v = match &c.args[0] {
            Expr::Var(v) => v,
            _ => return Ok(None),
        };
        let mut names: HashSet<String> = HashSet::new();
        crate::refine::expr_names(&c.args[1], &mut names);
        if names.contains(&v.name) {
            return Ok(None);
        }
        match self.lookup(&v.name)? {
            // LG5: a resizable inout parameter's slot is the caller's, so it is copied, not emptied
            Bind::Slot(sl) if sl.k == Kind::Arr && self.owned_slot(&sl) => Ok(Some(sl)),
            _ => Ok(None),
        }
    }

    fn word_array(&mut self, e: &Expr, contract: bool) -> R<V> {
        if let Some(n) = expr_ty(e).as_deref().and_then(fixed_key).and_then(|f| f.fixed_parts().map(|(_, n)| n)) {
            let p = if contract { self.cfixed_ptr(e)? } else { self.fixed_ptr(e)? };
            return Ok(V::with_b(Kind::Arr, p, n.to_string()));
        }
        if contract { self.cev(e) } else { self.ev(e, false) }
    }

    /// P2 batch 4: pointer to a[i]; --no-verify first checks 0 <= i && i + nb <= len(a) (stop as for a[i])
    fn word_ptr(&mut self, a: &V, i: &V, nb: i64) -> R<String> {
        if !self.verified {
            let t = self.op(format!("sub i64 {}, {}", a.b, nb))?;
            let c1 = self.op(format!("icmp sge i64 {}, 0", i.a))?;
            let c2 = self.op(format!("icmp sle i64 {}, {}", i.a, t))?;
            let ok = self.op(format!("and i1 {}, {}", c1, c2))?;
            self.guard(&ok, Fail::Oob(i.a.clone(), a.b.clone()), false)?;
        }
        self.op(format!("getelementptr inbounds i8, ptr {}, i64 {}", a.a, i.a))
    }

    /// LG-LLVM-DEBT-1: `pruv_str_boundary(s, n, i) != 0` inline, as Rust's `is_char_boundary`: i == n is true, i outside
    /// [0, n) is false, else i == 0 or s[i] is not a continuation byte (as i8 >= -64). The runtime call is not inlined
    /// under LTO (runtime.o is native) and cost two calls per subview in byte loops (mountlist unesc L 1.97x).
    fn str_boundary(&mut self, sa: &str, sb: &str, i: &str) -> R<String> {
        let at_end = self.op(format!("icmp eq i64 {i}, {sb}"))?;
        let inside = self.op(format!("icmp ult i64 {i}, {sb}"))?;
        let start = self.cur.clone();
        let byte = self.label("bndbyte");
        let done = self.label("bnddone");
        self.condbr(&inside, &byte, &done)?;
        self.place(&byte);
        let g = self.op(format!("getelementptr inbounds i8, ptr {sa}, i64 {i}"))?;
        let b = self.op(format!("load i8, ptr {g}"))?;
        let lead = self.op(format!("icmp sge i8 {b}, -64"))?;
        let first = self.op(format!("icmp eq i64 {i}, 0"))?;
        let ok = self.op(format!("or i1 {first}, {lead}"))?;
        let from = self.cur.clone();
        self.br(&done)?;
        self.place(&done);
        self.op(format!("phi i1 [{at_end}, %{start}], [{ok}, %{from}]"))
    }

    /// str_cmp inline (unsigned byte order, then the lengths). Whole 8-byte words are compared first; at the first
    /// unequal word the byte-swapped words (loads are little-endian, as `load_word`) compare in byte order, which is
    /// the order of their first differing byte. The remaining < 8 bytes go through a byte loop. PERFDEBT-3 C1: the
    /// plain byte loop walked a shared 20-byte prefix byte by byte, 2.4-3.2x hand's memcmp (versionfold merge-L).
    /// A memcmp call cost 1.2-1.7x on short keys under LTO (memnorm iso_less, cmdallows at_less, LG-STRORD), so the
    /// compare stays inline.
    fn str_cmp(&mut self, pa: &str, na: &str, pb: &str, nb: &str) -> R<String> {
        let shorter = self.op(format!("icmp ult i64 {na}, {nb}"))?;
        let len = self.op(format!("select i1 {shorter}, i64 {na}, i64 {nb}"))?;
        let pre = self.cur.clone();
        let whead = self.label("strcmp.whead");
        let wbody = self.label("strcmp.wbody");
        let wdiff = self.label("strcmp.wdiff");
        let head = self.label("strcmp.head");
        let body = self.label("strcmp.body");
        let diff = self.label("strcmp.diff");
        let tail = self.label("strcmp.tail");
        let done = self.label("strcmp.done");
        let w = self.tmp();
        let w8 = self.tmp();
        self.br(&whead)?;
        self.place(&whead);
        self.ins(format!("{w} = phi i64 [ 0, %{pre} ], [ {w8}, %{wbody} ]"))?;
        self.ins(format!("{w8} = add nuw nsw i64 {w}, 8"))?;
        let fits = self.op(format!("icmp ule i64 {w8}, {len}"))?;
        self.condbr(&fits, &wbody, &head)?;
        self.place(&wbody);
        let wa = self.op(format!("getelementptr inbounds i8, ptr {pa}, i64 {w}"))?;
        let wb = self.op(format!("getelementptr inbounds i8, ptr {pb}, i64 {w}"))?;
        let xa = self.op(format!("load i64, ptr {wa}, align 1"))?;
        let xb = self.op(format!("load i64, ptr {wb}, align 1"))?;
        let same = self.op(format!("icmp eq i64 {xa}, {xb}"))?;
        self.condbr(&same, &whead, &wdiff)?;
        self.place(&wdiff);
        let sa = self.bswap(64, &xa)?;
        let sb = self.bswap(64, &xb)?;
        let wlt = self.op(format!("icmp ult i64 {sa}, {sb}"))?;
        let by_word = self.op(format!("select i1 {wlt}, i64 -1, i64 1"))?;
        self.br(&done)?;
        self.place(&head);
        let k = self.tmp();
        let k1 = self.tmp();
        self.ins(format!("{k} = phi i64 [ {w}, %{whead} ], [ {k1}, %{body} ]"))?;
        let end = self.op(format!("icmp eq i64 {k}, {len}"))?;
        self.condbr(&end, &tail, &body)?;
        self.place(&body);
        let ga = self.op(format!("getelementptr inbounds i8, ptr {pa}, i64 {k}"))?;
        let gb = self.op(format!("getelementptr inbounds i8, ptr {pb}, i64 {k}"))?;
        let x = self.op(format!("load i8, ptr {ga}"))?;
        let y = self.op(format!("load i8, ptr {gb}"))?;
        let ne = self.op(format!("icmp ne i8 {x}, {y}"))?;
        self.ins(format!("{k1} = add nuw nsw i64 {k}, 1"))?;
        self.condbr(&ne, &diff, &head)?;
        self.place(&diff);
        let lt = self.op(format!("icmp ult i8 {x}, {y}"))?;
        let by_byte = self.op(format!("select i1 {lt}, i64 -1, i64 1"))?;
        self.br(&done)?;
        self.place(&tail);
        let lengths_equal = self.op(format!("icmp eq i64 {na}, {nb}"))?;
        let sign = self.op(format!("select i1 {shorter}, i64 -1, i64 1"))?;
        let by_len = self.op(format!("select i1 {lengths_equal}, i64 0, i64 {sign}"))?;
        self.br(&done)?;
        self.place(&done);
        self.op(format!("phi i64 [ {by_word}, %{wdiff} ], [ {by_byte}, %{diff} ], [ {by_len}, %{tail} ]"))
    }

    fn text_affix(&mut self, n: &str, text: String, len: String, pat: String, plen: String) -> R<V> {
        let fits = self.op(format!("icmp ule i64 {plen}, {len}"))?;
        let empty = self.op(format!("icmp eq i64 {plen}, 0"))?;
        let nonempty = self.op(format!("icmp ne i64 {plen}, 0"))?;
        let compare = self.op(format!("and i1 {fits}, {nonempty}"))?;
        let start = self.cur.clone();
        let bytes = self.label("affixbytes");
        let done = self.label("affixdone");
        self.condbr(&compare, &bytes, &done)?;
        self.place(&bytes);
        let data = if n == "pruv_starts_with" { text } else {
            let offset = self.op(format!("sub nuw i64 {len}, {plen}"))?;
            self.op(format!("getelementptr inbounds i8, ptr {text}, i64 {offset}"))?
        };
        let same = self.eqr_mem(&data, &pat, &plen, 1)?;
        self.br(&done)?;
        self.place(&done);
        let result = self.op(format!("phi i1 [{empty}, %{start}], [{same}, %{bytes}]"))?;
        Ok(V::new(Kind::I1, result))
    }

    /// Byte equality of two texts: equal lengths, then (when non-empty) one memcmp. When one length is a literal
    /// constant K (a string literal operand) the length test and the memcmp both use K, so LLVM sees a
    /// constant-size compare and expands it inline as rustc does for `a == "lit"`. K == 0 needs no memcmp.
    /// Same result: on the memcmp path the lengths are equal, so K and the runtime length are the same value.
    fn text_eq(&mut self, a: &str, al: &str, b: &str, bl: &str, cmp_tag: &str, done_tag: &str) -> R<String> {
        let konst = |s: &str| s.parse::<u64>().ok();
        let k = konst(bl).or_else(|| konst(al));
        let (ptr_a, ptr_b, len) = match (konst(bl), konst(al)) {
            (Some(_), _) => (a, b, bl),
            (None, Some(_)) => (b, a, al),
            _ => (a, b, al),
        };
        let equal = self.op(format!("icmp eq i64 {al}, {bl}"))?;
        if k == Some(0) { return Ok(equal); }
        let compare = if k.is_some() { equal.clone() } else {
            let nonempty = self.op(format!("icmp ne i64 {al}, 0"))?;
            self.op(format!("and i1 {equal}, {nonempty}"))?
        };
        let start = self.cur.clone();
        let cmp = self.label(cmp_tag);
        let done = self.label(done_tag);
        self.condbr(&compare, &cmp, &done)?;
        self.place(&cmp);
        let same = self.eqr_mem(ptr_a, ptr_b, len, 1)?;
        let cmp_end = self.cur.clone();
        self.br(&done)?;
        self.place(&done);
        self.op(format!("phi i1 [{equal}, %{start}], [{same}, %{cmp_end}]"))
    }

    /// P17a: one memcmp of n * sz bytes; returns the i1 result
    fn eqr_mem(&mut self, pa: &str, pb: &str, cnt: &str, sz: usize) -> R<String> {
        self.m.memcmp = true;
        let nb = if sz == 1 { cnt.to_string() } else { self.op(format!("mul nuw nsw i64 {}, {}", cnt, sz))? };
        let rc = self.op(format!("call i32 @memcmp(ptr {}, ptr {}, i64 {})", pa, pb, nb))?;
        self.op(format!("icmp eq i32 {}, 0", rc))
    }

    /// P17a: the eq_range element loop with early exit; 0 <= n is known; returns the i1 result in the end block
    fn eqr_loop(&mut self, ty: &str, pa: &str, pb: &str, cnt: &str) -> R<String> {
        let pre = self.cur.clone();
        let head = self.label("eqr.head");
        let body = self.label("eqr.body");
        let end = self.label("eqr.end");
        let k = self.tmp();
        let k1 = self.tmp();
        self.br(&head)?;
        self.place(&head);
        self.ins(format!("{} = phi i64 [ 0, %{} ], [ {}, %{} ]", k, pre, k1, body))?;
        let d = self.op(format!("icmp eq i64 {}, {}", k, cnt))?;
        self.condbr(&d, &end, &body)?;
        self.place(&body);
        let ga = self.op(format!("getelementptr inbounds {}, ptr {}, i64 {}", ty, pa, k))?;
        let gb = self.op(format!("getelementptr inbounds {}, ptr {}, i64 {}", ty, pb, k))?;
        let x = self.op(format!("load {}, ptr {}", ty, ga))?;
        let y = self.op(format!("load {}, ptr {}", ty, gb))?;
        let ne = self.op(format!("icmp ne {} {}, {}", ty, x, y))?;
        self.ins(format!("{} = add nuw nsw i64 {}, 1", k1, k))?;
        self.condbr(&ne, &end, &head)?;
        self.place(&end);
        self.op(format!("phi i1 [ true, %{} ], [ false, %{} ]", head, body))
    }

    fn bswap(&mut self, bits: u32, x: &str) -> R<String> {
        self.m.bswap.insert(bits);
        self.op(format!("call i{b} @llvm.bswap.i{b}(i{b} {x})", b = bits, x = x))
    }

    /// pointer to byte k of the word at g
    fn byte_at(&mut self, g: &str, k: i64) -> R<String> {
        if k == 0 {
            Ok(g.to_string())
        } else {
            self.op(format!("getelementptr inbounds i8, ptr {}, i64 {}", g, k))
        }
    }

    /// Read a word in the requested byte order, widening a legacy result to i64.
    fn load_word(&mut self, g: &str, nb: i64, little: bool, native: bool) -> R<String> {
        if native || nb == 2 || nb == 4 || nb == 8 {
            let bits = (8 * nb) as u32;
            let x = self.op(format!("load i{}, ptr {}, align 1", bits, g))?;
            let x = if little { x } else { self.bswap(bits, &x)? };
            return if native || nb == 8 { Ok(x) } else { self.op(format!("zext i{} {} to i64", bits, x)) };
        }
        let mut acc: Option<String> = None;
        for k in 0..nb {
            let p = self.byte_at(g, if little { nb - 1 - k } else { k })?;
            let b = self.op(format!("load i8, ptr {}", p))?;
            let mut b = self.op(format!("zext i8 {} to i64", b))?;
            if let Some(a) = acc {
                let sh = self.op(format!("shl i64 {}, 8", a))?;
                b = self.op(format!("or i64 {}, {}", sh, b))?;
            }
            acc = Some(b);
        }
        acc.ok_or_else(|| IDX_ERR.to_string())
    }

    /// Store the low 8*nb bits of w at g in 8/4/2/1-byte pieces.
    fn store_word(&mut self, g: &str, w: &str, nb: i64, little: bool) -> R<()> {
        let mut off: i64 = 0;
        while off < nb {
            let left = nb - off;
            let mut p: i64 = if left >= 4 { 4 } else if left >= 2 { 2 } else { 1 };
            if nb == 1 || nb == 2 || nb == 4 || nb == 8 {
                p = nb;
            }
            let sh = 8 * if little { off } else { left - p };
            let x = if sh == 0 { w.to_string() } else { self.op(format!("lshr i64 {}, {}", w, sh))? };
            if p == 8 {
                let x = if little { x } else { self.bswap(64, &x)? };
                let ptr = self.byte_at(g, off)?;
                self.ins(format!("store i64 {}, ptr {}, align 1", x, ptr))?;
            } else if p == 1 {
                let x = self.op(format!("trunc i64 {} to i8", x))?;
                let ptr = self.byte_at(g, off)?;
                self.ins(format!("store i8 {}, ptr {}", x, ptr))?;
            } else {
                let bits = (8 * p) as u32;
                let x = self.op(format!("trunc i64 {} to i{}", x, bits))?;
                let x = if little { x } else { self.bswap(bits, &x)? };
                let ptr = self.byte_at(g, off)?;
                self.ins(format!("store i{} {}, ptr {}, align 1", bits, x, ptr))?;
            }
            off += p;
        }
        Ok(())
    }

    pub fn checked(&mut self, ty: &str, name: &str, sym: &str, a: &str, b: &str) -> R<String> {
        let r = self.op(format!("call {{ {}, i1 }} @llvm.{}.with.overflow.{}({} {}, {} {})", ty, name, ty, ty, a, ty, b))?;
        let v = self.op(format!("extractvalue {{ {}, i1 }} {}, 0", ty, r))?;
        let o = self.op(format!("extractvalue {{ {}, i1 }} {}, 1", ty, r))?;
        if ty != Kind::I128.name() {
            self.guard(&o, Fail::Panic1("pruv_panic_arith", format!("overflow in {}", sym)), true)?;
        } else {
            self.guard(&o, Fail::Panic1("pruv_panic_undefined", format!("i128 overflow in {}", sym)), true)?;
        }
        Ok(v)
    }

    /// G2 B2: registers the literal bytes (valid UTF-8) as a global string and returns `@.str.N`.
    fn str_global(&mut self, value: &[u8]) -> String {
        let text = String::from_utf8_lossy(value).into_owned();
        self.m.string(&text)
    }

    pub fn temp_arr(&mut self, v: V, owned: bool) -> R<V> {
        if !owned {
            self.temps.last_mut().ok_or_else(|| IDX_ERR.to_string())?.push(v.clone());
        }
        Ok(v)
    }

    /// P9a-3: `if c { a } else { b }` as a value. Only the chosen arm runs (its temporaries end inside the arm). A
    /// scalar joins with a phi; any other value goes through an entry-block slot. The checker admits only fresh arms
    /// for an owned type, so each arm is evaluated owned and the joined value becomes a statement temporary when the
    /// destination borrows it.
    fn value_if(&mut self, x: &Call, owned: bool) -> R<V> {
        let ty = need_ty(&x.ty)?;
        let kind = vkind(&ty);
        let cond = self.ev(&x.args[0], false)?;
        let then = self.label("vthen");
        let els = self.label("velse");
        let end = self.label("vend");
        self.condbr(&cond.a, &then, &els)?;
        let scalar = matches!(kind, Kind::F64 | Kind::I64 | Kind::Narrow(_) | Kind::I1);
        // `vif.value` is no user name (a user array `vif` would pick its resizable slot shape)
        let slot = if scalar { None } else { Some(self.new_slot("vif.value", &ty)?) };
        let mut incoming = Vec::new();
        let mut arms = Vec::new();
        for (label, arm) in [(&then, &x.args[1]), (&els, &x.args[2])] {
            self.place(label);
            self.begin_temps();
            let v = self.ev(arm, true)?;
            if let Some(sl) = &slot {
                self.store(sl, &v)?;
            }
            self.end_temps()?;
            incoming.push((v.a.clone(), self.cur.clone()));
            arms.push(v);
            self.br(&end)?;
        }
        self.place(&end);
        let mut v = match &slot {
            None => {
                let [(a, pa), (b, pb)] = incoming.as_slice() else { unreachable!() };
                let r = self.op(format!("phi {} [ {a}, %{pa} ], [ {b}, %{pb} ]", kind.name()))?;
                V::new(kind.clone(), r)
            }
            Some(sl) => self.load(sl)?,
        };
        if kind == Kind::Arr {
            if arms[0].layout != arms[1].layout {
                return Err("llvmgen: value if arms with different array layouts".into());
            }
            v.layout = arms[0].layout;
            v.rng = arms[0].rng.zip(arms[1].rng).map(|(a, b)| (a.0.min(b.0), a.1.max(b.1)));
            if v.ty.is_none() {
                v.ty = arms[0].ty.clone();
            }
        }
        let drops = matches!(kind, Kind::Arr | Kind::Coll) || (kind == Kind::Agg && (self.is_ext(&ty) || self.record_option(&ty)));
        if drops && !owned {
            self.temps.last_mut().ok_or_else(|| IDX_ERR.to_string())?.push(v.clone());
        }
        Ok(v)
    }

    /// P9a-5: `match v { P => e, .. }` as a value. It is lowered as the statement `match` whose arm k ends with the
    /// marker `@arm_value(ek)`, which stores the owned arm value into a result slot, so only the chosen arm runs and
    /// its temporaries end inside the arm. The joined value is handled as for a value `if`.
    fn value_match(&mut self, x: &Call, owned: bool, view: bool) -> R<V> {
        if let Some(name) = crate::ast::ValueMatch::product_binding(x) {
            // Product inputs are copied values. Keep each one in SSA throughout the remaining columns and arms.
            let value = self.ev(&x.args[0], false)?;
            self.push_scope();
            self.scopes.last_mut().unwrap().names.insert(name.to_owned(), Bind::Ssa(value));
            let body = if view { self.ev_view_if(&x.args[1]) } else { self.ev(&x.args[1], owned) };
            self.pop_scope()?;
            return body;
        }
        let ty = need_ty(&x.ty)?;
        let kind = vkind(&ty);
        let slot = self.new_slot("vmatch", &ty)?;
        self.vmatch.push((slot.clone(), Vec::new(), view));
        let moving = std::mem::take(&mut self.moving);
        // An arm body is lowered as its own statement, which cannot see the rest of the enclosing statement: a
        // barrier frame (like a loop body) keeps every last-use take of an outer local off inside the arms.
        self.frames.push((HashSet::new(), HashSet::new(), true, false));
        let r = self.stmt(&Stmt::Match(crate::ast::ValueMatch::as_match(x)));
        self.frames.pop();
        self.moving = moving;
        let (slot, arms, _) = self.vmatch.pop().ok_or_else(|| IDX_ERR.to_string())?;
        r?;
        let mut v = self.load(&slot)?;
        if view {
            // LG7-4 (R-6g9-24): each arm stored a view (`{ data, len }` of a place); nothing is owned or freed
            v.layout = "i8";
            v.ty = Some(STR.into());
            return Ok(v);
        }
        if kind == Kind::Arr {
            let first = arms.first().ok_or_else(|| IDX_ERR.to_string())?;
            if arms.iter().any(|a| a.layout != first.layout) {
                return Err("llvmgen: value match arms with different array layouts".into());
            }
            v.layout = first.layout;
            v.rng = arms.iter().map(|a| a.rng).reduce(|a, b| a.zip(b).map(|(a, b)| (a.0.min(b.0), a.1.max(b.1)))).flatten();
            if v.ty.is_none() {
                v.ty = first.ty.clone();
            }
        }
        let drops = matches!(kind, Kind::Arr | Kind::Coll) || (kind == Kind::Agg && (self.is_ext(&ty) || self.record_option(&ty)));
        if drops && !owned {
            self.temps.last_mut().ok_or_else(|| IDX_ERR.to_string())?.push(v.clone());
        }
        Ok(v)
    }

    /// P9a-5: the arm value of a value `match` goes to the innermost result slot.
    fn arm_value(&mut self, x: &Call) -> R<V> {
        let view = self.vmatch.last().is_some_and(|m| m.2);
        let v = match &x.args[0] {
            // LG7-4 (R-6g9-24): a nested value match of views stores its chosen arm's view as well
            Expr::Call(c) if view && crate::ast::ValueMatch::is_view(c) => self.value_match(c, false, true)?,
            a if view => self.ev_view_if(a)?,
            a => self.ev(a, true)?,
        };
        let (slot, arms, _) = self.vmatch.last_mut().ok_or_else(|| IDX_ERR.to_string())?;
        let slot = slot.clone();
        arms.push(v.clone());
        self.store(&slot, &v)?;
        Ok(V::unit())
    }

    pub fn shortcircuit(&mut self, l: &str, is_or: bool, rhs: &dyn Fn(&mut FnGen<'a>) -> R<String>) -> R<String> {
        let lcur = self.cur.clone();
        let rl = self.label("rhs");
        let el = self.label("endsc");
        if is_or {
            self.condbr(l, &el, &rl)?;
        } else {
            self.condbr(l, &rl, &el)?;
        }
        self.place(&rl);
        let r = rhs(self)?;
        let rcur = self.cur.clone();
        self.br(&el)?;
        self.place(&el);
        self.op(format!("phi i1 [ {}, %{} ], [ {}, %{} ]", if is_or { "true" } else { "false" }, lcur, r, rcur))
    }

    pub fn ev(&mut self, e: &Expr, owned: bool) -> R<V> {
        match e {
            Expr::Spent(_) => Err("cost_unavailable: Stage 5 cost verification is not implemented yet".into()),
            // P3: a u64/usize literal above i64 max is written in its two's-complement i64 IR form
            Expr::IntLit(x) if x.ty.as_deref() == Some("f64") => {
                let bits = x.value.parse::<f64>().map_err(|e| e.to_string())?.to_bits();
                Ok(V::new(Kind::F64, format!("0x{bits:016X}")))
            }
            Expr::IntLit(x) => Ok(V::new(vkind(x.ty.as_deref().unwrap_or("i64")), ir_int(&x.value))),
            Expr::BoolLit(x) => Ok(V::new(Kind::I1, if x.value { "true" } else { "false" })),
            Expr::StrLit(x) => {
                // G2 B2: copy the global string into a new buffer (for an empty string pruv_copy_v2 gives NULL)
                let g = self.str_global(&x.value);
                let l = x.value.len().to_string();
                if !owned {
                    // P3: a borrowed literal reads the read-only global directly (nothing to free)
                    let mut rv = V::with_b(Kind::Arr, g, l);
                    rv.ty = x.ty.clone();
                    return Ok(rv);
                }
                let p = self.op(format!("call ptr @pruv_copy_v2(ptr {}, i64 {}, i64 1, i64 1)", g, l))?;
                let mut rv = V::with_b(Kind::Arr, p, l);
                rv.ty = Some(STR.to_string());
                self.temp_arr(rv, owned)
            }
            Expr::Var(x) if owned && self.payload_moves.contains(&(e as *const Expr)) => {
                self.ev(&Expr::Move(Move { line: x.line, col: x.col, name: x.name.clone(),
                    fields: Vec::new(), ty: x.ty.clone() }), true)
            }
            Expr::Var(x) => {
                let bd = self.lookup(&x.name)?;
                let mut v = match &bd {
                    Bind::Ssa(v) => v.clone(),
                    Bind::Slot(s) => self.load(s)?,
                };
                if owned && v.k == Kind::Agg && self.is_ext_opt(&v.ty) {
                    if self.ret_cand.contains(&x.name) {
                        // P3: moved out by the return (ret_movable)
                        match &bd {
                            Bind::Slot(s) => {
                                self.ret_moved.insert(s.a.clone(), None);
                            }
                            Bind::Ssa(b) => {
                                let mv = b.mv.as_ref().ok_or_else(|| IDX_ERR.to_string())?;
                                let (sl, vn, k) = (&mv.0, &mv.1, mv.2);
                                let mut set = match self.ret_moved.get(&sl.a) {
                                    Some(Some((_, s))) => s.clone(),
                                    _ => HashSet::new(),
                                };
                                set.insert(k);
                                self.ret_moved.insert(sl.a.clone(), Some((vn.clone(), set)));
                            }
                        }
                        return Ok(v);
                    }
                    let ty = need_ty(&v.ty)?;
                    if owned_sum(ty) {
                        let Bind::Slot(slot) = &bd else {
                            return Err(e2_diag(x.line, x.col, &format!(
                                "moving the borrowed {ty} {} needs the Rust backend", x.name)));
                        };
                        self.ins(format!("store {} zeroinitializer, ptr {}", lty(ty), slot.a))?;
                        v.p = None;
                        return Ok(v);
                    }
                    // G9 A3: a named extended value in an owning position
                    return self.clone_val(&v);
                }
                // SD-LANG-17 end audit (A, B): a plain name of an `Option<P>` local in an owning position moves it when
                // no later statement names it (the slot becomes None, its scope drop frees nothing the new owner
                // holds) and is cloned otherwise, as the Rust backend does; only a statement whose whole value is the
                // name moves it (another read in the same statement, e.g. a later struct field, sees the value)
                if owned && v.k == Kind::Agg && v.ty.as_deref().is_some_and(|t| self.ext_option(t)) {
                    if let Bind::Slot(slot) = &bd {
                        if self.whole_var.as_deref() == Some(x.name.as_str())
                            && self.dead_after(&x.name)
                            && self.owned_slot(slot)
                        {
                            self.ins(format!("store {} zeroinitializer, ptr {}", lty(need_ty(&v.ty)?), slot.a))?;
                            v.p = None;
                            return Ok(v);
                        }
                    }
                    return self.clone_val(&v);
                }
                Ok(v)
            }
            Expr::Move(x) if !owned && x.ty.as_deref().is_some_and(|ty| self.record_option(ty)) => {
                let v = self.ev(e, true)?;
                self.fresh(v, false)
            }
            Expr::Move(x) if !x.fields.is_empty() => {
                // LG4: move an owned buffer field out of the extended struct slot; the field becomes (null, 0, 0)
                let sl = self.field_move_root(x)?;
                let (gp, fty) = self.field_ptr_ty(&sl, &x.fields)?;
                let lt = lty(&fty);
                let old = self.op(format!("load {lt}, ptr {gp}"))?;
                let empty = if is_collection(&fty) { "null" } else { "zeroinitializer" };
                self.ins(format!("store {lt} {empty}, ptr {gp}"))?;
                self.unpack(&old, &fty, false)
            }
            Expr::Move(x) => {
                // G6 A3: load the owner slot, then null it
                let bound = self.lookup(&x.name)?;
                if let Bind::Ssa(v) = &bound {
                    if let Some(mv) = &v.mv {
                        if v.ty.as_deref().is_some_and(|t| native_vec_elem(t).is_some() || is_collection(t)) {
                            let g = g9_field_gep(self, need_ty(&mv.0.ty)?, &mv.0.a, Some(&mv.1), mv.2)?;
                            let ty = need_ty(&v.ty)?;
                            let empty = if is_collection(ty) { "null" } else { "zeroinitializer" };
                            self.ins(format!("store {} {empty}, ptr {g}", lty(ty)))?;
                            return Ok(V { p: None, ..v.clone() });
                        }
                    }
                    if v.k == Kind::Arr {
                        if let Some(mv) = &v.mv {
                            // G-DB16-1: moving an array binder of a match on an owned local takes the descriptor and
                            // empties the field of the scrutinee (null, 0, 0), so the scrutinee's drop frees nothing twice
                            let (sl, vn, k, _dead) = (**mv).clone();
                            let g = g9_field_gep(self, need_ty(&sl.ty)?, &sl.a, Some(&vn), k)?;
                            self.ins(format!("store {} zeroinitializer, ptr {}", ARR, g))?;
                            return Ok(v.clone());
                        }
                    }
                    if v.k == Kind::Agg {
                        if let Some(mv) = &v.mv {
                            // L-gaps 16 (LG15-MB): moving a struct or enum binder takes the payload value and zeroes
                            // that field of the scrutinee (every owned part empty), so the scrutinee's drop frees
                            // nothing twice; the moved value is not backed by the emptied field
                            let (sl, vn, k, _dead) = (**mv).clone();
                            let g = g9_field_gep(self, need_ty(&sl.ty)?, &sl.a, Some(&vn), k)?;
                            self.ins(format!("store {} zeroinitializer, ptr {}", lty(need_ty(&v.ty)?), g))?;
                            return Ok(V { p: None, ..v.clone() });
                        }
                        if !self.is_ext_opt(&v.ty) {
                            // L-gaps 16 review: a struct binder with no owned part is a plain value; the move is a
                            // copy of the SSA payload (check.rs refuses a whole move of a boxed payload)
                            return Ok(V { p: None, ..v.clone() });
                        }
                    }
                }
                let sl = bound.val().clone();
                let mut v = self.load(&sl)?;
                if x.ty.as_deref().is_some_and(|t| is_array_name(t) || t == "str") {
                    self.empty_array_slot(&sl)?;
                } else if sl.k == Kind::Agg {
                    // LG9 (G-LG8-5): an extended record owns every buffer field; the whole slot becomes zero (its drop
                    // then frees nothing) and the moved value is no longer backed by the emptied slot
                    let lt = lty(need_ty(&sl.ty)?);
                    // SD-LANG-17 (19.31): an `Option<P>` local is an owner too (zero: None, its drop frees nothing)
                    if self.is_ext_opt(&sl.ty) || sl.ty.as_deref().is_some_and(|t| self.ext_option(t)) {
                        self.ins(format!("store {} zeroinitializer, ptr {}", lt, sl.a))?;
                    }
                    v.p = None;
                } else {
                    self.ins(format!("store ptr null, ptr {}", sl.a))?;
                }
                Ok(v)
            }
            // G5 A0: never reaches the generator (the driver's A0 guard stops the program earlier)
            Expr::InoutArg(_) => Err("G5 inout argument reached the LLVM generator".to_string()),
            Expr::Unary(x) => {
                let v = self.ev(&x.operand, false)?;
                if v.k == Kind::F64 { return Ok(V::new(Kind::F64, self.op(format!("fneg double {}", v.a))?)); }
                if x.op == "!" {
                    let r = self.op(format!("xor i1 {}, true", v.a))?;
                    return Ok(V::new(Kind::I1, r));
                }
                if x.op == "~" {
                    let r = self.op(format!("xor i64 {}, -1", v.a))?;
                    return Ok(V::new(Kind::I64, r));
                }
                if self.verified {
                    let r = self.op(format!("sub nsw i64 0, {}", v.a))?;
                    return Ok(V::new(Kind::I64, r));
                }
                let r = self.checked("i64", "ssub", "unary -", "0", &v.a)?;
                Ok(V::new(Kind::I64, r))
            }
            Expr::Binary(x) => self.ev_binary(x),
            Expr::Index(x) if expr_ty(&x.array).as_deref().and_then(fixed_key).is_some() => {
                let f = expr_ty(&x.array).as_deref().and_then(fixed_key).unwrap();
                let p = self.fixed_ptr(&x.array)?;
                let i = self.ev(&x.index, false)?;
                let g = self.fixed_gep(&f, &p, &i)?;
                self.fixed_load(f.fixed_parts().unwrap().0, &g)
            }
            Expr::Index(x) => {
                let a = self.ev(&x.array, false)?;
                let a = if matches!(a.ty.as_deref(), Some("string" | "boxed_str")) {
                    let (data, len) = self.string_bytes(a)?;
                    let mut view = V::with_b(Kind::Arr, data, len);
                    view.ty = Some(STR.into());
                    view.layout = "i8";
                    view
                } else {
                    self.scalar_vec_view(a)?
                };
                let i = self.ev(&x.index, false)?;
                let g = self.index_ptr(&a, &i)?;
                if a.ty.as_deref() == Some(ARRAY_F64) {
                    return Ok(V::new(Kind::F64, self.op(format!("load double, ptr {g}"))?));
                }
                if a.ty.as_deref() == Some(ARRAY_BOOL) {
                    // G2 A5
                    return Ok(V::new(Kind::I1, self.bool_byte_load(&g)?));
                }
                if is_u8_ty(&a.ty) || is_strv(&a.ty) {
                    let x8 = self.op(format!("load i8, ptr {}", g))?;
                    if x.ty.as_deref() == Some("u8") {
                        return Ok(V::new(vkind("u8"), x8));
                    }
                    let r = self.op(format!("zext i8 {} to i64", x8))?;
                    return Ok(V::new(Kind::I64, r));
                }
                if buffer_layout(&a) != "i64" {
                    return Ok(V::new(Kind::I64, self.narrow_load(&a, &g, "i64")?));
                }
                let md = self.range_md(a.layout, a.rng);
                let r = self.op(format!("load i64, ptr {}{}", g, md))?;
                Ok(V::new(Kind::I64, r))
            }
            Expr::Ctor(x) => {
                if x.ty.as_deref().is_some_and(is_owned_result) {
                    let value = self.mk_octor(x)?;
                    return self.fresh(value, owned);
                }
                if x.ty.as_deref().map_or(false, is_gopt) {
                    let v = self.mk_gctor(x, false)?;
                    return if owns_positive(need_ty(&x.ty)?) || self.record_option(need_ty(&x.ty)?) { self.fresh(v, owned) } else { Ok(v) };
                }
                if x.name == "None" {
                    return Ok(V::with_b(Kind::Opt, "false", "0"));
                }
                let a = x.arg.as_ref().ok_or_else(|| "llvmgen: constructor without argument".to_string())?;
                let v = self.ev(a, false)?;
                Ok(V::with_b(Kind::Opt, if x.name == "Some" || x.name == "Ok" { "true" } else { "false" }, v.a))
            }
            Expr::Call(x) if crate::ast::ValueIf::matches(x) => self.value_if(x, owned),
            Expr::Call(x) if crate::ast::ValueMatch::matches(x) => self.value_match(x, owned, false),
            Expr::Call(x) if crate::ast::ValueMatch::is_yield(x) => self.arm_value(x),
            Expr::Call(x) => self.ev_call(x, owned, self.m.storage.layout_of(e), self.m.storage.range_of(e)),
            Expr::StructLit(x) => {
                if self.is_ext(&x.name) {
                    // G9 A3: constructor fields are owning positions; the result is fresh
                    let r = self.mk_struct(x, false, true)?;
                    return self.fresh(r, owned);
                }
                self.mk_struct(x, false, false)
            }
            Expr::EnumCtor(x) => {
                if self.is_ext(&x.enum_name) {
                    let r = self.mk_enum(x, false, true)?;
                    return self.fresh(r, owned);
                }
                self.mk_enum(x, false, false)
            }
            Expr::FieldAccess(x) => {
                if let Expr::Call(c) = x.base.as_ref() {
                    if c.name == "vec_get" && !self.funcs.contains_key(&c.name)
                        && x.ty.as_ref().is_some_and(|t| self.tt.byte_enums.contains(t)) {
                        if let Some(elem) = native_vec_call_elem(c).filter(|t| host_record_any(self.tt, t).is_some()) {
                            let i = t_field_index(self.tt, elem, &x.field, None)?;
                            return self.native_vec_call(c, elem, false, Some(i));
                        }
                    }
                }
                if x.ty.as_deref().is_some_and(|t| t == "bool" || crate::intwidth::of(t).is_some()) {
                    let mut path = vec![x.field.clone()];
                    let mut base = x.base.as_ref();
                    while let Expr::FieldAccess(field) = base {
                        path.push(field.field.clone());
                        base = field.base.as_ref();
                    }
                    if let Expr::Var(var) = base {
                        if let Ok(Bind::Slot(sl)) = self.lookup(&var.name) {
                            if !self.is_ext_opt(&sl.ty)
                                && matches!(sl.ty.as_deref().and_then(|ty| self.tt.decl(ty)), Some(TypeDecl::Struct(_)))
                            {
                                path.reverse();
                                let (gp, fty) = self.field_ptr_ty(&sl, &path)?;
                                let v = self.op(format!("load {}, ptr {}", st(&fty, false), gp))?;
                                return self.unpack(&v, &fty, false);
                            }
                        }
                    }
                }
                let tt = self.tt;
                let b = self.ev(&x.base, false)?;
                let ty = match &b.ty {
                    Some(t) => t.clone(),
                    None => need_ty(expr_ty(&x.base))?.to_string(),
                };
                let i = t_field_index(tt, &ty, &x.field, None)?;
                let fds = t_fields(tt, &ty, None)?;
                let fd = fds.get(i).ok_or_else(|| IDX_ERR.to_string())?;
                let v = self.getf(&b, &ty, i, fd, None, false)?;
                if owned && v.k == Kind::Agg && (self.is_ext(&fd.ty) || self.record_option(&fd.ty)) {
                    // G9 A3: a field path in an owning position clones
                    return self.clone_val(&v);
                }
                Ok(v)
            }
            other => Err(format!("llvmgen: contract-only expression in code: {:?}", other)),
        }
    }

    fn guard_shift_count(&mut self, count: &str) -> R<()> {
        let ok = self.op(format!("icmp ult i64 {}, 64", count))?;
        self.guard(&ok, Fail::Panic1("pruv_panic_arith", "shift count outside 0..64".to_string()), false)
    }

    pub fn ev_binary(&mut self, e: &Binary) -> R<V> {
        let op = e.op.as_str();
        if op == "&&" || op == "||" {
            let l = self.ev(&e.left, false)?;
            let right = &e.right;
            let r = self.shortcircuit(&l.a, op == "||", &|g| {
                g.begin_temps();
                let r = g.ev(right, false)?;
                g.end_temps()?;
                Ok(r.a)
            })?;
            return Ok(V::new(Kind::I1, r));
        }
        let l = self.ev(&e.left, false)?;
        let r = self.ev(&e.right, false)?;
        if l.k == Kind::F64 { return self.float_binary(op, &l.a, &r.a); }
        if let (Some(ins), Some(w)) = (bit_operator_llvm(op), e.ty.as_deref().and_then(crate::intwidth::native_bit_width)) {
            let mut b = r.a;
            if matches!(op, "<<" | ">>") {
                let count = r.k.int_width().ok_or("missing integer shift count")?;
                if !self.verified {
                    let valid = self.op(format!("icmp ult {} {}, {}", count.llvm(), b, w.bits))?;
                    self.guard(&valid, Fail::Panic1("pruv_panic_arith", format!("shift count outside 0..{}", w.bits)), false)?;
                }
                if count.bits != w.bits {
                    let cast = if count.bits > w.bits { "trunc" } else { "zext" };
                    b = self.op(format!("{cast} {} {} to {}", count.llvm(), b, w.llvm()))?;
                }
            }
            let ins = if op == ">>" && !w.signed { "lshr" } else { ins };
            return Ok(V::new(l.k, self.op(format!("{ins} {} {}, {}", w.llvm(), l.a, b))?));
        }
        let mut r = r;
        if matches!(op, "<<" | ">>") && r.k.int_width().is_some_and(|w| w.bits < 64) {
            let ty = r.k.int_width().unwrap().llvm();
            r.a = self.op(format!("zext {ty} {} to i64", r.a))?;
        }
        if let (Some(ins), Some("u64")) = (bit_operator_llvm(op), e.ty.as_deref()) {
            // SD-LANG-4 (R-6p-20): u64 bit operations; `>>` is the logical shift, `<<` keeps every bit (proved, or
            // checked without verification)
            if !self.verified && matches!(op, "<<" | ">>") {
                self.guard_shift_count(&r.a)?;
            }
            let ins = if op == ">>" { "lshr" } else { ins };
            let v = self.op(format!("{} i64 {}, {}", ins, l.a, r.a))?;
            if !self.verified && op == "<<" {
                let back = self.op(format!("lshr i64 {}, {}", v, r.a))?;
                let lost = self.op(format!("icmp ne i64 {}, {}", back, l.a))?;
                self.guard(&lost, Fail::Panic1("pruv_panic_arith", "overflow in <<".to_string()), true)?;
            }
            return Ok(V::new(l.k, v));
        }
        if let Some(ins) = bit_operator_llvm(op) {
            if !self.verified && matches!(op, "<<" | ">>") {
                self.guard_shift_count(&r.a)?;
            }
            let v = self.op(format!("{} i64 {}, {}", ins, l.a, r.a))?;
            if !self.verified && op == "<<" {
                let back = self.op(format!("ashr i64 {}, {}", v, r.a))?;
                let overflow = self.op(format!("icmp ne i64 {}, {}", back, l.a))?;
                self.guard(&overflow, Fail::Panic1("pruv_panic_arith", "overflow in <<".to_string()), true)?;
            }
            return Ok(V::new(Kind::I64, v));
        }
        let width = l.k.int_width().unwrap_or(&crate::intwidth::I64);
        let ty = width.llvm();
        if op == "+" || op == "-" || op == "*" {
            let name = match op {
                "+" => "add",
                "-" => "sub",
                _ => "mul",
            };
            if self.verified {
                let flag = if width.signed { "nsw" } else { "nuw" };
                let v = self.op(format!("{name} {flag} {ty} {}, {}", l.a, r.a))?;
                return Ok(V::new(l.k, v));
            }
            let prefix = if width.signed { "s" } else { "u" };
            let intrinsic = format!("{prefix}{name}");
            // DECLS already declares the signed i64 intrinsics (isize uses them).
            if matches!(l.k, Kind::Narrow(_)) && !(ty == "i64" && width.signed) {
                self.m.narrow_overflow_decls.insert((ty, prefix, name));
            }
            let v = self.checked(ty, &intrinsic, op, &l.a, &r.a)?;
            return Ok(V::new(l.k, v));
        }
        if op == "/" || op == "%" {
            if !self.verified {
                let ok = if width.signed {
                    let nonzero = self.op(format!("icmp ne {ty} {}, 0", r.a))?;
                    let minimum = self.op(format!("icmp eq {ty} {}, {}", l.a, width.min))?;
                    let minus_one = self.op(format!("icmp eq {ty} {}, -1", r.a))?;
                    let overflow = self.op(format!("and i1 {minimum}, {minus_one}"))?;
                    let safe = self.op(format!("xor i1 {overflow}, true"))?;
                    self.op(format!("and i1 {nonzero}, {safe}"))?
                } else {
                    self.op(format!("icmp ne {ty} {}, 0", r.a))?
                };
                self.guard(
                    &ok,
                    Fail::Panic1("pruv_panic_arith", "division outside domain".to_string()),
                    false,
                )?;
            }
            let v = self.op(format!("{} {ty} {}, {}", match (op, width.signed) { ("/", true) => "sdiv", ("/", false) => "udiv", (_, true) => "srem", _ => "urem" }, l.a, r.a))?;
            return Ok(V::new(l.k, v));
        }
        if (op == "==" || op == "!=") && l.k == Kind::Opt {
            // SD-LANG-5 (R-6e-30c): the built-in `Option<i64>` / `Result` pair in code, equal tags and equal
            // payloads (the payload of None is not compared)
            let te = self.op(format!("icmp eq i1 {}, {}", l.a, r.a))?;
            let mut pe = self.op(format!("icmp eq i64 {}, {}", l.b, r.b))?;
            if expr_ty(&e.left).as_deref() == Some("option") {
                let nt = self.op(format!("xor i1 {}, true", l.a))?;
                pe = self.op(format!("or i1 {}, {}", nt, pe))?;
            }
            let mut eq = self.op(format!("and i1 {}, {}", te, pe))?;
            if op == "!=" {
                eq = self.op(format!("xor i1 {}, true", eq))?;
            }
            return Ok(V::new(Kind::I1, eq));
        }
        if (op == "==" || op == "!=") && l.k == Kind::Agg {
            // SD-LANG-3 R-6e-30: enum equality in code (the checker admits plain-payload enums only)
            let lty_ = need_ty(&l.ty)?.to_string();
            let mut eq = self.ceq_at(&l, &r, &lty_, false)?;
            if op == "!=" {
                eq = self.op(format!("xor i1 {}, true", eq))?;
            }
            return Ok(V::new(Kind::I1, eq));
        }
        let cmp = cmp_name(op, width.signed)?;
        let ty = if l.k == Kind::I1 { "i1" } else { ty };
        let v = self.op(format!("icmp {} {} {}, {}", cmp, ty, l.a, r.a))?;
        Ok(V::new(Kind::I1, v))
    }

    fn float_binary(&mut self, op: &str, left: &str, right: &str) -> R<V> {
        let instruction = match op {
            "+" => "fadd", "-" => "fsub", "*" => "fmul", "/" => "fdiv",
            "<" => "fcmp olt", "<=" => "fcmp ole", ">" => "fcmp ogt", ">=" => "fcmp oge",
            "==" => "fcmp oeq", "!=" => "fcmp une",
            _ => return Err(format!("unexpected f64 operator {op}")),
        };
        let kind = if instruction.starts_with("fcmp") { Kind::I1 } else { Kind::F64 };
        Ok(V::new(kind, self.op(format!("{instruction} double {left}, {right}"))?))
    }

    fn float_call(&mut self, call: &Call, contract: bool) -> R<Option<V>> {
        let name = call.name.as_str();
        if !matches!(name, "f64" | "f64_from_bits" | "f64_to_bits" | "f64_sat" | "f64_abs" | "f64_fract"
            | "f64_is_nan" | "f64_is_infinite" | "f64_is_finite" | "f64_min" | "f64_max" | "f64_clamp" | "f64_floor" | "f64_ceil" | "f64_round" | "pruv_round_away" | "f64_pow" | "f64_ln" | "f64_sqrt") {
            return Ok(None);
        }
        // JS round and llvm.round differ on negative half ties. A strictly positive
        // lower bound hides every such difference (including -0). Both yield NaN
        // for NaN, which maximumNumber discards. Evaluate the operand just once.
        let bounded_round = matches!((name, call.args.as_slice()),
            ("f64_max", [Expr::Call(r), Expr::IntLit(k)] | [Expr::IntLit(k), Expr::Call(r)])
                if r.name == "f64_round" && k.value.parse::<f64>().is_ok_and(|v| v > 0.0));
        let args = call.args.iter().map(|e| {
            if let (true, Expr::Call(r)) = (bounded_round, e) {
                let v = if contract { self.cev(&r.args[0]) } else { self.ev(&r.args[0], false) }?;
                self.m.round_used = true;
                return Ok(V::new(Kind::F64, self.op(format!("call double @llvm.round.f64(double {})", v.a))?));
            }
            if contract { self.cev(e) } else { self.ev(e, false) }
        }).collect::<R<Vec<_>>>()?;
        self.m.float_intrinsics |= matches!(name, "f64_abs" | "f64_fract" | "f64_is_finite" | "f64_is_infinite");
        let x = &args[0].a;
        let mut kind = Kind::F64;
        let ir = match name {
            "f64" => {
                // Contract expressions carry mathematical integers, including out-of-domain intermediates.
                if contract {
                    let w = expr_ty(&call.args[0]).as_deref().and_then(crate::intwidth::of).unwrap_or(&crate::intwidth::I64);
                    let lo = self.op(format!("icmp sge i128 {x}, {}", w.min))?;
                    let hi = self.op(format!("icmp sle i128 {x}, {}", w.max))?;
                    let ok = self.op(format!("and i1 {lo}, {hi}"))?;
                    self.guard(&ok, Fail::Panic1("pruv_panic_undefined", "f64 cast operand outside its integer range".into()), false)?;
                }
                let unsigned = !contract && args[0].k.int_width().is_some_and(|w| !w.signed);
                let op = if unsigned { "uitofp" } else { "sitofp" };
                format!("{op} {} {x} to double", args[0].k.name())
            }
            "f64_from_bits" => {
                let bits = if contract { self.op(format!("trunc i128 {x} to i64"))? } else { x.clone() };
                format!("bitcast i64 {bits} to double")
            }
            "f64_sat" => {
                let w = call.ty.as_deref().and_then(crate::intwidth::of).ok_or("missing f64_sat result type")?;
                let (op, ext) = if w.signed { ("fptosi", "sext") } else { ("fptoui", "zext") };
                let ty = w.llvm();
                self.m.sat_casts.insert((op, ty));
                let v = self.op(format!("call {ty} @llvm.{op}.sat.{ty}.f64(double {x})"))?;
                if !contract { return Ok(Some(V::new(vkind(w.name), v))); }
                kind = Kind::I128;
                format!("{ext} {ty} {v} to i128")
            }
            "f64_to_bits" => {
                let bits = self.op(format!("bitcast double {x} to i64"))?;
                if !contract { return Ok(Some(V::new(vkind("u64"), bits))); }
                kind = Kind::I128;
                format!("zext i64 {bits} to i128")
            }
            "f64_pow" => {
                self.m.pow_used = true;
                format!("call double @llvm.pow.f64(double {x}, double {})", args[1].a)
            }
            "f64_ln" => {
                self.m.log_used = true;
                format!("call double @llvm.log.f64(double {x})")
            }
            "f64_sqrt" => {
                self.m.sqrt_used = true;
                format!("call double @llvm.sqrt.f64(double {x})")
            }
            "f64_ceil" => {
                self.m.ceil_used = true;
                format!("call double @llvm.ceil.f64(double {x})")
            }
            "pruv_round_away" => {
                self.m.round_used = true;
                format!("call double @llvm.round.f64(double {x})")
            }
            "f64_floor" => {
                self.m.floor_used = true;
                format!("call double @llvm.floor.f64(double {x})")
            }
            "f64_round" => {
                self.m.floor_used = true;
                self.m.copysign_used = true;
                let floor = self.op(format!("call double @llvm.floor.f64(double {x})"))?;
                let fraction = self.op(format!("fsub double {x}, {floor}"))?;
                let up = self.op(format!("fcmp oge double {fraction}, 0.5"))?;
                let next = self.op(format!("fadd double {floor}, 1.0"))?;
                let rounded = self.op(format!("select i1 {up}, double {next}, double {floor}"))?;
                // A nonzero rounded number already has x's sign. Restore the sign
                // of zero without a second comparison and select.
                format!("call double @llvm.copysign.f64(double {rounded}, double {x})")
            }
            "f64_abs" => format!("call double @llvm.fabs.f64(double {x})"),
            "f64_fract" => {
                let whole = self.op(format!("call double @llvm.trunc.f64(double {x})"))?;
                format!("fsub double {x}, {whole}")
            }
            "f64_is_nan" => { kind = Kind::I1; format!("fcmp uno double {x}, {x}") }
            "f64_is_finite" | "f64_is_infinite" => {
                kind = Kind::I1;
                let abs = self.op(format!("call double @llvm.fabs.f64(double {x})"))?;
                let cmp = if name == "f64_is_finite" { "one" } else { "oeq" };
                format!("fcmp {cmp} double {abs}, 0x7FF0000000000000")
            }
            "f64_min" | "f64_max" => {
                let y = &args[1].a;
                // IEEE 754-2019 minimumNumber ignores even a signaling NaN opposite a number.
                self.m.float_minmax = true;
                let op = if name == "f64_min" { "minimumnum" } else { "maximumnum" };
                format!("call double @llvm.{op}.f64(double {x}, double {y})")
            }
            "f64_clamp" => {
                let (lo, hi) = (&args[1].a, &args[2].a);
                if !self.verified || contract {
                    let ok = self.op(format!("fcmp ole double {lo}, {hi}"))?;
                    self.guard(&ok, Fail::Panic1("pruv_panic_arith", "f64_clamp bounds".into()), false)?;
                }
                let below = self.op(format!("fcmp olt double {x}, {lo}"))?;
                let t = self.op(format!("select i1 {below}, double {lo}, double {x}"))?;
                let above = self.op(format!("fcmp ogt double {t}, {hi}"))?;
                format!("select i1 {above}, double {hi}, double {t}")
            }
            _ => unreachable!(),
        };
        Ok(Some(V::new(kind, self.op(ir)?)))
    }

    fn ev_cast(&mut self, input: &Expr, target: &crate::intwidth::IntWidth) -> R<V> {
        if self.verified {
            if let Some(ix) = crate::codegen::stored_index(input, target.name) {
                let a = self.ev(&ix.array, false)?;
                let i = self.ev(&ix.index, false)?;
                let ptr = self.index_ptr(&a, &i)?;
                return Ok(V::new(vkind(target.name), self.op(format!("load {}, ptr {ptr}", target.llvm()))?));
            }
        }
        let value = self.ev(input, false)?;
        if value.k == Kind::F64 {
            let x = &value.a;
            if !self.verified {
                let lo = self.op(format!("fcmp oge double {x}, 0x{:016X}", (target.min as f64).to_bits()))?;
                let hi = self.op(format!("fcmp olt double {x}, 0x{:016X}", ((target.max + 1) as f64).to_bits()))?;
                let ok = self.op(format!("and i1 {lo}, {hi}"))?;
                self.guard(&ok, Fail::Panic1("pruv_panic_arith", "cast out of range".into()), false)?;
            }
            let op = if target.signed { "fptosi" } else { "fptoui" };
            return Ok(V::new(vkind(target.name), self.op(format!("{op} double {x} to {}", target.llvm()))?));
        }
        let source = value.k.int_width().ok_or_else(|| "llvmgen: cast requires a scalar integer".to_string())?;
        if source == target {
            return Ok(value);
        }
        let from = source.llvm();
        let to = target.llvm();
        if !source.fits_in(target) && !self.verified {
            // --no-verify: check only the sides where the source range leaves the target range. The constants are
            // written in the source's IR form (a u64 bound above i64 max is its two's-complement i64 spelling).
            let lit = |v: i128| (v as i64).to_string();
            let mut ok: Option<String> = None;
            if source.max > target.max {
                let cmp = if source.signed { "sle" } else { "ule" };
                ok = Some(self.op(format!("icmp {cmp} {from} {}, {}", value.a, lit(target.max)))?);
            }
            if source.min < target.min {
                // target.min is 0 or negative; a signed source compares signed
                let lo = self.op(format!("icmp sge {from} {}, {}", value.a, lit(target.min)))?;
                ok = Some(match ok {
                    Some(hi) => self.op(format!("and i1 {lo}, {hi}"))?,
                    None => lo,
                });
            }
            if target.is_char() && source.max >= crate::intwidth::SURROGATE_LO {
                // P7 (R-6t-4): the surrogate range 0xD800..=0xDFFF is not a char
                let off = self.op(format!("sub {from} {}, {}", value.a, crate::intwidth::SURROGATE_LO))?;
                let gap = crate::intwidth::SURROGATE_HI - crate::intwidth::SURROGATE_LO;
                let out = self.op(format!("icmp ugt {from} {off}, {gap}"))?;
                ok = Some(match ok {
                    Some(prev) => self.op(format!("and i1 {prev}, {out}"))?,
                    None => out,
                });
            }
            if let Some(ok) = ok {
                self.guard(&ok, Fail::Panic1("pruv_panic_arith", "cast out of range".to_string()), false)?;
            }
        }
        if source.bits == target.bits {
            // same IR type (i64/isize/u64/usize, or a sign change at one width): no instruction
            return Ok(V::new(vkind(target.name), value.a));
        }
        let op = if source.bits < target.bits {
            if source.signed { "sext" } else { "zext" }
        } else {
            "trunc"
        };
        let result = self.op(format!("{op} {from} {} to {to}", value.a))?;
        Ok(V::new(vkind(target.name), result))
    }

    pub fn ev_call(&mut self, e: &Call, owned: bool, layout: &'static str, rng: Option<(i128, i128)>) -> R<V> {
        let outer = std::mem::take(&mut self.byte_bool_out);
        let result = self.ev_call_inner(e, owned, layout, rng);
        // GAPFIX14C3-L1: copy-out of a byte-backed bool place lent to an inout bool parameter (the callee writes i1)
        let outs = std::mem::replace(&mut self.byte_bool_out, outer);
        let result = result?;
        for (tmp, sl) in outs {
            let b = self.op(format!("load i1, ptr {}", tmp))?;
            self.store(&sl, &V::new(Kind::I1, b))?;
        }
        if self.cost && matches!(e.name.as_str(), "alloc" | "copy" | "truncate" | "resize") {
            let length = self.op(format!("zext i64 {} to i128", result.b))?;
            let units = self.op(format!("add i128 {}, 1", length))?;
            self.cost_add(&units)?;
        }
        Ok(result)
    }

    fn ev_call_inner(&mut self, e: &Call, owned: bool, layout: &'static str, rng: Option<(i128, i128)>) -> R<V> {
        let n = e.name.as_str();
        let a = &e.args;
        if matches!(n, "pruv_iter_position" | "pruv_iter_all" | "pruv_iter_any") {
            return self.iter_predicate(e);
        }
        if let Some(v) = self.float_call(e, false)? { return Ok(v); }
        if let Some(target) = crate::intwidth::of(n) {
            return self.ev_cast(arg(a, 0)?, target);
        }
        if let Some(method) = n.strip_prefix("pruv_unicode_") {
            let c = self.ev(&a[0], false)?.a;
            if matches!(method, "len_utf8" | "len_utf16") {
                let bmp = self.op(format!("icmp ult i32 {c}, 65536"))?;
                let width = if method == "len_utf16" {
                    self.op(format!("select i1 {bmp}, i64 1, i64 2"))?
                } else {
                    let ascii = self.op(format!("icmp ult i32 {c}, 128"))?;
                    let short = self.op(format!("icmp ult i32 {c}, 2048"))?;
                    let wide = self.op(format!("select i1 {bmp}, i64 3, i64 4"))?;
                    let multi = self.op(format!("select i1 {short}, i64 2, i64 {wide}"))?;
                    self.op(format!("select i1 {ascii}, i64 1, i64 {multi}"))?
                };
                return Ok(V::new(Kind::Narrow(&crate::intwidth::USIZE), width));
            }
            self.m.unicode_ops.insert(method.into());
            let sym = format!("{}{n}", self.m.sym_pre);
            if method == "lower_at" {
                let i = self.ev(&a[1], false)?.a;
                return Ok(V::new(vkind("char"), self.op(format!("call i32 @{sym}(i32 {c}, i64 {i})"))?));
            }
            let value = self.op(format!("call i32 @{sym}(i32 {c})"))?;
            if method == "lower_count" {
                return Ok(V::new(Kind::I64, self.op(format!("zext i32 {value} to i64"))?));
            }
            return Ok(V::new(Kind::I1, self.op(format!("icmp ne i32 {value}, 0"))?));
        }
        if matches!(n, "pruv_int_min" | "pruv_int_max") {
            let lhs = self.ev(&a[0], false)?;
            let rhs = self.ev(&a[1], false)?;
            let ty = lhs.k.name();
            let cmp = if lhs.k.int_width().is_some_and(|w| !w.signed) { "ult" } else { "slt" };
            let cmp = match (n, cmp) {
                ("pruv_int_max", "ult") => "ugt",
                ("pruv_int_max", _) => "sgt",
                _ => cmp,
            };
            let less = self.op(format!("icmp {cmp} {ty} {}, {}", lhs.a, rhs.a))?;
            let result = self.op(format!("select i1 {less}, {ty} {}, {ty} {}", lhs.a, rhs.a))?;
            return Ok(V::new(lhs.k, result));
        }
        if n == "pruv_div_ceil" {
            let lhs = self.ev(&a[0], false)?;
            let rhs = self.ev(&a[1], false)?;
            let ty = lhs.k.name();
            if !self.verified {
                let zero = self.op(format!("icmp eq {ty} {}, 0", rhs.a))?;
                self.guard(&zero, Fail::Panic1("pruv_panic_arith", "division outside domain".into()), true)?;
            }
            let q = self.op(format!("udiv {ty} {}, {}", lhs.a, rhs.a))?;
            let r = self.op(format!("urem {ty} {}, {}", lhs.a, rhs.a))?;
            let more = self.op(format!("icmp ne {ty} {r}, 0"))?;
            let increment = self.op(format!("zext i1 {more} to {ty}"))?;
            let result = self.op(format!("add nuw {ty} {q}, {increment}"))?;
            return Ok(V::new(lhs.k, result));
        }
        if matches!(n, "pruv_slice_sum" | "pruv_slice_count") {
            let arr = self.ev(&a[0], false)?;
            if n == "pruv_slice_count" { return Ok(V::new(vkind("usize"), arr.b)); }
            let entry = self.cur.clone();
            let check = self.label("sumcheck");
            let body = self.label("sumitem");
            let advance = self.label("sumadvance");
            let done = self.label("sumdone");
            let next = self.tmp();
            let total = self.tmp();
            self.br(&check)?;
            self.place(&check);
            let i = self.op(format!("phi i64 [0, %{entry}], [{next}, %{advance}]"))?;
            let acc = self.op(format!("phi i64 [0, %{entry}], [{total}, %{advance}]"))?;
            let more = self.op(format!("icmp ult i64 {i}, {}", arr.b))?;
            self.condbr(&more, &body, &done)?;
            self.place(&body);
            let lt = elem_ir(&arr);
            let pointer = self.op(format!("getelementptr inbounds {lt}, ptr {}, i64 {i}", arr.a))?;
            let raw = self.op(format!("load {lt}, ptr {pointer}"))?;
            let item = if lt == "i64" { raw } else {
                let ext = if buffer_layout(&arr).starts_with('i') { "sext" } else { "zext" };
                self.op(format!("{ext} {lt} {raw} to i64"))?
            };
            let value = if self.verified { self.op(format!("add nsw i64 {acc}, {item}"))? }
                else { self.checked("i64", "sadd", "+", &acc, &item)? };
            self.br(&advance)?;
            self.place(&advance);
            self.ins(format!("{total} = add i64 {value}, 0"))?;
            self.ins(format!("{next} = add i64 {i}, 1"))?;
            self.br(&check)?;
            self.place(&done);
            return Ok(V::new(Kind::I64, acc));
        }
        if matches!(n, "pruv_starts_with" | "pruv_ends_with") {
            let v = self.ev(&a[0], false)?;
            let (text, len) = self.string_bytes(v)?;
            let p = self.ev(&a[1], false)?;
            let (pat, plen) = self.string_bytes(p)?;
            return self.text_affix(n, text, len, pat, plen);
        }
        if matches!(n, "pruv_find" | "pruv_matches_count" | "pruv_rfind_char") {
            let text = self.ev(&a[0], false)?;
            let (data, len) = self.string_bytes(text)?;
            let result = if n == "pruv_find" {
                let pattern = self.ev(&a[1], false)?;
                let (pat, width) = self.string_bytes(pattern)?;
                self.op(format!("call i64 @pruv_text_find(ptr {data}, i64 {len}, ptr {pat}, i64 {width}, i64 0)"))?
            } else {
                let scalar = self.ev(&a[1], false)?;
                let wide = self.op(format!("zext i32 {} to i64", scalar.a))?;
                let pat = self.g6_out("[4 x i8]");
                self.encode_char(&wide, &pat)?;
                let width = self.utf8_char(&pat, true)?.a;
                let op = n.trim_start_matches("pruv_");
                self.op(format!("call i64 @pruv_text_{op}(ptr {data}, i64 {len}, ptr {pat}, i64 {width})"))?
            };
            if n == "pruv_matches_count" { return Ok(V::new(Kind::Narrow(&crate::intwidth::USIZE), result)); }
            let ty = need_ty(&e.ty)?;
            let tag = self.op(format!("icmp sge i64 {result}, 0"))?;
            let tagged = self.insert_sum_tag(ty, false, "zeroinitializer", &tag)?;
            let value = self.put(&tagged, ty, 1, &V::new(vkind("usize"), result), "usize", false)?;
            return Ok(V::agg(value, ty));
        }
        if matches!(n, "pruv_lines_count" | "pruv_utf16_count" | "pruv_chars_count") {
            let v = self.ev(&a[0], false)?;
            let (data, len) = self.string_bytes(v)?;
            let count = self.op(format!("call i64 @{n}(ptr {data}, i64 {len})"))?;
            if e.ty.as_deref() == Some("i64") { return Ok(V::new(Kind::I64, count)); }
            return Ok(V::new(Kind::Narrow(&crate::intwidth::USIZE), count));
        }
        if n.starts_with("pruv_split_") && n.ends_with("_lines") {
            let cursor = self.ev(&a[1], false)?.a;
            if n == "pruv_split_lo_lines" { return Ok(V::new(Kind::I64, cursor)); }
            let v = self.ev(&a[0], false)?;
            let (data, len) = self.string_bytes(v)?;
            let op = if n == "pruv_split_hi_lines" {
                format!("call i64 @pruv_lines_hi(ptr {data}, i64 {len}, i64 {cursor})")
            } else {
                let hi = self.ev(&a[2], false)?.a;
                format!("call i64 @pruv_lines_next(ptr {data}, i64 {len}, i64 {hi})")
            };
            return Ok(V::new(Kind::I64, self.op(op)?));
        }
        if n.starts_with("pruv_split_") {
            let text = self.ev(&a[0], false)?;
            let (data, bytes) = self.string_bytes(text)?;
            let cursor = self.ev(&a[1], false)?.a;
            let next = n.starts_with("pruv_split_next");
            let pats = &a[2..a.len() - usize::from(next)];
            let fixed_len = pats.first().and_then(|p| expr_ty(p).as_deref()).and_then(fixed_key)
                .and_then(|t| t.fixed_parts().map(|(_, n)| n));
            let set = fixed_len.is_some() || n.ends_with("_set") || pats.first().is_some_and(|p| expr_ty(p).as_deref() == Some("char"));
            let (ptr, plen) = if n.ends_with("_byte") {
                // Reuse the delimiter slot initialized before the loop.
                let ptr = if n.starts_with("pruv_split_hi") {
                    self.place_ptr(&pats[0])?
                } else { "null".into() };
                (ptr, "1".into())
            } else if !set {
                let pat = self.ev(&pats[0], false)?;
                self.string_bytes(pat)?
            } else if let Some(len) = fixed_len {
                let ptr = if n.starts_with("pruv_split_hi") { self.fixed_ptr(&pats[0])? } else { "null".into() };
                (ptr, len.to_string())
            } else if n.starts_with("pruv_split_hi") && !pats.is_empty() {
                let slot = self.tmp();
                self.allocas.push(format!("{slot} = alloca [{} x i32]", pats.len()));
                for (j, pat) in pats.iter().enumerate() {
                    let elem = self.ev(pat, false)?.a;
                    let cell = self.op(format!("getelementptr i32, ptr {slot}, i64 {j}"))?;
                    self.ins(format!("store i32 {elem}, ptr {cell}"))?;
                }
                (slot, pats.len().to_string())
            } else { ("null".into(), pats.len().to_string()) };
            let value = if next {
                let hi = self.ev(a.last().unwrap(), false)?.a;
                self.op(format!("call i64 @pruv_split_next(ptr {data}, i64 {bytes}, i64 {cursor}, i64 {hi}, i64 {plen}, i1 {set})"))?
            } else if n.starts_with("pruv_split_hi") {
                self.op(format!("call i64 @pruv_split_hi(ptr {data}, i64 {bytes}, i64 {cursor}, ptr {ptr}, i64 {plen}, i1 {set})"))?
            } else if set || n.ends_with("_byte") { cursor } else {
                let empty = self.op(format!("icmp eq i64 {plen}, 0"))?;
                let past = self.op(format!("icmp ne i64 {cursor}, 0"))?;
                let adjust = self.op(format!("and i1 {empty}, {past}"))?;
                let delta = self.op(format!("zext i1 {adjust} to i64"))?;
                self.op(format!("sub i64 {cursor}, {delta}"))?
            };
            return Ok(V::new(Kind::I64, value));
        }
        if matches!(n, "pruv_str_utf16" | "pruv_str_utf16_low") {
            // R-6q-6c (SD-LANG-30): the hidden reads of a lowered `for u in s.encode_utf16()`, split in the UTF-8
            // decoder (no buffer). The character is read only when no low surrogate waits (k < len(s) there).
            let text = self.ev(arg(a, 0)?, false)?;
            let (data, _) = self.string_bytes(text)?;
            let index = self.ev(arg(a, 1)?, false)?;
            let pending = if n == "pruv_str_utf16" {
                let h = self.ev(arg(a, 2)?, false)?;
                let l = self.ev(arg(a, 3)?, false)?;
                Some((h.a, l.a))
            } else {
                None
            };
            let done = self.label("utf16done");
            let read = self.label("utf16read");
            let mut arms = Vec::new();
            if let Some((h, l)) = &pending {
                let wait = self.op(format!("icmp eq i64 {h}, 1"))?;
                let skip = self.label("utf16low");
                self.condbr(&wait, &skip, &read)?;
                self.place(&skip);
                arms.push(format!("[{l}, %{}]", self.cur));
                self.br(&done)?;
            } else {
                self.br(&read)?;
            }
            self.place(&read);
            let ptr = self.op(format!("getelementptr inbounds i8, ptr {data}, i64 {}", index.a))?;
            let ch = self.utf8_char(&ptr, false)?;
            let ch = self.op(format!("zext i32 {} to i64", ch.a))?;
            let supp = self.op(format!("icmp uge i64 {ch}, 65536"))?;
            let off = self.op(format!("sub i64 {ch}, 65536"))?;
            let unit = if pending.is_some() {
                let hi = self.op(format!("lshr i64 {off}, 10"))?;
                let hi = self.op(format!("add i64 {hi}, 55296"))?;
                self.op(format!("select i1 {supp}, i64 {hi}, i64 {ch}"))?
            } else {
                let lo = self.op(format!("and i64 {off}, 1023"))?;
                let lo = self.op(format!("add i64 {lo}, 56320"))?;
                self.op(format!("select i1 {supp}, i64 {lo}, i64 0"))?
            };
            arms.push(format!("[{unit}, %{}]", self.cur));
            self.br(&done)?;
            self.place(&done);
            let v = self.op(format!("phi i64 {}", arms.join(", ")))?;
            if pending.is_some() {
                return Ok(V::new(vkind("u16"), self.op(format!("trunc i64 {v} to {}", vkind("u16").name()))?));
            }
            return Ok(V::new(Kind::I64, v));
        }
        if matches!(n, "pruv_str_char" | "pruv_str_char_width") {
            let text = self.ev(arg(a, 0)?, false)?;
            let (data, _) = self.string_bytes(text)?;
            let index = self.ev(arg(a, 1)?, false)?;
            let ptr = self.op(format!("getelementptr inbounds i8, ptr {data}, i64 {}", index.a))?;
            return self.utf8_char(&ptr, n == "pruv_str_char_width");
        }
        if n == "len" {
            let kind = vkind(e.ty.as_deref().unwrap_or("i64"));
            if let Some(f) = expr_ty(arg(a, 0)?).as_deref().and_then(fixed_key) {
                // P7-1: the length is the constant N (a literal operand is still evaluated)
                if !matches!(arg(a, 0)?, Expr::Var(_)) {
                    self.fixed_ptr(arg(a, 0)?)?;
                }
                return Ok(V::new(kind, f.fixed_parts().unwrap().1.to_string()));
            }
            let x = self.ev(arg(a, 0)?, false)?;
            if x.ty.as_deref() == Some("boxed_str") {
                return Ok(V::new(kind, self.op(format!("extractvalue {VIEW} {}, 1", x.a))?));
            }
            if x.ty.as_deref().and_then(native_vec_elem).is_some() {
                let header = native_vec_header(x.ty.as_deref().is_some_and(native_deque));
                let len = self.op(format!("extractvalue {header} {}, 1", x.a))?;
                return Ok(V::new(kind, len));
            }
            if x.k == Kind::Coll {
                // G6 A3
                let ty = need_ty(&x.ty)?.to_string();
                if native_map_value(&ty).is_some() {
                    return Ok(V::new(kind, self.op(format!("load i64, ptr {}", x.a))?));
                }
                let sym = crate::foreign_shim::len_sym(&ty)?;
                let r = self.g6_call(&sym, "i64", &[("ptr".to_string(), x.a.clone())])?;
                return Ok(V::new(kind, r));
            }
            return Ok(V::new(kind, x.b));
        }
        if n == "string_to_str" && !self.funcs.contains_key(n) {
            // P3 M5: string_to_str of an unboxed String local (an owned str array): move it out in a take position
            // (M3 conditions), else copy it; the other paths free the array with the scope
            if let Some(Expr::Var(x)) = a.first() {
                if let Ok(Bind::Slot(sl)) = self.lookup(&x.name) {
                    if sl.k == Kind::Arr {
                        self.m.g6_v2 = true;
                        let v = self.ev(&a[0], false)?;
                        self.string_charge(n, &v.b)?;
                        if !self.cost && self.ret_take.contains(&x.name) {
                            self.ret_moved.insert(sl.a.clone(), None); // the return's cleanup skips the slot
                            return self.temp_arr(v, owned);
                        }
                        if !self.cost && self.take_let.contains(&x.name) {
                            self.ins(format!("store ptr null, ptr {}", sl.a))?;
                            self.ins(format!("store i64 0, ptr {}", sl.b))?;
                            self.ins(format!("store i64 0, ptr {}", need_c(&sl.c)?))?;
                            return self.temp_arr(v, owned);
                        }
                        let p = self.op(format!("call ptr @pruv_copy_v2(ptr {}, i64 {}, i64 1, i64 1)", v.a, v.b))?;
                        let mut rv = V::with_b(Kind::Arr, p, v.b.clone());
                        rv.ty = Some(STR.to_string());
                        return self.temp_arr(rv, owned);
                    }
                }
            }
        }
        if n == "str_parse_f64" && !self.funcs.contains_key(n) {
            self.m.f64_text = true;
            let text = self.ev(arg(a, 0)?, false)?;
            let (data, len) = self.string_bytes(text)?;
            let out = self.new_out("f64");
            self.ins(format!("store double 0.0, ptr {out}"))?;
            let tag = self.op(format!("call i1 @pruv_f64_parse(ptr {data}, i64 {len}, ptr {out})"))?;
            let value = self.op(format!("load double, ptr {out}"))?;
            let ty = need_ty(&e.ty)?;
            let tagged = self.op(format!("insertvalue {} zeroinitializer, i1 {tag}, 0", lty(ty)))?;
            let some = self.op(format!("insertvalue {} {tagged}, double {value}, 1", lty(ty)))?;
            return Ok(V::agg(some, ty));
        }
        if n == "str_parse_i64" && !self.funcs.contains_key(n) {
            // SD-LANG-5 (R-6e-28b): parse the bytes of a str view or String in place (DECLS_PARSE_I64)
            let x = self.ev(arg(&e.args, 0)?, false)?;
            let (data, len) = self.string_bytes(x)?;
            self.m.parse_i64 = true;
            let r = self.op(format!("call {{ i1, i64 }} @pruv_parse_i64(ptr {data}, i64 {len})"))?;
            let t = self.op(format!("extractvalue {{ i1, i64 }} {r}, 0"))?;
            let v = self.op(format!("extractvalue {{ i1, i64 }} {r}, 1"))?;
            return Ok(V::with_b(Kind::Opt, t, v));
        }
        if (n.starts_with("string_") || matches!(n, "str_into_string" | "boxed_str_into_string" | "str_cmp")) && crate::foreign::is_catalog(n) && !self.funcs.contains_key(n) {
            return self.native_string(e, owned);
        }
        if crate::foreign::is_catalog(n) && !crate::foreign::is_catalog_contract_only(n) && !self.funcs.contains_key(n) {
            // G6 A3: reserved names
            return self.catalog_call(e, owned);
        }
        if matches!(n, "vec_pop" | "vec_join" | "pruv_vec_join") && !self.funcs.contains_key(n) && native_vec_call_elem(e).is_some() {
            return self.catalog_call(e, owned); // L3-VP / LG6-VJ: pop or join a view list
        }
        if matches!(n, "swap" | "replace") && !self.funcs.contains_key(n) && matches!(a.first(), Some(Expr::InoutArg(_))) {
            return self.mem_call(e, owned); // R-6g9-12: std::mem::swap / std::mem::replace
        }
        if n == "alloc" {
            let cnt = self.ev(arg(a, 0)?, false)?; // source order in all modes: n, then v
            let v = self.ev(arg(a, 1)?, false)?;
            let u8a = is_u8_ty(&e.ty);
            if !self.verified {
                let ok = self.op(format!("icmp ult i64 {}, 1099511627777", cnt.a))?;
                self.guard(&ok, Fail::Panic1("pruv_panic_arith", "alloc length outside 0..2^40".to_string()), false)?;
                self.guard_buffer_elem(e.ty.as_deref(), &v.a)?;
            }
            if e.ty.as_deref() == Some(ARRAY_F64) {
                let bits = self.fill_word(&v)?;
                let p = self.op(format!("call ptr @pruv_alloc(i64 {}, i64 {bits})", cnt.a))?;
                let mut v = V::with_b(Kind::Arr, p, cnt.a);
                v.ty = Some(ARRAY_F64.into());
                return self.temp_arr(v, owned);
            }
            if e.ty.as_deref() == Some(ARRAY_BOOL) {
                // G2 A5: zext i1 -> i64, allocate with pruv_alloc_u8
                let z = self.op(format!("zext i1 {} to i64", v.a))?;
                let p = self.op(format!("call ptr @pruv_alloc_u8(i64 {}, i64 {})", cnt.a, z))?;
                let mut rv = V::with_b(Kind::Arr, p, cnt.a.clone());
                rv.ty = Some(ARRAY_BOOL.to_string());
                return self.temp_arr(rv, owned);
            }
            let tail = match &self.tail {
                Some((at, k)) if *at == e as *const Call as usize => Some(k.clone()),
                _ => None,
            };
            if u8a {
                if let Some(k) = &tail {
                    // P3: tail_fill
                    let kv = self.ev(k, false)?;
                    self.m.tail_u8 = true;
                    let p = self.op(format!("call ptr @pruv_alloc_tail_u8(i64 {}, i64 {})", cnt.a, kv.a))?;
                    let mut rv = V::with_b(Kind::Arr, p, cnt.a.clone());
                    rv.ty = Some(ARRAY_U8.to_string());
                    return self.temp_arr(rv, owned);
                }
                let p = self.op(format!("call ptr @pruv_alloc_u8(i64 {}, i64 {})", cnt.a, v.a))?;
                let mut rv = V::with_b(Kind::Arr, p, cnt.a.clone());
                rv.ty = Some(ARRAY_U8.to_string());
                return self.temp_arr(rv, owned);
            }
            let layout = if e.ty.as_deref() == Some(ARRAY_U16) { "u16" } else { layout };
            if layout != "i64" {
                self.m.alloc_narrow = true;
                let p = self.op(format!("call ptr @pruv_alloc_narrow(i64 {}, i64 {}, i64 {}, i64 {})", cnt.a, v.a, elem_size(layout), alignment(layout)))?;
                let mut rv = V::with_b(Kind::Arr, p, cnt.a.clone());
                rv.ty = e.ty.as_deref().and_then(elem_ty);
                rv.layout = layout;
                rv.rng = rng;
                return self.temp_arr(rv, owned);
            }
            if let Some(k) = &tail {
                // P3: tail_fill
                let kv = self.ev(k, false)?;
                self.m.tail_i64 = true;
                let p = self.op(format!("call ptr @pruv_alloc_tail(i64 {}, i64 {})", cnt.a, kv.a))?;
                let mut rv = V::with_b(Kind::Arr, p, cnt.a.clone());
                rv.rng = rng;
                return self.temp_arr(rv, owned);
            }
            let p = self.op(format!("call ptr @pruv_alloc(i64 {}, i64 {})", cnt.a, v.a))?;
            let mut rv = V::with_b(Kind::Arr, p, cnt.a.clone());
            rv.rng = rng;
            return self.temp_arr(rv, owned);
        }
        if n == "copy" {
            // SD-LANG-3 (R-6t-4e): copy of a fixed local [T; N] is a new owned [T] of length N
            let fixed_src = expr_ty(arg(a, 0)?).as_deref().and_then(fixed_key);
            if let Some(f) = fixed_src {
                {
                    // a fixed array is plain storage: no last-use move applies, the copy reads the slot
                    let src_e = arg(a, 0)?;
                    let (el, n_len) = f.fixed_parts().map(|(e, n)| (e.clone(), n)).ok_or_else(|| "llvmgen: copy of a fixed array".to_string())?;
                    let (ty, layout) = match el.name.as_str() {
                        "u8" => (Some(ARRAY_U8.to_string()), "i64"),
                        "bool" => (Some(ARRAY_BOOL.to_string()), "i64"),
                        "u16" => (Some(ARRAY_U16.to_string()), "u16"),
                        "f64" => (Some(ARRAY_F64.into()), "i64"),
                        "i64" if el.args.is_empty() => (None, "i64"),
                        _ => return Err(format!("llvmgen: copy of a fixed array of {} needs the Rust backend", el.name)),
                    };
                    let size = fixed_elem_bytes(&el);
                    let sp = self.fixed_ptr(src_e)?;
                    let p = if size == 8 {
                        self.op(format!("call ptr @pruv_copy(ptr {sp}, i64 {n_len})"))?
                    } else {
                        self.op(format!("call ptr @pruv_copy_v2(ptr {sp}, i64 {n_len}, i64 {size}, i64 {size})"))?
                    };
                    let mut rv = V::with_b(Kind::Arr, p, n_len.to_string());
                    rv.ty = ty;
                    rv.layout = layout;
                    return self.temp_arr(rv, owned);
                }
            }
            if let Some(mv) = self.copy_move(arg(a, 0)?)? {
                return self.temp_arr(mv, owned);
            }
            let src = self.ev(arg(a, 0)?, false)?;
            let size = buffer_size(&src);
            if size != 8 {
                let p = self.op(format!("call ptr @pruv_copy_v2(ptr {}, i64 {}, i64 {size}, i64 {size})", src.a, src.b))?;
                let mut rv = V::with_b(Kind::Arr, p, src.b.clone());
                rv.ty = src.ty.clone();
                rv.layout = src.layout;
                rv.rng = src.rng;
                return self.temp_arr(rv, owned);
            }
            let p = self.op(format!("call ptr @pruv_copy(ptr {}, i64 {})", src.a, src.b))?;
            let mut rv = V::with_b(Kind::Arr, p, src.b.clone());
            rv.ty = src.ty.clone();
            rv.rng = src.rng;
            return self.temp_arr(rv, owned);
        }
        if n == "truncate" {
            // the first m elements of the array as a new array
            let src = self.ev(arg(a, 0)?, false)?;
            let m = self.ev(arg(a, 1)?, false)?;
            if !self.verified {
                self.truncate_guard(&src.b, &m.a)?;
            }
            if let Expr::Var(xv) = arg(a, 0)? {
                if self.ret_cand.contains(&xv.name) {
                    if let Bind::Slot(sl) = self.lookup(&xv.name)? {
                        if sl.k == Kind::Arr {
                            // P3: an owned local array the return moves (ret_movable): the same block with length m and
                            // the source cap moves out (no runtime call), as `return truncate(x, m)` does; the
                            // return's cleanup skips the slot
                            self.ret_moved.insert(sl.a.clone(), None);
                            let mut rv = V::with_b(Kind::Arr, src.a.clone(), m.a.clone());
                            rv.ty = src.ty.clone();
                            rv.layout = src.layout;
                            rv.rng = src.rng;
                            rv.c = Some(capof(&src));
                            return self.temp_arr(rv, owned);
                        }
                    }
                }
            }
            // LG33 (G-LG32-5): an owned local array at its last use (move_src) keeps its block with length m; as the Rust
            // backend's truncate move, a block left more than half unused is shrunk to m (pruv_shrink_v2 returns the
            // block unchanged when the target is the cap, frees it and returns NULL only when the target is 0, and
            // panics if a shrinking realloc fails, so the recorded cap is always the block's real cap)
            if let Expr::Var(xv) = arg(a, 0)? {
                if self.moving.contains(&xv.name) {
                    self.take_array(&xv.name)?;
                    let cap = capof(&src);
                    let half = self.op(format!("lshr i64 {}, 1", cap))?;
                    let cut = self.op(format!("icmp ugt i64 {}, {}", half, m.a))?;
                    let nc = self.op(format!("select i1 {}, i64 {}, i64 {}", cut, m.a, cap))?;
                    self.m.shrink = true;
                    let sz = buffer_size(&src);
                    let p = self.op(format!("call ptr @pruv_shrink_v2(ptr {}, i64 {}, i64 {}, i64 {}, i64 {})", src.a, cap, nc, sz, sz))?;
                    self.update_array_handoff(&src, &p, &nc)?;
                    let mut rv = V::with_b(Kind::Arr, p, m.a.clone());
                    rv.ty = src.ty.clone();
                    rv.layout = src.layout;
                    rv.rng = src.rng;
                    rv.c = Some(nc);
                    return self.temp_arr(rv, owned);
                }
            }
            let size = buffer_size(&src);
            if size != 8 {
                let p = self.op(format!("call ptr @pruv_copy_v2(ptr {}, i64 {}, i64 {size}, i64 {size})", src.a, m.a))?;
                let mut rv = V::with_b(Kind::Arr, p, m.a.clone());
                rv.ty = src.ty.clone();
                rv.layout = src.layout;
                rv.rng = src.rng;
                return self.temp_arr(rv, owned);
            }
            let p = self.op(format!("call ptr @pruv_copy(ptr {}, i64 {})", src.a, m.a))?;
            let mut rv = V::with_b(Kind::Arr, p, m.a.clone());
            rv.ty = src.ty.clone();
            rv.rng = src.rng;
            return self.temp_arr(rv, owned);
        }
        if n == "resize" {
            // P05G: a grown copy: source order a, n, v; one allocation, prefix memcpy, tail fill
            let src = self.ev(arg(a, 0)?, false)?;
            let cnt = self.ev(arg(a, 1)?, false)?;
            let v = self.ev(arg(a, 2)?, false)?;
            let u8a = src.ty.as_deref() == Some(ARRAY_U8);
            self.resize_guards(&src, &cnt, &v, false)?;
            if let Expr::Var(x) = arg(a, 0)? {
                if self.moving.contains(&x.name) {
                    // LG37 (G-DB49-2): an owned local array at its last use (nested_moves): its block grows in place
                    // (realloc when n > cap, the tail filled with v) and moves into the result, as `x = resize(x, n, v)`
                    self.take_array(&x.name)?;
                    let (q, nc) = self.regrow_block(&src, &cnt, &v)?;
                    let mut rv = V::with_b(Kind::Arr, q, cnt.a.clone());
                    rv.ty = src.ty.clone();
                    rv.layout = src.layout;
                    rv.rng = src.rng;
                    rv.c = Some(nc);
                    return self.temp_arr(rv, owned);
                }
            }
            if src.ty.as_deref() == Some(ARRAY_BOOL) {
                let z = self.op(format!("zext i1 {} to i64", v.a))?;
                self.m.resize_u8 = true;
                let p = self.op(format!("call ptr @pruv_resize_u8(ptr {}, i64 {}, i64 {}, i64 {})", src.a, src.b, cnt.a, z))?;
                let mut rv = V::with_b(Kind::Arr, p, cnt.a.clone());
                rv.ty = Some(ARRAY_BOOL.to_string());
                return self.temp_arr(rv, owned);
            }
            if u8a {
                self.m.resize_u8 = true;
                let p = self.op(format!("call ptr @pruv_resize_u8(ptr {}, i64 {}, i64 {}, i64 {})", src.a, src.b, cnt.a, v.a))?;
                let mut rv = V::with_b(Kind::Arr, p, cnt.a.clone());
                rv.ty = Some(ARRAY_U8.to_string());
                return self.temp_arr(rv, owned);
            }
            if buffer_layout(&src) != "i64" {
                let size = buffer_size(&src);
                // a narrow layout: the same single pass at the element's width (prefix memcpy, tail fill)
                self.m.resize_narrow = true;
                let p = self.op(format!(
                    "call ptr @pruv_resize_narrow(ptr {}, i64 {}, i64 {}, i64 {}, i64 {}, i64 {})",
                    src.a, src.b, cnt.a, v.a, size, size
                ))?;
                let mut rv = V::with_b(Kind::Arr, p, cnt.a.clone());
                rv.ty = src.ty.clone();
                rv.layout = src.layout;
                rv.rng = src.rng;
                return self.temp_arr(rv, owned);
            }
            self.m.resize_i64 = true;
            let fill = self.fill_word(&v)?;
            let p = self.op(format!("call ptr @pruv_resize(ptr {}, i64 {}, i64 {}, i64 {fill})", src.a, src.b, cnt.a))?;
            let mut rv = V::with_b(Kind::Arr, p, cnt.a.clone());
            rv.ty = src.ty.clone();
            rv.rng = src.rng;
            return self.temp_arr(rv, owned);
        }
        if n == "print" {
            let x = self.ev(arg(a, 0)?, false)?;
            if x.k == Kind::I1 {
                let z = self.op(format!("zext i1 {} to i64", x.a))?;
                self.ins(format!("call void @pruv_print_bool(i64 {})", z))?;
            } else {
                match x.k {
                    // P3: u64/usize values above i64 max print through the unsigned runtime entry
                    Kind::Narrow(width) if width.bits == 64 && !width.signed => {
                        self.m.print_u64 = true;
                        self.ins(format!("call void @pruv_print_u64(i64 {})", x.a))?;
                    }
                    Kind::Narrow(width) if width.bits < 64 => {
                        let ext = if width.signed { "sext" } else { "zext" };
                        let value = self.op(format!("{ext} {} {} to i64", width.llvm(), x.a))?;
                        self.ins(format!("call void @pruv_print_i64(i64 {})", value))?;
                    }
                    _ => self.ins(format!("call void @pruv_print_i64(i64 {})", x.a))?,
                }
            }
            return Ok(V::unit());
        }
        if n == "is_char_boundary" {
            // G2 B2: argument order s -> i
            let s = self.ev(arg(a, 0)?, false)?;
            // SD-LANG-16 (R-6g8-2d): a String is read through its bytes
            let (sa, sb) = self.string_bytes(s)?;
            let i = self.ev(arg(a, 1)?, false)?;
            let c = self.str_boundary(&sa, &sb, &i.a)?;
            return Ok(V::new(Kind::I1, c));
        }
        if n == "floor_char_boundary" {
            // SD-LANG-20 (R-6b-5b): hand Rust `str::floor_char_boundary`: len(s) when i >= len(s), else step back from i
            // over continuation bytes (0b10xx_xxxx) to a boundary; --no-verify checks 0 <= i first
            let s = self.ev(arg(a, 0)?, false)?;
            let (sa, sb) = self.string_bytes(s)?;
            let i = self.ev(arg(a, 1)?, false)?;
            if !self.verified {
                let neg = self.op(format!("icmp slt i64 {}, 0", i.a))?;
                self.guard(&neg, Fail::Oob(i.a.clone(), sb.clone()), true)?;
            }
            let ge = self.op(format!("icmp sge i64 {}, {}", i.a, sb))?;
            let pre = self.cur.clone();
            let lloop = self.label("fcb.loop");
            let ltest = self.label("fcb.test");
            let lstep = self.label("fcb.step");
            let ljoin = self.label("fcb.join");
            self.condbr(&ge, &ljoin, &lloop)?;
            self.place(&lloop);
            let k = self.tmp();
            let km1 = self.tmp();
            self.ins(format!("{} = phi i64 [ {}, %{} ], [ {}, %{} ]", k, i.a, pre, km1, lstep))?;
            let z = self.op(format!("icmp eq i64 {}, 0", k))?;
            self.condbr(&z, &ljoin, &ltest)?;
            self.place(&ltest);
            let p = self.op(format!("getelementptr inbounds i8, ptr {}, i64 {}", sa, k))?;
            let b = self.op(format!("load i8, ptr {}, align 1", p))?;
            let mk = self.op(format!("and i8 {}, -64", b))?;
            let cont = self.op(format!("icmp eq i8 {}, -128", mk))?;
            self.condbr(&cont, &lstep, &ljoin)?;
            self.place(&lstep);
            self.ins(format!("{} = sub nsw i64 {}, 1", km1, k))?;
            self.br(&lloop)?;
            self.place(&ljoin);
            let r = self.op(format!(
                "phi i64 [ {}, %{} ], [ {}, %{} ], [ {}, %{} ]",
                sb, pre, k, lloop, k, ltest
            ))?;
            return Ok(V::new(Kind::I64, r));
        }
        if n == "trailing_zeros" {
            // R-6p-20b: cttz at the value's own width with zero defined (zero gives the width), as hand
            // `x.trailing_zeros()`; the count is at most 64 so the zero extension to i64 is exact.
            let x = self.ev(arg(a, 0)?, false)?;
            let w = x.k.int_width().unwrap_or(&crate::intwidth::I64);
            let ty = w.llvm();
            self.m.cttz.insert(w.bits as u32);
            let tz = self.op(format!("call {ty} @llvm.cttz.{ty}({ty} {}, i1 false)", x.a))?;
            let v = if ty == "i64" { tz } else { self.op(format!("zext {ty} {tz} to i64"))? };
            return Ok(V::new(Kind::I64, v));
        }
        if n == "div_euclid" || n == "rem_euclid" {
            // R-6p-5c (SD-LANG-1): sdiv / srem rounded to the Euclidean result; --no-verify checks the domain first
            let x = self.ev(arg(a, 0)?, false)?;
            let y = self.ev(arg(a, 1)?, false)?;
            if !self.verified {
                let nz = self.op(format!("icmp ne i64 {}, 0", y.a))?;
                let xmin = self.op(format!("icmp eq i64 {}, -9223372036854775808", x.a))?;
                let yneg1 = self.op(format!("icmp eq i64 {}, -1", y.a))?;
                let bad = self.op(format!("and i1 {}, {}", xmin, yneg1))?;
                let fine = self.op(format!("xor i1 {}, true", bad))?;
                let ok = self.op(format!("and i1 {}, {}", nz, fine))?;
                let what = format!("{} outside domain: need divisor != 0 and not i64::MIN / -1", n);
                self.guard(&ok, Fail::Panic1("pruv_panic_arith", what), false)?;
            }
            let q = self.op(format!("sdiv i64 {}, {}", x.a, y.a))?;
            let r = self.op(format!("srem i64 {}, {}", x.a, y.a))?;
            let neg = self.op(format!("icmp slt i64 {}, 0", r))?;
            let ypos = self.op(format!("icmp sgt i64 {}, 0", y.a))?;
            let v = if n == "div_euclid" {
                let step = self.op(format!("select i1 {}, i64 -1, i64 1", ypos))?;
                let q2 = self.op(format!("add i64 {}, {}", q, step))?;
                self.op(format!("select i1 {}, i64 {}, i64 {}", neg, q2, q))?
            } else {
                // |y| wraps for i64::MIN; r + |y| is then exact modulo 2^64 and in range
                let ny = self.op(format!("sub i64 0, {}", y.a))?;
                let ay = self.op(format!("select i1 {}, i64 {}, i64 {}", ypos, y.a, ny))?;
                let r2 = self.op(format!("add i64 {}, {}", r, ay))?;
                self.op(format!("select i1 {}, i64 {}, i64 {}", neg, r2, r))?
            };
            return Ok(V::new(Kind::I64, v));
        }
        if let Some(ins) = bit_llvm(n) {
            // P2: no flags, same IR with and without --no-verify
            let x = self.ev(arg(a, 0)?, false)?;
            let y = self.ev(arg(a, 1)?, false)?;
            if !self.verified && (n == "wrapping_shl" || n == "ushr") {
                // P2 batch 2: check the count before shifting
                self.guard_shift_count(&y.a)?;
            }
            let r = self.op(format!("{} i64 {}, {}", ins, x.a, y.a))?;
            return Ok(V::new(Kind::I64, r));
        }
        if crate::check::array_grow_builtin(n) {
            return self.array_grow_stmt(e);
        }
        if n == "pruv_slice_fill" {
            let Expr::InoutArg(dst) = &a[0] else { return Err("expected fill destination".into()); };
            let buf = self.ev(&dst.expr, false)?;
            let value = self.ev(&a[1], false)?;
            self.guard_buffer_elem(buf.ty.as_deref(), &value.a)?;
            let size = buffer_size(&buf);
            if size == 1 {
                let cast = if value.k == Kind::I1 { "zext i1" } else { "trunc i64" };
                let byte = self.op(format!("{cast} {} to i8", value.a))?;
                self.ins(format!("call void @llvm.memset.p0.i64(ptr {}, i8 {byte}, i64 {}, i1 false)", buf.a, buf.b))?;
            } else {
                let bits = if value.k == Kind::F64 {
                    self.op(format!("bitcast double {} to i64", value.a))?
                } else { value.a };
                self.m.fill = true;
                self.ins(format!("call void @pruv_fill_v2(ptr {}, i64 {}, i64 {bits}, i64 {size})", buf.a, buf.b))?;
            }
            return Ok(V::unit());
        }
        if matches!(n, "copy_range" | "copy_within" | "pruv_copy_slices") {
            let target = match arg(a, 0)? {
                Expr::InoutArg(ia) => ia.expr.as_ref(),
                other => other,
            };
            // SD-LANG 4 (R-6t-4a): a fixed `[T; N]` destination place copies into its own storage with the constant N
            let fixed = expr_ty(target).as_deref().and_then(fixed_key).filter(|_| n == "copy_range").and_then(|f| {
                f.fixed_parts().and_then(|(el, len)| crate::gtype::GType::array_of(el).map(|b| (b.to_key(), len)))
            });
            let dv = if let Some((bk, len)) = fixed {
                let p = self.inout_place_ptr(target)?;
                let mut v = V::with_b(Kind::Arr, p, len.to_string());
                v.ty = Some(bk);
                v
            } else {
                self.ev(target, false)?
            };
            let iv = self.ev(arg(a, 1)?, false)?;
            let within = n == "copy_within";
            // LG5: a copy_range whose source is the destination place reuses its loaded view and copies by memmove
            let overlap = within || crate::check::same_place(target, arg(a, 2)?);
            let (sv, jv, cnt) = if n == "pruv_copy_slices" {
                let end = self.ev(&a[2], false)?;
                let count = self.op(format!("sub i64 {}, {}", end.a, iv.a))?;
                if !self.verified {
                    let valid_dst = self.op(format!("icmp ule i64 {}, {}", iv.a, end.a))?;
                    let dst_end = self.op(format!("icmp ule i64 {}, {}", end.a, dv.b))?;
                    let ok = self.op(format!("and i1 {valid_dst}, {dst_end}"))?;
                    self.guard(&ok, Fail::Oob(iv.a.clone(), dv.b.clone()), false)?;
                }
                let src = self.ev(&a[3], false)?;
                let start = self.ev(&a[4], false)?;
                let limit = self.ev(&a[5], false)?;
                if !self.verified {
                    let valid_src = self.op(format!("icmp ule i64 {}, {}", start.a, limit.a))?;
                    let src_end = self.op(format!("icmp ule i64 {}, {}", limit.a, src.b))?;
                    let size = self.op(format!("sub i64 {}, {}", limit.a, start.a))?;
                    let equal = self.op(format!("icmp eq i64 {size}, {count}"))?;
                    let ok = self.op(format!("and i1 {valid_src}, {src_end}"))?;
                    let ok = self.op(format!("and i1 {ok}, {equal}"))?;
                    self.guard(&ok, Fail::Oob(start.a.clone(), src.b.clone()), false)?;
                }
                (src, start, V::new(vkind("usize"), count))
            } else if within {
                (dv.clone(), self.ev(arg(a, 2)?, false)?, self.ev(arg(a, 3)?, false)?)
            } else if overlap {
                (dv.clone(), self.ev(arg(a, 3)?, false)?, self.ev(arg(a, 4)?, false)?)
            } else {
                (self.ev(arg(a, 2)?, false)?, self.ev(arg(a, 3)?, false)?, self.ev(arg(a, 4)?, false)?)
            };
            if dv.k != Kind::Arr || sv.k != Kind::Arr {
                return Err(format!("{}{n}:{}:{}:operand", CPR_DIAG_TAG, e.line, e.col));
            }
            if !self.verified && n != "pruv_copy_slices" {
                // P13i2a.audit-1: the destination check (i < 0 || n < 0 || i > len(dst) - n) reports (i, len(dst)),
                // then the source check (j < 0 || j > len(src) - n) reports (j, len(src))
                let ta = self.op(format!("sub i64 {}, {}", dv.b, cnt.a))?;
                let c1 = self.op(format!("icmp slt i64 {}, 0", iv.a))?;
                let c3 = self.op(format!("icmp slt i64 {}, 0", cnt.a))?;
                let c4 = self.op(format!("icmp sgt i64 {}, {}", iv.a, ta))?;
                let o = self.op(format!("or i1 {}, {}", c1, c3))?;
                let o = self.op(format!("or i1 {}, {}", o, c4))?;
                self.guard(&o, Fail::Oob(iv.a.clone(), dv.b.clone()), true)?;
                let tb = self.op(format!("sub i64 {}, {}", sv.b, cnt.a))?;
                let c2 = self.op(format!("icmp slt i64 {}, 0", jv.a))?;
                let c5 = self.op(format!("icmp sgt i64 {}, {}", jv.a, tb))?;
                let o = self.op(format!("or i1 {}, {}", c2, c5))?;
                self.guard(&o, Fail::Oob(jv.a.clone(), sv.b.clone()), true)?;
            }
            let tyd = elem_ir(&dv);
            let tys = elem_ir(&sv);
            if !same_range_layout(&dv, &sv) {
                // Inferred layouts are pinned by the storage plan.
                return Err(format!("{}{n}:{}:{}:array layout", CPR_DIAG_TAG, e.line, e.col));
            }
            let pd = self.op(format!("getelementptr inbounds {}, ptr {}, i64 {}", tyd, dv.a, iv.a))?;
            let ps = self.op(format!("getelementptr inbounds {}, ptr {}, i64 {}", tys, sv.a, jv.a))?;
            let size = buffer_size(&dv);
            let nb = if size == 1 { cnt.a.clone() } else { self.op(format!("mul nuw nsw i64 {}, {size}", cnt.a))? };
            let intrinsic = if overlap { "memmove" } else { "memcpy" };
            self.ins(format!("call void @llvm.{intrinsic}.p0.p0.i64(ptr {}, ptr {}, i64 {}, i1 false)", pd, ps, nb))?;
            return Ok(V::unit());
        }
        if n == "find_byte" {
            // LB6 MC (R-6g5-3): the first b in a[lo..hi] via memchr, or hi; source order a, b, lo, hi (llvmgen.py)
            let av = self.ev(arg(a, 0)?, false)?;
            let bv = self.ev(arg(a, 1)?, false)?;
            let lo = self.ev(arg(a, 2)?, false)?;
            let hi = self.ev(arg(a, 3)?, false)?;
            if av.k != Kind::Arr || !is_bytes_ty(&av.ty) {
                return Err("find_byte is not supported by the llvm codegen layer for this operand yet".to_string());
            }
            if !self.verified {
                let c1 = self.op(format!("icmp slt i64 {}, 0", lo.a))?;
                let c2 = self.op(format!("icmp sgt i64 {}, {}", lo.a, hi.a))?;
                let c3 = self.op(format!("icmp sgt i64 {}, {}", hi.a, av.b))?;
                let o = self.op(format!("or i1 {}, {}", c1, c2))?;
                let o = self.op(format!("or i1 {}, {}", o, c3))?;
                self.guard(&o, Fail::Oob(hi.a.clone(), av.b.clone()), true)?;
                let o = self.op(format!("icmp ugt i64 {}, 255", bv.a))?;
                self.guard(&o, Fail::Elem(bv.a.clone(), "u8 0..=255"), true)?;
            }
            self.m.memchr = true;
            let n = self.op(format!("sub nsw i64 {}, {}", hi.a, lo.a))?;
            // an empty range has no match; alloc(0) may give a null data pointer, and memchr(null, _, 0) is UB
            let z = self.op(format!("icmp eq i64 {}, 0", n))?;
            let pre = self.cur.clone();
            let lcall = self.label("fb.call");
            let ljoin = self.label("fb.join");
            self.condbr(&z, &ljoin, &lcall)?;
            self.place(&lcall);
            let p = self.op(format!("getelementptr inbounds i8, ptr {}, i64 {}", av.a, lo.a))?;
            let b32 = self.op(format!("trunc i64 {} to i32", bv.a))?;
            let q = self.op(format!("call ptr @memchr(ptr {}, i32 {}, i64 {})", p, b32, n))?;
            let isnull = self.op(format!("icmp eq ptr {}, null", q))?;
            let qi = self.op(format!("ptrtoint ptr {} to i64", q))?;
            let bi = self.op(format!("ptrtoint ptr {} to i64", av.a))?;
            let d = self.op(format!("sub nsw i64 {}, {}", qi, bi))?;
            let r1 = self.op(format!("select i1 {}, i64 {}, i64 {}", isnull, hi.a, d))?;
            let lend = self.cur.clone();
            self.br(&ljoin)?;
            self.place(&ljoin);
            let r = self.op(format!("phi i64 [ {}, %{} ], [ {}, %{} ]", hi.a, pre, r1, lend))?;
            return Ok(V::new(Kind::I64, r));
        }
        if n == "eq_range" {
            // P17a: a[i..i+n] == b[j..j+n]; source order a, i, b, j, n
            let av = self.ev(arg(a, 0)?, false)?;
            let iv = self.ev(arg(a, 1)?, false)?;
            let bv = self.ev(arg(a, 2)?, false)?;
            let jv = self.ev(arg(a, 3)?, false)?;
            let cnt = self.ev(arg(a, 4)?, false)?;
            if av.k != Kind::Arr || bv.k != Kind::Arr {
                return Err(format!("{}{}:{}:operand", EQR_DIAG_TAG, e.line, e.col));
            }
            if !self.verified {
                // one combined check: i < 0 || j < 0 || n < 0 || i > len(a) - n || j > len(b) - n
                let ta = self.op(format!("sub i64 {}, {}", av.b, cnt.a))?;
                let tb = self.op(format!("sub i64 {}, {}", bv.b, cnt.a))?;
                let c1 = self.op(format!("icmp slt i64 {}, 0", iv.a))?;
                let c2 = self.op(format!("icmp slt i64 {}, 0", jv.a))?;
                let c3 = self.op(format!("icmp slt i64 {}, 0", cnt.a))?;
                let c4 = self.op(format!("icmp sgt i64 {}, {}", iv.a, ta))?;
                let c5 = self.op(format!("icmp sgt i64 {}, {}", jv.a, tb))?;
                let o = self.op(format!("or i1 {}, {}", c1, c2))?;
                let o = self.op(format!("or i1 {}, {}", o, c3))?;
                let o = self.op(format!("or i1 {}, {}", o, c4))?;
                let o = self.op(format!("or i1 {}, {}", o, c5))?;
                self.guard(&o, Fail::Oob(iv.a.clone(), av.b.clone()), true)?;
            }
            let tya = elem_ir(&av);
            let tyb = elem_ir(&bv);
            if !same_range_layout(&av, &bv) {
                return Err(format!("{}{}:{}:array layout", EQR_DIAG_TAG, e.line, e.col));
            }
            if matches!(arg(a, 4)?, Expr::IntLit(_)) && cnt.a == "0" {
                // an empty range is equal; alloc(0) may give a null data pointer, and memcmp(null, null, 0) is UB
                return Ok(V::new(Kind::I1, "true".to_string()));
            }
            let pa = self.op(format!("getelementptr inbounds {}, ptr {}, i64 {}", tya, av.a, iv.a))?;
            let pb = self.op(format!("getelementptr inbounds {}, ptr {}, i64 {}", tyb, bv.a, jv.a))?;
            let sz = buffer_size(&av);
            // Measured against hand Rust slice == (work/p16/perf, docs/L3_RESTRUCTURE_SPEC.md Appendix P16/P17a):
            // a literal n is a constant-size memcmp, which LLVM expands into wide loads; a dynamic n below
            // EQR_LOOP_MAX elements takes the inline loop, otherwise memcmp.
            let r;
            if matches!(arg(a, 4)?, Expr::IntLit(_)) {
                r = self.eqr_mem(&pa, &pb, &cnt.a, sz)?;
            } else {
                // the memcmp block is the taken successor: with the loop first, the in-loop memcmp
                // path measured 1.2x hand Rust (block layout around the call)
                let big = self.op(format!("icmp uge i64 {}, {}", cnt.a, EQR_LOOP_MAX))?;
                let lmem = self.label("eqr.mem");
                let lsmall = self.label("eqr.small");
                let ljoin = self.label("eqr.join");
                self.condbr(&big, &lmem, &lsmall)?;
                self.place(&lmem);
                let rm = self.eqr_mem(&pa, &pb, &cnt.a, sz)?;
                self.br(&ljoin)?;
                self.place(&lsmall);
                let rl = self.eqr_loop(tya, &pa, &pb, &cnt.a)?;
                let lend = self.cur.clone();
                self.br(&ljoin)?;
                self.place(&ljoin);
                r = self.op(format!("phi i1 [ {}, %{} ], [ {}, %{} ]", rm, lmem, rl, lend))?;
            }
            return Ok(V::new(Kind::I1, r));
        }
        if matches!(n, "load_be" | "load_le") {
            // P2 batch 4: array, then index
            let arr = self.word_array(arg(a, 0)?, false)?;
            let i = self.ev(arg(a, 1)?, false)?;
            let nb = crate::check::word_width(arg(a, 2)?).unwrap_or(0);
            let g = self.word_ptr(&arr, &i, nb)?;
            let kind = vkind(e.ty.as_deref().unwrap_or("i64"));
            let r = self.load_word(&g, nb, n == "load_le", kind != Kind::I64)?;
            return Ok(V::new(kind, r));
        }
        if matches!(n, "store_be" | "store_le") {
            // P2 batch 4: index, value, then the array
            let i = self.ev(arg(a, 1)?, false)?;
            let w = self.ev(arg(a, 2)?, false)?;
            let target = match arg(a, 0)? {
                Expr::InoutArg(ia) => ia.expr.as_ref(),
                other => other,
            };
            let arr = self.word_array(target, false)?;
            let nb = crate::check::word_width(arg(a, 3)?).unwrap_or(0);
            let g = self.word_ptr(&arr, &i, nb)?;
            self.store_word(&g, &w.a, nb, n == "store_le")?;
            return Ok(V::unit());
        }
        if matches!(n, "utf8_valid" | "str_from_utf8_view") {
            let b = self.ev(arg(a, 0)?, false)?;
            self.m.uses_utf8_valid = true;
            let ok = self.op(format!("call i1 @pruv_utf8_valid(ptr {}, i64 {})", b.a, b.b))?;
            if n == "str_from_utf8_view" {
                let ty = need_ty(&e.ty)?;
                let tagged = self.insert_sum_tag(ty, false, "zeroinitializer", &ok)?;
                let value = self.put(&tagged, ty, 1, &b, g_arg(ty), false)?;
                return Ok(V::agg(value, ty));
            }
            return Ok(V::new(Kind::I1, ok));
        }
        if n == "str_from_utf8" {
            let b = self.ev(arg(a, 0)?, false)?;
            if !self.verified && e as *const Call as usize != self.utf8_ok {
                self.m.uses_utf8_valid = true;
                self.m.uses_utf8_panic = true;
                let ok = self.op(format!("call i1 @pruv_utf8_valid(ptr {}, i64 {})", b.a, b.b))?;
                self.guard(&ok, Fail::Utf8(b.b.clone()), false)?;
            }
            // LG33 (G-DB54-2): an owned local [u8] at its last use (move_src): the str takes its block and cap
            if let Expr::Var(xv) = arg(a, 0)? {
                if self.moving.contains(&xv.name) {
                    self.take_array(&xv.name)?;
                    let mut rv = V::with_b(Kind::Arr, b.a.clone(), b.b.clone());
                    rv.ty = Some(STR.to_string());
                    rv.c = Some(capof(&b));
                    return self.temp_arr(rv, owned);
                }
            }
            let p = self.op(format!("call ptr @pruv_copy_v2(ptr {}, i64 {}, i64 1, i64 1)", b.a, b.b))?;
            let mut rv = V::with_b(Kind::Arr, p, b.b);
            rv.ty = Some(STR.to_string());
            return self.temp_arr(rv, owned);
        }
        if n == "str_into_bytes" {
            // Move evaluation clears the source slot. The descriptor keeps its capacity.
            let mut bytes = self.ev(arg(a, 0)?, true)?;
            bytes.ty = Some("array_u8".to_string());
            return self.temp_arr(bytes, owned);
        }
        if n == "str_bytes" {
            let mut bytes = self.ev(arg(a, 0)?, false)?;
            bytes.ty = Some("array_u8".to_string());
            bytes.p = None;
            bytes.c = None;
            return Ok(bytes);
        }
        if n == "subview" {
            let source = arg(a, 0)?;
            let mut base = self.ev(source, false)?;
            if matches!(expr_ty(source).as_deref(), Some("string" | "boxed_str")) {
                base = self.map_key_parts(base)?;
                base.ty = Some(STR.into());
            }
            let lo = self.ev(arg(a, 1)?, false)?;
            let hi = self.ev(arg(a, 2)?, false)?;
            let lo = self.index_word(lo)?;
            let hi = self.index_word(hi)?;
            let string_view = e.ty.as_deref() == Some(STR);
            let string_source = string_view && matches!(expr_ty(source).as_deref(), Some("str" | "string"));
            if !self.verified {
                let nonneg = self.op(format!("icmp sge i64 {}, 0", lo.a))?;
                let ordered = self.op(format!("icmp sle i64 {}, {}", lo.a, hi.a))?;
                let upper = self.op(format!("icmp sle i64 {}, {}", hi.a, base.b))?;
                let ok = self.op(format!("and i1 {}, {}", nonneg, ordered))?;
                let ok = self.op(format!("and i1 {}, {}", ok, upper))?;
                if string_source {
                    // A failing guard releases its owners before reporting the already known reason.
                    let fail = |reason| Fail::Slice(reason, base.b.clone(), lo.a.clone(), hi.a.clone());
                    self.guard(&ok, fail("string slice out of bounds"), false)?;
                    let c1 = self.str_boundary(&base.a, &base.b, &lo.a)?;
                    let c2 = self.str_boundary(&base.a, &base.b, &hi.a)?;
                    let ok = self.op(format!("and i1 {}, {}", c1, c2))?;
                    self.guard(&ok, fail("UTF-8 boundary error"), false)?;
                } else {
                    self.guard(&ok, Fail::Oob(lo.a.clone(), base.b.clone()), false)?;
                    if string_view {
                        // same order as the py compiler: the UTF-8 check on the span, then the view itself
                        self.m.uses_utf8_valid = true;
                        self.m.uses_utf8_panic = true;
                        let length = self.op(format!("sub i64 {}, {}", hi.a, lo.a))?;
                        let g = self.op(format!("getelementptr inbounds i8, ptr {}, i64 {}", base.a, lo.a))?;
                        let okv = self.op(format!("call i1 @pruv_utf8_valid(ptr {}, i64 {})", g, length))?;
                        self.guard(&okv, Fail::Utf8(length), false)?;
                    }
                }
            }
            let length = self.op(format!("sub i64 {}, {}", hi.a, lo.a))?;
            base.a = self.op(format!("getelementptr inbounds {}, ptr {}, i64 {}", elem_ir(&base), base.a, lo.a))?;
            base.b = length;
            base.p = None;
            base.c = None;
            if string_view {
                base.ty = Some(STR.to_string());
            }
            return Ok(base);
        }
        if n == "substr" {
            // G2 B2: argument order s -> lo -> hi
            let s = self.ev(arg(a, 0)?, false)?;
            let lo = self.ev(arg(a, 1)?, false)?;
            let hi = self.ev(arg(a, 2)?, false)?;
            let (p, d);
            if self.verified {
                d = self.op(format!("sub i64 {}, {}", hi.a, lo.a))?;
                let g = self.op(format!("getelementptr inbounds i8, ptr {}, i64 {}", s.a, lo.a))?;
                p = self.op(format!("call ptr @pruv_copy_v2(ptr {}, i64 {}, i64 1, i64 1)", g, d))?;
            } else {
                // SD-LANG-19: the checks run here, so a failing one releases the live owners (run_fail) first
                let nonneg = self.op(format!("icmp sge i64 {}, 0", lo.a))?;
                let ordered = self.op(format!("icmp sle i64 {}, {}", lo.a, hi.a))?;
                let upper = self.op(format!("icmp sle i64 {}, {}", hi.a, s.b))?;
                let ok = self.op(format!("and i1 {}, {}", nonneg, ordered))?;
                let ok = self.op(format!("and i1 {}, {}", ok, upper))?;
                let fail = |reason| Fail::Slice(reason, s.b.clone(), lo.a.clone(), hi.a.clone());
                self.guard(&ok, fail("string slice out of bounds"), false)?;
                let c1 = self.str_boundary(&s.a, &s.b, &lo.a)?;
                let c2 = self.str_boundary(&s.a, &s.b, &hi.a)?;
                let ok = self.op(format!("and i1 {}, {}", c1, c2))?;
                self.guard(&ok, fail("UTF-8 boundary error"), false)?;
                d = self.op(format!("sub i64 {}, {}", hi.a, lo.a))?;
                let g = self.op(format!("getelementptr inbounds i8, ptr {}, i64 {}", s.a, lo.a))?;
                p = self.op(format!("call ptr @pruv_copy_v2(ptr {}, i64 {}, i64 1, i64 1)", g, d))?;
            }
            let mut rv = V::with_b(Kind::Arr, p, d);
            rv.ty = Some(STR.to_string());
            return self.temp_arr(rv, owned);
        }
        let funcs = self.funcs;
        let f = match funcs.get(n) {
            Some(f) => *f,
            None => return Err(format!("llvmgen: unsupported call in code: {}", n)),
        };
        if f.foreign.is_some() {
            // G6 A3: trusted rust fn through its bridge adapter
            return self.trusted_call(f, e, owned);
        }
        let mut args: Vec<String> = Vec::new();
        let mut pending: Vec<usize> = Vec::new();
        for (i, x) in a.iter().enumerate() {
            let prm = f.params.get(i).ok_or_else(|| IDX_ERR.to_string())?;
            if fixed_key(&prm.ty).is_some() {
                // P7-1: inout passes the caller's array; by value passes a fresh copy (so the callee never sees a
                // later write through an inout argument of the same call)
                let p = match x {
                    // P7-1 B: a field path passes the field's own storage, not a spilled copy
                    Expr::InoutArg(ix) if matches!(&*ix.expr, Expr::FieldAccess(_)) => self.place_ptr(&ix.expr)?,
                    Expr::InoutArg(ix) => self.fixed_ptr(&ix.expr)?,
                    _ => {
                        let tmp = self.new_out(&prm.ty);
                        self.fixed_fill(&tmp, x)?;
                        tmp
                    }
                };
                args.push(format!("ptr {}", p));
                continue;
            }
            if let Expr::InoutArg(ix) = x {
                if let Some(sl) = self.byte_bool_slot(&ix.expr)? {
                    // GAPFIX14C3-L1: a bool array element binding is a byte; the callee's inout bool is an i1 slot, so
                    // the call gets an i1 copy (copy-in here, copy-out after the call in `ev_call`)
                    let tmp = format!("%bb{}", self.nslot);
                    self.nslot += 1;
                    self.allocas.push(format!("{} = alloca i1", tmp));
                    let c = self.load(&sl)?;
                    self.ins(format!("store i1 {}, ptr {}", c.a, tmp))?;
                    self.byte_bool_out.push((tmp.clone(), sl));
                    args.push(format!("ptr {}", tmp));
                } else if self.is_ext(&prm.ty) || inout_slot_param(prm, self.m.resize_params.contains(&(f.name.clone(), i))) {
                    let p = self.inout_place_ptr(&ix.expr)?;
                    args.push(format!("ptr {}", p));
                } else if let Some(n) = expr_ty(&ix.expr).as_deref().filter(|t| crate::gtype::key_is_fixed_borrow(t, &prm.ty))
                    .and_then(fixed_key).and_then(|f| f.fixed_parts().map(|(_, n)| n)) {
                    // SD-LANG-2 R-6t-4d: a fixed [T; N] place lent inout to a non-resizing [T]: its address and N
                    let p = self.fixed_ptr(&ix.expr)?;
                    args.push(format!("ptr {}", p));
                    args.push(format!("i64 {}", n));
                } else {
                    // The caller's array pointer and length stay borrowed.
                    let v = self.ev(&ix.expr, false)?;
                    args.push(format!("ptr {}", v.a));
                    if v.k != Kind::Coll {
                        // G-LG7-1: an inout Vec passes only its opaque handle
                        args.push(format!("i64 {}", v.b));
                    }
                }
                continue;
            }
            if self.is_ext(&prm.ty) && prm.take {
                // LG9: the callee owns (and drops) fresh storage holding an owned value
                let v = self.ev(x, true)?;
                let sp = self.spill(&v)?;
                // until the call the caller still owns it, so a failure in a later argument drops it
                let mut held = v.clone();
                held.p = Some(sp.clone());
                if let Some(region) = self.temps.last_mut() {
                    pending.push(region.len());
                    region.push(held);
                }
                args.push(format!("ptr {}", sp));
                continue;
            }
            if !prm.take {
                self.read_call_arg(prm, x, &mut args)?;
                continue;
            }
            // a `take` argument (read arguments went through read_call_arg)
            let v = self.ev(x, true)?;
            // SD-LANG-19: a moved owner stays a pending temporary until the call (a cost or later argument stop frees it)
            if self.owned_field(&prm.ty) {
                if let Some(region) = self.temps.last_mut() {
                    pending.push(region.len());
                    region.push(v.clone());
                }
            }
            match v.k {
                Kind::Coll => args.push(format!("ptr {}", v.a)), // G6 A3: opaque handle
                Kind::Arr => {
                    args.push(format!("ptr {}", v.a));
                    args.push(format!("i64 {}", v.b));
                    if is_array_name(&prm.ty) {
                        args.push(format!("i64 {}", capof(&v)));
                    }
                }
                Kind::Opt => {
                    let g = self.agg(&v)?;
                    args.push(format!("{} {}", OPT, g));
                }
                Kind::Agg => {
                    let ty = need_ty(&v.ty)?;
                    args.push(format!("{} {}", lty(ty), v.a));
                }
                k => args.push(format!("{} {}", k.name(), v.a)),
            }
        }
        if self.cost { self.cost_call(&f.name, &args)?; }
        for at in pending.iter().rev() {
            // the callee owns the moved arguments from here
            if let Some(region) = self.temps.last_mut() {
                region.remove(*at);
            }
        }
        let mut callee = if self.m.explicit {
            // G4 A3 (docs/G4_SPEC.md 4): verified calls go to the body (requires proved); safe-mode calls go through the
            // checked wrapper only when the callee has a requires (no wrapper exists otherwise)
            format!("@{}__pruv_{}", mangle(&f.name), if !self.verified && !f.requires.is_empty() { "entry" } else { "body" })
        } else {
            format!("@{}__pruv_{}", mangle(&f.name), if self.verified { "body" } else { "entry" })
        };
        // GAPFIX-23: host views passed whole go to the callee's host-view clone (host_view_params checked that each such
        // callee parameter qualifies), keyed by position and root
        let roots: Vec<(usize, (String, String))> = e.args.iter().enumerate().filter_map(|(k, a)| match a {
            Expr::Var(v) => self.hv.get(&v.name).map(|r| (k, r.clone())),
            _ => None,
        }).collect();
        let nested: Vec<_> = e.args.iter().enumerate().filter_map(|(k, a)| match a {
            Expr::Var(v) => self.hv_nested.get(&v.name).map(|shim| (k, shim.clone())),
            _ => None,
        }).collect();
        if !roots.is_empty() || !nested.is_empty() {
            // length-prefixed parts, so distinct (position, root) lists never spell the same name (GAPFIX-23 audit)
            let key: String = roots.iter().map(|(k, (rf, rp))| { let (rf, rp) = (mangle(rf), mangle(rp)); format!("_{k}_{}{rf}_{}{rp}", rf.len(), rp.len()) }).collect();
            let nested_key: String = nested.iter().map(|(k, shim)| format!("_n{k}_{}{shim}", shim.len())).collect();
            let name = format!("{}__hv{key}{nested_key}__pruv_body", mangle(&f.name));
            let map = roots.into_iter().map(|(k, r)| (f.params[k].name.clone(), r)).collect();
            self.m.hv_clones.entry(name.clone()).or_insert_with(|| (f.name.clone(), map, nested.into_iter().map(|(k, shim)| (f.params[k].name.clone(), shim)).collect()));
            callee = format!("@{name}");
            args.push("ptr %hv.t".to_string());
            args.push("ptr %hv.k".to_string());
        }
        if fixed_key(&f.ret).is_some() {
            // P7-1: the callee writes the array into fresh caller storage; the value is that address
            let outp = self.new_out(&f.ret);
            let mut all: Vec<String> = vec![format!("ptr {}", outp)];
            all.extend(args.iter().cloned());
            self.ins(format!("call void {}({})", callee, all.join(", ")))?;
            return Ok(V::agg(outp, &f.ret));
        }
        if self.is_ext(&f.ret) {
            // G9 A3: explicit output storage; the result is a fresh owned value
            let outp = self.new_out(&f.ret);
            let mut all: Vec<String> = vec![format!("ptr {}", outp)];
            all.extend(args.iter().cloned());
            self.ins(format!("call void {}({})", callee, all.join(", ")))?;
            let r = self.op(format!("load {}, ptr {}", lty(&f.ret), outp))?;
            return self.fresh(V::agg_p(r, &f.ret, outp), owned);
        }
        let argl = args.join(", ");
        if f.ret == "unit" {
            self.ins(format!("call void {}({})", callee, argl))?;
            return Ok(V::unit());
        }
        if view_ret(f) {
            // R-6g9-1: a borrowed view of the caller's sources: not a temporary, never freed
            return self.call_view(f, &callee, &argl);
        }
        let r = self.op(format!("call {} {}({})", lty(&f.ret), callee, argl))?;
        if crate::intwidth::of(&f.ret).is_some() || matches!(f.ret.as_str(), "bool" | "f64") {
            return Ok(V::new(vkind(&f.ret), r));
        }
        if is_collection(&f.ret) {
            // G6 A3: fresh owned handle; a temporary unless the caller takes it
            let rv = V { layout: "i64", rng: None, k: Kind::Coll, a: r, b: "None".to_string(), ty: Some(f.ret.clone()), p: None, mv: None, c: None };
            return self.temp_arr(rv, owned);
        }
        if self.record_option(&f.ret) {
            return self.fresh(V::agg(r, &f.ret), owned);
        }
        if is_agg(&f.ret) {
            return Ok(V::agg(r, &f.ret));
        }
        let x0 = self.op(format!("extractvalue {} {}, 0", lty(&f.ret), r))?;
        let x1 = self.op(format!("extractvalue {} {}, 1", lty(&f.ret), r))?;
        if is_arr_name(&f.ret) {
            let x2 = self.op(format!("extractvalue {} {}, 2", lty(&f.ret), r))?; // P3: the cap travels with the returned buffer
            let mut rv = V::with_b(Kind::Arr, x0, x1);
            rv.c = Some(x2);
            rv.layout = self.m.storage.layout_of(f);
            rv.rng = self.m.storage.range_of(f);
            if let Some(t) = elem_ty(&f.ret) {
                rv.ty = Some(t); // G2 A5
            }
            return self.temp_arr(rv, owned);
        }
        Ok(V::with_b(Kind::Opt, x0, x1))
    }

    fn call_view(&mut self, f: &Function, callee: &str, argl: &str) -> R<V> {
        let r = self.op(format!("call {VIEW} {}({})", callee, argl))?;
        let x0 = self.op(format!("extractvalue {VIEW} {}, 0", r))?;
        let x1 = self.op(format!("extractvalue {VIEW} {}, 1", r))?;
        let mut rv = V::with_b(Kind::Arr, x0, x1);
        rv.ty = elem_ty(&f.ret);
        rv.layout = self.m.storage.layout_of(f);
        rv.rng = self.m.storage.range_of(f);
        Ok(rv)
    }

    // ---------- G6 A3: catalog operations and trusted rust fn through the bridge ----------
    /// Bridge arguments (type, value) of an evaluated value: handle ptr, bool as i64 0/1, (ptr, len), i64.
    fn g6_arg(&mut self, v: &V) -> R<Vec<(String, String)>> {
        if v.k == Kind::Coll {
            return Ok(vec![("ptr".to_string(), v.a.clone())]);
        }
        if v.k == Kind::I1 {
            let z = self.op(format!("zext i1 {} to i64", v.a))?;
            return Ok(vec![("i64".to_string(), z)]);
        }
        if v.k == Kind::Arr {
            return Ok(vec![("ptr".to_string(), v.a.clone()), ("i64".to_string(), v.b.clone())]);
        }
        if v.k == Kind::F64 {
            // R-6z1-9: the adapter slot carries the f64 bit pattern
            let bits = self.op(format!("bitcast double {} to i64", v.a))?;
            return Ok(vec![("i64".to_string(), bits)]);
        }
        Ok(vec![("i64".to_string(), v.a.clone())])
    }

    /// Fresh entry-block out slot of the given llvm type; returns its name.
    fn g6_out(&mut self, kind: &str) -> String {
        let base = format!("%g{}", self.nslot);
        self.nslot += 1;
        self.allocas.push(format!("{} = alloca {}", base, kind));
        base
    }

    fn string_value(&mut self, data: &str, len: &str, cap: &str, owned: bool) -> R<V> {
        let a = self.op(format!("insertvalue {ARR} zeroinitializer, ptr {data}, 0"))?;
        let b = self.op(format!("insertvalue {ARR} {a}, i64 {len}, 1"))?;
        let header = self.op(format!("insertvalue {ARR} {b}, i64 {cap}, 2"))?;
        self.fresh(V::agg(header, "string"), owned)
    }

    fn string_guard(&mut self, cond: &str, name: &str, rule: &str) -> R<()> {
        let message = if self.m.foreign_requires {
            format!("pruv: foreign requires violated: {name}: {rule}\n")
        } else {
            let detail = match name {
                "string_byte" => "index",
                "string_reserve" | "string_with_capacity" => "capacity",
                _ if rule.starts_with("c is") || rule.starts_with("a u8 pushed") => "char",
                _ => "length",
            };
            format!("pruv: invalid representation: {detail}\n")
        };
        self.guard(cond, Fail::ForeignString(message), false)
    }

    fn string_charge(&mut self, n: &str, count: &str) -> R<()> {
        if let Some(budget) = self.m.foreign_budget {
            let ok = self.op(format!("icmp ule i64 {count}, {budget}"))?;
            self.guard(&ok, Fail::ForeignString(format!("pruv: foreign contract undefined: {n}: budget\n")), false)?;
        }
        Ok(())
    }

    fn boxed_text(&mut self, data: &str, len: &str) -> R<V> {
        let p = self.op(format!("insertvalue {VIEW} zeroinitializer, ptr {data}, 0"))?;
        let pair = self.op(format!("insertvalue {VIEW} {p}, i64 {len}, 1"))?;
        Ok(V::agg(pair, "boxed_str"))
    }

    fn string_bytes(&mut self, v: V) -> R<(String, String)> {
        if v.ty.as_deref() == Some("boxed_str") {
            return Ok((self.op(format!("extractvalue {VIEW} {}, 0", v.a))?,
                self.op(format!("extractvalue {VIEW} {}, 1", v.a))?));
        }
        if v.k == Kind::Agg {
            let buf = NativeVec::unpack(self, &v.a, false)?;
            Ok((buf.data, buf.len))
        } else {
            Ok((v.a, v.b))
        }
    }

    fn native_string(&mut self, e: &Call, owned: bool) -> R<V> {
        let n = e.name.as_str();
        if matches!(n, "string_into_boxed_str" | "boxed_str_into_string") {
            self.m.g6_v2 = true;
            self.m.vec_elems.insert(("u8".into(), false));
            let text = self.ev(arg(&e.args, 0)?, true)?;
            if n == "boxed_str_into_string" {
                let (data, len) = self.string_bytes(text)?;
                return self.string_value(&data, &len, &len, owned);
            }
            self.m.shrink = true;
            let buf = NativeVec::unpack(self, &text.a, false)?;
            let data = self.op(format!("call ptr @pruv_shrink_v2(ptr {}, i64 {}, i64 {}, i64 1, i64 1)", buf.data, buf.cap, buf.len))?;
            let result = self.boxed_text(&data, &buf.len)?;
            return self.fresh(result, owned);
        }
        if matches!(n, "string_lowercase" | "string_from_utf8_lossy") {
            self.m.g6_v2 = true;
            self.m.vec_elems.insert(("u8".into(), false));
            let (method, text) = if n == "string_from_utf8_lossy" {
                ("lossy", self.ev(arg(&e.args, 0)?, false)?)
            } else {
                ("string", self.ev_text_view(arg(&e.args, 0)?)?)
            };
            self.m.unicode_ops.insert(method.into());
            let slot = self.g6_out(ARR);
            self.ins(format!("call void @{}pruv_unicode_{method}(ptr {}, i64 {}, ptr {slot})", self.m.sym_pre, text.a, text.b))?;
            let header = self.op(format!("load {ARR}, ptr {slot}"))?;
            return self.fresh(V::agg(header, "string"), owned);
        }
        if n == "string_trim" {
            let text = self.ev_text_view(arg(&e.args, 0)?)?;
            self.m.unicode_ops.insert("trim".into());
            let slot = self.g6_out("i64");
            let data = self.op(format!("call ptr @{}pruv_unicode_trim(ptr {}, i64 {}, ptr {slot})", self.m.sym_pre, text.a, text.b))?;
            let len = self.op(format!("load i64, ptr {slot}"))?;
            let mut v = V::with_b(Kind::Arr, data, len);
            v.ty = Some(STR.into());
            v.layout = "i8";
            return Ok(v);
        }
        if matches!(n, "string_replace" | "string_contains_text" | "string_contains_char" | "string_trim_char") {
            let text = self.ev_text_view(arg(&e.args, 0)?)?;
            let (p, nbytes) = (text.a, text.b);
            let (pat, width) = if expr_ty(&e.args[1]).as_deref() == Some("char") {
                let scalar = self.ev(arg(&e.args, 1)?, false)?;
                let wide = self.op(format!("zext i32 {} to i64", scalar.a))?;
                let bytes = self.g6_out("[4 x i8]");
                self.encode_char(&wide, &bytes)?;
                let width = self.utf8_char(&bytes, true)?.a;
                (bytes, width)
            } else {
                let v = self.ev_text_view(arg(&e.args, 1)?)?;
                (v.a, v.b)
            };
            if n == "string_replace" {
                self.m.g6_v2 = true;
                self.m.vec_elems.insert(("u8".into(), false));
                let to = self.ev_text_view(arg(&e.args, 2)?)?;
                let len = self.op(format!("call i64 @pruv_text_replace_len(ptr {p}, i64 {nbytes}, ptr {pat}, i64 {width}, i64 {})", to.b))?;
                if !self.verified {
                    let ok = self.op(format!("icmp ule i64 {len}, {}", 1u64 << 40))?;
                    self.guard(&ok, Fail::RequiresFreed(n.into(), "total length <= 2^40".into()), false)?;
                }
                let dst = self.op(format!("call ptr @pruv_alloc_u8(i64 {len}, i64 0)"))?;
                self.ins(format!("call void @pruv_text_replace_write(ptr {dst}, ptr {p}, i64 {nbytes}, ptr {pat}, i64 {width}, ptr {}, i64 {})", to.a, to.b))?;
                return self.string_value(&dst, &len, &len, owned);
            }
            if n == "string_trim_char" {
                let range = self.op(format!("call {{i64,i64}} @pruv_text_trim(ptr {p}, i64 {nbytes}, ptr {pat}, i64 {width})"))?;
                let lo = self.op(format!("extractvalue {{i64,i64}} {range}, 0"))?;
                let hi = self.op(format!("extractvalue {{i64,i64}} {range}, 1"))?;
                let data = self.op(format!("getelementptr i8, ptr {p}, i64 {lo}"))?;
                let len = self.op(format!("sub i64 {hi}, {lo}"))?;
                let mut v = V::with_b(Kind::Arr, data, len);
                v.ty = Some(STR.into());
                v.layout = "i8";
                return Ok(v);
            }
            let at = self.op(format!("call i64 @pruv_text_find(ptr {p}, i64 {nbytes}, ptr {pat}, i64 {width}, i64 0)"))?;
            return Ok(V::new(Kind::I1, self.op(format!("icmp sge i64 {at}, 0"))?));
        }
        if !matches!(n, "string_eq" | "str_cmp") { self.m.vec_elems.insert(("u8".into(), false)); }
        if n == "string_new" { return Ok(V::agg("zeroinitializer", "string")); }
        let update = matches!(n, "string_push_f64" | "string_push_int" | "string_push_int_pad" | "string_push_uint" | "string_push_str" | "string_push_char" | "string_prepend_char" | "string_reserve" | "string_truncate");
        let x = if n == "string_from" {
            self.ev_text_view(arg(&e.args, 0)?)? // GAPFIX-14a S1: copy a String place's bytes
        } else {
            self.ev(arg(&e.args, 0)?, update || n == "string_into_str" || n == "str_into_string" && matches!(e.args.first(), Some(Expr::Move(_))))?
        };
        if n == "str_cmp" {
            let (pa, na) = self.string_bytes(x)?;
            let y = self.ev(arg(&e.args, 1)?, false)?;
            let (pb, nb) = self.string_bytes(y)?;
            return Ok(V::new(Kind::I64, self.str_cmp(&pa, &na, &pb, &nb)?));
        }
        if n == "string_eq" {
            let (a, al) = self.string_bytes(x)?;
            let rhs = self.ev(arg(&e.args, 1)?, false)?;
            let (b, bl) = self.string_bytes(rhs)?;
            let r = self.text_eq(&a, &al, &b, &bl, "strcmp", "strdone")?;
            return Ok(V::new(Kind::I1, r));
        }
        self.m.g6_v2 = true;
        if n == "str_into_string" {
            // R-6e-23b (SD-LANG-15): an owned str local / take parameter hands its buffer, length and capacity to the
            // String (the moved slot is left empty). An owned temporary can do the same.
            let bounded = self.op(format!("icmp ule i64 {}, 1099511627776", x.b))?;
            self.string_guard(&bounded, n, "len(text) <= 2^40")?;
            // Keep the result registered until the guard succeeds. A borrowed call result
            // has no descriptor of its own in the temporary region.
            let result_temp = matches!(e.args.first(), Some(Expr::Call(_))) && self.temps.last().and_then(|r| r.last())
                .is_some_and(|t| t.k == Kind::Arr && t.ty.as_deref() == Some(STR) && t.a == x.a && t.b == x.b && t.c == x.c);
            if result_temp {
                self.temps.last_mut().unwrap().pop();
            }
            if result_temp || matches!(e.args.first(), Some(Expr::Move(_))) {
                return self.string_value(&x.a, &x.b, &capof(&x), owned);
            }
            let data = self.op(format!("call ptr @pruv_copy_v2(ptr {}, i64 {}, i64 1, i64 1)", x.a, x.b))?;
            return self.string_value(&data, &x.b, &x.b, owned);
        }
        if n == "string_from" {
            let bounded = self.op(format!("icmp ule i64 {}, 1099511627776", x.b))?;
            self.string_guard(&bounded, n, "len(text) <= 2^40")?;
            self.string_charge(n, &x.b)?;
            let data = self.op(format!("call ptr @pruv_copy_v2(ptr {}, i64 {}, i64 1, i64 1)", x.a, x.b))?;
            return self.string_value(&data, &x.b, &x.b, owned);
        }
        let capacity = n == "string_with_capacity";
        let header = if capacity { "zeroinitializer" } else { &x.a };
        let buf = if x.ty.as_deref() == Some("boxed_str") {
            let (data, len) = self.string_bytes(x.clone())?;
            NativeVec { data, cap: len.clone(), len, head: None }
        } else { NativeVec::unpack(self, header, false)? };
        if matches!(n, "string_into_str" | "string_to_str") {
            if n == "string_to_str" { self.string_charge(n, &buf.len)?; }
            let mut take = n == "string_into_str";
            if let Some(Expr::Var(var)) = e.args.first() {
                if !self.cost && (self.ret_take.contains(&var.name) || self.take_let.contains(&var.name)) {
                    let slot = self.lookup(&var.name)?.val().clone();
                    self.ins(format!("store {ARR} zeroinitializer, ptr {}", slot.a))?;
                    take = true;
                }
            }
            let data = if take { buf.data } else {
                self.op(format!("call ptr @pruv_copy_v2(ptr {}, i64 {}, i64 1, i64 1)", buf.data, buf.len))?
            };
            let mut view = V::with_b(Kind::Arr, data, buf.len);
            view.ty = Some(STR.into());
            if take { view.c = Some(buf.cap); }
            return self.temp_arr(view, owned);
        }
        if n == "string_truncate" {
            // SD-LANG-16 (R-6g8-2d, gap 59): keep the buffer and capacity, set the length (`s.truncate(m)`);
            // m must be <= len and not land inside a UTF-8 sequence
            let m = self.ev(arg(&e.args, 1)?, false)?.a;
            let at_end = self.op(format!("icmp eq i64 {m}, {}", buf.len))?;
            let inside = self.op(format!("icmp ult i64 {m}, {}", buf.len))?;
            let pre = self.cur.clone();
            let chk = self.label("strcut");
            let done = self.label("strcutok");
            self.condbr(&inside, &chk, &done)?;
            self.place(&chk);
            let p = self.op(format!("getelementptr inbounds i8, ptr {}, i64 {m}", buf.data))?;
            let byte = self.op(format!("load i8, ptr {p}"))?;
            let top = self.op(format!("and i8 {byte}, -64"))?;
            let lead = self.op(format!("icmp ne i8 {top}, -128"))?;
            self.br(&done)?;
            self.place(&done);
            let ok = self.op(format!("phi i1 [{at_end}, %{pre}], [{lead}, %{chk}]"))?;
            self.string_guard(&ok, n, "0 <= m && m <= len(s) && is_char_boundary(s, m)")?;
            // SD-LANG-17 end audit (A): as the Rust wrapper, charge the snapshot (len(s)) and the prefix compare (m)
            if self.m.foreign_budget.is_some() {
                let cost = self.op(format!("add i64 {}, {m}", buf.len))?;
                self.string_charge(n, &cost)?;
            }
            return self.string_value(&buf.data, &m, &buf.cap, owned);
        }
        let pending = self.temps.last().map_or(0, |temps| temps.len());
        if update { self.temps.last_mut().ok_or_else(|| IDX_ERR.to_string())?.push(x.clone()); }
        let mut y = if capacity { x } else if n == "string_push_str" {
            self.ev_text_view(arg(&e.args, 1)?)? // GAPFIX-14a S1: append a String place's bytes in place
        } else { self.ev(arg(&e.args, 1)?, false)? };
        // LG-LLVM-6 (per-push guards): a `char` value is a Unicode scalar by its type (a literal, a decoded char of a
        // valid str, or a checked conversion), as Rust's `push(c: char)` takes it; only an i64 code point is checked
        let typed_char = matches!(y.k, Kind::Narrow(w) if w.is_char());
        let ascii_byte = matches!(n, "string_push_char" | "string_prepend_char") && y.k == vkind("u8");
        if ascii_byte {
            let ok = self.op(format!("icmp ult i8 {}, 128", y.a))?;
            self.string_guard(&ok, n, "a u8 pushed as a char must be ASCII (< 128)")?;
        }
        if let Kind::Narrow(w) = y.k {
            if w.is_char() {
                // R-6g8-2b: a char argument is its code point (u32), widened to the i64 shim value
                y = V::new(Kind::I64, self.op(format!("zext i32 {} to i64", y.a))?);
            }
        }
        let (data, len, cap) = (buf.data, buf.len, buf.cap);
        if n == "string_byte" {
            let ok = self.op(format!("icmp ult i64 {}, {len}", y.a))?;
            self.string_guard(&ok, n, "0 <= i && i < len(s)")?;
            self.string_charge(n, "1")?;
            let ptr = self.op(format!("getelementptr inbounds i8, ptr {data}, i64 {}", y.a))?;
            let byte = self.op(format!("load i8, ptr {ptr}"))?;
            return Ok(V::new(Kind::I64, self.op(format!("zext i8 {byte} to i64"))?));
        }
        let reserve = capacity || n == "string_reserve";
        // LG-LLVM-8: an ASCII push into spare room is one byte store, as Rust's `String::push` (len_utf8 == 1 and
        // len < cap). The test also keeps this call's guard bound (len(s) + 4 <= 2^40), so every input the guards
        // below would stop still takes the general path; that path is unchanged. Not with a foreign budget (charged
        // per call below).
        let mut fast: Option<(String, String)> = None;
        let orig_cap = cap.clone();
        let fast_join = if n == "string_push_char" && !ascii_byte && self.m.foreign_budget.is_none() {
            let small = self.op(format!("icmp ult i64 {}, 128", y.a))?;
            let room = self.op(format!("icmp ult i64 {len}, {cap}"))?;
            let bound = self.op(format!("icmp ult i64 {len}, 1099511627773"))?;
            let fits = self.op(format!("and i1 {room}, {bound}"))?;
            let ok = self.op(format!("and i1 {small}, {fits}"))?;
            let (quick, general, join) = (self.label("pushascii"), self.label("pushwide"), self.label("pushed"));
            self.condbr(&ok, &quick, &general)?;
            self.place(&quick);
            let slot = self.op(format!("getelementptr inbounds i8, ptr {data}, i64 {len}"))?;
            let byte = self.op(format!("trunc i64 {} to i8", y.a))?;
            self.ins(format!("store i8 {byte}, ptr {slot}"))?;
            let next = self.op(format!("add nuw nsw i64 {len}, 1"))?;
            fast = Some((self.cur.clone(), next));
            self.br(&join)?;
            self.place(&general);
            Some(join)
        } else {
            None
        };
        let (src, add) = if reserve {
            let ok = self.op(format!("icmp ule i64 {}, 1099511627776", y.a))?;
            self.string_guard(&ok, n, "0 <= n && n <= 2^40")?;
            (String::new(), y.a.clone())
        } else if n == "string_push_f64" {
            self.m.f64_text = true;
            let ok = self.op(format!("icmp ule i64 {len}, 1099511627376"))?;
            self.string_guard(&ok, n, "len(s) + 400 <= 2^40")?;
            let bytes = self.g6_out("[400 x i8]");
            let count = self.op(format!("call i64 @pruv_f64_display(double {}, ptr {bytes})", y.a))?;
            (bytes, count)
        } else if n == "string_push_uint" {
            // GAPFIX-18 (LMAPWD-G2): a value below 2^63 is the i64 text; from 2^63 the text of x / 10 (19 digits)
            // then the last digit x % 10, written at out[count] (out has 20 bytes; a dead store when not used)
            self.m.int_text = true;
            let ok = self.op(format!("icmp ule i64 {len}, 1099511627756"))?;
            self.string_guard(&ok, n, "len(s) + 20 <= 2^40")?;
            let bytes = self.g6_out("[20 x i8]");
            let q = self.op(format!("udiv i64 {}, 10", y.a))?;
            let r = self.op(format!("urem i64 {}, 10", y.a))?;
            let big = self.op(format!("icmp slt i64 {}, 0", y.a))?;
            let v = self.op(format!("select i1 {big}, i64 {q}, i64 {}", y.a))?;
            let c = self.op(format!("call i64 @pruv_i64_text(i64 {v}, i64 0, ptr {bytes})"))?;
            let p = self.op(format!("getelementptr inbounds i8, ptr {bytes}, i64 {c}"))?;
            let d = self.op(format!("add i64 {r}, 48"))?;
            let d8 = self.op(format!("trunc i64 {d} to i8"))?;
            self.ins(format!("store i8 {d8}, ptr {p}"))?;
            let b = self.op(format!("zext i1 {big} to i64"))?;
            let count = self.op(format!("add i64 {c}, {b}"))?;
            (bytes, count)
        } else if n == "string_push_int" || n == "string_push_int_pad" {
            // LG-25 (P17): the decimal text goes to a 20-byte stack buffer, then one append as Rust write!
            self.m.int_text = true;
            let w = if n == "string_push_int_pad" {
                let w = self.ev(arg(&e.args, 2)?, false)?.a;
                let ok = self.op(format!("icmp sge i64 {}, 0", y.a))?;
                self.string_guard(&ok, n, "0 <= x")?;
                w
            } else {
                "0".to_string()
            };
            let ok = self.op(format!("icmp ule i64 {len}, 1099511627756"))?;
            self.string_guard(&ok, n, "len(s) + 20 <= 2^40")?;
            let bytes = self.g6_out("[20 x i8]");
            let count = self.op(format!("call i64 @pruv_i64_text(i64 {}, i64 {w}, ptr {bytes})", y.a))?;
            (bytes, count)
        } else if n == "string_push_str" {
            (y.a.clone(), y.b.clone())
        } else if ascii_byte {
            let ok = self.op(format!("icmp ule i64 {len}, 1099511627772"))?;
            self.string_guard(&ok, n, "len(s) + 4 <= 2^40")?;
            (String::new(), "1".into())
        } else {
            if !typed_char {
                let unicode = self.op(format!("icmp ule i64 {}, 1114111", y.a))?;
                let delta = self.op(format!("sub i64 {}, 55296", y.a))?;
                let scalar = self.op(format!("icmp uge i64 {delta}, 2048"))?;
                let ok = self.op(format!("and i1 {unicode}, {scalar}"))?;
                self.string_guard(&ok, n, "c is a Unicode scalar value")?;
            }
            // R-6d-2: the proof checks four bytes of room even for a one-byte scalar.
            if !typed_char || !self.m.proved_growth {
                let ok = self.op(format!("icmp ule i64 {len}, 1099511627772"))?;
                self.string_guard(&ok, n, "len(s) + 4 <= 2^40")?;
            }
            // LMAPAH-G2: the UTF-8 width first; the bytes are stored straight into the buffer below (no stack copy
            // and no variable-length memcpy), as Rust's `push` / `insert` encode in place
            let w2 = self.op(format!("icmp ult i64 {}, 65536", y.a))?;
            let w2 = self.op(format!("select i1 {w2}, i64 3, i64 4"))?;
            let w1 = self.op(format!("icmp ult i64 {}, 2048", y.a))?;
            let w1 = self.op(format!("select i1 {w1}, i64 2, i64 {w2}"))?;
            let w0 = self.op(format!("icmp ult i64 {}, 128", y.a))?;
            (String::new(), self.op(format!("select i1 {w0}, i64 1, i64 {w1}"))?)
        };
        let required = self.op(format!("add i64 {len}, {add}"))?;
        // push_char / prepend_char / push_int / push_f64 checked `len(s) + width bound <= 2^40` above (add <= that
        // bound), which implies this one; the others (push_str, reserve, with_capacity) check it here
        if !matches!(n, "string_push_char" | "string_prepend_char" | "string_push_int" | "string_push_uint" | "string_push_f64") {
            let ok = self.op(format!("icmp ule i64 {required}, 1099511627776"))?;
            self.string_guard(&ok, n, "len(s) + len(text) <= 2^40")?;
        }
        if update {
            if self.m.foreign_budget.is_some() {
                let count = match n {
                    // SD-LANG-18 (19.35): string_reserve charges its snapshot and its byte compare (len + len) as Rust
                    "string_push_str" => self.op(format!("add i64 {required}, {len}"))?,
                    _ => self.op(format!("add i64 {len}, {len}"))?,
                };
                self.string_charge(n, &count)?;
            }
            self.temps.last_mut().unwrap().remove(pending);
        }
        let old = self.cur.clone();
        let grow = self.label("strgrow");
        let ready = self.label("strready");
        let short = self.op(format!("icmp ugt i64 {required}, {cap}"))?;
        self.condbr(&short, &grow, &ready)?;
        self.place(&grow);
        let double = self.op(format!("mul i64 {cap}, 2"))?;
        let bounded = self.op(format!("icmp ule i64 {double}, 1099511627776"))?;
        let double = self.op(format!("select i1 {bounded}, i64 {double}, i64 1099511627776"))?;
        let enough = self.op(format!("icmp uge i64 {double}, {required}"))?;
        let mut newcap = self.op(format!("select i1 {enough}, i64 {double}, i64 {required}"))?;
        if !capacity {
            // LMAPAD-N1: Rust's amortized growth (push, insert, push_str, reserve) never allocates fewer than 8 bytes
            // for a byte buffer (RawVec's minimum non-zero capacity), so a short text built char by char takes one
            // allocation as in Rust, not one per doubling from 1. `with_capacity` stays exact as in Rust.
            let small = self.op(format!("icmp ult i64 {newcap}, 8"))?;
            newcap = self.op(format!("select i1 {small}, i64 8, i64 {newcap}"))?;
        }
        let fresh = self.op(format!("call ptr @pruv_node_realloc_v1(ptr {data}, i64 {cap}, i64 {newcap}, i64 1)"))?;
        if self.m.track_handoffs {
            self.ins(format!("call void @pruv_handoff_update(ptr {data}, ptr {fresh}, i64 {newcap})"))?;
        }
        self.br(&ready)?;
        self.place(&ready);
        let dst = self.op(format!("phi ptr [{data}, %{old}], [{fresh}, %{grow}]"))?;
        let cap = self.op(format!("phi i64 [{cap}, %{old}], [{newcap}, %{grow}]"))?;
        if reserve { return self.string_value(&dst, &len, &cap, owned); }
        let slot = if n == "string_prepend_char" {
            let tail = self.op(format!("getelementptr inbounds i8, ptr {dst}, i64 {add}"))?;
            self.ins(format!("call void @llvm.memmove.p0.p0.i64(ptr {tail}, ptr {dst}, i64 {len}, i1 false)"))?;
            dst.clone()
        } else {
            self.op(format!("getelementptr inbounds i8, ptr {dst}, i64 {len}"))?
        };
        if ascii_byte {
            self.ins(format!("store i8 {}, ptr {slot}", y.a))?;
        } else if matches!(n, "string_push_char" | "string_prepend_char") {
            self.encode_char(&y.a, &slot)?;
        } else {
            self.ins(format!("call void @llvm.memcpy.p0.p0.i64(ptr {slot}, ptr {src}, i64 {add}, i1 false)"))?;
        }
        if let (Some(join), Some((quick, next))) = (fast_join, fast) {
            let general = self.cur.clone();
            self.br(&join)?;
            self.place(&join);
            let dst = self.op(format!("phi ptr [{data}, %{quick}], [{dst}, %{general}]"))?;
            let required = self.op(format!("phi i64 [{next}, %{quick}], [{required}, %{general}]"))?;
            let cap = self.op(format!("phi i64 [{}, %{quick}], [{cap}, %{general}]", orig_cap))?;
            return self.string_value(&dst, &required, &cap, owned);
        }
        self.string_value(&dst, &required, &cap, owned)
    }

    /// The chars loop advances by this width from a character boundary in a valid str.
    fn utf8_char(&mut self, ptr: &str, width_only: bool) -> R<V> {
        let lead = self.op(format!("load i8, ptr {ptr}"))?;
        let done = self.label("decoded");
        let mut arms = Vec::new();
        let kind = if width_only { Kind::I64 } else { vkind("char") };
        for (width, limit, mask) in [(1, 128, 127), (2, 224, 31), (3, 240, 15), (4, 0, 7)] {
            let next = self.label("longer");
            if width < 4 {
                let fits = self.op(format!("icmp ult i8 {lead}, {limit}"))?;
                let read = self.label("readchar");
                self.condbr(&fits, &read, &next)?;
                self.place(&read);
            }
            let value = if width_only {
                width.to_string()
            } else {
                let bits = self.op(format!("and i8 {lead}, {mask}"))?;
                let mut code = self.op(format!("zext i8 {bits} to i32"))?;
                for offset in 1..width {
                    let p = self.op(format!("getelementptr inbounds i8, ptr {ptr}, i64 {offset}"))?;
                    let byte = self.op(format!("load i8, ptr {p}"))?;
                    let low = self.op(format!("and i8 {byte}, 63"))?;
                    let low = self.op(format!("zext i8 {low} to i32"))?;
                    let shifted = self.op(format!("shl i32 {code}, 6"))?;
                    code = self.op(format!("or i32 {shifted}, {low}"))?;
                }
                code
            };
            arms.push(format!("[{value}, %{}]", self.cur));
            self.br(&done)?;
            if width < 4 { self.place(&next); }
        }
        self.place(&done);
        Ok(V::new(kind, self.op(format!("phi {} {}", kind.name(), arms.join(", ")))?))
    }

    /// The UTF-8 bytes of a Unicode scalar stored at `bytes` (room for its width).
    fn encode_char(&mut self, scalar: &str, bytes: &str) -> R<()> {
        let done = self.label("encoded");
        for (width, limit, prefix) in [(1, 128, 0), (2, 2048, 192), (3, 65536, 224), (4, 1114112, 240)] {
            let next = self.label("wider");
            if width < 4 {
                let fits = self.op(format!("icmp ult i64 {scalar}, {limit}"))?;
                let emit = self.label("encode");
                self.condbr(&fits, &emit, &next)?;
                self.place(&emit);
            }
            for index in 0..width {
                let shift = 6 * (width - index - 1);
                let bits = self.op(format!("lshr i64 {scalar}, {shift}"))?;
                let byte = if index == 0 {
                    self.op(format!("or i64 {bits}, {prefix}"))?
                } else {
                    let low = self.op(format!("and i64 {bits}, 63"))?;
                    self.op(format!("or i64 {low}, 128"))?
                };
                let byte = self.op(format!("trunc i64 {byte} to i8"))?;
                let p = self.op(format!("getelementptr inbounds i8, ptr {bytes}, i64 {index}"))?;
                self.ins(format!("store i8 {byte}, ptr {p}"))?;
            }
            self.br(&done)?;
            if width < 4 { self.place(&next); }
        }
        self.place(&done);
        Ok(())
    }

    fn load_vec_record(&mut self, elem: &str, ptr: String, field: Option<usize>) -> R<V> {
        let (ty, ptr) = if let Some(i) = field {
            let ty = t_fields(self.tt, elem, None)?[i].ty.clone();
            let ptr = self.op(format!("getelementptr inbounds {}, ptr {ptr}, i32 0, i32 {i}", lty(elem)))?;
            (ty, ptr)
        } else { (elem.to_string(), ptr) };
        let value = self.op(format!("load {}, ptr {ptr}", lty(&ty)))?;
        Ok(V::agg_p(value, &ty, ptr))
    }

    fn native_vec_call(&mut self, e: &Call, elem: &str, owned: bool, field: Option<usize>) -> R<V> {
        if matches!(elem, VIEW_ELEM | RECORD_REF) || matches!(e.name.as_str(), "pruv_vec_join" | "vec_join") || e.name == "vec_reserve" || e.name == "vec_extend_from_slice" || (vec_scalar(elem) && e.name == "vec_clear") {
            if let Some(v) = self.view_list_call(e, elem, owned)? {
                return Ok(v);
            }
        }
        let deque = native_vec_call_ty(e).is_some_and(native_deque);
        let header = native_vec_header(deque);
        let tag = native_vec_tag(deque);
        match e.name.as_str() {
            "vec_with_capacity" => {
                self.m.vec_elems.insert((elem.to_string(), deque));
                let cap = self.ev(&e.args[0], false)?.a;
                if !self.verified {
                    let valid = self.op(format!("icmp ule i64 {cap}, {}", 1u64 << 40))?;
                    self.guard(&valid, Fail::RequiresFreed(e.name.clone(), "0 <= n && n <= 2^40".into()), false)?;
                }
                let slot = if elem == "bool" { "i8".into() } else { lty(elem) };
                let (size, align) = g9_node_layout(self, &slot)?;
                let product = self.op(format!("call {{ i64, i1 }} @llvm.umul.with.overflow.i64(i64 {cap}, i64 {size})"))?;
                let bytes = self.op(format!("extractvalue {{ i64, i1 }} {product}, 0"))?;
                let overflow = self.op(format!("extractvalue {{ i64, i1 }} {product}, 1"))?;
                let negative = self.op(format!("icmp slt i64 {bytes}, 0"))?;
                let invalid = self.op(format!("or i1 {negative}, {overflow}"))?;
                self.guard(&invalid, Fail::Panic1("pruv_panic_arith", "capacity overflow".into()), true)?;
                let before = self.cur.clone();
                let alloc = self.label("vcapalloc");
                let done = self.label("vcapdone");
                let empty = self.op(format!("icmp eq i64 {bytes}, 0"))?;
                self.condbr(&empty, &done, &alloc)?;
                self.place(&alloc);
                let data = self.op(format!("call ptr @pruv_node_realloc_v1(ptr null, i64 0, i64 {bytes}, i64 {align})"))?;
                if self.m.track_handoffs && (vec_scalar(elem) || self.m.record_handoffs.contains(elem)) {
                    self.ins(format!("call void @pruv_handoff_update(ptr null, ptr {data}, i64 {bytes})"))?;
                }
                self.br(&done)?;
                self.place(&done);
                let ptr = self.op(format!("phi ptr [null, %{before}], [{data}, %{alloc}]"))?;
                let buf = self.op(format!("insertvalue {ARR} zeroinitializer, ptr {ptr}, 0"))?;
                let value = self.op(format!("insertvalue {ARR} {buf}, i64 {cap}, 2"))?;
                self.temp_arr(V::agg(value, need_ty(&e.ty)?), owned)
            }
            "vec_new" => Ok(V::agg("zeroinitializer", need_ty(&e.ty)?)),
            // SD-LANG-17 (R-6e-32b, gap 57): transfer the backing allocation when the elements already start at zero.
            "vec_from_deque" => {
                let v = self.ev(arg(&e.args, 0)?, true)?;
                let ring = NativeVec::unpack(self, &v.a, true)?;
                let (data, len, cap) = (&ring.data, &ring.len, &ring.cap);
                let head = ring.head.as_ref().ok_or_else(|| IDX_ERR.to_string())?;
                let shifted = self.op(format!("icmp ne i64 {head}, 0"))?;
                let nonempty = self.op(format!("icmp ne i64 {len}, 0"))?;
                let reorder = self.op(format!("and i1 {shifted}, {nonempty}"))?;
                let start = self.cur.clone();
                let copy = self.label("dequecopy");
                let done = self.label("dequeconverted");
                self.condbr(&reorder, &copy, &done)?;
                self.place(&copy);
                let lt = lty(elem);
                let (size, align) = g9_node_layout(self, &lt)?;
                let bytes = self.op(format!("mul i64 {cap}, {size}"))?;
                let dst = self.op(format!("call ptr @pruv_node_realloc_v1(ptr null, i64 0, i64 {bytes}, i64 {align})"))?;
                ring.move_into(self, &lt, &dst)?;
                if self.m.track_handoffs && (vec_scalar(elem) || self.m.record_handoffs.contains(elem)) {
                    self.ins(format!("call void @pruv_handoff_update(ptr {data}, ptr {dst}, i64 {bytes})"))?;
                }
                self.ins(format!("call void @pruv_node_free_v1(ptr {data}, i64 {bytes}, i64 {align})"))?;
                let copied = self.cur.clone();
                self.br(&done)?;
                self.place(&done);
                let ptr = self.op(format!("phi ptr [ {data}, %{start} ], [ {dst}, %{copied} ]"))?;
                let a = self.op(format!("insertvalue {ARR} zeroinitializer, ptr {ptr}, 0"))?;
                let b = self.op(format!("insertvalue {ARR} {a}, i64 {len}, 1"))?;
                let vec = self.op(format!("insertvalue {ARR} {b}, i64 {cap}, 2"))?;
                self.fresh(V::agg(vec, need_ty(&e.ty)?), owned)
            }
            "vec_push" => {
                let v = self.ev(arg(&e.args, 0)?, true)?;
                // The moved vector is owned while the element is evaluated, so a failure there drops it.
                let pending = self.temps.last().map_or(0, |t| t.len());
                self.temps.last_mut().ok_or_else(|| IDX_ERR.to_string())?.push(v.clone());
                let x = self.ev(arg(&e.args, 1)?, true)?;
                self.temps.last_mut().ok_or_else(|| IDX_ERR.to_string())?.remove(pending);
                let xp = if vec_scalar(elem) {
                    let ty = if elem == "bool" { "i8" } else { vkind(elem).name() };
                    let val = if elem == "bool" { self.op(format!("zext i1 {} to i8", x.a))? } else { x.a };
                    let slot = self.g6_out(ty);
                    self.ins(format!("store {ty} {val}, ptr {slot}"))?;
                    slot
                } else { self.spill(&x)? };
                let vp = self.spill(&v)?;
                let ty = need_ty(&e.ty)?;
                self.m.vec_elems.insert((elem.to_string(), deque));
                self.ins(format!("call void @pruv_{tag}push__{esym}(ptr {vp}, ptr {xp})", esym = mangle(elem)))?;
                let value = self.op(format!("load {header}, ptr {vp}"))?;
                self.fresh(V::agg_p(value, ty, vp), owned)
            }
            "vec_remove" | "vec_insert" | "vec_pop_owned" => {
                let Expr::InoutArg(place) = arg(&e.args, 0)? else { return Err(IDX_ERR.to_string()) };
                let ptr = self.inout_place_ptr(&place.expr)?;
                let lt = if elem == "bool" { "i8".into() } else { lty(elem) };
                if e.name == "vec_pop_owned" {
                    let header = self.op(format!("load {ARR}, ptr {ptr}"))?;
                    let vec = NativeVec::unpack(self, &header, false)?;
                    let some = self.label("vpop_some");
                    let done = self.label("vpop_done");
                    let empty = self.cur.clone();
                    let has = self.op(format!("icmp ne i64 {}, 0", vec.len))?;
                    self.condbr(&has, &some, &done)?;
                    self.place(&some);
                    let last = self.op(format!("sub i64 {}, 1", vec.len))?;
                    let slot = vec.slot(self, &lt, &last)?;
                    let val = self.vec_slot_load(elem, &lt, &slot)?;
                    self.vec_set_len(elem, &ptr, &vec.data, &last)?;
                    let ty = need_ty(&e.ty)?;
                    let tagged = self.insert_sum_tag(ty, false, "zeroinitializer", "true")?;
                    let result = self.put(&tagged, ty, 1, &val, elem, false)?;
                    let present = self.cur.clone();
                    self.br(&done)?;
                    self.place(&done);
                    let result = self.op(format!("phi {} [ zeroinitializer, %{empty} ], [ {result}, %{present} ]", lty(ty)))?;
                    let result = self.unpack(&result, ty, false)?;
                    return self.vec_slot_result(result, owned);
                }

                let i = self.ev(arg(&e.args, 1)?, false)?;
                let i = self.index_word(i)?.a;
                let insert = e.name == "vec_insert";
                let mut pending = self.temps.last().map_or(0, Vec::len);
                let x = if insert {
                    let x = self.ev(arg(&e.args, 2)?, true)?;
                    // GAPFIX5B-A1 (a): the value's own temporaries stay with the statement; only the owned value
                    // itself is pending until it is stored (as in vec_replace and `v[i] = e`)
                    pending = self.temps.last().map_or(0, Vec::len);
                    if self.vec_slot_owner(&x) {
                        self.temps.last_mut().unwrap().push(x.clone());
                    }
                    Some(self.vec_slot_value(elem, &x)?)
                } else { None };
                let header = self.op(format!("load {ARR}, ptr {ptr}"))?;
                let vec = NativeVec::unpack(self, &header, false)?;
                if self.m.vec_get_checked {
                    let cmp = if insert { "ule" } else { "ult" };
                    let mut ok = self.op(format!("icmp {cmp} i64 {i}, {}", vec.len))?;
                    let requirement = if insert {
                        let room = self.op(format!("icmp ult i64 {}, {}", vec.len, 1u64 << 40))?;
                        ok = self.op(format!("and i1 {ok}, {room}"))?;
                        "0 <= i && i <= len(v) && len(v) < MAX_LEN"
                    } else { "0 <= i && i < len(v)" };
                    self.guard(&ok, Fail::RequiresFreed(e.name.clone(), requirement.into()), false)?;
                }
                let next = self.op(format!("add i64 {i}, 1"))?;
                if let Some(x) = x {
                    let grown = self.vec_grow(&vec, &ptr, elem, &lt, Fail::Panic1("pruv_panic_arith", "allocation size overflow".into()), false)?;
                    let at = grown.slot(self, &lt, &i)?;
                    let after = grown.slot(self, &lt, &next)?;
                    let tail = self.op(format!("sub i64 {}, {i}", grown.len))?;
                    self.vec_shift(&lt, &after, &at, &tail)?;
                    self.ins(format!("store {lt} {x}, ptr {at}"))?;
                    let len = self.op(format!("add i64 {}, 1", grown.len))?;
                    self.vec_set_len(elem, &ptr, &grown.data, &len)?;
                    self.temps.last_mut().unwrap().truncate(pending);
                    return Ok(V::unit());
                }
                let at = vec.slot(self, &lt, &i)?;
                let result = self.vec_slot_load(elem, &lt, &at)?;
                let after = vec.slot(self, &lt, &next)?;
                let len = self.op(format!("sub i64 {}, 1", vec.len))?;
                let tail = self.op(format!("sub i64 {len}, {i}"))?;
                self.vec_shift(&lt, &at, &after, &tail)?;
                self.vec_set_len(elem, &ptr, &vec.data, &len)?;
                self.vec_slot_result(result, owned)
            }
            "vec_sort_by" | "vec_sort_by_key" | "vec_sort_unstable_by" | "vec_sort_unstable_by_key" => self.vec_sort(e, elem),
            "vec_reverse" | "vec_truncate" => {
                let Expr::InoutArg(place) = arg(&e.args, 0)? else { return Err(IDX_ERR.to_string()) };
                let ptr = self.inout_place_ptr(&place.expr)?;
                let value = self.op(format!("load {ARR}, ptr {ptr}"))?;
                let vec = NativeVec::unpack(self, &value, false)?;
                let lt = if elem == "bool" { "i8".to_string() } else { lty(elem) };
                if e.name == "vec_reverse" {
                    let half = self.op(format!("lshr i64 {}, 1", vec.len))?;
                    let last = self.op(format!("sub i64 {}, 1", vec.len))?;
                    g9_range_each(self, "0", &half, &mut |g, i| {
                        let j = g.op(format!("sub i64 {last}, {i}"))?;
                        let left = vec.slot(g, &lt, i)?;
                        let right = vec.slot(g, &lt, &j)?;
                        let a = g.op(format!("load {lt}, ptr {left}"))?;
                        let b = g.op(format!("load {lt}, ptr {right}"))?;
                        g.ins(format!("store {lt} {b}, ptr {left}"))?;
                        g.ins(format!("store {lt} {a}, ptr {right}"))
                    })?;
                } else {
                    let count = self.ev(arg(&e.args, 1)?, false)?.a;
                    if self.m.vec_get_checked {
                        let ok = self.op(format!("icmp sge i64 {count}, 0"))?;
                        self.guard(&ok, Fail::RequiresFreed("vec_truncate".into(), "n >= 0".into()), false)?;
                    }
                    let shrink = self.op(format!("icmp ult i64 {count}, {}", vec.len))?;
                    let trim = self.label("vtruncate");
                    let done = self.label("vtruncated");
                    self.condbr(&shrink, &trim, &done)?;
                    self.place(&trim);
                    if self.is_ext(elem) {
                        g9_range_each(self, &count, &vec.len, &mut |g, i| {
                            let slot = vec.slot(g, &lt, i)?;
                            g.drop_agg_slot(elem, &slot)
                        })?;
                    }
                    let trimmed = self.op(format!("insertvalue {ARR} {value}, i64 {count}, 1"))?;
                    self.ins(format!("store {ARR} {trimmed}, ptr {ptr}"))?;
                    if !deque && self.m.record_handoffs.contains(elem) {
                        // a take handoff still covers the old length; its failure drop must not see dropped slots
                        self.ins(format!("call void @pruv_record_length(ptr {}, i64 {count})", vec.data))?;
                    }
                    self.br(&done)?;
                    self.place(&done);
                }
                Ok(V::unit())
            }
            "vec_clear" => {
                let Expr::InoutArg(place) = arg(&e.args, 0)? else { return Err(IDX_ERR.to_string()) };
                let ptr = self.inout_place_ptr(&place.expr)?;
                self.m.vec_elems.insert((elem.to_string(), deque));
                self.ins(format!("call void @pruv_{tag}clear__{esym}(ptr {ptr})", esym = mangle(elem)))?;
                Ok(V::unit())
            }
            "vec_drain" => {
                // SD-LANG-17 (R-6e-32, gap 32b): `v.drain(a..b);` in place. The removed range is dropped once
                // (owned elements), then a Vec moves its tail down with one memmove; a VecDeque moves its shorter
                // side like Rust's `VecDeque::drain` (the front side moves up and the head advances, so the qwen
                // prefix drain `..k` costs k drops and no moves).
                let Expr::InoutArg(place) = arg(&e.args, 0)? else { return Err(IDX_ERR.to_string()) };
                let a = self.ev(arg(&e.args, 1)?, false)?.a;
                let b = self.ev(arg(&e.args, 2)?, false)?.a;
                let ptr = self.inout_place_ptr(&place.expr)?;
                let value = self.op(format!("load {header}, ptr {ptr}"))?;
                let vec = NativeVec::unpack(self, &value, deque)?;
                if self.m.vec_get_checked {
                    // the Rust guard of unchecked code: `0 <= a && a <= b && b <= len(v)`
                    let lo = self.op(format!("icmp sle i64 0, {a}"))?;
                    let mid = self.op(format!("icmp sle i64 {a}, {b}"))?;
                    let hi = self.op(format!("icmp sle i64 {b}, {}", vec.len))?;
                    let ok = self.op(format!("and i1 {lo}, {mid}"))?;
                    let ok = self.op(format!("and i1 {ok}, {hi}"))?;
                    self.guard(&ok, Fail::RequiresFreed("vec_drain".into(), "0 <= a && a <= b && b <= len(v)".into()), false)?;
                }
                let lt = if elem == "bool" { "i8".to_string() } else { lty(elem) };
                let gone = self.op(format!("sub i64 {b}, {a}"))?;
                if self.is_ext(elem) {
                    g9_range_each(self, &a, &b, &mut |g, i| {
                        let p = vec.slot(g, &lt, i)?;
                        g.drop_agg_slot(elem, &p)
                    })?;
                }
                let tail = self.op(format!("sub i64 {}, {b}", vec.len))?;
                if !deque {
                    let (size, _) = g9_node_layout(self, &lt)?;
                    let dst = self.op(format!("getelementptr inbounds {lt}, ptr {}, i64 {a}", vec.data))?;
                    let src = self.op(format!("getelementptr inbounds {lt}, ptr {}, i64 {b}", vec.data))?;
                    let bytes = self.op(format!("mul i64 {tail}, {size}"))?;
                    self.ins(format!("call void @llvm.memmove.p0.p0.i64(ptr {dst}, ptr {src}, i64 {bytes}, i1 false)"))?;
                } else {
                    let front = self.op(format!("icmp ule i64 {a}, {tail}"))?;
                    let up = self.label("dfront");
                    let down = self.label("dback");
                    let done = self.label("ddone");
                    self.condbr(&front, &up, &down)?;
                    self.place(&up);
                    // slots a-1 .. 0 move up by `gone` (highest first), then the head advances by `gone`
                    let last = self.op(format!("sub i64 {a}, 1"))?;
                    g9_range_each(self, "0", &a, &mut |g, k| {
                        let i = g.op(format!("sub i64 {last}, {k}"))?;
                        let to = g.op(format!("add i64 {i}, {gone}"))?;
                        let sp = vec.slot(g, &lt, &i)?;
                        let dp = vec.slot(g, &lt, &to)?;
                        let x = g.op(format!("load {lt}, ptr {sp}"))?;
                        g.ins(format!("store {lt} {x}, ptr {dp}"))
                    })?;
                    // an empty deque may have capacity 0 (then gone is 0 too)
                    let head = vec.head.clone().ok_or_else(|| IDX_ERR.to_string())?;
                    let none = self.op(format!("icmp eq i64 {}, 0", vec.cap))?;
                    let cap = self.op(format!("select i1 {none}, i64 1, i64 {}", vec.cap))?;
                    let sum = self.op(format!("add i64 {head}, {gone}"))?;
                    let moved = self.op(format!("urem i64 {sum}, {cap}"))?;
                    let hp = g9_gep(self, header, &ptr, 3)?;
                    self.ins(format!("store i64 {moved}, ptr {hp}"))?;
                    self.br(&done)?;
                    self.place(&down);
                    // slots b .. len move down by `gone` (lowest first)
                    g9_range_each(self, &b, &vec.len, &mut |g, i| {
                        let to = g.op(format!("sub i64 {i}, {gone}"))?;
                        let sp = vec.slot(g, &lt, i)?;
                        let dp = vec.slot(g, &lt, &to)?;
                        let x = g.op(format!("load {lt}, ptr {sp}"))?;
                        g.ins(format!("store {lt} {x}, ptr {dp}"))
                    })?;
                    self.br(&done)?;
                    self.place(&done);
                }
                let left = self.op(format!("sub i64 {}, {gone}", vec.len))?;
                let lp = g9_gep(self, header, &ptr, 1)?;
                self.ins(format!("store i64 {left}, ptr {lp}"))?;
                if !deque && self.m.record_handoffs.contains(elem) {
                    self.ins(format!("call void @pruv_record_length(ptr {}, i64 {left})", vec.data))?;
                }
                Ok(V::unit())
            }
            "vec_get" => {
                let v = self.ev(arg(&e.args, 0)?, false)?;
                let i = self.ev(arg(&e.args, 1)?, false)?;
                let i = self.index_word(i)?;
                let vec = NativeVec::unpack(self, &v.a, deque)?;
                if self.m.vec_get_checked {
                    let ok = self.op(format!("icmp ult i64 {}, {}", i.a, vec.len))?;
                    self.guard(&ok, Fail::VecGet, false)?;
                }
                let lt = if elem == "bool" { "i8".into() } else { lty(elem) };
                // GAPFIX-23: a host-view parameter's data is the hand buffer (host layout): the binding's shim fills a
                // fresh mirror view of element i (its touched parts) into this site's own storage
                let hv = match arg(&e.args, 0)? {
                    Expr::Var(x) => self.hv.get(&x.name).cloned(),
                    _ => None,
                };
                // GAPFIX-31: a nested host buffer (an arm binder or element field read, host_view_nested): its own
                // shim views element i; nested buffers are always checked (all-ones mask)
                let nested = match arg(&e.args, 0)? {
                    Expr::Var(x) => self.hv_nested.get(&x.name).cloned(),
                    Expr::FieldAccess(fa) => match fa.base.as_ref() {
                        Expr::Var(x) => self.hv_nested_f.get(&(x.name.clone(), fa.field.clone())).cloned(),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(shim) = nested {
                    let out = self.new_out(elem);
                    self.ins(format!("call void @{shim}(ptr {}, i64 {}, ptr {out}, ptr %hv.k, ptr %hv.t, i64 -1)", vec.data, i.a))?;
                    return self.load_vec_record(elem, out, field);
                }
                // bindings::shared_records uses the same repr(C) type for a plain scalar
                // record and its mirror. The verified index can read the host slot directly.
                // Nested buffers and records with projected fields still need the shim.
                if let Some((rf, rp)) = hv.filter(|_| !host_record_any(self.tt, elem).is_some_and(plain_vector_element)) {
                    let out = self.new_out(elem);
                    // GAPFIX-24 (GAPFIX23-A): a direct call of the shim symbol (the binding's strong shim, else this
                    // module's weak forwarder through the binding's shim table `%hv.t`)
                    let shim = host_view_shim(&self.m.sym_pre, &rf, &rp);
                    // GAPFIX-26: this site's constant check mask (hv_site_masks)
                    let mask = self.hv_mask.get(&(e as *const Call)).copied().unwrap_or(u64::MAX) as i64;
                    self.ins(format!("call void @{shim}(ptr {}, i64 {}, ptr {out}, ptr %hv.k, ptr %hv.t, i64 {mask})", vec.data, i.a))?;
                    return self.load_vec_record(elem, out, field);
                }
                let p = vec.slot(self, &lt, &i.a)?;
                if vec_scalar(elem) {
                    let value = self.op(format!("load {lt}, ptr {p}"))?;
                    return if elem == "bool" { Ok(V::new(Kind::I1, self.op(format!("icmp ne i8 {value}, 0"))?)) }
                        else { Ok(V::new(vkind(elem), value)) };
                }
                if matches!(elem, "string" | "boxed_str") {
                    let needs_check = |name: &str| {
                        let key = (self.f.name.clone(), name.to_owned());
                        self.m.lazy_elems.contains(&key) && !self.m.eq_elems.contains(&key)
                    };
                    let lazy_check = match arg(&e.args, 0)? {
                        Expr::Var(x) => needs_check(&x.name),
                        Expr::Move(x) => needs_check(&x.name),
                        _ => false,
                    };
                    // LMAPAU-P1: the ptr and len words only; a read host Vec<String> is the host buffer read from 8
                    // bytes in (bindings STRINGS_VIEW), whose third word is not this element's (past the buffer for the last)
                    let (data, len) = g9_pair(self, &p)?;
                    if lazy_check {
                        // LG-LLVM-9 (PERFRM4-E1 on LLVM): the `__typed` entry skipped this element's 2^40 bound; check it
                        // here, through the guard failure path so live owners and pending temporaries are released first
                        let big = self.op(format!("icmp ugt i64 {len}, {}", 1u64 << 40))?;
                        self.guard(&big, Fail::Repr(len.clone(), "str length"), true)?;
                    }
                    let mut view = V::with_b(Kind::Arr, data, len);
                    view.layout = "i8";
                    view.ty = Some(STR.into());
                    return Ok(view);
                }
                self.load_vec_record(elem, p, field)
            }
            _ => Err(IDX_ERR.to_string()),
        }
    }

    /// GAPFIX-31: fill hv_nested / hv_nested_f from this body's host-view parameters (`hv`) and their roots' nested
    /// host buffers (host_view_nested checked every function of the root's closure).
    fn hv_nested_init(&mut self) {
        for (q, (rf, rp)) in self.hv.clone() {
            let Some(paths) = self.m.host_nested.get(&(rf.clone(), rp.clone())) else { continue };
            let Some((binders, fields)) = hv_nested_names(self.f, &q, paths, self.funcs) else { continue };
            for (b, k) in binders { self.hv_nested.insert(b, host_view_nested_shim(&self.m.sym_pre, &rf, &rp, k)); }
            for (x, k) in fields { self.hv_nested_f.insert(x, host_view_nested_shim(&self.m.sym_pre, &rf, &rp, k)); }
        }
    }

    /// R-6g9-10: the calls of a view list (`vec<str>`) that differ from a vector of owned elements. An element is a
    /// borrowed `{ ptr, len, 0 }` view (cap 0: it owns nothing, the list's drop frees only its buffer), `vec_get`
    /// gives the view back, `vec_clear` sets the length to 0 and `vec_reserve` grows the buffer once.
    fn view_list_call(&mut self, e: &Call, elem: &str, owned: bool) -> R<Option<V>> {
        let place = |e: &Call| -> R<Expr> {
            match arg(&e.args, 0)? {
                Expr::InoutArg(p) => Ok((*p.expr).clone()),
                x => Ok(x.clone()),
            }
        };
        match e.name.as_str() {
            "vec_push" if matches!(arg(&e.args, 0)?, Expr::InoutArg(_)) => {
                // `vec_push(inout parts, x)`: push into the list's own slot
                let p = self.inout_place_ptr(&place(e)?)?;
                if elem == RECORD_REF {
                    let row = self.ev(&e.args[1], false)?;
                    let addr = row.p.ok_or("record view requires stable element storage")?;
                    let slot = self.new_out(RECORD_REF);
                    self.ins(format!("store ptr {addr}, ptr {slot}"))?;
                    self.m.vec_elems.insert((elem.to_string(), false));
                    self.ins(format!("call void @pruv_vpush__{}(ptr {p}, ptr {slot})", mangle(elem)))?;
                    return Ok(Some(V::unit()));
                }
                let x = self.ev_text_view(arg(&e.args, 1)?)?;
                let a = self.op(format!("insertvalue {ARR} zeroinitializer, ptr {}, 0", x.a))?;
                let view = self.op(format!("insertvalue {ARR} {a}, i64 {}, 1", x.b))?;
                let xp = self.spill(&V::agg(view, VIEW_ELEM))?;
                self.m.vec_elems.insert((VIEW_ELEM.to_string(), false));
                self.ins(format!("call void @pruv_vpush__{VIEW_ELEM}(ptr {p}, ptr {xp})"))?;
                Ok(Some(V::unit()))
            }
            "vec_push" => {
                let v = self.ev(arg(&e.args, 0)?, true)?;
                let pending = self.temps.last().map_or(0, |t| t.len());
                self.temps.last_mut().ok_or_else(|| IDX_ERR.to_string())?.push(v.clone());
                let x = self.ev(arg(&e.args, 1)?, false)?;
                self.temps.last_mut().ok_or_else(|| IDX_ERR.to_string())?.remove(pending);
                let a = self.op(format!("insertvalue {ARR} zeroinitializer, ptr {}, 0", x.a))?;
                let view = self.op(format!("insertvalue {ARR} {a}, i64 {}, 1", x.b))?;
                let xp = self.spill(&V::agg(view, VIEW_ELEM))?;
                let vp = self.spill(&v)?;
                let ty = need_ty(&e.ty)?;
                self.m.vec_elems.insert((VIEW_ELEM.to_string(), false));
                self.ins(format!("call void @pruv_vpush__{VIEW_ELEM}(ptr {vp}, ptr {xp})"))?;
                let value = self.op(format!("load {ARR}, ptr {vp}"))?;
                Ok(Some(self.fresh(V::agg_p(value, ty, vp), owned)?))
            }
            "vec_get" => {
                let v = self.ev(arg(&e.args, 0)?, false)?;
                let i = self.ev(arg(&e.args, 1)?, false)?;
                let i = self.index_word(i)?;
                // LG7-B4: view-list checks key on `!verified` only
                if !self.verified {
                    let len = self.op(format!("extractvalue {ARR} {}, 1", v.a))?;
                    let ok = self.op(format!("icmp ult i64 {}, {len}", i.a))?;
                    self.guard(&ok, Fail::VecGet, false)?;
                }
                let data = self.op(format!("extractvalue {ARR} {}, 0", v.a))?;
                if elem == RECORD_REF {
                    let slot = self.op(format!("getelementptr inbounds ptr, ptr {data}, i64 {}", i.a))?;
                    let ptr = self.op(format!("load ptr, ptr {slot}"))?;
                    return self.load_vec_record(need_ty(&e.ty)?, ptr, None).map(Some);
                }
                let p = self.op(format!("getelementptr inbounds {ARR}, ptr {data}, i64 {}", i.a))?;
                let value = self.op(format!("load {ARR}, ptr {p}"))?;
                let ptr = self.op(format!("extractvalue {ARR} {value}, 0"))?;
                let len = self.op(format!("extractvalue {ARR} {value}, 1"))?;
                let mut out = V::with_b(Kind::Arr, ptr, len);
                out.layout = "i8";
                // L3-VB: a `[u8]` list gives back a `[u8]` view (the call's checked type), a `str` list a `str`
                out.ty = Some(e.ty.clone().unwrap_or_else(|| VIEW_ELEM.to_string()));
                Ok(Some(out))
            }
            "vec_pop" => {
                // L3-VP: drop the last view (it owns nothing): the length goes down by one
                let p = self.inout_place_ptr(&place(e)?)?;
                let value = self.op(format!("load {ARR}, ptr {p}"))?;
                let len = self.op(format!("extractvalue {ARR} {value}, 1"))?;
                if !self.verified {
                    // LG7-B4: checked exactly when unverified
                    let ok = self.op(format!("icmp sgt i64 {len}, 0"))?;
                    self.guard(&ok, Fail::RequiresFreed("vec_pop".into(), "len(v) >= 1".into()), false)?;
                }
                let less = self.op(format!("sub i64 {len}, 1"))?;
                let popped = self.op(format!("insertvalue {ARR} {value}, i64 {less}, 1"))?;
                self.ins(format!("store {ARR} {popped}, ptr {p}"))?;
                Ok(Some(V::unit()))
            }
            "vec_clear" => {
                let p = self.inout_place_ptr(&place(e)?)?;
                let value = self.op(format!("load {ARR}, ptr {p}"))?;
                let cleared = self.op(format!("insertvalue {ARR} {value}, i64 0, 1"))?;
                self.ins(format!("store {ARR} {cleared}, ptr {p}"))?;
                Ok(Some(V::unit()))
            }
            "vec_reserve" => {
                let n = self.ev(arg(&e.args, 1)?, false)?;
                let p = self.inout_place_ptr(&place(e)?)?;
                self.m.vec_elems.insert((elem.to_string(), false));
                // the G6 shim's vec_reserve bound (the byte count below never wraps). LG12-RS (L-gaps 13): checked
                // exactly when unverified, like the other LG7-B4 operations; verified code proves it
                if !self.verified || (vec_scalar(elem) && self.m.vec_get_checked) {
                    let in_range = self.op(format!("icmp ule i64 {}, {}", n.a, 1u64 << 40))?;
                    self.guard(&in_range, Fail::RequiresFreed("vec_reserve".into(), "0 <= n && n <= 2^40".into()), false)?;
                }
                let value = self.op(format!("load {ARR}, ptr {p}"))?;
                let data = self.op(format!("extractvalue {ARR} {value}, 0"))?;
                let len = self.op(format!("extractvalue {ARR} {value}, 1"))?;
                let cap = self.op(format!("extractvalue {ARR} {value}, 2"))?;
                // Both lengths are <= 2^40, so the sum fits before clamping.
                let want = self.op(format!("add i64 {len}, {}", n.a))?;
                let want = self.bounded_capacity(&want)?;
                let short = self.op(format!("icmp ult i64 {cap}, {want}"))?;
                let grow = self.label("vgrow");
                let done = self.label("vgrown");
                self.condbr(&short, &grow, &done)?;
                self.place(&grow);
                let (size, align) = match elem {
                    "bool" => ("1".to_string(), "1".to_string()),
                    "i64" | "f64" => ("8".to_string(), "8".to_string()),
                    "string" | VIEW_ELEM => ("24".to_string(), "8".to_string()),
                    _ => g9_node_layout(self, &lty(elem))?,
                };
                if !vec_scalar(elem) && !matches!(elem, "string" | VIEW_ELEM) {
                    // records / enums have no small size bound: want * size must stay within isize::MAX bytes
                    // (Rust's reserve panics with "capacity overflow"); a wrapped product would under-allocate
                    let limit = self.op(format!("udiv i64 {}, {size}", i64::MAX))?;
                    let ok = self.op(format!("icmp ule i64 {want}, {limit}"))?;
                    self.guard(&ok, Fail::Panic1("pruv_panic_arith", "vec_reserve capacity overflow".into()), false)?;
                }
                let old = self.op(format!("mul i64 {cap}, {size}"))?;
                let bytes = self.op(format!("mul i64 {want}, {size}"))?;
                let fresh = self.op(format!("call ptr @pruv_node_realloc_v1(ptr {data}, i64 {old}, i64 {bytes}, i64 {align})"))?;
                if self.m.track_handoffs && (vec_scalar(elem) || self.m.record_handoffs.contains(elem)) {
                    self.ins(format!("call void @pruv_handoff_update(ptr {data}, ptr {fresh}, i64 {bytes})"))?;
                }
                let a = self.op(format!("insertvalue {ARR} {value}, ptr {fresh}, 0"))?;
                let b = self.op(format!("insertvalue {ARR} {a}, i64 {want}, 2"))?;
                self.ins(format!("store {ARR} {b}, ptr {p}"))?;
                self.br(&done)?;
                self.place(&done);
                Ok(Some(V::unit()))
            }
            "vec_extend_from_slice" => {
                // GAPFIX-14c E (LMAPJY-G1): hand `o.extend_from_slice(a)`: one reserve to len + len(a) (the 2^40 bound
                // checked before any growth or copy), one memcpy when the slice slots have the Vec slot width (a
                // narrow-stored [i64] widens element by element), then the length. The checker keeps `o` and `a`
                // disjoint, and the slice is read before the Vec header so a grown buffer never moves it.
                let s = self.ev(arg(&e.args, 1)?, false)?;
                let record = !matches!(elem, "i64" | "bool");
                let s = if record {
                    let vec = NativeVec::unpack(self, &s.a, false)?;
                    V::with_b(Kind::Arr, vec.data, vec.len)
                } else {
                    self.scalar_vec_view(s)?
                };
                let p = self.inout_place_ptr(&place(e)?)?;
                let slot = if elem == "bool" { 1usize } else { 8 };
                let src = buffer_size(&s);
                if elem == "bool" && src != 1 { return Err("llvmgen: vec_extend_from_slice of a packed bool slice".into()); }
                let value = self.op(format!("load {ARR}, ptr {p}"))?;
                let data = self.op(format!("extractvalue {ARR} {value}, 0"))?;
                let len = self.op(format!("extractvalue {ARR} {value}, 1"))?;
                let cap = self.op(format!("extractvalue {ARR} {value}, 2"))?;
                if !self.verified {
                    // LG7-B4: checked exactly when unverified (verified code proves the bound)
                    let room = self.op(format!("sub i64 {}, {len}", 1u64 << 40))?;
                    let fits = self.op(format!("icmp ule i64 {}, {room}", s.b))?;
                    self.guard(&fits, Fail::RequiresFreed("vec_extend_from_slice".into(), "len(o) + len(a) <= 2^40".into()), false)?;
                }
                let need = self.op(format!("add i64 {len}, {}", s.b))?;
                let short = self.op(format!("icmp ult i64 {cap}, {need}"))?;
                let ready = self.cur.clone();
                let grow = self.label("xgrow");
                let done = self.label("xgrown");
                self.condbr(&short, &grow, &done)?;
                self.place(&grow);
                // amortized like Rust's reserve: max(need, 2 * cap), within 2^40
                let double = self.op(format!("mul i64 {cap}, 2"))?;
                let more = self.op(format!("icmp ugt i64 {double}, {need}"))?;
                let want = self.op(format!("select i1 {more}, i64 {double}, i64 {need}"))?;
                let want = self.bounded_capacity(&want)?;
                let (size, align) = if record {
                    g9_node_layout(self, &lty(elem))?
                } else {
                    (slot.to_string(), slot.to_string())
                };
                if record {
                    let prod = self.op(format!("call {{ i64, i1 }} @llvm.smul.with.overflow.i64(i64 {want}, i64 {size})"))?;
                    let overflow = self.op(format!("extractvalue {{ i64, i1 }} {prod}, 1"))?;
                    self.guard(&overflow, Fail::Panic1("pruv_panic_arith", "vec_extend_from_slice capacity overflow".into()), true)?;
                }
                let old = self.op(format!("mul i64 {cap}, {size}"))?;
                let bytes = self.op(format!("mul i64 {want}, {size}"))?;
                let fresh = self.op(format!("call ptr @pruv_node_realloc_v1(ptr {data}, i64 {old}, i64 {bytes}, i64 {align})"))?;
                if self.m.track_handoffs && (!record || self.m.record_handoffs.contains(elem)) {
                    self.ins(format!("call void @pruv_handoff_update(ptr {data}, ptr {fresh}, i64 {bytes})"))?;
                }
                let a = self.op(format!("insertvalue {ARR} {value}, ptr {fresh}, 0"))?;
                let grown_value = self.op(format!("insertvalue {ARR} {a}, i64 {want}, 2"))?;
                let grown = self.cur.clone();
                self.br(&done)?;
                self.place(&done);
                let header = self.op(format!("phi {ARR} [ {value}, %{ready} ], [ {grown_value}, %{grown} ]"))?;
                let base = self.op(format!("extractvalue {ARR} {header}, 0"))?;
                if record {
                    let lt = lty(elem);
                    let at = self.op(format!("getelementptr {lt}, ptr {base}, i64 {len}"))?;
                    if is_ext_t(self.tt, elem) {
                        g9_vec_each(self, &s.b, &mut |g, i| {
                            let sp = g.op(format!("getelementptr inbounds {lt}, ptr {}, i64 {i}", s.a))?;
                            let dp = g.op(format!("getelementptr inbounds {lt}, ptr {at}, i64 {i}"))?;
                            g.ins(format!("call void @pruv_clone__{elem}(ptr {sp}, ptr {dp})"))
                        })?;
                    } else {
                        let (size, _) = g9_node_layout(self, &lt)?;
                        let bytes = self.op(format!("mul i64 {}, {size}", s.b))?;
                        self.ins(format!("call void @llvm.memcpy.p0.p0.i64(ptr {at}, ptr {}, i64 {bytes}, i1 false)", s.a))?;
                    }
                    self.ins(format!("store {ARR} {header}, ptr {p}"))?;
                    self.vec_set_len(elem, &p, &base, &need)?;
                    return Ok(Some(V::unit()));
                }
                let off = if slot == 1 { len.clone() } else { self.op(format!("mul i64 {len}, 8"))? };
                let at = self.op(format!("getelementptr inbounds i8, ptr {base}, i64 {off}"))?;
                if src == slot {
                    let n = self.op(format!("mul i64 {}, {slot}", s.b))?;
                    self.ins(format!("call void @llvm.memcpy.p0.p0.i64(ptr {at}, ptr {}, i64 {n}, i1 false)", s.a))?;
                } else {
                    // a narrow-stored [i64] view: widen each element (signed layouts sext, u16 zext)
                    let w = src * 8;
                    let ext = if s.layout.starts_with('u') { "zext" } else { "sext" };
                    let head = self.cur.clone();
                    let body = self.label("xwide");
                    let end = self.label("xwide_end");
                    let any = self.op(format!("icmp ugt i64 {}, 0", s.b))?;
                    self.condbr(&any, &body, &end)?;
                    self.place(&body);
                    let k = self.tmp();
                    let k1 = self.tmp();
                    self.ins(format!("{k} = phi i64 [ 0, %{head} ], [ {k1}, %{body} ]"))?;
                    self.ins(format!("{k1} = add nuw nsw i64 {k}, 1"))?;
                    let sp = self.op(format!("getelementptr inbounds i{w}, ptr {}, i64 {k}", s.a))?;
                    let x = self.op(format!("load i{w}, ptr {sp}"))?;
                    let x = self.op(format!("{ext} i{w} {x} to i64"))?;
                    let dp = self.op(format!("getelementptr inbounds i64, ptr {at}, i64 {k}"))?;
                    self.ins(format!("store i64 {x}, ptr {dp}"))?;
                    let more = self.op(format!("icmp ult i64 {k1}, {}", s.b))?;
                    self.condbr(&more, &body, &end)?;
                    self.place(&end);
                }
                let fin = self.op(format!("insertvalue {ARR} {header}, i64 {need}, 1"))?;
                self.ins(format!("store {ARR} {fin}, ptr {p}"))?;
                Ok(Some(V::unit()))
            }
            "vec_join" | "pruv_vec_join" => {
                // LG6-VJ (R-6g9-16): hand `parts.join(sep)`. Pass 1 sums the view lengths; the total is
                // sum + (n - 1) * len(sep) (0 for an empty list). Pass 2 appends each view, with the separator
                // before every view but the first, into a String box of that capacity (str) or a fresh [u8].
                let v = self.ev(arg(&e.args, 0)?, false)?;
                let sep = self.ev_text_view(arg(&e.args, 1)?)?; // GAPFIX-14a S1: a String place separator
                let bytes = e.ty.as_deref() == Some(ARRAY_U8);
                let data = self.op(format!("extractvalue {ARR} {}, 0", v.a))?;
                let n = self.op(format!("extractvalue {ARR} {}, 1", v.a))?;
                let ks = self.g6_out("i64");
                let ts = self.g6_out("i64");
                self.ins(format!("store i64 0, ptr {ks}"))?;
                self.ins(format!("store i64 0, ptr {ts}"))?;
                let (head, body, done) = (self.label("vjsum"), self.label("vjsumb"), self.label("vjsumd"));
                self.br(&head)?;
                self.place(&head);
                let k = self.op(format!("load i64, ptr {ks}"))?;
                let more = self.op(format!("icmp slt i64 {k}, {n}"))?;
                self.condbr(&more, &body, &done)?;
                self.place(&body);
                let p = self.op(format!("getelementptr inbounds {ARR}, ptr {data}, i64 {k}"))?;
                let w = self.op(format!("load {ARR}, ptr {p}"))?;
                let wl = self.op(format!("extractvalue {ARR} {w}, 1"))?;
                let t = self.op(format!("load i64, ptr {ts}"))?;
                let t2 = self.op(format!("add i64 {t}, {wl}"))?;
                // LG7-B1: unverified, the running sum saturates just above the 2^40 bound, so it cannot wrap in
                // i64 before the bound check (each view length is non-negative and at most 2^40)
                let t2 = if self.verified {
                    t2
                } else {
                    let big = self.op(format!("icmp ugt i64 {t2}, {}", (1u64 << 40) + 1))?;
                    self.op(format!("select i1 {big}, i64 {}, i64 {t2}", (1u64 << 40) + 1))?
                };
                self.ins(format!("store i64 {t2}, ptr {ts}"))?;
                let k1 = self.op(format!("add i64 {k}, 1"))?;
                self.ins(format!("store i64 {k1}, ptr {ks}"))?;
                self.br(&head)?;
                self.place(&done);
                let sum = self.op(format!("load i64, ptr {ts}"))?;
                let some = self.op(format!("icmp sgt i64 {n}, 0"))?;
                let gaps = self.op(format!("sub i64 {n}, 1"))?;
                let (seps, total);
                let mut wrapped = None;
                if self.verified {
                    let m = self.op(format!("mul i64 {gaps}, {}", sep.b))?;
                    seps = self.op(format!("select i1 {some}, i64 {m}, i64 0"))?;
                    total = self.op(format!("add i64 {sum}, {seps}"))?;
                } else {
                    // LG7-B1: `(n - 1) * len(sep)` and the total use overflow intrinsics, so a wrapped
                    // total cannot pass the 2^40 bound check
                    let mo = self.op(format!("call {{ i64, i1 }} @llvm.smul.with.overflow.i64(i64 {gaps}, i64 {})", sep.b))?;
                    let m = self.op(format!("extractvalue {{ i64, i1 }} {mo}, 0"))?;
                    let mov = self.op(format!("extractvalue {{ i64, i1 }} {mo}, 1"))?;
                    let mov = self.op(format!("and i1 {some}, {mov}"))?;
                    seps = self.op(format!("select i1 {some}, i64 {m}, i64 0"))?;
                    let ao = self.op(format!("call {{ i64, i1 }} @llvm.sadd.with.overflow.i64(i64 {sum}, i64 {seps})"))?;
                    total = self.op(format!("extractvalue {{ i64, i1 }} {ao}, 0"))?;
                    let aov = self.op(format!("extractvalue {{ i64, i1 }} {ao}, 1"))?;
                    wrapped = Some(self.op(format!("or i1 {mov}, {aov}"))?);
                }
                if !self.verified {
                    let ok = self.op(format!("icmp ule i64 {total}, {}", 1u64 << 40))?;
                    let ok = match &wrapped {
                        Some(w) => {
                            let nw = self.op(format!("xor i1 {w}, true"))?;
                            self.op(format!("and i1 {ok}, {nw}"))?
                        }
                        None => ok,
                    };
                    self.guard(&ok, Fail::RequiresFreed("vec_join".into(), "total length <= 2^40".into()), false)?;
                }
                let out = self.g6_out("i64");
                self.ins(format!("store i64 0, ptr {out}"))?;
                let dst = self.op(format!("call ptr @pruv_alloc_u8(i64 {total}, i64 0)"))?;
                let append = |this: &mut Self, src: &str, len: &str| -> R<()> {
                    let o = this.op(format!("load i64, ptr {out}"))?;
                    if !bytes && this.m.foreign_budget.is_some() {
                        let prefix = this.op(format!("add i64 {o}, {o}"))?;
                        let charge = this.op(format!("add i64 {prefix}, {len}"))?;
                        this.string_charge("string_push_str", &charge)?;
                    }
                    let q = this.op(format!("getelementptr inbounds i8, ptr {dst}, i64 {o}"))?;
                    this.ins(format!("call void @llvm.memcpy.p0.p0.i64(ptr {q}, ptr {src}, i64 {len}, i1 false)"))?;
                    let o2 = this.op(format!("add i64 {o}, {len}"))?;
                    this.ins(format!("store i64 {o2}, ptr {out}"))
                };
                self.ins(format!("store i64 0, ptr {ks}"))?;
                let (head, body, gap, piece, done) =
                    (self.label("vjcat"), self.label("vjcatb"), self.label("vjsep"), self.label("vjpiece"), self.label("vjcatd"));
                self.br(&head)?;
                self.place(&head);
                let k = self.op(format!("load i64, ptr {ks}"))?;
                let more = self.op(format!("icmp slt i64 {k}, {n}"))?;
                self.condbr(&more, &body, &done)?;
                self.place(&body);
                let later = self.op(format!("icmp sgt i64 {k}, 0"))?;
                self.condbr(&later, &gap, &piece)?;
                self.place(&gap);
                append(self, &sep.a, &sep.b)?;
                self.br(&piece)?;
                self.place(&piece);
                let k = self.op(format!("load i64, ptr {ks}"))?;
                let p = self.op(format!("getelementptr inbounds {ARR}, ptr {data}, i64 {k}"))?;
                let w = self.op(format!("load {ARR}, ptr {p}"))?;
                let wp = self.op(format!("extractvalue {ARR} {w}, 0"))?;
                let wl = self.op(format!("extractvalue {ARR} {w}, 1"))?;
                append(self, &wp, &wl)?;
                let k1 = self.op(format!("add i64 {k}, 1"))?;
                self.ins(format!("store i64 {k1}, ptr {ks}"))?;
                self.br(&head)?;
                self.place(&done);
                if bytes {
                    let mut rv = V::with_b(Kind::Arr, dst, total);
                    rv.ty = Some(ARRAY_U8.to_string());
                    return Ok(Some(self.temp_arr(rv, owned)?));
                }
                Ok(Some(self.string_value(&dst, &total, &total, owned)?))
            }
            _ => Ok(None),
        }
    }

    fn native_vec_match(&mut self, m: &Match) -> R<()> {
        let Expr::Call(call) = &m.scrutinee else { return Err(IDX_ERR.to_string()) };
        let elem = native_vec_call_elem(call).ok_or_else(|| IDX_ERR.to_string())?;
        let Expr::InoutArg(place) = arg(&call.args, 0)? else { return Err(IDX_ERR.to_string()) };
        self.begin_temps();
        let value = self.ev(&place.expr, false)?;
        let pop = call.name == "vec_pop_front";
        let deque = value.ty.as_deref().is_some_and(native_deque);
        let index = if pop { "0".to_string() } else { self.ev(arg(&call.args, 1)?, false)?.a };
        self.end_temps()?;
        let vec = NativeVec::unpack(self, &value.a, deque)?;
        let ok = self.op(format!("icmp ult i64 {index}, {}", vec.len))?;
        let some = self.label("armT");
        let none = self.label("armF");
        let end = self.label("endmatch");
        self.condbr(&ok, &some, &none)?;
        let mut reach = false;
        for arm in &m.arms {
            let ctor = arm.ctor.as_str();
            self.place(if ctor == "Some" { &some } else { &none });
            let mut bindings = Vec::new();
            let mut owner = None;
            if ctor == "Some" && (pop || !arm.binders.is_empty()) {
                let lt = lty(elem);
                let p = vec.slot(self, &lt, &index)?;
                let slot = if pop {
                    let header = native_vec_header(deque);
                    // the stored place itself (as `vec_clear`), not a copy of a nested field's header
                    let vp = self.inout_place_ptr(&place.expr)?;
                    let head = vec.offset(self, "1")?;
                    let hp = g9_gep(self, header, &vp, 3)?;
                    self.ins(format!("store i64 {head}, ptr {hp}"))?;
                    let len = self.op(format!("sub i64 {}, 1", vec.len))?;
                    let lp = g9_gep(self, header, &vp, 1)?;
                    self.ins(format!("store i64 {len}, ptr {lp}"))?;
                    let moved = self.op(format!("load {lt}, ptr {p}"))?;
                    let dst = self.new_out(elem);
                    self.ins(format!("store {lt} {moved}, ptr {dst}"))?;
                    let slot = V::agg(dst, elem);
                    if self.is_ext(elem) { owner = Some(slot.clone()); }
                    slot
                } else if crate::intwidth::is_wide_arg(elem) {
                    V::new(vkind(elem), p)
                } else {
                    V::agg(p, elem)
                };
                if let Some(name) = arm.binders.first() {
                    bindings.push((name.clone(), Bind::Slot(slot)));
                }
            }
            if self.run_block_with_owner(&arm.body, bindings, false, owner)? {
                self.br(&end)?;
                reach = true;
            }
        }
        if reach {
            self.place(&end);
        } else {
            self.dead = true;
        }
        Ok(())
    }

    // Evaluate the map and borrowed key once, in source order.
    fn native_map_lookup(&mut self, call: &Call, unit: &str) -> R<(String, String)> {
        let map = arg(&call.args, 0)?;
        let map = if let Expr::InoutArg(a) = map { &a.expr } else { map };
        let map = self.ev(map, false)?.a;
        let key = self.ev(arg(&call.args, 1)?, false)?;
        let key = self.map_key_parts(key)?;
        let hash = self.op(format!("call i64 @pruv_{unit}_key_hash(ptr {}, i64 {})", key.a, key.b))?;
        let node = self.op(format!("call ptr @pruv_{unit}_map_find(ptr {map}, ptr {}, i64 {}, i64 {hash})", key.a, key.b))?;
        Ok((map, node))
    }

    fn native_for_map(&mut self, w: &crate::ast::ForMap) -> R<()> {
        let ty = need_ty(expr_ty(&w.place))?;
        let elem = native_map_value(ty).ok_or_else(|| IDX_ERR.to_string())?;
        let key_ty = if ty.starts_with("hashmap<boxed_str,") { "boxed_str" } else { "string" };
        let unit = self.use_map(ty);
        let consuming = matches!(w.place, Expr::Move(_));
        let map = self.ev(&w.place, consuming)?;
        self.push_scope();
        if consuming {
            // The iterator owns all as-yet unvisited entries, including on a guard failure.
            let owner = self.new_slot("iterator", ty)?;
            self.store(&owner, &map)?;
            self.scopes.last_mut().unwrap().arrays.push(owner);
        }
        let header = format!("%pruv_{unit}_map");
        let countp = g9_gep(self, &header, &map.a, 1)?;
        let count = self.op(format!("load i64, ptr {countp}"))?;
        let tablep = g9_gep(self, &header, &map.a, 2)?;
        let table = self.op(format!("load ptr, ptr {tablep}"))?;
        let entry = format!("%pruv_{unit}_entry");
        g9_vec_each(self, &count, &mut |g, i| {
            let node = g.op(format!("getelementptr {entry}, ptr {table}, i64 {i}"))?;
            let tag = g.op(format!("load i64, ptr {node}"))?;
            let live = g.op(format!("icmp ne i64 {tag}, 0"))?;
            let body = g.label("entrybody");
            let done = g.label("entrydone");
            g.condbr(&live, &body, &done)?;
            g.place(&body);
            g.push_scope();
            if consuming {
                // The map is inaccessible now. Vacate without shifting the remaining probe run.
                g.ins(format!("store i64 0, ptr {node}"))?;
            }
            let mut bindings = Vec::new();
            for (index, name, t) in [(1, &w.key, key_ty), (2, &w.val, elem)] {
                let addr = g9_gep(g, &entry, &node, index)?;
                let mut slot = V { k: vkind(t), ..V::agg(addr, t) };
                if consuming && g.is_ext(t) {
                    let local = g.new_slot(name, t)?;
                    let value = g.load(&slot)?;
                    g.store(&local, &value)?;
                    g.scopes.last_mut().unwrap().arrays.push(local.clone());
                    slot = local;
                }
                bindings.push((name.clone(), Bind::Slot(slot)));
            }
            let reach = g.run_block_in(&w.body, bindings, true)?;
            g.pop_scope()?;
            if reach { g.br(&done)?; }
            g.place(&done);
            Ok(())
        })?;
        if consuming {
            // Every live slot was transferred. Drop only the backing storage on normal completion.
            self.ins(format!("store i64 0, ptr {}", map.a))?;
        }
        self.pop_scope()
    }

    fn native_map_match(&mut self, m: &Match) -> R<()> {
        let Expr::Call(call) = &m.scrutinee else { return Err(IDX_ERR.to_string()) };
        let elem = native_map_call(call).ok_or_else(|| IDX_ERR.to_string())?;
        let unit = self.use_map(native_map_call_ty(call).unwrap());
        if call.name == "map_get" && !call.args.first().is_some_and(crate::check::string_place) {
            return Err(g6_diag_err(call.line, call.col));
        }
        self.begin_temps();
        let (map, node) = self.native_map_lookup(call, &unit)?;
        self.end_temps()?;
        let present = self.op(format!("icmp ne ptr {node}, null"))?;
        let some = self.label("armT");
        let none = self.label("armF");
        let end = self.label("endmatch");
        self.condbr(&present, &some, &none)?;
        let mut reach = false;
        for arm in &m.arms {
            let is_some = arm.ctor == "Some";
            self.place(if is_some { &some } else { &none });
            let mut bindings = Vec::new();
            let mut owner = None;
            if is_some {
                let slot = self.op(format!("getelementptr %pruv_{unit}_entry, ptr {node}, i32 0, i32 2"))?;
                let source = V { k: vkind(elem), ..V::agg(slot, elem) };
                if call.name == "map_take" {
                    // Removal shifts the probe run. Move the payload first and leave an empty
                    // value for the entry destructor. The arm owns its independent mutable slot.
                    if let Some(name) = arm.binders.first() {
                        let local = self.new_slot(name, elem)?;
                        let value = self.load(&source)?;
                        self.store(&local, &value)?;
                        if self.is_ext(elem) {
                            self.ins(format!("store {} zeroinitializer, ptr {}", lty(elem), source.a))?;
                            owner = Some(local.clone());
                        }
                        bindings.push((name.clone(), Bind::Slot(local)));
                    }
                    self.op(format!("call i1 @pruv_{unit}_map_remove(ptr {map}, ptr {node})"))?;
                } else if let Some(name) = arm.binders.first() {
                    // A plain record lookup copies the value. A later table mutation in this
                    // arm must not change the snapshot or leave it pointing into a moved entry.
                    let binding = if call.name == "map_get" && !self.is_ext(elem) {
                        let value = self.load(&source)?;
                        Bind::Ssa(V::agg(value.a, elem))
                    } else {
                        Bind::Slot(source)
                    };
                    bindings.push((name.clone(), binding));
                }
            }
            if self.run_block_with_owner(&arm.body, bindings, false, owner)? {
                self.br(&end)?;
                reach = true;
            }
        }
        if reach { self.place(&end); } else { self.dead = true; }
        Ok(())
    }

    // L-2: a String key (a call result or a local read) is a `{ ptr, len, cap }` value; the table takes its parts.
    fn map_key_parts(&mut self, key: V) -> R<V> {
        if key.ty.as_deref() == Some("boxed_str") {
            let (data, len) = self.string_bytes(key)?;
            return Ok(V::with_b(Kind::Arr, data, len));
        }
        if key.b != "None" || key.ty.as_deref() != Some("string") {
            return Ok(key);
        }
        let mut parts = V::with_b(Kind::Arr, self.op(format!("extractvalue {ARR} {}, 0", key.a))?,
            self.op(format!("extractvalue {ARR} {}, 1", key.a))?);
        parts.c = Some(self.op(format!("extractvalue {ARR} {}, 2", key.a))?);
        Ok(parts)
    }

    /// GAPFIX-14a S1 (R-6d-3d): a String place read in a `str` view position is its `{ data, len }` (nothing is
    /// copied or freed); any other value is returned as it is.
    fn ev_text_view(&mut self, e: &Expr) -> R<V> {
        let v = self.ev(e, false)?;
        if v.k != Kind::Agg || !matches!(expr_ty(e).as_deref(), Some("string" | "boxed_str")) || !crate::check::string_place(e) {
            return Ok(v);
        }
        let (data, len) = self.string_bytes(v)?;
        let mut view = V::with_b(Kind::Arr, data, len);
        view.ty = Some(STR.into());
        view.layout = "i8";
        Ok(view)
    }

    /// GAPFIX-14a S3 (R-6w-9): a view value `if` (`let s: ref str = if c { a } else { b }`): branch + join through a
    /// slot, so only the chosen arm runs (an unchosen `subview` may be out of range); each arm is a view, nothing owned
    fn ev_view_if(&mut self, e: &Expr) -> R<V> {
        let x = match e {
            Expr::Call(x) if crate::ast::ValueIf::matches(x) => x,
            // LG7-12: a static text local's value match stores the chosen arm's view (no copy, no drop)
            Expr::Call(x) if self.static_sel && crate::ast::ValueMatch::matches(x) => return self.value_match(x, false, true),
            _ => return self.ev_text_view(e),
        };
        let ty = need_ty(&x.ty)?;
        let cond = self.ev(&x.args[0], false)?;
        let then = self.label("vthen");
        let els = self.label("velse");
        let end = self.label("vend");
        self.condbr(&cond.a, &then, &els)?;
        // `vif.view` is no user name (a user array `vif` would pick its resizable slot shape)
        let slot = self.new_slot("vif.view", &ty)?;
        let mut arms = Vec::new();
        for (label, arm) in [(&then, &x.args[1]), (&els, &x.args[2])] {
            self.place(label);
            // temporaries of a nested arm condition are released inside the arm, before the join
            self.begin_temps();
            let v = self.ev_view_if(arm)?;
            self.store(&slot, &v)?;
            self.end_temps()?;
            arms.push(v);
            self.br(&end)?;
        }
        self.place(&end);
        let mut v = self.load(&slot)?;
        // a `str` / `[u8]` / `[u16]` view has a declared element size whatever layout tag its arm carried (a
        // literal, a parameter, a String place, a `vec_get` element)
        let declared = declared_buffer_size(&Some(ty.to_string())).is_some();
        if !declared && arms[0].layout != arms[1].layout {
            return Err("llvmgen: view if arms with different array layouts".into());
        }
        v.layout = if declared && ty != ARRAY_U16 { "i8" } else { arms[0].layout };
        v.rng = arms[0].rng.zip(arms[1].rng).map(|(a, b)| (a.0.min(b.0), a.1.max(b.1)));
        if v.ty.is_none() {
            v.ty = arms[0].ty.clone();
        }
        Ok(v)
    }

    fn use_map(&mut self, ty: &str) -> String {
        let (unit, elem) = native_map(ty).expect("native map type");
        match unit {
            "str" => self.m.str_map = true,
            "strs" | "stro" => { self.m.text_maps.insert(unit); }
            "record" => {
                let name = format!("strr_{}", mangle(elem));
                self.m.record_maps.entry(name.clone()).or_insert_with(|| elem.to_owned());
                return name;
            }
            _ => self.m.u16_map = true,
        }
        unit.to_owned()
    }

    fn native_map_catalog_call(&mut self, e: &Call, elem: &str, owned: bool) -> R<V> {
        let unit = self.use_map(native_map_call_ty(e).unwrap_or(""));
        let lt = lty(elem);
        let map = match e.name.as_str() {
            "map_new" | "set_new" => self.op(format!("call ptr @pruv_{unit}_map_new()"))?,
            "map_with_capacity" | "set_with_capacity" => {
                let cap = self.ev(arg(&e.args, 0)?, false)?.a;
                if !self.verified {
                    let valid = self.op(format!("icmp ule i64 {cap}, {}", 1u64 << 40))?;
                    self.guard(&valid, Fail::RequiresFreed(e.name.clone(), "0 <= n && n <= 2^40".into()), false)?;
                }
                self.m.capacity_maps.insert(unit.clone());
                self.op(format!("call ptr @pruv_{unit}_map_with_capacity(i64 {cap})"))?
            }
            // LG-MAP-L (LG16-L1): `m.contains_key(k)` is the same find as `s.contains(k)`
            "set_contains" | "map_contains" => {
                let (_, node) = self.native_map_lookup(e, &unit)?;
                let present = self.op(format!("icmp ne ptr {node}, null"))?;
                return Ok(V::new(Kind::I1, present));
            }
            "set_insert" => {
                // LG-SET-1: `s.insert(k)` on the shared String table; the key moves in (a duplicate frees it) and
                // the result is whether len(s) grew. The value slot of a set entry is never read.
                let place = arg(&e.args, 0)?;
                let place = if let Expr::InoutArg(a) = place { &a.expr } else { place };
                let set = self.ev(place, false)?.a;
                // A moved String or a call result moves in; any other key (a `str`, a String place) is borrowed
                // and its bytes are copied after the check, as Rust `s.insert(k.to_string())`.
                let key_arg = arg(&e.args, 1)?;
                let borrowed = crate::borrowed::key_call(e);
                let moved = !borrowed && matches!(key_arg, Expr::Move(_) | Expr::Call(_));
                let key = self.ev(key_arg, moved)?;
                // A moved key waits in the temporary region, so a failed check below frees it.
                let pending = if moved {
                    self.temps.last_mut().map(|region| {
                        region.push(key.clone());
                        region.len() - 1
                    })
                } else {
                    None
                };
                let key = self.map_key_parts(key)?;
                let old = self.op(format!("load i64, ptr {set}"))?;
                if self.m.foreign_requires {
                    // `k in s || len(s) < 2^40` before the insert, as the Rust backend checks it inline
                    let small = self.op(format!("icmp ult i64 {old}, {}", 1u64 << 40))?;
                    let guard = self.label("setlen");
                    let pass = self.label("setok");
                    self.condbr(&small, &pass, &guard)?;
                    self.place(&guard);
                    let hash = self.op(format!("call i64 @pruv_{unit}_key_hash(ptr {}, i64 {})", key.a, key.b))?;
                    let node = self.op(format!("call ptr @pruv_{unit}_map_find(ptr {set}, ptr {}, i64 {}, i64 {hash})", key.a, key.b))?;
                    let present = self.op(format!("icmp ne ptr {node}, null"))?;
                    self.string_guard(&present, "set_insert", "k in s || len(s) < 2^40")?;
                    self.br(&pass)?;
                    self.place(&pass);
                }
                let (data, cap) = if borrowed { (key.a.clone(), "0".into()) } else if moved {
                    if let (Some(region), Some(index)) = (self.temps.last_mut(), pending) {
                        region.remove(index);
                    }
                    // The table owns the key from here (it frees a duplicate at once): drop a host handoff record.
                    if self.m.track_handoffs {
                        self.ins(format!("call void @pruv_handoff_update(ptr {}, ptr null, i64 0)", key.a))?;
                    }
                    (key.a.clone(), capof(&key))
                } else {
                    (self.op(format!("call ptr @pruv_copy_v2(ptr {}, i64 {}, i64 1, i64 1)", key.a, key.b))?, key.b.clone())
                };
                self.op(format!("call ptr @pruv_{unit}_map_insert(ptr {set}, ptr {data}, i64 {}, i64 {cap})", key.b))?;
                let new = self.op(format!("load i64, ptr {set}"))?;
                let fresh = self.op(format!("icmp ne i64 {new}, {old}"))?;
                return Ok(V::new(Kind::I1, fresh));
            }
            "map_insert" => {
                // The moved map and key stay live in the temporary region until all arguments succeed.
                let map = self.ev(arg(&e.args, 0)?, true)?;
                let map_pending = self.temps.last_mut().map(|region| {
                    region.push(map.clone());
                    region.len() - 1
                });
                let borrowed = crate::borrowed::key_call(e);
                let key = self.ev(arg(&e.args, 1)?, !borrowed)?;
                let key_pending = self.temps.last_mut().filter(|_| !borrowed).map(|region| {
                    region.push(key.clone());
                    region.len() - 1
                });
                // LG-MAP-L3: an owned text value moves into the entry (the table frees it once, at replace, remove
                // or drop); a scalar is stored as is.
                let text = matches!(unit.as_str(), "strs" | "stro");
                let value = self.ev(arg(&e.args, 2)?, text || self.is_ext(elem))?;
                let value = if text {
                    let at = self.spill(&value)?;
                    V::agg(self.op(format!("load {lt}, ptr {at}"))?, elem)
                } else {
                    value
                };
                // The key moves into the map at the call; the map stays in the temporary region until the checks
                // below pass, so a failed check frees it (with the inserted key) before the exit.
                if let (Some(region), Some(index)) = (self.temps.last_mut(), key_pending) {
                    region.remove(index);
                }
                let key = self.map_key_parts(key)?;
                // The table owns the moved key and text value from here: drop their host handoff records so a later
                // failure exit does not free them a second time.
                if self.m.track_handoffs && !borrowed {
                    self.ins(format!("call void @pruv_handoff_update(ptr {}, ptr null, i64 0)", key.a))?;
                    if text {
                        let path = if unit == "strs" { "0" } else { "1, 0" };
                        let data = self.op(format!("extractvalue {lt} {}, {path}", value.a))?;
                        self.ins(format!("call void @pruv_handoff_update(ptr {data}, ptr null, i64 0)"))?;
                    }
                }
                let checks = self.m.foreign_requires || self.m.foreign_budget.is_some();
                let old = if checks { Some(self.op(format!("load i64, ptr {}", map.a))?) } else { None };
                let slot = self.op(format!("call ptr @pruv_{unit}_map_insert(ptr {}, ptr {}, i64 {}, i64 {})",
                    map.a, key.a, key.b, if borrowed { "0".into() } else { capof(&key) }))?;
                self.ins(format!("store {lt} {}, ptr {slot}", value.a))?;
                if let Some(old) = old {
                    // SD-LANG-40L audit: the checks of the Rust map_insert shim. The new length tells whether k was
                    // present (len(m) did not grow), so `k in m || len(m) < 2^40` and the budget are decided after the
                    // call; a failure frees the map and exits, so the order is not observable. Under `all` the shim charges len(m) for
                    // the snapshot, 1 for the insert and 1 per other old entry: len(m) + len(result) in total.
                    let new = self.op(format!("load i64, ptr {}", map.a))?;
                    if self.m.foreign_requires {
                        let small = self.op(format!("icmp ult i64 {old}, {}", 1u64 << 40))?;
                        let present = self.op(format!("icmp eq i64 {new}, {old}"))?;
                        let ok = self.op(format!("or i1 {small}, {present}"))?;
                        self.string_guard(&ok, "map_insert", "k in m || len(m) < 2^40")?;
                    }
                    if self.m.foreign_budget.is_some() {
                        let cost = self.op(format!("add i64 {old}, {new}"))?;
                        self.string_charge("map_insert", &cost)?;
                    }
                }
                if let (Some(region), Some(index)) = (self.temps.last_mut(), map_pending) {
                    region.remove(index);
                }
                map.a
            }
            "map_remove" => {
                let (map, node) = self.native_map_lookup(e, &unit)?;
                let removed = self.op(format!("call i1 @pruv_{unit}_map_remove(ptr {map}, ptr {node})"))?;
                return Ok(V::new(Kind::I1, removed));
            }
            "map_get" => {
                if (matches!(unit.as_str(), "strs" | "stro") || self.is_ext(elem)) && !self.map_views.contains(&(e as *const Call)) {
                    return Err(g6_diag_err(e.line, e.col));
                }
                let (_, node) = self.native_map_lookup(e, &unit)?;
                let present = self.op(format!("icmp ne ptr {node}, null"))?;
                let slot = self.op(format!("getelementptr %pruv_{unit}_entry, ptr {node}, i32 0, i32 2"))?;
                let safe = self.op(format!("select i1 {present}, ptr {slot}, ptr @pruv_{unit}_map_zero"))?;
                let value = self.op(format!("load {lt}, ptr {safe}"))?;
                if elem == "i64" {
                    return Ok(V::with_b(Kind::Opt, present, value));
                }
                let ty = need_ty(&e.ty)?;
                let tag = self.insert_sum_tag(ty, false, "zeroinitializer", &present)?;
                let value = self.unpack(&value, elem, false)?;
                let result = self.put(&tag, ty, 1, &value, elem, false)?;
                return Ok(V::agg(result, ty));
            }
            _ => return Err(g6_diag_err(e.line, e.col)),
        };
        self.temp_arr(V { ty: e.ty.clone(), ..V::new(Kind::Coll, map) }, owned)
    }

    fn catalog_call(&mut self, e: &Call, owned: bool) -> R<V> {
        let n = e.name.as_str();
        if let Some(elem) = native_map_call(e) {
            return self.native_map_catalog_call(e, elem, owned);
        }
        if let Some(elem) = native_vec_call_elem(e) {
            return self.native_vec_call(e, elem, owned, None);
        }
        let cat = crate::foreign::catalog_fn(n).ok_or_else(|| format!("'{}'", n))?;
        let (low, src) = crate::foreign_shim::inst_types(e);
        let sym = crate::foreign_shim::adapter_sym(&crate::foreign_shim::helper_name(n, &src)?);
        let mut args: Vec<(String, String)> = Vec::new();
        // arguments once, in source order; take arguments are owned values
        for (p, x) in cat.params.iter().zip(e.args.iter()) {
            let x = match x {
                Expr::InoutArg(place) => {
                    if p.inout && p.ty == crate::gtype::GType::i64() {
                        args.push(("ptr".to_string(), self.inout_place_ptr(&place.expr)?));
                        continue;
                    }
                    &*place.expr
                }
                _ => x,
            };
            let mut v = self.ev(x, p.take)?;
            if n == "vec_get" && p.ty == crate::gtype::GType::i64() || matches!(n, "map_with_capacity" | "set_with_capacity") {
                v = self.index_word(v)?;
            }
            if n == "proc_run" && p.name == "args" {
                args.push(("ptr".into(), self.op(format!("extractvalue {ARR} {}, 0", v.a))?));
                args.push(("i64".into(), self.op(format!("extractvalue {ARR} {}, 1", v.a))?));
            } else if n == "map_insert" && v.k == Kind::Agg {
                args.push(("ptr".into(), self.spill(&v)?));
            } else {
                args.extend(self.g6_arg(&v)?);
            }
        }
        if matches!(n, "map_with_capacity" | "set_with_capacity") && !self.verified {
            let cap = &args[0].1;
            let valid = self.op(format!("icmp ule i64 {cap}, {}", 1u64 << 40))?;
            self.guard(&valid, Fail::RequiresFreed(n.into(), "0 <= n && n <= 2^40".into()), false)?;
        }
        if matches!(n, "vec_reserve" | "vec_clear" | "proc_pause") {
            self.g6_call(&sym, "void", &args)?;
            return Ok(V::unit());
        }
        if matches!(
            n,
            "vec_new" | "map_new" | "set_new" | "map_with_capacity" | "set_with_capacity" | "vec_push" | "map_insert"
                | "file_open_read" | "file_create" | "file_read_all" | "file_write_str" | "file_write_bytes"
                | "proc_args_new" | "proc_args_push" | "proc_spawn" | "proc_spawn_detached" | "proc_spawn_env" | "proc_spawn_quiet" | "proc_spawn_env_quiet" | "proc_write_str" | "proc_write_bytes"
                | "proc_close_stdin" | "proc_read" | "proc_read_all"
                | "net_connect" | "net_listen" | "net_accept" | "net_write_str" | "net_write_bytes"
                | "net_shutdown_write" | "net_set_timeout" | "net_read" | "net_read_all" | "ev_new" | "ev_add_socket" | "ev_add_listener" | "ev_add_process" | "ev_add_timer" | "ev_wait" | "ev_wait_until" | "ev_refresh" | "ev_read" | "ev_read_into" | "ev_proc_read_into" | "ev_write" | "ev_shutdown_write" | "ev_accept" | "ev_proc_read" | "ev_proc_write" | "ev_proc_close_stdin" | "ev_proc_wait" | "ev_proc_wait_for" | "ev_proc_write_for" | "ev_remove"
        ) {
            // a fresh box, or the very same box pointer of a consuming update
            let r = self.g6_call(&sym, "ptr", &args)?;
            let rv = V { layout: "i64", rng: None, k: Kind::Coll, a: r, b: "None".to_string(), ty: e.ty.clone(), p: None, mv: None, c: None };
            return self.temp_arr(rv, owned);
        }
        if n == "set_insert" && self.m.foreign_requires {
            // LG-SET-1: the i64 set adapter returns -1 when `k in s || len(s) < 2^40` fails; the failure takes the
            // shared cleanup path here instead of exiting inside the shim.
            let r = self.g6_call(&sym, "i64", &args)?;
            let ok = self.op(format!("icmp ne i64 {r}, -1"))?;
            self.string_guard(&ok, "set_insert", "k in s || len(s) < 2^40")?;
            let c = self.op(format!("icmp ne i64 {r}, 0"))?;
            return Ok(V::new(Kind::I1, c));
        }
        if matches!(
            n,
            "vec_get" | "set_insert" | "set_contains" | "set_remove" | "map_contains" | "file_close" | "file_ok" | "file_readable" | "file_writable" | "file_size" | "file_byte"
                | "proc_pid" | "proc_alive" | "proc_group_gone" | "proc_signal_raw"
                | "proc_args_len" | "proc_ok" | "proc_error" | "proc_stdin_open" | "proc_eof" | "proc_size" | "proc_byte"
                | "net_ok" | "net_error" | "net_write_open" | "net_eof" | "net_size" | "net_byte"
                | "net_listener_ok" | "net_listener_error" | "net_listener_port" | "ev_ok" | "ev_error" | "ev_cap" | "ev_count" | "ev_last" | "ev_kind" | "ev_eof" | "ev_write_open" | "ev_event_slot" | "ev_event_kind" | "ev_size" | "ev_byte" | "ev_exit" | "ev_now_ms"
        ) {
            let r = self.g6_call(&sym, "i64", &args)?;
            if e.ty.as_deref() == Some("bool") {
                let c = self.op(format!("icmp ne i64 {}, 0", r))?;
                return Ok(V::new(Kind::I1, c));
            }
            return Ok(V::new(Kind::I64, r));
        }
        if matches!(n, "map_get" | "proc_signal") {
            let tag = self.g6_out("i64");
            let elem = if n == "proc_signal" { "bool".to_string() }
                else { low.get(1).ok_or_else(|| g6_diag_err(e.line, e.col))?.to_key() };
            let scalar = g6_scalar(&elem);
            let storage = if scalar { "i64".into() } else { lty(&elem) };
            let val = self.g6_out(&storage);
            if !scalar {
                // On a miss the shim only writes the outer tag.
                self.ins(format!("store {storage} zeroinitializer, ptr {val}"))?;
            }
            args.push(("ptr".into(), tag.clone()));
            args.push(("ptr".into(), val.clone()));
            self.g6_call(&sym, "void", &args)?;
            let t = self.op(format!("load i64, ptr {}", tag))?;
            let x = self.op(format!("load {storage}, ptr {val}"))?;
            let t1 = self.op(format!("icmp ne i64 {}, 0", t))?;
            if e.ty.as_deref() == Some("option") {
                return Ok(V::with_b(Kind::Opt, t1, x));
            }
            let x1 = if !scalar {
                x
            } else if elem == "f64" {
                self.op(format!("bitcast i64 {} to double", x))? // R-6z1-9 Option<f64>: { i1, double }
            } else {
                self.op(format!("icmp ne i64 {}, 0", x))?
            };
            let ety = need_ty(&e.ty)?.to_string();
            let payload = g_arg(&ety);
            let a0 = self.insert_sum_tag(&ety, false, "zeroinitializer", &t1)?;
            let x1 = self.unpack(&x1, payload, false)?;
            let a1 = self.put(&a0, &ety, 1, &x1, payload, false)?;
            return Ok(V::agg(a1, &ety));
        }
        if matches!(n, "proc_wait" | "proc_kill" | "net_close" | "net_listener_close" | "ev_close") {
            // G10 proc / net A3: consume the box; (tag 1 = Ok, value) -> Result<i64>
            let tag = self.g6_out("i64");
            let val = self.g6_out("i64");
            let mut a2 = args.clone();
            a2.push(("ptr".to_string(), tag.clone()));
            a2.push(("ptr".to_string(), val.clone()));
            self.g6_call(&sym, "void", &a2)?;
            let t = self.op(format!("load i64, ptr {}", tag))?;
            let x = self.op(format!("load i64, ptr {}", val))?;
            let t1 = self.op(format!("icmp ne i64 {}, 0", t))?;
            return Ok(V::with_b(Kind::Opt, t1, x));
        }
        if matches!(n, "proc_run" | "proc_start_id" | "proc_start_marker") {
            self.m.g6_v2 = true;
            let data = self.g6_out("ptr");
            let len = self.g6_out("i64");
            args.push(("ptr".into(), data.clone()));
            args.push(("ptr".into(), len.clone()));
            let err = self.g6_call(&sym, "i64", &args)?;
            let ptr = self.op(format!("load ptr, ptr {data}"))?;
            let size = self.op(format!("load i64, ptr {len}"))?;
            let ok = self.op(format!("icmp eq i64 {err}, 0"))?;
            let ty = need_ty(&e.ty)?;
            let value = self.string_value(&ptr, &size, &size, true)?;
            let tag = self.insert_sum_tag(ty, false, "zeroinitializer", &ok)?;
            let result = self.put(&tag, ty, 1, &value, "string", false)?;
            let result = self.put(&result, ty, 2, &V::new(Kind::I64, err), "i64", false)?;
            return self.fresh(V::agg(result, ty), owned);
        }
        if n == "proc_bytes" || n == "net_bytes" || n == "ev_bytes" {
            // G10 proc / net A3: a borrowed view of the public buffer, copied at once into a fresh [u8]
            self.m.g6_v2 = true;
            let d = self.g6_out("ptr");
            let l = self.g6_out("i64");
            let mut a2 = args.clone();
            a2.push(("ptr".to_string(), d.clone()));
            a2.push(("ptr".to_string(), l.clone()));
            self.g6_call(&sym, "void", &a2)?;
            let dp = self.op(format!("load ptr, ptr {}", d))?;
            let ln = self.op(format!("load i64, ptr {}", l))?;
            let p = self.op(format!("call ptr @pruv_copy_v2(ptr {}, i64 {}, i64 1, i64 1)", dp, ln))?;
            let mut rv = V::with_b(Kind::Arr, p, ln);
            rv.ty = Some(ARRAY_U8.to_string());
            return self.temp_arr(rv, owned);
        }
        Err(format!("llvmgen: unsupported catalog operation {}", n))
    }

    fn trusted_arg(&mut self, ty: &str, v: &V) -> R<Vec<(String, String)>> {
        if ty == "f64" {
            return Ok(vec![("double".into(), v.a.clone())]);
        }
        if crate::intwidth::is_narrow(ty) {
            let attr = crate::abi::integer_extension(self.m.target, ty);
            return Ok(vec![(format!("{} {attr}", lty(ty)).trim_end().to_string(), v.a.clone())]);
        }
        if crate::gtype::is_tuple_name(ty) {
            let slot = self.g6_out(&format!("[{} x i64]", words(self.tt, ty)?));
            let mut w = crate::abi::Words::new(self.tt);
            w.n = self.nt;
            w.ser(ty, &v.a, &slot, 0, None)?;
            self.nt = w.n;
            for line in w.lines { self.ins(line)?; }
            return Ok(vec![("ptr".into(), slot)]);
        }
        self.g6_arg(v)
    }

    /// one trusted-call argument; every trusted call path (plain, unboxed String result) goes through here
    fn trusted_call_arg(&mut self, x: &Expr, ty: &str) -> R<Vec<(String, String)>> {
        if let Expr::InoutArg(arg) = x {
            return Ok(vec![("ptr".into(), self.inout_place_ptr(&arg.expr)?)]);
        }
        let v = self.ev(x, false)?;
        if ty == STR && matches!(expr_ty(x).as_deref(), Some("string" | "boxed_str")) {
            // LG1 G2 (R-6d-3): a String place lent to a `str` parameter passes its { data, len }, no copy
            if v.k != Kind::Agg {
                return Err("llvmgen: internal error: a boxed String argument of a str parameter".to_string());
            }
            let (data, len) = self.string_bytes(v)?;
            return Ok(vec![("ptr".into(), data), ("i64".into(), len)]);
        }
        self.trusted_arg(ty, &v)
    }

    fn trusted_call(&mut self, f: &Function, e: &Call, owned: bool) -> R<V> {
        let mut args: Vec<(String, String)> = Vec::new();
        for (x, p) in e.args.iter().zip(&f.params) {
            args.extend(self.trusted_call_arg(x, &p.ty)?);
        }
        let sym = crate::foreign_shim::adapter_sym(&f.name);
        if crate::foreign::host_view(f) {
            // P12i (R-6p-19): a borrowed str { data, len } into host-owned bytes; it owns nothing and is never
            // freed. The checker ends it before the next non-view io call, on every backend.
            let dp = self.g6_out("ptr");
            let lp = self.g6_out("i64");
            args.push(("ptr".into(), dp.clone()));
            args.push(("ptr".into(), lp.clone()));
            self.g6_call(&sym, "void", &args)?;
            let d = self.op(format!("load ptr, ptr {dp}"))?;
            let l = self.op(format!("load i64, ptr {lp}"))?;
            let mut rv = V::with_b(Kind::Arr, d, l);
            rv.ty = Some(STR.to_string());
            return Ok(rv);
        }
        if f.ret == "f64" {
            let r = self.g6_call(&sym, "double", &args)?;
            return Ok(V::new(Kind::F64, r));
        }
        if crate::intwidth::is_narrow(&f.ret) {
            let ret = format!("{} {}", crate::abi::integer_extension(self.m.target, &f.ret), lty(&f.ret));
            let r = self.g6_call(&sym, ret.trim_start(), &args)?;
            return Ok(V::new(vkind(&f.ret), r));
        }
        // SD-LANG-37 R-6z1-7e: an Option / Result of i64 comes back as words (tag, payload); the
        // value is the (i1 tag, i64 payload) pair the untyped Option / Result uses on this backend
        if matches!(f.ret.as_str(), "option" | "result") {
            let n = words(self.tt, &f.ret)?;
            let slot = self.g6_out(&format!("[{n} x i64]"));
            args.push(("ptr".into(), slot.clone()));
            self.g6_call(&sym, "void", &args)?;
            let w0 = self.op(format!("load i64, ptr {slot}"))?;
            let p1 = self.op(format!("getelementptr i64, ptr {slot}, i64 1"))?;
            let w1 = self.op(format!("load i64, ptr {p1}"))?;
            let tag = self.op(format!("icmp ne i64 {w0}, 0"))?;
            return Ok(V::with_b(Kind::Opt, tag, w1));
        }
        // a typed scalar Option / Result is a G3 aggregate here: decoded from the words like a tuple
        if crate::gtype::is_tuple_name(&f.ret) || crate::foreign::scalar_opt_result(&crate::gtype::GType::from_key(&f.ret)) {
            let slot = self.g6_out(&format!("[{} x i64]", words(self.tt, &f.ret)?));
            args.push(("ptr".into(), slot.clone()));
            self.g6_call(&sym, "void", &args)?;
            let mut w = crate::abi::Words::new(self.tt);
            w.n = self.nt;
            let r = w.de(&f.ret, &slot, 0, None, false)?;
            self.nt = w.n;
            for line in w.lines { self.ins(line)?; }
            return Ok(V::agg(r, &f.ret));
        }
        if crate::gtype::key_is_owned_descriptor(&f.ret) {
            let p = self.new_out(&f.ret);
            args.push(("ptr".into(), p.clone()));
            self.g6_call(&sym, "void", &args)?;
            let header = self.op(format!("load {ARR}, ptr {p}"))?;
            return self.fresh(V::agg_p(header, &f.ret, p), owned);
        }
        if is_collection(&f.ret) {
            // G6b: a fresh boxed result; a temporary unless the caller takes it
            let r = self.g6_call(&sym, "ptr", &args)?;
            let rv = V { layout: "i64", rng: None, k: Kind::Coll, a: r, b: "None".to_string(), ty: Some(f.ret.clone()), p: None, mv: None, c: None };
            return self.temp_arr(rv, owned);
        }
        if f.ret == "unit" {
            self.g6_call(&sym, "void", &args)?;
            return Ok(V::unit());
        }
        let r = self.g6_call(&sym, "i64", &args)?;
        if f.ret == "bool" {
            let c = self.op(format!("icmp ne i64 {}, 0", r))?;
            return Ok(V::new(Kind::I1, c));
        }
        Ok(V::new(Kind::I64, r))
    }

    // ---------- contract (requires) evaluation, i128 ----------
    pub fn bind_contract_params(&mut self) -> R<()> {
        self.place("start");
        let f = self.f;
        self.cparams = f.params.iter().map(|p| p.name.clone()).collect();
        for (i, p) in f.params.iter().enumerate() {
            let n = mangle(&p.name);
            if fixed_key(&p.ty).is_some() {
                self.cenv.insert(p.name.clone(), V::agg(format!("%p.{n}"), &p.ty)); // P7-1: the array's address
            } else if p.mode_pos.is_some() && is_array_name(&p.ty) && self.m.resize_params.contains(&(f.name.clone(), i)) {
                let slot = self.array_slot(format!("%p.{n}"), &p.ty)?;
                let v = self.load(&slot)?;
                self.cenv.insert(p.name.clone(), v);
            } else if p.mode_pos.is_some() && (matches!(p.ty.as_str(), "bool" | "f64") || crate::intwidth::of(&p.ty).is_some()) {
                let v = self.load(&V::new(vkind(&p.ty), format!("%p.{n}")))?;
                self.cenv.insert(p.name.clone(), v);
            } else if is_arr_name(&p.ty) {
                let mut av = V::with_b(Kind::Arr, format!("%p.{}.a", n), format!("%p.{}.n", n));
                av.layout = self.m.storage.layout_of(p);
                av.rng = self.m.storage.range_of(p);
                if let Some(t) = elem_ty(&p.ty) {
                    av.ty = Some(t); // G2 A5
                }
                self.cenv.insert(p.name.clone(), av);
            } else if p.ty == "bool" {
                self.cenv.insert(p.name.clone(), V::new(Kind::I1, format!("%p.{}", n)));
            } else if p.ty == "f64" || crate::intwidth::of(&p.ty).is_some() {
                let param = V::new(vkind(&p.ty), format!("%p.{n}"));
                self.cenv.insert(p.name.clone(), param);
            } else if is_collection(&p.ty) {
                // G6 A3: only len(c) is evaluable in a requires on LLVM
                self.cenv.insert(
                    p.name.clone(),
                    V { layout: "i64", rng: None, k: Kind::Coll, a: format!("%p.{}.h", n), b: "None".to_string(), ty: Some(p.ty.clone()), p: None, mv: None, c: None },
                );
            } else if !p.take && self.record_option(&p.ty) {
                // Tag and payload selectors use cx directly. Keep refusing
                // plain operands without a contract mirror.
            } else if p.take && self.record_option(&p.ty) {
                // Contract selectors read the native Option layout through cx.
                self.cenv.insert(p.name.clone(), V::agg(format!("%p.{n}"), &p.ty));
            } else if self.is_ext(&p.ty) {
                // G9 A3: no i128 mirror; contracts read the REAL storage lazily (see cx)
                self.cenv.insert(
                    p.name.clone(),
                    V { layout: "i64", rng: None, k: Kind::Ref, a: format!("%p.{}", n), b: "None".to_string(), ty: Some(p.ty.clone()), p: None, mv: None, c: None },
                );
            } else if is_agg(&p.ty) {
                let param = format!("%p.{}", n);
                let v = if p.mode_pos.is_some() {
                    self.load(&V::agg(param, &p.ty))?
                } else {
                    V::agg(param, &p.ty)
                };
                let c = self.to_c(&v, &p.ty)?;
                self.cenv.insert(p.name.clone(), c);
            } else {
                let t = self.op(format!("extractvalue {} %p.{}, 0", OPT, n))?;
                let v = self.op(format!("extractvalue {} %p.{}, 1", OPT, n))?;
                let w = self.op(format!("sext i64 {} to i128", v))?;
                self.cenv.insert(p.name.clone(), V::with_b(Kind::Opt, t, w));
            }
        }
        Ok(())
    }

    // ---------- G9 A3: contract operands over REAL values ----------
    fn read_enum_tag(&mut self, ty: &str, ptr: &str) -> R<String> {
        let width = enum_tag_type(self.tt, ty, false);
        let tag = self.op(format!("load {width}, ptr {ptr}"))?;
        if width == "i8" { self.op(format!("zext i8 {tag} to i64")) } else { Ok(tag) }
    }

    fn tag_ptr(&mut self, ty: &str, p: &str) -> R<String> {
        self.op(format!("getelementptr inbounds {}, ptr {}, i32 0, i32 0", lty(ty), p))
    }

    /// Pointer to the REAL (code form) storage of a contract operand of nominal or buffer type. Nothing is converted
    /// eagerly, so an inactive variant or a skipped operand is never inspected. Supported (same set as the Rust
    /// backend): a parameter, a field path, variant_field (partial: pruv_panic_undefined when the variant is not active;
    /// the tag is checked before the payload address is formed) and nullary constructors.
    fn cx(&mut self, e: &Expr) -> R<String> {
        let tt = self.tt;
        match e {
            Expr::Var(x) => {
                if !self.cparams.contains(&x.name) {
                    return Err(g9_diag_err(x.line, x.col, &format!("the variable {} as an aggregate operand", x.name)));
                }
                let n = mangle(&x.name);
                if x.ty.as_deref().is_some_and(native_deque) || self.is_ext_opt(&x.ty) || self.f.params.iter().any(|p| p.name == x.name && p.mode_pos.is_some() && is_agg(&p.ty)) {
                    return Ok(format!("%p.{}", n));
                }
                // a non-extended parameter is an SSA value
                let ty = need_ty(&x.ty)?.to_string();
                self.spill(&V::agg(format!("%p.{}", n), &ty))
            }
            // Contract constructors borrow the descriptor for the duration of the check.
            Expr::Ctor(c) if c.ty.as_deref().is_some_and(owns_positive) => {
                let ty = need_ty(&c.ty)?;
                let mut raw = "zeroinitializer".to_string();
                if let Some(arg) = c.arg.as_deref() {
                    let pos = c.name != "Err";
                    let (idx, payload) = if pos { (1, g_arg(ty)) } else { (2, g_error(ty)) };
                    let v = if self.is_ext(payload) {
                        let p = self.cx(arg)?;
                        self.load(&V::agg(p, payload))?
                    } else {
                        // a value error (i64, bool, value enum / struct) is stored in its native (code form) layout
                        if payload == "i64" || !pos { self.g9_real(arg, Some(payload))? } else { self.cev(arg)? }
                    };
                    if pos { raw = self.insert_sum_tag(ty, false, &raw, "true")?; }
                    raw = self.put(&raw, ty, idx, &v, payload, false)?;
                }
                self.spill(&V::agg(raw, ty))
            }
            Expr::Call(c) if matches!(c.name.as_str(), "some_val" | "ok_val" | "err_val") && self.is_ext_opt(expr_ty(e)) => {
                let value = self.cev(e)?;
                self.spill(&value)
            }
            Expr::Index(x) if expr_ty(&x.array).as_deref() == Some("boxed_str") => {
                let (data, len) = self.ctext(&x.array)?;
                let index = self.cev(&x.index)?;
                let n = self.op(format!("zext i64 {len} to i128"))?;
                let ok = self.op(format!("icmp ult i128 {}, {n}", index.a))?;
                self.guard(&ok, Fail::Panic1("pruv_panic_undefined", "array index out of range".into()), false)?;
                let i = self.op(format!("trunc i128 {} to i64", index.a))?;
                self.op(format!("getelementptr inbounds i8, ptr {data}, i64 {i}"))
            }
            // LMAPM-G1: a Vec<record> element is addressed in place too (`v[i].x` in a runtime requires)
            Expr::Index(x) if expr_ty(&x.array).as_deref().is_some_and(|ty| native_deque(ty) || ty == "vec<f64>" || crate::gtype::key_is_owned_descriptor(ty)
                || native_vec_elem(ty).is_some_and(|e| crate::emit_common::is_user_key(e) || scalar_option_elem(e) || nested_row_elem(e).is_some())) => {
                let ty = need_ty(expr_ty(&x.array))?;
                let elem = native_vec_elem(ty).ok_or_else(|| IDX_ERR.to_string())?;
                let ptr = self.cx(&x.array)?;
                let deque = native_deque(ty);
                let header = native_vec_header(deque);
                let value = self.op(format!("load {header}, ptr {ptr}"))?;
                let vec = NativeVec::unpack(self, &value, deque)?;
                let index = self.cev(&x.index)?;
                let len = self.op(format!("zext i64 {} to i128", vec.len))?;
                let ok = self.op(format!("icmp ult i128 {}, {len}", index.a))?;
                // GAPFIX14B-C1: a String byte read says "array" as rs/rust's pruv_cidx_str does
                let what = if ty == "string" { "array index out of range" } else { "vector index out of range" };
                self.guard(&ok, Fail::Panic1("pruv_panic_undefined", what.into()), false)?;
                let i = self.op(format!("trunc i128 {} to i64", index.a))?;
                vec.slot(self, &if elem == "u8" { "i8".into() } else { lty(elem) }, &i)
            }
            Expr::FieldAccess(x) => {
                let bty = need_ty(expr_ty(&x.base))?.to_string();
                let bp = self.cx(&x.base)?;
                let i = t_field_index(tt, &bty, &x.field, None)?;
                let g = self.op(format!("getelementptr inbounds {}, ptr {}, i32 0, i32 {}", lty(&bty), bp, i))?;
                if self.fb(&bty, None, &x.field) {
                    return self.op(format!("load ptr, ptr {}", g));
                }
                Ok(g)
            }
            Expr::VariantField(x) => {
                let ety = x.enum_name.clone();
                let bp = self.cx(&x.value)?;
                let k = t_variant_index(tt, &ety, &x.variant)?;
                let tp = self.tag_ptr(&ety, &bp)?;
                let tag = self.read_enum_tag(&ety, &tp)?;
                let ok = self.op(format!("icmp eq i64 {}, {}", tag, k))?;
                self.guard(
                    &ok,
                    Fail::Panic1(
                        "pruv_panic_undefined",
                        format!(
                            "variant_field expected {}::{}.{}",
                            crate::emit_common::src_name(&x.enum_name),
                            x.variant,
                            x.field
                        ),
                    ),
                    false,
                )?;
                let i = t_field_index(tt, &ety, &x.field, Some(&x.variant))?;
                let g = g9_field_gep(self, &ety, &bp, Some(&x.variant), i)?;
                if self.fb(&ety, Some(&x.variant), &x.field) {
                    return self.op(format!("load ptr, ptr {}", g));
                }
                Ok(g)
            }
            Expr::EnumCtor(x) if x.args.is_empty() => {
                let ety = x.enum_name.clone();
                let k = t_variant_index(tt, &ety, &x.variant)?;
                let v = self.op(format!("insertvalue {} zeroinitializer, {} {}, 0", st(&ety, false), enum_tag_type(tt, &ety, false), k))?;
                self.spill(&V::agg(v, &ety))
            }
            Expr::StructLit(x) if x.fields.is_empty() => self.spill(&V::agg("zeroinitializer", &x.name)),
            Expr::EnumCtor(_) | Expr::StructLit(_) => {
                // A constructor with payload is a REAL temporary of the type (code form) in entry-block storage. An
                // extended one owns heap parts: it is dropped when the enclosing evaluation region ends (cregion).
                let v = self.g9_real(e, None)?;
                let ty = need_ty(&v.ty)?.to_string();
                let base = format!("%ct{}", self.nslot);
                self.nslot += 1;
                self.allocas.push(format!("{} = alloca {}", base, lty(&ty)));
                self.ins(format!("store {} {}, ptr {}", lty(&ty), v.a, base))?;
                if self.is_ext(&ty) {
                    self.cregions.last_mut().ok_or_else(|| IDX_ERR.to_string())?.push((ty, base.clone()));
                }
                Ok(base)
            }
            _ => Err(g9_diag_err(e.line(), e.col(), "this expression as an aggregate operand")),
        }
    }

    /// Runs f (a contract evaluation) and then drops the extended constructor temporaries it created, newest first.
    /// A region is a requires clause, a short-circuit right side or a quantifier body iteration: every temporary of a
    /// region is built on the straight-line path that reaches its end.
    fn cregion(&mut self, f: &dyn Fn(&mut FnGen<'a>) -> R<V>) -> R<V> {
        self.cregions.push(Vec::new());
        let r = f(self)?;
        let ts = self.cregions.pop().ok_or_else(|| "pop from empty list".to_string())?;
        for (ty, p) in ts.iter().rev() {
            self.ins(format!("call void @pruv_drop__{}(ptr {})", ty, p))?;
        }
        Ok(r)
    }

    /// V (code form, OWNED) of the REAL value of the contract expression e of declared type ty (default: its own type).
    /// Constructors are built field by field in declaration order; an i64 comes from the i128 contract value through a
    /// checked narrowing; a named value / part is charged its weight and then deep-copied; a buffer is charged its
    /// length and then copied. Same order of effects and messages as the Rust backend.
    fn g9_real(&mut self, e: &Expr, ty: Option<&str>) -> R<V> {
        let tt = self.tt;
        match e {
            Expr::StructLit(x) => {
                let sty = x.name.as_str();
                let mut inits: HashMap<&str, &Expr> = HashMap::new();
                for f in &x.fields {
                    inits.insert(f.name.as_str(), &f.value);
                }
                let mut acc = "zeroinitializer".to_string();
                for (i, fd) in t_fields(tt, sty, None)?.iter().enumerate() {
                    let init = inits.get(fd.name.as_str()).copied().ok_or_else(|| format!("'{}'", fd.name))?;
                    // R-6g9-2: a `ref` field borrows the contract buffer (Rust `&x`): no charge, no copy, nothing to free
                    let v = if fd.borrowed { self.cev(init)? } else { self.g9_real(init, Some(&fd.ty))? };
                    acc = self.putf(&acc, sty, i, &v, fd, None, false)?;
                }
                return Ok(V::agg(acc, sty));
            }
            Expr::EnumCtor(x) => {
                let ety = x.enum_name.as_str();
                let tag = t_variant_index(tt, ety, &x.variant)?;
                let variant = (!x.args.is_empty()).then_some(x.variant.as_str());
                let t = variant_type(tt, ety, variant, false);
                let mut acc = self.op(format!("insertvalue {} zeroinitializer, {} {}, 0", t, enum_tag_type(tt, ety, false), tag))?;
                for (i, (a, fd)) in x.args.iter().zip(t_fields(tt, ety, Some(&x.variant))?.iter()).enumerate() {
                    let v = self.g9_real(a, Some(&fd.ty))?;
                    acc = self.putf(&acc, ety, i, &v, fd, Some(&x.variant), false)?;
                }
                return self.finish_enum(acc, ety, variant, false);
            }
            _ => {}
        }
        let t: Option<String> = match ty {
            Some(t) => Some(t.to_string()),
            None => expr_ty(e).clone(),
        };
        if let Expr::Ctor(x) = e {
            let px: String = match t.as_deref() {
                Some(t) if is_gopt(t) => g_arg(t).to_string(),
                _ => "i64".to_string(),
            };
            if let Some(gt) = t.as_deref().filter(|s| is_gopt(s)) {
                if x.name == "None" {
                    return Ok(V::agg("zeroinitializer", gt));
                }
                if x.arg.is_none() && x.name == "Ok" {
                    // LB8 R-6g7-1: Ok(())
                    let r = self.insert_sum_tag(gt, false, "zeroinitializer", "true")?;
                    return Ok(V::agg(r, gt));
                }
                let a = x.arg.as_ref().ok_or_else(|| "llvmgen: constructor without argument".to_string())?;
                if x.name == "Some" || x.name == "Ok" {
                    let xv = self.g9_real(a, Some(&px))?;
                    let acc = self.insert_sum_tag(gt, false, "zeroinitializer", "true")?;
                    let r = self.put(&acc, gt, 1, &xv, &px, false)?;
                    return Ok(V::agg(r, gt));
                }
                let et = g_error(gt);
                let xv = self.g9_real(a, Some(et))?;
                let r = self.put("zeroinitializer", gt, 2, &xv, et, false)?;
                return Ok(V::agg(r, gt));
            }
            if x.name == "None" {
                return Ok(V::with_b(Kind::Opt, "false", "0"));
            }
            let a = x.arg.as_ref().ok_or_else(|| "llvmgen: constructor without argument".to_string())?;
            let xv = self.g9_real(a, Some(if x.name == "Err" { "i64" } else { px.as_str() }))?;
            return Ok(V::with_b(Kind::Opt, if x.name == "Some" || x.name == "Ok" { "true" } else { "false" }, xv.a));
        }
        if let Some(width) = crate::intwidth::of(t.as_deref().unwrap_or("i64")) {
            let x = self.cev(e)?;
            let ty = width.llvm();
            let tr = self.op(format!("trunc i128 {} to {ty}", x.a))?;
            let op = if width.signed { "sext" } else { "zext" };
            let back = self.op(format!("{op} {ty} {tr} to i128"))?;
            let ok = self.op(format!("icmp eq i128 {}, {}", back, x.a))?;
            self.guard(&ok, Fail::Panic1("pruv_panic_undefined", format!("constructor field out of {} range", width.name)), false)?;
            return Ok(V::new(vkind(width.name), tr));
        }
        let t = need_ty(&t)?.to_string();
        if t == "f64" { return self.cev(e); }
        if t == "bool" {
            let x = self.cev(e)?;
            return Ok(V::new(Kind::I1, x.a));
        }
        if matches!(e, Expr::Var(_) | Expr::FieldAccess(_) | Expr::VariantField(_))
            && (crate::emit_common::is_user_key(&t) || t == "option" || t == "result" || is_gopt(&t))
        {
            if crate::emit_common::is_user_key(&t) && self.tt.holds_buffer(&t) {
                return Err(g9_diag_err(e.line(), e.col(), "a copy of a value holding an array or str"));
            }
            let p = self.cx(e)?;
            self.g9_charge_weight(&t, &p)?;
            if self.is_ext(&t) || self.record_option(&t) {
                return self.clone_val(&V::agg_p("None", &t, p));
            }
            let x = self.op(format!("load {}, ptr {}", lty(&t), p))?;
            return self.unpack(&x, &t, false);
        }
        // P7-1 B: a fixed-length array field is copied from its storage at code width (it adds nothing to the size)
        if fixed_key(&t).is_some() {
            let p = match e {
                Expr::Var(_) => self.fixed_ptr(e)?,
                Expr::FieldAccess(_) | Expr::VariantField(_) => self.cx(e)?,
                _ => return Err(g9_diag_err(e.line(), e.col(), "this expression as a constructor field of an aggregate operand")),
            };
            return Ok(V::agg(p, &t));
        }
        if is_arr_name(&t) {
            let a = self.cev(e)?;
            self.spend_n(&a.b)?;
            let np = if let Some(size) = declared_buffer_size(&elem_ty(&t)) {
                self.op(format!("call ptr @pruv_copy_v2(ptr {}, i64 {}, i64 {size}, i64 {size})", a.a, a.b))?
            } else {
                self.op(format!("call ptr @pruv_copy(ptr {}, i64 {})", a.a, a.b))?
            };
            let mut r = V::with_b(Kind::Arr, np, a.b.clone());
            r.ty = elem_ty(&t);
            return Ok(r);
        }
        Err(g9_diag_err(e.line(), e.col(), "this expression as a constructor field of an aggregate operand"))
    }

    /// e reads a part of a REAL (extended) value through its storage (cx): a variant_field of an extended value, or a
    /// field path below one.
    fn g9_real_path(&self, e: &Expr) -> bool {
        match e {
            Expr::VariantField(x) => self.is_ext_opt(expr_ty(&x.value)) || self.g9_real_path(&x.value),
            Expr::FieldAccess(x) => self.is_ext_opt(expr_ty(&x.base)) || self.g9_real_path(&x.base),
            Expr::Index(x) => expr_ty(&x.array).as_deref().is_some_and(native_deque),
            _ => false,
        }
    }

    /// Charges the contract budget the weight of the value of type t stored at p (one unit per nominal node); a type
    /// without nominal parts costs nothing.
    fn g9_charge_weight(&mut self, t: &str, p: &str) -> R<()> {
        for n in g9_nominals_in(t) {
            self.m.need_size.insert(n);
        }
        let bud = self.budget.clone().ok_or_else(|| "'FnGen' object has no attribute 'budget'".to_string())?;
        g9_weight(self, t, p, &bud)?;
        Ok(())
    }

    /// LGCF-L1/L2: the (data, len) bytes of a contract text: a Vec<String> element read in place (index checked as in
    /// rs/rust), an owned String, or a str view (parameter, literal).
    fn ctext(&mut self, e: &Expr) -> R<(String, String)> {
        if let Expr::Index(x) = e {
            if matches!(expr_ty(&x.array).as_deref(), Some("vec<string>" | "vec<boxed_str>")) {
                let ptr = self.cx(&x.array)?;
                let h = self.op(format!("load {ARR}, ptr {ptr}"))?;
                let vec = NativeVec::unpack(self, &h, false)?;
                let i = self.cev(&x.index)?;
                let ln = self.op(format!("zext i64 {} to i128", vec.len))?;
                let ok = self.op(format!("icmp ult i128 {}, {ln}", i.a))?;
                self.guard(&ok, Fail::Panic1("pruv_panic_undefined", "vector index out of range".to_string()), false)?;
                let ii = self.op(format!("trunc i128 {} to i64", i.a))?;
                let p = vec.slot(self, &lty(native_vec_elem(need_ty(expr_ty(&x.array))?).unwrap()), &ii)?;
                let data = self.op(format!("load ptr, ptr {p}"))?;
                let lp = self.op(format!("getelementptr inbounds {VIEW}, ptr {p}, i32 0, i32 1"))?;
                let len = self.op(format!("load i64, ptr {lp}"))?;
                return Ok((data, len));
            }
        }
        if expr_ty(e).as_deref() == Some("boxed_str") {
            let ptr = self.cx(e)?;
            return g9_pair(self, &ptr);
        }
        if expr_ty(e).as_deref() == Some("string") {
            let ptr = self.cx(e)?;
            let h = self.op(format!("load {ARR}, ptr {ptr}"))?;
            let vec = NativeVec::unpack(self, &h, false)?;
            return Ok((vec.data, vec.len));
        }
        let v = self.cev(e)?;
        if v.k != Kind::Arr {
            return Err(format!("llvmgen: unsupported expression in requires: {:?}", e));
        }
        Ok((v.a, v.b))
    }

    /// Value of a field path / variant_field whose root is an extended value: a buffer (arr), an extended value (ref)
    /// or a scalar-like value converted to its contract form.
    fn cload(&mut self, e: &Expr) -> R<V> {
        let p = self.cx(e)?;
        let t = need_ty(expr_ty(e))?.to_string();
        if is_arr_name(&t) {
            let (p0, p1) = g9_pair(self, &p)?;
            let mut v = V::with_b(Kind::Arr, p0, p1);
            v.ty = elem_ty(&t);
            return Ok(v);
        }
        if is_collection(&t) {
            let handle = self.op(format!("load ptr, ptr {p}"))?;
            return self.unpack(&handle, &t, false);
        }
        if self.is_ext(&t) {
            return Ok(V { layout: "i64", rng: None, k: Kind::Ref, a: p, b: "None".to_string(), ty: Some(t), p: None, mv: None, c: None });
        }
        // a whole nominal value is converted whole: charge its weight to the budget first
        self.g9_charge_weight(&t, &p)?;
        let x = self.op(format!("load {}, ptr {}", st(&t, false), p))?;
        let u = self.unpack(&x, &t, false)?;
        self.to_c(&u, &t)
    }

    fn entry_cmp(&mut self, x: &Binary) -> R<Option<String>> {
        use crate::codegen::{entry_cmp, EntryLeaf, EntryOperand};
        if let Some((base, _, w, n, reverse)) = crate::codegen::entry_field_cmp(x) {
            if self.cparams.contains(base) && self.cenv.get(base).is_some_and(|v| matches!(v.k, Kind::Agg | Kind::Ref)) {
                let ptr = self.cx(if reverse { &x.right } else { &x.left })?;
                let ty = w.llvm();
                let field = self.op(format!("load {ty}, ptr {ptr}"))?;
                let pred = cmp_name(&x.op, true)?;
                let args = if reverse { format!("{n}, {field}") } else { format!("{field}, {n}") };
                return self.op(format!("icmp {pred} {ty} {args}")).map(Some);
            }
        }
        // Quantifiers replace the binding with an i128 even if a parameter has the same name.
        let Some(plan) = entry_cmp(x, |n| self.cenv.get(n).is_some_and(|v| matches!(v.k, Kind::I64 | Kind::Narrow(_) | Kind::Arr))) else {
            return Ok(None);
        };
        fn leaf(g: &mut FnGen, v: EntryLeaf) -> R<String> {
            match v {
                EntryLeaf::Lit(n) => Ok(n.to_string()),
                EntryLeaf::Len(n) => Ok(g.cenv[n].b.clone()),
                EntryLeaf::Param(n, w) => {
                    let value = g.cenv[n].a.clone();
                    if w.bits == 64 { return Ok(value); }
                    let ext = if w.signed { "sext" } else { "zext" };
                    g.op(format!("{ext} {} {value} to i64", w.llvm()))
                }
            }
        }
        let mut overflow = None;
        let mut operand = |v: EntryOperand| -> R<String> {
            let mut value = leaf(self, v.first)?;
            for (add, rhs, check) in v.steps {
                let rhs = leaf(self, rhs)?;
                let op = if add { "add" } else { "sub" };
                let next = self.op(format!("{op} i64 {value}, {rhs}"))?;
                if check {
                    let flag = if add { self.op(format!("icmp ult i64 {next}, {value}"))? }
                               else { self.op(format!("icmp ult i64 {value}, {rhs}"))? };
                    overflow = Some(match overflow.take() {
                        None => flag,
                        Some(prev) => self.op(format!("or i1 {prev}, {flag}"))?,
                    });
                }
                value = next;
            }
            Ok(value)
        };
        let l = operand(plan.left)?;
        let r = operand(plan.right)?;
        let pred = cmp_name(&x.op, plan.signed)?;
        let cmp = self.op(format!("icmp {pred} i64 {l}, {r}"))?;
        Ok(Some(match (overflow, plan.on_overflow) {
            (Some(flag), Some(result)) => self.op(format!("select i1 {flag}, i1 {result}, i1 {cmp}"))?,
            _ => cmp,
        }))
    }

    pub fn cev(&mut self, e: &Expr) -> R<V> {
        let und = |msg: String| Fail::Panic1("pruv_panic_undefined", msg);
        let tt = self.tt;
        match e {
            Expr::Spent(_) => Err("cost_unavailable: Stage 5 cost verification is not implemented yet".into()),
            Expr::IntLit(x) if x.ty.as_deref() == Some("f64") => {
                let bits = x.value.parse::<f64>().map_err(|e| e.to_string())?.to_bits();
                Ok(V::new(Kind::F64, format!("0x{bits:016X}")))
            }
            Expr::IntLit(x) => Ok(V::new(Kind::I128, x.value.clone())),
            Expr::BoolLit(x) => Ok(V::new(Kind::I1, if x.value { "true" } else { "false" })),
            Expr::StrLit(x) => {
                // G2 B2: point at the global string directly, without copying
                let g = self.str_global(&x.value);
                Ok(V { layout: "i64", rng: None, k: Kind::Arr, a: g, b: x.value.len().to_string(), ty: x.ty.clone(), p: None, mv: None, c: None })
            }
            Expr::Var(x) => match self.cenv.get(&x.name) {
                // Preserve the native SSA parameter until a wide expression actually reads it.
                Some(v) if matches!(v.k, Kind::I64 | Kind::Narrow(_)) => self.to_c(&v.clone(), need_ty(&x.ty)?),
                Some(v) => Ok(v.clone()),
                None if x.ty.as_deref().is_some_and(|t| self.record_option(t)) => {
                    let what = if x.ty.as_deref().and_then(host_option_payload).is_some_and(|e| host_enum(tt, e).is_some()) { "E" } else { "R" };
                    Err(e2_diag(x.line, x.col, &format!("a contract that reads the Option<{what}> parameter {} has no LLVM lowering", x.name)))
                }
                None => Err(format!("llvmgen: unsupported variable in requires: {}", x.name)),
            },
            Expr::Unary(x) => {
                let v = self.cev(&x.operand)?;
                if v.k == Kind::F64 { return Ok(V::new(Kind::F64, self.op(format!("fneg double {}", v.a))?)); }
                if x.op == "!" {
                    let r = self.op(format!("xor i1 {}, true", v.a))?;
                    return Ok(V::new(Kind::I1, r));
                }
                if x.op == "~" {
                    let r = self.op(format!("xor i128 {}, -1", v.a))?;
                    return Ok(V::new(Kind::I128, r));
                }
                let r = self.checked("i128", "ssub", "unary -", "0", &v.a)?;
                Ok(V::new(Kind::I128, r))
            }
            Expr::Binary(x) => {
                let op = x.op.as_str();
                if op == "&&" || op == "||" || op == "==>" {
                    let mut l = self.cev(&x.left)?;
                    if op == "==>" {
                        let r = self.op(format!("xor i1 {}, true", l.a))?;
                        l = V::new(Kind::I1, r);
                    }
                    let right = &x.right;
                    let r = self.shortcircuit(&l.a, op != "&&", &|g| Ok(g.cregion(&|g2| g2.cev(right))?.a))?;
                    return Ok(V::new(Kind::I1, r));
                }
                if matches!(op, "<" | "<=" | ">" | ">=" | "==" | "!=") {
                    if let Some(cmp) = self.entry_cmp(x)? { return Ok(V::new(Kind::I1, cmp)); }
                }
                if (op == "==" || op == "!=") && self.is_ext_opt(expr_ty(&x.left)) {
                    // G9 A3: structural equality of buffer-free extended aggregates, visited lazily on the real values:
                    // one budget unit per visited node pair, only the active variant's fields are compared
                    let pl = self.cx(&x.left)?;
                    let pr = self.cx(&x.right)?;
                    let lt = need_ty(expr_ty(&x.left))?.to_string();
                    self.m.need_eq.insert(lt.clone());
                    let bud = self
                        .budget
                        .clone()
                        .ok_or_else(|| "'FnGen' object has no attribute 'budget'".to_string())?;
                    let mut eq = self.op(format!("call i1 @pruv_ceq__{}(ptr {}, ptr {}, ptr {})", lt, pl, pr, bud))?;
                    if op == "!=" {
                        eq = self.op(format!("xor i1 {}, true", eq))?;
                    }
                    return Ok(V::new(Kind::I1, eq));
                }
                let l = self.cev(&x.left)?;
                let r = self.cev(&x.right)?;
                if l.k == Kind::F64 { return self.float_binary(op, &l.a, &r.a); }
                if let (Some(ins), Some(w)) = (bit_operator_llvm(op), x.ty.as_deref().and_then(crate::intwidth::native_bit_width)) {
                    let shift = matches!(op, "<<" | ">>");
                    let args = [&l, &r];
                    for v in &args[..if shift { 1 } else { 2 }] {
                        let off = self.op(format!("sub i128 {}, {}", v.a, w.min))?;
                        let ok = self.op(format!("icmp ule i128 {}, {}", off, w.max - w.min))?;
                        self.guard(&ok, Fail::Panic1("pruv_panic_undefined", format!("argument outside {} in {op}", w.name)), false)?;
                    }
                    if shift {
                        let ok = self.op(format!("icmp ult i128 {}, {}", r.a, w.bits))?;
                        self.guard(&ok, Fail::Panic1("pruv_panic_undefined", format!("shift count outside 0..{} in {op}", w.bits)), false)?;
                    }
                    let ty = w.llvm();
                    let a = self.op(format!("trunc i128 {} to {ty}", l.a))?;
                    let b = self.op(format!("trunc i128 {} to {ty}", r.a))?;
                    let ins = if op == ">>" && !w.signed { "lshr" } else { ins };
                    let v = self.op(format!("{ins} {ty} {a}, {b}"))?;
                    let ext = if w.signed { "sext" } else { "zext" };
                    return Ok(V::new(Kind::I128, self.op(format!("{ext} {ty} {v} to i128"))?));
                }
                if let (Some(ins), Some("u64")) = (bit_operator_llvm(op), x.ty.as_deref()) {
                    // SD-LANG-4 (R-6p-20): a u64 bit operation on the low 64 bits (the proof's int2bv(64)); `<<` drops
                    // high bits in a contract as the proof's bvshl does
                    let shift = matches!(op, "<<" | ">>");
                    if shift {
                        let ok = self.op(format!("icmp ult i128 {}, 64", r.a))?;
                        self.guard(&ok, Fail::Panic1("pruv_panic_undefined", format!("shift count outside 0..64 in {}", op)), false)?;
                    }
                    let a = self.op(format!("trunc i128 {} to i64", l.a))?;
                    let b = self.op(format!("trunc i128 {} to i64", r.a))?;
                    let ins = if op == ">>" { "lshr" } else { ins };
                    let w = self.op(format!("{} i64 {}, {}", ins, a, b))?;
                    let v = self.op(format!("zext i64 {} to i128", w))?;
                    return Ok(V::new(Kind::I128, v));
                }
                if let Some(ins) = bit_operator_llvm(op) {
                    let shift = matches!(op, "<<" | ">>");
                    let args = [&l, &r];
                    for arg in &args[..if shift { 1 } else { 2 }] {
                        let biased = self.op(format!("add i128 {}, 9223372036854775808", arg.a))?;
                        let ok = self.op(format!("icmp ult i128 {}, 18446744073709551616", biased))?;
                        self.guard(&ok, Fail::Panic1("pruv_panic_undefined", format!("argument outside i64 in {}", op)), false)?;
                    }
                    if shift {
                        let ok = self.op(format!("icmp ult i128 {}, 64", r.a))?;
                        self.guard(&ok, Fail::Panic1("pruv_panic_undefined", format!("shift count outside 0..64 in {}", op)), false)?;
                    }
                    let v = self.op(format!("{} i128 {}, {}", ins, l.a, r.a))?;
                    if op == "<<" {
                        let biased = self.op(format!("add i128 {}, 9223372036854775808", v))?;
                        let ok = self.op(format!("icmp ult i128 {}, 18446744073709551616", biased))?;
                        self.guard(&ok, Fail::Panic1("pruv_panic_undefined", "overflow in <<".to_string()), false)?;
                    }
                    return Ok(V::new(Kind::I128, v));
                }
                if op == "+" || op == "-" || op == "*" {
                    let name = match op {
                        "+" => "sadd",
                        "-" => "ssub",
                        _ => "smul",
                    };
                    let v = self.checked("i128", name, op, &l.a, &r.a)?;
                    return Ok(V::new(Kind::I128, v));
                }
                if matches!(op, "@div" | "@rem") {
                    let width = x.ty.as_deref().and_then(crate::intwidth::of).ok_or("missing signed division width")?;
                    for operand in [&l, &r] {
                        let offset = self.op(format!("sub i128 {}, {}", operand.a, width.min))?;
                        let fits = self.op(format!("icmp ule i128 {offset}, {}", width.max - width.min))?;
                        self.guard(&fits, Fail::Panic1("pruv_panic_undefined", "division operand outside domain".into()), false)?;
                    }
                    let zero = self.op(format!("icmp eq i128 {}, 0", r.a))?;
                    self.guard(&zero, Fail::Panic1("pruv_panic_undefined", "division by zero".into()), true)?;
                    let min = self.op(format!("icmp eq i128 {}, {}", l.a, width.min))?;
                    let neg_one = self.op(format!("icmp eq i128 {}, -1", r.a))?;
                    let overflow = self.op(format!("and i1 {min}, {neg_one}"))?;
                    self.guard(&overflow, Fail::Panic1("pruv_panic_undefined", "signed division overflow".into()), true)?;
                    let inst = if op == "@div" { "sdiv" } else { "srem" };
                    return Ok(V::new(Kind::I128, self.op(format!("{inst} i128 {}, {}", l.a, r.a))?));
                }
                if op == "/" || op == "%" {
                    let func = if op == "/" { "pruv_cdiv" } else { "pruv_crem" };
                    let v = self.op(format!("call i128 @{}(i128 {}, i128 {})", func, l.a, r.a))?;
                    return Ok(V::new(Kind::I128, v));
                }
                if (op == "==" || op == "!=") && l.k == Kind::Agg {
                    let lty_ = need_ty(&l.ty)?.to_string();
                    let mut eq = self.ceq(&l, &r, &lty_)?;
                    if op == "!=" {
                        eq = self.op(format!("xor i1 {}, true", eq))?;
                    }
                    return Ok(V::new(Kind::I1, eq));
                }
                if (op == "==" || op == "!=") && l.k == Kind::Opt {
                    let te = self.op(format!("icmp eq i1 {}, {}", l.a, r.a))?;
                    let mut pe = self.op(format!("icmp eq i128 {}, {}", l.b, r.b))?;
                    if expr_ty(&x.left).as_deref() == Some("option") {
                        let nt = self.op(format!("xor i1 {}, true", l.a))?;
                        pe = self.op(format!("or i1 {}, {}", nt, pe))?;
                    }
                    let mut eq = self.op(format!("and i1 {}, {}", te, pe))?;
                    if op == "!=" {
                        eq = self.op(format!("xor i1 {}, true", eq))?;
                    }
                    return Ok(V::new(Kind::I1, eq));
                }
                let cmp = cmp_name(op, true)?;
                let ty = if l.k == Kind::I1 { "i1" } else { "i128" };
                let v = self.op(format!("icmp {} {} {}, {}", cmp, ty, l.a, r.a))?;
                Ok(V::new(Kind::I1, v))
            }
            Expr::Index(x) if is_vec_text_index(&x.array) => {
                // LGCF-L1: a byte of a Vec<String> element, read in place
                let (data, len) = self.ctext(&x.array)?;
                let i = self.cev(&x.index)?;
                let ln = self.op(format!("zext i64 {len} to i128"))?;
                let ok = self.op(format!("icmp ult i128 {}, {ln}", i.a))?;
                self.guard(&ok, und("array index out of range".to_string()), false)?;
                let ii = self.op(format!("trunc i128 {} to i64", i.a))?;
                let g = self.op(format!("getelementptr inbounds i8, ptr {data}, i64 {ii}"))?;
                let byte = self.op(format!("load i8, ptr {g}"))?;
                Ok(V::new(Kind::I128, self.op(format!("zext i8 {byte} to i128"))?))
            }
            Expr::Index(x) if expr_ty(&x.array).as_deref() == Some("vec<string>") => {
                let (data, len) = self.ctext(e)?;
                let mut view = V::with_b(Kind::Arr, data, len);
                view.layout = "i8";
                view.ty = Some(STR.into());
                Ok(view)
            }
            Expr::Index(x) if matches!(expr_ty(&x.array).as_deref(), Some("string" | "boxed_str")) => {
                let ptr = self.cx(e)?;
                let byte = self.op(format!("load i8, ptr {ptr}"))?;
                Ok(V::new(Kind::I128, self.op(format!("zext i8 {byte} to i128"))?))
            }
            Expr::Index(x) if expr_ty(&x.array).as_deref().and_then(native_vec_elem).is_some() => self.cload(e),
            Expr::Index(x) if expr_ty(&x.array).as_deref().and_then(fixed_key).is_some() => {
                // P7-1: a contract read of a fixed array element, widened to the contract's i128
                let f = expr_ty(&x.array).as_deref().and_then(fixed_key).unwrap();
                let (el, n) = f.fixed_parts().unwrap();
                let el = el.clone();
                if let Expr::Call(c) = &*x.array {
                    if el.name != "str" && (c.name == ARRAY_LIST || array_repeat_len(&c.name).is_some()) {
                        // P7-1 B: a literal indexed in a contract: every element in contract form, then a select chain
                        let vs = self.fixed_lit_cev(c)?;
                        let i = self.cev(&x.index)?;
                        let ok = self.op(format!("icmp ult i128 {}, {}", i.a, n))?;
                        self.guard(&ok, und("array index out of range".to_string()), false)?;
                        if vs.is_empty() {
                            // `[x; 0][i]`: the guard above always fails
                            if el.is_scalar_tuple() || fieldless_enum(self.tt, &el.name) { return Ok(V::agg("zeroinitializer", &el.name)); }
                            let kind = match el.name.as_str() { "bool" => Kind::I1, "f64" => Kind::F64, _ => Kind::I128 };
                            let zero = match kind { Kind::I1 => "false", Kind::F64 => "0.0", _ => "0" };
                            return Ok(V::new(kind, zero));
                        }
                        let k0 = vs[0].k.clone();
                        let ty = if k0 == Kind::Agg { st(&el.name, true) } else { k0.name().into() };
                        let mut r = vs[0].a.clone();
                        for (k, v) in vs.iter().enumerate().skip(1) {
                            let hit = self.op(format!("icmp eq i128 {}, {}", i.a, k))?;
                            r = self.op(format!("select i1 {hit}, {ty} {}, {ty} {r}", v.a))?;
                        }
                        return Ok(if k0 == Kind::Agg { V::agg(r, &el.name) } else { V::new(k0, r) });
                    }
                }
                let p = self.cfixed_ptr(&x.array)?;
                let i = self.cev(&x.index)?;
                let ok = self.op(format!("icmp ult i128 {}, {}", i.a, n))?;
                self.guard(&ok, und("array index out of range".to_string()), false)?;
                let ii = self.op(format!("trunc i128 {} to i64", i.a))?;
                let g = self.op(format!("getelementptr inbounds {}, ptr {}, i64 0, i64 {}", lty(&f.to_key()), p, ii))?;
                let v = self.fixed_load(&el, &g)?;
                if v.k == Kind::Agg { return self.to_c(&v, &el.name); }
                match v.k {
                    Kind::F64 | Kind::I1 | Kind::Arr => Ok(v),
                    Kind::Narrow(w) => {
                        let r = self.op(format!("{} {} {} to i128", if w.signed { "sext" } else { "zext" }, w.llvm(), v.a))?;
                        Ok(V::new(Kind::I128, r))
                    }
                    _ => {
                        let r = self.op(format!("sext i64 {} to i128", v.a))?;
                        Ok(V::new(Kind::I128, r))
                    }
                }
            }
            Expr::Index(x) => {
                if expr_ty(&x.array).as_deref().map_or(false, is_collection) {
                    // G6 A3: not evaluable on LLVM yet
                    return Err(g6_diag_err(x.line, x.col));
                }
                let a = self.cev(&x.array)?;
                let i = self.cev(&x.index)?;
                let ln = self.op(format!("zext i64 {} to i128", a.b))?;
                let ok = self.op(format!("icmp ult i128 {}, {}", i.a, ln))?;
                self.guard(&ok, und("array index out of range".to_string()), false)?;
                let ii = self.op(format!("trunc i128 {} to i64", i.a))?;
                if a.ty.as_deref() == Some(ARRAY_F64) {
                    let p = self.op(format!("getelementptr inbounds double, ptr {}, i64 {ii}", a.a))?;
                    return Ok(V::new(Kind::F64, self.op(format!("load double, ptr {p}"))?));
                }
                if a.ty.as_deref() == Some(ARRAY_BOOL) {
                    // G2 A5
                    let g = self.op(format!("getelementptr inbounds i8, ptr {}, i64 {}", a.a, ii))?;
                    return Ok(V::new(Kind::I1, self.bool_byte_load(&g)?));
                }
                if is_u8_ty(&a.ty) || is_strv(&a.ty) {
                    let g = self.op(format!("getelementptr inbounds i8, ptr {}, i64 {}", a.a, ii))?;
                    let x8 = self.op(format!("load i8, ptr {}", g))?;
                    let r = self.op(format!("zext i8 {} to i128", x8))?;
                    return Ok(V::new(Kind::I128, r));
                }
                if buffer_layout(&a) != "i64" {
                    let g = self.op(format!("getelementptr inbounds {}, ptr {}, i64 {}", elem_ir(&a), a.a, ii))?;
                    return Ok(V::new(Kind::I128, self.narrow_load(&a, &g, "i128")?));
                }
                let g = self.op(format!("getelementptr inbounds i64, ptr {}, i64 {}", a.a, ii))?;
                let v = self.op(format!("load i64, ptr {}", g))?;
                let r = self.op(format!("sext i64 {} to i128", v))?;
                Ok(V::new(Kind::I128, r))
            }
            Expr::Ctor(x) => {
                if x.ty.as_deref().map_or(false, is_gopt) {
                    return self.mk_gctor(x, true); // G3
                }
                if x.name == "None" {
                    return Ok(V::with_b(Kind::Opt, "false", "0"));
                }
                let a = x.arg.as_ref().ok_or_else(|| "llvmgen: constructor without argument".to_string())?;
                let v = self.cev(a)?;
                Ok(V::with_b(Kind::Opt, if x.name == "Some" || x.name == "Ok" { "true" } else { "false" }, v.a))
            }
            Expr::Quant(_) => self.cquant(e),
            Expr::StructLit(x) => self.mk_struct(x, true, false),
            Expr::EnumCtor(x) => self.mk_enum(x, true, false),
            Expr::FieldAccess(x) => {
                if self.is_ext_opt(expr_ty(&x.base)) || self.g9_real_path(&x.base) {
                    // G9: a field of a real value, read through its storage
                    return self.cload(e);
                }
                let b = self.cev(&x.base)?;
                let bty = need_ty(&b.ty)?.to_string();
                let i = t_field_index(tt, &bty, &x.field, None)?;
                let fds = t_fields(tt, &bty, None)?;
                let fty = fds.get(i).ok_or_else(|| IDX_ERR.to_string())?.ty.as_str();
                self.get(&b, &bty, i, fty, true)
            }
            Expr::IsVariant(x) => {
                if self.is_ext_opt(expr_ty(&x.value)) || self.g9_real_path(&x.value) {
                    // G9: the tag of the real value
                    let ety = need_ty(expr_ty(&x.value))?.to_string();
                    let p = self.cx(&x.value)?;
                    let tp = self.tag_ptr(&ety, &p)?;
                    let tag = self.read_enum_tag(&ety, &tp)?;
                    let k = t_variant_index(tt, &ety, &x.variant)?;
                    let r = self.op(format!("icmp eq i64 {}, {}", tag, k))?;
                    return Ok(V::new(Kind::I1, r));
                }
                let b = self.cev(&x.value)?;
                let bty = need_ty(&b.ty)?.to_string();
                let k = t_variant_index(tt, &bty, &x.variant)?;
                let tag = self.tag_of(&b, true)?;
                let r = self.op(format!("icmp eq i64 {}, {}", tag, k))?;
                Ok(V::new(Kind::I1, r))
            }
            // G6 A0: `move` is checked but never lowered (the driver's A0 guard stops the program earlier)
            Expr::Move(_) => Err("G6 move reached the LLVM generator".to_string()),
            // G5 A0: an inout marker is checked but never lowered (the driver's A0 guard stops the program earlier)
            Expr::InoutArg(_) => Err("G5 inout argument reached the LLVM generator".to_string()),
            Expr::VariantField(x) => {
                if self.is_ext_opt(expr_ty(&x.value)) || self.g9_real_path(&x.value) {
                    return self.cload(e);
                }
                let b = self.cev(&x.value)?;
                let bty = need_ty(&b.ty)?.to_string();
                let k = t_variant_index(tt, &bty, &x.variant)?;
                let tag = self.tag_of(&b, true)?;
                let ok = self.op(format!("icmp eq i64 {}, {}", tag, k))?;
                self.guard(
                    &ok,
                    und(format!("variant_field expected {}::{}.{}", x.enum_name, x.variant, x.field)),
                    false,
                )?;
                let i = t_field_index(tt, &bty, &x.field, Some(&x.variant))?;
                let fds = t_fields(tt, &bty, Some(&x.variant))?;
                let fd = fds.get(i).ok_or_else(|| IDX_ERR.to_string())?;
                let pi = flattened_payload_index(tt, &bty, &x.variant, i)?;
                self.get(&b, &bty, pi, &fd.ty, true)
            }
            Expr::Call(x) if self.funcs.get(x.name.as_str()).is_some_and(|f| f.ens_sym) => {
                // R-6-2h (GAPFIX-14b S5): an ensures-symbol application calls F's verified body; opaque_inline put the
                // argument ranges and F's requires in front of it as the undefined guard
                let f: &Function = self.funcs[x.name.as_str()];
                let params = ir_params(f, self.tt, &self.m.resize_params);
                let mut vals: Vec<String> = Vec::new();
                for (p, v) in f.params.iter().zip(&x.args) {
                    if is_ext_t(self.tt, &p.ty) || is_collection(&p.ty) {
                        vals.push(self.cx(v)?);
                    } else if is_arr_name(&p.ty) {
                        let (d, l) = self.ctext(v)?;
                        vals.push(d);
                        vals.push(l);
                    } else if let Some(width) = crate::intwidth::of(&p.ty) {
                        let c = self.cev(v)?;
                        vals.push(if width.bits == 128 { c.a } else { self.op(format!("trunc i128 {} to {}", c.a, width.llvm()))? });
                    } else if fieldless_enum(tt, &p.ty) {
                        // Contract tags are i64, even for a byte-sized native enum.
                        let value = self.cev(v)?;
                        let tag = self.tag_of(&value, true)?;
                        let width = enum_tag_type(tt, &p.ty, false);
                        let tag = if width == "i8" { self.op(format!("trunc i64 {tag} to i8"))? } else { tag };
                        vals.push(self.op(format!("insertvalue {} zeroinitializer, {width} {tag}, 0", lty(&p.ty)))?);
                    } else {
                        vals.push(self.cev(v)?.a);
                    }
                }
                if vals.len() != params.len() {
                    return Err(format!("llvmgen: unsupported expression in requires: {:?}", e));
                }
                let args = params.iter().zip(&vals).map(|((t, _), v)| format!("{} {}", t, v)).collect::<Vec<_>>().join(", ");
                let rt = ir_ret(self.tt, f);
                let r = self.op(format!("call {} @{}__pruv_body({})", rt, mangle(&f.name), args))?;
                self.to_c(&V::new(Kind::I1, r), &f.ret)
            }
            Expr::Call(x) => {
                let n = x.name.as_str();
                let a = &x.args;
                if crate::ast::ValueIf::matches(x) {
                    // LGCF-L2 (R-6-2b): a branching i64 callee's expansion; only the chosen arm runs (as rs/rust's `if`)
                    let c = self.cev(arg(a, 0)?)?;
                    let then = self.label("cthen");
                    let els = self.label("celse");
                    let end = self.label("cend");
                    self.condbr(&c.a, &then, &els)?;
                    let mut arms = Vec::new();
                    for (label, arm) in [(&then, arg(a, 1)?), (&els, arg(a, 2)?)] {
                        self.place(label);
                        // GAPFIX-14b audit A-01: an arm's temporaries are dropped inside that arm
                        let v = self.cregion(&|g| g.cev(arm))?;
                        arms.push((v, self.cur.clone()));
                        self.br(&end)?;
                    }
                    self.place(&end);
                    let [(t, tb), (f, fb)] = arms.as_slice() else { unreachable!() };
                    if t.k != f.k || !matches!(t.k, Kind::I128 | Kind::I1 | Kind::F64) {
                        return Err(format!("llvmgen: unsupported expression in requires: {:?}", e));
                    }
                    let r = self.op(format!("phi {} [ {}, %{tb} ], [ {}, %{fb} ]", t.k.name(), t.a, f.a))?;
                    return Ok(V::new(t.k.clone(), r));
                }
                if n == "str_cmp" {
                    let (pa, na) = self.ctext(arg(a, 0)?)?;
                    let (pb, nb) = self.ctext(arg(a, 1)?)?;
                    let cmp = self.str_cmp(&pa, &na, &pb, &nb)?;
                    return Ok(V::new(Kind::I128, self.op(format!("sext i64 {cmp} to i128"))?));
                }
                if n == "eq_range" {
                    // R-6-2f (GAPFIX-14b S3): a[i..i+n] == b[j..j+n] in a run-time requires; outside the operands it is
                    // undefined, as the contract domain says
                    let size = |e: &Expr| match expr_ty(e).as_deref() {
                        Some("array_u8" | "str" | "string") | None => Some(1usize),
                        Some("array_u16") => Some(2),
                        Some("array" | "array_i64") => Some(8),
                        _ => None,
                    };
                    let sb = size(arg(a, 2)?);
                    let sz = size(arg(a, 0)?).filter(|z| Some(*z) == sb)
                        .ok_or_else(|| format!("llvmgen: unsupported expression in requires: {:?}", e))?;
                    let (pa, la) = self.ctext(arg(a, 0)?)?;
                    let iv = self.cev(arg(a, 1)?)?;
                    let (pb, lb) = self.ctext(arg(a, 2)?)?;
                    let jv = self.cev(arg(a, 3)?)?;
                    let nv = self.cev(arg(a, 4)?)?;
                    let la = self.op(format!("sext i64 {la} to i128"))?;
                    let lb = self.op(format!("sext i64 {lb} to i128"))?;
                    // GAPFIX-14b audit B-01: i <= len(a) - n (no i + n, which can leave i128); with n >= 0 and
                    // 0 <= len the difference stays inside i128, and a negative n already fails the conjunction
                    let ia = self.op(format!("sub i128 {la}, {}", nv.a))?;
                    let jb = self.op(format!("sub i128 {lb}, {}", nv.a))?;
                    let mut ok = self.op(format!("icmp sge i128 {}, 0", iv.a))?;
                    for c in [format!("icmp sge i128 {}, 0", jv.a), format!("icmp sge i128 {}, 0", nv.a),
                              format!("icmp sle i128 {}, {ia}", iv.a), format!("icmp sle i128 {}, {jb}", jv.a)] {
                        let t = self.op(c)?;
                        ok = self.op(format!("and i1 {ok}, {t}"))?;
                    }
                    self.guard(&ok, und("eq_range outside its operands".to_string()), false)?;
                    let i64v = self.op(format!("trunc i128 {} to i64", iv.a))?;
                    let j64v = self.op(format!("trunc i128 {} to i64", jv.a))?;
                    let n64v = self.op(format!("trunc i128 {} to i64", nv.a))?;
                    let ty = match sz { 1 => "i8", 2 => "i16", _ => "i64" };
                    let qa = self.op(format!("getelementptr inbounds {ty}, ptr {pa}, i64 {i64v}"))?;
                    let qb = self.op(format!("getelementptr inbounds {ty}, ptr {pb}, i64 {j64v}"))?;
                    // an empty range is equal; an empty buffer may have a null data pointer (memcmp(null, null, 0) is UB)
                    let pre = self.cur.clone();
                    let lmem = self.label("ceqr.mem");
                    let ljoin = self.label("ceqr.join");
                    let empty = self.op(format!("icmp eq i64 {n64v}, 0"))?;
                    self.condbr(&empty, &ljoin, &lmem)?;
                    self.place(&lmem);
                    let r = self.eqr_mem(&qa, &qb, &n64v, sz)?;
                    let lend = self.cur.clone();
                    self.br(&ljoin)?;
                    self.place(&ljoin);
                    let v = self.op(format!("phi i1 [ true, %{pre} ], [ {r}, %{lend} ]"))?;
                    return Ok(V::new(Kind::I1, v));
                }
                if matches!(n, "pruv_starts_with" | "pruv_ends_with") {
                    let (text, len) = self.ctext(arg(a, 0)?)?;
                    let (pat, plen) = self.ctext(arg(a, 1)?)?;
                    return self.text_affix(n, text, len, pat, plen);
                }
                if n == "string_eq" {
                    // LGCF-L2 (R-6-2c): byte equality of two texts, as the body's string_eq
                    let (pa, la) = self.ctext(arg(a, 0)?)?;
                    let (pb, lb) = self.ctext(arg(a, 1)?)?;
                    let r = self.text_eq(&pa, &la, &pb, &lb, "cstrcmp", "cstrdone")?;
                    return Ok(V::new(Kind::I1, r));
                }
                if let Some(v) = self.float_call(x, true)? { return Ok(v); }
                if let Some(target) = crate::intwidth::of(n) {
                    // Widening casts preserve the mathematical integer used in contracts.
                    let a0 = arg(a, 0)?;
                    let v = self.cev(a0)?;
                    let source = expr_ty(a0).as_deref().and_then(crate::intwidth::of).unwrap_or(&crate::intwidth::I64);
                    if v.k == Kind::I128 && !source.fits_in(target) && !(source.bits == 64 && target.bits == 64) {
                        // R-6p-5f (GAPFIX-14b S1f): a narrowing cast keeps the value and is undefined outside the target
                        let lo = self.op(format!("icmp sge i128 {}, {}", v.a, target.min))?;
                        let hi = self.op(format!("icmp sle i128 {}, {}", v.a, target.max))?;
                        let ok = self.op(format!("and i1 {}, {}", lo, hi))?;
                        self.guard(&ok, und(format!("{} cast outside its range", target.name)), false)?;
                    }
                    return Ok(v);
                }
                if n == "div_euclid" || n == "rem_euclid" {
                    // R-6-2e (GAPFIX-14b S1c): contract `/` and `%` are already the Euclidean operations
                    let l = self.cev(arg(a, 0)?)?;
                    let r = self.cev(arg(a, 1)?)?;
                    let func = if n == "div_euclid" { "pruv_cdiv" } else { "pruv_crem" };
                    let v = self.op(format!("call i128 @{}(i128 {}, i128 {})", func, l.a, r.a))?;
                    return Ok(V::new(Kind::I128, v));
                }
                if crate::foreign::FILE_OBSERVERS.contains(&n) {
                    let v = self.cev(arg(a, 0)?)?;
                    let mut args = vec![("ptr".to_string(), v.a)];
                    if n == "file_byte" {
                        let i = self.cev(arg(a, 1)?)?;
                        let size = self.g6_call(&crate::foreign_shim::adapter_sym("pruv_g6_file_size"), "i64", &args)?;
                        let size = self.op(format!("zext i64 {} to i128", size))?;
                        let ok = self.op(format!("icmp ult i128 {}, {}", i.a, size))?;
                        self.guard(&ok, und("array index out of range".to_string()), false)?;
                        args.push(("i64".to_string(), self.op(format!("trunc i128 {} to i64", i.a))?));
                    }
                    let r = self.g6_call(&crate::foreign_shim::adapter_sym(&format!("pruv_g6_{}", n)), "i64", &args)?;
                    if x.ty.as_deref() == Some("bool") {
                        return Ok(V::new(Kind::I1, self.op(format!("icmp ne i64 {}, 0", r))?));
                    }
                    return Ok(V::new(Kind::I128, self.op(format!("zext i64 {} to i128", r))?));
                }
                if crate::foreign::PROC_OBSERVERS.contains(&n) {
                    // G10 proc A3: observers over the public state of the handle; the stream and index guards carry
                    // the undefined-contract messages of the Rust source backend
                    let v = self.cev(arg(a, 0)?)?;
                    let mut args = vec![("ptr".to_string(), v.a)];
                    if matches!(n, "proc_eof" | "proc_size" | "proc_byte") {
                        let st_ = self.cev(arg(a, 1)?)?;
                        let o1 = self.op(format!("icmp eq i128 {}, 1", st_.a))?;
                        let o2 = self.op(format!("icmp eq i128 {}, 2", st_.a))?;
                        let ok = self.op(format!("or i1 {}, {}", o1, o2))?;
                        self.guard(&ok, und("process stream outside 1..2".to_string()), false)?;
                        args.push(("i64".to_string(), self.op(format!("trunc i128 {} to i64", st_.a))?));
                    }
                    if n == "proc_byte" {
                        let i = self.cev(arg(a, 2)?)?;
                        let size = self.g6_call(&crate::foreign_shim::adapter_sym("pruv_g6_proc_size"), "i64", &args)?;
                        let size = self.op(format!("zext i64 {} to i128", size))?;
                        let ok = self.op(format!("icmp ult i128 {}, {}", i.a, size))?;
                        self.guard(&ok, und("process byte index out of range".to_string()), false)?;
                        args.push(("i64".to_string(), self.op(format!("trunc i128 {} to i64", i.a))?));
                    }
                    let r = self.g6_call(&crate::foreign_shim::adapter_sym(&format!("pruv_g6_{}", n)), "i64", &args)?;
                    if x.ty.as_deref() == Some("bool") {
                        return Ok(V::new(Kind::I1, self.op(format!("icmp ne i64 {}, 0", r))?));
                    }
                    if n == "proc_error" {
                        // the error code is 0..6, never negative
                        return Ok(V::new(Kind::I128, self.op(format!("sext i64 {} to i128", r))?));
                    }
                    return Ok(V::new(Kind::I128, self.op(format!("zext i64 {} to i128", r))?));
                }
                if crate::foreign::ASYNC_OBSERVERS.contains(&n) {
                    let v = self.cev(arg(a, 0)?)?;
                    let mut args = vec![("ptr".to_string(), v.a)];
                    if matches!(n, "ev_kind" | "ev_eof" | "ev_write_open" | "ev_byte") {
                        let i = self.cev(arg(a, 1)?)?;
                        let bound = if n == "ev_byte" { "ev_size" } else { "ev_cap" };
                        let size = self.g6_call(&crate::foreign_shim::adapter_sym(&format!("pruv_g6_{}", bound)), "i64", &args)?;
                        let size = self.op(format!("zext i64 {} to i128", size))?;
                        let msg = if n == "ev_byte" { "array index out of range" } else { "loop slot out of range" };
                        let ok = self.op(format!("icmp ult i128 {}, {}", i.a, size))?;
                        self.guard(&ok, und(msg.to_string()), false)?;
                        args.push(("i64".to_string(), self.op(format!("trunc i128 {} to i64", i.a))?));
                    }
                    let r = self.g6_call(&crate::foreign_shim::adapter_sym(&format!("pruv_g6_{}", n)), "i64", &args)?;
                    if x.ty.as_deref() == Some("bool") {
                        return Ok(V::new(Kind::I1, self.op(format!("icmp ne i64 {}, 0", r))?));
                    }
                    return Ok(V::new(Kind::I128, self.op(format!("sext i64 {} to i128", r))?));
                }
                if crate::foreign::NET_OBSERVERS.contains(&n) {
                    // G10 net A3: observers over the public state of the handle; the index guard carries the
                    // undefined-contract message of the Rust source backend
                    let v = self.cev(arg(a, 0)?)?;
                    let mut args = vec![("ptr".to_string(), v.a)];
                    if n == "net_byte" {
                        let i = self.cev(arg(a, 1)?)?;
                        let size = self.g6_call(&crate::foreign_shim::adapter_sym("pruv_g6_net_size"), "i64", &args)?;
                        let size = self.op(format!("zext i64 {} to i128", size))?;
                        let ok = self.op(format!("icmp ult i128 {}, {}", i.a, size))?;
                        self.guard(&ok, und("socket byte index out of range".to_string()), false)?;
                        args.push(("i64".to_string(), self.op(format!("trunc i128 {} to i64", i.a))?));
                    }
                    let r = self.g6_call(&crate::foreign_shim::adapter_sym(&format!("pruv_g6_{}", n)), "i64", &args)?;
                    if x.ty.as_deref() == Some("bool") {
                        return Ok(V::new(Kind::I1, self.op(format!("icmp ne i64 {}, 0", r))?));
                    }
                    if n == "net_error" || n == "net_listener_error" {
                        // the error code is 0..6, never negative
                        return Ok(V::new(Kind::I128, self.op(format!("sext i64 {} to i128", r))?));
                    }
                    return Ok(V::new(Kind::I128, self.op(format!("zext i64 {} to i128", r))?));
                }
                if n == "size" {
                    // G9 A3: structural size of the real value, checked i128 additions, one unit per node
                    let p = self.cx(arg(a, 0)?)?;
                    let aty = need_ty(expr_ty(arg(a, 0)?))?.to_string();
                    self.m.need_size.insert(aty.clone());
                    let bud = self
                        .budget
                        .clone()
                        .ok_or_else(|| "'FnGen' object has no attribute 'budget'".to_string())?;
                    let r = self.op(format!("call i128 @pruv_csize__{}(ptr {}, ptr {})", aty, p, bud))?;
                    return Ok(V::new(Kind::I128, r));
                }
                if n == "str_bytes" {
                    let mut bytes = self.cev(arg(a, 0)?)?;
                    bytes.ty = Some("array_u8".to_string());
                    bytes.p = None;
                    bytes.c = None;
                    return Ok(bytes);
                }
                if n == "len" && expr_ty(arg(a, 0)?).as_deref().and_then(fixed_key).is_some() {
                    let f = expr_ty(arg(a, 0)?).as_deref().and_then(fixed_key).unwrap();
                    match arg(a, 0)? {
                        // a variable or field path has no effect to evaluate, and its length is the constant N
                        x if crate::check::place_root(x).is_some() => {}
                        // P7-1 B: a literal's elements are still evaluated in contract form
                        Expr::Call(c) if c.name == ARRAY_LIST || array_repeat_len(&c.name).is_some() => {
                            self.fixed_lit_cev(c)?;
                        }
                        other => {
                            self.cfixed_ptr(other)?;
                        }
                    }
                    return Ok(V::new(Kind::I128, f.fixed_parts().unwrap().1.to_string()));
                }
                if n == "len" {
                    let operand = arg(a, 0)?;
                    if is_vec_text_index(operand) || expr_ty(operand).as_deref() == Some("boxed_str") {
                        // LGCF-L1 (R-6-2d): len(v[i]) of a Vec<String> element, read in place
                        let (_, len) = self.ctext(operand)?;
                        return Ok(V::new(Kind::I128, self.op(format!("zext i64 {len} to i128"))?));
                    }
                    if expr_ty(operand).as_deref().and_then(native_vec_elem).is_some() {
                        let ptr = self.cx(operand)?;
                        let header = native_vec_header(expr_ty(operand).as_deref().is_some_and(native_deque));
                        let lp = g9_gep(self, header, &ptr, 1)?;
                        let len = self.op(format!("load i64, ptr {lp}"))?;
                        return Ok(V::new(Kind::I128, self.op(format!("zext i64 {len} to i128"))?));
                    }
                    let v = self.cev(operand)?;
                    if v.k == Kind::Coll {
                        // G6 A3
                        let vty = need_ty(&v.ty)?.to_string();
                        let ln = if native_map_value(&vty).is_some() {
                            self.op(format!("load i64, ptr {}", v.a))?
                        } else {
                            let sym = crate::foreign_shim::len_sym(&vty)?;
                            self.g6_call(&sym, "i64", &[("ptr".to_string(), v.a.clone())])?
                        };
                        let r = self.op(format!("zext i64 {} to i128", ln))?;
                        return Ok(V::new(Kind::I128, r));
                    }
                    let r = self.op(format!("zext i64 {} to i128", v.b))?;
                    return Ok(V::new(Kind::I128, r));
                }
                // A contract lookup borrows its value. Project directly from the entry so
                // an owned payload never needs a second owner or an i128 mirror.
                if matches!(n, "is_some" | "some_val") {
                    if let Some(Expr::Call(lookup)) = a.first().filter(|arg| matches!(arg,
                        Expr::Call(c) if c.name == "map_lookup" && !self.funcs.contains_key(&c.name)
                            && native_map_call_ty(c).is_some_and(|t| native_string_map(t) || t.starts_with("hashmap<array_u8,")))) {
                        let unit = self.use_map(native_map_call_ty(lookup).unwrap());
                        let elem = native_map_call(lookup).unwrap();
                        let map = self.cev(arg(&lookup.args, 0)?)?;
                        let (data, len) = self.ctext(arg(&lookup.args, 1)?)?;
                        let hash = self.op(format!("call i64 @pruv_{unit}_key_hash(ptr {data}, i64 {len})"))?;
                        let node = self.op(format!("call ptr @pruv_{unit}_map_find(ptr {}, ptr {data}, i64 {len}, i64 {hash})", map.a))?;
                        let tag = self.op(format!("icmp ne ptr {node}, null"))?;
                        if n == "is_some" { return Ok(V::new(Kind::I1, tag)); }
                        self.guard(&tag, und("some_val of None".into()), false)?;
                        let slot = g9_gep(self, &format!("%pruv_{unit}_entry"), &node, 2)?;
                        let value = self.load(&V { k: vkind(elem), ..V::agg(slot, elem) })?;
                        return if self.is_ext(elem) { Ok(value) } else { self.to_c(&value, elem) };
                    }
                }
                if n == "map_contains" || n == "set_contains" {
                    // LG-MAP-L (LG16-L1): the `--no-verify` check of a map_contains / set_contains contract is the body lowering
                    // (a read of a parameter map; the key is an i64 or a borrowed str)
                    let m = self.cev(arg(a, 0)?)?;
                    let k = self.cev(arg(a, 1)?)?;
                    // SD-LANG-16: a String place read in a contract is the address of its header
                    let k = if matches!(expr_ty(arg(a, 1)?).as_deref(), Some("string" | "boxed_str")) && k.k != Kind::Agg {
                        let t = need_ty(expr_ty(arg(a, 1)?))?;
                        V::agg(self.op(format!("load {}, ptr {}", lty(t), k.a))?, t)
                    } else {
                        k
                    };
                    if native_map_call(x).is_some() {
                        let unit = self.use_map(native_map_call_ty(x).unwrap_or(""));
                        let key = self.map_key_parts(k)?;
                        let hash = self.op(format!("call i64 @pruv_{unit}_key_hash(ptr {}, i64 {})", key.a, key.b))?;
                        let node = self.op(format!("call ptr @pruv_{unit}_map_find(ptr {}, ptr {}, i64 {}, i64 {hash})", m.a, key.a, key.b))?;
                        return Ok(V::new(Kind::I1, self.op(format!("icmp ne ptr {node}, null"))?));
                    }
                    let (_, src) = crate::foreign_shim::inst_types(x);
                    let sym = crate::foreign_shim::adapter_sym(&crate::foreign_shim::helper_name(n, &src)?);
                    // a key outside i64 is in no map (the Rust backend's `i64::try_from` is false)
                    let lo = self.op(format!("icmp sge i128 {}, {}", k.a, i64::MIN))?;
                    let hi = self.op(format!("icmp sle i128 {}, {}", k.a, i64::MAX))?;
                    let fits = self.op(format!("and i1 {lo}, {hi}"))?;
                    let k = self.op(format!("trunc i128 {} to i64", k.a))?;
                    let r = self.g6_call(&sym, "i64", &[("ptr".to_string(), m.a), ("i64".to_string(), k)])?;
                    let found = self.op(format!("icmp eq i64 {r}, 1"))?;
                    return Ok(V::new(Kind::I1, self.op(format!("and i1 {fits}, {found}"))?));
                }
                if crate::foreign::is_catalog_contract_only(n) {
                    // Other map_lookup forms and map_updated require the Rust backend.
                    return Err(g6_diag_err(x.line, x.col));
                }
                if n == "utf8_valid" {
                    let b = self.cev(arg(a, 0)?)?;
                    self.m.uses_utf8_valid = true;
                    let ok = self.op(format!("call i1 @pruv_utf8_valid(ptr {}, i64 {})", b.a, b.b))?;
                    return Ok(V::new(Kind::I1, ok));
                }
                if n == "utf8_valid_span" {
                    // LG26 (R-6b-3): the --no-verify requires check; false outside the range
                    let b = self.cev(arg(a, 0)?)?;
                    let lo = self.cev(arg(a, 1)?)?;
                    let hi = self.cev(arg(a, 2)?)?;
                    self.m.uses_utf8_valid = true;
                    let ln = self.op(format!("zext i64 {} to i128", b.b))?;
                    let c1 = self.op(format!("icmp sge i128 {}, 0", lo.a))?;
                    let c2 = self.op(format!("icmp sle i128 {}, {}", lo.a, hi.a))?;
                    let c3 = self.op(format!("icmp sle i128 {}, {}", hi.a, ln))?;
                    let c12 = self.op(format!("and i1 {}, {}", c1, c2))?;
                    let ok = self.op(format!("and i1 {}, {}", c12, c3))?;
                    let lt = self.op(format!("trunc i128 {} to i64", lo.a))?;
                    let lo64 = self.op(format!("select i1 {}, i64 {}, i64 0", ok, lt))?;
                    let d = self.op(format!("sub i128 {}, {}", hi.a, lo.a))?;
                    let dt = self.op(format!("trunc i128 {} to i64", d))?;
                    let n64 = self.op(format!("select i1 {}, i64 {}, i64 0", ok, dt))?;
                    let p = self.op(format!("getelementptr i8, ptr {}, i64 {}", b.a, lo64))?;
                    let v = self.op(format!("call i1 @pruv_utf8_valid(ptr {}, i64 {})", p, n64))?;
                    let r = self.op(format!("and i1 {}, {}", ok, v))?;
                    return Ok(V::new(Kind::I1, r));
                }
                if n == "is_char_boundary" {
                    // G2 B2
                    let s = self.cev(arg(a, 0)?)?;
                    // SD-LANG-16 (R-6g8-2d): a String place read in a contract is the address of its header
                    let s = if matches!(expr_ty(arg(a, 0)?).as_deref(), Some("string" | "boxed_str")) && s.k != Kind::Agg {
                        let t = need_ty(expr_ty(arg(a, 0)?))?;
                        V::agg(self.op(format!("load {}, ptr {}", lty(t), s.a))?, t)
                    } else {
                        s
                    };
                    let (sa, sb) = self.string_bytes(s)?;
                    let i = self.cev(arg(a, 1)?)?;
                    let ln = self.op(format!("zext i64 {} to i128", sb))?;
                    let ok = self.op(format!("icmp ule i128 {}, {}", i.a, ln))?;
                    let t = self.op(format!("trunc i128 {} to i64", i.a))?;
                    let u = self.op(format!("select i1 {}, i64 {}, i64 -1", ok, t))?;
                    let r = self.op(format!("call i32 @pruv_str_boundary(ptr {}, i64 {}, i64 {})", sa, sb, u))?;
                    let c = self.op(format!("icmp ne i32 {}, 0", r))?;
                    return Ok(V::new(Kind::I1, c));
                }
                if matches!(n, "load_be" | "load_le") {
                    // P2 batch 4: 0 <= i && i + nb <= len(a) in i128, then the word
                    let arr = self.word_array(arg(a, 0)?, true)?;
                    let i = self.cev(arg(a, 1)?)?;
                    let nb = crate::check::word_width(arg(a, 2)?).unwrap_or(0);
                    let ln = self.op(format!("zext i64 {} to i128", arr.b))?;
                    let t = self.op(format!("sub i128 {}, {}", ln, nb))?;
                    let c1 = self.op(format!("icmp sge i128 {}, 0", i.a))?;
                    let c2 = self.op(format!("icmp sle i128 {}, {}", i.a, t))?;
                    let ok = self.op(format!("and i1 {}, {}", c1, c2))?;
                    self.guard(&ok, und("array index out of range".to_string()), false)?;
                    let ii = self.op(format!("trunc i128 {} to i64", i.a))?;
                    let g = self.op(format!("getelementptr inbounds i8, ptr {}, i64 {}", arr.a, ii))?;
                    let w = self.load_word(&g, nb, n == "load_le", false)?;
                    let ext = if x.ty.as_deref() == Some("u64") { "zext" } else { "sext" };
                    let r = self.op(format!("{ext} i64 {w} to i128"))?;
                    return Ok(V::new(Kind::I128, r));
                }
                if let Some(ins) = bit_llvm(n) {
                    // P2: both i128 arguments must be inside i64; then the op on i128 is exact
                    let x = self.cev(arg(a, 0)?)?;
                    let y = self.cev(arg(a, 1)?)?;
                    for v in [&x, &y] {
                        let t = self.op(format!("add i128 {}, 9223372036854775808", v.a))?;
                        let ok = self.op(format!("icmp ult i128 {}, 18446744073709551616", t))?;
                        self.guard(&ok, und(format!("argument outside i64 in {}", n)), false)?;
                    }
                    if n == "wrapping_shl" || n == "ushr" || n == "wrapping_add" || n == "wrapping_mul" {
                        // P2 batch 2/3: shifts and wrapping add/mul are not exact on i128, so truncate to i64, op, widen
                        if n == "wrapping_shl" || n == "ushr" {
                            // count in 0..64 (unsigned compare covers negatives)
                            let ok = self.op(format!("icmp ult i128 {}, 64", y.a))?;
                            self.guard(&ok, und(format!("shift count outside 0..64 in {}", n)), false)?;
                        }
                        let tx = self.op(format!("trunc i128 {} to i64", x.a))?;
                        let ty = self.op(format!("trunc i128 {} to i64", y.a))?;
                        let r = self.op(format!("{} i64 {}, {}", ins, tx, ty))?;
                        let w = self.op(format!("sext i64 {} to i128", r))?;
                        return Ok(V::new(Kind::I128, w));
                    }
                    let r = self.op(format!("{} i128 {}, {}", ins, x.a, y.a))?;
                    return Ok(V::new(Kind::I128, r));
                }
                if matches!(n, "is_some" | "is_ok" | "some_val" | "ok_val" | "err_val")
                    && (expr_ty(arg(a, 0)?).as_deref().is_some_and(owns_positive)
                        || matches!(arg(a, 0)?, Expr::FieldAccess(f) if self.is_ext_opt(expr_ty(&f.base))
                            && f.ty.as_deref().is_some_and(|t| t.starts_with("option<") && self.record_option(t)))
                        || matches!(arg(a, 0)?, Expr::Var(v) if self.f.params.iter().any(|p|
                            p.name == v.name && self.record_option(&p.ty))))
                {
                    let operand = arg(a, 0)?;
                    let ty = need_ty(expr_ty(operand))?;
                    let ptr = self.cx(operand)?;
                    let tag = self.load_sum_tag(ty, &ptr)?;
                    if matches!(n, "is_some" | "is_ok") { return Ok(V::new(Kind::I1, tag)); }
                    let err = n == "err_val";
                    let msg = match n { "some_val" => "some_val of None", "ok_val" => "ok_val of Err", _ => "err_val of Ok" };
                    self.guard(&tag, und(msg.into()), err)?;
                    let (idx, payload) = if err { (2, g_error(ty)) } else { (1, g_arg(ty)) };
                    let p = g9_gep(self, &lty(ty), &ptr, idx)?;
                    let raw = self.op(format!("load {}, ptr {p}", lty(payload)))?;
                    if self.is_ext(payload) { return Ok(V::agg_p(raw, payload, p)); }
                    let v = self.unpack(&raw, payload, false)?;
                    return if is_arr_name(payload) { Ok(v) } else { self.to_c(&v, payload) };
                }
                if matches!(n, "is_some" | "is_ok" | "some_val" | "ok_val" | "err_val")
                    && expr_ty(arg(a, 0)?).as_deref().is_some_and(is_owned_result)
                {
                    // LG15 (G-LG12-4/5): no i128 mirror of the String; the REAL storage { i1, L(T), ptr } is read
                    // lazily through cx (a parameter or a field path), like the Rust backend reads its parameter
                    let a0 = arg(a, 0)?;
                    let oty = expr_ty(a0).clone().unwrap_or_default();
                    let xt = g_arg(&oty).to_string();
                    // LG18 (G-LG15-2): ok_val also of a user struct / enum or a new Option / Result T that is not
                    // extended (its contract mirror comes from to_c); an extended T cannot be a Result payload (type_argument)
                    let okt = matches!(xt.as_str(), "f64" | "i64" | "bool" | "option" | "result") || is_agg(&xt) && !self.is_ext(&xt);
                    if !matches!(n, "is_ok" | "ok_val" | "err_val") || (n == "ok_val" && !okt) {
                        return Err(g9_diag_err(x.line, x.col, "a Result<_, String> operand"));
                    }
                    let p = self.cx(a0)?;
                    let ot = lty(&oty);
                    let tp = g9_gep(self, &ot, &p, 0)?;
                    let tag = self.op(format!("load i1, ptr {}", tp))?;
                    if n == "is_ok" {
                        return Ok(V::new(Kind::I1, tag));
                    }
                    if n == "ok_val" {
                        self.guard(&tag, und("ok_val of Err".to_string()), false)?;
                        let vp = g9_gep(self, &ot, &p, 1)?;
                        let v = self.op(format!("load {}, ptr {}", lty(&xt), vp))?;
                        if vkind(&xt) == Kind::Opt {
                            let xv = self.unpack(&v, &xt, false)?;
                            return self.to_c(&xv, &xt);
                        }
                        let mut xv = V::new(vkind(&xt), v);
                        xv.ty = Some(xt.clone());
                        return self.to_c(&xv, &xt);
                    }
                    self.guard(&tag, und("err_val of Ok".to_string()), true)?;
                    let hp = g9_gep(self, &ot, &p, 2)?;
                    let header = self.op(format!("load {ARR}, ptr {hp}"))?;
                    return Ok(V::agg_p(header, "string", hp));
                }
                if n == "is_some" || n == "is_ok" {
                    let v = self.cev(arg(a, 0)?)?;
                    if v.k == Kind::Agg {
                        // G3: tag of a new Option/Result
                        let ty = need_ty(&v.ty)?.to_string();
                        let r = self.op(format!("extractvalue {} {}, 0", st(&ty, true), v.a))?;
                        return Ok(V::new(Kind::I1, r));
                    }
                    return Ok(V::new(Kind::I1, v.a));
                }
                if n == "some_val" || n == "ok_val" || n == "err_val" {
                    let o = self.cev(arg(a, 0)?)?;
                    if o.k == Kind::Agg {
                        // G3: selectors of a new Option/Result look only at the active payload
                        let oty = need_ty(&o.ty)?.to_string();
                        let tc = st(&oty, true);
                        let tag = self.op(format!("extractvalue {} {}, 0", tc, o.a))?;
                        if n == "err_val" {
                            self.guard(&tag, und("err_val of Ok".to_string()), true)?;
                            return self.get(&o, &oty, 2, g_error(&oty), true);
                        }
                        let msg = if n == "some_val" { "some_val of None" } else { "ok_val of Err" };
                        self.guard(&tag, und(msg.to_string()), false)?;
                        return self.get(&o, &oty, 1, g_arg(&oty), true);
                    }
                    if n == "err_val" {
                        self.guard(&o.a, und("err_val of Ok".to_string()), true)?;
                    } else {
                        let msg = if n == "some_val" { "some_val of None" } else { "ok_val of Err" };
                        self.guard(&o.a, und(msg.to_string()), false)?;
                    }
                    return Ok(V::new(Kind::I128, o.b));
                }
                Err(format!("llvmgen: unsupported expression in requires: {:?}", e))
            }
        }
    }

    /// Consumes 1 unit of the requires iteration budget (pruv-internal/notes/docs/M0_CONTRACTS.md B)
    pub fn spend(&mut self) -> R<()> {
        self.spend_n("1")
    }

    /// Consumes n units of the budget. The budget is never negative at rest and n is a non-negative length, so the
    /// subtraction cannot overflow.
    pub fn spend_n(&mut self, n: &str) -> R<()> {
        let budget = match &self.budget {
            Some(b) => b.clone(),
            None => return Err("llvmgen: internal error: no iteration budget slot".to_string()),
        };
        let old = self.op(format!("load i64, ptr {}", budget))?;
        let nv = self.op(format!("sub i64 {}, {}", old, n))?;
        self.ins(format!("store i64 {}, ptr {}", nv, budget))?;
        let ok = self.op(format!("icmp sge i64 {}, 0", nv))?;
        self.guard(&ok, Fail::Panic1("pruv_panic_undefined", "contract iteration budget exceeded".to_string()), false)
    }

    /// The O(n) form of the sorted precondition forall: forall k in 1..len(a): a[k-1] <= a[k]
    pub fn csorted(&mut self, name: &str, q: usize) -> R<V> {
        let arr = self.cenv.get(name).cloned().ok_or_else(|| format!("'{}'", name))?;
        // P7-1: a fixed array is its address; its length is the constant N and it has no length field
        let fixed = arr.ty.as_deref().and_then(fixed_key).and_then(|f| f.fixed_parts().map(|(el, n)| (el.clone(), n)));
        let bound = match &fixed { Some((_, n)) => n.to_string(), None => arr.b.clone() };
        let k = format!("%q{}.k", q);
        let r = format!("%q{}.r", q);
        self.allocas.push(format!("{} = alloca i64", k));
        self.allocas.push(format!("{} = alloca i1", r));
        self.ins(format!("store i64 1, ptr {}", k))?;
        self.ins(format!("store i1 true, ptr {}", r))?;
        let cl = self.label("qc");
        let bl = self.label("qb");
        let nl = self.label("qn");
        let el = self.label("qe");
        self.br(&cl)?;
        self.place(&cl);
        let kv = self.op(format!("load i64, ptr {}", k))?;
        let c = self.op(format!("icmp slt i64 {}, {}", kv, bound))?;
        self.condbr(&c, &bl, &el)?;
        self.place(&bl);
        self.spend()?;
        let pk = self.op(format!("sub i64 {}, 1", kv))?;
        let le;
        if let Some((fe, _)) = &fixed {
            let w = crate::intwidth::of(&fe.name).ok_or_else(|| format!("llvmgen: sorted requires over a fixed array of {}", fe.name))?;
            let ir = fixed_elem_ir(fe);
            let ext = if w.signed { "sext" } else { "zext" };
            let g0 = self.op(format!("getelementptr inbounds {}, ptr {}, i64 {}", ir, arr.a, pk))?;
            let g1 = self.op(format!("getelementptr inbounds {}, ptr {}, i64 {}", ir, arr.a, kv))?;
            let x0 = self.op(format!("load {}, ptr {}", ir, g0))?;
            let x1 = self.op(format!("load {}, ptr {}", ir, g1))?;
            let z0 = self.op(format!("{} {} {} to i128", ext, ir, x0))?;
            let z1 = self.op(format!("{} {} {} to i128", ext, ir, x1))?;
            le = self.op(format!("icmp sle i128 {}, {}", z0, z1))?;
        } else if buffer_layout(&arr) != "i64" {
            let g0 = self.op(format!("getelementptr inbounds {}, ptr {}, i64 {}", elem_ir(&arr), arr.a, pk))?;
            let z0 = self.narrow_load(&arr, &g0, "i64")?;
            let g1 = self.op(format!("getelementptr inbounds {}, ptr {}, i64 {}", elem_ir(&arr), arr.a, kv))?;
            let z1 = self.narrow_load(&arr, &g1, "i64")?;
            le = self.op(format!("icmp sle i64 {}, {}", z0, z1))?;
        } else if is_u8_ty(&arr.ty) {
            let g0 = self.op(format!("getelementptr inbounds i8, ptr {}, i64 {}", arr.a, pk))?;
            let g1 = self.op(format!("getelementptr inbounds i8, ptr {}, i64 {}", arr.a, kv))?;
            let x0 = self.op(format!("load i8, ptr {}", g0))?;
            let x1 = self.op(format!("load i8, ptr {}", g1))?;
            let z0 = self.op(format!("zext i8 {} to i64", x0))?;
            let z1 = self.op(format!("zext i8 {} to i64", x1))?;
            le = self.op(format!("icmp sle i64 {}, {}", z0, z1))?;
        } else {
            let g0 = self.op(format!("getelementptr inbounds i64, ptr {}, i64 {}", arr.a, pk))?;
            let g1 = self.op(format!("getelementptr inbounds i64, ptr {}, i64 {}", arr.a, kv))?;
            let x0 = self.op(format!("load i64, ptr {}", g0))?;
            let x1 = self.op(format!("load i64, ptr {}", g1))?;
            le = self.op(format!("icmp sle i64 {}, {}", x0, x1))?;
        }
        let stop = self.label("qstop");
        self.condbr(&le, &nl, &stop)?;
        self.place(&stop);
        self.ins(format!("store i1 false, ptr {}", r))?;
        self.br(&el)?;
        self.place(&nl);
        let k2 = self.op(format!("add i64 {}, 1", kv))?;
        self.ins(format!("store i64 {}, ptr {}", k2, k))?;
        self.br(&cl)?;
        self.place(&el);
        let res = self.op(format!("load i1, ptr {}", r))?;
        Ok(V::new(Kind::I1, res))
    }

    /// P3: branch-free prefilter of a fast_forall quantifier (emit_common::fast_forall). An empty range and a range
    /// whose every read is in bounds, that fits the remaining budget and whose body holds everywhere go to el with the
    /// result true (already stored) and the range length spent; everything else falls through to the scalar loop.
    pub fn cfastpre(&mut self, e: &Quant, reads: &[(String, i128)], lo: &str, hi: &str, q: usize, el: &str) -> R<()> {
        let g = self.label("qfg");
        let empty = self.op(format!("icmp sge i128 {}, {}", lo, hi))?;
        self.condbr(&empty, el, &g)?;
        self.place(&g);
        let n = self.op(format!("sub i128 {}, {}", hi, lo))?;
        let budget = match &self.budget {
            Some(b) => b.clone(),
            None => return Err("llvmgen: internal error: no iteration budget slot".to_string()),
        };
        let bl = self.op(format!("load i64, ptr {}", budget))?;
        let bw = self.op(format!("sext i64 {} to i128", bl))?;
        let mut conds = vec![
            self.op(format!("icmp sge i128 {}, -9223372036854775808", lo))?,
            self.op(format!("icmp sle i128 {}, 9223372036854775807", hi))?,
            self.op(format!("icmp sle i128 {}, {}", n, bw))?,
        ];
        for (a, c) in reads {
            let len = self.cenv.get(a).map(|v| v.b.clone()).ok_or_else(|| format!("'{}'", a))?;
            let ln = self.op(format!("zext i64 {} to i128", len))?;
            let lc = if *c == 0 { lo.to_string() } else { self.op(format!("add i128 {}, {}", lo, c))? };
            let hc = if *c == 0 { hi.to_string() } else { self.op(format!("add i128 {}, {}", hi, c))? };
            conds.push(self.op(format!("icmp sge i128 {}, 0", lc))?);
            conds.push(self.op(format!("icmp sle i128 {}, {}", hc, ln))?);
        }
        let mut ok = conds[0].clone();
        for c in &conds[1..] {
            ok = self.op(format!("and i1 {}, {}", ok, c))?;
        }
        let pre = self.label("qfp");
        let slow = self.label("qfs");
        self.condbr(&ok, &pre, &slow)?;
        self.place(&pre);
        let j = format!("%q{}.j", q);
        let acc = format!("%q{}.a", q);
        self.allocas.push(format!("{} = alloca i64", j));
        self.allocas.push(format!("{} = alloca i1", acc));
        let hi64 = self.op(format!("trunc i128 {} to i64", hi))?;
        let lo64 = self.op(format!("trunc i128 {} to i64", lo))?;
        self.ins(format!("store i64 {}, ptr {}", lo64, j))?;
        self.ins(format!("store i1 true, ptr {}", acc))?;
        let fc = self.label("qfc");
        let fb = self.label("qfb");
        let fe = self.label("qfe");
        let ft = self.label("qft");
        self.br(&fc)?;
        self.place(&fc);
        let jv = self.op(format!("load i64, ptr {}", j))?;
        let more = self.op(format!("icmp slt i64 {}, {}", jv, hi64))?;
        self.condbr(&more, &fb, &fe)?;
        self.place(&fb);
        let kv = self.op(format!("sext i64 {} to i128", jv))?;
        let b = self.cfast(&e.body, &e.var, &kv, &jv, None)?;
        let av = self.op(format!("load i1, ptr {}", acc))?;
        let na = self.op(format!("and i1 {}, {}", av, b))?;
        self.ins(format!("store i1 {}, ptr {}", na, acc))?;
        let j2 = self.op(format!("add i64 {}, 1", jv))?;
        self.ins(format!("store i64 {}, ptr {}", j2, j))?;
        self.br(&fc)?;
        self.place(&fe);
        let all = self.op(format!("load i1, ptr {}", acc))?;
        self.condbr(&all, &ft, &slow)?;
        self.place(&ft);
        let n64 = self.op(format!("trunc i128 {} to i64", n))?;
        self.spend_n(&n64)?;
        self.br(el)?;
        self.place(&slow);
        Ok(())
    }

    /// P3: a fast_forall body as straight-line IR (i1 and/or instead of short circuits, unchecked reads).
    /// P3-F1: xs (array name -> already loaded i64 SSA value) makes x[t] reuse that value instead of loading
    fn cfast(&mut self, e: &Expr, var: &str, kv: &str, jv: &str, xs: Option<&HashMap<String, String>>) -> R<String> {
        match e {
            Expr::BoolLit(b) => Ok(if b.value { "true" } else { "false" }.to_string()),
            Expr::IntLit(l) => Ok(l.value.parse::<i128>().map_err(|x| x.to_string())?.to_string()),
            Expr::Var(v) if v.name == var => Ok(kv.to_string()),
            Expr::Unary(u) => {
                let x = self.cfast(&u.operand, var, kv, jv, xs)?;
                self.op(format!("xor i1 {}, true", x))
            }
            Expr::Binary(b) if b.op == "&&" || b.op == "||" || b.op == "==>" => {
                let mut l = self.cfast(&b.left, var, kv, jv, xs)?;
                if b.op == "==>" {
                    l = self.op(format!("xor i1 {}, true", l))?;
                }
                let r = self.cfast(&b.right, var, kv, jv, xs)?;
                self.op(format!("{} i1 {}, {}", if b.op == "&&" { "and" } else { "or" }, l, r))
            }
            Expr::Binary(b) => {
                let cmp = match b.op.as_str() {
                    "==" => "eq",
                    "!=" => "ne",
                    "<" => "slt",
                    "<=" => "sle",
                    ">" => "sgt",
                    _ => "sge",
                };
                let l = self.cfast(&b.left, var, kv, jv, xs)?;
                let r = self.cfast(&b.right, var, kv, jv, xs)?;
                self.op(format!("icmp {} i128 {}, {}", cmp, l, r))
            }
            Expr::Index(ix) if xs.is_some() => {
                let name = match &*ix.array {
                    Expr::Var(v) => v.name.clone(),
                    _ => return Err("llvmgen: internal error: fast_forall array".to_string()),
                };
                let x = xs.and_then(|m| m.get(&name)).cloned().ok_or_else(|| format!("'{}'", name))?;
                self.op(format!("sext i64 {} to i128", x))
            }
            Expr::Index(ix) => {
                let (name, ty) = match &*ix.array {
                    Expr::Var(v) => (v.name.clone(), v.ty.as_deref()),
                    _ => return Err("llvmgen: internal error: fast_forall array".to_string()),
                };
                let base = self.cenv.get(&name).map(|v| v.a.clone()).ok_or_else(|| format!("'{}'", name))?;
                let i = match &*ix.index {
                    Expr::Binary(b) => match &*b.right {
                        Expr::IntLit(l) => {
                            let c = l.value.parse::<i128>().map_err(|x| x.to_string())?;
                            self.op(format!("{} i64 {}, {}", if b.op == "+" { "add" } else { "sub" }, jv, c))?
                        }
                        _ => return Err("llvmgen: internal error: fast_forall index".to_string()),
                    },
                    _ => jv.to_string(),
                };
                if matches!(ty, Some(ARRAY_U8 | ARRAY_U16)) {
                    let elem = if ty == Some(ARRAY_U16) { "i16" } else { "i8" };
                    let g = self.op(format!("getelementptr inbounds {elem}, ptr {base}, i64 {i}"))?;
                    let x = self.op(format!("load {elem}, ptr {g}"))?;
                    return self.op(format!("zext {elem} {x} to i128"));
                }
                let g = self.op(format!("getelementptr inbounds i64, ptr {}, i64 {}", base, i))?;
                let x = self.op(format!("load i64, ptr {}", g))?;
                self.op(format!("sext i64 {} to i128", x))
            }
            _ => Ok(self.cev(e)?.a),
        }
    }

    pub fn cquant(&mut self, e: &Expr) -> R<V> {
        let x = match e {
            Expr::Quant(q) => q,
            _ => return Err("llvmgen: internal error: cquant on non-quantifier".to_string()),
        };
        if x.kind == "forall" {
            if let Some(sorted_arr) = crate::emit_common::match_sorted_requires(e) {
                // G2 B2: if the matched array is a str, skip the fast path and take the general path
                let is_str = self.cenv.get(&sorted_arr).map_or(false, |v| is_strv(&v.ty));
                let float_elements = self.cenv.get(&sorted_arr).and_then(|v| v.ty.as_deref())
                    .is_some_and(|k| crate::gtype::GType::from_key(k).mentions_f64());
                if !is_str && !float_elements && !self.cenv.get(&sorted_arr).and_then(|v| v.ty.as_deref()).is_some_and(crate::gtype::key_is_scalar_vec) {
                    let q = self.nq;
                    self.nq += 1;
                    return self.csorted(&sorted_arr, q);
                }
            }
        }
        let lo = self.cev(&x.lo)?;
        let hi = self.cev(&x.hi)?;
        let q = self.nq;
        self.nq += 1;
        let k = format!("%q{}.k", q);
        let r = format!("%q{}.r", q);
        let h = format!("%q{}.h", q);
        let kind = x.kind.as_str();
        let is_mm = kind == "max" || kind == "min";
        self.allocas.push(format!("{} = alloca i128", k));
        let rty = if kind == "forall" || kind == "exists" { "i1" } else { "i128" };
        self.allocas.push(format!("{} = alloca {}", r, rty));
        if is_mm {
            self.allocas.push(format!("{} = alloca i1", h));
        }
        self.ins(format!("store i128 {}, ptr {}", lo.a, k))?;
        if kind == "forall" {
            self.ins(format!("store i1 true, ptr {}", r))?;
        } else if kind == "exists" {
            self.ins(format!("store i1 false, ptr {}", r))?;
        } else {
            self.ins(format!("store i128 0, ptr {}", r))?;
        }
        if is_mm {
            self.ins(format!("store i1 false, ptr {}", h))?;
        }
        let cl = self.label("qc");
        let bl = self.label("qb");
        let nl = self.label("qn");
        let el = self.label("qe");
        let reads = {
            let me = &*self;
            let ok = |x: &Expr| match x {
                Expr::Var(v) => me.cenv.get(&v.name).map_or(false, |c| {
                    c.k == Kind::Arr && c.ty.as_deref() != Some(ARRAY_F64) && (matches!(v.ty.as_deref(), Some(ARRAY_U8 | ARRAY_U16)) || c.layout == "i64")
                }),
                _ => false,
            };
            crate::emit_common::fast_forall(x, &ok)
        };
        if let Some(reads) = reads {
            self.cfastpre(x, &reads, &lo.a, &hi.a, q, &el)?;
        }
        self.br(&cl)?;
        self.place(&cl);
        let kv = self.op(format!("load i128, ptr {}", k))?;
        let c = self.op(format!("icmp slt i128 {}, {}", kv, hi.a))?;
        self.condbr(&c, &bl, &el)?;
        self.place(&bl);
        self.spend()?;
        let saved = self.cenv.get(&x.var).cloned();
        self.cenv.insert(x.var.clone(), V::new(Kind::I128, kv.clone()));
        let body = &x.body;
        let b = self.cregion(&|g| g.cev(body))?;
        match saved {
            None => {
                self.cenv.remove(&x.var);
            }
            Some(s) => {
                self.cenv.insert(x.var.clone(), s);
            }
        }
        if kind == "forall" || kind == "exists" {
            let stop = self.label("qstop");
            if kind == "forall" {
                self.condbr(&b.a, &nl, &stop)?;
            } else {
                self.condbr(&b.a, &stop, &nl)?;
            }
            self.place(&stop);
            self.ins(format!("store i1 {}, ptr {}", if kind == "forall" { "false" } else { "true" }, r))?;
            self.br(&el)?;
        } else {
            let old = self.op(format!("load i128, ptr {}", r))?;
            let nv;
            if kind == "sum" {
                nv = self.checked("i128", "sadd", "+", &old, &b.a)?;
            } else if kind == "count" {
                let z = self.op(format!("zext i1 {} to i128", b.a))?;
                nv = self.op(format!("add i128 {}, {}", old, z))?;
            } else {
                let hv = self.op(format!("load i1, ptr {}", h))?;
                let cmp = self.op(format!("icmp {} i128 {}, {}", if kind == "max" { "sgt" } else { "slt" }, b.a, old))?;
                let nh = self.op(format!("xor i1 {}, true", hv))?;
                let better = self.op(format!("or i1 {}, {}", nh, cmp))?;
                nv = self.op(format!("select i1 {}, i128 {}, i128 {}", better, b.a, old))?;
                self.ins(format!("store i1 true, ptr {}", h))?;
            }
            self.ins(format!("store i128 {}, ptr {}", nv, r))?;
            self.br(&nl)?;
        }
        self.place(&nl);
        let k2 = self.op(format!("add i128 {}, 1", kv))?;
        self.ins(format!("store i128 {}, ptr {}", k2, k))?;
        self.br(&cl)?;
        self.place(&el);
        if is_mm {
            let hv = self.op(format!("load i1, ptr {}", h))?;
            self.guard(&hv, Fail::Panic1("pruv_panic_undefined", format!("{} over an empty range", kind)), false)?;
        }
        let res = self.op(format!("load {}, ptr {}", rty, r))?;
        Ok(V::new(if rty == "i1" { Kind::I1 } else { Kind::I128 }, res))
    }
}

fn cmp_name(op: &str, signed: bool) -> R<&'static str> {
    match op {
        "==" => Ok("eq"),
        "!=" => Ok("ne"),
        "<" => Ok(if signed { "slt" } else { "ult" }),
        "<=" => Ok(if signed { "sle" } else { "ule" }),
        ">" => Ok(if signed { "sgt" } else { "ugt" }),
        ">=" => Ok(if signed { "sge" } else { "uge" }),
        _ => Err(format!("'{}'", op)),
    }
}

/// P3-F1: emit_common::fuse_map(f) when the result and the fused parameter arrays are plain i64 heap arrays, else None
fn fuse_plan_ll(m: &Mod, f: &Function) -> Option<crate::emit_common::FusePlan> {
    let plan = crate::emit_common::fuse_map(f)?;
    let l = match f.body.first() {
        Some(Stmt::Let(l)) => l,
        _ => return None,
    };
    if m.stack.contains(l) {
        return None;
    }
    if m.storage.layout_of(f) != "i64" || m.storage.layout_of(&l.value) != "i64" {
        return None;
    }
    if f.params.iter().any(|p| plan.arrs.contains(&p.name) && m.storage.layout_of(p) != "i64") {
        return None;
    }
    Some(plan)
}

/// P3-F1: the map element expression of a fused loop with wrapping i64 arithmetic (no nsw)
fn fuse_elem_ll(g: &mut FnGen, e: &Expr, xs: &HashMap<String, String>) -> R<String> {
    match e {
        Expr::IntLit(l) => Ok(l.value.clone()),
        Expr::Index(ix) => {
            let name = match &*ix.array {
                Expr::Var(v) => v.name.clone(),
                _ => return Err("llvmgen: internal error: fuse array".to_string()),
            };
            xs.get(&name).cloned().ok_or_else(|| format!("'{}'", name))
        }
        Expr::Binary(b) => {
            let l = fuse_elem_ll(g, &b.left, xs)?;
            let r = fuse_elem_ll(g, &b.right, xs)?;
            let op = match b.op.as_str() {
                "+" => "add",
                "-" => "sub",
                "*" => "mul",
                other => return Err(format!("'{}'", other)),
            };
            g.op(format!("{} i64 {}, {}", op, l, r))
        }
        other => Err(format!("llvmgen: internal error: fuse element {:?}", other)),
    }
}

/// P3-F1 (pruv-internal/notes/docs/P3_FUSE_DESIGN.md decision 5): the fused requires path of an element-wise map, emitted after the prefix
/// requires. A failed guard or a set flag continues at the slow path (the trailing requires) in block fzs.
fn fuse_ll(g: &mut FnGen, f: &Function, plan: &crate::emit_common::FusePlan) -> R<()> {
    let arr = |g: &FnGen, x: &str| -> R<V> { g.cenv.get(x).cloned().ok_or_else(|| format!("'{}'", x)) };
    let n = arr(g, &plan.n_arr)?.b;
    let mut conds: Vec<String> = Vec::new();
    for x in plan.arrs.iter().filter(|x| **x != plan.n_arr) {
        let xb = arr(g, x)?.b;
        conds.push(g.op(format!("icmp eq i64 {}, {}", xb, n))?);
    }
    let zx = g.op(format!("zext i64 {} to i128", n))?;
    let need = g.op(format!("mul i128 {}, {}", zx, plan.arrs.len()))?;
    let budget = match &g.budget {
        Some(b) => b.clone(),
        None => return Err("llvmgen: internal error: no iteration budget slot".to_string()),
    };
    let bl = g.op(format!("load i64, ptr {}", budget))?;
    let bw = g.op(format!("sext i64 {} to i128", bl))?;
    conds.push(g.op(format!("icmp sle i128 {}, {}", need, bw))?);
    let mut ok = conds[0].clone();
    for c in &conds[1..] {
        ok = g.op(format!("and i1 {}, {}", ok, c))?;
    }
    let pre = g.label("fzp");
    let slow = g.label("fzs");
    g.condbr(&ok, &pre, &slow)?;
    g.place(&pre);
    let p = g.op(format!("call ptr @pruv_alloc(i64 {}, i64 0)", n))?;
    let q = g.nq;
    g.nq += 1;
    let j = format!("%q{}.j", q);
    let bad = format!("%q{}.f", q);
    g.allocas.push(format!("{} = alloca i64", j));
    g.allocas.push(format!("{} = alloca i1", bad));
    g.ins(format!("store i64 0, ptr {}", j))?;
    g.ins(format!("store i1 false, ptr {}", bad))?;
    let fc = g.label("fzc");
    let fb = g.label("fzb");
    let fe = g.label("fze");
    let fr = g.label("fzr");
    let ff = g.label("fzf");
    g.br(&fc)?;
    g.place(&fc);
    let jv = g.op(format!("load i64, ptr {}", j))?;
    let lt = g.op(format!("icmp slt i64 {}, {}", jv, n))?;
    g.condbr(&lt, &fb, &fe)?;
    g.place(&fb);
    let mut xs: HashMap<String, String> = HashMap::new();
    for x in &plan.arrs {
        let xa = arr(g, x)?.a;
        let gp = g.op(format!("getelementptr inbounds i64, ptr {}, i64 {}", xa, jv))?;
        let v = g.op(format!("load i64, ptr {}", gp))?;
        xs.insert(x.clone(), v);
    }
    let kv = g.op(format!("sext i64 {} to i128", jv))?;
    let mut acc = g.op(format!("load i1, ptr {}", bad))?;
    for r in &f.requires[plan.start..] {
        let qn = match r {
            Expr::Quant(qn) => qn,
            _ => return Err("llvmgen: internal error: fuse requires".to_string()),
        };
        let pv = g.cfast(&qn.body, &qn.var, &kv, &jv, Some(&xs))?;
        let nv = g.op(format!("xor i1 {}, true", pv))?;
        acc = g.op(format!("or i1 {}, {}", acc, nv))?;
    }
    g.ins(format!("store i1 {}, ptr {}", acc, bad))?;
    let ev = fuse_elem_ll(g, &plan.elem, &xs)?;
    let gp = g.op(format!("getelementptr inbounds i64, ptr {}, i64 {}", p, jv))?;
    g.ins(format!("store i64 {}, ptr {}", ev, gp))?;
    let j1 = g.op(format!("add i64 {}, 1", jv))?;
    g.ins(format!("store i64 {}, ptr {}", j1, j))?;
    g.br(&fc)?;
    g.place(&fe);
    let bv = g.op(format!("load i1, ptr {}", bad))?;
    g.condbr(&bv, &ff, &fr)?;
    g.place(&fr);
    let a = g.op(format!("insertvalue {} undef, ptr {}, 0", ARR, p))?;
    let r1 = g.op(format!("insertvalue {} {}, i64 {}, 1", ARR, a, n))?;
    let r2 = g.op(format!("insertvalue {} {}, i64 {}, 2", ARR, r1, n))?; // P3: cap == len
    g.term(format!("ret {} {}", ARR, r2))?;
    g.place(&ff);
    g.ins(format!("call void @pruv_free(ptr {}, i64 {})", p, n))?;
    g.br(&slow)?;
    g.place(&slow);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn entry_of(
    m: &mut Mod,
    tt: &TypeTable,
    funcs: &HashMap<String, &Function>,
    f: &Function,
    trust: bool,
    budget: u64,
    cost: bool,
    verified: bool,
) -> R<String> {
    let mut g = FnGen::new(m, tt, funcs, f, true);
    g.facts = verified; // GAPFIX-14c3 audit: `!range` in `entry_of` contract code only in verified builds
    let mut params = ir_params(f, tt, &g.m.resize_params);
    let rt = ir_ret(tt, f); // G9 A3: "void" for an extended result (output storage is the leading `ptr %out`)
    if trust && !cost {
        g.place("start");
    } else {
        g.bind_contract_params()?;
        let bname = "%req.budget".to_string();
        g.budget = Some(bname.clone());
        g.allocas.push(format!("{} = alloca i64", bname));
        g.ins(format!("store i64 {}, ptr {}", budget, bname))?;
        // P3-F1: verified checked entries
        let plan = if verified && !trust && !cost { fuse_plan_ll(&*g.m, f) } else { None };
        let mut checked_until = 0;
        for (k, r) in f.requires.iter().enumerate().filter(|_| !trust) {
            if let Some(p) = &plan {
                if k == p.start {
                    fuse_ll(&mut g, f, p)?;
                }
            }
            if k < checked_until { continue; }
            // G4: the source-qualified identity, not the stem
            let guard = |g: &mut FnGen, pred: &str, clause: &Expr| {
                let disp = g.m.fn_disp.get(&f.name).cloned().unwrap_or_else(|| f.name.clone());
                let msg_fn = g.m.string(&disp);
                let msg_ex = g.m.string(&crate::emit_common::show(clause));
                g.guard(pred, Fail::Requires(msg_fn, msg_ex), false)
            };
            let range = crate::codegen::float_entry_range(r, &f.requires[k + 1..]);
            let (pred, n) = range.as_ref().map_or((Some(r), 0), |(p, n)| (p.as_ref(), *n));
            if let Some(pred) = pred {
                let c = g.cregion(&|g2| g2.cev(pred))?;
                guard(&mut g, &c.a, r)?;
            }
            if n != 0 {
                checked_until = k + 1 + n;
                let mut flags = Vec::new();
                for bound in &f.requires[k + 1..checked_until] {
                    flags.push((g.cregion(&|g2| g2.cev(bound))?.a, bound));
                }
                let mut all = flags[0].0.clone();
                for (flag, _) in &flags[1..] { all = g.op(format!("and i1 {all}, {flag}"))?; }
                let ok = g.label("ranges_ok");
                let bad = g.label("ranges_failed");
                g.condbr(&all, &ok, &bad)?;
                g.place(&bad);
                let c = g.cregion(&|g2| g2.cev(r))?;
                guard(&mut g, &c.a, r)?;
                for (flag, bound) in flags { guard(&mut g, &flag, bound)?; }
                g.br(&ok)?;
                g.place(&ok);
            }
        }
    }
    if cost {
        let expr = f.cost.as_ref().ok_or_else(|| "missing cost bound".to_string())?;
        // LG15 (G-LG12-5): a G9 diagnostic raised here names the cost clause
        let value = g.cregion(&|g2| g2.cev(expr)).map_err(|e| match e.strip_prefix(G9_DIAG_TAG) {
            Some(rest) => format!("{}{}", G9_COST_DIAG_TAG, rest),
            None => e,
        })?;
        g.term(format!("ret i128 {}", value.a))?;
        params.retain(|(_, n)| n != "%out");
        return Ok(g.render(&format!("define internal i128 @{}__pruv_cost({})", mangle(&f.name), sig_text(&params, Some(f)))));
    }
    let args = params.iter().map(|(t, n)| format!("{} {}", t, n)).collect::<Vec<_>>().join(", ");
    let callee = format!("@{}__pruv_body", mangle(&f.name));
    if f.ret == "unit" || rt == "void" {
        g.ins(format!("call void {}({})", callee, args))?;
        g.term("ret void".to_string())?;
    } else {
        let r = g.op(format!("call {} {}({})", rt, callee, args))?;
        g.term(format!("ret {} {}", rt, r))?;
    }
    Ok(g.render(&format!("define internal {} @{}__pruv_entry({})", rt, mangle(&f.name), sig_text(&params, Some(f)))))
}

// ======================================================================================================================
// G9 A3: recursive values and aggregate buffer fields (docs/G9_SPEC.md 4, 6, 7, 13); counterpart of the g9_* section of
// llvmgen.py (see its design note: layout, values, ownership, calls and the stable helper names).
// ======================================================================================================================

/// [(variant name or None, tag or None, fields)] in declaration order
type Var9<'t> = (Option<&'t str>, Option<usize>, &'t [FieldDecl]);

/// A function that stands in for `None` (the helper generators have no function): never read by the helper code.
fn dummy_fn() -> Function {
    Function { products: Vec::new(), borrow_from: None, borrowed_result: false,
        line: 0,
        col: 0,
        name: String::new(),
        params: vec![],
        ret: "unit".to_string(),
        effects: vec![],
        requires: vec![],
        ensures: vec![],
        body: vec![],
        ret_refine: None,
        tparams: vec![],
        foreign: None,
        cost: None, decreases: None, small_bound: None, x_auto: None, opaque: false, pred: false, lemma: false, ens_sym: false, attribute: None,
    }
}

/// SD-LANG-18 end audit (B): some statement of `body` (at any depth) assigns `root` or a field / element under it
fn writes_root(body: &[Stmt], root: &str) -> bool {
    body.iter().any(|s| match s {
        Stmt::Assign(a) => a.name == root,
        Stmt::FieldAssign(a) => a.name == root,
        Stmt::IndexAssign(a) => a.name == root,
        Stmt::If(i) => writes_root(&i.then, root) || writes_root(&i.els, root),
        Stmt::While(w) => writes_root(&w.body, root),
        Stmt::ForMap(m) => writes_root(&m.body, root),
        Stmt::Match(m) => m.arms.iter().any(|a| writes_root(&a.body, root)) || writes_root(&m.els, root),
        _ => false,
    })
}

fn g9_gep(g: &mut FnGen, t: &str, p: &str, idx: usize) -> R<String> {
    g.op(format!("getelementptr inbounds {}, ptr {}, i32 0, i32 {}", t, p, idx))
}

fn g9_variants(d: &TypeDecl) -> Vec<Var9<'_>> {
    match d {
        TypeDecl::Struct(s) => vec![(None, None, s.fields.as_slice())],
        TypeDecl::Enum(e) => e
            .variants
            .iter()
            .enumerate()
            .map(|(i, v)| (Some(v.name.as_str()), Some(i), v.fields.as_slice()))
            .collect(),
    }
}

fn g9_field_gep(g: &mut FnGen, ty: &str, p: &str, vn: Option<&str>, i: usize) -> R<String> {
    let t = variant_type(g.tt, ty, vn, false);
    let idx = field_index(g.tt, ty, vn, i, false)?;
    g9_gep(g, &t, p, idx)
}

/// emit(variant name, fields) for the variants in vs. A struct runs it inline. An enum switches on the tag of the value
/// at `base` and continues, on every path, at a join label that is left as the current block.
fn g9_each_variant<'a>(
    g: &mut FnGen<'a>,
    ty: &str,
    d: &TypeDecl,
    base: &str,
    vs: &[Var9<'_>],
    emit: &mut dyn FnMut(&mut FnGen<'a>, Option<&str>, &[FieldDecl]) -> R<()>,
) -> R<()> {
    if let TypeDecl::Struct(_) = d {
        for (vn, _t, fs) in vs {
            emit(g, *vn, fs)?;
        }
        return Ok(());
    }
    if vs.is_empty() {
        return Ok(());
    }
    let tp = g.tag_ptr(ty, base)?;
    let tag = g.read_enum_tag(ty, &tp)?;
    let done = g.label("gdone");
    let mut lbls: Vec<String> = Vec::new();
    for _ in vs {
        lbls.push(g.label("gv"));
    }
    let mut cases: Vec<String> = Vec::new();
    for ((_vn, t, _fs), l) in vs.iter().zip(&lbls) {
        cases.push(format!("i64 {}, label %{}", t.unwrap_or(0), l));
    }
    g.term(format!("switch i64 {}, label %{} [ {} ]", tag, done, cases.join(" ")))?;
    for ((vn, _t, fs), l) in vs.iter().zip(&lbls) {
        g.place(l);
        emit(g, *vn, fs)?;
        g.br(&done)?;
    }
    g.place(&done);
    Ok(())
}

/// (size, align) SSA names of the node type T computed by the backend from the target layout
fn g9_node_layout(g: &mut FnGen, t: &str) -> R<(String, String)> {
    let z = g.op(format!("getelementptr {}, ptr null, i32 1", t))?;
    let size = g.op(format!("ptrtoint ptr {} to i64", z))?;
    let a = g.op(format!("getelementptr {{ i8, {} }}, ptr null, i32 0, i32 1", t))?;
    let align = g.op(format!("ptrtoint ptr {} to i64", a))?;
    Ok((size, align))
}

fn g9_drop_text(m: &mut Mod, tt: &TypeTable, d: &TypeDecl) -> R<String> {
    let ty = d.name().to_string();
    let df = dummy_fn();
    let funcs: HashMap<String, &Function> = HashMap::new();
    let mut g = FnGen::new(&mut *m, tt, &funcs, &df, true);
    g.place("start");
    let vs: Vec<Var9<'_>> = g9_variants(d)
        .into_iter()
        .filter(|(_, _, fs)| fs.iter().any(|f| !f.borrowed && g.owned_field(&f.ty)))
        .collect();
    g9_each_variant(&mut g, &ty, d, "%v", &vs, &mut |g, vn, fs| {
        for (i, f) in fs.iter().enumerate() {
            let ft = f.ty.as_str();
            if f.borrowed || !g.owned_field(ft) {
                continue; // R-6g9-2: a `ref` field owns nothing
            }
            let gp = g9_field_gep(g, &ty, "%v", vn, i)?;
            if g.fb(&ty, vn, &f.name) {
                // a boxed child: its contents first, then its node
                let c = g.op(format!("load ptr, ptr {}", gp))?;
                g.ins(format!("call void @pruv_dropnode__{}(ptr {})", ft, c))?;
            } else if is_arr_name(ft) {
                let x = g.op(format!("load {}, ptr {}", ARR, gp))?;
                let av = g.unpack(&x, ft, false)?; // P3: freed with its cap
                g.free_val(&av)?;
            } else if is_collection(ft) {
                g.drop_slot(&V { ty: Some(ft.to_string()), ..V::new(Kind::Coll, gp) })?;
            } else {
                g.drop_agg_slot(ft, &gp)?;
            }
        }
        Ok(())
    })?;
    g.term("ret void".to_string())?;
    Ok(g.render(&format!("define internal void @pruv_drop__{}(ptr %v)", d.name())))
}

// A record copy must own its own table and buffers. Reinsert each live entry using
// the same hash/slot logic as insertion, reserving once for the live count.
fn clone_string_map(g: &mut FnGen, ty: &str, handle: &str) -> R<String> {
    let unit = g.use_map(ty);
    let elem = native_map_value(ty).unwrap();
    g.m.capacity_maps.insert(unit.clone());
    let len = g.op(format!("load i64, ptr {handle}"))?;
    let dest = g.op(format!("call ptr @pruv_{unit}_map_with_capacity(i64 {len})"))?;
    let header = format!("%pruv_{unit}_map");
    let countp = g9_gep(g, &header, handle, 1)?;
    let count = g.op(format!("load i64, ptr {countp}"))?;
    let tablep = g9_gep(g, &header, handle, 2)?;
    let table = g.op(format!("load ptr, ptr {tablep}"))?;
    let entry = format!("%pruv_{unit}_entry");
    g9_vec_each(g, &count, &mut |g, i| {
        let node = g.op(format!("getelementptr {entry}, ptr {table}, i64 {i}"))?;
        let tag = g.op(format!("load i64, ptr {node}"))?;
        let live = g.op(format!("icmp ne i64 {tag}, 0"))?;
        let copy = g.label("copyentry");
        let done = g.label("copied");
        g.condbr(&live, &copy, &done)?;
        g.place(&copy);
        let key = g9_gep(g, &entry, &node, 1)?;
        let data = g.op(format!("load ptr, ptr {key}"))?;
        let lenp = g9_gep(g, ARR, &key, 1)?;
        let n = g.op(format!("load i64, ptr {lenp}"))?;
        let bytes = g.op(format!("call ptr @pruv_copy_v2(ptr {data}, i64 {n}, i64 1, i64 1)"))?;
        let slot = g.op(format!("call ptr @pruv_{unit}_map_insert(ptr {dest}, ptr {bytes}, i64 {n}, i64 {n})"))?;
        let src = g9_gep(g, &entry, &node, 2)?;
        let value = g.load(&V { k: vkind(elem), ..V::agg(src, elem) })?;
        let value = if g.is_ext(elem) { g.clone_val(&value)? } else { value };
        g.ins(format!("store {} {}, ptr {slot}", lty(elem), value.a))?;
        g.br(&done)?;
        g.place(&done);
        Ok(())
    })?;
    Ok(dest)
}

fn g9_clone_text(m: &mut Mod, tt: &TypeTable, d: &TypeDecl) -> R<String> {
    let ty = d.name().to_string();
    let tl = lty(&ty);
    let df = dummy_fn();
    let funcs: HashMap<String, &Function> = HashMap::new();
    let mut g = FnGen::new(&mut *m, tt, &funcs, &df, true);
    g.place("start");
    // shallow copy: scalars, inactive null/zero slots; owners are fixed below
    let v0 = g.op(format!("load {}, ptr %src", tl))?;
    g.ins(format!("store {} {}, ptr %dst", tl, v0))?;
    let vs: Vec<Var9<'_>> = g9_variants(d)
        .into_iter()
        .filter(|(_, _, fs)| fs.iter().any(|f| !f.borrowed && g.owned_field(&f.ty)))
        .collect();
    g9_each_variant(&mut g, &ty, d, "%src", &vs, &mut |g, vn, fs| {
        for (i, f) in fs.iter().enumerate() {
            let ft = f.ty.as_str();
            if f.borrowed || !g.owned_field(ft) {
                continue; // R-6g9-2: a `ref` field is the pair, copied by the shallow copy above
            }
            let gs = g9_field_gep(g, &ty, "%src", vn, i)?;
            let gd = g9_field_gep(g, &ty, "%dst", vn, i)?;
            if g.fb(&ty, vn, &f.name) {
                let c = g.op(format!("load ptr, ptr {}", gs))?;
                let nb = g.op(format!("call ptr @pruv_clonenode__{}(ptr {})", ft, c))?;
                g.ins(format!("store ptr {}, ptr {}", nb, gd))?;
            } else if is_arr_name(ft) {
                let x = g.op(format!("load {}, ptr {}", ARR, gs))?;
                let p = g.op(format!("extractvalue {} {}, 0", ARR, x))?;
                let n = g.op(format!("extractvalue {} {}, 1", ARR, x))?;
                let np = if let Some(size) = declared_buffer_size(&elem_ty(ft)) {
                    g.op(format!("call ptr @pruv_copy_v2(ptr {}, i64 {}, i64 {size}, i64 {size})", p, n))?
                } else {
                    g.op(format!("call ptr @pruv_copy(ptr {}, i64 {})", p, n))?
                };
                let a1 = g.op(format!("insertvalue {} {}, ptr {}, 0", ARR, x, np))?;
                let a2 = g.op(format!("insertvalue {} {}, i64 {}, 2", ARR, a1, n))?; // P3: the new block holds exactly len elements
                g.ins(format!("store {} {}, ptr {}", ARR, a2, gd))?;
            } else if ft == "boxed_str" || owns_positive(ft) || g.record_option(ft) {
                let v = g.load(&V::agg(gs, ft))?;
                let copy = g.clone_val(&v)?;
                g.ins(format!("store {} {}, ptr {gd}", lty(ft), copy.a))?;
            } else if let Some(elem) = native_vec_elem(ft) {
                let deque = native_deque(ft);
                g.m.vec_elems.insert((elem.to_string(), deque));
                g.ins(format!("call void @pruv_{}clone__{esym}(ptr {gs}, ptr {gd})", native_vec_tag(deque), esym = mangle(elem)))?;
            } else if is_collection(ft) {
                let handle = g.op(format!("load ptr, ptr {gs}"))?;
                let nn = g.op(format!("icmp ne ptr {handle}, null"))?;
                let clone = g.label("gclone");
                let done = g.label("gdone");
                g.condbr(&nn, &clone, &done)?;
                g.place(&clone);
                let value = if native_string_map(ft) {
                    clone_string_map(g, ft, &handle)?
                } else {
                    let sym = crate::foreign_shim::clone_sym(ft)?;
                    g.g6_call(&sym, "ptr", &[("ptr".to_string(), handle)])?
                };
                g.ins(format!("store ptr {value}, ptr {gd}"))?;
                g.br(&done)?;
                g.place(&done);
            } else {
                g.ins(format!("call void @pruv_clone__{}(ptr {}, ptr {})", ft, gs, gd))?;
            }
        }
        Ok(())
    })?;
    g.term("ret void".to_string())?;
    Ok(g.render(&format!("define internal void @pruv_clone__{}(ptr %src, ptr %dst)", d.name())))
}

/// box / dropnode / clonenode of a type that is the target of a boxed edge
fn g9_node_texts(m: &mut Mod, tt: &TypeTable, d: &TypeDecl) -> R<Vec<String>> {
    let n = d.name().to_string();
    let tl = lty(&n);
    let mut out: Vec<String> = Vec::new();
    let df = dummy_fn();
    let funcs: HashMap<String, &Function> = HashMap::new();
    {
        let mut g = FnGen::new(&mut *m, tt, &funcs, &df, true);
        g.place("start");
        let (size, align) = g9_node_layout(&mut g, &tl)?;
        let p = g.op(format!("call ptr @pruv_node_alloc_v1(i64 {}, i64 {})", size, align))?;
        g.ins(format!("store {} %v, ptr {}", tl, p))?;
        g.term(format!("ret ptr {}", p))?;
        out.push(g.render(&format!("define internal ptr @pruv_box__{}({} %v)", n, tl)));
    }
    {
        let mut g = FnGen::new(&mut *m, tt, &funcs, &df, true);
        g.place("start");
        let end = if g.m.owned_collection_fields {
            let live = g.op("icmp ne ptr %n, null".to_string())?;
            let drop = g.label("ndrop");
            let end = g.label("ndone");
            g.condbr(&live, &drop, &end)?;
            g.place(&drop);
            Some(end)
        } else {
            None
        };
        g.ins(format!("call void @pruv_drop__{}(ptr %n)", n))?;
        let (size, align) = g9_node_layout(&mut g, &tl)?;
        g.ins(format!("call void @pruv_node_free_v1(ptr %n, i64 {}, i64 {})", size, align))?;
        if let Some(end) = end {
            g.br(&end)?;
            g.place(&end);
        }
        g.term("ret void".to_string())?;
        out.push(g.render(&format!("define internal void @pruv_dropnode__{}(ptr %n)", n)));
    }
    {
        let mut g = FnGen::new(&mut *m, tt, &funcs, &df, true);
        g.place("start");
        let (size, align) = g9_node_layout(&mut g, &tl)?;
        let p = g.op(format!("call ptr @pruv_node_alloc_v1(i64 {}, i64 {})", size, align))?;
        g.ins(format!("call void @pruv_clone__{}(ptr %src, ptr {})", n, p))?;
        g.term(format!("ret ptr {}", p))?;
        out.push(g.render(&format!("define internal ptr @pruv_clonenode__{}(ptr %src)", n)));
    }
    Ok(out)
}

/// size / equality walk into t: a nominal value, or Option / Result of one
/// Visit the initialized elements in index order. The callback may emit its own blocks.
fn g9_vec_each(
    g: &mut FnGen,
    len: &str,
    visit: &mut impl FnMut(&mut FnGen, &str) -> R<()>,
) -> R<()> {
    g9_range_each(g, "0", len, visit)
}

/// Visit the indexes `from..to` (unsigned, `from <= to`) in increasing order.
fn g9_range_each(
    g: &mut FnGen,
    from: &str,
    len: &str,
    visit: &mut impl FnMut(&mut FnGen, &str) -> R<()>,
) -> R<()> {
    let start = g.cur.clone();
    let head = g.label("vloop");
    let body = g.label("vbody");
    let latch = g.label("vnext");
    let done = g.label("vend");
    g.br(&head)?;
    g.place(&head);
    let next = g.tmp();
    let i = g.op(format!("phi i64 [ {from}, %{start} ], [ {next}, %{latch} ]"))?;
    let more = g.op(format!("icmp ult i64 {i}, {len}"))?;
    g.condbr(&more, &body, &done)?;
    g.place(&body);
    visit(g, &i)?;
    g.br(&latch)?;
    g.place(&latch);
    g.ins(format!("{next} = add i64 {i}, 1"))?;
    g.br(&head)?;
    g.place(&done);
    Ok(())
}

/// GAPFIX-5L: one comparator / keyed sort site (callback, element layout, slot size, the insertion sort's held slot).
struct SortCb<'f> {
    f: &'f Function,
    keyed: bool,
    elem: String,
    lt: String,
    size: String,
    hold: String,
    /// GAPFIX-32: the lowered read captures of a comparator closure, after the element arguments
    extra: Vec<String>,
    /// GAPFIX-32: the number of capture parameters (one capture may lower to several IR arguments in `extra`)
    caps: usize,
}

struct NativeVec {
    data: String,
    len: String,
    cap: String,
    head: Option<String>,
}

impl NativeVec {
    fn unpack(g: &mut FnGen, v: &str, deque: bool) -> R<Self> {
        let header = native_vec_header(deque);
        let data = g.op(format!("extractvalue {header} {v}, 0"))?;
        let len = g.op(format!("extractvalue {header} {v}, 1"))?;
        let cap = g.op(format!("extractvalue {header} {v}, 2"))?;
        let head = if deque { Some(g.op(format!("extractvalue {header} {v}, 3"))?) } else { None };
        Ok(Self { data, len, cap, head })
    }

    fn offset(&self, g: &mut FnGen, index: &str) -> R<String> {
        let Some(head) = &self.head else { return Ok(index.to_string()) };
        // The ring is accessed only at valid indexes and nonzero capacity.
        let sum = g.op(format!("add i64 {head}, {index}"))?;
        g.op(format!("urem i64 {sum}, {}", self.cap))
    }

    fn slot(&self, g: &mut FnGen, lt: &str, index: &str) -> R<String> {
        let offset = self.offset(g, index)?;
        g.op(format!("getelementptr inbounds {lt}, ptr {}, i64 {offset}", self.data))
    }

    // SD-LANG-17 (R-6e-32b, gap 57): move the initialized elements in logical order during growth or conversion.
    fn move_into(&self, g: &mut FnGen, lt: &str, dst: &str) -> R<()> {
        g9_vec_each(g, &self.len, &mut |g, i| {
            let src = self.slot(g, lt, i)?;
            let dest = g.op(format!("getelementptr inbounds {lt}, ptr {dst}, i64 {i}"))?;
            let value = g.op(format!("load {lt}, ptr {src}"))?;
            g.ins(format!("store {lt} {value}, ptr {dest}"))
        })
    }
}

fn g9_vec_texts(m: &mut Mod, tt: &TypeTable, elem: &str, deque: bool, budget: Option<u64>) -> R<Vec<String>> {
    let tl = if matches!(elem, "bool" | "u8") { "i8".into() } else { lty(elem) };
    let header = native_vec_header(deque);
    let tag = native_vec_tag(deque);
    let extended = is_ext_t(tt, elem);
    // String and LG7-6 row elements own a buffer: the drop clears (each slot freed once), the clone copies each slot
    let owned_slot = text_slot(elem) || elem == "string" || nested_row_elem(elem).is_some();
    let df = dummy_fn();
    let funcs = HashMap::new();
    let mut out = Vec::new();
    {
        let mut g = FnGen::new(m, tt, &funcs, &df, true);
        g.place("start");
        let value = g.op(format!("load {header}, ptr %v"))?;
        let vec = NativeVec::unpack(&mut g, &value, deque)?;
        let (data, cap) = (&vec.data, &vec.cap);
        if deque || owned_slot {
            g.ins(format!("call void @pruv_{tag}clear__{esym}(ptr %v)", esym = mangle(elem)))?;
        } else if extended {
            g9_vec_each(&mut g, &vec.len, &mut |g, i| {
                let p = vec.slot(g, &tl, i)?;
                g.drop_agg_slot(elem, &p)
            })?;
        }
        let free = g.label("vfree");
        let done = g.label("vdone");
        let nonempty = g.op(format!("icmp ne i64 {cap}, 0"))?;
        g.condbr(&nonempty, &free, &done)?;
        g.place(&free);
        let (size, align) = g9_node_layout(&mut g, &tl)?;
        let bytes = g.op(format!("mul i64 {cap}, {size}"))?;
        if g.m.track_handoffs && (vec_scalar(elem) || elem == "u8" || g.m.record_handoffs.contains(elem)) {
            g.ins(format!("call void @pruv_handoff_update(ptr {data}, ptr null, i64 0)"))?;
        }
        g.ins(format!("call void @pruv_node_free_v1(ptr {data}, i64 {bytes}, i64 {align})"))?;
        g.br(&done)?;
        g.place(&done);
        g.term("ret void".to_string())?;
        // LG-LLVM-8: the drop of a flat buffer (no element drops) is a capacity test and one free, as Rust's inlined
        // `drop_in_place::<Vec<T>>`. Left out of line, the failure pads of a loop's guards keep calling it with the
        // local's slot address, so the String / Vec local stays in memory (a store of ptr/len/cap and a zero fill per
        // `move` on every push) instead of in registers (xfernames cut_title).
        let attr = if deque || owned_slot || extended { "" } else { " alwaysinline" };
        out.push(g.render(&format!("define internal void @pruv_{tag}drop__{esym}(ptr %v){attr}", esym = mangle(elem))));
    }
    if deque || owned_slot {
        let mut g = FnGen::new(m, tt, &funcs, &df, true);
        g.place("start");
        let value = g.op(format!("load {header}, ptr %v"))?;
        let vec = NativeVec::unpack(&mut g, &value, deque)?;
        if extended {
            g9_vec_each(&mut g, &vec.len, &mut |g, i| {
                let p = vec.slot(g, &tl, i)?;
                g.drop_agg_slot(elem, &p)
            })?;
        }
        let reset_fields: &[usize] = if deque { &[1, 3] } else { &[1] };
        for &field in reset_fields {
            let p = g9_gep(&mut g, header, "%v", field)?;
            g.ins(format!("store i64 0, ptr {p}"))?;
        }
        if !deque && g.m.record_handoffs.contains(elem) {
            g.ins(format!("call void @pruv_record_length(ptr {}, i64 0)", vec.data))?;
        }
        g.term("ret void".to_string())?;
        out.push(g.render(&format!("define internal void @pruv_{tag}clear__{esym}(ptr %v)", esym = mangle(elem))));
    }
    {
        let mut g = FnGen::new(m, tt, &funcs, &df, true);
        g.place("start");
        let value = if elem == "u8" && !deque {
            // LMAPAU-P1: a String element of a read host Vec<String> (bindings STRINGS_VIEW) has a valid ptr and len
            // word only, so the clone reads those two words (its cap is not used)
            let d = g.op("load ptr, ptr %src".to_string())?;
            let lp = g9_gep(&mut g, header, "%src", 1)?;
            let l = g.op(format!("load i64, ptr {lp}"))?;
            let a = g.op(format!("insertvalue {header} zeroinitializer, ptr {d}, 0"))?;
            g.op(format!("insertvalue {header} {a}, i64 {l}, 1"))?
        } else {
            g.op(format!("load {header}, ptr %src"))?
        };
        let vec = NativeVec::unpack(&mut g, &value, deque)?;
        let (src, len) = (&vec.data, &vec.len);
        let empty = g.label("vempty");
        let copy = g.label("vcopy");
        let zero = g.op(format!("icmp eq i64 {len}, 0"))?;
        g.condbr(&zero, &empty, &copy)?;
        g.place(&empty);
        g.ins(format!("store {header} zeroinitializer, ptr %dst"))?;
        g.term("ret void".to_string())?;
        g.place(&copy);
        let (size, align) = g9_node_layout(&mut g, &tl)?;
        let bytes = g.op(format!("mul i64 {len}, {size}"))?;
        let dst = g.op(format!("call ptr @pruv_node_realloc_v1(ptr null, i64 0, i64 {bytes}, i64 {align})"))?;
        if extended || deque {
            g9_vec_each(&mut g, len, &mut |g, i| {
                let sp = vec.slot(g, &tl, i)?;
                let dp = g.op(format!("getelementptr inbounds {tl}, ptr {dst}, i64 {i}"))?;
                if let Some(inner) = native_vec_elem(elem).filter(|_| owned_slot) {
                    g.ins(format!("call void @pruv_vclone__{}(ptr {sp}, ptr {dp})", mangle(inner)))
                } else if text_slot(elem) {
                    let value = g.load(&V::agg(sp, elem))?;
                    let copy = g.clone_val(&value)?;
                    g.ins(format!("store {tl} {}, ptr {dp}", copy.a))
                } else if extended {
                    g.ins(format!("call void @pruv_clone__{elem}(ptr {sp}, ptr {dp})"))
                } else {
                    let value = g.op(format!("load {tl}, ptr {sp}"))?;
                    g.ins(format!("store {tl} {value}, ptr {dp}"))
                }
            })?;
        } else {
            g.ins(format!("call void @llvm.memcpy.p0.p0.i64(ptr {dst}, ptr {src}, i64 {bytes}, i1 false)"))?;
        }
        let a = g.op(format!("insertvalue {header} zeroinitializer, ptr {dst}, 0"))?;
        let b = g.op(format!("insertvalue {header} {a}, i64 {len}, 1"))?;
        let c = g.op(format!("insertvalue {header} {b}, i64 {len}, 2"))?;
        g.ins(format!("store {header} {c}, ptr %dst"))?;
        g.term("ret void".to_string())?;
        out.push(g.render(&format!("define internal void @pruv_{tag}clone__{esym}(ptr %src, ptr %dst)", esym = mangle(elem))));
    }
    if elem == "u8" { return Ok(out); }
    {
        let mut g = FnGen::new(m, tt, &funcs, &df, true);
        g.place("start");
        let value = g.op(format!("load {header}, ptr %v"))?;
        let vec = NativeVec::unpack(&mut g, &value, deque)?;
        let len = &vec.len;
        let fail = |panic, drop_element| Fail::VecPush { elem: elem.to_string(), deque, drop_element, panic };
        const BUDGET_PANIC: &str = "call void @pruv_panic_vec_push_v1(i64 1)";
        // 4.4o-VP / LG7-B4: a view list's push guard is emitted only when unverified (the verifier proves it)
        if vec_scalar(elem) || (g.m.foreign_requires && (!matches!(elem, VIEW_ELEM | RECORD_REF) || !g.m.verified)) {
            let bounded = g.op(format!("icmp ult i64 {len}, {}", 1u64 << 40))?;
            g.guard(&bounded, fail("call void @pruv_panic_vec_push_v1(i64 0)", extended), false)?;
        }
        let remaining = if let Some(budget) = budget {
            // Charge the snapshot before push, like the G6 shim.
            let enough = g.op(format!("icmp uge i64 {budget}, {len}"))?;
            g.guard(&enough, fail(BUDGET_PANIC, extended), false)?;
            Some(g.op(format!("sub i64 {budget}, {len}"))?)
        } else {
            None
        };
        let grown = g.vec_grow(&vec, "%v", elem, &tl,
            fail("call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)", extended), deque)?;
        let dp = &grown.data;
        let slot = grown.slot(&mut g, &tl, len)?;
        let value = g.op(format!("load {tl}, ptr %x"))?;
        g.ins(format!("store {tl} {value}, ptr {slot}"))?;
        let next = g.op(format!("add i64 {len}, 1"))?;
        let lp = g9_gep(&mut g, header, "%v", 1)?;
        g.ins(format!("store i64 {next}, ptr {lp}"))?;
        if g.m.record_handoffs.contains(elem) {
            g.ins(format!("call void @pruv_record_length(ptr {dp}, i64 {next})"))?;
        }
        if let Some(remaining) = remaining {
            // The shim charges the prefix even for extended elements, then charges the new element.
            // The vector now owns the inserted element, so its drop handles both arguments.
            let enough = g.op(format!("icmp uge i64 {remaining}, {len}"))?;
            g.guard(&enough, fail(BUDGET_PANIC, false), false)?;
            let remaining = g.op(format!("sub i64 {remaining}, {len}"))?;
            let enough = g.op(format!("icmp uge i64 {remaining}, 1"))?;
            g.guard(&enough, fail(BUDGET_PANIC, false), false)?;
        }
        g.term("ret void".to_string())?;
        out.push(g.render(&format!("define internal void @pruv_{tag}push__{esym}(ptr %v, ptr %x)", esym = mangle(elem))));
    }
    Ok(out)
}

fn g9_walks(t: &str) -> bool {
    if native_vec_elem(t).is_some() {
        return true;
    }
    if is_gopt(t) {
        return g9_walks(g_arg(t)) || (t.starts_with("result<") && g9_walks(g_error(t)));
    }
    crate::emit_common::is_user_key(t)
}

/// i128 SSA value of weight(value stored at p) (G9_SPEC 3), or None when it is statically 0. Some / Ok weigh their
/// payload, None / Err 0; a nominal value weighs its size (one budget unit per node, inside pruv_csize). bud is the
/// budget pointer the size helper charges.
fn g9_weight(g: &mut FnGen, t: &str, p: &str, bud: &str) -> R<Option<String>> {
    if let Some(elem) = native_vec_elem(t) {
        if vec_scalar(elem) || text_slot(elem) || matches!(elem, "u8" | "string") || nested_row_elem(elem).is_some() { return Ok(None); }
        g.m.need_size.insert(elem.to_string());
        let deque = native_deque(t);
        let header = native_vec_header(deque);
        let value = g.op(format!("load {header}, ptr {p}"))?;
        let vec = NativeVec::unpack(g, &value, deque)?;
        let acc = g.g6_out("i128");
        g.ins(format!("store i128 0, ptr {acc}"))?;
        let tl = lty(elem);
        g9_vec_each(g, &vec.len, &mut |g, i| {
            let p = vec.slot(g, &tl, i)?;
            let w = g.op(format!("call i128 @pruv_csize__{elem}(ptr {p}, ptr {bud})"))?;
            let prev = g.op(format!("load i128, ptr {acc}"))?;
            let next = g.checked("i128", "sadd", "+", &prev, &w)?;
            g.ins(format!("store i128 {next}, ptr {acc}"))
        })?;
        return Ok(Some(g.op(format!("load i128, ptr {acc}"))?));
    }
    if t.starts_with("result<") && g9_walks(g_error(t)) {
        let tl = st(t, false);
        let g0 = g9_gep(g, &tl, p, 0)?;
        let tag = g.load_sum_tag(t, &g0)?;
        let yes = g.label("gwy");
        let no = g.label("gwn");
        let end = g.label("gwe");
        g.condbr(&tag, &yes, &no)?;
        g.place(&yes);
        let px = g9_gep(g, &tl, p, 1)?;
        let w = g9_weight(g, g_arg(t), &px, bud)?.unwrap_or_else(|| "0".to_string());
        let wcur = g.cur.clone();
        g.br(&end)?;
        g.place(&no);
        let pe = g9_gep(g, &tl, p, 2)?;
        let we = g9_weight(g, g_error(t), &pe, bud)?.unwrap_or_else(|| "0".to_string());
        let ecur = g.cur.clone();
        g.br(&end)?;
        g.place(&end);
        return g.op(format!("phi i128 [ {}, %{} ], [ {}, %{} ]", w, wcur, we, ecur)).map(Some);
    }
    if is_gopt(t) {
        let x = g_arg(t);
        if !g9_walks(x) {
            return Ok(None);
        }
        let tl = st(t, false);
        let g0 = g9_gep(g, &tl, p, 0)?;
        let tag = g.load_sum_tag(t, &g0)?;
        let pl = g9_gep(g, &tl, p, 1)?;
        let lcur = g.cur.clone();
        let yes = g.label("gwy");
        let end = g.label("gwe");
        g.condbr(&tag, &yes, &end)?;
        g.place(&yes);
        let w = g9_weight(g, x, &pl, bud)?.unwrap_or_else(|| "0".to_string());
        let wcur = g.cur.clone();
        g.br(&end)?;
        g.place(&end);
        let r = g.op(format!("phi i128 [ 0, %{} ], [ {}, %{} ]", lcur, w, wcur))?;
        return Ok(Some(r));
    }
    if crate::emit_common::is_user_key(t) {
        let r = g.op(format!("call i128 @pruv_csize__{}(ptr {}, ptr {})", t, p, bud))?;
        return Ok(Some(r));
    }
    Ok(None)
}

/// 1 + the weights of the ACTIVE fields of one variant, checked i128 additions in field order
fn g9_size_fold(g: &mut FnGen, ty: &str, vn: Option<&str>, fs: &[FieldDecl]) -> R<String> {
    let mut acc = "1".to_string();
    for (i, f) in fs.iter().enumerate() {
        if !g9_walks(&f.ty) {
            continue;
        }
        let mut gp = g9_field_gep(g, ty, "%v", vn, i)?;
        if g.fb(ty, vn, &f.name) {
            gp = g.op(format!("load ptr, ptr {}", gp))?;
        }
        // a field of no weight (a flat or row vector) adds nothing
        if let Some(w) = g9_weight(g, &f.ty, &gp, "%bud")? {
            acc = g.checked("i128", "sadd", "+", &acc, &w)?;
        }
    }
    Ok(acc)
}

/// pruv_csize__T: 1 + the weights of the ACTIVE fields, checked i128 additions in field order, one budget unit
fn g9_size_text(m: &mut Mod, tt: &TypeTable, d: &TypeDecl) -> R<String> {
    let ty = d.name().to_string();
    let df = dummy_fn();
    let funcs: HashMap<String, &Function> = HashMap::new();
    let mut g = FnGen::new(&mut *m, tt, &funcs, &df, true);
    g.place("start");
    g.budget = Some("%bud".to_string());
    g.spend()?;
    match d {
        TypeDecl::Struct(s) => {
            let acc = g9_size_fold(&mut g, &ty, None, &s.fields)?;
            g.term(format!("ret i128 {}", acc))?;
        }
        TypeDecl::Enum(_) => {
            g.allocas.push("%res = alloca i128".to_string());
            g.ins("store i128 1, ptr %res".to_string())?;
            let vs: Vec<Var9<'_>> = g9_variants(d)
                .into_iter()
                .filter(|(_, _, fs)| fs.iter().any(|f| g9_walks(&f.ty)))
                .collect();
            g9_each_variant(&mut g, &ty, d, "%v", &vs, &mut |g, vn, fs| {
                let acc = g9_size_fold(g, &ty, vn, fs)?;
                g.ins(format!("store i128 {}, ptr %res", acc))
            })?;
            let r = g.op("load i128, ptr %res".to_string())?;
            g.term(format!("ret i128 {}", r))?;
        }
    }
    Ok(g.render(&format!("define internal i128 @pruv_csize__{}(ptr %v, ptr %bud)", d.name())))
}

/// i1 SSA value: structural equality of the values stored at pa and pb (type t)
fn g9_eq_val(g: &mut FnGen, t: &str, pa: &str, pb: &str) -> R<String> {
    if is_gopt(t) {
        // Option<X> / Result<X>: equal tags, then the active payload only
        let tl = st(t, false);
        let x = g_arg(t);
        let ga = g9_gep(g, &tl, pa, 0)?;
        let ta = g.load_sum_tag(t, &ga)?;
        let gb = g9_gep(g, &tl, pb, 0)?;
        let tb = g.load_sum_tag(t, &gb)?;
        let te = g.op(format!("icmp eq i1 {}, {}", ta, tb))?;
        let lcur = g.cur.clone();
        let l1 = g.label("gqa");
        let lend = g.label("gqe");
        g.condbr(&te, &l1, &lend)?;
        g.place(&l1);
        let l2 = g.label("gqb");
        if t.starts_with("option<") {
            g.condbr(&ta, &l2, &lend)?; // None == None
            g.place(&l2);
            let ax = g9_gep(g, &tl, pa, 1)?;
            let bx = g9_gep(g, &tl, pb, 1)?;
            let e = g9_eq_val(g, x, &ax, &bx)?;
            let l2cur = g.cur.clone();
            g.br(&lend)?;
            g.place(&lend);
            return g.op(format!("phi i1 [ false, %{} ], [ true, %{} ], [ {}, %{} ]", lcur, l1, e, l2cur));
        }
        let l3 = g.label("gqc");
        g.condbr(&ta, &l2, &l3)?;
        g.place(&l2);
        let ax = g9_gep(g, &tl, pa, 1)?;
        let bx = g9_gep(g, &tl, pb, 1)?;
        let e = g9_eq_val(g, x, &ax, &bx)?;
        let l2cur = g.cur.clone();
        g.br(&lend)?;
        g.place(&l3);
        let ga2 = g9_gep(g, &tl, pa, 2)?;
        let et = g_error(t);
        let e3 = if et == "i64" {
            let ea = g.op(format!("load i64, ptr {}", ga2))?;
            let gb2 = g9_gep(g, &tl, pb, 2)?;
            let eb = g.op(format!("load i64, ptr {}", gb2))?;
            g.op(format!("icmp eq i64 {}, {}", ea, eb))?
        } else {
            let gb2 = g9_gep(g, &tl, pb, 2)?;
            g9_eq_val(g, et, &ga2, &gb2)?
        };
        let l3cur = g.cur.clone();
        g.br(&lend)?;
        g.place(&lend);
        return g.op(format!("phi i1 [ false, %{} ], [ {}, %{} ], [ {}, %{} ]", lcur, e, l2cur, e3, l3cur));
    }
    if t == "option" || t == "result" {
        // legacy Option<i64> / Result<i64>: { i1, i64 }
        let la = g.op(format!("load {}, ptr {}", OPT, pa))?;
        let lb = g.op(format!("load {}, ptr {}", OPT, pb))?;
        let ta = g.op(format!("extractvalue {} {}, 0", OPT, la))?;
        let tb = g.op(format!("extractvalue {} {}, 0", OPT, lb))?;
        let va = g.op(format!("extractvalue {} {}, 1", OPT, la))?;
        let vb = g.op(format!("extractvalue {} {}, 1", OPT, lb))?;
        let te = g.op(format!("icmp eq i1 {}, {}", ta, tb))?;
        let mut pe = g.op(format!("icmp eq i64 {}, {}", va, vb))?;
        if t == "option" {
            let nt = g.op(format!("xor i1 {}, true", ta))?;
            pe = g.op(format!("or i1 {}, {}", nt, pe))?;
        }
        return g.op(format!("and i1 {}, {}", te, pe));
    }
    if crate::intwidth::of(t).is_some() || t == "bool" {
        let ty = vkind(t).name();
        let la = g.op(format!("load {}, ptr {}", ty, pa))?;
        let lb = g.op(format!("load {}, ptr {}", ty, pb))?;
        return g.op(format!("icmp eq {} {}, {}", ty, la, lb));
    }
    if crate::emit_common::is_user_key(t) {
        return g.op(format!("call i1 @pruv_ceq__{}(ptr {}, ptr {}, ptr %bud)", t, pa, pb));
    }
    Err(format!("llvmgen: internal error: no structural equality for type {}", t))
}

/// the equal-fields chain of one variant: every field of fs must be equal, else jump to `fail`; ends with `ret i1 true`
fn g9_eq_conj(g: &mut FnGen, ty: &str, fail: &str, vn: Option<&str>, fs: &[FieldDecl]) -> R<()> {
    for (i, f) in fs.iter().enumerate() {
        let mut pa = g9_field_gep(g, ty, "%a", vn, i)?;
        let mut pb = g9_field_gep(g, ty, "%b", vn, i)?;
        if g.fb(ty, vn, &f.name) {
            pa = g.op(format!("load ptr, ptr {}", pa))?;
            pb = g.op(format!("load ptr, ptr {}", pb))?;
        }
        let e = g9_eq_val(g, &f.ty, &pa, &pb)?;
        let nxt = g.label("ceqn");
        g.condbr(&e, &nxt, fail)?;
        g.place(&nxt);
    }
    g.term("ret i1 true".to_string())
}

/// pruv_ceq__T: one budget unit, then equal tags and the fields of the active variant, left to right
fn g9_eq_text(m: &mut Mod, tt: &TypeTable, d: &TypeDecl) -> R<String> {
    let ty = d.name().to_string();
    let df = dummy_fn();
    let funcs: HashMap<String, &Function> = HashMap::new();
    let mut g = FnGen::new(&mut *m, tt, &funcs, &df, true);
    g.place("start");
    g.budget = Some("%bud".to_string());
    g.spend()?;
    let fail = g.label("ceqf");
    match d {
        TypeDecl::Struct(s) => g9_eq_conj(&mut g, &ty, &fail, None, &s.fields)?,
        TypeDecl::Enum(_) => {
            let pa = g.tag_ptr(&ty, "%a")?;
            let tl_ = g.read_enum_tag(&ty, &pa)?;
            let pb = g.tag_ptr(&ty, "%b")?;
            let tr = g.read_enum_tag(&ty, &pb)?;
            let same = g.label("ceqs");
            let dflt = g.label("ceqt");
            let teq = g.op(format!("icmp eq i64 {}, {}", tl_, tr))?;
            g.condbr(&teq, &same, &fail)?;
            g.place(&same);
            let vs: Vec<Var9<'_>> = g9_variants(d).into_iter().filter(|(_, _, fs)| !fs.is_empty()).collect();
            let mut lbls: Vec<String> = Vec::new();
            for _ in &vs {
                lbls.push(g.label("ceqv"));
            }
            let mut cases: Vec<String> = Vec::new();
            for ((_vn, t, _fs), l) in vs.iter().zip(&lbls) {
                cases.push(format!("i64 {}, label %{}", t.unwrap_or(0), l));
            }
            g.term(format!("switch i64 {}, label %{} [ {} ]", tl_, dflt, cases.join(" ")))?;
            g.place(&dflt);
            g.term("ret i1 true".to_string())?;
            for ((vn, _t, fs), l) in vs.iter().zip(&lbls) {
                g.place(l);
                g9_eq_conj(&mut g, &ty, &fail, *vn, fs)?;
            }
        }
    }
    g.place(&fail);
    g.term("ret i1 false".to_string())?;
    Ok(g.render(&format!("define internal i1 @pruv_ceq__{}(ptr %a, ptr %b, ptr %bud)", d.name())))
}

/// names of the user types a field of type t can contribute to `size` / structural equality: the type itself, or the
/// payload type of Option / Result (arrays, str and scalars contribute nothing)
fn g9_nominals_in(t: &str) -> Vec<String> {
    if let Some(elem) = native_vec_elem(t) {
        // LG7-6: a row of a native scalar or String has no nominal node
        return if vec_scalar(elem) || text_slot(elem) || matches!(elem, "u8" | "string") || nested_row_elem(elem).is_some() { Vec::new() } else { vec![elem.to_string()] };
    }
    if is_gopt(t) {
        let mut names = g9_nominals_in(g_arg(t));
        if t.starts_with("result<") {
            for name in g9_nominals_in(g_error(t)) {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        return names;
    }
    if crate::emit_common::is_user_key(t) {
        return vec![t.to_string()];
    }
    Vec::new()
}

/// clone / drop / node helpers of every extended type (SCC-condensed order), then the contract size / equality helpers
/// the requires checks needed (closed over the nominal field types, declaration order)
fn g9_helper_chunks(m: &mut Mod, tt: &TypeTable, vec_budget: Option<u64>) -> R<Vec<String>> {
    let mut targets: HashSet<String> = HashSet::new();
    for d in tt.ordered() {
        for (vn, _t, fs) in g9_variants(d) {
            for f in fs {
                if tt.g9_boxed.contains(&fld_label(d.name(), vn, &f.name)) {
                    targets.insert(f.ty.clone());
                }
            }
        }
    }
    let mut chunks: Vec<String> = Vec::new();
    for d in tt.ordered() {
        if !tt.g9_ext.contains(d.name()) {
            continue;
        }
        chunks.push(g9_drop_text(m, tt, d)?);
        chunks.push(g9_clone_text(m, tt, d)?);
        if targets.contains(d.name()) {
            chunks.extend(g9_node_texts(m, tt, d)?);
        }
    }
    for (elem, _) in m.vec_elems.clone() {
        if let Some(inner) = nested_row_elem(&elem) { m.vec_elems.insert((inner.to_string(), false)); }
    }
    if m.vec_elems.contains(&("string".into(), false)) || m.vec_elems.contains(&("option<string>".into(), false)) {
        m.vec_elems.insert(("u8".into(), false));
    }
    for (elem, deque) in m.vec_elems.clone() {
        // Local view pushes do not snapshot a foreign vector or run a foreign postcondition.
        let budget = if matches!(elem.as_str(), VIEW_ELEM | RECORD_REF) { None } else { vec_budget };
        chunks.extend(g9_vec_texts(m, tt, &elem, deque, budget)?);
    }
    let close = |seed: &BTreeSet<String>| -> BTreeSet<String> {
        let mut out: BTreeSet<String> = BTreeSet::new();
        let mut work: Vec<String> = seed.iter().cloned().collect();
        while let Some(n) = work.pop() {
            if out.contains(&n) {
                continue;
            }
            let d = match tt.decl(&n) {
                Some(d) => d,
                None => continue,
            };
            out.insert(n);
            for (_vn, _t, fs) in g9_variants(d) {
                for f in fs {
                    work.extend(g9_nominals_in(native_vec_elem(&f.ty).unwrap_or(&f.ty)));
                }
            }
        }
        out
    };
    let sizes = close(&m.need_size);
    let eqs = close(&m.need_eq);
    for d in &tt.decls {
        if sizes.contains(d.name()) {
            chunks.push(g9_size_text(m, tt, d)?);
        }
        if eqs.contains(d.name()) {
            chunks.push(g9_eq_text(m, tt, d)?);
        }
    }
    Ok(chunks)
}

// ---------- requires helper functions ----------
pub fn cdivrem(m: &mut Mod, is_div: bool) -> String {
    let (nm, sym) = if is_div { ("pruv_cdiv", "/") } else { ("pruv_crem", "%") };
    let z = m.string(&format!("division by zero in {}", sym));
    let o = m.string(&format!("i128 overflow in {}", sym));
    let res = if is_div { "%qq" } else { "%rr" };
    format!(
        "define internal i128 @{nm}(i128 %a, i128 %b) {{\n\
entry:\n\
\x20 %z = icmp eq i128 %b, 0\n\
\x20 br i1 %z, label %dz, label %c1\n\
dz:\n\
\x20 call void @pruv_panic_undefined(ptr {z})\n\
\x20 unreachable\n\
c1:\n\
\x20 %am = icmp eq i128 %a, {min}\n\
\x20 %bm = icmp eq i128 %b, -1\n\
\x20 %ov = and i1 %am, %bm\n\
\x20 br i1 %ov, label %of, label %c2\n\
of:\n\
{ofb}\
c2:\n\
\x20 %q = sdiv i128 %a, %b\n\
\x20 %r = srem i128 %a, %b\n\
\x20 %neg = icmp slt i128 %r, 0\n\
\x20 %bp = icmp sgt i128 %b, 0\n\
\x20 %ra = add i128 %r, %b\n\
\x20 %rs = sub i128 %r, %b\n\
\x20 %r2 = select i1 %bp, i128 %ra, i128 %rs\n\
\x20 %rr = select i1 %neg, i128 %r2, i128 %r\n\
\x20 %qd = select i1 %bp, i128 -1, i128 1\n\
\x20 %q2 = add i128 %q, %qd\n\
\x20 %qq = select i1 %neg, i128 %q2, i128 %q\n\
\x20 ret i128 {res}\n\
}}\n",
        nm = nm,
        // GAPFIX-14b audit A-03: i128::MIN rem -1 is 0 (only the quotient leaves i128)
        ofb = if is_div { format!("  call void @pruv_panic_undefined(ptr {o})\n  unreachable\n") } else { "  ret i128 0\n".to_string() },
        z = z,
        min = SIGNED_MIN128,
        res = res
    )
}

/// Program -> (IR text, Rust bindings text). Err is the message at the place where Python raises an exception.
pub fn gen_llvm(prog: &Program, verified: bool, trust_callers: bool, budget: u64) -> R<(String, String)> {
    gen_llvm_for(prog, verified, trust_callers, budget, AbiTarget::SysV)
}

const WIN_X64_HEADER: &str = "target datalayout = \"e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128\"\ntarget triple = \"x86_64-pc-windows-msvc\"\n\n";

fn native_vec_call_ty(c: &Call) -> Option<&str> {
    if matches!(c.name.as_str(), "vec_new" | "vec_with_capacity") {
        return c.ty.as_deref();
    }
    let first = c.args.first()?;
    let place = if let Expr::InoutArg(arg) = first { &arg.expr } else { first };
    expr_ty(place).as_deref()
}

pub(crate) fn native_vec_call_elem(c: &Call) -> Option<&str> {
    let ty = native_vec_call_ty(c)?;
    let elem = native_vec_elem(ty)?;
    match c.name.as_str() {
        "vec_new" | "vec_with_capacity" | "vec_push" | "vec_get" => Some(elem),
        "vec_at_mut" if elem != VIEW_ELEM && !g6_scalar(elem) => Some(elem),
        // SD-LANG-32: an owned String vector reserves like a view list (24-byte slots); LG-29: a record or enum
        // vector grows the same way with its node layout
        "vec_reserve" if vec_scalar(elem) || elem == "string" || !native_deque(ty) && elem != VIEW_ELEM => Some(elem),
        // SD-LANG-37 (R-6e-10b): any owned element (scalar, String, record, nested owned value); a view list stays
        // rejected by the checker
        "vec_truncate" | "vec_reverse" | "vec_remove" | "vec_insert" | "vec_pop_owned" if !native_deque(ty) && elem != VIEW_ELEM => Some(elem),
        // GAPFIX-5L (R-6z2-5): a comparator / keyed stable sort of an owned-element Vec
        "vec_sort_by" | "vec_sort_by_key" | "vec_sort_unstable_by" | "vec_sort_unstable_by_key" if !native_deque(ty) => Some(elem),
        "vec_clear" if text_slot(elem) || native_deque(ty) || elem == "string" || elem == VIEW_ELEM || vec_scalar(elem) || nested_row_elem(elem).is_some() => Some(elem),
        "vec_pop_front" | "vec_from_deque" if native_deque(ty) => Some(elem),
        // SD-LANG-17 (R-6e-32, gap 32b): a native Vec / VecDeque drain (a view list is rejected by the checker)
        "vec_drain" if elem != VIEW_ELEM && ty != "string" => Some(elem),
        "vec_join" | "pruv_vec_join" if elem == "string" && !native_deque(ty) => Some(elem),
        "vec_reserve" | "vec_pop" | "vec_join" | "pruv_vec_join" if elem == VIEW_ELEM => Some(elem),
        // GAPFIX-14c E (LMAPJY-G1): an i64 / bool Vec extends from a slice natively
        "vec_extend_from_slice" if !native_deque(ty) => Some(elem),
        _ => None,
    }
}

/// Native table family and value type. Record tables specialize the entry layout per declaration.
fn native_map(ty: &str) -> Option<(&'static str, &str)> {
    if let Some(value) = ty.strip_prefix("hashmap<array_u16,").and_then(|t| t.strip_suffix('>')) {
        return g6_scalar(value).then_some(("u16", value));
    }
    // LG-SET-1: a String set is the same table; its value slot is unused
    if matches!(ty, "hashset<string>" | "hashset<array_u8>") {
        return Some(("str", "i64"));
    }
    // Fx changes the Rust hasher only. Both forms share the native string table.
    let value = ty.strip_prefix("hashmap<string,").or_else(|| ty.strip_prefix("hashmap<array_u8,"))
        .or_else(|| ty.strip_prefix("hashmap<boxed_str,"))?.strip_suffix('>')?;
    let value = value.strip_suffix(",Fx").unwrap_or(value);
    match value {
        "bool" | "f64" => Some(("str", value)),
        _ if crate::intwidth::of(value).is_some() => Some(("str", value)),
        // LG-MAP-L3 (LG16-L1): owned text values live in the entry; the table frees them with the key
        "string" => Some(("strs", value)),
        "option<string>" => Some(("stro", value)),
        _ if !value.contains(['<', ',']) && crate::emit_common::is_user_key(value) => Some(("record", value)),
        _ => None,
    }
}

pub(crate) fn native_string_map(ty: &str) -> bool {
    (ty.starts_with("hashmap<string,") || ty.starts_with("hashmap<boxed_str,")) && native_map(ty).is_some()
}

fn native_map_value(ty: &str) -> Option<&str> {
    native_map(ty).map(|(_, value)| value)
}

fn native_map_unit(ty: &str) -> &'static str {
    native_map(ty).map_or("u16", |(unit, _)| unit)
}

fn native_map_call_ty(call: &Call) -> Option<&str> {
    let ty = match call.name.as_str() {
        "map_new" | "set_new" | "map_with_capacity" | "set_with_capacity" => call.ty.as_deref()?,
        "map_insert" | "map_get" | "map_lookup" | "map_get_mut" | "map_remove" | "map_take" | "map_contains" | "set_insert" | "set_contains" | "set_remove" => native_vec_call_ty(call)?,
        _ => return None,
    };
    native_map(ty).is_some().then_some(ty)
}

fn native_map_call(call: &Call) -> Option<&str> {
    native_map_value(native_map_call_ty(call)?)
}

fn uses_native_map(prog: &Program) -> bool {
    use crate::foreign_shim::{walk_stmts, Node};
    prog.functions.iter().any(|f| {
        let mut found = native_map_value(&f.ret).is_some()
            || f.params.iter().any(|p| native_map_value(&p.ty).is_some());
        if !found {
            walk_stmts(&f.body, &mut |node| {
                found |= match node {
                    Node::Let(l) => native_map_value(&l.ty).is_some(),
                    Node::Expr(e) => expr_ty(e).as_deref().and_then(native_map_value).is_some(),
                    Node::ForMap(_) => false,
                };
            });
        }
        found
    })
}

// LG-MAP-L2 (LMAPDJ-M1 / LMAPDO-G1): a map is a header `{ size, buckets, table }` over one open-addressed entry
// array, as std's hashbrown: no per-entry node, the moved key's own buffer is the only allocation per key. An entry
// is `{ tag, key, value }`; tag 0 is a vacant slot, else the key hash with the top bit set. The table is allocated
// at the first insert (8 slots) and doubles when the size reaches hashbrown's load limit for half its slots, so the
// table allocations follow `HashMap::new()` + inserts while the load stays at most 7/16. Linear probing; removal
// shifts later entries of the run back (no tombstones).
const U16_MAP_TYPES: &str = "\
%pruv_u16_map = type { i64, i64, ptr }
%pruv_u16_entry = type { i64, { ptr, i64, i64 }, i64 }
@pruv_u16_map_zero = private constant i64 0\n";

// The `str` table is the same code over UTF-8 bytes (L-2): i8 units, byte length, byte buffers.
fn native_map_ir(unit: &str, src: &str, record: Option<(&str, bool)>) -> String {
    if unit == "u16" {
        return src.to_string();
    }
    let ir = src.replace("pruv_u16_", "pruv_str_").replace("i16", "i8")
        .replace("%bytes = mul i64 %len, 2", "%bytes = mul i64 %len, 1")
        .replace("i64 %cap, i64 2, i64 2", "i64 %cap, i64 1, i64 1");
    if unit == "str" {
        // A zero-capacity key borrows its bytes, including on duplicate insertion.
        return ir.replace("call void @pruv_free_v2_nn(ptr %key, i64 %cap",
            "%owned = icmp ne i64 %cap, 0\n  %owned_key = select i1 %owned, ptr %key, ptr null\n  call void @pruv_free_v2_nn(ptr %owned_key, i64 %cap");
    }
    // LG-MAP-L3 (LG16-L1): the same table with an owned text value in the entry (`strs`: String, 7 words;
    // `stro`: Option<String>, 8 words). The table owns the value buffer: a replacing insert frees the old value
    // before the caller stores the new one, and removal and drop free it with the key, once.
    // Record and enum values use their full native layout, including target padding.
    let (value, free) = if let Some((elem, extended)) = record {
        let drop = if extended { format!("  call void @pruv_drop__{elem}(ptr %value)\n") } else { String::new() };
        (lty(elem), format!("\ndefine internal void @pruv_{unit}_value_free(ptr %value) {{\n{drop}  ret void\n}}\n"))
    } else if unit == "strs" {
        (ARR.to_owned(), TEXT_VALUE_FREE.replace("UNIT", unit))
    } else {
        ("{ i1, { ptr, i64, i64 } }".to_owned(), OPT_TEXT_VALUE_FREE.replace("UNIT", unit))
    };
    let ir = ir.replace("pruv_str_", &format!("pruv_{unit}_"));
    if !src.contains("define") {
        return ir.replace(&format!("%pruv_{unit}_entry = type {{ i64, {{ ptr, i64, i64 }}, i64 }}"),
                &format!("%pruv_{unit}_entry = type {{ i64, {{ ptr, i64, i64 }}, {value} }}"))
            .replace(&format!("@pruv_{unit}_map_zero = private constant i64 0"),
                &format!("@pruv_{unit}_map_zero = private constant {value} zeroinitializer"));
    }
    let bytes = format!("ptrtoint (ptr getelementptr (%pruv_{unit}_entry, ptr null, i64 1) to i64)");
    let freed = "  call void @pruv_free_v2_nn(ptr %key, i64 %cap, i64 1, i64 1)\n";
    ir.replace(&format!("{freed}  br label %exit"),
            &format!("{freed}  %old_value = getelementptr %pruv_{unit}_entry, ptr %existing, i32 0, i32 2\n  call void @pruv_{unit}_value_free(ptr %old_value)\n  br label %exit"))
        .replace(&format!("{freed}  ret void"),
            &format!("{freed}  %valuep = getelementptr %pruv_{unit}_entry, ptr %node, i32 0, i32 2\n  call void @pruv_{unit}_value_free(ptr %valuep)\n  ret void"))
        .replace("mul i64 %new_count, 5", &format!("mul i64 %new_count, {bytes}"))
        .replace("i64 %words, i64 8, i64 8", "i64 %words, i64 1, i64 8")
        .replace("mul i64 %count, 5", &format!("mul i64 %count, {bytes}"))
        .replace("call void @pruv_free(ptr %old, i64 %old_words)", "call void @pruv_free_v2_nn(ptr %old, i64 %old_words, i64 1, i64 8)")
        .replace("call void @pruv_free(ptr %table, i64 %words)", "call void @pruv_free_v2_nn(ptr %table, i64 %words, i64 1, i64 8)")
        .replace("udiv i64 %offset, 40", &format!("udiv i64 %offset, {bytes}"))
        + &free
}

// A fresh table needs no rehash. Use the same load threshold as insert, including the small-table case.
const MAP_CAPACITY_IR: &str = "
define internal ptr @pruv_UNIT_map_with_capacity(i64 %n) {
entry:
  %map = call ptr @pruv_UNIT_map_new()
  %empty = icmp eq i64 %n, 0
  br i1 %empty, label %done, label %size
size:
  %slots = phi i64 [ 8, %entry ], [ %double, %more ]
  %limit = call i64 @pruv_UNIT_map_limit(i64 %slots)
  %short = icmp ult i64 %limit, %n
  br i1 %short, label %more, label %alloc
more:
  %double = shl i64 %slots, 1
  br label %size
alloc:
  %end = getelementptr %pruv_UNIT_entry, ptr null, i64 %slots
  %bytes = ptrtoint ptr %end to i64
  %table = call ptr @pruv_raw_alloc_zeroed_v3(i64 %bytes, i64 1, i64 8)
  %countp = getelementptr %pruv_UNIT_map, ptr %map, i32 0, i32 1
  store i64 %slots, ptr %countp
  %tablep = getelementptr %pruv_UNIT_map, ptr %map, i32 0, i32 2
  store ptr %table, ptr %tablep
  br label %done
done:
  ret ptr %map
}
";

const TEXT_VALUE_FREE: &str = "
define internal void @pruv_UNIT_value_free(ptr %value) {
  %datap = getelementptr { ptr, i64, i64 }, ptr %value, i32 0, i32 0
  %data = load ptr, ptr %datap
  %capp = getelementptr { ptr, i64, i64 }, ptr %value, i32 0, i32 2
  %cap = load i64, ptr %capp
  call void @pruv_free_v2_nn(ptr %data, i64 %cap, i64 1, i64 1)
  ret void
}
";

const OPT_TEXT_VALUE_FREE: &str = "
define internal void @pruv_UNIT_value_free(ptr %value) {
entry:
  %rawtag = load i8, ptr %value
  %tag = icmp ne i8 %rawtag, 0
  br i1 %tag, label %free, label %exit
free:
  %datap = getelementptr { i1, { ptr, i64, i64 } }, ptr %value, i32 0, i32 1, i32 0
  %data = load ptr, ptr %datap
  %capp = getelementptr { i1, { ptr, i64, i64 } }, ptr %value, i32 0, i32 1, i32 2
  %cap = load i64, ptr %capp
  call void @pruv_free_v2_nn(ptr %data, i64 %cap, i64 1, i64 1)
  br label %exit
exit:
  ret void
}
";

const U16_MAP_IR: &str = r#"
define internal ptr @pruv_u16_map_new() {
  %map = call ptr @pruv_raw_alloc_zeroed_v3(i64 3, i64 8, i64 8)
  ret ptr %map
}

; The key hash: 8 bytes per step (rotate, xor, multiply by FxHash's constant), then the tail bytes, then a final
; fold. A byte-at-a-time FNV-1a was a serial multiply per byte and cost more than the probe on 36-byte ids.
define internal i64 @pruv_u16_key_hash(ptr %key, i64 %len) {
entry:
  %bytes = mul i64 %len, 2
  %words = lshr i64 %bytes, 3
  br label %wloop
wloop:
  %wi = phi i64 [ 0, %entry ], [ %wnext, %wbody ]
  %wh = phi i64 [ %bytes, %entry ], [ %wmixed, %wbody ]
  %wdone = icmp eq i64 %wi, %words
  br i1 %wdone, label %tail, label %wbody
wbody:
  %woff = shl i64 %wi, 3
  %wp = getelementptr i8, ptr %key, i64 %woff
  %w = load i64, ptr %wp, align 1
  %wl = shl i64 %wh, 5
  %wr = lshr i64 %wh, 59
  %wrot = or i64 %wl, %wr
  %wx = xor i64 %wrot, %w
  %wmixed = mul i64 %wx, 5871781006564002453
  %wnext = add i64 %wi, 1
  br label %wloop
tail:
  %tstart = shl i64 %words, 3
  br label %bloop
bloop:
  %bi = phi i64 [ %tstart, %tail ], [ %bnext, %bbody ]
  %bh = phi i64 [ %wh, %tail ], [ %bmixed, %bbody ]
  %bdone = icmp eq i64 %bi, %bytes
  br i1 %bdone, label %exit, label %bbody
bbody:
  %bp = getelementptr i8, ptr %key, i64 %bi
  %b = load i8, ptr %bp
  %bw = zext i8 %b to i64
  %bl = shl i64 %bh, 5
  %br = lshr i64 %bh, 59
  %brot = or i64 %bl, %br
  %bx = xor i64 %brot, %bw
  %bmixed = mul i64 %bx, 5871781006564002453
  %bnext = add i64 %bi, 1
  br label %bloop
exit:
  %fold = lshr i64 %bh, 32
  %hash = xor i64 %bh, %fold
  ret i64 %hash
}

; The home slot of a tag: fold and spread the hash so the low index bits depend on every key byte.
define internal i64 @pruv_u16_map_home(i64 %tag, i64 %mask) {
  %high = lshr i64 %tag, 29
  %mixed = xor i64 %tag, %high
  %spread = mul i64 %mixed, -7046029254386353131
  %top = lshr i64 %spread, 32
  %index = and i64 %top, %mask
  ret i64 %index
}

; The entry holding the key, or null.
define internal ptr @pruv_u16_map_find(ptr %map, ptr %key, i64 %len, i64 %hash) {
entry:
  %slot = call ptr @pruv_u16_map_slot(ptr %map, ptr %key, i64 %len, i64 %hash)
  %none = icmp eq ptr %slot, null
  br i1 %none, label %exit, label %look
look:
  %stored = load i64, ptr %slot
  %vacant = icmp eq i64 %stored, 0
  %found = select i1 %vacant, ptr null, ptr %slot
  br label %exit
exit:
  %result = phi ptr [ null, %entry ], [ %found, %look ]
  ret ptr %result
}

; The entry holding the key, else the vacant slot ending its probe run (null before the first table), so an
; insert that does not grow reuses the lookup's probe.
define internal ptr @pruv_u16_map_slot(ptr %map, ptr %key, i64 %len, i64 %hash) {
entry:
  %countp = getelementptr %pruv_u16_map, ptr %map, i32 0, i32 1
  %count = load i64, ptr %countp
  %none = icmp eq i64 %count, 0
  br i1 %none, label %miss, label %start
start:
  %tablep = getelementptr %pruv_u16_map, ptr %map, i32 0, i32 2
  %table = load ptr, ptr %tablep
  %tag = or i64 %hash, -9223372036854775808
  %mask = sub i64 %count, 1
  %home = call i64 @pruv_u16_map_home(i64 %tag, i64 %mask)
  br label %scan
scan:
  %i = phi i64 [ %home, %start ], [ %next_i, %next ]
  %node = getelementptr %pruv_u16_entry, ptr %table, i64 %i
  %stored = load i64, ptr %node
  %vacant = icmp eq i64 %stored, 0
  br i1 %vacant, label %miss, label %candidate
candidate:
  %same_tag = icmp eq i64 %stored, %tag
  %lenp = getelementptr %pruv_u16_entry, ptr %node, i32 0, i32 1, i32 1
  %stored_len = load i64, ptr %lenp
  %same_len = icmp eq i64 %len, %stored_len
  %candidate_ok = and i1 %same_tag, %same_len
  br i1 %candidate_ok, label %length_equal, label %next
length_equal:
  %empty = icmp eq i64 %len, 0
  br i1 %empty, label %hit, label %compare
compare:
  %keyp = getelementptr %pruv_u16_entry, ptr %node, i32 0, i32 1, i32 0
  %stored_key = load ptr, ptr %keyp
  %bytes = mul i64 %len, 2
  %cmp = call i32 @memcmp(ptr %key, ptr %stored_key, i64 %bytes)
  %equal = icmp eq i32 %cmp, 0
  br i1 %equal, label %hit, label %next
next:
  %step = add i64 %i, 1
  %next_i = and i64 %step, %mask
  br label %scan
hit:
  ret ptr %node
miss:
  %result = phi ptr [ null, %entry ], [ %node, %scan ]
  ret ptr %result
}

; The first vacant slot of a tag's probe run (the table always has one: size < buckets).
define internal ptr @pruv_u16_map_vacant(ptr %table, i64 %mask, i64 %tag) {
entry:
  %home = call i64 @pruv_u16_map_home(i64 %tag, i64 %mask)
  br label %probe
probe:
  %i = phi i64 [ %home, %entry ], [ %next_i, %step ]
  %node = getelementptr %pruv_u16_entry, ptr %table, i64 %i
  %stored = load i64, ptr %node
  %vacant = icmp eq i64 %stored, 0
  br i1 %vacant, label %exit, label %step
step:
  %bump = add i64 %i, 1
  %next_i = and i64 %bump, %mask
  br label %probe
exit:
  ret ptr %node
}

; hashbrown's load limit of half the slots: buckets - 1 below 8 buckets, else 7/8 of them (0 before the first
; table). Linear probing slows down sharply near 7/8 load, so the table has twice hashbrown's slots and the same grow
; steps: one table allocation per hashbrown table allocation, load at most 7/16.
define internal i64 @pruv_u16_map_limit(i64 %slots) {
  %count = lshr i64 %slots, 1
  %small = icmp ult i64 %count, 8
  %none = icmp eq i64 %count, 0
  %less = sub i64 %count, 1
  %small_limit = select i1 %none, i64 0, i64 %less
  %eighths = lshr i64 %count, 3
  %big_limit = mul i64 %eighths, 7
  %limit = select i1 %small, i64 %small_limit, i64 %big_limit
  ret i64 %limit
}

define internal void @pruv_u16_map_grow(ptr %map) {
entry:
  %countp = getelementptr %pruv_u16_map, ptr %map, i32 0, i32 1
  %count = load i64, ptr %countp
  %tablep = getelementptr %pruv_u16_map, ptr %map, i32 0, i32 2
  %old = load ptr, ptr %tablep
  %first = icmp eq i64 %count, 0
  %double = shl i64 %count, 1
  %new_count = select i1 %first, i64 8, i64 %double
  %words = mul i64 %new_count, 5
  %new = call ptr @pruv_raw_alloc_zeroed_v3(i64 %words, i64 8, i64 8)
  %mask = sub i64 %new_count, 1
  br label %slots
slots:
  %i = phi i64 [ 0, %entry ], [ %next_i, %advance ]
  %done = icmp eq i64 %i, %count
  br i1 %done, label %exit, label %look
look:
  %node = getelementptr %pruv_u16_entry, ptr %old, i64 %i
  %tag = load i64, ptr %node
  %vacant = icmp eq i64 %tag, 0
  br i1 %vacant, label %advance, label %move
move:
  %dest = call ptr @pruv_u16_map_vacant(ptr %new, i64 %mask, i64 %tag)
  %moved = load %pruv_u16_entry, ptr %node
  store %pruv_u16_entry %moved, ptr %dest
  br label %advance
advance:
  %next_i = add i64 %i, 1
  br label %slots
exit:
  store ptr %new, ptr %tablep
  store i64 %new_count, ptr %countp
  %old_words = mul i64 %count, 5
  call void @pruv_free(ptr %old, i64 %old_words)
  ret void
}

; The value slot for the key; a new key moves in, a duplicate key is freed.
define internal ptr @pruv_u16_map_insert(ptr %map, ptr %key, i64 %len, i64 %cap) {
entry:
  %hash = call i64 @pruv_u16_key_hash(ptr %key, i64 %len)
  %existing = call ptr @pruv_u16_map_slot(ptr %map, ptr %key, i64 %len, i64 %hash)
  %no_table = icmp eq ptr %existing, null
  br i1 %no_table, label %insert, label %look
look:
  %stored = load i64, ptr %existing
  %fresh = icmp eq i64 %stored, 0
  br i1 %fresh, label %insert, label %replace
replace:
  call void @pruv_free_v2_nn(ptr %key, i64 %cap, i64 2, i64 2)
  br label %exit
insert:
  %size = load i64, ptr %map
  %countp = getelementptr %pruv_u16_map, ptr %map, i32 0, i32 1
  %tablep = getelementptr %pruv_u16_map, ptr %map, i32 0, i32 2
  %count = load i64, ptr %countp
  %limit = call i64 @pruv_u16_map_limit(i64 %count)
  %full = icmp uge i64 %size, %limit
  %tag = or i64 %hash, -9223372036854775808
  br i1 %full, label %grow, label %add
grow:
  call void @pruv_u16_map_grow(ptr %map)
  %new_count = load i64, ptr %countp
  %table = load ptr, ptr %tablep
  %mask = sub i64 %new_count, 1
  %moved = call ptr @pruv_u16_map_vacant(ptr %table, i64 %mask, i64 %tag)
  br label %add
add:
  %node = phi ptr [ %existing, %insert ], [ %moved, %grow ]
  store i64 %tag, ptr %node
  %keyp = getelementptr %pruv_u16_entry, ptr %node, i32 0, i32 1, i32 0
  store ptr %key, ptr %keyp
  %lenp = getelementptr %pruv_u16_entry, ptr %node, i32 0, i32 1, i32 1
  store i64 %len, ptr %lenp
  %capp = getelementptr %pruv_u16_entry, ptr %node, i32 0, i32 1, i32 2
  store i64 %cap, ptr %capp
  %new_size = add i64 %size, 1
  store i64 %new_size, ptr %map
  br label %exit
exit:
  %entry_node = phi ptr [ %existing, %replace ], [ %node, %add ]
  %value = getelementptr %pruv_u16_entry, ptr %entry_node, i32 0, i32 2
  ret ptr %value
}

define internal void @pruv_u16_entry_free(ptr %node) {
  %keyp = getelementptr %pruv_u16_entry, ptr %node, i32 0, i32 1, i32 0
  %key = load ptr, ptr %keyp
  %capp = getelementptr %pruv_u16_entry, ptr %node, i32 0, i32 1, i32 2
  %cap = load i64, ptr %capp
  call void @pruv_free_v2_nn(ptr %key, i64 %cap, i64 2, i64 2)
  ret void
}

; Remove the found entry (null: nothing) and shift the later entries of its probe run back into the hole.
define internal i1 @pruv_u16_map_remove(ptr %map, ptr %node) {
entry:
  %present = icmp ne ptr %node, null
  br i1 %present, label %remove, label %exit
remove:
  call void @pruv_u16_entry_free(ptr %node)
  %size = load i64, ptr %map
  %new_size = sub i64 %size, 1
  store i64 %new_size, ptr %map
  %countp = getelementptr %pruv_u16_map, ptr %map, i32 0, i32 1
  %count = load i64, ptr %countp
  %tablep = getelementptr %pruv_u16_map, ptr %map, i32 0, i32 2
  %table = load ptr, ptr %tablep
  %mask = sub i64 %count, 1
  %node_at = ptrtoint ptr %node to i64
  %table_at = ptrtoint ptr %table to i64
  %offset = sub i64 %node_at, %table_at
  %first_hole = udiv i64 %offset, 40
  br label %shift
shift:
  %hole = phi i64 [ %first_hole, %remove ], [ %j, %move ]
  %after = add i64 %hole, 1
  %start = and i64 %after, %mask
  br label %scan
scan:
  %j = phi i64 [ %start, %shift ], [ %next_j, %skip ]
  %later = getelementptr %pruv_u16_entry, ptr %table, i64 %j
  %tag = load i64, ptr %later
  %vacant = icmp eq i64 %tag, 0
  br i1 %vacant, label %clear, label %check
check:
  %home = call i64 @pruv_u16_map_home(i64 %tag, i64 %mask)
  %from_home = sub i64 %j, %home
  %home_dist = and i64 %from_home, %mask
  %from_hole = sub i64 %j, %hole
  %hole_dist = and i64 %from_hole, %mask
  %movable = icmp uge i64 %home_dist, %hole_dist
  br i1 %movable, label %move, label %skip
move:
  %dest = getelementptr %pruv_u16_entry, ptr %table, i64 %hole
  %moved = load %pruv_u16_entry, ptr %later
  store %pruv_u16_entry %moved, ptr %dest
  br label %shift
skip:
  %bump = add i64 %j, 1
  %next_j = and i64 %bump, %mask
  br label %scan
clear:
  %last = getelementptr %pruv_u16_entry, ptr %table, i64 %hole
  store i64 0, ptr %last
  br label %exit
exit:
  ret i1 %present
}

define internal void @pruv_u16_map_drop(ptr %map) {
entry:
  %countp = getelementptr %pruv_u16_map, ptr %map, i32 0, i32 1
  %count = load i64, ptr %countp
  %tablep = getelementptr %pruv_u16_map, ptr %map, i32 0, i32 2
  %table = load ptr, ptr %tablep
  %size = load i64, ptr %map
  %empty = icmp eq i64 %size, 0
  br i1 %empty, label %exit, label %slots
slots:
  %i = phi i64 [ 0, %entry ], [ %next_i, %advance ]
  %done = icmp eq i64 %i, %count
  br i1 %done, label %exit, label %look
look:
  %node = getelementptr %pruv_u16_entry, ptr %table, i64 %i
  %tag = load i64, ptr %node
  %vacant = icmp eq i64 %tag, 0
  br i1 %vacant, label %advance, label %free
free:
  call void @pruv_u16_entry_free(ptr %node)
  br label %advance
advance:
  %next_i = add i64 %i, 1
  br label %slots
exit:
  %words = mul i64 %count, 5
  call void @pruv_free(ptr %table, i64 %words)
  call void @pruv_free(ptr %map, i64 3)
  ret void
}
"#;

fn vec_scalar(t: &str) -> bool {
    g6_scalar(t) || crate::intwidth::is_wide_arg(t)
}

fn g6_scalar(t: &str) -> bool {
    matches!(t, "i64" | "bool" | "f64")
}

fn compound_f64_map(args: &[crate::gtype::GType], records: &HashSet<&str>) -> bool {
    matches!(args, [key, value] if matches!(key.name.as_str(), "i64" | "bool")
        && (value.to_key() == "option<f64>" || records.contains(value.name.as_str())))
}

pub(crate) fn compound_map_type(ty: &str, records: &HashSet<&str>) -> bool {
    ty.starts_with("hashmap<") && compound_f64_map(&crate::gtype::GType::from_key(ty).args, records)
}

/// G6_SPEC 13.1 collections, plus the G10 File handle.
fn g6_coll_ok(t: &str, records: &HashSet<&str>) -> bool {
    use crate::gtype::GType;
    match GType::try_from_key(t) {
        Ok(g) => match g.name.as_str() {
            "vec" => g.args.first().map_or(false, |a| vec_scalar(&a.to_key())),
            "hashset" => native_map_value(t).is_some() || g.args.first().is_some_and(|k| k.to_key() == "i64"),
            "hashmap" => native_map_value(t).is_some()
                || compound_f64_map(&g.args, records)
                || g.args.len() >= 2 && g6_scalar(&g.args[0].to_key()) && g6_scalar(&g.args[1].to_key()),
            _ => matches!(g.name.as_str(), "string" | "file" | "process" | "process_args" | "socket" | "listener" | "loop"),
        },
        Err(_) => false,
    }
}

/// a type that may occur in a G6 program on LLVM: no collection, or a supported one (never nested)
fn g6_type_ok(t: &str, vec_elems: &BTreeSet<String>, records: &HashSet<&str>) -> bool {
    if let Some(elem) = native_vec_elem(t) {
        return matches!(elem, VIEW_ELEM | RECORD_REF) || vec_elems.contains(elem);
    }
    if is_collection(t) {
        return g6_coll_ok(t, records);
    }
    if t == "boxed_str" || owns_positive(t) { return true; }
    if is_owned_result(t) {
        // The typed Result check already requires a value Ok payload.
        return !contains_collection(g_arg(t));
    }
    !contains_collection(t)
}

/// Reject f64 positions without a native representation or a supported host adapter.
fn f64_llvm_error(prog: &Program) -> Option<crate::diagnostic::PruvError> {
    use crate::foreign_shim::{walk_stmts, Node};
    let diag = |line, col| Some(crate::diagnostic::PruvError::new("codegen", line, col, "unsupported_type",
        "f64 (P18a) needs the Rust backend", "use the Rust backend"));
    let records = crate::emit_common::f64_types(&prog.types);
    fn holds(t: &crate::gtype::GType, records: &HashSet<&str>) -> bool {
        t.name == "f64" || records.contains(t.name.as_str()) || t.args.iter().any(|a| holds(a, records))
    }
    let map_records = crate::emit_common::f64_map_records(prog);
    fn unsupported(t: &crate::gtype::GType, records: &HashSet<&str>, map_records: &HashSet<&str>) -> bool {
        // Scalar slots and the R-6z1-13b compound adapters both preserve the IEEE representation.
        let f64_value_map = t.name == "hashmap" && (t.args.len() == 2 || t.is_fx_map()) && !holds(&t.args[0], records)
            && (t.args[1].name == "f64" || native_string_map(&t.to_key()) || compound_f64_map(&t.args, map_records));
        (holds(t, records) && matches!(t.name.as_str(), "vecdeque" | "hashmap" | "hashset") && !f64_value_map)
            || t.args.iter().any(|a| unsupported(a, records, map_records))
    }
    let key_f64 = |k: &str| unsupported(&crate::gtype::GType::from_key(k), &records, &map_records);
    let mut table = None;
    let mut first: Option<(i64, i64)> = None;
    let mut note = |line: i64, col: i64| if first.map_or(true, |p| (line, col) < p) { first = Some((line, col)) };
    for d in &prog.types {
        for fd in d.all_fields() {
            if key_f64(&fd.ty) {
                note(fd.line, fd.col);
            }
        }
    }
    for (i, f) in prog.functions.iter().enumerate() {
        let types = std::iter::once(f.ret.as_str()).chain(f.params.iter().map(|p| p.ty.as_str()));
        // R-6f-20: a sealed host entry takes the general adapter, which has no f64 slice or vector form
        if types.clone().any(|k| matches!(k, ARRAY_F64 | "vec<f64>")) && sealed_signature(f, table.get_or_insert_with(|| new_tt(prog)))
            // legacy: the same test bindings.rs uses to export a pruv_abi_* wrapper
            && prog.explicit.as_ref().map_or_else(|| is_host_abi_fn(f, table.get_or_insert_with(|| new_tt(prog)), false, false), |m| m.fns[i].host_entry) {
            note(f.line, f.col);
        }
        if types.clone().any(|k| holds(&crate::gtype::GType::from_key(k), &records)) {
            let host = prog.explicit.as_ref().map_or_else(|| {
                !is_internal_fn(f, table.get_or_insert_with(|| new_tt(prog))) && !is_coll_fn(f)
            }, |m| m.fns[i].host_entry);
            let scalar = |k: &str| matches!(k, "bool" | "f64") || crate::intwidth::of(k).is_some_and(|w| !w.is_char());
            let flat = |ty: &str| prog.types.iter().any(|d| d.name() == ty && crate::emit_common::flat_abi_record(d, &prog.types));
            // GAPFIX-16 (LMAPPLAN103-G1): records, enums and Vec element records on the native layout carry f64 fields
            // as `double` slots (hand Rust `#[repr(C)]`, alignment 8)
            let tt = table.get_or_insert_with(|| new_tt(prog));
            // the typed entry (float_signature off) takes every f64-holding type on the native layout and plain f64
            // values; any other f64 form (slices, vectors, flat word records) keeps the float adapter's rules below
            let typed = native_layout_type(tt, None, &f.ret) || f.params.iter().any(|p| native_layout_type(tt, Some(p), &p.ty))
                || host && prog.raw_entries.as_deref() != Some("c") && typed_f64_scalars(f, tt);
            let native = |p: Option<&Param>, ty: &str| !holds(&crate::gtype::GType::from_key(ty), &records)
                || native_layout_type(tt, p, ty) || ty == "f64" && p.map_or(true, |p| p.mode_pos.is_none() && !p.take);
            let supported = if f.foreign.is_some() {
                // SD-LANG-37 R-6z1-7e: an Option / Result of scalars may be the result next to f64 arguments
                (f.ret == "unit" || crate::foreign::trusted_value(&f.ret)
                    || crate::foreign::scalar_opt_result(&crate::gtype::GType::from_key(&f.ret)))
                    && f.params.iter().all(|p| !p.take && (p.mode_pos.is_none() || crate::intwidth::of(&p.ty).is_some()) && (crate::foreign::trusted_value(&p.ty)
                        || matches!(p.ty.as_str(), "str" | "array" | "array_u8" | "array_u16" | "array_bool")))
            } else if host && prog.raw_entries.as_deref() == Some("c") {
                (scalar(&f.ret) || f.ret == "unit") && f.params.iter().all(|p| !p.take && (
                    p.mode_pos.is_none() && scalar(&p.ty) || matches!(p.ty.as_str(), "array" | "array_u8" | "array_bool" | "str")
                ))
            } else if host && typed && !sealed_signature(f, tt) {
                native(None, &f.ret) && f.params.iter().all(|p| native(Some(p), &p.ty))
            } else {
                !host || sealed_signature(f, tt) || (matches!(f.ret.as_str(), "unit" | "vec<f64>") || scalar(&f.ret) || flat(&f.ret))
                    && f.params.iter().all(|p| {
                        if p.take { return p.ty == "vec<f64>" && p.mode_pos.is_none(); }
                        flat(&p.ty) || p.mode_pos.is_none() && (scalar(&p.ty)
                            || matches!(p.ty.as_str(), ARRAY_F64 | "str" | "array_u8" | "vec<f64>"))
                    })
            };
            if !supported {
                note(f.line, f.col);
            }
        }
        if key_f64(&f.ret) || f.params.iter().any(|p| key_f64(&p.ty)) {
            note(f.line, f.col);
        }
    }
    if let Some((line, col)) = first {
        return diag(line, col);
    }
    for f in &prog.functions {
        let mut at: Option<(i64, i64)> = None;
        let mut visit = |n: Node<'_>| {
            if at.is_some() {
                return;
            }
            match n {
                Node::Let(l) if key_f64(&l.ty) => at = Some((l.line, l.col)),
                Node::Expr(Expr::Call(c)) if
                    (c.name.starts_with("vec_") && native_vec_call_ty(c) == Some("vec<f64>")
                        && native_vec_call_elem(c).is_none() && !prog.functions.iter().any(|f| f.name == c.name))
                    => at = Some((c.line, c.col)),
                Node::Expr(e) if expr_ty(e).as_deref().is_some_and(key_f64) => at = Some((e.line(), e.col())),
                _ => {}
            }
        };
        // contracts first (source order), then the body
        for c in f.requires.iter().chain(f.ensures.iter()) {
            crate::foreign_shim::walk_expr(c, &mut visit);
        }
        walk_stmts(&f.body, &mut visit);
        if let Some((line, col)) = at {
            return diag(line, col);
        }
    }
    None
}

/// P19 (R-6z2-3): the first sorted / arr_binary_search / arr_sort (struct invariants, then each function's
/// contracts and body) is codegen/unsupported_type: the search and sort forms are lowered by the Rust backend only.
fn p19_llvm_error(prog: &Program) -> Option<crate::diagnostic::PruvError> {
    use crate::foreign_shim::{walk_stmts, Node};
    let err = |line: i64, col: i64| crate::diagnostic::PruvError::new("codegen", line, col, "unsupported_type",
        "search and sort (P19) needs the Rust backend", "use the Rust backend");
    for t in &prog.types {
        let TypeDecl::Struct(s) = t else { continue };
        let mut at: Option<(i64, i64)> = None;
        let mut visit = |n: Node<'_>| {
            if at.is_none() {
                if let Node::Expr(Expr::Call(c)) = n {
                    if c.name == "sorted" {
                        at = Some((c.line, c.col));
                    }
                }
            }
        };
        for e in &s.invariants {
            crate::foreign_shim::walk_expr(e, &mut visit);
        }
        if let Some((line, col)) = at {
            return Some(err(line, col));
        }
    }
    for f in &prog.functions {
        let mut at = None;
        let mut visit = |n: Node<'_>| {
            if at.is_none() {
                if let Node::Expr(Expr::Call(c)) = n {
                    if c.name == "sha256" {
                        at = Some(crate::diagnostic::PruvError::new("codegen", c.line, c.col, "unsupported_type",
                            "sha256 needs the Rust backend", "use the Rust backend with sha2 0.10"));
                    } else if matches!(c.name.as_str(), "sorted" | "arr_binary_search" | "arr_sort") {
                        at = Some(err(c.line, c.col));
                    }
                }
            }
        };
        for c in f.requires.iter().chain(f.ensures.iter()) {
            crate::foreign_shim::walk_expr(c, &mut visit);
        }
        walk_stmts(&f.body, &mut visit);
        if at.is_some() { return at; }
    }
    None
}

/// PruvError codegen/unsupported_type for the first G6 construct outside G6_SPEC 13.1, or None. Source order:
/// functions in order, the signature before the body, inside a body the earliest position.
pub fn g6_llvm_error(prog: &Program) -> Option<crate::diagnostic::PruvError> {
    use crate::foreign_shim::{walk_stmts, Node};
    let backend = |line, col, what: &str| Some(crate::diagnostic::PruvError::new("codegen", line, col, "unsupported_type",
        format!("{what} needs the Rust backend"), "use the Rust backend"));

    if !prog.closures.parameters.is_empty() { return backend(1,1,"a closure (P13)"); }
    // R-6d-4: the layout of a host Rust struct is owned by rustc
    for d in &prog.types {
        if let crate::ast::TypeDecl::Struct(s) = d {
            if s.host.is_some() {
                return backend(s.line, s.col, "a trusted rust struct (R-6d-4)");
            }
        }
    }
    crate::foreign::first_g6_use(prog)?;
    let map_records = crate::emit_common::f64_map_records(prog);
    let vec_elems = recursive_vec_elements(prog);
    let err = |line: i64, col: i64| {
        crate::diagnostic::PruvError::new("codegen", line, col, "unsupported_type", G6_UNSUPPORTED_MSG, G6_UNSUPPORTED_FIX)
    };
    let rust_error = |line, col, what| {
        crate::diagnostic::PruvError::new("codegen", line, col, "unsupported_type",
            format!("{what} needs the Rust backend"), "use the Rust backend")
    };
    fn needs_rust(ty: &crate::gtype::GType) -> bool {
        ty.name == "hashmap"
            && (ty.is_fx_map() || ty.args.first().is_some_and(|k| k.to_key() == "string"))
            || ty.args.iter().any(needs_rust)
    }
    let set_type = |key: &str| crate::gtype::GType::from_key(key).name == "hashset";
    for d in &prog.types {
        if let Some(field) = d.all_fields().into_iter().find(|f| set_type(&f.ty)) {
            return Some(rust_error(field.line, field.col, "HashSet"));
        }
    }
    // Only native tables can use String keys or an explicit hasher here.
    let rust_type = |key: &str| needs_rust(&crate::gtype::GType::from_key(key)) && native_map(key).is_none();
    let funcs: HashMap<_, _> = prog.functions.iter().map(|f| (f.name.as_str(), f)).collect();
    for f in &prog.functions {
        if f.trusted() && f.params.iter().any(|p| p.take || p.mode_pos.is_some() && crate::intwidth::of(&p.ty).is_none()) {
            return Some(rust_error(f.line, f.col, "this mutable or consuming trusted Rust argument"));
        }
        if f.foreign.is_some() {
            if f.ret == "vec<string>" || rust_type(&f.ret) {
                return Some(rust_error(f.line, f.col, "a trusted Vec<String> result"));
            }
            // G6b: catalog String and Vec<i64> results are boxed handles
            let owned = crate::gtype::GType::try_from_key(&f.ret).map(|t| crate::foreign::owned_result(&t)).unwrap_or(false);
            let ok = (crate::foreign::trusted_value(&f.ret) || f.ret == "unit" || owned || crate::foreign::host_view(f)
                || crate::foreign::scalar_opt_result(&crate::gtype::GType::from_key(&f.ret)))
                && f.params.iter().all(|p| {
                    (crate::foreign::trusted_value(&p.ty) || matches!(p.ty.as_str(), "array" | "array_u8" | "array_u16" | "array_bool" | "str")) && !p.take
                });
            if !ok {
                return Some(err(f.line, f.col));
            }
            continue;
        }
        // Only extended record payloads have an owner slot for take Option<P>.
        if f.params.iter().any(|p| p.take && p.ty.starts_with("option<")
            && crate::gtype::GType::try_from_key(&p.ty).is_ok_and(|t| t.name == "option" && t.args.first().is_some_and(|a| a.is_user_type()))
            && !prog.g9.as_ref().is_some_and(|m| m.extended.iter().any(|t| t == g_arg(&p.ty))
                && prog.types.iter().any(|d| matches!(d, TypeDecl::Struct(s) if s.name == g_arg(&p.ty)))))
        {
            return Some(rust_error(f.line, f.col, "a take Option<P> parameter"));
        }
        if f.params.iter().any(|p| rust_type(&p.ty)) || rust_type(&f.ret) {
            return Some(rust_error(f.line, f.col, "this collection type"));
        }
        if f.params.iter().any(|p| !g6_type_ok(&p.ty, &vec_elems, &map_records)) || !g6_type_ok(&f.ret, &vec_elems, &map_records) {
            return Some(err(f.line, f.col));
        }
        let mut bad: Vec<(i64, i64)> = Vec::new();
        let mut rust_only = Vec::new();
        walk_stmts(&f.body, &mut |n: Node<'_>| match n {
            Node::ForMap(w) => {
                if !expr_ty(&w.place).as_deref().is_some_and(native_string_map) {
                    rust_only.push((w.line, w.col, "map iteration"));
                }
            }
            Node::Let(l) => {
                if !g6_type_ok(&l.ty, &vec_elems, &map_records) {
                    bad.push((l.line, l.col));
                }
            }
            Node::Expr(e) => {
                if matches!(e, Expr::Call(c) if native_vec_call_elem(c).is_some_and(|elem| matches!(elem, VIEW_ELEM | RECORD_REF) || vec_elems.contains(elem))
                    && !funcs.contains_key(c.name.as_str())) {
                    return;
                }
                if let Some(t) = expr_ty(e) {
                    if rust_type(t) { rust_only.push((e.line(), e.col(), "this collection type")); }
                    // A direct map match tests the entry pointer and borrows its Option<String>
                    // payload. It never materializes an owned Option<Option<String>>.
                    let text_view = t == "option<option<string>>" && matches!(e, Expr::Call(c)
                        if matches!(c.name.as_str(), "map_get" | "map_take") && !funcs.contains_key(c.name.as_str())
                        && native_map_call(c) == Some("option<string>"));
                    if !text_view && !g6_type_ok(t, &vec_elems, &map_records) {
                        bad.push((e.line(), e.col()));
                    }
                }
                if let Expr::Call(c) = e {
                    // LG-28: a borrowed `Vec<i64>` / `Vec<bool>` argument to a `[i64]` / `[bool]` parameter needs no
                    // conversion here: both lower to the same `{ data, len, cap }` header with the same element layout
                    match c.name.as_str() {
                        // LG-SET-1: String sets use the native table (no remove yet); i64 sets use the host HashSet
                        "set_remove" if !funcs.contains_key(c.name.as_str()) && native_map_call(c).is_some() => rust_only.push((c.line, c.col, "set_remove")),
                        "map_remove" if native_map_call_ty(c).is_none() => rust_only.push((c.line, c.col, "map_remove")),
                        "map_take" if !native_map_call_ty(c).is_some_and(native_string_map) => rust_only.push((c.line, c.col, "map_take")),
                        "str_char_span" | "str_rfind_byte" if !funcs.contains_key(c.name.as_str()) =>
                            bad.push((c.line, c.col)),
                        "vec_at_mut" => rust_only.push((c.line, c.col, "vec_at_mut")),
                        "vec_truncate" | "vec_reverse" if !funcs.contains_key(c.name.as_str()) && native_vec_call_elem(c).is_none() => {
                            rust_only.push((c.line, c.col, if c.name == "vec_reverse" { "vec_reverse" } else { "vec_truncate" }));
                        }
                        "vec_clear" if !c.inst.as_ref().and_then(|i| i.args.first()).is_some_and(|t| g6_scalar(&t.to_key())) => {
                            rust_only.push((c.line, c.col, "vec_clear"));
                        }
                        "vec_extend_from_slice" if native_vec_call_elem(c).is_none() => rust_only.push((c.line, c.col, "vec_extend_from_slice")),
                        // SD-LANG-17 (R-6e-32b, gap 57): only the native deque layout can transfer its elements.
                        "vec_from_deque" if !funcs.contains_key(c.name.as_str()) => rust_only.push((c.line, c.col, "vec_from_deque")),
                        // SD-LANG-17 (gap 32b): native vectors and deques drain on LLVM; other element kinds stay
                        // rust_only
                        "vec_drain" if native_vec_call_elem(c).is_none() => rust_only.push((c.line, c.col, "vec_drain")),
                        "vec_remove" | "vec_insert" | "vec_pop_owned"
                            if !funcs.contains_key(c.name.as_str()) && native_vec_call_elem(c).is_none() => {
                            let name = match c.name.as_str() {
                                "vec_remove" => "vec_remove",
                                "vec_insert" => "vec_insert",
                                _ => "vec_pop",
                            };
                            rust_only.push((c.line, c.col, name));
                        }
                        "map_get_mut" if native_map_call(c).is_none() => bad.push((c.line, c.col)),
                        "vec_reserve"
                            if !c.inst.as_ref().and_then(|i| i.args.first()).is_some_and(|a| {
                                let k = a.to_key();
                                k == "i64" || k == "bool" || k == "string"
                            }) =>
                        {
                            rust_only.push((c.line, c.col, "vec_reserve"))
                        }
                        _ => {}
                    }
                    if !funcs.contains_key(c.name.as_str()) && crate::foreign::is_catalog(&c.name) && !crate::foreign::is_catalog_contract_only(&c.name) {
                        if let Some(inst) = &c.inst {
                            let compound_map = matches!(c.name.as_str(), "map_new" | "map_with_capacity" | "map_get" | "map_insert" | "map_contains")
                                && compound_f64_map(&inst.args, &map_records);
                            if !compound_map && native_map_call(c).is_none() && !inst.args.iter().all(|a| g6_scalar(&a.to_key())) {
                                bad.push((c.line, c.col));
                            }
                        }
                    }
                }
            }
        });
        if let Some(&(line, col, what)) = rust_only.iter().min() {
            return Some(rust_error(line, col, what));
        }
        if let Some(&(line, col)) = bad.iter().min() {
            return Some(err(line, col));
        }
    }
    None
}

fn is_coll_fn(f: &Function) -> bool {
    f.params.iter().any(|p| is_collection(&p.ty)) || is_collection(&f.ret)
}

pub(crate) fn float_signature(f: &Function, tt: &TypeTable) -> bool {
    !sealed_signature(f, tt) && std::iter::once(&f.ret).chain(f.params.iter().map(|p| &p.ty)).any(|ty|
        matches!(ty.as_str(), "f64" | ARRAY_F64 | "vec<f64>") || tt.decl(ty).is_some_and(|d| crate::emit_common::f64_map_record(d, &tt.decls)))
        // GAPFIX-16: a signature with a native-layout type takes the typed entry, f64 scalars included
        && !native_layout_type(tt, None, &f.ret) && !f.params.iter().any(|p| native_layout_type(tt, Some(p), &p.ty))
        && !typed_f64_scalars(f, tt)
}

/// GAPFIX-33 (LMAPBT-G1): a signature whose only f64 positions are plain `f64` values (the result, read params) and
/// which the float adapter has no form for (a `Vec<String>`, an `[i64]` slice, ...) takes the typed entry, which
/// carries a plain f64 as a `double` (GAPFIX-16). Signatures the adapter takes keep its ABI.
pub(crate) fn typed_f64_scalars(f: &Function, tt: &TypeTable) -> bool {
    fn any_f64(tt: &TypeTable, g: &crate::gtype::GType) -> bool {
        g.name == "f64" || g.name == ARRAY_F64 || holds_f64(tt, &g.name, &mut HashSet::new()) || g.args.iter().any(|a| any_f64(tt, a))
    }
    let has = |ty: &str| any_f64(tt, &crate::gtype::GType::from_key(ty));
    let scalar = |k: &str| matches!(k, "bool" | "f64") || crate::intwidth::of(k).is_some_and(|w| !w.is_char());
    let flat = |ty: &str| tt.decl(ty).is_some_and(|d| crate::emit_common::flat_abi_record(d, &tt.decls));
    let plain = (f.ret == "f64" || !has(&f.ret)) && f.params.iter().all(|p| !has(&p.ty) || p.ty == "f64" && !p.take && p.mode_pos.is_none());
    let any = f.ret == "f64" || f.params.iter().any(|p| p.ty == "f64");
    // the float adapter's own forms (f64_llvm_error's adapter branch)
    let adapter = (matches!(f.ret.as_str(), "unit" | "vec<f64>") || scalar(&f.ret) || flat(&f.ret))
        && f.params.iter().all(|p| if p.take { p.ty == "vec<f64>" && p.mode_pos.is_none() } else {
            flat(&p.ty) || p.mode_pos.is_none() && (scalar(&p.ty) || matches!(p.ty.as_str(), ARRAY_F64 | "str" | "array_u8" | "vec<f64>"))
        });
    // raw C entries keep the float adapter (its raw C forms, `[i64]` / `[bool]` slices included)
    plain && any && !adapter && !tt.raw_c && !sealed_signature(f, tt)
}

/// GAPFIX-16 (LMAPPLAN103-G1): an entry param / result type on the native record layout (records, payload enums,
/// element-record vectors, `Option<f64>` and the other tag + slot options), which carries f64 as `double` slots.
fn native_layout_type(tt: &TypeTable, p: Option<&Param>, ty: &str) -> bool {
    wide_option(ty) || host_enum(tt, ty).is_some() || host_vec_struct(tt, ty).is_some_and(expanded_host_record)
        || p.map_or_else(|| host_record_result(tt, ty).is_some(), |p| p.mode_pos.is_none() && host_record_param(tt, p).is_some())
        || host_option_payload(ty).is_some_and(|t| host_record_any(tt, t).is_some_and(expanded_host_record))
        // GAPFIX-30 audit: `Option<Vec<R>>` read params and `Option<Vec<R>>` / `Result<Vec<R>, F>` results of a native
        // element record are on the native layout too (f64 fields as `double` slots)
        || opt_vec_elem_option(tt, ty).is_some() && p.map_or(true, |p| p.mode_pos.is_none() && !p.take)
        || p.is_none() && (result_vec_ok_elem(tt, ty).is_some() || enum_error_record(tt, ty).is_some())
}

pub(crate) fn float_return_type(f: &Function) -> &str {
    match f.ret.as_str() {
        "vec<f64>" => "::std::vec::Vec<f64>",
        "unit" => "()",
        ret => ret,
    }
}

pub(crate) fn float_param_type(p: &Param) -> String {
    let elem = match p.ty.as_str() {
        "array" => Some("i64"), "array_u8" => Some("u8"), "array_bool" => Some("bool"), _ => None,
    };
    if let Some(elem) = elem {
        let mode = if p.mode_pos.is_some() { "mut " } else { "" };
        return format!("&{mode}[{elem}]");
    }
    if p.mode_pos.is_some() { return format!("&mut {}", p.ty); }
    if p.by_ref { return format!("&{}", p.ty); } // GAPFIX-14a S4a: a read `ref S` record parameter
    match p.ty.as_str() {
        ARRAY_F64 => "&[f64]".into(),
        "str" => "&str".into(),
        "vec<f64>" if p.take => "::std::vec::Vec<f64>".into(),
        "vec<f64>" => "&::std::vec::Vec<f64>".into(),
        ty => ty.into(),
    }
}

// Scalar floating-point entries pass double in the platform floating-point ABI.
// Keep the Rust declaration and external IR signature together.
/// GAPFIX-14c3 audit: the GEP index paths of the bool fields of a flat record (nested flat records followed)
fn flat_bool_fields(tt: &TypeTable, ty: &str, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
    let Some(d) = tt.decl(ty) else { return };
    for (j, field) in d.all_fields().iter().enumerate() {
        path.push(j);
        if field.ty == "bool" {
            out.push(path.clone());
        } else if tt.decl(&field.ty).is_some() {
            flat_bool_fields(tt, &field.ty, path, out);
        }
        path.pop();
    }
}

fn float_entry(f: &Function, tt: &TypeTable, m: &mut Mod, entry: Option<&mut String>, target: AbiTarget, raw: bool) -> (String, String) {
    let callee = if entry.is_some() { "entry" } else { "body" };
    let (ir, binding, checks) = float_adapter(f, tt, m, callee, target, raw, false);
    // Leave the public C ABI intact. Only read-only Rust calls can use this second
    // signature. Raw manifest modes, inout and owned buffers retain all their checks.
    // Identical twins would force a shared out-of-line body in object builds.
    if raw || f.ret == "vec<f64>" || f.params.iter().any(|p| p.take || p.mode_pos.is_some() || p.ty == "vec<f64>")
        || !(checks || float_registers(tt, &f.ret, target).is_some()
            || f.params.iter().any(|p| !p.by_ref && float_fields(tt, &p.ty).is_some())) {
        return (ir, binding);
    }
    // As for the word ABI, inline through the checked wrapper to avoid spilling the
    // aggregate again. The object emitter can still share large bodies between twins.
    if let Some(check) = entry { typed_entry_inline(check); }
    let (typed, binding, _) = float_adapter(f, tt, m, callee, target, raw, true);
    (format!("{ir}\n\n{typed}"), binding)
}

// Small homogeneous records travel as scalar arguments. This also avoids the
// SysV aggregate spill rule when earlier arguments exhaust the FP registers.
fn float_fields<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a StructDecl> {
    let d = tt.decl(ty)?;
    let TypeDecl::Struct(s) = d else { return None };
    ((2..=4).contains(&s.fields.len()) && s.fields.iter().all(|f| f.ty == "f64")
        && crate::emit_common::flat_abi_record(d, &tt.decls)).then_some(s)
}

// Match rustc's extern C return coercion. Other aggregates keep the explicit output pointer.
fn float_registers(tt: &TypeTable, ty: &str, target: AbiTarget) -> Option<(String, usize)> {
    let n = float_fields(tt, ty)?.fields.len();
    match target {
        AbiTarget::AppleArm64 => Some((format!("[{n} x double]"), n)),
        AbiTarget::SysV if n == 2 => Some(("{ double, double }".into(), n)),
        _ => None,
    }
}

fn float_adapter(f: &Function, tt: &TypeTable, m: &mut Mod, callee: &str, target: AbiTarget, raw: bool, typed: bool) -> (String, String, bool) {
    let suffix = if typed { "__typed" } else { "" };
    let symbol = format!("{}pruv_abi_{}{suffix}", m.sym_pre, mangle(&f.name));
    let mut external = Vec::new();
    let mut internal = Vec::new();
    let mut params = Vec::new();
    let mut rust_params = Vec::new();
    let mut args = Vec::new();
    let mut body = String::new();
    let mut take_copies = String::new();
    let mut prelude = String::new();
    // GAPFIX-14c3 audit: a C caller's records are checked (bool field bytes, inout overlap) before they are read
    let mut record_loads = String::new();
    let mut bool_checks = String::new();
    // GAPFIX14C3-B1 / B3: after every length check, in the R-6p-21 phase order: descriptors, bool bytes, UTF-8
    let mut desc_checks = String::new();
    let mut utf8_checks = String::new();
    let mut handoffs = String::new();
    let mut vec_loads = String::new();
    let mut regions: Vec<(String, String, String, bool)> = Vec::new(); // (ptr, len, element size, inout)
    let takes_vec = f.params.iter().any(|p| p.take && p.ty == "vec<f64>");
    if takes_vec {
        body.push_str("  %handoff.prev = load ptr, ptr @pruv_handoffs\n");
    }
    if takes_vec || f.ret == "vec<f64>" {
        prelude.push_str("extern \"C\" { fn pruv_runtime_rust_allocator_v2(); } pruv_runtime_rust_allocator_v2(); ");
    }
    for (i, p) in f.params.iter().enumerate() {
        params.push(format!("a{i}: {}", float_param_type(p)));
        if tt.decl(&p.ty).is_some_and(|d| crate::emit_common::flat_abi_record(d, &tt.decls)) {
            let ty = &p.ty;
            let lt = lty(ty);
            if let Some(s) = float_fields(tt, ty).filter(|_| typed && !p.by_ref) {
                let mut value = "poison".to_string();
                for (j, field) in s.fields.iter().enumerate() {
                    external.push(format!("double %a{i}.{j}"));
                    rust_params.push(format!("a{i}_{j}: f64"));
                    args.push(format!("a{i}.{}", field.name));
                    record_loads.push_str(&format!("  %record{i}.{j} = insertvalue {lt} {value}, double %a{i}.{j}, {j}\n"));
                    value = format!("%record{i}.{j}");
                }
                internal.push(format!("{lt} {value}"));
                continue;
            }
            external.push(format!("ptr %a{i}"));
            // Rust bool fields are already valid. The raw symbol must check every byte before loading.
            if !typed {
                let mut paths = Vec::new();
                flat_bool_fields(tt, ty, &mut vec![], &mut paths);
                for (k, path) in paths.iter().enumerate() {
                    let idx: String = path.iter().map(|j| format!(", i32 {j}")).collect();
                    bool_checks.push_str(&format!("  %bf{i}.{k} = getelementptr {lt}, ptr %a{i}, i32 0{idx}\n  call void @pruv_check_bool_field(ptr %bf{i}.{k})\n"));
                    m.bool_checks = true;
                }
                regions.push((format!("%a{i}"), "1".into(), format!("ptrtoint (ptr getelementptr ({lt}, ptr null, i32 1) to i64)"), p.mode_pos.is_some()));
            }
            if p.mode_pos.is_some() {
                rust_params.push(format!("a{i}: *mut {ty}"));
                args.push(format!("a{i}"));
                internal.push(format!("ptr %a{i}"));
            } else {
                rust_params.push(format!("a{i}: *const {ty}"));
                args.push(if p.by_ref { format!("a{i}") } else { format!("&a{i}") });
                record_loads.push_str(&format!("  %record{i} = load {lt}, ptr %a{i}\n"));
                internal.push(format!("{lt} %record{i}"));
            }
            continue;
        }
        if p.ty == "vec<f64>" {
            if p.take {
                prelude.push_str(&format!("let mut a{i} = ::std::mem::ManuallyDrop::new(a{i}); "));
            }
            let data = if p.take { "as_mut_ptr" } else { "as_ptr" };
            if p.take {
                prelude.push_str(&format!("let mut v{i} = pruv_owned::PruvOwnedRaw {{ data: if a{i}.capacity() == 0 {{ ::std::ptr::null_mut() }} else {{ a{i}.{data}() as *mut u8 }}, len: a{i}.len() as i64, cap: a{i}.capacity() as i64 }}; "));
            } else {
                // a borrowed input is only read: its spare capacity is not passed, so only the length is bounded
                prelude.push_str(&format!("let mut v{i} = pruv_owned::PruvOwnedRaw {{ data: if a{i}.is_empty() {{ ::std::ptr::null_mut() }} else {{ a{i}.{data}() as *mut u8 }}, len: a{i}.len() as i64, cap: a{i}.len() as i64 }}; "));
            }
            external.push(format!("ptr %v{i}"));
            rust_params.push(format!("v{i}: *mut pruv_owned::PruvOwnedRaw"));
            args.push(format!("&mut v{i}"));
            if p.take {
                take_copies.push_str(&format!("  %take{i} = alloca {ARR}\n  %value{i} = load {ARR}, ptr %v{i}\n  store {ARR} %value{i}, ptr %take{i}\n"));
                internal.push(format!("ptr %take{i}"));
            } else {
                internal.push(format!("ptr %v{i}"));
            }
            desc_checks.push_str(&format!("  call void @pruv_owned_check_v1(ptr %v{i}, i64 8, i64 8)\n"));
            vec_loads.push_str(&format!("  %vd{i} = load ptr, ptr %v{i}\n  %vlp{i} = getelementptr inbounds i8, ptr %v{i}, i64 8\n  %vn{i} = load i64, ptr %vlp{i}\n"));
            regions.push((format!("%vd{i}"), format!("%vn{i}"), "8".into(), false));
            // GAPFIX-14c4 (audit): the 24-byte descriptor itself is storage an inout argument must not overlap
            regions.push((format!("%v{i}"), "1".into(), "24".into(), false));
            if p.take {
                // (after the record / bool / overlap checks below: a stop there leaves the buffer to the caller)
                handoffs.push_str(&format!("  %handoff{i} = alloca %pruv.handoff\n  call void @pruv_handoff_begin(ptr %handoff{i}, ptr %v{i}, i64 8)\n"));
            }
            continue;
        }
        if matches!(p.ty.as_str(), ARRAY_F64 | "str" | "array_u8" | "array" | "array_bool") {
            // R-6z1-7b (SD-LANG-34): a str next to f64 is the typed &str pair; the typed binding hands valid UTF-8
            let (elem, what) = match p.ty.as_str() {
                "str" => ("u8", "str length"),
                "array_u8" => ("u8", "array length"),
                "array" => ("i64", "array length"),
                "array_bool" => ("bool", "array length"),
                _ => ("f64", "array length"),
            };

            external.extend([format!("ptr %a{i}"), format!("i64 %n{i}")]);
            internal.extend([format!("ptr %a{i}"), format!("i64 %n{i}")]);
            let (ptr, accessor) = if p.mode_pos.is_some() { ("mut", "as_mut_ptr") } else { ("const", "as_ptr") };
            rust_params.extend([format!("a{i}: *{ptr} {elem}"), format!("n{i}: i64")]);
            args.extend([format!("a{i}.{accessor}()"), format!("a{i}.len() as i64")]);
            // SPEC section 7: a raw array length outside 0..=2^40 stops the program before the body (exit 101).
            let msg = m.string(what);
            m.uses_repr = true;
            body.push_str(&format!("  %ln.p{i} = icmp ugt i64 %n{i}, {}\n  br i1 %ln.p{i}, label %len.bad.{i}, label %len.ok.{i}\n\
                len.bad.{i}:\n  call void @pruv_panic_repr(i64 %n{i}, ptr {msg})\n  unreachable\nlen.ok.{i}:\n", 1u64 << 40));
            // GAPFIX-14c3 (GAPLLVM1-A1): a C caller may pass any byte; only 0 / 1 reach the body (exit 101 otherwise)
            // (after every length check, so the first bad length is reported first, as in the other raw entries).
            // The f64 entry symbol is C-linkable in every manifest mode, and its body reads the bytes with `!range`.
            if !typed && p.ty == "array_bool" {
                bool_checks.push_str(&format!("  call void @pruv_check_bool(ptr %a{i}, i64 %n{i})\n"));
            }
            // GAPFIX14C3-B3: a C caller's `str` bytes are UTF-8 before the body reads them as text (exit 101 otherwise)
            if !typed && p.ty == "str" {
                utf8_checks.push_str(&format!("  call void @pruv_check_utf8(ptr %a{i}, i64 %n{i})\n"));
            }
            {
                let size = if matches!(p.ty.as_str(), ARRAY_F64 | "array") { "8" } else { "1" };
                regions.push((format!("%a{i}"), format!("%n{i}"), size.into(), p.mode_pos.is_some()));
            }
            continue;
        }
        let t = lty(&p.ty);

        if p.ty == "bool" {
            external.push(format!("i64 %a{i}"));
            body.push_str(&format!("  %b{i} = icmp ne i64 %a{i}, 0\n"));
            internal.push(format!("i1 %b{i}"));
            rust_params.push(format!("a{i}: i64"));
            args.push(format!("a{i} as i64"));
        } else {
            let attr = crate::abi::integer_extension(target, &p.ty);
            external.push(format!("{t} {attr} %a{i}"));
            internal.push(format!("{t} %a{i}"));
            rust_params.push(format!("a{i}: {}", p.ty));
            args.push(format!("a{i}"));
        }
    }
    // GAPFIX-14c3 audit (SPEC section 7): an inout array or record of a C caller shares no byte with another argument
    // (exit 101 before the body writes), as the other raw entries check; safe Rust callers pass this in O(1)
    body.push_str(&desc_checks);
    body.push_str(&bool_checks);
    body.push_str(&utf8_checks);
    if regions.iter().any(|r| r.3) {
        body.push_str(&vec_loads);
        m.overlap = true;
        m.uses_repr = true;
        // GAPFIX14C3-B3: the function identity the other raw entries print (`crate::f`)
        let disp = m.fn_disp.get(&f.name).cloned().unwrap_or_else(|| f.name.clone());
        let name = m.string(&disp);
        let msg = m.string("inout argument overlaps another argument");
        let mut k = 0;
        for (x, a) in regions.iter().enumerate() {
            for b in &regions[x + 1..] {
                if a.3 || b.3 {
                    body.push_str(&format!("  %ov{k} = call i1 @pruv_overlap(ptr {}, i64 {}, i64 {}, ptr {}, i64 {}, i64 {})\n  br i1 %ov{k}, label %ov.bad.{k}, label %ov.ok.{k}\n\
                        ov.bad.{k}:\n  call void @pruv_panic_requires(ptr {name}, ptr {msg})\n  unreachable\nov.ok.{k}:\n", a.0, a.1, a.2, b.0, b.1, b.2));
                    k += 1;
                }
            }
        }
    }
    body.push_str(&handoffs);
    body.push_str(&record_loads);
    let result_vec = f.ret == "vec<f64>";
    let result_record = tt.decl(&f.ret).is_some_and(|d| crate::emit_common::flat_abi_record(d, &tt.decls));
    let public_ret = float_return_type(f);
    let direct = if typed { float_registers(tt, &f.ret, target) } else { None };
    let (t, rt, rust_rt) = match f.ret.as_str() {
        _ if result_vec => ("void".into(), "void".into(), "()"),
        _ if result_record => match &direct {
            Some((rt, _)) => (lty(&f.ret), rt.clone(), public_ret),
            None => (lty(&f.ret), "void".into(), "()"),
        },
        "unit" => ("void".into(), "void".into(), "()"),
        "bool" => ("i1".into(), "i64".into(), "i64"),
        t => (lty(t), format!("{} {}", crate::abi::integer_extension(target, t), lty(t)), t),
    };
    if (result_record && direct.is_none()) || result_vec {
        external.push("ptr %out".into());
        let out_ty = if result_vec { "pruv_owned::PruvOwnedRaw" } else { public_ret };
        rust_params.push(format!("out: *mut {out_ty}"));
        prelude.push_str("let mut out = ::std::mem::MaybeUninit::uninit(); ");
        args.push("out.as_mut_ptr()".into());
        if result_vec { internal.insert(0, "ptr %out".into()); }
    }
    body.push_str(&take_copies);
    let call = format!("call {t} @{}__pruv_{callee}({})", mangle(&f.name), internal.join(", "));
    if t == "void" { body.push_str(&format!("  {call}\n")); }
    else { body.push_str(&format!("  %r = {call}\n")); }
    if takes_vec { body.push_str("  store ptr %handoff.prev, ptr @pruv_handoffs\n"); }
    let conversion = if let Some((_, n)) = direct {
        let mut value = "poison".to_string();
        for j in 0..n {
            body.push_str(&format!("  %field{j} = extractvalue {t} %r, {j}\n  %result{j} = insertvalue {rt} {value}, double %field{j}, {j}\n"));
            value = format!("%result{j}");
        }
        body.push_str(&format!("  ret {rt} {value}"));
        ""
    } else if result_record {
        body.push_str(&format!("  store {t} %r, ptr %out\n  ret void"));
        "; out.assume_init()"
    } else if t == "void" {
        body.push_str("  ret void");
        if result_vec {
            "; let raw = out.assume_init(); if raw.cap == 0 { ::std::vec::Vec::new() } else { ::std::vec::Vec::from_raw_parts(raw.data.cast(), raw.len as usize, raw.cap as usize) }"
        } else { "" }
    } else if t == "i1" {
        body.push_str("  %z = zext i1 %r to i64\n  ret i64 %z");
        " != 0"
    } else {
        body.push_str(&format!("  ret {t} %r"));
        ""
    };
    let attr = if typed { " alwaysinline" } else { "" };
    let ir = format!("define {rt} @{symbol}({}){attr} {{\n{body}\n}}", external.join(", "));
    let visibility = if raw { "pub(crate)" } else { "pub" };
    // Let Rust inline the text-to-scalar binding before ThinLTO imports the
    // checked kernel. Otherwise the caller can still pay for a binding call.
    let inline = if typed && !result_record && f.params.iter().any(|p| p.ty == "str") { "#[inline]\n" } else { "" };
    let rust = format!("\n{inline}{visibility} fn {}({}) -> {public_ret} {{\n    extern \"C\" {{ #[link_name = \"{symbol}\"] fn entry({}) -> {rust_rt}; }}\n    unsafe {{ {prelude}entry({}){conversion} }}\n}}\n",
        f.name, params.join(", "), rust_params.join(", "), args.join(", "));
    (ir, rust, !bool_checks.is_empty() || !utf8_checks.is_empty())
}

/// Python `is_host_abi_fn`: a function that gets `pruv_abi_*` wrappers: legacy = every ordinary function that is not a
/// specialization or collection/extended-bearing; G4 explicit mode = additionally only the host entries (a child-public
/// function is never exported just because Pruv callers can name it). `host` = the function's host-entry flag.
pub fn is_host_abi_fn(f: &Function, tt: &TypeTable, explicit: bool, host: bool) -> bool {
    let map_kind = host_map_params(f);
    !float_signature(f, tt) && f.foreign.is_none()
        && (host || !has_option_str_view_param(f))
        && !crate::emit_common::is_spec_fn(&f.name)
        // LG-MAP-L3: a host entry's read HashMap<String, V> parameters have a view-table ABI (host_map_param)
        && (!is_coll_fn(f) || host && (!is_collection(&f.ret) || host_map_ret(f).is_some()) && f.params.iter().all(|p| !is_collection(&p.ty) || map_kind(p).is_some()))
        && !host_unsupported_ext(f, tt)
        && (host || !host_owned_result_record(tt, &f.ret) && !f.params.iter().any(|p| host_record_param(tt, p).is_some()))
        && (host || !std::iter::once(&f.ret).chain(f.params.iter().map(|p| &p.ty)).any(|t| wide_option(t) || host_vec_struct(tt, t).is_some() || host_vec_enum(tt, t).is_some() || host_enum(tt, t).is_some() || host_tuple(tt, t).is_some() || host_record_result(tt, t).is_some()
            // GAPFIX-30 audit A6: the `Option<Vec<R|E>>` / `Result<Vec<R|E>, F>` entry ABIs are explicit-host only too
            || opt_vec_elem_option(tt, t).is_some() || result_vec_ok_elem(tt, t).is_some()))
        // L-LG13 / L-LG10: the Vec<String> and Option<[u16]> ABIs exist only for explicit host entries (their take
        // handoff is registered per host entry)
        // R-6f-23 (GAPFIX-11): the `Option<Vec<T>>` result out convention, too (a legacy internal fn stays internal)
        && (host || !host_vec_string_ret(f) && !host_opt_vec_ret(&f.ret) && option_record_vec_element(&f.ret).is_none() && !f.params.iter().any(|p| host_vec_string(f, p) || mixed_vec_string(tt, f, p) || host_opt_u16(f, p) || host_opt_string(f, p) || host_opt_vec_param(p) || map_kind(p).is_some() || host_nested_param(f, p)))
        && (!has_take_array(f) || host && host_take_bytes(f))
        // GAPFIX-2: a borrowed view result crosses the host boundary only at an explicit-mode host entry (R-6f-7)
        && (host || !f.borrowed_result)
        && (host || (!explicit && !crate::emit_common::has_llvm_unsupported_int_sig(f, tt)))
        // an inout entry is exported only as an explicit-mode host entry (legacy inout fns stay internal)
        && (!has_inout(f) || (explicit && host))
}

/// Overlap-check library (module text after the pruv_shrink_v2 slot; set by `Mod::overlap`)
const DECLS_OVERLAP: &str = "declare { i64, i1 } @llvm.umul.with.overflow.i64(i64, i64)
declare { i64, i1 } @llvm.uadd.with.overflow.i64(i64, i64)
define internal i1 @pruv_overlap(ptr %a, i64 %an, i64 %ae, ptr %b, i64 %bn, i64 %be) nounwind {
entry:
  %an.neg = icmp slt i64 %an, 0
  %bn.neg = icmp slt i64 %bn, 0
  %neg = or i1 %an.neg, %bn.neg
  br i1 %neg, label %bad, label %len
len:
  %am = call { i64, i1 } @llvm.umul.with.overflow.i64(i64 %an, i64 %ae)
  %ab = extractvalue { i64, i1 } %am, 0
  %ao = extractvalue { i64, i1 } %am, 1
  %bm = call { i64, i1 } @llvm.umul.with.overflow.i64(i64 %bn, i64 %be)
  %bb = extractvalue { i64, i1 } %bm, 0
  %bo = extractvalue { i64, i1 } %bm, 1
  %a0 = ptrtoint ptr %a to i64
  %b0 = ptrtoint ptr %b to i64
  %ax = call { i64, i1 } @llvm.uadd.with.overflow.i64(i64 %a0, i64 %ab)
  %a1 = extractvalue { i64, i1 } %ax, 0
  %axo = extractvalue { i64, i1 } %ax, 1
  %bx = call { i64, i1 } @llvm.uadd.with.overflow.i64(i64 %b0, i64 %bb)
  %b1 = extractvalue { i64, i1 } %bx, 0
  %bxo = extractvalue { i64, i1 } %bx, 1
  %o1 = or i1 %ao, %bo
  %o2 = or i1 %o1, %axo
  %o3 = or i1 %o2, %bxo
  br i1 %o3, label %bad, label %cmp
cmp:
  %az = icmp eq i64 %ab, 0
  %bz = icmp eq i64 %bb, 0
  %z = or i1 %az, %bz
  %c1 = icmp ult i64 %a0, %b1
  %c2 = icmp ult i64 %b0, %a1
  %c = and i1 %c1, %c2
  %nz = xor i1 %z, true
  %r = and i1 %c, %nz
  ret i1 %r
bad:
  ret i1 true
}
";

/// Generation with a chosen target ABI. SysV is byte-identical to gen_llvm.
pub fn gen_llvm_for(prog: &Program, verified: bool, trust_callers: bool, budget: u64, target: AbiTarget) -> R<(String, String)> {
    gen_llvm_any(prog, verified, trust_callers, budget, target).map_err(|e| match e {
        crate::codegen::GenError::Msg(m) => m,
        crate::codegen::GenError::Diag(p) => format!("{}: {}", p.code, p.message),
    })
}

/// Python `gen_llvm`: a program that uses generics is specialized first (shared plan, mono.rs; a specialization limit is
/// a diagnostic) and lowered from the concrete program; any other program is lowered directly.
pub fn gen_llvm_any(
    prog: &Program,
    verified: bool,
    trust_callers: bool,
    budget: u64,
    target: AbiTarget,
) -> Result<(String, String), crate::codegen::GenError> {
    gen_llvm_any_ex(prog, verified, trust_callers, budget, target, "requires")
}

/// `gen_llvm_any` with the G6 boundary check mode of the shim helpers (requires|all|off, docs/G6_SPEC.md 12.3).
/// A G6 program outside the supported subset (G6_SPEC 13.1) is a codegen/unsupported_type diagnostic.
pub fn gen_llvm_any_ex(
    prog: &Program,
    verified: bool,
    trust_callers: bool,
    budget: u64,
    target: AbiTarget,
    foreign_checks: &str,
) -> Result<(String, String), crate::codegen::GenError> {
    gen_llvm_any_ex_g4(prog, None, verified, trust_callers, budget, target, foreign_checks)
}

/// `gen_llvm_any` for a checked program of explicit visibility mode (G4 A3; `g4` = None is `gen_llvm_any`).
pub fn gen_llvm_any_g4(
    prog: &Program,
    g4: Option<&crate::modules::G4>,
    verified: bool,
    trust_callers: bool,
    budget: u64,
    target: AbiTarget,
) -> Result<(String, String), crate::codegen::GenError> {
    gen_llvm_any_ex_g4(prog, g4, verified, trust_callers, budget, target, "requires")
}

/// `gen_llvm_any_ex` with the explicit-mode data (G4 A3): explicit mode always goes through the specialization plan, which
/// names every function and type by its Rust stem (Python `gen_llvm`: `first_g3_use(prog) is not None or prog.explicit`).
pub fn gen_llvm_any_ex_g4(
    prog: &Program,
    g4: Option<&crate::modules::G4>,
    verified: bool,
    trust_callers: bool,
    budget: u64,
    target: AbiTarget,
    foreign_checks: &str,
) -> Result<(String, String), crate::codegen::GenError> {
    use crate::codegen::GenError;
    if !matches!(foreign_checks, "requires" | "all" | "off") {
        return Err(GenError::Msg("foreign_checks must be requires, all or off".to_string()));
    }
    if crate::typeinfo::first_g3_use(prog).is_some() || g4.is_some() {
        let plan = crate::mono::specialize_g4(prog, g4).map_err(|e| match e {
            crate::mono::MonoError::Limit(p) => GenError::Diag(p),
            crate::mono::MonoError::Internal(m) => GenError::Msg(m),
        })?;
        return gen_llvm_with_plan(prog, g4, &plan, verified, trust_callers, budget, target, foreign_checks);
    }
    gen_llvm_concrete_ex(prog, verified, trust_callers, budget, target, foreign_checks)
}

/// Generate from a specialization plan, preserving ABI checks that need source types.
pub fn gen_llvm_with_plan(
    source: &Program,
    g4: Option<&crate::modules::G4>,
    plan: &crate::mono::SpecPlan,
    verified: bool,
    trust_callers: bool,
    budget: u64,
    target: AbiTarget,
    foreign_checks: &str,
) -> Result<(String, String), crate::codegen::GenError> {
    if let Some(e) = crate::bindings::llvm_param_abi_error(source, g4)
        .or_else(|| crate::bindings::enum_specialization_error(source, &plan.program, g4)) {
        return Err(crate::codegen::GenError::Diag(e));
    }
    gen_llvm_with_specializations(&plan.program, verified, trust_callers, budget, target, foreign_checks, &plan.args)
}

/// The generator proper, for a CONCRETE program (a plan.program of mono.rs, or a program without G3): no type parameter
/// reaches it.
pub fn gen_llvm_concrete(prog: &Program, verified: bool, trust_callers: bool, budget: u64, target: AbiTarget) -> R<(String, String)> {
    gen_llvm_concrete_ex(prog, verified, trust_callers, budget, target, "requires").map_err(|e| match e {
        crate::codegen::GenError::Msg(m) => m,
        crate::codegen::GenError::Diag(p) => format!("{}: {}", p.code, p.message),
    })
}

fn typed_result_llvm_error(prog: &Program, specialized: &HashMap<String, Vec<crate::gtype::GType>>) -> Option<crate::diagnostic::PruvError> {
    use crate::foreign_shim::{walk_stmts, Node};
    use crate::gtype::{format_type, is_g3_key, is_value, Decls, GType};

    let decls = |name: &str| {
        prog.types.iter().find(|d| d.name() == name).map(|d| (
            d.tparams().len(),
            d.all_fields().iter().map(|f| GType::from_key(&f.ty)).collect(),
        ))
    };
    let in_type = |ty: &GType, in_decl| {
        fn reject<'a>(ty: &'a GType, in_decl: bool, specialized: &'a HashMap<String, Vec<GType>>, decls: Decls) -> Option<&'a GType> {
            if ty.has_owned_value() && !owns_positive(&ty.to_key()) {
                return Some(ty);
            }
            // textout G3: a user error type next to an owned Ok payload must be a value (no buffer to drop)
            if ty.name == "result" && ty.args.len() == 2 && ty.has_owned_value() && !is_value(&ty.args[1], decls) {
                return Some(ty);
            }
            if ty.has_string_error() {
                // LB8 R-6g7-1: Result<(), String> has an empty Ok slot, so only the error needs a drop path
                if in_decl || !(ty.args[0].name == "unit" || is_value(&ty.args[0], decls)) {
                    return Some(ty);
                }
            } else if ty.args.iter().any(GType::has_string_error) {
                return Some(ty);
            }
            let args = if ty.args.is_empty() {
                specialized.get(&ty.name).map_or(&[][..], Vec::as_slice)
            } else {
                &ty.args
            };
            args.iter().find_map(|arg| reject(arg, in_decl, specialized, decls))
        }
        reject(ty, in_decl, specialized, &decls).map(|hit| (format_type(hit), u8::from(hit.has_string_error()) + 2 * u8::from(hit.has_owned_value())))
    };
    let in_key = |key: &str, in_decl| {
        if is_g3_key(key) || specialized.contains_key(key) {
            in_type(&GType::from_key(key), in_decl)
        } else {
            None
        }
    };
    let in_expr = |e: &Expr| {
        let targs = match e {
            Expr::Ctor(x) => x.targs.as_ref(),
            Expr::Call(x) => x.targs.as_ref(),
            Expr::StructLit(x) => x.targs.as_ref(),
            Expr::EnumCtor(x) => x.targs.as_ref(),
            _ => None,
        };
        expr_ty(e).as_deref().and_then(|key| in_key(key, false))
            .or_else(|| targs?.iter().find_map(|ty| in_type(ty, false)))
            .or_else(|| match e {
                Expr::Call(x) => specialized.get(&x.name)?.iter().find_map(|ty| in_type(ty, false)),
                _ => None,
            })
    };
    fn in_clause(e: &Expr, check: &impl Fn(&Expr) -> Option<(String, u8)>) -> Option<(String, u8)> {
        check(e).or_else(|| crate::refine::kids(e).into_iter().find_map(|child| in_clause(child, check)))
    }

    let decls = prog.types.iter().filter_map(|d| {
        let ty = d.all_fields().into_iter().find_map(|f| in_key(&f.ty, true))?;
        let name = prog.explicit.as_ref().and_then(|meta| meta.tdisp.get(d.name())).map_or(d.name(), String::as_str);
        Some((d.line(), d.col(), name, ty))
    });
    let functions = prog.functions.iter().enumerate().filter_map(|(i, f)| {
        let ty = f.params.iter().find_map(|p| in_key(&p.ty, false))
            .or_else(|| in_key(&f.ret, false))
            .or_else(|| f.requires.iter().chain(&f.ensures).chain(&f.decreases).chain(&f.cost).find_map(|e| in_clause(e, &in_expr)))
            .or_else(|| {
                let mut found = None;
                walk_stmts(&f.body, &mut |node| {
                    if found.is_none() {
                        found = match node {
                            Node::Let(l) => in_key(&l.ty, false),
                            Node::Expr(e) => in_expr(e),
                            Node::ForMap(_) => None,
                        };
                    }
                });
                found
            })?;
        let name = prog.explicit.as_ref().map_or(f.name.as_str(), |meta| meta.fns[i].disp.as_str());
        Some((f.line, f.col, name, ty))
    });
    let (line, col, name, (ty, owned)) = decls.chain(functions).min_by_key(|(line, col, _, _)| (*line, *col))?;
    let detail = if owned >= 2 {
        "an owned payload combination that the llvm codegen layer does not support (Option of [f64] or Vec<f64>, or an owned Ok payload with an error that is not an integer, bool or value enum / struct)"
    } else if owned == 1 {
        "an owned String error Result that the llvm codegen layer supports only with a value Ok type (i64, bool, a value struct or enum, or an Option of one), outside records and other generic types"
    } else {
        "a Result with a non-i64 error type, which the llvm codegen layer does not support yet"
    };
    Some(crate::diagnostic::PruvError::new(
        "codegen", line, col, "unsupported_type",
        format!("{name} uses {ty}, {detail}"),
        "use the Rust backend",
    ))
}

/// `gen_llvm_concrete` with the G6 check mode; a diagnostic (G6 outside 13.1) is `GenError::Diag`.
pub fn gen_llvm_concrete_ex(
    prog: &Program,
    verified: bool,
    trust_callers: bool,
    budget: u64,
    target: AbiTarget,
    foreign_checks: &str,
) -> Result<(String, String), crate::codegen::GenError> {
    gen_llvm_with_specializations(prog, verified, trust_callers, budget, target, foreign_checks, &HashMap::new())
}

pub fn gen_llvm_with_specializations(
    prog: &Program,
    verified: bool,
    trust_callers: bool,
    budget: u64,
    target: AbiTarget,
    foreign_checks: &str,
    specialized: &HashMap<String, Vec<crate::gtype::GType>>,
) -> Result<(String, String), crate::codegen::GenError> {
    use crate::codegen::GenError;
    if !matches!(foreign_checks, "requires" | "all" | "off") {
        return Err(GenError::Msg("foreign_checks must be requires, all or off".to_string()));
    }
    if let Some(e) = crate::bindings::llvm_param_abi_error(prog, None) {
        return Err(GenError::Diag(e));
    }
    let native_views = llvm_program_copy(prog, false);
    let prog = native_views.as_ref().unwrap_or(prog);
    if let Some(e) = crate::bindings::tuple_host_error(prog, None) { return Err(GenError::Diag(e)); }
    // Built only when a host-facing function exists (the generator builds its own table later).
    let mut tt0 = None;
    // P9b-2: a method is never a host entry (R-6x-5), so its signature is not a host boundary
    let methods: std::collections::HashSet<&str> = prog.methods.iter().map(|m| m.func.as_str()).collect();
    for (i, f) in prog.functions.iter().enumerate() {
        let mark = prog.explicit.as_ref().and_then(|meta| meta.fns.get(i));
        let public = mark.is_some_and(|mark| mark.is_pub || mark.host_entry) && !methods.contains(f.name.as_str());
        // L-gaps 20: a module `pub` function (not a host entry) may pass `[T; N]` by value
        let host = f.foreign.is_some() || mark.is_some_and(|mark| mark.host_entry) || prog.explicit.is_none();
        // P12a: only a host entry or a foreign fn is a host boundary; a module `pub` function is internal
        // An owned Rust entry has no C layout even when a record also contains narrow fields.
        let owned_host = mark.is_some_and(|m| m.host_entry)
            && (std::iter::once(&f.ret).chain(f.params.iter().map(|p| &p.ty)).any(|t| { let tt = tt0.get_or_insert_with(|| crate::emit_common::make_type_table(prog)); sealed_record(tt, if t.starts_with("option<") { g_arg(t) } else { t }).is_some() || host_enum(tt,t).is_some() || host_tuple(tt,t).is_some() || enum_error_record(tt,t).is_some() || host_record_result(tt,t).is_some() })
                || entry_record_result(tt0.get_or_insert_with(|| crate::emit_common::make_type_table(prog)), f).is_some()
                || crate::gtype::key_is_collection(&f.ret) || f.params.iter().any(|p|
                crate::gtype::key_is_collection(&p.ty)
                    || p.mode_pos.is_some() && !crate::gtype::GType::from_key(&p.ty).is_array()));
        // GAPFIX-18: an owned host entry with an unsupported narrow position (e.g. `-> Option<E>` with an Option<u32>
        // payload) gets the same structured refusal instead of the bindings' internal error
        if public && f.foreign.is_none() && host && {
            let table = tt0.get_or_insert_with(|| crate::emit_common::make_type_table(prog));
            let extended = prog.g9.as_ref().is_some_and(|meta|
                std::iter::once(&f.ret).chain(f.params.iter().map(|p| &p.ty)).any(|ty| meta.extended.contains(ty)));
            crate::emit_common::has_llvm_unsupported_int_sig(f, table)
                || !owned_host && (extended || prog.raw_entries.as_deref() == Some("c")) && {
                    // GAPFIX-7b audit: a native record param's own narrow fields have a C layout; other params still count
                    let mut rest = f.clone();
                    rest.params.retain(|p| host_record_param(table, p).is_none());
                    crate::emit_common::has_int_sig(&rest, table, true)
                }
        } {
            return Err(GenError::Diag(crate::diagnostic::PruvError::new(
                "codegen", f.line, f.col, "small_int_unsupported",
                crate::emit_common::SMALL_INT_HOST_MESSAGE, "use the Rust backend",
            )));
        }
    }
    if let Some(e) = crate::bindings::owned_collection_abi_error(prog, None) {
        return Err(GenError::Diag(e));
    }
    if let Some((line, col)) = prog.contract_vec_slice {
        return Err(GenError::Diag(crate::diagnostic::PruvError::new(
            "codegen", line, col, "unsupported_type",
            "a borrowed vector slice argument needs the Rust backend", "use the Rust backend",
        )));
    }
    if let Some(e) = typed_result_llvm_error(prog, specialized) {
        return Err(GenError::Diag(e));
    }
    if let Some(e) = f64_llvm_error(prog) {
        return Err(GenError::Diag(e));
    }
    if let Some(e) = p19_llvm_error(prog) {
        return Err(GenError::Diag(e));
    }
    if let Some(e) = g6_llvm_error(prog) {
        return Err(GenError::Diag(e));
    }
    gen_llvm_body(prog, verified, trust_callers, budget, target, foreign_checks).map_err(decode_llvm_error)
}

fn decode_llvm_error(s: String) -> crate::codegen::GenError {
    use crate::codegen::GenError;
    if let Some(rest) = s.strip_prefix(E2_DIAG_TAG) {
        let mut parts = rest.splitn(3, ':');
        let line = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let col = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        return GenError::Diag(crate::diagnostic::PruvError::new(
            "codegen", line, col, "unsupported_type", parts.next().unwrap_or(""), "use the Rust backend",
        ));
    }
    match s.strip_prefix(G6_DIAG_TAG) {
        Some(rest) => {
            let mut it = rest.split(':');
            let line: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            let col: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            GenError::Diag(crate::diagnostic::PruvError::new(
                "codegen",
                line,
                col,
                "unsupported_type",
                G6_UNSUPPORTED_MSG,
                G6_UNSUPPORTED_FIX,
            ))
        }
        None => match s
            .strip_prefix(G9_DIAG_TAG)
            .map(|r| (r, "runtime requires"))
            .or_else(|| s.strip_prefix(G9_COST_DIAG_TAG).map(|r| (r, "kept cost clause")))
        {
            // G9 A3: FnGen.g9_unsupported (a contract operand the LLVM backend cannot evaluate); LG15 (G-LG12-5):
            // the message names the clause being evaluated
            Some((rest, clause)) => {
                let mut it = rest.splitn(3, ':');
                let line: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                let col: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                let what = it.next().unwrap_or("");
                GenError::Diag(crate::diagnostic::PruvError::new(
                    "codegen",
                    line,
                    col,
                    "unsupported_type",
                    &format!("{} is not supported in a {} by the llvm codegen layer yet", what, clause),
                    "compare tags with is_variant and fields with variant_field, or move the check into the body",
                ))
            }
            None => match s.strip_prefix(EQR_DIAG_TAG) {
                Some(rest) => {
                    let mut it = rest.splitn(3, ':');
                    let line: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                    let col: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                    let what = it.next().unwrap_or("");
                    GenError::Diag(crate::diagnostic::PruvError::new(
                        "codegen",
                        line,
                        col,
                        "unsupported_type",
                        &format!("eq_range is not supported by the llvm codegen layer for this {} yet", what),
                        "compare the elements in a loop, or use the Rust backend",
                    ))
                }
                None => match s.strip_prefix(CPR_DIAG_TAG) {
                    Some(rest) => {
                        let mut it = rest.splitn(4, ':');
                        let builtin = it.next().unwrap_or("");
                        let line: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                        let col: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                        let what = it.next().unwrap_or("");
                        GenError::Diag(crate::diagnostic::PruvError::new(
                            "codegen",
                            line,
                            col,
                            "unsupported_type",
                            &format!("{builtin} is not supported by the llvm codegen layer for this {} yet", what),
                            "copy the elements in a loop, or use the Rust backend",
                        ))
                    }
                    None => GenError::Msg(s),
                },
            },
        },
    }
}

/// LG-LLVM-9: codegen::lazy_elem_params (PERFRM4-E1) for the LLVM back end. A read `Vec<String>` parameter of a host
/// entry qualifies when every mention of it (requires, ensures, body) is `len(p)`, `vec_get(p, i)` (a str read), or the
/// whole `p` passed to a user function parameter that qualifies in turn. Then the `__typed` entry drops its per-element
/// 2^40 length scan and every function of the closure checks that bound at its `vec_get` reads instead (an element the
/// program never reads cannot change its result). The raw entry keeps its full descriptor / UTF-8 scan.
/// LGLLVM6-V1: a top-level `requires` conjunct `forall k in 0..len(q): ... len(q[k]) <= C ...` with C <= 2^40 (or `<`
/// C + 1). The checked entry evaluates it exactly (i128) before the body, so it carries the host's per-element 2^40 bound.
fn requires_bound_elems(f: &Function, q: &str) -> bool {
    fn conj<'e>(e: &'e Expr, out: &mut Vec<&'e Expr>) {
        match e {
            Expr::Binary(b) if b.op == "&&" => { conj(&b.left, out); conj(&b.right, out); }
            _ => out.push(e),
        }
    }
    let lit = |e: &Expr| match e { Expr::IntLit(l) => l.value.parse::<i128>().ok(), _ => None };
    let is_q = |e: &Expr| matches!(e, Expr::Var(v) if v.name == q);
    let len_of = |e: &Expr, k: &str| matches!(e, Expr::Call(c) if c.name == "len" && c.args.len() == 1
        && matches!(&c.args[0], Expr::Index(x) if is_q(&x.array) && matches!(&*x.index, Expr::Var(v) if v.name == k)));
    let mut top = Vec::new();
    for r in &f.requires {
        conj(r, &mut top);
    }
    // the range may be `len(r)` of any `r` a top-level `len(a) == len(b)` chain ties to `q`
    let len_var = |e: &Expr| match e {
        Expr::Call(c) if c.name == "len" && c.args.len() == 1 => match &c.args[0] { Expr::Var(v) => Some(v.name.clone()), _ => None },
        _ => None,
    };
    let mut same: Vec<String> = vec![q.to_string()];
    loop {
        let before = same.len();
        for e in &top {
            if let Expr::Binary(b) = e {
                if let (true, Some(l), Some(r)) = (b.op == "==", len_var(&b.left), len_var(&b.right)) {
                    if same.contains(&l) && !same.contains(&r) { same.push(r); } else if same.contains(&r) && !same.contains(&l) { same.push(l); }
                }
            }
        }
        if same.len() == before { break; }
    }
    top.iter().any(|e| match e {
        Expr::Quant(x) if x.kind == "forall" && lit(&x.lo) == Some(0) && len_var(&x.hi).is_some_and(|r| same.contains(&r)) => {
            let mut inner = Vec::new();
            conj(&x.body, &mut inner);
            inner.iter().any(|b| matches!(b, Expr::Binary(b) if len_of(&b.left, &x.var)
                && lit(&b.right).is_some_and(|c| if b.op == "<=" { c <= 1i128 << 40 } else { b.op == "<" && c <= (1i128 << 40) + 1 })))
        }
        _ => false,
    })
}

/// GAPFIX-23 (design H, first part): the read `Vec<record>` parameters of verified host entries that the Rust binding
/// passes as a host view: a `{data, len, len}` descriptor over the hand `&Vec<T>`'s own buffer (host layout, never
/// read by the LLVM body directly). A parameter qualifies when its contracts mention it only as `len(p)` and its body
/// only as `len(p)` or `vec_get(p, i)`: the length is the host length (proofs and bound checks read the same value) and
/// each `vec_get` fills a mirror element view through the binding's `pruv_hl_<f>_<p>` shim (its touched parts only;
/// LTO inlines it). Any other mention keeps the mirror array path. The raw C entry keeps the mirror ABI.
pub(crate) fn host_view_params(prog: &Program, tt: &TypeTable, verified: bool) -> HashSet<(String, String)> {
    use crate::foreign_shim::{walk_expr, Node};
    let mut out = HashSet::new();
    let Some(x) = &prog.explicit else { return out };
    if !verified { return out; }
    let fns: HashMap<&str, &Function> = prog.functions.iter().map(|f| (f.name.as_str(), f)).collect();
    let plain = |f: &Function, q: &str, ty: &str| -> bool {
        f.foreign.is_none() && !f.trusted() && !crate::emit_common::is_spec_fn(&f.name)
            && f.params.iter().any(|p| p.name == q && p.ty == ty && !p.take && p.mode_pos.is_none() && !p.by_ref)
    };
    // the callee parameters `q` is passed to whole, or None when some mention does not qualify
    let local = |f: &Function, q: &str, ty: &str| -> Option<Vec<(String, String)>> {
        let whole = |a: &Expr| matches!(a, Expr::Var(v) if v.name == q);
        let (mut total, mut ok, mut bad) = (0usize, 0usize, false);
        let mut edges = Vec::new();
        let contract = std::cell::Cell::new(true);
        let mut visit = |n: Node<'_>| match n {
            // A projected host element occupies a reusable scratch slot. Retained
            // references require a stable native buffer throughout the sort.
            Node::Expr(Expr::Call(c)) if c.name == "vec_push" && matches!(c.args.first(), Some(Expr::InoutArg(_)))
                && matches!(c.args.get(1), Some(Expr::Call(get)) if get.name == "vec_get"
                    && get.args.first().is_some_and(whole) && get.ty.as_deref().is_some_and(crate::typeinfo::is_user_type)) => bad = true,
            Node::Let(l) if l.name == q => bad = true,
            Node::Expr(Expr::Var(v)) if v.name == q => total += 1,
            Node::Expr(Expr::Move(v)) if v.name == q => bad = true,
            Node::Expr(Expr::Call(c)) if c.args.iter().any(whole) => {
                if !fns.contains_key(c.name.as_str()) {
                    if c.args.first().is_some_and(whole) && (c.name == "len" && c.args.len() == 1
                        || !contract.get() && c.name == "vec_get" && c.args.len() == 2 && !whole(&c.args[1])) {
                        ok += 1;
                    }
                    return;
                }
                if contract.get() { return; }
                let h = fns[c.name.as_str()];
                for (k, a) in c.args.iter().enumerate() {
                    if !whole(a) { continue; }
                    match h.params.get(k) {
                        Some(hp) if plain(h, &hp.name, ty) => { ok += 1; edges.push((h.name.clone(), hp.name.clone())); }
                        _ => bad = true,
                    }
                }
            }
            _ => {}
        };
        // GAPFIX-27: only executed code counts. `requires` runs in the checked `__pruv_entry` (it may say `len(p)`
        // only); `ensures`, loop invariants / decreases and `assert`s are erased in verified output, so they may read
        // elements (`p[j].kind`) without the binding building them.
        for e in &f.requires {
            walk_expr(e, &mut visit);
        }
        contract.set(false);
        walk_exec_stmts(&f.body, &mut visit);
        (!bad && ok == total).then_some(edges)
    };
    for (f, mk) in prog.functions.iter().zip(&x.fns) {
        // LG7-9 (R-6g-14a): an inout buffer entry keeps its `__typed` symbol (no host-view twin)
        if !mk.host_entry || f.params.iter().any(|p| mixed_vec_string(tt, f, p) || host_inout_buffer(p)) { continue; }
        for p in &f.params {
            // GAPFIX-34 (LMAPGF31-G1): a read `Option<Vec<R>>` the body only matches on, its `Some` binder used only as
            // `len(v)` / `vec_get(v, i)`: the binding passes `Some` of the hand buffer and the binder reads elements
            // through the same shim as a `Vec<R>` host view
            if plain(f, &p.name, &p.ty) && hv_option_root(tt, &p.ty).is_some() && hv_option_binder(f, &p.name).is_some() {
                out.insert((f.name.clone(), p.name.clone()));
                continue;
            }
            // GAPFIX-34 (LMAPGF31-G2): a read `Vec<E>` of value enums too (each `vec_get` views element i with `view_<E>`)
            if !plain(f, &p.name, &p.ty) || host_vec_struct_any(tt, &p.ty).is_none() && host_vec_enum(tt, &p.ty).is_none()
                || !host_descriptor(tt, &p.ty) {
                continue;
            }
            let mut closure: Vec<(String, String)> = vec![(f.name.clone(), p.name.clone())];
            let mut i = 0;
            let mut fine = true;
            while i < closure.len() {
                let (g, q) = closure[i].clone();
                i += 1;
                match local(fns[g.as_str()], &q, &p.ty) {
                    Some(edges) => for e in edges { if !closure.contains(&e) { closure.push(e); } },
                    None => { fine = false; break; }
                }
            }
            if fine { out.insert((f.name.clone(), p.name.clone())); }
        }
    }
    out
}

/// GAPFIX-34 (LMAPGF31-G1): the element record of a read `Option<Vec<R>>` entry param that may cross as a host view
pub(crate) fn hv_option_root<'a>(tt: &TypeTable, ty: &'a str) -> Option<&'a str> {
    opt_vec_elem_option(tt, ty).filter(|_| host_option_payload(ty).is_some_and(|t| host_vec_struct_any(tt, t).is_some()))
}

/// GAPFIX-34: for an `Option<Vec<R>>` host-view root `q` of `f`, the name of its `Some` binder (empty when no arm binds
/// it), or None when `q` is not only the scrutinee of one statement-level `match` (no contract or other mention) whose
/// binder, declared once, is used only as `len(v)` / `vec_get(v, i)`.
pub(crate) fn hv_option_binder(f: &Function, q: &str) -> Option<String> {
    use crate::foreign_shim::{walk_expr, Node};
    let mut in_contract = 0usize;
    for e in &f.requires { walk_expr(e, &mut |n| match n {
        Node::Expr(Expr::Var(v)) if v.name == q => in_contract += 1,
        Node::Expr(Expr::Move(v)) if v.name == q => in_contract += 1,
        _ => {}
    }); }
    let mut matches = Vec::new();
    exec_matches(&f.body, &mut matches);
    let on_q: Vec<_> = matches.iter().filter(|m| matches!(&m.scrutinee, Expr::Var(v) if v.name == q)).collect();
    // (a read param's match is a borrow match, R-6e-31h: the binder views the payload and nothing moves)
    if in_contract != 0 || on_q.len() != 1 { return None; }
    let mut binder = String::new();
    for arm in &on_q[0].arms {
        if arm.pats.iter().any(|p| p.is_some()) { return None; }
        if arm.ctor == "Some" { if let Some(b) = arm.binders.first().filter(|b| b.as_str() != "_") { binder = b.clone(); } }
    }
    let mut decls = f.params.iter().filter(|p| p.name == binder).count();
    for m in &matches { for arm in &m.arms { decls += arm.binders.iter().filter(|b| **b == binder).count(); } }
    let (mut q_uses, mut b_uses, mut b_ok, mut bad) = (0usize, 0usize, 0usize, false);
    let is_b = |e: &Expr| matches!(e, Expr::Var(v) if v.name == binder);
    walk_exec_stmts(&f.body, &mut |n| match n {
        Node::Let(l) => if l.name == binder || l.name == q { decls += 1; bad |= l.name == q; },
        Node::Expr(Expr::Call(c)) if crate::ast::ValueMatch::matches(c) => {
            for arm in crate::ast::ValueMatch::arms(c) {
                decls += arm.binders.iter().filter(|b| **b == binder).count();
                bad |= arm.binders.iter().any(|b| b == q);
            }
        }
        Node::Expr(Expr::Var(v)) if v.name == q => q_uses += 1,
        Node::Expr(Expr::Move(v)) if v.name == q || v.name == binder => bad = true,
        Node::Expr(Expr::Var(v)) if !binder.is_empty() && v.name == binder => b_uses += 1,
        Node::Expr(Expr::Call(c)) if !binder.is_empty() && c.args.first().is_some_and(is_b)
            && (c.name == "len" && c.args.len() == 1 || c.name == "vec_get" && c.args.len() == 2 && !is_b(&c.args[1])) => b_ok += 1,
        _ => {}
    });
    (!bad && q_uses == 1 && b_uses == b_ok && (binder.is_empty() || decls == 1)).then_some(binder)
}

/// GAPFIX-27: `foreign_shim::walk_stmts` without the parts verified output erases (loop invariants and decreases,
/// `assert`s): the statements and expressions that run.
fn walk_exec_stmts(stmts: &[Stmt], f: &mut dyn FnMut(crate::foreign_shim::Node<'_>)) {
    use crate::foreign_shim::{walk_expr, Node};
    for s in stmts {
        match s {
            Stmt::Let(l) => { f(Node::Let(l)); walk_expr(&l.value, f); }
            Stmt::Assign(a) => walk_expr(&a.value, f),
            Stmt::IndexAssign(a) => { walk_expr(&a.index, f); walk_expr(&a.value, f); }
            Stmt::If(i) => { walk_expr(&i.cond, f); walk_exec_stmts(&i.then, f); walk_exec_stmts(&i.els, f); }
            Stmt::While(w) => { walk_expr(&w.cond, f); walk_exec_stmts(&w.body, f); }
            Stmt::ForMap(w) => { f(Node::ForMap(w)); walk_expr(&w.place, f); walk_exec_stmts(&w.body, f); }
            Stmt::Break(_) | Stmt::Continue(_) | Stmt::Assert(_) => {}
            Stmt::Return(r) => if let Some(v) = &r.value { walk_expr(v, f); },
            Stmt::Par(x) => for c in &x.calls { walk_expr(c, f); },
            Stmt::ExprStmt(x) => walk_expr(&x.expr, f),
            Stmt::FieldAssign(x) => walk_expr(&x.value, f),
            Stmt::Match(m) => { walk_expr(&m.scrutinee, f); for arm in &m.arms { walk_exec_stmts(&arm.body, f); } }
        }
    }
}

/// GAPFIX-31: a `Vec<R2>` (R2 a host element record) inside a host-view element R that the binding's shim passes as the
/// hand buffer itself (`{data, len, len}`, host layout) instead of a per-call mirror array: field `field` of R when
/// `variant` is None, else payload `at` of variant `variant` of the enum in that field. The body reads it only through
/// `len` and `vec_get`, each `vec_get` filling a mirror view of one element through the nested shim (host_view_nested_shim).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HvNested { pub field: String, pub variant: Option<String>, pub at: usize, pub elem: String }

/// GAPFIX-31: the nested vectors of each host-view root (host_view_params) that cross as host buffers. A candidate (see
/// HvNested) qualifies when, in every function the root reaches whole (the host_view_params closure), each `vec_get` of
/// the root is the value of a `let` whose name is used only through field reads, the candidate field only as a `match`
/// scrutinee (or `is_variant` operand) whose arm binder for the payload is used only as `len(t)` / `vec_get(t, i)`
/// (form with a variant), or only as `len(x.f)` / `vec_get(x.f, i)` (plain field). Names must be declared once.
pub(crate) fn host_view_nested(prog: &Program, tt: &TypeTable, roots: &HashSet<(String, String)>) -> HashMap<(String, String), Vec<HvNested>> {
    let fns: HashMap<String, &Function> = prog.functions.iter().map(|f| (f.name.clone(), f)).collect();
    let mut out = HashMap::new();
    for (rf, rp) in roots {
        let Some(f) = fns.get(rf.as_str()) else { continue };
        let Some(p) = f.params.iter().find(|p| &p.name == rp) else { continue };
        // GAPFIX-34 audit #3: an `Option<Vec<R>>` root is read through its `Some` binder (hv_option_binder), which is
        // the name the body's element reads use; it is never passed on, so its closure is the function alone
        let (elem, q0) = if let Some(e) = native_vec_elem(&p.ty) { (e, rp.clone()) } else if let Some(e) = hv_option_root(tt, &p.ty) {
            let Some(b) = hv_option_binder(f, rp).filter(|b| !b.is_empty()) else { continue };
            (e, b)
        } else { continue };
        let Some(TypeDecl::Struct(s)) = tt.decl(elem) else { continue };
        let mut cands = Vec::new();
        // GAPFIX-34 (LMAPGF31-G2): a vector of value enums too (`Option<Vec<State>>`); its nested shim views element i
        // with `view_<E>` as a record element's does field by field
        let nested_vec = |t: &str| host_vec_struct_any(tt, t).is_some() || host_vec_enum(tt, t).is_some();
        for fd in &s.fields {
            if nested_vec(&fd.ty) {
                cands.push(HvNested { field: fd.name.clone(), variant: None, at: 0, elem: native_vec_elem(&fd.ty).unwrap_or_default().to_string() });
            } else if let Some(pl) = host_option_payload(&fd.ty).filter(|pl| nested_vec(pl)) {
                cands.push(HvNested { field: fd.name.clone(), variant: Some("Some".into()), at: 0, elem: native_vec_elem(pl).unwrap_or_default().to_string() });
            } else if let Some(e) = host_field_enum(tt, &fd.ty) {
                for v in &e.variants {
                    for (at, vf) in v.fields.iter().enumerate() {
                        if nested_vec(&vf.ty) {
                            cands.push(HvNested { field: fd.name.clone(), variant: Some(v.name.clone()), at, elem: native_vec_elem(&vf.ty).unwrap_or_default().to_string() });
                        }
                    }
                }
            }
        }
        if cands.is_empty() { continue; }
        // the closure of (function, parameter) pairs the root reaches whole (host_view_params checked each edge)
        let mut closure: Vec<(String, String)> = vec![(rf.clone(), q0)];
        let mut i = 0;
        while i < closure.len() {
            let (g, q) = closure[i].clone();
            i += 1;
            let Some(gf) = fns.get(g.as_str()) else { continue };
            let mut edges = Vec::new();
            walk_exec_stmts(&gf.body, &mut |n| if let crate::foreign_shim::Node::Expr(Expr::Call(c)) = n {
                if let Some(h) = fns.get(c.name.as_str()) {
                    for (k, a) in c.args.iter().enumerate() {
                        if matches!(a, Expr::Var(v) if v.name == q) {
                            if let Some(hp) = h.params.get(k) { edges.push((h.name.clone(), hp.name.clone())); }
                        }
                    }
                }
            });
            for e in edges { if !closure.contains(&e) { closure.push(e); } }
        }
        let keep: Vec<HvNested> = cands.into_iter().filter(|c| closure.iter().all(|(g, q)| fns.get(g.as_str())
            .is_some_and(|gf| hv_nested_names(gf, q, std::slice::from_ref(c), &fns).is_some()))).collect();
        if !keep.is_empty() { out.insert((rf.clone(), rp.clone()), keep); }
    }
    out
}

/// GAPFIX-31: the statement-level `match`es of the code that runs (walk_exec_stmts order).
fn exec_matches<'a>(stmts: &'a [Stmt], out: &mut Vec<&'a crate::ast::Match>) {
    for s in stmts {
        match s {
            Stmt::If(i) => { exec_matches(&i.then, out); exec_matches(&i.els, out); }
            Stmt::While(w) => exec_matches(&w.body, out),
            Stmt::ForMap(w) => exec_matches(&w.body, out),
            Stmt::Match(m) => { out.push(m); for arm in &m.arms { exec_matches(&arm.body, out); } }
            _ => {}
        }
    }
}

/// GAPFIX-31: for host-view parameter `q` of `f` and the nested vectors `paths` (host_view_nested), the arm binders
/// (name -> path index) and element field reads ((element name, field) -> path index) the body reads through the nested
/// shims, or None when some use does not qualify (see host_view_nested).
#[allow(clippy::type_complexity)]
fn hv_nested_names(f: &Function, q: &str, paths: &[HvNested], funcs: &HashMap<String, &Function>) -> Option<(HashMap<String, usize>, HashMap<(String, String), usize>)> {
    use crate::foreign_shim::Node;
    let is_q = |e: &Expr| matches!(e, Expr::Var(v) if v.name == q);
    // element names: every `vec_get(q, i)` is a `let` value
    let (mut gets, mut elems) = (0usize, Vec::<String>::new());
    let mut decls: HashMap<String, usize> = HashMap::new();
    for p in &f.params { *decls.entry(p.name.clone()).or_default() += 1; }
    let mut matches = Vec::new();
    exec_matches(&f.body, &mut matches);
    for m in &matches {
        for arm in &m.arms {
            for b in &arm.binders { *decls.entry(b.clone()).or_default() += 1; }
        }
    }
    walk_exec_stmts(&f.body, &mut |n| match n {
        Node::Let(l) => {
            *decls.entry(l.name.clone()).or_default() += 1;
            // a `ref` binding only: a copied element would clone the mirror (and its host-layout nested buffer)
            if (l.borrowed || l.ty.starts_with("@ref<")) && !l.mutable && matches!(&l.value, Expr::Call(c) if c.name == "vec_get" && c.args.len() == 2 && is_q(&c.args[0])) { elems.push(l.name.clone()); }
        }
        Node::Expr(Expr::Call(c)) if c.name == "vec_get" && c.args.first().is_some_and(is_q) => gets += 1,
        _ => {}
    });
    if gets != elems.len() || elems.iter().any(|x| decls.get(x) != Some(&1)) { return None; }
    if elems.is_empty() { return Some(Default::default()); }
    let field_of = |e: &Expr| -> Option<(String, String)> { match e {
        Expr::FieldAccess(fa) => match fa.base.as_ref() { Expr::Var(v) if elems.contains(&v.name) => Some((v.name.clone(), fa.field.clone())), _ => None },
        _ => None,
    } };
    let path_of = |field: &str| paths.iter().position(|p| p.field == field);
    // arm binders of the variant paths, and the allowed sites (by address) of a path field
    let mut binders: HashMap<String, usize> = HashMap::new();
    let mut ok_sites: HashSet<*const Expr> = HashSet::new();
    for m in &matches {
        let Some((_, field)) = field_of(&m.scrutinee) else { continue };
        for (k, path) in paths.iter().enumerate().filter(|(_, path)| path.field == field) {
            let Some(variant) = &path.variant else { continue };
            ok_sites.insert(&m.scrutinee as *const Expr);
            for arm in &m.arms {
                if &arm.ctor != variant { continue; }
                if arm.pats.iter().any(|p| p.is_some()) { return None; }
                if let Some(b) = arm.binders.get(path.at).filter(|b| !b.is_empty() && b.as_str() != "_") {
                    binders.insert(b.clone(), k);
                }
            }
        }
    }
    // A borrowed value match uses the same payload representation as a statement match.
    // Count all value-arm declarations before associating a name with one nested shim.
    let mut invalid = false;
    walk_exec_stmts(&f.body, &mut |n| {
        let Node::Expr(Expr::Call(c)) = n else { return };
        if !crate::ast::ValueMatch::matches(c) { return; }
        let path = c.args.first().and_then(field_of).and_then(|(_, field)| path_of(&field));
        for arm in crate::ast::ValueMatch::arms(c) {
            for name in &arm.binders { *decls.entry(name.clone()).or_default() += 1; }
            let Some(k) = path else { continue };
            if !crate::ast::ValueMatch::is_view(c) || paths[k].variant.as_deref() != Some("Some") { continue; }
            if arm.pats.iter().any(Option::is_some) { invalid = true; }
            ok_sites.insert(&c.args[0] as *const Expr);
            if arm.ctor == "Some" {
                if let Some(b) = arm.binders.first().filter(|b| !b.is_empty() && b.as_str() != "_") {
                    binders.insert(b.clone(), k);
                }
            }
        }
    });
    if invalid || binders.keys().chain(elems.iter()).any(|b| decls.get(b) != Some(&1)) { return None; }
    let mut fields: HashMap<(String, String), usize> = HashMap::new();
    let (mut bad, mut elem_vars, mut elem_fields, mut binder_vars, mut binder_ok) = (false, 0usize, 0usize, 0usize, 0usize);
    walk_exec_stmts(&f.body, &mut |n| {
        let Node::Expr(e) = n else { return };
        match e {
            Expr::Var(v) if elems.contains(&v.name) => elem_vars += 1,
            Expr::Var(v) if binders.contains_key(&v.name) => binder_vars += 1,
            Expr::Move(v) if elems.contains(&v.name) || binders.contains_key(&v.name) => bad = true,
            Expr::IsVariant(iv) => if field_of(&iv.value).is_some() { ok_sites.insert(iv.value.as_ref() as *const Expr); },
            Expr::Call(c) if matches!(c.name.as_str(), "len" | "vec_get") && c.args.len() == if c.name == "len" { 1 } else { 2 } => {
                match &c.args[0] {
                    Expr::Var(v) if binders.contains_key(&v.name) => binder_ok += 1,
                    a => if let Some((x, field)) = field_of(a) {
                        if let Some(k) = path_of(&field).filter(|k| paths[*k].variant.is_none()) {
                            ok_sites.insert(a as *const Expr);
                            fields.insert((x, field), k);
                        }
                    },
                }
            }
            Expr::Call(c) => {
                for (pos, a) in c.args.iter().enumerate() {
                    let Expr::Var(v) = a else { continue };
                    if let Some(path) = binders.get(&v.name) {
                        if funcs.get(&c.name).is_some_and(|h| nested_reader(h, pos, &paths[*path].elem, funcs)) {
                            binder_ok += 1;
                        }
                    }
                }
            }
            _ => {}
        }
        if let Some((_, field)) = field_of(e) {
            elem_fields += 1;
            if path_of(&field).is_some() && !ok_sites.contains(&(e as *const Expr)) { bad = true; }
        }
    });
    // every element mention is a field read, every binder mention a `len` / `vec_get` operand
    (!bad && elem_vars == elem_fields && binder_vars == binder_ok).then_some((binders, fields))
}

/// Only specialize leaf readers. The ordinary callee ABI still takes a borrowed descriptor;
/// the specialized body uses the caller's nested shim at each element read.
fn nested_reader(f: &Function, pos: usize, elem: &str, funcs: &HashMap<String, &Function>) -> bool {
    let Some(p) = f.params.get(pos) else { return false };
    if f.foreign.is_some() || p.take || p.by_ref || p.mode_pos.is_some() || p.refine.is_some()
        || native_vec_elem(&p.ty) != Some(elem) || !matches!(f.ret.as_str(), "i64" | "usize" | "bool")
        || f.cost.is_some() || f.has_places() { return false; }
    fn plain(stmts: &[Stmt], q: &str) -> bool {
        stmts.iter().all(|s| match s {
            Stmt::Let(l) => l.name != q,
            Stmt::Assign(a) => a.name != q,
            Stmt::If(i) => plain(&i.then, q) && plain(&i.els, q),
            Stmt::While(w) => plain(&w.body, q),
            Stmt::Return(_) | Stmt::Assert(_) | Stmt::Continue(_) | Stmt::Break(_) => true,
            _ => false,
        })
    }
    if !plain(&f.body, &p.name) { return false; }
    use crate::foreign_shim::Node;
    let (mut uses, mut reads, mut bad) = (0, 0, false);
    walk_exec_stmts(&f.body, &mut |n| match n {
        Node::Expr(Expr::Var(v)) if v.name == p.name => uses += 1,
        Node::Expr(Expr::Move(v)) if v.name == p.name => bad = true,
        Node::Expr(Expr::Call(c)) if crate::ast::ValueMatch::matches(c) => bad = true,
        Node::Expr(Expr::Call(c)) if !funcs.contains_key(&c.name) && matches!(c.name.as_str(), "len" | "vec_get")
            && matches!(c.args.first(), Some(Expr::Var(v)) if v.name == p.name) => reads += 1,
        _ => {}
    });
    !bad && uses == reads
}

/// GAPFIX-31: the shim symbol of nested vector `k` (host_view_nested order) of host-view root (`f`, `p`).
pub(crate) fn host_view_nested_shim(sym_pre: &str, f: &str, p: &str, k: usize) -> String {
    format!("{}_n{k}", host_view_shim(sym_pre, f, p))
}

/// GAPFIX-23: the `define` block of `def` (`@name(`) in `text`, as (start, end) byte offsets.
fn def_span(text: &str, def: &str) -> R<(usize, usize)> {
    let at = text.match_indices(def).map(|(i, _)| i).find(|&i| text[..i].rsplit('\n').next().is_some_and(|l| l.starts_with("define ")))
        .ok_or_else(|| format!("internal: no definition of {def}"))?;
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at..].find("\n}").map(|i| at + i + 2).ok_or_else(|| format!("internal: unterminated {def}"))?;
    Ok((start, end))
}

/// GAPFIX-23: `text` without the definition of `def`.
fn drop_def(text: &str, def: &str) -> R<String> {
    let (start, end) = def_span(text, def)?;
    Ok(format!("{}{}", &text[..start], text[end..].strip_prefix('\n').unwrap_or(&text[end..])))
}

/// GAPFIX-26 (GAPFIX24-P1): the check mask of each host-view `vec_get` site of `f` (`hv`: its host-view parameters).
/// Bit j asks the shim to check the 2^40 bound of the element's direct buffer field j (bindings hv_hoist_checks; fields
/// from 63 on and nested buffers are always checked). A site `vec_get(q, i).g` reads only field g: its mask is bit g, or 0
/// when g has a bit and that projection is a direct operand of the builtin `string_eq` (R-6f-9a: equality does not depend on the bound;
/// LLVM compares the lengths, then memcmp, with no arithmetic on them). Any other site is not listed (all ones).
fn hv_site_masks(f: &Function, hv: &HashMap<String, (String, String)>, tt: &TypeTable, funcs: &HashMap<String, &Function>) -> HashMap<*const Call, u64> {
    use crate::foreign_shim::{walk_stmts, Node};
    let site = |e: &Expr| -> Option<(*const Call, u64)> {
        let Expr::FieldAccess(fa) = e else { return None };
        let Expr::Call(c) = &*fa.base else { return None };
        if c.name != "vec_get" || funcs.contains_key("vec_get") || !matches!(c.args.first(), Some(Expr::Var(v)) if hv.contains_key(&v.name)) {
            return None;
        }
        let bit = c.ty.as_deref().and_then(|t| tt.field_index(t, &fa.field, None)).filter(|j| *j < 63).map_or(u64::MAX, |j| 1u64 << j);
        Some((c as *const Call, bit))
    };
    let (mut masks, mut eq) = (HashMap::new(), HashSet::new());
    walk_stmts(&f.body, &mut |n: Node<'_>| {
        let Node::Expr(e) = n else { return };
        if let Some((c, bit)) = site(e) {
            masks.insert(c, bit);
        }
        if let Expr::Call(c) = e {
            if c.name == "string_eq" && !funcs.contains_key("string_eq") {
                // only a field with its own bit: a site that checks all (field 63 on, unknown) keeps all ones
                eq.extend(c.args.iter().filter_map(|a| site(a)).filter(|(_, b)| *b != u64::MAX).map(|(c, _)| c));
            }
        }
    });
    for c in eq {
        masks.insert(c, 0);
    }
    // GAPFIX-28 (GAPFIX27-R3): a site bound whole by a `let x = vec_get(q, i)` asks for the fields executed code reads
    // through `x` (hv_bound_fields), not all ones
    let mut bound = Vec::new();
    walk_stmts(&f.body, &mut |n: Node<'_>| {
        let Node::Let(l) = n else { return };
        if let Expr::Call(c) = &l.value {
            if c.name == "vec_get" && !funcs.contains_key("vec_get") && matches!(c.args.first(), Some(Expr::Var(v)) if hv.contains_key(&v.name)) {
                if let Some(ty) = c.ty.as_deref() {
                    bound.push((c as *const Call, l.name.clone(), ty.to_string()));
                }
            }
        }
    });
    for (c, x, ty) in bound {
        if let Some(m) = hv_bound_fields(f, &x, &ty, true, tt, funcs, 0) {
            masks.insert(c, m);
        }
    }
    masks
}

/// GAPFIX-28: whether the local `y` of `f` is bound once, never assigned, and every executed mention is a direct operand
/// of the builtin `string_eq` (R-6f-9a: equality does not depend on the 2^40 bound).
fn hv_eq_only(f: &Function, y: &str, funcs: &HashMap<String, &Function>) -> bool {
    use crate::foreign_shim::Node;
    if funcs.contains_key("string_eq") { return false; }
    let (mut lets, mut total, mut ok, mut bad) = (0usize, 0usize, 0usize, false);
    walk_exec_stmts(&f.body, &mut |n: Node<'_>| match n {
        Node::Let(l) if l.name == y => lets += 1,
        Node::Expr(Expr::Var(v)) if v.name == y => total += 1,
        Node::Expr(Expr::Move(v)) if v.name == y => bad = true,
        Node::Expr(Expr::Call(c)) if c.name == "string_eq" => ok += c.args.iter().filter(|a| matches!(a, Expr::Var(v) if v.name == y)).count(),
        _ => {}
    });
    fn assigns(stmts: &[Stmt], y: &str) -> bool {
        stmts.iter().any(|s| match s {
            Stmt::Assign(a) => a.name == y,
            Stmt::If(i) => assigns(&i.then, y) || assigns(&i.els, y),
            Stmt::While(w) => assigns(&w.body, y),
            Stmt::ForMap(w) => assigns(&w.body, y),
            Stmt::Match(m) => m.arms.iter().any(|a| assigns(&a.body, y)),
            _ => false,
        })
    }
    !bad && lets == 1 && total == ok && !assigns(&f.body, y) && f.params.iter().all(|p| p.name != y)
}

/// GAPFIX-28 (GAPFIX27-R3): the check mask (hv_site_masks bits) of the record value `x` of type `ty` in `f` (`local`: a
/// `let` bound once in `f`; else a parameter of `f`): bit j when executed code reads field j through `x` other than as a
/// direct `string_eq` operand (R-6f-9a), the bits a plain read parameter of a Pruv function needs when `x` is passed
/// to it whole. None (check all) when some executed mention is anything else, `x` is assigned or bound twice, a field
/// has no bit, or the call chain is deeper than 8.
fn hv_bound_fields(f: &Function, x: &str, ty: &str, local: bool, tt: &TypeTable, funcs: &HashMap<String, &Function>, depth: usize) -> Option<u64> {
    use crate::foreign_shim::{walk_expr, Node};
    fn assigns(stmts: &[Stmt], x: &str) -> bool {
        stmts.iter().any(|s| match s {
            Stmt::Assign(a) => a.name == x,
            Stmt::IndexAssign(a) => a.name == x,
            Stmt::FieldAssign(_) => true,
            Stmt::If(i) => assigns(&i.then, x) || assigns(&i.els, x),
            Stmt::While(w) => assigns(&w.body, x),
            Stmt::ForMap(w) => assigns(&w.body, x),
            Stmt::Match(m) => m.arms.iter().any(|a| assigns(&a.body, x)),
            _ => false,
        })
    }
    if depth > 8 || assigns(&f.body, x) { return None; }
    let is_x = |e: &Expr| matches!(e, Expr::Var(v) if v.name == x);
    let proj = |e: &Expr| matches!(e, Expr::FieldAccess(fa) if is_x(&fa.base));
    let (mut total, mut ok, mut lets, mut bad, mut mask) = (0usize, 0usize, 0usize, false, 0u64);
    let (mut eq, mut calls) = (HashSet::new(), Vec::new());
    // `let y = x.g` where `y` is only ever a direct `string_eq` operand reads field g as equality too
    let mut eq_lets = HashSet::new();
    walk_exec_stmts(&f.body, &mut |n: Node<'_>| {
        if let Node::Let(l) = n {
            if proj(&l.value) && hv_eq_only(f, &l.name, funcs) { eq_lets.insert(&l.value as *const Expr); }
        }
    });
    let mut visit = |n: Node<'_>| match n {
        Node::Let(l) if l.name == x => lets += 1,
        Node::Expr(e) => match e {
            Expr::Var(v) if v.name == x => total += 1,
            Expr::Move(v) if v.name == x => bad = true,
            Expr::FieldAccess(fa) if is_x(&fa.base) => {
                ok += 1;
                match tt.field_index(ty, &fa.field, None).filter(|j| *j < 63) {
                    Some(j) if !eq.contains(&(e as *const Expr)) && !eq_lets.contains(&(e as *const Expr)) => mask |= 1u64 << j,
                    Some(_) => {}
                    None => bad = true,
                }
            }
            Expr::Call(c) => {
                // operands are visited after their call: mark the direct `string_eq` projections first
                if c.name == "string_eq" && !funcs.contains_key("string_eq") {
                    eq.extend(c.args.iter().filter(|a| proj(a)).map(|a| a as *const Expr));
                }
                for (k, a) in c.args.iter().enumerate().filter(|(_, a)| is_x(a)) {
                    match funcs.get(&c.name).and_then(|h| h.params.get(k).map(|hp| (*h, hp))) {
                        Some((h, hp)) if h.foreign.is_none() && !h.trusted() && !hp.take && hp.mode_pos.is_none() && hp.ty == ty => {
                            ok += 1;
                            calls.push((h, hp.name.clone()));
                        }
                        _ => bad = true,
                    }
                }
            }
            _ => {}
        },
        _ => {}
    };
    // `requires` too (as host_view_params: a checked entry runs it), so a read there also asks for its bound
    for e in &f.requires {
        walk_expr(e, &mut visit);
    }
    walk_exec_stmts(&f.body, &mut visit);
    if bad || ok != total || lets != usize::from(local) { return None; }
    for (h, q) in calls {
        mask |= hv_bound_fields(h, &q, ty, false, tt, funcs, depth + 1)?;
    }
    Some(mask)
}

/// GAPFIX-23: a copy of the definition of `def` named `to_def`, with trailing `ptr %hv.t, ptr %hv.k` parameters (the
/// binding's shim table and the call's view keep, GAPFIX-24), whose calls of `callee` call `to` with both appended.
fn hv_clone(text: &str, def: &str, to_def: &str, callee: &str, to: &str) -> R<String> {
    let (start, end) = def_span(text, def)?;
    let block = &text[start..end];
    let (head, rest) = block.split_once('\n').ok_or_else(|| "internal: empty definition".to_string())?;
    let close = head.rfind(')').ok_or_else(|| "internal: definition without parameters".to_string())?;
    let head = format!("{}, ptr %hv.t, ptr %hv.k{}", &head[..close], &head[close..]).replacen(def, to_def, 1);
    let mut out = format!("{head}\n");
    let mut n = 0;
    for line in rest.split_inclusive('\n') {
        match line.find(callee) {
            Some(i) => {
                let args_at = i + callee.len();
                let close = line[args_at..].find(')').map(|j| args_at + j).ok_or_else(|| "internal: unterminated call".to_string())?;
                out.push_str(&format!("{}{to}{}, ptr %hv.t, ptr %hv.k{}", &line[..i], &line[args_at..close], &line[close..]));
                n += 1;
            }
            None => out.push_str(line),
        }
    }
    if n == 0 { return Err(format!("internal: {def} does not call {callee}")); }
    Ok(out + "\n")
}

/// GAPFIX-23: the shim symbol a host-view parameter's `vec_get` calls (GAPFIX-24: the binding's strong `#[no_mangle]`
/// shim, else the module's weak forwarder through slot `j` of the shim table, `j` = the parameter's position among the
/// entry's host-view parameters, in parameter order, as the binding builds the table).
pub(crate) fn host_view_shim(sym_pre: &str, f: &str, p: &str) -> String {
    // length-prefixed (`a_b`+`c` and `a`+`b_c` must not meet; GAPFIX-23 audit)
    let (f, p) = (mangle(f), mangle(p));
    format!("{sym_pre}pruv_hl_{}{f}_{}{p}", f.len(), p.len())
}

fn lazy_elem_params(prog: &Program, entries: &HashSet<String>, trust_callers: bool) -> (HashSet<(String, String)>, HashSet<(String, String)>, HashSet<(String, String)>) {
    use crate::foreign_shim::{walk_expr, walk_stmts, Node};
    let fns: HashMap<&str, &Function> = prog.functions.iter().map(|f| (f.name.as_str(), f)).collect();
    let plain = |f: &Function, q: &str| -> bool {
        f.foreign.is_none() && !f.trusted()
            && f.params.iter().any(|p| p.name == q && p.ty == "vec<string>" && !p.take && p.mode_pos.is_none() && !p.by_ref)
    };
    // the callee parameters `q` is passed to whole, or None when some mention does not qualify
    // `bounded`: the root entry's checked requires bounds every element (requires_bound_elems), so contracts may read
    // `q[k]` too
    let local = |f: &Function, q: &str, bounded: bool| -> Option<(Vec<(String, String)>, bool)> {
        let (eq_indices, eq_only) = crate::codegen::eq_elem_reads(f, q, &fns);
        let (mut total, mut ok, mut bad) = (0usize, 0usize, false);
        let mut edges = Vec::new();
        let in_contract = std::cell::Cell::new(true);
        let mut visit = |n: Node<'_>| match n {
            Node::Let(l) if l.name == q => bad = true,
            Node::ForMap(_) | Node::Let(_) => {}
            Node::Expr(e) => match e {
                Expr::Var(v) if v.name == q => total += 1,
                Expr::Move(v) if v.name == q => total += 1,
                Expr::Index(_) if eq_indices.contains(&(e as *const Expr)) => ok += 1,
                Expr::Index(x) if bounded && in_contract.get() && matches!(&*x.array, Expr::Var(v) if v.name == q) => ok += 1,
                Expr::Call(c) => {
                    let whole = |a: &Expr| matches!(a, Expr::Var(v) if v.name == q) || matches!(a, Expr::Move(v) if v.name == q);
                    if (c.name == "len" && c.args.len() == 1 || c.name == "vec_get" && c.ty.as_deref() == Some("str"))
                        && c.args.first().is_some_and(whole) && !fns.contains_key(c.name.as_str())
                    {
                        ok += 1;
                        return;
                    }
                    if let Some(h) = fns.get(c.name.as_str()) {
                        for (k, a) in c.args.iter().enumerate() {
                            if whole(a) {
                                match h.params.get(k) {
                                    Some(hp) if plain(h, &hp.name) => {
                                        ok += 1;
                                        edges.push((h.name.clone(), hp.name.clone()));
                                    }
                                    _ => bad = true,
                                }
                            }
                        }
                    }
                }
                _ => {}
            },
        };
        for e in f.requires.iter().chain(f.ensures.iter()) {
            walk_expr(e, &mut visit);
        }
        in_contract.set(false);
        walk_stmts(&f.body, &mut visit);
        (!bad && ok == total).then_some((edges, eq_only))
    };
    let (mut out, mut roots) = (HashSet::new(), HashSet::new());
    let mut eq_elems = HashSet::new();
    for f in prog.functions.iter().filter(|f| entries.contains(&f.name)) {
        for p in &f.params {
            if !plain(f, &p.name) || !host_vec_string(f, p) {
                continue;
            }
            let bounded = !trust_callers && requires_bound_elems(f, &p.name);
            let mut closure: Vec<(String, String)> = vec![(f.name.clone(), p.name.clone())];
            let mut eq = Vec::new();
            let mut i = 0;
            let mut fine = true;
            while i < closure.len() {
                let (fname, q) = closure[i].clone();
                i += 1;
                match fns.get(fname.as_str()).filter(|g| plain(g, &q)).and_then(|g| local(g, &q, bounded)) {
                    Some((edges, eq_only)) => {
                        if eq_only {
                            eq.push((fname, q));
                        }
                        for e in edges {
                            if !closure.contains(&e) {
                                closure.push(e);
                            }
                        }
                    }
                    None => {
                        fine = false;
                        break;
                    }
                }
            }
            if fine {
                // only the root loses its entry scan: another host entry in the closure is judged by its own walk,
                // since the host can call it directly without the root's requires.
                roots.insert(closure[0].clone());
                out.extend(closure);
                eq_elems.extend(eq);
            }
        }
    }
    (out, roots, eq_elems)
}

// A private borrowing twin only replaces the literal return's allocation. Restrict
// its body to a scalar decision tree so the removed allocation is its sole effect.
fn literal_table(f: &Function) -> bool {
    fn operand(e: &Expr) -> bool { matches!(e, Expr::Var(_) | Expr::BoolLit(_) | Expr::IntLit(_)) }
    fn condition(e: &Expr) -> bool {
        operand(e) || matches!(e, Expr::Binary(b) if matches!(b.op.as_str(), "==" | "!=" | "<" | "<=" | ">" | ">=")
            && operand(&b.left) && operand(&b.right))
    }
    fn branches(body: &[Stmt]) -> bool {
        body.iter().all(|s| match s {
            Stmt::Return(_) => true, // lit_text_fn checked the return expression
            Stmt::If(i) => condition(&i.cond) && branches(&i.then) && branches(&i.els),
            _ => false,
        })
    }
    crate::codegen::lit_text_fn(f) && f.effects.iter().all(|e| e == "alloc") && branches(&f.body)
}

fn gen_llvm_body(
    prog: &Program,
    verified: bool,
    trust_callers: bool,
    budget: u64,
    target: AbiTarget,
    foreign_checks: &str,
) -> R<(String, String)> {
    fn collect_par(stmts: &[Stmt], names: &mut BTreeSet<String>) {
        for stmt in stmts {
            match stmt {
                Stmt::Par(p) => for call in &p.calls {
                    if let Expr::Call(c) = call { names.insert(c.name.clone()); }
                },
                Stmt::If(x) => { collect_par(&x.then, names); collect_par(&x.els, names); }
                Stmt::While(x) => collect_par(&x.body, names),
                Stmt::ForMap(x) => collect_par(&x.body, names),
                Stmt::Match(x) => for arm in &x.arms { collect_par(&arm.body, names); },
                _ => {}
            }
        }
    }
    let mut par_targets = BTreeSet::new();
    for f in &prog.functions { collect_par(&f.body, &mut par_targets); }
    let is_g6 = crate::foreign::first_g6_use(prog).is_some();
    if let Some(e) = crate::typeinfo::g2_unimplemented_error(prog, "codegen", None, &["array_u8", "array_u16", "array_bool", "str"], None) {
        // G2 B2: str also opens the generation layer
        return Err(format!("unsupported_type: {}", e.message));
    }
    // G4 A3: the identities behind the Rust names (panic / enum texts); cleared again when the generator returns
    struct DispGuard;
    impl Drop for DispGuard {
        fn drop(&mut self) {
            crate::emit_common::set_type_disp(HashMap::new());
        }
    }
    let _disp_guard = DispGuard;
    crate::emit_common::set_type_disp(prog.explicit.as_ref().map(|x| x.tdisp.clone()).unwrap_or_default());
    // G9: SCC-condensed order and the extended / boxed metadata (identical to TypeTable::new otherwise)
    let tt = new_tt(prog);
    let mut m = Mod::new();
    m.target = target;
    let vec_elems = recursive_vec_elements(prog);
    m.owned_collection_fields = prog.types.iter().any(|d| {
        d.all_fields().iter().any(|field| crate::gtype::key_is_collection(&field.ty))
    });
    m.foreign_requires = foreign_checks != "off";
    m.foreign_budget = (foreign_checks == "all").then_some(budget);
    m.vec_get_checked = !verified || foreign_checks == "all" || prog.functions.iter().any(|f| f.trusted());
    m.proved_growth = !m.vec_get_checked && !trust_callers && prog.raw_entries.is_none();
    m.verified = verified;
    if verified && !trust_callers && foreign_checks == "requires" {
        m.literal_tables = prog.functions.iter().filter(|f| literal_table(f)).map(|f| f.name.clone()).collect();
    }
    m.sym_pre = sym_prefix(prog.pkg_name.as_deref());
    m.resize_params = crate::check::resize_params(prog);
    m.storage = plan_storage(prog, verified);
    m.stack = crate::emit_common::BufferStackPlan::new(prog, &m.storage, verified);
    let narrowed = m.storage.entries.iter().any(|(_, w)| *w != "i64");
    let explicit = prog.explicit.is_some();
    m.explicit = explicit;
    let mut float_bindings = String::new();
    // G4 A3: per function (parallel to prog.functions): host entry flag; the display identity map
    let hosts: Vec<bool> = match &prog.explicit {
        Some(x) => x.fns.iter().map(|mk| mk.host_entry).collect(),
        None => Vec::new(),
    };
    if verified {
        let entries: HashSet<String> = prog.functions.iter().zip(&hosts).filter(|(_, h)| **h).map(|(f, _)| f.name.clone()).collect();
        (m.lazy_elems, m.lazy_roots, m.eq_elems) = lazy_elem_params(prog, &entries, trust_callers);
        // LG7-8 (R-6f-12b): the row locals of a read `Vec<Vec<String>>` entry parameter check each cell they read
        // (the binding then checks only the outer and row lengths, bindings::nested_param)
        for f in prog.functions.iter().filter(|f| entries.contains(&f.name)) {
            for p in f.params.iter().filter(|p| host_nested_param(f, p) && host_nested_vec_param(p) == Some("string")) {
                for r in nested_cell_reads(f, &p.name).unwrap_or_default() {
                    m.lazy_elems.insert((f.name.clone(), r));
                }
            }
        }
    }
    m.host_views = host_view_params(prog, &tt, verified);
    m.host_nested = host_view_nested(prog, &tt, &m.host_views);
    m.record_handoffs = prog.functions.iter().zip(&hosts).filter(|(_, h)| **h).flat_map(|(f, _)| &f.params).filter(|p| p.take).filter_map(|p| host_vec_struct(&tt, &p.ty).map(|s| s.name.clone())).collect();
    // L-LG13: a taken Vec<String> is restored to the host on a failing check like a record vector
    if prog.functions.iter().zip(&hosts).any(|(f, h)| *h && f.params.iter().any(|p| p.take && (host_vec_string(f, p) || mixed_vec_string(&tt, f, p)))) {
        m.record_handoffs.insert("string".to_string());
    }
    for p in prog.functions.iter().zip(&hosts).filter(|(_,h)| **h).flat_map(|(f,_)| &f.params).filter(|p| p.take) {
        // LMAPAL-G3: a taken [u8] block is tracked through the body's frees and regrowths as an enum's [u8] field is
        if p.ty == "array_u8" { m.enum_handoffs = true; }
        if let Some(e) = host_vec_enum(&tt, &p.ty) { m.record_handoffs.insert(e.name.clone()); }
        if let Some(s) = host_tuple(&tt, &p.ty) {
            m.tuple_handoffs = true;
            m.enum_handoffs = true;
            m.record_handoffs.extend(s.fields.iter().filter_map(|f| host_vec_struct(&tt, &f.ty)).map(|s| s.name.clone()));
        }
        if let Some(e) = host_enum(&tt,&p.ty) {
            m.enum_handoffs = true;
            m.record_handoffs.extend(e.variants.iter().flat_map(|v| &v.fields)
                .filter_map(|f| host_vec_struct(&tt,&f.ty)).map(|s| s.name.clone()));
        }
    }
    m.track_handoffs = prog.functions.iter().zip(&hosts).any(|(f, h)| *h && f.params.iter().any(|p| p.take && p.ty == "vec<f64>")) || !m.record_handoffs.is_empty() || prog.functions.iter().enumerate().any(|(i, f)|
        f.params.iter().any(|p| p.take && (crate::gtype::key_is_owned_descriptor(&p.ty) || p.ty == "array_u8" || host_enum(&tt,&p.ty).is_some() || host_tuple(&tt,&p.ty).is_some()))
            && is_host_abi_fn(f, &tt, explicit, hosts.get(i).copied().unwrap_or(false)));
    if let Some(x) = &prog.explicit {
        for (f, mk) in prog.functions.iter().zip(x.fns.iter()) {
            m.fn_disp.entry(f.name.clone()).or_insert_with(|| mk.disp.clone());
        }
    }
    // P9b-2: a method of a single-file program shows as `T::f`, not as its lowered name `T__f`
    for mi in &prog.methods {
        m.fn_disp.entry(mi.func.clone()).or_insert_with(|| format!("{}::{}", mi.shown, mi.name));
    }
    let mut funcs: HashMap<String, &Function> = HashMap::new();
    for f in &prog.functions {
        funcs.insert(f.name.clone(), f);
    }
    let mut chunks: Vec<String> = Vec::new();
    // G4 A3 (docs/G4_SPEC.md 4, same policy as codegen.Gen): the functions that get a checked `__pruv_entry`.
    // Verified: only host entries with a requires (none under trust_callers); safe mode: every function with a requires,
    // also under trust_callers (it removes only the host-boundary checks)
    let checked_entry = |f: &Function, host: bool| -> bool {
        !f.requires.is_empty() && f.foreign.is_none() && (!verified || (host && !trust_callers))
    };
    let need_cdiv = if explicit {
        prog.functions.iter().enumerate().any(|(i, f)| checked_entry(f, hosts.get(i).copied().unwrap_or(false)))
    } else {
        // G5 A3: an inout entry checks also under trust_callers
        prog.functions.iter().any(|f| {
            !f.requires.is_empty() && f.foreign.is_none() && (!trust_callers || (!verified && has_inout(f)))
        })
    };
    let need_cdiv = need_cdiv || (!verified && prog.functions.iter().any(|f| !f.requires.is_empty() && par_targets.contains(&f.name)));
    let cost_used = !verified && prog.functions.iter().any(|f| f.cost.is_some());
    if need_cdiv || cost_used {
        chunks.push(cdivrem(&mut m, true));
        chunks.push(cdivrem(&mut m, false));
    }
    let def_map = type_def_map(&type_defs(&tt));
    for (fi, f) in prog.functions.iter().enumerate() {
        if f.foreign.is_some() {
            // G6 A3: a trusted rust fn has no body; its calls go to the shim adapter
            continue;
        }
        // G6 A3: collection-bearing functions are internal (no ABI wrapper, no binding); G9 A3: so are functions with
        // an extended type in their signature
        let coll = (is_coll_fn(f) || is_internal_fn(f, &tt)) && !is_host_abi_fn(f, &tt, false, false);
        let mut g = FnGen::new(&mut m, &tt, &funcs, f, verified);
        g.body()?;
        let params = ir_params(f, &tt, &g.m.resize_params);
        let cost = g.cost;
        let body = g.render(&format!(
            "define internal {} @{}__pruv_body({})",
            ir_ret(&tt, f),
            mangle(&f.name),
            sig_text_deref(&params, Some(f), &body_deref(f, &tt, &params, &def_map), verified)
        ));
        if cost { chunks.push(entry_of(&mut m, &tt, &funcs, f, trust_callers, budget, true, false)?); }
        chunks.push(body);
        if !verified && !f.requires.is_empty() && par_targets.contains(&f.name) {
            chunks.push(entry_of(&mut m, &tt, &funcs, f, false, budget, false, false)?.replace(
                &format!("@{}__pruv_entry(", mangle(&f.name)),
                &format!("@{}__pruv_par_chk(", mangle(&f.name))));
        }
        if explicit {
            // G4 A3: bodies and checked wrappers are internal; only a host entry gets pruv_abi_* (and its typed variant).
            // The host boundary calls the checked wrapper unless trust_callers skips the check (or there is no requires).
            let host = hosts.get(fi).copied().unwrap_or(false);
            let checked = checked_entry(f, host);
            let entry_at = chunks.len();
            if checked {
                chunks.push(entry_of(&mut m, &tt, &funcs, f, false, budget, false, verified)?);
            }
            if host && float_signature(f, &tt) && f.foreign.is_none() {
                let entry = (checked && !trust_callers).then(|| &mut chunks[entry_at]);
                let (ir, binding) = float_entry(f, &tt, &mut m, entry, target, prog.raw_entries.is_some());
                chunks.push(ir);
                float_bindings.push_str(&binding);
            }
            if is_host_abi_fn(f, &tt, true, host) {
                let abi = crate::abi::abi_of_target(
                    f,
                    &tt,
                    target,
                    &mut m,
                    if checked && !trust_callers { "entry" } else { "body" },
                )?;
                if checked && !trust_callers {
                    typed_entry_inline(&mut chunks[entry_at]);
                }
                let mut abi = prefix_abi_defs(&abi, &m.sym_pre);
                let views: Vec<&str> = f.params.iter().filter(|p| m.host_views.contains(&(f.name.clone(), p.name.clone())))
                    .map(|p| p.name.as_str()).collect();
                if !views.is_empty() {
                    // GAPFIX-23: the `__pruv_hv_body` clone reads the host views through the binding's shims; the Rust
                    // binding's `__typed` entry becomes `__hostview` (one more `ptr` argument: the call's view keep) and
                    // calls that clone (through an `__pruv_hv_entry` clone of the checked entry when there is one)
                    let mut g = FnGen::new(&mut m, &tt, &funcs, f, verified);
                    // GAPFIX-34: an `Option<Vec<R>>` root reads through its `Some` binder
                    g.hv = views.iter().filter_map(|q| {
                        let key = match f.params.iter().find(|p| p.name == *q).filter(|p| hv_option_root(&tt, &p.ty).is_some()) {
                            Some(_) => hv_option_binder(f, q).filter(|b| !b.is_empty())?,
                            None => q.to_string(),
                        };
                        Some((key, (f.name.clone(), q.to_string())))
                    }).collect();
                    g.hv_mask = hv_site_masks(f, &g.hv, &tt, &funcs);
                    g.hv_nested_init();
                    g.body()?;
                    let params = ir_params(f, &tt, &g.m.resize_params);
                    let sig = sig_text_deref(&params, Some(f), &body_deref(f, &tt, &params, &def_map), verified);
                    chunks.push(g.render(&format!("define internal {} @{}__hv__pruv_body({}, ptr %hv.t, ptr %hv.k)", ir_ret(&tt, f), mangle(&f.name), sig)));
                    // GAPFIX-31: the nested shims (host_view_nested) take the slots after the parameters' own, per
                    // parameter in order (bindings builds the table the same way)
                    let mut slots: Vec<String> = views.iter().map(|q| host_view_shim(&m.sym_pre, &f.name, q)).collect();
                    for q in &views {
                        let n = m.host_nested.get(&(f.name.clone(), q.to_string())).map_or(0, |v| v.len());
                        slots.extend((0..n).map(|k| host_view_nested_shim(&m.sym_pre, &f.name, q, k)));
                    }
                    for (j, sym) in slots.iter().enumerate() {
                        // GAPFIX-24 (GAPFIX23-A): weak forwarder through slot `j` of the binding's shim table: a C-only
                        // link resolves the symbol, and a link that leaves the binding's strong `#[no_mangle]` shim out
                        // (an unextracted archive member) still reaches the shim. The strong one prevails when linked
                        // and, being a direct call, inlines under (Thin)LTO.
                        chunks.push(format!("define weak void @{sym}(ptr %b, i64 %i, ptr %o, ptr %k, ptr %t, i64 %m) {{\n  %p = getelementptr inbounds ptr, ptr %t, i64 {j}\n  %f = load ptr, ptr %p, align 8, !invariant.load !{{}}\n  call void %f(ptr %b, i64 %i, ptr %o, ptr %k, i64 %m)\n  ret void\n}}"));
                    }
                    let (body, hv_body) = (format!("@{}__pruv_body(", mangle(&f.name)), format!("@{}__hv__pruv_body(", mangle(&f.name)));
                    let mut callee = body.clone();
                    if checked && !trust_callers {
                        let entry = format!("@{}__pruv_entry(", mangle(&f.name));
                        let clone = hv_clone(&chunks[entry_at], &entry, &format!("@{}__hv__pruv_entry(", mangle(&f.name)), &body, &hv_body)?;
                        chunks.push(clone);
                        callee = entry;
                    }
                    let typed = format!("@{}pruv_abi_{}__typed(", m.sym_pre, mangle(&f.name));
                    let hostview = format!("@{}pruv_abi_{}__hostview(", m.sym_pre, mangle(&f.name));
                    let to = if callee == body { hv_body } else { format!("@{}__hv__pruv_entry(", mangle(&f.name)) };
                    abi = drop_def(&abi, &typed)? + &hv_clone(&abi, &typed, &hostview, &callee, &to)?;
                }
                chunks.push(abi);
            }
            continue;
        }
        let entry_at = (!(coll && verified)).then_some(chunks.len());
        if !(coll && verified) {
            // verified callers call the body; the entry only serves safe-mode callers
            // G5 A3: the entry of an inout function is internal and always checked (trust_callers does not waive it)
            chunks.push(entry_of(
                &mut m,
                &tt,
                &funcs,
                f,
                (trust_callers && !has_inout(f)) || f.requires.is_empty(),
                budget,
                false,
                verified,
            )?);
        }
        if !crate::emit_common::is_spec_fn(&f.name) && !coll {
            // G3: a generic specialization has no ABI symbol
            if float_signature(f, &tt) {
                let (ir, binding) = float_entry(f, &tt, &mut m, entry_at.map(|i| &mut chunks[i]), target, false);
                chunks.push(ir);
                float_bindings.push_str(&binding);
                continue;
            }
            let abi = abi_of(f, &tt, target, &mut m)?;
            if let Some(at) = entry_at {
                typed_entry_inline(&mut chunks[at]);
            }
            chunks.push(prefix_abi_defs(&abi, &m.sym_pre));
        }
    }
    // GAPFIX-23: the host-view clones of callees (each may call further clones)
    let mut hv_done: HashSet<String> = HashSet::new();
    while let Some((name, (fname, map, nested))) = m.hv_clones.iter().find(|(n, _)| !hv_done.contains(*n)).map(|(n, v)| (n.clone(), v.clone())) {
        hv_done.insert(name.clone());
        let f = funcs[fname.as_str()];
        let mut g = FnGen::new(&mut m, &tt, &funcs, f, verified);
        g.hv_mask = hv_site_masks(f, &map, &tt, &funcs);
        g.hv = map;
        g.hv_nested = nested;
        g.hv_nested_init();
        g.body()?;
        let params = ir_params(f, &tt, &g.m.resize_params);
        let sig = sig_text_deref(&params, Some(f), &body_deref(f, &tt, &params, &def_map), verified);
        chunks.push(g.render(&format!("define internal {} @{name}({sig}, ptr %hv.t, ptr %hv.k)", ir_ret(&tt, f))));
    }
    for name in std::mem::take(&mut m.used_literal_tables) {
        // Only this internal body uses the existing static-result convention. The
        // original function remains in funcs with its owning return type and ABI.
        let mut twin = funcs[&name].clone();
        twin.effects.clear();
        let params = ir_params(&twin, &tt, &m.resize_params);
        let mut g = FnGen::new(&mut m, &tt, &funcs, &twin, verified);
        g.body()?;
        chunks.push(g.render(&format!("define internal {VIEW} @{}.literal_view({})", mangle(&name), sig_text(&params, Some(&twin)))));
    }
    if !tt.g9_ext.is_empty() || !m.vec_elems.is_empty() || !m.need_size.is_empty() || !m.need_eq.is_empty() {
        // G9 A3: clone / drop / node helpers, then the contract helpers above
        chunks.extend(g9_helper_chunks(&mut m, &tt, (foreign_checks == "all").then_some(budget))?);
    }
    // G9 A3: buffer fields count as uses of the buffer runtime declarations
    let host_fields = |ty: &str| prog.functions.iter().zip(&hosts).any(|(f, h)| *h && f.params.iter().any(|p| host_vec_struct(&tt, &p.ty).or_else(|| host_state(&tt, p)).is_some_and(|s| s.fields.iter().any(|field| field.ty == ty))));
    let enum_inputs = prog.functions.iter().zip(&hosts).any(|(f,h)| *h && f.params.iter().any(|p| host_enum(&tt,&p.ty).is_some() || host_tuple(&tt,&p.ty).is_some()));
    let has_str = m.record_checks || enum_inputs || host_fields("string") || prog.functions.iter().any(|f| f.params.iter().any(|p| lg13_param(f, p) || host_opt_string(f, p)) || has_host_map_param(f)) || prog.functions.iter().any(|f| f.params.iter().any(|p| p.ty == "string")) || crate::typeinfo::uses_str(prog, !verified) || type_has_field(prog, "str"); // G2 B2
    let g9_u8 = type_has_field(prog, "array_u8") || type_has_field(prog, "array_bool");
    // G6 A3: bridge marker and the shim symbols used, sorted by symbol
    let mut g6decls = String::new();
    if m.g6_bridge || !m.g6_decls.is_empty() {
        g6decls.push_str(&G6_BRIDGE_DECL.replacen('@', &format!("@{}", m.sym_pre), 1));
        for line in m.g6_decls.values() {
            g6decls.push_str(line);
            g6decls.push('\n');
        }
    }
    if m.pow_used {
        chunks.push("declare double @llvm.pow.f64(double, double)".into());
    }
    if m.log_used {
        chunks.push("declare double @llvm.log.f64(double)".into());
    }
    if m.sqrt_used {
        chunks.push("declare double @llvm.sqrt.f64(double)".into());
    }
    for (op, ty) in &m.sat_casts {
        chunks.push(format!("declare {ty} @llvm.{op}.sat.{ty}.f64(double)"));
    }
    if m.ceil_used {
        chunks.push("declare double @llvm.ceil.f64(double)".into());
    }
    if m.round_used { chunks.push("declare double @llvm.round.f64(double)".into()); }
    if m.floor_used {
        chunks.push("declare double @llvm.floor.f64(double)".into());
    }
    if m.copysign_used {
        chunks.push("declare double @llvm.copysign.f64(double, double)".into());
    }
    if m.float_minmax {
        chunks.push("declare double @llvm.minimumnum.f64(double, double)\ndeclare double @llvm.maximumnum.f64(double, double)".into());
    }
    if m.float_intrinsics {
        chunks.push("declare double @llvm.fabs.f64(double)\ndeclare double @llvm.trunc.f64(double)".into());
    }
    if m.f64_text {
        chunks.push(include_str!("f64_text.ll").to_string());
    }
    if m.track_handoffs {
        let mut handoff = include_str!("owned_handoff.ll").to_string();
        if !m.record_handoffs.is_empty() {
            handoff = handoff.replace("  call void @pruv_node_free_v1(ptr %data, i64 %bytes, i64 %align)",
                "  call void @pruv_record_free(ptr %p, ptr %data, i64 %bytes, i64 %align)");
            handoff.push_str(include_str!("owned_record.ll"));
        }
        chunks.insert(0, handoff);
    }
    if m.string_failure {
        // Both supported C runtimes expose file descriptor 2. Windows uses the CRT _write signature.
        let (write_decl, write_call) = if target == AbiTarget::WinX64 {
            ("declare i32 @_write(i32, ptr, i32)", "call i32 @_write(i32 2, ptr %msg, i32 %len)")
        } else {
            ("declare i64 @write(i32, ptr, i64)", "%n = zext i32 %len to i64\n  call i64 @write(i32 2, ptr %msg, i64 %n)")
        };
        // R-6e-10d: the runtime flushes the Rust host's stdout (PRUV_RUST_ALLOCATOR) and every C stream first.
        chunks.push(format!("{write_decl}\ndeclare void @pruv_stop_flush_v1()\ndeclare void @exit(i32) noreturn\n\
            define internal void @pruv_string_stop(ptr %msg, i32 %len) cold noreturn {{\n  call void @pruv_stop_flush_v1()\n  {write_call}\n  call void @exit(i32 101)\n  unreachable\n}}"));
    }
    if chunks.iter().any(|chunk| chunk.contains("call i64 @pruv_chars_count")) {
        chunks.push(include_str!("chars_count.ll").to_string());
    }
    if chunks.iter().any(|chunk| chunk.contains("call i64 @pruv_utf16_count")) {
        chunks.push(include_str!("utf16_count.ll").to_string());
    }
    if chunks.iter().any(|chunk| chunk.contains("call i64 @pruv_lines_")) {
        chunks.push(include_str!("lines.ll").to_string());
    }
    if chunks.iter().any(|chunk| chunk.contains("call i64 @pruv_split_")) {
        chunks.push(include_str!("split.ll").to_string());
    }
    if m.bool_checks {
        // Specialize runtime.c's pruv_check_bool(data, 1) even without cross-language
        // LTO. Check the full byte before the record load can truncate it to i1.
        m.uses_repr = true;
        let what = m.string("bool 0..=1");
        chunks.push(format!("define internal void @pruv_check_bool_field(ptr %data) alwaysinline nounwind {{
  %null = icmp eq ptr %data, null
  br i1 %null, label %done, label %read
read:
  %byte = load i8, ptr %data
  %invalid = icmp ugt i8 %byte, 1
  br i1 %invalid, label %bad, label %done
bad:
  %value = zext i8 %byte to i64
  call void @pruv_panic_repr(i64 %value, ptr {what})
  unreachable
done:
  ret void
}}"));
    }
    let alloc_narrow = narrowed || m.alloc_narrow;
    if chunks.iter().any(|chunk| chunk.contains("call ") && chunk.contains("@pruv_text_")) {
        chunks.push(include_str!("string_patterns.ll").to_string());
        m.memchr = true;
        m.memcmp = true;
    }
    let memmove = chunks.iter().any(|chunk| chunk.contains("call void @llvm.memmove.p0.p0.i64("));
    let mut ir = format!(
        "{}{}\n{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}\n{}",
        if target == AbiTarget::WinX64 { WIN_X64_HEADER } else { "" },
        m.render_strings(),
        type_defs(&tt) + &if m.u16_map { U16_MAP_TYPES.to_string() } else { String::new() }
            + &if m.str_map { native_map_ir("str", U16_MAP_TYPES, None) } else { String::new() }
            + &m.text_maps.iter().map(|unit| native_map_ir(unit, U16_MAP_TYPES, None)).collect::<String>()
            + &m.record_maps.iter().map(|(unit, elem)| native_map_ir(unit, U16_MAP_TYPES, Some((elem, tt.g9_ext.contains(elem))))).collect::<String>(),
        if prog.types.is_empty() { "" } else { "\n" },
        // u64/usize share the unsigned i64 intrinsics that Vec growth and DECLS_OVERLAP declare below
        format!("{}{}", DECLS, m.narrow_overflow_decls.iter().filter(|(ty, prefix, name)| !(*ty == "i64" && *prefix == "u"
            && ((*name == "mul" && (!m.vec_elems.is_empty() || m.overlap)) || (*name == "add" && m.overlap))))
            .map(|(ty, prefix, name)| format!(
            "declare {{ {ty}, i1 }} @llvm.{prefix}{name}.with.overflow.{ty}({ty}, {ty})\n"
        )).collect::<String>() + if m.print_u64 { "declare void @pruv_print_u64(i64) nounwind\n" } else { "" }
            + if m.parse_i64 { DECLS_PARSE_I64 } else { "" }
            + if m.int_text { DECLS_INT_TEXT } else { "" }),
        // G2 A5: DECLS_U8 if u8 or bool is used, and DECLS_BOOL after it if bool is used
        // G2 B2: DECLS_U8 if u8, bool or str is used, and DECLS_STR at the very end if str is used
        // G6 A3: DECLS_U8 also when string_to_str copies through pruv_copy_v2
        // G9 A3: DECLS_U8 also for a [u8] / [bool] buffer field
        if uses_array_type(prog, "array_u8") || uses_array_type(prog, "array_bool") || has_str || m.g6_v2 || g9_u8 || alloc_narrow || m.u16_map || m.str_map || !m.text_maps.is_empty() || !m.record_maps.is_empty()
            // P2-7: the [u16] scan runs last, only when nothing cheaper already needs DECLS_U8
            || uses_array_type(prog, ARRAY_U16) || type_has_field(prog, ARRAY_U16) {
            DECLS_U8
        } else {
            ""
        },
        if alloc_narrow { "declare noalias ptr @pruv_alloc_narrow(i64, i64, i64, i64) nounwind\n" } else { "" },
        if m.record_checks || m.bool_checks || enum_inputs || host_fields("bool") || uses_array_type(prog, "array_bool") || prog.functions.iter().any(|f| f.params.iter().any(|p| p.ty == "vec<bool>")) { DECLS_BOOL } else { "" },
        if has_str { DECLS_STR } else { "" },
        format!("{}{}", if m.uses_repr { DECLS_REPR } else { "" }, if prog.functions.iter().zip(&hosts).any(|(f, h)| *h && f.params.iter().any(|p| p.ty == "vec<f64>")) || m.record_checks || enum_inputs || prog.functions.iter().enumerate().any(|(i, f)| f.params.iter().any(|p| crate::gtype::key_is_owned_descriptor(&p.ty) || hosts.get(i) == Some(&true) && (host_vec_struct(&tt, &p.ty).is_some() || host_state(&tt, p).is_some() || host_vec_string(f, p) || p.take && p.ty == "array_u8")) || hosts.get(i) == Some(&true) && has_host_map_param(f)) { "declare void @pruv_owned_check_v1(ptr, i64, i64)\n" } else { "" }), // G3
        format!("{}{}",
            if m.track_handoffs || !tt.g9_boxed.is_empty() || !m.vec_elems.is_empty() { DECLS_NODE } else { "" },
            if !m.vec_elems.is_empty() && !m.overlap { "declare { i64, i1 } @llvm.umul.with.overflow.i64(i64, i64)\n" } else { "" }),
        // P2 batch 4: llvm.bswap declarations of the widths used, ascending
        m.bswap.iter().map(|w| format!("declare i{w} @llvm.bswap.i{w}(i{w})\n", w = w)).collect::<String>(),
        if m.shrink { "declare ptr @pruv_shrink_v2(ptr, i64, i64, i64, i64) nounwind\n" } else { "" },
        if m.overlap { DECLS_OVERLAP } else { "" },
        if m.nested_overlap { "declare i32 @pruv_nested_overlap_v1(ptr, i64)\n" } else { "" },
        if m.region_check { "declare void @pruv_region_push_v1(ptr, ptr, i64, i64, i64)\ndeclare i32 @pruv_region_check_v1(ptr)\n" } else { "" },
        if m.fill { "declare void @pruv_fill_v2(ptr nocapture, i64, i64, i64) nounwind\n" } else { "" },
        if m.tail_i64 { DECLS_TAIL } else { "" },
        if m.tail_u8 { DECLS_TAIL_U8 } else { "" },
        if m.tail_i64 || m.tail_u8 { DECLS_MINMAX } else { "" },
        if m.resize_i64 { DECLS_RESIZE } else { "" },
        if m.resize_u8 { DECLS_RESIZE_U8 } else { "" },
        if m.resize_narrow { DECLS_RESIZE_NARROW } else { "" },
        if m.raw_regrow || m.regrow_i64 || m.regrow_u8 || m.regrow_narrow { DECL_REGROW_V2 } else { "" },
        if m.regrow_i64 { DECLS_REGROW } else { "" },
        if m.regrow_u8 { DECLS_REGROW_U8 } else { "" },
        if m.regrow_narrow { DECLS_REGROW_NARROW } else { "" },
        format!("{}{}{}{}",
            if memmove { "declare void @llvm.memmove.p0.p0.i64(ptr nocapture writeonly, ptr nocapture readonly, i64, i1 immarg)\n" } else { "" },
            if m.memcmp || m.u16_map || m.str_map || !m.text_maps.is_empty() || !m.record_maps.is_empty() { "declare i32 @memcmp(ptr nocapture, ptr nocapture, i64) nounwind readonly\n" } else { "" }, // P17a
            if m.memchr { "declare ptr @memchr(ptr, i32, i64) nounwind readonly\n" } else { "" }, // LB6 MC
            m.cttz.iter().map(|w| format!("declare i{w} @llvm.cttz.i{w}(i{w}, i1 immarg)\n")).collect::<String>()), // R-6p-20b
        g6decls,
        chunks.join("\n")
    );
    if m.vec_get_used {
        ir.push_str("declare void @pruv_panic_vec_get_v1(i64) noreturn cold nounwind\n");
    }
    if !m.vec_elems.is_empty() && (m.foreign_requires || m.vec_elems.iter().any(|(elem, _)| vec_scalar(elem))) {
        ir.push_str("declare void @pruv_panic_vec_push_v1(i64) noreturn cold nounwind\n");
    }
    if m.uses_utf8_valid {
        ir.push_str(include_str!("../../../../pruvc/utf8_valid.ll"));
    }
    if m.uses_utf8_panic {
        ir.push_str("declare void @pruv_panic_utf8(i64) noreturn cold nounwind\n");
    }
    if !m.par_trampolines.is_empty() {
        ir = format!("%pruv_g7_job = type {{ ptr, ptr }}\n{}\n{}", m.par_types.join("\n"), ir);
        ir.push_str("declare void @pruv_g7_v1_run(ptr, i64) nounwind\n");
        ir.push_str(&m.par_trampolines.join("\n"));
    }
    if m.u16_map {
        ir.push_str(U16_MAP_IR);
    }
    if m.str_map {
        ir.push_str(&native_map_ir("str", U16_MAP_IR, None));
    }
    for unit in &m.text_maps {
        ir.push_str(&native_map_ir(unit, U16_MAP_IR, None));
    }
    for (unit, elem) in &m.record_maps {
        ir.push_str(&native_map_ir(unit, U16_MAP_IR, Some((elem, tt.g9_ext.contains(elem)))));
    }
    for unit in &m.capacity_maps {
        ir.push_str(&MAP_CAPACITY_IR.replace("UNIT", unit));
    }
    let native_maps = m.u16_map || m.str_map || !m.text_maps.is_empty() || !m.record_maps.is_empty() || is_g6 && uses_native_map(prog);
    let mut shim = if is_g6 && (!m.g6_decls.is_empty() || m.g6_bridge || vec_elems.is_empty() && !native_maps && !m.f64_text) {
        let shim_prog = if native_maps || m.f64_text { llvm_program_copy(prog, true) } else { None };
        Some(crate::foreign_shim::build_shim(shim_prog.as_ref().unwrap_or(prog), verified, trust_callers, budget, foreign_checks, &m.g6_unbox.iter().cloned().collect::<Vec<String>>(), &m.sym_pre)?)
    } else {
        None
    };
    if prog.functions.iter().any(|f| crate::foreign::first_par(&f.body).is_some()) {
        shim.get_or_insert_with(String::new).push_str(&crate::parallel_shim::build_shim());
    }
    if cost_used {
        ir.push_str("declare void @pruv_panic_cost() noreturn cold nounwind\n");
        ir.push_str("declare { i128, i1 } @llvm.uadd.with.overflow.i128(i128, i128)\n");
        shim.get_or_insert_with(String::new).push_str(r#"
#[no_mangle]
pub extern "C" fn pruv_panic_cost() -> ! {
    eprintln!("pruv: cost exceeded");
    ::std::process::exit(101);
}
"#);
    }
    // P3 batch 2: !range metadata nodes, last in the module
    if !m.range_nodes.is_empty() {
        ir.push('\n');
        for (i, body) in m.range_nodes.iter().enumerate() {
            ir.push_str(&format!("!{} = !{{{}}}\n", i, body));
        }
    }
    let mut bindings = crate::bindings::gen_bindings_with(prog, shim.as_deref(), verified)?;
    bindings.push_str(&float_bindings);
    if m.unicode_ops.iter().any(|op| crate::unicode::ranges(op).is_some()) {
        bindings.push_str(&format!("\n{}\n", crate::unicode::NOTICE));
    }
    for method in &m.unicode_ops {
        let sym = format!("{}pruv_unicode_{method}", m.sym_pre);
        crate::unicode::emit_binding(&mut ir, &mut bindings, &sym, method);
    }
    Ok((crate::llvm_inline::llvm_inline(ir), bindings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mangle_and_types() {
        assert_eq!(mangle("a_b1"), "a_b1");
        assert_eq!(mangle("a.é"), "a$002e$00e9");
        assert_eq!(lty("bool"), "i1");
        assert_eq!(lty("Point"), "%pruv_t_Point");
        assert_eq!(st("i64", true), "i128");
        assert_eq!(st("Point", true), "%pruv_c_Point");
    }

    #[test]
    fn round_away_only_under_a_positive_lower_bound() {
        for (expr, native) in [
            ("f64_max(f64_round(x), 1.0)", true),
            ("f64_max(0.25, f64_round(x))", true),
            ("f64_max(f64_round(x), 0.0)", false),
            ("f64_max(f64_round(x), -1.0)", false),
            ("f64_max(f64_round(x), x)", false),
            ("f64_min(f64_round(x), 1.0)", false),
            ("f64_round(x)", false),
        ] {
            let src = format!("pub fn test(x: f64) -> f64 {{ return {expr}; }}");
            let mut prog = crate::parser::parse_source(&src).unwrap();
            crate::check::check(&mut prog).unwrap();
            let ir = gen_llvm(&prog, true, false, 1000).unwrap().0;
            assert_eq!(ir.contains("call double @llvm.round.f64"), native, "{expr}");
            assert_eq!(ir.contains("call double @llvm.copysign.f64"), !native, "{expr}");
        }
    }

    #[test]
    fn perf16b_fixed_tables_and_builder_guards() {
        let ir = |src: &str, verified, trust| {
            let mut p = crate::parser::parse_source(src).unwrap();
            crate::check::check(&mut p).unwrap();
            gen_llvm(&p, verified, trust, 1000).unwrap().0
        };
        let code = r#"pub fn lookup(s: str) -> bool {
            let table: [str; 2] = ["a", "é"];
            return string_eq(table[0], s) || string_eq(table[1], s);
        }"#;
        let table = "private unnamed_addr constant [2 x { ptr, i64 }]";
        assert!(ir(code, true, false).contains(table));
        let mut invalid = crate::parser::parse_source(&code.replace("let table", "let mut table")).unwrap();
        assert_eq!(crate::check::check(&mut invalid).unwrap_err().code, "fixed_array_position");
        let alias = code.replace("return string_eq", "let copy: [str; 2] = table; return string_eq");
        assert!(!ir(&alias, true, false).contains(table));
        let push = "pub fn grow() -> i64 ! alloc { let s: String = string_push_char(string_new(), 'é'); return len(s); }";
        for (verified, trust) in [(false, false), (true, false), (true, true)] {
            assert_eq!(ir(push, verified, trust).contains("1099511627772"), !verified || trust);
        }
    }

    #[test]
    fn strings_render() {
        let mut m = Mod::new();
        assert_eq!(m.string("a\"b"), "@.str.0");
        assert_eq!(m.string("a\"b"), "@.str.0");
        assert_eq!(m.string("é"), "@.str.1");
        assert_eq!(
            m.render_strings(),
            "@.str.0 = private unnamed_addr constant [4 x i8] c\"a\\22b\\00\"\n@.str.1 = private unnamed_addr constant [3 x i8] c\"\\C3\\A9\\00\"\n"
        );
    }

    #[test]
    fn fn_gen_labels_and_guard() {
        let tt = TypeTable::new(&[]);
        let funcs: HashMap<String, &Function> = HashMap::new();
        let f = Function { products: Vec::new(), borrow_from: None, borrowed_result: false,
            line: 1,
            col: 1,
            name: "f".into(),
            params: vec![],
            ret: "unit".into(),
            effects: vec![],
            requires: vec![],
            ensures: vec![],
            body: vec![],
            ret_refine: None,
            tparams: vec![],
            foreign: None,
            cost: None, decreases: None, small_bound: None, x_auto: None, opaque: false, pred: false, lemma: false, ens_sym: false, attribute: None,
        };
        let mut m = Mod::new();
        let mut g = FnGen::new(&mut m, &tt, &funcs, &f, false);
        g.place("start");
        let c = g.op("icmp eq i64 1, 1".to_string()).unwrap();
        g.guard(&c, Fail::Panic1("pruv_panic_arith", "x".to_string()), false).unwrap();
        let text = g.render("define internal void @f__pruv_body()");
        assert!(text.contains("  %t1 = icmp eq i64 1, 1\n  br i1 %t1, label %ok.1, label %fail.2\nfail.2:\n"));
    }

    fn opt_prog() -> Program {
        Program { traits: Default::default(),
            types: vec![],
            functions: vec![Function { products: Vec::new(), borrow_from: None, borrowed_result: false,
                line: 1,
                col: 1,
                name: "f".into(),
                params: vec![],
                ret: "option".into(),
                effects: vec![],
                requires: vec![],
                ensures: vec![],
                body: vec![],
                ret_refine: None,
                tparams: vec![],
                foreign: None,
                cost: None, decreases: None, small_bound: None, x_auto: None, opaque: false, pred: false, lemma: false, ens_sym: false, attribute: None,
            }],
            refined: false,
            g9: None,
            explicit: None,
            uses_inout: None, contract_vec_slice: None,
            raw_entries: None,
            pkg_name: None,
            consts: Vec::new(), aliases: Vec::new(), methods: Vec::new(), impls: Vec::new(), closures: Default::default(),
        }
    }

    #[test]
    fn typed_float_records_and_text_preserve_raw_checks() {
        let mut prog = crate::parser::parse_source("
            pub struct Pair { x: f64, y: f64 }
            pub struct Flag { on: bool, n: i64 }
            pub struct Mixed { value: f64, code: i64 }
            pub fn pick(a: Pair, b: Flag, s: str) -> Pair
                requires len(s) == 7
            { return a; }
            pub fn mixed(a: f64) -> Mixed { return Mixed { value: a, code: 0 }; }
            pub fn score(s: str, x: f64) -> f64 requires len(s) == 7 { return x; }
        ").unwrap();
        crate::check::check(&mut prog).unwrap();
        let tt = new_tt(&prog);
        let f = &prog.functions[0];
        for target in [AbiTarget::SysV, AbiTarget::AppleArm64, AbiTarget::WinX64] {
            let (ir, binding) = float_entry(f, &tt, &mut Mod::new(), Some(&mut String::new()), target, false);
            let (raw, typed) = ir.split_once("\n\ndefine ").unwrap();
            let checks = ["icmp ugt i64 %n2", "@pruv_check_bool_field", "@pruv_check_utf8", "load %pruv_t_Flag", "@pick__pruv_entry"];
            for pair in checks.windows(2) {
                assert!(raw.find(pair[0]).unwrap() < raw.find(pair[1]).unwrap());
            }
            assert!(raw.contains("ptr %a0, ptr %a1") && raw.contains("ptr %out"));
            assert!(typed.contains("__typed(double %a0.0, double %a0.1, ptr %a1"));
            assert!(typed.contains("icmp ugt i64 %n2") && typed.contains("@pick__pruv_entry"));
            assert!(!typed.contains("pruv_check_") && binding.contains("pick__typed"));
            match target {
                AbiTarget::AppleArm64 => assert!(typed.starts_with("[2 x double] ")),
                AbiTarget::SysV => assert!(typed.starts_with("{ double, double } ")),
                AbiTarget::WinX64 => assert!(typed.starts_with("void ") && typed.contains("ptr %out")),
            }
            let (only, raw_binding) = float_entry(f, &tt, &mut Mod::new(), Some(&mut String::new()), target, true);
            assert_eq!(only, raw);
            assert!(!raw_binding.contains("__typed"));
            let (mixed, _) = float_entry(&prog.functions[1], &tt, &mut Mod::new(), None, target, false);
            assert!(!mixed.contains("__typed"));
            let score = &prog.functions[2];
            let (_, text) = float_entry(score, &tt, &mut Mod::new(), Some(&mut String::new()), target, false);
            assert!(text.contains("#[inline]\npub fn score(") && text.contains("score__typed"));
            let (_, c) = float_entry(score, &tt, &mut Mod::new(), Some(&mut String::new()), target, true);
            assert!(!c.contains("#[inline]") && !c.contains("__typed"));
        }
    }

    #[test]
    fn direct_typed_word_results_keep_raw_layout() {
        let mut prog = crate::parser::parse_source("
            pub struct Pair { a: i64, b: i64 }
            pub struct Span { a: usize, b: usize, c: usize }
            pub struct Narrow { x: i32, y: i32 }
            pub struct Four { a: i64, b: i64, c: i64, d: i64 }
            pub fn widen(p: Narrow) -> Four { return Four { a: i64(p.x), b: i64(p.y), c: 0, d: 1 }; }
            pub fn choose(x: Option<usize>) -> Option<usize> { return x; }
            pub fn pair() -> Pair { return Pair { a: 1, b: 2 }; }
            pub fn span() -> Span { return Span { a: 1, b: 2, c: 3 }; }
        ").unwrap();
        crate::check::check(&mut prog).unwrap();
        let tt = new_tt(&prog);
        for target in [AbiTarget::SysV, AbiTarget::AppleArm64, AbiTarget::WinX64] {
            for f in &prog.functions {
                let ir = crate::abi::abi_of(f, &tt, target, &mut Mod::new()).unwrap();
                let (raw, typed) = ir.split_once("\n\ndefine ").unwrap();
                assert!(raw.contains("ptr %out") && !typed.contains("%out"), "{ir}");
                if f.name == "choose" {
                    assert!(raw.contains("@pruv_panic_repr") && raw.contains("load i8"));
                    assert!(typed.contains("i64 %a.x.tag, i64 %a.x.value") && !typed.contains(" = load "));
                }
                if f.name == "widen" {
                    assert!(typed.contains("load %pruv_t_Narrow") && !typed.contains("trunc i64"));
                    assert!(raw.contains("trunc i64"));
                }
                if target == AbiTarget::WinX64 || matches!(f.name.as_str(), "span" | "widen") {
                    assert!(typed.starts_with("void ") && typed.contains("__typed(ptr sret("));
                } else {
                    let pair = if target == AbiTarget::AppleArm64 { "[2 x i64] " } else { "{ i64, i64 } " };
                    assert!(typed.starts_with(pair) && !typed.contains("store "));
                }
            }
        }
    }

    #[test]
    fn gen_llvm_for_targets() {
        let p = opt_prog();
        let (sys, b1) = gen_llvm(&p, false, false, 1000).unwrap_or_else(|e| panic!("{}", e));
        let (sys2, _) = gen_llvm_for(&p, false, false, 1000, AbiTarget::SysV).unwrap();
        assert_eq!(sys, sys2);
        assert!(sys.contains("define { i64, i64 } @pruv_abi_f()"));
        assert!(!sys.contains("target triple"));
        let (win, b2) = gen_llvm_for(&p, false, false, 1000, AbiTarget::WinX64).unwrap();
        let mut lines = win.lines();
        assert!(lines.next().unwrap().starts_with("target datalayout = \"e-m:w-p270:32:32"));
        assert_eq!(lines.next().unwrap(), "target triple = \"x86_64-pc-windows-msvc\"");
        assert_eq!(lines.next().unwrap(), "");
        assert!(win.contains("define void @pruv_abi_f(ptr sret({ i64, i64 }) align 8 %sret) {"));
        assert_eq!(b1, b2);
    }

    #[test]
    fn cdivrem_text() {
        let mut m = Mod::new();
        let t = cdivrem(&mut m, true);
        assert!(t.starts_with("define internal i128 @pruv_cdiv(i128 %a, i128 %b) {\nentry:\n  %z = icmp eq i128 %b, 0\n"));
        assert!(t.contains("icmp eq i128 %a, -170141183460469231731687303715884105728\n"));
        assert!(t.ends_with("  ret i128 %qq\n}\n"));
    }
}

/// P3 (FnGen::tail_fill): e has no call and does not name x
fn tail_pure(e: &Expr, x: &str) -> bool {
    match e {
        Expr::IntLit(_) | Expr::BoolLit(_) => true,
        Expr::Var(v) => v.name != x,
        Expr::Unary(u) => tail_pure(&u.operand, x),
        Expr::Binary(b) => tail_pure(&b.left, x) && tail_pure(&b.right, x),
        Expr::Index(i) => tail_pure(&i.array, x) && tail_pure(&i.index, x),
        _ => false,
    }
}

/// P5: the statements contain a `continue` that targets this loop (unlabeled at this nesting level, or by label).
fn continues_to(stmts: &[Stmt], label: &Option<String>, top: bool) -> bool {
    stmts.iter().any(|st| match st {
        Stmt::Continue(j) => match &j.label {
            None => top,
            Some(l) => label.as_deref() == Some(l.as_str()),
        },
        Stmt::If(x) => continues_to(&x.then, label, top) || continues_to(&x.els, label, top),
        Stmt::While(x) => continues_to(&x.body, label, false),
        Stmt::ForMap(x) => continues_to(&x.body, label, false),
        Stmt::Match(x) => x.arms.iter().any(|a| continues_to(&a.body, label, top)),
        _ => false,
    })
}
