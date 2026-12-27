target datalayout = "e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
target triple = "x86_64-pc-windows-msvc"

@.str.0 = private unnamed_addr constant [22 x i8] c"division by zero in /\00"
@.str.1 = private unnamed_addr constant [19 x i8] c"i128 overflow in /\00"
@.str.2 = private unnamed_addr constant [22 x i8] c"division by zero in %\00"
@.str.3 = private unnamed_addr constant [19 x i8] c"i128 overflow in %\00"
@.str.4 = private unnamed_addr constant [14 x i8] c"crate::number\00"
@.str.5 = private unnamed_addr constant [27 x i8] c"((0 <= i) && (i < len(v)))\00"
@.str.6 = private unnamed_addr constant [15 x i8] c"crate::flagged\00"
@.str.7 = private unnamed_addr constant [2 x i8] c"A\00"
@.str.8 = private unnamed_addr constant [19 x i8] c"crate::first_title\00"
@.str.9 = private unnamed_addr constant [15 x i8] c"crate::byte_at\00"
@.str.10 = private unnamed_addr constant [15 x i8] c"crate::checked\00"
@.str.11 = private unnamed_addr constant [14 x i8] c"(len(v) == 0)\00"
@.str.12 = private unnamed_addr constant [3 x i8] c"ok\00"
@.str.13 = private unnamed_addr constant [78 x i8] c"pruv: foreign requires violated: string_push_str: len(s) + len(text) <= 2^40\0A\00"

%pruv_t_Item = type { i64, i1, { ptr, i64, i64 }, { ptr, i64, i64 } }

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
  call void @pruv_record_free(ptr %p, ptr %data, i64 %bytes, i64 %align)
  br label %loop
done:
  ret void
}

; The common handoff record tracks the live allocation across reallocations.
; Record vectors also retain the initialized length and native destructor.
%pruv.record = type { %pruv.handoff, i64, i64, ptr }

define internal void @pruv_record_begin(ptr %r, ptr %v, i64 %size, ptr %drop) {
entry:
  call void @pruv_handoff_begin(ptr %r, ptr %v, i64 %size)
  %tag = getelementptr %pruv.handoff, ptr %r, i32 0, i32 3
  store i64 0, ptr %tag
  %lp = getelementptr {ptr, i64, i64}, ptr %v, i32 0, i32 1
  %len = load i64, ptr %lp
  %l = getelementptr %pruv.record, ptr %r, i32 0, i32 1
  store i64 %len, ptr %l
  %s = getelementptr %pruv.record, ptr %r, i32 0, i32 2
  store i64 %size, ptr %s
  %d = getelementptr %pruv.record, ptr %r, i32 0, i32 3
  store ptr %drop, ptr %d
  ret void
}

define internal void @pruv_record_length(ptr %data, i64 %len) {
entry:
  ; a record whose block is being moved by another branch has a null address
  %empty = icmp eq ptr %data, null
  br i1 %empty, label %done, label %start
start:
  %first = call ptr @pruv_handoff_head()
  br label %loop
loop:
  %r = phi ptr [%first, %start], [%prev, %next]
  %end = icmp eq ptr %r, null
  br i1 %end, label %done, label %check
check:
  %tp = getelementptr %pruv.handoff, ptr %r, i32 0, i32 3
  %tag = load i64, ptr %tp
  %rec = icmp eq i64 %tag, 0
  %dp = getelementptr %pruv.handoff, ptr %r, i32 0, i32 1
  %p = load atomic ptr, ptr %dp monotonic, align 8
  %same = icmp eq ptr %p, %data
  %found = and i1 %rec, %same
  br i1 %found, label %update, label %next
next:
  %prev = load ptr, ptr %r
  br label %loop
update:
  %l = getelementptr %pruv.record, ptr %r, i32 0, i32 1
  store i64 %len, ptr %l
  br label %done
done:
  ret void
}

define internal void @pruv_record_free(ptr %r, ptr %data, i64 %bytes, i64 %align) {
entry:
  %empty = icmp eq ptr %data, null
  br i1 %empty, label %done, label %kind
kind:
  %scalar = icmp ne i64 %align, 0
  br i1 %scalar, label %flat, label %nested
flat:
  call void @pruv_node_free_v1(ptr %data, i64 %bytes, i64 %align)
  br label %done
nested:
  %x = load %pruv.record, ptr %r
  %len = extractvalue %pruv.record %x, 1
  %size = extractvalue %pruv.record %x, 2
  %drop = extractvalue %pruv.record %x, 3
  %cap = udiv i64 %bytes, %size
  %a = insertvalue {ptr,i64,i64} poison, ptr %data, 0
  %b = insertvalue {ptr,i64,i64} %a, i64 %len, 1
  %c = insertvalue {ptr,i64,i64} %b, i64 %cap, 2
  %v = alloca {ptr,i64,i64}
  store {ptr,i64,i64} %c, ptr %v
  call void %drop(ptr %v)
  br label %done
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

define internal i64 @length__pruv_body(ptr noundef nocapture readonly %p.v) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  ret i64 %t2
}

define internal i64 @length__hv__pruv_body(ptr noundef nocapture readonly %p.v, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  ret i64 %t2
}

define weak void @pruv_hl_6length_1v(ptr %b, i64 %i, ptr %o, ptr %k, ptr %t, i64 %m) {
  %p = getelementptr inbounds ptr, ptr %t, i64 0
  %f = load ptr, ptr %p, align 8, !invariant.load !{}
  call void %f(ptr %b, i64 %i, ptr %o, ptr %k, i64 %m)
  ret void
}
define i64 @pruv_abi_length(ptr %a.v) {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 64, i64 8)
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
  %field.v.1 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 1
  call void @pruv_check_bool(ptr %field.v.1, i64 1)
  %field.v.2 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 2
  call void @pruv_owned_check_v1(ptr %field.v.2, i64 1, i64 1)
  %field.v.2.v = load { ptr, i64, i64 }, ptr %field.v.2
  %field.v.2.d = extractvalue { ptr, i64, i64 } %field.v.2.v, 0
  %field.v.2.n = extractvalue { ptr, i64, i64 } %field.v.2.v, 1
  call void @pruv_check_utf8(ptr %field.v.2.d, i64 %field.v.2.n)
  %field.v.3 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 3
  call void @pruv_owned_check_v1(ptr %field.v.3, i64 1, i64 1)
  %next.v = add i64 %i.v, 1
  br label %scan.v
  done.v:
  %r = call i64 @length__pruv_body(ptr %a.v)
  ret i64 %r
}

define i64 @pruv_abi_length__hostview(ptr %a.v, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  %r = call i64 @length__hv__pruv_body(ptr %a.v, ptr %hv.t, ptr %hv.k)
  ret i64 %r
}

define internal i64 @number__pruv_body(ptr noundef nocapture readonly %p.v, i64 noundef %p.i) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  %t5 = getelementptr inbounds %pruv_t_Item, ptr %t2, i64 %p.i
  %t6 = load %pruv_t_Item, ptr %t5
  %t7 = extractvalue %pruv_t_Item %t6, 0
  ret i64 %t7
}

define internal i64 @number__pruv_entry(ptr noundef nocapture readonly %p.v, i64 noundef %p.i) alwaysinline {
entry:
  %req.budget = alloca i64
  br label %start
start:
  store i64 1073741824, ptr %req.budget
  %t1 = icmp sle i64 0, %p.i
  br i1 %t1, label %rhs.1, label %endsc.2
rhs.1:
  %t2 = sext i64 %p.i to i128
  %t3 = getelementptr inbounds { ptr, i64, i64 }, ptr %p.v, i32 0, i32 1
  %t4 = load i64, ptr %t3
  %t5 = zext i64 %t4 to i128
  %t6 = icmp slt i128 %t2, %t5
  br label %endsc.2
endsc.2:
  %t7 = phi i1 [ false, %start ], [ %t6, %rhs.1 ]
  br i1 %t7, label %ok.3, label %fail.4
fail.4:
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr @.str.4, ptr @.str.5)
  unreachable
ok.3:
  %t8 = call i64 @number__pruv_body(ptr %p.v, i64 %p.i)
  ret i64 %t8
}

define internal i64 @number__hv__pruv_body(ptr noundef nocapture readonly %p.v, i64 noundef %p.i, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  %o0 = alloca %pruv_t_Item
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  call void @pruv_hl_6number_1v(ptr %t2, i64 %p.i, ptr %o0, ptr %hv.k, ptr %hv.t, i64 1)
  %t5 = load %pruv_t_Item, ptr %o0
  %t6 = extractvalue %pruv_t_Item %t5, 0
  ret i64 %t6
}

define weak void @pruv_hl_6number_1v(ptr %b, i64 %i, ptr %o, ptr %k, ptr %t, i64 %m) {
  %p = getelementptr inbounds ptr, ptr %t, i64 0
  %f = load ptr, ptr %p, align 8, !invariant.load !{}
  call void %f(ptr %b, i64 %i, ptr %o, ptr %k, i64 %m)
  ret void
}
define internal i64 @number__hv__pruv_entry(ptr noundef nocapture readonly %p.v, i64 noundef %p.i, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  %req.budget = alloca i64
  br label %start
start:
  store i64 1073741824, ptr %req.budget
  %t1 = icmp sle i64 0, %p.i
  br i1 %t1, label %rhs.1, label %endsc.2
rhs.1:
  %t2 = sext i64 %p.i to i128
  %t3 = getelementptr inbounds { ptr, i64, i64 }, ptr %p.v, i32 0, i32 1
  %t4 = load i64, ptr %t3
  %t5 = zext i64 %t4 to i128
  %t6 = icmp slt i128 %t2, %t5
  br label %endsc.2
endsc.2:
  %t7 = phi i1 [ false, %start ], [ %t6, %rhs.1 ]
  br i1 %t7, label %ok.3, label %fail.4
fail.4:
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr @.str.4, ptr @.str.5)
  unreachable
ok.3:
  %t8 = call i64 @number__hv__pruv_body(ptr %p.v, i64 %p.i, ptr %hv.t, ptr %hv.k)
  ret i64 %t8
}

define i64 @pruv_abi_number(ptr %a.v, i64 %a.i) {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 64, i64 8)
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
  %field.v.1 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 1
  call void @pruv_check_bool(ptr %field.v.1, i64 1)
  %field.v.2 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 2
  call void @pruv_owned_check_v1(ptr %field.v.2, i64 1, i64 1)
  %field.v.2.v = load { ptr, i64, i64 }, ptr %field.v.2
  %field.v.2.d = extractvalue { ptr, i64, i64 } %field.v.2.v, 0
  %field.v.2.n = extractvalue { ptr, i64, i64 } %field.v.2.v, 1
  call void @pruv_check_utf8(ptr %field.v.2.d, i64 %field.v.2.n)
  %field.v.3 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 3
  call void @pruv_owned_check_v1(ptr %field.v.3, i64 1, i64 1)
  %next.v = add i64 %i.v, 1
  br label %scan.v
  done.v:
  %r = call i64 @number__pruv_entry(ptr %a.v, i64 %a.i)
  ret i64 %r
}

define i64 @pruv_abi_number__hostview(ptr %a.v, i64 %a.i, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  %r = call i64 @number__hv__pruv_entry(ptr %a.v, i64 %a.i, ptr %hv.t, ptr %hv.k)
  ret i64 %r
}

define internal i1 @flagged__pruv_body(ptr noundef nocapture readonly %p.v, i64 noundef %p.i) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  %t5 = getelementptr inbounds %pruv_t_Item, ptr %t2, i64 %p.i
  %t6 = load %pruv_t_Item, ptr %t5
  %t7 = extractvalue %pruv_t_Item %t6, 1
  ret i1 %t7
}

define internal i1 @flagged__pruv_entry(ptr noundef nocapture readonly %p.v, i64 noundef %p.i) alwaysinline {
entry:
  %req.budget = alloca i64
  br label %start
start:
  store i64 1073741824, ptr %req.budget
  %t1 = icmp sle i64 0, %p.i
  br i1 %t1, label %rhs.1, label %endsc.2
rhs.1:
  %t2 = sext i64 %p.i to i128
  %t3 = getelementptr inbounds { ptr, i64, i64 }, ptr %p.v, i32 0, i32 1
  %t4 = load i64, ptr %t3
  %t5 = zext i64 %t4 to i128
  %t6 = icmp slt i128 %t2, %t5
  br label %endsc.2
endsc.2:
  %t7 = phi i1 [ false, %start ], [ %t6, %rhs.1 ]
  br i1 %t7, label %ok.3, label %fail.4
fail.4:
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr @.str.6, ptr @.str.5)
  unreachable
ok.3:
  %t8 = call i1 @flagged__pruv_body(ptr %p.v, i64 %p.i)
  ret i1 %t8
}

define internal i1 @flagged__hv__pruv_body(ptr noundef nocapture readonly %p.v, i64 noundef %p.i, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  %o0 = alloca %pruv_t_Item
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  call void @pruv_hl_7flagged_1v(ptr %t2, i64 %p.i, ptr %o0, ptr %hv.k, ptr %hv.t, i64 2)
  %t5 = load %pruv_t_Item, ptr %o0
  %t6 = extractvalue %pruv_t_Item %t5, 1
  ret i1 %t6
}

define weak void @pruv_hl_7flagged_1v(ptr %b, i64 %i, ptr %o, ptr %k, ptr %t, i64 %m) {
  %p = getelementptr inbounds ptr, ptr %t, i64 0
  %f = load ptr, ptr %p, align 8, !invariant.load !{}
  call void %f(ptr %b, i64 %i, ptr %o, ptr %k, i64 %m)
  ret void
}
define internal i1 @flagged__hv__pruv_entry(ptr noundef nocapture readonly %p.v, i64 noundef %p.i, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  %req.budget = alloca i64
  br label %start
start:
  store i64 1073741824, ptr %req.budget
  %t1 = icmp sle i64 0, %p.i
  br i1 %t1, label %rhs.1, label %endsc.2
rhs.1:
  %t2 = sext i64 %p.i to i128
  %t3 = getelementptr inbounds { ptr, i64, i64 }, ptr %p.v, i32 0, i32 1
  %t4 = load i64, ptr %t3
  %t5 = zext i64 %t4 to i128
  %t6 = icmp slt i128 %t2, %t5
  br label %endsc.2
endsc.2:
  %t7 = phi i1 [ false, %start ], [ %t6, %rhs.1 ]
  br i1 %t7, label %ok.3, label %fail.4
fail.4:
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr @.str.6, ptr @.str.5)
  unreachable
ok.3:
  %t8 = call i1 @flagged__hv__pruv_body(ptr %p.v, i64 %p.i, ptr %hv.t, ptr %hv.k)
  ret i1 %t8
}

define i64 @pruv_abi_flagged(ptr %a.v, i64 %a.i) {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 64, i64 8)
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
  %field.v.1 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 1
  call void @pruv_check_bool(ptr %field.v.1, i64 1)
  %field.v.2 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 2
  call void @pruv_owned_check_v1(ptr %field.v.2, i64 1, i64 1)
  %field.v.2.v = load { ptr, i64, i64 }, ptr %field.v.2
  %field.v.2.d = extractvalue { ptr, i64, i64 } %field.v.2.v, 0
  %field.v.2.n = extractvalue { ptr, i64, i64 } %field.v.2.v, 1
  call void @pruv_check_utf8(ptr %field.v.2.d, i64 %field.v.2.n)
  %field.v.3 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 3
  call void @pruv_owned_check_v1(ptr %field.v.3, i64 1, i64 1)
  %next.v = add i64 %i.v, 1
  br label %scan.v
  done.v:
  %r = call i1 @flagged__pruv_entry(ptr %a.v, i64 %a.i)
  %rz = zext i1 %r to i64
  ret i64 %rz
}

define zeroext i1 @pruv_abi_flagged__hostview(ptr %a.v, i64 %a.i, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  %r = call i1 @flagged__hv__pruv_entry(ptr %a.v, i64 %a.i, ptr %hv.t, ptr %hv.k)
  ret i1 %r
}

define internal i1 @first_title__pruv_body(ptr noundef nocapture readonly %p.v, i64 noundef %p.i) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  %t5 = getelementptr inbounds %pruv_t_Item, ptr %t2, i64 %p.i
  %t6 = load %pruv_t_Item, ptr %t5
  %t7 = getelementptr inbounds %pruv_t_Item, ptr %t5, i32 0, i32 2
  %t8 = load { ptr, i64, i64 }, ptr %t7
  %t9 = extractvalue { ptr, i64, i64 } %t8, 0
  %t10 = extractvalue { ptr, i64, i64 } %t8, 1
  %t11 = extractvalue { ptr, i64, i64 } %t8, 2
  %t12 = icmp eq i64 %t10, 1
  br i1 %t12, label %strcmp.1, label %strdone.2
strcmp.1:
  %t13 = call i32 @memcmp(ptr %t9, ptr @.str.7, i64 1)
  %t14 = icmp eq i32 %t13, 0
  br label %strdone.2
strdone.2:
  %t15 = phi i1 [%t12, %start], [%t14, %strcmp.1]
  ret i1 %t15
}

define internal i1 @first_title__pruv_entry(ptr noundef nocapture readonly %p.v, i64 noundef %p.i) alwaysinline {
entry:
  %req.budget = alloca i64
  br label %start
start:
  store i64 1073741824, ptr %req.budget
  %t1 = icmp sle i64 0, %p.i
  br i1 %t1, label %rhs.1, label %endsc.2
rhs.1:
  %t2 = sext i64 %p.i to i128
  %t3 = getelementptr inbounds { ptr, i64, i64 }, ptr %p.v, i32 0, i32 1
  %t4 = load i64, ptr %t3
  %t5 = zext i64 %t4 to i128
  %t6 = icmp slt i128 %t2, %t5
  br label %endsc.2
endsc.2:
  %t7 = phi i1 [ false, %start ], [ %t6, %rhs.1 ]
  br i1 %t7, label %ok.3, label %fail.4
fail.4:
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr @.str.8, ptr @.str.5)
  unreachable
ok.3:
  %t8 = call i1 @first_title__pruv_body(ptr %p.v, i64 %p.i)
  ret i1 %t8
}

define internal i1 @first_title__hv__pruv_body(ptr noundef nocapture readonly %p.v, i64 noundef %p.i, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  %o0 = alloca %pruv_t_Item
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  call void @pruv_hl_11first_title_1v(ptr %t2, i64 %p.i, ptr %o0, ptr %hv.k, ptr %hv.t, i64 0)
  %t5 = load %pruv_t_Item, ptr %o0
  %t6 = getelementptr inbounds %pruv_t_Item, ptr %o0, i32 0, i32 2
  %t7 = load { ptr, i64, i64 }, ptr %t6
  %t8 = extractvalue { ptr, i64, i64 } %t7, 0
  %t9 = extractvalue { ptr, i64, i64 } %t7, 1
  %t10 = extractvalue { ptr, i64, i64 } %t7, 2
  %t11 = icmp eq i64 %t9, 1
  br i1 %t11, label %strcmp.1, label %strdone.2
strcmp.1:
  %t12 = call i32 @memcmp(ptr %t8, ptr @.str.7, i64 1)
  %t13 = icmp eq i32 %t12, 0
  br label %strdone.2
strdone.2:
  %t14 = phi i1 [%t11, %start], [%t13, %strcmp.1]
  ret i1 %t14
}

define weak void @pruv_hl_11first_title_1v(ptr %b, i64 %i, ptr %o, ptr %k, ptr %t, i64 %m) {
  %p = getelementptr inbounds ptr, ptr %t, i64 0
  %f = load ptr, ptr %p, align 8, !invariant.load !{}
  call void %f(ptr %b, i64 %i, ptr %o, ptr %k, i64 %m)
  ret void
}
define internal i1 @first_title__hv__pruv_entry(ptr noundef nocapture readonly %p.v, i64 noundef %p.i, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  %req.budget = alloca i64
  br label %start
start:
  store i64 1073741824, ptr %req.budget
  %t1 = icmp sle i64 0, %p.i
  br i1 %t1, label %rhs.1, label %endsc.2
rhs.1:
  %t2 = sext i64 %p.i to i128
  %t3 = getelementptr inbounds { ptr, i64, i64 }, ptr %p.v, i32 0, i32 1
  %t4 = load i64, ptr %t3
  %t5 = zext i64 %t4 to i128
  %t6 = icmp slt i128 %t2, %t5
  br label %endsc.2
endsc.2:
  %t7 = phi i1 [ false, %start ], [ %t6, %rhs.1 ]
  br i1 %t7, label %ok.3, label %fail.4
fail.4:
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr @.str.8, ptr @.str.5)
  unreachable
ok.3:
  %t8 = call i1 @first_title__hv__pruv_body(ptr %p.v, i64 %p.i, ptr %hv.t, ptr %hv.k)
  ret i1 %t8
}

define i64 @pruv_abi_first_title(ptr %a.v, i64 %a.i) {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 64, i64 8)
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
  %field.v.1 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 1
  call void @pruv_check_bool(ptr %field.v.1, i64 1)
  %field.v.2 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 2
  call void @pruv_owned_check_v1(ptr %field.v.2, i64 1, i64 1)
  %field.v.2.v = load { ptr, i64, i64 }, ptr %field.v.2
  %field.v.2.d = extractvalue { ptr, i64, i64 } %field.v.2.v, 0
  %field.v.2.n = extractvalue { ptr, i64, i64 } %field.v.2.v, 1
  call void @pruv_check_utf8(ptr %field.v.2.d, i64 %field.v.2.n)
  %field.v.3 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 3
  call void @pruv_owned_check_v1(ptr %field.v.3, i64 1, i64 1)
  %next.v = add i64 %i.v, 1
  br label %scan.v
  done.v:
  %r = call i1 @first_title__pruv_entry(ptr %a.v, i64 %a.i)
  %rz = zext i1 %r to i64
  ret i64 %rz
}

define zeroext i1 @pruv_abi_first_title__hostview(ptr %a.v, i64 %a.i, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  %r = call i1 @first_title__hv__pruv_entry(ptr %a.v, i64 %a.i, ptr %hv.t, ptr %hv.k)
  ret i1 %r
}

define internal i64 @pruv_m_f_1_5_byte0__pruv_body(ptr noundef noalias nocapture readonly %p.b.a, i64 noundef %p.b.n) alwaysinline {
entry:
  br label %start
start:
  %t1 = icmp eq i64 %p.b.n, 0
  br i1 %t1, label %then.1, label %endif.2
then.1:
  ret i64 -1
endif.2:
  %t2 = getelementptr inbounds i8, ptr %p.b.a, i64 0
  %t3 = load i8, ptr %t2
  %t4 = zext i8 %t3 to i64
  ret i64 %t4
}

define internal i64 @byte_at__pruv_body(ptr noundef nocapture readonly %p.v, i64 noundef %p.i) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  %t5 = getelementptr inbounds %pruv_t_Item, ptr %t2, i64 %p.i
  %t6 = load %pruv_t_Item, ptr %t5
  %t7 = extractvalue %pruv_t_Item %t6, 3
  %t8 = extractvalue { ptr, i64, i64 } %t7, 0
  %t9 = extractvalue { ptr, i64, i64 } %t7, 1
  %t10 = extractvalue { ptr, i64, i64 } %t7, 2
  %t11 = call i64 @pruv_m_f_1_5_byte0__pruv_body(ptr %t8, i64 %t9)
  ret i64 %t11
}

define internal i64 @byte_at__pruv_entry(ptr noundef nocapture readonly %p.v, i64 noundef %p.i) alwaysinline {
entry:
  %req.budget = alloca i64
  br label %start
start:
  store i64 1073741824, ptr %req.budget
  %t1 = icmp sle i64 0, %p.i
  br i1 %t1, label %rhs.1, label %endsc.2
rhs.1:
  %t2 = sext i64 %p.i to i128
  %t3 = getelementptr inbounds { ptr, i64, i64 }, ptr %p.v, i32 0, i32 1
  %t4 = load i64, ptr %t3
  %t5 = zext i64 %t4 to i128
  %t6 = icmp slt i128 %t2, %t5
  br label %endsc.2
endsc.2:
  %t7 = phi i1 [ false, %start ], [ %t6, %rhs.1 ]
  br i1 %t7, label %ok.3, label %fail.4
fail.4:
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr @.str.9, ptr @.str.5)
  unreachable
ok.3:
  %t8 = call i64 @byte_at__pruv_body(ptr %p.v, i64 %p.i)
  ret i64 %t8
}

define internal i64 @byte_at__hv__pruv_body(ptr noundef nocapture readonly %p.v, i64 noundef %p.i, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  %o0 = alloca %pruv_t_Item
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  call void @pruv_hl_7byte_at_1v(ptr %t2, i64 %p.i, ptr %o0, ptr %hv.k, ptr %hv.t, i64 8)
  %t5 = load %pruv_t_Item, ptr %o0
  %t6 = extractvalue %pruv_t_Item %t5, 3
  %t7 = extractvalue { ptr, i64, i64 } %t6, 0
  %t8 = extractvalue { ptr, i64, i64 } %t6, 1
  %t9 = extractvalue { ptr, i64, i64 } %t6, 2
  %t10 = call i64 @pruv_m_f_1_5_byte0__pruv_body(ptr %t7, i64 %t8)
  ret i64 %t10
}

define weak void @pruv_hl_7byte_at_1v(ptr %b, i64 %i, ptr %o, ptr %k, ptr %t, i64 %m) {
  %p = getelementptr inbounds ptr, ptr %t, i64 0
  %f = load ptr, ptr %p, align 8, !invariant.load !{}
  call void %f(ptr %b, i64 %i, ptr %o, ptr %k, i64 %m)
  ret void
}
define internal i64 @byte_at__hv__pruv_entry(ptr noundef nocapture readonly %p.v, i64 noundef %p.i, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  %req.budget = alloca i64
  br label %start
start:
  store i64 1073741824, ptr %req.budget
  %t1 = icmp sle i64 0, %p.i
  br i1 %t1, label %rhs.1, label %endsc.2
rhs.1:
  %t2 = sext i64 %p.i to i128
  %t3 = getelementptr inbounds { ptr, i64, i64 }, ptr %p.v, i32 0, i32 1
  %t4 = load i64, ptr %t3
  %t5 = zext i64 %t4 to i128
  %t6 = icmp slt i128 %t2, %t5
  br label %endsc.2
endsc.2:
  %t7 = phi i1 [ false, %start ], [ %t6, %rhs.1 ]
  br i1 %t7, label %ok.3, label %fail.4
fail.4:
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr @.str.9, ptr @.str.5)
  unreachable
ok.3:
  %t8 = call i64 @byte_at__hv__pruv_body(ptr %p.v, i64 %p.i, ptr %hv.t, ptr %hv.k)
  ret i64 %t8
}

define i64 @pruv_abi_byte_at(ptr %a.v, i64 %a.i) {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 64, i64 8)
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
  %field.v.1 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 1
  call void @pruv_check_bool(ptr %field.v.1, i64 1)
  %field.v.2 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 2
  call void @pruv_owned_check_v1(ptr %field.v.2, i64 1, i64 1)
  %field.v.2.v = load { ptr, i64, i64 }, ptr %field.v.2
  %field.v.2.d = extractvalue { ptr, i64, i64 } %field.v.2.v, 0
  %field.v.2.n = extractvalue { ptr, i64, i64 } %field.v.2.v, 1
  call void @pruv_check_utf8(ptr %field.v.2.d, i64 %field.v.2.n)
  %field.v.3 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 3
  call void @pruv_owned_check_v1(ptr %field.v.3, i64 1, i64 1)
  %next.v = add i64 %i.v, 1
  br label %scan.v
  done.v:
  %r = call i64 @byte_at__pruv_entry(ptr %a.v, i64 %a.i)
  ret i64 %r
}

define i64 @pruv_abi_byte_at__hostview(ptr %a.v, i64 %a.i, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  %r = call i64 @byte_at__hv__pruv_entry(ptr %a.v, i64 %a.i, ptr %hv.t, ptr %hv.k)
  ret i64 %r
}

define internal void @keep__pruv_body(ptr noundef %out, ptr noundef noalias %p.v) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  store { ptr, i64, i64 } zeroinitializer, ptr %p.v
  call void @pruv_vdrop__Item(ptr %p.v)
  store { ptr, i64, i64 } %t1, ptr %out
  ret void
}

define void @pruv_abi_keep(ptr %a.v, ptr %out) {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 64, i64 8)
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
  %field.v.1 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 1
  call void @pruv_check_bool(ptr %field.v.1, i64 1)
  %field.v.2 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 2
  call void @pruv_owned_check_v1(ptr %field.v.2, i64 1, i64 1)
  %field.v.2.v = load { ptr, i64, i64 }, ptr %field.v.2
  %field.v.2.d = extractvalue { ptr, i64, i64 } %field.v.2.v, 0
  %field.v.2.n = extractvalue { ptr, i64, i64 } %field.v.2.v, 1
  call void @pruv_check_utf8(ptr %field.v.2.d, i64 %field.v.2.n)
  %field.v.3 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 3
  call void @pruv_owned_check_v1(ptr %field.v.3, i64 1, i64 1)
  %next.v = add i64 %i.v, 1
  br label %scan.v
  done.v:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.v = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.v, ptr %a.v, i64 64, ptr @pruv_vdrop__Item)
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
  call void @pruv_owned_check_v1(ptr %a.v, i64 64, i64 8)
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
  %field.v.1 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 1
  %field.v.2 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 2
  %field.v.2.v = load { ptr, i64, i64 }, ptr %field.v.2
  %field.v.2.d = extractvalue { ptr, i64, i64 } %field.v.2.v, 0
  %field.v.2.n = extractvalue { ptr, i64, i64 } %field.v.2.v, 1
  %field.v.3 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 3
  %next.v = add i64 %i.v, 1
  br label %scan.v
  done.v:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.v = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.v, ptr %a.v, i64 64, ptr @pruv_vdrop__Item)
  %result.buf = alloca { ptr, i64, i64 }
  call void @keep__pruv_body(ptr %result.buf, ptr %a.v)
  %result.value = load { ptr, i64, i64 }, ptr %result.buf
  store { ptr, i64, i64 } %result.value, ptr %out
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define internal i64 @checked__pruv_body(ptr noundef noalias %p.v, ptr noundef nocapture readonly %p.other) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.other
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  call void @pruv_vdrop__Item(ptr %p.v)
  ret i64 %t2
}

define internal i64 @checked__pruv_entry(ptr noundef noalias %p.v, ptr noundef nocapture readonly %p.other) alwaysinline {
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
  store ptr @.str.10, ptr %fail.a0.ptr
  store ptr @.str.11, ptr %fail.a1.ptr
  br label %failpad.3
failpad.3:
  call void @pruv_vdrop__Item(ptr %p.v)
  %t5 = load ptr, ptr %fail.a0.ptr
  %t6 = load ptr, ptr %fail.a1.ptr
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr %t5, ptr %t6)
  unreachable
ok.1:
  %t7 = call i64 @checked__pruv_body(ptr %p.v, ptr %p.other)
  ret i64 %t7
}

define internal i64 @checked__hv__pruv_body(ptr noundef noalias %p.v, ptr noundef nocapture readonly %p.other, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.other
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  call void @pruv_vdrop__Item(ptr %p.v)
  ret i64 %t2
}

define weak void @pruv_hl_7checked_5other(ptr %b, i64 %i, ptr %o, ptr %k, ptr %t, i64 %m) {
  %p = getelementptr inbounds ptr, ptr %t, i64 0
  %f = load ptr, ptr %p, align 8, !invariant.load !{}
  call void %f(ptr %b, i64 %i, ptr %o, ptr %k, i64 %m)
  ret void
}
define internal i64 @checked__hv__pruv_entry(ptr noundef noalias %p.v, ptr noundef nocapture readonly %p.other, ptr %hv.t, ptr %hv.k) alwaysinline {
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
  store ptr @.str.10, ptr %fail.a0.ptr
  store ptr @.str.11, ptr %fail.a1.ptr
  br label %failpad.3
failpad.3:
  call void @pruv_vdrop__Item(ptr %p.v)
  %t5 = load ptr, ptr %fail.a0.ptr
  %t6 = load ptr, ptr %fail.a1.ptr
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr %t5, ptr %t6)
  unreachable
ok.1:
  %t7 = call i64 @checked__hv__pruv_body(ptr %p.v, ptr %p.other, ptr %hv.t, ptr %hv.k)
  ret i64 %t7
}

define i64 @pruv_abi_checked(ptr %a.v, ptr %a.other) {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 64, i64 8)
  call void @pruv_owned_check_v1(ptr %a.other, i64 64, i64 8)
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
  %field.v.1 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 1
  call void @pruv_check_bool(ptr %field.v.1, i64 1)
  %field.v.2 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 2
  call void @pruv_owned_check_v1(ptr %field.v.2, i64 1, i64 1)
  %field.v.2.v = load { ptr, i64, i64 }, ptr %field.v.2
  %field.v.2.d = extractvalue { ptr, i64, i64 } %field.v.2.v, 0
  %field.v.2.n = extractvalue { ptr, i64, i64 } %field.v.2.v, 1
  call void @pruv_check_utf8(ptr %field.v.2.d, i64 %field.v.2.n)
  %field.v.3 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 3
  call void @pruv_owned_check_v1(ptr %field.v.3, i64 1, i64 1)
  %next.v = add i64 %i.v, 1
  br label %scan.v
  done.v:
  %d.other = load ptr, ptr %a.other
  %np.other = getelementptr { ptr, i64, i64 }, ptr %a.other, i32 0, i32 1
  %n.other = load i64, ptr %np.other
  br label %scan.start.other
  scan.start.other:
  br label %scan.other
  scan.other:
  %i.other = phi i64 [ 0, %scan.start.other ], [ %next.other, %item.other ]
  %end.other = icmp eq i64 %i.other, %n.other
  br i1 %end.other, label %done.other, label %item.other
  item.other:
  %field.other.1 = getelementptr %pruv_t_Item, ptr %d.other, i64 %i.other, i32 1
  call void @pruv_check_bool(ptr %field.other.1, i64 1)
  %field.other.2 = getelementptr %pruv_t_Item, ptr %d.other, i64 %i.other, i32 2
  call void @pruv_owned_check_v1(ptr %field.other.2, i64 1, i64 1)
  %field.other.2.v = load { ptr, i64, i64 }, ptr %field.other.2
  %field.other.2.d = extractvalue { ptr, i64, i64 } %field.other.2.v, 0
  %field.other.2.n = extractvalue { ptr, i64, i64 } %field.other.2.v, 1
  call void @pruv_check_utf8(ptr %field.other.2.d, i64 %field.other.2.n)
  %field.other.3 = getelementptr %pruv_t_Item, ptr %d.other, i64 %i.other, i32 3
  call void @pruv_owned_check_v1(ptr %field.other.3, i64 1, i64 1)
  %next.other = add i64 %i.other, 1
  br label %scan.other
  done.other:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.v = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.v, ptr %a.v, i64 64, ptr @pruv_vdrop__Item)
  %take.slot.v = alloca { ptr, i64, i64 }
  %take.value.v = load { ptr, i64, i64 }, ptr %a.v
  store { ptr, i64, i64 } %take.value.v, ptr %take.slot.v
  %r = call i64 @checked__pruv_entry(ptr %take.slot.v, ptr %a.other)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define i64 @pruv_abi_checked__hostview(ptr %a.v, ptr %a.other, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 64, i64 8)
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
  %field.v.1 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 1
  %field.v.2 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 2
  %field.v.2.v = load { ptr, i64, i64 }, ptr %field.v.2
  %field.v.2.d = extractvalue { ptr, i64, i64 } %field.v.2.v, 0
  %field.v.2.n = extractvalue { ptr, i64, i64 } %field.v.2.v, 1
  %field.v.3 = getelementptr %pruv_t_Item, ptr %d.v, i64 %i.v, i32 3
  %next.v = add i64 %i.v, 1
  br label %scan.v
  done.v:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.v = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.v, ptr %a.v, i64 64, ptr @pruv_vdrop__Item)
  %r = call i64 @checked__hv__pruv_entry(ptr %a.v, ptr %a.other, ptr %hv.t, ptr %hv.k)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define internal void @made__pruv_body(ptr noundef %out) alwaysinline {
entry:
  %l0.bytes.a = alloca ptr
  %l0.bytes.b = alloca i64
  %l0.bytes.c = alloca i64
  %sp1 = alloca { ptr, i64, i64 }
  %l2.title.a = alloca { ptr, i64, i64 }
  %sp3 = alloca %pruv_t_Item
  %sp4 = alloca { ptr, i64, i64 }
  br label %start
start:
  %t1 = call ptr @pruv_alloc_u8(i64 1, i64 73)
  store ptr %t1, ptr %l0.bytes.a
  store i64 1, ptr %l0.bytes.b
  store i64 1, ptr %l0.bytes.c
  %t2 = extractvalue { ptr, i64, i64 } zeroinitializer, 0
  %t3 = extractvalue { ptr, i64, i64 } zeroinitializer, 1
  %t4 = extractvalue { ptr, i64, i64 } zeroinitializer, 2
  %t5 = add i64 %t3, 2
  %t6 = icmp ule i64 %t5, 1099511627776
  br i1 %t6, label %ok.1, label %fail.2
fail.2:
  store { ptr, i64, i64 } zeroinitializer, ptr %sp1
  call void @pruv_vdrop__u8(ptr %sp1)
  br label %failpad.3
failpad.3:
  %t7 = load ptr, ptr %l0.bytes.a
  %t8 = load i64, ptr %l0.bytes.b
  %t9 = load i64, ptr %l0.bytes.c
  call void @pruv_free_v2_nn(ptr %t7, i64 %t9, i64 1, i64 1)
  call void @pruv_handoff_cleanup()
  call void @pruv_string_stop(ptr @.str.13, i32 77)
  unreachable
ok.1:
  %t10 = icmp ugt i64 %t5, %t4
  br i1 %t10, label %strgrow.4, label %strready.5
strgrow.4:
  %t11 = mul i64 %t4, 2
  %t12 = icmp ule i64 %t11, 1099511627776
  %t13 = select i1 %t12, i64 %t11, i64 1099511627776
  %t14 = icmp uge i64 %t13, %t5
  %t15 = select i1 %t14, i64 %t13, i64 %t5
  %t16 = icmp ult i64 %t15, 8
  %t17 = select i1 %t16, i64 8, i64 %t15
  %t18 = call ptr @pruv_handoff_take(ptr %t2)
  %t19 = call ptr @pruv_node_realloc_v1(ptr %t2, i64 %t4, i64 %t17, i64 1)
  call void @pruv_handoff_put(ptr %t18, ptr %t19, i64 %t17)
  br label %strready.5
strready.5:
  %t20 = phi ptr [%t2, %ok.1], [%t19, %strgrow.4]
  %t21 = phi i64 [%t4, %ok.1], [%t17, %strgrow.4]
  %t22 = getelementptr inbounds i8, ptr %t20, i64 %t3
  call void @llvm.memcpy.p0.p0.i64(ptr %t22, ptr @.str.12, i64 2, i1 false)
  %t23 = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %t20, 0
  %t24 = insertvalue { ptr, i64, i64 } %t23, i64 %t5, 1
  %t25 = insertvalue { ptr, i64, i64 } %t24, i64 %t21, 2
  store { ptr, i64, i64 } %t25, ptr %l2.title.a
  %t26 = load { ptr, i64, i64 }, ptr %l2.title.a
  store { ptr, i64, i64 } zeroinitializer, ptr %l2.title.a
  %t27 = load ptr, ptr %l0.bytes.a
  %t28 = load i64, ptr %l0.bytes.b
  %t29 = load i64, ptr %l0.bytes.c
  store ptr null, ptr %l0.bytes.a
  store i64 0, ptr %l0.bytes.b
  store i64 0, ptr %l0.bytes.c
  %t30 = insertvalue %pruv_t_Item zeroinitializer, i64 14, 0
  %t31 = insertvalue %pruv_t_Item %t30, i1 true, 1
  %t32 = insertvalue %pruv_t_Item %t31, { ptr, i64, i64 } %t26, 2
  %t33 = insertvalue { ptr, i64, i64 } undef, ptr %t27, 0
  %t34 = insertvalue { ptr, i64, i64 } %t33, i64 %t28, 1
  %t35 = insertvalue { ptr, i64, i64 } %t34, i64 %t29, 2
  %t36 = insertvalue %pruv_t_Item %t32, { ptr, i64, i64 } %t35, 3
  store %pruv_t_Item %t36, ptr %sp3
  store { ptr, i64, i64 } zeroinitializer, ptr %sp4
  call void @pruv_vpush__Item(ptr %sp4, ptr %sp3)
  %t37 = load { ptr, i64, i64 }, ptr %sp4
  call void @pruv_vdrop__u8(ptr %l2.title.a)
  %t38 = load ptr, ptr %l0.bytes.a
  %t39 = load i64, ptr %l0.bytes.b
  %t40 = load i64, ptr %l0.bytes.c
  call void @pruv_free_v2_nn(ptr %t38, i64 %t40, i64 1, i64 1)
  store { ptr, i64, i64 } %t37, ptr %out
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

define internal void @pruv_drop__Item(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_Item, ptr %v, i32 0, i32 2
  call void @pruv_vdrop__u8(ptr %t1)
  %t2 = getelementptr inbounds %pruv_t_Item, ptr %v, i32 0, i32 3
  %t3 = load { ptr, i64, i64 }, ptr %t2
  %t4 = extractvalue { ptr, i64, i64 } %t3, 0
  %t5 = extractvalue { ptr, i64, i64 } %t3, 1
  %t6 = extractvalue { ptr, i64, i64 } %t3, 2
  call void @pruv_free_v2_nn(ptr %t4, i64 %t6, i64 1, i64 1)
  ret void
}

define internal void @pruv_clone__Item(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Item, ptr %src
  store %pruv_t_Item %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_Item, ptr %src, i32 0, i32 2
  %t3 = getelementptr inbounds %pruv_t_Item, ptr %dst, i32 0, i32 2
  call void @pruv_vclone__u8(ptr %t2, ptr %t3)
  %t4 = getelementptr inbounds %pruv_t_Item, ptr %src, i32 0, i32 3
  %t5 = getelementptr inbounds %pruv_t_Item, ptr %dst, i32 0, i32 3
  %t6 = load { ptr, i64, i64 }, ptr %t4
  %t7 = extractvalue { ptr, i64, i64 } %t6, 0
  %t8 = extractvalue { ptr, i64, i64 } %t6, 1
  %t9 = call ptr @pruv_copy_v2(ptr %t7, i64 %t8, i64 1, i64 1)
  %t10 = insertvalue { ptr, i64, i64 } %t6, ptr %t9, 0
  %t11 = insertvalue { ptr, i64, i64 } %t10, i64 %t8, 2
  store { ptr, i64, i64 } %t11, ptr %t5
  ret void
}

define internal void @pruv_vdrop__Item(ptr %v) {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  br label %vloop.1
vloop.1:
  %t6 = phi i64 [ 0, %start ], [ %t5, %vnext.3 ]
  %t7 = icmp ult i64 %t6, %t3
  br i1 %t7, label %vbody.2, label %vend.4
vbody.2:
  %t8 = getelementptr inbounds %pruv_t_Item, ptr %t2, i64 %t6
  call void @pruv_drop__Item(ptr %t8)
  br label %vnext.3
vnext.3:
  %t5 = add i64 %t6, 1
  br label %vloop.1
vend.4:
  %t9 = icmp ne i64 %t4, 0
  br i1 %t9, label %vfree.5, label %vdone.6
vfree.5:
  %t10 = getelementptr %pruv_t_Item, ptr null, i32 1
  %t11 = ptrtoint ptr %t10 to i64
  %t12 = getelementptr { i8, %pruv_t_Item }, ptr null, i32 0, i32 1
  %t13 = ptrtoint ptr %t12 to i64
  %t14 = mul i64 %t4, %t11
  call void @pruv_handoff_update(ptr %t2, ptr null, i64 0)
  call void @pruv_node_free_v1(ptr %t2, i64 %t14, i64 %t13)
  br label %vdone.6
vdone.6:
  ret void
}

define internal void @pruv_vclone__Item(ptr %src, ptr %dst) {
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
  %t6 = getelementptr %pruv_t_Item, ptr null, i32 1
  %t7 = ptrtoint ptr %t6 to i64
  %t8 = getelementptr { i8, %pruv_t_Item }, ptr null, i32 0, i32 1
  %t9 = ptrtoint ptr %t8 to i64
  %t10 = mul i64 %t3, %t7
  %t11 = call ptr @pruv_node_realloc_v1(ptr null, i64 0, i64 %t10, i64 %t9)
  br label %vloop.3
vloop.3:
  %t13 = phi i64 [ 0, %vcopy.2 ], [ %t12, %vnext.5 ]
  %t14 = icmp ult i64 %t13, %t3
  br i1 %t14, label %vbody.4, label %vend.6
vbody.4:
  %t15 = getelementptr inbounds %pruv_t_Item, ptr %t2, i64 %t13
  %t16 = getelementptr inbounds %pruv_t_Item, ptr %t11, i64 %t13
  call void @pruv_clone__Item(ptr %t15, ptr %t16)
  br label %vnext.5
vnext.5:
  %t12 = add i64 %t13, 1
  br label %vloop.3
vend.6:
  %t17 = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %t11, 0
  %t18 = insertvalue { ptr, i64, i64 } %t17, i64 %t3, 1
  %t19 = insertvalue { ptr, i64, i64 } %t18, i64 %t3, 2
  store { ptr, i64, i64 } %t19, ptr %dst
  ret void
}

define internal void @pruv_vpush__Item(ptr %v, ptr %x) {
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
  call void @pruv_vdrop__Item(ptr %v)
  call void @pruv_drop__Item(ptr %x)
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
  %t12 = getelementptr %pruv_t_Item, ptr null, i32 1
  %t13 = ptrtoint ptr %t12 to i64
  %t14 = getelementptr { i8, %pruv_t_Item }, ptr null, i32 0, i32 1
  %t15 = ptrtoint ptr %t14 to i64
  %t16 = call { i64, i1 } @llvm.umul.with.overflow.i64(i64 %t11, i64 %t13)
  %t17 = extractvalue { i64, i1 } %t16, 0
  %t18 = extractvalue { i64, i1 } %t16, 1
  br i1 %t18, label %fail.6, label %ok.5
fail.6:
  call void @pruv_vdrop__Item(ptr %v)
  call void @pruv_drop__Item(ptr %x)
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
  %t24 = getelementptr inbounds %pruv_t_Item, ptr %t23, i64 %t3
  %t25 = load %pruv_t_Item, ptr %x
  store %pruv_t_Item %t25, ptr %t24
  %t26 = add i64 %t3, 1
  %t27 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 1
  store i64 %t26, ptr %t27
  call void @pruv_record_length(ptr %t23, i64 %t26)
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
