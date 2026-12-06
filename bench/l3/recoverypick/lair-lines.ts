/** 상태 글. 해제 시각이 지난 계정은 상태가 아직 usage-limit 이어도 준비됨으로 보인다(B-521). */
function stateText(choice: AccountChoice): string {
  // 크레딧을 끈 Codex 의 확인 중은 막히지만(limitedNow) 한도가 확인된 건 아니라 아래 '확인 필요'로 보인다(B-913).
  if (isLimitedNow(choice.info)) return t(limitedNow(choice) ? 'recovery.state.usageLimit' : 'recovery.state.usesCredits');
  if (choice.state === 'ready' || choice.state === 'usage-limit') return t('recovery.state.ready');
  if (choice.state === 'login-required') return t('recovery.state.loginRequired');
  return t('recovery.state.other');
}

/** 지금 이어 갈 수 없는 계정: 지금 한도이거나 로그인이 필요하다. available 은 보지 않는다(업데이트 예약 중에도 서버는 요청을 받는다). 그 밖은 서버 판정에 맡긴다. */
function limitedNow(choice: AccountChoice): boolean { return limitBlocksPicked(choice.engine, choice.info, choice.creditUse); }
function unusable(choice: AccountChoice): boolean { return limitedNow(choice) || choice.state === 'login-required'; }

/** 엔진 기본 계정이 구독이 아닌 종량제 인증(API 키·Bedrock)인가. */
function defaultIsMetered(engine: EngineId): boolean {
  const kind = app.snapshot?.engines?.[engine]?.account?.kind;
  return kind === 'api-key' || kind === 'bedrock';
}

interface AccountChoice { engine: EngineId; id: string | null; name: string; state: EngineState; metered: boolean; creditUse: boolean; info: Pick<EngineInfo, 'state' | 'limitResetsAt' | 'limits'> }

/** 그 엔진의 고를 수 있는 계정: 기본 로그인, 추가 계정(연결 계정은 metered). current 는 뺀다(undefined 면 빼지 않는다). */
function otherAccounts(engine: EngineId, current: string | null | undefined): AccountChoice[] {
  const info = app.snapshot?.engines?.[engine];
  // 기본 로그인이 API 키·Bedrock 이면 종량제다(감사 필수 4).
  const defaultMetered = defaultIsMetered(engine);
  const choices: AccountChoice[] = [{ engine, id: null, name: defaultMetered ? t('recovery.menu.defaultMetered') : t('recovery.menu.default'), state: info?.state ?? 'unknown', metered: defaultMetered, creditUse: app.snapshot?.engineLogins?.[engine]?.creditUse === true,
    info: { state: info?.state ?? 'unknown', limitResetsAt: info?.limitResetsAt, limits: info?.limits } }];
  for (const account of accountsOf(engine)) choices.push({ engine, id: account.id, name: account.name, state: account.state, metered: Boolean(account.provider), creditUse: account.creditUse === true,
    info: { state: account.state, limitResetsAt: account.limitResetsAt, limits: account.limits } });
  return current === undefined ? choices : choices.filter(item => item.id !== current);
}

/** 계정별 판정에 쓰는 값과 '지금 한도인가' 결과. 그리기 캐시 열쇠(recoveryKey·chat 의 답 말풍선 열쇠)에 넣어 상태가 바뀌면 다시 그린다(B-521). */
export function accountKeyOf(engine: EngineId): unknown {
  return otherAccounts(engine, undefined).map(choice => [choice.id, choice.name, choice.state, choice.metered, choice.creditUse, choice.info.limitResetsAt ?? null, limitedNow(choice)]);
}

const TIMER_MAX = 2 ** 31 - 1;
let repaintTimer: ReturnType<typeof setTimeout> | undefined;
let repaintAt: number | undefined;
/** 예약된 판정 변경 시각들(미래 시각만). 카드 캐시가 재사용돼 recoveryCard 가 다시 불리지 않아도 남은 시각이 유지된다. */
const repaintTimes = new Set<number>();
const REPAINT_TIMES_MAX = 64;

/** 타이머를 집합의 가장 이른 시각 하나에만 건다. 지금 걸린 시각과 같으면 그대로 둔다. */
function armLimitRepaint(now: number): void {
  const earliest = repaintTimes.size === 0 ? undefined : Math.min(...repaintTimes);
  if (earliest === undefined) return;
  if (earliest === repaintAt && repaintTimer !== undefined) return;
  if (repaintTimer !== undefined) clearTimeout(repaintTimer);
  repaintAt = earliest;
  // 시각이 막 지난 경계에서도 판정이 바뀐 뒤 그리도록 1ms 여유를 둔다. setTimeout 상한으로 자른다.
  repaintTimer = setTimeout(() => {
    repaintTimer = undefined;
    repaintAt = undefined;
    const fired = Date.now();
    // 지난 시각은 지운다(집합이 커지지 않게).
    for (const at of [...repaintTimes]) if (at <= fired) repaintTimes.delete(at);
    scheduleRender();
    // 남은 시각이 있으면 다음 가장 이른 시각으로 다시 건다.
    armLimitRepaint(fired);
  }, Math.min(TIMER_MAX, Math.max(0, earliest - now) + 1));
}

/**
 * 고려한 계정 중 지금 한도인 것의 다음 판정 변경 시각들을 집합에 더하고, 가장 이른 시각에 모듈 수준 타이머 하나를 건다.
 * 가장 이른 시각이 지금 걸린 시각과 다를 때만 타이머를 바꾼다. 울리면 지난 시각을 빼고 다시 그린 뒤 남은 시각으로 다시 건다.
 * 집합은 상한(REPAINT_TIMES_MAX)을 넘으면 가장 이른 것부터 남기고 자른다.
 */
function scheduleLimitRepaint(choices: AccountChoice[]): void {
  const now = Date.now();
  for (const at of [...repaintTimes]) if (at <= now) repaintTimes.delete(at);
  for (const choice of choices) {
    if (!limitedNow(choice)) continue;
    const at = nextLimitChangeAt(choice.info, now);
    if (at !== undefined && at > now) repaintTimes.add(at);
  }
  if (repaintTimes.size > REPAINT_TIMES_MAX) {
    const kept = [...repaintTimes].sort((a, b) => a - b).slice(0, REPAINT_TIMES_MAX);
    repaintTimes.clear();
    for (const at of kept) repaintTimes.add(at);
  }
  armLimitRepaint(now);
}
/** 결과 카드 답 말풍선 키에 넣는 요청별 항목: 카드가 읽는 한도 시각·복구 예약·계정 목록. 읽지 않는 요청은 null. */
/** 사용 한도로 멈춘 요청의 해제 시각. 추가 계정 요청이면 그 계정 값, 아니면 엔진 기본 계정 값이다. 한도 실패가 아니면 undefined. */
export function turnLimitResetsAt(turn: Turn): string | undefined {
  if (turn.failure !== 'usage-limit') return undefined;
  const info = app.snapshot?.engines?.[engineIdOf(turn.execution?.engine)];
  const accountId = turn.execution?.account?.id;
  return accountId ? info?.accounts?.find(item => item.id === accountId)?.limitResetsAt : info?.limitResetsAt;
}

export function recoveryKey(session: Session, turn: Turn): unknown {
  const limited = turn.status === 'failed' && turn.failure === 'usage-limit';
  const isLast = session.turns[session.turns.length - 1]?.id === turn.id;
  if (!limited && !isLast) return null;
  const engine = engineIdOf(turn.execution?.engine);
  const info = app.snapshot?.engines?.[engine];
  return [limited ? turnLimitResetsAt(turn) ?? null : null, isLast ? session.recovery ?? null : null,
    isLast && limited ? [info?.state, info?.account?.kind, accountKeyOf(engine)] : null];
}

/** failed 결과 카드에 붙일 이어 가기 줄·까닭 줄·단추(설계 R9). 예약·까닭·다른 계정이 없으면 빈 묶음이다. */
export function recoveryCard(session: Session, turn: Turn, engine: EngineId, blocked: boolean): RecoveryCard {
  const notes: HTMLElement[] = [];
  const actions: HTMLElement[] = [];
  // 실행부가 받아 주는 요청은 대화의 마지막 요청뿐이다(감사 필수 5).
  const isLast = session.turns[session.turns.length - 1]?.id === turn.id;
  const pending = isLast && session.recovery?.turnId === turn.id ? session.recovery : undefined;
  if (pending) {
    const time = formatAt(pending.dueAt);
    const target = pending.target ?? pending.next.to;
    const line = pending.kind === 'resume' ? t('recovery.card.resume', { time, n: pending.next.resumes })
      : pending.kind === 'limit-wait' ? t('recovery.card.limitWait', { time })
      : t('recovery.card.handoff', { target: target ? targetLabel(target.engine, target.model) : '' });
    notes.push(node('p', 'rc-note rc-recovery', line));
    const now = node('button', 'btn btn-ghost', t('recovery.action.now'));
    now.type = 'button';
    now.disabled = blocked || busy.has(`now:${turn.id}`);
    now.addEventListener('click', () => { void ask(`now:${turn.id}`, { kind: 'recovery-now', sessionId: session.id, turnId: turn.id }, 'recovery.error.now'); });
    const cancel = node('button', 'btn btn-ghost', t('recovery.action.cancel'));
    cancel.type = 'button';
    cancel.disabled = blocked || busy.has(`cancel:${turn.id}`);
    cancel.addEventListener('click', () => { void ask(`cancel:${turn.id}`, { kind: 'recovery-cancel', sessionId: session.id, turnId: turn.id }, 'recovery.error.cancel'); });
    actions.push(now, cancel);
  } else if (turn.recoveryEnd) {
    notes.push(node('p', 'rc-note rc-recovery', t(`recovery.end.${turn.recoveryEnd satisfies RecoveryEnd}`)));
  }
  const running = session.turns.some(item => item.status === 'running' || item.status === 'waiting-approval' || item.status === 'stopping');
  const continuable = isLast && turn.status === 'failed' && !turn.persistenceError && !copiedTurn(turn) && !session.temporary && !session.runAs && !running;
  if (turn.failure === 'usage-limit' && continuable) {
    const current = turn.execution?.account?.id ?? null;
    const choices = otherAccounts(engine, current);
    const subscription = choices.filter(item => !item.metered);
    // 지금 한도인 계정이 풀리는 순간에 다시 그리도록 가장 이른 변경 시각으로 타이머를 잡는다(B-521 감사 필수 1).
    scheduleLimitRepaint(choices);
    // 다른 구독 계정이 있는데 하나도 고를 수 없으면 단추 대신 까닭 한 줄을 적는다. 다른 계정이 아예 없으면 아무것도 없다(B-521).
    if (subscription.length && subscription.every(unusable)) notes.push(node('p', 'rc-note rc-recovery', t('recovery.card.noAccount')));
    else if (subscription.length) {
      const other = node('button', 'btn btn-ghost', t('recovery.action.otherAccount'));
      other.type = 'button';
      other.title = t('recovery.action.otherAccountTitle');
      other.setAttribute('aria-haspopup', 'menu');
      other.setAttribute('aria-expanded', 'false');
      other.disabled = blocked || busy.has(`account:${turn.id}`);
      other.addEventListener('click', () => {
        if (openMenu) { closeAccountMenu(); return; }
        showAccountMenu(other, choices, id => { void ask(`account:${turn.id}`, { kind: 'continue-with-account', sessionId: session.id, turnId: turn.id, account: id }, 'recovery.error.account'); });
      });
      actions.push(other);
    }
  }
  return { notes, actions };
}

/** 이어 가기 요청 말풍선의 한 줄(설계 R9). 요청이 이어 가기가 아니면 null. */
export function recoveryBubbleText(turn: Turn): string | null {
  if (turn.autoContinue) return t('recovery.bubble.autoContinue', { n: turn.autoContinue.round, max: AUTO_CONTINUE_MAX });
  const recovery = turn.recovery;
  if (!recovery) return null;
  switch (recovery.kind) {
    case 'resume': return t('recovery.bubble.resume', { n: recovery.resumes });
    case 'limit-wait': return t('recovery.bubble.limitWait');
    case 'fallback': return t('recovery.bubble.fallback', { from: recovery.from ? targetLabel(recovery.from.engine, recovery.from.model) : '', to: recovery.to ? targetLabel(recovery.to.engine, recovery.to.model) : '' });
    case 'overload': return t('recovery.bubble.overload', { to: recovery.to ? targetLabel(recovery.to.engine, recovery.to.model) : '' });
    case 'account': return t('recovery.bubble.account', { name: recovery.to ? accountLabel(recovery.to.engine, recovery.to.account) : '' });
  }
}
