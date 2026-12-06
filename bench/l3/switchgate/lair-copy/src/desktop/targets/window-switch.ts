import { BrowserWindow, type WebContents } from 'electron';
import { t } from '../../shared/i18n/desktop';
import type { TargetSwitchOutcome, TargetWindowOpened } from '../../shared/window-bridge';
import type { ConnectionRegistry } from './connection-registry';
import type { Send } from './send';
import type { PageContext, WindowRegistry } from './window-registry';

/** 같은 창 전환이 숨겨 만든 새 화면 페이지. 바꿔 붙이거나(activate) 버린다(discard). 둘 중 하나만, 한 번만 부른다. */
export interface StagedPage {
  readonly ctx: PageContext;
  readonly contents: WebContents;
  /** 창의 활성 페이지를 이 페이지로 바꿔 붙이고 앞 페이지를 거둔 뒤 닫는다(앞 페이지의 포트·흐름·구독 정리 포함). */
  activate(): void;
  /** 준비 중 페이지를 거두고 닫는다(앞 페이지는 그대로). */
  discard(): void;
}

/** 새로 만든 작업 창: 창 틀, 첫 화면 페이지, 창 번호. */
export interface SpawnedWindow {
  readonly window: BrowserWindow;
  readonly contents: WebContents;
  readonly slot: number;
}

export interface WindowSwitchDeps {
  registry: Pick<WindowRegistry, 'byWindow' | 'entry'>;
  connections: Pick<ConnectionRegistry, 'open' | 'host'>;
  send: Pick<Send, 'toOwner'>;
  /** 그 창 틀에 새 대상 세션의 화면 페이지를 숨긴 채 만든다(preload 인자는 그 대상 것, 원격이면 저장값 복사까지 마친 뒤). */
  stage(window: BrowserWindow, targetId: string): Promise<StagedPage>;
  /** 새 작업 창을 그 대상으로 만든다(원격이면 연결은 이미 열려 있다). 만든 창을 돌려주고, 만들기 전에 창이 닫혔거나 앱이 끝나는 중이면 null. */
  spawn(targetId: string): Promise<SpawnedWindow | null>;
  /** 화면이 첫 그림을 그렸다는 신호(lair:first-paint)를 그 contents 에서 한 번 받는다. 돌려주는 함수가 구독을 푼다. */
  onFirstPaint(listener: () => void, accepts: (contents: WebContents) => boolean): () => void;
  /** 앞 페이지의 닫기 준비(창을 닫을 때와 같은 확인). 계속해도 되면 참, 사용자가 취소하면 거짓. 준비 중에는 그 창 입력이 잠긴다. */
  prepareClose(ctx: PageContext): Promise<boolean>;
  /** 닫기 준비 중 표시(그 페이지에서만 저장·가져오기를 막는다). */
  setClosing(contentsId: number, on: boolean): void;
  /**
   * 바꿔 붙이기가 확정된 직전(닫기 준비가 끝났고 사용자도 계속을 골랐다)에 앞 페이지에 바뀔 대상(targetId)을 알리고, 그 페이지가 남길 답(AI 전환 명령의 started)을 보낼 때까지 짧게 기다린다.
   * 화면은 그 대상으로 가는 자기 요청만 started 로 끝낸다. 상한 안에서 끝나고 던지지 않는다. 앞 페이지가 남는 취소는 이 알림 없이 끝난다(감사 13).
   */
  announceReplace(ctx: PageContext, targetId: string): Promise<void>;
  /** 앱 끝내기가 시작됐거나 끝났다. 전환은 새 페이지를 버리고 앞 페이지를 종료 절차에 맡긴다. */
  ending(): boolean;
  /** 지금 창 적재 상한(ms). 새 페이지의 첫 그림을 기다리는 상한도 같다. */
  loadLimitMs: number;
  log(line: string): void;
}

interface Job { cancelled: boolean; staged: StagedPage | null; stopPaint: (() => void) | null; wake: (() => void) | null; /** 앞 페이지의 닫기 준비(확인 상자 포함)를 부르는 중. */ preparing: boolean }

/**
 * 같은 창 컴퓨터 전환과 다른 컴퓨터 새 창(docs/notes/multi-host-2026-11-11.md 4.1·4.3).
 * 앞 페이지는 마지막 순간까지 살아 있고, 새 페이지는 성공했을 때만 한 번에 바꿔 붙인다.
 */
export function createWindowSwitch(deps: WindowSwitchDeps) {
  /** 창마다 진행 중인 전환 하나. 같은 창에 새 전환이 오면 앞 것을 취소하고 그 준비 페이지를 버린다. */
  const jobs = new Map<BrowserWindow, Job>();

  /** 'local' 이거나 이 컴퓨터가 등록한 호스트일 때만 대상이다. 나머지는 거절한다. */
  const known = (targetId: unknown): targetId is string => typeof targetId === 'string' && (targetId === 'local' || deps.connections.host(targetId) !== null);

  function notify(ctx: PageContext, targetId: string, phase: 'connecting' | 'loading' | 'failed', message?: string): void {
    deps.send.toOwner(ctx, 'lair:window-switch-state', { targetId, phase, ...(message ? { message } : {}) });
  }

  function cancel(job: Job): void {
    job.cancelled = true;
    job.stopPaint?.();
    job.stopPaint = null;
    job.wake?.();
    // 만들던 준비 페이지는 이 전환의 흐름이 돌아와 버린다(만드는 중이면 만든 직후에 확인한다).
  }

  /** 첫 그림 신호·시간 상한·취소 중 하나를 기다린다. 첫 그림이면 true, 시간 초과면 false, 취소면 'cancelled'. */
  function waitPaint(job: Job, staged: StagedPage, window: BrowserWindow): Promise<boolean | 'cancelled'> {
    return new Promise(resolve => {
      const contents = staged.contents;
      let finished = false;
      const done = (value: boolean | 'cancelled'): void => {
        if (finished) return;
        finished = true;
        clearTimeout(timer);
        job.stopPaint?.();
        job.stopPaint = null;
        job.wake = null;
        window.removeListener('closed', onClosed);
        if (!contents.isDestroyed()) { contents.removeListener('did-fail-load', onFail); contents.removeListener('render-process-gone', onFail); }
        resolve(value);
      };
      const onClosed = (): void => done('cancelled');
      const onFail = (): void => done(false);
      const timer = setTimeout(() => done(false), deps.loadLimitMs);
      job.stopPaint = deps.onFirstPaint(() => done(true), source => source === contents);
      job.wake = () => done('cancelled');
      contents.on('did-fail-load', onFail);
      contents.on('render-process-gone', onFail);
      window.once('closed', onClosed);
      if (job.cancelled) done('cancelled');
    });
  }

  /** 전환 한 번을 끝까지 돈다. 바꿔 붙였으면 switched, 앞 페이지가 남은 채 그만뒀으면 그 까닭(cancelled·superseded)이다. 실패는 던진다. */
  async function run(window: BrowserWindow, current: PageContext, targetId: string, job: Job): Promise<TargetSwitchOutcome> {
    /** 앞 페이지가 아직 이 창의 활성 페이지이고 전환이 취소·종료되지 않았을 때만 계속한다. */
    const alive = (): boolean => !job.cancelled && !window.isDestroyed() && !deps.ending() && deps.registry.byWindow(window)?.ctx.pageId === current.pageId;
    // 2. 연결이 없으면 연다(이미 있으면 바로). 그동안 앞 페이지는 그대로 쓸 수 있고 화면에는 '연결 중'만 보인다.
    if (targetId !== 'local') {
      notify(current, targetId, 'connecting');
      try { await deps.connections.open(targetId); }
      catch (error) {
        if (alive()) notify(current, targetId, 'failed', error instanceof Error ? error.message : String(error));
        throw error;
      }
      if (!alive()) return 'superseded';
    }
    // 3. 새 대상 세션으로 새 페이지를 숨긴 채 만들고 첫 그림을 기다린다. 실패·시간 초과면 준비 페이지를 버리고 끝낸다.
    notify(current, targetId, 'loading');
    let staged: StagedPage;
    try { staged = await deps.stage(window, targetId); }
    catch (error) { if (alive()) notify(current, targetId, 'failed', t('desktop.switch.loadFailed')); throw error; }
    job.staged = staged;
    const discard = (): void => { if (job.staged === staged) { job.staged = null; staged.discard(); } };
    if (!alive()) { discard(); return 'superseded'; }
    const painted = await waitPaint(job, staged, window);
    if (painted === 'cancelled' || !alive()) { discard(); return 'superseded'; }
    if (!painted) {
      discard();
      notify(current, targetId, 'failed', t('desktop.switch.loadTimeout'));
      throw new Error(t('desktop.switch.loadTimeout'));
    }
    // 4. 앞 페이지의 입력을 잠그고 닫기 준비를 부른다. 막힘이 있으면 묻고, 취소하면 잠금을 풀고 준비 페이지를 버린다.
    // 닫기 준비가 잠근 창 입력은 바꿔 붙인 뒤(또는 버린 뒤)에 푼다.
    const unlock = (): void => { if (!window.isDestroyed()) window.setEnabled(true); };
    deps.setClosing(current.contentsId, true);
    job.preparing = true;
    let ready = false;
    try { ready = await deps.prepareClose(current); }
    catch (error) { unlock(); discard(); throw error; }
    finally { job.preparing = false; deps.setClosing(current.contentsId, false); }
    // 6. 준비를 기다리는 사이 앱 끝내기가 시작됐거나 다른 전환이 이 전환을 밀어냈으면 새 페이지를 버린다.
    if (!ready || !alive()) {
      discard();
      unlock();
      if (!ready && alive()) notify(current, targetId, 'failed', t('desktop.switch.cancelled'));
      return ready ? 'superseded' : 'cancelled';
    }
    // 5. 교체가 확정됐다. 앞 페이지에 알려 그 답을 먼저 내보내게 한다(그동안 새 전환 요청은 받지 않는다). 기다리는 사이 앱 끝내기·창 닫힘이 오면 버린다.
    job.preparing = true;
    try { await deps.announceReplace(current, targetId); }
    finally { job.preparing = false; }
    if (!alive()) { discard(); unlock(); return 'superseded'; }
    // 활성 페이지를 새 페이지로 바꿔 붙이고, 앞 페이지를 거둔다.
    job.staged = null;
    staged.activate();
    unlock();
    return 'switched';
  }

  /**
   * 이 페이지(또는 창)를 다른 컴퓨터로 바꾸고, 앞 페이지가 남은 채 끝났으면 그 까닭을 돌려준다(화면이 AI 명령에 실패를 답하는 데 쓴다).
   * 같은 창에 이미 진행 중인 전환이 있으면 그것을 밀어낸다. 이미 그 대상이면 아무것도 하지 않는다. 실패는 던진다.
   */
  async function switchTargetOutcome(from: PageContext | BrowserWindow, targetId: string): Promise<TargetSwitchOutcome> {
    if (!known(targetId)) throw Object.assign(new Error(t('desktop.switch.unknownTarget')), { code: 'computer-unknown' });
    const window = from instanceof BrowserWindow ? from : deps.registry.entry(from)?.window;
    const front = window && !window.isDestroyed() ? deps.registry.byWindow(window) : null;
    if (!window || !front) throw new Error(t('desktop.switch.noWindow'));
    // 이 요청을 보낸 페이지가 이미 앞 페이지가 아니면(전환이 끝난 뒤 늦게 온 요청) 보낸 쪽이 사라진 것이라 버린다.
    if (!(from instanceof BrowserWindow) && front.ctx.pageId !== from.pageId) return 'ignored';
    const older = jobs.get(window);
    // 앞 전환이 닫기 확인을 묻고 있으면 사용자가 그 상자에 답하는 중이다. 새 요청은 받지 않는다.
    if (older?.preparing) return 'ignored';
    if (older) cancel(older);
    if (front.ctx.targetId === targetId) {
      // 진행 중이던 다른 컴퓨터로의 전환을 취소하고 지금 컴퓨터에 머문다.
      if (older) notify(front.ctx, targetId, 'failed', t('desktop.switch.cancelled'));
      return 'same';
    }
    const job: Job = { cancelled: false, staged: null, stopPaint: null, wake: null, preparing: false };
    jobs.set(window, job);
    try { return await run(window, front.ctx, targetId, job); }
    catch (error) {
      // 밀려난 전환은 조용히 끝낸다(새 전환의 상태가 이어서 온다). 그 밖의 실패는 호출한 화면이 받는다.
      if (!job.cancelled) throw error;
      deps.log(`창 전환이 밀려난 뒤 오류 · ${error instanceof Error ? error.message : String(error)}`);
      return 'superseded';
    }
    finally {
      if (jobs.get(window) === job) jobs.delete(window);
      // 취소·실패로 남은 준비 페이지가 있으면 버린다(앱 끝내기·창 닫힘 포함).
      if (job.staged) { const left = job.staged; job.staged = null; left.discard(); }
    }
  }

  /** 이 페이지(또는 창)를 다른 컴퓨터로 바꾼다(메뉴·원격 연결·손님 모드가 부르는 쪽, 끝난 까닭은 버린다). 실패는 던진다. */
  async function switchTarget(from: PageContext | BrowserWindow, targetId: string): Promise<void> {
    await switchTargetOutcome(from, targetId);
  }

  /** 다른 컴퓨터의 새 작업 창을 연다. 원격이면 연결을 먼저 연다(실패하면 창을 만들지 않고 던진다). 만든 창을 돌려주고, 앱이 끝나는 중이라 만들지 않았으면 null. */
  async function spawnTargetWindow(targetId: string): Promise<SpawnedWindow | null> {
    if (!known(targetId)) throw new Error(t('desktop.switch.unknownTarget'));
    if (deps.ending()) return null;
    if (targetId !== 'local') await deps.connections.open(targetId);
    if (deps.ending()) return null;
    return deps.spawn(targetId);
  }

  /** 다른 컴퓨터의 새 작업 창을 연다(메뉴·알림·원격 연결이 부르는 쪽). 원격이면 연결을 먼저 연다(실패하면 창을 만들지 않고 던진다). */
  async function openTargetWindow(targetId: string): Promise<void> {
    await spawnTargetWindow(targetId);
  }

  /**
   * 새 작업 창 하나의 첫 그림을 기다린다: 첫 그림·창 닫힘·적재 실패(주 틀)·화면 프로세스 사라짐·시간 상한 중 먼저 온 것 하나로 끝내고,
   * 끝나는 모든 길에서 구독과 타이머를 푼다. 시간 초과여도 창은 그대로 둔다(창 보이기는 armReveal 이 따로 한다).
   */
  function waitWindowPaint(spawned: SpawnedWindow, waitMs: number): Promise<'painted' | 'closed' | 'load-failed' | 'timeout'> {
    const { window, contents } = spawned;
    if (window.isDestroyed() || contents.isDestroyed()) return Promise.resolve('closed');
    return new Promise(resolve => {
      let finished = false;
      const onClosed = (): void => finish('closed');
      const onFail = (_event: unknown, _code: unknown, _description: unknown, _url: unknown, isMainFrame: unknown): void => { if (isMainFrame !== false) finish('load-failed'); };
      const onGone = (): void => finish('load-failed');
      const timer = setTimeout(() => finish('timeout'), Math.max(0, Math.min(waitMs, deps.loadLimitMs)));
      const stopPaint = deps.onFirstPaint(() => finish('painted'), source => source === contents);
      function finish(value: 'painted' | 'closed' | 'load-failed' | 'timeout'): void {
        if (finished) return;
        finished = true;
        clearTimeout(timer);
        stopPaint();
        if (!window.isDestroyed()) window.removeListener('closed', onClosed);
        if (!contents.isDestroyed()) { contents.removeListener('did-fail-load', onFail); contents.removeListener('render-process-gone', onGone); contents.removeListener('destroyed', onClosed); }
        resolve(value);
      }
      window.once('closed', onClosed);
      contents.once('destroyed', onClosed);
      contents.on('did-fail-load', onFail);
      contents.on('render-process-gone', onGone);
    });
  }

  /**
   * AI 새 창 열기: 그 대상의 새 작업 창을 만들고 창 번호를 돌려준다. waitMs 가 있으면 그 창의 첫 그림을 한 번 기다려 결과(painted·closed·load-failed·timeout)를 싣는다.
   * 앱이 끝나는 중이면 unavailable. 대상 검사·연결 실패는 openTargetWindow 와 같이 던진다.
   */
  async function openTargetWindowReported(targetId: string, waitMs?: number): Promise<TargetWindowOpened> {
    const spawned = await spawnTargetWindow(targetId);
    if (!spawned) return { state: 'unavailable' };
    if (waitMs === undefined || waitMs <= 0) return { state: 'opened', windowSlot: spawned.slot };
    return { state: await waitWindowPaint(spawned, waitMs), windowSlot: spawned.slot };
  }

  /**
   * 앱 메뉴 '다른 컴퓨터 창 열기'. 메뉴를 누른 순간의 앞 페이지(from)를 고정해 두고, 실패(연결 준비·창 생성 거절)는 로그와 함께 그 페이지에
   * 전환 실패 소식(lair:window-switch-state failed)으로 알린다. 화면이 같은 알림 글을 띄운다. 앞 페이지가 없었거나 이미 사라졌으면 로그만 남는다.
   */
  async function openTargetWindowFrom(from: PageContext | null, targetId: string): Promise<void> {
    try { await openTargetWindow(targetId); }
    catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      deps.log(`다른 컴퓨터 창 열기 오류 · ${message}`);
      if (from) notify(from, targetId, 'failed', message);
    }
  }

  return { switchTarget, switchTargetOutcome, openTargetWindow, openTargetWindowReported, openTargetWindowFrom };
}

export type WindowSwitch = ReturnType<typeof createWindowSwitch>;
