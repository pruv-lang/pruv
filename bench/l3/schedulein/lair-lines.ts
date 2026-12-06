export const identifier = /^[a-f\d]{8}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{12}$/i;
export function fits(schema: v.GenericSchema, value: unknown): boolean {
  return v.is(schema, value);
}

// 스키마 조각은 모양 판정(fits)에만 쓴다. 반환 객체는 각 종류의 읽기 함수가 만든다.
export const idSchema = v.pipe(v.string(), v.regex(identifier));
export const PRECHECK_COMMAND_MAX = 2000;
export const TASK_EVENT_LIMITS = {
  webhookBodyMax: 256 * 1024,
  eventKeyMax: 200,
  deliverSessionMax: 200,
  needsMax: 20,
  needNameMax: 64,
  needLabelMax: 200,
  valueMax: 4000,
  eventsMax: 50,
} as const;
// 스크립트 명령 칸은 문자열인지만 보고 내용·대상 검사는 실행부가 한다.
const scheduleSaveSchema = v.object({ requestId: idSchema, id: v.optional(idSchema), taskForm: v.optional(v.literal(true)), command: v.optional(v.string()) });
const scheduleIdSchema = v.object({ id: idSchema });
// 예약 번호는 전체 uuid 나 목록에 보이는 앞 8자 이상(B-1103). 앞자리는 처리 함수가 하나로 풀고, 여럿이면 까닭을 담아 거절한다.
const scheduleRef = v.union([idSchema, v.pipe(v.string(), v.regex(/^[a-f\d][a-f\d-]{7,35}$/i))]);
const taskRefSchema = v.object({ id: scheduleRef });
const scheduleActionSchema = v.object({
  id: scheduleRef,
  action: v.picklist(['pause', 'resume', 'run', 'delete', 'seen']),
  requestId: v.optional(idSchema),
  eventKey: v.optional(v.pipe(v.string(), v.minLength(1), v.maxLength(300))),
});

const scheduleLocalLogSchema = v.object({ id: idSchema, offset: v.optional(v.pipe(v.number(), v.integer(), v.minValue(0))) });
const scheduleFinishSchema = v.object({ id: idSchema, note: v.optional(v.string()) });

export const SCHEDULES_INPUTS = {
  // 예약 요청(docs/notes/schedules-2026-10-04.md R7·R9). 알려진 칸만 남기고 문자열은 길이를 제한한다. 지난 시각 검사는 실행부가 한다.
  'schedule-save': r => {
    const parsed = v.safeParse(scheduleSaveSchema, r);
    if (!parsed.success) rejectField(r, parsed.issues[0]);
    const schedule = checkScheduleInput(r.schedule, 0);
    return { kind: 'schedule-save', requestId: r.requestId as string, ...(r.id !== undefined ? { id: r.id as string } : {}), schedule, ...(r.command !== undefined ? { command: r.command as string } : {}),
      ...(r.taskForm === true ? { taskForm: true as const } : {}) };
  },
  // 연결만 바꾸는 요청. 모양이 틀리면 checkScheduleChat 이 오류를 내고, 칸이 없으면(생략) 여기서는 거절한다.
  'schedule-link': r => {
    if (!fits(scheduleIdSchema, r)) return undefined;
    const chat = checkScheduleChat(r.chat);
    if (!chat) return undefined;
    return { kind: 'schedule-link', id: r.id as string, chat };
  },
  'schedule-precheck-get': r => {
    if (!fits(scheduleIdSchema, r)) return undefined;
    return { kind: 'schedule-precheck-get', id: r.id as string };
  },
  // 로컬 작업 실행·공백 기록 읽기. offset 은 앞 결과의 nextOffset(0 이상 정수)이다.
  'schedule-local-log': r => {
    if (!fits(scheduleLocalLogSchema, r)) return undefined;
    return { kind: 'schedule-local-log', id: r.id as string, ...(r.offset !== undefined ? { offset: r.offset as number } : {}) };
  },
  'schedule-action': r => {
    // 틀린 칸과 까닭을 오류에 싣는다(B-1103).
    const parsed = v.safeParse(scheduleActionSchema, r);
    if (!parsed.success) rejectInput(r, parsed.issues[0]);
    return { kind: 'schedule-action', id: r.id as string, action: r.action as 'pause' | 'resume' | 'run' | 'delete' | 'seen', ...(r.requestId !== undefined ? { requestId: r.requestId as string } : {}),
      ...(r.eventKey !== undefined ? { eventKey: r.eventKey as string } : {}) };
  },
  'schedule-list': () => ({ kind: 'schedule-list' }),
  // note 는 모델이 쓴 글이라 길이를 여기서 자르지 않고 처리 함수가 첫 줄 200자로 줄인다.
  'schedule-finish': r => {
    if (!fits(scheduleFinishSchema, r)) return undefined;
    return { kind: 'schedule-finish', id: r.id as string, ...(r.note !== undefined ? { note: r.note as string } : {}) };
  },
  'task-action-get': actionReader('task-action-get'),
  'task-action-set': actionReader('task-action-set'),
  'task-state-get': actionReader('task-state-get'),
  'task-state-detail-get': actionReader('task-state-detail-get'),
  'task-dry-run': actionReader('task-dry-run'),
  'task-dry-run-get': actionReader('task-dry-run-get'),
  'task-run-retry': actionReader('task-run-retry'),
  'task-resume': actionReader('task-resume'),
  'task-handoff-show': actionReader('task-handoff-show'),
  'task-shot-get': actionReader('task-shot-get'),
  'task-wait-answer': actionReader('task-wait-answer'),
  'task-export': actionReader('task-export'),
  'task-import': actionReader('task-import'),
  'task-webhook-info': actionReader('task-webhook-info'),
} satisfies InputReaders<ScheduleKind | TaskActionRequest['kind']>;

function actionReader<K extends TaskActionRequest['kind']>(kind: K) {
  return (raw: Readonly<Record<string, unknown>>): Extract<TaskActionRequest, { kind: K }> | undefined => {
    const request = readTaskActionRequest(raw);
    if (request?.kind === kind) return request as Extract<TaskActionRequest, { kind: K }>;
    return undefined;
  };
}

// 스크립트 작업 요청의 설정 범위는 처리 함수에서 검사한다.
const shortText = (max: number) => v.pipe(v.string(), v.maxLength(max));
// 2-A 연동 설정: 보낼 대화와 앞글, 연동 상한. 범위는 처리 함수가 본다.
const deliverSchema = v.object({ sessionId: shortText(TASK_EVENT_LIMITS.deliverSessionMax), prefix: v.optional(shortText(TASK_EVENT_LIMITS.valueMax + 200)) });
const chainSchema = v.object({ maxDepth: v.number(), maxPerRoot: v.number(), maxPerHour: v.number() });
// 칸을 생략하면 처리 함수가 저장된 값(없으면 기본값)을 쓴다(B-1103 일부만 바꾸기).
const actionSettingsSchema = v.object({
  command: v.optional(shortText(PRECHECK_COMMAND_MAX + 200)), idleSeconds: v.optional(v.number()), retryMax: v.optional(v.number()),
  retryDelaySeconds: v.optional(v.number()), aiDailyMax: v.optional(v.number()),
  // null 은 그 설정을 지운다(B-1103 감사 3).
  deliver: v.optional(v.nullable(deliverSchema)), chain: v.optional(v.nullable(chainSchema)),
});
const dryRunGetSchema = v.object({ id: scheduleRef, runId: idSchema });
const shotGetSchema = v.object({ id: scheduleRef, name: shortText(100) });
const retrySchema = v.object({ id: scheduleRef, eventId: v.optional(idSchema) });
const waitAnswerSchema = v.object({
  id: scheduleRef, eventId: idSchema,
  values: v.pipe(v.record(shortText(TASK_EVENT_LIMITS.needNameMax), shortText(TASK_EVENT_LIMITS.valueMax)), v.check(value => Object.keys(value).length <= TASK_EVENT_LIMITS.needsMax)),
});
/** 한 번에 옮기는 작업 수 상한(예약 상한과 같은 크기) */
const TRANSFER_MAX = 100;
const exportSchema = v.object({ ids: v.pipe(v.array(idSchema), v.minLength(1), v.maxLength(TRANSFER_MAX)) });
const needSchema = v.object({ name: shortText(TASK_EVENT_LIMITS.needNameMax), label: shortText(TASK_EVENT_LIMITS.needLabelMax) });
const exportItemSchema = v.object({
  ref: v.pipe(v.string(), v.minLength(1), v.maxLength(200)), name: shortText(200),
  definition: v.record(v.string(), v.unknown()),
  action: v.optional(v.object({
    command: shortText(PRECHECK_COMMAND_MAX + 200), idleSeconds: v.number(), retryMax: v.number(), retryDelaySeconds: v.number(), aiDailyMax: v.number(),
    deliver: v.optional(v.object({ prefix: v.optional(shortText(TASK_EVENT_LIMITS.valueMax + 200)) })), chain: v.optional(chainSchema),
  })),
  needs: v.pipe(v.array(needSchema), v.maxLength(TASK_EVENT_LIMITS.needsMax)),
});
const importSchema = v.object({
  bundle: v.object({ format: v.literal('lair-task-export'), version: v.literal(1), exportedAt: shortText(64), tasks: v.pipe(v.array(exportItemSchema), v.minLength(1), v.maxLength(TRANSFER_MAX)) }),
});
// 틀린 칸 이름이 settings. 으로 시작하게 감싼다.
const actionSetSchema = v.object({ settings: v.nullable(actionSettingsSchema) });

/** 칸 거절. 이 요청들은 명령 원문·주소를 담을 수 있어 받은 값 대신 종류와 길이만 싣는다. */
function rejectField(request: unknown, issue: v.BaseIssue<unknown>): never {
  rejectInput(request, { ...issue, received: describeReceived(issue.input) });
}

/** 가져오기 묶음의 거절. 항목 안의 칸이면 몇 번째 항목인지 알린다(검사 단계라 아직 만든 작업이 없다). */
function rejectImport(request: unknown, issue: v.BaseIssue<unknown>): never {
  const keys = issue.path?.map(item => item.key as string | number) ?? [];
  const index = keys[2];
  if (keys[1] !== 'tasks' || typeof index !== 'number') rejectField(request, issue);
  throw new WireError(wire('wireWork.schedule.importItemField', { index: index + 1, field: keys.slice(3).join('.') || '-', expected: issue.expected ?? '-', received: describeReceived(issue.input) }));
}

/** 행동 설정의 알려진 칸만 새 객체로 옮긴다. deliver·chain 의 null(지우기)은 그대로 옮긴다. */
function settingsOf(s: TaskActionSettingsPatch): TaskActionSettingsPatch {
  const keep = <K extends 'command' | 'idleSeconds' | 'retryMax' | 'retryDelaySeconds' | 'aiDailyMax'>(k: K) => (s[k] !== undefined ? { [k]: s[k] } : {});
  return { ...keep('command'), ...keep('idleSeconds'), ...keep('retryMax'), ...keep('retryDelaySeconds'), ...keep('aiDailyMax'),
    ...(s.deliver ? { deliver: { sessionId: s.deliver.sessionId, ...(s.deliver.prefix !== undefined ? { prefix: s.deliver.prefix } : {}) } } : s.deliver === null ? { deliver: null } : {}),
    ...(s.chain ? { chain: { maxDepth: s.chain.maxDepth, maxPerRoot: s.chain.maxPerRoot, maxPerHour: s.chain.maxPerHour } } : s.chain === null ? { chain: null } : {}) };
}

/** 묶음에서 알려진 칸만 새 객체로 옮긴다. 작업 정의는 가져올 때 예약 입력 검사(checkScheduleInput)를 거친다. */
function bundleOf(raw: TaskExportBundle): TaskExportBundle {
  return { format: raw.format, version: raw.version, exportedAt: raw.exportedAt, tasks: raw.tasks.map(item => {
    const action = item.action;
    return { ref: item.ref, name: item.name, definition: item.definition, needs: item.needs.map(need => ({ name: need.name, label: need.label })),
      ...(action ? { action: { command: action.command, idleSeconds: action.idleSeconds, retryMax: action.retryMax, retryDelaySeconds: action.retryDelaySeconds, aiDailyMax: action.aiDailyMax,
        ...(action.deliver ? { deliver: action.deliver.prefix !== undefined ? { prefix: action.deliver.prefix } : {} } : {}),
        ...(action.chain ? { chain: { maxDepth: action.chain.maxDepth, maxPerRoot: action.chain.maxPerRoot, maxPerHour: action.chain.maxPerHour } } : {}) } } : {}) };
  }) };
}

/** 스크립트 작업 요청에서 알려진 입력 칸만 읽는다. */
function readTaskActionRequest(r: Readonly<Record<string, unknown>>): TaskActionRequest | undefined {
  // 모르는 kind 는 default 로 거절한다.
  const kind = r.kind as TaskActionRequest['kind'];
  // 옮기기 두 요청은 작업 번호 하나에 매이지 않는다.
  if (kind === 'task-export') return fits(exportSchema, r) ? { kind, ids: [...(r.ids as string[])] } : undefined;
  if (kind === 'task-import') {
    const parsed = v.safeParse(importSchema, r);
    if (!parsed.success) rejectImport(r, parsed.issues[0]);
    return { kind, bundle: bundleOf(r.bundle as TaskExportBundle) };
  }
  // 작업 번호도 예약 조작처럼 앞자리를 받고, 틀리면 까닭을 싣는다(B-1103).
  const ref = v.safeParse(taskRefSchema, r);
  if (!ref.success) rejectInput(r, ref.issues[0]);
  const id = r.id as string;
  switch (kind) {
    case 'task-action-get': case 'task-state-get': case 'task-state-detail-get': case 'task-dry-run': case 'task-resume': case 'task-handoff-show': case 'task-webhook-info':
      return { kind, id };
    case 'task-shot-get': {
      if (!fits(shotGetSchema, r)) return undefined;
      return { kind, id, name: r.name as string };
    }
    case 'task-run-retry': {
      if (!fits(retrySchema, r)) return undefined;
      return { kind, id, ...(typeof r.eventId === 'string' ? { eventId: r.eventId } : {}) };
    }
    case 'task-dry-run-get': {
      if (!fits(dryRunGetSchema, r)) return undefined;
      return { kind, id, runId: r.runId as string };
    }
    case 'task-action-set': {
      const parsed = v.safeParse(actionSetSchema, r);
      if (!parsed.success) rejectField(r, parsed.issues[0]);
      const s = r.settings as TaskActionSettingsPatch | null;
      return { kind, id, settings: s === null ? null : settingsOf(s) };
    }
    case 'task-wait-answer': {
      if (!fits(waitAnswerSchema, r)) return undefined;
      return { kind, id, eventId: r.eventId as string, values: { ...(r.values as Record<string, string>) } };
    }
    default: return undefined;
  }
}
