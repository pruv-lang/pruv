use super::*;

const PROC_CAPTURE: &str = include_str!("../proc_capture.rs");
const PROC_TREE: &str = include_str!("../proc_tree.rs");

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
    let polling = part(
        PROC_CAPTURE,
        "    #[cfg(unix)]\n    mod polling {",
        "    #[cfg(windows)]\n    mod overlapped {",
    );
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
    let runtime = include_str!("../net_stop.rs")
        .replace("    //@polling\n", polling)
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
            "    let reader=match stream.try_clone()",
            "    if let ::std::option::Option::Some(w)=s.stop.take() { if !pruv_net_stop::release(*w,&stream) { pruv_ev_fail(&mut l,2); return l; } }\n    let reader=match stream.try_clone()",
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
pub(crate) fn add_net_stop(out: &mut Vec<String>, prog: &Program, ev: bool, proc: bool) {
    if !crate::foreign::uses_net_stop(prog) {
        return;
    }
    let from = out.len() - 1 - usize::from(ev);
    for text in &mut out[from..] {
        *text = net_stop_prelude(std::mem::take(text));
    }
    out.push(net_stop_runtime(!(proc || ev)));
}

impl ForeignGen {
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
    }
}
