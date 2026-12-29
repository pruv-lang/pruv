// Runtime of ev_add_stop (SPEC R-6n-6), Rust backend only: it names ::pruv_fs, which a program with a Cancel links.
#[allow(dead_code)]
fn pruv_ev_add_stop(mut l: pruv_Loop, flag: &::pruv_fs::Cancel) -> pruv_Loop {
    let Some(i) = pruv_ev_new_slot(&mut l) else { return l; };
    let Some(stop) = pruv_ev_stop_of(::pruv_fs::share_cancel(flag)) else { pruv_ev_fail(&mut l, 2); return l; };
    l.shared.state.lock().unwrap()[i] = PruvEvQueue::default();
    pruv_ev_filled(&mut l, i, 5, PruvEvResource::Stop(stop));
    l
}
#[cfg(unix)]
fn pruv_ev_stop_of(flag: ::pruv_fs::Cancel) -> Option<PruvEvStop> {
    // the pipe stays readable once the flag is set, also when it was set before; its own number, so that two slots
    // of one flag are two entries of the ready set
    let raw = ::pruv_fs::cancel_wake_fd(&flag).ok()?;
    let watch = unsafe { ::std::os::unix::io::BorrowedFd::borrow_raw(raw) }.try_clone_to_owned().ok()?;
    Some(PruvEvStop { watch, set: Box::new(move || ::pruv_fs::cancelled(&flag)), guard: Box::new(()) })
}
// WSAPoll takes no event handle: a thread waits for the flag or for the end of the slot and sends one datagram
#[cfg(windows)]
struct PruvEvStopThread { quit: usize, thread: Option<::std::thread::JoinHandle<()>> }
#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetEvent(h: pruv_ev_win::H) -> i32;
    fn WaitForMultipleObjects(n: u32, h: *const pruv_ev_win::H, all: i32, ms: u32) -> u32;
}
#[cfg(windows)]
impl Drop for PruvEvStopThread {
    fn drop(&mut self) {
        unsafe { SetEvent(self.quit as pruv_ev_win::H); }
        if let Some(t) = self.thread.take() { let _ = t.join(); }
        unsafe { pruv_ev_win::CloseHandle(self.quit as pruv_ev_win::H); }
    }
}
#[cfg(windows)]
fn pruv_ev_stop_of(flag: ::pruv_fs::Cancel) -> Option<PruvEvStop> {
    let watch = ::std::net::UdpSocket::bind("127.0.0.1:0").ok()?;
    watch.connect(watch.local_addr().ok()?).ok()?;
    watch.set_nonblocking(true).ok()?;
    let send = watch.try_clone().ok()?;
    let quit = unsafe { pruv_ev_win::CreateEventW(::std::ptr::null_mut(), 1, 0, ::std::ptr::null()) };
    if quit.is_null() { return None; }
    let mut guard = PruvEvStopThread { quit: quit as usize, thread: None };
    let kept = ::pruv_fs::share_cancel(&flag);
    let set = ::pruv_fs::cancel_wake_handle(&kept).ok()? as usize;
    let quit = quit as usize;
    guard.thread = Some(pruv_ev_spawn(move || {
        let _kept = kept;
        let both = [set as pruv_ev_win::H, quit as pruv_ev_win::H];
        if unsafe { WaitForMultipleObjects(2, both.as_ptr(), 0, pruv_ev_win::INFINITE) } == pruv_ev_win::WAIT_OBJECT_0 { let _ = send.send(&[1]); }
    })?);
    Some(PruvEvStop { watch, set: Box::new(move || ::pruv_fs::cancelled(&flag)), guard: Box::new(guard) })
}
#[cfg(not(any(unix,windows)))]
fn pruv_ev_stop_of(_flag: ::pruv_fs::Cancel) -> Option<PruvEvStop> { None }
