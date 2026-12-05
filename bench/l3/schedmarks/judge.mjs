import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [file, seed, random, runner, lane] = process.argv.slice(2);
const source = readFileSync(file);
const prefix = Buffer.from('blob ' + source.length + '\0');
assert.equal(createHash('sha1').update(prefix).update(source).digest('hex'),
  'a6eb4611d5ab65ef8f1c1aa03fa71695c27e8fae', 'Lair source differs from the pinned blob');
const ts = source.toString('utf8');
const lines = ts.trimEnd().split('\n');
assert.equal(lines.length, 64);
assert.match(lines[40], /^export function buildScheduleMarks\(/);
const js = stripTypeScriptTypes(ts.replace(/^import type .*;\n/gm, ''));
const { buildScheduleMarks } = await import('data:text/javascript;base64,' + Buffer.from(js).toString('base64'));

let state = Number(seed) >>> 0;
const rand = n => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
};
const ids = ['', 'a', 'b', 'dead', '한글', '🌙', 'e\u0301', 'é', 'line\nbreak', '\0'];
const live = id => id !== 'dead';
const same = sessionId => ({ kind: 'same', sessionId });
const make = (i, fields = {}) => ({
  id: 's' + i, name: 'name-' + i, engine: 'codex', projectPath: '/p/' + i, runs: [], ...fields,
});
const run = sessionId => ({ sessionId });
const fixtures = [[], [
  make(0, { chat: same('한글'), lastSessionId: 'b', runs: [run('a')], paused: true, nextAt: '' }),
  make(1, { chat: same('dead'), lastSessionId: 'a', runs: [run('b')] }),
  make(2, { chat: same(''), runs: [run(''), {}, run('dead'), run('🌙'), run('b')] }),
  make(3, { chat: same('한글'), done: true, id: 's0' }),
  make(4, { chat: same('b'), id: 's0', done: true }),
  make(5, { chat: same('한글') }),
  make(6, { chat: same('a'), local: true }),
  make(7, { chat: same('a'), script: true }),
  make(8, { chat: { kind: 'none' }, lastSessionId: 'a' }),
  make(9, { chat: same('dead'), lastSessionId: '', runs: [run('')] }),
  make(10, { chat: same('한글'), id: '' }),
  make(11, { chat: same('한글'), id: '' }),
]];
for (let t = 0; t < Number(random); t++) {
  fixtures.push(Array.from({ length: rand(25) }, (_, i) => {
    const id = () => ids[rand(ids.length)];
    return make(i, {
      id: id(), chat: [undefined, { kind: 'none' }, same(id())][rand(3)],
      lastSessionId: rand(2) ? id() : undefined,
      runs: Array.from({ length: rand(8) }, () => rand(3) ? run(id()) : {}),
      done: rand(5) === 0, local: rand(7) === 0, script: rand(7) === 0,
      paused: rand(2) === 0, nextAt: rand(2) ? id() : undefined,
    });
  }));
}

const flag = value => Number(Boolean(value));
const col = (values, encode = flag) => [values.length, ...values.map(encode)].join(' ');
const hex = s => Buffer.from(s).toString('hex') || '-';
const call = (op, ...args) => [op, ...args].join(' ');
const equal = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const mismatch = [
  [call('marks', col([], hex), col([true])), []],
  [call('marks', col(['a'], hex), col([])), []],
  [call('linked', col(['a'], hex), col([], hex), col([false])), []],
  [call('linked', col(['a'], hex), col(['s'], hex), col([])), []],
  [call('linked', col([], hex), col(['s'], hex), col([])), []],
];
const first = [
  [call('pick', 0, 1, 0, 1, '3 2 -1 1', 0, 0), [3, 2]],
  [call('pick', 0, 0, 0, 0, '2 2 -1', 0, 0), [0, -1]],
];
for (const a of [0, 1]) for (const b of [0, 1]) {
  first.push([call('kind', a, b), [a && b ? 0 : 1]]);
}
const boundaryCount = first.length;

const data = fixtures.map(schedules => {
  const expected = buildScheduleMarks(schedules, live);
  const expectedByName = new Map();
  for (const [id, marks] of expected.marks) {
    for (const mark of marks) expectedByName.set(mark.name, [id, mark.kind]);
  }
  const sameIds = schedules.map(s => s.chat?.kind === 'same' ? s.chat.sessionId : '');
  const skip = schedules.map(s => Boolean(s.local || s.script));
  const requests = schedules.map((s, i) => {
    if (skip[i]) return null;
    const sameId = sameIds[i];
    const runIds = s.runs.map(r => r.sessionId);
    const isAlive = id => flag(id && live(id));
    const expectedId = expectedByName.get(s.name)?.[0];
    let choice = [0, -1];
    if (expectedId !== undefined) {
      if (sameId === expectedId) choice = [1, -1];
      else if (s.lastSessionId === expectedId) choice = [2, -1];
      else choice = [3, runIds.indexOf(expectedId)];
    }
    const request = first.length;
    first.push([call('pick', flag(sameId), isAlive(sameId), flag(s.lastSessionId), isAlive(s.lastSessionId),
      col(runIds, isAlive), flag(s.done), flag(s.chat?.kind === 'none')), choice]);
    return request;
  });
  return { schedules, expected, expectedByName, sameIds, skip, requests };
});

function execute(cases) {
  const result = spawnSync(runner, ['cases', lane], {
    input: cases.map(([input]) => input).join('\n') + '\n',
    encoding: 'utf8', maxBuffer: 32 * 1024 * 1024, timeout: 120_000,
  });
  if (result.error) throw result.error;
  assert.equal(result.status, 0, result.stderr || result.signal);
  const rows = result.stdout.trimEnd().split('\n').map(JSON.parse);
  assert.equal(rows.length, cases.length);
  return rows;
}

let differences = 0;
function check(actual, expected, label) {
  if (!equal(actual, expected)) {
    if (differences < 5) console.error(label, { expected, actual });
    differences++;
  }
}

// Reconstruct group keys from each first member and group boundaries from the header.
function decode(row, keys) {
  const groups = new Map();
  for (const member of row.slice(keys.length)) {
    assert(Number.isInteger(member) && member >= 0 && member < keys.length);
    const g = row[member];
    assert(Number.isInteger(g) && g >= 0 && g < keys.length);
    if (!groups.has(g)) groups.set(g, [keys[member], []]);
    groups.get(g)[1].push(member);
  }
  return [...groups.values()];
}

const picks = execute(first);
picks.forEach((actual, i) => check(actual, first[i][1], 'decision ' + i));
const second = [...mismatch,
  [call('marks', col(['', 'ignored', 'é', 'e\u0301', 'é'], hex), col([true, false, true, true, true])),
    [-1, -1, 0, 1, 0, 2, 4, 3]],
  [call('linked', col(['a', '', 'a', '한글', 'a'], hex), col(['s', 's', 's', 's', 's'], hex),
    col([true, false, false, false, false])), [-1, -1, 0, 1, 0, 2, 3]],
];
for (const part of data) {
  const { schedules, expectedByName, sameIds, skip, requests } = part;
  const picked = schedules.map((s, i) => {
    if (requests[i] === null) return '';
    const [code, index] = picks[requests[i]];
    return ['', sameIds[i], s.lastSessionId, s.runs[index]?.sessionId][code] ?? '';
  });
  const marks = second.length;
  second.push([call('marks', col(picked, hex), col(picked))]);
  const linked = second.length;
  second.push([call('linked', col(sameIds, hex), col(schedules.map(s => s.id), hex), col(skip))]);
  const kinds = picked.map((id, i) => {
    if (!id) return null;
    const at = second.length;
    second.push([call('kind', flag(sameIds[i]), flag(id === sameIds[i])),
      [expectedByName.get(schedules[i].name)?.[1] === 'same' ? 0 : 1]]);
    return at;
  });
  Object.assign(part, { picked, marks, linked, kinds });
}
const rows = execute(second);
second.forEach(([, expected], i) => {
  if (expected !== undefined) check(rows[i], expected, 'boundary/kind ' + i);
});

for (const [i, part] of data.entries()) {
  const { schedules, expected, expectedByName, sameIds, skip, picked, marks, linked, kinds } = part;
  const markKeys = [...expected.marks.keys()];
  const linkKeys = [...expected.linked.keys()];
  const markHeader = schedules.map(s => markKeys.indexOf(expectedByName.get(s.name)?.[0]));
  const linkHeader = sameIds.map((id, j) => skip[j] ? -1 : linkKeys.indexOf(id));
  const markMembers = [...expected.marks.values()].flatMap(ms => ms.map(m => schedules.findIndex(s => s.name === m.name)));
  const linkMembers = [...expected.linked].flatMap(([key, set]) => [...set].map(id =>
    schedules.findIndex((s, j) => !skip[j] && sameIds[j] === key && s.id === id)));
  check(rows[marks], [...markHeader, ...markMembers], 'mark layout ' + i);
  check(rows[linked], [...linkHeader, ...linkMembers], 'linked layout ' + i);
  // A malformed layout already counts as a difference and cannot be decoded.
  if (!equal(rows[marks], [...markHeader, ...markMembers]) ||
      !equal(rows[linked], [...linkHeader, ...linkMembers])) continue;
  const actualMarks = decode(rows[marks], picked).map(([key, members]) => [key, members.map(j => {
    const { id, name, nextAt, paused } = schedules[j];
    return { id, name, kind: rows[kinds[j]][0] === 0 ? 'same' : 'new',
      ...(nextAt !== undefined ? { nextAt } : {}), ...(paused ? { paused: true } : {}) };
  })]);
  const actualLinked = decode(rows[linked], sameIds).map(([key, members]) => [key, members.map(j => schedules[j].id)]);
  const entries = schedules.filter((_, j) => !skip[j]).map(({ id, name, engine, projectPath, done }) =>
    ({ id, name, engine, projectPath, done: Boolean(done) }));
  check(actualMarks, [...expected.marks], 'marks ' + i);
  check(actualLinked, [...expected.linked].map(([id, set]) => [id, [...set]]), 'linked ' + i);
  check(entries, expected.entries, 'entries ' + i);
}
console.log(JSON.stringify({ batches: data.length, decisions: first.length - boundaryCount,
  requests: first.length + second.length, kd1: mismatch.length, differences }));
