//! Apply the shared inline policy to generated LLVM function bodies.
use crate::shared_tables::inline_policy::{INLINE_BUDGET, INLINE_SMALL};

struct Candidate {
    header: usize,
    token: String,
    size: u64,
}

pub(crate) fn llvm_inline(text: String) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut fns = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if !line.starts_with("define internal ")
            || !line.ends_with(" {")
            || line.contains("alwaysinline")
        {
            continue;
        }
        let Some((_, symbol)) = line.split_once('@') else {
            continue;
        };
        let Some((name, _)) = symbol.split_once('(') else {
            continue;
        };
        if !name.ends_with("__pruv_body") {
            continue;
        }
        let Some(size) = lines[i + 1..].iter().position(|line| *line == "}") else {
            continue;
        };
        fns.push(Candidate {
            header: i,
            token: format!("@{name}("),
            size: size.max(1) as u64,
        });
    }
    if fns.is_empty() {
        return text;
    }

    let nf = fns.len();
    let mut index = std::collections::HashMap::<&str, Vec<usize>>::new();
    for (v, f) in fns.iter().enumerate() {
        index.entry(&f.token).or_default().push(v);
    }
    let mut sites = vec![0u64; nf];
    let mut counts = vec![std::collections::BTreeMap::<usize, u64>::new(); nf];
    let (mut first, mut next) = (0, 0);
    for (i, line) in lines.iter().enumerate() {
        if *line == "}" {
            first = next;
            continue;
        }
        // Count literal @name( occurrences anywhere, including wrappers and comments.
        // Only definitions whose body contains this line contribute outgoing edges.
        for part in line.split_inclusive('(') {
            for (start, _) in part.match_indices('@') {
                let Some(targets) = index.get(&part[start..]) else {
                    continue;
                };
                for &w in targets {
                    if i != fns[w].header {
                        sites[w] += 1;
                    }
                    for row in &mut counts[first..next] {
                        *row.entry(w).or_default() += 1;
                    }
                }
            }
        }
        if next < nf && fns[next].header == i {
            next += 1;
        }
    }
    let mut edges: Vec<Vec<(usize, u64)>> = counts
        .into_iter()
        .map(|row| row.into_iter().collect())
        .collect();
    let mut rec = vec![false; nf];
    for v in 0..nf {
        let mut seen = vec![false; nf];
        let mut todo: Vec<usize> = edges[v].iter().map(|e| e.0).collect();
        while let Some(w) = todo.pop() {
            if w == v {
                rec[v] = true;
                break;
            }
            if !seen[w] {
                seen[w] = true;
                todo.extend(edges[w].iter().map(|e| e.0));
            }
        }
    }
    for v in 0..nf {
        if rec[v] {
            edges[v].retain(|&(w, _)| !rec[w]);
        }
    }
    // Evaluate the remaining DAG in post-order (iterative, call chains can be deep).
    let mut done = rec;
    let mut incl = vec![0u64; nf];
    let mut always = vec![false; nf];
    for root in 0..nf {
        if done[root] {
            continue;
        }
        let mut stack: Vec<(usize, usize)> = vec![(root, 0)];
        while let Some(&(v, k)) = stack.last() {
            if k < edges[v].len() {
                stack.last_mut().unwrap().1 = k + 1;
                let w = edges[v][k].0;
                if !done[w] {
                    stack.push((w, 0));
                }
                continue;
            }
            stack.pop();
            done[v] = true;
            let mut tot = fns[v].size;
            for &(w, c) in &edges[v] {
                if always[w] {
                    tot = tot.saturating_add(c.saturating_mul(incl[w]));
                }
            }
            incl[v] = tot;
            let calls = sites[v];
            always[v] = tot <= INLINE_SMALL
                || calls == 1
                || (calls >= 2 && tot.saturating_mul(calls - 1) <= INLINE_BUDGET);
        }
    }

    let mut output: Vec<_> = lines.into_iter().map(str::to_owned).collect();
    for (v, f) in fns.iter().enumerate() {
        if always[v] {
            let header = &mut output[f.header];
            header.truncate(header.len() - 2);
            header.push_str(" alwaysinline {");
        }
    }
    output.join("\n")
}

/// Every `@name` / `@"name"` in the module text that is the whole symbol (calls, the define, address uses, text in
/// comments or strings alike), so a callee with any use beyond the define and the two entry calls is counted above 3.
fn mentions(text: &str, name: &str) -> usize {
    let token = format!("@{name}");
    let bare = text
        .match_indices(&token)
        .filter(|(i, _)| {
            !text[i + token.len()..]
                .starts_with(|c: char| c.is_ascii_alphanumeric() || "_.$-".contains(c))
        })
        .count();
    bare + text.matches(&format!("@\"{name}\"")).count()
}

/// The callee of a call instruction line (`[%x = ][tail |musttail |notail ]call ... @name(`), None for any other
/// line (a trailing comment or text after another instruction is no call).
fn call_target(line: &str) -> Option<&str> {
    let mut code = line.trim_start();
    if code.starts_with('%') {
        code = code.split_once(" = ")?.1;
    }
    for kind in ["tail ", "musttail ", "notail "] {
        code = code.strip_prefix(kind).unwrap_or(code);
    }
    let code = code.strip_prefix("call ")?;
    let code = code.split(';').next()?;
    let (_, sym) = code.split_once('@')?;
    sym.split_once('(').map(|(callee, _)| callee)
}

/// LGD5-S1: in a native object (`--emit obj`, no LTO across the host boundary) the raw `pruv_abi_f` and its
/// `pruv_abi_f__typed` twin both inline the same entry (`f__pruv_entry` or `f__pruv_body`), so the object holds two
/// copies of it. When that internal callee is called from exactly those two entries and is larger than INLINE_SMALL
/// (counting every alwaysinline body it inlines, per call site), it becomes `noinline`: one copy, each entry keeps
/// its own checks and handoff and calls it. LLVM text output (`--emit ll`, the LTO input) is not changed by this pass.
/// Module text outside what pruvc writes (a string constant spanning lines, attribute groups on the callee, other
/// linkage) is left as it is.
pub fn one_entry_body(text: String) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    // a string constant spanning lines could hold text that looks like a define; pruvc writes none
    if lines.iter().any(|l| l.matches('"').count() % 2 == 1) {
        return text;
    }
    // name -> (header line index, body line count)
    let mut defs: std::collections::HashMap<&str, (usize, usize)> =
        std::collections::HashMap::new();
    for (i, line) in lines.iter().enumerate() {
        if !line.starts_with("define ") || !line.ends_with(" {") {
            continue;
        }
        let Some((_, symbol)) = line.split_once('@') else {
            continue;
        };
        let Some((name, _)) = symbol.split_once('(') else {
            continue;
        };
        let Some(size) = lines[i + 1..].iter().position(|line| *line == "}") else {
            continue;
        };
        defs.insert(name, (i, size));
    }
    let calls = |name: &str| -> Vec<&str> {
        let Some(&(h, n)) = defs.get(name) else {
            return Vec::new();
        };
        lines[h + 1..h + 1 + n]
            .iter()
            .filter_map(|l| call_target(l))
            .collect()
    };
    let entry_callees = |name: &str| -> Vec<&str> {
        calls(name)
            .into_iter()
            .filter(|c| c.ends_with("__pruv_entry") || c.ends_with("__pruv_body"))
            .collect()
    };
    let inline_header = |h: usize| {
        let line = lines[h];
        let tail = line.rsplit_once(')').map_or("", |(_, t)| t);
        line.ends_with(" alwaysinline {") && !tail.contains('#')
    };
    // inclusive size: own lines plus, per call site, the inclusive size of each alwaysinline callee
    fn incl<'a>(
        name: &'a str,
        defs: &std::collections::HashMap<&'a str, (usize, usize)>,
        calls: &dyn Fn(&'a str) -> Vec<&'a str>,
        inline: &dyn Fn(usize) -> bool,
        path: &mut Vec<&'a str>,
    ) -> u64 {
        let Some(&(_, n)) = defs.get(name) else {
            return 0;
        };
        if path.contains(&name) {
            return u64::MAX; // a cycle: treat as large
        }
        path.push(name);
        let mut total = n as u64;
        for c in calls(name) {
            if defs.get(c).is_some_and(|&(ch, _)| inline(ch)) {
                total = total.saturating_add(incl(c, defs, calls, inline, path));
            }
        }
        path.pop();
        total
    }
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    for (&typed, _) in defs.iter().filter(|(n, _)| n.ends_with("__typed")) {
        let raw = &typed[..typed.len() - "__typed".len()];
        if !defs.contains_key(raw) {
            continue;
        }
        let (t, r) = (entry_callees(typed), entry_callees(raw));
        let [shared] = t.as_slice() else { continue };
        if r.as_slice() != [*shared] {
            continue;
        }
        // a callee that is only declared here (or whose header this scan did not parse) is left as it is
        let Some(&(h, _)) = defs.get(shared) else {
            continue;
        };
        let local =
            lines[h].starts_with("define internal ") || lines[h].starts_with("define private ");
        if !local || mentions(&text, shared) != 3 || !inline_header(h) {
            continue; // the define plus the two entry calls only (any other use, address or text keeps it inline)
        }
        if incl(shared, &defs, &calls, &inline_header, &mut Vec::new()) <= INLINE_SMALL {
            continue;
        }
        let header = &lines[h][..lines[h].len() - " alwaysinline {".len()];
        out[h] = format!("{header} noinline {{");
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_entry_body_shares_large_entry_only() {
        let big = "  %x = add i64 0, 0\n".repeat(INLINE_SMALL as usize + 1);
        let ir = format!(
            "define internal i64 @f__pruv_body(i64 %a) alwaysinline {{\n{big}  ret i64 %a\n}}\n\
             define i64 @pruv_abi_f(i64 %a) {{\nentry:\n  %r = call i64 @f__pruv_body(i64 %a)\n  ret i64 %r\n}}\n\
             define i64 @pruv_abi_f__typed(i64 %a) alwaysinline {{\nentry:\n  %r = call i64 @f__pruv_body(i64 %a)\n  ret i64 %r\n}}\n\
             define internal i64 @g__pruv_body(i64 %a) alwaysinline {{\n  ret i64 %a\n}}\n\
             define i64 @pruv_abi_g(i64 %a) {{\nentry:\n  %r = call i64 @g__pruv_body(i64 %a)\n  ret i64 %r\n}}\n\
             define i64 @pruv_abi_g__typed(i64 %a) alwaysinline {{\nentry:\n  %r = call i64 @g__pruv_body(i64 %a)\n  ret i64 %r\n}}\n"
        );
        let out = one_entry_body(ir.clone());
        assert_eq!(
            out,
            ir.replacen(
                "@f__pruv_body(i64 %a) alwaysinline {",
                "@f__pruv_body(i64 %a) noinline {",
                1
            )
        );
    }

    fn pair(callee_def: &str, extra: &str) -> String {
        format!(
            "{callee_def}{extra}\
             define i64 @pruv_abi_f(i64 %a) {{\nentry:\n  %r = call i64 @f__pruv_body(i64 %a)\n  ret i64 %r\n}}\n\
             define i64 @pruv_abi_f__typed(i64 %a) alwaysinline {{\nentry:\n  %r = call i64 @f__pruv_body(i64 %a)\n  ret i64 %r\n}}\n"
        )
    }

    // GAPFIX-14c2 audit: a callee that is only declared is left as it is (no panic)
    #[test]
    fn one_entry_body_declared_callee() {
        let ir = pair("declare i64 @f__pruv_body(i64)\n", "");
        assert_eq!(one_entry_body(ir.clone()), ir);
    }

    // GAPFIX-14c2 audit: only the header's own trailing attribute is rewritten (a parameter name may hold the text)
    #[test]
    fn one_entry_body_rewrites_header_tail_only() {
        let big = "  %x = add i64 0, 0\n".repeat(INLINE_SMALL as usize + 1);
        let def = format!("define internal i64 @f__pruv_body(i64 %\"p alwaysinline {{\") alwaysinline {{\n{big}  ret i64 %\"p alwaysinline {{\"\n}}\n");
        let ir = pair(&def, "");
        let want = ir.replacen("\") alwaysinline {\n", "\") noinline {\n", 1);
        assert_eq!(one_entry_body(ir), want);
    }

    // GAPFIX-14c2 audit: comment "calls", address uses and text mentions keep the callee inline
    #[test]
    fn one_entry_body_other_uses_keep_inline() {
        let big = "  %x = add i64 0, 0\n".repeat(INLINE_SMALL as usize + 1);
        let def = format!(
            "define internal i64 @f__pruv_body(i64 %a) alwaysinline {{\n{big}  ret i64 %a\n}}\n"
        );
        for extra in [
            "@p = global ptr @f__pruv_body\n",
            "; @f__pruv_body(\n",
            "!0 = !{!\"@f__pruv_body(\"}\n",
        ] {
            let ir = pair(&def, extra);
            assert_eq!(one_entry_body(ir.clone()), ir, "{extra}");
        }
        // two comment-only "calls" in plain functions named like a raw/typed pair are no pair
        let ir = format!("{def}define void @h() {{\n  ; call i64 @f__pruv_body(i64 0)\n  ret void\n}}\n\
                          define void @h__typed() {{\n  ; call i64 @f__pruv_body(i64 0)\n  ret void\n}}\n");
        assert_eq!(one_entry_body(ir.clone()), ir);
    }

    // GAPFIX-14c2 fix check: quoted uses, trailing comment "calls", other linkage, attribute groups and multi-line
    // strings keep the module as it is
    #[test]
    fn one_entry_body_leaves_foreign_text() {
        let big = "  %x = add i64 0, 0\n".repeat(INLINE_SMALL as usize + 1);
        let def = format!(
            "define internal i64 @f__pruv_body(i64 %a) alwaysinline {{\n{big}  ret i64 %a\n}}\n"
        );
        let ir = pair(&def, "@p = global ptr @\"f__pruv_body\"\n");
        assert_eq!(one_entry_body(ir.clone()), ir);
        let ir = pair(&def, "").replace(
            "  %r = call i64 @f__pruv_body(i64 %a)\n  ret i64 %r",
            "  ret i64 %a ; call i64 @f__pruv_body(i64 %a)",
        );
        assert_eq!(one_entry_body(ir.clone()), ir);
        let ir = pair(
            &def.replace("define internal", "define available_externally"),
            "",
        );
        assert_eq!(one_entry_body(ir.clone()), ir);
        let ir = pair(
            &def.replace("(i64 %a) alwaysinline {", "(i64 %a) #0 alwaysinline {"),
            "attributes #0 = { alwaysinline }\n",
        );
        assert_eq!(one_entry_body(ir.clone()), ir);
        let ir = format!("@msg = constant [3 x i8] c\"a\n{}\"\n", pair(&def, ""));
        assert_eq!(one_entry_body(ir.clone()), ir);
    }

    // GAPFIX-14c2 fix check: an alwaysinline helper called twice counts twice, whatever its name
    #[test]
    fn one_entry_body_counts_call_sites() {
        let def = "define internal i64 @f__pruv_body(i64 %a) alwaysinline {\n  %b = call i64 @helper(i64 %a)\n  %c = call i64 @helper(i64 %b)\n  ret i64 %c\n}\n\
                   define internal i64 @helper(i64 %a) alwaysinline {\n  %x = add i64 %a, 1\n  %y = add i64 %x, 1\n  %z = add i64 %y, 1\n  ret i64 %z\n}\n";
        let ir = pair(def, "");
        assert_eq!(
            one_entry_body(ir.clone()),
            ir.replacen(
                "@f__pruv_body(i64 %a) alwaysinline {",
                "@f__pruv_body(i64 %a) noinline {",
                1
            )
        );
    }

    // GAPFIX-14c2 audit: the size counts alwaysinline bodies at every depth
    #[test]
    fn one_entry_body_counts_nested_inline_bodies() {
        let big = "  %x = add i64 0, 0\n".repeat(INLINE_SMALL as usize + 1);
        let def = format!(
            "define internal i64 @f__pruv_body(i64 %a) alwaysinline {{\n  %r = call i64 @m__pruv_body(i64 %a)\n  ret i64 %r\n}}\n\
             define internal i64 @m__pruv_body(i64 %a) alwaysinline {{\n  %r = call i64 @l__pruv_body(i64 %a)\n  ret i64 %r\n}}\n\
             define internal i64 @l__pruv_body(i64 %a) alwaysinline {{\n{big}  ret i64 %a\n}}\n"
        );
        let ir = pair(&def, "");
        assert_eq!(
            one_entry_body(ir.clone()),
            ir.replacen(
                "@f__pruv_body(i64 %a) alwaysinline {",
                "@f__pruv_body(i64 %a) noinline {",
                1
            )
        );
    }

    #[test]
    fn llvm_inline_small_and_recursive() {
        let ir = "define internal void @small__pruv_body() {\n  ret void\n}\n\
                  define internal void @recursive__pruv_body() {\n  call void @recursive__pruv_body()\n  ret void\n}\n";
        let actual = llvm_inline(ir.into());
        assert_eq!(
            actual,
            ir.replace(
                "@small__pruv_body() {",
                "@small__pruv_body() alwaysinline {"
            )
        );
    }

    #[test]
    fn llvm_inline_counts_calls_and_callee_size() {
        let large = "  ret void\n".repeat(INLINE_BUDGET as usize);
        let ir = format!(
            "define internal void @callee__pruv_body() {{\n{large}}}\n\
             define internal void @caller__pruv_body() {{\n  call void @callee__pruv_body()\n}}\n\
             define void @entry() {{\n  call void @caller__pruv_body()\n  call void @caller__pruv_body()\n}}\n"
        );
        assert_eq!(
            llvm_inline(ir.clone()),
            ir.replace(
                "@callee__pruv_body() {",
                "@callee__pruv_body() alwaysinline {"
            )
        );
    }
}

/// GAPFIX-14c3 audit: a .ll whose every line ends in CRLF (a Windows checkout of LF text) as LF text; any other text
/// (LF, or a lone CR / CRLF inside a quoted constant of an LF file) is returned unchanged
pub fn lf_text(text: String) -> String {
    let crlf = text.matches("\r\n").count();
    if crlf > 0 && crlf == text.matches('\n').count() {
        text.replace("\r\n", "\n")
    } else {
        text
    }
}

#[cfg(test)]
mod lf_text_tests {
    #[test]
    fn lf_text_only_rewrites_all_crlf_text() {
        assert_eq!(super::lf_text("a\r\nb\r\n".into()), "a\nb\n");
        // an LF file whose quoted constant holds a CR LF pair keeps it (the constant's byte count is in its type)
        let ir =
            "@s = constant [4 x i8] c\"A\r\nB\"\ndefine void @f() {\n  ret void\n}\n".to_string();
        assert_eq!(super::lf_text(ir.clone()), ir);
    }
}
