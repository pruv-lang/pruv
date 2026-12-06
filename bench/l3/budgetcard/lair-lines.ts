// @source src/shared/schedule-lists.ts 35-35
export const BUDGET_SIZES = [1, 2, 4, 8, 'unlimited'] as const;
// @source src/shared/request-budget.ts 26-26
export const DEFAULT_BUDGET: BudgetLimits = { timeMinutes: 120, delegations: 24, commands: 3, reviews: 2, checks: 1 };
// @source src/renderer/budget-bar.ts 18-26
const drawnObjects = new WeakMap<HTMLElement, RequestBudget | undefined>();
/** 막대 요소 → 메뉴 공급 함수가 읽는 값(그리기 때 만들어 두므로 메뉴를 열 때 아무것도 훑지 않는다). */
const menuState = new WeakMap<Element, { sessionId: string; budget: RequestBudget; halted: boolean; hasCard: boolean; collapsed: boolean }>();
/** 사용자가 카드를 접거나 편 값(대화 번호별, 메모리에만). 없으면 기본값을 쓴다. */
const cardFolds = new Map<string, boolean>();
/** 접힘 값 개수 상한(R01: 삭제된 대화 몫이 쌓이지 않게 가장 오래된 것부터 지운다). */
const CARD_FOLDS_MAX = 200;
/** 결정을 보낸 예산 번호. 처리 중에는 단추를 막는다. */
const deciding = new Set<string>();
// @source src/renderer/budget-bar.ts 28-34
const COUNTER_KEYS = {
  time: 'budget.counter.time',
  delegations: 'budget.counter.delegations',
  commands: 'budget.counter.commands',
  reviews: 'budget.counter.reviews',
  checks: 'budget.counter.checks',
} as const satisfies Record<BudgetCounter, string>;
// @source src/renderer/budget-bar.ts 38-44
const LIMIT_KEYS = {
  time: 'timeMinutes',
  delegations: 'delegations',
  commands: 'commands',
  reviews: 'reviews',
  checks: 'checks',
} as const satisfies Record<BudgetCounter, keyof BudgetLimits>;
// @source src/renderer/budget-bar.ts 47-57
function extendedLimits(budget: RequestBudget, n: number): BudgetLimits {
  const unit = app.snapshot?.budgetUnit ?? DEFAULT_BUDGET;
  const { limits } = budget;
  return {
    timeMinutes: limits.timeMinutes + n * unit.timeMinutes,
    delegations: limits.delegations + n * unit.delegations,
    commands: limits.commands + n * unit.commands,
    reviews: limits.reviews + n * unit.reviews,
    checks: limits.checks + n * unit.checks,
  };
}
// @source src/renderer/budget-bar.ts 60-77
function extendItems(budget: RequestBudget, blocked: string | undefined, run: (size: BudgetSize) => void): MenuItem[] {
  const reason = budget.halt?.reason;
  return BUDGET_SIZES.map((size): MenuItem => {
    if (size === 'unlimited') return { label: budgetText('budget.extend.unlimited'), disabled: blocked, run: () => run(size) };
    const next = extendedLimits(budget, size);
    const detail = budgetText('budget.size.detail', { minutes: next.timeMinutes, delegations: next.delegations, commands: next.commands, reviews: next.reviews, checks: next.checks });
    const lead = reason ? ` · ${budgetText(COUNTER_KEYS[reason])} ${limitText(reason, next[LIMIT_KEYS[reason]])}` : '';
    return { label: `${budgetText('budget.extend.by', { n: size })}${lead}`, hint: detail, disabled: blocked, run: () => run(size) };
  });
}

function plannedCount(card: WorkCard): number {
  return card.verify ? card.verify.filter(item => item.status === 'planned').length : 0;
}

function incompleteOf(card: WorkCard | undefined): boolean {
  return Boolean(card && ((card.targets?.unknown ?? 0) > 0 || plannedCount(card) > 0));
}
// @source src/renderer/budget-bar.ts 83-89
function visibleParts(budget: RequestBudget | undefined): { bar: boolean; card: boolean } | null {
  if (!budget) return null;
  if (budget.state === 'closed') return null;
  const card = Boolean(budget.card);
  if (budget.state === 'halted') return { bar: true, card };
  return card && budget.autoContinue && !budget.autoContinue.stopped ? { bar: false, card: true } : null;
}
// @source src/renderer/budget-bar.ts 117-123
const SHORT_KEYS = { delegations: 'budget.short.delegations', commands: 'budget.short.commands', reviews: 'budget.short.reviews', checks: 'budget.short.checks' } as const;
const UNIT_KEYS = { delegations: 'budget.unit.delegations', commands: 'budget.unit.commands', reviews: 'budget.unit.reviews', checks: 'budget.unit.checks' } as const;

/** 멈춘 한도 하나의 값을 단위를 붙여 쓴다(시간은 분). */
function limitText(reason: BudgetCounter, n: number): string {
  return reason === 'time' ? budgetText('budget.bar.minutes', { n }) : budgetText(UNIT_KEYS[reason], { n });
}
// @source src/renderer/budget-bar.ts 145-154
function collapsedOf(sessionId: string, budget: RequestBudget): boolean {
  const chosen = cardFolds.get(sessionId);
  if (chosen !== undefined) return chosen;
  if (budget.state === 'halted') return false;
  // 답 주변 표시 단계: 간단히는 접고 자세히는 편다. 머리의 미완료 표시는 접혀도 보인다. 렌더 열쇠(fold)에 들어 있어 다음 그리기에 맞춰진다.
  const level = answerDetail();
  if (level === 'simple') return true;
  if (level === 'full') return false;
  return !incompleteOf(budget.card);
}
// @source src/renderer/budget-bar.ts 171-191
function toggleCard(sessionId: string, budget: RequestBudget): void {
  // 지우기 전에 지금 접힘 값을 계산한다(지운 뒤에 계산하면 기본값의 반대가 매번 같은 값이 된다).
  const next = !collapsedOf(sessionId, budget);
  cardFolds.delete(sessionId);
  cardFolds.set(sessionId, next);
  if (cardFolds.size > CARD_FOLDS_MAX) cardFolds.delete(cardFolds.keys().next().value as string);
  scheduleRender();
}

function listOf(className: string, items: readonly string[]): HTMLElement {
  const list = node('ul', className);
  for (const item of items) list.append(node('li', '', item));
  return list;
}

function fieldOf(label: string, body: HTMLElement | string): HTMLElement {
  const field = node('div', 'budget-card-field');
  field.append(node('div', 'budget-card-label', label));
  field.append(typeof body === 'string' ? node('div', 'budget-card-text', body) : body);
  return field;
}
// @source src/renderer/budget-bar.ts 193-257
function verifyStateText(status: 'planned' | 'done' | 'skipped'): string {
  if (status === 'done') return budgetText('budget.card.verifyDone');
  if (status === 'skipped') return budgetText('budget.card.verifySkipped');
  return budgetText('budget.card.verifyPlanned');
}

function cardOf(sessionId: string, budget: RequestBudget, card: WorkCard, collapsed: boolean): HTMLElement {
  const incomplete = incompleteOf(card);
  const root = node('div', `budget-card${incomplete ? ' is-incomplete' : ''}${collapsed ? ' is-collapsed' : ''}`);
  const head = node('button', 'budget-card-head');
  head.type = 'button';
  head.setAttribute('aria-expanded', String(!collapsed));
  head.title = budgetText(collapsed ? 'budget.card.expand' : 'budget.card.collapse');
  head.innerHTML = icon('caret-right', 12, 'budget-card-caret');
  head.append(node('span', 'budget-card-title', budgetText('budget.card.title')));
  head.addEventListener('click', () => toggleCard(sessionId, budget));
  root.append(head);
  if (collapsed) return root;
  const body = node('div', 'budget-card-body');
  body.append(fieldOf(budgetText('budget.card.deliverable'), card.deliverable));
  if (card.done.length) body.append(fieldOf(budgetText('budget.card.done'), listOf('budget-card-list', card.done)));
  const openVerify = card.verify ?? [];
  if (openVerify.length) {
    const list = node('ul', 'budget-card-list');
    for (const item of openVerify) {
      const row = node('li', `budget-verify is-${item.status}`);
      row.append(node('span', 'budget-verify-state', verifyStateText(item.status)), node('span', 'budget-verify-label', item.label));
      list.append(row);
    }
    body.append(fieldOf(budgetText('budget.card.verify'), list));
  }
  if (card.targets) {
    const { confirmed, candidate, unknown } = card.targets;
    const line = budgetText('budget.card.targets', { confirmed, candidate, unknown });
    body.append(node('div', 'budget-card-text', card.targets.note ? `${line} — ${card.targets.note}` : line));
  }
  if (card.conflicts?.length) body.append(fieldOf(budgetText('budget.card.conflicts'), listOf('budget-card-list', card.conflicts)));
  root.append(body);
  return root;
}

/** 간단히 단계 답의 작업 줄 안에 펼치는 작업 카드(읽기 전용: 산출물·완료 조건·확인 계획). 이 요청의 예산 카드가 아니면 null. */
export function workCardDetail(session: Session, turn: Turn): HTMLElement | null {
  const budget = session.budget;
  const card = budget?.card;
  if (!card || !turn.budget || turn.budget.budgetId !== budget.id) return null;
  // 위쪽 카드가 이미 보이는 중(멈춤·자동 이어 가기)이면 같은 카드를 작업 줄에 또 넣지 않는다.
  if (visibleParts(budget)?.card) return null;
  const root = node('div', 'budget-card');
  const body = node('div', 'budget-card-body');
  body.append(fieldOf(budgetText('budget.card.deliverable'), card.deliverable));
  if (card.done.length) body.append(fieldOf(budgetText('budget.card.done'), listOf('budget-card-list', card.done)));
  if (card.verify?.length) {
    const list = node('ul', 'budget-card-list');
    for (const item of card.verify) {
      const row = node('li', 'budget-verify-row');
      row.append(node('span', 'budget-verify-state', verifyStateText(item.status)), node('span', 'budget-verify-label', item.label));
      list.append(row);
    }
    body.append(fieldOf(budgetText('budget.card.verify'), list));
  }
  if (card.conflicts?.length) body.append(fieldOf(budgetText('budget.card.conflicts'), listOf('budget-card-list', card.conflicts)));
  root.append(body);
  return root;
}
// @source src/renderer/budget-bar.ts 285-285
const stoppedCursor = new Map<string, number>();
// @source src/renderer/budget-bar.ts 291-302
function goToStopped(pane: Pane, sessionId: string, budget: RequestBudget): void {
  const ids = budget.halt?.stoppedDelegationIds ?? [];
  if (!ids.length) return;
  const index = ((stoppedCursor.get(budget.id) ?? -1) + 1) % ids.length;
  stoppedCursor.set(budget.id, index);
  const delegationId = ids[index];
  const owner = app.snapshot?.attention.find(item => item.delegationId === delegationId)?.sessionId || sessionId;
  if (owner === paneSession(pane)?.id) { jumpToDelegation(pane, delegationId); return; }
  if (!sessionExists(owner)) return;
  jumpToDelegation(revealSession(owner), delegationId);
  scheduleRender();
}
// @source src/renderer/budget-bar.ts 305-308
export function budgetClockNeeded(pane: Pane): boolean {
  if (pane.terminal || pane.showingNew) return false;
  return Boolean(paneSession(pane)?.budget?.activeSince);
}
// @source src/renderer/budget-bar.ts 310-350
function barOf(pane: Pane, sessionId: string, budget: RequestBudget): HTMLElement {
  const halted = budget.state === 'halted';
  const root = node('div', `budget-bar${halted ? ' is-halted' : ''}`);
  if (!halted) { root.append(usageOf(budget, false, 'budget-usage')); return root; }
  const reason = budget.halt?.reason;
  const stopped = budget.halt?.stoppedDelegationIds.length ?? 0;
  const info = node('div', 'budget-halt');
  info.setAttribute('role', 'status');
  if (reason) info.append(node('span', 'budget-halt-title', budgetText('budget.halt.title', { counter: budgetText(COUNTER_KEYS[reason]) })));
  if (stopped > 0) {
    // 누를 때마다 다음 멈춘 위임 카드로 옮긴다(attention.ts 를 가져오면 순환이 생겨 스냅숏의 확인할 일을 직접 읽는다).
    const link = node('button', 'budget-halt-stopped budget-halt-link', budgetText('budget.halt.stopped', { n: stopped }));
    link.type = 'button';
    link.addEventListener('click', () => goToStopped(pane, sessionId, budget));
    info.append(link);
  }
  root.append(info);
  // 멈춘 이유와 그 사용량 → 늘린 뒤 한도 → 계속/끝내기. 시간 초과 설명은 시간 한도일 때만 둔다.
  root.append(usageOf(budget, true, 'budget-usage'));
  if (reason) root.append(node('div', 'budget-halt-after', budgetText('budget.halt.after', { limit: limitText(reason, extendedLimits(budget, 1)[LIMIT_KEYS[reason]]) })));
  if (reason === 'time') root.append(node('div', 'budget-halt-overrun', budgetText('budget.halt.overrun')));
  const busy = deciding.has(budget.id);
  const blocked = inputOpen() ? '' : inputBlockReason();
  const actions = node('div', 'budget-actions');
  for (const choice of ['extend', 'end'] as const) {
    const button = node('button', `budget-action${choice === 'extend' ? ' is-primary' : ''}`, budgetText(choice === 'extend' ? 'budget.action.extend' : 'budget.action.end'));
    button.type = 'button';
    button.disabled = busy || blocked !== '';
    if (blocked) button.title = blocked;
    if (choice === 'extend') {
      // 폭 메뉴(+1·+2·+4·+8묶음·제한 없이 계속). 열 때의 예산 값으로 만들고, 그리기가 다시 일어나면 closeContextMenuIn 이 닫는다.
      button.setAttribute('aria-haspopup', 'menu');
      button.addEventListener('click', () => {
        openContextMenu([extendItems(budget, undefined, size => { void decide(sessionId, budget.id, 'extend', size); })], button, { title: budgetText('budget.extend.title') });
      });
    } else button.addEventListener('click', () => { void decide(sessionId, budget.id, choice); });
    actions.append(button);
  }
  root.append(actions);
  return root;
}
// @source src/renderer/budget-bar.ts 352-359
function clearStrip(strip: HTMLElement): void {
  if (strip.dataset.budgetKey === undefined && strip.classList.contains('hidden')) return;
  closeContextMenuIn(strip);
  strip.replaceChildren();
  delete strip.dataset.budgetKey;
  delete strip.dataset.sessionId;
  strip.classList.add('hidden');
}
// @source src/renderer/budget-bar.ts 365-399
export function renderBudgetBar(pane: Pane, host: HTMLElement): void {
  const strip = host.querySelector<HTMLElement>('[data-role="pane-budget"]');
  if (!strip) return;
  const session = pane.terminal || pane.showingNew ? null : paneSession(pane);
  const budget = session?.budget;
  if (!session || !budget || !visibleParts(budget)) {
    drawnObjects.delete(strip);
    clearStrip(strip);
    return;
  }
  const parts = visibleParts(budget);
  if (!parts) { clearStrip(strip); return; }
  const collapsed = collapsedOf(session.id, budget);
  // 사용량이 안 보이면(제한 없음 카드만) 경과 분·쓴 양이 바뀌어도 다시 그리지 않는다(B-419 감사: 매분 카드를 바꿔 열린 메뉴가 닫혔다).
  const usageShown = parts.bar;
  const fold = `${collapsed}|${deciding.has(budget.id)}|${uiLocale()}|${inputOpen()}|${usageShown ? shownMinutes(budget) : ''}`;
  const shown = !strip.classList.contains('hidden');
  // 같은 객체에 같은 보기 값이면 비교도 하지 않는다. 객체가 새로 와도 내용이 같으면 DOM 은 그대로 둔다(JSON 한 번).
  if (shown && drawnObjects.get(strip) === budget && strip.dataset.budgetFold === fold) return;
  const key = JSON.stringify([session.id, fold, usageShown ? budget : { ...budget, used: undefined, activeSince: undefined }]);
  if (shown && strip.dataset.budgetKey === key) { drawnObjects.set(strip, budget); return; }
  closeContextMenuIn(strip);
  const children: HTMLElement[] = [];
  if (parts.bar) children.push(barOf(pane, session.id, budget));
  if (parts.card && budget.card) children.push(cardOf(session.id, budget, budget.card, collapsed));
  strip.replaceChildren(...children);
  strip.dataset.budgetKey = key;
  strip.dataset.budgetFold = fold;
  strip.dataset.sessionId = session.id;
  strip.setAttribute('role', 'group');
  strip.setAttribute('aria-label', budgetText('budget.card.title'));
  strip.classList.remove('hidden');
  drawnObjects.set(strip, budget);
  menuState.set(strip, { sessionId: session.id, budget, halted: budget.state === 'halted', hasCard: Boolean(budget.card), collapsed });
}
// @source src/renderer/budget-bar.ts 402-418
export function budgetMenuGroups(el: Element): MenuGroup[] | null {
  const strip = el.closest<HTMLElement>('.pane-budget');
  const state = strip ? menuState.get(strip) : undefined;
  if (!state) return null;
  const groups: MenuGroup[] = [];
  if (state.halted) {
    const blocked = inputOpen() ? undefined : inputBlockReason();
    groups.push(
      extendItems(state.budget, blocked, size => { void decide(state.sessionId, state.budget.id, 'extend', size); }),
      [{ label: budgetText('budget.action.end'), disabled: blocked, run: () => { void decide(state.sessionId, state.budget.id, 'end'); } }],
    );
  }
  if (state.hasCard) {
    groups.push([{ label: budgetText(state.collapsed ? 'budget.card.expand' : 'budget.card.collapse'), run: () => toggleCard(state.sessionId, state.budget) }]);
  }
  return groups.length ? groups : null;
}
