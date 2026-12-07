import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, seed = '1', random = '500'] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
for (const [path, ranges] of Object.entries(pin)) {
  const actual = readFileSync(join(copy, path), 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(ranges)) {
    const [first, last] = range.split(':').map(Number);
    assert.equal(lines.length, last - first + 1);
    lines.forEach((line, i) => assert.equal(actual[first + i - 1], line, path + ':' + (first + i)));
  }
}
const source = range => pin['src/renderer/start-work.ts'][range].join('\n');
const oracle = runInNewContext(stripTypeScriptTypes(`
(() => {
  let rows, stamps, sortedIds, visible, confirmed, pickedId, shown, language, run, delay, scanOffset, guideFolders;
  const scheduleScan = value => { delay = value; };
  const uiLanguage = () => language;
  const needText = item => item.reason ? 'n' + item.index : '';
  const failText = item => item.reason ? 'f' + item.index : '';
  ${['22:26', '59:67', '80:83', '101:106', '121:142', '254:254', '260:273'].map(source).join('\n')}
  function reset(input, engines, picked = '') {
    rows = new Map(input.map(row => [row.id, row]));
    stamps = new Map(input.map(row => [row.id, Date.parse(row.lastAt)]).filter(([, ms]) => Number.isFinite(ms)));
    confirmed = new Set(engines);
    pickedId = picked;
    reorder();
  }
  return {
    order(input, engines, picked) {
      reset(input, engines, picked);
      return [sortedIds.map(id => input.findIndex(row => row.id === id)),
        visible.map(row => input.indexOf(row)), pickedId !== ''];
    },
    fill(states, old) {
      confirmed = new Set(old);
      const changed = fillConfirmed({ engineStates: states });
      return [changed, [...confirmed]];
    },
    upsert(input, incoming) {
      reset(input, []);
      absorb({ rows: incoming, engineStates: [] });
      return [...rows.values()].map(row => [row, Number.isFinite(stamps.get(row.id)) ? stamps.get(row.id) : null]);
    },
    delay(more, state) { followScan({ more, state }); return delay; },
    signature(input, limit, lang, picked, active) {
      visible = input;
      shown = limit;
      language = lang;
      pickedId = picked;
      run = active;
      return [runKey(), signature()];
    },
    judge,
  };
})()`, { mode: 'strip' }));
const engines = ['claude', 'codex', 'grok', 'opencode', 'qwen'];
const states = ['running', 'paused', 'done', 'cancelled', 'gone'];
const kinds = ['thread', 'project', 'other'];
const outcomes = ['imported', 'already', 'needs_action', 'failed', 'other'];
const n = value => Number(value);
const hex = (value = '') => 's' + Buffer.from(value).toString('hex');
const ms = value => Number.isFinite(Date.parse(value)) ? Date.parse(value) : '-';
const stampInputs = [undefined, '', 'invalid', '1970-01-01T00:00:00.000Z',
  '1969-12-31T23:59:59.999Z', '2026-12-07T00:00:00.001Z', '2026-12-07T00:00:00.000Z'];
const packRow = (r, stamp = ms(r.lastAt)) => [
  hex(r.id), stamp ?? '-', n(r.other), n(r.broad), hex(r.name), hex(r.lastAt), hex(r.branch),
  r.engines.length, ...r.engines.flatMap(e => [engines.indexOf(e.engine), e.count, n(e.approx)]),
];
const packRows = rows => [rows.length, ...rows.flatMap(row => packRow(row))];
const packEngines = values => [values.length, ...values.map(e => engines.indexOf(e))];
const cases = [];
function add(op, args, expected, perf = false, kd = false) {
  cases.push({ op, input: [op, ...args].join('\t'), expected: expected.join('\t'), kd, perf });
}
function order(rows, confirmed, picked, op = 'order_m', perf = false) {
  const [ordered, visible, keep] = oracle.order(rows, confirmed, picked);
  add(op, [...packRows(rows), ...packEngines(confirmed), hex(picked)],
    [ordered.join(','), visible.join(','), n(keep)], perf);
}
function fill(states, old, perf = false) {
  const [changed, next] = oracle.fill(states, old);
  add('fill_confirmed', [states.length, ...states.flatMap(e => [engines.indexOf(e.engine), n(e.probed), n(e.installed)]),
    ...packEngines(old)], [n(changed), next.map(e => engines.indexOf(e)).join(',')], perf);
}
function upsert(rows, incoming, perf = false) {
  const next = oracle.upsert(rows, incoming);
  add('upsert_rows', [...packRows(rows), ...packRows(incoming)],
    [next.length, ...next.flatMap(([row, stamp]) => packRow(row, stamp ?? '-'))], perf);
}
function delay(more, state, perf = false) {
  add('scan_delay', [n(more), Math.min(states.indexOf(state), 2)], [oracle.delay(more, state)], perf);
}
function signature(rows, shown, language, picked, run, perf = false) {
  const [key, result] = oracle.signature(rows, shown, language, picked, run);
  const oversized = rows.slice(0, shown).some(row =>
    [row.id, row.name, row.lastAt ?? '', row.branch ?? ''].some(s => Buffer.byteLength(s) > 1_000_000) ||
    row.engines.length > 1_000);
  const expected = oversized ? '' : result;
  add('signature', [...packRows(rows), shown, hex(language), hex(picked), hex(key)],
    [hex(expected)], perf, expected !== result);
}
function judge(items, perf = false) {
  items = items.map((item, index) => ({ ...item, index,
    sessionId: item.session ? 'id' + index : '', title: index % 2 ? '제목' : '' }));
  const result = oracle.judge(items, '이름');
  const expected = result.phase === 'ok' ? 'o' + result.sessionId.slice(2) : result.reason ?? '-';
  add('judge', [items.length, ...items.flatMap(item => [kinds.indexOf(item.kind),
    outcomes.indexOf(item.outcome), n(!!item.sessionId), n(item.reason)])], [expected], perf);
}
const eng = (engine = 'codex', count = 1, approx = false) => ({ engine, count, approx });
const row = (id, options = {}) => ({ id, name: '작업😀', other: false, broad: false, engines: [eng()], ...options });
const item = (kind, outcome, session = false, reason = true) => ({ kind, outcome, session, reason });
const base = stampInputs.map((lastAt, i) => row('id' + i, { lastAt }));
const hidden = [row('other', { other: true }), row('broad', { broad: true }),
  row('none', { engines: [] }), row('mixed', { engines: [eng('grok'), eng()] })];
for (const picked of ['', 'id3', 'other', 'broad', 'mixed', 'missing']) {
  order([...base, ...hidden, row('tie', { lastAt: base[3].lastAt })], ['codex'], picked);
}
order(base, [], 'id0');
order([], [], '');
const status = (engine, probed, installed) => ({ engine, probed, installed });
const statuses = [status('codex', true, true), status('claude', true, true),
  status('codex', true, true), status('grok', true, false), status('qwen', false, true)];
for (const old of [[], ['codex'], ['claude', 'codex'], ['qwen', 'codex']]) fill(statuses, old);
fill([], ['codex']);
fill([], []);
upsert([], []);
upsert(base, []);
upsert([], [row('new'), row('new', { name: 'updated' })]);
upsert(base, [row('id0', { lastAt: base[4].lastAt }), row('id5', { lastAt: 'invalid' }), row('new')]);
for (const state of states) for (const more of [false, true]) delay(more, state);
for (const shown of [0, 1, 2, 9, 4294967295]) {
  signature([row('a:|,+\n', { engines: [eng('qwen', 4294967295, true), eng('grok', 0)] }),
    row('b', { engines: [], branch: '🌿', lastAt: 'invalid' })], shown, 'ko', 'b',
    { phase: 'failed', name: '작업', reason: '실패' });
}
signature([], 0, '', '', undefined);
signature([row('wide', { engines: Array.from({ length: 1001 }, () => eng()) })], 1, 'ko', '', undefined);
judge([]);
for (const outcome of outcomes) for (const kind of kinds) {
  judge([item(kind, outcome, true), item('thread', 'failed')]);
  judge([item(kind, outcome, false, false)]);
}
judge([item('project', 'failed'), item('thread', 'needs_action'), item('thread', 'failed')]);
judge([item('thread', 'failed'), item('thread', 'already', true), item('thread', 'imported', true)]);
judge([item('thread', 'failed', false, false), item('project', 'needs_action')]);
judge([item('project', 'failed'), item('project', 'needs_action')]);

let rng = Number(seed) >>> 0;
const rand = limit => {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return (rng >>> 8) % limit;
};
const choose = values => values[rand(values.length)];
const randomRow = id => row(id, { lastAt: choose(stampInputs), branch: choose([undefined, '🌿', '', '+']),
  other: rand(8) === 0, broad: rand(8) === 0,
  engines: Array.from({ length: rand(5) }, () => eng(choose(engines), rand(100000), !!rand(2))) });
for (let i = 0; i < Number(random); i++) {
  const rows = Array.from({ length: rand(36) }, (_, j) => randomRow('r' + j));
  const input = Array.from({ length: rand(18) }, () => randomRow('r' + rand(45)));
  const old = engines.filter(() => rand(2));
  order(rows, old, 'r' + rand(36));
  upsert(rows, input);
  fill(Array.from({ length: rand(33) }, () => status(choose(engines), !!rand(2), !!rand(2))), old);
  signature(rows, rand(40), choose(['ko', 'en', '🗣']), 'r3', undefined);
  judge(Array.from({ length: rand(32) }, () => item(choose(kinds), choose(outcomes), !!rand(2), !!rand(2))));
}
const perfRows = size => Array.from({ length: size }, (_, i) =>
  randomRow('perf' + i));
order(perfRows(300), engines.slice(0, 3), 'perf42', 'order_m', true);
order(perfRows(2000), engines.slice(0, 4), 'perf42', 'order_l', true);
upsert(perfRows(300), perfRows(150).map((r, i) => i % 2 ? r : { ...r, id: 'new' + i }), true);
signature(perfRows(12), 8, 'ko', 'perf5', { phase: 'running', name: '작업' }, true);
judge(Array.from({ length: 400 }, (_, i) => item(i % 2 ? 'thread' : 'project', 'failed')), true);
delay(false, 'paused', true);
fill(statuses, ['qwen', 'codex'], true);
console.log(JSON.stringify(cases));
