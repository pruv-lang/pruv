#[derive(Clone, Default)]
struct PruvEvPublic { kind: i64, open: bool, eof: bool, failed: bool, ends: [bool;2] }
// received bytes are kept as the reader's own read buffers (whole chunks, moved, not copied);
// the only copy is chunk -> caller buffer, as the hand's `pending.extend_from_slice` of a received line
#[derive(Default)]
struct PruvEvBuf { chunks: ::std::collections::VecDeque<Vec<u8>>, off: usize, len: usize }
impl PruvEvBuf {
    fn len(&self) -> usize { self.len }
    fn is_empty(&self) -> bool { self.len == 0 }
    fn push(&mut self, v: Vec<u8>) { if !v.is_empty() { self.len += v.len(); self.chunks.push_back(v); } }
    fn push_front(&mut self, v: Vec<u8>) { if !v.is_empty() { if self.off > 0 { if let Some(f) = self.chunks.front_mut() { f.drain(..self.off); } self.off = 0; } self.len += v.len(); self.chunks.push_front(v); } }
    fn copy_out(&mut self, dst: &mut [u8]) -> usize {
        let mut n = 0;
        while n < dst.len() {
            let Some(f) = self.chunks.front() else { break };
            let flen = f.len();
            let m = (flen - self.off).min(dst.len() - n);
            dst[n..n + m].copy_from_slice(&f[self.off..self.off + m]);
            n += m; self.off += m;
            if self.off == flen { self.chunks.pop_front(); self.off = 0; }
        }
        self.len -= n; n
    }
    fn take_front(&mut self) -> Vec<u8> {
        let Some(mut f) = self.chunks.pop_front() else { return Vec::new() };
        if self.off > 0 { f.drain(..self.off); self.off = 0; }
        self.len -= f.len(); f
    }
    fn clear(&mut self) { self.chunks.clear(); self.off = 0; self.len = 0; }
}
// a reader reads up to 64 KiB into its buffer; a large read moves the buffer itself into the queue (a new one
// takes its place), a small one is copied out at its size so a short line never holds a 64 KiB allocation
const PRUV_EV_CHUNK: usize = 65536;
fn pruv_ev_chunk(buf: &mut Vec<u8>, n: usize) -> Vec<u8> {
    if n * 4 < PRUV_EV_CHUNK { return buf[..n].to_vec(); }
    let mut v = ::std::mem::replace(buf, vec![0u8; PRUV_EV_CHUNK]); v.truncate(n); v
}
#[derive(Default)]
// `ready`: the last poll found plain data in the kernel for that stream and no event reported it yet
struct PruvEvQueue { bytes: [PruvEvBuf;2], ended: [bool;2], err: i64, closing: bool, reported: bool, seen: [u8;2], ready: [bool;2], pending: ::std::collections::VecDeque<::std::net::TcpStream> }
// `wake`: the loopback datagram socket a thread-fed slot ends a poll with (`woken`: one datagram is on its way)
struct PruvEvShared { state: ::std::sync::Mutex<Vec<PruvEvQueue>>, cv: ::std::sync::Condvar, wake: ::std::sync::OnceLock<::std::net::UdpSocket>, woken: ::std::sync::atomic::AtomicBool }
impl PruvEvShared {
    fn notify(&self) {
        self.cv.notify_all();
        if let Some(w)=self.wake.get() { if !self.woken.swap(true,::std::sync::atomic::Ordering::SeqCst) && w.send(&[1]).is_err() { self.woken.store(false,::std::sync::atomic::Ordering::SeqCst); } }
    }
}
// sockets and listeners are non-blocking and are read on the caller thread; a socket keeps its write timeout
enum PruvEvResource { Free, Socket(::std::net::TcpStream, Option<::std::time::Duration>), Listener(::std::net::TcpListener), Process(pruv_Process), Timer(pruv_clock::Instant) }
#[allow(non_camel_case_types)]
struct pruv_Loop { shared: ::std::sync::Arc<PruvEvShared>, slots: Vec<PruvEvResource>, public: Vec<PruvEvPublic>, error: i64, first_err: i64, last: i64, event_slot: i64, event_kind: i64, cursor: usize, buf: Vec<u8>, exit: i64, writers: Vec<Option<PruvEvWriter>>, now: i64, fds: Vec<pruv_ev_os::PollFd>, who: Vec<(usize,usize)>, rbuf: Vec<u8>, top: usize, set: PruvEvSet }
struct PruvEvJob { data: Vec<u8>, off: usize, busy: bool, err: bool, stop: bool, done: bool }
// the writer marks `done` and wakes the job condvar as its last step (also when it panics), so a close waits on
// the condvar and then joins, with no sleep poll
struct PruvEvWriterDone<'a>(&'a (::std::sync::Mutex<PruvEvJob>, ::std::sync::Condvar));
impl Drop for PruvEvWriterDone<'_> { fn drop(&mut self) { let (m,cv)=self.0; m.lock().unwrap_or_else(|e| e.into_inner()).done=true; cv.notify_all(); } }
// test hook: the slot end announces it is about to wait, so the writer ends 300 us after the wait starts
//@hook slow_writer_end static PRUV_HOOK_ENDING: ::std::sync::atomic::AtomicBool = ::std::sync::atomic::AtomicBool::new(false);
type PruvEvJobRef = ::std::sync::Arc<(::std::sync::Mutex<PruvEvJob>, ::std::sync::Condvar)>;
struct PruvEvWriter { job: PruvEvJobRef, h: Option<::std::thread::JoinHandle<()>>, left: bool }
pub static PRUV_ASYNC_THREADS: ::std::sync::atomic::AtomicUsize = ::std::sync::atomic::AtomicUsize::new(0);
// test hook: the queue length the first read of a stream finds (usize::MAX until a read records it; the driver resets it)
//@hook queue_len pub static PRUV_HOOK_QUEUED: ::std::sync::atomic::AtomicUsize = ::std::sync::atomic::AtomicUsize::new(usize::MAX);
// test hook: the longest stream queue of the loop, read under the loop lock where ev_proc_wait / ev_proc_wait_for / ev_proc_write_for return
//@hook queue_len fn pruv_hook_queued(l: &pruv_Loop) { let q=l.shared.state.lock().unwrap(); let m=q.iter().map(|s| s.bytes[0].len().max(s.bytes[1].len())).max().unwrap_or(0); PRUV_HOOK_QUEUED.store(m, ::std::sync::atomic::Ordering::SeqCst); }
struct PruvEvThread;
impl PruvEvThread { fn new() -> Self { PRUV_ASYNC_THREADS.fetch_add(1, ::std::sync::atomic::Ordering::SeqCst); Self } }
impl Drop for PruvEvThread { fn drop(&mut self) { PRUV_ASYNC_THREADS.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); } }
fn pruv_ev_remember(l: &mut pruv_Loop, e: i64) { if l.first_err == 0 { l.first_err = e; } }
fn pruv_ev_fail(l: &mut pruv_Loop, e: i64) { if l.error == 0 { l.error=e; } pruv_ev_remember(l,e); l.last=-1; l.event_slot=-1; l.event_kind=0; l.buf.clear(); }
fn pruv_ev_mark(l: &mut pruv_Loop, i: usize, e: i64) { pruv_ev_remember(l,e); l.public[i].failed=true; l.public[i].open=false; l.public[i].eof=false; l.shared.state.lock().unwrap()[i].reported=true; }
fn pruv_ev_new(cap: i64) -> pruv_Loop {
    let n = cap.clamp(1,4096) as usize;
    let mut l=pruv_Loop { shared: ::std::sync::Arc::new(PruvEvShared { state: ::std::sync::Mutex::new((0..n).map(|_| PruvEvQueue::default()).collect()), cv: ::std::sync::Condvar::new(), wake: ::std::sync::OnceLock::new(), woken: ::std::sync::atomic::AtomicBool::new(false) }), slots: (0..n).map(|_| PruvEvResource::Free).collect(), public: vec![PruvEvPublic::default();n], error:0, first_err:0, last:-1, event_slot:-1, event_kind:0, cursor:n-1, buf:Vec::new(), exit:0, writers:(0..n).map(|_| None).collect(), now:pruv_ev_clock(), fds:Vec::new(), who:Vec::new(), rbuf:Vec::new(), top:0, set:PruvEvSet { os:None, armed:Vec::new(), off:false } };
    if cap<1 || cap>4096 { pruv_ev_fail(&mut l,1); } l
}
fn pruv_ev_count(l: &pruv_Loop) -> i64 { l.public.iter().filter(|p|p.kind!=0).count() as i64 }
fn pruv_ev_valid(l: &pruv_Loop, slot: i64, kind: i64) -> bool { l.error==0 && slot>=0 && (slot as usize)<l.slots.len() && (kind==0 || l.public[slot as usize].kind==kind) }
fn pruv_ev_free(l: &pruv_Loop) -> Option<usize> { l.public.iter().position(|p|p.kind==0) }
// `top` is one past the highest slot in use: the wait looks only below it, so a large capacity costs nothing per event
fn pruv_ev_trim(l: &mut pruv_Loop) { while l.top>0 && l.public[l.top-1].kind==0 { l.top-=1; } }
fn pruv_ev_spawn<F: FnOnce()+Send+'static>(f: F) -> Option<::std::thread::JoinHandle<()>> {
    //@hook spawn return None;
    let guard=PruvEvThread::new();
    ::std::thread::Builder::new().spawn(move || { let _guard=guard; f(); }).ok()
}
const PRUV_EV_READ_CAP: usize = 1048576;
// The stdin writer of a process slot; it writes 4096-byte pieces and checks stop between them
fn pruv_ev_writer(s: ::std::process::ChildStdin, job: PruvEvJobRef) {
    let (m,cv)=&*job;
    // declared before the stdin handle so the handle is released first and `done` is the very last step
    let _done=PruvEvWriterDone(&*job); let mut s=s;
    let result=::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| {
        //@hook write_for { let mut j=m.lock().unwrap(); j.err=true; j.busy=false; cv.notify_all(); return; }
        //@hook writer_panic panic!("pruv test hook: writer_panic");
        //@hook writer_left_panic { let mut j=m.lock().unwrap(); while !j.stop { j=cv.wait(j).unwrap(); } drop(j); panic!("pruv test hook: writer_left_panic"); }
        let mut scratch=[0u8;4096];
        loop {
            let mut j=m.lock().unwrap_or_else(|e| e.into_inner());
            while !j.busy && !j.stop { j=cv.wait(j).unwrap_or_else(|e| e.into_inner()); }
            //@hook writer_past_grace if j.stop { j.data=Vec::new(); drop(j); ::std::thread::sleep(::std::time::Duration::from_millis(300)); return; }
            //@hook slow_writer_end if j.stop { j.data=Vec::new(); drop(j); let t=pruv_clock::Instant::now(); while !PRUV_HOOK_ENDING.swap(false,::std::sync::atomic::Ordering::SeqCst) && t.elapsed()<::std::time::Duration::from_secs(1) { ::std::thread::yield_now(); } ::std::thread::sleep(::std::time::Duration::from_micros(300)); return; }
            if j.stop { j.data=Vec::new(); return; }
            let a=j.off; let end=j.data.len(); let b=(a+scratch.len()).min(end);
            // A blocked writer may outlive the deadline. Own at most one piece outside
            // the lock so the caller can release the remaining request on timeout.
            let small;
            let piece=if end<=scratch.len() {
                small=::std::mem::take(&mut j.data);
                &small[..]
            } else {
                scratch[..b-a].copy_from_slice(&j.data[a..b]);
                &scratch[..b-a]
            };
            drop(j);
            let r=::std::io::Write::write_all(&mut s,piece);
            let mut j=m.lock().unwrap_or_else(|e| e.into_inner());
            match r { Ok(())=>{ j.off=b; if b==end { j.busy=false; j.data=Vec::new(); j.off=0; } cv.notify_all(); }, Err(_)=>{ j.err=true; j.busy=false; j.data=Vec::new(); cv.notify_all(); return; } }
        }
    }));
    if let Err(p)=result { { let mut j=m.lock().unwrap_or_else(|e| e.into_inner()); j.err=true; j.busy=false; j.data=Vec::new(); cv.notify_all(); } ::std::panic::resume_unwind(p); }
}
fn pruv_ev_writer_start(l: &mut pruv_Loop, i: usize) -> bool {
    if l.writers[i].is_some() { return true; }
    let s=match &mut l.slots[i] { PruvEvResource::Process(p)=>p.stdin.take(), _=>None };
    let s=match s { Some(s)=>s, None=>return false };
    let job: PruvEvJobRef=::std::sync::Arc::new((::std::sync::Mutex::new(PruvEvJob { data: Vec::new(), off: 0, busy: false, err: false, stop: false, done: false }), ::std::sync::Condvar::new()));
    let j2=job.clone();
    match pruv_ev_spawn(move || pruv_ev_writer(s,j2)) { Some(h)=>{ l.writers[i]=Some(PruvEvWriter { job, h: Some(h), left: false }); true }, None=>false }
}
fn pruv_ev_writer_stop(l: &mut pruv_Loop, i: usize) { if let Some(w)=&l.writers[i] { let (m,cv)=&*w.job; m.lock().unwrap_or_else(|e| e.into_inner()).stop=true; cv.notify_all(); } }
// half-close: the slot keeps running and is not failed; stdin is released (by the writer after its current piece)
fn pruv_ev_half(l: &mut pruv_Loop, i: usize) { pruv_ev_writer_stop(l,i); if let PruvEvResource::Process(p)=&mut l.slots[i] { p.stdin=None; p.stdin_open=false; if let Some(s)=p.session.as_mut() { s.close_stdin(); } } l.public[i].open=false; }
fn pruv_ev_socket(mut l: pruv_Loop, mut s: pruv_Socket) -> pruv_Loop {
    l.last=-1;
    let i=match pruv_ev_free(&l) { Some(i) if l.error==0 && s.error==0=>i, _=>{ pruv_ev_fail(&mut l,1); return l; } };
    let stream=match s.stream.take() { Some(s)=>s, None=>{pruv_ev_fail(&mut l,2); return l;} };
    //@hook spawn pruv_ev_fail(&mut l,2); return l;
    // the loop reads and writes it without blocking; its write timeout stays the limit of one wait for room
    let limit=match (stream.write_timeout(), stream.set_nonblocking(true)) { (Ok(t), Ok(()))=>t, _=>{pruv_ev_fail(&mut l,2);return l;} };
    l.shared.state.lock().unwrap()[i]=PruvEvQueue::default();
    //@hook read l.shared.state.lock().unwrap()[i].err=3;
    l.slots[i]=PruvEvResource::Socket(stream,limit); l.public[i]=PruvEvPublic {kind:1,open:s.write_open,..Default::default()}; l.top=l.top.max(i+1); l.last=i as i64; l
}
fn pruv_ev_listener(mut l: pruv_Loop, mut x: pruv_Listener) -> pruv_Loop {
    l.last=-1;
    let i=match pruv_ev_free(&l) {Some(i) if l.error==0 && x.error==0=>i,_=>{pruv_ev_fail(&mut l,1);return l;}};
    let lis=match x.listener.take() {Some(x)=>x,None=>{pruv_ev_fail(&mut l,2);return l;}};
    //@hook spawn pruv_ev_fail(&mut l,2); return l;
    if lis.set_nonblocking(true).is_err() { pruv_ev_fail(&mut l,2); return l; }
    l.shared.state.lock().unwrap()[i]=PruvEvQueue::default();
    //@hook accept l.shared.state.lock().unwrap()[i].err=6;
    l.slots[i]=PruvEvResource::Listener(lis);l.public[i].kind=2;l.top=l.top.max(i+1);l.last=i as i64;l
}
fn pruv_ev_timer(mut l: pruv_Loop, ms: i64) -> pruv_Loop { l.last=-1; if let Some(i)=pruv_ev_free(&l) {if l.error==0 && (0..=86400000).contains(&ms) {l.slots[i]=PruvEvResource::Timer(pruv_clock::Instant::now()+::std::time::Duration::from_millis(ms as u64));l.public[i].kind=4;l.top=l.top.max(i+1);l.last=i as i64;return l;}} pruv_ev_fail(&mut l,1);l }
fn pruv_ev_process(mut l: pruv_Loop, mut p: pruv_Process) -> pruv_Loop {
    l.last=-1; let i=match pruv_ev_free(&l){Some(i) if l.error==0 && p.error==0 && p.session.is_none()=>i,_=>{let _=pruv_proc_finish(p,true);pruv_ev_fail(&mut l,1);return l;}};
    let mut forced=false;
    //@hook spawn forced=true;
    if forced {let _=pruv_proc_finish(p,true);pruv_ev_fail(&mut l,2);return l;}
    // Null streams have no route to attach. Only null stderr is publicly observed
    // on registration (R-6l-3); stdout EOF is still published by the first read.
    l.shared.state.lock().unwrap()[i]=PruvEvQueue{ended:[p.outq.is_none(),p.errq.is_none()],..Default::default()};
    for (k,q) in [&mut p.outq,&mut p.errq].into_iter().enumerate() { if let Some(q)=q { q.rx.attach(l.shared.clone(),i,k); if q.off<q.rest.len(){let mut state=l.shared.state.lock().unwrap(); let tail=if q.off==0 {::std::mem::take(&mut q.rest)} else {q.rest[q.off..].to_vec()}; state[i].bytes[k].push_front(tail);q.rest.clear();q.off=0;} } }
    // R-6l-5e: a direct pipe is non-blocking while the slot reads it; one that cannot be switched starts its reader
    // (a reader that cannot start is the setup error 2, reported by the next wait as a slot error)
    #[allow(unused_mut)] let mut bad=false;
    #[cfg(unix)]
    for q in [&mut p.outq,&mut p.errq] { if let Some(q)=q { if let Some(f)=q.pipe.as_ref() { if !pruv_ev_sys::set_nonblocking(::std::os::unix::io::AsRawFd::as_raw_fd(f),true) && !pruv_proc_start(q) { bad=true; } } } }
    if bad { l.shared.state.lock().unwrap()[i].err=2; }
    l.public[i]=PruvEvPublic{kind:3,open:p.stdin_open,ends:[false,p.errq.is_none()],..Default::default()};l.slots[i]=PruvEvResource::Process(p);l.top=l.top.max(i+1);l.last=i as i64;l
}
// R-6r-4a: one monotonic clock for every loop, in milliseconds since its first reading
fn pruv_ev_clock() -> i64 { static T0: ::std::sync::OnceLock<pruv_clock::Instant> = ::std::sync::OnceLock::new(); T0.get_or_init(pruv_clock::Instant::now).elapsed().as_millis().min(1u128 << 62) as i64 }
// R-6r-4a: wait for one event until the reading d; with no event the stored reading has reached d (a poll that ends
// early waits again), and the reading never goes back
fn pruv_ev_wait_until(mut l: pruv_Loop, d: i64) -> pruv_Loop {
    if l.error!=0 || d > l.now.saturating_add(86400000) { l.last=-1; pruv_ev_fail(&mut l,1); return l; }
    let start=l.now;
    loop {
        let t=pruv_ev_clock().max(start);
        l=pruv_ev_wait(l,(d.saturating_sub(t)).clamp(0,86400000));
        let t=pruv_ev_clock().max(start); l.now=t;
        if l.error!=0 || l.event_kind!=0 || t>=d { return l; }
    }
}
// the first ready slot after the cursor with its event kind, else the earliest deadline to wait for
fn pruv_ev_scan(l: &pruv_Loop, q: &[PruvEvQueue], now: pruv_clock::Instant, deadline: Option<pruv_clock::Instant>) -> (Option<(usize,i64)>, Option<pruv_clock::Instant>) {
    let mut next=deadline;
    let from=if l.cursor+1<l.top {l.cursor+1} else {0};
    for step in 0..l.top {let i=(from+step)%l.top;if l.public[i].failed{continue;}
        let s=&q[i];
        let kind=match &l.slots[i] {
            PruvEvResource::Free=>0,
            PruvEvResource::Timer(t)=>{next=Some(next.map_or(*t,|x|x.min(*t)));if *t<=now{4}else{0}},
            PruvEvResource::Listener(..)=>if !s.pending.is_empty(){2}else if s.err!=0 && !s.reported {5}else{0},
            _=>if s.ready[0] || s.ready[1] || s.bytes.iter().any(|b|!b.is_empty()){1}else if s.err!=0 && !s.reported {5}else if s.ended[0] && (l.public[i].kind==1 || s.ended[1]) && !s.reported {3}else{0},
        };
        if kind!=0 { return (Some((i,kind)),next); }
    }
    (None,next)
}
fn pruv_ev_wait(mut l: pruv_Loop, ms: i64) -> pruv_Loop {
    l.last=-1; if l.error!=0 || !(-1..=86400000).contains(&ms){pruv_ev_fail(&mut l,1);return l;}
    l.event_slot=-1;l.event_kind=0; let deadline=if ms<0 {None}else{Some(pruv_clock::Instant::now()+::std::time::Duration::from_millis(ms as u64))};
    let sh=l.shared.clone();
    loop {
        let mut q=sh.state.lock().unwrap(); let mut now=pruv_clock::Instant::now();
        let (mut event,next)=pruv_ev_scan(&l,&q,now,deadline);
        // no readiness of the last poll is left unused: look at the descriptors again, waiting only when no event is at hand
        if !(0..l.top).any(|i| !l.public[i].failed && (q[i].ready[0] || q[i].ready[1])) {
            let fed=pruv_ev_collect(&mut l,&q,None);
            if !l.fds.is_empty() {
                drop(q);
                let mut ms=pruv_ev_ms(if event.is_some() {Some(now)} else {next});
                if fed && ms!=0 { ms=pruv_ev_arm(&mut l,ms); }
                pruv_ev_turn(&mut l,ms,true);
                q=sh.state.lock().unwrap(); now=pruv_clock::Instant::now();
                event=pruv_ev_scan(&l,&q,now,deadline).0;
            } else if event.is_none() && deadline.map_or(true,|d|now<d) {
                // only timers and thread-fed slots are left: the condvar wait
                if let Some(d)=next {drop(sh.cv.wait_timeout(q,d.saturating_duration_since(now)).unwrap());} else {drop(sh.cv.wait(q).unwrap());}
                continue;
            }
        }
        if let Some((i,k))=event {
            l.cursor=i;l.event_slot=i as i64;l.event_kind=k;
            // ready data is reported once per poll; reported twice with no read since, the next poll queues it
            if k==1 { for s in 0..2 { if q[i].ready[s] { q[i].ready[s]=false; q[i].seen[s]=q[i].seen[s].saturating_add(1); } } }
            if k==3 {q[i].reported=true;} let err=q[i].err;drop(q);if k==5{pruv_ev_mark(&mut l,i,err);}if k==4{l.slots[i]=PruvEvResource::Free;l.public[i]=PruvEvPublic::default();pruv_ev_trim(&mut l);}return l;
        }
        if deadline.map_or(false,|d|now>=d){return l;}
    }
}
fn pruv_ev_read(mut l: pruv_Loop, slot: i64, stream: i64, max: i64, proc: bool) -> pruv_Loop {
    l.buf.clear();
    if !(1..=(1i64<<40)).contains(&max) { pruv_ev_fail(&mut l, 1); return l; }
    pruv_ev_read_queue(l, slot, stream, max.min(1048576) as usize, proc, None).0
}
fn pruv_ev_read_into(l: pruv_Loop, slot: i64, stream: i64, dst: &mut [u8], n: &mut i64, proc: bool) -> pruv_Loop {
    let (l, count) = pruv_ev_read_queue(l, slot, stream, dst.len(), proc, Some(dst));
    *n = count as i64;
    l
}
fn pruv_ev_read_queue(mut l: pruv_Loop, slot: i64, stream: i64, max: usize, proc: bool, dst: Option<&mut [u8]>) -> (pruv_Loop, usize) {
    l.last = -1;
    if !pruv_ev_valid(&l, slot, if proc { 3 } else { 1 }) || !(1..=2).contains(&stream) {
        pruv_ev_fail(&mut l, 1);
        return (l, 0);
    }
    let i = slot as usize;
    let k = (stream - 1) as usize;
    if l.public[i].failed { return (l, 0); }
    let sh = l.shared.clone();
    let mut q = sh.state.lock().unwrap();
    let bytes = &mut q[i].bytes[k];
    let n = max.min(bytes.len());
    if n > 0 {
        q[i].seen[k] = 0;
        q[i].ready[k] = false;
        let bytes = &mut q[i].bytes[k];
        if let Some(dst) = dst {
            bytes.copy_out(&mut dst[..n]);
        } else if bytes.off == 0 && bytes.chunks.front().map(Vec::len) == Some(n) {
            // The loop owns the destination, so a complete queued chunk can move intact.
            l.buf = bytes.take_front();
        } else {
            let start = l.buf.len();
            l.buf.resize(start + n, 0);
            bytes.copy_out(&mut l.buf[start..]);
        }
        sh.cv.notify_all();
    } else if bytes.is_empty() {
        // a socket or direct pipe with nothing queued is read now, on the caller thread, straight into the caller's
        // buffer (ev_read / ev_proc_read: into the loop buffer, at most one chunk); nothing ready gives 0 bytes, as an empty queue
        if q[i].err == 0 && !q[i].ended[k] {
            // a data event reported for this stream and not yet answered by a read
            let reported = q[i].seen[k] > 0;
            q[i].ready[k] = false;
            // an empty destination still observes end of file: the stream is read once into the queue (bytes stay
            // queued for the next read), an end of file is published below
            if max == 0 { pruv_ev_fill(&mut l.slots[i], &mut l.rbuf, &mut q[i], k); }
            else {
                let lim = max.min(PRUV_EV_READ_CAP);
                let r = match dst {
                    Some(dst) => pruv_ev_recv(&mut l.slots[i], k, &mut dst[..lim]),
                    None => {
                        pruv_ev_room(&mut l.rbuf);
                        let r = pruv_ev_recv(&mut l.slots[i], k, &mut l.rbuf[..lim.min(PRUV_EV_CHUNK)]);
                        if let Ok(Some(m)) = r { if m * 4 < PRUV_EV_CHUNK { l.buf.extend_from_slice(&l.rbuf[..m]); } else { l.buf = pruv_ev_chunk(&mut l.rbuf, m); } }
                        r
                    }
                };
                match r {
                    Ok(Some(0)) => q[i].ended[k] = true,
                    Ok(Some(m)) => { q[i].seen[k] = 0; return (l, m); }
                    Ok(None) => return (l, 0),
                    Err(()) => q[i].err = if proc { 7 } else { 3 },
                }
            }
            // the read that answers a data event leaves an end or error it finds to the next wait, which reports it
            // as its own event
            if reported && (q[i].ended[k] || q[i].err != 0) { q[i].seen[k] = 0; return (l, 0); }
        }
        if q[i].err != 0 {
            let e = q[i].err;
            drop(q);
            pruv_ev_mark(&mut l, i, e);
            return (l, 0);
        }
        if q[i].ended[k] {
            // R-6n-2a: test-only `end_defer` hook: the first empty process read of each stream after the end
            // event returns zero bytes without publishing its end once (one bit per slot index and stream for all 4096 slots, per program run)
            //@hook end_defer { const Z: ::std::sync::atomic::AtomicU64 = ::std::sync::atomic::AtomicU64::new(0); static D: [::std::sync::atomic::AtomicU64; 128] = [Z; 128]; let x = i * 2 + k; let b = 1u64 << (x % 64); if proc && q[i].reported && !l.public[i].ends[k] && D[x / 64].fetch_or(b, ::std::sync::atomic::Ordering::SeqCst) & b == 0 { return (l, 0); } }
            l.public[i].ends[k] = true;
            l.public[i].eof = l.public[i].ends[0] && (!proc || l.public[i].ends[1]);
            if l.public[i].eof { q[i].reported = true; }
        }
    }
    (l, n)
}
fn pruv_ev_write(mut l: pruv_Loop, slot: i64, data: &[u8], action: i64) -> pruv_Loop {
    l.last=-1;let proc=action>=2; if !pruv_ev_valid(&l,slot,if proc{3}else{1}) || !l.public[slot as usize].open {pruv_ev_fail(&mut l,1);return l;}let i=slot as usize;let mut code=0;
    //@hook write if !proc {code=4;}
    //@hook write_timeout if !proc {code=5;}
    //@hook proc_io if proc {code=7;}
    if code==0 && proc && l.writers[i].is_some() {
        let job=l.writers[i].as_ref().unwrap().job.clone(); let (m,cv)=&*job; let mut j=m.lock().unwrap_or_else(|e| e.into_inner());
        if action==3 { j.stop=true; cv.notify_all(); } else if j.err { code=7; } else if !data.is_empty() { j.data=data.to_vec(); j.off=0; j.busy=true; cv.notify_all(); while j.busy && !j.err { j=cv.wait(j).unwrap_or_else(|e| e.into_inner()); } if j.err { code=7; } }
    } else if code==0 {
        if matches!(l.slots[i],PruvEvResource::Socket(..)) {
            if action==1 { if let PruvEvResource::Socket(s,_)=&l.slots[i] { if s.shutdown(::std::net::Shutdown::Write).is_err() { code=4; } } }
            else { code=pruv_ev_send(&mut l,i,data); }
        } else if action==3 { if let PruvEvResource::Process(p)=&mut l.slots[i] { p.stdin=None; } }
        // a blocking stdin write of a loop that reads descriptors itself goes on reading them while it waits for room
        else if cfg!(any(unix,windows)) && pruv_ev_sources(&l) { if pruv_ev_stdin(&mut l,i,data,None)!=0 { code=7; } }
        else if let PruvEvResource::Process(p)=&mut l.slots[i] { if p.stdin.as_mut().map_or(true,|s|::std::io::Write::write_all(s,data).is_err()){code=7;} }
    }
    if code!=0{let eof=l.public[i].eof;pruv_ev_mark(&mut l,i,code);l.public[i].eof=eof;}else if action==1 || action==3 {l.public[i].open=false; if action==3 { if let PruvEvResource::Process(p)=&mut l.slots[i] { if let Some(s)=p.session.as_mut() { s.close_stdin(); } } } }l
}
// the whole of data to a socket slot: 0, 4 write error, 5 no room within the socket's write timeout. While it has no
// room the loop goes on reading (a peer that answers as it reads is never stalled by the write)
fn pruv_ev_send(l: &mut pruv_Loop, i: usize, data: &[u8]) -> i64 {
    let mut off=0usize; let mut until: Option<pruv_clock::Instant>=None;
    while off<data.len() {
        let (r,limit,fd)=match &l.slots[i] { PruvEvResource::Socket(s,t)=>(::std::io::Write::write(&mut &*s,&data[off..]),*t,pruv_ev_os::raw(s)), _=>return 4 };
        match r {
            Ok(0)=>return 4,
            Ok(n)=>{ off+=n; until=None; }
            Err(e) if e.kind()==::std::io::ErrorKind::Interrupted=>{},
            Err(e) if e.kind()==::std::io::ErrorKind::WouldBlock=>{
                let now=pruv_clock::Instant::now(); if until.is_none() { until=limit.map(|t| now+t); }
                if until.map_or(false,|d| now>=d) { return 5; }
                pruv_ev_pump(l,Some((fd,pruv_ev_os::POLLOUT)),until);
            },
            Err(e)=>return if pruv_net_timed_out(&e) {5} else {4},
        }
    }
    0
}
// on unix ev_proc_write_for writes the caller's borrowed bytes on the caller thread, as the hand
// does: the pipe is non-blocking for the call (its flags are restored after) and `poll(POLLOUT)` waits for room until
// the deadline. No copy of the request and no thread; a write that misses the deadline half-closes stdin at once, so
// nothing of the request outlives the call. Other targets keep the stdin writer thread above.
#[cfg(unix)]
mod pruv_ev_sys {
    #[repr(C)] pub struct PollFd { pub fd: i32, pub events: i16, pub revents: i16 }
    // nfds_t: unsigned long on Linux / Android and Solaris / illumos, unsigned int on the Apple and BSD targets
    #[cfg(any(target_os="linux",target_os="android",target_os="solaris",target_os="illumos"))] pub type Nfds = ::std::os::raw::c_ulong;
    #[cfg(not(any(target_os="linux",target_os="android",target_os="solaris",target_os="illumos")))] pub type Nfds = ::std::os::raw::c_uint;
    // the O_NONBLOCK bit of each unix target the direct paths claim (R-6l-5d, R-6l-5e); 0 = not claimed: that target
    // keeps the writer / reader threads. F_GETFL 3, F_SETFL 4 and the poll bits are the same on all of them
    #[cfg(all(any(target_os="linux",target_os="android"),not(any(target_arch="mips",target_arch="mips64",target_arch="mips32r6",target_arch="mips64r6",target_arch="sparc",target_arch="sparc64"))))] pub const O_NONBLOCK: i32 = 0o4000;
    #[cfg(all(any(target_os="linux",target_os="android"),any(target_arch="mips",target_arch="mips64",target_arch="mips32r6",target_arch="mips64r6")))] pub const O_NONBLOCK: i32 = 0o200;
    #[cfg(all(any(target_os="linux",target_os="android"),any(target_arch="sparc",target_arch="sparc64")))] pub const O_NONBLOCK: i32 = 0x4000;
    #[cfg(any(target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos",target_os="freebsd",target_os="netbsd",target_os="openbsd",target_os="dragonfly"))] pub const O_NONBLOCK: i32 = 4;
    #[cfg(any(target_os="solaris",target_os="illumos"))] pub const O_NONBLOCK: i32 = 0x80;
    #[cfg(not(any(target_os="linux",target_os="android",target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos",target_os="freebsd",target_os="netbsd",target_os="openbsd",target_os="dragonfly",target_os="solaris",target_os="illumos")))] pub const O_NONBLOCK: i32 = 0;
    pub const F_GETFL: i32 = 3; pub const F_SETFL: i32 = 4; pub const POLLIN: i16 = 1; pub const POLLOUT: i16 = 4;
    // POLLERR | POLLHUP | POLLNVAL
    pub const POLLBAD: i16 = 0x38;
    // the bit that says a socket's peer has shut its side down, so what is readable may be the end: POLLRDHUP on Linux
    // (asked for), POLLHUP on the Apple targets; 0 = not claimed: a ready socket is read at once
    #[cfg(all(any(target_os="linux",target_os="android"),not(any(target_arch="sparc",target_arch="sparc64"))))] pub const POLLFIN: i16 = 0x2000;
    #[cfg(any(target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos"))] pub const POLLFIN: i16 = 0x10;
    #[cfg(not(any(all(any(target_os="linux",target_os="android"),not(any(target_arch="sparc",target_arch="sparc64"))),target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos")))] pub const POLLFIN: i16 = 0;
    pub type Raw = i32;
    pub fn raw<T: ::std::os::unix::io::AsRawFd>(x: &T) -> Raw { x.as_raw_fd() }
    // false: the poll failed (errno)
    pub fn wait(fds: &mut [PollFd], ms: i32) -> bool { unsafe { poll(fds.as_mut_ptr(), fds.len() as Nfds, ms) >= 0 } }
    // the blocking flag of a pipe read end the runtime owns alone: true = done (or already so)
    pub fn set_nonblocking(fd: i32, on: bool) -> bool {
        if O_NONBLOCK == 0 { return false; }
        loop {
            let fl = unsafe { fcntl(fd, F_GETFL) };
            if fl < 0 { if ::std::io::Error::last_os_error().kind() == ::std::io::ErrorKind::Interrupted { continue; } return false; }
            let want = if on { fl | O_NONBLOCK } else { fl & !O_NONBLOCK };
            if want == fl { return true; }
            if unsafe { fcntl(fd, F_SETFL, want) } >= 0 { return true; }
            if ::std::io::Error::last_os_error().kind() != ::std::io::ErrorKind::Interrupted { return false; }
        }
    }
    unsafe extern "C" { pub fn fcntl(fd: i32, cmd: i32, ...) -> i32; pub fn poll(fds: *mut PollFd, n: Nfds, timeout: i32) -> i32; }
    // the kernel's ready set of the wait: a descriptor is registered once and a wait returns only the ready ones, so an
    // idle descriptor costs nothing per wait (epoll on Linux / Android, level triggered; EPOLL* = POLL* in the low bits)
    #[cfg(any(target_os="linux",target_os="android"))]
    #[cfg_attr(target_arch="x86_64", repr(C, packed))] #[cfg_attr(not(target_arch="x86_64"), repr(C))]
    #[derive(Clone, Copy)] pub struct EpollEvent { events: u32, data: u64 }
    #[cfg(any(target_os="linux",target_os="android"))]
    pub struct Set { fd: ::std::os::unix::io::OwnedFd, got: Vec<EpollEvent> }
    #[cfg(any(target_os="linux",target_os="android"))]
    impl Set {
        pub fn new() -> Option<Set> {
            // EPOLL_CLOEXEC is O_CLOEXEC
            let fd = unsafe { epoll_create1(if cfg!(any(target_arch="sparc",target_arch="sparc64")) { 0x400000 } else { 0x80000 }) };
            if fd < 0 { return None; }
            Some(Set { fd: unsafe { ::std::os::unix::io::FromRawFd::from_raw_fd(fd) }, got: Vec::new() })
        }
        fn ctl(&mut self, op: i32, fd: Raw, events: u32, key: usize) -> bool { let mut e = EpollEvent { events, data: key as u64 }; unsafe { epoll_ctl(raw(&self.fd), op, fd, &mut e) == 0 } }
        pub fn add(&mut self, fd: Raw, events: i16, key: usize) -> bool { self.ctl(1, fd, events as u16 as u32, key) }
        pub fn del(&mut self, fd: Raw, _key: usize) { let _ = self.ctl(2, fd, 0, 0); }
        // false: the wait failed (errno)
        pub fn wait(&mut self, ms: i32, n: usize, mut found: impl FnMut(usize, i16)) -> bool {
            self.got.resize(n.max(1), EpollEvent { events: 0, data: 0 });
            let got = unsafe { epoll_wait(raw(&self.fd), self.got.as_mut_ptr(), self.got.len() as i32, ms) };
            if got < 0 { return false; }
            for e in &self.got[..got as usize] { let (events, data) = (e.events, e.data); found(data as usize, events as i16); }
            true
        }
    }
    // a descriptor that polls readable once the child exits (a pidfd on Linux, a kqueue watch on Apple); None (an older
    // kernel, another system): the caller looks again in steps
    #[cfg(all(any(target_os="linux",target_os="android"),any(target_arch="x86_64",target_arch="x86",target_arch="aarch64",target_arch="arm",target_arch="riscv64")))]
    pub fn exit_watch(pid: u32) -> Option<::std::os::unix::io::OwnedFd> {
        unsafe extern "C" { fn syscall(number: ::std::os::raw::c_long, ...) -> ::std::os::raw::c_long; }
        let fd = unsafe { syscall(434, pid, 0u32) } as i32; // pidfd_open
        if fd < 0 { return None; }
        Some(unsafe { ::std::os::unix::io::FromRawFd::from_raw_fd(fd) })
    }
    #[cfg(all(any(target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos"),target_pointer_width="64"))]
    pub fn exit_watch(pid: u32) -> Option<::std::os::unix::io::OwnedFd> {
        let set = Set::new()?;
        // EVFILT_PROC, EV_ADD | EV_ONESHOT, NOTE_EXIT; the queue itself polls readable once the event is pending
        let c = Kevent { ident: pid as usize, filter: -5, flags: 0x11, fflags: 0x80000000, data: 0, udata: 0 };
        if unsafe { kevent(raw(&set.fd), &c, 1, ::std::ptr::null_mut(), 0, ::std::ptr::null()) } != 0 { return None; }
        Some(set.fd)
    }
    #[cfg(not(any(all(any(target_os="linux",target_os="android"),any(target_arch="x86_64",target_arch="x86",target_arch="aarch64",target_arch="arm",target_arch="riscv64")),all(any(target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos"),target_pointer_width="64"))))]
    pub fn exit_watch(_pid: u32) -> Option<::std::os::unix::io::OwnedFd> { None }
    #[cfg(any(target_os="linux",target_os="android"))]
    unsafe extern "C" { pub fn epoll_create1(flags: i32) -> i32; pub fn epoll_ctl(set: i32, op: i32, fd: i32, event: *mut EpollEvent) -> i32; pub fn epoll_wait(set: i32, events: *mut EpollEvent, n: i32, timeout: i32) -> i32; }
    // the same on the 64-bit Apple targets with kqueue: an end of file (EV_EOF) is the POLLHUP of poll
    #[cfg(all(any(target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos"),target_pointer_width="64"))]
    #[repr(C)] #[derive(Clone, Copy)] pub struct Kevent { ident: usize, filter: i16, flags: u16, fflags: u32, data: isize, udata: usize }
    #[cfg(all(any(target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos"),target_pointer_width="64"))]
    #[repr(C)] pub struct Timespec { sec: i64, nsec: i64 }
    #[cfg(all(any(target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos"),target_pointer_width="64"))]
    pub struct Set { fd: ::std::os::unix::io::OwnedFd, got: Vec<Kevent> }
    #[cfg(all(any(target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos"),target_pointer_width="64"))]
    impl Set {
        pub fn new() -> Option<Set> {
            let fd = unsafe { kqueue() };
            if fd < 0 { return None; }
            Some(Set { fd: unsafe { ::std::os::unix::io::FromRawFd::from_raw_fd(fd) }, got: Vec::new() })
        }
        // EVFILT_READ with EV_ADD (1) or EV_DELETE (2)
        fn ctl(&mut self, flags: u16, fd: Raw, key: usize) -> bool { let c = Kevent { ident: fd as usize, filter: -1, flags, fflags: 0, data: 0, udata: key }; unsafe { kevent(raw(&self.fd), &c, 1, ::std::ptr::null_mut(), 0, ::std::ptr::null()) == 0 } }
        pub fn add(&mut self, fd: Raw, _events: i16, key: usize) -> bool { self.ctl(1, fd, key) }
        pub fn del(&mut self, fd: Raw, _key: usize) { let _ = self.ctl(2, fd, 0); }
        pub fn wait(&mut self, ms: i32, n: usize, mut found: impl FnMut(usize, i16)) -> bool {
            self.got.resize(n.max(1), Kevent { ident: 0, filter: 0, flags: 0, fflags: 0, data: 0, udata: 0 });
            let t = Timespec { sec: (ms / 1000) as i64, nsec: (ms % 1000) as i64 * 1_000_000 };
            let limit: *const Timespec = if ms < 0 { ::std::ptr::null() } else { &t };
            let got = unsafe { kevent(raw(&self.fd), ::std::ptr::null(), 0, self.got.as_mut_ptr(), self.got.len() as i32, limit) };
            if got < 0 { return false; }
            // EV_EOF 0x8000 (with a socket error in fflags), EV_ERROR 0x4000
            for e in &self.got[..got as usize] { found(e.udata, POLLIN | if e.flags & 0x8000 != 0 { if e.fflags != 0 { 0x18 } else { 0x10 } } else { 0 } | if e.flags & 0x4000 != 0 { 8 } else { 0 }); }
            true
        }
    }
    #[cfg(all(any(target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos"),target_pointer_width="64"))]
    unsafe extern "C" { pub fn kqueue() -> i32; pub fn kevent(set: i32, changes: *const Kevent, n_changes: i32, events: *mut Kevent, n_events: i32, timeout: *const Timespec) -> i32; }
    // the other unix targets poll
    #[cfg(not(any(target_os="linux",target_os="android",all(any(target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos"),target_pointer_width="64"))))]
    pub struct Set {}
    #[cfg(not(any(target_os="linux",target_os="android",all(any(target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos"),target_pointer_width="64"))))]
    impl Set {
        pub fn new() -> Option<Set> { None }
        pub fn add(&mut self, _fd: Raw, _events: i16, _key: usize) -> bool { false }
        pub fn del(&mut self, _fd: Raw, _key: usize) {}
        pub fn wait(&mut self, _ms: i32, _n: usize, _found: impl FnMut(usize, i16)) -> bool { false }
    }
}
#[cfg(unix)]
use self::pruv_ev_sys as pruv_ev_os;
#[cfg(windows)]
use self::pruv_ev_win as pruv_ev_os;
// a target with neither poll: every poll "fails", so each non-blocking descriptor is tried in turn
#[cfg(not(any(unix,windows)))]
mod pruv_ev_os {
    pub struct PollFd { pub fd: Raw, pub events: i16, pub revents: i16 }
    pub const POLLIN: i16 = 1; pub const POLLOUT: i16 = 4; pub const POLLBAD: i16 = 0x38; pub const POLLFIN: i16 = 0;
    pub type Raw = i32;
    pub fn raw<T>(_x: &T) -> Raw { 0 }
    pub fn exit_watch(_pid: u32) -> Option<()> { None }
    pub fn wait(_fds: &mut [PollFd], _ms: i32) -> bool { false }
    pub struct Set {}
    impl Set {
        pub fn new() -> Option<Set> { None }
        pub fn add(&mut self, _fd: Raw, _events: i16, _key: usize) -> bool { false }
        pub fn del(&mut self, _fd: Raw, _key: usize) {}
        pub fn wait(&mut self, _ms: i32, _n: usize, _found: impl FnMut(usize, i16)) -> bool { false }
    }
}
// 0: all written, 1: write error, 2: deadline passed with bytes left
#[cfg(unix)]
// while the write waits for room, every descriptor the loop reads is polled too and read into its slot queue
// (up to the 1 MiB cap), so a child that answers as it reads is never stalled by the write
fn pruv_ev_write_direct(l: &mut pruv_Loop, s: &mut ::std::process::ChildStdin, data: &[u8], deadline: Option<pruv_clock::Instant>) -> u8 {
    use pruv_ev_sys::*;
    let fd=::std::os::unix::io::AsRawFd::as_raw_fd(s);
    let fl=unsafe { fcntl(fd,F_GETFL) };
    if fl<0 || (fl & O_NONBLOCK==0 && unsafe { fcntl(fd,F_SETFL,fl | O_NONBLOCK) }<0) { return 1; }
    let mut off=0usize; let mut r=0u8;
    //@hook write_for r=1;
    // the first write is always tried; every later one (after a partial write, EINTR or a poll return) only before
    // the deadline, so a write never succeeds past it
    let mut first=true;
    while r==0 && off<data.len() {
        if !first && deadline.map_or(false,|d| pruv_clock::Instant::now()>=d) { r=2; break; }
        first=false;
        match ::std::io::Write::write(s,&data[off..]) {
            Ok(0)=>r=1, Ok(n)=>off+=n,
            Err(e) if e.kind()==::std::io::ErrorKind::Interrupted=>{},
            Err(e) if e.kind()==::std::io::ErrorKind::WouldBlock=>{
                if deadline.map_or(false,|d| pruv_clock::Instant::now()>=d) { r=2; break; }
                // the loop's sources are read while the write waits, so a child that answers as it reads is never stalled
                pruv_ev_pump(l,Some((fd,pruv_ev_os::POLLOUT)),deadline);
            },
            Err(_)=>r=1,
        }
    }
    // a failed restore must not leave a non-blocking stdin behind: it counts as a write error (the caller half-closes)
    if fl & O_NONBLOCK==0 {
        loop { if unsafe { fcntl(fd,F_SETFL,fl) }>=0 { break; } if ::std::io::Error::last_os_error().kind()!=::std::io::ErrorKind::Interrupted { if r==0 { r=1; } break; } }
    }
    r
}
// the stdin write of process slot i, with the pipe taken out of the slot so the loop can read while the write waits
#[cfg(any(unix,windows))]
fn pruv_ev_stdin(l: &mut pruv_Loop, i: usize, data: &[u8], deadline: Option<pruv_clock::Instant>) -> u8 {
    let Some(mut s)=(match &mut l.slots[i] { PruvEvResource::Process(p)=>p.stdin.take(), _=>None }) else { return 1 };
    let r=pruv_ev_write_direct(l,&mut s,data,deadline);
    if let PruvEvResource::Process(p)=&mut l.slots[i] { p.stdin=Some(s); }
    r
}
#[cfg(not(any(unix,windows)))]
fn pruv_ev_stdin(l: &mut pruv_Loop, i: usize, data: &[u8], deadline: Option<pruv_clock::Instant>) -> u8 { 1 }
#[cfg(any(unix,windows))]
fn pruv_ev_write_for(mut l: pruv_Loop, slot: i64, data: &[u8], ms: i64) -> pruv_Loop {
    #[cfg(unix)]
    if pruv_ev_sys::O_NONBLOCK == 0 { return pruv_ev_write_for_thread(l, slot, data, ms); }
    l.last=-1; if !pruv_ev_valid(&l,slot,3) || !l.public[slot as usize].open || !(0..=86400000).contains(&ms) {pruv_ev_fail(&mut l,1);return l;}
    let i=slot as usize; if data.is_empty() {return l;}
    let deadline=pruv_clock::Instant::now()+::std::time::Duration::from_millis(ms as u64);
    let r=pruv_ev_stdin(&mut l,i,data,Some(deadline));
    if r!=0 { pruv_ev_half(&mut l,i); }
    //@hook queue_len pruv_hook_queued(&l);
    l
}
// R-6l-5e: the direct receive path. Sockets and listeners, and on unix the output pipes no reader thread reads
// (`PruvProcStream.pipe`), are non-blocking and are read on the caller thread: every descriptor of the loop goes into
// one poll array, ev_read_into reads straight into the caller's buffer, with no queue copy and no thread. The slot
// queue only takes bytes read to tell data from the end, bytes of a stream ev_wait already reported ready twice that the
// caller did not read (and behind any queued bytes), and bytes read while a write or a process wait blocks (each up to
// the 1 MiB cap).
fn pruv_ev_pipe_of(st: &Option<PruvProcStream>) -> Option<&::std::fs::File> { st.as_ref().and_then(|q| q.pipe.as_ref()) }
fn pruv_ev_direct(p: &pruv_Process) -> bool { pruv_ev_pipe_of(&p.outq).is_some() || pruv_ev_pipe_of(&p.errq).is_some() }
// true while the loop has a descriptor it reads itself: a blocked call then goes on reading
fn pruv_ev_sources(l: &pruv_Loop) -> bool {
    l.slots[..l.top].iter().zip(&l.public).any(|(s,p)| !p.failed && match s { PruvEvResource::Socket(..) | PruvEvResource::Listener(..)=>true, PruvEvResource::Process(x)=>pruv_ev_direct(x), _=>false })
}
// every descriptor the loop reads, into its one poll array; `out` is the descriptor a blocked write waits for.
// True when a process slot is also fed by reader threads, which the poll does not see.
fn pruv_ev_collect(l: &mut pruv_Loop, q: &[PruvEvQueue], out: Option<(pruv_ev_os::Raw,i16)>) -> bool {
    use pruv_ev_os::{PollFd, POLLIN, POLLFIN, raw};
    l.fds.clear(); l.who.clear();
    let mut fed=false;
    for (i,s) in l.slots[..l.top].iter().enumerate() {
        if l.public[i].failed { continue; }
        let x=&q[i];
        match s {
            PruvEvResource::Socket(s,_)=>if x.err==0 && !x.ended[0] && x.bytes[0].len()<PRUV_EV_READ_CAP { l.fds.push(PollFd { fd: raw(s), events: POLLIN|POLLFIN, revents: 0 }); l.who.push((i,0)); },
            PruvEvResource::Listener(s)=>if x.err==0 && x.pending.len()<64 { l.fds.push(PollFd { fd: raw(s), events: POLLIN, revents: 0 }); l.who.push((i,2)); },
            PruvEvResource::Process(p)=>for (k,st) in [&p.outq,&p.errq].into_iter().enumerate() {
                if x.ended[k] || x.err!=0 { continue; }
                match pruv_ev_pipe_of(st) {
                    #[cfg(unix)]
                    Some(f)=>if x.bytes[k].len()<=PRUV_EV_READ_CAP { l.fds.push(PollFd { fd: raw(f), events: POLLIN, revents: 0 }); l.who.push((i,k)); },
                    _=>fed=true,
                }
            },
            _=>{}
        }
    }
    if let Some((fd,events))=out { l.fds.push(PollFd { fd, events, revents: 0 }); l.who.push((0,3)); }
    fed
}
// a poll timeout for the time left until `until`, rounded up (-1: no limit)
fn pruv_ev_ms(until: Option<pruv_clock::Instant>) -> i32 {
    until.map_or(-1,|d| (d.saturating_duration_since(pruv_clock::Instant::now()).as_micros().saturating_add(999)/1000).min(i32::MAX as u128) as i32)
}
// thread-fed slots end the poll with a loopback datagram. The first time there is no socket a send could have gone
// to yet, so the poll does not wait (the caller looks again); with no socket at all the wait is cut in slices
fn pruv_ev_arm(l: &mut pruv_Loop, ms: i32) -> i32 {
    if let Some(w)=l.shared.wake.get() { l.fds.push(pruv_ev_os::PollFd { fd: pruv_ev_os::raw(w), events: pruv_ev_os::POLLIN, revents: 0 }); l.who.push((0,4)); return ms; }
    let w=::std::net::UdpSocket::bind("127.0.0.1:0").ok().filter(|w| w.local_addr().and_then(|a| w.connect(a)).is_ok() && w.set_nonblocking(true).is_ok());
    match w { Some(w)=>{ let _=l.shared.wake.set(w); 0 }, None=>if ms<0 || ms>10 {10} else {ms} }
}
const PRUV_EV_OUT: usize = usize::MAX - 1;
// the ready set of `ev_wait` and what it holds (key and descriptor), in the order the collect produces: each wait
// registers only what changed. A blocked write, `ev_wait_for` and targets without a ready set poll the array. Windows
// waits through the set every time: a `WSAPoll` over sockets with a request of the set pending may not wake
struct PruvEvSet { os: Option<pruv_ev_os::Set>, armed: Vec<(usize,pruv_ev_os::Raw)>, off: bool }
fn pruv_ev_key(who: (usize,usize)) -> usize { if who.1==4 { usize::MAX } else { who.0*4+who.1 } }
// the descriptors of slot i leave the set before they are closed (their numbers are used again)
fn pruv_ev_forget(set: &mut PruvEvSet, i: usize) {
    if let Some(os)=set.os.as_mut() { set.armed.retain(|&(key,fd)| { let keep=key/4!=i; if !keep { os.del(fd,key); } keep }); }
}
// the wait of the collected descriptors through the ready set; None: there is none, the caller polls
fn pruv_ev_set_wait(l: &mut pruv_Loop, ms: i32) -> Option<bool> {
    if l.set.off { return None; }
    if l.set.os.is_none() { l.set.os=pruv_ev_os::Set::new(); }
    let set=&mut l.set;
    let Some(os)=set.os.as_mut() else { set.off=true; return None; };
    // most waits ask for what the set already holds; removals first: a number closed since the last wait may be in use again under another key
    // (the descriptor a blocked call waits for, the last entry, is not held: it may be one of the others too)
    let held=l.who.len()-(l.who.last()==Some(&(0,3))) as usize;
    let same=set.armed.len()==held && set.armed.iter().zip(l.who.iter().zip(&l.fds)).all(|(a,(w,f))| a.0==pruv_ev_key(*w) && a.1==f.fd);
    let mut ok=true;
    if !same {
    let mut n=0;
    for &(key,fd) in &set.armed { while n<held && pruv_ev_key(l.who[n])<key { n+=1; } if n==held || pruv_ev_key(l.who[n])!=key || l.fds[n].fd!=fd { os.del(fd,key); } }
    let mut a=0;
    for n in 0..held { let key=pruv_ev_key(l.who[n]); let f=&l.fds[n]; while a<set.armed.len() && set.armed[a].0<key { a+=1; } if set.armed.get(a)!=Some(&(key,f.fd)) { ok&=os.add(f.fd,f.events,key); } }
    set.armed.clear(); set.armed.extend(l.who[..held].iter().zip(&l.fds).map(|(w,f)|(pruv_ev_key(*w),f.fd)));
    }
    let out=l.fds.get(held).map(|f|(f.fd,f.events));
    if let Some((fd,events))=out { ok&=os.add(fd,events,PRUV_EV_OUT); }
    // a descriptor the set refuses: poll from now on
    if !ok { *set=PruvEvSet { os:None, armed:Vec::new(), off:true }; return None; }
    let (who,fds)=(&l.who[..held],&mut l.fds);
    let got=os.wait(ms,fds.len(),|key,revents| if key==PRUV_EV_OUT { fds[held].revents=revents; } else if let Ok(n)=who.binary_search_by_key(&key,|w|pruv_ev_key(*w)) { fds[n].revents=revents; });
    if let Some((fd,_))=out { os.del(fd,PRUV_EV_OUT); }
    Some(got)
}
// one poll of the collected descriptors and what it found. A stream with plain data is only marked ready when `lazy`
// (the caller's read takes it straight from the kernel), else it is read into its slot queue; a listener accepts
fn pruv_ev_turn(l: &mut pruv_Loop, ms: i32, lazy: bool) {
    use pruv_ev_os::{POLLIN, POLLBAD, POLLFIN};
    if l.fds.is_empty() { if ms>0 { ::std::thread::sleep(::std::time::Duration::from_millis(ms as u64)); } return; }
    let mut bad=false;
    //@hook poll_fail bad=true;
    if !bad { let ok=match if lazy || cfg!(windows) { pruv_ev_set_wait(l,ms) } else { None } { Some(ok)=>ok, None=>pruv_ev_os::wait(&mut l.fds,ms) }; bad=!ok && ::std::io::Error::last_os_error().kind()!=::std::io::ErrorKind::Interrupted; }
    // a poll that fails is not trusted: every descriptor is tried (none of them blocks), at most once a millisecond
    if bad { if ms!=0 { ::std::thread::sleep(::std::time::Duration::from_millis(1)); } for f in l.fds.iter_mut() { f.revents=POLLIN|POLLBAD; } }
    //@hook end_unseen for f in l.fds.iter_mut() { f.revents&=!POLLFIN; }
    let sh=l.shared.clone(); let mut q=sh.state.lock().unwrap();
    for n in 0..l.fds.len() {
        let r=l.fds[n].revents; if r==0 { continue; }
        let (i,k)=l.who[n];
        match k {
            2=>if let PruvEvResource::Listener(s)=&l.slots[i] { pruv_ev_accept_one(s,&mut q[i]); },
            3=>{},
            4=>{ let mut b=[0u8;16]; if let Some(w)=sh.wake.get() { while w.recv(&mut b).is_ok() {} } sh.woken.store(false,::std::sync::atomic::Ordering::SeqCst); },
            _=>{
                // where the end of a socket cannot be seen in the poll bits it is read now
                let blind=POLLFIN==0 && matches!(l.slots[i],PruvEvResource::Socket(..));
                if lazy && !blind && q[i].bytes[k].is_empty() && q[i].seen[k]<2 && r&POLLIN!=0 && r&(POLLBAD|POLLFIN)==0 { q[i].ready[k]=true; }
                else { pruv_ev_fill(&mut l.slots[i],&mut l.rbuf,&mut q[i],k); }
            }
        }
    }
}
// one round of a blocked call: wait until `out` is ready (takes bytes, or a child exited) or a source is ready, at most until `until`, and read what
// the sources have into their queues
fn pruv_ev_pump(l: &mut pruv_Loop, out: Option<(pruv_ev_os::Raw,i16)>, until: Option<pruv_clock::Instant>) {
    let sh=l.shared.clone();
    { let q=sh.state.lock().unwrap(); pruv_ev_collect(l,&q,out); }
    pruv_ev_turn(l,pruv_ev_ms(until),false);
}
// one connection the listener has ready joins its pending queue; an accept error is the slot error 6
fn pruv_ev_accept_one(s: &::std::net::TcpListener, q: &mut PruvEvQueue) {
    loop {
        match s.accept() {
            Ok((c,_))=>{ let _=c.set_nodelay(true); q.pending.push_back(c); },
            Err(e) if e.kind()==::std::io::ErrorKind::Interrupted=>continue,
            Err(e) if e.kind()==::std::io::ErrorKind::WouldBlock=>{},
            Err(_)=>q.err=6,
        }
        return;
    }
}
// one non-blocking read of stream k of a slot: Ok(Some(n)) bytes (0 = the end; dst is not empty), Ok(None) nothing now
// or nothing to read here, Err = read error. A pipe is released at its end or on an error
fn pruv_ev_recv(s: &mut PruvEvResource, k: usize, dst: &mut [u8]) -> Result<Option<usize>,()> {
    let got=loop {
        let got=match s {
            PruvEvResource::Socket(s,_) if k==0=>::std::io::Read::read(&mut &*s,dst),
            PruvEvResource::Process(p)=>match pruv_ev_pipe_of(if k==0 {&p.outq} else {&p.errq}) { Some(f)=>::std::io::Read::read(&mut &*f,dst), None=>return Ok(None) },
            _=>return Ok(None),
        };
        match got { Err(e) if e.kind()==::std::io::ErrorKind::Interrupted=>{}, got=>break got }
    };
    let got=match got { Ok(n)=>Ok(Some(n)), Err(e) if e.kind()==::std::io::ErrorKind::WouldBlock=>return Ok(None), Err(_)=>Err(()) };
    if matches!(got,Ok(Some(0)) | Err(())) { if let PruvEvResource::Process(p)=s { if let Some(st)=if k==0 {&mut p.outq} else {&mut p.errq} { st.pipe=None; } } }
    got
}
fn pruv_ev_room(rbuf: &mut Vec<u8>) { if rbuf.is_empty() { *rbuf=vec![0u8; PRUV_EV_CHUNK]; } }
// one read into the slot queue (at most one chunk, under the cap); false = nothing read now
fn pruv_ev_fill(s: &mut PruvEvResource, rbuf: &mut Vec<u8>, qi: &mut PruvEvQueue, k: usize) -> bool {
    let socket=matches!(s,PruvEvResource::Socket(..));
    let len=qi.bytes[k].len();
    // at the cap a pipe is read one byte more, so an end of file right at the cap is still seen
    if qi.ended[k] || qi.err!=0 || len>PRUV_EV_READ_CAP || (socket && len==PRUV_EV_READ_CAP) { return false; }
    qi.ready[k]=false;
    pruv_ev_room(rbuf);
    let room=PRUV_EV_READ_CAP.saturating_sub(len).clamp(1,PRUV_EV_CHUNK);
    match pruv_ev_recv(s,k,&mut rbuf[..room]) {
        Ok(Some(0))=>qi.ended[k]=true,
        Ok(Some(n))=>{ let c=pruv_ev_chunk(rbuf,n); qi.bytes[k].push(c); }
        Ok(None)=>return false,
        Err(())=>qi.err=if socket {3} else {7},
    }
    true
}
// R-6l-5g: on windows ev_proc_write_for writes the caller's borrowed bytes on the caller thread too, as the
// hand does (`write_all` on the caller thread, no writer thread). std opens the runtime's end of a piped stdin with
// FILE_FLAG_OVERLAPPED, so each WriteFile is overlapped: the call waits on its event until the deadline; a write still
// pending then is cancelled (CancelIoEx) and always waited out (GetOverlappedResult) before the bytes are released, and
// the caller half-closes stdin. No copy of the request and no thread. The output pipes keep their reader threads (the
// hand reads with a thread on every target), so the child is never stalled by a full output pipe while the write waits;
// the loop's sockets are read between slices of the wait.
#[cfg(windows)]
mod pruv_ev_win {
    pub type H = *mut ::std::ffi::c_void;
    #[repr(C)] pub struct Overlapped { pub internal: usize, pub internal_high: usize, pub offset: u32, pub offset_high: u32, pub event: H }
    pub const ERROR_IO_PENDING: u32 = 997; pub const WAIT_OBJECT_0: u32 = 0; pub const WAIT_TIMEOUT: u32 = 258; pub const INFINITE: u32 = 0xFFFF_FFFF;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn WriteFile(h: H, buf: *const u8, n: u32, done: *mut u32, ov: *mut Overlapped) -> i32;
        pub fn CreateEventW(attr: *mut ::std::ffi::c_void, manual: i32, initial: i32, name: *const u16) -> H;
        pub fn WaitForSingleObject(h: H, ms: u32) -> u32;
        pub fn CancelIoEx(h: H, ov: *mut Overlapped) -> i32;
        pub fn GetOverlappedResult(h: H, ov: *mut Overlapped, done: *mut u32, wait: i32) -> i32;
        pub fn CloseHandle(h: H) -> i32;
        pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> H;
        pub fn GetLastError() -> u32;
    }
    // WSAPoll is the Windows shape of poll(2)
    #[repr(C)] pub struct PollFd { pub fd: Raw, pub events: i16, pub revents: i16 }
    // POLLRDNORM | POLLRDBAND, POLLWRNORM, POLLERR | POLLHUP | POLLNVAL; no bit is relied on for a peer's shutdown
    pub const POLLIN: i16 = 0x300; pub const POLLOUT: i16 = 0x10; pub const POLLBAD: i16 = 7; pub const POLLFIN: i16 = 0;
    pub type Raw = usize;
    pub fn raw<T: ::std::os::windows::io::AsRawSocket>(x: &T) -> Raw { x.as_raw_socket() as usize }
    pub fn wait(fds: &mut [PollFd], ms: i32) -> bool { unsafe { WSAPoll(fds.as_mut_ptr(), fds.len() as u32, ms) >= 0 } }
    // WSAPoll takes no process handle: a thread waits for the child and sends one datagram to a socket the poll takes
    pub fn exit_watch(pid: u32) -> Option<::std::net::UdpSocket> {
        let sock = ::std::net::UdpSocket::bind("127.0.0.1:0").ok()?;
        sock.connect(sock.local_addr().ok()?).ok()?;
        let send = sock.try_clone().ok()?;
        let h = unsafe { OpenProcess(0x0010_0000, 0, pid) }; // SYNCHRONIZE
        if h.is_null() { return None; }
        let h = h as usize;
        let waiter = move || { unsafe { WaitForSingleObject(h as H, INFINITE); CloseHandle(h as H); } let _ = send.send(&[1]); };
        if ::std::thread::Builder::new().spawn(waiter).is_err() { unsafe { CloseHandle(h as H); } return None; }
        Some(sock)
    }
    // the ready set of the wait, as on epoll: WSAPoll walks every socket on every call, so an idle one costs each wait.
    // Here each socket has one pending AFD poll request (what WSAPoll is built on) that completes on a completion port,
    // and a wait costs only the completions it takes. A completion ends its request and the next wait issues it again, so
    // readiness is level triggered. A request's memory is the kernel's until its completion is taken: a removed socket's
    // request is cancelled and freed then. A socket has never two polls pending, not even one of these and a `WSAPoll`:
    // one of the two may then not wake. A blocked write on a socket the set already reads widens that socket's request
    #[repr(C)] struct IoStatusBlock { status: usize, information: usize }
    #[repr(C)] struct AfdPoll { timeout: i64, count: u32, exclusive: u32, handle: usize, events: u32, status: i32 }
    // `main`: the key and events the set holds the socket for; `out`: the events of a blocked call (0: none)
    struct Op { io: IoStatusBlock, poll: AfdPoll, fd: Raw, base: usize, main: Option<(usize, u32)>, out: u32, issued: u32, pending: bool, cancelled: bool, dead: bool }
    impl Op { fn want(&self) -> u32 { self.main.map_or(0, |m| m.1) | self.out } }
    #[repr(C)] #[derive(Clone, Copy)] struct Completion { key: usize, op: usize, internal: usize, bytes: u32 }
    #[repr(C)] struct UnicodeString { length: u16, capacity: u16, buffer: *const u16 }
    #[repr(C)] struct ObjectAttributes { length: u32, root: H, name: *const UnicodeString, attributes: u32, security: H, quality: H }
    // AFD_POLL_RECEIVE | DISCONNECT | ACCEPT, AFD_POLL_SEND, and ABORT | LOCAL_CLOSE | CONNECT_FAIL (bad, in both)
    const AFD_BAD: u32 = 0x10 | 0x20 | 0x100; const AFD_READ: u32 = 0x1 | 0x8 | 0x80 | AFD_BAD; const AFD_WRITE: u32 = 0x4 | AFD_BAD;
    pub struct Set { afd: H, port: H, ops: Vec<*mut Op>, idle: Vec<*mut Op>, dying: usize, got: Vec<Completion> }
    // the set alone owns its requests, and the two handles may be used from any thread
    unsafe impl Send for Set {}
    unsafe impl Sync for Set {}
    impl Set {
        // None: no AFD device or port (the loop then polls)
        pub fn new() -> Option<Set> {
            let path: Vec<u16> = "\\Device\\Afd\\Pruv".encode_utf16().collect();
            let name = UnicodeString { length: (path.len() * 2) as u16, capacity: (path.len() * 2) as u16, buffer: path.as_ptr() };
            let null = ::std::ptr::null_mut();
            let attrs = ObjectAttributes { length: ::std::mem::size_of::<ObjectAttributes>() as u32, root: null, name: &name, attributes: 0, security: null, quality: null };
            let mut afd: H = null; let mut io = IoStatusBlock { status: 0, information: 0 };
            // SYNCHRONIZE, FILE_SHARE_READ | FILE_SHARE_WRITE, FILE_OPEN
            if unsafe { NtCreateFile(&mut afd, 0x0010_0000, &attrs, &mut io, ::std::ptr::null(), 0, 3, 1, 0, null, 0) } < 0 { return None; }
            let port = unsafe { CreateIoCompletionPort(afd, null, 0, 0) };
            if port.is_null() { unsafe { CloseHandle(afd); } return None; }
            Some(Set { afd, port, ops: Vec::new(), idle: Vec::new(), dying: 0, got: Vec::new() })
        }
        // issue the request of `op`; false: refused, no completion will follow
        fn issue(&self, op: *mut Op) -> bool {
            let size = ::std::mem::size_of::<AfdPoll>() as u32;
            unsafe {
                (*op).io.status = 0x103;
                (*op).issued = (*op).want();
                (*op).poll = AfdPoll { timeout: i64::MAX, count: 1, exclusive: 0, handle: (*op).base, events: (*op).issued, status: 0 };
                let poll = ::std::ptr::addr_of_mut!((*op).poll) as H;
                // IOCTL_AFD_POLL; STATUS_SUCCESS or STATUS_PENDING
                let st = NtDeviceIoControlFile(self.afd, ::std::ptr::null_mut(), ::std::ptr::null_mut(), op as H, ::std::ptr::addr_of_mut!((*op).io), 0x0001_2024, poll, size, poll, size);
                (*op).pending = st == 0 || st == 0x103;
                (*op).pending
            }
        }
        // the completion follows in either case
        fn cancel(&self, op: *mut Op) {
            let mut io = IoStatusBlock { status: 0, information: 0 };
            unsafe { NtCancelIoFileEx(self.afd, ::std::ptr::addr_of_mut!((*op).io), &mut io); }
        }
        fn find(&self, fd: Raw) -> Option<usize> { self.ops.iter().position(|&op| unsafe { (*op).fd } == fd) }
        pub fn add(&mut self, fd: Raw, events: i16, key: usize) -> bool {
            let mask = if events & POLLOUT != 0 { AFD_WRITE } else { AFD_READ };
            let old = self.find(fd).map(|at| self.ops[at]);
            let op = match old {
                Some(op) => op,
                None => {
                    let mut base = 0usize; let mut n = 0u32;
                    // SIO_BASE_HANDLE: the socket under any layered provider, which is the one AFD knows
                    if unsafe { WSAIoctl(fd, 0x4800_0022, ::std::ptr::null(), 0, &mut base as *mut usize as H, ::std::mem::size_of::<usize>() as u32, &mut n, ::std::ptr::null_mut(), ::std::ptr::null_mut()) } != 0 { return false; }
                    Box::into_raw(Box::new(Op { io: IoStatusBlock { status: 0, information: 0 }, poll: AfdPoll { timeout: 0, count: 0, exclusive: 0, handle: 0, events: 0, status: 0 }, fd, base, main: None, out: 0, issued: 0, pending: false, cancelled: false, dead: false }))
                }
            };
            let o = unsafe { &mut *op };
            if key == super::PRUV_EV_OUT { o.out = mask; } else { o.main = Some((key, mask)); }
            if old.is_none() {
                if !self.issue(op) { drop(unsafe { Box::from_raw(op) }); return false; }
                self.ops.push(op);
            } else if o.pending && !o.cancelled && o.want() & !o.issued != 0 {
                // the pending request does not ask for these events: it is issued again once its completion is taken
                o.cancelled = true; self.cancel(op);
            }
            true
        }
        pub fn del(&mut self, fd: Raw, key: usize) {
            let Some(at) = self.find(fd) else { return; };
            let op = self.ops[at];
            let o = unsafe { &mut *op };
            if key == super::PRUV_EV_OUT { o.out = 0; } else if o.main.map_or(false, |m| m.0 == key) { o.main = None; }
            if o.want() != 0 { return; }
            self.ops.swap_remove(at);
            self.idle.retain(|&x| x != op);
            if o.pending { o.dead = true; self.cancel(op); self.dying += 1; } else { drop(unsafe { Box::from_raw(op) }); }
        }
        // false: a request or the wait failed. Only an event ends the wait before its time; a wait of no time goes on past
        // completions that were left over, so that they do not hide a ready socket behind them
        pub fn wait(&mut self, ms: i32, n: usize, mut found: impl FnMut(usize, i16)) -> bool {
            self.got.resize(n.max(1), Completion { key: 0, op: 0, internal: 0, bytes: 0 });
            let until = if ms > 0 { Some(super::pruv_clock::Instant::now() + ::std::time::Duration::from_millis(ms as u64)) } else { None };
            loop {
                while let Some(op) = self.idle.pop() { if !self.issue(op) { self.idle.push(op); return false; } }
                let limit = match until { Some(d) => super::pruv_ev_ms(Some(d)) as u32, None => if ms < 0 { INFINITE } else { 0 } };
                let mut got = 0u32;
                if unsafe { GetQueuedCompletionStatusEx(self.port, self.got.as_mut_ptr(), self.got.len() as u32, &mut got, limit, 0) } == 0 { return unsafe { GetLastError() } == WAIT_TIMEOUT; }
                // `stale`: the batch held a completion of a removed or re-issued request (there is a finite number of them)
                let mut live = false;
                let mut stale = false;
                for c in &self.got[..got as usize] {
                    let op = c.op as *mut Op;
                    let o = unsafe { &mut *op };
                    o.pending = false;
                    if o.dead { stale = true; self.dying -= 1; drop(unsafe { Box::from_raw(op) }); continue; }
                    self.idle.push(op);
                    if o.cancelled { stale = true; o.cancelled = false; continue; }
                    // a failed request says nothing about the socket: it is tried
                    let failed = (o.io.status as i32) < 0;
                    let events = if failed { o.want() } else if o.poll.count > 0 { o.poll.events } else { 0 };
                    for (key, mask) in [o.main, if o.out != 0 { Some((super::PRUV_EV_OUT, o.out)) } else { None }].into_iter().flatten() {
                        if events & mask == 0 { continue; }
                        live = true;
                        found(key, if mask == AFD_WRITE { POLLOUT } else { POLLIN } | if failed || events & AFD_BAD != 0 { POLLBAD } else { 0 });
                    }
                }
                if (ms != 0 && live) || (ms == 0 && !stale) || self.ops.is_empty() { return true; }
            }
        }
    }
    impl Drop for Set {
        fn drop(&mut self) {
            while let Some(&op) = self.ops.last() {
                let (fd, key) = unsafe { (*op).out = 0; ((*op).fd, (*op).main.map_or(super::PRUV_EV_OUT, |m| m.0)) };
                self.del(fd, key);
            }
            // each cancelled request completes once and is freed then; one that does not arrive is left allocated
            for _ in 0..100 { if self.dying == 0 { break; } let _ = self.wait(10, self.dying, |_, _| {}); }
            unsafe { CloseHandle(self.afd); CloseHandle(self.port); }
        }
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateIoCompletionPort(file: H, port: H, key: usize, threads: u32) -> H;
        fn GetQueuedCompletionStatusEx(port: H, got: *mut Completion, n: u32, removed: *mut u32, ms: u32, alertable: i32) -> i32;
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtCreateFile(h: *mut H, access: u32, attrs: *const ObjectAttributes, io: *mut IoStatusBlock, size: *const i64, file_attrs: u32, share: u32, disposition: u32, options: u32, ea: H, ea_len: u32) -> i32;
        fn NtDeviceIoControlFile(h: H, event: H, apc: H, context: H, io: *mut IoStatusBlock, code: u32, input: H, input_len: u32, output: H, output_len: u32) -> i32;
        fn NtCancelIoFileEx(h: H, request: *mut IoStatusBlock, io: *mut IoStatusBlock) -> i32;
    }
    #[link(name = "ws2_32")]
    unsafe extern "system" {
        fn WSAIoctl(s: Raw, code: u32, input: *const u8, input_len: u32, output: H, output_len: u32, returned: *mut u32, overlapped: H, done: H) -> i32;
        fn WSAPoll(fds: *mut PollFd, n: u32, timeout: i32) -> i32;
    }
}
// 0: all written, 1: write error, 2: deadline passed with bytes left
#[cfg(windows)]
fn pruv_ev_write_direct(l: &mut pruv_Loop, s: &mut ::std::process::ChildStdin, data: &[u8], deadline: Option<pruv_clock::Instant>) -> u8 {
    use pruv_ev_win::*;
    let h=::std::os::windows::io::AsRawHandle::as_raw_handle(s) as H;
    let ev=unsafe { CreateEventW(::std::ptr::null_mut(),1,0,::std::ptr::null()) };
    if ev.is_null() { return 1; }
    let mut off=0usize; let mut r=0u8;
    //@hook write_for r=1;
    // the first write is always tried; every later one only before the deadline, so a write never succeeds past it
    let mut first=true;
    while r==0 && off<data.len() {
        if !first && deadline.map_or(false,|d| pruv_clock::Instant::now()>=d) { r=2; break; }
        first=false;
        let n=(data.len()-off).min(1<<30) as u32;
        let mut ov=Overlapped { internal: 0, internal_high: 0, offset: 0, offset_high: 0, event: ev };
        let mut done=0u32;
        if unsafe { WriteFile(h,data[off..].as_ptr(),n,&mut done,&mut ov) }==0 {
            if unsafe { GetLastError() }!=ERROR_IO_PENDING { r=1; break; }
            let w=loop {
                // the wait is measured from after the WriteFile call, so it never runs past the absolute deadline
                let mut ms=deadline.map_or(INFINITE,|d| ((d.saturating_duration_since(pruv_clock::Instant::now()).as_nanos()+999_999)/1_000_000).min((INFINITE-1) as u128) as u32);
                // a loop with sockets reads them between slices of the wait
                let reading=pruv_ev_sources(l);
                if reading { ms=ms.min(1); }
                let w=unsafe { WaitForSingleObject(ev,ms) };
                if w!=WAIT_TIMEOUT || !reading || deadline.map_or(false,|d| pruv_clock::Instant::now()>=d) { break w; }
                pruv_ev_pump(l,None,Some(pruv_clock::Instant::now()));
            };
            if w!=WAIT_OBJECT_0 { unsafe { CancelIoEx(h,&mut ov); } }
            // the pending write is waited out in every case: `ov` and the borrowed bytes stay alive until it ends
            let ok=unsafe { GetOverlappedResult(h,&mut ov,&mut done,1) }!=0;
            off+=done as usize;
            // a missed deadline is 2 even when the cancelled write finished meanwhile (stdin is half-closed, as on
            // unix); a failed wait is a write error
            if w==WAIT_TIMEOUT { r=2; break; }
            if w!=WAIT_OBJECT_0 || !ok { r=1; break; }
        } else { off+=done as usize; }
        if done==0 && r==0 && off<data.len() { r=1; }
    }
    unsafe { CloseHandle(ev); }
    r
}
#[cfg(not(any(unix,windows)))]
fn pruv_ev_write_for(l: pruv_Loop, slot: i64, data: &[u8], ms: i64) -> pruv_Loop { pruv_ev_write_for_thread(l, slot, data, ms) }
// the stdin writer thread path: targets without the direct write (neither unix nor windows, or a unix target with no
// claimed O_NONBLOCK)
#[allow(dead_code)]
fn pruv_ev_write_for_thread(mut l: pruv_Loop, slot: i64, data: &[u8], ms: i64) -> pruv_Loop {
    l.last=-1; if !pruv_ev_valid(&l,slot,3) || !l.public[slot as usize].open || !(0..=86400000).contains(&ms) {pruv_ev_fail(&mut l,1);return l;}
    let i=slot as usize; if data.is_empty() {return l;}
    let mut ok=pruv_ev_writer_start(&mut l,i); let mut timed=false;
    if ok {
        let job=l.writers[i].as_ref().unwrap().job.clone(); let (m,cv)=&*job; let mut j=m.lock().unwrap_or_else(|e| e.into_inner());
        if j.err { ok=false; } else {
            j.data=data.to_vec(); j.off=0; j.busy=true; cv.notify_all();
            let deadline=pruv_clock::Instant::now()+::std::time::Duration::from_millis(ms as u64);
            loop { if j.err {ok=false;break;} if !j.busy {break;} let now=pruv_clock::Instant::now(); if now>=deadline {ok=false;timed=true;j.stop=true;j.data=Vec::new();cv.notify_all();break;} j=cv.wait_timeout(j,deadline-now).unwrap_or_else(|e| e.into_inner()).0; }
        }
    }
    if !ok { pruv_ev_half(&mut l,i); }
    // a writer still blocked after the deadline is left to end on its own: a later finish (also `ev_proc_wait_for(.., 0)`)
    // does not grant it the grace of R-6l-5b; one that already ended by then still reports a panic (code 8)
    if timed { if let Some(w)=l.writers[i].as_mut() { w.left=true; } }
    //@hook writer_left_panic if timed { if let Some(h)=l.writers[i].as_ref().and_then(|w| w.h.as_ref()) { while !h.is_finished() { ::std::thread::yield_now(); } } }
    //@hook queue_len pruv_hook_queued(&l);
    l
}
fn pruv_ev_wait_for(mut l: pruv_Loop, slot: i64, ms: i64) -> pruv_Loop {
    l.last=-1; if !pruv_ev_valid(&l,slot,3) || !(0..=86400000).contains(&ms) {pruv_ev_fail(&mut l,1);return l;}
    // stdin stays open while waiting (hand: `try_wait` with stdin open); it closes on an explicit close or when
    // the slot ends below (a child that waits for stdin end before exiting keeps running until the deadline)
    let i=slot as usize;
    if l.public[i].failed { pruv_ev_end(&mut l,i,true); return l; }
    // test-only ordering: the loop's earliest timer (and any due within 1 s of it) expires and the waited child exits before
    // this wait looks at them, so an exit and that timer land in the same wait (transport tests; up to 5 s for the exit)
    //@hook exit_timer { let t0=pruv_clock::Instant::now(); let first=l.slots.iter().filter_map(|s| if let PruvEvResource::Timer(d)=s { Some(*d) } else { None }).min(); if let Some(m)=first { for s in l.slots.iter_mut() { if let PruvEvResource::Timer(d)=s { if *d<=m+::std::time::Duration::from_secs(1) { *d=t0; } } } } while t0.elapsed()<::std::time::Duration::from_secs(5) && match &mut l.slots[i] { PruvEvResource::Process(p)=>!pruv_proc_poll(p).unwrap_or(true), _=>false } { ::std::thread::sleep(::std::time::Duration::from_millis(1)); } }
    let deadline=pruv_clock::Instant::now()+::std::time::Duration::from_millis(ms as u64); let mut step: u64=1; let mut wait: u64=0;
    loop {
        // every source is read while this slot is waited for (up to the cap), so no other child or peer is held
        if pruv_ev_sources(&l) { pruv_ev_pump(&mut l,None,Some(pruv_clock::Instant::now()+::std::time::Duration::from_millis(wait))); }
        let exited=match &mut l.slots[i] { PruvEvResource::Process(p)=>pruv_proc_poll(p).unwrap_or(true), _=>true };
        let sh=l.shared.clone(); let mut q=sh.state.lock().unwrap();
        for k in 0..2 { while pruv_ev_fill(&mut l.slots[i],&mut l.rbuf,&mut q[i],k) {} }
        if exited && (q[i].err!=0 || (q[i].ended[0] && q[i].ended[1])) { drop(q); pruv_ev_end(&mut l,i,true); return l; }
        let now=pruv_clock::Instant::now(); if now>=deadline { return l; }
        wait=step.min((((deadline-now).as_micros()+999)/1000) as u64); step=(step*2).min(10);
        if !pruv_ev_sources(&l) { let q=sh.cv.wait_timeout(q,::std::time::Duration::from_millis(wait).min(deadline-now)).unwrap().0; drop(q); }
    }
}
fn pruv_ev_accept(mut l: pruv_Loop, slot: i64) -> pruv_Loop {
    l.last=-1; if !pruv_ev_valid(&l,slot,2) || pruv_ev_free(&l).is_none(){pruv_ev_fail(&mut l,1);return l;}
    let i=slot as usize; if l.public[i].failed{return l;}
    let sh=l.shared.clone(); let mut q=sh.state.lock().unwrap();
    // nothing accepted by a wait yet: take what the listener has now
    if q[i].pending.is_empty() && q[i].err==0 { if let PruvEvResource::Listener(x)=&l.slots[i] { pruv_ev_accept_one(x,&mut q[i]); } }
    let s=q[i].pending.pop_front(); let err=q[i].err; drop(q);
    if let Some(s)=s {return pruv_ev_socket(l,pruv_Socket{stream:Some(s),error:0,write_open:true,eof:false,buf:Vec::new()});}
    if err!=0{pruv_ev_mark(&mut l,i,err);} l
}
// closing over unread bytes resets the connection (and can cut off a reply already written): what has arrived is read
// first, up to the cap
fn pruv_ev_discard_unread(mut s: &::std::net::TcpStream, rbuf: &mut Vec<u8>) {
    pruv_ev_room(rbuf); let mut left=PRUV_EV_READ_CAP;
    while left>0 { match ::std::io::Read::read(&mut s,rbuf) { Ok(n) if n>0=>left=left.saturating_sub(n), Err(e) if e.kind()==::std::io::ErrorKind::Interrupted=>{}, _=>break } }
}
fn pruv_ev_end(l: &mut pruv_Loop, i: usize, wait: bool) {
    {let mut q=l.shared.state.lock().unwrap();q[i].closing=true;l.shared.cv.notify_all();}
    pruv_ev_forget(&mut l.set,i);
    let mut code=0;
    match ::std::mem::replace(&mut l.slots[i],PruvEvResource::Free) {
        PruvEvResource::Socket(s,_)=>{pruv_ev_discard_unread(&s,&mut l.rbuf);let _=s.shutdown(::std::net::Shutdown::Both);},
        PruvEvResource::Listener(x)=>drop(x),
        PruvEvResource::Process(mut p)=>{pruv_ev_writer_stop(l,i);let w=l.writers[i].take();let kill=!wait || l.public[i].failed;
            // a blocking wait for a running child goes on reading the loop's other sources; the child's own outputs are
            // discarded by their reader threads, as the finish would start them
            if !kill && !pruv_proc_poll(&mut p).unwrap_or(true) && pruv_ev_sources(l) {
                p.stdin=None; p.stdin_open=false;
                for q in [&p.outq,&p.errq].into_iter().flatten() { pruv_proc_discard(q); }
                pruv_proc_start_all(&mut p);
                // the exit wakes the poll; without a watch (or if it fired and the child still counts as running) the
                // child is looked at again in steps
                let watch=pruv_ev_os::exit_watch(pruv_proc_pid(&p) as u32);
                let mut watching=watch.is_some(); let mut step=1u64;
                while !pruv_proc_poll(&mut p).unwrap_or(true) {
                    let (out,ms)=match &watch { Some(w) if watching=>(Some((pruv_ev_os::raw(w),pruv_ev_os::POLLIN)),1000), _=>{ let ms=step; step=(step*2).min(10); (None,ms) } };
                    let watched=out.is_some();
                    pruv_ev_pump(l,out,Some(pruv_clock::Instant::now()+::std::time::Duration::from_millis(ms)));
                    if watched && l.who.last()==Some(&(0,3)) && l.fds.last().map_or(false,|f| f.revents!=0) { watching=false; }
                }
            }
            let r=pruv_proc_finish(p,kill);match r {Ok(n)=>if wait{l.exit=n;},Err(_)=>{code=8;if wait{l.exit=0;}}}
            // a writer still blocked on a pipe a descendant holds past the grace is left to end on its own
            if let Some(mut w)=w {if let Some(h)=w.h.take() {let until=pruv_clock::Instant::now()+::std::time::Duration::from_millis(if w.left {0} else {PRUV_PROC_GRACE_MS});
                //@hook slow_writer_end PRUV_HOOK_ENDING.store(true,::std::sync::atomic::Ordering::SeqCst);
                let (m,cv)=&*w.job; let mut j=m.lock().unwrap_or_else(|e| e.into_inner());
                while !j.done { let now=pruv_clock::Instant::now(); if now>=until {break;} j=cv.wait_timeout(j,until-now).unwrap_or_else(|e| e.into_inner()).0; }
                let done=j.done; drop(j); if done && h.join().is_err(){code=8;}}}
            //@hook reap code=8;
        },_=>{}
    }
    l.public[i]=PruvEvPublic::default();pruv_ev_trim(l);l.shared.state.lock().unwrap()[i]=PruvEvQueue::default();if code!=0{pruv_ev_remember(l,code);}
    //@hook queue_len if wait { pruv_hook_queued(l); }
}
fn pruv_ev_remove(mut l: pruv_Loop, slot: i64, wait: bool) -> pruv_Loop {l.last=-1;if !pruv_ev_valid(&l,slot,if wait{3}else{0}) || l.public[slot as usize].kind==0 {pruv_ev_fail(&mut l,1);return l;}pruv_ev_end(&mut l,slot as usize,wait);l}
fn pruv_ev_close(mut l: pruv_Loop) -> Result<i64,i64> {let n=pruv_ev_count(&l);for i in 0..l.slots.len(){if l.public[i].kind!=0{pruv_ev_end(&mut l,i,false);}}if l.first_err!=0 {Err(l.first_err)}else{Ok(n)}}
impl Drop for pruv_Loop {fn drop(&mut self){for i in 0..self.slots.len(){if self.public[i].kind!=0{pruv_ev_end(self,i,false);}}}}
fn pruv_ev_post(op:&str, s:&PruvEvSnapshot, r:&pruv_Loop, slot:i64)->bool {
    if !pruv_ev_wf(r) || r.public.len()!=s.public.len(){return false;}
    if op=="ev_refresh" {
        return (s.now..=(1i64 << 62)).contains(&r.now)
            && r.error==s.error && r.last==s.last
            && r.event_slot==s.event_slot && r.event_kind==s.event_kind
            && r.exit==s.exit && r.buf==s.buf
            && s.public.iter().zip(&r.public).all(|(a,b)| a.kind==b.kind && a.open==b.open && a.eof==b.eof);
    }
    if r.error!=0{return r.last == -1 && r.event_slot == -1 && r.event_kind == 0 && r.buf.is_empty();}
    let wait=op=="ev_wait" || op=="ev_wait_until";
    if if op=="ev_wait_until" {r.now<s.now} else {r.now!=s.now} {return false;}
    if !wait && (r.event_slot!=s.event_slot || r.event_kind!=s.event_kind){return false;}
    if op!="ev_proc_wait" && op!="ev_proc_wait_for" && r.exit!=s.exit{return false;}
    if op!="ev_read" && op!="ev_proc_read" && r.buf!=s.buf{return false;}
    if !op.starts_with("ev_add_") && op!="ev_accept" && r.last != -1{return false;}
    let changed=if op.starts_with("ev_add_") || op=="ev_accept" {r.last}else if wait{if r.event_kind==4 || r.event_kind==5{r.event_slot}else{-1}}else{slot};
    for (i,(a,b)) in s.public.iter().zip(&r.public).enumerate(){if i as i64!=changed && (a.kind!=b.kind || a.open!=b.open || a.eof!=b.eof){return false;}}
    true
}

// The route mutex serializes collector attachment only; attached bytes and readiness use the loop mutex.
// Before attachment, standalone proc operations retain their unbounded collector semantics.
type PruvEvRoute = ::std::sync::Arc<::std::sync::Mutex<(::std::sync::Arc<PruvEvShared>,usize,usize,bool)>>;
struct PruvEvRx { route: PruvEvRoute }
struct PruvEvTx { route: PruvEvRoute, discard: ::std::sync::Arc<::std::sync::atomic::AtomicBool> }
impl PruvEvTx {
    fn send(&self, mut msg: Result<Option<Vec<u8>>, ()>) {
        loop {
            let route = self.route.lock().unwrap();
            let (sh, i, k, attached) = &*route;
            let sh = sh.clone();
            let mut q = sh.state.lock().unwrap();
            match &mut msg {
                Ok(Some(bytes)) => {
                    if self.discard.load(::std::sync::atomic::Ordering::SeqCst) || q[*i].closing { return; }
                    // A batch larger than the room left under the cap queues the part that fits (so the queue reaches the
                    // cap, as the direct read and the socket reader do) and keeps the rest in the reader until there is room.
                    if *attached && q[*i].bytes[*k].len() + bytes.len() > PRUV_EV_READ_CAP {
                        let room = PRUV_EV_READ_CAP.saturating_sub(q[*i].bytes[*k].len());
                        if room > 0 {
                            let rest = bytes.split_off(room);
                            q[*i].bytes[*k].push(::std::mem::replace(bytes, rest)); sh.notify();
                        }
                        drop(route);
                        drop(sh.cv.wait_timeout(q, ::std::time::Duration::from_millis(10)).unwrap());
                        continue;
                    }
                    q[*i].bytes[*k].push(::std::mem::take(bytes));
                }
                Ok(None) => q[*i].ended[*k] = true,
                // the first error of a slot stays (a setup error 2 is not replaced by a later read error)
                Err(()) => if q[*i].err == 0 { q[*i].err = 7; },
            }
            sh.notify();
            return;
        }
    }
}
impl Drop for PruvEvTx {
    fn drop(&mut self) {
        let route = self.route.lock().unwrap();
        let (sh, i, k, _) = &*route;
        let mut q = sh.state.lock().unwrap();
        if !q[*i].ended[*k] && q[*i].err == 0 {
            q[*i].err = 7;
            sh.notify();
        }
    }
}
impl PruvEvRx {
    fn attach(&mut self, target: ::std::sync::Arc<PruvEvShared>, slot: usize, stream: usize) {
        let mut route=self.route.lock().unwrap();let (sh,i,k,_)=&*route;let mut old=sh.state.lock().unwrap();let mut q=target.state.lock().unwrap();
        q[slot].bytes[stream]=::std::mem::take(&mut old[*i].bytes[*k]);q[slot].ended[stream]=old[*i].ended[*k];if old[*i].err!=0{q[slot].err=7;}drop(q);drop(old);
        *route=(target.clone(),slot,stream,true);target.cv.notify_all();
    }
    // the reader thread is left running: its later messages go to a private queue, never to a reused loop slot
    fn detach(&self) { let mut route=self.route.lock().unwrap(); *route=(pruv_ev_new(1).shared.clone(),0,0,false); }
    fn recv_until(&self, until: pruv_clock::Instant) -> Result<Option<PruvProcMsg>,()> {
        loop {let route=self.route.lock().unwrap();let (shared,i,k,_)=&*route;let sh=shared.clone();let mut q=sh.state.lock().unwrap();
            if !q[*i].bytes[*k].is_empty(){q[*i].bytes[*k].clear();sh.cv.notify_all();return Ok(Some(PruvProcMsg::Chunk(Vec::new())));}
            if q[*i].err!=0{return Ok(Some(PruvProcMsg::Err));}if q[*i].ended[*k]{return Ok(Some(PruvProcMsg::Eof));}
            let now=pruv_clock::Instant::now(); if now>=until {return Ok(None);}
            let sh=sh.clone();drop(route);q=sh.cv.wait_timeout(q,until-now).unwrap().0;drop(q);
        }
    }
    fn recv(&self) -> Result<PruvProcMsg,()> {
        loop {let route=self.route.lock().unwrap();let (shared,i,k,attached)=&*route;let sh=shared.clone();let mut q=sh.state.lock().unwrap();
            if !q[*i].bytes[*k].is_empty(){let b=q[*i].bytes[*k].take_front();sh.cv.notify_all();return Ok(PruvProcMsg::Chunk(b));}
            if q[*i].err!=0{return Ok(PruvProcMsg::Err);}if q[*i].ended[*k]{return Ok(PruvProcMsg::Eof);}
            let sh=sh.clone();drop(route);q=sh.cv.wait(q).unwrap();drop(q);
        }
    }
}
#[derive(Clone)]
struct PruvEvSnapshot { public: Vec<PruvEvPublic>, error:i64, last:i64, event_slot:i64, event_kind:i64, buf:Vec<u8>, exit:i64, now:i64 }
fn pruv_ev_snapshot(l:&pruv_Loop)->PruvEvSnapshot {PruvEvSnapshot{public:l.public.clone(),error:l.error,last:l.last,event_slot:l.event_slot,event_kind:l.event_kind,buf:l.buf.clone(),exit:l.exit,now:l.now}}
fn pruv_ev_wf(l:&pruv_Loop)->bool {(0..=2).contains(&l.error) && l.slots.len()>=1 && l.slots.len()<=4096 && l.last>=-1 && l.last<(l.slots.len() as i64) && l.event_slot>=-1 && l.event_slot<(l.slots.len() as i64) && (0..=5).contains(&l.event_kind) && (l.event_slot == -1)==(l.event_kind==0) && l.now>=0 && l.public.iter().all(|p| (0..=4).contains(&p.kind) && (!p.open && !p.eof || p.kind==1 || p.kind==3))}
fn pruv_cev_slot(l:&pruv_Loop,i:i128)->usize {if i<0 || i>=l.public.len() as i128 {pruv_ud("loop slot out of range");}i as usize}
