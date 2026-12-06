target datalayout = "e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
target triple = "x86_64-pc-windows-msvc"

@.str.0 = private unnamed_addr constant [22 x i8] c"division by zero in /\00"
@.str.1 = private unnamed_addr constant [19 x i8] c"i128 overflow in /\00"
@.str.2 = private unnamed_addr constant [22 x i8] c"division by zero in %\00"
@.str.3 = private unnamed_addr constant [19 x i8] c"i128 overflow in %\00"
@.str.4 = private unnamed_addr constant [19 x i8] c"enum crate::Packet\00"
@.str.5 = private unnamed_addr constant [15 x i8] c"crate::overlap\00"
@.str.6 = private unnamed_addr constant [41 x i8] c"inout argument overlaps another argument\00"
@.str.7 = private unnamed_addr constant [13 x i8] c"array length\00"
@.str.8 = private unnamed_addr constant [3 x i8] c"ok\00"
@.str.9 = private unnamed_addr constant [65 x i8] c"pruv: foreign requires violated: string_from: len(text) <= 2^40\0A\00"
@.str.10 = private unnamed_addr constant [4 x i8] c"row\00"
@.str.11 = private unnamed_addr constant [5 x i8] c"item\00"
@.str.12 = private unnamed_addr constant [12 x i8] c"crate::keep\00"
@.str.13 = private unnamed_addr constant [17 x i8] c"crate::take_pair\00"

%pruv_t_Item = type { i1, { ptr, i64, i64 }, i16 }
%pruv_v_Packet__Text = type { i64, { ptr, i64, i64 } }
%pruv_v_Packet__Bytes = type { i64, { ptr, i64, i64 } }
%pruv_v_Packet__Numbers = type { i64, { ptr, i64, i64 } }
%pruv_v_Packet__Flags = type { i64, { ptr, i64, i64 } }
%pruv_v_Packet__Items = type { i64, { ptr, i64, i64 } }
%pruv_v_Packet__Record = type { i64, %pruv_t_Item }
%pruv_v_Packet__Scalar = type { i64, i64, i1 }
%pruv_t_Packet = type { i64, [5 x i64] }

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

define internal i64 @read__pruv_body(ptr noalias nocapture readonly %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Packet, ptr %p.p
  %t2 = extractvalue %pruv_t_Packet %t1, 0
  switch i64 %t2, label %matchdef.9 [ i64 0, label %armEmpty.1 i64 1, label %armText.2 i64 2, label %armBytes.3 i64 3, label %armNumbers.4 i64 4, label %armFlags.5 i64 5, label %armItems.6 i64 6, label %armRecord.7 i64 7, label %armScalar.8 ]
matchdef.9:
  unreachable
armEmpty.1:
  ret i64 0
armText.2:
  %t3 = getelementptr inbounds %pruv_v_Packet__Text, ptr %p.p, i32 0, i32 1
  %t4 = load { ptr, i64, i64 }, ptr %t3
  %t5 = extractvalue { ptr, i64, i64 } %t4, 1
  ret i64 %t5
armBytes.3:
  %t6 = getelementptr inbounds %pruv_v_Packet__Bytes, ptr %p.p, i32 0, i32 1
  %t7 = load { ptr, i64, i64 }, ptr %t6
  %t8 = extractvalue { ptr, i64, i64 } %t7, 0
  %t9 = extractvalue { ptr, i64, i64 } %t7, 1
  %t10 = extractvalue { ptr, i64, i64 } %t7, 2
  ret i64 %t9
armNumbers.4:
  %t11 = getelementptr inbounds %pruv_v_Packet__Numbers, ptr %p.p, i32 0, i32 1
  %t12 = load { ptr, i64, i64 }, ptr %t11
  %t13 = extractvalue { ptr, i64, i64 } %t12, 1
  ret i64 %t13
armFlags.5:
  %t14 = getelementptr inbounds %pruv_v_Packet__Flags, ptr %p.p, i32 0, i32 1
  %t15 = load { ptr, i64, i64 }, ptr %t14
  %t16 = extractvalue { ptr, i64, i64 } %t15, 1
  ret i64 %t16
armItems.6:
  %t17 = getelementptr inbounds %pruv_v_Packet__Items, ptr %p.p, i32 0, i32 1
  %t18 = load { ptr, i64, i64 }, ptr %t17
  %t19 = extractvalue { ptr, i64, i64 } %t18, 1
  ret i64 %t19
armRecord.7:
  %t20 = getelementptr inbounds %pruv_v_Packet__Record, ptr %p.p, i32 0, i32 1
  %t21 = load %pruv_t_Item, ptr %t20
  %t22 = extractvalue %pruv_t_Item %t21, 1
  %t23 = extractvalue { ptr, i64, i64 } %t22, 1
  ret i64 %t23
armScalar.8:
  %t24 = getelementptr inbounds %pruv_v_Packet__Scalar, ptr %p.p, i32 0, i32 1
  %t25 = load i64, ptr %t24
  %t26 = getelementptr inbounds %pruv_v_Packet__Scalar, ptr %p.p, i32 0, i32 2
  %t27 = load i1, ptr %t26
  br i1 %t27, label %then.11, label %endif.12
then.11:
  ret i64 %t25
endif.12:
  ret i64 0
}

define i64 @pruv_abi_read(ptr %a.p) {
entry:
  %tag.p = load i64, ptr %a.p
  %valid.p = icmp ult i64 %tag.p, 8
  br i1 %valid.p, label %valid.p.ok, label %valid.p.bad
valid.p.bad:
  call void @pruv_panic_repr(i64 %tag.p, ptr @.str.4)
  unreachable
valid.p.ok:
  %empty.p = alloca { ptr, i64, i64 }
  store { ptr, i64, i64 } zeroinitializer, ptr %empty.p
  %active.p.1 = icmp eq i64 %tag.p, 1
  %field.p.1.0 = getelementptr %pruv_v_Packet__Text, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e1$002e0 = select i1 %active.p.1, ptr %field.p.1.0, ptr %empty.p
  %active.p.2 = icmp eq i64 %tag.p, 2
  %field.p.2.0 = getelementptr %pruv_v_Packet__Bytes, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e2$002e0 = select i1 %active.p.2, ptr %field.p.2.0, ptr %empty.p
  %active.p.3 = icmp eq i64 %tag.p, 3
  %field.p.3.0 = getelementptr %pruv_v_Packet__Numbers, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e3$002e0 = select i1 %active.p.3, ptr %field.p.3.0, ptr %empty.p
  %active.p.4 = icmp eq i64 %tag.p, 4
  %field.p.4.0 = getelementptr %pruv_v_Packet__Flags, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e4$002e0 = select i1 %active.p.4, ptr %field.p.4.0, ptr %empty.p
  %active.p.5 = icmp eq i64 %tag.p, 5
  %field.p.5.0 = getelementptr %pruv_v_Packet__Items, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e5$002e0 = select i1 %active.p.5, ptr %field.p.5.0, ptr %empty.p
  %active.p.6 = icmp eq i64 %tag.p, 6
  %field.p.6.0 = getelementptr %pruv_v_Packet__Record, ptr %a.p, i32 0, i32 1
  %field.p.6.0.0 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 0
  %field.p.6.0.1 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 1
  %field.p.6.0.2 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 2
  %a.$0025field$002ep$002e6$002e0$002e0 = select i1 %active.p.6, ptr %field.p.6.0.0, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e1 = select i1 %active.p.6, ptr %field.p.6.0.1, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e2 = select i1 %active.p.6, ptr %field.p.6.0.2, ptr %empty.p
  %active.p.7 = icmp eq i64 %tag.p, 7
  %field.p.7.0 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e7$002e0 = select i1 %active.p.7, ptr %field.p.7.0, ptr %empty.p
  %field.p.7.1 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 2
  %a.$0025field$002ep$002e7$002e1 = select i1 %active.p.7, ptr %field.p.7.1, ptr %empty.p
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e1$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e2$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e3$002e0, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e4$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e5$002e0, i64 40, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e6$002e0$002e1, i64 1, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e6$002e0$002e0, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e7$002e1, i64 1)
  %v.$0025field$002ep$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e1$002e0
  %d.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 0
  %n.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e1$002e0, i64 %n.$0025field$002ep$002e1$002e0)
  %v.$0025field$002ep$002e4$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e4$002e0
  %d.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 0
  %n.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 1
  call void @pruv_check_bool(ptr %d.$0025field$002ep$002e4$002e0, i64 %n.$0025field$002ep$002e4$002e0)
  %d.$0025field$002ep$002e5$002e0 = load ptr, ptr %a.$0025field$002ep$002e5$002e0
  %np.$0025field$002ep$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e5$002e0, i32 0, i32 1
  %n.$0025field$002ep$002e5$002e0 = load i64, ptr %np.$0025field$002ep$002e5$002e0
  br label %scan.start.$0025field$002ep$002e5$002e0
  scan.start.$0025field$002ep$002e5$002e0:
  br label %scan.$0025field$002ep$002e5$002e0
  scan.$0025field$002ep$002e5$002e0:
  %i.$0025field$002ep$002e5$002e0 = phi i64 [ 0, %scan.start.$0025field$002ep$002e5$002e0 ], [ %next.$0025field$002ep$002e5$002e0, %item.$0025field$002ep$002e5$002e0 ]
  %end.$0025field$002ep$002e5$002e0 = icmp eq i64 %i.$0025field$002ep$002e5$002e0, %n.$0025field$002ep$002e5$002e0
  br i1 %end.$0025field$002ep$002e5$002e0, label %done.$0025field$002ep$002e5$002e0, label %item.$0025field$002ep$002e5$002e0
  item.$0025field$002ep$002e5$002e0:
  %field.$0025field$002ep$002e5$002e0.0 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 0
  call void @pruv_check_bool(ptr %field.$0025field$002ep$002e5$002e0.0, i64 1)
  %field.$0025field$002ep$002e5$002e0.1 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.$0025field$002ep$002e5$002e0.1, i64 1, i64 1)
  %field.$0025field$002ep$002e5$002e0.1.v = load { ptr, i64, i64 }, ptr %field.$0025field$002ep$002e5$002e0.1
  %field.$0025field$002ep$002e5$002e0.1.d = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 0
  %field.$0025field$002ep$002e5$002e0.1.n = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.$0025field$002ep$002e5$002e0.1.d, i64 %field.$0025field$002ep$002e5$002e0.1.n)
  %next.$0025field$002ep$002e5$002e0 = add i64 %i.$0025field$002ep$002e5$002e0, 1
  br label %scan.$0025field$002ep$002e5$002e0
  done.$0025field$002ep$002e5$002e0:
  %v.$0025field$002ep$002e6$002e0$002e1 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e6$002e0$002e1
  %d.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 0
  %n.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e6$002e0$002e1, i64 %n.$0025field$002ep$002e6$002e0$002e1)
  %r = call i64 @read__pruv_body(ptr %a.p)
  ret i64 %r
}

define i64 @pruv_abi_read__typed(ptr %a.p) alwaysinline {
entry:
  %tag.p = load i64, ptr %a.p
  %valid.p = icmp ult i64 %tag.p, 8
  br i1 %valid.p, label %valid.p.ok, label %valid.p.bad
valid.p.bad:
  call void @pruv_panic_repr(i64 %tag.p, ptr @.str.4)
  unreachable
valid.p.ok:
  %empty.p = alloca { ptr, i64, i64 }
  store { ptr, i64, i64 } zeroinitializer, ptr %empty.p
  %active.p.1 = icmp eq i64 %tag.p, 1
  %field.p.1.0 = getelementptr %pruv_v_Packet__Text, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e1$002e0 = select i1 %active.p.1, ptr %field.p.1.0, ptr %empty.p
  %active.p.2 = icmp eq i64 %tag.p, 2
  %field.p.2.0 = getelementptr %pruv_v_Packet__Bytes, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e2$002e0 = select i1 %active.p.2, ptr %field.p.2.0, ptr %empty.p
  %active.p.3 = icmp eq i64 %tag.p, 3
  %field.p.3.0 = getelementptr %pruv_v_Packet__Numbers, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e3$002e0 = select i1 %active.p.3, ptr %field.p.3.0, ptr %empty.p
  %active.p.4 = icmp eq i64 %tag.p, 4
  %field.p.4.0 = getelementptr %pruv_v_Packet__Flags, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e4$002e0 = select i1 %active.p.4, ptr %field.p.4.0, ptr %empty.p
  %active.p.5 = icmp eq i64 %tag.p, 5
  %field.p.5.0 = getelementptr %pruv_v_Packet__Items, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e5$002e0 = select i1 %active.p.5, ptr %field.p.5.0, ptr %empty.p
  %active.p.6 = icmp eq i64 %tag.p, 6
  %field.p.6.0 = getelementptr %pruv_v_Packet__Record, ptr %a.p, i32 0, i32 1
  %field.p.6.0.0 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 0
  %field.p.6.0.1 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 1
  %field.p.6.0.2 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 2
  %a.$0025field$002ep$002e6$002e0$002e0 = select i1 %active.p.6, ptr %field.p.6.0.0, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e1 = select i1 %active.p.6, ptr %field.p.6.0.1, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e2 = select i1 %active.p.6, ptr %field.p.6.0.2, ptr %empty.p
  %active.p.7 = icmp eq i64 %tag.p, 7
  %field.p.7.0 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e7$002e0 = select i1 %active.p.7, ptr %field.p.7.0, ptr %empty.p
  %field.p.7.1 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 2
  %a.$0025field$002ep$002e7$002e1 = select i1 %active.p.7, ptr %field.p.7.1, ptr %empty.p
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e1$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e2$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e3$002e0, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e4$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e5$002e0, i64 40, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e6$002e0$002e1, i64 1, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e6$002e0$002e0, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e7$002e1, i64 1)
  %v.$0025field$002ep$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e1$002e0
  %d.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 0
  %n.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e1$002e0, i64 %n.$0025field$002ep$002e1$002e0)
  %v.$0025field$002ep$002e4$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e4$002e0
  %d.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 0
  %n.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 1
  call void @pruv_check_bool(ptr %d.$0025field$002ep$002e4$002e0, i64 %n.$0025field$002ep$002e4$002e0)
  %d.$0025field$002ep$002e5$002e0 = load ptr, ptr %a.$0025field$002ep$002e5$002e0
  %np.$0025field$002ep$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e5$002e0, i32 0, i32 1
  %n.$0025field$002ep$002e5$002e0 = load i64, ptr %np.$0025field$002ep$002e5$002e0
  br label %scan.start.$0025field$002ep$002e5$002e0
  scan.start.$0025field$002ep$002e5$002e0:
  br label %scan.$0025field$002ep$002e5$002e0
  scan.$0025field$002ep$002e5$002e0:
  %i.$0025field$002ep$002e5$002e0 = phi i64 [ 0, %scan.start.$0025field$002ep$002e5$002e0 ], [ %next.$0025field$002ep$002e5$002e0, %item.$0025field$002ep$002e5$002e0 ]
  %end.$0025field$002ep$002e5$002e0 = icmp eq i64 %i.$0025field$002ep$002e5$002e0, %n.$0025field$002ep$002e5$002e0
  br i1 %end.$0025field$002ep$002e5$002e0, label %done.$0025field$002ep$002e5$002e0, label %item.$0025field$002ep$002e5$002e0
  item.$0025field$002ep$002e5$002e0:
  %field.$0025field$002ep$002e5$002e0.0 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 0
  call void @pruv_check_bool(ptr %field.$0025field$002ep$002e5$002e0.0, i64 1)
  %field.$0025field$002ep$002e5$002e0.1 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.$0025field$002ep$002e5$002e0.1, i64 1, i64 1)
  %field.$0025field$002ep$002e5$002e0.1.v = load { ptr, i64, i64 }, ptr %field.$0025field$002ep$002e5$002e0.1
  %field.$0025field$002ep$002e5$002e0.1.d = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 0
  %field.$0025field$002ep$002e5$002e0.1.n = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.$0025field$002ep$002e5$002e0.1.d, i64 %field.$0025field$002ep$002e5$002e0.1.n)
  %next.$0025field$002ep$002e5$002e0 = add i64 %i.$0025field$002ep$002e5$002e0, 1
  br label %scan.$0025field$002ep$002e5$002e0
  done.$0025field$002ep$002e5$002e0:
  %v.$0025field$002ep$002e6$002e0$002e1 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e6$002e0$002e1
  %d.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 0
  %n.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e6$002e0$002e1, i64 %n.$0025field$002ep$002e6$002e0$002e1)
  %r = call i64 @read__pruv_body(ptr %a.p)
  ret i64 %r
}

define internal i64 @overlap__pruv_body(ptr noalias nocapture %p.b.a, i64 %p.b.n, ptr noalias nocapture readonly %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Packet, ptr %p.p
  %t2 = call i64 @read__pruv_body(ptr %p.p)
  ret i64 %t2
}

define i64 @pruv_abi_overlap(ptr %a.b.a, i64 %a.b.n, ptr %a.p) {
entry:
  %tag.p = load i64, ptr %a.p
  %valid.p = icmp ult i64 %tag.p, 8
  br i1 %valid.p, label %valid.p.ok, label %valid.p.bad
valid.p.bad:
  call void @pruv_panic_repr(i64 %tag.p, ptr @.str.4)
  unreachable
valid.p.ok:
  %empty.p = alloca { ptr, i64, i64 }
  store { ptr, i64, i64 } zeroinitializer, ptr %empty.p
  %active.p.1 = icmp eq i64 %tag.p, 1
  %field.p.1.0 = getelementptr %pruv_v_Packet__Text, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e1$002e0 = select i1 %active.p.1, ptr %field.p.1.0, ptr %empty.p
  %active.p.2 = icmp eq i64 %tag.p, 2
  %field.p.2.0 = getelementptr %pruv_v_Packet__Bytes, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e2$002e0 = select i1 %active.p.2, ptr %field.p.2.0, ptr %empty.p
  %active.p.3 = icmp eq i64 %tag.p, 3
  %field.p.3.0 = getelementptr %pruv_v_Packet__Numbers, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e3$002e0 = select i1 %active.p.3, ptr %field.p.3.0, ptr %empty.p
  %active.p.4 = icmp eq i64 %tag.p, 4
  %field.p.4.0 = getelementptr %pruv_v_Packet__Flags, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e4$002e0 = select i1 %active.p.4, ptr %field.p.4.0, ptr %empty.p
  %active.p.5 = icmp eq i64 %tag.p, 5
  %field.p.5.0 = getelementptr %pruv_v_Packet__Items, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e5$002e0 = select i1 %active.p.5, ptr %field.p.5.0, ptr %empty.p
  %active.p.6 = icmp eq i64 %tag.p, 6
  %field.p.6.0 = getelementptr %pruv_v_Packet__Record, ptr %a.p, i32 0, i32 1
  %field.p.6.0.0 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 0
  %field.p.6.0.1 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 1
  %field.p.6.0.2 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 2
  %a.$0025field$002ep$002e6$002e0$002e0 = select i1 %active.p.6, ptr %field.p.6.0.0, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e1 = select i1 %active.p.6, ptr %field.p.6.0.1, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e2 = select i1 %active.p.6, ptr %field.p.6.0.2, ptr %empty.p
  %active.p.7 = icmp eq i64 %tag.p, 7
  %field.p.7.0 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e7$002e0 = select i1 %active.p.7, ptr %field.p.7.0, ptr %empty.p
  %field.p.7.1 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 2
  %a.$0025field$002ep$002e7$002e1 = select i1 %active.p.7, ptr %field.p.7.1, ptr %empty.p
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e1$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e2$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e3$002e0, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e4$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e5$002e0, i64 40, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e6$002e0$002e1, i64 1, i64 1)
  %ln.p0 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok.0
len.bad.0:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.7)
  unreachable
len.ok.0:
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e6$002e0$002e0, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e7$002e1, i64 1)
  %v.$0025field$002ep$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e1$002e0
  %d.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 0
  %n.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e1$002e0, i64 %n.$0025field$002ep$002e1$002e0)
  %v.$0025field$002ep$002e4$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e4$002e0
  %d.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 0
  %n.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 1
  call void @pruv_check_bool(ptr %d.$0025field$002ep$002e4$002e0, i64 %n.$0025field$002ep$002e4$002e0)
  %d.$0025field$002ep$002e5$002e0 = load ptr, ptr %a.$0025field$002ep$002e5$002e0
  %np.$0025field$002ep$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e5$002e0, i32 0, i32 1
  %n.$0025field$002ep$002e5$002e0 = load i64, ptr %np.$0025field$002ep$002e5$002e0
  br label %scan.start.$0025field$002ep$002e5$002e0
  scan.start.$0025field$002ep$002e5$002e0:
  br label %scan.$0025field$002ep$002e5$002e0
  scan.$0025field$002ep$002e5$002e0:
  %i.$0025field$002ep$002e5$002e0 = phi i64 [ 0, %scan.start.$0025field$002ep$002e5$002e0 ], [ %next.$0025field$002ep$002e5$002e0, %item.$0025field$002ep$002e5$002e0 ]
  %end.$0025field$002ep$002e5$002e0 = icmp eq i64 %i.$0025field$002ep$002e5$002e0, %n.$0025field$002ep$002e5$002e0
  br i1 %end.$0025field$002ep$002e5$002e0, label %done.$0025field$002ep$002e5$002e0, label %item.$0025field$002ep$002e5$002e0
  item.$0025field$002ep$002e5$002e0:
  %field.$0025field$002ep$002e5$002e0.0 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 0
  call void @pruv_check_bool(ptr %field.$0025field$002ep$002e5$002e0.0, i64 1)
  %field.$0025field$002ep$002e5$002e0.1 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.$0025field$002ep$002e5$002e0.1, i64 1, i64 1)
  %field.$0025field$002ep$002e5$002e0.1.v = load { ptr, i64, i64 }, ptr %field.$0025field$002ep$002e5$002e0.1
  %field.$0025field$002ep$002e5$002e0.1.d = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 0
  %field.$0025field$002ep$002e5$002e0.1.n = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.$0025field$002ep$002e5$002e0.1.d, i64 %field.$0025field$002ep$002e5$002e0.1.n)
  %next.$0025field$002ep$002e5$002e0 = add i64 %i.$0025field$002ep$002e5$002e0, 1
  br label %scan.$0025field$002ep$002e5$002e0
  done.$0025field$002ep$002e5$002e0:
  %v.$0025field$002ep$002e6$002e0$002e1 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e6$002e0$002e1
  %d.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 0
  %n.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e6$002e0$002e1, i64 %n.$0025field$002ep$002e6$002e0$002e1)
  %d.overlap.$0025field$002ep$002e5$002e0 = load ptr, ptr %a.$0025field$002ep$002e5$002e0
  %np.overlap.$0025field$002ep$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e5$002e0, i32 0, i32 1
  %n.overlap.$0025field$002ep$002e5$002e0 = load i64, ptr %np.overlap.$0025field$002ep$002e5$002e0
  br label %scan.start.overlap.$0025field$002ep$002e5$002e0
  scan.start.overlap.$0025field$002ep$002e5$002e0:
  br label %scan.overlap.$0025field$002ep$002e5$002e0
  scan.overlap.$0025field$002ep$002e5$002e0:
  %i.overlap.$0025field$002ep$002e5$002e0 = phi i64 [ 0, %scan.start.overlap.$0025field$002ep$002e5$002e0 ], [ %next.overlap.$0025field$002ep$002e5$002e0, %latch.overlap.$0025field$002ep$002e5$002e0 ]
  %end.overlap.$0025field$002ep$002e5$002e0 = icmp eq i64 %i.overlap.$0025field$002ep$002e5$002e0, %n.overlap.$0025field$002ep$002e5$002e0
  br i1 %end.overlap.$0025field$002ep$002e5$002e0, label %done.overlap.$0025field$002ep$002e5$002e0, label %item.overlap.$0025field$002ep$002e5$002e0
  item.overlap.$0025field$002ep$002e5$002e0:
  %field.overlap.$0025field$002ep$002e5$002e0.0 = getelementptr %pruv_t_Item, ptr %d.overlap.$0025field$002ep$002e5$002e0, i64 %i.overlap.$0025field$002ep$002e5$002e0, i32 0
  %field.overlap.$0025field$002ep$002e5$002e0.1 = getelementptr %pruv_t_Item, ptr %d.overlap.$0025field$002ep$002e5$002e0, i64 %i.overlap.$0025field$002ep$002e5$002e0, i32 1
  %field.overlap.$0025field$002ep$002e5$002e0.1.ov = load { ptr, i64, i64 }, ptr %field.overlap.$0025field$002ep$002e5$002e0.1
  %field.overlap.$0025field$002ep$002e5$002e0.1.od = extractvalue { ptr, i64, i64 } %field.overlap.$0025field$002ep$002e5$002e0.1.ov, 0
  %field.overlap.$0025field$002ep$002e5$002e0.1.oc = extractvalue { ptr, i64, i64 } %field.overlap.$0025field$002ep$002e5$002e0.1.ov, 2
  %ovf.overlap.$0025field$002ep$002e5$002e0.1.0 = call i1 @pruv_overlap(ptr %field.overlap.$0025field$002ep$002e5$002e0.1.od, i64 %field.overlap.$0025field$002ep$002e5$002e0.1.oc, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  br i1 %ovf.overlap.$0025field$002ep$002e5$002e0.1.0, label %ovf.overlap.$0025field$002ep$002e5$002e0.1.0.bad, label %ovf.overlap.$0025field$002ep$002e5$002e0.1.0.ok
  ovf.overlap.$0025field$002ep$002e5$002e0.1.0.bad:
  call void @pruv_panic_requires(ptr @.str.5, ptr @.str.6)
  unreachable
  ovf.overlap.$0025field$002ep$002e5$002e0.1.0.ok:
  br label %latch.overlap.$0025field$002ep$002e5$002e0
  latch.overlap.$0025field$002ep$002e5$002e0:
  %next.overlap.$0025field$002ep$002e5$002e0 = add i64 %i.overlap.$0025field$002ep$002e5$002e0, 1
  br label %scan.overlap.$0025field$002ep$002e5$002e0
  done.overlap.$0025field$002ep$002e5$002e0:
  %buf.$0025field$002ep$002e1$002e0 = load ptr, ptr %a.$0025field$002ep$002e1$002e0
  %cp.$0025field$002ep$002e1$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e1$002e0, i32 0, i32 2
  %cap.$0025field$002ep$002e1$002e0 = load i64, ptr %cp.$0025field$002ep$002e1$002e0
  %buf.$0025field$002ep$002e2$002e0 = load ptr, ptr %a.$0025field$002ep$002e2$002e0
  %cp.$0025field$002ep$002e2$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e2$002e0, i32 0, i32 2
  %cap.$0025field$002ep$002e2$002e0 = load i64, ptr %cp.$0025field$002ep$002e2$002e0
  %buf.$0025field$002ep$002e3$002e0 = load ptr, ptr %a.$0025field$002ep$002e3$002e0
  %cp.$0025field$002ep$002e3$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e3$002e0, i32 0, i32 2
  %cap.$0025field$002ep$002e3$002e0 = load i64, ptr %cp.$0025field$002ep$002e3$002e0
  %buf.$0025field$002ep$002e4$002e0 = load ptr, ptr %a.$0025field$002ep$002e4$002e0
  %cp.$0025field$002ep$002e4$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e4$002e0, i32 0, i32 2
  %cap.$0025field$002ep$002e4$002e0 = load i64, ptr %cp.$0025field$002ep$002e4$002e0
  %buf.$0025field$002ep$002e5$002e0 = load ptr, ptr %a.$0025field$002ep$002e5$002e0
  %cp.$0025field$002ep$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e5$002e0, i32 0, i32 2
  %cap.$0025field$002ep$002e5$002e0 = load i64, ptr %cp.$0025field$002ep$002e5$002e0
  %buf.$0025field$002ep$002e6$002e0$002e1 = load ptr, ptr %a.$0025field$002ep$002e6$002e0$002e1
  %cp.$0025field$002ep$002e6$002e0$002e1 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e6$002e0$002e1, i32 0, i32 2
  %cap.$0025field$002ep$002e6$002e0$002e1 = load i64, ptr %cp.$0025field$002ep$002e6$002e0$002e1
  %ov.0 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %a.p, i64 48, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %buf.$0025field$002ep$002e1$002e0, i64 %cap.$0025field$002ep$002e1$002e0, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %buf.$0025field$002ep$002e2$002e0, i64 %cap.$0025field$002ep$002e2$002e0, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %buf.$0025field$002ep$002e3$002e0, i64 %cap.$0025field$002ep$002e3$002e0, i64 8)
  %ov.4 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %buf.$0025field$002ep$002e4$002e0, i64 %cap.$0025field$002ep$002e4$002e0, i64 1)
  %ov.5 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %buf.$0025field$002ep$002e5$002e0, i64 %cap.$0025field$002ep$002e5$002e0, i64 40)
  %ov.6 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %buf.$0025field$002ep$002e6$002e0$002e1, i64 %cap.$0025field$002ep$002e6$002e0$002e1, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  %ov.or.5 = or i1 %ov.or.4, %ov.5
  %ov.or.6 = or i1 %ov.or.5, %ov.6
  br i1 %ov.or.6, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.5, ptr @.str.6)
  unreachable
ovl.ok:
  %r = call i64 @overlap__pruv_body(ptr %a.b.a, i64 %a.b.n, ptr %a.p)
  ret i64 %r
}

define i64 @pruv_abi_overlap__typed(ptr %a.b.a, i64 %a.b.n, ptr %a.p) alwaysinline {
entry:
  %tag.p = load i64, ptr %a.p
  %valid.p = icmp ult i64 %tag.p, 8
  br i1 %valid.p, label %valid.p.ok, label %valid.p.bad
valid.p.bad:
  call void @pruv_panic_repr(i64 %tag.p, ptr @.str.4)
  unreachable
valid.p.ok:
  %empty.p = alloca { ptr, i64, i64 }
  store { ptr, i64, i64 } zeroinitializer, ptr %empty.p
  %active.p.1 = icmp eq i64 %tag.p, 1
  %field.p.1.0 = getelementptr %pruv_v_Packet__Text, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e1$002e0 = select i1 %active.p.1, ptr %field.p.1.0, ptr %empty.p
  %active.p.2 = icmp eq i64 %tag.p, 2
  %field.p.2.0 = getelementptr %pruv_v_Packet__Bytes, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e2$002e0 = select i1 %active.p.2, ptr %field.p.2.0, ptr %empty.p
  %active.p.3 = icmp eq i64 %tag.p, 3
  %field.p.3.0 = getelementptr %pruv_v_Packet__Numbers, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e3$002e0 = select i1 %active.p.3, ptr %field.p.3.0, ptr %empty.p
  %active.p.4 = icmp eq i64 %tag.p, 4
  %field.p.4.0 = getelementptr %pruv_v_Packet__Flags, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e4$002e0 = select i1 %active.p.4, ptr %field.p.4.0, ptr %empty.p
  %active.p.5 = icmp eq i64 %tag.p, 5
  %field.p.5.0 = getelementptr %pruv_v_Packet__Items, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e5$002e0 = select i1 %active.p.5, ptr %field.p.5.0, ptr %empty.p
  %active.p.6 = icmp eq i64 %tag.p, 6
  %field.p.6.0 = getelementptr %pruv_v_Packet__Record, ptr %a.p, i32 0, i32 1
  %field.p.6.0.0 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 0
  %field.p.6.0.1 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 1
  %field.p.6.0.2 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 2
  %a.$0025field$002ep$002e6$002e0$002e0 = select i1 %active.p.6, ptr %field.p.6.0.0, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e1 = select i1 %active.p.6, ptr %field.p.6.0.1, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e2 = select i1 %active.p.6, ptr %field.p.6.0.2, ptr %empty.p
  %active.p.7 = icmp eq i64 %tag.p, 7
  %field.p.7.0 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e7$002e0 = select i1 %active.p.7, ptr %field.p.7.0, ptr %empty.p
  %field.p.7.1 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 2
  %a.$0025field$002ep$002e7$002e1 = select i1 %active.p.7, ptr %field.p.7.1, ptr %empty.p
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e1$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e2$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e3$002e0, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e4$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e5$002e0, i64 40, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e6$002e0$002e1, i64 1, i64 1)
  %ln.p0 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok.0
len.bad.0:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.7)
  unreachable
len.ok.0:
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e6$002e0$002e0, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e7$002e1, i64 1)
  %v.$0025field$002ep$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e1$002e0
  %d.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 0
  %n.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e1$002e0, i64 %n.$0025field$002ep$002e1$002e0)
  %v.$0025field$002ep$002e4$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e4$002e0
  %d.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 0
  %n.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 1
  call void @pruv_check_bool(ptr %d.$0025field$002ep$002e4$002e0, i64 %n.$0025field$002ep$002e4$002e0)
  %d.$0025field$002ep$002e5$002e0 = load ptr, ptr %a.$0025field$002ep$002e5$002e0
  %np.$0025field$002ep$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e5$002e0, i32 0, i32 1
  %n.$0025field$002ep$002e5$002e0 = load i64, ptr %np.$0025field$002ep$002e5$002e0
  br label %scan.start.$0025field$002ep$002e5$002e0
  scan.start.$0025field$002ep$002e5$002e0:
  br label %scan.$0025field$002ep$002e5$002e0
  scan.$0025field$002ep$002e5$002e0:
  %i.$0025field$002ep$002e5$002e0 = phi i64 [ 0, %scan.start.$0025field$002ep$002e5$002e0 ], [ %next.$0025field$002ep$002e5$002e0, %item.$0025field$002ep$002e5$002e0 ]
  %end.$0025field$002ep$002e5$002e0 = icmp eq i64 %i.$0025field$002ep$002e5$002e0, %n.$0025field$002ep$002e5$002e0
  br i1 %end.$0025field$002ep$002e5$002e0, label %done.$0025field$002ep$002e5$002e0, label %item.$0025field$002ep$002e5$002e0
  item.$0025field$002ep$002e5$002e0:
  %field.$0025field$002ep$002e5$002e0.0 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 0
  call void @pruv_check_bool(ptr %field.$0025field$002ep$002e5$002e0.0, i64 1)
  %field.$0025field$002ep$002e5$002e0.1 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.$0025field$002ep$002e5$002e0.1, i64 1, i64 1)
  %field.$0025field$002ep$002e5$002e0.1.v = load { ptr, i64, i64 }, ptr %field.$0025field$002ep$002e5$002e0.1
  %field.$0025field$002ep$002e5$002e0.1.d = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 0
  %field.$0025field$002ep$002e5$002e0.1.n = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.$0025field$002ep$002e5$002e0.1.d, i64 %field.$0025field$002ep$002e5$002e0.1.n)
  %next.$0025field$002ep$002e5$002e0 = add i64 %i.$0025field$002ep$002e5$002e0, 1
  br label %scan.$0025field$002ep$002e5$002e0
  done.$0025field$002ep$002e5$002e0:
  %v.$0025field$002ep$002e6$002e0$002e1 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e6$002e0$002e1
  %d.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 0
  %n.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e6$002e0$002e1, i64 %n.$0025field$002ep$002e6$002e0$002e1)
  %d.overlap.$0025field$002ep$002e5$002e0 = load ptr, ptr %a.$0025field$002ep$002e5$002e0
  %np.overlap.$0025field$002ep$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e5$002e0, i32 0, i32 1
  %n.overlap.$0025field$002ep$002e5$002e0 = load i64, ptr %np.overlap.$0025field$002ep$002e5$002e0
  br label %scan.start.overlap.$0025field$002ep$002e5$002e0
  scan.start.overlap.$0025field$002ep$002e5$002e0:
  br label %scan.overlap.$0025field$002ep$002e5$002e0
  scan.overlap.$0025field$002ep$002e5$002e0:
  %i.overlap.$0025field$002ep$002e5$002e0 = phi i64 [ 0, %scan.start.overlap.$0025field$002ep$002e5$002e0 ], [ %next.overlap.$0025field$002ep$002e5$002e0, %latch.overlap.$0025field$002ep$002e5$002e0 ]
  %end.overlap.$0025field$002ep$002e5$002e0 = icmp eq i64 %i.overlap.$0025field$002ep$002e5$002e0, %n.overlap.$0025field$002ep$002e5$002e0
  br i1 %end.overlap.$0025field$002ep$002e5$002e0, label %done.overlap.$0025field$002ep$002e5$002e0, label %item.overlap.$0025field$002ep$002e5$002e0
  item.overlap.$0025field$002ep$002e5$002e0:
  %field.overlap.$0025field$002ep$002e5$002e0.0 = getelementptr %pruv_t_Item, ptr %d.overlap.$0025field$002ep$002e5$002e0, i64 %i.overlap.$0025field$002ep$002e5$002e0, i32 0
  %field.overlap.$0025field$002ep$002e5$002e0.1 = getelementptr %pruv_t_Item, ptr %d.overlap.$0025field$002ep$002e5$002e0, i64 %i.overlap.$0025field$002ep$002e5$002e0, i32 1
  %field.overlap.$0025field$002ep$002e5$002e0.1.ov = load { ptr, i64, i64 }, ptr %field.overlap.$0025field$002ep$002e5$002e0.1
  %field.overlap.$0025field$002ep$002e5$002e0.1.od = extractvalue { ptr, i64, i64 } %field.overlap.$0025field$002ep$002e5$002e0.1.ov, 0
  %field.overlap.$0025field$002ep$002e5$002e0.1.oc = extractvalue { ptr, i64, i64 } %field.overlap.$0025field$002ep$002e5$002e0.1.ov, 2
  %ovf.overlap.$0025field$002ep$002e5$002e0.1.0 = call i1 @pruv_overlap(ptr %field.overlap.$0025field$002ep$002e5$002e0.1.od, i64 %field.overlap.$0025field$002ep$002e5$002e0.1.oc, i64 1, ptr %a.b.a, i64 %a.b.n, i64 1)
  br i1 %ovf.overlap.$0025field$002ep$002e5$002e0.1.0, label %ovf.overlap.$0025field$002ep$002e5$002e0.1.0.bad, label %ovf.overlap.$0025field$002ep$002e5$002e0.1.0.ok
  ovf.overlap.$0025field$002ep$002e5$002e0.1.0.bad:
  call void @pruv_panic_requires(ptr @.str.5, ptr @.str.6)
  unreachable
  ovf.overlap.$0025field$002ep$002e5$002e0.1.0.ok:
  br label %latch.overlap.$0025field$002ep$002e5$002e0
  latch.overlap.$0025field$002ep$002e5$002e0:
  %next.overlap.$0025field$002ep$002e5$002e0 = add i64 %i.overlap.$0025field$002ep$002e5$002e0, 1
  br label %scan.overlap.$0025field$002ep$002e5$002e0
  done.overlap.$0025field$002ep$002e5$002e0:
  %buf.$0025field$002ep$002e1$002e0 = load ptr, ptr %a.$0025field$002ep$002e1$002e0
  %cp.$0025field$002ep$002e1$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e1$002e0, i32 0, i32 2
  %cap.$0025field$002ep$002e1$002e0 = load i64, ptr %cp.$0025field$002ep$002e1$002e0
  %buf.$0025field$002ep$002e2$002e0 = load ptr, ptr %a.$0025field$002ep$002e2$002e0
  %cp.$0025field$002ep$002e2$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e2$002e0, i32 0, i32 2
  %cap.$0025field$002ep$002e2$002e0 = load i64, ptr %cp.$0025field$002ep$002e2$002e0
  %buf.$0025field$002ep$002e3$002e0 = load ptr, ptr %a.$0025field$002ep$002e3$002e0
  %cp.$0025field$002ep$002e3$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e3$002e0, i32 0, i32 2
  %cap.$0025field$002ep$002e3$002e0 = load i64, ptr %cp.$0025field$002ep$002e3$002e0
  %buf.$0025field$002ep$002e4$002e0 = load ptr, ptr %a.$0025field$002ep$002e4$002e0
  %cp.$0025field$002ep$002e4$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e4$002e0, i32 0, i32 2
  %cap.$0025field$002ep$002e4$002e0 = load i64, ptr %cp.$0025field$002ep$002e4$002e0
  %buf.$0025field$002ep$002e5$002e0 = load ptr, ptr %a.$0025field$002ep$002e5$002e0
  %cp.$0025field$002ep$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e5$002e0, i32 0, i32 2
  %cap.$0025field$002ep$002e5$002e0 = load i64, ptr %cp.$0025field$002ep$002e5$002e0
  %buf.$0025field$002ep$002e6$002e0$002e1 = load ptr, ptr %a.$0025field$002ep$002e6$002e0$002e1
  %cp.$0025field$002ep$002e6$002e0$002e1 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e6$002e0$002e1, i32 0, i32 2
  %cap.$0025field$002ep$002e6$002e0$002e1 = load i64, ptr %cp.$0025field$002ep$002e6$002e0$002e1
  %ov.0 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %a.p, i64 48, i64 1)
  %ov.1 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %buf.$0025field$002ep$002e1$002e0, i64 %cap.$0025field$002ep$002e1$002e0, i64 1)
  %ov.2 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %buf.$0025field$002ep$002e2$002e0, i64 %cap.$0025field$002ep$002e2$002e0, i64 1)
  %ov.3 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %buf.$0025field$002ep$002e3$002e0, i64 %cap.$0025field$002ep$002e3$002e0, i64 8)
  %ov.4 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %buf.$0025field$002ep$002e4$002e0, i64 %cap.$0025field$002ep$002e4$002e0, i64 1)
  %ov.5 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %buf.$0025field$002ep$002e5$002e0, i64 %cap.$0025field$002ep$002e5$002e0, i64 40)
  %ov.6 = call i1 @pruv_overlap(ptr %a.b.a, i64 %a.b.n, i64 1, ptr %buf.$0025field$002ep$002e6$002e0$002e1, i64 %cap.$0025field$002ep$002e6$002e0$002e1, i64 1)
  %ov.or.1 = or i1 %ov.0, %ov.1
  %ov.or.2 = or i1 %ov.or.1, %ov.2
  %ov.or.3 = or i1 %ov.or.2, %ov.3
  %ov.or.4 = or i1 %ov.or.3, %ov.4
  %ov.or.5 = or i1 %ov.or.4, %ov.5
  %ov.or.6 = or i1 %ov.or.5, %ov.6
  br i1 %ov.or.6, label %ovl.bad, label %ovl.ok
ovl.bad:
  call void @pruv_panic_requires(ptr @.str.5, ptr @.str.6)
  unreachable
ovl.ok:
  %r = call i64 @overlap__pruv_body(ptr %a.b.a, i64 %a.b.n, ptr %a.p)
  ret i64 %r
}

define internal void @make__pruv_body(ptr %out, i64 %p.k) alwaysinline {
entry:
  %o0 = alloca %pruv_t_Packet
  %l1.b.a = alloca ptr
  %l1.b.b = alloca i64
  %l1.b.c = alloca i64
  %o2 = alloca %pruv_t_Packet
  %g3 = alloca i64
  %sp4 = alloca { ptr, i64, i64 }
  %o5 = alloca %pruv_t_Packet
  %g6 = alloca i8
  %sp7 = alloca { ptr, i64, i64 }
  %o8 = alloca %pruv_t_Packet
  %l9.item.a = alloca %pruv_t_Item
  %sp10 = alloca %pruv_t_Item
  %sp11 = alloca { ptr, i64, i64 }
  %o12 = alloca %pruv_t_Packet
  %o13 = alloca %pruv_t_Packet
  %o14 = alloca %pruv_t_Packet
  br label %start
start:
  %t1 = icmp eq i64 %p.k, 1
  br i1 %t1, label %then.1, label %endif.2
then.1:
  %t2 = icmp ule i64 2, 1099511627776
  br i1 %t2, label %ok.3, label %fail.4
fail.4:
  call void @pruv_handoff_cleanup()
  call void @pruv_string_stop(ptr @.str.9, i32 64)
  unreachable
ok.3:
  %t3 = call ptr @pruv_copy_v2(ptr @.str.8, i64 2, i64 1, i64 1)
  %t4 = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %t3, 0
  %t5 = insertvalue { ptr, i64, i64 } %t4, i64 2, 1
  %t6 = insertvalue { ptr, i64, i64 } %t5, i64 2, 2
  %t7 = insertvalue %pruv_v_Packet__Text zeroinitializer, i64 1, 0
  %t8 = insertvalue %pruv_v_Packet__Text %t7, { ptr, i64, i64 } %t6, 1
  store %pruv_t_Packet zeroinitializer, ptr %o0
  store %pruv_v_Packet__Text %t8, ptr %o0
  %t9 = load %pruv_t_Packet, ptr %o0
  store %pruv_t_Packet %t9, ptr %out
  ret void
endif.2:
  %t10 = icmp eq i64 %p.k, 2
  br i1 %t10, label %then.5, label %endif.6
then.5:
  %t11 = call ptr @pruv_alloc_u8(i64 2, i64 71)
  store ptr %t11, ptr %l1.b.a
  store i64 2, ptr %l1.b.b
  store i64 2, ptr %l1.b.c
  %t12 = load ptr, ptr %l1.b.a
  %t13 = load i64, ptr %l1.b.b
  %t14 = load i64, ptr %l1.b.c
  store ptr null, ptr %l1.b.a
  store i64 0, ptr %l1.b.b
  store i64 0, ptr %l1.b.c
  %t15 = insertvalue %pruv_v_Packet__Bytes zeroinitializer, i64 2, 0
  %t16 = insertvalue { ptr, i64, i64 } undef, ptr %t12, 0
  %t17 = insertvalue { ptr, i64, i64 } %t16, i64 %t13, 1
  %t18 = insertvalue { ptr, i64, i64 } %t17, i64 %t14, 2
  %t19 = insertvalue %pruv_v_Packet__Bytes %t15, { ptr, i64, i64 } %t18, 1
  store %pruv_t_Packet zeroinitializer, ptr %o2
  store %pruv_v_Packet__Bytes %t19, ptr %o2
  %t20 = load %pruv_t_Packet, ptr %o2
  %t21 = load ptr, ptr %l1.b.a
  %t22 = load i64, ptr %l1.b.b
  %t23 = load i64, ptr %l1.b.c
  call void @pruv_handoff_update(ptr %t21, ptr null, i64 0)
  call void @pruv_free_v2_nn(ptr %t21, i64 %t23, i64 1, i64 1)
  store %pruv_t_Packet %t20, ptr %out
  ret void
endif.6:
  %t24 = icmp eq i64 %p.k, 3
  br i1 %t24, label %then.7, label %endif.8
then.7:
  store i64 23, ptr %g3
  store { ptr, i64, i64 } zeroinitializer, ptr %sp4
  call void @pruv_vpush__i64(ptr %sp4, ptr %g3)
  %t25 = load { ptr, i64, i64 }, ptr %sp4
  %t26 = insertvalue %pruv_v_Packet__Numbers zeroinitializer, i64 3, 0
  %t27 = insertvalue %pruv_v_Packet__Numbers %t26, { ptr, i64, i64 } %t25, 1
  store %pruv_t_Packet zeroinitializer, ptr %o5
  store %pruv_v_Packet__Numbers %t27, ptr %o5
  %t28 = load %pruv_t_Packet, ptr %o5
  store %pruv_t_Packet %t28, ptr %out
  ret void
endif.8:
  %t29 = icmp eq i64 %p.k, 4
  br i1 %t29, label %then.9, label %endif.10
then.9:
  %t30 = zext i1 true to i8
  store i8 %t30, ptr %g6
  store { ptr, i64, i64 } zeroinitializer, ptr %sp7
  call void @pruv_vpush__bool(ptr %sp7, ptr %g6)
  %t31 = load { ptr, i64, i64 }, ptr %sp7
  %t32 = insertvalue %pruv_v_Packet__Flags zeroinitializer, i64 4, 0
  %t33 = insertvalue %pruv_v_Packet__Flags %t32, { ptr, i64, i64 } %t31, 1
  store %pruv_t_Packet zeroinitializer, ptr %o8
  store %pruv_v_Packet__Flags %t33, ptr %o8
  %t34 = load %pruv_t_Packet, ptr %o8
  store %pruv_t_Packet %t34, ptr %out
  ret void
endif.10:
  %t35 = icmp eq i64 %p.k, 5
  br i1 %t35, label %then.11, label %endif.12
then.11:
  %t36 = icmp ule i64 3, 1099511627776
  br i1 %t36, label %ok.13, label %fail.14
fail.14:
  call void @pruv_handoff_cleanup()
  call void @pruv_string_stop(ptr @.str.9, i32 64)
  unreachable
ok.13:
  %t37 = call ptr @pruv_copy_v2(ptr @.str.10, i64 3, i64 1, i64 1)
  %t38 = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %t37, 0
  %t39 = insertvalue { ptr, i64, i64 } %t38, i64 3, 1
  %t40 = insertvalue { ptr, i64, i64 } %t39, i64 3, 2
  %t41 = insertvalue %pruv_t_Item zeroinitializer, i1 true, 0
  %t42 = insertvalue %pruv_t_Item %t41, { ptr, i64, i64 } %t40, 1
  %t43 = insertvalue %pruv_t_Item %t42, i16 511, 2
  store %pruv_t_Item %t43, ptr %l9.item.a
  %t44 = load %pruv_t_Item, ptr %l9.item.a
  store %pruv_t_Item zeroinitializer, ptr %l9.item.a
  store %pruv_t_Item %t44, ptr %sp10
  store { ptr, i64, i64 } zeroinitializer, ptr %sp11
  call void @pruv_vpush__Item(ptr %sp11, ptr %sp10)
  %t45 = load { ptr, i64, i64 }, ptr %sp11
  %t46 = insertvalue %pruv_v_Packet__Items zeroinitializer, i64 5, 0
  %t47 = insertvalue %pruv_v_Packet__Items %t46, { ptr, i64, i64 } %t45, 1
  store %pruv_t_Packet zeroinitializer, ptr %o12
  store %pruv_v_Packet__Items %t47, ptr %o12
  %t48 = load %pruv_t_Packet, ptr %o12
  call void @pruv_drop__Item(ptr %l9.item.a)
  store %pruv_t_Packet %t48, ptr %out
  ret void
endif.12:
  %t49 = icmp eq i64 %p.k, 6
  br i1 %t49, label %then.15, label %endif.16
then.15:
  %t50 = icmp ule i64 4, 1099511627776
  br i1 %t50, label %ok.17, label %fail.18
fail.18:
  call void @pruv_handoff_cleanup()
  call void @pruv_string_stop(ptr @.str.9, i32 64)
  unreachable
ok.17:
  %t51 = call ptr @pruv_copy_v2(ptr @.str.11, i64 4, i64 1, i64 1)
  %t52 = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %t51, 0
  %t53 = insertvalue { ptr, i64, i64 } %t52, i64 4, 1
  %t54 = insertvalue { ptr, i64, i64 } %t53, i64 4, 2
  %t55 = insertvalue %pruv_t_Item zeroinitializer, i1 false, 0
  %t56 = insertvalue %pruv_t_Item %t55, { ptr, i64, i64 } %t54, 1
  %t57 = insertvalue %pruv_t_Item %t56, i16 513, 2
  %t58 = insertvalue %pruv_v_Packet__Record zeroinitializer, i64 6, 0
  %t59 = insertvalue %pruv_v_Packet__Record %t58, %pruv_t_Item %t57, 1
  store %pruv_t_Packet zeroinitializer, ptr %o13
  store %pruv_v_Packet__Record %t59, ptr %o13
  %t60 = load %pruv_t_Packet, ptr %o13
  store %pruv_t_Packet %t60, ptr %out
  ret void
endif.16:
  %t61 = icmp eq i64 %p.k, 7
  br i1 %t61, label %then.19, label %endif.20
then.19:
  %t62 = insertvalue %pruv_v_Packet__Scalar zeroinitializer, i64 7, 0
  %t63 = insertvalue %pruv_v_Packet__Scalar %t62, i64 37, 1
  %t64 = insertvalue %pruv_v_Packet__Scalar %t63, i1 true, 2
  store %pruv_t_Packet zeroinitializer, ptr %o14
  store %pruv_v_Packet__Scalar %t64, ptr %o14
  %t65 = load %pruv_t_Packet, ptr %o14
  store %pruv_t_Packet %t65, ptr %out
  ret void
endif.20:
  %t66 = insertvalue %pruv_t_Packet zeroinitializer, i64 0, 0
  store %pruv_t_Packet %t66, ptr %out
  ret void
}

define void @pruv_abi_make(i64 %a.k, ptr %out) {
entry:
  %result.buf = alloca %pruv_t_Packet
  call void @make__pruv_body(ptr %result.buf, i64 %a.k)
  %result.value = load %pruv_t_Packet, ptr %result.buf
  store %pruv_t_Packet %result.value, ptr %out
  ret void
}

define void @pruv_abi_make__typed(i64 %a.k, ptr %out) alwaysinline {
entry:
  %result.buf = alloca %pruv_t_Packet
  call void @make__pruv_body(ptr %result.buf, i64 %a.k)
  %result.value = load %pruv_t_Packet, ptr %result.buf
  store %pruv_t_Packet %result.value, ptr %out
  ret void
}

define internal i64 @discard__pruv_body(ptr %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = call i64 @read__pruv_body(ptr %p.p)
  call void @pruv_drop__Packet(ptr %p.p)
  ret i64 %t1
}

define i64 @pruv_abi_discard(ptr %a.p) {
entry:
  %tag.p = load i64, ptr %a.p
  %valid.p = icmp ult i64 %tag.p, 8
  br i1 %valid.p, label %valid.p.ok, label %valid.p.bad
valid.p.bad:
  call void @pruv_panic_repr(i64 %tag.p, ptr @.str.4)
  unreachable
valid.p.ok:
  %empty.p = alloca { ptr, i64, i64 }
  store { ptr, i64, i64 } zeroinitializer, ptr %empty.p
  %active.p.1 = icmp eq i64 %tag.p, 1
  %field.p.1.0 = getelementptr %pruv_v_Packet__Text, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e1$002e0 = select i1 %active.p.1, ptr %field.p.1.0, ptr %empty.p
  %active.p.2 = icmp eq i64 %tag.p, 2
  %field.p.2.0 = getelementptr %pruv_v_Packet__Bytes, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e2$002e0 = select i1 %active.p.2, ptr %field.p.2.0, ptr %empty.p
  %active.p.3 = icmp eq i64 %tag.p, 3
  %field.p.3.0 = getelementptr %pruv_v_Packet__Numbers, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e3$002e0 = select i1 %active.p.3, ptr %field.p.3.0, ptr %empty.p
  %active.p.4 = icmp eq i64 %tag.p, 4
  %field.p.4.0 = getelementptr %pruv_v_Packet__Flags, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e4$002e0 = select i1 %active.p.4, ptr %field.p.4.0, ptr %empty.p
  %active.p.5 = icmp eq i64 %tag.p, 5
  %field.p.5.0 = getelementptr %pruv_v_Packet__Items, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e5$002e0 = select i1 %active.p.5, ptr %field.p.5.0, ptr %empty.p
  %active.p.6 = icmp eq i64 %tag.p, 6
  %field.p.6.0 = getelementptr %pruv_v_Packet__Record, ptr %a.p, i32 0, i32 1
  %field.p.6.0.0 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 0
  %field.p.6.0.1 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 1
  %field.p.6.0.2 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 2
  %a.$0025field$002ep$002e6$002e0$002e0 = select i1 %active.p.6, ptr %field.p.6.0.0, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e1 = select i1 %active.p.6, ptr %field.p.6.0.1, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e2 = select i1 %active.p.6, ptr %field.p.6.0.2, ptr %empty.p
  %active.p.7 = icmp eq i64 %tag.p, 7
  %field.p.7.0 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e7$002e0 = select i1 %active.p.7, ptr %field.p.7.0, ptr %empty.p
  %field.p.7.1 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 2
  %a.$0025field$002ep$002e7$002e1 = select i1 %active.p.7, ptr %field.p.7.1, ptr %empty.p
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e1$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e2$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e3$002e0, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e4$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e5$002e0, i64 40, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e6$002e0$002e1, i64 1, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e6$002e0$002e0, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e7$002e1, i64 1)
  %v.$0025field$002ep$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e1$002e0
  %d.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 0
  %n.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e1$002e0, i64 %n.$0025field$002ep$002e1$002e0)
  %v.$0025field$002ep$002e4$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e4$002e0
  %d.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 0
  %n.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 1
  call void @pruv_check_bool(ptr %d.$0025field$002ep$002e4$002e0, i64 %n.$0025field$002ep$002e4$002e0)
  %d.$0025field$002ep$002e5$002e0 = load ptr, ptr %a.$0025field$002ep$002e5$002e0
  %np.$0025field$002ep$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e5$002e0, i32 0, i32 1
  %n.$0025field$002ep$002e5$002e0 = load i64, ptr %np.$0025field$002ep$002e5$002e0
  br label %scan.start.$0025field$002ep$002e5$002e0
  scan.start.$0025field$002ep$002e5$002e0:
  br label %scan.$0025field$002ep$002e5$002e0
  scan.$0025field$002ep$002e5$002e0:
  %i.$0025field$002ep$002e5$002e0 = phi i64 [ 0, %scan.start.$0025field$002ep$002e5$002e0 ], [ %next.$0025field$002ep$002e5$002e0, %item.$0025field$002ep$002e5$002e0 ]
  %end.$0025field$002ep$002e5$002e0 = icmp eq i64 %i.$0025field$002ep$002e5$002e0, %n.$0025field$002ep$002e5$002e0
  br i1 %end.$0025field$002ep$002e5$002e0, label %done.$0025field$002ep$002e5$002e0, label %item.$0025field$002ep$002e5$002e0
  item.$0025field$002ep$002e5$002e0:
  %field.$0025field$002ep$002e5$002e0.0 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 0
  call void @pruv_check_bool(ptr %field.$0025field$002ep$002e5$002e0.0, i64 1)
  %field.$0025field$002ep$002e5$002e0.1 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.$0025field$002ep$002e5$002e0.1, i64 1, i64 1)
  %field.$0025field$002ep$002e5$002e0.1.v = load { ptr, i64, i64 }, ptr %field.$0025field$002ep$002e5$002e0.1
  %field.$0025field$002ep$002e5$002e0.1.d = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 0
  %field.$0025field$002ep$002e5$002e0.1.n = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.$0025field$002ep$002e5$002e0.1.d, i64 %field.$0025field$002ep$002e5$002e0.1.n)
  %next.$0025field$002ep$002e5$002e0 = add i64 %i.$0025field$002ep$002e5$002e0, 1
  br label %scan.$0025field$002ep$002e5$002e0
  done.$0025field$002ep$002e5$002e0:
  %v.$0025field$002ep$002e6$002e0$002e1 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e6$002e0$002e1
  %d.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 0
  %n.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e6$002e0$002e1, i64 %n.$0025field$002ep$002e6$002e0$002e1)
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.$0025field$002ep$002e1$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e1$002e0, ptr %a.$0025field$002ep$002e1$002e0, i64 1)
  %handoff.slot.$0025field$002ep$002e2$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e2$002e0, ptr %a.$0025field$002ep$002e2$002e0, i64 1)
  %handoff.slot.$0025field$002ep$002e3$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e3$002e0, ptr %a.$0025field$002ep$002e3$002e0, i64 8)
  %handoff.slot.$0025field$002ep$002e4$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e4$002e0, ptr %a.$0025field$002ep$002e4$002e0, i64 1)
  %handoff.slot.$0025field$002ep$002e5$002e0 = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.$0025field$002ep$002e5$002e0, ptr %a.$0025field$002ep$002e5$002e0, i64 40, ptr @pruv_vdrop__Item)
  %handoff.slot.$0025field$002ep$002e6$002e0$002e1 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e6$002e0$002e1, ptr %a.$0025field$002ep$002e6$002e0$002e1, i64 1)
  %r = call i64 @discard__pruv_body(ptr %a.p)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define i64 @pruv_abi_discard__typed(ptr %a.p) alwaysinline {
entry:
  %tag.p = load i64, ptr %a.p
  %valid.p = icmp ult i64 %tag.p, 8
  br i1 %valid.p, label %valid.p.ok, label %valid.p.bad
valid.p.bad:
  call void @pruv_panic_repr(i64 %tag.p, ptr @.str.4)
  unreachable
valid.p.ok:
  %empty.p = alloca { ptr, i64, i64 }
  store { ptr, i64, i64 } zeroinitializer, ptr %empty.p
  %active.p.1 = icmp eq i64 %tag.p, 1
  %field.p.1.0 = getelementptr %pruv_v_Packet__Text, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e1$002e0 = select i1 %active.p.1, ptr %field.p.1.0, ptr %empty.p
  %active.p.2 = icmp eq i64 %tag.p, 2
  %field.p.2.0 = getelementptr %pruv_v_Packet__Bytes, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e2$002e0 = select i1 %active.p.2, ptr %field.p.2.0, ptr %empty.p
  %active.p.3 = icmp eq i64 %tag.p, 3
  %field.p.3.0 = getelementptr %pruv_v_Packet__Numbers, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e3$002e0 = select i1 %active.p.3, ptr %field.p.3.0, ptr %empty.p
  %active.p.4 = icmp eq i64 %tag.p, 4
  %field.p.4.0 = getelementptr %pruv_v_Packet__Flags, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e4$002e0 = select i1 %active.p.4, ptr %field.p.4.0, ptr %empty.p
  %active.p.5 = icmp eq i64 %tag.p, 5
  %field.p.5.0 = getelementptr %pruv_v_Packet__Items, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e5$002e0 = select i1 %active.p.5, ptr %field.p.5.0, ptr %empty.p
  %active.p.6 = icmp eq i64 %tag.p, 6
  %field.p.6.0 = getelementptr %pruv_v_Packet__Record, ptr %a.p, i32 0, i32 1
  %field.p.6.0.0 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 0
  %field.p.6.0.1 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 1
  %field.p.6.0.2 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 2
  %a.$0025field$002ep$002e6$002e0$002e0 = select i1 %active.p.6, ptr %field.p.6.0.0, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e1 = select i1 %active.p.6, ptr %field.p.6.0.1, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e2 = select i1 %active.p.6, ptr %field.p.6.0.2, ptr %empty.p
  %active.p.7 = icmp eq i64 %tag.p, 7
  %field.p.7.0 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e7$002e0 = select i1 %active.p.7, ptr %field.p.7.0, ptr %empty.p
  %field.p.7.1 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 2
  %a.$0025field$002ep$002e7$002e1 = select i1 %active.p.7, ptr %field.p.7.1, ptr %empty.p
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e1$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e2$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e3$002e0, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e4$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e5$002e0, i64 40, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e6$002e0$002e1, i64 1, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e6$002e0$002e0, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e7$002e1, i64 1)
  %v.$0025field$002ep$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e1$002e0
  %d.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 0
  %n.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e1$002e0, i64 %n.$0025field$002ep$002e1$002e0)
  %v.$0025field$002ep$002e4$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e4$002e0
  %d.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 0
  %n.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 1
  call void @pruv_check_bool(ptr %d.$0025field$002ep$002e4$002e0, i64 %n.$0025field$002ep$002e4$002e0)
  %d.$0025field$002ep$002e5$002e0 = load ptr, ptr %a.$0025field$002ep$002e5$002e0
  %np.$0025field$002ep$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e5$002e0, i32 0, i32 1
  %n.$0025field$002ep$002e5$002e0 = load i64, ptr %np.$0025field$002ep$002e5$002e0
  br label %scan.start.$0025field$002ep$002e5$002e0
  scan.start.$0025field$002ep$002e5$002e0:
  br label %scan.$0025field$002ep$002e5$002e0
  scan.$0025field$002ep$002e5$002e0:
  %i.$0025field$002ep$002e5$002e0 = phi i64 [ 0, %scan.start.$0025field$002ep$002e5$002e0 ], [ %next.$0025field$002ep$002e5$002e0, %item.$0025field$002ep$002e5$002e0 ]
  %end.$0025field$002ep$002e5$002e0 = icmp eq i64 %i.$0025field$002ep$002e5$002e0, %n.$0025field$002ep$002e5$002e0
  br i1 %end.$0025field$002ep$002e5$002e0, label %done.$0025field$002ep$002e5$002e0, label %item.$0025field$002ep$002e5$002e0
  item.$0025field$002ep$002e5$002e0:
  %field.$0025field$002ep$002e5$002e0.0 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 0
  call void @pruv_check_bool(ptr %field.$0025field$002ep$002e5$002e0.0, i64 1)
  %field.$0025field$002ep$002e5$002e0.1 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.$0025field$002ep$002e5$002e0.1, i64 1, i64 1)
  %field.$0025field$002ep$002e5$002e0.1.v = load { ptr, i64, i64 }, ptr %field.$0025field$002ep$002e5$002e0.1
  %field.$0025field$002ep$002e5$002e0.1.d = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 0
  %field.$0025field$002ep$002e5$002e0.1.n = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.$0025field$002ep$002e5$002e0.1.d, i64 %field.$0025field$002ep$002e5$002e0.1.n)
  %next.$0025field$002ep$002e5$002e0 = add i64 %i.$0025field$002ep$002e5$002e0, 1
  br label %scan.$0025field$002ep$002e5$002e0
  done.$0025field$002ep$002e5$002e0:
  %v.$0025field$002ep$002e6$002e0$002e1 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e6$002e0$002e1
  %d.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 0
  %n.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e6$002e0$002e1, i64 %n.$0025field$002ep$002e6$002e0$002e1)
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.$0025field$002ep$002e1$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e1$002e0, ptr %a.$0025field$002ep$002e1$002e0, i64 1)
  %handoff.slot.$0025field$002ep$002e2$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e2$002e0, ptr %a.$0025field$002ep$002e2$002e0, i64 1)
  %handoff.slot.$0025field$002ep$002e3$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e3$002e0, ptr %a.$0025field$002ep$002e3$002e0, i64 8)
  %handoff.slot.$0025field$002ep$002e4$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e4$002e0, ptr %a.$0025field$002ep$002e4$002e0, i64 1)
  %handoff.slot.$0025field$002ep$002e5$002e0 = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.$0025field$002ep$002e5$002e0, ptr %a.$0025field$002ep$002e5$002e0, i64 40, ptr @pruv_vdrop__Item)
  %handoff.slot.$0025field$002ep$002e6$002e0$002e1 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e6$002e0$002e1, ptr %a.$0025field$002ep$002e6$002e0$002e1, i64 1)
  %r = call i64 @discard__pruv_body(ptr %a.p)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define internal void @keep__pruv_body(ptr %out, ptr %p.p, i1 %p.ok) alwaysinline {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Packet, ptr %p.p
  store %pruv_t_Packet zeroinitializer, ptr %p.p
  call void @pruv_drop__Packet(ptr %p.p)
  store %pruv_t_Packet %t1, ptr %out
  ret void
}

define internal void @keep__pruv_entry(ptr %out, ptr %p.p, i1 %p.ok) alwaysinline {
entry:
  %req.budget = alloca i64
  br label %start
start:
  store i64 1073741824, ptr %req.budget
  br i1 %p.ok, label %ok.1, label %fail.2
fail.2:
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr @.str.12, ptr @.str.8)
  unreachable
ok.1:
  call void @keep__pruv_body(ptr %out, ptr %p.p, i1 %p.ok)
  ret void
}

define void @pruv_abi_keep(ptr %a.p, i64 %a.ok, ptr %out) {
entry:
  %tag.p = load i64, ptr %a.p
  %valid.p = icmp ult i64 %tag.p, 8
  br i1 %valid.p, label %valid.p.ok, label %valid.p.bad
valid.p.bad:
  call void @pruv_panic_repr(i64 %tag.p, ptr @.str.4)
  unreachable
valid.p.ok:
  %empty.p = alloca { ptr, i64, i64 }
  store { ptr, i64, i64 } zeroinitializer, ptr %empty.p
  %active.p.1 = icmp eq i64 %tag.p, 1
  %field.p.1.0 = getelementptr %pruv_v_Packet__Text, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e1$002e0 = select i1 %active.p.1, ptr %field.p.1.0, ptr %empty.p
  %active.p.2 = icmp eq i64 %tag.p, 2
  %field.p.2.0 = getelementptr %pruv_v_Packet__Bytes, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e2$002e0 = select i1 %active.p.2, ptr %field.p.2.0, ptr %empty.p
  %active.p.3 = icmp eq i64 %tag.p, 3
  %field.p.3.0 = getelementptr %pruv_v_Packet__Numbers, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e3$002e0 = select i1 %active.p.3, ptr %field.p.3.0, ptr %empty.p
  %active.p.4 = icmp eq i64 %tag.p, 4
  %field.p.4.0 = getelementptr %pruv_v_Packet__Flags, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e4$002e0 = select i1 %active.p.4, ptr %field.p.4.0, ptr %empty.p
  %active.p.5 = icmp eq i64 %tag.p, 5
  %field.p.5.0 = getelementptr %pruv_v_Packet__Items, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e5$002e0 = select i1 %active.p.5, ptr %field.p.5.0, ptr %empty.p
  %active.p.6 = icmp eq i64 %tag.p, 6
  %field.p.6.0 = getelementptr %pruv_v_Packet__Record, ptr %a.p, i32 0, i32 1
  %field.p.6.0.0 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 0
  %field.p.6.0.1 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 1
  %field.p.6.0.2 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 2
  %a.$0025field$002ep$002e6$002e0$002e0 = select i1 %active.p.6, ptr %field.p.6.0.0, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e1 = select i1 %active.p.6, ptr %field.p.6.0.1, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e2 = select i1 %active.p.6, ptr %field.p.6.0.2, ptr %empty.p
  %active.p.7 = icmp eq i64 %tag.p, 7
  %field.p.7.0 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e7$002e0 = select i1 %active.p.7, ptr %field.p.7.0, ptr %empty.p
  %field.p.7.1 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 2
  %a.$0025field$002ep$002e7$002e1 = select i1 %active.p.7, ptr %field.p.7.1, ptr %empty.p
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e1$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e2$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e3$002e0, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e4$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e5$002e0, i64 40, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e6$002e0$002e1, i64 1, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e6$002e0$002e0, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e7$002e1, i64 1)
  %v.$0025field$002ep$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e1$002e0
  %d.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 0
  %n.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e1$002e0, i64 %n.$0025field$002ep$002e1$002e0)
  %v.$0025field$002ep$002e4$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e4$002e0
  %d.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 0
  %n.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 1
  call void @pruv_check_bool(ptr %d.$0025field$002ep$002e4$002e0, i64 %n.$0025field$002ep$002e4$002e0)
  %d.$0025field$002ep$002e5$002e0 = load ptr, ptr %a.$0025field$002ep$002e5$002e0
  %np.$0025field$002ep$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e5$002e0, i32 0, i32 1
  %n.$0025field$002ep$002e5$002e0 = load i64, ptr %np.$0025field$002ep$002e5$002e0
  br label %scan.start.$0025field$002ep$002e5$002e0
  scan.start.$0025field$002ep$002e5$002e0:
  br label %scan.$0025field$002ep$002e5$002e0
  scan.$0025field$002ep$002e5$002e0:
  %i.$0025field$002ep$002e5$002e0 = phi i64 [ 0, %scan.start.$0025field$002ep$002e5$002e0 ], [ %next.$0025field$002ep$002e5$002e0, %item.$0025field$002ep$002e5$002e0 ]
  %end.$0025field$002ep$002e5$002e0 = icmp eq i64 %i.$0025field$002ep$002e5$002e0, %n.$0025field$002ep$002e5$002e0
  br i1 %end.$0025field$002ep$002e5$002e0, label %done.$0025field$002ep$002e5$002e0, label %item.$0025field$002ep$002e5$002e0
  item.$0025field$002ep$002e5$002e0:
  %field.$0025field$002ep$002e5$002e0.0 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 0
  call void @pruv_check_bool(ptr %field.$0025field$002ep$002e5$002e0.0, i64 1)
  %field.$0025field$002ep$002e5$002e0.1 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.$0025field$002ep$002e5$002e0.1, i64 1, i64 1)
  %field.$0025field$002ep$002e5$002e0.1.v = load { ptr, i64, i64 }, ptr %field.$0025field$002ep$002e5$002e0.1
  %field.$0025field$002ep$002e5$002e0.1.d = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 0
  %field.$0025field$002ep$002e5$002e0.1.n = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.$0025field$002ep$002e5$002e0.1.d, i64 %field.$0025field$002ep$002e5$002e0.1.n)
  %next.$0025field$002ep$002e5$002e0 = add i64 %i.$0025field$002ep$002e5$002e0, 1
  br label %scan.$0025field$002ep$002e5$002e0
  done.$0025field$002ep$002e5$002e0:
  %v.$0025field$002ep$002e6$002e0$002e1 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e6$002e0$002e1
  %d.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 0
  %n.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e6$002e0$002e1, i64 %n.$0025field$002ep$002e6$002e0$002e1)
  %c.ok = icmp ne i64 %a.ok, 0
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.$0025field$002ep$002e1$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e1$002e0, ptr %a.$0025field$002ep$002e1$002e0, i64 1)
  %handoff.slot.$0025field$002ep$002e2$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e2$002e0, ptr %a.$0025field$002ep$002e2$002e0, i64 1)
  %handoff.slot.$0025field$002ep$002e3$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e3$002e0, ptr %a.$0025field$002ep$002e3$002e0, i64 8)
  %handoff.slot.$0025field$002ep$002e4$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e4$002e0, ptr %a.$0025field$002ep$002e4$002e0, i64 1)
  %handoff.slot.$0025field$002ep$002e5$002e0 = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.$0025field$002ep$002e5$002e0, ptr %a.$0025field$002ep$002e5$002e0, i64 40, ptr @pruv_vdrop__Item)
  %handoff.slot.$0025field$002ep$002e6$002e0$002e1 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e6$002e0$002e1, ptr %a.$0025field$002ep$002e6$002e0$002e1, i64 1)
  %result.buf = alloca %pruv_t_Packet
  call void @keep__pruv_entry(ptr %result.buf, ptr %a.p, i1 %c.ok)
  %result.value = load %pruv_t_Packet, ptr %result.buf
  store %pruv_t_Packet %result.value, ptr %out
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define void @pruv_abi_keep__typed(ptr %a.p, i64 %a.ok, ptr %out) alwaysinline {
entry:
  %tag.p = load i64, ptr %a.p
  %valid.p = icmp ult i64 %tag.p, 8
  br i1 %valid.p, label %valid.p.ok, label %valid.p.bad
valid.p.bad:
  call void @pruv_panic_repr(i64 %tag.p, ptr @.str.4)
  unreachable
valid.p.ok:
  %empty.p = alloca { ptr, i64, i64 }
  store { ptr, i64, i64 } zeroinitializer, ptr %empty.p
  %active.p.1 = icmp eq i64 %tag.p, 1
  %field.p.1.0 = getelementptr %pruv_v_Packet__Text, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e1$002e0 = select i1 %active.p.1, ptr %field.p.1.0, ptr %empty.p
  %active.p.2 = icmp eq i64 %tag.p, 2
  %field.p.2.0 = getelementptr %pruv_v_Packet__Bytes, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e2$002e0 = select i1 %active.p.2, ptr %field.p.2.0, ptr %empty.p
  %active.p.3 = icmp eq i64 %tag.p, 3
  %field.p.3.0 = getelementptr %pruv_v_Packet__Numbers, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e3$002e0 = select i1 %active.p.3, ptr %field.p.3.0, ptr %empty.p
  %active.p.4 = icmp eq i64 %tag.p, 4
  %field.p.4.0 = getelementptr %pruv_v_Packet__Flags, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e4$002e0 = select i1 %active.p.4, ptr %field.p.4.0, ptr %empty.p
  %active.p.5 = icmp eq i64 %tag.p, 5
  %field.p.5.0 = getelementptr %pruv_v_Packet__Items, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e5$002e0 = select i1 %active.p.5, ptr %field.p.5.0, ptr %empty.p
  %active.p.6 = icmp eq i64 %tag.p, 6
  %field.p.6.0 = getelementptr %pruv_v_Packet__Record, ptr %a.p, i32 0, i32 1
  %field.p.6.0.0 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 0
  %field.p.6.0.1 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 1
  %field.p.6.0.2 = getelementptr %pruv_t_Item, ptr %field.p.6.0, i32 0, i32 2
  %a.$0025field$002ep$002e6$002e0$002e0 = select i1 %active.p.6, ptr %field.p.6.0.0, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e1 = select i1 %active.p.6, ptr %field.p.6.0.1, ptr %empty.p
  %a.$0025field$002ep$002e6$002e0$002e2 = select i1 %active.p.6, ptr %field.p.6.0.2, ptr %empty.p
  %active.p.7 = icmp eq i64 %tag.p, 7
  %field.p.7.0 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 1
  %a.$0025field$002ep$002e7$002e0 = select i1 %active.p.7, ptr %field.p.7.0, ptr %empty.p
  %field.p.7.1 = getelementptr %pruv_v_Packet__Scalar, ptr %a.p, i32 0, i32 2
  %a.$0025field$002ep$002e7$002e1 = select i1 %active.p.7, ptr %field.p.7.1, ptr %empty.p
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e1$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e2$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e3$002e0, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e4$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e5$002e0, i64 40, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002ep$002e6$002e0$002e1, i64 1, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e6$002e0$002e0, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002ep$002e7$002e1, i64 1)
  %v.$0025field$002ep$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e1$002e0
  %d.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 0
  %n.$0025field$002ep$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e1$002e0, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e1$002e0, i64 %n.$0025field$002ep$002e1$002e0)
  %v.$0025field$002ep$002e4$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e4$002e0
  %d.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 0
  %n.$0025field$002ep$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e4$002e0, 1
  call void @pruv_check_bool(ptr %d.$0025field$002ep$002e4$002e0, i64 %n.$0025field$002ep$002e4$002e0)
  %d.$0025field$002ep$002e5$002e0 = load ptr, ptr %a.$0025field$002ep$002e5$002e0
  %np.$0025field$002ep$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e5$002e0, i32 0, i32 1
  %n.$0025field$002ep$002e5$002e0 = load i64, ptr %np.$0025field$002ep$002e5$002e0
  br label %scan.start.$0025field$002ep$002e5$002e0
  scan.start.$0025field$002ep$002e5$002e0:
  br label %scan.$0025field$002ep$002e5$002e0
  scan.$0025field$002ep$002e5$002e0:
  %i.$0025field$002ep$002e5$002e0 = phi i64 [ 0, %scan.start.$0025field$002ep$002e5$002e0 ], [ %next.$0025field$002ep$002e5$002e0, %item.$0025field$002ep$002e5$002e0 ]
  %end.$0025field$002ep$002e5$002e0 = icmp eq i64 %i.$0025field$002ep$002e5$002e0, %n.$0025field$002ep$002e5$002e0
  br i1 %end.$0025field$002ep$002e5$002e0, label %done.$0025field$002ep$002e5$002e0, label %item.$0025field$002ep$002e5$002e0
  item.$0025field$002ep$002e5$002e0:
  %field.$0025field$002ep$002e5$002e0.0 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 0
  call void @pruv_check_bool(ptr %field.$0025field$002ep$002e5$002e0.0, i64 1)
  %field.$0025field$002ep$002e5$002e0.1 = getelementptr %pruv_t_Item, ptr %d.$0025field$002ep$002e5$002e0, i64 %i.$0025field$002ep$002e5$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.$0025field$002ep$002e5$002e0.1, i64 1, i64 1)
  %field.$0025field$002ep$002e5$002e0.1.v = load { ptr, i64, i64 }, ptr %field.$0025field$002ep$002e5$002e0.1
  %field.$0025field$002ep$002e5$002e0.1.d = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 0
  %field.$0025field$002ep$002e5$002e0.1.n = extractvalue { ptr, i64, i64 } %field.$0025field$002ep$002e5$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.$0025field$002ep$002e5$002e0.1.d, i64 %field.$0025field$002ep$002e5$002e0.1.n)
  %next.$0025field$002ep$002e5$002e0 = add i64 %i.$0025field$002ep$002e5$002e0, 1
  br label %scan.$0025field$002ep$002e5$002e0
  done.$0025field$002ep$002e5$002e0:
  %v.$0025field$002ep$002e6$002e0$002e1 = load { ptr, i64, i64 }, ptr %a.$0025field$002ep$002e6$002e0$002e1
  %d.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 0
  %n.$0025field$002ep$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002ep$002e6$002e0$002e1, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002ep$002e6$002e0$002e1, i64 %n.$0025field$002ep$002e6$002e0$002e1)
  %c.ok = icmp ne i64 %a.ok, 0
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.$0025field$002ep$002e1$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e1$002e0, ptr %a.$0025field$002ep$002e1$002e0, i64 1)
  %handoff.slot.$0025field$002ep$002e2$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e2$002e0, ptr %a.$0025field$002ep$002e2$002e0, i64 1)
  %handoff.slot.$0025field$002ep$002e3$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e3$002e0, ptr %a.$0025field$002ep$002e3$002e0, i64 8)
  %handoff.slot.$0025field$002ep$002e4$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e4$002e0, ptr %a.$0025field$002ep$002e4$002e0, i64 1)
  %handoff.slot.$0025field$002ep$002e5$002e0 = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.$0025field$002ep$002e5$002e0, ptr %a.$0025field$002ep$002e5$002e0, i64 40, ptr @pruv_vdrop__Item)
  %handoff.slot.$0025field$002ep$002e6$002e0$002e1 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002ep$002e6$002e0$002e1, ptr %a.$0025field$002ep$002e6$002e0$002e1, i64 1)
  %result.buf = alloca %pruv_t_Packet
  call void @keep__pruv_entry(ptr %result.buf, ptr %a.p, i1 %c.ok)
  %result.value = load %pruv_t_Packet, ptr %result.buf
  store %pruv_t_Packet %result.value, ptr %out
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret void
}

define internal i64 @take_pair__pruv_body(ptr %p.first, ptr %p.second, i1 %p.ok) alwaysinline {
entry:
  br label %start
start:
  %t1 = call i64 @read__pruv_body(ptr %p.second)
  call void @pruv_drop__Packet(ptr %p.second)
  call void @pruv_drop__Packet(ptr %p.first)
  ret i64 %t1
}

define internal i64 @take_pair__pruv_entry(ptr %p.first, ptr %p.second, i1 %p.ok) alwaysinline {
entry:
  %req.budget = alloca i64
  br label %start
start:
  store i64 1073741824, ptr %req.budget
  br i1 %p.ok, label %ok.1, label %fail.2
fail.2:
  call void @pruv_handoff_cleanup()
  call void @pruv_panic_requires(ptr @.str.13, ptr @.str.8)
  unreachable
ok.1:
  %t1 = call i64 @take_pair__pruv_body(ptr %p.first, ptr %p.second, i1 %p.ok)
  ret i64 %t1
}

define i64 @pruv_abi_take_pair(ptr %a.first, ptr %a.second, i64 %a.ok) {
entry:
  %tag.first = load i64, ptr %a.first
  %valid.first = icmp ult i64 %tag.first, 8
  br i1 %valid.first, label %valid.first.ok, label %valid.first.bad
valid.first.bad:
  call void @pruv_panic_repr(i64 %tag.first, ptr @.str.4)
  unreachable
valid.first.ok:
  %empty.first = alloca { ptr, i64, i64 }
  store { ptr, i64, i64 } zeroinitializer, ptr %empty.first
  %active.first.1 = icmp eq i64 %tag.first, 1
  %field.first.1.0 = getelementptr %pruv_v_Packet__Text, ptr %a.first, i32 0, i32 1
  %a.$0025field$002efirst$002e1$002e0 = select i1 %active.first.1, ptr %field.first.1.0, ptr %empty.first
  %active.first.2 = icmp eq i64 %tag.first, 2
  %field.first.2.0 = getelementptr %pruv_v_Packet__Bytes, ptr %a.first, i32 0, i32 1
  %a.$0025field$002efirst$002e2$002e0 = select i1 %active.first.2, ptr %field.first.2.0, ptr %empty.first
  %active.first.3 = icmp eq i64 %tag.first, 3
  %field.first.3.0 = getelementptr %pruv_v_Packet__Numbers, ptr %a.first, i32 0, i32 1
  %a.$0025field$002efirst$002e3$002e0 = select i1 %active.first.3, ptr %field.first.3.0, ptr %empty.first
  %active.first.4 = icmp eq i64 %tag.first, 4
  %field.first.4.0 = getelementptr %pruv_v_Packet__Flags, ptr %a.first, i32 0, i32 1
  %a.$0025field$002efirst$002e4$002e0 = select i1 %active.first.4, ptr %field.first.4.0, ptr %empty.first
  %active.first.5 = icmp eq i64 %tag.first, 5
  %field.first.5.0 = getelementptr %pruv_v_Packet__Items, ptr %a.first, i32 0, i32 1
  %a.$0025field$002efirst$002e5$002e0 = select i1 %active.first.5, ptr %field.first.5.0, ptr %empty.first
  %active.first.6 = icmp eq i64 %tag.first, 6
  %field.first.6.0 = getelementptr %pruv_v_Packet__Record, ptr %a.first, i32 0, i32 1
  %field.first.6.0.0 = getelementptr %pruv_t_Item, ptr %field.first.6.0, i32 0, i32 0
  %field.first.6.0.1 = getelementptr %pruv_t_Item, ptr %field.first.6.0, i32 0, i32 1
  %field.first.6.0.2 = getelementptr %pruv_t_Item, ptr %field.first.6.0, i32 0, i32 2
  %a.$0025field$002efirst$002e6$002e0$002e0 = select i1 %active.first.6, ptr %field.first.6.0.0, ptr %empty.first
  %a.$0025field$002efirst$002e6$002e0$002e1 = select i1 %active.first.6, ptr %field.first.6.0.1, ptr %empty.first
  %a.$0025field$002efirst$002e6$002e0$002e2 = select i1 %active.first.6, ptr %field.first.6.0.2, ptr %empty.first
  %active.first.7 = icmp eq i64 %tag.first, 7
  %field.first.7.0 = getelementptr %pruv_v_Packet__Scalar, ptr %a.first, i32 0, i32 1
  %a.$0025field$002efirst$002e7$002e0 = select i1 %active.first.7, ptr %field.first.7.0, ptr %empty.first
  %field.first.7.1 = getelementptr %pruv_v_Packet__Scalar, ptr %a.first, i32 0, i32 2
  %a.$0025field$002efirst$002e7$002e1 = select i1 %active.first.7, ptr %field.first.7.1, ptr %empty.first
  %tag.second = load i64, ptr %a.second
  %valid.second = icmp ult i64 %tag.second, 8
  br i1 %valid.second, label %valid.second.ok, label %valid.second.bad
valid.second.bad:
  call void @pruv_panic_repr(i64 %tag.second, ptr @.str.4)
  unreachable
valid.second.ok:
  %empty.second = alloca { ptr, i64, i64 }
  store { ptr, i64, i64 } zeroinitializer, ptr %empty.second
  %active.second.1 = icmp eq i64 %tag.second, 1
  %field.second.1.0 = getelementptr %pruv_v_Packet__Text, ptr %a.second, i32 0, i32 1
  %a.$0025field$002esecond$002e1$002e0 = select i1 %active.second.1, ptr %field.second.1.0, ptr %empty.second
  %active.second.2 = icmp eq i64 %tag.second, 2
  %field.second.2.0 = getelementptr %pruv_v_Packet__Bytes, ptr %a.second, i32 0, i32 1
  %a.$0025field$002esecond$002e2$002e0 = select i1 %active.second.2, ptr %field.second.2.0, ptr %empty.second
  %active.second.3 = icmp eq i64 %tag.second, 3
  %field.second.3.0 = getelementptr %pruv_v_Packet__Numbers, ptr %a.second, i32 0, i32 1
  %a.$0025field$002esecond$002e3$002e0 = select i1 %active.second.3, ptr %field.second.3.0, ptr %empty.second
  %active.second.4 = icmp eq i64 %tag.second, 4
  %field.second.4.0 = getelementptr %pruv_v_Packet__Flags, ptr %a.second, i32 0, i32 1
  %a.$0025field$002esecond$002e4$002e0 = select i1 %active.second.4, ptr %field.second.4.0, ptr %empty.second
  %active.second.5 = icmp eq i64 %tag.second, 5
  %field.second.5.0 = getelementptr %pruv_v_Packet__Items, ptr %a.second, i32 0, i32 1
  %a.$0025field$002esecond$002e5$002e0 = select i1 %active.second.5, ptr %field.second.5.0, ptr %empty.second
  %active.second.6 = icmp eq i64 %tag.second, 6
  %field.second.6.0 = getelementptr %pruv_v_Packet__Record, ptr %a.second, i32 0, i32 1
  %field.second.6.0.0 = getelementptr %pruv_t_Item, ptr %field.second.6.0, i32 0, i32 0
  %field.second.6.0.1 = getelementptr %pruv_t_Item, ptr %field.second.6.0, i32 0, i32 1
  %field.second.6.0.2 = getelementptr %pruv_t_Item, ptr %field.second.6.0, i32 0, i32 2
  %a.$0025field$002esecond$002e6$002e0$002e0 = select i1 %active.second.6, ptr %field.second.6.0.0, ptr %empty.second
  %a.$0025field$002esecond$002e6$002e0$002e1 = select i1 %active.second.6, ptr %field.second.6.0.1, ptr %empty.second
  %a.$0025field$002esecond$002e6$002e0$002e2 = select i1 %active.second.6, ptr %field.second.6.0.2, ptr %empty.second
  %active.second.7 = icmp eq i64 %tag.second, 7
  %field.second.7.0 = getelementptr %pruv_v_Packet__Scalar, ptr %a.second, i32 0, i32 1
  %a.$0025field$002esecond$002e7$002e0 = select i1 %active.second.7, ptr %field.second.7.0, ptr %empty.second
  %field.second.7.1 = getelementptr %pruv_v_Packet__Scalar, ptr %a.second, i32 0, i32 2
  %a.$0025field$002esecond$002e7$002e1 = select i1 %active.second.7, ptr %field.second.7.1, ptr %empty.second
  call void @pruv_owned_check_v1(ptr %a.$0025field$002efirst$002e1$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002efirst$002e2$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002efirst$002e3$002e0, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002efirst$002e4$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002efirst$002e5$002e0, i64 40, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002efirst$002e6$002e0$002e1, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002esecond$002e1$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002esecond$002e2$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002esecond$002e3$002e0, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002esecond$002e4$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002esecond$002e5$002e0, i64 40, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002esecond$002e6$002e0$002e1, i64 1, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002efirst$002e6$002e0$002e0, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002efirst$002e7$002e1, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002esecond$002e6$002e0$002e0, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002esecond$002e7$002e1, i64 1)
  %v.$0025field$002efirst$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002efirst$002e1$002e0
  %d.$0025field$002efirst$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002efirst$002e1$002e0, 0
  %n.$0025field$002efirst$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002efirst$002e1$002e0, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002efirst$002e1$002e0, i64 %n.$0025field$002efirst$002e1$002e0)
  %v.$0025field$002efirst$002e4$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002efirst$002e4$002e0
  %d.$0025field$002efirst$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002efirst$002e4$002e0, 0
  %n.$0025field$002efirst$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002efirst$002e4$002e0, 1
  call void @pruv_check_bool(ptr %d.$0025field$002efirst$002e4$002e0, i64 %n.$0025field$002efirst$002e4$002e0)
  %d.$0025field$002efirst$002e5$002e0 = load ptr, ptr %a.$0025field$002efirst$002e5$002e0
  %np.$0025field$002efirst$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002efirst$002e5$002e0, i32 0, i32 1
  %n.$0025field$002efirst$002e5$002e0 = load i64, ptr %np.$0025field$002efirst$002e5$002e0
  br label %scan.start.$0025field$002efirst$002e5$002e0
  scan.start.$0025field$002efirst$002e5$002e0:
  br label %scan.$0025field$002efirst$002e5$002e0
  scan.$0025field$002efirst$002e5$002e0:
  %i.$0025field$002efirst$002e5$002e0 = phi i64 [ 0, %scan.start.$0025field$002efirst$002e5$002e0 ], [ %next.$0025field$002efirst$002e5$002e0, %item.$0025field$002efirst$002e5$002e0 ]
  %end.$0025field$002efirst$002e5$002e0 = icmp eq i64 %i.$0025field$002efirst$002e5$002e0, %n.$0025field$002efirst$002e5$002e0
  br i1 %end.$0025field$002efirst$002e5$002e0, label %done.$0025field$002efirst$002e5$002e0, label %item.$0025field$002efirst$002e5$002e0
  item.$0025field$002efirst$002e5$002e0:
  %field.$0025field$002efirst$002e5$002e0.0 = getelementptr %pruv_t_Item, ptr %d.$0025field$002efirst$002e5$002e0, i64 %i.$0025field$002efirst$002e5$002e0, i32 0
  call void @pruv_check_bool(ptr %field.$0025field$002efirst$002e5$002e0.0, i64 1)
  %field.$0025field$002efirst$002e5$002e0.1 = getelementptr %pruv_t_Item, ptr %d.$0025field$002efirst$002e5$002e0, i64 %i.$0025field$002efirst$002e5$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.$0025field$002efirst$002e5$002e0.1, i64 1, i64 1)
  %field.$0025field$002efirst$002e5$002e0.1.v = load { ptr, i64, i64 }, ptr %field.$0025field$002efirst$002e5$002e0.1
  %field.$0025field$002efirst$002e5$002e0.1.d = extractvalue { ptr, i64, i64 } %field.$0025field$002efirst$002e5$002e0.1.v, 0
  %field.$0025field$002efirst$002e5$002e0.1.n = extractvalue { ptr, i64, i64 } %field.$0025field$002efirst$002e5$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.$0025field$002efirst$002e5$002e0.1.d, i64 %field.$0025field$002efirst$002e5$002e0.1.n)
  %next.$0025field$002efirst$002e5$002e0 = add i64 %i.$0025field$002efirst$002e5$002e0, 1
  br label %scan.$0025field$002efirst$002e5$002e0
  done.$0025field$002efirst$002e5$002e0:
  %v.$0025field$002efirst$002e6$002e0$002e1 = load { ptr, i64, i64 }, ptr %a.$0025field$002efirst$002e6$002e0$002e1
  %d.$0025field$002efirst$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002efirst$002e6$002e0$002e1, 0
  %n.$0025field$002efirst$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002efirst$002e6$002e0$002e1, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002efirst$002e6$002e0$002e1, i64 %n.$0025field$002efirst$002e6$002e0$002e1)
  %v.$0025field$002esecond$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002esecond$002e1$002e0
  %d.$0025field$002esecond$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002esecond$002e1$002e0, 0
  %n.$0025field$002esecond$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002esecond$002e1$002e0, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002esecond$002e1$002e0, i64 %n.$0025field$002esecond$002e1$002e0)
  %v.$0025field$002esecond$002e4$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002esecond$002e4$002e0
  %d.$0025field$002esecond$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002esecond$002e4$002e0, 0
  %n.$0025field$002esecond$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002esecond$002e4$002e0, 1
  call void @pruv_check_bool(ptr %d.$0025field$002esecond$002e4$002e0, i64 %n.$0025field$002esecond$002e4$002e0)
  %d.$0025field$002esecond$002e5$002e0 = load ptr, ptr %a.$0025field$002esecond$002e5$002e0
  %np.$0025field$002esecond$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002esecond$002e5$002e0, i32 0, i32 1
  %n.$0025field$002esecond$002e5$002e0 = load i64, ptr %np.$0025field$002esecond$002e5$002e0
  br label %scan.start.$0025field$002esecond$002e5$002e0
  scan.start.$0025field$002esecond$002e5$002e0:
  br label %scan.$0025field$002esecond$002e5$002e0
  scan.$0025field$002esecond$002e5$002e0:
  %i.$0025field$002esecond$002e5$002e0 = phi i64 [ 0, %scan.start.$0025field$002esecond$002e5$002e0 ], [ %next.$0025field$002esecond$002e5$002e0, %item.$0025field$002esecond$002e5$002e0 ]
  %end.$0025field$002esecond$002e5$002e0 = icmp eq i64 %i.$0025field$002esecond$002e5$002e0, %n.$0025field$002esecond$002e5$002e0
  br i1 %end.$0025field$002esecond$002e5$002e0, label %done.$0025field$002esecond$002e5$002e0, label %item.$0025field$002esecond$002e5$002e0
  item.$0025field$002esecond$002e5$002e0:
  %field.$0025field$002esecond$002e5$002e0.0 = getelementptr %pruv_t_Item, ptr %d.$0025field$002esecond$002e5$002e0, i64 %i.$0025field$002esecond$002e5$002e0, i32 0
  call void @pruv_check_bool(ptr %field.$0025field$002esecond$002e5$002e0.0, i64 1)
  %field.$0025field$002esecond$002e5$002e0.1 = getelementptr %pruv_t_Item, ptr %d.$0025field$002esecond$002e5$002e0, i64 %i.$0025field$002esecond$002e5$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.$0025field$002esecond$002e5$002e0.1, i64 1, i64 1)
  %field.$0025field$002esecond$002e5$002e0.1.v = load { ptr, i64, i64 }, ptr %field.$0025field$002esecond$002e5$002e0.1
  %field.$0025field$002esecond$002e5$002e0.1.d = extractvalue { ptr, i64, i64 } %field.$0025field$002esecond$002e5$002e0.1.v, 0
  %field.$0025field$002esecond$002e5$002e0.1.n = extractvalue { ptr, i64, i64 } %field.$0025field$002esecond$002e5$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.$0025field$002esecond$002e5$002e0.1.d, i64 %field.$0025field$002esecond$002e5$002e0.1.n)
  %next.$0025field$002esecond$002e5$002e0 = add i64 %i.$0025field$002esecond$002e5$002e0, 1
  br label %scan.$0025field$002esecond$002e5$002e0
  done.$0025field$002esecond$002e5$002e0:
  %v.$0025field$002esecond$002e6$002e0$002e1 = load { ptr, i64, i64 }, ptr %a.$0025field$002esecond$002e6$002e0$002e1
  %d.$0025field$002esecond$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002esecond$002e6$002e0$002e1, 0
  %n.$0025field$002esecond$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002esecond$002e6$002e0$002e1, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002esecond$002e6$002e0$002e1, i64 %n.$0025field$002esecond$002e6$002e0$002e1)
  %c.ok = icmp ne i64 %a.ok, 0
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.$0025field$002efirst$002e1$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002efirst$002e1$002e0, ptr %a.$0025field$002efirst$002e1$002e0, i64 1)
  %handoff.slot.$0025field$002efirst$002e2$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002efirst$002e2$002e0, ptr %a.$0025field$002efirst$002e2$002e0, i64 1)
  %handoff.slot.$0025field$002efirst$002e3$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002efirst$002e3$002e0, ptr %a.$0025field$002efirst$002e3$002e0, i64 8)
  %handoff.slot.$0025field$002efirst$002e4$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002efirst$002e4$002e0, ptr %a.$0025field$002efirst$002e4$002e0, i64 1)
  %handoff.slot.$0025field$002efirst$002e5$002e0 = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.$0025field$002efirst$002e5$002e0, ptr %a.$0025field$002efirst$002e5$002e0, i64 40, ptr @pruv_vdrop__Item)
  %handoff.slot.$0025field$002efirst$002e6$002e0$002e1 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002efirst$002e6$002e0$002e1, ptr %a.$0025field$002efirst$002e6$002e0$002e1, i64 1)
  %handoff.slot.$0025field$002esecond$002e1$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002esecond$002e1$002e0, ptr %a.$0025field$002esecond$002e1$002e0, i64 1)
  %handoff.slot.$0025field$002esecond$002e2$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002esecond$002e2$002e0, ptr %a.$0025field$002esecond$002e2$002e0, i64 1)
  %handoff.slot.$0025field$002esecond$002e3$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002esecond$002e3$002e0, ptr %a.$0025field$002esecond$002e3$002e0, i64 8)
  %handoff.slot.$0025field$002esecond$002e4$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002esecond$002e4$002e0, ptr %a.$0025field$002esecond$002e4$002e0, i64 1)
  %handoff.slot.$0025field$002esecond$002e5$002e0 = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.$0025field$002esecond$002e5$002e0, ptr %a.$0025field$002esecond$002e5$002e0, i64 40, ptr @pruv_vdrop__Item)
  %handoff.slot.$0025field$002esecond$002e6$002e0$002e1 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002esecond$002e6$002e0$002e1, ptr %a.$0025field$002esecond$002e6$002e0$002e1, i64 1)
  %r = call i64 @take_pair__pruv_entry(ptr %a.first, ptr %a.second, i1 %c.ok)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define i64 @pruv_abi_take_pair__typed(ptr %a.first, ptr %a.second, i64 %a.ok) alwaysinline {
entry:
  %tag.first = load i64, ptr %a.first
  %valid.first = icmp ult i64 %tag.first, 8
  br i1 %valid.first, label %valid.first.ok, label %valid.first.bad
valid.first.bad:
  call void @pruv_panic_repr(i64 %tag.first, ptr @.str.4)
  unreachable
valid.first.ok:
  %empty.first = alloca { ptr, i64, i64 }
  store { ptr, i64, i64 } zeroinitializer, ptr %empty.first
  %active.first.1 = icmp eq i64 %tag.first, 1
  %field.first.1.0 = getelementptr %pruv_v_Packet__Text, ptr %a.first, i32 0, i32 1
  %a.$0025field$002efirst$002e1$002e0 = select i1 %active.first.1, ptr %field.first.1.0, ptr %empty.first
  %active.first.2 = icmp eq i64 %tag.first, 2
  %field.first.2.0 = getelementptr %pruv_v_Packet__Bytes, ptr %a.first, i32 0, i32 1
  %a.$0025field$002efirst$002e2$002e0 = select i1 %active.first.2, ptr %field.first.2.0, ptr %empty.first
  %active.first.3 = icmp eq i64 %tag.first, 3
  %field.first.3.0 = getelementptr %pruv_v_Packet__Numbers, ptr %a.first, i32 0, i32 1
  %a.$0025field$002efirst$002e3$002e0 = select i1 %active.first.3, ptr %field.first.3.0, ptr %empty.first
  %active.first.4 = icmp eq i64 %tag.first, 4
  %field.first.4.0 = getelementptr %pruv_v_Packet__Flags, ptr %a.first, i32 0, i32 1
  %a.$0025field$002efirst$002e4$002e0 = select i1 %active.first.4, ptr %field.first.4.0, ptr %empty.first
  %active.first.5 = icmp eq i64 %tag.first, 5
  %field.first.5.0 = getelementptr %pruv_v_Packet__Items, ptr %a.first, i32 0, i32 1
  %a.$0025field$002efirst$002e5$002e0 = select i1 %active.first.5, ptr %field.first.5.0, ptr %empty.first
  %active.first.6 = icmp eq i64 %tag.first, 6
  %field.first.6.0 = getelementptr %pruv_v_Packet__Record, ptr %a.first, i32 0, i32 1
  %field.first.6.0.0 = getelementptr %pruv_t_Item, ptr %field.first.6.0, i32 0, i32 0
  %field.first.6.0.1 = getelementptr %pruv_t_Item, ptr %field.first.6.0, i32 0, i32 1
  %field.first.6.0.2 = getelementptr %pruv_t_Item, ptr %field.first.6.0, i32 0, i32 2
  %a.$0025field$002efirst$002e6$002e0$002e0 = select i1 %active.first.6, ptr %field.first.6.0.0, ptr %empty.first
  %a.$0025field$002efirst$002e6$002e0$002e1 = select i1 %active.first.6, ptr %field.first.6.0.1, ptr %empty.first
  %a.$0025field$002efirst$002e6$002e0$002e2 = select i1 %active.first.6, ptr %field.first.6.0.2, ptr %empty.first
  %active.first.7 = icmp eq i64 %tag.first, 7
  %field.first.7.0 = getelementptr %pruv_v_Packet__Scalar, ptr %a.first, i32 0, i32 1
  %a.$0025field$002efirst$002e7$002e0 = select i1 %active.first.7, ptr %field.first.7.0, ptr %empty.first
  %field.first.7.1 = getelementptr %pruv_v_Packet__Scalar, ptr %a.first, i32 0, i32 2
  %a.$0025field$002efirst$002e7$002e1 = select i1 %active.first.7, ptr %field.first.7.1, ptr %empty.first
  %tag.second = load i64, ptr %a.second
  %valid.second = icmp ult i64 %tag.second, 8
  br i1 %valid.second, label %valid.second.ok, label %valid.second.bad
valid.second.bad:
  call void @pruv_panic_repr(i64 %tag.second, ptr @.str.4)
  unreachable
valid.second.ok:
  %empty.second = alloca { ptr, i64, i64 }
  store { ptr, i64, i64 } zeroinitializer, ptr %empty.second
  %active.second.1 = icmp eq i64 %tag.second, 1
  %field.second.1.0 = getelementptr %pruv_v_Packet__Text, ptr %a.second, i32 0, i32 1
  %a.$0025field$002esecond$002e1$002e0 = select i1 %active.second.1, ptr %field.second.1.0, ptr %empty.second
  %active.second.2 = icmp eq i64 %tag.second, 2
  %field.second.2.0 = getelementptr %pruv_v_Packet__Bytes, ptr %a.second, i32 0, i32 1
  %a.$0025field$002esecond$002e2$002e0 = select i1 %active.second.2, ptr %field.second.2.0, ptr %empty.second
  %active.second.3 = icmp eq i64 %tag.second, 3
  %field.second.3.0 = getelementptr %pruv_v_Packet__Numbers, ptr %a.second, i32 0, i32 1
  %a.$0025field$002esecond$002e3$002e0 = select i1 %active.second.3, ptr %field.second.3.0, ptr %empty.second
  %active.second.4 = icmp eq i64 %tag.second, 4
  %field.second.4.0 = getelementptr %pruv_v_Packet__Flags, ptr %a.second, i32 0, i32 1
  %a.$0025field$002esecond$002e4$002e0 = select i1 %active.second.4, ptr %field.second.4.0, ptr %empty.second
  %active.second.5 = icmp eq i64 %tag.second, 5
  %field.second.5.0 = getelementptr %pruv_v_Packet__Items, ptr %a.second, i32 0, i32 1
  %a.$0025field$002esecond$002e5$002e0 = select i1 %active.second.5, ptr %field.second.5.0, ptr %empty.second
  %active.second.6 = icmp eq i64 %tag.second, 6
  %field.second.6.0 = getelementptr %pruv_v_Packet__Record, ptr %a.second, i32 0, i32 1
  %field.second.6.0.0 = getelementptr %pruv_t_Item, ptr %field.second.6.0, i32 0, i32 0
  %field.second.6.0.1 = getelementptr %pruv_t_Item, ptr %field.second.6.0, i32 0, i32 1
  %field.second.6.0.2 = getelementptr %pruv_t_Item, ptr %field.second.6.0, i32 0, i32 2
  %a.$0025field$002esecond$002e6$002e0$002e0 = select i1 %active.second.6, ptr %field.second.6.0.0, ptr %empty.second
  %a.$0025field$002esecond$002e6$002e0$002e1 = select i1 %active.second.6, ptr %field.second.6.0.1, ptr %empty.second
  %a.$0025field$002esecond$002e6$002e0$002e2 = select i1 %active.second.6, ptr %field.second.6.0.2, ptr %empty.second
  %active.second.7 = icmp eq i64 %tag.second, 7
  %field.second.7.0 = getelementptr %pruv_v_Packet__Scalar, ptr %a.second, i32 0, i32 1
  %a.$0025field$002esecond$002e7$002e0 = select i1 %active.second.7, ptr %field.second.7.0, ptr %empty.second
  %field.second.7.1 = getelementptr %pruv_v_Packet__Scalar, ptr %a.second, i32 0, i32 2
  %a.$0025field$002esecond$002e7$002e1 = select i1 %active.second.7, ptr %field.second.7.1, ptr %empty.second
  call void @pruv_owned_check_v1(ptr %a.$0025field$002efirst$002e1$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002efirst$002e2$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002efirst$002e3$002e0, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002efirst$002e4$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002efirst$002e5$002e0, i64 40, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002efirst$002e6$002e0$002e1, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002esecond$002e1$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002esecond$002e2$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002esecond$002e3$002e0, i64 8, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002esecond$002e4$002e0, i64 1, i64 1)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002esecond$002e5$002e0, i64 40, i64 8)
  call void @pruv_owned_check_v1(ptr %a.$0025field$002esecond$002e6$002e0$002e1, i64 1, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002efirst$002e6$002e0$002e0, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002efirst$002e7$002e1, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002esecond$002e6$002e0$002e0, i64 1)
  call void @pruv_check_bool(ptr %a.$0025field$002esecond$002e7$002e1, i64 1)
  %v.$0025field$002efirst$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002efirst$002e1$002e0
  %d.$0025field$002efirst$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002efirst$002e1$002e0, 0
  %n.$0025field$002efirst$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002efirst$002e1$002e0, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002efirst$002e1$002e0, i64 %n.$0025field$002efirst$002e1$002e0)
  %v.$0025field$002efirst$002e4$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002efirst$002e4$002e0
  %d.$0025field$002efirst$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002efirst$002e4$002e0, 0
  %n.$0025field$002efirst$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002efirst$002e4$002e0, 1
  call void @pruv_check_bool(ptr %d.$0025field$002efirst$002e4$002e0, i64 %n.$0025field$002efirst$002e4$002e0)
  %d.$0025field$002efirst$002e5$002e0 = load ptr, ptr %a.$0025field$002efirst$002e5$002e0
  %np.$0025field$002efirst$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002efirst$002e5$002e0, i32 0, i32 1
  %n.$0025field$002efirst$002e5$002e0 = load i64, ptr %np.$0025field$002efirst$002e5$002e0
  br label %scan.start.$0025field$002efirst$002e5$002e0
  scan.start.$0025field$002efirst$002e5$002e0:
  br label %scan.$0025field$002efirst$002e5$002e0
  scan.$0025field$002efirst$002e5$002e0:
  %i.$0025field$002efirst$002e5$002e0 = phi i64 [ 0, %scan.start.$0025field$002efirst$002e5$002e0 ], [ %next.$0025field$002efirst$002e5$002e0, %item.$0025field$002efirst$002e5$002e0 ]
  %end.$0025field$002efirst$002e5$002e0 = icmp eq i64 %i.$0025field$002efirst$002e5$002e0, %n.$0025field$002efirst$002e5$002e0
  br i1 %end.$0025field$002efirst$002e5$002e0, label %done.$0025field$002efirst$002e5$002e0, label %item.$0025field$002efirst$002e5$002e0
  item.$0025field$002efirst$002e5$002e0:
  %field.$0025field$002efirst$002e5$002e0.0 = getelementptr %pruv_t_Item, ptr %d.$0025field$002efirst$002e5$002e0, i64 %i.$0025field$002efirst$002e5$002e0, i32 0
  call void @pruv_check_bool(ptr %field.$0025field$002efirst$002e5$002e0.0, i64 1)
  %field.$0025field$002efirst$002e5$002e0.1 = getelementptr %pruv_t_Item, ptr %d.$0025field$002efirst$002e5$002e0, i64 %i.$0025field$002efirst$002e5$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.$0025field$002efirst$002e5$002e0.1, i64 1, i64 1)
  %field.$0025field$002efirst$002e5$002e0.1.v = load { ptr, i64, i64 }, ptr %field.$0025field$002efirst$002e5$002e0.1
  %field.$0025field$002efirst$002e5$002e0.1.d = extractvalue { ptr, i64, i64 } %field.$0025field$002efirst$002e5$002e0.1.v, 0
  %field.$0025field$002efirst$002e5$002e0.1.n = extractvalue { ptr, i64, i64 } %field.$0025field$002efirst$002e5$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.$0025field$002efirst$002e5$002e0.1.d, i64 %field.$0025field$002efirst$002e5$002e0.1.n)
  %next.$0025field$002efirst$002e5$002e0 = add i64 %i.$0025field$002efirst$002e5$002e0, 1
  br label %scan.$0025field$002efirst$002e5$002e0
  done.$0025field$002efirst$002e5$002e0:
  %v.$0025field$002efirst$002e6$002e0$002e1 = load { ptr, i64, i64 }, ptr %a.$0025field$002efirst$002e6$002e0$002e1
  %d.$0025field$002efirst$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002efirst$002e6$002e0$002e1, 0
  %n.$0025field$002efirst$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002efirst$002e6$002e0$002e1, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002efirst$002e6$002e0$002e1, i64 %n.$0025field$002efirst$002e6$002e0$002e1)
  %v.$0025field$002esecond$002e1$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002esecond$002e1$002e0
  %d.$0025field$002esecond$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002esecond$002e1$002e0, 0
  %n.$0025field$002esecond$002e1$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002esecond$002e1$002e0, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002esecond$002e1$002e0, i64 %n.$0025field$002esecond$002e1$002e0)
  %v.$0025field$002esecond$002e4$002e0 = load { ptr, i64, i64 }, ptr %a.$0025field$002esecond$002e4$002e0
  %d.$0025field$002esecond$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002esecond$002e4$002e0, 0
  %n.$0025field$002esecond$002e4$002e0 = extractvalue { ptr, i64, i64 } %v.$0025field$002esecond$002e4$002e0, 1
  call void @pruv_check_bool(ptr %d.$0025field$002esecond$002e4$002e0, i64 %n.$0025field$002esecond$002e4$002e0)
  %d.$0025field$002esecond$002e5$002e0 = load ptr, ptr %a.$0025field$002esecond$002e5$002e0
  %np.$0025field$002esecond$002e5$002e0 = getelementptr { ptr, i64, i64 }, ptr %a.$0025field$002esecond$002e5$002e0, i32 0, i32 1
  %n.$0025field$002esecond$002e5$002e0 = load i64, ptr %np.$0025field$002esecond$002e5$002e0
  br label %scan.start.$0025field$002esecond$002e5$002e0
  scan.start.$0025field$002esecond$002e5$002e0:
  br label %scan.$0025field$002esecond$002e5$002e0
  scan.$0025field$002esecond$002e5$002e0:
  %i.$0025field$002esecond$002e5$002e0 = phi i64 [ 0, %scan.start.$0025field$002esecond$002e5$002e0 ], [ %next.$0025field$002esecond$002e5$002e0, %item.$0025field$002esecond$002e5$002e0 ]
  %end.$0025field$002esecond$002e5$002e0 = icmp eq i64 %i.$0025field$002esecond$002e5$002e0, %n.$0025field$002esecond$002e5$002e0
  br i1 %end.$0025field$002esecond$002e5$002e0, label %done.$0025field$002esecond$002e5$002e0, label %item.$0025field$002esecond$002e5$002e0
  item.$0025field$002esecond$002e5$002e0:
  %field.$0025field$002esecond$002e5$002e0.0 = getelementptr %pruv_t_Item, ptr %d.$0025field$002esecond$002e5$002e0, i64 %i.$0025field$002esecond$002e5$002e0, i32 0
  call void @pruv_check_bool(ptr %field.$0025field$002esecond$002e5$002e0.0, i64 1)
  %field.$0025field$002esecond$002e5$002e0.1 = getelementptr %pruv_t_Item, ptr %d.$0025field$002esecond$002e5$002e0, i64 %i.$0025field$002esecond$002e5$002e0, i32 1
  call void @pruv_owned_check_v1(ptr %field.$0025field$002esecond$002e5$002e0.1, i64 1, i64 1)
  %field.$0025field$002esecond$002e5$002e0.1.v = load { ptr, i64, i64 }, ptr %field.$0025field$002esecond$002e5$002e0.1
  %field.$0025field$002esecond$002e5$002e0.1.d = extractvalue { ptr, i64, i64 } %field.$0025field$002esecond$002e5$002e0.1.v, 0
  %field.$0025field$002esecond$002e5$002e0.1.n = extractvalue { ptr, i64, i64 } %field.$0025field$002esecond$002e5$002e0.1.v, 1
  call void @pruv_check_utf8(ptr %field.$0025field$002esecond$002e5$002e0.1.d, i64 %field.$0025field$002esecond$002e5$002e0.1.n)
  %next.$0025field$002esecond$002e5$002e0 = add i64 %i.$0025field$002esecond$002e5$002e0, 1
  br label %scan.$0025field$002esecond$002e5$002e0
  done.$0025field$002esecond$002e5$002e0:
  %v.$0025field$002esecond$002e6$002e0$002e1 = load { ptr, i64, i64 }, ptr %a.$0025field$002esecond$002e6$002e0$002e1
  %d.$0025field$002esecond$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002esecond$002e6$002e0$002e1, 0
  %n.$0025field$002esecond$002e6$002e0$002e1 = extractvalue { ptr, i64, i64 } %v.$0025field$002esecond$002e6$002e0$002e1, 1
  call void @pruv_check_utf8(ptr %d.$0025field$002esecond$002e6$002e0$002e1, i64 %n.$0025field$002esecond$002e6$002e0$002e1)
  %c.ok = icmp ne i64 %a.ok, 0
  %handoff.prev = load ptr, ptr @pruv_handoffs
  %handoff.slot.$0025field$002efirst$002e1$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002efirst$002e1$002e0, ptr %a.$0025field$002efirst$002e1$002e0, i64 1)
  %handoff.slot.$0025field$002efirst$002e2$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002efirst$002e2$002e0, ptr %a.$0025field$002efirst$002e2$002e0, i64 1)
  %handoff.slot.$0025field$002efirst$002e3$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002efirst$002e3$002e0, ptr %a.$0025field$002efirst$002e3$002e0, i64 8)
  %handoff.slot.$0025field$002efirst$002e4$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002efirst$002e4$002e0, ptr %a.$0025field$002efirst$002e4$002e0, i64 1)
  %handoff.slot.$0025field$002efirst$002e5$002e0 = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.$0025field$002efirst$002e5$002e0, ptr %a.$0025field$002efirst$002e5$002e0, i64 40, ptr @pruv_vdrop__Item)
  %handoff.slot.$0025field$002efirst$002e6$002e0$002e1 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002efirst$002e6$002e0$002e1, ptr %a.$0025field$002efirst$002e6$002e0$002e1, i64 1)
  %handoff.slot.$0025field$002esecond$002e1$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002esecond$002e1$002e0, ptr %a.$0025field$002esecond$002e1$002e0, i64 1)
  %handoff.slot.$0025field$002esecond$002e2$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002esecond$002e2$002e0, ptr %a.$0025field$002esecond$002e2$002e0, i64 1)
  %handoff.slot.$0025field$002esecond$002e3$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002esecond$002e3$002e0, ptr %a.$0025field$002esecond$002e3$002e0, i64 8)
  %handoff.slot.$0025field$002esecond$002e4$002e0 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002esecond$002e4$002e0, ptr %a.$0025field$002esecond$002e4$002e0, i64 1)
  %handoff.slot.$0025field$002esecond$002e5$002e0 = alloca %pruv.record
  call void @pruv_record_begin(ptr %handoff.slot.$0025field$002esecond$002e5$002e0, ptr %a.$0025field$002esecond$002e5$002e0, i64 40, ptr @pruv_vdrop__Item)
  %handoff.slot.$0025field$002esecond$002e6$002e0$002e1 = alloca %pruv.handoff
  call void @pruv_handoff_begin(ptr %handoff.slot.$0025field$002esecond$002e6$002e0$002e1, ptr %a.$0025field$002esecond$002e6$002e0$002e1, i64 1)
  %r = call i64 @take_pair__pruv_entry(ptr %a.first, ptr %a.second, i1 %c.ok)
  store ptr %handoff.prev, ptr @pruv_handoffs
  ret i64 %r
}

define internal void @pruv_drop__Item(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_Item, ptr %v, i32 0, i32 1
  call void @pruv_vdrop__u8(ptr %t1)
  ret void
}

define internal void @pruv_clone__Item(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Item, ptr %src
  store %pruv_t_Item %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_Item, ptr %src, i32 0, i32 1
  %t3 = getelementptr inbounds %pruv_t_Item, ptr %dst, i32 0, i32 1
  call void @pruv_vclone__u8(ptr %t2, ptr %t3)
  ret void
}

define internal void @pruv_drop__Packet(ptr %v) {
entry:
  br label %start
start:
  %t1 = getelementptr inbounds %pruv_t_Packet, ptr %v, i32 0, i32 0
  %t2 = load i64, ptr %t1
  switch i64 %t2, label %gdone.1 [ i64 1, label %gv.2 i64 2, label %gv.3 i64 3, label %gv.4 i64 4, label %gv.5 i64 5, label %gv.6 i64 6, label %gv.7 ]
gv.2:
  %t3 = getelementptr inbounds %pruv_v_Packet__Text, ptr %v, i32 0, i32 1
  call void @pruv_vdrop__u8(ptr %t3)
  br label %gdone.1
gv.3:
  %t4 = getelementptr inbounds %pruv_v_Packet__Bytes, ptr %v, i32 0, i32 1
  %t5 = load { ptr, i64, i64 }, ptr %t4
  %t6 = extractvalue { ptr, i64, i64 } %t5, 0
  %t7 = extractvalue { ptr, i64, i64 } %t5, 1
  %t8 = extractvalue { ptr, i64, i64 } %t5, 2
  call void @pruv_handoff_update(ptr %t6, ptr null, i64 0)
  call void @pruv_free_v2_nn(ptr %t6, i64 %t8, i64 1, i64 1)
  br label %gdone.1
gv.4:
  %t9 = getelementptr inbounds %pruv_v_Packet__Numbers, ptr %v, i32 0, i32 1
  call void @pruv_vdrop__i64(ptr %t9)
  br label %gdone.1
gv.5:
  %t10 = getelementptr inbounds %pruv_v_Packet__Flags, ptr %v, i32 0, i32 1
  call void @pruv_vdrop__bool(ptr %t10)
  br label %gdone.1
gv.6:
  %t11 = getelementptr inbounds %pruv_v_Packet__Items, ptr %v, i32 0, i32 1
  call void @pruv_vdrop__Item(ptr %t11)
  br label %gdone.1
gv.7:
  %t12 = getelementptr inbounds %pruv_v_Packet__Record, ptr %v, i32 0, i32 1
  call void @pruv_drop__Item(ptr %t12)
  br label %gdone.1
gdone.1:
  ret void
}

define internal void @pruv_clone__Packet(ptr %src, ptr %dst) {
entry:
  br label %start
start:
  %t1 = load %pruv_t_Packet, ptr %src
  store %pruv_t_Packet %t1, ptr %dst
  %t2 = getelementptr inbounds %pruv_t_Packet, ptr %src, i32 0, i32 0
  %t3 = load i64, ptr %t2
  switch i64 %t3, label %gdone.1 [ i64 1, label %gv.2 i64 2, label %gv.3 i64 3, label %gv.4 i64 4, label %gv.5 i64 5, label %gv.6 i64 6, label %gv.7 ]
gv.2:
  %t4 = getelementptr inbounds %pruv_v_Packet__Text, ptr %src, i32 0, i32 1
  %t5 = getelementptr inbounds %pruv_v_Packet__Text, ptr %dst, i32 0, i32 1
  call void @pruv_vclone__u8(ptr %t4, ptr %t5)
  br label %gdone.1
gv.3:
  %t6 = getelementptr inbounds %pruv_v_Packet__Bytes, ptr %src, i32 0, i32 1
  %t7 = getelementptr inbounds %pruv_v_Packet__Bytes, ptr %dst, i32 0, i32 1
  %t8 = load { ptr, i64, i64 }, ptr %t6
  %t9 = extractvalue { ptr, i64, i64 } %t8, 0
  %t10 = extractvalue { ptr, i64, i64 } %t8, 1
  %t11 = call ptr @pruv_copy_v2(ptr %t9, i64 %t10, i64 1, i64 1)
  %t12 = insertvalue { ptr, i64, i64 } %t8, ptr %t11, 0
  %t13 = insertvalue { ptr, i64, i64 } %t12, i64 %t10, 2
  store { ptr, i64, i64 } %t13, ptr %t7
  br label %gdone.1
gv.4:
  %t14 = getelementptr inbounds %pruv_v_Packet__Numbers, ptr %src, i32 0, i32 1
  %t15 = getelementptr inbounds %pruv_v_Packet__Numbers, ptr %dst, i32 0, i32 1
  call void @pruv_vclone__i64(ptr %t14, ptr %t15)
  br label %gdone.1
gv.5:
  %t16 = getelementptr inbounds %pruv_v_Packet__Flags, ptr %src, i32 0, i32 1
  %t17 = getelementptr inbounds %pruv_v_Packet__Flags, ptr %dst, i32 0, i32 1
  call void @pruv_vclone__bool(ptr %t16, ptr %t17)
  br label %gdone.1
gv.6:
  %t18 = getelementptr inbounds %pruv_v_Packet__Items, ptr %src, i32 0, i32 1
  %t19 = getelementptr inbounds %pruv_v_Packet__Items, ptr %dst, i32 0, i32 1
  call void @pruv_vclone__Item(ptr %t18, ptr %t19)
  br label %gdone.1
gv.7:
  %t20 = getelementptr inbounds %pruv_v_Packet__Record, ptr %src, i32 0, i32 1
  %t21 = getelementptr inbounds %pruv_v_Packet__Record, ptr %dst, i32 0, i32 1
  call void @pruv_clone__Item(ptr %t20, ptr %t21)
  br label %gdone.1
gdone.1:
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
  %t20 = call ptr @pruv_node_realloc_v1(ptr %t2, i64 %t19, i64 %t17, i64 %t15)
  call void @pruv_handoff_update(ptr %t2, ptr %t20, i64 %t17)
  store ptr %t20, ptr %v
  %t21 = getelementptr inbounds { ptr, i64, i64 }, ptr %v, i32 0, i32 2
  store i64 %t11, ptr %t21
  br label %vpush.4
vpush.4:
  %t22 = phi ptr [ %t2, %ok.1 ], [ %t20, %ok.5 ]
  %t23 = getelementptr inbounds %pruv_t_Item, ptr %t22, i64 %t3
  %t24 = load %pruv_t_Item, ptr %x
  store %pruv_t_Item %t24, ptr %t23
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
