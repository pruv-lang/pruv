use std::io::{Read,Write};
use std::net::{TcpListener,TcpStream,Shutdown};
use std::sync::mpsc;
use std::time::{Duration,Instant};
fn peer<T:Send+'static, F: FnOnce(TcpStream)->T+Send+'static>(f: F) -> (i64, std::thread::JoinHandle<T>) {
 let l=TcpListener::bind("127.0.0.1:0").unwrap();let port=l.local_addr().unwrap().port() as i64;
 (port,std::thread::spawn(move ||{let(s,_)=l.accept().unwrap();s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();s.set_write_timeout(Some(Duration::from_secs(30))).unwrap();f(s)}))
}
fn main(){
 // the loop closes a socket with input it never read, while most of the answer is still on the way
 let reply=vec![9u8;1<<20];
 let (p,h)=peer(|mut s|{s.write_all(&[7u8;5000]).unwrap();std::thread::sleep(Duration::from_millis(500));let mut got=Vec::new();let end=s.read_to_end(&mut got);(got.len(),end.map(|_|()).map_err(|e|e.kind()))});
 assert_eq!(sol::unread(p,&reply),1,"unread");assert_eq!(h.join().unwrap(),(1<<20,Ok(())),"unread peer");
 // a blocked write goes on reading the other socket
 let payload=vec![1u8;8<<20];let n=1_000_000usize;
 let (sent,wait)=mpsc::channel();
 let (a,ha)=peer(move |mut s|{wait.recv_timeout(Duration::from_secs(30)).unwrap();let mut got=Vec::new();s.read_to_end(&mut got).unwrap();got.len()});
 let (b,hb)=peer(move |mut s|{s.write_all(&vec![2u8;n]).unwrap();sent.send(()).unwrap();s.shutdown(Shutdown::Write).unwrap();let mut got=Vec::new();let _=s.read_to_end(&mut got);});
 assert_eq!(sol::both(a,b,&payload),n as i64,"both");assert_eq!(ha.join().unwrap(),8<<20,"both first");hb.join().unwrap();
 // the write limit is per step of progress: eight pauses of 100 ms add up to more than the 500 ms limit
 let (p,h)=peer(|mut s|{let mut chunk=vec![0u8;1<<20];let mut all=0;for _ in 0..8{std::thread::sleep(Duration::from_millis(100));s.read_exact(&mut chunk).unwrap();all+=chunk.len();}let mut rest=Vec::new();s.read_to_end(&mut rest).unwrap();all+rest.len()});
 assert_eq!(sol::write(p,&payload,1),1,"slow reader");assert_eq!(h.join().unwrap(),8<<20,"slow reader bytes");
 // a peer that reads nothing times the write out
 let (done,wait)=mpsc::channel::<()>();
 let (p,h)=peer(move |mut s|{wait.recv_timeout(Duration::from_secs(30)).unwrap();let mut got=Vec::new();let _=s.read_to_end(&mut got);});
 assert_eq!(sol::write(p,&vec![1u8;16<<20],4),-5,"write timeout");done.send(()).unwrap();h.join().unwrap();
 // a process wait goes on reading: the peer's bytes are taken long before the child exits
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 for mode in 0..2 {
  let (p,h)=peer(move |mut s|{let t=Instant::now();s.write_all(&vec![3u8;n]).unwrap();let took=t.elapsed();let mut got=Vec::new();let _=s.read_to_end(&mut got);took});
  let t=Instant::now();let result=sol::waits(p,&child,mode);let whole=t.elapsed();
  assert!(result>=0,"wait {mode}: {result}");let took=h.join().unwrap();
  assert!(whole>=Duration::from_millis(1400) && took<Duration::from_millis(1200),"wait {mode}: peer {took:?} call {whole:?}");
 }
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);println!("async runtime ok");
}
