// Waits on the event loop for what read() blocks a pool thread for, and answers
// as it does (napi/poll_windows.rs).
#[cfg(windows)]
impl LiveProcess {
    pub(super) async fn ready(&mut self, cx: &super::super::pruv_node::reactor::LiveWait,
        buf: &mut [u8], wake: RawHandle) -> i64 {
        use super::super::pruv_node::reactor::{adopt, Interests, Owner};
        if self.bound.is_none() {
            let pipe = self.stdout.as_ref().map(AsRawHandle::as_raw_handle);
            let Some(event) = overlapped::pipe_event() else { return -2 };
            let Some(hold) = adopt(pipe, self.child.as_raw_handle()) else { return -2 };
            self.bound = Some(Bound { event, hold: Box::new(hold) });
        }
        let owner = self.bound.as_ref().and_then(|bound| bound.hold.downcast_ref::<Owner>());
        let Some(link) = owner.map(|owner| owner.0.clone()) else { return -2 };
        loop {
            let round = self.round(wake);
            let stream = self.stdout.is_some() && !buf.is_empty();
            let on = Interests::Read {
                link: link.clone(),
                into: stream.then(|| (buf.as_mut_ptr(), buf.len())),
                handles: round.handles,
                count: round.count,
                room: round.room,
            };
            if !cx.wait_live(on).await {
                return -2;
            }
            let (mut n, mut code) = link.took();
            let mut index = match wait_handles_now(round.handles()) {
                Ok(index) => index,
                Err(failed) => {
                    code = failed;
                    -1
                }
            };
            match rules::live_woken(n, code, index, stream) {
                -1 => continue,
                1 => (n, code, index) = self.pipe_read(buf, round.handles()),
                _ => {}
            }
            if let Some(answer) = self.apply(&round, n, code, index) {
                return answer;
            }
        }
    }
}

// The first signalled handle without waiting, -1 for none. Err: the wait failed.
#[cfg(windows)]
fn wait_handles_now(handles: &[RawHandle]) -> Result<i64, i64> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn WaitForMultipleObjects(n: u32, h: *const RawHandle, all: i32, ms: u32) -> u32;
    }
    match unsafe { WaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), 0, 0) } {
        index if (index as usize) < handles.len() => Ok(i64::from(index)),
        0x102 => Ok(-1),
        _ => Err(5),
    }
}
