//! LB2 ownership restrictions. The checker and verifier use the underlying value types.
use crate::ast::*;
use crate::check::{expr_ty, field_place, mentions, paths_overlap, place_root};
use crate::diagnostic::PruvError;
use crate::foreign_shim::{walk_expr, Node};
use crate::gtype::{bind_args, decl_owner, substitute, GType};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};

type Res<T> = Result<T, PruvError>;
pub(crate) type PlaceRoots = HashMap<(i64, i64), (String, Vec<String>)>;
pub(crate) type PlaceFunctions = HashMap<String, PlaceRoots>;

fn error(line: i64, col: i64, code: &str, message: &str) -> PruvError {
    PruvError::new("type", line, col, code, message, "")
}

fn signature(line: i64, col: i64) -> PruvError {
    error(
        line,
        col,
        "borrow_signature",
        "borrowed type or from-list is not allowed here",
    )
}

pub(crate) fn borrowing_struct(decl: &TypeDecl) -> bool {
    matches!(decl, TypeDecl::Struct(s) if s.fields.iter().any(|f| f.borrowed))
}

pub(crate) fn borrowing_decl(decl: &TypeDecl) -> bool {
    borrowing_struct(decl) || matches!(decl, TypeDecl::Enum(e) if e.borrowing)
}

fn contains_borrow(ty: &GType, structs: &HashSet<String>) -> bool {
    ty.name == "@ref"
        || structs.contains(&ty.name)
        || ty.args.iter().any(|t| contains_borrow(t, structs))
}

pub(crate) fn is_view_base(ty: &str) -> bool {
    crate::typeinfo::is_array_name(ty) || ty == "str"
}

/// Keep byte keys distinct from text through checking, monomorphization and emission.
pub(crate) fn table_key(k: &GType) -> Option<&'static str> {
    match k.view_base()?.name.as_str() {
        "str" => Some("string"),
        "array_u8" => Some("array_u8"),
        _ => None,
    }
}

fn key_table_type(ty: &str) -> Option<String> {
    let t = GType::from_key(ty);
    if t.owner.is_some() {
        return None;
    }
    let key = table_key(t.args.first()?)?;
    // the builtin spelling only (exact case, like the checker's type names)
    match (t.name.as_str(), t.args.as_slice()) {
        ("HashSet", [_]) => Some(format!("hashset<{key}>")),
        ("HashMap", [_, v, rest @ ..])
            if matches!(v.to_key().as_str(), "bool" | "f64") || v.int_width().is_some() =>
        {
            let suffix = match rest {
                [] => "",
                [h] if h.to_key() == "Fx" => ",Fx",
                _ => return None,
            };
            Some(format!("hashmap<{key},{}{suffix}>", v.to_key()))
        }
        _ => None,
    }
}

pub(crate) fn table_type(ty: &str) -> bool {
    ty.starts_with("hashmap<string,")
        || ty.starts_with("hashmap<array_u8,")
        || matches!(ty, "hashset<string>" | "hashset<array_u8>")
}

fn vec_string(ty: &str) -> bool {
    matches!(ty, "vec<string>" | "Vec<String>")
}

// Before normalization a [String] key source still has its array spelling.
fn string_source(ret: &str, ty: &str) -> bool {
    vec_string(ty) || table_type(ret) && matches!(ty, "array<String>" | "array<string>")
}

/// R-6g9-22 and R-6g9-23 lend read Vec<String> parameters as slices.
pub(crate) fn lends_string_vec(f: &Function, name: &str) -> bool {
    f.borrowed_result
        && (f.ret == "str"
            || is_option_str_view(&f.ret)
            || text_list_result(f)
            || table_type(&f.ret))
        && f.borrow_from
            .as_ref()
            .is_some_and(|from| from.iter().any(|n| n == name))
        && f.params
            .iter()
            .any(|p| p.name == name && string_source(&f.ret, &p.ty))
}

// The proof model retains Vec<String>. Only the outer vector owns storage.
pub(crate) fn text_list_result(f: &Function) -> bool {
    f.borrowed_result && f.ret == "vec<string>"
}

/// A typed entry owns only the outer vector. The logical element stays R.
pub(crate) fn record_list_result(f: &Function) -> Option<&str> {
    if !f.borrowed_result {
        return None;
    }
    f.ret
        .strip_prefix("vec<")?
        .strip_suffix('>')
        .filter(|t| !t.contains('<') && crate::typeinfo::is_user_type(t))
}

/// The checker and proof use Option<R>. The typed entry lends its payload.
pub(crate) fn record_result(f: &Function) -> Option<&str> {
    if !f.borrowed_result {
        return None;
    }
    f.ret
        .strip_prefix("option<")?
        .strip_suffix('>')
        .filter(|t| !t.contains('<') && crate::typeinfo::is_user_type(t))
}

pub(crate) fn read_text_list(p: &Param) -> bool {
    p.by_ref && p.ty == "vec<string>"
}

pub(crate) fn key_table(l: &Let) -> bool {
    l.borrowed && table_type(&l.ty)
}

pub(crate) fn key_call(c: &Call) -> bool {
    matches!(
        c.name.as_str(),
        "map_new"
            | "map_with_capacity"
            | "map_insert"
            | "map_get"
            | "map_lookup"
            | "map_contains"
            | "set_new"
            | "set_with_capacity"
            | "set_insert"
            | "set_contains"
            | "set_remove"
    ) && c
        .targs
        .as_ref()
        .and_then(|ts| ts.first())
        .and_then(table_key)
        .is_some()
}

fn table_args(c: &Call, ty: &str) -> bool {
    if !key_call(c) {
        return false;
    }
    let t = GType::from_key(ty);
    c.targs.as_ref().is_some_and(|args| {
        args.len() == t.args.len()
            && table_key(&args[0]) == Some(t.args[0].name.as_str())
            && args[1..] == t.args[1..]
    })
}

fn table_receiver(e: &Expr) -> Option<&str> {
    match e {
        Expr::Var(v) => Some(&v.name),
        Expr::Move(m) if m.fields.is_empty() => Some(&m.name),
        Expr::InoutArg(x) => place_root(&x.expr),
        _ => None,
    }
}

/// R-6g9-10: the element base of a view list, `str` or (L3-VB) `array_u8`.
fn view_list_base(t: &GType) -> Option<&'static str> {
    match t.view_base()?.name.as_str() {
        "str" => Some("str"),
        "array_u8" => Some("array_u8"),
        _ => None,
    }
}

/// R-6g9-10: the declared element base of a view list type `Vec<ref str>` / `Vec<ref [u8]>`.
fn view_list_type_base(ty: &str) -> Option<&'static str> {
    let parsed = GType::from_key(ty);
    if parsed.owner.is_none()
        && matches!(parsed.name.as_str(), "vec" | "Vec")
        && parsed.args.len() == 1
    {
        view_list_base(&parsed.args[0])
    } else {
        None
    }
}

/// A local list of references to plain record elements. Keep the logical Vec<R>
/// for proofs and distinguish its physical slots by the borrowed declaration.
pub(crate) fn is_record_view_list(s: &Let) -> bool {
    s.borrowed
        && s.ty.starts_with("vec<")
        && s.ty != "vec<string>"
        && matches!(&s.value, Expr::Call(c) if c.name == "vec_new")
}

fn record_list_type(ty: &str, records: &HashSet<String>) -> Option<String> {
    let t = GType::from_key(ty);
    match t.args.as_slice() {
        [arg]
            if matches!(t.name.as_str(), "Vec" | "vec")
                && t.owner.is_none()
                && arg.name == "@ref"
                && arg.args.len() == 1
                && records.contains(&arg.args[0].name) =>
        {
            struct_ref(&arg.to_key(), records)
        }
        _ => None,
    }
}

/// R-6g9-18: the element struct of a document list type `Vec<B>` (B a borrowing struct, one level).
pub(crate) fn doc_list_elem<'a>(ty: &str, structs: &'a HashSet<String>) -> Option<&'a String> {
    let parsed = GType::from_key(ty);
    if parsed.owner.is_none()
        && matches!(parsed.name.as_str(), "vec" | "Vec")
        && parsed.args.len() == 1
        && parsed.args[0].args.is_empty()
        && parsed.args[0].owner.is_none()
    {
        structs.get(&parsed.args[0].name)
    } else {
        None
    }
}

/// R-6g9-18: `vec_new::<B>()` naming the declared element B.
fn doc_list_new(e: &Expr, elem: &str) -> bool {
    matches!(e, Expr::Call(c) if c.name == "vec_new" && c.args.is_empty()
        && matches!(c.targs.as_deref(), Some([t]) if t.args.is_empty() && t.owner.is_none() && t.name == elem))
}

/// R-6g9-10: the element base (`str` or `array_u8`) of a view-list operation's type argument `ref str` / `ref [u8]`.
pub(crate) fn view_list_targ(targs: &Option<Vec<GType>>) -> Option<&'static str> {
    match targs.as_deref() {
        Some([t]) => view_list_base(t),
        _ => None,
    }
}

/// R-6g9-10: the element type argument `ref str` or `ref [u8]` of a view-list operation.
pub(crate) fn is_view_list_targ(targs: &Option<Vec<GType>>) -> bool {
    view_list_targ(targs).is_some()
}

/// R-6g9-10: a view list after `prepare` (a borrowed `let` of type `vec<string>`).
pub(crate) fn is_view_list(s: &Let) -> bool {
    // LG7-5 (R-6e-22b): a `ref Vec<String>` row local is borrowed `vec<string>` too, but never starts as `vec_new`
    s.borrowed && s.ty == "vec<string>" && matches!(&s.value, Expr::Call(c) if c.name == "vec_new")
}

/// L3-VB: a view list of `[u8]` views. Its `vec_new::<ref [u8]>()` keeps the element type argument (the checker
/// models both lists as `vec<string>`, whose element bytes carry no UTF-8 fact).
pub(crate) fn is_byte_view_list(s: &Let) -> bool {
    is_view_list(s)
        && matches!(&s.value, Expr::Call(c) if view_list_targ(&c.targs) == Some("array_u8"))
}

pub(crate) fn is_view_wrapper(ty: &str) -> bool {
    (ty.starts_with("option<") || ty.starts_with("result<"))
        && GType::from_key(ty).view_payload().is_some()
}

/// SD-LANG-30 (R-6e-31l): `Option<ref str>`, the view of an `Option<String>` place
pub(crate) fn is_option_str_view(ty: &str) -> bool {
    ty == "option<@ref<str>>"
}

/// R-6f-7: optional borrowed byte/text views use a tagged descriptor at the entry.
pub(crate) fn option_view_result(ty: &str) -> bool {
    is_option_str_view(ty) || ty == "option<@ref<array_u8>>"
}

/// SD-LANG-30 (R-6e-31l): a `let o: Option<ref str> = P` whose source is an `Option<String>` place
pub(crate) fn option_str_place_view(s: &Let) -> bool {
    s.borrowed
        && is_option_str_view(&s.ty)
        && expr_ty(&s.value).as_deref() == Some("option<string>")
}

pub(crate) fn uses_view_wrappers(f: &Function) -> bool {
    let mut found = is_view_wrapper(&f.ret) || f.params.iter().any(|p| is_option_str_view(&p.ty));
    crate::foreign_shim::walk_stmts(&f.body, &mut |node| {
        if let Node::Expr(e) = node {
            found |= expr_ty(e).as_deref().is_some_and(is_view_wrapper);
        }
    });
    found
}

fn annotation(
    ty: &mut String,
    line: i64,
    col: i64,
    permitted: bool,
    wrapper: bool,
    structs: &HashSet<String>,
) -> Res<bool> {
    let parsed = GType::from_key(ty);
    if permitted {
        if let Some(base) = parsed.view_base() {
            *ty = base.to_key();
            return Ok(true);
        }
        if wrapper && parsed.view_payload().is_some() {
            return Ok(true);
        }
    }
    if contains_borrow(&parsed, structs) {
        Err(signature(line, col))
    } else {
        Ok(false)
    }
}

/// SD-LANG-16 (R-6g9-21): a plain user type key (a struct a `ref S` local may borrow)
fn struct_key(ty: &str) -> bool {
    let parsed = GType::from_key(ty);
    parsed.args.is_empty() && parsed.owner.is_none() && crate::typeinfo::is_user_type(&parsed.name)
}

/// SD-LANG-16 (R-6g9-21): the struct of a `ref S` type key when S is a non-generic, non-borrowing user struct.
/// LG7-5 (R-6e-22b): `ref Vec<T>` in source spelling (the row local of a two-level vector).
fn row_ref(ty: &str) -> bool {
    GType::try_from_key(ty)
        .is_ok_and(|t| t.name == "@ref" && t.args.first().is_some_and(|b| b.name == "Vec"))
}

fn struct_ref(ty: &str, records: &HashSet<String>) -> Option<String> {
    let parsed = GType::from_key(ty);
    match parsed.args.as_slice() {
        [base]
            if parsed.name == "@ref"
                && parsed.owner.is_none()
                && base.args.is_empty()
                && base.owner.is_none()
                && records.contains(&base.name) =>
        {
            Some(base.name.clone())
        }
        // LG7-5 (R-6e-22b): `ref Vec<T>`, a row of `Vec<Vec<T>>` borrowed in place like a record element
        // (source spelling here: the let type is resolved after this pass)
        [base]
            if parsed.name == "@ref"
                && parsed.owner.is_none()
                && base.owner.is_none()
                && base.name == "Vec"
                && matches!(base.args.as_slice(), [e] if e.owner.is_none() && e.args.is_empty()
                && matches!(e.name.as_str(), "i64" | "bool" | "String")) =>
        {
            Some(base.to_key())
        }
        _ => None,
    }
}

fn prepare_block(
    body: &mut [Stmt],
    permitted: bool,
    structs: &HashSet<String>,
    enums: &HashSet<String>,
    records: &HashSet<String>,
    entry_params: &[Param],
) -> Res<()> {
    for st in body {
        match st {
            // R-6-5b: `ghost let g = inout x` is not a borrow; the ghost check rejects it
            Stmt::Let(s) if s.ghost && matches!(&s.value, Expr::InoutArg(_)) => {}
            // SD-LANG-16 (R-6g9-21): `let d: ref S = <place>` borrows a struct place read-only (Rust `&S`)
            Stmt::Let(s) if !s.is_place() && struct_ref(&s.ty, records).is_some() => {
                if !permitted || s.mutable {
                    return Err(error(
                        s.line,
                        s.col,
                        "borrow_signature",
                        "a ref struct local is an immutable local of a non-generic function",
                    ));
                }
                // the source is a place (a name or a field path) or a `vec_get` element; a temporary has no owner
                let place = |e: &Expr| crate::check::place_root(e).is_some();
                // Record slice subscripts become vec_get only after signature normalization.
                let slice = matches!(&s.value, Expr::Index(i) if matches!(&*i.array, Expr::Var(v)
                    if entry_params.iter().any(|p| p.name == v.name && !p.take && p.mode_pos.is_none() && !p.by_ref
                        && p.ty.starts_with("array<") && GType::from_key(&p.ty).array_elem().is_some_and(|t| records.contains(&t.name)))));
                if !(place(&s.value)
                    || slice
                    || matches!(&s.value, Expr::Call(c) if c.name == "vec_get" && c.args.first().is_some_and(place)))
                {
                    return Err(error(
                        s.line,
                        s.col,
                        "borrow_signature",
                        "a ref struct local borrows a name, a field path or a vec_get element",
                    ));
                }
                // LG7-5 (R-6e-22b): a `ref Vec<T>` local is a row read in place, `vec_get::<Vec<T>>(rows, i)` only
                if row_ref(&s.ty)
                    && !matches!(&s.value, Expr::Call(c) if c.name == "vec_get"
                    && c.targs.as_deref().is_some_and(|t| matches!(t, [r] if r.name == "Vec")))
                {
                    return Err(error(
                        s.line,
                        s.col,
                        "borrow_signature",
                        "a ref Vec<T> local borrows a row: vec_get::<Vec<T>>(rows, i)",
                    ));
                }
                s.ty = struct_ref(&s.ty, records).unwrap();
                s.borrowed = true;
            }
            Stmt::Let(s) if permitted && !s.is_place() && key_table_type(&s.ty).is_some() => {
                s.ty = key_table_type(&s.ty).unwrap();
                s.borrowed = true;
            }
            // R-6g9-10: a local `Vec<ref str>` is a view list: `vec<string>` to the checker and the verifier (they see the
            // text of its elements), `Vec<&str>` in Rust; `borrowed` marks it.
            Stmt::Let(s) if permitted && !s.is_place() && view_list_type_base(&s.ty).is_some() => {
                // L3-VB: the `vec_new` type argument names the same element as the declaration
                let base = view_list_type_base(&s.ty);
                if let Expr::Call(c) = &s.value {
                    if c.name == "vec_new"
                        && view_list_targ(&c.targs).is_some_and(|b| Some(b) != base)
                    {
                        return Err(signature(c.line, c.col));
                    }
                }
                // R-6g9-10: a view list starts empty (LG7-5: this keeps it apart from a `ref Vec<String>` row local)
                if !matches!(&s.value, Expr::Call(c) if c.name == "vec_new") {
                    let v = &s.value;
                    return Err(error(
                        v.line(),
                        v.col(),
                        "borrow_signature",
                        "a Vec<ref str> local starts as vec_new::<ref str>()",
                    ));
                }
                s.ty = "vec<string>".into();
                s.borrowed = true;
            }
            Stmt::Let(s)
                if permitted && !s.is_place() && record_list_type(&s.ty, records).is_some() =>
            {
                let record = record_list_type(&s.ty, records).unwrap();
                if !matches!(&s.value, Expr::Call(c) if c.name == "vec_new" && c.args.is_empty()
                    && matches!(c.targs.as_deref(), Some([arg]) if struct_ref(&arg.to_key(), records).as_ref() == Some(&record)))
                {
                    return Err(signature(s.line, s.col));
                }
                s.ty = format!("vec<{record}>");
                s.borrowed = true;
            }
            // R-6g9-18: `let mut v: Vec<B> = vec_new::<B>()` is a document list.
            Stmt::Let(s)
                if permitted
                    && !s.is_place()
                    && s.mutable
                    && doc_list_elem(&s.ty, structs)
                        .is_some_and(|b| !enums.contains(b) && doc_list_new(&s.value, b)) => {}
            // SD-LANG-30 (R-6e-31l): an immutable `let o: Option<str> = P` of a place is the `Option<ref str>` view
            Stmt::Let(s)
                if permitted
                    && !s.is_place()
                    && !s.mutable
                    && s.ty == "option<str>"
                    && crate::check::place_root(&s.value).is_some() =>
            {
                s.ty = "option<@ref<str>>".into();
                s.borrowed = true;
            }
            Stmt::Let(s) if !s.is_place() => {
                // R-6g9-6: mutability is allowed for a borrowing struct, but not for a ref local.
                if !(permitted && structs.contains(&s.ty) && (!s.mutable || !enums.contains(&s.ty)))
                {
                    let allow = permitted
                        && (!s.mutable
                            || is_option_str_view(&s.ty)
                                && matches!(&s.value, Expr::Ctor(c) if c.name == "None"));
                    s.borrowed = annotation(&mut s.ty, s.line, s.col, allow, true, structs)?;
                }
            }
            Stmt::If(s) => {
                prepare_block(
                    &mut s.then,
                    permitted,
                    structs,
                    enums,
                    records,
                    entry_params,
                )?;
                prepare_block(&mut s.els, permitted, structs, enums, records, entry_params)?;
            }
            Stmt::While(s) => prepare_block(
                &mut s.body,
                permitted,
                structs,
                enums,
                records,
                entry_params,
            )?,
            Stmt::ForMap(s) => prepare_block(
                &mut s.body,
                permitted,
                structs,
                enums,
                records,
                entry_params,
            )?,
            Stmt::Match(s) => {
                for a in &mut s.arms {
                    prepare_block(
                        &mut a.body,
                        permitted,
                        structs,
                        enums,
                        records,
                        entry_params,
                    )?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// LG7-4 (R-6g9-24): the record owns heap storage (a String, array, collection or owned Option payload, directly or
/// through nested records), so it is not Copy and is lent by reference; the same test as check.rs compute_extended
fn owns_storage(
    ty: &str,
    declarations: &HashMap<&str, &StructDecl>,
    seen: &mut HashSet<String>,
) -> bool {
    let t = GType::from_key(ty);
    // This pass runs before norm_type. Respect user declarations with
    // collection spellings when looking through the source fields.
    if t.is_array()
        || t.is_collection()
        || t.has_owned_value()
        || t.owner.is_none()
            && !declarations.contains_key(t.name.as_str())
            && matches!(
                t.name.as_str(),
                "String" | "Vec" | "VecDeque" | "HashSet" | "HashMap"
            )
    {
        return true;
    }
    if t.name == "option" && t.args.len() == 1 {
        return owns_storage(&t.args[0].to_key(), declarations, seen);
    }
    if !seen.insert(t.name.clone()) {
        return false;
    }
    declarations.get(t.name.as_str()).is_some_and(|d| {
        d.fields
            .iter()
            .any(|f| owns_storage(&f.ty, declarations, seen))
    })
}

fn owned_buffer_path(
    ty: &str,
    path: &str,
    declarations: &HashMap<&str, &StructDecl>,
    borrowing: &HashSet<String>,
    text: bool,
) -> Option<()> {
    let mut ty = GType::from_key(ty);
    for (i, name) in path.split('.').enumerate() {
        if ty.owner.is_some() || (i > 0 && borrowing.contains(&ty.name)) {
            return None;
        }
        let decl = declarations.get(ty.name.as_str())?;
        let field = decl.fields.iter().find(|f| f.name == name && !f.borrowed)?;
        let args = bind_args(&decl_owner(&ty.name), decl.tparams.len(), &ty.args).ok()?;
        ty = substitute(&GType::from_key(&field.ty), &args);
    }
    // LG7-4 (R-6g9-24): `text`: a `ref str` result of a read record parameter may lend one owned String field
    (is_view_base(&ty.to_key())
        || text
            && ty.owner.is_none()
            && (matches!(ty.name.as_str(), "string" | "String")
                || matches!(ty.to_key().as_str(), "option<string>" | "option<String>")))
    .then_some(())
}

pub(crate) fn prepare(prog: &mut Program, hosts: &[bool]) -> Res<()> {
    let structs: HashSet<String> = prog
        .types
        .iter()
        .filter_map(|d| match d {
            TypeDecl::Struct(s)
                if s.fields
                    .iter()
                    .any(|f| GType::from_key(&f.ty).name == "@ref") =>
            {
                Some(s.name.clone())
            }
            _ => None,
        })
        .collect();
    let enums: HashSet<String> = prog
        .types
        .iter()
        .filter_map(|d| match d {
            TypeDecl::Enum(e)
                if e.tparams.is_empty()
                    && e.variants
                        .iter()
                        .flat_map(|v| &v.fields)
                        .any(|f| structs.contains(&f.ty)) =>
            {
                Some(e.name.clone())
            }
            _ => None,
        })
        .collect();
    let borrowing = structs.union(&enums).cloned().collect();
    // SD-LANG-16 (R-6g9-21): the user structs a `ref S` parameter or local may borrow
    let records: HashSet<String> = prog
        .types
        .iter()
        .filter_map(|d| match d {
            TypeDecl::Struct(s)
                if !s.is_handle() && s.tparams.is_empty() && !structs.contains(&s.name) =>
            {
                Some(s.name.clone())
            }
            _ => None,
        })
        .collect();
    // GAPFIX-32 (R-6g9-21): a read `ref E` parameter of a non-generic user enum that holds no borrowed field, payload
    // or fieldless (hand Rust `f: &E`), is the same read borrow as `ref S`
    let param_records: HashSet<String> = records
        .iter()
        .cloned()
        .chain(prog.types.iter().filter_map(|d| match d {
            TypeDecl::Enum(e) if e.tparams.is_empty() && !enums.contains(&e.name) => {
                Some(e.name.clone())
            }
            _ => None,
        }))
        .collect();
    for d in &mut prog.types {
        match d {
            TypeDecl::Struct(s) => {
                for f in &mut s.fields {
                    if !(s.tparams.is_empty()
                        && structs.contains(&s.name)
                        && structs.contains(&f.ty))
                    {
                        f.borrowed = annotation(
                            &mut f.ty,
                            f.line,
                            f.col,
                            s.tparams.is_empty(),
                            false,
                            &borrowing,
                        )?;
                    }
                }
            }
            TypeDecl::Enum(e) => {
                e.borrowing = enums.contains(&e.name);
                for v in &mut e.variants {
                    for f in &mut v.fields {
                        if e.borrowing && structs.contains(&f.ty) {
                            continue;
                        }
                        annotation(&mut f.ty, f.line, f.col, false, false, &borrowing)?;
                    }
                }
            }
        }
    }
    let declarations: HashMap<_, _> = prog
        .types
        .iter()
        .filter_map(|d| match d {
            TypeDecl::Struct(s) => Some((s.name.as_str(), s)),
            _ => None,
        })
        .collect();
    for (i, f) in prog.functions.iter_mut().enumerate() {
        if f.foreign.is_some()
            && (f.borrow_from.is_some() || contains_borrow(&GType::from_key(&f.ret), &borrowing))
        {
            let handle = |ty: &str| declarations.get(ty).is_some_and(|s| s.is_handle());
            if let Some([name]) = f.borrow_from.as_deref() {
                let owner = handle(&f.ret) || f.scoped_option().is_some_and(handle);
                if f.trusted()
                    && f.tparams.is_empty()
                    && name != "host"
                    && (owner || f.ret == "@ref<str>" || is_option_str_view(&f.ret))
                    && f.params.iter().any(|p| {
                        &p.name == name
                            && handle(&p.ty)
                            && !p.take
                            && !p.by_ref
                            && (p.mode_pos.is_none() || owner)
                    })
                {
                    f.borrowed_result = f.ret == "@ref<str>" || is_option_str_view(&f.ret);
                    if f.ret == "@ref<str>" {
                        f.ret = "str".into();
                    }
                    continue;
                }
            }
            if f.ret != "@ref<str>"
                || !f
                    .borrow_from
                    .as_ref()
                    .is_some_and(|names| names == &["host"])
                || !f.effects.iter().any(|e| e == "io")
                || !f.params.iter().all(|p| {
                    p.name != "host"
                        && (p.ty == "bool"
                            || crate::intwidth::of(&p.ty).is_some_and(|w| !w.is_char()))
                })
            {
                return Err(error(
                    f.line,
                    f.col,
                    "foreign_signature",
                    "a host view needs scalar parameters and ref str from(host) ! io",
                ));
            }
            f.ret = "str".into();
            f.borrowed_result = true;
            continue;
        }
        if f.borrow_from
            .as_ref()
            .is_some_and(|names| names.iter().any(|n| n == "host"))
        {
            return Err(signature(f.line, f.col));
        }
        let host = hosts.get(i).copied().unwrap_or(false);
        let permitted = f.tparams.is_empty() && f.foreign.is_none() && !host;
        // R-6f-7 (LG-3): a non-generic root host entry may return `ref str` / `ref [u8]` borrowed from its direct read
        // `str` / `[u8]` parameters (Rust `&'a str` tied to `&'a` arguments), and (GAPFIX-14a S4d) `ref [u16]` borrowed
        // from its direct read `[u16]` parameters; every other position stays banned.
        let list_result =
            host && f.ret.contains("@ref") && view_list_type_base(&f.ret) == Some("str");
        let host_view = host
            && f.tparams.is_empty()
            && f.foreign.is_none()
            && (matches!(
                f.ret.as_str(),
                "@ref<str>" | "@ref<array_u8>" | "@ref<array_u16>"
            ) || list_result
                || option_view_result(&f.ret));
        let host_text = host
            && f.foreign.is_none()
            && f.tparams.is_empty()
            && prog.raw_entries.as_deref() != Some("c")
            && f.params.iter().all(|p| p.mode_pos.is_none());
        let read_lists = permitted && f.borrow_from.is_none();
        // A unit result leaves the existing from-clause free to describe one output list.
        // Resolve it before erasing the element type, keeping result loans separate.
        if let Some(out) = f.params.iter().position(|p| {
            p.mode_pos.is_some()
                && p.ty.contains("@ref")
                && view_list_type_base(&p.ty) == Some("str")
        }) {
            let Some([source]) = f.borrow_from.as_deref() else {
                return Err(signature(f.line, f.col));
            };
            let Some(index) = f.params.iter().position(|p| {
                &p.name == source && p.ty == "str" && !p.take && p.mode_pos.is_none()
            }) else {
                return Err(signature(f.line, f.col));
            };
            if !f.tparams.is_empty()
                || f.foreign.is_some()
                || f.ret != "unit"
                || f.params[out].mode_pos.is_none()
                || f.params[out].take
                || host && prog.raw_entries.is_some()
            {
                return Err(signature(f.line, f.col));
            }
            f.params[out].ty = "vec<string>".into();
            f.params[out].view_source = Some(index);
            f.borrow_from = None;
        }
        for p in &mut f.params {
            if read_lists
                && !p.take
                && p.mode_pos.is_none()
                && p.ty.contains("@ref")
                && view_list_type_base(&p.ty) == Some("str")
            {
                p.ty = "vec<string>".into();
                p.by_ref = true;
                continue;
            }
            // An optional record reference has the logical value of a read Option<R>.
            if host_text && !p.take {
                if let Some(base) = p
                    .ty
                    .strip_prefix("option<@ref<")
                    .and_then(|t| t.strip_suffix(">>"))
                    .filter(|t| {
                        records.contains(*t) && owns_storage(t, &declarations, &mut HashSet::new())
                    })
                {
                    // The logical type erases the reference. Do not let the option
                    // itself be copied, returned or passed to an owned Option<R> slot.
                    if !only_matched(&f.body, &p.name)
                        || f.requires
                            .iter()
                            .chain(&f.ensures)
                            .chain(&f.decreases)
                            .chain(&f.cost)
                            .any(|e| crate::check::mentions(e, &p.name))
                    {
                        return Err(signature(f.line, f.col));
                    }
                    p.ty = format!("option<{base}>");
                    p.by_ref = true;
                    continue;
                }
            }
            if (permitted || host_text)
                && !p.take
                && p.mode_pos.is_none()
                && is_option_str_view(&p.ty)
            {
                continue;
            }
            if let Some(ty) = key_table_type(&p.ty) {
                if !permitted || p.take || p.mode_pos.is_some() {
                    return Err(signature(f.line, f.col));
                }
                p.ty = ty;
                p.borrowed_keys = true;
                continue;
            }
            // SD-LANG-16 (R-6g9-21): a read `ref S` parameter of a plain user struct is a read parameter that Rust
            // passes as `&S`; the checker and the verifier see `S`.
            // LG7-5 (R-6e-22b): `ref Vec<T>` is a row local only; a read `Vec<T>` parameter is already a borrow
            if row_ref(&p.ty) {
                return Err(error(f.line, f.col, "borrow_signature", "a ref Vec<T> is a local bound to a row; a read Vec<T> parameter is already borrowed"));
            }
            if let Some(base) = struct_ref(&p.ty, &param_records) {
                // GAPFIX-14a S4a: a root host entry takes a read `ref S` too (hand `pub fn plan(facts: &SlotFacts)`)
                // (GAPFIX-32: a `ref E` enum parameter is not a host entry parameter: the bindings have no borrowed enum form)
                let entry_ok =
                    host && f.tparams.is_empty() && f.foreign.is_none() && records.contains(&base);
                if !(permitted || entry_ok) || p.take || p.mode_pos.is_some() {
                    return Err(error(f.line, f.col, "borrow_signature", "a ref struct or enum parameter is a read parameter of a non-generic function"));
                }
                p.ty = base;
                p.by_ref = true;
                continue;
            }
            // A read-only ref [u16] parameter has the same lifetime as a plain read parameter.
            let read_u16_view =
                permitted && !p.take && p.mode_pos.is_none() && p.ty == "@ref<array_u16>";
            // R-6g9-6: borrowing structs may be inout parameters.
            // R-6g9-18: a read `Vec<B>` parameter is a document list.
            let doc_list = permitted
                && !p.take
                && p.mode_pos.is_none()
                && doc_list_elem(&p.ty, &structs).is_some();
            if !doc_list
                && !(permitted
                    && borrowing.contains(&p.ty)
                    && !p.take
                    && (!enums.contains(&p.ty) || p.mode_pos.is_none()))
            {
                annotation(&mut p.ty, f.line, f.col, read_u16_view, false, &borrowing)?;
            }
        }
        if let Some(record) = record_list_type(&f.ret, &records) {
            let Some([source]) = f.borrow_from.as_deref() else {
                return Err(signature(f.line, f.col));
            };
            if !host_text
                || f.cost.is_some()
                || f.params.iter().any(|p| p.take)
                || !owns_storage(&record, &declarations, &mut HashSet::new())
                || !f.params.iter().any(|p| {
                    &p.name == source
                        && (p.ty == format!("Vec<{record}>")
                            || records.contains(&p.ty)
                                && owns_storage(&p.ty, &declarations, &mut HashSet::new()))
                })
            {
                return Err(signature(f.line, f.col));
            }
            f.ret = format!("vec<{record}>");
            f.borrowed_result = true;
            prepare_block(&mut f.body, true, &borrowing, &enums, &records, &f.params)?;
            continue;
        }
        if let Some(base) = f
            .ret
            .strip_prefix("option<@ref<")
            .and_then(|t| t.strip_suffix(">>"))
            .filter(|t| records.contains(*t) && owns_storage(t, &declarations, &mut HashSet::new()))
        {
            // A typed host entry may project a read record or a record vector
            // element. No internal call may erase the result's loan.
            let Some([source]) = f.borrow_from.as_deref() else {
                return Err(signature(f.line, f.col));
            };
            if !host_text
                || f.cost.is_some()
                || f.params.iter().any(|p| p.take)
                || !f.params.iter().any(|p| {
                    &p.name == source
                        && records.contains(&p.ty)
                        && owns_storage(&p.ty, &declarations, &mut HashSet::new())
                })
            {
                return Err(signature(f.line, f.col));
            }
            f.ret = format!("option<{base}>");
            f.borrowed_result = true;
            prepare_block(&mut f.body, true, &borrowing, &enums, &records, &f.params)?;
            continue;
        }
        if host_view {
            // R-6f-7: `from` is non-empty, distinct, and names only direct read `str` / `[u8]` parameters (no field
            // path, no `inout`, `take`, state or borrowing-struct parameter), even when only a literal is returned.
            let names = f.borrow_from.as_deref().unwrap_or(&[]);
            let direct = |n: &String| {
                f.params.iter().any(|p| {
                    &p.name == n
                        && !p.take
                        && p.mode_pos.is_none()
                        && !p.by_ref
                        && if vec_string(&p.ty) {
                            (list_result || is_option_str_view(&f.ret) || f.ret == "@ref<str>")
                                && f.params.iter().all(|q| !q.take && q.mode_pos.is_none())
                        } else if f.ret == "@ref<array_u16>" {
                            p.ty == "array_u16"
                        } else {
                            matches!(p.ty.as_str(), "str" | "array_u8")
                        }
                })
            };
            if names.is_empty()
                || names
                    .iter()
                    .enumerate()
                    .any(|(k, n)| names[..k].contains(n) || !direct(n))
            {
                return Err(error(f.line, f.col, "borrow_signature",
                    "a host entry view result borrows only from direct read str / [u8] parameters (a ref [u16] result: [u16] parameters): from(p1, .., pn)"));
            }
            if list_result {
                f.ret = "vec<string>".into();
            } else if !option_view_result(&f.ret) {
                f.ret = f.ret["@ref<".len()..f.ret.len() - 1].to_string();
            }
            f.borrowed_result = true;
            prepare_block(&mut f.body, true, &borrowing, &enums, &records, &f.params)?;
            continue;
        }
        // GAPFIX-18 (LMAPVZ-G2): `-> ref str` with no from list whose every return is a string literal borrows nothing:
        // it is the R-6g9-19 static text fn (Rust `-> &'static str`), spelled with the view type
        if permitted
            && f.ret == "@ref<str>"
            && f.borrow_from.is_none()
            && !f.effects.iter().any(|e| e == "alloc")
        {
            f.ret = "str".into();
            if crate::codegen::static_str_fn(f) {
                prepare_block(&mut f.body, true, &borrowing, &enums, &records, &f.params)?;
                continue;
            }
            f.ret = "@ref<str>".into();
        }
        if permitted && key_table_type(&f.ret).is_some() {
            f.ret = key_table_type(&f.ret).unwrap();
            f.borrowed_result = true;
        } else if !(permitted && borrowing.contains(&f.ret)) {
            f.borrowed_result = annotation(&mut f.ret, f.line, f.col, permitted, true, &borrowing)?;
        }
        let borrowed_result = f.borrowed_result || borrowing.contains(&f.ret);
        match &f.borrow_from {
            Some(names) if borrowed_result && !names.is_empty() => {
                for (i, name) in names.iter().enumerate() {
                    if names[..i].contains(name) {
                        return Err(signature(f.line, f.col));
                    }
                    let (root, path) = name
                        .split_once('.')
                        .map_or((name.as_str(), None), |(root, path)| (root, Some(path)));
                    let Some(p) = f.params.iter().find(|p| p.name == root) else {
                        return Err(signature(f.line, f.col));
                    };
                    if let Some(path) = path {
                        if p.take
                            || p.mode_pos.is_some()
                            || names.contains(&p.name)
                            || owned_buffer_path(
                                &p.ty,
                                path,
                                &declarations,
                                &structs,
                                permitted
                                    && (f.ret == "str" || is_option_str_view(&f.ret))
                                    && records.contains(&p.ty),
                            )
                            .is_none()
                        {
                            return Err(signature(f.line, f.col));
                        }
                        continue;
                    }
                    let read_vec =
                        (f.ret == "str" || is_option_str_view(&f.ret) || table_type(&f.ret))
                            && string_source(&f.ret, &p.ty)
                            && p.mode_pos.is_none();
                    // LG7-4 (R-6g9-24): a `ref str` result of a non-generic internal fn may view an owned String
                    // field (or a read-matched `Option<String>` field's payload) of a read record parameter
                    // (`a: S` or `a: ref S`); hand `fn f<'a>(a: &'a S) -> &'a str`
                    // A record with no String storage is a Copy value passed by value; it has no text to lend
                    let read_record = permitted
                        && (f.ret == "str"
                            || is_option_str_view(&f.ret)
                            || f.ret == "hashset<string>")
                        && records.contains(&p.ty)
                        && p.mode_pos.is_none()
                        && owns_storage(&p.ty, &declarations, &mut HashSet::new());
                    if p.take
                        || !(is_view_base(&p.ty)
                            || read_vec
                            || read_record
                            || (borrowing.contains(&p.ty) && p.mode_pos.is_none()))
                    {
                        return Err(signature(f.line, f.col));
                    }
                }
                let inouts: Vec<&String> = names
                    .iter()
                    .filter(|n| {
                        f.params
                            .iter()
                            .any(|p| p.name == **n && p.mode_pos.is_some())
                    })
                    .collect();
                if let Some(e) = f
                    .ensures
                    .iter()
                    .find(|e| inouts.iter().any(|n| mentions(e, n)))
                {
                    return Err(signature(e.line(), e.col()));
                }
            }
            // 4.4zh-FL: an empty from() list declares a borrowing-enum result that holds no loans (a free lifetime).
            Some(names) if names.is_empty() && permitted && enums.contains(&f.ret) => {}
            None if !borrowed_result => {}
            _ => return Err(signature(f.line, f.col)),
        }
        prepare_block(
            &mut f.body,
            f.tparams.is_empty(),
            &borrowing,
            &enums,
            &records,
            &f.params,
        )?;
    }
    let functions = prog
        .functions
        .iter()
        .map(|f| (f.name.as_str(), f))
        .collect();
    let has_read_lists = prog
        .functions
        .iter()
        .any(|f| f.params.iter().any(read_text_list));
    for f in &prog.functions {
        let mut names: HashMap<_, _> = f
            .params
            .iter()
            .filter(|p| p.borrowed_keys)
            .map(|p| (p.name.clone(), TableBinding::read(&p.ty)))
            .collect();
        let mut contract_names = names.clone();
        if f.borrowed_result && table_type(&f.ret) {
            contract_names.insert("result".into(), TableBinding::read(&f.ret));
        }
        for e in f.requires.iter().chain(&f.ensures) {
            table_uses(e, &contract_names, &functions)?;
        }
        for e in f.decreases.iter().chain(&f.cost) {
            table_uses(e, &names, &functions)?;
        }
        // A view list has a unique declaration. Keep its logical type distinct at calls.
        let mut text_lists = HashSet::new();
        if has_read_lists {
            text_lists.extend(
                f.params
                    .iter()
                    .filter(|p| read_text_list(p) || p.view_source.is_some())
                    .map(|p| p.name.clone()),
            );
            crate::foreign_shim::walk_stmts(&f.body, &mut |n| {
                if let Node::Let(l) = n {
                    if is_view_list(l) && !is_byte_view_list(l) {
                        text_lists.insert(l.name.clone());
                    }
                }
            });
        }
        // A lent Vec slice can be forwarded to another lent slice parameter.
        let mut bad = None;
        let mut visit = |n: Node<'_>| {
            let Node::Expr(Expr::Call(c)) = n else { return };
            let Some(callee) = functions.get(c.name.as_str()) else {
                return;
            };
            // A list result must not re-enter the program as an owned Vec<String>.
            if record_result(callee).is_some()
                || record_list_result(callee).is_some()
                || text_list_result(callee)
                || callee
                    .params
                    .iter()
                    .any(|p| p.by_ref && p.ty.starts_with("option<"))
            {
                bad = Some((c.line, c.col));
            }
            for (i, a) in c.args.iter().enumerate() {
                if has_read_lists
                    && callee.params.get(i).is_some_and(read_text_list)
                    && !matches!(a, Expr::Var(v) if text_lists.contains(&v.name))
                {
                    bad = Some((a.line(), a.col()));
                }
                if let Expr::Var(v) = a {
                    if bad.is_none()
                        && lends_string_vec(f, &v.name)
                        && !callee
                            .params
                            .get(i)
                            .is_some_and(|q| lends_string_vec(callee, &q.name))
                    {
                        bad = Some((v.line, v.col));
                    }
                }
            }
        };
        crate::foreign_shim::walk_stmts(&f.body, &mut visit);
        for e in f
            .requires
            .iter()
            .chain(&f.ensures)
            .chain(&f.decreases)
            .chain(&f.cost)
        {
            walk_expr(e, &mut visit);
        }
        if let Some((line, col)) = bad {
            return Err(signature(line, col));
        }
        check_tables(&f.body, &mut names, f, &functions)?;
    }
    Ok(())
}

fn only_matched(body: &[Stmt], name: &str) -> bool {
    body.iter().all(|st| {
        let direct =
            matches!(st, Stmt::Match(m) if matches!(&m.scrutinee, Expr::Var(v) if v.name == name));
        let mut valid = true;
        let mut nested = true;
        walk_statement(
            st,
            &mut |e| valid &= direct || !crate::check::mentions(e, name),
            &mut |_, _, _, _| {},
            &mut |block| nested &= only_matched(block, name),
        );
        valid && nested
    })
}

/// R-6g9-22: the names `match` arms bind (one entry per arm binder), for the one-name-per-function rule.
fn arm_binders(stmts: &[Stmt], out: &mut Vec<(String, i64, i64)>) {
    for s in stmts {
        match s {
            Stmt::If(x) => {
                arm_binders(&x.then, out);
                arm_binders(&x.els, out);
            }
            Stmt::While(x) => arm_binders(&x.body, out),
            Stmt::ForMap(x) => arm_binders(&x.body, out),
            Stmt::Match(m) => {
                for a in &m.arms {
                    let mut names = HashSet::new();
                    a.binders
                        .iter()
                        .for_each(|b| crate::check::pat_slot_names(b, &mut names));
                    out.extend(names.into_iter().map(|n| (n, a.line, a.col)));
                    arm_binders(&a.body, out);
                }
                arm_binders(&m.els, out);
            }
            _ => {}
        }
    }
}

#[derive(Clone)]
struct TableBinding {
    ty: String,
    read_only: bool,
}

impl TableBinding {
    fn read(ty: &str) -> Self {
        Self {
            ty: ty.to_owned(),
            read_only: true,
        }
    }
}

fn table_call_args(
    c: &Call,
    callee: &Function,
    names: &HashMap<String, TableBinding>,
    funcs: &HashMap<&str, &Function>,
) -> Res<()> {
    for (i, arg) in c.args.iter().enumerate() {
        if let Some(p) = callee.params.get(i).filter(|p| p.borrowed_keys) {
            if !matches!(arg, Expr::Var(v) if names.get(&v.name).is_some_and(|binding| binding.ty == p.ty))
            {
                return Err(error(
                    arg.line(),
                    arg.col(),
                    "borrow_escape",
                    "expected a read borrow of the same borrowed-key table type",
                ));
            }
        } else {
            table_uses(arg, names, funcs)?;
        }
    }
    Ok(())
}

fn table_uses(
    e: &Expr,
    names: &HashMap<String, TableBinding>,
    funcs: &HashMap<&str, &Function>,
) -> Res<()> {
    let escape = || {
        error(
            e.line(),
            e.col(),
            "borrow_escape",
            "borrowed table escapes its permitted operations",
        )
    };
    if let Expr::Call(c) = e {
        if let Some(callee) = funcs.get(c.name.as_str()) {
            if callee.borrowed_result && table_type(&callee.ret) {
                return Err(escape());
            }
            return table_call_args(c, callee, names, funcs);
        }
        if let Some(binding) = c
            .args
            .first()
            .and_then(table_receiver)
            .and_then(|n| names.get(n))
        {
            let ok = match c.name.as_str() {
                "len" => matches!(c.args[0], Expr::Var(_)),
                "map_lookup" | "map_get" | "map_contains" | "set_contains" => {
                    table_args(c, &binding.ty) && matches!(c.args[0], Expr::Var(_))
                }
                "set_insert" | "set_remove" => {
                    !binding.read_only
                        && table_args(c, &binding.ty)
                        && (c.name != "set_remove" || binding.ty == "hashset<string>")
                        && matches!(c.args[0], Expr::InoutArg(_))
                }
                _ => false,
            };
            if ok {
                return c.args[1..]
                    .iter()
                    .try_for_each(|a| table_uses(a, names, funcs));
            }
            if c.name == "map_insert" && table_args(c, &binding.ty) {
                return Err(escape());
            }
            if c.name.starts_with("map_") || c.name.starts_with("set_") {
                return Err(signature(c.line, c.col));
            }
            return Err(escape());
        }
        if key_call(c) {
            return Err(escape());
        }
    }
    if table_receiver(e).is_some_and(|n| names.contains_key(n)) {
        return Err(escape());
    }
    crate::refine::kids(e)
        .into_iter()
        .try_for_each(|a| table_uses(a, names, funcs))
}

fn check_tables(
    body: &[Stmt],
    names: &mut HashMap<String, TableBinding>,
    f: &Function,
    funcs: &HashMap<&str, &Function>,
) -> Res<()> {
    for st in body {
        let escape = || {
            let (line, col) = st.position();
            error(
                line,
                col,
                "borrow_escape",
                "borrowed table needs a local binding or same-local insert",
            )
        };
        match st {
            Stmt::Let(l) if l.is_place() => {
                table_uses(&l.value, names, funcs)?;
                continue;
            }
            Stmt::Let(l) if key_table(l) => {
                let Expr::Call(c) = &l.value else {
                    return Err(escape());
                };
                if !(table_args(c, &l.ty)
                    && matches!(
                        c.name.as_str(),
                        "map_new" | "set_new" | "map_with_capacity" | "set_with_capacity"
                    )
                    && !funcs.contains_key(c.name.as_str())
                    || funcs
                        .get(c.name.as_str())
                        .is_some_and(|g| g.borrowed_result && g.ret == l.ty))
                {
                    return Err(signature(c.line, c.col));
                }
                if let Some(callee) = funcs.get(c.name.as_str()) {
                    table_call_args(c, callee, names, funcs)?;
                } else {
                    for a in &c.args {
                        table_uses(a, names, funcs)?;
                    }
                }
                names.insert(
                    l.name.clone(),
                    TableBinding {
                        ty: l.ty.clone(),
                        read_only: false,
                    },
                );
                continue;
            }
            Stmt::Assign(s) if names.contains_key(&s.name) => {
                if names[&s.name].read_only {
                    return Err(escape());
                }
                let Expr::Call(c) = &s.value else {
                    return Err(escape());
                };
                if c.name != "map_insert"
                    || !matches!(c.args.first(), Some(Expr::Move(m)) if m.name == s.name && m.fields.is_empty())
                {
                    return Err(escape());
                }
                if !table_args(c, &names[&s.name].ty) || funcs.contains_key(c.name.as_str()) {
                    return Err(signature(c.line, c.col));
                }
                for a in &c.args[1..] {
                    table_uses(a, names, funcs)?;
                }
                continue;
            }
            Stmt::Return(s) if f.borrowed_result && table_type(&f.ret) => {
                if !matches!(&s.value, Some(Expr::Move(m)) if names.get(&m.name).is_some_and(|binding| !binding.read_only) && m.fields.is_empty())
                {
                    return Err(escape());
                }
                continue;
            }
            Stmt::ForMap(s) if table_receiver(&s.place).is_some_and(|n| names.contains_key(n)) => {
                return Err(signature(s.line, s.col))
            }
            _ => {}
        }
        let (mut exprs, mut blocks) = (Vec::new(), Vec::new());
        walk_statement(st, &mut |e| exprs.push(e), &mut |_, _, _, _| {}, &mut |b| {
            blocks.push(b)
        });
        for e in exprs {
            table_uses(e, names, funcs)?;
        }
        for b in blocks {
            check_tables(b, &mut names.clone(), f, funcs)?;
        }
    }
    Ok(())
}

pub(crate) fn first_borrow(prog: &Program) -> Option<(i64, i64)> {
    for d in &prog.types {
        if let TypeDecl::Struct(s) = d {
            if borrowing_struct(d) {
                return Some((s.line, s.col));
            }
        }
    }
    for f in &prog.functions {
        if f.borrow_from.is_some()
            || f.params
                .iter()
                .any(|p| p.view_source.is_some() || read_text_list(p))
        {
            return Some((f.line, f.col));
        }
        let mut position = None;
        crate::foreign_shim::walk_stmts(&f.body, &mut |node| match node {
            Node::Let(s) if s.borrowed => {
                position.get_or_insert((s.line, s.col));
            }
            Node::Expr(Expr::Call(c))
                if matches!(c.name.as_str(), "str_bytes" | "str_from_utf8_view") =>
            {
                position.get_or_insert((c.line, c.col));
            }
            Node::Expr(e @ Expr::Ctor(_)) if expr_ty(e).as_deref().is_some_and(is_view_wrapper) => {
                position.get_or_insert((e.line(), e.col()));
            }
            _ => {}
        });
        if position.is_some() {
            return position;
        }
    }
    None
}

pub(crate) fn static_str_argument(arg: &Expr, p: &Param) -> bool {
    p.ty == "str" && !p.take && p.mode_pos.is_none() && matches!(arg, Expr::StrLit(_))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Access {
    Read,
    Write,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Source {
    root: String,
    binding: Option<usize>,
    fields: Vec<String>,
}

type Roots = BTreeMap<Source, Access>;

fn merge(roots: &mut Roots, source: Source, access: Access) {
    let held = roots.entry(source).or_insert(access);
    *held = (*held).max(access);
}

impl Source {
    fn direct(root: &str) -> Self {
        Self {
            root: root.to_owned(),
            binding: None,
            fields: Vec::new(),
        }
    }
}

pub(crate) fn walk_statement<'a>(
    st: &'a Stmt,
    expr: &mut impl FnMut(&'a Expr),
    write: &mut impl FnMut(&'a str, &'a [String], i64, i64),
    block: &mut impl FnMut(&'a [Stmt]),
) {
    match st {
        Stmt::Let(s) if s.is_place() => place_operands(&s.value, expr),
        Stmt::Let(s) => expr(&s.value),
        Stmt::Assign(s) => {
            write(&s.name, &[], s.line, s.col);
            expr(&s.value);
        }
        Stmt::IndexAssign(s) => {
            write(&s.name, &s.fields, s.line, s.col);
            expr(&s.index);
            expr(&s.value);
        }
        Stmt::FieldAssign(s) => {
            write(&s.name, &s.fields, s.line, s.col);
            expr(&s.value);
        }
        Stmt::If(s) => {
            expr(&s.cond);
            block(&s.then);
            block(&s.els);
        }
        Stmt::While(s) => {
            expr(&s.cond);
            s.invariants.iter().for_each(&mut *expr);
            expr(&s.decreases);
            block(&s.body);
        }
        Stmt::ForMap(s) => {
            expr(&s.place);
            s.invariants.iter().for_each(&mut *expr);
            block(&s.body);
        }
        Stmt::Match(s) => {
            if s.mutable_option {
                if let Expr::Var(v) = &s.scrutinee {
                    write(&v.name, &[], s.line, s.col);
                }
            }
            expr(&s.scrutinee);
            for a in &s.arms {
                block(&a.body);
            }
        }
        Stmt::Break(_) | Stmt::Continue(_) => {}
        Stmt::Return(s) => s.value.iter().for_each(expr),
        Stmt::Assert(s) => expr(&s.cond),
        Stmt::ExprStmt(s) => expr(&s.expr),
        Stmt::Par(s) => s.calls.iter().for_each(expr),
    }
}

/// The root accesses of `st` itself: a compound statement contributes its head (condition, contracts, place,
/// scrutinee); its nested blocks are their own statements in the liveness graph.
/// The first `move` in the value of a `let` or whole rebind that moves a root the new view borrows
/// (`Doc { src: x, scratch: move x }`): it conflicts with the view itself, reported only where reachable.
fn moved_root(st: &Stmt, roots: &Roots) -> Option<(i64, i64)> {
    let (Stmt::Let(Let { value, .. }) | Stmt::Assign(Assign { value, .. })) = st else {
        return None;
    };
    let mut found = None;
    walk_expr(value, &mut |node| {
        if let Node::Expr(Expr::Move(m)) = node {
            if found.is_none() && roots.keys().any(|source| source.root == m.name) {
                found = Some((m.line, m.col));
            }
        }
    });
    found
}

/// `writes_only`: the operands have their own earlier point (P10 read-first stores).
fn own_accesses(
    functions: &HashMap<&str, &Function>,
    st: &Stmt,
    writes_only: bool,
    visit: &mut impl FnMut(&str, &[String], Access),
) {
    let mut uses = Vec::new();
    let mut writes = Vec::new();
    walk_statement(
        st,
        &mut |e| uses.push(e),
        &mut |n, path, _, _| writes.push((n, path)),
        &mut |_| {},
    );
    for (name, path) in writes {
        visit(name, path, Access::Write);
    }
    if let Stmt::While(w) = st {
        if w.for_head.as_ref().is_some_and(|h| h.mutable) {
            // P16: `P.iter_mut()` borrows P mutably at the loop head, with or without a store in the body
            let (place, _) = crate::check::for_element_read_at(&w.body, 0);
            let (root, path) = field_place(place);
            if let Expr::Var(root) = root {
                visit(&root.name, &path, Access::Write);
            }
        }
    }
    for e in uses {
        if !writes_only {
            expr_accesses(functions, e, visit);
        }
    }
}

/// A value whose store copies it: an integer, `bool` or `char` (no view or owned buffer survives the store).
fn is_copy(e: &Expr) -> bool {
    expr_ty(e)
        .as_deref()
        .is_some_and(|t| matches!(t, "i64" | "bool") || crate::intwidth::of(t).is_some())
}

const HOST_ROOT: &str = "@host";

fn invalidates_host(f: &Function) -> bool {
    f.effects.iter().any(|e| e == "io") && !crate::foreign::host_view(f)
}

fn expr_accesses(
    functions: &HashMap<&str, &Function>,
    e: &Expr,
    visit: &mut impl FnMut(&str, &[String], Access),
) {
    if let Expr::Call(c) = e {
        if c.name == "print"
            || functions
                .get(c.name.as_str())
                .is_some_and(|f| invalidates_host(f))
        {
            visit(HOST_ROOT, &[], Access::Write);
        }
    }
    match e {
        Expr::Move(m) => visit(&m.name, &m.fields, Access::Write),
        Expr::InoutArg(arg) => {
            let (root, path) = field_place(&arg.expr);
            if let Expr::Var(v) = root {
                visit(&v.name, &path, Access::Write);
            }
            // L-gaps 8 (P10-M1): `inout v[i]` (swap/replace of an element) writes the array v
            if let Expr::Index(ix) = &*arg.expr {
                let (root, path) = field_place(&ix.array);
                if let Expr::Var(v) = root {
                    visit(&v.name, &path, Access::Write);
                }
            }
            expr_accesses(functions, &arg.expr, visit);
        }
        _ => {
            let (root, path) = field_place(e);
            if let Expr::Var(v) = root {
                visit(&v.name, &path, Access::Read);
                return;
            }
            for child in crate::refine::kids(e) {
                expr_accesses(functions, child, visit);
            }
        }
    }
}

fn place_operands<'a>(e: &'a Expr, visit: &mut impl FnMut(&'a Expr)) {
    match e {
        Expr::InoutArg(arg) => place_operands(&arg.expr, visit),
        Expr::Call(c) if PlaceIf::matches(c) => {
            let [cond, then, els] = c.args.as_slice() else {
                unreachable!()
            };
            visit(cond);
            place_operands(then, visit);
            place_operands(els, visit);
        }
        Expr::FieldAccess(f) => place_operands(&f.base, visit),
        Expr::Index(i) => {
            place_operands(&i.array, visit);
            visit(&i.index);
        }
        _ => {}
    }
}

/// A fixed-width bit set over the borrow variables of one function (R-6g9-4).
#[derive(Clone, PartialEq, Eq)]
struct Bits(Vec<u64>);

impl Bits {
    fn new(width: usize) -> Bits {
        Bits(vec![0; width.div_ceil(64)])
    }
    fn set(&mut self, bit: usize) {
        self.0[bit / 64] |= 1 << (bit % 64);
    }
    fn contains(&self, bit: usize) -> bool {
        self.0[bit / 64] & (1 << (bit % 64)) != 0
    }
    fn clear(&mut self, bit: usize) {
        self.0[bit / 64] &= !(1 << (bit % 64));
    }
    fn union(&mut self, other: &Bits) {
        self.0.iter_mut().zip(&other.0).for_each(|(a, b)| *a |= b);
    }
    fn meets(&self, other: &Bits) -> bool {
        self.0.iter().zip(&other.0).any(|(a, b)| a & b != 0)
    }
}

/// One statement of the function body, numbered in pre-order. `gen` / `kill` are borrow variables (bits).
struct Point {
    succ: Vec<usize>,
    gen: Vec<usize>,
    kill: Option<usize>,
    uses: Vec<(String, Vec<String>, Access)>,
    site: (i64, i64),
    /// A borrow `let` whose value moves a root of its own provenance: the position of that move.
    own_move: Option<(i64, i64)>,
}

/// The statement graph of one function, the provenance of each borrow variable, and the first error that does not
/// depend on liveness with the point where it was found (a conflict at that point or before it is reported first).
#[derive(Default)]
struct Graph {
    points: Vec<Point>,
    borrows: Vec<Roots>,
    places: HashMap<usize, (String, String, Vec<String>)>,
    failure: Option<(usize, PruvError)>,
    /// P5: enclosing while loops during `build`: (label, head point, break points).
    loops: Vec<(Option<String>, usize, Vec<usize>)>,
}

impl Graph {
    /// Backward liveness by repeated sweeps over the points from the last to the first:
    /// live[n] = gen[n] | (union of live[succ] minus kill[n]), stored in place, until a whole sweep changes nothing.
    /// Points are in pre-order and only loop back edges go to lower indices, so this takes loop depth + 2 sweeps,
    /// i.e. O((d+2)·S·B/64). Returns the live-in set of each point.
    fn liveness(&self) -> Vec<Bits> {
        let width = self.borrows.len();
        let count = self.points.len();
        let mut live = vec![Bits::new(width); count];
        let mut changed = true;
        while changed {
            changed = false;
            for n in (0..count).rev() {
                let point = &self.points[n];
                let mut set = Bits::new(width);
                for &s in &point.succ {
                    set.union(&live[s]);
                }
                if let Some(k) = point.kill {
                    set.clear(k);
                }
                for &g in &point.gen {
                    set.set(g);
                }
                if set != live[n] {
                    live[n] = set;
                    changed = true;
                }
            }
        }
        live
    }

    /// The points reachable from the entry, by one forward pass in index order (the only edges to lower indices are
    /// loop back edges to a head that is already reachable through its forward predecessor).
    fn reachable(&self) -> Vec<bool> {
        let mut reach = vec![false; self.points.len()];
        if let Some(first) = reach.first_mut() {
            *first = true;
        }
        for n in 0..self.points.len() {
            if reach[n] {
                for &s in &self.points[n].succ {
                    reach[s] = true;
                }
            }
        }
        reach
    }

    /// One synthetic join point after the branches of an `if` / `match` (no uses, no gen/kill): every exit flows into
    /// it. Returns the single-point exit list, or empty when no branch falls through.
    fn join(&mut self, exits: Vec<usize>) -> Vec<usize> {
        if exits.is_empty() {
            return exits;
        }
        let join = self.points.len();
        self.points.push(Point {
            succ: Vec::new(),
            gen: Vec::new(),
            kill: None,
            uses: Vec::new(),
            site: (0, 0),
            own_move: None,
        });
        for p in exits {
            self.points[p].succ.push(join);
        }
        vec![join]
    }

    /// R-6g9-4: a use conflicts with the borrows live at its point. Root masks: per root, the borrows that hold it
    /// shared and those that hold it exclusive; a read meets the exclusive mask, a write either. Only points
    /// reachable from the entry are checked; a structural failure is raised regardless of reachability.
    /// Cost: O((d+2)·S·B/64 + M·B/64 + Σ|provenance|).
    fn conflicts(self) -> Res<()> {
        let width = self.borrows.len();
        let mut masks: HashMap<&str, [Bits; 2]> = HashMap::new();
        let mut places: HashMap<&str, (Bits, Vec<(usize, &[String])>)> = HashMap::new();
        let mut shared_fields: HashMap<&str, Vec<(usize, &[String])>> = HashMap::new();
        let mut add_place = |bit, root, footprint| {
            let (mask, paths) = places
                .entry(root)
                .or_insert_with(|| (Bits::new(width), Vec::new()));
            mask.set(bit);
            paths.push((bit, footprint));
        };
        for (&bit, (_, root, footprint)) in &self.places {
            add_place(bit, root.as_str(), footprint.as_slice());
        }
        for (bit, roots) in self.borrows.iter().enumerate() {
            for (source, access) in roots {
                if !source.fields.is_empty() && *access == Access::Read {
                    shared_fields
                        .entry(&source.root)
                        .or_default()
                        .push((bit, &source.fields));
                    continue;
                }
                let name = if let Some(binding) = source.binding {
                    // The view holds the place's footprint and borrows its alias with the view's own mode.
                    let (alias, _, footprint) = &self.places[&binding];
                    add_place(bit, source.root.as_str(), footprint.as_slice());
                    alias.as_str()
                } else {
                    source.root.as_str()
                };
                let mask = masks
                    .entry(name)
                    .or_insert_with(|| [Bits::new(width), Bits::new(width)]);
                mask[(*access == Access::Write) as usize].set(bit);
            }
        }
        let live = self.liveness();
        let reach = self.reachable();
        let last = self
            .failure
            .as_ref()
            .map_or(self.points.len(), |(n, _)| n + 1);
        for ((point, live), &reached) in self.points[..last].iter().zip(&live).zip(&reach) {
            if !reached {
                continue;
            }
            if let Some((line, col)) = point.own_move {
                return Err(error(
                    line,
                    col,
                    "borrow_conflict",
                    "a root moved while the new view borrows it",
                ));
            }
            for (name, path, access) in &point.uses {
                if let Some((mask, paths)) = places.get(name.as_str()) {
                    if live.meets(mask)
                        && paths
                            .iter()
                            .any(|(bit, foot)| live.contains(*bit) && paths_overlap(path, foot))
                    {
                        let place = std::iter::once(name.as_str())
                            .chain(path.iter().map(String::as_str))
                            .collect::<Vec<_>>()
                            .join(".");
                        return Err(PruvError::new(
                            "type",
                            point.site.0,
                            point.site.1,
                            "borrow_conflict",
                            format!("{place} overlaps the place bound by a live place binding"),
                            "use the binding instead, or move this after its last use",
                        ));
                    }
                }
                if *access == Access::Write
                    && shared_fields.get(name.as_str()).is_some_and(|loans| {
                        loans
                            .iter()
                            .any(|(bit, fields)| live.contains(*bit) && paths_overlap(path, fields))
                    })
                {
                    return Err(error(
                        point.site.0,
                        point.site.1,
                        "borrow_conflict",
                        "write overlaps a borrowed vector field",
                    ));
                }
                let Some([shared, exclusive]) = masks.get(name.as_str()) else {
                    continue;
                };
                if live.meets(exclusive) || (*access == Access::Write && live.meets(shared)) {
                    return Err(PruvError::new(
                        "type",
                        point.site.0,
                        point.site.1,
                        "borrow_conflict",
                        format!("{name} is still borrowed by a live view"),
                        "",
                    ));
                }
            }
        }
        match self.failure {
            Some((_, e)) => Err(e),
            None => Ok(()),
        }
    }
}

enum Origin {
    View(Roots),
    // A scoped resource holds a loan but lends its own storage to its children.
    Scoped(Roots),
    // A struct parameter can carry its caller's shared provenance.
    Param,
    Place(Source),
}

struct Analysis<'a> {
    extended: &'a HashSet<String>,
    handles: HashSet<&'a str>,
    has_host_views: bool,
    /// R-6g9-10: the provenance of each view list of the current function (the union over its pushes).
    lists: RefCell<HashMap<String, Roots>>,
    /// R-6g9-10: the names visible where each view list is declared (parameters and earlier locals of enclosing blocks).
    list_scope: RefCell<HashMap<String, HashSet<String>>>,
    visible: RefCell<Vec<String>>,
    /// R-6g9-10: the fixpoint passes only grow `lists`; the final pass checks.
    collecting: Cell<bool>,
    /// R-6g9-18: the document lists (`let mut v: Vec<B> = vec_new::<B>()`) of the current function; also in `lists`.
    doc_lists: RefCell<HashSet<String>>,
    place_functions: &'a PlaceFunctions,
    functions: HashMap<&'a str, &'a Function>,
    enums: HashMap<&'a str, &'a EnumDecl>,
    records: HashMap<&'a str, &'a StructDecl>,
    structs: HashSet<&'a str>,
}

impl Analysis<'_> {
    /// SD-LANG-16 (R-6g9-21): the root of the place `e` is a `ref S` local of a plain struct (no borrowed field)
    fn struct_borrow(&self, e: &Expr) -> bool {
        let mut root = e;
        while let Expr::FieldAccess(f) = root {
            root = &f.base;
        }
        matches!(root, Expr::Var(_))
            && expr_ty(root).as_deref().is_some_and(|t| {
                struct_key(t)
                    && self.records.get(t).is_none_or(|s| {
                        s.fields.iter().all(|f| {
                            !f.borrowed
                                && !self
                                    .records
                                    .get(f.ty.as_str())
                                    .is_some_and(|r| r.fields.iter().any(|g| g.borrowed))
                        })
                    })
            })
    }

    fn ref_field(&self, base: &Expr, name: &str) -> bool {
        expr_ty(base)
            .as_deref()
            .and_then(|ty| self.records.get(ty))
            .is_some_and(|s| {
                s.fields.iter().any(|f| {
                    f.name == name && (f.borrowed || self.records.contains_key(f.ty.as_str()))
                })
            })
    }

    fn list_name<'e>(&self, e: &'e Expr) -> Option<&'e str> {
        let e = match e {
            Expr::InoutArg(x) => &*x.expr,
            e => e,
        };
        match e {
            Expr::Var(v) if self.lists.borrow().contains_key(&v.name) => Some(&v.name),
            Expr::Move(m) if m.fields.is_empty() && self.doc_lists.borrow().contains(&m.name) => {
                Some(&m.name)
            }
            _ => None,
        }
    }

    /// A same-local insert or push retains the collection's existing loans.
    fn preserves_collection_loans(&self, s: &Assign) -> bool {
        let Expr::Call(c) = &s.value else {
            return false;
        };
        if !matches!(c.args.first(), Some(Expr::Move(m)) if m.name == s.name && m.fields.is_empty())
        {
            return false;
        }
        (c.name == "map_insert" && key_call(c))
            || (c.name == "vec_push"
                && c.args.len() == 2
                && self.doc_lists.borrow().contains(&s.name))
    }

    /// R-6g9-10: `vec_get(l, i)` of a view list `l`.
    fn list_read(&self, e: &Expr) -> bool {
        matches!(e, Expr::Call(x) if x.name == "vec_get" && !self.functions.contains_key("vec_get")
            && x.args.first().is_some_and(|a| !matches!(a, Expr::InoutArg(_)) && self.list_name(a).is_some()))
    }

    // An ordinary string argument selected by value owns a temporary, even if both arms are
    // literals. Only a view binding lowers the selection itself as a borrow.
    fn retained_source(&self, e: &Expr, locals: &HashMap<String, Origin>) -> Res<Roots> {
        if matches!(e, Expr::Call(c) if c.ty.as_deref() == Some("str")
            && (crate::ast::ValueIf::matches(c) || crate::ast::ValueMatch::matches(c)))
        {
            return Err(error(
                e.line(),
                e.col(),
                "borrow_escape",
                "bind the selection to a ref str local before borrowing it",
            ));
        }
        self.provenance(e, locals)
    }

    /// R-6g9-10: a push adds the element's provenance to the list; every root must be visible where the list is
    /// declared, so the list never outlives a local it borrows.
    fn list_push(&self, list: &str, value: &Expr, locals: &HashMap<String, Origin>) -> Res<()> {
        let roots = self.retained_source(value, locals)?;
        let scope = self.list_scope.borrow();
        for source in roots.keys() {
            let base = source.root.split('.').next().unwrap_or(&source.root);
            if scope.get(list).is_some_and(|names| !names.contains(base)) {
                if !locals.contains_key(list) {
                    return Err(error(
                        value.line(),
                        value.col(),
                        "borrow_escape",
                        "view is outside the output list's from-clause",
                    ));
                }
                return Err(PruvError::new(
                    "type",
                    value.line(),
                    value.col(),
                    "borrow_escape",
                    format!(
                        "{list} would outlive {base}, declared after the list or in an inner block"
                    ),
                    "declare the list after the data it borrows",
                ));
            }
        }
        let mut lists = self.lists.borrow_mut();
        let held = lists.get_mut(list).expect("view list");
        if self.collecting.get() {
            for (source, access) in roots {
                merge(held, source, access);
            }
        } else if roots
            .iter()
            .any(|(source, access)| held.get(source).is_none_or(|prev| access > prev))
        {
            return Err(error(
                value.line(),
                value.col(),
                "borrow_escape",
                "pushed view borrows outside the list",
            ));
        }
        Ok(())
    }

    fn is_view(&self, e: &Expr, locals: &HashMap<String, Origin>) -> bool {
        if self.list_read(e) {
            return true;
        }
        match e {
            Expr::Var(x) => {
                matches!(locals.get(&x.name), Some(Origin::View(_)))
                    && expr_ty(e).as_deref().is_some_and(is_view_base)
            }
            Expr::Call(x) => {
                matches!(x.name.as_str(), "str_bytes" | "str_from_utf8_view")
                    || self
                        .functions
                        .get(x.name.as_str())
                        .is_some_and(|f| f.borrowed_result)
            }
            Expr::FieldAccess(x) => {
                self.ref_field(&x.base, &x.field) && expr_ty(e).as_deref().is_some_and(is_view_base)
            }
            _ => false,
        }
    }

    fn provenance(&self, e: &Expr, locals: &HashMap<String, Origin>) -> Res<Roots> {
        if let Expr::Call(x) = e {
            if self.list_read(e) {
                return self.provenance(&x.args[0], locals);
            }
        }
        let mut roots = Roots::new();
        if let Some(root) = place_root(e) {
            match locals.get(root) {
                Some(Origin::Place(source)) => merge(&mut roots, source.clone(), Access::Read),
                Some(Origin::View(origin)) => {
                    // An owned field lives in the record's storage and carries nothing the record borrows; a `ref S`
                    // local (R-6g9-21) owns no storage, so its fields live in the place it borrows.
                    if matches!(e, Expr::FieldAccess(x) if !self.ref_field(&x.base, &x.field))
                        && !self.struct_borrow(e)
                    {
                        merge(&mut roots, Source::direct(root), Access::Read);
                    } else {
                        roots = origin.clone();
                    }
                }
                origin => {
                    merge(&mut roots, Source::direct(root), Access::Read);
                    // Owned field storage needs its own from entry.
                    if matches!(e, Expr::FieldAccess(x) if !self.ref_field(&x.base, &x.field))
                        && matches!(origin, Some(Origin::Param))
                    {
                        let (_, path) = field_place(e);
                        merge(
                            &mut roots,
                            Source::direct(&format!("{root}.{}", path.join("."))),
                            Access::Read,
                        );
                    }
                }
            }
        } else {
            match e {
                Expr::Move(m)
                    if m.fields.is_empty()
                        && expr_ty(e).as_deref().is_some_and(|ty| {
                            self.records.contains_key(ty)
                                || self.enums.contains_key(ty)
                                || table_type(ty)
                                || ty.starts_with("vec<")
                                    && self.lists.borrow().contains_key(&m.name)
                        }) =>
                {
                    match locals.get(&m.name) {
                        Some(Origin::View(held)) => roots = held.clone(),
                        _ => merge(&mut roots, Source::direct(&m.name), Access::Read),
                    }
                }
                Expr::EnumCtor(c) if self.enums.contains_key(c.enum_name.as_str()) => {
                    for arg in &c.args {
                        if expr_ty(arg)
                            .as_deref()
                            .is_some_and(|t| self.records.contains_key(t))
                        {
                            for (source, access) in self.provenance(arg, locals)? {
                                merge(&mut roots, source, access);
                            }
                        }
                    }
                }
                Expr::StrLit(_) => {}
                Expr::Ctor(c) if expr_ty(e).as_deref().is_some_and(is_view_wrapper) => {
                    if matches!(c.name.as_str(), "Some" | "Ok") {
                        return self.retained_source(c.arg.as_deref().unwrap(), locals);
                    }
                }
                Expr::Call(c)
                    if matches!(
                        c.name.as_str(),
                        "subview"
                            | "str_bytes"
                            | "str_from_utf8_view"
                            | "string_trim_char"
                            | "string_trim"
                    ) =>
                {
                    return self.retained_source(&c.args[0], locals)
                }
                // GAPFIX-14a S3 (R-6w-9): a value `if` of views borrows what either arm borrows
                Expr::Call(c) if crate::ast::ValueIf::matches(c) => {
                    for arm in &c.args[1..] {
                        for (source, access) in self.provenance(arm, locals)? {
                            merge(&mut roots, source, access);
                        }
                    }
                    return Ok(roots);
                }
                // LG7-4 (R-6g9-24): a value `match` of views borrows what any arm borrows; the Some binder of a
                // read-matched place borrows that place
                Expr::Call(c) if crate::ast::ValueMatch::matches(c) => {
                    let scrutinee = if crate::ast::ValueMatch::is_view(c) {
                        Some(self.provenance(&c.args[0], locals)?)
                    } else {
                        None
                    };
                    for (arm, value) in crate::ast::ValueMatch::arms(c).iter().zip(&c.args[1..]) {
                        let mut held = self.provenance(value, locals)?;
                        if let (Some(place), Some(binder), "Some" | "Ok") =
                            (&scrutinee, arm.binders.first(), arm.ctor.as_str())
                        {
                            if held.remove(&Source::direct(binder)).is_some() {
                                for (source, access) in place {
                                    merge(&mut held, source.clone(), *access);
                                }
                            }
                        }
                        for (source, access) in held {
                            merge(&mut roots, source, access);
                        }
                    }
                    return Ok(roots);
                }
                // GAPFIX-14a S1 (R-6d-3d): a String field of `vec_get::<S>(P, i)` borrows the root of the list place P
                // LG7-4 (R-6e-31h): and so does a read-matched `Option<String>` / `Option<Vec<T>>` field (its Some binder)
                Expr::FieldAccess(_)
                    if crate::check::vec_elem_field(e)
                        && expr_ty(e).as_deref().is_some_and(|t| {
                            matches!(t, "string" | "boxed_str")
                                || GType::from_key(t).name == "option"
                        }) =>
                {
                    let mut base = e;
                    while let Expr::FieldAccess(f) = base {
                        base = &f.base;
                    }
                    let Expr::Call(c) = base else { unreachable!() };
                    return self.provenance(&c.args[0], locals);
                }
                // SD-LANG-16 (R-6g9-21): `let d: ref S = vec_get::<S>(P, i)` borrows the element of the list place P
                Expr::Call(c)
                    if c.name == "vec_get"
                        && c.args.len() == 2
                        && !self.functions.contains_key("vec_get")
                        && expr_ty(e).as_deref().is_some_and(struct_key) =>
                {
                    let mut held = self.provenance(&c.args[0], locals)?;
                    // Only the lowered iterator gets field precision. Explicit ref locals and
                    // place aliases retain their original loans.
                    if matches!(&c.args[1], Expr::Var(v) if v.name == format!("__pruv_for_i_{}_{}", c.line, c.col))
                    {
                        let (base, fields) = field_place(&c.args[0]);
                        if let Expr::Var(v) = base {
                            let direct_storage = match locals.get(&v.name) {
                                Some(Origin::Place(_)) => false,
                                Some(Origin::View(_)) => matches!(&c.args[0], Expr::FieldAccess(f)
                                    if !self.ref_field(&f.base, &f.field) && !self.struct_borrow(&c.args[0])),
                                _ => true,
                            };
                            if !fields.is_empty() && direct_storage {
                                let mut source = Source::direct(&v.name);
                                if let Some(access) = held.remove(&source) {
                                    source.fields = fields;
                                    merge(&mut held, source, access);
                                }
                            }
                        }
                    }
                    return Ok(held);
                }
                // LG7-5 (R-6e-22b): `let row: ref Vec<T> = vec_get::<Vec<T>>(P, i)` borrows the row in place
                Expr::Call(c)
                    if c.name == "vec_get"
                        && c.args.len() == 2
                        && !self.functions.contains_key("vec_get")
                        && c.targs
                            .as_ref()
                            .and_then(|t| t.first())
                            .is_some_and(crate::check::nested_row) =>
                {
                    return self.provenance(&c.args[0], locals)
                }
                // LG-BORROW-F (R-6e-9): `let e: ref str = vec_get::<String>(P, i)` borrows the String element of the list place P
                Expr::Call(c)
                    if c.name == "vec_get"
                        && c.args.len() == 2
                        && !self.functions.contains_key("vec_get")
                        && c.targs
                            .as_ref()
                            .and_then(|t| t.first())
                            .is_some_and(|t| t.is_owned_text() || t.is_text_option()) =>
                {
                    return self.provenance(&c.args[0], locals)
                }
                Expr::Call(c) => {
                    let Some(f) = self.functions.get(c.name.as_str()) else {
                        return Err(signature(e.line(), e.col()));
                    };
                    if crate::foreign::host_view(f) {
                        merge(&mut roots, Source::direct(HOST_ROOT), Access::Read);
                        return Ok(roots);
                    }
                    let Some(from) = &f.borrow_from else {
                        return Err(signature(e.line(), e.col()));
                    };
                    for (p, a) in f.params.iter().zip(&c.args) {
                        let mut fields = f.lent_fields(&p.name).peekable();
                        if fields.peek().is_some() {
                            let (base, prefix) = field_place(a);
                            let Expr::Var(v) = base else {
                                return Err(signature(a.line(), a.col()));
                            };
                            let origin = locals.get(&v.name);
                            let source = match origin {
                                Some(Origin::Place(source)) => source.clone(),
                                _ => Source::direct(&v.name),
                            };
                            merge(&mut roots, source, Access::Read);
                            // A shared reference into a borrowing root keeps that root's loans live too:
                            // `&'a Doc<'_>` requires the borrowed fields to outlive `'a`.
                            if let Some(Origin::View(held)) = origin {
                                for (source, access) in held {
                                    merge(&mut roots, source.clone(), *access);
                                }
                            }
                            if matches!(origin, Some(Origin::Param)) {
                                let prefix = std::iter::once(v.name.as_str())
                                    .chain(prefix.iter().map(String::as_str))
                                    .collect::<Vec<_>>()
                                    .join(".");
                                for path in fields {
                                    merge(
                                        &mut roots,
                                        Source::direct(&format!("{prefix}.{path}")),
                                        Access::Read,
                                    );
                                }
                            }
                        }
                        if from.contains(&p.name) {
                            let (value, mode) = match a {
                                Expr::InoutArg(x) => (&*x.expr, Access::Write),
                                _ => (a, Access::Read),
                            };
                            if self.handles.contains(p.ty.as_str())
                                && !matches!(value, Expr::Var(_))
                            {
                                return Err(signature(a.line(), a.col()));
                            }
                            // LG7-4 (R-6g9-24): a plain record lent to a view result must be a place; a literal or
                            // a value if / match of literals is a temporary that ends before the view's use (E0716)
                            let sources = self.retained_source(value, locals)?;
                            if sources.is_empty()
                                && self.structs.contains(p.ty.as_str())
                                && !self.records.contains_key(p.ty.as_str())
                            {
                                return Err(signature(a.line(), a.col()));
                            }
                            for (source, access) in sources {
                                merge(&mut roots, source, access.max(mode));
                            }
                        }
                    }
                }
                Expr::StructLit(s) => {
                    for f in &s.fields {
                        if self.ref_field(e, &f.name) {
                            for (source, access) in self.provenance(&f.value, locals)? {
                                merge(&mut roots, source, access);
                            }
                        }
                    }
                }
                Expr::FieldAccess(f) if self.ref_field(&f.base, &f.field) => {
                    return self.provenance(&f.base, locals)
                }
                _ => return Err(signature(e.line(), e.col())),
            }
        }
        Ok(roots)
    }

    fn holds_host(&self, e: &Expr, locals: &HashMap<String, Origin>) -> bool {
        self.has_host_views
            && self
                .provenance(e, locals)
                .is_ok_and(|roots| roots.contains_key(&Source::direct(HOST_ROOT)))
    }

    fn owned(&self, e: &Expr, locals: &HashMap<String, Origin>) -> Res<()> {
        if self.is_view(e, locals) {
            return Err(error(
                e.line(),
                e.col(),
                "array_alias",
                "use copy to obtain an owned value from a borrowed view",
            ));
        }
        Ok(())
    }

    /// The checks of one statement that do not depend on liveness; a borrow `let` records its provenance in `locals`
    /// and logs the previous entry in `undo`.
    fn statement(
        &self,
        f: &Function,
        st: &Stmt,
        locals: &mut HashMap<String, Origin>,
        undo: &mut Vec<(String, Option<Origin>)>,
    ) -> Res<Option<Roots>> {
        let mut expressions = Vec::new();
        walk_statement(
            st,
            &mut |e| expressions.push(e),
            &mut |_, _, _, _| {},
            &mut |_| {},
        );
        for e in expressions {
            let outer = e;
            let mut consumers = Vec::new();
            let mut failure = None;
            walk_expr(e, &mut |node| {
                let Node::Expr(e) = node else { return };
                if failure.is_some() {
                    return;
                }
                // Scope-bearing values may only originate in a direct initializer.
                // An owning transfer ends the loan only at a terminal consumer.
                if !self.handles.is_empty() {
                    if let Expr::Call(c) = e {
                        if let Some(g) = self.functions.get(c.name.as_str()) {
                            let optional = crate::llvmgen::host_option_payload(&g.ret)
                                .is_some_and(|ty| self.handles.contains(ty));
                            let resource = optional || self.handles.contains(g.ret.as_str());
                            let forward = optional
                                && g.borrow_from.is_none()
                                && g.trusted()
                                && f.ret == g.ret
                                && matches!(st, Stmt::Return(s) if s.value.as_ref().is_some_and(|v| std::ptr::eq(v, e)));
                            if optional
                                && !forward
                                && !matches!(st, Stmt::Match(m) if m.form == MatchForm::LetElse
                                && std::ptr::eq(&m.scrutinee, e) && m.arms.first().is_some_and(|a|
                                    a.ctor == "Some" && a.binders.len() == 1 && a.binders[0] != "_"))
                            {
                                failure = Some(error(
                                    c.line,
                                    c.col,
                                    "borrow_escape",
                                    "unpack a scoped option with let Some(name) = ... else",
                                ));
                                return;
                            }
                            if !optional
                                && resource
                                && g.borrow_from.is_some()
                                && !matches!(st, Stmt::Let(s) if !s.ghost && !s.borrowed && std::ptr::eq(&s.value, e))
                            {
                                failure = Some(error(
                                    c.line,
                                    c.col,
                                    "borrow_escape",
                                    "bind a scoped handle directly to a local",
                                ));
                                return;
                            }
                            for (a, p) in c.args.iter().zip(&g.params) {
                                if !self.handles.contains(p.ty.as_str()) {
                                    continue;
                                }
                                if p.take && !resource {
                                    consumers.push(a as *const Expr);
                                }
                                if g.trusted()
                                    && g.borrowed_result
                                    && g.borrow_from
                                        .as_ref()
                                        .is_some_and(|ns| ns.contains(&p.name))
                                {
                                    if let Expr::Var(v) = a {
                                        expr_accesses(
                                            &self.functions,
                                            outer,
                                            &mut |n, _, access| {
                                                if n == v.name && access == Access::Write {
                                                    failure = Some(error(
                                                        c.line,
                                                        c.col,
                                                        "borrow_conflict",
                                                        "view and write in one expression",
                                                    ));
                                                }
                                            },
                                        );
                                        if failure.is_some() {
                                            return;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if matches!(e, Expr::Move(m) if matches!(locals.get(&m.name), Some(Origin::Scoped(_))))
                        && !consumers.contains(&(e as *const Expr))
                    {
                        failure = Some(error(
                            e.line(),
                            e.col(),
                            "borrow_escape",
                            "a scoped handle cannot escape its owner",
                        ));
                        return;
                    }
                }
                if self.has_host_views {
                    // An unnamed view in an earlier operand (call argument, index base, binary left side)
                    // lives until this node consumes it, so a later operand must not invalidate the host.
                    let mut held = false;
                    for kid in crate::refine::kids(e) {
                        if held {
                            let mut writes = false;
                            expr_accesses(&self.functions, kid, &mut |root, _, access| {
                                writes |= root == HOST_ROOT && access == Access::Write;
                            });
                            if writes {
                                failure = Some(error(
                                    e.line(),
                                    e.col(),
                                    "borrow_conflict",
                                    "an earlier operand still borrows the host",
                                ));
                                return;
                            }
                        }
                        held |= !is_copy(kid) && self.holds_host(kid, locals);
                    }
                }
                let result = match e {
                    Expr::Call(c)
                        if key_call(c)
                            && matches!(c.name.as_str(), "set_insert" | "map_insert") =>
                    {
                        self.list_push(table_receiver(&c.args[0]).unwrap(), &c.args[1], locals)
                    }
                    Expr::Call(c)
                        if c.name == "vec_push"
                            && !self.functions.contains_key("vec_push")
                            && c.args.len() == 2
                            && self.list_name(&c.args[0]).is_some() =>
                    {
                        self.list_push(self.list_name(&c.args[0]).unwrap(), &c.args[1], locals)
                    }
                    Expr::Call(c)
                        if matches!(c.name.as_str(), "str_bytes" | "str_from_utf8_view") =>
                    {
                        self.provenance(e, locals).map(|_| ())
                    }
                    Expr::Call(c) => {
                        let callee = self.functions.get(c.name.as_str());
                        if self.has_host_views {
                            let held = c.args.iter().any(|arg| self.holds_host(arg, locals));
                            if held && callee.is_some_and(|f| invalidates_host(f)) {
                                failure = Some(error(
                                    c.line,
                                    c.col,
                                    "borrow_conflict",
                                    "an io call invalidates its host view argument",
                                ));
                                return;
                            }
                        }
                        if let Some(callee) = callee {
                            // Forwarding adds the actual source's roots to the caller's list, just like a push.
                            for (arg, param) in c.args.iter().zip(&callee.params) {
                                if let Some(i) = param.view_source {
                                    let Some(list) = self.list_name(arg) else {
                                        failure = Some(signature(arg.line(), arg.col()));
                                        return;
                                    };
                                    if let Err(err) = self.list_push(list, &c.args[i], locals) {
                                        failure = Some(err);
                                        return;
                                    }
                                }
                            }
                            if callee.borrow_from.is_some() {
                                if let Err(error) = self.provenance(e, locals) {
                                    failure = Some(error);
                                    return;
                                }
                            }
                            c.args
                                .iter()
                                .zip(&callee.params)
                                .filter(|(_, p)| p.take)
                                .try_for_each(|(a, _)| self.owned(a, locals))
                        } else {
                            Ok(())
                        }
                    }
                    Expr::StructLit(s) => s.fields.iter().try_for_each(|field| {
                        if self.holds_host(&field.value, locals) {
                            return Err(error(
                                e.line(),
                                e.col(),
                                "borrow_escape",
                                "a host view cannot be stored in a record",
                            ));
                        }
                        if self.ref_field(e, &field.name) {
                            self.provenance(&field.value, locals).map(|_| ())
                        } else {
                            self.owned(&field.value, locals)
                        }
                    }),
                    Expr::EnumCtor(x) => x.args.iter().try_for_each(|a| {
                        if expr_ty(a)
                            .as_deref()
                            .is_some_and(|t| self.records.contains_key(t))
                        {
                            self.provenance(a, locals).map(|_| ())
                        } else {
                            self.owned(a, locals)
                        }
                    }),
                    Expr::Ctor(_) if expr_ty(e).as_deref().is_some_and(is_view_wrapper) => {
                        self.provenance(e, locals).map(|_| ())
                    }
                    Expr::Ctor(x) => x.arg.iter().try_for_each(|a| self.owned(a, locals)),
                    _ => Ok(()),
                };
                failure = result.err();
                if matches!(st, Stmt::Par(_))
                    && (self.is_view(e, locals)
                        || expr_ty(e).as_deref().is_some_and(|ty| {
                            self.records.contains_key(ty) || self.enums.contains_key(ty)
                        }))
                {
                    failure = Some(signature(e.line(), e.col()));
                }
            });
            if let Some(e) = failure {
                return Err(e);
            }
        }
        match st {
            Stmt::Let(s) if s.is_place() => {}
            Stmt::Let(s)
                if key_table(s)
                    || s.mutable && is_option_str_view(&s.ty)
                    || is_view_list(s)
                    || is_record_view_list(s)
                    || self.doc_lists.borrow().contains(&s.name) =>
            {
                let names = self.visible.borrow().iter().cloned().collect();
                self.list_scope.borrow_mut().insert(s.name.clone(), names);
                if s.mutable && is_option_str_view(&s.ty)
                    || key_table(s) && matches!(&s.value, Expr::Call(c) if !key_call(c))
                {
                    self.list_push(&s.name, &s.value, locals)?;
                }
                let roots = self
                    .lists
                    .borrow()
                    .get(&s.name)
                    .cloned()
                    .unwrap_or_default();
                undo.push((
                    s.name.clone(),
                    locals.insert(s.name.clone(), Origin::View(roots)),
                ));
            }
            Stmt::Let(s) if self.borrow_let(s) => {
                let roots = self.provenance(&s.value, locals)?;
                let origin = if self.scoped_let(s) {
                    Origin::Scoped(roots)
                } else {
                    Origin::View(roots)
                };
                undo.push((s.name.clone(), locals.insert(s.name.clone(), origin)));
            }
            Stmt::Let(s) => self.owned(&s.value, locals)?,
            // R-6g9-18: the push already added the element's provenance to the list.
            Stmt::Assign(s) if self.preserves_collection_loans(s) => {}
            Stmt::Assign(s)
                if self.lists.borrow().contains_key(&s.name)
                    && expr_ty(&s.value).as_deref().is_some_and(is_option_str_view) =>
            {
                self.list_push(&s.name, &s.value, locals)?;
                return Ok(Some(self.provenance(&s.value, locals)?));
            }
            Stmt::Assign(s) => {
                return self.check_store(&s.name, &s.value, true, st.position(), locals)
            }
            Stmt::FieldAssign(s) => {
                if self.holds_host(&s.value, locals) {
                    return Err(error(
                        s.line,
                        s.col,
                        "borrow_escape",
                        "a host view cannot be stored in a record",
                    ));
                }
                self.check_store(&s.name, &s.value, s.ref_store, st.position(), locals)?;
            }
            Stmt::Return(s) => {
                if let Some(value) = &s.value {
                    if self.holds_host(value, locals) {
                        return Err(error(
                            s.line,
                            s.col,
                            "borrow_escape",
                            "a host view cannot be returned",
                        ));
                    }
                    if let Some(from) = &f.borrow_from {
                        let roots = if record_result(f).is_some() {
                            let Expr::Ctor(c) = value else {
                                return Err(signature(s.line, s.col));
                            };
                            let Some(arg) = c.arg.as_deref() else {
                                return Ok(None);
                            };
                            let source = match arg {
                                Expr::Call(get)
                                    if get.name == "vec_get"
                                        && !self.functions.contains_key("vec_get")
                                        && get.args.len() == 2 =>
                                {
                                    &get.args[0]
                                }
                                _ => arg,
                            };
                            let Some(root) = place_root(source) else {
                                return Err(signature(s.line, s.col));
                            };
                            let element = matches!(arg, Expr::Call(_));
                            if !(from.iter().any(|n| n == root)
                                && matches!(locals.get(root), Some(Origin::Param))
                                || element
                                    && matches!(locals.get(root), Some(Origin::View(held)) if !held.is_empty()))
                            {
                                return Err(error(
                                    s.line,
                                    s.col,
                                    "borrow_escape",
                                    "record must come from the declared read parameter",
                                ));
                            }
                            self.provenance(source, locals)?
                        } else {
                            self.provenance(value, locals)?
                        };
                        // A bare parameter root is permitted only beside one of its lent field paths.
                        // LG7-4 (R-6g9-24): `from(a)` covers a's owned field storage `a.f..` too
                        // (a plain record parameter; a borrowing struct's `from` names only its loans)
                        let record = |entry: &str| {
                            f.params.iter().any(|p| {
                                p.name == entry
                                    && self.structs.contains(p.ty.as_str())
                                    && !self.records.contains_key(p.ty.as_str())
                            })
                        };
                        let listed = |root: &str| {
                            from.iter().any(|entry| {
                                entry == root
                                    || record(entry)
                                        && root
                                            .strip_prefix(entry.as_str())
                                            .is_some_and(|rest| rest.starts_with('.'))
                            })
                        };
                        if roots.keys().any(|source| {
                            !listed(&source.root)
                                && !roots.keys().any(|other| {
                                    listed(&other.root)
                                        && other
                                            .root
                                            .strip_prefix(source.root.as_str())
                                            .is_some_and(|rest| rest.starts_with('.'))
                                })
                        }) {
                            return Err(error(
                                s.line,
                                s.col,
                                "borrow_escape",
                                "returned value borrows outside its from-list",
                            ));
                        }
                    } else {
                        self.owned(value, locals)?;
                    }
                }
            }
            _ => {}
        }
        Ok(None)
    }

    // R-6g9-6: stores may only reuse the provenance already held by the target. Returns the provenance of a
    // borrowing store.
    fn check_store(
        &self,
        name: &str,
        value: &Expr,
        borrow_store: bool,
        (line, col): (i64, i64),
        locals: &HashMap<String, Origin>,
    ) -> Res<Option<Roots>> {
        if borrow_store {
            let held = locals.get(name);
            if matches!(held, Some(Origin::View(_) | Origin::Param)) {
                let roots = self.provenance(value, locals)?;
                if roots.iter().any(|(source, access)| match held {
                    Some(Origin::View(held)) => held.get(source).is_none_or(|prev| access > prev),
                    _ => source.root != name || source.binding.is_some() || *access != Access::Read,
                }) {
                    return Err(PruvError::new(
                        "type",
                        line,
                        col,
                        "borrow_escape",
                        format!("{name} can only hold data it already borrows"),
                        "build it from a view of the same source, or bind a new borrowing local",
                    ));
                }
                return Ok(Some(roots));
            }
        }
        self.owned(value, locals).map(|_| None)
    }

    fn scoped_let(&self, s: &Let) -> bool {
        self.handles.contains(s.ty.as_str())
            && matches!(&s.value, Expr::Call(c)
            if self.functions.get(c.name.as_str()).is_some_and(|g| g.trusted() && g.borrow_from.is_some()))
    }

    fn borrow_let(&self, s: &Let) -> bool {
        s.borrowed
            || self.records.contains_key(s.ty.as_str())
            || self.enums.contains_key(s.ty.as_str())
            || self.doc_lists.borrow().contains(&s.name)
            || self.scoped_let(s)
    }

    /// Adds the statements of `body` to `graph` in pre-order; `incoming` are the points that flow into the block.
    /// Returns the points that flow out of it, at most one: every `if` / `match` ends in one synthetic join point.
    /// `locals` (provenance) and `scope` (visible borrow variable -> bit) are one shared mutable map each; the block
    /// logs every insert in an undo log and restores both in reverse order before returning, so the caller sees
    /// them unchanged (a shadowing `let v = subview(v, ..)` still reads the old `v` while computing provenance).
    fn build<'a>(
        &self,
        f: &Function,
        body: &'a [Stmt],
        mut incoming: Vec<usize>,
        locals: &mut HashMap<String, Origin>,
        scope: &mut HashMap<&'a str, usize>,
        graph: &mut Graph,
    ) -> Vec<usize> {
        let mut locals_undo: Vec<(String, Option<Origin>)> = Vec::new();
        let mut scope_undo: Vec<(&'a str, Option<usize>)> = Vec::new();
        let visible = self.visible.borrow().len();
        // After the last conditional or loop write, an unconditional option
        // replacement has exactly the RHS roots. Earlier joins keep their union.
        let mut last_join = HashMap::new();
        let top = graph.points.is_empty();
        if top
            && !self.lists.borrow().is_empty()
            && body
                .iter()
                .any(|st| matches!(st, Stmt::Let(l) if l.mutable && is_option_str_view(&l.ty)))
        {
            for (i, st) in body.iter().enumerate() {
                if !matches!(st, Stmt::Assign(_)) {
                    crate::check::walk_assignments(std::slice::from_ref(st), &mut |name, _| {
                        last_join.insert(name.to_owned(), i);
                    });
                }
            }
        }
        for (i, st) in body.iter().enumerate() {
            // P10 (G-B4-Q1): a store of a copied scalar evaluates its operands (index, then value) into locals
            // before it writes the target, so those operands are their own point: a view whose last read is in
            // them is dead at the write, as under NLL.
            let read_first = match st {
                Stmt::IndexAssign(s) => is_copy(&s.value),
                Stmt::FieldAssign(s) => !s.ref_store && is_copy(&s.value),
                _ => false,
            };
            if read_first {
                let n = graph.points.len();
                for p in incoming {
                    graph.points[p].succ.push(n);
                }
                let mut point = Point {
                    succ: Vec::new(),
                    gen: Vec::new(),
                    kill: None,
                    uses: Vec::new(),
                    site: st.position(),
                    own_move: None,
                };
                let mut operands = Vec::new();
                walk_statement(
                    st,
                    &mut |e| operands.push(e),
                    &mut |_, _, _, _| {},
                    &mut |_| {},
                );
                for e in operands {
                    expr_accesses(&self.functions, e, &mut |name, path, access| {
                        point.gen.extend(scope.get(name).copied());
                        point.uses.push((name.to_owned(), path.to_vec(), access));
                    });
                }
                graph.points.push(point);
                incoming = vec![n];
            }
            let n = graph.points.len();
            for p in incoming {
                graph.points[p].succ.push(n);
            }
            let mut point = Point {
                succ: Vec::new(),
                gen: Vec::new(),
                kill: None,
                uses: Vec::new(),
                site: st.position(),
                own_move: None,
            };
            // R-6g9-6: a whole rebind kills the old loan. Its target still counts as a write.
            if let Stmt::Assign(s) = st {
                // R-6g9-18: a self push keeps the list's loans (they only grow).
                if matches!(locals.get(&s.name), Some(Origin::View(_)))
                    && !self.preserves_collection_loans(s)
                {
                    point.kill = scope.get(s.name.as_str()).copied();
                }
            }
            // A consuming Option<R> field match transfers the payload to its binder.
            // A live view of the owner must not observe the moved-out storage.
            if let Stmt::Match(m) = st {
                if !m.borrow
                    && matches!(&m.scrutinee, Expr::FieldAccess(_))
                    && expr_ty(&m.scrutinee)
                        .as_deref()
                        .and_then(crate::llvmgen::host_option_payload)
                        .is_some_and(|t| self.extended.contains(t))
                {
                    let (root, path) = field_place(&m.scrutinee);
                    if let Expr::Var(v) = root {
                        point.uses.push((v.name.clone(), path, Access::Write));
                    }
                }
            }
            own_accesses(
                &self.functions,
                st,
                read_first,
                &mut |name, path, access| {
                    if !(point.kill.is_some() && point.uses.is_empty()) {
                        point.gen.extend(scope.get(name).copied());
                    }
                    point.uses.push((name.to_owned(), path.to_vec(), access));
                },
            );
            if graph.failure.is_none() {
                match self.statement(f, st, locals, &mut locals_undo) {
                    Err(e) => graph.failure = Some((n, e)),
                    // R-6g9-6: a whole rebind that moves a root its new value borrows conflicts like a `let`.
                    Ok(Some(roots)) if point.kill.is_some() => {
                        point.own_move = moved_root(st, &roots);
                        if let Stmt::Assign(a) = st {
                            if top
                                && expr_ty(&a.value).as_deref().is_some_and(is_option_str_view)
                                && last_join.get(&a.name).is_none_or(|&j| i > j)
                            {
                                let bit = graph.borrows.len();
                                point.kill = Some(bit);
                                scope_undo.push((&a.name, scope.insert(&a.name, bit)));
                                locals_undo.push((
                                    a.name.clone(),
                                    locals.insert(a.name.clone(), Origin::View(roots.clone())),
                                ));
                                graph.borrows.push(roots);
                            }
                        }
                    }
                    Ok(_) => {}
                }
            }
            if let Stmt::Let(s) = st {
                if s.is_place() {
                    let (root, footprint) = &self.place_functions[&f.name][&(s.line, s.col)];
                    point
                        .uses
                        .insert(0, (root.clone(), footprint.clone(), Access::Write));
                    point.gen.extend(scope.get(root.as_str()).copied());
                    let bit = graph.borrows.len();
                    let source = Source {
                        root: root.clone(),
                        binding: Some(bit),
                        fields: Vec::new(),
                    };
                    locals_undo.push((
                        s.name.clone(),
                        locals.insert(s.name.clone(), Origin::Place(source)),
                    ));
                    point.kill = Some(bit);
                    scope_undo.push((&s.name, scope.insert(&s.name, bit)));
                    graph.borrows.push(Roots::new());
                    graph
                        .places
                        .insert(bit, (s.name.clone(), root.clone(), footprint.clone()));
                } else if self.borrow_let(s) {
                    point.kill = Some(graph.borrows.len());
                    scope_undo.push((&s.name, scope.insert(&s.name, graph.borrows.len())));
                    let roots = match locals.get(&s.name) {
                        Some(Origin::View(roots) | Origin::Scoped(roots)) => roots.clone(),
                        _ => Roots::new(),
                    };
                    graph.borrows.push(roots);
                    point.own_move = moved_root(st, graph.borrows.last().unwrap());
                }
            }
            graph.points.push(point);
            if let Stmt::Let(s) = st {
                self.visible.borrow_mut().push(s.name.clone());
            }
            incoming = match st {
                Stmt::If(s) => {
                    let mut out = self.build(f, &s.then, vec![n], locals, scope, graph);
                    out.extend(self.build(f, &s.els, vec![n], locals, scope, graph));
                    graph.join(out)
                }
                Stmt::While(While { body, label, .. }) => {
                    // P5: `continue` is a back edge to the head, `break` an exit edge after the loop.
                    graph.loops.push((label.clone(), n, Vec::new()));
                    for p in self.build(f, body, vec![n], locals, scope, graph) {
                        graph.points[p].succ.push(n);
                    }
                    let mut out = graph.loops.pop().map(|l| l.2).unwrap_or_default();
                    out.insert(0, n);
                    out
                }
                Stmt::ForMap(ForMap {
                    body,
                    place,
                    key,
                    val,
                    ..
                }) => {
                    let before = self.visible.borrow().len();
                    if matches!(place, Expr::Move(_)) {
                        self.visible.borrow_mut().extend([key.clone(), val.clone()]);
                    }
                    for p in self.build(f, body, vec![n], locals, scope, graph) {
                        graph.points[p].succ.push(n);
                    }
                    self.visible.borrow_mut().truncate(before);
                    vec![n]
                }
                Stmt::Break(j) | Stmt::Continue(j) => {
                    let brk = matches!(st, Stmt::Break(_));
                    if let Some(l) = graph
                        .loops
                        .iter_mut()
                        .rev()
                        .find(|l| j.label.is_none() || l.0 == j.label)
                    {
                        if brk {
                            l.2.push(n)
                        } else {
                            let head = l.1;
                            graph.points[n].succ.push(head)
                        }
                    }
                    Vec::new()
                }
                Stmt::Match(s) => {
                    let mut out = Vec::new();
                    let scoped = matches!(&s.scrutinee, Expr::Call(c)
                        if self.functions.get(c.name.as_str()).is_some_and(|g| g.scoped_option().is_some()));
                    let wrapper = scoped
                        || expr_ty(&s.scrutinee)
                            .as_deref()
                            .is_some_and(is_view_wrapper);
                    for a in &s.arms {
                        let variant = expr_ty(&s.scrutinee)
                            .as_deref()
                            .and_then(|t| self.enums.get(t))
                            .and_then(|e| e.variants.iter().find(|v| v.name == a.ctor));
                        let mut entry_parent = n;
                        let mut saved = Vec::new();
                        for (i, binder) in a.binders.iter().enumerate() {
                            // LG7-4 (R-6e-31h): the Some binder of a read-matched owned payload views the place
                            if !((wrapper || s.borrow)
                                && i == 0
                                && matches!(a.ctor.as_str(), "Some" | "Ok")
                                || variant
                                    .and_then(|v| v.fields.get(i))
                                    .is_some_and(|f| self.records.contains_key(f.ty.as_str())))
                            {
                                continue;
                            }
                            let roots = match self.provenance(&s.scrutinee, locals) {
                                Ok(roots) => roots,
                                Err(e) => {
                                    graph.failure.get_or_insert((n, e));
                                    Roots::new()
                                }
                            };
                            let bit = graph.borrows.len();
                            graph.borrows.push(roots.clone());
                            // Views derived from the mutable binder must also block
                            // writes through that binder, not just through its owner.
                            let mut roots = roots;
                            if s.mutable_option {
                                merge(&mut roots, Source::direct(binder), Access::Read);
                            }
                            let origin = if scoped {
                                Origin::Scoped(roots)
                            } else {
                                Origin::View(roots)
                            };
                            let old_origin = locals.insert(binder.clone(), origin);
                            let old_bit = scope.insert(binder, bit);
                            // The arm defines a fresh loan, including when this match is in a loop.
                            let entry = graph.points.len();
                            graph.points[entry_parent].succ.push(entry);
                            entry_parent = entry;
                            graph.points.push(Point {
                                succ: Vec::new(),
                                gen: Vec::new(),
                                kill: Some(bit),
                                uses: Vec::new(),
                                site: st.position(),
                                own_move: None,
                            });
                            saved.push((binder, old_origin, old_bit));
                        }
                        out.extend(self.build(
                            f,
                            &a.body,
                            vec![entry_parent],
                            locals,
                            scope,
                            graph,
                        ));
                        for (binder, old_origin, old_bit) in saved.into_iter().rev() {
                            if let Some(old) = old_origin {
                                locals.insert(binder.clone(), old);
                            } else {
                                locals.remove(binder);
                            }
                            if let Some(old) = old_bit {
                                scope.insert(binder, old);
                            } else {
                                scope.remove(binder.as_str());
                            }
                        }
                    }
                    graph.join(out)
                }
                Stmt::Return(_) => Vec::new(),
                _ => vec![n],
            };
        }
        self.visible.borrow_mut().truncate(visible);
        for (name, old) in scope_undo.into_iter().rev() {
            match old {
                Some(bit) => {
                    scope.insert(name, bit);
                }
                None => {
                    scope.remove(name);
                }
            }
        }
        for (name, old) in locals_undo.into_iter().rev() {
            match old {
                Some(roots) => {
                    locals.insert(name, roots);
                }
                None => {
                    locals.remove(&name);
                }
            }
        }
        incoming
    }
}

pub(crate) fn check(
    prog: &Program,
    place_functions: &PlaceFunctions,
    extended: &HashSet<String>,
) -> Res<()> {
    let has_views = first_borrow(prog).is_some()
        || prog
            .types
            .iter()
            .any(|d| matches!(d, TypeDecl::Struct(s) if s.is_handle()));
    if !has_views && place_functions.is_empty() {
        return Ok(());
    }
    let analysis = Analysis {
        extended,
        handles: prog
            .types
            .iter()
            .filter_map(|d| match d {
                TypeDecl::Struct(s) if s.is_handle() => Some(s.name.as_str()),
                _ => None,
            })
            .collect(),
        has_host_views: prog.functions.iter().any(crate::foreign::host_view),
        lists: RefCell::default(),
        list_scope: RefCell::default(),
        visible: RefCell::default(),
        collecting: Cell::new(false),
        doc_lists: RefCell::default(),
        place_functions,
        functions: prog
            .functions
            .iter()
            .map(|f| (f.name.as_str(), f))
            .collect(),
        enums: prog
            .types
            .iter()
            .filter_map(|d| match d {
                TypeDecl::Enum(e) if e.borrowing => Some((e.name.as_str(), e)),
                _ => None,
            })
            .collect(),
        records: prog
            .types
            .iter()
            .filter_map(|d| match d {
                TypeDecl::Struct(s) if borrowing_struct(d) => Some((s.name.as_str(), s)),
                _ => None,
            })
            .collect(),
        structs: prog
            .types
            .iter()
            .filter_map(|d| match d {
                TypeDecl::Struct(s) => Some(s.name.as_str()),
                _ => None,
            })
            .collect(),
    };
    for f in &prog.functions {
        if !has_views && !place_functions.contains_key(&f.name) {
            continue;
        }
        let mut graph = Graph::default();
        // R-6g9-6: parameters hold provenance, but have no local liveness bit.
        let mut locals: HashMap<String, Origin> = f
            .params
            .iter()
            .filter_map(|p| {
                let read = !p.take && p.mode_pos.is_none();
                let ty = GType::from_key(&p.ty);
                let doc_list = read
                    && ty.name == "vec"
                    && ty.args.len() == 1
                    && analysis.records.contains_key(ty.args[0].name.as_str());
                (doc_list
                    || analysis.records.contains_key(ty.name.as_str())
                    || (read && analysis.structs.contains(ty.name.as_str())))
                .then(|| (p.name.clone(), Origin::Param))
            })
            .collect();
        let mut lists = view_lists(f, &analysis.functions)?;
        // R-6g9-22: like a view list, a borrowed table's name is declared once in its function (provenance is per name)
        let (mut tables, mut declared): (Vec<String>, Vec<(String, i64, i64)>) =
            (Vec::new(), Vec::new());
        crate::foreign_shim::walk_stmts(&f.body, &mut |n| match n {
            Node::Let(l) => {
                if key_table(l) || l.mutable && is_option_str_view(&l.ty) {
                    tables.push(l.name.clone());
                }
                declared.push((l.name.clone(), l.line, l.col));
            }
            Node::ForMap(m) => {
                declared.push((m.key.clone(), m.line, m.col));
                declared.push((m.val.clone(), m.line, m.col));
            }
            _ => {}
        });
        arm_binders(&f.body, &mut declared);
        if (record_result(f).is_some()
            || record_list_result(f).is_some()
            || f.borrowed_result && table_type(&f.ret))
            && declared
                .iter()
                .any(|(n, _, _)| f.borrow_from.iter().flatten().any(|source| source == n))
        {
            return Err(signature(f.line, f.col));
        }
        for t in tables.iter().chain(&lists) {
            if let Some((_, line, col)) = declared.iter().filter(|(n, _, _)| n == t).nth(1) {
                return Err(signature(*line, *col));
            }
            if f.params.iter().any(|p| &p.name == t) {
                return Err(signature(f.line, f.col));
            }
        }
        for p in f.params.iter().filter(|p| read_text_list(p)) {
            if declared.iter().any(|(n, _, _)| n == &p.name) {
                return Err(signature(f.line, f.col));
            }
            lists.push(p.name.clone());
        }
        let output = f
            .params
            .iter()
            .find_map(|p| p.view_source.map(|i| (&p.name, &f.params[i].name)));
        if let Some((name, source)) = output {
            if declared.iter().any(|(n, _, _)| n == name || n == source) {
                return Err(signature(f.line, f.col));
            }
            lists.push(name.clone());
        }
        lists.extend(tables);
        let docs = doc_lists(f, &analysis)?;
        *analysis.doc_lists.borrow_mut() = docs.iter().cloned().collect();
        lists.extend(docs);
        *analysis.lists.borrow_mut() = lists
            .iter()
            .map(|name| (name.clone(), Roots::new()))
            .collect();
        analysis.list_scope.borrow_mut().clear();
        if let Some((name, source)) = output {
            analysis
                .list_scope
                .borrow_mut()
                .insert(name.clone(), HashSet::from([source.clone()]));
        }
        let params = || f.params.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
        if !lists.is_empty() {
            // R-6g9-10: an element read carries the list's provenance, which a later push can grow: repeat until the
            // union of the pushes is stable (each pass only adds sources; at most one pass per list plus one).
            analysis.collecting.set(true);
            for _ in 0..=lists.len() {
                let before = analysis.lists.borrow().clone();
                *analysis.visible.borrow_mut() = params();
                let mut scratch_locals = locals
                    .iter()
                    .map(|(k, _)| (k.clone(), Origin::Param))
                    .collect();
                analysis.build(
                    f,
                    &f.body,
                    Vec::new(),
                    &mut scratch_locals,
                    &mut HashMap::new(),
                    &mut Graph::default(),
                );
                if *analysis.lists.borrow() == before {
                    break;
                }
            }
            analysis.collecting.set(false);
        }
        *analysis.visible.borrow_mut() = params();
        analysis.build(
            f,
            &f.body,
            Vec::new(),
            &mut locals,
            &mut HashMap::new(),
            &mut graph,
        );
        graph.conflicts()?;
    }
    Ok(())
}

/// R-6g9-18: the document lists of `f` (`let mut v: Vec<B> = vec_new::<B>()`, B a borrowing struct) and its read
/// `Vec<B>` parameters. Their names may only appear in a self push `v = vec_push::<B>(move v, move b)` (b a whole
/// local or binder), in `len(v)`, as a direct argument to a read `Vec<B>` parameter, or in `vec_get::<B>(v, i)` as a
/// direct argument to a read B parameter that is not in the callee's from-list. Returns the local lists.
fn doc_lists(f: &Function, analysis: &Analysis) -> Res<Vec<String>> {
    let elem = |ty: &str| {
        let t = GType::from_key(ty);
        (t.owner.is_none() && t.name == "vec" && t.args.len() == 1 && t.args[0].args.is_empty())
            .then(|| t.args[0].name.clone())
            .filter(|b| analysis.records.contains_key(b.as_str()))
    };
    let mut lists = Vec::new();
    let mut names: Vec<(String, i64, i64)> = Vec::new();
    crate::foreign_shim::walk_stmts(&f.body, &mut |node| {
        if let Node::Let(s) = node {
            if !s.is_place() && elem(&s.ty).is_some() {
                lists.push(s.name.clone());
            }
            names.push((s.name.clone(), s.line, s.col));
        }
    });
    let mut set: HashSet<String> = f
        .params
        .iter()
        .filter(|p| elem(&p.ty).is_some())
        .map(|p| p.name.clone())
        .collect();
    for list in &lists {
        if let Some((_, line, col)) = names.iter().filter(|(n, _, _)| n == list).nth(1) {
            return Err(signature(*line, *col));
        }
        if f.params.iter().any(|p| &p.name == list) {
            return Err(signature(f.line, f.col));
        }
        set.insert(list.clone());
    }
    if analysis.records.is_empty() {
        return Ok(lists);
    }
    let records: HashSet<&str> = analysis.records.keys().copied().collect();
    struct V<'s, 'a> {
        set: &'s HashSet<String>,
        records: &'s HashSet<&'s str>,
        functions: &'s HashMap<&'a str, &'a Function>,
    }
    impl V<'_, '_> {
        fn name<'e>(&self, e: &'e Expr) -> Option<&'e str> {
            match e {
                Expr::Var(v) if self.set.contains(&v.name) => Some(&v.name),
                _ => None,
            }
        }
        fn uses(&self, e: &Expr) -> Res<()> {
            let escape = |line, col| {
                error(line, col, "borrow_escape",
                "a Vec of a borrowing struct can only be pushed to, measured, read by element into a call, or passed")
            };
            match e {
                Expr::Call(c)
                    if c.name == "len" && c.args.len() == 1 && self.name(&c.args[0]).is_some() =>
                {
                    Ok(())
                }
                // `v[i]` type-checks only in a contract (contract_only elsewhere): a proof-only read of the list
                Expr::Index(x) if self.name(&x.array).is_some() => self.uses(&x.index),
                // a list exists only as a declared local: `vec_new::<B>()` anywhere but its initializer would be an
                // unnamed list the provenance analysis does not track
                Expr::Call(c)
                    if c.name == "vec_new"
                        && !self.functions.contains_key("vec_new")
                        && matches!(c.targs.as_deref(), Some([t]) if t.owner.is_none() && self.records.contains(t.name.as_str())) =>
                {
                    Err(escape(c.line, c.col))
                }
                Expr::Call(c)
                    if !c.name.starts_with("vec_")
                        || self.functions.contains_key(c.name.as_str()) =>
                {
                    let callee = self.functions.get(c.name.as_str());
                    for (i, a) in c.args.iter().enumerate() {
                        let param = callee.and_then(|f| f.params.get(i).map(|p| (f, p)));
                        let read = param.is_some_and(|(_, p)| !p.take && p.mode_pos.is_none());
                        let lent = param.is_some_and(|(f, p)| {
                            f.borrow_from.as_ref().is_some_and(|from| {
                                from.iter().any(|n| {
                                    n == &p.name
                                        || n.strip_prefix(p.name.as_str())
                                            .is_some_and(|r| r.starts_with('.'))
                                })
                            })
                        });
                        if read
                            && self.name(a).is_some()
                            && param.is_some_and(|(_, p)| GType::from_key(&p.ty).name == "vec")
                        {
                            continue;
                        }
                        if let Expr::Call(g) = a {
                            if g.name == "vec_get"
                                && !self.functions.contains_key("vec_get")
                                && g.args.len() == 2
                                && self.name(&g.args[0]).is_some()
                            {
                                if !read || lent || callee.is_none() {
                                    return Err(escape(g.line, g.col));
                                }
                                self.uses(&g.args[1])?;
                                continue;
                            }
                        }
                        self.uses(a)?;
                    }
                    Ok(())
                }
                Expr::Var(v) if self.set.contains(&v.name) => Err(escape(v.line, v.col)),
                Expr::Move(m) if self.set.contains(&m.name) => Err(escape(m.line, m.col)),
                _ => crate::refine::kids(e)
                    .into_iter()
                    .try_for_each(|k| self.uses(k)),
            }
        }
        fn block(&self, body: &[Stmt]) -> Res<()> {
            for st in body {
                if let Stmt::Assign(s) = st {
                    if self.set.contains(&s.name) {
                        let Expr::Call(c) = &s.value else {
                            return Err(error(
                                s.line,
                                s.col,
                                "borrow_escape",
                                "a Vec of a borrowing struct can only be rebound by its own push",
                            ));
                        };
                        let own = c.name == "vec_push"
                            && !self.functions.contains_key("vec_push")
                            && c.args.len() == 2
                            && matches!(&c.args[0], Expr::Move(m) if m.name == s.name && m.fields.is_empty())
                            && matches!(&c.args[1], Expr::Move(m) if m.fields.is_empty() && !self.set.contains(&m.name));
                        if !own {
                            return Err(error(s.line, s.col, "borrow_escape",
                                "a Vec of a borrowing struct can only be rebound by its own push of a whole local"));
                        }
                        continue;
                    }
                }
                let (mut exprs, mut writes, mut blocks) = (Vec::new(), Vec::new(), Vec::new());
                walk_statement(
                    st,
                    &mut |e| exprs.push(e),
                    &mut |name, _, line, col| writes.push((name, line, col)),
                    &mut |b| blocks.push(b),
                );
                if let Some((_, line, col)) = writes
                    .into_iter()
                    .find(|(name, _, _)| self.set.contains(*name))
                {
                    return Err(error(
                        line,
                        col,
                        "borrow_escape",
                        "a Vec of a borrowing struct cannot be written in place",
                    ));
                }
                if let Stmt::Let(s) = st {
                    if self.set.contains(&s.name)
                        && matches!(&s.value, Expr::Call(c) if c.name == "vec_new")
                    {
                        blocks.into_iter().try_for_each(|b| self.block(b))?;
                        continue;
                    }
                }
                exprs.into_iter().try_for_each(|e| self.uses(e))?;
                blocks.into_iter().try_for_each(|b| self.block(b))?;
            }
            Ok(())
        }
    }
    V {
        set: &set,
        records: &records,
        functions: &analysis.functions,
    }
    .block(&f.body)?;
    Ok(lists)
}

/// R-6g9-10: a local or inout view list may only be forwarded to a matching output, pushed to, read
/// (`vec_get(l, i)`, `len(l)`), cleared or reserved; any other use of its name (a move, an argument, a return, a
/// store) would let it escape. Each list name is bound once in the function.
fn view_lists(f: &Function, funcs: &HashMap<&str, &Function>) -> Res<Vec<String>> {
    let mut lists = Vec::new();
    let mut records = HashSet::new();
    let mut reads = HashSet::new();
    crate::foreign_shim::walk_stmts(&f.body, &mut |node| {
        if let Node::Let(s) = node {
            let record = is_record_view_list(s);
            if record {
                records.insert(s.name.clone());
            }
            if is_view_list(s) || record {
                lists.push(s.name.clone());
            }
            if s.borrowed
                && matches!(&s.value, Expr::Call(c) if c.name == "vec_get")
                && struct_key(&s.ty)
            {
                reads.insert(&s.value as *const Expr);
            }
        }
    });
    if !records.is_empty() {
        let mut invalid = None;
        crate::foreign_shim::walk_stmts(&f.body, &mut |node| {
            if let Node::Expr(e @ Expr::Call(c)) = node {
                if c.name == "vec_get"
                    && matches!(c.args.first(), Some(Expr::Var(v)) if records.contains(v.name.as_str()))
                    && !reads.contains(&(e as *const Expr))
                {
                    invalid = Some(error(
                        c.line,
                        c.col,
                        "borrow_escape",
                        "bind a record view to a ref local",
                    ));
                }
            }
        });
        if let Some(err) = invalid {
            return Err(err);
        }
    }
    let outputs = f
        .params
        .iter()
        .filter(|p| p.view_source.is_some() || read_text_list(p))
        .map(|p| p.name.as_str());
    if lists.is_empty() && outputs.clone().next().is_none() {
        return Ok(lists);
    }
    let set: HashSet<&str> = lists.iter().map(String::as_str).chain(outputs).collect();
    // a program's own `vec_join` keeps the name (R-6g9-16), so passing the list to it is an escape
    fn uses(e: &Expr, set: &HashSet<&str>, funcs: &HashMap<&str, &Function>) -> Res<()> {
        let escape = |line, col| {
            error(
                line,
                col,
                "borrow_escape",
                "a Vec<ref str> list cannot leave its function's operations",
            )
        };
        let list = |a: &Expr, inout: bool| match (a, inout) {
            (Expr::InoutArg(x), true) => {
                matches!(&*x.expr, Expr::Var(v) if set.contains(v.name.as_str()))
            }
            (Expr::Var(v), false) => set.contains(v.name.as_str()),
            _ => false,
        };
        match e {
            Expr::Call(c)
                if matches!(
                    c.name.as_str(),
                    "vec_push"
                        | "vec_clear"
                        | "vec_truncate"
                        | "vec_reverse"
                        | "vec_sort_by"
                        | "vec_sort_by_key"
                        | "vec_sort_unstable_by"
                        | "vec_sort_unstable_by_key"
                        | "vec_reserve"
                        | "vec_pop"
                ) && c.args.first().is_some_and(|a| list(a, true)) =>
            {
                c.args[1..].iter().try_for_each(|a| uses(a, set, funcs))
            }
            Expr::Call(c)
                if (matches!(
                    c.name.as_str(),
                    "vec_get" | "len" | "vec_views_len" | "pruv_vec_join"
                ) || c.name == "vec_join" && !funcs.contains_key("vec_join"))
                    && c.args.first().is_some_and(|a| list(a, false)) =>
            {
                c.args[1..].iter().try_for_each(|a| uses(a, set, funcs))
            }
            Expr::Call(c) if funcs.contains_key(c.name.as_str()) => {
                let params = &funcs[c.name.as_str()].params;
                c.args.iter().enumerate().try_for_each(|(i, a)| {
                    if list(a, true) && params.get(i).is_some_and(|p| p.view_source.is_some())
                        || list(a, false) && params.get(i).is_some_and(read_text_list)
                    {
                        Ok(())
                    } else {
                        uses(a, set, funcs)
                    }
                })
            }
            Expr::Var(v) if set.contains(v.name.as_str()) => Err(escape(v.line, v.col)),
            Expr::Move(m) if set.contains(m.name.as_str()) => Err(escape(m.line, m.col)),
            _ => crate::refine::kids(e)
                .into_iter()
                .try_for_each(|k| uses(k, set, funcs)),
        }
    }
    fn block(
        body: &[Stmt],
        set: &HashSet<&str>,
        funcs: &HashMap<&str, &Function>,
        result: bool,
    ) -> Res<()> {
        for st in body {
            if result
                && matches!(st, Stmt::Return(Return { value: Some(Expr::Move(m)), .. })
                if m.fields.is_empty() && set.contains(m.name.as_str()))
            {
                continue;
            }
            let (mut exprs, mut writes, mut blocks) = (Vec::new(), Vec::new(), Vec::new());
            walk_statement(
                st,
                &mut |e| exprs.push(e),
                &mut |name, _, line, col| writes.push((name, line, col)),
                &mut |b| blocks.push(b),
            );
            if let Some((_, line, col)) = writes.into_iter().find(|(name, _, _)| set.contains(name))
            {
                return Err(error(
                    line,
                    col,
                    "borrow_escape",
                    "a Vec<ref str> list cannot be reassigned",
                ));
            }
            exprs.into_iter().try_for_each(|e| uses(e, set, funcs))?;
            blocks
                .into_iter()
                .try_for_each(|b| block(b, set, funcs, result))?;
        }
        Ok(())
    }
    block(
        &f.body,
        &set,
        funcs,
        text_list_result(f) || record_list_result(f).is_some(),
    )?;
    Ok(lists)
}

#[cfg(test)]
mod tests {
    #[test]
    fn forward_slice_key_table() {
        let src = "fn make(xs: [String]) -> HashSet<ref str> from(xs) ! alloc {
                let mut s: HashSet<ref str> = set_new::<ref str>();
                if len(xs) > 0 {
                    let added: bool = set_insert::<ref str>(inout s, vec_get::<String>(xs, 0));
                }
                return move s;
            }
            fn forward(xs: Vec<String>) -> HashSet<ref str> from(xs) ! alloc {
                let keys: HashSet<ref str> = make(xs);
                return move keys;
            }
            pub fn count(xs: Vec<String>) -> i64 ! alloc {
                let keys: HashSet<ref str> = forward(xs);
                return len(keys);
            }";
        let mut unit = crate::modules::load_source(std::path::Path::new("main.pruv"), src)
            .unwrap_or_else(|_| panic!("load"));
        crate::check::check_explicit(&mut unit.prog, unit.g4.as_mut().unwrap(), &[]).unwrap();
    }

    #[test]
    fn list_and_option_sources_are_checked_before_emission() {
        for (code, src) in [
            ("borrow_signature", "pub struct R { s: String }
                pub fn f(a: R) -> Option<ref R> { return Some(a); }"),
            ("borrow_signature", "pub struct R { s: String }
                pub fn f(take a: R) -> Option<ref R> from(a) { return Some(a); }"),
            ("borrow_escape", "pub struct R { s: String }
                pub fn f(a: R, b: R) -> Option<ref R> from(a) { return Some(b); }"),
            ("borrow_escape", "pub struct R { s: String }
                pub fn f(a: R) -> Option<ref R> from(a) ! alloc {
                    let r: R = R { s: string_new() }; return Some(r);
                }"),
            ("borrow_signature", "pub struct R { s: String }
                pub fn f(a: R) -> Option<ref R> from(a) ! alloc { return Some(R { s: string_new() }); }"),
            ("borrow_signature", "pub struct R { s: String }
                pub fn f(a: R) -> Option<ref R> from(a) { return Some(a); }
                pub fn h(a: R) -> Option<R> { return f(a); }"),
            ("borrow_escape", "pub struct R { s: String }
                pub struct Batch { files: Vec<R> }
                pub struct Session { rows: Vec<Batch>, name: String }
                pub fn f(a: Session, b: Session) -> Option<ref R> from(a) {
                    if len(b.rows) > 0 {
                        let row: ref Batch = vec_get::<Batch>(b.rows, 0);
                        if len(row.files) > 0 { return Some(vec_get::<R>(row.files, 0)); }
                    }
                    return None;
                }"),
            ("borrow_escape", "pub fn outside(t: str, ids: Vec<String>) -> Vec<ref str> from(t) ! alloc {
                let mut out: Vec<ref str> = vec_new::<ref str>();
                if len(ids) > 0 { vec_push::<ref str>(inout out, vec_get::<String>(ids, 0)); }
                return move out;
            }"),
            ("borrow_escape", "pub fn f(a: str, b: str) -> Vec<ref str> from(a) ! alloc {
                let mut v: Vec<ref str> = vec_new::<ref str>();
                vec_push::<ref str>(inout v, b);
                return move v;
            }"),
            ("borrow_escape", "pub fn f(a: str) -> Vec<ref str> from(a) ! alloc {
                let t: String = string_from(a);
                let mut v: Vec<ref str> = vec_new::<ref str>();
                vec_push::<ref str>(inout v, t);
                return move v;
            }"),
            ("borrow_escape", "pub fn f(a: str) -> Vec<ref str> from(a) ! alloc {
                let mut v: Vec<String> = vec_new::<String>();
                return move v;
            }"),
            ("borrow_escape", "pub fn f(a: str, v: Vec<String>) -> Option<ref str> from(a) {
                if len(v) == 0 { return None; }
                let s: ref str = vec_get::<String>(v, 0);
                return Some(s);
            }"),
            ("borrow_signature", "pub fn f(take v: Vec<String>) -> Option<ref str> from(v) { return None; }"),
            ("borrow_signature", "pub struct R { title: String }
                fn helper(s: Option<R>) -> bool { return false; }
                pub fn bad(s: Option<ref R>) -> bool { return helper(s); }"),
            ("closure_kind", "fn k(v: Vec<ref str>) -> i64 { return len(v); }
                pub fn bad() -> i64 ! alloc {
                    let mut rows: Vec<Vec<String>> = vec_new::<Vec<String>>();
                    vec_sort_by_key::<Vec<String>>(inout rows, k);
                    return len(rows);
                }"),
            ("borrow_signature", "fn lines_len(v: Vec<ref str>) -> i64 { return len(v); }
                pub fn f(v: Vec<String>) -> i64 { return lines_len(v); }"),
            ("borrow_signature", "pub fn names(s: str) -> Vec<ref str> from(s) ! alloc {
                let mut v: Vec<ref str> = vec_new::<ref str>(); return move v;
            }
            pub fn f(s: str) -> Vec<String> ! alloc { return names(s); }"),
            ("borrow_escape", "pub struct R { first: Option<String>, second: Option<String> }
                fn view(a: ref R) -> Option<ref str> from(a.first) {
                    let t: Option<ref str> = a.second; return t;
                }
                pub fn f() -> i64 { return 0; }"),
        ] {
            let mut unit = crate::modules::load_source(std::path::Path::new("main.pruv"), src)
                .unwrap_or_else(|_| panic!("load: {src}"));
            let result = crate::check::check_explicit(&mut unit.prog, unit.g4.as_mut().unwrap(), &[]);
            let Err(err) = result else { panic!("accepted: {src}") };
            assert_eq!(err.code, code, "{src}");
        }
    }
}
