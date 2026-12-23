fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 // warm up: the first start of a freshly built binary can take a second on macOS (file scan), not part of the wait
 let _=std::process::Command::new(&child).args(["exit","0"]).status();
 let t0=std::time::Instant::now();
 // the grandchild holds stdout and stderr for 1.5 s; the wait returns once the direct child is reaped
 assert_eq!(sol::run(&child,"1500"),5);
 assert!(t0.elapsed()<std::time::Duration::from_millis(1000),"wait followed the grandchild: {:?}",t0.elapsed());
 // the left reader threads end at the grandchild's exit
 let t1=std::time::Instant::now();
 while sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst)!=0 && t1.elapsed()<std::time::Duration::from_secs(10) { std::thread::sleep(std::time::Duration::from_millis(20)); }
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
 println!("async runtime ok");
}
