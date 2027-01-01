//! Planted bugs (`pruvc mutants`): where a small bug can be written into a function body, as a text edit of the
//! source. The operators are those of `bench/mutate.py`. Positions come from the parsed program, and each one is
//! checked against the source token at that position, so a string, a comment, a contract clause, an `assert` or
//! code the parser made up (a `for` loop's step) is never edited.

use crate::ast::{ChildMode, Expr, Function, Item, LitKind, Program, Stmt, TypeDecl};
use crate::diagnostic::plain_line;
use crate::lexer::{lex_tagged, Kind, Tok};
use crate::modules::G4;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// One planted bug: replace `chars[start..end]` of the normalized text of `file` with `new`.
pub struct Site {
    pub function: String,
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

pub struct Plan {
    pub sites: Vec<Site>,
    /// Functions with a body that contracts apply: their bodies are part of the specification and are not edited.
    pub spec_functions: Vec<String>,
}

struct Source {
    chars: Vec<char>,
    toks: Vec<Tok>,
    /// (line, col) -> token index
    at: HashMap<(i64, i64), usize>,
    line_start: Vec<usize>,
}

impl Source {
    fn read(path: &Path) -> Result<Source, String> {
        let chars = read_normalized(path)?;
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

/// The text the parser sees (universal newlines).
pub fn read_normalized(path: &Path) -> Result<Vec<char>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .collect())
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
            out.insert(short_name(&c.name).to_string());
        }
    });
}

fn each_stmt<'a>(stmts: &'a [Stmt], visit: &mut dyn FnMut(&'a Stmt)) {
    for s in stmts {
        visit(s);
        match s {
            Stmt::If(x) => {
                each_stmt(&x.then, visit);
                each_stmt(&x.els, visit);
            }
            Stmt::While(x) => each_stmt(&x.body, visit),
            Stmt::ForMap(x) => each_stmt(&x.body, visit),
            Stmt::Match(x) => {
                for a in &x.arms {
                    each_stmt(&a.body, visit);
                }
                each_stmt(&x.els, visit);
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
            Expr::Call(c) if lemmas.contains(short_name(&c.name)) => vec![],
            e => vec![e],
        },
        Stmt::Match(x) => vec![&x.scrutinee],
        Stmt::Par(x) => x.calls.iter().collect(),
        Stmt::ParFor(x) => x.exprs().collect(),
        Stmt::Assert(_) | Stmt::Break(_) | Stmt::Continue(_) => vec![],
    }
}

/// Short names of the functions whose bodies a contract depends on: applied in a contract, directly or through
/// another such function.
fn spec_names(prog: &Program) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    for f in &prog.functions {
        let contracts = f
            .requires
            .iter()
            .chain(&f.ensures)
            .chain(&f.decreases)
            .chain(&f.cost);
        for e in contracts {
            calls(e, &mut seen);
        }
        each_stmt(&f.body, &mut |s| match s {
            Stmt::Assert(a) => calls(&a.cond, &mut seen),
            Stmt::Let(l) if l.ghost => calls(&l.value, &mut seen),
            Stmt::While(w) => {
                for e in w.invariants.iter().chain([&w.decreases]) {
                    calls(e, &mut seen);
                }
            }
            Stmt::ForMap(m) => {
                for e in &m.invariants {
                    calls(e, &mut seen);
                }
            }
            _ => {}
        });
    }
    for t in &prog.types {
        if let TypeDecl::Struct(s) = t {
            for e in &s.invariants {
                calls(e, &mut seen);
            }
        }
    }
    // a pred or lemma is specification itself, and what any specification function calls is specification too
    let mut todo: Vec<String> = seen.iter().cloned().collect();
    for f in prog.functions.iter().filter(|f| f.pred || f.lemma) {
        todo.push(short_name(&f.name).to_string());
    }
    while let Some(name) = todo.pop() {
        for f in prog
            .functions
            .iter()
            .filter(|f| short_name(&f.name) == name)
        {
            let mut inner = BTreeSet::new();
            each_stmt(&f.body, &mut |s| {
                for e in code_exprs(s, &HashSet::new()) {
                    calls(e, &mut inner);
                }
            });
            for n in inner {
                if seen.insert(n.clone()) {
                    todo.push(n);
                }
            }
        }
    }
    seen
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

/// Every planted bug of the program's own package, in file and source order. `root` is the input file.
pub fn plan(prog: &Program, g4: Option<&G4>, root: &Path) -> Result<Plan, String> {
    // (file, function indices, module path)
    let mut files: Vec<(PathBuf, Vec<usize>, String)> = Vec::new();
    match g4 {
        None => files.push((
            root.to_path_buf(),
            (0..prog.functions.len()).collect(),
            String::new(),
        )),
        Some(g) => {
            for m in g.modules.iter().filter(|m| m.pkg.is_none()) {
                let Some(path) = &m.src_path else { continue };
                let fns = m
                    .items
                    .iter()
                    .filter_map(|i| match i {
                        Item::Fn(i) => Some(*i),
                        Item::Ty(_) => None,
                    })
                    .collect();
                files.push((path.clone(), fns, m.path.join("::")));
            }
        }
    }
    let spec = spec_names(prog);
    let lemmas: HashSet<&str> = prog
        .functions
        .iter()
        .filter(|f| f.lemma)
        .map(|f| short_name(&f.name))
        .collect();
    let mut plan = Plan {
        sites: Vec::new(),
        spec_functions: Vec::new(),
    };
    for (file, fns, module) in files {
        let src = Source::read(&file)?;
        for i in fns {
            let f = &prog.functions[i];
            if f.pred || f.lemma || f.foreign.is_some() {
                continue;
            }
            let name = if module.is_empty() {
                f.name.clone()
            } else {
                format!("{module}::{}", f.name)
            };
            if spec.contains(short_name(&f.name)) {
                plan.spec_functions.push(name);
                continue;
            }
            let mut found = Vec::new();
            each_stmt(&f.body, &mut |s| {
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
            // a parser copy of an expression (an or-pattern arm) names the same edit twice
            found.sort();
            found.dedup();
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
