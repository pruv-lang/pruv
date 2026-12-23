fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 let _=std::process::Command::new(&child).args(["exit","0"]).status();
 let t0=std::time::Instant::now();
 // stderr fails (hook) while the grandchild holds both pipes for 1.5 s: the stdout reader, which sees the shared slot
 // error, is not joined while it is still open
 let r=sol::run(&child,"1500");
 assert!(t0.elapsed()<std::time::Duration::from_millis(1000),"wait followed the grandchild: {:?}",t0.elapsed());
 let t1=std::time::Instant::now();
 while sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst)!=0 && t1.elapsed()<std::time::Duration::from_secs(10) { std::thread::sleep(std::time::Duration::from_millis(20)); }
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
 println!("result {}", r);
}
