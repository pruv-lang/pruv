// @source src/backend/automation/runner.ts 15
const STALL_MIN_MS = 10_000;

// @source src/backend/automation/runner.ts 68
const effectResult = (result: AutoRunResult): EffectRow['result'] => result === 'timeout' ? 'unknown' : result === 'fail' ? 'failed' : 'done';

// @source src/backend/automation/runner.ts 70-71
const periodOf = (task: TaskState): number => (task.spec.seconds ?? Infinity) * 1000;
const sameSpec = (a: LocalTask, b: LocalTask): boolean => a.kind === b.kind && a.script?.url === b.script?.url && a.script?.profile === b.script?.profile && Boolean(a.script?.on) === Boolean(b.script?.on) && a.command === b.command && a.timeoutSeconds === b.timeoutSeconds && a.cwd === b.cwd && a.seconds === b.seconds;

// @source src/backend/automation/runner.ts 73
const gridAfter = (next: number, period: number, now: number): number => next > now ? next : next + (Math.floor((now - next) / period) + 1) * period;

// @source src/backend/automation/runner.ts 110-126
  function rearm(): void {
    if (closed || suspendedAt !== undefined) return;
    const now = Date.now();
    let target = Math.min(flushAt ?? Infinity, notifyAt ?? Infinity);
    for (const task of timed) {
      // 시계가 뒤로 가면 예정이 한 주기보다 멀어진다. 한 주기 안으로 당긴다.
      if (task.next - now > periodOf(task)) task.next = now + periodOf(task);
      target = Math.min(target, task.next);
    }
    if (target === armedFor) return;
    clearTimer();
    if (target === Infinity) return;
    armedFor = target;
    timer = setTimeout(onTimer, Math.max(0, target - now));
    timer.unref();
  }


// @source src/backend/automation/runner.ts 127-147
  function onTimer(): void {
    timer = undefined;
    armedFor = undefined;
    if (closed || suspendedAt !== undefined) return;
    const now = Date.now();
    for (const task of timed) {
      if (task.next > now) continue;
      guard(() => {
        const period = periodOf(task);
        const stalled = now - task.next > Math.max(2 * period, STALL_MIN_MS);
        task.next = gridAfter(task.next, period, now);
        if (stalled) { task.stallAt = now; addGap(task, task.seenAt, now, 'stall'); }
        task.seenAt = now;
        request(task, stalled ? 'resume' : 'time');
      });
    }
    if (flushAt !== undefined && now >= flushAt) flushAll();
    if (notifyAt !== undefined && now >= notifyAt) notify();
    arm();
  }


// @source src/backend/automation/runner.ts 192
    deps.tables.addGap({ id: randomUUID(), scheduleId: task.spec.id, fromAt: iso(from), toAt: iso(to), missed: Math.max(0, Math.floor((to - from) / periodOf(task))), cause, recordedAt: iso(Date.now()) });

// @source src/backend/automation/runner.ts 326-345
  function wake(): void {
    const since = suspendedAt;
    suspendedAt = undefined;
    const now = Date.now();
    for (const task of timed) {
      guard(() => {
        const period = periodOf(task);
        const covered = task.stallAt !== undefined && task.stallAt >= (since ?? now - 60_000);
        // 잠들기를 못 받았으면 지연 감지와 같은 기준을 넘을 때만 공백으로 본다(되풀이된 깨기 메시지 포함).
        const missed = since !== undefined || now - task.seenAt > Math.max(2 * period, STALL_MIN_MS);
        task.next = gridAfter(task.next, period, now);
        if (!covered && missed) {
          addGap(task, task.seenAt, now, 'sleep');
          request(task, 'resume');
        }
        task.seenAt = now;
      });
    }
    arm();
  }
