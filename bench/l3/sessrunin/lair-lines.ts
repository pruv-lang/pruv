export const identifier = /^[a-f\d]{8}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{12}$/i;
export const REQUEST_MODES: readonly RequestMode[] = ['research', 'plan', 'execute'];
export const BROWSER_ORIGIN_SCOPES = ['once', 'project', 'project-all'] as const;
export const BUDGET_SIZES = [1, 2, 4, 8, 'unlimited'] as const;
export const ATTACHMENTS_PER_REQUEST = 16;
const ID = /^acc_[a-f\d]{16}$/;
export function validAccountId(value: unknown): value is string { return typeof value === 'string' && ID.test(value); }
export const validId =(id: unknown) => typeof id === 'string' && identifier.test(id);
export const BY_MAX = 80;
export const TEXT_MAX = 50_000;
export const FILE_PATH_MAX = 4096;
export function fits(schema: v.GenericSchema, value: unknown): boolean {
  return v.is(schema, value);
}
export const idSchema = v.pipe(v.string(), v.regex(identifier));
export const sessionSchema = v.object({ sessionId: idSchema });
export const modeSchema = v.custom<RequestMode>(value => REQUEST_MODES.includes(value as RequestMode));
export const RESTART_DOCUMENT_LIMIT = 120;
const sessionRequestSchema = v.object({ sessionId: idSchema, requestId: idSchema });
const sessionTurnSchema = v.object({ sessionId: idSchema, turnId: idSchema });

// 보낼 글 칸이 공유하는 조각. 배열 칸은 v.array 로 항목을 읽지 않는다. 희소 배열의 구멍을 every 가 건너뛰는 지금 동작을 지킨다(길이 → 항목 순서).
const draftRevisionSchema = v.optional(v.custom<number>(value => typeof value === 'number' && Number.isSafeInteger(value) && value >= 0));
const attachmentIdsSchema = v.optional(v.custom<string[]>(value => Array.isArray(value) && value.length <= ATTACHMENTS_PER_REQUEST
  && value.every(validId) && new Set(value).size === value.length));
function textFits(r: Readonly<Record<string, unknown>>): boolean {
  return typeof r.text === 'string' && (r.text.trim().length > 0 || (Array.isArray(r.attachmentIds) && r.attachmentIds.length > 0))
    && r.text.length <= TEXT_MAX;
}

const sendSchema = v.object({
  sessionId: idSchema,
  requestId: idSchema,
  mode: v.optional(modeSchema),
  planRevision: v.optional(idSchema),
  draftRevision: draftRevisionSchema,
  preparedRequestId: v.optional(idSchema),
  attachmentIds: attachmentIdsSchema,
  budgetSize: v.optional(v.picklist(BUDGET_SIZES)),
  omitMissingFolders: v.optional(v.literal(true)),
});
// prepare-send·request-receipt 는 sessionId·requestId(sessionRequestSchema) 뒤 각자 칸만 본다.
const prepareSendSchema = v.object({ draftRevision: draftRevisionSchema, attachmentIds: attachmentIdsSchema });
const requestReceiptSchema = v.object({ expectedContentHash: v.optional(v.pipe(v.string(), v.regex(/^[a-f\d]{64}$/i))) });
const requestIdsSchema = v.object({
  sessionId: idSchema,
  requestIds: v.custom<string[]>(value => Array.isArray(value) && value.length >= 1 && value.length <= 100 && value.every(validId)),
});
const sessionTurnRequestSchema = v.object({ sessionId: idSchema, turnId: idSchema, requestId: idSchema });
const respondApprovalSchema = v.object({
  sessionId: idSchema,
  turnId: idSchema,
  attemptId: idSchema,
  approvalId: idSchema,
  decision: v.picklist(['accept', 'decline', 'cancel']),
  scope: v.optional(v.picklist(BROWSER_ORIGIN_SCOPES)),
  content: v.optional(v.custom<object>(value => typeof value === 'object' && value !== null && !Array.isArray(value)
    && Object.keys(value).length <= 50 && JSON.stringify(value).length <= 256 * 1024)),
  answers: v.optional(v.custom<object>(value => typeof value === 'object' && value !== null && !Array.isArray(value)
    && Object.entries(value).length <= 4 && Object.entries(value).every(([key, item]) => key.length <= 2000 && typeof item === 'string' && item.length <= 4000))),
  remember: v.optional(v.literal(true)),
  allowFor: v.optional(v.literal('session')),
  handoff: v.optional(v.literal('agent')),
  raiseToFull: v.optional(v.literal(true)),
  by: v.optional(v.pipe(v.string(), v.maxLength(BY_MAX))),
  byDevice: v.optional(idSchema),
  byFrom: v.optional(v.picklist(['local', 'device'])),
});
const continueWithAccountSchema = v.object({
  sessionId: idSchema,
  turnId: idSchema,
  account: v.custom<string | null>(value => value === null || validAccountId(value)),
});
const restartSessionSchema = v.object({
  sessionId: idSchema,
  requestId: idSchema,
  documents: v.custom<string[]>(value => Array.isArray(value) && value.length <= RESTART_DOCUMENT_LIMIT
    && value.every(path => typeof path === 'string' && path.length <= FILE_PATH_MAX && isAbsolute(path))),
  afterTurnId: v.optional(idSchema),
  askId: v.optional(idSchema),
  sendNext: v.optional(v.boolean()),
});
const compactSchema = v.object({ sessionId: idSchema, requestId: idSchema, draftRevision: draftRevisionSchema });
const terminalSignalSchema = v.object({ sessionId: idSchema, signal: v.picklist(['input', 'done', 'asking']) });
const removeAttachmentSchema = v.object({ sessionId: idSchema, attachmentId: idSchema });
const sendCancelSchema = v.object({ sessionId: idSchema, turnId: idSchema, steerId: v.optional(idSchema) });
// 설정 주제 번호는 짧은 식별자(소문자·숫자·붙임표)만 받는다.
const settingsTopicStartSchema = v.object({ sessionId: idSchema, requestId: idSchema, topic: v.pipe(v.string(), v.regex(/^[a-z][a-z0-9-]{0,39}$/)),
  text: v.pipe(v.string(), v.minLength(1), v.maxLength(TEXT_MAX)) });
export const SESSION_RUN_INPUTS = {
  'send': r => {
    if (!fits(sendSchema, r)) return undefined;
    if (r.preparedRequestId !== undefined && r.preparedRequestId !== r.requestId) return undefined;
    if (!textFits(r)) return undefined;
    return r as unknown as Extract<AppRequest, { kind: 'send' }>;
  },
  'prepare-send': r => {
    if (!fits(sessionRequestSchema, r)) return undefined;
    if (!fits(prepareSendSchema, r)) return undefined;
    if (!textFits(r)) return undefined;
    return r as unknown as Extract<AppRequest, { kind: 'prepare-send' }>;
  },
  'request-receipt': r => {
    if (!fits(sessionRequestSchema, r)) return undefined;
    if (!fits(requestReceiptSchema, r)) return undefined;
    return r as unknown as Extract<AppRequest, { kind: 'request-receipt' }>;
  },
  'list-prepared': r => {
    if (!fits(sessionSchema, r)) return undefined;
    return r as unknown as Extract<AppRequest, { kind: 'list-prepared' }>;
  },
  'list-prepared-all': () => ({ kind: 'list-prepared-all' }),
  'discard-prepared': r => {
    if (!fits(requestIdsSchema, r)) return undefined;
    return { kind: r.kind, sessionId: r.sessionId as string, requestIds: [...new Set(r.requestIds as string[])] } as Extract<AppRequest, { kind: 'discard-prepared' }>;
  },
  'dismiss-prepared': r => {
    if (!fits(requestIdsSchema, r)) return undefined;
    return { kind: r.kind, sessionId: r.sessionId as string, requestIds: [...new Set(r.requestIds as string[])] } as Extract<AppRequest, { kind: 'dismiss-prepared' }>;
  },
  'repeat-turn': r => {
    if (!fits(sessionTurnRequestSchema, r)) return undefined;
    return { kind: 'repeat-turn', sessionId: r.sessionId as string, turnId: r.turnId as string, requestId: r.requestId as string };
  },
  'respond-approval': r => {
    if (!fits(respondApprovalSchema, r)) return undefined;
    // 전체 허용으로 올리기는 이번만 허용(accept) 하나만 받는다. 다른 선택 칸이 함께 오면 거절한다.
    if (r.raiseToFull !== undefined && (r.decision !== 'accept'
      || [r.allowFor, r.scope, r.remember, r.handoff, r.answers, r.content].some(item => item !== undefined))) return undefined;
    return r as unknown as Extract<AppRequest, { kind: 'respond-approval' }>;
  },
  'stop': r => {
    if (!fits(sessionSchema, r)) return undefined;
    return r as unknown as Extract<AppRequest, { kind: 'stop' }>;
  },
  'retry-save': r => r as unknown as Extract<AppRequest, { kind: 'retry-save' }>,
  'resolve-unknown': r => {
    if (!fits(sessionTurnSchema, r)) return undefined;
    return { kind: 'resolve-unknown', sessionId: r.sessionId as string, turnId: r.turnId as string };
  },
  'recovery-now': r => {
    if (!fits(sessionTurnSchema, r)) return undefined;
    return { kind: r.kind as 'recovery-now', sessionId: r.sessionId as string, turnId: r.turnId as string };
  },
  'recovery-cancel': r => {
    if (!fits(sessionTurnSchema, r)) return undefined;
    return { kind: r.kind as 'recovery-cancel', sessionId: r.sessionId as string, turnId: r.turnId as string };
  },
  // 이어 가기 동작은 resolve-unknown·send 처럼 받는다(docs/notes/failover-impl-2026-10-05.md R10).
  'continue-with-account': r => {
    if (!fits(continueWithAccountSchema, r)) return undefined;
    return { kind: 'continue-with-account', sessionId: r.sessionId as string, turnId: r.turnId as string, account: r.account as string | null };
  },
  // 문서는 120개까지다. 넘치면 조용히 자르지 않고 거절한다(docs/notes/restart-continue-2026-10-02.md D5).
  'restart-session': r => {
    if (Array.isArray(r.documents) && r.documents.length > RESTART_DOCUMENT_LIMIT) {
      throw new WireError(wire('wireWork.request.restartDocLimit', { limit: RESTART_DOCUMENT_LIMIT }), `새로 시작에 넘길 문서는 ${RESTART_DOCUMENT_LIMIT}개까지야. 줄여서 다시 골라 줘.`);
    }
    if (!fits(restartSessionSchema, r)) return undefined;
    return { kind: 'restart-session', sessionId: r.sessionId as string, requestId: r.requestId as string, documents: r.documents as string[],
      ...(r.afterTurnId !== undefined ? { afterTurnId: r.afterTurnId as string } : {}), ...(r.askId !== undefined ? { askId: r.askId as string } : {}),
      ...(r.sendNext !== undefined ? { sendNext: r.sendNext as boolean } : {}) };
  },
  'summarize-handoff': r => {
    if (!fits(sessionRequestSchema, r)) return undefined;
    return { kind: 'summarize-handoff', sessionId: r.sessionId as string, requestId: r.requestId as string };
  },
  'compact': r => {
    if (!fits(compactSchema, r)) return undefined;
    return { kind: 'compact', sessionId: r.sessionId as string, requestId: r.requestId as string,
      ...(r.draftRevision !== undefined ? { draftRevision: r.draftRevision as number } : {}) };
  },
  'terminal-signal': r => {
    if (!fits(terminalSignalSchema, r)) return undefined;
    return { kind: 'terminal-signal', sessionId: r.sessionId as string, signal: r.signal as 'input' | 'done' | 'asking' };
  },
  'remove-attachment': r => {
    if (!fits(removeAttachmentSchema, r)) return undefined;
    return r as unknown as Extract<AppRequest, { kind: 'remove-attachment' }>;
  },
  'send-cancel': r => {
    if (!fits(sendCancelSchema, r)) return undefined;
    return { kind: 'send-cancel', sessionId: r.sessionId as string, turnId: r.turnId as string, ...(r.steerId !== undefined ? { steerId: r.steerId as string } : {}) };
  },
  'settings-topic-start': r => {
    if (!fits(settingsTopicStartSchema, r)) return undefined;
    if ((r.text as string).trim().length === 0) return undefined;
    return { kind: 'settings-topic-start', sessionId: r.sessionId as string, requestId: r.requestId as string, topic: r.topic as string, text: r.text as string };
  },
  'settings-topics-close': r => {
    if (!fits(sessionSchema, r)) return undefined;
    return { kind: 'settings-topics-close', sessionId: r.sessionId as string };
  },
} satisfies InputReaders<SessionRunInputKind>;
