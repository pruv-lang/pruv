fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 let _=std::process::Command::new(&child).args(["exit","0"]).status();
 let data:Vec<u8>=b"{\"id\":1}\n".to_vec();
 // R-6l-5c: freeing a process slot waits for its stdin writer thread on the job condvar and then joins it.
 // The hook `slow_writer_end` makes the writer end 300 us after the slot end starts waiting for it (the end raises a
 // flag the writer waits for), so every close finds it still running: a condvar wait returns when it ends (about
 // 0.5 ms per round with the spawn), while a 1 ms sleep poll pays at least one 1 ms quantum per round. The fastest
 // single round is the bound, so a loaded machine does not fail it. A round also pays a child spawn and kill, which
 // takes about 1 ms on CI runners, so the bound is on the round minus the fastest bare spawn-and-reap of the same child
 // (900 us: the condvar wake costs about 0.35 ms over the spawn, a 1 ms poll at least 1 ms). The writer thread is
 // joined, not left: no loop thread is alive when the close returns. On unix (R-6l-5d) the write runs on the caller
 // thread and there is no writer to wait for: the same bounds hold with nothing to join.
 // Spawns and closes alternate, so a slow stretch of the machine hits both, and the rounds go on (at least 60, at most
 // 20 s) until the bound holds: more rounds cannot make a 1 ms poll pass, since every one of its rounds pays the quantum.
 let limit=std::time::Duration::from_micros(900);
 let mut spawn=std::time::Duration::from_secs(100);
 let mut best=std::time::Duration::from_secs(100);
 let t=std::time::Instant::now();
 let mut rounds=0;
 while rounds<60 || (best.saturating_sub(spawn)>=limit && t.elapsed()<std::time::Duration::from_secs(20)) {
  rounds+=1;
  let t0=std::time::Instant::now();
  let mut c=std::process::Command::new(&child).arg("echo").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
  let _=c.kill(); let _=c.wait();
  spawn=spawn.min(t0.elapsed());
  let t0=std::time::Instant::now();
  assert_eq!(sol::close_after_write(&child,1,&data,false),1);
  best=best.min(t0.elapsed());
  assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0,"a loop thread outlived the close");
 }
 let over=best.saturating_sub(spawn);
 assert!(over<limit,"close polled the writer thread with a sleep: {:?} over a {:?} spawn",over,spawn);
 // the waiting close (`ev_proc_close_stdin` then `ev_proc_wait`) keeps its order: the child sees end of input once the
 // writer ends and exits 0
 assert_eq!(sol::close_after_write(&child,10,&data,true),10);
 let t1=std::time::Instant::now();
 while sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst)!=0 && t1.elapsed()<std::time::Duration::from_secs(10) { std::thread::sleep(std::time::Duration::from_millis(20)); }
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
 println!("async runtime ok");
}
