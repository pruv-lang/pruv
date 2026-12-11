pub struct Pending {
    pub generation: u32,
    pub bytes: usize,
    pub ts: f64,
    pub at: f64,
}

pub struct State {
    pub pending: Vec<Pending>,
    pub held_acked: usize,
}

#[derive(Debug)]
pub enum Message {
    Ack {
        generation: u32,
        bytes: usize,
        frame: bool,
        ts: f64,
        drawn: bool,
    },
}

pub trait MessagePort {
    type Error;

    fn post_message(&mut self, message: Message) -> Result<(), Self::Error>;
}

fn send<P: MessagePort>(port: &mut Option<P>, message: Message) {
    if let Some(port) = port {
        let _ = port.post_message(message);
    }
}

/// Attempt every queued frame acknowledgement in order, then discard the queue
/// and reset the held count, including when the port is absent or returns errors.
pub fn release_pending<P: MessagePort>(state: &mut State, port: &mut Option<P>) {
    for entry in &state.pending {
        send(port, Message::Ack {
            generation: entry.generation,
            bytes: entry.bytes,
            frame: true,
            ts: entry.ts,
            drawn: false,
        });
    }
    state.pending = Vec::new();
    state.held_acked = 0;
}
