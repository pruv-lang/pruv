//! LLVM emit of slice fill and of the list operations that move or repeat whole elements: copy_within and
//! copy_range on lists of Copy records, vec_resize (`v.resize(n, x)`) and vec_from_elem (`vec![x; n]`).

use super::*;

impl<'a> FnGen<'a> {
    /// vec_with_capacity, vec_from_elem and vec_resize: the native list operations that take a count.
    pub(super) fn vec_count_call(&mut self, e: &Call, elem: &str, owned: bool) -> R<V> {
        let deque = native_vec_call_ty(e).is_some_and(native_deque);
        self.m.vec_elems.insert((elem.to_string(), deque));
        let slot = if elem == "bool" {
            "i8".into()
        } else {
            lty(elem)
        };
        let resize = e.name == "vec_resize";
        let place = if resize {
            let Expr::InoutArg(a) = arg(&e.args, 0)? else {
                return Err("expected an inout list".into());
            };
            Some(self.inout_place_ptr(&a.expr)?)
        } else {
            None
        };
        let cap = self.ev(&e.args[usize::from(resize)], false)?.a;
        if !self.verified {
            let valid = self.op(format!("icmp ule i64 {cap}, {}", 1u64 << 40))?;
            self.guard(
                &valid,
                Fail::RequiresFreed(e.name.clone(), "0 <= n && n <= 2^40".into()),
                false,
            )?;
        }
        if let Some(p) = place {
            let value = self.ev(&e.args[2], false)?;
            let value = self.vec_slot_value(elem, &value)?;
            self.vec_resize_to(&p, elem, &slot, &cap, &value)?;
            return Ok(V::unit());
        }
        let repeated = if e.name == "vec_from_elem" {
            let value = self.ev(&e.args[1], false)?;
            Some(self.vec_slot_value(elem, &value)?)
        } else {
            None
        };
        let ptr = self.vec_buffer(elem, &slot, &cap)?;
        let buf = self.op(format!("insertvalue {ARR} zeroinitializer, ptr {ptr}, 0"))?;
        let mut list = self.op(format!("insertvalue {ARR} {buf}, i64 {cap}, 2"))?;
        if let Some(value) = repeated {
            self.store_range(&ptr, &slot, "0", &cap, &value)?;
            list = self.op(format!("insertvalue {ARR} {list}, i64 {cap}, 1"))?;
        }
        self.temp_arr(V::agg(list, need_ty(&e.ty)?), owned)
    }

    /// A fresh buffer of `cap` slots; null when it holds no bytes.
    fn vec_buffer(&mut self, elem: &str, slot: &str, cap: &str) -> R<String> {
        let (size, align) = g9_node_layout(self, slot)?;
        let bytes = self.vec_bytes(cap, &size)?;
        let before = self.cur.clone();
        let alloc = self.label("vcapalloc");
        let done = self.label("vcapdone");
        let empty = self.op(format!("icmp eq i64 {bytes}, 0"))?;
        self.condbr(&empty, &done, &alloc)?;
        self.place(&alloc);
        let data = self.op(format!(
            "call ptr @pruv_node_realloc_v1(ptr null, i64 0, i64 {bytes}, i64 {align})"
        ))?;
        if self.m.track_handoffs && (vec_scalar(elem) || self.m.record_handoffs.contains(elem)) {
            self.ins(format!(
                "call void @pruv_handoff_update(ptr null, ptr {data}, i64 {bytes})"
            ))?;
        }
        self.br(&done)?;
        self.place(&done);
        self.op(format!("phi ptr [null, %{before}], [{data}, %{alloc}]"))
    }

    /// `cap * size`, panicking like Rust when the byte count passes isize::MAX.
    fn vec_bytes(&mut self, cap: &str, size: &str) -> R<String> {
        let product = self.op(format!(
            "call {{ i64, i1 }} @llvm.umul.with.overflow.i64(i64 {cap}, i64 {size})"
        ))?;
        let bytes = self.op(format!("extractvalue {{ i64, i1 }} {product}, 0"))?;
        let overflow = self.op(format!("extractvalue {{ i64, i1 }} {product}, 1"))?;
        let negative = self.op(format!("icmp slt i64 {bytes}, 0"))?;
        let invalid = self.op(format!("or i1 {negative}, {overflow}"))?;
        self.guard(
            &invalid,
            Fail::Panic1("pruv_panic_arith", "capacity overflow".into()),
            true,
        )?;
        Ok(bytes)
    }

    /// Store `value` into the slots `from..to` of `data`.
    fn store_range(&mut self, data: &str, slot: &str, from: &str, to: &str, value: &str) -> R<()> {
        g9_range_each(self, from, to, &mut |g, i| {
            let at = g.op(format!(
                "getelementptr inbounds {slot}, ptr {data}, i64 {i}"
            ))?;
            g.ins(format!("store {slot} {value}, ptr {at}"))
        })
    }

    /// Rust `Vec::resize` on a list of Copy records: grow (amortized) if needed, fill the new tail, set len.
    fn vec_resize_to(&mut self, p: &str, elem: &str, slot: &str, n: &str, value: &str) -> R<()> {
        let header = self.op(format!("load {ARR}, ptr {p}"))?;
        let old = NativeVec::unpack(self, &header, false)?;
        let ready = self.cur.clone();
        let grow = self.label("rgrow");
        let done = self.label("rgrown");
        let short = self.op(format!("icmp ult i64 {}, {n}", old.cap))?;
        self.condbr(&short, &grow, &done)?;
        self.place(&grow);
        let double = self.op(format!("mul i64 {}, 2", old.cap))?;
        let more = self.op(format!("icmp ugt i64 {double}, {n}"))?;
        let want = self.op(format!("select i1 {more}, i64 {double}, i64 {n}"))?;
        let want = self.bounded_capacity(&want)?;
        let (size, align) = g9_node_layout(self, slot)?;
        let bytes = self.vec_bytes(&want, &size)?;
        let used = self.op(format!("mul i64 {}, {size}", old.cap))?;
        let tracked = self.m.track_handoffs && self.m.record_handoffs.contains(elem);
        let fresh = self.node_realloc(tracked, &old.data, &used, &bytes, &align)?;
        let a = self.op(format!("insertvalue {ARR} {header}, ptr {fresh}, 0"))?;
        let b = self.op(format!("insertvalue {ARR} {a}, i64 {want}, 2"))?;
        self.ins(format!("store {ARR} {b}, ptr {p}"))?;
        let grown = self.cur.clone();
        self.br(&done)?;
        self.place(&done);
        let data = self.op(format!(
            "phi ptr [{}, %{ready}], [{fresh}, %{grown}]",
            old.data
        ))?;
        let less = self.op(format!("icmp ult i64 {}, {n}", old.len))?;
        let from = self.op(format!("select i1 {less}, i64 {}, i64 {n}", old.len))?;
        self.store_range(&data, slot, &from, n, value)?;
        self.vec_set_len(elem, p, &data, n)
    }

    /// The element type of a list operand (`Vec<R>`), or None for a slice.
    fn list_elem(e: &Expr) -> Option<String> {
        expr_ty(e)
            .as_deref()
            .and_then(native_vec_elem)
            .map(str::to_string)
    }

    pub(super) fn slice_fill(&mut self, a: &[Expr]) -> R<V> {
        let Expr::InoutArg(dst) = &a[0] else {
            return Err("expected fill destination".into());
        };
        let buf = self.ev(&dst.expr, false)?;
        let value = self.ev(&a[1], false)?;
        if let Some(elem) = Self::list_elem(&dst.expr) {
            let list = NativeVec::unpack(self, &buf.a, false)?;
            let value = self.vec_slot_value(&elem, &value)?;
            self.store_range(&list.data, &lty(&elem), "0", &list.len, &value)?;
            return Ok(V::unit());
        }
        self.guard_buffer_elem(buf.ty.as_deref(), &value.a)?;
        let size = buffer_size(&buf);
        if size == 1 {
            let cast = if value.k == Kind::I1 {
                "zext i1"
            } else {
                "trunc i64"
            };
            let byte = self.op(format!("{cast} {} to i8", value.a))?;
            self.ins(format!(
                "call void @llvm.memset.p0.i64(ptr {}, i8 {byte}, i64 {}, i1 false)",
                buf.a, buf.b
            ))?;
        } else {
            let bits = if value.k == Kind::F64 {
                self.op(format!("bitcast double {} to i64", value.a))?
            } else {
                value.a
            };
            self.m.fill = true;
            self.ins(format!(
                "call void @pruv_fill_v2(ptr {}, i64 {}, i64 {bits}, i64 {size})",
                buf.a, buf.b
            ))?;
        }
        Ok(V::unit())
    }

    /// Unverified copy_range / copy_within: the destination check (i < 0 || n < 0 || i > len(dst) - n)
    /// reports (i, len(dst)), then the source check (j < 0 || j > len(src) - n) reports (j, len(src)).
    pub(super) fn copy_bounds(
        &mut self,
        (i, dlen): (&str, &str),
        (j, slen): (&str, &str),
        n: &str,
    ) -> R<()> {
        let ta = self.op(format!("sub i64 {dlen}, {n}"))?;
        let c1 = self.op(format!("icmp slt i64 {i}, 0"))?;
        let c3 = self.op(format!("icmp slt i64 {n}, 0"))?;
        let c4 = self.op(format!("icmp sgt i64 {i}, {ta}"))?;
        let o = self.op(format!("or i1 {c1}, {c3}"))?;
        let o = self.op(format!("or i1 {o}, {c4}"))?;
        self.guard(&o, Fail::Oob(i.into(), dlen.into()), true)?;
        let tb = self.op(format!("sub i64 {slen}, {n}"))?;
        let c2 = self.op(format!("icmp slt i64 {j}, 0"))?;
        let c5 = self.op(format!("icmp sgt i64 {j}, {tb}"))?;
        let o = self.op(format!("or i1 {c2}, {c5}"))?;
        self.guard(&o, Fail::Oob(j.into(), slen.into()), true)
    }

    /// copy_range / copy_within whose destination is a `Vec<R>`; None when it is a slice.
    pub(super) fn record_list_copy(&mut self, n: &str, a: &[Expr]) -> R<Option<V>> {
        let target = match arg(a, 0)? {
            Expr::InoutArg(ia) => ia.expr.as_ref(),
            other => other,
        };
        let Some(elem) = Self::list_elem(target) else {
            return Ok(None);
        };
        let header = self.ev(target, false)?;
        let dst = NativeVec::unpack(self, &header.a, false)?;
        let i = self.ev(arg(a, 1)?, false)?.a;
        let within = n == "copy_within";
        let overlap = within || crate::check::same_place(target, arg(a, 2)?);
        let (src, src_len) = if overlap {
            (dst.data.clone(), dst.len.clone())
        } else {
            let from = arg(a, 2)?;
            let v = self.ev(from, false)?;
            if Self::list_elem(from).is_some() {
                let list = NativeVec::unpack(self, &v.a, false)?;
                (list.data, list.len)
            } else {
                (v.a, v.b)
            }
        };
        let at = if within { 2 } else { 3 };
        let j = self.ev(arg(a, at)?, false)?.a;
        let count = self.ev(arg(a, at + 1)?, false)?.a;
        if !self.verified {
            self.copy_bounds((&i, &dst.len), (&j, &src_len), &count)?;
        }
        let slot = lty(&elem);
        let (size, _) = g9_node_layout(self, &slot)?;
        let pd = self.op(format!(
            "getelementptr inbounds {slot}, ptr {}, i64 {i}",
            dst.data
        ))?;
        let ps = self.op(format!("getelementptr inbounds {slot}, ptr {src}, i64 {j}"))?;
        let bytes = self.op(format!("mul nuw nsw i64 {count}, {size}"))?;
        let intrinsic = if overlap { "memmove" } else { "memcpy" };
        self.ins(format!(
            "call void @llvm.{intrinsic}.p0.p0.i64(ptr {pd}, ptr {ps}, i64 {bytes}, i1 false)"
        ))?;
        Ok(Some(V::unit()))
    }
}
