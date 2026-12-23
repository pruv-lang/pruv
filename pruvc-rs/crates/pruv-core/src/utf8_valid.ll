
declare i1 @llvm.vector.reduce.or.v16i1(<16 x i1>)

; Return the byte offset of the first malformed sequence, or len for valid text.
; Each vector lane checks the continuation requirements of its three predecessors.
define internal i64 @pruv_utf8_prefix(ptr readonly %data, i64 %len) nounwind {
entry:
  br label %ascii

ascii:
  %base = phi i64 [ 0, %entry ], [ %next64, %block ], [ %next16, %advance ]
  %left = sub i64 %len, %base
  %room = icmp uge i64 %left, 64
  br i1 %room, label %block, label %vectors

block:
  %bp = getelementptr inbounds i8, ptr %data, i64 %base
  %bp1 = getelementptr inbounds i8, ptr %bp, i64 16
  %bp2 = getelementptr inbounds i8, ptr %bp, i64 32
  %bp3 = getelementptr inbounds i8, ptr %bp, i64 48
  %v0 = load <16 x i8>, ptr %bp, align 1
  %v1 = load <16 x i8>, ptr %bp1, align 1
  %v2 = load <16 x i8>, ptr %bp2, align 1
  %v3 = load <16 x i8>, ptr %bp3, align 1
  %x = or <16 x i8> %v0, %v1
  %y = or <16 x i8> %v2, %v3
  %bits = or <16 x i8> %x, %y
  %highbits = icmp slt <16 x i8> %bits, zeroinitializer
  %mixed = call i1 @llvm.vector.reduce.or.v16i1(<16 x i1> %highbits)
  %next64 = add i64 %base, 64
  br i1 %mixed, label %vectors, label %ascii

vectors:
  %full = icmp uge i64 %left, 16
  br i1 %full, label %vector, label %head

vector:
  %k = phi i64 [ %base, %vectors ], [ %next16, %tail_room ]
  %prev = phi <16 x i8> [ zeroinitializer, %vectors ], [ %v, %tail_room ]
  %vp = getelementptr inbounds i8, ptr %data, i64 %k
  %v = load <16 x i8>, ptr %vp, align 1
  %p1 = shufflevector <16 x i8> %prev, <16 x i8> %v, <16 x i32> <i32 15, i32 16, i32 17, i32 18, i32 19, i32 20, i32 21, i32 22, i32 23, i32 24, i32 25, i32 26, i32 27, i32 28, i32 29, i32 30>
  %p2 = shufflevector <16 x i8> %prev, <16 x i8> %v, <16 x i32> <i32 14, i32 15, i32 16, i32 17, i32 18, i32 19, i32 20, i32 21, i32 22, i32 23, i32 24, i32 25, i32 26, i32 27, i32 28, i32 29>
  %p3 = shufflevector <16 x i8> %prev, <16 x i8> %v, <16 x i32> <i32 13, i32 14, i32 15, i32 16, i32 17, i32 18, i32 19, i32 20, i32 21, i32 22, i32 23, i32 24, i32 25, i32 26, i32 27, i32 28>
  %need1 = icmp uge <16 x i8> %p1, splat (i8 192)
  %need2 = icmp uge <16 x i8> %p2, splat (i8 224)
  %need3 = icmp uge <16 x i8> %p3, splat (i8 240)
  %need12 = or <16 x i1> %need1, %need2
  %need = or <16 x i1> %need12, %need3
  %cont = icmp slt <16 x i8> %v, splat (i8 -64)
  %wrong = xor <16 x i1> %need, %cont
  ; Exclude C0, C1 and F5..FF and restrict second bytes after E0, ED, F0, F4.
  %pair = and <16 x i8> %v, splat (i8 254)
  %overlong = icmp eq <16 x i8> %pair, splat (i8 192)
  %large = icmp ugt <16 x i8> %v, splat (i8 244)
  %illegal = or <16 x i1> %overlong, %large
  %badtag = or <16 x i1> %illegal, %wrong
  %is_e0 = icmp eq <16 x i8> %p1, splat (i8 224)
  %is_ed = icmp eq <16 x i8> %p1, splat (i8 237)
  %is_f0 = icmp eq <16 x i8> %p1, splat (i8 240)
  %is_f4 = icmp eq <16 x i8> %p1, splat (i8 244)
  %lt_a0 = icmp ult <16 x i8> %v, splat (i8 160)
  %lt_90 = icmp ult <16 x i8> %v, splat (i8 144)
  %bad3 = select <16 x i1> %lt_a0, <16 x i1> %is_e0, <16 x i1> %is_ed
  %bad4 = select <16 x i1> %lt_90, <16 x i1> %is_f0, <16 x i1> %is_f4
  %restricted = or <16 x i1> %bad3, %bad4
  %errors = or <16 x i1> %badtag, %restricted
  %bad = call i1 @llvm.vector.reduce.or.v16i1(<16 x i1> %errors)
  br i1 %bad, label %fallback, label %advance

advance:
  %next16 = add i64 %k, 16
  ; Only discard history after checking the boundary with the preceding vector.
  ; A complete ASCII vector leaves no pending continuation.
  %nonascii = icmp slt <16 x i8> %v, zeroinitializer
  %has_high = call i1 @llvm.vector.reduce.or.v16i1(<16 x i1> %nonascii)
  br i1 %has_high, label %tail_room, label %ascii

tail_room:
  %remaining16 = sub i64 %len, %next16
  %more = icmp uge i64 %remaining16, 16
  br i1 %more, label %vector, label %rewind

fallback:
  %first_block = icmp eq i64 %k, %base
  br i1 %first_block, label %head, label %rewind

rewind:
  ; Recheck the last sequence in the accepted blocks. It can still be incomplete.
  ; Every accepted continuation has a lead within three bytes, so this stops
  ; before crossing the start, including when the tail is empty.
  %pos = phi i64 [ %next16, %tail_room ], [ %k, %fallback ], [ %back, %rewind ]
  %back = sub i64 %pos, 1
  %lastp = getelementptr inbounds i8, ptr %data, i64 %back
  %last = load i8, ptr %lastp
  %continuing = icmp slt i8 %last, -64
  br i1 %continuing, label %rewind, label %head

head:
  %i = phi i64 [ %base, %vectors ], [ %base, %fallback ], [ %back, %rewind ], [ %next, %lead ], [ %end, %continuation ]
  %done = icmp eq i64 %i, %len
  br i1 %done, label %valid, label %lead

lead:
  %p = getelementptr inbounds i8, ptr %data, i64 %i
  %byte = load i8, ptr %p
  %is_ascii = icmp ult i8 %byte, 128
  %next = add i64 %i, 1
  br i1 %is_ascii, label %head, label %sequence

sequence:
  ; Legal multibyte leads are C2..F4.
  %lead_offset = sub i8 %byte, 194
  %lead_ok = icmp ule i8 %lead_offset, 50
  %two = icmp ult i8 %byte, 224
  %three = icmp ult i8 %byte, 240
  %width34 = select i1 %three, i64 3, i64 4
  %width = select i1 %two, i64 2, i64 %width34
  %remaining = sub i64 %len, %i
  %fits = icmp uge i64 %remaining, %width
  %can_read = and i1 %lead_ok, %fits
  br i1 %can_read, label %first, label %invalid

first:
  ; Restrict the second byte for overlong encodings, surrogates and values above U+10FFFF.
  %e0 = icmp eq i8 %byte, 224
  %ed = icmp eq i8 %byte, 237
  %f0 = icmp eq i8 %byte, 240
  %f4 = icmp eq i8 %byte, 244
  %low_base = select i1 %f0, i8 144, i8 128
  %low = select i1 %e0, i8 160, i8 %low_base
  %high_base = select i1 %f4, i8 143, i8 191
  %high = select i1 %ed, i8 159, i8 %high_base
  %second_ptr = getelementptr inbounds i8, ptr %data, i64 %next
  %second = load i8, ptr %second_ptr
  %above_low = icmp uge i8 %second, %low
  %below_high = icmp ule i8 %second, %high
  %second_ok = and i1 %above_low, %below_high
  %after_second = add i64 %i, 2
  %end = add i64 %i, %width
  br i1 %second_ok, label %continuation, label %invalid

continuation:
  %j = phi i64 [ %after_second, %first ], [ %inc, %tail ]
  %complete = icmp eq i64 %j, %end
  br i1 %complete, label %head, label %tail

tail:
  %tail_ptr = getelementptr inbounds i8, ptr %data, i64 %j
  %rest = load i8, ptr %tail_ptr
  %tag = and i8 %rest, 192
  %tail_ok = icmp eq i8 %tag, 128
  %inc = add i64 %j, 1
  br i1 %tail_ok, label %continuation, label %invalid

valid:
  ret i64 %len

invalid:
  ret i64 %i
}

define internal i1 @pruv_utf8_valid(ptr readonly %data, i64 %len) nounwind {
entry:
  %prefix = call i64 @pruv_utf8_prefix(ptr %data, i64 %len)
  %ok = icmp eq i64 %prefix, %len
  ret i1 %ok
}
