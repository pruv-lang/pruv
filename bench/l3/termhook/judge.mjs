import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [tree, casesFile, ...args] = process.argv.slice(2);
const pinned = [
  [
    "terminal",
    "src/backend/engine-terminal.ts",
    129,
    [
      "/** 훅 사건 하나를 이름·CLI 대화 번호·요청 글로 줄인다. 이름은 엔진마다 다른 표기(SessionStart·session_start 등)를 맞춘다. */",
      "export interface HookEvent { name: string; session?: string; prompt?: string; notification?: string }",
      "export function parseHookEvent(line: string): HookEvent | undefined {",
      "  let value: unknown;",
      "  try { value = JSON.parse(line); } catch { return undefined; }",
      "  if (!value || typeof value !== 'object' || Array.isArray(value)) return undefined;",
      "  const v = value as Record<string, unknown>;",
      "  const text = (item: unknown) => typeof item === 'string' && item ? item : undefined;",
      "  const name = String(v.hook_event_name ?? v.hookEventName ?? v.type ?? '').replace(/[-_\\s]/g, '').toLowerCase();",
      "  if (!name) return undefined;",
      "  const session = text(v.session_id) ?? text(v.sessionId) ?? text(v['thread-id']);",
      "  const inputs = v['input-messages'];",
      "  const prompt = text(v.prompt) ?? (Array.isArray(inputs) ? text(inputs.at(-1)) : undefined);",
      "  return { name, ...(session && /^[\\w-]{1,200}$/.test(session) ? { session } : {}), ...(prompt ? { prompt } : {}),",
      "    ...(text(v.notification_type) ? { notification: text(v.notification_type) } : {}) };",
      "}",
      "",
      "/**",
      " * 사건으로 터미널 칸을 고친다(같은 문서 4번). 바뀌었으면 true. 시작 사건의 번호가 지금 번호와 다르면(Claude /clear 등) 새 번호를 적고",
      " * 첫 요청 전으로 돌린다. firstPrompt는 이번 사건이 이 CLI 대화의 첫 요청이었는지다(제목을 정할 때).",
      " */",
      "export function applyHookEvent(terminal: EngineTerminal, event: HookEvent, now: string): { changed: boolean; firstPrompt?: string } {",
      "  const before = JSON.stringify(terminal);",
      "  let firstPrompt: string | undefined;",
      "  const set = (state: EngineTerminal['state']) => { if (terminal.state !== state) { terminal.state = state; terminal.stateAt = now; } };",
      "  switch (event.name) {",
      "    case 'sessionstart':",
      "      if (event.session && event.session !== terminal.cliSession) { terminal.cliSession = event.session; terminal.started = false; }",
      "      set('waiting');",
      "      break;",
      "    case 'userpromptsubmit':",
      "      if (!terminal.started) firstPrompt = event.prompt;",
      "      terminal.started = true;",
      "      if (event.prompt) terminal.lastPrompt = event.prompt.split('\\n').map(line => line.trim()).find(Boolean)?.slice(0, 200);",
      "      set('working');",
      "      break;",
      "    case 'posttooluse':",
      "      if (terminal.state === 'asking') set('working');",
      "      break;",
      "    case 'permissionrequest':",
      "      set('asking');",
      "      break;",
      "    case 'notification':",
      "      if (event.notification === 'permission_prompt') set('asking');",
      "      break;",
      "    case 'stop': case 'stopfailure': case 'agentturncomplete':",
      "      set('waiting');",
      "      terminal.doneAt = now;",
      "      break;",
      "    case 'sessionend':",
      "      set('ended');",
      "      break;",
      "    default:",
      "      return { changed: false };",
      "  }",
      "  return { changed: JSON.stringify(terminal) !== before, ...(firstPrompt ? { firstPrompt } : {}) };",
      "}"
    ]
  ],
  [
    "files",
    "src/backend/inputs/session-files.ts",
    6,
    [
      "",
      "/** 미사용 사본 지우기 한 번의 개수 한도. */",
      "const UNUSED_REMOVE_MAX = 500;",
      "",
      "// 스키마는 모양 판정(fits)에만 쓴다. 반환 객체는 아래 함수가 만든다.",
      "const queryTextSchema = v.pipe(v.string(), v.maxLength(SEARCH_NAME_MAX));",
      "const sourceSchema = v.picklist(SESSION_FILE_SOURCES);",
      "const kindTextSchema = v.pipe(v.string(), v.maxLength(20));",
      "const flagSchema = v.boolean();",
      "const sinceSchema = v.pipe(v.string(), v.minLength(1), v.maxLength(200));",
      "const unusedTargetSchema = v.object({ sessionId: idSchema, attachmentId: idSchema, name: v.pipe(v.string(), v.minLength(1), v.maxLength(255)) });",
      "",
      "/** 파일함 거름 입력 확인. 검색어 한도는 작업 폴더 찾기와 같은 200자다. */",
      "export function sessionFileFilter(value: unknown): SessionFileFilter {",
      "  const filter = value && typeof value === 'object' ? value as Record<string, unknown> : {};",
      "  const { query = '', source = '', kind = '', hideBroken = false, unused = false, forRestart = false, since } = filter;",
      "  if (!fits(queryTextSchema, query)) refuseSearchName();",
      "  if (!fits(sourceSchema, source)) throw new WireError(wire('wireWork.request.files.source'), '파일 출처가 올바르지 않아.');",
      "  if (!fits(kindTextSchema, kind)) throw new WireError(wire('wireWork.request.files.kind'), '파일 종류가 올바르지 않아.');",
      "  if (!fits(flagSchema, hideBroken)) throw new WireError(wire('wireWork.request.files.hideBroken'), '숨기기 값이 올바르지 않아.');",
      "  if (!fits(flagSchema, unused)) throw new WireError(wire('wireWork.request.files.unused'), '미사용 파일 보기 값이 올바르지 않아.');",
      "  if (!fits(flagSchema, forRestart)) throw new WireError(wire('wireWork.request.files.forRestart'), '새로 시작 조회 값이 올바르지 않아.');",
      "  // 지난 응답의 stamp 는 최적화 힌트라 형식이 어긋나면 받지 않고 전체를 다시 확인한다(docs/notes/files-and-work-materials-2026-10-10.md 묶음 1 설계 3번).",
      "  const sinceStamp = fits(sinceSchema, since) ? since as string : undefined;",
      "  return { query: (query as string).trim(), source: source as SessionFileSource, kind: kind as string, hideBroken: hideBroken as boolean, unused: unused as boolean,",
      "    ...(forRestart ? { forRestart: forRestart as boolean } : {}), ...(sinceStamp ? { since: sinceStamp } : {}) };",
      "}",
      "",
      "/** 사본 자리 열쇠 \"대화 번호/첨부 번호\"(소문자). 사본은 늘 그 대화 번호 폴더 아래에 있다(docs/notes/unused-cleanup-2026-09-26.md 1번). */",
      "export const copyKey = (sessionId: string, attachmentId: string) => `${sessionId}/${attachmentId}`.toLowerCase();",
      "",
      "/** 미사용 사본 지우기 대상 확인. 한 번에 500개까지, 같은 사본은 한 번만 센다(같은 노트 3번). */",
      "export function unusedTargets(value: unknown): UnusedFileTarget[] {",
      "  if (!Array.isArray(value) || !value.length) throw new WireError(wire('wireWork.request.files.removeNone'), '지울 파일을 골라 줘.');",
      "  if (value.length > UNUSED_REMOVE_MAX) throw new WireError(wire('wireWork.request.files.removeLimit', { limit: UNUSED_REMOVE_MAX }), '한 번에 500개까지 지울 수 있어.');",
      "  const seen = new Set<string>();",
      "  const targets: UnusedFileTarget[] = [];",
      "  for (const item of value) {",
      "    const target = item && typeof item === 'object' ? item as Record<string, unknown> : {};",
      "    if (!fits(unusedTargetSchema, target)) throw new WireError(wire('wireWork.request.files.removeTarget'), '지울 파일 정보가 올바르지 않아.');",
      "    const sessionId = target.sessionId as string;",
      "    const attachmentId = target.attachmentId as string;",
      "    const key = copyKey(sessionId, attachmentId);",
      "    if (seen.has(key)) continue;",
      "    seen.add(key);",
      "    targets.push({ sessionId, attachmentId, name: target.name as string });",
      "  }",
      "  return targets;",
      "}"
    ]
  ],
  [
    "max",
    "src/backend/inputs/common.ts",
    44,
    [
      "export const SEARCH_NAME_MAX = 200;"
    ]
  ],
  [
    "id",
    "src/backend/requests/common.ts",
    70,
    [
      "export const identifier = /^[a-f\\d]{8}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{12}$/i;"
    ]
  ],
  [
    "sources",
    "src/shared/schedule-lists.ts",
    12,
    [
      "export const FILE_FILTER_SOURCES = ['', 'attachment', 'result', 'changed'] as const;"
    ]
  ],
  [
    "contract",
    "src/shared/contracts.ts",
    1066,
    [
      "export type EngineTerminalState = 'working' | 'waiting' | 'asking' | 'ended';",
      "export interface EngineTerminal {",
      "  /** CLI 대화 번호. Claude·Grok은 앱이 정해 넘기고, Codex는 훅이 알린다(같은 문서 3번). */",
      "  cliSession?: string;",
      "  /** CLI가 그 번호로 대화를 시작했다(첫 요청 훅). 이어 열기는 이때만 한다. */",
      "  started?: boolean;",
      "  state?: EngineTerminalState;",
      "  stateAt?: string;",
      "  /** 마지막 요청의 첫 줄 */",
      "  lastPrompt?: string;",
      "  /** 마지막으로 턴이 끝난 시각(확인할 일의 결과) */",
      "  doneAt?: string;",
      "  /** 마지막으로 CLI를 띄운 시각(Codex 대화 번호 찾기) */",
      "  launchedAt?: string;",
      "}"
    ]
  ],
  [
    "alias",
    "src/shared/workspace-files-types.ts",
    17,
    [
      "export { FILE_FILTER_SOURCES as SESSION_FILE_SOURCES } from './schedule-lists';"
    ]
  ]
];
const checked = {};
for (const [tag, path, start, lines] of pinned) {
  const file = readFileSync(join(tree, path), 'utf8').split(/\r?\n/);
  for (const [i, line] of lines.entries()) {
    assert.equal(file[start + i], line, path + ':' + (start + i + 1));
  }
  checked[tag] = lines.join('\n');
}

function strip(source) {
  return source
    .replace(/^export interface HookEvent .*$/m, '')
    .replace(/\bexport /g, '')
    .replace(/parseHookEvent\(line: string\): HookEvent \| undefined/, 'parseHookEvent(line)')
    .replace(/applyHookEvent\(terminal: EngineTerminal, event: HookEvent, now: string\): \{ changed: boolean; firstPrompt\?: string \}/, 'applyHookEvent(terminal, event, now)')
    .replace(/sessionFileFilter\(value: unknown\): SessionFileFilter/, 'sessionFileFilter(value)')
    .replace(/unusedTargets\(value: unknown\): UnusedFileTarget\[\]/, 'unusedTargets(value)')
    .replace(/: (?:unknown|string \| undefined|UnusedFileTarget\[\])(?=[; =])/g, '')
    .replace(/: (?:unknown|string|EngineTerminal\['state'\])(?=[,)])/g, '')
    .replace(/ as Record<string, unknown>| as (?:SessionFileSource|string|boolean|const)\b/g, '')
    .replace(/new Set<string>/g, 'new Set');
}

// Supply only the schema operations and error keys used by the pinned functions.
const v = {
  pipe: (...predicates) => value => predicates.every(test => test(value)),
  string: () => value => typeof value === 'string',
  boolean: () => value => typeof value === 'boolean',
  maxLength: max => value => value.length <= max,
  minLength: min => value => value.length >= min,
  picklist: items => value => items.includes(value),
  object: fields => value => !Array.isArray(value) &&
    Object.entries(fields).every(([key, test]) => test(value[key])),
};
const prelude = strip([checked.max, checked.id, checked.sources].join('\n')) +
  '\nconst SESSION_FILE_SOURCES = FILE_FILTER_SOURCES;\n' +
  'const idSchema = x => typeof x === "string" && identifier.test(x);';
const {parseHookEvent, applyHookEvent, sessionFileFilter, copyKey, unusedTargets} =
  Function('v', 'fits', 'refuseSearchName', 'WireError', 'wire',
    prelude + '\n' + strip(checked.terminal + '\n' + checked.files) +
    '\nreturn {parseHookEvent, applyHookEvent, sessionFileFilter, copyKey, unusedTargets};'
  )(v, (test, x) => test(x), () => { throw new Error('query'); }, Error, key => key);

const events = ['', 'sessionstart', 'userpromptsubmit', 'posttooluse', 'permissionrequest',
  'notification', 'stop', 'stopfailure', 'agentturncomplete', 'sessionend'];
const states = [undefined, 'working', 'waiting', 'asking', 'ended'];
const startedValues = [undefined, false, true];
const text = value => typeof value === 'string' ? value : '';
const hex = s => Buffer.from(s).toString('hex');
const token = s => hex(s) || '-';
const flag = x => Number(Boolean(x));
const prop = (obj, key) => Object.hasOwn(obj, key);
const tag = (value, type) => value === undefined ? 0 : typeof value === type ? 1 : 2;
const code = name => Math.max(0, events.indexOf(name));
const asciiLower = s => s.replace(/[A-Z]/g, c => c.toLowerCase());
const equal = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const filterErrors = ['query', ...['source', 'kind', 'hideBroken', 'unused', 'forRestart']
  .map(key => 'wireWork.request.files.' + key)];
const targetErrors = ['removeNone', 'removeLimit', 'removeTarget']
  .map(key => 'wireWork.request.files.' + key);

function rejection(error, keys) {
  const index = keys.indexOf(error.message);
  if (index < 0) throw error;
  return index + 1;
}

function prepare([op, ...params]) {
  let wire, lair, spec, kd;
  if (op === 'parse') {
    const [input] = params;
    const obj = input && typeof input === 'object' && !Array.isArray(input) ? input : {};
    const raw = obj.hook_event_name ?? obj.hookEventName ?? obj.type;
    const ids = [obj.session_id, obj.sessionId, obj['thread-id']].map(text);
    const prompts = [obj.prompt, Array.isArray(obj['input-messages']) ? obj['input-messages'].at(-1) : ''].map(text);
    wire = [text(raw), ...ids, ...prompts].map(token);
    const hook = parseHookEvent(JSON.stringify(input));
    const session = hook?.session === undefined ? 0 : ids.indexOf(hook.session) + 1;
    const prompt = hook?.prompt === undefined ? 0 : prompts.indexOf(hook.prompt) + 1;
    lair = [hex(hook?.name ?? ''), session, prompt, code(hook?.name)];
    const name = asciiLower(text(raw).replace(/[-_\t-\r ]/g, ''));
    const first = ids.findIndex(Boolean);
    const keep = first >= 0 && /^[\w-]{1,200}$/.test(ids[first]);
    spec = [hex(name), name && keep ? first + 1 : 0, name ? prompts.findIndex(Boolean) + 1 : 0, code(name)];
    if (!equal(spec, lair)) {
      assert.notEqual(name, hook?.name ?? '');
      kd = typeof raw !== 'string' ? 'KD-1' : 'KD-2';
      if (kd === 'KD-2') assert.match(raw, /[^\x00-\x7f]/);
    }
  } else if (op === 'apply') {
    const [event, before, now] = params;
    const next = {...before};
    const result = applyHookEvent(next, event, now);
    const setCli = before.cliSession !== next.cliSession;
    const setLast = event.name === 'userpromptsubmit' && Boolean(event.prompt);
    const doneSet = ['stop','stopfailure','agentturncomplete'].includes(event.name);
    const line = setLast ? next.lastPrompt ?? '' : '';
    const project = (changed, last) => [changed, setCli, startedValues.indexOf(next.started),
      states.indexOf(next.state), before.state !== next.state, setLast, doneSet,
      Boolean(result.firstPrompt), hex(last)];
    wire = [code(event.name), token(text(event.session)), token(text(event.prompt)),
      flag(event.notification === 'permission_prompt'), token(now),
      flag(prop(before, 'cliSession')), token(text(before.cliSession)),
      startedValues.indexOf(before.started), states.indexOf(before.state),
      flag(prop(before, 'lastPrompt')), token(text(before.lastPrompt)),
      flag(prop(before, 'doneAt')), token(text(before.doneAt))];
    lair = project(result.changed, line);
    if (/[\uD800-\uDBFF]$/.test(line)) {
      kd = 'KD-3';
      const clipped = line.slice(0, -1);
      if (clipped) next.lastPrompt = clipped;
      else delete next.lastPrompt;
      spec = project(JSON.stringify(next) !== JSON.stringify(before), clipped);
      // UTF-8 hex alone would hide the exact lone UTF-16 unit produced by Lair.
      lair[8] = { loneHigh: line.charCodeAt(line.length - 1), prefix: hex(clipped) };
    }
  } else if (op === 'filter') {
    const [input] = params;
    const obj = input && typeof input === 'object' ? input : {};
    const {query, source, kind, hideBroken, unused, forRestart, since} = obj;
    wire = [tag(query, 'string'), token(text(query)), tag(source, 'string'), token(text(source)),
      tag(kind, 'string'), token(text(kind)), ...[hideBroken, unused, forRestart].map(x => tag(x, 'boolean')),
      flag(typeof since === 'string'), token(text(since))];
    try {
      const result = sessionFileFilter(input);
      lair = [0, hex(result.query), Boolean(result.since)];
      const trimmed = text(query).replace(/^[\t-\r ]+|[\t-\r ]+$/g, '');
      if (trimmed !== result.query) {
        kd = 'KD-4';
        spec = [0, hex(trimmed), Boolean(result.since)];
      }
    } catch (error) {
      lair = [rejection(error, filterErrors)];
    }
  } else if (op === 'key') {
    wire = params.map(token);
    lair = hex(copyKey(...params));
    spec = hex(asciiLower(params.join('/')));
    if (spec !== lair) kd = 'KD-5';
  } else if (op === 'targets') {
    const [input] = params;
    const list = Array.isArray(input) ? input : [];
    const itemFields = ['sessionId', 'attachmentId', 'name'];
    wire = itemFields.flatMap(key => [list.length, ...list.map(item => token(text(item?.[key])))]);
    try {
      const items = unusedTargets(input);
      lair = [0, ...items.map(item => list.findIndex(original =>
        itemFields.every(field => item[field] === original[field])))];
    } catch (error) {
      lair = [rejection(error, targetErrors)];
    }
  } else if (op === 'unequal') {
    // The host protocol carries three independent vector lengths.
    wire = [1, '-', 0, 0];
    spec = [3];
    kd = 'KD-6';
  } else {
    throw new Error('Unknown case ' + op);
  }
  return { wire: [op, ...wire].join(' '), lair, expected: spec ?? lair, kd };
}

const fixture = JSON.parse(readFileSync(casesFile, 'utf8'));
const rows = fixture.map(prepare);
if (args[0] === '--wire') {
  writeFileSync(args[1], rows.map(row => row.wire).join('\n') + '\n');
} else {
  console.log(JSON.stringify(args.map(file => {
    const lines = readFileSync(file, 'utf8').trimEnd().split('\n');
    assert.equal(lines.length, rows.length, file);
    const examples = [], known = {};
    let differences = 0;
    for (const [i, {expected, kd, lair}] of rows.entries()) {
      const actual = JSON.parse(lines[i]);
      if (!equal(actual, expected)) {
        differences++;
        if (examples.length < 8) examples.push({i, case: fixture[i][0], lair, expected, actual});
      } else if (kd) {
        known[kd] = (known[kd] ?? 0) + 1;
      }
    }
    return {differences, known, examples};
  })));
}
