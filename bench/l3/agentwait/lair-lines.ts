// @source src/desktop/browser/agent-wait.ts 4-94

/**
 * browser_wait 처리(preview-browser.ts waitTab 에서 옮김, docs/notes/browser-agent-batch-b786-2026-11-10.md 묶음 1).
 * 글 조건과 요소 조건(selector·ref)을 같은 주기(200ms)로 본다. 시간 상한은 waitSeconds(1~15초)이고 대기는 ctx.sleep 만 써서 새 타이머를 두지 않는다.
 * 틀 안 ref 의 출처·문서 관문(frameRefGate)은 perform 이 이 함수 앞에서 거친다. 필요한 함수만 받는다(탭 관리자·설정은 받지 않는다).
 */

const WAIT_TEXT_LIMIT = 200 * 1024;
const WAIT_POLL_MS = 200;

/** 요소 보임 판정: 문서에 붙어 있고, 크기가 있고, visibility hidden·display none 이 아니다(그 요소 문서의 창에서 계산한 스타일). */
const VISIBLE_SCRIPT = `function () {
  if (!this.isConnected || typeof this.getBoundingClientRect !== 'function') return { shown: false };
  const view = (this.ownerDocument && this.ownerDocument.defaultView) || window;
  const style = view.getComputedStyle(this);
  const r = this.getBoundingClientRect();
  return { shown: r.width > 0 && r.height > 0 && style.visibility !== 'hidden' && style.display !== 'none' };
}`;

/** 선택자에 맞는 요소 중 하나라도 보이면 true. 선택자 문법 오류면 'bad'. */
const selectorScript = (selector: string): string => `(() => {
  let list;
  try { list = document.querySelectorAll(${JSON.stringify(selector.slice(0, 200))}); } catch (error) { return 'bad'; }
  const shown = ${VISIBLE_SCRIPT};
  for (const el of list) if (shown.call(el).shown) return true;
  return false;
})()`;

export interface WaitContext { language: BrowserCall['language']; sleep(ms: number): Promise<void> }
type WaitAction = Extract<BrowserAction, { op: 'wait' }>;

export interface AgentWaitDeps<T, C extends WaitContext, R> {
  waitSeconds(action: BrowserAction): number;
  evalIso(tab: T, ctx: C, expression: string): Promise<unknown>;
  /** ref 표에 있고 지금 읽기·문서의 것일 때만(아니면 null = 오래됨) */
  refEntry(tab: T, ref: string): R | null;
  /** ref 요소에 함수를 돌린다. 요소를 풀 수 없으면 null. */
  callOnRef(tab: T, ctx: C, target: R, fn: string): Promise<Record<string, any> | null>; // eslint-disable-line @typescript-eslint/no-explicit-any
  /** 중단처럼 그대로 던져야 하는 오류인가 */
  isAbort(error: unknown): boolean;
  pageResult(call: BrowserCall, tab: T, ctx: C, outcome: BrowserOutcome, body: string): BrowserResult;
}

export function createAgentWait<T, C extends WaitContext, R>(deps: AgentWaitDeps<T, C, R>) {
  const { waitSeconds, evalIso, refEntry, callOnRef, isAbort, pageResult } = deps;

  /** 이번 확인에서 조건이 맞는지. 판단할 수 없으면(일시 오류) null, 바로 끝낼 결과가 있으면 그 결과. */
  async function check(call: BrowserCall, tab: T, ctx: C, action: WaitAction): Promise<boolean | null | BrowserResult> {
    try {
      if (action.text) return (await evalIso(tab, ctx, `(document.body ? document.body.innerText : '').slice(0, ${WAIT_TEXT_LIMIT})`) as string).includes(action.text);
      if (action.selector) {
        const value = await evalIso(tab, ctx, selectorScript(action.selector));
        if (value === 'bad') return pageResult(call, tab, ctx, 'refused', engineText(RT.selectorUnreadable, ctx.language));
        return typeof value === 'boolean' ? value : null;
      }
      // 오래된 ref 는 사라짐이 아니라 기존 stale 결과로 끝낸다.
      const entry = refEntry(tab, action.ref ?? '');
      if (!entry) return pageResult(call, tab, ctx, 'stale', engineText(RT.staleRef, ctx.language));
      // ref 가 아직 지금 읽기의 것인데 노드를 풀 수 없으면 문서에서 떨어져 나간 것이라 안 보임으로 본다.
      const got = await callOnRef(tab, ctx, entry, VISIBLE_SCRIPT);
      return got?.shown === true;
    } catch (error) {
      if (isAbort(error)) throw error;
      return null;
    }
  }

  async function waitTab(call: BrowserCall, tab: T, ctx: C, action: WaitAction): Promise<BrowserResult> {
    const seconds = waitSeconds(action);
    const deadline = Date.now() + seconds * 1000;
    if (!action.text && !action.selector && !action.ref) {
      await ctx.sleep(seconds * 1000);
      return pageResult(call, tab, ctx, 'done', engineText(RT.waited, ctx.language)(seconds));
    }
    const element = !action.text;
    for (;;) {
      const found = await check(call, tab, ctx, action);
      if (found !== null && typeof found === 'object') return found;
      if (found !== null && found === !action.gone) {
        const body: EngineTextEntry<string> = element ? (action.gone ? RT.waitHidden : RT.waitShown) : (action.gone ? RT.waitGone : RT.waitAppeared);
        return pageResult(call, tab, ctx, 'done', engineText(body, ctx.language));
      }
      if (Date.now() >= deadline) {
        return pageResult(call, tab, ctx, 'timeout', element ? engineText(RT.waitElementTimeout, ctx.language)(seconds, action.gone === true) : engineText(RT.waitTimeout, ctx.language)(seconds, action.gone === true));
      }
      await ctx.sleep(Math.min(WAIT_POLL_MS, Math.max(0, deadline - Date.now())));
    }
  }

  return { waitTab };
}
