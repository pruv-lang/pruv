; Count UTF-8 leading bytes. Continuations are -128..-65 as signed bytes.
define internal i64 @pruv_chars_count(ptr %text, i64 %len) nounwind {
entry:
  br label %check
check:
  %i = phi i64 [ 0, %entry ], [ %next, %body ]
  %count = phi i64 [ 0, %entry ], [ %total, %body ]
  %done = icmp eq i64 %i, %len
  br i1 %done, label %exit, label %body
body:
  %p = getelementptr inbounds i8, ptr %text, i64 %i
  %b = load i8, ptr %p
  %lead = icmp sge i8 %b, -64
  %one = zext i1 %lead to i64
  %total = add nuw i64 %count, %one
  %next = add nuw i64 %i, 1
  br label %check
exit:
  ret i64 %count
}
