//! GAPFIX-12 item 6a (R-6f-9b, Unread class): the buffer paths of a read host entry parameter that no executed code
//! reads, so the rs/rust entry glue need not walk them to establish the 2^40 representation bound.
//!
//! The verifier assumes every buffer an entry receives is at most 2^40 long (SPEC "Length bound at host boundaries").
//! A buffer the program never mentions cannot influence any executed operation, so the bound on it is never used and
//! the O(n) entry walk over it (which hand Rust does not have) can go. Only the Unread class is decided here: a path
//! counts as read (`Touch::All`) on any mention the scan does not recognise, on every mention inside a contract
//! (requires / ensures / loop invariant / decreases / assert) other than `len` of a vector root, and on any whole
//! element use other than a field projection, a match whose binders are all unused, or a pass to a plain read
//! parameter of a Pruv function (followed into that function; cycles count as read).
//!
//! PERF-14 S2 (R-6f-9b classes 2 and the `take` rule), only when `Ctx::ext` (verified, foreign checks not `all`, no user
//! trusted fn, no trust_callers, no raw_entries): a string field used only as a direct operand of string equality
//! (`string_eq`) is EqOnly (R-6f-9a: equality does not depend on the bound), so it is not walked; and a
//! `take` parameter of a host entry is scanned like a read one through one alias `let A = move q;`, where `return A`,
//! `return vec_push(move A, x)` and `A = vec_push(move A, x)` hand the elements back to the host unread.
use crate::ast::*;
use crate::foreign_shim::{walk_expr, walk_stmts, Node};
use crate::gtype::GType;
use crate::typeinfo::TypeTable;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The parts of a value that some code reads. `Part(map)` on a record lists the fields read (missing = unread); on an
/// enum or option it means only the tag is read (no payload buffer).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Touch {
    All,
    Part(BTreeMap<String, Touch>),
}

impl Touch {
    fn none() -> Touch {
        Touch::Part(BTreeMap::new())
    }
    fn merge(self, other: Touch) -> Touch {
        match (self, other) {
            (Touch::Part(mut a), Touch::Part(b)) => {
                for (k, v) in b {
                    let t = match a.remove(&k) {
                        Some(x) => x.merge(v),
                        None => v,
                    };
                    a.insert(k, t);
                }
                Touch::Part(a)
            }
            _ => Touch::All,
        }
    }
    /// The touch of field `name` (a missing field is unread: `None`).
    pub(crate) fn field(&self, name: &str) -> Option<&Touch> {
        match self {
            Touch::All => Some(&Touch::All),
            Touch::Part(m) => m.get(name),
        }
    }
    pub(crate) fn is_all(&self) -> bool {
        matches!(self, Touch::All)
    }
    /// Node count, stopping once it passes `cap`.
    fn size(&self, cap: usize) -> usize {
        match self {
            Touch::All => 1,
            Touch::Part(m) => {
                let mut n = 1;
                for t in m.values() {
                    n += t.size(cap - n.min(cap));
                    if n > cap {
                        break;
                    }
                }
                n
            }
        }
    }
}

/// Audit M4: a summary larger than this many nodes counts as `All` (keeps the whole walk), so nested records that
/// double at each level cannot make the analysis exponential.
const TOUCH_CAP: usize = 64;

struct Ctx<'a> {
    fns: HashMap<&'a str, &'a Function>,
    table: &'a TypeTable,
    recursive: &'a dyn Fn(&str) -> bool,
    memo: HashMap<(String, String), Touch>,
    busy: HashSet<(String, String)>,
    proof: HashSet<(String, String)>,
    /// PERF-14 S2: EqOnly fields and `take` entry parameters (see the module note)
    ext: bool,
    /// Direct bindings validate all lengths separately, also through read calls.
    direct: bool,
}

/// The touch of every read user-record / enum / Vec-of-those parameter of the host entries that is not `All`.
pub(crate) fn entry_touch(
    prog: &Program,
    entries: &HashSet<String>,
    table: &TypeTable,
    recursive: &dyn Fn(&str) -> bool,
    ext: bool,
) -> HashMap<(String, String), Touch> {
    entry_touch_impl(prog, entries, table, recursive, ext, false)
}

/// Direct record views still validate every length, including those used only in
/// erased proof code. Compute what must be materialized separately from that walk.
pub(crate) fn binding_touch(
    prog: &Program,
    entries: &HashSet<String>,
    table: &TypeTable,
    recursive: &dyn Fn(&str) -> bool,
) -> HashMap<(String, String), Touch> {
    entry_touch_impl(prog, entries, table, recursive, false, true)
}

fn entry_touch_impl(
    prog: &Program,
    entries: &HashSet<String>,
    table: &TypeTable,
    recursive: &dyn Fn(&str) -> bool,
    ext: bool,
    bindings: bool,
) -> HashMap<(String, String), Touch> {
    let mut cx = Ctx {
        fns: prog
            .functions
            .iter()
            .map(|f| (f.name.as_str(), f))
            .collect(),
        table,
        recursive,
        memo: HashMap::new(),
        busy: HashSet::new(),
        proof: proof_read_set(prog),
        ext,
        direct: false,
    };
    let mut direct = Vec::new();
    let mut out = HashMap::new();
    for f in prog.functions.iter().filter(|f| entries.contains(&f.name)) {
        for p in &f.params {
            if user_root(&cx, &p.ty).is_none() || !reaches_buffer(table, &p.ty, &mut HashSet::new())
            {
                continue;
            }
            if bindings
                && !p.take
                && p.mode_pos.is_none()
                && (matches!(table.decl(&p.ty), Some(TypeDecl::Struct(_)))
                    || crate::llvmgen::host_option_payload(&p.ty)
                        .is_some_and(|t| matches!(table.decl(t), Some(TypeDecl::Struct(_)))))
            {
                direct.push((f, p));
                continue;
            }
            let t = if p.take {
                take_touch(&mut cx, f, p)
            } else {
                param_touch(&mut cx, &f.name, &p.name)
            };
            if !t.is_all() {
                out.insert((f.name.clone(), p.name.clone()), t);
            }
        }
    }
    // Summaries used to omit validation walks must never be shared with
    // materialization-only summaries, even for the same helper function.
    cx.memo.clear();
    cx.direct = true;
    for (f, p) in direct {
        let t = param_touch(&mut cx, &f.name, &p.name);
        if !t.is_all() {
            out.insert((f.name.clone(), p.name.clone()), t);
        }
    }
    out
}

/// For a parameter type `S` / `Vec<S>` (S a non-generic, non-recursive user record or enum, or an Option over one or
/// over String): (is a vector, element type key).
fn user_root(cx: &Ctx<'_>, ty: &str) -> Option<(bool, String)> {
    let g = GType::from_key(ty);
    let (vec, elem) = if g.name == "vec" && g.args.len() == 1 {
        (true, g.args[0].clone())
    } else {
        (false, g)
    };
    let ok = |e: &GType| match cx.table.decl(&e.name) {
        Some(TypeDecl::Struct(s)) => {
            !s.sealed && s.host.is_none() && s.tparams.is_empty() && !(cx.recursive)(&e.name)
        }
        Some(TypeDecl::Enum(en)) => en.tparams.is_empty() && !(cx.recursive)(&e.name),
        _ => false,
    };
    let fine = ok(&elem)
        || !vec
            && elem.name == "option"
            && elem.args.len() == 1
            && (elem.args[0].name == "string" || ok(&elem.args[0]));
    fine.then(|| (vec, elem.to_key()))
}

/// Whether a value of type `ty` can hold a buffer (string, vector, array, map, ...) that the entry walk checks.
pub(crate) fn reaches_buffer(table: &TypeTable, ty: &str, seen: &mut HashSet<String>) -> bool {
    let g = GType::from_key(ty);
    reaches_g(table, &g, seen)
}

fn reaches_g(table: &TypeTable, g: &GType, seen: &mut HashSet<String>) -> bool {
    if matches!(g.name.as_str(), "option" | "result") || crate::gtype::is_tuple_name(&g.name) {
        return g.args.iter().any(|a| reaches_g(table, a, seen))
            || table
                .decl(&g.name)
                .is_some_and(|_| reaches_decl(table, &g.name, seen));
    }
    if g.name == "bool"
        || g.name == "f64"
        || g.name == "unit"
        || crate::intwidth::of(&g.name).is_some()
    {
        return false;
    }
    match table.decl(&g.name) {
        Some(_) if g.args.is_empty() => reaches_decl(table, &g.name, seen),
        _ => true, // strings, vectors, arrays, maps, generic instances: assume a buffer
    }
}

fn reaches_decl(table: &TypeTable, name: &str, seen: &mut HashSet<String>) -> bool {
    if !seen.insert(name.to_string()) {
        return false;
    }
    match table.decl(name) {
        Some(TypeDecl::Struct(s)) => s.fields.iter().any(|f| reaches_buffer(table, &f.ty, seen)),
        Some(TypeDecl::Enum(e)) => e
            .variants
            .iter()
            .flat_map(|v| &v.fields)
            .any(|f| reaches_buffer(table, &f.ty, seen)),
        _ => true,
    }
}

fn plain_param<'a>(cx: &Ctx<'a>, fname: &str, pname: &str) -> Option<(&'a Function, &'a Param)> {
    let f = *cx.fns.get(fname)?;
    let p = f.params.iter().find(|p| p.name == pname)?;
    (f.foreign.is_none()
        && !f.trusted()
        && !p.take
        && p.mode_pos.is_none()
        && (cx.direct
            || !p.proof_read && !cx.proof.contains(&(fname.to_string(), pname.to_string()))))
    .then_some((f, p))
}

fn param_touch(cx: &mut Ctx<'_>, fname: &str, pname: &str) -> Touch {
    let key = (fname.to_string(), pname.to_string());
    if let Some(t) = cx.memo.get(&key) {
        return t.clone();
    }
    if !cx.busy.insert(key.clone()) {
        return Touch::All;
    }
    let t = match plain_param(cx, fname, pname) {
        // a type that reaches no buffer has no walk to drop: nothing to analyse (keeps doubling scalar records linear)
        Some((_, p)) if !reaches_buffer(cx.table, &p.ty, &mut HashSet::new()) => Touch::none(),
        Some((f, p)) => match user_root(cx, &p.ty) {
            Some((vec, elem)) => scan(cx, f, pname, vec, &elem, false),
            None => Touch::All,
        },
        None => Touch::All,
    };
    let t = if t.size(TOUCH_CAP) > TOUCH_CAP {
        Touch::All
    } else {
        t
    };
    cx.busy.remove(&key);
    cx.memo.insert(key, t.clone());
    t
}

/// PERF-14 S2: a `take` parameter of a host entry (never of an internal callee: an internal call's result is not
/// handed to the host, review B2). Same exclusions as `plain_param` but `take`; a contract on `result` keeps the walk.
fn take_touch(cx: &mut Ctx<'_>, f: &Function, p: &Param) -> Touch {
    if !cx.ext
        || f.foreign.is_some()
        || f.trusted()
        || p.mode_pos.is_some()
        || p.proof_read
        || cx.proof.contains(&(f.name.clone(), p.name.clone()))
        || !f.ensures.is_empty()
    {
        return Touch::All;
    }
    let t = match user_root(cx, &p.ty) {
        Some((vec, elem)) => scan(cx, f, &p.name, vec, &elem, true),
        None => Touch::All,
    };
    if t.size(TOUCH_CAP) > TOUCH_CAP {
        Touch::All
    } else {
        t
    }
}

/// PERF-14 S2: the one alias `A` of `let [mut] A = move q;` (bound once, q not mentioned elsewhere is checked by scan).
fn take_alias(stmts: &[Stmt], q: &str) -> Option<String> {
    let mut found: Vec<String> = Vec::new();
    walk_stmts(stmts, &mut |n| {
        if let Node::Let(l) = n {
            if !l.ghost && matches!(&l.value, Expr::Move(v) if v.name == q && v.fields.is_empty()) {
                found.push(l.name.clone());
            }
        }
    });
    (found.len() == 1).then(|| found.remove(0))
}

fn push_of<'a>(e: &'a Expr, a: &str, user: &dyn Fn(&str) -> bool) -> Option<&'a Expr> {
    match e {
        Expr::Call(c)
            if c.name == "vec_push"
                && !user(&c.name)
                && c.args.len() == 2
                && matches!(&c.args[0], Expr::Move(v) if v.name == a && v.fields.is_empty()) =>
        {
            Some(&c.args[0])
        }
        _ => None,
    }
}

/// PERF-14 S2: the mentions of alias `a` that hand the vector back to the host whole: `return A`, `return move A`,
/// `return vec_push(move A, x)` and `A = vec_push(move A, x)` (the assignment keeps it the same alias).
fn host_moves(
    stmts: &[Stmt],
    a: &str,
    user: &dyn Fn(&str) -> bool,
    out: &mut HashSet<*const Expr>,
) {
    for s in stmts {
        match s {
            Stmt::Return(r) => match &r.value {
                Some(e) if is_name(e, a) => {
                    out.insert(e as *const Expr);
                }
                Some(e) => {
                    if let Some(m) = push_of(e, a, user) {
                        out.insert(m as *const Expr);
                    }
                }
                None => {}
            },
            Stmt::Assign(x) if x.name == a && !x.deref => {
                if let Some(m) = push_of(&x.value, a, user) {
                    out.insert(m as *const Expr);
                }
            }
            Stmt::If(i) => {
                host_moves(&i.then, a, user, out);
                host_moves(&i.els, a, user, out);
            }
            Stmt::While(w) => host_moves(&w.body, a, user, out),
            Stmt::ForMap(w) => host_moves(&w.body, a, user, out),
            Stmt::Match(m) => {
                for arm in &m.arms {
                    host_moves(&arm.body, a, user, out);
                }
                host_moves(&m.els, a, user, out);
            }
            _ => {}
        }
    }
}

fn is_name(e: &Expr, q: &str) -> bool {
    matches!(e, Expr::Var(v) if v.name == q)
        || matches!(e, Expr::Move(v) if v.name == q && v.fields.is_empty())
}

/// Contract expressions inside a body (loop invariants, decreases, asserts) and the match statements.
fn collect<'a>(
    stmts: &'a [Stmt],
    contracts: &mut Vec<&'a Expr>,
    matches: &mut Vec<&'a Match>,
    rebound: &mut Vec<&'a str>,
) {
    for s in stmts {
        match s {
            Stmt::Let(l) => rebound.push(&l.name),
            Stmt::If(i) => {
                collect(&i.then, contracts, matches, rebound);
                collect(&i.els, contracts, matches, rebound);
            }
            Stmt::While(w) => {
                contracts.extend(w.invariants.iter());
                contracts.push(&w.decreases);
                collect(&w.body, contracts, matches, rebound);
            }
            Stmt::ForMap(w) => {
                rebound.push(&w.key);
                rebound.push(&w.val);
                contracts.extend(w.invariants.iter());
                collect(&w.body, contracts, matches, rebound);
            }
            Stmt::Assert(a) => contracts.push(&a.cond),
            Stmt::Match(m) => {
                matches.push(m);
                for arm in &m.arms {
                    rebound.extend(arm.binders.iter().map(|b| b.as_str()));
                    collect(&arm.body, contracts, matches, rebound);
                }
                collect(&m.els, contracts, matches, rebound);
            }
            _ => {}
        }
    }
}

/// GAPFIX-21: the key of an option's payload in a `Touch::Part` map (a map without it reads only the tag).
pub(crate) const SOME: &str = "#some";

/// Whether a statement of `stmts` assigns `name` (whole, an index or a field).
fn assigns(stmts: &[Stmt], name: &str) -> bool {
    stmts.iter().any(|s| match s {
        Stmt::Assign(a) => a.name == name,
        Stmt::IndexAssign(a) => a.name == name,
        Stmt::FieldAssign(a) => a.name == name,
        Stmt::If(i) => assigns(&i.then, name) || assigns(&i.els, name),
        Stmt::While(w) => assigns(&w.body, name),
        Stmt::ForMap(w) => assigns(&w.body, name),
        Stmt::Match(m) => m.arms.iter().any(|a| assigns(&a.body, name)) || assigns(&m.els, name),
        _ => false,
    })
}

/// GAPFIX-21: the touch of `match P { Some(b) => .., None => .. }` over an `Option<S>` place `P` (S a plain user
/// struct): the tag, plus (under `SOME`) what the binder reads. Every mention of `b` must be the base of a field
/// projection `b.g` (reads `g` whole) or an argument of a plain read parameter of type `S` of a Pruv function (reads
/// what that parameter reads). Any other mention, a mention in a contract, a second binding of the name or an
/// assignment gives `None`, and the caller keeps the whole field.
fn binder_touch(
    cx: &mut Ctx<'_>,
    m: &Match,
    ty: &str,
    contracts: &[&Expr],
    rebound: &[&str],
) -> Option<Touch> {
    let g = GType::from_key(ty);
    if g.name != "option" || g.args.len() != 1 {
        return None;
    }
    let s = g.args[0].to_key();
    match cx.table.decl(&g.args[0].name) {
        Some(TypeDecl::Struct(d))
            if !d.sealed && d.host.is_none() && d.tparams.is_empty() && !(cx.recursive)(&s) => {}
        _ => return None,
    }
    let mut payload = Touch::none();
    for arm in &m.arms {
        if arm.pats.iter().any(|p| p.is_some()) {
            return None;
        }
        let b = match (arm.ctor.as_str(), arm.binders.as_slice()) {
            (_, []) => continue,
            ("Some", [b]) => b.as_str(),
            _ => return None,
        };
        if rebound.iter().filter(|n| **n == b).count() != 1 || assigns(&arm.body, b) {
            return None;
        }
        let named = |e: &Expr| is_name(e, b) || matches!(e, Expr::Move(v) if v.name == b);
        for c in contracts {
            let mut ns = Vec::new();
            ex(c, &mut ns);
            if ns.iter().any(|e| named(e)) {
                return None;
            }
        }
        let mut nodes = Vec::new();
        st(&arm.body, &mut nodes);
        let mut ok: HashSet<*const Expr> = HashSet::new();
        for &e in &nodes {
            match e {
                Expr::FieldAccess(x) if matches!(&*x.base, Expr::Var(v) if v.name == b) => {
                    ok.insert(&*x.base as *const Expr);
                    let mut mp = BTreeMap::new();
                    mp.insert(x.field.clone(), Touch::All);
                    payload = payload.merge(Touch::Part(mp));
                }
                Expr::Call(c) => {
                    let Some(h) = cx.fns.get(c.name.as_str()).copied() else {
                        continue;
                    };
                    for (k, a) in c.args.iter().enumerate() {
                        if matches!(a, Expr::Var(v) if v.name == b) {
                            let t = match h.params.get(k) {
                                Some(hp) if hp.ty == s => param_touch(cx, &h.name, &hp.name),
                                _ => Touch::All,
                            };
                            ok.insert(a as *const Expr);
                            payload = payload.merge(t);
                        }
                    }
                }
                _ => {}
            }
        }
        if nodes
            .iter()
            .any(|&e| named(e) && !ok.contains(&(e as *const Expr)))
        {
            return None;
        }
    }
    if payload.is_all() {
        return None;
    }
    Some(Touch::Part(BTreeMap::from([(SOME.to_string(), payload)])))
}

fn mentions(stmts: &[Stmt], name: &str) -> bool {
    let mut hit = false;
    walk_stmts(stmts, &mut |n| match n {
        Node::Expr(e) => hit |= is_name(e, name) || matches!(e, Expr::Move(v) if v.name == name),
        Node::Let(l) => hit |= l.name == name,
        Node::ForMap(w) => hit |= w.key == name || w.val == name,
    });
    hit
}

fn scan(cx: &mut Ctx<'_>, f: &Function, q0: &str, vec: bool, elem: &str, take: bool) -> Touch {
    let user = |cx: &Ctx<'_>, name: &str| cx.fns.contains_key(name);
    let mut contracts: Vec<&Expr> = f.requires.iter().chain(&f.ensures).collect();
    let mut matches = Vec::new();
    let mut rebound = Vec::new();
    collect(&f.body, &mut contracts, &mut matches, &mut rebound);
    if rebound.contains(&q0) {
        return Touch::All;
    }
    // PERF-14 S2: a taken parameter is followed through its one alias; the alias is scanned in its place
    let mut handed: HashSet<*const Expr> = HashSet::new();
    let alias = if take { take_alias(&f.body, q0) } else { None };
    if take {
        let Some(a) = alias.as_deref() else {
            return Touch::All;
        };
        if rebound.iter().filter(|n| **n == a).count() != 1 {
            return Touch::All;
        }
        let fns = &cx.fns;
        host_moves(&f.body, a, &|n| fns.contains_key(n), &mut handed);
        // audit B1: only the alias initialiser `let A = move q;` itself (a partial `move q.f` stays a read)
        walk_stmts(&f.body, &mut |n| {
            if let Node::Let(l) = n {
                if l.name == a
                    && !l.ghost
                    && matches!(&l.value, Expr::Move(v) if v.name == q0 && v.fields.is_empty())
                {
                    handed.insert(&l.value as *const Expr);
                }
            }
        });
    }
    let q: &str = alias.as_deref().unwrap_or(q0);
    let is_name = |e: &Expr, n: &str| is_name(e, n) || n == q && is_name(e, q0);
    // every mention of `q` inside a contract
    let mut in_contract: HashSet<*const Expr> = HashSet::new();
    for c in &contracts {
        walk_expr(c, &mut |n| {
            if let Node::Expr(e) = n {
                if is_name(e, q) || matches!(e, Expr::Move(v) if v.name == q || v.name == q0) {
                    in_contract.insert(e as *const Expr);
                }
            }
        });
    }
    // the element expression rooted at `q`, returning the root mention
    let elem_root = |cx: &Ctx<'_>, e: &Expr| -> Option<*const Expr> {
        if vec {
            match e {
                Expr::Call(c)
                    if c.name == "vec_get"
                        && !user(cx, &c.name)
                        && c.args.len() == 2
                        && is_name(&c.args[0], q) =>
                {
                    Some(&c.args[0] as *const Expr)
                }
                _ => None,
            }
        } else {
            is_name(e, q).then_some(e as *const Expr)
        }
    };
    let field_ty = |cx: &Ctx<'_>, g: &str| -> Option<String> {
        match cx.table.decl(&GType::from_key(elem).name) {
            Some(TypeDecl::Struct(s)) => {
                s.fields.iter().find(|x| x.name == g).map(|x| x.ty.clone())
            }
            _ => None,
        }
    };
    let mut touch = Touch::none();
    let mut handled: HashSet<*const Expr> = HashSet::new();
    let mut len_ok: HashSet<*const Expr> = HashSet::new();
    let mut field_set: HashMap<*const Expr, Touch> = HashMap::new();
    // matches whose binders are all unused read only the tag of their scrutinee
    for m in &matches {
        let unused = m.arms.iter().all(|a| {
            a.pats.iter().all(|p| p.is_none()) && a.binders.iter().all(|b| !mentions(&a.body, b))
        });
        // A direct Option<S> match is a read of the tag and of the union of the
        // binder uses. The arm walk includes loop bounds, assertions and invariants.
        if cx.direct && !unused && is_name(&m.scrutinee, q) {
            if let Some(t) = binder_touch(cx, m, elem, &[], &rebound) {
                handled.insert(&m.scrutinee as *const Expr);
                touch = touch.merge(t);
            }
            continue;
        }
        if !unused {
            // GAPFIX-21: `match root.f { Some(b) => .. b.g .. }` on an `Option<S>` field reads the payload only
            // through the binder's projections (and read passes), so the payload touch is what the binder reads
            if let Expr::FieldAccess(fa) = &m.scrutinee {
                if elem_root(cx, &fa.base).is_some() {
                    if let Some(t) = field_ty(cx, &fa.field)
                        .and_then(|ty| binder_touch(cx, m, &ty, &contracts, &rebound))
                    {
                        field_set.insert(&m.scrutinee as *const Expr, t);
                    }
                }
            }
            continue;
        }
        if let Some(r) = elem_root(cx, &m.scrutinee) {
            if !matches!(
                cx.table.decl(&GType::from_key(elem).name),
                Some(TypeDecl::Struct(_))
            ) {
                handled.insert(r);
            }
        } else if let Expr::FieldAccess(fa) = &m.scrutinee {
            if elem_root(cx, &fa.base).is_some() {
                field_set.insert(&m.scrutinee as *const Expr, Touch::none());
            }
        }
    }
    let mut nodes: Vec<&Expr> = Vec::new();
    for e in f.requires.iter().chain(&f.ensures) {
        ex(e, &mut nodes);
    }
    st(&f.body, &mut nodes);
    // PERF-14 S2 (R-6f-9a, review B5): direct operands of string equality; a string field among them is EqOnly
    let mut eq_ops: HashSet<*const Expr> = HashSet::new();
    if cx.ext {
        for &e in &nodes {
            match e {
                Expr::Call(c)
                    if c.name == "string_eq" && !user(cx, &c.name) && c.args.len() == 2 =>
                {
                    eq_ops.extend(c.args.iter().map(|a| a as *const Expr));
                }
                Expr::Binary(b) if matches!(b.op.as_str(), "==" | "!=") => {
                    eq_ops.insert(&*b.left as *const Expr);
                    eq_ops.insert(&*b.right as *const Expr);
                }
                _ => {}
            }
        }
    }
    // pre-order: a call is seen before its argument field projections
    for &e in &nodes {
        let ptr = e as *const Expr;
        match e {
            Expr::Call(c)
                if c.name == "len"
                    && !user(cx, &c.name)
                    && c.args.len() == 1
                    && vec
                    && is_name(&c.args[0], q) =>
            {
                handled.insert(&c.args[0] as *const Expr);
                len_ok.insert(&c.args[0] as *const Expr);
            }
            Expr::Call(c) if user(cx, &c.name) => {
                let Some(h) = cx.fns.get(c.name.as_str()).copied() else {
                    continue;
                };
                for (k, a) in c.args.iter().enumerate() {
                    let hp = h.params.get(k);
                    let follow = |cx: &mut Ctx<'_>, want: &str| match hp {
                        Some(hp) if hp.ty == want => param_touch(cx, &h.name, &hp.name),
                        _ => Touch::All,
                    };
                    if let Some(r) = elem_root(cx, a) {
                        let t = follow(cx, elem);
                        handled.insert(r);
                        touch = std::mem::replace(&mut touch, Touch::All).merge(t);
                    } else if vec && is_name(a, q) {
                        let ty = f
                            .params
                            .iter()
                            .find(|p| p.name == q0)
                            .map(|p| p.ty.clone())
                            .unwrap_or_default();
                        let t = follow(cx, &ty);
                        handled.insert(a as *const Expr);
                        touch = std::mem::replace(&mut touch, Touch::All).merge(t);
                    } else if let Expr::FieldAccess(fa) = a {
                        // The pre-order walk propagates the callee summary up a chain of fields.
                        let mut base = &*fa.base;
                        while let Expr::FieldAccess(parent) = base {
                            base = &parent.base;
                        }
                        if elem_root(cx, base).is_none() {
                            continue;
                        }
                        let ty = fa.ty.clone().or_else(|| {
                            elem_root(cx, &fa.base).and_then(|_| field_ty(cx, &fa.field))
                        });
                        let t = match ty {
                            Some(ty) => follow(cx, &ty),
                            None => Touch::All,
                        };
                        field_set.insert(a as *const Expr, t);
                    }
                }
            }
            Expr::FieldAccess(fa)
                if eq_ops.contains(&ptr)
                    && matches!(field_ty(cx, &fa.field).as_deref(), Some("string" | "str"))
                    && elem_root(cx, &fa.base).is_some() =>
            {
                // EqOnly: no bound on this field is used, so it is not walked (no entry in the map)
                if let Some(r) = elem_root(cx, &fa.base) {
                    handled.insert(r);
                }
                touch = std::mem::replace(&mut touch, Touch::All).merge(Touch::none());
            }
            Expr::FieldAccess(fa) => {
                if let Some(r) = elem_root(cx, &fa.base) {
                    handled.insert(r);
                    // Keep a contracted field in full. Its siblings need only their
                    // validation walk on the direct typed binding path.
                    let t = if cx.direct && in_contract.contains(&r) {
                        len_ok.insert(r);
                        Touch::All
                    } else {
                        field_set.get(&ptr).cloned().unwrap_or(Touch::All)
                    };
                    let mut m = BTreeMap::new();
                    m.insert(fa.field.clone(), t);
                    touch = std::mem::replace(&mut touch, Touch::All).merge(Touch::Part(m));
                } else if let Expr::FieldAccess(parent) = &*fa.base {
                    // `root.inner.used` needs the inner record but not its unused siblings.
                    // Stop at opaque or recursive layouts. Any separate whole-record
                    // use merges All into the same path, including across branches.
                    if parent.ty.as_deref().is_some_and(|ty| {
                        matches!(user_root(cx, ty), Some((false, _)))
                            && matches!(cx.table.decl(ty), Some(TypeDecl::Struct(_)))
                    }) {
                        let child = field_set.remove(&ptr).unwrap_or(Touch::All);
                        field_set.insert(
                            &*fa.base as *const Expr,
                            Touch::Part(BTreeMap::from([(fa.field.clone(), child)])),
                        );
                    }
                }
            }
            _ => {}
        }
    }
    for &e in &nodes {
        let ptr = e as *const Expr;
        if !(is_name(e, q) || matches!(e, Expr::Move(v) if v.name == q || v.name == q0)) {
            continue;
        }
        if !handled.contains(&ptr) && !handed.contains(&ptr)
            || in_contract.contains(&ptr) && !len_ok.contains(&ptr)
        {
            return Touch::All;
        }
    }
    // contract expressions inside the body were walked above too; a non-`len` mention there was caught
    touch
}

/// GAPFIX-12 audit M1/M2: before proof-only code is erased (ghost lets, proved lemma calls) and before mono drops
/// `decreases`, mark every parameter that a contract, `decreases`, `cost`, loop invariant, assertion, ghost let or
/// lemma call mentions, directly or through a match binder over it. A marked parameter keeps its whole entry walk.
/// `len(q)` of a vector parameter itself is exempt: the outer O(1) length check always stays. A local that executed
/// code binds (let, assignment, map loop) needs no tracking: the scan below already counts every path executed code
/// reads to compute it (a let of a whole element or a rebinding reads everything); only a match binder can be used by
/// proof code alone while the scan sees the match as tag-only.
pub fn mark_proof_reads(prog: &mut Program) {
    let mut set = proof_read_set(prog);
    // LG7-8 (R-6f-12b): a read Vec<Vec<String>> parameter whose cells the unerased function (ghost code and lemma
    // calls included) may read other than through checked row-local reads keeps its entry walk after erasure
    for f in &prog.functions {
        for p in &f.params {
            if crate::llvmgen::host_nested_vec_param(p) == Some("string")
                && crate::llvmgen::nested_cell_reads(f, &p.name).is_none()
            {
                set.insert((f.name.clone(), p.name.clone()));
            }
        }
    }
    for f in prog.functions.iter_mut() {
        for p in f.params.iter_mut() {
            p.proof_read |= set.contains(&(f.name.clone(), p.name.clone()));
        }
    }
}

/// The (function, parameter) pairs `mark_proof_reads` marks, without changing the program (codegen also applies it,
/// so a caller that skipped `check::opaque_inline` keeps every walk a proof in the code it still holds needs).
pub(crate) fn proof_read_set(prog: &Program) -> HashSet<(String, String)> {
    let lemmas: HashSet<String> = prog
        .functions
        .iter()
        .filter(|f| f.lemma)
        .map(|f| f.name.clone())
        .collect();
    let mut out = HashSet::new();
    for f in &prog.functions {
        let mut vec_params: HashSet<String> = f
            .params
            .iter()
            .filter(|p| p.ty.starts_with("vec<"))
            .map(|p| p.name.clone())
            .collect();
        // PERF-14 S2: `len(A)` of an alias `let A = move q;` of a vector parameter is exempt like `len(q)`
        let mut aliases = Vec::new();
        walk_stmts(&f.body, &mut |n| {
            if let Node::Let(l) = n {
                if let Expr::Move(v) = &l.value {
                    if v.fields.is_empty() && vec_params.contains(&v.name) {
                        aliases.push(l.name.clone());
                    }
                }
            }
        });
        // audit B2: only an alias name bound once in the function (a same-named let / binder elsewhere is another value)
        let mut contracts = Vec::new();
        let mut matches = Vec::new();
        let mut bound: Vec<&str> = f.params.iter().map(|p| p.name.as_str()).collect();
        collect(&f.body, &mut contracts, &mut matches, &mut bound);
        let mut quant: Vec<String> = Vec::new();
        let mut all: Vec<&Expr> = Vec::new();
        st(&f.body, &mut all);
        for e in f.requires.iter().chain(&f.ensures) {
            ex(e, &mut all);
        }
        for e in &all {
            if let Expr::Quant(x) = e {
                quant.push(x.var.clone());
            }
        }
        aliases.retain(|a| {
            bound.iter().filter(|n| **n == a.as_str()).count() == 1 && !quant.contains(a)
        });
        vec_params.extend(aliases);
        let mut proof: Vec<&Expr> = f
            .requires
            .iter()
            .chain(&f.ensures)
            .chain(f.decreases.iter())
            .chain(f.cost.iter())
            .collect();
        let mut binds: Vec<(Vec<String>, &Expr)> = Vec::new();
        proof_parts(&f.body, &lemmas, &mut proof, &mut binds);
        let mut named: HashSet<String> = HashSet::new();
        for e in &proof {
            proof_names(e, &vec_params, &mut named);
        }
        for p in &f.params {
            let mut derived: HashSet<String> = HashSet::from([p.name.clone()]);
            loop {
                let before = derived.len();
                for (targets, src) in &binds {
                    let mut names = HashSet::new();
                    proof_names(src, &HashSet::new(), &mut names);
                    if names.iter().any(|n| derived.contains(n)) {
                        derived.extend(targets.iter().cloned());
                    }
                }
                if derived.len() == before {
                    break;
                }
            }
            if derived.iter().any(|n| named.contains(n)) {
                out.insert((f.name.clone(), p.name.clone()));
            }
        }
    }
    out
}

fn proof_parts<'a>(
    stmts: &'a [Stmt],
    lemmas: &HashSet<String>,
    proof: &mut Vec<&'a Expr>,
    binds: &mut Vec<(Vec<String>, &'a Expr)>,
) {
    for s in stmts {
        match s {
            Stmt::Let(l) => {
                if l.ghost {
                    proof.push(&l.value);
                } else if matches!(&l.value, Expr::Move(v) if v.fields.is_empty()) {
                    // PERF-14 S2: `let A = move q;` makes proof uses of A proof uses of q
                    binds.push((vec![l.name.clone()], &l.value));
                }
            }
            Stmt::Assert(a) => proof.push(&a.cond),
            Stmt::ExprStmt(x) => {
                if matches!(&x.expr, Expr::Call(c) if lemmas.contains(&c.name)) {
                    proof.push(&x.expr);
                }
            }
            Stmt::If(i) => {
                proof_parts(&i.then, lemmas, proof, binds);
                proof_parts(&i.els, lemmas, proof, binds);
            }
            Stmt::While(w) => {
                proof.extend(w.invariants.iter());
                proof.push(&w.decreases);
                proof_parts(&w.body, lemmas, proof, binds);
            }
            Stmt::ForMap(w) => {
                proof.extend(w.invariants.iter());
                proof_parts(&w.body, lemmas, proof, binds);
            }
            Stmt::Match(m) => {
                for arm in &m.arms {
                    binds.push((arm.binders.clone(), &m.scrutinee));
                    proof_parts(&arm.body, lemmas, proof, binds);
                }
                proof_parts(&m.els, lemmas, proof, binds);
            }
            _ => {}
        }
    }
}

/// The variable names `e` mentions, except a `len(v)` of a vector parameter in `exempt`.
fn proof_names(e: &Expr, exempt: &HashSet<String>, out: &mut HashSet<String>) {
    let mut nodes = Vec::new();
    ex(e, &mut nodes);
    let mut skip: HashSet<*const Expr> = HashSet::new();
    for n in &nodes {
        if let Expr::Call(c) = n {
            // `len(v)` of a vector parameter (its O(1) check always stays) and `is_some(x)` / `is_none(x)` (the tag
            // only, no buffer length) need no walk
            if c.args.len() == 1
                && (c.name == "len"
                    && matches!(&c.args[0], Expr::Var(v) if exempt.contains(&v.name))
                    || matches!(c.name.as_str(), "is_some" | "is_none")
                        && matches!(&c.args[0], Expr::Var(_)))
            {
                skip.insert(&c.args[0] as *const Expr);
            }
        }
    }
    for n in nodes {
        match n {
            Expr::Var(v) if !skip.contains(&(n as *const Expr)) => {
                out.insert(v.name.clone());
            }
            Expr::Move(v) => {
                out.insert(v.name.clone());
            }
            _ => {}
        }
    }
}

/// Every expression of `e` in pre-order (as `foreign_shim::walk_expr`, keeping the borrow).
fn ex<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
    out.push(e);
    match e {
        Expr::Move(_)
        | Expr::Spent(_)
        | Expr::IntLit(_)
        | Expr::BoolLit(_)
        | Expr::StrLit(_)
        | Expr::Var(_) => {}
        Expr::InoutArg(x) => ex(&x.expr, out),
        Expr::Unary(x) => ex(&x.operand, out),
        Expr::Binary(x) => {
            ex(&x.left, out);
            ex(&x.right, out);
        }
        Expr::Call(x) => x.args.iter().for_each(|a| ex(a, out)),
        Expr::Index(x) => {
            ex(&x.array, out);
            ex(&x.index, out);
        }
        Expr::Ctor(x) => {
            if let Some(a) = &x.arg {
                ex(a, out);
            }
        }
        Expr::Quant(x) => {
            ex(&x.lo, out);
            ex(&x.hi, out);
            ex(&x.body, out);
            x.triggers.iter().for_each(|t| ex(t, out));
        }
        Expr::StructLit(x) => x.fields.iter().for_each(|fi| ex(&fi.value, out)),
        Expr::EnumCtor(x) => x.args.iter().for_each(|a| ex(a, out)),
        Expr::FieldAccess(x) => ex(&x.base, out),
        Expr::IsVariant(x) => ex(&x.value, out),
        Expr::VariantField(x) => ex(&x.value, out),
    }
}

/// Every expression of `stmts` (as `foreign_shim::walk_stmts`, plus `else` blocks of unlowered matches).
fn st<'a>(stmts: &'a [Stmt], out: &mut Vec<&'a Expr>) {
    for s in stmts {
        match s {
            Stmt::Let(l) => ex(&l.value, out),
            Stmt::Assign(a) => ex(&a.value, out),
            Stmt::IndexAssign(a) => {
                ex(&a.index, out);
                ex(&a.value, out);
            }
            Stmt::If(i) => {
                ex(&i.cond, out);
                st(&i.then, out);
                st(&i.els, out);
            }
            Stmt::While(w) => {
                ex(&w.cond, out);
                w.invariants.iter().for_each(|e| ex(e, out));
                ex(&w.decreases, out);
                st(&w.body, out);
            }
            Stmt::ForMap(w) => {
                ex(&w.place, out);
                w.invariants.iter().for_each(|e| ex(e, out));
                st(&w.body, out);
            }
            Stmt::Break(_) | Stmt::Continue(_) => {}
            Stmt::Return(r) => {
                if let Some(v) = &r.value {
                    ex(v, out);
                }
            }
            Stmt::Assert(a) => ex(&a.cond, out),
            Stmt::Par(x) => x.calls.iter().for_each(|c| ex(c, out)),
            Stmt::ExprStmt(x) => ex(&x.expr, out),
            Stmt::FieldAssign(x) => ex(&x.value, out),
            Stmt::Match(m) => {
                ex(&m.scrutinee, out);
                for arm in &m.arms {
                    st(&arm.body, out);
                }
                st(&m.els, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Audit M4: records that double at each level (R30 has 2^30 paths) and functions that read both halves. Without
    /// the node cap the summaries are exponential; with it every over-cap sub-summary counts as read and the analysis is quick.
    /// (Entry types are only one record level deep today, so this shape is reached through the analysis directly.)
    #[test]
    fn doubling_records_hit_the_cap() {
        let n = 30;
        let mut src = String::from(
            "pub struct R0 { s: String, k: bool }\nfn g0(x: R0) -> bool { return x.k; }\n",
        );
        for i in 1..=n {
            src += &format!("pub struct R{i} {{ left: R{p}, right: R{p} }}\n", p = i - 1);
            src += &format!("fn g{i}(x: R{i}) -> bool {{ if g{p}(x.left) {{ return true; }} return g{p}(x.right); }}\n", p = i - 1);
        }
        src += &format!("pub fn top(x: R{n}) -> bool {{ return g{n}(x); }}\n");
        let prog = crate::parser::parse_source(&src).expect("parses");
        let table = crate::emit_common::make_type_table(&prog);
        let entries: HashSet<String> = HashSet::from(["top".to_string()]);
        let start = std::time::Instant::now();
        let touch = entry_touch(&prog, &entries, &table, &|_| false, false);
        assert!(
            start.elapsed() < std::time::Duration::from_secs(5),
            "took {:?}",
            start.elapsed()
        );
        // the doubled halves are over the cap, so each is read whole (full walk); never an exponential summary
        let t = touch
            .get(&("top".to_string(), "x".to_string()))
            .cloned()
            .unwrap_or(Touch::All);
        assert!(
            t.is_all()
                || t.field("left").is_some_and(Touch::is_all)
                    && t.field("right").is_some_and(Touch::is_all),
            "{t:?}"
        );
        // a small shape below the cap still gets a summary
        let small = crate::parser::parse_source(
            "pub struct R0 { s: String, k: bool }\npub fn top(x: R0) -> bool { return x.k; }\n",
        )
        .unwrap();
        let t2 = entry_touch(
            &small,
            &entries,
            &crate::emit_common::make_type_table(&small),
            &|_| false,
            false,
        );
        assert!(t2
            .get(&("top".to_string(), "x".to_string()))
            .is_some_and(|t| t.field("s").is_none()));
    }
}

#[cfg(test)]
mod gapfix21_tests {
    use super::*;

    #[test]
    fn nested_read_paths_union_across_calls_and_branches() {
        let src = "pub struct Inner { a: Vec<i64>, b: Vec<i64>, unused: Vec<i64> }
            pub struct Outer { item: Inner }
            fn read(r: Inner) -> i64 { return len(r.b); }
            pub fn top(x: Outer, choose: bool) -> i64 {
                if choose { return len(x.item.a); }
                return read(x.item);
            }";
        let mut prog = crate::parser::parse_source(src).unwrap();
        crate::check::check(&mut prog).unwrap();
        let table = crate::emit_common::make_type_table(&prog);
        let touch = entry_touch(
            &prog,
            &HashSet::from(["top".into()]),
            &table,
            &|_| false,
            false,
        );
        let item = touch[&("top".into(), "x".into())].field("item").unwrap();
        assert!(item.field("a").is_some() && item.field("b").is_some());
        assert!(item.field("unused").is_none());
    }

    /// GAPFIX-21: a match binder over an `Option<S>` field reads only the fields projected from it.
    #[test]
    fn option_binder_projection() {
        let src = "pub enum K { A, B }\npub struct Ap { id: String, kind: K }\npub struct It { key: String, ap: Option<Ap> }\n\
            fn hit(it: It) -> bool { match it.ap { Some(a) => { return a.kind == K::A; }, None => { return false; }, } }\n\
            pub fn top(xs: Vec<It>) -> bool { let mut i: usize = 0; while i < len(xs) invariant i <= len(xs) decreases len(xs) - i { if hit(vec_get::<It>(xs, i)) { return true; } i = i + 1; } return false; }\n";
        let mut prog = crate::parser::parse_source(src).expect("parses");
        crate::check::check(&mut prog).unwrap_or_else(|e| panic!("checks {e:?}"));
        let table = crate::emit_common::make_type_table(&prog);
        let touch = entry_touch(
            &prog,
            &HashSet::from(["top".to_string()]),
            &table,
            &|_| false,
            false,
        );
        let t = touch
            .get(&("top".to_string(), "xs".to_string()))
            .cloned()
            .unwrap_or(Touch::All);
        let ap = t.field("ap").cloned().unwrap_or(Touch::All);
        assert!(t.field("key").is_none(), "{t:?}");
        let p = ap.field(SOME).cloned().unwrap_or(Touch::All);
        assert!(
            !p.is_all() && p.field("id").is_none() && p.field("kind").is_some(),
            "{t:?}"
        );
    }
}

#[cfg(test)]
mod confirm_tests {
    use super::*;

    /// Confirm audit 3: 30 doubling levels over a bufferless `R0` are skipped before any summary is built.
    #[test]
    fn bufferless_doubling_records_are_skipped() {
        let n = 30;
        let mut src =
            String::from("pub struct R0 { k: bool }\nfn g0(x: R0) -> bool { return x.k; }\n");
        for i in 1..=n {
            src += &format!("pub struct R{i} {{ left: R{p}, right: R{p} }}\n", p = i - 1);
            src += &format!("fn g{i}(x: R{i}) -> bool {{ if g{p}(x.left) {{ return true; }} return g{p}(x.right); }}\n", p = i - 1);
        }
        src += &format!("pub fn top(x: R{n}) -> bool {{ return g{n}(x); }}\n");
        let prog = crate::parser::parse_source(&src).expect("parses");
        let table = crate::emit_common::make_type_table(&prog);
        assert!(!reaches_buffer(
            &table,
            &format!("R{n}"),
            &mut HashSet::new()
        ));
        let start = std::time::Instant::now();
        let touch = entry_touch(
            &prog,
            &HashSet::from(["top".to_string()]),
            &table,
            &|_| false,
            false,
        );
        assert!(
            start.elapsed() < std::time::Duration::from_secs(1),
            "took {:?}",
            start.elapsed()
        );
        assert!(touch.is_empty());
    }

    /// Confirm audit 1: the codegen API without `check::opaque_inline` (no marking by the caller) still keeps the walk
    /// of a field only `decreases` reads, on the mono path (a generic function forces specialisation, which drops
    /// `decreases`), with and without a generic function in the program.
    #[test]
    fn codegen_api_marks_proof_reads() {
        let body = "pub struct R { b: String, k: bool }\n\
            pub fn f(r: R, pad: Vec<i64>) -> i64 decreases 1099511627776 - len(r.b) { return 0; }\n";
        for extra in [
            "",
            "fn id<T>(x: T) -> T { return x; }\npub fn g(x: i64) -> i64 { return id::<i64>(x); }\n",
        ] {
            // the pruv-rust-dump pipeline (module loader + checker) minus `check::opaque_inline`
            let dir = std::env::temp_dir().join(format!(
                "pruv_elem_touch_{}_{}",
                std::process::id(),
                extra.len()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("root.pruv");
            std::fs::write(&path, format!("{body}{extra}")).unwrap();
            let loaded = crate::modules::load_program(&path).unwrap_or_else(|_| panic!("loads"));
            let _ = std::fs::remove_dir_all(&dir);
            let mut prog = loaded.prog;
            let mut g4 = loaded.g4;
            match g4.as_mut() {
                Some(g) => {
                    crate::check::check_explicit(&mut prog, g, &[])
                        .unwrap_or_else(|_| panic!("checks"));
                }
                None => {
                    crate::check::check(&mut prog).unwrap_or_else(|_| panic!("checks"));
                }
            }
            assert!(
                prog.functions
                    .iter()
                    .all(|f| f.params.iter().all(|p| !p.proof_read)),
                "not marked by the caller"
            );
            let (rs, _) = crate::codegen::gen_rust_ex_g4_with_entries(
                &prog,
                g4.as_ref(),
                true,
                false,
                0,
                "requires",
                &[],
                false,
            )
            .unwrap_or_else(|_| panic!("generates"));
            assert!(
                rs.contains("if (r.b.len() as u64) > (1u64 << 40)"),
                "walk kept ({})",
                if extra.is_empty() {
                    "no generic fn"
                } else {
                    "generic fn"
                }
            );
        }
    }
}
