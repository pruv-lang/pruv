target datalayout = "e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
target triple = "x86_64-pc-windows-msvc"

@.str.0 = private unnamed_addr constant [22 x i8] c"division by zero in /\00"
@.str.1 = private unnamed_addr constant [19 x i8] c"i128 overflow in /\00"
@.str.2 = private unnamed_addr constant [22 x i8] c"division by zero in %\00"
@.str.3 = private unnamed_addr constant [19 x i8] c"i128 overflow in %\00"
@.str.4 = private unnamed_addr constant [10 x i8] c"h\C3\A9llo\E2\86\92\00"
@.str.5 = private unnamed_addr constant [78 x i8] c"pruv: foreign requires violated: string_push_str: len(s) + len(text) <= 2^40\0A\00"
@.str.6 = private unnamed_addr constant [15 x i8] c"crate::checked\00"
@.str.7 = private unnamed_addr constant [14 x i8] c"(len(s) == 0)\00"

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
declare i32 @pruv_str_boundary(ptr nocapture readonly, i64, i64) nounwind willreturn memory(argmem: read)
declare noalias ptr @pruv_substr(ptr nocapture readonly, i64, i64, i64) nounwind
declare void @pruv_panic_slice(ptr, i64, i64, i64) noreturn cold nounwind
declare void @pruv_check_utf8(ptr nocapture readonly, i64) nounwind
declare void @pruv_owned_check_v1(ptr, i64, i64)
declare noalias ptr @pruv_node_alloc_v1(i64, i64) nounwind
declare noalias ptr @pruv_node_realloc_v1(ptr, i64, i64, i64) nounwind
declare void @pruv_node_free_v1(ptr nocapture, i64, i64) nounwind
declare void @pruv_runtime_nodes_v1() nounwind
@pruv_nodes_marker = internal global ptr @pruv_runtime_nodes_v1
@llvm.used = appending global [1 x ptr] [ptr @pruv_nodes_marker], section "llvm.metadata"
declare { i64, i1 } @llvm.umul.with.overflow.i64(i64, i64)
declare i32 @memcmp(ptr nocapture, ptr nocapture, i64) nounwind readonly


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

define internal i64 @length__pruv_body(ptr noundef nocapture readonly %p.s) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.s
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  ret i64 %t2
}

define i64 @pruv_abi_length(ptr %a.s) {
entry:
  call void @pruv_owned_check_v1(ptr %a.s, i64 1, i64 1)
  %v.s = load { ptr, i64, i64 }, ptr %a.s
  %d.s = extractvalue { ptr, i64, i64 } %v.s, 0
  %n.s = extractvalue { ptr, i64, i64 } %v.s, 1
  call void @pruv_check_utf8(ptr %d.s, i64 %n.s)
  %r = call i64 @length__pruv_body(ptr %a.s)
  ret i64 %r
}

define i64 @pruv_abi_length__typed(ptr %a.s) alwaysinline {
entry:
  call void @pruv_owned_check_v1(ptr %a.s, i64 1, i64 1)
  %v.s = load { ptr, i64, i64 }, ptr %a.s
  %d.s = extractvalue { ptr, i64, i64 } %v.s, 0
  %n.s = extractvalue { ptr, i64, i64 } %v.s, 1
  %r = call i64 @length__pruv_body(ptr %a.s)
  ret i64 %r
}

define internal i1 @matches_text__pruv_body(ptr noundef nocapture readonly %p.s) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.s
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  %t5 = icmp eq i64 %t3, 9
  br i1 %t5, label %strcmp.1, label %strdone.2
strcmp.1:
  %t6 = call i32 @memcmp(ptr %t2, ptr @.str.4, i64 9)
  %t7 = icmp eq i32 %t6, 0
  br label %strdone.2
strdone.2:
  %t8 = phi i1 [%t5, %start], [%t7, %strcmp.1]
  ret i1 %t8
}

define i64 @pruv_abi_matches_text(ptr %a.s) {
entry:
  call void @pruv_owned_check_v1(ptr %a.s, i64 1, i64 1)
  %v.s = load { ptr, i64, i64 }, ptr %a.s
  %d.s = extractvalue { ptr, i64, i64 } %v.s, 0
  %n.s = extractvalue { ptr, i64, i64 } %v.s, 1
  call void @pruv_check_utf8(ptr %d.s, i64 %n.s)
  %r = call i1 @matches_text__pruv_body(ptr %a.s)
  %rz = zext i1 %r to i64
  ret i64 %rz
}

define zeroext i1 @pruv_abi_matches_text__typed(ptr %a.s) alwaysinline {
entry:
  call void @pruv_owned_check_v1(ptr %a.s, i64 1, i64 1)
  %v.s = load { ptr, i64, i64 }, ptr %a.s
  %d.s = extractvalue { ptr, i64, i64 } %v.s, 0
  %n.s = extractvalue { ptr, i64, i64 } %v.s, 1
  %r = call i1 @matches_text__pruv_body(ptr %a.s)
  ret i1 %r
}

define internal void @keep__pruv_body(ptr noundef %out, ptr noundef noalias %p.s) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.s
  store { ptr, i64, i64 } zeroinitializer, ptr %p.s
  call void @pruv_vdrop__u8(ptr %p.s)
  store { ptr, i64, i64 } %t1, ptr %out
  ret void
}

define void @pruv_abi_keep(ptr %a.s, ptr %out) {
entry:
  call void @pruv_owned_check_v1(ptr %a.s, i64 1, i64 1)
  %v.s = load { ptr, i64, i64 }, ptr %a.s
  %d.s = extractvalue { ptr, i64, i64 } %v.s, 0
  %n.s = extractvalue { ptr, i64, i64 } %v.s, 1
  call void @pruv_check_utf8(ptr %d.s, i64 %n.s)
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.s = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.s, ptr %a.s, i64 1)
  %result.buf = alloca { ptr, i64, i64 }
  %take.slot.s = alloca { ptr, i64, i64 }
  %take.value.s = load { ptr, i64, i64 }, ptr %a.s
  store { ptr, i64, i64 } %take.value.s, ptr %take.slot.s
  call void @keep__pruv_body(ptr %result.buf, ptr %take.slot.s)
  %result.value = load { ptr, i64, i64 }, ptr %result.buf
  store { ptr, i64, i64 } %result.value, ptr %out
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define void @pruv_abi_keep__typed(ptr %a.s, ptr %out) alwaysinline {
entry:
  call void @pruv_owned_check_v1(ptr %a.s, i64 1, i64 1)
  %v.s = load { ptr, i64, i64 }, ptr %a.s
  %d.s = extractvalue { ptr, i64, i64 } %v.s, 0
  %n.s = extractvalue { ptr, i64, i64 } %v.s, 1
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.s = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.s, ptr %a.s, i64 1)
  %result.buf = alloca { ptr, i64, i64 }
  call void @keep__pruv_body(ptr %result.buf, ptr %a.s)
  %result.value = load { ptr, i64, i64 }, ptr %result.buf
  store { ptr, i64, i64 } %result.value, ptr %out
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define internal void @made__pruv_body(ptr noundef %out) alwaysinline {
entry:
  %sp0 = alloca { ptr, i64, i64 }
  br label %start
start:
  %t1 = extractvalue { ptr, i64, i64 } zeroinitializer, 0
  %t2 = extractvalue { ptr, i64, i64 } zeroinitializer, 1
  %t3 = extractvalue { ptr, i64, i64 } zeroinitializer, 2
  %t4 = add i64 %t2, 9
  %t5 = icmp ule i64 %t4, 1099511627776
  br i1 %t5, label %ok.1, label %fail.2
fail.2:
  store { ptr, i64, i64 } zeroinitializer, ptr %sp0
  call void @pruv_vdrop__u8(ptr %sp0)
  call void @pruv_handoff_cleanup()
  call void @pruv_string_stop(ptr @.str.5, i32 77)
  unreachable
ok.1:
  %t6 = icmp ugt i64 %t4, %t3
  br i1 %t6, label %strgrow.3, label %strready.4
strgrow.3:
  %t7 = mul i64 %t3, 2
  %t8 = icmp ule i64 %t7, 1099511627776
  %t9 = select i1 %t8, i64 %t7, i64 1099511627776
  %t10 = icmp uge i64 %t9, %t4
  %t11 = select i1 %t10, i64 %t9, i64 %t4
  %t12 = icmp ult i64 %t11, 8
  %t13 = select i1 %t12, i64 8, i64 %t11
  %t14 = call ptr @pruv_handoff_take(ptr %t1)
  %t15 = call ptr @pruv_node_realloc_v1(ptr %t1, i64 %t3, i64 %t13, i64 1)
  call void @pruv_handoff_put(ptr %t14, ptr %t15, i64 %t13)
  br label %strready.4
strready.4:
  %t16 = phi ptr [%t1, %ok.1], [%t15, %strgrow.3]
  %t17 = phi i64 [%t3, %ok.1], [%t13, %strgrow.3]
  %t18 = getelementptr inbounds i8, ptr %t16, i64 %t2
  call void @llvm.memcpy.p0.p0.i64(ptr %t18, ptr @.str.4, i64 9, i1 false)
  %t19 = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %t16, 0
  %t20 = insertvalue { ptr, i64, i64 } %t19, i64 %t4, 1
  %t21 = insertvalue { ptr, i64, i64 } %t20, i64 %t17, 2
  store { ptr, i64, i64 } %t21, ptr %out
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

define internal i64 @checked__pruv_body(ptr noundef noalias %p.s, ptr noundef nocapture readonly %p.other) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.other
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  call void @pruv_vdrop__u8(ptr %p.s)
  ret i64 %t2
}

define internal i64 @checked__pruv_entry(ptr noundef noalias %p.s, ptr noundef nocapture readonly %p.other) alwaysinline {
entry:
  %req.budget = alloca i64
  %fail.a0.ptr = alloca ptr
  %fail.a1.ptr = alloca ptr
  br label %start
start:
  store i64 1073741824, ptr %req.budget
  %t1 = getelementptr inbounds { ptr, i64, i64 }, ptr %p.s, i32 0, i32 1
  %t2 = load i64, ptr %t1
  %t3 = zext i64 %t2 to i128
  %t4 = icmp eq i128 %t3, 0
  br i1 %t4, label %ok.1, label %fail.2
fail.2:
  store ptr @.str.6, ptr %fail.a0.ptr
  store ptr @.str.7, ptr %fail.a1.ptr
  br label %failpad.3
failpad.3:
  call void @pruv_vdrop__u8(ptr %p.s)
  %t5 = load ptr, ptr %fail.a0.ptr
  %t6 = load ptr, ptr %fail.a1.ptr
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr %t5, ptr %t6)
  unreachable
ok.1:
  %t7 = call i64 @checked__pruv_body(ptr %p.s, ptr %p.other)
  ret i64 %t7
}

define i64 @pruv_abi_checked(ptr %a.s, ptr %a.other) {
entry:
  call void @pruv_owned_check_v1(ptr %a.s, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.other, i64 1, i64 1)
  %v.s = load { ptr, i64, i64 }, ptr %a.s
  %d.s = extractvalue { ptr, i64, i64 } %v.s, 0
  %n.s = extractvalue { ptr, i64, i64 } %v.s, 1
  call void @pruv_check_utf8(ptr %d.s, i64 %n.s)
  %v.other = load { ptr, i64, i64 }, ptr %a.other
  %d.other = extractvalue { ptr, i64, i64 } %v.other, 0
  %n.other = extractvalue { ptr, i64, i64 } %v.other, 1
  call void @pruv_check_utf8(ptr %d.other, i64 %n.other)
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.s = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.s, ptr %a.s, i64 1)
  %take.slot.s = alloca { ptr, i64, i64 }
  %take.value.s = load { ptr, i64, i64 }, ptr %a.s
  store { ptr, i64, i64 } %take.value.s, ptr %take.slot.s
  %r = call i64 @checked__pruv_entry(ptr %take.slot.s, ptr %a.other)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define i64 @pruv_abi_checked__typed(ptr %a.s, ptr %a.other) alwaysinline {
entry:
  call void @pruv_owned_check_v1(ptr %a.s, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.other, i64 1, i64 1)
  %v.s = load { ptr, i64, i64 }, ptr %a.s
  %d.s = extractvalue { ptr, i64, i64 } %v.s, 0
  %n.s = extractvalue { ptr, i64, i64 } %v.s, 1
  %v.other = load { ptr, i64, i64 }, ptr %a.other
  %d.other = extractvalue { ptr, i64, i64 } %v.other, 0
  %n.other = extractvalue { ptr, i64, i64 } %v.other, 1
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.s = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.s, ptr %a.s, i64 1)
  %r = call i64 @checked__pruv_entry(ptr %a.s, ptr %a.other)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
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
