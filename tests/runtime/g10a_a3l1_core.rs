use std::io::{Read,Write};
use std::net::{TcpListener,TcpStream,Shutdown};
use std::time::Duration;
fn peers<F: FnOnce(TcpListener)+Send+'static>(f: F) -> (i64, std::thread::JoinHandle<()>) {
 let l=TcpListener::bind("127.0.0.1:0").unwrap();let port=l.local_addr().unwrap().port() as i64;(port,std::thread::spawn(move ||f(l)))
}
fn drain(mut s: TcpStream) { s.set_read_timeout(Some(Duration::from_secs(10))).unwrap(); let mut b=Vec::new(); let _=s.read_to_end(&mut b); }
fn bytes(n: usize) -> Vec<u8> { (0..n).map(|i|(i%251) as u8).collect() }
fn main(){
 // partial reads: pieces with pauses between them, then a half close
 let (p,h)=peers(|l|{let(mut s,_)=l.accept().unwrap();for (i,c) in bytes(60000).chunks(7001).enumerate(){s.write_all(c).unwrap();std::thread::sleep(Duration::from_millis(if i%2==0 {5} else {0}));}s.shutdown(Shutdown::Write).unwrap();drain(s);});
 assert_eq!(sol::partial(p),60000,"partial");h.join().unwrap();
 // the peer closes while the loop is not reading and its queue is full
 let n=(1<<20)+(64<<10);
 let (p,h)=peers(move |l|{let(mut s,_)=l.accept().unwrap();s.set_write_timeout(Some(Duration::from_secs(10))).unwrap();s.write_all(&bytes(n)).unwrap();});
 assert_eq!(sol::paused(p),n as i64,"paused");h.join().unwrap();
 let (p,h)=peers(|l|{let mut all=Vec::new();for _ in 0..40{let(mut s,_)=l.accept().unwrap();s.write_all(&[5;10]).unwrap();all.push(s);}for s in all{drain(s);}});
 assert_eq!(sol::many(p),40,"many");h.join().unwrap();
 let (p,h)=peers(|l|{let mut all=Vec::new();for _ in 0..2{let(mut s,_)=l.accept().unwrap();s.write_all(b"aaaa").unwrap();all.push(s);}
  let(mut c,_)=l.accept().unwrap();std::thread::sleep(Duration::from_millis(200));c.write_all(b"bb").unwrap();all.push(c);for s in all{drain(s);}});
 assert_eq!(sol::reuse(p),0,"reuse");h.join().unwrap();
 // unaccepted connections of a closing loop see the end, and the port is free again
 let port={let l=TcpListener::bind("127.0.0.1:0").unwrap();l.local_addr().unwrap().port()};
 let h=std::thread::spawn(move ||{let mut all=Vec::new();for _ in 0..3{let s=loop{match TcpStream::connect(("127.0.0.1",port)){Ok(s)=>break s,Err(_)=>std::thread::sleep(Duration::from_millis(5))}};all.push(s);}
  for mut s in all{s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();let mut b=[0u8;1];match s.read(&mut b){Ok(0)=>{},Ok(_)=>panic!("data from a closed loop"),Err(e)=>assert!(e.kind()!=std::io::ErrorKind::WouldBlock && e.kind()!=std::io::ErrorKind::TimedOut,"pending connection left open: {e}")}}});
 assert_eq!(sol::pending(port as i64),2,"pending");h.join().unwrap();
 TcpListener::bind(("127.0.0.1",port)).unwrap();
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);println!("async runtime ok");
}
