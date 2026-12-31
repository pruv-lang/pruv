//! Tie another process to this one: it is killed when the tie is dropped or
//! when this process ends, however it ends. Unix has no such option for a
//! process that already runs, so a small `/bin/sh` watcher holds the read end of
//! a pipe whose only write end is here. Windows uses a kill-on-close Job object.

/// A tie to one process. Dropping it kills that process; [`untether`] does not.
pub struct Tether(Option<imp::Tie>);

/// Tie the process `pid` to this one. `None` with the operating system's error
/// in `err` when that is not possible; `err` is 0 on success. Call it while
/// `pid` is known to name the intended process, for a child before it is waited
/// for.
pub fn tether(pid: i64, err: &mut i64) -> Option<Tether> {
    *err = 0;
    match imp::tie(pid) {
        Ok(tie) => Some(Tether(Some(tie))),
        Err(e) => {
            *err = i64::from(e.raw_os_error().unwrap_or(-1));
            None
        }
    }
}

/// Remove the tie and leave the process running.
pub fn untether(mut tether: Tether) {
    if let Some(tie) = tether.0.take() {
        imp::release(tie);
    }
}

impl Drop for Tether {
    fn drop(&mut self) {
        if let Some(tie) = self.0.take() {
            imp::cut(tie);
        }
    }
}

#[cfg(unix)]
mod imp {
    use std::io::{self, Write};
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command, Stdio};

    /// The watcher process. Its stdin closes when this process ends.
    pub struct Tie(Child);

    // A line means "let it live"; the end of the input means "kill it".
    const SCRIPT: &str = "IFS= read -r line || kill -9 \"$0\"";

    pub fn tie(pid: i64) -> io::Result<Tie> {
        let target = libc::pid_t::try_from(pid)
            .ok()
            .filter(|p| *p > 1)
            .ok_or_else(|| io::Error::from_raw_os_error(libc::EINVAL))?;
        // SAFETY: signal 0 only asks whether the process can be signalled.
        if unsafe { libc::kill(target, 0) } != 0 {
            return Err(io::Error::last_os_error());
        }
        // Its own process group: a signal sent to this process's group must not
        // end the watcher before it can act.
        Command::new("/bin/sh")
            .arg("-c")
            .arg(SCRIPT)
            .arg(target.to_string())
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map(Tie)
    }

    pub fn release(Tie(mut watcher): Tie) {
        if let Some(mut input) = watcher.stdin.take() {
            // A watcher that is gone cannot kill anything either.
            let _ = input.write_all(b"keep\n");
        }
        let _ = watcher.wait();
    }

    pub fn cut(Tie(mut watcher): Tie) {
        drop(watcher.stdin.take());
        // Waiting makes the kill happen before this returns.
        let _ = watcher.wait();
    }
}

#[cfg(windows)]
mod imp {
    use std::io;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
    };

    /// The job holding the process. The system closes it when this process ends.
    pub struct Tie(isize);

    fn set_flags(job: HANDLE, flags: u32) -> bool {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = flags;
        let size = std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
        // SAFETY: `limits` is readable for `size` bytes and `job` is a job.
        unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                std::ptr::addr_of!(limits).cast(),
                size,
            ) != 0
        }
    }

    pub fn tie(pid: i64) -> io::Result<Tie> {
        // 87 is ERROR_INVALID_PARAMETER
        let target = u32::try_from(pid)
            .ok()
            .filter(|p| *p > 1)
            .ok_or_else(|| io::Error::from_raw_os_error(87))?;
        // SAFETY: no pointers; the job is unnamed and its handle is not inherited.
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return Err(io::Error::last_os_error());
        }
        let close = |handle: HANDLE| {
            // SAFETY: the handle was opened here and is closed once.
            unsafe { CloseHandle(handle) };
        };
        if !set_flags(job, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE) {
            let e = io::Error::last_os_error();
            close(job);
            return Err(e);
        }
        // SAFETY: no pointers.
        let process = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, target) };
        if process.is_null() {
            let e = io::Error::last_os_error();
            close(job);
            return Err(e);
        }
        // SAFETY: both handles are open.
        let assigned = unsafe { AssignProcessToJobObject(job, process) } != 0;
        let e = io::Error::last_os_error();
        close(process);
        if !assigned {
            close(job);
            return Err(e);
        }
        Ok(Tie(job as isize))
    }

    pub fn release(Tie(job): Tie) {
        let job = job as HANDLE;
        // If the flag cannot be cleared, keeping the handle keeps the process
        // alive until this process ends.
        if set_flags(job, 0) {
            // SAFETY: the handle is owned by the tie and closed once.
            unsafe { CloseHandle(job) };
        }
    }

    pub fn cut(Tie(job): Tie) {
        let job = job as HANDLE;
        // SAFETY: the handle is owned by the tie and closed once.
        unsafe {
            TerminateJobObject(job, 1);
            CloseHandle(job);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{tether, untether};
    use std::process::{Child, Command, Stdio};

    fn sleeper() -> Child {
        #[cfg(unix)]
        let mut command = Command::new("/bin/cat");
        #[cfg(windows)]
        let mut command = Command::new("sort");
        // Both wait for the end of an input that stays open until the child is dropped.
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    }

    #[test]
    fn a_dropped_tie_kills_and_a_released_one_does_not() {
        let mut err = 0;
        let mut kept = sleeper();
        untether(tether(i64::from(kept.id()), &mut err).unwrap());
        assert_eq!(err, 0);
        assert!(kept.try_wait().unwrap().is_none());

        let mut cut = sleeper();
        drop(tether(i64::from(cut.id()), &mut err).unwrap());
        // the child ends although its input is still open
        let input = cut.stdin.take();
        assert!(!cut.wait().unwrap().success());
        drop(input);

        kept.kill().unwrap();
        kept.wait().unwrap();
    }

    #[test]
    fn ids_that_are_not_one_process_are_refused() {
        for pid in [-1, 0, 1, i64::MAX] {
            let mut err = 0;
            assert!(tether(pid, &mut err).is_none(), "{pid}");
            assert_ne!(err, 0);
        }
    }
}
