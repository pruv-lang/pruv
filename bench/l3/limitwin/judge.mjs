import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const { values } = parseArgs({ options: {
  'lair-copy': { type: 'string' },
  seed: { type: 'string', default: '1' },
  random: { type: 'string', default: '300' },
} });

// Lair 8bd72631. Each line is checked before any source is evaluated.
const pins = {
  "order": [
    "src/renderer/limits-view.ts",
    15,
    [
      "export const STALE_MS = 30 * 60_000;",
      "const WINDOW_ORDER = ['five_hour', 'seven_day', 'primary', 'secondary'];"
    ]
  ],
  "label": [
    "src/renderer/limits-view.ts",
    19,
    [
      "export function windowLabel(window: LimitWindow): string {",
      "  const minutes = window.minutes;",
      "  const base = window.label ? mt('workMisc.limits.labeled', { label: wireLocal(window.labelI18n, window.label) }) : minutes === 300 ? mt('workMisc.limits.fiveHour') : minutes === 10080 ? mt('workMisc.limits.weekly') : minutes === 1440 ? mt('workMisc.limits.daily')",
      "    : minutes && minutes % 1440 === 0 ? mt('workMisc.limits.days', { n: minutes / 1440 }) : minutes && minutes % 60 === 0 ? mt('workMisc.limits.hours', { n: minutes / 60 })",
      "    : minutes ? mt('workMisc.limits.minutes', { n: minutes }) : window.id === 'secondary' ? mt('workMisc.limits.secondary') : mt('workMisc.limits.primary');",
      "  return window.scope ? mt('workMisc.limits.scoped', { base, scope: window.scope }) : base;",
      "}"
    ]
  ],
  "level": [
    "src/renderer/limits-view.ts",
    41,
    [
      "export function limitLevel(percent: number): 'ok' | 'warn' | 'danger' { return percent >= 100 ? 'danger' : percent >= 80 ? 'warn' : 'ok'; }"
    ]
  ],
  "passed": [
    "src/renderer/limits-view.ts",
    43,
    [
      "export const passed = (window: LimitWindow) => Boolean(window.resetsAt && Date.parse(window.resetsAt) <= Date.now());"
    ]
  ],
  "stale": [
    "src/renderer/limits-view.ts",
    45,
    [
      "export const windowStale = (window: LimitWindow) => Date.now() - Date.parse(window.checkedAt) > STALE_MS;"
    ]
  ],
  "text": [
    "src/renderer/limits-view.ts",
    48,
    [
      "export function windowText(window: LimitWindow, engine: string): string {",
      "  const label = windowLabel(window);",
      "  // 새로 시작 뒤에 다시 확인했는데도 지난 창이면 엔진이 아직 새 창을 알리지 않은 것이다(Claude는 다음 요청 뒤에 알린다).",
      "  if (passed(window)) {",
      "    const stale = Date.parse(window.checkedAt) > Date.parse(window.resetsAt!);",
      "    return stale ? mt('workMisc.limits.passedStale', { label, when: whenLabel(window.resetsAt!), engine }) : mt('workMisc.limits.passedUnchecked', { label, when: whenLabel(window.resetsAt!) });",
      "  }",
      "  const reset = window.resetsAt ? mt('workMisc.limits.resetAt', { when: whenLabel(window.resetsAt) }) : window.resetsText ? mt('workMisc.limits.resetText', { text: window.resetsText }) : '';",
      "  return mt('workMisc.limits.used', { label, pct: percentLabel(window.usedPercent), reset });",
      "}"
    ]
  ],
  "sort": [
    "src/renderer/limits-view.ts",
    59,
    [
      "export function sortedWindows(limits: EngineLimits): LimitWindow[] {",
      "  const rank = (window: LimitWindow) => ((WINDOW_ORDER.indexOf(window.id) + 1) || 9) * 2 + (window.scope ? 1 : 0);",
      "  return [...limits.windows].sort((a, b) => rank(a) - rank(b) || (a.scope ?? '').localeCompare(b.scope ?? ''));",
      "}"
    ]
  ],
  "subscription": [
    "src/renderer/limits-view.ts",
    65,
    [
      "export const subscription = (info: EngineInfo) => info.account?.kind !== 'api-key' && info.account?.kind !== 'bedrock';"
    ]
  ],
  "top": [
    "src/renderer/limits-view.ts",
    69,
    [
      "export function topWindow(limits: EngineLimits | undefined): LimitWindow | undefined {",
      "  const live = (limits?.windows ?? []).filter(window => !passed(window));",
      "  const pool = live.some(window => !window.scope) ? live.filter(window => !window.scope) : live;",
      "  return pool.sort((a, b) => b.usedPercent - a.usedPercent)[0];",
      "}"
    ]
  ],
  "minimum": [
    "src/backend/codex-engine.ts",
    26,
    [
      "export const MINIMUM_VERSION = [0, 153, 0] as const;"
    ]
  ],
  "object": [
    "src/backend/codex-engine.ts",
    201,
    [
      "function object(value: unknown): Record<string, unknown> | undefined {",
      "  return value !== null && typeof value === 'object' && !Array.isArray(value)",
      "    ? value as Record<string, unknown> : undefined;",
      "}"
    ]
  ],
  "usage": [
    "src/backend/codex-engine.ts",
    211,
    [
      "function readUsage(value: unknown): Usage | null {",
      "  if (value === undefined || value === null) return null;",
      "  const usage = object(value);",
      "  if (!usage) throw new WireError(wire('wireEngine.codex.usageFormat'), 'Codex 사용량 응답 형식이 올바르지 않아.');",
      "  const readCount = (key: string): number | null => {",
      "    const count = usage[key];",
      "    if (count === undefined || count === null) return null;",
      "    if (typeof count !== 'number' || !Number.isSafeInteger(count) || count < 0) {",
      "      throw new WireError(wire('wireEngine.codex.tokenCountInvalid'), 'Codex 토큰 사용량이 올바른 수치가 아니야.');",
      "    }",
      "    return count;",
      "  };",
      "  const inputTokens = readCount('input_tokens');",
      "  const outputTokens = readCount('output_tokens');",
      "  const cachedInputTokens = readCount('cached_input_tokens');",
      "  return inputTokens === null || outputTokens === null",
      "    ? null : { inputTokens, outputTokens, cachedInputTokens };",
      "}"
    ]
  ],
  "version": [
    "src/backend/codex-engine.ts",
    331,
    [
      "function parseVersion(text: string): [number, number, number] | undefined {",
      "  const match = /(\\d+)\\.(\\d+)\\.(\\d+)/.exec(text);",
      "  return match ? [Number(match[1]), Number(match[2]), Number(match[3])] : undefined;",
      "}",
      "",
      "function older(version: readonly number[], minimum: readonly number[]): boolean {",
      "  for (let index = 0; index < 3; index++) if (version[index] !== minimum[index]) return version[index] < minimum[index];",
      "  return false;",
      "}"
    ]
  ]
};
const folder = values['lair-copy'] ?? fileURLToPath(new URL('./lair-copy/', import.meta.url));
const source = new Map();
const snippets = Object.values(pins).map(([file, start, expected]) => {
  if (!source.has(file)) source.set(file, readFileSync(join(folder, file), 'utf8').split(/\r?\n/));
  const lines = source.get(file);
  for (const [offset, line] of expected.entries()) {
    assert.equal(lines[start + offset - 1], line, file + ':' + (start + offset));
  }
  return expected.join('\n');
});

let now = 0;
const references = new Function('Date', 'mt', 'wireLocal', 'whenLabel', 'percentLabel', 'WireError', 'wire',
  stripTypeScriptTypes(snippets.join('\n')).replace(/^export /gm, '') + `
  return { WINDOW_ORDER, windowLabel, limitLevel, passed, windowStale, windowText,
           sortedWindows, subscription, topWindow, readUsage, parseVersion, older, MINIMUM_VERSION };`)(
  { parse: Date.parse, now: () => now },
  (key, args) => ({ key: key.split('.').at(-1), ...args }),
  (_, label) => label,
  () => 'time',
  () => 'percent',
  class extends Error { constructor(code) { super(code); this.code = code; } },
  code => code,
);
const ref = references;
const cases = [];
const csv = array => array.length ? array.join(',') : '-';
const str = text => Buffer.from(text).toString('hex') || '-';
const row = (op, args, expected, extra = {}) => {
  cases.push({ input: [op, ...args].join(' '), expected: String(expected), ...extra });
};
const ids = [...ref.WINDOW_ORDER, '', 'unknown', 'Primary', '한도'];
for (const id of ids) row('order', [str(id)], ref.WINDOW_ORDER.indexOf(id));

const labels = ['labeled', 'fiveHour', 'weekly', 'daily', 'days', 'hours', 'minutes', 'secondary', 'primary'];
for (const minutes of [undefined, 0, 300, 10080, 1440, 2880, 60, 1, -1440, -60, -61, -1,
  Number.MAX_SAFE_INTEGER, -Number.MAX_SAFE_INTEGER]) {
  for (const label of ['', 'custom']) for (const id of ['secondary', 'primary']) {
    const answer = ref.windowLabel({ minutes, label, id, scope: 'model' }).base;
    row('label', [+!!label, minutes ?? 0, +(id === 'secondary')], csv([labels.indexOf(answer.key), answer.n ?? 0]));
  }
}

const micro = percent => Math.floor(percent * 1_000_000);
const levelCode = value => ['ok', 'warn', 'danger'].indexOf(value);
for (const p of [-1, 0, 79.999999, 80, 80.000001, 99.999999, 100, 100.000001]) {
  row('level', [micro(p)], levelCode(ref.limitLevel(p)));
}
// Adjacent floats and sub-micro values can share an integer at the threshold.
const below80 = 80 - 2 ** -46;
const above80 = 80 + 2 ** -46;
assert.equal(micro(below80), 79999999);
assert.equal(micro(above80), micro(80));
assert.equal(ref.limitLevel(above80), ref.limitLevel(80));
row('level', [micro(above80)], 1, { kd: 'KD-MICRO' });
row('level', [micro(below80)], levelCode(ref.limitLevel(below80)));
const below100 = 100 - 2 ** -46;
assert.equal(micro(below100), 99999999);
row('level', [micro(below100)], levelCode(ref.limitLevel(below100)));

const dates = [undefined, '', 'invalid', -8640000000000000, -1800001, -1800000, -1799999, -1, 0, 1, 8640000000000000];
const date = value => typeof value === 'number' ? new Date(value).toISOString() : value;
const ms = value => typeof value === 'number' ? value : '-';
for (const time of [-8640000000000000, 0, 8640000000000000]) {
  now = time;
  for (const reset of dates) {
    row('passed', [ms(reset), now], +ref.passed({ resetsAt: date(reset) }));
    row('stale', [ms(reset), now], +ref.windowStale({ checkedAt: date(reset) }));
    for (const checked of dates) for (const resetsText of ['', 'later']) {
      const window = { resetsAt: date(reset), checkedAt: date(checked), resetsText };
      const answer = ref.windowText(window, 'Codex');
      const code = answer.key === 'passedStale' ? 0 : answer.key === 'passedUnchecked' ? 1
        : answer.reset.key === 'resetAt' ? 2 : answer.reset.key === 'resetText' ? 3 : 4;
      row('text', [+!!window.resetsAt, ms(reset), ms(checked), now, +!!resetsText], code);
    }
  }
}
now = 0;

for (const kind of [undefined, '', 'api-key', 'bedrock', 'subscription', 'API-key']) {
  row('subscription', [str(kind ?? '')], +ref.subscription({ account: kind === undefined ? undefined : { kind } }));
}

function sortRow(windows, extra) {
  const scopes = [...new Set(windows.map(w => w.scope ?? ''))].sort((a, b) => a.localeCompare(b));
  const ranks = new Map();
  // All collation-equivalent scopes share the rank of the first member.
  for (let i = 0; i < scopes.length; i++) {
    const previous = scopes[i - 1];
    ranks.set(scopes[i], i > 0 && scopes[i].localeCompare(previous) === 0 ? ranks.get(previous) : i);
  }
  row('sort', [
    csv(windows.map(w => ref.WINDOW_ORDER.indexOf(w.id))),
    csv(windows.map(w => +!!w.scope)),
    csv(windows.map(w => ranks.get(w.scope ?? ''))),
  ], csv(ref.sortedWindows({ windows }).map(w => windows.indexOf(w))), extra);
}

function topRow(windows, extra, spec) {
  const index = windows.indexOf(ref.topWindow({ windows }));
  row('top', [csv(windows.map(w => +ref.passed(w))), csv(windows.map(w => +!!w.scope)),
    csv(windows.map(w => micro(w.usedPercent)))], spec ?? index, extra);
  return index;
}

sortRow([]);
sortRow([{ id: 'primary' }, { id: 'five_hour', scope: 'z' }, { id: 'five_hour', scope: 'a' },
  { id: 'five_hour', scope: 'a' }, { id: 'five_hour' }, { id: 'unknown' }, { id: 'seven_day' },
  { id: 'secondary' }, { id: 'five_hour', scope: 'é' }, { id: 'five_hour', scope: 'e\u0301' }]);
topRow([]);
topRow([{ usedPercent: 100, resetsAt: date(0) }]);
topRow([{ usedPercent: 50, scope: 'x' }, { usedPercent: 40 }, { usedPercent: 40 }]);
topRow([{ usedPercent: 40 }, { usedPercent: 50, scope: 'x' }]);
topRow([{ usedPercent: -7, scope: 'a' }, { usedPercent: -2, scope: 'b' }]);
assert.equal(micro(10.0000001), micro(10.0000002));
assert.equal(topRow([{ usedPercent: 10.0000001 }, { usedPercent: 10.0000002 }], { kd: 'KD-MICRO' }, 0), 1);

const keys = ['input_tokens', 'output_tokens', 'cached_input_tokens'];
function field(value) {
  if (value == null) return [0, 0];
  return typeof value === 'number' && Number.isSafeInteger(value) ? [1, value] : [2, 0];
}
function usageRow(value) {
  const object = value != null && typeof value === 'object' && !Array.isArray(value);
  const reads = [];
  const input = object ? new Proxy(value, { get(target, key) { reads.push(key); return target[key]; } }) : value;
  let expected;
  try {
    const got = ref.readUsage(input);
    expected = got ? [1, got.inputTokens, got.outputTokens, got.cachedInputTokens ?? -1] : [0, 0, 0, -1];
    assert.deepEqual(reads, object ? keys : []);
  } catch (err) {
    assert.ok(['wireEngine.codex.usageFormat', 'wireEngine.codex.tokenCountInvalid'].includes(err.code));
    const fieldError = err.code === 'wireEngine.codex.tokenCountInvalid';
    assert.deepEqual(reads, fieldError ? keys.slice(0, reads.length) : []);
    expected = [fieldError ? 2 + reads.length : 2, 0, 0, -1];
  }
  const extra = expected.some(n => Object.is(n, -0)) ? { kd: 'KD-ZERO' } : {};
  row('usage', [value == null ? 0 : object ? 1 : 2, ...keys.flatMap(k => field(object ? value[k] : undefined))], csv(expected), extra);
}
for (const value of [undefined, null, [], 1, 'usage', false]) usageRow(value);
const counts = [undefined, null, 0, 3, -1, Number.MAX_SAFE_INTEGER, 2 ** 53, 1.5, '3', NaN, Infinity, -0, true];
for (const input of counts) for (const output of counts) for (const cached of counts) {
  usageRow(Object.fromEntries(keys.map((key, i) => [key, [input, output, cached][i]])));
}

function versionRow(text, extra = {}) {
  const raw = ref.parseVersion(text);
  if (raw?.some(n => !Number.isSafeInteger(n))) {
    const cap = BigInt(Number.MAX_SAFE_INTEGER);
    const exact = /(\d+)\.(\d+)\.(\d+)/.exec(text).slice(1).map(BigInt);
    const spec = exact.map(n => n > cap ? Number(cap) : Number(n));
    assert.equal(ref.older(raw, ref.MINIMUM_VERSION), ref.older(spec, ref.MINIMUM_VERSION));
    row('version', [str(text)], csv(spec), { ...extra, kd: 'KD-SATURATE' });
  } else {
    row('version', [str(text)], raw ? csv(raw) : '-', extra);
  }
}
for (const text of ['', '0', '1.2', '0.0.0', '9.8.7', '😀١.٢.٣ codex 0.153.4-rc',
  '１２.3.4', 'a001.02.0003z9.9.9', '1234..5.6.7', '1234.56..7.8.9', '1234.56.7', '12.34x.56.78',
  '123'.repeat(200) + '.x v1.2.3', '1.2.3.4', '+1.2.3', '1.2.3\n0.0.0',
  '9007199254740991.0.1', 'x'.repeat(16379) + '1.2.3']) versionRow(text);
versionRow('😀'.repeat(1024) + '1234x'.repeat(512) + ' codex 0.153.4', { smoke: 'parse_version M' });
const versionKd = [
  ['9007199254740992.0.1', [Number.MAX_SAFE_INTEGER, 0, 1]],
  ['0.9007199254740993.9007199254740991', [0, Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER]],
  ['0.153.' + '9'.repeat(330), [0, 153, Number.MAX_SAFE_INTEGER]],
];
for (const [text, expected] of versionKd) {
  const raw = ref.parseVersion(text);
  assert.notDeepEqual(raw, expected);
  assert.equal(ref.older(raw, ref.MINIMUM_VERSION), ref.older(expected, ref.MINIMUM_VERSION));
  row('version', [str(text)], csv(expected), { kd: 'KD-SATURATE' });
}

row('minimum', [], csv(ref.MINIMUM_VERSION));
for (const version of [[0, 152, 999], [0, 153, 0], [0, 153, 1], [0, 154, 0], [1, 0, 0]]) {
  for (const minimum of [ref.MINIMUM_VERSION, [0, 153, 1], [1, 0, 1]]) {
    row('older', [...version, ...minimum], +ref.older(version, minimum));
  }
}

let seed = Number(values.seed) >>> 0;
const count = Number(values.random);
assert.ok(Number.isSafeInteger(count) && count >= 0);
const random = n => {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  return (seed >>> 8) % n;
};
const scopes = [undefined, '', 'z', 'a', 'é', 'e\u0301', '한', 'a2', 'a10'];
const windows = size => Array.from({ length: size }, () => ({
  id: ids[random(ids.length)], scope: scopes[random(scopes.length)],
  usedPercent: (random(121) - 20) / 4, resetsAt: date(dates[random(dates.length)]),
}));
sortRow(windows(16), { smoke: 'sorted_windows M' });
sortRow(windows(1024), { smoke: 'sorted_windows L' });
topRow(windows(16), { smoke: 'top_window M' });
topRow(windows(1024));
for (let i = 0; i < count; i++) {
  const input = windows(random(48));
  sortRow(input);
  topRow(input);
  const alphabet = ['.', '.', '9', '0', '7', 'x', '😀', '٢'];
  const text = Array.from({ length: random(72) }, () => alphabet[random(alphabet.length)]).join('');
  versionRow(text);
}
console.error('Lair 8bd72631 pins verified; ' + cases.length + ' cases generated.');
console.log(JSON.stringify(cases));
