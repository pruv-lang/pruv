// Scripted credential boundary shared by both compiled backends and hand Rust.
use std::cell::RefCell;

#[derive(Clone, Copy)]
pub enum Reply { Handle, Absent, Error, ThrownValue }

pub struct Trace {
    pub reply: Reply,
    pub calls: Vec<(String, Option<String>)>,
}

thread_local! {
    static TRACE: RefCell<Trace> = const { RefCell::new(Trace { reply: Reply::Handle, calls: Vec::new() }) };
}

pub fn begin(reply: Reply) {
    TRACE.with(|slot| *slot.borrow_mut() = Trace { reply, calls: Vec::new() });
}

pub fn lookup_account_ref(id: &str, turn: &str, pinned: bool) -> bool {
    TRACE.with(|slot| {
        let mut trace = slot.borrow_mut();
        trace.calls.push((id.to_owned(), pinned.then(|| turn.to_owned())));
        matches!(trace.reply, Reply::Handle | Reply::Absent)
    })
}

pub fn finish() -> Trace {
    TRACE.with(|slot| slot.replace(Trace { reply: Reply::Handle, calls: Vec::new() }))
}
