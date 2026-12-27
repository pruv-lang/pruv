//! R-6d-14 deterministic trusted functions and R-6-2j recursive definitions: what a contract may apply
#![allow(clippy::result_large_err)] // Res, as the rest of the checker

use crate::ast::*;
use crate::check::{terr, x_names};
use crate::diagnostic::PruvError;
use std::collections::HashSet;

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

/// R-6d-14: only proof-only clauses (ensures, invariant, assert) apply a deterministic trusted fn. A requires can run
/// at run time, and a trusted contract must not rest on a trusted symbol. Expansions are already in place here.
pub(crate) fn check_positions(prog: &Program) -> Res<()> {
    let names: HashSet<&str> = prog
        .functions
        .iter()
        .filter(|f| f.deterministic())
        .map(|f| f.name.as_str())
        .collect();
    if names.is_empty() {
        return Ok(());
    }
    let reject = |e: &Expr, at: &str| -> Res<()> {
        let mut found: Option<(i64, i64, String)> = None;
        e.walk(&mut |node| {
            if let Expr::Call(c) = node {
                if found.is_none() && names.contains(c.name.as_str()) {
                    found = Some((c.line, c.col, c.name.clone()));
                }
            }
        });
        match found {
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
                reject(e, "a contract of a trusted rust fn")?;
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
