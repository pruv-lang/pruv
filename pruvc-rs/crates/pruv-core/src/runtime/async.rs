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
struct PruvEvQueue { bytes: [PruvEvBuf;2], ended: [bool;2], err: i64, closing: bool, accepting: bool, reported: bool, seen: [u8;2], pending: ::std::collections::VecDeque<::std::net::TcpStream> }
struct PruvEvShared { state: ::std::sync::Mutex<Vec<PruvEvQueue>>, cv: ::std::sync::Condvar }
enum PruvEvResource { Free, Socket(::std::net::TcpStream, Option<::std::thread::JoinHandle<()>>), Listener(::std::net::SocketAddr, Option<::std::thread::JoinHandle<()>>, ::std::net::TcpListener), Process(pruv_Process), Timer(pruv_clock::Instant) }
#[allow(non_camel_case_types)]
struct pruv_Loop { shared: ::std::sync::Arc<PruvEvShared>, slots: Vec<PruvEvResource>, public: Vec<PruvEvPublic>, error: i64, first_err: i64, last: i64, event_slot: i64, event_kind: i64, cursor: usize, buf: Vec<u8>, exit: i64, writers: Vec<Option<PruvEvWriter>>, now: i64 }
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
//@hook queue_len pub static PRUV_HOOK_SPLIT: ::std::sync::atomic::AtomicUsize = ::std::sync::atomic::AtomicUsize::new(usize::MAX);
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
    let mut l=pruv_Loop { shared: ::std::sync::Arc::new(PruvEvShared { state: ::std::sync::Mutex::new((0..n).map(|_| PruvEvQueue::default()).collect()), cv: ::std::sync::Condvar::new() }), slots: (0..n).map(|_| PruvEvResource::Free).collect(), public: vec![PruvEvPublic::default();n], error:0, first_err:0, last:-1, event_slot:-1, event_kind:0, cursor:n-1, buf:Vec::new(), exit:0, writers:(0..n).map(|_| None).collect(), now:pruv_ev_clock() };
    if cap<1 || cap>4096 { pruv_ev_fail(&mut l,1); } l
}
fn pruv_ev_count(l: &pruv_Loop) -> i64 { l.public.iter().filter(|p|p.kind!=0).count() as i64 }
fn pruv_ev_valid(l: &pruv_Loop, slot: i64, kind: i64) -> bool { l.error==0 && slot>=0 && (slot as usize)<l.slots.len() && (kind==0 || l.public[slot as usize].kind==kind) }
fn pruv_ev_free(l: &pruv_Loop) -> Option<usize> { l.public.iter().position(|p|p.kind==0) }
fn pruv_ev_spawn<F: FnOnce()+Send+'static>(f: F) -> Option<::std::thread::JoinHandle<()>> {
    //@hook spawn return None;
    let guard=PruvEvThread::new();
    ::std::thread::Builder::new().spawn(move || { let _guard=guard; f(); }).ok()
}
const PRUV_EV_READ_CAP: usize = 1048576;
fn pruv_ev_reader(mut s: ::std::net::TcpStream, sh: ::std::sync::Arc<PruvEvShared>, i: usize) {
    let result=::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| {
        //@hook read { let mut q=sh.state.lock().unwrap(); q[i].err=3; sh.cv.notify_all(); return; }
        let mut b = vec![0u8; PRUV_EV_CHUNK];
        loop {
            let mut q=sh.state.lock().unwrap();
            while q[i].bytes[0].len()>=PRUV_EV_READ_CAP && !q[i].closing { q=sh.cv.wait(q).unwrap(); }
            if q[i].closing { return; }
            let limit = b.len().min(PRUV_EV_READ_CAP - q[i].bytes[0].len());
            drop(q);
            let r = ::std::io::Read::read(&mut s, &mut b[..limit]);
            let mut q=sh.state.lock().unwrap(); if q[i].closing { return; }
            match r { Ok(0)=>q[i].ended[0]=true, Ok(n)=>{let c=pruv_ev_chunk(&mut b,n);q[i].bytes[0].push(c);}, Err(e) if e.kind()==::std::io::ErrorKind::Interrupted=>continue, Err(_)=>q[i].err=3 }
            sh.cv.notify_all(); if q[i].ended[0] || q[i].err!=0 { return; }
        }
    }));
    if result.is_err() { sh.state.lock().unwrap()[i].err=3; sh.cv.notify_all(); }
}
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
fn pruv_ev_half(l: &mut pruv_Loop, i: usize) { pruv_ev_writer_stop(l,i); if let PruvEvResource::Process(p)=&mut l.slots[i] { p.stdin=None; p.stdin_open=false; } l.public[i].open=false; }
fn pruv_ev_socket(mut l: pruv_Loop, mut s: pruv_Socket) -> pruv_Loop {
    l.last=-1;
    let i=match pruv_ev_free(&l) { Some(i) if l.error==0 && s.error==0=>i, _=>{ pruv_ev_fail(&mut l,1); return l; } };
    let stream=match s.stream.take() { Some(s)=>s, None=>{pruv_ev_fail(&mut l,2); return l;} };
    let reader=match stream.try_clone() { Ok(r) if stream.set_read_timeout(None).is_ok()=>r, _=>{pruv_ev_fail(&mut l,2);return l;} };
    l.shared.state.lock().unwrap()[i]=PruvEvQueue::default();
    let sh=l.shared.clone();
    let h=match pruv_ev_spawn(move || pruv_ev_reader(reader,sh,i)) {Some(h)=>h,None=>{pruv_ev_fail(&mut l,2);return l;}};
    l.slots[i]=PruvEvResource::Socket(stream,Some(h)); l.public[i]=PruvEvPublic {kind:1,open:s.write_open,..Default::default()}; l.last=i as i64; l
}
fn pruv_ev_listener(mut l: pruv_Loop, mut x: pruv_Listener) -> pruv_Loop {
    l.last=-1;
    let i=match pruv_ev_free(&l) {Some(i) if l.error==0 && x.error==0=>i,_=>{pruv_ev_fail(&mut l,1);return l;}};
    let lis=match x.listener.take() {Some(x)=>x,None=>{pruv_ev_fail(&mut l,2);return l;}};
    let local=match lis.local_addr() {Ok(a)=>a,Err(_)=>{pruv_ev_fail(&mut l,2);return l;}};
    let own=lis; let lis=match own.try_clone() {Ok(a)=>a,Err(_)=>{pruv_ev_fail(&mut l,2);return l;}};
    l.shared.state.lock().unwrap()[i]=PruvEvQueue::default(); let sh=l.shared.clone();
    let h=pruv_ev_spawn(move || {
        let result=::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| {
            //@hook accept { sh.state.lock().unwrap()[i].err=6; sh.cv.notify_all(); return; }
            loop { let mut q=sh.state.lock().unwrap(); while q[i].pending.len()>=64 && !q[i].closing {q=sh.cv.wait(q).unwrap();} if q[i].closing{return;} q[i].accepting=true; drop(q);
                let r=lis.accept(); let mut q=sh.state.lock().unwrap(); q[i].accepting=false; if q[i].closing{return;}
                match r {Ok((s,_))=>{let _=s.set_nodelay(true);q[i].pending.push_back(s);},Err(e) if e.kind()==::std::io::ErrorKind::Interrupted=>continue,Err(_)=>q[i].err=6} sh.cv.notify_all(); if q[i].err!=0{return;}
            }
        })); if result.is_err(){sh.state.lock().unwrap()[i].err=6;sh.cv.notify_all();}
    });
    match h {Some(h)=>{l.slots[i]=PruvEvResource::Listener(local,Some(h),own);l.public[i].kind=2;l.last=i as i64;},None=>pruv_ev_fail(&mut l,2)} l
}
fn pruv_ev_timer(mut l: pruv_Loop, ms: i64) -> pruv_Loop { l.last=-1; if let Some(i)=pruv_ev_free(&l) {if l.error==0 && (0..=86400000).contains(&ms) {l.slots[i]=PruvEvResource::Timer(pruv_clock::Instant::now()+::std::time::Duration::from_millis(ms as u64));l.public[i].kind=4;l.last=i as i64;return l;}} pruv_ev_fail(&mut l,1);l }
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
    l.public[i]=PruvEvPublic{kind:3,open:p.stdin_open,ends:[false,p.errq.is_none()],..Default::default()};l.slots[i]=PruvEvResource::Process(p);l.last=i as i64;l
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
fn pruv_ev_wait(mut l: pruv_Loop, ms: i64) -> pruv_Loop {
    l.last=-1; if l.error!=0 || !(-1..=86400000).contains(&ms){pruv_ev_fail(&mut l,1);return l;}
    l.event_slot=-1;l.event_kind=0; let deadline=if ms<0 {None}else{Some(pruv_clock::Instant::now()+::std::time::Duration::from_millis(ms as u64))};
    pruv_ev_direct_mixed(&mut l);
    loop {
        let sh=l.shared.clone(); let mut q=sh.state.lock().unwrap(); let now=pruv_clock::Instant::now(); let mut next=deadline; let mut event=None; let mut switch=false;
        for step in 1..=l.slots.len() {let i=(l.cursor+step)%l.slots.len();if l.public[i].failed{continue;}
            let mut kind=match &l.slots[i] {
                PruvEvResource::Free=>0,
                PruvEvResource::Timer(t)=>{next=Some(next.map_or(*t,|x|x.min(*t)));if *t<=now{4}else{0}},
                PruvEvResource::Listener(..)=>if !q[i].pending.is_empty(){2}else if q[i].err!=0 && !q[i].reported {5}else{0},
                _=>if q[i].bytes.iter().any(|b|!b.is_empty()){1}else if q[i].err!=0 && !q[i].reported {5}else if q[i].ended[0] && (l.public[i].kind==1 || q[i].ended[1]) && !q[i].reported {3}else{0},
            };
            // R-6l-5e: a direct process slot with nothing queued looks at its pipes (no wait)
            // (also with bytes queued: a stream the caller leaves unread keeps filling its queue up to the cap)
            if kind<=1 { if let PruvEvResource::Process(p)=&mut l.slots[i] { if pruv_ev_probe(p,&mut q[i],&mut switch) {kind=1;} else if q[i].bytes.iter().any(|b|!b.is_empty()){kind=1;}else if q[i].err!=0 && !q[i].reported {kind=5;}else if q[i].ended[0] && q[i].ended[1] && !q[i].reported {kind=3;} } }
            if kind!=0 {event=Some((i,kind));break;}
        }
        // a probe poll that failed: the direct slots go to their reader threads (outside the queue lock) and the loop looks again
        if switch { drop(q); pruv_ev_direct_threads(&mut l); continue; }
        if let Some((i,k))=event {l.cursor=i;l.event_slot=i as i64;l.event_kind=k;if k==3 {q[i].reported=true;} let err=q[i].err;drop(q);if k==5{pruv_ev_mark(&mut l,i,err);}if k==4{l.slots[i]=PruvEvResource::Free;l.public[i]=PruvEvPublic::default();}return l;}
        if deadline.map_or(false,|d|now>=d){return l;}
        // R-6l-5e: with direct pipes (and so no thread-fed slot) the wait is a poll on them until the deadline or the
        // next timer, not the condvar
        #[cfg(unix)]
        {
            let mut fds: Vec<pruv_ev_sys::PollFd>=Vec::new();
            for (i,s) in l.slots.iter().enumerate() { if l.public[i].failed {continue;} if let PruvEvResource::Process(p)=s { for (k,st) in [&p.outq,&p.errq].into_iter().enumerate() { if let Some(f)=pruv_ev_pipe_of(st) { if !q[i].ended[k] && q[i].err==0 { fds.push(pruv_ev_sys::PollFd { fd: ::std::os::unix::io::AsRawFd::as_raw_fd(f), events: pruv_ev_sys::POLLIN, revents: 0 }); } } } } }
            if !fds.is_empty() {
                drop(q);
                let ms=next.map_or(-1,|d| ((d.saturating_duration_since(now).as_micros()+999)/1000).min(i32::MAX as u128) as i32);
                // a poll that fails (not EINTR) is not retried at once: the direct slots start their reader threads
                // and the loop waits on the condvar from then on, as a thread-fed loop does
                let mut bad=false;
                //@hook poll_fail bad=true;
                if !bad { bad=unsafe { pruv_ev_sys::poll(fds.as_mut_ptr(),fds.len() as pruv_ev_sys::Nfds,ms) }<0 && ::std::io::Error::last_os_error().kind()!=::std::io::ErrorKind::Interrupted; }
                if bad { pruv_ev_direct_threads(&mut l); }
                continue;
            }
        }
        q=if let Some(d)=next {sh.cv.wait_timeout(q,d.saturating_duration_since(now)).unwrap().0}else{sh.cv.wait(q).unwrap()};drop(q);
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
        // R-6l-5e: a direct pipe with nothing queued is read now, on the caller thread, straight into the caller's
        // buffer (ev_proc_read: into the loop buffer, at most one chunk); nothing ready gives 0 bytes, as an empty queue
        if q[i].err == 0 && !q[i].ended[k] {
            if let PruvEvResource::Process(p) = &mut l.slots[i] {
                let st = if k == 0 { &mut p.outq } else { &mut p.errq };
                // an empty destination still observes end of file (as the reader thread's queue did): the pipe is read
                // once into the queue (bytes stay queued for the next read), an end of file is published below
                if max == 0 && pruv_ev_pipe_of(st).is_some() { pruv_ev_pipe_fill(st, &mut q[i], k); }
                else if pruv_ev_pipe_of(st).is_some() {
                    q[i].seen[k] = 0;
                    let lim = max.min(PRUV_EV_READ_CAP);
                    let r = match dst {
                        Some(dst) => pruv_ev_pipe_read(st, &mut dst[..lim]),
                        None => {
                            let lim = lim.min(PRUV_EV_CHUNK);
                            l.buf.resize(lim, 0);
                            let r = pruv_ev_pipe_read(st, &mut l.buf[..lim]);
                            l.buf.truncate(match r { Ok(Some(m)) => m, _ => 0 });
                            r
                        }
                    };
                    match r {
                        Ok(Some(0)) => q[i].ended[k] = true,
                        Ok(Some(m)) => return (l, m),
                        Ok(None) => return (l, 0),
                        Err(()) => q[i].err = 7,
                    }
                }
            }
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
      // a write to a thread-read slot while another slot reads its pipes directly also reads those pipes as it waits
      let others=l.slots.iter().enumerate().any(|(j,s)| j!=i && !l.public[j].failed && matches!(s,PruvEvResource::Process(o) if pruv_ev_direct(o)));
      match &mut l.slots[i] {
        PruvEvResource::Socket(s,_)=>{let r=if action==1{s.shutdown(::std::net::Shutdown::Write)}else{::std::io::Write::write_all(s,data)};if let Err(e)=r{code=if action==0 && pruv_net_timed_out(&e){5}else{4};}},
        PruvEvResource::Process(p)=>{if action==3 {p.stdin=None;}else if pruv_ev_direct(p) || others {code=-1;}else if p.stdin.as_mut().map_or(true,|s|::std::io::Write::write_all(s,data).is_err()){code=7;}},_=>{}
    }}
    // R-6l-5e: a blocking stdin write on a direct slot also reads the slot's pipes while it waits for room
    #[cfg(unix)]
    if code==-1 { code=if pruv_ev_write_slot(&mut l,i,data,None)==0 {0} else {7}; } if code!=0{let eof=l.public[i].eof;pruv_ev_mark(&mut l,i,code);l.public[i].eof=eof;}else if action==1 || action==3 {l.public[i].open=false;}l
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
    pub const F_GETFL: i32 = 3; pub const F_SETFL: i32 = 4; pub const POLLIN: i16 = 1; pub const POLLOUT: i16 = 4; pub const POLLERR: i16 = 8; pub const POLLHUP: i16 = 0x10; pub const POLLNVAL: i16 = 0x20;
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
    unsafe extern "C" { pub fn fcntl(fd: i32, cmd: i32, ...) -> i32; pub fn poll(fds: *mut PollFd, n: Nfds, timeout: i32) -> i32; pub fn read(fd: i32, buf: *mut ::std::ffi::c_void, n: usize) -> isize; }
}
// 0: all written, 1: write error, 2: deadline passed with bytes left
#[cfg(unix)]
// R-6l-5e: while the write waits for room, the slot's direct output pipes are polled too and read into the slot queue
// (up to the 1 MiB cap, as the reader thread would), so a child that answers as it reads is never stalled by the write
fn pruv_ev_write_direct(s: &mut ::std::process::ChildStdin, data: &[u8], deadline: Option<pruv_clock::Instant>, rd: &mut dyn FnMut(&mut Vec<pruv_ev_sys::PollFd>, bool)) -> u8 {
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
                let now=pruv_clock::Instant::now(); if deadline.map_or(false,|d| now>=d) { r=2; break; }
                let ms=deadline.map_or(-1,|d| (((d-now).as_micros()+999)/1000).min(i32::MAX as u128) as i32);
                let mut fds=vec![PollFd { fd, events: POLLOUT, revents: 0 }]; rd(&mut fds,false);
                let pr=unsafe { poll(fds.as_mut_ptr(),fds.len() as Nfds,ms) };
                if pr<0 && ::std::io::Error::last_os_error().kind()!=::std::io::ErrorKind::Interrupted { r=1; } else if pr>0 && fds.len()>1 { rd(&mut fds,true); }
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
#[cfg(unix)]
fn pruv_ev_write_for(mut l: pruv_Loop, slot: i64, data: &[u8], ms: i64) -> pruv_Loop {
    if pruv_ev_sys::O_NONBLOCK == 0 { return pruv_ev_write_for_thread(l, slot, data, ms); }
    l.last=-1; if !pruv_ev_valid(&l,slot,3) || !l.public[slot as usize].open || !(0..=86400000).contains(&ms) {pruv_ev_fail(&mut l,1);return l;}
    let i=slot as usize; if data.is_empty() {return l;}
    let deadline=pruv_clock::Instant::now()+::std::time::Duration::from_millis(ms as u64);
    let r=pruv_ev_write_slot(&mut l,i,data,Some(deadline));
    if r!=0 { pruv_ev_half(&mut l,i); }
    //@hook queue_len pruv_hook_queued(&l);
    l
}
#[cfg(unix)]
fn pruv_ev_write_slot(l: &mut pruv_Loop, i: usize, data: &[u8], deadline: Option<pruv_clock::Instant>) -> u8 {
    let sh=l.shared.clone(); let public=&l.public;
    let (head,rest)=l.slots.split_at_mut(i);
    let Some((me,tail))=rest.split_first_mut() else { return 1 };
    match me {
        PruvEvResource::Process(p)=>{
            let pruv_Process { stdin, outq, errq, .. } = p;
            // the other direct process slots are read while the write waits too, as their reader threads would
            match stdin.as_mut() { Some(s)=>{ let mut rd=|fds: &mut Vec<pruv_ev_sys::PollFd>, after: bool| {
                let mut cur=1usize;
                pruv_ev_pipe_rd([&mut *outq,&mut *errq],&sh,i,fds,after,&mut cur);
                for (j,r) in head.iter_mut().enumerate().chain(tail.iter_mut().enumerate().map(|(t,r)| (i+1+t,r))) { if public[j].failed { continue; } if let PruvEvResource::Process(o)=r { pruv_ev_pipe_rd([&mut o.outq,&mut o.errq],&sh,j,fds,after,&mut cur); } }
            }; pruv_ev_write_direct(s,data,deadline,&mut rd) }, None=>1 }
        }
        _=>1
    }
}
// R-6l-5e: the direct receive path. On unix a process slot whose output pipes no reader thread
// reads (`PruvProcStream.pipe`) is read on the caller thread: ev_wait polls the pipes (POLLIN) until the deadline or the
// next timer, ev_proc_read_into reads the pipe straight into the caller's buffer, with no queue copy and no thread.
// The queue only takes bytes read to tell data from end of file on a hang-up, bytes of a stream ev_wait already reported
// ready twice that the caller did not read (and behind any queued bytes), and bytes read while ev_proc_wait_for or a stdin write
// waits (each up to the 1 MiB cap, as the reader thread did). A loop that also has a thread-fed slot (socket,
// listener, a process already read by its threads) starts the reader threads of its direct slots at the next ev_wait,
// so one condvar wait serves all slots again.
fn pruv_ev_pipe_of(st: &Option<PruvProcStream>) -> Option<&::std::fs::File> { st.as_ref().and_then(|q| q.pipe.as_ref()) }
fn pruv_ev_direct(p: &pruv_Process) -> bool { pruv_ev_pipe_of(&p.outq).is_some() || pruv_ev_pipe_of(&p.errq).is_some() }
// one non-blocking read of a direct pipe: Ok(Some(n)) bytes (0 = end of file), Ok(None) nothing now or no pipe,
// Err = read error. The pipe is released at end of file or on an error.
fn pruv_ev_pipe_read(st: &mut Option<PruvProcStream>, dst: &mut [u8]) -> Result<Option<usize>,()> {
    let Some(q)=st.as_mut() else { return Ok(None) };
    let Some(f)=q.pipe.as_ref() else { return Ok(None) };
    loop {
        match ::std::io::Read::read(&mut &*f, dst) {
            Ok(0) if !dst.is_empty()=>{ q.pipe=None; return Ok(Some(0)); }
            Ok(n)=>return Ok(Some(n)),
            Err(e) if e.kind()==::std::io::ErrorKind::Interrupted=>{},
            Err(e) if e.kind()==::std::io::ErrorKind::WouldBlock=>return Ok(None),
            Err(_)=>{ q.pipe=None; return Err(()); }
        }
    }
}
// one read of a direct pipe into the slot queue (at most one chunk, under the cap); false = nothing read now
fn pruv_ev_pipe_fill(st: &mut Option<PruvProcStream>, qi: &mut PruvEvQueue, k: usize) -> bool {
    if qi.ended[k] || qi.err!=0 || qi.bytes[k].len()>PRUV_EV_READ_CAP || pruv_ev_pipe_of(st).is_none() { return false; }
    // at the cap one more byte is read, so an end of file right at the cap is still seen (the reader thread reports it
    // with a full queue too); a small read is queued at its size (pruv_ev_chunk), not in a 64 KiB allocation
    // (the read goes to a stack buffer, so a read that finds nothing allocates nothing; the queue gets the bytes read)
    // (on unix the stack buffer is not zero-filled: the raw read writes it and only the n bytes read are copied out)
    let room=(PRUV_EV_READ_CAP-qi.bytes[k].len()).clamp(1,PRUV_EV_CHUNK);
    #[cfg(unix)]
    let mut b=::std::mem::MaybeUninit::<[u8; PRUV_EV_CHUNK]>::uninit();
    #[cfg(unix)]
    let r=pruv_ev_pipe_read_raw(st,b.as_mut_ptr() as *mut u8,room);
    #[cfg(not(unix))]
    let mut b=[0u8; PRUV_EV_CHUNK];
    #[cfg(not(unix))]
    let r=pruv_ev_pipe_read(st,&mut b[..room]);
    match r {
        Ok(Some(0))=>{ qi.ended[k]=true; true }
        // SAFETY (unix): the read initialised b[..n], n <= room <= PRUV_EV_CHUNK
        Ok(Some(n))=>{ qi.bytes[k].push(unsafe { ::std::slice::from_raw_parts(b.as_ptr() as *const u8,n) }.to_vec()); true }
        Ok(None)=>false,
        Err(())=>{ qi.err=7; true }
    }
}
// pruv_ev_pipe_read into an uninitialised buffer of len bytes (no zero-fill): the same results and pipe release
#[cfg(unix)]
fn pruv_ev_pipe_read_raw(st: &mut Option<PruvProcStream>, dst: *mut u8, len: usize) -> Result<Option<usize>,()> {
    let Some(q)=st.as_mut() else { return Ok(None) };
    let Some(f)=q.pipe.as_ref() else { return Ok(None) };
    let fd=::std::os::unix::io::AsRawFd::as_raw_fd(f);
    loop {
        let n=unsafe { pruv_ev_sys::read(fd,dst.cast(),len) };
        if n>0 { return Ok(Some(n as usize)); }
        if n==0 { q.pipe=None; return Ok(Some(0)); }
        match ::std::io::Error::last_os_error().kind() {
            ::std::io::ErrorKind::Interrupted=>{},
            ::std::io::ErrorKind::WouldBlock=>return Ok(None),
            _=>{ q.pipe=None; return Err(()); }
        }
    }
}
#[cfg(unix)]
// before the poll (after=false) a stream's fd is pushed; after it, the same calls in the same order walk the array with
// the cursor `cur` (fds[0] is the caller's own fd), so each stream finds its entry in O(1)
fn pruv_ev_pipe_rd(st: [&mut Option<PruvProcStream>;2], sh: &PruvEvShared, i: usize, fds: &mut Vec<pruv_ev_sys::PollFd>, after: bool, cur: &mut usize) {
    let mut q=sh.state.lock().unwrap();
    for (k,s) in st.into_iter().enumerate() {
        let Some(fd)=pruv_ev_pipe_of(s).map(|f| ::std::os::unix::io::AsRawFd::as_raw_fd(f)) else { continue };
        if !after { if !q[i].ended[k] && q[i].err==0 && q[i].bytes[k].len()<=PRUV_EV_READ_CAP { fds.push(pruv_ev_sys::PollFd { fd, events: pruv_ev_sys::POLLIN, revents: 0 }); } }
        else if *cur<fds.len() && fds[*cur].fd==fd { let r=fds[*cur].revents; *cur+=1; if r!=0 && pruv_ev_pipe_fill(s,&mut q[i],k) { sh.cv.notify_all(); } }
    }
}
// ev_wait's look at a direct process slot: a poll with no wait. A readable pipe (writer still open) is reported as data
// without reading it the first time; a hang-up (or error) is read once into the queue to tell data from end of file
#[cfg(unix)]
fn pruv_ev_probe(p: &mut pruv_Process, qi: &mut PruvEvQueue, switch: &mut bool) -> bool {
    use pruv_ev_sys::*;
    let mut fds=[PollFd { fd: -1, events: POLLIN, revents: 0 }, PollFd { fd: -1, events: POLLIN, revents: 0 }];
    let mut ks=[0usize;2]; let mut n=0usize;
    for k in 0..2 { if !qi.ended[k] && qi.err==0 && qi.bytes[k].len()<=PRUV_EV_READ_CAP { if let Some(f)=pruv_ev_pipe_of(if k==0 {&p.outq} else {&p.errq}) { fds[n].fd=::std::os::unix::io::AsRawFd::as_raw_fd(f); ks[n]=k; n+=1; } } }
    if n==0 { return false; }
    let mut bad=false;
    //@hook poll_fail bad=true;
    let pr=if bad { -1 } else { unsafe { poll(fds.as_mut_ptr(),n as Nfds,0) } };
    // a poll that fails (not EINTR) has ev_wait switch the direct slots to their reader threads (also for ev_wait(0))
    if pr<0 && (bad || ::std::io::Error::last_os_error().kind()!=::std::io::ErrorKind::Interrupted) { *switch=true; return false; }
    if pr<=0 { return false; }
    let mut ready=false;
    for j in 0..n {
        let r=fds[j].revents; let k=ks[j]; if r==0 { continue; }
        // a stream already reported ready twice with no read since (a caller may poll once more before it reads), or
        // with bytes queued ahead, is not being read directly: its bytes go to the queue (up to the cap, as the reader
        // thread did), so its writer is not held at the pipe size
        if r & (POLLHUP|POLLERR|POLLNVAL)!=0 || r & POLLIN==0 || qi.seen[k]>=2 || !qi.bytes[k].is_empty() { pruv_ev_pipe_fill(if k==0 {&mut p.outq} else {&mut p.errq},qi,k); }
        else { qi.seen[k]+=1; ready=true; }
    }
    ready
}
#[cfg(not(unix))]
fn pruv_ev_probe(p: &mut pruv_Process, qi: &mut PruvEvQueue, switch: &mut bool) -> bool { false }
// R-6l-5e: a loop with a thread-fed slot starts the reader threads of its direct slots (attached to their slot queues)
fn pruv_ev_direct_mixed(l: &mut pruv_Loop) {
    let threaded=|q: &Option<PruvProcStream>| q.as_ref().map_or(false,|q| q.pipe.is_none() && q.join.as_ref().map_or(false,|h| !h.is_finished()));
    let mut fed=false; let mut direct=false;
    for s in &l.slots { match s { PruvEvResource::Socket(..) | PruvEvResource::Listener(..)=>fed=true, PruvEvResource::Process(p)=>{ if threaded(&p.outq) || threaded(&p.errq) { fed=true; } if pruv_ev_direct(p) { direct=true; } }, _=>{} } }
    if fed && direct { pruv_ev_direct_threads(l); }
}
// start the reader threads of every direct process slot; a slot whose thread cannot start gets setup error 2
fn pruv_ev_direct_threads(l: &mut pruv_Loop) {
    for i in 0..l.slots.len() {
        let mut skip=false;
        //@hook direct_spawn_fail skip=true;
        // the hook fails the start as a failed spawn does: the pipe and the thread's sender are dropped
        // (a slot with no direct pipe starts nothing and does not fail, as pruv_proc_start)
        let ok=match &mut l.slots[i] { PruvEvResource::Process(p) if skip=>{ let mut had=false; for q in [&mut p.outq,&mut p.errq].into_iter().flatten() { if q.pipe.take().is_some() { had=true; drop(PruvEvTx {route:q.rx.route.clone(),discard:q.discard.clone()}); } } !had }, PruvEvResource::Process(p)=>{ let a=p.outq.as_mut().map_or(true,|q| pruv_proc_start(q)); let b=p.errq.as_mut().map_or(true,|q| pruv_proc_start(q)); a && b }, _=>true };
        // reported as a slot error event (kind 5) by the next wait, as a reader thread's own error is
        // (the dropped sender of a thread that did not start records the read error 7 first: the setup error replaces it)
        if !ok && !l.public[i].failed { let mut q=l.shared.state.lock().unwrap(); if q[i].err==0 || q[i].err==7 { q[i].err=2; } l.shared.cv.notify_all(); }
    }
}
// R-6l-5g: on windows ev_proc_write_for writes the caller's borrowed bytes on the caller thread too, as the
// hand does (`write_all` on the caller thread, no writer thread). std opens the runtime's end of a piped stdin with
// FILE_FLAG_OVERLAPPED, so each WriteFile is overlapped: the call waits on its event until the deadline; a write still
// pending then is cancelled (CancelIoEx) and always waited out (GetOverlappedResult) before the bytes are released, and
// the caller half-closes stdin. No copy of the request and no thread. The output pipes keep their reader threads (the
// hand reads with a thread on every target), so the child is never stalled by a full output pipe while the write waits.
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
        pub fn GetLastError() -> u32;
    }
}
// 0: all written, 1: write error, 2: deadline passed with bytes left
#[cfg(windows)]
fn pruv_ev_write_direct(s: &mut ::std::process::ChildStdin, data: &[u8], deadline: pruv_clock::Instant) -> u8 {
    use pruv_ev_win::*;
    let h=::std::os::windows::io::AsRawHandle::as_raw_handle(s) as H;
    let ev=unsafe { CreateEventW(::std::ptr::null_mut(),1,0,::std::ptr::null()) };
    if ev.is_null() { return 1; }
    let mut off=0usize; let mut r=0u8;
    //@hook write_for r=1;
    // the first write is always tried; every later one only before the deadline, so a write never succeeds past it
    let mut first=true;
    while r==0 && off<data.len() {
        let now=pruv_clock::Instant::now();
        if !first && now>=deadline { r=2; break; }
        first=false;
        let n=(data.len()-off).min(1<<30) as u32;
        let mut ov=Overlapped { internal: 0, internal_high: 0, offset: 0, offset_high: 0, event: ev };
        let mut done=0u32;
        if unsafe { WriteFile(h,data[off..].as_ptr(),n,&mut done,&mut ov) }==0 {
            if unsafe { GetLastError() }!=ERROR_IO_PENDING { r=1; break; }
            // the wait is measured from after the WriteFile call, so it never runs past the absolute deadline
            let left=deadline.saturating_duration_since(pruv_clock::Instant::now());
            let ms=((left.as_nanos()+999_999)/1_000_000).min((INFINITE-1) as u128) as u32;
            let w=unsafe { WaitForSingleObject(ev,ms) };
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
#[cfg(windows)]
fn pruv_ev_write_for(mut l: pruv_Loop, slot: i64, data: &[u8], ms: i64) -> pruv_Loop {
    l.last=-1; if !pruv_ev_valid(&l,slot,3) || !l.public[slot as usize].open || !(0..=86400000).contains(&ms) {pruv_ev_fail(&mut l,1);return l;}
    let i=slot as usize; if data.is_empty() {return l;}
    let deadline=pruv_clock::Instant::now()+::std::time::Duration::from_millis(ms as u64);
    let r=match &mut l.slots[i] { PruvEvResource::Process(p)=>match p.stdin.as_mut() { Some(s)=>pruv_ev_write_direct(s,data,deadline), None=>1 }, _=>1 };
    if r!=0 { pruv_ev_half(&mut l,i); }
    //@hook queue_len pruv_hook_queued(&l);
    l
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
    let deadline=pruv_clock::Instant::now()+::std::time::Duration::from_millis(ms as u64); let mut step: u64=1;
    loop {
        let exited=match &mut l.slots[i] { PruvEvResource::Process(p)=>pruv_proc_poll(p).unwrap_or(true), _=>true };
        let sh=l.shared.clone(); let mut q=sh.state.lock().unwrap();
        // R-6l-5e: the direct pipes of every process slot are read into their slot queues here (up to the cap), as
        // their reader threads would, so no other slot's child is held at the pipe size while this one is waited for
        let mut fds: Vec<i32>=Vec::new();
        for j in 0..l.slots.len() { if l.public[j].failed { continue; } if let PruvEvResource::Process(p)=&mut l.slots[j] { for k in 0..2 { let st=if k==0 {&mut p.outq} else {&mut p.errq}; if j==i { while pruv_ev_pipe_fill(st,&mut q[j],k) {} } else { pruv_ev_pipe_fill(st,&mut q[j],k); } if q[j].err==0 && !q[j].ended[k] && q[j].bytes[k].len()<=PRUV_EV_READ_CAP { if let Some(f)=pruv_ev_pipe_of(st) { #[cfg(unix)] fds.push(::std::os::unix::io::AsRawFd::as_raw_fd(f)); } } } } }
        if exited && (q[i].err!=0 || (q[i].ended[0] && q[i].ended[1])) { drop(q); pruv_ev_end(&mut l,i,true); return l; }
        let now=pruv_clock::Instant::now(); if now>=deadline { return l; }
        let wait=::std::time::Duration::from_millis(step).min(deadline-now); step=(step*2).min(10);
        #[cfg(unix)]
        if !fds.is_empty() {
            drop(q); let mut p: Vec<pruv_ev_sys::PollFd>=fds.iter().map(|&fd| pruv_ev_sys::PollFd { fd, events: pruv_ev_sys::POLLIN, revents: 0 }).collect();
            // a poll that fails (not EINTR) waits out the slice instead of returning at once (no busy retry)
            let mut bad=false;
            //@hook poll_fail bad=true;
            if !bad { bad=unsafe { pruv_ev_sys::poll(p.as_mut_ptr(),p.len() as pruv_ev_sys::Nfds,((wait.as_micros()+999)/1000) as i32) }<0 && ::std::io::Error::last_os_error().kind()!=::std::io::ErrorKind::Interrupted; }
            if bad { ::std::thread::sleep(wait); }
            continue;
        }
        let q=sh.cv.wait_timeout(q,wait).unwrap().0; drop(q);
    }
}
fn pruv_ev_accept(mut l: pruv_Loop, slot: i64) -> pruv_Loop {l.last=-1;if !pruv_ev_valid(&l,slot,2) || pruv_ev_free(&l).is_none(){pruv_ev_fail(&mut l,1);return l;}let i=slot as usize;if l.public[i].failed{return l;}let sh=l.shared.clone();let mut q=sh.state.lock().unwrap();let s=q[i].pending.pop_front();let err=q[i].err;sh.cv.notify_all();drop(q);if let Some(s)=s {return pruv_ev_socket(l,pruv_Socket{stream:Some(s),error:0,write_open:true,eof:false,buf:Vec::new()});}if err!=0{pruv_ev_mark(&mut l,i,err);}l}
fn pruv_ev_end(l: &mut pruv_Loop, i: usize, wait: bool) {
    let accepting={let mut q=l.shared.state.lock().unwrap();q[i].closing=true;l.shared.cv.notify_all();q[i].accepting};
    let mut code=0;
    match ::std::mem::replace(&mut l.slots[i],PruvEvResource::Free) {
        PruvEvResource::Socket(s,h)=>{let _=s.shutdown(::std::net::Shutdown::Both);if h.map_or(false,|h|h.join().is_err()){code=3;}},
        PruvEvResource::Listener(mut a,h,own)=>{if a.ip().is_unspecified(){a.set_ip(if a.is_ipv4(){"127.0.0.1".parse().unwrap()}else{"::1".parse().unwrap()});}if accepting && ::std::net::TcpStream::connect_timeout(&a,::std::time::Duration::from_secs(1)).is_err(){code=2;}else if h.map_or(false,|h|h.join().is_err()){code=6;}drop(own);},
        PruvEvResource::Process(mut p)=>{pruv_ev_writer_stop(l,i);let w=l.writers[i].take();let kill=!wait || l.public[i].failed;
            // R-6l-5e: a blocking wait for a running child has the other direct slots read by their reader threads meanwhile
            if !kill && !pruv_proc_poll(&mut p).unwrap_or(true) { pruv_ev_direct_threads(l); }let r=pruv_proc_finish(p,kill);match r {Ok(n)=>if wait{l.exit=n;},Err(_)=>{code=8;if wait{l.exit=0;}}}
            // a writer still blocked on a pipe a descendant holds past the grace is left to end on its own
            if let Some(mut w)=w {if let Some(h)=w.h.take() {let until=pruv_clock::Instant::now()+::std::time::Duration::from_millis(if w.left {0} else {PRUV_PROC_GRACE_MS});
                //@hook slow_writer_end PRUV_HOOK_ENDING.store(true,::std::sync::atomic::Ordering::SeqCst);
                let (m,cv)=&*w.job; let mut j=m.lock().unwrap_or_else(|e| e.into_inner());
                while !j.done { let now=pruv_clock::Instant::now(); if now>=until {break;} j=cv.wait_timeout(j,until-now).unwrap_or_else(|e| e.into_inner()).0; }
                let done=j.done; drop(j); if done && h.join().is_err(){code=8;}}}
            //@hook reap code=8;
        },_=>{}
    }
    l.public[i]=PruvEvPublic::default();l.shared.state.lock().unwrap()[i]=PruvEvQueue::default();if code!=0{pruv_ev_remember(l,code);if code==2 {pruv_ev_fail(l,2);}}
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
                            // test hook: the length of the first remainder kept back by a split
                            //@hook queue_len { let _ = PRUV_HOOK_SPLIT.compare_exchange(usize::MAX, rest.len(), ::std::sync::atomic::Ordering::SeqCst, ::std::sync::atomic::Ordering::SeqCst); }
                            q[*i].bytes[*k].push(::std::mem::replace(bytes, rest)); sh.cv.notify_all();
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
            sh.cv.notify_all();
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
            sh.cv.notify_all();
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
