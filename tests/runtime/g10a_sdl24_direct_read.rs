fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 let _=std::process::Command::new(&child).args(["exit","0"]).status();
 // end of file: every byte, then EOF, then the exit status
 assert_eq!(sol::gather(&child,"args","a b",2000), b"a b\n".to_vec());
 // a line written in two pieces 300 ms apart and a last line with no newline arrive whole and in order
 assert_eq!(sol::gather(&child,"partial","",2000), b"partial\nend".to_vec());
 // a deadline with nothing more to read: the wait times out after its deadline with the line read so far
 let t0=std::time::Instant::now();
 assert_eq!(sol::gather(&child,"hold","",150), b"ready\n".to_vec());
 let dt=t0.elapsed();
 assert!(dt>=std::time::Duration::from_millis(150), "the wait ended before its deadline: {:?}", dt);
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
 // the 1 MiB cap per stream: a stream left unread is queued up to the cap (the child is not held at the pipe size),
 // past it the child waits until the stream is read; then every byte of both streams arrives
 let split=|v: i64| (v & ((1<<21)-1), (v>>21) & ((1<<21)-1), v>>42);
 let (first,out,err)=split(sol::cap(&child,"524288",524288,524288));
 assert_eq!((first,out,err),(524288,524288,524288));
 let big:i64=1572864;
 let (first,out,err)=split(sol::cap(&child,"1572864",(1<<20)-65536,big));
 assert!(first>=(1<<20)-65536 && first<big, "stdout read before stderr while stderr was unread: {}", first);
 assert_eq!((out,err),(big,big));
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
 // exactly the cap on both streams, then exit: both ends of file are seen with full queues, the slot ends with code 0
 assert_eq!(sol::exact(&child,"1048576"),0);
 println!("async runtime ok");
}
