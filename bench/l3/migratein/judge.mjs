import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { isAbsolute, join } from 'node:path';
import { isDeepStrictEqual } from 'node:util';

// Exact source lines from Lair b7af0679, in dependency order.
const pinned = [
  [
    "src/shared/input-limits.ts",
    [
      [
        3,
        [
          "export const PATH_MAX = 8192;"
        ]
      ]
    ]
  ],
  [
    "src/shared/contracts.ts",
    [
      [
        472,
        [
          "export const ENGINE_IDS: readonly EngineId[] = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];"
        ]
      ]
    ]
  ],
  [
    "src/shared/requests/migrate.ts",
    [
      [
        320,
        [
          "export const MIGRATE_RUN_LIMITS = {",
          "  rows: 200, threadsPerRow: 100, rulesKeys: 60,",
          "  /** 기억 옮기기(M10): 한 번에 저장하는 항목 수, 붙여넣기 글 상한(글자 수), 한 번에 내는 후보 수(나누기·목록이 같이 쓴다) */",
          "  memoryItems: 60, memoryPaste: 256 * 1024, memoryCandidates: 200,",
          "} as const;"
        ]
      ],
      [
        336,
        [
          "export const MIGRATE_SUGGEST_ADD_MAX = 10;"
        ]
      ],
      [
        697,
        [
          "export const MEMORY_PASTE_APPS = ['chatgpt', 'claude', 'gemini', 'copilot', 'perplexity', 'other'] as const;"
        ]
      ]
    ]
  ],
  [
    "src/shared/requests/migrate-archive.ts",
    [
      [
        14,
        [
          "export const ARCHIVE_IMPORT_LIMIT = 1000;"
        ]
      ]
    ]
  ],
  [
    "src/backend/requests/common.ts",
    [
      [
        71,
        [
          "export const identifier = /^[a-f\\d]{8}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{12}$/i;"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/common.ts",
    [
      [
        89,
        [
          "export function fits(schema: v.GenericSchema, value: unknown): boolean {",
          "  return v.is(schema, value);",
          "}"
        ]
      ],
      [
        94,
        [
          "export const idSchema = v.pipe(v.string(), v.regex(identifier));"
        ]
      ],
      [
        96,
        [
          "export const sessionSchema = v.object({ sessionId: idSchema });"
        ]
      ],
      [
        100,
        [
          "export const engineSchema = v.picklist(ENGINE_IDS);",
          "export const accountSchema = v.custom<string>(validAccountId);"
        ]
      ],
      [
        103,
        [
          "export const absolutePathSchema = v.custom<string>(value => typeof value === 'string' && value.length <= PATH_MAX && isAbsolute(value));"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/mcp.ts",
    [
      [
        43,
        [
          "export const mcpImportKeysSchema = v.custom<string[]>(value => Array.isArray(value) && value.length >= 1 && value.length <= 64",
          "  && value.every(key => typeof key === 'string' && key.length >= 1 && key.length <= 1200));"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/migrate.ts",
    [
      [
        17,
        [
          "const scanIdSchema = v.pipe(v.string(), v.minLength(1), v.maxLength(64));",
          "const rowIdSchema = v.pipe(v.string(), v.minLength(1), v.maxLength(32));",
          "const offsetSchema = v.pipe(v.number(), v.integer(), v.minValue(0));",
          "const idOnlySchema = v.object({ id: scanIdSchema });",
          "const readSchema = v.object({ id: scanIdSchema, offset: offsetSchema });",
          "const threadsSchema = v.object({ id: scanIdSchema, rowId: rowIdSchema, offset: v.optional(offsetSchema) });",
          "const ruleSchema = v.object({ id: scanIdSchema, rowId: rowIdSchema, key: v.pipe(v.string(), v.minLength(1), v.maxLength(64)), offset: v.optional(offsetSchema) });",
          "const firstWorkSchema =v.object({ id: scanIdSchema, rowId: rowIdSchema });",
          "const runIdSchema = v.object({ runId: scanIdSchema });",
          "const runReadSchema = v.object({ runId: scanIdSchema, offset: offsetSchema });",
          "const historySchema = v.object({ offset: offsetSchema });",
          "const threadSchema = v.object({ source: v.pipe(v.string(), v.minLength(1), v.maxLength(128)), thread: v.pipe(v.string(), v.minLength(1), v.maxLength(256)) });",
          "const rowSchema = v.object({ rowId: rowIdSchema, threads: v.optional(v.pipe(v.array(threadSchema), v.maxLength(MIGRATE_RUN_LIMITS.threadsPerRow))) });",
          "const mcpImportSchema = v.object({ id: scanIdSchema, rowId: rowIdSchema, keys: mcpImportKeysSchema });",
          "// 규칙 옮기기(M9): 후보 키는 `kind:상대경로:도장`이라 길이만 본다(맞는 키인지는 처리 함수가 다시 훑어 본다). 한 번에 60개까지, 공통 규칙 적용 엔진은 claude·codex 뿐이다",
          "const ruleKeySchema = v.pipe(v.string(), v.minLength(1), v.maxLength(1200));",
          "const rulesPreviewSchema = v.object({ id: scanIdSchema, rowId: rowIdSchema, key: ruleKeySchema });",
          "const rulesApplySchema = v.object({",
          "  id: scanIdSchema, rowId: rowIdSchema, keys: v.pipe(v.array(ruleKeySchema), v.minLength(1), v.maxLength(MIGRATE_RUN_LIMITS.rulesKeys)),",
          "  commonEngines: v.optional(v.pipe(v.array(v.picklist(['claude', 'codex'])), v.maxLength(2))),",
          "});",
          "// 기억 옮기기(M10): 후보 키는 `tool 또는 app:표시 경로:도장`이라 길이만 본다(맞는 키인지는 처리 함수가 다시 읽어 본다). 붙여넣기 글은 글자 수로 상한을 건다",
          "const memoryAppSchema = v.picklist(MEMORY_PASTE_APPS);",
          "const memoryTextSchema = v.pipe(v.string(), v.maxLength(MIGRATE_RUN_LIMITS.memoryPaste));",
          "const memoryScanSchema = v.object({ id: scanIdSchema, rowId: rowIdSchema, offset: v.optional(offsetSchema) });",
          "const memoryPasteSchema = v.object({ app: memoryAppSchema, text: memoryTextSchema, offset: v.optional(offsetSchema) });",
          "const memoryItemSchema = v.object({",
          "  key: v.pipe(v.string(), v.minLength(1), v.maxLength(1200)), scope: v.picklist(['global', 'project']), projectId: v.optional(v.pipe(v.string(), v.minLength(1), v.maxLength(80))),",
          "  text: v.optional(v.pipe(v.string(), v.maxLength(20_000))), confirmSensitive: v.optional(v.boolean()),",
          "});",
          "const memorySourceSchema = v.union([",
          "  v.object({ kind: v.literal('row'), id: scanIdSchema, rowId: rowIdSchema }),",
          "  v.object({ kind: v.literal('paste'), app: memoryAppSchema, text: memoryTextSchema }),",
          "]);",
          "const memoryApplySchema = v.object({ source: memorySourceSchema, items: v.pipe(v.array(memoryItemSchema), v.minLength(1), v.maxLength(MIGRATE_RUN_LIMITS.memoryItems)) });",
          "// 보관함(M13): 넣은 파일·보관 대화 번호는 불투명 글자·정수라 모양만 본다(있는 번호인지는 처리 함수가 본다). 경로는 절대 경로 1~1,000개",
          "const archiveSourceIdSchema = v.pipe(v.string(), v.minLength(1), v.maxLength(64));",
          "const archiveOffsetSchema = v.object({ offset: v.optional(offsetSchema) });",
          "const archiveConversationsSchema = v.object({ offset: v.optional(offsetSchema), sourceId: v.optional(archiveSourceIdSchema) });",
          "const archiveReadSchema = v.object({ conversationId: v.pipe(v.number(), v.integer(), v.minValue(1)), offset: v.optional(offsetSchema), from: v.optional(offsetSchema) });",
          "/** 넣을 파일 경로: 이 컴퓨터(백엔드) 기준 절대 경로 */",
          "const archivePathSchema = v.pipe(absolutePathSchema, v.check(path => !path.includes('\\0')));",
          "const archiveImportSchema = v.object({ paths: v.pipe(v.array(archivePathSchema), v.minLength(1), v.maxLength(ARCHIVE_IMPORT_LIMIT)) });",
          "const archiveSourceSchema = v.object({ sourceId: archiveSourceIdSchema });",
          "// 첫 실행 추천 폴더 추가: 경로는 보관함 넣기와 같은 절대 경로 칸, 1~10개. 추천 후보인지는 처리 함수가 본다",
          "const suggestAddSchema = v.object({ folders: v.pipe(v.array(archivePathSchema), v.minLength(1), v.maxLength(MIGRATE_SUGGEST_ADD_MAX)) });",
          "const runSchema =v.object({ id: scanIdSchema, rows: v.pipe(v.array(rowSchema), v.minLength(1), v.maxLength(MIGRATE_RUN_LIMITS.rows)) });",
          "const importStartSchema = v.object({ sessionId: idSchema, requestId: idSchema, to: engineSchema, toAccount: v.optional(accountSchema), summarizer: engineSchema, summarizerAccount: v.optional(accountSchema) });",
          "const importDecideSchema = v.object({ sessionId: idSchema, compactionId: idSchema, decision: v.picklist(['confirm', 'cancel', 'discard']) });",
          "const importConfirmSchema = v.object({ to: engineSchema, toAccount: v.optional(accountSchema) });",
          "",
          "export const MIGRATE_INPUTS = {",
          "  'migrate-scan-start': () => ({ kind: 'migrate-scan-start' }),",
          "  'migrate-scan-read': r => {",
          "    if (!fits(readSchema, { id: r.id, offset: r.offset })) return undefined;",
          "    return { kind: 'migrate-scan-read', id: r.id as string, offset: r.offset as number };",
          "  },",
          "  'migrate-scan-continue': r => {",
          "    if (!fits(idOnlySchema, { id: r.id })) return undefined;",
          "    return { kind: 'migrate-scan-continue', id: r.id as string };",
          "  },",
          "  'migrate-scan-cancel': r => {",
          "    if (!fits(idOnlySchema, { id: r.id })) return undefined;",
          "    return { kind: 'migrate-scan-cancel', id: r.id as string };",
          "  },",
          "  'migrate-scan-main': r => {",
          "    if (!fits(readSchema, { id: r.id, offset: r.offset })) return undefined;",
          "    return { kind: 'migrate-scan-main', id: r.id as string, offset: r.offset as number };",
          "  },",
          "  'migrate-work-threads': r => {",
          "    if (!fits(threadsSchema, { id: r.id, rowId: r.rowId, offset: r.offset })) return undefined;",
          "    return { kind: 'migrate-work-threads', id: r.id as string, rowId: r.rowId as string, ...(r.offset !== undefined ? { offset: r.offset as number } : {}) };",
          "  },",
          "  'migrate-work-checkup': r => {",
          "    if (!fits(firstWorkSchema, { id: r.id, rowId: r.rowId })) return undefined;",
          "    return { kind: 'migrate-work-checkup', id: r.id as string, rowId: r.rowId as string };",
          "  },",
          "  'migrate-work-rule': r => {",
          "    if (!fits(ruleSchema, { id: r.id, rowId: r.rowId, key: r.key, offset: r.offset })) return undefined;",
          "    return { kind: 'migrate-work-rule', id: r.id as string, rowId: r.rowId as string, key: r.key as string, ...(r.offset !== undefined ? { offset: r.offset as number } : {}) };",
          "  },",
          "  'migrate-mcp-scan': r => {",
          "    if (!fits(firstWorkSchema, { id: r.id, rowId: r.rowId })) return undefined;",
          "    return { kind: 'migrate-mcp-scan', id: r.id as string, rowId: r.rowId as string };",
          "  },",
          "  'migrate-mcp-import': r => {",
          "    if (!fits(mcpImportSchema, { id: r.id, rowId: r.rowId, keys: r.keys })) return undefined;",
          "    return { kind: 'migrate-mcp-import', id: r.id as string, rowId: r.rowId as string, keys: [...(r.keys as string[])] };",
          "  },",
          "  'migrate-rules-scan': r => {",
          "    if (!fits(firstWorkSchema, { id: r.id, rowId: r.rowId })) return undefined;",
          "    return { kind: 'migrate-rules-scan', id: r.id as string, rowId: r.rowId as string };",
          "  },",
          "  'migrate-rules-preview': r => {",
          "    if (!fits(rulesPreviewSchema, { id: r.id, rowId: r.rowId, key: r.key })) return undefined;",
          "    return { kind: 'migrate-rules-preview', id: r.id as string, rowId: r.rowId as string, key: r.key as string };",
          "  },",
          "  'migrate-rules-apply': r => {",
          "    if (!fits(rulesApplySchema, { id: r.id, rowId: r.rowId, keys: r.keys, commonEngines: r.commonEngines })) return undefined;",
          "    return {",
          "      kind: 'migrate-rules-apply', id: r.id as string, rowId: r.rowId as string, keys: [...(r.keys as string[])],",
          "      ...(r.commonEngines !== undefined ? { commonEngines: [...(r.commonEngines as Array<'claude' | 'codex'>)] } : {}),",
          "    };",
          "  },",
          "  'migrate-memory-scan': r => {",
          "    if (!fits(memoryScanSchema, { id: r.id, rowId: r.rowId, offset: r.offset })) return undefined;",
          "    return { kind: 'migrate-memory-scan', id: r.id as string, rowId: r.rowId as string, ...(r.offset !== undefined ? { offset: r.offset as number } : {}) };",
          "  },",
          "  'migrate-memory-paste': r => {",
          "    if (!fits(memoryPasteSchema, { app: r.app, text: r.text, offset: r.offset })) return undefined;",
          "    return { kind: 'migrate-memory-paste', app: r.app as MemoryPasteApp, text: r.text as string, ...(r.offset !== undefined ? { offset: r.offset as number } : {}) };",
          "  },",
          "  'migrate-memory-apply': r => {",
          "    if (!fits(memoryApplySchema, { source: r.source, items: r.items })) return undefined;",
          "    // 알려진 칸만 옮겨 담는다(모르는 칸은 버린다)",
          "    const from = r.source as Record<string, unknown>;",
          "    const source: MigrateMemorySource = from.kind === 'row'",
          "      ? { kind: 'row', id: from.id as string, rowId: from.rowId as string }",
          "      : { kind: 'paste', app: from.app as MemoryPasteApp, text: from.text as string };",
          "    const items = (r.items as MigrateMemoryApplyItem[]).map((item): MigrateMemoryApplyItem => ({",
          "      key: item.key, scope: item.scope, ...(item.projectId !== undefined ? { projectId: item.projectId } : {}),",
          "      ...(item.text !== undefined ? { text: item.text } : {}), ...(item.confirmSensitive !== undefined ? { confirmSensitive: item.confirmSensitive } : {}),",
          "    }));",
          "    return { kind: 'migrate-memory-apply', source, items };",
          "  },",
          "  'migrate-archive-sources': r => {",
          "    if (!fits(archiveOffsetSchema, { offset: r.offset })) return undefined;",
          "    return { kind: 'migrate-archive-sources', ...(r.offset !== undefined ? { offset: r.offset as number } : {}) };",
          "  },",
          "  'migrate-archive-conversations': r => {",
          "    if (!fits(archiveConversationsSchema, { offset: r.offset, sourceId: r.sourceId })) return undefined;",
          "    return { kind: 'migrate-archive-conversations', ...(r.offset !== undefined ? { offset: r.offset as number } : {}), ...(r.sourceId !== undefined ? { sourceId: r.sourceId as string } : {}) };",
          "  },",
          "  'migrate-archive-read': r => {",
          "    if (!fits(archiveReadSchema, { conversationId: r.conversationId, offset: r.offset, from: r.from })) return undefined;",
          "    return { kind: 'migrate-archive-read', conversationId: r.conversationId as number, ...(r.offset !== undefined ? { offset: r.offset as number } : {}), ...(r.from !== undefined ? { from: r.from as number } : {}) };",
          "  },",
          "  'migrate-archive-import': r => {",
          "    if (!fits(archiveImportSchema, { paths: r.paths })) return undefined;",
          "    return { kind: 'migrate-archive-import', paths: [...(r.paths as string[])] };",
          "  },",
          "  'migrate-archive-resume': r => {",
          "    if (!fits(archiveSourceSchema, { sourceId: r.sourceId })) return undefined;",
          "    return { kind: 'migrate-archive-resume', sourceId: r.sourceId as string };",
          "  },",
          "  'migrate-archive-delete': r => {",
          "    if (!fits(archiveSourceSchema, { sourceId: r.sourceId })) return undefined;",
          "    return { kind: 'migrate-archive-delete', sourceId: r.sourceId as string };",
          "  },",
          "  'migrate-archive-stop': () => ({ kind: 'migrate-archive-stop' }),",
          "  'migrate-work-run': r => {",
          "    if (!fits(runSchema, { id: r.id, rows: r.rows })) return undefined;",
          "    // 알려진 칸만 옮겨 담는다(모르는 칸은 버린다)",
          "    const rows = (r.rows as MigrateWorkRow[]).map((row): MigrateWorkRow => ({",
          "      rowId: row.rowId,",
          "      ...(row.threads ? { threads: row.threads.map(item => ({ source: item.source, thread: item.thread })) } : {}),",
          "    }));",
          "    return { kind: 'migrate-work-run', id: r.id as string, rows };",
          "  },",
          "  // 처음 설정: 경로는 받지 않는다(백엔드가 줄에서 폴더를 찾는다)",
          "  'migrate-first-work': r => {",
          "    if (!fits(firstWorkSchema, { id: r.id, rowId: r.rowId })) return undefined;",
          "    return { kind: 'migrate-first-work', id: r.id as string, rowId: r.rowId as string };",
          "  },",
          "  // 첫 실행 추천 폴더: 백엔드가 찾은 추천 후보만 받아들이므로 여기서는 모양만 본다",
          "  'migrate-suggest-add': r => {",
          "    if (!fits(suggestAddSchema, { folders: r.folders })) return undefined;",
          "    return { kind: 'migrate-suggest-add', folders: [...(r.folders as string[])] };",
          "  },",
          "  'migrate-run-read': r => {",
          "    if (!fits(runReadSchema, { runId: r.runId, offset: r.offset })) return undefined;",
          "    return { kind: 'migrate-run-read', runId: r.runId as string, offset: r.offset as number };",
          "  },",
          "  'migrate-run-cancel': r => {",
          "    if (!fits(runIdSchema, { runId: r.runId })) return undefined;",
          "    return { kind: 'migrate-run-cancel', runId: r.runId as string };",
          "  },",
          "  // 되돌리기 미리보기·실행도 실행 번호는 불투명 글자라 길이만 본다(없는 번호는 처리 함수가 gone 으로 답한다)",
          "  'migrate-undo-preview': r => {",
          "    if (!fits(runReadSchema, { runId: r.runId, offset: r.offset })) return undefined;",
          "    return { kind: 'migrate-undo-preview', runId: r.runId as string, offset: r.offset as number };",
          "  },",
          "  'migrate-undo-run': r => {",
          "    if (!fits(runIdSchema, { runId: r.runId })) return undefined;",
          "    return { kind: 'migrate-undo-run', runId: r.runId as string };",
          "  },",
          "  'migrate-history': r => {",
          "    if (!fits(historySchema, { offset: r.offset })) return undefined;",
          "    return { kind: 'migrate-history', offset: r.offset as number };",
          "  },",
          "  // 가져온 기록 요약 넘기기(M4): 번호는 식별자 형식, 결정은 세 값만 받는다",
          "  'import-summary-preview': r => {",
          "    if (!fits(sessionSchema, { sessionId: r.sessionId })) return undefined;",
          "    return { kind: 'import-summary-preview', sessionId: r.sessionId as string };",
          "  },",
          "  'import-summary-start': r => {",
          "    if (!fits(importStartSchema, { sessionId: r.sessionId, requestId: r.requestId, to: r.to, toAccount: r.toAccount, summarizer: r.summarizer, summarizerAccount: r.summarizerAccount })) return undefined;",
          "    return { kind: 'import-summary-start', sessionId: r.sessionId as string, requestId: r.requestId as string, to: r.to as EngineId, ...(r.toAccount !== undefined ? { toAccount: r.toAccount as string } : {}),",
          "      summarizer: r.summarizer as EngineId, ...(r.summarizerAccount !== undefined ? { summarizerAccount: r.summarizerAccount as string } : {}) };",
          "  },",
          "  'import-summary-decide': r => {",
          "    if (!fits(importDecideSchema, { sessionId: r.sessionId, compactionId: r.compactionId, decision: r.decision })) return undefined;",
          "    const base = { kind: 'import-summary-decide' as const, sessionId: r.sessionId as string, compactionId: r.compactionId as string };",
          "    // 확정만 사람이 본 보낼 대상을 함께 보낸다(확정 거두기·버리기는 대상이 필요 없다)",
          "    if (r.decision !== 'confirm') return { ...base, decision: r.decision as 'cancel' | 'discard' };",
          "    if (!fits(importConfirmSchema, { to: r.to, toAccount: r.toAccount })) return undefined;",
          "    return { ...base, decision: 'confirm', to: r.to as EngineId, ...(r.toAccount !== undefined ? { toAccount: r.toAccount as string } : {}) };",
          "  },",
          "  'import-card-folder': r => {",
          "    if (!fits(sessionSchema, { sessionId: r.sessionId })) return undefined;",
          "    return { kind: 'import-card-folder', sessionId: r.sessionId as string };",
          "  },",
          "} satisfies InputReaders<MigrateInputKind>;"
        ]
      ]
    ]
  ]
];

const obj = x => x !== null && typeof x === 'object';
const str = x => typeof x === 'string';
const v = {
  object: fields => x => obj(x) && Object.entries(fields).every(([k, f]) => f(x[k])),
  array: f => x => Array.isArray(x) && Array.from(x).every(f),
  string: () => str, number: () => x => typeof x === 'number',
  boolean: () => x => typeof x === 'boolean', integer: () => Number.isInteger,
  minValue: n => x => x >= n, minLength: n => x => x.length >= n, maxLength: n => x => x.length <= n,
  pipe: (...fs) => x => fs.every(f => f(x)), union: fs => x => fs.some(f => f(x)),
  regex: re => x => re.test(x), literal: y => x => x === y, picklist: ys => x => ys.includes(x),
  custom: f => f, check: f => f, optional: f => x => x === undefined || f(x), is: (f, x) => f(x),
};

// accounts.ts is absent from the pin. See the sibling acctname port.
const validAccountId = x => str(x) && /^acc_[a-f\d]{16}$/.test(x);
function oracle(lair) {
  const source = pinned.flatMap(([path, blocks]) => {
    const lines = readFileSync(join(lair, path), 'utf8').split(/\r?\n/);
    return blocks.flatMap(([start, expected]) => expected.map((line, i) => {
      assert.equal(lines[start + i - 1], line, path + ':' + (start + i));
      return line;
    }));
  }).join('\n').replace(/^export /gm, '');
  return new Function('v', 'isAbsolute', 'validAccountId', stripTypeScriptTypes(source) +
    '\nreturn { MIGRATE_INPUTS, mcpImportKeysSchema, ENGINE_IDS, threadSchema, ruleKeySchema, archiveSourceIdSchema };')(v, isAbsolute, validAccountId);
}

const length = x => x === undefined ? -2 : str(x) ? x.length : -1;
const arr = x => Array.isArray(x) ? Array.from(x) : [];
const pick = (x, choices) => choices.indexOf(x) + 1;
const number = x => [Number.isInteger(x), Number.isInteger(x) ? Math.max(-(2**52), Math.min(2**52, x)) : 0];
const optional = x => [x !== undefined, ...number(x)];
const account = x => x === undefined ? 0 : validAccountId(x) ? 1 : -1;
const text = x => Buffer.from(str(x) ? x : '').toString('hex') || '-';
const wire = x => Array.isArray(x) ? [x.length, ...x.flatMap(wire)] : [typeof x === 'boolean' ? +x : x];
function select(x, required, options, mask) {
  return Object.fromEntries([...required, ...options.filter((_, i) => mask & (1 << i))].map(k => [k, x[k]]));
}

function plan(ref, kind, r) {
  const instructions = [];
  const emit = (op, ...args) => '$' + (instructions.push([op, ...args.flatMap(wire)].join(' ')) - 1);
  const schema = (name, ...args) => emit(name + '_verdict', ...args);
  if (kind.startsWith('schema:')) {
    const name = kind.slice(7);
    if (name === 'thread') schema(name, obj(r), length(r?.source), length(r?.thread));
    else schema(name, length(r));
    return {
      line: instructions[0],
      assemble(answers) {
        assert.equal(answers.length, 1);
        return answers[0];
      },
    };
  }
  const result = (ans, token) => ans[Number(token.slice(1))];
  const identifier = x => schema('identifier', text(x));
  const app = x => schema('memory_app', text(x));
  const memory = x => schema('memory_text', str(x), text(x));
  const path = x => schema('archive_path', str(x) && isAbsolute(x), text(x));
  const engine = x => pick(x, ref.ENGINE_IDS);
  const id = length(r.id), row = length(r.rowId), run = length(r.runId);
  const opt = optional(r.offset), offset = number(r.offset);
  let args, required = [], options = [], max, nested = () => ({});
  switch (kind.replace(/^migrate-/, '')) {
    case 'scan-start': case 'archive-stop': args = []; break;
    case 'scan-read': case 'scan-main': args = [id, ...offset]; required = ['id', 'offset']; break;
    case 'scan-continue': case 'scan-cancel': args = [id]; required = ['id']; break;
    case 'work-checkup': case 'mcp-scan': case 'rules-scan': case 'first-work':
      args = [id, row]; required = ['id', 'rowId']; break;
    case 'work-threads': case 'memory-scan':
      args = [id, row, ...opt]; required = ['id', 'rowId']; options = ['offset']; break;
    case 'work-rule':
      args = [id, row, length(r.key), ...opt]; required = ['id', 'rowId', 'key']; options = ['offset']; break;
    case 'rules-preview':
      args = [id, row, length(r.key)]; required = ['id', 'rowId', 'key']; break;
    case 'mcp-import':
      args = [id, row, ref.mcpImportKeysSchema(r.keys)]; required = ['id', 'rowId'];
      nested = () => ({ keys: [...r.keys] }); break;
    case 'rules-apply':
      args = [id, row, arr(r.keys).map(length), r.commonEngines !== undefined,
        arr(r.commonEngines).map(e => pick(e, ['claude', 'codex'])), Array.isArray(r.commonEngines)];
      required = ['id', 'rowId', 'keys']; options = ['commonEngines']; break;
    case 'memory-paste':
      args = [app(r.app), memory(r.text), ...opt]; required = ['app', 'text']; options = ['offset']; break;
    case 'memory-apply': {
      const s = r.source;
      const branch = pick(s?.kind, ['row', 'paste']);
      const rowSource = schema('memory_row_source', obj(s), branch, length(s?.id), length(s?.rowId));
      const pasteSource = schema('memory_paste_source', obj(s), branch, app(s?.app), memory(s?.text));
      const source = schema('memory_source', rowSource, pasteSource);
      const items = arr(r.items).map(item => schema('memory_item', obj(item), length(item?.key),
        pick(item?.scope, ['global', 'project']), length(item?.projectId), length(item?.text),
        item?.confirmSensitive === undefined ? 0 : typeof item.confirmSensitive === 'boolean' ? 1 : -1));
      args = [source, items];
      nested = ans => ({
        source: select(s, result(ans, source) === 1 ? ['kind', 'id', 'rowId'] : ['kind', 'app', 'text'], [], 0),
        items: arr(r.items).map((item, i) => select(item, ['key', 'scope'],
          ['projectId', 'text', 'confirmSensitive'], result(ans, items[i]) - 1)),
      });
      break;
    }
    case 'archive-sources': args = opt; options = ['offset']; break;
    case 'archive-conversations': args = [...opt, length(r.sourceId)]; options = ['offset', 'sourceId']; break;
    case 'archive-read':
      args = [...number(r.conversationId), ...opt, ...optional(r.from)];
      required = ['conversationId']; options = ['offset', 'from']; break;
    case 'archive-import': args = [arr(r.paths).map(path)]; required = ['paths']; break;
    case 'suggest-add': args = [arr(r.folders).map(path)]; required = ['folders']; break;
    case 'archive-resume': case 'archive-delete': args = [length(r.sourceId)]; required = ['sourceId']; break;
    case 'work-run': {
      const rows = arr(r.rows).map(item => {
        const threads = arr(item?.threads);
        const list = emit('thread_list_ok', threads.map(t => length(t?.source)), threads.map(t => length(t?.thread)));
        return schema('row', obj(item), length(item?.rowId), item?.threads !== undefined,
          Array.isArray(item?.threads) ? list : false);
      });
      args = [id, rows]; required = ['id'];
      nested = ans => ({ rows: arr(r.rows).map((item, i) => ({
        rowId: item.rowId,
        ...(result(ans, rows[i]) === 2 ? { threads: arr(item.threads).map(t => select(t, ['source', 'thread'], [], 0)) } : {}),
      })) });
      break;
    }
    case 'run-read': case 'undo-preview': args = [run, ...offset]; required = ['runId', 'offset']; break;
    case 'run-cancel': case 'undo-run': args = [run]; required = ['runId']; break;
    case 'history': args = offset; required = ['offset']; break;
    case 'import-summary-preview': case 'import-card-folder':
      args = [identifier(r.sessionId)]; required = ['sessionId']; break;
    case 'import-summary-start':
      args = [identifier(r.sessionId), identifier(r.requestId), engine(r.to), account(r.toAccount),
        engine(r.summarizer), account(r.summarizerAccount)];
      required = ['sessionId', 'requestId', 'to', 'summarizer']; options = ['toAccount', 'summarizerAccount']; break;
    case 'import-summary-decide': {
      const decision = pick(r.decision, ['confirm', 'cancel', 'discard']);
      const base = schema('import_decide', identifier(r.sessionId), identifier(r.compactionId), decision);
      args = [base, decision, schema('import_confirm', engine(r.to), account(r.toAccount))];
      required = ['sessionId', 'compactionId']; max = 4;
      nested = (ans, code) => ({ decision: ['cancel', 'discard', 'confirm', 'confirm'][code - 1],
        ...select(r, code >= 3 ? ['to'] : [], ['toAccount'], code === 4 ? 1 : 0) });
      break;
    }
    default: throw new Error(kind);
  }
  const outer = schema(kind.replaceAll('-', '_'), ...args);
  return {
    line: instructions.join(';'),
    assemble(ans) {
      assert.equal(ans.length, instructions.length);
      const code = result(ans, outer);
      if (code === 0) return undefined;
      if (!Number.isInteger(code) || code < 1 || code > (max ?? (1 << options.length))) return { invalidCode: code };
      return { kind, ...select(r, required, options, code - 1), ...nested(ans, code) };
    },
  };
}

const [lair, fixture, ...outputs] = process.argv.slice(2);
const cases = JSON.parse(readFileSync(fixture, 'utf8'));
const ref = oracle(lair);
const plans = cases.map(([kind, r]) => plan(ref, kind, r));
if (outputs[0] === '--wire') {
  writeFileSync(outputs[1], plans.map(p => p.line).join('\n') + '\n');
} else {
  const shapes = {
    'schema:thread': ref.threadSchema,
    'schema:rule_key': ref.ruleKeySchema,
    'schema:archive_source_id': ref.archiveSourceIdSchema,
  };
  const wants = cases.map(([kind, r]) => kind in shapes ? Number(v.is(shapes[kind], r)) : ref.MIGRATE_INPUTS[kind](r));
  console.log(JSON.stringify(outputs.map(path => {
    const lines = readFileSync(path, 'utf8').trimEnd().split('\n');
    assert.equal(lines.length, cases.length);
    const examples = [];
    let differences = 0;
    lines.forEach((line, i) => {
      const got = plans[i].assemble(JSON.parse(line));
      if (!isDeepStrictEqual(got, wants[i])) {
        differences++;
        if (examples.length < 8) examples.push({ i, kind: cases[i][0],
          want: JSON.stringify(wants[i])?.slice(0, 320), got: JSON.stringify(got)?.slice(0, 320) });
      }
    });
    return { differences, examples };
  })));
}
