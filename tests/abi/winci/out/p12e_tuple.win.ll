target datalayout = "e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
target triple = "x86_64-pc-windows-msvc"

@.str.0 = private unnamed_addr constant [22 x i8] c"division by zero in /\00"
@.str.1 = private unnamed_addr constant [19 x i8] c"i128 overflow in /\00"
@.str.2 = private unnamed_addr constant [22 x i8] c"division by zero in %\00"
@.str.3 = private unnamed_addr constant [19 x i8] c"i128 overflow in %\00"
@.str.4 = private unnamed_addr constant [14 x i8] c"crate::direct\00"
@.str.5 = private unnamed_addr constant [11 x i8] c"(p.0 >= 0)\00"
@.str.6 = private unnamed_addr constant [11 x i8] c"bool 0..=1\00"

%pruv_t_Flag = type { i1 }
%pruv_t_Pruv__tup_2_i8_3_u16 = type { i8, i16 }
%pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 = type { %pruv_t_Pruv__tup_2_i8_3_u16, i32 }
%pruv_t_Pruv__tup_2_i8_2_u8_4_bool = type { i8, i8, i1 }
%pruv_t_Pruv__tup_3_i64_4_Flag = type { i64, %pruv_t_Flag }
%pruv_t_Pruv__tup_3_i64_4_bool = type { i64, i1 }
%pruv_c_Flag = type { i1 }
%pruv_c_Pruv__tup_2_i8_3_u16 = type { i128, i128 }
%pruv_c_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 = type { %pruv_c_Pruv__tup_2_i8_3_u16, i128 }
%pruv_c_Pruv__tup_2_i8_2_u8_4_bool = type { i128, i128, i1 }
%pruv_c_Pruv__tup_3_i64_4_Flag = type { i128, %pruv_c_Flag }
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
declare void @pruv_panic_repr(i64, ptr) noreturn cold nounwind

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

define internal %pruv_t_Pruv__tup_2_i8_2_u8_4_bool @pack__pruv_body(i8 noundef %p.x, i8 noundef %p.y, i1 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %t1 = insertvalue %pruv_t_Pruv__tup_2_i8_2_u8_4_bool zeroinitializer, i8 %p.x, 0
  %t2 = insertvalue %pruv_t_Pruv__tup_2_i8_2_u8_4_bool %t1, i8 %p.y, 1
  %t3 = insertvalue %pruv_t_Pruv__tup_2_i8_2_u8_4_bool %t2, i1 %p.b, 2
  ret %pruv_t_Pruv__tup_2_i8_2_u8_4_bool %t3
}

define void @pruv_abi_pack(i8 %a.x, i8 %a.y, i64 %a.b, ptr %out) {
entry:
  %c.b = icmp ne i64 %a.b, 0
  %r = call %pruv_t_Pruv__tup_2_i8_2_u8_4_bool @pack__pruv_body(i8 %a.x, i8 %a.y, i1 %c.b)
  %w.1 = extractvalue %pruv_t_Pruv__tup_2_i8_2_u8_4_bool %r, 0
  %w.2 = sext i8 %w.1 to i64
  %w.3 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.2, ptr %w.3
  %w.4 = extractvalue %pruv_t_Pruv__tup_2_i8_2_u8_4_bool %r, 1
  %w.5 = zext i8 %w.4 to i64
  %w.6 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.5, ptr %w.6
  %w.7 = extractvalue %pruv_t_Pruv__tup_2_i8_2_u8_4_bool %r, 2
  %w.8 = zext i1 %w.7 to i64
  %w.9 = getelementptr inbounds i64, ptr %out, i64 2
  store i64 %w.8, ptr %w.9
  ret void
}

define void @pruv_abi_pack__typed(i8 %a.x, i8 %a.y, i64 %a.b, ptr %out) alwaysinline {
entry:
  %c.b = icmp ne i64 %a.b, 0
  %r = call %pruv_t_Pruv__tup_2_i8_2_u8_4_bool @pack__pruv_body(i8 %a.x, i8 %a.y, i1 %c.b)
  %w.1 = extractvalue %pruv_t_Pruv__tup_2_i8_2_u8_4_bool %r, 0
  %w.2 = sext i8 %w.1 to i64
  %w.3 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.2, ptr %w.3
  %w.4 = extractvalue %pruv_t_Pruv__tup_2_i8_2_u8_4_bool %r, 1
  %w.5 = zext i8 %w.4 to i64
  %w.6 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.5, ptr %w.6
  %w.7 = extractvalue %pruv_t_Pruv__tup_2_i8_2_u8_4_bool %r, 2
  %w.8 = zext i1 %w.7 to i64
  %w.9 = getelementptr inbounds i64, ptr %out, i64 2
  store i64 %w.8, ptr %w.9
  ret void
}

define internal i64 @direct__pruv_body(%pruv_t_Pruv__tup_3_i64_4_bool %p.p) alwaysinline {
entry:
  br label %start
start:
  call void @pruv_print_i64(i64 123)
  %t1 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %p.p, 1
  br i1 %t1, label %then.1, label %endif.2
then.1:
  %t2 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %p.p, 0
  ret i64 %t2
endif.2:
  ret i64 0
}

define internal i64 @direct__pruv_entry(%pruv_t_Pruv__tup_3_i64_4_bool %p.p) alwaysinline {
entry:
  %req.budget = alloca i64
  %sp0 = alloca %pruv_t_Pruv__tup_3_i64_4_bool
  br label %start
start:
  %t1 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %p.p, 0
  %t2 = sext i64 %t1 to i128
  %t3 = insertvalue %pruv_c_Pruv__tup_3_i64_4_bool zeroinitializer, i128 %t2, 0
  %t4 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %p.p, 1
  %t5 = insertvalue %pruv_c_Pruv__tup_3_i64_4_bool %t3, i1 %t4, 1
  store i64 1073741824, ptr %req.budget
  store %pruv_t_Pruv__tup_3_i64_4_bool %p.p, ptr %sp0
  %t6 = getelementptr inbounds %pruv_t_Pruv__tup_3_i64_4_bool, ptr %sp0, i32 0, i32 0
  %t7 = load i64, ptr %t6
  %t8 = icmp sge i64 %t7, 0
  br i1 %t8, label %ok.1, label %fail.2
fail.2:
  call void @pruv_panic_requires(ptr @.str.4, ptr @.str.5)
  unreachable
ok.1:
  %t9 = call i64 @direct__pruv_body(%pruv_t_Pruv__tup_3_i64_4_bool %p.p)
  ret i64 %t9
}

define i64 @pruv_abi_direct(ptr %a.p) {
entry:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool zeroinitializer, i64 %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 1
  %w.5 = load i64, ptr %w.4
  %w.6 = icmp ule i64 %w.5, 1
  %w.7 = icmp ne i64 %w.5, 0
  %w.8 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.3, i1 %w.7, 1
  br i1 %w.6, label %enum.ok0, label %enum.bad0
enum.bad0:
  call void @pruv_panic_repr(i64 %w.5, ptr @.str.6)
  unreachable
enum.ok0:
  %r = call i64 @direct__pruv_entry(%pruv_t_Pruv__tup_3_i64_4_bool %w.8)
  ret i64 %r
}

define i64 @pruv_abi_direct__typed(ptr %a.p) alwaysinline {
entry:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool zeroinitializer, i64 %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 1
  %w.5 = load i64, ptr %w.4
  %w.6 = icmp ule i64 %w.5, 1
  %w.7 = icmp ne i64 %w.5, 0
  %w.8 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.3, i1 %w.7, 1
  br i1 %w.6, label %enum.ok0, label %enum.bad0
enum.bad0:
  call void @pruv_panic_repr(i64 %w.5, ptr @.str.6)
  unreachable
enum.ok0:
  %r = call i64 @direct__pruv_entry(%pruv_t_Pruv__tup_3_i64_4_bool %w.8)
  ret i64 %r
}

define internal i64 @nested__pruv_body(%pruv_t_Pruv__tup_3_i64_4_Flag %p.p) alwaysinline {
entry:
  %l0.pruv_tup_d0.a = alloca %pruv_t_Pruv__tup_3_i64_4_Flag
  %l1.n.a = alloca i64
  %l2.flag.a = alloca %pruv_t_Flag
  br label %start
start:
  call void @pruv_print_i64(i64 123)
  store %pruv_t_Pruv__tup_3_i64_4_Flag %p.p, ptr %l0.pruv_tup_d0.a
  %t1 = getelementptr inbounds %pruv_t_Pruv__tup_3_i64_4_Flag, ptr %l0.pruv_tup_d0.a, i32 0, i32 0
  %t2 = load i64, ptr %t1
  store i64 %t2, ptr %l1.n.a
  %t3 = load %pruv_t_Pruv__tup_3_i64_4_Flag, ptr %l0.pruv_tup_d0.a
  %t4 = extractvalue %pruv_t_Pruv__tup_3_i64_4_Flag %t3, 1
  store %pruv_t_Flag %t4, ptr %l2.flag.a
  %t5 = getelementptr inbounds %pruv_t_Flag, ptr %l2.flag.a, i32 0, i32 0
  %t6 = load i1, ptr %t5
  br i1 %t6, label %then.1, label %endif.2
then.1:
  %t7 = load i64, ptr %l1.n.a
  ret i64 %t7
endif.2:
  ret i64 0
}

define i64 @pruv_abi_nested(ptr %a.p) {
entry:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_3_i64_4_Flag zeroinitializer, i64 %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 1
  %w.5 = load i64, ptr %w.4
  %w.6 = icmp ule i64 %w.5, 1
  %w.7 = icmp ne i64 %w.5, 0
  %w.8 = insertvalue %pruv_t_Flag zeroinitializer, i1 %w.7, 0
  %w.9 = insertvalue %pruv_t_Pruv__tup_3_i64_4_Flag %w.3, %pruv_t_Flag %w.8, 1
  br i1 %w.6, label %enum.ok0, label %enum.bad0
enum.bad0:
  call void @pruv_panic_repr(i64 %w.5, ptr @.str.6)
  unreachable
enum.ok0:
  %r = call i64 @nested__pruv_body(%pruv_t_Pruv__tup_3_i64_4_Flag %w.9)
  ret i64 %r
}

define i64 @pruv_abi_nested__typed(ptr %a.p) alwaysinline {
entry:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_3_i64_4_Flag zeroinitializer, i64 %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 1
  %w.5 = load i64, ptr %w.4
  %w.6 = icmp ule i64 %w.5, 1
  %w.7 = icmp ne i64 %w.5, 0
  %w.8 = insertvalue %pruv_t_Flag zeroinitializer, i1 %w.7, 0
  %w.9 = insertvalue %pruv_t_Pruv__tup_3_i64_4_Flag %w.3, %pruv_t_Flag %w.8, 1
  br i1 %w.6, label %enum.ok0, label %enum.bad0
enum.bad0:
  call void @pruv_panic_repr(i64 %w.5, ptr @.str.6)
  unreachable
enum.ok0:
  %r = call i64 @nested__pruv_body(%pruv_t_Pruv__tup_3_i64_4_Flag %w.9)
  ret i64 %r
}

define internal %pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 @widen__pruv_body(%pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 %p.p) alwaysinline {
entry:
  br label %start
start:
  ret %pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 %p.p
}

define void @pruv_abi_widen(ptr %a.p, ptr %out) {
entry:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = trunc i64 %w.2 to i8
  %w.4 = insertvalue %pruv_t_Pruv__tup_2_i8_3_u16 zeroinitializer, i8 %w.3, 0
  %w.5 = getelementptr inbounds i64, ptr %a.p, i64 1
  %w.6 = load i64, ptr %w.5
  %w.7 = trunc i64 %w.6 to i16
  %w.8 = insertvalue %pruv_t_Pruv__tup_2_i8_3_u16 %w.4, i16 %w.7, 1
  %w.9 = insertvalue %pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 zeroinitializer, %pruv_t_Pruv__tup_2_i8_3_u16 %w.8, 0
  %w.10 = getelementptr inbounds i64, ptr %a.p, i64 2
  %w.11 = load i64, ptr %w.10
  %w.12 = trunc i64 %w.11 to i32
  %w.13 = insertvalue %pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 %w.9, i32 %w.12, 1
  %r = call %pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 @widen__pruv_body(%pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 %w.13)
  %w.14 = extractvalue %pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 %r, 0
  %w.15 = extractvalue %pruv_t_Pruv__tup_2_i8_3_u16 %w.14, 0
  %w.16 = sext i8 %w.15 to i64
  %w.17 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.16, ptr %w.17
  %w.18 = extractvalue %pruv_t_Pruv__tup_2_i8_3_u16 %w.14, 1
  %w.19 = zext i16 %w.18 to i64
  %w.20 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.19, ptr %w.20
  %w.21 = extractvalue %pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 %r, 1
  %w.22 = sext i32 %w.21 to i64
  %w.23 = getelementptr inbounds i64, ptr %out, i64 2
  store i64 %w.22, ptr %w.23
  ret void
}

define void @pruv_abi_widen__typed(ptr %a.p, ptr %out) alwaysinline {
entry:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = trunc i64 %w.2 to i8
  %w.4 = insertvalue %pruv_t_Pruv__tup_2_i8_3_u16 zeroinitializer, i8 %w.3, 0
  %w.5 = getelementptr inbounds i64, ptr %a.p, i64 1
  %w.6 = load i64, ptr %w.5
  %w.7 = trunc i64 %w.6 to i16
  %w.8 = insertvalue %pruv_t_Pruv__tup_2_i8_3_u16 %w.4, i16 %w.7, 1
  %w.9 = insertvalue %pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 zeroinitializer, %pruv_t_Pruv__tup_2_i8_3_u16 %w.8, 0
  %w.10 = getelementptr inbounds i64, ptr %a.p, i64 2
  %w.11 = load i64, ptr %w.10
  %w.12 = trunc i64 %w.11 to i32
  %w.13 = insertvalue %pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 %w.9, i32 %w.12, 1
  %r = call %pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 @widen__pruv_body(%pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 %w.13)
  %w.14 = extractvalue %pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 %r, 0
  %w.15 = extractvalue %pruv_t_Pruv__tup_2_i8_3_u16 %w.14, 0
  %w.16 = sext i8 %w.15 to i64
  %w.17 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.16, ptr %w.17
  %w.18 = extractvalue %pruv_t_Pruv__tup_2_i8_3_u16 %w.14, 1
  %w.19 = zext i16 %w.18 to i64
  %w.20 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.19, ptr %w.20
  %w.21 = extractvalue %pruv_t_Pruv__tup_26_Pruv____tup__2__i8__3__u16_3_i32 %r, 1
  %w.22 = sext i32 %w.21 to i64
  %w.23 = getelementptr inbounds i64, ptr %out, i64 2
  store i64 %w.22, ptr %w.23
  ret void
}

define internal i64 @opt__pruv_body({ i1, %pruv_t_Pruv__tup_3_i64_4_bool } %p.p) alwaysinline {
entry:
  %l0.vmatch.a = alloca i64
  br label %start
start:
  %t1 = extractvalue { i1, %pruv_t_Pruv__tup_3_i64_4_bool } %p.p, 0
  br i1 %t1, label %armT.1, label %armF.2
armT.1:
  %t2 = extractvalue { i1, %pruv_t_Pruv__tup_3_i64_4_bool } %p.p, 1
  %t3 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %t2, 1
  br i1 %t3, label %vthen.4, label %velse.5
vthen.4:
  %t4 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %t2, 0
  br label %vend.6
velse.5:
  br label %vend.6
vend.6:
  %t5 = phi i64 [ %t4, %vthen.4 ], [ 0, %velse.5 ]
  store i64 %t5, ptr %l0.vmatch.a
  br label %endmatch.3
armF.2:
  store i64 -1, ptr %l0.vmatch.a
  br label %endmatch.3
endmatch.3:
  %t6 = load i64, ptr %l0.vmatch.a
  ret i64 %t6
}

define i64 @pruv_abi_opt(ptr %a.p) {
entry:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = icmp ne i64 %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 1
  %w.5 = load i64, ptr %w.4
  %w.6 = select i1 %w.3, i64 %w.5, i64 0
  %w.7 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool zeroinitializer, i64 %w.6, 0
  %w.8 = getelementptr inbounds i64, ptr %a.p, i64 2
  %w.9 = load i64, ptr %w.8
  %w.10 = select i1 %w.3, i64 %w.9, i64 0
  %w.11 = icmp ule i64 %w.10, 1
  %w.12 = icmp ne i64 %w.9, 0
  %w.13 = and i1 %w.3, %w.12
  %w.14 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.7, i1 %w.13, 1
  %w.15 = insertvalue { i1, %pruv_t_Pruv__tup_3_i64_4_bool } zeroinitializer, i1 %w.3, 0
  %w.16 = insertvalue { i1, %pruv_t_Pruv__tup_3_i64_4_bool } %w.15, %pruv_t_Pruv__tup_3_i64_4_bool %w.14, 1
  br i1 %w.11, label %enum.ok0, label %enum.bad0
enum.bad0:
  call void @pruv_panic_repr(i64 %w.9, ptr @.str.6)
  unreachable
enum.ok0:
  %r = call i64 @opt__pruv_body({ i1, %pruv_t_Pruv__tup_3_i64_4_bool } %w.16)
  ret i64 %r
}

define i64 @pruv_abi_opt__typed(ptr %a.p) alwaysinline {
entry:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = icmp ne i64 %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 1
  %w.5 = load i64, ptr %w.4
  %w.6 = select i1 %w.3, i64 %w.5, i64 0
  %w.7 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool zeroinitializer, i64 %w.6, 0
  %w.8 = getelementptr inbounds i64, ptr %a.p, i64 2
  %w.9 = load i64, ptr %w.8
  %w.10 = select i1 %w.3, i64 %w.9, i64 0
  %w.11 = icmp ule i64 %w.10, 1
  %w.12 = icmp ne i64 %w.9, 0
  %w.13 = and i1 %w.3, %w.12
  %w.14 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.7, i1 %w.13, 1
  %w.15 = insertvalue { i1, %pruv_t_Pruv__tup_3_i64_4_bool } zeroinitializer, i1 %w.3, 0
  %w.16 = insertvalue { i1, %pruv_t_Pruv__tup_3_i64_4_bool } %w.15, %pruv_t_Pruv__tup_3_i64_4_bool %w.14, 1
  br i1 %w.11, label %enum.ok0, label %enum.bad0
enum.bad0:
  call void @pruv_panic_repr(i64 %w.9, ptr @.str.6)
  unreachable
enum.ok0:
  %r = call i64 @opt__pruv_body({ i1, %pruv_t_Pruv__tup_3_i64_4_bool } %w.16)
  ret i64 %r
}
