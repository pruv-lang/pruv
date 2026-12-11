; Return the first match in a set of Unicode scalar values, or n at end of text.
define internal i64 @pruv_split_set(ptr %s, i64 %n, i64 %start, ptr %set, i64 %count) nounwind {
entry:
  %none = icmp eq i64 %count, 0
  br i1 %none, label %miss, label %scan
scan:
  %at = phi i64 [ %start, %entry ], [ %end, %advance ]
  %eof = icmp uge i64 %at, %n
  br i1 %eof, label %miss, label %lead
lead:
  %p = getelementptr i8, ptr %s, i64 %at
  %byte = load i8, ptr %p, align 1
  %b = zext i8 %byte to i32
  %ascii = icmp ult i32 %b, 128
  %two = icmp ult i32 %b, 224
  %three = icmp ult i32 %b, 240
  %w34 = select i1 %three, i64 3, i64 4
  %w234 = select i1 %two, i64 2, i64 %w34
  %w = select i1 %ascii, i64 1, i64 %w234
  %end = add i64 %at, %w
  %m34 = select i1 %three, i32 15, i32 7
  %m234 = select i1 %two, i32 31, i32 %m34
  %mask = select i1 %ascii, i32 127, i32 %m234
  %prefix = and i32 %b, %mask
  %one = add i64 %at, 1
  br label %decode
decode:
  %i = phi i64 [ %one, %lead ], [ %next, %continuation ]
  %scalar = phi i32 [ %prefix, %lead ], [ %val, %continuation ]
  %full = icmp eq i64 %i, %end
  br i1 %full, label %member, label %continuation
continuation:
  %bp = getelementptr i8, ptr %s, i64 %i
  %bb = load i8, ptr %bp, align 1
  %low = and i8 %bb, 63
  %bits = zext i8 %low to i32
  %high = shl i32 %scalar, 6
  %val = or i32 %high, %bits
  %next = add i64 %i, 1
  br label %decode
member:
  %j = phi i64 [ 0, %decode ], [ %j1, %more ]
  %item = getelementptr i32, ptr %set, i64 %j
  %key = load i32, ptr %item, align 4
  %eq = icmp eq i32 %scalar, %key
  br i1 %eq, label %found, label %more
more:
  %j1 = add i64 %j, 1
  %last = icmp eq i64 %j1, %count
  br i1 %last, label %advance, label %member
advance:
  br label %scan
found:
  ret i64 %at
miss:
  ret i64 %n
}

; mode=set uses an i32 scalar array; otherwise pat is a valid UTF-8 string.
define internal i64 @pruv_split_hi(ptr %s, i64 %n, i64 %k, ptr %pat, i64 %p, i1 %set) nounwind {
entry:
  br i1 %set, label %chars, label %text
chars:
  %at = call i64 @pruv_split_set(ptr %s, i64 %n, i64 %k, ptr %pat, i64 %p)
  ret i64 %at
text:
  %empty = icmp eq i64 %p, 0
  br i1 %empty, label %scalar, label %search
search:
  %match = call i64 @pruv_text_find(ptr %s, i64 %n, ptr %pat, i64 %p, i64 %k)
  %absent = icmp slt i64 %match, 0
  %hi = select i1 %absent, i64 %n, i64 %match
  ret i64 %hi
scalar:
  %initial = icmp eq i64 %k, 0
  br i1 %initial, label %zero, label %piece
zero:
  ret i64 0
piece:
  %lo = sub i64 %k, 1
  %done = icmp eq i64 %lo, %n
  br i1 %done, label %tail, label %read
tail:
  ret i64 %n
read:
  %bound = call i64 @pruv_text_after_empty(ptr %s, i64 %n, i64 %lo)
  ret i64 %bound
}

define internal i64 @pruv_split_next(ptr %s, i64 %n, i64 %k, i64 %hi, i64 %p, i1 %set) nounwind {
entry:
  %end = add i64 %n, 2
  %text = xor i1 %set, true
  %zero = icmp eq i64 %p, 0
  %empty = and i1 %text, %zero
  br i1 %empty, label %scalar, label %normal
scalar:
  %trailing = icmp ugt i64 %k, %n
  %cursor = add i64 %hi, 1
  %next = select i1 %trailing, i64 %end, i64 %cursor
  ret i64 %next
normal:
  %eof = icmp eq i64 %hi, %n
  br i1 %eof, label %finish, label %skip
finish:
  ret i64 %end
skip:
  br i1 %set, label %one, label %substring
one:
  %after = call i64 @pruv_text_after_empty(ptr %s, i64 %n, i64 %hi)
  ret i64 %after
substring:
  %pos = add i64 %hi, %p
  ret i64 %pos
}
