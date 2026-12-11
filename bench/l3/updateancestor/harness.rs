use std::cell::Cell;
use std::io::{self, BufRead, Write};

use hand::{classify, Observation, Pid, ProcessObservations, Request, Verdict};

fn read_pid(fields: &mut std::str::SplitWhitespace<'_>) -> Pid {
    fields.next().unwrap().parse().unwrap()
}

fn main() -> io::Result<()> {
    let stdin = io::stdin().lock();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in stdin.lines() {
        let line = line?;
        let mut fields = line.split_whitespace();
        let candidate = read_pid(&mut fields);
        let app = read_pid(&mut fields);
        let count: usize = fields.next().unwrap().parse().unwrap();
        let script: Vec<_> = (0..count)
            .map(|_| {
                let kind = fields.next().unwrap();
                let pid = read_pid(&mut fields);
                let reply = fields.next().unwrap();
                match (kind, reply) {
                    ("P", "-") => Observation::Parent(pid, None),
                    ("P", value) => Observation::Parent(pid, Some(value.parse().unwrap())),
                    ("E", "0") => Observation::Exists(pid, false),
                    ("E", "1") => Observation::Exists(pid, true),
                    _ => panic!("invalid observation"),
                }
            })
            .collect();
        assert!(fields.next().is_none(), "unconsumed fixture fields");
        // One initial read plus up to 65 reads for the +1 limit mutant.
        let trace: [Cell<Option<Request>>; 66] = std::array::from_fn(|_| Cell::new(None));
        let processes = ProcessObservations::new(&script, &trace);
        let verdict = match classify(candidate, app, &processes) {
            Verdict::Skip => "Skip",
            Verdict::OtherRunning => "OtherRunning",
        };
        write!(stdout, "{verdict}")?;
        for request in &trace[..processes.observations()] {
            let (kind, pid) = match request.get().unwrap() {
                Request::Parent(pid) => ("P", pid),
                Request::Exists(pid) => ("E", pid),
            };
            write!(stdout, " {kind} {pid}")?;
        }
        writeln!(stdout)?;
    }
    stdout.flush()
}
