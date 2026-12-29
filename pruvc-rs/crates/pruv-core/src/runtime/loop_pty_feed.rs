    // an overlapped write end, as std's own child stdin is, whose bytes a thread carries into `to`, a pipe that
    // cannot be written with a deadline. Dropping the end ends the thread
    pub fn feed(mut to: ::std::fs::File) -> io::Result<::std::os::windows::io::OwnedHandle> {
        use ::std::os::windows::io::{FromRawHandle, OwnedHandle};
        if !super::pruv_ev_pin() { return Err(io::Error::last_os_error()); }
        static NEXT: ::std::sync::atomic::AtomicUsize = ::std::sync::atomic::AtomicUsize::new(0);
        let name = wide(&format!(r"\\.\pipe\pruv-feed-{}-{}", ::std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)))?;
        let near = instance(&name, 0, true)?;
        // GENERIC_READ, OPEN_EXISTING, SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION
        let h = unsafe { CreateFileW(name.as_ptr(), 0x8000_0000, 0, ::std::ptr::null_mut(), 3, 0x0011_0000, ::std::ptr::null_mut()) };
        if h as isize == -1 { return Err(io::Error::last_os_error()); }
        let mut far = unsafe { ::std::fs::File::from_raw_handle(h as _) };
        ::std::thread::Builder::new().spawn(move || { let _ = io::copy(&mut far, &mut to); })?;
        let near = ::std::mem::ManuallyDrop::new(near);
        Ok(unsafe { OwnedHandle::from_raw_handle(near.get() as _) })
    }
