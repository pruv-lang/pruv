//! P9b (SPEC 6x): impl blocks are parsed as free functions `Owner__name`; this pass validates them and resolves every
//! method call `recv.m(args)` (the parser's `@method|m(recv, args)`) statically from the declared type of the
//! receiver, before any other check reads the program. The call becomes `Owner__m(recv', args)` with recv' = `recv`
//! (a read receiver), `inout recv` (inout) or `move recv` (take), so every later rule (argument modes, aliasing,
//! moves, effects, contracts and the proof) is the free-function rule.

use crate::ast::*;
use crate::diagnostic::PruvError;
use crate::gtype::{bind_args, decl_owner, fn_owner, substitute, tuple_components, GType};
use crate::pyrepr::repr_str;
use std::collections::HashMap;

fn terr(line: i64, col: i64, code: &str, msg: String, fix: &str) -> PruvError {
    PruvError::new("type", line, col, code, msg, fix)
}

/// A binding's type key, or None when the pass does not know it (quantifier variables, `for` binders over a `Vec`, a `let`
/// without a type whose value has no static type here): a method call on such a receiver is rejected
/// (type/method_receiver).
type Scopes = Vec<HashMap<String, Option<String>>>;

struct Resolver<'a> {
    literals: std::cell::RefCell<&'a mut Vec<(Vec<Param>, String, Vec<Stmt>)>>,
    /// (owner, method name) -> (function, receiver, `pub`)
    methods: HashMap<(String, String), (String, Receiver, bool)>,
    /// struct name -> field name -> field type key (P9b-3: also of generic structs, written with the declaration's
    /// parameters and substituted by the receiver's type arguments)
    fields: HashMap<String, HashMap<String, String>>,
    /// P9b-3: number of type parameters of each struct or enum
    arity: HashMap<String, usize>,
    /// P9b-3: (number of type parameters, result type key) of each function
    types: &'a HashMap<String, bool>,
    fn_ret: HashMap<String, (usize, String)>,
    /// P9b-2: (enum, variant) -> payload field type keys (types match binders; P9b-3: also of generic enums)
    variant_fields: HashMap<(String, String), Vec<String>>,
    /// P9b-2: module of the function being resolved (`crate::a` of `crate::a::f`; empty in a single-file program)
    cur_mod: String,
    /// P14: the trait table and the bounds of the current function's type parameters (index -> trait)
    traits: crate::traits::Traits,
    bounds: HashMap<usize, String>,
    cur_fn: String,
}

/// `crate::a` of the identity `crate::a::f` (empty for a single-file name)
fn module_of(name: &str) -> &str {
    name.rfind("::").map_or("", |k| &name[..k])
}

pub fn resolve(prog: &mut Program) -> Result<(), PruvError> {
    crate::diagnostic::set_method_names(
        prog.methods.iter().map(|m| (m.func.clone(), format!("{}::{}", m.owner, m.name))).collect(),
    );
    // owner name -> generic?
    let mut types: HashMap<String, bool> = HashMap::new();
    let mut fields: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut variants: HashMap<String, Vec<String>> = HashMap::new();
    let mut variant_fields: HashMap<(String, String), Vec<String>> = HashMap::new();
    let mut arity: HashMap<String, usize> = HashMap::new();
    for d in &prog.types {
        match d {
            TypeDecl::Struct(s) => {
                types.insert(s.name.clone(), !s.tparams.is_empty());
                arity.insert(s.name.clone(), s.tparams.len());
                fields.insert(s.name.clone(), s.fields.iter().map(|f| (f.name.clone(), f.ty.clone())).collect());
            }
            TypeDecl::Enum(e) => {
                types.insert(e.name.clone(), !e.tparams.is_empty());
                arity.insert(e.name.clone(), e.tparams.len());
                variants.insert(e.name.clone(), e.variants.iter().map(|v| v.name.clone()).collect());
                for v in &e.variants {
                    variant_fields.insert((e.name.clone(), v.name.clone()), v.fields.iter().map(|f| f.ty.clone()).collect());
                }
            }
        }
    }
    for (owner, line, col, n) in &prog.impls {
        if !types.contains_key(owner) {
            return Err(terr(*line, *col, "impl_type",
                format!("impl of {}, which is not a struct or enum of this program", repr_str(owner)),
                "write the impl block for a struct or enum declared in this file"));
        }
        // P9b-3: a generic impl block names every parameter of its type (`impl<T> Pair<T>` of `Pair<A, B>` is
        // wrong), also when the block is empty
        let want = arity.get(owner).copied().unwrap_or(0);
        if *n != want {
            return Err(terr(*line, *col, "impl_type",
                format!("the impl block of {} must name its {} type parameter(s)", repr_str(owner), want),
                "write `impl<T, ..> Name<T, ..> { .. }` with one parameter per type parameter of Name"));
        }
    }
    let mut methods: HashMap<(String, String), (String, Receiver, bool)> = HashMap::new();
    for m in &prog.methods {
        if variants.get(&m.owner).is_some_and(|vs| vs.contains(&m.name)) {
            return Err(terr(m.line, m.col, "method_name_clash",
                format!("{}::{} is both a variant and an impl function", m.owner, m.name),
                "rename the function"));
        }
        if methods.insert((m.owner.clone(), m.name.clone()), (m.func.clone(), m.recv, m.is_pub)).is_some() {
            return Err(terr(m.line, m.col, "dup_method",
                format!("{} has two impl functions named {}", repr_str(&m.owner), repr_str(&m.name)),
                "rename one of them"));
        }
    }
    let fn_ret: HashMap<String, (usize, String)> =
        prog.functions.iter().map(|f| (f.name.clone(), (f.tparams.len(), f.ret.clone()))).collect();
    let mut r = Resolver { literals: std::cell::RefCell::new(&mut prog.closures.literals), methods, fields, arity, types: &types, fn_ret, variant_fields, cur_mod: String::new(),
        traits: prog.traits.clone(), bounds: HashMap::new(), cur_fn: String::new() };
    for f in prog.functions.iter_mut() {
        r.cur_mod = module_of(&f.name).to_string();
        r.cur_fn = f.name.clone();
        r.bounds = f.tparams.iter().enumerate().filter_map(|(i, t)| t.bound.clone().filter(|b| r.traits.is_trait(b)).map(|b| (i, b))).collect();
        let mut scopes: Scopes = vec![f.params.iter().map(|p| (p.name.clone(), Some(p.ty.clone()))).collect()];
        for e in f.requires.iter_mut().chain(f.decreases.iter_mut()).chain(f.cost.iter_mut()) {
            r.expr(e, &mut scopes)?;
        }
        scopes.push(HashMap::from([("result".to_string(), Some(f.ret.clone()))]));
        for e in f.ensures.iter_mut() {
            r.expr(e, &mut scopes)?;
        }
        scopes.pop();
        r.block(&mut f.body, &mut scopes)?;
    }
    Ok(())
}

impl Resolver<'_> {
    fn block(&self, stmts: &mut [Stmt], scopes: &mut Scopes) -> Result<(), PruvError> {
        scopes.push(HashMap::new());
        for s in stmts.iter_mut() {
            self.stmt(s, scopes)?;
        }
        scopes.pop();
        Ok(())
    }

    // Lower push methods before checking ownership. The ordinary assignment is proved
    // under the room condition. Modeling the stop as a no-op in proofs over-approximates
    // the returning paths, so a postcondition cannot assume an unchecked length increase.
    fn checked_push(&self, e: &ExprStmt, scopes: &Scopes) -> Option<Stmt> {
        let Expr::Call(c) = &e.expr else { return None };
        let method = c.name.strip_prefix(METHOD_CALL)?;
        let [receiver @ Expr::Var(v), arg] = c.args.as_slice() else { return None };
        if c.targs.is_some() || !matches!(method, "push" | "push_str") { return None; }
        let ty = GType::from_key(&self.value_type(receiver, scopes)?);
        let (name, targs) = match (method, ty.name.as_str()) {
            ("push", "vec" | "Vec") if ty.args.len() == 1 && ty.args[0].name != "@ref" =>
                ("vec_push", Some(ty.args)),
            ("push_str", "string" | "String") if Self::is_place(arg) || matches!(arg, Expr::StrLit(_)) =>
                ("string_push_str", None),
            _ => return None,
        };
        if self.fn_ret.contains_key(name) || self.types.contains_key(&ty.name) { return None; }
        let (line, col) = (e.line, e.col);
        let len = |x: &Expr| crate::closures::call(line, col, "len", vec![x.clone()]);
        let int = |n: &str| Expr::IntLit(IntLit { line, col, value: n.into(), ty: None, kind: LitKind::Int });
        let bin = |op: &str, a, b| Expr::Binary(Binary { line, col, op: op.into(),
            left: Box::new(a), right: Box::new(b), ty: None });
        let extra = if method == "push" { int("1") } else { len(arg) };
        let cond = bin("<=", bin("+", len(receiver), extra), int("1099511627776"));
        let dest = Expr::Move(Move { line, col, name: v.name.clone(), fields: vec![], ty: None });
        let mut value = crate::closures::call(line, col, name, vec![dest, arg.clone()]);
        if let Expr::Call(call) = &mut value { call.targs = targs; }
        let push = Stmt::Assign(Assign { line, col, name: v.name.clone(), value, deref: false });
        Some(Stmt::If(If { capacity_guard: true, line, col, cond, then: vec![push], els: vec![] }))
    }

    fn stmt(&self, s: &mut Stmt, scopes: &mut Scopes) -> Result<(), PruvError> {
        if let Stmt::ExprStmt(e) = s {
            if let Some(push) = self.checked_push(e, scopes) { *s = push; }
        }
        match s {
            Stmt::Let(l) => {
                self.expr(&mut l.value, scopes)?;
                let known = !(l.ty.is_empty() || l.ty == "_");
                // P9b-2: `let x = ..;` takes the static type of its value when this pass knows it
                let ty = if known { Some(l.ty.clone()) } else { self.value_type(&l.value, scopes) };
                scopes.last_mut().unwrap().insert(l.name.clone(), ty);
            }
            Stmt::Assign(a) => self.expr(&mut a.value, scopes)?,
            Stmt::IndexAssign(a) => {
                self.expr(&mut a.index, scopes)?;
                self.expr(&mut a.value, scopes)?;
            }
            Stmt::FieldAssign(a) => self.expr(&mut a.value, scopes)?,
            Stmt::If(i) => {
                self.expr(&mut i.cond, scopes)?;
                self.block(&mut i.then, scopes)?;
                self.block(&mut i.els, scopes)?;
            }
            Stmt::While(w) => {
                self.expr(&mut w.cond, scopes)?;
                for e in w.invariants.iter_mut() {
                    self.expr(e, scopes)?;
                }
                self.expr(&mut w.decreases, scopes)?;
                if let Some(n) = w.for_head.as_ref().filter(|h| h.slice).map(|h| h.kind.element_lets()) {
                    // P9b-2: the parser binds the element of `for x in v` with the placeholder type `i64` (the
                    // checker sets the real one), so the binder takes the element type of `v[i]` here
                    scopes.push(HashMap::new());
                    for (k, s) in w.body.iter_mut().enumerate() {
                        match s {
                            Stmt::Let(l) if k < n => {
                                self.expr(&mut l.value, scopes)?;
                                let mut ty = self.value_type(&l.value, scopes);
                                if w.for_head.as_ref().is_some_and(|h| h.kind == ForKind::Shared)
                                    && matches!(ty.as_deref(), Some("string" | "String")) {
                                    ty = Some("str".into());
                                }
                                scopes.last_mut().unwrap().insert(l.name.clone(), ty);
                            }
                            _ => self.stmt(s, scopes)?,
                        }
                    }
                    scopes.pop();
                } else {
                    self.block(&mut w.body, scopes)?;
                }
            }
            Stmt::ForMap(m) => {
                self.expr(&mut m.place, scopes)?;
                scopes.push(HashMap::from([(m.key.clone(), None), (m.val.clone(), None)]));
                for e in m.invariants.iter_mut() {
                    self.expr(e, scopes)?;
                }
                self.block(&mut m.body, scopes)?;
                scopes.pop();
            }
            Stmt::Return(r) => {
                if let Some(v) = r.value.as_mut() {
                    self.expr(v, scopes)?;
                }
            }
            Stmt::Assert(a) => self.expr(&mut a.cond, scopes)?,
            Stmt::ExprStmt(e) => self.expr(&mut e.expr, scopes)?,
            Stmt::Match(m) => {
                self.expr(&mut m.scrutinee, scopes)?;
                let scrut = self.value_type(&m.scrutinee, scopes);
                for arm in m.arms.iter_mut() {
                    // P9b-2: a binder of a variant has the payload field's type; P9b-3: also of a generic enum, of
                    // `Option`/`Result`, and the names of nested and tuple patterns
                    let mut sc = HashMap::new();
                    self.bind_arm(scrut.as_deref(), &arm.ctor, &arm.binders, &arm.pats, &mut sc);
                    scopes.push(sc);
                    self.block(&mut arm.body, scopes)?;
                    scopes.pop();
                }
                self.block(&mut m.els, scopes)?;
            }
            Stmt::Par(p) => {
                for e in p.calls.iter_mut() {
                    self.expr(e, scopes)?;
                }
            }
            Stmt::Break(_) | Stmt::Continue(_) => {}
        }
        Ok(())
    }

    /// P9b-3: the payload field type keys of variant `ctor` of a value of type `scrut` (a user enum, also generic,
    /// `Option` or `Result`).
    fn payload(&self, scrut: &str, ctor: &str) -> Option<Vec<String>> {
        let g = GType::from_key(scrut);
        match (g.name.as_str(), ctor) {
            ("option", "Some") => return Some(vec![g.args.first().map_or_else(|| "i64".to_string(), GType::to_key)]),
            ("result", "Ok") => return Some(vec![g.args.first().map_or_else(|| "i64".to_string(), GType::to_key)]),
            ("result", "Err") => return Some(vec![g.args.get(1).map_or_else(|| "i64".to_string(), GType::to_key)]),
            ("option" | "result", _) => return None,
            _ => {}
        }
        let fs = self.variant_fields.get(&(g.name.clone(), ctor.to_string()))?;
        Some(fs.iter().map(|f| self.inst(&g, f)).collect())
    }

    /// P9b-3: the type key `k`, written with the parameters of declaration `g.name`, at the arguments of `g`.
    fn inst(&self, g: &GType, k: &str) -> String {
        if g.args.is_empty() {
            return k.to_string();
        }
        match bind_args(&decl_owner(&g.name), self.arity.get(&g.name).copied().unwrap_or(0), &g.args) {
            Ok(m) => substitute(&GType::from_key(k), &m).to_key(),
            Err(_) => k.to_string(),
        }
    }

    /// P9b-3: types the binder slots of one arm (`ctor` of a value of type `scrut`): plain names, nested variant
    /// patterns (`SubPat` slots) and tuple patterns (`pats`, bound through their `pruv_tup_d<N>` temporary).
    fn bind_arm(&self, scrut: Option<&str>, ctor: &str, slots: &[String], pats: &[Option<TuplePat>], sc: &mut HashMap<String, Option<String>>) {
        let payload = scrut.and_then(|t| self.payload(t, ctor)).filter(|p| p.len() == slots.len());
        for (k, slot) in slots.iter().enumerate() {
            let ty = payload.as_ref().map(|p| p[k].clone());
            self.bind_sub(&SubPat::decode(slot), ty.clone(), sc);
            if let Some(Some(TuplePat::Tuple(_, _, ps))) = pats.get(k) {
                self.bind_tuple(ps, ty, sc);
            }
        }
    }

    fn bind_sub(&self, p: &SubPat, ty: Option<String>, sc: &mut HashMap<String, Option<String>>) {
        match p {
            SubPat::Bind(n) => {
                sc.insert(n.clone(), ty);
            }
            SubPat::Variant(_, ctor, subs) => {
                let payload = ty.and_then(|t| self.payload(&t, ctor)).filter(|p| p.len() == subs.len());
                for (k, q) in subs.iter().enumerate() {
                    self.bind_sub(q, payload.as_ref().map(|p| p[k].clone()), sc);
                }
            }
            SubPat::At(n, q) => {
                sc.insert(n.clone(), ty.clone());
                self.bind_sub(q, ty, sc);
            }
            SubPat::Wild | SubPat::Range(..) | SubPat::Int(_) | SubPat::Bool(_) | SubPat::Str(_) => {}
        }
    }

    fn bind_tuple(&self, ps: &[TuplePat], ty: Option<String>, sc: &mut HashMap<String, Option<String>>) {
        let comps = ty.and_then(|t| tuple_components(&GType::from_key(&t).name)).filter(|c| c.len() == ps.len());
        for (k, q) in ps.iter().enumerate() {
            let t = comps.as_ref().map(|c| c[k].clone());
            match q {
                TuplePat::Wild => {}
                TuplePat::Bind(_, _, n, _) => {
                    sc.insert(n.clone(), t);
                }
                TuplePat::Tuple(_, _, inner) => self.bind_tuple(inner, t, sc),
            }
        }
    }

    fn lookup(scopes: &Scopes, name: &str) -> Option<Option<String>> {
        scopes.iter().rev().find_map(|s| s.get(name).cloned())
    }

    /// P9b-2: the static type key of a value as far as this pass knows it (before the checker): a binding, a field of
    /// a typed value, an element of a typed array, the result of a non-generic function (method calls inside are
    /// already resolved, so chains work), a struct literal or a variant of a non-generic type.
    fn value_type(&self, e: &Expr, scopes: &Scopes) -> Option<String> {
        match e {
            Expr::Var(v) => Self::lookup(scopes, &v.name).flatten(),
            Expr::IntLit(l) if l.ty.as_deref() == Some("char") => Some("char".into()),
            Expr::Call(c) if c.name == "subview" => {
                let base = GType::from_key(&self.value_type(c.args.first()?, scopes)?);
                matches!(base.view_base().unwrap_or(&base).name.as_str(), "str" | "string" | "String").then(|| "str".into())
            }
            Expr::Call(c) if c.name == "char" => Some("char".into()),
            Expr::Call(c) if matches!(c.name.as_str(), "pruv_unicode_len_utf8" | "pruv_unicode_len_utf16") => Some("usize".into()),
            Expr::StrLit(l) if !l.empty => Some("str".into()),
            Expr::Call(c) if matches!(c.name.as_str(), "string_trim_char" | "string_trim") => Some("str".into()),
            Expr::Call(c) if c.name == "str_from_utf8_view" => Some("option<@ref<str>>".into()),
            Expr::Call(c) if matches!(c.name.as_str(), "string_replace" | "string_lowercase" | "string_from_utf8_lossy") => Some("string".into()),
            Expr::FieldAccess(fa) => {
                let base = GType::from_key(&self.value_type(&fa.base, scopes)?);
                let f = self.fields.get(&base.name).and_then(|fs| fs.get(&fa.field))?;
                Some(self.inst(&base, f))
            }
            Expr::Index(x) => {
                // P9b-3: also an element of a `Vec<T>` (and so the binder of `for x in v` over a Vec)
                let a = GType::from_key(&self.value_type(&x.array, scopes)?);
                if a.name == "vec" || a.name == "Vec" { a.args.first().map(GType::to_key) }
                else if let Some((elem, _)) = a.fixed_shape() { Some(elem.to_key()) }
                else { a.array_elem().map(|t| t.to_key()) }
            }
            Expr::Call(c) if c.name == "vec_new" && !self.fn_ret.contains_key(&c.name) => {
                c.targs.as_ref().map(|args| GType::new("Vec", args.clone()).to_key())
            }
            // P9b-3: an element read `vec_get::<T>(v, i)` (the builtin, not a user function of that name)
            Expr::Call(c) if c.name == "vec_get" && !self.fn_ret.contains_key("vec_get") => {
                c.targs.as_ref().and_then(|t| t.first()).map(GType::to_key)
            }
            // R-6q-6: the hidden character read of `for c in s.chars()`
            Expr::Call(c) if c.name == "pruv_str_char" => Some("char".to_string()),
            Expr::Call(c) if c.name == "pruv_str_utf16" => Some("u16".to_string()),
            Expr::Call(c) if !c.name.starts_with('@') => {
                // P9b-3: also the result of a generic function at its written type arguments
                let (n, ret) = self.fn_ret.get(&c.name)?;
                if *n == 0 {
                    return Some(ret.clone());
                }
                let m = bind_args(&fn_owner(&c.name), *n, c.targs.as_deref()?).ok()?;
                Some(substitute(&GType::from_key(ret), &m).to_key())
            }
            Expr::StructLit(x) if self.types.contains_key(&x.name) => match (&x.targs, self.types.get(&x.name) == Some(&true)) {
                (None, false) => Some(x.name.clone()),
                (Some(a), true) => Some(GType::new(&x.name, a.clone()).to_key()),
                _ => None,
            },
            Expr::EnumCtor(x) if self.types.contains_key(&x.enum_name) => match (&x.targs, self.types.get(&x.enum_name) == Some(&true)) {
                (None, false) => Some(x.enum_name.clone()),
                (Some(a), true) => Some(GType::new(&x.enum_name, a.clone()).to_key()),
                _ => None,
            },
            _ => None,
        }
    }

    /// A place `v.f.g` (an `inout self` or `take self` receiver must be one).
    fn is_place(e: &Expr) -> bool {
        match e {
            Expr::Var(_) => true,
            Expr::FieldAccess(fa) => Self::is_place(&fa.base),
            _ => false,
        }
    }

    fn expr(&self, e: &mut Expr, scopes: &mut Scopes) -> Result<(), PruvError> {
        match e {
            Expr::Call(c) => {
                if c.name == "@closure" {
                    let Some(Expr::IntLit(id)) = c.args.first() else { unreachable!() };
                    let index: usize = id.value.parse().unwrap();
                    let (params, _, mut body) = self.literals.borrow()[index].clone();
                    scopes.push(params.into_iter().map(|p|(p.name,Some(p.ty))).collect());
                    self.block(&mut body,scopes)?;
                    scopes.pop();
                    self.literals.borrow_mut()[index].2=body;
                }
                // Consume the whole chain before resolving the inner .iter(): the
                // iterator exists only for this call and has no first-class type.
                if let Some(op) = c.name.strip_prefix(METHOD_CALL).filter(|op| matches!(*op, "all" | "any" | "position")) {
                    if let Some(Expr::Call(iter)) = c.args.first() {
                        if iter.name.strip_prefix(METHOD_CALL) == Some("iter") && iter.args.len() == 1
                            && iter.targs.is_none() && c.targs.is_none() && c.args.len() == 2
                            && self.value_type(&iter.args[0], scopes).is_some_and(|ty| {
                                let ty = GType::from_key(&ty);
                                matches!(ty.name.as_str(), "vec" | "Vec") || ty.array_elem().is_some() || ty.view_base().is_some_and(|v| v.array_elem().is_some())
                            })
                        {
                            c.name = format!("pruv_iter_{op}");
                            c.args[0] = iter.args[0].clone();
                        }
                    }
                }
                if let Some(op) = c.name.strip_prefix(METHOD_CALL).filter(|op| matches!(*op, "sum" | "count")) {
                    if let [Expr::Call(iter)] = c.args.as_slice() {
                        if iter.name.strip_prefix(METHOD_CALL) == Some("iter") && iter.args.len() == 1
                            && iter.targs.is_none() && c.targs.is_none()
                            && self.value_type(&iter.args[0], scopes).is_some_and(|ty| {
                                let ty = GType::from_key(&ty);
                                ty.view_base().unwrap_or(&ty).array_elem().is_some()
                            })
                        {
                            c.name = format!("pruv_slice_{op}");
                            c.args[0] = iter.args[0].clone();
                        }
                    }
                }
                if c.name.strip_prefix(METHOD_CALL) == Some("count") && c.args.len() == 1 && c.targs.is_none() {
                    if let Expr::Call(iter) = &mut c.args[0] {
                        let op = iter.name.strip_prefix(METHOD_CALL);
                        let consumer = match (op, iter.args.len()) {
                            (Some("matches"), 2) => Some("pruv_matches_count"),
                            (Some("chars"), 1) => Some("pruv_chars_count"),
                            (Some("lines"), 1) => Some("pruv_lines_count"),
                            (Some("encode_utf16"), 1) => Some("pruv_utf16_count"),
                            _ => None,
                        };
                        if let Some(consumer) = consumer.filter(|_| iter.targs.is_none()) {
                            self.expr(&mut iter.args[0], scopes)?;
                            if self.value_type(&iter.args[0], scopes).is_some_and(|key| {
                                let ty = GType::from_key(&key);
                                matches!(ty.name.as_str(), "str" | "string") || ty.view_base() == Some(&GType::str())
                                    || (ty.name == "String" && !self.types.contains_key("String"))
                            }) {
                                c.name = consumer.into();
                                c.args = iter.args.clone();
                            }
                        }
                    }
                }
                let value_match = crate::ast::ValueMatch::matches(c) && !c.args.is_empty();
                let n = if value_match { 1 } else { c.args.len() };
                for a in c.args[..n].iter_mut() {
                    self.expr(a, scopes)?;
                }
                if let Some(m) = c.name.strip_prefix(METHOD_CALL) {
                    let m = m.to_string();
                    let Some(ty) = self.value_type(&c.args[0], scopes) else {
                        return Err(terr(c.line, c.col, "method_receiver",
                            format!("the type of the receiver of .{}(..) is not known before type checking", m),
                            "bind the value with `let x: T = ..;` first"));
                    };
                    // SD-LANG-37 (R-6g4-7): `a.truncate(n)` on an array place is `arr_truncate(inout a, n)`
                    let fill = m == "fill" && GType::from_key(&ty).is_array();
                    let truncate = m == "truncate" && crate::typeinfo::is_array_name(&ty) && !self.fn_ret.contains_key("arr_truncate");
                    if (fill || truncate) && Self::is_place(&c.args[0])
                    {
                        if c.targs.is_some() {
                            return Err(terr(c.line, c.col, "arity", format!(".{m} takes no type arguments"), ""));
                        }
                        let r = c.args[0].clone();
                        c.args[0] = Expr::InoutArg(InoutArg { line: r.line(), col: r.col(),
                            expr: Box::new(r), ty: None, fill_range: None, post_refine: Vec::new() });
                        c.name = if m == "fill" { "pruv_slice_fill" } else { "arr_truncate" }.into();
                        return Ok(());
                    }
                    let owner = GType::from_key(&ty);
                    if owner.name == "char" && matches!(m.as_str(),
                        "is_alphabetic" | "is_numeric" | "is_alphanumeric" | "is_whitespace" |
                        "is_lowercase" | "is_uppercase" | "is_letter" | "is_hangul" | "is_han" |
                        "is_hiragana" | "is_katakana" | "len_utf8" | "len_utf16") {
                        if c.targs.is_some() {
                            return Err(terr(c.line, c.col, "type_arity", format!(".{m} takes no type arguments"), ""));
                        }
                        c.name = format!("pruv_unicode_{m}");
                        return Ok(());
                    }
                    if m == "round" && owner == GType::f64() && c.targs.is_none() {
                        c.name = "pruv_round_away".into();
                        return Ok(());
                    }
                    if m == "div_ceil" && owner.int_width().is_some_and(|w| !w.signed && !w.is_char()) && c.targs.is_none() {
                        c.name = "pruv_div_ceil".into();
                        return Ok(());
                    }
                    if matches!(owner.name.as_str(), "str" | "string") || owner.view_base() == Some(&GType::str())
                        || (owner.name == "String" && !self.types.contains_key("String")) {
                        let op = match m.as_str() {
                            "replace" => Some("string_replace"),
                            "to_lowercase" => Some("string_lowercase"),
                            "find" => Some("pruv_find"),
                            "rfind" => Some("pruv_rfind_char"),
                            "contains" => Some("string_contains_text"),
                            "starts_with" => Some("pruv_starts_with"),
                            "ends_with" => Some("pruv_ends_with"),
                            "trim" => Some("string_trim"),
                            "trim_matches" => Some("string_trim_char"),
                            _ => None,
                        };
                        if let Some(op) = op {
                            if c.targs.is_some() {
                                return Err(terr(c.line, c.col, "type_arity", format!(".{m} takes no type arguments"), ""));
                            }
                            c.name = op.into();
                            return Ok(());
                        }
                    }
                    if matches!(owner.name.as_str(), "vec" | "Vec") && m == "join" && owner.args.len() == 1 {
                        if c.targs.is_some() {
                            return Err(terr(c.line, c.col, "type_arity", ".join takes no type arguments".into(), ""));
                        }
                        let element = &owner.args[0];
                        if element.view_base() == Some(&GType::str()) || matches!(element.name.as_str(), "String" | "string") {
                            c.name = "pruv_vec_join".into();
                            c.targs = Some(owner.args);
                            return Ok(());
                        }
                    }
                    if matches!(owner.name.as_str(), "vec" | "Vec") && m == "swap"
                        && owner.args.len() == 1 && owner.args[0].view_base().is_none()
                    {
                        if c.targs.is_some() || c.args.len() != 3 {
                            return Err(terr(c.line, c.col, "arity", ".swap takes two indices and no type arguments".into(), ""));
                        }
                        let receiver = c.args.remove(0);
                        let local = format!("{}::swap", self.cur_mod);
                        c.name = if self.fn_ret.contains_key(&local) { local } else { "swap".into() };
                        for arg in &mut c.args {
                            let (line, col) = (arg.line(), arg.col());
                            let index = Expr::Index(Index { line, col, ty: None,
                                array: Box::new(receiver.clone()), index: Box::new(arg.clone()) });
                            *arg = Expr::InoutArg(InoutArg { line, col, expr: Box::new(index),
                                ty: None, fill_range: None, post_refine: Vec::new() });
                        }
                        return Ok(());
                    }
                    if matches!(owner.name.as_str(), "vec" | "Vec") && matches!(m.as_str(), "truncate" | "reverse" | "sort_by" | "sort_by_key" | "sort_unstable_by" | "sort_unstable_by_key" | "remove" | "insert" | "pop")
                        && owner.args.len() == 1 && (m == "pop" || owner.args[0].view_base().is_none())
                    {
                        if c.targs.is_some() {
                            return Err(terr(c.line, c.col, "arity", format!(".{m} takes no type arguments"), ""));
                        }
                        let r = c.args[0].clone();
                        c.args[0] = Expr::InoutArg(InoutArg { line: r.line(), col: r.col(),
                            expr: Box::new(r), ty: None, fill_range: None, post_refine: Vec::new() });
                        c.name = format!("vec_{m}");
                        let local = format!("{}::{}", self.cur_mod, c.name);
                        if self.fn_ret.contains_key(&local) {
                            c.name = local;
                        }
                        if !self.fn_ret.get(&c.name).is_some_and(|(arity, _)| *arity == 0) {
                            c.targs = Some(owner.args);
                        }
                        return Ok(());
                    }
                    // P14: a trait method on a bounded type parameter calls the trait's stub (mono picks the impl)
                    if owner.owner.as_deref() == Some(format!("fn:{}", self.cur_fn).as_str()) {
                        if let Some(tm) = self.bounds.get(&owner.index).and_then(|b| self.traits.method(b, &m).map(|x| (b.clone(), x.recv))) {
                            let (tr, recv) = tm;
                            if recv != Receiver::None {
                                if c.targs.is_some() {
                                    return Err(terr(c.line, c.col, "trait_signature",
                                        format!("trait method {}::{} takes no type arguments", tr, m),
                                        "remove the `::<..>` after the method name"));
                                }
                                let r = c.args[0].clone();
                                let (line, col) = (r.line(), r.col());
                                if recv == Receiver::Inout {
                                    c.args[0] = Expr::InoutArg(InoutArg { line, col, expr: Box::new(r), ty: None, fill_range: None, post_refine: Vec::new() });
                                } else if recv == Receiver::Take {
                                    if let Expr::Var(v) = &r {
                                        c.args[0] = Expr::Move(Move { line, col, name: v.name.clone(), fields: vec![], ty: None });
                                    }
                                }
                                let stub = crate::traits::stub_name(&tr, &m);
                                // explicit mode (one module, R-6z-1): the stub has its module's qualified name
                                c.name = if self.cur_mod.is_empty() { stub } else { format!("{}::{}", self.cur_mod, stub) };
                                c.targs = Some(vec![owner.clone()]);
                                return Ok(());
                            }
                        }
                    }
                    let found = if owner.owner.is_none() && self.types.contains_key(&owner.name) {
                        self.methods.get(&(owner.name.clone(), m.clone()))
                    } else {
                        None
                    };
                    let Some((func, recv, is_pub)) = found else {
                        return Err(terr(c.line, c.col, "unknown_method",
                            format!("type {} has no method {}", repr_str(&ty), repr_str(&m)),
                            "declare it in an `impl` block of the type, or call a free function"));
                    };
                    if *recv == Receiver::None {
                        return Err(terr(c.line, c.col, "unknown_method",
                            format!("{}::{} has no receiver, so it is not a method", owner.name, m),
                            "call it as an associated function: Owner::f(..)"));
                    }
                    if !*is_pub && module_of(func) != self.cur_mod {
                        // P9b-2: as for a path call (modules.rs `access`)
                        return Err(terr(c.line, c.col, "private_item",
                            format!("{}::{} is private to module {}", owner.name, m, module_of(func)),
                            "mark it `pub fn` in its impl block, or call it through a public item of that module"));
                    }
                    let r = c.args[0].clone();
                    let (line, col) = (r.line(), r.col());
                    if *recv == Receiver::Inout && !Self::is_place(&r) {
                        return Err(terr(c.line, c.col, "method_receiver",
                            format!("{}::{} takes `inout self`, so its receiver must be a variable or a field of one", owner.name, m),
                            "bind the value with `let mut x: T = ..;` and call the method on x"));
                    }
                    c.args[0] = match recv {
                        Receiver::Inout => Expr::InoutArg(InoutArg { line, col, expr: Box::new(r), ty: None, fill_range: None, post_refine: Vec::new() }),
                        Receiver::Take if Self::is_place(&r) => {
                            let mut path = Vec::new();
                            let mut cur = &r;
                            while let Expr::FieldAccess(fa) = cur {
                                path.push(fa.field.clone());
                                cur = &fa.base;
                            }
                            let Expr::Var(v) = cur else { unreachable!("is_place accepted the receiver") };
                            path.reverse();
                            Expr::Move(Move { line, col, name: v.name.clone(), fields: path, ty: None })
                        }
                        _ => r,
                    };
                    c.name = func.clone();
                    // P9b-3: a method of a generic type takes the receiver's type arguments first, then those written
                    // after its name (`s.map::<U>(..)`)
                    if !owner.args.is_empty() {
                        let mut t = owner.args.clone();
                        t.extend(c.targs.take().unwrap_or_default());
                        c.targs = Some(t);
                    }
                } else if value_match {
                    // P9b-3: the binders of a value `match` arm are in scope in the arm's value
                    let scrut = self.value_type(&c.args[0], scopes);
                    let arms = crate::ast::ValueMatch::arms(c);
                    for (a, e) in arms.iter().zip(c.args[1..].iter_mut()) {
                        let mut sc = HashMap::new();
                        self.bind_arm(scrut.as_deref(), &a.ctor, &a.binders, &[], &mut sc);
                        scopes.push(sc);
                        self.expr(e, scopes)?;
                        scopes.pop();
                    }
                }
            }
            Expr::Quant(q) => {
                self.expr(&mut q.lo, scopes)?;
                self.expr(&mut q.hi, scopes)?;
                scopes.push(HashMap::from([(q.var.clone(), None)]));
                self.expr(&mut q.body, scopes)?;
                for t in q.triggers.iter_mut() {
                    self.expr(t, scopes)?;
                }
                scopes.pop();
            }
            Expr::InoutArg(x) => self.expr(&mut x.expr, scopes)?,
            Expr::Unary(x) => self.expr(&mut x.operand, scopes)?,
            Expr::Binary(x) => {
                self.expr(&mut x.left, scopes)?;
                self.expr(&mut x.right, scopes)?;
            }
            Expr::Index(x) => {
                self.expr(&mut x.array, scopes)?;
                self.expr(&mut x.index, scopes)?;
            }
            Expr::Ctor(x) => {
                if let Some(a) = x.arg.as_mut() {
                    self.expr(a, scopes)?;
                }
            }
            Expr::StructLit(x) => {
                for f in x.fields.iter_mut() {
                    self.expr(&mut f.value, scopes)?;
                }
            }
            Expr::EnumCtor(x) => {
                for a in x.args.iter_mut() {
                    self.expr(a, scopes)?;
                }
            }
            Expr::FieldAccess(x) => self.expr(&mut x.base, scopes)?,
            Expr::IsVariant(x) => self.expr(&mut x.value, scopes)?,
            Expr::VariantField(x) => self.expr(&mut x.value, scopes)?,
            Expr::Spent(_) | Expr::IntLit(_) | Expr::BoolLit(_) | Expr::StrLit(_) | Expr::Var(_) | Expr::Move(_) => {}
        }
        Ok(())
    }
}
