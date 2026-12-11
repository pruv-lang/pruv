import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const pin = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const source = 'src/desktop/app-lifecycle.ts';
const digest = '6826b8731a082291a2802159b5cffc59b57e5453265a1a5b7d2df28d6d7edb7b';
const [mode, location, ...lanes] = process.argv.slice(2);
assert(['git', 'copy'].includes(mode));
const blob = mode === 'copy'
  ? readFileSync(statSync(location).isDirectory() ? join(location, source) : location)
  : execFileSync('git', ['-C', location || join(homedir(), 'Projects/lair'), 'show', `${pin}:${source}`]);
assert.equal(createHash('sha256').update(blob).digest('hex'), digest);
const lines = blob.toString('utf8').split('\n');
const body = lines.slice(693, 703).join('\n');
const clear = lines.slice(822, 826).join('\n');

function build(declaration, deps, Date) {
  const js = stripTypeScriptTypes(declaration + '\nfunction clearVeil() {\n' + clear + '\n}');
  return new Function('deps', 'Date', js + `
    return {
      delay: updateExitDelay,
      show: showUpdateRestartVeil,
      clear: clearVeil,
      setForJudge: value => { restartVeilSentAt = value; },
    };
  `)(deps, Date);
}

let clock = 0;
let reads = 0;
let windows = 0;
const actions = [];
const deps = {
  registry: {pages: () => Array(windows)},
  send: {toAll: (event, value) => actions.push([event, value])},
};
const fakeDate = {now: () => { reads++; actions.push('clock'); return clock; }};
const veil = build(body, deps, fakeDate);
assert.equal(veil.delay(), 100);
veil.show();
veil.clear();
assert.deepEqual(actions, []);
assert.equal(reads, 0);
windows = 1;
veil.show();
assert.deepEqual(actions.splice(0), [['lair:update-restarting', true], 'clock']);
assert.equal(reads, 1);
clock = 1399;
assert.equal(veil.delay(), 101);
assert.deepEqual(actions.splice(0), ['clock']);
windows = 0;
veil.show();
assert.equal(veil.delay(), 101);
assert.deepEqual(actions.splice(0), ['clock']);
veil.clear();
veil.clear();
assert.equal(veil.delay(), 100);
assert.deepEqual(actions.splice(0), [['lair:update-restarting', false]]);
assert.equal(reads, 3);

const bound = 8_640_000_000_000_000;
const fixed = [
  ['absent', null, 0, 100],
  ['absent negative extreme', null, -bound, 100],
  ['absent positive extreme', null, bound, 100],
  ['epoch and equal', 0, 0, 1500],
  ['negative epoch', -0, -0, 1500],
  ['equal negative time', -55, -55, 1500],
  ['rollback', 1000, 500, 2000],
  ['before floor', 200, 1599, 101],
  ['at floor', 200, 1600, 100],
  ['past floor', 200, 1601, 100],
  ['long elapsed', 0, 123456789, 100],
  ['large rollback', 0, -123456789, 123458289],
  ['extrema elapsed', -bound, bound, 100],
  ['extrema rollback', bound, -bound, 17_280_000_000_001_500],
  // This odd subtraction rounds before the outer subtraction in binary64.
  ['adjacent extrema rollback', bound - 3, -bound, 17_280_000_000_001_496],
  ['adjacent extrema elapsed', -bound, bound - 3, 100],
];

function observe(api, sent, now) {
  api.setForJudge(sent);
  clock = now;
  const before = reads;
  const result = api.delay();
  const count = sent === null ? 0 : 1;
  assert.equal(reads - before, count);
  assert.deepEqual(actions.splice(0), count ? ['clock'] : []);
  return result;
}

const seed = 0x41a12de1;
let state = seed;
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
function timestamp() {
  const magnitude = (random() & 0x1fffff) * 0x1_0000_0000 + random();
  return (magnitude % (bound + 1)) * (random() & 1 ? 1 : -1);
}
const cases = fixed.map(([name, sent, now, result]) => {
  assert.equal(observe(veil, sent, now), result, name);
  return {name, sent, now, result};
});
for (let i = 0; i < 20_000; i++) {
  const at = timestamp();
  const sent = i % 5 === 0 ? null : at;
  const now = i % 5 === 1
    ? Math.min(bound, Math.max(-bound, at + (random() % 7) + 1397))
    : i % 5 === 2 ? Math.max(-bound, at - (random() % 10_000)) : timestamp();
  const result = observe(veil, sent, now);
  assert(result >= 100);
  cases.push({name: `seeded ${i}`, sent, now, result});
}

const mutants = [
  ['floor omission', 'Math.max(100, 1500 - (Date.now() - restartVeilSentAt))', '1500 - (Date.now() - restartVeilSentAt)'],
  ['zero treated as absent', 'restartVeilSentAt === null', '!restartVeilSentAt'],
  ['reversed subtraction', 'Date.now() - restartVeilSentAt', 'restartVeilSentAt - Date.now()'],
];
for (const [name, from, to] of mutants) {
  assert.equal(body.split(from).length, 2, name);
  const mutant = build(body.replace(from, to), deps, fakeDate);
  const witness = fixed.find(([, sent, now, expected]) => {
    mutant.setForJudge(sent);
    clock = now;
    const actual = mutant.delay();
    actions.length = 0;
    return actual !== expected;
  });
  assert(witness, `surviving mutant: ${name}`);
  console.log(`mutant ${name}: ${witness[0]}`);
}

const number = value => Object.is(value, -0) ? '-0' : String(value);
const input = cases.map(({sent, now}) => `${sent === null ? 'none' : number(sent)} ${number(now)}\n`).join('');
const scratch = Buffer.alloc(8);
for (const lane of lanes) {
  const output = execFileSync(lane, {input, encoding: 'utf8'}).trimEnd().split('\n');
  assert.equal(output.length, cases.length, lane);
  for (const [i, {name, result}] of cases.entries()) {
    scratch.writeDoubleBE(result);
    assert.equal(output[i], scratch.toString('hex'), `${lane}: ${name}`);
  }
  console.log(`${lane}: ${output.length} bit-exact results`);
}
console.log(`${mode} SHA-256 ${digest}; ${fixed.length} fixed + 20000 seeded cases (0x${seed.toString(16)}), lazy clock and host transitions, 3/3 mutants`);
