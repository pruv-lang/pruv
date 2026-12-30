// Runtime of ev_watch_exit and ev_proc_resize (SPEC R-6n-5, R-6n-8). The loop text of async.rs reaches these through
// the rewrites of foreign_codegen/loop_ops.rs; the watch is the exit_watch of the process wait, polled with the other
// sources of ev_wait.

// `armed`: the child is looked after; `asked`: event 8 is wanted; `fired`: 0 no, 1 the watch is ready, 2 the poll of
// the watch cannot be trusted
#[derive(Default)]
struct PruvEvChild { watch: Option<PruvEvWatch>, armed: bool, asked: bool, fired: u8, exited: bool, told: bool }

// asks whether the child has exited and, if not, starts to watch it (once a slot)
fn pruv_ev_watch_child(s: &mut PruvEvResource, c: &mut PruvEvChild) {
    if c.armed { return; }
    let PruvEvResource::Process(p) = s else { return; };
    c.armed = true;
    // asked first: the number of a reaped child may already name another process
    if pruv_proc_poll(p).unwrap_or(true) { c.exited = true; return; }
    c.watch = pruv_ev_os::exit_watch(pruv_proc_pid(p) as u32);
}
// looks at the watches that fired and, where there is no watch, at the children themselves. The time of the next
// look when a child is looked at in steps
fn pruv_ev_children(l: &mut pruv_Loop, q: &mut [PruvEvQueue], now: pruv_clock::Instant) -> Option<pruv_clock::Instant> {
    let mut step = None;
    for i in 0..l.top {
        let c = &mut q[i].child;
        if !c.armed || c.exited || c.watch.is_some() && c.fired == 0 { continue; }
        let PruvEvResource::Process(p) = &mut l.slots[i] else { continue; };
        // a unix watch that is ready is the answer: the child stays unreaped, so a remove still kills its group.
        // The Windows console ends only when the child is asked
        if cfg!(unix) && c.fired == 1 || pruv_proc_poll(p).unwrap_or(true) { c.exited = true; }
        else { step = Some(now + ::std::time::Duration::from_millis(5)); }
    }
    step
}
fn pruv_ev_sooner(a: Option<pruv_clock::Instant>, b: Option<pruv_clock::Instant>) -> Option<pruv_clock::Instant> {
    match (a, b) { (Some(a), Some(b)) => Some(a.min(b)), (a, None) => a, (None, b) => b }
}
// the watches that have not fired join the poll array (no slot here is fed by a thread)
fn pruv_ev_collect_children(l: &mut pruv_Loop, q: &[PruvEvQueue]) -> bool {
    #[cfg(any(unix,windows))]
    for i in 0..l.top {
        let c = &q[i].child;
        if c.exited || c.fired != 0 { continue; }
        if let Some(w) = &c.watch { let fd = pruv_ev_os::raw(w); pruv_ev_poll_for(l, (i, 5), fd, pruv_ev_os::POLLIN); }
    }
    false
}
// event 8 is waiting to be reported
fn pruv_ev_exit_due(s: &PruvEvQueue) -> bool { s.child.asked && s.child.exited && !s.child.told }
fn pruv_ev_exit_kind(l: &pruv_Loop, i: usize, s: &PruvEvQueue) -> i64 {
    if pruv_ev_exit_due(s) { 8 } else { pruv_ev_wake_kind(l, i, s) }
}
#[allow(dead_code)]
fn pruv_ev_watch_exit(mut l: pruv_Loop, slot: i64) -> pruv_Loop {
    l.last = -1;
    if !pruv_ev_valid(&l, slot, 3) { pruv_ev_fail(&mut l, 1); return l; }
    let i = slot as usize;
    let sh = l.shared.clone();
    let mut q = sh.state.lock().unwrap();
    q[i].child.asked = true;
    pruv_ev_watch_child(&mut l.slots[i], &mut q[i].child);
    drop(q);
    l
}
#[allow(dead_code)]
fn pruv_ev_proc_resize(mut l: pruv_Loop, slot: i64, cols: i64, rows: i64, ok: &mut bool) -> pruv_Loop {
    l.last = -1;
    *ok = false;
    if !pruv_ev_valid(&l, slot, 3) { pruv_ev_fail(&mut l, 1); return l; }
    let i = slot as usize;
    if let PruvEvResource::Process(p) = &l.slots[i] { *ok = !l.public[i].failed && pruv_proc_resize(p, cols, rows); }
    l
}
