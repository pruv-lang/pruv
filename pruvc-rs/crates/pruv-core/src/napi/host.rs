    use super::*;
    use napi::{sys::*, Task};
    use std::{
        cell::Cell,
        ffi::c_void,
        future::Future,
        mem::MaybeUninit,
        pin::Pin,
        ptr::null_mut,
        rc::Rc,
        task::{Context, Poll, Waker},
        time::Instant,
    };
    type H = *mut c_void;
    type Callback = unsafe extern "C" fn(H);
    #[derive(Clone, Copy)]
    pub(super) struct Host {
        env: napi_env,
        event: *mut uv_loop_s,
        init: unsafe extern "C" fn(*mut uv_loop_s, H, i32) -> i32,
        start: unsafe extern "C" fn(H, i32, unsafe extern "C" fn(H, i32, i32)) -> i32,
        stop: unsafe extern "C" fn(H) -> i32,
        timer: unsafe extern "C" fn(*mut uv_loop_s, H) -> i32,
        disarm: unsafe extern "C" fn(H) -> i32,
        update: unsafe extern "C" fn(*mut uv_loop_s),
        arm: unsafe extern "C" fn(H, Callback, u64, u64) -> i32,
        close: unsafe extern "C" fn(H, Callback),
    }
    thread_local! { static HOST: Cell<Option<Host>> = const { Cell::new(None) }; }
    pub(super) fn host(env: napi_env) -> Option<Host> {
        HOST.get().filter(|h| h.env == env)
    }
    unsafe extern "C" fn clear(data: H) {
        if host(data.cast()).is_some() {
            HOST.set(None);
        }
    }
    use output_alarm::{resolve, Storage};
    fn load(env: napi_env) -> Option<Host> {
        let uv = output_alarm::load(true)?;
        let mut event = null_mut();
        if unsafe { napi_get_uv_event_loop(env, &mut event) } != Status::napi_ok || event.is_null()
        {
            return None;
        }
        Some(Host {
            env,
            event,
            init: resolve!(c"uv_poll_init"),
            start: resolve!(c"uv_poll_start"),
            stop: resolve!(c"uv_poll_stop"),
            timer: uv.init,
            disarm: resolve!(c"uv_timer_stop"),
            update: uv.update_time,
            arm: uv.start,
            close: uv.close,
        })
    }

    pub(super) fn open(env: napi_env) {
        let Some(h) = load(env) else {
            return;
        };
        unsafe {
            #[cfg(target_os = "linux")]
            {
                unsafe extern "C" {
                    fn syscall(n: i64, ...) -> i64;
                }
                use std::os::fd::{FromRawFd, OwnedFd};
                let fd = syscall(434, std::process::id(), 0u32) as i32;
                if fd < 0 {
                    return;
                }
                drop(OwnedFd::from_raw_fd(fd));
            }
            if napi_add_env_cleanup_hook(env, Some(clear), env.cast()) == Status::napi_ok {
                HOST.set(Some(h));
            }
        }
    }

