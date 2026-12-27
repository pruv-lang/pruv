//! R-7-9l. Check the original typed tree before specializing any Rust.
use super::*;
use crate::ast::{Expr, Function, Stmt};
use crate::diagnostic::plain_line;
use crate::foreign_shim::{walk_stmts, Node};
use crate::napi_exec::Modes;

fn error(name: &str, line: i64, detail: &str) -> Box<PruvError> {
    Box::new(PruvError::new(
        "codegen",
        line,
        0,
        "napi_glue",
        format!("--napi-loop {name}: {detail}"),
        "use a single direct live read or select --napi-parallel",
    ))
}

// Run before --napi-async checks effects and before generating the LLVM companion.
pub fn check_loop_modes(
    modes: &Modes,
    asynchronous: &[String],
    llvm: bool,
) -> Result<(), Box<PruvError>> {
    for name in &modes.loops {
        if llvm {
            return Err(error(name, 0, "cannot be combined with --also-llvm"));
        }
        if modes.sync.contains(name)
            || modes.parallel.contains(name)
            || asynchronous.contains(name)
            || modes
                .keys
                .iter()
                .any(|s| s.split('=').next() == Some(name.as_str()))
        {
            return Err(error(name, 0, "conflicts with another worker mode"));
        }
    }
    Ok(())
}

fn statements(body: &[Stmt], whole: &mut usize) -> Result<(), i64> {
    for stmt in body {
        let value = match stmt {
            Stmt::Let(s) => Some(&s.value),
            Stmt::Assign(s) => Some(&s.value),
            Stmt::FieldAssign(s) => Some(&s.value),
            Stmt::Return(s) => s.value.as_ref(),
            Stmt::Match(s) => {
                for arm in &s.arms {
                    statements(&arm.body, whole)?;
                }
                Some(&s.scrutinee)
            }
            Stmt::If(s) => {
                statements(&s.then, whole)?;
                statements(&s.els, whole)?;
                None
            }
            Stmt::While(s) => {
                statements(&s.body, whole)?;
                None
            }
            Stmt::ForMap(s) => {
                statements(&s.body, whole)?;
                None
            }
            Stmt::Par(_) | Stmt::ParFor(_) => return Err(stmt.position().0),
            _ => None,
        };
        if matches!(value, Some(Expr::Call(c)) if c.name == "proc_live_read") {
            *whole += 1;
        }
    }
    Ok(())
}

fn validate(
    program: &Program,
    entry: &Function,
    name: &str,
    states: &HashMap<String, String>,
) -> Result<(), Box<PruvError>> {
    let fail = |detail| error(name, entry.line, detail);
    if !matches!(entry.params.as_slice(), [s, flag, ..] if s.mode_pos.is_some() && !s.take && states.contains_key(&s.ty)
        && !flag.take && flag.mode_pos.is_none() && program.types.iter().any(|d|
            matches!(d, TypeDecl::Struct(t) if t.name == flag.ty && is_cancel(t))))
    {
        return Err(fail(
            "requires a native state first and a borrowed Cancel second",
        ));
    }
    if entry
        .params
        .iter()
        .any(|p| p.mode_pos.is_some() && p.ty == "array_u8")
    {
        return Err(fail("inout [u8] output is not supported"));
    }
    if let Some(effect) = entry
        .effects
        .iter()
        .find(|e| !matches!(e.as_str(), "proc" | "alloc"))
    {
        return Err(fail(&format!("effect {effect} is not allowed")));
    }
    let mut owners = HashSet::from(["LiveProcess".to_owned()]);
    loop {
        let n = owners.len();
        for d in &program.types {
            if d.all_fields()
                .iter()
                .any(|p| crate::gtype::key_contains_resource(&p.ty, &owners))
            {
                owners.insert(d.name().to_owned());
            }
        }
        if owners.len() == n {
            break;
        }
    }
    let owns = |ty: &str| crate::gtype::key_contains_resource(ty, &owners);
    let functions: HashMap<_, _> = program
        .functions
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let display = program
                .explicit
                .as_ref()
                .map_or(f.name.as_str(), |meta| meta.fns[i].disp.as_str());
            let display = source_path(display.strip_prefix("crate::").unwrap_or(display));
            (f.name.as_str(), (f, display))
        })
        .collect();
    let mut pending = vec![entry];
    let mut seen = HashSet::new();
    let mut moved = None;
    let mut read_line = entry.line;
    let (mut whole, mut reads) = (0, 0);
    while let Some(f) = pending.pop() {
        if !seen.insert(&f.name) {
            continue;
        }
        let display = &functions[f.name.as_str()].1;
        let bad = |line, op: &str| {
            error(
                name,
                line,
                &format!(
                    "{} line {}: {op} is not allowed on the loop",
                    display,
                    plain_line(line)
                ),
            )
        };
        statements(&f.body, &mut whole).map_err(|line| bad(line, "par"))?;
        let mut issue = None;
        let mut movement = None;
        walk_stmts(&f.body, &mut |node| {
            let Node::Expr(e) = node else { return };
            if issue.is_some() {
                return;
            }
            if let Expr::Call(c) = e {
                let op = c.name.as_str();
                match op {
                    "proc_live_read" if f.name != entry.name => {
                        issue = Some(error(
                            name,
                            c.line,
                            &format!(
                                "proc_live_read in helper {} line {}",
                                display,
                                plain_line(c.line)
                            ),
                        ));
                    }
                    "proc_live_read" => {
                        reads += 1;
                        read_line = c.line;
                    }
                    "proc_live_write" | "proc_live_close_stdin" => (),
                    _ => {
                        if let Some(&(callee, ref operation)) = functions.get(op) {
                            // A recursive path back to the entry would reach
                            // the blocking copy of the read.
                            if callee.name == entry.name
                                || callee.trusted() && callee.effects.iter().any(|e| e != "alloc")
                            {
                                issue = Some(bad(c.line, operation));
                            } else {
                                pending.push(callee);
                            }
                        } else if crate::foreign::catalog_fn(op)
                            .is_some_and(|cat| cat.effects.iter().any(|e| e != "alloc"))
                        {
                            issue = Some(bad(c.line, op));
                        } else if c.args.iter().any(|a| {
                            matches!(a, Expr::InoutArg(_))
                                && crate::check::expr_ty(a).as_deref().is_some_and(owns)
                        }) {
                            movement = Some(c.line);
                        }
                    }
                }
            }
            if matches!(
                e,
                Expr::Call(_)
                    | Expr::Move(_)
                    | Expr::Ctor(_)
                    | Expr::EnumCtor(_)
                    | Expr::StructLit(_)
            ) && crate::check::expr_ty(e).as_deref().is_some_and(owns)
            {
                movement.get_or_insert(e.line());
            }
        });
        if let Some(issue) = issue {
            return Err(issue);
        }
        if let Some(line) = movement {
            // Prefer the precise operation in a helper over an ownership
            // transfer inferred from the record returned to its caller.
            moved.get_or_insert_with(|| bad(line, "LiveProcess move"));
        }
        if owns(&f.ret) || f.params.iter().any(|p| p.take && owns(&p.ty)) {
            moved.get_or_insert_with(|| bad(f.line, "LiveProcess move"));
        }
    }
    if let Some(issue) = moved {
        return Err(issue);
    }
    if reads != 1 {
        return Err(fail(
            "requires exactly one proc_live_read in the entry body",
        ));
    }
    if whole != 1 {
        return Err(error(
            name,
            read_line,
            "proc_live_read must be a whole statement",
        ));
    }
    Ok(())
}

pub(super) fn specialize(
    rs: &mut String,
    program: &Program,
    options: &Options<'_>,
) -> Result<(), Box<PruvError>> {
    check_loop_modes(options.sync, &[], false)?;
    let states = select_states(program, options.states)?;
    let entries = exported(program);
    let mut targets = Vec::new();
    for name in &options.sync.loops {
        let Some((i, _)) = entries.iter().find(|(_, n)| n == name) else {
            return Err(error(name, 0, "unknown entry"));
        };
        let f = &program.functions[*i];
        if targets.contains(&(&f.name, name)) {
            continue;
        }
        if options.asynchronous.contains(&f.name) {
            return Err(error(name, f.line, "conflicts with another worker mode"));
        }
        validate(program, f, name, &states)?;
        targets.push((&f.name, name));
    }
    let offsets = function_offsets(rs);
    let mut code = String::new();
    let mut known = HashSet::from(["p.read".to_owned()]);
    let mut lift = |key: &str, public: &str| -> Result<(), Box<PruvError>> {
        let failed = || {
            error(
                public,
                0,
                &format!("cannot lift checked Rust function {key}"),
            )
        };
        let start = offsets
            .get(key)
            .or_else(|| offsets.get(format!("{key}<'a>").as_str()))
            .ok_or_else(failed)?;
        let text = &rs[*start..];
        let end = text.find("\n}").ok_or_else(failed)?;
        let lifted = output::lift(&text[..end + 2], key, &known, true).ok_or_else(failed)?;
        writeln!(code, "{}\n#[allow(unused_mut,unused_variables,unused_parens,unused_assignments,dead_code,non_snake_case)]\n{lifted}", output::LIVE_TARGET).unwrap();
        known.insert(key.to_owned());
        Ok(())
    };
    let first = targets[0].1;
    lift("pruv_g6_proc_live_read", first)?;
    for (name, public) in targets {
        let body = format!("{name}__pruv_body");
        if offsets.contains_key(body.as_str())
            || offsets.contains_key(format!("{body}<'a>").as_str())
        {
            lift(&body, public)?;
        }
        let lease = format!("pruv_napi_lease_{name}");
        let key = if offsets.contains_key(lease.as_str())
            || offsets.contains_key(format!("{lease}<'a>").as_str())
        {
            &lease
        } else {
            name
        };
        lift(key, public)?;
    }
    let failed = || error(first, 0, "cannot specialize the live read runtime");
    let at = rs
        .rfind("\n}\n#[allow(unused_imports)]\npub use self::pruv_impl::*;")
        .ok_or_else(failed)?;
    rs.insert_str(at, &format!("\n{code}"));
    crate::foreign_codegen::loop_live(rs, output::TARGET).ok_or_else(failed)
}

impl Emitter<'_> {
    pub(super) fn emit_reactor(&mut self) {
        if !self.emitted.contains("#reactor") {
            return;
        }
        let looping = self.emitted.contains("#live_loop");
        let output = self.emitted.contains("#output_reactor");
        let cfg = output::TARGET;
        // A live read waits on the loop of more hosts than a command does.
        let alarm = if looping { output::LIVE_TARGET } else { cfg };
        if !self.emitted.contains("#output_alarm") {
            writeln!(
                self.records,
                // Windows takes only the symbol lookup from it.
                "{alarm}\n    #[cfg_attr(windows, allow(dead_code))]\n    mod output_alarm {{\n{}    }}",
                output::UV
            )
            .unwrap();
        }
        writeln!(self.records, "{cfg}\npub(super) mod reactor {{").unwrap();
        if output {
            self.records
                .push_str("    use super::super::pruv_impl::pruv_proc_output;\n");
        }
        self.records.push_str(include_str!("host.rs"));
        if looping {
            self.records.push_str(include_str!("live_wait.rs"));
            self.records.push_str(include_str!("poll.rs"));
        }
        if output {
            self.records.push_str(include_str!("../napi_reactor.rs"));
        }
        self.records.push_str("}\n\n");
        if looping {
            writeln!(
                self.records,
                "#[cfg(windows)]\npub(super) mod reactor {{\n    use super::*;\n{}{}}}\n",
                include_str!("live_wait.rs"),
                include_str!("poll_windows.rs")
            )
            .unwrap();
        }
    }
}
