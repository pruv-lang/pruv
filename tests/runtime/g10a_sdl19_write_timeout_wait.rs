fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 let _=std::process::Command::new(&child).args(["exit","0"]).status();
 let big:Vec<u8>=(0..1048576u32).map(|i|(i%251) as u8).collect();
 // the 30 ms write deadline passes with the writer blocked (the grandchild never reads stdin); the zero-time waits
 // then free the slot without the 50 ms grace (R-6l-5b): the fastest of three calls stays under 30 + 40 ms
 let mut best=std::time::Duration::from_secs(100);
 for _ in 0..3 {
  let t0=std::time::Instant::now();
  assert_eq!(sol::write_then_wait(&child,"1500",&big),5);
  best=best.min(t0.elapsed());
 }
 assert!(best<std::time::Duration::from_millis(70),"wait granted the blocked writer a grace: {:?}",best);
 // the left writer threads end when the grandchildren exit
 let t1=std::time::Instant::now();
 while sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst)!=0 && t1.elapsed()<std::time::Duration::from_secs(10) { std::thread::sleep(std::time::Duration::from_millis(20)); }
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
 println!("async runtime ok");
}
