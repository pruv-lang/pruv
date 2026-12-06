target datalayout = "e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
target triple = "x86_64-pc-windows-msvc"

@.str.0 = private unnamed_addr constant [22 x i8] c"division by zero in /\00"
@.str.1 = private unnamed_addr constant [19 x i8] c"i128 overflow in /\00"
@.str.2 = private unnamed_addr constant [22 x i8] c"division by zero in %\00"
@.str.3 = private unnamed_addr constant [19 x i8] c"i128 overflow in %\00"
@.str.4 = private unnamed_addr constant [19 x i8] c"crate::keep_arrays\00"
@.str.5 = private unnamed_addr constant [29 x i8] c"overlapping argument storage\00"
@.str.6 = private unnamed_addr constant [17 x i8] c"crate::keep_rows\00"
@.str.7 = private unnamed_addr constant [17 x i8] c"crate::keep_text\00"
@.str.8 = private unnamed_addr constant [6 x i8] c"caf\C3\A9\00"
@.str.9 = private unnamed_addr constant [65 x i8] c"pruv: foreign requires violated: string_from: len(text) <= 2^40\0A\00"
@.str.10 = private unnamed_addr constant [17 x i8] c"crate::keep_pair\00"
@.str.11 = private unnamed_addr constant [3 x i8] c"ok\00"
@.str.12 = private unnamed_addr constant [15 x i8] c"crate::overlap\00"
@.str.13 = private unnamed_addr constant [13 x i8] c"array length\00"
@.str.14 = private unnamed_addr constant [11 x i8] c"bool 0..=1\00"
@.str.15 = private unnamed_addr constant [4 x i8] c"mix\00"
@.str.16 = private unnamed_addr constant [13 x i8] c"crate::cross\00"
@.str.17 = private unnamed_addr constant [16 x i8] c"crate::two_rows\00"
@.str.18 = private unnamed_addr constant [21 x i8] c"data of owned buffer\00"
@.str.19 = private unnamed_addr constant [19 x i8] c"crate::state_alias\00"
@.str.20 = private unnamed_addr constant [20 x i8] c"enum crate::Payload\00"
@.str.21 = private unnamed_addr constant [18 x i8] c"crate::enum_alias\00"
@.str.22 = private unnamed_addr constant [18 x i8] c"crate::keep_mixed\00"
@.str.23 = private unnamed_addr constant [16 x i8] c"crate::separate\00"

%pruv_t_Row = type { i1, { ptr, i64, i64 } }
%pruv_t_Coords = type { i64, i64 }
%pruv_t_State = type { { ptr, i64, i64 } }
%pruv_v_Payload__Text = type { i64, { ptr, i64, i64 } }
%pruv_t_Payload = type { i64, [3 x i64] }
%pruv_t_Pruv__tup_3_i64_4_bool = type { i64, i1 }
%pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string = type { %pruv_t_Coords, %pruv_t_Pruv__tup_3_i64_4_bool, { ptr, i64, i64 } }
%pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r = type { { ptr, i64, i64 }, { ptr, i64, i64 } }
%pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r = type { { ptr, i64, i64 }, { ptr, i64, i64 } }
%pruv_t_Pruv__tup_5_array_10_array__u16 = type { { ptr, i64, i64 }, { ptr, i64, i64 } }
%pruv_t_Pruv__tup_6_string_3_i64 = type { { ptr, i64, i64 }, i64 }
%pruv_t_Pruv__tup_6_string_4_bool = type { { ptr, i64, i64 }, i1 }
%pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r = type { { ptr, i64, i64 }, { ptr, i64, i64 } }
%pruv_c_Coords = type { i128, i128 }
%pruv_c_Pruv__tup_3_i64_4_bool = type { i128, i1 }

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

define internal void @keep_arrays__pruv_body(ptr %out, ptr %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_5_array_10_array__u16, ptr %p.p
  store %pruv_t_Pruv__tup_5_array_10_array__u16 zeroinitializer, ptr %p.p
  call void @pruv_drop__Pruv__tup_5_array_10_array__u16(ptr %p.p)
  store %pruv_t_Pruv__tup_5_array_10_array__u16 %t1, ptr %out
  ret void
}

define void @pruv_abi_keep_arrays(ptr %a.p, ptr %out) {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 2, i64 2)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_5_array_10_array__u16 zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_5_array_10_array__u16 %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_5_array_10_array__u16
  store %pruv_t_Pruv__tup_5_array_10_array__u16 %w.6, ptr %tuple.p
  %ov.0 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 8)
  %ov.1 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 2)
  %ov.2 = call i1 @pruv_overlap(ptr %out, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 8)
  %ov.3 = call i1 @pruv_overlap(ptr %out, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 2)
  %ov.4 = call i1 @pruv_overlap(ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 8, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 2)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  br i1 %ov.or.4, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.4, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e0, ptr %a.tuple$002ep$002e0, i64 8)
  %handoff.slot.tuple$002ep$002e3 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e3, ptr %a.tuple$002ep$002e3, i64 2)
  %result.buf = alloca %pruv_t_Pruv__tup_5_array_10_array__u16
  call void @keep_arrays__pruv_body(ptr %result.buf, ptr %tuple.p)
  %r = load %pruv_t_Pruv__tup_5_array_10_array__u16, ptr %result.buf
  %w.7 = extractvalue %pruv_t_Pruv__tup_5_array_10_array__u16 %r, 0
  %w.8 = getelementptr inbounds i64, ptr %out, i64 0
  store { ptr, i64, i64 } %w.7, ptr %w.8
  %w.9 = extractvalue %pruv_t_Pruv__tup_5_array_10_array__u16 %r, 1
  %w.10 = getelementptr inbounds i64, ptr %out, i64 3
  store { ptr, i64, i64 } %w.9, ptr %w.10
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define void @pruv_abi_keep_arrays__typed(ptr %a.p, ptr %out) alwaysinline {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 2, i64 2)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_5_array_10_array__u16 zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_5_array_10_array__u16 %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_5_array_10_array__u16
  store %pruv_t_Pruv__tup_5_array_10_array__u16 %w.6, ptr %tuple.p
  %ov.0 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 8)
  %ov.1 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 2)
  %ov.2 = call i1 @pruv_overlap(ptr %out, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 8)
  %ov.3 = call i1 @pruv_overlap(ptr %out, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 2)
  %ov.4 = call i1 @pruv_overlap(ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 8, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 2)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  br i1 %ov.or.4, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.4, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e0, ptr %a.tuple$002ep$002e0, i64 8)
  %handoff.slot.tuple$002ep$002e3 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e3, ptr %a.tuple$002ep$002e3, i64 2)
  %result.buf = alloca %pruv_t_Pruv__tup_5_array_10_array__u16
  call void @keep_arrays__pruv_body(ptr %result.buf, ptr %tuple.p)
  %r = load %pruv_t_Pruv__tup_5_array_10_array__u16, ptr %result.buf
  %w.7 = extractvalue %pruv_t_Pruv__tup_5_array_10_array__u16 %r, 0
  %w.8 = getelementptr inbounds i64, ptr %out, i64 0
  store { ptr, i64, i64 } %w.7, ptr %w.8
  %w.9 = extractvalue %pruv_t_Pruv__tup_5_array_10_array__u16 %r, 1
  %w.10 = getelementptr inbounds i64, ptr %out, i64 3
  store { ptr, i64, i64 } %w.9, ptr %w.10
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define internal void @keep_rows__pruv_body(ptr %out, ptr %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r, ptr %p.p
  store %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r zeroinitializer, ptr %p.p
  call void @pruv_drop__Pruv__tup_10_vec_lRow_r_11_vec_lbool_r(ptr %p.p)
  store %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r %t1, ptr %out
  ret void
}

define void @pruv_abi_keep_rows(ptr %a.p, ptr %out) {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 32, i64 8)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 1, i64 1)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %d.descriptors.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.descriptors.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.descriptors.tuple$002ep$002e0 = load i64, ptr %np.descriptors.tuple$002ep$002e0
  br label %scan.start.descriptors.tuple$002ep$002e0
  scan.start.descriptors.tuple$002ep$002e0:
  br label %scan.descriptors.tuple$002ep$002e0
  scan.descriptors.tuple$002ep$002e0:
  %i.descriptors.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.descriptors.tuple$002ep$002e0 ], [ %next.descriptors.tuple$002ep$002e0, %item.descriptors.tuple$002ep$002e0 ]
  %end.descriptors.tuple$002ep$002e0 = icmp eq i64 %i.descriptors.tuple$002ep$002e0, %n.descriptors.tuple$002ep$002e0
  br i1 %end.descriptors.tuple$002ep$002e0, label %done.descriptors.tuple$002ep$002e0, label %item.descriptors.tuple$002ep$002e0
  item.descriptors.tuple$002ep$002e0:
  %field.descriptors.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e0, i64 %i.descriptors.tuple$002ep$002e0, i32 0
  %field.descriptors.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e0, i64 %i.descriptors.tuple$002ep$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.descriptors.tuple$002ep$002e0.1, i64 1, i64 1)
  %next.descriptors.tuple$002ep$002e0 = add i64 %i.descriptors.tuple$002ep$002e0, 1
  br label %scan.descriptors.tuple$002ep$002e0
  done.descriptors.tuple$002ep$002e0:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r
  store %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r %w.6, ptr %tuple.p
  %d.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.tuple$002ep$002e0 = load i64, ptr %np.tuple$002ep$002e0
  br label %scan.start.tuple$002ep$002e0
  scan.start.tuple$002ep$002e0:
  br label %scan.tuple$002ep$002e0
  scan.tuple$002ep$002e0:
  %i.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.tuple$002ep$002e0 ], [ %next.tuple$002ep$002e0, %item.tuple$002ep$002e0 ]
  %end.tuple$002ep$002e0 = icmp eq i64 %i.tuple$002ep$002e0, %n.tuple$002ep$002e0
  br i1 %end.tuple$002ep$002e0, label %done.tuple$002ep$002e0, label %item.tuple$002ep$002e0
  item.tuple$002ep$002e0:
  %field.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e0, i64 %i.tuple$002ep$002e0, i32 0
  call void @pruv_check_bool(ptr %field.tuple$002ep$002e0.0, i64 1)
  %field.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e0, i64 %i.tuple$002ep$002e0, i32 1
  %field.tuple$002ep$002e0.1.v = load { ptr, i64, i64 }, ptr %field.tuple$002ep$002e0.1
  %field.tuple$002ep$002e0.1.d = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e0.1.v, 0
  %field.tuple$002ep$002e0.1.n = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.tuple$002ep$002e0.1.d, i64 %field.tuple$002ep$002e0.1.n)
  %next.tuple$002ep$002e0 = add i64 %i.tuple$002ep$002e0, 1
  br label %scan.tuple$002ep$002e0
  done.tuple$002ep$002e0:
  %v.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %d.tuple$002ep$002e3 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e3, 0
  %n.tuple$002ep$002e3 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e3, 1
  call void @pruv_check_bool(ptr %d.tuple$002ep$002e3, i64 %n.tuple$002ep$002e3)
  %d.overlap.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.overlap.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.overlap.tuple$002ep$002e0 = load i64, ptr %np.overlap.tuple$002ep$002e0
  br label %scan.start.overlap.tuple$002ep$002e0
  scan.start.overlap.tuple$002ep$002e0:
  br label %scan.overlap.tuple$002ep$002e0
  scan.overlap.tuple$002ep$002e0:
  %i.overlap.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.overlap.tuple$002ep$002e0 ], [ %next.overlap.tuple$002ep$002e0, %latch.overlap.tuple$002ep$002e0 ]
  %end.overlap.tuple$002ep$002e0 = icmp eq i64 %i.overlap.tuple$002ep$002e0, %n.overlap.tuple$002ep$002e0
  br i1 %end.overlap.tuple$002ep$002e0, label %done.overlap.tuple$002ep$002e0, label %item.overlap.tuple$002ep$002e0
  item.overlap.tuple$002ep$002e0:
  %field.overlap.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.overlap.tuple$002ep$002e0, i64 %i.overlap.tuple$002ep$002e0, i32 0
  %field.overlap.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.overlap.tuple$002ep$002e0, i64 %i.overlap.tuple$002ep$002e0, i32 1
  %field.overlap.tuple$002ep$002e0.1.ov = load { ptr, i64, i64 }, ptr %field.overlap.tuple$002ep$002e0.1
  %field.overlap.tuple$002ep$002e0.1.od = extractvalue { ptr, i64, i64 } %field.overlap.tuple$002ep$002e0.1.ov, 0
  %field.overlap.tuple$002ep$002e0.1.oc = extractvalue { ptr, i64, i64 } %field.overlap.tuple$002ep$002e0.1.ov, 2
  %ovf.overlap.tuple$002ep$002e0.1.0 = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e0.1.od, i64 %field.overlap.tuple$002ep$002e0.1.oc, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32)
  br i1 %ovf.overlap.tuple$002ep$002e0.1.0, label %ovf.overlap.tuple$002ep$002e0.1.0.bad, label %ovf.overlap.tuple$002ep$002e0.1.0.ok
  ovf.overlap.tuple$002ep$002e0.1.0.bad:
  call void @pruv_panic_requires(ptr @.str.6, ptr @.str.5)
  unreachable
  ovf.overlap.tuple$002ep$002e0.1.0.ok:
  %ovf.overlap.tuple$002ep$002e0.1.1 = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e0.1.od, i64 %field.overlap.tuple$002ep$002e0.1.oc, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 1)
  br i1 %ovf.overlap.tuple$002ep$002e0.1.1, label %ovf.overlap.tuple$002ep$002e0.1.1.bad, label %ovf.overlap.tuple$002ep$002e0.1.1.ok
  ovf.overlap.tuple$002ep$002e0.1.1.bad:
  call void @pruv_panic_requires(ptr @.str.6, ptr @.str.5)
  unreachable
  ovf.overlap.tuple$002ep$002e0.1.1.ok:
  br label %latch.overlap.tuple$002ep$002e0
  latch.overlap.tuple$002ep$002e0:
  %next.overlap.tuple$002ep$002e0 = add i64 %i.overlap.tuple$002ep$002e0, 1
  br label %scan.overlap.tuple$002ep$002e0
  done.overlap.tuple$002ep$002e0:
  %ov.0 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32)
  %ov.1 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %out, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32)
  %ov.3 = call i1 @pruv_overlap(ptr %out, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 1)
  %ov.4 = call i1 @pruv_overlap(ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  br i1 %ov.or.4, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.6, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e0 = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.tuple$002ep$002e0, ptr %a.tuple$002ep$002e0, i64 32, ptr @pruv_vdrop__Row)
  %handoff.slot.tuple$002ep$002e3 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e3, ptr %a.tuple$002ep$002e3, i64 1)
  %result.buf = alloca %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r
  call void @keep_rows__pruv_body(ptr %result.buf, ptr %tuple.p)
  %r = load %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r, ptr %result.buf
  %w.7 = extractvalue %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r %r, 0
  %w.8 = getelementptr inbounds i64, ptr %out, i64 0
  store { ptr, i64, i64 } %w.7, ptr %w.8
  %w.9 = extractvalue %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r %r, 1
  %w.10 = getelementptr inbounds i64, ptr %out, i64 3
  store { ptr, i64, i64 } %w.9, ptr %w.10
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define void @pruv_abi_keep_rows__typed(ptr %a.p, ptr %out) alwaysinline {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 32, i64 8)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 1, i64 1)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %d.descriptors.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.descriptors.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.descriptors.tuple$002ep$002e0 = load i64, ptr %np.descriptors.tuple$002ep$002e0
  br label %scan.start.descriptors.tuple$002ep$002e0
  scan.start.descriptors.tuple$002ep$002e0:
  br label %scan.descriptors.tuple$002ep$002e0
  scan.descriptors.tuple$002ep$002e0:
  %i.descriptors.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.descriptors.tuple$002ep$002e0 ], [ %next.descriptors.tuple$002ep$002e0, %item.descriptors.tuple$002ep$002e0 ]
  %end.descriptors.tuple$002ep$002e0 = icmp eq i64 %i.descriptors.tuple$002ep$002e0, %n.descriptors.tuple$002ep$002e0
  br i1 %end.descriptors.tuple$002ep$002e0, label %done.descriptors.tuple$002ep$002e0, label %item.descriptors.tuple$002ep$002e0
  item.descriptors.tuple$002ep$002e0:
  %field.descriptors.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e0, i64 %i.descriptors.tuple$002ep$002e0, i32 0
  %field.descriptors.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e0, i64 %i.descriptors.tuple$002ep$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.descriptors.tuple$002ep$002e0.1, i64 1, i64 1)
  %next.descriptors.tuple$002ep$002e0 = add i64 %i.descriptors.tuple$002ep$002e0, 1
  br label %scan.descriptors.tuple$002ep$002e0
  done.descriptors.tuple$002ep$002e0:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r
  store %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r %w.6, ptr %tuple.p
  %d.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.tuple$002ep$002e0 = load i64, ptr %np.tuple$002ep$002e0
  br label %scan.start.tuple$002ep$002e0
  scan.start.tuple$002ep$002e0:
  br label %scan.tuple$002ep$002e0
  scan.tuple$002ep$002e0:
  %i.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.tuple$002ep$002e0 ], [ %next.tuple$002ep$002e0, %item.tuple$002ep$002e0 ]
  %end.tuple$002ep$002e0 = icmp eq i64 %i.tuple$002ep$002e0, %n.tuple$002ep$002e0
  br i1 %end.tuple$002ep$002e0, label %done.tuple$002ep$002e0, label %item.tuple$002ep$002e0
  item.tuple$002ep$002e0:
  %field.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e0, i64 %i.tuple$002ep$002e0, i32 0
  call void @pruv_check_bool(ptr %field.tuple$002ep$002e0.0, i64 1)
  %field.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e0, i64 %i.tuple$002ep$002e0, i32 1
  %field.tuple$002ep$002e0.1.v = load { ptr, i64, i64 }, ptr %field.tuple$002ep$002e0.1
  %field.tuple$002ep$002e0.1.d = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e0.1.v, 0
  %field.tuple$002ep$002e0.1.n = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.tuple$002ep$002e0.1.d, i64 %field.tuple$002ep$002e0.1.n)
  %next.tuple$002ep$002e0 = add i64 %i.tuple$002ep$002e0, 1
  br label %scan.tuple$002ep$002e0
  done.tuple$002ep$002e0:
  %v.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %d.tuple$002ep$002e3 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e3, 0
  %n.tuple$002ep$002e3 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e3, 1
  call void @pruv_check_bool(ptr %d.tuple$002ep$002e3, i64 %n.tuple$002ep$002e3)
  %d.overlap.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.overlap.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.overlap.tuple$002ep$002e0 = load i64, ptr %np.overlap.tuple$002ep$002e0
  br label %scan.start.overlap.tuple$002ep$002e0
  scan.start.overlap.tuple$002ep$002e0:
  br label %scan.overlap.tuple$002ep$002e0
  scan.overlap.tuple$002ep$002e0:
  %i.overlap.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.overlap.tuple$002ep$002e0 ], [ %next.overlap.tuple$002ep$002e0, %latch.overlap.tuple$002ep$002e0 ]
  %end.overlap.tuple$002ep$002e0 = icmp eq i64 %i.overlap.tuple$002ep$002e0, %n.overlap.tuple$002ep$002e0
  br i1 %end.overlap.tuple$002ep$002e0, label %done.overlap.tuple$002ep$002e0, label %item.overlap.tuple$002ep$002e0
  item.overlap.tuple$002ep$002e0:
  %field.overlap.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.overlap.tuple$002ep$002e0, i64 %i.overlap.tuple$002ep$002e0, i32 0
  %field.overlap.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.overlap.tuple$002ep$002e0, i64 %i.overlap.tuple$002ep$002e0, i32 1
  %field.overlap.tuple$002ep$002e0.1.ov = load { ptr, i64, i64 }, ptr %field.overlap.tuple$002ep$002e0.1
  %field.overlap.tuple$002ep$002e0.1.od = extractvalue { ptr, i64, i64 } %field.overlap.tuple$002ep$002e0.1.ov, 0
  %field.overlap.tuple$002ep$002e0.1.oc = extractvalue { ptr, i64, i64 } %field.overlap.tuple$002ep$002e0.1.ov, 2
  %ovf.overlap.tuple$002ep$002e0.1.0 = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e0.1.od, i64 %field.overlap.tuple$002ep$002e0.1.oc, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32)
  br i1 %ovf.overlap.tuple$002ep$002e0.1.0, label %ovf.overlap.tuple$002ep$002e0.1.0.bad, label %ovf.overlap.tuple$002ep$002e0.1.0.ok
  ovf.overlap.tuple$002ep$002e0.1.0.bad:
  call void @pruv_panic_requires(ptr @.str.6, ptr @.str.5)
  unreachable
  ovf.overlap.tuple$002ep$002e0.1.0.ok:
  %ovf.overlap.tuple$002ep$002e0.1.1 = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e0.1.od, i64 %field.overlap.tuple$002ep$002e0.1.oc, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 1)
  br i1 %ovf.overlap.tuple$002ep$002e0.1.1, label %ovf.overlap.tuple$002ep$002e0.1.1.bad, label %ovf.overlap.tuple$002ep$002e0.1.1.ok
  ovf.overlap.tuple$002ep$002e0.1.1.bad:
  call void @pruv_panic_requires(ptr @.str.6, ptr @.str.5)
  unreachable
  ovf.overlap.tuple$002ep$002e0.1.1.ok:
  br label %latch.overlap.tuple$002ep$002e0
  latch.overlap.tuple$002ep$002e0:
  %next.overlap.tuple$002ep$002e0 = add i64 %i.overlap.tuple$002ep$002e0, 1
  br label %scan.overlap.tuple$002ep$002e0
  done.overlap.tuple$002ep$002e0:
  %ov.0 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32)
  %ov.1 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %out, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32)
  %ov.3 = call i1 @pruv_overlap(ptr %out, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 1)
  %ov.4 = call i1 @pruv_overlap(ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  br i1 %ov.or.4, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.6, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e0 = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.tuple$002ep$002e0, ptr %a.tuple$002ep$002e0, i64 32, ptr @pruv_vdrop__Row)
  %handoff.slot.tuple$002ep$002e3 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e3, ptr %a.tuple$002ep$002e3, i64 1)
  %result.buf = alloca %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r
  call void @keep_rows__pruv_body(ptr %result.buf, ptr %tuple.p)
  %r = load %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r, ptr %result.buf
  %w.7 = extractvalue %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r %r, 0
  %w.8 = getelementptr inbounds i64, ptr %out, i64 0
  store { ptr, i64, i64 } %w.7, ptr %w.8
  %w.9 = extractvalue %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r %r, 1
  %w.10 = getelementptr inbounds i64, ptr %out, i64 3
  store { ptr, i64, i64 } %w.9, ptr %w.10
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define internal i64 @read_rows__pruv_body(ptr noalias nocapture readonly %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r, ptr %p.p
  %t2 = getelementptr inbounds %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r, ptr %p.p, i32 0, i32 0
  %t3 = load { ptr, i64, i64 }, ptr %t2
  %t4 = extractvalue { ptr, i64, i64 } %t3, 1
  ret i64 %t4
}

define i64 @pruv_abi_read_rows(ptr %a.p) {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 32, i64 8)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 1, i64 1)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %d.descriptors.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.descriptors.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.descriptors.tuple$002ep$002e0 = load i64, ptr %np.descriptors.tuple$002ep$002e0
  br label %scan.start.descriptors.tuple$002ep$002e0
  scan.start.descriptors.tuple$002ep$002e0:
  br label %scan.descriptors.tuple$002ep$002e0
  scan.descriptors.tuple$002ep$002e0:
  %i.descriptors.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.descriptors.tuple$002ep$002e0 ], [ %next.descriptors.tuple$002ep$002e0, %item.descriptors.tuple$002ep$002e0 ]
  %end.descriptors.tuple$002ep$002e0 = icmp eq i64 %i.descriptors.tuple$002ep$002e0, %n.descriptors.tuple$002ep$002e0
  br i1 %end.descriptors.tuple$002ep$002e0, label %done.descriptors.tuple$002ep$002e0, label %item.descriptors.tuple$002ep$002e0
  item.descriptors.tuple$002ep$002e0:
  %field.descriptors.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e0, i64 %i.descriptors.tuple$002ep$002e0, i32 0
  %field.descriptors.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e0, i64 %i.descriptors.tuple$002ep$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.descriptors.tuple$002ep$002e0.1, i64 1, i64 1)
  %next.descriptors.tuple$002ep$002e0 = add i64 %i.descriptors.tuple$002ep$002e0, 1
  br label %scan.descriptors.tuple$002ep$002e0
  done.descriptors.tuple$002ep$002e0:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r
  store %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r %w.6, ptr %tuple.p
  %d.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.tuple$002ep$002e0 = load i64, ptr %np.tuple$002ep$002e0
  br label %scan.start.tuple$002ep$002e0
  scan.start.tuple$002ep$002e0:
  br label %scan.tuple$002ep$002e0
  scan.tuple$002ep$002e0:
  %i.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.tuple$002ep$002e0 ], [ %next.tuple$002ep$002e0, %item.tuple$002ep$002e0 ]
  %end.tuple$002ep$002e0 = icmp eq i64 %i.tuple$002ep$002e0, %n.tuple$002ep$002e0
  br i1 %end.tuple$002ep$002e0, label %done.tuple$002ep$002e0, label %item.tuple$002ep$002e0
  item.tuple$002ep$002e0:
  %field.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e0, i64 %i.tuple$002ep$002e0, i32 0
  call void @pruv_check_bool(ptr %field.tuple$002ep$002e0.0, i64 1)
  %field.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e0, i64 %i.tuple$002ep$002e0, i32 1
  %field.tuple$002ep$002e0.1.v = load { ptr, i64, i64 }, ptr %field.tuple$002ep$002e0.1
  %field.tuple$002ep$002e0.1.d = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e0.1.v, 0
  %field.tuple$002ep$002e0.1.n = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.tuple$002ep$002e0.1.d, i64 %field.tuple$002ep$002e0.1.n)
  %next.tuple$002ep$002e0 = add i64 %i.tuple$002ep$002e0, 1
  br label %scan.tuple$002ep$002e0
  done.tuple$002ep$002e0:
  %v.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %d.tuple$002ep$002e3 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e3, 0
  %n.tuple$002ep$002e3 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e3, 1
  call void @pruv_check_bool(ptr %d.tuple$002ep$002e3, i64 %n.tuple$002ep$002e3)
  %r = call i64 @read_rows__pruv_body(ptr %tuple.p)
  ret i64 %r
}

define i64 @pruv_abi_read_rows__typed(ptr %a.p) alwaysinline {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 32, i64 8)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 1, i64 1)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %d.descriptors.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.descriptors.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.descriptors.tuple$002ep$002e0 = load i64, ptr %np.descriptors.tuple$002ep$002e0
  br label %scan.start.descriptors.tuple$002ep$002e0
  scan.start.descriptors.tuple$002ep$002e0:
  br label %scan.descriptors.tuple$002ep$002e0
  scan.descriptors.tuple$002ep$002e0:
  %i.descriptors.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.descriptors.tuple$002ep$002e0 ], [ %next.descriptors.tuple$002ep$002e0, %item.descriptors.tuple$002ep$002e0 ]
  %end.descriptors.tuple$002ep$002e0 = icmp eq i64 %i.descriptors.tuple$002ep$002e0, %n.descriptors.tuple$002ep$002e0
  br i1 %end.descriptors.tuple$002ep$002e0, label %done.descriptors.tuple$002ep$002e0, label %item.descriptors.tuple$002ep$002e0
  item.descriptors.tuple$002ep$002e0:
  %field.descriptors.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e0, i64 %i.descriptors.tuple$002ep$002e0, i32 0
  %field.descriptors.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e0, i64 %i.descriptors.tuple$002ep$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.descriptors.tuple$002ep$002e0.1, i64 1, i64 1)
  %next.descriptors.tuple$002ep$002e0 = add i64 %i.descriptors.tuple$002ep$002e0, 1
  br label %scan.descriptors.tuple$002ep$002e0
  done.descriptors.tuple$002ep$002e0:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r
  store %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r %w.6, ptr %tuple.p
  %d.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.tuple$002ep$002e0 = load i64, ptr %np.tuple$002ep$002e0
  br label %scan.start.tuple$002ep$002e0
  scan.start.tuple$002ep$002e0:
  br label %scan.tuple$002ep$002e0
  scan.tuple$002ep$002e0:
  %i.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.tuple$002ep$002e0 ], [ %next.tuple$002ep$002e0, %item.tuple$002ep$002e0 ]
  %end.tuple$002ep$002e0 = icmp eq i64 %i.tuple$002ep$002e0, %n.tuple$002ep$002e0
  br i1 %end.tuple$002ep$002e0, label %done.tuple$002ep$002e0, label %item.tuple$002ep$002e0
  item.tuple$002ep$002e0:
  %field.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e0, i64 %i.tuple$002ep$002e0, i32 0
  call void @pruv_check_bool(ptr %field.tuple$002ep$002e0.0, i64 1)
  %field.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e0, i64 %i.tuple$002ep$002e0, i32 1
  %field.tuple$002ep$002e0.1.v = load { ptr, i64, i64 }, ptr %field.tuple$002ep$002e0.1
  %field.tuple$002ep$002e0.1.d = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e0.1.v, 0
  %field.tuple$002ep$002e0.1.n = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.tuple$002ep$002e0.1.d, i64 %field.tuple$002ep$002e0.1.n)
  %next.tuple$002ep$002e0 = add i64 %i.tuple$002ep$002e0, 1
  br label %scan.tuple$002ep$002e0
  done.tuple$002ep$002e0:
  %v.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %d.tuple$002ep$002e3 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e3, 0
  %n.tuple$002ep$002e3 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e3, 1
  call void @pruv_check_bool(ptr %d.tuple$002ep$002e3, i64 %n.tuple$002ep$002e3)
  %r = call i64 @read_rows__pruv_body(ptr %tuple.p)
  ret i64 %r
}

define internal i64 @read_text__pruv_body(ptr noalias nocapture readonly %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_6_string_3_i64, ptr %p.p
  %t2 = getelementptr inbounds %pruv_t_Pruv__tup_6_string_3_i64, ptr %p.p, i32 0, i32 0
  %t3 = load { ptr, i64, i64 }, ptr %t2
  %t4 = extractvalue { ptr, i64, i64 } %t3, 1
  ret i64 %t4
}

define i64 @pruv_abi_read_text(ptr %a.p) {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load i64, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 %w.3, i64 %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_6_string_3_i64
  store %pruv_t_Pruv__tup_6_string_3_i64 %w.6, ptr %tuple.p
  %v.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %d.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 0
  %n.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 1
  call void @pruv_check_utf8(ptr %d.tuple$002ep$002e0, i64 %n.tuple$002ep$002e0)
  %r = call i64 @read_text__pruv_body(ptr %tuple.p)
  ret i64 %r
}

define i64 @pruv_abi_read_text__typed(ptr %a.p) alwaysinline {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load i64, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 %w.3, i64 %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_6_string_3_i64
  store %pruv_t_Pruv__tup_6_string_3_i64 %w.6, ptr %tuple.p
  %v.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %d.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 0
  %n.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 1
  call void @pruv_check_utf8(ptr %d.tuple$002ep$002e0, i64 %n.tuple$002ep$002e0)
  %r = call i64 @read_text__pruv_body(ptr %tuple.p)
  ret i64 %r
}

define internal void @keep_text__pruv_body(ptr %out, ptr %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_6_string_3_i64, ptr %p.p
  store %pruv_t_Pruv__tup_6_string_3_i64 zeroinitializer, ptr %p.p
  call void @pruv_drop__Pruv__tup_6_string_3_i64(ptr %p.p)
  store %pruv_t_Pruv__tup_6_string_3_i64 %t1, ptr %out
  ret void
}

define void @pruv_abi_keep_text(ptr %a.p, ptr %out) {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load i64, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 %w.3, i64 %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_6_string_3_i64
  store %pruv_t_Pruv__tup_6_string_3_i64 %w.6, ptr %tuple.p
  %v.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %d.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 0
  %n.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 1
  call void @pruv_check_utf8(ptr %d.tuple$002ep$002e0, i64 %n.tuple$002ep$002e0)
  %ov.0 = call i1 @pruv_overlap(ptr %a.p, i64 32, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %out, i64 32, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  br i1 %ov.or.1, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.7, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e0, ptr %a.tuple$002ep$002e0, i64 1)
  %result.buf = alloca %pruv_t_Pruv__tup_6_string_3_i64
  call void @keep_text__pruv_body(ptr %result.buf, ptr %tuple.p)
  %r = load %pruv_t_Pruv__tup_6_string_3_i64, ptr %result.buf
  %w.7 = extractvalue %pruv_t_Pruv__tup_6_string_3_i64 %r, 0
  %w.8 = getelementptr inbounds i64, ptr %out, i64 0
  store { ptr, i64, i64 } %w.7, ptr %w.8
  %w.9 = extractvalue %pruv_t_Pruv__tup_6_string_3_i64 %r, 1
  %w.10 = getelementptr inbounds i64, ptr %out, i64 3
  store i64 %w.9, ptr %w.10
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define void @pruv_abi_keep_text__typed(ptr %a.p, ptr %out) alwaysinline {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load i64, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 %w.3, i64 %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_6_string_3_i64
  store %pruv_t_Pruv__tup_6_string_3_i64 %w.6, ptr %tuple.p
  %v.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %d.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 0
  %n.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 1
  call void @pruv_check_utf8(ptr %d.tuple$002ep$002e0, i64 %n.tuple$002ep$002e0)
  %ov.0 = call i1 @pruv_overlap(ptr %a.p, i64 32, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %out, i64 32, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  br i1 %ov.or.1, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.7, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e0, ptr %a.tuple$002ep$002e0, i64 1)
  %result.buf = alloca %pruv_t_Pruv__tup_6_string_3_i64
  call void @keep_text__pruv_body(ptr %result.buf, ptr %tuple.p)
  %r = load %pruv_t_Pruv__tup_6_string_3_i64, ptr %result.buf
  %w.7 = extractvalue %pruv_t_Pruv__tup_6_string_3_i64 %r, 0
  %w.8 = getelementptr inbounds i64, ptr %out, i64 0
  store { ptr, i64, i64 } %w.7, ptr %w.8
  %w.9 = extractvalue %pruv_t_Pruv__tup_6_string_3_i64 %r, 1
  %w.10 = getelementptr inbounds i64, ptr %out, i64 3
  store i64 %w.9, ptr %w.10
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define internal void @make_text__pruv_body(ptr %out) alwaysinline {
entry:
  br label %start
start:
  %t1 = icmp ule i64 5, 1099511627776
  br i1 %t1, label %ok.1, label %fail.2
fail.2:
  call void @pruv_handoff_cleanup()
  call void @pruv_string_stop(ptr @.str.9, i32 64)
  unreachable
ok.1:
  %t2 = call ptr @pruv_copy_v2(ptr @.str.8, i64 5, i64 1, i64 1)
  %t3 = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %t2, 0
  %t4 = insertvalue { ptr, i64, i64 } %t3, i64 5, 1
  %t5 = insertvalue { ptr, i64, i64 } %t4, i64 5, 2
  %t6 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 zeroinitializer, { ptr, i64, i64 } %t5, 0
  %t7 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 %t6, i64 17, 1
  store %pruv_t_Pruv__tup_6_string_3_i64 %t7, ptr %out
  ret void
}

define void @pruv_abi_make_text(ptr %out) {
entry:
  %result.buf = alloca %pruv_t_Pruv__tup_6_string_3_i64
  call void @make_text__pruv_body(ptr %result.buf)
  %r = load %pruv_t_Pruv__tup_6_string_3_i64, ptr %result.buf
  %w.1 = extractvalue %pruv_t_Pruv__tup_6_string_3_i64 %r, 0
  %w.2 = getelementptr inbounds i64, ptr %out, i64 0
  store { ptr, i64, i64 } %w.1, ptr %w.2
  %w.3 = extractvalue %pruv_t_Pruv__tup_6_string_3_i64 %r, 1
  %w.4 = getelementptr inbounds i64, ptr %out, i64 3
  store i64 %w.3, ptr %w.4
  ret void
}

define void @pruv_abi_make_text__typed(ptr %out) alwaysinline {
entry:
  %result.buf = alloca %pruv_t_Pruv__tup_6_string_3_i64
  call void @make_text__pruv_body(ptr %result.buf)
  %r = load %pruv_t_Pruv__tup_6_string_3_i64, ptr %result.buf
  %w.1 = extractvalue %pruv_t_Pruv__tup_6_string_3_i64 %r, 0
  %w.2 = getelementptr inbounds i64, ptr %out, i64 0
  store { ptr, i64, i64 } %w.1, ptr %w.2
  %w.3 = extractvalue %pruv_t_Pruv__tup_6_string_3_i64 %r, 1
  %w.4 = getelementptr inbounds i64, ptr %out, i64 3
  store i64 %w.3, ptr %w.4
  ret void
}

define internal i64 @read_pair__pruv_body(ptr noalias nocapture readonly %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r, ptr %p.p
  %t2 = getelementptr inbounds %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r, ptr %p.p, i32 0, i32 1
  %t3 = load { ptr, i64, i64 }, ptr %t2
  %t4 = extractvalue { ptr, i64, i64 } %t3, 1
  ret i64 %t4
}

define i64 @pruv_abi_read_pair(ptr %a.p) {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 8, i64 8)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r
  store %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.6, ptr %tuple.p
  %r = call i64 @read_pair__pruv_body(ptr %tuple.p)
  ret i64 %r
}

define i64 @pruv_abi_read_pair__typed(ptr %a.p) alwaysinline {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 8, i64 8)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r
  store %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.6, ptr %tuple.p
  %r = call i64 @read_pair__pruv_body(ptr %tuple.p)
  ret i64 %r
}

define internal void @keep_pair__pruv_body(ptr %out, ptr %p.p, i1 %p.ok) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r, ptr %p.p
  store %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r zeroinitializer, ptr %p.p
  call void @pruv_drop__Pruv__tup_9_array__u8_10_vec_li64_r(ptr %p.p)
  store %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %t1, ptr %out
  ret void
}

define internal void @keep_pair__pruv_entry(ptr %out, ptr %p.p, i1 %p.ok) alwaysinline {
entry:
  %req.budget = alloca i64
  br label %start
start:
  store i64 1073741824, ptr %req.budget
  br i1 %p.ok, label %ok.1, label %fail.2
fail.2:
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr @.str.10, ptr @.str.11)
  unreachable
ok.1:
  call void @keep_pair__pruv_body(ptr %out, ptr %p.p, i1 %p.ok)
  ret void
}

define void @pruv_abi_keep_pair(ptr %a.p, i64 %a.ok, ptr %out) {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 8, i64 8)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r
  store %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.6, ptr %tuple.p
  %c.ok = icmp ne i64 %a.ok, 0
  %ov.0 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8)
  %ov.2 = call i1 @pruv_overlap(ptr %out, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %out, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8)
  %ov.4 = call i1 @pruv_overlap(ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  br i1 %ov.or.4, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.10, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e0, ptr %a.tuple$002ep$002e0, i64 1)
  %handoff.slot.tuple$002ep$002e3 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e3, ptr %a.tuple$002ep$002e3, i64 8)
  %result.buf = alloca %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r
  call void @keep_pair__pruv_entry(ptr %result.buf, ptr %tuple.p, i1 %c.ok)
  %r = load %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r, ptr %result.buf
  %w.7 = extractvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %r, 0
  %w.8 = getelementptr inbounds i64, ptr %out, i64 0
  store { ptr, i64, i64 } %w.7, ptr %w.8
  %w.9 = extractvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %r, 1
  %w.10 = getelementptr inbounds i64, ptr %out, i64 3
  store { ptr, i64, i64 } %w.9, ptr %w.10
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define void @pruv_abi_keep_pair__typed(ptr %a.p, i64 %a.ok, ptr %out) alwaysinline {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 8, i64 8)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r
  store %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.6, ptr %tuple.p
  %c.ok = icmp ne i64 %a.ok, 0
  %ov.0 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8)
  %ov.2 = call i1 @pruv_overlap(ptr %out, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %out, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8)
  %ov.4 = call i1 @pruv_overlap(ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  br i1 %ov.or.4, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.10, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e0, ptr %a.tuple$002ep$002e0, i64 1)
  %handoff.slot.tuple$002ep$002e3 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e3, ptr %a.tuple$002ep$002e3, i64 8)
  %result.buf = alloca %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r
  call void @keep_pair__pruv_entry(ptr %result.buf, ptr %tuple.p, i1 %c.ok)
  %r = load %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r, ptr %result.buf
  %w.7 = extractvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %r, 0
  %w.8 = getelementptr inbounds i64, ptr %out, i64 0
  store { ptr, i64, i64 } %w.7, ptr %w.8
  %w.9 = extractvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %r, 1
  %w.10 = getelementptr inbounds i64, ptr %out, i64 3
  store { ptr, i64, i64 } %w.9, ptr %w.10
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define internal i64 @overlap__pruv_body(ptr noalias nocapture %p.b.a, i64 %p.b.n, ptr noalias nocapture readonly %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r, ptr %p.p
  %t2 = call i64 @read_pair__pruv_body(ptr %p.p)
  ret i64 %t2
}

define i64 @pruv_abi_overlap(ptr %a.b.a, i64 %a.b.n, ptr %a.p) {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 8, i64 8)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %ln.p0 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok.0
len.bad.0:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.13)
  unreachable
len.ok.0:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r
  store %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.6, ptr %tuple.p
  %ov.0 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %a.p, i64 48, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  br i1 %ov.or.2, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.12, ptr @.str.5)
  unreachable
ovl.ok:
  %r = call i64 @overlap__pruv_body(ptr %a.b.a, i64 %a.b.n, ptr %tuple.p)
  ret i64 %r
}

define i64 @pruv_abi_overlap__typed(ptr %a.b.a, i64 %a.b.n, ptr %a.p) alwaysinline {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 8, i64 8)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %ln.p0 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok.0
len.bad.0:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.13)
  unreachable
len.ok.0:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r
  store %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.6, ptr %tuple.p
  %ov.0 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %a.p, i64 48, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  br i1 %ov.or.2, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.12, ptr @.str.5)
  unreachable
ovl.ok:
  %r = call i64 @overlap__pruv_body(ptr %a.b.a, i64 %a.b.n, ptr %tuple.p)
  ret i64 %r
}

define internal i1 @read_flag__pruv_body(ptr noalias nocapture readonly %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_6_string_4_bool, ptr %p.p
  %t2 = extractvalue %pruv_t_Pruv__tup_6_string_4_bool %t1, 1
  ret i1 %t2
}

define i64 @pruv_abi_read_flag(ptr %a.p) {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_6_string_4_bool zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load i64, ptr %w.4
  %w.6 = icmp ule i64 %w.5, 1
  %w.7 = icmp ne i64 %w.5, 0
  %w.8 = insertvalue %pruv_t_Pruv__tup_6_string_4_bool %w.3, i1 %w.7, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_6_string_4_bool
  store %pruv_t_Pruv__tup_6_string_4_bool %w.8, ptr %tuple.p
  %v.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %d.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 0
  %n.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 1
  call void @pruv_check_utf8(ptr %d.tuple$002ep$002e0, i64 %n.tuple$002ep$002e0)
  br i1 %w.6, label %enum.ok0, label %enum.bad0
enum.bad0:
  call void @pruv_panic_repr(i64 %w.5, ptr @.str.14)
  unreachable
enum.ok0:
  %r = call i1 @read_flag__pruv_body(ptr %tuple.p)
  %rz = zext i1 %r to i64
  ret i64 %rz
}

define i64 @pruv_abi_read_flag__typed(ptr %a.p) alwaysinline {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_6_string_4_bool zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load i64, ptr %w.4
  %w.6 = icmp ule i64 %w.5, 1
  %w.7 = icmp ne i64 %w.5, 0
  %w.8 = insertvalue %pruv_t_Pruv__tup_6_string_4_bool %w.3, i1 %w.7, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_6_string_4_bool
  store %pruv_t_Pruv__tup_6_string_4_bool %w.8, ptr %tuple.p
  %v.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %d.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 0
  %n.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 1
  call void @pruv_check_utf8(ptr %d.tuple$002ep$002e0, i64 %n.tuple$002ep$002e0)
  br i1 %w.6, label %enum.ok0, label %enum.bad0
enum.bad0:
  call void @pruv_panic_repr(i64 %w.5, ptr @.str.14)
  unreachable
enum.ok0:
  %r = call i1 @read_flag__pruv_body(ptr %tuple.p)
  %rz = zext i1 %r to i64
  ret i64 %rz
}

define internal i64 @inspect__pruv_body(ptr noalias nocapture readonly %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string, ptr %p.p
  %t2 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %t1, 1
  %t3 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %t2, 1
  br i1 %t3, label %rhs.1, label %endsc.2
rhs.1:
  %t4 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %t1, 0
  %t5 = extractvalue %pruv_t_Coords %t4, 0
  %t6 = icmp eq i64 %t5, 31
  br label %endsc.2
endsc.2:
  %t7 = phi i1 [ false, %start ], [ %t6, %rhs.1 ]
  br i1 %t7, label %rhs.3, label %endsc.4
rhs.3:
  %t8 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %t1, 0
  %t9 = extractvalue %pruv_t_Coords %t8, 1
  %t10 = icmp eq i64 %t9, -7
  br label %endsc.4
endsc.4:
  %t11 = phi i1 [ false, %endsc.2 ], [ %t10, %rhs.3 ]
  br i1 %t11, label %rhs.5, label %endsc.6
rhs.5:
  %t12 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %t1, 1
  %t13 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %t12, 0
  %t14 = icmp eq i64 %t13, 23
  br label %endsc.6
endsc.6:
  %t15 = phi i1 [ false, %endsc.4 ], [ %t14, %rhs.5 ]
  br i1 %t15, label %then.7, label %endif.8
then.7:
  %t16 = getelementptr inbounds %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string, ptr %p.p, i32 0, i32 2
  %t17 = load { ptr, i64, i64 }, ptr %t16
  %t18 = extractvalue { ptr, i64, i64 } %t17, 1
  ret i64 %t18
endif.8:
  ret i64 -1
}

define i64 @pruv_abi_inspect(ptr %a.p) {
entry:
  %a.tuple$002ep$002e4 = getelementptr i64, ptr %a.p, i64 4
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e4, i64 1, i64 1)
  %owned.tuple$002ep$002e4 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e4
  %owned.tuple$002ep$002e4.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e4, 0
  %owned.tuple$002ep$002e4.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e4, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = insertvalue %pruv_t_Coords zeroinitializer, i64 %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 1
  %w.5 = load i64, ptr %w.4
  %w.6 = insertvalue %pruv_t_Coords %w.3, i64 %w.5, 1
  %w.7 = insertvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string zeroinitializer, %pruv_t_Coords %w.6, 0
  %w.8 = getelementptr inbounds i64, ptr %a.p, i64 2
  %w.9 = load i64, ptr %w.8
  %w.10 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool zeroinitializer, i64 %w.9, 0
  %w.11 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.12 = load i64, ptr %w.11
  %w.13 = icmp ule i64 %w.12, 1
  %w.14 = icmp ne i64 %w.12, 0
  %w.15 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.10, i1 %w.14, 1
  %w.16 = insertvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %w.7, %pruv_t_Pruv__tup_3_i64_4_bool %w.15, 1
  %w.17 = getelementptr inbounds i64, ptr %a.p, i64 4
  %w.18 = load { ptr, i64, i64 }, ptr %w.17
  %w.19 = insertvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %w.16, { ptr, i64, i64 } %w.18, 2
  %tuple.p = alloca %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string
  store %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %w.19, ptr %tuple.p
  %v.tuple$002ep$002e4 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e4
  %d.tuple$002ep$002e4 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e4, 0
  %n.tuple$002ep$002e4 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e4, 1
  call void @pruv_check_utf8(ptr %d.tuple$002ep$002e4, i64 %n.tuple$002ep$002e4)
  br i1 %w.13, label %enum.ok0, label %enum.bad0
enum.bad0:
  call void @pruv_panic_repr(i64 %w.12, ptr @.str.14)
  unreachable
enum.ok0:
  %r = call i64 @inspect__pruv_body(ptr %tuple.p)
  ret i64 %r
}

define i64 @pruv_abi_inspect__typed(ptr %a.p) alwaysinline {
entry:
  %a.tuple$002ep$002e4 = getelementptr i64, ptr %a.p, i64 4
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e4, i64 1, i64 1)
  %owned.tuple$002ep$002e4 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e4
  %owned.tuple$002ep$002e4.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e4, 0
  %owned.tuple$002ep$002e4.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e4, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = insertvalue %pruv_t_Coords zeroinitializer, i64 %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 1
  %w.5 = load i64, ptr %w.4
  %w.6 = insertvalue %pruv_t_Coords %w.3, i64 %w.5, 1
  %w.7 = insertvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string zeroinitializer, %pruv_t_Coords %w.6, 0
  %w.8 = getelementptr inbounds i64, ptr %a.p, i64 2
  %w.9 = load i64, ptr %w.8
  %w.10 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool zeroinitializer, i64 %w.9, 0
  %w.11 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.12 = load i64, ptr %w.11
  %w.13 = icmp ule i64 %w.12, 1
  %w.14 = icmp ne i64 %w.12, 0
  %w.15 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.10, i1 %w.14, 1
  %w.16 = insertvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %w.7, %pruv_t_Pruv__tup_3_i64_4_bool %w.15, 1
  %w.17 = getelementptr inbounds i64, ptr %a.p, i64 4
  %w.18 = load { ptr, i64, i64 }, ptr %w.17
  %w.19 = insertvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %w.16, { ptr, i64, i64 } %w.18, 2
  %tuple.p = alloca %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string
  store %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %w.19, ptr %tuple.p
  %v.tuple$002ep$002e4 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e4
  %d.tuple$002ep$002e4 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e4, 0
  %n.tuple$002ep$002e4 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e4, 1
  call void @pruv_check_utf8(ptr %d.tuple$002ep$002e4, i64 %n.tuple$002ep$002e4)
  br i1 %w.13, label %enum.ok0, label %enum.bad0
enum.bad0:
  call void @pruv_panic_repr(i64 %w.12, ptr @.str.14)
  unreachable
enum.ok0:
  %r = call i64 @inspect__pruv_body(ptr %tuple.p)
  ret i64 %r
}

define internal void @make_mixed__pruv_body(ptr %out) alwaysinline {
entry:
  br label %start
start:
  %t1 = insertvalue %pruv_t_Coords zeroinitializer, i64 -12, 0
  %t2 = insertvalue %pruv_t_Coords %t1, i64 44, 1
  %t3 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool zeroinitializer, i64 19, 0
  %t4 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool %t3, i1 false, 1
  %t5 = icmp ule i64 3, 1099511627776
  br i1 %t5, label %ok.1, label %fail.2
fail.2:
  call void @pruv_handoff_cleanup()
  call void @pruv_string_stop(ptr @.str.9, i32 64)
  unreachable
ok.1:
  %t6 = call ptr @pruv_copy_v2(ptr @.str.15, i64 3, i64 1, i64 1)
  %t7 = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %t6, 0
  %t8 = insertvalue { ptr, i64, i64 } %t7, i64 3, 1
  %t9 = insertvalue { ptr, i64, i64 } %t8, i64 3, 2
  %t10 = insertvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string zeroinitializer, %pruv_t_Coords %t2, 0
  %t11 = insertvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %t10, %pruv_t_Pruv__tup_3_i64_4_bool %t4, 1
  %t12 = insertvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %t11, { ptr, i64, i64 } %t9, 2
  store %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %t12, ptr %out
  ret void
}

define void @pruv_abi_make_mixed(ptr %out) {
entry:
  %result.buf = alloca %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string
  call void @make_mixed__pruv_body(ptr %result.buf)
  %r = load %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string, ptr %result.buf
  %w.1 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %r, 0
  %w.2 = extractvalue %pruv_t_Coords %w.1, 0
  %w.3 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.2, ptr %w.3
  %w.4 = extractvalue %pruv_t_Coords %w.1, 1
  %w.5 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.4, ptr %w.5
  %w.6 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %r, 1
  %w.7 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.6, 0
  %w.8 = getelementptr inbounds i64, ptr %out, i64 2
  store i64 %w.7, ptr %w.8
  %w.9 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.6, 1
  %w.10 = zext i1 %w.9 to i64
  %w.11 = getelementptr inbounds i64, ptr %out, i64 3
  store i64 %w.10, ptr %w.11
  %w.12 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %r, 2
  %w.13 = getelementptr inbounds i64, ptr %out, i64 4
  store { ptr, i64, i64 } %w.12, ptr %w.13
  ret void
}

define void @pruv_abi_make_mixed__typed(ptr %out) alwaysinline {
entry:
  %result.buf = alloca %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string
  call void @make_mixed__pruv_body(ptr %result.buf)
  %r = load %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string, ptr %result.buf
  %w.1 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %r, 0
  %w.2 = extractvalue %pruv_t_Coords %w.1, 0
  %w.3 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.2, ptr %w.3
  %w.4 = extractvalue %pruv_t_Coords %w.1, 1
  %w.5 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.4, ptr %w.5
  %w.6 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %r, 1
  %w.7 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.6, 0
  %w.8 = getelementptr inbounds i64, ptr %out, i64 2
  store i64 %w.7, ptr %w.8
  %w.9 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.6, 1
  %w.10 = zext i1 %w.9 to i64
  %w.11 = getelementptr inbounds i64, ptr %out, i64 3
  store i64 %w.10, ptr %w.11
  %w.12 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %r, 2
  %w.13 = getelementptr inbounds i64, ptr %out, i64 4
  store { ptr, i64, i64 } %w.12, ptr %w.13
  ret void
}

define internal i64 @cross__pruv_body(ptr %p.p, ptr nocapture readonly %p.other) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.other
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  call void @pruv_drop__Pruv__tup_9_array__u8_10_vec_li64_r(ptr %p.p)
  ret i64 %t2
}

define i64 @pruv_abi_cross(ptr %a.p, ptr %a.other) {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.other, i64 1, i64 1)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %owned.other = load { ptr, i64, i64 }, ptr %a.other
  %owned.other.data = extractvalue { ptr, i64, i64 } %owned.other, 0
  %owned.other.cap = extractvalue { ptr, i64, i64 } %owned.other, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r
  store %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.6, ptr %tuple.p
  %v.other = load { ptr, i64, i64 }, ptr %a.other
  %d.other = extractvalue { ptr, i64, i64 } %v.other, 0
  %n.other = extractvalue { ptr, i64, i64 } %v.other, 1
  call void @pruv_check_utf8(ptr %d.other, i64 %n.other)
  %ov.0 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8)
  %ov.2 = call i1 @pruv_overlap(ptr %a.other, i64 24, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %a.other, i64 24, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8)
  %ov.4 = call i1 @pruv_overlap(ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8)
  %ov.5 = call i1 @pruv_overlap(ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1, ptr %owned.other.data, i64 %owned.other.cap, i64 1)
  %ov.6 = call i1 @pruv_overlap(ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8, ptr %owned.other.data, i64 %owned.other.cap, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  %ov.or.5 = or i1 %ov.or.4, %ov.5
  %ov.or.6 = or i1 %ov.or.5, %ov.6
  br i1 %ov.or.6, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.16, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e0, ptr %a.tuple$002ep$002e0, i64 1)
  %handoff.slot.tuple$002ep$002e3 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e3, ptr %a.tuple$002ep$002e3, i64 8)
  %r = call i64 @cross__pruv_body(ptr %tuple.p, ptr %a.other)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define i64 @pruv_abi_cross__typed(ptr %a.p, ptr %a.other) alwaysinline {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.other, i64 1, i64 1)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %owned.other = load { ptr, i64, i64 }, ptr %a.other
  %owned.other.data = extractvalue { ptr, i64, i64 } %owned.other, 0
  %owned.other.cap = extractvalue { ptr, i64, i64 } %owned.other, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r
  store %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %w.6, ptr %tuple.p
  %v.other = load { ptr, i64, i64 }, ptr %a.other
  %d.other = extractvalue { ptr, i64, i64 } %v.other, 0
  %n.other = extractvalue { ptr, i64, i64 } %v.other, 1
  call void @pruv_check_utf8(ptr %d.other, i64 %n.other)
  %ov.0 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8)
  %ov.2 = call i1 @pruv_overlap(ptr %a.other, i64 24, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %a.other, i64 24, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8)
  %ov.4 = call i1 @pruv_overlap(ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8)
  %ov.5 = call i1 @pruv_overlap(ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1, ptr %owned.other.data, i64 %owned.other.cap, i64 1)
  %ov.6 = call i1 @pruv_overlap(ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 8, ptr %owned.other.data, i64 %owned.other.cap, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  %ov.or.5 = or i1 %ov.or.4, %ov.5
  %ov.or.6 = or i1 %ov.or.5, %ov.6
  br i1 %ov.or.6, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.16, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e0, ptr %a.tuple$002ep$002e0, i64 1)
  %handoff.slot.tuple$002ep$002e3 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e3, ptr %a.tuple$002ep$002e3, i64 8)
  %r = call i64 @cross__pruv_body(ptr %tuple.p, ptr %a.other)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define internal i64 @two_rows__pruv_body(ptr %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r, ptr %p.p
  %t2 = getelementptr inbounds %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r, ptr %p.p, i32 0, i32 0
  %t3 = load { ptr, i64, i64 }, ptr %t2
  %t4 = extractvalue { ptr, i64, i64 } %t3, 1
  call void @pruv_drop__Pruv__tup_10_vec_lRow_r_10_vec_lRow_r(ptr %p.p)
  ret i64 %t4
}

define i64 @pruv_abi_two_rows(ptr %a.p) {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 32, i64 8)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 32, i64 8)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %d.descriptors.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.descriptors.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.descriptors.tuple$002ep$002e0 = load i64, ptr %np.descriptors.tuple$002ep$002e0
  br label %scan.start.descriptors.tuple$002ep$002e0
  scan.start.descriptors.tuple$002ep$002e0:
  br label %scan.descriptors.tuple$002ep$002e0
  scan.descriptors.tuple$002ep$002e0:
  %i.descriptors.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.descriptors.tuple$002ep$002e0 ], [ %next.descriptors.tuple$002ep$002e0, %item.descriptors.tuple$002ep$002e0 ]
  %end.descriptors.tuple$002ep$002e0 = icmp eq i64 %i.descriptors.tuple$002ep$002e0, %n.descriptors.tuple$002ep$002e0
  br i1 %end.descriptors.tuple$002ep$002e0, label %done.descriptors.tuple$002ep$002e0, label %item.descriptors.tuple$002ep$002e0
  item.descriptors.tuple$002ep$002e0:
  %field.descriptors.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e0, i64 %i.descriptors.tuple$002ep$002e0, i32 0
  %field.descriptors.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e0, i64 %i.descriptors.tuple$002ep$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.descriptors.tuple$002ep$002e0.1, i64 1, i64 1)
  %next.descriptors.tuple$002ep$002e0 = add i64 %i.descriptors.tuple$002ep$002e0, 1
  br label %scan.descriptors.tuple$002ep$002e0
  done.descriptors.tuple$002ep$002e0:
  %d.descriptors.tuple$002ep$002e3 = load ptr, ptr %a.tuple$002ep$002e3
  %np.descriptors.tuple$002ep$002e3 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3, i32 0, i32 1
  %n.descriptors.tuple$002ep$002e3 = load i64, ptr %np.descriptors.tuple$002ep$002e3
  br label %scan.start.descriptors.tuple$002ep$002e3
  scan.start.descriptors.tuple$002ep$002e3:
  br label %scan.descriptors.tuple$002ep$002e3
  scan.descriptors.tuple$002ep$002e3:
  %i.descriptors.tuple$002ep$002e3 = phi i64 [ 0, %scan.start.descriptors.tuple$002ep$002e3 ], [ %next.descriptors.tuple$002ep$002e3, %item.descriptors.tuple$002ep$002e3 ]
  %end.descriptors.tuple$002ep$002e3 = icmp eq i64 %i.descriptors.tuple$002ep$002e3, %n.descriptors.tuple$002ep$002e3
  br i1 %end.descriptors.tuple$002ep$002e3, label %done.descriptors.tuple$002ep$002e3, label %item.descriptors.tuple$002ep$002e3
  item.descriptors.tuple$002ep$002e3:
  %field.descriptors.tuple$002ep$002e3.0 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e3, i64 %i.descriptors.tuple$002ep$002e3, i32 0
  %field.descriptors.tuple$002ep$002e3.1 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e3, i64 %i.descriptors.tuple$002ep$002e3, i32 1
  call void @pruv_owned_check_v1(ptr %field.descriptors.tuple$002ep$002e3.1, i64 1, i64 1)
  %next.descriptors.tuple$002ep$002e3 = add i64 %i.descriptors.tuple$002ep$002e3, 1
  br label %scan.descriptors.tuple$002ep$002e3
  done.descriptors.tuple$002ep$002e3:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r
  store %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r %w.6, ptr %tuple.p
  %d.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.tuple$002ep$002e0 = load i64, ptr %np.tuple$002ep$002e0
  br label %scan.start.tuple$002ep$002e0
  scan.start.tuple$002ep$002e0:
  br label %scan.tuple$002ep$002e0
  scan.tuple$002ep$002e0:
  %i.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.tuple$002ep$002e0 ], [ %next.tuple$002ep$002e0, %item.tuple$002ep$002e0 ]
  %end.tuple$002ep$002e0 = icmp eq i64 %i.tuple$002ep$002e0, %n.tuple$002ep$002e0
  br i1 %end.tuple$002ep$002e0, label %done.tuple$002ep$002e0, label %item.tuple$002ep$002e0
  item.tuple$002ep$002e0:
  %field.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e0, i64 %i.tuple$002ep$002e0, i32 0
  call void @pruv_check_bool(ptr %field.tuple$002ep$002e0.0, i64 1)
  %field.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e0, i64 %i.tuple$002ep$002e0, i32 1
  %field.tuple$002ep$002e0.1.v = load { ptr, i64, i64 }, ptr %field.tuple$002ep$002e0.1
  %field.tuple$002ep$002e0.1.d = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e0.1.v, 0
  %field.tuple$002ep$002e0.1.n = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.tuple$002ep$002e0.1.d, i64 %field.tuple$002ep$002e0.1.n)
  %next.tuple$002ep$002e0 = add i64 %i.tuple$002ep$002e0, 1
  br label %scan.tuple$002ep$002e0
  done.tuple$002ep$002e0:
  %d.tuple$002ep$002e3 = load ptr, ptr %a.tuple$002ep$002e3
  %np.tuple$002ep$002e3 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3, i32 0, i32 1
  %n.tuple$002ep$002e3 = load i64, ptr %np.tuple$002ep$002e3
  br label %scan.start.tuple$002ep$002e3
  scan.start.tuple$002ep$002e3:
  br label %scan.tuple$002ep$002e3
  scan.tuple$002ep$002e3:
  %i.tuple$002ep$002e3 = phi i64 [ 0, %scan.start.tuple$002ep$002e3 ], [ %next.tuple$002ep$002e3, %item.tuple$002ep$002e3 ]
  %end.tuple$002ep$002e3 = icmp eq i64 %i.tuple$002ep$002e3, %n.tuple$002ep$002e3
  br i1 %end.tuple$002ep$002e3, label %done.tuple$002ep$002e3, label %item.tuple$002ep$002e3
  item.tuple$002ep$002e3:
  %field.tuple$002ep$002e3.0 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e3, i64 %i.tuple$002ep$002e3, i32 0
  call void @pruv_check_bool(ptr %field.tuple$002ep$002e3.0, i64 1)
  %field.tuple$002ep$002e3.1 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e3, i64 %i.tuple$002ep$002e3, i32 1
  %field.tuple$002ep$002e3.1.v = load { ptr, i64, i64 }, ptr %field.tuple$002ep$002e3.1
  %field.tuple$002ep$002e3.1.d = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e3.1.v, 0
  %field.tuple$002ep$002e3.1.n = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e3.1.v, 1
  call void @pruv_check_utf8(ptr %field.tuple$002ep$002e3.1.d, i64 %field.tuple$002ep$002e3.1.n)
  %next.tuple$002ep$002e3 = add i64 %i.tuple$002ep$002e3, 1
  br label %scan.tuple$002ep$002e3
  done.tuple$002ep$002e3:
  %d.overlap.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.overlap.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.overlap.tuple$002ep$002e0 = load i64, ptr %np.overlap.tuple$002ep$002e0
  br label %scan.start.overlap.tuple$002ep$002e0
  scan.start.overlap.tuple$002ep$002e0:
  br label %scan.overlap.tuple$002ep$002e0
  scan.overlap.tuple$002ep$002e0:
  %i.overlap.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.overlap.tuple$002ep$002e0 ], [ %next.overlap.tuple$002ep$002e0, %latch.overlap.tuple$002ep$002e0 ]
  %end.overlap.tuple$002ep$002e0 = icmp eq i64 %i.overlap.tuple$002ep$002e0, %n.overlap.tuple$002ep$002e0
  br i1 %end.overlap.tuple$002ep$002e0, label %done.overlap.tuple$002ep$002e0, label %item.overlap.tuple$002ep$002e0
  item.overlap.tuple$002ep$002e0:
  %field.overlap.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.overlap.tuple$002ep$002e0, i64 %i.overlap.tuple$002ep$002e0, i32 0
  %field.overlap.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.overlap.tuple$002ep$002e0, i64 %i.overlap.tuple$002ep$002e0, i32 1
  %field.overlap.tuple$002ep$002e0.1.ov = load { ptr, i64, i64 }, ptr %field.overlap.tuple$002ep$002e0.1
  %field.overlap.tuple$002ep$002e0.1.od = extractvalue { ptr, i64, i64 } %field.overlap.tuple$002ep$002e0.1.ov, 0
  %field.overlap.tuple$002ep$002e0.1.oc = extractvalue { ptr, i64, i64 } %field.overlap.tuple$002ep$002e0.1.ov, 2
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.base = load ptr, ptr %a.tuple$002ep$002e3
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.np = getelementptr i64, ptr %a.tuple$002ep$002e3, i64 1
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.n = load i64, ptr %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.np
  br label %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.start
  nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.start:
  br label %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.loop
  nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.loop:
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.i = phi i64 [ 0, %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.start ], [ %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.next, %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.ok ]
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.end = icmp eq i64 %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.i, %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.n
  br i1 %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.end, label %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.done, label %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.item
  nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.item:
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.field = getelementptr %pruv_t_Row, ptr %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.base, i64 %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.i, i32 1
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.data = load ptr, ptr %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.field
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.cp = getelementptr i64, ptr %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.field, i64 2
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.cap = load i64, ptr %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.cp
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.hit = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e0.1.od, i64 %field.overlap.tuple$002ep$002e0.1.oc, i64 1, ptr %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.data, i64 %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.cap, i64 1)
  br i1 %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.hit, label %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.bad, label %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.ok
  nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.bad:
  call void @pruv_panic_requires(ptr @.str.17, ptr @.str.5)
  unreachable
  nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.ok:
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.next = add i64 %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.i, 1
  br label %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.loop
  nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.done:
  %ovf.overlap.tuple$002ep$002e0.1.0 = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e0.1.od, i64 %field.overlap.tuple$002ep$002e0.1.oc, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32)
  br i1 %ovf.overlap.tuple$002ep$002e0.1.0, label %ovf.overlap.tuple$002ep$002e0.1.0.bad, label %ovf.overlap.tuple$002ep$002e0.1.0.ok
  ovf.overlap.tuple$002ep$002e0.1.0.bad:
  call void @pruv_panic_requires(ptr @.str.17, ptr @.str.5)
  unreachable
  ovf.overlap.tuple$002ep$002e0.1.0.ok:
  %ovf.overlap.tuple$002ep$002e0.1.1 = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e0.1.od, i64 %field.overlap.tuple$002ep$002e0.1.oc, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 32)
  br i1 %ovf.overlap.tuple$002ep$002e0.1.1, label %ovf.overlap.tuple$002ep$002e0.1.1.bad, label %ovf.overlap.tuple$002ep$002e0.1.1.ok
  ovf.overlap.tuple$002ep$002e0.1.1.bad:
  call void @pruv_panic_requires(ptr @.str.17, ptr @.str.5)
  unreachable
  ovf.overlap.tuple$002ep$002e0.1.1.ok:
  br label %latch.overlap.tuple$002ep$002e0
  latch.overlap.tuple$002ep$002e0:
  %next.overlap.tuple$002ep$002e0 = add i64 %i.overlap.tuple$002ep$002e0, 1
  br label %scan.overlap.tuple$002ep$002e0
  done.overlap.tuple$002ep$002e0:
  %d.overlap.tuple$002ep$002e3 = load ptr, ptr %a.tuple$002ep$002e3
  %np.overlap.tuple$002ep$002e3 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3, i32 0, i32 1
  %n.overlap.tuple$002ep$002e3 = load i64, ptr %np.overlap.tuple$002ep$002e3
  br label %scan.start.overlap.tuple$002ep$002e3
  scan.start.overlap.tuple$002ep$002e3:
  br label %scan.overlap.tuple$002ep$002e3
  scan.overlap.tuple$002ep$002e3:
  %i.overlap.tuple$002ep$002e3 = phi i64 [ 0, %scan.start.overlap.tuple$002ep$002e3 ], [ %next.overlap.tuple$002ep$002e3, %latch.overlap.tuple$002ep$002e3 ]
  %end.overlap.tuple$002ep$002e3 = icmp eq i64 %i.overlap.tuple$002ep$002e3, %n.overlap.tuple$002ep$002e3
  br i1 %end.overlap.tuple$002ep$002e3, label %done.overlap.tuple$002ep$002e3, label %item.overlap.tuple$002ep$002e3
  item.overlap.tuple$002ep$002e3:
  %field.overlap.tuple$002ep$002e3.0 = getelementptr %pruv_t_Row, ptr %d.overlap.tuple$002ep$002e3, i64 %i.overlap.tuple$002ep$002e3, i32 0
  %field.overlap.tuple$002ep$002e3.1 = getelementptr %pruv_t_Row, ptr %d.overlap.tuple$002ep$002e3, i64 %i.overlap.tuple$002ep$002e3, i32 1
  %field.overlap.tuple$002ep$002e3.1.ov = load { ptr, i64, i64 }, ptr %field.overlap.tuple$002ep$002e3.1
  %field.overlap.tuple$002ep$002e3.1.od = extractvalue { ptr, i64, i64 } %field.overlap.tuple$002ep$002e3.1.ov, 0
  %field.overlap.tuple$002ep$002e3.1.oc = extractvalue { ptr, i64, i64 } %field.overlap.tuple$002ep$002e3.1.ov, 2
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.base = load ptr, ptr %a.tuple$002ep$002e0
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.np = getelementptr i64, ptr %a.tuple$002ep$002e0, i64 1
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.n = load i64, ptr %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.np
  br label %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.start
  nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.start:
  br label %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.loop
  nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.loop:
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.i = phi i64 [ 0, %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.start ], [ %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.next, %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.ok ]
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.end = icmp eq i64 %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.i, %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.n
  br i1 %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.end, label %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.done, label %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.item
  nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.item:
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.field = getelementptr %pruv_t_Row, ptr %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.base, i64 %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.i, i32 1
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.data = load ptr, ptr %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.field
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.cp = getelementptr i64, ptr %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.field, i64 2
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.cap = load i64, ptr %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.cp
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.hit = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e3.1.od, i64 %field.overlap.tuple$002ep$002e3.1.oc, i64 1, ptr %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.data, i64 %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.cap, i64 1)
  br i1 %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.hit, label %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.bad, label %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.ok
  nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.bad:
  call void @pruv_panic_requires(ptr @.str.17, ptr @.str.5)
  unreachable
  nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.ok:
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.next = add i64 %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.i, 1
  br label %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.loop
  nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.done:
  %ovf.overlap.tuple$002ep$002e3.1.0 = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e3.1.od, i64 %field.overlap.tuple$002ep$002e3.1.oc, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32)
  br i1 %ovf.overlap.tuple$002ep$002e3.1.0, label %ovf.overlap.tuple$002ep$002e3.1.0.bad, label %ovf.overlap.tuple$002ep$002e3.1.0.ok
  ovf.overlap.tuple$002ep$002e3.1.0.bad:
  call void @pruv_panic_requires(ptr @.str.17, ptr @.str.5)
  unreachable
  ovf.overlap.tuple$002ep$002e3.1.0.ok:
  %ovf.overlap.tuple$002ep$002e3.1.1 = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e3.1.od, i64 %field.overlap.tuple$002ep$002e3.1.oc, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 32)
  br i1 %ovf.overlap.tuple$002ep$002e3.1.1, label %ovf.overlap.tuple$002ep$002e3.1.1.bad, label %ovf.overlap.tuple$002ep$002e3.1.1.ok
  ovf.overlap.tuple$002ep$002e3.1.1.bad:
  call void @pruv_panic_requires(ptr @.str.17, ptr @.str.5)
  unreachable
  ovf.overlap.tuple$002ep$002e3.1.1.ok:
  br label %latch.overlap.tuple$002ep$002e3
  latch.overlap.tuple$002ep$002e3:
  %next.overlap.tuple$002ep$002e3 = add i64 %i.overlap.tuple$002ep$002e3, 1
  br label %scan.overlap.tuple$002ep$002e3
  done.overlap.tuple$002ep$002e3:
  %ov.0 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32)
  %ov.1 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 32)
  %ov.2 = call i1 @pruv_overlap(ptr null, i64 0, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32)
  %ov.3 = call i1 @pruv_overlap(ptr null, i64 0, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 32)
  %ov.4 = call i1 @pruv_overlap(ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 32)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  br i1 %ov.or.4, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.17, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e0 = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.tuple$002ep$002e0, ptr %a.tuple$002ep$002e0, i64 32, ptr @pruv_vdrop__Row)
  %handoff.slot.tuple$002ep$002e3 = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.tuple$002ep$002e3, ptr %a.tuple$002ep$002e3, i64 32, ptr @pruv_vdrop__Row)
  %r = call i64 @two_rows__pruv_body(ptr %tuple.p)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define i64 @pruv_abi_two_rows__typed(ptr %a.p) alwaysinline {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %a.tuple$002ep$002e3 = getelementptr i64, ptr %a.p, i64 3
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 32, i64 8)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e3, i64 32, i64 8)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %owned.tuple$002ep$002e3 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3
  %owned.tuple$002ep$002e3.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 0
  %owned.tuple$002ep$002e3.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e3, 2
  %d.descriptors.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.descriptors.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.descriptors.tuple$002ep$002e0 = load i64, ptr %np.descriptors.tuple$002ep$002e0
  br label %scan.start.descriptors.tuple$002ep$002e0
  scan.start.descriptors.tuple$002ep$002e0:
  br label %scan.descriptors.tuple$002ep$002e0
  scan.descriptors.tuple$002ep$002e0:
  %i.descriptors.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.descriptors.tuple$002ep$002e0 ], [ %next.descriptors.tuple$002ep$002e0, %item.descriptors.tuple$002ep$002e0 ]
  %end.descriptors.tuple$002ep$002e0 = icmp eq i64 %i.descriptors.tuple$002ep$002e0, %n.descriptors.tuple$002ep$002e0
  br i1 %end.descriptors.tuple$002ep$002e0, label %done.descriptors.tuple$002ep$002e0, label %item.descriptors.tuple$002ep$002e0
  item.descriptors.tuple$002ep$002e0:
  %field.descriptors.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e0, i64 %i.descriptors.tuple$002ep$002e0, i32 0
  %field.descriptors.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e0, i64 %i.descriptors.tuple$002ep$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.descriptors.tuple$002ep$002e0.1, i64 1, i64 1)
  %next.descriptors.tuple$002ep$002e0 = add i64 %i.descriptors.tuple$002ep$002e0, 1
  br label %scan.descriptors.tuple$002ep$002e0
  done.descriptors.tuple$002ep$002e0:
  %d.descriptors.tuple$002ep$002e3 = load ptr, ptr %a.tuple$002ep$002e3
  %np.descriptors.tuple$002ep$002e3 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3, i32 0, i32 1
  %n.descriptors.tuple$002ep$002e3 = load i64, ptr %np.descriptors.tuple$002ep$002e3
  br label %scan.start.descriptors.tuple$002ep$002e3
  scan.start.descriptors.tuple$002ep$002e3:
  br label %scan.descriptors.tuple$002ep$002e3
  scan.descriptors.tuple$002ep$002e3:
  %i.descriptors.tuple$002ep$002e3 = phi i64 [ 0, %scan.start.descriptors.tuple$002ep$002e3 ], [ %next.descriptors.tuple$002ep$002e3, %item.descriptors.tuple$002ep$002e3 ]
  %end.descriptors.tuple$002ep$002e3 = icmp eq i64 %i.descriptors.tuple$002ep$002e3, %n.descriptors.tuple$002ep$002e3
  br i1 %end.descriptors.tuple$002ep$002e3, label %done.descriptors.tuple$002ep$002e3, label %item.descriptors.tuple$002ep$002e3
  item.descriptors.tuple$002ep$002e3:
  %field.descriptors.tuple$002ep$002e3.0 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e3, i64 %i.descriptors.tuple$002ep$002e3, i32 0
  %field.descriptors.tuple$002ep$002e3.1 = getelementptr %pruv_t_Row, ptr %d.descriptors.tuple$002ep$002e3, i64 %i.descriptors.tuple$002ep$002e3, i32 1
  call void @pruv_owned_check_v1(ptr %field.descriptors.tuple$002ep$002e3.1, i64 1, i64 1)
  %next.descriptors.tuple$002ep$002e3 = add i64 %i.descriptors.tuple$002ep$002e3, 1
  br label %scan.descriptors.tuple$002ep$002e3
  done.descriptors.tuple$002ep$002e3:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load { ptr, i64, i64 }, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r %w.3, { ptr, i64, i64 } %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r
  store %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r %w.6, ptr %tuple.p
  %d.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.tuple$002ep$002e0 = load i64, ptr %np.tuple$002ep$002e0
  br label %scan.start.tuple$002ep$002e0
  scan.start.tuple$002ep$002e0:
  br label %scan.tuple$002ep$002e0
  scan.tuple$002ep$002e0:
  %i.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.tuple$002ep$002e0 ], [ %next.tuple$002ep$002e0, %item.tuple$002ep$002e0 ]
  %end.tuple$002ep$002e0 = icmp eq i64 %i.tuple$002ep$002e0, %n.tuple$002ep$002e0
  br i1 %end.tuple$002ep$002e0, label %done.tuple$002ep$002e0, label %item.tuple$002ep$002e0
  item.tuple$002ep$002e0:
  %field.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e0, i64 %i.tuple$002ep$002e0, i32 0
  call void @pruv_check_bool(ptr %field.tuple$002ep$002e0.0, i64 1)
  %field.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e0, i64 %i.tuple$002ep$002e0, i32 1
  %field.tuple$002ep$002e0.1.v = load { ptr, i64, i64 }, ptr %field.tuple$002ep$002e0.1
  %field.tuple$002ep$002e0.1.d = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e0.1.v, 0
  %field.tuple$002ep$002e0.1.n = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.tuple$002ep$002e0.1.d, i64 %field.tuple$002ep$002e0.1.n)
  %next.tuple$002ep$002e0 = add i64 %i.tuple$002ep$002e0, 1
  br label %scan.tuple$002ep$002e0
  done.tuple$002ep$002e0:
  %d.tuple$002ep$002e3 = load ptr, ptr %a.tuple$002ep$002e3
  %np.tuple$002ep$002e3 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3, i32 0, i32 1
  %n.tuple$002ep$002e3 = load i64, ptr %np.tuple$002ep$002e3
  br label %scan.start.tuple$002ep$002e3
  scan.start.tuple$002ep$002e3:
  br label %scan.tuple$002ep$002e3
  scan.tuple$002ep$002e3:
  %i.tuple$002ep$002e3 = phi i64 [ 0, %scan.start.tuple$002ep$002e3 ], [ %next.tuple$002ep$002e3, %item.tuple$002ep$002e3 ]
  %end.tuple$002ep$002e3 = icmp eq i64 %i.tuple$002ep$002e3, %n.tuple$002ep$002e3
  br i1 %end.tuple$002ep$002e3, label %done.tuple$002ep$002e3, label %item.tuple$002ep$002e3
  item.tuple$002ep$002e3:
  %field.tuple$002ep$002e3.0 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e3, i64 %i.tuple$002ep$002e3, i32 0
  call void @pruv_check_bool(ptr %field.tuple$002ep$002e3.0, i64 1)
  %field.tuple$002ep$002e3.1 = getelementptr %pruv_t_Row, ptr %d.tuple$002ep$002e3, i64 %i.tuple$002ep$002e3, i32 1
  %field.tuple$002ep$002e3.1.v = load { ptr, i64, i64 }, ptr %field.tuple$002ep$002e3.1
  %field.tuple$002ep$002e3.1.d = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e3.1.v, 0
  %field.tuple$002ep$002e3.1.n = extractvalue { ptr, i64, i64 } %field.tuple$002ep$002e3.1.v, 1
  call void @pruv_check_utf8(ptr %field.tuple$002ep$002e3.1.d, i64 %field.tuple$002ep$002e3.1.n)
  %next.tuple$002ep$002e3 = add i64 %i.tuple$002ep$002e3, 1
  br label %scan.tuple$002ep$002e3
  done.tuple$002ep$002e3:
  %d.overlap.tuple$002ep$002e0 = load ptr, ptr %a.tuple$002ep$002e0
  %np.overlap.tuple$002ep$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0, i32 0, i32 1
  %n.overlap.tuple$002ep$002e0 = load i64, ptr %np.overlap.tuple$002ep$002e0
  br label %scan.start.overlap.tuple$002ep$002e0
  scan.start.overlap.tuple$002ep$002e0:
  br label %scan.overlap.tuple$002ep$002e0
  scan.overlap.tuple$002ep$002e0:
  %i.overlap.tuple$002ep$002e0 = phi i64 [ 0, %scan.start.overlap.tuple$002ep$002e0 ], [ %next.overlap.tuple$002ep$002e0, %latch.overlap.tuple$002ep$002e0 ]
  %end.overlap.tuple$002ep$002e0 = icmp eq i64 %i.overlap.tuple$002ep$002e0, %n.overlap.tuple$002ep$002e0
  br i1 %end.overlap.tuple$002ep$002e0, label %done.overlap.tuple$002ep$002e0, label %item.overlap.tuple$002ep$002e0
  item.overlap.tuple$002ep$002e0:
  %field.overlap.tuple$002ep$002e0.0 = getelementptr %pruv_t_Row, ptr %d.overlap.tuple$002ep$002e0, i64 %i.overlap.tuple$002ep$002e0, i32 0
  %field.overlap.tuple$002ep$002e0.1 = getelementptr %pruv_t_Row, ptr %d.overlap.tuple$002ep$002e0, i64 %i.overlap.tuple$002ep$002e0, i32 1
  %field.overlap.tuple$002ep$002e0.1.ov = load { ptr, i64, i64 }, ptr %field.overlap.tuple$002ep$002e0.1
  %field.overlap.tuple$002ep$002e0.1.od = extractvalue { ptr, i64, i64 } %field.overlap.tuple$002ep$002e0.1.ov, 0
  %field.overlap.tuple$002ep$002e0.1.oc = extractvalue { ptr, i64, i64 } %field.overlap.tuple$002ep$002e0.1.ov, 2
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.base = load ptr, ptr %a.tuple$002ep$002e3
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.np = getelementptr i64, ptr %a.tuple$002ep$002e3, i64 1
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.n = load i64, ptr %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.np
  br label %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.start
  nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.start:
  br label %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.loop
  nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.loop:
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.i = phi i64 [ 0, %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.start ], [ %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.next, %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.ok ]
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.end = icmp eq i64 %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.i, %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.n
  br i1 %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.end, label %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.done, label %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.item
  nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.item:
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.field = getelementptr %pruv_t_Row, ptr %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.base, i64 %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.i, i32 1
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.data = load ptr, ptr %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.field
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.cp = getelementptr i64, ptr %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.field, i64 2
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.cap = load i64, ptr %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.cp
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.hit = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e0.1.od, i64 %field.overlap.tuple$002ep$002e0.1.oc, i64 1, ptr %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.data, i64 %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.cap, i64 1)
  br i1 %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.hit, label %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.bad, label %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.ok
  nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.bad:
  call void @pruv_panic_requires(ptr @.str.17, ptr @.str.5)
  unreachable
  nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.ok:
  %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.next = add i64 %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.i, 1
  br label %nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.loop
  nested.overlap.tuple$002ep$002e0.1.tuple$002ep$002e3.1.done:
  %ovf.overlap.tuple$002ep$002e0.1.0 = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e0.1.od, i64 %field.overlap.tuple$002ep$002e0.1.oc, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32)
  br i1 %ovf.overlap.tuple$002ep$002e0.1.0, label %ovf.overlap.tuple$002ep$002e0.1.0.bad, label %ovf.overlap.tuple$002ep$002e0.1.0.ok
  ovf.overlap.tuple$002ep$002e0.1.0.bad:
  call void @pruv_panic_requires(ptr @.str.17, ptr @.str.5)
  unreachable
  ovf.overlap.tuple$002ep$002e0.1.0.ok:
  %ovf.overlap.tuple$002ep$002e0.1.1 = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e0.1.od, i64 %field.overlap.tuple$002ep$002e0.1.oc, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 32)
  br i1 %ovf.overlap.tuple$002ep$002e0.1.1, label %ovf.overlap.tuple$002ep$002e0.1.1.bad, label %ovf.overlap.tuple$002ep$002e0.1.1.ok
  ovf.overlap.tuple$002ep$002e0.1.1.bad:
  call void @pruv_panic_requires(ptr @.str.17, ptr @.str.5)
  unreachable
  ovf.overlap.tuple$002ep$002e0.1.1.ok:
  br label %latch.overlap.tuple$002ep$002e0
  latch.overlap.tuple$002ep$002e0:
  %next.overlap.tuple$002ep$002e0 = add i64 %i.overlap.tuple$002ep$002e0, 1
  br label %scan.overlap.tuple$002ep$002e0
  done.overlap.tuple$002ep$002e0:
  %d.overlap.tuple$002ep$002e3 = load ptr, ptr %a.tuple$002ep$002e3
  %np.overlap.tuple$002ep$002e3 = getelementptr { ptr, i64, i64 }, ptr %a.tuple$002ep$002e3, i32 0, i32 1
  %n.overlap.tuple$002ep$002e3 = load i64, ptr %np.overlap.tuple$002ep$002e3
  br label %scan.start.overlap.tuple$002ep$002e3
  scan.start.overlap.tuple$002ep$002e3:
  br label %scan.overlap.tuple$002ep$002e3
  scan.overlap.tuple$002ep$002e3:
  %i.overlap.tuple$002ep$002e3 = phi i64 [ 0, %scan.start.overlap.tuple$002ep$002e3 ], [ %next.overlap.tuple$002ep$002e3, %latch.overlap.tuple$002ep$002e3 ]
  %end.overlap.tuple$002ep$002e3 = icmp eq i64 %i.overlap.tuple$002ep$002e3, %n.overlap.tuple$002ep$002e3
  br i1 %end.overlap.tuple$002ep$002e3, label %done.overlap.tuple$002ep$002e3, label %item.overlap.tuple$002ep$002e3
  item.overlap.tuple$002ep$002e3:
  %field.overlap.tuple$002ep$002e3.0 = getelementptr %pruv_t_Row, ptr %d.overlap.tuple$002ep$002e3, i64 %i.overlap.tuple$002ep$002e3, i32 0
  %field.overlap.tuple$002ep$002e3.1 = getelementptr %pruv_t_Row, ptr %d.overlap.tuple$002ep$002e3, i64 %i.overlap.tuple$002ep$002e3, i32 1
  %field.overlap.tuple$002ep$002e3.1.ov = load { ptr, i64, i64 }, ptr %field.overlap.tuple$002ep$002e3.1
  %field.overlap.tuple$002ep$002e3.1.od = extractvalue { ptr, i64, i64 } %field.overlap.tuple$002ep$002e3.1.ov, 0
  %field.overlap.tuple$002ep$002e3.1.oc = extractvalue { ptr, i64, i64 } %field.overlap.tuple$002ep$002e3.1.ov, 2
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.base = load ptr, ptr %a.tuple$002ep$002e0
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.np = getelementptr i64, ptr %a.tuple$002ep$002e0, i64 1
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.n = load i64, ptr %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.np
  br label %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.start
  nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.start:
  br label %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.loop
  nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.loop:
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.i = phi i64 [ 0, %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.start ], [ %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.next, %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.ok ]
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.end = icmp eq i64 %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.i, %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.n
  br i1 %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.end, label %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.done, label %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.item
  nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.item:
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.field = getelementptr %pruv_t_Row, ptr %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.base, i64 %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.i, i32 1
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.data = load ptr, ptr %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.field
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.cp = getelementptr i64, ptr %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.field, i64 2
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.cap = load i64, ptr %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.cp
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.hit = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e3.1.od, i64 %field.overlap.tuple$002ep$002e3.1.oc, i64 1, ptr %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.data, i64 %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.cap, i64 1)
  br i1 %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.hit, label %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.bad, label %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.ok
  nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.bad:
  call void @pruv_panic_requires(ptr @.str.17, ptr @.str.5)
  unreachable
  nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.ok:
  %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.next = add i64 %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.i, 1
  br label %nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.loop
  nested.overlap.tuple$002ep$002e3.1.tuple$002ep$002e0.1.done:
  %ovf.overlap.tuple$002ep$002e3.1.0 = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e3.1.od, i64 %field.overlap.tuple$002ep$002e3.1.oc, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32)
  br i1 %ovf.overlap.tuple$002ep$002e3.1.0, label %ovf.overlap.tuple$002ep$002e3.1.0.bad, label %ovf.overlap.tuple$002ep$002e3.1.0.ok
  ovf.overlap.tuple$002ep$002e3.1.0.bad:
  call void @pruv_panic_requires(ptr @.str.17, ptr @.str.5)
  unreachable
  ovf.overlap.tuple$002ep$002e3.1.0.ok:
  %ovf.overlap.tuple$002ep$002e3.1.1 = call i1 @pruv_overlap(ptr %field.overlap.tuple$002ep$002e3.1.od, i64 %field.overlap.tuple$002ep$002e3.1.oc, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 32)
  br i1 %ovf.overlap.tuple$002ep$002e3.1.1, label %ovf.overlap.tuple$002ep$002e3.1.1.bad, label %ovf.overlap.tuple$002ep$002e3.1.1.ok
  ovf.overlap.tuple$002ep$002e3.1.1.bad:
  call void @pruv_panic_requires(ptr @.str.17, ptr @.str.5)
  unreachable
  ovf.overlap.tuple$002ep$002e3.1.1.ok:
  br label %latch.overlap.tuple$002ep$002e3
  latch.overlap.tuple$002ep$002e3:
  %next.overlap.tuple$002ep$002e3 = add i64 %i.overlap.tuple$002ep$002e3, 1
  br label %scan.overlap.tuple$002ep$002e3
  done.overlap.tuple$002ep$002e3:
  %ov.0 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32)
  %ov.1 = call i1 @pruv_overlap(ptr %a.p, i64 48, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 32)
  %ov.2 = call i1 @pruv_overlap(ptr null, i64 0, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32)
  %ov.3 = call i1 @pruv_overlap(ptr null, i64 0, i64 1, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 32)
  %ov.4 = call i1 @pruv_overlap(ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 32, ptr %owned.tuple$002ep$002e3.data, i64 %owned.tuple$002ep$002e3.cap, i64 32)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  br i1 %ov.or.4, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.17, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e0 = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.tuple$002ep$002e0, ptr %a.tuple$002ep$002e0, i64 32, ptr @pruv_vdrop__Row)
  %handoff.slot.tuple$002ep$002e3 = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.tuple$002ep$002e3, ptr %a.tuple$002ep$002e3, i64 32, ptr @pruv_vdrop__Row)
  %r = call i64 @two_rows__pruv_body(ptr %tuple.p)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define internal i64 @state_alias__pruv_body(ptr noalias nocapture %p.s, ptr noalias nocapture readonly %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_6_string_3_i64, ptr %p.p
  %t2 = getelementptr inbounds %pruv_t_Pruv__tup_6_string_3_i64, ptr %p.p, i32 0, i32 0
  %t3 = load { ptr, i64, i64 }, ptr %t2
  %t4 = extractvalue { ptr, i64, i64 } %t3, 1
  ret i64 %t4
}

define i64 @pruv_abi_state_alias(ptr %a.s, ptr %a.p) {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %null.s = icmp eq ptr %a.s, null
  br i1 %null.s, label %null.s.bad, label %null.s.ok
null.s.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.18)
  unreachable
null.s.ok:
  %state.s.0 = getelementptr %pruv_t_State, ptr %a.s, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %state.s.0, i64 1, i64 1)
  %state.s.0.buf = load ptr, ptr %state.s.0
  %state.s.0.cp = getelementptr { ptr, i64, i64 }, ptr %state.s.0, i32 0, i32 2
  %state.s.0.cap = load i64, ptr %state.s.0.cp
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %state.s.0.v = load { ptr, i64, i64 }, ptr %state.s.0
  %state.s.0.d = extractvalue { ptr, i64, i64 } %state.s.0.v, 0
  %state.s.0.n = extractvalue { ptr, i64, i64 } %state.s.0.v, 1
  call void @pruv_check_utf8(ptr %state.s.0.d, i64 %state.s.0.n)
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load i64, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 %w.3, i64 %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_6_string_3_i64
  store %pruv_t_Pruv__tup_6_string_3_i64 %w.6, ptr %tuple.p
  %v.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %d.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 0
  %n.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 1
  call void @pruv_check_utf8(ptr %d.tuple$002ep$002e0, i64 %n.tuple$002ep$002e0)
  %ov.0 = call i1 @pruv_overlap(ptr %a.s, i64 24, i64 1, ptr %state.s.0.buf, i64 %state.s.0.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.s, i64 24, i64 1, ptr %a.p, i64 32, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %a.s, i64 24, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %state.s.0.buf, i64 %state.s.0.cap, i64 1, ptr %a.p, i64 32, i64 1)
  %ov.4 = call i1 @pruv_overlap(ptr %state.s.0.buf, i64 %state.s.0.cap, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  br i1 %ov.or.4, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.19, ptr @.str.5)
  unreachable
ovl.ok:
  %r = call i64 @state_alias__pruv_body(ptr %a.s, ptr %tuple.p)
  ret i64 %r
}

define i64 @pruv_abi_state_alias__typed(ptr %a.s, ptr %a.p) alwaysinline {
entry:
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  %null.s = icmp eq ptr %a.s, null
  br i1 %null.s, label %null.s.bad, label %null.s.ok
null.s.bad:
  call void @pruv_panic_repr(i64 0, ptr @.str.18)
  unreachable
null.s.ok:
  %state.s.0 = getelementptr %pruv_t_State, ptr %a.s, i32 0, i32 0
  call void @pruv_owned_check_v1(ptr %state.s.0, i64 1, i64 1)
  %state.s.0.buf = load ptr, ptr %state.s.0
  %state.s.0.cp = getelementptr { ptr, i64, i64 }, ptr %state.s.0, i32 0, i32 2
  %state.s.0.cap = load i64, ptr %state.s.0.cp
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %state.s.0.v = load { ptr, i64, i64 }, ptr %state.s.0
  %state.s.0.d = extractvalue { ptr, i64, i64 } %state.s.0.v, 0
  %state.s.0.n = extractvalue { ptr, i64, i64 } %state.s.0.v, 1
  call void @pruv_check_utf8(ptr %state.s.0.d, i64 %state.s.0.n)
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load i64, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 %w.3, i64 %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_6_string_3_i64
  store %pruv_t_Pruv__tup_6_string_3_i64 %w.6, ptr %tuple.p
  %v.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %d.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 0
  %n.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 1
  call void @pruv_check_utf8(ptr %d.tuple$002ep$002e0, i64 %n.tuple$002ep$002e0)
  %ov.0 = call i1 @pruv_overlap(ptr %a.s, i64 24, i64 1, ptr %state.s.0.buf, i64 %state.s.0.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.s, i64 24, i64 1, ptr %a.p, i64 32, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %a.s, i64 24, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %state.s.0.buf, i64 %state.s.0.cap, i64 1, ptr %a.p, i64 32, i64 1)
  %ov.4 = call i1 @pruv_overlap(ptr %state.s.0.buf, i64 %state.s.0.cap, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  br i1 %ov.or.4, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.19, ptr @.str.5)
  unreachable
ovl.ok:
  %r = call i64 @state_alias__pruv_body(ptr %a.s, ptr %tuple.p)
  ret i64 %r
}

define internal i64 @enum_alias__pruv_body(ptr noalias nocapture readonly %p.e, ptr %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Payload, ptr %p.e
  %t2 = load %pruv_t_Pruv__tup_6_string_3_i64, ptr %p.p
  %t3 = getelementptr inbounds %pruv_t_Pruv__tup_6_string_3_i64, ptr %p.p, i32 0, i32 0
  %t4 = load { ptr, i64, i64 }, ptr %t3
  %t5 = extractvalue { ptr, i64, i64 } %t4, 1
  call void @pruv_drop__Pruv__tup_6_string_3_i64(ptr %p.p)
  ret i64 %t5
}

define i64 @pruv_abi_enum_alias(ptr %a.e, ptr %a.p) {
entry:
  %tag.e = load i64, ptr %a.e
  %valid.e = icmp ult i64 %tag.e, 2
  br i1 %valid.e, label %valid.e.ok, label %valid.e.bad
valid.e.bad:
  call void @pruv_panic_repr(i64 %tag.e, ptr @.str.20)
  unreachable
valid.e.ok:
  %empty.e = alloca { ptr, i64, i64 }
  store { ptr, i64, i64 } zeroinitializer, ptr %empty.e
  %active.e.1 = icmp eq i64 %tag.e, 1
  %field.e.1.0 = getelementptr %pruv_v_Payload__Text, ptr %a.e, i32 0, i32 1
  %a.$0025field$002ee$002e1$002e0 = select i1 %active.e.1, ptr %field.e.1.0, ptr %empty.e
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ee$002e1$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  %owned.$0025field$002ee$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ee$002e1$002e0
  %owned.$0025field$002ee$002e1$002e0.data = extractvalue { ptr, i64, i64 } %owned.$0025field$002ee$002e1$002e0, 0
  %owned.$0025field$002ee$002e1$002e0.cap = extractvalue { ptr, i64, i64 } %owned.$0025field$002ee$002e1$002e0, 2
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %v.$0025field$002ee$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ee$002e1$002e0
  %d.$0025field$002ee$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ee$002e1$002e0, 0
  %n.$0025field$002ee$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ee$002e1$002e0, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ee$002e1$002e0, i64 %n.$0025field$002ee$002e1$002e0)
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load i64, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 %w.3, i64 %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_6_string_3_i64
  store %pruv_t_Pruv__tup_6_string_3_i64 %w.6, ptr %tuple.p
  %v.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %d.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 0
  %n.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 1
  call void @pruv_check_utf8(ptr %d.tuple$002ep$002e0, i64 %n.tuple$002ep$002e0)
  %ov.0 = call i1 @pruv_overlap(ptr %a.e, i64 32, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.p, i64 32, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %owned.$0025field$002ee$002e1$002e0.data, i64 %owned.$0025field$002ee$002e1$002e0.cap, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  br i1 %ov.or.2, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.21, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e0, ptr %a.tuple$002ep$002e0, i64 1)
  %r = call i64 @enum_alias__pruv_body(ptr %a.e, ptr %tuple.p)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define i64 @pruv_abi_enum_alias__typed(ptr %a.e, ptr %a.p) alwaysinline {
entry:
  %tag.e = load i64, ptr %a.e
  %valid.e = icmp ult i64 %tag.e, 2
  br i1 %valid.e, label %valid.e.ok, label %valid.e.bad
valid.e.bad:
  call void @pruv_panic_repr(i64 %tag.e, ptr @.str.20)
  unreachable
valid.e.ok:
  %empty.e = alloca { ptr, i64, i64 }
  store { ptr, i64, i64 } zeroinitializer, ptr %empty.e
  %active.e.1 = icmp eq i64 %tag.e, 1
  %field.e.1.0 = getelementptr %pruv_v_Payload__Text, ptr %a.e, i32 0, i32 1
  %a.$0025field$002ee$002e1$002e0 = select i1 %active.e.1, ptr %field.e.1.0, ptr %empty.e
  %a.tuple$002ep$002e0 = getelementptr i64, ptr %a.p, i64 0
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ee$002e1$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e0, i64 1, i64 1)
  %owned.$0025field$002ee$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ee$002e1$002e0
  %owned.$0025field$002ee$002e1$002e0.data = extractvalue { ptr, i64, i64 } %owned.$0025field$002ee$002e1$002e0, 0
  %owned.$0025field$002ee$002e1$002e0.cap = extractvalue { ptr, i64, i64 } %owned.$0025field$002ee$002e1$002e0, 2
  %owned.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %owned.tuple$002ep$002e0.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 0
  %owned.tuple$002ep$002e0.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e0, 2
  %v.$0025field$002ee$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ee$002e1$002e0
  %d.$0025field$002ee$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ee$002e1$002e0, 0
  %n.$0025field$002ee$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ee$002e1$002e0, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ee$002e1$002e0, i64 %n.$0025field$002ee$002e1$002e0)
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load { ptr, i64, i64 }, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 zeroinitializer, { ptr, i64, i64 } %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.5 = load i64, ptr %w.4
  %w.6 = insertvalue %pruv_t_Pruv__tup_6_string_3_i64 %w.3, i64 %w.5, 1
  %tuple.p = alloca %pruv_t_Pruv__tup_6_string_3_i64
  store %pruv_t_Pruv__tup_6_string_3_i64 %w.6, ptr %tuple.p
  %v.tuple$002ep$002e0 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e0
  %d.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 0
  %n.tuple$002ep$002e0 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e0, 1
  call void @pruv_check_utf8(ptr %d.tuple$002ep$002e0, i64 %n.tuple$002ep$002e0)
  %ov.0 = call i1 @pruv_overlap(ptr %a.e, i64 32, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.p, i64 32, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %owned.$0025field$002ee$002e1$002e0.data, i64 %owned.$0025field$002ee$002e1$002e0.cap, i64 1, ptr %owned.tuple$002ep$002e0.data, i64 %owned.tuple$002ep$002e0.cap, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  br i1 %ov.or.2, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.21, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e0, ptr %a.tuple$002ep$002e0, i64 1)
  %r = call i64 @enum_alias__pruv_body(ptr %a.e, ptr %tuple.p)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define internal void @keep_mixed__pruv_body(ptr %out, ptr %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string, ptr %p.p
  store %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string zeroinitializer, ptr %p.p
  call void @pruv_drop__Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string(ptr %p.p)
  store %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %t1, ptr %out
  ret void
}

define void @pruv_abi_keep_mixed(ptr %a.p, ptr %out) {
entry:
  %a.tuple$002ep$002e4 = getelementptr i64, ptr %a.p, i64 4
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e4, i64 1, i64 1)
  %owned.tuple$002ep$002e4 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e4
  %owned.tuple$002ep$002e4.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e4, 0
  %owned.tuple$002ep$002e4.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e4, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = insertvalue %pruv_t_Coords zeroinitializer, i64 %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 1
  %w.5 = load i64, ptr %w.4
  %w.6 = insertvalue %pruv_t_Coords %w.3, i64 %w.5, 1
  %w.7 = insertvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string zeroinitializer, %pruv_t_Coords %w.6, 0
  %w.8 = getelementptr inbounds i64, ptr %a.p, i64 2
  %w.9 = load i64, ptr %w.8
  %w.10 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool zeroinitializer, i64 %w.9, 0
  %w.11 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.12 = load i64, ptr %w.11
  %w.13 = icmp ule i64 %w.12, 1
  %w.14 = icmp ne i64 %w.12, 0
  %w.15 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.10, i1 %w.14, 1
  %w.16 = insertvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %w.7, %pruv_t_Pruv__tup_3_i64_4_bool %w.15, 1
  %w.17 = getelementptr inbounds i64, ptr %a.p, i64 4
  %w.18 = load { ptr, i64, i64 }, ptr %w.17
  %w.19 = insertvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %w.16, { ptr, i64, i64 } %w.18, 2
  %tuple.p = alloca %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string
  store %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %w.19, ptr %tuple.p
  %v.tuple$002ep$002e4 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e4
  %d.tuple$002ep$002e4 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e4, 0
  %n.tuple$002ep$002e4 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e4, 1
  call void @pruv_check_utf8(ptr %d.tuple$002ep$002e4, i64 %n.tuple$002ep$002e4)
  br i1 %w.13, label %enum.ok0, label %enum.bad0
enum.bad0:
  call void @pruv_panic_repr(i64 %w.12, ptr @.str.14)
  unreachable
enum.ok0:
  %ov.0 = call i1 @pruv_overlap(ptr %a.p, i64 56, i64 1, ptr %owned.tuple$002ep$002e4.data, i64 %owned.tuple$002ep$002e4.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %out, i64 56, i64 1, ptr %owned.tuple$002ep$002e4.data, i64 %owned.tuple$002ep$002e4.cap, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  br i1 %ov.or.1, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.22, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e4 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e4, ptr %a.tuple$002ep$002e4, i64 1)
  %result.buf = alloca %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string
  call void @keep_mixed__pruv_body(ptr %result.buf, ptr %tuple.p)
  %r = load %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string, ptr %result.buf
  %w.20 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %r, 0
  %w.21 = extractvalue %pruv_t_Coords %w.20, 0
  %w.22 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.21, ptr %w.22
  %w.23 = extractvalue %pruv_t_Coords %w.20, 1
  %w.24 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.23, ptr %w.24
  %w.25 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %r, 1
  %w.26 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.25, 0
  %w.27 = getelementptr inbounds i64, ptr %out, i64 2
  store i64 %w.26, ptr %w.27
  %w.28 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.25, 1
  %w.29 = zext i1 %w.28 to i64
  %w.30 = getelementptr inbounds i64, ptr %out, i64 3
  store i64 %w.29, ptr %w.30
  %w.31 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %r, 2
  %w.32 = getelementptr inbounds i64, ptr %out, i64 4
  store { ptr, i64, i64 } %w.31, ptr %w.32
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define void @pruv_abi_keep_mixed__typed(ptr %a.p, ptr %out) alwaysinline {
entry:
  %a.tuple$002ep$002e4 = getelementptr i64, ptr %a.p, i64 4
  call void @pruv_owned_check_v1(ptr %a.tuple$002ep$002e4, i64 1, i64 1)
  %owned.tuple$002ep$002e4 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e4
  %owned.tuple$002ep$002e4.data = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e4, 0
  %owned.tuple$002ep$002e4.cap = extractvalue { ptr, i64, i64 } %owned.tuple$002ep$002e4, 2
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = insertvalue %pruv_t_Coords zeroinitializer, i64 %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 1
  %w.5 = load i64, ptr %w.4
  %w.6 = insertvalue %pruv_t_Coords %w.3, i64 %w.5, 1
  %w.7 = insertvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string zeroinitializer, %pruv_t_Coords %w.6, 0
  %w.8 = getelementptr inbounds i64, ptr %a.p, i64 2
  %w.9 = load i64, ptr %w.8
  %w.10 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool zeroinitializer, i64 %w.9, 0
  %w.11 = getelementptr inbounds i64, ptr %a.p, i64 3
  %w.12 = load i64, ptr %w.11
  %w.13 = icmp ule i64 %w.12, 1
  %w.14 = icmp ne i64 %w.12, 0
  %w.15 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.10, i1 %w.14, 1
  %w.16 = insertvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %w.7, %pruv_t_Pruv__tup_3_i64_4_bool %w.15, 1
  %w.17 = getelementptr inbounds i64, ptr %a.p, i64 4
  %w.18 = load { ptr, i64, i64 }, ptr %w.17
  %w.19 = insertvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %w.16, { ptr, i64, i64 } %w.18, 2
  %tuple.p = alloca %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string
  store %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %w.19, ptr %tuple.p
  %v.tuple$002ep$002e4 = load { ptr, i64, i64 }, ptr %a.tuple$002ep$002e4
  %d.tuple$002ep$002e4 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e4, 0
  %n.tuple$002ep$002e4 = extractvalue { ptr, i64, i64 } %v.tuple$002ep$002e4, 1
  call void @pruv_check_utf8(ptr %d.tuple$002ep$002e4, i64 %n.tuple$002ep$002e4)
  br i1 %w.13, label %enum.ok0, label %enum.bad0
enum.bad0:
  call void @pruv_panic_repr(i64 %w.12, ptr @.str.14)
  unreachable
enum.ok0:
  %ov.0 = call i1 @pruv_overlap(ptr %a.p, i64 56, i64 1, ptr %owned.tuple$002ep$002e4.data, i64 %owned.tuple$002ep$002e4.cap, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %out, i64 56, i64 1, ptr %owned.tuple$002ep$002e4.data, i64 %owned.tuple$002ep$002e4.cap, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  br i1 %ov.or.1, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.22, ptr @.str.5)
  unreachable
ovl.ok:
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.tuple$002ep$002e4 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.tuple$002ep$002e4, ptr %a.tuple$002ep$002e4, i64 1)
  %result.buf = alloca %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string
  call void @keep_mixed__pruv_body(ptr %result.buf, ptr %tuple.p)
  %r = load %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string, ptr %result.buf
  %w.20 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %r, 0
  %w.21 = extractvalue %pruv_t_Coords %w.20, 0
  %w.22 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.21, ptr %w.22
  %w.23 = extractvalue %pruv_t_Coords %w.20, 1
  %w.24 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.23, ptr %w.24
  %w.25 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %r, 1
  %w.26 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.25, 0
  %w.27 = getelementptr inbounds i64, ptr %out, i64 2
  store i64 %w.26, ptr %w.27
  %w.28 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.25, 1
  %w.29 = zext i1 %w.28 to i64
  %w.30 = getelementptr inbounds i64, ptr %out, i64 3
  store i64 %w.29, ptr %w.30
  %w.31 = extractvalue %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %r, 2
  %w.32 = getelementptr inbounds i64, ptr %out, i64 4
  store { ptr, i64, i64 } %w.31, ptr %w.32
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define internal i64 @separate__pruv_body(ptr %p.a, ptr %p.b) alwaysinline {
entry:
  br label %start
start:
  %t1 = load { ptr, i64, i64 }, ptr %p.a
  %t2 = extractvalue { ptr, i64, i64 } %t1, 1
  %t3 = load { ptr, i64, i64 }, ptr %p.b
  %t4 = extractvalue { ptr, i64, i64 } %t3, 1
  %t5 = add nsw i64 %t2, %t4
  call void @pruv_vdrop__u8(ptr %p.b)
  call void @pruv_vdrop__u8(ptr %p.a)
  ret i64 %t5
}

define i64 @pruv_abi_separate(ptr %a.a, ptr %a.b) {
entry:
  call void @pruv_owned_check_v1(ptr %a.a, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.b, i64 1, i64 1)
  %buf.a = load ptr, ptr %a.a
  %cap.ptr.a = getelementptr { ptr, i64, i64 }, ptr %a.a, i32 0, i32 2
  %cap.a = load i64, ptr %cap.ptr.a
  %buf.b = load ptr, ptr %a.b
  %cap.ptr.b = getelementptr { ptr, i64, i64 }, ptr %a.b, i32 0, i32 2
  %cap.b = load i64, ptr %cap.ptr.b
  %ov.0 = call i1 @pruv_overlap(ptr %buf.a, i64 %cap.a, i64 1, ptr %buf.b, i64 %cap.b, i64 1)
  br i1 %ov.0, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.23, ptr @.str.5)
  unreachable
ovl.ok:
  %v.a = load { ptr, i64, i64 }, ptr %a.a
  %d.a = extractvalue { ptr, i64, i64 } %v.a, 0
  %n.a = extractvalue { ptr, i64, i64 } %v.a, 1
  call void @pruv_check_utf8(ptr %d.a, i64 %n.a)
  %v.b = load { ptr, i64, i64 }, ptr %a.b
  %d.b = extractvalue { ptr, i64, i64 } %v.b, 0
  %n.b = extractvalue { ptr, i64, i64 } %v.b, 1
  call void @pruv_check_utf8(ptr %d.b, i64 %n.b)
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.a = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.a, ptr %a.a, i64 1)
  %handoff.slot.b = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.b, ptr %a.b, i64 1)
  %r = call i64 @separate__pruv_body(ptr %a.a, ptr %a.b)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define i64 @pruv_abi_separate__typed(ptr %a.a, ptr %a.b) alwaysinline {
entry:
  call void @pruv_owned_check_v1(ptr %a.a, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.b, i64 1, i64 1)
  %buf.a = load ptr, ptr %a.a
  %cap.ptr.a = getelementptr { ptr, i64, i64 }, ptr %a.a, i32 0, i32 2
  %cap.a = load i64, ptr %cap.ptr.a
  %buf.b = load ptr, ptr %a.b
  %cap.ptr.b = getelementptr { ptr, i64, i64 }, ptr %a.b, i32 0, i32 2
  %cap.b = load i64, ptr %cap.ptr.b
  %ov.0 = call i1 @pruv_overlap(ptr %buf.a, i64 %cap.a, i64 1, ptr %buf.b, i64 %cap.b, i64 1)
  br i1 %ov.0, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.23, ptr @.str.5)
  unreachable
ovl.ok:
  %v.a = load { ptr, i64, i64 }, ptr %a.a
  %d.a = extractvalue { ptr, i64, i64 } %v.a, 0
  %n.a = extractvalue { ptr, i64, i64 } %v.a, 1
  call void @pruv_check_utf8(ptr %d.a, i64 %n.a)
  %v.b = load { ptr, i64, i64 }, ptr %a.b
  %d.b = extractvalue { ptr, i64, i64 } %v.b, 0
  %n.b = extractvalue { ptr, i64, i64 } %v.b, 1
  call void @pruv_check_utf8(ptr %d.b, i64 %n.b)
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.a = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.a, ptr %a.a, i64 1)
  %handoff.slot.b = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.b, ptr %a.b, i64 1)
  %r = call i64 @separate__pruv_body(ptr %a.a, ptr %a.b)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define internal void @pruv_drop__Row(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_Row, ptr %v, i32 0, i32 1
  call void @pruv_vdrop__u8(ptr %t1)
  ret void
}

define internal void @pruv_clone__Row(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Row, ptr %src
  store %pruv_t_Row %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_Row, ptr %src, i32 0, i32 1
  %t3 = getelementptr inbounds %pruv_t_Row, ptr %dst, i32 0, i32 1
  call void @pruv_vclone__u8(ptr %t2, ptr %t3)
  ret void
}

define internal void @pruv_drop__State(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_State, ptr %v, i32 0, i32 0
  call void @pruv_vdrop__u8(ptr %t1)
  ret void
}

define internal void @pruv_clone__State(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_State, ptr %src
  store %pruv_t_State %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_State, ptr %src, i32 0, i32 0
  %t3 = getelementptr inbounds %pruv_t_State, ptr %dst, i32 0, i32 0
  call void @pruv_vclone__u8(ptr %t2, ptr %t3)
  ret void
}

define internal void @pruv_drop__Payload(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_Payload, ptr %v, i32 0, i32 0
  %t2 = load i64, ptr %t1
  switch i64 %t2, label %gdone.1 [ i64 1, label %gv.2 ]
gv.2:
  %t3 = getelementptr inbounds %pruv_v_Payload__Text, ptr %v, i32 0, i32 1
  call void @pruv_vdrop__u8(ptr %t3)
  br label %gdone.1
gdone.1:
  ret void
}

define internal void @pruv_clone__Payload(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Payload, ptr %src
  store %pruv_t_Payload %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_Payload, ptr %src, i32 0, i32 0
  %t3 = load i64, ptr %t2
  switch i64 %t3, label %gdone.1 [ i64 1, label %gv.2 ]
gv.2:
  %t4 = getelementptr inbounds %pruv_v_Payload__Text, ptr %src, i32 0, i32 1
  %t5 = getelementptr inbounds %pruv_v_Payload__Text, ptr %dst, i32 0, i32 1
  call void @pruv_vclone__u8(ptr %t4, ptr %t5)
  br label %gdone.1
gdone.1:
  ret void
}

define internal void @pruv_drop__Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string, ptr %v, i32 0, i32 2
  call void @pruv_vdrop__u8(ptr %t1)
  ret void
}

define internal void @pruv_clone__Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string, ptr %src
  store %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string, ptr %src, i32 0, i32 2
  %t3 = getelementptr inbounds %pruv_t_Pruv__tup_6_Coords_28_Pruv____tup__3__i64__4__bool_6_string, ptr %dst, i32 0, i32 2
  call void @pruv_vclone__u8(ptr %t2, ptr %t3)
  ret void
}

define internal void @pruv_drop__Pruv__tup_10_vec_lRow_r_11_vec_lbool_r(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r, ptr %v, i32 0, i32 0
  call void @pruv_vdrop__Row(ptr %t1)
  %t2 = getelementptr inbounds %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r, ptr %v, i32 0, i32 1
  call void @pruv_vdrop__bool(ptr %t2)
  ret void
}

define internal void @pruv_clone__Pruv__tup_10_vec_lRow_r_11_vec_lbool_r(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r, ptr %src
  store %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r, ptr %src, i32 0, i32 0
  %t3 = getelementptr inbounds %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r, ptr %dst, i32 0, i32 0
  call void @pruv_vclone__Row(ptr %t2, ptr %t3)
  %t4 = getelementptr inbounds %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r, ptr %src, i32 0, i32 1
  %t5 = getelementptr inbounds %pruv_t_Pruv__tup_10_vec_lRow_r_11_vec_lbool_r, ptr %dst, i32 0, i32 1
  call void @pruv_vclone__bool(ptr %t4, ptr %t5)
  ret void
}

define internal void @pruv_drop__Pruv__tup_10_vec_lRow_r_10_vec_lRow_r(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r, ptr %v, i32 0, i32 0
  call void @pruv_vdrop__Row(ptr %t1)
  %t2 = getelementptr inbounds %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r, ptr %v, i32 0, i32 1
  call void @pruv_vdrop__Row(ptr %t2)
  ret void
}

define internal void @pruv_clone__Pruv__tup_10_vec_lRow_r_10_vec_lRow_r(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r, ptr %src
  store %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r, ptr %src, i32 0, i32 0
  %t3 = getelementptr inbounds %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r, ptr %dst, i32 0, i32 0
  call void @pruv_vclone__Row(ptr %t2, ptr %t3)
  %t4 = getelementptr inbounds %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r, ptr %src, i32 0, i32 1
  %t5 = getelementptr inbounds %pruv_t_Pruv__tup_10_vec_lRow_r_10_vec_lRow_r, ptr %dst, i32 0, i32 1
  call void @pruv_vclone__Row(ptr %t4, ptr %t5)
  ret void
}

define internal void @pruv_drop__Pruv__tup_5_array_10_array__u16(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_Pruv__tup_5_array_10_array__u16, ptr %v, i32 0, i32 0
  %t2 = load { ptr, i64, i64 }, ptr %t1
  %t3 = extractvalue { ptr, i64, i64 } %t2, 0
  %t4 = extractvalue { ptr, i64, i64 } %t2, 1
  %t5 = extractvalue { ptr, i64, i64 } %t2, 2
  call void @pruv_handoff_update(ptr %t3, ptr null, i64 0)
  call void @pruv_free_nn(ptr %t3, i64 %t5)
  %t6 = getelementptr inbounds %pruv_t_Pruv__tup_5_array_10_array__u16, ptr %v, i32 0, i32 1
  %t7 = load { ptr, i64, i64 }, ptr %t6
  %t8 = extractvalue { ptr, i64, i64 } %t7, 0
  %t9 = extractvalue { ptr, i64, i64 } %t7, 1
  %t10 = extractvalue { ptr, i64, i64 } %t7, 2
  call void @pruv_handoff_update(ptr %t8, ptr null, i64 0)
  call void @pruv_free_v2_nn(ptr %t8, i64 %t10, i64 2, i64 2)
  ret void
}

define internal void @pruv_clone__Pruv__tup_5_array_10_array__u16(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_5_array_10_array__u16, ptr %src
  store %pruv_t_Pruv__tup_5_array_10_array__u16 %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_Pruv__tup_5_array_10_array__u16, ptr %src, i32 0, i32 0
  %t3 = getelementptr inbounds %pruv_t_Pruv__tup_5_array_10_array__u16, ptr %dst, i32 0, i32 0
  %t4 = load { ptr, i64, i64 }, ptr %t2
  %t5 = extractvalue { ptr, i64, i64 } %t4, 0
  %t6 = extractvalue { ptr, i64, i64 } %t4, 1
  %t7 = call ptr @pruv_copy(ptr %t5, i64 %t6)
  %t8 = insertvalue { ptr, i64, i64 } %t4, ptr %t7, 0
  %t9 = insertvalue { ptr, i64, i64 } %t8, i64 %t6, 2
  store { ptr, i64, i64 } %t9, ptr %t3
  %t10 = getelementptr inbounds %pruv_t_Pruv__tup_5_array_10_array__u16, ptr %src, i32 0, i32 1
  %t11 = getelementptr inbounds %pruv_t_Pruv__tup_5_array_10_array__u16, ptr %dst, i32 0, i32 1
  %t12 = load { ptr, i64, i64 }, ptr %t10
  %t13 = extractvalue { ptr, i64, i64 } %t12, 0
  %t14 = extractvalue { ptr, i64, i64 } %t12, 1
  %t15 = call ptr @pruv_copy_v2(ptr %t13, i64 %t14, i64 2, i64 2)
  %t16 = insertvalue { ptr, i64, i64 } %t12, ptr %t15, 0
  %t17 = insertvalue { ptr, i64, i64 } %t16, i64 %t14, 2
  store { ptr, i64, i64 } %t17, ptr %t11
  ret void
}

define internal void @pruv_drop__Pruv__tup_6_string_3_i64(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_Pruv__tup_6_string_3_i64, ptr %v, i32 0, i32 0
  call void @pruv_vdrop__u8(ptr %t1)
  ret void
}

define internal void @pruv_clone__Pruv__tup_6_string_3_i64(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_6_string_3_i64, ptr %src
  store %pruv_t_Pruv__tup_6_string_3_i64 %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_Pruv__tup_6_string_3_i64, ptr %src, i32 0, i32 0
  %t3 = getelementptr inbounds %pruv_t_Pruv__tup_6_string_3_i64, ptr %dst, i32 0, i32 0
  call void @pruv_vclone__u8(ptr %t2, ptr %t3)
  ret void
}

define internal void @pruv_drop__Pruv__tup_6_string_4_bool(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_Pruv__tup_6_string_4_bool, ptr %v, i32 0, i32 0
  call void @pruv_vdrop__u8(ptr %t1)
  ret void
}

define internal void @pruv_clone__Pruv__tup_6_string_4_bool(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_6_string_4_bool, ptr %src
  store %pruv_t_Pruv__tup_6_string_4_bool %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_Pruv__tup_6_string_4_bool, ptr %src, i32 0, i32 0
  %t3 = getelementptr inbounds %pruv_t_Pruv__tup_6_string_4_bool, ptr %dst, i32 0, i32 0
  call void @pruv_vclone__u8(ptr %t2, ptr %t3)
  ret void
}

define internal void @pruv_drop__Pruv__tup_9_array__u8_10_vec_li64_r(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r, ptr %v, i32 0, i32 0
  %t2 = load { ptr, i64, i64 }, ptr %t1
  %t3 = extractvalue { ptr, i64, i64 } %t2, 0
  %t4 = extractvalue { ptr, i64, i64 } %t2, 1
  %t5 = extractvalue { ptr, i64, i64 } %t2, 2
  call void @pruv_handoff_update(ptr %t3, ptr null, i64 0)
  call void @pruv_free_v2_nn(ptr %t3, i64 %t5, i64 1, i64 1)
  %t6 = getelementptr inbounds %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r, ptr %v, i32 0, i32 1
  call void @pruv_vdrop__i64(ptr %t6)
  ret void
}

define internal void @pruv_clone__Pruv__tup_9_array__u8_10_vec_li64_r(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r, ptr %src
  store %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r, ptr %src, i32 0, i32 0
  %t3 = getelementptr inbounds %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r, ptr %dst, i32 0, i32 0
  %t4 = load { ptr, i64, i64 }, ptr %t2
  %t5 = extractvalue { ptr, i64, i64 } %t4, 0
  %t6 = extractvalue { ptr, i64, i64 } %t4, 1
  %t7 = call ptr @pruv_copy_v2(ptr %t5, i64 %t6, i64 1, i64 1)
  %t8 = insertvalue { ptr, i64, i64 } %t4, ptr %t7, 0
  %t9 = insertvalue { ptr, i64, i64 } %t8, i64 %t6, 2
  store { ptr, i64, i64 } %t9, ptr %t3
  %t10 = getelementptr inbounds %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r, ptr %src, i32 0, i32 1
  %t11 = getelementptr inbounds %pruv_t_Pruv__tup_9_array__u8_10_vec_li64_r, ptr %dst, i32 0, i32 1
  call void @pruv_vclone__i64(ptr %t10, ptr %t11)
  ret void
}

define internal void @pruv_vdrop__Row(ptr %v) {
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
  %t8 = getelementptr inbounds %pruv_t_Row, ptr %t2, i64 %t6
  call void @pruv_drop__Row(ptr %t8)
  br label %vnext.3
vnext.3:
  %t5 = add i64 %t6, 1
  br label %vloop.1
vend.4:
  %t9 = icmp ne i64 %t4, 0
  br i1 %t9, label %vfree.5, label %vdone.6
vfree.5:
  %t10 = getelementptr %pruv_t_Row, ptr null, i32 1
  %t11 = ptrtoint ptr %t10 to i64
  %t12 = getelementptr { i8, %pruv_t_Row }, ptr null, i32 0, i32 1
  %t13 = ptrtoint ptr %t12 to i64
  %t14 = mul i64 %t4, %t11
  call void @pruv_handoff_update(ptr %t2, ptr null, i64 0)
  call void @pruv_node_free_v1(ptr %t2, i64 %t14, i64 %t13)
  br label %vdone.6
vdone.6:
  ret void
}

define internal void @pruv_vclone__Row(ptr %src, ptr %dst) {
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
  %t6 = getelementptr %pruv_t_Row, ptr null, i32 1
  %t7 = ptrtoint ptr %t6 to i64
  %t8 = getelementptr { i8, %pruv_t_Row }, ptr null, i32 0, i32 1
  %t9 = ptrtoint ptr %t8 to i64
  %t10 = mul i64 %t3, %t7
  %t11 = call ptr @pruv_node_realloc_v1(ptr null, i64 0, i64 %t10, i64 %t9)
  br label %vloop.3
vloop.3:
  %t13 = phi i64 [ 0, %vcopy.2 ], [ %t12, %vnext.5 ]
  %t14 = icmp ult i64 %t13, %t3
  br i1 %t14, label %vbody.4, label %vend.6
vbody.4:
  %t15 = getelementptr inbounds %pruv_t_Row, ptr %t2, i64 %t13
  %t16 = getelementptr inbounds %pruv_t_Row, ptr %t11, i64 %t13
  call void @pruv_clone__Row(ptr %t15, ptr %t16)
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

define internal void @pruv_vpush__Row(ptr %v, ptr %x) {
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
  call void @pruv_vdrop__Row(ptr %v)
  call void @pruv_drop__Row(ptr %x)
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
  %t12 = getelementptr %pruv_t_Row, ptr null, i32 1
  %t13 = ptrtoint ptr %t12 to i64
  %t14 = getelementptr { i8, %pruv_t_Row }, ptr null, i32 0, i32 1
  %t15 = ptrtoint ptr %t14 to i64
  %t16 = call { i64, i1 } @llvm.umul.with.overflow.i64(i64 %t11, i64 %t13)
  %t17 = extractvalue { i64, i1 } %t16, 0
  %t18 = extractvalue { i64, i1 } %t16, 1
  br i1 %t18, label %fail.6, label %ok.5
fail.6:
  call void @pruv_vdrop__Row(ptr %v)
  call void @pruv_drop__Row(ptr %x)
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
  %t23 = getelementptr inbounds %pruv_t_Row, ptr %t22, i64 %t3
  %t24 = load %pruv_t_Row, ptr %x
  store %pruv_t_Row %t24, ptr %t23
  %t25 = add i64 %t3, 1
  %t26 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 1
  store i64 %t25, ptr %t26
  call void @pruv_record_length(ptr %t22, i64 %t25)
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
