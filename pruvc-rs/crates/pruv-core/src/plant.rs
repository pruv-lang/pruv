//! Planted bugs (`pruvc mutants`): where a small bug can be written into a function body, as a text edit of the
//! source. The operators are those of `bench/mutate.py`. Positions come from the parsed program, and each one is
//! checked against the source token at that position, so a string, a comment, a contract clause, an `assert` or
//! code the parser made up (a `for` loop's step) is never edited.

use crate::ast::{ChildMode, Expr, Function, Item, LitKind, Param, Program, Stmt, TypeDecl};
use crate::diagnostic::plain_line;
use crate::lexer::{lex_tagged, Kind, Tok};
use crate::modules::G4;
use crate::parser::normalized_chars;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The bodies of the closure literals of a program, by the number in their `@closure` placeholder.
type Literals = [(Vec<Param>, String, Vec<Stmt>)];

/// One planted bug: replace `chars[start..end]` of the normalized text of `file` with `new`.
pub struct Site {
    pub function: String,
    /// `a::b` of the module; empty for the root. Names the file whatever folder the sources are in.
    pub module: String,
    /// Canonical path.
    pub file: PathBuf,
    pub line: i64,
    pub col: i64,
    pub start: usize,
    pub end: usize,
    pub new: String,
    /// The source line before and after the edit, trimmed.
    pub original: String,
    pub changed: String,
    /// The `ensures` clauses of the function, as written; empty when it has none.
    pub ensures: Vec<String>,
}

#[derive(Default)]
pub struct Plan {
    pub sites: Vec<Site>,
    /// Functions with a body that contracts apply: their bodies are part of the specification and are not edited.
    pub spec_functions: Vec<String>,
    /// Every function of the planted files.
    pub functions: Vec<String>,
    /// Functions with code that is edited but where no operator applies.
    pub without_sites: Vec<String>,
    /// The files that are planted: the program's package and its `--lib` modules.
    pub files: Vec<PathBuf>,
    /// Dependency packages of the program: nothing is planted in them.
    pub skipped_packages: Vec<String>,
}

/// The text the parser sees (universal newlines).
fn chars_of(bytes: &[u8]) -> Result<Vec<char>, String> {
    std::str::from_utf8(bytes)
        .map(normalized_chars)
        .map_err(|e| e.to_string())
}

struct Source {
    chars: Vec<char>,
    toks: Vec<Tok>,
    /// (line, col) -> token index
    at: HashMap<(i64, i64), usize>,
    line_start: Vec<usize>,
}

impl Source {
    fn new(bytes: &[u8]) -> Result<Source, String> {
        let chars = chars_of(bytes)?;
        let toks = lex_tagged(&chars, 0).map_err(|e| e.message)?;
        let at = toks
            .iter()
            .enumerate()
            .map(|(i, t)| ((t.line, t.col), i))
            .collect();
        let mut line_start = vec![0];
        line_start.extend(
            chars
                .iter()
                .enumerate()
                .filter(|(_, c)| **c == '\n')
                .map(|(i, _)| i + 1),
        );
        Ok(Source {
            chars,
            toks,
            at,
            line_start,
        })
    }

    fn token(&self, line: i64, col: i64) -> Option<usize> {
        self.at.get(&(plain_line(line), col)).copied()
    }

    fn start(&self, i: usize) -> usize {
        let t = &self.toks[i];
        self.line_start[t.line as usize - 1] + t.col as usize - 1
    }

    fn end(&self, i: usize) -> usize {
        let t = &self.toks[i];
        self.line_start[t.line as usize - 1] + t.end as usize - 1
    }

    fn is(&self, i: usize, val: &str) -> bool {
        self.toks.get(i).is_some_and(|t| t.val == val)
    }

    fn text(&self, start: usize, end: usize) -> String {
        self.chars[start..end].iter().collect()
    }
}

/// `name` without module path, method owner and unresolved-method marker.
fn short_name(name: &str) -> &str {
    let name = name.rsplit('|').next().unwrap_or(name);
    let name = name.rsplit("::").next().unwrap_or(name);
    name.rsplit("__").next().unwrap_or(name)
}

fn calls(e: &Expr, out: &mut BTreeSet<String>) {
    e.walk(&mut |x| {
        if let Expr::Call(c) = x {
            out.insert(c.name.clone());
        }
    });
}

/// Every statement of a body, with the bodies of the closure literals it passes (a single-file program keeps those
/// aside until it is type-checked).
fn each_stmt<'a>(stmts: &'a [Stmt], literals: &'a Literals, visit: &mut dyn FnMut(&'a Stmt)) {
    for s in stmts {
        visit(s);
        for e in code_exprs(s, &HashSet::new()) {
            e.walk(&mut |x| {
                let Expr::Call(c) = x else { return };
                if c.name != "@closure" {
                    return;
                }
                if let Some(Expr::IntLit(n)) = c.args.first() {
                    let literal = n.value.parse::<usize>().ok();
                    if let Some((_, _, body)) = literal.and_then(|n| literals.get(n)) {
                        each_stmt(body, literals, visit);
                    }
                }
            });
        }
        match s {
            Stmt::If(x) => {
                each_stmt(&x.then, literals, visit);
                each_stmt(&x.els, literals, visit);
            }
            Stmt::While(x) => each_stmt(&x.body, literals, visit),
            Stmt::ForMap(x) => each_stmt(&x.body, literals, visit),
            Stmt::Match(x) => {
                for a in &x.arms {
                    each_stmt(&a.body, literals, visit);
                }
                each_stmt(&x.els, literals, visit);
            }
            _ => {}
        }
    }
}

/// The expression roots of a statement that are runtime code (no invariant, `decreases`, `assert` or ghost value).
fn code_exprs<'a>(s: &'a Stmt, lemmas: &HashSet<&str>) -> Vec<&'a Expr> {
    match s {
        Stmt::Let(x) if x.ghost => vec![],
        Stmt::Let(x) => vec![&x.value],
        Stmt::Assign(x) => vec![&x.value],
        Stmt::FieldAssign(x) => vec![&x.value],
        Stmt::IndexAssign(x) => vec![&x.index, &x.value],
        Stmt::If(x) => vec![&x.cond],
        Stmt::While(x) => vec![&x.cond],
        Stmt::ForMap(x) => vec![&x.place],
        Stmt::Return(x) => x.value.iter().collect(),
        Stmt::ExprStmt(x) => match &x.expr {
            // a lemma call is a proof step
            Expr::Call(c) if lemmas.contains(c.name.as_str()) => vec![],
            e => vec![e],
        },
        Stmt::Match(x) => vec![&x.scrutinee],
        Stmt::Par(x) => x.calls.iter().collect(),
        Stmt::ParFor(x) => x.exprs().collect(),
        Stmt::Assert(_) | Stmt::Break(_) | Stmt::Continue(_) => vec![],
    }
}

/// The functions whose bodies a contract depends on: applied in a contract, directly or through another such
/// function. `prog` has its call names resolved, so two functions that only share a short name stay apart.
fn spec_functions(prog: &Program) -> HashSet<usize> {
    let literals = prog.closures.literals.as_slice();
    let mut named = BTreeSet::new();
    for f in &prog.functions {
        let contracts = f
            .requires
            .iter()
            .chain(&f.ensures)
            .chain(&f.decreases)
            .chain(&f.cost);
        for e in contracts {
            calls(e, &mut named);
        }
        each_stmt(&f.body, literals, &mut |s| match s {
            Stmt::Assert(a) => calls(&a.cond, &mut named),
            Stmt::Let(l) if l.ghost => calls(&l.value, &mut named),
            Stmt::While(w) => {
                for e in w.invariants.iter().chain([&w.decreases]) {
                    calls(e, &mut named);
                }
            }
            Stmt::ForMap(m) => {
                for e in &m.invariants {
                    calls(e, &mut named);
                }
            }
            _ => {}
        });
    }
    for t in &prog.types {
        if let TypeDecl::Struct(s) = t {
            for e in &s.invariants {
                calls(e, &mut named);
            }
        }
    }
    let exact: HashMap<&str, usize> = prog
        .functions
        .iter()
        .enumerate()
        .map(|(i, f)| (f.name.as_str(), i))
        .collect();
    let targets = |name: &str| -> Vec<usize> {
        if let Some(&i) = exact.get(name) {
            return vec![i];
        }
        // a method or trait call that is only bound by the type checker: any function it could be
        if !name.contains('|') && !name.contains("::") {
            return vec![];
        }
        (0..prog.functions.len())
            .filter(|&i| short_name(&prog.functions[i].name) == short_name(name))
            .collect()
    };
    // a pred or lemma is specification itself, and what any specification function calls is specification too
    let mut todo: Vec<usize> = named.iter().flat_map(|n| targets(n)).collect();
    todo.extend(
        (0..prog.functions.len()).filter(|&i| prog.functions[i].pred || prog.functions[i].lemma),
    );
    let mut seen: HashSet<usize> = todo.iter().copied().collect();
    while let Some(i) = todo.pop() {
        let mut inner = BTreeSet::new();
        each_stmt(&prog.functions[i].body, literals, &mut |s| {
            for e in code_exprs(s, &HashSet::new()) {
                calls(e, &mut inner);
            }
        });
        for t in inner.iter().flat_map(|n| targets(n)) {
            if seen.insert(t) {
                todo.push(t);
            }
        }
    }
    seen
}

/// The function that wrote a lifted closure body (`pruv_cl<n>_<caller>`, `pruv_cls<n>_<caller>`), else `name`.
fn writer(mut name: &str) -> &str {
    while let Some(rest) = name
        .strip_prefix("pruv_cls")
        .or_else(|| name.strip_prefix("pruv_cl"))
    {
        let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        match after.strip_prefix('_') {
            Some(caller) if after.len() < rest.len() => name = caller,
            _ => break,
        }
    }
    name
}

/// The edits one expression node allows: (start, end, replacement) in source offsets.
fn edits(src: &Source, e: &Expr, out: &mut Vec<(usize, usize, String)>) {
    let Expr::Binary(b) = e else { return };
    let Some(i) = src.token(b.line, b.col) else {
        return;
    };
    if !src.is(i, &b.op) {
        return;
    }
    let mut swap = |new: &str| out.push((src.start(i), src.end(i), new.to_string()));
    match b.op.as_str() {
        "<=" => swap("<"),
        "<" => swap("<="),
        ">=" => swap(">"),
        ">" => swap(">="),
        "==" => swap("!="),
        "!=" => swap("=="),
        "*" => swap("+"),
        "+" | "-" => {
            swap(if b.op == "+" { "-" } else { "+" });
            let Expr::IntLit(one) = b.right.as_ref() else {
                return;
            };
            let Some(j) = src.token(one.line, one.col) else {
                return;
            };
            if one.kind != LitKind::Int || !src.is(j, "1") || j != i + 1 {
                return;
            }
            if b.op == "+" {
                out.push((src.start(j), src.end(j), "2".to_string()));
            }
            out.push((src.end(i - 1), src.end(j), String::new()));
        }
        _ => {}
    }
}

/// `= 0;` -> `= 1;` and `= 1;` -> `= 0;`
fn flip_init(src: &Source, value: &Expr, out: &mut Vec<(usize, usize, String)>) {
    let Expr::IntLit(l) = value else { return };
    let Some(i) = src.token(l.line, l.col) else {
        return;
    };
    let new = match l.value.as_str() {
        "0" => "1",
        "1" => "0",
        _ => return,
    };
    if l.kind == LitKind::Int
        && src.is(i, &l.value)
        && src.is(i.wrapping_sub(1), "=")
        && src.is(i + 1, ";")
    {
        out.push((src.start(i), src.end(i), new.to_string()));
    }
}

fn expr_edits(src: &Source, e: &Expr, out: &mut Vec<(usize, usize, String)>) {
    edits(src, e, out);
    for child in e.children(ChildMode::All) {
        expr_edits(src, child, out);
    }
}

/// The `ensures` clauses of the function that starts at `f`, as written.
fn ensures_text(src: &Source, f: &Function) -> Vec<String> {
    let mut clauses = Vec::new();
    let Some(mut i) = src.token(f.line, f.col) else {
        return clauses;
    };
    let mut depth = 0i32;
    // braces of `if`/`match` inside a clause belong to it
    let mut open_blocks = 0i32;
    let mut start: Option<usize> = None;
    while i < src.toks.len() && src.toks[i].kind != Kind::Eof {
        let v = src.toks[i].val.as_str();
        let keyword = matches!(v, "requires" | "ensures" | "decreases" | "cost");
        let body = depth == 0 && v == "{" && open_blocks == 0;
        if depth == 0 && (keyword || body) {
            if let Some(s) = start.take() {
                clauses.push(src.text(src.start(s), src.end(i - 1)));
            }
            if v == "ensures" {
                start = Some(i);
            }
            if body {
                break;
            }
        }
        match v {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" => depth -= 1,
            "}" => {
                depth -= 1;
                if depth == 0 && !src.is(i + 1, "else") {
                    open_blocks -= 1;
                }
            }
            "if" | "match" if depth == 0 && !src.is(i.wrapping_sub(1), "else") => open_blocks += 1,
            _ => {}
        }
        i += 1;
    }
    clauses
}

/// The text of a file with one planted bug: `bytes` are those the site was planned from.
pub fn apply(bytes: &[u8], site: &Site) -> Result<String, String> {
    let chars = chars_of(bytes)?;
    let mut text: String = chars[..site.start].iter().collect();
    text.push_str(&site.new);
    text.extend(&chars[site.end..]);
    Ok(text)
}

/// Every planted bug of the program, in file and source order. `root` is the input file, `sources` the bytes of every
/// loaded file by canonical path. Resolves the names of `prog` in place.
pub fn plan(
    prog: &mut Program,
    mut g4: Option<&mut G4>,
    root: &Path,
    sources: &HashMap<PathBuf, Vec<u8>>,
) -> Result<Plan, String> {
    // names as written, for the report; resolution renames them and keeps their order
    let written: Vec<String> = prog.functions.iter().map(|f| f.name.clone()).collect();
    if let Some(g) = g4.as_deref_mut() {
        crate::modules::resolve(prog, g).map_err(|e| e.message)?;
    }
    crate::methods::resolve(prog).map_err(|e| e.message)?;
    let canonical =
        |p: &Path| std::fs::canonicalize(p).map_err(|e| format!("{}: {e}", p.display()));
    let mut plan = Plan::default();
    // (file, function indices, module path)
    let mut files: Vec<(PathBuf, Vec<usize>, String)> = Vec::new();
    match g4.as_deref() {
        None => files.push((
            canonical(root)?,
            (0..written.len()).collect(),
            String::new(),
        )),
        Some(g) => {
            let mut skipped = BTreeSet::new();
            for m in &g.modules {
                if let Some(package) = &m.pkg {
                    skipped.insert(package.clone());
                    continue;
                }
                let Some(path) = &m.src_path else { continue };
                let fns = m
                    .items
                    .iter()
                    .filter_map(|i| match i {
                        // a pred that was removed as specification keeps no function
                        Item::Fn(i) if *i < written.len() => Some(*i),
                        _ => None,
                    })
                    .collect();
                files.push((canonical(path)?, fns, m.path.join("::")));
            }
            plan.skipped_packages = skipped.into_iter().collect();
        }
    }
    let spec = spec_functions(prog);
    let literals = prog.closures.literals.as_slice();
    let lemmas: HashSet<&str> = prog
        .functions
        .iter()
        .filter(|f| f.lemma)
        .map(|f| f.name.as_str())
        .collect();
    for (file, fns, module) in files {
        let bytes = sources
            .get(&file)
            .ok_or_else(|| format!("{}: not read", file.display()))?;
        let src = Source::new(bytes)?;
        plan.files.push(file.clone());
        let full = |name: &str| {
            if module.is_empty() {
                name.to_string()
            } else {
                format!("{module}::{name}")
            }
        };
        // lifted closure bodies are edited as code of the function that wrote them
        let mut bodies: Vec<(usize, Vec<usize>)> = Vec::new();
        for &i in &fns {
            if prog.functions[i].foreign.is_some() {
                continue;
            }
            let owner = writer(&written[i]);
            let owner = fns
                .iter()
                .copied()
                .find(|&j| written[j] == owner)
                .unwrap_or(i);
            match bodies.iter_mut().find(|(o, _)| *o == owner) {
                Some((_, all)) => all.push(i),
                None => bodies.push((owner, vec![i])),
            }
        }
        for (owner, all) in bodies {
            let f = &prog.functions[owner];
            let name = full(&written[owner]);
            plan.functions.push(name.clone());
            if f.pred || f.lemma {
                continue;
            }
            if spec.contains(&owner) {
                plan.spec_functions.push(name);
                continue;
            }
            let mut found = Vec::new();
            for &i in &all {
                each_stmt(&prog.functions[i].body, literals, &mut |s| {
                    for e in code_exprs(s, &lemmas) {
                        expr_edits(&src, e, &mut found);
                    }
                    match s {
                        Stmt::Let(x) if !x.ghost => flip_init(&src, &x.value, &mut found),
                        Stmt::Assign(x) => flip_init(&src, &x.value, &mut found),
                        Stmt::IndexAssign(x) => flip_init(&src, &x.value, &mut found),
                        Stmt::FieldAssign(x) => flip_init(&src, &x.value, &mut found),
                        _ => {}
                    }
                });
            }
            // a parser copy of an expression (an or-pattern arm) names the same edit twice
            found.sort();
            found.dedup();
            if found.is_empty() {
                plan.without_sites.push(name.clone());
                continue;
            }
            let mut ensures = ensures_text(&src, f);
            if ensures.is_empty() && !f.ensures.is_empty() {
                ensures.push(format!(
                    "ensures at line {}",
                    plain_line(f.ensures[0].line())
                ));
            }
            if let Some(r) = &f.ret_refine {
                ensures.push(format!(
                    "return type refinement at line {}",
                    plain_line(r.line)
                ));
            }
            for (start, end, new) in found {
                let line = src.line_start.partition_point(|&s| s <= start);
                let from = src.line_start[line - 1];
                let to = src.chars[from..]
                    .iter()
                    .position(|c| *c == '\n')
                    .map_or(src.chars.len(), |n| from + n);
                let original = src.text(from, to).trim().to_string();
                let changed = format!("{}{new}{}", src.text(from, start), src.text(end, to))
                    .trim()
                    .to_string();
                plan.sites.push(Site {
                    function: name.clone(),
                    module: module.clone(),
                    file: file.clone(),
                    line: line as i64,
                    col: (start - from) as i64 + 1,
                    start,
                    end,
                    new,
                    original,
                    changed,
                    ensures: ensures.clone(),
                });
            }
        }
    }
    Ok(plan)
}
