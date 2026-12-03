fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 let _=std::process::Command::new(&child).args(["exit","0"]).status();
 let data:Vec<u8>=b"{\"id\":1}\n".to_vec();
 // R-6l-5c: a writer that has not ended when the 50 ms grace runs out is left to end on its own (it is not joined).
 // The hook `writer_past_grace` makes the writer end 300 ms after it sees the stop: the close returns after the grace
 // (at least 50 ms, well under 300 ms) with the writer thread still alive, and the thread ends on its own later.
 // The writer thread exists only off unix and windows (R-6l-5d).
 #[cfg(not(any(unix,windows)))] {
  let mut best=std::time::Duration::from_secs(100);
  for _ in 0..3 {
   let t0=std::time::Instant::now();
   assert_eq!(sol::close_past_grace(&child,1,&data,false),1);
   let d=t0.elapsed();
   assert!(d>=std::time::Duration::from_millis(50),"close did not wait the grace: {:?}",d);
   assert!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst)>=1,"the writer past the grace was joined");
   best=best.min(d);
   let t1=std::time::Instant::now();
   while sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst)!=0 && t1.elapsed()<std::time::Duration::from_secs(10) { std::thread::sleep(std::time::Duration::from_millis(5)); }
   assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
  }
  assert!(best<std::time::Duration::from_millis(250),"close waited for the writer past the grace: {:?}",best);
 }
 // unix and windows (R-6l-5d, R-6l-5g): the write ran on the caller thread, so the close has no writer to wait for: no grace, no thread
 // The best of the runs is checked, so one slow run on a loaded machine does not fail the test.
 #[cfg(any(unix,windows))] {
  let mut best=std::time::Duration::from_secs(100);
  for _ in 0..5 {
   let t0=std::time::Instant::now();
   assert_eq!(sol::close_past_grace(&child,1,&data,false),1);
   best=best.min(t0.elapsed());
   assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
  }
  assert!(best<std::time::Duration::from_millis(50),"close waited a grace: {:?}",best);
 }
 println!("async runtime ok");
}
