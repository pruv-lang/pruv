// Overlapped pipe reads of the Windows process runtimes (exec capture and LiveProcess).
pub(super) const WINDOWS_PIPE: &str = r#"
        const IO_INCOMPLETE: i32 = 996;
        const IO_PENDING: i32 = 997;

        #[repr(C)]
        #[derive(Default)]
        pub(crate) struct Overlapped {
            internal: usize,
            high: usize,
            offset: [u32; 2],
            pub(crate) event: RawHandle,
        }

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn CreateEventW(attr: RawHandle, manual: i32, initial: i32, name: *const u16) -> RawHandle;
            fn ReadFile(h: RawHandle, buf: *mut u8, n: u32, done: *mut u32, op: *mut Overlapped) -> i32;
            fn WriteFile(h: RawHandle, buf: *const u8, n: u32, done: *mut u32, op: *mut Overlapped) -> i32;
            fn CancelIoEx(h: RawHandle, op: *mut Overlapped) -> i32;
            fn GetOverlappedResult(h: RawHandle, op: *mut Overlapped, done: *mut u32, wait: i32) -> i32;
        }

        pub(crate) fn pipe_closed(code: Option<i32>) -> bool {
            matches!(code, Some(109 | 232 | 233))
        }

        pub(crate) struct Pipe<'a, H: AsRawHandle = OwnedHandle> {
            pub(crate) handle: H,
            pub(crate) event: H,
            pub(crate) op: &'a UnsafeCell<Overlapped>,
            pub(crate) active: bool,
            pub(crate) write: bool,
        }

        pub(crate) fn pipe_event() -> Option<OwnedHandle> {
            let raw = unsafe { CreateEventW(null_mut(), 1, 0, null()) };
            if raw.is_null() { None } else { Some(unsafe { OwnedHandle::from_raw_handle(raw) }) }
        }

        impl<'a> Pipe<'a> {
            pub(crate) fn new(handle: OwnedHandle, write: bool, op: &'a UnsafeCell<Overlapped>) -> Result<Self, i64> {
                Ok(Self {
                    handle,
                    event: pipe_event().ok_or(if write { 4i64 } else { 3 })?,
                    op,
                    active: false,
                    write,
                })
            }
        }

        impl<H: AsRawHandle> Pipe<'_, H> {
            fn operation(event: RawHandle) -> Overlapped {
                Overlapped {
                    internal: 0,
                    high: 0,
                    offset: [0; 2],
                    event,
                }
            }

            fn error(&self) -> i64 {
                if self.write {
                    4
                } else {
                    3
                }
            }

            pub(crate) unsafe fn post(&mut self, buf: *mut u8, len: usize) -> Result<bool, i64> {
                debug_assert!(!self.active && (1..=u32::MAX as usize).contains(&len));
                let op = self.op.get();
                let handle = self.handle.as_raw_handle();
                let ok = unsafe {
                    op.write(Self::operation(self.event.as_raw_handle()));
                    if self.write {
                        WriteFile(handle, buf.cast_const(), len as u32, null_mut(), op)
                    } else {
                        ReadFile(handle, buf, len as u32, null_mut(), op)
                    }
                };
                if ok == 0 {
                    let code = io::Error::last_os_error().raw_os_error();
                    if code != Some(IO_PENDING) {
                        return if pipe_closed(code) {
                            Ok(false)
                        } else {
                            Err(self.error())
                        };
                    }
                }
                self.active = true;
                Ok(true)
            }

            pub(crate) fn complete(&mut self) -> Result<Option<usize>, i64> {
                self.outcome(0)
            }

            // The transfer may finish before it is cancelled. Its bytes are then returned.
            pub(crate) fn cancel(&mut self) -> Result<Option<usize>, i64> {
                unsafe { CancelIoEx(self.handle.as_raw_handle(), self.op.get()) };
                self.outcome(1)
            }

            fn outcome(&mut self, wait: i32) -> Result<Option<usize>, i64> {
                let mut n = 0;
                let ok = unsafe {
                    GetOverlappedResult(self.handle.as_raw_handle(), self.op.get(), &mut n, wait)
                };
                if ok != 0 {
                    self.active = false;
                    return Ok(Some(n as usize));
                }
                let code = io::Error::last_os_error().raw_os_error();
                self.active = matches!(code, Some(IO_INCOMPLETE | IO_PENDING));
                if pipe_closed(code) {
                    Ok(None)
                } else {
                    Err(self.error())
                }
            }
        }

        impl<H: AsRawHandle> Drop for Pipe<'_, H> {
            fn drop(&mut self) {
                if self.active {
                    let _ = self.cancel();
                }
            }
        }

"#;
