//! Termination across trait dispatch (SPEC R-6z-6). A trait call is proved against the trait's contract, which rests on
//! every impl, and it carries no measure; so no chain of calls may come back through one.

use super::*;

/// One function at the trait-bounded type arguments it is reached with; no arguments stands for its own type
/// parameters. The other arguments select no impl and are left out ("_"), so the instances stay finitely many.
type Instance = (usize, Vec<GType>);
/// A call from one function: (callee, line, col, type arguments as written in the caller).
type CallSite<'a> = (usize, i64, i64, &'a [GType]);

impl Checker {
    /// The call graph of instances: a call of a trait stub goes on to the impl of the concrete Self. A cycle through a
    /// stub is `recursive_decreases`. Instances rather than names, so an impl may call a generic function at another
    /// type (a field, say) without closing a cycle. `closures` are the (caller, line, col, target) closure edges.
    #[allow(clippy::result_large_err)] // Res, as the rest of the checker
    pub(super) fn check_dispatch_cycles(
        &self,
        functions: &[Function],
        closures: &[(usize, i64, i64, usize)],
    ) -> Res<()> {
        let stubs: Vec<_> = functions
            .iter()
            .map(|f| crate::traits::stub_parts(&f.name))
            .collect();
        if stubs.iter().all(Option::is_none) {
            return Ok(());
        }
        let index: HashMap<&str, usize> = functions
            .iter()
            .enumerate()
            .map(|(i, f)| (f.name.as_str(), i))
            .collect();
        let mut calls: Vec<Vec<CallSite>> = vec![Vec::new(); functions.len()];
        for (caller, line, col, targs, callee) in &self.call_log {
            if let (Some(&i), Some(&j)) = (index.get(caller.as_str()), index.get(callee.as_str())) {
                calls[i].push((j, *line, *col, targs.as_deref().unwrap_or(&[])));
            }
        }
        for &(i, line, col, j) in closures {
            calls[i].push((j, line, col, &[]));
        }
        let bounded = |j: usize, k: usize| {
            let bound = functions[j].tparams.get(k).and_then(|p| p.bound.as_deref());
            bound.is_some_and(|b| self.traits.is_trait(b))
        };
        let mut nodes: Vec<Instance> = (0..functions.len())
            .filter(|&i| stubs[i].is_none())
            .map(|i| (i, Vec::new()))
            .collect();
        let mut seen: HashMap<Instance, usize> = nodes.iter().cloned().zip(0..).collect();
        let mut adj: Vec<Vec<usize>> = Vec::new();
        let mut sites: HashMap<(usize, usize), (i64, i64)> = HashMap::new();
        while adj.len() < nodes.len() {
            let from = adj.len();
            let (i, args) = nodes[from].clone();
            let mut next: Vec<(Instance, i64, i64)> = Vec::new();
            if let Some((tr, m)) = stubs[i] {
                for (k, f) in crate::traits::impl_fns(functions, tr, &args[0].name, m) {
                    next.push(((k, Vec::new()), f.line, f.col));
                }
            } else {
                let mapping = if args.is_empty() {
                    None
                } else {
                    bind_args(&fn_owner(&functions[i].name), args.len(), &args).ok()
                };
                for &(j, line, col, targs) in &calls[i] {
                    let mut targs: Vec<GType> = match &mapping {
                        Some(m) => targs.iter().map(|t| substitute(t, m)).collect(),
                        None => targs.to_vec(),
                    };
                    // a Self that is still a type parameter runs no impl here; each concrete instance is its own node
                    if stubs[j].is_some() && targs.first().is_none_or(|t| t.owner.is_some()) {
                        continue;
                    }
                    if (0..targs.len()).any(|k| bounded(j, k)) {
                        for (k, t) in targs.iter_mut().enumerate() {
                            if !bounded(j, k) {
                                *t = GType::from_key("_");
                            }
                        }
                    } else {
                        targs.clear();
                    }
                    next.push(((j, targs), line, col));
                }
            }
            let mut out = Vec::new();
            for (node, line, col) in next {
                let to = *seen.entry(node.clone()).or_insert_with(|| {
                    nodes.push(node);
                    nodes.len() - 1
                });
                sites.entry((from, to)).or_insert((line, col));
                out.push(to);
            }
            adj.push(out);
        }
        for comp in sccs(nodes.len(), &adj) {
            // a stub calls only impls, so a component holding one is a cycle exactly when it has two nodes or more
            if comp.len() < 2 {
                continue;
            }
            // start at the lowest caller of a stub: its call is the position of the error
            let entry = comp
                .iter()
                .flat_map(|&a| adj[a].iter().map(move |&b| (a, b)))
                .filter(|(_, b)| comp.contains(b) && stubs[nodes[*b].0].is_some())
                .min();
            let Some((start, stub)) = entry else {
                continue;
            };
            let label = |n: &usize| {
                let (i, args) = &nodes[*n];
                let name = &functions[*i].name;
                if let Some((tr, m)) = stubs[*i] {
                    return format!("<{} as {tr}>::{m}", tn(&args[0]));
                }
                let shown = match name.split_once("__") {
                    Some((ty, m)) if self.decls.contains_key(ty) => format!("{ty}::{m}"),
                    _ => name.clone(),
                };
                if args.is_empty() {
                    shown
                } else {
                    let list: Vec<String> = args.iter().map(tn).collect();
                    format!("{shown}::<{}>", list.join(", "))
                }
            };
            let cycle: Vec<String> = cycle_through(start, &adj, &comp)
                .iter()
                .map(label)
                .collect();
            let (line, col) = sites[&(start, stub)];
            return Err(terr(
                line,
                col,
                "recursive_decreases",
                format!(
                    "recursion through trait dispatch is not supported (cycle: {})",
                    cycle.join(" -> ")
                ),
                "break the cycle: call the method on a value of the concrete type, which `decreases` can measure, or move the shared work into a function that does not call back",
            ));
        }
        Ok(())
    }
}
