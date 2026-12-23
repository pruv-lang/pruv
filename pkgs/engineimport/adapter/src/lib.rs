/// Representation conversion only: invalid UTF-8 returns an empty String.
pub fn utf8_to_string(data: &[u8]) -> String {
    std::str::from_utf8(data).map(str::to_owned).unwrap_or_default()
}

// A parser invocation never outlives its synchronous host call. Different
// executor threads (and nested calls) must not share a cancellation source.
thread_local! {
    static POLL: std::cell::Cell<Option<fn() -> bool>> = const { std::cell::Cell::new(None) };
}

pub fn with_cancel<T>(poll: fn() -> bool, run: impl FnOnce() -> T) -> T {
    struct Restore(Option<fn() -> bool>);
    impl Drop for Restore {
        fn drop(&mut self) { POLL.set(self.0); }
    }
    let _restore = Restore(POLL.replace(Some(poll)));
    run()
}

pub fn interrupted() -> bool {
    POLL.get().is_some_and(|poll| poll())
}

/// The first invalid UTF-8 offset in `input[start..end]`, or -1. Hosts that link simdutf8 set the
/// `pruv_simdutf8` cfg; the result is the same as std `from_utf8`.
pub fn utf8_error_at(input: &[u8], start: i64, end: i64) -> i64 {
    let span = &input[start as usize..end as usize];
    #[cfg(pruv_simdutf8)]
    let checked = simdutf8::compat::from_utf8(span).map_err(|error| error.valid_up_to());
    #[cfg(not(pruv_simdutf8))]
    let checked = std::str::from_utf8(span).map_err(|error| error.valid_up_to());
    match checked {
        Ok(_) => -1,
        Err(valid) => start + valid as i64,
    }
}
