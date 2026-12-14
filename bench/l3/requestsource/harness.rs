#![allow(dead_code, unused_imports, non_camel_case_types, non_snake_case)]
#[cfg(hand)]
#[path = "hand.rs"]
mod sol;
#[cfg(generated)]
#[path = "work/generated.rs"]
mod sol;
#[cfg(native)]
#[path = "work/native.rs"]
mod sol;
use sol::*;
use std::{
    fmt::Write as _,
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};

fn unhex(token: &str) -> String {
    let s = token.strip_prefix('s').unwrap();
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}
fn hex(s: &str) -> String {
    let mut out = String::from("s");
    for b in s.bytes() {
        write!(out, "{b:02x}").unwrap();
    }
    out
}
type Input<'a> = std::str::SplitWhitespace<'a>;
trait Wire: Sized {
    fn read(input: &mut Input) -> Self;
    fn write(&self, out: &mut String);
}
impl Wire for String {
    fn read(i: &mut Input) -> Self {
        unhex(i.next().unwrap())
    }
    fn write(&self, o: &mut String) {
        write!(o, " {}", hex(self)).unwrap();
    }
}
macro_rules! scalar {
    ($ty:ty) => {
        impl Wire for $ty {
            fn read(i: &mut Input) -> Self {
                i.next().unwrap().parse().unwrap()
            }
            fn write(&self, o: &mut String) {
                write!(o, " {}", self).unwrap();
            }
        }
    };
}
scalar!(bool);
scalar!(i64);
impl<T: Wire> Wire for Option<T> {
    fn read(i: &mut Input) -> Self {
        match i.next().unwrap() {
            "1" => Some(T::read(i)),
            "0" => None,
            _ => panic!(),
        }
    }
    fn write(&self, o: &mut String) {
        match self {
            None => o.push_str(" 0"),
            Some(x) => {
                o.push_str(" 1");
                x.write(o);
            }
        }
    }
}
impl<T: Wire> Wire for Vec<T> {
    fn read(i: &mut Input) -> Self {
        (0..i64::read(i)).map(|_| T::read(i)).collect()
    }
    fn write(&self, o: &mut String) {
        (self.len() as i64).write(o);
        for x in self {
            x.write(o);
        }
    }
}
macro_rules! record {($ty:ident,$($f:ident),+)=>{
    impl Wire for $ty{
        fn read(i:&mut Input)->Self{Self{$($f:Wire::read(i)),+}}
        fn write(&self,o:&mut String){$(self.$f.write(o);)+}
    }
}}
macro_rules! tags {($ty:ident,$($k:ident=$s:literal),+)=>{
    impl Wire for $ty{
        fn read(i:&mut Input)->Self{match i.next().unwrap(){$($s=>Self::$k,)+ _=>panic!()}}
        fn write(&self,o:&mut String){o.push(' ');o.push_str(match self{$(Self::$k=>$s,)+});}
    }
}}
tags!(
    Kind,
    Schedule = "schedule",
    Parent = "parent",
    Session = "session",
    DelegationResult = "delegation-result"
);
record!(RequestSource, kind, id, session_id, sender_title, title);
record!(RemoteAi, session_title, session_id);
record!(Remote, device, name, ai);

#[cfg(hand)]
mod extra {
    use super::*;
    tags!(
        State,
        Pending = "pending",
        Held = "held",
        Waiting = "waiting"
    );
    record!(Attachment, id);
    record!(Item, id, state, text, delivery, attachments);
    record!(Sources, message, results);
    record!(Part, id, text, created_at, attachment_ids, request_source);
    record!(Delivery, delegation_ids, chars, text, child_ids);
    record!(IncomingDelivery, included, text, child_ids, sources);
    record!(Turn, id, request_source, merged, delivery);
    record!(BranchFirst, id, request_source, merged, delivery);
    record!(Branch, first);
    record!(Session, parent, queue, branch, turns);
    record!(Recovery, origin, redeliver);
    record!(
        TurnStartSpec,
        id,
        merged,
        recovery,
        from_queue,
        origin_approval
    );
    record!(Reproduced, request_source, merged);
    pub fn judge(op: &str, i: &mut Input, o: &mut String) {
        match op {
            "reproduce" => {
                let turn = Turn::read(i);
                let options = CopyOptions {
                    id: String::read(i),
                    copy_message: bool::read(i),
                    copy_results: bool::read(i),
                    files: (0..i64::read(i))
                        .map(|_| (String::read(i), String::read(i)))
                        .collect(),
                    uuids: Vec::read(i),
                };
                reproduced_request_source(&turn, &options).write(o);
            }
            "queue" => {
                let session = Session::read(i);
                let items = queued_deliveries_for_start(&session, &TurnStartSpec::read(i));
                (items.len() as i64).write(o);
                for item in items {
                    item.write(o);
                }
            }
            "clear" => {
                let mut first = Option::read(i);
                clear_branch_source(&mut first, bool::read(i));
                first.write(o);
            }
            "apply" => {
                let mut session = Session::read(i);
                let mut turn = Turn::read(i);
                apply_turn_delivery(
                    &mut session,
                    &mut turn,
                    &TurnStartSpec::read(i),
                    IncomingDelivery::read(i),
                )
                .write(o);
                session.write(o);
                turn.write(o);
            }
            _ => panic!(),
        }
    }
}

fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let i = &mut line.split_whitespace();
        let op = i.next().unwrap();
        let mut o = op.to_owned();
        macro_rules! time {
            ($call:expr) => {{
                let start = Instant::now();
                for _ in 0..20000 {
                    black_box($call);
                }
                println!("{}", start.elapsed().as_nanos());
                continue;
            }};
        }
        match op {
            "redact" | "title" => {
                let text = String::read(i);
                let keys = Vec::<String>::read(i);
                let f = if op == "title" {
                    request_title
                } else {
                    redact_provider_keys
                };
                if smoke {
                    time!(f(black_box(&text), black_box(&keys)));
                }
                o.push(' ');
                o.push_str(&hex(f(&text, &keys).as_str()));
            }
            "incoming" => {
                let parent = Option::read(i);
                let sender = match i.next().unwrap() {
                    "unknown" => SentFrom::Unknown,
                    "local" => SentFrom::Local,
                    "ai" => SentFrom::Ai(String::read(i), Option::read(i)),
                    "remote" => SentFrom::Remote(Remote::read(i)),
                    _ => panic!(),
                };
                let text = String::read(i);
                let title = Option::read(i);
                let scheduled = Option::read(i);
                let keys = Vec::<String>::read(i);
                if smoke {
                    time!(incoming_request_source(
                        &parent,
                        &sender,
                        black_box(&text),
                        &title,
                        &scheduled,
                        &keys
                    ));
                }
                incoming_request_source(&parent, &sender, &text, &title, &scheduled, &keys)
                    .write(&mut o);
            }
            #[cfg(hand)]
            _ => extra::judge(op, i, &mut o),
            #[cfg(not(hand))]
            _ => panic!("unported operation"),
        }
        assert!(i.next().is_none());
        println!("{o}");
    }
}
