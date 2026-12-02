fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 let _=std::process::Command::new(&child).args(["exit","0"]).status();
 let t0=std::time::Instant::now();
 let got=sol::mixed(&child);
 // only unix (with O_NONBLOCK, every host this suite runs on) has direct slots; elsewhere the readers start at spawn,
 // the hook is not reached and the wait runs to its 2 s deadline
 if cfg!(unix) {
  assert_eq!(got,110-2);
  assert!(t0.elapsed()<std::time::Duration::from_millis(1500), "the slot error was not reported at once: {:?}", t0.elapsed());
 }
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
 println!("async runtime ok");
}
