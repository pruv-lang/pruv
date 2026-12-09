target datalayout = "e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
target triple = "x86_64-pc-windows-msvc"

@.str.0 = private unnamed_addr constant [11 x i8] c"bool 0..=1\00"
@.str.1 = private unnamed_addr constant [13 x i8] c"array length\00"

%pruv_t_Pruv__tup_3_i64_4_bool = type { i64, i1 }
%pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 = type { %pruv_t_Pruv__tup_3_i64_4_bool, i8 }
%pruv_t_Pruv__tup_2_u8_4_bool = type { i8, i1 }
%pruv_t_Pruv__tup_3_i32_4_bool = type { i32, i1 }
%pruv_c_Pruv__tup_3_i64_4_bool = type { i128, i1 }
%pruv_c_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 = type { %pruv_c_Pruv__tup_3_i64_4_bool, i128 }
%pruv_c_Pruv__tup_2_u8_4_bool = type { i128, i1 }
%pruv_c_Pruv__tup_3_i32_4_bool = type { i128, i1 }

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
declare void @pruv_panic_repr(i64, ptr) noreturn cold nounwind
@pruv_g6_bridge_v1 = external global i8
declare i64 @pruv_g6_v1_pruv_m_f_1_11_equal_units(ptr, i64, ptr, i64) nounwind
declare i8 @pruv_g6_v1_pruv_m_f_1_11_rust_max_i8(i8, i8) nounwind
declare i8 @pruv_g6_v1_pruv_m_f_1_11_rust_max_u8(i8, i8) nounwind
declare i8 @pruv_g6_v1_pruv_m_f_1_11_rust_min_i8(i8, i8) nounwind
declare i8 @pruv_g6_v1_pruv_m_f_1_11_rust_min_u8(i8, i8) nounwind
declare i16 @pruv_g6_v1_pruv_m_f_1_12_rust_max_i16(i16, i16) nounwind
declare i32 @pruv_g6_v1_pruv_m_f_1_12_rust_max_i32(i32, i32) nounwind
declare i64 @pruv_g6_v1_pruv_m_f_1_12_rust_max_i64(i64, i64) nounwind
declare i16 @pruv_g6_v1_pruv_m_f_1_12_rust_max_u16(i16, i16) nounwind
declare i32 @pruv_g6_v1_pruv_m_f_1_12_rust_max_u32(i32, i32) nounwind
declare i64 @pruv_g6_v1_pruv_m_f_1_12_rust_max_u64(i64, i64) nounwind
declare i16 @pruv_g6_v1_pruv_m_f_1_12_rust_min_i16(i16, i16) nounwind
declare i32 @pruv_g6_v1_pruv_m_f_1_12_rust_min_i32(i32, i32) nounwind
declare i64 @pruv_g6_v1_pruv_m_f_1_12_rust_min_i64(i64, i64) nounwind
declare i16 @pruv_g6_v1_pruv_m_f_1_12_rust_min_u16(i16, i16) nounwind
declare i32 @pruv_g6_v1_pruv_m_f_1_12_rust_min_u32(i32, i32) nounwind
declare i64 @pruv_g6_v1_pruv_m_f_1_12_rust_min_u64(i64, i64) nounwind
declare i64 @pruv_g6_v1_pruv_m_f_1_14_rust_max_isize(i64, i64) nounwind
declare i64 @pruv_g6_v1_pruv_m_f_1_14_rust_max_usize(i64, i64) nounwind
declare i64 @pruv_g6_v1_pruv_m_f_1_14_rust_min_isize(i64, i64) nounwind
declare i64 @pruv_g6_v1_pruv_m_f_1_14_rust_min_usize(i64, i64) nounwind
declare void @pruv_g6_v1_pruv_m_f_1_3_add(i8, i8, ptr) nounwind
declare void @pruv_g6_v1_pruv_m_f_1_3_sub(i32, i32, ptr) nounwind
declare void @pruv_g6_v1_pruv_m_f_1_4_nest(ptr, ptr) nounwind

define internal i8 @min_u8__pruv_body(i8 noundef %p.a, i8 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i8 @pruv_g6_v1_pruv_m_f_1_11_rust_min_u8(i8 %p.a, i8 %p.b)
  ret i8 %t1
}

define i8 @pruv_abi_min_u8(i8 %a.a, i8 %a.b) {
entry:
  %r = call i8 @min_u8__pruv_body(i8 %a.a, i8 %a.b)
  ret i8 %r
}

define i8 @pruv_abi_min_u8__typed(i8 %a.a, i8 %a.b) alwaysinline {
entry:
  %r = call i8 @min_u8__pruv_body(i8 %a.a, i8 %a.b)
  ret i8 %r
}

define internal i8 @max_u8__pruv_body(i8 noundef %p.a, i8 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i8 @pruv_g6_v1_pruv_m_f_1_11_rust_max_u8(i8 %p.a, i8 %p.b)
  ret i8 %t1
}

define i8 @pruv_abi_max_u8(i8 %a.a, i8 %a.b) {
entry:
  %r = call i8 @max_u8__pruv_body(i8 %a.a, i8 %a.b)
  ret i8 %r
}

define i8 @pruv_abi_max_u8__typed(i8 %a.a, i8 %a.b) alwaysinline {
entry:
  %r = call i8 @max_u8__pruv_body(i8 %a.a, i8 %a.b)
  ret i8 %r
}

define internal i16 @min_u16__pruv_body(i16 noundef %p.a, i16 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i16 @pruv_g6_v1_pruv_m_f_1_12_rust_min_u16(i16 %p.a, i16 %p.b)
  ret i16 %t1
}

define i16 @pruv_abi_min_u16(i16 %a.a, i16 %a.b) {
entry:
  %r = call i16 @min_u16__pruv_body(i16 %a.a, i16 %a.b)
  ret i16 %r
}

define i16 @pruv_abi_min_u16__typed(i16 %a.a, i16 %a.b) alwaysinline {
entry:
  %r = call i16 @min_u16__pruv_body(i16 %a.a, i16 %a.b)
  ret i16 %r
}

define internal i16 @max_u16__pruv_body(i16 noundef %p.a, i16 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i16 @pruv_g6_v1_pruv_m_f_1_12_rust_max_u16(i16 %p.a, i16 %p.b)
  ret i16 %t1
}

define i16 @pruv_abi_max_u16(i16 %a.a, i16 %a.b) {
entry:
  %r = call i16 @max_u16__pruv_body(i16 %a.a, i16 %a.b)
  ret i16 %r
}

define i16 @pruv_abi_max_u16__typed(i16 %a.a, i16 %a.b) alwaysinline {
entry:
  %r = call i16 @max_u16__pruv_body(i16 %a.a, i16 %a.b)
  ret i16 %r
}

define internal i32 @min_u32__pruv_body(i32 noundef %p.a, i32 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i32 @pruv_g6_v1_pruv_m_f_1_12_rust_min_u32(i32 %p.a, i32 %p.b)
  ret i32 %t1
}

define i32 @pruv_abi_min_u32(i32 %a.a, i32 %a.b) {
entry:
  %r = call i32 @min_u32__pruv_body(i32 %a.a, i32 %a.b)
  ret i32 %r
}

define i32 @pruv_abi_min_u32__typed(i32 %a.a, i32 %a.b) alwaysinline {
entry:
  %r = call i32 @min_u32__pruv_body(i32 %a.a, i32 %a.b)
  ret i32 %r
}

define internal i32 @max_u32__pruv_body(i32 noundef %p.a, i32 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i32 @pruv_g6_v1_pruv_m_f_1_12_rust_max_u32(i32 %p.a, i32 %p.b)
  ret i32 %t1
}

define i32 @pruv_abi_max_u32(i32 %a.a, i32 %a.b) {
entry:
  %r = call i32 @max_u32__pruv_body(i32 %a.a, i32 %a.b)
  ret i32 %r
}

define i32 @pruv_abi_max_u32__typed(i32 %a.a, i32 %a.b) alwaysinline {
entry:
  %r = call i32 @max_u32__pruv_body(i32 %a.a, i32 %a.b)
  ret i32 %r
}

define internal i64 @min_u64__pruv_body(i64 noundef %p.a, i64 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i64 @pruv_g6_v1_pruv_m_f_1_12_rust_min_u64(i64 %p.a, i64 %p.b)
  ret i64 %t1
}

define i64 @pruv_abi_min_u64(i64 %a.a, i64 %a.b) {
entry:
  %r = call i64 @min_u64__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define i64 @pruv_abi_min_u64__typed(i64 %a.a, i64 %a.b) alwaysinline {
entry:
  %r = call i64 @min_u64__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define internal i64 @max_u64__pruv_body(i64 noundef %p.a, i64 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i64 @pruv_g6_v1_pruv_m_f_1_12_rust_max_u64(i64 %p.a, i64 %p.b)
  ret i64 %t1
}

define i64 @pruv_abi_max_u64(i64 %a.a, i64 %a.b) {
entry:
  %r = call i64 @max_u64__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define i64 @pruv_abi_max_u64__typed(i64 %a.a, i64 %a.b) alwaysinline {
entry:
  %r = call i64 @max_u64__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define internal i64 @min_usize__pruv_body(i64 noundef %p.a, i64 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i64 @pruv_g6_v1_pruv_m_f_1_14_rust_min_usize(i64 %p.a, i64 %p.b)
  ret i64 %t1
}

define i64 @pruv_abi_min_usize(i64 %a.a, i64 %a.b) {
entry:
  %r = call i64 @min_usize__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define i64 @pruv_abi_min_usize__typed(i64 %a.a, i64 %a.b) alwaysinline {
entry:
  %r = call i64 @min_usize__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define internal i64 @max_usize__pruv_body(i64 noundef %p.a, i64 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i64 @pruv_g6_v1_pruv_m_f_1_14_rust_max_usize(i64 %p.a, i64 %p.b)
  ret i64 %t1
}

define i64 @pruv_abi_max_usize(i64 %a.a, i64 %a.b) {
entry:
  %r = call i64 @max_usize__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define i64 @pruv_abi_max_usize__typed(i64 %a.a, i64 %a.b) alwaysinline {
entry:
  %r = call i64 @max_usize__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define internal i8 @min_i8__pruv_body(i8 noundef %p.a, i8 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i8 @pruv_g6_v1_pruv_m_f_1_11_rust_min_i8(i8 %p.a, i8 %p.b)
  ret i8 %t1
}

define i8 @pruv_abi_min_i8(i8 %a.a, i8 %a.b) {
entry:
  %r = call i8 @min_i8__pruv_body(i8 %a.a, i8 %a.b)
  ret i8 %r
}

define i8 @pruv_abi_min_i8__typed(i8 %a.a, i8 %a.b) alwaysinline {
entry:
  %r = call i8 @min_i8__pruv_body(i8 %a.a, i8 %a.b)
  ret i8 %r
}

define internal i8 @max_i8__pruv_body(i8 noundef %p.a, i8 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i8 @pruv_g6_v1_pruv_m_f_1_11_rust_max_i8(i8 %p.a, i8 %p.b)
  ret i8 %t1
}

define i8 @pruv_abi_max_i8(i8 %a.a, i8 %a.b) {
entry:
  %r = call i8 @max_i8__pruv_body(i8 %a.a, i8 %a.b)
  ret i8 %r
}

define i8 @pruv_abi_max_i8__typed(i8 %a.a, i8 %a.b) alwaysinline {
entry:
  %r = call i8 @max_i8__pruv_body(i8 %a.a, i8 %a.b)
  ret i8 %r
}

define internal i16 @min_i16__pruv_body(i16 noundef %p.a, i16 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i16 @pruv_g6_v1_pruv_m_f_1_12_rust_min_i16(i16 %p.a, i16 %p.b)
  ret i16 %t1
}

define i16 @pruv_abi_min_i16(i16 %a.a, i16 %a.b) {
entry:
  %r = call i16 @min_i16__pruv_body(i16 %a.a, i16 %a.b)
  ret i16 %r
}

define i16 @pruv_abi_min_i16__typed(i16 %a.a, i16 %a.b) alwaysinline {
entry:
  %r = call i16 @min_i16__pruv_body(i16 %a.a, i16 %a.b)
  ret i16 %r
}

define internal i16 @max_i16__pruv_body(i16 noundef %p.a, i16 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i16 @pruv_g6_v1_pruv_m_f_1_12_rust_max_i16(i16 %p.a, i16 %p.b)
  ret i16 %t1
}

define i16 @pruv_abi_max_i16(i16 %a.a, i16 %a.b) {
entry:
  %r = call i16 @max_i16__pruv_body(i16 %a.a, i16 %a.b)
  ret i16 %r
}

define i16 @pruv_abi_max_i16__typed(i16 %a.a, i16 %a.b) alwaysinline {
entry:
  %r = call i16 @max_i16__pruv_body(i16 %a.a, i16 %a.b)
  ret i16 %r
}

define internal i32 @min_i32__pruv_body(i32 noundef %p.a, i32 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i32 @pruv_g6_v1_pruv_m_f_1_12_rust_min_i32(i32 %p.a, i32 %p.b)
  ret i32 %t1
}

define i32 @pruv_abi_min_i32(i32 %a.a, i32 %a.b) {
entry:
  %r = call i32 @min_i32__pruv_body(i32 %a.a, i32 %a.b)
  ret i32 %r
}

define i32 @pruv_abi_min_i32__typed(i32 %a.a, i32 %a.b) alwaysinline {
entry:
  %r = call i32 @min_i32__pruv_body(i32 %a.a, i32 %a.b)
  ret i32 %r
}

define internal i32 @max_i32__pruv_body(i32 noundef %p.a, i32 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i32 @pruv_g6_v1_pruv_m_f_1_12_rust_max_i32(i32 %p.a, i32 %p.b)
  ret i32 %t1
}

define i32 @pruv_abi_max_i32(i32 %a.a, i32 %a.b) {
entry:
  %r = call i32 @max_i32__pruv_body(i32 %a.a, i32 %a.b)
  ret i32 %r
}

define i32 @pruv_abi_max_i32__typed(i32 %a.a, i32 %a.b) alwaysinline {
entry:
  %r = call i32 @max_i32__pruv_body(i32 %a.a, i32 %a.b)
  ret i32 %r
}

define internal i64 @min_isize__pruv_body(i64 noundef %p.a, i64 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i64 @pruv_g6_v1_pruv_m_f_1_14_rust_min_isize(i64 %p.a, i64 %p.b)
  ret i64 %t1
}

define i64 @pruv_abi_min_isize(i64 %a.a, i64 %a.b) {
entry:
  %r = call i64 @min_isize__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define i64 @pruv_abi_min_isize__typed(i64 %a.a, i64 %a.b) alwaysinline {
entry:
  %r = call i64 @min_isize__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define internal i64 @max_isize__pruv_body(i64 noundef %p.a, i64 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i64 @pruv_g6_v1_pruv_m_f_1_14_rust_max_isize(i64 %p.a, i64 %p.b)
  ret i64 %t1
}

define i64 @pruv_abi_max_isize(i64 %a.a, i64 %a.b) {
entry:
  %r = call i64 @max_isize__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define i64 @pruv_abi_max_isize__typed(i64 %a.a, i64 %a.b) alwaysinline {
entry:
  %r = call i64 @max_isize__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define internal %pruv_t_Pruv__tup_2_u8_4_bool @add_pair__pruv_body(i8 noundef %p.a, i8 noundef %p.b) alwaysinline {
entry:
  %g0 = alloca [2 x i64]
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  call void @pruv_g6_v1_pruv_m_f_1_3_add(i8 %p.a, i8 %p.b, ptr %g0)
  %w.1 = getelementptr inbounds i64, ptr %g0, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = trunc i64 %w.2 to i8
  %w.4 = insertvalue %pruv_t_Pruv__tup_2_u8_4_bool zeroinitializer, i8 %w.3, 0
  %w.5 = getelementptr inbounds i64, ptr %g0, i64 1
  %w.6 = load i64, ptr %w.5
  %w.7 = icmp ule i64 %w.6, 1
  %w.8 = icmp ne i64 %w.6, 0
  %w.9 = insertvalue %pruv_t_Pruv__tup_2_u8_4_bool %w.4, i1 %w.8, 1
  ret %pruv_t_Pruv__tup_2_u8_4_bool %w.9
}

define void @pruv_abi_add_pair(i8 %a.a, i8 %a.b, ptr %out) {
entry:
  %r = call %pruv_t_Pruv__tup_2_u8_4_bool @add_pair__pruv_body(i8 %a.a, i8 %a.b)
  %w.1 = extractvalue %pruv_t_Pruv__tup_2_u8_4_bool %r, 0
  %w.2 = zext i8 %w.1 to i64
  %w.3 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.2, ptr %w.3
  %w.4 = extractvalue %pruv_t_Pruv__tup_2_u8_4_bool %r, 1
  %w.5 = zext i1 %w.4 to i64
  %w.6 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.5, ptr %w.6
  ret void
}

define void @pruv_abi_add_pair__typed(i8 %a.a, i8 %a.b, ptr %out) alwaysinline {
entry:
  %r = call %pruv_t_Pruv__tup_2_u8_4_bool @add_pair__pruv_body(i8 %a.a, i8 %a.b)
  %w.1 = extractvalue %pruv_t_Pruv__tup_2_u8_4_bool %r, 0
  %w.2 = zext i8 %w.1 to i64
  %w.3 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.2, ptr %w.3
  %w.4 = extractvalue %pruv_t_Pruv__tup_2_u8_4_bool %r, 1
  %w.5 = zext i1 %w.4 to i64
  %w.6 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.5, ptr %w.6
  ret void
}

define internal %pruv_t_Pruv__tup_3_i32_4_bool @sub_pair__pruv_body(i32 noundef %p.a, i32 noundef %p.b) alwaysinline {
entry:
  %g0 = alloca [2 x i64]
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  call void @pruv_g6_v1_pruv_m_f_1_3_sub(i32 %p.a, i32 %p.b, ptr %g0)
  %w.1 = getelementptr inbounds i64, ptr %g0, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = trunc i64 %w.2 to i32
  %w.4 = insertvalue %pruv_t_Pruv__tup_3_i32_4_bool zeroinitializer, i32 %w.3, 0
  %w.5 = getelementptr inbounds i64, ptr %g0, i64 1
  %w.6 = load i64, ptr %w.5
  %w.7 = icmp ule i64 %w.6, 1
  %w.8 = icmp ne i64 %w.6, 0
  %w.9 = insertvalue %pruv_t_Pruv__tup_3_i32_4_bool %w.4, i1 %w.8, 1
  ret %pruv_t_Pruv__tup_3_i32_4_bool %w.9
}

define void @pruv_abi_sub_pair(i32 %a.a, i32 %a.b, ptr %out) {
entry:
  %r = call %pruv_t_Pruv__tup_3_i32_4_bool @sub_pair__pruv_body(i32 %a.a, i32 %a.b)
  %w.1 = extractvalue %pruv_t_Pruv__tup_3_i32_4_bool %r, 0
  %w.2 = sext i32 %w.1 to i64
  %w.3 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.2, ptr %w.3
  %w.4 = extractvalue %pruv_t_Pruv__tup_3_i32_4_bool %r, 1
  %w.5 = zext i1 %w.4 to i64
  %w.6 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.5, ptr %w.6
  ret void
}

define void @pruv_abi_sub_pair__typed(i32 %a.a, i32 %a.b, ptr %out) alwaysinline {
entry:
  %r = call %pruv_t_Pruv__tup_3_i32_4_bool @sub_pair__pruv_body(i32 %a.a, i32 %a.b)
  %w.1 = extractvalue %pruv_t_Pruv__tup_3_i32_4_bool %r, 0
  %w.2 = sext i32 %w.1 to i64
  %w.3 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.2, ptr %w.3
  %w.4 = extractvalue %pruv_t_Pruv__tup_3_i32_4_bool %r, 1
  %w.5 = zext i1 %w.4 to i64
  %w.6 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.5, ptr %w.6
  ret void
}

define internal i64 @min_i64__pruv_body(i64 noundef %p.a, i64 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i64 @pruv_g6_v1_pruv_m_f_1_12_rust_min_i64(i64 %p.a, i64 %p.b)
  ret i64 %t1
}

define i64 @pruv_abi_min_i64(i64 %a.a, i64 %a.b) {
entry:
  %r = call i64 @min_i64__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define i64 @pruv_abi_min_i64__typed(i64 %a.a, i64 %a.b) alwaysinline {
entry:
  %r = call i64 @min_i64__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define internal i64 @max_i64__pruv_body(i64 noundef %p.a, i64 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i64 @pruv_g6_v1_pruv_m_f_1_12_rust_max_i64(i64 %p.a, i64 %p.b)
  ret i64 %t1
}

define i64 @pruv_abi_max_i64(i64 %a.a, i64 %a.b) {
entry:
  %r = call i64 @max_i64__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define i64 @pruv_abi_max_i64__typed(i64 %a.a, i64 %a.b) alwaysinline {
entry:
  %r = call i64 @max_i64__pruv_body(i64 %a.a, i64 %a.b)
  ret i64 %r
}

define internal %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 @nested__pruv_body(%pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 %p.x) alwaysinline {
entry:
  %g0 = alloca [3 x i64]
  %g1 = alloca [3 x i64]
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %w.1 = extractvalue %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 %p.x, 0
  %w.2 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.1, 0
  %w.3 = getelementptr inbounds i64, ptr %g0, i64 0
  store i64 %w.2, ptr %w.3
  %w.4 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.1, 1
  %w.5 = zext i1 %w.4 to i64
  %w.6 = getelementptr inbounds i64, ptr %g0, i64 1
  store i64 %w.5, ptr %w.6
  %w.7 = extractvalue %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 %p.x, 1
  %w.8 = zext i8 %w.7 to i64
  %w.9 = getelementptr inbounds i64, ptr %g0, i64 2
  store i64 %w.8, ptr %w.9
  call void @pruv_g6_v1_pruv_m_f_1_4_nest(ptr %g0, ptr %g1)
  %w.10 = getelementptr inbounds i64, ptr %g1, i64 0
  %w.11 = load i64, ptr %w.10
  %w.12 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool zeroinitializer, i64 %w.11, 0
  %w.13 = getelementptr inbounds i64, ptr %g1, i64 1
  %w.14 = load i64, ptr %w.13
  %w.15 = icmp ule i64 %w.14, 1
  %w.16 = icmp ne i64 %w.14, 0
  %w.17 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.12, i1 %w.16, 1
  %w.18 = insertvalue %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 zeroinitializer, %pruv_t_Pruv__tup_3_i64_4_bool %w.17, 0
  %w.19 = getelementptr inbounds i64, ptr %g1, i64 2
  %w.20 = load i64, ptr %w.19
  %w.21 = trunc i64 %w.20 to i8
  %w.22 = insertvalue %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 %w.18, i8 %w.21, 1
  ret %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 %w.22
}

define void @pruv_abi_nested(ptr %a.x, ptr %out) {
entry:
  %w.1 = getelementptr inbounds i64, ptr %a.x, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool zeroinitializer, i64 %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.x, i64 1
  %w.5 = load i64, ptr %w.4
  %w.6 = icmp ule i64 %w.5, 1
  %w.7 = icmp ne i64 %w.5, 0
  %w.8 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.3, i1 %w.7, 1
  %w.9 = insertvalue %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 zeroinitializer, %pruv_t_Pruv__tup_3_i64_4_bool %w.8, 0
  %w.10 = getelementptr inbounds i64, ptr %a.x, i64 2
  %w.11 = load i64, ptr %w.10
  %w.12 = trunc i64 %w.11 to i8
  %w.13 = insertvalue %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 %w.9, i8 %w.12, 1
  br i1 %w.6, label %enum.ok0, label %enum.bad0
enum.bad0:
  call void @pruv_panic_repr(i64 %w.5, ptr @.str.0)
  unreachable
enum.ok0:
  %r = call %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 @nested__pruv_body(%pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 %w.13)
  %w.14 = extractvalue %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 %r, 0
  %w.15 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.14, 0
  %w.16 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.15, ptr %w.16
  %w.17 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.14, 1
  %w.18 = zext i1 %w.17 to i64
  %w.19 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.18, ptr %w.19
  %w.20 = extractvalue %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 %r, 1
  %w.21 = zext i8 %w.20 to i64
  %w.22 = getelementptr inbounds i64, ptr %out, i64 2
  store i64 %w.21, ptr %w.22
  ret void
}

define void @pruv_abi_nested__typed(ptr %a.x, ptr %out) alwaysinline {
entry:
  %w.1 = getelementptr inbounds i64, ptr %a.x, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool zeroinitializer, i64 %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.x, i64 1
  %w.5 = load i64, ptr %w.4
  %w.6 = icmp ule i64 %w.5, 1
  %w.7 = icmp ne i64 %w.5, 0
  %w.8 = insertvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.3, i1 %w.7, 1
  %w.9 = insertvalue %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 zeroinitializer, %pruv_t_Pruv__tup_3_i64_4_bool %w.8, 0
  %w.10 = getelementptr inbounds i64, ptr %a.x, i64 2
  %w.11 = load i64, ptr %w.10
  %w.12 = trunc i64 %w.11 to i8
  %w.13 = insertvalue %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 %w.9, i8 %w.12, 1
  br i1 %w.6, label %enum.ok0, label %enum.bad0
enum.bad0:
  call void @pruv_panic_repr(i64 %w.5, ptr @.str.0)
  unreachable
enum.ok0:
  %r = call %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 @nested__pruv_body(%pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 %w.13)
  %w.14 = extractvalue %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 %r, 0
  %w.15 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.14, 0
  %w.16 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.15, ptr %w.16
  %w.17 = extractvalue %pruv_t_Pruv__tup_3_i64_4_bool %w.14, 1
  %w.18 = zext i1 %w.17 to i64
  %w.19 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.18, ptr %w.19
  %w.20 = extractvalue %pruv_t_Pruv__tup_28_Pruv____tup__3__i64__4__bool_2_u8 %r, 1
  %w.21 = zext i8 %w.20 to i64
  %w.22 = getelementptr inbounds i64, ptr %out, i64 2
  store i64 %w.21, ptr %w.22
  ret void
}

define internal i1 @same_units__pruv_body(ptr noundef noalias nocapture readonly %p.a.a, i64 noundef %p.a.n, ptr noundef noalias nocapture readonly %p.b.a, i64 noundef %p.b.n) alwaysinline {
entry:
  br label %start
start:
  %g6.bridge = load volatile i8, ptr @pruv_g6_bridge_v1
  %t1 = call i64 @pruv_g6_v1_pruv_m_f_1_11_equal_units(ptr %p.a.a, i64 %p.a.n, ptr %p.b.a, i64 %p.b.n)
  %t2 = icmp ne i64 %t1, 0
  ret i1 %t2
}

define i64 @pruv_abi_same_units(ptr %a.a.a, i64 %a.a.n, ptr %a.b.a, i64 %a.b.n) {
entry:
  %ln.or.0 = or i64 %a.a.n, %a.b.n
  %ln.any = icmp ugt i64 %ln.or.0, 1099511627776
  br i1 %ln.any, label %len.slow, label %len.ok
len.slow:
  %ln.p0 = icmp ugt i64 %a.a.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok.0
len.bad.0:
  call void @pruv_panic_repr(i64 %a.a.n, ptr @.str.1)
  unreachable
len.ok.0:
  %ln.p1 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p1, label %len.bad.1, label %len.ok.1
len.bad.1:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.1)
  unreachable
len.ok.1:
  br label %len.ok
len.ok:
  %r = call i1 @same_units__pruv_body(ptr %a.a.a, i64 %a.a.n, ptr %a.b.a, i64 %a.b.n)
  %rz = zext i1 %r to i64
  ret i64 %rz
}

define i64 @pruv_abi_same_units__typed(ptr %a.a.a, i64 %a.a.n, ptr %a.b.a, i64 %a.b.n) alwaysinline {
entry:
  %ln.or.0 = or i64 %a.a.n, %a.b.n
  %ln.any = icmp ugt i64 %ln.or.0, 1099511627776
  br i1 %ln.any, label %len.slow, label %len.ok
len.slow:
  %ln.p0 = icmp ugt i64 %a.a.n, 1099511627776
  br i1 %ln.p0, label %len.bad.0, label %len.ok.0
len.bad.0:
  call void @pruv_panic_repr(i64 %a.a.n, ptr @.str.1)
  unreachable
len.ok.0:
  %ln.p1 = icmp ugt i64 %a.b.n, 1099511627776
  br i1 %ln.p1, label %len.bad.1, label %len.ok.1
len.bad.1:
  call void @pruv_panic_repr(i64 %a.b.n, ptr @.str.1)
  unreachable
len.ok.1:
  br label %len.ok
len.ok:
  %r = call i1 @same_units__pruv_body(ptr %a.a.a, i64 %a.a.n, ptr %a.b.a, i64 %a.b.n)
  %rz = zext i1 %r to i64
  ret i64 %rz
}
