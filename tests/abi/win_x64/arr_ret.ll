; Windows x64 sample: an array return keeps the 'last explicit out pointer + void' form. No hidden sret.
; out receives { ptr, i64 } (pointer, length). The body returns the input slice as is.
target datalayout = "e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
target triple = "x86_64-pc-windows-msvc"

define internal { ptr, i64 } @arr__pruv_entry(ptr %a.v.a, i64 %a.v.n) #0 {
entry:
  %s = insertvalue { ptr, i64 } undef, ptr %a.v.a, 0
  %r = insertvalue { ptr, i64 } %s, i64 %a.v.n, 1
  ret { ptr, i64 } %r
}

define void @pruv_abi_arr(ptr %a.v.a, i64 %a.v.n, ptr %out) {
entry:
  %r = call { ptr, i64 } @arr__pruv_entry(ptr %a.v.a, i64 %a.v.n)
  %x0 = extractvalue { ptr, i64 } %r, 0
  %x1 = extractvalue { ptr, i64 } %r, 1
  %o0 = getelementptr inbounds { ptr, i64 }, ptr %out, i32 0, i32 0
  %o1 = getelementptr inbounds { ptr, i64 }, ptr %out, i32 0, i32 1
  store ptr %x0, ptr %o0
  store i64 %x1, ptr %o1
  ret void
}

attributes #0 = { noinline }
