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
%pruv_t_Status = type { i64 }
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
  %first = load ptr, ptr @pruv_handoffs
  br label %loop
loop:
  %r = phi ptr [%first, %entry], [%prev, %next]
  %end = icmp eq ptr %r, null
  br i1 %end, label %done, label %check
check:
  %v = load %pruv.handoff, ptr %r
  %tag = extractvalue %pruv.handoff %v, 3
  %rec = icmp eq i64 %tag, 0
  %p = extractvalue %pruv.handoff %v, 1
  %same = icmp eq ptr %p, %data
  %found = and i1 %rec, %same
  br i1 %found, label %update, label %next
next:
  %prev = extractvalue %pruv.handoff %v, 0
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

define internal i64 @read__pruv_body(ptr noalias nocapture readonly %p.e) alwaysinline {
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
  %record.15 = load i64, ptr %record.14
  %record.16 = icmp ult i64 %record.15, 2
  br i1 %record.16, label %record.17.ok, label %record.17.bad
record.17.bad:
  call void @pruv_panic_repr(i64 %record.15, ptr @.str.0)
  unreachable
record.17.ok:
  %record.18 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.19 = load i8, ptr %record.18
  %record.20 = zext i8 %record.19 to i64
  %record.21 = icmp ult i64 %record.20, 2
  br i1 %record.21, label %record.22.ok, label %record.22.bad
record.22.bad:
  call void @pruv_panic_repr(i64 %record.20, ptr @.str.0)
  unreachable
record.22.ok:
  %record.24 = icmp eq i64 %record.20, 1
  br i1 %record.24, label %record.23.active, label %record.23.done
record.23.active:
  %record.25 = getelementptr i8, ptr %record.18, i64 8
  br label %record.23.done
record.23.done:
  %record.26 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.27 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.28 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.29 = load i8, ptr %record.28
  %record.30 = zext i8 %record.29 to i64
  %record.31 = icmp ult i64 %record.30, 2
  br i1 %record.31, label %record.32.ok, label %record.32.bad
record.32.bad:
  call void @pruv_panic_repr(i64 %record.30, ptr @.str.0)
  unreachable
record.32.ok:
  %record.34 = icmp eq i64 %record.30, 1
  br i1 %record.34, label %record.33.active, label %record.33.done
record.33.active:
  %record.35 = getelementptr i8, ptr %record.28, i64 8
  %record.36 = getelementptr %pruv_t_Inner, ptr %record.35, i32 0, i32 0
  br label %record.33.done
record.33.done:
  %record.37 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.38 = load i8, ptr %record.37
  %record.39 = zext i8 %record.38 to i64
  %record.40 = icmp ult i64 %record.39, 2
  br i1 %record.40, label %record.41.ok, label %record.41.bad
record.41.bad:
  call void @pruv_panic_repr(i64 %record.39, ptr @.str.0)
  unreachable
record.41.ok:
  %record.43 = icmp eq i64 %record.39, 1
  br i1 %record.43, label %record.42.active, label %record.42.done
record.42.active:
  %record.44 = getelementptr i8, ptr %record.37, i64 8
  br label %record.42.done
record.42.done:
  %record.45 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.46 = load i8, ptr %record.45
  %record.47 = zext i8 %record.46 to i64
  %record.48 = icmp ult i64 %record.47, 2
  br i1 %record.48, label %record.49.ok, label %record.49.bad
record.49.bad:
  call void @pruv_panic_repr(i64 %record.47, ptr @.str.0)
  unreachable
record.49.ok:
  %record.51 = icmp eq i64 %record.47, 1
  br i1 %record.51, label %record.50.active, label %record.50.done
record.50.active:
  %record.52 = getelementptr i8, ptr %record.45, i64 1
  br label %record.50.done
record.50.done:
  %record.53 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.54 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.55 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.56 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.57 = load i64, ptr %record.56
  %record.59 = icmp eq i64 %record.57, 1
  br i1 %record.59, label %record.58.active, label %record.58.done
record.58.active:
  %record.60 = getelementptr %pruv_v_EventKind__Text, ptr %record.56, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.60, i64 1, i64 1)
  %record.61 = load ptr, ptr %record.60
  %record.62 = getelementptr i64, ptr %record.60, i64 1
  %record.63 = load i64, ptr %record.62
  br label %record.58.done
record.58.done:
  %record.64 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.65 = load i64, ptr %record.64
  %record.66 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.67 = load i8, ptr %record.66
  %record.68 = zext i8 %record.67 to i64
  %record.70 = icmp eq i64 %record.68, 1
  br i1 %record.70, label %record.69.active, label %record.69.done
record.69.active:
  %record.71 = getelementptr i8, ptr %record.66, i64 8
  br label %record.69.done
record.69.done:
  %record.72 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.72, i64 1, i64 1)
  %record.73 = load ptr, ptr %record.72
  %record.74 = getelementptr i64, ptr %record.72, i64 1
  %record.75 = load i64, ptr %record.74
  %record.76 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.76, i64 8, i64 8)
  %record.77 = load ptr, ptr %record.76
  %record.78 = getelementptr i64, ptr %record.76, i64 1
  %record.79 = load i64, ptr %record.78
  %record.80 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.81 = load i8, ptr %record.80
  %record.82 = zext i8 %record.81 to i64
  %record.84 = icmp eq i64 %record.82, 1
  br i1 %record.84, label %record.83.active, label %record.83.done
record.83.active:
  %record.85 = getelementptr i8, ptr %record.80, i64 8
  %record.86 = getelementptr %pruv_t_Inner, ptr %record.85, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.86, i64 8, i64 8)
  %record.87 = load ptr, ptr %record.86
  %record.88 = getelementptr i64, ptr %record.86, i64 1
  %record.89 = load i64, ptr %record.88
  br label %record.83.done
record.83.done:
  %record.90 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.91 = load i8, ptr %record.90
  %record.92 = zext i8 %record.91 to i64
  %record.94 = icmp eq i64 %record.92, 1
  br i1 %record.94, label %record.93.active, label %record.93.done
record.93.active:
  %record.95 = getelementptr i8, ptr %record.90, i64 8
  call void @pruv_owned_check_v1(ptr %record.95, i64 1, i64 1)
  %record.96 = load ptr, ptr %record.95
  %record.97 = getelementptr i64, ptr %record.95, i64 1
  %record.98 = load i64, ptr %record.97
  br label %record.93.done
record.93.done:
  %record.99 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.100 = load i8, ptr %record.99
  %record.101 = zext i8 %record.100 to i64
  %record.103 = icmp eq i64 %record.101, 1
  br i1 %record.103, label %record.102.active, label %record.102.done
record.102.active:
  %record.104 = getelementptr i8, ptr %record.99, i64 1
  br label %record.102.done
record.102.done:
  %record.105 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.105, i64 1, i64 1)
  %record.106 = load ptr, ptr %record.105
  %record.107 = getelementptr i64, ptr %record.105, i64 1
  %record.108 = load i64, ptr %record.107
  %record.109 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.109, i64 24, i64 8)
  %record.110 = load ptr, ptr %record.109
  %record.111 = getelementptr i64, ptr %record.109, i64 1
  %record.112 = load i64, ptr %record.111
  %record.113 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.113, i64 24, i64 8)
  %record.114 = load ptr, ptr %record.113
  %record.115 = getelementptr i64, ptr %record.113, i64 1
  %record.116 = load i64, ptr %record.115
  %record.117 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.118 = load i64, ptr %record.117
  %record.120 = icmp eq i64 %record.118, 1
  br i1 %record.120, label %record.119.active, label %record.119.done
record.119.active:
  %record.121 = getelementptr %pruv_v_EventKind__Text, ptr %record.117, i32 0, i32 1
  %record.122 = load ptr, ptr %record.121
  %record.123 = getelementptr i64, ptr %record.121, i64 1
  %record.124 = load i64, ptr %record.123
  br label %record.119.done
record.119.done:
  %record.125 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.126 = load i64, ptr %record.125
  %record.127 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.128 = load i8, ptr %record.127
  %record.129 = zext i8 %record.128 to i64
  %record.131 = icmp eq i64 %record.129, 1
  br i1 %record.131, label %record.130.active, label %record.130.done
record.130.active:
  %record.132 = getelementptr i8, ptr %record.127, i64 8
  br label %record.130.done
record.130.done:
  %record.133 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.134 = load ptr, ptr %record.133
  %record.135 = getelementptr i64, ptr %record.133, i64 1
  %record.136 = load i64, ptr %record.135
  %record.137 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.138 = load ptr, ptr %record.137
  %record.139 = getelementptr i64, ptr %record.137, i64 1
  %record.140 = load i64, ptr %record.139
  %record.141 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.142 = load i8, ptr %record.141
  %record.143 = zext i8 %record.142 to i64
  %record.145 = icmp eq i64 %record.143, 1
  br i1 %record.145, label %record.144.active, label %record.144.done
record.144.active:
  %record.146 = getelementptr i8, ptr %record.141, i64 8
  %record.147 = getelementptr %pruv_t_Inner, ptr %record.146, i32 0, i32 0
  %record.148 = load ptr, ptr %record.147
  %record.149 = getelementptr i64, ptr %record.147, i64 1
  %record.150 = load i64, ptr %record.149
  br label %record.144.done
record.144.done:
  %record.151 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.152 = load i8, ptr %record.151
  %record.153 = zext i8 %record.152 to i64
  %record.155 = icmp eq i64 %record.153, 1
  br i1 %record.155, label %record.154.active, label %record.154.done
record.154.active:
  %record.156 = getelementptr i8, ptr %record.151, i64 8
  %record.157 = load ptr, ptr %record.156
  %record.158 = getelementptr i64, ptr %record.156, i64 1
  %record.159 = load i64, ptr %record.158
  br label %record.154.done
record.154.done:
  %record.160 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.161 = load i8, ptr %record.160
  %record.162 = zext i8 %record.161 to i64
  %record.164 = icmp eq i64 %record.162, 1
  br i1 %record.164, label %record.163.active, label %record.163.done
record.163.active:
  %record.165 = getelementptr i8, ptr %record.160, i64 1
  br label %record.163.done
record.163.done:
  %record.166 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.167 = load ptr, ptr %record.166
  %record.168 = getelementptr i64, ptr %record.166, i64 1
  %record.169 = load i64, ptr %record.168
  %record.170 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.171 = load ptr, ptr %record.170
  %record.172 = getelementptr i64, ptr %record.170, i64 1
  %record.173 = load i64, ptr %record.172
  br label %record.174.start
record.174.start:
  br label %record.174.loop
record.174.loop:
  %record.174.i = phi i64 [ 0, %record.174.start ], [ %record.174.next, %record.174.latch ]
  %record.175 = icmp eq i64 %record.174.i, %record.173
  br i1 %record.175, label %record.174.done, label %record.174.item
record.174.item:
  %record.176 = getelementptr { ptr, i64, i64 }, ptr %record.171, i64 %record.174.i
  call void @pruv_owned_check_v1(ptr %record.176, i64 1, i64 1)
  %record.177 = load ptr, ptr %record.176
  %record.178 = getelementptr i64, ptr %record.176, i64 1
  %record.179 = load i64, ptr %record.178
  %record.180 = load ptr, ptr %record.176
  %record.181 = getelementptr i64, ptr %record.176, i64 1
  %record.182 = load i64, ptr %record.181
  br label %record.174.latch
record.174.latch:
  %record.174.next = add i64 %record.174.i, 1
  br label %record.174.loop
record.174.done:
  %record.183 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.184 = load ptr, ptr %record.183
  %record.185 = getelementptr i64, ptr %record.183, i64 1
  %record.186 = load i64, ptr %record.185
  br label %record.187.start
record.187.start:
  br label %record.187.loop
record.187.loop:
  %record.187.i = phi i64 [ 0, %record.187.start ], [ %record.187.next, %record.187.latch ]
  %record.188 = icmp eq i64 %record.187.i, %record.186
  br i1 %record.188, label %record.187.done, label %record.187.item
record.187.item:
  %record.189 = getelementptr %pruv_t_Inner, ptr %record.184, i64 %record.187.i
  %record.190 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.191 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.191, i64 8, i64 8)
  %record.192 = load ptr, ptr %record.191
  %record.193 = getelementptr i64, ptr %record.191, i64 1
  %record.194 = load i64, ptr %record.193
  %record.195 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.196 = load ptr, ptr %record.195
  %record.197 = getelementptr i64, ptr %record.195, i64 1
  %record.198 = load i64, ptr %record.197
  br label %record.187.latch
record.187.latch:
  %record.187.next = add i64 %record.187.i, 1
  br label %record.187.loop
record.187.done:
  %record.199 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.200 = load i64, ptr %record.199
  %record.202 = icmp eq i64 %record.200, 1
  br i1 %record.202, label %record.201.active, label %record.201.done
record.201.active:
  %record.203 = getelementptr %pruv_v_EventKind__Text, ptr %record.199, i32 0, i32 1
  %record.204 = load ptr, ptr %record.203
  %record.205 = getelementptr i64, ptr %record.203, i64 1
  %record.206 = load i64, ptr %record.205
  br label %record.201.done
record.201.done:
  %record.207 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.208 = load i64, ptr %record.207
  %record.209 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.210 = load i8, ptr %record.209
  %record.211 = zext i8 %record.210 to i64
  %record.213 = icmp eq i64 %record.211, 1
  br i1 %record.213, label %record.212.active, label %record.212.done
record.212.active:
  %record.214 = getelementptr i8, ptr %record.209, i64 8
  br label %record.212.done
record.212.done:
  %record.215 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.216 = load ptr, ptr %record.215
  %record.217 = getelementptr i64, ptr %record.215, i64 1
  %record.218 = load i64, ptr %record.217
  %record.219 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.220 = load ptr, ptr %record.219
  %record.221 = getelementptr i64, ptr %record.219, i64 1
  %record.222 = load i64, ptr %record.221
  %record.223 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.224 = load i8, ptr %record.223
  %record.225 = zext i8 %record.224 to i64
  %record.227 = icmp eq i64 %record.225, 1
  br i1 %record.227, label %record.226.active, label %record.226.done
record.226.active:
  %record.228 = getelementptr i8, ptr %record.223, i64 8
  %record.229 = getelementptr %pruv_t_Inner, ptr %record.228, i32 0, i32 0
  %record.230 = load ptr, ptr %record.229
  %record.231 = getelementptr i64, ptr %record.229, i64 1
  %record.232 = load i64, ptr %record.231
  br label %record.226.done
record.226.done:
  %record.233 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.234 = load i8, ptr %record.233
  %record.235 = zext i8 %record.234 to i64
  %record.237 = icmp eq i64 %record.235, 1
  br i1 %record.237, label %record.236.active, label %record.236.done
record.236.active:
  %record.238 = getelementptr i8, ptr %record.233, i64 8
  %record.239 = load ptr, ptr %record.238
  %record.240 = getelementptr i64, ptr %record.238, i64 1
  %record.241 = load i64, ptr %record.240
  br label %record.236.done
record.236.done:
  %record.242 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.243 = load i8, ptr %record.242
  %record.244 = zext i8 %record.243 to i64
  %record.246 = icmp eq i64 %record.244, 1
  br i1 %record.246, label %record.245.active, label %record.245.done
record.245.active:
  %record.247 = getelementptr i8, ptr %record.242, i64 1
  call void @pruv_check_bool(ptr %record.247, i64 1)
  br label %record.245.done
record.245.done:
  %record.248 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.249 = load ptr, ptr %record.248
  %record.250 = getelementptr i64, ptr %record.248, i64 1
  %record.251 = load i64, ptr %record.250
  call void @pruv_check_bool(ptr %record.249, i64 %record.251)
  %record.252 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.253 = load ptr, ptr %record.252
  %record.254 = getelementptr i64, ptr %record.252, i64 1
  %record.255 = load i64, ptr %record.254
  br label %record.256.start
record.256.start:
  br label %record.256.loop
record.256.loop:
  %record.256.i = phi i64 [ 0, %record.256.start ], [ %record.256.next, %record.256.latch ]
  %record.257 = icmp eq i64 %record.256.i, %record.255
  br i1 %record.257, label %record.256.done, label %record.256.item
record.256.item:
  %record.258 = getelementptr { ptr, i64, i64 }, ptr %record.253, i64 %record.256.i
  %record.259 = load ptr, ptr %record.258
  %record.260 = getelementptr i64, ptr %record.258, i64 1
  %record.261 = load i64, ptr %record.260
  br label %record.256.latch
record.256.latch:
  %record.256.next = add i64 %record.256.i, 1
  br label %record.256.loop
record.256.done:
  %record.262 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.263 = load ptr, ptr %record.262
  %record.264 = getelementptr i64, ptr %record.262, i64 1
  %record.265 = load i64, ptr %record.264
  br label %record.266.start
record.266.start:
  br label %record.266.loop
record.266.loop:
  %record.266.i = phi i64 [ 0, %record.266.start ], [ %record.266.next, %record.266.latch ]
  %record.267 = icmp eq i64 %record.266.i, %record.265
  br i1 %record.267, label %record.266.done, label %record.266.item
record.266.item:
  %record.268 = getelementptr %pruv_t_Inner, ptr %record.263, i64 %record.266.i
  %record.269 = getelementptr %pruv_t_Inner, ptr %record.268, i32 0, i32 0
  %record.270 = load ptr, ptr %record.269
  %record.271 = getelementptr i64, ptr %record.269, i64 1
  %record.272 = load i64, ptr %record.271
  br label %record.266.latch
record.266.latch:
  %record.266.next = add i64 %record.266.i, 1
  br label %record.266.loop
record.266.done:
  %record.273 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.274 = load i64, ptr %record.273
  %record.276 = icmp eq i64 %record.274, 1
  br i1 %record.276, label %record.275.active, label %record.275.done
record.275.active:
  %record.277 = getelementptr %pruv_v_EventKind__Text, ptr %record.273, i32 0, i32 1
  %record.278 = load ptr, ptr %record.277
  %record.279 = getelementptr i64, ptr %record.277, i64 1
  %record.280 = load i64, ptr %record.279
  call void @pruv_check_utf8(ptr %record.278, i64 %record.280)
  br label %record.275.done
record.275.done:
  %record.281 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.282 = load i64, ptr %record.281
  %record.283 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.284 = load i8, ptr %record.283
  %record.285 = zext i8 %record.284 to i64
  %record.287 = icmp eq i64 %record.285, 1
  br i1 %record.287, label %record.286.active, label %record.286.done
record.286.active:
  %record.288 = getelementptr i8, ptr %record.283, i64 8
  br label %record.286.done
record.286.done:
  %record.289 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.290 = load ptr, ptr %record.289
  %record.291 = getelementptr i64, ptr %record.289, i64 1
  %record.292 = load i64, ptr %record.291
  call void @pruv_check_utf8(ptr %record.290, i64 %record.292)
  %record.293 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.294 = load ptr, ptr %record.293
  %record.295 = getelementptr i64, ptr %record.293, i64 1
  %record.296 = load i64, ptr %record.295
  %record.297 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.298 = load i8, ptr %record.297
  %record.299 = zext i8 %record.298 to i64
  %record.301 = icmp eq i64 %record.299, 1
  br i1 %record.301, label %record.300.active, label %record.300.done
record.300.active:
  %record.302 = getelementptr i8, ptr %record.297, i64 8
  %record.303 = getelementptr %pruv_t_Inner, ptr %record.302, i32 0, i32 0
  %record.304 = load ptr, ptr %record.303
  %record.305 = getelementptr i64, ptr %record.303, i64 1
  %record.306 = load i64, ptr %record.305
  br label %record.300.done
record.300.done:
  %record.307 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.308 = load i8, ptr %record.307
  %record.309 = zext i8 %record.308 to i64
  %record.311 = icmp eq i64 %record.309, 1
  br i1 %record.311, label %record.310.active, label %record.310.done
record.310.active:
  %record.312 = getelementptr i8, ptr %record.307, i64 8
  %record.313 = load ptr, ptr %record.312
  %record.314 = getelementptr i64, ptr %record.312, i64 1
  %record.315 = load i64, ptr %record.314
  call void @pruv_check_utf8(ptr %record.313, i64 %record.315)
  br label %record.310.done
record.310.done:
  %record.316 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.317 = load i8, ptr %record.316
  %record.318 = zext i8 %record.317 to i64
  %record.320 = icmp eq i64 %record.318, 1
  br i1 %record.320, label %record.319.active, label %record.319.done
record.319.active:
  %record.321 = getelementptr i8, ptr %record.316, i64 1
  br label %record.319.done
record.319.done:
  %record.322 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.323 = load ptr, ptr %record.322
  %record.324 = getelementptr i64, ptr %record.322, i64 1
  %record.325 = load i64, ptr %record.324
  %record.326 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.327 = load ptr, ptr %record.326
  %record.328 = getelementptr i64, ptr %record.326, i64 1
  %record.329 = load i64, ptr %record.328
  br label %record.330.start
record.330.start:
  br label %record.330.loop
record.330.loop:
  %record.330.i = phi i64 [ 0, %record.330.start ], [ %record.330.next, %record.330.latch ]
  %record.331 = icmp eq i64 %record.330.i, %record.329
  br i1 %record.331, label %record.330.done, label %record.330.item
record.330.item:
  %record.332 = getelementptr { ptr, i64, i64 }, ptr %record.327, i64 %record.330.i
  %record.333 = load ptr, ptr %record.332
  %record.334 = getelementptr i64, ptr %record.332, i64 1
  %record.335 = load i64, ptr %record.334
  call void @pruv_check_utf8(ptr %record.333, i64 %record.335)
  br label %record.330.latch
record.330.latch:
  %record.330.next = add i64 %record.330.i, 1
  br label %record.330.loop
record.330.done:
  %record.336 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.337 = load ptr, ptr %record.336
  %record.338 = getelementptr i64, ptr %record.336, i64 1
  %record.339 = load i64, ptr %record.338
  br label %record.340.start
record.340.start:
  br label %record.340.loop
record.340.loop:
  %record.340.i = phi i64 [ 0, %record.340.start ], [ %record.340.next, %record.340.latch ]
  %record.341 = icmp eq i64 %record.340.i, %record.339
  br i1 %record.341, label %record.340.done, label %record.340.item
record.340.item:
  %record.342 = getelementptr %pruv_t_Inner, ptr %record.337, i64 %record.340.i
  %record.343 = getelementptr %pruv_t_Inner, ptr %record.342, i32 0, i32 0
  %record.344 = load ptr, ptr %record.343
  %record.345 = getelementptr i64, ptr %record.343, i64 1
  %record.346 = load i64, ptr %record.345
  br label %record.340.latch
record.340.latch:
  %record.340.next = add i64 %record.340.i, 1
  br label %record.340.loop
record.340.done:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  %record.347 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.348 = load i64, ptr %record.347
  %record.350 = icmp eq i64 %record.348, 1
  br i1 %record.350, label %record.349.active, label %record.349.done
record.349.active:
  %record.351 = getelementptr %pruv_v_EventKind__Text, ptr %record.347, i32 0, i32 1
  %record.352 = load ptr, ptr %record.351
  %record.353 = getelementptr i64, ptr %record.351, i64 1
  %record.354 = load i64, ptr %record.353
  %record.355 = getelementptr i64, ptr %record.351, i64 2
  %record.356 = load i64, ptr %record.355
  call void @pruv_region_push_v1(ptr %regions, ptr %record.352, i64 %record.356, i64 1, i64 0)
  br label %record.349.done
record.349.done:
  %record.357 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.358 = load i64, ptr %record.357
  %record.359 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.360 = load i8, ptr %record.359
  %record.361 = zext i8 %record.360 to i64
  %record.363 = icmp eq i64 %record.361, 1
  br i1 %record.363, label %record.362.active, label %record.362.done
record.362.active:
  %record.364 = getelementptr i8, ptr %record.359, i64 8
  br label %record.362.done
record.362.done:
  %record.365 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.366 = load ptr, ptr %record.365
  %record.367 = getelementptr i64, ptr %record.365, i64 1
  %record.368 = load i64, ptr %record.367
  %record.369 = getelementptr i64, ptr %record.365, i64 2
  %record.370 = load i64, ptr %record.369
  call void @pruv_region_push_v1(ptr %regions, ptr %record.366, i64 %record.370, i64 1, i64 0)
  %record.371 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.372 = load ptr, ptr %record.371
  %record.373 = getelementptr i64, ptr %record.371, i64 1
  %record.374 = load i64, ptr %record.373
  %record.375 = getelementptr i64, ptr %record.371, i64 2
  %record.376 = load i64, ptr %record.375
  call void @pruv_region_push_v1(ptr %regions, ptr %record.372, i64 %record.376, i64 8, i64 0)
  %record.377 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.378 = load i8, ptr %record.377
  %record.379 = zext i8 %record.378 to i64
  %record.381 = icmp eq i64 %record.379, 1
  br i1 %record.381, label %record.380.active, label %record.380.done
record.380.active:
  %record.382 = getelementptr i8, ptr %record.377, i64 8
  %record.383 = getelementptr %pruv_t_Inner, ptr %record.382, i32 0, i32 0
  %record.384 = load ptr, ptr %record.383
  %record.385 = getelementptr i64, ptr %record.383, i64 1
  %record.386 = load i64, ptr %record.385
  %record.387 = getelementptr i64, ptr %record.383, i64 2
  %record.388 = load i64, ptr %record.387
  call void @pruv_region_push_v1(ptr %regions, ptr %record.384, i64 %record.388, i64 8, i64 0)
  br label %record.380.done
record.380.done:
  %record.389 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.390 = load i8, ptr %record.389
  %record.391 = zext i8 %record.390 to i64
  %record.393 = icmp eq i64 %record.391, 1
  br i1 %record.393, label %record.392.active, label %record.392.done
record.392.active:
  %record.394 = getelementptr i8, ptr %record.389, i64 8
  %record.395 = load ptr, ptr %record.394
  %record.396 = getelementptr i64, ptr %record.394, i64 1
  %record.397 = load i64, ptr %record.396
  %record.398 = getelementptr i64, ptr %record.394, i64 2
  %record.399 = load i64, ptr %record.398
  call void @pruv_region_push_v1(ptr %regions, ptr %record.395, i64 %record.399, i64 1, i64 0)
  br label %record.392.done
record.392.done:
  %record.400 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.401 = load i8, ptr %record.400
  %record.402 = zext i8 %record.401 to i64
  %record.404 = icmp eq i64 %record.402, 1
  br i1 %record.404, label %record.403.active, label %record.403.done
record.403.active:
  %record.405 = getelementptr i8, ptr %record.400, i64 1
  br label %record.403.done
record.403.done:
  %record.406 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.407 = load ptr, ptr %record.406
  %record.408 = getelementptr i64, ptr %record.406, i64 1
  %record.409 = load i64, ptr %record.408
  %record.410 = getelementptr i64, ptr %record.406, i64 2
  %record.411 = load i64, ptr %record.410
  call void @pruv_region_push_v1(ptr %regions, ptr %record.407, i64 %record.411, i64 1, i64 0)
  %record.412 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.413 = load ptr, ptr %record.412
  %record.414 = getelementptr i64, ptr %record.412, i64 1
  %record.415 = load i64, ptr %record.414
  %record.416 = getelementptr i64, ptr %record.412, i64 2
  %record.417 = load i64, ptr %record.416
  call void @pruv_region_push_v1(ptr %regions, ptr %record.413, i64 %record.417, i64 24, i64 0)
  br label %record.418.start
record.418.start:
  br label %record.418.loop
record.418.loop:
  %record.418.i = phi i64 [ 0, %record.418.start ], [ %record.418.next, %record.418.latch ]
  %record.419 = icmp eq i64 %record.418.i, %record.415
  br i1 %record.419, label %record.418.done, label %record.418.item
record.418.item:
  %record.420 = getelementptr { ptr, i64, i64 }, ptr %record.413, i64 %record.418.i
  %record.421 = load ptr, ptr %record.420
  %record.422 = getelementptr i64, ptr %record.420, i64 1
  %record.423 = load i64, ptr %record.422
  %record.424 = getelementptr i64, ptr %record.420, i64 2
  %record.425 = load i64, ptr %record.424
  call void @pruv_region_push_v1(ptr %regions, ptr %record.421, i64 %record.425, i64 1, i64 0)
  br label %record.418.latch
record.418.latch:
  %record.418.next = add i64 %record.418.i, 1
  br label %record.418.loop
record.418.done:
  %record.426 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.427 = load ptr, ptr %record.426
  %record.428 = getelementptr i64, ptr %record.426, i64 1
  %record.429 = load i64, ptr %record.428
  %record.430 = getelementptr i64, ptr %record.426, i64 2
  %record.431 = load i64, ptr %record.430
  call void @pruv_region_push_v1(ptr %regions, ptr %record.427, i64 %record.431, i64 24, i64 0)
  br label %record.432.start
record.432.start:
  br label %record.432.loop
record.432.loop:
  %record.432.i = phi i64 [ 0, %record.432.start ], [ %record.432.next, %record.432.latch ]
  %record.433 = icmp eq i64 %record.432.i, %record.429
  br i1 %record.433, label %record.432.done, label %record.432.item
record.432.item:
  %record.434 = getelementptr %pruv_t_Inner, ptr %record.427, i64 %record.432.i
  %record.435 = getelementptr %pruv_t_Inner, ptr %record.434, i32 0, i32 0
  %record.436 = load ptr, ptr %record.435
  %record.437 = getelementptr i64, ptr %record.435, i64 1
  %record.438 = load i64, ptr %record.437
  %record.439 = getelementptr i64, ptr %record.435, i64 2
  %record.440 = load i64, ptr %record.439
  call void @pruv_region_push_v1(ptr %regions, ptr %record.436, i64 %record.440, i64 8, i64 0)
  br label %record.432.latch
record.432.latch:
  %record.432.next = add i64 %record.432.i, 1
  br label %record.432.loop
record.432.done:
  %record.441 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.442 = icmp eq i32 %record.441, 0
  br i1 %record.442, label %record.443.ok, label %record.443.bad
record.443.bad:
  call void @pruv_panic_requires(ptr @.str.1, ptr @.str.2)
  unreachable
record.443.ok:
  %r = call i64 @read__pruv_body(ptr %a.e)
  ret i64 %r
}

define i64 @pruv_abi_read__typed(ptr %a.e) alwaysinline {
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
  %record.15 = load i64, ptr %record.14
  %record.16 = icmp ult i64 %record.15, 2
  br i1 %record.16, label %record.17.ok, label %record.17.bad
record.17.bad:
  call void @pruv_panic_repr(i64 %record.15, ptr @.str.0)
  unreachable
record.17.ok:
  %record.18 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.19 = load i8, ptr %record.18
  %record.20 = zext i8 %record.19 to i64
  %record.21 = icmp ult i64 %record.20, 2
  br i1 %record.21, label %record.22.ok, label %record.22.bad
record.22.bad:
  call void @pruv_panic_repr(i64 %record.20, ptr @.str.0)
  unreachable
record.22.ok:
  %record.24 = icmp eq i64 %record.20, 1
  br i1 %record.24, label %record.23.active, label %record.23.done
record.23.active:
  %record.25 = getelementptr i8, ptr %record.18, i64 8
  br label %record.23.done
record.23.done:
  %record.26 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.27 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.28 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.29 = load i8, ptr %record.28
  %record.30 = zext i8 %record.29 to i64
  %record.31 = icmp ult i64 %record.30, 2
  br i1 %record.31, label %record.32.ok, label %record.32.bad
record.32.bad:
  call void @pruv_panic_repr(i64 %record.30, ptr @.str.0)
  unreachable
record.32.ok:
  %record.34 = icmp eq i64 %record.30, 1
  br i1 %record.34, label %record.33.active, label %record.33.done
record.33.active:
  %record.35 = getelementptr i8, ptr %record.28, i64 8
  %record.36 = getelementptr %pruv_t_Inner, ptr %record.35, i32 0, i32 0
  br label %record.33.done
record.33.done:
  %record.37 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.38 = load i8, ptr %record.37
  %record.39 = zext i8 %record.38 to i64
  %record.40 = icmp ult i64 %record.39, 2
  br i1 %record.40, label %record.41.ok, label %record.41.bad
record.41.bad:
  call void @pruv_panic_repr(i64 %record.39, ptr @.str.0)
  unreachable
record.41.ok:
  %record.43 = icmp eq i64 %record.39, 1
  br i1 %record.43, label %record.42.active, label %record.42.done
record.42.active:
  %record.44 = getelementptr i8, ptr %record.37, i64 8
  br label %record.42.done
record.42.done:
  %record.45 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.46 = load i8, ptr %record.45
  %record.47 = zext i8 %record.46 to i64
  %record.48 = icmp ult i64 %record.47, 2
  br i1 %record.48, label %record.49.ok, label %record.49.bad
record.49.bad:
  call void @pruv_panic_repr(i64 %record.47, ptr @.str.0)
  unreachable
record.49.ok:
  %record.51 = icmp eq i64 %record.47, 1
  br i1 %record.51, label %record.50.active, label %record.50.done
record.50.active:
  %record.52 = getelementptr i8, ptr %record.45, i64 1
  br label %record.50.done
record.50.done:
  %record.53 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.54 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.55 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.56 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.57 = load i64, ptr %record.56
  %record.59 = icmp eq i64 %record.57, 1
  br i1 %record.59, label %record.58.active, label %record.58.done
record.58.active:
  %record.60 = getelementptr %pruv_v_EventKind__Text, ptr %record.56, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.60, i64 1, i64 1)
  %record.61 = load ptr, ptr %record.60
  %record.62 = getelementptr i64, ptr %record.60, i64 1
  %record.63 = load i64, ptr %record.62
  br label %record.58.done
record.58.done:
  %record.64 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.65 = load i64, ptr %record.64
  %record.66 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.67 = load i8, ptr %record.66
  %record.68 = zext i8 %record.67 to i64
  %record.70 = icmp eq i64 %record.68, 1
  br i1 %record.70, label %record.69.active, label %record.69.done
record.69.active:
  %record.71 = getelementptr i8, ptr %record.66, i64 8
  br label %record.69.done
record.69.done:
  %record.72 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.72, i64 1, i64 1)
  %record.73 = load ptr, ptr %record.72
  %record.74 = getelementptr i64, ptr %record.72, i64 1
  %record.75 = load i64, ptr %record.74
  %record.76 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.76, i64 8, i64 8)
  %record.77 = load ptr, ptr %record.76
  %record.78 = getelementptr i64, ptr %record.76, i64 1
  %record.79 = load i64, ptr %record.78
  %record.80 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.81 = load i8, ptr %record.80
  %record.82 = zext i8 %record.81 to i64
  %record.84 = icmp eq i64 %record.82, 1
  br i1 %record.84, label %record.83.active, label %record.83.done
record.83.active:
  %record.85 = getelementptr i8, ptr %record.80, i64 8
  %record.86 = getelementptr %pruv_t_Inner, ptr %record.85, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.86, i64 8, i64 8)
  %record.87 = load ptr, ptr %record.86
  %record.88 = getelementptr i64, ptr %record.86, i64 1
  %record.89 = load i64, ptr %record.88
  br label %record.83.done
record.83.done:
  %record.90 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.91 = load i8, ptr %record.90
  %record.92 = zext i8 %record.91 to i64
  %record.94 = icmp eq i64 %record.92, 1
  br i1 %record.94, label %record.93.active, label %record.93.done
record.93.active:
  %record.95 = getelementptr i8, ptr %record.90, i64 8
  call void @pruv_owned_check_v1(ptr %record.95, i64 1, i64 1)
  %record.96 = load ptr, ptr %record.95
  %record.97 = getelementptr i64, ptr %record.95, i64 1
  %record.98 = load i64, ptr %record.97
  br label %record.93.done
record.93.done:
  %record.99 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.100 = load i8, ptr %record.99
  %record.101 = zext i8 %record.100 to i64
  %record.103 = icmp eq i64 %record.101, 1
  br i1 %record.103, label %record.102.active, label %record.102.done
record.102.active:
  %record.104 = getelementptr i8, ptr %record.99, i64 1
  br label %record.102.done
record.102.done:
  %record.105 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.105, i64 1, i64 1)
  %record.106 = load ptr, ptr %record.105
  %record.107 = getelementptr i64, ptr %record.105, i64 1
  %record.108 = load i64, ptr %record.107
  %record.109 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.109, i64 24, i64 8)
  %record.110 = load ptr, ptr %record.109
  %record.111 = getelementptr i64, ptr %record.109, i64 1
  %record.112 = load i64, ptr %record.111
  %record.113 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.113, i64 24, i64 8)
  %record.114 = load ptr, ptr %record.113
  %record.115 = getelementptr i64, ptr %record.113, i64 1
  %record.116 = load i64, ptr %record.115
  %record.117 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.118 = load i64, ptr %record.117
  %record.120 = icmp eq i64 %record.118, 1
  br i1 %record.120, label %record.119.active, label %record.119.done
record.119.active:
  %record.121 = getelementptr %pruv_v_EventKind__Text, ptr %record.117, i32 0, i32 1
  %record.122 = load ptr, ptr %record.121
  %record.123 = getelementptr i64, ptr %record.121, i64 1
  %record.124 = load i64, ptr %record.123
  br label %record.119.done
record.119.done:
  %record.125 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.126 = load i64, ptr %record.125
  %record.127 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.128 = load i8, ptr %record.127
  %record.129 = zext i8 %record.128 to i64
  %record.131 = icmp eq i64 %record.129, 1
  br i1 %record.131, label %record.130.active, label %record.130.done
record.130.active:
  %record.132 = getelementptr i8, ptr %record.127, i64 8
  br label %record.130.done
record.130.done:
  %record.133 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.134 = load ptr, ptr %record.133
  %record.135 = getelementptr i64, ptr %record.133, i64 1
  %record.136 = load i64, ptr %record.135
  %record.137 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.138 = load ptr, ptr %record.137
  %record.139 = getelementptr i64, ptr %record.137, i64 1
  %record.140 = load i64, ptr %record.139
  %record.141 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.142 = load i8, ptr %record.141
  %record.143 = zext i8 %record.142 to i64
  %record.145 = icmp eq i64 %record.143, 1
  br i1 %record.145, label %record.144.active, label %record.144.done
record.144.active:
  %record.146 = getelementptr i8, ptr %record.141, i64 8
  %record.147 = getelementptr %pruv_t_Inner, ptr %record.146, i32 0, i32 0
  %record.148 = load ptr, ptr %record.147
  %record.149 = getelementptr i64, ptr %record.147, i64 1
  %record.150 = load i64, ptr %record.149
  br label %record.144.done
record.144.done:
  %record.151 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.152 = load i8, ptr %record.151
  %record.153 = zext i8 %record.152 to i64
  %record.155 = icmp eq i64 %record.153, 1
  br i1 %record.155, label %record.154.active, label %record.154.done
record.154.active:
  %record.156 = getelementptr i8, ptr %record.151, i64 8
  %record.157 = load ptr, ptr %record.156
  %record.158 = getelementptr i64, ptr %record.156, i64 1
  %record.159 = load i64, ptr %record.158
  br label %record.154.done
record.154.done:
  %record.160 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.161 = load i8, ptr %record.160
  %record.162 = zext i8 %record.161 to i64
  %record.164 = icmp eq i64 %record.162, 1
  br i1 %record.164, label %record.163.active, label %record.163.done
record.163.active:
  %record.165 = getelementptr i8, ptr %record.160, i64 1
  br label %record.163.done
record.163.done:
  %record.166 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.167 = load ptr, ptr %record.166
  %record.168 = getelementptr i64, ptr %record.166, i64 1
  %record.169 = load i64, ptr %record.168
  %record.170 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.171 = load ptr, ptr %record.170
  %record.172 = getelementptr i64, ptr %record.170, i64 1
  %record.173 = load i64, ptr %record.172
  br label %record.174.start
record.174.start:
  br label %record.174.loop
record.174.loop:
  %record.174.i = phi i64 [ 0, %record.174.start ], [ %record.174.next, %record.174.latch ]
  %record.175 = icmp eq i64 %record.174.i, %record.173
  br i1 %record.175, label %record.174.done, label %record.174.item
record.174.item:
  %record.176 = getelementptr { ptr, i64, i64 }, ptr %record.171, i64 %record.174.i
  call void @pruv_owned_check_v1(ptr %record.176, i64 1, i64 1)
  %record.177 = load ptr, ptr %record.176
  %record.178 = getelementptr i64, ptr %record.176, i64 1
  %record.179 = load i64, ptr %record.178
  %record.180 = load ptr, ptr %record.176
  %record.181 = getelementptr i64, ptr %record.176, i64 1
  %record.182 = load i64, ptr %record.181
  br label %record.174.latch
record.174.latch:
  %record.174.next = add i64 %record.174.i, 1
  br label %record.174.loop
record.174.done:
  %record.183 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.184 = load ptr, ptr %record.183
  %record.185 = getelementptr i64, ptr %record.183, i64 1
  %record.186 = load i64, ptr %record.185
  br label %record.187.start
record.187.start:
  br label %record.187.loop
record.187.loop:
  %record.187.i = phi i64 [ 0, %record.187.start ], [ %record.187.next, %record.187.latch ]
  %record.188 = icmp eq i64 %record.187.i, %record.186
  br i1 %record.188, label %record.187.done, label %record.187.item
record.187.item:
  %record.189 = getelementptr %pruv_t_Inner, ptr %record.184, i64 %record.187.i
  %record.190 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.191 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.191, i64 8, i64 8)
  %record.192 = load ptr, ptr %record.191
  %record.193 = getelementptr i64, ptr %record.191, i64 1
  %record.194 = load i64, ptr %record.193
  %record.195 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.196 = load ptr, ptr %record.195
  %record.197 = getelementptr i64, ptr %record.195, i64 1
  %record.198 = load i64, ptr %record.197
  br label %record.187.latch
record.187.latch:
  %record.187.next = add i64 %record.187.i, 1
  br label %record.187.loop
record.187.done:
  %record.199 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.200 = load i64, ptr %record.199
  %record.202 = icmp eq i64 %record.200, 1
  br i1 %record.202, label %record.201.active, label %record.201.done
record.201.active:
  %record.203 = getelementptr %pruv_v_EventKind__Text, ptr %record.199, i32 0, i32 1
  %record.204 = load ptr, ptr %record.203
  %record.205 = getelementptr i64, ptr %record.203, i64 1
  %record.206 = load i64, ptr %record.205
  br label %record.201.done
record.201.done:
  %record.207 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.208 = load i64, ptr %record.207
  %record.209 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.210 = load i8, ptr %record.209
  %record.211 = zext i8 %record.210 to i64
  %record.213 = icmp eq i64 %record.211, 1
  br i1 %record.213, label %record.212.active, label %record.212.done
record.212.active:
  %record.214 = getelementptr i8, ptr %record.209, i64 8
  br label %record.212.done
record.212.done:
  %record.215 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.216 = load ptr, ptr %record.215
  %record.217 = getelementptr i64, ptr %record.215, i64 1
  %record.218 = load i64, ptr %record.217
  %record.219 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.220 = load ptr, ptr %record.219
  %record.221 = getelementptr i64, ptr %record.219, i64 1
  %record.222 = load i64, ptr %record.221
  %record.223 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.224 = load i8, ptr %record.223
  %record.225 = zext i8 %record.224 to i64
  %record.227 = icmp eq i64 %record.225, 1
  br i1 %record.227, label %record.226.active, label %record.226.done
record.226.active:
  %record.228 = getelementptr i8, ptr %record.223, i64 8
  %record.229 = getelementptr %pruv_t_Inner, ptr %record.228, i32 0, i32 0
  %record.230 = load ptr, ptr %record.229
  %record.231 = getelementptr i64, ptr %record.229, i64 1
  %record.232 = load i64, ptr %record.231
  br label %record.226.done
record.226.done:
  %record.233 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.234 = load i8, ptr %record.233
  %record.235 = zext i8 %record.234 to i64
  %record.237 = icmp eq i64 %record.235, 1
  br i1 %record.237, label %record.236.active, label %record.236.done
record.236.active:
  %record.238 = getelementptr i8, ptr %record.233, i64 8
  %record.239 = load ptr, ptr %record.238
  %record.240 = getelementptr i64, ptr %record.238, i64 1
  %record.241 = load i64, ptr %record.240
  br label %record.236.done
record.236.done:
  %record.242 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.243 = load i8, ptr %record.242
  %record.244 = zext i8 %record.243 to i64
  %record.246 = icmp eq i64 %record.244, 1
  br i1 %record.246, label %record.245.active, label %record.245.done
record.245.active:
  %record.247 = getelementptr i8, ptr %record.242, i64 1
  call void @pruv_check_bool(ptr %record.247, i64 1)
  br label %record.245.done
record.245.done:
  %record.248 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.249 = load ptr, ptr %record.248
  %record.250 = getelementptr i64, ptr %record.248, i64 1
  %record.251 = load i64, ptr %record.250
  call void @pruv_check_bool(ptr %record.249, i64 %record.251)
  %record.252 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.253 = load ptr, ptr %record.252
  %record.254 = getelementptr i64, ptr %record.252, i64 1
  %record.255 = load i64, ptr %record.254
  br label %record.256.start
record.256.start:
  br label %record.256.loop
record.256.loop:
  %record.256.i = phi i64 [ 0, %record.256.start ], [ %record.256.next, %record.256.latch ]
  %record.257 = icmp eq i64 %record.256.i, %record.255
  br i1 %record.257, label %record.256.done, label %record.256.item
record.256.item:
  %record.258 = getelementptr { ptr, i64, i64 }, ptr %record.253, i64 %record.256.i
  %record.259 = load ptr, ptr %record.258
  %record.260 = getelementptr i64, ptr %record.258, i64 1
  %record.261 = load i64, ptr %record.260
  br label %record.256.latch
record.256.latch:
  %record.256.next = add i64 %record.256.i, 1
  br label %record.256.loop
record.256.done:
  %record.262 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.263 = load ptr, ptr %record.262
  %record.264 = getelementptr i64, ptr %record.262, i64 1
  %record.265 = load i64, ptr %record.264
  br label %record.266.start
record.266.start:
  br label %record.266.loop
record.266.loop:
  %record.266.i = phi i64 [ 0, %record.266.start ], [ %record.266.next, %record.266.latch ]
  %record.267 = icmp eq i64 %record.266.i, %record.265
  br i1 %record.267, label %record.266.done, label %record.266.item
record.266.item:
  %record.268 = getelementptr %pruv_t_Inner, ptr %record.263, i64 %record.266.i
  %record.269 = getelementptr %pruv_t_Inner, ptr %record.268, i32 0, i32 0
  %record.270 = load ptr, ptr %record.269
  %record.271 = getelementptr i64, ptr %record.269, i64 1
  %record.272 = load i64, ptr %record.271
  br label %record.266.latch
record.266.latch:
  %record.266.next = add i64 %record.266.i, 1
  br label %record.266.loop
record.266.done:
  %record.273 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.274 = load i64, ptr %record.273
  %record.276 = icmp eq i64 %record.274, 1
  br i1 %record.276, label %record.275.active, label %record.275.done
record.275.active:
  %record.277 = getelementptr %pruv_v_EventKind__Text, ptr %record.273, i32 0, i32 1
  %record.278 = load ptr, ptr %record.277
  %record.279 = getelementptr i64, ptr %record.277, i64 1
  %record.280 = load i64, ptr %record.279
  call void @pruv_check_utf8(ptr %record.278, i64 %record.280)
  br label %record.275.done
record.275.done:
  %record.281 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.282 = load i64, ptr %record.281
  %record.283 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.284 = load i8, ptr %record.283
  %record.285 = zext i8 %record.284 to i64
  %record.287 = icmp eq i64 %record.285, 1
  br i1 %record.287, label %record.286.active, label %record.286.done
record.286.active:
  %record.288 = getelementptr i8, ptr %record.283, i64 8
  br label %record.286.done
record.286.done:
  %record.289 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.290 = load ptr, ptr %record.289
  %record.291 = getelementptr i64, ptr %record.289, i64 1
  %record.292 = load i64, ptr %record.291
  call void @pruv_check_utf8(ptr %record.290, i64 %record.292)
  %record.293 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.294 = load ptr, ptr %record.293
  %record.295 = getelementptr i64, ptr %record.293, i64 1
  %record.296 = load i64, ptr %record.295
  %record.297 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.298 = load i8, ptr %record.297
  %record.299 = zext i8 %record.298 to i64
  %record.301 = icmp eq i64 %record.299, 1
  br i1 %record.301, label %record.300.active, label %record.300.done
record.300.active:
  %record.302 = getelementptr i8, ptr %record.297, i64 8
  %record.303 = getelementptr %pruv_t_Inner, ptr %record.302, i32 0, i32 0
  %record.304 = load ptr, ptr %record.303
  %record.305 = getelementptr i64, ptr %record.303, i64 1
  %record.306 = load i64, ptr %record.305
  br label %record.300.done
record.300.done:
  %record.307 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.308 = load i8, ptr %record.307
  %record.309 = zext i8 %record.308 to i64
  %record.311 = icmp eq i64 %record.309, 1
  br i1 %record.311, label %record.310.active, label %record.310.done
record.310.active:
  %record.312 = getelementptr i8, ptr %record.307, i64 8
  %record.313 = load ptr, ptr %record.312
  %record.314 = getelementptr i64, ptr %record.312, i64 1
  %record.315 = load i64, ptr %record.314
  call void @pruv_check_utf8(ptr %record.313, i64 %record.315)
  br label %record.310.done
record.310.done:
  %record.316 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.317 = load i8, ptr %record.316
  %record.318 = zext i8 %record.317 to i64
  %record.320 = icmp eq i64 %record.318, 1
  br i1 %record.320, label %record.319.active, label %record.319.done
record.319.active:
  %record.321 = getelementptr i8, ptr %record.316, i64 1
  br label %record.319.done
record.319.done:
  %record.322 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.323 = load ptr, ptr %record.322
  %record.324 = getelementptr i64, ptr %record.322, i64 1
  %record.325 = load i64, ptr %record.324
  %record.326 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.327 = load ptr, ptr %record.326
  %record.328 = getelementptr i64, ptr %record.326, i64 1
  %record.329 = load i64, ptr %record.328
  br label %record.330.start
record.330.start:
  br label %record.330.loop
record.330.loop:
  %record.330.i = phi i64 [ 0, %record.330.start ], [ %record.330.next, %record.330.latch ]
  %record.331 = icmp eq i64 %record.330.i, %record.329
  br i1 %record.331, label %record.330.done, label %record.330.item
record.330.item:
  %record.332 = getelementptr { ptr, i64, i64 }, ptr %record.327, i64 %record.330.i
  %record.333 = load ptr, ptr %record.332
  %record.334 = getelementptr i64, ptr %record.332, i64 1
  %record.335 = load i64, ptr %record.334
  call void @pruv_check_utf8(ptr %record.333, i64 %record.335)
  br label %record.330.latch
record.330.latch:
  %record.330.next = add i64 %record.330.i, 1
  br label %record.330.loop
record.330.done:
  %record.336 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.337 = load ptr, ptr %record.336
  %record.338 = getelementptr i64, ptr %record.336, i64 1
  %record.339 = load i64, ptr %record.338
  br label %record.340.start
record.340.start:
  br label %record.340.loop
record.340.loop:
  %record.340.i = phi i64 [ 0, %record.340.start ], [ %record.340.next, %record.340.latch ]
  %record.341 = icmp eq i64 %record.340.i, %record.339
  br i1 %record.341, label %record.340.done, label %record.340.item
record.340.item:
  %record.342 = getelementptr %pruv_t_Inner, ptr %record.337, i64 %record.340.i
  %record.343 = getelementptr %pruv_t_Inner, ptr %record.342, i32 0, i32 0
  %record.344 = load ptr, ptr %record.343
  %record.345 = getelementptr i64, ptr %record.343, i64 1
  %record.346 = load i64, ptr %record.345
  br label %record.340.latch
record.340.latch:
  %record.340.next = add i64 %record.340.i, 1
  br label %record.340.loop
record.340.done:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  %record.347 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.348 = load i64, ptr %record.347
  %record.350 = icmp eq i64 %record.348, 1
  br i1 %record.350, label %record.349.active, label %record.349.done
record.349.active:
  %record.351 = getelementptr %pruv_v_EventKind__Text, ptr %record.347, i32 0, i32 1
  %record.352 = load ptr, ptr %record.351
  %record.353 = getelementptr i64, ptr %record.351, i64 1
  %record.354 = load i64, ptr %record.353
  %record.355 = getelementptr i64, ptr %record.351, i64 2
  %record.356 = load i64, ptr %record.355
  call void @pruv_region_push_v1(ptr %regions, ptr %record.352, i64 %record.356, i64 1, i64 0)
  br label %record.349.done
record.349.done:
  %record.357 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.358 = load i64, ptr %record.357
  %record.359 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.360 = load i8, ptr %record.359
  %record.361 = zext i8 %record.360 to i64
  %record.363 = icmp eq i64 %record.361, 1
  br i1 %record.363, label %record.362.active, label %record.362.done
record.362.active:
  %record.364 = getelementptr i8, ptr %record.359, i64 8
  br label %record.362.done
record.362.done:
  %record.365 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.366 = load ptr, ptr %record.365
  %record.367 = getelementptr i64, ptr %record.365, i64 1
  %record.368 = load i64, ptr %record.367
  %record.369 = getelementptr i64, ptr %record.365, i64 2
  %record.370 = load i64, ptr %record.369
  call void @pruv_region_push_v1(ptr %regions, ptr %record.366, i64 %record.370, i64 1, i64 0)
  %record.371 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.372 = load ptr, ptr %record.371
  %record.373 = getelementptr i64, ptr %record.371, i64 1
  %record.374 = load i64, ptr %record.373
  %record.375 = getelementptr i64, ptr %record.371, i64 2
  %record.376 = load i64, ptr %record.375
  call void @pruv_region_push_v1(ptr %regions, ptr %record.372, i64 %record.376, i64 8, i64 0)
  %record.377 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.378 = load i8, ptr %record.377
  %record.379 = zext i8 %record.378 to i64
  %record.381 = icmp eq i64 %record.379, 1
  br i1 %record.381, label %record.380.active, label %record.380.done
record.380.active:
  %record.382 = getelementptr i8, ptr %record.377, i64 8
  %record.383 = getelementptr %pruv_t_Inner, ptr %record.382, i32 0, i32 0
  %record.384 = load ptr, ptr %record.383
  %record.385 = getelementptr i64, ptr %record.383, i64 1
  %record.386 = load i64, ptr %record.385
  %record.387 = getelementptr i64, ptr %record.383, i64 2
  %record.388 = load i64, ptr %record.387
  call void @pruv_region_push_v1(ptr %regions, ptr %record.384, i64 %record.388, i64 8, i64 0)
  br label %record.380.done
record.380.done:
  %record.389 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.390 = load i8, ptr %record.389
  %record.391 = zext i8 %record.390 to i64
  %record.393 = icmp eq i64 %record.391, 1
  br i1 %record.393, label %record.392.active, label %record.392.done
record.392.active:
  %record.394 = getelementptr i8, ptr %record.389, i64 8
  %record.395 = load ptr, ptr %record.394
  %record.396 = getelementptr i64, ptr %record.394, i64 1
  %record.397 = load i64, ptr %record.396
  %record.398 = getelementptr i64, ptr %record.394, i64 2
  %record.399 = load i64, ptr %record.398
  call void @pruv_region_push_v1(ptr %regions, ptr %record.395, i64 %record.399, i64 1, i64 0)
  br label %record.392.done
record.392.done:
  %record.400 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.401 = load i8, ptr %record.400
  %record.402 = zext i8 %record.401 to i64
  %record.404 = icmp eq i64 %record.402, 1
  br i1 %record.404, label %record.403.active, label %record.403.done
record.403.active:
  %record.405 = getelementptr i8, ptr %record.400, i64 1
  br label %record.403.done
record.403.done:
  %record.406 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.407 = load ptr, ptr %record.406
  %record.408 = getelementptr i64, ptr %record.406, i64 1
  %record.409 = load i64, ptr %record.408
  %record.410 = getelementptr i64, ptr %record.406, i64 2
  %record.411 = load i64, ptr %record.410
  call void @pruv_region_push_v1(ptr %regions, ptr %record.407, i64 %record.411, i64 1, i64 0)
  %record.412 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.413 = load ptr, ptr %record.412
  %record.414 = getelementptr i64, ptr %record.412, i64 1
  %record.415 = load i64, ptr %record.414
  %record.416 = getelementptr i64, ptr %record.412, i64 2
  %record.417 = load i64, ptr %record.416
  call void @pruv_region_push_v1(ptr %regions, ptr %record.413, i64 %record.417, i64 24, i64 0)
  br label %record.418.start
record.418.start:
  br label %record.418.loop
record.418.loop:
  %record.418.i = phi i64 [ 0, %record.418.start ], [ %record.418.next, %record.418.latch ]
  %record.419 = icmp eq i64 %record.418.i, %record.415
  br i1 %record.419, label %record.418.done, label %record.418.item
record.418.item:
  %record.420 = getelementptr { ptr, i64, i64 }, ptr %record.413, i64 %record.418.i
  %record.421 = load ptr, ptr %record.420
  %record.422 = getelementptr i64, ptr %record.420, i64 1
  %record.423 = load i64, ptr %record.422
  %record.424 = getelementptr i64, ptr %record.420, i64 2
  %record.425 = load i64, ptr %record.424
  call void @pruv_region_push_v1(ptr %regions, ptr %record.421, i64 %record.425, i64 1, i64 0)
  br label %record.418.latch
record.418.latch:
  %record.418.next = add i64 %record.418.i, 1
  br label %record.418.loop
record.418.done:
  %record.426 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.427 = load ptr, ptr %record.426
  %record.428 = getelementptr i64, ptr %record.426, i64 1
  %record.429 = load i64, ptr %record.428
  %record.430 = getelementptr i64, ptr %record.426, i64 2
  %record.431 = load i64, ptr %record.430
  call void @pruv_region_push_v1(ptr %regions, ptr %record.427, i64 %record.431, i64 24, i64 0)
  br label %record.432.start
record.432.start:
  br label %record.432.loop
record.432.loop:
  %record.432.i = phi i64 [ 0, %record.432.start ], [ %record.432.next, %record.432.latch ]
  %record.433 = icmp eq i64 %record.432.i, %record.429
  br i1 %record.433, label %record.432.done, label %record.432.item
record.432.item:
  %record.434 = getelementptr %pruv_t_Inner, ptr %record.427, i64 %record.432.i
  %record.435 = getelementptr %pruv_t_Inner, ptr %record.434, i32 0, i32 0
  %record.436 = load ptr, ptr %record.435
  %record.437 = getelementptr i64, ptr %record.435, i64 1
  %record.438 = load i64, ptr %record.437
  %record.439 = getelementptr i64, ptr %record.435, i64 2
  %record.440 = load i64, ptr %record.439
  call void @pruv_region_push_v1(ptr %regions, ptr %record.436, i64 %record.440, i64 8, i64 0)
  br label %record.432.latch
record.432.latch:
  %record.432.next = add i64 %record.432.i, 1
  br label %record.432.loop
record.432.done:
  %record.441 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.442 = icmp eq i32 %record.441, 0
  br i1 %record.442, label %record.443.ok, label %record.443.bad
record.443.bad:
  call void @pruv_panic_requires(ptr @.str.1, ptr @.str.2)
  unreachable
record.443.ok:
  %r = call i64 @read__pruv_body(ptr %a.e)
  ret i64 %r
}

define internal void @keep__pruv_body(ptr %out, ptr %p.e) alwaysinline {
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
  %record.15 = load i64, ptr %record.14
  %record.16 = icmp ult i64 %record.15, 2
  br i1 %record.16, label %record.17.ok, label %record.17.bad
record.17.bad:
  call void @pruv_panic_repr(i64 %record.15, ptr @.str.0)
  unreachable
record.17.ok:
  %record.18 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.19 = load i8, ptr %record.18
  %record.20 = zext i8 %record.19 to i64
  %record.21 = icmp ult i64 %record.20, 2
  br i1 %record.21, label %record.22.ok, label %record.22.bad
record.22.bad:
  call void @pruv_panic_repr(i64 %record.20, ptr @.str.0)
  unreachable
record.22.ok:
  %record.24 = icmp eq i64 %record.20, 1
  br i1 %record.24, label %record.23.active, label %record.23.done
record.23.active:
  %record.25 = getelementptr i8, ptr %record.18, i64 8
  br label %record.23.done
record.23.done:
  %record.26 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.27 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.28 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.29 = load i8, ptr %record.28
  %record.30 = zext i8 %record.29 to i64
  %record.31 = icmp ult i64 %record.30, 2
  br i1 %record.31, label %record.32.ok, label %record.32.bad
record.32.bad:
  call void @pruv_panic_repr(i64 %record.30, ptr @.str.0)
  unreachable
record.32.ok:
  %record.34 = icmp eq i64 %record.30, 1
  br i1 %record.34, label %record.33.active, label %record.33.done
record.33.active:
  %record.35 = getelementptr i8, ptr %record.28, i64 8
  %record.36 = getelementptr %pruv_t_Inner, ptr %record.35, i32 0, i32 0
  br label %record.33.done
record.33.done:
  %record.37 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.38 = load i8, ptr %record.37
  %record.39 = zext i8 %record.38 to i64
  %record.40 = icmp ult i64 %record.39, 2
  br i1 %record.40, label %record.41.ok, label %record.41.bad
record.41.bad:
  call void @pruv_panic_repr(i64 %record.39, ptr @.str.0)
  unreachable
record.41.ok:
  %record.43 = icmp eq i64 %record.39, 1
  br i1 %record.43, label %record.42.active, label %record.42.done
record.42.active:
  %record.44 = getelementptr i8, ptr %record.37, i64 8
  br label %record.42.done
record.42.done:
  %record.45 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.46 = load i8, ptr %record.45
  %record.47 = zext i8 %record.46 to i64
  %record.48 = icmp ult i64 %record.47, 2
  br i1 %record.48, label %record.49.ok, label %record.49.bad
record.49.bad:
  call void @pruv_panic_repr(i64 %record.47, ptr @.str.0)
  unreachable
record.49.ok:
  %record.51 = icmp eq i64 %record.47, 1
  br i1 %record.51, label %record.50.active, label %record.50.done
record.50.active:
  %record.52 = getelementptr i8, ptr %record.45, i64 1
  br label %record.50.done
record.50.done:
  %record.53 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.54 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.55 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.56 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.57 = load i64, ptr %record.56
  %record.59 = icmp eq i64 %record.57, 1
  br i1 %record.59, label %record.58.active, label %record.58.done
record.58.active:
  %record.60 = getelementptr %pruv_v_EventKind__Text, ptr %record.56, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.60, i64 1, i64 1)
  %record.61 = load ptr, ptr %record.60
  %record.62 = getelementptr i64, ptr %record.60, i64 1
  %record.63 = load i64, ptr %record.62
  br label %record.58.done
record.58.done:
  %record.64 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.65 = load i64, ptr %record.64
  %record.66 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.67 = load i8, ptr %record.66
  %record.68 = zext i8 %record.67 to i64
  %record.70 = icmp eq i64 %record.68, 1
  br i1 %record.70, label %record.69.active, label %record.69.done
record.69.active:
  %record.71 = getelementptr i8, ptr %record.66, i64 8
  br label %record.69.done
record.69.done:
  %record.72 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.72, i64 1, i64 1)
  %record.73 = load ptr, ptr %record.72
  %record.74 = getelementptr i64, ptr %record.72, i64 1
  %record.75 = load i64, ptr %record.74
  %record.76 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.76, i64 8, i64 8)
  %record.77 = load ptr, ptr %record.76
  %record.78 = getelementptr i64, ptr %record.76, i64 1
  %record.79 = load i64, ptr %record.78
  %record.80 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.81 = load i8, ptr %record.80
  %record.82 = zext i8 %record.81 to i64
  %record.84 = icmp eq i64 %record.82, 1
  br i1 %record.84, label %record.83.active, label %record.83.done
record.83.active:
  %record.85 = getelementptr i8, ptr %record.80, i64 8
  %record.86 = getelementptr %pruv_t_Inner, ptr %record.85, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.86, i64 8, i64 8)
  %record.87 = load ptr, ptr %record.86
  %record.88 = getelementptr i64, ptr %record.86, i64 1
  %record.89 = load i64, ptr %record.88
  br label %record.83.done
record.83.done:
  %record.90 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.91 = load i8, ptr %record.90
  %record.92 = zext i8 %record.91 to i64
  %record.94 = icmp eq i64 %record.92, 1
  br i1 %record.94, label %record.93.active, label %record.93.done
record.93.active:
  %record.95 = getelementptr i8, ptr %record.90, i64 8
  call void @pruv_owned_check_v1(ptr %record.95, i64 1, i64 1)
  %record.96 = load ptr, ptr %record.95
  %record.97 = getelementptr i64, ptr %record.95, i64 1
  %record.98 = load i64, ptr %record.97
  br label %record.93.done
record.93.done:
  %record.99 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.100 = load i8, ptr %record.99
  %record.101 = zext i8 %record.100 to i64
  %record.103 = icmp eq i64 %record.101, 1
  br i1 %record.103, label %record.102.active, label %record.102.done
record.102.active:
  %record.104 = getelementptr i8, ptr %record.99, i64 1
  br label %record.102.done
record.102.done:
  %record.105 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.105, i64 1, i64 1)
  %record.106 = load ptr, ptr %record.105
  %record.107 = getelementptr i64, ptr %record.105, i64 1
  %record.108 = load i64, ptr %record.107
  %record.109 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.109, i64 24, i64 8)
  %record.110 = load ptr, ptr %record.109
  %record.111 = getelementptr i64, ptr %record.109, i64 1
  %record.112 = load i64, ptr %record.111
  %record.113 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.113, i64 24, i64 8)
  %record.114 = load ptr, ptr %record.113
  %record.115 = getelementptr i64, ptr %record.113, i64 1
  %record.116 = load i64, ptr %record.115
  %record.117 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.118 = load i64, ptr %record.117
  %record.120 = icmp eq i64 %record.118, 1
  br i1 %record.120, label %record.119.active, label %record.119.done
record.119.active:
  %record.121 = getelementptr %pruv_v_EventKind__Text, ptr %record.117, i32 0, i32 1
  %record.122 = load ptr, ptr %record.121
  %record.123 = getelementptr i64, ptr %record.121, i64 1
  %record.124 = load i64, ptr %record.123
  br label %record.119.done
record.119.done:
  %record.125 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.126 = load i64, ptr %record.125
  %record.127 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.128 = load i8, ptr %record.127
  %record.129 = zext i8 %record.128 to i64
  %record.131 = icmp eq i64 %record.129, 1
  br i1 %record.131, label %record.130.active, label %record.130.done
record.130.active:
  %record.132 = getelementptr i8, ptr %record.127, i64 8
  br label %record.130.done
record.130.done:
  %record.133 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.134 = load ptr, ptr %record.133
  %record.135 = getelementptr i64, ptr %record.133, i64 1
  %record.136 = load i64, ptr %record.135
  %record.137 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.138 = load ptr, ptr %record.137
  %record.139 = getelementptr i64, ptr %record.137, i64 1
  %record.140 = load i64, ptr %record.139
  %record.141 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.142 = load i8, ptr %record.141
  %record.143 = zext i8 %record.142 to i64
  %record.145 = icmp eq i64 %record.143, 1
  br i1 %record.145, label %record.144.active, label %record.144.done
record.144.active:
  %record.146 = getelementptr i8, ptr %record.141, i64 8
  %record.147 = getelementptr %pruv_t_Inner, ptr %record.146, i32 0, i32 0
  %record.148 = load ptr, ptr %record.147
  %record.149 = getelementptr i64, ptr %record.147, i64 1
  %record.150 = load i64, ptr %record.149
  br label %record.144.done
record.144.done:
  %record.151 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.152 = load i8, ptr %record.151
  %record.153 = zext i8 %record.152 to i64
  %record.155 = icmp eq i64 %record.153, 1
  br i1 %record.155, label %record.154.active, label %record.154.done
record.154.active:
  %record.156 = getelementptr i8, ptr %record.151, i64 8
  %record.157 = load ptr, ptr %record.156
  %record.158 = getelementptr i64, ptr %record.156, i64 1
  %record.159 = load i64, ptr %record.158
  br label %record.154.done
record.154.done:
  %record.160 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.161 = load i8, ptr %record.160
  %record.162 = zext i8 %record.161 to i64
  %record.164 = icmp eq i64 %record.162, 1
  br i1 %record.164, label %record.163.active, label %record.163.done
record.163.active:
  %record.165 = getelementptr i8, ptr %record.160, i64 1
  br label %record.163.done
record.163.done:
  %record.166 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.167 = load ptr, ptr %record.166
  %record.168 = getelementptr i64, ptr %record.166, i64 1
  %record.169 = load i64, ptr %record.168
  %record.170 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.171 = load ptr, ptr %record.170
  %record.172 = getelementptr i64, ptr %record.170, i64 1
  %record.173 = load i64, ptr %record.172
  br label %record.174.start
record.174.start:
  br label %record.174.loop
record.174.loop:
  %record.174.i = phi i64 [ 0, %record.174.start ], [ %record.174.next, %record.174.latch ]
  %record.175 = icmp eq i64 %record.174.i, %record.173
  br i1 %record.175, label %record.174.done, label %record.174.item
record.174.item:
  %record.176 = getelementptr { ptr, i64, i64 }, ptr %record.171, i64 %record.174.i
  call void @pruv_owned_check_v1(ptr %record.176, i64 1, i64 1)
  %record.177 = load ptr, ptr %record.176
  %record.178 = getelementptr i64, ptr %record.176, i64 1
  %record.179 = load i64, ptr %record.178
  %record.180 = load ptr, ptr %record.176
  %record.181 = getelementptr i64, ptr %record.176, i64 1
  %record.182 = load i64, ptr %record.181
  br label %record.174.latch
record.174.latch:
  %record.174.next = add i64 %record.174.i, 1
  br label %record.174.loop
record.174.done:
  %record.183 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.184 = load ptr, ptr %record.183
  %record.185 = getelementptr i64, ptr %record.183, i64 1
  %record.186 = load i64, ptr %record.185
  br label %record.187.start
record.187.start:
  br label %record.187.loop
record.187.loop:
  %record.187.i = phi i64 [ 0, %record.187.start ], [ %record.187.next, %record.187.latch ]
  %record.188 = icmp eq i64 %record.187.i, %record.186
  br i1 %record.188, label %record.187.done, label %record.187.item
record.187.item:
  %record.189 = getelementptr %pruv_t_Inner, ptr %record.184, i64 %record.187.i
  %record.190 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.191 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.191, i64 8, i64 8)
  %record.192 = load ptr, ptr %record.191
  %record.193 = getelementptr i64, ptr %record.191, i64 1
  %record.194 = load i64, ptr %record.193
  %record.195 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.196 = load ptr, ptr %record.195
  %record.197 = getelementptr i64, ptr %record.195, i64 1
  %record.198 = load i64, ptr %record.197
  br label %record.187.latch
record.187.latch:
  %record.187.next = add i64 %record.187.i, 1
  br label %record.187.loop
record.187.done:
  %record.199 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.200 = load i64, ptr %record.199
  %record.202 = icmp eq i64 %record.200, 1
  br i1 %record.202, label %record.201.active, label %record.201.done
record.201.active:
  %record.203 = getelementptr %pruv_v_EventKind__Text, ptr %record.199, i32 0, i32 1
  %record.204 = load ptr, ptr %record.203
  %record.205 = getelementptr i64, ptr %record.203, i64 1
  %record.206 = load i64, ptr %record.205
  br label %record.201.done
record.201.done:
  %record.207 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.208 = load i64, ptr %record.207
  %record.209 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.210 = load i8, ptr %record.209
  %record.211 = zext i8 %record.210 to i64
  %record.213 = icmp eq i64 %record.211, 1
  br i1 %record.213, label %record.212.active, label %record.212.done
record.212.active:
  %record.214 = getelementptr i8, ptr %record.209, i64 8
  br label %record.212.done
record.212.done:
  %record.215 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.216 = load ptr, ptr %record.215
  %record.217 = getelementptr i64, ptr %record.215, i64 1
  %record.218 = load i64, ptr %record.217
  %record.219 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.220 = load ptr, ptr %record.219
  %record.221 = getelementptr i64, ptr %record.219, i64 1
  %record.222 = load i64, ptr %record.221
  %record.223 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.224 = load i8, ptr %record.223
  %record.225 = zext i8 %record.224 to i64
  %record.227 = icmp eq i64 %record.225, 1
  br i1 %record.227, label %record.226.active, label %record.226.done
record.226.active:
  %record.228 = getelementptr i8, ptr %record.223, i64 8
  %record.229 = getelementptr %pruv_t_Inner, ptr %record.228, i32 0, i32 0
  %record.230 = load ptr, ptr %record.229
  %record.231 = getelementptr i64, ptr %record.229, i64 1
  %record.232 = load i64, ptr %record.231
  br label %record.226.done
record.226.done:
  %record.233 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.234 = load i8, ptr %record.233
  %record.235 = zext i8 %record.234 to i64
  %record.237 = icmp eq i64 %record.235, 1
  br i1 %record.237, label %record.236.active, label %record.236.done
record.236.active:
  %record.238 = getelementptr i8, ptr %record.233, i64 8
  %record.239 = load ptr, ptr %record.238
  %record.240 = getelementptr i64, ptr %record.238, i64 1
  %record.241 = load i64, ptr %record.240
  br label %record.236.done
record.236.done:
  %record.242 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.243 = load i8, ptr %record.242
  %record.244 = zext i8 %record.243 to i64
  %record.246 = icmp eq i64 %record.244, 1
  br i1 %record.246, label %record.245.active, label %record.245.done
record.245.active:
  %record.247 = getelementptr i8, ptr %record.242, i64 1
  call void @pruv_check_bool(ptr %record.247, i64 1)
  br label %record.245.done
record.245.done:
  %record.248 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.249 = load ptr, ptr %record.248
  %record.250 = getelementptr i64, ptr %record.248, i64 1
  %record.251 = load i64, ptr %record.250
  call void @pruv_check_bool(ptr %record.249, i64 %record.251)
  %record.252 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.253 = load ptr, ptr %record.252
  %record.254 = getelementptr i64, ptr %record.252, i64 1
  %record.255 = load i64, ptr %record.254
  br label %record.256.start
record.256.start:
  br label %record.256.loop
record.256.loop:
  %record.256.i = phi i64 [ 0, %record.256.start ], [ %record.256.next, %record.256.latch ]
  %record.257 = icmp eq i64 %record.256.i, %record.255
  br i1 %record.257, label %record.256.done, label %record.256.item
record.256.item:
  %record.258 = getelementptr { ptr, i64, i64 }, ptr %record.253, i64 %record.256.i
  %record.259 = load ptr, ptr %record.258
  %record.260 = getelementptr i64, ptr %record.258, i64 1
  %record.261 = load i64, ptr %record.260
  br label %record.256.latch
record.256.latch:
  %record.256.next = add i64 %record.256.i, 1
  br label %record.256.loop
record.256.done:
  %record.262 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.263 = load ptr, ptr %record.262
  %record.264 = getelementptr i64, ptr %record.262, i64 1
  %record.265 = load i64, ptr %record.264
  br label %record.266.start
record.266.start:
  br label %record.266.loop
record.266.loop:
  %record.266.i = phi i64 [ 0, %record.266.start ], [ %record.266.next, %record.266.latch ]
  %record.267 = icmp eq i64 %record.266.i, %record.265
  br i1 %record.267, label %record.266.done, label %record.266.item
record.266.item:
  %record.268 = getelementptr %pruv_t_Inner, ptr %record.263, i64 %record.266.i
  %record.269 = getelementptr %pruv_t_Inner, ptr %record.268, i32 0, i32 0
  %record.270 = load ptr, ptr %record.269
  %record.271 = getelementptr i64, ptr %record.269, i64 1
  %record.272 = load i64, ptr %record.271
  br label %record.266.latch
record.266.latch:
  %record.266.next = add i64 %record.266.i, 1
  br label %record.266.loop
record.266.done:
  %record.273 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.274 = load i64, ptr %record.273
  %record.276 = icmp eq i64 %record.274, 1
  br i1 %record.276, label %record.275.active, label %record.275.done
record.275.active:
  %record.277 = getelementptr %pruv_v_EventKind__Text, ptr %record.273, i32 0, i32 1
  %record.278 = load ptr, ptr %record.277
  %record.279 = getelementptr i64, ptr %record.277, i64 1
  %record.280 = load i64, ptr %record.279
  call void @pruv_check_utf8(ptr %record.278, i64 %record.280)
  br label %record.275.done
record.275.done:
  %record.281 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.282 = load i64, ptr %record.281
  %record.283 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.284 = load i8, ptr %record.283
  %record.285 = zext i8 %record.284 to i64
  %record.287 = icmp eq i64 %record.285, 1
  br i1 %record.287, label %record.286.active, label %record.286.done
record.286.active:
  %record.288 = getelementptr i8, ptr %record.283, i64 8
  br label %record.286.done
record.286.done:
  %record.289 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.290 = load ptr, ptr %record.289
  %record.291 = getelementptr i64, ptr %record.289, i64 1
  %record.292 = load i64, ptr %record.291
  call void @pruv_check_utf8(ptr %record.290, i64 %record.292)
  %record.293 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.294 = load ptr, ptr %record.293
  %record.295 = getelementptr i64, ptr %record.293, i64 1
  %record.296 = load i64, ptr %record.295
  %record.297 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.298 = load i8, ptr %record.297
  %record.299 = zext i8 %record.298 to i64
  %record.301 = icmp eq i64 %record.299, 1
  br i1 %record.301, label %record.300.active, label %record.300.done
record.300.active:
  %record.302 = getelementptr i8, ptr %record.297, i64 8
  %record.303 = getelementptr %pruv_t_Inner, ptr %record.302, i32 0, i32 0
  %record.304 = load ptr, ptr %record.303
  %record.305 = getelementptr i64, ptr %record.303, i64 1
  %record.306 = load i64, ptr %record.305
  br label %record.300.done
record.300.done:
  %record.307 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.308 = load i8, ptr %record.307
  %record.309 = zext i8 %record.308 to i64
  %record.311 = icmp eq i64 %record.309, 1
  br i1 %record.311, label %record.310.active, label %record.310.done
record.310.active:
  %record.312 = getelementptr i8, ptr %record.307, i64 8
  %record.313 = load ptr, ptr %record.312
  %record.314 = getelementptr i64, ptr %record.312, i64 1
  %record.315 = load i64, ptr %record.314
  call void @pruv_check_utf8(ptr %record.313, i64 %record.315)
  br label %record.310.done
record.310.done:
  %record.316 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.317 = load i8, ptr %record.316
  %record.318 = zext i8 %record.317 to i64
  %record.320 = icmp eq i64 %record.318, 1
  br i1 %record.320, label %record.319.active, label %record.319.done
record.319.active:
  %record.321 = getelementptr i8, ptr %record.316, i64 1
  br label %record.319.done
record.319.done:
  %record.322 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.323 = load ptr, ptr %record.322
  %record.324 = getelementptr i64, ptr %record.322, i64 1
  %record.325 = load i64, ptr %record.324
  %record.326 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.327 = load ptr, ptr %record.326
  %record.328 = getelementptr i64, ptr %record.326, i64 1
  %record.329 = load i64, ptr %record.328
  br label %record.330.start
record.330.start:
  br label %record.330.loop
record.330.loop:
  %record.330.i = phi i64 [ 0, %record.330.start ], [ %record.330.next, %record.330.latch ]
  %record.331 = icmp eq i64 %record.330.i, %record.329
  br i1 %record.331, label %record.330.done, label %record.330.item
record.330.item:
  %record.332 = getelementptr { ptr, i64, i64 }, ptr %record.327, i64 %record.330.i
  %record.333 = load ptr, ptr %record.332
  %record.334 = getelementptr i64, ptr %record.332, i64 1
  %record.335 = load i64, ptr %record.334
  call void @pruv_check_utf8(ptr %record.333, i64 %record.335)
  br label %record.330.latch
record.330.latch:
  %record.330.next = add i64 %record.330.i, 1
  br label %record.330.loop
record.330.done:
  %record.336 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.337 = load ptr, ptr %record.336
  %record.338 = getelementptr i64, ptr %record.336, i64 1
  %record.339 = load i64, ptr %record.338
  br label %record.340.start
record.340.start:
  br label %record.340.loop
record.340.loop:
  %record.340.i = phi i64 [ 0, %record.340.start ], [ %record.340.next, %record.340.latch ]
  %record.341 = icmp eq i64 %record.340.i, %record.339
  br i1 %record.341, label %record.340.done, label %record.340.item
record.340.item:
  %record.342 = getelementptr %pruv_t_Inner, ptr %record.337, i64 %record.340.i
  %record.343 = getelementptr %pruv_t_Inner, ptr %record.342, i32 0, i32 0
  %record.344 = load ptr, ptr %record.343
  %record.345 = getelementptr i64, ptr %record.343, i64 1
  %record.346 = load i64, ptr %record.345
  br label %record.340.latch
record.340.latch:
  %record.340.next = add i64 %record.340.i, 1
  br label %record.340.loop
record.340.done:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  call void @pruv_region_push_v1(ptr %regions, ptr %out, i64 248, i64 1, i64 1)
  %record.347 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.348 = load i64, ptr %record.347
  %record.350 = icmp eq i64 %record.348, 1
  br i1 %record.350, label %record.349.active, label %record.349.done
record.349.active:
  %record.351 = getelementptr %pruv_v_EventKind__Text, ptr %record.347, i32 0, i32 1
  %record.352 = load ptr, ptr %record.351
  %record.353 = getelementptr i64, ptr %record.351, i64 1
  %record.354 = load i64, ptr %record.353
  %record.355 = getelementptr i64, ptr %record.351, i64 2
  %record.356 = load i64, ptr %record.355
  call void @pruv_region_push_v1(ptr %regions, ptr %record.352, i64 %record.356, i64 1, i64 0)
  br label %record.349.done
record.349.done:
  %record.357 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.358 = load i64, ptr %record.357
  %record.359 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.360 = load i8, ptr %record.359
  %record.361 = zext i8 %record.360 to i64
  %record.363 = icmp eq i64 %record.361, 1
  br i1 %record.363, label %record.362.active, label %record.362.done
record.362.active:
  %record.364 = getelementptr i8, ptr %record.359, i64 8
  br label %record.362.done
record.362.done:
  %record.365 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.366 = load ptr, ptr %record.365
  %record.367 = getelementptr i64, ptr %record.365, i64 1
  %record.368 = load i64, ptr %record.367
  %record.369 = getelementptr i64, ptr %record.365, i64 2
  %record.370 = load i64, ptr %record.369
  call void @pruv_region_push_v1(ptr %regions, ptr %record.366, i64 %record.370, i64 1, i64 0)
  %record.371 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.372 = load ptr, ptr %record.371
  %record.373 = getelementptr i64, ptr %record.371, i64 1
  %record.374 = load i64, ptr %record.373
  %record.375 = getelementptr i64, ptr %record.371, i64 2
  %record.376 = load i64, ptr %record.375
  call void @pruv_region_push_v1(ptr %regions, ptr %record.372, i64 %record.376, i64 8, i64 0)
  %record.377 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.378 = load i8, ptr %record.377
  %record.379 = zext i8 %record.378 to i64
  %record.381 = icmp eq i64 %record.379, 1
  br i1 %record.381, label %record.380.active, label %record.380.done
record.380.active:
  %record.382 = getelementptr i8, ptr %record.377, i64 8
  %record.383 = getelementptr %pruv_t_Inner, ptr %record.382, i32 0, i32 0
  %record.384 = load ptr, ptr %record.383
  %record.385 = getelementptr i64, ptr %record.383, i64 1
  %record.386 = load i64, ptr %record.385
  %record.387 = getelementptr i64, ptr %record.383, i64 2
  %record.388 = load i64, ptr %record.387
  call void @pruv_region_push_v1(ptr %regions, ptr %record.384, i64 %record.388, i64 8, i64 0)
  br label %record.380.done
record.380.done:
  %record.389 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.390 = load i8, ptr %record.389
  %record.391 = zext i8 %record.390 to i64
  %record.393 = icmp eq i64 %record.391, 1
  br i1 %record.393, label %record.392.active, label %record.392.done
record.392.active:
  %record.394 = getelementptr i8, ptr %record.389, i64 8
  %record.395 = load ptr, ptr %record.394
  %record.396 = getelementptr i64, ptr %record.394, i64 1
  %record.397 = load i64, ptr %record.396
  %record.398 = getelementptr i64, ptr %record.394, i64 2
  %record.399 = load i64, ptr %record.398
  call void @pruv_region_push_v1(ptr %regions, ptr %record.395, i64 %record.399, i64 1, i64 0)
  br label %record.392.done
record.392.done:
  %record.400 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.401 = load i8, ptr %record.400
  %record.402 = zext i8 %record.401 to i64
  %record.404 = icmp eq i64 %record.402, 1
  br i1 %record.404, label %record.403.active, label %record.403.done
record.403.active:
  %record.405 = getelementptr i8, ptr %record.400, i64 1
  br label %record.403.done
record.403.done:
  %record.406 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.407 = load ptr, ptr %record.406
  %record.408 = getelementptr i64, ptr %record.406, i64 1
  %record.409 = load i64, ptr %record.408
  %record.410 = getelementptr i64, ptr %record.406, i64 2
  %record.411 = load i64, ptr %record.410
  call void @pruv_region_push_v1(ptr %regions, ptr %record.407, i64 %record.411, i64 1, i64 0)
  %record.412 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.413 = load ptr, ptr %record.412
  %record.414 = getelementptr i64, ptr %record.412, i64 1
  %record.415 = load i64, ptr %record.414
  %record.416 = getelementptr i64, ptr %record.412, i64 2
  %record.417 = load i64, ptr %record.416
  call void @pruv_region_push_v1(ptr %regions, ptr %record.413, i64 %record.417, i64 24, i64 0)
  br label %record.418.start
record.418.start:
  br label %record.418.loop
record.418.loop:
  %record.418.i = phi i64 [ 0, %record.418.start ], [ %record.418.next, %record.418.latch ]
  %record.419 = icmp eq i64 %record.418.i, %record.415
  br i1 %record.419, label %record.418.done, label %record.418.item
record.418.item:
  %record.420 = getelementptr { ptr, i64, i64 }, ptr %record.413, i64 %record.418.i
  %record.421 = load ptr, ptr %record.420
  %record.422 = getelementptr i64, ptr %record.420, i64 1
  %record.423 = load i64, ptr %record.422
  %record.424 = getelementptr i64, ptr %record.420, i64 2
  %record.425 = load i64, ptr %record.424
  call void @pruv_region_push_v1(ptr %regions, ptr %record.421, i64 %record.425, i64 1, i64 0)
  br label %record.418.latch
record.418.latch:
  %record.418.next = add i64 %record.418.i, 1
  br label %record.418.loop
record.418.done:
  %record.426 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.427 = load ptr, ptr %record.426
  %record.428 = getelementptr i64, ptr %record.426, i64 1
  %record.429 = load i64, ptr %record.428
  %record.430 = getelementptr i64, ptr %record.426, i64 2
  %record.431 = load i64, ptr %record.430
  call void @pruv_region_push_v1(ptr %regions, ptr %record.427, i64 %record.431, i64 24, i64 0)
  br label %record.432.start
record.432.start:
  br label %record.432.loop
record.432.loop:
  %record.432.i = phi i64 [ 0, %record.432.start ], [ %record.432.next, %record.432.latch ]
  %record.433 = icmp eq i64 %record.432.i, %record.429
  br i1 %record.433, label %record.432.done, label %record.432.item
record.432.item:
  %record.434 = getelementptr %pruv_t_Inner, ptr %record.427, i64 %record.432.i
  %record.435 = getelementptr %pruv_t_Inner, ptr %record.434, i32 0, i32 0
  %record.436 = load ptr, ptr %record.435
  %record.437 = getelementptr i64, ptr %record.435, i64 1
  %record.438 = load i64, ptr %record.437
  %record.439 = getelementptr i64, ptr %record.435, i64 2
  %record.440 = load i64, ptr %record.439
  call void @pruv_region_push_v1(ptr %regions, ptr %record.436, i64 %record.440, i64 8, i64 0)
  br label %record.432.latch
record.432.latch:
  %record.432.next = add i64 %record.432.i, 1
  br label %record.432.loop
record.432.done:
  %record.441 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.442 = icmp eq i32 %record.441, 0
  br i1 %record.442, label %record.443.ok, label %record.443.bad
record.443.bad:
  call void @pruv_panic_requires(ptr @.str.3, ptr @.str.2)
  unreachable
record.443.ok:
  %result.buf = alloca %pruv_t_Event
  call void @keep__pruv_body(ptr %result.buf, ptr %a.e)
  %result.value = load %pruv_t_Event, ptr %result.buf
  store %pruv_t_Event %result.value, ptr %out
  ret void
}

define void @pruv_abi_keep__typed(ptr %a.e, ptr %out) alwaysinline {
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
  %record.15 = load i64, ptr %record.14
  %record.16 = icmp ult i64 %record.15, 2
  br i1 %record.16, label %record.17.ok, label %record.17.bad
record.17.bad:
  call void @pruv_panic_repr(i64 %record.15, ptr @.str.0)
  unreachable
record.17.ok:
  %record.18 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.19 = load i8, ptr %record.18
  %record.20 = zext i8 %record.19 to i64
  %record.21 = icmp ult i64 %record.20, 2
  br i1 %record.21, label %record.22.ok, label %record.22.bad
record.22.bad:
  call void @pruv_panic_repr(i64 %record.20, ptr @.str.0)
  unreachable
record.22.ok:
  %record.24 = icmp eq i64 %record.20, 1
  br i1 %record.24, label %record.23.active, label %record.23.done
record.23.active:
  %record.25 = getelementptr i8, ptr %record.18, i64 8
  br label %record.23.done
record.23.done:
  %record.26 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.27 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.28 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.29 = load i8, ptr %record.28
  %record.30 = zext i8 %record.29 to i64
  %record.31 = icmp ult i64 %record.30, 2
  br i1 %record.31, label %record.32.ok, label %record.32.bad
record.32.bad:
  call void @pruv_panic_repr(i64 %record.30, ptr @.str.0)
  unreachable
record.32.ok:
  %record.34 = icmp eq i64 %record.30, 1
  br i1 %record.34, label %record.33.active, label %record.33.done
record.33.active:
  %record.35 = getelementptr i8, ptr %record.28, i64 8
  %record.36 = getelementptr %pruv_t_Inner, ptr %record.35, i32 0, i32 0
  br label %record.33.done
record.33.done:
  %record.37 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.38 = load i8, ptr %record.37
  %record.39 = zext i8 %record.38 to i64
  %record.40 = icmp ult i64 %record.39, 2
  br i1 %record.40, label %record.41.ok, label %record.41.bad
record.41.bad:
  call void @pruv_panic_repr(i64 %record.39, ptr @.str.0)
  unreachable
record.41.ok:
  %record.43 = icmp eq i64 %record.39, 1
  br i1 %record.43, label %record.42.active, label %record.42.done
record.42.active:
  %record.44 = getelementptr i8, ptr %record.37, i64 8
  br label %record.42.done
record.42.done:
  %record.45 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.46 = load i8, ptr %record.45
  %record.47 = zext i8 %record.46 to i64
  %record.48 = icmp ult i64 %record.47, 2
  br i1 %record.48, label %record.49.ok, label %record.49.bad
record.49.bad:
  call void @pruv_panic_repr(i64 %record.47, ptr @.str.0)
  unreachable
record.49.ok:
  %record.51 = icmp eq i64 %record.47, 1
  br i1 %record.51, label %record.50.active, label %record.50.done
record.50.active:
  %record.52 = getelementptr i8, ptr %record.45, i64 1
  br label %record.50.done
record.50.done:
  %record.53 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.54 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.55 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.56 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.57 = load i64, ptr %record.56
  %record.59 = icmp eq i64 %record.57, 1
  br i1 %record.59, label %record.58.active, label %record.58.done
record.58.active:
  %record.60 = getelementptr %pruv_v_EventKind__Text, ptr %record.56, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.60, i64 1, i64 1)
  %record.61 = load ptr, ptr %record.60
  %record.62 = getelementptr i64, ptr %record.60, i64 1
  %record.63 = load i64, ptr %record.62
  br label %record.58.done
record.58.done:
  %record.64 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.65 = load i64, ptr %record.64
  %record.66 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.67 = load i8, ptr %record.66
  %record.68 = zext i8 %record.67 to i64
  %record.70 = icmp eq i64 %record.68, 1
  br i1 %record.70, label %record.69.active, label %record.69.done
record.69.active:
  %record.71 = getelementptr i8, ptr %record.66, i64 8
  br label %record.69.done
record.69.done:
  %record.72 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.72, i64 1, i64 1)
  %record.73 = load ptr, ptr %record.72
  %record.74 = getelementptr i64, ptr %record.72, i64 1
  %record.75 = load i64, ptr %record.74
  %record.76 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.76, i64 8, i64 8)
  %record.77 = load ptr, ptr %record.76
  %record.78 = getelementptr i64, ptr %record.76, i64 1
  %record.79 = load i64, ptr %record.78
  %record.80 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.81 = load i8, ptr %record.80
  %record.82 = zext i8 %record.81 to i64
  %record.84 = icmp eq i64 %record.82, 1
  br i1 %record.84, label %record.83.active, label %record.83.done
record.83.active:
  %record.85 = getelementptr i8, ptr %record.80, i64 8
  %record.86 = getelementptr %pruv_t_Inner, ptr %record.85, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.86, i64 8, i64 8)
  %record.87 = load ptr, ptr %record.86
  %record.88 = getelementptr i64, ptr %record.86, i64 1
  %record.89 = load i64, ptr %record.88
  br label %record.83.done
record.83.done:
  %record.90 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.91 = load i8, ptr %record.90
  %record.92 = zext i8 %record.91 to i64
  %record.94 = icmp eq i64 %record.92, 1
  br i1 %record.94, label %record.93.active, label %record.93.done
record.93.active:
  %record.95 = getelementptr i8, ptr %record.90, i64 8
  call void @pruv_owned_check_v1(ptr %record.95, i64 1, i64 1)
  %record.96 = load ptr, ptr %record.95
  %record.97 = getelementptr i64, ptr %record.95, i64 1
  %record.98 = load i64, ptr %record.97
  br label %record.93.done
record.93.done:
  %record.99 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.100 = load i8, ptr %record.99
  %record.101 = zext i8 %record.100 to i64
  %record.103 = icmp eq i64 %record.101, 1
  br i1 %record.103, label %record.102.active, label %record.102.done
record.102.active:
  %record.104 = getelementptr i8, ptr %record.99, i64 1
  br label %record.102.done
record.102.done:
  %record.105 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.105, i64 1, i64 1)
  %record.106 = load ptr, ptr %record.105
  %record.107 = getelementptr i64, ptr %record.105, i64 1
  %record.108 = load i64, ptr %record.107
  %record.109 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.109, i64 24, i64 8)
  %record.110 = load ptr, ptr %record.109
  %record.111 = getelementptr i64, ptr %record.109, i64 1
  %record.112 = load i64, ptr %record.111
  %record.113 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.113, i64 24, i64 8)
  %record.114 = load ptr, ptr %record.113
  %record.115 = getelementptr i64, ptr %record.113, i64 1
  %record.116 = load i64, ptr %record.115
  %record.117 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.118 = load i64, ptr %record.117
  %record.120 = icmp eq i64 %record.118, 1
  br i1 %record.120, label %record.119.active, label %record.119.done
record.119.active:
  %record.121 = getelementptr %pruv_v_EventKind__Text, ptr %record.117, i32 0, i32 1
  %record.122 = load ptr, ptr %record.121
  %record.123 = getelementptr i64, ptr %record.121, i64 1
  %record.124 = load i64, ptr %record.123
  br label %record.119.done
record.119.done:
  %record.125 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.126 = load i64, ptr %record.125
  %record.127 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.128 = load i8, ptr %record.127
  %record.129 = zext i8 %record.128 to i64
  %record.131 = icmp eq i64 %record.129, 1
  br i1 %record.131, label %record.130.active, label %record.130.done
record.130.active:
  %record.132 = getelementptr i8, ptr %record.127, i64 8
  br label %record.130.done
record.130.done:
  %record.133 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.134 = load ptr, ptr %record.133
  %record.135 = getelementptr i64, ptr %record.133, i64 1
  %record.136 = load i64, ptr %record.135
  %record.137 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.138 = load ptr, ptr %record.137
  %record.139 = getelementptr i64, ptr %record.137, i64 1
  %record.140 = load i64, ptr %record.139
  %record.141 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.142 = load i8, ptr %record.141
  %record.143 = zext i8 %record.142 to i64
  %record.145 = icmp eq i64 %record.143, 1
  br i1 %record.145, label %record.144.active, label %record.144.done
record.144.active:
  %record.146 = getelementptr i8, ptr %record.141, i64 8
  %record.147 = getelementptr %pruv_t_Inner, ptr %record.146, i32 0, i32 0
  %record.148 = load ptr, ptr %record.147
  %record.149 = getelementptr i64, ptr %record.147, i64 1
  %record.150 = load i64, ptr %record.149
  br label %record.144.done
record.144.done:
  %record.151 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.152 = load i8, ptr %record.151
  %record.153 = zext i8 %record.152 to i64
  %record.155 = icmp eq i64 %record.153, 1
  br i1 %record.155, label %record.154.active, label %record.154.done
record.154.active:
  %record.156 = getelementptr i8, ptr %record.151, i64 8
  %record.157 = load ptr, ptr %record.156
  %record.158 = getelementptr i64, ptr %record.156, i64 1
  %record.159 = load i64, ptr %record.158
  br label %record.154.done
record.154.done:
  %record.160 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.161 = load i8, ptr %record.160
  %record.162 = zext i8 %record.161 to i64
  %record.164 = icmp eq i64 %record.162, 1
  br i1 %record.164, label %record.163.active, label %record.163.done
record.163.active:
  %record.165 = getelementptr i8, ptr %record.160, i64 1
  br label %record.163.done
record.163.done:
  %record.166 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.167 = load ptr, ptr %record.166
  %record.168 = getelementptr i64, ptr %record.166, i64 1
  %record.169 = load i64, ptr %record.168
  %record.170 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.171 = load ptr, ptr %record.170
  %record.172 = getelementptr i64, ptr %record.170, i64 1
  %record.173 = load i64, ptr %record.172
  br label %record.174.start
record.174.start:
  br label %record.174.loop
record.174.loop:
  %record.174.i = phi i64 [ 0, %record.174.start ], [ %record.174.next, %record.174.latch ]
  %record.175 = icmp eq i64 %record.174.i, %record.173
  br i1 %record.175, label %record.174.done, label %record.174.item
record.174.item:
  %record.176 = getelementptr { ptr, i64, i64 }, ptr %record.171, i64 %record.174.i
  call void @pruv_owned_check_v1(ptr %record.176, i64 1, i64 1)
  %record.177 = load ptr, ptr %record.176
  %record.178 = getelementptr i64, ptr %record.176, i64 1
  %record.179 = load i64, ptr %record.178
  %record.180 = load ptr, ptr %record.176
  %record.181 = getelementptr i64, ptr %record.176, i64 1
  %record.182 = load i64, ptr %record.181
  br label %record.174.latch
record.174.latch:
  %record.174.next = add i64 %record.174.i, 1
  br label %record.174.loop
record.174.done:
  %record.183 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.184 = load ptr, ptr %record.183
  %record.185 = getelementptr i64, ptr %record.183, i64 1
  %record.186 = load i64, ptr %record.185
  br label %record.187.start
record.187.start:
  br label %record.187.loop
record.187.loop:
  %record.187.i = phi i64 [ 0, %record.187.start ], [ %record.187.next, %record.187.latch ]
  %record.188 = icmp eq i64 %record.187.i, %record.186
  br i1 %record.188, label %record.187.done, label %record.187.item
record.187.item:
  %record.189 = getelementptr %pruv_t_Inner, ptr %record.184, i64 %record.187.i
  %record.190 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.191 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.191, i64 8, i64 8)
  %record.192 = load ptr, ptr %record.191
  %record.193 = getelementptr i64, ptr %record.191, i64 1
  %record.194 = load i64, ptr %record.193
  %record.195 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.196 = load ptr, ptr %record.195
  %record.197 = getelementptr i64, ptr %record.195, i64 1
  %record.198 = load i64, ptr %record.197
  br label %record.187.latch
record.187.latch:
  %record.187.next = add i64 %record.187.i, 1
  br label %record.187.loop
record.187.done:
  %record.199 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.200 = load i64, ptr %record.199
  %record.202 = icmp eq i64 %record.200, 1
  br i1 %record.202, label %record.201.active, label %record.201.done
record.201.active:
  %record.203 = getelementptr %pruv_v_EventKind__Text, ptr %record.199, i32 0, i32 1
  %record.204 = load ptr, ptr %record.203
  %record.205 = getelementptr i64, ptr %record.203, i64 1
  %record.206 = load i64, ptr %record.205
  br label %record.201.done
record.201.done:
  %record.207 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.208 = load i64, ptr %record.207
  %record.209 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.210 = load i8, ptr %record.209
  %record.211 = zext i8 %record.210 to i64
  %record.213 = icmp eq i64 %record.211, 1
  br i1 %record.213, label %record.212.active, label %record.212.done
record.212.active:
  %record.214 = getelementptr i8, ptr %record.209, i64 8
  br label %record.212.done
record.212.done:
  %record.215 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.216 = load ptr, ptr %record.215
  %record.217 = getelementptr i64, ptr %record.215, i64 1
  %record.218 = load i64, ptr %record.217
  %record.219 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.220 = load ptr, ptr %record.219
  %record.221 = getelementptr i64, ptr %record.219, i64 1
  %record.222 = load i64, ptr %record.221
  %record.223 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.224 = load i8, ptr %record.223
  %record.225 = zext i8 %record.224 to i64
  %record.227 = icmp eq i64 %record.225, 1
  br i1 %record.227, label %record.226.active, label %record.226.done
record.226.active:
  %record.228 = getelementptr i8, ptr %record.223, i64 8
  %record.229 = getelementptr %pruv_t_Inner, ptr %record.228, i32 0, i32 0
  %record.230 = load ptr, ptr %record.229
  %record.231 = getelementptr i64, ptr %record.229, i64 1
  %record.232 = load i64, ptr %record.231
  br label %record.226.done
record.226.done:
  %record.233 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.234 = load i8, ptr %record.233
  %record.235 = zext i8 %record.234 to i64
  %record.237 = icmp eq i64 %record.235, 1
  br i1 %record.237, label %record.236.active, label %record.236.done
record.236.active:
  %record.238 = getelementptr i8, ptr %record.233, i64 8
  %record.239 = load ptr, ptr %record.238
  %record.240 = getelementptr i64, ptr %record.238, i64 1
  %record.241 = load i64, ptr %record.240
  br label %record.236.done
record.236.done:
  %record.242 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.243 = load i8, ptr %record.242
  %record.244 = zext i8 %record.243 to i64
  %record.246 = icmp eq i64 %record.244, 1
  br i1 %record.246, label %record.245.active, label %record.245.done
record.245.active:
  %record.247 = getelementptr i8, ptr %record.242, i64 1
  call void @pruv_check_bool(ptr %record.247, i64 1)
  br label %record.245.done
record.245.done:
  %record.248 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.249 = load ptr, ptr %record.248
  %record.250 = getelementptr i64, ptr %record.248, i64 1
  %record.251 = load i64, ptr %record.250
  call void @pruv_check_bool(ptr %record.249, i64 %record.251)
  %record.252 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.253 = load ptr, ptr %record.252
  %record.254 = getelementptr i64, ptr %record.252, i64 1
  %record.255 = load i64, ptr %record.254
  br label %record.256.start
record.256.start:
  br label %record.256.loop
record.256.loop:
  %record.256.i = phi i64 [ 0, %record.256.start ], [ %record.256.next, %record.256.latch ]
  %record.257 = icmp eq i64 %record.256.i, %record.255
  br i1 %record.257, label %record.256.done, label %record.256.item
record.256.item:
  %record.258 = getelementptr { ptr, i64, i64 }, ptr %record.253, i64 %record.256.i
  %record.259 = load ptr, ptr %record.258
  %record.260 = getelementptr i64, ptr %record.258, i64 1
  %record.261 = load i64, ptr %record.260
  br label %record.256.latch
record.256.latch:
  %record.256.next = add i64 %record.256.i, 1
  br label %record.256.loop
record.256.done:
  %record.262 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.263 = load ptr, ptr %record.262
  %record.264 = getelementptr i64, ptr %record.262, i64 1
  %record.265 = load i64, ptr %record.264
  br label %record.266.start
record.266.start:
  br label %record.266.loop
record.266.loop:
  %record.266.i = phi i64 [ 0, %record.266.start ], [ %record.266.next, %record.266.latch ]
  %record.267 = icmp eq i64 %record.266.i, %record.265
  br i1 %record.267, label %record.266.done, label %record.266.item
record.266.item:
  %record.268 = getelementptr %pruv_t_Inner, ptr %record.263, i64 %record.266.i
  %record.269 = getelementptr %pruv_t_Inner, ptr %record.268, i32 0, i32 0
  %record.270 = load ptr, ptr %record.269
  %record.271 = getelementptr i64, ptr %record.269, i64 1
  %record.272 = load i64, ptr %record.271
  br label %record.266.latch
record.266.latch:
  %record.266.next = add i64 %record.266.i, 1
  br label %record.266.loop
record.266.done:
  %record.273 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.274 = load i64, ptr %record.273
  %record.276 = icmp eq i64 %record.274, 1
  br i1 %record.276, label %record.275.active, label %record.275.done
record.275.active:
  %record.277 = getelementptr %pruv_v_EventKind__Text, ptr %record.273, i32 0, i32 1
  %record.278 = load ptr, ptr %record.277
  %record.279 = getelementptr i64, ptr %record.277, i64 1
  %record.280 = load i64, ptr %record.279
  call void @pruv_check_utf8(ptr %record.278, i64 %record.280)
  br label %record.275.done
record.275.done:
  %record.281 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.282 = load i64, ptr %record.281
  %record.283 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.284 = load i8, ptr %record.283
  %record.285 = zext i8 %record.284 to i64
  %record.287 = icmp eq i64 %record.285, 1
  br i1 %record.287, label %record.286.active, label %record.286.done
record.286.active:
  %record.288 = getelementptr i8, ptr %record.283, i64 8
  br label %record.286.done
record.286.done:
  %record.289 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.290 = load ptr, ptr %record.289
  %record.291 = getelementptr i64, ptr %record.289, i64 1
  %record.292 = load i64, ptr %record.291
  call void @pruv_check_utf8(ptr %record.290, i64 %record.292)
  %record.293 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.294 = load ptr, ptr %record.293
  %record.295 = getelementptr i64, ptr %record.293, i64 1
  %record.296 = load i64, ptr %record.295
  %record.297 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.298 = load i8, ptr %record.297
  %record.299 = zext i8 %record.298 to i64
  %record.301 = icmp eq i64 %record.299, 1
  br i1 %record.301, label %record.300.active, label %record.300.done
record.300.active:
  %record.302 = getelementptr i8, ptr %record.297, i64 8
  %record.303 = getelementptr %pruv_t_Inner, ptr %record.302, i32 0, i32 0
  %record.304 = load ptr, ptr %record.303
  %record.305 = getelementptr i64, ptr %record.303, i64 1
  %record.306 = load i64, ptr %record.305
  br label %record.300.done
record.300.done:
  %record.307 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.308 = load i8, ptr %record.307
  %record.309 = zext i8 %record.308 to i64
  %record.311 = icmp eq i64 %record.309, 1
  br i1 %record.311, label %record.310.active, label %record.310.done
record.310.active:
  %record.312 = getelementptr i8, ptr %record.307, i64 8
  %record.313 = load ptr, ptr %record.312
  %record.314 = getelementptr i64, ptr %record.312, i64 1
  %record.315 = load i64, ptr %record.314
  call void @pruv_check_utf8(ptr %record.313, i64 %record.315)
  br label %record.310.done
record.310.done:
  %record.316 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.317 = load i8, ptr %record.316
  %record.318 = zext i8 %record.317 to i64
  %record.320 = icmp eq i64 %record.318, 1
  br i1 %record.320, label %record.319.active, label %record.319.done
record.319.active:
  %record.321 = getelementptr i8, ptr %record.316, i64 1
  br label %record.319.done
record.319.done:
  %record.322 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.323 = load ptr, ptr %record.322
  %record.324 = getelementptr i64, ptr %record.322, i64 1
  %record.325 = load i64, ptr %record.324
  %record.326 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.327 = load ptr, ptr %record.326
  %record.328 = getelementptr i64, ptr %record.326, i64 1
  %record.329 = load i64, ptr %record.328
  br label %record.330.start
record.330.start:
  br label %record.330.loop
record.330.loop:
  %record.330.i = phi i64 [ 0, %record.330.start ], [ %record.330.next, %record.330.latch ]
  %record.331 = icmp eq i64 %record.330.i, %record.329
  br i1 %record.331, label %record.330.done, label %record.330.item
record.330.item:
  %record.332 = getelementptr { ptr, i64, i64 }, ptr %record.327, i64 %record.330.i
  %record.333 = load ptr, ptr %record.332
  %record.334 = getelementptr i64, ptr %record.332, i64 1
  %record.335 = load i64, ptr %record.334
  call void @pruv_check_utf8(ptr %record.333, i64 %record.335)
  br label %record.330.latch
record.330.latch:
  %record.330.next = add i64 %record.330.i, 1
  br label %record.330.loop
record.330.done:
  %record.336 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.337 = load ptr, ptr %record.336
  %record.338 = getelementptr i64, ptr %record.336, i64 1
  %record.339 = load i64, ptr %record.338
  br label %record.340.start
record.340.start:
  br label %record.340.loop
record.340.loop:
  %record.340.i = phi i64 [ 0, %record.340.start ], [ %record.340.next, %record.340.latch ]
  %record.341 = icmp eq i64 %record.340.i, %record.339
  br i1 %record.341, label %record.340.done, label %record.340.item
record.340.item:
  %record.342 = getelementptr %pruv_t_Inner, ptr %record.337, i64 %record.340.i
  %record.343 = getelementptr %pruv_t_Inner, ptr %record.342, i32 0, i32 0
  %record.344 = load ptr, ptr %record.343
  %record.345 = getelementptr i64, ptr %record.343, i64 1
  %record.346 = load i64, ptr %record.345
  br label %record.340.latch
record.340.latch:
  %record.340.next = add i64 %record.340.i, 1
  br label %record.340.loop
record.340.done:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  call void @pruv_region_push_v1(ptr %regions, ptr %out, i64 248, i64 1, i64 1)
  %record.347 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.348 = load i64, ptr %record.347
  %record.350 = icmp eq i64 %record.348, 1
  br i1 %record.350, label %record.349.active, label %record.349.done
record.349.active:
  %record.351 = getelementptr %pruv_v_EventKind__Text, ptr %record.347, i32 0, i32 1
  %record.352 = load ptr, ptr %record.351
  %record.353 = getelementptr i64, ptr %record.351, i64 1
  %record.354 = load i64, ptr %record.353
  %record.355 = getelementptr i64, ptr %record.351, i64 2
  %record.356 = load i64, ptr %record.355
  call void @pruv_region_push_v1(ptr %regions, ptr %record.352, i64 %record.356, i64 1, i64 0)
  br label %record.349.done
record.349.done:
  %record.357 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.358 = load i64, ptr %record.357
  %record.359 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.360 = load i8, ptr %record.359
  %record.361 = zext i8 %record.360 to i64
  %record.363 = icmp eq i64 %record.361, 1
  br i1 %record.363, label %record.362.active, label %record.362.done
record.362.active:
  %record.364 = getelementptr i8, ptr %record.359, i64 8
  br label %record.362.done
record.362.done:
  %record.365 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.366 = load ptr, ptr %record.365
  %record.367 = getelementptr i64, ptr %record.365, i64 1
  %record.368 = load i64, ptr %record.367
  %record.369 = getelementptr i64, ptr %record.365, i64 2
  %record.370 = load i64, ptr %record.369
  call void @pruv_region_push_v1(ptr %regions, ptr %record.366, i64 %record.370, i64 1, i64 0)
  %record.371 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.372 = load ptr, ptr %record.371
  %record.373 = getelementptr i64, ptr %record.371, i64 1
  %record.374 = load i64, ptr %record.373
  %record.375 = getelementptr i64, ptr %record.371, i64 2
  %record.376 = load i64, ptr %record.375
  call void @pruv_region_push_v1(ptr %regions, ptr %record.372, i64 %record.376, i64 8, i64 0)
  %record.377 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.378 = load i8, ptr %record.377
  %record.379 = zext i8 %record.378 to i64
  %record.381 = icmp eq i64 %record.379, 1
  br i1 %record.381, label %record.380.active, label %record.380.done
record.380.active:
  %record.382 = getelementptr i8, ptr %record.377, i64 8
  %record.383 = getelementptr %pruv_t_Inner, ptr %record.382, i32 0, i32 0
  %record.384 = load ptr, ptr %record.383
  %record.385 = getelementptr i64, ptr %record.383, i64 1
  %record.386 = load i64, ptr %record.385
  %record.387 = getelementptr i64, ptr %record.383, i64 2
  %record.388 = load i64, ptr %record.387
  call void @pruv_region_push_v1(ptr %regions, ptr %record.384, i64 %record.388, i64 8, i64 0)
  br label %record.380.done
record.380.done:
  %record.389 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.390 = load i8, ptr %record.389
  %record.391 = zext i8 %record.390 to i64
  %record.393 = icmp eq i64 %record.391, 1
  br i1 %record.393, label %record.392.active, label %record.392.done
record.392.active:
  %record.394 = getelementptr i8, ptr %record.389, i64 8
  %record.395 = load ptr, ptr %record.394
  %record.396 = getelementptr i64, ptr %record.394, i64 1
  %record.397 = load i64, ptr %record.396
  %record.398 = getelementptr i64, ptr %record.394, i64 2
  %record.399 = load i64, ptr %record.398
  call void @pruv_region_push_v1(ptr %regions, ptr %record.395, i64 %record.399, i64 1, i64 0)
  br label %record.392.done
record.392.done:
  %record.400 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.401 = load i8, ptr %record.400
  %record.402 = zext i8 %record.401 to i64
  %record.404 = icmp eq i64 %record.402, 1
  br i1 %record.404, label %record.403.active, label %record.403.done
record.403.active:
  %record.405 = getelementptr i8, ptr %record.400, i64 1
  br label %record.403.done
record.403.done:
  %record.406 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.407 = load ptr, ptr %record.406
  %record.408 = getelementptr i64, ptr %record.406, i64 1
  %record.409 = load i64, ptr %record.408
  %record.410 = getelementptr i64, ptr %record.406, i64 2
  %record.411 = load i64, ptr %record.410
  call void @pruv_region_push_v1(ptr %regions, ptr %record.407, i64 %record.411, i64 1, i64 0)
  %record.412 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.413 = load ptr, ptr %record.412
  %record.414 = getelementptr i64, ptr %record.412, i64 1
  %record.415 = load i64, ptr %record.414
  %record.416 = getelementptr i64, ptr %record.412, i64 2
  %record.417 = load i64, ptr %record.416
  call void @pruv_region_push_v1(ptr %regions, ptr %record.413, i64 %record.417, i64 24, i64 0)
  br label %record.418.start
record.418.start:
  br label %record.418.loop
record.418.loop:
  %record.418.i = phi i64 [ 0, %record.418.start ], [ %record.418.next, %record.418.latch ]
  %record.419 = icmp eq i64 %record.418.i, %record.415
  br i1 %record.419, label %record.418.done, label %record.418.item
record.418.item:
  %record.420 = getelementptr { ptr, i64, i64 }, ptr %record.413, i64 %record.418.i
  %record.421 = load ptr, ptr %record.420
  %record.422 = getelementptr i64, ptr %record.420, i64 1
  %record.423 = load i64, ptr %record.422
  %record.424 = getelementptr i64, ptr %record.420, i64 2
  %record.425 = load i64, ptr %record.424
  call void @pruv_region_push_v1(ptr %regions, ptr %record.421, i64 %record.425, i64 1, i64 0)
  br label %record.418.latch
record.418.latch:
  %record.418.next = add i64 %record.418.i, 1
  br label %record.418.loop
record.418.done:
  %record.426 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.427 = load ptr, ptr %record.426
  %record.428 = getelementptr i64, ptr %record.426, i64 1
  %record.429 = load i64, ptr %record.428
  %record.430 = getelementptr i64, ptr %record.426, i64 2
  %record.431 = load i64, ptr %record.430
  call void @pruv_region_push_v1(ptr %regions, ptr %record.427, i64 %record.431, i64 24, i64 0)
  br label %record.432.start
record.432.start:
  br label %record.432.loop
record.432.loop:
  %record.432.i = phi i64 [ 0, %record.432.start ], [ %record.432.next, %record.432.latch ]
  %record.433 = icmp eq i64 %record.432.i, %record.429
  br i1 %record.433, label %record.432.done, label %record.432.item
record.432.item:
  %record.434 = getelementptr %pruv_t_Inner, ptr %record.427, i64 %record.432.i
  %record.435 = getelementptr %pruv_t_Inner, ptr %record.434, i32 0, i32 0
  %record.436 = load ptr, ptr %record.435
  %record.437 = getelementptr i64, ptr %record.435, i64 1
  %record.438 = load i64, ptr %record.437
  %record.439 = getelementptr i64, ptr %record.435, i64 2
  %record.440 = load i64, ptr %record.439
  call void @pruv_region_push_v1(ptr %regions, ptr %record.436, i64 %record.440, i64 8, i64 0)
  br label %record.432.latch
record.432.latch:
  %record.432.next = add i64 %record.432.i, 1
  br label %record.432.loop
record.432.done:
  %record.441 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.442 = icmp eq i32 %record.441, 0
  br i1 %record.442, label %record.443.ok, label %record.443.bad
record.443.bad:
  call void @pruv_panic_requires(ptr @.str.3, ptr @.str.2)
  unreachable
record.443.ok:
  %result.buf = alloca %pruv_t_Event
  call void @keep__pruv_body(ptr %result.buf, ptr %a.e)
  %result.value = load %pruv_t_Event, ptr %result.buf
  store %pruv_t_Event %result.value, ptr %out
  ret void
}

define internal i64 @discard__pruv_body(ptr %p.e) alwaysinline {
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
  %record.15 = load i64, ptr %record.14
  %record.16 = icmp ult i64 %record.15, 2
  br i1 %record.16, label %record.17.ok, label %record.17.bad
record.17.bad:
  call void @pruv_panic_repr(i64 %record.15, ptr @.str.0)
  unreachable
record.17.ok:
  %record.18 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.19 = load i8, ptr %record.18
  %record.20 = zext i8 %record.19 to i64
  %record.21 = icmp ult i64 %record.20, 2
  br i1 %record.21, label %record.22.ok, label %record.22.bad
record.22.bad:
  call void @pruv_panic_repr(i64 %record.20, ptr @.str.0)
  unreachable
record.22.ok:
  %record.24 = icmp eq i64 %record.20, 1
  br i1 %record.24, label %record.23.active, label %record.23.done
record.23.active:
  %record.25 = getelementptr i8, ptr %record.18, i64 8
  br label %record.23.done
record.23.done:
  %record.26 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.27 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.28 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.29 = load i8, ptr %record.28
  %record.30 = zext i8 %record.29 to i64
  %record.31 = icmp ult i64 %record.30, 2
  br i1 %record.31, label %record.32.ok, label %record.32.bad
record.32.bad:
  call void @pruv_panic_repr(i64 %record.30, ptr @.str.0)
  unreachable
record.32.ok:
  %record.34 = icmp eq i64 %record.30, 1
  br i1 %record.34, label %record.33.active, label %record.33.done
record.33.active:
  %record.35 = getelementptr i8, ptr %record.28, i64 8
  %record.36 = getelementptr %pruv_t_Inner, ptr %record.35, i32 0, i32 0
  br label %record.33.done
record.33.done:
  %record.37 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.38 = load i8, ptr %record.37
  %record.39 = zext i8 %record.38 to i64
  %record.40 = icmp ult i64 %record.39, 2
  br i1 %record.40, label %record.41.ok, label %record.41.bad
record.41.bad:
  call void @pruv_panic_repr(i64 %record.39, ptr @.str.0)
  unreachable
record.41.ok:
  %record.43 = icmp eq i64 %record.39, 1
  br i1 %record.43, label %record.42.active, label %record.42.done
record.42.active:
  %record.44 = getelementptr i8, ptr %record.37, i64 8
  br label %record.42.done
record.42.done:
  %record.45 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.46 = load i8, ptr %record.45
  %record.47 = zext i8 %record.46 to i64
  %record.48 = icmp ult i64 %record.47, 2
  br i1 %record.48, label %record.49.ok, label %record.49.bad
record.49.bad:
  call void @pruv_panic_repr(i64 %record.47, ptr @.str.0)
  unreachable
record.49.ok:
  %record.51 = icmp eq i64 %record.47, 1
  br i1 %record.51, label %record.50.active, label %record.50.done
record.50.active:
  %record.52 = getelementptr i8, ptr %record.45, i64 1
  br label %record.50.done
record.50.done:
  %record.53 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.54 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.55 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.56 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.57 = load i64, ptr %record.56
  %record.59 = icmp eq i64 %record.57, 1
  br i1 %record.59, label %record.58.active, label %record.58.done
record.58.active:
  %record.60 = getelementptr %pruv_v_EventKind__Text, ptr %record.56, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.60, i64 1, i64 1)
  %record.61 = load ptr, ptr %record.60
  %record.62 = getelementptr i64, ptr %record.60, i64 1
  %record.63 = load i64, ptr %record.62
  br label %record.58.done
record.58.done:
  %record.64 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.65 = load i64, ptr %record.64
  %record.66 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.67 = load i8, ptr %record.66
  %record.68 = zext i8 %record.67 to i64
  %record.70 = icmp eq i64 %record.68, 1
  br i1 %record.70, label %record.69.active, label %record.69.done
record.69.active:
  %record.71 = getelementptr i8, ptr %record.66, i64 8
  br label %record.69.done
record.69.done:
  %record.72 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.72, i64 1, i64 1)
  %record.73 = load ptr, ptr %record.72
  %record.74 = getelementptr i64, ptr %record.72, i64 1
  %record.75 = load i64, ptr %record.74
  %record.76 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.76, i64 8, i64 8)
  %record.77 = load ptr, ptr %record.76
  %record.78 = getelementptr i64, ptr %record.76, i64 1
  %record.79 = load i64, ptr %record.78
  %record.80 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.81 = load i8, ptr %record.80
  %record.82 = zext i8 %record.81 to i64
  %record.84 = icmp eq i64 %record.82, 1
  br i1 %record.84, label %record.83.active, label %record.83.done
record.83.active:
  %record.85 = getelementptr i8, ptr %record.80, i64 8
  %record.86 = getelementptr %pruv_t_Inner, ptr %record.85, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.86, i64 8, i64 8)
  %record.87 = load ptr, ptr %record.86
  %record.88 = getelementptr i64, ptr %record.86, i64 1
  %record.89 = load i64, ptr %record.88
  br label %record.83.done
record.83.done:
  %record.90 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.91 = load i8, ptr %record.90
  %record.92 = zext i8 %record.91 to i64
  %record.94 = icmp eq i64 %record.92, 1
  br i1 %record.94, label %record.93.active, label %record.93.done
record.93.active:
  %record.95 = getelementptr i8, ptr %record.90, i64 8
  call void @pruv_owned_check_v1(ptr %record.95, i64 1, i64 1)
  %record.96 = load ptr, ptr %record.95
  %record.97 = getelementptr i64, ptr %record.95, i64 1
  %record.98 = load i64, ptr %record.97
  br label %record.93.done
record.93.done:
  %record.99 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.100 = load i8, ptr %record.99
  %record.101 = zext i8 %record.100 to i64
  %record.103 = icmp eq i64 %record.101, 1
  br i1 %record.103, label %record.102.active, label %record.102.done
record.102.active:
  %record.104 = getelementptr i8, ptr %record.99, i64 1
  br label %record.102.done
record.102.done:
  %record.105 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.105, i64 1, i64 1)
  %record.106 = load ptr, ptr %record.105
  %record.107 = getelementptr i64, ptr %record.105, i64 1
  %record.108 = load i64, ptr %record.107
  %record.109 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.109, i64 24, i64 8)
  %record.110 = load ptr, ptr %record.109
  %record.111 = getelementptr i64, ptr %record.109, i64 1
  %record.112 = load i64, ptr %record.111
  %record.113 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.113, i64 24, i64 8)
  %record.114 = load ptr, ptr %record.113
  %record.115 = getelementptr i64, ptr %record.113, i64 1
  %record.116 = load i64, ptr %record.115
  %record.117 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.118 = load i64, ptr %record.117
  %record.120 = icmp eq i64 %record.118, 1
  br i1 %record.120, label %record.119.active, label %record.119.done
record.119.active:
  %record.121 = getelementptr %pruv_v_EventKind__Text, ptr %record.117, i32 0, i32 1
  %record.122 = load ptr, ptr %record.121
  %record.123 = getelementptr i64, ptr %record.121, i64 1
  %record.124 = load i64, ptr %record.123
  br label %record.119.done
record.119.done:
  %record.125 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.126 = load i64, ptr %record.125
  %record.127 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.128 = load i8, ptr %record.127
  %record.129 = zext i8 %record.128 to i64
  %record.131 = icmp eq i64 %record.129, 1
  br i1 %record.131, label %record.130.active, label %record.130.done
record.130.active:
  %record.132 = getelementptr i8, ptr %record.127, i64 8
  br label %record.130.done
record.130.done:
  %record.133 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.134 = load ptr, ptr %record.133
  %record.135 = getelementptr i64, ptr %record.133, i64 1
  %record.136 = load i64, ptr %record.135
  %record.137 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.138 = load ptr, ptr %record.137
  %record.139 = getelementptr i64, ptr %record.137, i64 1
  %record.140 = load i64, ptr %record.139
  %record.141 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.142 = load i8, ptr %record.141
  %record.143 = zext i8 %record.142 to i64
  %record.145 = icmp eq i64 %record.143, 1
  br i1 %record.145, label %record.144.active, label %record.144.done
record.144.active:
  %record.146 = getelementptr i8, ptr %record.141, i64 8
  %record.147 = getelementptr %pruv_t_Inner, ptr %record.146, i32 0, i32 0
  %record.148 = load ptr, ptr %record.147
  %record.149 = getelementptr i64, ptr %record.147, i64 1
  %record.150 = load i64, ptr %record.149
  br label %record.144.done
record.144.done:
  %record.151 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.152 = load i8, ptr %record.151
  %record.153 = zext i8 %record.152 to i64
  %record.155 = icmp eq i64 %record.153, 1
  br i1 %record.155, label %record.154.active, label %record.154.done
record.154.active:
  %record.156 = getelementptr i8, ptr %record.151, i64 8
  %record.157 = load ptr, ptr %record.156
  %record.158 = getelementptr i64, ptr %record.156, i64 1
  %record.159 = load i64, ptr %record.158
  br label %record.154.done
record.154.done:
  %record.160 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.161 = load i8, ptr %record.160
  %record.162 = zext i8 %record.161 to i64
  %record.164 = icmp eq i64 %record.162, 1
  br i1 %record.164, label %record.163.active, label %record.163.done
record.163.active:
  %record.165 = getelementptr i8, ptr %record.160, i64 1
  br label %record.163.done
record.163.done:
  %record.166 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.167 = load ptr, ptr %record.166
  %record.168 = getelementptr i64, ptr %record.166, i64 1
  %record.169 = load i64, ptr %record.168
  %record.170 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.171 = load ptr, ptr %record.170
  %record.172 = getelementptr i64, ptr %record.170, i64 1
  %record.173 = load i64, ptr %record.172
  br label %record.174.start
record.174.start:
  br label %record.174.loop
record.174.loop:
  %record.174.i = phi i64 [ 0, %record.174.start ], [ %record.174.next, %record.174.latch ]
  %record.175 = icmp eq i64 %record.174.i, %record.173
  br i1 %record.175, label %record.174.done, label %record.174.item
record.174.item:
  %record.176 = getelementptr { ptr, i64, i64 }, ptr %record.171, i64 %record.174.i
  call void @pruv_owned_check_v1(ptr %record.176, i64 1, i64 1)
  %record.177 = load ptr, ptr %record.176
  %record.178 = getelementptr i64, ptr %record.176, i64 1
  %record.179 = load i64, ptr %record.178
  %record.180 = load ptr, ptr %record.176
  %record.181 = getelementptr i64, ptr %record.176, i64 1
  %record.182 = load i64, ptr %record.181
  br label %record.174.latch
record.174.latch:
  %record.174.next = add i64 %record.174.i, 1
  br label %record.174.loop
record.174.done:
  %record.183 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.184 = load ptr, ptr %record.183
  %record.185 = getelementptr i64, ptr %record.183, i64 1
  %record.186 = load i64, ptr %record.185
  br label %record.187.start
record.187.start:
  br label %record.187.loop
record.187.loop:
  %record.187.i = phi i64 [ 0, %record.187.start ], [ %record.187.next, %record.187.latch ]
  %record.188 = icmp eq i64 %record.187.i, %record.186
  br i1 %record.188, label %record.187.done, label %record.187.item
record.187.item:
  %record.189 = getelementptr %pruv_t_Inner, ptr %record.184, i64 %record.187.i
  %record.190 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.191 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.191, i64 8, i64 8)
  %record.192 = load ptr, ptr %record.191
  %record.193 = getelementptr i64, ptr %record.191, i64 1
  %record.194 = load i64, ptr %record.193
  %record.195 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.196 = load ptr, ptr %record.195
  %record.197 = getelementptr i64, ptr %record.195, i64 1
  %record.198 = load i64, ptr %record.197
  br label %record.187.latch
record.187.latch:
  %record.187.next = add i64 %record.187.i, 1
  br label %record.187.loop
record.187.done:
  %record.199 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.200 = load i64, ptr %record.199
  %record.202 = icmp eq i64 %record.200, 1
  br i1 %record.202, label %record.201.active, label %record.201.done
record.201.active:
  %record.203 = getelementptr %pruv_v_EventKind__Text, ptr %record.199, i32 0, i32 1
  %record.204 = load ptr, ptr %record.203
  %record.205 = getelementptr i64, ptr %record.203, i64 1
  %record.206 = load i64, ptr %record.205
  br label %record.201.done
record.201.done:
  %record.207 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.208 = load i64, ptr %record.207
  %record.209 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.210 = load i8, ptr %record.209
  %record.211 = zext i8 %record.210 to i64
  %record.213 = icmp eq i64 %record.211, 1
  br i1 %record.213, label %record.212.active, label %record.212.done
record.212.active:
  %record.214 = getelementptr i8, ptr %record.209, i64 8
  br label %record.212.done
record.212.done:
  %record.215 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.216 = load ptr, ptr %record.215
  %record.217 = getelementptr i64, ptr %record.215, i64 1
  %record.218 = load i64, ptr %record.217
  %record.219 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.220 = load ptr, ptr %record.219
  %record.221 = getelementptr i64, ptr %record.219, i64 1
  %record.222 = load i64, ptr %record.221
  %record.223 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.224 = load i8, ptr %record.223
  %record.225 = zext i8 %record.224 to i64
  %record.227 = icmp eq i64 %record.225, 1
  br i1 %record.227, label %record.226.active, label %record.226.done
record.226.active:
  %record.228 = getelementptr i8, ptr %record.223, i64 8
  %record.229 = getelementptr %pruv_t_Inner, ptr %record.228, i32 0, i32 0
  %record.230 = load ptr, ptr %record.229
  %record.231 = getelementptr i64, ptr %record.229, i64 1
  %record.232 = load i64, ptr %record.231
  br label %record.226.done
record.226.done:
  %record.233 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.234 = load i8, ptr %record.233
  %record.235 = zext i8 %record.234 to i64
  %record.237 = icmp eq i64 %record.235, 1
  br i1 %record.237, label %record.236.active, label %record.236.done
record.236.active:
  %record.238 = getelementptr i8, ptr %record.233, i64 8
  %record.239 = load ptr, ptr %record.238
  %record.240 = getelementptr i64, ptr %record.238, i64 1
  %record.241 = load i64, ptr %record.240
  br label %record.236.done
record.236.done:
  %record.242 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.243 = load i8, ptr %record.242
  %record.244 = zext i8 %record.243 to i64
  %record.246 = icmp eq i64 %record.244, 1
  br i1 %record.246, label %record.245.active, label %record.245.done
record.245.active:
  %record.247 = getelementptr i8, ptr %record.242, i64 1
  call void @pruv_check_bool(ptr %record.247, i64 1)
  br label %record.245.done
record.245.done:
  %record.248 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.249 = load ptr, ptr %record.248
  %record.250 = getelementptr i64, ptr %record.248, i64 1
  %record.251 = load i64, ptr %record.250
  call void @pruv_check_bool(ptr %record.249, i64 %record.251)
  %record.252 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.253 = load ptr, ptr %record.252
  %record.254 = getelementptr i64, ptr %record.252, i64 1
  %record.255 = load i64, ptr %record.254
  br label %record.256.start
record.256.start:
  br label %record.256.loop
record.256.loop:
  %record.256.i = phi i64 [ 0, %record.256.start ], [ %record.256.next, %record.256.latch ]
  %record.257 = icmp eq i64 %record.256.i, %record.255
  br i1 %record.257, label %record.256.done, label %record.256.item
record.256.item:
  %record.258 = getelementptr { ptr, i64, i64 }, ptr %record.253, i64 %record.256.i
  %record.259 = load ptr, ptr %record.258
  %record.260 = getelementptr i64, ptr %record.258, i64 1
  %record.261 = load i64, ptr %record.260
  br label %record.256.latch
record.256.latch:
  %record.256.next = add i64 %record.256.i, 1
  br label %record.256.loop
record.256.done:
  %record.262 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.263 = load ptr, ptr %record.262
  %record.264 = getelementptr i64, ptr %record.262, i64 1
  %record.265 = load i64, ptr %record.264
  br label %record.266.start
record.266.start:
  br label %record.266.loop
record.266.loop:
  %record.266.i = phi i64 [ 0, %record.266.start ], [ %record.266.next, %record.266.latch ]
  %record.267 = icmp eq i64 %record.266.i, %record.265
  br i1 %record.267, label %record.266.done, label %record.266.item
record.266.item:
  %record.268 = getelementptr %pruv_t_Inner, ptr %record.263, i64 %record.266.i
  %record.269 = getelementptr %pruv_t_Inner, ptr %record.268, i32 0, i32 0
  %record.270 = load ptr, ptr %record.269
  %record.271 = getelementptr i64, ptr %record.269, i64 1
  %record.272 = load i64, ptr %record.271
  br label %record.266.latch
record.266.latch:
  %record.266.next = add i64 %record.266.i, 1
  br label %record.266.loop
record.266.done:
  %record.273 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.274 = load i64, ptr %record.273
  %record.276 = icmp eq i64 %record.274, 1
  br i1 %record.276, label %record.275.active, label %record.275.done
record.275.active:
  %record.277 = getelementptr %pruv_v_EventKind__Text, ptr %record.273, i32 0, i32 1
  %record.278 = load ptr, ptr %record.277
  %record.279 = getelementptr i64, ptr %record.277, i64 1
  %record.280 = load i64, ptr %record.279
  call void @pruv_check_utf8(ptr %record.278, i64 %record.280)
  br label %record.275.done
record.275.done:
  %record.281 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.282 = load i64, ptr %record.281
  %record.283 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.284 = load i8, ptr %record.283
  %record.285 = zext i8 %record.284 to i64
  %record.287 = icmp eq i64 %record.285, 1
  br i1 %record.287, label %record.286.active, label %record.286.done
record.286.active:
  %record.288 = getelementptr i8, ptr %record.283, i64 8
  br label %record.286.done
record.286.done:
  %record.289 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.290 = load ptr, ptr %record.289
  %record.291 = getelementptr i64, ptr %record.289, i64 1
  %record.292 = load i64, ptr %record.291
  call void @pruv_check_utf8(ptr %record.290, i64 %record.292)
  %record.293 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.294 = load ptr, ptr %record.293
  %record.295 = getelementptr i64, ptr %record.293, i64 1
  %record.296 = load i64, ptr %record.295
  %record.297 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.298 = load i8, ptr %record.297
  %record.299 = zext i8 %record.298 to i64
  %record.301 = icmp eq i64 %record.299, 1
  br i1 %record.301, label %record.300.active, label %record.300.done
record.300.active:
  %record.302 = getelementptr i8, ptr %record.297, i64 8
  %record.303 = getelementptr %pruv_t_Inner, ptr %record.302, i32 0, i32 0
  %record.304 = load ptr, ptr %record.303
  %record.305 = getelementptr i64, ptr %record.303, i64 1
  %record.306 = load i64, ptr %record.305
  br label %record.300.done
record.300.done:
  %record.307 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.308 = load i8, ptr %record.307
  %record.309 = zext i8 %record.308 to i64
  %record.311 = icmp eq i64 %record.309, 1
  br i1 %record.311, label %record.310.active, label %record.310.done
record.310.active:
  %record.312 = getelementptr i8, ptr %record.307, i64 8
  %record.313 = load ptr, ptr %record.312
  %record.314 = getelementptr i64, ptr %record.312, i64 1
  %record.315 = load i64, ptr %record.314
  call void @pruv_check_utf8(ptr %record.313, i64 %record.315)
  br label %record.310.done
record.310.done:
  %record.316 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.317 = load i8, ptr %record.316
  %record.318 = zext i8 %record.317 to i64
  %record.320 = icmp eq i64 %record.318, 1
  br i1 %record.320, label %record.319.active, label %record.319.done
record.319.active:
  %record.321 = getelementptr i8, ptr %record.316, i64 1
  br label %record.319.done
record.319.done:
  %record.322 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.323 = load ptr, ptr %record.322
  %record.324 = getelementptr i64, ptr %record.322, i64 1
  %record.325 = load i64, ptr %record.324
  %record.326 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.327 = load ptr, ptr %record.326
  %record.328 = getelementptr i64, ptr %record.326, i64 1
  %record.329 = load i64, ptr %record.328
  br label %record.330.start
record.330.start:
  br label %record.330.loop
record.330.loop:
  %record.330.i = phi i64 [ 0, %record.330.start ], [ %record.330.next, %record.330.latch ]
  %record.331 = icmp eq i64 %record.330.i, %record.329
  br i1 %record.331, label %record.330.done, label %record.330.item
record.330.item:
  %record.332 = getelementptr { ptr, i64, i64 }, ptr %record.327, i64 %record.330.i
  %record.333 = load ptr, ptr %record.332
  %record.334 = getelementptr i64, ptr %record.332, i64 1
  %record.335 = load i64, ptr %record.334
  call void @pruv_check_utf8(ptr %record.333, i64 %record.335)
  br label %record.330.latch
record.330.latch:
  %record.330.next = add i64 %record.330.i, 1
  br label %record.330.loop
record.330.done:
  %record.336 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.337 = load ptr, ptr %record.336
  %record.338 = getelementptr i64, ptr %record.336, i64 1
  %record.339 = load i64, ptr %record.338
  br label %record.340.start
record.340.start:
  br label %record.340.loop
record.340.loop:
  %record.340.i = phi i64 [ 0, %record.340.start ], [ %record.340.next, %record.340.latch ]
  %record.341 = icmp eq i64 %record.340.i, %record.339
  br i1 %record.341, label %record.340.done, label %record.340.item
record.340.item:
  %record.342 = getelementptr %pruv_t_Inner, ptr %record.337, i64 %record.340.i
  %record.343 = getelementptr %pruv_t_Inner, ptr %record.342, i32 0, i32 0
  %record.344 = load ptr, ptr %record.343
  %record.345 = getelementptr i64, ptr %record.343, i64 1
  %record.346 = load i64, ptr %record.345
  br label %record.340.latch
record.340.latch:
  %record.340.next = add i64 %record.340.i, 1
  br label %record.340.loop
record.340.done:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  %record.347 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.348 = load i64, ptr %record.347
  %record.350 = icmp eq i64 %record.348, 1
  br i1 %record.350, label %record.349.active, label %record.349.done
record.349.active:
  %record.351 = getelementptr %pruv_v_EventKind__Text, ptr %record.347, i32 0, i32 1
  %record.352 = load ptr, ptr %record.351
  %record.353 = getelementptr i64, ptr %record.351, i64 1
  %record.354 = load i64, ptr %record.353
  %record.355 = getelementptr i64, ptr %record.351, i64 2
  %record.356 = load i64, ptr %record.355
  call void @pruv_region_push_v1(ptr %regions, ptr %record.352, i64 %record.356, i64 1, i64 0)
  br label %record.349.done
record.349.done:
  %record.357 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.358 = load i64, ptr %record.357
  %record.359 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.360 = load i8, ptr %record.359
  %record.361 = zext i8 %record.360 to i64
  %record.363 = icmp eq i64 %record.361, 1
  br i1 %record.363, label %record.362.active, label %record.362.done
record.362.active:
  %record.364 = getelementptr i8, ptr %record.359, i64 8
  br label %record.362.done
record.362.done:
  %record.365 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.366 = load ptr, ptr %record.365
  %record.367 = getelementptr i64, ptr %record.365, i64 1
  %record.368 = load i64, ptr %record.367
  %record.369 = getelementptr i64, ptr %record.365, i64 2
  %record.370 = load i64, ptr %record.369
  call void @pruv_region_push_v1(ptr %regions, ptr %record.366, i64 %record.370, i64 1, i64 0)
  %record.371 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.372 = load ptr, ptr %record.371
  %record.373 = getelementptr i64, ptr %record.371, i64 1
  %record.374 = load i64, ptr %record.373
  %record.375 = getelementptr i64, ptr %record.371, i64 2
  %record.376 = load i64, ptr %record.375
  call void @pruv_region_push_v1(ptr %regions, ptr %record.372, i64 %record.376, i64 8, i64 0)
  %record.377 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.378 = load i8, ptr %record.377
  %record.379 = zext i8 %record.378 to i64
  %record.381 = icmp eq i64 %record.379, 1
  br i1 %record.381, label %record.380.active, label %record.380.done
record.380.active:
  %record.382 = getelementptr i8, ptr %record.377, i64 8
  %record.383 = getelementptr %pruv_t_Inner, ptr %record.382, i32 0, i32 0
  %record.384 = load ptr, ptr %record.383
  %record.385 = getelementptr i64, ptr %record.383, i64 1
  %record.386 = load i64, ptr %record.385
  %record.387 = getelementptr i64, ptr %record.383, i64 2
  %record.388 = load i64, ptr %record.387
  call void @pruv_region_push_v1(ptr %regions, ptr %record.384, i64 %record.388, i64 8, i64 0)
  br label %record.380.done
record.380.done:
  %record.389 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.390 = load i8, ptr %record.389
  %record.391 = zext i8 %record.390 to i64
  %record.393 = icmp eq i64 %record.391, 1
  br i1 %record.393, label %record.392.active, label %record.392.done
record.392.active:
  %record.394 = getelementptr i8, ptr %record.389, i64 8
  %record.395 = load ptr, ptr %record.394
  %record.396 = getelementptr i64, ptr %record.394, i64 1
  %record.397 = load i64, ptr %record.396
  %record.398 = getelementptr i64, ptr %record.394, i64 2
  %record.399 = load i64, ptr %record.398
  call void @pruv_region_push_v1(ptr %regions, ptr %record.395, i64 %record.399, i64 1, i64 0)
  br label %record.392.done
record.392.done:
  %record.400 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.401 = load i8, ptr %record.400
  %record.402 = zext i8 %record.401 to i64
  %record.404 = icmp eq i64 %record.402, 1
  br i1 %record.404, label %record.403.active, label %record.403.done
record.403.active:
  %record.405 = getelementptr i8, ptr %record.400, i64 1
  br label %record.403.done
record.403.done:
  %record.406 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.407 = load ptr, ptr %record.406
  %record.408 = getelementptr i64, ptr %record.406, i64 1
  %record.409 = load i64, ptr %record.408
  %record.410 = getelementptr i64, ptr %record.406, i64 2
  %record.411 = load i64, ptr %record.410
  call void @pruv_region_push_v1(ptr %regions, ptr %record.407, i64 %record.411, i64 1, i64 0)
  %record.412 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.413 = load ptr, ptr %record.412
  %record.414 = getelementptr i64, ptr %record.412, i64 1
  %record.415 = load i64, ptr %record.414
  %record.416 = getelementptr i64, ptr %record.412, i64 2
  %record.417 = load i64, ptr %record.416
  call void @pruv_region_push_v1(ptr %regions, ptr %record.413, i64 %record.417, i64 24, i64 0)
  br label %record.418.start
record.418.start:
  br label %record.418.loop
record.418.loop:
  %record.418.i = phi i64 [ 0, %record.418.start ], [ %record.418.next, %record.418.latch ]
  %record.419 = icmp eq i64 %record.418.i, %record.415
  br i1 %record.419, label %record.418.done, label %record.418.item
record.418.item:
  %record.420 = getelementptr { ptr, i64, i64 }, ptr %record.413, i64 %record.418.i
  %record.421 = load ptr, ptr %record.420
  %record.422 = getelementptr i64, ptr %record.420, i64 1
  %record.423 = load i64, ptr %record.422
  %record.424 = getelementptr i64, ptr %record.420, i64 2
  %record.425 = load i64, ptr %record.424
  call void @pruv_region_push_v1(ptr %regions, ptr %record.421, i64 %record.425, i64 1, i64 0)
  br label %record.418.latch
record.418.latch:
  %record.418.next = add i64 %record.418.i, 1
  br label %record.418.loop
record.418.done:
  %record.426 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.427 = load ptr, ptr %record.426
  %record.428 = getelementptr i64, ptr %record.426, i64 1
  %record.429 = load i64, ptr %record.428
  %record.430 = getelementptr i64, ptr %record.426, i64 2
  %record.431 = load i64, ptr %record.430
  call void @pruv_region_push_v1(ptr %regions, ptr %record.427, i64 %record.431, i64 24, i64 0)
  br label %record.432.start
record.432.start:
  br label %record.432.loop
record.432.loop:
  %record.432.i = phi i64 [ 0, %record.432.start ], [ %record.432.next, %record.432.latch ]
  %record.433 = icmp eq i64 %record.432.i, %record.429
  br i1 %record.433, label %record.432.done, label %record.432.item
record.432.item:
  %record.434 = getelementptr %pruv_t_Inner, ptr %record.427, i64 %record.432.i
  %record.435 = getelementptr %pruv_t_Inner, ptr %record.434, i32 0, i32 0
  %record.436 = load ptr, ptr %record.435
  %record.437 = getelementptr i64, ptr %record.435, i64 1
  %record.438 = load i64, ptr %record.437
  %record.439 = getelementptr i64, ptr %record.435, i64 2
  %record.440 = load i64, ptr %record.439
  call void @pruv_region_push_v1(ptr %regions, ptr %record.436, i64 %record.440, i64 8, i64 0)
  br label %record.432.latch
record.432.latch:
  %record.432.next = add i64 %record.432.i, 1
  br label %record.432.loop
record.432.done:
  %record.441 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.442 = icmp eq i32 %record.441, 0
  br i1 %record.442, label %record.443.ok, label %record.443.bad
record.443.bad:
  call void @pruv_panic_requires(ptr @.str.4, ptr @.str.2)
  unreachable
record.443.ok:
  %r = call i64 @discard__pruv_body(ptr %a.e)
  ret i64 %r
}

define i64 @pruv_abi_discard__typed(ptr %a.e) alwaysinline {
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
  %record.15 = load i64, ptr %record.14
  %record.16 = icmp ult i64 %record.15, 2
  br i1 %record.16, label %record.17.ok, label %record.17.bad
record.17.bad:
  call void @pruv_panic_repr(i64 %record.15, ptr @.str.0)
  unreachable
record.17.ok:
  %record.18 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.19 = load i8, ptr %record.18
  %record.20 = zext i8 %record.19 to i64
  %record.21 = icmp ult i64 %record.20, 2
  br i1 %record.21, label %record.22.ok, label %record.22.bad
record.22.bad:
  call void @pruv_panic_repr(i64 %record.20, ptr @.str.0)
  unreachable
record.22.ok:
  %record.24 = icmp eq i64 %record.20, 1
  br i1 %record.24, label %record.23.active, label %record.23.done
record.23.active:
  %record.25 = getelementptr i8, ptr %record.18, i64 8
  br label %record.23.done
record.23.done:
  %record.26 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.27 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.28 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.29 = load i8, ptr %record.28
  %record.30 = zext i8 %record.29 to i64
  %record.31 = icmp ult i64 %record.30, 2
  br i1 %record.31, label %record.32.ok, label %record.32.bad
record.32.bad:
  call void @pruv_panic_repr(i64 %record.30, ptr @.str.0)
  unreachable
record.32.ok:
  %record.34 = icmp eq i64 %record.30, 1
  br i1 %record.34, label %record.33.active, label %record.33.done
record.33.active:
  %record.35 = getelementptr i8, ptr %record.28, i64 8
  %record.36 = getelementptr %pruv_t_Inner, ptr %record.35, i32 0, i32 0
  br label %record.33.done
record.33.done:
  %record.37 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.38 = load i8, ptr %record.37
  %record.39 = zext i8 %record.38 to i64
  %record.40 = icmp ult i64 %record.39, 2
  br i1 %record.40, label %record.41.ok, label %record.41.bad
record.41.bad:
  call void @pruv_panic_repr(i64 %record.39, ptr @.str.0)
  unreachable
record.41.ok:
  %record.43 = icmp eq i64 %record.39, 1
  br i1 %record.43, label %record.42.active, label %record.42.done
record.42.active:
  %record.44 = getelementptr i8, ptr %record.37, i64 8
  br label %record.42.done
record.42.done:
  %record.45 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.46 = load i8, ptr %record.45
  %record.47 = zext i8 %record.46 to i64
  %record.48 = icmp ult i64 %record.47, 2
  br i1 %record.48, label %record.49.ok, label %record.49.bad
record.49.bad:
  call void @pruv_panic_repr(i64 %record.47, ptr @.str.0)
  unreachable
record.49.ok:
  %record.51 = icmp eq i64 %record.47, 1
  br i1 %record.51, label %record.50.active, label %record.50.done
record.50.active:
  %record.52 = getelementptr i8, ptr %record.45, i64 1
  br label %record.50.done
record.50.done:
  %record.53 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.54 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.55 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.56 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.57 = load i64, ptr %record.56
  %record.59 = icmp eq i64 %record.57, 1
  br i1 %record.59, label %record.58.active, label %record.58.done
record.58.active:
  %record.60 = getelementptr %pruv_v_EventKind__Text, ptr %record.56, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.60, i64 1, i64 1)
  %record.61 = load ptr, ptr %record.60
  %record.62 = getelementptr i64, ptr %record.60, i64 1
  %record.63 = load i64, ptr %record.62
  br label %record.58.done
record.58.done:
  %record.64 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.65 = load i64, ptr %record.64
  %record.66 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.67 = load i8, ptr %record.66
  %record.68 = zext i8 %record.67 to i64
  %record.70 = icmp eq i64 %record.68, 1
  br i1 %record.70, label %record.69.active, label %record.69.done
record.69.active:
  %record.71 = getelementptr i8, ptr %record.66, i64 8
  br label %record.69.done
record.69.done:
  %record.72 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.72, i64 1, i64 1)
  %record.73 = load ptr, ptr %record.72
  %record.74 = getelementptr i64, ptr %record.72, i64 1
  %record.75 = load i64, ptr %record.74
  %record.76 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.76, i64 8, i64 8)
  %record.77 = load ptr, ptr %record.76
  %record.78 = getelementptr i64, ptr %record.76, i64 1
  %record.79 = load i64, ptr %record.78
  %record.80 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.81 = load i8, ptr %record.80
  %record.82 = zext i8 %record.81 to i64
  %record.84 = icmp eq i64 %record.82, 1
  br i1 %record.84, label %record.83.active, label %record.83.done
record.83.active:
  %record.85 = getelementptr i8, ptr %record.80, i64 8
  %record.86 = getelementptr %pruv_t_Inner, ptr %record.85, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.86, i64 8, i64 8)
  %record.87 = load ptr, ptr %record.86
  %record.88 = getelementptr i64, ptr %record.86, i64 1
  %record.89 = load i64, ptr %record.88
  br label %record.83.done
record.83.done:
  %record.90 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.91 = load i8, ptr %record.90
  %record.92 = zext i8 %record.91 to i64
  %record.94 = icmp eq i64 %record.92, 1
  br i1 %record.94, label %record.93.active, label %record.93.done
record.93.active:
  %record.95 = getelementptr i8, ptr %record.90, i64 8
  call void @pruv_owned_check_v1(ptr %record.95, i64 1, i64 1)
  %record.96 = load ptr, ptr %record.95
  %record.97 = getelementptr i64, ptr %record.95, i64 1
  %record.98 = load i64, ptr %record.97
  br label %record.93.done
record.93.done:
  %record.99 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.100 = load i8, ptr %record.99
  %record.101 = zext i8 %record.100 to i64
  %record.103 = icmp eq i64 %record.101, 1
  br i1 %record.103, label %record.102.active, label %record.102.done
record.102.active:
  %record.104 = getelementptr i8, ptr %record.99, i64 1
  br label %record.102.done
record.102.done:
  %record.105 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.105, i64 1, i64 1)
  %record.106 = load ptr, ptr %record.105
  %record.107 = getelementptr i64, ptr %record.105, i64 1
  %record.108 = load i64, ptr %record.107
  %record.109 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.109, i64 24, i64 8)
  %record.110 = load ptr, ptr %record.109
  %record.111 = getelementptr i64, ptr %record.109, i64 1
  %record.112 = load i64, ptr %record.111
  %record.113 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.113, i64 24, i64 8)
  %record.114 = load ptr, ptr %record.113
  %record.115 = getelementptr i64, ptr %record.113, i64 1
  %record.116 = load i64, ptr %record.115
  %record.117 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.118 = load i64, ptr %record.117
  %record.120 = icmp eq i64 %record.118, 1
  br i1 %record.120, label %record.119.active, label %record.119.done
record.119.active:
  %record.121 = getelementptr %pruv_v_EventKind__Text, ptr %record.117, i32 0, i32 1
  %record.122 = load ptr, ptr %record.121
  %record.123 = getelementptr i64, ptr %record.121, i64 1
  %record.124 = load i64, ptr %record.123
  br label %record.119.done
record.119.done:
  %record.125 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.126 = load i64, ptr %record.125
  %record.127 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.128 = load i8, ptr %record.127
  %record.129 = zext i8 %record.128 to i64
  %record.131 = icmp eq i64 %record.129, 1
  br i1 %record.131, label %record.130.active, label %record.130.done
record.130.active:
  %record.132 = getelementptr i8, ptr %record.127, i64 8
  br label %record.130.done
record.130.done:
  %record.133 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.134 = load ptr, ptr %record.133
  %record.135 = getelementptr i64, ptr %record.133, i64 1
  %record.136 = load i64, ptr %record.135
  %record.137 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.138 = load ptr, ptr %record.137
  %record.139 = getelementptr i64, ptr %record.137, i64 1
  %record.140 = load i64, ptr %record.139
  %record.141 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.142 = load i8, ptr %record.141
  %record.143 = zext i8 %record.142 to i64
  %record.145 = icmp eq i64 %record.143, 1
  br i1 %record.145, label %record.144.active, label %record.144.done
record.144.active:
  %record.146 = getelementptr i8, ptr %record.141, i64 8
  %record.147 = getelementptr %pruv_t_Inner, ptr %record.146, i32 0, i32 0
  %record.148 = load ptr, ptr %record.147
  %record.149 = getelementptr i64, ptr %record.147, i64 1
  %record.150 = load i64, ptr %record.149
  br label %record.144.done
record.144.done:
  %record.151 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.152 = load i8, ptr %record.151
  %record.153 = zext i8 %record.152 to i64
  %record.155 = icmp eq i64 %record.153, 1
  br i1 %record.155, label %record.154.active, label %record.154.done
record.154.active:
  %record.156 = getelementptr i8, ptr %record.151, i64 8
  %record.157 = load ptr, ptr %record.156
  %record.158 = getelementptr i64, ptr %record.156, i64 1
  %record.159 = load i64, ptr %record.158
  br label %record.154.done
record.154.done:
  %record.160 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.161 = load i8, ptr %record.160
  %record.162 = zext i8 %record.161 to i64
  %record.164 = icmp eq i64 %record.162, 1
  br i1 %record.164, label %record.163.active, label %record.163.done
record.163.active:
  %record.165 = getelementptr i8, ptr %record.160, i64 1
  br label %record.163.done
record.163.done:
  %record.166 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.167 = load ptr, ptr %record.166
  %record.168 = getelementptr i64, ptr %record.166, i64 1
  %record.169 = load i64, ptr %record.168
  %record.170 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.171 = load ptr, ptr %record.170
  %record.172 = getelementptr i64, ptr %record.170, i64 1
  %record.173 = load i64, ptr %record.172
  br label %record.174.start
record.174.start:
  br label %record.174.loop
record.174.loop:
  %record.174.i = phi i64 [ 0, %record.174.start ], [ %record.174.next, %record.174.latch ]
  %record.175 = icmp eq i64 %record.174.i, %record.173
  br i1 %record.175, label %record.174.done, label %record.174.item
record.174.item:
  %record.176 = getelementptr { ptr, i64, i64 }, ptr %record.171, i64 %record.174.i
  call void @pruv_owned_check_v1(ptr %record.176, i64 1, i64 1)
  %record.177 = load ptr, ptr %record.176
  %record.178 = getelementptr i64, ptr %record.176, i64 1
  %record.179 = load i64, ptr %record.178
  %record.180 = load ptr, ptr %record.176
  %record.181 = getelementptr i64, ptr %record.176, i64 1
  %record.182 = load i64, ptr %record.181
  br label %record.174.latch
record.174.latch:
  %record.174.next = add i64 %record.174.i, 1
  br label %record.174.loop
record.174.done:
  %record.183 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.184 = load ptr, ptr %record.183
  %record.185 = getelementptr i64, ptr %record.183, i64 1
  %record.186 = load i64, ptr %record.185
  br label %record.187.start
record.187.start:
  br label %record.187.loop
record.187.loop:
  %record.187.i = phi i64 [ 0, %record.187.start ], [ %record.187.next, %record.187.latch ]
  %record.188 = icmp eq i64 %record.187.i, %record.186
  br i1 %record.188, label %record.187.done, label %record.187.item
record.187.item:
  %record.189 = getelementptr %pruv_t_Inner, ptr %record.184, i64 %record.187.i
  %record.190 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.191 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.191, i64 8, i64 8)
  %record.192 = load ptr, ptr %record.191
  %record.193 = getelementptr i64, ptr %record.191, i64 1
  %record.194 = load i64, ptr %record.193
  %record.195 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.196 = load ptr, ptr %record.195
  %record.197 = getelementptr i64, ptr %record.195, i64 1
  %record.198 = load i64, ptr %record.197
  br label %record.187.latch
record.187.latch:
  %record.187.next = add i64 %record.187.i, 1
  br label %record.187.loop
record.187.done:
  %record.199 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.200 = load i64, ptr %record.199
  %record.202 = icmp eq i64 %record.200, 1
  br i1 %record.202, label %record.201.active, label %record.201.done
record.201.active:
  %record.203 = getelementptr %pruv_v_EventKind__Text, ptr %record.199, i32 0, i32 1
  %record.204 = load ptr, ptr %record.203
  %record.205 = getelementptr i64, ptr %record.203, i64 1
  %record.206 = load i64, ptr %record.205
  br label %record.201.done
record.201.done:
  %record.207 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.208 = load i64, ptr %record.207
  %record.209 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.210 = load i8, ptr %record.209
  %record.211 = zext i8 %record.210 to i64
  %record.213 = icmp eq i64 %record.211, 1
  br i1 %record.213, label %record.212.active, label %record.212.done
record.212.active:
  %record.214 = getelementptr i8, ptr %record.209, i64 8
  br label %record.212.done
record.212.done:
  %record.215 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.216 = load ptr, ptr %record.215
  %record.217 = getelementptr i64, ptr %record.215, i64 1
  %record.218 = load i64, ptr %record.217
  %record.219 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.220 = load ptr, ptr %record.219
  %record.221 = getelementptr i64, ptr %record.219, i64 1
  %record.222 = load i64, ptr %record.221
  %record.223 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.224 = load i8, ptr %record.223
  %record.225 = zext i8 %record.224 to i64
  %record.227 = icmp eq i64 %record.225, 1
  br i1 %record.227, label %record.226.active, label %record.226.done
record.226.active:
  %record.228 = getelementptr i8, ptr %record.223, i64 8
  %record.229 = getelementptr %pruv_t_Inner, ptr %record.228, i32 0, i32 0
  %record.230 = load ptr, ptr %record.229
  %record.231 = getelementptr i64, ptr %record.229, i64 1
  %record.232 = load i64, ptr %record.231
  br label %record.226.done
record.226.done:
  %record.233 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.234 = load i8, ptr %record.233
  %record.235 = zext i8 %record.234 to i64
  %record.237 = icmp eq i64 %record.235, 1
  br i1 %record.237, label %record.236.active, label %record.236.done
record.236.active:
  %record.238 = getelementptr i8, ptr %record.233, i64 8
  %record.239 = load ptr, ptr %record.238
  %record.240 = getelementptr i64, ptr %record.238, i64 1
  %record.241 = load i64, ptr %record.240
  br label %record.236.done
record.236.done:
  %record.242 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.243 = load i8, ptr %record.242
  %record.244 = zext i8 %record.243 to i64
  %record.246 = icmp eq i64 %record.244, 1
  br i1 %record.246, label %record.245.active, label %record.245.done
record.245.active:
  %record.247 = getelementptr i8, ptr %record.242, i64 1
  call void @pruv_check_bool(ptr %record.247, i64 1)
  br label %record.245.done
record.245.done:
  %record.248 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.249 = load ptr, ptr %record.248
  %record.250 = getelementptr i64, ptr %record.248, i64 1
  %record.251 = load i64, ptr %record.250
  call void @pruv_check_bool(ptr %record.249, i64 %record.251)
  %record.252 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.253 = load ptr, ptr %record.252
  %record.254 = getelementptr i64, ptr %record.252, i64 1
  %record.255 = load i64, ptr %record.254
  br label %record.256.start
record.256.start:
  br label %record.256.loop
record.256.loop:
  %record.256.i = phi i64 [ 0, %record.256.start ], [ %record.256.next, %record.256.latch ]
  %record.257 = icmp eq i64 %record.256.i, %record.255
  br i1 %record.257, label %record.256.done, label %record.256.item
record.256.item:
  %record.258 = getelementptr { ptr, i64, i64 }, ptr %record.253, i64 %record.256.i
  %record.259 = load ptr, ptr %record.258
  %record.260 = getelementptr i64, ptr %record.258, i64 1
  %record.261 = load i64, ptr %record.260
  br label %record.256.latch
record.256.latch:
  %record.256.next = add i64 %record.256.i, 1
  br label %record.256.loop
record.256.done:
  %record.262 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.263 = load ptr, ptr %record.262
  %record.264 = getelementptr i64, ptr %record.262, i64 1
  %record.265 = load i64, ptr %record.264
  br label %record.266.start
record.266.start:
  br label %record.266.loop
record.266.loop:
  %record.266.i = phi i64 [ 0, %record.266.start ], [ %record.266.next, %record.266.latch ]
  %record.267 = icmp eq i64 %record.266.i, %record.265
  br i1 %record.267, label %record.266.done, label %record.266.item
record.266.item:
  %record.268 = getelementptr %pruv_t_Inner, ptr %record.263, i64 %record.266.i
  %record.269 = getelementptr %pruv_t_Inner, ptr %record.268, i32 0, i32 0
  %record.270 = load ptr, ptr %record.269
  %record.271 = getelementptr i64, ptr %record.269, i64 1
  %record.272 = load i64, ptr %record.271
  br label %record.266.latch
record.266.latch:
  %record.266.next = add i64 %record.266.i, 1
  br label %record.266.loop
record.266.done:
  %record.273 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.274 = load i64, ptr %record.273
  %record.276 = icmp eq i64 %record.274, 1
  br i1 %record.276, label %record.275.active, label %record.275.done
record.275.active:
  %record.277 = getelementptr %pruv_v_EventKind__Text, ptr %record.273, i32 0, i32 1
  %record.278 = load ptr, ptr %record.277
  %record.279 = getelementptr i64, ptr %record.277, i64 1
  %record.280 = load i64, ptr %record.279
  call void @pruv_check_utf8(ptr %record.278, i64 %record.280)
  br label %record.275.done
record.275.done:
  %record.281 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.282 = load i64, ptr %record.281
  %record.283 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.284 = load i8, ptr %record.283
  %record.285 = zext i8 %record.284 to i64
  %record.287 = icmp eq i64 %record.285, 1
  br i1 %record.287, label %record.286.active, label %record.286.done
record.286.active:
  %record.288 = getelementptr i8, ptr %record.283, i64 8
  br label %record.286.done
record.286.done:
  %record.289 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.290 = load ptr, ptr %record.289
  %record.291 = getelementptr i64, ptr %record.289, i64 1
  %record.292 = load i64, ptr %record.291
  call void @pruv_check_utf8(ptr %record.290, i64 %record.292)
  %record.293 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.294 = load ptr, ptr %record.293
  %record.295 = getelementptr i64, ptr %record.293, i64 1
  %record.296 = load i64, ptr %record.295
  %record.297 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.298 = load i8, ptr %record.297
  %record.299 = zext i8 %record.298 to i64
  %record.301 = icmp eq i64 %record.299, 1
  br i1 %record.301, label %record.300.active, label %record.300.done
record.300.active:
  %record.302 = getelementptr i8, ptr %record.297, i64 8
  %record.303 = getelementptr %pruv_t_Inner, ptr %record.302, i32 0, i32 0
  %record.304 = load ptr, ptr %record.303
  %record.305 = getelementptr i64, ptr %record.303, i64 1
  %record.306 = load i64, ptr %record.305
  br label %record.300.done
record.300.done:
  %record.307 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.308 = load i8, ptr %record.307
  %record.309 = zext i8 %record.308 to i64
  %record.311 = icmp eq i64 %record.309, 1
  br i1 %record.311, label %record.310.active, label %record.310.done
record.310.active:
  %record.312 = getelementptr i8, ptr %record.307, i64 8
  %record.313 = load ptr, ptr %record.312
  %record.314 = getelementptr i64, ptr %record.312, i64 1
  %record.315 = load i64, ptr %record.314
  call void @pruv_check_utf8(ptr %record.313, i64 %record.315)
  br label %record.310.done
record.310.done:
  %record.316 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.317 = load i8, ptr %record.316
  %record.318 = zext i8 %record.317 to i64
  %record.320 = icmp eq i64 %record.318, 1
  br i1 %record.320, label %record.319.active, label %record.319.done
record.319.active:
  %record.321 = getelementptr i8, ptr %record.316, i64 1
  br label %record.319.done
record.319.done:
  %record.322 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.323 = load ptr, ptr %record.322
  %record.324 = getelementptr i64, ptr %record.322, i64 1
  %record.325 = load i64, ptr %record.324
  %record.326 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.327 = load ptr, ptr %record.326
  %record.328 = getelementptr i64, ptr %record.326, i64 1
  %record.329 = load i64, ptr %record.328
  br label %record.330.start
record.330.start:
  br label %record.330.loop
record.330.loop:
  %record.330.i = phi i64 [ 0, %record.330.start ], [ %record.330.next, %record.330.latch ]
  %record.331 = icmp eq i64 %record.330.i, %record.329
  br i1 %record.331, label %record.330.done, label %record.330.item
record.330.item:
  %record.332 = getelementptr { ptr, i64, i64 }, ptr %record.327, i64 %record.330.i
  %record.333 = load ptr, ptr %record.332
  %record.334 = getelementptr i64, ptr %record.332, i64 1
  %record.335 = load i64, ptr %record.334
  call void @pruv_check_utf8(ptr %record.333, i64 %record.335)
  br label %record.330.latch
record.330.latch:
  %record.330.next = add i64 %record.330.i, 1
  br label %record.330.loop
record.330.done:
  %record.336 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.337 = load ptr, ptr %record.336
  %record.338 = getelementptr i64, ptr %record.336, i64 1
  %record.339 = load i64, ptr %record.338
  br label %record.340.start
record.340.start:
  br label %record.340.loop
record.340.loop:
  %record.340.i = phi i64 [ 0, %record.340.start ], [ %record.340.next, %record.340.latch ]
  %record.341 = icmp eq i64 %record.340.i, %record.339
  br i1 %record.341, label %record.340.done, label %record.340.item
record.340.item:
  %record.342 = getelementptr %pruv_t_Inner, ptr %record.337, i64 %record.340.i
  %record.343 = getelementptr %pruv_t_Inner, ptr %record.342, i32 0, i32 0
  %record.344 = load ptr, ptr %record.343
  %record.345 = getelementptr i64, ptr %record.343, i64 1
  %record.346 = load i64, ptr %record.345
  br label %record.340.latch
record.340.latch:
  %record.340.next = add i64 %record.340.i, 1
  br label %record.340.loop
record.340.done:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  %record.347 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.348 = load i64, ptr %record.347
  %record.350 = icmp eq i64 %record.348, 1
  br i1 %record.350, label %record.349.active, label %record.349.done
record.349.active:
  %record.351 = getelementptr %pruv_v_EventKind__Text, ptr %record.347, i32 0, i32 1
  %record.352 = load ptr, ptr %record.351
  %record.353 = getelementptr i64, ptr %record.351, i64 1
  %record.354 = load i64, ptr %record.353
  %record.355 = getelementptr i64, ptr %record.351, i64 2
  %record.356 = load i64, ptr %record.355
  call void @pruv_region_push_v1(ptr %regions, ptr %record.352, i64 %record.356, i64 1, i64 0)
  br label %record.349.done
record.349.done:
  %record.357 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.358 = load i64, ptr %record.357
  %record.359 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.360 = load i8, ptr %record.359
  %record.361 = zext i8 %record.360 to i64
  %record.363 = icmp eq i64 %record.361, 1
  br i1 %record.363, label %record.362.active, label %record.362.done
record.362.active:
  %record.364 = getelementptr i8, ptr %record.359, i64 8
  br label %record.362.done
record.362.done:
  %record.365 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.366 = load ptr, ptr %record.365
  %record.367 = getelementptr i64, ptr %record.365, i64 1
  %record.368 = load i64, ptr %record.367
  %record.369 = getelementptr i64, ptr %record.365, i64 2
  %record.370 = load i64, ptr %record.369
  call void @pruv_region_push_v1(ptr %regions, ptr %record.366, i64 %record.370, i64 1, i64 0)
  %record.371 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.372 = load ptr, ptr %record.371
  %record.373 = getelementptr i64, ptr %record.371, i64 1
  %record.374 = load i64, ptr %record.373
  %record.375 = getelementptr i64, ptr %record.371, i64 2
  %record.376 = load i64, ptr %record.375
  call void @pruv_region_push_v1(ptr %regions, ptr %record.372, i64 %record.376, i64 8, i64 0)
  %record.377 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.378 = load i8, ptr %record.377
  %record.379 = zext i8 %record.378 to i64
  %record.381 = icmp eq i64 %record.379, 1
  br i1 %record.381, label %record.380.active, label %record.380.done
record.380.active:
  %record.382 = getelementptr i8, ptr %record.377, i64 8
  %record.383 = getelementptr %pruv_t_Inner, ptr %record.382, i32 0, i32 0
  %record.384 = load ptr, ptr %record.383
  %record.385 = getelementptr i64, ptr %record.383, i64 1
  %record.386 = load i64, ptr %record.385
  %record.387 = getelementptr i64, ptr %record.383, i64 2
  %record.388 = load i64, ptr %record.387
  call void @pruv_region_push_v1(ptr %regions, ptr %record.384, i64 %record.388, i64 8, i64 0)
  br label %record.380.done
record.380.done:
  %record.389 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.390 = load i8, ptr %record.389
  %record.391 = zext i8 %record.390 to i64
  %record.393 = icmp eq i64 %record.391, 1
  br i1 %record.393, label %record.392.active, label %record.392.done
record.392.active:
  %record.394 = getelementptr i8, ptr %record.389, i64 8
  %record.395 = load ptr, ptr %record.394
  %record.396 = getelementptr i64, ptr %record.394, i64 1
  %record.397 = load i64, ptr %record.396
  %record.398 = getelementptr i64, ptr %record.394, i64 2
  %record.399 = load i64, ptr %record.398
  call void @pruv_region_push_v1(ptr %regions, ptr %record.395, i64 %record.399, i64 1, i64 0)
  br label %record.392.done
record.392.done:
  %record.400 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.401 = load i8, ptr %record.400
  %record.402 = zext i8 %record.401 to i64
  %record.404 = icmp eq i64 %record.402, 1
  br i1 %record.404, label %record.403.active, label %record.403.done
record.403.active:
  %record.405 = getelementptr i8, ptr %record.400, i64 1
  br label %record.403.done
record.403.done:
  %record.406 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.407 = load ptr, ptr %record.406
  %record.408 = getelementptr i64, ptr %record.406, i64 1
  %record.409 = load i64, ptr %record.408
  %record.410 = getelementptr i64, ptr %record.406, i64 2
  %record.411 = load i64, ptr %record.410
  call void @pruv_region_push_v1(ptr %regions, ptr %record.407, i64 %record.411, i64 1, i64 0)
  %record.412 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.413 = load ptr, ptr %record.412
  %record.414 = getelementptr i64, ptr %record.412, i64 1
  %record.415 = load i64, ptr %record.414
  %record.416 = getelementptr i64, ptr %record.412, i64 2
  %record.417 = load i64, ptr %record.416
  call void @pruv_region_push_v1(ptr %regions, ptr %record.413, i64 %record.417, i64 24, i64 0)
  br label %record.418.start
record.418.start:
  br label %record.418.loop
record.418.loop:
  %record.418.i = phi i64 [ 0, %record.418.start ], [ %record.418.next, %record.418.latch ]
  %record.419 = icmp eq i64 %record.418.i, %record.415
  br i1 %record.419, label %record.418.done, label %record.418.item
record.418.item:
  %record.420 = getelementptr { ptr, i64, i64 }, ptr %record.413, i64 %record.418.i
  %record.421 = load ptr, ptr %record.420
  %record.422 = getelementptr i64, ptr %record.420, i64 1
  %record.423 = load i64, ptr %record.422
  %record.424 = getelementptr i64, ptr %record.420, i64 2
  %record.425 = load i64, ptr %record.424
  call void @pruv_region_push_v1(ptr %regions, ptr %record.421, i64 %record.425, i64 1, i64 0)
  br label %record.418.latch
record.418.latch:
  %record.418.next = add i64 %record.418.i, 1
  br label %record.418.loop
record.418.done:
  %record.426 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.427 = load ptr, ptr %record.426
  %record.428 = getelementptr i64, ptr %record.426, i64 1
  %record.429 = load i64, ptr %record.428
  %record.430 = getelementptr i64, ptr %record.426, i64 2
  %record.431 = load i64, ptr %record.430
  call void @pruv_region_push_v1(ptr %regions, ptr %record.427, i64 %record.431, i64 24, i64 0)
  br label %record.432.start
record.432.start:
  br label %record.432.loop
record.432.loop:
  %record.432.i = phi i64 [ 0, %record.432.start ], [ %record.432.next, %record.432.latch ]
  %record.433 = icmp eq i64 %record.432.i, %record.429
  br i1 %record.433, label %record.432.done, label %record.432.item
record.432.item:
  %record.434 = getelementptr %pruv_t_Inner, ptr %record.427, i64 %record.432.i
  %record.435 = getelementptr %pruv_t_Inner, ptr %record.434, i32 0, i32 0
  %record.436 = load ptr, ptr %record.435
  %record.437 = getelementptr i64, ptr %record.435, i64 1
  %record.438 = load i64, ptr %record.437
  %record.439 = getelementptr i64, ptr %record.435, i64 2
  %record.440 = load i64, ptr %record.439
  call void @pruv_region_push_v1(ptr %regions, ptr %record.436, i64 %record.440, i64 8, i64 0)
  br label %record.432.latch
record.432.latch:
  %record.432.next = add i64 %record.432.i, 1
  br label %record.432.loop
record.432.done:
  %record.441 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.442 = icmp eq i32 %record.441, 0
  br i1 %record.442, label %record.443.ok, label %record.443.bad
record.443.bad:
  call void @pruv_panic_requires(ptr @.str.4, ptr @.str.2)
  unreachable
record.443.ok:
  %r = call i64 @discard__pruv_body(ptr %a.e)
  ret i64 %r
}

define internal i64 @read_rows__pruv_body(ptr nocapture readonly %p.v) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.v
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  ret i64 %t2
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
  br label %record.7.start
record.7.start:
  br label %record.7.loop
record.7.loop:
  %record.7.i = phi i64 [ 0, %record.7.start ], [ %record.7.next, %record.7.latch ]
  %record.8 = icmp eq i64 %record.7.i, %record.6
  br i1 %record.8, label %record.7.done, label %record.7.item
record.7.item:
  %record.9 = getelementptr %pruv_t_Event, ptr %record.4, i64 %record.7.i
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
  %record.18 = load i64, ptr %record.17
  %record.19 = icmp ult i64 %record.18, 2
  br i1 %record.19, label %record.20.ok, label %record.20.bad
record.20.bad:
  call void @pruv_panic_repr(i64 %record.18, ptr @.str.0)
  unreachable
record.20.ok:
  %record.21 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.22 = load i8, ptr %record.21
  %record.23 = zext i8 %record.22 to i64
  %record.24 = icmp ult i64 %record.23, 2
  br i1 %record.24, label %record.25.ok, label %record.25.bad
record.25.bad:
  call void @pruv_panic_repr(i64 %record.23, ptr @.str.0)
  unreachable
record.25.ok:
  %record.27 = icmp eq i64 %record.23, 1
  br i1 %record.27, label %record.26.active, label %record.26.done
record.26.active:
  %record.28 = getelementptr i8, ptr %record.21, i64 8
  br label %record.26.done
record.26.done:
  %record.29 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  %record.30 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  %record.31 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
  %record.32 = load i8, ptr %record.31
  %record.33 = zext i8 %record.32 to i64
  %record.34 = icmp ult i64 %record.33, 2
  br i1 %record.34, label %record.35.ok, label %record.35.bad
record.35.bad:
  call void @pruv_panic_repr(i64 %record.33, ptr @.str.0)
  unreachable
record.35.ok:
  %record.37 = icmp eq i64 %record.33, 1
  br i1 %record.37, label %record.36.active, label %record.36.done
record.36.active:
  %record.38 = getelementptr i8, ptr %record.31, i64 8
  %record.39 = getelementptr %pruv_t_Inner, ptr %record.38, i32 0, i32 0
  br label %record.36.done
record.36.done:
  %record.40 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
  %record.41 = load i8, ptr %record.40
  %record.42 = zext i8 %record.41 to i64
  %record.43 = icmp ult i64 %record.42, 2
  br i1 %record.43, label %record.44.ok, label %record.44.bad
record.44.bad:
  call void @pruv_panic_repr(i64 %record.42, ptr @.str.0)
  unreachable
record.44.ok:
  %record.46 = icmp eq i64 %record.42, 1
  br i1 %record.46, label %record.45.active, label %record.45.done
record.45.active:
  %record.47 = getelementptr i8, ptr %record.40, i64 8
  br label %record.45.done
record.45.done:
  %record.48 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.49 = load i8, ptr %record.48
  %record.50 = zext i8 %record.49 to i64
  %record.51 = icmp ult i64 %record.50, 2
  br i1 %record.51, label %record.52.ok, label %record.52.bad
record.52.bad:
  call void @pruv_panic_repr(i64 %record.50, ptr @.str.0)
  unreachable
record.52.ok:
  %record.54 = icmp eq i64 %record.50, 1
  br i1 %record.54, label %record.53.active, label %record.53.done
record.53.active:
  %record.55 = getelementptr i8, ptr %record.48, i64 1
  br label %record.53.done
record.53.done:
  %record.56 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  %record.57 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  %record.58 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  %record.59 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 0
  %record.60 = load i64, ptr %record.59
  %record.62 = icmp eq i64 %record.60, 1
  br i1 %record.62, label %record.61.active, label %record.61.done
record.61.active:
  %record.63 = getelementptr %pruv_v_EventKind__Text, ptr %record.59, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.63, i64 1, i64 1)
  %record.64 = load ptr, ptr %record.63
  %record.65 = getelementptr i64, ptr %record.63, i64 1
  %record.66 = load i64, ptr %record.65
  br label %record.61.done
record.61.done:
  %record.67 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 1
  %record.68 = load i64, ptr %record.67
  %record.69 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.70 = load i8, ptr %record.69
  %record.71 = zext i8 %record.70 to i64
  %record.73 = icmp eq i64 %record.71, 1
  br i1 %record.73, label %record.72.active, label %record.72.done
record.72.active:
  %record.74 = getelementptr i8, ptr %record.69, i64 8
  br label %record.72.done
record.72.done:
  %record.75 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.75, i64 1, i64 1)
  %record.76 = load ptr, ptr %record.75
  %record.77 = getelementptr i64, ptr %record.75, i64 1
  %record.78 = load i64, ptr %record.77
  %record.79 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.79, i64 8, i64 8)
  %record.80 = load ptr, ptr %record.79
  %record.81 = getelementptr i64, ptr %record.79, i64 1
  %record.82 = load i64, ptr %record.81
  %record.83 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
  %record.84 = load i8, ptr %record.83
  %record.85 = zext i8 %record.84 to i64
  %record.87 = icmp eq i64 %record.85, 1
  br i1 %record.87, label %record.86.active, label %record.86.done
record.86.active:
  %record.88 = getelementptr i8, ptr %record.83, i64 8
  %record.89 = getelementptr %pruv_t_Inner, ptr %record.88, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.89, i64 8, i64 8)
  %record.90 = load ptr, ptr %record.89
  %record.91 = getelementptr i64, ptr %record.89, i64 1
  %record.92 = load i64, ptr %record.91
  br label %record.86.done
record.86.done:
  %record.93 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
  %record.94 = load i8, ptr %record.93
  %record.95 = zext i8 %record.94 to i64
  %record.97 = icmp eq i64 %record.95, 1
  br i1 %record.97, label %record.96.active, label %record.96.done
record.96.active:
  %record.98 = getelementptr i8, ptr %record.93, i64 8
  call void @pruv_owned_check_v1(ptr %record.98, i64 1, i64 1)
  %record.99 = load ptr, ptr %record.98
  %record.100 = getelementptr i64, ptr %record.98, i64 1
  %record.101 = load i64, ptr %record.100
  br label %record.96.done
record.96.done:
  %record.102 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.103 = load i8, ptr %record.102
  %record.104 = zext i8 %record.103 to i64
  %record.106 = icmp eq i64 %record.104, 1
  br i1 %record.106, label %record.105.active, label %record.105.done
record.105.active:
  %record.107 = getelementptr i8, ptr %record.102, i64 1
  br label %record.105.done
record.105.done:
  %record.108 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.108, i64 1, i64 1)
  %record.109 = load ptr, ptr %record.108
  %record.110 = getelementptr i64, ptr %record.108, i64 1
  %record.111 = load i64, ptr %record.110
  %record.112 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.112, i64 24, i64 8)
  %record.113 = load ptr, ptr %record.112
  %record.114 = getelementptr i64, ptr %record.112, i64 1
  %record.115 = load i64, ptr %record.114
  %record.116 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.116, i64 24, i64 8)
  %record.117 = load ptr, ptr %record.116
  %record.118 = getelementptr i64, ptr %record.116, i64 1
  %record.119 = load i64, ptr %record.118
  %record.120 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 0
  %record.121 = load i64, ptr %record.120
  %record.123 = icmp eq i64 %record.121, 1
  br i1 %record.123, label %record.122.active, label %record.122.done
record.122.active:
  %record.124 = getelementptr %pruv_v_EventKind__Text, ptr %record.120, i32 0, i32 1
  %record.125 = load ptr, ptr %record.124
  %record.126 = getelementptr i64, ptr %record.124, i64 1
  %record.127 = load i64, ptr %record.126
  br label %record.122.done
record.122.done:
  %record.128 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 1
  %record.129 = load i64, ptr %record.128
  %record.130 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.131 = load i8, ptr %record.130
  %record.132 = zext i8 %record.131 to i64
  %record.134 = icmp eq i64 %record.132, 1
  br i1 %record.134, label %record.133.active, label %record.133.done
record.133.active:
  %record.135 = getelementptr i8, ptr %record.130, i64 8
  br label %record.133.done
record.133.done:
  %record.136 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  %record.137 = load ptr, ptr %record.136
  %record.138 = getelementptr i64, ptr %record.136, i64 1
  %record.139 = load i64, ptr %record.138
  %record.140 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  %record.141 = load ptr, ptr %record.140
  %record.142 = getelementptr i64, ptr %record.140, i64 1
  %record.143 = load i64, ptr %record.142
  %record.144 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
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
  %record.154 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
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
  %record.163 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.164 = load i8, ptr %record.163
  %record.165 = zext i8 %record.164 to i64
  %record.167 = icmp eq i64 %record.165, 1
  br i1 %record.167, label %record.166.active, label %record.166.done
record.166.active:
  %record.168 = getelementptr i8, ptr %record.163, i64 1
  br label %record.166.done
record.166.done:
  %record.169 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  %record.170 = load ptr, ptr %record.169
  %record.171 = getelementptr i64, ptr %record.169, i64 1
  %record.172 = load i64, ptr %record.171
  %record.173 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  %record.174 = load ptr, ptr %record.173
  %record.175 = getelementptr i64, ptr %record.173, i64 1
  %record.176 = load i64, ptr %record.175
  br label %record.177.start
record.177.start:
  br label %record.177.loop
record.177.loop:
  %record.177.i = phi i64 [ 0, %record.177.start ], [ %record.177.next, %record.177.latch ]
  %record.178 = icmp eq i64 %record.177.i, %record.176
  br i1 %record.178, label %record.177.done, label %record.177.item
record.177.item:
  %record.179 = getelementptr { ptr, i64, i64 }, ptr %record.174, i64 %record.177.i
  call void @pruv_owned_check_v1(ptr %record.179, i64 1, i64 1)
  %record.180 = load ptr, ptr %record.179
  %record.181 = getelementptr i64, ptr %record.179, i64 1
  %record.182 = load i64, ptr %record.181
  %record.183 = load ptr, ptr %record.179
  %record.184 = getelementptr i64, ptr %record.179, i64 1
  %record.185 = load i64, ptr %record.184
  br label %record.177.latch
record.177.latch:
  %record.177.next = add i64 %record.177.i, 1
  br label %record.177.loop
record.177.done:
  %record.186 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  %record.187 = load ptr, ptr %record.186
  %record.188 = getelementptr i64, ptr %record.186, i64 1
  %record.189 = load i64, ptr %record.188
  br label %record.190.start
record.190.start:
  br label %record.190.loop
record.190.loop:
  %record.190.i = phi i64 [ 0, %record.190.start ], [ %record.190.next, %record.190.latch ]
  %record.191 = icmp eq i64 %record.190.i, %record.189
  br i1 %record.191, label %record.190.done, label %record.190.item
record.190.item:
  %record.192 = getelementptr %pruv_t_Inner, ptr %record.187, i64 %record.190.i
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
  br label %record.190.latch
record.190.latch:
  %record.190.next = add i64 %record.190.i, 1
  br label %record.190.loop
record.190.done:
  br label %record.7.latch
record.7.latch:
  %record.7.next = add i64 %record.7.i, 1
  br label %record.7.loop
record.7.done:
  call void @pruv_owned_check_v1(ptr %a.v, i64 248, i64 8)
  %record.202 = load ptr, ptr %a.v
  %record.203 = getelementptr i64, ptr %a.v, i64 1
  %record.204 = load i64, ptr %record.203
  br label %record.205.start
record.205.start:
  br label %record.205.loop
record.205.loop:
  %record.205.i = phi i64 [ 0, %record.205.start ], [ %record.205.next, %record.205.latch ]
  %record.206 = icmp eq i64 %record.205.i, %record.204
  br i1 %record.206, label %record.205.done, label %record.205.item
record.205.item:
  %record.207 = getelementptr %pruv_t_Event, ptr %record.202, i64 %record.205.i
  %record.208 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 0
  %record.209 = load i64, ptr %record.208
  %record.211 = icmp eq i64 %record.209, 1
  br i1 %record.211, label %record.210.active, label %record.210.done
record.210.active:
  %record.212 = getelementptr %pruv_v_EventKind__Text, ptr %record.208, i32 0, i32 1
  %record.213 = load ptr, ptr %record.212
  %record.214 = getelementptr i64, ptr %record.212, i64 1
  %record.215 = load i64, ptr %record.214
  br label %record.210.done
record.210.done:
  %record.216 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 1
  %record.217 = load i64, ptr %record.216
  %record.218 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 2
  %record.219 = load i8, ptr %record.218
  %record.220 = zext i8 %record.219 to i64
  %record.222 = icmp eq i64 %record.220, 1
  br i1 %record.222, label %record.221.active, label %record.221.done
record.221.active:
  %record.223 = getelementptr i8, ptr %record.218, i64 8
  br label %record.221.done
record.221.done:
  %record.224 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 3
  %record.225 = load ptr, ptr %record.224
  %record.226 = getelementptr i64, ptr %record.224, i64 1
  %record.227 = load i64, ptr %record.226
  %record.228 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 4
  %record.229 = load ptr, ptr %record.228
  %record.230 = getelementptr i64, ptr %record.228, i64 1
  %record.231 = load i64, ptr %record.230
  %record.232 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 5
  %record.233 = load i8, ptr %record.232
  %record.234 = zext i8 %record.233 to i64
  %record.236 = icmp eq i64 %record.234, 1
  br i1 %record.236, label %record.235.active, label %record.235.done
record.235.active:
  %record.237 = getelementptr i8, ptr %record.232, i64 8
  %record.238 = getelementptr %pruv_t_Inner, ptr %record.237, i32 0, i32 0
  %record.239 = load ptr, ptr %record.238
  %record.240 = getelementptr i64, ptr %record.238, i64 1
  %record.241 = load i64, ptr %record.240
  br label %record.235.done
record.235.done:
  %record.242 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 6
  %record.243 = load i8, ptr %record.242
  %record.244 = zext i8 %record.243 to i64
  %record.246 = icmp eq i64 %record.244, 1
  br i1 %record.246, label %record.245.active, label %record.245.done
record.245.active:
  %record.247 = getelementptr i8, ptr %record.242, i64 8
  %record.248 = load ptr, ptr %record.247
  %record.249 = getelementptr i64, ptr %record.247, i64 1
  %record.250 = load i64, ptr %record.249
  br label %record.245.done
record.245.done:
  %record.251 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 7
  %record.252 = load i8, ptr %record.251
  %record.253 = zext i8 %record.252 to i64
  %record.255 = icmp eq i64 %record.253, 1
  br i1 %record.255, label %record.254.active, label %record.254.done
record.254.active:
  %record.256 = getelementptr i8, ptr %record.251, i64 1
  call void @pruv_check_bool(ptr %record.256, i64 1)
  br label %record.254.done
record.254.done:
  %record.257 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 8
  %record.258 = load ptr, ptr %record.257
  %record.259 = getelementptr i64, ptr %record.257, i64 1
  %record.260 = load i64, ptr %record.259
  call void @pruv_check_bool(ptr %record.258, i64 %record.260)
  %record.261 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 9
  %record.262 = load ptr, ptr %record.261
  %record.263 = getelementptr i64, ptr %record.261, i64 1
  %record.264 = load i64, ptr %record.263
  br label %record.265.start
record.265.start:
  br label %record.265.loop
record.265.loop:
  %record.265.i = phi i64 [ 0, %record.265.start ], [ %record.265.next, %record.265.latch ]
  %record.266 = icmp eq i64 %record.265.i, %record.264
  br i1 %record.266, label %record.265.done, label %record.265.item
record.265.item:
  %record.267 = getelementptr { ptr, i64, i64 }, ptr %record.262, i64 %record.265.i
  %record.268 = load ptr, ptr %record.267
  %record.269 = getelementptr i64, ptr %record.267, i64 1
  %record.270 = load i64, ptr %record.269
  br label %record.265.latch
record.265.latch:
  %record.265.next = add i64 %record.265.i, 1
  br label %record.265.loop
record.265.done:
  %record.271 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 10
  %record.272 = load ptr, ptr %record.271
  %record.273 = getelementptr i64, ptr %record.271, i64 1
  %record.274 = load i64, ptr %record.273
  br label %record.275.start
record.275.start:
  br label %record.275.loop
record.275.loop:
  %record.275.i = phi i64 [ 0, %record.275.start ], [ %record.275.next, %record.275.latch ]
  %record.276 = icmp eq i64 %record.275.i, %record.274
  br i1 %record.276, label %record.275.done, label %record.275.item
record.275.item:
  %record.277 = getelementptr %pruv_t_Inner, ptr %record.272, i64 %record.275.i
  %record.278 = getelementptr %pruv_t_Inner, ptr %record.277, i32 0, i32 0
  %record.279 = load ptr, ptr %record.278
  %record.280 = getelementptr i64, ptr %record.278, i64 1
  %record.281 = load i64, ptr %record.280
  br label %record.275.latch
record.275.latch:
  %record.275.next = add i64 %record.275.i, 1
  br label %record.275.loop
record.275.done:
  br label %record.205.latch
record.205.latch:
  %record.205.next = add i64 %record.205.i, 1
  br label %record.205.loop
record.205.done:
  %record.282 = load ptr, ptr %a.v
  %record.283 = getelementptr i64, ptr %a.v, i64 1
  %record.284 = load i64, ptr %record.283
  br label %record.285.start
record.285.start:
  br label %record.285.loop
record.285.loop:
  %record.285.i = phi i64 [ 0, %record.285.start ], [ %record.285.next, %record.285.latch ]
  %record.286 = icmp eq i64 %record.285.i, %record.284
  br i1 %record.286, label %record.285.done, label %record.285.item
record.285.item:
  %record.287 = getelementptr %pruv_t_Event, ptr %record.282, i64 %record.285.i
  %record.288 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 0
  %record.289 = load i64, ptr %record.288
  %record.291 = icmp eq i64 %record.289, 1
  br i1 %record.291, label %record.290.active, label %record.290.done
record.290.active:
  %record.292 = getelementptr %pruv_v_EventKind__Text, ptr %record.288, i32 0, i32 1
  %record.293 = load ptr, ptr %record.292
  %record.294 = getelementptr i64, ptr %record.292, i64 1
  %record.295 = load i64, ptr %record.294
  call void @pruv_check_utf8(ptr %record.293, i64 %record.295)
  br label %record.290.done
record.290.done:
  %record.296 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 1
  %record.297 = load i64, ptr %record.296
  %record.298 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 2
  %record.299 = load i8, ptr %record.298
  %record.300 = zext i8 %record.299 to i64
  %record.302 = icmp eq i64 %record.300, 1
  br i1 %record.302, label %record.301.active, label %record.301.done
record.301.active:
  %record.303 = getelementptr i8, ptr %record.298, i64 8
  br label %record.301.done
record.301.done:
  %record.304 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 3
  %record.305 = load ptr, ptr %record.304
  %record.306 = getelementptr i64, ptr %record.304, i64 1
  %record.307 = load i64, ptr %record.306
  call void @pruv_check_utf8(ptr %record.305, i64 %record.307)
  %record.308 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 4
  %record.309 = load ptr, ptr %record.308
  %record.310 = getelementptr i64, ptr %record.308, i64 1
  %record.311 = load i64, ptr %record.310
  %record.312 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 5
  %record.313 = load i8, ptr %record.312
  %record.314 = zext i8 %record.313 to i64
  %record.316 = icmp eq i64 %record.314, 1
  br i1 %record.316, label %record.315.active, label %record.315.done
record.315.active:
  %record.317 = getelementptr i8, ptr %record.312, i64 8
  %record.318 = getelementptr %pruv_t_Inner, ptr %record.317, i32 0, i32 0
  %record.319 = load ptr, ptr %record.318
  %record.320 = getelementptr i64, ptr %record.318, i64 1
  %record.321 = load i64, ptr %record.320
  br label %record.315.done
record.315.done:
  %record.322 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 6
  %record.323 = load i8, ptr %record.322
  %record.324 = zext i8 %record.323 to i64
  %record.326 = icmp eq i64 %record.324, 1
  br i1 %record.326, label %record.325.active, label %record.325.done
record.325.active:
  %record.327 = getelementptr i8, ptr %record.322, i64 8
  %record.328 = load ptr, ptr %record.327
  %record.329 = getelementptr i64, ptr %record.327, i64 1
  %record.330 = load i64, ptr %record.329
  call void @pruv_check_utf8(ptr %record.328, i64 %record.330)
  br label %record.325.done
record.325.done:
  %record.331 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 7
  %record.332 = load i8, ptr %record.331
  %record.333 = zext i8 %record.332 to i64
  %record.335 = icmp eq i64 %record.333, 1
  br i1 %record.335, label %record.334.active, label %record.334.done
record.334.active:
  %record.336 = getelementptr i8, ptr %record.331, i64 1
  br label %record.334.done
record.334.done:
  %record.337 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 8
  %record.338 = load ptr, ptr %record.337
  %record.339 = getelementptr i64, ptr %record.337, i64 1
  %record.340 = load i64, ptr %record.339
  %record.341 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 9
  %record.342 = load ptr, ptr %record.341
  %record.343 = getelementptr i64, ptr %record.341, i64 1
  %record.344 = load i64, ptr %record.343
  br label %record.345.start
record.345.start:
  br label %record.345.loop
record.345.loop:
  %record.345.i = phi i64 [ 0, %record.345.start ], [ %record.345.next, %record.345.latch ]
  %record.346 = icmp eq i64 %record.345.i, %record.344
  br i1 %record.346, label %record.345.done, label %record.345.item
record.345.item:
  %record.347 = getelementptr { ptr, i64, i64 }, ptr %record.342, i64 %record.345.i
  %record.348 = load ptr, ptr %record.347
  %record.349 = getelementptr i64, ptr %record.347, i64 1
  %record.350 = load i64, ptr %record.349
  call void @pruv_check_utf8(ptr %record.348, i64 %record.350)
  br label %record.345.latch
record.345.latch:
  %record.345.next = add i64 %record.345.i, 1
  br label %record.345.loop
record.345.done:
  %record.351 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 10
  %record.352 = load ptr, ptr %record.351
  %record.353 = getelementptr i64, ptr %record.351, i64 1
  %record.354 = load i64, ptr %record.353
  br label %record.355.start
record.355.start:
  br label %record.355.loop
record.355.loop:
  %record.355.i = phi i64 [ 0, %record.355.start ], [ %record.355.next, %record.355.latch ]
  %record.356 = icmp eq i64 %record.355.i, %record.354
  br i1 %record.356, label %record.355.done, label %record.355.item
record.355.item:
  %record.357 = getelementptr %pruv_t_Inner, ptr %record.352, i64 %record.355.i
  %record.358 = getelementptr %pruv_t_Inner, ptr %record.357, i32 0, i32 0
  %record.359 = load ptr, ptr %record.358
  %record.360 = getelementptr i64, ptr %record.358, i64 1
  %record.361 = load i64, ptr %record.360
  br label %record.355.latch
record.355.latch:
  %record.355.next = add i64 %record.355.i, 1
  br label %record.355.loop
record.355.done:
  br label %record.285.latch
record.285.latch:
  %record.285.next = add i64 %record.285.i, 1
  br label %record.285.loop
record.285.done:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  %record.362 = load ptr, ptr %a.v
  %record.363 = getelementptr i64, ptr %a.v, i64 1
  %record.364 = load i64, ptr %record.363
  %record.365 = getelementptr i64, ptr %a.v, i64 2
  %record.366 = load i64, ptr %record.365
  call void @pruv_region_push_v1(ptr %regions, ptr %record.362, i64 %record.366, i64 248, i64 0)
  br label %record.367.start
record.367.start:
  br label %record.367.loop
record.367.loop:
  %record.367.i = phi i64 [ 0, %record.367.start ], [ %record.367.next, %record.367.latch ]
  %record.368 = icmp eq i64 %record.367.i, %record.364
  br i1 %record.368, label %record.367.done, label %record.367.item
record.367.item:
  %record.369 = getelementptr %pruv_t_Event, ptr %record.362, i64 %record.367.i
  %record.370 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 0
  %record.371 = load i64, ptr %record.370
  %record.373 = icmp eq i64 %record.371, 1
  br i1 %record.373, label %record.372.active, label %record.372.done
record.372.active:
  %record.374 = getelementptr %pruv_v_EventKind__Text, ptr %record.370, i32 0, i32 1
  %record.375 = load ptr, ptr %record.374
  %record.376 = getelementptr i64, ptr %record.374, i64 1
  %record.377 = load i64, ptr %record.376
  %record.378 = getelementptr i64, ptr %record.374, i64 2
  %record.379 = load i64, ptr %record.378
  call void @pruv_region_push_v1(ptr %regions, ptr %record.375, i64 %record.379, i64 1, i64 0)
  br label %record.372.done
record.372.done:
  %record.380 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 1
  %record.381 = load i64, ptr %record.380
  %record.382 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 2
  %record.383 = load i8, ptr %record.382
  %record.384 = zext i8 %record.383 to i64
  %record.386 = icmp eq i64 %record.384, 1
  br i1 %record.386, label %record.385.active, label %record.385.done
record.385.active:
  %record.387 = getelementptr i8, ptr %record.382, i64 8
  br label %record.385.done
record.385.done:
  %record.388 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 3
  %record.389 = load ptr, ptr %record.388
  %record.390 = getelementptr i64, ptr %record.388, i64 1
  %record.391 = load i64, ptr %record.390
  %record.392 = getelementptr i64, ptr %record.388, i64 2
  %record.393 = load i64, ptr %record.392
  call void @pruv_region_push_v1(ptr %regions, ptr %record.389, i64 %record.393, i64 1, i64 0)
  %record.394 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 4
  %record.395 = load ptr, ptr %record.394
  %record.396 = getelementptr i64, ptr %record.394, i64 1
  %record.397 = load i64, ptr %record.396
  %record.398 = getelementptr i64, ptr %record.394, i64 2
  %record.399 = load i64, ptr %record.398
  call void @pruv_region_push_v1(ptr %regions, ptr %record.395, i64 %record.399, i64 8, i64 0)
  %record.400 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 5
  %record.401 = load i8, ptr %record.400
  %record.402 = zext i8 %record.401 to i64
  %record.404 = icmp eq i64 %record.402, 1
  br i1 %record.404, label %record.403.active, label %record.403.done
record.403.active:
  %record.405 = getelementptr i8, ptr %record.400, i64 8
  %record.406 = getelementptr %pruv_t_Inner, ptr %record.405, i32 0, i32 0
  %record.407 = load ptr, ptr %record.406
  %record.408 = getelementptr i64, ptr %record.406, i64 1
  %record.409 = load i64, ptr %record.408
  %record.410 = getelementptr i64, ptr %record.406, i64 2
  %record.411 = load i64, ptr %record.410
  call void @pruv_region_push_v1(ptr %regions, ptr %record.407, i64 %record.411, i64 8, i64 0)
  br label %record.403.done
record.403.done:
  %record.412 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 6
  %record.413 = load i8, ptr %record.412
  %record.414 = zext i8 %record.413 to i64
  %record.416 = icmp eq i64 %record.414, 1
  br i1 %record.416, label %record.415.active, label %record.415.done
record.415.active:
  %record.417 = getelementptr i8, ptr %record.412, i64 8
  %record.418 = load ptr, ptr %record.417
  %record.419 = getelementptr i64, ptr %record.417, i64 1
  %record.420 = load i64, ptr %record.419
  %record.421 = getelementptr i64, ptr %record.417, i64 2
  %record.422 = load i64, ptr %record.421
  call void @pruv_region_push_v1(ptr %regions, ptr %record.418, i64 %record.422, i64 1, i64 0)
  br label %record.415.done
record.415.done:
  %record.423 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 7
  %record.424 = load i8, ptr %record.423
  %record.425 = zext i8 %record.424 to i64
  %record.427 = icmp eq i64 %record.425, 1
  br i1 %record.427, label %record.426.active, label %record.426.done
record.426.active:
  %record.428 = getelementptr i8, ptr %record.423, i64 1
  br label %record.426.done
record.426.done:
  %record.429 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 8
  %record.430 = load ptr, ptr %record.429
  %record.431 = getelementptr i64, ptr %record.429, i64 1
  %record.432 = load i64, ptr %record.431
  %record.433 = getelementptr i64, ptr %record.429, i64 2
  %record.434 = load i64, ptr %record.433
  call void @pruv_region_push_v1(ptr %regions, ptr %record.430, i64 %record.434, i64 1, i64 0)
  %record.435 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 9
  %record.436 = load ptr, ptr %record.435
  %record.437 = getelementptr i64, ptr %record.435, i64 1
  %record.438 = load i64, ptr %record.437
  %record.439 = getelementptr i64, ptr %record.435, i64 2
  %record.440 = load i64, ptr %record.439
  call void @pruv_region_push_v1(ptr %regions, ptr %record.436, i64 %record.440, i64 24, i64 0)
  br label %record.441.start
record.441.start:
  br label %record.441.loop
record.441.loop:
  %record.441.i = phi i64 [ 0, %record.441.start ], [ %record.441.next, %record.441.latch ]
  %record.442 = icmp eq i64 %record.441.i, %record.438
  br i1 %record.442, label %record.441.done, label %record.441.item
record.441.item:
  %record.443 = getelementptr { ptr, i64, i64 }, ptr %record.436, i64 %record.441.i
  %record.444 = load ptr, ptr %record.443
  %record.445 = getelementptr i64, ptr %record.443, i64 1
  %record.446 = load i64, ptr %record.445
  %record.447 = getelementptr i64, ptr %record.443, i64 2
  %record.448 = load i64, ptr %record.447
  call void @pruv_region_push_v1(ptr %regions, ptr %record.444, i64 %record.448, i64 1, i64 0)
  br label %record.441.latch
record.441.latch:
  %record.441.next = add i64 %record.441.i, 1
  br label %record.441.loop
record.441.done:
  %record.449 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 10
  %record.450 = load ptr, ptr %record.449
  %record.451 = getelementptr i64, ptr %record.449, i64 1
  %record.452 = load i64, ptr %record.451
  %record.453 = getelementptr i64, ptr %record.449, i64 2
  %record.454 = load i64, ptr %record.453
  call void @pruv_region_push_v1(ptr %regions, ptr %record.450, i64 %record.454, i64 24, i64 0)
  br label %record.455.start
record.455.start:
  br label %record.455.loop
record.455.loop:
  %record.455.i = phi i64 [ 0, %record.455.start ], [ %record.455.next, %record.455.latch ]
  %record.456 = icmp eq i64 %record.455.i, %record.452
  br i1 %record.456, label %record.455.done, label %record.455.item
record.455.item:
  %record.457 = getelementptr %pruv_t_Inner, ptr %record.450, i64 %record.455.i
  %record.458 = getelementptr %pruv_t_Inner, ptr %record.457, i32 0, i32 0
  %record.459 = load ptr, ptr %record.458
  %record.460 = getelementptr i64, ptr %record.458, i64 1
  %record.461 = load i64, ptr %record.460
  %record.462 = getelementptr i64, ptr %record.458, i64 2
  %record.463 = load i64, ptr %record.462
  call void @pruv_region_push_v1(ptr %regions, ptr %record.459, i64 %record.463, i64 8, i64 0)
  br label %record.455.latch
record.455.latch:
  %record.455.next = add i64 %record.455.i, 1
  br label %record.455.loop
record.455.done:
  br label %record.367.latch
record.367.latch:
  %record.367.next = add i64 %record.367.i, 1
  br label %record.367.loop
record.367.done:
  %record.464 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.465 = icmp eq i32 %record.464, 0
  br i1 %record.465, label %record.466.ok, label %record.466.bad
record.466.bad:
  call void @pruv_panic_requires(ptr @.str.5, ptr @.str.2)
  unreachable
record.466.ok:
  %r = call i64 @read_rows__pruv_body(ptr %a.v)
  ret i64 %r
}

define i64 @pruv_abi_read_rows__typed(ptr %a.v) alwaysinline {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 248, i64 8)
  %record.1 = load ptr, ptr %a.v
  %record.2 = getelementptr i64, ptr %a.v, i64 1
  %record.3 = load i64, ptr %record.2
  %record.4 = load ptr, ptr %a.v
  %record.5 = getelementptr i64, ptr %a.v, i64 1
  %record.6 = load i64, ptr %record.5
  br label %record.7.start
record.7.start:
  br label %record.7.loop
record.7.loop:
  %record.7.i = phi i64 [ 0, %record.7.start ], [ %record.7.next, %record.7.latch ]
  %record.8 = icmp eq i64 %record.7.i, %record.6
  br i1 %record.8, label %record.7.done, label %record.7.item
record.7.item:
  %record.9 = getelementptr %pruv_t_Event, ptr %record.4, i64 %record.7.i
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
  %record.18 = load i64, ptr %record.17
  %record.19 = icmp ult i64 %record.18, 2
  br i1 %record.19, label %record.20.ok, label %record.20.bad
record.20.bad:
  call void @pruv_panic_repr(i64 %record.18, ptr @.str.0)
  unreachable
record.20.ok:
  %record.21 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.22 = load i8, ptr %record.21
  %record.23 = zext i8 %record.22 to i64
  %record.24 = icmp ult i64 %record.23, 2
  br i1 %record.24, label %record.25.ok, label %record.25.bad
record.25.bad:
  call void @pruv_panic_repr(i64 %record.23, ptr @.str.0)
  unreachable
record.25.ok:
  %record.27 = icmp eq i64 %record.23, 1
  br i1 %record.27, label %record.26.active, label %record.26.done
record.26.active:
  %record.28 = getelementptr i8, ptr %record.21, i64 8
  br label %record.26.done
record.26.done:
  %record.29 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  %record.30 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  %record.31 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
  %record.32 = load i8, ptr %record.31
  %record.33 = zext i8 %record.32 to i64
  %record.34 = icmp ult i64 %record.33, 2
  br i1 %record.34, label %record.35.ok, label %record.35.bad
record.35.bad:
  call void @pruv_panic_repr(i64 %record.33, ptr @.str.0)
  unreachable
record.35.ok:
  %record.37 = icmp eq i64 %record.33, 1
  br i1 %record.37, label %record.36.active, label %record.36.done
record.36.active:
  %record.38 = getelementptr i8, ptr %record.31, i64 8
  %record.39 = getelementptr %pruv_t_Inner, ptr %record.38, i32 0, i32 0
  br label %record.36.done
record.36.done:
  %record.40 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
  %record.41 = load i8, ptr %record.40
  %record.42 = zext i8 %record.41 to i64
  %record.43 = icmp ult i64 %record.42, 2
  br i1 %record.43, label %record.44.ok, label %record.44.bad
record.44.bad:
  call void @pruv_panic_repr(i64 %record.42, ptr @.str.0)
  unreachable
record.44.ok:
  %record.46 = icmp eq i64 %record.42, 1
  br i1 %record.46, label %record.45.active, label %record.45.done
record.45.active:
  %record.47 = getelementptr i8, ptr %record.40, i64 8
  br label %record.45.done
record.45.done:
  %record.48 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.49 = load i8, ptr %record.48
  %record.50 = zext i8 %record.49 to i64
  %record.51 = icmp ult i64 %record.50, 2
  br i1 %record.51, label %record.52.ok, label %record.52.bad
record.52.bad:
  call void @pruv_panic_repr(i64 %record.50, ptr @.str.0)
  unreachable
record.52.ok:
  %record.54 = icmp eq i64 %record.50, 1
  br i1 %record.54, label %record.53.active, label %record.53.done
record.53.active:
  %record.55 = getelementptr i8, ptr %record.48, i64 1
  br label %record.53.done
record.53.done:
  %record.56 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  %record.57 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  %record.58 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  %record.59 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 0
  %record.60 = load i64, ptr %record.59
  %record.62 = icmp eq i64 %record.60, 1
  br i1 %record.62, label %record.61.active, label %record.61.done
record.61.active:
  %record.63 = getelementptr %pruv_v_EventKind__Text, ptr %record.59, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.63, i64 1, i64 1)
  %record.64 = load ptr, ptr %record.63
  %record.65 = getelementptr i64, ptr %record.63, i64 1
  %record.66 = load i64, ptr %record.65
  br label %record.61.done
record.61.done:
  %record.67 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 1
  %record.68 = load i64, ptr %record.67
  %record.69 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.70 = load i8, ptr %record.69
  %record.71 = zext i8 %record.70 to i64
  %record.73 = icmp eq i64 %record.71, 1
  br i1 %record.73, label %record.72.active, label %record.72.done
record.72.active:
  %record.74 = getelementptr i8, ptr %record.69, i64 8
  br label %record.72.done
record.72.done:
  %record.75 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.75, i64 1, i64 1)
  %record.76 = load ptr, ptr %record.75
  %record.77 = getelementptr i64, ptr %record.75, i64 1
  %record.78 = load i64, ptr %record.77
  %record.79 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.79, i64 8, i64 8)
  %record.80 = load ptr, ptr %record.79
  %record.81 = getelementptr i64, ptr %record.79, i64 1
  %record.82 = load i64, ptr %record.81
  %record.83 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
  %record.84 = load i8, ptr %record.83
  %record.85 = zext i8 %record.84 to i64
  %record.87 = icmp eq i64 %record.85, 1
  br i1 %record.87, label %record.86.active, label %record.86.done
record.86.active:
  %record.88 = getelementptr i8, ptr %record.83, i64 8
  %record.89 = getelementptr %pruv_t_Inner, ptr %record.88, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.89, i64 8, i64 8)
  %record.90 = load ptr, ptr %record.89
  %record.91 = getelementptr i64, ptr %record.89, i64 1
  %record.92 = load i64, ptr %record.91
  br label %record.86.done
record.86.done:
  %record.93 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
  %record.94 = load i8, ptr %record.93
  %record.95 = zext i8 %record.94 to i64
  %record.97 = icmp eq i64 %record.95, 1
  br i1 %record.97, label %record.96.active, label %record.96.done
record.96.active:
  %record.98 = getelementptr i8, ptr %record.93, i64 8
  call void @pruv_owned_check_v1(ptr %record.98, i64 1, i64 1)
  %record.99 = load ptr, ptr %record.98
  %record.100 = getelementptr i64, ptr %record.98, i64 1
  %record.101 = load i64, ptr %record.100
  br label %record.96.done
record.96.done:
  %record.102 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.103 = load i8, ptr %record.102
  %record.104 = zext i8 %record.103 to i64
  %record.106 = icmp eq i64 %record.104, 1
  br i1 %record.106, label %record.105.active, label %record.105.done
record.105.active:
  %record.107 = getelementptr i8, ptr %record.102, i64 1
  br label %record.105.done
record.105.done:
  %record.108 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.108, i64 1, i64 1)
  %record.109 = load ptr, ptr %record.108
  %record.110 = getelementptr i64, ptr %record.108, i64 1
  %record.111 = load i64, ptr %record.110
  %record.112 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.112, i64 24, i64 8)
  %record.113 = load ptr, ptr %record.112
  %record.114 = getelementptr i64, ptr %record.112, i64 1
  %record.115 = load i64, ptr %record.114
  %record.116 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.116, i64 24, i64 8)
  %record.117 = load ptr, ptr %record.116
  %record.118 = getelementptr i64, ptr %record.116, i64 1
  %record.119 = load i64, ptr %record.118
  %record.120 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 0
  %record.121 = load i64, ptr %record.120
  %record.123 = icmp eq i64 %record.121, 1
  br i1 %record.123, label %record.122.active, label %record.122.done
record.122.active:
  %record.124 = getelementptr %pruv_v_EventKind__Text, ptr %record.120, i32 0, i32 1
  %record.125 = load ptr, ptr %record.124
  %record.126 = getelementptr i64, ptr %record.124, i64 1
  %record.127 = load i64, ptr %record.126
  br label %record.122.done
record.122.done:
  %record.128 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 1
  %record.129 = load i64, ptr %record.128
  %record.130 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.131 = load i8, ptr %record.130
  %record.132 = zext i8 %record.131 to i64
  %record.134 = icmp eq i64 %record.132, 1
  br i1 %record.134, label %record.133.active, label %record.133.done
record.133.active:
  %record.135 = getelementptr i8, ptr %record.130, i64 8
  br label %record.133.done
record.133.done:
  %record.136 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  %record.137 = load ptr, ptr %record.136
  %record.138 = getelementptr i64, ptr %record.136, i64 1
  %record.139 = load i64, ptr %record.138
  %record.140 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  %record.141 = load ptr, ptr %record.140
  %record.142 = getelementptr i64, ptr %record.140, i64 1
  %record.143 = load i64, ptr %record.142
  %record.144 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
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
  %record.154 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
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
  %record.163 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.164 = load i8, ptr %record.163
  %record.165 = zext i8 %record.164 to i64
  %record.167 = icmp eq i64 %record.165, 1
  br i1 %record.167, label %record.166.active, label %record.166.done
record.166.active:
  %record.168 = getelementptr i8, ptr %record.163, i64 1
  br label %record.166.done
record.166.done:
  %record.169 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  %record.170 = load ptr, ptr %record.169
  %record.171 = getelementptr i64, ptr %record.169, i64 1
  %record.172 = load i64, ptr %record.171
  %record.173 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  %record.174 = load ptr, ptr %record.173
  %record.175 = getelementptr i64, ptr %record.173, i64 1
  %record.176 = load i64, ptr %record.175
  br label %record.177.start
record.177.start:
  br label %record.177.loop
record.177.loop:
  %record.177.i = phi i64 [ 0, %record.177.start ], [ %record.177.next, %record.177.latch ]
  %record.178 = icmp eq i64 %record.177.i, %record.176
  br i1 %record.178, label %record.177.done, label %record.177.item
record.177.item:
  %record.179 = getelementptr { ptr, i64, i64 }, ptr %record.174, i64 %record.177.i
  call void @pruv_owned_check_v1(ptr %record.179, i64 1, i64 1)
  %record.180 = load ptr, ptr %record.179
  %record.181 = getelementptr i64, ptr %record.179, i64 1
  %record.182 = load i64, ptr %record.181
  %record.183 = load ptr, ptr %record.179
  %record.184 = getelementptr i64, ptr %record.179, i64 1
  %record.185 = load i64, ptr %record.184
  br label %record.177.latch
record.177.latch:
  %record.177.next = add i64 %record.177.i, 1
  br label %record.177.loop
record.177.done:
  %record.186 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  %record.187 = load ptr, ptr %record.186
  %record.188 = getelementptr i64, ptr %record.186, i64 1
  %record.189 = load i64, ptr %record.188
  br label %record.190.start
record.190.start:
  br label %record.190.loop
record.190.loop:
  %record.190.i = phi i64 [ 0, %record.190.start ], [ %record.190.next, %record.190.latch ]
  %record.191 = icmp eq i64 %record.190.i, %record.189
  br i1 %record.191, label %record.190.done, label %record.190.item
record.190.item:
  %record.192 = getelementptr %pruv_t_Inner, ptr %record.187, i64 %record.190.i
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
  br label %record.190.latch
record.190.latch:
  %record.190.next = add i64 %record.190.i, 1
  br label %record.190.loop
record.190.done:
  br label %record.7.latch
record.7.latch:
  %record.7.next = add i64 %record.7.i, 1
  br label %record.7.loop
record.7.done:
  call void @pruv_owned_check_v1(ptr %a.v, i64 248, i64 8)
  %record.202 = load ptr, ptr %a.v
  %record.203 = getelementptr i64, ptr %a.v, i64 1
  %record.204 = load i64, ptr %record.203
  br label %record.205.start
record.205.start:
  br label %record.205.loop
record.205.loop:
  %record.205.i = phi i64 [ 0, %record.205.start ], [ %record.205.next, %record.205.latch ]
  %record.206 = icmp eq i64 %record.205.i, %record.204
  br i1 %record.206, label %record.205.done, label %record.205.item
record.205.item:
  %record.207 = getelementptr %pruv_t_Event, ptr %record.202, i64 %record.205.i
  %record.208 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 0
  %record.209 = load i64, ptr %record.208
  %record.211 = icmp eq i64 %record.209, 1
  br i1 %record.211, label %record.210.active, label %record.210.done
record.210.active:
  %record.212 = getelementptr %pruv_v_EventKind__Text, ptr %record.208, i32 0, i32 1
  %record.213 = load ptr, ptr %record.212
  %record.214 = getelementptr i64, ptr %record.212, i64 1
  %record.215 = load i64, ptr %record.214
  br label %record.210.done
record.210.done:
  %record.216 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 1
  %record.217 = load i64, ptr %record.216
  %record.218 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 2
  %record.219 = load i8, ptr %record.218
  %record.220 = zext i8 %record.219 to i64
  %record.222 = icmp eq i64 %record.220, 1
  br i1 %record.222, label %record.221.active, label %record.221.done
record.221.active:
  %record.223 = getelementptr i8, ptr %record.218, i64 8
  br label %record.221.done
record.221.done:
  %record.224 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 3
  %record.225 = load ptr, ptr %record.224
  %record.226 = getelementptr i64, ptr %record.224, i64 1
  %record.227 = load i64, ptr %record.226
  %record.228 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 4
  %record.229 = load ptr, ptr %record.228
  %record.230 = getelementptr i64, ptr %record.228, i64 1
  %record.231 = load i64, ptr %record.230
  %record.232 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 5
  %record.233 = load i8, ptr %record.232
  %record.234 = zext i8 %record.233 to i64
  %record.236 = icmp eq i64 %record.234, 1
  br i1 %record.236, label %record.235.active, label %record.235.done
record.235.active:
  %record.237 = getelementptr i8, ptr %record.232, i64 8
  %record.238 = getelementptr %pruv_t_Inner, ptr %record.237, i32 0, i32 0
  %record.239 = load ptr, ptr %record.238
  %record.240 = getelementptr i64, ptr %record.238, i64 1
  %record.241 = load i64, ptr %record.240
  br label %record.235.done
record.235.done:
  %record.242 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 6
  %record.243 = load i8, ptr %record.242
  %record.244 = zext i8 %record.243 to i64
  %record.246 = icmp eq i64 %record.244, 1
  br i1 %record.246, label %record.245.active, label %record.245.done
record.245.active:
  %record.247 = getelementptr i8, ptr %record.242, i64 8
  %record.248 = load ptr, ptr %record.247
  %record.249 = getelementptr i64, ptr %record.247, i64 1
  %record.250 = load i64, ptr %record.249
  br label %record.245.done
record.245.done:
  %record.251 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 7
  %record.252 = load i8, ptr %record.251
  %record.253 = zext i8 %record.252 to i64
  %record.255 = icmp eq i64 %record.253, 1
  br i1 %record.255, label %record.254.active, label %record.254.done
record.254.active:
  %record.256 = getelementptr i8, ptr %record.251, i64 1
  call void @pruv_check_bool(ptr %record.256, i64 1)
  br label %record.254.done
record.254.done:
  %record.257 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 8
  %record.258 = load ptr, ptr %record.257
  %record.259 = getelementptr i64, ptr %record.257, i64 1
  %record.260 = load i64, ptr %record.259
  call void @pruv_check_bool(ptr %record.258, i64 %record.260)
  %record.261 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 9
  %record.262 = load ptr, ptr %record.261
  %record.263 = getelementptr i64, ptr %record.261, i64 1
  %record.264 = load i64, ptr %record.263
  br label %record.265.start
record.265.start:
  br label %record.265.loop
record.265.loop:
  %record.265.i = phi i64 [ 0, %record.265.start ], [ %record.265.next, %record.265.latch ]
  %record.266 = icmp eq i64 %record.265.i, %record.264
  br i1 %record.266, label %record.265.done, label %record.265.item
record.265.item:
  %record.267 = getelementptr { ptr, i64, i64 }, ptr %record.262, i64 %record.265.i
  %record.268 = load ptr, ptr %record.267
  %record.269 = getelementptr i64, ptr %record.267, i64 1
  %record.270 = load i64, ptr %record.269
  br label %record.265.latch
record.265.latch:
  %record.265.next = add i64 %record.265.i, 1
  br label %record.265.loop
record.265.done:
  %record.271 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 10
  %record.272 = load ptr, ptr %record.271
  %record.273 = getelementptr i64, ptr %record.271, i64 1
  %record.274 = load i64, ptr %record.273
  br label %record.275.start
record.275.start:
  br label %record.275.loop
record.275.loop:
  %record.275.i = phi i64 [ 0, %record.275.start ], [ %record.275.next, %record.275.latch ]
  %record.276 = icmp eq i64 %record.275.i, %record.274
  br i1 %record.276, label %record.275.done, label %record.275.item
record.275.item:
  %record.277 = getelementptr %pruv_t_Inner, ptr %record.272, i64 %record.275.i
  %record.278 = getelementptr %pruv_t_Inner, ptr %record.277, i32 0, i32 0
  %record.279 = load ptr, ptr %record.278
  %record.280 = getelementptr i64, ptr %record.278, i64 1
  %record.281 = load i64, ptr %record.280
  br label %record.275.latch
record.275.latch:
  %record.275.next = add i64 %record.275.i, 1
  br label %record.275.loop
record.275.done:
  br label %record.205.latch
record.205.latch:
  %record.205.next = add i64 %record.205.i, 1
  br label %record.205.loop
record.205.done:
  %record.282 = load ptr, ptr %a.v
  %record.283 = getelementptr i64, ptr %a.v, i64 1
  %record.284 = load i64, ptr %record.283
  br label %record.285.start
record.285.start:
  br label %record.285.loop
record.285.loop:
  %record.285.i = phi i64 [ 0, %record.285.start ], [ %record.285.next, %record.285.latch ]
  %record.286 = icmp eq i64 %record.285.i, %record.284
  br i1 %record.286, label %record.285.done, label %record.285.item
record.285.item:
  %record.287 = getelementptr %pruv_t_Event, ptr %record.282, i64 %record.285.i
  %record.288 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 0
  %record.289 = load i64, ptr %record.288
  %record.291 = icmp eq i64 %record.289, 1
  br i1 %record.291, label %record.290.active, label %record.290.done
record.290.active:
  %record.292 = getelementptr %pruv_v_EventKind__Text, ptr %record.288, i32 0, i32 1
  %record.293 = load ptr, ptr %record.292
  %record.294 = getelementptr i64, ptr %record.292, i64 1
  %record.295 = load i64, ptr %record.294
  call void @pruv_check_utf8(ptr %record.293, i64 %record.295)
  br label %record.290.done
record.290.done:
  %record.296 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 1
  %record.297 = load i64, ptr %record.296
  %record.298 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 2
  %record.299 = load i8, ptr %record.298
  %record.300 = zext i8 %record.299 to i64
  %record.302 = icmp eq i64 %record.300, 1
  br i1 %record.302, label %record.301.active, label %record.301.done
record.301.active:
  %record.303 = getelementptr i8, ptr %record.298, i64 8
  br label %record.301.done
record.301.done:
  %record.304 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 3
  %record.305 = load ptr, ptr %record.304
  %record.306 = getelementptr i64, ptr %record.304, i64 1
  %record.307 = load i64, ptr %record.306
  call void @pruv_check_utf8(ptr %record.305, i64 %record.307)
  %record.308 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 4
  %record.309 = load ptr, ptr %record.308
  %record.310 = getelementptr i64, ptr %record.308, i64 1
  %record.311 = load i64, ptr %record.310
  %record.312 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 5
  %record.313 = load i8, ptr %record.312
  %record.314 = zext i8 %record.313 to i64
  %record.316 = icmp eq i64 %record.314, 1
  br i1 %record.316, label %record.315.active, label %record.315.done
record.315.active:
  %record.317 = getelementptr i8, ptr %record.312, i64 8
  %record.318 = getelementptr %pruv_t_Inner, ptr %record.317, i32 0, i32 0
  %record.319 = load ptr, ptr %record.318
  %record.320 = getelementptr i64, ptr %record.318, i64 1
  %record.321 = load i64, ptr %record.320
  br label %record.315.done
record.315.done:
  %record.322 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 6
  %record.323 = load i8, ptr %record.322
  %record.324 = zext i8 %record.323 to i64
  %record.326 = icmp eq i64 %record.324, 1
  br i1 %record.326, label %record.325.active, label %record.325.done
record.325.active:
  %record.327 = getelementptr i8, ptr %record.322, i64 8
  %record.328 = load ptr, ptr %record.327
  %record.329 = getelementptr i64, ptr %record.327, i64 1
  %record.330 = load i64, ptr %record.329
  call void @pruv_check_utf8(ptr %record.328, i64 %record.330)
  br label %record.325.done
record.325.done:
  %record.331 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 7
  %record.332 = load i8, ptr %record.331
  %record.333 = zext i8 %record.332 to i64
  %record.335 = icmp eq i64 %record.333, 1
  br i1 %record.335, label %record.334.active, label %record.334.done
record.334.active:
  %record.336 = getelementptr i8, ptr %record.331, i64 1
  br label %record.334.done
record.334.done:
  %record.337 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 8
  %record.338 = load ptr, ptr %record.337
  %record.339 = getelementptr i64, ptr %record.337, i64 1
  %record.340 = load i64, ptr %record.339
  %record.341 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 9
  %record.342 = load ptr, ptr %record.341
  %record.343 = getelementptr i64, ptr %record.341, i64 1
  %record.344 = load i64, ptr %record.343
  br label %record.345.start
record.345.start:
  br label %record.345.loop
record.345.loop:
  %record.345.i = phi i64 [ 0, %record.345.start ], [ %record.345.next, %record.345.latch ]
  %record.346 = icmp eq i64 %record.345.i, %record.344
  br i1 %record.346, label %record.345.done, label %record.345.item
record.345.item:
  %record.347 = getelementptr { ptr, i64, i64 }, ptr %record.342, i64 %record.345.i
  %record.348 = load ptr, ptr %record.347
  %record.349 = getelementptr i64, ptr %record.347, i64 1
  %record.350 = load i64, ptr %record.349
  call void @pruv_check_utf8(ptr %record.348, i64 %record.350)
  br label %record.345.latch
record.345.latch:
  %record.345.next = add i64 %record.345.i, 1
  br label %record.345.loop
record.345.done:
  %record.351 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 10
  %record.352 = load ptr, ptr %record.351
  %record.353 = getelementptr i64, ptr %record.351, i64 1
  %record.354 = load i64, ptr %record.353
  br label %record.355.start
record.355.start:
  br label %record.355.loop
record.355.loop:
  %record.355.i = phi i64 [ 0, %record.355.start ], [ %record.355.next, %record.355.latch ]
  %record.356 = icmp eq i64 %record.355.i, %record.354
  br i1 %record.356, label %record.355.done, label %record.355.item
record.355.item:
  %record.357 = getelementptr %pruv_t_Inner, ptr %record.352, i64 %record.355.i
  %record.358 = getelementptr %pruv_t_Inner, ptr %record.357, i32 0, i32 0
  %record.359 = load ptr, ptr %record.358
  %record.360 = getelementptr i64, ptr %record.358, i64 1
  %record.361 = load i64, ptr %record.360
  br label %record.355.latch
record.355.latch:
  %record.355.next = add i64 %record.355.i, 1
  br label %record.355.loop
record.355.done:
  br label %record.285.latch
record.285.latch:
  %record.285.next = add i64 %record.285.i, 1
  br label %record.285.loop
record.285.done:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  %record.362 = load ptr, ptr %a.v
  %record.363 = getelementptr i64, ptr %a.v, i64 1
  %record.364 = load i64, ptr %record.363
  %record.365 = getelementptr i64, ptr %a.v, i64 2
  %record.366 = load i64, ptr %record.365
  call void @pruv_region_push_v1(ptr %regions, ptr %record.362, i64 %record.366, i64 248, i64 0)
  br label %record.367.start
record.367.start:
  br label %record.367.loop
record.367.loop:
  %record.367.i = phi i64 [ 0, %record.367.start ], [ %record.367.next, %record.367.latch ]
  %record.368 = icmp eq i64 %record.367.i, %record.364
  br i1 %record.368, label %record.367.done, label %record.367.item
record.367.item:
  %record.369 = getelementptr %pruv_t_Event, ptr %record.362, i64 %record.367.i
  %record.370 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 0
  %record.371 = load i64, ptr %record.370
  %record.373 = icmp eq i64 %record.371, 1
  br i1 %record.373, label %record.372.active, label %record.372.done
record.372.active:
  %record.374 = getelementptr %pruv_v_EventKind__Text, ptr %record.370, i32 0, i32 1
  %record.375 = load ptr, ptr %record.374
  %record.376 = getelementptr i64, ptr %record.374, i64 1
  %record.377 = load i64, ptr %record.376
  %record.378 = getelementptr i64, ptr %record.374, i64 2
  %record.379 = load i64, ptr %record.378
  call void @pruv_region_push_v1(ptr %regions, ptr %record.375, i64 %record.379, i64 1, i64 0)
  br label %record.372.done
record.372.done:
  %record.380 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 1
  %record.381 = load i64, ptr %record.380
  %record.382 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 2
  %record.383 = load i8, ptr %record.382
  %record.384 = zext i8 %record.383 to i64
  %record.386 = icmp eq i64 %record.384, 1
  br i1 %record.386, label %record.385.active, label %record.385.done
record.385.active:
  %record.387 = getelementptr i8, ptr %record.382, i64 8
  br label %record.385.done
record.385.done:
  %record.388 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 3
  %record.389 = load ptr, ptr %record.388
  %record.390 = getelementptr i64, ptr %record.388, i64 1
  %record.391 = load i64, ptr %record.390
  %record.392 = getelementptr i64, ptr %record.388, i64 2
  %record.393 = load i64, ptr %record.392
  call void @pruv_region_push_v1(ptr %regions, ptr %record.389, i64 %record.393, i64 1, i64 0)
  %record.394 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 4
  %record.395 = load ptr, ptr %record.394
  %record.396 = getelementptr i64, ptr %record.394, i64 1
  %record.397 = load i64, ptr %record.396
  %record.398 = getelementptr i64, ptr %record.394, i64 2
  %record.399 = load i64, ptr %record.398
  call void @pruv_region_push_v1(ptr %regions, ptr %record.395, i64 %record.399, i64 8, i64 0)
  %record.400 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 5
  %record.401 = load i8, ptr %record.400
  %record.402 = zext i8 %record.401 to i64
  %record.404 = icmp eq i64 %record.402, 1
  br i1 %record.404, label %record.403.active, label %record.403.done
record.403.active:
  %record.405 = getelementptr i8, ptr %record.400, i64 8
  %record.406 = getelementptr %pruv_t_Inner, ptr %record.405, i32 0, i32 0
  %record.407 = load ptr, ptr %record.406
  %record.408 = getelementptr i64, ptr %record.406, i64 1
  %record.409 = load i64, ptr %record.408
  %record.410 = getelementptr i64, ptr %record.406, i64 2
  %record.411 = load i64, ptr %record.410
  call void @pruv_region_push_v1(ptr %regions, ptr %record.407, i64 %record.411, i64 8, i64 0)
  br label %record.403.done
record.403.done:
  %record.412 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 6
  %record.413 = load i8, ptr %record.412
  %record.414 = zext i8 %record.413 to i64
  %record.416 = icmp eq i64 %record.414, 1
  br i1 %record.416, label %record.415.active, label %record.415.done
record.415.active:
  %record.417 = getelementptr i8, ptr %record.412, i64 8
  %record.418 = load ptr, ptr %record.417
  %record.419 = getelementptr i64, ptr %record.417, i64 1
  %record.420 = load i64, ptr %record.419
  %record.421 = getelementptr i64, ptr %record.417, i64 2
  %record.422 = load i64, ptr %record.421
  call void @pruv_region_push_v1(ptr %regions, ptr %record.418, i64 %record.422, i64 1, i64 0)
  br label %record.415.done
record.415.done:
  %record.423 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 7
  %record.424 = load i8, ptr %record.423
  %record.425 = zext i8 %record.424 to i64
  %record.427 = icmp eq i64 %record.425, 1
  br i1 %record.427, label %record.426.active, label %record.426.done
record.426.active:
  %record.428 = getelementptr i8, ptr %record.423, i64 1
  br label %record.426.done
record.426.done:
  %record.429 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 8
  %record.430 = load ptr, ptr %record.429
  %record.431 = getelementptr i64, ptr %record.429, i64 1
  %record.432 = load i64, ptr %record.431
  %record.433 = getelementptr i64, ptr %record.429, i64 2
  %record.434 = load i64, ptr %record.433
  call void @pruv_region_push_v1(ptr %regions, ptr %record.430, i64 %record.434, i64 1, i64 0)
  %record.435 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 9
  %record.436 = load ptr, ptr %record.435
  %record.437 = getelementptr i64, ptr %record.435, i64 1
  %record.438 = load i64, ptr %record.437
  %record.439 = getelementptr i64, ptr %record.435, i64 2
  %record.440 = load i64, ptr %record.439
  call void @pruv_region_push_v1(ptr %regions, ptr %record.436, i64 %record.440, i64 24, i64 0)
  br label %record.441.start
record.441.start:
  br label %record.441.loop
record.441.loop:
  %record.441.i = phi i64 [ 0, %record.441.start ], [ %record.441.next, %record.441.latch ]
  %record.442 = icmp eq i64 %record.441.i, %record.438
  br i1 %record.442, label %record.441.done, label %record.441.item
record.441.item:
  %record.443 = getelementptr { ptr, i64, i64 }, ptr %record.436, i64 %record.441.i
  %record.444 = load ptr, ptr %record.443
  %record.445 = getelementptr i64, ptr %record.443, i64 1
  %record.446 = load i64, ptr %record.445
  %record.447 = getelementptr i64, ptr %record.443, i64 2
  %record.448 = load i64, ptr %record.447
  call void @pruv_region_push_v1(ptr %regions, ptr %record.444, i64 %record.448, i64 1, i64 0)
  br label %record.441.latch
record.441.latch:
  %record.441.next = add i64 %record.441.i, 1
  br label %record.441.loop
record.441.done:
  %record.449 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 10
  %record.450 = load ptr, ptr %record.449
  %record.451 = getelementptr i64, ptr %record.449, i64 1
  %record.452 = load i64, ptr %record.451
  %record.453 = getelementptr i64, ptr %record.449, i64 2
  %record.454 = load i64, ptr %record.453
  call void @pruv_region_push_v1(ptr %regions, ptr %record.450, i64 %record.454, i64 24, i64 0)
  br label %record.455.start
record.455.start:
  br label %record.455.loop
record.455.loop:
  %record.455.i = phi i64 [ 0, %record.455.start ], [ %record.455.next, %record.455.latch ]
  %record.456 = icmp eq i64 %record.455.i, %record.452
  br i1 %record.456, label %record.455.done, label %record.455.item
record.455.item:
  %record.457 = getelementptr %pruv_t_Inner, ptr %record.450, i64 %record.455.i
  %record.458 = getelementptr %pruv_t_Inner, ptr %record.457, i32 0, i32 0
  %record.459 = load ptr, ptr %record.458
  %record.460 = getelementptr i64, ptr %record.458, i64 1
  %record.461 = load i64, ptr %record.460
  %record.462 = getelementptr i64, ptr %record.458, i64 2
  %record.463 = load i64, ptr %record.462
  call void @pruv_region_push_v1(ptr %regions, ptr %record.459, i64 %record.463, i64 8, i64 0)
  br label %record.455.latch
record.455.latch:
  %record.455.next = add i64 %record.455.i, 1
  br label %record.455.loop
record.455.done:
  br label %record.367.latch
record.367.latch:
  %record.367.next = add i64 %record.367.i, 1
  br label %record.367.loop
record.367.done:
  %record.464 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.465 = icmp eq i32 %record.464, 0
  br i1 %record.465, label %record.466.ok, label %record.466.bad
record.466.bad:
  call void @pruv_panic_requires(ptr @.str.5, ptr @.str.2)
  unreachable
record.466.ok:
  %r = call i64 @read_rows__pruv_body(ptr %a.v)
  ret i64 %r
}

define internal void @rows__pruv_body(ptr %out, ptr %p.v) alwaysinline {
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
  br label %record.7.start
record.7.start:
  br label %record.7.loop
record.7.loop:
  %record.7.i = phi i64 [ 0, %record.7.start ], [ %record.7.next, %record.7.latch ]
  %record.8 = icmp eq i64 %record.7.i, %record.6
  br i1 %record.8, label %record.7.done, label %record.7.item
record.7.item:
  %record.9 = getelementptr %pruv_t_Event, ptr %record.4, i64 %record.7.i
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
  %record.18 = load i64, ptr %record.17
  %record.19 = icmp ult i64 %record.18, 2
  br i1 %record.19, label %record.20.ok, label %record.20.bad
record.20.bad:
  call void @pruv_panic_repr(i64 %record.18, ptr @.str.0)
  unreachable
record.20.ok:
  %record.21 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.22 = load i8, ptr %record.21
  %record.23 = zext i8 %record.22 to i64
  %record.24 = icmp ult i64 %record.23, 2
  br i1 %record.24, label %record.25.ok, label %record.25.bad
record.25.bad:
  call void @pruv_panic_repr(i64 %record.23, ptr @.str.0)
  unreachable
record.25.ok:
  %record.27 = icmp eq i64 %record.23, 1
  br i1 %record.27, label %record.26.active, label %record.26.done
record.26.active:
  %record.28 = getelementptr i8, ptr %record.21, i64 8
  br label %record.26.done
record.26.done:
  %record.29 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  %record.30 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  %record.31 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
  %record.32 = load i8, ptr %record.31
  %record.33 = zext i8 %record.32 to i64
  %record.34 = icmp ult i64 %record.33, 2
  br i1 %record.34, label %record.35.ok, label %record.35.bad
record.35.bad:
  call void @pruv_panic_repr(i64 %record.33, ptr @.str.0)
  unreachable
record.35.ok:
  %record.37 = icmp eq i64 %record.33, 1
  br i1 %record.37, label %record.36.active, label %record.36.done
record.36.active:
  %record.38 = getelementptr i8, ptr %record.31, i64 8
  %record.39 = getelementptr %pruv_t_Inner, ptr %record.38, i32 0, i32 0
  br label %record.36.done
record.36.done:
  %record.40 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
  %record.41 = load i8, ptr %record.40
  %record.42 = zext i8 %record.41 to i64
  %record.43 = icmp ult i64 %record.42, 2
  br i1 %record.43, label %record.44.ok, label %record.44.bad
record.44.bad:
  call void @pruv_panic_repr(i64 %record.42, ptr @.str.0)
  unreachable
record.44.ok:
  %record.46 = icmp eq i64 %record.42, 1
  br i1 %record.46, label %record.45.active, label %record.45.done
record.45.active:
  %record.47 = getelementptr i8, ptr %record.40, i64 8
  br label %record.45.done
record.45.done:
  %record.48 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.49 = load i8, ptr %record.48
  %record.50 = zext i8 %record.49 to i64
  %record.51 = icmp ult i64 %record.50, 2
  br i1 %record.51, label %record.52.ok, label %record.52.bad
record.52.bad:
  call void @pruv_panic_repr(i64 %record.50, ptr @.str.0)
  unreachable
record.52.ok:
  %record.54 = icmp eq i64 %record.50, 1
  br i1 %record.54, label %record.53.active, label %record.53.done
record.53.active:
  %record.55 = getelementptr i8, ptr %record.48, i64 1
  br label %record.53.done
record.53.done:
  %record.56 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  %record.57 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  %record.58 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  %record.59 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 0
  %record.60 = load i64, ptr %record.59
  %record.62 = icmp eq i64 %record.60, 1
  br i1 %record.62, label %record.61.active, label %record.61.done
record.61.active:
  %record.63 = getelementptr %pruv_v_EventKind__Text, ptr %record.59, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.63, i64 1, i64 1)
  %record.64 = load ptr, ptr %record.63
  %record.65 = getelementptr i64, ptr %record.63, i64 1
  %record.66 = load i64, ptr %record.65
  br label %record.61.done
record.61.done:
  %record.67 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 1
  %record.68 = load i64, ptr %record.67
  %record.69 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.70 = load i8, ptr %record.69
  %record.71 = zext i8 %record.70 to i64
  %record.73 = icmp eq i64 %record.71, 1
  br i1 %record.73, label %record.72.active, label %record.72.done
record.72.active:
  %record.74 = getelementptr i8, ptr %record.69, i64 8
  br label %record.72.done
record.72.done:
  %record.75 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.75, i64 1, i64 1)
  %record.76 = load ptr, ptr %record.75
  %record.77 = getelementptr i64, ptr %record.75, i64 1
  %record.78 = load i64, ptr %record.77
  %record.79 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.79, i64 8, i64 8)
  %record.80 = load ptr, ptr %record.79
  %record.81 = getelementptr i64, ptr %record.79, i64 1
  %record.82 = load i64, ptr %record.81
  %record.83 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
  %record.84 = load i8, ptr %record.83
  %record.85 = zext i8 %record.84 to i64
  %record.87 = icmp eq i64 %record.85, 1
  br i1 %record.87, label %record.86.active, label %record.86.done
record.86.active:
  %record.88 = getelementptr i8, ptr %record.83, i64 8
  %record.89 = getelementptr %pruv_t_Inner, ptr %record.88, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.89, i64 8, i64 8)
  %record.90 = load ptr, ptr %record.89
  %record.91 = getelementptr i64, ptr %record.89, i64 1
  %record.92 = load i64, ptr %record.91
  br label %record.86.done
record.86.done:
  %record.93 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
  %record.94 = load i8, ptr %record.93
  %record.95 = zext i8 %record.94 to i64
  %record.97 = icmp eq i64 %record.95, 1
  br i1 %record.97, label %record.96.active, label %record.96.done
record.96.active:
  %record.98 = getelementptr i8, ptr %record.93, i64 8
  call void @pruv_owned_check_v1(ptr %record.98, i64 1, i64 1)
  %record.99 = load ptr, ptr %record.98
  %record.100 = getelementptr i64, ptr %record.98, i64 1
  %record.101 = load i64, ptr %record.100
  br label %record.96.done
record.96.done:
  %record.102 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.103 = load i8, ptr %record.102
  %record.104 = zext i8 %record.103 to i64
  %record.106 = icmp eq i64 %record.104, 1
  br i1 %record.106, label %record.105.active, label %record.105.done
record.105.active:
  %record.107 = getelementptr i8, ptr %record.102, i64 1
  br label %record.105.done
record.105.done:
  %record.108 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.108, i64 1, i64 1)
  %record.109 = load ptr, ptr %record.108
  %record.110 = getelementptr i64, ptr %record.108, i64 1
  %record.111 = load i64, ptr %record.110
  %record.112 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.112, i64 24, i64 8)
  %record.113 = load ptr, ptr %record.112
  %record.114 = getelementptr i64, ptr %record.112, i64 1
  %record.115 = load i64, ptr %record.114
  %record.116 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.116, i64 24, i64 8)
  %record.117 = load ptr, ptr %record.116
  %record.118 = getelementptr i64, ptr %record.116, i64 1
  %record.119 = load i64, ptr %record.118
  %record.120 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 0
  %record.121 = load i64, ptr %record.120
  %record.123 = icmp eq i64 %record.121, 1
  br i1 %record.123, label %record.122.active, label %record.122.done
record.122.active:
  %record.124 = getelementptr %pruv_v_EventKind__Text, ptr %record.120, i32 0, i32 1
  %record.125 = load ptr, ptr %record.124
  %record.126 = getelementptr i64, ptr %record.124, i64 1
  %record.127 = load i64, ptr %record.126
  br label %record.122.done
record.122.done:
  %record.128 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 1
  %record.129 = load i64, ptr %record.128
  %record.130 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.131 = load i8, ptr %record.130
  %record.132 = zext i8 %record.131 to i64
  %record.134 = icmp eq i64 %record.132, 1
  br i1 %record.134, label %record.133.active, label %record.133.done
record.133.active:
  %record.135 = getelementptr i8, ptr %record.130, i64 8
  br label %record.133.done
record.133.done:
  %record.136 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  %record.137 = load ptr, ptr %record.136
  %record.138 = getelementptr i64, ptr %record.136, i64 1
  %record.139 = load i64, ptr %record.138
  %record.140 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  %record.141 = load ptr, ptr %record.140
  %record.142 = getelementptr i64, ptr %record.140, i64 1
  %record.143 = load i64, ptr %record.142
  %record.144 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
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
  %record.154 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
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
  %record.163 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.164 = load i8, ptr %record.163
  %record.165 = zext i8 %record.164 to i64
  %record.167 = icmp eq i64 %record.165, 1
  br i1 %record.167, label %record.166.active, label %record.166.done
record.166.active:
  %record.168 = getelementptr i8, ptr %record.163, i64 1
  br label %record.166.done
record.166.done:
  %record.169 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  %record.170 = load ptr, ptr %record.169
  %record.171 = getelementptr i64, ptr %record.169, i64 1
  %record.172 = load i64, ptr %record.171
  %record.173 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  %record.174 = load ptr, ptr %record.173
  %record.175 = getelementptr i64, ptr %record.173, i64 1
  %record.176 = load i64, ptr %record.175
  br label %record.177.start
record.177.start:
  br label %record.177.loop
record.177.loop:
  %record.177.i = phi i64 [ 0, %record.177.start ], [ %record.177.next, %record.177.latch ]
  %record.178 = icmp eq i64 %record.177.i, %record.176
  br i1 %record.178, label %record.177.done, label %record.177.item
record.177.item:
  %record.179 = getelementptr { ptr, i64, i64 }, ptr %record.174, i64 %record.177.i
  call void @pruv_owned_check_v1(ptr %record.179, i64 1, i64 1)
  %record.180 = load ptr, ptr %record.179
  %record.181 = getelementptr i64, ptr %record.179, i64 1
  %record.182 = load i64, ptr %record.181
  %record.183 = load ptr, ptr %record.179
  %record.184 = getelementptr i64, ptr %record.179, i64 1
  %record.185 = load i64, ptr %record.184
  br label %record.177.latch
record.177.latch:
  %record.177.next = add i64 %record.177.i, 1
  br label %record.177.loop
record.177.done:
  %record.186 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  %record.187 = load ptr, ptr %record.186
  %record.188 = getelementptr i64, ptr %record.186, i64 1
  %record.189 = load i64, ptr %record.188
  br label %record.190.start
record.190.start:
  br label %record.190.loop
record.190.loop:
  %record.190.i = phi i64 [ 0, %record.190.start ], [ %record.190.next, %record.190.latch ]
  %record.191 = icmp eq i64 %record.190.i, %record.189
  br i1 %record.191, label %record.190.done, label %record.190.item
record.190.item:
  %record.192 = getelementptr %pruv_t_Inner, ptr %record.187, i64 %record.190.i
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
  br label %record.190.latch
record.190.latch:
  %record.190.next = add i64 %record.190.i, 1
  br label %record.190.loop
record.190.done:
  br label %record.7.latch
record.7.latch:
  %record.7.next = add i64 %record.7.i, 1
  br label %record.7.loop
record.7.done:
  call void @pruv_owned_check_v1(ptr %a.v, i64 248, i64 8)
  %record.202 = load ptr, ptr %a.v
  %record.203 = getelementptr i64, ptr %a.v, i64 1
  %record.204 = load i64, ptr %record.203
  br label %record.205.start
record.205.start:
  br label %record.205.loop
record.205.loop:
  %record.205.i = phi i64 [ 0, %record.205.start ], [ %record.205.next, %record.205.latch ]
  %record.206 = icmp eq i64 %record.205.i, %record.204
  br i1 %record.206, label %record.205.done, label %record.205.item
record.205.item:
  %record.207 = getelementptr %pruv_t_Event, ptr %record.202, i64 %record.205.i
  %record.208 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 0
  %record.209 = load i64, ptr %record.208
  %record.211 = icmp eq i64 %record.209, 1
  br i1 %record.211, label %record.210.active, label %record.210.done
record.210.active:
  %record.212 = getelementptr %pruv_v_EventKind__Text, ptr %record.208, i32 0, i32 1
  %record.213 = load ptr, ptr %record.212
  %record.214 = getelementptr i64, ptr %record.212, i64 1
  %record.215 = load i64, ptr %record.214
  br label %record.210.done
record.210.done:
  %record.216 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 1
  %record.217 = load i64, ptr %record.216
  %record.218 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 2
  %record.219 = load i8, ptr %record.218
  %record.220 = zext i8 %record.219 to i64
  %record.222 = icmp eq i64 %record.220, 1
  br i1 %record.222, label %record.221.active, label %record.221.done
record.221.active:
  %record.223 = getelementptr i8, ptr %record.218, i64 8
  br label %record.221.done
record.221.done:
  %record.224 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 3
  %record.225 = load ptr, ptr %record.224
  %record.226 = getelementptr i64, ptr %record.224, i64 1
  %record.227 = load i64, ptr %record.226
  %record.228 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 4
  %record.229 = load ptr, ptr %record.228
  %record.230 = getelementptr i64, ptr %record.228, i64 1
  %record.231 = load i64, ptr %record.230
  %record.232 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 5
  %record.233 = load i8, ptr %record.232
  %record.234 = zext i8 %record.233 to i64
  %record.236 = icmp eq i64 %record.234, 1
  br i1 %record.236, label %record.235.active, label %record.235.done
record.235.active:
  %record.237 = getelementptr i8, ptr %record.232, i64 8
  %record.238 = getelementptr %pruv_t_Inner, ptr %record.237, i32 0, i32 0
  %record.239 = load ptr, ptr %record.238
  %record.240 = getelementptr i64, ptr %record.238, i64 1
  %record.241 = load i64, ptr %record.240
  br label %record.235.done
record.235.done:
  %record.242 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 6
  %record.243 = load i8, ptr %record.242
  %record.244 = zext i8 %record.243 to i64
  %record.246 = icmp eq i64 %record.244, 1
  br i1 %record.246, label %record.245.active, label %record.245.done
record.245.active:
  %record.247 = getelementptr i8, ptr %record.242, i64 8
  %record.248 = load ptr, ptr %record.247
  %record.249 = getelementptr i64, ptr %record.247, i64 1
  %record.250 = load i64, ptr %record.249
  br label %record.245.done
record.245.done:
  %record.251 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 7
  %record.252 = load i8, ptr %record.251
  %record.253 = zext i8 %record.252 to i64
  %record.255 = icmp eq i64 %record.253, 1
  br i1 %record.255, label %record.254.active, label %record.254.done
record.254.active:
  %record.256 = getelementptr i8, ptr %record.251, i64 1
  call void @pruv_check_bool(ptr %record.256, i64 1)
  br label %record.254.done
record.254.done:
  %record.257 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 8
  %record.258 = load ptr, ptr %record.257
  %record.259 = getelementptr i64, ptr %record.257, i64 1
  %record.260 = load i64, ptr %record.259
  call void @pruv_check_bool(ptr %record.258, i64 %record.260)
  %record.261 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 9
  %record.262 = load ptr, ptr %record.261
  %record.263 = getelementptr i64, ptr %record.261, i64 1
  %record.264 = load i64, ptr %record.263
  br label %record.265.start
record.265.start:
  br label %record.265.loop
record.265.loop:
  %record.265.i = phi i64 [ 0, %record.265.start ], [ %record.265.next, %record.265.latch ]
  %record.266 = icmp eq i64 %record.265.i, %record.264
  br i1 %record.266, label %record.265.done, label %record.265.item
record.265.item:
  %record.267 = getelementptr { ptr, i64, i64 }, ptr %record.262, i64 %record.265.i
  %record.268 = load ptr, ptr %record.267
  %record.269 = getelementptr i64, ptr %record.267, i64 1
  %record.270 = load i64, ptr %record.269
  br label %record.265.latch
record.265.latch:
  %record.265.next = add i64 %record.265.i, 1
  br label %record.265.loop
record.265.done:
  %record.271 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 10
  %record.272 = load ptr, ptr %record.271
  %record.273 = getelementptr i64, ptr %record.271, i64 1
  %record.274 = load i64, ptr %record.273
  br label %record.275.start
record.275.start:
  br label %record.275.loop
record.275.loop:
  %record.275.i = phi i64 [ 0, %record.275.start ], [ %record.275.next, %record.275.latch ]
  %record.276 = icmp eq i64 %record.275.i, %record.274
  br i1 %record.276, label %record.275.done, label %record.275.item
record.275.item:
  %record.277 = getelementptr %pruv_t_Inner, ptr %record.272, i64 %record.275.i
  %record.278 = getelementptr %pruv_t_Inner, ptr %record.277, i32 0, i32 0
  %record.279 = load ptr, ptr %record.278
  %record.280 = getelementptr i64, ptr %record.278, i64 1
  %record.281 = load i64, ptr %record.280
  br label %record.275.latch
record.275.latch:
  %record.275.next = add i64 %record.275.i, 1
  br label %record.275.loop
record.275.done:
  br label %record.205.latch
record.205.latch:
  %record.205.next = add i64 %record.205.i, 1
  br label %record.205.loop
record.205.done:
  %record.282 = load ptr, ptr %a.v
  %record.283 = getelementptr i64, ptr %a.v, i64 1
  %record.284 = load i64, ptr %record.283
  br label %record.285.start
record.285.start:
  br label %record.285.loop
record.285.loop:
  %record.285.i = phi i64 [ 0, %record.285.start ], [ %record.285.next, %record.285.latch ]
  %record.286 = icmp eq i64 %record.285.i, %record.284
  br i1 %record.286, label %record.285.done, label %record.285.item
record.285.item:
  %record.287 = getelementptr %pruv_t_Event, ptr %record.282, i64 %record.285.i
  %record.288 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 0
  %record.289 = load i64, ptr %record.288
  %record.291 = icmp eq i64 %record.289, 1
  br i1 %record.291, label %record.290.active, label %record.290.done
record.290.active:
  %record.292 = getelementptr %pruv_v_EventKind__Text, ptr %record.288, i32 0, i32 1
  %record.293 = load ptr, ptr %record.292
  %record.294 = getelementptr i64, ptr %record.292, i64 1
  %record.295 = load i64, ptr %record.294
  call void @pruv_check_utf8(ptr %record.293, i64 %record.295)
  br label %record.290.done
record.290.done:
  %record.296 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 1
  %record.297 = load i64, ptr %record.296
  %record.298 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 2
  %record.299 = load i8, ptr %record.298
  %record.300 = zext i8 %record.299 to i64
  %record.302 = icmp eq i64 %record.300, 1
  br i1 %record.302, label %record.301.active, label %record.301.done
record.301.active:
  %record.303 = getelementptr i8, ptr %record.298, i64 8
  br label %record.301.done
record.301.done:
  %record.304 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 3
  %record.305 = load ptr, ptr %record.304
  %record.306 = getelementptr i64, ptr %record.304, i64 1
  %record.307 = load i64, ptr %record.306
  call void @pruv_check_utf8(ptr %record.305, i64 %record.307)
  %record.308 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 4
  %record.309 = load ptr, ptr %record.308
  %record.310 = getelementptr i64, ptr %record.308, i64 1
  %record.311 = load i64, ptr %record.310
  %record.312 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 5
  %record.313 = load i8, ptr %record.312
  %record.314 = zext i8 %record.313 to i64
  %record.316 = icmp eq i64 %record.314, 1
  br i1 %record.316, label %record.315.active, label %record.315.done
record.315.active:
  %record.317 = getelementptr i8, ptr %record.312, i64 8
  %record.318 = getelementptr %pruv_t_Inner, ptr %record.317, i32 0, i32 0
  %record.319 = load ptr, ptr %record.318
  %record.320 = getelementptr i64, ptr %record.318, i64 1
  %record.321 = load i64, ptr %record.320
  br label %record.315.done
record.315.done:
  %record.322 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 6
  %record.323 = load i8, ptr %record.322
  %record.324 = zext i8 %record.323 to i64
  %record.326 = icmp eq i64 %record.324, 1
  br i1 %record.326, label %record.325.active, label %record.325.done
record.325.active:
  %record.327 = getelementptr i8, ptr %record.322, i64 8
  %record.328 = load ptr, ptr %record.327
  %record.329 = getelementptr i64, ptr %record.327, i64 1
  %record.330 = load i64, ptr %record.329
  call void @pruv_check_utf8(ptr %record.328, i64 %record.330)
  br label %record.325.done
record.325.done:
  %record.331 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 7
  %record.332 = load i8, ptr %record.331
  %record.333 = zext i8 %record.332 to i64
  %record.335 = icmp eq i64 %record.333, 1
  br i1 %record.335, label %record.334.active, label %record.334.done
record.334.active:
  %record.336 = getelementptr i8, ptr %record.331, i64 1
  br label %record.334.done
record.334.done:
  %record.337 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 8
  %record.338 = load ptr, ptr %record.337
  %record.339 = getelementptr i64, ptr %record.337, i64 1
  %record.340 = load i64, ptr %record.339
  %record.341 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 9
  %record.342 = load ptr, ptr %record.341
  %record.343 = getelementptr i64, ptr %record.341, i64 1
  %record.344 = load i64, ptr %record.343
  br label %record.345.start
record.345.start:
  br label %record.345.loop
record.345.loop:
  %record.345.i = phi i64 [ 0, %record.345.start ], [ %record.345.next, %record.345.latch ]
  %record.346 = icmp eq i64 %record.345.i, %record.344
  br i1 %record.346, label %record.345.done, label %record.345.item
record.345.item:
  %record.347 = getelementptr { ptr, i64, i64 }, ptr %record.342, i64 %record.345.i
  %record.348 = load ptr, ptr %record.347
  %record.349 = getelementptr i64, ptr %record.347, i64 1
  %record.350 = load i64, ptr %record.349
  call void @pruv_check_utf8(ptr %record.348, i64 %record.350)
  br label %record.345.latch
record.345.latch:
  %record.345.next = add i64 %record.345.i, 1
  br label %record.345.loop
record.345.done:
  %record.351 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 10
  %record.352 = load ptr, ptr %record.351
  %record.353 = getelementptr i64, ptr %record.351, i64 1
  %record.354 = load i64, ptr %record.353
  br label %record.355.start
record.355.start:
  br label %record.355.loop
record.355.loop:
  %record.355.i = phi i64 [ 0, %record.355.start ], [ %record.355.next, %record.355.latch ]
  %record.356 = icmp eq i64 %record.355.i, %record.354
  br i1 %record.356, label %record.355.done, label %record.355.item
record.355.item:
  %record.357 = getelementptr %pruv_t_Inner, ptr %record.352, i64 %record.355.i
  %record.358 = getelementptr %pruv_t_Inner, ptr %record.357, i32 0, i32 0
  %record.359 = load ptr, ptr %record.358
  %record.360 = getelementptr i64, ptr %record.358, i64 1
  %record.361 = load i64, ptr %record.360
  br label %record.355.latch
record.355.latch:
  %record.355.next = add i64 %record.355.i, 1
  br label %record.355.loop
record.355.done:
  br label %record.285.latch
record.285.latch:
  %record.285.next = add i64 %record.285.i, 1
  br label %record.285.loop
record.285.done:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  call void @pruv_region_push_v1(ptr %regions, ptr %out, i64 24, i64 1, i64 1)
  %record.362 = load ptr, ptr %a.v
  %record.363 = getelementptr i64, ptr %a.v, i64 1
  %record.364 = load i64, ptr %record.363
  %record.365 = getelementptr i64, ptr %a.v, i64 2
  %record.366 = load i64, ptr %record.365
  call void @pruv_region_push_v1(ptr %regions, ptr %record.362, i64 %record.366, i64 248, i64 0)
  br label %record.367.start
record.367.start:
  br label %record.367.loop
record.367.loop:
  %record.367.i = phi i64 [ 0, %record.367.start ], [ %record.367.next, %record.367.latch ]
  %record.368 = icmp eq i64 %record.367.i, %record.364
  br i1 %record.368, label %record.367.done, label %record.367.item
record.367.item:
  %record.369 = getelementptr %pruv_t_Event, ptr %record.362, i64 %record.367.i
  %record.370 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 0
  %record.371 = load i64, ptr %record.370
  %record.373 = icmp eq i64 %record.371, 1
  br i1 %record.373, label %record.372.active, label %record.372.done
record.372.active:
  %record.374 = getelementptr %pruv_v_EventKind__Text, ptr %record.370, i32 0, i32 1
  %record.375 = load ptr, ptr %record.374
  %record.376 = getelementptr i64, ptr %record.374, i64 1
  %record.377 = load i64, ptr %record.376
  %record.378 = getelementptr i64, ptr %record.374, i64 2
  %record.379 = load i64, ptr %record.378
  call void @pruv_region_push_v1(ptr %regions, ptr %record.375, i64 %record.379, i64 1, i64 0)
  br label %record.372.done
record.372.done:
  %record.380 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 1
  %record.381 = load i64, ptr %record.380
  %record.382 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 2
  %record.383 = load i8, ptr %record.382
  %record.384 = zext i8 %record.383 to i64
  %record.386 = icmp eq i64 %record.384, 1
  br i1 %record.386, label %record.385.active, label %record.385.done
record.385.active:
  %record.387 = getelementptr i8, ptr %record.382, i64 8
  br label %record.385.done
record.385.done:
  %record.388 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 3
  %record.389 = load ptr, ptr %record.388
  %record.390 = getelementptr i64, ptr %record.388, i64 1
  %record.391 = load i64, ptr %record.390
  %record.392 = getelementptr i64, ptr %record.388, i64 2
  %record.393 = load i64, ptr %record.392
  call void @pruv_region_push_v1(ptr %regions, ptr %record.389, i64 %record.393, i64 1, i64 0)
  %record.394 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 4
  %record.395 = load ptr, ptr %record.394
  %record.396 = getelementptr i64, ptr %record.394, i64 1
  %record.397 = load i64, ptr %record.396
  %record.398 = getelementptr i64, ptr %record.394, i64 2
  %record.399 = load i64, ptr %record.398
  call void @pruv_region_push_v1(ptr %regions, ptr %record.395, i64 %record.399, i64 8, i64 0)
  %record.400 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 5
  %record.401 = load i8, ptr %record.400
  %record.402 = zext i8 %record.401 to i64
  %record.404 = icmp eq i64 %record.402, 1
  br i1 %record.404, label %record.403.active, label %record.403.done
record.403.active:
  %record.405 = getelementptr i8, ptr %record.400, i64 8
  %record.406 = getelementptr %pruv_t_Inner, ptr %record.405, i32 0, i32 0
  %record.407 = load ptr, ptr %record.406
  %record.408 = getelementptr i64, ptr %record.406, i64 1
  %record.409 = load i64, ptr %record.408
  %record.410 = getelementptr i64, ptr %record.406, i64 2
  %record.411 = load i64, ptr %record.410
  call void @pruv_region_push_v1(ptr %regions, ptr %record.407, i64 %record.411, i64 8, i64 0)
  br label %record.403.done
record.403.done:
  %record.412 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 6
  %record.413 = load i8, ptr %record.412
  %record.414 = zext i8 %record.413 to i64
  %record.416 = icmp eq i64 %record.414, 1
  br i1 %record.416, label %record.415.active, label %record.415.done
record.415.active:
  %record.417 = getelementptr i8, ptr %record.412, i64 8
  %record.418 = load ptr, ptr %record.417
  %record.419 = getelementptr i64, ptr %record.417, i64 1
  %record.420 = load i64, ptr %record.419
  %record.421 = getelementptr i64, ptr %record.417, i64 2
  %record.422 = load i64, ptr %record.421
  call void @pruv_region_push_v1(ptr %regions, ptr %record.418, i64 %record.422, i64 1, i64 0)
  br label %record.415.done
record.415.done:
  %record.423 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 7
  %record.424 = load i8, ptr %record.423
  %record.425 = zext i8 %record.424 to i64
  %record.427 = icmp eq i64 %record.425, 1
  br i1 %record.427, label %record.426.active, label %record.426.done
record.426.active:
  %record.428 = getelementptr i8, ptr %record.423, i64 1
  br label %record.426.done
record.426.done:
  %record.429 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 8
  %record.430 = load ptr, ptr %record.429
  %record.431 = getelementptr i64, ptr %record.429, i64 1
  %record.432 = load i64, ptr %record.431
  %record.433 = getelementptr i64, ptr %record.429, i64 2
  %record.434 = load i64, ptr %record.433
  call void @pruv_region_push_v1(ptr %regions, ptr %record.430, i64 %record.434, i64 1, i64 0)
  %record.435 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 9
  %record.436 = load ptr, ptr %record.435
  %record.437 = getelementptr i64, ptr %record.435, i64 1
  %record.438 = load i64, ptr %record.437
  %record.439 = getelementptr i64, ptr %record.435, i64 2
  %record.440 = load i64, ptr %record.439
  call void @pruv_region_push_v1(ptr %regions, ptr %record.436, i64 %record.440, i64 24, i64 0)
  br label %record.441.start
record.441.start:
  br label %record.441.loop
record.441.loop:
  %record.441.i = phi i64 [ 0, %record.441.start ], [ %record.441.next, %record.441.latch ]
  %record.442 = icmp eq i64 %record.441.i, %record.438
  br i1 %record.442, label %record.441.done, label %record.441.item
record.441.item:
  %record.443 = getelementptr { ptr, i64, i64 }, ptr %record.436, i64 %record.441.i
  %record.444 = load ptr, ptr %record.443
  %record.445 = getelementptr i64, ptr %record.443, i64 1
  %record.446 = load i64, ptr %record.445
  %record.447 = getelementptr i64, ptr %record.443, i64 2
  %record.448 = load i64, ptr %record.447
  call void @pruv_region_push_v1(ptr %regions, ptr %record.444, i64 %record.448, i64 1, i64 0)
  br label %record.441.latch
record.441.latch:
  %record.441.next = add i64 %record.441.i, 1
  br label %record.441.loop
record.441.done:
  %record.449 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 10
  %record.450 = load ptr, ptr %record.449
  %record.451 = getelementptr i64, ptr %record.449, i64 1
  %record.452 = load i64, ptr %record.451
  %record.453 = getelementptr i64, ptr %record.449, i64 2
  %record.454 = load i64, ptr %record.453
  call void @pruv_region_push_v1(ptr %regions, ptr %record.450, i64 %record.454, i64 24, i64 0)
  br label %record.455.start
record.455.start:
  br label %record.455.loop
record.455.loop:
  %record.455.i = phi i64 [ 0, %record.455.start ], [ %record.455.next, %record.455.latch ]
  %record.456 = icmp eq i64 %record.455.i, %record.452
  br i1 %record.456, label %record.455.done, label %record.455.item
record.455.item:
  %record.457 = getelementptr %pruv_t_Inner, ptr %record.450, i64 %record.455.i
  %record.458 = getelementptr %pruv_t_Inner, ptr %record.457, i32 0, i32 0
  %record.459 = load ptr, ptr %record.458
  %record.460 = getelementptr i64, ptr %record.458, i64 1
  %record.461 = load i64, ptr %record.460
  %record.462 = getelementptr i64, ptr %record.458, i64 2
  %record.463 = load i64, ptr %record.462
  call void @pruv_region_push_v1(ptr %regions, ptr %record.459, i64 %record.463, i64 8, i64 0)
  br label %record.455.latch
record.455.latch:
  %record.455.next = add i64 %record.455.i, 1
  br label %record.455.loop
record.455.done:
  br label %record.367.latch
record.367.latch:
  %record.367.next = add i64 %record.367.i, 1
  br label %record.367.loop
record.367.done:
  %record.464 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.465 = icmp eq i32 %record.464, 0
  br i1 %record.465, label %record.466.ok, label %record.466.bad
record.466.bad:
  call void @pruv_panic_requires(ptr @.str.6, ptr @.str.2)
  unreachable
record.466.ok:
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

define void @pruv_abi_rows__typed(ptr %a.v, ptr %out) alwaysinline {
entry:
  call void @pruv_owned_check_v1(ptr %a.v, i64 248, i64 8)
  %record.1 = load ptr, ptr %a.v
  %record.2 = getelementptr i64, ptr %a.v, i64 1
  %record.3 = load i64, ptr %record.2
  %record.4 = load ptr, ptr %a.v
  %record.5 = getelementptr i64, ptr %a.v, i64 1
  %record.6 = load i64, ptr %record.5
  br label %record.7.start
record.7.start:
  br label %record.7.loop
record.7.loop:
  %record.7.i = phi i64 [ 0, %record.7.start ], [ %record.7.next, %record.7.latch ]
  %record.8 = icmp eq i64 %record.7.i, %record.6
  br i1 %record.8, label %record.7.done, label %record.7.item
record.7.item:
  %record.9 = getelementptr %pruv_t_Event, ptr %record.4, i64 %record.7.i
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
  %record.18 = load i64, ptr %record.17
  %record.19 = icmp ult i64 %record.18, 2
  br i1 %record.19, label %record.20.ok, label %record.20.bad
record.20.bad:
  call void @pruv_panic_repr(i64 %record.18, ptr @.str.0)
  unreachable
record.20.ok:
  %record.21 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.22 = load i8, ptr %record.21
  %record.23 = zext i8 %record.22 to i64
  %record.24 = icmp ult i64 %record.23, 2
  br i1 %record.24, label %record.25.ok, label %record.25.bad
record.25.bad:
  call void @pruv_panic_repr(i64 %record.23, ptr @.str.0)
  unreachable
record.25.ok:
  %record.27 = icmp eq i64 %record.23, 1
  br i1 %record.27, label %record.26.active, label %record.26.done
record.26.active:
  %record.28 = getelementptr i8, ptr %record.21, i64 8
  br label %record.26.done
record.26.done:
  %record.29 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  %record.30 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  %record.31 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
  %record.32 = load i8, ptr %record.31
  %record.33 = zext i8 %record.32 to i64
  %record.34 = icmp ult i64 %record.33, 2
  br i1 %record.34, label %record.35.ok, label %record.35.bad
record.35.bad:
  call void @pruv_panic_repr(i64 %record.33, ptr @.str.0)
  unreachable
record.35.ok:
  %record.37 = icmp eq i64 %record.33, 1
  br i1 %record.37, label %record.36.active, label %record.36.done
record.36.active:
  %record.38 = getelementptr i8, ptr %record.31, i64 8
  %record.39 = getelementptr %pruv_t_Inner, ptr %record.38, i32 0, i32 0
  br label %record.36.done
record.36.done:
  %record.40 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
  %record.41 = load i8, ptr %record.40
  %record.42 = zext i8 %record.41 to i64
  %record.43 = icmp ult i64 %record.42, 2
  br i1 %record.43, label %record.44.ok, label %record.44.bad
record.44.bad:
  call void @pruv_panic_repr(i64 %record.42, ptr @.str.0)
  unreachable
record.44.ok:
  %record.46 = icmp eq i64 %record.42, 1
  br i1 %record.46, label %record.45.active, label %record.45.done
record.45.active:
  %record.47 = getelementptr i8, ptr %record.40, i64 8
  br label %record.45.done
record.45.done:
  %record.48 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.49 = load i8, ptr %record.48
  %record.50 = zext i8 %record.49 to i64
  %record.51 = icmp ult i64 %record.50, 2
  br i1 %record.51, label %record.52.ok, label %record.52.bad
record.52.bad:
  call void @pruv_panic_repr(i64 %record.50, ptr @.str.0)
  unreachable
record.52.ok:
  %record.54 = icmp eq i64 %record.50, 1
  br i1 %record.54, label %record.53.active, label %record.53.done
record.53.active:
  %record.55 = getelementptr i8, ptr %record.48, i64 1
  br label %record.53.done
record.53.done:
  %record.56 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  %record.57 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  %record.58 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  %record.59 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 0
  %record.60 = load i64, ptr %record.59
  %record.62 = icmp eq i64 %record.60, 1
  br i1 %record.62, label %record.61.active, label %record.61.done
record.61.active:
  %record.63 = getelementptr %pruv_v_EventKind__Text, ptr %record.59, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.63, i64 1, i64 1)
  %record.64 = load ptr, ptr %record.63
  %record.65 = getelementptr i64, ptr %record.63, i64 1
  %record.66 = load i64, ptr %record.65
  br label %record.61.done
record.61.done:
  %record.67 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 1
  %record.68 = load i64, ptr %record.67
  %record.69 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.70 = load i8, ptr %record.69
  %record.71 = zext i8 %record.70 to i64
  %record.73 = icmp eq i64 %record.71, 1
  br i1 %record.73, label %record.72.active, label %record.72.done
record.72.active:
  %record.74 = getelementptr i8, ptr %record.69, i64 8
  br label %record.72.done
record.72.done:
  %record.75 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.75, i64 1, i64 1)
  %record.76 = load ptr, ptr %record.75
  %record.77 = getelementptr i64, ptr %record.75, i64 1
  %record.78 = load i64, ptr %record.77
  %record.79 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.79, i64 8, i64 8)
  %record.80 = load ptr, ptr %record.79
  %record.81 = getelementptr i64, ptr %record.79, i64 1
  %record.82 = load i64, ptr %record.81
  %record.83 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
  %record.84 = load i8, ptr %record.83
  %record.85 = zext i8 %record.84 to i64
  %record.87 = icmp eq i64 %record.85, 1
  br i1 %record.87, label %record.86.active, label %record.86.done
record.86.active:
  %record.88 = getelementptr i8, ptr %record.83, i64 8
  %record.89 = getelementptr %pruv_t_Inner, ptr %record.88, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.89, i64 8, i64 8)
  %record.90 = load ptr, ptr %record.89
  %record.91 = getelementptr i64, ptr %record.89, i64 1
  %record.92 = load i64, ptr %record.91
  br label %record.86.done
record.86.done:
  %record.93 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
  %record.94 = load i8, ptr %record.93
  %record.95 = zext i8 %record.94 to i64
  %record.97 = icmp eq i64 %record.95, 1
  br i1 %record.97, label %record.96.active, label %record.96.done
record.96.active:
  %record.98 = getelementptr i8, ptr %record.93, i64 8
  call void @pruv_owned_check_v1(ptr %record.98, i64 1, i64 1)
  %record.99 = load ptr, ptr %record.98
  %record.100 = getelementptr i64, ptr %record.98, i64 1
  %record.101 = load i64, ptr %record.100
  br label %record.96.done
record.96.done:
  %record.102 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.103 = load i8, ptr %record.102
  %record.104 = zext i8 %record.103 to i64
  %record.106 = icmp eq i64 %record.104, 1
  br i1 %record.106, label %record.105.active, label %record.105.done
record.105.active:
  %record.107 = getelementptr i8, ptr %record.102, i64 1
  br label %record.105.done
record.105.done:
  %record.108 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.108, i64 1, i64 1)
  %record.109 = load ptr, ptr %record.108
  %record.110 = getelementptr i64, ptr %record.108, i64 1
  %record.111 = load i64, ptr %record.110
  %record.112 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.112, i64 24, i64 8)
  %record.113 = load ptr, ptr %record.112
  %record.114 = getelementptr i64, ptr %record.112, i64 1
  %record.115 = load i64, ptr %record.114
  %record.116 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.116, i64 24, i64 8)
  %record.117 = load ptr, ptr %record.116
  %record.118 = getelementptr i64, ptr %record.116, i64 1
  %record.119 = load i64, ptr %record.118
  %record.120 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 0
  %record.121 = load i64, ptr %record.120
  %record.123 = icmp eq i64 %record.121, 1
  br i1 %record.123, label %record.122.active, label %record.122.done
record.122.active:
  %record.124 = getelementptr %pruv_v_EventKind__Text, ptr %record.120, i32 0, i32 1
  %record.125 = load ptr, ptr %record.124
  %record.126 = getelementptr i64, ptr %record.124, i64 1
  %record.127 = load i64, ptr %record.126
  br label %record.122.done
record.122.done:
  %record.128 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 1
  %record.129 = load i64, ptr %record.128
  %record.130 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 2
  %record.131 = load i8, ptr %record.130
  %record.132 = zext i8 %record.131 to i64
  %record.134 = icmp eq i64 %record.132, 1
  br i1 %record.134, label %record.133.active, label %record.133.done
record.133.active:
  %record.135 = getelementptr i8, ptr %record.130, i64 8
  br label %record.133.done
record.133.done:
  %record.136 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 3
  %record.137 = load ptr, ptr %record.136
  %record.138 = getelementptr i64, ptr %record.136, i64 1
  %record.139 = load i64, ptr %record.138
  %record.140 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 4
  %record.141 = load ptr, ptr %record.140
  %record.142 = getelementptr i64, ptr %record.140, i64 1
  %record.143 = load i64, ptr %record.142
  %record.144 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 5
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
  %record.154 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 6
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
  %record.163 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 7
  %record.164 = load i8, ptr %record.163
  %record.165 = zext i8 %record.164 to i64
  %record.167 = icmp eq i64 %record.165, 1
  br i1 %record.167, label %record.166.active, label %record.166.done
record.166.active:
  %record.168 = getelementptr i8, ptr %record.163, i64 1
  br label %record.166.done
record.166.done:
  %record.169 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 8
  %record.170 = load ptr, ptr %record.169
  %record.171 = getelementptr i64, ptr %record.169, i64 1
  %record.172 = load i64, ptr %record.171
  %record.173 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 9
  %record.174 = load ptr, ptr %record.173
  %record.175 = getelementptr i64, ptr %record.173, i64 1
  %record.176 = load i64, ptr %record.175
  br label %record.177.start
record.177.start:
  br label %record.177.loop
record.177.loop:
  %record.177.i = phi i64 [ 0, %record.177.start ], [ %record.177.next, %record.177.latch ]
  %record.178 = icmp eq i64 %record.177.i, %record.176
  br i1 %record.178, label %record.177.done, label %record.177.item
record.177.item:
  %record.179 = getelementptr { ptr, i64, i64 }, ptr %record.174, i64 %record.177.i
  call void @pruv_owned_check_v1(ptr %record.179, i64 1, i64 1)
  %record.180 = load ptr, ptr %record.179
  %record.181 = getelementptr i64, ptr %record.179, i64 1
  %record.182 = load i64, ptr %record.181
  %record.183 = load ptr, ptr %record.179
  %record.184 = getelementptr i64, ptr %record.179, i64 1
  %record.185 = load i64, ptr %record.184
  br label %record.177.latch
record.177.latch:
  %record.177.next = add i64 %record.177.i, 1
  br label %record.177.loop
record.177.done:
  %record.186 = getelementptr %pruv_t_Event, ptr %record.9, i32 0, i32 10
  %record.187 = load ptr, ptr %record.186
  %record.188 = getelementptr i64, ptr %record.186, i64 1
  %record.189 = load i64, ptr %record.188
  br label %record.190.start
record.190.start:
  br label %record.190.loop
record.190.loop:
  %record.190.i = phi i64 [ 0, %record.190.start ], [ %record.190.next, %record.190.latch ]
  %record.191 = icmp eq i64 %record.190.i, %record.189
  br i1 %record.191, label %record.190.done, label %record.190.item
record.190.item:
  %record.192 = getelementptr %pruv_t_Inner, ptr %record.187, i64 %record.190.i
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
  br label %record.190.latch
record.190.latch:
  %record.190.next = add i64 %record.190.i, 1
  br label %record.190.loop
record.190.done:
  br label %record.7.latch
record.7.latch:
  %record.7.next = add i64 %record.7.i, 1
  br label %record.7.loop
record.7.done:
  call void @pruv_owned_check_v1(ptr %a.v, i64 248, i64 8)
  %record.202 = load ptr, ptr %a.v
  %record.203 = getelementptr i64, ptr %a.v, i64 1
  %record.204 = load i64, ptr %record.203
  br label %record.205.start
record.205.start:
  br label %record.205.loop
record.205.loop:
  %record.205.i = phi i64 [ 0, %record.205.start ], [ %record.205.next, %record.205.latch ]
  %record.206 = icmp eq i64 %record.205.i, %record.204
  br i1 %record.206, label %record.205.done, label %record.205.item
record.205.item:
  %record.207 = getelementptr %pruv_t_Event, ptr %record.202, i64 %record.205.i
  %record.208 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 0
  %record.209 = load i64, ptr %record.208
  %record.211 = icmp eq i64 %record.209, 1
  br i1 %record.211, label %record.210.active, label %record.210.done
record.210.active:
  %record.212 = getelementptr %pruv_v_EventKind__Text, ptr %record.208, i32 0, i32 1
  %record.213 = load ptr, ptr %record.212
  %record.214 = getelementptr i64, ptr %record.212, i64 1
  %record.215 = load i64, ptr %record.214
  br label %record.210.done
record.210.done:
  %record.216 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 1
  %record.217 = load i64, ptr %record.216
  %record.218 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 2
  %record.219 = load i8, ptr %record.218
  %record.220 = zext i8 %record.219 to i64
  %record.222 = icmp eq i64 %record.220, 1
  br i1 %record.222, label %record.221.active, label %record.221.done
record.221.active:
  %record.223 = getelementptr i8, ptr %record.218, i64 8
  br label %record.221.done
record.221.done:
  %record.224 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 3
  %record.225 = load ptr, ptr %record.224
  %record.226 = getelementptr i64, ptr %record.224, i64 1
  %record.227 = load i64, ptr %record.226
  %record.228 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 4
  %record.229 = load ptr, ptr %record.228
  %record.230 = getelementptr i64, ptr %record.228, i64 1
  %record.231 = load i64, ptr %record.230
  %record.232 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 5
  %record.233 = load i8, ptr %record.232
  %record.234 = zext i8 %record.233 to i64
  %record.236 = icmp eq i64 %record.234, 1
  br i1 %record.236, label %record.235.active, label %record.235.done
record.235.active:
  %record.237 = getelementptr i8, ptr %record.232, i64 8
  %record.238 = getelementptr %pruv_t_Inner, ptr %record.237, i32 0, i32 0
  %record.239 = load ptr, ptr %record.238
  %record.240 = getelementptr i64, ptr %record.238, i64 1
  %record.241 = load i64, ptr %record.240
  br label %record.235.done
record.235.done:
  %record.242 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 6
  %record.243 = load i8, ptr %record.242
  %record.244 = zext i8 %record.243 to i64
  %record.246 = icmp eq i64 %record.244, 1
  br i1 %record.246, label %record.245.active, label %record.245.done
record.245.active:
  %record.247 = getelementptr i8, ptr %record.242, i64 8
  %record.248 = load ptr, ptr %record.247
  %record.249 = getelementptr i64, ptr %record.247, i64 1
  %record.250 = load i64, ptr %record.249
  br label %record.245.done
record.245.done:
  %record.251 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 7
  %record.252 = load i8, ptr %record.251
  %record.253 = zext i8 %record.252 to i64
  %record.255 = icmp eq i64 %record.253, 1
  br i1 %record.255, label %record.254.active, label %record.254.done
record.254.active:
  %record.256 = getelementptr i8, ptr %record.251, i64 1
  call void @pruv_check_bool(ptr %record.256, i64 1)
  br label %record.254.done
record.254.done:
  %record.257 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 8
  %record.258 = load ptr, ptr %record.257
  %record.259 = getelementptr i64, ptr %record.257, i64 1
  %record.260 = load i64, ptr %record.259
  call void @pruv_check_bool(ptr %record.258, i64 %record.260)
  %record.261 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 9
  %record.262 = load ptr, ptr %record.261
  %record.263 = getelementptr i64, ptr %record.261, i64 1
  %record.264 = load i64, ptr %record.263
  br label %record.265.start
record.265.start:
  br label %record.265.loop
record.265.loop:
  %record.265.i = phi i64 [ 0, %record.265.start ], [ %record.265.next, %record.265.latch ]
  %record.266 = icmp eq i64 %record.265.i, %record.264
  br i1 %record.266, label %record.265.done, label %record.265.item
record.265.item:
  %record.267 = getelementptr { ptr, i64, i64 }, ptr %record.262, i64 %record.265.i
  %record.268 = load ptr, ptr %record.267
  %record.269 = getelementptr i64, ptr %record.267, i64 1
  %record.270 = load i64, ptr %record.269
  br label %record.265.latch
record.265.latch:
  %record.265.next = add i64 %record.265.i, 1
  br label %record.265.loop
record.265.done:
  %record.271 = getelementptr %pruv_t_Event, ptr %record.207, i32 0, i32 10
  %record.272 = load ptr, ptr %record.271
  %record.273 = getelementptr i64, ptr %record.271, i64 1
  %record.274 = load i64, ptr %record.273
  br label %record.275.start
record.275.start:
  br label %record.275.loop
record.275.loop:
  %record.275.i = phi i64 [ 0, %record.275.start ], [ %record.275.next, %record.275.latch ]
  %record.276 = icmp eq i64 %record.275.i, %record.274
  br i1 %record.276, label %record.275.done, label %record.275.item
record.275.item:
  %record.277 = getelementptr %pruv_t_Inner, ptr %record.272, i64 %record.275.i
  %record.278 = getelementptr %pruv_t_Inner, ptr %record.277, i32 0, i32 0
  %record.279 = load ptr, ptr %record.278
  %record.280 = getelementptr i64, ptr %record.278, i64 1
  %record.281 = load i64, ptr %record.280
  br label %record.275.latch
record.275.latch:
  %record.275.next = add i64 %record.275.i, 1
  br label %record.275.loop
record.275.done:
  br label %record.205.latch
record.205.latch:
  %record.205.next = add i64 %record.205.i, 1
  br label %record.205.loop
record.205.done:
  %record.282 = load ptr, ptr %a.v
  %record.283 = getelementptr i64, ptr %a.v, i64 1
  %record.284 = load i64, ptr %record.283
  br label %record.285.start
record.285.start:
  br label %record.285.loop
record.285.loop:
  %record.285.i = phi i64 [ 0, %record.285.start ], [ %record.285.next, %record.285.latch ]
  %record.286 = icmp eq i64 %record.285.i, %record.284
  br i1 %record.286, label %record.285.done, label %record.285.item
record.285.item:
  %record.287 = getelementptr %pruv_t_Event, ptr %record.282, i64 %record.285.i
  %record.288 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 0
  %record.289 = load i64, ptr %record.288
  %record.291 = icmp eq i64 %record.289, 1
  br i1 %record.291, label %record.290.active, label %record.290.done
record.290.active:
  %record.292 = getelementptr %pruv_v_EventKind__Text, ptr %record.288, i32 0, i32 1
  %record.293 = load ptr, ptr %record.292
  %record.294 = getelementptr i64, ptr %record.292, i64 1
  %record.295 = load i64, ptr %record.294
  call void @pruv_check_utf8(ptr %record.293, i64 %record.295)
  br label %record.290.done
record.290.done:
  %record.296 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 1
  %record.297 = load i64, ptr %record.296
  %record.298 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 2
  %record.299 = load i8, ptr %record.298
  %record.300 = zext i8 %record.299 to i64
  %record.302 = icmp eq i64 %record.300, 1
  br i1 %record.302, label %record.301.active, label %record.301.done
record.301.active:
  %record.303 = getelementptr i8, ptr %record.298, i64 8
  br label %record.301.done
record.301.done:
  %record.304 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 3
  %record.305 = load ptr, ptr %record.304
  %record.306 = getelementptr i64, ptr %record.304, i64 1
  %record.307 = load i64, ptr %record.306
  call void @pruv_check_utf8(ptr %record.305, i64 %record.307)
  %record.308 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 4
  %record.309 = load ptr, ptr %record.308
  %record.310 = getelementptr i64, ptr %record.308, i64 1
  %record.311 = load i64, ptr %record.310
  %record.312 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 5
  %record.313 = load i8, ptr %record.312
  %record.314 = zext i8 %record.313 to i64
  %record.316 = icmp eq i64 %record.314, 1
  br i1 %record.316, label %record.315.active, label %record.315.done
record.315.active:
  %record.317 = getelementptr i8, ptr %record.312, i64 8
  %record.318 = getelementptr %pruv_t_Inner, ptr %record.317, i32 0, i32 0
  %record.319 = load ptr, ptr %record.318
  %record.320 = getelementptr i64, ptr %record.318, i64 1
  %record.321 = load i64, ptr %record.320
  br label %record.315.done
record.315.done:
  %record.322 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 6
  %record.323 = load i8, ptr %record.322
  %record.324 = zext i8 %record.323 to i64
  %record.326 = icmp eq i64 %record.324, 1
  br i1 %record.326, label %record.325.active, label %record.325.done
record.325.active:
  %record.327 = getelementptr i8, ptr %record.322, i64 8
  %record.328 = load ptr, ptr %record.327
  %record.329 = getelementptr i64, ptr %record.327, i64 1
  %record.330 = load i64, ptr %record.329
  call void @pruv_check_utf8(ptr %record.328, i64 %record.330)
  br label %record.325.done
record.325.done:
  %record.331 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 7
  %record.332 = load i8, ptr %record.331
  %record.333 = zext i8 %record.332 to i64
  %record.335 = icmp eq i64 %record.333, 1
  br i1 %record.335, label %record.334.active, label %record.334.done
record.334.active:
  %record.336 = getelementptr i8, ptr %record.331, i64 1
  br label %record.334.done
record.334.done:
  %record.337 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 8
  %record.338 = load ptr, ptr %record.337
  %record.339 = getelementptr i64, ptr %record.337, i64 1
  %record.340 = load i64, ptr %record.339
  %record.341 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 9
  %record.342 = load ptr, ptr %record.341
  %record.343 = getelementptr i64, ptr %record.341, i64 1
  %record.344 = load i64, ptr %record.343
  br label %record.345.start
record.345.start:
  br label %record.345.loop
record.345.loop:
  %record.345.i = phi i64 [ 0, %record.345.start ], [ %record.345.next, %record.345.latch ]
  %record.346 = icmp eq i64 %record.345.i, %record.344
  br i1 %record.346, label %record.345.done, label %record.345.item
record.345.item:
  %record.347 = getelementptr { ptr, i64, i64 }, ptr %record.342, i64 %record.345.i
  %record.348 = load ptr, ptr %record.347
  %record.349 = getelementptr i64, ptr %record.347, i64 1
  %record.350 = load i64, ptr %record.349
  call void @pruv_check_utf8(ptr %record.348, i64 %record.350)
  br label %record.345.latch
record.345.latch:
  %record.345.next = add i64 %record.345.i, 1
  br label %record.345.loop
record.345.done:
  %record.351 = getelementptr %pruv_t_Event, ptr %record.287, i32 0, i32 10
  %record.352 = load ptr, ptr %record.351
  %record.353 = getelementptr i64, ptr %record.351, i64 1
  %record.354 = load i64, ptr %record.353
  br label %record.355.start
record.355.start:
  br label %record.355.loop
record.355.loop:
  %record.355.i = phi i64 [ 0, %record.355.start ], [ %record.355.next, %record.355.latch ]
  %record.356 = icmp eq i64 %record.355.i, %record.354
  br i1 %record.356, label %record.355.done, label %record.355.item
record.355.item:
  %record.357 = getelementptr %pruv_t_Inner, ptr %record.352, i64 %record.355.i
  %record.358 = getelementptr %pruv_t_Inner, ptr %record.357, i32 0, i32 0
  %record.359 = load ptr, ptr %record.358
  %record.360 = getelementptr i64, ptr %record.358, i64 1
  %record.361 = load i64, ptr %record.360
  br label %record.355.latch
record.355.latch:
  %record.355.next = add i64 %record.355.i, 1
  br label %record.355.loop
record.355.done:
  br label %record.285.latch
record.285.latch:
  %record.285.next = add i64 %record.285.i, 1
  br label %record.285.loop
record.285.done:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  call void @pruv_region_push_v1(ptr %regions, ptr %out, i64 24, i64 1, i64 1)
  %record.362 = load ptr, ptr %a.v
  %record.363 = getelementptr i64, ptr %a.v, i64 1
  %record.364 = load i64, ptr %record.363
  %record.365 = getelementptr i64, ptr %a.v, i64 2
  %record.366 = load i64, ptr %record.365
  call void @pruv_region_push_v1(ptr %regions, ptr %record.362, i64 %record.366, i64 248, i64 0)
  br label %record.367.start
record.367.start:
  br label %record.367.loop
record.367.loop:
  %record.367.i = phi i64 [ 0, %record.367.start ], [ %record.367.next, %record.367.latch ]
  %record.368 = icmp eq i64 %record.367.i, %record.364
  br i1 %record.368, label %record.367.done, label %record.367.item
record.367.item:
  %record.369 = getelementptr %pruv_t_Event, ptr %record.362, i64 %record.367.i
  %record.370 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 0
  %record.371 = load i64, ptr %record.370
  %record.373 = icmp eq i64 %record.371, 1
  br i1 %record.373, label %record.372.active, label %record.372.done
record.372.active:
  %record.374 = getelementptr %pruv_v_EventKind__Text, ptr %record.370, i32 0, i32 1
  %record.375 = load ptr, ptr %record.374
  %record.376 = getelementptr i64, ptr %record.374, i64 1
  %record.377 = load i64, ptr %record.376
  %record.378 = getelementptr i64, ptr %record.374, i64 2
  %record.379 = load i64, ptr %record.378
  call void @pruv_region_push_v1(ptr %regions, ptr %record.375, i64 %record.379, i64 1, i64 0)
  br label %record.372.done
record.372.done:
  %record.380 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 1
  %record.381 = load i64, ptr %record.380
  %record.382 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 2
  %record.383 = load i8, ptr %record.382
  %record.384 = zext i8 %record.383 to i64
  %record.386 = icmp eq i64 %record.384, 1
  br i1 %record.386, label %record.385.active, label %record.385.done
record.385.active:
  %record.387 = getelementptr i8, ptr %record.382, i64 8
  br label %record.385.done
record.385.done:
  %record.388 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 3
  %record.389 = load ptr, ptr %record.388
  %record.390 = getelementptr i64, ptr %record.388, i64 1
  %record.391 = load i64, ptr %record.390
  %record.392 = getelementptr i64, ptr %record.388, i64 2
  %record.393 = load i64, ptr %record.392
  call void @pruv_region_push_v1(ptr %regions, ptr %record.389, i64 %record.393, i64 1, i64 0)
  %record.394 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 4
  %record.395 = load ptr, ptr %record.394
  %record.396 = getelementptr i64, ptr %record.394, i64 1
  %record.397 = load i64, ptr %record.396
  %record.398 = getelementptr i64, ptr %record.394, i64 2
  %record.399 = load i64, ptr %record.398
  call void @pruv_region_push_v1(ptr %regions, ptr %record.395, i64 %record.399, i64 8, i64 0)
  %record.400 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 5
  %record.401 = load i8, ptr %record.400
  %record.402 = zext i8 %record.401 to i64
  %record.404 = icmp eq i64 %record.402, 1
  br i1 %record.404, label %record.403.active, label %record.403.done
record.403.active:
  %record.405 = getelementptr i8, ptr %record.400, i64 8
  %record.406 = getelementptr %pruv_t_Inner, ptr %record.405, i32 0, i32 0
  %record.407 = load ptr, ptr %record.406
  %record.408 = getelementptr i64, ptr %record.406, i64 1
  %record.409 = load i64, ptr %record.408
  %record.410 = getelementptr i64, ptr %record.406, i64 2
  %record.411 = load i64, ptr %record.410
  call void @pruv_region_push_v1(ptr %regions, ptr %record.407, i64 %record.411, i64 8, i64 0)
  br label %record.403.done
record.403.done:
  %record.412 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 6
  %record.413 = load i8, ptr %record.412
  %record.414 = zext i8 %record.413 to i64
  %record.416 = icmp eq i64 %record.414, 1
  br i1 %record.416, label %record.415.active, label %record.415.done
record.415.active:
  %record.417 = getelementptr i8, ptr %record.412, i64 8
  %record.418 = load ptr, ptr %record.417
  %record.419 = getelementptr i64, ptr %record.417, i64 1
  %record.420 = load i64, ptr %record.419
  %record.421 = getelementptr i64, ptr %record.417, i64 2
  %record.422 = load i64, ptr %record.421
  call void @pruv_region_push_v1(ptr %regions, ptr %record.418, i64 %record.422, i64 1, i64 0)
  br label %record.415.done
record.415.done:
  %record.423 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 7
  %record.424 = load i8, ptr %record.423
  %record.425 = zext i8 %record.424 to i64
  %record.427 = icmp eq i64 %record.425, 1
  br i1 %record.427, label %record.426.active, label %record.426.done
record.426.active:
  %record.428 = getelementptr i8, ptr %record.423, i64 1
  br label %record.426.done
record.426.done:
  %record.429 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 8
  %record.430 = load ptr, ptr %record.429
  %record.431 = getelementptr i64, ptr %record.429, i64 1
  %record.432 = load i64, ptr %record.431
  %record.433 = getelementptr i64, ptr %record.429, i64 2
  %record.434 = load i64, ptr %record.433
  call void @pruv_region_push_v1(ptr %regions, ptr %record.430, i64 %record.434, i64 1, i64 0)
  %record.435 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 9
  %record.436 = load ptr, ptr %record.435
  %record.437 = getelementptr i64, ptr %record.435, i64 1
  %record.438 = load i64, ptr %record.437
  %record.439 = getelementptr i64, ptr %record.435, i64 2
  %record.440 = load i64, ptr %record.439
  call void @pruv_region_push_v1(ptr %regions, ptr %record.436, i64 %record.440, i64 24, i64 0)
  br label %record.441.start
record.441.start:
  br label %record.441.loop
record.441.loop:
  %record.441.i = phi i64 [ 0, %record.441.start ], [ %record.441.next, %record.441.latch ]
  %record.442 = icmp eq i64 %record.441.i, %record.438
  br i1 %record.442, label %record.441.done, label %record.441.item
record.441.item:
  %record.443 = getelementptr { ptr, i64, i64 }, ptr %record.436, i64 %record.441.i
  %record.444 = load ptr, ptr %record.443
  %record.445 = getelementptr i64, ptr %record.443, i64 1
  %record.446 = load i64, ptr %record.445
  %record.447 = getelementptr i64, ptr %record.443, i64 2
  %record.448 = load i64, ptr %record.447
  call void @pruv_region_push_v1(ptr %regions, ptr %record.444, i64 %record.448, i64 1, i64 0)
  br label %record.441.latch
record.441.latch:
  %record.441.next = add i64 %record.441.i, 1
  br label %record.441.loop
record.441.done:
  %record.449 = getelementptr %pruv_t_Event, ptr %record.369, i32 0, i32 10
  %record.450 = load ptr, ptr %record.449
  %record.451 = getelementptr i64, ptr %record.449, i64 1
  %record.452 = load i64, ptr %record.451
  %record.453 = getelementptr i64, ptr %record.449, i64 2
  %record.454 = load i64, ptr %record.453
  call void @pruv_region_push_v1(ptr %regions, ptr %record.450, i64 %record.454, i64 24, i64 0)
  br label %record.455.start
record.455.start:
  br label %record.455.loop
record.455.loop:
  %record.455.i = phi i64 [ 0, %record.455.start ], [ %record.455.next, %record.455.latch ]
  %record.456 = icmp eq i64 %record.455.i, %record.452
  br i1 %record.456, label %record.455.done, label %record.455.item
record.455.item:
  %record.457 = getelementptr %pruv_t_Inner, ptr %record.450, i64 %record.455.i
  %record.458 = getelementptr %pruv_t_Inner, ptr %record.457, i32 0, i32 0
  %record.459 = load ptr, ptr %record.458
  %record.460 = getelementptr i64, ptr %record.458, i64 1
  %record.461 = load i64, ptr %record.460
  %record.462 = getelementptr i64, ptr %record.458, i64 2
  %record.463 = load i64, ptr %record.462
  call void @pruv_region_push_v1(ptr %regions, ptr %record.459, i64 %record.463, i64 8, i64 0)
  br label %record.455.latch
record.455.latch:
  %record.455.next = add i64 %record.455.i, 1
  br label %record.455.loop
record.455.done:
  br label %record.367.latch
record.367.latch:
  %record.367.next = add i64 %record.367.i, 1
  br label %record.367.loop
record.367.done:
  %record.464 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.465 = icmp eq i32 %record.464, 0
  br i1 %record.465, label %record.466.ok, label %record.466.bad
record.466.bad:
  call void @pruv_panic_requires(ptr @.str.6, ptr @.str.2)
  unreachable
record.466.ok:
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

define internal i64 @overlap__pruv_body(ptr noalias nocapture %p.b.a, i64 %p.b.n, ptr noalias nocapture readonly %p.e) alwaysinline {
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
  %record.15 = load i64, ptr %record.14
  %record.16 = icmp ult i64 %record.15, 2
  br i1 %record.16, label %record.17.ok, label %record.17.bad
record.17.bad:
  call void @pruv_panic_repr(i64 %record.15, ptr @.str.0)
  unreachable
record.17.ok:
  %record.18 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.19 = load i8, ptr %record.18
  %record.20 = zext i8 %record.19 to i64
  %record.21 = icmp ult i64 %record.20, 2
  br i1 %record.21, label %record.22.ok, label %record.22.bad
record.22.bad:
  call void @pruv_panic_repr(i64 %record.20, ptr @.str.0)
  unreachable
record.22.ok:
  %record.24 = icmp eq i64 %record.20, 1
  br i1 %record.24, label %record.23.active, label %record.23.done
record.23.active:
  %record.25 = getelementptr i8, ptr %record.18, i64 8
  br label %record.23.done
record.23.done:
  %record.26 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.27 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.28 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.29 = load i8, ptr %record.28
  %record.30 = zext i8 %record.29 to i64
  %record.31 = icmp ult i64 %record.30, 2
  br i1 %record.31, label %record.32.ok, label %record.32.bad
record.32.bad:
  call void @pruv_panic_repr(i64 %record.30, ptr @.str.0)
  unreachable
record.32.ok:
  %record.34 = icmp eq i64 %record.30, 1
  br i1 %record.34, label %record.33.active, label %record.33.done
record.33.active:
  %record.35 = getelementptr i8, ptr %record.28, i64 8
  %record.36 = getelementptr %pruv_t_Inner, ptr %record.35, i32 0, i32 0
  br label %record.33.done
record.33.done:
  %record.37 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.38 = load i8, ptr %record.37
  %record.39 = zext i8 %record.38 to i64
  %record.40 = icmp ult i64 %record.39, 2
  br i1 %record.40, label %record.41.ok, label %record.41.bad
record.41.bad:
  call void @pruv_panic_repr(i64 %record.39, ptr @.str.0)
  unreachable
record.41.ok:
  %record.43 = icmp eq i64 %record.39, 1
  br i1 %record.43, label %record.42.active, label %record.42.done
record.42.active:
  %record.44 = getelementptr i8, ptr %record.37, i64 8
  br label %record.42.done
record.42.done:
  %record.45 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.46 = load i8, ptr %record.45
  %record.47 = zext i8 %record.46 to i64
  %record.48 = icmp ult i64 %record.47, 2
  br i1 %record.48, label %record.49.ok, label %record.49.bad
record.49.bad:
  call void @pruv_panic_repr(i64 %record.47, ptr @.str.0)
  unreachable
record.49.ok:
  %record.51 = icmp eq i64 %record.47, 1
  br i1 %record.51, label %record.50.active, label %record.50.done
record.50.active:
  %record.52 = getelementptr i8, ptr %record.45, i64 1
  br label %record.50.done
record.50.done:
  %record.53 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.54 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.55 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.56 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.57 = load i64, ptr %record.56
  %record.59 = icmp eq i64 %record.57, 1
  br i1 %record.59, label %record.58.active, label %record.58.done
record.58.active:
  %record.60 = getelementptr %pruv_v_EventKind__Text, ptr %record.56, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.60, i64 1, i64 1)
  %record.61 = load ptr, ptr %record.60
  %record.62 = getelementptr i64, ptr %record.60, i64 1
  %record.63 = load i64, ptr %record.62
  br label %record.58.done
record.58.done:
  %record.64 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.65 = load i64, ptr %record.64
  %record.66 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.67 = load i8, ptr %record.66
  %record.68 = zext i8 %record.67 to i64
  %record.70 = icmp eq i64 %record.68, 1
  br i1 %record.70, label %record.69.active, label %record.69.done
record.69.active:
  %record.71 = getelementptr i8, ptr %record.66, i64 8
  br label %record.69.done
record.69.done:
  %record.72 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.72, i64 1, i64 1)
  %record.73 = load ptr, ptr %record.72
  %record.74 = getelementptr i64, ptr %record.72, i64 1
  %record.75 = load i64, ptr %record.74
  %record.76 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.76, i64 8, i64 8)
  %record.77 = load ptr, ptr %record.76
  %record.78 = getelementptr i64, ptr %record.76, i64 1
  %record.79 = load i64, ptr %record.78
  %record.80 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.81 = load i8, ptr %record.80
  %record.82 = zext i8 %record.81 to i64
  %record.84 = icmp eq i64 %record.82, 1
  br i1 %record.84, label %record.83.active, label %record.83.done
record.83.active:
  %record.85 = getelementptr i8, ptr %record.80, i64 8
  %record.86 = getelementptr %pruv_t_Inner, ptr %record.85, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.86, i64 8, i64 8)
  %record.87 = load ptr, ptr %record.86
  %record.88 = getelementptr i64, ptr %record.86, i64 1
  %record.89 = load i64, ptr %record.88
  br label %record.83.done
record.83.done:
  %record.90 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.91 = load i8, ptr %record.90
  %record.92 = zext i8 %record.91 to i64
  %record.94 = icmp eq i64 %record.92, 1
  br i1 %record.94, label %record.93.active, label %record.93.done
record.93.active:
  %record.95 = getelementptr i8, ptr %record.90, i64 8
  call void @pruv_owned_check_v1(ptr %record.95, i64 1, i64 1)
  %record.96 = load ptr, ptr %record.95
  %record.97 = getelementptr i64, ptr %record.95, i64 1
  %record.98 = load i64, ptr %record.97
  br label %record.93.done
record.93.done:
  %record.99 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.100 = load i8, ptr %record.99
  %record.101 = zext i8 %record.100 to i64
  %record.103 = icmp eq i64 %record.101, 1
  br i1 %record.103, label %record.102.active, label %record.102.done
record.102.active:
  %record.104 = getelementptr i8, ptr %record.99, i64 1
  br label %record.102.done
record.102.done:
  %record.105 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.105, i64 1, i64 1)
  %record.106 = load ptr, ptr %record.105
  %record.107 = getelementptr i64, ptr %record.105, i64 1
  %record.108 = load i64, ptr %record.107
  %record.109 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.109, i64 24, i64 8)
  %record.110 = load ptr, ptr %record.109
  %record.111 = getelementptr i64, ptr %record.109, i64 1
  %record.112 = load i64, ptr %record.111
  %record.113 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.113, i64 24, i64 8)
  %record.114 = load ptr, ptr %record.113
  %record.115 = getelementptr i64, ptr %record.113, i64 1
  %record.116 = load i64, ptr %record.115
  %record.117 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.118 = load i64, ptr %record.117
  %record.120 = icmp eq i64 %record.118, 1
  br i1 %record.120, label %record.119.active, label %record.119.done
record.119.active:
  %record.121 = getelementptr %pruv_v_EventKind__Text, ptr %record.117, i32 0, i32 1
  %record.122 = load ptr, ptr %record.121
  %record.123 = getelementptr i64, ptr %record.121, i64 1
  %record.124 = load i64, ptr %record.123
  br label %record.119.done
record.119.done:
  %record.125 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.126 = load i64, ptr %record.125
  %record.127 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.128 = load i8, ptr %record.127
  %record.129 = zext i8 %record.128 to i64
  %record.131 = icmp eq i64 %record.129, 1
  br i1 %record.131, label %record.130.active, label %record.130.done
record.130.active:
  %record.132 = getelementptr i8, ptr %record.127, i64 8
  br label %record.130.done
record.130.done:
  %record.133 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.134 = load ptr, ptr %record.133
  %record.135 = getelementptr i64, ptr %record.133, i64 1
  %record.136 = load i64, ptr %record.135
  %record.137 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.138 = load ptr, ptr %record.137
  %record.139 = getelementptr i64, ptr %record.137, i64 1
  %record.140 = load i64, ptr %record.139
  %record.141 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.142 = load i8, ptr %record.141
  %record.143 = zext i8 %record.142 to i64
  %record.145 = icmp eq i64 %record.143, 1
  br i1 %record.145, label %record.144.active, label %record.144.done
record.144.active:
  %record.146 = getelementptr i8, ptr %record.141, i64 8
  %record.147 = getelementptr %pruv_t_Inner, ptr %record.146, i32 0, i32 0
  %record.148 = load ptr, ptr %record.147
  %record.149 = getelementptr i64, ptr %record.147, i64 1
  %record.150 = load i64, ptr %record.149
  br label %record.144.done
record.144.done:
  %record.151 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.152 = load i8, ptr %record.151
  %record.153 = zext i8 %record.152 to i64
  %record.155 = icmp eq i64 %record.153, 1
  br i1 %record.155, label %record.154.active, label %record.154.done
record.154.active:
  %record.156 = getelementptr i8, ptr %record.151, i64 8
  %record.157 = load ptr, ptr %record.156
  %record.158 = getelementptr i64, ptr %record.156, i64 1
  %record.159 = load i64, ptr %record.158
  br label %record.154.done
record.154.done:
  %record.160 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.161 = load i8, ptr %record.160
  %record.162 = zext i8 %record.161 to i64
  %record.164 = icmp eq i64 %record.162, 1
  br i1 %record.164, label %record.163.active, label %record.163.done
record.163.active:
  %record.165 = getelementptr i8, ptr %record.160, i64 1
  br label %record.163.done
record.163.done:
  %record.166 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.167 = load ptr, ptr %record.166
  %record.168 = getelementptr i64, ptr %record.166, i64 1
  %record.169 = load i64, ptr %record.168
  %record.170 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.171 = load ptr, ptr %record.170
  %record.172 = getelementptr i64, ptr %record.170, i64 1
  %record.173 = load i64, ptr %record.172
  br label %record.174.start
record.174.start:
  br label %record.174.loop
record.174.loop:
  %record.174.i = phi i64 [ 0, %record.174.start ], [ %record.174.next, %record.174.latch ]
  %record.175 = icmp eq i64 %record.174.i, %record.173
  br i1 %record.175, label %record.174.done, label %record.174.item
record.174.item:
  %record.176 = getelementptr { ptr, i64, i64 }, ptr %record.171, i64 %record.174.i
  call void @pruv_owned_check_v1(ptr %record.176, i64 1, i64 1)
  %record.177 = load ptr, ptr %record.176
  %record.178 = getelementptr i64, ptr %record.176, i64 1
  %record.179 = load i64, ptr %record.178
  %record.180 = load ptr, ptr %record.176
  %record.181 = getelementptr i64, ptr %record.176, i64 1
  %record.182 = load i64, ptr %record.181
  br label %record.174.latch
record.174.latch:
  %record.174.next = add i64 %record.174.i, 1
  br label %record.174.loop
record.174.done:
  %record.183 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.184 = load ptr, ptr %record.183
  %record.185 = getelementptr i64, ptr %record.183, i64 1
  %record.186 = load i64, ptr %record.185
  br label %record.187.start
record.187.start:
  br label %record.187.loop
record.187.loop:
  %record.187.i = phi i64 [ 0, %record.187.start ], [ %record.187.next, %record.187.latch ]
  %record.188 = icmp eq i64 %record.187.i, %record.186
  br i1 %record.188, label %record.187.done, label %record.187.item
record.187.item:
  %record.189 = getelementptr %pruv_t_Inner, ptr %record.184, i64 %record.187.i
  %record.190 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.191 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.191, i64 8, i64 8)
  %record.192 = load ptr, ptr %record.191
  %record.193 = getelementptr i64, ptr %record.191, i64 1
  %record.194 = load i64, ptr %record.193
  %record.195 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.196 = load ptr, ptr %record.195
  %record.197 = getelementptr i64, ptr %record.195, i64 1
  %record.198 = load i64, ptr %record.197
  br label %record.187.latch
record.187.latch:
  %record.187.next = add i64 %record.187.i, 1
  br label %record.187.loop
record.187.done:
  %ln.p0 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok.0
len.bad.0:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.10)
  unreachable
len.ok.0:
  %record.199 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.200 = load i64, ptr %record.199
  %record.202 = icmp eq i64 %record.200, 1
  br i1 %record.202, label %record.201.active, label %record.201.done
record.201.active:
  %record.203 = getelementptr %pruv_v_EventKind__Text, ptr %record.199, i32 0, i32 1
  %record.204 = load ptr, ptr %record.203
  %record.205 = getelementptr i64, ptr %record.203, i64 1
  %record.206 = load i64, ptr %record.205
  br label %record.201.done
record.201.done:
  %record.207 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.208 = load i64, ptr %record.207
  %record.209 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.210 = load i8, ptr %record.209
  %record.211 = zext i8 %record.210 to i64
  %record.213 = icmp eq i64 %record.211, 1
  br i1 %record.213, label %record.212.active, label %record.212.done
record.212.active:
  %record.214 = getelementptr i8, ptr %record.209, i64 8
  br label %record.212.done
record.212.done:
  %record.215 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.216 = load ptr, ptr %record.215
  %record.217 = getelementptr i64, ptr %record.215, i64 1
  %record.218 = load i64, ptr %record.217
  %record.219 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.220 = load ptr, ptr %record.219
  %record.221 = getelementptr i64, ptr %record.219, i64 1
  %record.222 = load i64, ptr %record.221
  %record.223 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.224 = load i8, ptr %record.223
  %record.225 = zext i8 %record.224 to i64
  %record.227 = icmp eq i64 %record.225, 1
  br i1 %record.227, label %record.226.active, label %record.226.done
record.226.active:
  %record.228 = getelementptr i8, ptr %record.223, i64 8
  %record.229 = getelementptr %pruv_t_Inner, ptr %record.228, i32 0, i32 0
  %record.230 = load ptr, ptr %record.229
  %record.231 = getelementptr i64, ptr %record.229, i64 1
  %record.232 = load i64, ptr %record.231
  br label %record.226.done
record.226.done:
  %record.233 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.234 = load i8, ptr %record.233
  %record.235 = zext i8 %record.234 to i64
  %record.237 = icmp eq i64 %record.235, 1
  br i1 %record.237, label %record.236.active, label %record.236.done
record.236.active:
  %record.238 = getelementptr i8, ptr %record.233, i64 8
  %record.239 = load ptr, ptr %record.238
  %record.240 = getelementptr i64, ptr %record.238, i64 1
  %record.241 = load i64, ptr %record.240
  br label %record.236.done
record.236.done:
  %record.242 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.243 = load i8, ptr %record.242
  %record.244 = zext i8 %record.243 to i64
  %record.246 = icmp eq i64 %record.244, 1
  br i1 %record.246, label %record.245.active, label %record.245.done
record.245.active:
  %record.247 = getelementptr i8, ptr %record.242, i64 1
  call void @pruv_check_bool(ptr %record.247, i64 1)
  br label %record.245.done
record.245.done:
  %record.248 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.249 = load ptr, ptr %record.248
  %record.250 = getelementptr i64, ptr %record.248, i64 1
  %record.251 = load i64, ptr %record.250
  call void @pruv_check_bool(ptr %record.249, i64 %record.251)
  %record.252 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.253 = load ptr, ptr %record.252
  %record.254 = getelementptr i64, ptr %record.252, i64 1
  %record.255 = load i64, ptr %record.254
  br label %record.256.start
record.256.start:
  br label %record.256.loop
record.256.loop:
  %record.256.i = phi i64 [ 0, %record.256.start ], [ %record.256.next, %record.256.latch ]
  %record.257 = icmp eq i64 %record.256.i, %record.255
  br i1 %record.257, label %record.256.done, label %record.256.item
record.256.item:
  %record.258 = getelementptr { ptr, i64, i64 }, ptr %record.253, i64 %record.256.i
  %record.259 = load ptr, ptr %record.258
  %record.260 = getelementptr i64, ptr %record.258, i64 1
  %record.261 = load i64, ptr %record.260
  br label %record.256.latch
record.256.latch:
  %record.256.next = add i64 %record.256.i, 1
  br label %record.256.loop
record.256.done:
  %record.262 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.263 = load ptr, ptr %record.262
  %record.264 = getelementptr i64, ptr %record.262, i64 1
  %record.265 = load i64, ptr %record.264
  br label %record.266.start
record.266.start:
  br label %record.266.loop
record.266.loop:
  %record.266.i = phi i64 [ 0, %record.266.start ], [ %record.266.next, %record.266.latch ]
  %record.267 = icmp eq i64 %record.266.i, %record.265
  br i1 %record.267, label %record.266.done, label %record.266.item
record.266.item:
  %record.268 = getelementptr %pruv_t_Inner, ptr %record.263, i64 %record.266.i
  %record.269 = getelementptr %pruv_t_Inner, ptr %record.268, i32 0, i32 0
  %record.270 = load ptr, ptr %record.269
  %record.271 = getelementptr i64, ptr %record.269, i64 1
  %record.272 = load i64, ptr %record.271
  br label %record.266.latch
record.266.latch:
  %record.266.next = add i64 %record.266.i, 1
  br label %record.266.loop
record.266.done:
  %record.273 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.274 = load i64, ptr %record.273
  %record.276 = icmp eq i64 %record.274, 1
  br i1 %record.276, label %record.275.active, label %record.275.done
record.275.active:
  %record.277 = getelementptr %pruv_v_EventKind__Text, ptr %record.273, i32 0, i32 1
  %record.278 = load ptr, ptr %record.277
  %record.279 = getelementptr i64, ptr %record.277, i64 1
  %record.280 = load i64, ptr %record.279
  call void @pruv_check_utf8(ptr %record.278, i64 %record.280)
  br label %record.275.done
record.275.done:
  %record.281 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.282 = load i64, ptr %record.281
  %record.283 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.284 = load i8, ptr %record.283
  %record.285 = zext i8 %record.284 to i64
  %record.287 = icmp eq i64 %record.285, 1
  br i1 %record.287, label %record.286.active, label %record.286.done
record.286.active:
  %record.288 = getelementptr i8, ptr %record.283, i64 8
  br label %record.286.done
record.286.done:
  %record.289 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.290 = load ptr, ptr %record.289
  %record.291 = getelementptr i64, ptr %record.289, i64 1
  %record.292 = load i64, ptr %record.291
  call void @pruv_check_utf8(ptr %record.290, i64 %record.292)
  %record.293 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.294 = load ptr, ptr %record.293
  %record.295 = getelementptr i64, ptr %record.293, i64 1
  %record.296 = load i64, ptr %record.295
  %record.297 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.298 = load i8, ptr %record.297
  %record.299 = zext i8 %record.298 to i64
  %record.301 = icmp eq i64 %record.299, 1
  br i1 %record.301, label %record.300.active, label %record.300.done
record.300.active:
  %record.302 = getelementptr i8, ptr %record.297, i64 8
  %record.303 = getelementptr %pruv_t_Inner, ptr %record.302, i32 0, i32 0
  %record.304 = load ptr, ptr %record.303
  %record.305 = getelementptr i64, ptr %record.303, i64 1
  %record.306 = load i64, ptr %record.305
  br label %record.300.done
record.300.done:
  %record.307 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.308 = load i8, ptr %record.307
  %record.309 = zext i8 %record.308 to i64
  %record.311 = icmp eq i64 %record.309, 1
  br i1 %record.311, label %record.310.active, label %record.310.done
record.310.active:
  %record.312 = getelementptr i8, ptr %record.307, i64 8
  %record.313 = load ptr, ptr %record.312
  %record.314 = getelementptr i64, ptr %record.312, i64 1
  %record.315 = load i64, ptr %record.314
  call void @pruv_check_utf8(ptr %record.313, i64 %record.315)
  br label %record.310.done
record.310.done:
  %record.316 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.317 = load i8, ptr %record.316
  %record.318 = zext i8 %record.317 to i64
  %record.320 = icmp eq i64 %record.318, 1
  br i1 %record.320, label %record.319.active, label %record.319.done
record.319.active:
  %record.321 = getelementptr i8, ptr %record.316, i64 1
  br label %record.319.done
record.319.done:
  %record.322 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.323 = load ptr, ptr %record.322
  %record.324 = getelementptr i64, ptr %record.322, i64 1
  %record.325 = load i64, ptr %record.324
  %record.326 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.327 = load ptr, ptr %record.326
  %record.328 = getelementptr i64, ptr %record.326, i64 1
  %record.329 = load i64, ptr %record.328
  br label %record.330.start
record.330.start:
  br label %record.330.loop
record.330.loop:
  %record.330.i = phi i64 [ 0, %record.330.start ], [ %record.330.next, %record.330.latch ]
  %record.331 = icmp eq i64 %record.330.i, %record.329
  br i1 %record.331, label %record.330.done, label %record.330.item
record.330.item:
  %record.332 = getelementptr { ptr, i64, i64 }, ptr %record.327, i64 %record.330.i
  %record.333 = load ptr, ptr %record.332
  %record.334 = getelementptr i64, ptr %record.332, i64 1
  %record.335 = load i64, ptr %record.334
  call void @pruv_check_utf8(ptr %record.333, i64 %record.335)
  br label %record.330.latch
record.330.latch:
  %record.330.next = add i64 %record.330.i, 1
  br label %record.330.loop
record.330.done:
  %record.336 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.337 = load ptr, ptr %record.336
  %record.338 = getelementptr i64, ptr %record.336, i64 1
  %record.339 = load i64, ptr %record.338
  br label %record.340.start
record.340.start:
  br label %record.340.loop
record.340.loop:
  %record.340.i = phi i64 [ 0, %record.340.start ], [ %record.340.next, %record.340.latch ]
  %record.341 = icmp eq i64 %record.340.i, %record.339
  br i1 %record.341, label %record.340.done, label %record.340.item
record.340.item:
  %record.342 = getelementptr %pruv_t_Inner, ptr %record.337, i64 %record.340.i
  %record.343 = getelementptr %pruv_t_Inner, ptr %record.342, i32 0, i32 0
  %record.344 = load ptr, ptr %record.343
  %record.345 = getelementptr i64, ptr %record.343, i64 1
  %record.346 = load i64, ptr %record.345
  br label %record.340.latch
record.340.latch:
  %record.340.next = add i64 %record.340.i, 1
  br label %record.340.loop
record.340.done:
  %ov.0 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %a.e, i64 248, i64 1)
  br i1 %ov.0, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.8, ptr @.str.9)
  unreachable
ovl.ok:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  call void @pruv_region_push_v1(ptr %regions, ptr %a.b.a, i64 %a.b.n, i64 1, i64 1)
  %record.347 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.348 = load i64, ptr %record.347
  %record.350 = icmp eq i64 %record.348, 1
  br i1 %record.350, label %record.349.active, label %record.349.done
record.349.active:
  %record.351 = getelementptr %pruv_v_EventKind__Text, ptr %record.347, i32 0, i32 1
  %record.352 = load ptr, ptr %record.351
  %record.353 = getelementptr i64, ptr %record.351, i64 1
  %record.354 = load i64, ptr %record.353
  %record.355 = getelementptr i64, ptr %record.351, i64 2
  %record.356 = load i64, ptr %record.355
  call void @pruv_region_push_v1(ptr %regions, ptr %record.352, i64 %record.356, i64 1, i64 0)
  br label %record.349.done
record.349.done:
  %record.357 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.358 = load i64, ptr %record.357
  %record.359 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.360 = load i8, ptr %record.359
  %record.361 = zext i8 %record.360 to i64
  %record.363 = icmp eq i64 %record.361, 1
  br i1 %record.363, label %record.362.active, label %record.362.done
record.362.active:
  %record.364 = getelementptr i8, ptr %record.359, i64 8
  br label %record.362.done
record.362.done:
  %record.365 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.366 = load ptr, ptr %record.365
  %record.367 = getelementptr i64, ptr %record.365, i64 1
  %record.368 = load i64, ptr %record.367
  %record.369 = getelementptr i64, ptr %record.365, i64 2
  %record.370 = load i64, ptr %record.369
  call void @pruv_region_push_v1(ptr %regions, ptr %record.366, i64 %record.370, i64 1, i64 0)
  %record.371 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.372 = load ptr, ptr %record.371
  %record.373 = getelementptr i64, ptr %record.371, i64 1
  %record.374 = load i64, ptr %record.373
  %record.375 = getelementptr i64, ptr %record.371, i64 2
  %record.376 = load i64, ptr %record.375
  call void @pruv_region_push_v1(ptr %regions, ptr %record.372, i64 %record.376, i64 8, i64 0)
  %record.377 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.378 = load i8, ptr %record.377
  %record.379 = zext i8 %record.378 to i64
  %record.381 = icmp eq i64 %record.379, 1
  br i1 %record.381, label %record.380.active, label %record.380.done
record.380.active:
  %record.382 = getelementptr i8, ptr %record.377, i64 8
  %record.383 = getelementptr %pruv_t_Inner, ptr %record.382, i32 0, i32 0
  %record.384 = load ptr, ptr %record.383
  %record.385 = getelementptr i64, ptr %record.383, i64 1
  %record.386 = load i64, ptr %record.385
  %record.387 = getelementptr i64, ptr %record.383, i64 2
  %record.388 = load i64, ptr %record.387
  call void @pruv_region_push_v1(ptr %regions, ptr %record.384, i64 %record.388, i64 8, i64 0)
  br label %record.380.done
record.380.done:
  %record.389 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.390 = load i8, ptr %record.389
  %record.391 = zext i8 %record.390 to i64
  %record.393 = icmp eq i64 %record.391, 1
  br i1 %record.393, label %record.392.active, label %record.392.done
record.392.active:
  %record.394 = getelementptr i8, ptr %record.389, i64 8
  %record.395 = load ptr, ptr %record.394
  %record.396 = getelementptr i64, ptr %record.394, i64 1
  %record.397 = load i64, ptr %record.396
  %record.398 = getelementptr i64, ptr %record.394, i64 2
  %record.399 = load i64, ptr %record.398
  call void @pruv_region_push_v1(ptr %regions, ptr %record.395, i64 %record.399, i64 1, i64 0)
  br label %record.392.done
record.392.done:
  %record.400 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.401 = load i8, ptr %record.400
  %record.402 = zext i8 %record.401 to i64
  %record.404 = icmp eq i64 %record.402, 1
  br i1 %record.404, label %record.403.active, label %record.403.done
record.403.active:
  %record.405 = getelementptr i8, ptr %record.400, i64 1
  br label %record.403.done
record.403.done:
  %record.406 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.407 = load ptr, ptr %record.406
  %record.408 = getelementptr i64, ptr %record.406, i64 1
  %record.409 = load i64, ptr %record.408
  %record.410 = getelementptr i64, ptr %record.406, i64 2
  %record.411 = load i64, ptr %record.410
  call void @pruv_region_push_v1(ptr %regions, ptr %record.407, i64 %record.411, i64 1, i64 0)
  %record.412 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.413 = load ptr, ptr %record.412
  %record.414 = getelementptr i64, ptr %record.412, i64 1
  %record.415 = load i64, ptr %record.414
  %record.416 = getelementptr i64, ptr %record.412, i64 2
  %record.417 = load i64, ptr %record.416
  call void @pruv_region_push_v1(ptr %regions, ptr %record.413, i64 %record.417, i64 24, i64 0)
  br label %record.418.start
record.418.start:
  br label %record.418.loop
record.418.loop:
  %record.418.i = phi i64 [ 0, %record.418.start ], [ %record.418.next, %record.418.latch ]
  %record.419 = icmp eq i64 %record.418.i, %record.415
  br i1 %record.419, label %record.418.done, label %record.418.item
record.418.item:
  %record.420 = getelementptr { ptr, i64, i64 }, ptr %record.413, i64 %record.418.i
  %record.421 = load ptr, ptr %record.420
  %record.422 = getelementptr i64, ptr %record.420, i64 1
  %record.423 = load i64, ptr %record.422
  %record.424 = getelementptr i64, ptr %record.420, i64 2
  %record.425 = load i64, ptr %record.424
  call void @pruv_region_push_v1(ptr %regions, ptr %record.421, i64 %record.425, i64 1, i64 0)
  br label %record.418.latch
record.418.latch:
  %record.418.next = add i64 %record.418.i, 1
  br label %record.418.loop
record.418.done:
  %record.426 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.427 = load ptr, ptr %record.426
  %record.428 = getelementptr i64, ptr %record.426, i64 1
  %record.429 = load i64, ptr %record.428
  %record.430 = getelementptr i64, ptr %record.426, i64 2
  %record.431 = load i64, ptr %record.430
  call void @pruv_region_push_v1(ptr %regions, ptr %record.427, i64 %record.431, i64 24, i64 0)
  br label %record.432.start
record.432.start:
  br label %record.432.loop
record.432.loop:
  %record.432.i = phi i64 [ 0, %record.432.start ], [ %record.432.next, %record.432.latch ]
  %record.433 = icmp eq i64 %record.432.i, %record.429
  br i1 %record.433, label %record.432.done, label %record.432.item
record.432.item:
  %record.434 = getelementptr %pruv_t_Inner, ptr %record.427, i64 %record.432.i
  %record.435 = getelementptr %pruv_t_Inner, ptr %record.434, i32 0, i32 0
  %record.436 = load ptr, ptr %record.435
  %record.437 = getelementptr i64, ptr %record.435, i64 1
  %record.438 = load i64, ptr %record.437
  %record.439 = getelementptr i64, ptr %record.435, i64 2
  %record.440 = load i64, ptr %record.439
  call void @pruv_region_push_v1(ptr %regions, ptr %record.436, i64 %record.440, i64 8, i64 0)
  br label %record.432.latch
record.432.latch:
  %record.432.next = add i64 %record.432.i, 1
  br label %record.432.loop
record.432.done:
  %record.441 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.442 = icmp eq i32 %record.441, 0
  br i1 %record.442, label %record.443.ok, label %record.443.bad
record.443.bad:
  call void @pruv_panic_requires(ptr @.str.7, ptr @.str.2)
  unreachable
record.443.ok:
  %r = call i64 @overlap__pruv_body(ptr %a.b.a, i64 %a.b.n, ptr %a.e)
  ret i64 %r
}

define i64 @pruv_abi_overlap__typed(ptr %a.b.a, i64 %a.b.n, ptr %a.e) alwaysinline {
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
  %record.15 = load i64, ptr %record.14
  %record.16 = icmp ult i64 %record.15, 2
  br i1 %record.16, label %record.17.ok, label %record.17.bad
record.17.bad:
  call void @pruv_panic_repr(i64 %record.15, ptr @.str.0)
  unreachable
record.17.ok:
  %record.18 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.19 = load i8, ptr %record.18
  %record.20 = zext i8 %record.19 to i64
  %record.21 = icmp ult i64 %record.20, 2
  br i1 %record.21, label %record.22.ok, label %record.22.bad
record.22.bad:
  call void @pruv_panic_repr(i64 %record.20, ptr @.str.0)
  unreachable
record.22.ok:
  %record.24 = icmp eq i64 %record.20, 1
  br i1 %record.24, label %record.23.active, label %record.23.done
record.23.active:
  %record.25 = getelementptr i8, ptr %record.18, i64 8
  br label %record.23.done
record.23.done:
  %record.26 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.27 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.28 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.29 = load i8, ptr %record.28
  %record.30 = zext i8 %record.29 to i64
  %record.31 = icmp ult i64 %record.30, 2
  br i1 %record.31, label %record.32.ok, label %record.32.bad
record.32.bad:
  call void @pruv_panic_repr(i64 %record.30, ptr @.str.0)
  unreachable
record.32.ok:
  %record.34 = icmp eq i64 %record.30, 1
  br i1 %record.34, label %record.33.active, label %record.33.done
record.33.active:
  %record.35 = getelementptr i8, ptr %record.28, i64 8
  %record.36 = getelementptr %pruv_t_Inner, ptr %record.35, i32 0, i32 0
  br label %record.33.done
record.33.done:
  %record.37 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.38 = load i8, ptr %record.37
  %record.39 = zext i8 %record.38 to i64
  %record.40 = icmp ult i64 %record.39, 2
  br i1 %record.40, label %record.41.ok, label %record.41.bad
record.41.bad:
  call void @pruv_panic_repr(i64 %record.39, ptr @.str.0)
  unreachable
record.41.ok:
  %record.43 = icmp eq i64 %record.39, 1
  br i1 %record.43, label %record.42.active, label %record.42.done
record.42.active:
  %record.44 = getelementptr i8, ptr %record.37, i64 8
  br label %record.42.done
record.42.done:
  %record.45 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.46 = load i8, ptr %record.45
  %record.47 = zext i8 %record.46 to i64
  %record.48 = icmp ult i64 %record.47, 2
  br i1 %record.48, label %record.49.ok, label %record.49.bad
record.49.bad:
  call void @pruv_panic_repr(i64 %record.47, ptr @.str.0)
  unreachable
record.49.ok:
  %record.51 = icmp eq i64 %record.47, 1
  br i1 %record.51, label %record.50.active, label %record.50.done
record.50.active:
  %record.52 = getelementptr i8, ptr %record.45, i64 1
  br label %record.50.done
record.50.done:
  %record.53 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.54 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.55 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.56 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.57 = load i64, ptr %record.56
  %record.59 = icmp eq i64 %record.57, 1
  br i1 %record.59, label %record.58.active, label %record.58.done
record.58.active:
  %record.60 = getelementptr %pruv_v_EventKind__Text, ptr %record.56, i32 0, i32 1
  call void @pruv_owned_check_v1(ptr %record.60, i64 1, i64 1)
  %record.61 = load ptr, ptr %record.60
  %record.62 = getelementptr i64, ptr %record.60, i64 1
  %record.63 = load i64, ptr %record.62
  br label %record.58.done
record.58.done:
  %record.64 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.65 = load i64, ptr %record.64
  %record.66 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.67 = load i8, ptr %record.66
  %record.68 = zext i8 %record.67 to i64
  %record.70 = icmp eq i64 %record.68, 1
  br i1 %record.70, label %record.69.active, label %record.69.done
record.69.active:
  %record.71 = getelementptr i8, ptr %record.66, i64 8
  br label %record.69.done
record.69.done:
  %record.72 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  call void @pruv_owned_check_v1(ptr %record.72, i64 1, i64 1)
  %record.73 = load ptr, ptr %record.72
  %record.74 = getelementptr i64, ptr %record.72, i64 1
  %record.75 = load i64, ptr %record.74
  %record.76 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  call void @pruv_owned_check_v1(ptr %record.76, i64 8, i64 8)
  %record.77 = load ptr, ptr %record.76
  %record.78 = getelementptr i64, ptr %record.76, i64 1
  %record.79 = load i64, ptr %record.78
  %record.80 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.81 = load i8, ptr %record.80
  %record.82 = zext i8 %record.81 to i64
  %record.84 = icmp eq i64 %record.82, 1
  br i1 %record.84, label %record.83.active, label %record.83.done
record.83.active:
  %record.85 = getelementptr i8, ptr %record.80, i64 8
  %record.86 = getelementptr %pruv_t_Inner, ptr %record.85, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.86, i64 8, i64 8)
  %record.87 = load ptr, ptr %record.86
  %record.88 = getelementptr i64, ptr %record.86, i64 1
  %record.89 = load i64, ptr %record.88
  br label %record.83.done
record.83.done:
  %record.90 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.91 = load i8, ptr %record.90
  %record.92 = zext i8 %record.91 to i64
  %record.94 = icmp eq i64 %record.92, 1
  br i1 %record.94, label %record.93.active, label %record.93.done
record.93.active:
  %record.95 = getelementptr i8, ptr %record.90, i64 8
  call void @pruv_owned_check_v1(ptr %record.95, i64 1, i64 1)
  %record.96 = load ptr, ptr %record.95
  %record.97 = getelementptr i64, ptr %record.95, i64 1
  %record.98 = load i64, ptr %record.97
  br label %record.93.done
record.93.done:
  %record.99 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.100 = load i8, ptr %record.99
  %record.101 = zext i8 %record.100 to i64
  %record.103 = icmp eq i64 %record.101, 1
  br i1 %record.103, label %record.102.active, label %record.102.done
record.102.active:
  %record.104 = getelementptr i8, ptr %record.99, i64 1
  br label %record.102.done
record.102.done:
  %record.105 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  call void @pruv_owned_check_v1(ptr %record.105, i64 1, i64 1)
  %record.106 = load ptr, ptr %record.105
  %record.107 = getelementptr i64, ptr %record.105, i64 1
  %record.108 = load i64, ptr %record.107
  %record.109 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  call void @pruv_owned_check_v1(ptr %record.109, i64 24, i64 8)
  %record.110 = load ptr, ptr %record.109
  %record.111 = getelementptr i64, ptr %record.109, i64 1
  %record.112 = load i64, ptr %record.111
  %record.113 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  call void @pruv_owned_check_v1(ptr %record.113, i64 24, i64 8)
  %record.114 = load ptr, ptr %record.113
  %record.115 = getelementptr i64, ptr %record.113, i64 1
  %record.116 = load i64, ptr %record.115
  %record.117 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.118 = load i64, ptr %record.117
  %record.120 = icmp eq i64 %record.118, 1
  br i1 %record.120, label %record.119.active, label %record.119.done
record.119.active:
  %record.121 = getelementptr %pruv_v_EventKind__Text, ptr %record.117, i32 0, i32 1
  %record.122 = load ptr, ptr %record.121
  %record.123 = getelementptr i64, ptr %record.121, i64 1
  %record.124 = load i64, ptr %record.123
  br label %record.119.done
record.119.done:
  %record.125 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.126 = load i64, ptr %record.125
  %record.127 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.128 = load i8, ptr %record.127
  %record.129 = zext i8 %record.128 to i64
  %record.131 = icmp eq i64 %record.129, 1
  br i1 %record.131, label %record.130.active, label %record.130.done
record.130.active:
  %record.132 = getelementptr i8, ptr %record.127, i64 8
  br label %record.130.done
record.130.done:
  %record.133 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.134 = load ptr, ptr %record.133
  %record.135 = getelementptr i64, ptr %record.133, i64 1
  %record.136 = load i64, ptr %record.135
  %record.137 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.138 = load ptr, ptr %record.137
  %record.139 = getelementptr i64, ptr %record.137, i64 1
  %record.140 = load i64, ptr %record.139
  %record.141 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.142 = load i8, ptr %record.141
  %record.143 = zext i8 %record.142 to i64
  %record.145 = icmp eq i64 %record.143, 1
  br i1 %record.145, label %record.144.active, label %record.144.done
record.144.active:
  %record.146 = getelementptr i8, ptr %record.141, i64 8
  %record.147 = getelementptr %pruv_t_Inner, ptr %record.146, i32 0, i32 0
  %record.148 = load ptr, ptr %record.147
  %record.149 = getelementptr i64, ptr %record.147, i64 1
  %record.150 = load i64, ptr %record.149
  br label %record.144.done
record.144.done:
  %record.151 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.152 = load i8, ptr %record.151
  %record.153 = zext i8 %record.152 to i64
  %record.155 = icmp eq i64 %record.153, 1
  br i1 %record.155, label %record.154.active, label %record.154.done
record.154.active:
  %record.156 = getelementptr i8, ptr %record.151, i64 8
  %record.157 = load ptr, ptr %record.156
  %record.158 = getelementptr i64, ptr %record.156, i64 1
  %record.159 = load i64, ptr %record.158
  br label %record.154.done
record.154.done:
  %record.160 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.161 = load i8, ptr %record.160
  %record.162 = zext i8 %record.161 to i64
  %record.164 = icmp eq i64 %record.162, 1
  br i1 %record.164, label %record.163.active, label %record.163.done
record.163.active:
  %record.165 = getelementptr i8, ptr %record.160, i64 1
  br label %record.163.done
record.163.done:
  %record.166 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.167 = load ptr, ptr %record.166
  %record.168 = getelementptr i64, ptr %record.166, i64 1
  %record.169 = load i64, ptr %record.168
  %record.170 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.171 = load ptr, ptr %record.170
  %record.172 = getelementptr i64, ptr %record.170, i64 1
  %record.173 = load i64, ptr %record.172
  br label %record.174.start
record.174.start:
  br label %record.174.loop
record.174.loop:
  %record.174.i = phi i64 [ 0, %record.174.start ], [ %record.174.next, %record.174.latch ]
  %record.175 = icmp eq i64 %record.174.i, %record.173
  br i1 %record.175, label %record.174.done, label %record.174.item
record.174.item:
  %record.176 = getelementptr { ptr, i64, i64 }, ptr %record.171, i64 %record.174.i
  call void @pruv_owned_check_v1(ptr %record.176, i64 1, i64 1)
  %record.177 = load ptr, ptr %record.176
  %record.178 = getelementptr i64, ptr %record.176, i64 1
  %record.179 = load i64, ptr %record.178
  %record.180 = load ptr, ptr %record.176
  %record.181 = getelementptr i64, ptr %record.176, i64 1
  %record.182 = load i64, ptr %record.181
  br label %record.174.latch
record.174.latch:
  %record.174.next = add i64 %record.174.i, 1
  br label %record.174.loop
record.174.done:
  %record.183 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.184 = load ptr, ptr %record.183
  %record.185 = getelementptr i64, ptr %record.183, i64 1
  %record.186 = load i64, ptr %record.185
  br label %record.187.start
record.187.start:
  br label %record.187.loop
record.187.loop:
  %record.187.i = phi i64 [ 0, %record.187.start ], [ %record.187.next, %record.187.latch ]
  %record.188 = icmp eq i64 %record.187.i, %record.186
  br i1 %record.188, label %record.187.done, label %record.187.item
record.187.item:
  %record.189 = getelementptr %pruv_t_Inner, ptr %record.184, i64 %record.187.i
  %record.190 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.191 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %record.191, i64 8, i64 8)
  %record.192 = load ptr, ptr %record.191
  %record.193 = getelementptr i64, ptr %record.191, i64 1
  %record.194 = load i64, ptr %record.193
  %record.195 = getelementptr %pruv_t_Inner, ptr %record.189, i32 0, i32 0
  %record.196 = load ptr, ptr %record.195
  %record.197 = getelementptr i64, ptr %record.195, i64 1
  %record.198 = load i64, ptr %record.197
  br label %record.187.latch
record.187.latch:
  %record.187.next = add i64 %record.187.i, 1
  br label %record.187.loop
record.187.done:
  %ln.p0 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok.0
len.bad.0:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.10)
  unreachable
len.ok.0:
  %record.199 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.200 = load i64, ptr %record.199
  %record.202 = icmp eq i64 %record.200, 1
  br i1 %record.202, label %record.201.active, label %record.201.done
record.201.active:
  %record.203 = getelementptr %pruv_v_EventKind__Text, ptr %record.199, i32 0, i32 1
  %record.204 = load ptr, ptr %record.203
  %record.205 = getelementptr i64, ptr %record.203, i64 1
  %record.206 = load i64, ptr %record.205
  br label %record.201.done
record.201.done:
  %record.207 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.208 = load i64, ptr %record.207
  %record.209 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.210 = load i8, ptr %record.209
  %record.211 = zext i8 %record.210 to i64
  %record.213 = icmp eq i64 %record.211, 1
  br i1 %record.213, label %record.212.active, label %record.212.done
record.212.active:
  %record.214 = getelementptr i8, ptr %record.209, i64 8
  br label %record.212.done
record.212.done:
  %record.215 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.216 = load ptr, ptr %record.215
  %record.217 = getelementptr i64, ptr %record.215, i64 1
  %record.218 = load i64, ptr %record.217
  %record.219 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.220 = load ptr, ptr %record.219
  %record.221 = getelementptr i64, ptr %record.219, i64 1
  %record.222 = load i64, ptr %record.221
  %record.223 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.224 = load i8, ptr %record.223
  %record.225 = zext i8 %record.224 to i64
  %record.227 = icmp eq i64 %record.225, 1
  br i1 %record.227, label %record.226.active, label %record.226.done
record.226.active:
  %record.228 = getelementptr i8, ptr %record.223, i64 8
  %record.229 = getelementptr %pruv_t_Inner, ptr %record.228, i32 0, i32 0
  %record.230 = load ptr, ptr %record.229
  %record.231 = getelementptr i64, ptr %record.229, i64 1
  %record.232 = load i64, ptr %record.231
  br label %record.226.done
record.226.done:
  %record.233 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.234 = load i8, ptr %record.233
  %record.235 = zext i8 %record.234 to i64
  %record.237 = icmp eq i64 %record.235, 1
  br i1 %record.237, label %record.236.active, label %record.236.done
record.236.active:
  %record.238 = getelementptr i8, ptr %record.233, i64 8
  %record.239 = load ptr, ptr %record.238
  %record.240 = getelementptr i64, ptr %record.238, i64 1
  %record.241 = load i64, ptr %record.240
  br label %record.236.done
record.236.done:
  %record.242 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.243 = load i8, ptr %record.242
  %record.244 = zext i8 %record.243 to i64
  %record.246 = icmp eq i64 %record.244, 1
  br i1 %record.246, label %record.245.active, label %record.245.done
record.245.active:
  %record.247 = getelementptr i8, ptr %record.242, i64 1
  call void @pruv_check_bool(ptr %record.247, i64 1)
  br label %record.245.done
record.245.done:
  %record.248 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.249 = load ptr, ptr %record.248
  %record.250 = getelementptr i64, ptr %record.248, i64 1
  %record.251 = load i64, ptr %record.250
  call void @pruv_check_bool(ptr %record.249, i64 %record.251)
  %record.252 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.253 = load ptr, ptr %record.252
  %record.254 = getelementptr i64, ptr %record.252, i64 1
  %record.255 = load i64, ptr %record.254
  br label %record.256.start
record.256.start:
  br label %record.256.loop
record.256.loop:
  %record.256.i = phi i64 [ 0, %record.256.start ], [ %record.256.next, %record.256.latch ]
  %record.257 = icmp eq i64 %record.256.i, %record.255
  br i1 %record.257, label %record.256.done, label %record.256.item
record.256.item:
  %record.258 = getelementptr { ptr, i64, i64 }, ptr %record.253, i64 %record.256.i
  %record.259 = load ptr, ptr %record.258
  %record.260 = getelementptr i64, ptr %record.258, i64 1
  %record.261 = load i64, ptr %record.260
  br label %record.256.latch
record.256.latch:
  %record.256.next = add i64 %record.256.i, 1
  br label %record.256.loop
record.256.done:
  %record.262 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.263 = load ptr, ptr %record.262
  %record.264 = getelementptr i64, ptr %record.262, i64 1
  %record.265 = load i64, ptr %record.264
  br label %record.266.start
record.266.start:
  br label %record.266.loop
record.266.loop:
  %record.266.i = phi i64 [ 0, %record.266.start ], [ %record.266.next, %record.266.latch ]
  %record.267 = icmp eq i64 %record.266.i, %record.265
  br i1 %record.267, label %record.266.done, label %record.266.item
record.266.item:
  %record.268 = getelementptr %pruv_t_Inner, ptr %record.263, i64 %record.266.i
  %record.269 = getelementptr %pruv_t_Inner, ptr %record.268, i32 0, i32 0
  %record.270 = load ptr, ptr %record.269
  %record.271 = getelementptr i64, ptr %record.269, i64 1
  %record.272 = load i64, ptr %record.271
  br label %record.266.latch
record.266.latch:
  %record.266.next = add i64 %record.266.i, 1
  br label %record.266.loop
record.266.done:
  %record.273 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.274 = load i64, ptr %record.273
  %record.276 = icmp eq i64 %record.274, 1
  br i1 %record.276, label %record.275.active, label %record.275.done
record.275.active:
  %record.277 = getelementptr %pruv_v_EventKind__Text, ptr %record.273, i32 0, i32 1
  %record.278 = load ptr, ptr %record.277
  %record.279 = getelementptr i64, ptr %record.277, i64 1
  %record.280 = load i64, ptr %record.279
  call void @pruv_check_utf8(ptr %record.278, i64 %record.280)
  br label %record.275.done
record.275.done:
  %record.281 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.282 = load i64, ptr %record.281
  %record.283 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.284 = load i8, ptr %record.283
  %record.285 = zext i8 %record.284 to i64
  %record.287 = icmp eq i64 %record.285, 1
  br i1 %record.287, label %record.286.active, label %record.286.done
record.286.active:
  %record.288 = getelementptr i8, ptr %record.283, i64 8
  br label %record.286.done
record.286.done:
  %record.289 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.290 = load ptr, ptr %record.289
  %record.291 = getelementptr i64, ptr %record.289, i64 1
  %record.292 = load i64, ptr %record.291
  call void @pruv_check_utf8(ptr %record.290, i64 %record.292)
  %record.293 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.294 = load ptr, ptr %record.293
  %record.295 = getelementptr i64, ptr %record.293, i64 1
  %record.296 = load i64, ptr %record.295
  %record.297 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.298 = load i8, ptr %record.297
  %record.299 = zext i8 %record.298 to i64
  %record.301 = icmp eq i64 %record.299, 1
  br i1 %record.301, label %record.300.active, label %record.300.done
record.300.active:
  %record.302 = getelementptr i8, ptr %record.297, i64 8
  %record.303 = getelementptr %pruv_t_Inner, ptr %record.302, i32 0, i32 0
  %record.304 = load ptr, ptr %record.303
  %record.305 = getelementptr i64, ptr %record.303, i64 1
  %record.306 = load i64, ptr %record.305
  br label %record.300.done
record.300.done:
  %record.307 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.308 = load i8, ptr %record.307
  %record.309 = zext i8 %record.308 to i64
  %record.311 = icmp eq i64 %record.309, 1
  br i1 %record.311, label %record.310.active, label %record.310.done
record.310.active:
  %record.312 = getelementptr i8, ptr %record.307, i64 8
  %record.313 = load ptr, ptr %record.312
  %record.314 = getelementptr i64, ptr %record.312, i64 1
  %record.315 = load i64, ptr %record.314
  call void @pruv_check_utf8(ptr %record.313, i64 %record.315)
  br label %record.310.done
record.310.done:
  %record.316 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.317 = load i8, ptr %record.316
  %record.318 = zext i8 %record.317 to i64
  %record.320 = icmp eq i64 %record.318, 1
  br i1 %record.320, label %record.319.active, label %record.319.done
record.319.active:
  %record.321 = getelementptr i8, ptr %record.316, i64 1
  br label %record.319.done
record.319.done:
  %record.322 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.323 = load ptr, ptr %record.322
  %record.324 = getelementptr i64, ptr %record.322, i64 1
  %record.325 = load i64, ptr %record.324
  %record.326 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.327 = load ptr, ptr %record.326
  %record.328 = getelementptr i64, ptr %record.326, i64 1
  %record.329 = load i64, ptr %record.328
  br label %record.330.start
record.330.start:
  br label %record.330.loop
record.330.loop:
  %record.330.i = phi i64 [ 0, %record.330.start ], [ %record.330.next, %record.330.latch ]
  %record.331 = icmp eq i64 %record.330.i, %record.329
  br i1 %record.331, label %record.330.done, label %record.330.item
record.330.item:
  %record.332 = getelementptr { ptr, i64, i64 }, ptr %record.327, i64 %record.330.i
  %record.333 = load ptr, ptr %record.332
  %record.334 = getelementptr i64, ptr %record.332, i64 1
  %record.335 = load i64, ptr %record.334
  call void @pruv_check_utf8(ptr %record.333, i64 %record.335)
  br label %record.330.latch
record.330.latch:
  %record.330.next = add i64 %record.330.i, 1
  br label %record.330.loop
record.330.done:
  %record.336 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.337 = load ptr, ptr %record.336
  %record.338 = getelementptr i64, ptr %record.336, i64 1
  %record.339 = load i64, ptr %record.338
  br label %record.340.start
record.340.start:
  br label %record.340.loop
record.340.loop:
  %record.340.i = phi i64 [ 0, %record.340.start ], [ %record.340.next, %record.340.latch ]
  %record.341 = icmp eq i64 %record.340.i, %record.339
  br i1 %record.341, label %record.340.done, label %record.340.item
record.340.item:
  %record.342 = getelementptr %pruv_t_Inner, ptr %record.337, i64 %record.340.i
  %record.343 = getelementptr %pruv_t_Inner, ptr %record.342, i32 0, i32 0
  %record.344 = load ptr, ptr %record.343
  %record.345 = getelementptr i64, ptr %record.343, i64 1
  %record.346 = load i64, ptr %record.345
  br label %record.340.latch
record.340.latch:
  %record.340.next = add i64 %record.340.i, 1
  br label %record.340.loop
record.340.done:
  %ov.0 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %a.e, i64 248, i64 1)
  br i1 %ov.0, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.8, ptr @.str.9)
  unreachable
ovl.ok:
  %regions = alloca [5 x i64]
  store [5 x i64] zeroinitializer, ptr %regions
  call void @pruv_region_push_v1(ptr %regions, ptr %a.b.a, i64 %a.b.n, i64 1, i64 1)
  %record.347 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 0
  %record.348 = load i64, ptr %record.347
  %record.350 = icmp eq i64 %record.348, 1
  br i1 %record.350, label %record.349.active, label %record.349.done
record.349.active:
  %record.351 = getelementptr %pruv_v_EventKind__Text, ptr %record.347, i32 0, i32 1
  %record.352 = load ptr, ptr %record.351
  %record.353 = getelementptr i64, ptr %record.351, i64 1
  %record.354 = load i64, ptr %record.353
  %record.355 = getelementptr i64, ptr %record.351, i64 2
  %record.356 = load i64, ptr %record.355
  call void @pruv_region_push_v1(ptr %regions, ptr %record.352, i64 %record.356, i64 1, i64 0)
  br label %record.349.done
record.349.done:
  %record.357 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 1
  %record.358 = load i64, ptr %record.357
  %record.359 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 2
  %record.360 = load i8, ptr %record.359
  %record.361 = zext i8 %record.360 to i64
  %record.363 = icmp eq i64 %record.361, 1
  br i1 %record.363, label %record.362.active, label %record.362.done
record.362.active:
  %record.364 = getelementptr i8, ptr %record.359, i64 8
  br label %record.362.done
record.362.done:
  %record.365 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 3
  %record.366 = load ptr, ptr %record.365
  %record.367 = getelementptr i64, ptr %record.365, i64 1
  %record.368 = load i64, ptr %record.367
  %record.369 = getelementptr i64, ptr %record.365, i64 2
  %record.370 = load i64, ptr %record.369
  call void @pruv_region_push_v1(ptr %regions, ptr %record.366, i64 %record.370, i64 1, i64 0)
  %record.371 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 4
  %record.372 = load ptr, ptr %record.371
  %record.373 = getelementptr i64, ptr %record.371, i64 1
  %record.374 = load i64, ptr %record.373
  %record.375 = getelementptr i64, ptr %record.371, i64 2
  %record.376 = load i64, ptr %record.375
  call void @pruv_region_push_v1(ptr %regions, ptr %record.372, i64 %record.376, i64 8, i64 0)
  %record.377 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 5
  %record.378 = load i8, ptr %record.377
  %record.379 = zext i8 %record.378 to i64
  %record.381 = icmp eq i64 %record.379, 1
  br i1 %record.381, label %record.380.active, label %record.380.done
record.380.active:
  %record.382 = getelementptr i8, ptr %record.377, i64 8
  %record.383 = getelementptr %pruv_t_Inner, ptr %record.382, i32 0, i32 0
  %record.384 = load ptr, ptr %record.383
  %record.385 = getelementptr i64, ptr %record.383, i64 1
  %record.386 = load i64, ptr %record.385
  %record.387 = getelementptr i64, ptr %record.383, i64 2
  %record.388 = load i64, ptr %record.387
  call void @pruv_region_push_v1(ptr %regions, ptr %record.384, i64 %record.388, i64 8, i64 0)
  br label %record.380.done
record.380.done:
  %record.389 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 6
  %record.390 = load i8, ptr %record.389
  %record.391 = zext i8 %record.390 to i64
  %record.393 = icmp eq i64 %record.391, 1
  br i1 %record.393, label %record.392.active, label %record.392.done
record.392.active:
  %record.394 = getelementptr i8, ptr %record.389, i64 8
  %record.395 = load ptr, ptr %record.394
  %record.396 = getelementptr i64, ptr %record.394, i64 1
  %record.397 = load i64, ptr %record.396
  %record.398 = getelementptr i64, ptr %record.394, i64 2
  %record.399 = load i64, ptr %record.398
  call void @pruv_region_push_v1(ptr %regions, ptr %record.395, i64 %record.399, i64 1, i64 0)
  br label %record.392.done
record.392.done:
  %record.400 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 7
  %record.401 = load i8, ptr %record.400
  %record.402 = zext i8 %record.401 to i64
  %record.404 = icmp eq i64 %record.402, 1
  br i1 %record.404, label %record.403.active, label %record.403.done
record.403.active:
  %record.405 = getelementptr i8, ptr %record.400, i64 1
  br label %record.403.done
record.403.done:
  %record.406 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 8
  %record.407 = load ptr, ptr %record.406
  %record.408 = getelementptr i64, ptr %record.406, i64 1
  %record.409 = load i64, ptr %record.408
  %record.410 = getelementptr i64, ptr %record.406, i64 2
  %record.411 = load i64, ptr %record.410
  call void @pruv_region_push_v1(ptr %regions, ptr %record.407, i64 %record.411, i64 1, i64 0)
  %record.412 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 9
  %record.413 = load ptr, ptr %record.412
  %record.414 = getelementptr i64, ptr %record.412, i64 1
  %record.415 = load i64, ptr %record.414
  %record.416 = getelementptr i64, ptr %record.412, i64 2
  %record.417 = load i64, ptr %record.416
  call void @pruv_region_push_v1(ptr %regions, ptr %record.413, i64 %record.417, i64 24, i64 0)
  br label %record.418.start
record.418.start:
  br label %record.418.loop
record.418.loop:
  %record.418.i = phi i64 [ 0, %record.418.start ], [ %record.418.next, %record.418.latch ]
  %record.419 = icmp eq i64 %record.418.i, %record.415
  br i1 %record.419, label %record.418.done, label %record.418.item
record.418.item:
  %record.420 = getelementptr { ptr, i64, i64 }, ptr %record.413, i64 %record.418.i
  %record.421 = load ptr, ptr %record.420
  %record.422 = getelementptr i64, ptr %record.420, i64 1
  %record.423 = load i64, ptr %record.422
  %record.424 = getelementptr i64, ptr %record.420, i64 2
  %record.425 = load i64, ptr %record.424
  call void @pruv_region_push_v1(ptr %regions, ptr %record.421, i64 %record.425, i64 1, i64 0)
  br label %record.418.latch
record.418.latch:
  %record.418.next = add i64 %record.418.i, 1
  br label %record.418.loop
record.418.done:
  %record.426 = getelementptr %pruv_t_Event, ptr %a.e, i32 0, i32 10
  %record.427 = load ptr, ptr %record.426
  %record.428 = getelementptr i64, ptr %record.426, i64 1
  %record.429 = load i64, ptr %record.428
  %record.430 = getelementptr i64, ptr %record.426, i64 2
  %record.431 = load i64, ptr %record.430
  call void @pruv_region_push_v1(ptr %regions, ptr %record.427, i64 %record.431, i64 24, i64 0)
  br label %record.432.start
record.432.start:
  br label %record.432.loop
record.432.loop:
  %record.432.i = phi i64 [ 0, %record.432.start ], [ %record.432.next, %record.432.latch ]
  %record.433 = icmp eq i64 %record.432.i, %record.429
  br i1 %record.433, label %record.432.done, label %record.432.item
record.432.item:
  %record.434 = getelementptr %pruv_t_Inner, ptr %record.427, i64 %record.432.i
  %record.435 = getelementptr %pruv_t_Inner, ptr %record.434, i32 0, i32 0
  %record.436 = load ptr, ptr %record.435
  %record.437 = getelementptr i64, ptr %record.435, i64 1
  %record.438 = load i64, ptr %record.437
  %record.439 = getelementptr i64, ptr %record.435, i64 2
  %record.440 = load i64, ptr %record.439
  call void @pruv_region_push_v1(ptr %regions, ptr %record.436, i64 %record.440, i64 8, i64 0)
  br label %record.432.latch
record.432.latch:
  %record.432.next = add i64 %record.432.i, 1
  br label %record.432.loop
record.432.done:
  %record.441 = call i32 @pruv_region_check_v1(ptr %regions)
  %record.442 = icmp eq i32 %record.441, 0
  br i1 %record.442, label %record.443.ok, label %record.443.bad
record.443.bad:
  call void @pruv_panic_requires(ptr @.str.7, ptr @.str.2)
  unreachable
record.443.ok:
  %r = call i64 @overlap__pruv_body(ptr %a.b.a, i64 %a.b.n, ptr %a.e)
  ret i64 %r
}

define internal void @make__pruv_body(ptr %out) alwaysinline {
entry:
  %g0 = alloca i64
  %sp1 = alloca { ptr, i64, i64 }
  br label %start
start:
  %t1 = insertvalue %pruv_t_EventKind zeroinitializer, i64 0, 0
  %t2 = insertvalue %pruv_t_Status zeroinitializer, i64 0, 0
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
  %t20 = call ptr @pruv_node_realloc_v1(ptr %t2, i64 %t19, i64 %t17, i64 %t15)
  call void @pruv_handoff_update(ptr %t2, ptr %t20, i64 %t17)
  store ptr %t20, ptr %v
  %t21 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 2
  store i64 %t11, ptr %t21
  br label %vpush.4
vpush.4:
  %t22 = phi ptr [ %t2, %ok.1 ], [ %t20, %ok.5 ]
  %t23 = getelementptr inbounds %pruv_t_Event, ptr %t22, i64 %t3
  %t24 = load %pruv_t_Event, ptr %x
  store %pruv_t_Event %t24, ptr %t23
  %t25 = add i64 %t3, 1
  %t26 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 1
  store i64 %t25, ptr %t26
  call void @pruv_record_length(ptr %t22, i64 %t25)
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
  %t9 = select i1 %t7, i64 4, i64 %t8
  %t10 = getelementptr %pruv_t_Inner, ptr null, i32 1
  %t11 = ptrtoint ptr %t10 to i64
  %t12 = getelementptr { i8, %pruv_t_Inner }, ptr null, i32 0, i32 1
  %t13 = ptrtoint ptr %t12 to i64
  %t14 = call { i64, i1 } @llvm.umul.with.overflow.i64(i64 %t9, i64 %t11)
  %t15 = extractvalue { i64, i1 } %t14, 0
  %t16 = extractvalue { i64, i1 } %t14, 1
  br i1 %t16, label %fail.6, label %ok.5
fail.6:
  call void @pruv_vdrop__Inner(ptr %v)
  call void @pruv_drop__Inner(ptr %x)
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)
  unreachable
ok.5:
  %t17 = mul i64 %t4, %t11
  %t18 = call ptr @pruv_node_realloc_v1(ptr %t2, i64 %t17, i64 %t15, i64 %t13)
  store ptr %t18, ptr %v
  %t19 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 2
  store i64 %t9, ptr %t19
  br label %vpush.4
vpush.4:
  %t20 = phi ptr [ %t2, %ok.1 ], [ %t18, %ok.5 ]
  %t21 = getelementptr inbounds %pruv_t_Inner, ptr %t20, i64 %t3
  %t22 = load %pruv_t_Inner, ptr %x
  store %pruv_t_Inner %t22, ptr %t21
  %t23 = add i64 %t3, 1
  %t24 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 1
  store i64 %t23, ptr %t24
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
  %t20 = call ptr @pruv_node_realloc_v1(ptr %t2, i64 %t19, i64 %t17, i64 %t15)
  call void @pruv_handoff_update(ptr %t2, ptr %t20, i64 %t17)
  store ptr %t20, ptr %v
  %t21 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 2
  store i64 %t11, ptr %t21
  br label %vpush.4
vpush.4:
  %t22 = phi ptr [ %t2, %ok.1 ], [ %t20, %ok.5 ]
  %t23 = getelementptr inbounds i8, ptr %t22, i64 %t3
  %t24 = load i8, ptr %x
  store i8 %t24, ptr %t23
  %t25 = add i64 %t3, 1
  %t26 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 1
  store i64 %t25, ptr %t26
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
  %t20 = call ptr @pruv_node_realloc_v1(ptr %t2, i64 %t19, i64 %t17, i64 %t15)
  call void @pruv_handoff_update(ptr %t2, ptr %t20, i64 %t17)
  store ptr %t20, ptr %v
  %t21 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 2
  store i64 %t11, ptr %t21
  br label %vpush.4
vpush.4:
  %t22 = phi ptr [ %t2, %ok.1 ], [ %t20, %ok.5 ]
  %t23 = getelementptr inbounds i64, ptr %t22, i64 %t3
  %t24 = load i64, ptr %x
  store i64 %t24, ptr %t23
  %t25 = add i64 %t3, 1
  %t26 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 1
  store i64 %t25, ptr %t26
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
  %t9 = select i1 %t7, i64 4, i64 %t8
  %t10 = getelementptr { ptr, i64, i64 }, ptr null, i32 1
  %t11 = ptrtoint ptr %t10 to i64
  %t12 = getelementptr { i8, { ptr, i64, i64 } }, ptr null, i32 0, i32 1
  %t13 = ptrtoint ptr %t12 to i64
  %t14 = call { i64, i1 } @llvm.umul.with.overflow.i64(i64 %t9, i64 %t11)
  %t15 = extractvalue { i64, i1 } %t14, 0
  %t16 = extractvalue { i64, i1 } %t14, 1
  br i1 %t16, label %fail.6, label %ok.5
fail.6:
  call void @pruv_vdrop__string(ptr %v)
  call void @pruv_vdrop__u8(ptr %x)
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)
  unreachable
ok.5:
  %t17 = mul i64 %t4, %t11
  %t18 = call ptr @pruv_node_realloc_v1(ptr %t2, i64 %t17, i64 %t15, i64 %t13)
  store ptr %t18, ptr %v
  %t19 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 2
  store i64 %t9, ptr %t19
  br label %vpush.4
vpush.4:
  %t20 = phi ptr [ %t2, %ok.1 ], [ %t18, %ok.5 ]
  %t21 = getelementptr inbounds { ptr, i64, i64 }, ptr %t20, i64 %t3
  %t22 = load { ptr, i64, i64 }, ptr %x
  store { ptr, i64, i64 } %t22, ptr %t21
  %t23 = add i64 %t3, 1
  %t24 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 1
  store i64 %t23, ptr %t24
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
