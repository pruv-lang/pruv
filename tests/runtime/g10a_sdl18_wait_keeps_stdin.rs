fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 let t0=std::time::Instant::now();
 // timeout (stdin kept open), then the explicit close lets the child exit 4
 assert_eq!(sol::run(&child,"close_out_read"),1004);
 assert!(t0.elapsed()>=std::time::Duration::from_millis(250),"waits returned early: {:?}",t0.elapsed());
 assert!(t0.elapsed()<std::time::Duration::from_secs(10),"bounded wait blocked: {:?}",t0.elapsed());
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
 println!("async runtime ok");
}
