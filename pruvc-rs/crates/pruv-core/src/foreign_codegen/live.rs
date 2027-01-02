use super::*;

pub(crate) fn capture_runtime(prog: &Program) -> Option<String> {
    let has = |name: &str| prog.types.iter().any(|d| d.name() == name);
    let exec = has("ExecStatus");
    let live = has("LiveProcess");
    if !exec && !live {
        return None;
    }
    let mut source = include_str!("../proc_capture.rs")
        .replace("//@capture", CAPTURE)
        .replace("//@pipe", WINDOWS_PIPE)
        .replace(
            "//@live",
            if live {
                format!(
                    "const STDERR_MAX: i64 = {};\n{}",
                    crate::foreign::LIVE_STDERR_MAX,
                    include_str!("../proc_live.rs")
                )
            } else {
                String::new()
            }
            .as_str(),
        )
        .replace(
            "//@rules",
            if live {
                include_str!("../proc_read_gen.rs")
            } else {
                ""
            },
        )
        .replace(
            "//@exec",
            if exec {
                include_str!("../proc_exec.rs")
            } else {
                ""
            },
        );
    if exec {
        source.push_str("\nuse self::pruv_exec_capture::pruv_proc_exec;\n");
    }
    Some(source)
}

impl ForeignGen {
    // R-6d-12: owned payload checks inspect the original indices or keys,
    // never the values. Keep the same contract charges without cloning handles.
    pub(super) fn collection_snap(&self, ty: &str, src: &str, payload: &GType) -> Vec<String> {
        if !self.ens || !payload.contains_resource(&self.resources) {
            return self.snap(ty, src);
        }
        let snapshot = match src {
            "v" => "let pruv_snap = 0..v.len();",
            "m" => "let pruv_snap: ::std::collections::HashMap<_, ()> = m.keys().cloned().map(|k| (k, ())).collect();",
            _ => unreachable!(),
        };
        vec![
            format!("pruv_g6_charge(&mut pruv_budget, {src}.len());"),
            snapshot.into(),
        ]
    }

    pub(super) fn live_text(&self, op: &str, name: &str) -> String {
        match op {
            "proc_live_spawn" => self.fn_text(
                name,
                "program: &str, args: &[&[u8]], raw: bool, cwd: &str, names: &pruv_ProcessArgs, values: &pruv_ProcessArgs, inherit: bool, keep_stdin_open: bool, stderr_cap: i64, err: &mut i64",
                Some("::std::option::Option<LiveProcess>"),
                &["pruv_exec_capture::spawn_live(program, args, raw, cwd, names, values, inherit, keep_stdin_open, stderr_cap, err)".into()],
            ),
            "proc_live_pid" => {
                let mut body = vec!["let pruv_r = p.pid();".to_string()];
                body.extend(
                    self.ens_line("(0..=4294967295).contains(&pruv_r)", "pid fits u32"),
                );
                body.push("pruv_r".into());
                self.fn_text(name, "p: &LiveProcess", Some("i64"), &body)
            }
            "proc_live_read" => {
                let mut body = self.proved_line(
                    "0 <= start && start <= buf.len() as i64",
                    "0 <= start && start <= len(buf)",
                );
                let dst = if self.proved {
                    // R-6l-13 proves start is inside buf or at its end.
                    "unsafe { buf.get_unchecked_mut(start as usize..) }"
                } else {
                    "&mut buf[start as usize..]"
                };
                body.extend([
                    "if ::pruv_fs::cancelled(flag) { return -1; }".into(),
                    "#[cfg(unix)] let wake = ::pruv_fs::cancel_wake_fd(flag);".into(),
                    "#[cfg(windows)] let wake = ::pruv_fs::cancel_wake_handle(flag);".into(),
                    "let Ok(wake) = wake else { return -2; };".into(),
                    format!("p.read({dst}, wake)"),
                ]);
                self.fn_text(
                    name,
                    "p: &mut LiveProcess, buf: &mut [u8], start: i64, flag: &::pruv_fs::Cancel",
                    Some("i64"),
                    &body,
                )
            }
            "proc_live_end" => {
                let mut body = self.proved_line(
                    "(0..=(1i64 << 40)).contains(&ms)",
                    "0 <= kill_after_ms <= 2^40",
                );
                body.extend(self.proved_line(
                    "tail.len() as u64 <= (1u64 << 40) - (1u64 << 20)",
                    "len(tail) <= 2^40 - 2^20",
                ));
                body.push("p.end(ms, tail)".into());
                self.fn_text(name, "p: LiveProcess, ms: i64, tail: &mut ::std::vec::Vec<u8>", Some("::std::result::Result<i64, i64>"), &body)
            }
            "proc_live_write" => {
                let mut body = self.proved_line(
                    "0 <= start && start <= data.len() as i64",
                    "0 <= start && start <= len(data)",
                );
                let src = if self.proved {
                    // R-6l-13 proves start is inside data at every call.
                    "unsafe { data.get_unchecked(start as usize..) }"
                } else {
                    "&data[start as usize..]"
                };
                body.push(format!("p.write({src})"));
                self.fn_text(
                    name,
                    "p: &mut LiveProcess, data: &[u8], start: i64",
                    Some("i64"),
                    &body,
                )
            }
            "proc_live_close_stdin" => self.fn_text(
                name,
                "p: &mut LiveProcess",
                None,
                &["p.close_stdin()".into()],
            ),
            _ => unreachable!(),
        }
    }
}

// Insert the sibling inside pruv_exec_capture, where prepare and act are private.
// The pool and every non-loop build retain the same blocking implementation.
pub(crate) fn loop_live(rs: &mut String, unix: &str) -> Option<()> {
    let original = include_str!("../proc_live.rs");
    let end = rs.find(original)? + original.len();
    let mut live = format!("\n{unix}");
    live.push_str(
        r#"
impl LiveProcess {
    pub(super) async fn ready(&mut self, cx: &super::super::pruv_node::reactor::LiveWait,
        buf: &mut [u8], wake: i32) -> i64 {
        use super::super::pruv_node::reactor::{adopt, Interests, Owner};
        if self.bound.is_none() {
            let Some(owner) = adopt() else { return -2 };
            self.bound = Some(Box::new(owner));
        }
        let owner = self.bound.as_ref().and_then(|bound| bound.downcast_ref::<Owner>());
        let Some(link) = owner.map(|owner| owner.0.clone()) else { return -2 };
        loop {
            // With a registered fd or an observed exit, watch() in prepare
            // cannot enter its blocking waitid. EVFILT_PROC can report
            // ESRCH before the leader is waitable on Darwin. After a failed
            // registration, prepare() retries and may wait out that exit.
            #[cfg(target_os = "macos")]
            if !self.observed && self.exit.fd.is_none() {
                match self.exit.start(self.child.id()) {
                    Ok(false) => {}
                    Ok(true) => match self.waitable(4 | 0x20 | 1) { // WEXITED | WNOWAIT | WNOHANG
                        Ok(true) => self.observed = true,
                        Ok(false) => {
                            if !cx.pause().await { return -2; }
                            if polling::peek(&mut [input(wake)]) == Ok(true) { return -1; }
                            continue;
                        }
                        Err(_) => return -2,
                    },
                    // prepare() retries it, and reads what is ready if it fails.
                    Err(_) => {}
                }
            }
            let (mut fds, report) = match self.prepare(buf.is_empty(), wake) {
                Ok(round) => round,
                Err(code) => return code,
            };
            // Inside the starting call, watch without looking: a reply is
            // rarely there yet, and what is ready now is delivered by a later
            // loop turn either way. Later turns look first. So does a short
            // write: a command that is reading makes room at once.
            let unseen = !report && cx.inline() && !self.short;
            let ready = if unseen { Ok(false) } else { polling::peek(&mut fds) };
            if !report && ready == Ok(false) {
                let on = Interests::Read { link: link.clone(), fds: fds.map(|f| (f.fd, f.events)) };
                if cx.wait_live(on).await { continue; }
                // No watch (out of descriptors): what is ready is still read.
                let ready = polling::peek(&mut fds);
                if ready != Ok(true) { return -2; }
                if let Some(code) = self.act(buf, &fds, ready) { return code; }
                continue;
            }
            if let Some(code) = self.act(buf, &fds, ready) { return code; }
        }
    }
}
"#,
    );
    live.push('\n');
    live.push_str(include_str!("../proc_loop_windows.rs"));
    rs.insert_str(end, &live);
    // The loop executors ask the proved rules what to arm and close. The pool
    // read of Unix needs none of them, so they are built for it only here.
    let rules = "    #[cfg(windows)]\n    mod rules {";
    let at = rs.find(rules)?;
    rs.replace_range(at..at + rules.len(), "    pub(crate) mod rules {");
    let at = rs.rfind("\n}\n#[allow(unused_imports)]\npub use self::pruv_impl::*;")?;
    rs.insert_str(
        at,
        "\npub(crate) use self::pruv_exec_capture::rules as pruv_loop_rules;\n",
    );
    Some(())
}
