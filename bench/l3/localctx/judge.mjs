import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [copy, scratch, seed, random] = process.argv.slice(2);
// Exact source lines from Lair 8bd72631.
const pinned = {
  "src/backend/local-context.ts": [
    [
      8,
      "export const LOCAL_COMPACT_RATIO = 0.65;\n/** 엔진 기본 출력 한도(Claude 32000). 로컬 문맥의 8분의 1 을 넘기지 않는다(출력 몫은 Claude 압축 기준에서 그대로 빠진다, B-909). */\nconst OUTPUT_CAP = 32_000;\n/** 엔진 기본 짐(기본 지시와 도구 설명)이 대략 차지하는 토큰. 문맥이 이보다 겨우 크면 압축할 여지가 없다. */\nexport const ENGINE_BASE_LOAD_TOKENS = 16_000;\n/** 압축 기준과 기본 짐 사이에 남아야 하는 최소 여유. 큰 도구 출력 하나(셸 출력 3만 자 안팎)가 들어가야 압축 뒤 곧바로 다시 차지 않는다(B-909). */\nconst MIN_ROOM_TOKENS = 8_000;\n/** Claude Code 2.1 자동 압축: 기준 = 문맥 - min(출력 한도, 20000) - 13000(B-909 에서 실행 파일로 확인). */\nconst CLAUDE_OUTPUT_RESERVE_CAP = 20_000;\nconst CLAUDE_COMPACT_BUFFER = 13_000;"
    ],
    [
      23,
      "export interface LocalLimits { /** 이 토큰 수에서 압축한다. */ compact: number; /** 한 번에 내는 출력 최대 토큰. */ output: number; compactPercent: number }\nexport const localLimits = (context: number): LocalLimits => ({\n  compact: Math.floor(context * LOCAL_COMPACT_RATIO), output: Math.min(OUTPUT_CAP, Math.max(256, Math.floor(context / 8))), compactPercent: Math.round(LOCAL_COMPACT_RATIO * 100) });\n/** 전체 기본 짐(앱 도구·내장 도구·위임 규칙 포함)의 토큰. 가벼운 실행 판정에 쓴다(B-956, 집 PC 실측 Claude 20133·Codex 14039·Grok 14413). */\nconst FULL_BASE_LOAD_TOKENS = 21_000;\n/** 가벼운 실행(앱 도구·내장 도구를 줄인 실행)의 기본 짐. */\nconst LIGHT_BASE_LOAD_TOKENS = 15_000;\n/** 가벼운 실행에서 앱 도구로 주지 않는 이름(delegate 등)과 접두어(browser_). */\nconst LIGHT_DROPPED_APP_TOOLS = ['delegate', 'work_card', 'ai_targets', 'apply_delegation'];\nconst LIGHT_DROPPED_APP_TOOL_PREFIX = 'browser_';\n/** Claude 내장 도구 중 가벼운 실행에서 막는 것(ToolSearch 는 지연 도구 때문에 막지 않는다). */\nexport const LIGHT_DISALLOWED_CLAUDE_TOOLS = ['Agent', 'Task', 'AskUserQuestion', 'NotebookEdit', 'WebFetch', 'WebSearch', 'TodoWrite'];\n/** 이 문맥에서는 전체 짐으로 압축선(65%)을 지나 여유가 모자라 가벼운 실행이 필요한가. */\nconst lightContext = (context: number): boolean => Math.floor(context * LOCAL_COMPACT_RATIO) - FULL_BASE_LOAD_TOKENS < MIN_ROOM_TOKENS;\n/** 도구 출력 한 번의 상한 토큰(문맥의 8분의 1, 2000~25000). */\nconst toolBurst = (context: number): number => Math.max(2_000, Math.min(25_000, Math.floor(context / 8)));\n/** 가벼운 실행의 공통 압축 목표: 문맥 - 출력 - 도구 출력 한 번. */\nconst lightCompactAt = (context: number): number => context - localLimits(context).output - toolBurst(context);\n/** 엔진이 실제로 압축을 시작하는 토큰. 가벼운 실행은 모든 엔진 공통 목표, 아니면 Claude 는 엔진 기본 식(비율 덮어쓰기 없음), 그 밖은 문맥의 65%. */\nexport const engineCompactAt = (engine: string, context: number): number => lightContext(context) ? lightCompactAt(context) : engine === 'claude'\n  ? context - Math.min(localLimits(context).output, CLAUDE_OUTPUT_RESERVE_CAP) - CLAUDE_COMPACT_BUFFER : localLimits(context).compact;\n/** 이 문맥의 기본 짐(가벼운 실행이면 줄어든 값). */\nexport const baseLoadTokens = (context: number): number => lightContext(context) ? LIGHT_BASE_LOAD_TOKENS : ENGINE_BASE_LOAD_TOKENS;\n/** 압축 기준에서 기본 짐을 뺀 여유(음수면 첫 턴부터 압축선을 넘는다). */\nexport const contextRoom = (engine: string, context: number): number => engineCompactAt(engine, context) - baseLoadTokens(context);\n/** Grok 압축 퍼센트(가벼운 실행이면 공통 목표에 맞춘다). */\nexport const compactPercentOf = (context: number): number => lightContext(context) ? Math.round(lightCompactAt(context) / context * 100) : localLimits(context).compactPercent;\n/** 가벼운 실행에서 Claude 에 선언할 문맥 크기: Claude Code 자체 식이 공통 목표를 내도록 거꾸로 맞춘다. 가벼운 실행이 아니면 undefined. */\nexport const claudeDeclaredContext = (context: number): number | undefined => lightContext(context)\n  ? lightCompactAt(context) + Math.min(localLimits(context).output, CLAUDE_OUTPUT_RESERVE_CAP) + CLAUDE_COMPACT_BUFFER : undefined;\n/** 가벼운 실행에서 셸 출력 상한(글자 수, 도구 출력 한 번 토큰의 3배). */\nexport const lightBashOutputChars = (context: number): number => toolBurst(context) * 3;\n/** 이 엔진이 압축을 되풀이하지 않고 돌 수 있는 문맥인가. */\nexport const contextFits = (engine: string, context: number): boolean => contextRoom(engine, context) >= MIN_ROOM_TOKENS;\n/** 서버에 권할 문맥 길이: 여유를 채우는 가장 작은 2의 거듭제곱(Ollama 등은 보통 2의 거듭제곱으로 맞춘다). */\nexport function recommendedContext(engine: string): number {\n  let context = 4096;\n  while (!contextFits(engine, context) && context < 1 << 20) context *= 2;\n  return context;\n}\n/** 확인한 문맥이 어느 엔진에서든 압축할 여지가 모자랄 때 참이다(엔진을 모르는 목록 경고용). */\nexport const contextTooTight = (context: number): boolean => !contextFits('claude', context) || !contextFits('codex', context);\n/** 확인한 문맥(모르면 undefined)에 대한 보내기 전 경고 종류. 연결 계정 모델 목록은 그 계정 엔진으로, 엔진을 모르는 로컬 공급처 목록은 어느 엔진이든 모자라면 tight 로 본다. */\nexport const contextWarnOf = (context: number | undefined, engine?: string): LocalModelWarn | undefined =>\n  context === undefined ? 'context-unknown' : (engine ? !contextFits(engine, context) : contextTooTight(context)) ? 'context-tight' : context < LOCAL_CONTEXT_WARN_TOKENS ? 'context-small' : undefined;\n/** Claude 로컬 연결의 파일 읽기·MCP 도구 출력 상한(엔진 기본 25000). 여유의 절반을 넘지 않게 해 도구 출력 하나가 압축선을 넘기지 않게 한다. */\nexport const claudeToolOutputTokens = (context: number): number => lightContext(context) ? toolBurst(context)\n  : Math.max(2_000, Math.min(25_000, Math.floor(contextRoom('claude', context) / 2)));"
    ],
    [
      78,
      "const positive = (v: unknown): number | undefined => typeof v === 'number' && Number.isSafeInteger(v) && v > 0 ? v : undefined;\nconst obj = (v: unknown): Record<string, any> => v !== null && typeof v === 'object' && !Array.isArray(v) ? v as Record<string, any> : {};"
    ],
    [
      89,
      "export function ollamaShowContexts(show: Record<string, any>): { max?: number; set?: number } {\n  const info = obj(show.model_info);\n  const found = Object.keys(info).find(name => name.endsWith('.context_length'));\n  const num = typeof show.parameters === 'string' ? /^\\s*num_ctx\\s+(\\d+)\\s*$/m.exec(show.parameters) : null;\n  return { max: found ? positive(info[found]) : undefined, set: num ? positive(Number(num[1])) : undefined };\n}"
    ],
    [
      142,
      "function runningContext(ps: Record<string, any>, model: string): number | undefined {\n  const running = Array.isArray(ps.models) ? ps.models.map(obj).find((item: Record<string, any>) => item.name === model || item.model === model) : undefined;\n  return positive(running?.context_length);\n}"
    ],
    [
      223,
      "export function localCompactTokens(user: number, link: ProviderLink | undefined): number {\n  const context = link && link.config.kind === 'local' ? linkContext(link) : undefined;\n  return context ? Math.min(user, lightContext(context) ? lightCompactAt(context) : localLimits(context).compact) : user;\n}"
    ],
    [
      229,
      "export function localLightRun(link: ProviderLink | undefined): boolean {\n  if (!link || link.config.kind !== 'local') return false;\n  const ctx = linkContext(link);\n  return ctx !== undefined && lightContext(ctx);\n}"
    ],
    [
      239,
      "export function lightAppTools<T extends { name: string }>(link: ProviderLink | undefined, tools: T[] | undefined, keepBrowser = false): T[] | undefined {\n  return tools && localLightRun(link) ? tools.filter(tool => !LIGHT_DROPPED_APP_TOOLS.includes(tool.name) && (keepBrowser || !tool.name.startsWith(LIGHT_DROPPED_APP_TOOL_PREFIX))) : tools;\n}"
    ]
  ],
  "src/shared/engine-model.ts": [
    [
      42,
      "export const LOCAL_CONTEXT_WARN_TOKENS = 32768;\n/** 저장하는 공급처 하나. id 는 영문 소문자·숫자·하이픈 1~24자, OpenCode 공급처 이름은 `lair-${id}` 다. baseUrl 은 http(s) 주소(경로·끝 / 없음). */\nexport interface LocalProviderSetting { id: string; kind: LocalProviderKind; baseUrl: string; enabled: boolean }\n/** context-tight: 확인한 문맥이 엔진 기본 지시·도구 설명에 압축 여유까지 담지 못해 보내면 실행 전에 실패한다(B-909). context-small: 확인한 문맥(context)이 LOCAL_CONTEXT_WARN_TOKENS 미만. context-unknown: 다음 요청의 문맥을 확인하지 못했다(Ollama 서버 기본값 등). */\nexport type LocalModelWarn = 'context-tight' | 'context-small' | 'context-unknown';"
    ]
  ]
};
const chunks = {};
for (const [path, spans] of Object.entries(pinned)) {
  const lines = readFileSync(join(copy, path), 'utf8').split('\n');
  chunks[path] = spans.map(([first, source]) => {
    const expected = source.split('\n');
    expected.forEach((line, index) => assert.equal(lines[first + index - 1], line, `${path}:${first + index}`));
    return lines.slice(first - 1, first - 1 + expected.length).join('\n');
  });
}
const slice = join(scratch, 'local-context-oracle.ts');
writeFileSync(slice, [
  ...chunks['src/shared/engine-model.ts'],
  ...chunks['src/backend/local-context.ts'],
  'const linkContext = (link: ProviderLink) => link.context;',
  'export { lightContext, toolBurst, lightCompactAt, positive, runningContext };',
  'export const constants = [OUTPUT_CAP, ENGINE_BASE_LOAD_TOKENS, MIN_ROOM_TOKENS, CLAUDE_OUTPUT_RESERVE_CAP, CLAUDE_COMPACT_BUFFER, FULL_BASE_LOAD_TOKENS, LIGHT_BASE_LOAD_TOKENS, LOCAL_CONTEXT_WARN_TOKENS, Number.MAX_SAFE_INTEGER];',
].join('\n'));
const lair = await import(pathToFileURL(slice));
const cases = [];
const add = (input, expected, difference) => cases.push({
  input, expected: [].concat(expected).map(x => typeof x === 'boolean' ? Number(x) : x).join(','), difference,
});
const hex = s => Buffer.from(s).toString('hex') || '-';
const engines = [undefined, 'claude', 'codex', 'grok'];
const code = x => [undefined, 'context-unknown', 'context-tight', 'context-small'].indexOf(x);
const limit = 2 ** 48;
let state = Number(seed) >>> 0;
function next() {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return state;
}
function derived(c) {
  const { compact, output, compactPercent } = lair.localLimits(c);
  const declared = lair.claudeDeclaredContext(c);
  const local = { config: { kind: 'local' }, context: c };
  const remote = { config: { kind: 'remote' }, context: c };
  add(`context ${c}`, [
    compact, output, compactPercent, lair.lightContext(c), lair.toolBurst(c), lair.lightCompactAt(c),
    lair.baseLoadTokens(c), c ? lair.compactPercentOf(c) : 'skip',
    declared !== undefined, declared ?? -1, lair.lightBashOutputChars(c),
    lair.contextTooTight(c), lair.claudeToolOutputTokens(c),
    lair.localCompactTokens(12345, local), lair.localCompactTokens(-10000, local),
    lair.localCompactTokens(12345, remote), lair.localLightRun(local), lair.localLightRun(remote),
    ...engines.flatMap(e => [
      lair.engineCompactAt(e, c), lair.contextRoom(e, c), lair.contextFits(e, c),
      code(lair.contextWarnOf(c, e)), code(lair.contextWarnOf(undefined, e)),
    ]),
  ]);
}
add('constants', lair.constants);
add('recommended', engines.map(lair.recommendedContext));
assert.equal(lair.compactPercentOf(0), -Infinity); // KD-1: outside the entry domain.
for (let c = 0; c <= 45000; c++) derived(c);
for (const point of [44616, 65536, 112000, 160000, 200000, 256000, 1048576, limit]) {
  for (let delta = -20; delta <= 20; delta++) {
    if (point + delta <= limit) derived(point + delta);
  }
}
for (let i = 0; i < Number(random); i++) derived((next() & 0xffff) * 2 ** 32 + next());

function parameters(s, spec) {
  const oracle = lair.ollamaShowContexts({ parameters: s }).set ?? -1;
  if (spec !== undefined) assert.notEqual(oracle, spec);
  add(`parameters ${hex(s)}`, spec ?? oracle,
      spec === undefined ? undefined : { id: 'KD-2', lair: oracle });
}
for (const s of [
  '', 'num_ctx', 'num_ctx 1', 'num_ctx 0\nnum_ctx 1', 'num_ctx 00000000000001',
  'num_ctx 9007199254740991', 'num_ctx 9007199254740992\nnum_ctx 1',
  'num_ctx 123456789012345678901234567890', 'num_ctx 0x20', 'num_ctx -1',
  'xnum_ctx 5\n num_ctx 6', 'num_ctx 7 x\n num_ctx 8', 'num_ctx\n\r\t 9\v\f\rjunk',
  'x\rnum_ctx 10', 'num_ctx\rnum_ctx 11', 'num_ctx11', 'num_ctx 12\t',
  'num_ctx ０', 'num_ctx 42\n' + 'x'.repeat(4096), 'x\n'.repeat(4096) + 'num_ctx 42',
]) parameters(s);
for (const s of ['\u00a0num_ctx 10', 'num_ctx\u2003 11', 'num_ctx 12\ufeff', 'x\u2028num_ctx 13', 'num_ctx 14\u2029x']) parameters(s, -1);
const fragments = ['num_ctx', '0', '345', ' ', '\r\n', '\v', '\f', '\t', 'junk', 'x\n', 'num_ctx 512'];
for (let i = 0; i < Number(random); i++) {
  let s = '';
  for (let j = 0; j < 15; j++) s += fragments[(next() >>> 16) % fragments.length];
  parameters(s);
}
for (const k of ['', 'context_length', '.context_length', '🦉.context_length', '.context_lengthx', '.Context_length', 'x.context_length\0']) {
  add(`key ${hex(k)}`, lair.ollamaShowContexts({ model_info: { [k]: 1 } }).max === 1);
}
for (const name of ['', 'delegate', 'work_card', 'ai_targets', 'apply_delegation', 'browser_', 'browser_x',
  'browser', 'Browser_x', 'x_browser_x', '🦉', ...lair.LIGHT_DISALLOWED_CLAUDE_TOOLS, 'agent', 'ToolSearch']) {
  const local = { config: { kind: 'local' }, context: 1 };
  for (const keep of [false, true]) {
    add(`tool ${hex(name)} ${Number(keep)}`, [
      lair.lightAppTools(local, [{ name }], keep).length === 1,
      lair.LIGHT_DISALLOWED_CLAUDE_TOOLS.includes(name),
    ]);
  }
}
for (const value of [-9007199254740992, -1, 0, 1, 9007199254740991, 9007199254740992]) {
  add(`positive ${value}`, lair.positive(value) ?? -1);
}
function running(rows, name = 'm') {
  const names = rows.map(row => hex(row?.name ?? '')).join(',') || '_';
  const models = rows.map(row => hex(row?.model ?? '')).join(',') || '_';
  const contexts = rows.map(row => Number.isInteger(row?.context_length) ? row.context_length : -1).join(',') || '_';
  add(`running ${hex(name)} ${names} ${models} ${contexts}`, lair.runningContext({ models: rows }, name) ?? -1);
}
running([]);
running([null, 'm', { name: 'other', context_length: 8 }, { model: 'm', context_length: 12 }]);
for (const context_length of [undefined, '4', 4.5, -5, 0, 1, 9007199254740991, 9007199254740992]) {
  running([{ name: 'm', context_length }, { model: 'm', context_length: 99 }]);
}
running([{ model: '🦉', context_length: 42 }], '🦉');
add('running 6d 6d _ 42', -1); // Host-shape guard.
add('running 6d 6d 6d _', -1);

process.stdout.write(JSON.stringify(cases));
