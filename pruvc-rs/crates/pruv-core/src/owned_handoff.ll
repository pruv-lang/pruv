
; A nested call can stop inside the runtime, bypassing its caller's cleanup.
; Track the ABI blocks until the entry returns, including changes of address
; on growth. Records live on the wrapper stack and own no additional storage.
%pruv.handoff = type { ptr, ptr, i64, i64 }
@pruv_handoffs = internal thread_local global ptr null
; A `par` branch runs on its own thread. It holds the records of the thread that started it here, so a branch
; that moves or frees a handed-off block keeps that record current. Only the owner's list is ever cleaned up.
@pruv_handoffs_outer = internal thread_local global ptr null
@pruv_handoff_registered = internal thread_local global i1 false
declare i32 @atexit(ptr)

define internal void @pruv_handoff_begin(ptr %record, ptr %descriptor, i64 %size) {
entry:
  %registered = load i1, ptr @pruv_handoff_registered
  br i1 %registered, label %link, label %register
register:
  %rc = call i32 @atexit(ptr @pruv_handoff_cleanup)
  %ok = icmp eq i32 %rc, 0
  br i1 %ok, label %registered.ok, label %failed
failed:
  call void @pruv_panic_arith(ptr @pruv_alloc_failed_msg)
  unreachable
registered.ok:
  store i1 true, ptr @pruv_handoff_registered
  br label %link
link:
  %prev = load ptr, ptr @pruv_handoffs
  %d = load { ptr, i64, i64 }, ptr %descriptor
  %data = extractvalue { ptr, i64, i64 } %d, 0
  %cap = extractvalue { ptr, i64, i64 } %d, 2
  %bytes = mul i64 %cap, %size
  %a = insertvalue %pruv.handoff poison, ptr %prev, 0
  %b = insertvalue %pruv.handoff %a, ptr %data, 1
  %c = insertvalue %pruv.handoff %b, i64 %bytes, 2
  %r = insertvalue %pruv.handoff %c, i64 %size, 3
  store %pruv.handoff %r, ptr %record
  store ptr %record, ptr @pruv_handoffs
  ret void
}

define internal ptr @pruv_handoff_head() {
entry:
  %own = load ptr, ptr @pruv_handoffs
  %outer = load ptr, ptr @pruv_handoffs_outer
  %none = icmp eq ptr %own, null
  %head = select i1 %none, ptr %outer, ptr %own
  ret ptr %head
}

; Call before anything that may free `old`: finds its record and clears the address, so the record cannot be
; matched again once the allocator gives that address to another branch. `put` stores the new block.
define internal ptr @pruv_handoff_take(ptr %old) {
entry:
  %fresh = icmp eq ptr %old, null
  br i1 %fresh, label %none, label %start
start:
  %first = call ptr @pruv_handoff_head()
  br label %loop
loop:
  %r = phi ptr [ %first, %start ], [ %prev, %next ]
  %end = icmp eq ptr %r, null
  br i1 %end, label %none, label %check
check:
  %slot = getelementptr %pruv.handoff, ptr %r, i32 0, i32 1
  %data = load atomic ptr, ptr %slot monotonic, align 8
  %same = icmp eq ptr %old, %data
  br i1 %same, label %found, label %next
next:
  %prev = load ptr, ptr %r
  br label %loop
found:
  store atomic ptr null, ptr %slot monotonic, align 8
  ret ptr %r
none:
  ret ptr null
}

define internal void @pruv_handoff_put(ptr %r, ptr %new, i64 %bytes) {
entry:
  %none = icmp eq ptr %r, null
  br i1 %none, label %done, label %set
set:
  %slot = getelementptr %pruv.handoff, ptr %r, i32 0, i32 1
  store atomic ptr %new, ptr %slot monotonic, align 8
  %n = getelementptr %pruv.handoff, ptr %r, i32 0, i32 2
  store i64 %bytes, ptr %n
  br label %done
done:
  ret void
}

define internal void @pruv_handoff_update(ptr %old, ptr %new, i64 %bytes) {
entry:
  %r = call ptr @pruv_handoff_take(ptr %old)
  call void @pruv_handoff_put(ptr %r, ptr %new, i64 %bytes)
  ret void
}

define internal void @pruv_handoff_cleanup() {
entry:
  %first = load ptr, ptr @pruv_handoffs
  store ptr null, ptr @pruv_handoffs
  br label %loop
loop:
  %p = phi ptr [ %first, %entry ], [ %prev, %free ]
  %end = icmp eq ptr %p, null
  br i1 %end, label %done, label %free
free:
  %r = load %pruv.handoff, ptr %p
  %prev = extractvalue %pruv.handoff %r, 0
  %data = extractvalue %pruv.handoff %r, 1
  %bytes = extractvalue %pruv.handoff %r, 2
  %align = extractvalue %pruv.handoff %r, 3
  call void @pruv_node_free_v1(ptr %data, i64 %bytes, i64 %align)
  br label %loop
done:
  ret void
}
