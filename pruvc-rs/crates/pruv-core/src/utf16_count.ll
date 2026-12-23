; UTF-8 leading bytes each begin one scalar. Four-byte scalars use a surrogate pair.
define internal i64 @pruv_utf16_count(ptr %text, i64 %len) nounwind {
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
  %pair = icmp uge i8 %b, 240
  %one = zext i1 %lead to i64
  %extra = zext i1 %pair to i64
  %units = add nuw i64 %one, %extra
  %total = add nuw i64 %count, %units
  %next = add nuw i64 %i, 1
  br label %check
exit:
  ret i64 %count
}
