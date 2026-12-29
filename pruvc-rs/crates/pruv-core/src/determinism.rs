//! R-6d-14 deterministic trusted functions, R-6-2i allocating applications and R-6-2j recursive definitions:
//! what a contract may apply
#![allow(clippy::result_large_err)] // Res, as the rest of the checker

use crate::ast::*;
use crate::check::{terr, x_names, x_sym_sig};
use crate::diagnostic::PruvError;
use crate::foreign_shim::{walk_stmts, Node};
use crate::typeinfo::TypeTable;
use std::collections::{HashMap, HashSet};

type Res<T> = Result<T, PruvError>;

/// `bool` or an integer of at most 64 bits
pub(crate) fn x_scalar(key: &str) -> bool {
    key == "bool" || crate::intwidth::of(key).is_some_and(|w| !w.is_char() && w.bits <= 64)
}

/// A read-only value a contract application passes: a scalar, `str` or a scalar array
pub(crate) fn x_value(key: &str) -> bool {
    x_scalar(key)
        || matches!(
            key,
            "str" | "array" | "array_u8" | "array_u16" | "array_bool"
        )
}

/// R-6-2i: a verified function whose only effect is `alloc`; a contract application of it is a value, never a run
pub(crate) fn alloc_only(effects: &[String]) -> bool {
    !effects.is_empty() && effects.iter().all(|e| e == "alloc")
}

/// R-6-2h: a `ref str` or `ref [u8]` result of a function without effects. A contract applies such a function as
/// its symbol, the view's length and bytes as a function of the argument values.
pub(crate) fn x_view(f: &Function) -> bool {
    crate::row_view::plain(f) && f.effects.is_empty()
}

/// R-6-2h, R-6-2i: a function every contract applies as its symbol, whatever its body
pub(crate) fn x_always_sym(f: &Function) -> bool {
    alloc_only(&f.effects) || x_view(f)
}

/// R-6-2i: the result of an application: a scalar, a view (R-6-2h), or for an allocating function an owned text
pub(crate) fn x_result(f: &Function) -> bool {
    x_scalar(&f.ret)
        || x_view(f)
        || alloc_only(&f.effects) && matches!(f.ret.as_str(), "string" | "option<string>")
}

/// R-6-2i: an operation after which equal arguments need not give one result that satisfies `ensures`. An
/// application never runs, so its meaning needs one total function behind the body. `arr_push` assumes a
/// run-time stop, map and `par for` order are unspecified, a NaN payload and the sign of a zero minimum may
/// differ by site, and a constant operand lets the optimizer replace one `f64_pow` or `f64_ln` call only.
pub(crate) fn unrepeatable(f: &Function) -> Option<&'static str> {
    let mut found = None;
    walk_stmts(&f.body, &mut |node| {
        let what = match node {
            Node::ForMap(_) => Some("a map loop"),
            Node::Expr(Expr::Call(c)) => match c.name.as_str() {
                "arr_push" => Some("arr_push"),
                "f64_to_bits" => Some("f64_to_bits"),
                "f64_min" => Some("f64_min"),
                "f64_max" => Some("f64_max"),
                "f64_pow" => Some("f64_pow"),
                "f64_ln" => Some("f64_ln"),
                _ => None,
            },
            _ => None,
        };
        found = found.or(what);
    });
    found.or_else(|| has_par_for(&f.body).then_some("par for"))
}

/// R-6-2h: a verified function a contract may apply as its ensures-symbol
pub(crate) fn x_sym_body(f: &Function, tt: &TypeTable) -> bool {
    !f.opaque
        && !f.pred
        && !f.lemma
        && f.foreign.is_none()
        && !f.body.is_empty()
        && x_sym_sig(f, tt)
}

/// R-6-2i: the symbol of `n` stands for one function, so its whole proof (`reached`) must be repeatable
pub(crate) fn check_repeatable(
    prog: &Program,
    reached: impl Fn(&String) -> bool,
    n: &str,
    (line, col): (i64, i64),
) -> Res<()> {
    let first = prog
        .functions
        .iter()
        .filter(|f| reached(&f.name))
        .filter_map(|f| unrepeatable(f).map(|what| (f.name.as_str(), what)))
        .min();
    match first {
        Some((in_fn, what)) => Err(terr(
            line,
            col,
            "call_in_contract",
            format!("function {n} cannot be applied in a contract: {in_fn} uses {what}, so equal arguments need not give equal results"),
            "state the property with ensures of a function without that operation",
        )),
        None => Ok(()),
    }
}

/// `walk_stmts` reports the expressions of a `par for`, not the statement itself
fn has_par_for(body: &[Stmt]) -> bool {
    body.iter().any(|st| match st {
        Stmt::ParFor(_) => true,
        Stmt::If(s) => has_par_for(&s.then) || has_par_for(&s.els),
        Stmt::While(s) => has_par_for(&s.body),
        Stmt::ForMap(s) => has_par_for(&s.body),
        Stmt::Match(s) => s.arms.iter().any(|a| has_par_for(&a.body)) || has_par_for(&s.els),
        _ => false,
    })
}

/// R-6d-14: a deterministic trusted fn takes values and returns a value, so a contract can name its result
pub(crate) fn check_signature(f: &Function) -> Res<()> {
    let param = |p: &Param| p.mode_pos.is_none() && !p.take && x_value(&p.ty);
    if f.effects.iter().all(|e| e == "alloc")
        && f.params.iter().all(param)
        && !f.borrowed_result
        && (x_scalar(&f.ret) || f.ret == "string")
    {
        return Ok(());
    }
    Err(terr(
        f.line,
        f.col,
        "foreign_signature",
        format!("trusted deterministic rust fn {} must map values to a value", f.name),
        "take bool, integers, str, [i64], [u8], [u16] or [bool] (no inout or take), return bool, an integer or String, and declare no effect but alloc; otherwise drop `deterministic`",
    ))
}

/// R-6d-14, R-6-2h, R-6-2i: only proof-only clauses (ensures, invariant, assert) apply a deterministic trusted fn,
/// an allocating function or a function returning a view. A requires can run at run time, and a trusted contract
/// must not rest on a trusted symbol. Expansions are already in place here.
pub(crate) fn check_positions(prog: &Program) -> Res<()> {
    // name -> (a trusted fn, it returns a view)
    let names: HashMap<&str, (bool, bool)> = prog
        .functions
        .iter()
        .filter(|f| f.deterministic() || !f.trusted() && (alloc_only(&f.effects) || x_view(f)))
        .map(|f| (f.name.as_str(), (f.trusted(), x_view(f))))
        .collect();
    if names.is_empty() {
        return Ok(());
    }
    // A trusted ensures that reads a ghost field may apply a deterministic trusted fn
    let ghost = crate::check::ghost_fields::names(&prog.types);
    let check = |e: &Expr, at: &str, det: bool| -> Res<()> {
        let mut found: Option<(i64, i64, String)> = None;
        e.walk(&mut |node| {
            if let Expr::Call(c) = node {
                if found.is_none()
                    && (names.get(c.name.as_str())).is_some_and(|(trusted, _)| !det || !trusted)
                {
                    found = Some((c.line, c.col, c.name.clone()));
                }
            }
        });
        match found {
            Some((line, col, n)) if names[n.as_str()].1 => Err(terr(
                line,
                col,
                "call_in_contract",
                format!(
                    "function {} returns a view; it cannot be applied in {}",
                    n, at
                ),
                "apply it in an ensures, invariant or assert",
            )),
            Some((line, col, n)) if !names[n.as_str()].0 => Err(terr(
                line,
                col,
                "effect_in_contract",
                format!("function {} allocates; it cannot be applied in {}", n, at),
                "apply it in an ensures, invariant or assert",
            )),
            Some((line, col, n)) => Err(terr(
                line,
                col,
                "foreign_contract",
                format!("trusted rust fn {} cannot be applied in {}", n, at),
                "apply it in an ensures, invariant or assert of a Pruv function",
            )),
            None => Ok(()),
        }
    };
    let reject = |e: &Expr, at: &str| check(e, at, false);
    for f in &prog.functions {
        for r in &f.requires {
            reject(r, "a requires")?;
        }
        if let Some(d) = &f.decreases {
            reject(d, "a decreases clause")?;
        }
        // A cost clause takes no call at all (`type/call_in_contract` before this check)
        loop_measures(&f.body, &|d| reject(d, "a decreases clause"))?;
        if f.trusted() {
            for e in &f.ensures {
                let det = crate::check::ghost_fields::reads(e, &ghost);
                check(e, "a contract of a trusted rust fn", det)?;
            }
        }
        if let (true, Some(x)) = (f.opaque, &f.x_auto) {
            reject(x, "an opaque fn")?;
        }
    }
    for d in &prog.types {
        if let TypeDecl::Struct(st) = d {
            for inv in &st.invariants {
                reject(inv, "a struct invariant")?;
            }
        }
    }
    Ok(())
}

/// Every loop `decreases` in the statements, nested blocks included
fn loop_measures(body: &[Stmt], visit: &dyn Fn(&Expr) -> Res<()>) -> Res<()> {
    for st in body {
        match st {
            Stmt::If(s) => {
                loop_measures(&s.then, visit)?;
                loop_measures(&s.els, visit)?;
            }
            Stmt::While(s) => {
                visit(&s.decreases)?;
                loop_measures(&s.body, visit)?;
            }
            Stmt::ForMap(s) => loop_measures(&s.body, visit)?,
            Stmt::Match(s) => {
                for arm in &s.arms {
                    loop_measures(&arm.body, visit)?;
                }
                loop_measures(&s.els, visit)?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// R-6-2j: a self-application in an ensures may not take a quantifier's variable; its quantified fact would keep
/// producing new applications of the function.
pub(crate) fn check_self_binders(prog: &Program, applied: &HashSet<String>) -> Res<()> {
    fn find<'a>(e: &'a Expr, name: &str, binders: &mut Vec<&'a str>) -> Option<(i64, i64)> {
        match e {
            Expr::Quant(q) => {
                if let Some(at) = find(&q.lo, name, binders).or_else(|| find(&q.hi, name, binders))
                {
                    return Some(at);
                }
                binders.push(q.var.as_str());
                let found = find(&q.body, name, binders);
                binders.pop();
                found
            }
            Expr::Call(c) if c.name == name && !binders.is_empty() => {
                let mut names = HashSet::new();
                for a in &c.args {
                    x_names(a, &mut names);
                }
                if binders.iter().any(|b| names.contains(*b)) {
                    Some((c.line, c.col))
                } else {
                    c.args.iter().find_map(|a| find(a, name, binders))
                }
            }
            _ => crate::refine::kids(e)
                .into_iter()
                .find_map(|k| find(k, name, binders)),
        }
    }
    for f in prog.functions.iter().filter(|f| applied.contains(&f.name)) {
        for e in &f.ensures {
            if let Some((line, col)) = find(e, &f.name, &mut Vec::new()) {
                return Err(terr(
                    line,
                    col,
                    "call_in_contract",
                    format!(
                        "function {} cannot be applied to a quantifier's variable in its own ensures",
                        f.name
                    ),
                    "state the recursive step for one argument, or prove the quantified property in another function",
                ));
            }
        }
    }
    Ok(())
}
