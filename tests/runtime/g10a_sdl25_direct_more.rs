fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 let _=std::process::Command::new(&child).args(["exit","0"]).status();
 // ev_proc_wait_for on slot 1 also reads slot 0's pipe into its queue: at least the 1 MiB cap is there at once
 // (with only slot 1's pipes read, slot 0 would give one pipe's worth, at most 64 KiB). A reader-thread batch larger than
 // the room left is split, so the queue reaches the cap (SD-LANG-27: it used to stop one batch short, e.g. 1044480).
 // SD-LANG-28: the test-only `queue_len` hook records the queue length the first read finds, so the bar counts the bytes
 // queued when the step returned, not bytes queued while the reads made room; `queued` also checks every byte's order
 let q=||{ sol::PRUV_HOOK_QUEUED.load(std::sync::atomic::Ordering::SeqCst) };
 let reset=||{ sol::PRUV_HOOK_QUEUED.store(usize::MAX, std::sync::atomic::Ordering::SeqCst) };
 reset();
 let got=sol::queued(&child,1,&[]);
 assert!(got>=1<<20, "slot 0 not read while slot 1 was waited for: {}", got);
 assert!(q()>=1<<20 && q()!=usize::MAX, "queue after ev_proc_wait_for: {}", q());
 // ev_proc_wait on slot 1 has slot 0 read by its reader threads meanwhile
 reset();
 let got=sol::queued(&child,3,&[]);
 assert!(got>=1<<20, "slot 0 not read while ev_proc_wait waited for slot 1: {}", got);
 assert!(q()>=1<<20 && q()!=usize::MAX, "queue after ev_proc_wait: {}", q());
 // a stdin write that waits on slot 1 also reads slot 0's pipe into its queue
 let data=vec![7u8;4<<20];
 reset();
 let got=sol::queued(&child,2,&data);
 assert!(got>=1<<20, "slot 0 not read while slot 1's stdin write waited: {}", got);
 assert!(q()>=1<<20 && q()!=usize::MAX, "queue after ev_proc_write_for: {}", q());
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
 // an empty destination never gives bytes, still sees the end of file; the bytes stay for the next read
 assert_eq!(sol::empty(&child), b"a b\n!".to_vec());
 println!("async runtime ok");
}
