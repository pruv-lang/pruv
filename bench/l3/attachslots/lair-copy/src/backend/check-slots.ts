// 기동 때 엔진·추가 계정 확인의 동시 실행 수 제한(docs/notes/engine-models-2026-10-28.md D6·논쟁 필수4).
// 확인은 먼저 진행 중 맵에 등록된 뒤 여기서 자리를 기다린다. 사용자가 누른 확인이 합류하면 promote 로 줄을 건너뛴다.

/** 기동 확인 동시 상한. 초기값이고 측정 근거는 없다(설계 논쟁 필수4). */
export const BOOT_CHECK_LIMIT = 3;

export interface CheckSlots {
  /** 자리를 얻으면 task 를 돌리고 끝나면 자리를 돌려준다. 기다리는 중 signal 이 끊기면 AbortError 로 끝난다. */
  run<T>(key: string, signal: AbortSignal, task: () => Promise<T>): Promise<T>;
  /** 그 key 가 줄에 있으면 자리 없이 바로 시작시킨다(사용자 확인 합류). */
  promote(key: string): void;
  /** 앱 종료: 기다리는 것을 모두 AbortError 로 끝낸다. 이후 run 은 바로 거절한다. */
  clear(): void;
}

export function createCheckSlots(limit = BOOT_CHECK_LIMIT): CheckSlots {
  let used = 0;
  let closed = false;
  const queue: Array<{ key: string; start: (counted: boolean) => void; stop: () => void }> = [];
  const abortError = () => Object.assign(new Error(/* i18n-keep: 내부 AbortError, 확인 쪽이 받아 다국어 문구로 바꾼다 */ '상태 확인을 멈췄어.'), { name: 'AbortError' });
  const next = () => {
    const waiter = queue.shift();
    if (waiter) waiter.start(true); else used -= 1;
  };
  return {
    async run(key, signal, task) {
      if (closed || signal.aborted) throw abortError();
      let counted = true;
      if (used >= limit) {
        counted = await new Promise<boolean>((resolve, reject) => {
          const onAbort = () => { remove(); reject(abortError()); };
          const remove = () => { const at = queue.indexOf(entry); if (at >= 0) queue.splice(at, 1); signal.removeEventListener('abort', onAbort); };
          const entry = { key, start: (taken: boolean) => { remove(); resolve(taken); }, stop: onAbort };
          signal.addEventListener('abort', onAbort, { once: true });
          queue.push(entry);
        });
      } else used += 1;
      // 줄에서 넘겨받은 자리는 이미 센 것이다. promote 로 시작한 것은 자리를 차지하지 않는다.
      try { return await task(); } finally { if (counted) next(); }
    },
    promote(key) {
      for (const waiter of queue.filter(item => item.key === key)) waiter.start(false);
    },
    clear() {
      closed = true;
      for (const waiter of [...queue]) waiter.stop();
    },
  };
}
