//! Each proof owns its solver contexts, trace and report.
use super::*;
use crate::{model::TypeDecl, obligation::QueryMode, symbolic::FnVerifier};
use pruv_core::pyjson::Json;

pub(crate) struct FnShared<'a> {
    pub prog: &'a Program,
    pub shared: &'a symbolic::ProgramInput<'a>,
    pub decls: &'a [TypeDecl],
    pub seq: u32,
    pub infer: bool,
    pub adapter: bool,
    pub record: bool,
    pub report: bool,
    pub cache: Option<proof_cache::QueryRun>,
}
pub(crate) struct FnOutcome {
    pub errors: Vec<PruvError>,
    pub trace: Trace,
    pub report: Vec<Json>,
    pub panic: Option<Box<dyn std::any::Any + Send>>,
    pub result: Result<(), String>,
}

impl FnOutcome {
    fn needs_recheck(&self) -> bool {
        // Time and heap pressure depend on other workers, even for speculative stages.
        // A deterministic resource stop only needs a recheck if the function failed.
        self.panic.is_none()
            && (self.trace.wall_clock
                || self.trace.memory_limit
                || (self.trace.resource_limit && (!self.errors.is_empty() || self.result.is_err())))
    }
}

pub(crate) fn verify_function(sh: &FnShared<'_>, i: usize) -> FnOutcome {
    sys::reset_scratch();
    let _progress = crate::progress::function(&sh.prog.functions[i].name);
    let (prog, shared, decls, seq) = (sh.prog, sh.shared, sh.decls, sh.seq);
    let mut errors = Vec::new();
    let mut trace = Trace {
        adapter: sh.adapter,
        record: sh.record,
        cache: sh.cache.as_ref().map(|c| c.view()),
        ..Trace::default()
    };
    let mut records = Vec::new();
    let mut report = sh.report.then_some(&mut records);
    // One verification of a function (plain, or inference + final verification) with the given loop frame clause
    // candidates. Returns (errors, inference report records, failed frame candidates (id, (code, status))); nothing is
    // appended to the caller's lists. An empty `frame` is exactly the old code.
    let attempt = |input: &symbolic::FnInput<'_, '_>,
                   frame: &symbolic::Extra,
                   trace: &mut Trace,
                   want_recs: bool|
     -> Result<
        (
            Vec<PruvError>,
            Vec<pruv_core::pyjson::Json>,
            Vec<(String, (String, String))>,
        ),
        String,
    > {
        let f = input.f;
        let mut errs: Vec<PruvError> = Vec::new();
        let mut recs: Vec<pruv_core::pyjson::Json> = Vec::new();
        let mut failed: Vec<(String, (String, String))> = Vec::new();
        if sh.infer {
            let res = infer::infer_with(prog, input, decls, seq, &mut *trace, frame)?;
            if res.status == infer::InferStatus::Timeout {
                errs.push(PruvError {
                    stage: "verify".to_string(),
                    line: f.line,
                    col: f.col,
                    code: "inference_timeout".to_string(),
                    message: format!(
                        "invariant inference for {} hit the time safety limit ({} s per function, {} ms per query)",
                        f.name,
                        infer::MAX_SECONDS,
                        infer::TIMEOUT_MS
                    ),
                    fix: "write the loop invariants explicitly, or compile without --infer".to_string(),
                    counterexample: None,
                });
            } else {
                let z = Z3::new();
                let pre = Prelude::new(&z);
                let model = Model::for_program(&z, &pre, decls, prog, seq)?;
                let mut fv = FnVerifier::for_input(&z, &pre, &model, &mut *trace, input);
                fv.set_extra(res.extra());
                if !frame.is_empty() {
                    fv.set_frame(frame.clone());
                }
                fv.run()?;
                errs.append(&mut fv.errors);
                failed = std::mem::take(&mut fv.frame_failed);
            }
            if want_recs {
                recs = res.records(errs.len());
            }
            return Ok((errs, recs, failed));
        }
        // A fresh context per function (a non-rc context never frees ASTs, so it is dropped wholesale when the function ends).
        // Counterexample model values may differ from Python (the SMT text and verdicts are the same). Suspected cause: z3py uses an rc context, so AST ids are reused
        // and the chosen model differs (switching to one context per program left the counterexample difference unchanged).
        let z = Z3::new();
        let pre = Prelude::new(&z);
        let model = Model::for_program(&z, &pre, decls, prog, seq)?;
        let mut fv = FnVerifier::for_input(&z, &pre, &model, &mut *trace, input);
        if !frame.is_empty() {
            fv.set_frame(frame.clone());
        }
        fv.run()?;
        errs.append(&mut fv.errors);
        failed = std::mem::take(&mut fv.frame_failed);
        Ok((errs, recs, failed))
    };
    // The function is verified with its automatic loop frame clauses; a frame candidate whose entry/preservation
    // obligation fails reports nothing, is removed (the others keep their ids) and the function is verified again, until
    // no frame candidate fails. With no (more) candidates this is exactly the old path.
    let one = |index: usize,
               errors: &mut Vec<PruvError>,
               trace: &mut Trace,
               report: &mut Option<&mut Vec<pruv_core::pyjson::Json>>|
     -> Result<(), String> {
        // A round with frame clauses is kept only if it proves every clause and reports no error; otherwise its trace
        // entries are rewound, and with no failed clause (another error, an inference timeout) the old path decides.
        let f = &prog.functions[index];
        let input = symbolic::FnInput::new(f, shared);
        let mut frame = infer::frame_candidates_with(shared, f);
        loop {
            if frame.is_empty() {
                let (mut errs, recs, _) = attempt(&input, &frame, &mut *trace, report.is_some())?;
                errors.append(&mut errs);
                if let Some(rep) = report.as_mut() {
                    rep.extend(recs);
                }
                return Ok(());
            }
            let mark = trace.obligations.len();
            let (errs, recs, failed) = attempt(&input, &frame, &mut *trace, report.is_some())?;
            if failed.is_empty() && errs.is_empty() {
                if let Some(rep) = report.as_mut() {
                    rep.extend(recs);
                }
                return Ok(());
            }
            trace.obligations.truncate(mark);
            if failed.is_empty() {
                frame = std::collections::HashMap::new();
                continue;
            }
            let dead: std::collections::HashSet<&str> =
                failed.iter().map(|(id, _)| id.as_str()).collect();
            let mut next: symbolic::Extra = std::collections::HashMap::new();
            for (n, cands) in &frame {
                let kept: Vec<symbolic::ExtraInv> = cands
                    .iter()
                    .filter(|c| !dead.contains(c.0.as_str()))
                    .cloned()
                    .collect();
                if !kept.is_empty() {
                    next.insert(*n, std::rc::Rc::new(kept));
                }
            }
            frame = next;
        }
    };
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // Skipping checks changes Z3 context history, including the resource
        // cost of later queries. Retry a failed function once from scratch.
        one(i, &mut errors, &mut trace, &mut report)?;
        if !errors.is_empty() && trace.query_mode == QueryMode::Hit {
            errors.clear();
            trace.obligations.clear();
            if let Some(r) = report.as_mut() {
                r.clear();
            }
            if let Some(cache) = &mut trace.cache {
                cache.count_rerun();
            }
            trace.query_mode = QueryMode::Replay;
            return one(i, &mut errors, &mut trace, &mut report);
        }
        Ok(())
    }));
    let (result, panic) = match caught {
        Ok(r) => (r, None),
        Err(p) => (Ok(()), Some(p)),
    };
    FnOutcome {
        panic,
        errors,
        trace,
        report: records,
        result,
    }
}

#[test]
fn thread_bounds() {
    fn sync<T: Sync + ?Sized>() {}
    fn send<T: Send>() {}
    sync::<Program>();
    sync::<[TypeDecl]>();
    sync::<FnShared>();
    send::<FnOutcome>();
}

/// Claim consecutive positions, but expose only a contiguous committed prefix.
pub(crate) fn run(
    count: usize,
    jobs: usize,
    work: impl Fn(usize) -> FnOutcome + Sync,
    mut commit: impl FnMut(usize, FnOutcome) -> Result<(), String>,
) -> Result<(), String> {
    use std::sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        mpsc,
    };
    let inline = |commit: &mut dyn FnMut(usize, FnOutcome) -> Result<(), String>| {
        for i in 0..count {
            commit(i, work(i))?;
        }
        Ok(())
    };
    if jobs <= 1 {
        return inline(&mut commit);
    }
    let cursor = AtomicUsize::new(0);
    let limit = AtomicUsize::new(count);
    let mut pending: Vec<_> = (0..count).map(|_| None).collect();
    let mut next = 0;
    std::thread::scope(|scope| {
        let (tx, rx) = mpsc::channel();
        for _ in 0..jobs {
            let (tx, work, cursor, limit) = (tx.clone(), &work, &cursor, &limit);
            if std::thread::Builder::new()
                .stack_size(1 << 30)
                .spawn_scoped(scope, move || loop {
                    let i = cursor.fetch_add(1, Relaxed);
                    if i >= limit.load(Relaxed) {
                        break;
                    }
                    let out = work(i);
                    if (out.result.is_err() && !out.needs_recheck()) || out.panic.is_some() {
                        limit.fetch_min(i, Relaxed);
                    }
                    if tx.send((i, out)).is_err() {
                        break;
                    }
                })
                .is_err()
            {
                // Keep any started workers. If none started, the caller
                // will execute the unclaimed work on its original stack.
                break;
            }
        }
        drop(tx);
        for (i, out) in rx {
            pending[i] = Some(out);
            while next < count {
                let Some(out) = pending[next].take() else {
                    break;
                };
                // Once a retry is needed, drain and join the pool before
                // committing this position or anything following it.
                if out.needs_recheck() {
                    pending[next] = Some(out);
                    break;
                }
                commit(next, out)?;
                next += 1;
            }
        }
        Ok::<_, String>(())
    })?;
    if cursor.load(Relaxed) == 0 {
        return inline(&mut commit);
    }
    for (i, slot) in pending.into_iter().enumerate().skip(next) {
        let mut out = slot.expect("worker skipped a proof before the first failure");
        if out.needs_recheck() {
            drop(out);
            out = work(i);
        }
        commit(i, out)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn empty() -> FnOutcome {
        FnOutcome {
            errors: vec![],
            trace: Trace::off(),
            report: vec![],
            result: Ok(()),
            panic: None,
        }
    }
    #[test]
    fn commits_only_through_first_failure() {
        for jobs in [1, 2, 4, 8] {
            let mut seen = vec![];
            let err = run(
                64,
                jobs,
                |i| {
                    let mut o = empty();
                    if i == 3 || i == 5 {
                        o.result = Err(i.to_string());
                    }
                    o
                },
                |i, o| {
                    seen.push(i);
                    o.result
                },
            );
            assert_eq!(err, Err("3".to_string()));
            assert_eq!(seen, [0, 1, 2, 3]);
        }
    }
    #[test]
    fn panic_payload_survives_ordered_delivery() {
        let mut seen = vec![];
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run(
                40,
                4,
                |i| {
                    let mut o = empty();
                    if i == 2 {
                        o.panic = Some(Box::new(42usize));
                    }
                    o
                },
                |i, o| {
                    seen.push(i);
                    if let Some(p) = o.panic {
                        std::panic::resume_unwind(p);
                    }
                    o.result
                },
            )
            .unwrap();
        }))
        .unwrap_err();
        assert_eq!(seen, [0, 1, 2]);
        assert_eq!(*panic.downcast::<usize>().unwrap(), 42);
    }
    #[test]
    fn resource_failures_are_replaced_but_proofs_are_kept() {
        let main = std::thread::current().id();
        let mut seen = vec![];
        run(
            3,
            2,
            |i| {
                let mut out = empty();
                if std::thread::current().id() == main {
                    assert!(matches!(i, 1 | 2));
                    out.trace.reruns = 1;
                } else {
                    out.trace.note_limit(Some("max. resource limit exceeded"));
                    if i == 1 {
                        out.errors.push(PruvError::new(
                            "verify",
                            1,
                            1,
                            "verify_resource_limit",
                            "provisional",
                            "",
                        ));
                    } else if i == 2 {
                        out.result = Err("provisional failure".into());
                    }
                }
                out
            },
            |i, o| {
                seen.push((i, o.trace.reruns));
                o.result
            },
        )
        .unwrap();
        assert_eq!(seen, [(0, 0), (1, 1), (2, 1)]);
    }

    #[test]
    fn timeouts_and_memory_stops_are_replaced_after_join() {
        let main = std::thread::current().id();
        let mut seen = vec![];
        run(
            8,
            4,
            |i| {
                let mut out = empty();
                if matches!(i, 1 | 5 | 6) {
                    if std::thread::current().id() != main {
                        if i == 6 {
                            out.trace.note_limit(Some(sys::MEMORY_LIMIT_REASON));
                        } else {
                            out.trace.wall_clock = true;
                            out.result = Err("discard this failure".into());
                        }
                    } else {
                        out.trace.reruns = 1;
                    }
                }
                out
            },
            |i, o| {
                seen.push((i, o.trace.reruns));
                o.result
            },
        )
        .unwrap();
        assert_eq!(
            seen,
            [
                (0, 0),
                (1, 1),
                (2, 0),
                (3, 0),
                (4, 0),
                (5, 1),
                (6, 1),
                (7, 0)
            ]
        );
    }
}
