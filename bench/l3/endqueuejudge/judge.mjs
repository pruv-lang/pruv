import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [lair, seed, randomCount] = process.argv.slice(2);
const pinned = [
  {
    "path": "src/backend/run-end.ts",
    "line": 14,
    "lines": [
      "/** 요청의 진행 글과 그 키를 함께 바꾼다. 키가 없는 글(엔진이 보낸 글)로 바뀌면 옛 키를 지운다. */",
      "export function setProgress(turn: Turn, text: string, i18n?: WireText): void { turn.progress = text; if (i18n) turn.progressI18n = i18n; else delete turn.progressI18n; }",
      "",
      "export const RECOVERY_HOLD_REASON = '자동으로 이어 가기를 기다리고 있어.';",
      "export const RECOVERY_FAILED_HOLD_REASON = '앞 요청이 실패해 멈춰 뒀어.';",
      "",
      "/**",
      " * 최종 답에 보고·제안·기억 블록이 하나도 없으면 이 요청의 가장 늦은 중간 글에 쓴 블록을 쓴다(B-851).",
      " * 넘기기 도구 앞 글에 블록을 쓰고 도구 뒤에는 닫는 한 줄만 쓴 답이 이 모양이다. 본문은 최종 답 그대로다.",
      " * 요청 끝에 한 번 돌고, 구분자 글자가 든 설명만 읽는다.",
      " */",
      "export function withNoteBlocks(parsed: ReturnType<typeof splitReply>, activity: Turn['activity']): ReturnType<typeof splitReply> {",
      "  if (parsed.report || parsed.suggestions.length || parsed.memory.length || !activity) return parsed;",
      "  for (let at = activity.length - 1; at >= 0; at--) {",
      "    const item = activity[at];",
      "    const source = item.kind === 'note' ? item.detail ?? item.title : '';",
      "    if (!source.includes('LAIR_')) continue;",
      "    const note = splitReply(redactProviderKeys(source));",
      "    if (note.report || note.suggestions.length || note.memory.length) return { ...parsed, suggestions: note.suggestions, report: note.report, memory: note.memory };",
      "  }",
      "  return parsed;",
      "}",
      "",
      "/** 로컬 연결의 입력 문맥 초과인가(B-899). 'context-window' 분류는 출력 한도·서버 오류와 섞여 있어 메시지로 한 번 더 가린다. */",
      "const LOCAL_INPUT_OVERFLOW = /prompt is too long|exceeds the (available )?context|too many tokens|context (length|window) exceeded/i;",
      "/** Claude 자동 압축이 되풀이돼 멈춤(B-909). 글에 \"tool output\" 이 있어 출력 한도 제외에 걸리지 않게 따로 본다. */",
      "const LOCAL_COMPACT_THRASH = /autocompact is thrashing/i;",
      "const isLocalInputOverflow = (failure: unknown, text: string | undefined): boolean => failure === 'context-window' && !!text",
      "  && (LOCAL_COMPACT_THRASH.test(text) || LOCAL_INPUT_OVERFLOW.test(text) && !/output/i.test(text));",
      "",
      "/** runTurn 이 던져진 오류로 끝났을 때 요청의 상태·진행 글·오류·남은 답을 정리한다. */",
      "export function settleTurnFailure(turn: Turn, error: unknown, local = false): void {",
      "  turn.status = error instanceof ExecutionUnknownError ? 'unknown'",
      "    : error instanceof Error && error.name === 'AbortError' ? 'interrupted' : 'failed';",
      "  setProgress(turn, turn.status === 'unknown' ? '실행 결과 확인 필요' : turn.status === 'interrupted' ? '중단됨' : '실행 실패',",
      "    wire(turn.status === 'unknown' ? 'wireWork.progress.unknown' : turn.status === 'interrupted' ? 'wireWork.progress.interrupted' : 'wireWork.progress.failed'));",
      "  // 요청 실패 글에 키가 섞여 저장되지 않게 글자 그대로 가린다(논쟁 1).",
      "  turn.error = redactProviderKeys(message(error));",
      "  // 키 + 인자 짝(묶음 5 K1): 같은 요청 재사용 대비로 없으면 지운다. 인자에 엔진 원문이 들어올 수 있어 키 가림을 같이 건다.",
      "  const errorWire = wireOf(error);",
      "  if (errorWire) {",
      "    turn.errorI18n = errorWire.args",
      "      ? { key: errorWire.key, args: Object.fromEntries(Object.entries(errorWire.args).map(([name, value]) => [name, typeof value === 'string' ? redactProviderKeys(value) : value])) }",
      "      : { key: errorWire.key };",
      "  } else delete turn.errorI18n;",
      "  if (error instanceof EngineFailure) { turn.failure = error.failure; if (error.cause) turn.failureCause = error.cause; else if (local && isLocalInputOverflow(error.failure, turn.error)) turn.failureCause = 'local-input'; }",
      "  // 끝나지 못한 답에 남은 블록은 본문에서만 뗀다. 중지·실패한 요청의 제안은 쓰지 않는다.",
      "  const parsed = splitReply(turn.reply);",
      "  turn.reply = parsed.body;",
      "  if (parsed.report) turn.report = parsed.report;",
      "}",
      "",
      "/**",
      " * 사람이 보내지 않은 차례(AI 지시·결과 배달만·예약)가 승인할 계획 없이 끝났으면 그 출처, 아니면 undefined (B-734, B-754).",
      " * 복구(recovery.origin)·자동 계속(autoContinue.of)을 같은 대화 turns 안에서 따라가 사슬 첫 요청(head)을 찾고, 자동 여부는 head 로 판정한다.",
      " * 못 찾는 번호에서 멈추고(그 번호는 isRunTurn 으로만 본다), 본 번호는 Set 으로 기억해 순환을 막는다.",
      " * 끝난 차례나 head 에 사람이 넣은 추가 지시(delivery 없음·sending 아님·via 'ai' 아님)가 있으면 자동이 아니다.",
      " * isRunTurn 은 부르는 쪽이 넘기는, 그 번호가 예약 회차 요청인지 판정하는 함수다(앞 둘이 아닐 때만 부른다).",
      " */",
      "export function autoOrigin(turn: Turn, turns: Turn[], isRunTurn: (turnId: string) => boolean): 'ai' | 'delivery' | 'schedule' | undefined {",
      "  const planPending = turn.plan?.status === 'pending';",
      "  let head = turn;",
      "  let headId = turn.id;",
      "  const seen = new Set<string>([turn.id]);",
      "  for (;;) {",
      "    const nextId = head.recovery?.origin ?? head.autoContinue?.of;",
      "    if (!nextId || seen.has(nextId)) break;",
      "    seen.add(nextId);",
      "    headId = nextId;",
      "    // 이어진 앞 차례는 보통 뒤쪽에 가까워 뒤에서부터 찾는다(번호는 유일, 결과 같음).",
      "    let found: (typeof turns)[number] | undefined;",
      "    for (let index = turns.length - 1; index >= 0; index -= 1) {",
      "      if (turns[index].id === nextId) {",
      "        found = turns[index];",
      "        break;",
      "      }",
      "    }",
      "    if (!found) break;",
      "    head = found;",
      "  }",
      "  const humanSteer = [turn, head].some((item) => (item.steers ?? []).some((steer) => !steer.delivery?.length && steer.status !== 'sending' && steer.sentFrom?.via !== 'ai'));",
      "  if (turn.status !== 'completed' || planPending || humanSteer) return undefined;",
      "  if (head.sentFrom?.via === 'ai') return 'ai';",
      "  if (deliveryOnly(head)) return 'delivery';",
      "  return isRunTurn(headId) ? 'schedule' : undefined;",
      "}",
      "",
      "/**",
      " * 요청이 끝났을 때 올릴 알림. 중지는 사용자가 한 일이라 알리지 않는다(docs/notes/attention-2026-09-23.md 1·6번).",
      " * 사람이 보내지 않은 차례가 승인할 계획 없이 끝난 결과에는 auto 를 싣는다(B-734). 판정은 autoOrigin.",
      " */",
      "export function turnEndNotice(turn: Turn, turns: Turn[], isRunTurn: (turnId: string) => boolean): Omit<AttentionEvent, 'sessionId' | 'title'> | undefined {",
      "  if (turn.status === 'interrupted') return undefined;",
      "  const line = turn.status === 'completed' ? firstLine(displayText(turnDisplay(turn, false)), 80) : '';",
      "  const planPending = turn.plan?.status === 'pending';",
      "  const auto = autoOrigin(turn, turns, isRunTurn) !== undefined;",
      "  return turn.status === 'completed' ? { kind: 'result', turnId: turn.id, ...(planPending ? { planPending: true as const } : {}), ...(auto ? { auto: true as const } : {}), body: `끝났어 · ${line || '답 없이 끝났어.'}`,",
      "    bodyI18n: line ? wire('wireWork.attention.finishedNotice', { line }) : wire('wireWork.attention.noReply') }",
      "    : turn.status === 'unknown' ? { kind: 'unknown', turnId: turn.id, body: '실행 결과를 확인하지 못했어.', bodyI18n: wire('wireWork.progress.unknown') }",
      "      : { kind: 'failed', turnId: turn.id, body: `실패했어 · ${firstLine(turn.error, 80) || '실행에 실패했어.'}`, ...failedNoticeI18n(turn) };",
      "}",
      "",
      "/** 실패 알림의 키. 오류 원문은 있는데 키가 없으면 키 없는 조각이 섞이니 아예 싣지 않는다. 요청이 끝날 때 한 번만 돌아 두 언어 그리기를 여기서 한다. */",
      "function failedNoticeI18n(turn: Turn): { bodyI18n: WireText } | Record<string, never> {",
      "  if (!firstLine(turn.error, 80)) return { bodyI18n: wire('wireWork.progress.failed') };",
      "  if (!turn.error || !turn.errorI18n) return {};",
      "  const { reason, reasonEn } = wireReason(Object.assign(new Error(turn.error), { i18n: turn.errorI18n }));",
      "  const reasons = { reason: firstLine(reason, 80), reasonEn: firstLine(reasonEn, 80) };",
      "  return { bodyI18n: wire('wireWork.attention.failedNotice', reasons) };",
      "}",
      "",
      "/** 중지해서 멈춘 대기의 이유. 부를 때마다 새로 만든다. */",
      "export function stoppedHold(): { text: string; i18n: WireText } { return { text: '중지해서 멈춰 뒀어.', i18n: wire('wireWork.held.stopped') }; }",
      "",
      "/** 실패·결과 불명·중지·이어 가기 대기로 끝난 요청 뒤에 대기를 멈추는 이유. */",
      "export function queueHoldAfter(turn: Turn, waiting: boolean): { text: string; i18n: WireText } {",
      "  return waiting ? { text: RECOVERY_HOLD_REASON, i18n: wire('wireWork.held.recoveryWaiting') }",
      "    : turn.status === 'interrupted' ? stoppedHold()",
      "      : turn.status === 'unknown' ? { text: '앞 요청의 결과를 확인하지 못해 멈춰 뒀어.', i18n: wire('wireWork.held.previousUnknown') }",
      "        : { text: RECOVERY_FAILED_HOLD_REASON, i18n: wire('wireWork.held.previousFailed') };",
      "}",
      "",
      "/** 중지로 끝난 요청이 끝난 뒤에 접수된 대기만 있는가. 그러면 멈추지 않고 실행한다(슬롯이 풀리기 전에 도착한 새 글). */",
      "export function queuedOnlyAfterEnd(turn: Turn, queue: Session['queue']): boolean {",
      "  const pending = (queue ?? []).filter((item) => item.state === 'pending');",
      "  return turn.status === 'interrupted' && !!turn.completedAt && pending.length > 0 && pending.every((item) => !item.delivery && item.createdAt > turn.completedAt!);",
      "}",
      "",
      "/** 예약이 없어졌으니 그 사슬 때문에 보류된 대기의 까닭을 일반 실패 글로 바꾼다(감사 권고, docs/notes/failover-impl-2026-10-05.md). */",
      "export function releaseHoldText(session: Session, origin: string): void {",
      "  for (const item of session.queue ?? []) if (item.state === 'held' && item.heldFor === origin && (item.heldReasonI18n ? item.heldReasonI18n.key === 'wireWork.held.recoveryWaiting' : item.heldReason === RECOVERY_HOLD_REASON)) { item.heldReason = RECOVERY_FAILED_HOLD_REASON; item.heldReasonI18n = wire('wireWork.held.previousFailed'); }",
      "}",
      "",
      "/**",
      " * 예약을 저장하는 자리에서 부른다. 예약 판정을 기다리는 동안 위임 결과가 대기열에 앞 요청 실패 글(heldFor 없음)로 보류돼 들어왔으면,",
      " * afterRunRest 가 넣는 보류와 같은 모양(heldFor 는 예약의 origin, 까닭은 이어 가기 대기)으로 맞춘다. 그래야 이어 가기 성공 때 releaseHoldText 가 풀 수 있다. 바꿨으면 true.",
      " */",
      "export function holdForRecovery(session: Session, origin: string): boolean {",
      "  let changed = false;",
      "  for (const item of session.queue ?? []) {",
      "    if (!item.delivery || item.state !== 'held' || item.heldFor || (item.heldReasonI18n ? item.heldReasonI18n.key !== 'wireWork.held.previousFailed' : item.heldReason !== RECOVERY_FAILED_HOLD_REASON)) continue;",
      "    item.heldFor = origin; item.heldReason = RECOVERY_HOLD_REASON; item.heldReasonI18n = wire('wireWork.held.recoveryWaiting');",
      "    changed = true;",
      "  }",
      "  return changed;",
      "}",
      "",
      "/** 저장 전 복제본에서 예약을 지우고 멈춘 요청에 취소를 적는다. 지웠으면 true. */",
      "export function cancelRecoveryIn(next: Session, end: RecoveryEnd = 'cancelled'): boolean {",
      "  if (!next.recovery) return false;",
      "  const stale = next.turns.find(item => item.id === next.recovery!.turnId);",
      "  if (stale) stale.recoveryEnd = end;",
      "  releaseHoldText(next, next.recovery.next.origin);",
      "  delete next.recovery;",
      "  return true;",
      "}",
      "",
      "/**",
      " * 기다리는(waiting) 항목에 \"지금 보내기\"를 했을 때의 거절. 폴더 대기는 지금 보내기로 깨우지 않는다(점유를 깨는 예외를 두지 않는다, docs/notes/worktree-2026-10-02.md D1).",
      " * 글은 대기 갈래(prep → engineUpdate → admin → 하위 동시 상한 → 폴더, 폰 waitKindOf 와 같은 순서)에 맞춘다.",
      " */",
      "export function waitingSendRefusal(wait: QueuedRequest['waitingFor']): Error {",
      "  if (wait?.prep) return new WireError(wire('wireRequests.runEnd.sendPrepWaiting'), '작업트리 준비가 끝나야 시작해. 지금 보낼 수 없어.');",
      "  if (wait?.engineUpdate) return new WireError(wire('wireRequests.runEnd.sendEngineUpdateWaiting'), '엔진 업데이트가 끝나야 시작해. 지금 보낼 수 없어.');",
      "  if (wait?.admin) return new WireError(wire('wireRequests.runEnd.sendAdminWaiting', { name: wait.admin }), `진행 중인 작업(${wait.admin})이 끝나야 시작해. 지금 보낼 수 없어.`);",
      "  if (wait?.children) return new WireError(wire('wireWork.request.sendChildrenWaiting'), '같은 부모의 하위 대화가 동시 상한만큼 돌고 있어 자리가 나야 시작해. 지금 보낼 수 없어.');",
      "  return new WireError(wire('wireRequests.runEnd.sendFolderWaiting'), '같은 폴더를 쓰는 다른 대화가 끝나야 시작해. 지금 보낼 수 없어.');",
      "}",
      "",
      "/** 대기에서 한 요청으로 합칠 항목을 고른다. 글은 빈 줄로 잇고 합친 글 50,000자·첨부 16개를 넘기 전까지만 합친다. */",
      "export function takeQueueBatch(queue: QueuedRequest[] | undefined, userFirst = false): QueuedRequest[] {",
      "  const batch: QueuedRequest[] = [];",
      "  let length = 0;",
      "  let files = 0;",
      "  // 끊긴 차례 뒤(userFirst)에는 사용자 항목을 위임 결과보다 먼저 읽는다(같은 종류끼리는 순서 유지). 병합 제한은 아래 그대로다.",
      "  const ordered = userFirst ? [...(queue ?? []).filter(item => !item.delivery), ...(queue ?? []).filter(item => item.delivery)] : queue ?? [];",
      "  for (const item of ordered) {",
      "    if (item.state !== 'pending') continue;",
      "    // AI 가 남긴 다음 지시는 다른 항목과 합치지 않는다. 맨 앞이면 그것만, 뒤에 있으면 그 앞까지만 합친다(docs/notes/restart-continue-2026-10-02.md D4).",
      "    // 폴더 대기로 들어온 항목도 같다. 보류에서 이어서 실행해도 모드·계획 승인 대상을 그대로 쓰려고 혼자 시작한다(docs/notes/worktree-2026-10-02.md D1).",
      "    // 요청 단위 실행 대상이 있는 항목도 같다. 대상이 다른 항목과 한 요청이 될 수 없다(docs/notes/schedule-same-chat-2026-10-25.md H4).",
      "    // 설정 주제 알약으로 보낸 항목도 같다. 주제 표식이 한 턴에 하나만 실리게 하나씩 실행한다(docs/notes/settings-topics-send-cancel-2026-11-02.md A3).",
      "    if (item.continuation || item.folderWait || item.execution || item.settingsTopic) { if (!batch.length) batch.push(item); break; }",
      "    // 보낸 곳이 다른 항목은 한 요청으로 합치지 않는다. 위임 결과 항목은 사용자 글이 아니라 출처를 따지지 않는다(docs/notes/app-actions-2026-10-13.md 논쟁 8). 글 작성자 표식(aiWritten)이 다른 항목도 합치지 않는다(B-403).",
      "    const batchOrigin = batch.find(entry => !entry.delivery);",
      "    if (batchOrigin && !item.delivery && (!sameSentFrom(batchOrigin.sentFrom, item.sentFrom) || Boolean(batchOrigin.aiWritten) !== Boolean(item.aiWritten))) break;",
      "    // 다른 요청 예산에 붙은 항목은 한 요청으로 합치지 않는다(docs/notes/request-budget-2026-10-24.md D6).",
      "    if (batch.length && !sameBudgetRef(batch[0]!.budget, item.budget)) break;",
      "    const added = (batch.length && item.text ? 2 : 0) + item.text.length;",
      "    if (batch.length && (length + added > 50_000 || files + (item.attachments?.length ?? 0) > ATTACHMENTS_PER_REQUEST)) break;",
      "    batch.push(item);",
      "    length += added;",
      "    files += item.attachments?.length ?? 0;",
      "  }",
      "  return batch;",
      "}",
      "",
      "/** 합친 대기 항목으로 startTurn 에 넘길 요청 내용을 만든다. head 는 batch[0] 이다. */",
      "export function queuedTurnSpec(batch: QueuedRequest[], receiptRefs: Array<{ hostId: string; requestId: string }>) {",
      "  const head = batch[0]!;",
      "  // \"다시 요청\"은 같은 첨부 기록을 다시 쓴다. 합친 요청에 같은 첨부가 두 번 실리지 않게 번호로 한 번만 싣는다(docs/notes/repeat-request-2026-09-26.md 5번).",
      "  const attachments = [...new Map(batch.flatMap(item => item.attachments ?? []).map(file => [file.id, file])).values()];",
      "  // 사용자 항목이 있으면 그 번호로 시작해 보낸 쪽이 자기 요청을 알아본다. 위임 결과만 있으면 그 항목 번호다.",
      "  const headId = (batch.find(item => !item.delivery) ?? head).id;",
      "  const origin = batch.find(item => !item.delivery)?.sentFrom;",
      "  // 사람 글 항목이 모두 AI 가 쓴 글일 때만 표식을 싣는다. 위임 결과만 있는 묶음은 싣지 않는다.",
      "  const humanItems = batch.filter(item => !item.delivery);",
      "  const aiWritten = humanItems.length > 0 && humanItems.every(item => item.aiWritten === true);",
      "  return { id: headId, text: batch.map(item => item.text).filter(Boolean).join('\\n\\n'),",
      "    attachments, fromQueue: batch, ...(receiptRefs.length ? { receiptRefs } : {}), ...(origin ? { sentFrom: origin } : {}), ...(aiWritten ? { aiWritten: true as const } : {}),",
      "    ...(head.execution ? { execution: head.execution } : {}), ...(head.settingsTopic ? { settingsTopic: head.settingsTopic } : {}),",
      "    ...(head.folderWait ? { ...(head.mode ? { mode: head.mode } : {}), ...(head.planOf ? { approvePlan: { planTurnId: head.planOf } } : {}),",
      "      ...(head.reviseOf ? { reviseOf: head.reviseOf } : {}) } : {}) };",
      "}",
      "",
      "/** 계획이 새로 생기면 앞의 대기 중 계획을 대체됨으로 바꾼다. */",
      "export function supersedePendingPlans(turns: Turn[], turnId: string): void {",
      "  for (const other of turns) if (other.id !== turnId && other.plan?.status === 'pending') other.plan.status = 'superseded';",
      "}"
    ]
  },
  {
    "path": "src/backend/app-actions.ts",
    "line": 299,
    "lines": [
      "export function sameSentFrom(a: SentFrom | undefined, b: SentFrom | undefined): boolean {",
      "  if (!a || !b) return !a && !b;",
      "  if (a.via !== b.via) return false;",
      "  // 같은 기기라도 그 컴퓨터 AI 가 보낸 글과 사람 글, 다른 대화(제목)의 AI 글은 다른 출처다. 대기열에서 한 요청으로 합치면 보낸 곳 줄이 다른 글에 붙는다(B-1046).",
      "  if (a.via === 'remote' && b.via === 'remote') return a.deviceId === b.deviceId && Boolean(a.ai) === Boolean(b.ai) && a.ai?.sessionTitle === b.ai?.sessionTitle;",
      "  if (a.via === 'ai' && b.via === 'ai') return a.sessionId === b.sessionId && a.turnId === b.turnId && a.chainId === b.chainId && a.chainCount === b.chainCount;",
      "  // 예약 실행과 사람이 이 컴퓨터에서 보낸 글은 다른 출처다. 사람 글이 예약 차례에 끼면 그 뒤 화면 명령이 사람 창 대신 앞 창으로 가기 때문이다(B-954 감사).",
      "  if (a.via === 'local' && b.via === 'local') return (a.scheduled === true) === (b.scheduled === true);",
      "  return true;",
      "}"
    ]
  },
  {
    "path": "src/backend/app-actions.ts",
    "line": 311,
    "lines": [
      "export function deliveryOnly(turn: Pick<Turn, 'delivery' | 'prompt' | 'attachments'>): boolean {",
      "  return !!turn.delivery && !turn.prompt.trim() && !turn.attachments?.length;",
      "}"
    ]
  },
  {
    "path": "src/backend/budget-ref.ts",
    "line": 6,
    "lines": [
      "export function sameBudgetRef(a: BudgetRef | undefined, b: BudgetRef | undefined): boolean {",
      "  return a === b || (a !== undefined && b !== undefined && a.sessionId === b.sessionId && a.budgetId === b.budgetId);",
      "}"
    ]
  },
  {
    "path": "src/shared/session-run.ts",
    "line": 7,
    "lines": [
      "export const ATTACHMENTS_PER_REQUEST = 16;"
    ]
  }
];

for (const { path, line, lines } of pinned) {
  const actual = readFileSync(join(lair, path), 'utf8').split('\n');
  for (const [offset, expected] of lines.entries()) {
    assert.equal(actual[line - 1 + offset], expected, path + ':' + (line + offset));
  }
}

// Keep Electron and Node-dependent Lair imports out of the oracle module.
const prelude = [
  'let seenNotes = [];',
  'export const resetNotes = () => { seenNotes = []; };',
  'export const notesSeen = () => seenNotes;',
  'class EngineFailure extends Error {}',
  'class ExecutionUnknownError extends Error {}',
  'export const errors = { EngineFailure, ExecutionUnknownError };',
  'class WireError extends Error { constructor(i18n, text) { super(text); this.i18n = i18n; } }',
  'const wire = (key, args) => ({ key, args });',
  'const wireOf = error => error.i18n;',
  'const message = error => error.message;',
  'const redactProviderKeys = value => value;',
  'const firstLine = (text, max) => (text ?? "").split("\\n")[0].trim().slice(0, max);',
  'const turnDisplay = turn => turn.reply;',
  'const displayText = reply => reply;',
  'const wireReason = error => ({ reason: error.message, reasonEn: error.message });',
  'const splitReply = body => {',
  '  seenNotes.push(body);',
  '  return { body, report: body.includes("LAIR_REPORT") ? body : undefined,',
  '    suggestions: body.includes("LAIR_SUGGEST") ? [body] : [],',
  '    memory: body.includes("LAIR_MEMORY") ? [body] : [] };',
  '};',
].join('\n');
const source = pinned.map(block => block.lines.join('\n')).join('\n');
const glue = 'export { isLocalInputOverflow };';
const M = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(prelude + '\n' + source + '\n' + glue)));

const cases = [];
const hex = text => 'x' + Buffer.from(text).toString('hex');
const arg = value => typeof value === 'string' ? hex(value)
  : Array.isArray(value) ? value.map(arg).join(',') || '_' : Number(value);
const add = (op, fields, expected) => cases.push({
  input: [op, ...fields.map(arg)].join(' '),
  expected: String(typeof expected === 'boolean' ? Number(expected) : expected),
});
let state = Number(seed) >>> 0;
const random = max => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % max;
};
const flag = () => random(2) === 1;
const pick = array => array[random(array.length)];
const many = (count, make) => Array.from({ length: count }, (_, i) => make(i));
const bits = (mask, width) => many(width, i => Boolean(mask & (1 << i)));
const statuses = ['completed', 'interrupted', 'unknown', 'failed', 'running'];
const wiring = key => ({ key });

for (const has of [false, true]) {
  const turn = { progressI18n: wiring('old') };
  const i18n = has ? wiring('new') : undefined;
  M.setProgress(turn, 'next', i18n);
  assert.equal(turn.progress, 'next');
  assert.equal(turn.progressI18n, i18n);
  add('progress', [has], Object.hasOwn(turn, 'progressI18n'));
}
add('reasons', [], [M.RECOVERY_HOLD_REASON, M.RECOVERY_FAILED_HOLD_REASON].map(hex));
const holdCodes = ['recoveryWaiting', 'stopped', 'previousUnknown', 'previousFailed'].map(key => 'wireWork.held.' + key);
for (const [code, status] of statuses.entries()) {
  for (const waiting of [false, true]) {
    const { text, i18n } = M.queueHoldAfter({ status }, waiting);
    if (code === 1 && !waiting) assert.deepEqual({ text, i18n }, M.stoppedHold());
    add('hold', [code, waiting], [holdCodes.indexOf(i18n.key), hex(text), hex(i18n.key)]);
  }
}
const refusals = ['wireRequests.runEnd.sendPrepWaiting', 'wireRequests.runEnd.sendEngineUpdateWaiting',
  'wireRequests.runEnd.sendAdminWaiting', 'wireWork.request.sendChildrenWaiting', 'wireRequests.runEnd.sendFolderWaiting'];
for (let mask = 0; mask < 16; mask++) {
  const [prep, engineUpdate, admin, children] = bits(mask, 4);
  const error = M.waitingSendRefusal({ prep, engineUpdate, admin: admin ? 'sync' : '', children });
  add('refusal', [prep, engineUpdate, admin, children], refusals.indexOf(error.i18n.key));
}

function notes(activity, hasBlocks, hasActivity) {
  const parsed = { body: 'answer', report: hasBlocks ? 'final' : undefined, suggestions: [], memory: [] };
  M.resetNotes();
  const result = M.withNoteBlocks(parsed, hasActivity ? activity : undefined);
  const source = item => item.kind === 'note' ? item.detail ?? item.title : '';
  const indices = M.notesSeen().map(text => activity.findIndex(item => source(item) === text));
  const chosen = result === parsed ? -1 : indices.at(-1);
  assert.equal(result.body, parsed.body);
  add('notes', [hasBlocks, hasActivity, activity.map(item => item.kind === 'note'),
    activity.map(item => item.detail !== undefined), activity.map(item => item.detail ?? ''),
    activity.map(item => item.title), activity.length], chosen + '/' + indices.join(','));
}
notes([
  { kind: 'note', title: '0 LAIR_REPORT' },
  { kind: 'note', title: '1 LAIR_SUGGEST', detail: '' },
  { kind: 'note', title: '2 LAIR_ ignored' },
  { kind: 'tool', title: '3 LAIR_MEMORY' },
], false, true);

const messages = ['', 'PROMPT IS TOO LONG', 'Exceeds the Context', 'exceeds the AVAILABLE context',
  'TOO MANY TOKENS', 'context LENGTH exceeded', 'Context WINDOW exceeded', 'context window exceeded OUTput',
  'AUTOcompact is THRASHING tool OUTPUT', 'K 📎 too many tokenſ', 'exceeds the  available context',
  '한글 prompt is too long', 'CONTEXT WINDOW EXCEEDED; output', 'context window exceeded; outpuT'];
for (const text of messages) {
  for (const cw of [false, true]) {
    const failure = cw ? 'context-window' : 'other';
    add('overflow', [cw, text], M.isLocalInputOverflow(failure, text));
    for (let mask = 0; mask < 32; mask++) {
      const [unknown, abort, hasWire, engine, local] = bits(mask, 5);
      const error = unknown ? new M.errors.ExecutionUnknownError(text)
        : engine ? new M.errors.EngineFailure(text) : new Error(text);
      if (abort) error.name = 'AbortError';
      if (hasWire) error.i18n = wiring('new');
      error.failure = failure;
      const hasCause = random(3) === 0;
      if (hasCause) error.cause = 'given';
      const turn = { reply: 'answer', errorI18n: wiring('old'), failureCause: 'old' };
      M.settleTurnFailure(turn, error, local);
      const status = ['unknown', 'interrupted', 'failed'].indexOf(turn.status);
      assert.equal(turn.progressI18n.key, 'wireWork.progress.' + turn.status);
      add('settle', [unknown, abort, hasWire, engine && !unknown, hasCause, local, cw, text],
        [status, Number(Object.hasOwn(turn, 'errorI18n')), ['old', 'given', 'local-input'].indexOf(turn.failureCause)]);
    }
  }
}

function chain(next, start, useRecovery) {
  let head = -1;
  const turns = next.map((id, i) => ({
    id: 't' + i, status: 'completed', delivery: [{}],
    // deliveryOnly reads the prompt of the actual head before the host is asked about the ID.
    get prompt() { head = i; return 'human'; },
    ...(useRecovery ? { recovery: { origin: id }, autoContinue: { of: 'shadowed' } } : { autoContinue: { of: id } }),
  }));
  let asked;
  assert.equal(M.autoOrigin(turns[start], turns, id => { asked = id; return true; }), 'schedule');
  assert(head >= 0);
  add('chain', [turns.map(turn => turn.id), next, start], 2 * head + Number(asked !== turns[head].id));
}
for (const next of [[''], ['t0'], ['t1', 't0'], ['t1', 't2', 't1'], ['t1', 'absent'], ['t1', '']]) {
  chain(next, 0, true);
  chain(next, 0, false);
}
function steer(steers) {
  const turn = { id: 't', status: 'completed', prompt: '', steers };
  add('steer', [steers.map(s => s.delivery?.length ?? 0), steers.map(s => s.status === 'sending'),
    steers.map(s => s.sentFrom?.via === 'ai')], M.autoOrigin(turn, [turn], () => true) === undefined);
}
steer([]);
steer([{ delivery: [] }]);
for (let mask = 0; mask < 64; mask++) {
  const [completed, plan, humanTurn, humanHead, viaAI, delivery] = bits(mask, 6);
  const head = { id: 'h', prompt: '', steers: humanHead ? [{}] : [],
    sentFrom: viaAI ? { via: 'ai' } : undefined, delivery: delivery ? [{}] : undefined };
  const turn = { id: 't', status: completed ? 'completed' : 'failed', prompt: '',
    recovery: { origin: head.id }, plan: plan ? { status: 'pending' } : undefined, steers: humanTurn ? [{}] : [] };
  let asked = false;
  const actual = M.autoOrigin(turn, [head, turn], id => { assert.equal(id, head.id); asked = true; return true; });
  add('origin', [completed, plan, humanTurn, humanHead, viaAI, M.deliveryOnly(head)],
    asked ? 3 : [undefined, 'ai', 'delivery'].indexOf(actual));
}
for (const [statusCode, status] of statuses.entries()) {
  for (let mask = 0; mask < 32; mask++) {
    const [plan, scheduled, line, error, i18n] = bits(mask, 5);
    const turn = { id: 't', status, prompt: 'user', reply: line ? 'hello' : '',
      plan: plan ? { status: 'pending' } : undefined, error: error ? (line ? 'failure' : '  ') : undefined,
      errorI18n: i18n ? wiring('error') : undefined };
    const actual = M.turnEndNotice(turn, [turn], () => scheduled);
    const kind = [undefined, 'result', 'unknown', 'failed'].indexOf(actual?.kind);
    const flags = Number(!!actual?.planPending) + 2 * Number(!!actual?.auto);
    const body = kind === 1 ? Number(actual.bodyI18n.key === 'wireWork.attention.finishedNotice')
      : kind === 3 ? ['wireWork.progress.failed', undefined, 'wireWork.attention.failedNotice'].indexOf(actual.bodyI18n?.key)
      : -1;
    const auto = M.autoOrigin(turn, [turn], () => scheduled) !== undefined;
    add('notice', [statusCode, plan, auto, line, error && line, error, i18n], [kind, flags, body]);
  }
}

const stateNames = ['pending', 'held', 'waiting'];
const date = '2026-12-05T01:00:00.000Z';
const dates = ['', '2026-12-05T00:59:59.999Z', date, '2026-12-05T01:00:00.001Z'];
const reasonKeys = [holdCodes[0], holdCodes[3], 'other'];
const reasons = ['', M.RECOVERY_HOLD_REASON, M.RECOVERY_FAILED_HOLD_REASON, 'other'];
function holds(queue, statusCode, completedAt) {
  const states = queue.map(item => stateNames.indexOf(item.state));
  const delivery = queue.map(item => !!item.delivery);
  const held = queue.map(item => item.heldFor ?? '');
  const codes = queue.map(item => reasonKeys.indexOf(item.heldReasonI18n?.key));
  const texts = queue.map(item => item.heldReason);
  add('after', [statusCode, completedAt, states, delivery, queue.map(item => item.createdAt)],
    M.queuedOnlyAfterEnd({ status: statuses[statusCode], completedAt }, queue));
  const released = structuredClone(queue);
  M.releaseHoldText({ queue: released }, 'h');
  add('release', [states, held, 'h', codes, texts], released.flatMap((item, i) =>
    item.heldReasonI18n?.key !== queue[i].heldReasonI18n?.key ? [i] : []));
  const recovered = structuredClone(queue);
  const changed = M.holdForRecovery({ queue: recovered }, 'h');
  const updated = recovered.flatMap((item, i) => item.heldFor !== queue[i].heldFor ? [i] : []);
  assert.equal(changed, updated.length !== 0);
  add('recover', [states, delivery, held, codes, texts], updated);
}
for (const createdAt of dates) {
  for (const heldReason of reasons) {
    holds([{ state: 'pending', createdAt, heldReason },
      { state: 'held', delivery: [{}], heldReason, createdAt },
      { state: 'held', heldFor: 'h', heldReason, createdAt }], 1, date);
  }
}
function plans(ids, target, pending, hasRecovery) {
  const turns = ids.map((id, i) => ({ id, plan: { status: pending[i] ? 'pending' : 'approved' } }));
  const next = { turns, recovery: hasRecovery ? { turnId: target, next: { origin: 'h' } } : undefined };
  const cancelled = M.cancelRecoveryIn(next);
  add('cancel', [hasRecovery, ids, target], cancelled ? turns.findIndex(turn => turn.recoveryEnd === 'cancelled') : -2);
  M.supersedePendingPlans(turns, target);
  add('supersede', [ids, pending, target], turns.flatMap((turn, i) => turn.plan.status === 'superseded' ? [i] : []));
}
plans(['a', 'b', 'a'], 'a', [true, true, true], true);
plans([], 'absent', [], true);

const origins = [
  undefined, { via: 'local' }, { via: 'local', scheduled: false }, { via: 'local', scheduled: true },
  { via: 'remote', deviceId: '1' }, { via: 'remote', deviceId: '2' },
  { via: 'remote', deviceId: '1', ai: { sessionTitle: 'A' } },
  { via: 'remote', deviceId: '1', ai: { sessionTitle: 'B' } },
  { via: 'ai', sessionId: 's', turnId: 't', chainId: 'c', chainCount: 1 },
  { via: 'ai', sessionId: 's', turnId: 't', chainId: 'c', chainCount: 2 },
];
const budgets = [undefined, { sessionId: 's', budgetId: 'b' }, { sessionId: 's', budgetId: 'b' },
  { sessionId: 'other', budgetId: 'b' }, { sessionId: 's', budgetId: 'other' }];
function equivalence(values, same) {
  return values.map(value => values.findIndex(other => same(value, other)));
}
const attachments = (count, prefix = '') => many(count, i => ({ id: prefix + i }));
function batch(queue, userFirst) {
  const selected = M.takeQueueBatch(queue, userFirst);
  add('batch', [queue.map(item => stateNames.indexOf(item.state)), queue.map(item => !!item.delivery),
    queue.map(item => !!(item.continuation || item.folderWait || item.execution || item.settingsTopic)),
    equivalence(queue.map(item => item.sentFrom), M.sameSentFrom), queue.map(item => !!item.aiWritten),
    equivalence(queue.map(item => item.budget), M.sameBudgetRef), queue.map(item => item.text.length),
    queue.map(item => item.attachments?.length ?? 0), userFirst], selected.map(item => queue.indexOf(item)));
}
function spec(items, receipts) {
  const files = items.flatMap(item => item.attachments ?? []);
  const value = M.queuedTurnSpec(items, receipts ? [{ hostId: 'h', requestId: 'r' }] : []);
  const fields = ['receiptRefs', 'sentFrom', 'aiWritten', 'execution', 'settingsTopic', 'mode', 'approvePlan', 'reviseOf'];
  const flags = fields.reduce((mask, name, i) => mask + (Object.hasOwn(value, name) ? 1 << i : 0), 0);
  const head = items[0];
  const firstUser = items.find(item => !item.delivery);
  add('spec', [items.map(item => !!item.delivery), items.map(item => item.aiWritten === true),
    receipts, !!firstUser?.sentFrom, !!head.execution, !!head.settingsTopic, !!head.folderWait,
    !!head.mode, !!head.planOf, !!head.reviseOf, files.map(file => file.id), items.map(item => item.text)],
    [items.findIndex(item => item.id === value.id), Number(!!value.aiWritten), flags,
      value.attachments.map(file => files.indexOf(file)).join(','), hex(value.text)].join(','));
}
const item = (text, files = 0) => ({ state: 'pending', text, attachments: attachments(files) });
for (const length of [49996, 49997, 49998, 49999, 50000, 50001]) {
  for (const count of [15, 16, 17]) {
    batch([item('a'.repeat(length), count), item('🙂', 1), item('')], false);
    batch([item('', count), item('a'.repeat(length)), item('')], true);
  }
}
for (const sentFrom of origins) {
  for (const other of origins) {
    batch([{ ...item('a'), sentFrom }, { ...item('b'), sentFrom: structuredClone(other) }], false);
  }
}
for (const budget of budgets) {
  for (const other of budgets) {
    batch([{ ...item('a'), budget }, { ...item('b'), budget: structuredClone(other) }], false);
  }
}
batch([{ ...item('d'), delivery: [{}], continuation: true }, item('human')], false);
batch([{ ...item('d'), delivery: [{}], continuation: true }, item('human')], true);
spec([{ id: 'd', text: '한글', delivery: [{}], attachments: attachments(2) },
  { id: 'u', text: '🙂', aiWritten: true, attachments: attachments(1), sentFrom: origins[1] }], true);

for (let i = 0; i < Number(randomCount); i++) {
  const n = random(12);
  notes(many(n, k => ({ kind: flag() ? 'note' : 'tool', title: 't' + k + pick([' LAIR_REPORT', ' LAIR_', ' plain']),
    detail: flag() ? 'd' + k + pick([' LAIR_SUGGEST', ' LAIR_MEMORY', ' LAIR_', ' plain']) : undefined })), flag(), flag());
  const links = many(n + 1, () => pick(['', 'missing', 't' + random(n + 1)]));
  chain(links, random(n + 1), flag());
  steer(many(n, () => ({ delivery: flag() ? [{}] : undefined, status: flag() ? 'sending' : undefined,
    sentFrom: flag() ? { via: 'ai' } : undefined })));
  holds(many(n, () => ({ state: pick(stateNames), createdAt: pick(dates), heldFor: pick(['', 'h', 'other']),
    heldReason: pick(reasons), heldReasonI18n: flag() ? wiring(pick(reasonKeys)) : undefined,
    delivery: flag() ? [{}] : undefined })), random(statuses.length), pick(dates));
  plans(many(n, () => pick(['a', 'b', 'c'])), pick(['a', 'missing']), many(n, flag), flag());
  const queue = many(n + 1, k => ({
    id: 'q' + k, state: pick(stateNames), text: pick(['', 'x', '한🙂', ' ', '\n']),
    delivery: flag() ? [{}] : undefined, sentFrom: pick(origins), aiWritten: flag(), budget: pick(budgets),
    continuation: random(8) === 0, folderWait: random(8) === 0, execution: random(8) === 0,
    settingsTopic: random(8) === 0, mode: flag() ? 'plan' : undefined, planOf: flag() ? 'p' : undefined,
    reviseOf: flag() ? 'r' : undefined, attachments: attachments(random(5), flag() ? 'a' : 'b'),
  }));
  batch(queue, flag());
  spec(queue, flag());
}
process.stdout.write(JSON.stringify(cases));
