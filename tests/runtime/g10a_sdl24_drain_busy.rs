fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 let _=std::process::Command::new(&child).args(["exit","0"]).status();
 // the grandchild holds the outputs 3 s; a drain that checked its bound only when nothing was ready reads until then
 let t=std::time::Instant::now();
 assert_eq!(sol::left(&child,"3000"),1);
 let dt=t.elapsed();
 assert!(dt<std::time::Duration::from_millis(1500), "ev_close drained past its bound: {:?}", dt);
 println!("async runtime ok");
}
