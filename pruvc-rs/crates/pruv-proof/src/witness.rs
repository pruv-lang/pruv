//! Witnesses for a goal `forall j: R(j) => exists a b c. H(j, a, b, c)`.
//!
//! The solver does not instantiate an assumed formula of this shape at the goal's skolem index, and it does not
//! guess the witness of a new element. The step here chooses both and leaves only ground questions:
//!
//! 1. `j0` is a fresh index with `R(j0)`.
//! 2. For each assumed `forall j: R'(j) => exists a b c. H'` with the same binders: in the case `R'(j0)`, fresh
//!    `w` with `H'(j0, w)` (the premise says they exist), and `H(j0, w)` is proved.
//! 3. In the remaining case `not R'(j0)`, either the case is impossible or `H(j0, t)` is proved for terms `t`
//!    found by matching the atoms of `H` against the ground atoms of the path facts.
//!
//! The cases cover everything, so together they prove `exists a b c. H(j0, ..)` for an arbitrary `j0`. A case is
//! proved only by unsat answers over facts that are assumptions or their consequences; a wrong choice of terms can
//! only fail. On any failure the usual stages run on the unchanged goal.

use std::collections::HashSet;

use crate::obligation::{WITHOUT_COPIES, WITNESS};
use crate::symbolic::FnVerifier;
use crate::sys::{Ast, Sat};

/// Premises tried per goal, candidate tuples tried for the remaining case, and partial matches kept.
const PREMISES: usize = 4;
const CANDIDATES: usize = 3;
const BEAM: usize = 32;

/// `guards => forall j: range => body`, where `body` starts with `exists`.
struct ForallExists {
    guards: Vec<Ast>,
    forall: Ast,
    binder: String,
}

impl ForallExists {
    fn parse(f: &Ast) -> Option<ForallExists> {
        let mut guards = Vec::new();
        let mut f = f.clone();
        while let Some((guard, rest)) = f.implies_args() {
            guards.push(guard);
            f = rest;
        }
        let (true, mut names) = f.int_quantifier()? else {
            return None;
        };
        if names.len() != 1 {
            return None;
        }
        Some(ForallExists {
            guards,
            forall: f,
            binder: names.remove(0),
        })
    }

    /// The range condition and the existential formula at the index `j`.
    fn at(&self, j: &Ast) -> Option<(Ast, Ast)> {
        let (range, body) = self
            .forall
            .instance(std::slice::from_ref(j))
            .implies_args()?;
        matches!(body.int_quantifier(), Some((false, _))).then_some((range, body))
    }
}

/// The conjuncts of `f` with its existential binders (possibly nested inside conjunctions) replaced by the terms
/// `supply` returns, and the binder names in that order. All those quantifiers stand in positive position.
fn open(f: &Ast, supply: &mut dyn FnMut(usize) -> Ast) -> (Vec<Ast>, Vec<String>) {
    fn walk(
        f: &Ast,
        supply: &mut dyn FnMut(usize) -> Ast,
        out: &mut Vec<Ast>,
        names: &mut Vec<String>,
    ) {
        if let Some((false, bound)) = f.int_quantifier() {
            let terms: Vec<Ast> = bound
                .into_iter()
                .map(|name| {
                    names.push(name);
                    supply(names.len() - 1)
                })
                .collect();
            walk(&f.instance(&terms), supply, out, names);
        } else if let Some(args) = f.and_args() {
            for a in &args {
                walk(a, supply, out, names);
            }
        } else {
            out.push(f.clone());
        }
    }
    let (mut out, mut names) = (Vec::new(), Vec::new());
    walk(f, supply, &mut out, &mut names);
    (out, names)
}

/// The closed atoms the facts state: conjuncts, also those behind an implication (only as a source of candidate
/// terms, so the implication's condition does not matter).
fn atoms<'a>(facts: impl Iterator<Item = &'a Ast>) -> Vec<Ast> {
    let mut todo: Vec<Ast> = facts.cloned().collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    while let Some(f) = todo.pop() {
        if !seen.insert(f.id()) {
            continue;
        }
        if let Some(args) = f.and_args() {
            todo.extend(args);
        } else if let Some((_, then)) = f.implies_args() {
            todo.push(then);
        } else if !f.is_quantifier() {
            out.push(f);
        }
    }
    out
}

/// Terms for the `holes` of the `patterns`, best first: those under which the most patterns are stated facts.
fn candidates(patterns: &[Ast], holes: &[Ast], facts: &[Ast]) -> Vec<Vec<Ast>> {
    type Binding = Vec<Option<Ast>>;
    let ids = |b: &Binding| -> Vec<Option<u32>> {
        b.iter().map(|t| t.as_ref().map(|t| t.id())).collect()
    };
    let mut found: Vec<Vec<Binding>> = Vec::new();
    for p in patterns {
        if !holes.iter().any(|h| p.has_subterm(h)) || p.is_quantifier() {
            continue;
        }
        let mut seen = HashSet::new();
        let matches: Vec<Binding> = facts
            .iter()
            .filter_map(|fact| {
                let mut b: Binding = vec![None; holes.len()];
                (p.matches(fact, holes, &mut b) && seen.insert(ids(&b))).then_some(b)
            })
            .collect();
        if !matches.is_empty() {
            found.push(matches);
        }
    }
    let agrees = |m: &Binding, t: &Binding| {
        m.iter().zip(t).all(|(m, t)| match (m, t) {
            (Some(m), Some(t)) => m.same(t),
            (Some(_), None) => false,
            _ => true,
        })
    };
    let score = |t: &Binding| {
        found
            .iter()
            .filter(|ms| ms.iter().any(|m| agrees(m, t)))
            .count()
    };
    let mut beam: Vec<(usize, usize, Binding)> = vec![(0, 0, vec![None; holes.len()])];
    for matches in &found {
        let mut next = beam.clone();
        let mut seen: HashSet<Vec<Option<u32>>> = beam.iter().map(|b| ids(&b.2)).collect();
        for (_, _, t) in &beam {
            for m in matches {
                let compatible = m
                    .iter()
                    .zip(t)
                    .all(|(m, t)| !matches!((m, t), (Some(m), Some(t)) if !m.same(t)));
                if !compatible {
                    continue;
                }
                let merged: Binding = t
                    .iter()
                    .zip(m)
                    .map(|(t, m)| t.clone().or_else(|| m.clone()))
                    .collect();
                if seen.insert(ids(&merged)) {
                    let filled = merged.iter().flatten().count();
                    next.push((score(&merged), filled, merged));
                }
            }
        }
        next.sort_by_key(|a| std::cmp::Reverse((a.0, a.1)));
        next.truncate(BEAM);
        beam = next;
    }
    beam.into_iter()
        .filter_map(|(_, _, t)| t.into_iter().collect::<Option<Vec<Ast>>>())
        .take(CANDIDATES)
        .collect()
}

impl FnVerifier<'_> {
    /// Prove a `forall ... exists` goal by cases with chosen witnesses (module comment). Runs only when some
    /// assumption has the goal's shape but is not the goal itself; only `true` means anything.
    pub(crate) fn witness_proves(
        &mut self,
        pc: &[Ast],
        g: &[Ast],
        ob: &Ast,
        idx: Option<usize>,
    ) -> bool {
        let Some(goal) = ForallExists::parse(ob) else {
            return false;
        };
        // Look at the shapes first, with a plain constant: a fresh name would renumber the names of every later
        // query, also in proofs this step does not apply to.
        let probe = self.z.int_const("witness!shape");
        let Some((_, exists)) = goal.at(&probe) else {
            return false;
        };
        let names = open(&exists, &mut |_| probe.clone()).1;
        let mut facts: Vec<Ast> = Vec::new();
        pc.iter().chain(g).for_each(|f| f.conjuncts(&mut facts));
        let mut premises = Vec::new();
        facts.retain(|f| {
            let Some(p) = ForallExists::parse(f).filter(|p| p.binder == goal.binder) else {
                return !self.utf8_reads.contains(&f.id());
            };
            let same = p
                .at(&probe)
                .is_some_and(|(_, e)| open(&e, &mut |_| probe.clone()).1 == names);
            if same {
                premises.push((f.clone(), p));
            }
            !same
        });
        // With the goal itself assumed, the usual stages need no help.
        if premises.is_empty() || premises.iter().any(|(f, _)| f.same(ob)) {
            return false;
        }
        // A goal the solver proves quickly as it stands keeps that proof and its cost.
        let (quick_pc, quick_g, quick_ob) = match self.cast_abstraction(pc, g, ob) {
            Some((pc, g, ob, _)) => (pc, g, ob),
            None => (pc.to_vec(), g.to_vec(), ob.clone()),
        };
        let quick = self.run_attempt(&quick_pc, &quick_g, &quick_ob, WITHOUT_COPIES, idx);
        if quick.1 == Sat::Unsat {
            return true;
        }
        let j = self.z.fresh_int_const("witness!j");
        let Some((range, exists)) = goal.at(&j) else {
            return false;
        };
        // Placeholders for the goal's witnesses: the patterns matched in the remaining case.
        let mut holes = Vec::new();
        let (patterns, _) = open(&exists, &mut |_| {
            let h = self.z.fresh_int_const("witness!hole");
            holes.push(h.clone());
            h
        });
        facts.extend(goal.guards.iter().cloned());
        facts.push(range);
        for (_, p) in premises.iter().rev().take(PREMISES) {
            let Some((range, exists)) = p.at(&j) else {
                continue;
            };
            let mut witnesses = Vec::new();
            let (assumed, _) = open(&exists, &mut |_| {
                let w = self.z.fresh_int_const("witness!w");
                witnesses.push(w.clone());
                w
            });
            let mut case = p.guards.clone();
            case.push(range);
            let case = self.z.and(&case);
            let mut local = facts.clone();
            local.push(case.clone());
            local.extend(assumed);
            if self.proves_instance(&local, &goal, &j, &witnesses, idx) {
                facts.push(case.not());
            }
        }
        // The premises may cover every index (nothing was appended on this path).
        let never = self.z.bool_val(false);
        if self.run_attempt(&facts, &[], &never, WITHOUT_COPIES, idx).1 == Sat::Unsat {
            return true;
        }
        let atoms = atoms(facts.iter());
        candidates(&patterns, &holes, &atoms)
            .iter()
            .any(|terms| self.proves_instance(&facts, &goal, &j, terms, idx))
    }

    /// Do the facts imply the goal's existential formula at `j` with `terms` as witnesses? One conjunct at a time:
    /// the whole negation needs far more of the solver.
    fn proves_instance(
        &mut self,
        facts: &[Ast],
        goal: &ForallExists,
        j: &Ast,
        terms: &[Ast],
        idx: Option<usize>,
    ) -> bool {
        let Some((_, exists)) = goal.at(j) else {
            return false;
        };
        let (conjuncts, _) = open(&exists, &mut |i| terms[i].clone());
        conjuncts.iter().all(|c| {
            let (facts, c) = match self.cast_abstraction(facts, &[], c) {
                Some((facts, _, c, _)) => (facts, c),
                None => (facts.to_vec(), c.clone()),
            };
            self.run_attempt(&facts, &[], &c, WITNESS, idx).1 == Sat::Unsat
        })
    }
}
