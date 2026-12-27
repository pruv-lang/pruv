target datalayout = "e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
target triple = "x86_64-pc-windows-msvc"

@.str.0 = private unnamed_addr constant [22 x i8] c"record tag or pointer\00"
@.str.1 = private unnamed_addr constant [5 x i8] c"read\00"
@.str.2 = private unnamed_addr constant [29 x i8] c"overlapping argument storage\00"
@.str.3 = private unnamed_addr constant [5 x i8] c"keep\00"
@.str.4 = private unnamed_addr constant [8 x i8] c"discard\00"
@.str.5 = private unnamed_addr constant [10 x i8] c"read_rows\00"
@.str.6 = private unnamed_addr constant [5 x i8] c"rows\00"
@.str.7 = private unnamed_addr constant [8 x i8] c"overlap\00"
@.str.8 = private unnamed_addr constant [15 x i8] c"crate::overlap\00"
@.str.9 = private unnamed_addr constant [41 x i8] c"inout argument overlaps another argument\00"
@.str.10 = private unnamed_addr constant [13 x i8] c"array length\00"
@.str.11 = private unnamed_addr constant [2 x i8] c"k\00"
@.str.12 = private unnamed_addr constant [65 x i8] c"pruv: foreign requires violated: string_from: len(text) <= 2^40\0A\00"
@.str.13 = private unnamed_addr constant [2 x i8] c"n\00"

%pruv_v_EventKind__Text = type { i64, { ptr, i64, i64 } }
%pruv_t_EventKind = type { i64, [3 x i64] }
%pruv_t_Status = type { i8 }
%pruv_t_Inner = type { { ptr, i64, i64 } }
%pruv_t_Event = type { %pruv_t_EventKind, %pruv_t_Status, { i1, i64 }, { ptr, i64, i64 }, { ptr, i64, i64 }, { i1, %pruv_t_Inner }, { i1, { ptr, i64, i64 } }, { i1, i1 }, { ptr, i64, i64 }, { ptr, i64, i64 }, { ptr, i64, i64 } }
%pruv_c_Status = type { i64 }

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
declare void @pruv_region_push_v1(ptr, ptr, i64, i64, i64)
declare i32 @pruv_region_check_v1(ptr)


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

define internal i64 @read__pruv_body(ptr noundef noalias nocapture readonly nonnull dereferenceable(214) %p.e) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Event, ptr %p.e
  %t2 = getelementptr inbounds %pruv_t_Event, ptr %p.e, i32 0, i32 4
  %t3 = load { ptr, i64, i64 }, ptr %t2
  %t4 = extractvalue { ptr, i64, i64 } %t3, 1
  ret i64 %t4
}

define i64 @pruv_abi_read(ptr %a.e) {
entry:
  %record.1 = icmp ne ptr %a.e, null
  %record.2 = ptrtoint ptr %a.e to i64
  %record.3 = and i64 %record.2, 7
  %record.4 = icmp eq i64 %record.3, 0
  %record.5 = and i1 %record.1, %record.4
  br i1 %record.5, label %record.6.ok, label %record.6.bad
record.6.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.0)
  unreachable
record.6.ok:
  %record.7 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.8 = load i64, ptr %record.7
  %record.9 = icmp ult i64 %record.8, 2
  br i1 %record.9, label %record.10.ok, label %record.10.bad
record.10.bad:
  call void @pruv_panic_repr(i64 %record.8, ptr @.str.0)
  unreachable
record.10.ok:
  %record.12 = icmp eq i64 %record.8, 1
  br i1 %record.12, label %record.11.active, label %record.11.done
record.11.active:
  %record.13 = getelementptr %pruv_v_EventKind__Text, ptr %record.7, i32 0, i32 1
  br label %record.11.done
record.11.done:
  %record.14 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.15 = load i8, ptr %record.14
  %record.16 = zext i8 %record.15 to i64
  %record.17 = icmp ult i64 %record.16, 2
  br i1 %record.17, label %record.18.ok, label %record.18.bad
record.18.bad:
  call void @pruv_panic_repr(i64 %record.16, ptr @.str.0)
  unreachable
record.18.ok:
  %record.19 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.20 = load i8, ptr %record.19
  %record.21 = zext i8 %record.20 to i64
  %record.22 = icmp ult i64 %record.21, 2
  br i1 %record.22, label %record.23.ok, label %record.23.bad
record.23.bad:
  call void @pruv_panic_repr(i64 %record.21, ptr @.str.0)
  unreachable
record.23.ok:
  %record.25 = icmp eq i64 %record.21, 1
  br i1 %record.25, label %record.24.active, label %record.24.done
record.24.active:
  %record.26 = getelementptr i8, ptr %record.19, i64 8
  br label %record.24.done
record.24.done:
  %record.27 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.28 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.29 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.30 = load i8, ptr %record.29
  %record.31 = zext i8 %record.30 to i64
  %record.32 = icmp ult i64 %record.31, 2
  br i1 %record.32, label %record.33.ok, label %record.33.bad
record.33.bad:
  call void @pruv_panic_repr(i64 %record.31, ptr @.str.0)
  unreachable
record.33.ok:
  %record.35 = icmp eq i64 %record.31, 1
  br i1 %record.35, label %record.34.active, label %record.34.done
record.34.active:
  %record.36 = getelementptr i8, ptr %record.29, i64 8
  %record.37 = getelementptr %pruv_t_Inner, ptr %record.36, i32 0, i32 0
  br label %record.34.done
record.34.done:
  %record.38 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.39 = load i8, ptr %record.38
  %record.40 = zext i8 %record.39 to i64
  %record.41 = icmp ult i64 %record.40, 2
  br i1 %record.41, label %record.42.ok, label %record.42.bad
record.42.bad:
  call void @pruv_panic_repr(i64 %record.40, ptr @.str.0)
  unreachable
record.42.ok:
  %record.44 = icmp eq i64 %record.40, 1
  br i1 %record.44, label %record.43.active, label %record.43.done
record.43.active:
  %record.45 = getelementptr i8, ptr %record.38, i64 8
  br label %record.43.done
record.43.done:
  %record.46 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.47 = load i8, ptr %record.46
  %record.48 = zext i8 %record.47 to i64
  %record.49 = icmp ult i64 %record.48, 2
  br i1 %record.49, label %record.50.ok, label %record.50.bad
record.50.bad:
  call void @pruv_panic_repr(i64 %record.48, ptr @.str.0)
  unreachable
record.50.ok:
  %record.52 = icmp eq i64 %record.48, 1
  br i1 %record.52, label %record.51.active, label %record.51.done
record.51.active:
  %record.53 = getelementptr i8, ptr %record.46, i64 1
  br label %record.51.done
record.51.done:
  %record.54 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.55 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.56 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.57 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.58 = load i64, ptr %record.57
  %record.60 = icmp eq i64 %record.58, 1
  br i1 %record.60, label %record.59.active, label %record.59.done
record.59.active:
  %record.61 = getelementptr %pruv_v_EventKind__Text, ptr %record.57, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.61, i64 1, i64 1)
  %record.62 = load ptr, ptr %record.61
  %record.63 = getelementptr i64, ptr %record.61, i64 1
  %record.64 = load i64, ptr %record.63
  br label %record.59.done
record.59.done:
  %record.65 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.66 = load i8, ptr %record.65
  %record.67 = zext i8 %record.66 to i64
  %record.68 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.69 = load i8, ptr %record.68
  %record.70 = zext i8 %record.69 to i64
  %record.72 = icmp eq i64 %record.70, 1
  br i1 %record.72, label %record.71.active, label %record.71.done
record.71.active:
  %record.73 = getelementptr i8, ptr %record.68, i64 8
  br label %record.71.done
record.71.done:
  %record.74 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.74, i64 1, i64 1)
  %record.75 = load ptr, ptr %record.74
  %record.76 = getelementptr i64, ptr %record.74, i64 1
  %record.77 = load i64, ptr %record.76
  %record.78 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.78, i64 8, i64 8)
  %record.79 = load ptr, ptr %record.78
  %record.80 = getelementptr i64, ptr %record.78, i64 1
  %record.81 = load i64, ptr %record.80
  %record.82 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.83 = load i8, ptr %record.82
  %record.84 = zext i8 %record.83 to i64
  %record.86 = icmp eq i64 %record.84, 1
  br i1 %record.86, label %record.85.active, label %record.85.done
record.85.active:
  %record.87 = getelementptr i8, ptr %record.82, i64 8
  %record.88 = getelementptr %pruv_t_Inner, ptr %record.87, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.88, i64 8, i64 8)
  %record.89 = load ptr, ptr %record.88
  %record.90 = getelementptr i64, ptr %record.88, i64 1
  %record.91 = load i64, ptr %record.90
  br label %record.85.done
record.85.done:
  %record.92 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.93 = load i8, ptr %record.92
  %record.94 = zext i8 %record.93 to i64
  %record.96 = icmp eq i64 %record.94, 1
  br i1 %record.96, label %record.95.active, label %record.95.done
record.95.active:
  %record.97 = getelementptr i8, ptr %record.92, i64 8
  call void @pruv_owned_check_v1(ptr %record.97, i64 1, i64 1)
  %record.98 = load ptr, ptr %record.97
  %record.99 = getelementptr i64, ptr %record.97, i64 1
  %record.100 = load i64, ptr %record.99
  br label %record.95.done
record.95.done:
  %record.101 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.102 = load i8, ptr %record.101
  %record.103 = zext i8 %record.102 to i64
  %record.105 = icmp eq i64 %record.103, 1
  br i1 %record.105, label %record.104.active, label %record.104.done
record.104.active:
  %record.106 = getelementptr i8, ptr %record.101, i64 1
  br label %record.104.done
record.104.done:
  %record.107 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.107, i64 1, i64 1)
  %record.108 = load ptr, ptr %record.107
  %record.109 = getelementptr i64, ptr %record.107, i64 1
  %record.110 = load i64, ptr %record.109
  %record.111 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.111, i64 24, i64 8)
  %record.112 = load ptr, ptr %record.111
  %record.113 = getelementptr i64, ptr %record.111, i64 1
  %record.114 = load i64, ptr %record.113
  %record.115 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.115, i64 24, i64 8)
  %record.116 = load ptr, ptr %record.115
  %record.117 = getelementptr i64, ptr %record.115, i64 1
  %record.118 = load i64, ptr %record.117
  %record.119 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.120 = load i64, ptr %record.119
  %record.122 = icmp eq i64 %record.120, 1
  br i1 %record.122, label %record.121.active, label %record.121.done
record.121.active:
  %record.123 = getelementptr %pruv_v_EventKind__Text, ptr %record.119, i32 0, i32 1
  %record.124 = load ptr, ptr %record.123
  %record.125 = getelementptr i64, ptr %record.123, i64 1
  %record.126 = load i64, ptr %record.125
  br label %record.121.done
record.121.done:
  %record.127 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.128 = load i8, ptr %record.127
  %record.129 = zext i8 %record.128 to i64
  %record.130 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.131 = load i8, ptr %record.130
  %record.132 = zext i8 %record.131 to i64
  %record.134 = icmp eq i64 %record.132, 1
  br i1 %record.134, label %record.133.active, label %record.133.done
record.133.active:
  %record.135 = getelementptr i8, ptr %record.130, i64 8
  br label %record.133.done
record.133.done:
  %record.136 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.137 = load ptr, ptr %record.136
  %record.138 = getelementptr i64, ptr %record.136, i64 1
  %record.139 = load i64, ptr %record.138
  %record.140 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.141 = load ptr, ptr %record.140
  %record.142 = getelementptr i64, ptr %record.140, i64 1
  %record.143 = load i64, ptr %record.142
  %record.144 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.145 = load i8, ptr %record.144
  %record.146 = zext i8 %record.145 to i64
  %record.148 = icmp eq i64 %record.146, 1
  br i1 %record.148, label %record.147.active, label %record.147.done
record.147.active:
  %record.149 = getelementptr i8, ptr %record.144, i64 8
  %record.150 = getelementptr %pruv_t_Inner, ptr %record.149, i32 0, i32 0
  %record.151 = load ptr, ptr %record.150
  %record.152 = getelementptr i64, ptr %record.150, i64 1
  %record.153 = load i64, ptr %record.152
  br label %record.147.done
record.147.done:
  %record.154 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.155 = load i8, ptr %record.154
  %record.156 = zext i8 %record.155 to i64
  %record.158 = icmp eq i64 %record.156, 1
  br i1 %record.158, label %record.157.active, label %record.157.done
record.157.active:
  %record.159 = getelementptr i8, ptr %record.154, i64 8
  %record.160 = load ptr, ptr %record.159
  %record.161 = getelementptr i64, ptr %record.159, i64 1
  %record.162 = load i64, ptr %record.161
  br label %record.157.done
record.157.done:
  %record.163 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.164 = load i8, ptr %record.163
  %record.165 = zext i8 %record.164 to i64
  %record.167 = icmp eq i64 %record.165, 1
  br i1 %record.167, label %record.166.active, label %record.166.done
record.166.active:
  %record.168 = getelementptr i8, ptr %record.163, i64 1
  br label %record.166.done
record.166.done:
  %record.169 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.170 = load ptr, ptr %record.169
  %record.171 = getelementptr i64, ptr %record.169, i64 1
  %record.172 = load i64, ptr %record.171
  %record.173 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.174 = load ptr, ptr %record.173
  %record.175 = getelementptr i64, ptr %record.173, i64 1
  %record.176 = load i64, ptr %record.175
  br label %elemchk.record.177.start
elemchk.record.177.start:
  br label %elemchk.record.177.loop
elemchk.record.177.loop:
  %elemchk.record.177.i = phi i64 [ 0, %elemchk.record.177.start ], [ %elemchk.record.177.next, %elemchk.record.177.latch ]
  %record.178 = icmp eq i64 %elemchk.record.177.i, %record.176
  br i1 %record.178, label %elemchk.record.177.done, label %elemchk.record.177.item
elemchk.record.177.item:
  %record.179 = getelementptr { ptr, i64, i64 }, ptr %record.174, i64 %elemchk.record.177.i
  call void @pruv_owned_check_v1(ptr %record.179, i64 1, i64 1)
  %record.180 = load ptr, ptr %record.179
  %record.181 = getelementptr i64, ptr %record.179, i64 1
  %record.182 = load i64, ptr %record.181
  %record.183 = load ptr, ptr %record.179
  %record.184 = getelementptr i64, ptr %record.179, i64 1
  %record.185 = load i64, ptr %record.184
  br label %elemchk.record.177.latch
elemchk.record.177.latch:
  %elemchk.record.177.next = add i64 %elemchk.record.177.i, 1
  br label %elemchk.record.177.loop
elemchk.record.177.done:
  %record.186 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.187 = load ptr, ptr %record.186
  %record.188 = getelementptr i64, ptr %record.186, i64 1
  %record.189 = load i64, ptr %record.188
  br label %elemchk.record.190.start
elemchk.record.190.start:
  br label %elemchk.record.190.loop
elemchk.record.190.loop:
  %elemchk.record.190.i = phi i64 [ 0, %elemchk.record.190.start ], [ %elemchk.record.190.next, %elemchk.record.190.latch ]
  %record.191 = icmp eq i64 %elemchk.record.190.i, %record.189
  br i1 %record.191, label %elemchk.record.190.done, label %elemchk.record.190.item
elemchk.record.190.item:
  %record.192 = getelementptr %pruv_t_Inner, ptr %record.187, i64 %elemchk.record.190.i
  %record.193 = getelementptr %pruv_t_Inner, ptr %record.192, i32 0, i32 0
  %record.194 = getelementptr %pruv_t_Inner, ptr %record.192, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.194, i64 8, i64 8)
  %record.195 = load ptr, ptr %record.194
  %record.196 = getelementptr i64, ptr %record.194, i64 1
  %record.197 = load i64, ptr %record.196
  %record.198 = getelementptr %pruv_t_Inner, ptr %record.192, i32 0, i32 0
  %record.199 = load ptr, ptr %record.198
  %record.200 = getelementptr i64, ptr %record.198, i64 1
  %record.201 = load i64, ptr %record.200
  br label %elemchk.record.190.latch
elemchk.record.190.latch:
  %elemchk.record.190.next = add i64 %elemchk.record.190.i, 1
  br label %elemchk.record.190.loop
elemchk.record.190.done:
  %record.202 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.203 = load i64, ptr %record.202
  %record.205 = icmp eq i64 %record.203, 1
  br i1 %record.205, label %record.204.active, label %record.204.done
record.204.active:
  %record.206 = getelementptr %pruv_v_EventKind__Text, ptr %record.202, i32 0, i32 1
  %record.207 = load ptr, ptr %record.206
  %record.208 = getelementptr i64, ptr %record.206, i64 1
  %record.209 = load i64, ptr %record.208
  br label %record.204.done
record.204.done:
  %record.210 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.211 = load i8, ptr %record.210
  %record.212 = zext i8 %record.211 to i64
  %record.213 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.214 = load i8, ptr %record.213
  %record.215 = zext i8 %record.214 to i64
  %record.217 = icmp eq i64 %record.215, 1
  br i1 %record.217, label %record.216.active, label %record.216.done
record.216.active:
  %record.218 = getelementptr i8, ptr %record.213, i64 8
  br label %record.216.done
record.216.done:
  %record.219 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.220 = load ptr, ptr %record.219
  %record.221 = getelementptr i64, ptr %record.219, i64 1
  %record.222 = load i64, ptr %record.221
  %record.223 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.224 = load ptr, ptr %record.223
  %record.225 = getelementptr i64, ptr %record.223, i64 1
  %record.226 = load i64, ptr %record.225
  %record.227 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.228 = load i8, ptr %record.227
  %record.229 = zext i8 %record.228 to i64
  %record.231 = icmp eq i64 %record.229, 1
  br i1 %record.231, label %record.230.active, label %record.230.done
record.230.active:
  %record.232 = getelementptr i8, ptr %record.227, i64 8
  %record.233 = getelementptr %pruv_t_Inner, ptr %record.232, i32 0, i32 0
  %record.234 = load ptr, ptr %record.233
  %record.235 = getelementptr i64, ptr %record.233, i64 1
  %record.236 = load i64, ptr %record.235
  br label %record.230.done
record.230.done:
  %record.237 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.238 = load i8, ptr %record.237
  %record.239 = zext i8 %record.238 to i64
  %record.241 = icmp eq i64 %record.239, 1
  br i1 %record.241, label %record.240.active, label %record.240.done
record.240.active:
  %record.242 = getelementptr i8, ptr %record.237, i64 8
  %record.243 = load ptr, ptr %record.242
  %record.244 = getelementptr i64, ptr %record.242, i64 1
  %record.245 = load i64, ptr %record.244
  br label %record.240.done
record.240.done:
  %record.246 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.247 = load i8, ptr %record.246
  %record.248 = zext i8 %record.247 to i64
  %record.250 = icmp eq i64 %record.248, 1
  br i1 %record.250, label %record.249.active, label %record.249.done
record.249.active:
  %record.251 = getelementptr i8, ptr %record.246, i64 1
  call void @pruv_check_bool(ptr %record.251, i64 1)
  br label %record.249.done
record.249.done:
  %record.252 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.253 = load ptr, ptr %record.252
  %record.254 = getelementptr i64, ptr %record.252, i64 1
  %record.255 = load i64, ptr %record.254
  call void @pruv_check_bool(ptr %record.253, i64 %record.255)
  %record.256 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.257 = load ptr, ptr %record.256
  %record.258 = getelementptr i64, ptr %record.256, i64 1
  %record.259 = load i64, ptr %record.258
  br label %elemchk.record.260.start
elemchk.record.260.start:
  br label %elemchk.record.260.loop
elemchk.record.260.loop:
  %elemchk.record.260.i = phi i64 [ 0, %elemchk.record.260.start ], [ %elemchk.record.260.next, %elemchk.record.260.latch ]
  %record.261 = icmp eq i64 %elemchk.record.260.i, %record.259
  br i1 %record.261, label %elemchk.record.260.done, label %elemchk.record.260.item
elemchk.record.260.item:
  %record.262 = getelementptr { ptr, i64, i64 }, ptr %record.257, i64 %elemchk.record.260.i
  %record.263 = load ptr, ptr %record.262
  %record.264 = getelementptr i64, ptr %record.262, i64 1
  %record.265 = load i64, ptr %record.264
  br label %elemchk.record.260.latch
elemchk.record.260.latch:
  %elemchk.record.260.next = add i64 %elemchk.record.260.i, 1
  br label %elemchk.record.260.loop
elemchk.record.260.done:
  %record.266 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.267 = load ptr, ptr %record.266
  %record.268 = getelementptr i64, ptr %record.266, i64 1
  %record.269 = load i64, ptr %record.268
  br label %elemchk.record.270.start
elemchk.record.270.start:
  br label %elemchk.record.270.loop
elemchk.record.270.loop:
  %elemchk.record.270.i = phi i64 [ 0, %elemchk.record.270.start ], [ %elemchk.record.270.next, %elemchk.record.270.latch ]
  %record.271 = icmp eq i64 %elemchk.record.270.i, %record.269
  br i1 %record.271, label %elemchk.record.270.done, label %elemchk.record.270.item
elemchk.record.270.item:
  %record.272 = getelementptr %pruv_t_Inner, ptr %record.267, i64 %elemchk.record.270.i
  %record.273 = getelementptr %pruv_t_Inner, ptr %record.272, i32 0, i32 0
  %record.274 = load ptr, ptr %record.273
  %record.275 = getelementptr i64, ptr %record.273, i64 1
  %record.276 = load i64, ptr %record.275
  br label %elemchk.record.270.latch
elemchk.record.270.latch:
  %elemchk.record.270.next = add i64 %elemchk.record.270.i, 1
  br label %elemchk.record.270.loop
elemchk.record.270.done:
  %record.277 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.278 = load i64, ptr %record.277
  %record.280 = icmp eq i64 %record.278, 1
  br i1 %record.280, label %record.279.active, label %record.279.done
record.279.active:
  %record.281 = getelementptr %pruv_v_EventKind__Text, ptr %record.277, i32 0, i32 1
  %record.282 = load ptr, ptr %record.281
  %record.283 = getelementptr i64, ptr %record.281, i64 1
  %record.284 = load i64, ptr %record.283
  call void @pruv_check_utf8(ptr %record.282, i64 %record.284)
  br label %record.279.done
record.279.done:
  %record.285 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.286 = load i8, ptr %record.285
  %record.287 = zext i8 %record.286 to i64
  %record.288 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.289 = load i8, ptr %record.288
  %record.290 = zext i8 %record.289 to i64
  %record.292 = icmp eq i64 %record.290, 1
  br i1 %record.292, label %record.291.active, label %record.291.done
record.291.active:
  %record.293 = getelementptr i8, ptr %record.288, i64 8
  br label %record.291.done
record.291.done:
  %record.294 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.295 = load ptr, ptr %record.294
  %record.296 = getelementptr i64, ptr %record.294, i64 1
  %record.297 = load i64, ptr %record.296
  call void @pruv_check_utf8(ptr %record.295, i64 %record.297)
  %record.298 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.299 = load ptr, ptr %record.298
  %record.300 = getelementptr i64, ptr %record.298, i64 1
  %record.301 = load i64, ptr %record.300
  %record.302 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.303 = load i8, ptr %record.302
  %record.304 = zext i8 %record.303 to i64
  %record.306 = icmp eq i64 %record.304, 1
  br i1 %record.306, label %record.305.active, label %record.305.done
record.305.active:
  %record.307 = getelementptr i8, ptr %record.302, i64 8
  %record.308 = getelementptr %pruv_t_Inner, ptr %record.307, i32 0, i32 0
  %record.309 = load ptr, ptr %record.308
  %record.310 = getelementptr i64, ptr %record.308, i64 1
  %record.311 = load i64, ptr %record.310
  br label %record.305.done
record.305.done:
  %record.312 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.313 = load i8, ptr %record.312
  %record.314 = zext i8 %record.313 to i64
  %record.316 = icmp eq i64 %record.314, 1
  br i1 %record.316, label %record.315.active, label %record.315.done
record.315.active:
  %record.317 = getelementptr i8, ptr %record.312, i64 8
  %record.318 = load ptr, ptr %record.317
  %record.319 = getelementptr i64, ptr %record.317, i64 1
  %record.320 = load i64, ptr %record.319
  call void @pruv_check_utf8(ptr %record.318, i64 %record.320)
  br label %record.315.done
record.315.done:
  %record.321 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.322 = load i8, ptr %record.321
  %record.323 = zext i8 %record.322 to i64
  %record.325 = icmp eq i64 %record.323, 1
  br i1 %record.325, label %record.324.active, label %record.324.done
record.324.active:
  %record.326 = getelementptr i8, ptr %record.321, i64 1
  br label %record.324.done
record.324.done:
  %record.327 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.328 = load ptr, ptr %record.327
  %record.329 = getelementptr i64, ptr %record.327, i64 1
  %record.330 = load i64, ptr %record.329
  %record.331 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.332 = load ptr, ptr %record.331
  %record.333 = getelementptr i64, ptr %record.331, i64 1
  %record.334 = load i64, ptr %record.333
  br label %elemchk.record.335.start
elemchk.record.335.start:
  br label %elemchk.record.335.loop
elemchk.record.335.loop:
  %elemchk.record.335.i = phi i64 [ 0, %elemchk.record.335.start ], [ %elemchk.record.335.next, %elemchk.record.335.latch ]
  %record.336 = icmp eq i64 %elemchk.record.335.i, %record.334
  br i1 %record.336, label %elemchk.record.335.done, label %elemchk.record.335.item
elemchk.record.335.item:
  %record.337 = getelementptr { ptr, i64, i64 }, ptr %record.332, i64 %elemchk.record.335.i
  %record.338 = load ptr, ptr %record.337
  %record.339 = getelementptr i64, ptr %record.337, i64 1
  %record.340 = load i64, ptr %record.339
  call void @pruv_check_utf8(ptr %record.338, i64 %record.340)
  br label %elemchk.record.335.latch
elemchk.record.335.latch:
  %elemchk.record.335.next = add i64 %elemchk.record.335.i, 1
  br label %elemchk.record.335.loop
elemchk.record.335.done:
  %record.341 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.342 = load ptr, ptr %record.341
  %record.343 = getelementptr i64, ptr %record.341, i64 1
  %record.344 = load i64, ptr %record.343
  br label %elemchk.record.345.start
elemchk.record.345.start:
  br label %elemchk.record.345.loop
elemchk.record.345.loop:
  %elemchk.record.345.i = phi i64 [ 0, %elemchk.record.345.start ], [ %elemchk.record.345.next, %elemchk.record.345.latch ]
  %record.346 = icmp eq i64 %elemchk.record.345.i, %record.344
  br i1 %record.346, label %elemchk.record.345.done, label %elemchk.record.345.item
elemchk.record.345.item:
  %record.347 = getelementptr %pruv_t_Inner, ptr %record.342, i64 %elemchk.record.345.i
  %record.348 = getelementptr %pruv_t_Inner, ptr %record.347, i32 0, i32 0
  %record.349 = load ptr, ptr %record.348
  %record.350 = getelementptr i64, ptr %record.348, i64 1
  %record.351 = load i64, ptr %record.350
  br label %elemchk.record.345.latch
elemchk.record.345.latch:
  %elemchk.record.345.next = add i64 %elemchk.record.345.i, 1
  br label %elemchk.record.345.loop
elemchk.record.345.done:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  %record.352 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.353 = load i64, ptr %record.352
  %record.355 = icmp eq i64 %record.353, 1
  br i1 %record.355, label %record.354.active, label %record.354.done
record.354.active:
  %record.356 = getelementptr %pruv_v_EventKind__Text, ptr %record.352, i32 0, i32 1
  %record.357 = load ptr, ptr %record.356
  %record.358 = getelementptr i64, ptr %record.356, i64 1
  %record.359 = load i64, ptr %record.358
  %record.360 = getelementptr i64, ptr %record.356, i64 2
  %record.361 = load i64, ptr %record.360
  call void @pruv_region_push_v1(ptr %regions, ptr %record.357, i64 %record.361, i64 1, i64 0)
  br label %record.354.done
record.354.done:
  %record.362 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.363 = load i8, ptr %record.362
  %record.364 = zext i8 %record.363 to i64
  %record.365 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.366 = load i8, ptr %record.365
  %record.367 = zext i8 %record.366 to i64
  %record.369 = icmp eq i64 %record.367, 1
  br i1 %record.369, label %record.368.active, label %record.368.done
record.368.active:
  %record.370 = getelementptr i8, ptr %record.365, i64 8
  br label %record.368.done
record.368.done:
  %record.371 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.372 = load ptr, ptr %record.371
  %record.373 = getelementptr i64, ptr %record.371, i64 1
  %record.374 = load i64, ptr %record.373
  %record.375 = getelementptr i64, ptr %record.371, i64 2
  %record.376 = load i64, ptr %record.375
  call void @pruv_region_push_v1(ptr %regions, ptr %record.372, i64 %record.376, i64 1, i64 0)
  %record.377 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.378 = load ptr, ptr %record.377
  %record.379 = getelementptr i64, ptr %record.377, i64 1
  %record.380 = load i64, ptr %record.379
  %record.381 = getelementptr i64, ptr %record.377, i64 2
  %record.382 = load i64, ptr %record.381
  call void @pruv_region_push_v1(ptr %regions, ptr %record.378, i64 %record.382, i64 8, i64 0)
  %record.383 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.384 = load i8, ptr %record.383
  %record.385 = zext i8 %record.384 to i64
  %record.387 = icmp eq i64 %record.385, 1
  br i1 %record.387, label %record.386.active, label %record.386.done
record.386.active:
  %record.388 = getelementptr i8, ptr %record.383, i64 8
  %record.389 = getelementptr %pruv_t_Inner, ptr %record.388, i32 0, i32 0
  %record.390 = load ptr, ptr %record.389
  %record.391 = getelementptr i64, ptr %record.389, i64 1
  %record.392 = load i64, ptr %record.391
  %record.393 = getelementptr i64, ptr %record.389, i64 2
  %record.394 = load i64, ptr %record.393
  call void @pruv_region_push_v1(ptr %regions, ptr %record.390, i64 %record.394, i64 8, i64 0)
  br label %record.386.done
record.386.done:
  %record.395 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.396 = load i8, ptr %record.395
  %record.397 = zext i8 %record.396 to i64
  %record.399 = icmp eq i64 %record.397, 1
  br i1 %record.399, label %record.398.active, label %record.398.done
record.398.active:
  %record.400 = getelementptr i8, ptr %record.395, i64 8
  %record.401 = load ptr, ptr %record.400
  %record.402 = getelementptr i64, ptr %record.400, i64 1
  %record.403 = load i64, ptr %record.402
  %record.404 = getelementptr i64, ptr %record.400, i64 2
  %record.405 = load i64, ptr %record.404
  call void @pruv_region_push_v1(ptr %regions, ptr %record.401, i64 %record.405, i64 1, i64 0)
  br label %record.398.done
record.398.done:
  %record.406 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.407 = load i8, ptr %record.406
  %record.408 = zext i8 %record.407 to i64
  %record.410 = icmp eq i64 %record.408, 1
  br i1 %record.410, label %record.409.active, label %record.409.done
record.409.active:
  %record.411 = getelementptr i8, ptr %record.406, i64 1
  br label %record.409.done
record.409.done:
  %record.412 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.413 = load ptr, ptr %record.412
  %record.414 = getelementptr i64, ptr %record.412, i64 1
  %record.415 = load i64, ptr %record.414
  %record.416 = getelementptr i64, ptr %record.412, i64 2
  %record.417 = load i64, ptr %record.416
  call void @pruv_region_push_v1(ptr %regions, ptr %record.413, i64 %record.417, i64 1, i64 0)
  %record.418 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.419 = load ptr, ptr %record.418
  %record.420 = getelementptr i64, ptr %record.418, i64 1
  %record.421 = load i64, ptr %record.420
  %record.422 = getelementptr i64, ptr %record.418, i64 2
  %record.423 = load i64, ptr %record.422
  call void @pruv_region_push_v1(ptr %regions, ptr %record.419, i64 %record.423, i64 24, i64 0)
  br label %record.424.start
record.424.start:
  br label %record.424.loop
record.424.loop:
  %record.424.i = phi i64 [ 0, %record.424.start ], [ %record.424.next, %record.424.latch ]
  %record.425 = icmp eq i64 %record.424.i, %record.421
  br i1 %record.425, label %record.424.done, label %record.424.item
record.424.item:
  %record.426 = getelementptr { ptr, i64, i64 }, ptr %record.419, i64 %record.424.i
  %record.427 = load ptr, ptr %record.426
  %record.428 = getelementptr i64, ptr %record.426, i64 1
  %record.429 = load i64, ptr %record.428
  %record.430 = getelementptr i64, ptr %record.426, i64 2
  %record.431 = load i64, ptr %record.430
  call void @pruv_region_push_v1(ptr %regions, ptr %record.427, i64 %record.431, i64 1, i64 0)
  br label %record.424.latch
record.424.latch:
  %record.424.next = add i64 %record.424.i, 1
  br label %record.424.loop
record.424.done:
  %record.432 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.433 = load ptr, ptr %record.432
  %record.434 = getelementptr i64, ptr %record.432, i64 1
  %record.435 = load i64, ptr %record.434
  %record.436 = getelementptr i64, ptr %record.432, i64 2
  %record.437 = load i64, ptr %record.436
  call void @pruv_region_push_v1(ptr %regions, ptr %record.433, i64 %record.437, i64 24, i64 0)
  br label %record.438.start
record.438.start:
  br label %record.438.loop
record.438.loop:
  %record.438.i = phi i64 [ 0, %record.438.start ], [ %record.438.next, %record.438.latch ]
  %record.439 = icmp eq i64 %record.438.i, %record.435
  br i1 %record.439, label %record.438.done, label %record.438.item
record.438.item:
  %record.440 = getelementptr %pruv_t_Inner, ptr %record.433, i64 %record.438.i
  %record.441 = getelementptr %pruv_t_Inner, ptr %record.440, i32 0, i32 0
  %record.442 = load ptr, ptr %record.441
  %record.443 = getelementptr i64, ptr %record.441, i64 1
  %record.444 = load i64, ptr %record.443
  %record.445 = getelementptr i64, ptr %record.441, i64 2
  %record.446 = load i64, ptr %record.445
  call void @pruv_region_push_v1(ptr %regions, ptr %record.442, i64 %record.446, i64 8, i64 0)
  br label %record.438.latch
record.438.latch:
  %record.438.next = add i64 %record.438.i, 1
  br label %record.438.loop
record.438.done:
  %record.447 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.448 = icmp eq i32 %record.447, 0
  br i1 %record.448, label %record.449.ok, label %record.449.bad
record.449.bad:
  call void @pruv_panic_requires(ptr @.str.1, ptr @.str.2)
  unreachable
record.449.ok:
  %r = call i64 @read__pruv_body(ptr %a.e)
  ret i64 %r
}

define i64 @pruv_abi_read__typed(ptr %a.e) alwaysinline {
entry:
  %r = call i64 @read__pruv_body(ptr %a.e)
  ret i64 %r
}

define internal void @keep__pruv_body(ptr noundef nonnull dereferenceable(214) %out, ptr noundef noalias nonnull dereferenceable(214) %p.e) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Event, ptr %p.e
  store %pruv_t_Event zeroinitializer, ptr %p.e
  call void @pruv_drop__Event(ptr %p.e)
  store %pruv_t_Event %t1, ptr %out
  ret void
}

define void @pruv_abi_keep(ptr %a.e, ptr %out) {
entry:
  %record.1 = icmp ne ptr %a.e, null
  %record.2 = ptrtoint ptr %a.e to i64
  %record.3 = and i64 %record.2, 7
  %record.4 = icmp eq i64 %record.3, 0
  %record.5 = and i1 %record.1, %record.4
  br i1 %record.5, label %record.6.ok, label %record.6.bad
record.6.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.0)
  unreachable
record.6.ok:
  %record.7 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.8 = load i64, ptr %record.7
  %record.9 = icmp ult i64 %record.8, 2
  br i1 %record.9, label %record.10.ok, label %record.10.bad
record.10.bad:
  call void @pruv_panic_repr(i64 %record.8, ptr @.str.0)
  unreachable
record.10.ok:
  %record.12 = icmp eq i64 %record.8, 1
  br i1 %record.12, label %record.11.active, label %record.11.done
record.11.active:
  %record.13 = getelementptr %pruv_v_EventKind__Text, ptr %record.7, i32 0, i32 1
  br label %record.11.done
record.11.done:
  %record.14 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.15 = load i8, ptr %record.14
  %record.16 = zext i8 %record.15 to i64
  %record.17 = icmp ult i64 %record.16, 2
  br i1 %record.17, label %record.18.ok, label %record.18.bad
record.18.bad:
  call void @pruv_panic_repr(i64 %record.16, ptr @.str.0)
  unreachable
record.18.ok:
  %record.19 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.20 = load i8, ptr %record.19
  %record.21 = zext i8 %record.20 to i64
  %record.22 = icmp ult i64 %record.21, 2
  br i1 %record.22, label %record.23.ok, label %record.23.bad
record.23.bad:
  call void @pruv_panic_repr(i64 %record.21, ptr @.str.0)
  unreachable
record.23.ok:
  %record.25 = icmp eq i64 %record.21, 1
  br i1 %record.25, label %record.24.active, label %record.24.done
record.24.active:
  %record.26 = getelementptr i8, ptr %record.19, i64 8
  br label %record.24.done
record.24.done:
  %record.27 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.28 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.29 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.30 = load i8, ptr %record.29
  %record.31 = zext i8 %record.30 to i64
  %record.32 = icmp ult i64 %record.31, 2
  br i1 %record.32, label %record.33.ok, label %record.33.bad
record.33.bad:
  call void @pruv_panic_repr(i64 %record.31, ptr @.str.0)
  unreachable
record.33.ok:
  %record.35 = icmp eq i64 %record.31, 1
  br i1 %record.35, label %record.34.active, label %record.34.done
record.34.active:
  %record.36 = getelementptr i8, ptr %record.29, i64 8
  %record.37 = getelementptr %pruv_t_Inner, ptr %record.36, i32 0, i32 0
  br label %record.34.done
record.34.done:
  %record.38 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.39 = load i8, ptr %record.38
  %record.40 = zext i8 %record.39 to i64
  %record.41 = icmp ult i64 %record.40, 2
  br i1 %record.41, label %record.42.ok, label %record.42.bad
record.42.bad:
  call void @pruv_panic_repr(i64 %record.40, ptr @.str.0)
  unreachable
record.42.ok:
  %record.44 = icmp eq i64 %record.40, 1
  br i1 %record.44, label %record.43.active, label %record.43.done
record.43.active:
  %record.45 = getelementptr i8, ptr %record.38, i64 8
  br label %record.43.done
record.43.done:
  %record.46 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.47 = load i8, ptr %record.46
  %record.48 = zext i8 %record.47 to i64
  %record.49 = icmp ult i64 %record.48, 2
  br i1 %record.49, label %record.50.ok, label %record.50.bad
record.50.bad:
  call void @pruv_panic_repr(i64 %record.48, ptr @.str.0)
  unreachable
record.50.ok:
  %record.52 = icmp eq i64 %record.48, 1
  br i1 %record.52, label %record.51.active, label %record.51.done
record.51.active:
  %record.53 = getelementptr i8, ptr %record.46, i64 1
  br label %record.51.done
record.51.done:
  %record.54 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.55 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.56 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.57 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.58 = load i64, ptr %record.57
  %record.60 = icmp eq i64 %record.58, 1
  br i1 %record.60, label %record.59.active, label %record.59.done
record.59.active:
  %record.61 = getelementptr %pruv_v_EventKind__Text, ptr %record.57, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.61, i64 1, i64 1)
  %record.62 = load ptr, ptr %record.61
  %record.63 = getelementptr i64, ptr %record.61, i64 1
  %record.64 = load i64, ptr %record.63
  br label %record.59.done
record.59.done:
  %record.65 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.66 = load i8, ptr %record.65
  %record.67 = zext i8 %record.66 to i64
  %record.68 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.69 = load i8, ptr %record.68
  %record.70 = zext i8 %record.69 to i64
  %record.72 = icmp eq i64 %record.70, 1
  br i1 %record.72, label %record.71.active, label %record.71.done
record.71.active:
  %record.73 = getelementptr i8, ptr %record.68, i64 8
  br label %record.71.done
record.71.done:
  %record.74 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.74, i64 1, i64 1)
  %record.75 = load ptr, ptr %record.74
  %record.76 = getelementptr i64, ptr %record.74, i64 1
  %record.77 = load i64, ptr %record.76
  %record.78 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.78, i64 8, i64 8)
  %record.79 = load ptr, ptr %record.78
  %record.80 = getelementptr i64, ptr %record.78, i64 1
  %record.81 = load i64, ptr %record.80
  %record.82 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.83 = load i8, ptr %record.82
  %record.84 = zext i8 %record.83 to i64
  %record.86 = icmp eq i64 %record.84, 1
  br i1 %record.86, label %record.85.active, label %record.85.done
record.85.active:
  %record.87 = getelementptr i8, ptr %record.82, i64 8
  %record.88 = getelementptr %pruv_t_Inner, ptr %record.87, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.88, i64 8, i64 8)
  %record.89 = load ptr, ptr %record.88
  %record.90 = getelementptr i64, ptr %record.88, i64 1
  %record.91 = load i64, ptr %record.90
  br label %record.85.done
record.85.done:
  %record.92 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.93 = load i8, ptr %record.92
  %record.94 = zext i8 %record.93 to i64
  %record.96 = icmp eq i64 %record.94, 1
  br i1 %record.96, label %record.95.active, label %record.95.done
record.95.active:
  %record.97 = getelementptr i8, ptr %record.92, i64 8
  call void @pruv_owned_check_v1(ptr %record.97, i64 1, i64 1)
  %record.98 = load ptr, ptr %record.97
  %record.99 = getelementptr i64, ptr %record.97, i64 1
  %record.100 = load i64, ptr %record.99
  br label %record.95.done
record.95.done:
  %record.101 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.102 = load i8, ptr %record.101
  %record.103 = zext i8 %record.102 to i64
  %record.105 = icmp eq i64 %record.103, 1
  br i1 %record.105, label %record.104.active, label %record.104.done
record.104.active:
  %record.106 = getelementptr i8, ptr %record.101, i64 1
  br label %record.104.done
record.104.done:
  %record.107 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.107, i64 1, i64 1)
  %record.108 = load ptr, ptr %record.107
  %record.109 = getelementptr i64, ptr %record.107, i64 1
  %record.110 = load i64, ptr %record.109
  %record.111 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.111, i64 24, i64 8)
  %record.112 = load ptr, ptr %record.111
  %record.113 = getelementptr i64, ptr %record.111, i64 1
  %record.114 = load i64, ptr %record.113
  %record.115 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.115, i64 24, i64 8)
  %record.116 = load ptr, ptr %record.115
  %record.117 = getelementptr i64, ptr %record.115, i64 1
  %record.118 = load i64, ptr %record.117
  %record.119 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.120 = load i64, ptr %record.119
  %record.122 = icmp eq i64 %record.120, 1
  br i1 %record.122, label %record.121.active, label %record.121.done
record.121.active:
  %record.123 = getelementptr %pruv_v_EventKind__Text, ptr %record.119, i32 0, i32 1
  %record.124 = load ptr, ptr %record.123
  %record.125 = getelementptr i64, ptr %record.123, i64 1
  %record.126 = load i64, ptr %record.125
  br label %record.121.done
record.121.done:
  %record.127 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.128 = load i8, ptr %record.127
  %record.129 = zext i8 %record.128 to i64
  %record.130 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.131 = load i8, ptr %record.130
  %record.132 = zext i8 %record.131 to i64
  %record.134 = icmp eq i64 %record.132, 1
  br i1 %record.134, label %record.133.active, label %record.133.done
record.133.active:
  %record.135 = getelementptr i8, ptr %record.130, i64 8
  br label %record.133.done
record.133.done:
  %record.136 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.137 = load ptr, ptr %record.136
  %record.138 = getelementptr i64, ptr %record.136, i64 1
  %record.139 = load i64, ptr %record.138
  %record.140 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.141 = load ptr, ptr %record.140
  %record.142 = getelementptr i64, ptr %record.140, i64 1
  %record.143 = load i64, ptr %record.142
  %record.144 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.145 = load i8, ptr %record.144
  %record.146 = zext i8 %record.145 to i64
  %record.148 = icmp eq i64 %record.146, 1
  br i1 %record.148, label %record.147.active, label %record.147.done
record.147.active:
  %record.149 = getelementptr i8, ptr %record.144, i64 8
  %record.150 = getelementptr %pruv_t_Inner, ptr %record.149, i32 0, i32 0
  %record.151 = load ptr, ptr %record.150
  %record.152 = getelementptr i64, ptr %record.150, i64 1
  %record.153 = load i64, ptr %record.152
  br label %record.147.done
record.147.done:
  %record.154 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.155 = load i8, ptr %record.154
  %record.156 = zext i8 %record.155 to i64
  %record.158 = icmp eq i64 %record.156, 1
  br i1 %record.158, label %record.157.active, label %record.157.done
record.157.active:
  %record.159 = getelementptr i8, ptr %record.154, i64 8
  %record.160 = load ptr, ptr %record.159
  %record.161 = getelementptr i64, ptr %record.159, i64 1
  %record.162 = load i64, ptr %record.161
  br label %record.157.done
record.157.done:
  %record.163 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.164 = load i8, ptr %record.163
  %record.165 = zext i8 %record.164 to i64
  %record.167 = icmp eq i64 %record.165, 1
  br i1 %record.167, label %record.166.active, label %record.166.done
record.166.active:
  %record.168 = getelementptr i8, ptr %record.163, i64 1
  br label %record.166.done
record.166.done:
  %record.169 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.170 = load ptr, ptr %record.169
  %record.171 = getelementptr i64, ptr %record.169, i64 1
  %record.172 = load i64, ptr %record.171
  %record.173 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.174 = load ptr, ptr %record.173
  %record.175 = getelementptr i64, ptr %record.173, i64 1
  %record.176 = load i64, ptr %record.175
  br label %elemchk.record.177.start
elemchk.record.177.start:
  br label %elemchk.record.177.loop
elemchk.record.177.loop:
  %elemchk.record.177.i = phi i64 [ 0, %elemchk.record.177.start ], [ %elemchk.record.177.next, %elemchk.record.177.latch ]
  %record.178 = icmp eq i64 %elemchk.record.177.i, %record.176
  br i1 %record.178, label %elemchk.record.177.done, label %elemchk.record.177.item
elemchk.record.177.item:
  %record.179 = getelementptr { ptr, i64, i64 }, ptr %record.174, i64 %elemchk.record.177.i
  call void @pruv_owned_check_v1(ptr %record.179, i64 1, i64 1)
  %record.180 = load ptr, ptr %record.179
  %record.181 = getelementptr i64, ptr %record.179, i64 1
  %record.182 = load i64, ptr %record.181
  %record.183 = load ptr, ptr %record.179
  %record.184 = getelementptr i64, ptr %record.179, i64 1
  %record.185 = load i64, ptr %record.184
  br label %elemchk.record.177.latch
elemchk.record.177.latch:
  %elemchk.record.177.next = add i64 %elemchk.record.177.i, 1
  br label %elemchk.record.177.loop
elemchk.record.177.done:
  %record.186 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.187 = load ptr, ptr %record.186
  %record.188 = getelementptr i64, ptr %record.186, i64 1
  %record.189 = load i64, ptr %record.188
  br label %elemchk.record.190.start
elemchk.record.190.start:
  br label %elemchk.record.190.loop
elemchk.record.190.loop:
  %elemchk.record.190.i = phi i64 [ 0, %elemchk.record.190.start ], [ %elemchk.record.190.next, %elemchk.record.190.latch ]
  %record.191 = icmp eq i64 %elemchk.record.190.i, %record.189
  br i1 %record.191, label %elemchk.record.190.done, label %elemchk.record.190.item
elemchk.record.190.item:
  %record.192 = getelementptr %pruv_t_Inner, ptr %record.187, i64 %elemchk.record.190.i
  %record.193 = getelementptr %pruv_t_Inner, ptr %record.192, i32 0, i32 0
  %record.194 = getelementptr %pruv_t_Inner, ptr %record.192, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.194, i64 8, i64 8)
  %record.195 = load ptr, ptr %record.194
  %record.196 = getelementptr i64, ptr %record.194, i64 1
  %record.197 = load i64, ptr %record.196
  %record.198 = getelementptr %pruv_t_Inner, ptr %record.192, i32 0, i32 0
  %record.199 = load ptr, ptr %record.198
  %record.200 = getelementptr i64, ptr %record.198, i64 1
  %record.201 = load i64, ptr %record.200
  br label %elemchk.record.190.latch
elemchk.record.190.latch:
  %elemchk.record.190.next = add i64 %elemchk.record.190.i, 1
  br label %elemchk.record.190.loop
elemchk.record.190.done:
  %record.202 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.203 = load i64, ptr %record.202
  %record.205 = icmp eq i64 %record.203, 1
  br i1 %record.205, label %record.204.active, label %record.204.done
record.204.active:
  %record.206 = getelementptr %pruv_v_EventKind__Text, ptr %record.202, i32 0, i32 1
  %record.207 = load ptr, ptr %record.206
  %record.208 = getelementptr i64, ptr %record.206, i64 1
  %record.209 = load i64, ptr %record.208
  br label %record.204.done
record.204.done:
  %record.210 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.211 = load i8, ptr %record.210
  %record.212 = zext i8 %record.211 to i64
  %record.213 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.214 = load i8, ptr %record.213
  %record.215 = zext i8 %record.214 to i64
  %record.217 = icmp eq i64 %record.215, 1
  br i1 %record.217, label %record.216.active, label %record.216.done
record.216.active:
  %record.218 = getelementptr i8, ptr %record.213, i64 8
  br label %record.216.done
record.216.done:
  %record.219 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.220 = load ptr, ptr %record.219
  %record.221 = getelementptr i64, ptr %record.219, i64 1
  %record.222 = load i64, ptr %record.221
  %record.223 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.224 = load ptr, ptr %record.223
  %record.225 = getelementptr i64, ptr %record.223, i64 1
  %record.226 = load i64, ptr %record.225
  %record.227 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.228 = load i8, ptr %record.227
  %record.229 = zext i8 %record.228 to i64
  %record.231 = icmp eq i64 %record.229, 1
  br i1 %record.231, label %record.230.active, label %record.230.done
record.230.active:
  %record.232 = getelementptr i8, ptr %record.227, i64 8
  %record.233 = getelementptr %pruv_t_Inner, ptr %record.232, i32 0, i32 0
  %record.234 = load ptr, ptr %record.233
  %record.235 = getelementptr i64, ptr %record.233, i64 1
  %record.236 = load i64, ptr %record.235
  br label %record.230.done
record.230.done:
  %record.237 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.238 = load i8, ptr %record.237
  %record.239 = zext i8 %record.238 to i64
  %record.241 = icmp eq i64 %record.239, 1
  br i1 %record.241, label %record.240.active, label %record.240.done
record.240.active:
  %record.242 = getelementptr i8, ptr %record.237, i64 8
  %record.243 = load ptr, ptr %record.242
  %record.244 = getelementptr i64, ptr %record.242, i64 1
  %record.245 = load i64, ptr %record.244
  br label %record.240.done
record.240.done:
  %record.246 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.247 = load i8, ptr %record.246
  %record.248 = zext i8 %record.247 to i64
  %record.250 = icmp eq i64 %record.248, 1
  br i1 %record.250, label %record.249.active, label %record.249.done
record.249.active:
  %record.251 = getelementptr i8, ptr %record.246, i64 1
  call void @pruv_check_bool(ptr %record.251, i64 1)
  br label %record.249.done
record.249.done:
  %record.252 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.253 = load ptr, ptr %record.252
  %record.254 = getelementptr i64, ptr %record.252, i64 1
  %record.255 = load i64, ptr %record.254
  call void @pruv_check_bool(ptr %record.253, i64 %record.255)
  %record.256 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.257 = load ptr, ptr %record.256
  %record.258 = getelementptr i64, ptr %record.256, i64 1
  %record.259 = load i64, ptr %record.258
  br label %elemchk.record.260.start
elemchk.record.260.start:
  br label %elemchk.record.260.loop
elemchk.record.260.loop:
  %elemchk.record.260.i = phi i64 [ 0, %elemchk.record.260.start ], [ %elemchk.record.260.next, %elemchk.record.260.latch ]
  %record.261 = icmp eq i64 %elemchk.record.260.i, %record.259
  br i1 %record.261, label %elemchk.record.260.done, label %elemchk.record.260.item
elemchk.record.260.item:
  %record.262 = getelementptr { ptr, i64, i64 }, ptr %record.257, i64 %elemchk.record.260.i
  %record.263 = load ptr, ptr %record.262
  %record.264 = getelementptr i64, ptr %record.262, i64 1
  %record.265 = load i64, ptr %record.264
  br label %elemchk.record.260.latch
elemchk.record.260.latch:
  %elemchk.record.260.next = add i64 %elemchk.record.260.i, 1
  br label %elemchk.record.260.loop
elemchk.record.260.done:
  %record.266 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.267 = load ptr, ptr %record.266
  %record.268 = getelementptr i64, ptr %record.266, i64 1
  %record.269 = load i64, ptr %record.268
  br label %elemchk.record.270.start
elemchk.record.270.start:
  br label %elemchk.record.270.loop
elemchk.record.270.loop:
  %elemchk.record.270.i = phi i64 [ 0, %elemchk.record.270.start ], [ %elemchk.record.270.next, %elemchk.record.270.latch ]
  %record.271 = icmp eq i64 %elemchk.record.270.i, %record.269
  br i1 %record.271, label %elemchk.record.270.done, label %elemchk.record.270.item
elemchk.record.270.item:
  %record.272 = getelementptr %pruv_t_Inner, ptr %record.267, i64 %elemchk.record.270.i
  %record.273 = getelementptr %pruv_t_Inner, ptr %record.272, i32 0, i32 0
  %record.274 = load ptr, ptr %record.273
  %record.275 = getelementptr i64, ptr %record.273, i64 1
  %record.276 = load i64, ptr %record.275
  br label %elemchk.record.270.latch
elemchk.record.270.latch:
  %elemchk.record.270.next = add i64 %elemchk.record.270.i, 1
  br label %elemchk.record.270.loop
elemchk.record.270.done:
  %record.277 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.278 = load i64, ptr %record.277
  %record.280 = icmp eq i64 %record.278, 1
  br i1 %record.280, label %record.279.active, label %record.279.done
record.279.active:
  %record.281 = getelementptr %pruv_v_EventKind__Text, ptr %record.277, i32 0, i32 1
  %record.282 = load ptr, ptr %record.281
  %record.283 = getelementptr i64, ptr %record.281, i64 1
  %record.284 = load i64, ptr %record.283
  call void @pruv_check_utf8(ptr %record.282, i64 %record.284)
  br label %record.279.done
record.279.done:
  %record.285 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.286 = load i8, ptr %record.285
  %record.287 = zext i8 %record.286 to i64
  %record.288 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.289 = load i8, ptr %record.288
  %record.290 = zext i8 %record.289 to i64
  %record.292 = icmp eq i64 %record.290, 1
  br i1 %record.292, label %record.291.active, label %record.291.done
record.291.active:
  %record.293 = getelementptr i8, ptr %record.288, i64 8
  br label %record.291.done
record.291.done:
  %record.294 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.295 = load ptr, ptr %record.294
  %record.296 = getelementptr i64, ptr %record.294, i64 1
  %record.297 = load i64, ptr %record.296
  call void @pruv_check_utf8(ptr %record.295, i64 %record.297)
  %record.298 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.299 = load ptr, ptr %record.298
  %record.300 = getelementptr i64, ptr %record.298, i64 1
  %record.301 = load i64, ptr %record.300
  %record.302 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.303 = load i8, ptr %record.302
  %record.304 = zext i8 %record.303 to i64
  %record.306 = icmp eq i64 %record.304, 1
  br i1 %record.306, label %record.305.active, label %record.305.done
record.305.active:
  %record.307 = getelementptr i8, ptr %record.302, i64 8
  %record.308 = getelementptr %pruv_t_Inner, ptr %record.307, i32 0, i32 0
  %record.309 = load ptr, ptr %record.308
  %record.310 = getelementptr i64, ptr %record.308, i64 1
  %record.311 = load i64, ptr %record.310
  br label %record.305.done
record.305.done:
  %record.312 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.313 = load i8, ptr %record.312
  %record.314 = zext i8 %record.313 to i64
  %record.316 = icmp eq i64 %record.314, 1
  br i1 %record.316, label %record.315.active, label %record.315.done
record.315.active:
  %record.317 = getelementptr i8, ptr %record.312, i64 8
  %record.318 = load ptr, ptr %record.317
  %record.319 = getelementptr i64, ptr %record.317, i64 1
  %record.320 = load i64, ptr %record.319
  call void @pruv_check_utf8(ptr %record.318, i64 %record.320)
  br label %record.315.done
record.315.done:
  %record.321 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.322 = load i8, ptr %record.321
  %record.323 = zext i8 %record.322 to i64
  %record.325 = icmp eq i64 %record.323, 1
  br i1 %record.325, label %record.324.active, label %record.324.done
record.324.active:
  %record.326 = getelementptr i8, ptr %record.321, i64 1
  br label %record.324.done
record.324.done:
  %record.327 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.328 = load ptr, ptr %record.327
  %record.329 = getelementptr i64, ptr %record.327, i64 1
  %record.330 = load i64, ptr %record.329
  %record.331 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.332 = load ptr, ptr %record.331
  %record.333 = getelementptr i64, ptr %record.331, i64 1
  %record.334 = load i64, ptr %record.333
  br label %elemchk.record.335.start
elemchk.record.335.start:
  br label %elemchk.record.335.loop
elemchk.record.335.loop:
  %elemchk.record.335.i = phi i64 [ 0, %elemchk.record.335.start ], [ %elemchk.record.335.next, %elemchk.record.335.latch ]
  %record.336 = icmp eq i64 %elemchk.record.335.i, %record.334
  br i1 %record.336, label %elemchk.record.335.done, label %elemchk.record.335.item
elemchk.record.335.item:
  %record.337 = getelementptr { ptr, i64, i64 }, ptr %record.332, i64 %elemchk.record.335.i
  %record.338 = load ptr, ptr %record.337
  %record.339 = getelementptr i64, ptr %record.337, i64 1
  %record.340 = load i64, ptr %record.339
  call void @pruv_check_utf8(ptr %record.338, i64 %record.340)
  br label %elemchk.record.335.latch
elemchk.record.335.latch:
  %elemchk.record.335.next = add i64 %elemchk.record.335.i, 1
  br label %elemchk.record.335.loop
elemchk.record.335.done:
  %record.341 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.342 = load ptr, ptr %record.341
  %record.343 = getelementptr i64, ptr %record.341, i64 1
  %record.344 = load i64, ptr %record.343
  br label %elemchk.record.345.start
elemchk.record.345.start:
  br label %elemchk.record.345.loop
elemchk.record.345.loop:
  %elemchk.record.345.i = phi i64 [ 0, %elemchk.record.345.start ], [ %elemchk.record.345.next, %elemchk.record.345.latch ]
  %record.346 = icmp eq i64 %elemchk.record.345.i, %record.344
  br i1 %record.346, label %elemchk.record.345.done, label %elemchk.record.345.item
elemchk.record.345.item:
  %record.347 = getelementptr %pruv_t_Inner, ptr %record.342, i64 %elemchk.record.345.i
  %record.348 = getelementptr %pruv_t_Inner, ptr %record.347, i32 0, i32 0
  %record.349 = load ptr, ptr %record.348
  %record.350 = getelementptr i64, ptr %record.348, i64 1
  %record.351 = load i64, ptr %record.350
  br label %elemchk.record.345.latch
elemchk.record.345.latch:
  %elemchk.record.345.next = add i64 %elemchk.record.345.i, 1
  br label %elemchk.record.345.loop
elemchk.record.345.done:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  call void @pruv_region_push_v1(ptr %regions, ptr %out, i64 248, i64 1, i64 1)
  %record.352 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.353 = load i64, ptr %record.352
  %record.355 = icmp eq i64 %record.353, 1
  br i1 %record.355, label %record.354.active, label %record.354.done
record.354.active:
  %record.356 = getelementptr %pruv_v_EventKind__Text, ptr %record.352, i32 0, i32 1
  %record.357 = load ptr, ptr %record.356
  %record.358 = getelementptr i64, ptr %record.356, i64 1
  %record.359 = load i64, ptr %record.358
  %record.360 = getelementptr i64, ptr %record.356, i64 2
  %record.361 = load i64, ptr %record.360
  call void @pruv_region_push_v1(ptr %regions, ptr %record.357, i64 %record.361, i64 1, i64 0)
  br label %record.354.done
record.354.done:
  %record.362 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.363 = load i8, ptr %record.362
  %record.364 = zext i8 %record.363 to i64
  %record.365 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.366 = load i8, ptr %record.365
  %record.367 = zext i8 %record.366 to i64
  %record.369 = icmp eq i64 %record.367, 1
  br i1 %record.369, label %record.368.active, label %record.368.done
record.368.active:
  %record.370 = getelementptr i8, ptr %record.365, i64 8
  br label %record.368.done
record.368.done:
  %record.371 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.372 = load ptr, ptr %record.371
  %record.373 = getelementptr i64, ptr %record.371, i64 1
  %record.374 = load i64, ptr %record.373
  %record.375 = getelementptr i64, ptr %record.371, i64 2
  %record.376 = load i64, ptr %record.375
  call void @pruv_region_push_v1(ptr %regions, ptr %record.372, i64 %record.376, i64 1, i64 0)
  %record.377 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.378 = load ptr, ptr %record.377
  %record.379 = getelementptr i64, ptr %record.377, i64 1
  %record.380 = load i64, ptr %record.379
  %record.381 = getelementptr i64, ptr %record.377, i64 2
  %record.382 = load i64, ptr %record.381
  call void @pruv_region_push_v1(ptr %regions, ptr %record.378, i64 %record.382, i64 8, i64 0)
  %record.383 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.384 = load i8, ptr %record.383
  %record.385 = zext i8 %record.384 to i64
  %record.387 = icmp eq i64 %record.385, 1
  br i1 %record.387, label %record.386.active, label %record.386.done
record.386.active:
  %record.388 = getelementptr i8, ptr %record.383, i64 8
  %record.389 = getelementptr %pruv_t_Inner, ptr %record.388, i32 0, i32 0
  %record.390 = load ptr, ptr %record.389
  %record.391 = getelementptr i64, ptr %record.389, i64 1
  %record.392 = load i64, ptr %record.391
  %record.393 = getelementptr i64, ptr %record.389, i64 2
  %record.394 = load i64, ptr %record.393
  call void @pruv_region_push_v1(ptr %regions, ptr %record.390, i64 %record.394, i64 8, i64 0)
  br label %record.386.done
record.386.done:
  %record.395 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.396 = load i8, ptr %record.395
  %record.397 = zext i8 %record.396 to i64
  %record.399 = icmp eq i64 %record.397, 1
  br i1 %record.399, label %record.398.active, label %record.398.done
record.398.active:
  %record.400 = getelementptr i8, ptr %record.395, i64 8
  %record.401 = load ptr, ptr %record.400
  %record.402 = getelementptr i64, ptr %record.400, i64 1
  %record.403 = load i64, ptr %record.402
  %record.404 = getelementptr i64, ptr %record.400, i64 2
  %record.405 = load i64, ptr %record.404
  call void @pruv_region_push_v1(ptr %regions, ptr %record.401, i64 %record.405, i64 1, i64 0)
  br label %record.398.done
record.398.done:
  %record.406 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.407 = load i8, ptr %record.406
  %record.408 = zext i8 %record.407 to i64
  %record.410 = icmp eq i64 %record.408, 1
  br i1 %record.410, label %record.409.active, label %record.409.done
record.409.active:
  %record.411 = getelementptr i8, ptr %record.406, i64 1
  br label %record.409.done
record.409.done:
  %record.412 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.413 = load ptr, ptr %record.412
  %record.414 = getelementptr i64, ptr %record.412, i64 1
  %record.415 = load i64, ptr %record.414
  %record.416 = getelementptr i64, ptr %record.412, i64 2
  %record.417 = load i64, ptr %record.416
  call void @pruv_region_push_v1(ptr %regions, ptr %record.413, i64 %record.417, i64 1, i64 0)
  %record.418 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.419 = load ptr, ptr %record.418
  %record.420 = getelementptr i64, ptr %record.418, i64 1
  %record.421 = load i64, ptr %record.420
  %record.422 = getelementptr i64, ptr %record.418, i64 2
  %record.423 = load i64, ptr %record.422
  call void @pruv_region_push_v1(ptr %regions, ptr %record.419, i64 %record.423, i64 24, i64 0)
  br label %record.424.start
record.424.start:
  br label %record.424.loop
record.424.loop:
  %record.424.i = phi i64 [ 0, %record.424.start ], [ %record.424.next, %record.424.latch ]
  %record.425 = icmp eq i64 %record.424.i, %record.421
  br i1 %record.425, label %record.424.done, label %record.424.item
record.424.item:
  %record.426 = getelementptr { ptr, i64, i64 }, ptr %record.419, i64 %record.424.i
  %record.427 = load ptr, ptr %record.426
  %record.428 = getelementptr i64, ptr %record.426, i64 1
  %record.429 = load i64, ptr %record.428
  %record.430 = getelementptr i64, ptr %record.426, i64 2
  %record.431 = load i64, ptr %record.430
  call void @pruv_region_push_v1(ptr %regions, ptr %record.427, i64 %record.431, i64 1, i64 0)
  br label %record.424.latch
record.424.latch:
  %record.424.next = add i64 %record.424.i, 1
  br label %record.424.loop
record.424.done:
  %record.432 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.433 = load ptr, ptr %record.432
  %record.434 = getelementptr i64, ptr %record.432, i64 1
  %record.435 = load i64, ptr %record.434
  %record.436 = getelementptr i64, ptr %record.432, i64 2
  %record.437 = load i64, ptr %record.436
  call void @pruv_region_push_v1(ptr %regions, ptr %record.433, i64 %record.437, i64 24, i64 0)
  br label %record.438.start
record.438.start:
  br label %record.438.loop
record.438.loop:
  %record.438.i = phi i64 [ 0, %record.438.start ], [ %record.438.next, %record.438.latch ]
  %record.439 = icmp eq i64 %record.438.i, %record.435
  br i1 %record.439, label %record.438.done, label %record.438.item
record.438.item:
  %record.440 = getelementptr %pruv_t_Inner, ptr %record.433, i64 %record.438.i
  %record.441 = getelementptr %pruv_t_Inner, ptr %record.440, i32 0, i32 0
  %record.442 = load ptr, ptr %record.441
  %record.443 = getelementptr i64, ptr %record.441, i64 1
  %record.444 = load i64, ptr %record.443
  %record.445 = getelementptr i64, ptr %record.441, i64 2
  %record.446 = load i64, ptr %record.445
  call void @pruv_region_push_v1(ptr %regions, ptr %record.442, i64 %record.446, i64 8, i64 0)
  br label %record.438.latch
record.438.latch:
  %record.438.next = add i64 %record.438.i, 1
  br label %record.438.loop
record.438.done:
  %record.447 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.448 = icmp eq i32 %record.447, 0
  br i1 %record.448, label %record.449.ok, label %record.449.bad
record.449.bad:
  call void @pruv_panic_requires(ptr @.str.3, ptr @.str.2)
  unreachable
record.449.ok:
  %result.buf = alloca %pruv_t_Event
  %take.slot.e = alloca %pruv_t_Event
  %take.value.e = load %pruv_t_Event, ptr %a.e
  store %pruv_t_Event %take.value.e, ptr %take.slot.e
  call void @keep__pruv_body(ptr %result.buf, ptr %take.slot.e)
  %result.value = load %pruv_t_Event, ptr %result.buf
  store %pruv_t_Event %result.value, ptr %out
  ret void
}

define void @pruv_abi_keep__typed(ptr %a.e, ptr %out) alwaysinline {
entry:
  %result.buf = alloca %pruv_t_Event
  call void @keep__pruv_body(ptr %result.buf, ptr %a.e)
  %result.value = load %pruv_t_Event, ptr %result.buf
  store %pruv_t_Event %result.value, ptr %out
  ret void
}

define internal i64 @discard__pruv_body(ptr noundef noalias nonnull dereferenceable(214) %p.e) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Event, ptr %p.e
  %t2 = getelementptr inbounds %pruv_t_Event, ptr %p.e, i32 0, i32 4
  %t3 = load { ptr, i64, i64 }, ptr %t2
  %t4 = extractvalue { ptr, i64, i64 } %t3, 1
  call void @pruv_drop__Event(ptr %p.e)
  ret i64 %t4
}

define i64 @pruv_abi_discard(ptr %a.e) {
entry:
  %record.1 = icmp ne ptr %a.e, null
  %record.2 = ptrtoint ptr %a.e to i64
  %record.3 = and i64 %record.2, 7
  %record.4 = icmp eq i64 %record.3, 0
  %record.5 = and i1 %record.1, %record.4
  br i1 %record.5, label %record.6.ok, label %record.6.bad
record.6.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.0)
  unreachable
record.6.ok:
  %record.7 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.8 = load i64, ptr %record.7
  %record.9 = icmp ult i64 %record.8, 2
  br i1 %record.9, label %record.10.ok, label %record.10.bad
record.10.bad:
  call void @pruv_panic_repr(i64 %record.8, ptr @.str.0)
  unreachable
record.10.ok:
  %record.12 = icmp eq i64 %record.8, 1
  br i1 %record.12, label %record.11.active, label %record.11.done
record.11.active:
  %record.13 = getelementptr %pruv_v_EventKind__Text, ptr %record.7, i32 0, i32 1
  br label %record.11.done
record.11.done:
  %record.14 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.15 = load i8, ptr %record.14
  %record.16 = zext i8 %record.15 to i64
  %record.17 = icmp ult i64 %record.16, 2
  br i1 %record.17, label %record.18.ok, label %record.18.bad
record.18.bad:
  call void @pruv_panic_repr(i64 %record.16, ptr @.str.0)
  unreachable
record.18.ok:
  %record.19 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.20 = load i8, ptr %record.19
  %record.21 = zext i8 %record.20 to i64
  %record.22 = icmp ult i64 %record.21, 2
  br i1 %record.22, label %record.23.ok, label %record.23.bad
record.23.bad:
  call void @pruv_panic_repr(i64 %record.21, ptr @.str.0)
  unreachable
record.23.ok:
  %record.25 = icmp eq i64 %record.21, 1
  br i1 %record.25, label %record.24.active, label %record.24.done
record.24.active:
  %record.26 = getelementptr i8, ptr %record.19, i64 8
  br label %record.24.done
record.24.done:
  %record.27 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.28 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.29 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.30 = load i8, ptr %record.29
  %record.31 = zext i8 %record.30 to i64
  %record.32 = icmp ult i64 %record.31, 2
  br i1 %record.32, label %record.33.ok, label %record.33.bad
record.33.bad:
  call void @pruv_panic_repr(i64 %record.31, ptr @.str.0)
  unreachable
record.33.ok:
  %record.35 = icmp eq i64 %record.31, 1
  br i1 %record.35, label %record.34.active, label %record.34.done
record.34.active:
  %record.36 = getelementptr i8, ptr %record.29, i64 8
  %record.37 = getelementptr %pruv_t_Inner, ptr %record.36, i32 0, i32 0
  br label %record.34.done
record.34.done:
  %record.38 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.39 = load i8, ptr %record.38
  %record.40 = zext i8 %record.39 to i64
  %record.41 = icmp ult i64 %record.40, 2
  br i1 %record.41, label %record.42.ok, label %record.42.bad
record.42.bad:
  call void @pruv_panic_repr(i64 %record.40, ptr @.str.0)
  unreachable
record.42.ok:
  %record.44 = icmp eq i64 %record.40, 1
  br i1 %record.44, label %record.43.active, label %record.43.done
record.43.active:
  %record.45 = getelementptr i8, ptr %record.38, i64 8
  br label %record.43.done
record.43.done:
  %record.46 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.47 = load i8, ptr %record.46
  %record.48 = zext i8 %record.47 to i64
  %record.49 = icmp ult i64 %record.48, 2
  br i1 %record.49, label %record.50.ok, label %record.50.bad
record.50.bad:
  call void @pruv_panic_repr(i64 %record.48, ptr @.str.0)
  unreachable
record.50.ok:
  %record.52 = icmp eq i64 %record.48, 1
  br i1 %record.52, label %record.51.active, label %record.51.done
record.51.active:
  %record.53 = getelementptr i8, ptr %record.46, i64 1
  br label %record.51.done
record.51.done:
  %record.54 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.55 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.56 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.57 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.58 = load i64, ptr %record.57
  %record.60 = icmp eq i64 %record.58, 1
  br i1 %record.60, label %record.59.active, label %record.59.done
record.59.active:
  %record.61 = getelementptr %pruv_v_EventKind__Text, ptr %record.57, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.61, i64 1, i64 1)
  %record.62 = load ptr, ptr %record.61
  %record.63 = getelementptr i64, ptr %record.61, i64 1
  %record.64 = load i64, ptr %record.63
  br label %record.59.done
record.59.done:
  %record.65 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.66 = load i8, ptr %record.65
  %record.67 = zext i8 %record.66 to i64
  %record.68 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.69 = load i8, ptr %record.68
  %record.70 = zext i8 %record.69 to i64
  %record.72 = icmp eq i64 %record.70, 1
  br i1 %record.72, label %record.71.active, label %record.71.done
record.71.active:
  %record.73 = getelementptr i8, ptr %record.68, i64 8
  br label %record.71.done
record.71.done:
  %record.74 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.74, i64 1, i64 1)
  %record.75 = load ptr, ptr %record.74
  %record.76 = getelementptr i64, ptr %record.74, i64 1
  %record.77 = load i64, ptr %record.76
  %record.78 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.78, i64 8, i64 8)
  %record.79 = load ptr, ptr %record.78
  %record.80 = getelementptr i64, ptr %record.78, i64 1
  %record.81 = load i64, ptr %record.80
  %record.82 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.83 = load i8, ptr %record.82
  %record.84 = zext i8 %record.83 to i64
  %record.86 = icmp eq i64 %record.84, 1
  br i1 %record.86, label %record.85.active, label %record.85.done
record.85.active:
  %record.87 = getelementptr i8, ptr %record.82, i64 8
  %record.88 = getelementptr %pruv_t_Inner, ptr %record.87, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.88, i64 8, i64 8)
  %record.89 = load ptr, ptr %record.88
  %record.90 = getelementptr i64, ptr %record.88, i64 1
  %record.91 = load i64, ptr %record.90
  br label %record.85.done
record.85.done:
  %record.92 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.93 = load i8, ptr %record.92
  %record.94 = zext i8 %record.93 to i64
  %record.96 = icmp eq i64 %record.94, 1
  br i1 %record.96, label %record.95.active, label %record.95.done
record.95.active:
  %record.97 = getelementptr i8, ptr %record.92, i64 8
  call void @pruv_owned_check_v1(ptr %record.97, i64 1, i64 1)
  %record.98 = load ptr, ptr %record.97
  %record.99 = getelementptr i64, ptr %record.97, i64 1
  %record.100 = load i64, ptr %record.99
  br label %record.95.done
record.95.done:
  %record.101 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.102 = load i8, ptr %record.101
  %record.103 = zext i8 %record.102 to i64
  %record.105 = icmp eq i64 %record.103, 1
  br i1 %record.105, label %record.104.active, label %record.104.done
record.104.active:
  %record.106 = getelementptr i8, ptr %record.101, i64 1
  br label %record.104.done
record.104.done:
  %record.107 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.107, i64 1, i64 1)
  %record.108 = load ptr, ptr %record.107
  %record.109 = getelementptr i64, ptr %record.107, i64 1
  %record.110 = load i64, ptr %record.109
  %record.111 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.111, i64 24, i64 8)
  %record.112 = load ptr, ptr %record.111
  %record.113 = getelementptr i64, ptr %record.111, i64 1
  %record.114 = load i64, ptr %record.113
  %record.115 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.115, i64 24, i64 8)
  %record.116 = load ptr, ptr %record.115
  %record.117 = getelementptr i64, ptr %record.115, i64 1
  %record.118 = load i64, ptr %record.117
  %record.119 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.120 = load i64, ptr %record.119
  %record.122 = icmp eq i64 %record.120, 1
  br i1 %record.122, label %record.121.active, label %record.121.done
record.121.active:
  %record.123 = getelementptr %pruv_v_EventKind__Text, ptr %record.119, i32 0, i32 1
  %record.124 = load ptr, ptr %record.123
  %record.125 = getelementptr i64, ptr %record.123, i64 1
  %record.126 = load i64, ptr %record.125
  br label %record.121.done
record.121.done:
  %record.127 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.128 = load i8, ptr %record.127
  %record.129 = zext i8 %record.128 to i64
  %record.130 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.131 = load i8, ptr %record.130
  %record.132 = zext i8 %record.131 to i64
  %record.134 = icmp eq i64 %record.132, 1
  br i1 %record.134, label %record.133.active, label %record.133.done
record.133.active:
  %record.135 = getelementptr i8, ptr %record.130, i64 8
  br label %record.133.done
record.133.done:
  %record.136 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.137 = load ptr, ptr %record.136
  %record.138 = getelementptr i64, ptr %record.136, i64 1
  %record.139 = load i64, ptr %record.138
  %record.140 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.141 = load ptr, ptr %record.140
  %record.142 = getelementptr i64, ptr %record.140, i64 1
  %record.143 = load i64, ptr %record.142
  %record.144 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.145 = load i8, ptr %record.144
  %record.146 = zext i8 %record.145 to i64
  %record.148 = icmp eq i64 %record.146, 1
  br i1 %record.148, label %record.147.active, label %record.147.done
record.147.active:
  %record.149 = getelementptr i8, ptr %record.144, i64 8
  %record.150 = getelementptr %pruv_t_Inner, ptr %record.149, i32 0, i32 0
  %record.151 = load ptr, ptr %record.150
  %record.152 = getelementptr i64, ptr %record.150, i64 1
  %record.153 = load i64, ptr %record.152
  br label %record.147.done
record.147.done:
  %record.154 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.155 = load i8, ptr %record.154
  %record.156 = zext i8 %record.155 to i64
  %record.158 = icmp eq i64 %record.156, 1
  br i1 %record.158, label %record.157.active, label %record.157.done
record.157.active:
  %record.159 = getelementptr i8, ptr %record.154, i64 8
  %record.160 = load ptr, ptr %record.159
  %record.161 = getelementptr i64, ptr %record.159, i64 1
  %record.162 = load i64, ptr %record.161
  br label %record.157.done
record.157.done:
  %record.163 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.164 = load i8, ptr %record.163
  %record.165 = zext i8 %record.164 to i64
  %record.167 = icmp eq i64 %record.165, 1
  br i1 %record.167, label %record.166.active, label %record.166.done
record.166.active:
  %record.168 = getelementptr i8, ptr %record.163, i64 1
  br label %record.166.done
record.166.done:
  %record.169 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.170 = load ptr, ptr %record.169
  %record.171 = getelementptr i64, ptr %record.169, i64 1
  %record.172 = load i64, ptr %record.171
  %record.173 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.174 = load ptr, ptr %record.173
  %record.175 = getelementptr i64, ptr %record.173, i64 1
  %record.176 = load i64, ptr %record.175
  br label %elemchk.record.177.start
elemchk.record.177.start:
  br label %elemchk.record.177.loop
elemchk.record.177.loop:
  %elemchk.record.177.i = phi i64 [ 0, %elemchk.record.177.start ], [ %elemchk.record.177.next, %elemchk.record.177.latch ]
  %record.178 = icmp eq i64 %elemchk.record.177.i, %record.176
  br i1 %record.178, label %elemchk.record.177.done, label %elemchk.record.177.item
elemchk.record.177.item:
  %record.179 = getelementptr { ptr, i64, i64 }, ptr %record.174, i64 %elemchk.record.177.i
  call void @pruv_owned_check_v1(ptr %record.179, i64 1, i64 1)
  %record.180 = load ptr, ptr %record.179
  %record.181 = getelementptr i64, ptr %record.179, i64 1
  %record.182 = load i64, ptr %record.181
  %record.183 = load ptr, ptr %record.179
  %record.184 = getelementptr i64, ptr %record.179, i64 1
  %record.185 = load i64, ptr %record.184
  br label %elemchk.record.177.latch
elemchk.record.177.latch:
  %elemchk.record.177.next = add i64 %elemchk.record.177.i, 1
  br label %elemchk.record.177.loop
elemchk.record.177.done:
  %record.186 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.187 = load ptr, ptr %record.186
  %record.188 = getelementptr i64, ptr %record.186, i64 1
  %record.189 = load i64, ptr %record.188
  br label %elemchk.record.190.start
elemchk.record.190.start:
  br label %elemchk.record.190.loop
elemchk.record.190.loop:
  %elemchk.record.190.i = phi i64 [ 0, %elemchk.record.190.start ], [ %elemchk.record.190.next, %elemchk.record.190.latch ]
  %record.191 = icmp eq i64 %elemchk.record.190.i, %record.189
  br i1 %record.191, label %elemchk.record.190.done, label %elemchk.record.190.item
elemchk.record.190.item:
  %record.192 = getelementptr %pruv_t_Inner, ptr %record.187, i64 %elemchk.record.190.i
  %record.193 = getelementptr %pruv_t_Inner, ptr %record.192, i32 0, i32 0
  %record.194 = getelementptr %pruv_t_Inner, ptr %record.192, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.194, i64 8, i64 8)
  %record.195 = load ptr, ptr %record.194
  %record.196 = getelementptr i64, ptr %record.194, i64 1
  %record.197 = load i64, ptr %record.196
  %record.198 = getelementptr %pruv_t_Inner, ptr %record.192, i32 0, i32 0
  %record.199 = load ptr, ptr %record.198
  %record.200 = getelementptr i64, ptr %record.198, i64 1
  %record.201 = load i64, ptr %record.200
  br label %elemchk.record.190.latch
elemchk.record.190.latch:
  %elemchk.record.190.next = add i64 %elemchk.record.190.i, 1
  br label %elemchk.record.190.loop
elemchk.record.190.done:
  %record.202 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.203 = load i64, ptr %record.202
  %record.205 = icmp eq i64 %record.203, 1
  br i1 %record.205, label %record.204.active, label %record.204.done
record.204.active:
  %record.206 = getelementptr %pruv_v_EventKind__Text, ptr %record.202, i32 0, i32 1
  %record.207 = load ptr, ptr %record.206
  %record.208 = getelementptr i64, ptr %record.206, i64 1
  %record.209 = load i64, ptr %record.208
  br label %record.204.done
record.204.done:
  %record.210 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.211 = load i8, ptr %record.210
  %record.212 = zext i8 %record.211 to i64
  %record.213 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.214 = load i8, ptr %record.213
  %record.215 = zext i8 %record.214 to i64
  %record.217 = icmp eq i64 %record.215, 1
  br i1 %record.217, label %record.216.active, label %record.216.done
record.216.active:
  %record.218 = getelementptr i8, ptr %record.213, i64 8
  br label %record.216.done
record.216.done:
  %record.219 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.220 = load ptr, ptr %record.219
  %record.221 = getelementptr i64, ptr %record.219, i64 1
  %record.222 = load i64, ptr %record.221
  %record.223 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.224 = load ptr, ptr %record.223
  %record.225 = getelementptr i64, ptr %record.223, i64 1
  %record.226 = load i64, ptr %record.225
  %record.227 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.228 = load i8, ptr %record.227
  %record.229 = zext i8 %record.228 to i64
  %record.231 = icmp eq i64 %record.229, 1
  br i1 %record.231, label %record.230.active, label %record.230.done
record.230.active:
  %record.232 = getelementptr i8, ptr %record.227, i64 8
  %record.233 = getelementptr %pruv_t_Inner, ptr %record.232, i32 0, i32 0
  %record.234 = load ptr, ptr %record.233
  %record.235 = getelementptr i64, ptr %record.233, i64 1
  %record.236 = load i64, ptr %record.235
  br label %record.230.done
record.230.done:
  %record.237 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.238 = load i8, ptr %record.237
  %record.239 = zext i8 %record.238 to i64
  %record.241 = icmp eq i64 %record.239, 1
  br i1 %record.241, label %record.240.active, label %record.240.done
record.240.active:
  %record.242 = getelementptr i8, ptr %record.237, i64 8
  %record.243 = load ptr, ptr %record.242
  %record.244 = getelementptr i64, ptr %record.242, i64 1
  %record.245 = load i64, ptr %record.244
  br label %record.240.done
record.240.done:
  %record.246 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.247 = load i8, ptr %record.246
  %record.248 = zext i8 %record.247 to i64
  %record.250 = icmp eq i64 %record.248, 1
  br i1 %record.250, label %record.249.active, label %record.249.done
record.249.active:
  %record.251 = getelementptr i8, ptr %record.246, i64 1
  call void @pruv_check_bool(ptr %record.251, i64 1)
  br label %record.249.done
record.249.done:
  %record.252 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.253 = load ptr, ptr %record.252
  %record.254 = getelementptr i64, ptr %record.252, i64 1
  %record.255 = load i64, ptr %record.254
  call void @pruv_check_bool(ptr %record.253, i64 %record.255)
  %record.256 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.257 = load ptr, ptr %record.256
  %record.258 = getelementptr i64, ptr %record.256, i64 1
  %record.259 = load i64, ptr %record.258
  br label %elemchk.record.260.start
elemchk.record.260.start:
  br label %elemchk.record.260.loop
elemchk.record.260.loop:
  %elemchk.record.260.i = phi i64 [ 0, %elemchk.record.260.start ], [ %elemchk.record.260.next, %elemchk.record.260.latch ]
  %record.261 = icmp eq i64 %elemchk.record.260.i, %record.259
  br i1 %record.261, label %elemchk.record.260.done, label %elemchk.record.260.item
elemchk.record.260.item:
  %record.262 = getelementptr { ptr, i64, i64 }, ptr %record.257, i64 %elemchk.record.260.i
  %record.263 = load ptr, ptr %record.262
  %record.264 = getelementptr i64, ptr %record.262, i64 1
  %record.265 = load i64, ptr %record.264
  br label %elemchk.record.260.latch
elemchk.record.260.latch:
  %elemchk.record.260.next = add i64 %elemchk.record.260.i, 1
  br label %elemchk.record.260.loop
elemchk.record.260.done:
  %record.266 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.267 = load ptr, ptr %record.266
  %record.268 = getelementptr i64, ptr %record.266, i64 1
  %record.269 = load i64, ptr %record.268
  br label %elemchk.record.270.start
elemchk.record.270.start:
  br label %elemchk.record.270.loop
elemchk.record.270.loop:
  %elemchk.record.270.i = phi i64 [ 0, %elemchk.record.270.start ], [ %elemchk.record.270.next, %elemchk.record.270.latch ]
  %record.271 = icmp eq i64 %elemchk.record.270.i, %record.269
  br i1 %record.271, label %elemchk.record.270.done, label %elemchk.record.270.item
elemchk.record.270.item:
  %record.272 = getelementptr %pruv_t_Inner, ptr %record.267, i64 %elemchk.record.270.i
  %record.273 = getelementptr %pruv_t_Inner, ptr %record.272, i32 0, i32 0
  %record.274 = load ptr, ptr %record.273
  %record.275 = getelementptr i64, ptr %record.273, i64 1
  %record.276 = load i64, ptr %record.275
  br label %elemchk.record.270.latch
elemchk.record.270.latch:
  %elemchk.record.270.next = add i64 %elemchk.record.270.i, 1
  br label %elemchk.record.270.loop
elemchk.record.270.done:
  %record.277 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.278 = load i64, ptr %record.277
  %record.280 = icmp eq i64 %record.278, 1
  br i1 %record.280, label %record.279.active, label %record.279.done
record.279.active:
  %record.281 = getelementptr %pruv_v_EventKind__Text, ptr %record.277, i32 0, i32 1
  %record.282 = load ptr, ptr %record.281
  %record.283 = getelementptr i64, ptr %record.281, i64 1
  %record.284 = load i64, ptr %record.283
  call void @pruv_check_utf8(ptr %record.282, i64 %record.284)
  br label %record.279.done
record.279.done:
  %record.285 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.286 = load i8, ptr %record.285
  %record.287 = zext i8 %record.286 to i64
  %record.288 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.289 = load i8, ptr %record.288
  %record.290 = zext i8 %record.289 to i64
  %record.292 = icmp eq i64 %record.290, 1
  br i1 %record.292, label %record.291.active, label %record.291.done
record.291.active:
  %record.293 = getelementptr i8, ptr %record.288, i64 8
  br label %record.291.done
record.291.done:
  %record.294 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.295 = load ptr, ptr %record.294
  %record.296 = getelementptr i64, ptr %record.294, i64 1
  %record.297 = load i64, ptr %record.296
  call void @pruv_check_utf8(ptr %record.295, i64 %record.297)
  %record.298 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.299 = load ptr, ptr %record.298
  %record.300 = getelementptr i64, ptr %record.298, i64 1
  %record.301 = load i64, ptr %record.300
  %record.302 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.303 = load i8, ptr %record.302
  %record.304 = zext i8 %record.303 to i64
  %record.306 = icmp eq i64 %record.304, 1
  br i1 %record.306, label %record.305.active, label %record.305.done
record.305.active:
  %record.307 = getelementptr i8, ptr %record.302, i64 8
  %record.308 = getelementptr %pruv_t_Inner, ptr %record.307, i32 0, i32 0
  %record.309 = load ptr, ptr %record.308
  %record.310 = getelementptr i64, ptr %record.308, i64 1
  %record.311 = load i64, ptr %record.310
  br label %record.305.done
record.305.done:
  %record.312 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.313 = load i8, ptr %record.312
  %record.314 = zext i8 %record.313 to i64
  %record.316 = icmp eq i64 %record.314, 1
  br i1 %record.316, label %record.315.active, label %record.315.done
record.315.active:
  %record.317 = getelementptr i8, ptr %record.312, i64 8
  %record.318 = load ptr, ptr %record.317
  %record.319 = getelementptr i64, ptr %record.317, i64 1
  %record.320 = load i64, ptr %record.319
  call void @pruv_check_utf8(ptr %record.318, i64 %record.320)
  br label %record.315.done
record.315.done:
  %record.321 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.322 = load i8, ptr %record.321
  %record.323 = zext i8 %record.322 to i64
  %record.325 = icmp eq i64 %record.323, 1
  br i1 %record.325, label %record.324.active, label %record.324.done
record.324.active:
  %record.326 = getelementptr i8, ptr %record.321, i64 1
  br label %record.324.done
record.324.done:
  %record.327 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.328 = load ptr, ptr %record.327
  %record.329 = getelementptr i64, ptr %record.327, i64 1
  %record.330 = load i64, ptr %record.329
  %record.331 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.332 = load ptr, ptr %record.331
  %record.333 = getelementptr i64, ptr %record.331, i64 1
  %record.334 = load i64, ptr %record.333
  br label %elemchk.record.335.start
elemchk.record.335.start:
  br label %elemchk.record.335.loop
elemchk.record.335.loop:
  %elemchk.record.335.i = phi i64 [ 0, %elemchk.record.335.start ], [ %elemchk.record.335.next, %elemchk.record.335.latch ]
  %record.336 = icmp eq i64 %elemchk.record.335.i, %record.334
  br i1 %record.336, label %elemchk.record.335.done, label %elemchk.record.335.item
elemchk.record.335.item:
  %record.337 = getelementptr { ptr, i64, i64 }, ptr %record.332, i64 %elemchk.record.335.i
  %record.338 = load ptr, ptr %record.337
  %record.339 = getelementptr i64, ptr %record.337, i64 1
  %record.340 = load i64, ptr %record.339
  call void @pruv_check_utf8(ptr %record.338, i64 %record.340)
  br label %elemchk.record.335.latch
elemchk.record.335.latch:
  %elemchk.record.335.next = add i64 %elemchk.record.335.i, 1
  br label %elemchk.record.335.loop
elemchk.record.335.done:
  %record.341 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.342 = load ptr, ptr %record.341
  %record.343 = getelementptr i64, ptr %record.341, i64 1
  %record.344 = load i64, ptr %record.343
  br label %elemchk.record.345.start
elemchk.record.345.start:
  br label %elemchk.record.345.loop
elemchk.record.345.loop:
  %elemchk.record.345.i = phi i64 [ 0, %elemchk.record.345.start ], [ %elemchk.record.345.next, %elemchk.record.345.latch ]
  %record.346 = icmp eq i64 %elemchk.record.345.i, %record.344
  br i1 %record.346, label %elemchk.record.345.done, label %elemchk.record.345.item
elemchk.record.345.item:
  %record.347 = getelementptr %pruv_t_Inner, ptr %record.342, i64 %elemchk.record.345.i
  %record.348 = getelementptr %pruv_t_Inner, ptr %record.347, i32 0, i32 0
  %record.349 = load ptr, ptr %record.348
  %record.350 = getelementptr i64, ptr %record.348, i64 1
  %record.351 = load i64, ptr %record.350
  br label %elemchk.record.345.latch
elemchk.record.345.latch:
  %elemchk.record.345.next = add i64 %elemchk.record.345.i, 1
  br label %elemchk.record.345.loop
elemchk.record.345.done:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  %record.352 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.353 = load i64, ptr %record.352
  %record.355 = icmp eq i64 %record.353, 1
  br i1 %record.355, label %record.354.active, label %record.354.done
record.354.active:
  %record.356 = getelementptr %pruv_v_EventKind__Text, ptr %record.352, i32 0, i32 1
  %record.357 = load ptr, ptr %record.356
  %record.358 = getelementptr i64, ptr %record.356, i64 1
  %record.359 = load i64, ptr %record.358
  %record.360 = getelementptr i64, ptr %record.356, i64 2
  %record.361 = load i64, ptr %record.360
  call void @pruv_region_push_v1(ptr %regions, ptr %record.357, i64 %record.361, i64 1, i64 0)
  br label %record.354.done
record.354.done:
  %record.362 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.363 = load i8, ptr %record.362
  %record.364 = zext i8 %record.363 to i64
  %record.365 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.366 = load i8, ptr %record.365
  %record.367 = zext i8 %record.366 to i64
  %record.369 = icmp eq i64 %record.367, 1
  br i1 %record.369, label %record.368.active, label %record.368.done
record.368.active:
  %record.370 = getelementptr i8, ptr %record.365, i64 8
  br label %record.368.done
record.368.done:
  %record.371 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.372 = load ptr, ptr %record.371
  %record.373 = getelementptr i64, ptr %record.371, i64 1
  %record.374 = load i64, ptr %record.373
  %record.375 = getelementptr i64, ptr %record.371, i64 2
  %record.376 = load i64, ptr %record.375
  call void @pruv_region_push_v1(ptr %regions, ptr %record.372, i64 %record.376, i64 1, i64 0)
  %record.377 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.378 = load ptr, ptr %record.377
  %record.379 = getelementptr i64, ptr %record.377, i64 1
  %record.380 = load i64, ptr %record.379
  %record.381 = getelementptr i64, ptr %record.377, i64 2
  %record.382 = load i64, ptr %record.381
  call void @pruv_region_push_v1(ptr %regions, ptr %record.378, i64 %record.382, i64 8, i64 0)
  %record.383 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.384 = load i8, ptr %record.383
  %record.385 = zext i8 %record.384 to i64
  %record.387 = icmp eq i64 %record.385, 1
  br i1 %record.387, label %record.386.active, label %record.386.done
record.386.active:
  %record.388 = getelementptr i8, ptr %record.383, i64 8
  %record.389 = getelementptr %pruv_t_Inner, ptr %record.388, i32 0, i32 0
  %record.390 = load ptr, ptr %record.389
  %record.391 = getelementptr i64, ptr %record.389, i64 1
  %record.392 = load i64, ptr %record.391
  %record.393 = getelementptr i64, ptr %record.389, i64 2
  %record.394 = load i64, ptr %record.393
  call void @pruv_region_push_v1(ptr %regions, ptr %record.390, i64 %record.394, i64 8, i64 0)
  br label %record.386.done
record.386.done:
  %record.395 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.396 = load i8, ptr %record.395
  %record.397 = zext i8 %record.396 to i64
  %record.399 = icmp eq i64 %record.397, 1
  br i1 %record.399, label %record.398.active, label %record.398.done
record.398.active:
  %record.400 = getelementptr i8, ptr %record.395, i64 8
  %record.401 = load ptr, ptr %record.400
  %record.402 = getelementptr i64, ptr %record.400, i64 1
  %record.403 = load i64, ptr %record.402
  %record.404 = getelementptr i64, ptr %record.400, i64 2
  %record.405 = load i64, ptr %record.404
  call void @pruv_region_push_v1(ptr %regions, ptr %record.401, i64 %record.405, i64 1, i64 0)
  br label %record.398.done
record.398.done:
  %record.406 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.407 = load i8, ptr %record.406
  %record.408 = zext i8 %record.407 to i64
  %record.410 = icmp eq i64 %record.408, 1
  br i1 %record.410, label %record.409.active, label %record.409.done
record.409.active:
  %record.411 = getelementptr i8, ptr %record.406, i64 1
  br label %record.409.done
record.409.done:
  %record.412 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.413 = load ptr, ptr %record.412
  %record.414 = getelementptr i64, ptr %record.412, i64 1
  %record.415 = load i64, ptr %record.414
  %record.416 = getelementptr i64, ptr %record.412, i64 2
  %record.417 = load i64, ptr %record.416
  call void @pruv_region_push_v1(ptr %regions, ptr %record.413, i64 %record.417, i64 1, i64 0)
  %record.418 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.419 = load ptr, ptr %record.418
  %record.420 = getelementptr i64, ptr %record.418, i64 1
  %record.421 = load i64, ptr %record.420
  %record.422 = getelementptr i64, ptr %record.418, i64 2
  %record.423 = load i64, ptr %record.422
  call void @pruv_region_push_v1(ptr %regions, ptr %record.419, i64 %record.423, i64 24, i64 0)
  br label %record.424.start
record.424.start:
  br label %record.424.loop
record.424.loop:
  %record.424.i = phi i64 [ 0, %record.424.start ], [ %record.424.next, %record.424.latch ]
  %record.425 = icmp eq i64 %record.424.i, %record.421
  br i1 %record.425, label %record.424.done, label %record.424.item
record.424.item:
  %record.426 = getelementptr { ptr, i64, i64 }, ptr %record.419, i64 %record.424.i
  %record.427 = load ptr, ptr %record.426
  %record.428 = getelementptr i64, ptr %record.426, i64 1
  %record.429 = load i64, ptr %record.428
  %record.430 = getelementptr i64, ptr %record.426, i64 2
  %record.431 = load i64, ptr %record.430
  call void @pruv_region_push_v1(ptr %regions, ptr %record.427, i64 %record.431, i64 1, i64 0)
  br label %record.424.latch
record.424.latch:
  %record.424.next = add i64 %record.424.i, 1
  br label %record.424.loop
record.424.done:
  %record.432 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.433 = load ptr, ptr %record.432
  %record.434 = getelementptr i64, ptr %record.432, i64 1
  %record.435 = load i64, ptr %record.434
  %record.436 = getelementptr i64, ptr %record.432, i64 2
  %record.437 = load i64, ptr %record.436
  call void @pruv_region_push_v1(ptr %regions, ptr %record.433, i64 %record.437, i64 24, i64 0)
  br label %record.438.start
record.438.start:
  br label %record.438.loop
record.438.loop:
  %record.438.i = phi i64 [ 0, %record.438.start ], [ %record.438.next, %record.438.latch ]
  %record.439 = icmp eq i64 %record.438.i, %record.435
  br i1 %record.439, label %record.438.done, label %record.438.item
record.438.item:
  %record.440 = getelementptr %pruv_t_Inner, ptr %record.433, i64 %record.438.i
  %record.441 = getelementptr %pruv_t_Inner, ptr %record.440, i32 0, i32 0
  %record.442 = load ptr, ptr %record.441
  %record.443 = getelementptr i64, ptr %record.441, i64 1
  %record.444 = load i64, ptr %record.443
  %record.445 = getelementptr i64, ptr %record.441, i64 2
  %record.446 = load i64, ptr %record.445
  call void @pruv_region_push_v1(ptr %regions, ptr %record.442, i64 %record.446, i64 8, i64 0)
  br label %record.438.latch
record.438.latch:
  %record.438.next = add i64 %record.438.i, 1
  br label %record.438.loop
record.438.done:
  %record.447 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.448 = icmp eq i32 %record.447, 0
  br i1 %record.448, label %record.449.ok, label %record.449.bad
record.449.bad:
  call void @pruv_panic_requires(ptr @.str.4, ptr @.str.2)
  unreachable
record.449.ok:
  %take.slot.e = alloca %pruv_t_Event
  %take.value.e = load %pruv_t_Event, ptr %a.e
  store %pruv_t_Event %take.value.e, ptr %take.slot.e
  %r = call i64 @discard__pruv_body(ptr %take.slot.e)
  ret i64 %r
}

define i64 @pruv_abi_discard__typed(ptr %a.e) alwaysinline {
entry:
  %r = call i64 @discard__pruv_body(ptr %a.e)
  ret i64 %r
}

define internal i64 @read_rows__pruv_body(ptr noundef nocapture readonly %p.v) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  ret i64 %t2
}

define internal i64 @read_rows__hv__pruv_body(ptr noundef nocapture readonly %p.v, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  ret i64 %t2
}

define weak void @pruv_hl_9read_rows_1v(ptr %b, i64 %i, ptr %o, ptr %k, ptr %t, i64 %m) {
  %p = getelementptr inbounds ptr, ptr %t, i64 0
  %f = load ptr, ptr %p, align 8, !invariant.load !{}
  call void %f(ptr %b, i64 %i, ptr %o, ptr %k, i64 %m)
  ret void
}
define weak void @pruv_hl_9read_rows_1v_n0(ptr %b, i64 %i, ptr %o, ptr %k, ptr %t, i64 %m) {
  %p = getelementptr inbounds ptr, ptr %t, i64 1
  %f = load ptr, ptr %p, align 8, !invariant.load !{}
  call void %f(ptr %b, i64 %i, ptr %o, ptr %k, i64 %m)
  ret void
}
define i64 @pruv_abi_read_rows(ptr %a.v) {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 248, i64 8)
  %record.1 = load ptr, ptr %a.v
  %record.2 = getelementptr i64, ptr %a.v, i64 1
  %record.3 = load i64, ptr %record.2
  %record.4 = load ptr, ptr %a.v
  %record.5 = getelementptr i64, ptr %a.v, i64 1
  %record.6 = load i64, ptr %record.5
  br label %elemchk.record.7.start
elemchk.record.7.start:
  br label %elemchk.record.7.loop
elemchk.record.7.loop:
  %elemchk.record.7.i = phi i64 [ 0, %elemchk.record.7.start ], [ %elemchk.record.7.next, %elemchk.record.7.latch ]
  %record.8 = icmp eq i64 %elemchk.record.7.i, %record.6
  br i1 %record.8, label %elemchk.record.7.done, label %elemchk.record.7.item
elemchk.record.7.item:
  %record.9 = getelementptr %pruv_t_Event, ptr %record.4, i64 %elemchk.record.7.i
  %record.10 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 0
  %record.11 = load i64, ptr %record.10
  %record.12 = icmp ult i64 %record.11, 2
  br i1 %record.12, label %record.13.ok, label %record.13.bad
record.13.bad:
  call void @pruv_panic_repr(i64 %record.11, ptr @.str.0)
  unreachable
record.13.ok:
  %record.15 = icmp eq i64 %record.11, 1
  br i1 %record.15, label %record.14.active, label %record.14.done
record.14.active:
  %record.16 = getelementptr %pruv_v_EventKind__Text, ptr %record.10, i32 0, i32 1
  br label %record.14.done
record.14.done:
  %record.17 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 1
  %record.18 = load i8, ptr %record.17
  %record.19 = zext i8 %record.18 to i64
  %record.20 = icmp ult i64 %record.19, 2
  br i1 %record.20, label %record.21.ok, label %record.21.bad
record.21.bad:
  call void @pruv_panic_repr(i64 %record.19, ptr @.str.0)
  unreachable
record.21.ok:
  %record.22 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.23 = load i8, ptr %record.22
  %record.24 = zext i8 %record.23 to i64
  %record.25 = icmp ult i64 %record.24, 2
  br i1 %record.25, label %record.26.ok, label %record.26.bad
record.26.bad:
  call void @pruv_panic_repr(i64 %record.24, ptr @.str.0)
  unreachable
record.26.ok:
  %record.28 = icmp eq i64 %record.24, 1
  br i1 %record.28, label %record.27.active, label %record.27.done
record.27.active:
  %record.29 = getelementptr i8, ptr %record.22, i64 8
  br label %record.27.done
record.27.done:
  %record.30 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  %record.31 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  %record.32 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
  %record.33 = load i8, ptr %record.32
  %record.34 = zext i8 %record.33 to i64
  %record.35 = icmp ult i64 %record.34, 2
  br i1 %record.35, label %record.36.ok, label %record.36.bad
record.36.bad:
  call void @pruv_panic_repr(i64 %record.34, ptr @.str.0)
  unreachable
record.36.ok:
  %record.38 = icmp eq i64 %record.34, 1
  br i1 %record.38, label %record.37.active, label %record.37.done
record.37.active:
  %record.39 = getelementptr i8, ptr %record.32, i64 8
  %record.40 = getelementptr %pruv_t_Inner, ptr %record.39, i32 0, i32 0
  br label %record.37.done
record.37.done:
  %record.41 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
  %record.42 = load i8, ptr %record.41
  %record.43 = zext i8 %record.42 to i64
  %record.44 = icmp ult i64 %record.43, 2
  br i1 %record.44, label %record.45.ok, label %record.45.bad
record.45.bad:
  call void @pruv_panic_repr(i64 %record.43, ptr @.str.0)
  unreachable
record.45.ok:
  %record.47 = icmp eq i64 %record.43, 1
  br i1 %record.47, label %record.46.active, label %record.46.done
record.46.active:
  %record.48 = getelementptr i8, ptr %record.41, i64 8
  br label %record.46.done
record.46.done:
  %record.49 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.50 = load i8, ptr %record.49
  %record.51 = zext i8 %record.50 to i64
  %record.52 = icmp ult i64 %record.51, 2
  br i1 %record.52, label %record.53.ok, label %record.53.bad
record.53.bad:
  call void @pruv_panic_repr(i64 %record.51, ptr @.str.0)
  unreachable
record.53.ok:
  %record.55 = icmp eq i64 %record.51, 1
  br i1 %record.55, label %record.54.active, label %record.54.done
record.54.active:
  %record.56 = getelementptr i8, ptr %record.49, i64 1
  br label %record.54.done
record.54.done:
  %record.57 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  %record.58 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  %record.59 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  %record.60 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 0
  %record.61 = load i64, ptr %record.60
  %record.63 = icmp eq i64 %record.61, 1
  br i1 %record.63, label %record.62.active, label %record.62.done
record.62.active:
  %record.64 = getelementptr %pruv_v_EventKind__Text, ptr %record.60, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.64, i64 1, i64 1)
  %record.65 = load ptr, ptr %record.64
  %record.66 = getelementptr i64, ptr %record.64, i64 1
  %record.67 = load i64, ptr %record.66
  br label %record.62.done
record.62.done:
  %record.68 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 1
  %record.69 = load i8, ptr %record.68
  %record.70 = zext i8 %record.69 to i64
  %record.71 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.72 = load i8, ptr %record.71
  %record.73 = zext i8 %record.72 to i64
  %record.75 = icmp eq i64 %record.73, 1
  br i1 %record.75, label %record.74.active, label %record.74.done
record.74.active:
  %record.76 = getelementptr i8, ptr %record.71, i64 8
  br label %record.74.done
record.74.done:
  %record.77 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.77, i64 1, i64 1)
  %record.78 = load ptr, ptr %record.77
  %record.79 = getelementptr i64, ptr %record.77, i64 1
  %record.80 = load i64, ptr %record.79
  %record.81 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.81, i64 8, i64 8)
  %record.82 = load ptr, ptr %record.81
  %record.83 = getelementptr i64, ptr %record.81, i64 1
  %record.84 = load i64, ptr %record.83
  %record.85 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
  %record.86 = load i8, ptr %record.85
  %record.87 = zext i8 %record.86 to i64
  %record.89 = icmp eq i64 %record.87, 1
  br i1 %record.89, label %record.88.active, label %record.88.done
record.88.active:
  %record.90 = getelementptr i8, ptr %record.85, i64 8
  %record.91 = getelementptr %pruv_t_Inner, ptr %record.90, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.91, i64 8, i64 8)
  %record.92 = load ptr, ptr %record.91
  %record.93 = getelementptr i64, ptr %record.91, i64 1
  %record.94 = load i64, ptr %record.93
  br label %record.88.done
record.88.done:
  %record.95 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
  %record.96 = load i8, ptr %record.95
  %record.97 = zext i8 %record.96 to i64
  %record.99 = icmp eq i64 %record.97, 1
  br i1 %record.99, label %record.98.active, label %record.98.done
record.98.active:
  %record.100 = getelementptr i8, ptr %record.95, i64 8
  call void @pruv_owned_check_v1(ptr %record.100, i64 1, i64 1)
  %record.101 = load ptr, ptr %record.100
  %record.102 = getelementptr i64, ptr %record.100, i64 1
  %record.103 = load i64, ptr %record.102
  br label %record.98.done
record.98.done:
  %record.104 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.105 = load i8, ptr %record.104
  %record.106 = zext i8 %record.105 to i64
  %record.108 = icmp eq i64 %record.106, 1
  br i1 %record.108, label %record.107.active, label %record.107.done
record.107.active:
  %record.109 = getelementptr i8, ptr %record.104, i64 1
  br label %record.107.done
record.107.done:
  %record.110 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.110, i64 1, i64 1)
  %record.111 = load ptr, ptr %record.110
  %record.112 = getelementptr i64, ptr %record.110, i64 1
  %record.113 = load i64, ptr %record.112
  %record.114 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.114, i64 24, i64 8)
  %record.115 = load ptr, ptr %record.114
  %record.116 = getelementptr i64, ptr %record.114, i64 1
  %record.117 = load i64, ptr %record.116
  %record.118 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.118, i64 24, i64 8)
  %record.119 = load ptr, ptr %record.118
  %record.120 = getelementptr i64, ptr %record.118, i64 1
  %record.121 = load i64, ptr %record.120
  %record.122 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 0
  %record.123 = load i64, ptr %record.122
  %record.125 = icmp eq i64 %record.123, 1
  br i1 %record.125, label %record.124.active, label %record.124.done
record.124.active:
  %record.126 = getelementptr %pruv_v_EventKind__Text, ptr %record.122, i32 0, i32 1
  %record.127 = load ptr, ptr %record.126
  %record.128 = getelementptr i64, ptr %record.126, i64 1
  %record.129 = load i64, ptr %record.128
  br label %record.124.done
record.124.done:
  %record.130 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 1
  %record.131 = load i8, ptr %record.130
  %record.132 = zext i8 %record.131 to i64
  %record.133 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.134 = load i8, ptr %record.133
  %record.135 = zext i8 %record.134 to i64
  %record.137 = icmp eq i64 %record.135, 1
  br i1 %record.137, label %record.136.active, label %record.136.done
record.136.active:
  %record.138 = getelementptr i8, ptr %record.133, i64 8
  br label %record.136.done
record.136.done:
  %record.139 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  %record.140 = load ptr, ptr %record.139
  %record.141 = getelementptr i64, ptr %record.139, i64 1
  %record.142 = load i64, ptr %record.141
  %record.143 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  %record.144 = load ptr, ptr %record.143
  %record.145 = getelementptr i64, ptr %record.143, i64 1
  %record.146 = load i64, ptr %record.145
  %record.147 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
  %record.148 = load i8, ptr %record.147
  %record.149 = zext i8 %record.148 to i64
  %record.151 = icmp eq i64 %record.149, 1
  br i1 %record.151, label %record.150.active, label %record.150.done
record.150.active:
  %record.152 = getelementptr i8, ptr %record.147, i64 8
  %record.153 = getelementptr %pruv_t_Inner, ptr %record.152, i32 0, i32 0
  %record.154 = load ptr, ptr %record.153
  %record.155 = getelementptr i64, ptr %record.153, i64 1
  %record.156 = load i64, ptr %record.155
  br label %record.150.done
record.150.done:
  %record.157 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
  %record.158 = load i8, ptr %record.157
  %record.159 = zext i8 %record.158 to i64
  %record.161 = icmp eq i64 %record.159, 1
  br i1 %record.161, label %record.160.active, label %record.160.done
record.160.active:
  %record.162 = getelementptr i8, ptr %record.157, i64 8
  %record.163 = load ptr, ptr %record.162
  %record.164 = getelementptr i64, ptr %record.162, i64 1
  %record.165 = load i64, ptr %record.164
  br label %record.160.done
record.160.done:
  %record.166 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.167 = load i8, ptr %record.166
  %record.168 = zext i8 %record.167 to i64
  %record.170 = icmp eq i64 %record.168, 1
  br i1 %record.170, label %record.169.active, label %record.169.done
record.169.active:
  %record.171 = getelementptr i8, ptr %record.166, i64 1
  br label %record.169.done
record.169.done:
  %record.172 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  %record.173 = load ptr, ptr %record.172
  %record.174 = getelementptr i64, ptr %record.172, i64 1
  %record.175 = load i64, ptr %record.174
  %record.176 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  %record.177 = load ptr, ptr %record.176
  %record.178 = getelementptr i64, ptr %record.176, i64 1
  %record.179 = load i64, ptr %record.178
  br label %elemchk.record.180.start
elemchk.record.180.start:
  br label %elemchk.record.180.loop
elemchk.record.180.loop:
  %elemchk.record.180.i = phi i64 [ 0, %elemchk.record.180.start ], [ %elemchk.record.180.next, %elemchk.record.180.latch ]
  %record.181 = icmp eq i64 %elemchk.record.180.i, %record.179
  br i1 %record.181, label %elemchk.record.180.done, label %elemchk.record.180.item
elemchk.record.180.item:
  %record.182 = getelementptr { ptr, i64, i64 }, ptr %record.177, i64 %elemchk.record.180.i
  call void @pruv_owned_check_v1(ptr %record.182, i64 1, i64 1)
  %record.183 = load ptr, ptr %record.182
  %record.184 = getelementptr i64, ptr %record.182, i64 1
  %record.185 = load i64, ptr %record.184
  %record.186 = load ptr, ptr %record.182
  %record.187 = getelementptr i64, ptr %record.182, i64 1
  %record.188 = load i64, ptr %record.187
  br label %elemchk.record.180.latch
elemchk.record.180.latch:
  %elemchk.record.180.next = add i64 %elemchk.record.180.i, 1
  br label %elemchk.record.180.loop
elemchk.record.180.done:
  %record.189 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  %record.190 = load ptr, ptr %record.189
  %record.191 = getelementptr i64, ptr %record.189, i64 1
  %record.192 = load i64, ptr %record.191
  br label %elemchk.record.193.start
elemchk.record.193.start:
  br label %elemchk.record.193.loop
elemchk.record.193.loop:
  %elemchk.record.193.i = phi i64 [ 0, %elemchk.record.193.start ], [ %elemchk.record.193.next, %elemchk.record.193.latch ]
  %record.194 = icmp eq i64 %elemchk.record.193.i, %record.192
  br i1 %record.194, label %elemchk.record.193.done, label %elemchk.record.193.item
elemchk.record.193.item:
  %record.195 = getelementptr %pruv_t_Inner, ptr %record.190, i64 %elemchk.record.193.i
  %record.196 = getelementptr %pruv_t_Inner, ptr %record.195, i32 0, i32 0
  %record.197 = getelementptr %pruv_t_Inner, ptr %record.195, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.197, i64 8, i64 8)
  %record.198 = load ptr, ptr %record.197
  %record.199 = getelementptr i64, ptr %record.197, i64 1
  %record.200 = load i64, ptr %record.199
  %record.201 = getelementptr %pruv_t_Inner, ptr %record.195, i32 0, i32 0
  %record.202 = load ptr, ptr %record.201
  %record.203 = getelementptr i64, ptr %record.201, i64 1
  %record.204 = load i64, ptr %record.203
  br label %elemchk.record.193.latch
elemchk.record.193.latch:
  %elemchk.record.193.next = add i64 %elemchk.record.193.i, 1
  br label %elemchk.record.193.loop
elemchk.record.193.done:
  br label %elemchk.record.7.latch
elemchk.record.7.latch:
  %elemchk.record.7.next = add i64 %elemchk.record.7.i, 1
  br label %elemchk.record.7.loop
elemchk.record.7.done:
  call void @pruv_owned_check_v1(ptr %a.v, i64 248, i64 8)
  %record.205 = load ptr, ptr %a.v
  %record.206 = getelementptr i64, ptr %a.v, i64 1
  %record.207 = load i64, ptr %record.206
  br label %elemchk.record.208.start
elemchk.record.208.start:
  br label %elemchk.record.208.loop
elemchk.record.208.loop:
  %elemchk.record.208.i = phi i64 [ 0, %elemchk.record.208.start ], [ %elemchk.record.208.next, %elemchk.record.208.latch ]
  %record.209 = icmp eq i64 %elemchk.record.208.i, %record.207
  br i1 %record.209, label %elemchk.record.208.done, label %elemchk.record.208.item
elemchk.record.208.item:
  %record.210 = getelementptr %pruv_t_Event, ptr %record.205, i64 %elemchk.record.208.i
  %record.211 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 0
  %record.212 = load i64, ptr %record.211
  %record.214 = icmp eq i64 %record.212, 1
  br i1 %record.214, label %record.213.active, label %record.213.done
record.213.active:
  %record.215 = getelementptr %pruv_v_EventKind__Text, ptr %record.211, i32 0, i32 1
  %record.216 = load ptr, ptr %record.215
  %record.217 = getelementptr i64, ptr %record.215, i64 1
  %record.218 = load i64, ptr %record.217
  br label %record.213.done
record.213.done:
  %record.219 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 1
  %record.220 = load i8, ptr %record.219
  %record.221 = zext i8 %record.220 to i64
  %record.222 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 2
  %record.223 = load i8, ptr %record.222
  %record.224 = zext i8 %record.223 to i64
  %record.226 = icmp eq i64 %record.224, 1
  br i1 %record.226, label %record.225.active, label %record.225.done
record.225.active:
  %record.227 = getelementptr i8, ptr %record.222, i64 8
  br label %record.225.done
record.225.done:
  %record.228 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 3
  %record.229 = load ptr, ptr %record.228
  %record.230 = getelementptr i64, ptr %record.228, i64 1
  %record.231 = load i64, ptr %record.230
  %record.232 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 4
  %record.233 = load ptr, ptr %record.232
  %record.234 = getelementptr i64, ptr %record.232, i64 1
  %record.235 = load i64, ptr %record.234
  %record.236 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 5
  %record.237 = load i8, ptr %record.236
  %record.238 = zext i8 %record.237 to i64
  %record.240 = icmp eq i64 %record.238, 1
  br i1 %record.240, label %record.239.active, label %record.239.done
record.239.active:
  %record.241 = getelementptr i8, ptr %record.236, i64 8
  %record.242 = getelementptr %pruv_t_Inner, ptr %record.241, i32 0, i32 0
  %record.243 = load ptr, ptr %record.242
  %record.244 = getelementptr i64, ptr %record.242, i64 1
  %record.245 = load i64, ptr %record.244
  br label %record.239.done
record.239.done:
  %record.246 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 6
  %record.247 = load i8, ptr %record.246
  %record.248 = zext i8 %record.247 to i64
  %record.250 = icmp eq i64 %record.248, 1
  br i1 %record.250, label %record.249.active, label %record.249.done
record.249.active:
  %record.251 = getelementptr i8, ptr %record.246, i64 8
  %record.252 = load ptr, ptr %record.251
  %record.253 = getelementptr i64, ptr %record.251, i64 1
  %record.254 = load i64, ptr %record.253
  br label %record.249.done
record.249.done:
  %record.255 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 7
  %record.256 = load i8, ptr %record.255
  %record.257 = zext i8 %record.256 to i64
  %record.259 = icmp eq i64 %record.257, 1
  br i1 %record.259, label %record.258.active, label %record.258.done
record.258.active:
  %record.260 = getelementptr i8, ptr %record.255, i64 1
  call void @pruv_check_bool(ptr %record.260, i64 1)
  br label %record.258.done
record.258.done:
  %record.261 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 8
  %record.262 = load ptr, ptr %record.261
  %record.263 = getelementptr i64, ptr %record.261, i64 1
  %record.264 = load i64, ptr %record.263
  call void @pruv_check_bool(ptr %record.262, i64 %record.264)
  %record.265 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 9
  %record.266 = load ptr, ptr %record.265
  %record.267 = getelementptr i64, ptr %record.265, i64 1
  %record.268 = load i64, ptr %record.267
  br label %elemchk.record.269.start
elemchk.record.269.start:
  br label %elemchk.record.269.loop
elemchk.record.269.loop:
  %elemchk.record.269.i = phi i64 [ 0, %elemchk.record.269.start ], [ %elemchk.record.269.next, %elemchk.record.269.latch ]
  %record.270 = icmp eq i64 %elemchk.record.269.i, %record.268
  br i1 %record.270, label %elemchk.record.269.done, label %elemchk.record.269.item
elemchk.record.269.item:
  %record.271 = getelementptr { ptr, i64, i64 }, ptr %record.266, i64 %elemchk.record.269.i
  %record.272 = load ptr, ptr %record.271
  %record.273 = getelementptr i64, ptr %record.271, i64 1
  %record.274 = load i64, ptr %record.273
  br label %elemchk.record.269.latch
elemchk.record.269.latch:
  %elemchk.record.269.next = add i64 %elemchk.record.269.i, 1
  br label %elemchk.record.269.loop
elemchk.record.269.done:
  %record.275 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 10
  %record.276 = load ptr, ptr %record.275
  %record.277 = getelementptr i64, ptr %record.275, i64 1
  %record.278 = load i64, ptr %record.277
  br label %elemchk.record.279.start
elemchk.record.279.start:
  br label %elemchk.record.279.loop
elemchk.record.279.loop:
  %elemchk.record.279.i = phi i64 [ 0, %elemchk.record.279.start ], [ %elemchk.record.279.next, %elemchk.record.279.latch ]
  %record.280 = icmp eq i64 %elemchk.record.279.i, %record.278
  br i1 %record.280, label %elemchk.record.279.done, label %elemchk.record.279.item
elemchk.record.279.item:
  %record.281 = getelementptr %pruv_t_Inner, ptr %record.276, i64 %elemchk.record.279.i
  %record.282 = getelementptr %pruv_t_Inner, ptr %record.281, i32 0, i32 0
  %record.283 = load ptr, ptr %record.282
  %record.284 = getelementptr i64, ptr %record.282, i64 1
  %record.285 = load i64, ptr %record.284
  br label %elemchk.record.279.latch
elemchk.record.279.latch:
  %elemchk.record.279.next = add i64 %elemchk.record.279.i, 1
  br label %elemchk.record.279.loop
elemchk.record.279.done:
  br label %elemchk.record.208.latch
elemchk.record.208.latch:
  %elemchk.record.208.next = add i64 %elemchk.record.208.i, 1
  br label %elemchk.record.208.loop
elemchk.record.208.done:
  %record.286 = load ptr, ptr %a.v
  %record.287 = getelementptr i64, ptr %a.v, i64 1
  %record.288 = load i64, ptr %record.287
  br label %elemchk.record.289.start
elemchk.record.289.start:
  br label %elemchk.record.289.loop
elemchk.record.289.loop:
  %elemchk.record.289.i = phi i64 [ 0, %elemchk.record.289.start ], [ %elemchk.record.289.next, %elemchk.record.289.latch ]
  %record.290 = icmp eq i64 %elemchk.record.289.i, %record.288
  br i1 %record.290, label %elemchk.record.289.done, label %elemchk.record.289.item
elemchk.record.289.item:
  %record.291 = getelementptr %pruv_t_Event, ptr %record.286, i64 %elemchk.record.289.i
  %record.292 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 0
  %record.293 = load i64, ptr %record.292
  %record.295 = icmp eq i64 %record.293, 1
  br i1 %record.295, label %record.294.active, label %record.294.done
record.294.active:
  %record.296 = getelementptr %pruv_v_EventKind__Text, ptr %record.292, i32 0, i32 1
  %record.297 = load ptr, ptr %record.296
  %record.298 = getelementptr i64, ptr %record.296, i64 1
  %record.299 = load i64, ptr %record.298
  call void @pruv_check_utf8(ptr %record.297, i64 %record.299)
  br label %record.294.done
record.294.done:
  %record.300 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 1
  %record.301 = load i8, ptr %record.300
  %record.302 = zext i8 %record.301 to i64
  %record.303 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 2
  %record.304 = load i8, ptr %record.303
  %record.305 = zext i8 %record.304 to i64
  %record.307 = icmp eq i64 %record.305, 1
  br i1 %record.307, label %record.306.active, label %record.306.done
record.306.active:
  %record.308 = getelementptr i8, ptr %record.303, i64 8
  br label %record.306.done
record.306.done:
  %record.309 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 3
  %record.310 = load ptr, ptr %record.309
  %record.311 = getelementptr i64, ptr %record.309, i64 1
  %record.312 = load i64, ptr %record.311
  call void @pruv_check_utf8(ptr %record.310, i64 %record.312)
  %record.313 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 4
  %record.314 = load ptr, ptr %record.313
  %record.315 = getelementptr i64, ptr %record.313, i64 1
  %record.316 = load i64, ptr %record.315
  %record.317 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 5
  %record.318 = load i8, ptr %record.317
  %record.319 = zext i8 %record.318 to i64
  %record.321 = icmp eq i64 %record.319, 1
  br i1 %record.321, label %record.320.active, label %record.320.done
record.320.active:
  %record.322 = getelementptr i8, ptr %record.317, i64 8
  %record.323 = getelementptr %pruv_t_Inner, ptr %record.322, i32 0, i32 0
  %record.324 = load ptr, ptr %record.323
  %record.325 = getelementptr i64, ptr %record.323, i64 1
  %record.326 = load i64, ptr %record.325
  br label %record.320.done
record.320.done:
  %record.327 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 6
  %record.328 = load i8, ptr %record.327
  %record.329 = zext i8 %record.328 to i64
  %record.331 = icmp eq i64 %record.329, 1
  br i1 %record.331, label %record.330.active, label %record.330.done
record.330.active:
  %record.332 = getelementptr i8, ptr %record.327, i64 8
  %record.333 = load ptr, ptr %record.332
  %record.334 = getelementptr i64, ptr %record.332, i64 1
  %record.335 = load i64, ptr %record.334
  call void @pruv_check_utf8(ptr %record.333, i64 %record.335)
  br label %record.330.done
record.330.done:
  %record.336 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 7
  %record.337 = load i8, ptr %record.336
  %record.338 = zext i8 %record.337 to i64
  %record.340 = icmp eq i64 %record.338, 1
  br i1 %record.340, label %record.339.active, label %record.339.done
record.339.active:
  %record.341 = getelementptr i8, ptr %record.336, i64 1
  br label %record.339.done
record.339.done:
  %record.342 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 8
  %record.343 = load ptr, ptr %record.342
  %record.344 = getelementptr i64, ptr %record.342, i64 1
  %record.345 = load i64, ptr %record.344
  %record.346 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 9
  %record.347 = load ptr, ptr %record.346
  %record.348 = getelementptr i64, ptr %record.346, i64 1
  %record.349 = load i64, ptr %record.348
  br label %elemchk.record.350.start
elemchk.record.350.start:
  br label %elemchk.record.350.loop
elemchk.record.350.loop:
  %elemchk.record.350.i = phi i64 [ 0, %elemchk.record.350.start ], [ %elemchk.record.350.next, %elemchk.record.350.latch ]
  %record.351 = icmp eq i64 %elemchk.record.350.i, %record.349
  br i1 %record.351, label %elemchk.record.350.done, label %elemchk.record.350.item
elemchk.record.350.item:
  %record.352 = getelementptr { ptr, i64, i64 }, ptr %record.347, i64 %elemchk.record.350.i
  %record.353 = load ptr, ptr %record.352
  %record.354 = getelementptr i64, ptr %record.352, i64 1
  %record.355 = load i64, ptr %record.354
  call void @pruv_check_utf8(ptr %record.353, i64 %record.355)
  br label %elemchk.record.350.latch
elemchk.record.350.latch:
  %elemchk.record.350.next = add i64 %elemchk.record.350.i, 1
  br label %elemchk.record.350.loop
elemchk.record.350.done:
  %record.356 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 10
  %record.357 = load ptr, ptr %record.356
  %record.358 = getelementptr i64, ptr %record.356, i64 1
  %record.359 = load i64, ptr %record.358
  br label %elemchk.record.360.start
elemchk.record.360.start:
  br label %elemchk.record.360.loop
elemchk.record.360.loop:
  %elemchk.record.360.i = phi i64 [ 0, %elemchk.record.360.start ], [ %elemchk.record.360.next, %elemchk.record.360.latch ]
  %record.361 = icmp eq i64 %elemchk.record.360.i, %record.359
  br i1 %record.361, label %elemchk.record.360.done, label %elemchk.record.360.item
elemchk.record.360.item:
  %record.362 = getelementptr %pruv_t_Inner, ptr %record.357, i64 %elemchk.record.360.i
  %record.363 = getelementptr %pruv_t_Inner, ptr %record.362, i32 0, i32 0
  %record.364 = load ptr, ptr %record.363
  %record.365 = getelementptr i64, ptr %record.363, i64 1
  %record.366 = load i64, ptr %record.365
  br label %elemchk.record.360.latch
elemchk.record.360.latch:
  %elemchk.record.360.next = add i64 %elemchk.record.360.i, 1
  br label %elemchk.record.360.loop
elemchk.record.360.done:
  br label %elemchk.record.289.latch
elemchk.record.289.latch:
  %elemchk.record.289.next = add i64 %elemchk.record.289.i, 1
  br label %elemchk.record.289.loop
elemchk.record.289.done:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  %record.367 = load ptr, ptr %a.v
  %record.368 = getelementptr i64, ptr %a.v, i64 1
  %record.369 = load i64, ptr %record.368
  %record.370 = getelementptr i64, ptr %a.v, i64 2
  %record.371 = load i64, ptr %record.370
  call void @pruv_region_push_v1(ptr %regions, ptr %record.367, i64 %record.371, i64 248, i64 0)
  br label %record.372.start
record.372.start:
  br label %record.372.loop
record.372.loop:
  %record.372.i = phi i64 [ 0, %record.372.start ], [ %record.372.next, %record.372.latch ]
  %record.373 = icmp eq i64 %record.372.i, %record.369
  br i1 %record.373, label %record.372.done, label %record.372.item
record.372.item:
  %record.374 = getelementptr %pruv_t_Event, ptr %record.367, i64 %record.372.i
  %record.375 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 0
  %record.376 = load i64, ptr %record.375
  %record.378 = icmp eq i64 %record.376, 1
  br i1 %record.378, label %record.377.active, label %record.377.done
record.377.active:
  %record.379 = getelementptr %pruv_v_EventKind__Text, ptr %record.375, i32 0, i32 1
  %record.380 = load ptr, ptr %record.379
  %record.381 = getelementptr i64, ptr %record.379, i64 1
  %record.382 = load i64, ptr %record.381
  %record.383 = getelementptr i64, ptr %record.379, i64 2
  %record.384 = load i64, ptr %record.383
  call void @pruv_region_push_v1(ptr %regions, ptr %record.380, i64 %record.384, i64 1, i64 0)
  br label %record.377.done
record.377.done:
  %record.385 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 1
  %record.386 = load i8, ptr %record.385
  %record.387 = zext i8 %record.386 to i64
  %record.388 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 2
  %record.389 = load i8, ptr %record.388
  %record.390 = zext i8 %record.389 to i64
  %record.392 = icmp eq i64 %record.390, 1
  br i1 %record.392, label %record.391.active, label %record.391.done
record.391.active:
  %record.393 = getelementptr i8, ptr %record.388, i64 8
  br label %record.391.done
record.391.done:
  %record.394 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 3
  %record.395 = load ptr, ptr %record.394
  %record.396 = getelementptr i64, ptr %record.394, i64 1
  %record.397 = load i64, ptr %record.396
  %record.398 = getelementptr i64, ptr %record.394, i64 2
  %record.399 = load i64, ptr %record.398
  call void @pruv_region_push_v1(ptr %regions, ptr %record.395, i64 %record.399, i64 1, i64 0)
  %record.400 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 4
  %record.401 = load ptr, ptr %record.400
  %record.402 = getelementptr i64, ptr %record.400, i64 1
  %record.403 = load i64, ptr %record.402
  %record.404 = getelementptr i64, ptr %record.400, i64 2
  %record.405 = load i64, ptr %record.404
  call void @pruv_region_push_v1(ptr %regions, ptr %record.401, i64 %record.405, i64 8, i64 0)
  %record.406 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 5
  %record.407 = load i8, ptr %record.406
  %record.408 = zext i8 %record.407 to i64
  %record.410 = icmp eq i64 %record.408, 1
  br i1 %record.410, label %record.409.active, label %record.409.done
record.409.active:
  %record.411 = getelementptr i8, ptr %record.406, i64 8
  %record.412 = getelementptr %pruv_t_Inner, ptr %record.411, i32 0, i32 0
  %record.413 = load ptr, ptr %record.412
  %record.414 = getelementptr i64, ptr %record.412, i64 1
  %record.415 = load i64, ptr %record.414
  %record.416 = getelementptr i64, ptr %record.412, i64 2
  %record.417 = load i64, ptr %record.416
  call void @pruv_region_push_v1(ptr %regions, ptr %record.413, i64 %record.417, i64 8, i64 0)
  br label %record.409.done
record.409.done:
  %record.418 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 6
  %record.419 = load i8, ptr %record.418
  %record.420 = zext i8 %record.419 to i64
  %record.422 = icmp eq i64 %record.420, 1
  br i1 %record.422, label %record.421.active, label %record.421.done
record.421.active:
  %record.423 = getelementptr i8, ptr %record.418, i64 8
  %record.424 = load ptr, ptr %record.423
  %record.425 = getelementptr i64, ptr %record.423, i64 1
  %record.426 = load i64, ptr %record.425
  %record.427 = getelementptr i64, ptr %record.423, i64 2
  %record.428 = load i64, ptr %record.427
  call void @pruv_region_push_v1(ptr %regions, ptr %record.424, i64 %record.428, i64 1, i64 0)
  br label %record.421.done
record.421.done:
  %record.429 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 7
  %record.430 = load i8, ptr %record.429
  %record.431 = zext i8 %record.430 to i64
  %record.433 = icmp eq i64 %record.431, 1
  br i1 %record.433, label %record.432.active, label %record.432.done
record.432.active:
  %record.434 = getelementptr i8, ptr %record.429, i64 1
  br label %record.432.done
record.432.done:
  %record.435 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 8
  %record.436 = load ptr, ptr %record.435
  %record.437 = getelementptr i64, ptr %record.435, i64 1
  %record.438 = load i64, ptr %record.437
  %record.439 = getelementptr i64, ptr %record.435, i64 2
  %record.440 = load i64, ptr %record.439
  call void @pruv_region_push_v1(ptr %regions, ptr %record.436, i64 %record.440, i64 1, i64 0)
  %record.441 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 9
  %record.442 = load ptr, ptr %record.441
  %record.443 = getelementptr i64, ptr %record.441, i64 1
  %record.444 = load i64, ptr %record.443
  %record.445 = getelementptr i64, ptr %record.441, i64 2
  %record.446 = load i64, ptr %record.445
  call void @pruv_region_push_v1(ptr %regions, ptr %record.442, i64 %record.446, i64 24, i64 0)
  br label %record.447.start
record.447.start:
  br label %record.447.loop
record.447.loop:
  %record.447.i = phi i64 [ 0, %record.447.start ], [ %record.447.next, %record.447.latch ]
  %record.448 = icmp eq i64 %record.447.i, %record.444
  br i1 %record.448, label %record.447.done, label %record.447.item
record.447.item:
  %record.449 = getelementptr { ptr, i64, i64 }, ptr %record.442, i64 %record.447.i
  %record.450 = load ptr, ptr %record.449
  %record.451 = getelementptr i64, ptr %record.449, i64 1
  %record.452 = load i64, ptr %record.451
  %record.453 = getelementptr i64, ptr %record.449, i64 2
  %record.454 = load i64, ptr %record.453
  call void @pruv_region_push_v1(ptr %regions, ptr %record.450, i64 %record.454, i64 1, i64 0)
  br label %record.447.latch
record.447.latch:
  %record.447.next = add i64 %record.447.i, 1
  br label %record.447.loop
record.447.done:
  %record.455 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 10
  %record.456 = load ptr, ptr %record.455
  %record.457 = getelementptr i64, ptr %record.455, i64 1
  %record.458 = load i64, ptr %record.457
  %record.459 = getelementptr i64, ptr %record.455, i64 2
  %record.460 = load i64, ptr %record.459
  call void @pruv_region_push_v1(ptr %regions, ptr %record.456, i64 %record.460, i64 24, i64 0)
  br label %record.461.start
record.461.start:
  br label %record.461.loop
record.461.loop:
  %record.461.i = phi i64 [ 0, %record.461.start ], [ %record.461.next, %record.461.latch ]
  %record.462 = icmp eq i64 %record.461.i, %record.458
  br i1 %record.462, label %record.461.done, label %record.461.item
record.461.item:
  %record.463 = getelementptr %pruv_t_Inner, ptr %record.456, i64 %record.461.i
  %record.464 = getelementptr %pruv_t_Inner, ptr %record.463, i32 0, i32 0
  %record.465 = load ptr, ptr %record.464
  %record.466 = getelementptr i64, ptr %record.464, i64 1
  %record.467 = load i64, ptr %record.466
  %record.468 = getelementptr i64, ptr %record.464, i64 2
  %record.469 = load i64, ptr %record.468
  call void @pruv_region_push_v1(ptr %regions, ptr %record.465, i64 %record.469, i64 8, i64 0)
  br label %record.461.latch
record.461.latch:
  %record.461.next = add i64 %record.461.i, 1
  br label %record.461.loop
record.461.done:
  br label %record.372.latch
record.372.latch:
  %record.372.next = add i64 %record.372.i, 1
  br label %record.372.loop
record.372.done:
  %record.470 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.471 = icmp eq i32 %record.470, 0
  br i1 %record.471, label %record.472.ok, label %record.472.bad
record.472.bad:
  call void @pruv_panic_requires(ptr @.str.5, ptr @.str.2)
  unreachable
record.472.ok:
  %r = call i64 @read_rows__pruv_body(ptr %a.v)
  ret i64 %r
}

define i64 @pruv_abi_read_rows__hostview(ptr %a.v, ptr %hv.t, ptr %hv.k) alwaysinline {
entry:
  %r = call i64 @read_rows__hv__pruv_body(ptr %a.v, ptr %hv.t, ptr %hv.k)
  ret i64 %r
}

define internal void @rows__pruv_body(ptr noundef %out, ptr noundef noalias %p.v) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  store { ptr, i64, i64 } zeroinitializer, ptr %p.v
  call void @pruv_vdrop__Event(ptr %p.v)
  store { ptr, i64, i64 } %t1, ptr %out
  ret void
}

define void @pruv_abi_rows(ptr %a.v, ptr %out) {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 248, i64 8)
  %record.1 = load ptr, ptr %a.v
  %record.2 = getelementptr i64, ptr %a.v, i64 1
  %record.3 = load i64, ptr %record.2
  %record.4 = load ptr, ptr %a.v
  %record.5 = getelementptr i64, ptr %a.v, i64 1
  %record.6 = load i64, ptr %record.5
  br label %elemchk.record.7.start
elemchk.record.7.start:
  br label %elemchk.record.7.loop
elemchk.record.7.loop:
  %elemchk.record.7.i = phi i64 [ 0, %elemchk.record.7.start ], [ %elemchk.record.7.next, %elemchk.record.7.latch ]
  %record.8 = icmp eq i64 %elemchk.record.7.i, %record.6
  br i1 %record.8, label %elemchk.record.7.done, label %elemchk.record.7.item
elemchk.record.7.item:
  %record.9 = getelementptr %pruv_t_Event, ptr %record.4, i64 %elemchk.record.7.i
  %record.10 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 0
  %record.11 = load i64, ptr %record.10
  %record.12 = icmp ult i64 %record.11, 2
  br i1 %record.12, label %record.13.ok, label %record.13.bad
record.13.bad:
  call void @pruv_panic_repr(i64 %record.11, ptr @.str.0)
  unreachable
record.13.ok:
  %record.15 = icmp eq i64 %record.11, 1
  br i1 %record.15, label %record.14.active, label %record.14.done
record.14.active:
  %record.16 = getelementptr %pruv_v_EventKind__Text, ptr %record.10, i32 0, i32 1
  br label %record.14.done
record.14.done:
  %record.17 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 1
  %record.18 = load i8, ptr %record.17
  %record.19 = zext i8 %record.18 to i64
  %record.20 = icmp ult i64 %record.19, 2
  br i1 %record.20, label %record.21.ok, label %record.21.bad
record.21.bad:
  call void @pruv_panic_repr(i64 %record.19, ptr @.str.0)
  unreachable
record.21.ok:
  %record.22 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.23 = load i8, ptr %record.22
  %record.24 = zext i8 %record.23 to i64
  %record.25 = icmp ult i64 %record.24, 2
  br i1 %record.25, label %record.26.ok, label %record.26.bad
record.26.bad:
  call void @pruv_panic_repr(i64 %record.24, ptr @.str.0)
  unreachable
record.26.ok:
  %record.28 = icmp eq i64 %record.24, 1
  br i1 %record.28, label %record.27.active, label %record.27.done
record.27.active:
  %record.29 = getelementptr i8, ptr %record.22, i64 8
  br label %record.27.done
record.27.done:
  %record.30 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  %record.31 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  %record.32 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
  %record.33 = load i8, ptr %record.32
  %record.34 = zext i8 %record.33 to i64
  %record.35 = icmp ult i64 %record.34, 2
  br i1 %record.35, label %record.36.ok, label %record.36.bad
record.36.bad:
  call void @pruv_panic_repr(i64 %record.34, ptr @.str.0)
  unreachable
record.36.ok:
  %record.38 = icmp eq i64 %record.34, 1
  br i1 %record.38, label %record.37.active, label %record.37.done
record.37.active:
  %record.39 = getelementptr i8, ptr %record.32, i64 8
  %record.40 = getelementptr %pruv_t_Inner, ptr %record.39, i32 0, i32 0
  br label %record.37.done
record.37.done:
  %record.41 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
  %record.42 = load i8, ptr %record.41
  %record.43 = zext i8 %record.42 to i64
  %record.44 = icmp ult i64 %record.43, 2
  br i1 %record.44, label %record.45.ok, label %record.45.bad
record.45.bad:
  call void @pruv_panic_repr(i64 %record.43, ptr @.str.0)
  unreachable
record.45.ok:
  %record.47 = icmp eq i64 %record.43, 1
  br i1 %record.47, label %record.46.active, label %record.46.done
record.46.active:
  %record.48 = getelementptr i8, ptr %record.41, i64 8
  br label %record.46.done
record.46.done:
  %record.49 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.50 = load i8, ptr %record.49
  %record.51 = zext i8 %record.50 to i64
  %record.52 = icmp ult i64 %record.51, 2
  br i1 %record.52, label %record.53.ok, label %record.53.bad
record.53.bad:
  call void @pruv_panic_repr(i64 %record.51, ptr @.str.0)
  unreachable
record.53.ok:
  %record.55 = icmp eq i64 %record.51, 1
  br i1 %record.55, label %record.54.active, label %record.54.done
record.54.active:
  %record.56 = getelementptr i8, ptr %record.49, i64 1
  br label %record.54.done
record.54.done:
  %record.57 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  %record.58 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  %record.59 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  %record.60 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 0
  %record.61 = load i64, ptr %record.60
  %record.63 = icmp eq i64 %record.61, 1
  br i1 %record.63, label %record.62.active, label %record.62.done
record.62.active:
  %record.64 = getelementptr %pruv_v_EventKind__Text, ptr %record.60, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.64, i64 1, i64 1)
  %record.65 = load ptr, ptr %record.64
  %record.66 = getelementptr i64, ptr %record.64, i64 1
  %record.67 = load i64, ptr %record.66
  br label %record.62.done
record.62.done:
  %record.68 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 1
  %record.69 = load i8, ptr %record.68
  %record.70 = zext i8 %record.69 to i64
  %record.71 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.72 = load i8, ptr %record.71
  %record.73 = zext i8 %record.72 to i64
  %record.75 = icmp eq i64 %record.73, 1
  br i1 %record.75, label %record.74.active, label %record.74.done
record.74.active:
  %record.76 = getelementptr i8, ptr %record.71, i64 8
  br label %record.74.done
record.74.done:
  %record.77 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.77, i64 1, i64 1)
  %record.78 = load ptr, ptr %record.77
  %record.79 = getelementptr i64, ptr %record.77, i64 1
  %record.80 = load i64, ptr %record.79
  %record.81 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.81, i64 8, i64 8)
  %record.82 = load ptr, ptr %record.81
  %record.83 = getelementptr i64, ptr %record.81, i64 1
  %record.84 = load i64, ptr %record.83
  %record.85 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
  %record.86 = load i8, ptr %record.85
  %record.87 = zext i8 %record.86 to i64
  %record.89 = icmp eq i64 %record.87, 1
  br i1 %record.89, label %record.88.active, label %record.88.done
record.88.active:
  %record.90 = getelementptr i8, ptr %record.85, i64 8
  %record.91 = getelementptr %pruv_t_Inner, ptr %record.90, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.91, i64 8, i64 8)
  %record.92 = load ptr, ptr %record.91
  %record.93 = getelementptr i64, ptr %record.91, i64 1
  %record.94 = load i64, ptr %record.93
  br label %record.88.done
record.88.done:
  %record.95 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
  %record.96 = load i8, ptr %record.95
  %record.97 = zext i8 %record.96 to i64
  %record.99 = icmp eq i64 %record.97, 1
  br i1 %record.99, label %record.98.active, label %record.98.done
record.98.active:
  %record.100 = getelementptr i8, ptr %record.95, i64 8
  call void @pruv_owned_check_v1(ptr %record.100, i64 1, i64 1)
  %record.101 = load ptr, ptr %record.100
  %record.102 = getelementptr i64, ptr %record.100, i64 1
  %record.103 = load i64, ptr %record.102
  br label %record.98.done
record.98.done:
  %record.104 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.105 = load i8, ptr %record.104
  %record.106 = zext i8 %record.105 to i64
  %record.108 = icmp eq i64 %record.106, 1
  br i1 %record.108, label %record.107.active, label %record.107.done
record.107.active:
  %record.109 = getelementptr i8, ptr %record.104, i64 1
  br label %record.107.done
record.107.done:
  %record.110 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.110, i64 1, i64 1)
  %record.111 = load ptr, ptr %record.110
  %record.112 = getelementptr i64, ptr %record.110, i64 1
  %record.113 = load i64, ptr %record.112
  %record.114 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.114, i64 24, i64 8)
  %record.115 = load ptr, ptr %record.114
  %record.116 = getelementptr i64, ptr %record.114, i64 1
  %record.117 = load i64, ptr %record.116
  %record.118 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.118, i64 24, i64 8)
  %record.119 = load ptr, ptr %record.118
  %record.120 = getelementptr i64, ptr %record.118, i64 1
  %record.121 = load i64, ptr %record.120
  %record.122 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 0
  %record.123 = load i64, ptr %record.122
  %record.125 = icmp eq i64 %record.123, 1
  br i1 %record.125, label %record.124.active, label %record.124.done
record.124.active:
  %record.126 = getelementptr %pruv_v_EventKind__Text, ptr %record.122, i32 0, i32 1
  %record.127 = load ptr, ptr %record.126
  %record.128 = getelementptr i64, ptr %record.126, i64 1
  %record.129 = load i64, ptr %record.128
  br label %record.124.done
record.124.done:
  %record.130 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 1
  %record.131 = load i8, ptr %record.130
  %record.132 = zext i8 %record.131 to i64
  %record.133 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.134 = load i8, ptr %record.133
  %record.135 = zext i8 %record.134 to i64
  %record.137 = icmp eq i64 %record.135, 1
  br i1 %record.137, label %record.136.active, label %record.136.done
record.136.active:
  %record.138 = getelementptr i8, ptr %record.133, i64 8
  br label %record.136.done
record.136.done:
  %record.139 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  %record.140 = load ptr, ptr %record.139
  %record.141 = getelementptr i64, ptr %record.139, i64 1
  %record.142 = load i64, ptr %record.141
  %record.143 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  %record.144 = load ptr, ptr %record.143
  %record.145 = getelementptr i64, ptr %record.143, i64 1
  %record.146 = load i64, ptr %record.145
  %record.147 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
  %record.148 = load i8, ptr %record.147
  %record.149 = zext i8 %record.148 to i64
  %record.151 = icmp eq i64 %record.149, 1
  br i1 %record.151, label %record.150.active, label %record.150.done
record.150.active:
  %record.152 = getelementptr i8, ptr %record.147, i64 8
  %record.153 = getelementptr %pruv_t_Inner, ptr %record.152, i32 0, i32 0
  %record.154 = load ptr, ptr %record.153
  %record.155 = getelementptr i64, ptr %record.153, i64 1
  %record.156 = load i64, ptr %record.155
  br label %record.150.done
record.150.done:
  %record.157 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
  %record.158 = load i8, ptr %record.157
  %record.159 = zext i8 %record.158 to i64
  %record.161 = icmp eq i64 %record.159, 1
  br i1 %record.161, label %record.160.active, label %record.160.done
record.160.active:
  %record.162 = getelementptr i8, ptr %record.157, i64 8
  %record.163 = load ptr, ptr %record.162
  %record.164 = getelementptr i64, ptr %record.162, i64 1
  %record.165 = load i64, ptr %record.164
  br label %record.160.done
record.160.done:
  %record.166 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.167 = load i8, ptr %record.166
  %record.168 = zext i8 %record.167 to i64
  %record.170 = icmp eq i64 %record.168, 1
  br i1 %record.170, label %record.169.active, label %record.169.done
record.169.active:
  %record.171 = getelementptr i8, ptr %record.166, i64 1
  br label %record.169.done
record.169.done:
  %record.172 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  %record.173 = load ptr, ptr %record.172
  %record.174 = getelementptr i64, ptr %record.172, i64 1
  %record.175 = load i64, ptr %record.174
  %record.176 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  %record.177 = load ptr, ptr %record.176
  %record.178 = getelementptr i64, ptr %record.176, i64 1
  %record.179 = load i64, ptr %record.178
  br label %elemchk.record.180.start
elemchk.record.180.start:
  br label %elemchk.record.180.loop
elemchk.record.180.loop:
  %elemchk.record.180.i = phi i64 [ 0, %elemchk.record.180.start ], [ %elemchk.record.180.next, %elemchk.record.180.latch ]
  %record.181 = icmp eq i64 %elemchk.record.180.i, %record.179
  br i1 %record.181, label %elemchk.record.180.done, label %elemchk.record.180.item
elemchk.record.180.item:
  %record.182 = getelementptr { ptr, i64, i64 }, ptr %record.177, i64 %elemchk.record.180.i
  call void @pruv_owned_check_v1(ptr %record.182, i64 1, i64 1)
  %record.183 = load ptr, ptr %record.182
  %record.184 = getelementptr i64, ptr %record.182, i64 1
  %record.185 = load i64, ptr %record.184
  %record.186 = load ptr, ptr %record.182
  %record.187 = getelementptr i64, ptr %record.182, i64 1
  %record.188 = load i64, ptr %record.187
  br label %elemchk.record.180.latch
elemchk.record.180.latch:
  %elemchk.record.180.next = add i64 %elemchk.record.180.i, 1
  br label %elemchk.record.180.loop
elemchk.record.180.done:
  %record.189 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  %record.190 = load ptr, ptr %record.189
  %record.191 = getelementptr i64, ptr %record.189, i64 1
  %record.192 = load i64, ptr %record.191
  br label %elemchk.record.193.start
elemchk.record.193.start:
  br label %elemchk.record.193.loop
elemchk.record.193.loop:
  %elemchk.record.193.i = phi i64 [ 0, %elemchk.record.193.start ], [ %elemchk.record.193.next, %elemchk.record.193.latch ]
  %record.194 = icmp eq i64 %elemchk.record.193.i, %record.192
  br i1 %record.194, label %elemchk.record.193.done, label %elemchk.record.193.item
elemchk.record.193.item:
  %record.195 = getelementptr %pruv_t_Inner, ptr %record.190, i64 %elemchk.record.193.i
  %record.196 = getelementptr %pruv_t_Inner, ptr %record.195, i32 0, i32 0
  %record.197 = getelementptr %pruv_t_Inner, ptr %record.195, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.197, i64 8, i64 8)
  %record.198 = load ptr, ptr %record.197
  %record.199 = getelementptr i64, ptr %record.197, i64 1
  %record.200 = load i64, ptr %record.199
  %record.201 = getelementptr %pruv_t_Inner, ptr %record.195, i32 0, i32 0
  %record.202 = load ptr, ptr %record.201
  %record.203 = getelementptr i64, ptr %record.201, i64 1
  %record.204 = load i64, ptr %record.203
  br label %elemchk.record.193.latch
elemchk.record.193.latch:
  %elemchk.record.193.next = add i64 %elemchk.record.193.i, 1
  br label %elemchk.record.193.loop
elemchk.record.193.done:
  br label %elemchk.record.7.latch
elemchk.record.7.latch:
  %elemchk.record.7.next = add i64 %elemchk.record.7.i, 1
  br label %elemchk.record.7.loop
elemchk.record.7.done:
  call void @pruv_owned_check_v1(ptr %a.v, i64 248, i64 8)
  %record.205 = load ptr, ptr %a.v
  %record.206 = getelementptr i64, ptr %a.v, i64 1
  %record.207 = load i64, ptr %record.206
  br label %elemchk.record.208.start
elemchk.record.208.start:
  br label %elemchk.record.208.loop
elemchk.record.208.loop:
  %elemchk.record.208.i = phi i64 [ 0, %elemchk.record.208.start ], [ %elemchk.record.208.next, %elemchk.record.208.latch ]
  %record.209 = icmp eq i64 %elemchk.record.208.i, %record.207
  br i1 %record.209, label %elemchk.record.208.done, label %elemchk.record.208.item
elemchk.record.208.item:
  %record.210 = getelementptr %pruv_t_Event, ptr %record.205, i64 %elemchk.record.208.i
  %record.211 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 0
  %record.212 = load i64, ptr %record.211
  %record.214 = icmp eq i64 %record.212, 1
  br i1 %record.214, label %record.213.active, label %record.213.done
record.213.active:
  %record.215 = getelementptr %pruv_v_EventKind__Text, ptr %record.211, i32 0, i32 1
  %record.216 = load ptr, ptr %record.215
  %record.217 = getelementptr i64, ptr %record.215, i64 1
  %record.218 = load i64, ptr %record.217
  br label %record.213.done
record.213.done:
  %record.219 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 1
  %record.220 = load i8, ptr %record.219
  %record.221 = zext i8 %record.220 to i64
  %record.222 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 2
  %record.223 = load i8, ptr %record.222
  %record.224 = zext i8 %record.223 to i64
  %record.226 = icmp eq i64 %record.224, 1
  br i1 %record.226, label %record.225.active, label %record.225.done
record.225.active:
  %record.227 = getelementptr i8, ptr %record.222, i64 8
  br label %record.225.done
record.225.done:
  %record.228 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 3
  %record.229 = load ptr, ptr %record.228
  %record.230 = getelementptr i64, ptr %record.228, i64 1
  %record.231 = load i64, ptr %record.230
  %record.232 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 4
  %record.233 = load ptr, ptr %record.232
  %record.234 = getelementptr i64, ptr %record.232, i64 1
  %record.235 = load i64, ptr %record.234
  %record.236 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 5
  %record.237 = load i8, ptr %record.236
  %record.238 = zext i8 %record.237 to i64
  %record.240 = icmp eq i64 %record.238, 1
  br i1 %record.240, label %record.239.active, label %record.239.done
record.239.active:
  %record.241 = getelementptr i8, ptr %record.236, i64 8
  %record.242 = getelementptr %pruv_t_Inner, ptr %record.241, i32 0, i32 0
  %record.243 = load ptr, ptr %record.242
  %record.244 = getelementptr i64, ptr %record.242, i64 1
  %record.245 = load i64, ptr %record.244
  br label %record.239.done
record.239.done:
  %record.246 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 6
  %record.247 = load i8, ptr %record.246
  %record.248 = zext i8 %record.247 to i64
  %record.250 = icmp eq i64 %record.248, 1
  br i1 %record.250, label %record.249.active, label %record.249.done
record.249.active:
  %record.251 = getelementptr i8, ptr %record.246, i64 8
  %record.252 = load ptr, ptr %record.251
  %record.253 = getelementptr i64, ptr %record.251, i64 1
  %record.254 = load i64, ptr %record.253
  br label %record.249.done
record.249.done:
  %record.255 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 7
  %record.256 = load i8, ptr %record.255
  %record.257 = zext i8 %record.256 to i64
  %record.259 = icmp eq i64 %record.257, 1
  br i1 %record.259, label %record.258.active, label %record.258.done
record.258.active:
  %record.260 = getelementptr i8, ptr %record.255, i64 1
  call void @pruv_check_bool(ptr %record.260, i64 1)
  br label %record.258.done
record.258.done:
  %record.261 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 8
  %record.262 = load ptr, ptr %record.261
  %record.263 = getelementptr i64, ptr %record.261, i64 1
  %record.264 = load i64, ptr %record.263
  call void @pruv_check_bool(ptr %record.262, i64 %record.264)
  %record.265 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 9
  %record.266 = load ptr, ptr %record.265
  %record.267 = getelementptr i64, ptr %record.265, i64 1
  %record.268 = load i64, ptr %record.267
  br label %elemchk.record.269.start
elemchk.record.269.start:
  br label %elemchk.record.269.loop
elemchk.record.269.loop:
  %elemchk.record.269.i = phi i64 [ 0, %elemchk.record.269.start ], [ %elemchk.record.269.next, %elemchk.record.269.latch ]
  %record.270 = icmp eq i64 %elemchk.record.269.i, %record.268
  br i1 %record.270, label %elemchk.record.269.done, label %elemchk.record.269.item
elemchk.record.269.item:
  %record.271 = getelementptr { ptr, i64, i64 }, ptr %record.266, i64 %elemchk.record.269.i
  %record.272 = load ptr, ptr %record.271
  %record.273 = getelementptr i64, ptr %record.271, i64 1
  %record.274 = load i64, ptr %record.273
  br label %elemchk.record.269.latch
elemchk.record.269.latch:
  %elemchk.record.269.next = add i64 %elemchk.record.269.i, 1
  br label %elemchk.record.269.loop
elemchk.record.269.done:
  %record.275 = getelementptr %pruv_t_Event, ptr %record.210, i32 0, i32 10
  %record.276 = load ptr, ptr %record.275
  %record.277 = getelementptr i64, ptr %record.275, i64 1
  %record.278 = load i64, ptr %record.277
  br label %elemchk.record.279.start
elemchk.record.279.start:
  br label %elemchk.record.279.loop
elemchk.record.279.loop:
  %elemchk.record.279.i = phi i64 [ 0, %elemchk.record.279.start ], [ %elemchk.record.279.next, %elemchk.record.279.latch ]
  %record.280 = icmp eq i64 %elemchk.record.279.i, %record.278
  br i1 %record.280, label %elemchk.record.279.done, label %elemchk.record.279.item
elemchk.record.279.item:
  %record.281 = getelementptr %pruv_t_Inner, ptr %record.276, i64 %elemchk.record.279.i
  %record.282 = getelementptr %pruv_t_Inner, ptr %record.281, i32 0, i32 0
  %record.283 = load ptr, ptr %record.282
  %record.284 = getelementptr i64, ptr %record.282, i64 1
  %record.285 = load i64, ptr %record.284
  br label %elemchk.record.279.latch
elemchk.record.279.latch:
  %elemchk.record.279.next = add i64 %elemchk.record.279.i, 1
  br label %elemchk.record.279.loop
elemchk.record.279.done:
  br label %elemchk.record.208.latch
elemchk.record.208.latch:
  %elemchk.record.208.next = add i64 %elemchk.record.208.i, 1
  br label %elemchk.record.208.loop
elemchk.record.208.done:
  %record.286 = load ptr, ptr %a.v
  %record.287 = getelementptr i64, ptr %a.v, i64 1
  %record.288 = load i64, ptr %record.287
  br label %elemchk.record.289.start
elemchk.record.289.start:
  br label %elemchk.record.289.loop
elemchk.record.289.loop:
  %elemchk.record.289.i = phi i64 [ 0, %elemchk.record.289.start ], [ %elemchk.record.289.next, %elemchk.record.289.latch ]
  %record.290 = icmp eq i64 %elemchk.record.289.i, %record.288
  br i1 %record.290, label %elemchk.record.289.done, label %elemchk.record.289.item
elemchk.record.289.item:
  %record.291 = getelementptr %pruv_t_Event, ptr %record.286, i64 %elemchk.record.289.i
  %record.292 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 0
  %record.293 = load i64, ptr %record.292
  %record.295 = icmp eq i64 %record.293, 1
  br i1 %record.295, label %record.294.active, label %record.294.done
record.294.active:
  %record.296 = getelementptr %pruv_v_EventKind__Text, ptr %record.292, i32 0, i32 1
  %record.297 = load ptr, ptr %record.296
  %record.298 = getelementptr i64, ptr %record.296, i64 1
  %record.299 = load i64, ptr %record.298
  call void @pruv_check_utf8(ptr %record.297, i64 %record.299)
  br label %record.294.done
record.294.done:
  %record.300 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 1
  %record.301 = load i8, ptr %record.300
  %record.302 = zext i8 %record.301 to i64
  %record.303 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 2
  %record.304 = load i8, ptr %record.303
  %record.305 = zext i8 %record.304 to i64
  %record.307 = icmp eq i64 %record.305, 1
  br i1 %record.307, label %record.306.active, label %record.306.done
record.306.active:
  %record.308 = getelementptr i8, ptr %record.303, i64 8
  br label %record.306.done
record.306.done:
  %record.309 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 3
  %record.310 = load ptr, ptr %record.309
  %record.311 = getelementptr i64, ptr %record.309, i64 1
  %record.312 = load i64, ptr %record.311
  call void @pruv_check_utf8(ptr %record.310, i64 %record.312)
  %record.313 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 4
  %record.314 = load ptr, ptr %record.313
  %record.315 = getelementptr i64, ptr %record.313, i64 1
  %record.316 = load i64, ptr %record.315
  %record.317 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 5
  %record.318 = load i8, ptr %record.317
  %record.319 = zext i8 %record.318 to i64
  %record.321 = icmp eq i64 %record.319, 1
  br i1 %record.321, label %record.320.active, label %record.320.done
record.320.active:
  %record.322 = getelementptr i8, ptr %record.317, i64 8
  %record.323 = getelementptr %pruv_t_Inner, ptr %record.322, i32 0, i32 0
  %record.324 = load ptr, ptr %record.323
  %record.325 = getelementptr i64, ptr %record.323, i64 1
  %record.326 = load i64, ptr %record.325
  br label %record.320.done
record.320.done:
  %record.327 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 6
  %record.328 = load i8, ptr %record.327
  %record.329 = zext i8 %record.328 to i64
  %record.331 = icmp eq i64 %record.329, 1
  br i1 %record.331, label %record.330.active, label %record.330.done
record.330.active:
  %record.332 = getelementptr i8, ptr %record.327, i64 8
  %record.333 = load ptr, ptr %record.332
  %record.334 = getelementptr i64, ptr %record.332, i64 1
  %record.335 = load i64, ptr %record.334
  call void @pruv_check_utf8(ptr %record.333, i64 %record.335)
  br label %record.330.done
record.330.done:
  %record.336 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 7
  %record.337 = load i8, ptr %record.336
  %record.338 = zext i8 %record.337 to i64
  %record.340 = icmp eq i64 %record.338, 1
  br i1 %record.340, label %record.339.active, label %record.339.done
record.339.active:
  %record.341 = getelementptr i8, ptr %record.336, i64 1
  br label %record.339.done
record.339.done:
  %record.342 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 8
  %record.343 = load ptr, ptr %record.342
  %record.344 = getelementptr i64, ptr %record.342, i64 1
  %record.345 = load i64, ptr %record.344
  %record.346 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 9
  %record.347 = load ptr, ptr %record.346
  %record.348 = getelementptr i64, ptr %record.346, i64 1
  %record.349 = load i64, ptr %record.348
  br label %elemchk.record.350.start
elemchk.record.350.start:
  br label %elemchk.record.350.loop
elemchk.record.350.loop:
  %elemchk.record.350.i = phi i64 [ 0, %elemchk.record.350.start ], [ %elemchk.record.350.next, %elemchk.record.350.latch ]
  %record.351 = icmp eq i64 %elemchk.record.350.i, %record.349
  br i1 %record.351, label %elemchk.record.350.done, label %elemchk.record.350.item
elemchk.record.350.item:
  %record.352 = getelementptr { ptr, i64, i64 }, ptr %record.347, i64 %elemchk.record.350.i
  %record.353 = load ptr, ptr %record.352
  %record.354 = getelementptr i64, ptr %record.352, i64 1
  %record.355 = load i64, ptr %record.354
  call void @pruv_check_utf8(ptr %record.353, i64 %record.355)
  br label %elemchk.record.350.latch
elemchk.record.350.latch:
  %elemchk.record.350.next = add i64 %elemchk.record.350.i, 1
  br label %elemchk.record.350.loop
elemchk.record.350.done:
  %record.356 = getelementptr %pruv_t_Event, ptr %record.291, i32 0, i32 10
  %record.357 = load ptr, ptr %record.356
  %record.358 = getelementptr i64, ptr %record.356, i64 1
  %record.359 = load i64, ptr %record.358
  br label %elemchk.record.360.start
elemchk.record.360.start:
  br label %elemchk.record.360.loop
elemchk.record.360.loop:
  %elemchk.record.360.i = phi i64 [ 0, %elemchk.record.360.start ], [ %elemchk.record.360.next, %elemchk.record.360.latch ]
  %record.361 = icmp eq i64 %elemchk.record.360.i, %record.359
  br i1 %record.361, label %elemchk.record.360.done, label %elemchk.record.360.item
elemchk.record.360.item:
  %record.362 = getelementptr %pruv_t_Inner, ptr %record.357, i64 %elemchk.record.360.i
  %record.363 = getelementptr %pruv_t_Inner, ptr %record.362, i32 0, i32 0
  %record.364 = load ptr, ptr %record.363
  %record.365 = getelementptr i64, ptr %record.363, i64 1
  %record.366 = load i64, ptr %record.365
  br label %elemchk.record.360.latch
elemchk.record.360.latch:
  %elemchk.record.360.next = add i64 %elemchk.record.360.i, 1
  br label %elemchk.record.360.loop
elemchk.record.360.done:
  br label %elemchk.record.289.latch
elemchk.record.289.latch:
  %elemchk.record.289.next = add i64 %elemchk.record.289.i, 1
  br label %elemchk.record.289.loop
elemchk.record.289.done:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  call void @pruv_region_push_v1(ptr %regions, ptr %out, i64 24, i64 1, i64 1)
  %record.367 = load ptr, ptr %a.v
  %record.368 = getelementptr i64, ptr %a.v, i64 1
  %record.369 = load i64, ptr %record.368
  %record.370 = getelementptr i64, ptr %a.v, i64 2
  %record.371 = load i64, ptr %record.370
  call void @pruv_region_push_v1(ptr %regions, ptr %record.367, i64 %record.371, i64 248, i64 0)
  br label %record.372.start
record.372.start:
  br label %record.372.loop
record.372.loop:
  %record.372.i = phi i64 [ 0, %record.372.start ], [ %record.372.next, %record.372.latch ]
  %record.373 = icmp eq i64 %record.372.i, %record.369
  br i1 %record.373, label %record.372.done, label %record.372.item
record.372.item:
  %record.374 = getelementptr %pruv_t_Event, ptr %record.367, i64 %record.372.i
  %record.375 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 0
  %record.376 = load i64, ptr %record.375
  %record.378 = icmp eq i64 %record.376, 1
  br i1 %record.378, label %record.377.active, label %record.377.done
record.377.active:
  %record.379 = getelementptr %pruv_v_EventKind__Text, ptr %record.375, i32 0, i32 1
  %record.380 = load ptr, ptr %record.379
  %record.381 = getelementptr i64, ptr %record.379, i64 1
  %record.382 = load i64, ptr %record.381
  %record.383 = getelementptr i64, ptr %record.379, i64 2
  %record.384 = load i64, ptr %record.383
  call void @pruv_region_push_v1(ptr %regions, ptr %record.380, i64 %record.384, i64 1, i64 0)
  br label %record.377.done
record.377.done:
  %record.385 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 1
  %record.386 = load i8, ptr %record.385
  %record.387 = zext i8 %record.386 to i64
  %record.388 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 2
  %record.389 = load i8, ptr %record.388
  %record.390 = zext i8 %record.389 to i64
  %record.392 = icmp eq i64 %record.390, 1
  br i1 %record.392, label %record.391.active, label %record.391.done
record.391.active:
  %record.393 = getelementptr i8, ptr %record.388, i64 8
  br label %record.391.done
record.391.done:
  %record.394 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 3
  %record.395 = load ptr, ptr %record.394
  %record.396 = getelementptr i64, ptr %record.394, i64 1
  %record.397 = load i64, ptr %record.396
  %record.398 = getelementptr i64, ptr %record.394, i64 2
  %record.399 = load i64, ptr %record.398
  call void @pruv_region_push_v1(ptr %regions, ptr %record.395, i64 %record.399, i64 1, i64 0)
  %record.400 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 4
  %record.401 = load ptr, ptr %record.400
  %record.402 = getelementptr i64, ptr %record.400, i64 1
  %record.403 = load i64, ptr %record.402
  %record.404 = getelementptr i64, ptr %record.400, i64 2
  %record.405 = load i64, ptr %record.404
  call void @pruv_region_push_v1(ptr %regions, ptr %record.401, i64 %record.405, i64 8, i64 0)
  %record.406 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 5
  %record.407 = load i8, ptr %record.406
  %record.408 = zext i8 %record.407 to i64
  %record.410 = icmp eq i64 %record.408, 1
  br i1 %record.410, label %record.409.active, label %record.409.done
record.409.active:
  %record.411 = getelementptr i8, ptr %record.406, i64 8
  %record.412 = getelementptr %pruv_t_Inner, ptr %record.411, i32 0, i32 0
  %record.413 = load ptr, ptr %record.412
  %record.414 = getelementptr i64, ptr %record.412, i64 1
  %record.415 = load i64, ptr %record.414
  %record.416 = getelementptr i64, ptr %record.412, i64 2
  %record.417 = load i64, ptr %record.416
  call void @pruv_region_push_v1(ptr %regions, ptr %record.413, i64 %record.417, i64 8, i64 0)
  br label %record.409.done
record.409.done:
  %record.418 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 6
  %record.419 = load i8, ptr %record.418
  %record.420 = zext i8 %record.419 to i64
  %record.422 = icmp eq i64 %record.420, 1
  br i1 %record.422, label %record.421.active, label %record.421.done
record.421.active:
  %record.423 = getelementptr i8, ptr %record.418, i64 8
  %record.424 = load ptr, ptr %record.423
  %record.425 = getelementptr i64, ptr %record.423, i64 1
  %record.426 = load i64, ptr %record.425
  %record.427 = getelementptr i64, ptr %record.423, i64 2
  %record.428 = load i64, ptr %record.427
  call void @pruv_region_push_v1(ptr %regions, ptr %record.424, i64 %record.428, i64 1, i64 0)
  br label %record.421.done
record.421.done:
  %record.429 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 7
  %record.430 = load i8, ptr %record.429
  %record.431 = zext i8 %record.430 to i64
  %record.433 = icmp eq i64 %record.431, 1
  br i1 %record.433, label %record.432.active, label %record.432.done
record.432.active:
  %record.434 = getelementptr i8, ptr %record.429, i64 1
  br label %record.432.done
record.432.done:
  %record.435 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 8
  %record.436 = load ptr, ptr %record.435
  %record.437 = getelementptr i64, ptr %record.435, i64 1
  %record.438 = load i64, ptr %record.437
  %record.439 = getelementptr i64, ptr %record.435, i64 2
  %record.440 = load i64, ptr %record.439
  call void @pruv_region_push_v1(ptr %regions, ptr %record.436, i64 %record.440, i64 1, i64 0)
  %record.441 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 9
  %record.442 = load ptr, ptr %record.441
  %record.443 = getelementptr i64, ptr %record.441, i64 1
  %record.444 = load i64, ptr %record.443
  %record.445 = getelementptr i64, ptr %record.441, i64 2
  %record.446 = load i64, ptr %record.445
  call void @pruv_region_push_v1(ptr %regions, ptr %record.442, i64 %record.446, i64 24, i64 0)
  br label %record.447.start
record.447.start:
  br label %record.447.loop
record.447.loop:
  %record.447.i = phi i64 [ 0, %record.447.start ], [ %record.447.next, %record.447.latch ]
  %record.448 = icmp eq i64 %record.447.i, %record.444
  br i1 %record.448, label %record.447.done, label %record.447.item
record.447.item:
  %record.449 = getelementptr { ptr, i64, i64 }, ptr %record.442, i64 %record.447.i
  %record.450 = load ptr, ptr %record.449
  %record.451 = getelementptr i64, ptr %record.449, i64 1
  %record.452 = load i64, ptr %record.451
  %record.453 = getelementptr i64, ptr %record.449, i64 2
  %record.454 = load i64, ptr %record.453
  call void @pruv_region_push_v1(ptr %regions, ptr %record.450, i64 %record.454, i64 1, i64 0)
  br label %record.447.latch
record.447.latch:
  %record.447.next = add i64 %record.447.i, 1
  br label %record.447.loop
record.447.done:
  %record.455 = getelementptr %pruv_t_Event, ptr %record.374, i32 0, i32 10
  %record.456 = load ptr, ptr %record.455
  %record.457 = getelementptr i64, ptr %record.455, i64 1
  %record.458 = load i64, ptr %record.457
  %record.459 = getelementptr i64, ptr %record.455, i64 2
  %record.460 = load i64, ptr %record.459
  call void @pruv_region_push_v1(ptr %regions, ptr %record.456, i64 %record.460, i64 24, i64 0)
  br label %record.461.start
record.461.start:
  br label %record.461.loop
record.461.loop:
  %record.461.i = phi i64 [ 0, %record.461.start ], [ %record.461.next, %record.461.latch ]
  %record.462 = icmp eq i64 %record.461.i, %record.458
  br i1 %record.462, label %record.461.done, label %record.461.item
record.461.item:
  %record.463 = getelementptr %pruv_t_Inner, ptr %record.456, i64 %record.461.i
  %record.464 = getelementptr %pruv_t_Inner, ptr %record.463, i32 0, i32 0
  %record.465 = load ptr, ptr %record.464
  %record.466 = getelementptr i64, ptr %record.464, i64 1
  %record.467 = load i64, ptr %record.466
  %record.468 = getelementptr i64, ptr %record.464, i64 2
  %record.469 = load i64, ptr %record.468
  call void @pruv_region_push_v1(ptr %regions, ptr %record.465, i64 %record.469, i64 8, i64 0)
  br label %record.461.latch
record.461.latch:
  %record.461.next = add i64 %record.461.i, 1
  br label %record.461.loop
record.461.done:
  br label %record.372.latch
record.372.latch:
  %record.372.next = add i64 %record.372.i, 1
  br label %record.372.loop
record.372.done:
  %record.470 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.471 = icmp eq i32 %record.470, 0
  br i1 %record.471, label %record.472.ok, label %record.472.bad
record.472.bad:
  call void @pruv_panic_requires(ptr @.str.6, ptr @.str.2)
  unreachable
record.472.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.v = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.v, ptr %a.v, i64 248, ptr @pruv_vdrop__Event)
  %result.buf = alloca { ptr, i64, i64 }
  %take.slot.v = alloca { ptr, i64, i64 }
  %take.value.v = load { ptr, i64, i64 }, ptr %a.v
  store { ptr, i64, i64 } %take.value.v, ptr %take.slot.v
  call void @rows__pruv_body(ptr %result.buf, ptr %take.slot.v)
  %result.value = load { ptr, i64, i64 }, ptr %result.buf
  store { ptr, i64, i64 } %result.value, ptr %out
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define void @pruv_abi_rows__typed(ptr %a.v, ptr %out) alwaysinline {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 248, i64 8)
  %record.1 = load ptr, ptr %a.v
  %record.2 = getelementptr i64, ptr %a.v, i64 1
  %record.3 = load i64, ptr %record.2
  %record.4 = load ptr, ptr %a.v
  %record.5 = getelementptr i64, ptr %a.v, i64 1
  %record.6 = load i64, ptr %record.5
  call void @pruv_owned_check_v1(ptr %a.v, i64 248, i64 8)
  %record.205 = load ptr, ptr %a.v
  %record.206 = getelementptr i64, ptr %a.v, i64 1
  %record.207 = load i64, ptr %record.206
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.v = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.v, ptr %a.v, i64 248, ptr @pruv_vdrop__Event)
  %result.buf = alloca { ptr, i64, i64 }
  call void @rows__pruv_body(ptr %result.buf, ptr %a.v)
  %result.value = load { ptr, i64, i64 }, ptr %result.buf
  store { ptr, i64, i64 } %result.value, ptr %out
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define internal i64 @overlap__pruv_body(ptr noundef noalias nocapture %p.b.a, i64 noundef %p.b.n, ptr noundef noalias nocapture readonly nonnull dereferenceable(214) %p.e) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Event, ptr %p.e
  %t2 = getelementptr inbounds %pruv_t_Event, ptr %p.e, i32 0, i32 4
  %t3 = load { ptr, i64, i64 }, ptr %t2
  %t4 = extractvalue { ptr, i64, i64 } %t3, 1
  ret i64 %t4
}

define i64 @pruv_abi_overlap(ptr %a.b.a, i64 %a.b.n, ptr %a.e) {
entry:
  %ln.p0 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok
len.bad.0:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.10)
  unreachable
len.ok:
  %record.1 = icmp ne ptr %a.e, null
  %record.2 = ptrtoint ptr %a.e to i64
  %record.3 = and i64 %record.2, 7
  %record.4 = icmp eq i64 %record.3, 0
  %record.5 = and i1 %record.1, %record.4
  br i1 %record.5, label %record.6.ok, label %record.6.bad
record.6.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.0)
  unreachable
record.6.ok:
  %record.7 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.8 = load i64, ptr %record.7
  %record.9 = icmp ult i64 %record.8, 2
  br i1 %record.9, label %record.10.ok, label %record.10.bad
record.10.bad:
  call void @pruv_panic_repr(i64 %record.8, ptr @.str.0)
  unreachable
record.10.ok:
  %record.12 = icmp eq i64 %record.8, 1
  br i1 %record.12, label %record.11.active, label %record.11.done
record.11.active:
  %record.13 = getelementptr %pruv_v_EventKind__Text, ptr %record.7, i32 0, i32 1
  br label %record.11.done
record.11.done:
  %record.14 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.15 = load i8, ptr %record.14
  %record.16 = zext i8 %record.15 to i64
  %record.17 = icmp ult i64 %record.16, 2
  br i1 %record.17, label %record.18.ok, label %record.18.bad
record.18.bad:
  call void @pruv_panic_repr(i64 %record.16, ptr @.str.0)
  unreachable
record.18.ok:
  %record.19 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.20 = load i8, ptr %record.19
  %record.21 = zext i8 %record.20 to i64
  %record.22 = icmp ult i64 %record.21, 2
  br i1 %record.22, label %record.23.ok, label %record.23.bad
record.23.bad:
  call void @pruv_panic_repr(i64 %record.21, ptr @.str.0)
  unreachable
record.23.ok:
  %record.25 = icmp eq i64 %record.21, 1
  br i1 %record.25, label %record.24.active, label %record.24.done
record.24.active:
  %record.26 = getelementptr i8, ptr %record.19, i64 8
  br label %record.24.done
record.24.done:
  %record.27 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.28 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.29 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.30 = load i8, ptr %record.29
  %record.31 = zext i8 %record.30 to i64
  %record.32 = icmp ult i64 %record.31, 2
  br i1 %record.32, label %record.33.ok, label %record.33.bad
record.33.bad:
  call void @pruv_panic_repr(i64 %record.31, ptr @.str.0)
  unreachable
record.33.ok:
  %record.35 = icmp eq i64 %record.31, 1
  br i1 %record.35, label %record.34.active, label %record.34.done
record.34.active:
  %record.36 = getelementptr i8, ptr %record.29, i64 8
  %record.37 = getelementptr %pruv_t_Inner, ptr %record.36, i32 0, i32 0
  br label %record.34.done
record.34.done:
  %record.38 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.39 = load i8, ptr %record.38
  %record.40 = zext i8 %record.39 to i64
  %record.41 = icmp ult i64 %record.40, 2
  br i1 %record.41, label %record.42.ok, label %record.42.bad
record.42.bad:
  call void @pruv_panic_repr(i64 %record.40, ptr @.str.0)
  unreachable
record.42.ok:
  %record.44 = icmp eq i64 %record.40, 1
  br i1 %record.44, label %record.43.active, label %record.43.done
record.43.active:
  %record.45 = getelementptr i8, ptr %record.38, i64 8
  br label %record.43.done
record.43.done:
  %record.46 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.47 = load i8, ptr %record.46
  %record.48 = zext i8 %record.47 to i64
  %record.49 = icmp ult i64 %record.48, 2
  br i1 %record.49, label %record.50.ok, label %record.50.bad
record.50.bad:
  call void @pruv_panic_repr(i64 %record.48, ptr @.str.0)
  unreachable
record.50.ok:
  %record.52 = icmp eq i64 %record.48, 1
  br i1 %record.52, label %record.51.active, label %record.51.done
record.51.active:
  %record.53 = getelementptr i8, ptr %record.46, i64 1
  br label %record.51.done
record.51.done:
  %record.54 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.55 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.56 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.57 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.58 = load i64, ptr %record.57
  %record.60 = icmp eq i64 %record.58, 1
  br i1 %record.60, label %record.59.active, label %record.59.done
record.59.active:
  %record.61 = getelementptr %pruv_v_EventKind__Text, ptr %record.57, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.61, i64 1, i64 1)
  %record.62 = load ptr, ptr %record.61
  %record.63 = getelementptr i64, ptr %record.61, i64 1
  %record.64 = load i64, ptr %record.63
  br label %record.59.done
record.59.done:
  %record.65 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.66 = load i8, ptr %record.65
  %record.67 = zext i8 %record.66 to i64
  %record.68 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.69 = load i8, ptr %record.68
  %record.70 = zext i8 %record.69 to i64
  %record.72 = icmp eq i64 %record.70, 1
  br i1 %record.72, label %record.71.active, label %record.71.done
record.71.active:
  %record.73 = getelementptr i8, ptr %record.68, i64 8
  br label %record.71.done
record.71.done:
  %record.74 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.74, i64 1, i64 1)
  %record.75 = load ptr, ptr %record.74
  %record.76 = getelementptr i64, ptr %record.74, i64 1
  %record.77 = load i64, ptr %record.76
  %record.78 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.78, i64 8, i64 8)
  %record.79 = load ptr, ptr %record.78
  %record.80 = getelementptr i64, ptr %record.78, i64 1
  %record.81 = load i64, ptr %record.80
  %record.82 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.83 = load i8, ptr %record.82
  %record.84 = zext i8 %record.83 to i64
  %record.86 = icmp eq i64 %record.84, 1
  br i1 %record.86, label %record.85.active, label %record.85.done
record.85.active:
  %record.87 = getelementptr i8, ptr %record.82, i64 8
  %record.88 = getelementptr %pruv_t_Inner, ptr %record.87, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.88, i64 8, i64 8)
  %record.89 = load ptr, ptr %record.88
  %record.90 = getelementptr i64, ptr %record.88, i64 1
  %record.91 = load i64, ptr %record.90
  br label %record.85.done
record.85.done:
  %record.92 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.93 = load i8, ptr %record.92
  %record.94 = zext i8 %record.93 to i64
  %record.96 = icmp eq i64 %record.94, 1
  br i1 %record.96, label %record.95.active, label %record.95.done
record.95.active:
  %record.97 = getelementptr i8, ptr %record.92, i64 8
  call void @pruv_owned_check_v1(ptr %record.97, i64 1, i64 1)
  %record.98 = load ptr, ptr %record.97
  %record.99 = getelementptr i64, ptr %record.97, i64 1
  %record.100 = load i64, ptr %record.99
  br label %record.95.done
record.95.done:
  %record.101 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.102 = load i8, ptr %record.101
  %record.103 = zext i8 %record.102 to i64
  %record.105 = icmp eq i64 %record.103, 1
  br i1 %record.105, label %record.104.active, label %record.104.done
record.104.active:
  %record.106 = getelementptr i8, ptr %record.101, i64 1
  br label %record.104.done
record.104.done:
  %record.107 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.107, i64 1, i64 1)
  %record.108 = load ptr, ptr %record.107
  %record.109 = getelementptr i64, ptr %record.107, i64 1
  %record.110 = load i64, ptr %record.109
  %record.111 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.111, i64 24, i64 8)
  %record.112 = load ptr, ptr %record.111
  %record.113 = getelementptr i64, ptr %record.111, i64 1
  %record.114 = load i64, ptr %record.113
  %record.115 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.115, i64 24, i64 8)
  %record.116 = load ptr, ptr %record.115
  %record.117 = getelementptr i64, ptr %record.115, i64 1
  %record.118 = load i64, ptr %record.117
  %record.119 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.120 = load i64, ptr %record.119
  %record.122 = icmp eq i64 %record.120, 1
  br i1 %record.122, label %record.121.active, label %record.121.done
record.121.active:
  %record.123 = getelementptr %pruv_v_EventKind__Text, ptr %record.119, i32 0, i32 1
  %record.124 = load ptr, ptr %record.123
  %record.125 = getelementptr i64, ptr %record.123, i64 1
  %record.126 = load i64, ptr %record.125
  br label %record.121.done
record.121.done:
  %record.127 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.128 = load i8, ptr %record.127
  %record.129 = zext i8 %record.128 to i64
  %record.130 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.131 = load i8, ptr %record.130
  %record.132 = zext i8 %record.131 to i64
  %record.134 = icmp eq i64 %record.132, 1
  br i1 %record.134, label %record.133.active, label %record.133.done
record.133.active:
  %record.135 = getelementptr i8, ptr %record.130, i64 8
  br label %record.133.done
record.133.done:
  %record.136 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.137 = load ptr, ptr %record.136
  %record.138 = getelementptr i64, ptr %record.136, i64 1
  %record.139 = load i64, ptr %record.138
  %record.140 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.141 = load ptr, ptr %record.140
  %record.142 = getelementptr i64, ptr %record.140, i64 1
  %record.143 = load i64, ptr %record.142
  %record.144 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.145 = load i8, ptr %record.144
  %record.146 = zext i8 %record.145 to i64
  %record.148 = icmp eq i64 %record.146, 1
  br i1 %record.148, label %record.147.active, label %record.147.done
record.147.active:
  %record.149 = getelementptr i8, ptr %record.144, i64 8
  %record.150 = getelementptr %pruv_t_Inner, ptr %record.149, i32 0, i32 0
  %record.151 = load ptr, ptr %record.150
  %record.152 = getelementptr i64, ptr %record.150, i64 1
  %record.153 = load i64, ptr %record.152
  br label %record.147.done
record.147.done:
  %record.154 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.155 = load i8, ptr %record.154
  %record.156 = zext i8 %record.155 to i64
  %record.158 = icmp eq i64 %record.156, 1
  br i1 %record.158, label %record.157.active, label %record.157.done
record.157.active:
  %record.159 = getelementptr i8, ptr %record.154, i64 8
  %record.160 = load ptr, ptr %record.159
  %record.161 = getelementptr i64, ptr %record.159, i64 1
  %record.162 = load i64, ptr %record.161
  br label %record.157.done
record.157.done:
  %record.163 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.164 = load i8, ptr %record.163
  %record.165 = zext i8 %record.164 to i64
  %record.167 = icmp eq i64 %record.165, 1
  br i1 %record.167, label %record.166.active, label %record.166.done
record.166.active:
  %record.168 = getelementptr i8, ptr %record.163, i64 1
  br label %record.166.done
record.166.done:
  %record.169 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.170 = load ptr, ptr %record.169
  %record.171 = getelementptr i64, ptr %record.169, i64 1
  %record.172 = load i64, ptr %record.171
  %record.173 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.174 = load ptr, ptr %record.173
  %record.175 = getelementptr i64, ptr %record.173, i64 1
  %record.176 = load i64, ptr %record.175
  br label %elemchk.record.177.start
elemchk.record.177.start:
  br label %elemchk.record.177.loop
elemchk.record.177.loop:
  %elemchk.record.177.i = phi i64 [ 0, %elemchk.record.177.start ], [ %elemchk.record.177.next, %elemchk.record.177.latch ]
  %record.178 = icmp eq i64 %elemchk.record.177.i, %record.176
  br i1 %record.178, label %elemchk.record.177.done, label %elemchk.record.177.item
elemchk.record.177.item:
  %record.179 = getelementptr { ptr, i64, i64 }, ptr %record.174, i64 %elemchk.record.177.i
  call void @pruv_owned_check_v1(ptr %record.179, i64 1, i64 1)
  %record.180 = load ptr, ptr %record.179
  %record.181 = getelementptr i64, ptr %record.179, i64 1
  %record.182 = load i64, ptr %record.181
  %record.183 = load ptr, ptr %record.179
  %record.184 = getelementptr i64, ptr %record.179, i64 1
  %record.185 = load i64, ptr %record.184
  br label %elemchk.record.177.latch
elemchk.record.177.latch:
  %elemchk.record.177.next = add i64 %elemchk.record.177.i, 1
  br label %elemchk.record.177.loop
elemchk.record.177.done:
  %record.186 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.187 = load ptr, ptr %record.186
  %record.188 = getelementptr i64, ptr %record.186, i64 1
  %record.189 = load i64, ptr %record.188
  br label %elemchk.record.190.start
elemchk.record.190.start:
  br label %elemchk.record.190.loop
elemchk.record.190.loop:
  %elemchk.record.190.i = phi i64 [ 0, %elemchk.record.190.start ], [ %elemchk.record.190.next, %elemchk.record.190.latch ]
  %record.191 = icmp eq i64 %elemchk.record.190.i, %record.189
  br i1 %record.191, label %elemchk.record.190.done, label %elemchk.record.190.item
elemchk.record.190.item:
  %record.192 = getelementptr %pruv_t_Inner, ptr %record.187, i64 %elemchk.record.190.i
  %record.193 = getelementptr %pruv_t_Inner, ptr %record.192, i32 0, i32 0
  %record.194 = getelementptr %pruv_t_Inner, ptr %record.192, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.194, i64 8, i64 8)
  %record.195 = load ptr, ptr %record.194
  %record.196 = getelementptr i64, ptr %record.194, i64 1
  %record.197 = load i64, ptr %record.196
  %record.198 = getelementptr %pruv_t_Inner, ptr %record.192, i32 0, i32 0
  %record.199 = load ptr, ptr %record.198
  %record.200 = getelementptr i64, ptr %record.198, i64 1
  %record.201 = load i64, ptr %record.200
  br label %elemchk.record.190.latch
elemchk.record.190.latch:
  %elemchk.record.190.next = add i64 %elemchk.record.190.i, 1
  br label %elemchk.record.190.loop
elemchk.record.190.done:
  %record.202 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.203 = load i64, ptr %record.202
  %record.205 = icmp eq i64 %record.203, 1
  br i1 %record.205, label %record.204.active, label %record.204.done
record.204.active:
  %record.206 = getelementptr %pruv_v_EventKind__Text, ptr %record.202, i32 0, i32 1
  %record.207 = load ptr, ptr %record.206
  %record.208 = getelementptr i64, ptr %record.206, i64 1
  %record.209 = load i64, ptr %record.208
  br label %record.204.done
record.204.done:
  %record.210 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.211 = load i8, ptr %record.210
  %record.212 = zext i8 %record.211 to i64
  %record.213 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.214 = load i8, ptr %record.213
  %record.215 = zext i8 %record.214 to i64
  %record.217 = icmp eq i64 %record.215, 1
  br i1 %record.217, label %record.216.active, label %record.216.done
record.216.active:
  %record.218 = getelementptr i8, ptr %record.213, i64 8
  br label %record.216.done
record.216.done:
  %record.219 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.220 = load ptr, ptr %record.219
  %record.221 = getelementptr i64, ptr %record.219, i64 1
  %record.222 = load i64, ptr %record.221
  %record.223 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.224 = load ptr, ptr %record.223
  %record.225 = getelementptr i64, ptr %record.223, i64 1
  %record.226 = load i64, ptr %record.225
  %record.227 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.228 = load i8, ptr %record.227
  %record.229 = zext i8 %record.228 to i64
  %record.231 = icmp eq i64 %record.229, 1
  br i1 %record.231, label %record.230.active, label %record.230.done
record.230.active:
  %record.232 = getelementptr i8, ptr %record.227, i64 8
  %record.233 = getelementptr %pruv_t_Inner, ptr %record.232, i32 0, i32 0
  %record.234 = load ptr, ptr %record.233
  %record.235 = getelementptr i64, ptr %record.233, i64 1
  %record.236 = load i64, ptr %record.235
  br label %record.230.done
record.230.done:
  %record.237 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.238 = load i8, ptr %record.237
  %record.239 = zext i8 %record.238 to i64
  %record.241 = icmp eq i64 %record.239, 1
  br i1 %record.241, label %record.240.active, label %record.240.done
record.240.active:
  %record.242 = getelementptr i8, ptr %record.237, i64 8
  %record.243 = load ptr, ptr %record.242
  %record.244 = getelementptr i64, ptr %record.242, i64 1
  %record.245 = load i64, ptr %record.244
  br label %record.240.done
record.240.done:
  %record.246 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.247 = load i8, ptr %record.246
  %record.248 = zext i8 %record.247 to i64
  %record.250 = icmp eq i64 %record.248, 1
  br i1 %record.250, label %record.249.active, label %record.249.done
record.249.active:
  %record.251 = getelementptr i8, ptr %record.246, i64 1
  call void @pruv_check_bool(ptr %record.251, i64 1)
  br label %record.249.done
record.249.done:
  %record.252 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.253 = load ptr, ptr %record.252
  %record.254 = getelementptr i64, ptr %record.252, i64 1
  %record.255 = load i64, ptr %record.254
  call void @pruv_check_bool(ptr %record.253, i64 %record.255)
  %record.256 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.257 = load ptr, ptr %record.256
  %record.258 = getelementptr i64, ptr %record.256, i64 1
  %record.259 = load i64, ptr %record.258
  br label %elemchk.record.260.start
elemchk.record.260.start:
  br label %elemchk.record.260.loop
elemchk.record.260.loop:
  %elemchk.record.260.i = phi i64 [ 0, %elemchk.record.260.start ], [ %elemchk.record.260.next, %elemchk.record.260.latch ]
  %record.261 = icmp eq i64 %elemchk.record.260.i, %record.259
  br i1 %record.261, label %elemchk.record.260.done, label %elemchk.record.260.item
elemchk.record.260.item:
  %record.262 = getelementptr { ptr, i64, i64 }, ptr %record.257, i64 %elemchk.record.260.i
  %record.263 = load ptr, ptr %record.262
  %record.264 = getelementptr i64, ptr %record.262, i64 1
  %record.265 = load i64, ptr %record.264
  br label %elemchk.record.260.latch
elemchk.record.260.latch:
  %elemchk.record.260.next = add i64 %elemchk.record.260.i, 1
  br label %elemchk.record.260.loop
elemchk.record.260.done:
  %record.266 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.267 = load ptr, ptr %record.266
  %record.268 = getelementptr i64, ptr %record.266, i64 1
  %record.269 = load i64, ptr %record.268
  br label %elemchk.record.270.start
elemchk.record.270.start:
  br label %elemchk.record.270.loop
elemchk.record.270.loop:
  %elemchk.record.270.i = phi i64 [ 0, %elemchk.record.270.start ], [ %elemchk.record.270.next, %elemchk.record.270.latch ]
  %record.271 = icmp eq i64 %elemchk.record.270.i, %record.269
  br i1 %record.271, label %elemchk.record.270.done, label %elemchk.record.270.item
elemchk.record.270.item:
  %record.272 = getelementptr %pruv_t_Inner, ptr %record.267, i64 %elemchk.record.270.i
  %record.273 = getelementptr %pruv_t_Inner, ptr %record.272, i32 0, i32 0
  %record.274 = load ptr, ptr %record.273
  %record.275 = getelementptr i64, ptr %record.273, i64 1
  %record.276 = load i64, ptr %record.275
  br label %elemchk.record.270.latch
elemchk.record.270.latch:
  %elemchk.record.270.next = add i64 %elemchk.record.270.i, 1
  br label %elemchk.record.270.loop
elemchk.record.270.done:
  %record.277 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.278 = load i64, ptr %record.277
  %record.280 = icmp eq i64 %record.278, 1
  br i1 %record.280, label %record.279.active, label %record.279.done
record.279.active:
  %record.281 = getelementptr %pruv_v_EventKind__Text, ptr %record.277, i32 0, i32 1
  %record.282 = load ptr, ptr %record.281
  %record.283 = getelementptr i64, ptr %record.281, i64 1
  %record.284 = load i64, ptr %record.283
  call void @pruv_check_utf8(ptr %record.282, i64 %record.284)
  br label %record.279.done
record.279.done:
  %record.285 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.286 = load i8, ptr %record.285
  %record.287 = zext i8 %record.286 to i64
  %record.288 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.289 = load i8, ptr %record.288
  %record.290 = zext i8 %record.289 to i64
  %record.292 = icmp eq i64 %record.290, 1
  br i1 %record.292, label %record.291.active, label %record.291.done
record.291.active:
  %record.293 = getelementptr i8, ptr %record.288, i64 8
  br label %record.291.done
record.291.done:
  %record.294 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.295 = load ptr, ptr %record.294
  %record.296 = getelementptr i64, ptr %record.294, i64 1
  %record.297 = load i64, ptr %record.296
  call void @pruv_check_utf8(ptr %record.295, i64 %record.297)
  %record.298 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.299 = load ptr, ptr %record.298
  %record.300 = getelementptr i64, ptr %record.298, i64 1
  %record.301 = load i64, ptr %record.300
  %record.302 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.303 = load i8, ptr %record.302
  %record.304 = zext i8 %record.303 to i64
  %record.306 = icmp eq i64 %record.304, 1
  br i1 %record.306, label %record.305.active, label %record.305.done
record.305.active:
  %record.307 = getelementptr i8, ptr %record.302, i64 8
  %record.308 = getelementptr %pruv_t_Inner, ptr %record.307, i32 0, i32 0
  %record.309 = load ptr, ptr %record.308
  %record.310 = getelementptr i64, ptr %record.308, i64 1
  %record.311 = load i64, ptr %record.310
  br label %record.305.done
record.305.done:
  %record.312 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.313 = load i8, ptr %record.312
  %record.314 = zext i8 %record.313 to i64
  %record.316 = icmp eq i64 %record.314, 1
  br i1 %record.316, label %record.315.active, label %record.315.done
record.315.active:
  %record.317 = getelementptr i8, ptr %record.312, i64 8
  %record.318 = load ptr, ptr %record.317
  %record.319 = getelementptr i64, ptr %record.317, i64 1
  %record.320 = load i64, ptr %record.319
  call void @pruv_check_utf8(ptr %record.318, i64 %record.320)
  br label %record.315.done
record.315.done:
  %record.321 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.322 = load i8, ptr %record.321
  %record.323 = zext i8 %record.322 to i64
  %record.325 = icmp eq i64 %record.323, 1
  br i1 %record.325, label %record.324.active, label %record.324.done
record.324.active:
  %record.326 = getelementptr i8, ptr %record.321, i64 1
  br label %record.324.done
record.324.done:
  %record.327 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.328 = load ptr, ptr %record.327
  %record.329 = getelementptr i64, ptr %record.327, i64 1
  %record.330 = load i64, ptr %record.329
  %record.331 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.332 = load ptr, ptr %record.331
  %record.333 = getelementptr i64, ptr %record.331, i64 1
  %record.334 = load i64, ptr %record.333
  br label %elemchk.record.335.start
elemchk.record.335.start:
  br label %elemchk.record.335.loop
elemchk.record.335.loop:
  %elemchk.record.335.i = phi i64 [ 0, %elemchk.record.335.start ], [ %elemchk.record.335.next, %elemchk.record.335.latch ]
  %record.336 = icmp eq i64 %elemchk.record.335.i, %record.334
  br i1 %record.336, label %elemchk.record.335.done, label %elemchk.record.335.item
elemchk.record.335.item:
  %record.337 = getelementptr { ptr, i64, i64 }, ptr %record.332, i64 %elemchk.record.335.i
  %record.338 = load ptr, ptr %record.337
  %record.339 = getelementptr i64, ptr %record.337, i64 1
  %record.340 = load i64, ptr %record.339
  call void @pruv_check_utf8(ptr %record.338, i64 %record.340)
  br label %elemchk.record.335.latch
elemchk.record.335.latch:
  %elemchk.record.335.next = add i64 %elemchk.record.335.i, 1
  br label %elemchk.record.335.loop
elemchk.record.335.done:
  %record.341 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.342 = load ptr, ptr %record.341
  %record.343 = getelementptr i64, ptr %record.341, i64 1
  %record.344 = load i64, ptr %record.343
  br label %elemchk.record.345.start
elemchk.record.345.start:
  br label %elemchk.record.345.loop
elemchk.record.345.loop:
  %elemchk.record.345.i = phi i64 [ 0, %elemchk.record.345.start ], [ %elemchk.record.345.next, %elemchk.record.345.latch ]
  %record.346 = icmp eq i64 %elemchk.record.345.i, %record.344
  br i1 %record.346, label %elemchk.record.345.done, label %elemchk.record.345.item
elemchk.record.345.item:
  %record.347 = getelementptr %pruv_t_Inner, ptr %record.342, i64 %elemchk.record.345.i
  %record.348 = getelementptr %pruv_t_Inner, ptr %record.347, i32 0, i32 0
  %record.349 = load ptr, ptr %record.348
  %record.350 = getelementptr i64, ptr %record.348, i64 1
  %record.351 = load i64, ptr %record.350
  br label %elemchk.record.345.latch
elemchk.record.345.latch:
  %elemchk.record.345.next = add i64 %elemchk.record.345.i, 1
  br label %elemchk.record.345.loop
elemchk.record.345.done:
  %ov.0 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %a.e, i64 248, i64 1)
  br i1 %ov.0, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.8, ptr @.str.9)
  unreachable
ovl.ok:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  call void @pruv_region_push_v1(ptr %regions, ptr %a.b.a, i64 %a.b.n, i64 1, i64 1)
  %record.352 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.353 = load i64, ptr %record.352
  %record.355 = icmp eq i64 %record.353, 1
  br i1 %record.355, label %record.354.active, label %record.354.done
record.354.active:
  %record.356 = getelementptr %pruv_v_EventKind__Text, ptr %record.352, i32 0, i32 1
  %record.357 = load ptr, ptr %record.356
  %record.358 = getelementptr i64, ptr %record.356, i64 1
  %record.359 = load i64, ptr %record.358
  %record.360 = getelementptr i64, ptr %record.356, i64 2
  %record.361 = load i64, ptr %record.360
  call void @pruv_region_push_v1(ptr %regions, ptr %record.357, i64 %record.361, i64 1, i64 0)
  br label %record.354.done
record.354.done:
  %record.362 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.363 = load i8, ptr %record.362
  %record.364 = zext i8 %record.363 to i64
  %record.365 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.366 = load i8, ptr %record.365
  %record.367 = zext i8 %record.366 to i64
  %record.369 = icmp eq i64 %record.367, 1
  br i1 %record.369, label %record.368.active, label %record.368.done
record.368.active:
  %record.370 = getelementptr i8, ptr %record.365, i64 8
  br label %record.368.done
record.368.done:
  %record.371 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.372 = load ptr, ptr %record.371
  %record.373 = getelementptr i64, ptr %record.371, i64 1
  %record.374 = load i64, ptr %record.373
  %record.375 = getelementptr i64, ptr %record.371, i64 2
  %record.376 = load i64, ptr %record.375
  call void @pruv_region_push_v1(ptr %regions, ptr %record.372, i64 %record.376, i64 1, i64 0)
  %record.377 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.378 = load ptr, ptr %record.377
  %record.379 = getelementptr i64, ptr %record.377, i64 1
  %record.380 = load i64, ptr %record.379
  %record.381 = getelementptr i64, ptr %record.377, i64 2
  %record.382 = load i64, ptr %record.381
  call void @pruv_region_push_v1(ptr %regions, ptr %record.378, i64 %record.382, i64 8, i64 0)
  %record.383 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.384 = load i8, ptr %record.383
  %record.385 = zext i8 %record.384 to i64
  %record.387 = icmp eq i64 %record.385, 1
  br i1 %record.387, label %record.386.active, label %record.386.done
record.386.active:
  %record.388 = getelementptr i8, ptr %record.383, i64 8
  %record.389 = getelementptr %pruv_t_Inner, ptr %record.388, i32 0, i32 0
  %record.390 = load ptr, ptr %record.389
  %record.391 = getelementptr i64, ptr %record.389, i64 1
  %record.392 = load i64, ptr %record.391
  %record.393 = getelementptr i64, ptr %record.389, i64 2
  %record.394 = load i64, ptr %record.393
  call void @pruv_region_push_v1(ptr %regions, ptr %record.390, i64 %record.394, i64 8, i64 0)
  br label %record.386.done
record.386.done:
  %record.395 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.396 = load i8, ptr %record.395
  %record.397 = zext i8 %record.396 to i64
  %record.399 = icmp eq i64 %record.397, 1
  br i1 %record.399, label %record.398.active, label %record.398.done
record.398.active:
  %record.400 = getelementptr i8, ptr %record.395, i64 8
  %record.401 = load ptr, ptr %record.400
  %record.402 = getelementptr i64, ptr %record.400, i64 1
  %record.403 = load i64, ptr %record.402
  %record.404 = getelementptr i64, ptr %record.400, i64 2
  %record.405 = load i64, ptr %record.404
  call void @pruv_region_push_v1(ptr %regions, ptr %record.401, i64 %record.405, i64 1, i64 0)
  br label %record.398.done
record.398.done:
  %record.406 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.407 = load i8, ptr %record.406
  %record.408 = zext i8 %record.407 to i64
  %record.410 = icmp eq i64 %record.408, 1
  br i1 %record.410, label %record.409.active, label %record.409.done
record.409.active:
  %record.411 = getelementptr i8, ptr %record.406, i64 1
  br label %record.409.done
record.409.done:
  %record.412 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.413 = load ptr, ptr %record.412
  %record.414 = getelementptr i64, ptr %record.412, i64 1
  %record.415 = load i64, ptr %record.414
  %record.416 = getelementptr i64, ptr %record.412, i64 2
  %record.417 = load i64, ptr %record.416
  call void @pruv_region_push_v1(ptr %regions, ptr %record.413, i64 %record.417, i64 1, i64 0)
  %record.418 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.419 = load ptr, ptr %record.418
  %record.420 = getelementptr i64, ptr %record.418, i64 1
  %record.421 = load i64, ptr %record.420
  %record.422 = getelementptr i64, ptr %record.418, i64 2
  %record.423 = load i64, ptr %record.422
  call void @pruv_region_push_v1(ptr %regions, ptr %record.419, i64 %record.423, i64 24, i64 0)
  br label %record.424.start
record.424.start:
  br label %record.424.loop
record.424.loop:
  %record.424.i = phi i64 [ 0, %record.424.start ], [ %record.424.next, %record.424.latch ]
  %record.425 = icmp eq i64 %record.424.i, %record.421
  br i1 %record.425, label %record.424.done, label %record.424.item
record.424.item:
  %record.426 = getelementptr { ptr, i64, i64 }, ptr %record.419, i64 %record.424.i
  %record.427 = load ptr, ptr %record.426
  %record.428 = getelementptr i64, ptr %record.426, i64 1
  %record.429 = load i64, ptr %record.428
  %record.430 = getelementptr i64, ptr %record.426, i64 2
  %record.431 = load i64, ptr %record.430
  call void @pruv_region_push_v1(ptr %regions, ptr %record.427, i64 %record.431, i64 1, i64 0)
  br label %record.424.latch
record.424.latch:
  %record.424.next = add i64 %record.424.i, 1
  br label %record.424.loop
record.424.done:
  %record.432 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.433 = load ptr, ptr %record.432
  %record.434 = getelementptr i64, ptr %record.432, i64 1
  %record.435 = load i64, ptr %record.434
  %record.436 = getelementptr i64, ptr %record.432, i64 2
  %record.437 = load i64, ptr %record.436
  call void @pruv_region_push_v1(ptr %regions, ptr %record.433, i64 %record.437, i64 24, i64 0)
  br label %record.438.start
record.438.start:
  br label %record.438.loop
record.438.loop:
  %record.438.i = phi i64 [ 0, %record.438.start ], [ %record.438.next, %record.438.latch ]
  %record.439 = icmp eq i64 %record.438.i, %record.435
  br i1 %record.439, label %record.438.done, label %record.438.item
record.438.item:
  %record.440 = getelementptr %pruv_t_Inner, ptr %record.433, i64 %record.438.i
  %record.441 = getelementptr %pruv_t_Inner, ptr %record.440, i32 0, i32 0
  %record.442 = load ptr, ptr %record.441
  %record.443 = getelementptr i64, ptr %record.441, i64 1
  %record.444 = load i64, ptr %record.443
  %record.445 = getelementptr i64, ptr %record.441, i64 2
  %record.446 = load i64, ptr %record.445
  call void @pruv_region_push_v1(ptr %regions, ptr %record.442, i64 %record.446, i64 8, i64 0)
  br label %record.438.latch
record.438.latch:
  %record.438.next = add i64 %record.438.i, 1
  br label %record.438.loop
record.438.done:
  %record.447 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.448 = icmp eq i32 %record.447, 0
  br i1 %record.448, label %record.449.ok, label %record.449.bad
record.449.bad:
  call void @pruv_panic_requires(ptr @.str.7, ptr @.str.2)
  unreachable
record.449.ok:
  %r = call i64 @overlap__pruv_body(ptr %a.b.a, i64 %a.b.n, ptr %a.e)
  ret i64 %r
}

define i64 @pruv_abi_overlap__typed(ptr %a.b.a, i64 %a.b.n, ptr %a.e) alwaysinline {
entry:
  %ln.p0 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok
len.bad.0:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.10)
  unreachable
len.ok:
  %r = call i64 @overlap__pruv_body(ptr %a.b.a, i64 %a.b.n, ptr %a.e)
  ret i64 %r
}

define internal void @make__pruv_body(ptr noundef nonnull dereferenceable(214) %out) alwaysinline {
entry:
  %g0 = alloca i64
  %sp1 = alloca { ptr, i64, i64 }
  br label %start
start:
  %t1 = insertvalue %pruv_t_EventKind zeroinitializer, i64 0, 0
  %t2 = insertvalue %pruv_t_Status zeroinitializer, i8 0, 0
  %t3 = icmp ule i64 1, 1099511627776
  br i1 %t3, label %ok.1, label %fail.2
fail.2:
  call void @pruv_handoff_cleanup()
  call void @pruv_string_stop(ptr @.str.12, i32 64)
  unreachable
ok.1:
  %t4 = call ptr @pruv_copy_v2(ptr @.str.11, i64 1, i64 1, i64 1)
  %t5 = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %t4, 0
  %t6 = insertvalue { ptr, i64, i64 } %t5, i64 1, 1
  %t7 = insertvalue { ptr, i64, i64 } %t6, i64 1, 2
  store i64 1, ptr %g0
  store { ptr, i64, i64 } zeroinitializer, ptr %sp1
  call void @pruv_vpush__i64(ptr %sp1, ptr %g0)
  %t8 = load { ptr, i64, i64 }, ptr %sp1
  %t9 = icmp ule i64 1, 1099511627776
  br i1 %t9, label %ok.3, label %fail.4
fail.4:
  call void @pruv_handoff_cleanup()
  call void @pruv_string_stop(ptr @.str.12, i32 64)
  unreachable
ok.3:
  %t10 = call ptr @pruv_copy_v2(ptr @.str.13, i64 1, i64 1, i64 1)
  %t11 = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %t10, 0
  %t12 = insertvalue { ptr, i64, i64 } %t11, i64 1, 1
  %t13 = insertvalue { ptr, i64, i64 } %t12, i64 1, 2
  %t14 = insertvalue { i1, { ptr, i64, i64 } } zeroinitializer, i1 true, 0
  %t15 = insertvalue { i1, { ptr, i64, i64 } } %t14, { ptr, i64, i64 } %t13, 1
  %t16 = insertvalue { i1, i1 } zeroinitializer, i1 true, 0
  %t17 = insertvalue { i1, i1 } %t16, i1 true, 1
  %t18 = insertvalue %pruv_t_Event zeroinitializer, %pruv_t_EventKind %t1, 0
  %t19 = insertvalue %pruv_t_Event %t18, %pruv_t_Status %t2, 1
  %t20 = insertvalue { i1, i64 } undef, i1 true, 0
  %t21 = insertvalue { i1, i64 } %t20, i64 3, 1
  %t22 = insertvalue %pruv_t_Event %t19, { i1, i64 } %t21, 2
  %t23 = insertvalue %pruv_t_Event %t22, { ptr, i64, i64 } %t7, 3
  %t24 = insertvalue %pruv_t_Event %t23, { ptr, i64, i64 } %t8, 4
  %t25 = insertvalue %pruv_t_Event %t24, { i1, %pruv_t_Inner } zeroinitializer, 5
  %t26 = insertvalue %pruv_t_Event %t25, { i1, { ptr, i64, i64 } } %t15, 6
  %t27 = insertvalue %pruv_t_Event %t26, { i1, i1 } %t17, 7
  %t28 = insertvalue %pruv_t_Event %t27, { ptr, i64, i64 } zeroinitializer, 8
  %t29 = insertvalue %pruv_t_Event %t28, { ptr, i64, i64 } zeroinitializer, 9
  %t30 = insertvalue %pruv_t_Event %t29, { ptr, i64, i64 } zeroinitializer, 10
  store %pruv_t_Event %t30, ptr %out
  ret void
}

define void @pruv_abi_make(ptr %out) {
entry:
  %result.buf = alloca %pruv_t_Event
  call void @make__pruv_body(ptr %result.buf)
  %result.value = load %pruv_t_Event, ptr %result.buf
  store %pruv_t_Event %result.value, ptr %out
  ret void
}

define void @pruv_abi_make__typed(ptr %out) alwaysinline {
entry:
  %result.buf = alloca %pruv_t_Event
  call void @make__pruv_body(ptr %result.buf)
  %result.value = load %pruv_t_Event, ptr %result.buf
  store %pruv_t_Event %result.value, ptr %out
  ret void
}

define internal void @pruv_drop__EventKind(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_EventKind, ptr %v, i32 0, i32 0
  %t2 = load i64, ptr %t1
  switch i64 %t2, label %gdone.1 [ i64 1, label %gv.2 ]
gv.2:
  %t3 = getelementptr inbounds %pruv_v_EventKind__Text, ptr %v, i32 0, i32 1
  call void @pruv_vdrop__u8(ptr %t3)
  br label %gdone.1
gdone.1:
  ret void
}

define internal void @pruv_clone__EventKind(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_EventKind, ptr %src
  store %pruv_t_EventKind %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_EventKind, ptr %src, i32 0, i32 0
  %t3 = load i64, ptr %t2
  switch i64 %t3, label %gdone.1 [ i64 1, label %gv.2 ]
gv.2:
  %t4 = getelementptr inbounds %pruv_v_EventKind__Text, ptr %src, i32 0, i32 1
  %t5 = getelementptr inbounds %pruv_v_EventKind__Text, ptr %dst, i32 0, i32 1
  call void @pruv_vclone__u8(ptr %t4, ptr %t5)
  br label %gdone.1
gdone.1:
  ret void
}

define internal void @pruv_drop__Inner(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_Inner, ptr %v, i32 0, i32 0
  call void @pruv_vdrop__i64(ptr %t1)
  ret void
}

define internal void @pruv_clone__Inner(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Inner, ptr %src
  store %pruv_t_Inner %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_Inner, ptr %src, i32 0, i32 0
  %t3 = getelementptr inbounds %pruv_t_Inner, ptr %dst, i32 0, i32 0
  call void @pruv_vclone__i64(ptr %t2, ptr %t3)
  ret void
}

define internal void @pruv_drop__Event(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_Event, ptr %v, i32 0, i32 0
  call void @pruv_drop__EventKind(ptr %t1)
  %t2 = getelementptr inbounds %pruv_t_Event, ptr %v, i32 0, i32 3
  call void @pruv_vdrop__u8(ptr %t2)
  %t3 = getelementptr inbounds %pruv_t_Event, ptr %v, i32 0, i32 4
  call void @pruv_vdrop__i64(ptr %t3)
  %t4 = getelementptr inbounds %pruv_t_Event, ptr %v, i32 0, i32 5
  %t5 = load i1, ptr %t4
  br i1 %t5, label %release.1, label %released.2
release.1:
  %t6 = getelementptr inbounds { i1, %pruv_t_Inner }, ptr %t4, i32 0, i32 1
  call void @pruv_drop__Inner(ptr %t6)
  br label %released.2
released.2:
  %t7 = getelementptr inbounds %pruv_t_Event, ptr %v, i32 0, i32 6
  %t8 = load i1, ptr %t7
  br i1 %t8, label %release.3, label %released.4
release.3:
  %t9 = getelementptr inbounds { i1, { ptr, i64, i64 } }, ptr %t7, i32 0, i32 1
  call void @pruv_vdrop__u8(ptr %t9)
  br label %released.4
released.4:
  %t10 = getelementptr inbounds %pruv_t_Event, ptr %v, i32 0, i32 8
  call void @pruv_vdrop__bool(ptr %t10)
  %t11 = getelementptr inbounds %pruv_t_Event, ptr %v, i32 0, i32 9
  call void @pruv_vdrop__string(ptr %t11)
  %t12 = getelementptr inbounds %pruv_t_Event, ptr %v, i32 0, i32 10
  call void @pruv_vdrop__Inner(ptr %t12)
  ret void
}

define internal void @pruv_clone__Event(ptr %src, ptr %dst) {
entry:
  %o0 = alloca { i1, %pruv_t_Inner }
  %sp1 = alloca %pruv_t_Inner
  %o2 = alloca %pruv_t_Inner
  %o3 = alloca { i1, { ptr, i64, i64 } }
  %sp4 = alloca { ptr, i64, i64 }
  %o5 = alloca { ptr, i64, i64 }
  br label %start
start:
  %t1 = load %pruv_t_Event, ptr %src
  store %pruv_t_Event %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_Event, ptr %src, i32 0, i32 0
  %t3 = getelementptr inbounds %pruv_t_Event, ptr %dst, i32 0, i32 0
  call void @pruv_clone__EventKind(ptr %t2, ptr %t3)
  %t4 = getelementptr inbounds %pruv_t_Event, ptr %src, i32 0, i32 3
  %t5 = getelementptr inbounds %pruv_t_Event, ptr %dst, i32 0, i32 3
  call void @pruv_vclone__u8(ptr %t4, ptr %t5)
  %t6 = getelementptr inbounds %pruv_t_Event, ptr %src, i32 0, i32 4
  %t7 = getelementptr inbounds %pruv_t_Event, ptr %dst, i32 0, i32 4
  call void @pruv_vclone__i64(ptr %t6, ptr %t7)
  %t8 = getelementptr inbounds %pruv_t_Event, ptr %src, i32 0, i32 5
  %t9 = getelementptr inbounds %pruv_t_Event, ptr %dst, i32 0, i32 5
  %t10 = load { i1, %pruv_t_Inner }, ptr %t8
  %t11 = load { i1, %pruv_t_Inner }, ptr %t8
  store { i1, %pruv_t_Inner } %t11, ptr %o0
  %t12 = extractvalue { i1, %pruv_t_Inner } %t11, 0
  br i1 %t12, label %clonepayload.1, label %cloned.2
clonepayload.1:
  %t13 = extractvalue { i1, %pruv_t_Inner } %t11, 1
  store %pruv_t_Inner %t13, ptr %sp1
  call void @pruv_clone__Inner(ptr %sp1, ptr %o2)
  %t14 = load %pruv_t_Inner, ptr %o2
  %t15 = getelementptr inbounds { i1, %pruv_t_Inner }, ptr %o0, i32 0, i32 1
  store %pruv_t_Inner %t14, ptr %t15
  br label %cloned.2
cloned.2:
  %t16 = load { i1, %pruv_t_Inner }, ptr %o0
  store { i1, %pruv_t_Inner } %t16, ptr %t9
  %t17 = getelementptr inbounds %pruv_t_Event, ptr %src, i32 0, i32 6
  %t18 = getelementptr inbounds %pruv_t_Event, ptr %dst, i32 0, i32 6
  %t19 = load { i1, { ptr, i64, i64 } }, ptr %t17
  %t20 = load { i1, { ptr, i64, i64 } }, ptr %t17
  store { i1, { ptr, i64, i64 } } %t20, ptr %o3
  %t21 = extractvalue { i1, { ptr, i64, i64 } } %t20, 0
  br i1 %t21, label %clonepayload.3, label %cloned.4
clonepayload.3:
  %t22 = extractvalue { i1, { ptr, i64, i64 } } %t20, 1
  store { ptr, i64, i64 } %t22, ptr %sp4
  call void @pruv_vclone__u8(ptr %sp4, ptr %o5)
  %t23 = load { ptr, i64, i64 }, ptr %o5
  %t24 = getelementptr inbounds { i1, { ptr, i64, i64 } }, ptr %o3, i32 0, i32 1
  store { ptr, i64, i64 } %t23, ptr %t24
  br label %cloned.4
cloned.4:
  %t25 = load { i1, { ptr, i64, i64 } }, ptr %o3
  store { i1, { ptr, i64, i64 } } %t25, ptr %t18
  %t26 = getelementptr inbounds %pruv_t_Event, ptr %src, i32 0, i32 8
  %t27 = getelementptr inbounds %pruv_t_Event, ptr %dst, i32 0, i32 8
  call void @pruv_vclone__bool(ptr %t26, ptr %t27)
  %t28 = getelementptr inbounds %pruv_t_Event, ptr %src, i32 0, i32 9
  %t29 = getelementptr inbounds %pruv_t_Event, ptr %dst, i32 0, i32 9
  call void @pruv_vclone__string(ptr %t28, ptr %t29)
  %t30 = getelementptr inbounds %pruv_t_Event, ptr %src, i32 0, i32 10
  %t31 = getelementptr inbounds %pruv_t_Event, ptr %dst, i32 0, i32 10
  call void @pruv_vclone__Inner(ptr %t30, ptr %t31)
  ret void
}

define internal void @pruv_vdrop__Event(ptr %v) {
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
  %t8 = getelementptr inbounds %pruv_t_Event, ptr %t2, i64 %t6
  call void @pruv_drop__Event(ptr %t8)
  br label %vnext.3
vnext.3:
  %t5 = add i64 %t6, 1
  br label %vloop.1
vend.4:
  %t9 = icmp ne i64 %t4, 0
  br i1 %t9, label %vfree.5, label %vdone.6
vfree.5:
  %t10 = getelementptr %pruv_t_Event, ptr null, i32 1
  %t11 = ptrtoint ptr %t10 to i64
  %t12 = getelementptr { i8, %pruv_t_Event }, ptr null, i32 0, i32 1
  %t13 = ptrtoint ptr %t12 to i64
  %t14 = mul i64 %t4, %t11
  call void @pruv_handoff_update(ptr %t2, ptr null, i64 0)
  call void @pruv_node_free_v1(ptr %t2, i64 %t14, i64 %t13)
  br label %vdone.6
vdone.6:
  ret void
}

define internal void @pruv_vclone__Event(ptr %src, ptr %dst) {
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
  %t6 = getelementptr %pruv_t_Event, ptr null, i32 1
  %t7 = ptrtoint ptr %t6 to i64
  %t8 = getelementptr { i8, %pruv_t_Event }, ptr null, i32 0, i32 1
  %t9 = ptrtoint ptr %t8 to i64
  %t10 = mul i64 %t3, %t7
  %t11 = call ptr @pruv_node_realloc_v1(ptr null, i64 0, i64 %t10, i64 %t9)
  br label %vloop.3
vloop.3:
  %t13 = phi i64 [ 0, %vcopy.2 ], [ %t12, %vnext.5 ]
  %t14 = icmp ult i64 %t13, %t3
  br i1 %t14, label %vbody.4, label %vend.6
vbody.4:
  %t15 = getelementptr inbounds %pruv_t_Event, ptr %t2, i64 %t13
  %t16 = getelementptr inbounds %pruv_t_Event, ptr %t11, i64 %t13
  call void @pruv_clone__Event(ptr %t15, ptr %t16)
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

define internal void @pruv_vpush__Event(ptr %v, ptr %x) {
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
  call void @pruv_vdrop__Event(ptr %v)
  call void @pruv_drop__Event(ptr %x)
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
  %t12 = getelementptr %pruv_t_Event, ptr null, i32 1
  %t13 = ptrtoint ptr %t12 to i64
  %t14 = getelementptr { i8, %pruv_t_Event }, ptr null, i32 0, i32 1
  %t15 = ptrtoint ptr %t14 to i64
  %t16 = call { i64, i1 } @llvm.umul.with.overflow.i64(i64 %t11, i64 %t13)
  %t17 = extractvalue { i64, i1 } %t16, 0
  %t18 = extractvalue { i64, i1 } %t16, 1
  br i1 %t18, label %fail.6, label %ok.5
fail.6:
  call void @pruv_vdrop__Event(ptr %v)
  call void @pruv_drop__Event(ptr %x)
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
  %t24 = getelementptr inbounds %pruv_t_Event, ptr %t23, i64 %t3
  %t25 = load %pruv_t_Event, ptr %x
  store %pruv_t_Event %t25, ptr %t24
  %t26 = add i64 %t3, 1
  %t27 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 1
  store i64 %t26, ptr %t27
  call void @pruv_record_length(ptr %t23, i64 %t26)
  ret void
}

define internal void @pruv_vdrop__Inner(ptr %v) {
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
  %t8 = getelementptr inbounds %pruv_t_Inner, ptr %t2, i64 %t6
  call void @pruv_drop__Inner(ptr %t8)
  br label %vnext.3
vnext.3:
  %t5 = add i64 %t6, 1
  br label %vloop.1
vend.4:
  %t9 = icmp ne i64 %t4, 0
  br i1 %t9, label %vfree.5, label %vdone.6
vfree.5:
  %t10 = getelementptr %pruv_t_Inner, ptr null, i32 1
  %t11 = ptrtoint ptr %t10 to i64
  %t12 = getelementptr { i8, %pruv_t_Inner }, ptr null, i32 0, i32 1
  %t13 = ptrtoint ptr %t12 to i64
  %t14 = mul i64 %t4, %t11
  call void @pruv_node_free_v1(ptr %t2, i64 %t14, i64 %t13)
  br label %vdone.6
vdone.6:
  ret void
}

define internal void @pruv_vclone__Inner(ptr %src, ptr %dst) {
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
  %t6 = getelementptr %pruv_t_Inner, ptr null, i32 1
  %t7 = ptrtoint ptr %t6 to i64
  %t8 = getelementptr { i8, %pruv_t_Inner }, ptr null, i32 0, i32 1
  %t9 = ptrtoint ptr %t8 to i64
  %t10 = mul i64 %t3, %t7
  %t11 = call ptr @pruv_node_realloc_v1(ptr null, i64 0, i64 %t10, i64 %t9)
  br label %vloop.3
vloop.3:
  %t13 = phi i64 [ 0, %vcopy.2 ], [ %t12, %vnext.5 ]
  %t14 = icmp ult i64 %t13, %t3
  br i1 %t14, label %vbody.4, label %vend.6
vbody.4:
  %t15 = getelementptr inbounds %pruv_t_Inner, ptr %t2, i64 %t13
  %t16 = getelementptr inbounds %pruv_t_Inner, ptr %t11, i64 %t13
  call void @pruv_clone__Inner(ptr %t15, ptr %t16)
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

define internal void @pruv_vpush__Inner(ptr %v, ptr %x) {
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
  call void @pruv_vdrop__Inner(ptr %v)
  call void @pruv_drop__Inner(ptr %x)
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
  %t12 = getelementptr %pruv_t_Inner, ptr null, i32 1
  %t13 = ptrtoint ptr %t12 to i64
  %t14 = getelementptr { i8, %pruv_t_Inner }, ptr null, i32 0, i32 1
  %t15 = ptrtoint ptr %t14 to i64
  %t16 = call { i64, i1 } @llvm.umul.with.overflow.i64(i64 %t11, i64 %t13)
  %t17 = extractvalue { i64, i1 } %t16, 0
  %t18 = extractvalue { i64, i1 } %t16, 1
  br i1 %t18, label %fail.6, label %ok.5
fail.6:
  call void @pruv_vdrop__Inner(ptr %v)
  call void @pruv_drop__Inner(ptr %x)
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)
  unreachable
ok.5:
  %t19 = mul i64 %t4, %t13
  %t20 = call ptr @pruv_node_realloc_v1(ptr %t2, i64 %t19, i64 %t17, i64 %t15)
  store ptr %t20, ptr %v
  %t21 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 2
  store i64 %t11, ptr %t21
  br label %vpush.4
vpush.4:
  %t22 = phi ptr [ %t2, %ok.1 ], [ %t20, %ok.5 ]
  %t23 = getelementptr inbounds %pruv_t_Inner, ptr %t22, i64 %t3
  %t24 = load %pruv_t_Inner, ptr %x
  store %pruv_t_Inner %t24, ptr %t23
  %t25 = add i64 %t3, 1
  %t26 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 1
  store i64 %t25, ptr %t26
  ret void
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

define internal void @pruv_vdrop__string(ptr %v) {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 0
  %t3 = extractvalue { ptr, i64, i64 } %t1, 1
  %t4 = extractvalue { ptr, i64, i64 } %t1, 2
  call void @pruv_vclear__string(ptr %v)
  %t5 = icmp ne i64 %t4, 0
  br i1 %t5, label %vfree.1, label %vdone.2
vfree.1:
  %t6 = getelementptr { ptr, i64, i64 }, ptr null, i32 1
  %t7 = ptrtoint ptr %t6 to i64
  %t8 = getelementptr { i8, { ptr, i64, i64 } }, ptr null, i32 0, i32 1
  %t9 = ptrtoint ptr %t8 to i64
  %t10 = mul i64 %t4, %t7
  call void @pruv_node_free_v1(ptr %t2, i64 %t10, i64 %t9)
  br label %vdone.2
vdone.2:
  ret void
}

define internal void @pruv_vclear__string(ptr %v) {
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
  %t8 = getelementptr inbounds { ptr, i64, i64 }, ptr %t2, i64 %t6
  call void @pruv_vdrop__u8(ptr %t8)
  br label %vnext.3
vnext.3:
  %t5 = add i64 %t6, 1
  br label %vloop.1
vend.4:
  %t9 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 1
  store i64 0, ptr %t9
  ret void
}

define internal void @pruv_vclone__string(ptr %src, ptr %dst) {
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
  %t6 = getelementptr { ptr, i64, i64 }, ptr null, i32 1
  %t7 = ptrtoint ptr %t6 to i64
  %t8 = getelementptr { i8, { ptr, i64, i64 } }, ptr null, i32 0, i32 1
  %t9 = ptrtoint ptr %t8 to i64
  %t10 = mul i64 %t3, %t7
  %t11 = call ptr @pruv_node_realloc_v1(ptr null, i64 0, i64 %t10, i64 %t9)
  br label %vloop.3
vloop.3:
  %t13 = phi i64 [ 0, %vcopy.2 ], [ %t12, %vnext.5 ]
  %t14 = icmp ult i64 %t13, %t3
  br i1 %t14, label %vbody.4, label %vend.6
vbody.4:
  %t15 = getelementptr inbounds { ptr, i64, i64 }, ptr %t2, i64 %t13
  %t16 = getelementptr inbounds { ptr, i64, i64 }, ptr %t11, i64 %t13
  call void @pruv_vclone__u8(ptr %t15, ptr %t16)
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

define internal void @pruv_vpush__string(ptr %v, ptr %x) {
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
  call void @pruv_vdrop__string(ptr %v)
  call void @pruv_vdrop__u8(ptr %x)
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
  %t12 = getelementptr { ptr, i64, i64 }, ptr null, i32 1
  %t13 = ptrtoint ptr %t12 to i64
  %t14 = getelementptr { i8, { ptr, i64, i64 } }, ptr null, i32 0, i32 1
  %t15 = ptrtoint ptr %t14 to i64
  %t16 = call { i64, i1 } @llvm.umul.with.overflow.i64(i64 %t11, i64 %t13)
  %t17 = extractvalue { i64, i1 } %t16, 0
  %t18 = extractvalue { i64, i1 } %t16, 1
  br i1 %t18, label %fail.6, label %ok.5
fail.6:
  call void @pruv_vdrop__string(ptr %v)
  call void @pruv_vdrop__u8(ptr %x)
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)
  unreachable
ok.5:
  %t19 = mul i64 %t4, %t13
  %t20 = call ptr @pruv_node_realloc_v1(ptr %t2, i64 %t19, i64 %t17, i64 %t15)
  store ptr %t20, ptr %v
  %t21 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 2
  store i64 %t11, ptr %t21
  br label %vpush.4
vpush.4:
  %t22 = phi ptr [ %t2, %ok.1 ], [ %t20, %ok.5 ]
  %t23 = getelementptr inbounds { ptr, i64, i64 }, ptr %t22, i64 %t3
  %t24 = load { ptr, i64, i64 }, ptr %x
  store { ptr, i64, i64 } %t24, ptr %t23
  %t25 = add i64 %t3, 1
  %t26 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 1
  store i64 %t25, ptr %t26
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
