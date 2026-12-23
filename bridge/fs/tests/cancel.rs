use pruv_fs::*;
use std::fs;
use std::io::Seek;
use std::path::Path;

// Keep the process-wide descriptor count independent of the file test.
static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

const CHUNK: usize = 192 * 1024;

#[cfg(unix)]
fn descriptors() -> fs::ReadDir {
    // macOS /dev/fd reports the descriptor filesystem's device number.
    let dir = if cfg!(target_os = "macos") {
        "/dev/fd"
    } else {
        "/proc/self/fd"
    };
    fs::read_dir(dir).unwrap()
}

#[cfg(unix)]
fn check_handle(path: &Path, open: bool) {
    use std::os::unix::fs::MetadataExt;
    let target = path.metadata().unwrap();
    let count = descriptors()
        .filter_map(|fd| fd.unwrap().path().metadata().ok())
        .filter(|m| m.ino() == target.ino() && m.len() == target.len())
        .count();
    assert_eq!(count, usize::from(open));
}

#[cfg(windows)]
fn check_handle(path: &Path, open: bool) {
    use std::os::windows::fs::OpenOptionsExt;
    let exclusive = fs::OpenOptions::new().read(true).share_mode(0).open(path);
    if open {
        assert_eq!(exclusive.unwrap_err().raw_os_error(), Some(32)); // ERROR_SHARING_VIOLATION
    } else {
        drop(exclusive.unwrap());
    }
}

#[test]
fn sequential_stop_and_close() {
    let _guard = TEST_LOCK.lock().unwrap();
    let mut err = -1;
    let path = std::env::temp_dir().join(format!("pruv-read-{}", temp_suffix(&mut err)));
    assert_eq!(err, 0);
    let bytes: Vec<_> = (0..3 * CHUNK + 17).map(|i| (i % 251) as u8).collect();
    fs::write(&path, &bytes).unwrap();
    struct Cleanup<'a>(&'a Path);
    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            fs::remove_file(self.0).unwrap();
        }
    }
    let _cleanup = Cleanup(&path);
    let mut buf = vec![0; 256 * 1024];
    for after in [0, 1, 2, -1] {
        let flag = new_cancel(after);
        let mut file = open_read(path.to_str().unwrap(), &mut err).unwrap();
        check_handle(&path, true);
        let scope = enter_cancel(&flag);
        let mut out = Vec::new();
        let mut reads = 0;
        loop {
            // Advance the fixture clock at the caller's chunk boundary.
            // read_next itself must observe the flag and set the error.
            let stopped = cancelled(&flag);
            let n = read_next(&mut file, &mut buf, &mut err) as usize;
            if stopped {
                assert_eq!((n, err), (0, CANCELLED));
                assert_eq!(reads, after);
                break;
            }
            assert_eq!(err, 0);
            if n == 0 {
                assert_eq!(after, -1);
                assert_eq!(out, bytes);
                break;
            }
            assert!(n <= CHUNK);
            reads += 1;
            out.extend_from_slice(&buf[..n]);
        }
        assert_eq!(file.stream_position().unwrap(), out.len() as u64);
        assert_eq!(out, bytes[..out.len()]);
        close(file);
        leave_cancel(scope);
        check_handle(&path, false);
        assert!(!interrupted());
        flag.cancel();
        assert_eq!(err, if after < 0 { 0 } else { CANCELLED });
    }
    // The digest loop polls outside read_next and enters no parser scope.
    for size in [65536, 65537, buf.len()] {
        let flag = new_cancel(1);
        let mut file = open_read(path.to_str().unwrap(), &mut err).unwrap();
        assert!(!cancelled(&flag));
        let n = read_next(&mut file, &mut buf[..size], &mut err) as usize;
        assert!(cancelled(&flag));
        assert_eq!(err, 0);
        assert!((1..=size).contains(&n));
        assert_eq!(file.stream_position().unwrap(), n as u64);
        close(file);
        check_handle(&path, false);
    }
    #[cfg(windows)]
    {
        let name = path.to_str().unwrap();
        let file = open_read(name, &mut err).unwrap();
        let original = stat(&file, &mut err).unwrap();
        let scope = enter_cancel(&new_cancel(0));
        err = -1;
        assert!(open_read(name, &mut err).is_none());
        assert_eq!(err, CANCELLED);
        err = -1;
        assert_eq!(lstat(name, &mut err), None);
        assert_eq!(err, CANCELLED);
        err = -1;
        assert_eq!(stat(&file, &mut err), None);
        assert_eq!(err, CANCELLED);
        check_handle(&path, true);
        close(file);
        check_handle(&path, false);
        leave_cancel(scope);
        let _next = enter_cancel(&new_cancel(-1));
        let absent = format!("{name}.absent");
        assert!(open_read(&absent, &mut err).is_none());
        assert_eq!(err, NOT_FOUND);
        err = -1;
        assert_eq!(lstat(&absent, &mut err), None);
        assert_eq!(err, NOT_FOUND);
        let reopened = open_read(name, &mut err).unwrap();
        assert_eq!(stat(&reopened, &mut err), Some(original));
        assert_eq!(err, 0);
        close(reopened);
        check_handle(&path, false);
    }
}

#[cfg(unix)]
fn ready(flag: &Cancel, ms: u32) -> bool {
    use rustix::event::{poll, PollFd, PollFlags, Timespec};
    use std::os::fd::BorrowedFd;
    let fd = cancel_wake_fd(flag).unwrap();
    // SAFETY: the flag owns this descriptor for the entire wait.
    let fd = unsafe { BorrowedFd::borrow_raw(fd) };
    let mut fds = [PollFd::new(&fd, PollFlags::IN)];
    let timeout = Timespec::try_from(std::time::Duration::from_millis(ms.into())).unwrap();
    rustix::io::retry_on_intr(|| poll(&mut fds, Some(&timeout))).unwrap();
    fds[0].revents().contains(PollFlags::IN)
}

#[cfg(windows)]
fn ready(flag: &Cancel, ms: u32) -> bool {
    use windows_sys::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::WaitForSingleObject;
    let event = cancel_wake_handle(flag).unwrap();
    // SAFETY: the flag owns the event throughout the wait.
    match unsafe { WaitForSingleObject(event, ms) } {
        WAIT_OBJECT_0 => true,
        WAIT_TIMEOUT => false,
        other => panic!("unexpected wait result {other}"),
    }
}

#[cfg(any(unix, windows))]
#[test]
fn persistent_cancel_wake() {
    use std::sync::{mpsc, Barrier};
    use std::thread;
    use std::time::{Duration, Instant};
    let _guard = TEST_LOCK.lock().unwrap();
    #[cfg(unix)]
    let count = || descriptors().count();
    #[cfg(unix)]
    let before = count();
    assert!(ready(&new_cancel(0), 0));
    {
        let flag = new_cancel(1);
        assert!(!ready(&flag, 0));
        #[cfg(unix)]
        {
            use rustix::fs::{fcntl_getfl, OFlags};
            use rustix::io::{fcntl_getfd, FdFlags};
            let fd = cancel_wake_fd(&flag).unwrap();
            // SAFETY: flag owns the descriptor until the end of this block.
            let fd = unsafe { std::os::fd::BorrowedFd::borrow_raw(fd) };
            assert!(fcntl_getfl(fd).unwrap().contains(OFlags::NONBLOCK));
            assert!(fcntl_getfd(fd).unwrap().contains(FdFlags::CLOEXEC));
        }
        assert!(!cancelled(&flag));
        assert!(!ready(&flag, 0));
        assert!(cancelled(&flag));
        assert!(ready(&flag, 0));
    }
    {
        let flag = new_cancel(-1);
        flag.cancel();
        assert!(ready(&flag, 0));
    }
    {
        let flag = new_cancel(-1);
        let barrier = Barrier::new(4);
        let (tx, rx) = mpsc::channel();
        let flag = &flag;
        let barrier = &barrier;
        thread::scope(|scope| {
            let workers: Vec<_> = (0..4)
                .map(|_| {
                    let tx = tx.clone();
                    scope.spawn(move || {
                        barrier.wait();
                        assert!(!ready(flag, 0));
                        tx.send(()).unwrap();
                        assert!(ready(flag, 1000));
                        Instant::now()
                    })
                })
                .collect();
            drop(tx);
            for _ in 0..4 {
                rx.recv().unwrap();
            }
            thread::sleep(Duration::from_millis(5));
            let start = Instant::now();
            flag.cancel();
            for worker in workers {
                assert!(worker.join().unwrap().duration_since(start) <= Duration::from_millis(50));
            }
        });
        flag.cancel();
        assert!(ready(flag, 0));
    }
    for _ in 0..32 {
        let flag = new_cancel(-1);
        thread::scope(|scope| {
            scope.spawn(|| flag.cancel());
            assert!(ready(&flag, 1000));
        });
    }
    #[cfg(unix)]
    assert_eq!(count(), before);
}

#[test]
fn bounded_listing_stops_at_cap_and_ends() {
    // Its helper thread opens directories, which would skew the descriptor count above.
    let _guard = TEST_LOCK.lock().unwrap();
    let root = std::env::temp_dir().join(format!("pruv-bounded-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("d")).unwrap();
    for i in 0..5 {
        fs::write(root.join(format!("f{i}")), b"x").unwrap();
    }
    let dir = root.to_str().unwrap();
    let (mut limited, mut err) = (9, 9);
    let all = readdir_bounded(dir, 10, 1500, &new_cancel(-1), &mut limited, &mut err);
    assert_eq!((all.len(), limited, err), (6, 0, 0));
    assert_eq!(all.iter().filter(|e| e.kind == DIRECTORY).count(), 1);
    let some = readdir_bounded(dir, 3, 1500, &new_cancel(-1), &mut limited, &mut err);
    assert_eq!((some.len(), limited, err), (3, 1, 0));
    let none = readdir_bounded(dir, 10, 0, &new_cancel(-1), &mut limited, &mut err);
    assert_eq!((none.len(), limited, err), (0, 2, 0));
    let stopped = readdir_bounded(dir, 10, 1500, &new_cancel(0), &mut limited, &mut err);
    assert_eq!((stopped.len(), err), (0, CANCELLED));
    let missing = readdir_bounded(&format!("{dir}/nope"), 10, 1500, &new_cancel(-1), &mut limited, &mut err);
    assert_eq!((missing.len(), err), (0, NOT_FOUND));
    let mut bad = 0;
    readdir_bounded(dir, -1, 1500, &new_cancel(-1), &mut limited, &mut bad);
    assert_eq!(bad, READ_FAILED);
    fs::remove_dir_all(&root).unwrap();
}
