fn main(){
 let l=std::net::TcpListener::bind("127.0.0.1:0").unwrap();let port=l.local_addr().unwrap().port();
 let h=std::thread::spawn(move ||{let (s,_)=l.accept().unwrap();drop(s);});
 let got=sol::end_race(port as i64);
 h.join().unwrap();
 assert_eq!(got,1);
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0); println!("async runtime ok");}
