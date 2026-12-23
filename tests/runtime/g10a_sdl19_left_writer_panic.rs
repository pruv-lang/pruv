fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 let big:Vec<u8>=vec![1u8;65536];
 // the hooked writer waits for the deadline's stop and then panics; the child exits 5, the slot ends after that,
 // and ev_close reports the panic (code 8): 5 - 10000 * 8
 #[cfg(not(any(unix,windows)))] assert_eq!(sol::write_then_wait(&child,"200",&big),-79995);
 // unix and windows (R-6l-5d, R-6l-5g): no writer thread is left; 1 MiB does not fit the pipe, the deadline half-closes stdin on the
 // caller thread and the end has no writer to report: exit 5, no code
 // (a first run of the fresh child binary can take seconds on macOS, more than the 400 zero-time waits)
 #[cfg(any(unix,windows))] { let _=std::process::Command::new(&child).args(["exit","0"]).status(); let big:Vec<u8>=vec![1u8;1<<20]; assert_eq!(sol::write_then_wait(&child,"200",&big),5); }
 let t1=std::time::Instant::now();
 while sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst)!=0 && t1.elapsed()<std::time::Duration::from_secs(10) { std::thread::sleep(std::time::Duration::from_millis(20)); }
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
 println!("async runtime ok");
}
