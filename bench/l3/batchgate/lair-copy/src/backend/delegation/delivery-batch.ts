import { randomUUID } from 'node:crypto';
import type { Delegation, Session, Turn } from '../../shared/contracts';
import type { DeliveryAttempt } from '../../shared/delegation-types';
import { wire, type WireText } from '../../shared/i18n/wire';
import { logLine } from '../app-log';
import { delegationBudgetRef, sameBudgetRef } from '../budget-ref';
import { clearUnconfirmedCorrection, holdRestored } from '../delegation-restore';
import { childResultOf, composeDelivery, queueDelivery, undelivered, type DeliveryDeps } from '../delivery-queue';
import { RUNNING, message } from '../requests/common';
import { attemptExtra, deliveryPending, markDelivered, recordDeliveryAttempt } from '../run-record';
import { queueHoldAfter } from '../run-end';
import { releaseClaim, restoreSteer, type SteerChain } from '../steer-steps';

/** 엔진 어댑터의 추가 지시 한도와 같은 값. 어댑터는 넘으면 거절로 통로를 닫으므로 보내기 전에 미리 센다(claude-cli.ts MAX_SENT_MESSAGES, codex-app-server.ts MAX_LINE / 2). */
export const CLAUDE_SENT_LIMIT = 32;
const CODEX_STEER_BYTES = 2 * 1024 * 1024;

/** 위임 결과 묶음을 추가 지시로 보낼 때 서비스에서 빌리는 것만 모은 좁은 입구. Active 는 서비스가 도는 요청 하나를 가리키는 값이다. */
export interface SteerBatchDeps<Active extends { controller: AbortController; canReadMore?: boolean }> {
  session: (id: string) => Session | undefined;
  closing: () => boolean;
  /** 기록 저장이 막혀 있으면 그 글(비어 있으면 막히지 않음). */
  storageError: () => string;
  preparing: (id: string) => boolean;
  steerTarget: (session: Session) => { active: Active; turn: Turn } | undefined;
  delivery: DeliveryDeps;
  save: (session: Session) => void;
  reportError: (message: string) => void;
  changed: () => void;
  deliverSteer: (session: Session, turn: Turn, id: string, text: string, active: Active, delivery?: string[]) => void;
  /** 도는 요청의 예산이 멈춤이거나 그 차례가 1묶음에 닿았으면(turn-segment.ts) 참. 추가 지시로 보내지 않고 대기에 둔다(멈춤 판정 한 곳, docs/notes/request-budget-2026-10-24.md D4). 사용자 글의 추가 지시는 이 판정을 받지 않는다. */
  budgetHalted?: (turn: Turn) => boolean;
}

/**
 * 대기의 위임 결과를 도는 요청의 추가 지시로 한 묶음 보낸다(docs/notes/delegation-steer-2026-10-02.md 1번). 도는 요청이 추가 지시를 못 받거나
 * 한도를 넘으면 대기에 둔다. 보내는 중인 묶음이 있어도 지금 대기에 있는 결과를 바로 묶어 쓰기 사슬 끝에 건다(deliverSteer). 대기에서 빼고 추가 지시 기록으로 옮긴 저장이 성공한 뒤에만 엔진에 쓴다.
 */
export function steerDeliveries<Active extends { controller: AbortController; canReadMore?: boolean }>(deps: SteerBatchDeps<Active>, live: Session): void {
  const session = deps.session(live.id);
  if (!session || deps.closing() || deps.storageError() || deps.preparing(session.id)) return;
  const target = deps.steerTarget(session);
  if (!target || target.active.controller.signal.aborted) return;
  const { active, turn } = target;
  if (deps.budgetHalted?.(turn)) return;
  // 하위 결과가 든 항목은 추가 지시로 넣지 않고 다음 요청으로만 보낸다(docs/notes/sub-sessions-2026-10-19.md 5절 5번).
  // 결과의 예산이 도는 요청의 예산과 다르면(끝났거나 교체된 옛 예산의 늦은 결과) 이 요청에 끼우지 않고 대기에 둔다(D6).
  const sameBudget = (ids: string[]): boolean => ids.every(id => {
    const found = session.delegations?.find(entry => entry.id === id);
    return !found || sameBudgetRef(delegationBudgetRef(session, found), turn.budget);
  });
  const items = (session.queue ?? []).filter(item => item.state === 'pending' && item.delivery && !item.text && !item.attachments?.length && !item.delivery.some(id => childResultOf(session, id)) && sameBudget(item.delivery));
  if (!items.length) return;
  // Claude 는 원 요청 포함 32개까지만 받는다(claude-cli.ts MAX_SENT_MESSAGES). 어댑터의 거절로 통로를 닫지 않게 먼저 센다.
  const engine = turn.execution?.engine ?? 'codex';
  if (engine === 'claude' && (turn.steers?.length ?? 0) + 1 >= CLAUDE_SENT_LIMIT) return;
  // 긴 결과를 자를지는 이 요청이 시작할 때 실제로 받은 도구로 정한다(실행 객체에 고정한 값, 도구가 없으면 전문).
  const cutLong = active.canReadMore === true;
  const composed = composeDelivery(deps.delivery, session, items.flatMap(item => item.delivery!), { cutLong });
  if (!composed.included.length) return;
  const text = composed.steerText;
  if (engine === 'codex' && Buffer.byteLength(text) > CODEX_STEER_BYTES) return;
  const included = new Set(composed.included);
  const id = randomUUID();
  const now = new Date().toISOString();
  const itemIds = new Set(items.map(item => item.id));
  // 대화 전체를 복제하지 않는다. 바뀌는 대기열과 대상 요청의 추가 지시 목록만 새 배열로 만들고 나머지는 붙잡은 객체를 그대로 가리킨다(저장 함수는 넘긴 객체를 고치지 않는다).
  const queue = (session.queue ?? []).flatMap(item => {
    if (!itemIds.has(item.id)) return [item];
    const rest = item.delivery!.filter(delegationId => !included.has(delegationId) && undelivered(session, delegationId));
    return rest.length ? [{ ...item, delivery: rest }] : [];
  });
  const steers: NonNullable<Turn['steers']> = [...(turn.steers ?? []), { id, text: '', createdAt: now, status: 'sending', delivery: composed.included, deliveryCut: cutLong }];
  const next: Session = { ...session, turns: session.turns.map(entry => entry.id === turn.id ? { ...entry, steers } : entry), updatedAt: now };
  if (queue.length) next.queue = queue; else delete next.queue;
  try { deps.save(next); }
  catch (error) { deps.reportError(`위임 결과를 이 요청에 넣는 기록을 저장하지 못해 보내지 않았어. ${message(error)}`); return; }
  // 실행이 붙잡은 객체에 같은 변경을 반영한다(완료 저장이 이 변경을 덮어쓰지 않게). 저장에 쓴 새 배열을 그대로 넣는다.
  if (queue.length) session.queue = queue; else delete session.queue;
  session.updatedAt = now;
  turn.steers = steers;
  deps.changed();
  void deps.deliverSteer(session, turn, id, text, active, composed.included);
}

/**
 * 추가 지시로 보낸 위임 결과의 전달 시도를 이 대화 객체들의 위임 기록에 적는다(G6·G7). at 은 엔진에 쓰기 시작한 시각.
 * 저장용 복제와 붙잡은 객체처럼 같은 대화의 객체가 여럿이면 모두 넘겨 같은 줄이 각각 한 번 적히게 한다.
 * 정정('correction')·적용 결과('apply') 구분은 받았을 때(accepted)와 같게 state 와 상관없이 넣는다.
 */
export function recordSteerAttempts(sessions: readonly Session[], ids: readonly string[], turnId: string, at: string, state: DeliveryAttempt['state'], applyOnly?: ReadonlySet<string>): void {
  for (const session of sessions) for (const item of session.delegations ?? []) {
    if (!ids.includes(item.id)) continue;
    const extra = attemptExtra(item, applyOnly);
    recordDeliveryAttempt(item, { via: 'steer', turnId, at, state, ...(extra ? { extra } : {}) });
  }
}

/** 위임 결과 추가 지시를 엔진이 받았다는 사건을 처리할 때 서비스에서 빌리는 것만 모은 좁은 입구. */
export interface SteeredDeps {
  /** 정정 전달을 대기열에 넣는다(서비스 enqueueCorrection). 덧붙일 수 있는 상태(pending)로 넣었으면 참. */
  enqueueCorrection: (session: Session, item: Delegation) => boolean;
  /** 적용 결과만 다시 전달하는 위임 번호. */
  applyOnly: ReadonlySet<string>;
  /** 그 추가 지시를 엔진에 쓰기 시작한 시각(메모리 사슬). 모르면 undefined. */
  startedAt: (sessionId: string, steerId: string) => string | undefined;
}

/**
 * 엔진이 위임 결과 묶음 추가 지시를 받았다고 알렸다('steered'). 묶음의 위임마다 accepted 시도를 적고(이미 전달 표시가 있어도 적는다: 중복 전달이 기록에 드러나야 한다),
 * 아직 전달 안 된 위임만 이 요청에 전달된 것으로 표시하고, 보류로 돌려 둔 같은 번호 대기 항목은 지운다. 결과 불명 최초 알림이 전달 중일 때 복원됐으면(정정 표지만 있고
 * 최초 전달 기록이 없다) 확인 즉시 정정을 한 번 예약한다. 정정이 추가 지시로 덧붙일 수 있는 상태로 대기에 올랐으면 참.
 */
export function acceptSteeredDelivery(deps: SteeredDeps, session: Session, turn: Turn, steer: { id: string; delivery: string[] }): boolean {
  const at = deps.startedAt(session.id, steer.id) ?? new Date().toISOString();
  const corrections: Delegation[] = [];
  for (const item of session.delegations ?? []) {
    if (!steer.delivery.includes(item.id)) continue;
    const extra = attemptExtra(item, deps.applyOnly);
    recordDeliveryAttempt(item, { via: 'steer', turnId: turn.id, at, state: 'accepted', ...(extra ? { extra } : {}) });
    if (!deliveryPending(item)) continue;
    const first = !item.deliveredTurnId;
    markDelivered(item, turn.id);
    if (first && item.correctedAt !== undefined && item.correctionDeliveredTurnId === undefined) corrections.push(item);
  }
  if (session.queue) {
    session.queue = session.queue.flatMap(item => {
      const left = item.delivery?.filter(id => !steer.delivery.includes(id));
      return !item.delivery || left!.length ? [item.delivery ? { ...item, delivery: left } : item] : [];
    });
    if (!session.queue.length) delete session.queue;
  }
  let attach = false;
  for (const item of corrections) attach = deps.enqueueCorrection(session, item) || attach;
  return attach;
}

/**
 * 요청이 끝났는데 전달 확인이 없는 위임 결과 추가 지시를 처리한다(자동으로 다시 보내지 않고 보류로 되돌린다, docs/notes/delegation-steer-2026-10-02.md 3번).
 * 엔진에 쓰기 시작했으니 unknown 시도를 남기고(이미 unknown 으로 표시된 단계는 쓰기 처리에서 적었다), 최초 알림이 확인되지 않은 채 끝났으면
 * 다음 전달이 복원된 최종 결과를 처음으로 싣도록 전달 중 복원 때 남긴 정정 표지를 거둔다. startedAt 은 단계 번호 → 엔진에 쓰기 시작한 시각이다.
 */
export function holdUnconfirmedSteers(session: Session, turn: Turn, startedAt: ReadonlyMap<string, string> | undefined, applyOnly?: ReadonlySet<string>): void {
  for (const steer of turn.steers ?? []) {
    if (!steer.delivery || steer.status === 'delivered') continue;
    if (steer.status !== 'unknown') recordSteerAttempts([session], steer.delivery, turn.id, startedAt?.get(steer.id) ?? steer.createdAt, 'unknown', applyOnly);
    for (const item of session.delegations ?? []) if (steer.delivery.includes(item.id)) clearUnconfirmedCorrection(item);
    queueDelivery(session, steer.delivery, 'held', '엔진이 받았는지 확인하지 못했어. 다시 보내면 두 번 받을 수 있어.', wire('wireWork.held.deliveryUnconfirmed'));
  }
}

/** 요청 끝에서 추가 지시 단계를 대기로 되돌릴 때 서비스에서 빌리는 것만 모은 좁은 입구. */
export interface ReleaseSteerDeps {
  session: (id: string) => Session | undefined;
  save: (session: Session) => void;
  /** 저장 실패를 기록 막힘으로 올린다. */
  storageFailed: (error: unknown) => void;
  reportError: (message: string) => void;
}

/**
 * 요청이 끝날 때(다음 실행을 시작하기 전, 같은 동기 구간) 아직 엔진에 쓰기 시작하지 않은 단계를 모두 현재 대화의 대기로 되돌린다.
 * 엔진에 쓰지 않았으니 위임 결과도 미확인이 아니라 pending 이다. 이미 쓰기 시작한 단계는 응답이 오면 그때의 현재 대화로 처리한다.
 */
export function releaseSteers(deps: ReleaseSteerDeps, session: Session, turn: Turn, chain: SteerChain | undefined): void {
  if (!chain?.steps.length) return;
  const steps = chain.steps.splice(0);
  const live = deps.session(session.id) ?? session;
  const next = structuredClone(live);
  const nextTurn = next.turns.find(item => item.id === turn.id);
  for (const step of steps) {
    const steer = turn.steers?.find(item => item.id === step.id);
    if (!steer || steer.status !== 'sending') continue;
    if (nextTurn?.steers) nextTurn.steers = nextTurn.steers.filter(item => item.id !== step.id);
    restoreSteer(next, chain, step, steer.createdAt);
    releaseClaim(chain, step);
  }
  if (nextTurn?.steers && !nextTurn.steers.length) delete nextTurn.steers;
  // 결과 저장(store.finish)이 이어서 같은 객체를 쓰므로 실행이 붙잡은 객체와 현재 객체에 모두 반영한다.
  for (const target of new Set([live, session])) {
    const targetTurn = target.turns.find(item => item.id === turn.id);
    if (targetTurn?.steers) {
      targetTurn.steers = targetTurn.steers.filter(item => !steps.some(step => step.id === item.id));
      if (!targetTurn.steers.length) delete targetTurn.steers;
    }
    target.queue = structuredClone(next.queue);
    if (!target.queue) delete target.queue;
  }
  if (live !== session) {
    try { deps.save(live); }
    catch (error) { deps.storageFailed(error); deps.reportError(`되돌린 추가 지시를 저장하지 못했어. ${message(error)}`); }
  }
}

/** 같은 요청에서 맡긴 위임 결과를 한 번에 모으는 시한(ms). 기준 = max(요청 끝, 표지 있는 위임 중 가장 먼저 끝난 시각) + 이 값(docs/notes/delegation-bundle3-2026-10-21.md G4). */
export const BATCH_WAIT_MS = 90_000;

/** 묶음 점검이 서비스에서 빌리는 것만 모은 좁은 입구. */
export interface BatchDeps {
  session: (id: string) => Session | undefined;
  closing: () => boolean;
  save: (session: Session) => void;
  changed: () => void;
  steer: (session: Session) => void;
  drain: (session: Session) => void;
  /** 그 요청이 붙은 예산이 멈춤이면 결과를 held 로 넣을 이유(멈춤 판정 한 곳, docs/notes/request-budget-2026-10-24.md D4). 멈춤이 아니면 undefined. */
  budgetHold?: (session: Session, item: Delegation) => { text: string; i18n: WireText } | undefined;
  /** 위임 결과를 새 보류 항목으로 넣은 직후(저장 뒤) 한 번 부른다. 서비스가 확인할 일 알림과 하위 대화 부모 보고를 잇는다(B-822). */
  held?: (session: Session, queueItemId: string, reason: string, reasonI18n: WireText | undefined) => void;
}

type QueuedState = 'pending' | 'held';

/** 끝났고 묶음 대기 표지가 있는 위임(turnId 를 주면 그 요청의 것만). */
function waitingOf(session: Session, turnId?: string): Delegation[] {
  return (session.delegations ?? []).filter(item => item.deliveryWait === true && !item.deliveryCanceled && item.status !== 'running' && (turnId === undefined || item.turnId === turnId));
}

/**
 * 위임 결과를 맡긴 메인 요청 단위로 모아 한 대기 항목으로 넣는다(F3, G2~G5). 묶음 = 같은 turnId 의 위임들.
 * 등록 닫힘 = 그 요청이 끝났거나(RUNNING 이 아님) 요청이 아닌 번호(직접 위임). 준비 = 닫힘 + 같은 turnId 의 running 위임 없음.
 * 준비가 아닌데 닫혔고 표지 있는 위임이 있으면 시한 타이머를 (대화, turnId)마다 하나 건다. 타이머는 이 클래스가 소유하고 서비스는 해제만 부른다.
 */
export class DeliveryBatches {
  private readonly timers = new Map<string, ReturnType<typeof setTimeout>>();

  constructor(private readonly deps: BatchDeps) {}

  /** 위임이 끝났다: 표지를 두고 묶음 점검을 한다. 저장·알림·추가 지시·새 요청은 부른 finish 함수가 이어서 한다(대기에 넣기만 한다). */
  settle(session: Session, id: string): void {
    const item = session.delegations?.find(entry => entry.id === id);
    if (!item) return;
    item.deliveryWait = true;
    this.queueReady(session, item.turnId);
  }

  /** 메인 요청이 끝났다(afterRunRest 앞). 실패·결과 불명·중지면 모든 묶음 타이머를 풀고 표지 있는 위임을 모두 pending 으로 넣어 afterRunRest 의 보류 처리가 held 로 바꾸게 한다. */
  runEnded(session: Session, turn: Turn): void {
    let queued: QueuedState | undefined;
    if (turn.status !== 'completed') {
      this.releaseSession(session.id);
      const items = waitingOf(session);
      if (items.length) queued = this.queue(session, items, 'pending');
    } else queued = this.queueReady(session, turn.id);
    if (queued) this.afterQueued(session, queued, false);
  }

  /** 기동 복구가 끝난 뒤: 표지 있는 위임을 한 항목 held 로 넣고 표지를 지운다(타이머는 복원하지 않는다). 넣은 것이 있으면 참. */
  holdWaitingAtBoot(session: Session): boolean {
    const items = waitingOf(session);
    if (!items.length) return false;
    for (const item of items) delete item.deliveryWait;
    holdRestored(items.map(item => item.id), (ids, text, i18n) => queueDelivery(session, ids, 'held', text, i18n));
    return true;
  }

  /** 이 대화의 모든 묶음 타이머를 푼다(대화 삭제, 중지·실패로 끝난 요청). */
  releaseSession(sessionId: string): void {
    for (const key of [...this.timers.keys()]) if (key.startsWith(`${sessionId}:`)) this.release(key);
  }

  /** 모든 타이머를 푼다(앱 종료). */
  dispose(): void {
    for (const key of [...this.timers.keys()]) this.release(key);
  }

  private release(key: string): void {
    clearTimeout(this.timers.get(key));
    this.timers.delete(key);
  }

  /** 이 turnId 묶음이 준비면 표지 있는 위임을 한 항목으로 넣고 그 상태를 돌려준다. 준비가 아니고 닫혔으면 타이머를 건다. */
  private queueReady(session: Session, turnId: string): QueuedState | undefined {
    const key = `${session.id}:${turnId}`;
    const marked = waitingOf(session, turnId);
    if (!marked.length) { this.release(key); return undefined; }
    const turn = session.turns.find(entry => entry.id === turnId);
    // 목줄 4: 표지 있는 위임에 실패(failed·timeout)가 있으면 형제 위임이 아직 돌아도 그때까지 끝난 결과를 바로 넣는다. 메인 요청이 도는 중이어도 실패는 먼저 처리해
    // 대기에 넣고, 부른 finish 함수가 기존 추가 지시 경로로 보낸다. 중지(stopped)는 해당하지 않는다.
    const early = marked.some(entry => entry.status === 'failed' || entry.status === 'timeout');
    if (turn && RUNNING.has(turn.status) && !early) return undefined;
    // 취소로 결과를 보내지 않기로 한 위임은 아직 멈추는 중이어도 기다리는 조건에서 뺀다(N2).
    if (!early && (session.delegations ?? []).some(item => item.turnId === turnId && item.status === 'running' && !item.deliveryCanceled)) { this.arm(session, turn, key, marked); return undefined; }
    this.release(key);
    return this.queue(session, marked, 'rule');
  }

  /**
   * 표지를 지우고 한 대기 항목으로 넣는다. how 'rule' 은 마지막 요청이 끝났는데 completed 가 아닐 때(실패·결과 불명·중지)만 held(queueHoldAfter 글)이고 아니면 pending 이다(G3).
   * 마지막 요청이 실패했고 그 요청의 자동 이어 가기 예약(session.recovery)이 있으면 afterRunRest 처럼 이어 가기 대기 글과 실패 사슬의 origin(heldFor)을 함께 넣어, 이어 가기 성공 때 기존 해제 경로가 푼다.
   * 'pending' 은 늘 pending(afterRunRest 의 보류 처리가 held 로 바꾼다).
   */
  private queue(session: Session, items: Delegation[], how: 'rule' | 'pending'): QueuedState {
    const last = session.turns.at(-1);
    const ended = how !== 'pending' && last && !RUNNING.has(last.status) && last.status !== 'completed' ? last : undefined;
    const waiting = ended?.status === 'failed' && session.recovery?.turnId === ended.id;
    // 요청 예산이 멈춤이면 'pending' 이어도 넣기만 하고 깨우지 않는 held 로 넣는다(D4).
    const budgetHold = items.map(item => this.deps.budgetHold?.(session, item)).find(Boolean);
    const hold = budgetHold ?? (ended ? queueHoldAfter(ended, waiting) : undefined);
    for (const item of items) delete item.deliveryWait;
    const before = session.queue?.length ?? 0;
    queueDelivery(session, items.map(item => item.id), hold ? 'held' : 'pending', hold?.text, hold?.i18n, !budgetHold && waiting ? ended?.recovery?.origin ?? ended?.id : undefined);
    // 새 항목이 실제로 생긴 held 일 때만 알린다(이미 대기에 있던 번호면 항목이 안 늘어 알리지 않는다).
    const fresh = hold && (session.queue?.length ?? 0) > before ? session.queue?.at(-1) : undefined;
    if (fresh) this.announceHeld(session, fresh.id);
    return hold ? 'held' : 'pending';
  }

  /**
   * 새 보류 항목을 알린다. 부른 쪽(settle·runEnded·expire)이 같은 동기 구간에서 저장을 마친 뒤 돌도록 마이크로태스크로 미룬다.
   * 기동 복구(holdWaitingAtBoot)는 부르지 않는다: 재시작 보류는 알리지 않는 기존 규칙이고 부모 보고는 recoverAtBoot 의 checkReport 가 한다.
   */
  private announceHeld(session: Session, queueItemId: string): void {
    const notify = this.deps.held;
    if (!notify) return;
    queueMicrotask(() => {
      try {
        if (this.deps.closing()) return;
        const live = this.deps.session(session.id);
        const item = live?.queue?.find(entry => entry.id === queueItemId && entry.state === 'held');
        if (live && item) notify(live, item.id, item.heldReason ?? '', item.heldReasonI18n);
      } catch (error) { logLine('backend', /* i18n-keep: 앱 기록(화면에 안 보임) */ `위임 결과 보류 알림에 실패했어. ${message(error)}`); }
    });
  }

  /** 대기에 넣은 뒤 지금 finish 함수들이 하던 순서: 저장 → 알림 → pending 이면 추가 지시·새 요청. send 가 거짓이면 저장·알림만 한다(요청 끝은 afterRunRest 가 이어서 처리). */
  private afterQueued(session: Session, state: QueuedState, send: boolean): void {
    this.deps.save(session);
    this.deps.changed();
    if (send && state === 'pending') { this.deps.steer(session); this.deps.drain(session); }
  }

  private arm(session: Session, turn: Turn | undefined, key: string, marked: Delegation[]): void {
    if (this.timers.has(key)) return;
    const ended = turn?.completedAt ? Date.parse(turn.completedAt) : 0;
    const first = Math.min(...marked.map(item => Date.parse(item.completedAt ?? '') || Date.now()));
    const delay = Math.max(0, Math.max(Number.isNaN(ended) ? 0 : ended, first) + BATCH_WAIT_MS - Date.now());
    const sessionId = session.id;
    const turnId = turn?.id ?? marked[0]!.turnId;
    this.timers.set(key, setTimeout(() => this.expire(sessionId, turnId, key), delay));
  }

  /** 시한이 됐다: 표지와 요청 상태를 다시 보고 표지 있는 끝난 위임만 한 항목으로 넣는다. 도는 위임은 나중에 끝나면 같은 규칙으로 다시 묶인다. */
  private expire(sessionId: string, turnId: string, key: string): void {
    this.timers.delete(key);
    try {
      const session = this.deps.session(sessionId);
      if (!session || this.deps.closing()) return;
      const turn = session.turns.find(entry => entry.id === turnId);
      const marked = waitingOf(session, turnId);
      if (!marked.length || (turn && RUNNING.has(turn.status))) return;
      this.afterQueued(session, this.queue(session, marked, 'rule'), true);
    } catch (error) { logLine('backend', /* i18n-keep: 앱 기록(화면에 안 보임) */ `위임 결과 묶음 시한 처리에 실패했어. ${message(error)}`); }
  }
}
