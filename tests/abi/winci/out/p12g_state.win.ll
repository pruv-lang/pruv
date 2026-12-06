target datalayout = "e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
target triple = "x86_64-pc-windows-msvc"

@.str.0 = private unnamed_addr constant [22 x i8] c"division by zero in /\00"
@.str.1 = private unnamed_addr constant [19 x i8] c"i128 overflow in /\00"
@.str.2 = private unnamed_addr constant [22 x i8] c"division by zero in %\00"
@.str.3 = private unnamed_addr constant [19 x i8] c"i128 overflow in %\00"
@.str.4 = private unnamed_addr constant [13 x i8] c"longer title\00"
@.str.5 = private unnamed_addr constant [65 x i8] c"pruv: foreign requires violated: string_from: len(text) <= 2^40\0A\00"
@.str.6 = private unnamed_addr constant [21 x i8] c"data of owned buffer\00"
@.str.7 = private unnamed_addr constant [14 x i8] c"crate::update\00"
@.str.8 = private unnamed_addr constant [41 x i8] c"inout argument overlaps another argument\00"
@.str.9 = private unnamed_addr constant [12 x i8] c"crate::read\00"
@.str.10 = private unnamed_addr constant [13 x i8] c"array length\00"
@.str.11 = private unnamed_addr constant [13 x i8] c"crate::other\00"
@.str.12 = private unnamed_addr constant [15 x i8] c"crate::checked\00"
@.str.13 = private unnamed_addr constant [14 x i8] c"(len(v) == 0)\00"
@.str.14 = private unnamed_addr constant [15 x i8] c"crate::records\00"

%pruv_t_State = type { i8, i16, i32, i1, i64, { ptr, i64, i64 }, { ptr, i64, i64 } }
%pruv_t_Item = type { { ptr, i64, i64 } }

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
define internal noalias ptr @pruv_alloc_u8(i64 %n, i64 %v) alwaysinline nounwind {
entry:
  %e = icmp sle i64 %n, 0
  br i1 %e, label %none, label %chk
none:
  ret ptr null
chk:
  %big = icmp ugt i64 %n, 1099511627776
  br i1 %big, label %fail, label %ok
fail:
  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)
  unreachable
ok:
  %z = icmp eq i64 %v, 0
  br i1 %z, label %zero, label %fill
zero:
  %p = call ptr @pruv_raw_alloc_zeroed_v3(i64 %n, i64 1, i64 1)
  ret ptr %p
fill:
  %q = call ptr @pruv_raw_alloc_v3(i64 %n, i64 1, i64 1)
  %b = trunc i64 %v to i8
  call void @llvm.memset.p0.i64(ptr %q, i8 %b, i64 %n, i1 false)
  ret ptr %q
}
define internal noalias ptr @pruv_copy_v2(ptr nocapture readonly %s, i64 %n, i64 %sz, i64 %al) alwaysinline nounwind {
entry:
  %e = icmp sle i64 %n, 0
  br i1 %e, label %none, label %chk
none:
  ret ptr null
chk:
  %big = icmp ugt i64 %n, 1099511627776
  br i1 %big, label %fail, label %ok
fail:
  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)
  unreachable
ok:
  %q = call ptr @pruv_raw_alloc_v3(i64 %n, i64 %sz, i64 %al)
  %b = mul nuw nsw i64 %n, %sz
  call void @llvm.memcpy.p0.p0.i64(ptr %q, ptr %s, i64 %b, i1 false)
  ret ptr %q
}
declare void @pruv_free_v2(ptr nocapture, i64, i64, i64) nounwind memory(argmem: readwrite, inaccessiblemem: readwrite)
declare void @pruv_panic_elem(i64, ptr) noreturn cold nounwind
define internal void @pruv_free_v2_nn(ptr %p, i64 %n, i64 %s, i64 %a) alwaysinline nounwind {
entry:
  %z = icmp eq ptr %p, null
  br i1 %z, label %done, label %do
do:
  call void @pruv_free_v2(ptr %p, i64 %n, i64 %s, i64 %a)
  br label %done
done:
  ret void
}
declare void @pruv_check_bool(ptr nocapture readonly, i64) nounwind
declare i32 @pruv_str_boundary(ptr nocapture readonly, i64, i64) nounwind willreturn memory(argmem: read)
declare noalias ptr @pruv_substr(ptr nocapture readonly, i64, i64, i64) nounwind
declare void @pruv_panic_slice(ptr, i64, i64, i64) noreturn cold nounwind
declare void @pruv_check_utf8(ptr nocapture readonly, i64) nounwind
declare void @pruv_panic_repr(i64, ptr) noreturn cold nounwind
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

define internal void @pruv_handoff_update(ptr %old, ptr %new, i64 %bytes) {
entry:
  %first = load ptr, ptr @pruv_handoffs
  %fresh = icmp eq ptr %old, null
  br i1 %fresh, label %done, label %loop
loop:
  %r = phi ptr [ %first, %entry ], [ %prev, %next ]
  %end = icmp eq ptr %r, null
  br i1 %end, label %done, label %check
check:
  %slot = getelementptr %pruv.handoff, ptr %r, i32 0, i32 1
  %data = load ptr, ptr %slot
  %same = icmp eq ptr %old, %data
  br i1 %same, label %found, label %next
next:
  %prev = load ptr, ptr %r
  br label %loop
found:
  store ptr %new, ptr %slot
  %n = getelementptr %pruv.handoff, ptr %r, i32 0, i32 2
  store i64 %bytes, ptr %n
  br label %done
done:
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
  call void @pruv_panic_undefined(ptr @.str.3)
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
  ret i128 %rr
}

define internal i64 @update__pruv_body(ptr noalias nocapture %p.st) alwaysinline {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_State, ptr %p.st, i32 0, i32 0
  store i8 241, ptr %t1
  %t2 = getelementptr inbounds %pruv_t_State, ptr %p.st, i32 0, i32 1
  store i16 -2049, ptr %t2
  %t3 = getelementptr inbounds %pruv_t_State, ptr %p.st, i32 0, i32 2
  store i32 305419896, ptr %t3
  %t4 = getelementptr inbounds %pruv_t_State, ptr %p.st, i32 0, i32 3
  store i1 false, ptr %t4
  %t5 = getelementptr inbounds %pruv_t_State, ptr %p.st, i32 0, i32 4
  store i64 19, ptr %t5
  %t6 = icmp ule i64 12, 1099511627776
  br i1 %t6, label %ok.1, label %fail.2
fail.2:
  call void @pruv_handoff_cleanup()
  call void @pruv_string_stop(ptr @.str.5, i32 64)
  unreachable
ok.1:
  %t7 = call ptr @pruv_copy_v2(ptr @.str.4, i64 12, i64 1, i64 1)
  %t8 = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %t7, 0
  %t9 = insertvalue { ptr, i64, i64 } %t8, i64 12, 1
  %t10 = insertvalue { ptr, i64, i64 } %t9, i64 12, 2
  %t11 = getelementptr inbounds %pruv_t_State, ptr %p.st, i32 0, i32 5
  call void @pruv_vdrop__u8(ptr %t11)
  store { ptr, i64, i64 } %t10, ptr %t11
  %t12 = load %pruv_t_State, ptr %p.st
  %t13 = extractvalue %pruv_t_State %t12, 4
  ret i64 %t13
}

define i64 @pruv_abi_update(ptr %a.st) {
entry:
  %null.st = icmp eq ptr %a.st, null
  br i1 %null.st, label %null.st.bad, label %null.st.ok
null.st.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.6)
  unreachable
null.st.ok:
  %state.st.3 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 3
  %state.st.5 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 5
  call void @pruv_owned_check_v1(ptr %state.st.5, i64 1, i64 1)
  %state.st.5.buf = load ptr, ptr %state.st.5
  %state.st.5.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.5, i32 0, i32 2
  %state.st.5.cap = load i64, ptr %state.st.5.cp
  %state.st.6 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 6
  call void @pruv_owned_check_v1(ptr %state.st.6, i64 1, i64 1)
  %state.st.6.buf = load ptr, ptr %state.st.6
  %state.st.6.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.6, i32 0, i32 2
  %state.st.6.cap = load i64, ptr %state.st.6.cp
  call void @pruv_check_bool(ptr %state.st.3, i64 1)
  %state.st.5.v = load { ptr, i64, i64 }, ptr %state.st.5
  %state.st.5.d = extractvalue { ptr, i64, i64 } %state.st.5.v, 0
  %state.st.5.n = extractvalue { ptr, i64, i64 } %state.st.5.v, 1
  call void @pruv_check_utf8(ptr %state.st.5.d, i64 %state.st.5.n)
  %ov.0 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  br i1 %ov.or.2, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.7, ptr @.str.8)
  unreachable
ovl.ok:
  %r = call i64 @update__pruv_body(ptr %a.st)
  ret i64 %r
}

define i64 @pruv_abi_update__typed(ptr %a.st) alwaysinline {
entry:
  %null.st = icmp eq ptr %a.st, null
  br i1 %null.st, label %null.st.bad, label %null.st.ok
null.st.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.6)
  unreachable
null.st.ok:
  %state.st.3 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 3
  %state.st.5 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 5
  call void @pruv_owned_check_v1(ptr %state.st.5, i64 1, i64 1)
  %state.st.5.buf = load ptr, ptr %state.st.5
  %state.st.5.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.5, i32 0, i32 2
  %state.st.5.cap = load i64, ptr %state.st.5.cp
  %state.st.6 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 6
  call void @pruv_owned_check_v1(ptr %state.st.6, i64 1, i64 1)
  %state.st.6.buf = load ptr, ptr %state.st.6
  %state.st.6.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.6, i32 0, i32 2
  %state.st.6.cap = load i64, ptr %state.st.6.cp
  call void @pruv_check_bool(ptr %state.st.3, i64 1)
  %state.st.5.v = load { ptr, i64, i64 }, ptr %state.st.5
  %state.st.5.d = extractvalue { ptr, i64, i64 } %state.st.5.v, 0
  %state.st.5.n = extractvalue { ptr, i64, i64 } %state.st.5.v, 1
  call void @pruv_check_utf8(ptr %state.st.5.d, i64 %state.st.5.n)
  %ov.0 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  br i1 %ov.or.2, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.7, ptr @.str.8)
  unreachable
ovl.ok:
  %r = call i64 @update__pruv_body(ptr %a.st)
  ret i64 %r
}

define internal i64 @read__pruv_body(ptr noalias nocapture %p.st, ptr noalias nocapture readonly %p.b.a, i64 %p.b.n) alwaysinline {
entry:
  br label %start
start:
  ret i64 %p.b.n
}

define i64 @pruv_abi_read(ptr %a.st, ptr %a.b.a, i64 %a.b.n) {
entry:
  %null.st = icmp eq ptr %a.st, null
  br i1 %null.st, label %null.st.bad, label %null.st.ok
null.st.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.6)
  unreachable
null.st.ok:
  %state.st.3 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 3
  %state.st.5 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 5
  call void @pruv_owned_check_v1(ptr %state.st.5, i64 1, i64 1)
  %state.st.5.buf = load ptr, ptr %state.st.5
  %state.st.5.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.5, i32 0, i32 2
  %state.st.5.cap = load i64, ptr %state.st.5.cp
  %state.st.6 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 6
  call void @pruv_owned_check_v1(ptr %state.st.6, i64 1, i64 1)
  %state.st.6.buf = load ptr, ptr %state.st.6
  %state.st.6.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.6, i32 0, i32 2
  %state.st.6.cap = load i64, ptr %state.st.6.cp
  %ln.p0 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok.0
len.bad.0:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.10)
  unreachable
len.ok.0:
  call void @pruv_check_bool(ptr %state.st.3, i64 1)
  %state.st.5.v = load { ptr, i64, i64 }, ptr %state.st.5
  %state.st.5.d = extractvalue { ptr, i64, i64 } %state.st.5.v, 0
  %state.st.5.n = extractvalue { ptr, i64, i64 } %state.st.5.v, 1
  call void @pruv_check_utf8(ptr %state.st.5.d, i64 %state.st.5.n)
  %ov.0 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.4 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.5 = call i1 @pruv_overlap(ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  %ov.or.5 = or i1 %ov.or.4, %ov.5
  br i1 %ov.or.5, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.9, ptr @.str.8)
  unreachable
ovl.ok:
  %r = call i64 @read__pruv_body(ptr %a.st, ptr %a.b.a, i64 %a.b.n)
  ret i64 %r
}

define i64 @pruv_abi_read__typed(ptr %a.st, ptr %a.b.a, i64 %a.b.n) alwaysinline {
entry:
  %null.st = icmp eq ptr %a.st, null
  br i1 %null.st, label %null.st.bad, label %null.st.ok
null.st.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.6)
  unreachable
null.st.ok:
  %state.st.3 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 3
  %state.st.5 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 5
  call void @pruv_owned_check_v1(ptr %state.st.5, i64 1, i64 1)
  %state.st.5.buf = load ptr, ptr %state.st.5
  %state.st.5.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.5, i32 0, i32 2
  %state.st.5.cap = load i64, ptr %state.st.5.cp
  %state.st.6 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 6
  call void @pruv_owned_check_v1(ptr %state.st.6, i64 1, i64 1)
  %state.st.6.buf = load ptr, ptr %state.st.6
  %state.st.6.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.6, i32 0, i32 2
  %state.st.6.cap = load i64, ptr %state.st.6.cp
  %ln.p0 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok.0
len.bad.0:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.10)
  unreachable
len.ok.0:
  call void @pruv_check_bool(ptr %state.st.3, i64 1)
  %state.st.5.v = load { ptr, i64, i64 }, ptr %state.st.5
  %state.st.5.d = extractvalue { ptr, i64, i64 } %state.st.5.v, 0
  %state.st.5.n = extractvalue { ptr, i64, i64 } %state.st.5.v, 1
  call void @pruv_check_utf8(ptr %state.st.5.d, i64 %state.st.5.n)
  %ov.0 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.4 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.5 = call i1 @pruv_overlap(ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  %ov.or.5 = or i1 %ov.or.4, %ov.5
  br i1 %ov.or.5, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.9, ptr @.str.8)
  unreachable
ovl.ok:
  %r = call i64 @read__pruv_body(ptr %a.st, ptr %a.b.a, i64 %a.b.n)
  ret i64 %r
}

define internal i64 @other__pruv_body(ptr noalias nocapture %p.st, ptr noalias nocapture %p.b.a, i64 %p.b.n) alwaysinline {
entry:
  br label %start
start:
  ret i64 %p.b.n
}

define i64 @pruv_abi_other(ptr %a.st, ptr %a.b.a, i64 %a.b.n) {
entry:
  %null.st = icmp eq ptr %a.st, null
  br i1 %null.st, label %null.st.bad, label %null.st.ok
null.st.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.6)
  unreachable
null.st.ok:
  %state.st.3 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 3
  %state.st.5 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 5
  call void @pruv_owned_check_v1(ptr %state.st.5, i64 1, i64 1)
  %state.st.5.buf = load ptr, ptr %state.st.5
  %state.st.5.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.5, i32 0, i32 2
  %state.st.5.cap = load i64, ptr %state.st.5.cp
  %state.st.6 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 6
  call void @pruv_owned_check_v1(ptr %state.st.6, i64 1, i64 1)
  %state.st.6.buf = load ptr, ptr %state.st.6
  %state.st.6.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.6, i32 0, i32 2
  %state.st.6.cap = load i64, ptr %state.st.6.cp
  %ln.p0 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok.0
len.bad.0:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.10)
  unreachable
len.ok.0:
  call void @pruv_check_bool(ptr %state.st.3, i64 1)
  %state.st.5.v = load { ptr, i64, i64 }, ptr %state.st.5
  %state.st.5.d = extractvalue { ptr, i64, i64 } %state.st.5.v, 0
  %state.st.5.n = extractvalue { ptr, i64, i64 } %state.st.5.v, 1
  call void @pruv_check_utf8(ptr %state.st.5.d, i64 %state.st.5.n)
  %ov.0 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.4 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.5 = call i1 @pruv_overlap(ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  %ov.or.5 = or i1 %ov.or.4, %ov.5
  br i1 %ov.or.5, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.11, ptr @.str.8)
  unreachable
ovl.ok:
  %r = call i64 @other__pruv_body(ptr %a.st, ptr %a.b.a, i64 %a.b.n)
  ret i64 %r
}

define i64 @pruv_abi_other__typed(ptr %a.st, ptr %a.b.a, i64 %a.b.n) alwaysinline {
entry:
  %null.st = icmp eq ptr %a.st, null
  br i1 %null.st, label %null.st.bad, label %null.st.ok
null.st.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.6)
  unreachable
null.st.ok:
  %state.st.3 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 3
  %state.st.5 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 5
  call void @pruv_owned_check_v1(ptr %state.st.5, i64 1, i64 1)
  %state.st.5.buf = load ptr, ptr %state.st.5
  %state.st.5.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.5, i32 0, i32 2
  %state.st.5.cap = load i64, ptr %state.st.5.cp
  %state.st.6 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 6
  call void @pruv_owned_check_v1(ptr %state.st.6, i64 1, i64 1)
  %state.st.6.buf = load ptr, ptr %state.st.6
  %state.st.6.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.6, i32 0, i32 2
  %state.st.6.cap = load i64, ptr %state.st.6.cp
  %ln.p0 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok.0
len.bad.0:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.10)
  unreachable
len.ok.0:
  call void @pruv_check_bool(ptr %state.st.3, i64 1)
  %state.st.5.v = load { ptr, i64, i64 }, ptr %state.st.5
  %state.st.5.d = extractvalue { ptr, i64, i64 } %state.st.5.v, 0
  %state.st.5.n = extractvalue { ptr, i64, i64 } %state.st.5.v, 1
  call void @pruv_check_utf8(ptr %state.st.5.d, i64 %state.st.5.n)
  %ov.0 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.4 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.5 = call i1 @pruv_overlap(ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  %ov.or.5 = or i1 %ov.or.4, %ov.5
  br i1 %ov.or.5, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.11, ptr @.str.8)
  unreachable
ovl.ok:
  %r = call i64 @other__pruv_body(ptr %a.st, ptr %a.b.a, i64 %a.b.n)
  ret i64 %r
}

define internal i64 @checked__pruv_body(ptr noalias nocapture %p.st, ptr %p.v, ptr noalias nocapture readonly %p.b.a, i64 %p.b.n) alwaysinline {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_State, ptr %p.st, i32 0, i32 4
  store i64 9, ptr %t1
  %t2 = load { ptr, i64, i64 }, ptr %p.v
  %t3 = extractvalue { ptr, i64, i64 } %t2, 1
  call void @pruv_vdrop__u8(ptr %p.v)
  ret i64 %t3
}

define internal i64 @checked__pruv_entry(ptr noalias nocapture %p.st, ptr %p.v, ptr noalias nocapture readonly %p.b.a, i64 %p.b.n) alwaysinline {
entry:
  %req.budget = alloca i64
  %fail.a0.ptr = alloca ptr
  %fail.a1.ptr = alloca ptr
  br label %start
start:
  store i64 1073741824, ptr %req.budget
  %t1 = getelementptr inbounds { ptr, i64, i64 }, ptr %p.v, i32 0, i32 1
  %t2 = load i64, ptr %t1
  %t3 = zext i64 %t2 to i128
  %t4 = icmp eq i128 %t3, 0
  br i1 %t4, label %ok.1, label %fail.2
fail.2:
  store ptr @.str.12, ptr %fail.a0.ptr
  store ptr @.str.13, ptr %fail.a1.ptr
  br label %failpad.3
failpad.3:
  call void @pruv_vdrop__u8(ptr %p.v)
  %t5 = load ptr, ptr %fail.a0.ptr
  %t6 = load ptr, ptr %fail.a1.ptr
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr %t5, ptr %t6)
  unreachable
ok.1:
  %t7 = call i64 @checked__pruv_body(ptr %p.st, ptr %p.v, ptr %p.b.a, i64 %p.b.n)
  ret i64 %t7
}

define i64 @pruv_abi_checked(ptr %a.st, ptr %a.v, ptr %a.b.a, i64 %a.b.n) {
entry:
  %null.st = icmp eq ptr %a.st, null
  br i1 %null.st, label %null.st.bad, label %null.st.ok
null.st.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.6)
  unreachable
null.st.ok:
  %state.st.3 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 3
  %state.st.5 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 5
  call void @pruv_owned_check_v1(ptr %state.st.5, i64 1, i64 1)
  %state.st.5.buf = load ptr, ptr %state.st.5
  %state.st.5.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.5, i32 0, i32 2
  %state.st.5.cap = load i64, ptr %state.st.5.cp
  %state.st.6 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 6
  call void @pruv_owned_check_v1(ptr %state.st.6, i64 1, i64 1)
  %state.st.6.buf = load ptr, ptr %state.st.6
  %state.st.6.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.6, i32 0, i32 2
  %state.st.6.cap = load i64, ptr %state.st.6.cp
  call void @pruv_owned_check_v1(ptr %a.v, i64 1, i64 1)
  %ln.p0 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok.0
len.bad.0:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.10)
  unreachable
len.ok.0:
  call void @pruv_check_bool(ptr %state.st.3, i64 1)
  %state.st.5.v = load { ptr, i64, i64 }, ptr %state.st.5
  %state.st.5.d = extractvalue { ptr, i64, i64 } %state.st.5.v, 0
  %state.st.5.n = extractvalue { ptr, i64, i64 } %state.st.5.v, 1
  call void @pruv_check_utf8(ptr %state.st.5.d, i64 %state.st.5.n)
  %v.v = load { ptr, i64, i64 }, ptr %a.v
  %d.v = extractvalue { ptr, i64, i64 } %v.v, 0
  %n.v = extractvalue { ptr, i64, i64 } %v.v, 1
  call void @pruv_check_utf8(ptr %d.v, i64 %n.v)
  %buf.v = load ptr, ptr %a.v
  %cap.ptr.v = getelementptr { ptr, i64, i64 }, ptr %a.v, i32 0, i32 2
  %cap.v = load i64, ptr %cap.ptr.v
  %ov.0 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %a.v, i64 24, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %buf.v, i64 %cap.v, i64 1)
  %ov.4 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.5 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.6 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %a.v, i64 24, i64 1)
  %ov.7 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %buf.v, i64 %cap.v, i64 1)
  %ov.8 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.9 = call i1 @pruv_overlap(ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1, ptr %a.v, i64 24, i64 1)
  %ov.10 = call i1 @pruv_overlap(ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1, ptr %buf.v, i64 %cap.v, i64 1)
  %ov.11 = call i1 @pruv_overlap(ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  %ov.or.5 = or i1 %ov.or.4, %ov.5
  %ov.or.6 = or i1 %ov.or.5, %ov.6
  %ov.or.7 = or i1 %ov.or.6, %ov.7
  %ov.or.8 = or i1 %ov.or.7, %ov.8
  %ov.or.9 = or i1 %ov.or.8, %ov.9
  %ov.or.10 = or i1 %ov.or.9, %ov.10
  %ov.or.11 = or i1 %ov.or.10, %ov.11
  br i1 %ov.or.11, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.12, ptr @.str.8)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.v = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.v, ptr %a.v, i64 1)
  %r = call i64 @checked__pruv_entry(ptr %a.st, ptr %a.v, ptr %a.b.a, i64 %a.b.n)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define i64 @pruv_abi_checked__typed(ptr %a.st, ptr %a.v, ptr %a.b.a, i64 %a.b.n) alwaysinline {
entry:
  %null.st = icmp eq ptr %a.st, null
  br i1 %null.st, label %null.st.bad, label %null.st.ok
null.st.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.6)
  unreachable
null.st.ok:
  %state.st.3 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 3
  %state.st.5 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 5
  call void @pruv_owned_check_v1(ptr %state.st.5, i64 1, i64 1)
  %state.st.5.buf = load ptr, ptr %state.st.5
  %state.st.5.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.5, i32 0, i32 2
  %state.st.5.cap = load i64, ptr %state.st.5.cp
  %state.st.6 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 6
  call void @pruv_owned_check_v1(ptr %state.st.6, i64 1, i64 1)
  %state.st.6.buf = load ptr, ptr %state.st.6
  %state.st.6.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.6, i32 0, i32 2
  %state.st.6.cap = load i64, ptr %state.st.6.cp
  call void @pruv_owned_check_v1(ptr %a.v, i64 1, i64 1)
  %ln.p0 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok.0
len.bad.0:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.10)
  unreachable
len.ok.0:
  call void @pruv_check_bool(ptr %state.st.3, i64 1)
  %state.st.5.v = load { ptr, i64, i64 }, ptr %state.st.5
  %state.st.5.d = extractvalue { ptr, i64, i64 } %state.st.5.v, 0
  %state.st.5.n = extractvalue { ptr, i64, i64 } %state.st.5.v, 1
  call void @pruv_check_utf8(ptr %state.st.5.d, i64 %state.st.5.n)
  %v.v = load { ptr, i64, i64 }, ptr %a.v
  %d.v = extractvalue { ptr, i64, i64 } %v.v, 0
  %n.v = extractvalue { ptr, i64, i64 } %v.v, 1
  call void @pruv_check_utf8(ptr %d.v, i64 %n.v)
  %buf.v = load ptr, ptr %a.v
  %cap.ptr.v = getelementptr { ptr, i64, i64 }, ptr %a.v, i32 0, i32 2
  %cap.v = load i64, ptr %cap.ptr.v
  %ov.0 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %a.v, i64 24, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %buf.v, i64 %cap.v, i64 1)
  %ov.4 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.5 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.6 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %a.v, i64 24, i64 1)
  %ov.7 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %buf.v, i64 %cap.v, i64 1)
  %ov.8 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.9 = call i1 @pruv_overlap(ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1, ptr %a.v, i64 24, i64 1)
  %ov.10 = call i1 @pruv_overlap(ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1, ptr %buf.v, i64 %cap.v, i64 1)
  %ov.11 = call i1 @pruv_overlap(ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  %ov.or.5 = or i1 %ov.or.4, %ov.5
  %ov.or.6 = or i1 %ov.or.5, %ov.6
  %ov.or.7 = or i1 %ov.or.6, %ov.7
  %ov.or.8 = or i1 %ov.or.7, %ov.8
  %ov.or.9 = or i1 %ov.or.8, %ov.9
  %ov.or.10 = or i1 %ov.or.9, %ov.10
  %ov.or.11 = or i1 %ov.or.10, %ov.11
  br i1 %ov.or.11, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.12, ptr @.str.8)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.v = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.v, ptr %a.v, i64 1)
  %r = call i64 @checked__pruv_entry(ptr %a.st, ptr %a.v, ptr %a.b.a, i64 %a.b.n)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define internal i64 @records__pruv_body(ptr noalias nocapture %p.st, ptr nocapture readonly %p.v) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  ret i64 %t2
}

define i64 @pruv_abi_records(ptr %a.st, ptr %a.v) {
entry:
  %null.st = icmp eq ptr %a.st, null
  br i1 %null.st, label %null.st.bad, label %null.st.ok
null.st.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.6)
  unreachable
null.st.ok:
  %state.st.3 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 3
  %state.st.5 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 5
  call void @pruv_owned_check_v1(ptr %state.st.5, i64 1, i64 1)
  %state.st.5.buf = load ptr, ptr %state.st.5
  %state.st.5.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.5, i32 0, i32 2
  %state.st.5.cap = load i64, ptr %state.st.5.cp
  %state.st.6 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 6
  call void @pruv_owned_check_v1(ptr %state.st.6, i64 1, i64 1)
  %state.st.6.buf = load ptr, ptr %state.st.6
  %state.st.6.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.6, i32 0, i32 2
  %state.st.6.cap = load i64, ptr %state.st.6.cp
  call void @pruv_owned_check_v1(ptr %a.v, i64 24, i64 8)
  call void @pruv_check_bool(ptr %state.st.3, i64 1)
  %state.st.5.v = load { ptr, i64, i64 }, ptr %state.st.5
  %state.st.5.d = extractvalue { ptr, i64, i64 } %state.st.5.v, 0
  %state.st.5.n = extractvalue { ptr, i64, i64 } %state.st.5.v, 1
  call void @pruv_check_utf8(ptr %state.st.5.d, i64 %state.st.5.n)
  %d.v = load ptr, ptr %a.v
  %np.v = getelementptr { ptr, i64, i64 }, ptr %a.v, i32 0, i32 1
  %n.v = load i64, ptr %np.v
  br label %scan.start.v
  scan.start.v:
  br label %scan.v
  scan.v:
  %i.v = phi i64 [ 0, %scan.start.v ], [ %next.v, %item.v ]
  %end.v = icmp eq i64 %i.v, %n.v
  br i1 %end.v, label %done.v, label %item.v
  item.v:
  %field.v.0 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 0
  call void @pruv_owned_check_v1(ptr %field.v.0, i64 1, i64 1)
  %field.v.0.v = load { ptr, i64, i64 }, ptr %field.v.0
  %field.v.0.d = extractvalue { ptr, i64, i64 } %field.v.0.v, 0
  %field.v.0.n = extractvalue { ptr, i64, i64 } %field.v.0.v, 1
  call void @pruv_check_utf8(ptr %field.v.0.d, i64 %field.v.0.n)
  %next.v = add i64 %i.v, 1
  br label %scan.v
  done.v:
  %d.overlap.v = load ptr, ptr %a.v
  %np.overlap.v = getelementptr { ptr, i64, i64 }, ptr %a.v, i32 0, i32 1
  %n.overlap.v = load i64, ptr %np.overlap.v
  br label %scan.start.overlap.v
  scan.start.overlap.v:
  br label %scan.overlap.v
  scan.overlap.v:
  %i.overlap.v = phi i64 [ 0, %scan.start.overlap.v ], [ %next.overlap.v, %latch.overlap.v ]
  %end.overlap.v = icmp eq i64 %i.overlap.v, %n.overlap.v
  br i1 %end.overlap.v, label %done.overlap.v, label %item.overlap.v
  item.overlap.v:
  %field.overlap.v.0 = getelementptr %pruv_t_Item, ptr %d.overlap.v, i64 %i.overlap.v, i32 0
  %field.overlap.v.0.ov = load { ptr, i64, i64 }, ptr %field.overlap.v.0
  %field.overlap.v.0.od = extractvalue { ptr, i64, i64 } %field.overlap.v.0.ov, 0
  %field.overlap.v.0.oc = extractvalue { ptr, i64, i64 } %field.overlap.v.0.ov, 2
  %ovf.overlap.v.0.0 = call i1 @pruv_overlap(ptr %field.overlap.v.0.od, i64 %field.overlap.v.0.oc, i64 1, ptr %a.st, i64 72, i64 1)
  br i1 %ovf.overlap.v.0.0, label %ovf.overlap.v.0.0.bad, label %ovf.overlap.v.0.0.ok
  ovf.overlap.v.0.0.bad:
  call void @pruv_panic_requires(ptr @.str.14, ptr @.str.8)
  unreachable
  ovf.overlap.v.0.0.ok:
  %ovf.overlap.v.0.1 = call i1 @pruv_overlap(ptr %field.overlap.v.0.od, i64 %field.overlap.v.0.oc, i64 1, ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1)
  br i1 %ovf.overlap.v.0.1, label %ovf.overlap.v.0.1.bad, label %ovf.overlap.v.0.1.ok
  ovf.overlap.v.0.1.bad:
  call void @pruv_panic_requires(ptr @.str.14, ptr @.str.8)
  unreachable
  ovf.overlap.v.0.1.ok:
  %ovf.overlap.v.0.2 = call i1 @pruv_overlap(ptr %field.overlap.v.0.od, i64 %field.overlap.v.0.oc, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  br i1 %ovf.overlap.v.0.2, label %ovf.overlap.v.0.2.bad, label %ovf.overlap.v.0.2.ok
  ovf.overlap.v.0.2.bad:
  call void @pruv_panic_requires(ptr @.str.14, ptr @.str.8)
  unreachable
  ovf.overlap.v.0.2.ok:
  br label %latch.overlap.v
  latch.overlap.v:
  %next.overlap.v = add i64 %i.overlap.v, 1
  br label %scan.overlap.v
  done.overlap.v:
  %buf.v = load ptr, ptr %a.v
  %cap.ptr.v = getelementptr { ptr, i64, i64 }, ptr %a.v, i32 0, i32 2
  %cap.v = load i64, ptr %cap.ptr.v
  %ov.0 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %a.v, i64 24, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %buf.v, i64 %cap.v, i64 24)
  %ov.4 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.5 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %a.v, i64 24, i64 1)
  %ov.6 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %buf.v, i64 %cap.v, i64 24)
  %ov.7 = call i1 @pruv_overlap(ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1, ptr %a.v, i64 24, i64 1)
  %ov.8 = call i1 @pruv_overlap(ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1, ptr %buf.v, i64 %cap.v, i64 24)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  %ov.or.5 = or i1 %ov.or.4, %ov.5
  %ov.or.6 = or i1 %ov.or.5, %ov.6
  %ov.or.7 = or i1 %ov.or.6, %ov.7
  %ov.or.8 = or i1 %ov.or.7, %ov.8
  br i1 %ov.or.8, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.14, ptr @.str.8)
  unreachable
ovl.ok:
  %r = call i64 @records__pruv_body(ptr %a.st, ptr %a.v)
  ret i64 %r
}

define i64 @pruv_abi_records__typed(ptr %a.st, ptr %a.v) alwaysinline {
entry:
  %null.st = icmp eq ptr %a.st, null
  br i1 %null.st, label %null.st.bad, label %null.st.ok
null.st.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.6)
  unreachable
null.st.ok:
  %state.st.3 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 3
  %state.st.5 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 5
  call void @pruv_owned_check_v1(ptr %state.st.5, i64 1, i64 1)
  %state.st.5.buf = load ptr, ptr %state.st.5
  %state.st.5.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.5, i32 0, i32 2
  %state.st.5.cap = load i64, ptr %state.st.5.cp
  %state.st.6 = getelementptr %pruv_t_State, ptr %a.st, i32 0, i32 6
  call void @pruv_owned_check_v1(ptr %state.st.6, i64 1, i64 1)
  %state.st.6.buf = load ptr, ptr %state.st.6
  %state.st.6.cp = getelementptr { ptr, i64, i64 }, ptr %state.st.6, i32 0, i32 2
  %state.st.6.cap = load i64, ptr %state.st.6.cp
  call void @pruv_owned_check_v1(ptr %a.v, i64 24, i64 8)
  call void @pruv_check_bool(ptr %state.st.3, i64 1)
  %state.st.5.v = load { ptr, i64, i64 }, ptr %state.st.5
  %state.st.5.d = extractvalue { ptr, i64, i64 } %state.st.5.v, 0
  %state.st.5.n = extractvalue { ptr, i64, i64 } %state.st.5.v, 1
  call void @pruv_check_utf8(ptr %state.st.5.d, i64 %state.st.5.n)
  %d.v = load ptr, ptr %a.v
  %np.v = getelementptr { ptr, i64, i64 }, ptr %a.v, i32 0, i32 1
  %n.v = load i64, ptr %np.v
  br label %scan.start.v
  scan.start.v:
  br label %scan.v
  scan.v:
  %i.v = phi i64 [ 0, %scan.start.v ], [ %next.v, %item.v ]
  %end.v = icmp eq i64 %i.v, %n.v
  br i1 %end.v, label %done.v, label %item.v
  item.v:
  %field.v.0 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 0
  call void @pruv_owned_check_v1(ptr %field.v.0, i64 1, i64 1)
  %field.v.0.v = load { ptr, i64, i64 }, ptr %field.v.0
  %field.v.0.d = extractvalue { ptr, i64, i64 } %field.v.0.v, 0
  %field.v.0.n = extractvalue { ptr, i64, i64 } %field.v.0.v, 1
  call void @pruv_check_utf8(ptr %field.v.0.d, i64 %field.v.0.n)
  %next.v = add i64 %i.v, 1
  br label %scan.v
  done.v:
  %d.overlap.v = load ptr, ptr %a.v
  %np.overlap.v = getelementptr { ptr, i64, i64 }, ptr %a.v, i32 0, i32 1
  %n.overlap.v = load i64, ptr %np.overlap.v
  br label %scan.start.overlap.v
  scan.start.overlap.v:
  br label %scan.overlap.v
  scan.overlap.v:
  %i.overlap.v = phi i64 [ 0, %scan.start.overlap.v ], [ %next.overlap.v, %latch.overlap.v ]
  %end.overlap.v = icmp eq i64 %i.overlap.v, %n.overlap.v
  br i1 %end.overlap.v, label %done.overlap.v, label %item.overlap.v
  item.overlap.v:
  %field.overlap.v.0 = getelementptr %pruv_t_Item, ptr %d.overlap.v, i64 %i.overlap.v, i32 0
  %field.overlap.v.0.ov = load { ptr, i64, i64 }, ptr %field.overlap.v.0
  %field.overlap.v.0.od = extractvalue { ptr, i64, i64 } %field.overlap.v.0.ov, 0
  %field.overlap.v.0.oc = extractvalue { ptr, i64, i64 } %field.overlap.v.0.ov, 2
  %ovf.overlap.v.0.0 = call i1 @pruv_overlap(ptr %field.overlap.v.0.od, i64 %field.overlap.v.0.oc, i64 1, ptr %a.st, i64 72, i64 1)
  br i1 %ovf.overlap.v.0.0, label %ovf.overlap.v.0.0.bad, label %ovf.overlap.v.0.0.ok
  ovf.overlap.v.0.0.bad:
  call void @pruv_panic_requires(ptr @.str.14, ptr @.str.8)
  unreachable
  ovf.overlap.v.0.0.ok:
  %ovf.overlap.v.0.1 = call i1 @pruv_overlap(ptr %field.overlap.v.0.od, i64 %field.overlap.v.0.oc, i64 1, ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1)
  br i1 %ovf.overlap.v.0.1, label %ovf.overlap.v.0.1.bad, label %ovf.overlap.v.0.1.ok
  ovf.overlap.v.0.1.bad:
  call void @pruv_panic_requires(ptr @.str.14, ptr @.str.8)
  unreachable
  ovf.overlap.v.0.1.ok:
  %ovf.overlap.v.0.2 = call i1 @pruv_overlap(ptr %field.overlap.v.0.od, i64 %field.overlap.v.0.oc, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  br i1 %ovf.overlap.v.0.2, label %ovf.overlap.v.0.2.bad, label %ovf.overlap.v.0.2.ok
  ovf.overlap.v.0.2.bad:
  call void @pruv_panic_requires(ptr @.str.14, ptr @.str.8)
  unreachable
  ovf.overlap.v.0.2.ok:
  br label %latch.overlap.v
  latch.overlap.v:
  %next.overlap.v = add i64 %i.overlap.v, 1
  br label %scan.overlap.v
  done.overlap.v:
  %buf.v = load ptr, ptr %a.v
  %cap.ptr.v = getelementptr { ptr, i64, i64 }, ptr %a.v, i32 0, i32 2
  %cap.v = load i64, ptr %cap.ptr.v
  %ov.0 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %a.v, i64 24, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %a.st, i64 72, i64 1, ptr %buf.v, i64 %cap.v, i64 24)
  %ov.4 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1)
  %ov.5 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %a.v, i64 24, i64 1)
  %ov.6 = call i1 @pruv_overlap(ptr %state.st.5.buf, i64 %state.st.5.cap, i64 1, ptr %buf.v, i64 %cap.v, i64 24)
  %ov.7 = call i1 @pruv_overlap(ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1, ptr %a.v, i64 24, i64 1)
  %ov.8 = call i1 @pruv_overlap(ptr %state.st.6.buf, i64 %state.st.6.cap, i64 1, ptr %buf.v, i64 %cap.v, i64 24)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  %ov.or.5 = or i1 %ov.or.4, %ov.5
  %ov.or.6 = or i1 %ov.or.5, %ov.6
  %ov.or.7 = or i1 %ov.or.6, %ov.7
  %ov.or.8 = or i1 %ov.or.7, %ov.8
  br i1 %ov.or.8, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.14, ptr @.str.8)
  unreachable
ovl.ok:
  %r = call i64 @records__pruv_body(ptr %a.st, ptr %a.v)
  ret i64 %r
}

define internal void @pruv_drop__State(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_State, ptr %v, i32 0, i32 5
  call void @pruv_vdrop__u8(ptr %t1)
  %t2 = getelementptr inbounds %pruv_t_State, ptr %v, i32 0, i32 6
  %t3 = load { ptr, i64, i64 }, ptr %t2
  %t4 = extractvalue { ptr, i64, i64 } %t3, 0
  %t5 = extractvalue { ptr, i64, i64 } %t3, 1
  %t6 = extractvalue { ptr, i64, i64 } %t3, 2
  call void @pruv_free_v2_nn(ptr %t4, i64 %t6, i64 1, i64 1)
  ret void
}

define internal void @pruv_clone__State(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_State, ptr %src
  store %pruv_t_State %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_State, ptr %src, i32 0, i32 5
  %t3 = getelementptr inbounds %pruv_t_State, ptr %dst, i32 0, i32 5
  call void @pruv_vclone__u8(ptr %t2, ptr %t3)
  %t4 = getelementptr inbounds %pruv_t_State, ptr %src, i32 0, i32 6
  %t5 = getelementptr inbounds %pruv_t_State, ptr %dst, i32 0, i32 6
  %t6 = load { ptr, i64, i64 }, ptr %t4
  %t7 = extractvalue { ptr, i64, i64 } %t6, 0
  %t8 = extractvalue { ptr, i64, i64 } %t6, 1
  %t9 = call ptr @pruv_copy_v2(ptr %t7, i64 %t8, i64 1, i64 1)
  %t10 = insertvalue { ptr, i64, i64 } %t6, ptr %t9, 0
  %t11 = insertvalue { ptr, i64, i64 } %t10, i64 %t8, 2
  store { ptr, i64, i64 } %t11, ptr %t5
  ret void
}

define internal void @pruv_drop__Item(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_Item, ptr %v, i32 0, i32 0
  call void @pruv_vdrop__u8(ptr %t1)
  ret void
}

define internal void @pruv_clone__Item(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Item, ptr %src
  store %pruv_t_Item %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_Item, ptr %src, i32 0, i32 0
  %t3 = getelementptr inbounds %pruv_t_Item, ptr %dst, i32 0, i32 0
  call void @pruv_vclone__u8(ptr %t2, ptr %t3)
  ret void
}

define internal void @pruv_vdrop__u8(ptr %v) alwaysinline {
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

define internal void @pruv_vclone__u8(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load ptr, ptr %src
  %t2 = getelementptr inbounds { ptr, i64, i64 }, ptr %src, i32 0, i32 1
  %t3 = load i64, ptr %t2
  %t4 = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %t1, 0
  %t5 = insertvalue { ptr, i64, i64 } %t4, i64 %t3, 1
  %t6 = extractvalue { ptr, i64, i64 } %t5, 0
  %t7 = extractvalue { ptr, i64, i64 } %t5, 1
  %t8 = extractvalue { ptr, i64, i64 } %t5, 2
  %t9 = icmp eq i64 %t7, 0
  br i1 %t9, label %vempty.1, label %vcopy.2
vempty.1:
  store { ptr, i64, i64 } zeroinitializer, ptr %dst
  ret void
vcopy.2:
  %t10 = getelementptr i8, ptr null, i32 1
  %t11 = ptrtoint ptr %t10 to i64
  %t12 = getelementptr { i8, i8 }, ptr null, i32 0, i32 1
  %t13 = ptrtoint ptr %t12 to i64
  %t14 = mul i64 %t7, %t11
  %t15 = call ptr @pruv_node_realloc_v1(ptr null, i64 0, i64 %t14, i64 %t13)
  call void @llvm.memcpy.p0.p0.i64(ptr %t15, ptr %t6, i64 %t14, i1 false)
  %t16 = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %t15, 0
  %t17 = insertvalue { ptr, i64, i64 } %t16, i64 %t7, 1
  %t18 = insertvalue { ptr, i64, i64 } %t17, i64 %t7, 2
  store { ptr, i64, i64 } %t18, ptr %dst
  ret void
}

declare i32 @_write(i32, ptr, i32)
declare void @pruv_stop_flush_v1()
declare void @exit(i32) noreturn
define internal void @pruv_string_stop(ptr %msg, i32 %len) cold noreturn {
  call void @pruv_stop_flush_v1()
  call i32 @_write(i32 2, ptr %msg, i32 %len)
  call void @exit(i32 101)
  unreachable
}declare void @pruv_panic_vec_push_v1(i64) noreturn cold nounwind
