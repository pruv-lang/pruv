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
struct Reader<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Reader<'a> {
    fn token(&mut self) -> &'a str {
        self.0.next().unwrap()
    }
    fn n(&mut self) -> usize {
        self.token().parse().unwrap()
    }
    fn b(&mut self) -> bool {
        match self.token() {
            "0" => false,
            "1" => true,
            _ => panic!(),
        }
    }
    fn opt(&mut self) -> Option<String> {
        let s = self.token();
        if s == "-" {
            return None;
        }
        let hex = s.strip_prefix('s').unwrap();
        Some(
            String::from_utf8(
                (0..hex.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                    .collect(),
            )
            .unwrap(),
        )
    }
    fn s(&mut self) -> String {
        self.opt().unwrap()
    }
    fn list<T>(&mut self, mut f: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.n()).map(|_| f(self)).collect()
    }
}
trait Codec: Sized {
    fn read(r: &mut Reader) -> Self;
    fn write(&self, out: &mut String);
}
impl Codec for String {
    fn read(r: &mut Reader) -> Self {
        r.s()
    }
    fn write(&self, out: &mut String) {
        out.push_str(" s");
        for b in self.bytes() {
            write!(out, "{b:02x}").unwrap()
        }
    }
}
impl Codec for bool {
    fn read(r: &mut Reader) -> Self {
        r.b()
    }
    fn write(&self, out: &mut String) {
        out.push_str(if *self { " 1" } else { " 0" })
    }
}
impl Codec for usize {
    fn read(r: &mut Reader) -> Self {
        r.n()
    }
    fn write(&self, out: &mut String) {
        write!(out, " {}", self).unwrap()
    }
}
impl<T: Codec> Codec for Vec<T> {
    fn read(r: &mut Reader) -> Self {
        r.list(T::read)
    }
    fn write(&self, out: &mut String) {
        self.len().write(out);
        for v in self {
            v.write(out)
        }
    }
}
impl<T: Codec> Codec for Option<T> {
    fn read(r: &mut Reader) -> Self {
        r.b().then(|| T::read(r))
    }
    fn write(&self, out: &mut String) {
        self.is_some().write(out);
        if let Some(v) = self {
            v.write(out)
        }
    }
}
macro_rules! record {($t:ident,$($key:ident),*)=>{
 impl Codec for $t{
 fn read(r:&mut Reader)->Self{Self{$($key:Codec::read(r)),*}}
 fn write(&self,out:&mut String){$(self.$key.write(out);)*}
 }
}}
macro_rules! variants {($t:ident,$($n:literal => $v:ident),*)=>{
 impl Codec for $t{
 fn read(r:&mut Reader)->Self{match r.n(){$($n=>Self::$v,)* _=>panic!()}}
 fn write(&self,out:&mut String){let n:usize=match self{$(Self::$v=>$n),*};n.write(out)}
 }
}}
record!(Arg, name, value, numeric);
record!(Wire, key, args);
record!(Hold, text, wire);
record!(Language, keys, escaped);
record!(Wait, batch, memory, prep, update, admin, children);
record!(Sender, via, device, ai, title, session, turn_id, chain, count, scheduled, payload);
record!(Budget, session, id);
record!(FileRef, id, payload);
record!(Receipt, host, id);
record!(
    Queued,
    id,
    text,
    created,
    state,
    delivery,
    files,
    sender,
    written,
    budget,
    wait,
    continuation,
    folder,
    execution,
    topic,
    source,
    approval,
    omit,
    auto,
    choice,
    mode,
    plan,
    revise,
    held_for,
    reason,
    reason_wire
);
record!(Steer, deliveries, status, via);
record!(
    Turn,
    id,
    status,
    completed,
    plan,
    origin,
    previous,
    steers,
    via,
    delivery,
    prompt,
    files,
    recovery_end,
    progress,
    progress_wire,
    error,
    error_wire,
    failure,
    cause,
    reply,
    report
);
record!(Recovery, turn_id, origin);
record!(Session, turns, queue, recovery);
record!(Parsed, body, blocks);
record!(Blocks, report, suggestions, memory);
record!(Activity, kind, detail, title, parsed);
record!(View, notes, body, last);
record!(Reasons, ko, en);
variants!(Kind, 0 => EngineFailure, 1 => ExecutionUnknownError, 2 => WireError, 3 => Abort, 4 => Other);
record!(Failure, kind, message, failure, cause, wire);
record!(Notice, kind, id, pending, automatic, body, wire);
record!(
    Spec, id, source, text, files, batch, receipts, sender, approval, written, omit, auto,
    execution, topic, choice, mode, approve, revise
);
variants!(Origin, 0 => Ai, 1 => Delivery, 2 => Schedule);
record!(Progress, text, msg);
record!(Selection, spec);
record!(Refs, items);
record!(Attention, origin, notice);

fn sample<T>(mut f: impl FnMut() -> T) {
    let start = Instant::now();
    for _ in 0..5000 {
        black_box(f());
    }
    println!("{}", start.elapsed().as_nanos())
}
fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let input = line.unwrap();
        let r = &mut Reader(input.split_whitespace());
        let s = Session::read(r);
        let t = &s.turns[0];
        let user_first = r.b();
        let waiting_id = r.s();
        let waiting = r.b();
        let origin = r.s();
        let end = r.s();
        let refs = Refs::read(r);
        let running = Vec::<String>::read(r);
        let e = Failure::read(r);
        let local = r.b();
        let l = Language::read(r);
        let progress = Progress::read(r);
        let parsed = Parsed::read(r);
        let activity = Vec::<Activity>::read(r);
        let v = View::read(r);
        let reasons = Reasons::read(r);
        assert!(r.0.next().is_none());
        if smoke {
            sample(|| queue_hold_after(black_box(t), black_box(waiting)));
            sample(|| queued_only_after_end(black_box(t), black_box(&s)));
            sample(|| {
                take_queue_batch(black_box(&s), black_box(user_first), black_box(&waiting_id))
            });
            return;
        }
        let out = &mut String::new();
        stopped_hold().write(out);
        queue_hold_after(t, waiting).write(out);
        queued_only_after_end(t, &s).write(out);
        s.queue.len().write(out);
        for q in &s.queue {
            waiting_send_refusal(&q.wait).write(out)
        }
        take_queue_batch(&s, user_first, &waiting_id).write(out);
        observe_spec(&s, user_first, &waiting_id, refs).write(out);
        observe_attention(&s, 0, &running, &v, &reasons, &l).write(out);
        let mut failed = t.clone();
        settle_turn_failure(&mut failed, &e, local, &parsed, &l);
        failed.write(out);
        observe_progress(t, progress).write(out);
        with_note_blocks(parsed, &activity).write(out);
        let mut copy = s.clone();
        hold_for_recovery(&mut copy, &origin).write(out);
        copy.write(out);
        cancel_recovery_in(&mut copy, &end).write(out);
        supersede_pending_plans(&mut copy, &t.id);
        copy.write(out);
        let mut released = s.clone();
        release_hold_text(&mut released, &origin);
        released.write(out);
        println!("{}", &out[1..]);
    }
}
