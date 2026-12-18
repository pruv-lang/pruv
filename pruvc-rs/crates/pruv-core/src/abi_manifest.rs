//! GAPFIX-14c G (GAPFIX2-M1): the host ABI manifest written by `pruvc .. --backend llvm --abi-manifest PATH`.
//!
//! One JSON object per program: the raw record layout version (`layout`, the `PRUV_LAYOUT` define of the
//! `--owned-header` C header) and, per host entry, the exported symbols with their exact LLVM prototypes, the
//! parameters (name, mode, Pruv type), the result kind and how an owned result is released. The symbols and
//! prototypes are read from the emitted IR, so the manifest names exactly what the object exports.

use crate::ast::{Function, Program};
use crate::gtype::GType;
use crate::pyjson::{dumps, Json};
use crate::typeinfo::TypeTable;

/// Decl-order record layout of today's raw C entries (SPEC R-6p). A layout change bumps it with the header define.
pub const ABI_LAYOUT: i64 = 2;

/// `define <ret> @<sym>(<params>) ..` lines of `ir` whose symbol starts `<pre>pruv_abi_`: (the rest of the symbol,
/// prototype `<ret> (<params>)`). The caller matches `<name>` and `<name>__typed` exactly, so an impl method named
/// `typed` (symbol `C__typed`) stays its own entry.
fn abi_defines<'a>(ir: &'a str, pre: &str) -> Vec<(&'a str, String)> {
    let head = format!(" @{pre}pruv_abi_");
    let mut out = Vec::new();
    for line in ir.lines().filter(|l| l.starts_with("define ")) {
        let Some(at) = line.find(&head) else { continue };
        let rest = &line[at + head.len()..];
        let Some(open) = rest.find('(') else { continue };
        let sym = &rest[..open];
        let ret = line["define ".len()..at].trim();
        let Some(proto) = balanced(ret, &rest[open..]) else {
            continue;
        };
        out.push((sym, proto));
    }
    out
}

/// `<ret> (<params>)` with the parameter list cut at its matching close paren (params may hold `sret({ i64, i64 })`).
fn balanced(ret: &str, from_open: &str) -> Option<String> {
    let mut depth = 0i32;
    for (i, c) in from_open.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(format!("{ret} {}", &from_open[..=i]));
                }
            }
            _ => {}
        }
    }
    None
}

/// The type owns a heap buffer the host releases (String, Vec, array, map, or a record / sum holding one).
fn owns_heap(tt: &TypeTable, ty: &str, seen: &mut Vec<String>) -> bool {
    let Ok(t) = GType::try_from_key(ty) else {
        return false;
    };
    if matches!(
        t.name.as_str(),
        "string" | "str" | "vec" | "array" | "array_u8" | "array_u16" | "map" | "deque"
    ) || t.name.starts_with("array")
        || t.name.starts_with("vec")
    {
        return true;
    }
    if t.args.iter().any(|a| owns_heap(tt, &a.to_key(), seen)) {
        return true;
    }
    if t.is_user_type() && !seen.contains(&t.name) {
        seen.push(t.name.clone());
        if let Some(d) = tt.decl(&t.name) {
            return d.all_fields().iter().any(|f| owns_heap(tt, &f.ty, seen));
        }
    }
    false
}

/// Source spelling of a type key (`Option<i64>`, `Result<String, i64>`: a one-argument Result key has the i64 error).
fn spelled(ty: &str) -> String {
    match GType::try_from_key(ty) {
        Ok(t) if t.name == "result" && t.owner.is_none() && t.args.len() == 1 => {
            format!("Result<{}, i64>", crate::gtype::format_type(&t.args[0]))
        }
        Ok(t) => crate::gtype::format_type(&t),
        Err(_) => ty.to_string(),
    }
}

fn result_kind(tt: &TypeTable, f: &Function) -> &'static str {
    if crate::codegen::static_str_fn(f) {
        "static"
    } else if f.borrowed_result || f.borrow_from.is_some() {
        "borrowed"
    } else if owns_heap(tt, &f.ret, &mut Vec::new()) {
        "owned"
    } else {
        "value"
    }
}

/// The manifest text (one line of JSON, then a newline) for `prog` compiled to `ir`.
pub fn abi_manifest(prog: &Program, ir: &str) -> String {
    let tt = crate::llvmgen::new_tt(prog);
    let pre = crate::llvmgen::sym_prefix(prog.pkg_name.as_deref());
    let defs = abi_defines(ir, &pre);
    let mut entries = Vec::new();
    for f in &prog.functions {
        let name = crate::llvmgen::mangle(&f.name);
        let twin = format!("{name}__typed");
        let raw = defs.iter().find(|(n, _)| *n == name);
        // GAPFIX-23: a host-view entry's binding twin is `__hostview` (one more `ptr`: the call's view keep)
        let hv = format!("{name}__hostview");
        let (typed, typed_suffix) = match defs.iter().find(|(n, _)| *n == twin) {
            Some(d) => (Some(d), "__typed"),
            None => (defs.iter().find(|(n, _)| *n == hv), "__hostview"),
        };
        if raw.is_none() && typed.is_none() {
            continue;
        }
        let sym = |d: Option<&(&str, String)>, suffix: &str| match d {
            Some(_) => Json::Str(format!("{pre}pruv_abi_{name}{suffix}")),
            None => Json::Null,
        };
        let proto =
            |d: Option<&(&str, String)>| d.map_or(Json::Null, |(_, p)| Json::Str(p.clone()));
        let params = f
            .params
            .iter()
            .map(|p| {
                Json::Obj(vec![
                    ("name".into(), Json::str(&p.name)),
                    (
                        "kind".into(),
                        Json::str(if p.take {
                            "take"
                        } else if p.mode_pos.is_some() {
                            "inout"
                        } else {
                            "read"
                        }),
                    ),
                    ("type".into(), Json::Str(spelled(&p.ty))),
                ])
            })
            .collect();
        let kind = result_kind(&tt, f);
        entries.push(Json::Obj(vec![
            ("name".into(), Json::str(&f.name)),
            ("symbol".into(), sym(raw, "")),
            ("prototype".into(), proto(raw)),
            ("typed_symbol".into(), sym(typed, typed_suffix)),
            ("typed_prototype".into(), proto(typed)),
            // the raw symbol checks its arguments (any C caller); the `__typed` twin skips the checks the generated
            // Rust bindings guarantee, so only those bindings call it
            (
                "typed_caller".into(),
                if typed.is_some() {
                    Json::str("rust_bindings")
                } else {
                    Json::Null
                },
            ),
            ("params".into(), Json::Arr(params)),
            (
                "result".into(),
                Json::Obj(vec![
                    ("type".into(), Json::Str(spelled(&f.ret))),
                    ("kind".into(), Json::str(kind)),
                    (
                        "from".into(),
                        Json::Arr(
                            f.borrow_from
                                .iter()
                                .flatten()
                                .map(|s| Json::str(s))
                                .collect(),
                        ),
                    ),
                    (
                        "release".into(),
                        if kind == "owned" {
                            Json::str("pruv_owned_free_v1")
                        } else {
                            Json::Null
                        },
                    ),
                ]),
            ),
        ]));
    }
    let mut out = dumps(&Json::Obj(vec![
        ("raw_layout".into(), Json::int(ABI_LAYOUT)),
        ("entries".into(), Json::Arr(entries)),
    ]));
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prototypes_and_twins() {
        let ir = "define i64 @pruv_abi_f(i64 %a) {\nentry:\n}\n\
                  define void @pruv_abi_g(ptr sret({ i64, i64 }) align 8 %sret) {\n\
                  define void @pruv_abi_g__typed(ptr %out) alwaysinline {\n\
                  define internal i64 @f(i64 %a) {\n";
        let d = abi_defines(ir, "");
        assert_eq!(
            d,
            vec![
                ("f", "i64 (i64 %a)".to_string()),
                (
                    "g",
                    "void (ptr sret({ i64, i64 }) align 8 %sret)".to_string()
                ),
                ("g__typed", "void (ptr %out)".to_string()),
            ]
        );
        assert_eq!(
            abi_defines("define i64 @p__pruv_abi_f() {\n", "p__"),
            vec![("f", "i64 ()".to_string())]
        );
    }
}
