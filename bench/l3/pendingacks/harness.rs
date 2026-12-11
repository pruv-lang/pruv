mod hand;
use hand::{Message, MessagePort, Pending, State, release_pending};
use std::io::{self, BufRead};

struct RecordingPort {
    failures: Vec<bool>,
    attempts: Vec<String>,
}

impl MessagePort for RecordingPort {
    type Error = ();

    fn post_message(&mut self, message: Message) -> Result<(), ()> {
        let Message::Ack { generation, bytes, frame, ts, drawn } = message;
        let failed = self.failures.get(self.attempts.len()).copied().unwrap_or(false);
        self.attempts.push(format!("ack,{generation},{bytes},{},{ts},{},{}",
                                   u8::from(frame), u8::from(drawn), u8::from(!failed)));
        if failed { Err(()) } else { Ok(()) }
    }
}

fn main() {
    for row in io::stdin().lock().lines() {
        let row = row.unwrap();
        let mut fields = row.split_whitespace();
        let mut state = State {
            pending: Vec::new(),
            held_acked: fields.next().unwrap().parse().unwrap(),
        };
        let has_port = fields.next().unwrap() == "1";
        let count: usize = fields.next().unwrap().parse().unwrap();
        let mut failures = Vec::new();
        for _ in 0..count {
            state.pending.push(Pending {
                generation: fields.next().unwrap().parse().unwrap(),
                bytes: fields.next().unwrap().parse().unwrap(),
                ts: fields.next().unwrap().parse().unwrap(),
                at: fields.next().unwrap().parse().unwrap(),
            });
            failures.push(fields.next().unwrap() == "1");
        }
        assert!(fields.next().is_none());
        assert!(state.pending.iter().all(|entry| entry.at.is_finite()));
        let mut port = has_port.then_some(RecordingPort { failures, attempts: Vec::new() });
        let mut results = Vec::new();
        for _ in 0..2 {
            release_pending(&mut state, &mut port);
            let attempts = port.as_ref().map_or(0, |port| port.attempts.len());
            results.push(format!("{},{},{}", state.pending.len(), state.held_acked, attempts));
        }
        let attempts = port.map_or_else(String::new, |port| port.attempts.join(";"));
        println!("{}|{}|{attempts}", results[0], results[1]);
    }
}
