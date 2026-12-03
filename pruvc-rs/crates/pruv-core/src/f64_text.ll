; Binary64 parsing and shortest fixed-point display. See f64_text.c.
@pruv_f64_str = private unnamed_addr constant [4 x i8] c"inf\00", align 1
@pruv_f64_str.1 = private unnamed_addr constant [4 x i8] c"nan\00", align 1
@pruv_f64_str.2 = private unnamed_addr constant [9 x i8] c"infinity\00", align 1
@pruv_f64_str.3 = private unnamed_addr constant [5 x i8] c"%.*e\00", align 1
@pruv_f64_str.4 = private unnamed_addr constant [5 x i8] c"1e%d\00", align 1
@pruv_f64_str.5 = private unnamed_addr constant [8 x i8] c"%.1074e\00", align 1

define internal i1 @pruv_f64_parse(ptr %data, i64 %len, ptr %out) {
entry:
  %local = alloca [256 x i8], align 16
  %0 = add i64 %len, 1
  %or.cond = icmp ult i64 %0, 2
  br i1 %or.cond, label %return, label %if.end

if.end:                                           ; preds = %entry
  %1 = load i8, ptr %data, align 1
  %cmp1 = icmp eq i8 %1, 43
  %cmp5 = icmp eq i8 %1, 45
  %narrow = or i1 %cmp1, %cmp5
  %lor.ext = zext i1 %narrow to i64
  %call = call i64 @pruv_f64_digits(ptr nonnull %data, i64 %len, i64 %lor.ext)
  %cmp8 = icmp ne i64 %call, %lor.ext
  %cmp10 = icmp ult i64 %call, %len
  br i1 %cmp10, label %land.lhs.true, label %if.end20

land.lhs.true:                                    ; preds = %if.end
  %arrayidx12 = getelementptr inbounds i8, ptr %data, i64 %call
  %2 = load i8, ptr %arrayidx12, align 1
  %cmp14 = icmp eq i8 %2, 46
  br i1 %cmp14, label %if.then16, label %if.end20

if.then16:                                        ; preds = %land.lhs.true
  %inc = add i64 %call, 1
  %call17 = call i64 @pruv_f64_digits(ptr nonnull %data, i64 %len, i64 %inc)
  %cmp18 = icmp ne i64 %call17, %inc
  %or162 = or i1 %cmp8, %cmp18
  br label %if.end20

if.end20:                                         ; preds = %if.then16, %land.lhs.true, %if.end
  %any.0.in = phi i1 [ %or162, %if.then16 ], [ %cmp8, %land.lhs.true ], [ %cmp8, %if.end ]
  %i.0 = phi i64 [ %call17, %if.then16 ], [ %call, %land.lhs.true ], [ %call, %if.end ]
  br i1 %any.0.in, label %if.then22, label %if.else

if.then22:                                        ; preds = %if.end20
  %cmp23 = icmp ult i64 %i.0, %len
  br i1 %cmp23, label %land.lhs.true25, label %if.end53

land.lhs.true25:                                  ; preds = %if.then22
  %arrayidx26 = getelementptr inbounds i8, ptr %data, i64 %i.0
  %3 = load i8, ptr %arrayidx26, align 1
  %4 = and i8 %3, -33
  %cmp29 = icmp eq i8 %4, 69
  br i1 %cmp29, label %if.then31, label %if.end53

if.then31:                                        ; preds = %land.lhs.true25
  %inc32 = add i64 %i.0, 1
  %cmp33 = icmp ult i64 %inc32, %len
  br i1 %cmp33, label %land.lhs.true35, label %if.end47

land.lhs.true35:                                  ; preds = %if.then31
  %arrayidx36 = getelementptr inbounds i8, ptr %data, i64 %inc32
  %5 = load i8, ptr %arrayidx36, align 1
  switch i8 %5, label %if.end47 [
    i8 43, label %if.then45
    i8 45, label %if.then45
  ]

if.then45:                                        ; preds = %land.lhs.true35, %land.lhs.true35
  %inc46 = add i64 %i.0, 2
  br label %if.end47

if.end47:                                         ; preds = %land.lhs.true35, %if.then45, %if.then31
  %i.1 = phi i64 [ %inc46, %if.then45 ], [ %inc32, %if.then31 ], [ %inc32, %land.lhs.true35 ]
  %call48 = call i64 @pruv_f64_digits(ptr nonnull %data, i64 %len, i64 %i.1)
  %cmp49.not = icmp eq i64 %call48, %i.1
  br i1 %cmp49.not, label %return, label %if.end53

if.end53:                                         ; preds = %if.end47, %land.lhs.true25, %if.then22
  %i.2 = phi i64 [ %call48, %if.end47 ], [ %i.0, %land.lhs.true25 ], [ %i.0, %if.then22 ]
  %cmp54.not = icmp eq i64 %i.2, %len
  br i1 %cmp54.not, label %if.end78, label %return

if.else:                                          ; preds = %if.end20
  %add.ptr = getelementptr inbounds i8, ptr %data, i64 %lor.ext
  %sub = sub i64 %len, %lor.ext
  switch i64 %sub, label %return [
    i64 3, label %land.lhs.true60
    i64 8, label %land.lhs.true69
  ]

land.lhs.true60:                                  ; preds = %if.else
  %call61 = call i32 @pruv_f64_word(ptr nonnull %add.ptr, i64 3, ptr nonnull @pruv_f64_str)
  %tobool62.not = icmp eq i32 %call61, 0
  br i1 %tobool62.not, label %lor.lhs.false63, label %if.end78

lor.lhs.false63:                                  ; preds = %land.lhs.true60
  %call64 = call i32 @pruv_f64_word(ptr nonnull %add.ptr, i64 3, ptr nonnull @pruv_f64_str.1)
  %tobool65.not = icmp eq i32 %call64, 0
  br i1 %tobool65.not, label %lor.lhs.false66, label %if.end78

lor.lhs.false66:                                  ; preds = %lor.lhs.false63
  %cmp67 = icmp eq i64 %sub, 8
  br i1 %cmp67, label %land.lhs.true69, label %return

land.lhs.true69:                                  ; preds = %if.else, %lor.lhs.false66
  %call70 = call i32 @pruv_f64_word(ptr nonnull %add.ptr, i64 8, ptr nonnull @pruv_f64_str.2)
  %tobool71.not = icmp eq i32 %call70, 0
  br i1 %tobool71.not, label %return, label %if.end78

if.end78:                                         ; preds = %land.lhs.true60, %lor.lhs.false63, %land.lhs.true69, %if.end53
  %cmp79 = icmp ult i64 %len, 256
  br i1 %cmp79, label %cond.end, label %cond.false

cond.false:                                       ; preds = %if.end78
  %call81 = call ptr @malloc(i64 %0)
  br label %cond.end

cond.end:                                         ; preds = %if.end78, %cond.false
  %cond = phi ptr [ %call81, %cond.false ], [ %local, %if.end78 ]
  %tobool82.not = icmp ne ptr %cond, null
  br i1 %tobool82.not, label %for.cond.preheader, label %alloc.fail

alloc.fail:                                       ; preds = %cond.end
  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)
  unreachable

for.cond.preheader:                               ; preds = %cond.end
  %cmp85163.not = icmp eq i64 %len, 0
  br i1 %cmp85163.not, label %for.end, label %for.body

for.body:                                         ; preds = %for.cond.preheader, %for.body
  %i.3164 = phi i64 [ %inc89, %for.body ], [ 0, %for.cond.preheader ]
  %arrayidx87 = getelementptr inbounds i8, ptr %data, i64 %i.3164
  %6 = load i8, ptr %arrayidx87, align 1
  %arrayidx88 = getelementptr inbounds i8, ptr %cond, i64 %i.3164
  store i8 %6, ptr %arrayidx88, align 1
  %inc89 = add i64 %i.3164, 1
  %exitcond.not = icmp eq i64 %inc89, %len
  br i1 %exitcond.not, label %for.end, label %for.body

for.end:                                          ; preds = %for.body, %for.cond.preheader
  %arrayidx90 = getelementptr inbounds i8, ptr %cond, i64 %len
  store i8 0, ptr %arrayidx90, align 1
  %call91 = call double @strtod(ptr nonnull %cond, ptr null)
  store double %call91, ptr %out, align 8
  %cmp92 = icmp ugt i64 %len, 255
  br i1 %cmp92, label %if.then94, label %cleanup96

if.then94:                                        ; preds = %for.end
  call void @free(ptr nonnull %cond)
  br label %cleanup96

cleanup96:                                        ; preds = %for.end, %if.then94
  br label %return

return:                                           ; preds = %cleanup96, %if.end47, %if.end53, %lor.lhs.false66, %land.lhs.true69, %if.else, %entry
  %retval.4 = phi i1 [ false, %entry ], [ %tobool82.not, %cleanup96 ], [ false, %if.end47 ], [ false, %if.end53 ], [ false, %lor.lhs.false66 ], [ false, %land.lhs.true69 ], [ false, %if.else ]
  ret i1 %retval.4
}

define internal i64 @pruv_f64_digits(ptr %s, i64 %n, i64 %i) {
entry:
  %cmp12 = icmp ult i64 %i, %n
  br i1 %cmp12, label %land.lhs.true, label %while.end

land.lhs.true:                                    ; preds = %entry, %while.body
  %i.addr.013 = phi i64 [ %inc, %while.body ], [ %i, %entry ]
  %arrayidx = getelementptr inbounds i8, ptr %s, i64 %i.addr.013
  %0 = load i8, ptr %arrayidx, align 1
  %1 = add i8 %0, -48
  %or.cond = icmp ult i8 %1, 10
  br i1 %or.cond, label %while.body, label %while.end

while.body:                                       ; preds = %land.lhs.true
  %inc = add i64 %i.addr.013, 1
  %exitcond.not = icmp eq i64 %inc, %n
  br i1 %exitcond.not, label %while.end, label %land.lhs.true

while.end:                                        ; preds = %while.body, %land.lhs.true, %entry
  %i.addr.0.lcssa = phi i64 [ %i, %entry ], [ %n, %while.body ], [ %i.addr.013, %land.lhs.true ]
  ret i64 %i.addr.0.lcssa
}

define internal i32 @pruv_f64_word(ptr %s, i64 %n, ptr %word) {
entry:
  %cmp.not8 = icmp eq i64 %n, 0
  br i1 %cmp.not8, label %cleanup, label %for.body.preheader

for.body.preheader:                               ; preds = %entry
  %0 = load i8, ptr %s, align 1
  %1 = or i8 %0, 32
  %2 = load i8, ptr %word, align 1
  %cmp3.not12 = icmp eq i8 %1, %2
  br i1 %cmp3.not12, label %for.cond, label %cleanup

for.cond:                                         ; preds = %for.body.preheader, %for.body
  %i.0913 = phi i64 [ %inc, %for.body ], [ 0, %for.body.preheader ]
  %inc = add i64 %i.0913, 1
  %exitcond = icmp eq i64 %inc, %n
  br i1 %exitcond, label %cleanup.loopexit, label %for.body

for.body:                                         ; preds = %for.cond
  %arrayidx = getelementptr inbounds i8, ptr %s, i64 %inc
  %3 = load i8, ptr %arrayidx, align 1
  %4 = or i8 %3, 32
  %arrayidx1 = getelementptr inbounds i8, ptr %word, i64 %inc
  %5 = load i8, ptr %arrayidx1, align 1
  %cmp3.not = icmp eq i8 %4, %5
  br i1 %cmp3.not, label %for.cond, label %cleanup.loopexit

cleanup.loopexit:                                 ; preds = %for.cond, %for.body
  %cmp.not.le = icmp uge i64 %inc, %n
  br label %cleanup

cleanup:                                          ; preds = %cleanup.loopexit, %for.body.preheader, %entry
  %cmp.not.lcssa = phi i1 [ %cmp.not8, %entry ], [ %cmp.not8, %for.body.preheader ], [ %cmp.not.le, %cleanup.loopexit ]
  %spec.select = zext i1 %cmp.not.lcssa to i32
  ret i32 %spec.select
}

declare ptr @malloc(i64 noundef)

declare double @strtod(ptr noundef, ptr noundef)

declare void @free(ptr noundef)

define internal i64 @pruv_f64_display(double %x, ptr %buf) {
entry:
  %digits = alloca [17 x i8], align 16
  %tmp = alloca [32 x i8], align 16
  %signed.bits = bitcast double %x to i64
  %abs.bits = and i64 %signed.bits, 9223372036854775807
  %0 = bitcast i64 %abs.bits to double
  %and = bitcast double %0 to i64
  %shr1 = lshr i64 %and, 52
  %conv = trunc i64 %shr1 to i32
  %and2 = and i64 %and, 4503599627370495
  %cmp = icmp eq i64 %shr1, 2047
  %tobool = icmp ne i64 %and2, 0
  %or.cond = and i1 %cmp, %tobool
  br i1 %or.cond, label %if.then, label %if.end

if.then:                                          ; preds = %entry
  store i8 78, ptr %buf, align 1
  %arrayidx4 = getelementptr inbounds i8, ptr %buf, i64 1
  store i8 97, ptr %arrayidx4, align 1
  %arrayidx5 = getelementptr inbounds i8, ptr %buf, i64 2
  store i8 78, ptr %arrayidx5, align 1
  br label %cleanup218

if.end:                                           ; preds = %entry
  %1 = bitcast double %x to i64
  %tobool6.not = icmp sgt i64 %1, -1
  br i1 %tobool6.not, label %if.end9, label %if.then7

if.then7:                                         ; preds = %if.end
  store i8 45, ptr %buf, align 1
  br label %if.end9

if.end9:                                          ; preds = %if.then7, %if.end
  %n.0 = phi i64 [ 1, %if.then7 ], [ 0, %if.end ]
  br i1 %cmp, label %if.then12, label %if.end19

if.then12:                                        ; preds = %if.end9
  %arrayidx14 = getelementptr inbounds i8, ptr %buf, i64 %n.0
  store i8 105, ptr %arrayidx14, align 1
  %inc15 = or i64 %n.0, 2
  %arrayidx16 = getelementptr inbounds i8, ptr %arrayidx14, i64 1
  store i8 110, ptr %arrayidx16, align 1
  %inc17 = add i64 %n.0, 3
  %arrayidx18 = getelementptr inbounds i8, ptr %buf, i64 %inc15
  store i8 102, ptr %arrayidx18, align 1
  br label %cleanup218

if.end19:                                         ; preds = %if.end9
  %tobool20.not = icmp eq i64 %and, 0
  br i1 %tobool20.not, label %if.then21, label %if.end24

if.then21:                                        ; preds = %if.end19
  %inc22 = add i64 %n.0, 1
  %arrayidx23 = getelementptr inbounds i8, ptr %buf, i64 %n.0
  store i8 48, ptr %arrayidx23, align 1
  br label %cleanup218

if.end24:                                         ; preds = %if.end19
  %tobool25.not = icmp ult i64 %and, 4503599627370496
  %or = or i64 %and2, 4503599627370496
  %cond = select i1 %tobool25.not, i64 %and2, i64 %or
  %2 = add i32 %conv, -1075
  %sub31 = select i1 %tobool25.not, i32 -1074, i32 %2
  %and32313 = and i64 %cond, 1
  %tobool33.not314 = icmp eq i64 %and32313, 0
  br i1 %tobool33.not314, label %while.body, label %while.end

while.body:                                       ; preds = %if.end24, %while.body
  %q.0316 = phi i32 [ %inc35, %while.body ], [ %sub31, %if.end24 ]
  %significand.0315 = phi i64 [ %shr34, %while.body ], [ %cond, %if.end24 ]
  %shr34 = lshr exact i64 %significand.0315, 1
  %inc35 = add i32 %q.0316, 1
  %3 = and i64 %significand.0315, 2
  %tobool33.not = icmp eq i64 %3, 0
  br i1 %tobool33.not, label %while.body, label %while.end

while.end:                                        ; preds = %while.body, %if.end24
  %q.0.lcssa = phi i32 [ %sub31, %if.end24 ], [ %inc35, %while.body ]
  br label %for.cond

for.cond:                                         ; preds = %cleanup152, %while.end
  %indvars.iv356 = phi i32 [ %indvars.iv.next357, %cleanup152 ], [ 1, %while.end ]
  %indvars.iv348 = phi i64 [ %indvars.iv.next349, %cleanup152 ], [ 1, %while.end ]
  %indvars.iv338 = phi i32 [ %indvars.iv.next339, %cleanup152 ], [ 3, %while.end ]
  %indvars351 = trunc i64 %indvars.iv348 to i32
  %4 = trunc i64 %indvars.iv348 to i32
  %5 = add i32 %4, -1
  %call = call i32 (ptr, i64, ptr, ...) @snprintf(ptr nonnull %tmp, i64 32, ptr nonnull @pruv_f64_str.3, i32 %5, double %0)
  br label %for.body

for.cond.cleanup:                                 ; preds = %for.body
  %cmp46 = icmp ugt i64 %indvars.iv348, 1
  %conv47 = zext i1 %cmp46 to i32
  %add48 = add i32 %indvars351, %conv47
  %add50 = add i32 %add48, 2
  %idxprom52318 = zext i32 %add50 to i64
  %arrayidx53319 = getelementptr inbounds [32 x i8], ptr %tmp, i64 0, i64 %idxprom52318
  %6 = load i8, ptr %arrayidx53319, align 1
  %tobool54.not320 = icmp eq i8 %6, 0
  br i1 %tobool54.not320, label %for.cond.cleanup55, label %for.body56.preheader

for.body56.preheader:                             ; preds = %for.cond.cleanup
  %7 = add i32 %indvars.iv338, %conv47
  %8 = zext i32 %7 to i64
  br label %for.body56

for.body:                                         ; preds = %for.cond, %for.body
  %indvars.iv = phi i64 [ 0, %for.cond ], [ %indvars.iv.next, %for.body ]
  %cmp40 = icmp ne i64 %indvars.iv, 0
  %9 = zext i1 %cmp40 to i64
  %10 = add i64 %indvars.iv, %9
  %arrayidx42 = getelementptr inbounds [32 x i8], ptr %tmp, i64 0, i64 %10
  %11 = load i8, ptr %arrayidx42, align 1
  %arrayidx44 = getelementptr inbounds [17 x i8], ptr %digits, i64 0, i64 %indvars.iv
  store i8 %11, ptr %arrayidx44, align 1
  %indvars.iv.next = add i64 %indvars.iv, 1
  %exitcond.not = icmp eq i64 %indvars.iv.next, %indvars.iv348
  br i1 %exitcond.not, label %for.cond.cleanup, label %for.body

for.cond.cleanup55:                               ; preds = %for.body56, %for.cond.cleanup
  %e.0.lcssa = phi i32 [ 0, %for.cond.cleanup ], [ %sub61, %for.body56 ]
  %add65 = add i32 %add48, 1
  %idxprom66 = zext i32 %add65 to i64
  %arrayidx67 = getelementptr inbounds [32 x i8], ptr %tmp, i64 0, i64 %idxprom66
  %12 = load i8, ptr %arrayidx67, align 1
  %cmp69 = icmp eq i8 %12, 45
  %sub72 = sub i32 0, %e.0.lcssa
  %spec.select = select i1 %cmp69, i32 %sub72, i32 %e.0.lcssa
  %inc74 = add i32 %spec.select, 1
  %call76 = call double @strtod(ptr nonnull %tmp, ptr null)
  %cmp77 = fcmp oeq double %call76, %0
  br i1 %cmp77, label %if.then79, label %if.else

for.body56:                                       ; preds = %for.body56.preheader, %for.body56
  %indvars.iv340 = phi i64 [ %8, %for.body56.preheader ], [ %indvars.iv.next341, %for.body56 ]
  %13 = phi i8 [ %6, %for.body56.preheader ], [ %14, %for.body56 ]
  %e.0321 = phi i32 [ 0, %for.body56.preheader ], [ %sub61, %for.body56 ]
  %mul = mul i32 %e.0321, 10
  %conv59 = sext i8 %13 to i32
  %add60 = add i32 %mul, -48
  %sub61 = add i32 %add60, %conv59
  %indvars.iv.next341 = add i64 %indvars.iv340, 1
  %arrayidx53 = getelementptr inbounds [32 x i8], ptr %tmp, i64 0, i64 %indvars.iv.next341
  %14 = load i8, ptr %arrayidx53, align 1
  %tobool54.not = icmp eq i8 %14, 0
  br i1 %tobool54.not, label %for.cond.cleanup55, label %for.body56

if.then79:                                        ; preds = %for.cond.cleanup55
  %sub81 = sub i32 %spec.select, %indvars351
  %cmp82.not = icmp eq i32 %q.0.lcssa, %sub81
  br i1 %cmp82.not, label %lor.lhs.false, label %cleanup152

lor.lhs.false:                                    ; preds = %if.then79
  %call85 = call i32 @pruv_f64_lower_tie(double %0, ptr nonnull %digits, i32 %indvars351)
  %tobool86.not = icmp eq i32 %call85, 0
  br i1 %tobool86.not, label %cleanup152, label %land.rhs.preheader

if.else:                                          ; preds = %for.cond.cleanup55
  %cmp91 = fcmp oge double %call76, %0
  %or.cond311.not = or i1 %tobool, %cmp91
  br i1 %or.cond311.not, label %cleanup152, label %land.rhs.preheader

land.rhs.preheader:                               ; preds = %if.else, %lor.lhs.false
  br label %land.rhs

land.rhs:                                         ; preds = %land.rhs.preheader, %while.body106
  %i96.0324 = phi i32 [ %dec, %while.body106 ], [ %5, %land.rhs.preheader ]
  %idxprom101 = zext i32 %i96.0324 to i64
  %arrayidx102 = getelementptr inbounds [17 x i8], ptr %digits, i64 0, i64 %idxprom101
  %15 = load i8, ptr %arrayidx102, align 1
  %cmp104 = icmp eq i8 %15, 57
  br i1 %cmp104, label %while.body106, label %while.end109

while.body106:                                    ; preds = %land.rhs
  %dec = add i32 %i96.0324, -1
  store i8 48, ptr %arrayidx102, align 1
  %cmp99 = icmp sgt i32 %i96.0324, 0
  br i1 %cmp99, label %land.rhs, label %while.end109

while.end109:                                     ; preds = %while.body106, %land.rhs
  %i96.0.lcssa = phi i32 [ -1, %while.body106 ], [ %i96.0324, %land.rhs ]
  %cmp110 = icmp slt i32 %i96.0.lcssa, 0
  br i1 %cmp110, label %if.then112, label %if.else115

if.then112:                                       ; preds = %while.end109
  store i8 49, ptr %digits, align 16
  %inc114 = add i32 %spec.select, 2
  br label %if.end119

if.else115:                                       ; preds = %while.end109
  %idxprom116 = zext i32 %i96.0.lcssa to i64
  %arrayidx117 = getelementptr inbounds [17 x i8], ptr %digits, i64 0, i64 %idxprom116
  %16 = load i8, ptr %arrayidx117, align 1
  %inc118 = add i8 %16, 1
  store i8 %inc118, ptr %arrayidx117, align 1
  br label %if.end119

if.end119:                                        ; preds = %if.else115, %if.then112
  %e.2 = phi i32 [ %inc114, %if.then112 ], [ %inc74, %if.else115 ]
  br i1 %cmp77, label %cleanup152, label %if.end123

if.end123:                                        ; preds = %if.end119
  br i1 %cmp110, label %if.then126, label %for.body134

if.then126:                                       ; preds = %if.end123
  %sub128 = add i32 %e.2, -1
  %call129 = call i32 (ptr, i64, ptr, ...) @snprintf(ptr nonnull %tmp, i64 32, ptr nonnull @pruv_f64_str.4, i32 %sub128)
  br label %if.end145

for.body134:                                      ; preds = %if.end123, %for.body134
  %indvars.iv342 = phi i64 [ %indvars.iv.next343, %for.body134 ], [ 0, %if.end123 ]
  %arrayidx136 = getelementptr inbounds [17 x i8], ptr %digits, i64 0, i64 %indvars.iv342
  %17 = load i8, ptr %arrayidx136, align 1
  %cmp137 = icmp ne i64 %indvars.iv342, 0
  %18 = zext i1 %cmp137 to i64
  %19 = add i64 %indvars.iv342, %18
  %arrayidx141 = getelementptr inbounds [32 x i8], ptr %tmp, i64 0, i64 %19
  store i8 %17, ptr %arrayidx141, align 1
  %indvars.iv.next343 = add i64 %indvars.iv342, 1
  %exitcond347.not = icmp eq i64 %indvars.iv.next343, %indvars.iv348
  br i1 %exitcond347.not, label %if.end145, label %for.body134

if.end145:                                        ; preds = %for.body134, %if.then126
  %call147 = call double @strtod(ptr nonnull %tmp, ptr null)
  %cmp148 = fcmp oeq double %call147, %0
  br label %cleanup152

cleanup152:                                       ; preds = %if.end119, %if.end145, %if.else, %if.then79, %lor.lhs.false
  %cleanup.dest.slot.1 = phi i1 [ true, %lor.lhs.false ], [ true, %if.then79 ], [ false, %if.else ], [ true, %if.end119 ], [ %cmp148, %if.end145 ]
  %e.3 = phi i32 [ %inc74, %lor.lhs.false ], [ %inc74, %if.then79 ], [ %inc74, %if.else ], [ %e.2, %if.end119 ], [ %e.2, %if.end145 ]
  %indvars.iv.next349 = add i64 %indvars.iv348, 1
  %indvars.iv.next339 = add i32 %indvars.iv338, 1
  %indvars.iv.next357 = add i32 %indvars.iv356, 1
  br i1 %cleanup.dest.slot.1, label %for.end156, label %for.cond

for.end156:                                       ; preds = %cleanup152
  %cmp157 = icmp slt i32 %e.3, 1
  br i1 %cmp157, label %if.then159, label %if.end176

if.then159:                                       ; preds = %for.end156
  %arrayidx161 = getelementptr inbounds i8, ptr %buf, i64 %n.0
  store i8 48, ptr %arrayidx161, align 1
  %inc162 = or i64 %n.0, 2
  %arrayidx163 = getelementptr inbounds i8, ptr %arrayidx161, i64 1
  store i8 46, ptr %arrayidx163, align 1
  %cmp166326 = icmp slt i32 %e.3, 0
  br i1 %cmp166326, label %for.body169.preheader, label %if.end176

for.body169.preheader:                            ; preds = %if.then159
  %20 = trunc i64 %n.0 to i32
  %21 = or i32 %20, 2
  %22 = sub i32 %21, %e.3
  %wide.trip.count = zext i32 %22 to i64
  br label %for.body169

for.body169:                                      ; preds = %for.body169.preheader, %for.body169
  %n.1327 = phi i64 [ %inc170, %for.body169 ], [ %inc162, %for.body169.preheader ]
  %inc170 = add i64 %n.1327, 1
  %arrayidx171 = getelementptr inbounds i8, ptr %buf, i64 %n.1327
  store i8 48, ptr %arrayidx171, align 1
  %exitcond352.not = icmp eq i64 %inc170, %wide.trip.count
  br i1 %exitcond352.not, label %if.end176, label %for.body169

if.end176:                                        ; preds = %for.body169, %if.then159, %for.end156
  %n.2 = phi i64 [ %n.0, %for.end156 ], [ %inc162, %if.then159 ], [ %inc170, %for.body169 ]
  %23 = zext i32 %e.3 to i64
  %wide.trip.count358 = zext i32 %indvars.iv356 to i64
  br label %for.body182

for.cond200.preheader:                            ; preds = %if.end190
  %cmp201332 = icmp sgt i32 %e.3, %indvars351
  br i1 %cmp201332, label %for.body204, label %for.cond.cleanup203

for.body182:                                      ; preds = %if.end176, %if.end190
  %indvars.iv353 = phi i64 [ 0, %if.end176 ], [ %indvars.iv.next354, %if.end190 ]
  %n.3330 = phi i64 [ %n.2, %if.end176 ], [ %inc193, %if.end190 ]
  %tobool183.not = icmp ne i64 %indvars.iv353, 0
  %cmp185 = icmp eq i64 %indvars.iv353, %23
  %or.cond312 = select i1 %tobool183.not, i1 %cmp185, i1 false
  br i1 %or.cond312, label %if.then187, label %if.end190

if.then187:                                       ; preds = %for.body182
  %inc188 = add i64 %n.3330, 1
  %arrayidx189 = getelementptr inbounds i8, ptr %buf, i64 %n.3330
  store i8 46, ptr %arrayidx189, align 1
  br label %if.end190

if.end190:                                        ; preds = %if.then187, %for.body182
  %n.4 = phi i64 [ %inc188, %if.then187 ], [ %n.3330, %for.body182 ]
  %arrayidx192 = getelementptr inbounds [17 x i8], ptr %digits, i64 0, i64 %indvars.iv353
  %24 = load i8, ptr %arrayidx192, align 1
  %inc193 = add i64 %n.4, 1
  %arrayidx194 = getelementptr inbounds i8, ptr %buf, i64 %n.4
  store i8 %24, ptr %arrayidx194, align 1
  %indvars.iv.next354 = add i64 %indvars.iv353, 1
  %exitcond359.not = icmp eq i64 %indvars.iv.next354, %wide.trip.count358
  br i1 %exitcond359.not, label %for.cond200.preheader, label %for.body182

for.cond.cleanup203:                              ; preds = %for.body204, %for.cond200.preheader
  %n.5.lcssa = phi i64 [ %inc193, %for.cond200.preheader ], [ %inc205, %for.body204 ]
  br label %cleanup218

for.body204:                                      ; preds = %for.cond200.preheader, %for.body204
  %i199.0334 = phi i32 [ %inc208, %for.body204 ], [ %indvars351, %for.cond200.preheader ]
  %n.5333 = phi i64 [ %inc205, %for.body204 ], [ %inc193, %for.cond200.preheader ]
  %inc205 = add i64 %n.5333, 1
  %arrayidx206 = getelementptr inbounds i8, ptr %buf, i64 %n.5333
  store i8 48, ptr %arrayidx206, align 1
  %inc208 = add i32 %i199.0334, 1
  %exitcond360.not = icmp eq i32 %inc208, %e.3
  br i1 %exitcond360.not, label %for.cond.cleanup203, label %for.body204

cleanup218:                                       ; preds = %if.then12, %if.then21, %for.cond.cleanup203, %if.then
  %retval.1 = phi i64 [ 3, %if.then ], [ %inc17, %if.then12 ], [ %n.5.lcssa, %for.cond.cleanup203 ], [ %inc22, %if.then21 ]
  ret i64 %retval.1
}

declare i32 @snprintf(ptr noundef, i64 noundef, ptr noundef, ...)

define internal i32 @pruv_f64_lower_tie(double %v, ptr %digits, i32 %p) {
entry:
  %exact = alloca [1100 x i8], align 16
  %call = call i32 (ptr, i64, ptr, ...) @snprintf(ptr nonnull %exact, i64 1100, ptr nonnull @pruv_f64_str.5, double %v)
  %cmp.not49 = icmp sgt i32 %p, 0
  br i1 %cmp.not49, label %for.body.preheader, label %for.end

for.body.preheader:                               ; preds = %entry
  %wide.trip.count = zext i32 %p to i64
  br label %for.body

for.cond:                                         ; preds = %for.body
  %indvars.iv.next = add i64 %indvars.iv, 1
  %exitcond.not = icmp eq i64 %indvars.iv.next, %wide.trip.count
  br i1 %exitcond.not, label %for.end, label %for.body

for.body:                                         ; preds = %for.body.preheader, %for.cond
  %indvars.iv = phi i64 [ 0, %for.body.preheader ], [ %indvars.iv.next, %for.cond ]
  %arrayidx = getelementptr inbounds i8, ptr %digits, i64 %indvars.iv
  %0 = load i8, ptr %arrayidx, align 1
  %cmp1 = icmp ne i64 %indvars.iv, 0
  %1 = zext i1 %cmp1 to i64
  %2 = add i64 %indvars.iv, %1
  %arrayidx4 = getelementptr inbounds [1100 x i8], ptr %exact, i64 0, i64 %2
  %3 = load i8, ptr %arrayidx4, align 1
  %cmp6.not = icmp eq i8 %0, %3
  br i1 %cmp6.not, label %for.cond, label %cleanup38

for.end:                                          ; preds = %for.cond, %entry
  %add8 = add i32 %p, 1
  %idxprom9 = sext i32 %add8 to i64
  %arrayidx10 = getelementptr inbounds [1100 x i8], ptr %exact, i64 0, i64 %idxprom9
  %4 = load i8, ptr %arrayidx10, align 1
  %cmp12.not = icmp eq i8 %4, 53
  br i1 %cmp12.not, label %if.end15, label %cleanup38

if.end15:                                         ; preds = %for.end
  %add17 = add i32 %p, 2
  %5 = sext i32 %add17 to i64
  br label %for.cond18

for.cond18:                                       ; preds = %for.cond18, %if.end15
  %indvars.iv53 = phi i64 [ %indvars.iv.next54, %for.cond18 ], [ %5, %if.end15 ]
  %arrayidx20 = getelementptr inbounds [1100 x i8], ptr %exact, i64 0, i64 %indvars.iv53
  %6 = load i8, ptr %arrayidx20, align 1
  %cmp29.not = icmp eq i8 %6, 48
  %indvars.iv.next54 = add i64 %indvars.iv53, 1
  br i1 %cmp29.not, label %for.cond18, label %cleanup35

cleanup35:                                        ; preds = %for.cond18
  %cmp22.not = icmp eq i8 %6, 101
  %spec.select = zext i1 %cmp22.not to i32
  br label %cleanup38

cleanup38:                                        ; preds = %for.body, %cleanup35, %for.end
  %retval.2 = phi i32 [ 0, %for.end ], [ %spec.select, %cleanup35 ], [ 0, %for.body ]
  ret i32 %retval.2
}
