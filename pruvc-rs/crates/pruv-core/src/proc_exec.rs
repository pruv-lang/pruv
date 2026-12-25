    use super::ExecStatus;
    struct Sink<'a> {
        status: ExecStatus,
        out: &'a mut ::std::vec::Vec<u8>,
        err: &'a mut ::std::vec::Vec<u8>,
        out_left: usize,
        out_start: usize,
        out_tail: Option<Ring>,
        stderr: Ring,
        err_tail: bool,
    }

    // Grow geometrically, but never double a nearly full buffer past its limit.
    fn reserve_bounded(dst: &mut Vec<u8>, needed: usize, left: usize) {
        if dst.capacity() - dst.len() < needed {
            let growth = dst.len().max(needed).min(left);
            dst.reserve_exact(growth);
        }
    }

    struct Ring {
        start: usize,
        cap: usize,
        next: usize,
    }
    impl Ring {
        fn new(start: usize, cap: i64) -> Self {
            Self {
                start,
                cap: cap as usize,
                next: 0,
            }
        }
        fn append(&mut self, dst: &mut Vec<u8>, bytes: &[u8], tail: bool) {
            if self.cap == 0 {
                return;
            }
            let left = self.cap - (dst.len() - self.start);
            let n = bytes.len().min(left);
            reserve_bounded(dst, n, left);
            dst.extend_from_slice(&bytes[..n]);
            if !tail || n == bytes.len() {
                return;
            }
            let ring = &mut dst[self.start..];
            let rest = &bytes[n..];
            if rest.len() >= self.cap {
                ring.copy_from_slice(&rest[rest.len() - self.cap..]);
                self.next = 0;
            } else {
                let k = rest.len().min(self.cap - self.next);
                ring[self.next..self.next + k].copy_from_slice(&rest[..k]);
                ring[..rest.len() - k].copy_from_slice(&rest[k..]);
                self.next = (self.next + rest.len()) % self.cap;
            }
        }
        fn finish(&self, dst: &mut [u8]) {
            if self.next != 0 {
                dst[self.start..].rotate_left(self.next);
            }
        }
    }
    impl CaptureSink for Sink<'_> {
        #[cfg(unix)]
        fn direct(&mut self) -> Option<(&mut Vec<u8>, &mut usize, &mut i64)> {
            if self.out_left == 0 && self.out_tail.is_some() {
                return None;
            }
            if self.out_tail.is_some() && self.out.capacity() == self.out.len() {
                reserve_bounded(self.out, self.out_left.min(16384), self.out_left);
            }
            Some((self.out, &mut self.out_left, &mut self.status.out_total))
        }
        fn accept(&mut self, i: usize, bytes: &[u8]) -> Result<(), i64> {
            if i == 0 {
                // Both readers fill the head directly before switching to scratch.
                if bytes.is_empty() {
                    return Ok(());
                }
                let Some(ring) = &mut self.out_tail else {
                    self.status.overflow = true;
                    return Err(7);
                };
                self.status.out_total = self.status.out_total.saturating_add(bytes.len() as i64);
                ring.append(self.out, bytes, true);
            } else {
                self.status.err_total = self.status.err_total.saturating_add(bytes.len() as i64);
                self.stderr.append(self.err, bytes, self.err_tail);
            }
            Ok(())
        }
    }
    pub(super) fn pruv_proc_exec(
        program: &str,
        args: &[&[u8]],
        cwd: &str,
        names: &pruv_ProcessArgs,
        values: &pruv_ProcessArgs,
        inherit_env: bool,
        stdin: &[&[u8]],
        stdin_sep: i64,
        out: &mut ::std::vec::Vec<u8>,
        out_cap: i64,
        err: &mut ::std::vec::Vec<u8>,
        err_cap: i64,
        err_tail: bool,
        timeout_ms: i64,
        grace_ms: i64,
        kill_after_ms: i64,
        flag: &::pruv_fs::Cancel,
        _raw_args: bool,
        out_tail: Option<i64>,
    ) -> ExecStatus {
        let status = ExecStatus {
            spawned: false,
            error: 0,
            exited: false,
            code: 0,
            timed_out: false,
            cancelled: ::pruv_fs::cancelled(flag),
            overflow: false,
            out_len: 0,
            err_total: 0,
            out_total: 0,
        };
        if status.cancelled {
            return status;
        }
        let mut sink = Sink {
            status,
            out_start: out.len(),
            out_tail: out_tail
                .map(|cap| Ring::new(out.len().saturating_add(out_cap as usize), cap)),
            out,
            stderr: Ring::new(err.len(), err_cap),
            err,
            out_left: out_cap as usize,
            err_tail,
        };
        let result = (|| -> Result<(), i64> {
            let max = 1i64 << 40;
            if !(1..=max).contains(&timeout_ms)
                || !(0..=max).contains(&grace_ms)
                || !(0..=max).contains(&kill_after_ms)
                || !(-1..=255).contains(&stdin_sep)
                || !(0..=max - sink.out.len() as i64).contains(&out_cap)
                || !(0..=max - sink.out.len() as i64 - out_cap).contains(&out_tail.unwrap_or(0))
                || !(0..=max - sink.err.len() as i64).contains(&err_cap)
            {
                return Err(1);
            }
            let (cmd, how) = command(program, args, _raw_args, cwd, names, values, inherit_env)?;
            run(
                cmd,
                how,
                stdin,
                stdin_sep,
                timeout_ms,
                grace_ms,
                kill_after_ms,
                flag,
                &mut sink,
            )
        })();
        if let Err(code) = result {
            if code != 7 {
                sink.status.error = code;
            }
        }
        sink.stderr.finish(sink.err);
        sink.status.out_len = (sink.out.len() - sink.out_start) as i64;
        if let Some(ring) = &sink.out_tail {
            ring.finish(sink.out);
            sink.status.overflow = sink.status.out_total > sink.status.out_len;
            sink.status.cancelled |= ::pruv_fs::cancelled(flag);
        }
        sink.status
    }
    #[cfg(unix)]
    fn finish_group(
        child: &mut pruv_tree::Child,
        tree: &pruv_tree::Tree,
        observed: bool,
        outcome: Result<(), i64>,
        status: &mut ExecStatus,
    ) {
        // Only bounded capture ignores a failed group KILL after observed exit.
        let killed = kill_group(child, tree, observed) || observed;
        if !killed {
            status.error = 6;
        } else if let Err(code) = outcome {
            if code != 7 {
                status.error = code;
            }
        }
    }
    #[cfg(unix)]
    fn run(
        cmd: ::std::process::Command,
        mut how: PruvProcStart,
        stdin: &[&[u8]],
        stdin_sep: i64,
        timeout_ms: i64,
        grace_ms: i64,
        kill_after_ms: i64,
        flag: &::pruv_fs::Cancel,
        sink: &mut Sink<'_>,
    ) -> Result<(), i64> {
        use self::polling::{fcntl, peek, wait, Fd};
        use ::std::io::{IoSlice, Write};
        use ::std::os::fd::{AsRawFd, OwnedFd};
        let wake = ::pruv_fs::cancel_wake_fd(flag).map_err(|_| 3i64)?;
        how.pipes = [!stdin.is_empty(), true, true];
        if ::pruv_fs::cancelled(flag) {
            sink.status.cancelled = true;
            return Ok(());
        }
        pruv_proc_sigpipe();
        let (mut child, tree) = pruv_tree::spawn(&cmd, &how).map_err(|_| 2i64)?;
        sink.status.spawned = true;
        let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64);
        let mut watcher = ExitWatch::default();
        let mut observed = false;
        let outcome = (|| -> Result<(), i64> {
            observed = watcher.start(child.id())?;
            let mut pipes = [
                child.stdout.take().map(OwnedFd::from),
                child.stderr.take().map(OwnedFd::from),
            ];
            let mut input = child.stdin.take();
            if let Some(w) = &input {
                let fd = w.as_raw_fd();
                let flags = unsafe { fcntl(fd, 3) };
                let nonblock = if cfg!(target_os = "macos") { 4 } else { 2048 };
                if flags < 0 || unsafe { fcntl(fd, 4, flags | nonblock) } < 0 {
                    return Err(4);
                }
            }
            let mut end = deadline;
            let mut pos = 0;
            let mut offset = 0;
            let sep = [stdin_sep as u8];
            let mut grace = false;
            let mut terminating = false;
            loop {
                if observed && !grace && !terminating {
                    input = None;
                    grace = true;
                    if grace_ms != 0 {
                        end = deadline.min(Instant::now() + Duration::from_millis(grace_ms as u64));
                    } else if sink.out_tail.is_some() {
                        // A tail capture kills the group before its reap anyway.
                        let _ = pruv_tree::signal(child.id() as i64, true, true);
                    }
                }
                if observed && pipes.iter().all(Option::is_none) {
                    return Ok(());
                }
                let mut fds = [Fd {
                    fd: -1,
                    events: 1,
                    revents: 0,
                }; 5];
                for i in 0..2 {
                    if let Some(f) = &pipes[i] {
                        fds[i].fd = f.as_raw_fd();
                    }
                }
                if !observed {
                    fds[2].fd = watcher.fd.as_ref().ok_or(5i64)?.as_raw_fd();
                }
                if !terminating {
                    fds[3].fd = wake;
                }
                if let Some(w) = &input {
                    fds[4].fd = w.as_raw_fd();
                    fds[4].events = 4;
                }
                // Zero grace waits for no writer: it ends once the pipes hold nothing.
                let drain = grace && grace_ms == 0 && !terminating;
                let ready = if drain {
                    peek(&mut fds)?
                } else {
                    wait(&mut fds, end)?
                };
                let cancelled = fds[3].revents != 0;
                if drain && !ready {
                    return Ok(());
                }
                if cancelled || !ready || Instant::now() >= end {
                    if terminating || (!cancelled && end < deadline) {
                        return Ok(());
                    }
                    sink.status.cancelled = cancelled;
                    sink.status.timed_out = !cancelled;
                    if sink.out_tail.is_none() {
                        return Err(7);
                    }
                    terminating = true;
                    end = Instant::now() + Duration::from_millis(kill_after_ms as u64);
                    // An exited leader can reject the signal while its output is still unread.
                    let _ = pruv_tree::signal(child.id() as i64, true, false);
                    continue;
                }
                if fds[2].revents != 0 {
                    if fds[2].revents & 1 == 0 {
                        return Err(5);
                    }
                    observed = true;
                    continue;
                }
                for i in 0..2 {
                    if fds[i].revents == 0 {
                        continue;
                    }
                    if capture_chunk::<16384>(fds[i].fd, i, sink)? == 0 {
                        pipes[i] = None;
                    }
                }
                if fds[4].revents != 0 {
                    let mut slices = [IoSlice::new(&[]); 64];
                    let mut count = 0;
                    for (index, &part) in stdin[pos..].iter().enumerate() {
                        let data = &part[if index == 0 {
                            offset.min(part.len())
                        } else {
                            0
                        }..];
                        if !data.is_empty() {
                            slices[count] = IoSlice::new(data);
                            count += 1;
                        }
                        if stdin_sep >= 0 {
                            slices[count] = IoSlice::new(&sep);
                            count += 1;
                        }
                        if count >= 63 {
                            break;
                        }
                    }
                    if count == 0 {
                        input = None;
                        continue;
                    }
                    match input.as_mut().unwrap().write_vectored(&slices[..count]) {
                        Ok(0) => return Err(4),
                        Ok(mut n) => {
                            while pos < stdin.len() {
                                let len = stdin[pos].len() + usize::from(stdin_sep >= 0) - offset;
                                if n < len {
                                    offset += n;
                                    break;
                                }
                                n -= len;
                                pos += 1;
                                offset = 0;
                            }
                            if pos == stdin.len() {
                                input = None;
                            }
                        }
                        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => input = None,
                        Err(e)
                            if matches!(
                                e.kind(),
                                io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                            ) =>
                        {
                            ()
                        }
                        Err(_) => return Err(4),
                    }
                }
            }
        })();
        if sink.out_tail.is_some() {
            finish_group(&mut child, &tree, observed, outcome, &mut sink.status);
        } else if let Err(code) = outcome {
            let sent = pruv_tree::signal(child.id() as i64, true, false) == Some(true);
            if sent && !observed {
                if let Some(fd) = &watcher.fd {
                    let mut fds = [Fd {
                        fd: fd.as_raw_fd(),
                        events: 1,
                        revents: 0,
                    }];
                    observed = wait(
                        &mut fds,
                        Instant::now() + Duration::from_millis(kill_after_ms as u64),
                    )
                    .unwrap_or(false)
                        && fds[0].revents & 1 != 0;
                }
            }
            let killed = observed || tree.kill(&mut child).is_ok();
            if !observed {
                let _ = child.kill();
            }
            if !killed {
                sink.status.error = 6;
            } else if code != 7 {
                sink.status.error = code;
            }
        }
        let status = child.wait();
        watcher.join();
        let status = status.map_err(|_| 5i64)?;
        sink.status.exited = true;
        sink.status.code = pruv_proc_status(status);
        Ok(())
    }
    #[cfg(windows)]
    fn run(
        cmd: ::std::process::Command,
        mut how: PruvProcStart,
        stdin: &[&[u8]],
        stdin_sep: i64,
        timeout_ms: i64,
        grace_ms: i64,
        _kill_after_ms: i64,
        flag: &::pruv_fs::Cancel,
        sink: &mut Sink<'_>,
    ) -> Result<(), i64> {
        use ::std::{
            cell::UnsafeCell,
            os::windows::io::AsRawHandle,
            process::ExitStatus,
            ptr::null_mut,
            time::Duration,
        };

        const CHUNK: usize = 16 * 1024;
        const STDIN: usize = 2;
        const CANCEL: usize = 3;
        const LEADER: usize = 4;
        use overlapped::{Overlapped, Pipe};
        struct Run<'a> {
            child: pruv_tree::Child,
            tree: Option<pruv_tree::Tree>,
            pipes: [Option<Pipe<'a>>; 3],
            exit: Option<ExitStatus>,
        }

        impl Run<'_> {
            fn close(&mut self, abort: bool) -> Result<(), i64> {
                let mut tree = self.tree.take();
                let kill_failed =
                    abort && tree.as_ref().is_some_and(|job| job.terminate().is_err());
                if abort {
                    drop(tree.take());
                }
                self.pipes = [None, None, None];
                drop(self.child.stdin.take());
                drop(self.child.stdout.take());
                drop(self.child.stderr.take());
                drop(tree);

                let reap = if self.exit.is_none() {
                    self.child
                        .wait()
                        .map(|status| self.exit = Some(status))
                        .map_err(|_| 5i64)
                } else {
                    Ok(())
                };
                if kill_failed {
                    Err(6)
                } else {
                    reap
                }
            }
        }

        impl Drop for Run<'_> {
            fn drop(&mut self) {
                if self.tree.is_some() {
                    let _ = self.close(true);
                }
            }
        }

        let wake = ::pruv_fs::cancel_wake_handle(flag).map_err(|_| 3i64)?;
        let sep = [stdin_sep as u8];
        let separator: &[u8] = if stdin_sep == -1 { &[] } else { &sep };
        let mut input = stdin
            .iter()
            .copied()
            .flat_map(|piece| [piece, separator])
            .filter(|piece| !piece.is_empty());
        let mut rest: &[u8] = &[];

        // Drop Run before freeing any buffer with outstanding overlapped I/O.
        let ops = [(); 3].map(|_| UnsafeCell::new(Overlapped::default()));
        let scratch = UnsafeCell::new([0u8; CHUNK]);
        let extra = UnsafeCell::new([0u8; CHUNK]);
        how.pipes = [!stdin.is_empty(), true, true];
        if ::pruv_fs::cancelled(flag) {
            sink.status.cancelled = true;
            return Ok(());
        }
        let (child, tree) = pruv_tree::spawn(&cmd, &how).map_err(|_| 2i64)?;
        let mut run = Run {
            child,
            tree: Some(tree),
            pipes: [None, None, None],
            exit: None,
        };
        sink.status.spawned = true;
        let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64);

        let mut outcome = (|| -> Result<(), i64> {
            run.pipes[0] = Some(Pipe::new(
                run.child.stdout.take().ok_or(3i64)?.into(),
                false,
                &ops[0],
            )?);
            run.pipes[1] = Some(Pipe::new(
                run.child.stderr.take().ok_or(3i64)?.into(),
                false,
                &ops[1],
            )?);
            if let Some(handle) = run.child.stdin.take() {
                run.pipes[STDIN] = Some(Pipe::new(handle.into(), true, &ops[STDIN])?);
            } else if !stdin.is_empty() {
                return Err(4);
            }

            let mut grace_end: Option<Instant> = None;
            let mut next_pipe = 0;
            loop {
                if ::pruv_fs::cancelled(flag) {
                    sink.status.cancelled = true;
                    return Ok(());
                }
                let now = Instant::now();
                if now >= deadline {
                    sink.status.timed_out = true;
                    return Ok(());
                }
                if grace_end.is_some_and(|end| now >= end)
                    || (run.exit.is_some() && run.pipes[..2].iter().all(Option::is_none))
                {
                    return Ok(());
                }

                for i in 0..2 {
                    if let Some(pipe) = run.pipes[i].as_mut() {
                        if pipe.active {
                            continue;
                        }
                        let (ptr, size) = if i == 1 {
                            (scratch.get().cast(), CHUNK)
                        } else if sink.out_left == 0 {
                            (
                                extra.get().cast(),
                                if sink.out_tail.is_some() { CHUNK } else { 1 },
                            )
                        } else {
                            if sink.out.capacity() == sink.out.len() {
                                reserve_bounded(sink.out, sink.out_left.min(CHUNK), sink.out_left);
                            }
                            let spare = sink.out.spare_capacity_mut();
                            (
                                spare.as_mut_ptr().cast::<u8>(),
                                spare.len().min(sink.out_left).min(CHUNK),
                            )
                        };
                        if !unsafe { pipe.post(ptr, size)? } {
                            drop(run.pipes[i].take());
                        }
                    }
                }
                if let Some(pipe) = run.pipes[STDIN].as_mut() {
                    if !pipe.active {
                        if rest.is_empty() {
                            rest = input.next().unwrap_or(&[]);
                        }
                        if rest.is_empty()
                            || !unsafe {
                                pipe.post(rest.as_ptr().cast_mut(), rest.len().min(CHUNK))?
                            }
                        {
                            drop(run.pipes[STDIN].take());
                        }
                    }
                }
                if run.exit.is_some() && run.pipes[..2].iter().all(Option::is_none) {
                    return Ok(());
                }

                let mut handles = [null_mut(); 5];
                let mut tokens = [CANCEL; 5];
                handles[0] = wake;
                let mut count = 1;
                if run.exit.is_none() {
                    handles[count] = run.child.as_raw_handle();
                    tokens[count] = LEADER;
                    count += 1;
                }
                for offset in 0..3 {
                    let i = (next_pipe + offset) % 3;
                    if let Some(pipe) = run.pipes[i].as_ref().filter(|p| p.active) {
                        handles[count] = pipe.event.as_raw_handle();
                        tokens[count] = i;
                        count += 1;
                    }
                }

                let limit = grace_end.map_or(deadline, |end| end.min(deadline));
                let token = match wait_handles(&handles[..count], limit, 5) {
                    Ok(index) => tokens[index],
                    Err(7) => continue,
                    Err(code) => return Err(code),
                };
                if token == CANCEL {
                    sink.status.cancelled = true;
                    return Ok(());
                }
                if Instant::now() >= limit {
                    continue;
                }
                if token == LEADER {
                    run.exit = Some(run.child.wait().map_err(|_| 5i64)?);
                    drop(run.pipes[STDIN].take());
                    if grace_ms == 0 {
                        // The tree ends with the leader, so the pipes reach EOF on their own.
                        if let Some(tree) = &run.tree {
                            tree.terminate().map_err(|_| 6i64)?;
                        }
                        continue;
                    }
                    let now = Instant::now();
                    grace_end = Some(
                        now + Duration::from_millis(grace_ms as u64)
                            .min(deadline.saturating_duration_since(now)),
                    );
                    continue;
                }

                next_pipe = (token + 1) % 3;
                let pipe = run.pipes[token].as_mut().ok_or(5i64)?;
                match pipe.complete()? {
                    None => drop(run.pipes[token].take()),
                    Some(n) if token == STDIN => {
                        if n == 0 || n > rest.len().min(CHUNK) {
                            return Err(4);
                        }
                        rest = &rest[n..];
                    }
                    Some(n) if n != 0 => {
                        if token == 0 {
                            if sink.out_left == 0 {
                                sink.accept(0, unsafe { &(&*extra.get())[..n] })?;
                                continue;
                            }
                            // The completion owns n newly initialized bytes in spare capacity.
                            unsafe {
                                sink.out.set_len(sink.out.len() + n);
                            }
                            sink.out_left -= n;
                            sink.status.out_total += n as i64;
                        } else {
                            sink.accept(token, unsafe { &(&*scratch.get())[..n] })?;
                        }
                    }
                    Some(_) => {}
                }
            }
        })();

        if outcome == Err(7) {
            sink.status.overflow = true;
            outcome = Ok(());
        }
        let abort = outcome.is_err()
            || sink.status.cancelled
            || sink.status.timed_out
            || sink.status.overflow;
        let cleanup = run.close(abort);
        if let Some(exit) = run.exit {
            sink.status.exited = true;
            sink.status.code = pruv_proc_status(exit);
        }
        cleanup.and(outcome)
    }
