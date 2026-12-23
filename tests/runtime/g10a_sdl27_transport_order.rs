fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 // overall timer and exit in one wait: -4 with exit 3, then the overall timer (-1)
 assert_eq!(sol::order(&child,true,30000,60000).as_slice(), &[-4,3,-1][..]);
 // MCP initialize window: init timer and exit in one wait: -4 with exit 3, then the init timer (-2)
 assert_eq!(sol::order(&child,false,60000,30000).as_slice(), &[-4,3,-2][..]);
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
 println!("async runtime ok");
}
