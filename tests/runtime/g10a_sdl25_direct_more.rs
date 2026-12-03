fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 let _=std::process::Command::new(&child).args(["exit","0"]).status();
 // ev_proc_wait_for on slot 1 also reads slot 0's pipe into its queue: the 1 MiB cap is there when the step returns
 // (with only slot 1's pipes read, slot 0 would give one pipe's worth, at most 64 KiB). The test-only `queue_len` hook
 // records the longest queue under the loop lock where the step returns (SD-LANG-29; SD-LANG-28 read it at the first
 // read, after the reads could have made room), and `queued` reads all 2 MiB, every byte checked against its offset.
 let q=||{ sol::PRUV_HOOK_QUEUED.load(std::sync::atomic::Ordering::SeqCst) };
 let split=||{ sol::PRUV_HOOK_SPLIT.load(std::sync::atomic::Ordering::SeqCst) };
 let reset=||{ sol::PRUV_HOOK_QUEUED.store(usize::MAX, std::sync::atomic::Ordering::SeqCst); sol::PRUV_HOOK_SPLIT.store(usize::MAX, std::sync::atomic::Ordering::SeqCst) };
 reset();
 let got=sol::queued(&child,1,&[]);
 assert_eq!(got, 2<<20, "slot 0 bytes (how 1)");
 assert!(q()>=1<<20 && q()!=usize::MAX, "queue after ev_proc_wait_for: {}", q());
 // ev_proc_wait on slot 1 has slot 0 read by its reader threads meanwhile; under the hook they send fixed 3000-byte
 // batches, so the batch that reaches the cap is split: 1576 bytes queued (1048576 = 349 * 3000 + 1576) and a 1424-byte
 // remainder kept back until the reads make room (SD-LANG-27; the whole-batch wait stopped at 349 * 3000 = 1047000)
 reset();
 let got=sol::queued(&child,3,&[]);
 assert_eq!(got, 2<<20, "slot 0 bytes (how 3)");
 assert!(q()>=1<<20 && q()!=usize::MAX, "queue after ev_proc_wait: {}", q());
 // only the unix targets that claim O_NONBLOCK (the direct pipe read, same list as pruv_ev_sys::O_NONBLOCK != 0): elsewhere
 // the reader threads run before the slot is added, so the whole queue may move over and no cap split is due
 if cfg!(any(target_os="linux",target_os="android",target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos",target_os="freebsd",target_os="netbsd",target_os="openbsd",target_os="dragonfly",target_os="solaris",target_os="illumos")) { assert_eq!(split(), 3000-1576, "split remainder after ev_proc_wait"); }
 // a stdin write that waits on slot 1 also reads slot 0's pipe into its queue
 let data=vec![7u8;4<<20];
 reset();
 let got=sol::queued(&child,2,&data);
 assert_eq!(got, 2<<20, "slot 0 bytes (how 2)");
 assert!(q()>=1<<20 && q()!=usize::MAX, "queue after ev_proc_write_for: {}", q());
 assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst),0);
 // an empty destination never gives bytes, still sees the end of file; the bytes stay for the next read
 assert_eq!(sol::empty(&child), b"a b\n!".to_vec());
 println!("async runtime ok");
}
