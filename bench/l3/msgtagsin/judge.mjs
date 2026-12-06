import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { isAbsolute, join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

// Verbatim Lair b7af0679 excerpts. Validate each line before stripping types.
const PINNED = {
  "multi": [
    "src/backend/inputs/multi-send.ts",
    10,
    [
      "const stageSchema = v.object({ stageId: idSchema });",
      "const addSchema = v.object({",
      "  stageId: idSchema,",
      "  paths: v.custom<string[]>(value => Array.isArray(value) && value.length >= 1 && value.length <= ATTACHMENTS_PER_REQUEST",
      "    && value.every(path => typeof path === 'string' && path.length <= FILE_PATH_MAX && isAbsolute(path))),",
      "});",
      "const removeSchema = v.object({ stageId: idSchema, attachmentId: idSchema });",
      "const targetSchema = v.object({ sessionId: idSchema, requestId: idSchema, budgetSize: v.optional(v.picklist(BUDGET_SIZES)), terminal: v.optional(v.literal(true)) });",
      "const sendSchema = v.object({",
      "  stageId: v.optional(idSchema),",
      "  text: v.string(),",
      "  targets: v.custom<unknown[]>(value => Array.isArray(value) && value.length >= 1 && value.length <= PANES_MAX",
      "    && value.every(item => fits(targetSchema, item)) && new Set(value.map(item => (item as { sessionId: string }).sessionId)).size === value.length",
      "    && value.every(item => validId((item as { requestId: unknown }).requestId))",
      "    && new Set(value.map(item => (item as { requestId: string }).requestId)).size === value.length),",
      "});",
      "",
      "export const MULTI_SEND_INPUTS = {",
      "  'multi-stage-add': r => {",
      "    if (!fits(addSchema, r)) return undefined;",
      "    return { kind: 'multi-stage-add', stageId: r.stageId as string, paths: r.paths as string[] };",
      "  },",
      "  'multi-stage-remove': r => {",
      "    if (!fits(removeSchema, r)) return undefined;",
      "    return { kind: 'multi-stage-remove', stageId: r.stageId as string, attachmentId: r.attachmentId as string };",
      "  },",
      "  'multi-stage-clear': r => {",
      "    if (!fits(stageSchema, r)) return undefined;",
      "    return { kind: 'multi-stage-clear', stageId: r.stageId as string };",
      "  },",
      "  'multi-send': r => {",
      "    if (!fits(sendSchema, r)) return undefined;",
      "    return { kind: 'multi-send', ...(typeof r.stageId === 'string' ? { stageId: r.stageId } : {}), text: r.text as string,",
      "      targets: (r.targets as MultiSendTarget[]).map(item => ({ sessionId: item.sessionId, requestId: item.requestId,",
      "        ...(item.budgetSize ? { budgetSize: item.budgetSize } : {}), ...(item.terminal ? { terminal: true as const } : {}) })) };",
      "  },",
      "} satisfies InputReaders<'multi-stage-add' | 'multi-stage-remove' | 'multi-stage-clear' | 'multi-send'>;"
    ]
  ],
  "tags": [
    "src/backend/inputs/conversation-tags.ts",
    11,
    [
      "const colorSchema = v.custom<string>(value => normalizeConversationColor(value) !== undefined);",
      "const createTagSchema = v.object({ name: v.string(), color: colorSchema, sessionId: v.optional(idSchema) });",
      "const updateTagSchema = v.object({ tagId: idSchema, name: v.optional(v.nullable(v.string())), color: v.optional(colorSchema) });",
      "const deleteTagSchema = v.object({ tagId: idSchema });",
      "// tagId 칸은 반드시 있어야 한다: 빠짐은 거절, null 은 \"태그 없음\"이다(v.object 의 칸 검사가 undefined 를 걸러낸다).",
      "const setSessionTagSchema = v.object({ sessionId: idSchema, tagId: v.nullable(idSchema) });",
      "",
      "/** 태그 이름: 제어 문자가 없고 앞뒤 공백을 뺀 1~CONVERSATION_TAG_NAME_MAX 자여야 한다. 빼낸 이름을 돌려준다. */",
      "function tagName(value: string): string {",
      "  const name = value.trim();",
      "  if (CONTROL_CHARS.test(value) || name.length < 1 || name.length > CONVERSATION_TAG_NAME_MAX) {",
      "    throw new WireError(wire('wireWork.request.tagName', { max: CONVERSATION_TAG_NAME_MAX }), `태그 이름은 앞뒤 공백을 제외한 1~${CONVERSATION_TAG_NAME_MAX}자로 입력해 줘. 줄바꿈이나 제어 문자는 사용할 수 없어.`);",
      "  }",
      "  return name;",
      "}",
      "",
      "export const CONVERSATION_TAGS_INPUTS = {",
      "  'create-tag': r => {",
      "    if (!fits(createTagSchema, r)) return undefined;",
      "    return { kind: 'create-tag', name: tagName(r.name as string), color: normalizeConversationColor(r.color) as ConversationColor, ...(r.sessionId !== undefined ? { sessionId: r.sessionId as string } : {}) };",
      "  },",
      "  'update-tag': r => {",
      "    if (!fits(updateTagSchema, r)) return undefined;",
      "    if (r.name === undefined && r.color === undefined) throw new WireError(wire('wireWork.request.tagChange'), '태그의 이름이나 색 중 하나 이상을 바꿔 줘.');",
      "    return { kind: 'update-tag', tagId: r.tagId as string, ...(r.name !== undefined ? { name: r.name === null ? null : tagName(r.name as string) } : {}),",
      "      ...(r.color !== undefined ? { color: normalizeConversationColor(r.color) as ConversationColor } : {}) };",
      "  },",
      "  'delete-tag': r => {",
      "    if (!fits(deleteTagSchema, r)) return undefined;",
      "    return { kind: 'delete-tag', tagId: r.tagId as string };",
      "  },",
      "  'set-session-tag': r => {",
      "    if (!fits(setSessionTagSchema, r) || !('tagId' in r)) return undefined;",
      "    return { kind: 'set-session-tag', sessionId: r.sessionId as string, tagId: r.tagId as string | null };",
      "  },",
      "} satisfies InputReaders<ConversationTagsInputKind>;"
    ]
  ],
  "summary": [
    "src/backend/inputs/reply-summary.ts",
    8,
    [
      "const turnSchema = v.object({ sessionId: idSchema, turnId: idSchema });",
      "const deleteSchema = v.object({ sessionId: idSchema, turnId: idSchema, id: idSchema });",
      "const runSchema = v.object({ sessionId: idSchema, turnId: v.optional(idSchema), scope: v.optional(v.picklist(['reply', 'selection'])), text: v.optional(v.string()), refresh: v.optional(v.boolean()) });",
      "const settingsSetSchema = v.object({ models: plainObjectSchema });",
      "",
      "export const REPLY_SUMMARY_INPUTS = {",
      "  'reply-summary-list': r => {",
      "    if (!fits(sessionSchema, r)) return undefined;",
      "    return { kind: 'reply-summary-list', sessionId: r.sessionId as string };",
      "  },",
      "  'reply-summary-get': r => {",
      "    if (!fits(turnSchema, r)) return undefined;",
      "    return { kind: 'reply-summary-get', sessionId: r.sessionId as string, turnId: r.turnId as string };",
      "  },",
      "  'reply-summary-run': r => {",
      "    if (!fits(runSchema, r)) return undefined;",
      "    const scope = (r.scope ?? 'reply') as 'reply' | 'selection'; // scope 를 빼면 reply",
      "    // selection 은 text 가 필수이고, reply 는 text 를 받지 않는다(화면이 보낸 글을 믿지 않고 저장된 턴에서 읽는다).",
      "    if (scope === 'selection' ? typeof r.text !== 'string' : r.text !== undefined) return undefined;",
      "    return { kind: 'reply-summary-run', sessionId: r.sessionId as string, ...(r.turnId !== undefined ? { turnId: r.turnId as string } : {}), scope,",
      "      ...(scope === 'selection' ? { text: r.text as string } : {}), ...(r.refresh !== undefined ? { refresh: r.refresh as boolean } : {}) };",
      "  },",
      "  'reply-summary-delete': r => {",
      "    if (!fits(deleteSchema, r)) return undefined;",
      "    return { kind: 'reply-summary-delete', sessionId: r.sessionId as string, turnId: r.turnId as string, id: r.id as string };",
      "  },",
      "  'reply-summary-settings': () => ({ kind: 'reply-summary-settings' }),",
      "  'reply-summary-settings-set': r => {",
      "    if (!fits(settingsSetSchema, r)) return undefined;",
      "    // 엔진 id 마다 모델 id 하나. 모르는 엔진 id·모양이 틀린 모델 이름은 요청 전체를 거절한다.",
      "    const models: Partial<Record<string, string>> = {};",
      "    for (const [engine, model] of Object.entries(r.models as Record<string, unknown>)) {",
      "      if (!ENGINE_IDS.includes(engine as EngineId) || !validModel(model)) return undefined;",
      "      models[engine] = model as string;",
      "    }",
      "    return { kind: 'reply-summary-settings-set', models };",
      "  },",
      "} satisfies InputReaders<ReplySummaryInputKind>;"
    ]
  ],
  "browser": [
    "src/backend/inputs/browser-origins.ts",
    10,
    [
      "const originSchema = v.pipe(v.string(), v.maxLength(300), v.regex(/^https?:\\/\\/[^\\s/?#@\\\\]+$/i));",
      "const folderSchema = v.custom<string>(value => typeof value === 'string' && value.length <= FILE_PATH_MAX && isAbsolute(value));",
      "",
      "const listSchema = v.object({ folder: folderSchema, action: v.literal('list') });",
      "const removeSchema = v.object({ folder: folderSchema, action: v.literal('remove'), origin: originSchema });",
      "const removeGrantSchema = v.object({ folder: folderSchema, action: v.literal('remove-grant'), origin: originSchema, risk: v.picklist(BROWSER_ACTION_RISKS) });",
      "const setAllSchema =v.object({ folder: folderSchema, action: v.literal('set-all'), on: v.boolean() });",
      "",
      "// 승인 방식 읽기·바꾸기는 folder 가 없으면 이 컴퓨터 범위다. folder 가 있는데 모양이 틀리면 어느 모양에도 맞지 않아 거절한다(컴퓨터로 바꿔 받지 않는다).",
      "const riskModesSchema = v.object({ folder: v.optional(folderSchema), action: v.literal('risk-modes') });",
      "const setRiskModeSchema = v.object({ folder: v.optional(folderSchema), action: v.literal('set-risk-mode'), risk: v.picklist(BROWSER_ACTION_RISKS), mode: v.nullable(v.picklist(BROWSER_RISK_MODES)) });",
      "",
      "const idSchema = v.pipe(v.string(), v.minLength(1), v.maxLength(200));",
      "const allowBlockedSchema = v.object({ folder: folderSchema, action: v.literal('allow-blocked'), origin: originSchema, scope: v.picklist(['once', 'project']), sessionId: idSchema, turnId: idSchema, attemptId: idSchema });",
      "",
      "export const BROWSER_ORIGINS_INPUTS = {",
      "  'browser-origins': r => {",
      "    if (fits(allowBlockedSchema, r)) {",
      "      return { kind: 'browser-origins', folder: r.folder as string, action: 'allow-blocked', origin: r.origin as string, scope: r.scope as BrowserAllowBlockedScope,",
      "        sessionId: r.sessionId as string, turnId: r.turnId as string, attemptId: r.attemptId as string };",
      "    }",
      "    if (fits(riskModesSchema, r)) return { kind: 'browser-origins', ...(r.folder !== undefined ? { folder: r.folder as string } : {}), action: 'risk-modes' };",
      "    if (fits(setRiskModeSchema, r) && !BROWSER_ALWAYS_ASK_RISKS.has(r.risk as BrowserActionRisk)) {",
      "      return { kind: 'browser-origins', ...(r.folder !== undefined ? { folder: r.folder as string } : {}), action: 'set-risk-mode', risk: r.risk as BrowserActionRisk, mode: r.mode as BrowserRiskMode | null };",
      "    }",
      "    if (fits(listSchema, r)) return { kind: 'browser-origins', folder: r.folder as string, action: 'list' };",
      "    if (fits(removeSchema, r)) return { kind: 'browser-origins', folder: r.folder as string, action: 'remove', origin: r.origin as string };",
      "    if (fits(removeGrantSchema, r)) return { kind: 'browser-origins', folder: r.folder as string, action: 'remove-grant', origin: r.origin as string, risk: r.risk as BrowserActionRisk };",
      "    if (fits(setAllSchema, r)) return { kind: 'browser-origins', folder: r.folder as string, action: 'set-all', on: r.on as boolean };",
      "    return undefined;",
      "  },",
      "} satisfies InputReaders<BrowserOriginsInputKind>;"
    ]
  ],
  "regex": [
    "src/backend/inputs/common.ts",
    22,
    [
      "const MODEL_NAME = /^[a-z\\d][a-z\\d._:/[\\]-]{0,127}$/i;",
      "",
      "/** 대화·폴더 이름에 쓸 수 없는 줄바꿈·제어 문자(C0·DEL·C1·줄/문단 구분자). 편집 도구가 두 구분자의 정규식 이스케이프를 실제 문자로 풀어 쓰므로 문자열에서 만든다. */",
      "// eslint-disable-next-line no-control-regex",
      "export const CONTROL_CHARS = new RegExp('[\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f\\\\u2028\\\\u2029]');",
      "",
      "export const validId =(id: unknown) => typeof id === 'string' && identifier.test(id);",
      "export const validEffort = (effort: unknown) => typeof effort === 'string' && effort.length >= 1 && effort.length <= 40;",
      "export const validModel = (model: unknown) => typeof model === 'string' && MODEL_NAME.test(model);"
    ]
  ],
  "fileCap": [
    "src/backend/inputs/common.ts",
    42,
    [
      "export const FILE_PATH_MAX = 4096;"
    ]
  ],
  "fits": [
    "src/backend/inputs/common.ts",
    89,
    [
      "export function fits(schema: v.GenericSchema, value: unknown): boolean {",
      "  return v.is(schema, value);",
      "}"
    ]
  ],
  "commonSchema": [
    "src/backend/inputs/common.ts",
    94,
    [
      "export const idSchema = v.pipe(v.string(), v.regex(identifier));",
      "/** 대화 번호 칸 하나만 보는 요청. */",
      "export const sessionSchema = v.object({ sessionId: idSchema });"
    ]
  ],
  "plain": [
    "src/backend/inputs/common.ts",
    113,
    [
      "export const plainObjectSchema = v.custom<Record<string, unknown>>(value => value !== null && typeof value === 'object' && !Array.isArray(value));"
    ]
  ],
  "identifier": [
    "src/backend/requests/common.ts",
    71,
    [
      "export const identifier = /^[a-f\\d]{8}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{12}$/i;"
    ]
  ],
  "attachments": [
    "src/shared/session-run.ts",
    7,
    [
      "export const ATTACHMENTS_PER_REQUEST = 16;"
    ]
  ],
  "panes": [
    "src/shared/session-run.ts",
    11,
    [
      "export const PANES_MAX = 16;"
    ]
  ],
  "risks": [
    "src/shared/schedule-lists.ts",
    28,
    [
      "export const BROWSER_ACTION_RISKS = ['payment', 'delete', 'send', 'account', 'submit', 'unknown', 'credential', 'upload'] as const;"
    ]
  ],
  "budgets": [
    "src/shared/schedule-lists.ts",
    35,
    [
      "export const BUDGET_SIZES = [1, 2, 4, 8, 'unlimited'] as const;"
    ]
  ],
  "modes": [
    "src/shared/browser-origins.ts",
    20,
    [
      "export const BROWSER_RISK_MODES = ['ask', 'site', 'allow'] as const;"
    ]
  ],
  "always": [
    "src/shared/browser-origins.ts",
    26,
    [
      "export const BROWSER_ALWAYS_ASK_RISKS: ReadonlySet<BrowserActionRisk> = new Set();"
    ]
  ],
  "engines": [
    "src/shared/contracts.ts",
    472,
    [
      "export const ENGINE_IDS: readonly EngineId[] = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];"
    ]
  ],
  "colors": [
    "src/shared/conversation-color.ts",
    5,
    [
      "export const CONVERSATION_COLORS = ['red', 'orange', 'amber', 'yellow', 'lime', 'green', 'emerald', 'teal', 'sky', 'blue', 'indigo', 'violet', 'purple', 'pink', 'brown', 'gray'] as const;"
    ]
  ],
  "legacy": [
    "src/shared/conversation-color.ts",
    9,
    [
      "export const CONVERSATION_LEGACY_COLORS = ['sand', 'moss', 'slate', 'lavender', 'rose', 'stone', 'clay', 'olive', 'plum'] as const;"
    ]
  ],
  "hex": [
    "src/shared/conversation-color.ts",
    13,
    [
      "export const CONVERSATION_HEX_PATTERN = /^#[0-9a-f]{6}$/;"
    ]
  ],
  "tagCap": [
    "src/shared/conversation-color.ts",
    25,
    [
      "export const CONVERSATION_TAG_NAME_MAX = 24;"
    ]
  ],
  "color": [
    "src/backend/conversation-color.ts",
    4,
    [
      "const PRESETS: readonly unknown[] = CONVERSATION_COLORS;",
      "const LEGACY: readonly unknown[] = CONVERSATION_LEGACY_COLORS;",
      "",
      "/** 값이 16색 프리셋, 옛 색, 소문자 #rrggbb 중 하나인가. 대문자 hex 는 normalizeConversationColor 로 먼저 맞춘다. */",
      "export function isConversationColor(value: unknown): value is ConversationColor {",
      "  return typeof value === 'string' && (PRESETS.includes(value) || LEGACY.includes(value) || CONVERSATION_HEX_PATTERN.test(value));",
      "}",
      "",
      "/** 프리셋·옛 색은 그대로, hex 는 소문자로 맞춘 색. 그 밖의 값은 undefined. */",
      "export function normalizeConversationColor(value: unknown): ConversationColor | undefined {",
      "  if (typeof value !== 'string') return undefined;",
      "  const lower = /^#[0-9a-fA-F]{6}$/.test(value) ? value.toLowerCase() : value;",
      "  return isConversationColor(lower) ? lower : undefined;",
      "}"
    ]
  ]
};
const [tree, wireFile, expectedFile, seed, randomCount] = process.argv.slice(2);
const files = new Map();
const pieces = {};
for (const [name, [path, line, expected]] of Object.entries(PINNED)) {
  if (!files.has(path)) files.set(path, readFileSync(join(tree, path), 'utf8').split(/\r?\n/u));
  const lines = files.get(path).slice(line - 1, line - 1 + expected.length);
  expected.forEach((text, index) => assert.equal(lines[index], text, `${path}:${line + index}`));
  pieces[name] = lines.join('\n').replace(/^export /gm, '');
}

const object = value => value !== null && typeof value === 'object';
const string = value => typeof value === 'string';
const v = {
  object: fields => value => object(value) && Object.entries(fields).every(([key, test]) => test(value[key])),
  string: () => string,
  boolean: () => value => typeof value === 'boolean',
  pipe: (...tests) => value => tests.every(test => test(value)),
  regex: re => value => re.test(value),
  minLength: n => value => value.length >= n,
  maxLength: n => value => value.length <= n,
  literal: expected => value => value === expected,
  picklist: values => value => values.includes(value),
  custom: test => test,
  optional: test => value => value === undefined || test(value),
  nullable: test => value => value === null || test(value),
  is: (test, value) => test(value),
};
class WireError extends Error {
  constructor(key) { super(key); this.key = key; }
}
const wire = key => key;
function evaluate(names, result, bindings) {
  const source = names.map(name => pieces[name]).join('\n') + '\nreturn ' + result;
  // TS stripping expects a script rather than the body of a Function.
  const wrapped = '(function(' + Object.keys(bindings).join(',') + ') {\n' + source + '\n})';
  return (0, eval)(stripTypeScriptTypes(wrapped))(...Object.values(bindings));
}
const common = evaluate(
  ['identifier', 'regex', 'fileCap', 'fits', 'commonSchema', 'plain', 'attachments', 'panes',
    'risks', 'budgets', 'modes', 'always', 'engines', 'colors', 'legacy', 'hex', 'tagCap', 'color'],
  '{validId, validModel, FILE_PATH_MAX, fits, idSchema, sessionSchema, plainObjectSchema, CONTROL_CHARS, ' +
  'ATTACHMENTS_PER_REQUEST, PANES_MAX, BROWSER_ACTION_RISKS, BUDGET_SIZES, BROWSER_RISK_MODES, ' +
  'BROWSER_ALWAYS_ASK_RISKS, ENGINE_IDS, CONVERSATION_TAG_NAME_MAX, normalizeConversationColor}', {v});
const bindings = { ...common, v, isAbsolute, WireError, wire };
const browserBindings = { ...bindings };
delete browserBindings.idSchema;
const readers = Object.assign({},
  evaluate(['multi'], 'MULTI_SEND_INPUTS', bindings),
  evaluate(['tags'], 'CONVERSATION_TAGS_INPUTS', bindings),
  evaluate(['summary'], 'REPLY_SUMMARY_INPUTS', bindings),
  evaluate(['browser'], 'BROWSER_ORIGINS_INPUTS', browserBindings));

const shapes = [["multi-stage-add",["stageId"]],["multi-stage-remove",["stageId","attachmentId"]],["multi-stage-clear",["stageId"]],["multi-send",["stageId","text"]],["create-tag",["name","color","sessionId"]],["update-tag",["tagId","name","color"]],["delete-tag",["tagId"]],["set-session-tag",["sessionId","tagId"]],["reply-summary-list",["sessionId"]],["reply-summary-get",["sessionId","turnId"]],["reply-summary-run",["sessionId","turnId","scope","text","refresh"]],["reply-summary-delete",["sessionId","turnId","id"]],["reply-summary-settings",[]],["reply-summary-settings-set",[]],["allow-blocked",["folder","origin","scope","sessionId","turnId","attemptId"]],["risk-modes",["folder"]],["set-risk-mode",["folder","risk","mode"]],["list",["folder"]],["remove",["folder","origin"]],["remove-grant",["folder","origin","risk"]],["set-all",["folder","on"]]];
const id = i => 'abcdef00-1234-abcd-5678-' + i.toString(16).padStart(12, '0');
const target = i => ({ sessionId: id(i), requestId: id(100 + i) });
const many = n => Array.from({ length: n }, (_, i) => target(i));
const attach = n => Array.from({ length: n }, (_, i) => '/a/' + i);
const browser = (action, fields = {}) => ({ action, folder: '/x', ...fields });
const blocked = browser('allow-blocked', {
  origin: 'https://host', scope: 'project', sessionId: 's', turnId: 't', attemptId: 'a',
});
const fixtures = [];
const add = (kind, request, code) => fixtures.push({kind, request, code});
const bro = (action, fields, code) => add('browser-origins', browser(action, fields), code);
const send = (targets, code, fields = {}) => add('multi-send', { text: '', targets, ...fields }, code);
const stage = { stageId: id(0) };
const tag = { tagId: id(0) };
const session = { sessionId: id(1) };
const turn = { ...session, turnId: id(2) };
const origin = 'hTtPs://a';
const valid = [
  {...stage, paths: ['/x']}, {...stage, attachmentId: id(3)}, stage, {text: '', targets: many(1)},
  {name: '  😀한  ', color: '#ABCDEF'}, {...tag, name: null}, tag, {...session, tagId: null},
  session, turn, session, {...turn, id: id(3)}, {}, {models: {codex: 'a:b[1m]'}},
  blocked, {action: 'risk-modes'}, {action: 'set-risk-mode', risk: 'payment', mode: null},
  browser('list'), browser('remove', {origin}), browser('remove-grant', {origin, risk: 'upload'}),
  browser('set-all', {on: false}),
];
shapes.forEach(([kind, keys], index) => {
  const op = index < 14 ? kind : 'browser-origins';
  add(op, valid[index], 0);
  if (index < 14) add(op, null, kind === 'reply-summary-settings' ? 0 : 1);
  for (const field of keys) {
    for (const value of [undefined, null, 4, true, false, {}, [], '', 'bad']) {
      add(op, {...valid[index], [field]: value});
    }
  }
});
for (const n of [0, 1, 15, 16, 17]) {
  send(many(n), n === 0 || n > 16 ? 9 : 0);
  add('multi-stage-add', {...stage, paths: attach(n)}, n === 0 || n > 16 ? 6 : 0);
}
send({}, 8);
send([null], 10);
send([{...target(0), sessionId: 'bad'}], 11);
send([{...target(0), requestId: 'bad'}], 12);
for (const budgetSize of [1, 2, 4, 8, 'unlimited', '1', 0, -1, 1.5, 2 ** 53, 16, null, true, {}, []]) {
  send([{...target(0), budgetSize}], common.BUDGET_SIZES.includes(budgetSize) ? 0 : 13);
}
send([{...target(0), terminal: false}], 14);
send([{...target(0), terminal: true}], 0);
send([target(0), {...target(1), sessionId: id(0)}], 15);
send([target(0), {...target(1), requestId: id(100)}], 16);
send([target(0), target(0)], 15);
send([target(0), target(0), {...target(1), terminal: false}], 14);
send([target(0), {...target(0), sessionId: id(0).toUpperCase(), requestId: id(100).toUpperCase()}], 0);
send({}, 4, {text: 55});
send({}, 2, {stageId: 'bad', text: 55});
add('multi-stage-add', {...stage, paths: 'x'}, 5);
for (const path of ['relative', '/a\0b', '/a\n', '/한😀', 'C:\\path', null]) {
  const absolute = string(path) && isAbsolute(path);
  add('multi-stage-add', {...stage, paths: ['/valid', path]}, absolute ? 0 : 7);
  bro('list', {folder: path}, absolute ? 0 : 33);
}
const pad = (n, char) => char.repeat(Math.floor(n / char.length)) + 'x'.repeat(n % char.length);
for (const char of ['a', '한', '😀']) {
  for (const n of [4095, 4096, 4097]) {
    const path = '/' + pad(n - 1, char);
    add('multi-stage-add', {...stage, paths: [path]}, n <= 4096 ? 0 : 7);
    bro('list', {folder: path}, n <= 4096 ? 0 : 33);
  }
  for (const n of [0, 1, 23, 24, 25]) {
    add('create-tag', {name: '　' + pad(n, char) + '\uFEFF', color: 'blue'}, n === 0 || n > 24 ? 20 : 0);
  }
  for (const n of [299, 300, 301]) bro('remove', {origin: 'https://' + pad(n - 8, char)}, n > 300 ? 34 : 0);
  for (const n of [0, 1, 199, 200, 201]) {
    for (const [field, code] of [['sessionId',36], ['turnId',37], ['attemptId',38]]) {
      add('browser-origins', {...blocked, [field]: pad(n, char)}, n === 0 || n > 200 ? code : 0);
    }
  }
}
for (const cp of [9,10,11,12,13,32,0x85,0xa0,0x1680,0x180e,
  ...Array.from({length:11}, (_, i) => 0x2000+i),0x200b,0x2028,0x2029,
  0x202f,0x205f,0x3000,0xfeff,0x7f,0x9f,0]) {
  const char = String.fromCodePoint(cp);
  add('create-tag', {name: char + 'a' + char, color: 'sand'}, common.CONTROL_CHARS.test(char) ? 20 : 0);
  bro('remove', {origin: 'http://a' + char}, /\s/u.test(char) ? 34 : 0);
}
for (const host of ['', 'a', 'a/b', 'a@b', 'a?b', 'a#b', 'a\\b', '[::1]:123', ':', '☎', '\ud800']) {
  bro('remove', {origin: 'http://' + host});
}
for (const value of ['http://a', 'https://a', 'HTTPS://a', 'http:/a', 'ftp://a', 'ſttps://a', 'http://a\n']) {
  bro('remove', {origin: value});
}
for (const risk of [...common.BROWSER_ACTION_RISKS, 'bad', '', null]) {
  for (const mode of [...common.BROWSER_RISK_MODES, null, undefined, 'bad']) {
    bro('set-risk-mode', {risk, mode});
    add('browser-origins', {action:'set-risk-mode', risk, mode});
  }
}
add('browser-origins', {action:'bogus', folder:'/x'}, 44);
add('browser-origins', null, 1);
add('browser-origins', {...blocked, scope: 'all'}, 35);
bro('set-risk-mode', {risk: 'bad', mode: 'bad'}, 39);
bro('set-risk-mode', {risk: 'payment', mode: 'bad'}, 40);
bro('set-all', {on: 'false'}, 42);
for (const name of ['a' + ' '.repeat(22) + 'b', 'a' + ' '.repeat(23) + 'b', ' x' + ' '.repeat(100),
  '\ud800', '\udc00a', '  \ud800😀  ']) add('create-tag', {name, color:'blue'});
add('create-tag', {name: '', color:'bad', sessionId:'bad'}, 18);
add('create-tag', {name: '', color:'blue', sessionId:'bad'}, 19);
add('create-tag', {name: true, color:'bad'}, 17);
add('update-tag', tag, 22);
add('update-tag', {...tag, name:null}, 0);
add('update-tag', {...tag, name:'\n', color:'bad'}, 18);
add('set-session-tag', session, 21);
add('set-session-tag', {...session, tagId:null}, 0);
for (const scope of [undefined, 'reply', 'selection', null, 'bad']) {
  for (const text of [undefined, '', 'x', false, null]) {
    for (const refresh of [undefined, false, true, 0]) add('reply-summary-run', {...session, scope, text, refresh});
  }
}
add('reply-summary-run', {...session, scope:'selection'}, 27);
add('reply-summary-run', {...session, text:'x'}, 28);
add('reply-summary-run', {...session, scope:'bad', text:false, refresh:0}, 24);
add('reply-summary-run', {...session, scope:'selection', text:false, refresh:0}, 25);
add('reply-summary-run', {...session, scope:'selection', refresh:0}, 26);
add('reply-summary-settings-set', {models: []}, 30);
add('reply-summary-settings-set', {models: {}}, 0);
add('reply-summary-settings-set', {models: {bogus: ''}}, 31);
add('reply-summary-settings-set', {models: {codex: 1, bogus: 'a'}}, 32);
for (const model of ['x'.repeat(127), 'x'.repeat(128), 'x'.repeat(129), 'a:b[1m]/_-.,', 'A:b[1m]/_-.',
  '-', '[x]', 'é', 'a한', 'x\n', 'x😀', '', null]) {
  for (const engine of common.ENGINE_IDS) add('reply-summary-settings-set', {models: {[engine]: model}});
}

let state = Number(seed) >>> 0;
function pick(values) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return values[(state >>> 8) % values.length];
}
for (let i = 0; i < Number(randomCount); i++) {
  const index = pick(shapes.map((_, i) => i));
  const [kind, fields] = shapes[index];
  const request = {...valid[index]};
  if (fields.length) request[pick(fields)] = pick([undefined, null, true, 1, {}, [], '한', '😀', id(i), '/a', origin, 'x\n']);
  if (kind === 'multi-send') request.targets = pick([[], [null], many(1), many(16), many(17), [target(i), target(i)]]);
  if (kind === 'multi-stage-add') request.paths = pick([[], [null], ['/한'], attach(16), attach(17)]);
  if (kind === 'reply-summary-settings-set') request.models = pick([{}, [], {codex:'x'}, {grok:'😀'}, {unknown:'a'}]);
  add(index < 14 ? kind : 'browser-origins', request);
}

const hex = value => Buffer.from(string(value) ? value : '', 'utf8').toString('hex') || '-';
const enc = (value, field) => {
  if (value === undefined) return 0;
  if (value === null) return 2;
  if (field === 'color' && common.normalizeConversationColor(value) !== undefined) return 5;
  if (field === 'folder' && string(value) && isAbsolute(value)) return 6;
  if (field === 'budgetSize' && Number.isSafeInteger(value)) return 7;
  if (string(value)) return 1;
  if (value === true) return 3;
  if (value === false) return 4;
  return 8;
};
function payload(kind, request) {
  const r = request ?? {};
  const index = kind === 'browser-origins'
    ? shapes.findIndex(([name], i) => i >= 14 && name === r.action)
    : shapes.findIndex(([name]) => name === kind);
  const keys = shapes[index]?.[1] ?? [];
  const fields = Array.from({length:6}, (_, i) => keys[i]);
  const values = fields.map(key => key === undefined ? undefined : r[key]);
  const out = [index + 1, Number(object(request)), ...values.map(hex),
    ...values.map((value, i) => enc(value, fields[i]))];
  if (kind === 'multi-stage-add') {
    const paths = Array.isArray(r.paths) ? r.paths : [];
    out.push(Number(Array.isArray(r.paths)), paths.length);
    for (const path of paths) out.push(hex(path), enc(path, 'folder'));
  }
  if (kind === 'multi-send') {
    const targets = Array.isArray(r.targets) ? r.targets : [];
    out.push(Number(Array.isArray(r.targets)), targets.length);
    for (const item of targets) {
      out.push(hex(item?.sessionId), hex(item?.requestId), hex(item?.budgetSize),
        Number(object(item)), enc(item?.budgetSize, 'budgetSize'),
        Number.isSafeInteger(item?.budgetSize) ? item.budgetSize : 0, enc(item?.terminal));
    }
  }
  if (kind === 'reply-summary-settings-set') {
    const plain = common.plainObjectSchema(r.models);
    const entries = plain ? Object.entries(r.models) : [];
    out.push(Number(plain), entries.length);
    for (const [key, value] of entries) out.push(hex(key), hex(value));
  }
  return out.join(' ');
}
const expected = fixtures.map(({kind, request, code}) => {
  let result;
  let raw;
  try {
    result = readers[kind](request);
    raw = result === undefined ? -1 : 0;
  } catch (error) {
    if (!(error instanceof WireError)) throw error;
    raw = { 'wireWork.request.tagName':20, 'wireWork.request.tagChange':22 }[error.key];
    assert.notEqual(raw, undefined);
  }
  if (code !== undefined) assert.equal(raw === -1 ? (code > 0 && code !== 20 && code !== 22) : raw === code, true,
    JSON.stringify({kind, request, code, raw}));
  return [kind, code ?? raw, string(result?.name) ? hex(result.name) : '-'];
});
writeFileSync(wireFile, fixtures.map(({kind, request}) => payload(kind, request)).join('\n') + '\n');
writeFileSync(expectedFile, JSON.stringify(expected));
