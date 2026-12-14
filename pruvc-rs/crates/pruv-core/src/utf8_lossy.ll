
; Count first, then write into the final allocation. Each invalid maximal subpart
; consumes the lead and exactly the continuation bytes accepted so far. The
; rejected byte (if any) starts the next sequence. Copy valid runs in bulk.
define internal i64 @pruv_lossy_pass(ptr readonly %src, i64 %len, i64 %prefix, ptr writeonly %out) alwaysinline nounwind {
entry:
  %write = icmp ne ptr %out, null
  br label %head

head:
  %i = phi i64 [ %prefix, %entry ], [ %next, %lead ], [ %j, %check ], [ %stop, %resume ]
  %start = phi i64 [ 0, %entry ], [ %start, %lead ], [ %start, %check ], [ %stop, %resume ]
  %written = phi i64 [ 0, %entry ], [ %written, %lead ], [ %written, %check ], [ %after, %resume ]
  %done = icmp eq i64 %i, %len
  br i1 %done, label %flush, label %lead

lead:
  %p = getelementptr inbounds i8, ptr %src, i64 %i
  %b = load i8, ptr %p
  %next = add i64 %i, 1
  %ascii = icmp ult i8 %b, 128
  br i1 %ascii, label %head, label %width

width:
  %off = sub i8 %b, 194
  %legal = icmp ule i8 %off, 50
  %two = icmp ult i8 %b, 224
  %three = icmp ult i8 %b, 240
  %wide = select i1 %three, i64 3, i64 4
  %size = select i1 %two, i64 2, i64 %wide
  %end = add i64 %i, %size
  %e0 = icmp eq i8 %b, 224
  %ed = icmp eq i8 %b, 237
  %f0 = icmp eq i8 %b, 240
  %f4 = icmp eq i8 %b, 244
  %lo4 = select i1 %f0, i8 144, i8 128
  %lo = select i1 %e0, i8 160, i8 %lo4
  %hi4 = select i1 %f4, i8 143, i8 191
  %hi = select i1 %ed, i8 159, i8 %hi4
  br i1 %legal, label %check, label %flush

check:
  %j = phi i64 [ %next, %width ], [ %advance, %tail ]
  %lower = phi i8 [ %lo, %width ], [ 128, %tail ]
  %upper = phi i8 [ %hi, %width ], [ 191, %tail ]
  %complete = icmp eq i64 %j, %end
  br i1 %complete, label %head, label %room

room:
  %truncated = icmp eq i64 %j, %len
  br i1 %truncated, label %flush, label %tail

tail:
  %q = getelementptr inbounds i8, ptr %src, i64 %j
  %c = load i8, ptr %q
  %above = icmp uge i8 %c, %lower
  %below = icmp ule i8 %c, %upper
  %ok = and i1 %above, %below
  %advance = add i64 %j, 1
  br i1 %ok, label %check, label %flush

flush:
  %stop = phi i64 [ %i, %head ], [ %next, %width ], [ %j, %room ], [ %j, %tail ]
  %run = sub i64 %i, %start
  %total = add i64 %written, %run
  %nonempty = icmp ne i64 %run, 0
  %copy_run = and i1 %write, %nonempty
  br i1 %copy_run, label %copy, label %count

copy:
  %from = getelementptr inbounds i8, ptr %src, i64 %start
  %to = getelementptr inbounds i8, ptr %out, i64 %written
  call void @llvm.memcpy.p0.p0.i64(ptr %to, ptr %from, i64 %run, i1 false)
  br label %count

replace:
  %r0 = getelementptr inbounds i8, ptr %out, i64 %total
  %r1 = getelementptr inbounds i8, ptr %r0, i64 1
  %r2 = getelementptr inbounds i8, ptr %r0, i64 2
  store i8 239, ptr %r0
  store i8 191, ptr %r1
  store i8 189, ptr %r2
  br label %resume

count:
  br i1 %done, label %finish, label %emit

emit:
  br i1 %write, label %replace, label %resume

resume:
  ; The count is at most 3 * 2^40, so i64 cannot overflow.
  %after = add i64 %total, 3
  br label %head

finish:
  ret i64 %total
}

@pruv_lossy_limit = private unnamed_addr constant [14 x i8] c"string length\00"
define internal { ptr, i64, i64 } @pruv_utf8_lossy(ptr readonly %src, i64 %len) nounwind {
entry:
  %empty = icmp eq i64 %len, 0
  br i1 %empty, label %none, label %size
none:
  ret { ptr, i64, i64 } zeroinitializer
size:
  ; Both passes skip the validated prefix. For valid text they immediately
  ; flush one whole run, with no second validation or temporary allocation.
  %prefix = call i64 @pruv_utf8_prefix(ptr %src, i64 %len)
  %n = call i64 @pruv_lossy_pass(ptr %src, i64 %len, i64 %prefix, ptr null)
  %big = icmp ugt i64 %n, 1099511627776
  br i1 %big, label %fail, label %alloc
fail:
  call void @pruv_panic_repr(i64 %n, ptr @pruv_lossy_limit)
  unreachable
alloc:
  %data = call ptr @pruv_raw_alloc_v3(i64 %n, i64 1, i64 1)
  call i64 @pruv_lossy_pass(ptr %src, i64 %len, i64 %prefix, ptr %data)
  %a = insertvalue { ptr, i64, i64 } zeroinitializer, ptr %data, 0
  %b = insertvalue { ptr, i64, i64 } %a, i64 %n, 1
  %result = insertvalue { ptr, i64, i64 } %b, i64 %n, 2
  ret { ptr, i64, i64 } %result
}
