import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const paths = [
  "src/backend/automation/action-requests.ts",
  "src/shared/task-actions.ts",
  "src/shared/schedules.ts"
];
const pinned = [
  [2, String.raw`export const PRECHECK_COMMAND_MAX = 2000;`],
  [1, String.raw`export const TASK_ACTION_DEFAULTS = { idleSeconds: 120, retryMax: 3, retryDelaySeconds: 5, aiDailyMax: 10 } as const;`],
  [1, String.raw`export const TASK_ACTION_RANGES = {
  idleSeconds: { min: 10, max: 3600 },
  retryMax: { min: 0, max: 10 },
  /** 다음 재시도는 앞 간격의 3배, max 를 넘지 않는다. */
  retryDelaySeconds: { min: 1, max: 3600 },
  aiDailyMax: { min: 0, max: 1000 },
} as const;`],
  [1, String.raw`export const TASK_CHAIN_RANGES = {
  maxDepth: { min: 0, max: 20 },
  maxPerRoot: { min: 1, max: 1000 },
  maxPerHour: { min: 1, max: 10_000 },
} as const;`],
  [1, String.raw`export const TASK_EVENT_LIMITS = {
  webhookBodyMax: 256 * 1024,
  eventKeyMax: 200,
  needsMax: 20,
  needNameMax: 64,
  needLabelMax: 200,
  valueMax: 4000,
  eventsMax: 50,
} as const;`],
  [0, String.raw`const CONTROL = /[\u0000-\u001f\u007f-\u009f\u2028\u2029]/;`],
  [0, String.raw`function within(value: unknown, range: { min: number; max: number }): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value) && value >= range.min && value <= range.max;
}`],
  [0, String.raw`export function checkSettings(raw: TaskActionSettings): TaskActionSettings {
  const command = typeof raw.command === 'string' ? raw.command.trim() : '';
  if (command.length < 1 || command.length > PRECHECK_COMMAND_MAX) throw new WireError(wire('wireWork.schedule.localCommandLength', { max: PRECHECK_COMMAND_MAX }));
  if (CONTROL.test(command.replace(/\t/g, ' '))) throw new WireError(wire('wireWork.schedule.localCommandOneLine'));
  const r = TASK_ACTION_RANGES;
  if (!within(raw.idleSeconds, r.idleSeconds) || !within(raw.retryMax, r.retryMax) || !within(raw.retryDelaySeconds, r.retryDelaySeconds) || !within(raw.aiDailyMax, r.aiDailyMax)) {
    throw new WireError(wire('wireWork.schedule.actionInvalid'));
  }
  const deliver = raw.deliver;
  if (deliver !== undefined) {
    const sessionId = typeof deliver?.sessionId === 'string' ? deliver.sessionId.trim() : '';
    if (!sessionId || sessionId.length > 200 || CONTROL.test(sessionId)) throw new WireError(wire('wireWork.schedule.actionInvalid'));
    if (deliver.prefix !== undefined && (typeof deliver.prefix !== 'string' || deliver.prefix.length > TASK_EVENT_LIMITS.valueMax)) throw new WireError(wire('wireWork.schedule.actionInvalid'));
  }
  const chain = raw.chain;
  const c = TASK_CHAIN_RANGES;
  if (chain !== undefined && (!within(chain?.maxDepth, c.maxDepth) || !within(chain.maxPerRoot, c.maxPerRoot) || !within(chain.maxPerHour, c.maxPerHour))) {
    throw new WireError(wire('wireWork.schedule.actionInvalid'));
  }
  return { command, idleSeconds: raw.idleSeconds, retryMax: raw.retryMax, retryDelaySeconds: raw.retryDelaySeconds, aiDailyMax: raw.aiDailyMax,
    ...(deliver ? { deliver: { sessionId: deliver.sessionId.trim(), ...(deliver.prefix ? { prefix: deliver.prefix } : {}) } } : {}),
    ...(chain ? { chain: { maxDepth: chain.maxDepth, maxPerRoot: chain.maxPerRoot, maxPerHour: chain.maxPerHour } } : {}) };
}`],
  [0, String.raw`function mergeSettings(stored: TaskActionSettings | undefined, patch: TaskActionSettingsPatch): TaskActionSettings {
  const merged: Record<string, unknown> = { command: '', ...TASK_ACTION_DEFAULTS, ...stored, ...patch };
  if (merged.deliver === null) delete merged.deliver;
  if (merged.chain === null) delete merged.chain;
  return checkSettings(merged as unknown as TaskActionSettings);
}`],
];

function loadLair(folder) {
  const sources = paths.map(path => readFileSync(join(folder, path), 'utf8').split(/\r?\n/));
  const pieces = pinned.map(([index, exact]) => {
    const lines = exact.split('\n');
    const source = sources[index];
    const starts = source.flatMap((line, i) => line === lines[0] ? [i] : []);
    assert.equal(starts.length, 1, paths[index] + ': ' + lines[0]);
    const copy = source.slice(starts[0], starts[0] + lines.length);
    lines.forEach((line, i) => assert.equal(copy[i], line, paths[index] + ':' + (starts[0] + i + 1)));
    return copy.join('\n');
  });
  // Erase the types after checking the unmodified TypeScript.
  const body = pieces.join('\n')
    .replaceAll('export ', '').replaceAll(' as const', '')
    .replace('(value: unknown, range: { min: number; max: number }): value is number', '(value, range)')
    .replace('(raw: TaskActionSettings): TaskActionSettings', '(raw)')
    .replace('(stored: TaskActionSettings | undefined, patch: TaskActionSettingsPatch): TaskActionSettings', '(stored, patch)')
    .replace(': Record<string, unknown>', '').replace(' as unknown as TaskActionSettings', '');
  const exports = 'return { within, checkSettings, mergeSettings, PRECHECK_COMMAND_MAX, TASK_ACTION_DEFAULTS, TASK_ACTION_RANGES, TASK_CHAIN_RANGES, TASK_EVENT_LIMITS };';
  assert.equal(body.split('.trim()').length - 1, 3);
  const ascii = body.replace(/([\w.]+)\.trim\(\)/g, 'asciiTrim($1)');
  assert.equal(ascii.includes('.trim()'), false);
  const instantiate = code => new Function('wire', 'WireError', 'asciiTrim', code + '\n' + exports)(
    key => key, class WireError extends Error {}, s => s.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, '')
  );
  return [instantiate(ascii), instantiate(body)];
}

const [folder, seed = '1', random = '2000'] = process.argv.slice(2);
const [spec, original] = loadLair(folder);
const cases = [];
let kd1 = 0;
const kd1Examples = [];
function add(op, args, evaluate, label = op) {
  const input = [op, ...args].join(' ');
  const expected = String(evaluate(spec));
  const actual = String(evaluate(original));
  if (actual !== expected) {
    kd1++;
    if (kd1Examples.length < 5) kd1Examples.push({ label, expected, original: actual });
  }
  cases.push({ input, expected });
}
const defaults = spec.TASK_ACTION_DEFAULTS;
const base = { command: 'run', ...defaults };
const numberKeys = Object.keys(defaults);
const chainKeys = Object.keys(spec.TASK_CHAIN_RANGES);
const checked = (lair, raw) => lair.checkSettings({ ...base, ...raw });
const wireCodes = new Map([
  ['wireWork.schedule.localCommandLength', 1],
  ['wireWork.schedule.localCommandOneLine', 2],
  ['wireWork.schedule.actionInvalid', 3],
]);
function outcome(fn) {
  try {
    return { code: 0, value: fn() };
  } catch (error) {
    if (!wireCodes.has(error.message)) throw error;
    return { code: wireCodes.get(error.message) };
  }
}
const string = value => typeof value === 'string' ? value : '';
const hex = value => Buffer.from(string(value), 'utf8').toString('hex') || '_';
const num = (raw, placeholder = 0) => Number.isSafeInteger(raw) ? [1, raw] : [0, placeholder];
const numbers = raw => numberKeys.flatMap(key => num(raw[key], defaults[key]));
const deliver = d => [+(d !== undefined), hex(d?.sessionId), +(d?.prefix !== undefined), +(typeof d?.prefix === 'string'), hex(d?.prefix)];
const chain = c => [+(c !== undefined), ...chainKeys.flatMap(key => num(c?.[key], spec.TASK_CHAIN_RANGES[key].min))];
const code = raw => lair => outcome(() => checked(lair, raw)).code;

function command(value, label = 'command') {
  add('C', [hex(value)], code({ command: value }), label);
}
function delivery(value, label = 'delivery') {
  add('D', deliver(value), code({ deliver: value }), label);
}
function numeric(patch) {
  add('N', numbers({ ...base, ...patch }), code(patch));
}
function chained(value) {
  add('H', chain(value), code({ chain: value }));
}
function combined(patch, label = 'check_all') {
  const raw = { ...base, ...patch };
  add('A', [hex(raw.command), ...numbers(raw), ...deliver(raw.deliver), ...chain(raw.chain)], code(raw), label);
}
function trim(value) {
  add('T', [hex(value)], lair => {
    const result = outcome(() => checked(lair, { command: value }));
    if (result.code === 1) {
      // These trim fixtures fit the cap. A sentinel makes an all-space input rebuildable.
      assert.equal(checked(lair, { command: value + '!' }).command, '!');
      const end = Buffer.byteLength(value);
      return [end, end];
    }
    assert.equal(result.code, 0);
    const rebuilt = result.value.command;
    const start = Buffer.byteLength(value.slice(0, value.indexOf(rebuilt)));
    return [start, start + Buffer.byteLength(rebuilt)];
  }, 'trim ' + JSON.stringify(value));
}
function prefix(value) {
  add('P', [+(value !== undefined), hex(value)], lair =>
    +Object.hasOwn(checked(lair, { deliver: { sessionId: 'id', prefix: value } }).deliver, 'prefix'));
}
function merge(key, saved, patch, present) {
  const hasSaved = saved !== undefined;
  const optional = key === 'deliver' || key === 'chain';
  const patchObject = present ? { [key]: patch } : {};
  const stored = hasSaved ? { ...base, [key]: saved } : undefined;
  if (!hasSaved && key !== 'command') patchObject.command = 'run';
  add('M', [present ? (optional && patch === null ? 2 : 1) : 0, +hasSaved], lair => {
    const result = outcome(() => lair.mergeSettings(stored, patchObject));
    if (result.code !== 0) {
      // The command default is invalid, as are undefined/null patches on required fields.
      assert.equal(key === 'command' ? 1 : 3, result.code);
      const fallback = outcome(() => lair.mergeSettings(stored, key === 'command' ? {} : { command: 'run' }));
      if (fallback.code === 0 || present) {
        assert.ok(present && (patch === undefined || patch === null));
        return 2;
      }
      assert.equal(key, 'command');
      return 0;
    }
    const value = result.value[key];
    if (optional && value === undefined) {
      if (!present) assert.equal(hasSaved, false);
      return !present ? 0 : patch === null ? 3 : 2;
    }
    if (present && patch != null && JSON.stringify(value) === JSON.stringify(patch)) return 2;
    if (hasSaved && JSON.stringify(value) === JSON.stringify(saved)) return 1;
    assert.equal(value, lair.TASK_ACTION_DEFAULTS[key]);
    return 0;
  }, 'merge ' + key);
}

const constantValues = lair => [
  lair.PRECHECK_COMMAND_MAX,
  Number(pinned[7][1].match(/sessionId.length > (\d+)/)[1]),
  lair.TASK_EVENT_LIMITS.valueMax,
  ...Object.values(lair.TASK_ACTION_DEFAULTS),
  ...Object.values(lair.TASK_ACTION_RANGES).flatMap(r => [r.min, r.max]),
  ...Object.values(lair.TASK_CHAIN_RANGES).flatMap(r => [r.min, r.max]),
];
constantValues(spec).forEach((_, i) => add('K', [i], lair => constantValues(lair)[i]));
const invalidNumbers = [0.5, NaN, Infinity, -Infinity, 2 ** 53, -(2 ** 53), '10', null, undefined, true, {}];
const rangeValues = ({ min, max }) => [min - 1, min, min + 1, max - 1, max, max + 1, ...invalidNumbers];
for (const key of [...numberKeys, ...chainKeys]) {
  const isChain = chainKeys.includes(key);
  const ranges = isChain ? spec.TASK_CHAIN_RANGES : spec.TASK_ACTION_RANGES;
  const range = ranges[key];
  for (const value of rangeValues(range)) {
    add('W', [...num(value, range.min), range.min, range.max], lair => +lair.within(value, range));
    if (isChain) chained({ maxDepth: 4, maxPerRoot: 10, maxPerHour: 30, [key]: value });
    else numeric({ [key]: value });
  }
}
for (const value of [Number.MIN_SAFE_INTEGER, Number.MAX_SAFE_INTEGER, 0, 0.5]) {
  for (const range of [{ min: Number.MIN_SAFE_INTEGER, max: Number.MAX_SAFE_INTEGER }, { min: 1, max: 0 }]) {
    add('W', [...num(value), range.min, range.max], lair => +lair.within(value, range));
  }
}
function atUnits(char, units) {
  return char.repeat(Math.floor(units / char.length)) + 'x'.repeat(units % char.length);
}
for (const char of ['x', 'é', '한', '😀']) {
  for (const n of [1999, 2000, 2001]) {
    command('  ' + atUnits(char, n) + '\t');
    command(atUnits(char, n - 1) + '\0');
  }
  for (const n of [199, 200, 201]) delivery({ sessionId: ' ' + atUnits(char, n) + '\t' });
  for (const n of [3999, 4000, 4001]) delivery({ sessionId: ' id ', prefix: atUnits(char, n - 1) + ' ' });
}
for (const ch of ['\0', '\t', '\n', '\r', '\x1f', '\x7f', '\x80', '\x9f', '\xa0', '\u2028', '\u2029', '\u202a']) {
  command('a' + ch + 'b');
  delivery({ sessionId: 'a' + ch + 'b' });
  delivery({ sessionId: 'id', prefix: ch });
}
for (const value of ['', ' \t\r\n\v\f ', null, 42, undefined, false, {}]) {
  command(value);
  delivery({ sessionId: value });
  if (typeof value !== 'string') delivery({ sessionId: 'id', prefix: value });
}
for (const ch of ['\xa0', '\u2003', '\u2028', '\u2029', '\ufeff']) {
  command(ch, 'command ' + JSON.stringify(ch));
  delivery({ sessionId: ch + 'id' + ch }, 'session ' + JSON.stringify(ch));
  if (!/[\u2028\u2029]/u.test(ch)) trim(' ' + ch + 'é' + ch + '\t');
}
for (const value of ['', ' \t\r\n\v\f ', ' \té😀한  ', '  a\tb ', 'abc']) trim(value);
for (const value of [undefined, '', ' ', '\t', '\u2029', '😀']) prefix(value);
for (const value of [undefined, null, false, {}, 1]) {
  delivery(value);
  chained(value);
}
for (const raw of [
  {}, { command: '', idleSeconds: 0, deliver: null, chain: null },
  { command: 'a\nb', idleSeconds: 0, deliver: null, chain: null },
  { idleSeconds: 0, deliver: null, chain: null },
  { deliver: null, chain: null }, { chain: null },
  { command: '\xa0', deliver: { sessionId: 's' } },
  { command: ' echo\tworld ', deliver: { sessionId: ' 🐈 ', prefix: '\0' },
    chain: { maxDepth: 20, maxPerRoot: 1000, maxPerHour: 10000 } },
]) combined(raw);

const layers = [
  ['command', 'saved', 'patch'],
  ['idleSeconds', 121, 122], ['retryMax', 4, 5], ['retryDelaySeconds', 6, 7], ['aiDailyMax', 11, 12],
  ['deliver', { sessionId: 'saved' }, { sessionId: 'patch', prefix: 'prefix' }],
  ['chain', { maxDepth: 2, maxPerRoot: 3, maxPerHour: 4 }, { maxDepth: 5, maxPerRoot: 6, maxPerHour: 7 }],
];
for (const [key, saved, patch] of layers) {
  for (const prior of [undefined, saved]) {
    merge(key, prior, undefined, false);
    for (const next of [patch, undefined, null]) merge(key, prior, next, true);
  }
}

let state = Number(BigInt.asUintN(32, BigInt(seed)));
function next() {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return state;
}
const pick = values => values[Math.floor(next() / 2 ** 32 * values.length)];
const glyphs = ['a', 'é', '한', '😀', ' ', '\t', '\xa0', '\u2028', '\x9f', '\x7f'];
const sampleText = () => Array.from({ length: pick([0, 1, 3, 8, 20]) }, () => pick(glyphs)).join('');
const sampleFields = ranges => Object.fromEntries(Object.entries(ranges).map(([key, range]) =>
  [key, pick([range.min, range.max, Math.floor((range.min + range.max) / 2), pick(rangeValues(range))])]));
for (let i = 0; i < Number(random); i++) {
  const text = sampleText();
  const deliveryValue = pick([undefined, null, { sessionId: pick(['session', text]), prefix: pick([undefined, '', sampleText(), 1]) }]);
  const chainValue = pick([undefined, null, sampleFields(spec.TASK_CHAIN_RANGES)]);
  const fields = sampleFields(spec.TASK_ACTION_RANGES);
  switch (i % 8) {
    case 0: command(text); break;
    case 1: delivery(deliveryValue); break;
    case 2: chained(chainValue); break;
    case 3: numeric(fields); break;
    case 4: combined({ ...fields, command: pick(['run', text]), deliver: deliveryValue, chain: chainValue }); break;
    case 5: trim(' \t' + text.replace(/[\u2028\x9f\x7f]/g, 'x') + ' \r'); break;
    case 6: prefix(pick([undefined, text])); break;
    case 7: {
      const [key, saved, patch] = pick(layers);
      merge(key, pick([undefined, saved]), pick([patch, null, undefined]), pick([true, false]));
      break;
    }
  }
}
console.log(JSON.stringify({ cases, kd1, kd1Examples }));
