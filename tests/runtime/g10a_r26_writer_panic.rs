fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 let big:Vec<u8>=vec![1u8;65536];
 // Mode 2: the panicked writer half-closes stdin, the child prints "0\n" and exits 0; the end reports code 8.
 // The writer thread (and so the hook) exists only off unix and windows (R-6l-5d).
 #[cfg(not(any(unix,windows)))] assert_eq!(sol::run(&child,"count","0",2,&big,&[1,2,3,4,5],20000),-108);
 // unix and windows (R-6l-5d, R-6l-5g): the write runs on the caller thread, so no thread can panic: the 64 KiB land, stdin stays open
 // until ev_proc_close_stdin (mode 4) and the child counts them
 #[cfg(any(unix,windows))] assert_eq!(sol::run(&child,"count","0",4,&big,&[1,2,3,4,5],20000),4000+65536);
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
 println!("async runtime ok");
}
