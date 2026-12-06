export const identifier = /^[a-f\d]{8}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{12}$/i;
export const FILE_PATH_MAX = 4096;
export function fits(schema: v.GenericSchema, value: unknown): boolean {
  return v.is(schema, value);
}

// 스키마 조각은 모양 판정(fits)에만 쓴다. 반환 객체는 각 종류의 읽기 함수가 만든다.
export const idSchema = v.pipe(v.string(), v.regex(identifier));
export const filePathOrEmptySchema = v.pipe(v.string(), v.maxLength(FILE_PATH_MAX));
export const ROLE_IDS = ['research', 'design', 'implement', 'verify', 'review', 'chores', 'debate', 'docs', 'translate'] as const;
type DelegationInputKind = 'stop-delegation' | 'delegation-approval' | 'delegation-retry' | 'delegation-release' | 'delegate-direct' | 'delegation-view'
  | 'delegation-change' | 'delegation-steer-text';

const delegationRefSchema = v.object({ sessionId: idSchema, delegationId: idSchema });
const delegationApprovalSchema = v.object({
  sessionId: idSchema,
  delegationId: idSchema,
  approvalId: idSchema,
  decision: v.picklist(['accept', 'decline']),
});
// 모양만 거른다. 대상·역할·모드·폴더·제한 시간의 내용 검사는 위임 도구와 같은 함수(startDelegation)가 한다.
const delegateDirectSchema = v.object({
  sessionId: idSchema,
  clientRequestId: idSchema,
  task: v.pipe(v.string(), v.maxLength(20_000)),
  role: v.optional(v.picklist(ROLE_IDS)),
  mode: v.optional(v.string()),
  folder: v.optional(filePathOrEmptySchema),
  continue: v.optional(v.string()),
  timeoutMinutes: v.optional(v.number()),
});
const delegationViewSchema = v.object({
  action: v.literal('apply'),
  sessionId: idSchema,
  delegationId: idSchema,
  attemptId: idSchema,
  skipConflicts: v.optional(v.boolean()),
});
const changeApplySchema = v.object({
  attemptId: idSchema,
  version: v.pipe(v.string(), v.minLength(1), v.maxLength(200)),
  skipConflicts: v.optional(v.boolean()),
});
const attemptSchema = v.object({ attemptId: idSchema });
const steerTextSchema = v.object({ sessionId: idSchema, turnId: idSchema, steerId: idSchema });

export const DELEGATION_INPUTS = {
  'stop-delegation': r => {
    if (!fits(delegationRefSchema, r)) return undefined;
    return { kind: 'stop-delegation', sessionId: r.sessionId as string, delegationId: r.delegationId as string };
  },
  'delegation-approval': r => {
    if (!fits(delegationApprovalSchema, r)) return undefined;
    return { kind: 'delegation-approval', sessionId: r.sessionId as string, delegationId: r.delegationId as string, approvalId: r.approvalId as string, decision: r.decision as 'accept' | 'decline' };
  },
  'delegation-retry': r => {
    if (!fits(delegationRefSchema, r)) return undefined;
    return { kind: 'delegation-retry', sessionId: r.sessionId as string, delegationId: r.delegationId as string };
  },
  'delegation-release': r => {
    if (!fits(delegationRefSchema, r)) return undefined;
    return { kind: 'delegation-release', sessionId: r.sessionId as string, delegationId: r.delegationId as string };
  },
  // 직접 위임: 모양이 틀리면 대화 언어도 읽지 않는다.
  'delegate-direct': (r, input) => {
    const parsed = v.safeParse(delegateDirectSchema, r);
    if (!parsed.success) rejectInput(r, parsed.issues[0]);
    const target = parseDelegateTarget(r.target, input.textLanguageOf(r.sessionId as string), input.engineEnabled());
    if (target.error) throw target.errorI18n ? new WireError(target.errorI18n, target.error, target.errorCode) : new Error(target.error);
    return { kind: 'delegate-direct', sessionId: r.sessionId as string, clientRequestId: r.clientRequestId as string, task: r.task as string,
      ...(target.target ? { target: target.target } : {}), ...(r.role !== undefined ? { role: r.role as RoleId } : {}), ...(r.mode !== undefined ? { mode: r.mode as WorkerMode } : {}),
      ...(r.folder !== undefined ? { folder: r.folder as string } : {}), ...(r.continue !== undefined ? { continue: r.continue as string } : {}), ...(r.timeoutMinutes !== undefined ? { timeoutMinutes: r.timeoutMinutes as number } : {}) };
  },
  // 쓰기 위임 후보 적용 미리보기·적용·되돌리기·모두 버리기(docs/notes/write-subtasks-2026-10-04.md P5·P6)
  'delegation-view': r => {
    if (!fits(delegationViewSchema, r)) return undefined;
    return { kind: 'delegation-view', action: 'apply', sessionId: r.sessionId as string, delegationId: r.delegationId as string, attemptId: r.attemptId as string,
      ...(r.skipConflicts === true ? { skipConflicts: true } : {}) };
  },
  'delegation-change': r => {
    if (!fits(delegationRefSchema, r)) return undefined;
    if (r.action === 'apply' && fits(changeApplySchema, r)) {
      return { kind: 'delegation-change', action: 'apply', sessionId: r.sessionId as string, delegationId: r.delegationId as string, attemptId: r.attemptId as string, version: r.version as string,
        ...(r.skipConflicts === true ? { skipConflicts: true } : {}) };
    }
    if (r.action === 'undo') return { kind: 'delegation-change', action: r.action, sessionId: r.sessionId as string, delegationId: r.delegationId as string };
    if (r.action === 'discard' || r.action === 'cancel-schedule') return { kind: 'delegation-change', action: r.action, sessionId: r.sessionId as string, delegationId: r.delegationId as string };
    if (r.action === 'schedule-apply' && fits(attemptSchema, r)) return { kind: 'delegation-change', action: 'schedule-apply', sessionId: r.sessionId as string, delegationId: r.delegationId as string, attemptId: r.attemptId as string };
    return undefined;
  },
  // 추가 지시 하나로 실제 보낸 위임 결과 글 읽기(화면 "넘긴 내용 보기", delegation-bundle1 D7)
  'delegation-steer-text': r => {
    if (!fits(steerTextSchema, r)) return undefined;
    return { kind: 'delegation-steer-text', sessionId: r.sessionId as string, turnId: r.turnId as string, steerId: r.steerId as string };
  },
} satisfies InputReaders<DelegationInputKind>;
