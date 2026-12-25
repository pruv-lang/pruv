// The executor cancels active waits before draining its workers at teardown.
// Retain the JS-side owner until completion, including failed and skipped calls.
pub(super) fn live<H, T, J, F>(
    env: Env,
    entry: &'static str,
    flag: Arc<::pruv_fs::Cancel>,
    discard: fn(&mut H),
    signal: Option<Object<'_>>,
    hold: H,
    run: F,
    deliver: fn(&Env, T, &mut H) -> napi::Result<J>,
) -> napi::Result<PromiseRaw<'static, J>>
where
    H: Send + 'static,
    T: Send + 'static,
    J: ToNapiValue + 'static,
    F: FnOnce(&mut H) -> napi::Result<T> + Send + 'static,
{
    let owner = Arc::new(::std::sync::Mutex::new(hold));
    let worker = owner.clone();
    exec::submit(
        env,
        Some(exec::Key::Int(entry, 0)),
        signal,
        (owner, deliver, discard),
        exec::Teardown {
            cancel: Some(Box::new(move || flag.cancel())),
            discard: |(owner, _, discard)| {
                discard(&mut owner.lock().unwrap_or_else(|e| e.into_inner()));
            },
        },
        move || run(&mut worker.lock().unwrap()),
        |env, value, (owner, deliver, _)| deliver(env, value, &mut owner.lock().unwrap()),
    )
}
