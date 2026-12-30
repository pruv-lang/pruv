//! Fingerprints of post-check ASTs and the interfaces reachable from them.
use crate::{proof_cache::filtered_g9, symbolic::ProgramInput};
use pruv_core::{
    ast::{Function, Program, Return, Stmt},
    diagnostic::{line_tag, plain_line},
    modules::{debug_identities, debug_strings, sha256_hex},
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write;

pub(crate) type Key = [u8; 32];

// Callee read sites: UTF8, length forwarding, iterator callbacks, snapshot,
// contracts, sort and domain in symbolic.rs, and parallel.rs. Builtin
// shadowing reads names.
// Only the two callbacks inspect another body directly. Keep both here.
// ProgramInput::proof_facts covers resize, field lengths, sort keys and SCCs.
// Future inferred contracts must also be part of the interface.
pub(crate) fn visible_body(f: &Function) -> Option<&Return> {
    match f.body.as_slice() {
        [Stmt::Return(r)] => Some(r),
        _ => None,
    }
}

fn lowered_line(name: &str) -> Option<(usize, i64, usize)> {
    let (family, rest) = name.strip_prefix("__pruv_")?.split_once('_')?;
    let (role, position) = rest.split_once('_')?;
    if !matches!(
        (family, role),
        (
            "for",
            "i" | "r" | "end" | "end2" | "start" | "char" | "h" | "lo"
        ) | ("split", "hi" | "next" | "pat")
            | ("push", "start" | "text")
    ) {
        return None;
    }
    let (line, _) = position.split_once('_')?;
    Some((name.len() - position.len(), line.parse().ok()?, line.len()))
}

fn norm(text: &str, owner: i64) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut start = 0;
    let mut reveal = false;
    let mut elem_fields = 0u8;
    debug_strings(text, |r| {
        positions(text, start, r.start, reveal, owner, &mut out, &mut copied);
        let before = &text[..r.start];
        // elem_refine is (lo, hi, description). Keep the two bounds verbatim.
        if before.ends_with(" elem_refine: Some((") {
            elem_fields = 3;
        }
        if elem_fields == 1 || before.ends_with(" origin_what: Some(") {
            // refine.rs writes a plain line into the diagnostic. Preserve
            // relative differences used for duplicate suppression.
            let description = &text[r.start + 1..r.end - 1];
            let body = description.strip_suffix(')').unwrap_or(description);
            if let Some((_, digits)) = body.rsplit_once("line ") {
                if let Ok(line) = digits.parse::<u32>() {
                    let index = r.start + 1 + body.len() - digits.len();
                    out.push_str(&text[copied..index]);
                    write!(out, "@{}", i64::from(line) - plain_line(owner)).unwrap();
                    copied = index + digits.len();
                }
            }
        } else if before.ends_with(" name: ")
            || before.ends_with(" counter: ")
            || before.ends_with(" var: ")
        {
            // Preserve role, column and pattern index in lowered locals.
            let name = &text[r.start + 1..r.end - 1];
            if let Some((offset, line, width)) = lowered_line(name) {
                if line >= 0 && line_tag(line) == line_tag(owner) {
                    let index = r.start + 1 + offset;
                    out.push_str(&text[copied..index]);
                    write!(out, "@{}", plain_line(line) - plain_line(owner)).unwrap();
                    copied = index + width;
                }
            }
        }
        elem_fields = elem_fields.saturating_sub(1);
        reveal = before.ends_with("reveal: Some((");
        start = r.end;
    });
    positions(
        text,
        start,
        text.len(),
        reveal,
        owner,
        &mut out,
        &mut copied,
    );
    out.push_str(&text[copied..]);
    out
}

// Only rewrite allowlisted position fields outside Debug string literals.
// In particular, fill_range is semantic data, even though it looks like a position.
fn positions(
    text: &str,
    start: usize,
    end: usize,
    reveal: bool,
    owner: i64,
    out: &mut String,
    copied: &mut usize,
) {
    let part = &text[start..end];
    let first = (reveal && part.starts_with(", ")).then_some(2);
    let fields = part.match_indices(": ").filter_map(|(i, _)| {
        let field = part[..i]
            .rsplit_once(' ')
            .map_or(&part[..i], |(_, name)| name);
        match field {
            "line" => Some(i + 2),
            "mode_pos" | "try_pos" | "reveal_scope" if part[i + 2..].starts_with("Some((") => {
                Some(i + 8)
            }
            _ => None,
        }
    });
    for offset in first.into_iter().chain(fields) {
        let index = start + offset;
        let value = &text[index..end];
        let n = value
            .bytes()
            .take_while(|b| b.is_ascii_digit() || *b == b'-')
            .count();
        let Ok(line) = value[..n].parse::<i64>() else {
            continue;
        };
        out.push_str(&text[*copied..index]);
        if line >= 0 && line_tag(line) == line_tag(owner) {
            write!(out, "@{}", plain_line(line) - plain_line(owner)).unwrap();
        } else {
            write!(out, "#{line}").unwrap();
        }
        *copied = index + n;
    }
}

#[derive(Default)]
struct Names {
    quoted: HashMap<String, Vec<usize>>,
    raw: HashMap<String, Vec<usize>>,
}
impl Names {
    fn add(&mut self, name: &str, kind: &str, id: usize) {
        for value in [name.to_owned(), format!("{kind}:{name}")] {
            self.quoted
                .entry(format!("{value:?}"))
                .or_default()
                .push(id);
            self.raw.entry(value).or_default().push(id);
        }
    }
    fn edges(&self, text: &str) -> Vec<usize> {
        let mut edges = BTreeSet::new();
        debug_identities(text, |token, quoted| {
            let map = if quoted { &self.quoted } else { &self.raw };
            if let Some(ids) = map.get(token) {
                edges.extend(ids.iter().copied())
            }
        });
        edges.into_iter().collect()
    }
}
struct Item<'a> {
    name: &'a str,
    line: String,
    edges: Vec<usize>,
}
fn iface(f: &Function, full: &str) -> String {
    if visible_body(f).is_some() {
        return full.to_owned();
    }
    let mut signature = f.clone();
    signature.body.clear();
    norm(&format!("{signature:?}"), f.line)
}

pub(crate) fn keys(
    prog: &Program,
    shared: &ProgramInput<'_>,
    prefix: &str,
    infer: bool,
    g9model: bool,
) -> Vec<Key> {
    let loop_lines = pruv_core::foreign::proof_key_lines(prog);
    let mut names = Names::default();
    let mut known = HashSet::new();
    for (i, f) in prog.functions.iter().enumerate() {
        names.add(&f.name, "fn", i);
        known.insert(f.name.as_str());
    }
    for (i, d) in prog.types.iter().enumerate() {
        names.add(d.name(), "type", prog.functions.len() + i);
        known.insert(d.name());
    }
    let mut items = Vec::new();
    let mut roots = Vec::new();
    for f in &prog.functions {
        let full = norm(&format!("{f:?}"), f.line);
        let signature = iface(f, &full);
        roots.push((sha256_hex(full.as_bytes()), names.edges(&full)));
        items.push(Item {
            name: &f.name,
            edges: names.edges(&signature),
            line: format!(
                "F {}\0{}\0{}\n",
                f.name,
                sha256_hex(signature.as_bytes()),
                shared.proof_facts(f)
            ),
        });
    }
    for d in &prog.types {
        let full = norm(&format!("{d:?}"), d.line());
        items.push(Item {
            name: d.name(),
            edges: names.edges(&full),
            line: format!("T {}\0{}\n", d.name(), sha256_hex(full.as_bytes())),
        });
    }
    roots
        .into_iter()
        .enumerate()
        .map(|(i, (digest, mut stack))| {
            let f = &prog.functions[i];
            let mut seen = HashSet::new();
            stack.push(i);
            while let Some(id) = stack.pop() {
                if seen.insert(id) {
                    stack.extend_from_slice(&items[id].edges);
                }
            }
            let mut order: Vec<_> = seen.iter().copied().collect();
            order.sort_unstable_by_key(|&j| (j >= prog.functions.len(), items[j].name, j));
            let mut hash = Sha256::new();
            hash.update(b"pruv-fn-proof 1\n");
            hash.update(prefix);
            hash.update(format!(
                "mode infer={} explicit={} g9prog={} g9model={}\nself {}\0{digest}\n",
                infer as u8,
                (line_tag(f.line) != 0) as u8,
                prog.g9.is_some() as u8,
                g9model as u8,
                f.name
            ));
            // ghost handles anywhere in the program change the encoding of every application
            if prog.has_ghost_handles() {
                hash.update(b"ghost handles\n");
            }
            hash.update(&loop_lines);
            for j in order {
                hash.update(&items[j].line);
            }
            let meta = filtered_g9(prog, &known, |n| {
                names
                    .raw
                    .get(n)
                    .is_some_and(|ids| ids.iter().any(|id| seen.contains(id)))
            });
            hash.update(format!("g9 {meta}\n"));
            hash.finalize().into()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(src: &str, infer: bool) -> Vec<Key> {
        let p = pruv_core::parser::parse_source(src).unwrap();
        keys(&p, &ProgramInput::new(&p), "test", infer, false)
    }
    const SOURCE: &str = "fn g(x: i64) -> i64 ensures result == x { let y: i64 = x; return y; }
fn f(x: i64) -> i64 { return g(x); }
fn h() -> i64 { return 0; }";
    #[test]
    fn dependencies() {
        let a = parse(SOURCE, false);
        assert_eq!(a, parse(SOURCE, false));
        assert_eq!(a, parse(&format!("\n\n{SOURCE}"), false));
        let b = parse(&SOURCE.replace("return y", "return x"), false);
        assert_ne!(a[0], b[0]);
        assert_eq!(a[1..], b[1..]);
        let b = parse(&SOURCE.replace("result == x", "result >= x"), false);
        assert_ne!(a[0], b[0]);
        assert_ne!(a[1], b[1]);
        assert_eq!(a[2], b[2]);
        assert!(a.iter().zip(parse(SOURCE, true)).all(|(x, y)| *x != y));
        let cb = SOURCE.replace("let y: i64 = x; return y", "return x");
        assert_ne!(
            parse(&cb, false)[1],
            parse(&cb.replace("return x", "return 0"), false)[1]
        );
    }
    #[test]
    fn ghost_fields_are_part_of_the_interface() {
        let src = "trusted rust type H = \"::std::ext::H\" ghost { fed: [u8] };
fn f(inout h: H) -> () {}
fn g() -> i64 { return 0; }";
        let a = parse(src, false);
        let b = parse(&src.replace("fed: [u8]", "seen: [u8]"), false);
        assert_ne!(a[0], b[0]);
        assert_eq!(a[1], b[1]);
        // adding the first ghost handle changes how every application is encoded
        let plain = parse(&src.replace(" ghost { fed: [u8] }", ""), false);
        assert_ne!(a[1], plain[1]);
    }
    #[test]
    fn types_and_names() {
        let src = "struct S { x: i64 } fn f(s: S) -> i64 { return s.x; }";
        assert_ne!(
            parse(src, false),
            parse(&src.replacen("i64", "u64", 1), false)
        );
        let call = "fn f(s: [i64]) -> i64 { return len(s); }";
        assert_ne!(
            parse(call, false)[0],
            parse(
                &format!("{call} fn len(s: [i64]) -> i64 {{ return 0; }}"),
                false
            )[0]
        );
    }
    #[test]
    fn nested_type_edges_and_encoding_modes() {
        let mut names = Names::default();
        names.add("S", "type", 0);
        names.add("crate::T", "type", 1);
        assert_eq!(names.edges(r#""Fn(Option<S>)->crate::T""#), vec![0, 1]);
        let mut p = pruv_core::parser::parse_source(SOURCE).unwrap();
        let plain = parse(SOURCE, false);
        let fixed = keys(&p, &ProgramInput::new(&p), "test", false, true);
        assert!(plain.iter().zip(&fixed).all(|(a, b)| a != b));
        p.g9 = Some(Default::default());
        let metadata = keys(&p, &ProgramInput::new(&p), "test", false, true);
        assert!(fixed.iter().zip(metadata).all(|(a, b)| *a != b));
    }

    #[test]
    fn resize() {
        let src = "fn g(inout v: Vec<i64>) -> () { let n: i64 = len(v); return; }
 fn f(inout v: Vec<i64>) -> () { g(inout v); return; }";
        let changed = src.replace("let n: i64 = len(v);", "vec_clear::<i64>(inout v);");
        let mut caller = Vec::new();
        for (text, resized) in [(src, false), (changed.as_str(), true)] {
            let mut p = pruv_core::parser::parse_source(text).unwrap();
            pruv_core::check::check(&mut p).unwrap();
            let facts = pruv_core::check::length_changing_params(&p);
            assert_eq!(facts.contains(&("g".to_string(), 0)), resized);
            caller.push(keys(&p, &ProgramInput::new(&p), "test", false, false)[1]);
        }
        assert_ne!(caller[0], caller[1]);
    }
    #[test]
    fn positions_only() {
        let lowered = r#"{ name: "__pruv_split_pat_9_3_2", counter: "__pruv_for_i_8_4", path: "__pruv_for_i_8_4" }"#;
        assert_eq!(
            norm(lowered, 7),
            r#"{ name: "__pruv_split_pat_@2_3_2", counter: "__pruv_for_i_@1_4", path: "__pruv_for_i_8_4" }"#
        );
        assert_eq!(norm(lowered, 1 << 32), lowered);
        assert_eq!(
            norm(
                r#"line: 5, "line: 5", fill_range: Some((2, 3)), reveal: Some(("x", 7, 8)), mode_pos: Some((9, 2))"#,
                5
            ),
            r#"line: @0, "line: 5", fill_range: Some((2, 3)), reveal: Some(("x", @2, 8)), mode_pos: Some((@4, 2))"#
        );
    }
}
