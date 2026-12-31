use super::*;

const PROC_CAPTURE: &str = include_str!("../proc_capture.rs");
const PROC_TREE: &str = include_str!("../proc_tree.rs");

/// The unix `poll` wrapper of the process runtime.
fn polling() -> &'static str {
    part(
        PROC_CAPTURE,
        "    #[cfg(unix)]\n    mod polling {",
        "    #[cfg(windows)]\n    mod overlapped {",
    )
}

/// The text from `from` up to `to`; the shared runtime parts live inside the
/// process sources, so a program that only uses sockets copies them from there.
fn part(source: &'static str, from: &str, to: &str) -> &'static str {
    let start = source.find(from).expect("runtime part start");
    let end = source[start..].find(to).expect("runtime part end") + start;
    &source[start..end]
}

/// The runtime of net_connect_for / net_accept_for. `clock`: the program has
/// no process or event runtime that already declares pruv_clock.
fn net_stop_runtime(clock: bool) -> String {
    let remaining = part(
        CAPTURE,
        "    fn remaining(deadline",
        "    #[cfg(all(unix, not(target_os = \"macos\")))]",
    );
    let handles = part(
        CAPTURE,
        "    #[cfg(windows)]\n    fn wait_ms",
        "    trait CaptureSink",
    );
    let runtime = include_str!("../runtime/net_stop.rs")
        .replace("    //@polling\n", polling())
        .replace(
            "    //@handles\n",
            &format!("    #[cfg(windows)]\n{remaining}{handles}"),
        );
    if clock {
        let clock = part(
            PROC_TREE,
            "// The clock of deadlines",
            "#[cfg(unix)]\n#[allow(dead_code)]\nmod pruv_tree",
        );
        format!("{clock}{runtime}")
    } else {
        runtime
    }
}

/// The socket and event-loop preludes of a program with net_connect_for or
/// net_accept_for: the Socket keeps its Stop and every wait goes through it.
fn net_stop_prelude(mut text: String) -> String {
    const EMPTY: &str = "eof: false, buf: ::std::vec::Vec::new() }";
    text = text.replace(
        EMPTY,
        "eof: false, buf: ::std::vec::Vec::new(), stop: ::std::option::Option::None }",
    );
    let edits = [
        // the accept of the event loop builds its own Socket
        (
            "eof:false,buf:Vec::new()}",
            "eof:false,buf:Vec::new(),stop:None}",
        ),
        (
            "    buf: ::std::vec::Vec<u8>,\n}",
            "    buf: ::std::vec::Vec<u8>,\n    stop: ::std::option::Option<::std::boxed::Box<pruv_net_stop::Stop>>,\n}",
        ),
        (
            "write_all(&mut *st, data)",
            "write_all(&mut pruv_net_stop::Io { st: &mut *st, stop: s.stop.as_deref() }, data)",
        ),
        (
            "::std::io::Read::read(&mut *st, &mut b[..])",
            "::std::io::Read::read(&mut pruv_net_stop::Io { st: &mut *st, stop: s.stop.as_deref() }, &mut b[..])",
        ),
        (
            "if pruv_net_timed_out(&e) { 6 } else { 4 }",
            "pruv_net_stop::code(&e, 4)",
        ),
        (
            "if pruv_net_timed_out(&e) { 6 } else { 3 }",
            "pruv_net_stop::code(&e, 3)",
        ),
        (
            "    let ok: bool = match s.stream.as_ref() {\n        Some(st) => st.set_read_timeout(t)",
            "    if let ::std::option::Option::Some(w) = s.stop.as_mut() { w.limit = t; return s; }\n    let ok: bool = match s.stream.as_ref() {\n        Some(st) => st.set_read_timeout(t)",
        ),
        // the event loop takes over a plain blocking socket
        (
            "    let limit=match (",
            "    if let ::std::option::Option::Some(w)=s.stop.take() { if !pruv_net_stop::release(*w,&stream) { pruv_ev_fail(&mut l,2); return l; } }\n    let limit=match (",
        ),
    ];
    for (from, to) in edits {
        text = text.replace(from, to);
    }
    text
}

/// Route the socket prelude (and the event one when `ev`), the last ones
/// pushed, through the Stop runtime and append it. Other programs keep the
/// plain text.
pub(crate) fn add_net_stop(
    out: &mut Vec<String>,
    prog: &Program,
    ev: bool,
    proc: bool,
    hook: &str,
) {
    if !crate::foreign::uses_net_stop(prog) {
        return;
    }
    let from = out.len() - 1 - usize::from(ev);
    for text in &mut out[from..] {
        *text = net_stop_prelude(std::mem::take(text));
    }
    out.push(net_hooked(&net_stop_runtime(!(proc || ev)), hook));
}

/// `text` with the test-only fault line of `hook` switched on; every other `//@hook` line is dropped, so an empty or
/// unknown hook leaves no fault path at all.
pub(crate) fn net_hooked(text: &str, hook: &str) -> String {
    // A stray PRUV_NET_TEST_HOOK in a build environment must not change product code; the hook is honoured only
    // with the explicit switch PRUV_TEST_HOOKS=1 (tests/run_all.py sets both)
    let armed = std::env::var("PRUV_TEST_HOOKS").as_deref() == Ok("1");
    let mut out: Vec<String> = Vec::new();
    for line in text.split('\n') {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("//@hook ") {
            let (name, code) = match rest.find(' ') {
                Some(i) => (&rest[..i], &rest[i + 1..]),
                None => (rest, ""),
            };
            if armed && name == hook {
                out.push(format!("{}{}", &line[..line.len() - t.len()], code));
            }
            continue;
        }
        out.push(line.to_string());
    }
    out.join("\n")
}

/// The runtime of net_write_some, for a program that uses it. A socket with a
/// Stop already waits under one limit in pruv_net_stop::Io.
fn net_write_runtime(stop: bool, hook: &str) -> String {
    let mut text = include_str!("../runtime/net_write.rs").replace("    //@polling\n", polling());
    if stop {
        let edits = [
            (
                "match once(st, data) {",
                "match match s.stop.as_deref() { ::std::option::Option::Some(w) => Write::write(&mut super::pruv_net_stop::Io { st: &mut *st, stop: ::std::option::Option::Some(w) }, data), ::std::option::Option::None => once(st, data) } {",
            ),
            (
                "if pruv_net_timed_out(&e) { 6 } else { 4 }",
                "super::pruv_net_stop::code(&e, 4)",
            ),
        ];
        for (from, to) in edits {
            text = text.replace(from, to);
        }
    }
    net_hooked(&text, hook)
}

/// Append the net_write_some runtime after the socket prelude.
pub(crate) fn add_net_write(out: &mut Vec<String>, prog: &Program, hook: &str) {
    if crate::foreign::calls_any(prog, &["net_write_some"]) {
        out.push(net_write_runtime(crate::foreign::uses_net_stop(prog), hook));
    }
}

/// Append the net_readable runtime after the socket prelude.
pub(crate) fn add_net_readable(out: &mut Vec<String>, prog: &Program) {
    if crate::foreign::calls_any(prog, &["net_readable"]) {
        out.push(include_str!("../runtime/net_readable.rs").replace("    //@polling\n", polling()));
    }
}

/// The program has the builtin KeptSocket (R-6m-7), so it needs the socket runtime and the wrapper.
pub(crate) fn has_kept_socket(prog: &Program) -> bool {
    prog.types
        .iter()
        .any(|d| d.name() == crate::check::KEPT_SOCKET)
}

/// The type of a socket at rest. Appended after add_net_stop, which finds the preludes it edits by position.
pub(crate) fn add_kept_socket(out: &mut Vec<String>, prog: &Program) {
    if has_kept_socket(prog) {
        out.push(
            "#[allow(dead_code, non_camel_case_types)]\npub struct pruv_KeptSocket(pruv_Socket);\n"
                .to_string(),
        );
    }
}

impl ForeignGen {
    /// The checked wrappers of net_write_some and net_read_into. `snap`: the entry state taken in mode all;
    /// `keep`: the ensures that the buffer and EOF are unchanged.
    pub(super) fn net_count_text(
        &self,
        op: &str,
        name: &str,
        snap: &[String],
        keep: &str,
    ) -> R<String> {
        const S: &str = "pruv_Socket";
        let with = |mut body: Vec<String>, last: &str| -> Vec<String> {
            body.push(last.to_string());
            body
        };
        Ok(if op == "net_write_some" {
            let mut body = self.req_line("s.error == 0 && s.write_open", "ok(s) && open(s)");
            body.extend(snap.iter().cloned());
            body.push(format!(
                "let pruv_r: {} = pruv_net_write_some(s, data, n);",
                S
            ));
            body.extend(self.ens_line(
                "(pruv_r.error == 0 || pruv_r.error == 4 || pruv_r.error == 6 || pruv_r.error == 7) && pruv_net_wf(&pruv_r)",
                "ok(result) || err(result) == 4, 6 or 7",
            ));
            body.extend(self.ens_line(
                "0 <= *n && *n <= data.len() as i64 && (if pruv_r.error != 0 { *n == 0 } else { data.is_empty() || *n > 0 })",
                "0 <= n <= len(data); n > 0 when ok and data is not empty; n == 0 on error",
            ));
            body.extend(self.ens_line(
                &format!(
                    "pruv_r.error != 0 || (pruv_r.write_open == pruv_sw && {})",
                    keep
                ),
                "write-open, buffer and EOF preserved",
            ));
            self.fn_text(
                name,
                &format!("s: {}, data: &[u8], n: &mut i64", S),
                Some(S),
                &with(body, "pruv_r"),
            )
        } else {
            let snap_flags = snap.iter().skip(2);
            let mut body = self.req_line("s.error == 0", "ok(s)");
            body.extend(self.req_line("!dst.is_empty()", "len(dst) >= 1"));
            body.extend(snap_flags.cloned());
            body.push(format!(
                "let pruv_r: {} = pruv_net_read_into(s, dst, n);",
                S
            ));
            body.extend(self.ens_line(
                "(pruv_r.error == 0 || pruv_r.error == 3 || pruv_r.error == 6 || pruv_r.error == 7) && pruv_net_wf(&pruv_r)",
                "ok(result) || err(result) == 3, 6 or 7",
            ));
            body.extend(self.ens_line(
                "0 <= *n && *n <= dst.len() as i64 && (if pruv_r.error != 0 { *n == 0 } else { pruv_r.buf.is_empty() && pruv_r.eof == (*n == 0) && pruv_r.write_open == pruv_sw && (!pruv_se || *n == 0) })",
                "0 <= n <= len(dst); ok: eof(result) == (n == 0), empty buffer, write-open preserved; n == 0 on error",
            ));
            self.fn_text(
                name,
                &format!("s: {}, dst: &mut [u8], n: &mut i64", S),
                Some(S),
                &with(body, "pruv_r"),
            )
        })
    }

    /// The checked wrappers of net_keep and net_resume (R-6m-7): the socket goes in and out unchanged.
    pub(super) fn net_kept_text(&self, op: &str, name: &str) -> String {
        const S: &str = "pruv_Socket";
        const K: &str = "pruv_KeptSocket";
        let (param, ret, mut body) = if op == "net_keep" {
            let mut body = self.req_line("s.error != 0 || s.write_open", "ok(s) ==> open(s)");
            body.push(format!("let pruv_r: {K} = {K}(s);"));
            (format!("s: {S}"), K, body)
        } else {
            let mut body = vec![format!("let pruv_r: {S} = k.0;")];
            body.extend(self.ens_line(
                "(pruv_r.error != 0 || pruv_r.write_open) && pruv_net_wf(&pruv_r)",
                "ok(result) ==> open(result)",
            ));
            (format!("k: {K}"), S, body)
        };
        body.push("pruv_r".to_string());
        self.fn_text(name, &param, Some(ret), &body)
    }

    /// The checked wrappers of net_accept_for and net_connect_for.
    pub(super) fn net_for_text(&self, op: &str, name: &str) -> R<String> {
        const S: &str = "pruv_Socket";
        const L: &str = "pruv_Listener";
        let with = |mut body: Vec<String>, last: &str| -> Vec<String> {
            body.push(last.to_string());
            body
        };
        match op {
            "net_accept_for" => {
                let mut body = self.req_line("l.error == 0", "lok(l)");
                body.extend(self.req_line(
                    "timeout_ms >= -1 && timeout_ms <= 86400000",
                    "-1 <= timeout_ms && timeout_ms <= 86400000",
                ));
                body.push(format!(
                    "let pruv_r: {} = pruv_net_accept_for(l, timeout_ms, flag);",
                    S
                ));
                body.extend(self.ens_line(
                    "(if pruv_r.error == 0 { pruv_r.write_open } else { pruv_r.error >= 5 && pruv_r.error <= 7 }) && pruv_net_wf(&pruv_r) && pruv_r.buf.is_empty() && !pruv_r.eof",
                    "ok(result) && open(result) || 5 <= err(result) && err(result) <= 7, empty buffer, EOF false",
                ));
                Ok(self.fn_text(
                    name,
                    &format!("l: &{}, timeout_ms: i64, flag: &::pruv_fs::Cancel", L),
                    Some(S),
                    &with(body, "pruv_r"),
                ))
            }
            _ => {
                let mut body =
                    self.req_line("port >= 1 && port <= 65535", "1 <= port && port <= 65535");
                body.extend(self.req_line(
                    "timeout_ms >= -1 && timeout_ms <= 86400000",
                    "-1 <= timeout_ms && timeout_ms <= 86400000",
                ));
                body.push(format!(
                    "let pruv_r: {} = pruv_net_connect_for(host, port, timeout_ms, flag);",
                    S
                ));
                body.extend(self.ens_line(
                    "(if pruv_r.error == 0 { pruv_r.write_open } else { pruv_r.error == 1 || pruv_r.error == 2 || pruv_r.error == 6 || pruv_r.error == 7 }) && pruv_net_wf(&pruv_r) && pruv_r.buf.is_empty() && !pruv_r.eof",
                    "ok(result) && open(result) || err(result) is 1, 2, 6 or 7, empty buffer, EOF false",
                ));
                Ok(self.fn_text(
                    name,
                    "host: &str, port: i64, timeout_ms: i64, flag: &::pruv_fs::Cancel",
                    Some(S),
                    &with(body, "pruv_r"),
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every edit must still find its line in the plain preludes.
    #[test]
    fn stop_edits_apply() {
        let net = net_stop_prelude(crate::codegen::net_prelude(""));
        assert_eq!(
            net.matches("stop: ::std::option::Option::None }").count(),
            3
        );
        assert_eq!(net.matches("pruv_net_stop::Io {").count(), 3);
        assert_eq!(net.matches("pruv_net_stop::code(").count(), 3);
        assert!(net.contains("pruv_net_stop::Stop>>,"));
        assert!(net.contains("w.limit = t"));
        let ev = net_stop_prelude(crate::codegen::async_prelude(""));
        assert!(ev.contains("pruv_net_stop::release("));
        assert!(ev.contains("buf:Vec::new(),stop:None}"));
        assert!(net_stop_runtime(true).contains("mod pruv_clock"));
        assert!(net_stop_runtime(false).contains("fn wait_handles"));
        assert!(net_stop_runtime(false).contains("fn wait_ms"));
        let write = net_write_runtime(true, "");
        assert!(write.contains("super::pruv_net_stop::Io {"));
        assert!(write.contains("super::pruv_net_stop::code(&e, 4)"));
        assert!(write.contains("fn wait("));
        assert!(!write.contains("//@"));
    }
}
