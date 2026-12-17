use pruv_fs::*;
use std::fs;
use std::io::Seek;
use std::path::Path;

const CHUNK: usize = 192 * 1024;

#[cfg(unix)]
fn check_handle(path: &Path, open: bool) {
    use std::os::unix::fs::MetadataExt;
    let target = path.metadata().unwrap();
    // macOS /dev/fd reports the descriptor filesystem's device number.
    let dir = if cfg!(target_os = "macos") {
        "/dev/fd"
    } else {
        "/proc/self/fd"
    };
    let count = fs::read_dir(dir)
        .unwrap()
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
