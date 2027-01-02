//! Traits with contracts, static dispatch only.
//!
//! The token pass `desugar` runs right after lexing. It removes every `trait Name { .. }` block and rewrites every
//! `impl Trait for Type { .. }` into an inherent `impl Type { .. }` holding the impl's functions plus synthetic
//! proof functions:
//!   * `pruv_tc_<m>`: the trait's signature and contract, body `return Self::m(args);` (contract refinement);
//!   * `pruv_tl_<law>`: `(law params) -> bool ensures result { return <law>; }` (a law, method calls opaque).
//! For each trait method it also adds the generic stub `pruv_trait_<Trait>__<m><PruvSelf: Trait>(..)` that a dot call on
//! a bounded type parameter resolves to (methods.rs); mono.rs replaces a stub call by the impl method of the concrete
//! type. Stubs and synthetic functions are removed before code generation (`strip`).
use crate::ast::{ForeignInfo, ForeignKind, Function, Program, Receiver};
use crate::diagnostic::PruvError;
use crate::lexer::{lex, reserved_name_error, Kind, Tok};

type R<T> = Result<T, PruvError>;

/// One trait method: its name, whether it has a receiver, and the source tokens of its header.
#[derive(Debug, Clone, PartialEq)]
pub struct TraitMethod {
    pub name: String,
    pub recv: Receiver,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TraitInfo {
    pub name: String,
    pub line: i64,
    pub col: i64,
    pub methods: Vec<TraitMethod>,
}

/// The traits of a program and its `impl Trait for Type` pairs (trait, type, line, col).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Traits {
    pub traits: Vec<TraitInfo>,
    pub impls: Vec<(String, String, i64, i64)>,
}

impl Traits {
    pub fn is_trait(&self, n: &str) -> bool {
        self.traits.iter().any(|t| t.name == n)
    }
    pub fn has_impl(&self, tr: &str, ty: &str) -> bool {
        let ty = ty.rsplit("::").next().unwrap_or(ty); // explicit mode qualifies the type (one module, R-6z-1)
        self.impls.iter().any(|(a, b, _, _)| a == tr && b == ty)
    }
    pub fn method(&self, tr: &str, m: &str) -> Option<&TraitMethod> {
        self.traits
            .iter()
            .find(|t| t.name == tr)
            .and_then(|t| t.methods.iter().find(|x| x.name == m))
    }
}

pub fn stub_name(tr: &str, m: &str) -> String {
    format!("pruv_trait_{tr}__{m}")
}
/// The (trait, method) of a stub name.
pub fn stub_parts(n: &str) -> Option<(&str, &str)> {
    n.rsplit("::")
        .next()?
        .strip_prefix("pruv_trait_")?
        .split_once("__")
}
/// A name without its module path (traits are one module, R-6z-1).
pub(crate) fn last_segment(n: &str) -> &str {
    n.rsplit("::").next().unwrap_or(n)
}
/// The functions of `impl tr for ty` that a stub call of `m` rests on: the method and its conformance proof.
pub(crate) fn impl_fns<'a>(
    functions: &'a [Function],
    tr: &str,
    ty: &str,
    m: &str,
) -> impl Iterator<Item = (usize, &'a Function)> {
    let (tr, ty) = (last_segment(tr), last_segment(ty));
    let want = [format!("{ty}__{m}"), format!("{ty}__pruv_tc_{tr}__{m}")];
    let wanted = move |f: &Function| want.iter().any(|w| w == last_segment(&f.name));
    functions.iter().enumerate().filter(move |(_, f)| wanted(f))
}
pub fn is_synthetic(n: &str) -> bool {
    n.contains("__pruv_tc_") || n.contains("__pruv_tl_")
}

const PRELUDE_EQ: &str = "trait Eq {
  fn eq(self, o: Self) -> bool;
  law refl(a: Self) { a.eq(a) }
  law sym(a: Self, b: Self) { a.eq(b) == b.eq(a) }
  law trans(a: Self, b: Self, c: Self) { a.eq(b) && b.eq(c) ==> a.eq(c) }
}";
const PRELUDE_ORD: &str = "trait Ord {
  fn cmp(self, o: Self) -> i64 ensures -1 <= result && result <= 1;
  law refl(a: Self) { a.cmp(a) == 0 }
  law antisym(a: Self, b: Self) { a.cmp(b) == 0 - b.cmp(a) }
  law trans(a: Self, b: Self, c: Self) { a.cmp(b) <= 0 && b.cmp(c) <= 0 ==> a.cmp(c) <= 0 }
}";

fn syntax(t: &Tok, msg: &str, fix: &str) -> PruvError {
    PruvError::new("parse", t.line, t.col, "trait_syntax", msg, fix)
}
fn impl_err(l: i64, c: i64, msg: String) -> PruvError {
    PruvError::new(
        "type",
        l,
        c,
        "trait_impl",
        msg,
        "define each trait method once in one `impl Trait for Type` block",
    )
}

fn is(t: &Tok, v: &str) -> bool {
    matches!(t.kind, Kind::Op | Kind::Kw) && t.val == v
}

/// Index of the token matching the opener at `i` (`(`, `{`, `[`).
fn matching(t: &[Tok], i: usize) -> Option<usize> {
    let mut d = 0i64;
    for (k, x) in t.iter().enumerate().skip(i) {
        if x.kind == Kind::Eof {
            return None;
        }
        if x.kind == Kind::Op && matches!(x.val.as_str(), "(" | "{" | "[") {
            d += 1;
        }
        if x.kind == Kind::Op && matches!(x.val.as_str(), ")" | "}" | "]") {
            d -= 1;
            if d == 0 {
                return Some(k);
            }
        }
    }
    None
}

/// A parsed trait item: the method header split into its parameter tokens (inside the parentheses) and the rest
/// (result and contracts), or a law (its parameter tokens and expression tokens).
#[derive(Clone)]
struct Item {
    law: bool,
    name: String,
    params: Vec<Tok>,
    rest: Vec<Tok>,
}

#[derive(Clone)]
struct Decl {
    name: String,
    line: i64,
    col: i64,
    items: Vec<Item>,
}

/// The diagnostic when a keyword stands where a trait or trait item name is expected.
fn keyword_name(t: &[Tok], i: usize) -> Option<PruvError> {
    let x = t.get(i).filter(|x| x.kind == Kind::Kw)?;
    Some(reserved_name_error(&x.val, x.line, x.col))
}

fn parse_trait(t: &[Tok], i: usize) -> R<(Decl, usize)> {
    if let Some(e) = keyword_name(t, i + 1) {
        return Err(e);
    }
    let name = t.get(i + 1).filter(|x| x.kind == Kind::Id).ok_or_else(|| {
        syntax(
            &t[i],
            "expected the trait name",
            "write `trait Name { fn .. ; }`",
        )
    })?;
    if !t.get(i + 2).is_some_and(|x| is(x, "{")) {
        return Err(syntax(
            &t[i + 2.min(t.len() - i - 1)],
            "a trait has no type parameters, supertraits or bounds",
            "write `trait Name { fn .. ; law .. }`",
        ));
    }
    let end = matching(t, i + 2)
        .ok_or_else(|| syntax(&t[i], "unclosed trait block", "close it with `}`"))?;
    let mut items = Vec::new();
    let mut k = i + 3;
    while k < end {
        let x = &t[k];
        let law = x.kind == Kind::Id && x.val == "law";
        if !(is(x, "fn") || law) {
            return Err(syntax(
                x,
                "a trait holds only `fn` signatures and `law` items",
                "write `fn m(self, ..) -> T requires .. ensures ..;` or `law name(..) { .. }`",
            ));
        }
        if let Some(e) = keyword_name(t, k + 1) {
            return Err(e);
        }
        let n = t
            .get(k + 1)
            .filter(|y| y.kind == Kind::Id)
            .ok_or_else(|| syntax(x, "expected a name", "name the item"))?;
        if !t.get(k + 2).is_some_and(|y| is(y, "(")) {
            return Err(syntax(
                &t[k + 2],
                "a trait item has no type parameters",
                "write `fn m(self, ..)`",
            ));
        }
        let close = matching(t, k + 2)
            .ok_or_else(|| syntax(x, "unclosed parameter list", "close it with `)`"))?;
        let params = t[k + 3..close].to_vec();
        if items.iter().any(|it: &Item| it.name == n.val) {
            return Err(syntax(
                n,
                &format!("trait {} has two items named '{}'", name.val, n.val),
                "give each fn and law its own name",
            ));
        }
        if law {
            if !t.get(close + 1).is_some_and(|y| is(y, "{")) {
                return Err(syntax(
                    &t[close + 1],
                    "a law is `law name(params) { bool expression }`",
                    "write the law's expression in braces",
                ));
            }
            let e = matching(t, close + 1)
                .filter(|&e| e <= end)
                .ok_or_else(|| syntax(x, "unclosed law", "close it with `}`"))?;
            if e == close + 2 {
                return Err(syntax(
                    x,
                    "a law is `law name(params) { bool expression }`",
                    "write the law's expression in braces",
                ));
            }
            let mut d = 0i64;
            let mut imp = 0;
            for y in &t[close + 2..e] {
                if y.kind == Kind::Op && matches!(y.val.as_str(), "(" | "[" | "{") {
                    d += 1;
                }
                if y.kind == Kind::Op && matches!(y.val.as_str(), ")" | "]" | "}") {
                    d -= 1;
                }
                if is(y, "==>") {
                    imp += 1;
                    if d != 0 || imp > 1 {
                        return Err(syntax(
                            y,
                            "a law has at most one `==>`, at its top level",
                            "write the law as `P ==> Q` with P and Q free of `==>`",
                        ));
                    }
                }
            }
            items.push(Item {
                law: true,
                name: n.val.clone(),
                params,
                rest: t[close + 2..e].to_vec(),
            });
            k = e + 1;
        } else {
            let mut j = close + 1;
            let mut d = 0i64;
            while j < end && !(d == 0 && is(&t[j], ";")) {
                if is(&t[j], "{") && d == 0 {
                    return Err(syntax(
                        &t[j],
                        "a trait method has no body (no default methods)",
                        "end the signature with `;`",
                    ));
                }
                if t[j].kind == Kind::Op && matches!(t[j].val.as_str(), "(" | "[" | "{") {
                    d += 1;
                }
                if t[j].kind == Kind::Op && matches!(t[j].val.as_str(), ")" | "]" | "}") {
                    d -= 1;
                }
                j += 1;
            }
            if j >= end {
                return Err(syntax(
                    x,
                    "a trait method signature ends with `;`",
                    "end the signature with `;`",
                ));
            }
            items.push(Item {
                law: false,
                name: n.val.clone(),
                params,
                rest: t[close + 1..j].to_vec(),
            });
            k = j + 1;
        }
    }
    Ok((
        Decl {
            name: name.val.clone(),
            line: t[i].line,
            col: t[i].col,
            items,
        },
        end,
    ))
}

fn tk(kind: Kind, v: &str, l: i64, c: i64) -> Tok {
    Tok {
        kind,
        val: v.to_string(),
        line: l,
        col: c,
        end: c,
    }
}

/// Split a parameter token list at top-level commas.
fn split_params(p: &[Tok]) -> Vec<Vec<Tok>> {
    let mut out = vec![];
    let mut cur = vec![];
    let mut d = 0i64;
    for x in p {
        if x.kind == Kind::Op && matches!(x.val.as_str(), "(" | "[" | "<") {
            d += 1;
        }
        if x.kind == Kind::Op && matches!(x.val.as_str(), ")" | "]" | ">") {
            d -= 1;
        }
        if d == 0 && is(x, ",") {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(x.clone());
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The call arguments that pass the parameters on in their modes (`x`, `inout x`, `move x`).
fn call_args(params: &[Tok], l: i64, c: i64) -> Vec<Tok> {
    let mut out = vec![];
    for (k, p) in split_params(params).iter().enumerate() {
        if k > 0 {
            out.push(tk(Kind::Op, ",", l, c));
        }
        let name = p
            .iter()
            .position(|x| x.kind == Kind::Id && !matches!(x.val.as_str(), "inout" | "take"))
            .map(|i| p[i].val.clone())
            .unwrap_or_default();
        if p.iter().any(|x| x.val == "inout") {
            out.push(tk(Kind::Id, "inout", l, c));
        }
        if p.iter().any(|x| x.val == "take") {
            out.push(tk(Kind::Move, "move", l, c));
        }
        out.push(tk(Kind::Id, &name, l, c));
    }
    out
}

fn relocate(v: &[Tok], l: i64, c: i64) -> Vec<Tok> {
    v.iter()
        .map(|x| Tok {
            line: l,
            col: c,
            end: c,
            ..x.clone()
        })
        .collect()
}

/// `P ==> Q` at the top level of a law becomes `!(P) || (Q)`.
fn law_expr(e: &[Tok], l: i64, c: i64) -> Vec<Tok> {
    let mut d = 0i64;
    for (k, x) in e.iter().enumerate() {
        if x.kind == Kind::Op && matches!(x.val.as_str(), "(" | "[" | "{") {
            d += 1;
        }
        if x.kind == Kind::Op && matches!(x.val.as_str(), ")" | "]" | "}") {
            d -= 1;
        }
        if d == 0 && is(x, "==>") {
            let mut out = vec![tk(Kind::Op, "!", l, c), tk(Kind::Op, "(", l, c)];
            out.extend(e[..k].iter().cloned());
            out.extend([
                tk(Kind::Op, ")", l, c),
                tk(Kind::Op, "||", l, c),
                tk(Kind::Op, "(", l, c),
            ]);
            out.extend(e[k + 1..].iter().cloned());
            out.push(tk(Kind::Op, ")", l, c));
            return out;
        }
    }
    e.to_vec()
}

fn has_result(rest: &[Tok]) -> bool {
    rest.first().is_some_and(|x| is(x, "->"))
        && !(rest.get(1).is_some_and(|x| is(x, "(")) && rest.get(2).is_some_and(|x| is(x, ")")))
}

/// The synthetic functions of `impl tr for ty`, at line `l` column `c`.
fn impl_items(d: &Decl, l: i64, c: i64) -> Vec<Tok> {
    let mut out = vec![];
    for it in &d.items {
        let params = relocate(&it.params, l, c);
        if it.law {
            out.extend([
                tk(Kind::Kw, "fn", l, c),
                tk(Kind::Id, &format!("pruv_tl_{}__{}", d.name, it.name), l, c),
                tk(Kind::Op, "(", l, c),
            ]);
            out.extend(params);
            out.extend([
                tk(Kind::Op, ")", l, c),
                tk(Kind::Op, "->", l, c),
                tk(Kind::Id, "bool", l, c),
                tk(Kind::Kw, "ensures", l, c),
                tk(Kind::Id, "result", l, c),
                tk(Kind::Op, "{", l, c),
                tk(Kind::Kw, "return", l, c),
            ]);
            out.extend(law_expr(&relocate(&it.rest, l, c), l, c));
            out.extend([tk(Kind::Op, ";", l, c), tk(Kind::Op, "}", l, c)]);
        } else {
            out.extend([
                tk(Kind::Kw, "fn", l, c),
                tk(Kind::Id, &format!("pruv_tc_{}__{}", d.name, it.name), l, c),
                tk(Kind::Op, "(", l, c),
            ]);
            out.extend(params.clone());
            out.push(tk(Kind::Op, ")", l, c));
            out.extend(relocate(&it.rest, l, c));
            out.push(tk(Kind::Op, "{", l, c));
            let ret = has_result(&it.rest);
            if ret {
                out.push(tk(Kind::Kw, "return", l, c));
            }
            out.extend([
                tk(Kind::Id, "Self", l, c),
                tk(Kind::Op, "::", l, c),
                tk(Kind::Id, &it.name, l, c),
                tk(Kind::Op, "(", l, c),
            ]);
            out.extend(call_args(&params, l, c));
            out.extend([
                tk(Kind::Op, ")", l, c),
                tk(Kind::Op, ";", l, c),
                tk(Kind::Op, "}", l, c),
            ]);
        }
    }
    out
}

/// The generic stubs of a trait (`self` -> `pruv_self: pruv_S`, `Self` -> `PruvSelf`).
fn stubs(d: &Decl) -> Vec<Tok> {
    let (l, c) = (d.line, d.col);
    let ren = |v: &[Tok]| -> Vec<Tok> {
        let mut out = vec![];
        for (k, x) in v.iter().enumerate() {
            if x.kind == Kind::Id && x.val == "Self" {
                out.push(Tok {
                    val: "PruvSelf".into(),
                    ..x.clone()
                });
            } else if x.kind == Kind::Id && x.val == "self" {
                out.push(Tok {
                    val: "pruv_self".into(),
                    ..x.clone()
                });
                // the receiver of the parameter list (`self`, `inout self`) gets its type
                if v.get(k + 1).map_or(true, |y| is(y, ","))
                    && (k == 0
                        || is(&v[k - 1], ",")
                        || v[k - 1].val == "inout"
                        || v[k - 1].val == "take")
                {
                    out.extend([
                        tk(Kind::Op, ":", x.line, x.col),
                        tk(Kind::Id, "PruvSelf", x.line, x.col),
                    ]);
                }
            } else {
                out.push(x.clone());
            }
        }
        out
    };
    let mut out = vec![];
    for it in d.items.iter().filter(|i| !i.law) {
        out.extend([
            tk(Kind::Kw, "fn", l, c),
            tk(Kind::Id, &stub_name(&d.name, &it.name), l, c),
            tk(Kind::Op, "<", l, c),
            tk(Kind::Id, "PruvSelf", l, c),
            tk(Kind::Op, ":", l, c),
            tk(Kind::Id, &d.name, l, c),
            tk(Kind::Op, ">", l, c),
            tk(Kind::Op, "(", l, c),
        ]);
        out.extend(ren(&it.params));
        out.push(tk(Kind::Op, ")", l, c));
        out.extend(ren(&it.rest));
        out.extend([tk(Kind::Op, "{", l, c), tk(Kind::Op, "}", l, c)]);
    }
    out
}

/// Token pass (see the module comment). Returns the trait table of the file.
pub(crate) fn desugar(t: &mut Vec<Tok>) -> R<Traits> {
    let mut decls: Vec<Decl> = vec![];
    // trait blocks at the top level
    let mut i = 0;
    let mut d = 0i64;
    let mut kept: Vec<Tok> = Vec::with_capacity(t.len());
    while i < t.len() {
        if d == 0 && t[i].kind == Kind::Kw && t[i].val == "trait" {
            let (decl, end) = parse_trait(t, i)?;
            if kept
                .last()
                .is_some_and(|x| x.kind == Kind::Kw && x.val == "pub")
            {
                kept.pop();
            }
            if decls.iter().any(|x| x.name == decl.name) {
                return Err(impl_err(
                    decl.line,
                    decl.col,
                    format!("trait {} is declared twice", decl.name),
                ));
            }
            decls.push(decl);
            i = end + 1;
            continue;
        }
        if t[i].kind == Kind::Op && t[i].val == "{" {
            d += 1;
        }
        if t[i].kind == Kind::Op && t[i].val == "}" {
            d -= 1;
        }
        kept.push(t[i].clone());
        i += 1;
    }
    let names = |t: &[Tok], n: &str| t.iter().any(|x| x.kind == Kind::Id && x.val == n);
    for (n, src) in [("Eq", PRELUDE_EQ), ("Ord", PRELUDE_ORD)] {
        if names(&kept, n) && !decls.iter().any(|x| x.name == n) {
            let chars: Vec<char> = src.chars().collect();
            let pt = lex(&chars)?;
            decls.push(parse_trait(&pt, 0)?.0);
        }
    }
    *t = kept;
    if decls.is_empty() {
        // no trait: the parser reports `impl X for Y` as parse/impl_syntax
        return Ok(Traits::default());
    }
    // Trait receivers may borrow Self mutably. Other parameters keep their read mode.
    for x in &decls {
        for it in x.items.iter().filter(|i| !i.law) {
            let ps = split_params(&it.params);
            if ps
                .iter()
                .skip(1)
                .any(|p| p.iter().any(|y| y.val == "inout" || y.val == "take"))
                || ps
                    .first()
                    .is_some_and(|p| p.iter().any(|y| y.val == "take"))
            {
                return Err(PruvError::new("parse", x.line, x.col, "trait_syntax",
                    format!("trait {} method {}: only the receiver may use inout, and take is unsupported", x.name, it.name),
                    "take the value by reading it and return the new one"));
            }
            if !ps.first().is_some_and(|p| {
                matches!(p.as_slice(), [s] if s.val == "self")
                    || matches!(p.as_slice(), [m, s] if m.val == "inout" && s.val == "self")
            }) {
                return Err(PruvError::new("parse", x.line, x.col, "trait_syntax",
                    format!("trait {} method {} has no `self` receiver (a trait method is called on a value)", x.name, it.name),
                    "make `self` the first parameter"));
            }
        }
    }
    let mut table = Traits {
        traits: decls
            .iter()
            .map(|x| TraitInfo {
                name: x.name.clone(),
                line: x.line,
                col: x.col,
                methods: x
                    .items
                    .iter()
                    .filter(|i| !i.law)
                    .map(|i| TraitMethod {
                        name: i.name.clone(),
                        recv: match split_params(&i.params).first() {
                            Some(p) if p.iter().any(|y| y.val == "self") => {
                                if p.iter().any(|y| y.val == "inout") {
                                    Receiver::Inout
                                } else if p.iter().any(|y| y.val == "take") {
                                    Receiver::Take
                                } else {
                                    Receiver::Read
                                }
                            }
                            _ => Receiver::None,
                        },
                    })
                    .collect(),
            })
            .collect(),
        impls: vec![],
    };
    // impl Trait for Type { .. }
    let mut i = 0;
    let mut d = 0i64;
    while i < t.len() {
        if d == 0 && t[i].kind == Kind::Kw && t[i].val == "impl" {
            let for_at = (i + 1..t.len())
                .take_while(|&k| !is(&t[k], "{"))
                .find(|&k| t[k].kind == Kind::Kw && t[k].val == "for");
            if let Some(f) = for_at {
                let ok = f == i + 2
                    && t[i + 1].kind == Kind::Id
                    && t.get(f + 1).is_some_and(|x| x.kind == Kind::Id)
                    && t.get(f + 2).is_some_and(|x| is(x, "{"));
                if !ok {
                    return Err(syntax(&t[i], "a trait impl is `impl Trait for Type { .. }` with a non-generic struct or enum of the file", "write `impl Trait for Name { fn .. }`"));
                }
                let (tr, ty) = (t[i + 1].clone(), t[f + 1].clone());
                let Some(decl) = decls.iter().find(|x| x.name == tr.val) else {
                    // as with no trait in the file (R-6x-1): one diagnostic for an unknown trait
                    return Err(PruvError::new(
                        "parse",
                        tr.line,
                        tr.col,
                        "impl_syntax",
                        format!("unknown trait {}", tr.val),
                        "declare the trait, or write `impl Name { .. }`",
                    ));
                };
                if table.has_impl(&tr.val, &ty.val) {
                    return Err(impl_err(
                        tr.line,
                        tr.col,
                        format!("a second impl of {} for {}", tr.val, ty.val),
                    ));
                }
                let open = f + 2;
                let close = matching(t, open)
                    .ok_or_else(|| syntax(&t[i], "unclosed impl block", "close it with `}`"))?;
                // the impl's functions (depth 1)
                let mut fns: Vec<Tok> = vec![];
                let mut dd = 0i64;
                for k in open..close {
                    if is(&t[k], "{") {
                        dd += 1;
                    }
                    if is(&t[k], "}") {
                        dd -= 1;
                    }
                    if dd == 1
                        && is(&t[k], "fn")
                        && t.get(k + 1).is_some_and(|x| x.kind == Kind::Id)
                    {
                        fns.push(t[k + 1].clone());
                    }
                }
                for f2 in &fns {
                    if !decl.items.iter().any(|it| !it.law && it.name == f2.val) {
                        return Err(impl_err(
                            f2.line,
                            f2.col,
                            format!("{} is not a method of trait {}", f2.val, tr.val),
                        ));
                    }
                    if fns.iter().filter(|x| x.val == f2.val).count() > 1 {
                        return Err(impl_err(
                            f2.line,
                            f2.col,
                            format!(
                                "{} is defined twice in impl {} for {}",
                                f2.val, tr.val, ty.val
                            ),
                        ));
                    }
                }
                for it in decl.items.iter().filter(|it| !it.law) {
                    if !fns.iter().any(|x| x.val == it.name) {
                        return Err(impl_err(
                            tr.line,
                            tr.col,
                            format!("impl {} for {} misses method {}", tr.val, ty.val, it.name),
                        ));
                    }
                }
                table
                    .impls
                    .push((tr.val.clone(), ty.val.clone(), tr.line, tr.col));
                let extra = impl_items(decl, tr.line, tr.col);
                t.splice(close..close, extra);
                t.drain(i + 1..f + 1);
                i += 1;
                continue;
            }
        }
        if t[i].kind == Kind::Op && t[i].val == "{" {
            d += 1;
        }
        if t[i].kind == Kind::Op && t[i].val == "}" {
            d -= 1;
        }
        i += 1;
    }
    // the stubs go before the end of the file
    let eof = t
        .iter()
        .position(|x| x.kind == Kind::Eof)
        .unwrap_or(t.len());
    let st: Vec<Tok> = decls.iter().flat_map(stubs).collect();
    t.splice(eof..eof, st);
    Ok(table)
}

/// After parsing: the impl signatures equal the trait's (the synthetic `pruv_tc_m` carries the trait's), and the
/// stubs are trusted declarations.
pub(crate) fn finish(p: &mut Program) -> R<()> {
    if p.traits.traits.is_empty() {
        return Ok(());
    }
    for f in p.functions.iter_mut() {
        if stub_parts(&f.name).is_some() {
            f.foreign = Some(ForeignInfo {
                path: "@trait".into(),
                line: f.line,
                col: f.col,
                kind: ForeignKind::Internal,
                deterministic: false,
            });
            f.body.clear();
        }
    }
    for (tr, ty, l, c) in p.traits.impls.clone() {
        let info = p
            .traits
            .traits
            .iter()
            .find(|x| x.name == tr)
            .unwrap()
            .clone();
        for m in &info.methods {
            let imp = p
                .functions
                .iter()
                .find(|f| f.name == format!("{ty}__{}", m.name));
            let syn = p
                .functions
                .iter()
                .find(|f| f.name == format!("{ty}__pruv_tc_{tr}__{}", m.name));
            let (Some(a), Some(b)) = (imp, syn) else {
                continue;
            };
            let ra = p.methods.iter().find(|x| x.func == a.name).map(|x| x.recv);
            let rb = p.methods.iter().find(|x| x.func == b.name).map(|x| x.recv);
            let same = ra == rb
                && a.ret == b.ret
                && a.params.len() == b.params.len()
                && a.params.iter().zip(&b.params).all(|(x, y)| {
                    x.ty == y.ty && x.take == y.take && x.mode_pos.is_some() == y.mode_pos.is_some()
                })
                && {
                    let mut e1 = a.effects.clone();
                    let mut e2 = b.effects.clone();
                    e1.sort();
                    e2.sort();
                    e1 == e2
                };
            if !same {
                return Err(PruvError::new("type", a.line, a.col, "trait_signature",
                    format!("{ty}::{} does not match the signature of {tr}::{} (receiver, parameter modes and types, result and effects must be the same, with Self = {ty})", m.name, m.name),
                    "copy the trait's signature; only `requires` may be weaker and `ensures` stronger"));
            }
        }
        let _ = (l, c);
    }
    Ok(())
}

/// Remove the stubs and synthetic proof functions (after verification, before code generation).
pub fn strip(p: &mut Program, g4: Option<&mut crate::modules::G4>) {
    if p.traits.traits.is_empty() {
        return;
    }
    let gone = |f: &Function| stub_parts(&f.name).is_some() || is_synthetic(&f.name);
    if let Some(g) = g4 {
        g.remove_fns(&p.functions, gone);
    } // explicit mode: item and metadata indices follow
    p.functions.retain(|f| !gone(f));
    p.methods.retain(|m| !is_synthetic(&m.func));
}
