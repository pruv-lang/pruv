target datalayout = "e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
target triple = "x86_64-pc-windows-msvc"


%pruv_t_pruv_g3_t_4_Pair_2_b_i = type { i1, i64 }
%pruv_t_pruv_g3_t_4_Pair_2_i_b = type { i64, i1 }
%pruv_c_pruv_g3_t_4_Pair_2_b_i = type { i1, i128 }
%pruv_c_pruv_g3_t_4_Pair_2_i_b = type { i128, i1 }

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

define internal %pruv_t_pruv_g3_t_4_Pair_2_b_i @pruv_g3_f_4_make_2_b_i__pruv_body(i1 noundef %p.a, i64 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %t1 = insertvalue %pruv_t_pruv_g3_t_4_Pair_2_b_i zeroinitializer, i1 %p.a, 0
  %t2 = insertvalue %pruv_t_pruv_g3_t_4_Pair_2_b_i %t1, i64 %p.b, 1
  ret %pruv_t_pruv_g3_t_4_Pair_2_b_i %t2
}

define internal %pruv_t_pruv_g3_t_4_Pair_2_b_i @pruv_g3_f_4_make_2_b_i__pruv_entry(i1 %p.a, i64 noundef %p.b) {
entry:
  br label %start
start:
  %t1 = call %pruv_t_pruv_g3_t_4_Pair_2_b_i @pruv_g3_f_4_make_2_b_i__pruv_body(i1 %p.a, i64 %p.b)
  ret %pruv_t_pruv_g3_t_4_Pair_2_b_i %t1
}

define internal %pruv_t_pruv_g3_t_4_Pair_2_i_b @pruv_g3_f_4_make_2_i_b__pruv_body(i64 noundef %p.a, i1 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %t1 = insertvalue %pruv_t_pruv_g3_t_4_Pair_2_i_b zeroinitializer, i64 %p.a, 0
  %t2 = insertvalue %pruv_t_pruv_g3_t_4_Pair_2_i_b %t1, i1 %p.b, 1
  ret %pruv_t_pruv_g3_t_4_Pair_2_i_b %t2
}

define internal %pruv_t_pruv_g3_t_4_Pair_2_i_b @pruv_g3_f_4_make_2_i_b__pruv_entry(i64 noundef %p.a, i1 %p.b) {
entry:
  br label %start
start:
  %t1 = call %pruv_t_pruv_g3_t_4_Pair_2_i_b @pruv_g3_f_4_make_2_i_b__pruv_body(i64 %p.a, i1 %p.b)
  ret %pruv_t_pruv_g3_t_4_Pair_2_i_b %t1
}

define internal %pruv_t_pruv_g3_t_4_Pair_2_b_i @pruv_g3_f_4_swap_2_i_b__pruv_body(%pruv_t_pruv_g3_t_4_Pair_2_i_b %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = extractvalue %pruv_t_pruv_g3_t_4_Pair_2_i_b %p.p, 1
  %t2 = extractvalue %pruv_t_pruv_g3_t_4_Pair_2_i_b %p.p, 0
  %t3 = call %pruv_t_pruv_g3_t_4_Pair_2_b_i @pruv_g3_f_4_make_2_b_i__pruv_body(i1 %t1, i64 %t2)
  ret %pruv_t_pruv_g3_t_4_Pair_2_b_i %t3
}

define internal %pruv_t_pruv_g3_t_4_Pair_2_b_i @pruv_g3_f_4_swap_2_i_b__pruv_entry(%pruv_t_pruv_g3_t_4_Pair_2_i_b %p.p) {
entry:
  br label %start
start:
  %t1 = call %pruv_t_pruv_g3_t_4_Pair_2_b_i @pruv_g3_f_4_swap_2_i_b__pruv_body(%pruv_t_pruv_g3_t_4_Pair_2_i_b %p.p)
  ret %pruv_t_pruv_g3_t_4_Pair_2_b_i %t1
}

define internal %pruv_t_pruv_g3_t_4_Pair_2_i_b @build__pruv_body(i64 noundef %p.a, i1 noundef %p.b) alwaysinline {
entry:
  br label %start
start:
  %t1 = call %pruv_t_pruv_g3_t_4_Pair_2_i_b @pruv_g3_f_4_make_2_i_b__pruv_body(i64 %p.a, i1 %p.b)
  ret %pruv_t_pruv_g3_t_4_Pair_2_i_b %t1
}

define internal %pruv_t_pruv_g3_t_4_Pair_2_i_b @build__pruv_entry(i64 noundef %p.a, i1 %p.b) alwaysinline {
entry:
  br label %start
start:
  %t1 = call %pruv_t_pruv_g3_t_4_Pair_2_i_b @build__pruv_body(i64 %p.a, i1 %p.b)
  ret %pruv_t_pruv_g3_t_4_Pair_2_i_b %t1
}

define void @pruv_abi_build(i64 %a.a, i64 %a.b, ptr %out) {
entry:
  %c.b = icmp ne i64 %a.b, 0
  %r = call %pruv_t_pruv_g3_t_4_Pair_2_i_b @build__pruv_entry(i64 %a.a, i1 %c.b)
  %w.1 = extractvalue %pruv_t_pruv_g3_t_4_Pair_2_i_b %r, 0
  %w.2 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.1, ptr %w.2
  %w.3 = extractvalue %pruv_t_pruv_g3_t_4_Pair_2_i_b %r, 1
  %w.4 = zext i1 %w.3 to i64
  %w.5 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.4, ptr %w.5
  ret void
}

define void @pruv_abi_build__typed(i64 %a.a, i64 %a.b, ptr %out) alwaysinline {
entry:
  %c.b = icmp ne i64 %a.b, 0
  %r = call %pruv_t_pruv_g3_t_4_Pair_2_i_b @build__pruv_entry(i64 %a.a, i1 %c.b)
  %w.1 = extractvalue %pruv_t_pruv_g3_t_4_Pair_2_i_b %r, 0
  %w.2 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.1, ptr %w.2
  %w.3 = extractvalue %pruv_t_pruv_g3_t_4_Pair_2_i_b %r, 1
  %w.4 = zext i1 %w.3 to i64
  %w.5 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.4, ptr %w.5
  ret void
}

define internal %pruv_t_pruv_g3_t_4_Pair_2_b_i @swap_ib__pruv_body(%pruv_t_pruv_g3_t_4_Pair_2_i_b %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = call %pruv_t_pruv_g3_t_4_Pair_2_b_i @pruv_g3_f_4_swap_2_i_b__pruv_body(%pruv_t_pruv_g3_t_4_Pair_2_i_b %p.p)
  ret %pruv_t_pruv_g3_t_4_Pair_2_b_i %t1
}

define internal %pruv_t_pruv_g3_t_4_Pair_2_b_i @swap_ib__pruv_entry(%pruv_t_pruv_g3_t_4_Pair_2_i_b %p.p) alwaysinline {
entry:
  br label %start
start:
  %t1 = call %pruv_t_pruv_g3_t_4_Pair_2_b_i @swap_ib__pruv_body(%pruv_t_pruv_g3_t_4_Pair_2_i_b %p.p)
  ret %pruv_t_pruv_g3_t_4_Pair_2_b_i %t1
}

define void @pruv_abi_swap_ib(ptr %a.p, ptr %out) {
entry:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = insertvalue %pruv_t_pruv_g3_t_4_Pair_2_i_b zeroinitializer, i64 %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 1
  %w.5 = load i64, ptr %w.4
  %w.6 = icmp ne i64 %w.5, 0
  %w.7 = insertvalue %pruv_t_pruv_g3_t_4_Pair_2_i_b %w.3, i1 %w.6, 1
  %r = call %pruv_t_pruv_g3_t_4_Pair_2_b_i @swap_ib__pruv_entry(%pruv_t_pruv_g3_t_4_Pair_2_i_b %w.7)
  %w.8 = extractvalue %pruv_t_pruv_g3_t_4_Pair_2_b_i %r, 0
  %w.9 = zext i1 %w.8 to i64
  %w.10 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.9, ptr %w.10
  %w.11 = extractvalue %pruv_t_pruv_g3_t_4_Pair_2_b_i %r, 1
  %w.12 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.11, ptr %w.12
  ret void
}

define void @pruv_abi_swap_ib__typed(ptr %a.p, ptr %out) alwaysinline {
entry:
  %w.1 = getelementptr inbounds i64, ptr %a.p, i64 0
  %w.2 = load i64, ptr %w.1
  %w.3 = insertvalue %pruv_t_pruv_g3_t_4_Pair_2_i_b zeroinitializer, i64 %w.2, 0
  %w.4 = getelementptr inbounds i64, ptr %a.p, i64 1
  %w.5 = load i64, ptr %w.4
  %w.6 = icmp ne i64 %w.5, 0
  %w.7 = insertvalue %pruv_t_pruv_g3_t_4_Pair_2_i_b %w.3, i1 %w.6, 1
  %r = call %pruv_t_pruv_g3_t_4_Pair_2_b_i @swap_ib__pruv_entry(%pruv_t_pruv_g3_t_4_Pair_2_i_b %w.7)
  %w.8 = extractvalue %pruv_t_pruv_g3_t_4_Pair_2_b_i %r, 0
  %w.9 = zext i1 %w.8 to i64
  %w.10 = getelementptr inbounds i64, ptr %out, i64 0
  store i64 %w.9, ptr %w.10
  %w.11 = extractvalue %pruv_t_pruv_g3_t_4_Pair_2_b_i %r, 1
  %w.12 = getelementptr inbounds i64, ptr %out, i64 1
  store i64 %w.11, ptr %w.12
  ret void
}
