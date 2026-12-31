use super::*;

impl FnVerifier<'_> {
    /// The `requires` of the net effect operations, as call_requires obligations in order (code only).
    #[allow(clippy::too_many_arguments)]
    fn net_requires(
        &mut self,
        e: &Expr,
        n: &str,
        args: &[Val],
        st: &State,
        g: &[Ast],
        code: bool,
    ) -> R<()> {
        let z = self.z.clone();
        let what = format!("precondition of {} (catalog)", n);
        let arg = |i: usize| -> R<&Val> {
            args.get(i)
                .ok_or_else(|| "not enough values to unpack".to_string())
        };
        match n {
            "net_keep" => {
                let p = arg(0)?.try_sock()?.clone();
                let ok = p.error.raw_eq(&z.int(0));
                self.proc_need(st, g, e, code, &what, ok.implies(&p.write_open));
            }
            "net_listen" => {
                let port = arg(1)?.try_ast()?.clone();
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[port.ge_i(0), port.le_i(65535)]),
                );
            }
            "net_accept" => {
                let l = arg(0)?.try_lis()?.clone();
                self.proc_need(st, g, e, code, &what, l.error.raw_eq(&z.int(0)));
            }
            "net_listen_unix" => {
                let mode = arg(1)?.try_ast()?.clone();
                let range = z.and(&[mode.ge_i(0), mode.le_i(511)]);
                self.proc_need(st, g, e, code, &what, range);
            }
            "net_connect" => {
                let port = arg(1)?.try_ast()?.clone();
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[port.ge_i(1), port.le_i(65535)]),
                );
            }
            "net_accept_for" => {
                let l = arg(0)?.try_lis()?.clone();
                self.proc_need(st, g, e, code, &what, l.error.raw_eq(&z.int(0)));
                let ms = arg(1)?.try_ast()?.clone();
                let limit = z.and(&[ms.ge_i(-1), ms.le_i(86400000)]);
                self.proc_need(st, g, e, code, &what, limit);
            }
            "net_connect_for" => {
                let port = arg(1)?.try_ast()?.clone();
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[port.ge_i(1), port.le_i(65535)]),
                );
                let ms = arg(2)?.try_ast()?.clone();
                let limit = z.and(&[ms.ge_i(-1), ms.le_i(86400000)]);
                self.proc_need(st, g, e, code, &what, limit);
            }
            "net_write_str" | "net_write_bytes" | "net_write_some" | "net_shutdown_write" => {
                let p = arg(0)?.try_sock()?.clone();
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[p.error.raw_eq(&z.int(0)), p.write_open.clone()]),
                );
            }
            "net_set_timeout" => {
                let p = arg(0)?.try_sock()?.clone();
                self.proc_need(st, g, e, code, &what, p.error.raw_eq(&z.int(0)));
                let ms = arg(1)?.try_ast()?.clone();
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[ms.ge_i(0), ms.le_i(86400000)]),
                );
            }
            "net_read" => {
                let p = arg(0)?.try_sock()?.clone();
                self.proc_need(st, g, e, code, &what, p.error.raw_eq(&z.int(0)));
                let mx = arg(1)?.try_ast()?.clone();
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[mx.gt_i(0), mx.le_i(MAX_LEN)]),
                );
            }
            "net_read_into" => {
                let p = arg(0)?.try_sock()?.clone();
                self.proc_need(st, g, e, code, &what, p.error.raw_eq(&z.int(0)));
                let len = arg(1)?.try_arr()?.n.clone();
                self.proc_need(st, g, e, code, &what, len.ge_i(1));
            }
            "net_read_all" => {
                let p = arg(0)?.try_sock()?.clone();
                self.proc_need(st, g, e, code, &what, p.error.raw_eq(&z.int(0)));
            }
            _ => {}
        }
        Ok(())
    }

    /// G10 net catalog contracts, using call-entry snapshots.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn net_call(
        &mut self,
        e: &Expr,
        n: &str,
        args: &[Val],
        st: &mut State,
        g: &[Ast],
        code: bool,
        rty: Option<Ty>,
    ) -> R<Val> {
        let z = self.z.clone();
        let what = format!("precondition of {} (catalog)", n);
        let arg = |i: usize| -> R<&Val> {
            args.get(i)
                .ok_or_else(|| "not enough values to unpack".to_string())
        };
        // observers: field reads and array selects
        match n {
            "net_ok" => return Ok(Val::Bool(arg(0)?.try_sock()?.error.raw_eq(&z.int(0)))),
            "net_error" => return Ok(Val::Int(arg(0)?.try_sock()?.error.clone())),
            "net_write_open" => return Ok(Val::Bool(arg(0)?.try_sock()?.write_open.clone())),
            "net_eof" => return Ok(Val::Bool(arg(0)?.try_sock()?.eof.clone())),
            "net_size" => return Ok(Val::Int(arg(0)?.try_sock()?.buf.n.clone())),
            "net_byte" => {
                let sv = arg(0)?.try_sock()?.clone();
                let i = arg(1)?.try_ast()?.clone();
                self.proc_need(st, g, e, code, &what, z.and(&[i.ge_i(0), i.lt(&sv.buf.n)]));
                let r = sv.buf.a.select(&i);
                if code {
                    self.assume(st, g, z.and(&[r.ge_i(0), r.le_i(255)]));
                }
                return Ok(Val::Int(r));
            }
            "net_listener_ok" => return Ok(Val::Bool(arg(0)?.try_lis()?.error.raw_eq(&z.int(0)))),
            "net_listener_error" => return Ok(Val::Int(arg(0)?.try_lis()?.error.clone())),
            "net_listener_port" => return Ok(Val::Int(arg(0)?.try_lis()?.port.clone())),
            "net_bytes" => {
                // 4.6: a new array with the snapshot's length and byte map
                let sv = arg(0)?.try_sock()?.clone();
                return Ok(Val::Arr(Arr::new(
                    sv.buf.a.clone(),
                    sv.buf.n.clone(),
                    n.to_string(),
                    Elem::U8,
                )));
            }
            _ => {}
        }
        // effect operations: requires -> fresh result -> well-formedness -> ensures
        self.net_requires(e, n, args, st, g, code)?;
        let count = self.net_count(e, n, args, st, g)?;
        let rt = rty.ok_or_else(|| "fresh: None".to_string())?;
        let res = self.try_fresh(n, &rt)?;
        if let Some(w) = self.wf_of_val(&rt, &res)? {
            self.assume(st, g, w);
        }
        // net_readable asked the OS: nothing is known, now or about later bytes. A KeptSocket has nothing to know.
        if n == "net_readable" || n == "net_keep" {
            return Ok(res);
        }
        if n == "net_close" || n == "net_listener_close" {
            // 4.7: the existing Result<i64> encoding; Ok(0) exactly when there is no entry error
            let perr = if n == "net_close" {
                arg(0)?.try_sock()?.error.clone()
            } else {
                arg(0)?.try_lis()?.error.clone()
            };
            let top = if n == "net_close" { 7 } else { 2 };
            let r = res.try_ast()?.clone();
            let f1 = perr.ne_i(0).implies(&r.eq(&self.prelude.err(&perr)));
            let f2 = perr
                .raw_eq(&z.int(0))
                .implies(&r.eq(&self.prelude.ok(&z.int(0))));
            let f3 = self.prelude.is_err(&r).implies(&z.and(&[
                self.prelude.eval(&r).ge_i(1),
                self.prelude.eval(&r).le_i(top),
            ]));
            self.assume(st, g, f1);
            self.assume(st, g, f2);
            self.assume(st, g, f3);
            return Ok(res);
        }
        let mut facts: Vec<Ast> = Vec::new();
        if n == "net_listen" || n == "net_listen_unix" {
            facts = self.net_listen_facts(n, res.try_lis()?);
        } else {
            let rp = res.try_sock()?.clone();
            let ok = rp.error.raw_eq(&z.int(0));
            let fail = ok.not();
            let empty_fresh = || {
                z.and(&[
                    rp.write_open.clone(),
                    rp.buf.n.raw_eq(&z.int(0)),
                    rp.eof.not(),
                ])
            };
            match n {
                "net_accept" => {
                    facts.push(ok.implies(&empty_fresh()));
                    facts.push(fail.implies(&z.and(&[
                        rp.error.raw_eq(&z.int(5)),
                        rp.buf.n.raw_eq(&z.int(0)),
                        rp.eof.not(),
                    ])));
                }
                "net_connect" | "net_connect_unix" => {
                    facts.push(ok.implies(&empty_fresh()));
                    facts.push(fail.implies(&z.and(&[
                        z.or(&[rp.error.raw_eq(&z.int(1)), rp.error.raw_eq(&z.int(2))]),
                        rp.buf.n.raw_eq(&z.int(0)),
                        rp.eof.not(),
                    ])));
                }
                "net_accept_for" => {
                    facts.push(ok.implies(&empty_fresh()));
                    facts.push(fail.implies(&z.and(&[
                        rp.error.ge_i(5),
                        rp.error.le_i(7),
                        rp.buf.n.raw_eq(&z.int(0)),
                        rp.eof.not(),
                    ])));
                }
                "net_connect_for" => {
                    facts.push(ok.implies(&empty_fresh()));
                    facts.push(fail.implies(&z.and(&[
                        z.or(&[
                            rp.error.raw_eq(&z.int(1)),
                            rp.error.raw_eq(&z.int(2)),
                            rp.error.raw_eq(&z.int(6)),
                            rp.error.raw_eq(&z.int(7)),
                        ]),
                        rp.buf.n.raw_eq(&z.int(0)),
                        rp.eof.not(),
                    ])));
                }
                "net_write_str" | "net_write_bytes" => {
                    let p = arg(0)?.try_sock()?.clone();
                    facts.push(ok.implies(
                        &z.and(&[rp.write_open.eq(&p.write_open), self.net_keep_buf(&rp, &p)]),
                    ));
                    facts.push(fail.implies(&z.or(&[
                        rp.error.raw_eq(&z.int(4)),
                        rp.error.raw_eq(&z.int(6)),
                        rp.error.raw_eq(&z.int(7)),
                    ])));
                }
                "net_shutdown_write" => {
                    let p = arg(0)?.try_sock()?.clone();
                    facts.push(rp.write_open.not());
                    facts.push(ok.implies(&self.net_keep_buf(&rp, &p)));
                    facts.push(fail.implies(&rp.error.raw_eq(&z.int(4))));
                }
                "net_set_timeout" => {
                    let p = arg(0)?.try_sock()?.clone();
                    facts.push(ok.implies(
                        &z.and(&[rp.write_open.eq(&p.write_open), self.net_keep_buf(&rp, &p)]),
                    ));
                    facts.push(fail.implies(&rp.error.raw_eq(&z.int(4)))); // the OS refused the timeout
                }
                "net_read" => {
                    let p = arg(0)?.try_sock()?.clone();
                    let mx = arg(1)?.try_ast()?.clone();
                    let sz = rp.buf.n.clone();
                    facts.push(ok.implies(&z.and(&[sz.ge_i(0), sz.le(&mx)])));
                    facts.push(ok.implies(&rp.eof.eq(&sz.raw_eq(&z.int(0)))));
                    facts.push(
                        z.and(&[ok.clone(), p.eof.clone()])
                            .implies(&sz.raw_eq(&z.int(0))),
                    );
                    facts.push(ok.implies(&rp.write_open.eq(&p.write_open)));
                    facts.push(fail.implies(&z.or(&[
                        rp.error.raw_eq(&z.int(3)),
                        rp.error.raw_eq(&z.int(6)),
                        rp.error.raw_eq(&z.int(7)),
                    ])));
                }
                "net_read_all" => {
                    let p = arg(0)?.try_sock()?.clone();
                    facts.push(
                        ok.implies(&z.and(&[rp.eof.clone(), rp.write_open.eq(&p.write_open)])),
                    );
                    facts.push(fail.implies(&z.or(&[
                        rp.error.raw_eq(&z.int(3)),
                        rp.error.raw_eq(&z.int(6)),
                        rp.error.raw_eq(&z.int(7)),
                    ])));
                }
                // R-6m-7: what net_keep proved of the stored socket; every other fact is gone
                "net_resume" => facts.push(ok.implies(&rp.write_open)),
                "net_write_some" | "net_read_into" => {
                    let (count, len) = count.ok_or_else(|| "catalog: count".to_string())?;
                    let p = arg(0)?.try_sock()?;
                    facts.extend(self.net_count_facts(n, p, &rp, &count, &len));
                }
                _ => return Err(format!("catalog: {}", n)),
            }
        }
        for f in facts {
            self.assume(st, g, f);
        }
        Ok(res)
    }

    /// 4.7 for the two listens: a failure is error 1 or 2; a Unix listener has no port (R-6m-5).
    fn net_listen_facts(&self, n: &str, rl: &LisV) -> Vec<Ast> {
        let z = &self.z;
        let ok = rl.error.raw_eq(&z.int(0));
        let mut facts = vec![ok
            .not()
            .implies(&z.or(&[rl.error.raw_eq(&z.int(1)), rl.error.raw_eq(&z.int(2))]))];
        if n == "net_listen_unix" {
            facts.push(rl.port.raw_eq(&z.int(0)));
        } else if self.program.unix_listen {
            facts.push(ok.implies(&rl.port.ge_i(1))); // wf no longer says this
        }
        facts
    }

    /// The inout count of a partial write or read, with the length of the array it counts into; net_read_into also
    /// rewrites that array.
    fn net_count(
        &mut self,
        e: &Expr,
        n: &str,
        args: &[Val],
        st: &mut State,
        g: &[Ast],
    ) -> R<Option<(Ast, Ast)>> {
        if n != "net_write_some" && n != "net_read_into" {
            return Ok(None);
        }
        let len = args
            .get(1)
            .ok_or_else(|| "not enough values to unpack".to_string())?
            .try_arr()?
            .n
            .clone();
        if n == "net_read_into" {
            self.havoc_u8_place(e, 1, args, st, g)?;
        }
        Ok(Some((self.inout_count(e, 2, st, g)?, len)))
    }

    /// What net_write_some and net_read_into promise about the socket `rp` they return for `p`.
    fn net_count_facts(&self, n: &str, p: &SockV, rp: &SockV, count: &Ast, len: &Ast) -> Vec<Ast> {
        let z = self.z.clone();
        let ok = rp.error.raw_eq(&z.int(0));
        let errors = |codes: [i64; 3]| {
            z.and(&[
                count.raw_eq(&z.int(0)),
                z.or(&codes.map(|c| rp.error.raw_eq(&z.int(c)))),
            ])
        };
        let mut facts = vec![z.and(&[count.ge_i(0), count.le(len)])];
        if n == "net_write_some" {
            facts.push(
                ok.implies(&z.and(&[rp.write_open.eq(&p.write_open), self.net_keep_buf(rp, p)])),
            );
            // one write either takes something or fails
            facts.push(z.and(&[ok.clone(), len.gt_i(0)]).implies(&count.ge_i(1)));
            facts.push(ok.not().implies(&errors([4, 6, 7])));
        } else {
            facts.push(ok.implies(&z.and(&[
                rp.write_open.eq(&p.write_open),
                rp.buf.n.raw_eq(&z.int(0)),
                rp.eof.eq(&count.raw_eq(&z.int(0))),
            ])));
            facts.push(
                z.and(&[ok.clone(), p.eof.clone()])
                    .implies(&count.raw_eq(&z.int(0))),
            );
            facts.push(ok.not().implies(&errors([3, 6, 7])));
        }
        facts
    }
}
