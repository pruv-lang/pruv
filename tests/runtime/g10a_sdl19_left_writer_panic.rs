fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 let big:Vec<u8>=vec![1u8;65536];
 // the hooked writer waits for the deadline's stop and then panics; the child exits 5, the slot ends after that,
 // and ev_close reports the panic (code 8): 5 - 10000 * 8
 assert_eq!(sol::write_then_wait(&child,"200",&big),-79995);
 let t1=std::time::Instant::now();
 while sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst)!=0 && t1.elapsed()<std::time::Duration::from_secs(10) { std::thread::sleep(std::time::Duration::from_millis(20)); }
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
 println!("async runtime ok");
}
