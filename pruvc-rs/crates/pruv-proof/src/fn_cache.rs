//! Module hits take precedence. Function records never suppress trace or report output.
use crate::{
    fn_key,
    obligation::Trace,
    pool,
    proof_cache::{ModulePlan, ProofCache},
    store::Kind::Function,
    symbolic::ProgramInput,
};
use pruv_core::{ast::Program, diagnostic::PruvError};
use std::sync::atomic::Ordering::Relaxed;

pub(crate) struct Run<'a> {
    pub prog: &'a Program,
    pub shared: &'a ProgramInput<'a>,
    pub cache: Option<&'a std::sync::Arc<ProofCache>>,
    pub plan: Option<&'a ModulePlan>,
    pub records: bool,
    pub infer: bool,
    pub g9model: bool,
}

impl Run<'_> {
    pub fn verify(
        self,
        mut sh: pool::FnShared<'_>,
        trace: &mut Trace,
        mut report: Option<&mut Vec<pruv_core::pyjson::Json>>,
        jobs: Option<usize>,
    ) -> Result<Vec<PruvError>, String> {
        let mut errors = Vec::new();
        let plan = self
            .plan
            .filter(|p| p.fn_module.len() == self.prog.functions.len());
        let mut state = vec![None; plan.map_or(0, |p| p.key_texts.len())];
        let mut keys = None;
        let mut todo = Vec::new();
        for (i, f) in self.prog.functions.iter().enumerate() {
            let module = plan.map(|p| {
                let m = p.fn_module[i];
                state[m].get_or_insert_with(|| {
                    let key = p.recs.key(&p.key_texts[m]);
                    let hit = p.recs.lookup(key.as_deref());
                    (key, hit, 0usize)
                })
            });
            if module.as_ref().is_some_and(|s| s.1) {
                continue;
            }
            let record = self.cache.filter(|_| self.records).and_then(|c| {
                let prefix = c.prefix.as_deref()?;
                let k = keys.get_or_insert_with(|| {
                    fn_key::keys(self.prog, self.shared, prefix, self.infer, self.g9model)
                });
                Some((c, k[i]))
            });
            if let Some((c, key)) = record {
                if c.store.lookup(Function, &key, f.name.as_bytes()) {
                    c.fn_hits.fetch_add(1, Relaxed);
                    continue;
                }
                c.fn_misses.fetch_add(1, Relaxed);
            }
            todo.push((i, record));
        }
        if let Some(c) = self.cache {
            c.store.flush();
        }
        if !todo.is_empty() {
            sh.shared.prepare();
            sh.cache = self.cache.map(crate::proof_cache::QueryRun::new);
        }
        let jobs = crate::resolve_jobs(jobs, todo.len())?;
        pool::run(
            todo.len(),
            jobs,
            |pos| pool::verify_function(&sh, todo[pos].0),
            |pos, mut out| {
                let (i, record) = todo[pos];
                let f = &self.prog.functions[i];
                let base = trace.obligations.len() as u32;
                for o in &mut out.trace.obligations {
                    o.seq += base;
                }
                trace.obligations.append(&mut out.trace.obligations);
                let added = out.errors.len();
                errors.append(&mut out.errors);
                if let Some(p) = plan {
                    state[p.fn_module[i]].as_mut().unwrap().2 += added;
                }
                if let Some(rep) = report.as_mut() {
                    rep.append(&mut out.report);
                }
                if let Some(view) = out.trace.cache {
                    view.commit();
                    trace.reruns = self.cache.unwrap().reruns();
                }
                let result = out.result;
                if out.panic.is_none() && result.is_ok() && added == 0 {
                    if let Some((c, key)) = record {
                        c.store.store(Function, key, f.name.as_bytes());
                    }
                }
                if let Some(c) = self.cache {
                    c.store.flush();
                }
                if let Some(payload) = out.panic {
                    std::panic::resume_unwind(payload);
                }
                result
            },
        )?;
        if let Some(p) = plan {
            for (key, hit, nerr) in state.into_iter().flatten() {
                if !hit && nerr == 0 {
                    p.recs.store(key.as_deref());
                }
            }
        }
        Ok(errors)
    }
}
