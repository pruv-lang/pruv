//! The added Loop operations and Unix sockets (SPEC R-6n-3 to R-6n-9, R-6m-5) in both back ends: the wrappers,
//! the LLVM adapters, and the runtime. The runtime is added files plus rewrites of the loop and socket texts; a
//! program that calls none of these operations gets the texts unchanged.
use super::*;

const UNIX: &str = include_str!("../runtime/unix_sock.rs");
const PIPE: &str = include_str!("../runtime/pipe_win.rs");
const LOOP: &str = include_str!("../runtime/loop_ops.rs");
const WAKE: &str = include_str!("../runtime/loop_wake.rs");
const STOP: &str = include_str!("../runtime/loop_stop.rs");
const EXIT: &str = include_str!("../runtime/loop_exit.rs");
const PTY: &str = include_str!("../runtime/loop_pty.rs");

/// The operations of the group that has a runtime: partial writes, interest, peer id, Unix sockets.
const GROUP_IO: [&str; 6] = [
    "ev_write_some",
    "ev_proc_write_some",
    "ev_interest",
    "ev_peer_uid",
    "net_listen_unix",
    "net_connect_unix",
];

/// The operations of the group after it: lookup, connect, stop flag, signals. Their rewrites come after ASYNC.
const GROUP_WAKE: [&str; 4] = ["ev_resolve", "ev_connect", "ev_add_stop", "ev_add_signals"];

const WAKES: &[(&str, &str)] = &[
    ("writable: bool, turn: bool }", "writable: bool, turn: bool, wake: u8 }"),
    ("Timer(pruv_clock::Instant) }", "Timer(pruv_clock::Instant), Lookup(PruvEvLookup), Signals(PruvEvSignals), Stop(PruvEvStop) }"),
    ("PruvEvResource::Socket(s,_) if k==0=>::std::io::Read::read(&mut &*s,dst),", "PruvEvResource::Socket(s,_) if k==0=>::std::io::Read::read(&mut &*s,dst),\n            PruvEvResource::Signals(g) if k==0=>::std::io::Read::read(&mut &g.read,dst),"),
    // a connecting socket is not read
    ("PruvEvResource::Socket(s,_)=>if x.err==0", "PruvEvResource::Socket(s,_)=>if x.wake!=1 && x.err==0"),
    ("if q[i].err == 0 && !q[i].ended[k] {", "if q[i].err == 0 && !q[i].ended[k] && q[i].wake != 1 {"),
    // the poll and the events 6 and 7
    ("| pruv_ev_collect_writes(&mut l,&q);", "| pruv_ev_collect_writes(&mut l,&q) | pruv_ev_collect_wake(&mut l,&q);"),
    ("let r=if k<3 {", "if k==0 && pruv_ev_woke(&l.slots[i],r,&mut q[i]) { continue; }\n        let r=if k<3 {"),
    ("_=>pruv_ev_slot_kind(l,i,s),", "_=>pruv_ev_wake_kind(l,i,s),"),
    ("pruv_ev_reported(&mut q[i],k);", "pruv_ev_reported(&mut q[i],k); pruv_ev_wake_reported(&mut l,&mut q[i],i,k);"),
    ("if r.event_kind==4 || r.event_kind==5{r.event_slot}", "if r.event_kind>=4 && r.event_kind<=6{r.event_slot}"),
    ("op.starts_with(\"ev_add_\")", "pruv_ev_adds(op)"),
];

/// The last group: child exit and terminal size.
const GROUP_EXIT: [&str; 2] = ["ev_watch_exit", "ev_proc_resize"];

/// Their rewrites come after WAKES. They also serve a terminal in the loop.
const EXITS: &[(&str, &str)] = &[
    // a fifth key of a slot: its exit watch
    ("who.0*4+who.1", "who.0*8+who.1"),
    ("let keep=key/4!=i;", "let keep=key/8!=i;"),
    ("writable: bool, turn: bool, wake: u8 }", "writable: bool, turn: bool, wake: u8, child: PruvEvChild }"),
    ("let (mut event,next)=pruv_ev_scan(&l,&q,now,deadline);", "let step=pruv_ev_children(&mut l,&mut q,now);\n        let (mut event,next)=pruv_ev_scan(&l,&q,now,pruv_ev_sooner(deadline,step));"),
    ("event=pruv_ev_scan(&l,&q,now,deadline).0;", "let _=pruv_ev_children(&mut l,&mut q,now); event=pruv_ev_scan(&l,&q,now,deadline).0;"),
    ("| pruv_ev_collect_wake(&mut l,&q);", "| pruv_ev_collect_wake(&mut l,&q) | pruv_ev_collect_children(&mut l,&q);"),
    ("if k==0 && pruv_ev_woke(", "if k==5 { q[i].child.fired=if r&pruv_ev_os::POLLBAD==0 {1} else {2}; continue; }\n        if k==0 && pruv_ev_woke("),
    // event 8, once, also of a slot that failed
    ("if l.public[i].failed{continue;}", "if l.public[i].failed && !pruv_ev_exit_due(&q[i]){continue;}"),
    ("_=>pruv_ev_wake_kind(l,i,s),", "_=>pruv_ev_exit_kind(l,i,s),"),
    ("pruv_ev_wake_reported(&mut l,&mut q[i],i,k);", "pruv_ev_wake_reported(&mut l,&mut q[i],i,k); if k==8 { q[i].child.told=true; }"),
];

/// A terminal of proc_spawn_pty in a process slot.
const PTYS: &[(&str, &str)] = &[
    (
        "pub(super) fn resize(&self, cols: u16, rows: u16) -> bool {",
        concat!(include_str!("../runtime/loop_pty_session.rs"), "        pub(super) fn resize(&self, cols: u16, rows: u16) -> bool {"),
    ),
    // the pipe a terminal's input is written through, in the Windows module of pipe_win.rs
    (
        "// Windows has no user id to report",
        concat!(include_str!("../runtime/loop_pty_feed.rs"), "    // Windows has no user id to report"),
    ),
    ("p.error==0 && p.session.is_none()=>i,", "p.error==0 && pruv_ev_holds(&p)=>i,"),
    ("if forced {let _=pruv_proc_finish(p,true);pruv_ev_fail(&mut l,2);return l;}", "if forced {let _=pruv_proc_finish(p,true);pruv_ev_fail(&mut l,2);return l;}\n    if !pruv_ev_adopt(&mut p) {let _=pruv_proc_finish(p,true);pruv_ev_fail(&mut l,2);return l;}"),
    ("l.slots[i]=PruvEvResource::Process(p);l.top=l.top.max(i+1);l.last=i as i64;l", "l.slots[i]=PruvEvResource::Process(p);l.top=l.top.max(i+1);l.last=i as i64;pruv_ev_console(&mut l,i);l"),
    ("if !kill && !pruv_proc_poll(&mut p).unwrap_or(true) && pruv_ev_sources(l) {", "if p.session.is_some() { pruv_ev_pty_end(l,&mut p,kill); }\n            else if !kill && !pruv_proc_poll(&mut p).unwrap_or(true) && pruv_ev_sources(l) {"),
    // a blocking write to a terminal waits for room on its non-blocking handle
    ("else if cfg!(any(unix,windows)) && pruv_ev_sources(&l) {", "else if cfg!(any(unix,windows)) && (pruv_ev_sources(&l) || pruv_ev_terminal(&l.slots[i])) {"),
    ("Some(f)=>::std::io::Read::read(&mut &*f,dst), None=>return Ok(None) },", "Some(f)=>pruv_ev_hangup(::std::io::Read::read(&mut &*f,dst), p.session.is_some()), None=>{ pruv_ev_console_read(p); return Ok(None) } },"),
];

/// Rewrites of the socket texts: accept, close and the port 0 of a Unix listener.
const NET: [(&str, &str); 4] = [
    ("match lis.accept() {\n            Ok((st, _)) => {", "match pruv_unix::accept(lis) {\n            Ok(st) => {"),
    ("let _ = st.shutdown(::std::net::Shutdown::Both);\n        drop(st);", "pruv_unix::closing(&st);\n        let _ = st.shutdown(::std::net::Shutdown::Both);\n        drop(st);"),
    ("drop(l.listener.take());", "if let Some(x) = l.listener.take() { pruv_unix::lclosing(&x); }"),
    ("if l.error == 0 { l.port >= 1 && l.port <= 65535 }", "if l.error == 0 { l.port >= 0 && l.port <= 65535 }"),
];

/// Present only in some programs: the accept of net_accept_for and the check of net_listener_port.
const NET_SOME: [(&str, &str); 2] = [
    ("match listener.accept() {\n                Ok((stream, _)) => return Ok(stream),", "match super::pruv_unix::accept(listener) {\n                Ok(stream) => return Ok(stream),"),
    ("(l.error == 0 && pruv_r >= 1 && pruv_r <= 65535)", "(l.error == 0 && pruv_r >= 0 && pruv_r <= 65535)"),
];

/// Rewrites of the loop text.
const ASYNC: &[(&str, &str)] = &[
    // state of a slot, of a stdin writer and of the ready set
    ("pending: ::std::collections::VecDeque<::std::net::TcpStream> }", "pending: ::std::collections::VecDeque<::std::net::TcpStream>, paused: bool, waited: bool, want_write: bool, writable: bool, turn: bool }"),
    ("stop: bool, done: bool }", "stop: bool, done: bool, drain: bool, wake: Option<::std::sync::Arc<PruvEvShared>> }"),
    ("stop: false, done: false }), ::std::sync::Condvar::new()));", "stop: false, done: false, drain: false, wake: None }), ::std::sync::Condvar::new()));"),
    ("armed: Vec<(usize,pruv_ev_os::Raw)>, off: bool }", "armed: Vec<(usize,pruv_ev_os::Raw)>, off: bool, writes: Vec<usize> }"),
    ("armed:Vec::new(), off:false }", "armed:Vec::new(), off:false, writes:Vec::new() }"),
    ("armed:Vec::new(), off:true }", "armed:Vec::new(), off:true, writes:Vec::new() }"),
    // the stdin writer: an idle writer is reported to the wait, and a close keeps the bytes already taken
    ("if j.stop { j.data=Vec::new(); return; }", "if j.stop && !(j.drain && j.busy) { j.data=Vec::new(); return; }"),
    ("if b==end { j.busy=false; j.data=Vec::new(); j.off=0; } cv.notify_all(); },", "if b==end { j.busy=false; j.data=Vec::new(); j.off=0; } cv.notify_all(); let w=j.wake.clone(); drop(j); pruv_ev_writer_woke(w); },"),
    ("Err(_)=>{ j.err=true; j.busy=false; j.data=Vec::new(); cv.notify_all(); return; } }", "Err(_)=>{ j.err=true; j.busy=false; j.data=Vec::new(); cv.notify_all(); let w=j.wake.clone(); drop(j); pruv_ev_writer_woke(w); return; } }"),
    ("if action==3 { j.stop=true; cv.notify_all(); }", "if action==3 { j.drain=true; j.stop=true; cv.notify_all(); }"),
    ("else if !data.is_empty() { j.data=data.to_vec();", "else if !data.is_empty() { while j.busy && !j.err { j=cv.wait(j).unwrap_or_else(|e| e.into_inner()); } j.data=data.to_vec();"),
    ("if pruv_ev_sys::O_NONBLOCK == 0 { return pruv_ev_write_for_thread(l, slot, data, ms); }", "if pruv_ev_sys::O_NONBLOCK == 0 { return pruv_ev_write_for_thread(l, slot, data, ms); }\n    #[cfg(windows)]\n    if slot>=0 && (slot as usize)<l.writers.len() && l.writers[slot as usize].is_some() { return pruv_ev_write_for_queued(l, slot, data, ms); }"),
    // events: paused slots report no data, accept or end; a writable slot reports event 6
    ("PruvEvResource::Listener(..)=>if !s.pending.is_empty(){2}", "PruvEvResource::Listener(..)=>if !s.paused && !s.pending.is_empty(){2}"),
    ("_=>if s.ready[0] || s.ready[1] || s.bytes.iter().any(|b|!b.is_empty()){1}else if s.err!=0 && !s.reported {5}else if s.ended[0] && (l.public[i].kind==1 || s.ended[1]) && !s.reported {3}else{0},", "_=>pruv_ev_slot_kind(l,i,s),"),
    ("let fed=pruv_ev_collect(&mut l,&q,None);", "let fed=pruv_ev_collect(&mut l,&q,None) | pruv_ev_collect_writes(&mut l,&q);"),
    ("(q[i].ready[0] || q[i].ready[1])) {", "(q[i].ready[0] || q[i].ready[1] || q[i].want_write && q[i].writable && l.public[i].open)) {"),
    ("if k==3 {q[i].reported=true;}", "if k==3 {q[i].reported=true;} pruv_ev_reported(&mut q[i],k);"),
    // the poll: a paused slot is not read, a waiting writer is polled for room
    ("if l.public[i].failed { continue; }\n        let x=&q[i];", "if l.public[i].failed || q[i].paused { continue; }\n        let x=&q[i];"),
    ("let (i,k)=l.who[n];\n        match k {", "let (i,k)=l.who[n];\n        let r=if k<3 { pruv_ev_written(l.fds[n].events,r,&mut q[i]) } else { r }; if r==0 { continue; }\n        match k {"),
    ("let held=l.who.len()-(l.who.last()==Some(&(0,3))) as usize;", "let held=l.who.len()-(l.who.last()==Some(&(0,3))) as usize;\n    pruv_ev_rearm(os,&mut set.armed,&mut set.writes,&l.who[..held],&l.fds);"),
    ("fds[n].revents=revents; });", "fds[n].revents|=revents; });"),
    // kqueue: one filter for each direction
    ("fn ctl(&mut self, flags: u16, fd: Raw, key: usize) -> bool { let c = Kevent { ident: fd as usize, filter: -1,", "fn ctl(&mut self, filter: i16, flags: u16, fd: Raw, key: usize) -> bool { let c = Kevent { ident: fd as usize, filter,"),
    ("pub fn add(&mut self, fd: Raw, _events: i16, key: usize) -> bool { self.ctl(1, fd, key) }", "pub fn add(&mut self, fd: Raw, events: i16, key: usize) -> bool { (events & POLLIN == 0 || self.ctl(-1, 1, fd, key)) && (events & POLLOUT == 0 || self.ctl(-2, 1, fd, key)) }"),
    ("pub fn del(&mut self, fd: Raw, _key: usize) { let _ = self.ctl(2, fd, 0); }", "pub fn del(&mut self, fd: Raw, _key: usize) { let _ = self.ctl(-1, 2, fd, 0); let _ = self.ctl(-2, 2, fd, 0); }"),
    ("self.got.resize(n.max(1), Kevent", "self.got.resize(n.max(1) * 2, Kevent"),
    ("found(e.udata, POLLIN | if e.flags & 0x8000", "found(e.udata, if e.filter == -2 { POLLOUT } else { POLLIN } | if e.flags & 0x8000"),
    // AFD: a request may ask for both directions
    ("let mask = if events & POLLOUT != 0 { AFD_WRITE } else { AFD_READ };", "let mask = match (events & POLLIN != 0, events & POLLOUT != 0) { (true, true) => AFD_READ | AFD_WRITE, (false, true) => AFD_WRITE, _ => AFD_READ };"),
    ("found(key, if mask == AFD_WRITE { POLLOUT } else { POLLIN } |", "found(key, if mask == AFD_WRITE { POLLOUT } else if mask == AFD_READ { POLLIN } else { (if failed || events & AFD_READ != 0 { POLLIN } else { 0 }) | (if failed || events & AFD_WRITE != 0 { POLLOUT } else { 0 }) } |"),
    // reader threads hold their bytes while the slot is paused
    ("if self.discard.load(::std::sync::atomic::Ordering::SeqCst) || q[*i].closing { return; }", "if self.discard.load(::std::sync::atomic::Ordering::SeqCst) || q[*i].closing { return; }\n                    if *attached && q[*i].paused && !q[*i].waited { drop(route); drop(sh.cv.wait_timeout(q, ::std::time::Duration::from_millis(10)).unwrap()); continue; }"),
    ("let i=slot as usize;\n    if l.public[i].failed { pruv_ev_end(&mut l,i,true); return l; }", "let i=slot as usize;\n    l.shared.state.lock().unwrap()[i].waited=true;\n    if l.public[i].failed { pruv_ev_end(&mut l,i,true); return l; }"),
    // Unix sockets and named pipes
    ("match s.accept() {\n            Ok((c,_))=>", "match pruv_unix::accept(s) {\n            Ok(c)=>"),
    ("pruv_ev_discard_unread(&s,&mut l.rbuf);let _=s.shutdown(", "pruv_ev_discard_unread(&s,&mut l.rbuf);pruv_unix::closing(&s);let _=s.shutdown("),
    ("PruvEvResource::Process(mut p)=>{pruv_ev_writer_stop(l,i);", "PruvEvResource::Process(mut p)=>{if wait && !l.public[i].failed { pruv_ev_drain(l,i); } pruv_ev_writer_stop(l,i);"),
    ("PruvEvResource::Listener(x)=>drop(x),", "PruvEvResource::Listener(x)=>{ let waiting: Vec<_>=l.shared.state.lock().unwrap()[i].pending.drain(..).collect(); for c in waiting { pruv_unix::closing(&c); } pruv_unix::lclosing(&x); },"),
    // R-6n-10: the wider codes
    ("(0..=5).contains(&l.event_kind)", "(0..=8).contains(&l.event_kind)"),
    ("(0..=4).contains(&p.kind)", "(0..=5).contains(&p.kind)"),
];

/// A program that can put a terminal into a loop.
fn uses_pty(prog: &Program) -> bool {
    crate::foreign::calls_added(prog, &["proc_spawn_pty"])
        && crate::foreign::calls_added(prog, &["ev_add_process"])
}

fn uses_exit(prog: &Program) -> bool {
    crate::foreign::calls_added(prog, &GROUP_EXIT) || uses_pty(prog)
}

fn uses_wake(prog: &Program) -> bool {
    crate::foreign::calls_added(prog, &GROUP_WAKE) || uses_exit(prog)
}

fn uses_io(prog: &Program) -> bool {
    crate::foreign::calls_added(prog, &GROUP_IO) || uses_wake(prog)
}

/// The added runtime, next to the socket and loop texts.
pub(crate) fn push_loop_runtime(out: &mut Vec<String>, prog: &Program, hook: &str) {
    if !uses_io(prog) {
        return;
    }
    out.push(UNIX.to_string());
    out.push(PIPE.to_string());
    if crate::foreign::first_async_use(prog).is_some() {
        out.push(net_hooked(LOOP, hook));
        if uses_wake(prog) {
            out.push(WAKE.to_string());
        }
        if crate::foreign::calls_added(prog, &["ev_add_stop"]) {
            out.push(STOP.to_string());
        }
        if uses_exit(prog) {
            out.push(EXIT.to_string());
        }
        if uses_pty(prog) {
            out.push(PTY.to_string());
        }
    }
}

fn replace(text: &mut String, from: &str, to: &str) {
    assert!(text.contains(from), "runtime text changed: {from}");
    *text = text.replace(from, to);
}

/// The finished source with the socket and loop texts rewritten for the added operations.
pub(crate) fn rewrite_loop_runtime(mut s: String, prog: &Program) -> String {
    if !uses_io(prog) {
        return s;
    }
    for (from, to) in NET {
        replace(&mut s, from, to);
    }
    for (from, to) in NET_SOME {
        s = s.replace(from, to);
    }
    if crate::foreign::first_async_use(prog).is_some() {
        for &(from, to) in ASYNC {
            replace(&mut s, from, to);
        }
        if uses_wake(prog) {
            for &(from, to) in WAKES {
                replace(&mut s, from, to);
            }
        }
        if uses_exit(prog) {
            for &(from, to) in EXITS {
                replace(&mut s, from, to);
            }
        }
        if uses_pty(prog) {
            for &(from, to) in PTYS {
                replace(&mut s, from, to);
            }
        }
    }
    s
}

/// The loop operations the LLVM back end receives as a number.
pub(crate) fn llvm_observer(n: &str) -> bool {
    matches!(
        n,
        "ev_ok"
            | "ev_error"
            | "ev_cap"
            | "ev_count"
            | "ev_last"
            | "ev_kind"
            | "ev_eof"
            | "ev_write_open"
            | "ev_event_slot"
            | "ev_event_kind"
            | "ev_size"
            | "ev_byte"
            | "ev_exit"
            | "ev_now_ms"
            | "ev_peer_uid"
    )
}

/// The loop and Unix socket operations the LLVM back end receives as a handle.
pub(crate) fn llvm_handle(n: &str) -> bool {
    n.starts_with("ev_") && !llvm_observer(n) && n != "ev_close" && n != "ev_bytes"
        || matches!(n, "net_listen_unix" | "net_connect_unix")
}

/// (parameters, result, requires, call, ensures) of a checked wrapper, as the table of `async_text`.
pub(super) type Wrapper = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

pub(super) fn wrapper(op: &str) -> Option<Wrapper> {
    Some(match op {
        "ev_write_some" => ("l: pruv_Loop, slot: i64, data: &[u8], start: i64, n: &mut i64", "pruv_Loop", "pruv_ev_valid(&l, slot, 1) && l.public[slot as usize].open && start >= 0 && start <= data.len() as i64", "pruv_ev_write_some(l, slot, data, start, n)", "pruv_ev_wf(&pruv_r) && 0 <= *n && start + *n <= data.len() as i64"),
        "ev_proc_write_some" => ("l: pruv_Loop, slot: i64, data: &[u8], start: i64, n: &mut i64", "pruv_Loop", "pruv_ev_valid(&l, slot, 3) && l.public[slot as usize].open && start >= 0 && start <= data.len() as i64", "pruv_ev_proc_write_some(l, slot, data, start, n)", "pruv_ev_wf(&pruv_r) && 0 <= *n && start + *n <= data.len() as i64"),
        "ev_interest" => ("l: pruv_Loop, slot: i64, read: bool, write: bool", "pruv_Loop", "pruv_ev_valid(&l, slot, 0) && l.public[slot as usize].kind >= 1 && l.public[slot as usize].kind <= 3 && (!write || l.public[slot as usize].kind != 2 && l.public[slot as usize].open)", "pruv_ev_interest(l, slot, read, write)", ""),
        "ev_peer_uid" => ("l: &pruv_Loop, slot: i64", "i64", "pruv_ev_valid(l, slot, 1)", "pruv_ev_peer_uid(l, slot)", "pruv_r >= -1 && pruv_r <= 4294967295"),
        "ev_resolve" => ("l: pruv_Loop, host: &str", "pruv_Loop", "l.error == 0 && pruv_ev_count(&l) < l.slots.len() as i64", "pruv_ev_resolve(l, host)", ""),
        "ev_connect" => ("l: pruv_Loop, ip: &str, port: i64", "pruv_Loop", "l.error == 0 && pruv_ev_count(&l) < l.slots.len() as i64 && port >= 1 && port <= 65535", "pruv_ev_connect(l, ip, port)", ""),
        "ev_add_stop" => ("l: pruv_Loop, flag: &::pruv_fs::Cancel", "pruv_Loop", "l.error == 0 && pruv_ev_count(&l) < l.slots.len() as i64", "pruv_ev_add_stop(l, flag)", ""),
        "ev_watch_exit" => ("l: pruv_Loop, slot: i64", "pruv_Loop", "pruv_ev_valid(&l, slot, 3)", "pruv_ev_watch_exit(l, slot)", ""),
        "ev_proc_resize" => ("l: pruv_Loop, slot: i64, cols: i64, rows: i64, ok: &mut bool", "pruv_Loop", "pruv_ev_valid(&l, slot, 3)", "pruv_ev_proc_resize(l, slot, cols, rows, ok)", ""),
        "ev_add_signals" => ("l: pruv_Loop, set: i64", "pruv_Loop", "l.error == 0 && pruv_ev_count(&l) < l.slots.len() as i64 && set >= 1 && set <= 7", "pruv_ev_add_signals(l, set)", ""),
        _ => return None,
    })
}

impl ForeignGen {
    /// net_listen_unix and net_connect_unix; every other socket operation goes to `net_text`.
    pub(super) fn socket_text(&self, op: &str, name: &str) -> R<String> {
        let (params, ret, expr, ens) = match op {
            "net_listen_unix" => ("path: &str, mode: i64", "pruv_Listener", "pruv_net_listen_unix(path, mode)", "pruv_net_lwf(&pruv_r)"),
            "net_connect_unix" => ("path: &str", "pruv_Socket", "pruv_net_connect_unix(path)", "(if pruv_r.error == 0 { pruv_r.write_open } else { pruv_r.error == 1 || pruv_r.error == 2 }) && pruv_net_wf(&pruv_r) && pruv_r.buf.is_empty() && !pruv_r.eof"),
            _ => return self.net_text(op, name),
        };
        let mut body = if op == "net_listen_unix" {
            self.req_line("mode >= 0 && mode <= 511", "0 <= mode && mode <= 511")
        } else {
            Vec::new()
        };
        body.push(format!("let pruv_r: {ret} = {expr};"));
        body.extend(self.ens_line(ens, "well-formed result"));
        body.push("pruv_r".to_string());
        Ok(self.fn_text(name, params, Some(ret), &body))
    }
}

/// The LLVM adapter of an added loop operation.
pub(crate) fn loop_adapter(sym: &str, helper: &str, op: &str) -> R<String> {
    // the loop handle is taken and a new one returned
    let take = r#"if a0.is_null() { pruv_g6_repr("null handle") } let pruv_o0: pruv_Loop = unsafe { *::std::boxed::Box::from_raw(a0 as *mut pruv_Loop) }; PRUV_G6_LIVE.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst);"#;
    let (params, ret, body) = match op {
        "ev_write_some" | "ev_proc_write_some" => (
            "a0: PruvH, a1: i64, a2: *const u8, n2: i64, a3: i64, a4: *mut i64",
            "PruvH",
            format!("pruv_g6_guard(|| {{ {take} pruv_g6_new({helper}(pruv_o0, a1, pruv_g6_slice::<u8>(a2, n2), a3, unsafe {{ &mut *a4 }})) }})"),
        ),
        "ev_interest" => (
            "a0: PruvH, a1: i64, a2: i64, a3: i64",
            "PruvH",
            format!("pruv_g6_guard(|| {{ {take} pruv_g6_new({helper}(pruv_o0, a1, a2 != 0, a3 != 0)) }})"),
        ),
        "ev_peer_uid" => (
            "a0: PruvH, a1: i64",
            "i64",
            format!("pruv_g6_guard(|| {helper}(pruv_g6_ref::<pruv_Loop>(a0), a1) as i64)"),
        ),
        "ev_resolve" => (
            "a0: PruvH, a1: *const u8, n1: i64",
            "PruvH",
            format!("pruv_g6_guard(|| {{ {take} pruv_g6_new({helper}(pruv_o0, pruv_g6_str(a1, n1))) }})"),
        ),
        "ev_connect" => (
            "a0: PruvH, a1: *const u8, n1: i64, a2: i64",
            "PruvH",
            format!("pruv_g6_guard(|| {{ {take} pruv_g6_new({helper}(pruv_o0, pruv_g6_str(a1, n1), a2)) }})"),
        ),
        "ev_proc_resize" => (
            "a0: PruvH, a1: i64, a2: i64, a3: i64, a4: *mut bool",
            "PruvH",
            format!("pruv_g6_guard(|| {{ {take} pruv_g6_new({helper}(pruv_o0, a1, a2, a3, unsafe {{ &mut *a4 }})) }})"),
        ),
        "ev_add_signals" | "ev_watch_exit" => (
            "a0: PruvH, a1: i64",
            "PruvH",
            format!("pruv_g6_guard(|| {{ {take} pruv_g6_new({helper}(pruv_o0, a1)) }})"),
        ),
        _ => return Err(format!("unknown async adapter {op}")),
    };
    Ok(crate::foreign_shim::fn_text(sym, params, Some(ret), &body))
}

/// The LLVM adapter of net_listen_unix / net_connect_unix.
pub(crate) fn unix_adapter(sym: &str, helper: &str, op: &str) -> Option<String> {
    let (params, call) = match op {
        "net_listen_unix" => ("p: *const u8, n: i64, mode: i64", "(pruv_h, mode)"),
        "net_connect_unix" => ("p: *const u8, n: i64", "(pruv_h)"),
        _ => return None,
    };
    let body = format!(
        "pruv_g6_guard(|| {{ let pruv_h: &str = pruv_g6_str(p, n); pruv_g6_new({helper}{call}) }})"
    );
    Some(crate::foreign_shim::fn_text(
        sym,
        params,
        Some("PruvH"),
        &body,
    ))
}

#[cfg(test)]
mod tests {
    // every rewrite finds its place in the texts the back ends start from
    #[test]
    fn rewrites_match_the_runtime_texts() {
        let loop_text = include_str!("../runtime/async.rs");
        for &(from, _) in super::ASYNC {
            assert!(loop_text.contains(from), "async.rs: {from}");
        }
        let mut hooked = loop_text.to_string();
        for &(from, to) in super::ASYNC {
            hooked = hooked.replace(from, to);
        }
        for &(from, to) in super::WAKES {
            assert!(hooked.contains(from), "wake: {from}");
            hooked = hooked.replace(from, to);
        }
        let net = include_str!("../runtime/net.rs");
        for (from, _) in super::NET {
            assert!(net.contains(from), "net.rs: {from}");
        }
        assert!(include_str!("../runtime/net_stop.rs").contains(super::NET_SOME[0].0));
        for &(from, to) in super::EXITS {
            assert!(hooked.contains(from), "exit: {from}");
            hooked = hooked.replace(from, to);
        }
        let terminals = include_str!("../proc_interactive.rs");
        for &(from, to) in super::PTYS {
            let pipes = include_str!("../runtime/pipe_win.rs");
            assert!(
                [&hooked, terminals, pipes].iter().any(|s| s.contains(from)),
                "pty: {from}"
            );
            hooked = hooked.replace(from, to);
        }
    }
}
