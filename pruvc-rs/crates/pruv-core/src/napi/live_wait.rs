    // The oldest libuv the loop executors run on (1.48).
    pub(super) const UV_FLOOR: u32 = 0x013000;

    // What a parked read and its loop executor share. `Interests` is what the
    // read waits for, `PAUSE` a wait for one later turn of the loop.
    #[derive(Default)]
    pub(crate) struct LiveWait {
        next: Cell<Option<Interests>>,
        failed: Cell<bool>,
        reads: Cell<u8>,
        // The turn taken inside the call that started the read.
        inline: Cell<bool>,
    }

    impl LiveWait {
        #[cfg(unix)]
        pub(crate) fn inline(&self) -> bool {
            self.inline.get()
        }

        pub(crate) async fn turn(&self) -> bool {
            if self.reads.get() == 32 && !self.pause().await {
                return false;
            }
            self.reads.set(self.reads.get() + 1);
            true
        }

        pub(crate) async fn pause(&self) -> bool {
            self.wait_live(PAUSE).await
        }

        pub(crate) async fn wait_live(&self, on: Interests) -> bool {
            let mut first = true;
            let mut on = Some(on);
            std::future::poll_fn(|_| {
                if first {
                    first = false;
                    self.next.set(on.take());
                    Poll::Pending
                } else {
                    Poll::Ready(!self.failed.get())
                }
            }).await
        }
    }

    type LiveResult = napi::Result<Box<dyn std::any::Any + Send>>;
    type LiveOp = Pin<Box<dyn Future<Output = LiveResult>>>;
    type Finish = Box<dyn FnOnce(Option<LiveResult>)>;
