import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

// Exact source lines at b7af0679, including the TypeScript annotations.
const pinned = [
  ["src/backend/inputs/shares.ts", [
    [9, [
      "/** 공유 미리 보기 초안 번호(randomUUID). */",
      "const SHARE_DRAFT_ID = /^[A-Za-z0-9_-]{8,64}$/;",
      "",
      "// 배열 칸은 v.array 로 항목을 읽지 않는다. 희소 배열의 구멍을 every 가 건너뛰는 지금 동작을 지킨다(길이 → 항목 순서).",
      "const turnIdsSchema = v.custom<string[]>(value => Array.isArray(value) && value.length <= SHARE_LIMITS.turns && value.every(validId));",
      "const filesSchema = v.custom<unknown[]>(value => Array.isArray(value) && value.length <= SHARE_LIMITS.files);",
      "const sharePreviewSchema = v.object({ sessionId: idSchema, turnIds: turnIdsSchema, files: filesSchema });",
      "const shareFileSchema = v.object({",
      "  turnId: idSchema,",
      "  path: filePathSchema,",
      "  now: v.optional(v.literal(true)),",
      "});",
      "const shareCreateSchema = v.object({",
      "  draftId: v.pipe(v.string(), v.regex(SHARE_DRAFT_ID)),",
      "  expiryDays: v.custom<1 | 7 | 30>(value => SHARE_EXPIRY_DAYS.includes(value as 1 | 7 | 30)),",
      "  mask: v.boolean(),",
      "  confirmRaw: v.optional(v.literal(true)),",
      "});",
      "const shareListSchema = v.object({ sessionId: v.optional(idSchema) });",
      "const shareRevokeSchema = v.object({ id: v.custom<string>(value => typeof value === 'string' && SHARE_ID_PATTERN.test(value)) });",
      "",
      "export const SHARES_INPUTS = {",
      "  // 공유 링크 요청(docs/notes/share-links-2026-10-04.md L8). 알려진 칸만 남기고 배열 길이·글자 길이·값 범위를 제한한다.",
      "  'share-preview': r => {",
      "    if (!fits(sharePreviewSchema, r)) return undefined;",
      "    const files = (r.files as unknown[]).map(item => item as { turnId?: unknown; path?: unknown; now?: unknown });",
      "    if (!files.every(item => fits(shareFileSchema, item))) return undefined;",
      "    return { kind: 'share-preview', sessionId: r.sessionId as string, turnIds: [...(r.turnIds as string[])],",
      "      files: files.map(item => ({ turnId: item.turnId as string, path: item.path as string, ...(item.now === true ? { now: true as const } : {}) })) };",
      "  },",
      "  'share-create': r => {",
      "    if (!fits(shareCreateSchema, r)) return undefined;",
      "    // byDevice 는 주 프로세스가 원격 요청에만 싣는 기기 번호다(감사 actor, G12). 모양이 맞을 때만 둔다.",
      "    return { kind: 'share-create', draftId: r.draftId as string, expiryDays: r.expiryDays as 1 | 7 | 30, mask: r.mask as boolean, ...(r.confirmRaw === true ? { confirmRaw: true as const } : {}),",
      "      ...(typeof r.byDevice === 'string' && AUDIT_ID_TEXT.test(r.byDevice) ? { byDevice: r.byDevice } : {}) } as Extract<AppRequest, { kind: 'share-create' }>;",
      "  },",
      "  'share-list': r => {",
      "    if (!fits(shareListSchema, r)) return undefined;",
      "    return { kind: 'share-list', ...(r.sessionId !== undefined ? { sessionId: r.sessionId as string } : {}) };",
      "  },",
      "  'share-revoke': r => {",
      "    if (!fits(shareRevokeSchema, r)) return undefined;",
      "    return { kind: 'share-revoke', id: r.id as string, ...(typeof r.byDevice === 'string' && AUDIT_ID_TEXT.test(r.byDevice) ? { byDevice: r.byDevice } : {}) } as Extract<AppRequest, { kind: 'share-revoke' }>;",
      "  },",
      "} satisfies InputReaders<ShareKind>;"
    ]]
  ]],
  ["src/backend/inputs/pane-sets.ts", [
    [8, [
      "type PaneSetsInputKind = 'pane-sets-read' | 'pane-sets-save' | 'pane-sets-import';",
      "",
      "/** 한 요청에 담는 세트·id 수 상한(공유 상수, src/shared/pane-sets-policy.ts). */",
      "const LIST_MAX = PANE_SETS_IMPORT_MAX;",
      "const idText = v.pipe(v.string(), v.minLength(1), v.maxLength(200));",
      "/** 세트 copy 칸 모양. 꾸러미 검사(transfer/schema.ts)도 이 정의를 쓴다. */",
      "export const paneSetCopySchema = v.object({ base: v.union([v.number(), v.string()]), depth: v.number() });",
      "const recordSchema = v.object({",
      "  id: idText,",
      "  name: v.string(),",
      "  layout: plainObjectSchema,",
      "  auto: v.optional(v.number()),",
      "  copy: v.optional(paneSetCopySchema),",
      "});",
      "const saveSchema = v.object({",
      "  upsert: v.optional(v.pipe(v.array(recordSchema), v.maxLength(LIST_MAX))),",
      "  removed: v.optional(v.pipe(v.array(idText), v.maxLength(LIST_MAX))),",
      "  order: v.optional(v.pipe(v.array(idText), v.maxLength(LIST_MAX))),",
      "  revision: v.optional(v.pipe(v.number(), v.finite())),",
      "});",
      "const importSchema = v.object({ sets: v.pipe(v.array(recordSchema), v.maxLength(LIST_MAX)) });",
      "",
      "/** 모양을 통과한 레코드에서 아는 칸만 옮겨 담는다. */",
      "function readRecord(value: unknown): PaneSetRecord {",
      "  const r = value as Record<string, unknown>;",
      "  return { id: r.id as string, name: r.name as string, layout: r.layout as object,",
      "    ...(r.auto !== undefined ? { auto: r.auto as number } : {}), ...(r.copy !== undefined ? { copy: r.copy as NonNullable<PaneSetRecord['copy']> } : {}) };",
      "}",
      "",
      "export const PANE_SETS_INPUTS = {",
      "  'pane-sets-read': () => ({ kind: 'pane-sets-read' }),",
      "  'pane-sets-save': r => {",
      "    if (!fits(saveSchema, r)) return undefined;",
      "    return { kind: 'pane-sets-save', ...(r.upsert !== undefined ? { upsert: (r.upsert as unknown[]).map(readRecord) } : {}),",
      "      ...(r.removed !== undefined ? { removed: r.removed as string[] } : {}), ...(r.order !== undefined ? { order: r.order as string[] } : {}),",
      "      ...(r.revision !== undefined ? { revision: r.revision as number } : {}) };",
      "  },",
      "  'pane-sets-import': r => {",
      "    if (!fits(importSchema, r)) return undefined;",
      "    return { kind: 'pane-sets-import', sets: (r.sets as unknown[]).map(readRecord) };",
      "  },",
      "} satisfies InputReaders<PaneSetsInputKind>;"
    ]]
  ]],
  ["src/backend/inputs/transfer.ts", [
    [8, [
      "const path = v.pipe(v.string(), v.minLength(1), v.maxLength(PATH_MAX));",
      "const selection = v.variant('kind', [",
      "  v.object({ kind: v.literal('notes'), ids: v.union([v.literal('all'), v.pipe(v.array(idSchema), v.maxLength(10000))]) }),",
      "  v.object({ kind: v.literal('boards'), boardId: idSchema, cardIds: v.optional(v.pipe(v.array(idSchema), v.maxLength(10000))) }),",
      "  v.object({ kind: v.literal('folder'), path, include: v.optional(v.pipe(v.array(v.pipe(v.string(), v.minLength(1), v.maxLength(1024))), v.maxLength(10000))), git: v.boolean(), exportId: v.optional(idSchema) }),",
      "  v.object({ kind: v.literal('sessions'), ids: v.pipe(v.array(idSchema), v.minLength(1), v.maxLength(10000)), withChildren: v.optional(v.boolean()) }),",
      "  // 스킬·MCP(묶음 4): 개수 상한은 서비스 등록 상한(스킬 64·MCP 32)과 같다. 폴더 의미 검사(SKILL.md·skills 폴더)는 실행부가 한다.",
      "  v.object({ kind: v.literal('skills'), folders: v.pipe(v.array(path), v.minLength(1), v.maxLength(64)) }),",
      "  v.object({ kind: v.literal('mcp'), ids: v.pipe(v.array(idSchema), v.minLength(1), v.maxLength(32)) }),",
      "  v.object({ kind: v.literal('pane-sets'), ids: v.pipe(v.array(idSchema), v.minLength(1), v.maxLength(PANE_SETS_MAX)) }),",
      "]);",
      "const choices = v.pipe(v.array(v.object({ key: v.pipe(v.string(), v.maxLength(500)), choice: v.picklist(['create', 'copy', 'skip', 'overwrite', 'append']) })), v.maxLength(FOLDER_ENTRIES_MAX));",
      "const target = (r: Record<string, unknown>) => (r.target === undefined ? {} : { target: r.target as string });",
      "export const TRANSFER_INPUTS: InputReaders<TransferRequest['kind']> = {",
      "  'transfer-export': r => fits(v.object({ selection }), r) ? { kind: 'transfer-export', selection: r.selection as Extract<TransferRequest, { kind: 'transfer-export' }>['selection'] } : undefined,",
      "  'transfer-inspect': r => fits(v.object({ packageId: idSchema, target: v.optional(path) }), r) ? { kind: 'transfer-inspect', packageId: r.packageId as string, ...target(r) } : undefined,",
      "  'transfer-discard': r => fits(v.object({ packageId: idSchema, side: v.picklist(['in', 'out']) }), r) ? { kind: 'transfer-discard', packageId: r.packageId as string, side: r.side as 'in' | 'out' } : undefined,",
      "  'transfer-export-cancel': r => fits(v.object({ exportId: idSchema }), r) ? { kind: 'transfer-export-cancel', exportId: r.exportId as string } : undefined,",
      "  'transfer-undo': r => fits(v.object({ undoId: idSchema }), r) ? { kind: 'transfer-undo', undoId: r.undoId as string } : undefined,",
      "  'transfer-skill-candidates': r => fits(v.object({ query: v.optional(v.pipe(v.string(), v.maxLength(PATH_MAX))) }), r)",
      "    ? { kind: 'transfer-skill-candidates', ...(r.query === undefined ? {} : { query: r.query as string }) } : undefined,",
      "  // projectTarget 은 받는 쪽 프로젝트 번호나 'none'(둘 다 idSchema 모양). 없는 번호는 실행부가 거절한다.",
      "  'transfer-apply': r => fits(v.object({ packageId: idSchema, choices, confirmed: v.literal(true), boardTarget: v.optional(idSchema), projectTarget: v.optional(idSchema), target: v.optional(path) }), r)",
      "    ? { kind: 'transfer-apply', packageId: r.packageId as string, choices: r.choices as Extract<TransferRequest, { kind: 'transfer-apply' }>['choices'], confirmed: true,",
      "      ...(r.boardTarget === undefined ? {} : { boardTarget: r.boardTarget as string }), ...(r.projectTarget === undefined ? {} : { projectTarget: r.projectTarget as string }), ...target(r) } : undefined,",
      "};"
    ]]
  ]],
  ["src/backend/inputs/common.ts", [
    [28, [
      "export const validId =(id: unknown) => typeof id === 'string' && identifier.test(id);"
    ]],
    [42, [
      "export const FILE_PATH_MAX = 4096;"
    ]],
    [89, [
      "export function fits(schema: v.GenericSchema, value: unknown): boolean {",
      "  return v.is(schema, value);",
      "}",
      ""
    ]],
    [94, [
      "export const idSchema = v.pipe(v.string(), v.regex(identifier));"
    ]],
    [113, [
      "export const plainObjectSchema = v.custom<Record<string, unknown>>(value => value !== null && typeof value === 'object' && !Array.isArray(value));"
    ]],
    [117, [
      "export const filePathSchema = v.pipe(v.string(), v.minLength(1), v.maxLength(FILE_PATH_MAX));"
    ]]
  ]],
  ["src/backend/requests/common.ts", [
    [71, [
      "export const identifier = /^[a-f\\d]{8}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{12}$/i;"
    ]]
  ]],
  ["src/backend/input-limits.ts", [
    [6, [
      "export const AUDIT_ID_TEXT = /^[A-Za-z0-9._:-]{1,120}$/;"
    ]]
  ]],
  ["src/shared/input-limits.ts", [
    [3, [
      "export const PATH_MAX = 8192;"
    ]]
  ]],
  ["src/shared/share-format.ts", [
    [6, [
      "export type ShareExpiryDays = 1 | 7 | 30;",
      "export const SHARE_EXPIRY_DAYS: readonly ShareExpiryDays[] = [1, 7, 30];",
      "export const SHARE_DEFAULT_EXPIRY: ShareExpiryDays = 7;",
      "",
      "export const SHARE_LIMITS = {",
      "  turns: 100,",
      "  files: 20,",
      "  textBytes: 512 * 1024,",
      "  imageBytes: 2 * 1024 * 1024,",
      "  /** 압축 전 사본 JSON 전체 */",
      "  totalBytes: 8 * 1024 * 1024,",
      "  live: 200,",
      "  drafts: 20,",
      "  draftBytes: 64 * 1024 * 1024,",
      "  draftMs: 10 * 60_000,",
      "} as const;"
    ]],
    [41, [
      "export const SHARE_ID_PATTERN = /^[A-Za-z0-9_-]{22}$/;"
    ]]
  ]],
  ["src/shared/pane-sets-policy.ts", [
    [5, [
      "export const PANE_SETS_MAX = 9;"
    ]],
    [7, [
      "export const PANE_SETS_IMPORT_MAX = 64;"
    ]]
  ]],
  ["src/backend/transfer/schema.ts", [
    [12, [
      "export const ID = /^[a-zA-Z0-9_-]{1,200}$/;",
      "export const idSchema = v.pipe(v.string(), v.regex(ID));"
    ]],
    [83, [
      "export const FOLDER_ENTRIES_MAX = 500_000;"
    ]]
  ]]
];

const object = value => value !== null && typeof value === 'object';
const string = value => typeof value === 'string';
const number = value => typeof value === 'number' && !Number.isNaN(value);
const v = {
  object: entries => value => object(value) && Object.entries(entries).every(([key, test]) => test(value[key])),
  array: test => value => {
    if (!Array.isArray(value)) return false;
    for (let i = 0; i < value.length; i++) if (!test(value[i])) return false;
    return true;
  },
  variant: (key, choices) => value => object(value) && key in value && choices.some(test => test(value)),
  union: choices => value => choices.some(test => test(value)),
  string: () => string,
  boolean: () => value => typeof value === 'boolean',
  number: () => number,
  finite: () => Number.isFinite,
  pipe: (...tests) => value => tests.every(test => test(value)),
  regex: pattern => value => pattern.test(value),
  literal: expected => value => value === expected,
  picklist: choices => value => choices.includes(value),
  custom: test => test,
  optional: test => value => value === undefined || test(value),
  minLength: cap => value => value.length >= cap,
  maxLength: cap => value => value.length <= cap,
  is: (test, value) => test(value),
};

function oracle(lair) {
  const sources = pinned.map(([path, blocks]) => {
    const lines = readFileSync(join(lair, path), 'utf8').split(/\r?\n/);
    return blocks.flatMap(([start, expected]) => expected.map((line, i) => {
      assert.equal(lines[start + i - 1], line, path + ':' + (start + i));
      return line;
    })).join('\n');
  });
  const [shares, panes, transfer, common, identifier, audit, path, shareCaps, paneCaps, transferCaps] = sources;
  const typescript = [
    identifier, audit, path, shareCaps, paneCaps, common, shares, panes,
    'const transfers = (() => {', transferCaps, transfer, 'return TRANSFER_INPUTS; })();',
    'return { ...SHARES_INPUTS, ...PANE_SETS_INPUTS, ...transfers, paneSetCopySchema, AUDIT_ID_TEXT };',
  ].join('\n').replace(/^export /gm, '');
  return new Function('v', stripTypeScriptTypes("function read(v) {\n" + typescript + "\n}") + "\nreturn read(v);")(v);
}

const text = value => string(value) ? value : '';
const present = value => value !== undefined;
const type = value => !present(value) ? 0 : string(value) ? 1 : 2;
const code = (value, choices) => choices.indexOf(value) + 1;
const optTrue = value => !present(value) || value === true;
const optBool = value => !present(value) || typeof value === 'boolean';
const optNum = value => !present(value) || number(value);
const length = value => Array.isArray(value) ? value.length : present(value) ? -2 : -1;
const dense = value => Array.isArray(value) ? Array.from(value) : [];
const visited = value => {
  const out = [];
  if (Array.isArray(value)) value.forEach(item => out.push(item));
  return out;
};
const base = value => number(value) ? 1 : string(value) ? 2 : 0;
const rows = (array, ...columns) => [length(array), ...columns.map(column => dense(array).map(column))];
const texts = array => rows(array, text);
const records = array => rows(array, r => text(r?.id), object, r => string(r?.name),
  r => object(r?.layout) && !Array.isArray(r.layout), r => optNum(r?.auto),
  r => !present(r?.copy) ? 0 : object(r.copy) ? 1 : 2, r => base(r?.copy?.base), r => number(r?.copy?.depth));
const optional = value => [present(value), text(value)];
const selectionKinds = ['notes', 'boards', 'folder', 'sessions', 'skills', 'mcp', 'pane-sets'];
const picks = ['create', 'copy', 'skip', 'overwrite', 'append'];

function fields(kind, value) {
  const r = value ?? {};
  const obj = object(value);
  switch (kind) {
    case 'share-preview': {
      const files = visited(r.files);
      return [obj, text(r.sessionId), length(r.turnIds), visited(r.turnIds).map(text),
        length(r.files), files.map(f => text(f?.turnId)), files.map(f => text(f?.path)),
        files.map(object), files.map(f => optTrue(f?.now))];
    }
    case 'share-create': return [obj, text(r.draftId), Number.isSafeInteger(r.expiryDays) ? r.expiryDays : 0,
      typeof r.mask === 'boolean', optTrue(r.confirmRaw), text(r.byDevice)];
    case 'share-list': return [obj, ...optional(r.sessionId)];
    case 'share-revoke': return [obj, text(r.id), text(r.byDevice)];
    case 'audit-id-ok': return [text(value)];
    case 'pane-copy': return [obj, base(r.base), number(r.depth)];
    case 'pane-sets-read': return [];
    case 'pane-sets-save': return [obj, ...records(r.upsert), ...texts(r.removed), ...texts(r.order),
      !present(r.revision) || Number.isFinite(r.revision)];
    case 'pane-sets-import': return [obj, ...records(r.sets)];
    case 'transfer-export': {
      const s = r.selection ?? {};
      const tag = object(r.selection) ? code(s.kind, selectionKinds) : 0;
      const items = tag === 2 ? s.cardIds : tag === 3 ? s.include : tag === 5 ? s.folders : s.ids;
      return [obj, tag, s.ids === 'all', ...texts(items), text(tag === 2 ? s.boardId : s.path),
        typeof s.git === 'boolean', ...optional(s.exportId), optBool(s.withChildren)];
    }
    case 'transfer-inspect': return [obj, text(r.packageId), ...optional(r.target)];
    case 'transfer-discard': return [obj, text(r.packageId), code(r.side, ['in', 'out'])];
    case 'transfer-export-cancel': return [obj, text(r.exportId)];
    case 'transfer-undo': return [obj, text(r.undoId)];
    case 'transfer-skill-candidates': return [obj, type(r.query), text(r.query)];
    case 'transfer-apply': return [obj, text(r.packageId), ...rows(r.choices,
      c => text(c?.key), object, c => string(c?.key), c => code(c?.choice, picks)), r.confirmed === true,
      ...optional(r.boardTarget), ...optional(r.projectTarget), ...optional(r.target)];
    default: throw new Error(kind);
  }
}

const uuid = 'aBCdef00-0000-0000-0000-000000000000';
const expiry = { draftId: '_Draft-0', expiryDays: 7, mask: false, byDevice: 'host:1.x' };
const file = { turnId: uuid, path: 'relative\0path', now: true };
const preview = { sessionId: uuid, turnIds: [uuid, uuid], files: [file] };
const record = { id: '번호', name: '', layout: {}, auto: 0, copy: { base: '', depth: 2 } };
const apply = { packageId: 'pack_1', choices: [{key: '', choice: 'append'}], confirmed: true, projectTarget: 'none' };
const good = {
  'share-preview': preview, 'share-create': expiry, 'share-list': {sessionId: uuid},
  'share-revoke': {id: '_'.repeat(22), byDevice: 'host.2'}, 'pane-sets-read': {},
  'pane-sets-save': {upsert: [record], removed: ['removed'], order: ['order'], revision: 1},
  'pane-sets-import': {sets: [record]}, 'transfer-export': {selection: {kind: 'notes', ids: 'all'}},
  'transfer-inspect': {packageId: 'pack', target: './relative'}, 'transfer-discard': {packageId: 'pack', side: 'in'},
  'transfer-export-cancel': {exportId: 'id'}, 'transfer-undo': {undoId: 'id'},
  'transfer-skill-candidates': {query: ''}, 'transfer-apply': apply,
};

function cases(seed, randomCount) {
  const result = [];
  const add = (kind, value, verdict) => result.push([kind, value, verdict]);
  const patch = (kind, key, values) => values.forEach(value => add(kind, {...good[kind], [key]: value}));
  const around = cap => [cap - 1, cap, cap + 1];
  const repeats = (cap, item) => around(cap).map(n => Array(n).fill(item));
  const unicode = n => '😀'.repeat(Math.floor(n / 2)) + '한'.repeat(n % 2);
  const textsAt = cap => around(cap).flatMap(n => ['x'.repeat(n), unicode(n), '\ud800'.repeat(n)]);
  for (const [kind, value] of Object.entries(good)) {
    add(kind, value, 0);
    for (const invalid of [undefined, null, 7, 'x', true, []]) add(kind, invalid);
    for (const key of Object.keys(value)) patch(kind, key, [undefined, null, 12, {}, [], false, 'bad']);
  }

  for (const n of [7, 8, 9, ...around(64)]) patch('share-create', 'draftId', ['_'.repeat(n)]);
  patch('share-create', 'expiryDays', [1, 6, 7, 8, 29, 30, 31, '7', 7.1, Infinity, NaN]);
  patch('share-create', 'confirmRaw', [true, false]);
  patch('share-create', 'byDevice', ['', '.', ':', '!', '가', ...textsAt(120)]);
  patch('share-revoke', 'id', [...around(22).map(n => '-'.repeat(n)), 'á'.repeat(22), '0'.repeat(22) + '\n']);
  for (const id of ['', 'x', ...textsAt(120), 'a:b.-_', 'not valid', null]) add('audit-id-ok', id);
  patch('share-preview', 'turnIds', [...repeats(100, uuid), [uuid, 'bad'], Array(100), Array(101), [undefined]]);
  patch('share-preview', 'files', [...repeats(20, file), Array(20), Array(21), [undefined], [null]]);
  for (const path of ['', ...textsAt(4096)]) patch('share-preview', 'files', [[{...file, path}]]);
  for (const now of [undefined, true, false, 1]) patch('share-preview', 'files', [[{...file, now}]]);
  add('share-preview', {...preview, turnIds: ['bad'], files: null}, 4);
  add('share-preview', {...preview, files: [{turnId: 'bad', path: '', now: false}]}, 7);
  add('share-preview', {...preview, files: [{...file, path: '', now: false}]}, 8);

  for (const b of [undefined, null, [], {}, '', 3.5, Infinity, NaN, false]) {
    add('pane-copy', {base: b, depth: 0});
    add('pane-copy', {base: 0, depth: b});
    patch('pane-sets-import', 'sets', [[{...record, auto: b}], [{...record, layout: b}]]);
    patch('pane-sets-save', 'revision', [b]);
  }
  for (const id of ['', ...textsAt(200)]) {
    patch('pane-sets-import', 'sets', [[{...record, id}]]);
    patch('pane-sets-save', 'removed', [[id]]);
    patch('pane-sets-save', 'order', [[id]]);
  }
  patch('pane-sets-import', 'sets', [...repeats(64, record), Array(1), [null], [{...record, copy: null}]]);
  patch('pane-sets-save', 'upsert', repeats(64, record));
  for (const key of ['removed', 'order']) patch('pane-sets-save', key, [...repeats(64, 'id'), Array(1)]);
  add('pane-sets-save', {upsert: [{...record, copy: {base: null, depth: null}}], removed: 0}, 9);
  add('pane-sets-save', {removed: null, order: null}, 12);

  for (const [kind, key, cap, item, required] of [
    ['notes', 'ids', 10000, 'id', false], ['boards', 'cardIds', 10000, 'id', false],
    ['folder', 'include', 10000, 'file', false], ['sessions', 'ids', 10000, 'id', true],
    ['skills', 'folders', 64, 'path', true], ['mcp', 'ids', 32, 'id', true], ['pane-sets', 'ids', 9, 'id', true],
  ]) {
    const extra = kind === 'folder' ? {path: 'x', git: false} : kind === 'boards' ? {boardId: 'board'} : {};
    for (const items of [undefined, null, [], [item], [''], Array(1), ...repeats(cap, item)]) {
      const verdict = items?.length === 0 && !required ? 0 : undefined;
      add('transfer-export', {selection: {kind, ...extra, [key]: items}}, verdict);
    }
  }
  for (const id of ['', '-', ...textsAt(200), 'some_id-a', 'a/b', 'a\n']) {
    patch('transfer-inspect', 'packageId', [id]);
    patch('transfer-apply', 'boardTarget', [id]);
    patch('transfer-apply', 'projectTarget', [id]);
  }
  for (const path of ['', ...textsAt(8192), '..', '\0', false]) {
    patch('transfer-inspect', 'target', [path]);
    patch('transfer-skill-candidates', 'query', [path]);
    patch('transfer-apply', 'target', [path]);
    add('transfer-export', {selection: {kind: 'folder', path, git: true}});
    add('transfer-export', {selection: {kind: 'skills', folders: [path]}});
  }
  for (const include of ['', ...textsAt(1024)]) {
    add('transfer-export', {selection: {kind: 'folder', path: 'x', include: [include], git: false}});
  }
  for (const withChildren of [undefined, true, false, 1]) {
    add('transfer-export', {selection: {kind: 'sessions', ids: ['id'], withChildren}});
  }
  for (const exportId of [undefined, 'id', 'bad/id']) {
    add('transfer-export', {selection: {kind: 'folder', path: 'x', git: true, exportId}});
  }
  patch('transfer-discard', 'side', ['in', 'out', 'OUT']);
  patch('transfer-apply', 'choices', [...repeats(500000, {key: '', choice: 'skip'}), Array(1), [null]]);
  for (const key of ['', ...textsAt(500), 1]) patch('transfer-apply', 'choices', [[{key, choice: 'create'}]]);
  for (const choice of [...picks, 'bad', 1]) patch('transfer-apply', 'choices', [[{key: 'x', choice}]]);
  add('transfer-apply', {...apply, choices: [{key: null, choice: null}], confirmed: false}, 5);
  add('transfer-apply', {...apply, choices: [{key: '', choice: null}], confirmed: false}, 6);
  add('transfer-apply', {...apply, confirmed: false, target: false}, 8);

  const random = max => {
    seed ^= seed << 13;
    seed ^= seed >>> 17;
    seed ^= seed << 5;
    return (seed >>> 0) % max;
  };
  const kinds = Object.keys(good);
  for (let i = 0; i < randomCount; i++) {
    const kind = kinds[random(kinds.length)];
    const value = {...good[kind]};
    const keys = Object.keys(value);
    for (const key of keys) {
      if (random(3) !== 0) continue;
      const pool = [undefined, null, true, 1.5, [], {}, '😀', '\udfff', uuid, value[key]];
      value[key] = pool[random(pool.length)];
    }
    add(kind, value);
  }
  return result;
}

const [lair, fixture, ...outputs] = process.argv.slice(2);
const {seed, random} = JSON.parse(readFileSync(fixture, 'utf8'));
const suite = cases(seed, random);
const ref = oracle(lair);
if (outputs[0] === '--wire') {
  // UTF-8 replaces each unpaired surrogate with one U+FFFD, preserving unit counts
  // and ASCII-only rejection. The original JS string stays in the oracle.
  const encode = value => Array.isArray(value) ? [value.length, ...value.map(encode)].join(' ')
    : string(value) ? Buffer.from(value).toString('hex') || '-' : String(Number(value));
  writeFileSync(outputs[1], suite.map(([kind, value]) =>
    [kind, ...fields(kind, value).map(encode)].join(' ')).join('\n') + '\n');
  console.log(suite.length);
} else {
  const wants = suite.map(([kind, value, exact]) => {
    if (kind === 'audit-id-ok') return [ref.AUDIT_ID_TEXT.test(text(value)), exact, undefined];
    if (kind === 'pane-copy') return [v.is(ref.paneSetCopySchema, value), exact, undefined];
    const result = ref[kind](value);
    const audit = ['share-create', 'share-revoke'].includes(kind)
      ? result?.byDevice !== undefined : undefined;
    return [result !== undefined, exact, audit];
  });
  console.log(JSON.stringify(outputs.map(path => {
    const lines = readFileSync(path, 'utf8').trimEnd().split('\n');
    assert.equal(lines.length, suite.length);
    let differences = 0;
    const examples = [];
    for (const [i, line] of lines.entries()) {
      const got = JSON.parse(line);
      const [accept, exact, audit] = wants[i];
      const kind = suite[i][0];
      const valid = kind === 'audit-id-ok' ? got === accept
        : (audit === undefined ? got === 0 : Array.isArray(got) && got[0] === 0) === accept
          && (exact === undefined || (audit === undefined ? got : got[0]) === exact)
          && (audit === undefined || got[1] === audit);
      if (!valid) {
        differences++;
        if (examples.length < 8) examples.push({i, kind, accept, exact, audit, got});
      }
    }
    return {differences, examples};
  })));
}
