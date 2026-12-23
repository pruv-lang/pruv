//! STAGE1 A: refinement annotation -> existing contract (sugar expansion). A line-by-line port of refine.py.
//!
//! `expand(prog)` runs once at the very start of Checker::run(). The checker normally fills in the types of synthesized nodes, and
//! verify/codegen/llvmgen consume them as they are. If there are no refinement annotations, nothing is changed.
//!
//! Integer bounds are a sign plus a normalized decimal string (Python has arbitrary-precision int). Comparison is done directly on the strings
//! with `cmp_dec`, so even literals of 20 or more digits give the same verdict and the same number spelling without relying on i128.

use crate::ast::*;
use crate::diagnostic::PruvError;
use std::cmp::Ordering;
use std::collections::HashSet;

type Res<T> = Result<T, PruvError>;

const I64_MIN: &str = "-9223372036854775808";
const I64_MAX: &str = "9223372036854775807";
const MAX_LEN: &str = "1099511627776"; // 2^40

// ---------- decimal string comparison ----------
fn cmp_mag(a: &str, b: &str) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

/// Comparison of normalized signed decimal strings (no leading zeros; "0" has no sign).
fn cmp_dec(a: &str, b: &str) -> Ordering {
    let (an, am) = match a.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, a),
    };
    let (bn, bm) = match b.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, b),
    };
    match (an, bn) {
        (false, true) => Ordering::Greater,
        (true, false) => Ordering::Less,
        (false, false) => cmp_mag(am, bm),
        (true, true) => cmp_mag(bm, am),
    }
}

fn in_i64(v: &str) -> bool {
    cmp_dec(v, I64_MIN) != Ordering::Less && cmp_dec(v, I64_MAX) != Ordering::Greater
}

fn terr(r: &Refinement, code: &str, msg: String, fix: &str) -> PruvError {
    PruvError::new("type", r.line, r.col, code, msg, fix)
}

fn validate(r: &Refinement, user: &HashSet<String>) -> Res<()> {
    // G6: a refinement on a collection type (the catalog spelling, unless the program declares a type of that name)
    if r.shape == "scalar"
        && matches!(r.base.as_str(), "Vec" | "HashMap" | "String")
        && !user.contains(&r.base)
    {
        return Err(terr(
            r,
            "foreign_owned_type",
            "a collection type cannot carry a refinement".to_string(),
            "remove the annotation and state the property with requires/ensures",
        ));
    }
    if r.shape == "scalar" && r.base != "i64" {
        return Err(terr(
            r,
            "refinement_base",
            format!(
                "a refinement `| L..=U` applies only to i64 or [i64], not to {}",
                r.base
            ),
            "remove the annotation and state the condition with requires/ensures/assert",
        ));
    }
    // G2: reject [bool | L..=U] (right after the scalar refinement_base)
    if r.shape == "array" && r.base == "bool" && r.lo.is_some() {
        return Err(terr(
            r,
            "refinement_base",
            "a refinement `| L..=U` does not apply to [bool]; only its length can be bounded"
                .to_string(),
            "remove `| L..=U`; keep `; <=N` if a length bound is needed",
        ));
    }
    // G3: an element range applies to concrete integer elements only, never to a type parameter or other element
    if r.shape == "array"
        && crate::intwidth::of(&r.base).is_none()
        && r.base != "bool"
        && r.lo.is_some()
    {
        return Err(terr(
            r,
            "refinement_base",
            format!(
                "a refinement `| L..=U` does not apply to [{}]; only its length can be bounded",
                r.base
            ),
            "remove `| L..=U`; keep `; <=N` if a length bound is needed",
        ));
    }
    for (what, v) in [("lower bound", &r.lo), ("upper bound", &r.hi)] {
        if let Some(v) = v {
            if !in_i64(v) {
                return Err(terr(
                    r,
                    "refinement_bounds",
                    format!("refinement {} {} is outside the i64 range", what, v),
                    "bounds must lie in -9223372036854775808..=9223372036854775807",
                ));
            }
        }
    }
    if let (Some(lo), Some(hi)) = (&r.lo, &r.hi) {
        if cmp_dec(lo, hi) == Ordering::Greater {
            return Err(terr(
                r,
                "refinement_bounds",
                format!(
                    "empty refinement range {}..={}: the lower bound exceeds the upper bound",
                    lo, hi
                ),
                "write the smaller bound first; both ends are included",
            ));
        }
    }
    if let Some(m) = &r.maxlen {
        if cmp_dec(m, "0") == Ordering::Less || cmp_dec(m, MAX_LEN) == Ordering::Greater {
            return Err(terr(
                r,
                "refinement_bounds",
                format!("refinement length bound {} is outside 0..=2^40", m),
                "the length bound `<=N` needs 0 <= N <= 1_099_511_627_776",
            ));
        }
    }
    if r.shape == "array" {
        if let (Some(lo), Some(hi), Some(width)) = (&r.lo, &r.hi, crate::intwidth::of(&r.base)) {
            if cmp_dec(lo, &width.min.to_string()) == Ordering::Less
                || cmp_dec(hi, &width.max.to_string()) == Ordering::Greater
            {
                return Err(terr(
                    r,
                    "refinement_bounds",
                    format!(
                        "element range {}..={} is outside the {} range {}..={}",
                        lo, hi, width.name, width.min, width.max
                    ),
                    &format!("use bounds within {}..={}", width.min, width.max),
                ));
            }
        }
    }
    Ok(())
}

// ---------- general AST helpers ----------
/// Materialize the direct children for callers that index or iterate over them.
pub(crate) fn kids(e: &Expr) -> Vec<&Expr> {
    e.children(ChildMode::All).collect()
}

/// Callees only, for analyses that build a call graph.
pub(crate) fn call_names(e: &Expr, out: &mut HashSet<String>) {
    e.walk(&mut |node| {
        if let Expr::Call(c) = node {
            out.insert(c.name.clone());
        }
    });
}

/// Refinement reserves moved names. Inference historically skips them.
#[derive(Clone, Copy)]
pub enum MoveNames {
    Include,
    Exclude,
}

pub(crate) fn expr_names(e: &Expr, out: &mut HashSet<String>) {
    collect_expr_names(e, out, MoveNames::Include);
}

fn collect_expr_names(e: &Expr, out: &mut HashSet<String>, moves: MoveNames) {
    e.walk(&mut |node| {
        let name = match node {
            Expr::Var(x) => &x.name,
            Expr::Call(x) => &x.name,
            Expr::Quant(x) => &x.var,
            Expr::Move(x) if matches!(moves, MoveNames::Include) => &x.name,
            _ => return,
        };
        out.insert(name.clone());
    });
}

pub(crate) fn stmt_names(stmts: &[Stmt], out: &mut HashSet<String>) {
    collect_stmt_names(stmts, out, MoveNames::Include);
}

fn collect_stmt_names(stmts: &[Stmt], out: &mut HashSet<String>, moves: MoveNames) {
    for st in stmts {
        match st {
            Stmt::Let(x) => {
                out.insert(x.name.clone());
                collect_expr_names(&x.value, out, moves);
            }
            Stmt::Assign(x) => {
                out.insert(x.name.clone());
                collect_expr_names(&x.value, out, moves);
            }
            Stmt::FieldAssign(x) => {
                out.insert(x.name.clone());
                collect_expr_names(&x.value, out, moves);
            }
            Stmt::IndexAssign(x) => {
                out.insert(x.name.clone());
                collect_expr_names(&x.index, out, moves);
                collect_expr_names(&x.value, out, moves);
            }
            Stmt::If(x) => {
                collect_expr_names(&x.cond, out, moves);
                collect_stmt_names(&x.then, out, moves);
                collect_stmt_names(&x.els, out, moves);
            }
            Stmt::While(x) => {
                collect_expr_names(&x.cond, out, moves);
                for i in &x.invariants {
                    collect_expr_names(i, out, moves);
                }
                collect_expr_names(&x.decreases, out, moves);
                collect_stmt_names(&x.body, out, moves);
            }
            Stmt::ForMap(x) => {
                out.insert(x.key.clone());
                out.insert(x.val.clone());
                collect_expr_names(&x.place, out, moves);
                for i in &x.invariants {
                    collect_expr_names(i, out, moves);
                }
                collect_stmt_names(&x.body, out, moves);
            }
            Stmt::Break(_) | Stmt::Continue(_) => {}
            Stmt::Return(x) => {
                if let Some(v) = &x.value {
                    collect_expr_names(v, out, moves);
                }
            }
            Stmt::Assert(x) => collect_expr_names(&x.cond, out, moves),
            Stmt::ParFor(x) => {
                if let Some(name) = x.slot_name() {
                    out.insert(name.to_string());
                }
                for c in x.exprs() {
                    collect_expr_names(c, out, moves);
                }
            }
            Stmt::Par(x) => {
                for c in &x.calls {
                    collect_expr_names(c, out, moves);
                }
            }
            Stmt::ExprStmt(x) => collect_expr_names(&x.expr, out, moves),
            Stmt::Match(x) => {
                collect_expr_names(&x.scrutinee, out, moves);
                for a in &x.arms {
                    for b in &a.binders {
                        out.insert(b.clone());
                    }
                    collect_stmt_names(&a.body, out, moves);
                }
            }
        }
    }
}

/// Names reserved when choosing a fresh quantifier binder.
pub fn fn_names(f: &Function, moves: MoveNames) -> HashSet<String> {
    let mut out: HashSet<String> = f.params.iter().map(|p| p.name.clone()).collect();
    for e in f
        .requires
        .iter()
        .chain(f.ensures.iter())
        .chain(f.cost.iter())
    {
        collect_expr_names(e, &mut out, moves);
    }
    collect_stmt_names(&f.body, &mut out, moves);
    out
}

/// The first name among k, k_1, k_2, ... that is not in names (deterministic)
pub fn pick_bound_name(names: &HashSet<String>) -> String {
    if !names.contains("k") {
        return "k".to_string();
    }
    let mut i = 1;
    while names.contains(&format!("k_{}", i)) {
        i += 1;
    }
    format!("k_{}", i)
}

/// Names of the whole-array inout operands throughout an expression.
fn inout_operands(e: &Expr, out: &mut HashSet<String>) {
    if let Expr::Call(c) = e {
        for a in &c.args {
            if let Expr::InoutArg(ia) = a {
                let mut place = ia.expr.as_ref();
                while let Expr::FieldAccess(f) = place {
                    place = &f.base;
                }
                if let Expr::Var(v) = place {
                    out.insert(v.name.clone());
                }
            }
        }
    }
    for child in kids(e) {
        inout_operands(child, out);
    }
}

/// refine.py `_stmt_inout` (G5): inout operands of the calls in the own expressions of one statement.
fn stmt_inout(st: &Stmt, out: &mut HashSet<String>) {
    match st {
        Stmt::Let(x) => inout_operands(&x.value, out),
        Stmt::Assign(x) => inout_operands(&x.value, out),
        Stmt::Return(x) => {
            if let Some(v) = &x.value {
                inout_operands(v, out);
            }
        }
        Stmt::ParFor(x) => {
            for c in x.exprs() {
                inout_operands(c, out);
            }
        }
        Stmt::Par(x) => {
            for c in &x.calls {
                inout_operands(c, out);
            }
        }
        Stmt::ExprStmt(x) => inout_operands(&x.expr, out),
        Stmt::If(x) => inout_operands(&x.cond, out),
        Stmt::Match(x) => inout_operands(&x.scrutinee, out),
        _ => {}
    }
}

fn place_root(place: &Expr) -> Option<&str> {
    match place {
        Expr::Var(v) => Some(&v.name),
        Expr::FieldAccess(f) => place_root(&f.base),
        Expr::Index(i) => place_root(&i.array),
        Expr::Call(c) if PlaceIf::matches(c) => place_root(&c.args[1]),
        _ => None,
    }
}

/// The names a statement list assigns (directly, by index, or as an inout operand), nested blocks included.
pub(crate) fn assigned_names(stmts: &[Stmt]) -> HashSet<String> {
    let mut out = HashSet::new();
    assigned(stmts, &mut out, &[]);
    out
}

fn assigned<'a>(stmts: &'a [Stmt], out: &mut HashSet<String>, aliases: &[(&'a str, &'a str)]) {
    let mut aliases = aliases.to_vec();
    for st in stmts {
        let mut writes = HashSet::new();
        stmt_inout(st, &mut writes);
        match st {
            Stmt::Assign(x) => {
                writes.insert(x.name.clone());
            }
            Stmt::ParFor(x) => {
                if let Some(name) = x.slot_name() {
                    writes.insert(name.to_string());
                }
            }
            Stmt::IndexAssign(x) => {
                writes.insert(x.name.clone());
            }
            _ => {}
        }
        out.extend(writes.into_iter().map(|name| {
            aliases
                .iter()
                .rev()
                .find(|(alias, _)| *alias == name)
                .map_or(name, |(_, root)| root.to_string())
        }));
        match st {
            Stmt::Let(l) => {
                if let Expr::InoutArg(arg) = &l.value {
                    if let Some(root) = place_root(&arg.expr) {
                        aliases.push((&l.name, root));
                    }
                }
            }
            Stmt::If(x) => {
                assigned(&x.then, out, &aliases);
                assigned(&x.els, out, &aliases);
            }
            Stmt::While(x) => assigned(&x.body, out, &aliases),
            Stmt::ForMap(x) => assigned(&x.body, out, &aliases),
            Stmt::Match(x) => {
                for a in &x.arms {
                    assigned(&a.body, out, &aliases);
                }
            }
            _ => {}
        }
    }
}

// ---------- building conditions (every node takes the annotation's position) ----------
struct At {
    line: i64,
    col: i64,
}

impl At {
    fn new(r: &Refinement) -> At {
        At {
            line: r.line,
            col: r.col,
        }
    }
    fn lit(&self, v: &str) -> Expr {
        Expr::IntLit(IntLit {
            line: self.line,
            col: self.col,
            value: v.to_string(),
            ty: None,
            kind: Default::default(),
        })
    }
    fn var(&self, n: &str) -> Expr {
        Expr::Var(Var {
            line: self.line,
            col: self.col,
            name: n.to_string(),
            ty: None,
        })
    }
    fn bin(&self, op: &str, l: Expr, r: Expr) -> Expr {
        Expr::Binary(Binary {
            line: self.line,
            col: self.col,
            op: op.to_string(),
            left: Box::new(l),
            right: Box::new(r),
            ty: None,
        })
    }
    fn length(&self, n: &str) -> Expr {
        Expr::Call(Call {
            line: self.line,
            col: self.col,
            name: "len".to_string(),
            args: vec![self.var(n)],
            ty: None,
            targs: None,
            inst: None,
            old: None,
            opaque_c: false,
            ens_c: false,
        })
    }
    /// L <= v && v <= U (v is a function that builds a fresh i64 expression each time)
    fn within(&self, v: &dyn Fn() -> Expr, r: &Refinement) -> Expr {
        let lo = r.lo.as_deref().unwrap_or("0");
        let hi = r.hi.as_deref().unwrap_or("0");
        let a = self.bin("<=", self.lit(lo), v());
        let b = self.bin("<=", v(), self.lit(hi));
        self.bin("&&", a, b)
    }
}

/// The conditions [(label, expr)] of refinement r for the variable `name` (may be `result`)
fn parts(r: &Refinement, name: &str, kname: &str) -> Vec<(&'static str, Expr)> {
    let at = At::new(r);
    if r.shape == "scalar" {
        return vec![("value range", at.within(&|| at.var(name), r))];
    }
    let mut out = Vec::new();
    if let Some(m) = &r.maxlen {
        out.push(("length bound", at.bin("<=", at.length(name), at.lit(m))));
    }
    if r.lo.is_some() {
        let body = at.within(
            &|| {
                Expr::Index(Index {
                    line: at.line,
                    col: at.col,
                    array: Box::new(at.var(name)),
                    index: Box::new(at.var(kname)),
                    ty: None,
                })
            },
            r,
        );
        out.push((
            "element range",
            Expr::Quant(Quant {
                line: at.line,
                col: at.col,
                kind: "forall".to_string(),
                var: kname.to_string(),
                lo: Box::new(at.lit("0")),
                hi: Box::new(at.length(name)),
                body: Box::new(body),
                ty: None,
                triggers: Vec::new(),
            }),
        ));
    }
    out
}

fn synth_assert(r: &Refinement, expr: Expr, code: &str, what: String) -> Stmt {
    Stmt::Assert(Assert {
        line: r.line,
        col: r.col,
        cond: expr,
        origin_code: Some(code.to_string()),
        origin_what: Some(what),
        reveal: None,
        reveal_scope: None,
    })
}

/// A scope that preserves declaration order (Python dict). Re-inserting the same name keeps its position and only replaces the value.
type Scope = Vec<(String, Refinement)>;

fn store_refinement(scope: &Scope, name: &str, line: i64) -> Option<(String, String, String)> {
    let r = scope_get(scope, name).filter(|r| r.shape == "array")?;
    Some((
        r.lo.clone()?,
        r.hi.clone()?,
        format!(
            "the element range of local {name} after the store on line {}",
            crate::diagnostic::plain_line(line)
        ),
    ))
}

fn scope_get<'a>(s: &'a Scope, n: &str) -> Option<&'a Refinement> {
    s.iter().find(|(k, _)| k == n).map(|(_, r)| r)
}

fn scope_set(s: &mut Scope, n: &str, r: Refinement) {
    match s.iter_mut().find(|(k, _)| k == n) {
        Some(slot) => slot.1 = r,
        None => s.push((n.to_string(), r)),
    }
}

fn place_refinement(place: &Expr, scope: &Scope) -> Option<Refinement> {
    match place {
        Expr::Var(v) => scope_get(scope, &v.name).cloned(),
        // Both arms have the same root and type.
        Expr::Call(c) if PlaceIf::matches(c) => place_refinement(&c.args[1], scope),
        Expr::Index(i) => {
            let mut r = place_refinement(&i.array, scope)?;
            if r.shape != "array" || r.base != "i64" || r.lo.is_none() {
                return None;
            }
            r.shape = "scalar".into();
            r.maxlen = None;
            Some(r)
        }
        _ => None,
    }
}

fn intersect_refinements(r: &Refinement, inherited: Option<&Refinement>) -> Refinement {
    let Some(inherited) = inherited.filter(|other| other.shape == r.shape && other.base == r.base)
    else {
        return r.clone();
    };
    let bound = |own: &Option<String>, root: &Option<String>, prefer: Ordering| match (own, root) {
        (Some(a), Some(b)) if cmp_dec(a, b) == prefer => Some(a.clone()),
        (_, Some(b)) => Some(b.clone()),
        _ => own.clone(),
    };
    Refinement {
        lo: bound(&r.lo, &inherited.lo, Ordering::Greater),
        hi: bound(&r.hi, &inherited.hi, Ordering::Less),
        maxlen: bound(&r.maxlen, &inherited.maxlen, Ordering::Less),
        ..r.clone()
    }
}

struct Expander {
    k: String,
}

impl Expander {
    /// refine.py `_Expander.annotate` (G5): an inout argument naming a refined local carries the synthesized assertions of
    /// that local's refinement (`post_refine`); verify proves them right after the call transition.
    fn annotate(&self, e: &mut Expr, scope: &Scope) {
        // Calls handle their inout arguments below. Quantifiers and variant tests are opaque here.
        if matches!(
            e,
            Expr::Unary(_)
                | Expr::Binary(_)
                | Expr::Index(_)
                | Expr::Ctor(_)
                | Expr::StructLit(_)
                | Expr::EnumCtor(_)
                | Expr::FieldAccess(_)
        ) {
            for child in e.children_mut(ChildMode::All) {
                self.annotate(child, scope);
            }
        }
        if let Expr::Call(c) = e {
            let call_line = c.line;
            let is_replace = c.name == "replace";
            for a in c.args.iter_mut() {
                if let Expr::InoutArg(ia) = a {
                    // `replace(inout v[i], x)` on a refined element array proves the stored element's range,
                    // as `v[i] = x` does (refinement_assign). A swap only permutes elements and needs no check.
                    if let Expr::Index(ix) = &*ia.expr {
                        if let (true, Expr::Var(root)) = (is_replace, &*ix.array) {
                            if let Some(r) = scope_get(scope, &root.name) {
                                if r.shape == "array" && r.lo.is_some() {
                                    let at = At::new(r);
                                    let cond = at.within(
                                        &|| {
                                            Expr::Index(Index {
                                                line: at.line,
                                                col: at.col,
                                                array: Box::new(at.var(&root.name)),
                                                index: ix.index.clone(),
                                                ty: None,
                                            })
                                        },
                                        r,
                                    );
                                    let what = format!(
                                        "the element range of local {} after the replace on line {}",
                                        root.name,
                                        crate::diagnostic::plain_line(call_line)
                                    );
                                    ia.post_refine = vec![Assert {
                                        line: r.line,
                                        col: r.col,
                                        cond,
                                        origin_code: Some("refinement_assign".to_string()),
                                        origin_what: Some(what),
                                        reveal: None,
                                        reveal_scope: None,
                                    }];
                                }
                            }
                        }
                        continue;
                    }
                    let name: Option<String> = match &*ia.expr {
                        Expr::Var(v) => Some(v.name.clone()),
                        _ => None,
                    };
                    if let Some(name) = name {
                        if let Some(r) = scope_get(scope, &name) {
                            if c.name == "pruv_slice_fill" {
                                if let (Some(lo), Some(hi)) = (&r.lo, &r.hi) {
                                    ia.fill_range = Some((
                                        lo.parse().expect("validated lower bound"),
                                        hi.parse().expect("validated upper bound"),
                                    ));
                                }
                            }
                            let mut posts: Vec<Assert> = Vec::new();
                            for (label, ex) in parts(r, &name, &self.k) {
                                let what = format!(
                                    "the {} of local {} after the call on line {}",
                                    label,
                                    name,
                                    crate::diagnostic::plain_line(call_line)
                                );
                                posts.push(Assert {
                                    line: r.line,
                                    col: r.col,
                                    cond: ex,
                                    origin_code: Some("refinement_assign".to_string()),
                                    origin_what: Some(what),
                                    reveal: None,
                                    reveal_scope: None,
                                });
                            }
                            ia.post_refine = posts;
                        }
                    }
                } else {
                    self.annotate(a, scope);
                }
            }
        }
    }

    // Insert assertions and loop facts in the scope active at each statement.
    fn block(&self, stmts: Vec<Stmt>, scope: &mut Scope) -> Vec<Stmt> {
        let mut out: Vec<Stmt> = Vec::with_capacity(stmts.len());
        for mut st in stmts {
            let mut after: Vec<Stmt> = Vec::new();
            // G5: annotate the inout arguments of the statement's value expression (before the scope update below)
            match &mut st {
                Stmt::Let(l) => match &mut l.value {
                    Expr::InoutArg(arg) => self.annotate(&mut arg.expr, scope),
                    value => self.annotate(value, scope),
                },
                Stmt::Assign(a) => self.annotate(&mut a.value, scope),
                Stmt::Return(r) => {
                    if let Some(v) = r.value.as_mut() {
                        self.annotate(v, scope);
                    }
                }
                Stmt::ParFor(x) => {
                    for c in x.exprs_mut() {
                        self.annotate(c, scope);
                    }
                }
                Stmt::Par(x) => {
                    for c in &mut x.calls {
                        self.annotate(c, scope);
                    }
                }
                Stmt::ExprStmt(x) => self.annotate(&mut x.expr, scope),
                Stmt::If(x) => self.annotate(&mut x.cond, scope),
                Stmt::Match(x) => self.annotate(&mut x.scrutinee, scope),
                _ => {}
            }
            match &mut st {
                Stmt::Let(l) => {
                    if let Expr::InoutArg(arg) = &l.value {
                        if let Some(r) = place_refinement(&arg.expr, scope) {
                            scope_set(scope, &l.name, r);
                        }
                    }
                    if let Some(r) = &l.refine {
                        let both = intersect_refinements(r, scope_get(scope, &l.name));
                        scope_set(scope, &l.name, both);
                        for (label, e) in parts(r, &l.name, &self.k) {
                            let what = format!(
                                "the {} of local {} at its declaration (line {})",
                                label,
                                l.name,
                                crate::diagnostic::plain_line(l.line)
                            );
                            after.push(synth_assert(r, e, "refinement_init", what));
                        }
                    }
                }
                Stmt::Assign(a) => {
                    if let Some(r) = scope_get(scope, &a.name) {
                        for (label, e) in parts(r, &a.name, &self.k) {
                            let what = format!(
                                "the {} of local {} after the assignment on line {}",
                                label,
                                a.name,
                                crate::diagnostic::plain_line(a.line)
                            );
                            after.push(synth_assert(r, e, "refinement_assign", what));
                        }
                    }
                }
                Stmt::IndexAssign(a) => a.elem_refine = store_refinement(scope, &a.name, a.line),
                Stmt::ParFor(p) => {
                    p.elem_refine = p
                        .slot_name()
                        .and_then(|n| store_refinement(scope, n, p.line));
                }
                Stmt::If(i) => {
                    let then = std::mem::take(&mut i.then);
                    i.then = self.block(then, &mut scope.clone());
                    let els = std::mem::take(&mut i.els);
                    i.els = self.block(els, &mut scope.clone());
                }
                Stmt::While(w) => self.loop_body(&mut w.invariants, &mut w.body, scope),
                Stmt::ForMap(w) => self.loop_body(&mut w.invariants, &mut w.body, scope),
                Stmt::Match(m) => {
                    for a in m.arms.iter_mut() {
                        let body = std::mem::take(&mut a.body);
                        a.body = self.block(body, &mut scope.clone());
                    }
                }
                _ => {}
            }
            out.push(st);
            out.extend(after);
        }
        out
    }

    fn loop_body(&self, invariants: &mut Vec<Expr>, body: &mut Vec<Stmt>, scope: &Scope) {
        let mut changed = HashSet::new();
        assigned(body, &mut changed, &[]);
        let mut pre = Vec::new();
        for (name, r) in scope {
            // In declaration order, only those alive at the loop head
            if changed.contains(name) {
                pre.extend(parts(r, name, &self.k).into_iter().map(|(_, e)| e));
            }
        }
        if !pre.is_empty() {
            pre.append(invariants);
            *invariants = pre;
        }
        *body = self.block(std::mem::take(body), &mut scope.clone());
    }

    fn run(&self, f: &mut Function) {
        let mut pre: Vec<Expr> = Vec::new();
        for p in &f.params {
            if let Some(r) = &p.refine {
                pre.extend(parts(r, &p.name, &self.k).into_iter().map(|(_, e)| e));
            }
        }
        if !pre.is_empty() {
            let old = std::mem::take(&mut f.requires);
            pre.extend(old);
            f.requires = pre;
        }
        if let Some(r) = &f.ret_refine {
            let mut ens: Vec<Expr> = parts(r, "result", &self.k)
                .into_iter()
                .map(|(_, e)| e)
                .collect();
            let old = std::mem::take(&mut f.ensures);
            ens.extend(old);
            f.ensures = ens;
        }
        let body = std::mem::take(&mut f.body);
        f.body = self.block(body, &mut Vec::new());
    }
}

fn validate_block(stmts: &[Stmt], user: &HashSet<String>) -> Res<()> {
    for st in stmts {
        match st {
            Stmt::Let(l) => {
                if let Some(r) = &l.refine {
                    validate(r, user)?;
                }
            }
            Stmt::If(i) => {
                validate_block(&i.then, user)?;
                validate_block(&i.els, user)?;
            }
            Stmt::While(w) => validate_block(&w.body, user)?,
            Stmt::ForMap(w) => validate_block(&w.body, user)?,
            Stmt::Match(m) => {
                for a in &m.arms {
                    validate_block(&a.body, user)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn any_let_refine(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|st| match st {
        Stmt::Let(l) => l.refine.is_some(),
        Stmt::If(i) => any_let_refine(&i.then) || any_let_refine(&i.els),
        Stmt::While(w) => any_let_refine(&w.body),
        Stmt::ForMap(w) => any_let_refine(&w.body),
        Stmt::Match(m) => m.arms.iter().any(|a| any_let_refine(&a.body)),
        _ => false,
    })
}

pub fn has_refinements(prog: &Program) -> bool {
    prog.functions.iter().any(|f| {
        f.ret_refine.is_some()
            || f.params.iter().any(|p| p.refine.is_some())
            || any_let_refine(&f.body)
    })
}

/// Validates all annotations, then expands them. If there are no annotations, does nothing.
/// Expands only once per Program: does nothing if the `prog.refined` marker (Python `_refined`) is already set.
pub fn expand(prog: &mut Program) -> Res<()> {
    if prog.refined {
        return Ok(());
    }
    prog.refined = true;
    if !has_refinements(prog) {
        return Ok(());
    }
    let user: HashSet<String> = prog.types.iter().map(|d| d.name().to_string()).collect();
    for f in &prog.functions {
        for p in &f.params {
            if let Some(r) = &p.refine {
                validate(r, &user)?;
            }
        }
        if let Some(r) = &f.ret_refine {
            validate(r, &user)?;
        }
        validate_block(&f.body, &user)?;
    }
    for f in prog.functions.iter_mut() {
        let ex = Expander {
            k: pick_bound_name(&fn_names(f, MoveNames::Include)),
        };
        ex.run(f);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dec_compare() {
        assert_eq!(cmp_dec("0", "0"), Ordering::Equal);
        assert_eq!(cmp_dec("-1", "0"), Ordering::Less);
        assert_eq!(cmp_dec("-10", "-9"), Ordering::Less);
        assert_eq!(cmp_dec("100", "99"), Ordering::Greater);
        assert!(in_i64("9223372036854775807"));
        assert!(!in_i64("9223372036854775808"));
        assert!(in_i64("-9223372036854775808"));
        assert!(!in_i64("-9223372036854775809"));
        assert!(!in_i64("123456789012345678901234567890"));
    }

    #[test]
    fn reserved_names() {
        // Parse without checking so that a move is the only mention of k.
        let prog = crate::parse(
            "fn f() -> i64 requires forall i in lo..hi trigger t(i): p(i) { return g(move k, inout a); }",
        ).unwrap();
        let f = &prog.functions[0];
        let Expr::Quant(q) = &f.requires[0] else {
            panic!()
        };
        assert_eq!(
            kids(&f.requires[0]),
            [&*q.lo, &*q.hi, &*q.body, &q.triggers[0]]
        );
        let Stmt::Return(ret) = &f.body[0] else {
            panic!()
        };
        let Expr::Call(call) = ret.value.as_ref().unwrap() else {
            panic!()
        };
        for (mode, quant, inout) in [
            (ChildMode::All, 4, 1),
            (ChildMode::SkipInout, 4, 0),
            (ChildMode::SkipTriggers, 3, 1),
            (ChildMode::SkipInoutAndTriggers, 3, 0),
        ] {
            assert_eq!(f.requires[0].children(mode).count(), quant);
            assert_eq!(call.args[1].children(mode).count(), inout);
        }
        let mut names = fn_names(f, MoveNames::Exclude);
        assert_eq!(
            names,
            HashSet::from(["i", "lo", "hi", "t", "p", "g", "a"].map(String::from))
        );
        names.insert("k".into());
        assert_eq!(fn_names(f, MoveNames::Include), names);
    }

    #[test]
    fn collectors_distinguish_calls_binders_and_moves() {
        let prog = crate::parse(
            "fn f(p: i64) -> i64 {
                match src {
                    Some(b) => { return g(h(x), move z, inout a); }
                    None => { return y; }
                }
            }",
        )
        .unwrap();
        let f = &prog.functions[0];
        let Stmt::Match(m) = &f.body[0] else { panic!() };
        let Stmt::Return(r) = &m.arms[0].body[0] else {
            panic!()
        };
        let e = r.value.as_ref().unwrap();
        let set = |xs: &[&str]| -> HashSet<String> { xs.iter().map(|s| (*s).to_owned()).collect() };
        let mut names = HashSet::new();
        call_names(e, &mut names);
        assert_eq!(names, set(&["g", "h"]));
        names.clear();
        expr_names(e, &mut names);
        assert_eq!(names, set(&["g", "h", "x", "z", "a"]));
        names.clear();
        stmt_names(&f.body, &mut names);
        assert_eq!(names, set(&["src", "b", "g", "h", "x", "z", "a", "y"]));
        assert_eq!(assigned_names(&f.body), set(&["a"]));
        names.insert("p".into());
        assert_eq!(fn_names(f, MoveNames::Include), names);
        names.remove("z");
        assert_eq!(fn_names(f, MoveNames::Exclude), names);
    }

    #[test]
    fn bound_name() {
        let mut s: HashSet<String> = HashSet::new();
        assert_eq!(pick_bound_name(&s), "k");
        s.insert("k".to_string());
        assert_eq!(pick_bound_name(&s), "k_1");
        s.insert("k_1".to_string());
        assert_eq!(pick_bound_name(&s), "k_2");
    }
}
