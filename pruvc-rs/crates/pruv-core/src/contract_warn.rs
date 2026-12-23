//! Contract warnings (SPEC.md section 8, R-8-4): a `requires` or `ensures` clause that holds for every value of the
//! declared parameter and result types says nothing, though a human reading the contract may think it does.
//!
//! The check reads the parsed program before the checker: it never changes acceptance, rejection or generated code,
//! and the driver prints its lines only after a successful compile. Only clause shapes whose truth follows from the
//! syntax and the declared scalar types are reported:
//! - the literal `true`;
//! - a comparison of a scalar integer or `bool` parameter (or `result`) with itself (`x == x`, `x <= x`, `x >= x`);
//! - a comparison of a scalar integer parameter (or `result`) with an integer literal that every value of its declared
//!   type satisfies (`n >= 0` for `n: u64`, `b <= 255` for `b: u8`).
//!
//! Not reported: `ensures true` of a `trusted rust fn` (the declaration needs one `ensures`), the contracts of trait
//! methods, their impls and synthetic trait functions (`requires true` there limits the impls, R-6z-3), and a single
//! conjunct of an `&&` chain (`0 <= lo && lo <= hi` reads a range).

use crate::ast::{Expr, Function, Program};
use crate::diagnostic::PruvError;
use crate::intwidth;

/// The warnings of every function of `prog`, in function and clause order.
pub fn contract_warnings(prog: &Program) -> Vec<PruvError> {
    let mut out = Vec::new();
    for f in prog.functions.iter().filter(|f| !trait_bound(prog, f)) {
        for (clause, list) in [("requires", &f.requires), ("ensures", &f.ensures)] {
            for e in list
                .iter()
                .filter(|e| always_true(f, e, clause == "ensures"))
            {
                out.push(PruvError::new(
                    "warning",
                    e.line(),
                    e.col(),
                    &format!("{clause}_always_true"),
                    format!(
                        "this {clause} of {} holds for every value of the declared types and states nothing",
                        f.name
                    ),
                    format!("state the intended condition or remove the {clause} clause"),
                ));
            }
        }
    }
    out
}

/// A function whose contract belongs to a trait: a trait's synthetic proof function or call stub, or an impl
/// method of a trait. There `requires true` is a real statement (the impl may weaken the trait's `requires`, R-6z-3).
fn trait_bound(prog: &Program, f: &Function) -> bool {
    let name = f.name.rsplit("::").next().unwrap_or(&f.name);
    crate::traits::is_synthetic(name)
        || crate::traits::stub_parts(name).is_some()
        || prog.traits.impls.iter().any(|(tr, ty, _, _)| {
            name.strip_prefix(ty.as_str())
                .and_then(|m| m.strip_prefix("__"))
                .is_some_and(|m| prog.traits.method(tr, m).is_some())
        })
}

/// The declared type of `name` in a clause of `f`: a parameter, or `result` in an `ensures`.
fn declared<'a>(f: &'a Function, name: &str, ensures: bool) -> Option<&'a str> {
    if ensures && name == "result" {
        return Some(f.ret.as_str());
    }
    f.params
        .iter()
        .find(|p| p.name == name)
        .map(|p| p.ty.as_str())
}

/// An integer literal, possibly negated. A named constant (`LitKind::Const`) is not one: its value can be retuned.
fn int_literal(e: &Expr) -> Option<i128> {
    match e {
        Expr::IntLit(n) if !matches!(n.kind, crate::ast::LitKind::Const(_)) => n.value.parse().ok(),
        Expr::Unary(u) if u.op == "-" => int_literal(&u.operand).map(|v| -v),
        _ => None,
    }
}

fn always_true(f: &Function, e: &Expr, ensures: bool) -> bool {
    match e {
        // A `trusted rust fn` needs one `ensures`; `ensures true` there is the written form of "no claim" (R-6d).
        Expr::BoolLit(b) => b.value && !(ensures && f.foreign.is_some()),
        Expr::Binary(b) if matches!(b.op.as_str(), "==" | "!=" | "<" | "<=" | ">" | ">=") => {
            if let (Expr::Var(l), Expr::Var(r)) = (&*b.left, &*b.right) {
                return l.name == r.name
                    && matches!(b.op.as_str(), "==" | "<=" | ">=")
                    && declared(f, &l.name, ensures)
                        .is_some_and(|t| t == "bool" || intwidth::of(t).is_some());
            }
            // `v op k`, or `k op v` turned around
            let (v, k, op) = match (&*b.left, &*b.right) {
                (Expr::Var(v), k) => (v, k, b.op.as_str()),
                (k, Expr::Var(v)) => (
                    v,
                    k,
                    match b.op.as_str() {
                        "<" => ">",
                        "<=" => ">=",
                        ">" => "<",
                        ">=" => "<=",
                        op => op,
                    },
                ),
                _ => return false,
            };
            let (Some(k), Some(w)) = (
                int_literal(k),
                declared(f, &v.name, ensures).and_then(intwidth::of),
            ) else {
                return false;
            };
            match op {
                ">=" => w.min >= k,
                ">" => w.min > k,
                "<=" => w.max <= k,
                "<" => w.max < k,
                "!=" => k < w.min || k > w.max,
                _ => false,
            }
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    fn codes(src: &str) -> Vec<(String, i64)> {
        let p = crate::parse(src).unwrap();
        super::contract_warnings(&p)
            .into_iter()
            .map(|w| (w.code, w.line))
            .collect()
    }

    #[test]
    fn requires_always_true_warns() {
        let src = "fn f(n: u64, b: u8, x: i64) -> i64\n  requires true\n  requires n >= 0\n  requires 255 >= b\n  requires x == x\n{ return 0; }";
        let want: Vec<(String, i64)> = (2..=5)
            .map(|l| ("requires_always_true".to_string(), l))
            .collect();
        assert_eq!(codes(src), want);
    }

    #[test]
    fn requires_always_true_quiet() {
        // signed lower bound, a bound inside the range, a conjunct of a range chain, f64 self-comparison (NaN),
        // a trait method and its impl, a named constant whose value happens to be the type's minimum
        let src = "fn f(x: i64, b: u8, lo: usize, hi: usize, y: f64) -> i64\n  requires x >= 0\n  requires b < 255\n  requires 0 <= lo && lo <= hi\n  requires y == y\n{ return 0; }\ntrait Pos { fn val(self) -> i64 requires true; }\nstruct Key { k: i64 }\nimpl Pos for Key { fn val(self) -> i64 requires true { return self.k; } }\nconst MIN_LEN: u64 = 0;\nfn g(n: u64) -> u64 requires n >= MIN_LEN { return n; }";
        assert_eq!(codes(src), vec![]);
    }

    #[test]
    fn ensures_always_true_warns() {
        let src = "fn f(n: usize) -> u64\n  ensures true\n  ensures 0 <= result\n  ensures result == result\n  ensures n > -1\n{ return 0; }";
        let want: Vec<(String, i64)> = (2..=5)
            .map(|l| ("ensures_always_true".to_string(), l))
            .collect();
        assert_eq!(codes(src), want);
    }

    #[test]
    fn ensures_always_true_quiet() {
        // a trusted declaration's required `ensures true`, a signed result, a claim relating result to a parameter
        let src = "trusted rust fn t(x: i64) -> i64 ensures true = \"::std::convert::identity\";\nfn f(n: u64) -> i64\n  ensures result >= 0\n  ensures result == result + 0\n{ return 0; }\nfn g(n: u64) -> u64 ensures result >= n { return n; }";
        assert_eq!(codes(src), vec![]);
    }
}
