; Return the number of LF-terminated lines plus one for a nonempty final tail.
define internal i64 @pruv_lines_count(ptr %text, i64 %len) nounwind {
entry:
  %empty = icmp eq i64 %len, 0
  br i1 %empty, label %zero, label %scan
zero:
  ret i64 0
scan:
  %i = phi i64 [ 0, %entry ], [ %next, %scan ]
  %count = phi i64 [ 0, %entry ], [ %sum, %scan ]
  %p = getelementptr i8, ptr %text, i64 %i
  %b = load i8, ptr %p, align 1
  %lf = icmp eq i8 %b, 10
  %one = zext i1 %lf to i64
  %sum = add i64 %count, %one
  %next = add i64 %i, 1
  %done = icmp eq i64 %next, %len
  br i1 %done, label %end, label %scan
end:
  %tail = xor i64 %one, 1
  %total = add i64 %sum, %tail
  ret i64 %total
}

; The end of a borrowed line excludes CR only if that CR belongs to CRLF.
define internal i64 @pruv_lines_hi(ptr %s, i64 %len, i64 %start) nounwind {
entry:
  br label %scan
scan:
  %i = phi i64 [ %start, %entry ], [ %next, %advance ]
  %done = icmp eq i64 %i, %len
  br i1 %done, label %end, label %read
read:
  %p = getelementptr i8, ptr %s, i64 %i
  %b = load i8, ptr %p, align 1
  %lf = icmp eq i8 %b, 10
  br i1 %lf, label %match, label %advance
advance:
  %next = add i64 %i, 1
  br label %scan
match:
  %first = icmp eq i64 %i, %start
  br i1 %first, label %end, label %previous
previous:
  %prev = sub i64 %i, 1
  %q = getelementptr i8, ptr %s, i64 %prev
  %ch = load i8, ptr %q, align 1
  %cr = icmp eq i8 %ch, 13
  %hi = select i1 %cr, i64 %prev, i64 %i
  ret i64 %hi
end:
  ret i64 %i
}

define internal i64 @pruv_lines_next(ptr %s, i64 %len, i64 %hi) nounwind {
entry:
  %done = icmp eq i64 %hi, %len
  br i1 %done, label %end, label %skip
end:
  ret i64 %len
skip:
  %p = getelementptr i8, ptr %s, i64 %hi
  %b = load i8, ptr %p, align 1
  %cr = icmp eq i8 %b, 13
  %width = select i1 %cr, i64 2, i64 1
  %next = add i64 %hi, %width
  ret i64 %next
}
