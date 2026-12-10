import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

// Each judged range is pinned by line numbers, line count and sha256 prefix; no Lair text is stored here.
const ranges = [
  ['src/backend/automation/action-requests.ts', 11, 17, 7, '0cbc15f195462b68'],
  ['src/backend/automation/action-requests.ts', 23, 51, 29, '16bd57a88ed37d5f'],
  ['src/shared/task-actions.ts', 7, 14, 8, 'c0cb41e806af2eb1'],
  ['src/shared/task-actions.ts', 18, 22, 5, '889a543cfe15e826'],
  ['src/shared/task-actions.ts', 28, 37, 10, 'addf497fb8c0a932'],
  ['src/shared/schedules.ts', 11, 11, 1, 'ad0ce4efc20c3787'],
];

function loadLair(folder) {
  const pieces = ranges.map(([path, first, last, count, digest]) => {
    const lines = readFileSync(join(folder, path), 'utf8').split('\n').slice(first - 1, last);
    assert.equal(lines.length, count, `${path}:${first}`);
    assert.equal(createHash('sha256').update(lines.join('\n')).digest('hex').slice(0, 16), digest, `${path}:${first}-${last}`);
    return lines.join('\n');
  });
  // Erase the types after checking the unmodified TypeScript.
  let body = pieces.join('\n').replaceAll('export ', '').replaceAll(' as const', '');
  for (const [typed, plain] of [
    ['(field: string, value: unknown, range: { min: number; max: number }): void', '(field, value, range)'],
    ['(raw: TaskActionSettings): TaskActionSettings', '(raw)'],
    ['(stored: TaskActionSettings | undefined, patch: TaskActionSettingsPatch): TaskActionSettings', '(stored, patch)'],
    [': Record<string, unknown>', ''],
    [' as unknown as TaskActionSettings', ''],
  ]) {
    assert.equal(body.split(typed).length, 2, typed);
    body = body.replace(typed, plain);
  }
  const exports = 'return { checkRange, checkSettings, mergeSettings, PRECHECK_COMMAND_MAX, TASK_ACTION_DEFAULTS, TASK_ACTION_RANGES, TASK_CHAIN_RANGES, TASK_EVENT_LIMITS };';
  assert.equal(body.split('.trim()').length - 1, 3);
  const ascii = body.replace(/([\w.]+)\.trim\(\)/g, 'asciiTrim($1)');
  assert.equal(ascii.includes('.trim()'), false);
  class WireError extends Error {
    constructor(wired) { super(wired.key); this.wired = wired; }
  }
  const instantiate = code => new Function('wire', 'WireError', 'asciiTrim', code + '\n' + exports)(
    (key, params) => ({ key, ...params }), WireError, s => s.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, '')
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
// A thrown wire object becomes the port's Check, with the field name and limits the host would format.
function verdict(error) {
  const w = error.wired;
  if (w === undefined) throw error;
  switch (w.key) {
    case 'wireWork.schedule.localCommandLength': return `command_length:${w.max}`;
    case 'wireWork.schedule.localCommandOneLine': return 'command_one_line';
    case 'wireWork.schedule.actionRange': return `range:${w.field}:${w.min}:${w.max}`;
    case 'wireWork.schedule.actionDeliverSession': return `deliver_session:${w.max}`;
    case 'wireWork.schedule.actionDeliverPrefix': return `deliver_prefix:${w.max}`;
    default: throw error;
  }
}
function outcome(fn) {
  try {
    return { check: 'ok', value: fn() };
  } catch (error) {
    return { check: verdict(error) };
  }
}
const string = value => typeof value === 'string' ? value : '';
const hex = value => Buffer.from(string(value), 'utf8').toString('hex') || '_';
const int = raw => Number.isSafeInteger(raw) ? String(raw) : '-';
const numbers = raw => numberKeys.map(key => int(raw[key]));
const deliver = d => [d === undefined ? 0 : d?.prefix === undefined ? 1 : typeof d.prefix !== 'string' ? 2 : 3,
  hex(d?.sessionId), hex(d?.prefix)];
const chain = c => c === undefined ? '-' : chainKeys.map(key => int(c?.[key])).join(',');
const code = raw => lair => outcome(() => checked(lair, raw)).check;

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
  add('H', [chain(value)], code({ chain: value }));
}
function combined(patch, label = 'check_all') {
  const raw = { ...base, ...patch };
  add('A', [hex(raw.command), ...numbers(raw), ...deliver(raw.deliver), chain(raw.chain)], code(raw), label);
}
function trim(value) {
  add('T', [hex(value)], lair => {
    const result = outcome(() => checked(lair, { command: value }));
    if (result.check.startsWith('command_length')) {
      // These trim fixtures fit the cap. A sentinel makes an all-space input rebuildable.
      assert.equal(checked(lair, { command: value + '!' }).command, '!');
      const end = Buffer.byteLength(value);
      return [end, end];
    }
    assert.equal(result.check, 'ok');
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
    if (result.check !== 'ok') {
      // The command default is invalid, as are undefined/null patches on required fields.
      assert.ok(result.check.startsWith(key === 'command' ? 'command_length:' : `range:${key}:`), result.check);
      const fallback = outcome(() => lair.mergeSettings(stored, key === 'command' ? {} : { command: 'run' }));
      if (fallback.check === 'ok' || present) {
        assert.ok(present && (patch === undefined || patch === null));
        return 'patch';
      }
      assert.equal(key, 'command');
      return 'default';
    }
    const value = result.value[key];
    if (optional && value === undefined) {
      if (!present) assert.equal(hasSaved, false);
      return !present ? 'default' : patch === null ? 'removed' : 'patch';
    }
    if (present && patch != null && JSON.stringify(value) === JSON.stringify(patch)) return 'patch';
    if (hasSaved && JSON.stringify(value) === JSON.stringify(saved)) return 'stored';
    assert.equal(value, lair.TASK_ACTION_DEFAULTS[key]);
    return 'default';
  }, 'merge ' + key);
}

const constantValues = lair => [
  lair.PRECHECK_COMMAND_MAX,
  lair.TASK_EVENT_LIMITS.deliverSessionMax,
  lair.TASK_EVENT_LIMITS.valueMax,
  ...Object.values(lair.TASK_ACTION_DEFAULTS),
  ...Object.values(lair.TASK_ACTION_RANGES).flatMap(r => [r.min, r.max]),
  ...Object.values(lair.TASK_CHAIN_RANGES).flatMap(r => [r.min, r.max]),
];
constantValues(spec).forEach((_, i) => add('K', [i], lair => constantValues(lair)[i]));
const within = (value, range) => lair => +(outcome(() => lair.checkRange('f', value, range)).check === 'ok');
const invalidNumbers = [0.5, NaN, Infinity, -Infinity, 2 ** 53, -(2 ** 53), '10', null, undefined, true, {}];
const rangeValues = ({ min, max }) => [min - 1, min, min + 1, max - 1, max, max + 1, ...invalidNumbers];
for (const key of [...numberKeys, ...chainKeys]) {
  const isChain = chainKeys.includes(key);
  const ranges = isChain ? spec.TASK_CHAIN_RANGES : spec.TASK_ACTION_RANGES;
  const range = ranges[key];
  for (const value of rangeValues(range)) {
    add('W', [int(value), range.min, range.max], within(value, range));
    if (isChain) chained({ maxDepth: 4, maxPerRoot: 10, maxPerHour: 30, [key]: value });
    else numeric({ [key]: value });
  }
}
for (const value of [Number.MIN_SAFE_INTEGER, Number.MAX_SAFE_INTEGER, 0, 0.5]) {
  for (const range of [{ min: Number.MIN_SAFE_INTEGER, max: Number.MAX_SAFE_INTEGER }, { min: 1, max: 0 }]) {
    add('W', [int(value), range.min, range.max], within(value, range));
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

const beforeFixed = cases.length;
const goodChain = { maxDepth: 4, maxPerRoot: 10, maxPerHour: 30 };
const bad = ({ min, max }) => [min - 1, max + 1, min + 0.5, NaN, null, '10'];
// One field out of range with the others valid, then two at once (the first in Lair order wins).
for (const key of numberKeys) {
  for (const value of bad(spec.TASK_ACTION_RANGES[key])) combined({ [key]: value, chain: goodChain });
}
for (const key of chainKeys) {
  for (const value of bad(spec.TASK_CHAIN_RANGES[key])) combined({ chain: { ...goodChain, [key]: value } });
}
for (const [i, a1] of numberKeys.entries()) {
  for (const a2 of numberKeys.slice(i + 1)) { numeric({ [a1]: -1, [a2]: -1 }); combined({ [a1]: -1, [a2]: -1 }); }
  combined({ [a1]: -1, deliver: { sessionId: '' }, chain: null });
}
for (const [i, c1] of chainKeys.entries()) {
  for (const c2 of chainKeys.slice(i + 1)) chained({ ...goodChain, [c1]: -1, [c2]: -1 });
}
for (const sessionId of ['', 'x'.repeat(200), 'x'.repeat(201), 'a\u0001b', null, 42]) {
  delivery({ sessionId });
  combined({ deliver: { sessionId } });
  combined({ deliver: { sessionId }, chain: null });
}
for (const value of [undefined, 1, null, {}, 'p'.repeat(4000), 'p'.repeat(4001), 'p'.repeat(200), 'p'.repeat(201)]) {
  delivery({ sessionId: 'id', prefix: value });
  combined({ deliver: { sessionId: 'id', prefix: value }, chain: null });
}
chained(null);
combined({ chain: null });
combined({ deliver: null, chain: goodChain });
const odd = [...Array.from({ length: 32 }, (_, i) => i), ...Array.from({ length: 33 }, (_, i) => 127 + i),
  0x2028, 0x2029, 0x22, 0x5c, 0xfeff].map(i => String.fromCharCode(i));
for (const ch of odd) {
  for (const text of [ch, 'a' + ch + 'b', ch + 'ab', 'ab' + ch]) {
    command(text, 'command ' + JSON.stringify(text));
    delivery({ sessionId: text }, 'session ' + JSON.stringify(text));
  }
  delivery({ sessionId: 'id', prefix: ch });
}
for (const text of ['', '\t', '\t\t\t', 'x'.repeat(1998) + '😀', 'x'.repeat(1999) + '😀', ' ' + 'x'.repeat(1998) + '😀 ']) {
  command(text);
  combined({ command: text });
}
const fixed = cases.length - beforeFixed;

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
console.log(JSON.stringify({ cases, fixed, kd1, kd1Examples }));
