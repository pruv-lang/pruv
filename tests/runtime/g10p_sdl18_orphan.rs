fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 // warm up: the first start of a freshly built binary can take a second on macOS (file scan), not part of the wait
 let _=std::process::Command::new(&child).args(["exit","0"]).status();
 let t0=std::time::Instant::now();
 // the grandchild holds stdout and stderr for 3 s; the wait returns once the direct child is reaped
 assert_eq!(sol::run(&child,"3000"),5);
 assert!(t0.elapsed()<std::time::Duration::from_millis(1500),"wait followed the grandchild: {:?}",t0.elapsed());
 println!("orphan ok");
}
