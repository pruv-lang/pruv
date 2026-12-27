target datalayout = "e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
target triple = "x86_64-pc-windows-msvc"

@.str.0 = private unnamed_addr constant [22 x i8] c"division by zero in /\00"
@.str.1 = private unnamed_addr constant [19 x i8] c"i128 overflow in /\00"
@.str.2 = private unnamed_addr constant [22 x i8] c"division by zero in %\00"
@.str.3 = private unnamed_addr constant [19 x i8] c"i128 overflow in %\00"
@.str.4 = private unnamed_addr constant [15 x i8] c"crate::checked\00"
@.str.5 = private unnamed_addr constant [13 x i8] c"(len(a) > 0)\00"
@.str.6 = private unnamed_addr constant [29 x i8] c"overlapping argument storage\00"
@.str.7 = private unnamed_addr constant [20 x i8] c"crate::checked_bits\00"
@.str.8 = private unnamed_addr constant [14 x i8] c"(len(v) == 0)\00"

declare noalias nonnull ptr @pruv_raw_alloc_v3(i64, i64, i64) nounwind memory(inaccessiblemem: readwrite)
declare noalias nonnull ptr @pruv_raw_alloc_zeroed_v3(i64, i64, i64) nounwind memory(inaccessiblemem: readwrite)
@pruv_alloc_failed_msg = private unnamed_addr constant [18 x i8] c"allocation failed\00"
define internal noalias ptr @pruv_alloc(i64 %n, i64 %v) alwaysinline nounwind {
entry:
  %e = icmp sle i64 %n, 0
  br i1 %e, label %none, label %chk
none:
  ret ptr null
chk:
  %big = icmp ugt i64 %n, 1152921504606846975
  br i1 %big, label %fail, label %ok
fail:
  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)
  unreachable
ok:
  %z = icmp eq i64 %v, 0
  br i1 %z, label %zero, label %fill
zero:
  %p = call ptr @pruv_raw_alloc_zeroed_v3(i64 %n, i64 8, i64 8)
  ret ptr %p
fill:
  %q = call ptr @pruv_raw_alloc_v3(i64 %n, i64 8, i64 8)
  br label %loop
loop:
  %i = phi i64 [ 0, %fill ], [ %i1, %loop ]
  %g = getelementptr inbounds i64, ptr %q, i64 %i
  store i64 %v, ptr %g
  %i1 = add nuw nsw i64 %i, 1
  %d = icmp eq i64 %i1, %n
  br i1 %d, label %done, label %loop
done:
  ret ptr %q
}
define internal noalias ptr @pruv_copy(ptr nocapture readonly %s, i64 %n) alwaysinline nounwind {
entry:
  %e = icmp sle i64 %n, 0
  br i1 %e, label %none, label %chk
none:
  ret ptr null
chk:
  %big = icmp ugt i64 %n, 1152921504606846975
  br i1 %big, label %fail, label %ok
fail:
  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)
  unreachable
ok:
  %q = call ptr @pruv_raw_alloc_v3(i64 %n, i64 8, i64 8)
  %b = shl nuw nsw i64 %n, 3
  call void @llvm.memcpy.p0.p0.i64(ptr %q, ptr %s, i64 %b, i1 false)
  ret ptr %q
}
declare void @llvm.memcpy.p0.p0.i64(ptr noalias nocapture writeonly, ptr noalias nocapture readonly, i64, i1 immarg)
declare void @llvm.memset.p0.i64(ptr nocapture writeonly, i8, i64, i1)
declare void @pruv_free(ptr nocapture, i64) nounwind memory(argmem: readwrite, inaccessiblemem: readwrite)
declare void @pruv_print_i64(i64) nounwind
declare void @pruv_print_bool(i64) nounwind
declare void @pruv_panic_oob(i64, i64) noreturn cold nounwind
declare void @pruv_panic_arith(ptr) noreturn cold nounwind
declare void @pruv_panic_requires(ptr, ptr) noreturn cold nounwind
declare void @pruv_panic_undefined(ptr) noreturn cold nounwind
declare { i64, i1 } @llvm.sadd.with.overflow.i64(i64, i64)
declare { i64, i1 } @llvm.ssub.with.overflow.i64(i64, i64)
declare { i64, i1 } @llvm.smul.with.overflow.i64(i64, i64)
declare { i128, i1 } @llvm.sadd.with.overflow.i128(i128, i128)
declare { i128, i1 } @llvm.ssub.with.overflow.i128(i128, i128)
declare { i128, i1 } @llvm.smul.with.overflow.i128(i128, i128)
define internal void @pruv_free_nn(ptr %p, i64 %n) alwaysinline nounwind {
entry:
  %z = icmp eq ptr %p, null
  br i1 %z, label %done, label %do
do:
  call void @pruv_free(ptr %p, i64 %n)
  br label %done
done:
  ret void
}
declare void @pruv_check_bool(ptr nocapture readonly, i64) nounwind
declare void @pruv_owned_check_v1(ptr, i64, i64)
declare noalias ptr @pruv_node_alloc_v1(i64, i64) nounwind
declare noalias ptr @pruv_node_realloc_v1(ptr, i64, i64, i64) nounwind
declare void @pruv_node_free_v1(ptr nocapture, i64, i64) nounwind
declare void @pruv_runtime_nodes_v1() nounwind
@pruv_nodes_marker = internal global ptr @pruv_runtime_nodes_v1
@llvm.used = appending global [1 x ptr] [ptr @pruv_nodes_marker], section "llvm.metadata"
declare { i64, i1 } @llvm.umul.with.overflow.i64(i64, i64)
declare { i64, i1 } @llvm.uadd.with.overflow.i64(i64, i64)
define internal i1 @pruv_overlap(ptr %a, i64 %an, i64 %ae, ptr %b, i64 %bn, i64 %be) nounwind {
entry:
  %an.neg = icmp slt i64 %an, 0
  %bn.neg = icmp slt i64 %bn, 0
  %neg = or i1 %an.neg, %bn.neg
  br i1 %neg, label %bad, label %len
len:
  %am = call { i64, i1 } @llvm.umul.with.overflow.i64(i64 %an, i64 %ae)
  %ab = extractvalue { i64, i1 } %am, 0
  %ao = extractvalue { i64, i1 } %am, 1
  %bm = call { i64, i1 } @llvm.umul.with.overflow.i64(i64 %bn, i64 %be)
  %bb = extractvalue { i64, i1 } %bm, 0
  %bo = extractvalue { i64, i1 } %bm, 1
  %a0 = ptrtoint ptr %a to i64
  %b0 = ptrtoint ptr %b to i64
  %ax = call { i64, i1 } @llvm.uadd.with.overflow.i64(i64 %a0, i64 %ab)
  %a1 = extractvalue { i64, i1 } %ax, 0
  %axo = extractvalue { i64, i1 } %ax, 1
  %bx = call { i64, i1 } @llvm.uadd.with.overflow.i64(i64 %b0, i64 %bb)
  %b1 = extractvalue { i64, i1 } %bx, 0
  %bxo = extractvalue { i64, i1 } %bx, 1
  %o1 = or i1 %ao, %bo
  %o2 = or i1 %o1, %axo
  %o3 = or i1 %o2, %bxo
  br i1 %o3, label %bad, label %cmp
cmp:
  %az = icmp eq i64 %ab, 0
  %bz = icmp eq i64 %bb, 0
  %z = or i1 %az, %bz
  %c1 = icmp ult i64 %a0, %b1
  %c2 = icmp ult i64 %b0, %a1
  %c = and i1 %c1, %c2
  %nz = xor i1 %z, true
  %r = and i1 %c, %nz
  ret i1 %r
bad:
  ret i1 true
}


; A nested call can stop inside the runtime, bypassing its caller's cleanup.
; Track the ABI blocks until the entry returns, including changes of address
; on growth. Records live on the wrapper stack and own no additional storage.
%pruv.handoff = type { ptr, ptr, i64, i64 }
@pruv_handoffs = internal thread_local global ptr null
; A `par` branch runs on its own thread. It holds the records of the thread that started it here, so a branch
; that moves or frees a handed-off block keeps that record current. Only the owner's list is ever cleaned up.
@pruv_handoffs_outer = internal thread_local global ptr null
@pruv_handoff_registered = internal thread_local global i1 false
declare i32 @atexit(ptr)

define internal void @pruv_handoff_begin(ptr %record, ptr %descriptor, i64 %size) {
entry:
  %registered = load i1, ptr @pruv_handoff_registered
  br i1 %registered, label %link, label %register
register:
  %rc = call i32 @atexit(ptr @pruv_handoff_cleanup)
  %ok = icmp eq i32 %rc, 0
  br i1 %ok, label %registered.ok, label %failed
failed:
  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)
  unreachable
registered.ok:
  store i1 true, ptr @pruv_handoff_registered
  br label %link
link:
  %prev = load ptr, ptr @pruv_handoffs
  %d = load { ptr, i64, i64 }, ptr %descriptor
  %data = extractvalue { ptr, i64, i64 } %d, 0
  %cap = extractvalue { ptr, i64, i64 } %d, 2
  %bytes = mul i64 %cap, %size
  %a = insertvalue %pruv.handoff poison, ptr %prev, 0
  %b = insertvalue %pruv.handoff %a, ptr %data, 1
  %c = insertvalue %pruv.handoff %b, i64 %bytes, 2
  %r = insertvalue %pruv.handoff %c, i64 %size, 3
  store %pruv.handoff %r, ptr %record
  store ptr %record, ptr @pruv_handoffs
  ret void
}

define internal ptr @pruv_handoff_head() {
entry:
  %own = load ptr, ptr @pruv_handoffs
  %outer = load ptr, ptr @pruv_handoffs_outer
  %none = icmp eq ptr %own, null
  %head = select i1 %none, ptr %outer, ptr %own
  ret ptr %head
}

; Call before anything that may free `old`: finds its record and clears the address, so the record cannot be
; matched again once the allocator gives that address to another branch. `put` stores the new block.
define internal ptr @pruv_handoff_take(ptr %old) {
entry:
  %fresh = icmp eq ptr %old, null
  br i1 %fresh, label %none, label %start
start:
  %first = call ptr @pruv_handoff_head()
  br label %loop
loop:
  %r = phi ptr [ %first, %start ], [ %prev, %next ]
  %end = icmp eq ptr %r, null
  br i1 %end, label %none, label %check
check:
  %slot = getelementptr %pruv.handoff, ptr %r, i32 0, i32 1
  %data = load atomic ptr, ptr %slot monotonic, align 8
  %same = icmp eq ptr %old, %data
  br i1 %same, label %found, label %next
next:
  %prev = load ptr, ptr %r
  br label %loop
found:
  store atomic ptr null, ptr %slot monotonic, align 8
  ret ptr %r
none:
  ret ptr null
}

define internal void @pruv_handoff_put(ptr %r, ptr %new, i64 %bytes) {
entry:
  %none = icmp eq ptr %r, null
  br i1 %none, label %done, label %set
set:
  %slot = getelementptr %pruv.handoff, ptr %r, i32 0, i32 1
  store atomic ptr %new, ptr %slot monotonic, align 8
  %n = getelementptr %pruv.handoff, ptr %r, i32 0, i32 2
  store i64 %bytes, ptr %n
  br label %done
done:
  ret void
}

define internal void @pruv_handoff_update(ptr %old, ptr %new, i64 %bytes) {
entry:
  %r = call ptr @pruv_handoff_take(ptr %old)
  call void @pruv_handoff_put(ptr %r, ptr %new, i64 %bytes)
  ret void
}

define internal void @pruv_handoff_cleanup() {
entry:
  %first = load ptr, ptr @pruv_handoffs
  store ptr null, ptr @pruv_handoffs
  br label %loop
loop:
  %p = phi ptr [ %first, %entry ], [ %prev, %free ]
  %end = icmp eq ptr %p, null
  br i1 %end, label %done, label %free
free:
  %r = load %pruv.handoff, ptr %p
  %prev = extractvalue %pruv.handoff %r, 0
  %data = extractvalue %pruv.handoff %r, 1
  %bytes = extractvalue %pruv.handoff %r, 2
  %align = extractvalue %pruv.handoff %r, 3
  call void @pruv_node_free_v1(ptr %data, i64 %bytes, i64 %align)
  br label %loop
done:
  ret void
}

define internal i128 @pruv_cdiv(i128 %a, i128 %b) {
entry:
  %z = icmp eq i128 %b, 0
  br i1 %z, label %dz, label %c1
dz:
  call void @pruv_panic_undefined(ptr @.str.0)
  unreachable
c1:
  %am = icmp eq i128 %a, -170141183460469231731687303715884105728
  %bm = icmp eq i128 %b, -1
  %ov = and i1 %am, %bm
  br i1 %ov, label %of, label %c2
of:
  call void @pruv_panic_undefined(ptr @.str.1)
  unreachable
c2:
  %q = sdiv i128 %a, %b
  %r = srem i128 %a, %b
  %neg = icmp slt i128 %r, 0
  %bp = icmp sgt i128 %b, 0
  %ra = add i128 %r, %b
  %rs = sub i128 %r, %b
  %r2 = select i1 %bp, i128 %ra, i128 %rs
  %rr = select i1 %neg, i128 %r2, i128 %r
  %qd = select i1 %bp, i128 -1, i128 1
  %q2 = add i128 %q, %qd
  %qq = select i1 %neg, i128 %q2, i128 %q
  ret i128 %qq
}

define internal i128 @pruv_crem(i128 %a, i128 %b) {
entry:
  %z = icmp eq i128 %b, 0
  br i1 %z, label %dz, label %c1
dz:
  call void @pruv_panic_undefined(ptr @.str.2)
  unreachable
c1:
  %am = icmp eq i128 %a, -170141183460469231731687303715884105728
  %bm = icmp eq i128 %b, -1
  %ov = and i1 %am, %bm
  br i1 %ov, label %of, label %c2
of:
  ret i128 0
c2:
  %q = sdiv i128 %a, %b
  %r = srem i128 %a, %b
  %neg = icmp slt i128 %r, 0
  %bp = icmp sgt i128 %b, 0
  %ra = add i128 %r, %b
  %rs = sub i128 %r, %b
  %r2 = select i1 %bp, i128 %ra, i128 %rs
  %rr = select i1 %neg, i128 %r2, i128 %r
  %qd = select i1 %bp, i128 -1, i128 1
  %q2 = add i128 %q, %qd
  %qq = select i1 %neg, i128 %q2, i128 %q
  ret i128 %rr
}

define internal i64 @fold__pruv_body(ptr noundef nocapture readonly %p.v) alwaysinline {
entry:
  %l0.s.a = alloca i64
  %l1.__pruv_for_end_4294967299_5.a = alloca i64
  %l2.__pruv_for_i_4294967299_5.a = alloca i64
  %l3.x.a = alloca i64
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  store i64 0, ptr %l0.s.a
  br i1 true, label %then.1, label %endif.2
then.1:
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  store i64 %t2, ptr %l1.__pruv_for_end_4294967299_5.a
  store i64 0, ptr %l2.__pruv_for_i_4294967299_5.a
  br label %wcond.3
wcond.3:
  %t3 = load i64, ptr %l2.__pruv_for_i_4294967299_5.a
  %t4 = load i64, ptr %l1.__pruv_for_end_4294967299_5.a
  %t5 = icmp slt i64 %t3, %t4
  br i1 %t5, label %wbody.4, label %wend.5
wbody.4:
  %t6 = load i64, ptr %l2.__pruv_for_i_4294967299_5.a
  %t7 = extractvalue { ptr, i64, i64 } %t1, 0
  %t8 = extractvalue { ptr, i64, i64 } %t1, 1
  %t9 = extractvalue { ptr, i64, i64 } %t1, 2
  %t10 = getelementptr inbounds i64, ptr %t7, i64 %t6
  %t11 = load i64, ptr %t10
  store i64 %t11, ptr %l3.x.a
  %t12 = load i64, ptr %l0.s.a
  %t13 = shl i64 %t12, 1
  %t14 = load i64, ptr %l3.x.a
  %t15 = xor i64 %t13, %t14
  store i64 %t15, ptr %l0.s.a
  %t16 = load i64, ptr %l2.__pruv_for_i_4294967299_5.a
  %t17 = add nsw i64 %t16, 1
  store i64 %t17, ptr %l2.__pruv_for_i_4294967299_5.a
  br label %wcond.3
wend.5:
  br label %endif.2
endif.2:
  %t18 = load i64, ptr %l0.s.a
  ret i64 %t18
}

define i64 @pruv_abi_fold(ptr %a.v) {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 8, i64 8)
  %r = call i64 @fold__pruv_body(ptr %a.v)
  ret i64 %r
}

define i64 @pruv_abi_fold__typed(ptr %a.v) alwaysinline {
entry:
  %r = call i64 @fold__pruv_body(ptr %a.v)
  ret i64 %r
}

define internal i64 @bits__pruv_body(ptr noundef nocapture readonly %p.v) alwaysinline {
entry:
  %l0.s.a = alloca i64
  %l1.__pruv_for_end_4294967304_5.a = alloca i64
  %l2.__pruv_for_i_4294967304_5.a = alloca i64
  %l3.x.a = alloca i1
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  store i64 0, ptr %l0.s.a
  br i1 true, label %then.1, label %endif.2
then.1:
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  store i64 %t2, ptr %l1.__pruv_for_end_4294967304_5.a
  store i64 0, ptr %l2.__pruv_for_i_4294967304_5.a
  br label %wcond.3
wcond.3:
  %t3 = load i64, ptr %l2.__pruv_for_i_4294967304_5.a
  %t4 = load i64, ptr %l1.__pruv_for_end_4294967304_5.a
  %t5 = icmp slt i64 %t3, %t4
  br i1 %t5, label %wbody.4, label %wend.5
wbody.4:
  %t6 = load i64, ptr %l2.__pruv_for_i_4294967304_5.a
  %t7 = extractvalue { ptr, i64, i64 } %t1, 0
  %t8 = extractvalue { ptr, i64, i64 } %t1, 1
  %t9 = extractvalue { ptr, i64, i64 } %t1, 2
  %t10 = getelementptr inbounds i8, ptr %t7, i64 %t6
  %t11 = load i8, ptr %t10
  %t12 = icmp ne i8 %t11, 0
  store i1 %t12, ptr %l3.x.a
  %t13 = load i64, ptr %l0.s.a
  %t14 = shl i64 %t13, 1
  store i64 %t14, ptr %l0.s.a
  %t15 = load i1, ptr %l3.x.a
  br i1 %t15, label %then.6, label %endif.7
then.6:
  %t16 = load i64, ptr %l0.s.a
  %t17 = or i64 %t16, 1
  store i64 %t17, ptr %l0.s.a
  br label %endif.7
endif.7:
  %t18 = load i64, ptr %l2.__pruv_for_i_4294967304_5.a
  %t19 = add nsw i64 %t18, 1
  store i64 %t19, ptr %l2.__pruv_for_i_4294967304_5.a
  br label %wcond.3
wend.5:
  br label %endif.2
endif.2:
  %t20 = load i64, ptr %l0.s.a
  ret i64 %t20
}

define i64 @pruv_abi_bits(ptr %a.v) {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 1, i64 1)
  %v.v = load { ptr, i64, i64 }, ptr %a.v
  %d.v = extractvalue { ptr, i64, i64 } %v.v, 0
  %n.v = extractvalue { ptr, i64, i64 } %v.v, 1
  call void @pruv_check_bool(ptr %d.v, i64 %n.v)
  %r = call i64 @bits__pruv_body(ptr %a.v)
  ret i64 %r
}

define i64 @pruv_abi_bits__typed(ptr %a.v) alwaysinline {
entry:
  %v.v = load { ptr, i64, i64 }, ptr %a.v
  %d.v = extractvalue { ptr, i64, i64 } %v.v, 0
  %n.v = extractvalue { ptr, i64, i64 } %v.v, 1
  %r = call i64 @bits__pruv_body(ptr %a.v)
  ret i64 %r
}

define internal void @keep__pruv_body(ptr noundef %out, ptr noundef noalias %p.v) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  store { ptr, i64, i64 } zeroinitializer, ptr %p.v
  call void @pruv_vdrop__i64(ptr %p.v)
  store { ptr, i64, i64 } %t1, ptr %out
  ret void
}

define void @pruv_abi_keep(ptr %a.v, ptr %out) {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 8, i64 8)
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.v = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.v, ptr %a.v, i64 8)
  %result.buf = alloca { ptr, i64, i64 }
  %take.slot.v = alloca { ptr, i64, i64 }
  %take.value.v = load { ptr, i64, i64 }, ptr %a.v
  store { ptr, i64, i64 } %take.value.v, ptr %take.slot.v
  call void @keep__pruv_body(ptr %result.buf, ptr %take.slot.v)
  %result.value = load { ptr, i64, i64 }, ptr %result.buf
  store { ptr, i64, i64 } %result.value, ptr %out
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define void @pruv_abi_keep__typed(ptr %a.v, ptr %out) alwaysinline {
entry:
  %result.buf = alloca { ptr, i64, i64 }
  call void @keep__pruv_body(ptr %result.buf, ptr %a.v)
  %result.value = load { ptr, i64, i64 }, ptr %result.buf
  store { ptr, i64, i64 } %result.value, ptr %out
  ret void
}

define internal i64 @checked__pruv_body(ptr noundef noalias %p.a, ptr noundef noalias %p.b) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.b
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  call void @pruv_vdrop__bool(ptr %p.b)
  call void @pruv_vdrop__i64(ptr %p.a)
  ret i64 %t2
}

define internal i64 @checked__pruv_entry(ptr noundef noalias %p.a, ptr noundef noalias %p.b) alwaysinline {
entry:
  %req.budget = alloca i64
  %fail.a0.ptr = alloca ptr
  %fail.a1.ptr = alloca ptr
  br label %start
start:
  store i64 1073741824, ptr %req.budget
  %t1 = getelementptr inbounds { ptr, i64, i64 }, ptr %p.a, i32 0, i32 1
  %t2 = load i64, ptr %t1
  %t3 = zext i64 %t2 to i128
  %t4 = icmp sgt i128 %t3, 0
  br i1 %t4, label %ok.1, label %fail.2
fail.2:
  store ptr @.str.4, ptr %fail.a0.ptr
  store ptr @.str.5, ptr %fail.a1.ptr
  br label %failpad.3
failpad.3:
  call void @pruv_vdrop__i64(ptr %p.a)
  call void @pruv_vdrop__bool(ptr %p.b)
  %t5 = load ptr, ptr %fail.a0.ptr
  %t6 = load ptr, ptr %fail.a1.ptr
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr %t5, ptr %t6)
  unreachable
ok.1:
  %t7 = call i64 @checked__pruv_body(ptr %p.a, ptr %p.b)
  ret i64 %t7
}

define i64 @pruv_abi_checked(ptr %a.a, ptr %a.b) {
entry:
  call void @pruv_owned_check_v1(ptr %a.a, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.b, i64 1, i64 1)
  %buf.a = load ptr, ptr %a.a
  %cap.ptr.a = getelementptr { ptr, i64, i64 }, ptr %a.a, i32 0, i32 2
  %cap.a = load i64, ptr %cap.ptr.a
  %buf.b = load ptr, ptr %a.b
  %cap.ptr.b = getelementptr { ptr, i64, i64 }, ptr %a.b, i32 0, i32 2
  %cap.b = load i64, ptr %cap.ptr.b
  %v.b = load { ptr, i64, i64 }, ptr %a.b
  %d.b = extractvalue { ptr, i64, i64 } %v.b, 0
  %n.b = extractvalue { ptr, i64, i64 } %v.b, 1
  call void @pruv_check_bool(ptr %d.b, i64 %n.b)
  %ov.0 = call i1 @pruv_overlap(ptr %buf.a, i64 %cap.a, i64 8, ptr %buf.b, i64 %cap.b, i64 1)
  br i1 %ov.0, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.4, ptr @.str.6)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.a = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.a, ptr %a.a, i64 8)
  %handoff.slot.b = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.b, ptr %a.b, i64 1)
  %take.slot.a = alloca { ptr, i64, i64 }
  %take.value.a = load { ptr, i64, i64 }, ptr %a.a
  store { ptr, i64, i64 } %take.value.a, ptr %take.slot.a
  %take.slot.b = alloca { ptr, i64, i64 }
  %take.value.b = load { ptr, i64, i64 }, ptr %a.b
  store { ptr, i64, i64 } %take.value.b, ptr %take.slot.b
  %r = call i64 @checked__pruv_entry(ptr %take.slot.a, ptr %take.slot.b)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define i64 @pruv_abi_checked__typed(ptr %a.a, ptr %a.b) alwaysinline {
entry:
  %buf.a = load ptr, ptr %a.a
  %cap.ptr.a = getelementptr { ptr, i64, i64 }, ptr %a.a, i32 0, i32 2
  %cap.a = load i64, ptr %cap.ptr.a
  %buf.b = load ptr, ptr %a.b
  %cap.ptr.b = getelementptr { ptr, i64, i64 }, ptr %a.b, i32 0, i32 2
  %cap.b = load i64, ptr %cap.ptr.b
  %v.b = load { ptr, i64, i64 }, ptr %a.b
  %d.b = extractvalue { ptr, i64, i64 } %v.b, 0
  %n.b = extractvalue { ptr, i64, i64 } %v.b, 1
  %r = call i64 @checked__pruv_entry(ptr %a.a, ptr %a.b)
  ret i64 %r
}

define internal void @made__pruv_body(ptr noundef %out) alwaysinline {
entry:
  %g0 = alloca i64
  %sp1 = alloca { ptr, i64, i64 }
  br label %start
start:
  store i64 73, ptr %g0
  store { ptr, i64, i64 } zeroinitializer, ptr %sp1
  call void @pruv_vpush__i64(ptr %sp1, ptr %g0)
  %t1 = load { ptr, i64, i64 }, ptr %sp1
  store { ptr, i64, i64 } %t1, ptr %out
  ret void
}

define void @pruv_abi_made(ptr %out) {
entry:
  %result.buf = alloca { ptr, i64, i64 }
  call void @made__pruv_body(ptr %result.buf)
  %result.value = load { ptr, i64, i64 }, ptr %result.buf
  store { ptr, i64, i64 } %result.value, ptr %out
  ret void
}

define void @pruv_abi_made__typed(ptr %out) alwaysinline {
entry:
  %result.buf = alloca { ptr, i64, i64 }
  call void @made__pruv_body(ptr %result.buf)
  %result.value = load { ptr, i64, i64 }, ptr %result.buf
  store { ptr, i64, i64 } %result.value, ptr %out
  ret void
}

define internal i64 @sum__pruv_body(ptr noundef nocapture readonly %p.v) alwaysinline {
entry:
  %l0.s.a = alloca i64
  %l1.__pruv_for_end_4294967319_5.a = alloca i64
  %l2.__pruv_for_i_4294967319_5.a = alloca i64
  %l3.x.a = alloca i64
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  store i64 0, ptr %l0.s.a
  br i1 true, label %then.1, label %endif.2
then.1:
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  store i64 %t2, ptr %l1.__pruv_for_end_4294967319_5.a
  store i64 0, ptr %l2.__pruv_for_i_4294967319_5.a
  br label %wcond.3
wcond.3:
  %t3 = load i64, ptr %l2.__pruv_for_i_4294967319_5.a
  %t4 = load i64, ptr %l1.__pruv_for_end_4294967319_5.a
  %t5 = icmp slt i64 %t3, %t4
  br i1 %t5, label %wbody.4, label %wend.5
wbody.4:
  %t6 = load i64, ptr %l2.__pruv_for_i_4294967319_5.a
  %t7 = extractvalue { ptr, i64, i64 } %t1, 0
  %t8 = extractvalue { ptr, i64, i64 } %t1, 1
  %t9 = extractvalue { ptr, i64, i64 } %t1, 2
  %t10 = getelementptr inbounds i64, ptr %t7, i64 %t6
  %t11 = load i64, ptr %t10
  store i64 %t11, ptr %l3.x.a
  %t12 = load i64, ptr %l0.s.a
  %t13 = load i64, ptr %l3.x.a
  %t14 = add i64 %t12, %t13
  store i64 %t14, ptr %l0.s.a
  %t15 = load i64, ptr %l2.__pruv_for_i_4294967319_5.a
  %t16 = add nsw i64 %t15, 1
  store i64 %t16, ptr %l2.__pruv_for_i_4294967319_5.a
  br label %wcond.3
wend.5:
  br label %endif.2
endif.2:
  %t17 = load i64, ptr %l0.s.a
  ret i64 %t17
}

define i64 @pruv_abi_sum(ptr %a.v) {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 8, i64 8)
  %r = call i64 @sum__pruv_body(ptr %a.v)
  ret i64 %r
}

define i64 @pruv_abi_sum__typed(ptr %a.v) alwaysinline {
entry:
  %r = call i64 @sum__pruv_body(ptr %a.v)
  ret i64 %r
}

define internal void @keep_bits__pruv_body(ptr noundef %out, ptr noundef noalias %p.v) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  store { ptr, i64, i64 } zeroinitializer, ptr %p.v
  call void @pruv_vdrop__bool(ptr %p.v)
  store { ptr, i64, i64 } %t1, ptr %out
  ret void
}

define void @pruv_abi_keep_bits(ptr %a.v, ptr %out) {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 1, i64 1)
  %v.v = load { ptr, i64, i64 }, ptr %a.v
  %d.v = extractvalue { ptr, i64, i64 } %v.v, 0
  %n.v = extractvalue { ptr, i64, i64 } %v.v, 1
  call void @pruv_check_bool(ptr %d.v, i64 %n.v)
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.v = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.v, ptr %a.v, i64 1)
  %result.buf = alloca { ptr, i64, i64 }
  %take.slot.v = alloca { ptr, i64, i64 }
  %take.value.v = load { ptr, i64, i64 }, ptr %a.v
  store { ptr, i64, i64 } %take.value.v, ptr %take.slot.v
  call void @keep_bits__pruv_body(ptr %result.buf, ptr %take.slot.v)
  %result.value = load { ptr, i64, i64 }, ptr %result.buf
  store { ptr, i64, i64 } %result.value, ptr %out
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define void @pruv_abi_keep_bits__typed(ptr %a.v, ptr %out) alwaysinline {
entry:
  %v.v = load { ptr, i64, i64 }, ptr %a.v
  %d.v = extractvalue { ptr, i64, i64 } %v.v, 0
  %n.v = extractvalue { ptr, i64, i64 } %v.v, 1
  %result.buf = alloca { ptr, i64, i64 }
  call void @keep_bits__pruv_body(ptr %result.buf, ptr %a.v)
  %result.value = load { ptr, i64, i64 }, ptr %result.buf
  store { ptr, i64, i64 } %result.value, ptr %out
  ret void
}

define internal i64 @checked_bits__pruv_body(ptr noundef nocapture readonly %p.v) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  call void @pruv_print_i64(i64 91)
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  ret i64 %t2
}

define internal i64 @checked_bits__pruv_entry(ptr noundef nocapture readonly %p.v) alwaysinline {
entry:
  %req.budget = alloca i64
  br label %start
start:
  store i64 1073741824, ptr %req.budget
  %t1 = getelementptr inbounds { ptr, i64, i64 }, ptr %p.v, i32 0, i32 1
  %t2 = load i64, ptr %t1
  %t3 = zext i64 %t2 to i128
  %t4 = icmp eq i128 %t3, 0
  br i1 %t4, label %ok.1, label %fail.2
fail.2:
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr @.str.7, ptr @.str.8)
  unreachable
ok.1:
  %t5 = call i64 @checked_bits__pruv_body(ptr %p.v)
  ret i64 %t5
}

define i64 @pruv_abi_checked_bits(ptr %a.v) {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 1, i64 1)
  %v.v = load { ptr, i64, i64 }, ptr %a.v
  %d.v = extractvalue { ptr, i64, i64 } %v.v, 0
  %n.v = extractvalue { ptr, i64, i64 } %v.v, 1
  call void @pruv_check_bool(ptr %d.v, i64 %n.v)
  %r = call i64 @checked_bits__pruv_entry(ptr %a.v)
  ret i64 %r
}

define i64 @pruv_abi_checked_bits__typed(ptr %a.v) alwaysinline {
entry:
  %v.v = load { ptr, i64, i64 }, ptr %a.v
  %d.v = extractvalue { ptr, i64, i64 } %v.v, 0
  %n.v = extractvalue { ptr, i64, i64 } %v.v, 1
  %r = call i64 @checked_bits__pruv_entry(ptr %a.v)
  ret i64 %r
}

define internal void @pruv_vdrop__bool(ptr %v) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  %t5 = icmp ne i64 %t4, 0
  br i1 %t5, label %vfree.1, label %vdone.2
vfree.1:
  %t6 = getelementptr i8, ptr null, i32 1
  %t7 = ptrtoint ptr %t6 to i64
  %t8 = getelementptr { i8, i8 }, ptr null, i32 0, i32 1
  %t9 = ptrtoint ptr %t8 to i64
  %t10 = mul i64 %t4, %t7
  call void @pruv_handoff_update(ptr %t2, ptr null, i64 0)
  call void @pruv_node_free_v1(ptr %t2, i64 %t10, i64 %t9)
  br label %vdone.2
vdone.2:
  ret void
}

define internal void @pruv_vclone__bool(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %src
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  %t5 = icmp eq i64 %t3, 0
  br i1 %t5, label %vempty.1, label %vcopy.2
vempty.1:
  store { ptr, i64, i64 } zeroinitializer, ptr %dst
  ret void
vcopy.2:
  %t6 = getelementptr i8, ptr null, i32 1
  %t7 = ptrtoint ptr %t6 to i64
  %t8 = getelementptr { i8, i8 }, ptr null, i32 0, i32 1
  %t9 = ptrtoint ptr %t8 to i64
  %t10 = mul i64 %t3, %t7
  %t11 = call ptr @pruv_node_realloc_v1(ptr null, i64 0, i64 %t10, i64 %t9)
  call void @llvm.memcpy.p0.p0.i64(ptr %t11, ptr %t2, i64 %t10, i1 false)
  %t12 = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %t11, 0
  %t13 = insertvalue { ptr, i64, i64 } %t12, i64 %t3, 1
  %t14 = insertvalue { ptr, i64, i64 } %t13, i64 %t3, 2
  store { ptr, i64, i64 } %t14, ptr %dst
  ret void
}

define internal void @pruv_vpush__bool(ptr %v, ptr %x) {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  %t5 = icmp ult i64 %t3, 1099511627776
  br i1 %t5, label %ok.1, label %fail.2
fail.2:
  call void @pruv_vdrop__bool(ptr %v)
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_vec_push_v1(i64 0)
  unreachable
ok.1:
  %t6 = icmp eq i64 %t3, %t4
  br i1 %t6, label %vgrow.3, label %vpush.4
vgrow.3:
  %t7 = icmp eq i64 %t4, 0
  %t8 = mul i64 %t4, 2
  %t9 = icmp ugt i64 %t8, 1099511627776
  %t10 = select i1 %t9, i64 1099511627776, i64 %t8
  %t11 = select i1 %t7, i64 4, i64 %t10
  %t12 = getelementptr i8, ptr null, i32 1
  %t13 = ptrtoint ptr %t12 to i64
  %t14 = getelementptr { i8, i8 }, ptr null, i32 0, i32 1
  %t15 = ptrtoint ptr %t14 to i64
  %t16 = call { i64, i1 } @llvm.umul.with.overflow.i64(i64 %t11, i64 %t13)
  %t17 = extractvalue { i64, i1 } %t16, 0
  %t18 = extractvalue { i64, i1 } %t16, 1
  br i1 %t18, label %fail.6, label %ok.5
fail.6:
  call void @pruv_vdrop__bool(ptr %v)
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)
  unreachable
ok.5:
  %t19 = mul i64 %t4, %t13
  %t20 = call ptr @pruv_handoff_take(ptr %t2)
  %t21 = call ptr @pruv_node_realloc_v1(ptr %t2, i64 %t19, i64 %t17, i64 %t15)
  call void @pruv_handoff_put(ptr %t20, ptr %t21, i64 %t17)
  store ptr %t21, ptr %v
  %t22 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 2
  store i64 %t11, ptr %t22
  br label %vpush.4
vpush.4:
  %t23 = phi ptr [ %t2, %ok.1 ], [ %t21, %ok.5 ]
  %t24 = getelementptr inbounds i8, ptr %t23, i64 %t3
  %t25 = load i8, ptr %x
  store i8 %t25, ptr %t24
  %t26 = add i64 %t3, 1
  %t27 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 1
  store i64 %t26, ptr %t27
  ret void
}

define internal void @pruv_vdrop__i64(ptr %v) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  %t5 = icmp ne i64 %t4, 0
  br i1 %t5, label %vfree.1, label %vdone.2
vfree.1:
  %t6 = getelementptr i64, ptr null, i32 1
  %t7 = ptrtoint ptr %t6 to i64
  %t8 = getelementptr { i8, i64 }, ptr null, i32 0, i32 1
  %t9 = ptrtoint ptr %t8 to i64
  %t10 = mul i64 %t4, %t7
  call void @pruv_handoff_update(ptr %t2, ptr null, i64 0)
  call void @pruv_node_free_v1(ptr %t2, i64 %t10, i64 %t9)
  br label %vdone.2
vdone.2:
  ret void
}

define internal void @pruv_vclone__i64(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %src
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  %t5 = icmp eq i64 %t3, 0
  br i1 %t5, label %vempty.1, label %vcopy.2
vempty.1:
  store { ptr, i64, i64 } zeroinitializer, ptr %dst
  ret void
vcopy.2:
  %t6 = getelementptr i64, ptr null, i32 1
  %t7 = ptrtoint ptr %t6 to i64
  %t8 = getelementptr { i8, i64 }, ptr null, i32 0, i32 1
  %t9 = ptrtoint ptr %t8 to i64
  %t10 = mul i64 %t3, %t7
  %t11 = call ptr @pruv_node_realloc_v1(ptr null, i64 0, i64 %t10, i64 %t9)
  call void @llvm.memcpy.p0.p0.i64(ptr %t11, ptr %t2, i64 %t10, i1 false)
  %t12 = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %t11, 0
  %t13 = insertvalue { ptr, i64, i64 } %t12, i64 %t3, 1
  %t14 = insertvalue { ptr, i64, i64 } %t13, i64 %t3, 2
  store { ptr, i64, i64 } %t14, ptr %dst
  ret void
}

define internal void @pruv_vpush__i64(ptr %v, ptr %x) {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  %t5 = icmp ult i64 %t3, 1099511627776
  br i1 %t5, label %ok.1, label %fail.2
fail.2:
  call void @pruv_vdrop__i64(ptr %v)
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_vec_push_v1(i64 0)
  unreachable
ok.1:
  %t6 = icmp eq i64 %t3, %t4
  br i1 %t6, label %vgrow.3, label %vpush.4
vgrow.3:
  %t7 = icmp eq i64 %t4, 0
  %t8 = mul i64 %t4, 2
  %t9 = icmp ugt i64 %t8, 1099511627776
  %t10 = select i1 %t9, i64 1099511627776, i64 %t8
  %t11 = select i1 %t7, i64 4, i64 %t10
  %t12 = getelementptr i64, ptr null, i32 1
  %t13 = ptrtoint ptr %t12 to i64
  %t14 = getelementptr { i8, i64 }, ptr null, i32 0, i32 1
  %t15 = ptrtoint ptr %t14 to i64
  %t16 = call { i64, i1 } @llvm.umul.with.overflow.i64(i64 %t11, i64 %t13)
  %t17 = extractvalue { i64, i1 } %t16, 0
  %t18 = extractvalue { i64, i1 } %t16, 1
  br i1 %t18, label %fail.6, label %ok.5
fail.6:
  call void @pruv_vdrop__i64(ptr %v)
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)
  unreachable
ok.5:
  %t19 = mul i64 %t4, %t13
  %t20 = call ptr @pruv_handoff_take(ptr %t2)
  %t21 = call ptr @pruv_node_realloc_v1(ptr %t2, i64 %t19, i64 %t17, i64 %t15)
  call void @pruv_handoff_put(ptr %t20, ptr %t21, i64 %t17)
  store ptr %t21, ptr %v
  %t22 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 2
  store i64 %t11, ptr %t22
  br label %vpush.4
vpush.4:
  %t23 = phi ptr [ %t2, %ok.1 ], [ %t21, %ok.5 ]
  %t24 = getelementptr inbounds i64, ptr %t23, i64 %t3
  %t25 = load i64, ptr %x
  store i64 %t25, ptr %t24
  %t26 = add i64 %t3, 1
  %t27 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 1
  store i64 %t26, ptr %t27
  ret void
}
declare void @pruv_panic_vec_push_v1(i64) noreturn cold nounwind
