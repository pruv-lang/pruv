; Compute one maximal suffix for the Two-Way critical factorization. The
; opposite byte order gives the other candidate. Return (suffix start, period).
define internal { i64, i64 } @pruv_text_max_suffix(ptr %pat, i64 %length, i1 %reverse) nounwind {
entry:
  br label %scan
scan:
  %suffix = phi i64 [ -1, %entry ], [ %suffix, %smaller ], [ %suffix, %equal ], [ %candidate, %greater ]
  %candidate = phi i64 [ 0, %entry ], [ %skip, %smaller ], [ %repeat_at, %equal ], [ %following, %greater ]
  %k = phi i64 [ 1, %entry ], [ 1, %smaller ], [ %repeat_k, %equal ], [ 1, %greater ]
  %period = phi i64 [ 1, %entry ], [ %new_period, %smaller ], [ %period, %equal ], [ 1, %greater ]
  %pos = add i64 %candidate, %k
  %end = icmp uge i64 %pos, %length
  br i1 %end, label %done, label %compare
compare:
  %other = add i64 %suffix, %k
  %p = getelementptr i8, ptr %pat, i64 %pos
  %q = getelementptr i8, ptr %pat, i64 %other
  %a = load i8, ptr %p, align 1
  %b = load i8, ptr %q, align 1
  %same = icmp eq i8 %a, %b
  br i1 %same, label %equal, label %order
order:
  %lt = icmp ult i8 %a, %b
  %earlier = xor i1 %lt, %reverse
  br i1 %earlier, label %smaller, label %greater
smaller:
  %skip = add i64 %candidate, %k
  %new_period = sub i64 %skip, %suffix
  br label %scan
equal:
  %full = icmp eq i64 %k, %period
  %step = add i64 %candidate, %period
  %repeat_at = select i1 %full, i64 %step, i64 %candidate
  %increment = add i64 %k, 1
  %repeat_k = select i1 %full, i64 1, i64 %increment
  br label %scan
greater:
  %following = add i64 %candidate, 1
  br label %scan
done:
  %cut = add i64 %suffix, 1
  %pair = insertvalue { i64, i64 } poison, i64 %cut, 0
  %result = insertvalue { i64, i64 } %pair, i64 %period, 1
  ret { i64, i64 } %result
}

; Byte offsets are valid UTF-8 boundaries at the public call sites. For nonempty
; valid UTF-8 patterns the first byte cannot match a continuation byte.
define internal i64 @pruv_text_find(ptr %hay, i64 %n, ptr %pat, i64 %p, i64 %start) nounwind {
entry:
  %large = icmp ugt i64 %p, %n
  %last = sub i64 %n, %p
  %past = icmp ugt i64 %start, %last
  %outside = or i1 %large, %past
  br i1 %outside, label %absent, label %check
check:
  %empty = icmp eq i64 %p, 0
  br i1 %empty, label %at_start, label %select_search
at_start:
  ret i64 %start
select_search:
  ; The short path checks at most eight bytes per candidate.
  %short = icmp ule i64 %p, 8
  br i1 %short, label %first, label %factor
first:
  %lead = load i8, ptr %pat, align 1
  %key = zext i8 %lead to i32
  br label %search
search:
  %i = phi i64 [ %start, %first ], [ %next, %advance ]
  %src = getelementptr i8, ptr %hay, i64 %i
  %room = sub i64 %last, %i
  %count = add i64 %room, 1
  %candidate = call ptr @memchr(ptr %src, i32 %key, i64 %count)
  %miss = icmp eq ptr %candidate, null
  br i1 %miss, label %absent, label %compare
compare:
  %ptr = ptrtoint ptr %candidate to i64
  %base = ptrtoint ptr %hay to i64
  %index = sub i64 %ptr, %base
  %diff = call i32 @memcmp(ptr %candidate, ptr %pat, i64 %p)
  %same = icmp eq i32 %diff, 0
  br i1 %same, label %found, label %advance
advance:
  %next = add i64 %index, 1
  %end = icmp eq i64 %index, %last
  br i1 %end, label %absent, label %search
found:
  ret i64 %index
factor:
  %forward = call { i64, i64 } @pruv_text_max_suffix(ptr %pat, i64 %p, i1 false)
  %reverse = call { i64, i64 } @pruv_text_max_suffix(ptr %pat, i64 %p, i1 true)
  %fcut = extractvalue { i64, i64 } %forward, 0
  %rcut = extractvalue { i64, i64 } %reverse, 0
  %use_reverse = icmp ugt i64 %rcut, %fcut
  %factorization = select i1 %use_reverse, { i64, i64 } %reverse, { i64, i64 } %forward
  %cut = extractvalue { i64, i64 } %factorization, 0
  %period = extractvalue { i64, i64 } %factorization, 1
  %overlap = sub i64 %p, %period
  %fits = icmp ule i64 %cut, %overlap
  br i1 %fits, label %period_check, label %aperiodic
period_check:
  %offset = getelementptr i8, ptr %pat, i64 %period
  %difference = call i32 @memcmp(ptr %pat, ptr %offset, i64 %cut)
  %periodic = icmp eq i32 %difference, 0
  br i1 %periodic, label %prepare, label %aperiodic
aperiodic:
  %right_size = sub i64 %p, %cut
  %right_shift = add i64 %right_size, 1
  %larger = icmp ugt i64 %cut, %right_shift
  %safe_shift = select i1 %larger, i64 %cut, i64 %right_shift
  br label %prepare
prepare:
  ; On a period shift the overlapping prefix has already matched.
  %shift = phi i64 [ %period, %period_check ], [ %safe_shift, %aperiodic ]
  %remember = phi i64 [ %overlap, %period_check ], [ 0, %aperiodic ]
  br label %window
window:
  %at = phi i64 [ %start, %prepare ], [ %skip_to, %right_miss ], [ %slide_to, %left_miss ]
  %memory = phi i64 [ 0, %prepare ], [ 0, %right_miss ], [ %remember, %left_miss ]
  %exhausted = icmp ugt i64 %at, %last
  br i1 %exhausted, label %absent, label %right_start
right_start:
  %window_ptr = getelementptr i8, ptr %hay, i64 %at
  %known = icmp ugt i64 %memory, %cut
  %r0 = select i1 %known, i64 %memory, i64 %cut
  br label %right
right:
  %r = phi i64 [ %r0, %right_start ], [ %rnext, %right_compare ]
  %right_done = icmp eq i64 %r, %p
  br i1 %right_done, label %left, label %right_compare
right_compare:
  %rp = getelementptr i8, ptr %pat, i64 %r
  %rh = getelementptr i8, ptr %window_ptr, i64 %r
  %ra = load i8, ptr %rp, align 1
  %rb = load i8, ptr %rh, align 1
  %right_same = icmp eq i8 %ra, %rb
  %rnext = add i64 %r, 1
  br i1 %right_same, label %right, label %right_miss
right_miss:
  %disproved = sub i64 %rnext, %cut
  %skip_to = add i64 %at, %disproved
  br label %window
left:
  %l = phi i64 [ %cut, %right ], [ %prev, %left_compare ]
  %matched = icmp ule i64 %l, %memory
  br i1 %matched, label %two_way_found, label %left_compare
left_compare:
  %prev = sub i64 %l, 1
  %lp = getelementptr i8, ptr %pat, i64 %prev
  %lh = getelementptr i8, ptr %window_ptr, i64 %prev
  %la = load i8, ptr %lp, align 1
  %lb = load i8, ptr %lh, align 1
  %left_same = icmp eq i8 %la, %lb
  br i1 %left_same, label %left, label %left_miss
left_miss:
  %slide_to = add i64 %at, %shift
  br label %window
two_way_found:
  ret i64 %at
absent:
  ret i64 -1
}

; Empty patterns match both ends and every scalar boundary between them.
define internal i64 @pruv_text_after_empty(ptr %hay, i64 %n, i64 %at) nounwind {
entry:
  %first = add i64 %at, 1
  br label %scan
scan:
  %i = phi i64 [ %first, %entry ], [ %next, %byte ]
  %end = icmp uge i64 %i, %n
  br i1 %end, label %done, label %byte
byte:
  %ptr = getelementptr i8, ptr %hay, i64 %i
  %value = load i8, ptr %ptr, align 1
  %bits = and i8 %value, -64
  %continuation = icmp eq i8 %bits, -128
  %next = add i64 %i, 1
  br i1 %continuation, label %scan, label %done
done:
  ret i64 %i
}

; The size pass saturates above isize::MAX. The caller checks the result
; against the String limit before allocating and entering the copy pass.
declare i64 @llvm.sadd.sat.i64(i64, i64)
define internal i64 @pruv_text_replace_pass(ptr %out, i1 %write, ptr %hay, i64 %n, ptr %pat, i64 %p, ptr %repl, i64 %r) alwaysinline nounwind {
entry:
  %empty = icmp eq i64 %p, 0
  br label %scan
scan:
  %start = phi i64 [ 0, %entry ], [ %next, %advance ]
  %previous = phi i64 [ 0, %entry ], [ %end, %advance ]
  %written = phi i64 [ 0, %entry ], [ %newsize, %advance ]
  %at = call i64 @pruv_text_find(ptr %hay, i64 %n, ptr %pat, i64 %p, i64 %start)
  %final = icmp eq i64 %at, -1
  %stop = select i1 %final, i64 %n, i64 %at
  %span = sub i64 %stop, %previous
  %prefix = call i64 @llvm.sadd.sat.i64(i64 %written, i64 %span)
  br i1 %write, label %copy_span, label %match
copy_span:
  %src = getelementptr i8, ptr %hay, i64 %previous
  %dst = getelementptr i8, ptr %out, i64 %written
  call void @llvm.memcpy.p0.p0.i64(ptr %dst, ptr %src, i64 %span, i1 false)
  br label %match
match:
  br i1 %final, label %done, label %replace
replace:
  %newsize = call i64 @llvm.sadd.sat.i64(i64 %prefix, i64 %r)
  %end = add i64 %at, %p
  br i1 %write, label %copy_repl, label %step
copy_repl:
  %target = getelementptr i8, ptr %out, i64 %prefix
  call void @llvm.memcpy.p0.p0.i64(ptr %target, ptr %repl, i64 %r, i1 false)
  br label %step
step:
  br i1 %empty, label %boundary, label %advance
boundary:
  %boundary_at = call i64 @pruv_text_after_empty(ptr %hay, i64 %n, i64 %at)
  br label %advance
advance:
  %next = phi i64 [ %boundary_at, %boundary ], [ %end, %step ]
  br label %scan
done:
  ret i64 %prefix
}

define internal i64 @pruv_text_replace_len(ptr %hay, i64 %n, ptr %pat, i64 %p, i64 %r) nounwind {
  %len = call i64 @pruv_text_replace_pass(ptr null, i1 false, ptr %hay, i64 %n, ptr %pat, i64 %p, ptr null, i64 %r)
  ret i64 %len
}

define internal void @pruv_text_replace_write(ptr %out, ptr %hay, i64 %n, ptr %pat, i64 %p, ptr %repl, i64 %r) nounwind {
  %len = call i64 @pruv_text_replace_pass(ptr %out, i1 true, ptr %hay, i64 %n, ptr %pat, i64 %p, ptr %repl, i64 %r)
  ret void
}

; The caller supplies exactly one encoded Unicode scalar (width 1..4).
define internal {i64, i64} @pruv_text_trim(ptr %hay, i64 %n, ptr %pat, i64 %width) nounwind {
entry:
  br label %left
left:
  %lo = phi i64 [ 0, %entry ], [ %more, %prefix ]
  %remaining = sub i64 %n, %lo
  %fits = icmp uge i64 %remaining, %width
  br i1 %fits, label %prefix, label %right
prefix:
  %head = getelementptr i8, ptr %hay, i64 %lo
  %prefix_cmp = call i32 @memcmp(ptr %head, ptr %pat, i64 %width)
  %matches_head = icmp eq i32 %prefix_cmp, 0
  %more = add i64 %lo, %width
  br i1 %matches_head, label %left, label %right
right:
  %hi = phi i64 [ %n, %left ], [ %n, %prefix ], [ %less, %suffix ]
  %length = sub i64 %hi, %lo
  %room = icmp uge i64 %length, %width
  br i1 %room, label %suffix, label %done
suffix:
  %less = sub i64 %hi, %width
  %tail = getelementptr i8, ptr %hay, i64 %less
  %suffix_cmp = call i32 @memcmp(ptr %tail, ptr %pat, i64 %width)
  %matches_tail = icmp eq i32 %suffix_cmp, 0
  br i1 %matches_tail, label %right, label %done
done:
  %pair = insertvalue {i64, i64} poison, i64 %lo, 0
  %result = insertvalue {i64, i64} %pair, i64 %hi, 1
  ret {i64, i64} %result
}

define internal i64 @pruv_text_matches_count(ptr %hay, i64 %n, ptr %pat, i64 %width) nounwind {
entry:
  %ascii = icmp eq i64 %width, 1
  br i1 %ascii, label %ascii_start, label %scan
ascii_start:
  %key = load i8, ptr %pat
  br label %ascii_loop
ascii_loop:
  %i = phi i64 [ 0, %ascii_start ], [ %next_i, %ascii_byte ]
  %sum = phi i64 [ 0, %ascii_start ], [ %next_sum, %ascii_byte ]
  %end = icmp eq i64 %i, %n
  br i1 %end, label %ascii_done, label %ascii_byte
ascii_byte:
  %ptr = getelementptr i8, ptr %hay, i64 %i
  %byte = load i8, ptr %ptr
  %equal = icmp eq i8 %byte, %key
  %increment = zext i1 %equal to i64
  %next_sum = add i64 %sum, %increment
  %next_i = add i64 %i, 1
  br label %ascii_loop
ascii_done:
  ret i64 %sum
scan:
  %count = phi i64 [ 0, %entry ], [ %inc, %found ]
  %start = phi i64 [ 0, %entry ], [ %next, %found ]
  %at = call i64 @pruv_text_find(ptr %hay, i64 %n, ptr %pat, i64 %width, i64 %start)
  %miss = icmp eq i64 %at, -1
  br i1 %miss, label %done, label %found
found:
  %inc = add i64 %count, 1
  %next = add i64 %at, %width
  br label %scan
done:
  ret i64 %count
}

define internal i64 @pruv_text_rfind_char(ptr %hay, i64 %n, ptr %pat, i64 %width) nounwind {
entry:
  %short = icmp ult i64 %n, %width
  %last = sub i64 %n, %width
  br i1 %short, label %absent, label %scan
scan:
  %at = phi i64 [ %last, %entry ], [ %prev, %advance ]
  %src = getelementptr i8, ptr %hay, i64 %at
  %lead = load i8, ptr %src
  %key = load i8, ptr %pat
  %candidate = icmp eq i8 %lead, %key
  br i1 %candidate, label %compare, label %advance
compare:
  %diff = call i32 @memcmp(ptr %src, ptr %pat, i64 %width)
  %same = icmp eq i32 %diff, 0
  br i1 %same, label %found, label %advance
advance:
  %first = icmp eq i64 %at, 0
  %prev = sub i64 %at, 1
  br i1 %first, label %absent, label %scan
found:
  ret i64 %at
absent:
  ret i64 -1
}
