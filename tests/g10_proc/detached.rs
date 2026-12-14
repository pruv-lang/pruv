// Emit g10p_tree.pruv or g10a_r05_spawn.pruv with --emit rs --no-verify.
// Insert this driver before the closing brace of mod pruv_impl, then append
// fn main() { pruv_impl::check_detached(); } at crate root.
// Compile with rustc -O --edition=2021 (add --cfg event_loop for g10a).
// Run with --baseline to print counts without enforcing the allocation budget.
// For Windows peak RSS, alternate fresh parents with --plain and --job.
// Each waits for one identical self-spawn. --job includes the new group,
// suspension, kill-on-close Job, assignment and resume. --direct runs Pruv.
// Compare the parent only, with the same binary and external RSS sampler.
use std::alloc::{GlobalAlloc, Layout, System};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

static CALLS: AtomicUsize = AtomicUsize::new(0);
struct Counter;
#[global_allocator]
static ALLOC: Counter = Counter;

unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}

#[cfg(windows)]
fn hand_spawn(cmd: &mut Command) -> (std::process::Child, std::os::windows::io::OwnedHandle) {
    use std::os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
        process::CommandExt,
    };
    #[repr(C)]
    #[derive(Default)]
    struct Limits {
        times: [i64; 2],
        flags: u32,
        working_set: [usize; 2],
        active: u32,
        affinity: usize,
        priority: u32,
        scheduling: u32,
        counters: [u64; 6],
        memory: [usize; 4],
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(attr: RawHandle, name: *const u16) -> RawHandle;
        fn SetInformationJobObject(
            job: RawHandle,
            class: i32,
            info: *const Limits,
            size: u32,
        ) -> i32;
        fn AssignProcessToJobObject(job: RawHandle, child: RawHandle) -> i32;
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtResumeProcess(child: RawHandle) -> i32;
    }
    let raw = unsafe { CreateJobObjectW(std::ptr::null_mut(), std::ptr::null()) };
    assert!(!raw.is_null());
    let job = unsafe { OwnedHandle::from_raw_handle(raw) };
    let limits = Limits {
        flags: 0x2000,
        ..Default::default()
    }; // KILL_ON_JOB_CLOSE
    assert_ne!(
        unsafe { SetInformationJobObject(raw, 9, &limits, size_of::<Limits>() as u32) },
        0
    );
    // Suspended, new process group, no window.
    let mut child = cmd.creation_flags(4 | 0x200 | 0x0800_0000).spawn().unwrap();
    let h = child.as_raw_handle();
    if unsafe { AssignProcessToJobObject(raw, h) == 0 || NtResumeProcess(h) < 0 } {
        let _ = child.kill();
        drop(job);
        let _ = child.wait();
        panic!("job setup failed");
    }
    (child, job)
}

fn hand_direct(cmd: &mut Command) -> std::process::Child {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(cmd, 0x0800_0000);
    cmd.spawn().unwrap()
}

fn hand(path: &str, args: &[&str], stop: bool, direct: bool) -> usize {
    CALLS.store(0, Relaxed);
    let mut cmd = Command::new(path);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if direct {
        let mut child = hand_direct(&mut cmd);
        if stop {
            child.kill().unwrap();
        }
        assert_eq!(child.wait().unwrap().success(), !stop);
        return CALLS.load(Relaxed);
    }
    #[cfg(unix)]
    let mut child = std::os::unix::process::CommandExt::process_group(&mut cmd, 0)
        .spawn()
        .unwrap();
    #[cfg(windows)]
    let (mut child, _job) = hand_spawn(&mut cmd);
    if stop {
        #[cfg(unix)]
        {
            unsafe extern "C" {
                fn kill(pid: i32, sig: i32) -> i32;
            }
            assert_eq!(unsafe { kill(-(child.id() as i32), 9) }, 0);
        }
        #[cfg(windows)]
        {
            use std::os::windows::io::{AsRawHandle, RawHandle};
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn TerminateJobObject(job: RawHandle, code: u32) -> i32;
            }
            assert_ne!(unsafe { TerminateJobObject(_job.as_raw_handle(), 1) }, 0);
        }
    }
    assert_eq!(child.wait().unwrap().success(), !stop);
    CALLS.load(Relaxed)
}

fn args_for(args: &[&str]) -> pruv_ProcessArgs {
    args.iter()
        .fold(pruv_proc_args_new(), |a, text| pruv_proc_args_push(a, text))
}

fn generated(path: &str, args: &[&str], kill: bool, direct: bool) -> [usize; 3] {
    CALLS.store(0, Relaxed);
    let a = args_for(args);
    let build = CALLS.swap(0, Relaxed);
    let p = if direct {
        pruv_proc_spawn_direct(path, &a, "")
    } else {
        pruv_proc_spawn_detached(path, &a, "")
    };
    let spawn = CALLS.swap(0, Relaxed);
    let status = pruv_proc_finish(p, kill).unwrap();
    assert_eq!(status == 0, !kill);
    [build, spawn, CALLS.load(Relaxed)]
}

pub fn check_detached() {
    let arg = std::env::args().nth(1);
    if arg.as_deref() == Some("/PID") {
        assert!(std::env::args()
            .skip(1)
            .eq(["/PID", "4294967295", "/T", "/F"]));
        return;
    }
    if arg.as_deref() == Some("hold") {
        std::thread::sleep(std::time::Duration::from_secs(10));
        return;
    }
    let exe = std::env::current_exe().unwrap();
    let path = exe.to_str().unwrap();
    let baseline = arg.as_deref() == Some("--baseline");
    let switches = &["/PID", "4294967295", "/T", "/F"][..];
    match arg.as_deref() {
        Some("--plain") => {
            hand(path, switches, false, true);
            return;
        }
        #[cfg(windows)]
        Some("--job") => {
            hand(path, switches, false, false);
            return;
        }
        Some("--direct") => {
            generated(path, switches, false, true);
            return;
        }
        None | Some("--baseline") => {}
        _ => panic!("unknown mode"),
    }
    for direct in [false, true] {
        for args in [switches, &["hold"][..]] {
            let kill = args[0] == "hold";
            for round in 0..9 {
                let reference = hand(path, args, kill, direct);
                let actual = generated(path, args, kill, direct);
                println!("{round} direct={direct} kill={kill} hand={reference} args/spawn/finish={actual:?}");
                if !baseline && round > 0 {
                    assert_eq!(actual[0], 0);
                    assert_eq!(actual[2], 0);
                    assert!(actual.iter().sum::<usize>() <= reference);
                }
            }
        }
    }
    let mut p = pruv_proc_spawn_direct(path, &args_for(&["hold"]), "");
    assert!(p.tree.is_none() && p.outq.is_none() && p.errq.is_none() && p.stdin.is_none());
    assert!(!pruv_proc_poll(&mut p).unwrap());
    let pid = pruv_proc_pid(&p);
    #[cfg(unix)]
    {
        unsafe extern "C" {
            fn getpgid(pid: i32) -> i32;
            fn getpgrp() -> i32;
        }
        assert_eq!(unsafe { getpgid(pid as i32) }, unsafe { getpgrp() });
    }
    #[cfg(windows)]
    assert_eq!(pruv_tree::raw(pid, true, 0), 3);
    assert_ne!(pruv_proc_finish(p, true).unwrap(), 0);
    let mut p = pruv_proc_spawn_direct(path, &args_for(switches), "");
    p.child.as_mut().unwrap().wait().unwrap();
    assert!(pruv_proc_poll(&mut p).unwrap());
    assert_eq!(pruv_proc_finish(p, false), Ok(0));
    let short = ["", "é", "1234567890123456789012", "", ""];
    for input in [
        &short[..],
        &["", "é", "12345678901234567890123", "", ""],
        &["a", "b", "c", "d", "e", "", "f"],
    ] {
        let args = args_for(input);
        let cmd = pruv_proc_command(
            path,
            args.args.iter().map(AsRef::<str>::as_ref),
            "",
            &args_for(&[]).args,
            &args_for(&[]).args,
        )
        .unwrap();
        assert!(cmd.get_args().eq(input.iter().map(std::ffi::OsStr::new)));
    }
    assert_eq!(
        pruv_proc_spawn_detached(path, &args_for(&["a\0b"]), "").error,
        1
    );
    for direct in [false, true] {
        let spawn = || {
            if direct {
                pruv_proc_spawn_direct(path, &args_for(switches), "")
            } else {
                pruv_proc_spawn_detached(path, &args_for(switches), "")
            }
        };
        let mut p = spawn();
        assert!(!p.stdout_eof && !p.stderr_eof);
        p = pruv_proc_read(p, 1, 1);
        assert!(p.stdout_eof && !p.stderr_eof);
        for stream in [2, 1] {
            p = pruv_proc_read(p, stream, 1);
        }
        assert!(p.stdout_eof && p.stderr_eof);
        assert_eq!(pruv_proc_finish(pruv_proc_read_all(p), false), Ok(0));
        #[cfg(event_loop)]
        {
            let l = pruv_ev_process(pruv_ev_new(1), spawn());
            assert_eq!(l.public[0].ends, [false, true]);
            assert!(!l.public[0].eof);
            let l = pruv_ev_wait(l, 1000);
            assert_eq!(l.event_kind, 3);
            let l = pruv_ev_wait(l, 0);
            assert_eq!(l.event_kind, 0);
            let l = pruv_ev_read(l, 0, 1, 1, true);
            assert!(l.public[0].eof);
            assert!(pruv_ev_close(l).is_ok());
        }
    }
    #[cfg(windows)]
    {
        assert!(pruv_proc_batch("é.CmD ."));
        assert!(pruv_proc_batch("a.BaT"));
        assert!(!pruv_proc_batch("éexe"));
        let mut live: Vec<_> = (0..6)
            .map(|_| pruv_proc_spawn_detached(path, &args_for(&["hold"]), ""))
            .collect();
        live.swap(0, 5);
        for p in live {
            let pid = pruv_proc_pid(&p);
            assert_eq!(pruv_tree::raw(pid, true, 0), 0);
            assert_eq!(pruv_tree::raw(pid, true, 9), 0);
            assert!(pruv_proc_finish(p, false).is_ok());
            assert_eq!(pruv_tree::raw(pid, true, 0), 3);
        }
    }
}
