//! Lower non-escaping closures to ordinary first-order verification obligations.
use crate::ast::*;
use crate::diagnostic::PruvError;
use std::collections::{BTreeMap, HashMap};
type R<T> = Result<T, PruvError>;
type Scope = HashMap<String, String>;
#[derive(Debug, Clone, PartialEq)]
pub struct Signature {
    pub kind: String,
    pub params: Vec<Param>,
    pub ret: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Adapter {
    pub target: String,
    pub params: Vec<Param>,
    pub captures: Vec<Param>,
    pub trusted: bool,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Closures {
    pub signatures: HashMap<String, Signature>,
    pub literals: Vec<(Vec<Param>, String, Vec<Stmt>)>,
    pub parameters: HashMap<(String, String), Signature>,
    pub calls: HashMap<String, String>,
    pub values: HashMap<String, Adapter>,
    pub havocs: Vec<String>,
}
impl Closures {
    pub fn present(&self) -> bool {
        !self.signatures.is_empty() || !self.literals.is_empty()
    }
    /// Recover the concrete Rust parameter types from the same specialized declarations as ordinary calls.
    pub fn concrete(&self, stems: &Scope, functions: &[Function]) -> Self {
        let mut result = Self::default();
        if self.parameters.is_empty() {
            return result;
        }
        let stem = |name: &str| {
            stems
                .get(name)
                .or_else(|| stems.get(&format!("crate::{name}")))
                .cloned()
                .unwrap_or_else(|| name.to_owned())
        };
        let declarations: HashMap<_, _> = functions.iter().map(|f| (f.name.as_str(), f)).collect();
        for ((owner, param), signature) in &self.parameters {
            let stub = stem(&format!("pruv_clp_{owner}_{param}"));
            let decl = declarations[stub.as_str()];
            result.parameters.insert(
                (stem(owner), param.clone()),
                Signature {
                    kind: signature.kind.clone(),
                    params: decl.params.clone(),
                    ret: decl.ret.clone(),
                },
            );
        }
        for (stub, param) in &self.calls {
            result.calls.insert(stem(stub), param.clone());
        }
        for (stub, adapter) in &self.values {
            let target = stem(&adapter.target);
            let (parameters, captures) = declarations[target.as_str()]
                .params
                .split_at(adapter.params.len());
            result.values.insert(
                stem(stub),
                Adapter {
                    target,
                    params: parameters.to_vec(),
                    captures: captures.to_vec(),
                    trusted: adapter.trusted,
                },
            );
        }
        result.havocs = self.havocs.iter().map(|n| stem(n)).collect();
        result
    }
}
fn err(l: i64, c: i64, code: &str, msg: &str) -> PruvError {
    PruvError::new(
        if code == "missing_effect" {
            "effect"
        } else {
            "type"
        },
        l,
        c,
        code,
        msg,
        match code {
            "closure_kind" => "match the parameter modes, result type and capture permissions",
            "closure_capture" => "pass a capture-free callback or bind an explicitly typed local",
            "closure_once" => "call the callback at most once on each path",
            "inout_alias" => "use disjoint arguments and captures",
            "callback_contract" => "remove the callback precondition",
            "missing_effect" => "declare the callback effects on the callee",
            "foreign_signature" => "use a supported trusted parameter type",
            "lemma_call" => {
                "pass a closure that calls the lemma as a statement, or call it before the call"
            }
            _ => "use a closure only as a direct argument of a statement-level call",
        },
    )
}
pub(crate) fn position(l: i64, c: i64) -> PruvError {
    err(
        l,
        c,
        "closure_position",
        "closure outside its supported parameter or call position",
    )
}
pub(crate) fn call(line: i64, col: i64, n: &str, args: Vec<Expr>) -> Expr {
    Expr::Call(Call {
        line,
        col,
        name: n.into(),
        args,
        ty: None,
        targs: None,
        inst: None,
        old: None,
        opaque_c: false,
        ens_c: false,
    })
}
fn generated(
    base: &Function,
    name: String,
    params: Vec<Param>,
    ret: String,
    body: Option<Vec<Stmt>>,
    line: i64,
    col: i64,
) -> Function {
    Function {
        products: Vec::new(),
        line,
        col,
        name,
        params,
        ret,
        effects: base.effects.clone(),
        requires: vec![],
        ensures: vec![],
        foreign: body.is_none().then(|| ForeignInfo {
            path: "@closure".into(),
            line,
            col,
            kind: ForeignKind::Internal,
        }),
        body: body.unwrap_or_default(),
        borrow_from: None,
        borrowed_result: false,
        ret_refine: None,
        tparams: vec![],
        decreases: None,
        cost: None,
        small_bound: None,
        x_auto: None,
        opaque: false,
        pred: false,
        lemma: false,
        ens_sym: false,
        attribute: None,
    }
}
pub fn iter_consumer(name: &str) -> bool {
    matches!(
        name,
        "pruv_iter_all" | "pruv_iter_any" | "pruv_iter_position"
    )
}
pub(crate) fn closure_ty(s: &str) -> bool {
    ["Fn(", "FnMut(", "FnOnce("].iter().any(|k| s.contains(k))
}
// Closure lowering rewrites children through mutable references.
fn children(e: &mut Expr) -> Vec<&mut Expr> {
    match e {
        Expr::Call(c) => c.args.iter_mut().collect(),
        Expr::Binary(b) => vec![&mut b.left, &mut b.right],
        Expr::InoutArg(a) => vec![&mut a.expr],
        Expr::Unary(u) => vec![&mut u.operand],
        Expr::Index(i) => vec![&mut i.array, &mut i.index],
        Expr::FieldAccess(f) => vec![&mut f.base],
        Expr::Ctor(c) => c.arg.iter_mut().map(Box::as_mut).collect(),
        Expr::Quant(q) => {
            let mut v = vec![q.lo.as_mut(), q.hi.as_mut(), q.body.as_mut()];
            v.extend(&mut q.triggers);
            v
        }
        Expr::StructLit(s) => s.fields.iter_mut().map(|f| &mut f.value).collect(),
        Expr::EnumCtor(e) => e.args.iter_mut().collect(),
        Expr::VariantField(f) => vec![&mut f.value],
        Expr::IsVariant(f) => vec![&mut f.value],
        _ => vec![],
    }
}
fn roots(s: &mut Stmt) -> Vec<&mut Expr> {
    match s {
        Stmt::Let(x) => vec![&mut x.value],
        Stmt::Assign(x) => vec![&mut x.value],
        Stmt::IndexAssign(x) => vec![&mut x.index, &mut x.value],
        Stmt::FieldAssign(x) => vec![&mut x.value],
        Stmt::Return(x) => x.value.iter_mut().collect(),
        Stmt::ExprStmt(x) => vec![&mut x.expr],
        Stmt::If(x) => vec![&mut x.cond],
        Stmt::While(x) => {
            let mut v = vec![&mut x.cond, &mut x.decreases];
            v.extend(&mut x.invariants);
            v
        }
        Stmt::ForMap(x) => {
            let mut v = vec![&mut x.place];
            v.extend(&mut x.invariants);
            v
        }
        Stmt::Assert(x) => vec![&mut x.cond],
        Stmt::Match(x) => vec![&mut x.scrutinee],
        Stmt::Par(x) => x.calls.iter_mut().collect(),
        _ => vec![],
    }
}
fn place(e: &Expr) -> Option<&str> {
    match e {
        Expr::Var(v) => Some(&v.name),
        Expr::FieldAccess(f) => place(&f.base),
        Expr::Index(i) => place(&i.array),
        _ => None,
    }
}
fn assigned(s: &Stmt) -> Option<&str> {
    match s {
        Stmt::Assign(a) => Some(&a.name),
        Stmt::FieldAssign(a) => Some(&a.name),
        Stmt::IndexAssign(a) => Some(&a.name),
        _ => None,
    }
}
fn nested(s: &mut Stmt) -> Vec<(Vec<String>, &mut Vec<Stmt>)> {
    match s {
        Stmt::If(i) => vec![(vec![], &mut i.then), (vec![], &mut i.els)],
        Stmt::While(w) => {
            let mut binders: Vec<String> = w.for_head.iter().map(|h| h.var.clone()).collect();
            // GAPFIX-32: the `enumerate` index and the second `zip` binder are the parser's second prefix `let`;
            // they are `for` binders too (untyped for captures), like the element binder
            if w.for_head.as_ref().is_some_and(|h| {
                matches!(
                    h.kind,
                    ForKind::CharIndices | ForKind::Enumerate | ForKind::Zip
                )
            }) {
                if let Some(Stmt::Let(a)) = w.body.get(1) {
                    binders.push(a.name.clone());
                }
            }
            vec![(binders, &mut w.body)]
        }
        Stmt::ForMap(m) => vec![(vec![m.key.clone(), m.val.clone()], &mut m.body)],
        Stmt::Match(m) => {
            let mut v: Vec<_> = m
                .arms
                .iter_mut()
                .map(|a| (a.binders.clone(), &mut a.body))
                .collect();
            if m.form != MatchForm::Match || !m.els.is_empty() {
                v.push((vec![], &mut m.els));
            }
            v
        }
        _ => vec![],
    }
}
// Capture analysis distinguishes reads, inout roots and moves, and rejects nested closures.
fn references(e: &mut Expr, visit: &mut impl FnMut(&str, u8)) -> R<()> {
    match e {
        Expr::Var(v) => visit(&v.name, 0),
        Expr::Move(m) => visit(&m.name, 2),
        Expr::InoutArg(a) => {
            if let Some(n) = place(&a.expr) {
                visit(n, 1)
            }
        }
        Expr::Call(c) if c.name == "@closure" => return Err(position(c.line, c.col)),
        _ => {}
    }
    for child in children(e) {
        references(child, visit)?
    }
    Ok(())
}
fn captures(body: &mut [Stmt], mut scope: Scope, out: &mut BTreeMap<String, u8>) -> R<()> {
    for s in body {
        let mut record = |n: &str, k: u8| {
            if scope.contains_key(n) {
                let e = out.entry(n.into()).or_default();
                *e = (*e).max(k);
            }
        };
        if let Some(n) = assigned(s) {
            record(n, 1)
        }
        for e in roots(s) {
            references(e, &mut record)?
        }
        for (binders, b) in nested(s) {
            let mut sub = scope.clone();
            for n in binders {
                sub.remove(&n);
            }
            captures(b, sub, out)?
        }
        if let Stmt::Let(l) = s {
            scope.remove(&l.name);
        }
    }
    Ok(())
}
struct Lower<'a> {
    data: &'a mut Closures,
    defs: HashMap<String, Function>,
    extra: Vec<Function>,
    sorts: usize,
}
// Nested callback arguments would require a second closure lifetime.
fn validate(ctx: &Lower<'_>, f: &Function, body: &mut [Stmt]) -> R<()> {
    for s in body {
        if matches!(&*s,Stmt::Let(a) if closure_ty(&a.ty)) {
            let (l, c) = s.position();
            return Err(position(l, c));
        }
        for e in roots(s) {
            ctx.rewrite(e, f, &mut HashMap::new(), false)?;
        }
        for (_, b) in nested(s) {
            validate(ctx, f, b)?;
        }
    }
    Ok(())
}
/// The literal at `arg` (an `@closure` placeholder) and its typed captures in `scope`, after the P13 capture rules.
fn literal_captures(
    data: &Closures,
    arg: &Expr,
    scope: &Scope,
) -> R<(Vec<Param>, String, Vec<Stmt>, BTreeMap<String, u8>)> {
    let (l, c) = (arg.line(), arg.col());
    let Expr::Call(a) = arg else {
        return Err(position(l, c));
    };
    let Some(Expr::IntLit(i)) = a.args.first() else {
        return Err(position(l, c));
    };
    let (ps, ret, mut body) = data.literals[i.value.parse::<usize>().unwrap()].clone();
    let mut free = scope.clone();
    for p in &ps {
        free.remove(&p.name);
    }
    // Callback parameters cannot be captured indirectly by calling them from the lifted body.
    let mut invalid = None;
    crate::foreign_shim::walk_stmts(&body, &mut |node| {
        if let crate::foreign_shim::Node::Expr(Expr::Call(c)) = node {
            if free.get(&c.name).is_some_and(|ty| closure_ty(ty)) {
                invalid = Some(position(c.line, c.col));
            }
        }
    });
    if let Some(e) = invalid {
        return Err(e);
    }
    let mut uses = BTreeMap::new();
    captures(&mut body, free, &mut uses)?;
    Ok((ps, ret, body, uses))
}
impl Lower<'_> {
    fn rewrite(
        &self,
        e: &mut Expr,
        f: &Function,
        counts: &mut HashMap<String, u8>,
        contract: bool,
    ) -> R<()> {
        let targs = match &*e {
            Expr::Call(a) => &a.targs,
            Expr::StructLit(a) => &a.targs,
            Expr::EnumCtor(a) => &a.targs,
            Expr::Ctor(a) => &a.targs,
            _ => &None,
        };
        if targs.iter().flatten().any(|t| closure_ty(&t.to_key())) {
            return Err(position(e.line(), e.col()));
        }
        if let Expr::Call(c) = &*e {
            if let Some(cf) = self.defs.get(&c.name) {
                for (a, p) in c.args.iter().zip(&cf.params) {
                    if closure_ty(&p.ty)
                        && !matches!(a,Expr::Call(v) if
                                    self.data.values.contains_key(&v.name))
                    {
                        return Err(position(a.line(), a.col()));
                    }
                }
            }
        }
        let name = match e {
            Expr::Var(v) => Some(&v.name),
            Expr::Call(c) => Some(&c.name),
            Expr::Move(m) => Some(&m.name),
            _ => None,
        };
        if let Some(n) = name {
            if n == "@closure" {
                return Err(position(e.line(), e.col()));
            }
            if let Some(sig) = self.data.parameters.get(&(f.name.clone(), n.clone())) {
                if contract || !matches!(e, Expr::Call(_)) {
                    return Err(position(e.line(), e.col()));
                }
                if let Expr::Call(c) = e {
                    if sig.kind == "FnOnce" {
                        let count = counts.entry(c.name.clone()).or_default();
                        *count += 1;
                        if *count > 1 {
                            return Err(err(
                                c.line,
                                c.col,
                                "closure_once",
                                "callback may be called twice",
                            ));
                        }
                    }
                    c.name = format!("pruv_clp_{}_{}", f.name, c.name);
                }
            }
        }
        if let Expr::Call(c) = e {
            if ValueIf::matches(c) || ValueMatch::matches(c) {
                self.rewrite(&mut c.args[0], f, counts, contract)?;
                let mut carry = counts.clone();
                for arm in &mut c.args[1..] {
                    let mut branch = carry.clone();
                    self.rewrite(arm, f, &mut branch, contract)?;
                    if let Expr::Call(g) = arm {
                        if g.name == ARM_GUARD {
                            self.guard_calls(&mut g.args[0], f, &mut carry);
                        }
                    }
                    for (p, k) in branch {
                        let v = counts.entry(p).or_default();
                        *v = (*v).max(k);
                    }
                }
                return Ok(());
            }
        }
        for x in children(e) {
            self.rewrite(x, f, counts, contract)?
        }
        Ok(())
    }
    /// Counts the `FnOnce` calls of an already rewritten match guard into `carry`.
    fn guard_calls(&self, e: &mut Expr, f: &Function, carry: &mut HashMap<String, u8>) {
        if let Expr::Call(c) = &*e {
            let prefix = format!("pruv_clp_{}_", f.name);
            if let Some(p) = c.name.strip_prefix(&prefix) {
                if self
                    .data
                    .parameters
                    .get(&(f.name.clone(), p.to_string()))
                    .is_some_and(|s| s.kind == "FnOnce")
                {
                    let k = carry.entry(p.to_string()).or_default();
                    *k = k.saturating_add(1);
                }
            }
        }
        for x in children(e) {
            self.guard_calls(x, f, carry)
        }
    }
    fn argument(
        &mut self,
        arg: &mut Expr,
        callee: &Function,
        sig: &Signature,
        caller: &Function,
        scope: &Scope,
        before: &mut Vec<Stmt>,
    ) -> R<Vec<Param>> {
        let (l, c) = (arg.line(), arg.col());
        let n = self.data.values.len();
        let kind = || {
            err(
                l,
                c,
                "closure_kind",
                "closure signature or captures do not match the parameter",
            )
        };
        let (params, ret, target, caps, body) = match arg {
            Expr::Call(a) if a.name == "@closure" => {
                let (ps, ret, body, uses) = literal_captures(self.data, arg, scope)?;
                let mut caps = Vec::new();
                for (name, mode) in uses {
                    let ty = scope[&name].clone();
                    if ty.is_empty() || ty == "_" || callee.trusted() {
                        return Err(err(
                            l,
                            c,
                            "closure_capture",
                            "callback cannot capture this binding",
                        ));
                    }
                    if closure_ty(&ty) {
                        return Err(position(l, c));
                    }
                    if mode == 2 && sig.kind != "FnOnce" || mode == 1 && sig.kind == "Fn" {
                        return Err(kind());
                    }
                    caps.push(Param {
                        nominal_slice: false,
                        proof_read: false,
                        borrowed_keys: false,
                        view_source: None,
                        by_ref: false,
                        name,
                        ty,
                        mode_pos: (mode == 1).then_some((l, c)),
                        take: mode == 2,
                        refine: None,
                    });
                }
                (
                    ps,
                    ret,
                    format!("pruv_cl{n}_{}", caller.name),
                    caps,
                    Some(body),
                )
            }
            Expr::Var(v) if callee.trusted() && !scope.contains_key(&v.name) => {
                let f = self.defs.get(&v.name).ok_or_else(kind)?;
                if f.foreign.is_some() || !f.tparams.is_empty() {
                    return Err(kind());
                }
                // R-6o-7: a lemma has no code after verification, so it is never a callback value
                if f.lemma {
                    return Err(err(
                        l,
                        c,
                        "lemma_call",
                        "a lemma is not a value; call it as a statement",
                    ));
                }
                if f.requires
                    .iter()
                    .any(|e| !matches!(e,Expr::BoolLit(b) if b.value))
                    || f.params.iter().any(|p| p.refine.is_some())
                {
                    return Err(err(
                        l,
                        c,
                        "callback_contract",
                        "callback requires an entry precondition",
                    ));
                }
                if f.effects.iter().any(|e| !callee.effects.contains(e)) {
                    return Err(err(
                        l,
                        c,
                        "missing_effect",
                        "callback exceeds trusted function effects",
                    ));
                }
                (
                    f.params.clone(),
                    f.ret.clone(),
                    f.name.clone(),
                    vec![],
                    None,
                )
            }
            _ => return Err(position(l, c)),
        };
        if ret != sig.ret
            || params.len() != sig.params.len()
            || params.iter().zip(&sig.params).any(|(p, q)| {
                p.ty != q.ty || p.take || p.mode_pos.is_some() != q.mode_pos.is_some()
            })
        {
            return Err(kind());
        }
        if let Some(mut body) = body {
            let mut ps = params.clone();
            ps.extend(caps.clone());
            let mut lifted = generated(callee, target.clone(), ps, ret, Some(Vec::new()), l, c);
            validate(self, &lifted, &mut body)?;
            lifted.body = body;
            self.extra.push(lifted);
        }
        let value = format!("pruv_clv_{n}");
        self.extra.push(generated(
            callee,
            value.clone(),
            vec![],
            "i64".into(),
            None,
            l,
            c,
        ));
        self.data.values.insert(
            value.clone(),
            Adapter {
                target,
                params,
                captures: caps.clone(),
                trusted: callee.trusted(),
            },
        );
        *arg = call(l, c, &value, vec![]);
        // every capture is an argument of the havoc stub, so the caller's move and borrow checks see shared captures too
        let changed: Vec<_> = caps.clone();
        if !changed.is_empty() {
            let name = format!("pruv_clh_{n}");
            let args = changed
                .iter()
                .map(|p| {
                    if p.take {
                        Expr::Move(Move {
                            line: l,
                            col: c,
                            name: p.name.clone(),
                            fields: vec![],
                            ty: None,
                        })
                    } else if p.mode_pos.is_none() {
                        Expr::Var(Var {
                            line: l,
                            col: c,
                            name: p.name.clone(),
                            ty: None,
                        })
                    } else {
                        Expr::InoutArg(InoutArg {
                            line: l,
                            col: c,
                            expr: Box::new(Expr::Var(Var {
                                line: l,
                                col: c,
                                name: p.name.clone(),
                                ty: None,
                            })),
                            ty: None,
                            fill_range: None,
                            post_refine: vec![],
                        })
                    }
                })
                .collect();
            self.extra.push(generated(
                callee,
                name.clone(),
                changed,
                "unit".into(),
                None,
                l,
                c,
            ));
            self.data.havocs.push(name.clone());
            before.push(Stmt::ExprStmt(ExprStmt {
                line: l,
                col: c,
                expr: call(l, c, &name, args),
            }));
        }
        Ok(caps)
    }
    /// GAPFIX-32 (R-6z2-5): a closure literal at a comparator sort becomes the plain function
    /// `pruv_cls<n>_<caller>(elements.., captures..) -> i64` (empty effects, no contract, verified on its own), and the
    /// callback argument the partial call `pruv_cls<n>_<caller>(captures..)`: the sort passes the elements in front.
    /// Captures are read only (the sort takes an `Fn`) and cannot be the sorted vector.
    fn read_literal(&mut self, call: &mut Call, caller: &Function, scope: &Scope) -> R<()> {
        let arg = &call.args[1];
        let (l, c) = (arg.line(), arg.col());
        let (ps, ret, mut body, uses) = literal_captures(self.data, arg, scope)?;
        if iter_consumer(&call.name) && (ps.len() != 1 || ret != "bool" || ps[0].refine.is_some()) {
            return Err(err(
                l,
                c,
                "closure_kind",
                "an iterator predicate takes one unrefined read parameter and returns bool",
            ));
        }
        let sorted = match &call.args[0] {
            Expr::InoutArg(a) => place(&a.expr).map(str::to_owned),
            _ => None,
        };
        if ps.iter().any(|p| p.take || p.mode_pos.is_some()) {
            return Err(err(
                l,
                c,
                "closure_kind",
                "a comparator sort closure takes its elements as read parameters",
            ));
        }
        let mut caps = Vec::new();
        for (name, mode) in uses {
            let ty = scope[&name].clone();
            if ty.is_empty() || ty == "_" {
                return Err(err(
                    l,
                    c,
                    "closure_capture",
                    "callback cannot capture this binding",
                ));
            }
            if closure_ty(&ty) {
                return Err(position(l, c));
            }
            if mode != 0 {
                return Err(err(l, c, "closure_kind",
                    "a comparator sort closure only reads its captures (no assignment, inout or move)"));
            }
            if sorted.as_deref() == Some(name.as_str()) {
                return Err(err(
                    l,
                    c,
                    "inout_alias",
                    "a comparator sort closure cannot capture the vector it sorts",
                ));
            }
            caps.push(Param {
                nominal_slice: false,
                proof_read: false,
                borrowed_keys: false,
                view_source: None,
                by_ref: false,
                name,
                ty,
                mode_pos: None,
                take: false,
                refine: None,
            });
        }
        let target = format!("pruv_cls{}_{}", self.sorts, caller.name);
        self.sorts += 1;
        // captures first: the partial call `target(captures..)` then maps onto the parameters by position
        let mut params = caps.clone();
        params.extend(ps);
        let mut lifted = generated(caller, target.clone(), params, ret, Some(Vec::new()), l, c);
        lifted.effects = vec![];
        validate(self, &lifted, &mut body)?;
        lifted.body = body;
        self.extra.push(lifted);
        let args = caps
            .into_iter()
            .map(|p| {
                Expr::Var(Var {
                    line: l,
                    col: c,
                    name: p.name,
                    ty: None,
                })
            })
            .collect();
        call.args[1] = self::call(l, c, &target, args);
        Ok(())
    }
    fn lift_iter_predicates(&mut self, e: &mut Expr, f: &Function, scope: &Scope) -> R<()> {
        if let Expr::Call(call) = e {
            if iter_consumer(&call.name) {
                if !matches!(call.args.get(1), Some(Expr::Call(lit)) if lit.name == "@closure") {
                    return Err(err(
                        call.line,
                        call.col,
                        "closure_kind",
                        "expected an iterator predicate literal",
                    ));
                }
                self.read_literal(call, f, scope)?;
            }
        }
        for child in children(e) {
            self.lift_iter_predicates(child, f, scope)?;
        }
        Ok(())
    }
    fn block(
        &mut self,
        body: &mut Vec<Stmt>,
        f: &Function,
        mut scope: Scope,
        counts: &mut HashMap<String, u8>,
    ) -> R<bool> {
        let mut live = true;
        for mut s in std::mem::take(body) {
            let (l, c) = s.position();
            if let Some(n) = assigned(&s) {
                if self
                    .data
                    .parameters
                    .contains_key(&(f.name.clone(), n.into()))
                {
                    return Err(position(l, c));
                }
            }
            let top = match &mut s {
                Stmt::Let(a) => {
                    if closure_ty(&a.ty) {
                        return Err(position(l, c));
                    }
                    Some(&mut a.value)
                }
                Stmt::Return(a) => a.value.as_mut(),
                Stmt::Assign(a) => Some(&mut a.value),
                Stmt::IndexAssign(a) => Some(&mut a.value),
                Stmt::FieldAssign(a) => Some(&mut a.value),
                Stmt::ExprStmt(a) => Some(&mut a.expr),
                _ => None,
            };
            if let Some(Expr::Call(call)) = top {
                if crate::foreign::is_vec_sort(&call.name)
                    && call.args.len() == 2
                    && matches!(&call.args[1], Expr::Call(a) if a.name == "@closure")
                {
                    self.read_literal(call, f, &scope)?;
                }
                if let Some(cf) = self
                    .defs
                    .get(&call.name)
                    .filter(|cf| cf.params.iter().any(|p| closure_ty(&p.ty)))
                    .cloned()
                {
                    let mut loans: Vec<(usize, Param)> = vec![];
                    for (i, (arg, p)) in call.args.iter_mut().zip(&cf.params).enumerate() {
                        if let Some(sig) = self.data.signatures.get(&p.ty).cloned() {
                            for cap in self.argument(arg, &cf, &sig, f, &scope, body)? {
                                loans.push((i, cap));
                            }
                        }
                    }
                    for (i, p) in &loans {
                        let exclusive = p.take || p.mode_pos.is_some();
                        let mut conflict = loans.iter().any(|(j, q)| {
                            i != j
                                && q.name == p.name
                                && (exclusive || q.take || q.mode_pos.is_some())
                        });
                        for (j, a) in call.args.iter_mut().enumerate() {
                            if j != *i && !loans.is_empty() {
                                references(a, &mut |n, k| {
                                    conflict |= n == p.name && (exclusive || k > 0)
                                })?
                            }
                        }
                        if conflict {
                            return Err(err(
                                l,
                                c,
                                "inout_alias",
                                "capture overlaps another argument",
                            ));
                        }
                    }
                }
            }
            let looped = matches!(s, Stmt::While(_) | Stmt::ForMap(_));
            let mut state = if live { counts.clone() } else { HashMap::new() };
            let contract = matches!(s, Stmt::Assert(_));
            for (i, e) in roots(&mut s).into_iter().enumerate() {
                self.lift_iter_predicates(e, f, &scope)?;
                let prev = state.clone();
                self.rewrite(e, f, &mut state, contract || looped && i > 0)?;
                if looped && prev != state {
                    return Err(err(
                        l,
                        c,
                        "closure_once",
                        "loop can call this callback repeatedly",
                    ));
                }
            }
            let branches = matches!(s, Stmt::If(_) | Stmt::Match(_));
            let mut any = false;
            let mut joined = state.clone();
            // a false match guard falls through, so its calls count on every later arm
            let mut carry = state.clone();
            for (binders, b) in nested(&mut s) {
                let mut sub = scope.clone();
                for n in binders {
                    sub.insert(n, String::new());
                }
                let mut branch = carry.clone();
                if looped {
                    for ((owner, p), sig) in &self.data.parameters {
                        if owner == &f.name && sig.kind == "FnOnce" {
                            branch.insert(p.clone(), 1);
                        }
                    }
                }
                let alive = self.block(b, f, sub, &mut branch)?;
                if let Some(Stmt::ExprStmt(g)) = b.first_mut() {
                    if let Expr::Call(c) = &mut g.expr {
                        if c.name == ARM_GUARD {
                            self.guard_calls(&mut c.args[0], f, &mut carry);
                        }
                    }
                }
                if alive {
                    any = true;
                    if !looped {
                        for (n, k) in branch {
                            let e = joined.entry(n).or_default();
                            *e = (*e).max(k);
                        }
                    }
                }
            }
            if live {
                *counts = joined;
            }
            live &= !matches!(s, Stmt::Return(_)) && (!branches || any);
            if let Stmt::Let(a) = &s {
                // a `for` binder stays untyped: the parser's synthesized `let i: i64 = ..` must not make it capturable
                if scope.get(&a.name).map_or(true, |t| !t.is_empty()) {
                    scope.insert(a.name.clone(), a.ty.clone());
                }
            }
            body.push(s);
        }
        Ok(live)
    }
}
pub fn lower(prog: &mut Program) -> R<()> {
    if !prog.closures.present() {
        return Ok(());
    }
    let mut data = std::mem::take(&mut prog.closures);
    let mut ctx = Lower {
        data: &mut data,
        defs: prog
            .functions
            .iter()
            .map(|f| (f.name.clone(), f.clone()))
            .collect(),
        extra: vec![],
        sorts: 0,
    };
    for a in &prog.aliases {
        if closure_ty(&a.rhs) {
            return Err(position(a.line, a.col));
        }
    }
    for d in &prog.types {
        if let TypeDecl::Struct(s) = d {
            for inv in &s.invariants {
                let mut bad = None;
                crate::foreign_shim::walk_expr(inv, &mut |node| {
                    if let crate::foreign_shim::Node::Expr(Expr::Call(c)) = node {
                        if c.name == "@closure" {
                            bad = Some(position(c.line, c.col))
                        }
                    }
                });
                if let Some(e) = bad {
                    return Err(e);
                }
            }
        }
        let fields: Vec<_> = match d {
            TypeDecl::Struct(s) => s.fields.iter().collect(),
            TypeDecl::Enum(e) => e.variants.iter().flat_map(|v| &v.fields).collect(),
        };
        for p in fields {
            if closure_ty(&p.ty) {
                return Err(position(p.line, p.col));
            }
        }
    }
    for f in &mut prog.functions {
        if closure_ty(&f.ret) {
            return Err(position(f.line, f.col));
        }
        let original = &ctx.defs[&f.name];
        for p in &mut f.params {
            if !closure_ty(&p.ty) {
                continue;
            }
            let sig = ctx
                .data
                .signatures
                .get(&p.ty)
                .ok_or_else(|| position(f.line, f.col))?;
            if !f.tparams.is_empty()
                || f.foreign.is_some() && sig.kind != "FnMut"
                || closure_ty(&sig.ret)
                || sig.params.iter().any(|p| closure_ty(&p.ty))
            {
                return Err(position(f.line, f.col));
            }
            if p.take || p.mode_pos.is_some() {
                return Err(err(
                    f.line,
                    f.col,
                    "closure_param",
                    "closure parameter must be read",
                ));
            }
            if f.foreign.is_some() {
                if !crate::foreign::allowed_result(&crate::gtype::GType::from_key(&sig.ret), false)
                {
                    return Err(err(
                        f.line,
                        f.col,
                        "foreign_signature",
                        "unsupported trusted callback result",
                    ));
                }
                for q in &sig.params {
                    let host = prog.types.iter().any(|d| {
                        matches!(d,TypeDecl::Struct(s) if
                                    s.host.is_some()&&s.name==q.ty)
                    });
                    let allowed = if q.mode_pos.is_some() {
                        host
                    } else {
                        crate::foreign::allowed_param(&crate::gtype::GType::from_key(&q.ty))
                    };
                    if !allowed {
                        return Err(err(
                            f.line,
                            f.col,
                            "foreign_signature",
                            "unsupported trusted callback parameter",
                        ));
                    }
                }
            }
            ctx.data
                .parameters
                .insert((f.name.clone(), p.name.clone()), sig.clone());
            p.ty = "i64".into();
            let name = format!("pruv_clp_{}_{}", f.name, p.name);
            ctx.data.calls.insert(name.clone(), p.name.clone());
            ctx.extra.push(generated(
                original,
                name,
                sig.params.clone(),
                sig.ret.clone(),
                None,
                f.line,
                f.col,
            ));
        }
    }
    for f in &mut prog.functions {
        let orig = ctx.defs[&f.name].clone();
        let mut counts = HashMap::new();
        for e in f
            .requires
            .iter_mut()
            .chain(&mut f.ensures)
            .chain(&mut f.decreases)
            .chain(&mut f.cost)
        {
            ctx.rewrite(e, &orig, &mut counts, true)?
        }
        ctx.block(
            &mut f.body,
            &orig,
            orig.params
                .iter()
                .map(|p| (p.name.clone(), p.ty.clone()))
                .collect(),
            &mut counts,
        )?;
    }
    prog.functions.extend(ctx.extra);
    data.signatures.clear();
    data.literals.clear();
    prog.closures = data;
    Ok(())
}
