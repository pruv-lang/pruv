//! Loop encodings beside `async_call`: the operations of R-6n-3 and later, their events, and the inout
//! places a Loop operation writes.

use super::*;

impl FnVerifier<'_> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn loop_call(
        &mut self,
        e: &Expr,
        n: &str,
        args: &[Val],
        st: &mut State,
        g: &[Ast],
        code: bool,
        rty: Option<Ty>,
    ) -> R<Val> {
        if !pruv_core::foreign::is_loop_op(n) {
            return self.async_call(e, n, args, st, g, code, rty);
        }
        let z = self.z.clone();
        let what = format!("precondition of {} (catalog)", n);
        let arg = |i: usize| -> R<&Val> {
            args.get(i)
                .ok_or_else(|| "not enough values to unpack".to_string())
        };
        let p = arg(0)?.try_loop()?.clone();
        self.proc_need(st, g, e, code, &what, p.error.raw_eq(&z.int(0)));

        // the slot kind of an add; every other operation works on the slot argument 1
        let added = match n {
            "ev_add_stop" => Some(5),
            "ev_resolve" | "ev_connect" | "ev_add_signals" => Some(1),
            _ => None,
        };
        let slot = if added.is_some() {
            self.proc_need(st, g, e, code, &what, p.count.lt(&p.cap));
            None
        } else {
            let i = arg(1)?.try_ast()?.clone();
            self.proc_need(st, g, e, code, &what, z.and(&[i.ge_i(0), i.lt(&p.cap)]));
            let k = p.kind.select(&i);
            let expected = match n {
                "ev_write_some" | "ev_peer_uid" => k.raw_eq(&z.int(1)),
                "ev_interest" => z.and(&[k.ge_i(1), k.le_i(3)]),
                _ => k.raw_eq(&z.int(3)),
            };
            self.proc_need(st, g, e, code, &what, expected);
            Some(i)
        };

        let mut start_len = None;
        match n {
            "ev_write_some" | "ev_proc_write_some" => {
                let i = arg(1)?.try_ast()?.clone();
                self.proc_need(st, g, e, code, &what, p.write_open.select(&i));
                let start = arg(3)?.try_ast()?.clone();
                let len = arg(2)?.try_arr()?.n.clone();
                let range = z.and(&[start.ge_i(0), start.le(&len)]);
                self.proc_need(st, g, e, code, &what, range);
                start_len = Some((start, len));
            }
            "ev_interest" => {
                // write interest needs an open write side, which a listener never has
                let i = arg(1)?.try_ast()?.clone();
                let write = arg(3)?.try_ast()?.clone();
                let open = p.write_open.select(&i);
                let ob = write.implies(&z.and(&[p.kind.select(&i).ne_i(2), open]));
                self.proc_need(st, g, e, code, &what, ob);
            }
            "ev_connect" => {
                let port = arg(2)?.try_ast()?.clone();
                let range = z.and(&[port.ge_i(1), port.le_i(65535)]);
                self.proc_need(st, g, e, code, &what, range);
            }
            "ev_add_signals" => {
                let set = arg(1)?.try_ast()?.clone();
                let range = z.and(&[set.ge_i(1), set.le_i(7)]);
                self.proc_need(st, g, e, code, &what, range);
            }
            _ => {}
        }

        if n == "ev_peer_uid" {
            let uid = self.fresh_int("ev_peer_uid");
            self.assume(st, g, z.and(&[uid.ge_i(-1), uid.le_i(4294967295)]));
            return Ok(Val::Int(uid));
        }

        // the inout place, after every precondition read its entry value
        let mut count = None;
        let mut ios = Vec::new();
        if start_len.is_some() {
            count = Some(self.inout_count(e, 4, st, g)?);
            ios.push(4);
        } else if n == "ev_proc_resize" {
            let var = inout_var(e, 4)?;
            let val = self.try_fresh(&var, &Ty::Bool)?;
            self.store(st, &var, val, g)?;
            ios.push(4);
        }

        let res = self.try_fresh(n, &rty.ok_or("missing loop result type")?)?;
        let r = res.try_loop()?.clone();
        self.assume(st, g, self.wf_loop(&r));
        let ok = r.error.raw_eq(&z.int(0));
        let mut facts = vec![r.cap.eq(&p.cap), r.now.eq(&p.now), r.exit.eq(&p.exit)];
        for (after, before) in [
            (&r.ev_slot, &p.ev_slot),
            (&r.ev_kind_, &p.ev_kind_),
            (&r.buf.n, &p.buf.n),
            (&r.buf.a, &p.buf.a),
        ] {
            facts.push(ok.implies(&after.eq(before)));
        }
        if let Some(kind) = added {
            // as ev_add_socket: a new slot, or (with a loop error) no change. No add leaves the write side open
            let a = r.last.clone();
            let new = z.and(&[ok.clone(), a.ne_i(-1)]);
            let closed = z.bool_val(false);
            facts.push(ok.implies(&a.ne_i(-1)));
            facts.push(new.implies(&z.and(&[
                a.ge_i(0),
                a.lt(&p.cap),
                p.kind.select(&a).raw_eq(&z.int(0)),
                r.count.eq(&p.count.add(&z.int(1))),
                r.kind.eq(&p.kind.store(&a, &z.int(kind))),
                r.eof.eq(&p.eof.store(&a, &closed)),
                r.write_open.eq(&p.write_open.store(&a, &closed)),
            ])));
            facts.push(new.not().implies(&z.and(&[
                a.raw_eq(&z.int(-1)),
                r.count.eq(&p.count),
                r.kind.eq(&p.kind),
                r.eof.eq(&p.eof),
                r.write_open.eq(&p.write_open),
            ])));
        } else {
            facts.extend([
                r.error.raw_eq(&z.int(0)),
                r.last.raw_eq(&z.int(-1)),
                r.count.eq(&p.count),
                r.kind.eq(&p.kind),
                r.eof.eq(&p.eof),
            ]);
            match (slot, count, start_len) {
                (Some(i), Some(count), Some((start, len))) => {
                    // one write: a part of data[start..]; a failed write closes the write side and counts 0
                    let open = r.write_open.select(&i);
                    facts.push(r.write_open.eq(&p.write_open.store(&i, &open)));
                    facts.push(count.ge_i(0));
                    facts.push(start.add(&count).le(&len));
                    facts.push(open.not().implies(&count.raw_eq(&z.int(0))));
                }
                _ => facts.push(r.write_open.eq(&p.write_open)),
            }
        }
        for f in facts {
            self.assume(st, g, f);
        }
        if !ios.is_empty() {
            self.post_refine(e, &ios, st, g)?;
        }
        Ok(res)
    }

    /// What a wait keeps of the end-of-file and write-open flags, and what the added events say (R-6n-4).
    pub(super) fn loop_wait_facts(&mut self, p: &LoopV, r: &LoopV, st: &mut State, g: &[Ast]) {
        let z = self.z.clone();
        let k = r.ev_kind_.clone();
        let added = self.program.loop_events;
        let mut other = vec![k.ne_i(4), k.ne_i(5)];
        if added {
            other.push(k.ne_i(6));
        }
        let none = z.and(&other);
        let kept = z.and(&[r.eof.eq(&p.eof), r.write_open.eq(&p.write_open)]);
        self.assume(st, g, none.implies(&kept));
        if !added {
            return;
        }
        let i = r.ev_slot.clone();
        let kind = p.kind.select(&i);
        // 6: connected, or writable again: the write side of a socket or process slot is open
        let opened = z.and(&[
            z.or(&[kind.raw_eq(&z.int(1)), kind.raw_eq(&z.int(3))]),
            r.eof.eq(&p.eof),
            r.write_open.eq(&p.write_open.store(&i, &z.bool_val(true))),
        ]);
        self.assume(st, g, k.raw_eq(&z.int(6)).implies(&opened));
        self.assume(st, g, k.raw_eq(&z.int(7)).implies(&kind.raw_eq(&z.int(5))));
        self.assume(st, g, k.raw_eq(&z.int(8)).implies(&kind.raw_eq(&z.int(3))));
    }

    /// The inout [u8] argument `at` of a read into the caller's buffer: any bytes, same length.
    pub(super) fn havoc_u8_place(
        &mut self,
        e: &Expr,
        at: usize,
        args: &[Val],
        st: &mut State,
        g: &[Ast],
    ) -> R<Arr> {
        let var = inout_var(e, at)?;
        let pre = args[at].try_arr()?;
        let fresh = self.try_fresh(&var, &pre.array_ty())?;
        let after = pre.like(fresh.try_arr()?.a.clone(), pre.n.clone(), &var);
        self.assume(st, g, self.u8_dom(&after));
        self.store(st, &var, Val::Arr(after.clone()), g)?;
        Ok(after)
    }

    /// The inout i64 argument `at`: a fresh value of the type.
    pub(super) fn inout_count(&mut self, e: &Expr, at: usize, st: &mut State, g: &[Ast]) -> R<Ast> {
        let var = inout_var(e, at)?;
        let val = self.try_fresh(&var, &Ty::I64)?;
        let after = val.try_ast()?.clone();
        if let Some(w) = self.try_wf(&Ty::I64, &after)? {
            self.assume(st, g, w);
        }
        self.store(st, &var, val, g)?;
        Ok(after)
    }
}
