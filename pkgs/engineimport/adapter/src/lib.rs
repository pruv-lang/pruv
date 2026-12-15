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
